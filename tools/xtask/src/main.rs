//! Project commands: `cargo xtask <command>`.

mod banc68k;
mod core68k;
mod emulator;
mod gdb;
mod llvm_m68k;
mod pile;
mod ratio;
mod vitesse;
// The block written by the bench, same source on both sides. Not a dependency: building the crate needs out/ref.
#[path = "../../../crates/mp-bench68k/src/report.rs"]
#[allow(dead_code)]
mod report;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.split_first() {
        Some((cmd, rest)) if cmd == "banc68k" => banc68k::main(rest),
        Some((cmd, rest)) if cmd == "core68k" => core68k::main(rest),
        Some((cmd, rest)) if cmd == "pile" => pile::main(rest),
        Some((cmd, rest)) if cmd == "ratio" => ratio::main(rest),
        Some((cmd, rest)) if cmd == "llvm-m68k" => llvm_m68k::main(rest),
        Some((cmd, rest)) if cmd == "vitesse" => vitesse::main(rest),
        _ => Err(format!(
            "usage:\n  {}\n  {}\n  {}\n  {}\n  {}\n  {}",
            core68k::USAGE,
            banc68k::USAGE,
            ratio::USAGE,
            llvm_m68k::USAGE,
            pile::USAGE,
            vitesse::USAGE
        )),
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("xtask: {e}");
            ExitCode::from(2)
        }
    }
}
