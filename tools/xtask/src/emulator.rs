//! BlastEm driven through its GDB stub, shared by the commands that run a ROM (`banc68k`, `pile`, `vitesse`), and the
//! `nm` listings of the ROMs.

use crate::gdb::{Error, Gdb};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Instant;

/// Exception entry points of the SGDK boot code: reaching one is a crash.
pub const EXCEPTIONS: [&str; 10] = [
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

/// Path of BlastEm: `BLASTEM`, by default the copy of mega-president next to `root`.
pub fn blastem(root: &Path) -> Result<PathBuf, String> {
    let path = std::env::var_os("BLASTEM").map_or_else(
        || root.join("../mega-president/tools/blastem64-0.6.2/blastem"),
        PathBuf::from,
    );
    if path.is_file() {
        Ok(path)
    } else {
        Err(format!("BlastEm introuvable : {}", path.display()))
    }
}

/// Video standard of the emulated console.
#[derive(Clone, Copy)]
pub enum Region {
    Pal,
    Ntsc,
}

impl Region {
    fn option(self) -> &'static str {
        match self {
            Region::Pal => "E",
            Region::Ntsc => "U",
        }
    }
}

/// Kills the emulator in every case.
pub struct Emulator(Child);

impl Drop for Emulator {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// BlastEm on `rom`, headless and at full speed, stopped at the start; the emulator lives as long as the first
/// value.
pub fn launch(
    blastem: &Path,
    rom: &Path,
    home: &Path,
    region: Region,
) -> Result<(Emulator, Gdb), String> {
    let mut emulator = Command::new(blastem)
        // Headless, no speed limit; the frame count is only a far limit, the timeout of the caller rules.
        .args(["-r", region.option(), "-D", "-b", "1000000000"])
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
pub fn address(listing: &str, name: &str) -> Option<u32> {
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
pub fn exceptions(listing: &str) -> Vec<u32> {
    EXCEPTIONS
        .iter()
        .filter_map(|n| address(listing, n))
        .collect()
}

/// Runs to `target`; stopping at one of `exceptions` (breakpoints already set) is an error.
pub fn run_to(gdb: &mut Gdb, exceptions: &[u32], target: u32, limit: Instant) -> Result<(), Error> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_ignores_lto_suffixes_and_the_high_byte() {
        let listing = "00010ff2 t main.isra.0\ne0ff0624 B _bend\n";
        assert_eq!(address(listing, "main"), Some(0x1_0ff2));
        assert_eq!(address(listing, "_bend"), Some(0xFF_0624));
        assert_eq!(address(listing, "mai"), None);
    }
}
