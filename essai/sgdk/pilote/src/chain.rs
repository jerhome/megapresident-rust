//! Builds the bench: resources, generated declarations, Rust object, ROMs.

use crate::control::{Checks, resources};
use crate::names::VALUES;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const TARGET: &str = "m68k-unknown-none-elf";
const RESOURCES: [&str; 5] = ["gfx_ui", "gfx_art", "gfx_map", "snd_audio", "snd_voice"];
/// Exception entry points of the SGDK boot code: reaching one is a crash.
const EXCEPTIONS: [&str; 10] = [
    "_Bus_Error",
    "_Address_Error",
    "_Illegal_Instruction",
    "_Zero_Divide",
    "_Chk_Instruction",
    "_Trapv_Instruction",
    "_Privilege_Violation",
    "_Line_1010_Emulation",
    "_Line_1111_Emulation",
    "_Error_Exception",
];

pub struct Chain {
    root: PathBuf,
    pub sources: PathBuf,
    pub out: PathBuf,
    /// Tree given to SGDK: `res/`, `src/`, `tools/sgdk_os.mk`.
    stage: PathBuf,
    reference: PathBuf,
    image: String,
    llc: String,
    pub blastem: PathBuf,
    pub provisional: bool,
}

pub struct Object {
    pub path: PathBuf,
    pub scan: bool,
    pub pc16: usize,
    pub undefined: Vec<String>,
    /// Global symbols defined besides the exports of the bench.
    pub builtins: Vec<String>,
}

pub struct Rom {
    pub path: PathBuf,
    pub text: u32,
    pub ram: u32,
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    let dir = path.parent().unwrap_or(path);
    std::fs::create_dir_all(dir)
        .and_then(|()| std::fs::write(path, text))
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn remove(path: &Path) -> Result<(), String> {
    match std::fs::remove_dir_all(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("{}: {e}", path.display()))
        }
        _ => Ok(()),
    }
}

fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("{} -> {}: {e}", from.display(), to.display());
    std::fs::create_dir_all(to).map_err(fail)?;
    for entry in std::fs::read_dir(from).map_err(fail)? {
        let path = entry.map_err(fail)?.path();
        let target = to.join(path.file_name().unwrap_or_default());
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n != "target") {
                copy_tree(&path, &target)?;
            }
        } else {
            std::fs::copy(&path, &target).map_err(fail)?;
        }
    }
    Ok(())
}

/// Every file `*lto.after-restriction.bc` below a directory.
fn bitcode(dir: &Path, found: &mut Vec<PathBuf>) {
    for path in std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
    {
        if path.is_dir() {
            bitcode(&path, found);
        } else if path.to_string_lossy().ends_with("lto.after-restriction.bc") {
            found.push(path);
        }
    }
}

fn run(command: &mut Command) -> Result<Output, String> {
    command
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("{command:?}: {e}"))
}

fn succeed(command: &mut Command) -> Result<String, String> {
    let output = run(command)?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(format!("{command:?}: {}", output.status))
    }
}

/// `nm` listing of a ROM.
pub struct Symbols<'a>(&'a str);

impl<'a> Symbols<'a> {
    pub fn parse(listing: &'a str) -> Self {
        Symbols(listing)
    }

    /// LTO renames symbols with suffixes (`joyState.lto_priv.0`).
    pub fn find(&self, name: &str) -> Result<u32, String> {
        self.0
            .lines()
            .find_map(|l| {
                let mut fields = l.split_whitespace();
                let address = fields.next()?;
                let symbol = fields.next_back()?;
                (symbol.split('.').next() == Some(name))
                    .then(|| u32::from_str_radix(address, 16).ok())?
                    .map(|a| a & 0xFF_FFFF)
            })
            .ok_or(format!("symbole {name} absent de la ROM"))
    }

    pub fn exceptions(&self) -> Vec<(u32, &'static str)> {
        EXCEPTIONS
            .iter()
            .filter_map(|n| Some((self.find(n).ok()?, *n)))
            .collect()
    }
}

