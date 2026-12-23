//! Translation of `src/sim/economy.c` (reference tag v4.1): economic dynamics.

use crate::budget::{
    BudgetPlan, sim_budget_current_plan, sim_plan_deficit, sim_plan_growth, sim_plan_tension,
};
use crate::sim::sim_step;
use crate::sim_state::*;

/// Growth trend without the pillars, in hundredths of a point.
const TREND_BASE: i32 = 110;
/// Potential growth (Okun).
const GROWTH_POT: i32 = 110;
const GROWTH_NOISE: i16 = 25;
/// Noise per turn at 12 turns a year.
const GROWTH_NOISE_M: i16 = 14;
const UNEMP_STRUCT: i32 = 750;
const DEFICIT_BASE: i32 = 45;
const DEBT_REF: i32 = 1100;
const DEBT_CONSOL: i32 = 120;
const INFLATION: i32 = 200;
const TENSION_BASE: i32 = 20;
const TECHNO_TREND: i32 = 30;
const RISK_DEBT: i16 = 1200;
const RISK_DEFICIT: i16 = 10;
const RISK_PER_TENTH: i32 = 5;

/// Growth trend: base, Economy and Technology pillars, budget, prime minister
/// (economy.c:20-32).
fn growth_trend(c: &Country) -> i16 {
    let plan: BudgetPlan = sim_budget_current_plan(c);
    let mut t: i32 = TREND_BASE
        + (c.pillars[PIL_ECONOMIE as usize] as i32 - 500) / 5
        + (c.pillars[PIL_TECHNOLOGIE as usize] as i32 - 500) / 10
        + sim_plan_growth(&plan) as i32;
    if c.debt > RISK_DEBT && sim_plan_deficit(&plan) > RISK_DEFICIT {
        t -= RISK_PER_TENTH * (sim_plan_deficit(&plan) as i32 - RISK_DEFICIT as i32);
    }
    if c.pm == PM_TECHNOCRATE {
        t += TECHNO_TREND;
    }
    t as i16
}

// `inline(always)`: keeps the C-ABI wrapper of mp-ffi from being a bare tail call (see regions.rs).
/// One turn of economy: growth, unemployment, debt, then social tension; one draw
/// (economy.c:34-77). `turns_per_year == 0` is a division by zero, as in C.
#[inline(always)]
pub fn sim_economy_update(c: &mut Country) {
    let tpy = c.turns_per_year as i16;
    let noise = if tpy > 4 {
        GROWTH_NOISE_M
    } else {
        GROWTH_NOISE
    };
    let plan = sim_budget_current_plan(c);

    // Growth: back towards the trend, plus noise.
    let gap = growth_trend(c) as i32 - c.growth as i32;
    let step = sim_step(gap, &mut c.acc_growth, tpy) as i32;
    let v = c.growth as i32 + step + c.rng.range(-noise, noise) as i32;
    c.growth = sim_clamp(v, GROWTH_MIN, GROWTH_MAX);

    // Unemployment (Okun's law), from the new growth.
    let v = -(c.growth as i32 - GROWTH_POT) / 2 + (UNEMP_STRUCT - c.unemployment as i32) / 10;
    let v = c.unemployment as i32 + sim_step(v, &mut c.acc_unemp, tpy) as i32;
    c.unemployment = sim_clamp(v, UNEMP_MIN, UNEMP_MAX);

    // Debt: yearly change = deficit - debt * nominal growth, in hundredths of a point.
    let deficit =
        DEFICIT_BASE + (c.unemployment as i32 - 750) / 10 + sim_plan_deficit(&plan) as i32
            - (c.debt as i32 - DEBT_REF) / DEBT_CONSOL;
    let annual = deficit * 10 - c.debt as i32 * (c.growth as i32 + INFLATION) / 1000;
    let acc = c.debt_acc as i32 + annual;
    let div = 10 * tpy as i32;
    let delta = acc / div;
    c.debt_acc = (acc - delta * div) as i16;
    c.debt = sim_clamp(c.debt as i32 + delta, DEBT_MIN, DEBT_MAX);

    // Social tension: target from unemployment, the Social pillar and the budget.
    let target = TENSION_BASE + (c.unemployment as i32 - 750) / 25
        - (c.pillars[PIL_SOCIAL as usize] as i32 - 500) / 25
        + sim_plan_tension(&plan) as i32;
    let t = c.gauges[JAUGE_TENSION as usize] as i32;
    let target = sim_clamp(target, 0, GAUGE_MAX) as i32;
    let t = t + sim_step(target - t, &mut c.acc_tension, tpy) as i32;
    c.gauges[JAUGE_TENSION as usize] = sim_clamp(t, 0, GAUGE_MAX) as u8;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;
    use crate::test_util::{Hash, named_cases, state_country};

    // Expected values printed by the C reference (all of src/sim at v4.1, compiled for the PC).
    #[test]
    fn named_cases_match_c() {
        // growth, acc, unemployment, acc, debt, acc, tension, acc
        let want = [
            [85, 0, 753, 0, 1103, 17, 20, 0],
            [-279, 10, 1212, 5, 1410, 0, 22, 8],
            [645, 0, 200, 0, 1272, -8, 15, 0],
        ];
        for (mut c, want) in named_cases().into_iter().zip(want) {
            sim_economy_update(&mut c);
            let got = [
                c.growth,
                c.acc_growth,
                c.unemployment,
                c.acc_unemp,
                c.debt,
                c.debt_acc,
                c.gauges[JAUGE_TENSION as usize] as i16,
                c.acc_tension,
            ];
            assert_eq!(got, want);
            assert_eq!(c.rng.state, 270_369); // one draw from state 1
        }
    }

    #[test]
    fn generated_updates_match_c() {
        for (seed, wild, want) in [(2026, false, 0x1B48_EA53), (2027, true, 0x5A2A_19AA)] {
            let mut r = Rng { state: seed };
            let mut h = Hash::new();
            for _ in 0..20_000 {
                let mut c = state_country(&mut r, wild);
                for _ in 0..4 {
                    let before = c;
                    sim_economy_update(&mut c);
                    h.add(c.growth as i32);
                    h.add(c.acc_growth as i32);
                    h.add(c.unemployment as i32);
                    h.add(c.acc_unemp as i32);
                    h.add(c.debt as i32);
                    h.add(c.debt_acc as i32);
                    h.add(c.gauges[JAUGE_TENSION as usize] as i32);
                    h.add(c.acc_tension as i32);
                    h.add(c.rng.state as i32);
                    let mut untouched = Country {
                        growth: before.growth,
                        acc_growth: before.acc_growth,
                        unemployment: before.unemployment,
                        acc_unemp: before.acc_unemp,
                        debt: before.debt,
                        debt_acc: before.debt_acc,
                        acc_tension: before.acc_tension,
                        rng: before.rng,
                        ..c
                    };
                    untouched.gauges[JAUGE_TENSION as usize] =
                        before.gauges[JAUGE_TENSION as usize];
                    assert_eq!(untouched, before);
                }
            }
            assert_eq!(h.0, want, "wild: {wild}");
        }
    }
}
