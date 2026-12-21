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

pub const MAGIC: u32 = 0x4D50_4236; // "MPB6"
pub const RUNNING: u16 = 1;
pub const GREEN: u16 = 2;
pub const RED: u16 = 3;

/// Pseudo-random cases per function, on top of the bounds.
pub const RANDOM_CASES: u32 = 10_000;
pub const MAX_DIFFS: usize = 8;

/// Compared functions, in the order of [`NAMES`] and [`Report::calls`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum Func {
    RngSeed,
    RngNext,
    RngBelow,
    RngRange,
    EffectElec,
    EffectScale,
    ApplyEffect,
    ApplyEffects,
    RegionProfiles,
    RegionPopularity,
    RegionGapTarget,
    RegionInit,
    RegionUpdate,
}

/// (module, function), indexed by [`Func`].
pub const NAMES: [(&str, &str); 13] = [
    ("rng", "rng_seed"),
    ("rng", "rng_next"),
    ("rng", "rng_below"),
    ("rng", "rng_range"),
    ("effects", "sim_effect_elec"),
    ("effects", "sim_effect_scale"),
    ("effects", "sim_apply_effect"),
    ("effects", "sim_apply_effects"),
    ("regions", "region_profiles"),
    ("regions", "sim_region_popularity"),
    ("regions", "sim_region_gap_target"),
    ("regions", "sim_region_init"),
    ("regions", "sim_region_update"),
];

/// One byte of the state that differs.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ByteDiff {
    pub offset: u16,
    pub before: u8,
    pub c: u8,
    pub rust: u8,
    pub pad: u8,
}

/// Result block, read in RAM by the driver (big-endian on the 68000, no implicit padding).
#[repr(C)]
#[derive(Clone, Debug)]
pub struct Report {
    pub magic: u32,
    pub verdict: u16,
    /// Function of the current (or failing) case, a [`Func`].
    pub func: u16,
    /// Number of the case within the function, from 0.
    pub case: u32,
    pub args: [u32; 3],
    pub ret_c: u32,
    pub ret_rust: u32,
    /// Differing bytes in the state; only the first [`MAX_DIFFS`] are in `diffs`.
    pub n_diffs: u32,
    pub diffs: [ByteDiff; MAX_DIFFS],
    /// Cases found identical, per function.
    pub calls: [u32; NAMES.len()],
}

impl Report {
    pub const fn new() -> Self {
        Report {
            magic: 0,
            verdict: 0,
            func: 0,
            case: 0,
            args: [0; 3],
            ret_c: 0,
            ret_rust: 0,
            n_diffs: 0,
            diffs: [ByteDiff {
                offset: 0,
                before: 0,
                c: 0,
                rust: 0,
                pad: 0,
            }; MAX_DIFFS],
            calls: [0; NAMES.len()],
        }
    }
}

impl Default for Report {
    fn default() -> Self {
        Self::new()
    }
}

const WORDS: usize = size_of::<Country>() / 4;
const _: () = assert!(size_of::<Country>().is_multiple_of(4) && align_of::<Country>() <= 4);

/// Raw state: whole words, so padding bytes are initialized and compared too. `Country` holds only integers, so
/// any content is a valid `Country` (and, for its first bytes, a valid `Rng`).
#[repr(C, align(4))]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct State(pub [u32; WORDS]);

impl State {
    pub const ZERO: State = State([0; WORDS]);

    pub fn country(&mut self) -> &mut Country {
        // SAFETY: same size, sufficient alignment (asserted above), exclusive borrow; integers only, so every bit
        // pattern is valid. Writing fields leaves the padding initialized in practice: it is never copied whole.
        unsafe { &mut *self.0.as_mut_ptr().cast::<Country>() }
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
        if ret_c == ret_rust && self.c == self.rust {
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
        // SAFETY: plain write through a valid exclusive reference; volatile so that it comes after the rest.
        unsafe { core::ptr::write_volatile(&mut self.report.verdict, verdict) };
    }
}

/// Runs every translated module.
pub fn run(report: &mut Report) {
    let mut bench = Bench::new(report);
    let result = cases::all(&mut bench);
    bench.finish(result);
}

/// Result block of the ROM, found by the driver through its symbol.
#[cfg(target_os = "none")]
#[unsafe(no_mangle)]
static mut mp_bench_report: Report = Report::new();

/// Entry point of the ROM; returns the verdict.
#[cfg(target_os = "none")]
#[unsafe(no_mangle)]
pub extern "C" fn mp_bench_run() -> u16 {
    // SAFETY: called once by the boot code, without interrupt handlers touching the report: exclusive access.
    let report = unsafe { &mut *(&raw mut mp_bench_report) };
    run(report);
    report.verdict
}

#[cfg(target_os = "none")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    // The report keeps `RUNNING` and the culprit: the driver counts it as a failure.
    loop {}
}
