//! `cargo xtask pile`: maximum stack depth of the reference-game ROMs (`scripts/partie68k.sh` builds them).
//!
//! The ROMs are measured as they are: the free RAM below the stack pointer is painted through the GDB stub of BlastEm
//! when `main` is entered, then read back when the final screen loop is reached. The deepest byte that no longer holds
//! the pattern is the deepest one the stack has written (interrupts included, where they happened to fire).

use crate::banc68k::{EXCEPTIONS, Emulator};
use crate::gdb::{Error, Gdb};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const USAGE: &str = "cargo xtask pile [DOSSIER...]
      DOSSIER : arbre SGDK construit (out/rom.bin, out/symbol.txt) ; défaut out/partie68k/c et out/partie68k/hybrid
      environnement : BLASTEM ; make pile construit les ROM puis mesure";

/// Start of the work RAM, seen on the 24-bit bus.
const RAM: u32 = 0xFF_0000;
/// `MEMORY_HIGH` of SGDK (`memory_base.h`, `STACK_SIZE` 0xA00): the heap ends here, the stacks are above.
const MEMORY_HIGH: u32 = 0xFF_F600;
/// Initial supervisor stack pointer: top of RAM minus the 512 bytes of the user-task stack (`sega.s`).
const STACK_TOP: u32 = 0xFF_FE00;
const PATTERN: u8 = 0xA5;
const TIMEOUT: Duration = Duration::from_secs(600);

pub fn main(args: &[String]) -> Result<bool, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let dirs: Vec<PathBuf> = if args.is_empty() {
        ["c", "hybrid"]
            .map(|n| root.join("out/partie68k").join(n))
            .to_vec()
    } else {
        args.iter().map(PathBuf::from).collect()
    };
    let blastem = std::env::var_os("BLASTEM").map_or_else(
        || root.join("../mega-president/tools/blastem64-0.6.2/blastem"),
        PathBuf::from,
    );
    // Empty HOME: default configuration (real 68000 clock), the player's own one is neither read nor touched.
    let home = root.join("out/pile/home");
    std::fs::create_dir_all(&home).map_err(|e| format!("{}: {e}", home.display()))?;
    println!(
        "pile : octets ; réserve de pile SGDK = {}",
        STACK_TOP - MEMORY_HIGH
    );
    for dir in dirs {
        let rom = dir.join("out/rom.bin");
        let listing = dir.join("out/symbol.txt");
        let listing = std::fs::read_to_string(&listing)
            .map_err(|e| format!("{}: {e} (lancer make pile)", listing.display()))?;
        let symbols = Symbols::parse(&listing)?;
        let (_emulator, mut gdb) = launch(&blastem, &rom, &home, "E")?;
        let start = Instant::now();
        let m = measure(&mut gdb, &symbols).map_err(|e| format!("{}: {e}", rom.display()))?;
        println!("{} ({} s)", dir.display(), start.elapsed().as_secs());
        println!("  code (_etext)            {:>6}", symbols.etext);
        println!("  RAM statique             {:>6}", symbols.bend - RAM);
        println!(
            "  tas alloué               {:>6}",
            m.heap_end - symbols.bend
        );
        println!("  pile maximale            {:>6}", STACK_TOP - m.lowest);
        println!(
            "  marge sur la réserve     {:>6}",
            i64::from(m.lowest) - i64::from(MEMORY_HIGH)
        );
        println!("  marge jusqu'au tas       {:>6}", m.lowest - m.heap_end);
    }
    Ok(true)
}

/// BlastEm on `rom`, headless and at full speed, stopped at the start; `region` is `E` (PAL) or `U` (NTSC). The
/// emulator lives as long as the first value.
pub(crate) fn launch(
    blastem: &Path,
    rom: &Path,
    home: &Path,
    region: &str,
) -> Result<(Emulator, Gdb), String> {
    let mut emulator = Command::new(blastem)
        .args(["-r", region, "-D", "-b", "1000000000"])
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
    Ok((emulator, Gdb::new(stdin, stdout)))
}

/// Address of `name` in an `nm` listing. LTO renames functions with suffixes (`main.isra.0`).
pub(crate) fn address(listing: &str, name: &str) -> Option<u32> {
    listing.lines().find_map(|l| {
        let mut fields = l.split_whitespace();
        let address = fields.next()?;
        let symbol = fields.next_back()?;
        (symbol.split('.').next() == Some(name))
            .then(|| u32::from_str_radix(address, 16).ok())?
            .map(|a| a & 0xFF_FFFF)
    })
}

/// Entry points of the SGDK exceptions in an `nm` listing.
pub(crate) fn exceptions(listing: &str) -> Vec<u32> {
    EXCEPTIONS
        .iter()
        .filter_map(|n| address(listing, n))
        .collect()
}

#[derive(Debug, PartialEq, Eq)]
struct Symbols {
    /// `main`, then the vertical-blank wait that only the final screen loop calls.
    start: u32,
    end: u32,
    etext: u32,
    bend: u32,
    exceptions: Vec<u32>,
}

