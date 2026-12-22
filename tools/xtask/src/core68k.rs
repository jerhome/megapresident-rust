//! `cargo xtask core68k`: builds the Rust static lib for the plain 68000 (ADR 0002, 0007), then scans it.
//!
//!  - llc given (path of an up-to-date llc, M68k, with the fix of LLVM #152816): rustc stops after the fat-LTO input
//!    (`-C save-temps` keeps the merged module `lto.after-restriction.bc`), opt runs the same LTO pipeline rustc would
//!    (`lto<O2>`; the functions carry optsize), the given llc makes the object. With rustc's own llc (23.1.6) this
//!    chain gives a byte-identical object (measured 2026-12-20, 6 528 bytes). The object holds only code reachable
//!    from the exports: no compiler_builtins, no unused core, so nothing to strip.
//!  - no llc, or an empty one: rustc alone (rustc's LLVM, with the CCR bug), then `strip_builtins`. Kept for the
//!    counter-proof.
//!
//! The llc must come with a file `LLVM_COMMIT` (next to it) equal to `tools/llvm-commit` (ADR 0007, decision 1); opt
//! and llvm-ar (from the rustup llvm-tools component) must exist. Any mismatch is an error.
//! Then the 68000 scanner (`tools/scan68k`: long branches, undecodable words, CCR clobbered between a flag setter and
//! its reader) must pass.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const USAGE: &str = "cargo xtask core68k [--llc PATH]
      construit out/libmpcore.a et la passe au scanner 68000 ; llc absent ou vide : rustc seul (contre-épreuve)
      environnement : SGDK_IMAGE (défaut lu dans le Makefile), SGDK_DOCKER_USER (défaut uid:gid, vide : pas de -u)";

const TARGET: &str = "m68k-unknown-none-elf";
const COMMIT_FILE: &str = "tools/llvm-commit";
/// Target directory of the llc chain, apart so that `-C save-temps` and the cleaning below disturb nothing else.
const TARGET_DIR: &str = "target/core68k";
const SAVED_MODULE: &str = "lto.after-restriction.bc";

/// The value of `--llc`; `None` for rustc alone. An empty path means the same, so that `make core68k LLC=` works.
fn parse_args(args: &[String]) -> Option<Option<&str>> {
    match args {
        [] => Some(None),
        [flag, llc] if flag == "--llc" => Some((!llc.is_empty()).then_some(llc.as_str())),
        _ => None,
    }
}

pub fn main(args: &[String]) -> Result<bool, String> {
    let llc = parse_args(args).ok_or_else(|| format!("usage: {USAGE}"))?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    build(
        &root,
        &root.join("out/libmpcore.a"),
        llc.map(Path::new),
        "mp-ffi",
    )
}

/// Builds `package` (mp-ffi for the ROM, mp-bench68k for the 68000 bench; with core, build-std) into the static lib
/// `out`, an absolute path. `Ok(false)` if the scanner rejects it (the library is left there to be examined).
pub fn build(root: &Path, out: &Path, llc: Option<&Path>, package: &str) -> Result<bool, String> {
    let dir = out.parent().ok_or("core68k: output without a directory")?;
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    match llc {
        None => rustc_alone(root, out, package)?,
        // A relative llc is relative to the root, like every other path of the chain.
        Some(llc) => with_llc(root, out, &root.join(llc), package)?,
    }
    scan(root, out)
}

