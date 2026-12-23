//! `cargo xtask banc68k`: differential bench on the emulated 68000 (ADR 0007, `crates/mp-bench68k`).
//!
//! 1. ROM: SGDK boot, C reference compiled by the GCC of SGDK with its symbols renamed `ref_*`, the bench, and
//!    `libmpcore.a`, the very object linked into the game ROM.
//! 2. One BlastEm per module, headless and at full speed (`-b`, fast 68000 clock), driven through its GDB stub (`-D`).
//! 3. The verdict is read in RAM at each tick of the ROM (one vertical interrupt out of 64: a stop costs more than
//!    the emulation of a frame). A crash, an endless loop or an emulator that dies is a failure, never a success.

use crate::gdb::{Error, Gdb};
use crate::report::{
    ByteDiff, GREEN, MAGIC, MAX_DIFFS, MODULES, NAMES, OUT_FLAG, RED, REPORT_SIZE, Report,
    min_cases,
};
use std::mem::offset_of;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub const USAGE: &str = "cargo xtask banc68k [--lib LIBMPCORE.a | --rom ROM.bin] [MODULE...]
      LIBMPCORE.a : bibliothèque testée (défaut out/libmpcore.a, faite par make core68k)
      ROM.bin : rejoue une ROM du banc déjà construite (ROM.sym à côté), sans rien compiler
      environnement : LLC (llc épinglé), REF_DIR (défaut out/ref), BLASTEM, BANC_TIMEOUT (secondes par module, 300)";

