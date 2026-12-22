//! One file of cases per module, named after it: bounds of every argument, then [`RANDOM_CASES`] pseudo-random
//! cases per function. Shared here: the input generator, the states at the bounds, the declaration of both sides.

use crate::report::same;
use crate::{Bench, COUNTRY_WORDS, Differs, MODULES, State};

// Links the exports on the PC; on the 68000 they come from out/libmpcore.a.
#[cfg(not(target_os = "none"))]
use mp_ffi as _;

/// Both sides of the comparison, called through the C ABI: the reference (`ref_*`) and the export of `mp-ffi`.
macro_rules! sides {
    ($($name:ident / $reference:ident ( $($arg:ident : $ty:ty),* ) $(-> $ret:ty)?;)*) => {
        unsafe extern "C" {
            $(fn $name($($arg: $ty),*) $(-> $ret)?;
              fn $reference($($arg: $ty),*) $(-> $ret)?;)*
        }
    };
}

// Alphabetical, here and in `RUNNERS`: modules added in parallel then rarely touch the same lines.
mod effects;
mod regions;
mod rng;

type Outcome = Result<(), Differs>;
type Runner = fn(&mut Bench) -> Outcome;

const RUNNERS: &[(&str, Runner)] = &[
    ("effects", effects::run),
    ("regions", regions::run),
    ("rng", rng::run),
];

/// The runners in the order of [`MODULES`]; a module of `symbols.txt` without one does not compile. Built at compile
/// time: comparing names on the 68000 would call `memcmp` (see `State::same`).
const ORDERED: [Runner; MODULES.len()] = {
    assert!(RUNNERS.len() == MODULES.len(), "one runner per module");
    let mut ordered = [RUNNERS[0].1; MODULES.len()];
    let mut i = 0;
    while i < MODULES.len() {
        let mut j = 0;
        while !same(MODULES[i], RUNNERS[j].0) {
            j += 1;
            assert!(j < RUNNERS.len(), "module of symbols.txt without runner");
        }
        ordered[i] = RUNNERS[j].1;
        i += 1;
    }
    ordered
};

pub fn run(b: &mut Bench, modules: u16) -> Outcome {
    for (i, runner) in ORDERED.iter().enumerate() {
        if modules & (1 << i) != 0 {
            runner(b)?;
        }
    }
    Ok(())
}

/// Output area of the random states: not zero, so that a field left unwritten on one side is seen.
const OUT_FILL: u32 = 0xA5A5_A5A5;

/// Input generator, independent of the code under test. 32-bit xorshift without multiplication: the splitmix64 of
/// `mp-diff` would need 64-bit products, slow on the 68000.
struct Sweep(u32);

impl Sweep {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    /// Any bytes, then for three states out of four the fields read by the modules brought back to game values, so
    /// that the clamps do not hide the arithmetic. `turns_per_year` is never 0 (division by zero in the C).
    fn state(&mut self) -> State {
        let mut s = State([OUT_FILL; _]);
        for w in &mut s.0[..COUNTRY_WORDS] {
            *w = self.next();
        }
        let kind = self.next();
        let c = s.country();
        if kind & 3 != 0 {
            for v in c.opinion.iter_mut().chain(c.pillars.iter_mut()) {
                *v &= 1023;
            }
            c.growth %= 801;
            c.unemployment = 200 + (c.unemployment & 2047);
            c.debt &= 4095;
            for v in c.gauges.iter_mut().chain(c.relation.iter_mut()) {
                *v &= 127;
            }
            c.cp &= 15;
            c.player_group &= 7;
            for v in c.region_gap.iter_mut() {
                *v %= 101;
            }
            c.turns_per_year = if kind & 4 != 0 {
                4
            } else {
                1 + (c.turns_per_year & 15)
            };
        }
        if c.turns_per_year == 0 {
            c.turns_per_year = 1;
        }
        s
    }
}

/// States at the bounds: all zeros, all ones, smallest and largest `i16` everywhere.
fn bound_states() -> [State; 4] {
    [0, u32::MAX, 0x8000_8000, 0x7FFF_7FFF].map(|w| {
        let mut s = State::ZERO;
        s.0.fill(w);
        let c = s.country();
        if c.turns_per_year == 0 {
            c.turns_per_year = 4;
        }
        s
    })
}
