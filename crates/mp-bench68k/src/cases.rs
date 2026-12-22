//! Inputs of each module: bounds of every argument, then [`RANDOM_CASES`] pseudo-random cases per function.

use crate::abi::*;
use crate::{Bench, Differs, Func, MODULES, RANDOM_CASES, State};
use mp_core::effects::EFF_COUNT;
use mp_core::regions::RegionProfile;
use mp_core::rng::Rng;
use mp_core::sim_state::{Effect, REG_COUNT};

type Outcome = Result<(), Differs>;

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
        let mut s = State::ZERO;
        for w in s.0.iter_mut() {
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

/// In the order of [`MODULES`].
const RUNNERS: [fn(&mut Bench) -> Outcome; MODULES.len()] = [rng, effects, regions];

pub fn run(b: &mut Bench, modules: u16) -> Outcome {
    for (i, runner) in RUNNERS.iter().enumerate() {
        if modules & (1 << i) != 0 {
            runner(b)?;
        }
    }
    Ok(())
}

/// Field by field, bytes in loops: the derived `==` would call `memcmp` (see `State::same`).
fn same_profile(a: &RegionProfile, b: &RegionProfile) -> bool {
    a.weight.iter().zip(&b.weight).all(|(x, y)| x == y)
        && a.sens.iter().zip(&b.sens).all(|(x, y)| x == y)
        && a.sens_unemp == b.sens_unemp
        && a.pop_share == b.pop_share
}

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
        Func::RngSeed,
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
        Func::RngNext,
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
        Func::RngBelow,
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
        Func::RngRange,
        [lo as u32, hi as u32, state],
        &rng_state(state),
        // SAFETY: as in `seed`.
        |s| unsafe { ref_rng_range(rng_ptr(s), lo, hi) as u32 },
        // SAFETY: as in `seed`.
        |s| unsafe { rng_range(rng_ptr(s), lo, hi) as u32 },
    )
}