fn run(command: &mut Command) -> Result<(), String> {
    let status = command
        .status()
        .map_err(|e| format!("core68k: cannot run {command:?}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("core68k: {command:?}: {status}"))
    }
}

/// Standard output of a command that must succeed; its error output goes to the terminal.
fn output(command: &mut Command) -> Result<String, String> {
    let out = command
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("core68k: cannot run {command:?}: {e}"))?;
    if !out.status.success() {
        return Err(format!("core68k: {command:?}: {}", out.status));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Cargo from the root, where `rust-toolchain.toml` and `.cargo/config.toml` (target-cpu, code-model) apply.
fn cargo(root: &Path, subcommand: &str, package: &str) -> Command {
    let mut command = Command::new("cargo");
    command
        .args([subcommand, "--release", "-p", package])
        .args(["--target", TARGET])
        .current_dir(root);
    command
}

fn rustc_alone(root: &Path, out: &Path, package: &str) -> Result<(), String> {
    run(cargo(root, "build", package).arg("-Zbuild-std=core"))?;
    let lib = format!("lib{}.a", package.replace('-', "_"));
    let lib = root.join("target").join(TARGET).join("release").join(lib);
    strip_builtins(root, &lib, out)
}

fn without_spaces(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

/// The commit of `llc`, which must be the pinned one: an llc without the fixes miscompiles silently, and the scanner
/// does not see every such bug (ADR 0007, "second bug").
fn pinned_commit(root: &Path, llc: &Path) -> Result<String, String> {
    let executable =
        fs::metadata(llc).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0);
    if !executable {
        return Err(format!(
            "core68k: llc not found or not executable: {}",
            llc.display()
        ));
    }
    let want = fs::read_to_string(root.join(COMMIT_FILE))
        .map_err(|e| format!("core68k: {COMMIT_FILE}: {e}"))?;
    let want = without_spaces(&want);
    let have = fs::read_to_string(llc.with_file_name("LLVM_COMMIT")).unwrap_or_default();
    let have = without_spaces(&have);
    if have.is_empty() {
        return Err(format!(
            "core68k: no LLVM_COMMIT next to {} (expected {want}, {COMMIT_FILE})",
            llc.display()
        ));
    }
    if have != want {
        return Err(format!(
            "core68k: llc is LLVM {have}, {COMMIT_FILE} pins {want}"
        ));
    }
    Ok(have)
}

/// Directory of opt and llvm-ar: the llvm-tools component of the toolchain that builds the crate, so that opt reads
/// the bitcode of its own LLVM.
fn llvm_tools(root: &Path) -> Result<PathBuf, String> {
    let rustc = |args: &[&str]| output(Command::new("rustc").args(args).current_dir(root));
    let sysroot = rustc(&["--print", "sysroot"])?;
    let version = rustc(&["-vV"])?;
    let host = version
        .lines()
        .find_map(|l| l.strip_prefix("host: "))
        .ok_or("core68k: no host line in rustc -vV")?;
    let bin = Path::new(sysroot.trim())
        .join("lib/rustlib")
        .join(host)
        .join("bin");
    for tool in ["opt", "llvm-ar"] {
        if !bin.join(tool).is_file() {
            return Err(format!(
                "core68k: missing {tool} in {} (rustup component add llvm-tools)",
                bin.display()
            ));
        }
    }
    Ok(bin)
}

/// The modules saved by `-C save-temps` under `dir` (none if `dir` does not exist yet).
fn saved_modules(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut found = Vec::new();
    if !dir.exists() {
        return Ok(found);
    }
    let error = |e: std::io::Error| format!("core68k: {}: {e}", dir.display());
    for entry in fs::read_dir(dir).map_err(error)? {
        let entry = entry.map_err(error)?;
        if entry.file_type().map_err(error)?.is_dir() {
            found.extend(saved_modules(&entry.path())?);
        } else if entry.file_name().to_string_lossy().ends_with(SAVED_MODULE) {
            found.push(entry.path());
        }
    }
    Ok(found)
}

fn with_llc(root: &Path, out: &Path, llc: &Path, package: &str) -> Result<(), String> {
    let have = pinned_commit(root, llc)?;
    let bin = llvm_tools(root)?;
    let release = root.join(TARGET_DIR).join(TARGET).join("release");
    // Deterministic input: drop the previous save-temps and force rustc to run again, then require exactly one .bc.
    for stale in saved_modules(&release)? {
        fs::remove_file(&stale).map_err(|e| format!("core68k: {}: {e}", stale.display()))?;
    }
    // Nothing to clean on a first build: a failure here does not matter.
    let _ = cargo(root, "clean", package)
        .args(["-q", "--target-dir", TARGET_DIR])
        .stderr(Stdio::null())
        .status();
    run(cargo(root, "rustc", package)
        .args(["-Zbuild-std=core", "--target-dir", TARGET_DIR])
        .args(["--crate-type=staticlib", "--", "-C", "save-temps"]))?;
    let modules = saved_modules(&release)?;
    let [module] = modules.as_slice() else {
        return Err(format!(
            "core68k: expected exactly one {SAVED_MODULE} under {}, found {}: {modules:?}",
            release.display(),
            modules.len()
        ));
    };
    // Paths relative to the root for opt and llc: llc may be a wrapper that mounts only the current directory in a
    // container, and the object must not depend on where the repository is.
    let work = Path::new(TARGET_DIR).join("llc");
    fs::create_dir_all(root.join(&work)).map_err(|e| format!("{}: {e}", work.display()))?;
    let bitcode = work.join("lto.bc");
    let object = work.join("mpcore.o");
    run(Command::new(bin.join("opt"))
        .arg("-passes=lto<O2>")
        .arg(module.strip_prefix(root).unwrap_or(module))
        .arg("-o")
        .arg(&bitcode)
        .current_dir(root))?;
    // Same code and relocation models as .cargo/config.toml (code-model=medium; no PIC for a bare-metal ROM).
    run(Command::new(llc)
        .arg(format!("-mtriple={TARGET}"))
        .args(["-mcpu=M68000", "-O2", "-code-model=medium"])
        .args(["-relocation-model=static", "-filetype=obj"])
        .args(["-function-sections", "-data-sections"])
        .arg(&bitcode)
        .arg("-o")
        .arg(&object)
        .current_dir(root))?;
    // Only printed: an llc that does not tell its version has already passed the commit check.
    let version = output(Command::new(llc).arg("--version")).unwrap_or_default();
    println!("core68k: llc {}  {have}", llvm_version(&version));
    // llvm-ar r adds to an existing archive.
    remove_if_present(out)?;
    run(Command::new(bin.join("llvm-ar"))
        .arg("rcs")
        .arg(out)
        .arg(&object)
        .current_dir(root))
}

/// Version on one of the first two lines of `llc --version`.
fn llvm_version(text: &str) -> &str {
    text.lines()
        .take(2)
        .find_map(|l| l.trim_start().strip_prefix("LLVM version "))
        .unwrap_or_default()
}

fn remove_if_present(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("core68k: {}: {e}", path.display()))
        }
        _ => Ok(()),
    }
}

