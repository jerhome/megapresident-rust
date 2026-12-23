//! `cargo xtask llvm-m68k`: builds the pinned llc (ADR 0007, decision 1) and checks the code it generates for the bugs
//! that our patches fix.
//!
//! The commit is `tools/llvm-commit`: `<sha>+<name>+<name>`, one name for each patch of `PATCHES`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const USAGE: &str = "cargo xtask llvm-m68k [--jobs N] DOSSIER
  cargo xtask llvm-m68k --check LLC
      DOSSIER : sources (src), construction (build), outils et LLVM_COMMIT (bin)
      --check : le seul contrôle d'un llc déjà construit (accès indexés, chargements étendus)";

const REPOSITORY: &str = "https://github.com/llvm/llvm-project.git";
const COMMIT_FILE: &str = "tools/llvm-commit";
const INDEX_PATCH: &str = "tools/llvm/m68k-frame-index.patch";
const LOAD_PATCH: &str = "tools/llvm/m68k-extending-load.patch";
/// Applied in this order. They change different files: each one can be tested and applied alone.
const PATCHES: [&str; 2] = [INDEX_PATCH, LOAD_PATCH];
const INDEX_EXAMPLE: &str = "tools/llvm/frame-index.ll";
const LOAD_EXAMPLE: &str = "tools/llvm/extending-load.ll";
/// The functions of `INDEX_EXAMPLE`.
const FUNCTIONS: [&str; 2] = ["store_idx", "load_idx"];
/// Text of the CCR fix (ADR 0007) in the sources.
const CCR_SOURCE: &str = "llvm/lib/Target/M68k/M68kInstrInfo.cpp";
const CCR_MARK: &str = "workaround to prevent a live CCR";
const TOOLS: [&str; 4] = ["llc", "llvm-dis", "llvm-objdump", "llvm-as"];
const CMAKE_OPTIONS: [&str; 12] = [
    "-DCMAKE_BUILD_TYPE=Release",
    "-DLLVM_TARGETS_TO_BUILD=",
    "-DLLVM_EXPERIMENTAL_TARGETS_TO_BUILD=M68k",
    "-DLLVM_ENABLE_ASSERTIONS=ON",
    "-DLLVM_PARALLEL_LINK_JOBS=1",
    "-DLLVM_INCLUDE_TESTS=OFF",
    "-DLLVM_INCLUDE_BENCHMARKS=OFF",
    "-DLLVM_INCLUDE_EXAMPLES=OFF",
    "-DLLVM_ENABLE_ZSTD=OFF",
    "-DLLVM_ENABLE_LIBXML2=OFF",
    "-DLLVM_ENABLE_TERMINFO=OFF",
    "-Wno-dev",
];

#[derive(Debug, PartialEq)]
enum Args {
    Build { dir: PathBuf, jobs: Option<usize> },
    Check { llc: PathBuf },
}

fn parse_args(args: &[String]) -> Option<Args> {
    let dir = |s: &String| (!s.starts_with('-')).then(|| PathBuf::from(s));
    match args {
        [flag, llc] if flag == "--check" => Some(Args::Check { llc: dir(llc)? }),
        [d] => Some(Args::Build {
            dir: dir(d)?,
            jobs: None,
        }),
        [flag, n, d] | [d, flag, n] if flag == "--jobs" => Some(Args::Build {
            dir: dir(d)?,
            jobs: Some(n.parse().ok().filter(|&n| n > 0)?),
        }),
        _ => None,
    }
}

/// The LLVM commit to fetch: the part of `tools/llvm-commit` before `+`.
fn sha(pin: &str) -> Result<&str, String> {
    let sha = pin.trim().split('+').next().unwrap_or_default();
    if sha.len() == 40 && sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(sha)
    } else {
        Err(format!("{COMMIT_FILE}: not a full commit hash: {sha:?}"))
    }
}

/// An operand in parentheses with two registers, e.g. `(0,%a0,%d0)`; `(4,%sp)` has one, and `%pc` does not count.
fn has_indexed_operand(line: &str) -> bool {
    let code = line.split(';').next().unwrap_or_default();
    code.split('(').skip(1).any(|group| {
        group.split_once(')').is_some_and(|(inside, _)| {
            inside
                .split(',')
                .map(str::trim)
                .filter(|p| p.starts_with('%') && !p.starts_with("%pc"))
                .count()
                >= 2
        })
    })
}

/// The lines of the function `name` in `asm` (llc output); none if it is absent.
fn body<'a>(asm: &'a str, name: &str) -> impl Iterator<Item = &'a str> {
    let label = format!("{name}:");
    asm.lines()
        .skip_while(move |l| !l.starts_with(&label))
        .skip(1)
        .take_while(|l| !l.trim_start().starts_with(".size"))
}

