//! Cases of `rng`.

use super::{Outcome, Sweep};
use crate::{Bench, Func, RANDOM_CASES, State};
use mp_core::rng::Rng;

sides! {
    rng_seed / ref_rng_seed(r: *mut Rng, seed: u32);
    rng_next / ref_rng_next(r: *mut Rng) -> u32;
    rng_below / ref_rng_below(r: *mut Rng, n: u16) -> u16;
    rng_range / ref_rng_range(r: *mut Rng, lo: i16, hi: i16) -> i16;
}

const RNG_SEED: Func = Func::named("rng_seed");
const RNG_NEXT: Func = Func::named("rng_next");
const RNG_BELOW: Func = Func::named("rng_below");
const RNG_RANGE: Func = Func::named("rng_range");

fn rng_ptr(s: &mut State) -> *mut Rng {
    s.0.as_mut_ptr().cast()
}

fn rng_state(state: u32) -> State {
    let mut s = State::ZERO;
    s.0[0] = state;
    s
}

fn seed(b: &mut Bench, state: u32, seed: u32) -> Outcome {
    b.case(
        RNG_SEED,
        [seed, 0, state],
        &rng_state(state),
        |s| {
            // SAFETY: the state is larger than an `Rng`, aligned and exclusively borrowed.
            unsafe { ref_rng_seed(rng_ptr(s), seed) };
            0
        },
        |s| {
            // SAFETY: as above.
            unsafe { rng_seed(rng_ptr(s), seed) };
            0
        },
    )
}

fn next(b: &mut Bench, state: u32) -> Outcome {
    b.case(
        RNG_NEXT,
        [0, 0, state],
        &rng_state(state),
        // SAFETY: as in `seed`.
        |s| unsafe { ref_rng_next(rng_ptr(s)) },
        // SAFETY: as in `seed`.
        |s| unsafe { rng_next(rng_ptr(s)) },
    )
}

fn below(b: &mut Bench, state: u32, n: u16) -> Outcome {
    b.case(
        RNG_BELOW,
        [n as u32, 0, state],
        &rng_state(state),
        // SAFETY: as in `seed`.
        |s| unsafe { ref_rng_below(rng_ptr(s), n) as u32 },
        // SAFETY: as in `seed`.
        |s| unsafe { rng_below(rng_ptr(s), n) as u32 },
    )
}

fn range(b: &mut Bench, state: u32, lo: i16, hi: i16) -> Outcome {
    b.case(
        RNG_RANGE,
        [lo as u32, hi as u32, state],
        &rng_state(state),
        // SAFETY: as in `seed`.
        |s| unsafe { ref_rng_range(rng_ptr(s), lo, hi) as u32 },
        // SAFETY: as in `seed`.
        |s| unsafe { rng_range(rng_ptr(s), lo, hi) as u32 },
    )
}

pub fn run(b: &mut Bench) -> Outcome {
    const STATES: [u32; 7] = [0, 1, 0xFFFF, 0x1_0000, 0x7FFF_FFFF, 0x8000_0000, u32::MAX];
    const NS: [u16; 7] = [1, 2, 255, 256, 0x7FFF, 0x8000, u16::MAX];
    const BOUNDS: [i16; 7] = [i16::MIN, i16::MIN + 1, -1, 0, 1, i16::MAX - 1, i16::MAX];
    for st in STATES {
        next(b, st)?;
        for v in STATES {
            seed(b, st, v)?;
        }
        for n in NS {
            below(b, st, n)?;
        }
        for (i, &lo) in BOUNDS.iter().enumerate() {
            for &hi in &BOUNDS[i..] {
                range(b, st, lo, hi)?;
            }
        }
    }
    let mut sw = Sweep(0x1234_5678);
    for _ in 0..RANDOM_CASES {
        let st = sw.next();
        let v = sw.next();
        seed(b, st, v)?;
        next(b, st)?;
        below(b, st, (v as u16).max(1))?;
        let (x, y) = (v as i16, (v >> 16) as i16);
        range(b, st, x.min(y), x.max(y))?;
    }
    Ok(())
}