fn rng(b: &mut Bench) -> Outcome {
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

fn elec(b: &mut Bench, key: u8) -> Outcome {
    b.case(
        Func::EffectElec,
        [key as u32, 0, 0],
        &State::ZERO,
        // SAFETY: no pointer, defined for every key.
        |_| unsafe { ref_sim_effect_elec(key) as u32 },
        // SAFETY: as above.
        |_| unsafe { sim_effect_elec(key) as u32 },
    )
}

fn scale(b: &mut Bench, key: u8) -> Outcome {
    b.case(
        Func::EffectScale,
        [key as u32, 0, 0],
        &State::ZERO,
        // SAFETY: no pointer, defined for every key.
        |_| unsafe { ref_sim_effect_scale(key) as u32 },
        // SAFETY: as above.
        |_| unsafe { sim_effect_scale(key) as u32 },
    )
}

fn apply(b: &mut Bench, before: &State, key: u8, value: i8) -> Outcome {
    b.case(
        Func::ApplyEffect,
        [key as u32, value as u32, 0],
        before,
        |s| {
            // SAFETY: valid exclusive `Country`; every key and value is defined.
            unsafe { ref_sim_apply_effect(s.country(), key, value) };
            0
        },
        |s| {
            // SAFETY: as above.
            unsafe { sim_apply_effect(s.country(), key, value) };
            0
        },
    )
}

/// The four possible effects are in the arguments, two bytes each (key, value).
fn apply_list(b: &mut Bench, before: &State, list: &[Effect; 4], count: u8) -> Outcome {
    let pack =
        |x: Effect, y: Effect| u32::from_be_bytes([x.key, x.value as u8, y.key, y.value as u8]);
    b.case(
        Func::ApplyEffects,
        [count as u32, pack(list[0], list[1]), pack(list[2], list[3])],
        before,
        |s| {
            // SAFETY: valid exclusive `Country`; `list` holds 4 effects and `count <= 4`.
            unsafe { ref_sim_apply_effects(s.country(), list.as_ptr(), count) };
            0
        },
        |s| {
            // SAFETY: as above.
            unsafe { sim_apply_effects(s.country(), list.as_ptr(), count) };
            0
        },
    )
}

fn effects(b: &mut Bench) -> Outcome {
    const VALUES: [i8; 7] = [i8::MIN, -127, -1, 0, 1, 126, i8::MAX];
    for key in 0..=u8::MAX {
        elec(b, key)?;
        scale(b, key)?;
    }
    for before in &bound_states() {
        for key in (0..=EFF_COUNT).chain([127, 128, 255]) {
            for value in VALUES {
                apply(b, before, key, value)?;
            }
        }
        for count in 0..=4 {
            let list = [1, 6, 14, 23].map(|key| Effect { key, value: -128 });
            apply_list(b, before, &list, count)?;
        }
    }
    let mut sw = Sweep(0x2345_6789);
    for _ in 0..RANDOM_CASES {
        let before = sw.state();
        let r = sw.next();
        elec(b, r as u8)?;
        scale(b, r as u8)?;
        // Mostly known keys (0-31), sometimes any byte.
        let mask = if r >> 28 == 0 { 0xFF } else { 0x1F };
        apply(b, &before, (r >> 8) as u8 & mask, (r >> 16) as i8)?;
        let list = [0; 4].map(|_: u8| {
            let e = sw.next();
            Effect {
                key: (e >> 8) as u8 & mask,
                value: (e >> 16) as i8,
            }
        });
        apply_list(b, &before, &list, ((r >> 24) % 5) as u8)?;
    }
    Ok(())
}

fn popularity(b: &mut Bench, before: &State, region: u8) -> Outcome {
    b.case(
        Func::RegionPopularity,
        [region as u32, 0, 0],
        before,
        // SAFETY: valid `Country`; an invalid region is defined (national popularity).
        |s| unsafe { ref_sim_region_popularity(s.country(), region) as u32 },
        // SAFETY: as above.
        |s| unsafe { sim_region_popularity(s.country(), region) as u32 },
    )
}

fn gap_target(b: &mut Bench, before: &State, region: u8) -> Outcome {
    b.case(
        Func::RegionGapTarget,
        [region as u32, 0, 0],
        before,
        // SAFETY: valid `Country`; an invalid region is defined (0).
        |s| unsafe { ref_sim_region_gap_target(s.country(), region) as u32 },
        // SAFETY: as above.
        |s| unsafe { sim_region_gap_target(s.country(), region) as u32 },
    )
}

fn init_update(b: &mut Bench, before: &State) -> Outcome {
    b.case(
        Func::RegionInit,
        [0; 3],
        before,
        |s| {
            // SAFETY: valid exclusive `Country`.
            unsafe { ref_sim_region_init(s.country()) };
            0
        },
        |s| {
            // SAFETY: as above.
            unsafe { sim_region_init(s.country()) };
            0
        },
    )?;
    b.case(
        Func::RegionUpdate,
        [0; 3],
        before,
        |s| {
            // SAFETY: valid exclusive `Country`, `turns_per_year != 0` (see `Sweep::state` and `bound_states`).
            unsafe { ref_sim_region_update(s.country()) };
            0
        },
        |s| {
            // SAFETY: as above.
            unsafe { sim_region_update(s.country()) };
            0
        },
    )
}

fn regions(b: &mut Bench) -> Outcome {
    for i in 0..REG_COUNT {
        // SAFETY: constant tables of REG_COUNT profiles, never written.
        let (c, rust) = unsafe { (&ref_region_profiles[i], &region_profiles[i]) };
        // The table goes through the return value: 1 if the Rust profile equals the C one.
        b.case(
            Func::RegionProfiles,
            [i as u32, 0, 0],
            &State::ZERO,
            |_| 1,
            |_| same_profile(c, rust) as u32,
        )?;
    }
    for before in &bound_states() {
        for region in (0..=REG_COUNT as u8).chain([127, 128, 255]) {
            popularity(b, before, region)?;
            gap_target(b, before, region)?;
        }
        init_update(b, before)?;
    }
    let mut sw = Sweep(0x3456_789A);
    for _ in 0..RANDOM_CASES {
        let before = sw.state();
        // 0-15: the 13 regions and three invalid ones.
        let region = (sw.next() >> 8) as u8 & 15;
        popularity(b, &before, region)?;
        gap_target(b, &before, region)?;
        init_update(b, &before)?;
    }
    Ok(())
}