impl Chain {
    pub fn new(provisional: bool) -> Result<Self, String> {
        let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let sources = sources.canonicalize().map_err(|e| e.to_string())?;
        let root = sources.join("../..");
        let root = root.canonicalize().map_err(|e| e.to_string())?;
        let env = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        let image = match env("SGDK_IMAGE") {
            Some(image) => image,
            None => read(&root.join("Makefile"))?
                .lines()
                .find_map(|l| l.strip_prefix("SGDK_IMAGE ?= "))
                .ok_or("SGDK_IMAGE absent du Makefile")?
                .to_string(),
        };
        let llc = env("LLC").unwrap_or_else(|| {
            let home = env("HOME").unwrap_or_default();
            format!("{home}/.local/opt/llvm-m68k/bin/llc")
        });
        let out = root.join("out/essai-sgdk");
        Ok(Chain {
            stage: out.join("rom"),
            reference: root.join(env("REF_DIR").unwrap_or_else(|| "out/ref".into())),
            blastem: env("BLASTEM").map_or_else(
                || root.join("../mega-president/tools/blastem64-0.6.2/blastem"),
                PathBuf::from,
            ),
            out,
            sources,
            root,
            image,
            llc,
            provisional,
        })
    }

    /// Command in the SGDK image, `dir` mounted on /src.
    fn docker(&self, dir: &Path, entrypoint: &str) -> Result<Command, String> {
        let mut c = Command::new("docker");
        c.args(["run", "--rm", "-e", "HOME=/tmp", "-w", "/src", "-v"])
            .arg(format!("{}:/src", dir.display()));
        // Same variable as scripts/lib.sh: set but empty, no -u.
        let user = match std::env::var("SGDK_DOCKER_USER") {
            Ok(user) => user,
            Err(_) => {
                let id = |flag| succeed(Command::new("id").arg(flag));
                format!("{}:{}", id("-u")?.trim(), id("-g")?.trim())
            }
        };
        if !user.is_empty() {
            c.args(["-u", &user]);
        }
        c.args(["--entrypoint", entrypoint, &self.image]);
        Ok(c)
    }

    /// Copies what the ROM takes from the reference, and has rescomp write the headers of the resources.
    fn stage(&self) -> Result<(), String> {
        let stamp = self.stage.join("reference.txt");
        let commit = read(&self.reference.join(".ref_commit"))
            .map_err(|e| format!("{e} (lancer make ref, ou donner REF_DIR)"))?;
        let want = format!("{} {commit}", self.reference.display());
        if read(&stamp).is_ok_and(|s| s == want) {
            return Ok(());
        }
        remove(&self.stage)?;
        for dir in ["res", "src/boot"] {
            copy_tree(&self.reference.join(dir), &self.stage.join(dir))?;
        }
        let makefile = "tools/sgdk_os.mk";
        write(
            &self.stage.join(makefile),
            &read(&self.reference.join(makefile))?,
        )?;
        succeed(
            self.docker(&self.stage, "make")?
                .args(["-f", makefile])
                .args(RESOURCES.map(|r| format!("res/{r}.rs"))),
        )?;
        write(&stamp, &want)
    }

    /// Generated files next to a copy of the sources (`include!` of `sgdk-sys/src/lib.rs`).
    fn generated(sources: &Path) -> PathBuf {
        sources.join("../../out/essai-sgdk/gen")
    }

    /// Writes the generated Rust, then has GCC compare the declarations with the headers. `Ok(false)`: they differ.
    pub fn generate(&self, sources: &Path) -> Result<bool, String> {
        self.stage()?;
        let mut text = String::from(
            "// Generated from the headers of rescomp: constants in ROM, hence `safe`.\n\
             unsafe extern \"C\" {\n",
        );
        let mut count = 0;
        for name in RESOURCES {
            count += resources(&read(&self.stage.join(format!("res/{name}.h")))?, &mut text)?;
        }
        text.push_str("}\n");
        let gen_dir = Self::generated(sources);
        write(&gen_dir.join("res.rs"), &text)?;

        let mut checks = Checks::default();
        let source = |file: &str| read(&sources.join(file));
        let parsed = checks
            .declarations(&source("sgdk-sys/src/ffi.rs")?)
            .and_then(|()| checks.constants(&source("sgdk-sys/src/macros.rs")?))
            .and_then(|()| checks.declarations(&source("banc/src/c_api.rs")?))
            .and_then(|()| checks.exports(&source("banc/src/lib.rs")?));
        if let Err(e) = parsed {
            println!("        contrôle : {e}");
            return Ok(false);
        }
        write(&gen_dir.join("layout.rs"), &checks.rust)?;
        let control = format!(
            "// Generated by essai/sgdk/pilote.\n#include \"banc.h\"\n{}\
             _Static_assert(BENCH_VALUES == {}, \"BENCH_VALUES\");\n",
            checks.c,
            VALUES.len()
        );
        write(&self.out.join("control/control.c"), &control)?;
        write(
            &self.out.join("control/banc.h"),
            &read(&sources.join("rom/src/banc.h"))?,
        )?;
        let gcc = run(self
            .docker(&self.out.join("control"), "m68k-elf-gcc")?
            // -Wall -Werror: an unknown name used as a type must not pass as a warning.
            .args([
                "-m68000",
                "-fms-extensions",
                "-fno-builtin",
                "-DSGDK_GCC",
                "-Wall",
                "-Werror",
            ])
            .args(["-I/sgdk/inc", "-I/sgdk/res", "-fsyntax-only", "control.c"]))?;
        println!(
            "contrôle : {} déclarations, {count} ressources, GCC {}",
            checks.count,
            if gcc.status.success() {
                "d'accord"
            } else {
                "en désaccord"
            }
        );
        Ok(gcc.status.success())
    }