/// The SGDK image: environment, else the pinned one of the Makefile (same rule as `scripts/lib.sh`).
fn sgdk_image(root: &Path) -> Result<String, String> {
    if let Ok(image) = std::env::var("SGDK_IMAGE")
        && !image.is_empty()
    {
        return Ok(image);
    }
    let makefile =
        fs::read_to_string(root.join("Makefile")).map_err(|e| format!("Makefile: {e}"))?;
    pinned_image(&makefile)
        .map(str::to_string)
        .ok_or_else(|| "core68k: no SGDK_IMAGE in the Makefile".into())
}

fn pinned_image(makefile: &str) -> Option<&str> {
    makefile.lines().find_map(|l| {
        let rest = l.strip_prefix("SGDK_IMAGE")?.trim_start_matches(' ');
        Some(rest.strip_prefix("?=")?.trim_start_matches(' '))
    })
}

/// `docker run -u` value for containers that write: `SGDK_DOCKER_USER`, by default the caller; set it empty to pass
/// no `-u` (needed when the Docker daemon maps the caller to root inside the container, e.g. rootless Docker).
fn docker_user() -> Result<Option<String>, String> {
    let user = match std::env::var("SGDK_DOCKER_USER") {
        Ok(user) => user,
        Err(_) => {
            let id = |flag: &str| output(Command::new("id").arg(flag));
            format!("{}:{}", id("-u")?.trim(), id("-g")?.trim())
        }
    };
    Ok((!user.is_empty()).then_some(user))
}

/// A tool of the SGDK image, run in `dir` (mounted as the working directory of the container).
fn sgdk_tool(image: &str, user: Option<&str>, dir: &Path, tool: &str) -> Command {
    let mut command = Command::new("docker");
    command.args(["run", "--rm"]);
    if let Some(user) = user {
        command.args(["-u", user]);
    }
    let mut volume = dir.as_os_str().to_os_string();
    volume.push(":/w");
    command
        .arg("-v")
        .arg(volume)
        .args(["-w", "/w", "--entrypoint", tool, image]);
    command
}

