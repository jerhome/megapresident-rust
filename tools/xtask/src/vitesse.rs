//! `cargo xtask vitesse`: duration of every turn of the reference game, 100 % C ROM against hybrid ROM.
//!
//! The ROMs (`make vitesse`, `PARTIE_CLOCK` in `tests/partie`) time themselves in emulated video lines and leave the
//! samples in RAM, read here through the GDB stub of BlastEm at the final screen. The load of the machine changes how
//! long the measure takes, not its result.

use crate::gdb::Error;
use crate::pile::{address, exceptions, launch, run_to};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const USAGE: &str = "cargo xtask vitesse [DOSSIER_C DOSSIER_HYBRIDE]
      DOSSIER : arbre SGDK construit avec PARTIE_CLOCK (out/rom.bin, out/symbol.txt) ; défaut out/vitesse/c et
      out/vitesse/hybrid ; environnement : BLASTEM ; make vitesse construit les ROM puis mesure";

/// NTSC: 262 lines per frame, 3 420 master clocks per line at 53.693175 MHz.
const LINE_MS: f64 = 3420.0 / 53_693.175;
const SAMPLE_SIZE: usize = 6;
const TIMEOUT: Duration = Duration::from_secs(380);

pub fn main(args: &[String]) -> Result<bool, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let dirs = match args {
        [] => ["c", "hybrid"].map(|n| root.join("out/vitesse").join(n)),
        [c, hybrid] => [PathBuf::from(c), PathBuf::from(hybrid)],
        _ => return Err(format!("usage: {USAGE}")),
    };
    let blastem = std::env::var_os("BLASTEM").map_or_else(
        || root.join("../mega-president/tools/blastem64-0.6.2/blastem"),
        PathBuf::from,
    );
    // Empty HOME: default configuration (real 68000 clock).
    let home = root.join("out/vitesse/home");
    std::fs::create_dir_all(&home).map_err(|e| format!("{}: {e}", home.display()))?;
    let [c, hybrid] = std::thread::scope(|scope| {
        dirs.each_ref()
            .map(|dir| scope.spawn(|| play(&blastem, dir, &home)))
            .map(|t| {
                t.join()
                    .unwrap_or_else(|_| Err("pilote interrompu (panique)".into()))
            })
    });
    let (c, hybrid) = (c?, hybrid?);
    if !same_turns(&c.samples, &hybrid.samples) {
        return Err("les deux ROM n'ont pas joué les mêmes tours".into());
    }
    println!(
        "vitesse : temps émulé (NTSC), en ms ; {}",
        dirs[1].display()
    );
    println!("{:<24}{:>10}{:>10}{:>10}", "", "C", "hybride", "hybride/C");
    line("partie entière", ms(c.total), ms(hybrid.total));
    report("tour", &c.samples, &hybrid.samples, |s| s.whole)?;
    report("sim_end_turn", &c.samples, &hybrid.samples, |s| s.end_turn)?;
    Ok(true)
}

fn ms(lines: u32) -> f64 {
    f64::from(lines) * LINE_MS
}

fn line(name: &str, c: f64, hybrid: f64) {
    println!(
        "{name:<24}{c:>10.1}{hybrid:>10.1}{:>9.0} %",
        100.0 * hybrid / c
    );
}

fn report(
    name: &str,
    c: &[Sample],
    hybrid: &[Sample],
    value: fn(&Sample) -> u16,
) -> Result<(), String> {
    let (Some(a), Some(b)) = (summary(c, value), summary(hybrid, value)) else {
        return Err(format!("{name} : aucune mesure"));
    };
    line(&format!("{name}, total"), ms(a.total), ms(b.total));
    let mean = |s: &Summary| ms(s.total) / f64::from(s.count);
    line(&format!("{name}, moyenne"), mean(&a), mean(&b));
    let worst = |s: &Summary| ms(u32::from(value(&s.worst)));
    line(&format!("{name}, le plus lourd"), worst(&a), worst(&b));
    println!(
        "  le plus lourd : partie {} étape {} en C, partie {} étape {} en hybride ({} mesures)",
        a.worst.game, a.worst.turn, b.worst.game, b.worst.turn, a.count
    );
    Ok(())
}

struct Run {
    /// Lines of the 36 games, checksums and display included.
    total: u32,
    samples: Vec<Sample>,
}

