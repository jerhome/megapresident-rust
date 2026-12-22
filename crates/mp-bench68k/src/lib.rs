//! Differential bench of the translated modules, meant to run on the 68000 (ADR 0007): the C reference and the Rust
//! exports get the same inputs, then the returned value and every byte of the state are compared.
//!
//! The result is a [`Report`] in RAM. It names the current case before each call, so a crash or an endless loop
//! leaves `verdict == RUNNING` with the culprit in place. The same code runs on the PC (`tests/bench.rs`).
//!
//! Test-only crate, never linked into the game ROM: it calls C, hence `unsafe`, with a `SAFETY:` comment per block.
#![cfg_attr(target_os = "none", no_std)]
#![allow(unsafe_code)]

mod abi;
mod cases;

use mp_core::sim_state::Country;

mod report;

pub use report::*;

const WORDS: usize = size_of::<Country>() / 4;
const _: () = assert!(size_of::<Country>().is_multiple_of(4) && align_of::<Country>() <= 4);

/// Raw state: whole words, so padding bytes are initialized and compared too. `Country` holds only integers, so
/// any content is a valid `Country` (and, for its first bytes, a valid `Rng`).
#[repr(C, align(4))]
#[derive(Clone, Copy)]
pub struct State(pub [u32; WORDS]);

impl State {
    pub const ZERO: State = State([0; WORDS]);

    pub fn country(&mut self) -> &mut Country {
        // SAFETY: same size, sufficient alignment (asserted above), exclusive borrow; integers only, so every bit
        // pattern is valid. Writing fields leaves the padding initialized in practice: it is never copied whole.
        unsafe { &mut *self.0.as_mut_ptr().cast::<Country>() }
    }

    /// Word by word: `==` on the array would call `memcmp`, which the SGDK libraries may not have.
    fn same(&self, other: &State) -> bool {
        self.0.iter().zip(&other.0).all(|(a, b)| a == b)
    }

    fn byte(&self, offset: usize) -> u8 {
        self.0[offset / 4].to_ne_bytes()[offset % 4]
    }
}

/// Runs the cases and stops at the first difference.
pub struct Bench<'a> {
    report: &'a mut Report,
    before: State,
    c: State,
    rust: State,
}

/// Stops the run; the details are in the report.
pub struct Differs;

impl<'a> Bench<'a> {
    pub fn new(report: &'a mut Report) -> Self {
        *report = Report::new();
        report.magic = MAGIC;
        report.verdict = RUNNING;
        Bench {
            report,
            before: State::ZERO,
            c: State::ZERO,
            rust: State::ZERO,
        }
    }

    /// One case: `reference` and `rust` each get their own copy of `before`.
    pub fn case(
        &mut self,
        func: Func,
        args: [u32; 3],
        before: &State,
        reference: impl FnOnce(&mut State) -> u32,
        rust: impl FnOnce(&mut State) -> u32,
    ) -> Result<(), Differs> {
        let done = &mut self.report.calls[func as usize];
        let number = *done;
        // Volatile: must be in RAM before the calls, which may never return.
        // SAFETY: plain writes through valid exclusive references.
        unsafe {
            core::ptr::write_volatile(&mut self.report.func, func as u16);
            core::ptr::write_volatile(&mut self.report.case, number);
            core::ptr::write_volatile(&mut self.report.args, args);
        }
        self.before = *before;
        self.c = *before;
        self.rust = *before;
        let ret_c = reference(&mut self.c);
        let ret_rust = rust(&mut self.rust);
        if ret_c == ret_rust && self.c.same(&self.rust) {
            self.report.calls[func as usize] = number + 1;
            return Ok(());
        }
        self.report.ret_c = ret_c;
        self.report.ret_rust = ret_rust;
        for offset in 0..WORDS * 4 {
            let (c, rust) = (self.c.byte(offset), self.rust.byte(offset));
            if c != rust {
                let n = self.report.n_diffs as usize;
                if n < MAX_DIFFS {
                    self.report.diffs[n] = ByteDiff {
                        offset: offset as u16,
                        before: self.before.byte(offset),
                        c,
                        rust,
                        pad: 0,
                    };
                }
                self.report.n_diffs += 1;
            }
        }
        Err(Differs)
    }

    /// Writes the verdict, last.
    pub fn finish(self, result: Result<(), Differs>) {
        let verdict = if result.is_ok() { GREEN } else { RED };
        // The driver may stop the ROM at any point: the details must be in RAM before the verdict.
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
        // SAFETY: plain write through a valid exclusive reference.
        unsafe { core::ptr::write_volatile(&mut self.report.verdict, verdict) };
    }
}

/// Runs the modules of the mask (see [`MODULES`]).
pub fn run(report: &mut Report, modules: u16) {
    let mut bench = Bench::new(report);
    let result = cases::run(&mut bench, modules);
    bench.finish(result);
}

/// ROM side. The driver finds these symbols in the ROM and reads or writes them through the emulator.
#[cfg(target_os = "none")]
mod rom {
    use super::*;

    #[unsafe(no_mangle)]
    static mut mp_bench_report: Report = Report::new();

    /// Modules to run; the driver overwrites it when the ROM reaches `mp_bench_run`.
    #[unsafe(no_mangle)]
    static mut mp_bench_modules: u16 = ALL_MODULES;

    #[unsafe(no_mangle)]
    #[inline(never)]
    extern "C" fn mp_bench_run() {
        // SAFETY: called once by `main`, the interrupt handler does not touch these statics: exclusive access.
        // Volatile: the mask is written from outside the program.
        let (report, modules) = unsafe {
            (
                &mut *(&raw mut mp_bench_report),
                core::ptr::read_volatile(&raw const mp_bench_modules),
            )
        };
        run(report, modules);
    }

    /// Vertical interrupts between two ticks: about a second of video time.
    const TICK_PERIOD: u16 = 64;

    static mut FRAMES: u16 = 0;

    /// The driver stops the ROM here to read the report, bench still running or not: an endless loop is seen too.
    #[unsafe(no_mangle)]
    #[inline(never)]
    extern "C" fn mp_bench_tick() {
        // SAFETY: only the interrupt handler uses `FRAMES`; volatile, so that the function keeps a body of its own.
        unsafe { core::ptr::write_volatile(&raw mut FRAMES, 0) };
    }

    extern "C" fn on_vertical_interrupt() {
        // SAFETY: only this handler uses `FRAMES`, and it does not nest.
        let frames = unsafe { core::ptr::read_volatile(&raw const FRAMES) } + 1;
        // SAFETY: as above.
        unsafe { core::ptr::write_volatile(&raw mut FRAMES, frames) };
        if frames == TICK_PERIOD {
            mp_bench_tick();
        }
    }

    unsafe extern "C" {
        fn SYS_setVIntCallback(callback: extern "C" fn());
        fn VDP_setEnable(value: bool);
    }

    /// `int main(bool hard)` of SGDK, after the hardware and the static data are initialized.
    #[unsafe(no_mangle)]
    extern "C" fn main(_hard: u16) -> i32 {
        // SAFETY: SGDK is initialized. Nothing is displayed, and a blank screen is cheaper to emulate.
        unsafe {
            VDP_setEnable(false);
            SYS_setVIntCallback(on_vertical_interrupt);
        }
        mp_bench_run();
        // The driver reads the verdict at the next tick.
        loop {}
    }
}

#[cfg(target_os = "none")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    // The report keeps `RUNNING` and the culprit: the driver counts it as a failure.
    loop {}
}