/// Members of `ar t` that come from compiler_builtins.
fn builtin_members(listing: &str) -> Vec<&str> {
    listing
        .lines()
        .filter(|l| l.starts_with("compiler_builtins"))
        .collect()
}

/// The exported C symbols of an `nm --defined-only -g` listing: global code and data (T, R, D, B) that are not
/// Rust-mangled, e.g. the exported `region_profiles` table.
fn exported_symbols(listing: &str) -> Vec<&str> {
    listing
        .lines()
        .filter_map(|l| {
            let mut fields = l.split_whitespace().skip(1);
            let kind = fields.next()?;
            let name = fields.next()?;
            (matches!(kind, "T" | "R" | "D" | "B") && !name.starts_with("_R")).then_some(name)
        })
        .collect()
}

/// Turns the Rust staticlib `lib` into `out`, for the rustc-only chain:
/// 1. removes compiler_builtins: its symbol aliases use BRA.L (68020+). The C side (SGDK libgcc, libmd) provides
///    `__divsi3`, `__mulsi3`, `memcpy`...;
/// 2. garbage-collects the archive (`ld -r --gc-sections`), the exported C symbols being the roots. build-std ships
///    the whole of `core` in one object, whose unused functions contain BRA.L; only code reachable from the exports
///    stays (and gets scanned).
fn strip_builtins(root: &Path, lib: &Path, out: &Path) -> Result<(), String> {
    fs::copy(lib, out).map_err(|e| format!("core68k: {}: {e}", lib.display()))?;
    let (Some(dir), Some(name)) = (out.parent(), out.file_name().and_then(|n| n.to_str())) else {
        return Err(format!("core68k: not a library path: {}", out.display()));
    };
    let image = sgdk_image(root)?;
    let user = docker_user()?;
    let tool = |tool: &str| sgdk_tool(&image, user.as_deref(), dir, tool);

    let listing = output(tool("m68k-elf-ar").args(["t", name]))?;
    let members = builtin_members(&listing);
    if !members.is_empty() {
        run(tool("m68k-elf-ar").args(["d", name]).args(members))?;
    }
    // nm complains about the members without symbols: its error output is dropped.
    let nm = tool("m68k-elf-nm")
        .args(["--defined-only", "-g", name])
        .output()
        .map_err(|e| format!("core68k: cannot run docker: {e}"))?;
    if !nm.status.success() {
        return Err(format!(
            "core68k: m68k-elf-nm {name}: {}\n{}",
            nm.status,
            String::from_utf8_lossy(&nm.stderr)
        ));
    }
    let nm = String::from_utf8_lossy(&nm.stdout);
    let roots = exported_symbols(&nm).into_iter().flat_map(|s| ["-u", s]);

    // The linked object is named gc.o in the final archive: build it under that name, in a directory of its own.
    let work = dir.join(format!(".gc-{}", std::process::id()));
    fs::create_dir_all(&work).map_err(|e| format!("core68k: {}: {e}", work.display()))?;
    let object = format!(".gc-{}/gc.o", std::process::id());
    let result = run(tool("m68k-elf-ld")
        .args(["-r", "--gc-sections"])
        .args(roots)
        .args(["-o", &object, "--whole-archive", name]))
    .and_then(|()| remove_if_present(out))
    .and_then(|()| run(tool("m68k-elf-ar").args(["rcs", name, &object])));
    let _ = fs::remove_dir_all(&work);
    result
}