    /// Empties the layout assertions of a faulty copy, which would stop its build.
    pub fn clear_layout(&self) -> Result<(), String> {
        write(&Self::generated(&self.copy()).join("layout.rs"), "")
    }

    fn copy(&self) -> PathBuf {
        self.out.join("faute/essai/sgdk")
    }

    /// Copy of the sources with replacements, each found exactly once.
    pub fn faulty_copy(&self, edits: &[(&str, &str, &str)]) -> Result<PathBuf, String> {
        let copy = self.copy();
        remove(&copy)?;
        copy_tree(&self.sources, &copy)?;
        for (file, from, to) in edits {
            let text = read(&copy.join(file))?;
            if text.matches(from).count() != 1 {
                return Err(format!("{file} : « {from} » n'y est pas une fois"));
            }
            write(&copy.join(file), &text.replace(from, to))?;
        }
        Ok(copy)
    }

    fn check_llc(&self) -> Result<(), String> {
        let want = read(&self.root.join("tools/llvm-commit"))?;
        let have = read(&Path::new(&self.llc).with_file_name("LLVM_COMMIT")).unwrap_or_default();
        if want.trim() == have.trim() {
            return Ok(());
        }
        let text = format!(
            "llc {} : LLVM_COMMIT « {} », attendu {}",
            self.llc,
            have.trim(),
            want.trim()
        );
        if self.provisional {
            println!("PROVISOIRE : {text}");
            Ok(())
        } else {
            Err(format!("{text} (--provisoire pour une mise au point)"))
        }
    }