fn play(blastem: &Path, dir: &Path, home: &Path) -> Result<Run, String> {
    let rom = dir.join("out/rom.bin");
    let listing = dir.join("out/symbol.txt");
    let listing = std::fs::read_to_string(&listing)
        .map_err(|e| format!("{}: {e} (lancer make vitesse)", listing.display()))?;
    let need = |name: &str| {
        address(&listing, name).ok_or(format!("symbole {name} absent de {}", rom.display()))
    };
    // After `main`, only the final screen loop calls this vertical-blank wait; the boot code calls it too.
    let main = need("main")?;
    let end = need("SYS_doVBlankProcessEx")?;
    let (count, total, samples) = (
        need("partie_sample_count")?,
        need("partie_total_lines")?,
        need("partie_samples")?,
    );
    let (_emulator, mut gdb) = launch(blastem, &rom, home, "U")?;
    let mut run = || -> Result<Run, Error> {
        let exceptions = exceptions(&listing);
        for &address in &exceptions {
            gdb.breakpoint(address)?;
        }
        let limit = Instant::now() + TIMEOUT;
        run_to(&mut gdb, &exceptions, main, limit)?;
        run_to(&mut gdb, &exceptions, end, limit)?;
        let word = |b: &[u8]| b.iter().fold(0, |v, &b| v << 8 | u32::from(b));
        let count = word(&gdb.read(count, 2)?) as usize;
        Ok(Run {
            total: word(&gdb.read(total, 4)?),
            samples: decode(&gdb.read(samples, count * SAMPLE_SIZE)?),
        })
    };
    run().map_err(|e| format!("{}: {e}", rom.display()))
}

/// Written by `partie_clock` (`tests/partie/rom/main.c`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sample {
    game: u8,
    /// Rank in the game, elections counted.
    turn: u8,
    /// Lines from the first action of the turn to its event, checksums of the driver excluded.
    whole: u16,
    /// Lines of `sim_end_turn` alone; 0 for an election, which has none.
    end_turn: u16,
}

fn decode(ram: &[u8]) -> Vec<Sample> {
    ram.as_chunks::<SAMPLE_SIZE>()
        .0
        .iter()
        .map(|b| Sample {
            game: b[0],
            turn: b[1],
            whole: u16::from_be_bytes([b[2], b[3]]),
            end_turn: u16::from_be_bytes([b[4], b[5]]),
        })
        .collect()
}

#[derive(Debug, PartialEq, Eq)]
struct Summary {
    total: u32,
    count: u32,
    worst: Sample,
}

/// Summary of one of the durations, over the samples that have it; `None` if there is none.
fn summary(samples: &[Sample], value: fn(&Sample) -> u16) -> Option<Summary> {
    let timed = || samples.iter().filter(|s| value(s) != 0);
    Some(Summary {
        total: timed().map(|s| u32::from(value(s))).sum(),
        count: timed().count() as u32,
        worst: *timed().max_by_key(|s| value(s))?,
    })
}

/// Same turns and same elections, in the same order: otherwise the durations cannot be compared.
fn same_turns(c: &[Sample], hybrid: &[Sample]) -> bool {
    let key = |s: &Sample| (s.game, s.turn, s.end_turn == 0);
    c.iter().map(key).eq(hybrid.iter().map(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_are_big_endian_records_of_six_bytes() {
        let ram = [1, 2, 0x01, 0x06, 0x00, 0x83, 1, 3, 0x02, 0x00, 0, 0];
        assert_eq!(
            decode(&ram),
            [
                Sample {
                    game: 1,
                    turn: 2,
                    whole: 262,
                    end_turn: 131
                },
                Sample {
                    game: 1,
                    turn: 3,
                    whole: 512,
                    end_turn: 0
                },
            ]
        );
    }

    fn turn(turn: u8, whole: u16, end_turn: u16) -> Sample {
        Sample {
            game: 0,
            turn,
            whole,
            end_turn,
        }
    }

    #[test]
    fn summary_gives_the_mean_and_the_heaviest_turn() {
        let samples = [turn(0, 100, 10), turn(1, 400, 30), turn(2, 100, 20)];
        let whole = summary(&samples, |s| s.whole).unwrap();
        assert_eq!((whole.total, whole.count), (600, 3));
        assert_eq!(whole.worst, samples[1]);
        assert_eq!(summary(&samples, |s| s.end_turn).unwrap().total, 60);
    }

    #[test]
    fn elections_do_not_count_as_ends_of_turn() {
        let samples = [turn(0, 100, 10), turn(1, 900, 0)];
        let end = summary(&samples, |s| s.end_turn).unwrap();
        assert_eq!((end.total, end.count), (10, 1));
        assert_eq!(summary(&samples[1..], |s| s.end_turn), None);
    }

    #[test]
    fn both_roms_must_have_played_the_same_turns() {
        let c = [turn(0, 100, 10), turn(1, 900, 0)];
        assert!(same_turns(&c, &[turn(0, 130, 12), turn(1, 950, 0)]));
        assert!(!same_turns(&c, &c[..1]));
        assert!(!same_turns(&c, &[turn(0, 100, 10), turn(2, 900, 0)]));
        // An election on one side only.
        assert!(!same_turns(&c, &[turn(0, 100, 10), turn(1, 900, 5)]));
    }
}