/// Disassembles the library with the SGDK objdump (-m68000) and scans the listing (`tools/scan68k`).
fn scan(root: &Path, lib: &Path) -> Result<bool, String> {
    let (Some(dir), Some(name)) = (lib.parent(), lib.file_name()) else {
        return Err(format!("core68k: not a library path: {}", lib.display()));
    };
    let image = sgdk_image(root)?;
    // No -u: the container only reads.
    let listing = output(
        sgdk_tool(&image, None, dir, "m68k-elf-objdump")
            .args(["-d", "-m68000"])
            .arg(name),
    )?;
    let checks = scan68k::Checks {
        long_branches: true,
        ccr_clobber: true,
    };
    let findings = scan68k::check_listing(&listing, checks).map_err(|e| format!("scan68k: {e}"))?;
    for finding in &findings {
        println!("{finding}");
    }
    if findings.is_empty() {
        println!("scan68k: clean");
    } else {
        eprintln!("scan68k: {} finding(s)", findings.len());
    }
    Ok(findings.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(args: &[&str]) -> Vec<String> {
        args.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn an_empty_llc_means_rustc_alone() {
        assert_eq!(parse_args(&[]), Some(None));
        assert_eq!(parse_args(&strings(&["--llc", ""])), Some(None));
        assert_eq!(
            parse_args(&strings(&["--llc", "a/llc"])),
            Some(Some("a/llc"))
        );
        assert_eq!(parse_args(&strings(&["--llc"])), None);
        assert_eq!(parse_args(&strings(&["a/llc"])), None);
    }

    /// A fresh directory holding a pin file, an executable llc and, if given, its LLVM_COMMIT.
    fn llc_tree(test: &str, pin: &str, commit: Option<&str>) -> PathBuf {
        let root = std::env::temp_dir().join(format!("core68k-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("tools")).unwrap();
        fs::write(root.join(COMMIT_FILE), pin).unwrap();
        fs::write(root.join("llc"), "").unwrap();
        fs::set_permissions(root.join("llc"), fs::Permissions::from_mode(0o755)).unwrap();
        if let Some(commit) = commit {
            fs::write(root.join("LLVM_COMMIT"), commit).unwrap();
        }
        root
    }

    #[test]
    fn only_the_pinned_llc_is_accepted() {
        let check = |test, commit| {
            let root = llc_tree(test, "abc+pr1\n", commit);
            let result = pinned_commit(&root, &root.join("llc"));
            fs::remove_dir_all(&root).unwrap();
            result
        };
        assert_eq!(check("same", Some("abc+pr1")), Ok("abc+pr1".into()));
        let other = check("other", Some("abc\n")).unwrap_err();
        assert!(other.contains("llc is LLVM abc,"), "{other}");
        let none = check("none", None).unwrap_err();
        assert!(none.contains("no LLVM_COMMIT"), "{none}");
        let empty = check("empty", Some("\n")).unwrap_err();
        assert!(empty.contains("no LLVM_COMMIT"), "{empty}");
    }

    #[test]
    fn llc_must_be_an_executable_file() {
        let root = llc_tree("exec", "abc", Some("abc"));
        fs::set_permissions(root.join("llc"), fs::Permissions::from_mode(0o644)).unwrap();
        for llc in ["llc", "missing", "tools"] {
            let error = pinned_commit(&root, &root.join(llc)).unwrap_err();
            assert!(error.contains("not executable"), "{error}");
        }
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn image_of_the_makefile() {
        let makefile = "# SGDK_IMAGE\nSGDK_IMAGE ?= ghcr.io/x@sha256:12\nexport SGDK_IMAGE\n";
        assert_eq!(pinned_image(makefile), Some("ghcr.io/x@sha256:12"));
        assert_eq!(pinned_image("export SGDK_IMAGE\n"), None);
        let real = include_str!("../../../Makefile");
        assert!(pinned_image(real).is_some_and(|i| i.contains("@sha256:")));
    }

    #[test]
    fn builtins_members_only() {
        let listing = "mp_ffi.o\ncompiler_builtins-1.o\ncore-1.o\ncompiler_builtins-2.o\n";
        assert_eq!(
            builtin_members(listing),
            ["compiler_builtins-1.o", "compiler_builtins-2.o"]
        );
    }

    #[test]
    fn roots_are_the_global_unmangled_code_and_data() {
        let listing = "\nx.o:\n00000000 T rng_next\n00000004 R region_profiles\n00000008 D d\n\
                       0000000c B b\n00000010 t local\n00000014 W weak\n00000018 T _RNvCs_core\n\
                                U memcpy\n";
        assert_eq!(
            exported_symbols(listing),
            ["rng_next", "region_profiles", "d", "b"]
        );
    }

    #[test]
    fn version_line_of_llc() {
        let text = "LLVM (http://llvm.org/):\n  LLVM version 24.0.0git\n  Optimized build.\n";
        assert_eq!(llvm_version(text), "24.0.0git");
        assert_eq!(llvm_version(""), "");
    }
}