/// Exception entry points of the SGDK boot code: reaching one is a crash.
pub(crate) const EXCEPTIONS: [&str; 10] = [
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

/// 68000 at the master clock instead of a seventh of it: same instructions, but far fewer video lines and sound
/// samples to emulate for the same work (3 to 5 times faster). BlastEm has no option for it, only this file.
const BLASTEM_CONFIG: &str = "clocks {\n\tm68k_divider 1\n\tmax_cycles 3420\n}\n";

/// Emulators at a time, no more: each one keeps a core busy.
const EMULATORS: usize = 2;

/// Modules started first, slowest first (measured on 2026-12-23): a long one started last would run alone. It only
/// changes the duration; a module absent from the list runs after them.
const SLOWEST: [&str; 6] = [
    "sim",
    "regions",
    "budget",
    "senate",
    "events",
    "institutions",
];

struct Options {
    lib: PathBuf,
    rom: Option<PathBuf>,
    modules: Vec<usize>,
}

fn options(args: &[String]) -> Result<Options, String> {
    let mut lib = None;
    let mut rom = None;
    let mut modules = Vec::new();
    let mut args = args.iter();
    while let Some(a) = args.next() {
        if a == "--lib" {
            lib = Some(args.next().ok_or("--lib: chemin manquant")?.into());
        } else if a == "--rom" {
            rom = Some(args.next().ok_or("--rom: chemin manquant")?.into());
        } else if let Some(i) = MODULES.iter().position(|m| m == a) {
            modules.push(i);
        } else {
            return Err(format!(
                "{a} : ni option ni module du banc ({}) ; un module traduit doit y être ajouté\nusage : {USAGE}",
                MODULES.join(", ")
            ));
        }
    }
    if rom.is_some() && lib.is_some() {
        return Err("--rom rejoue une ROM déjà liée : --lib serait ignoré".into());
    }
    if modules.is_empty() {
        modules = (0..MODULES.len()).collect();
    }
    Ok(Options {
        lib: lib.unwrap_or_else(|| "out/libmpcore.a".into()),
        rom,
        modules,
    })
}

/// `Ok(true)` if every module is green.
pub fn main(args: &[String]) -> Result<bool, String> {
    let options = options(args)?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let blastem = std::env::var_os("BLASTEM").map_or_else(
        || root.join("../mega-president/tools/blastem64-0.6.2/blastem"),
        PathBuf::from,
    );
    if !blastem.is_file() {
        return Err(format!("BlastEm introuvable : {}", blastem.display()));
    }
    let timeout = match std::env::var("BANC_TIMEOUT") {
        Ok(s) => s
            .parse()
            .map_err(|_| format!("BANC_TIMEOUT invalide : {s}"))?,
        Err(_) => 300,
    };
    let rom = match options.rom {
        Some(rom) => {
            println!(
                "banc68k: {} rejouée telle quelle (ni REF_DIR ni bibliothèque relus)",
                rom.display()
            );
            rom
        }
        None => {
            let start = Instant::now();
            let rom = build(&root, &options.lib)?;
            println!("banc68k: ROM construite ({} s)", start.elapsed().as_secs());
            rom
        }
    };
    let text = read(&rom.with_extension("sym"))?;
    let symbols = Symbols::parse(&text)?;
    let home = root.join("out/banc68k/home");
    write_config(&home)?;
    let timeout = Duration::from_secs(timeout);
    let mut green = true;
    let finished = run_queue(
        &slowest_first(&options.modules),
        |module| {
            let start = Instant::now();
            let outcome = play(&blastem, &rom, &home, &symbols, module, timeout)?;
            Ok((outcome, start.elapsed()))
        },
        |module, (outcome, time)| {
            println!("{}", describe(module, &outcome, time));
            green &= matches!(outcome, Outcome::Green(_));
        },
    )?;
    if finished != options.modules.len() {
        return Err(format!(
            "{finished} verdicts pour {} modules",
            options.modules.len()
        ));
    }
    println!("VERDICT : {}", if green { "VERT" } else { "ROUGE" });
    Ok(green)
}

/// `modules` with those of [`SLOWEST`] in front, the others in their order.
fn slowest_first(modules: &[usize]) -> Vec<usize> {
    let mut modules = modules.to_vec();
    modules.sort_by_key(|&m| {
        SLOWEST
            .iter()
            .position(|&name| name == MODULES[m])
            .unwrap_or(SLOWEST.len())
    });
    modules
}

/// Runs `job` on every module, [`EMULATORS`] at a time: a free place takes the next module at once. `done` gets each
/// result as it comes. The first error (or panic) of a job stops the queue once the running ones are finished.
/// Returns the number of results given to `done`.
fn run_queue<T: Send>(
    modules: &[usize],
    job: impl Fn(usize) -> Result<T, String> + Sync,
    mut done: impl FnMut(usize, T),
) -> Result<usize, String> {
    let next = AtomicUsize::new(0);
    let (send, results) = mpsc::channel();
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..EMULATORS)
            .map(|_| {
                let (next, job, send) = (&next, &job, send.clone());
                scope.spawn(move || {
                    while let Some(&module) = modules.get(next.fetch_add(1, Ordering::Relaxed)) {
                        if send.send((module, job(module))).is_err() {
                            break;
                        }
                    }
                })
            })
            .collect();
        drop(send);
        let mut finished = 0;
        let mut error = None;
        for (module, result) in results {
            match result {
                Ok(value) => {
                    finished += 1;
                    done(module, value);
                }
                Err(e) => {
                    next.store(modules.len(), Ordering::Relaxed);
                    error.get_or_insert(e);
                }
            }
        }
        for worker in workers {
            if worker.join().is_err() {
                error.get_or_insert_with(|| "pilote interrompu (panique)".into());
            }
        }
        error.map_or(Ok(finished), Err)
    })
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// `HOME` of the emulator, so that the player's own configuration is neither read nor touched.
fn write_config(home: &Path) -> Result<(), String> {
    let dir = home.join(".config/blastem");
    std::fs::create_dir_all(&dir)
        .and_then(|()| std::fs::write(dir.join("blastem.cfg"), BLASTEM_CONFIG))
        .map_err(|e| format!("{}: {e}", dir.display()))
}

