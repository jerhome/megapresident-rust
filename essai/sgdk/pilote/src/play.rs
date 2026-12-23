//! Runs a ROM of the bench in BlastEm and collects what it did.

use crate::chain::{Chain, Symbols};
use crate::gdb::{Error, Gdb};
use crate::names::{JOYPAD, VALUES};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const MAGIC: u32 = 0x5347_4441;
const TIMEOUT: Duration = Duration::from_secs(180);
/// Pages of `read_page` (main.c): video memory, colours, registers.
const VIDEO_PAGES: u16 = 64;

pub struct Run {
    pub draw: u32,
    pub cells: u32,
    pub values: Vec<u32>,
    pub video: Vec<u8>,
    colors: Vec<u8>,
    registers: Vec<u8>,
}

struct Emulator(Child);

impl Drop for Emulator {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub fn run(chain: &Chain, rom: &Path) -> Result<Run, String> {
    let listing = rom.with_extension("sym");
    let listing =
        std::fs::read_to_string(&listing).map_err(|e| format!("{}: {e}", listing.display()))?;
    let symbols = Symbols::parse(&listing);
    // Empty HOME: default configuration, so the real clock of the 68000 (durations are compared).
    let home = chain.out.join("home");
    std::fs::create_dir_all(&home).map_err(|e| format!("{}: {e}", home.display()))?;
    let mut emulator = Command::new(&chain.blastem)
        .args(["-r", "E", "-D", "-b", "1000000000"])
        .arg(rom)
        .env("HOME", &home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map(Emulator)
        .map_err(|e| format!("{}: {e}", chain.blastem.display()))?;
    let (Some(stdin), Some(stdout)) = (emulator.0.stdin.take(), emulator.0.stdout.take()) else {
        return Err("entrée ou sortie de BlastEm indisponible".into());
    };
    collect(&mut Gdb::new(stdin, stdout), &symbols).map_err(|e| format!("{} : {e}", rom.display()))
}

fn collect(gdb: &mut Gdb, symbols: &Symbols) -> Result<Run, Error> {
    let need = |name: &str| symbols.find(name).map_err(Error::Broken);
    let (marker, idle) = (need("banc_marker")?, need("banc_idle")?);
    let (report, page, buffer) = (
        need("banc_report")?,
        need("banc_page")?,
        need("banc_buffer")?,
    );
    let joypad = need("joyState")?;
    let exceptions = symbols.exceptions();
    if exceptions.is_empty() {
        return Err(Error::Broken("aucun point d'entrée d'exception".into()));
    }
    for (address, _) in &exceptions {
        gdb.breakpoint(*address)?;
    }
    gdb.breakpoint(marker)?;
    gdb.breakpoint(idle)?;
    let deadline = Instant::now() + TIMEOUT;
    let run_to = |gdb: &mut Gdb, target: u32| {
        gdb.resume(deadline)?;
        let pc = gdb.pc()?;
        if pc == target {
            return Ok(());
        }
        let culprit = exceptions.iter().find(|(a, _)| *a == pc).map(|(_, n)| *n);
        Err(Error::Broken(format!(
            "arrêt inattendu : {} (pc {pc:06x})",
            culprit.unwrap_or("hors des points prévus")
        )))
    };
    run_to(gdb, marker)?;
    gdb.write_u16(joypad, JOYPAD)?;
    run_to(gdb, idle)?;

    let words = gdb.read(report, 12 + 4 * VALUES.len())?;
    let mut words = words
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_be_bytes(*w));
    let mut next = || words.next().unwrap_or_default();
    let (magic, draw, cells) = (next(), next(), next());
    if magic != MAGIC || draw == 0 || cells == 0 {
        return Err(Error::Broken(format!("rapport incomplet ({magic:#x})")));
    }
    let values = (0..VALUES.len()).map(|_| next()).collect();

    let mut read_page = |number: u16, len: usize| {
        gdb.write_u16(page, number)?;
        run_to(gdb, idle)?;
        gdb.read(buffer, len)
    };
    let mut video = Vec::new();
    for number in 0..VIDEO_PAGES {
        video.extend(read_page(number, 1024)?);
    }
    Ok(Run {
        draw,
        cells,
        values,
        video,
        colors: read_page(64, 128)?,
        registers: read_page(65, 38)?,
    })
}

/// Differences between the two sides, and with the expected values.
pub fn compare(c: &Run, rust: &Run) -> Vec<String> {
    let mut all = Vec::new();
    for (i, (name, expected)) in VALUES.iter().enumerate() {
        let (c, rust) = (c.values[i], rust.values[i]);
        if c != rust || expected.is_some_and(|e| e != c) {
            let expected = expected.map_or("égalité".into(), |e| format!("{e:#x}"));
            all.push(format!(
                "{name} : C {c:#x}, Rust {rust:#x}, attendu {expected}"
            ));
        }
    }
    for (name, c, rust) in [
        ("mémoire vidéo", &c.video, &rust.video),
        ("couleurs", &c.colors, &rust.colors),
        ("registres", &c.registers, &rust.registers),
    ] {
        if c.iter().all(|b| *b == 0) {
            all.push(format!("{name} : tout à zéro, rien n'a été dessiné"));
        }
        let n = c.iter().zip(rust).filter(|(a, b)| a != b).count();
        if let Some(at) = c.iter().zip(rust).position(|(a, b)| a != b) {
            all.push(format!("{name} : {n} octets différents, dès {at:#06x}"));
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Run {
        Run {
            draw: 1,
            cells: 1,
            values: VALUES.iter().map(|v| v.1.unwrap_or(7)).collect(),
            video: vec![1; 16],
            colors: vec![1; 4],
            registers: vec![1; 4],
        }
    }

    #[test]
    fn only_identical_and_expected_runs_pass() {
        assert!(compare(&sample(), &sample()).is_empty());
        let mut other = sample();
        other.video[9] = 0;
        assert_eq!(compare(&sample(), &other).len(), 1);
        // Both sides wrong in the same way.
        let mut wrong = [sample(), sample()];
        for run in &mut wrong {
            run.values[0] = 0;
        }
        assert_eq!(compare(&wrong[0], &wrong[1]).len(), 1);
        let mut blank = [sample(), sample()];
        for run in &mut blank {
            run.video.fill(0);
        }
        assert_eq!(compare(&blank[0], &blank[1]).len(), 1);
    }
}