    /// `banc` for the 68000: the steps of `cargo xtask core68k`, which only builds the packages of the main workspace.
    pub fn library(&self, sources: &Path) -> Result<Object, String> {
        self.check_llc()?;
        let target = self.out.join("target");
        let release = target.join(TARGET).join("release");
        // Deterministic input: rustc must run again and leave exactly one merged module.
        let mut found = Vec::new();
        bitcode(&release, &mut found);
        for file in found.drain(..) {
            std::fs::remove_file(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        }
        let cargo = |command: &str| {
            let mut c = Command::new("cargo");
            c.current_dir(sources)
                .args([command, "--release", "-p", "banc", "--target", TARGET])
                .arg("--target-dir")
                .arg(&target);
            c
        };
        // Both crates: Cargo takes those of a faulty copy, more recent, for those of the real sources.
        succeed(cargo("clean").args(["-q", "-p", "sgdk-sys"]))?;
        succeed(cargo("rustc").args([
            "-q",
            "-j2",
            "-Zbuild-std=core",
            "--crate-type=staticlib",
            "--",
            "-C",
            "save-temps",
        ]))?;
        bitcode(&release, &mut found);
        let [module] = &found[..] else {
            return Err(format!(
                "un seul module LTO attendu, {} trouvés",
                found.len()
            ));
        };
        let sysroot = succeed(
            Command::new("rustc")
                .args(["--print", "sysroot"])
                .current_dir(&self.root),
        )?;
        let version = succeed(Command::new("rustc").arg("-vV").current_dir(&self.root))?;
        let host = version
            .lines()
            .find_map(|l| l.strip_prefix("host: "))
            .ok_or("rustc -vV : hôte absent")?;
        let tools = Path::new(sysroot.trim()).join(format!("lib/rustlib/{host}/bin"));
        let (merged, object) = (self.out.join("lto.bc"), self.out.join("banc.o"));
        let archive = self.out.join("libbanc.a");
        succeed(
            Command::new(tools.join("opt"))
                .arg("-passes=lto<O2>")
                .arg(module)
                .arg("-o")
                .arg(&merged),
        )?;
        succeed(
            Command::new(&self.llc)
                .current_dir(&self.root)
                .args([&format!("-mtriple={TARGET}"), "-mcpu=M68000", "-O2"])
                .args(["-code-model=medium", "-relocation-model=static"])
                .args(["-filetype=obj", "-function-sections", "-data-sections"])
                .arg(&merged)
                .arg("-o")
                .arg(&object),
        )?;
        let _ = std::fs::remove_file(&archive);
        succeed(
            Command::new(tools.join("llvm-ar"))
                .arg("rcs")
                .args([&archive, &object]),
        )?;

        let listing = succeed(self.docker(&self.out, "m68k-elf-objdump")?.args([
            "-d",
            "-m68000",
            "libbanc.a",
        ]))?;
        let checks = crate::scan68k::Checks {
            long_branches: true,
            ccr_clobber: true,
        };
        let findings = crate::scan68k::check_listing(&listing, checks)
            .map_err(|e| format!("scan68k : {e}"))?;
        for finding in &findings {
            println!("{finding}");
        }
        let relocations = succeed(
            self.docker(&self.out, "m68k-elf-objdump")?
                .args(["-r", "banc.o"]),
        )?;
        let symbols = succeed(
            self.docker(&self.out, "m68k-elf-nm")?
                .args(["-g", "banc.o"]),
        )?;
        let mut undefined = Vec::new();
        let mut builtins = Vec::new();
        for l in symbols.lines() {
            let fields: Vec<_> = l.split_whitespace().collect();
            match fields[..] {
                ["U", name] => undefined.push(name.to_string()),
                [_, _, name] if !name.starts_with("bench_") => builtins.push(name.to_string()),
                _ => {}
            }
        }
        Ok(Object {
            path: archive,
            scan: findings.is_empty(),
            pc16: relocations.matches("R_68K_PC16").count(),
            undefined,
            builtins,
        })
    }

    /// ROM of one side; the C one without library.
    pub fn rom(&self, name: &str, library: Option<&Path>) -> Result<Rom, String> {
        copy_tree(&self.sources.join("rom/src"), &self.stage.join("src"))?;
        let path = self.out.join(format!("{name}.bin"));
        let mut build = Command::new(self.root.join("scripts/build_rom.sh"));
        build
            .current_dir(&self.root)
            .args([&self.stage, &path])
            .arg(format!("-DBANC_RUST={}", library.is_some() as u8));
        if let Some(library) = library {
            let to = self.stage.join("libbanc.a");
            std::fs::copy(library, &to).map_err(|e| format!("{}: {e}", to.display()))?;
            // libmd after the Rust objects, whose calls it resolves.
            build.arg("/src/libbanc.a /sgdk/lib/libmd.a");
        }
        succeed(&mut build)?;
        let listing = read(&path.with_extension("sym"))?;
        let symbols = Symbols::parse(&listing);
        Ok(Rom {
            path,
            text: symbols.find("_etext")?,
            ram: symbols.find("_bend")?,
        })
    }

    /// Three captures of each ROM, once its image no longer changes.
    pub fn captures(&self) -> Result<bool, String> {
        let mut shots = Vec::new();
        for i in 1..=3 {
            for side in ["c", "rust"] {
                let png = self.out.join(format!("shots/{side}_{i}.png"));
                succeed(
                    Command::new(self.root.join("scripts/run_rom.sh"))
                        .current_dir(&self.root)
                        .arg(self.out.join(format!("{side}.bin")))
                        .arg(&png)
                        .arg("12"),
                )?;
                shots.push(png);
            }
        }
        let mut same = true;
        for shot in &shots[1..] {
            // `compare` writes the number of pixels on stderr; status 0 only for identical images.
            let output = Command::new("compare")
                .args(["-metric", "AE"])
                .args([&shots[0], shot])
                .arg("null:")
                .output()
                .map_err(|e| format!("compare : {e}"))?;
            println!(
                "{} : {} pixel(s) différent(s)",
                shot.display(),
                String::from_utf8_lossy(&output.stderr).trim()
            );
            same &= output.status.success();
        }
        println!(
            "captures : {}",
            if same { "identiques" } else { "DIFFÉRENTES" }
        );
        Ok(same)
    }
}