/// The functions of the example that `asm` (llc output) does not access through an index register, or lacks.
fn not_indexed(asm: &str) -> Vec<&'static str> {
    FUNCTIONS
        .into_iter()
        .filter(|name| !body(asm, name).any(has_indexed_operand))
        .collect()
}

/// The functions defined in `example` with the size suffix of the load each one asks for, read from its name
/// (`zext_8_32_disp`: `b`).
fn narrow_loads(example: &str) -> Result<Vec<(&str, &'static str)>, String> {
    let functions = example
        .lines()
        .filter(|l| l.starts_with("define "))
        .map(|l| {
            let name = l.split(['@', '(']).nth(1).unwrap_or_default();
            match name.split('_').nth(1) {
                Some("8") => Ok((name, "b")),
                Some("16") => Ok((name, "w")),
                _ => Err(format!("{LOAD_EXAMPLE}: no narrow size in the name: {l}")),
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    if functions.is_empty() {
        return Err(format!("{LOAD_EXAMPLE}: no function"));
    }
    Ok(functions)
}

/// Size suffix and destination of a `move` that reads memory, the arguments on the stack excepted.
fn memory_read(line: &str) -> Option<(&str, &str)> {
    let code = line.split(';').next()?.trim();
    let (size, operands) = code.strip_prefix("move.")?.split_once('\t')?;
    let (from, to) = operands.split_once(", ")?;
    (from.contains('(') && !from.contains("%sp")).then_some((size, to))
}

/// The functions of `example` that `asm` (llc output) lacks, or where a memory read is not a read of the narrow size into
/// a data register.
fn widened<'a>(example: &'a str, asm: &str) -> Result<Vec<&'a str>, String> {
    let functions = narrow_loads(example)?;
    Ok(functions
        .into_iter()
        .filter(|(name, narrow)| {
            let mut reads = body(asm, name).filter_map(memory_read).peekable();
            reads.peek().is_none()
                || !reads.all(|(size, to)| size == *narrow && to.starts_with("%d"))
        })
        .map(|(name, _)| name)
        .collect())
}

/// Assembly of `example` compiled by `llc`.
fn compile(root: &Path, llc: &Path, example: &str) -> Result<String, String> {
    // Relative input, from the root: the llc may be a wrapper that mounts the current directory in a container.
    let out = Command::new(llc)
        .args(["-mtriple=m68k-unknown-none-elf", "-mcpu=M68000", "-O2"])
        .args(["-o", "-", example])
        .current_dir(root)
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("cannot run {}: {e}", llc.display()))?;
    if !out.status.success() {
        return Err(format!(
            "{} failed on {example}: {}",
            llc.display(),
            out.status
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Compiles both examples with `llc`: every function must be free of the bug its patch fixes. All faults are reported.
fn check(root: &Path, llc: &Path) -> Result<bool, String> {
    let name = llc.display();
    let missing = not_indexed(&compile(root, llc, INDEX_EXAMPLE)?);
    if missing.is_empty() {
        println!("llvm-m68k: {name}: indexed accesses kept");
    } else {
        eprintln!(
            "llvm-m68k: {name}: no indexed access in {} ({INDEX_EXAMPLE}): the index register of local arrays is lost \
             (llvm/llvm-project#233572, {INDEX_PATCH})",
            missing.join(" and ")
        );
    }

    let example =
        fs::read_to_string(root.join(LOAD_EXAMPLE)).map_err(|e| format!("{LOAD_EXAMPLE}: {e}"))?;
    let wide = widened(&example, &compile(root, llc, LOAD_EXAMPLE)?)?;
    if wide.is_empty() {
        println!("llvm-m68k: {name}: extending loads read the narrow size");
    } else {
        eprintln!(
            "llvm-m68k: {name}: no load of the narrow size in {} ({LOAD_EXAMPLE}): extending loads are widened \
             ({LOAD_PATCH})",
            wide.join(", ")
        );
    }
    Ok(missing.is_empty() && wide.is_empty())
}

fn run(command: &mut Command) -> Result<(), String> {
    let status = command
        .status()
        .map_err(|e| format!("cannot run {command:?}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{command:?}: {status}"))
    }
}

fn git(src: &Path) -> Command {
    let mut command = Command::new("git");
    command.arg("-C").arg(src);
    command
}

/// Exit status of a git command asked as a question, without its output.
fn git_succeeds(src: &Path, args: &[&str]) -> bool {
    git(src)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// `src` at the pinned commit with the patches applied. Each step is skipped when already done.
fn sources(src: &Path, sha: &str, patches: &[PathBuf]) -> Result<(), String> {
    if !src.join(".git").exists() {
        run(Command::new("git").arg("init").arg(src))?;
    }
    let at_sha = git(src)
        .args(["rev-parse", "--verify", "-q", "HEAD"])
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == sha);
    if !at_sha {
        run(git(src).args(["fetch", "--depth", "1", REPOSITORY, sha]))?;
        // Forced: a patch applied to the previous pin must not block the change of commit.
        run(git(src).args(["checkout", "--force", "--detach", sha]))?;
    }
    for patch in patches {
        let patch_arg = patch.to_str().ok_or("patch path is not UTF-8")?;
        if !git_succeeds(src, &["apply", "--reverse", "--check", patch_arg]) {
            run(git(src).arg("apply").arg(patch))?;
        }
    }
    Ok(())
}

fn build(root: &Path, dir: &Path, jobs: Option<usize>) -> Result<bool, String> {
    let read =
        |path: &Path| fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()));
    let pin = read(&root.join(COMMIT_FILE))?;
    let sha = sha(&pin)?;
    let patches = PATCHES
        .iter()
        .map(|p| std::path::absolute(root.join(p)).map_err(|e| format!("{p}: {e}")))
        .collect::<Result<Vec<_>, _>>()?;
    let bin = dir.join("bin");
    let marker = bin.join("LLVM_COMMIT");
    fs::create_dir_all(&bin).map_err(|e| format!("{}: {e}", bin.display()))?;
    // No marker until the new tools are checked: make core68k refuses an llc without it.
    if marker.exists() {
        fs::remove_file(&marker).map_err(|e| format!("{}: {e}", marker.display()))?;
    }

    let src = dir.join("src");
    sources(&src, sha, &patches)?;
    if !read(&src.join(CCR_SOURCE))?.contains(CCR_MARK) {
        return Err(format!(
            "{CCR_SOURCE} at {sha} lacks the CCR fix ({CCR_MARK:?})"
        ));
    }

    run(Command::new("cmake")
        .args(["-G", "Ninja", "-S", "src/llvm", "-B", "build"])
        .args(CMAKE_OPTIONS)
        .current_dir(dir))?;
    let jobs = jobs.unwrap_or_else(|| std::thread::available_parallelism().map_or(1, usize::from));
    run(Command::new("ninja")
        .args(["-C", "build", "-j", &jobs.to_string()])
        .args(TOOLS)
        .current_dir(dir))?;
    for tool in TOOLS {
        let from = dir.join("build/bin").join(tool);
        fs::copy(&from, bin.join(tool)).map_err(|e| format!("{}: {e}", from.display()))?;
    }

    if !check(root, &bin.join("llc"))? {
        return Ok(false);
    }
    fs::write(&marker, &pin).map_err(|e| format!("{}: {e}", marker.display()))?;
    println!("llvm-m68k: {}: LLVM {}", bin.display(), pin.trim());
    Ok(true)
}

pub fn main(args: &[String]) -> Result<bool, String> {
    let args = parse_args(args).ok_or_else(|| format!("usage: {USAGE}"))?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let absolute = |p: &Path| std::path::absolute(p).map_err(|e| format!("{}: {e}", p.display()));
    match args {
        Args::Check { llc } => check(&root, &absolute(&llc)?),
        Args::Build { dir, jobs } => build(&root, &absolute(&dir)?, jobs),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha_is_the_part_before_the_patch_names() {
        let hash = "a3d24e4a4eb6066c4f3cb0cab31c452994c1c635";
        assert_eq!(sha(&format!("{hash}+pr233572\n")), Ok(hash));
        assert_eq!(sha(&format!("{hash}+pr233572+extload\n")), Ok(hash));
        assert_eq!(sha(&format!("{hash}\n")), Ok(hash));
        assert!(sha("a3d24e4+pr233572").is_err());
        assert!(sha("").is_err());
    }

    /// Output of the unpatched llc (a3d24e4a4eb6), directives trimmed.
    const BAD: &str = "\
store_idx:                              ; @store_idx
\tsuba.l\t#28, %sp
\tmove.l\t(36,%sp), (8,%sp)
\tlea\t(8,%sp), %a0
\tmove.l\t%a0, (%sp)
\tjsr\tuse
\trts
\t.size\tstore_idx, .Lfunc_end0-store_idx
load_idx:                               ; @load_idx
\tlea\t(4,%sp), %a0
\tmove.l\t%a0, (%sp)
\tjsr\tuse
\tmove.b\t(4,%sp), %d0
\trts
\t.size\tload_idx, .Lfunc_end1-load_idx
";

    /// Hand-written after the Motorola syntax of llc, with two of the possible forms.
    const GOOD: &str = "\
store_idx:                              ; @store_idx
\tlea\t(8,%sp), %a0
\tmove.l\t%d1, (0,%a0,%d0)
\trts
\t.size\tstore_idx, .Lfunc_end0-store_idx
load_idx:                               ; @load_idx
\tmove.b\t(4,%sp,%d0.l), %d0
\trts
\t.size\tload_idx, .Lfunc_end1-load_idx
";

    #[test]
    fn dropped_index_is_reported_in_both_functions() {
        assert_eq!(not_indexed(BAD), ["store_idx", "load_idx"]);
    }

    #[test]
    fn indexed_accesses_pass() {
        assert!(not_indexed(GOOD).is_empty());
    }

    #[test]
    fn one_indexed_function_does_not_cover_the_other() {
        let half = GOOD.replace("(4,%sp,%d0.l)", "(4,%sp)");
        assert_eq!(not_indexed(&half), ["load_idx"]);
        assert_eq!(not_indexed(""), ["store_idx", "load_idx"]);
    }

    #[test]
    fn jump_tables_and_comments_are_not_indexed_accesses() {
        assert!(!has_indexed_operand("\tjmp\t(2,%pc,%d0)"));
        assert!(!has_indexed_operand("\tmove.l\t(%sp), %d0 ; (%a0,%d0)"));
        assert!(has_indexed_operand("\tmove.l\t(%a0,%d0), %d1"));
    }

    const LOADS: &str = "\
define void @zext_16_32_disp(ptr %from, ptr %to) {
define i16 @anyext_8_16_volatile(ptr %from) {
";

    /// Output of the llc without the extending load patch, directives trimmed.
    const WIDENED: &str = "\
zext_16_32_disp:                        ; @zext_16_32_disp
\tmove.l\t(4,%sp), %a0
\tmove.l\t(8,%sp), %a1
\tmove.l\t(6,%a0), (8,%a1)
\trts
\t.size\tzext_16_32_disp, .Lfunc_end0-zext_16_32_disp
anyext_8_16_volatile:                   ; @anyext_8_16_volatile
\tmove.l\t(4,%sp), %a0
\tmove.w\t(%a0), %d0
\tlsl.w\t#8, %d0
\trts
\t.size\tanyext_8_16_volatile, .Lfunc_end1-anyext_8_16_volatile
";

    /// Output of the patched llc, directives trimmed.
    const NARROW: &str = "\
zext_16_32_disp:                        ; @zext_16_32_disp
\tmove.l\t(4,%sp), %a0
\tmoveq\t#0, %d0
\tmove.w\t(6,%a0), %d0
\tmove.l\t(8,%sp), %a0
\tmove.l\t%d0, (8,%a0)
\trts
\t.size\tzext_16_32_disp, .Lfunc_end0-zext_16_32_disp
anyext_8_16_volatile:                   ; @anyext_8_16_volatile
\tmove.l\t(4,%sp), %a0
\tmove.b\t(%a0), %d0
\tlsl.w\t#8, %d0
\trts
\t.size\tanyext_8_16_volatile, .Lfunc_end1-anyext_8_16_volatile
";

    #[test]
    fn widened_loads_are_reported() {
        let both = vec!["zext_16_32_disp", "anyext_8_16_volatile"];
        assert_eq!(widened(LOADS, WIDENED), Ok(both.clone()));
        assert_eq!(widened(LOADS, NARROW), Ok(vec![]));
        // A function without any memory read, or absent, proves nothing.
        assert_eq!(widened(LOADS, ""), Ok(both));
    }

    #[test]
    fn a_narrow_memory_to_memory_move_is_a_fault() {
        let copy = NARROW.replace("(6,%a0), %d0", "(6,%a0), (8,%a1)");
        assert_eq!(widened(LOADS, &copy), Ok(vec!["zext_16_32_disp"]));
    }

    #[test]
    fn every_function_of_the_load_example_has_a_narrow_size() {
        let example = include_str!("../../llvm/extending-load.ll");
        // 2 extensions x 3 pairs of sizes x 4 variants, and 3 any-extending loads.
        assert_eq!(narrow_loads(example).map(|f| f.len()), Ok(27));
        assert!(narrow_loads("define void @f(ptr %p) {").is_err());
        assert!(narrow_loads("").is_err());
    }

    #[test]
    fn arguments() {
        let parse = |a: &[&str]| parse_args(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        let build = |jobs| {
            Some(Args::Build {
                dir: "d".into(),
                jobs,
            })
        };
        assert_eq!(parse(&["d"]), build(None));
        assert_eq!(parse(&["--jobs", "3", "d"]), build(Some(3)));
        assert_eq!(parse(&["d", "--jobs", "3"]), build(Some(3)));
        assert_eq!(
            parse(&["--check", "l"]),
            Some(Args::Check { llc: "l".into() })
        );
        assert_eq!(parse(&["--jobs", "0", "d"]), None);
        assert_eq!(parse(&["--check"]), None);
        assert_eq!(parse(&[]), None);
    }
}
