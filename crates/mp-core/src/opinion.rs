//! Translation of `src/sim/opinion.c` (reference tag v4.1): opinion per electorate.

use crate::budget::{sim_budget_current_plan, sim_plan_opinion};
use crate::cohab::COHAB_OPINION_REF;
use crate::sim::{sim_mandate_turns, sim_step};
use crate::sim_state::*;

const OPN_BASE: i32 = 396;
const OPN_NOISE: i16 = 8;
/// Noise per turn at 12 turns a year.
const OPN_NOISE_M: i16 = 5;
const SCANDAL_K: i32 = 12;
const DEFIANCE_FREE: i32 = 30;
const TECHNO_POP: i32 = 25;
const WEAR_BASE: i32 = 20;
const WEAR_SPAN: i32 = 60;
const GRACE_START1: i32 = 120;
const GRACE_START2: i32 = 40;
const GROWTH_REF: i16 = 110;
const UNEMP_REF: i16 = 750;
const TENSION_REF: i32 = 20;
const DEBT_OPN_REF: i32 = 30;
const DEBT_OPN_DIV: i32 = 800;
const GRACE_PER_YEAR: i32 = 80;

/// `orient_affinity` (opinion.c:24-28): by orientation, then electorate.
static ORIENT_AFFINITY: [[i8; ELEC_COUNT as usize]; ORIENT_COUNT as usize] = [
    [47, 17, -13, 7, 47],
    [-20, 10, 15, 15, -20],
    [-46, -6, 34, 4, -41],
];

/// Sensitivity to unemployment and to growth (opinion.c:31-32).
static K_UNEMP: [i16; ELEC_COUNT as usize] = [5, 4, 3, 3, 6];
static K_GROWTH: [i16; ELEC_COUNT as usize] = [1, 2, 4, 1, 2];

/// Weights of the pillars per electorate (opinion.c:35-42).
static PILLAR_WEIGHT: [[i16; PIL_TOTAL as usize]; ELEC_COUNT as usize] = [
    [6, 3, 1, 2, 4, 1],
    [3, 4, 2, 3, 4, 1],
    [1, 6, 4, 3, 2, 2],
    [5, 3, 0, 1, 7, 1],
    [4, 2, 3, 6, 1, 1],
];

// `inline(always)`: keeps the C-ABI wrappers of mp-ffi from being bare tail calls (see regions.rs).
/// Opinion target of an electorate, in tenths of % (0-1000) (opinion.c:43-77).
///
/// The C reads out of its tables for `e >= ELEC_COUNT` or `orientation >= ORIENT_COUNT`
/// (undefined): here the target is 0 in the first case, the affinity is 0 in the second.
#[inline(always)]
pub fn sim_opinion_target(c: &Country, e: u8) -> i16 {
    if e >= ELEC_COUNT {
        return 0;
    }
    let e = e as usize;
    let affinity = match ORIENT_AFFINITY.get(c.orientation as usize) {
        Some(row) => row[e] as i32,
        None => 0,
    };
    let mut t: i32 = OPN_BASE + affinity;
    let mut pil: i32 = 0;
    let mut weights: i16 = 0;
    let plan = sim_budget_current_plan(c);

    t -= (mul16(K_UNEMP[e], c.unemployment) - mul16(K_UNEMP[e], UNEMP_REF)) / 10;
    t += (mul16(K_GROWTH[e], c.growth) - mul16(K_GROWTH[e], GROWTH_REF)) / 10;

    for (&w, &p) in PILLAR_WEIGHT[e].iter().zip(c.pillars.iter()) {
        pil += mul16(w, p);
        weights += w;
    }
    pil -= mul16(weights, 500);
    // Two truncations, in this order (opinion.c:56).
    t += (pil / 16) * 4 / 10;

    t -= (c.gauges[JAUGE_TENSION as usize] as i32 - TENSION_REF) * 2;
    t += c.grace as i32 + c.grace_pm as i32;

    t -= c.gauges[JAUGE_SCANDALE as usize] as i32 * SCANDAL_K / 10;
    if c.gauges[JAUGE_DEFIANCE as usize] as i32 > DEFIANCE_FREE {
        t -= (c.gauges[JAUGE_DEFIANCE as usize] as i32 - DEFIANCE_FREE) / 2;
    }
    if c.debt as i32 - c.debt_start as i32 > DEBT_OPN_REF {
        let ex = c.debt as i32 - c.debt_start as i32 - DEBT_OPN_REF;
        // Overflows s32 beyond ex = 46340 (opinion.c:67): wraps like the 32-bit multiply.
        t -= ex.wrapping_mul(ex) / DEBT_OPN_DIV;
    }
    t += sim_plan_opinion(&plan, e as u8) as i32;
    if c.pm == PM_TECHNOCRATE {
        t -= TECHNO_POP;
    }
    if c.mandate > 0 {
        t -= WEAR_BASE + WEAR_SPAN * c.turn as i32 / sim_mandate_turns(c) as i32;
    }
    if c.cohab != 0 && t < COHAB_OPINION_REF {
        t = COHAB_OPINION_REF - (COHAB_OPINION_REF - t) * 2 / 3;
    }
    sim_clamp(t, OPINION_MIN, OPINION_MAX)
}