fn copy(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::copy(from, to)
        .map(|_| ())
        .map_err(|e| format!("{} -> {}: {e}", from.display(), to.display()))
}

fn status(command: &mut Command) -> Result<(), String> {
    match command.status() {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("{command:?}: {s}")),
        Err(e) => Err(format!("{command:?}: {e}")),
    }
}

/// `-D` options renaming the exported symbols of the translated modules (`symbols.txt`).
fn renames() -> String {
    NAMES.map(|(_, s)| format!("-D{s}=ref_{s}")).join(" ")
}

/// Stages the sources in `out/banc68k/rom` and builds `out/banc68k/rom.bin` (and `rom.sym`).
fn build(root: &Path, lib: &Path) -> Result<PathBuf, String> {
    let out = root.join("out/banc68k");
    let stage = out.join("rom");
    let reference = root.join(std::env::var("REF_DIR").unwrap_or_else(|_| "out/ref".into()));
    if stage.exists() {
        std::fs::remove_dir_all(&stage).map_err(|e| format!("{}: {e}", stage.display()))?;
    }
    for dir in ["src/sim", "src/content", "tools"] {
        let to = stage.join(dir);
        std::fs::create_dir_all(&to).map_err(|e| format!("{}: {e}", to.display()))?;
        if dir == "tools" {
            continue;
        }
        let from = reference.join(dir);
        let entries = std::fs::read_dir(&from)
            .map_err(|e| format!("{}: {e} (lancer make ref)", from.display()))?;
        for entry in entries {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.is_file() {
                copy(&path, &to.join(path.file_name().unwrap_or_default()))?;
            }
        }
    }
    copy(
        &reference.join("tools/sgdk_os.mk"),
        &stage.join("tools/sgdk_os.mk"),
    )?;
    copy(lib, &stage.join("libmpcore.a"))?;
    let bench = out.join("libmpbench.a");
    // Always through the pinned llc: the bench must be sound even when the tested library is not (counter-proof).
    let llc = std::env::var("LLC").unwrap_or_default();
    if llc.is_empty() {
        return Err("LLC non défini : le banc se compile avec le llc épinglé (ADR 0007)".into());
    }
    status(
        Command::new(root.join("scripts/core68k.sh"))
            .arg(&bench)
            .args([llc.as_str(), "mp-bench68k"])
            .current_dir(root),
    )?;
    copy(&bench, &stage.join("libmpbench.a"))?;
    let rom = out.join("rom.bin");
    status(
        Command::new(root.join("scripts/build_rom.sh"))
            .args([&stage, &rom])
            .arg(renames())
            // libmd first (it asks for `main`, given by the bench), and last (runtime of the Rust objects).
            .arg("/sgdk/lib/libmd.a /src/libmpbench.a /src/libmpcore.a /sgdk/lib/libmd.a")
            .current_dir(root),
    )?;
    Ok(rom)
}

