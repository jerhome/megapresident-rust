//! Usage: `m68k-elf-objdump -d -m68000 LIB.a | scan68k [--no-long] [--no-ccr]`
//!
//! Prints one line per finding and exits with status 1 if there is any (see the library for the two checks).
//! Exit status 2: bad argument, unreadable input, or an input with no decoded instruction (nothing was checked).

use std::io::{self, Read, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut checks = scan68k::Checks {
        long_branches: true,
        ccr_clobber: true,
    };
    for a in &args {
        match a.as_str() {
            "--no-long" => checks.long_branches = false,
            "--no-ccr" => checks.ccr_clobber = false,
            other => {
                eprintln!("scan68k: unknown argument {other}");
                return ExitCode::from(2);
            }
        }
    }
    let mut text = String::new();
    if let Err(e) = io::stdin().read_to_string(&mut text) {
        eprintln!("scan68k: cannot read stdin: {e}");
        return ExitCode::from(2);
    }
    let findings = match scan68k::check_listing(&text, checks) {
        Ok(findings) => findings,
        Err(e) => {
            eprintln!("scan68k: {e}");
            return ExitCode::from(2);
        }
    };
    let mut out = io::stdout().lock();
    for f in &findings {
        // A closed pipe is not worth a panic: the exit status carries the verdict.
        let _ = writeln!(out, "{f}");
    }
    if findings.is_empty() {
        println!("scan68k: clean");
        ExitCode::SUCCESS
    } else {
        eprintln!("scan68k: {} finding(s)", findings.len());
        ExitCode::FAILURE
    }
}