/// One turn of opinion: inertia and noise per electorate (5 draws), then erosion of the
/// grace (opinion.c:79-96). `turns_per_year == 0` is a division by zero, as in C.
#[inline(always)]
pub fn sim_opinion_update(c: &mut Country) {
    let tpy = c.turns_per_year as i16;
    let noise = if tpy > 4 { OPN_NOISE_M } else { OPN_NOISE };

    for e in 0..ELEC_COUNT as usize {
        let mut o = c.opinion[e] as i32;
        let gap = sim_opinion_target(c, e as u8) as i32 - o;
        o += sim_step(gap, &mut c.acc_opinion[e], tpy) as i32;
        o += c.rng.range(-noise, noise) as i32;
        c.opinion[e] = sim_clamp(o, OPINION_MIN, OPINION_MAX);
    }

    // Grace erosion, computed from the start of the mandate.
    let start = if c.mandate != 0 {
        GRACE_START2
    } else {
        GRACE_START1
    };
    c.grace = sim_clamp(start - GRACE_PER_YEAR * c.turn as i32 / tpy as i32, 0, 1000);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;
    use crate::test_util::{Hash, named_cases, state_country};

    // Expected values printed by the C reference (all of src/sim at v4.1, compiled for the PC).
    #[test]
    fn named_cases_match_c() {
        let want = [
            (
                [563, 533, 503, 523, 563],
                [507, 500, 502, 498, 516],
                [3, 1, 3, 3, 3],
                120,
            ),
            (
                [29, 72, 82, 127, 0],
                [456, 460, 467, 464, 460],
                [-3, -8, -10, -1, -8],
                0,
            ),
            (
                [1000, 972, 998, 844, 1000],
                [617, 610, 626, 579, 626],
                [0, 0, 2, 0, 0],
                120,
            ),
        ];
        for (mut c, (target, opinion, acc, grace)) in named_cases().into_iter().zip(want) {
            assert_eq!(
                core::array::from_fn(|e| sim_opinion_target(&c, e as u8)),
                target
            );
            sim_opinion_update(&mut c);
            assert_eq!((c.opinion, c.acc_opinion, c.grace), (opinion, acc, grace));
            assert_eq!(c.rng.state, 2_398_689_233); // five draws from state 1
        }
    }

    #[test]
    fn generated_targets_match_c() {
        for (seed, wild, want) in [(2026, false, 0xEE35_15BB), (2027, true, 0xBDD6_87AA)] {
            let mut r = Rng { state: seed };
            let mut h = Hash::new();
            for _ in 0..20_000 {
                let c = state_country(&mut r, wild);
                for e in 0..ELEC_COUNT {
                    h.add(sim_opinion_target(&c, e) as i32);
                }
            }
            assert_eq!(h.0, want, "wild: {wild}");
        }
    }

    #[test]
    fn generated_updates_match_c() {
        for (seed, wild, want) in [(2026, false, 0x1FBC_03A9), (2027, true, 0x8C29_932F)] {
            let mut r = Rng { state: seed };
            let mut h = Hash::new();
            for _ in 0..20_000 {
                let mut c = state_country(&mut r, wild);
                for _ in 0..4 {
                    let before = c;
                    sim_opinion_update(&mut c);
                    for e in 0..ELEC_COUNT as usize {
                        h.add(c.opinion[e] as i32);
                        h.add(c.acc_opinion[e] as i32);
                    }
                    h.add(c.grace as i32);
                    h.add(c.rng.state as i32);
                    let untouched = Country {
                        opinion: before.opinion,
                        acc_opinion: before.acc_opinion,
                        grace: before.grace,
                        rng: before.rng,
                        ..c
                    };
                    assert_eq!(untouched, before);
                    c.turn = c.turn.wrapping_add(1);
                }
            }
            assert_eq!(h.0, want, "wild: {wild}");
        }
    }

    /// Outside the domain of the C: no panic.
    #[test]
    fn out_of_domain_does_not_panic() {
        let mut c = named_cases()[0];
        c.orientation = 255;
        c.debt = i16::MAX;
        c.debt_start = i16::MIN;
        assert_eq!(sim_opinion_target(&c, ELEC_COUNT), 0);
        sim_opinion_update(&mut c);
    }
}