impl Symbols {
    fn parse(listing: &str) -> Result<Self, String> {
        let need =
            |name: &str| address(listing, name).ok_or(format!("symbole {name} absent de la ROM"));
        Ok(Symbols {
            start: need("main")?,
            end: need("SYS_doVBlankProcessEx")?,
            etext: need("_etext")?,
            bend: need("_bend")?,
            exceptions: exceptions(listing),
        })
    }
}

struct Measure {
    /// End of the last heap block in use.
    heap_end: u32,
    /// Lowest address written by the stack.
    lowest: u32,
}

/// Runs to `target`; stopping at one of `exceptions` (breakpoints already set) is an error.
pub(crate) fn run_to(
    gdb: &mut Gdb,
    exceptions: &[u32],
    target: u32,
    limit: Instant,
) -> Result<(), Error> {
    gdb.breakpoint(target)?;
    gdb.resume(limit)?;
    match gdb.pc()? {
        pc if pc == target => Ok(()),
        pc => Err(Error::Broken(if exceptions.contains(&pc) {
            format!("68000 exception (pc {pc:06x})")
        } else {
            format!("unexpected stop (pc {pc:06x})")
        })),
    }
}

struct Heap {
    /// End of the last used block.
    used_end: u32,
    /// Header of the last block: nothing of the heap is written between it and the end-of-heap marker.
    last: u32,
}

/// SGDK's heap (`memory.c`): each block starts with its size, bit 0 = used, 0 ends. Free blocks are merged lazily, so
/// several can follow each other.
fn heap(gdb: &mut Gdb, bend: u32) -> Result<Heap, Error> {
    let mut block = (bend + 1) & !1;
    let mut heap = Heap {
        used_end: block,
        last: block,
    };
    // The end marker sits just below MEMORY_HIGH: not read, a stack overflowing its reserve overwrites it.
    while block < MEMORY_HIGH - 2 {
        let head = gdb.read(block, 2)?;
        let head = u16::from_be_bytes([head[0], head[1]]);
        if head == 0 {
            break;
        }
        let next = block + u32::from(head & !1);
        if next == block || next >= MEMORY_HIGH {
            return Err(Error::Broken(format!("heap broken at {block:06x}")));
        }
        if head & 1 != 0 {
            heap.used_end = next;
        }
        heap.last = block;
        block = next;
    }
    Ok(heap)
}

fn measure(gdb: &mut Gdb, symbols: &Symbols) -> Result<Measure, Error> {
    let limit = Instant::now() + TIMEOUT;
    for address in &symbols.exceptions {
        gdb.breakpoint(*address)?;
    }
    run_to(gdb, &symbols.exceptions, symbols.start, limit)?;
    let sp = gdb.register(0x0f)? & 0xFF_FFFF;
    if !(MEMORY_HIGH..=STACK_TOP).contains(&sp) {
        return Err(Error::Broken(format!("unexpected stack pointer {sp:06x}")));
    }
    // Paint everything free, keeping the headers of the heap.
    let bottom = heap(gdb, symbols.bend)?.last + 2;
    for (from, to) in [(bottom, MEMORY_HIGH - 2), (MEMORY_HIGH, sp)] {
        let pattern = vec![PATTERN; (to - from) as usize];
        gdb.write(from, &pattern)?;
        if gdb.read(from, pattern.len())? != pattern {
            return Err(Error::Broken("painting not read back".into()));
        }
    }
    run_to(gdb, &symbols.exceptions, symbols.end, limit)?;
    // The heap may have grown: take its state at this point.
    let heap = heap(gdb, symbols.bend)?;
    let from = heap.last + 2;
    let ram = gdb.read(from, (sp - from) as usize)?;
    let lowest = lowest_written(&ram, from, sp);
    if lowest == from {
        return Err(Error::Broken("the stack reached the heap".into()));
    }
    Ok(Measure {
        heap_end: heap.used_end,
        lowest,
    })
}

/// Lowest address of `ram` (read at `from`) that lost the pattern, `sp` if none. The two bytes of the end-of-heap
/// header, never painted, are skipped.
fn lowest_written(ram: &[u8], from: u32, sp: u32) -> u32 {
    (from..sp)
        .zip(ram)
        .find(|&(a, &b)| b != PATTERN && !(MEMORY_HIGH - 2..MEMORY_HIGH).contains(&a))
        .map_or(sp, |(a, _)| a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbols_with_lto_suffixes() {
        let s = Symbols::parse(
            "00000300 t _Address_Error\n00010ff2 t main.isra.0\n00010148 t SYS_doVBlankProcessEx.constprop.0\n\
             0001fc94 T _etext\ne0ff0624 B _bend\n",
        )
        .unwrap();
        assert_eq!((s.start, s.end, s.bend), (0x1_0ff2, 0x1_0148, 0xFF_0624));
        assert!(Symbols::parse("00000000 T main\n").is_err());
    }

    #[test]
    fn deepest_written_byte_wins_over_painted_holes() {
        let from = MEMORY_HIGH - 4;
        let mut ram = [PATTERN; 12];
        // The unpainted end-of-heap header does not count.
        ram[2..4].copy_from_slice(&[0, 0]);
        assert_eq!(lowest_written(&ram, from, from + 12), from + 12);
        ram[10] = 1;
        ram[6] = 0;
        assert_eq!(lowest_written(&ram, from, from + 12), from + 6);
    }
}