/// Addresses used by the driver, from the `nm` listing of the ROM.
#[derive(Debug, PartialEq, Eq)]
struct Symbols {
    run: u32,
    modules: u32,
    report: u32,
    tick: u32,
    exceptions: Vec<(u32, &'static str)>,
}

impl Symbols {
    fn parse(listing: &str) -> Result<Self, String> {
        let find = |name: &str| {
            listing.lines().find_map(|l| {
                let mut fields = l.split_whitespace();
                let address = fields.next()?;
                (fields.next_back() == Some(name))
                    .then(|| u32::from_str_radix(address, 16).ok())?
                    .map(|a| a & 0xFF_FFFF)
            })
        };
        let need =
            |name: &str| find(name).ok_or(format!("symbole {name} absent de la ROM du banc"));
        let exceptions: Vec<_> = EXCEPTIONS
            .iter()
            .filter_map(|n| Some((find(n)?, *n)))
            .collect();
        if exceptions.is_empty() {
            return Err("aucun point d'entrée d'exception de SGDK dans la ROM du banc".into());
        }
        Ok(Symbols {
            run: need("mp_bench_run")?,
            modules: need("mp_bench_modules")?,
            report: need("mp_bench_report")?,
            tick: need("mp_bench_tick")?,
            exceptions,
        })
    }
}

enum Outcome {
    Green(Report),
    Red(Report),
    /// Green verdict, but a function (its name) had too few cases (its count): the bench itself is wrong.
    Short(&'static str, u32),
    /// Exception reached (its name) during the case of the report.
    Crash(&'static str, Report),
    /// Time spent with interrupts still running: endless loop, Rust panic, or a bench too slow.
    Hung(Report),
    /// The emulator stopped or went silent.
    Lost(Error),
}

/// Kills the emulator in every case.
pub(crate) struct Emulator(pub(crate) Child);

impl Drop for Emulator {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn play(
    blastem: &Path,
    rom: &Path,
    home: &Path,
    symbols: &Symbols,
    module: usize,
    timeout: Duration,
) -> Result<Outcome, String> {
    let mut emulator = Command::new(blastem)
        // Headless, no speed limit; the frame count is only a far limit, `timeout` rules.
        .args(["-r", "E", "-D", "-b", "1000000000"])
        .arg(rom)
        .env("HOME", home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map(Emulator)
        .map_err(|e| format!("{}: {e}", blastem.display()))?;
    let (Some(stdin), Some(stdout)) = (emulator.0.stdin.take(), emulator.0.stdout.take()) else {
        return Err("entrée ou sortie de BlastEm indisponible".into());
    };
    let mut gdb = Gdb::new(stdin, stdout);
    Ok(watch(&mut gdb, symbols, module, timeout).unwrap_or_else(Outcome::Lost))
}

/// Selects the module, then follows the run from one breakpoint to the next until a verdict.
fn watch(
    gdb: &mut Gdb,
    symbols: &Symbols,
    module: usize,
    timeout: Duration,
) -> Result<Outcome, Error> {
    let deadline = Instant::now() + timeout;
    // Beyond the deadline, one more tick is given to name the culprit.
    let limit = deadline + Duration::from_secs(10).min(timeout);
    for (address, _) in &symbols.exceptions {
        gdb.breakpoint(*address)?;
    }
    gdb.breakpoint(symbols.run)?;
    loop {
        gdb.resume(limit)?;
        let pc = gdb.pc()?;
        if pc == symbols.run {
            break;
        }
        if symbols.exceptions.iter().any(|(a, _)| *a == pc) {
            return Err(Error::Broken(format!(
                "exception before the bench (pc {pc:06x})"
            )));
        }
    }
    gdb.write_u16(symbols.modules, 1 << module)?;
    gdb.breakpoint(symbols.tick)?;
    loop {
        gdb.resume(limit)?;
        let pc = gdb.pc()?;
        if let Some((_, name)) = symbols.exceptions.iter().find(|(a, _)| *a == pc) {
            return Ok(Outcome::Crash(name, fetch(gdb, symbols)?));
        }
        let report = fetch(gdb, symbols)?;
        match (report.magic, report.verdict) {
            (MAGIC, GREEN) => return Ok(green(module, report)),
            (MAGIC, RED) => return Ok(Outcome::Red(report)),
            _ if Instant::now() >= deadline => return Ok(Outcome::Hung(report)),
            _ => {}
        }
    }
}

/// A green verdict counts only if every function of the module had its cases.
fn green(module: usize, report: Report) -> Outcome {
    let short = NAMES
        .iter()
        .zip(report.calls)
        .find(|((m, function), n)| *m == MODULES[module] && *n < min_cases(function));
    match short {
        Some(((_, function), n)) => Outcome::Short(function, n),
        None => Outcome::Green(report),
    }
}

fn fetch(gdb: &mut Gdb, symbols: &Symbols) -> Result<Report, Error> {
    Ok(decode(&gdb.read(symbols.report, REPORT_SIZE)?))
}

/// Report as stored by the 68000 (big-endian); same offsets as on the PC, checked in `report.rs`.
fn decode(bytes: &[u8]) -> Report {
    let u16_at = |o: usize| u16::from_be_bytes([bytes[o], bytes[o + 1]]);
    let u32_at = |o: usize| (u16_at(o) as u32) << 16 | u16_at(o + 2) as u32;
    let mut r = Report::new();
    r.magic = u32_at(offset_of!(Report, magic));
    r.verdict = u16_at(offset_of!(Report, verdict));
    r.func = u16_at(offset_of!(Report, func));
    r.case = u32_at(offset_of!(Report, case));
    r.args = std::array::from_fn(|i| u32_at(offset_of!(Report, args) + 4 * i));
    r.ret_c = u32_at(offset_of!(Report, ret_c));
    r.ret_rust = u32_at(offset_of!(Report, ret_rust));
    r.n_diffs = u32_at(offset_of!(Report, n_diffs));
    r.diffs = std::array::from_fn(|i| {
        let o = offset_of!(Report, diffs) + size_of::<ByteDiff>() * i;
        ByteDiff {
            offset: u16_at(o),
            before: bytes[o + 2],
            c: bytes[o + 3],
            rust: bytes[o + 4],
            pad: 0,
        }
    });
    r.calls = std::array::from_fn(|i| u32_at(offset_of!(Report, calls) + 4 * i));
    r
}

fn describe(module: usize, outcome: &Outcome, time: Duration) -> String {
    let name = MODULES[module];
    let culprit = |r: &Report| {
        if r.magic != MAGIC {
            return "\n  aucun cas commencé".to_string();
        }
        let function = NAMES
            .get(r.func as usize)
            .map_or("fonction inconnue", |n| n.1);
        let [a, b, c] = r.args;
        format!(
            "\n  {function}, cas n° {}, entrées {a:#x} {b:#x} {c:#x}",
            r.case
        )
    };
    let detail = match outcome {
        Outcome::Green(r) => {
            let cases: u32 = r.calls.iter().sum();
            return format!("{name:<10} VERT   {cases} cas, {:.1} s", time.as_secs_f32());
        }
        Outcome::Red(r) => {
            let mut s = format!("écart entre le C et Rust{}", culprit(r));
            if r.ret_c != r.ret_rust {
                s += &format!("\n  retour : C {:#x}, Rust {:#x}", r.ret_c, r.ret_rust);
            }
            for d in r.diffs.iter().take((r.n_diffs as usize).min(MAX_DIFFS)) {
                let area = if d.offset & OUT_FLAG != 0 {
                    "sortie, "
                } else {
                    ""
                };
                s += &format!(
                    "\n  {area}octet {} : avant {:#04x}, C {:#04x}, Rust {:#04x}",
                    d.offset & !OUT_FLAG,
                    d.before,
                    d.c,
                    d.rust
                );
            }
            if r.n_diffs as usize > MAX_DIFFS {
                s += &format!("\n  ... {} octets différents au total", r.n_diffs);
            }
            s
        }
        Outcome::Short(function, n) => format!(
            "banc incomplet\n  {function} : {n} cas, {} exigés",
            min_cases(function)
        ),
        Outcome::Crash(exception, r) => format!("plantage ({exception}){}", culprit(r)),
        Outcome::Hung(r) => format!(
            "délai dépassé (boucle, panique ou banc trop lent){}",
            culprit(r)
        ),
        Outcome::Lost(e) => format!("émulateur perdu : {e}"),
    };
    format!(
        "{name:<10} ROUGE  {detail}\n  ({:.1} s)",
        time.as_secs_f32()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::{Func, RANDOM_CASES};
    use std::io::{Read, Write};

    const LISTING: &str = "00000200 T _start\n00000300 t _Address_Error\n00000310 t _Zero_Divide\n\
                           00000400 T _VINT\n00001000 T mp_bench_run\n00001100 T mp_bench_tick\n\
                           e0ff0100 D mp_bench_modules\ne0ff0200 B mp_bench_report\n";
    const REPORT_AT: usize = 0x200;
    const CALLS_AT: usize = offset_of!(Report, calls);

    fn func(name: &str) -> u16 {
        Func::named(name).0
    }

    fn effects() -> usize {
        MODULES.iter().position(|m| *m == "effects").unwrap()
    }

    fn encode(verdict: u16, func: u16, n_diffs: u32) -> Vec<u8> {
        let mut b = MAGIC.to_be_bytes().to_vec();
        b.extend([verdict, func].iter().flat_map(|v| v.to_be_bytes()));
        for v in [42, 6, 0xFFFF_FFFD, 0, 1, 2, n_diffs] {
            b.extend(u32::to_be_bytes(v));
        }
        b.extend([0, 12, 1, 2, 3, 0]);
        b.resize(CALLS_AT, 0);
        for i in 0..NAMES.len() as u32 {
            b.extend((RANDOM_CASES + i).to_be_bytes());
        }
        b
    }

    /// Stand-in for BlastEm: each `c` stops at the next address of `stops`, `report` appears at the last one.
    /// With no stop left it stays silent (`hang`) or closes the connection.
    fn emulator(
        stops: Vec<u32>,
        report: Vec<u8>,
        hang: bool,
    ) -> (Gdb, std::thread::JoinHandle<Vec<u8>>) {
        let (mut commands, to_emulator) = std::io::pipe().unwrap();
        let (from_emulator, mut answers) = std::io::pipe().unwrap();
        let thread = std::thread::spawn(move || {
            let mut ram = vec![0u8; 0x1000];
            let mut stops = stops.into_iter();
            let mut pc = 0;
            let mut buf = [0u8; 512];
            loop {
                let n = commands.read(&mut buf).unwrap();
                if n == 0 {
                    return ram;
                }
                let packet = std::str::from_utf8(&buf[1..n - 3]).unwrap();
                let hex = |s: &str| usize::from_str_radix(s, 16).unwrap();
                let answer = match packet.split_at(1) {
                    // Four exchanges per frame cost three times the emulation itself.
                    ("Z", at) => {
                        assert!(!at.starts_with("0,400,"), "stops at every interrupt");
                        "OK".to_string()
                    }
                    ("c", _) => match stops.next() {
                        Some(next) => {
                            pc = next;
                            if stops.len() == 0 {
                                ram[REPORT_AT..REPORT_AT + report.len()].copy_from_slice(&report);
                            }
                            "S05".to_string()
                        }
                        None if hang => continue,
                        None => return ram,
                    },
                    ("p", "11") => format!("{pc:08X}"),
                    ("m", rest) => {
                        let (a, len) = rest.split_once(',').unwrap();
                        let a = hex(a) & 0xFFFF;
                        ram[a..a + hex(len)]
                            .iter()
                            .map(|b| format!("{b:02X}"))
                            .collect()
                    }
                    ("M", rest) => {
                        let (a, data) = rest.split_once(",2:").unwrap();
                        let a = hex(a) & 0xFFFF;
                        ram[a..a + 2].copy_from_slice(&(hex(data) as u16).to_be_bytes());
                        "OK".to_string()
                    }
                    other => panic!("{other:?}"),
                };
                let sum = answer.bytes().fold(0u8, |s, b| s.wrapping_add(b));
                write!(answers, "+${answer}#{sum:02X}").unwrap();
            }
        });
        (Gdb::new(to_emulator, from_emulator), thread)
    }

    fn follow(stops: &[u32], report: Vec<u8>, hang: bool, timeout_ms: u64) -> (Outcome, Vec<u8>) {
        let symbols = Symbols::parse(LISTING).unwrap();
        let (mut gdb, thread) = emulator(stops.to_vec(), report, hang);
        let outcome = watch(
            &mut gdb,
            &symbols,
            effects(),
            Duration::from_millis(timeout_ms),
        )
        .unwrap_or_else(Outcome::Lost);
        drop(gdb);
        (outcome, thread.join().unwrap())
    }

    #[test]
    fn queue_runs_every_module_once_and_refills_a_free_place() {
        // The first job only ends once the four others are done: pairs would wait for ever.
        let short = std::sync::Barrier::new(2);
        let left = AtomicUsize::new(4);
        let mut seen = Vec::new();
        let finished = run_queue(
            &[7, 1, 2, 3, 4],
            |m| {
                if m == 7 || left.fetch_sub(1, Ordering::SeqCst) == 1 {
                    short.wait();
                }
                Ok(m * 10)
            },
            |m, v| seen.push((m, v)),
        );
        assert_eq!(finished, Ok(5));
        seen.sort_unstable();
        assert_eq!(seen, [(1, 10), (2, 20), (3, 30), (4, 40), (7, 70)]);
    }

    #[test]
    fn queue_reports_errors_and_panics() {
        let modules: Vec<usize> = (0..100).collect();
        let started = AtomicUsize::new(0);
        let job = |m: usize| {
            started.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(5));
            if m == 0 {
                Err("rompu".to_string())
            } else {
                Ok(())
            }
        };
        assert_eq!(run_queue(&modules, job, |_, ()| ()), Err("rompu".into()));
        assert!(started.load(Ordering::SeqCst) < modules.len());
        let panics =
            |m: usize| -> Result<(), String> { if m == 1 { panic!("test") } else { Ok(()) } };
        assert!(run_queue(&[0, 1], panics, |_, ()| ()).is_err());
    }

    #[test]
    fn slowest_modules_start_first_and_none_is_lost() {
        assert!(SLOWEST.iter().all(|name| MODULES.contains(name)));
        let all: Vec<usize> = (0..MODULES.len()).collect();
        let mut order = slowest_first(&all);
        assert_eq!(MODULES[order[0]], "sim");
        order.sort_unstable();
        assert_eq!(order, all);
    }

    #[test]
    fn report_size_matches_the_encoding() {
        assert_eq!(encode(GREEN, 0, 0).len(), REPORT_SIZE);
    }

    #[test]
    fn green_after_a_few_ticks_with_the_module_selected() {
        let (outcome, ram) = follow(
            &[0x1000, 0x1100, 0x1100, 0x1100],
            encode(GREEN, func("sim_apply_effects"), 0),
            false,
            5000,
        );
        let Outcome::Green(r) = &outcome else {
            panic!("{}", describe(effects(), &outcome, Duration::ZERO))
        };
        let last = NAMES.len() - 1;
        assert_eq!(r.calls[last], RANDOM_CASES + last as u32);
        assert_eq!(ram[0x100..0x102], (1u16 << effects()).to_be_bytes());
    }

    #[test]
    fn green_with_too_few_cases_is_a_failure() {
        let mut report = encode(GREEN, func("sim_apply_effects"), 0);
        // `sim_effect_scale`, one case short.
        let at = CALLS_AT + 4 * func("sim_effect_scale") as usize;
        report[at..at + 4].copy_from_slice(&(RANDOM_CASES - 1).to_be_bytes());
        let (outcome, _) = follow(&[0x1000, 0x1100], report, false, 5000);
        let text = describe(effects(), &outcome, Duration::ZERO);
        assert!(text.contains("effects    ROUGE"), "{text}");
        assert!(text.contains("sim_effect_scale : 9999 cas"), "{text}");
    }

    #[test]
    fn a_ready_rom_and_a_library_exclude_each_other() {
        let args = ["--rom", "a.bin", "--lib", "b.a"].map(String::from);
        assert!(options(&args).is_err());
    }

    #[test]
    fn red_names_the_function_the_inputs_and_the_bytes() {
        let (outcome, _) = follow(
            &[0x1000, 0x1100],
            encode(RED, func("sim_apply_effect"), 1),
            false,
            5000,
        );
        assert!(matches!(outcome, Outcome::Red(_)));
        let text = describe(effects(), &outcome, Duration::ZERO);
        for part in [
            "effects    ROUGE",
            "sim_apply_effect, cas n° 42, entrées 0x6 0xfffffffd 0x0",
            "C 0x1, Rust 0x2",
            "octet 12 : avant 0x01, C 0x02, Rust 0x03",
        ] {
            assert!(text.contains(part), "{part:?} missing in:\n{text}");
        }
    }

    #[test]
    fn an_exception_is_a_failure_with_its_culprit() {
        let (outcome, _) = follow(
            &[0x1000, 0x1100, 0x300],
            encode(1, func("sim_apply_effect"), 0),
            false,
            5000,
        );
        let text = describe(effects(), &outcome, Duration::ZERO);
        assert!(
            matches!(outcome, Outcome::Crash("_Address_Error", _)),
            "{text}"
        );
        assert!(text.contains("sim_apply_effect, cas n° 42"), "{text}");
    }

    #[test]
    fn never_green_without_a_verdict() {
        // Ticks go on, the bench never ends.
        let mut stops = vec![0x1100; 200_000];
        stops[0] = 0x1000;
        let (outcome, _) = follow(&stops, encode(1, func("sim_apply_effect"), 0), false, 100);
        assert!(matches!(outcome, Outcome::Hung(_)));
        // Silent emulator, then an emulator that quits.
        let (outcome, _) = follow(&[0x1000, 0x1100, 0x1100], vec![], true, 100);
        assert!(matches!(outcome, Outcome::Lost(Error::Timeout)));
        let (outcome, _) = follow(&[0x1000, 0x1100, 0x1100], vec![], false, 5000);
        assert!(matches!(outcome, Outcome::Lost(Error::Broken(_))));
        // Green value without the magic word.
        let mut report = encode(GREEN, 0, 0);
        report[0] = 0;
        let (outcome, _) = follow(&[0x1000, 0x1100], report, false, 5000);
        assert!(matches!(outcome, Outcome::Lost(_)));
    }

    #[test]
    fn symbols_modules_and_renames() {
        let s = Symbols::parse(LISTING).unwrap();
        assert_eq!((s.report, s.run, s.tick), (0xFF_0200, 0x1000, 0x1100));
        assert!(Symbols::parse("00000400 T _VINT\n00000300 t _Address_Error\n").is_err());
        assert!(options(&["nosuchmodule".into()]).is_err());
        let last = MODULES.len() - 1;
        let one = options(&[MODULES[last].into()]).unwrap();
        assert_eq!(one.modules, [last]);
        let all: Vec<usize> = (0..MODULES.len()).collect();
        assert_eq!(options(&[]).unwrap().modules, all);
        let renames = renames();
        assert!(renames.starts_with("-D"), "{renames}");
        for part in [
            "-Drng_seed=ref_rng_seed",
            "-Dregion_profiles=ref_region_profiles ",
        ] {
            assert!(renames.contains(part), "{part:?} missing in {renames}");
        }
    }

    #[test]
    fn a_byte_of_the_output_is_named_as_such() {
        let mut r = decode(&encode(RED, func("sim_apply_effect"), 1));
        r.diffs[0].offset = OUT_FLAG | 16;
        let text = describe(effects(), &Outcome::Red(r), Duration::ZERO);
        assert!(text.contains("sortie, octet 16 : avant"), "{text}");
    }

    #[test]
    fn tables_need_one_case_per_entry() {
        assert_eq!(min_cases("region_profiles"), 13);
        assert_eq!(min_cases("rng_next"), RANDOM_CASES);
        assert!(NAMES.iter().all(|n| MODULES.contains(&n.0)));
    }
}
