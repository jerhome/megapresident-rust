//! Translation of `src/sim/budget.c` / `budget.h` (reference tag v4.1), in progress: only the
//! leaf functions called by the translated modules. Not exported: budget.c still defines the C
//! symbols.

use crate::sim_state::*;

/// Budget plan: level (-2..+2) of each line; for taxes, + is a rise.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BudgetPlan {
    pub lvl: [i8; BUD_LINES],
}

/// Effects of one level (+1) of a line (`BudLine`, budget.c:7-14).
pub struct BudLine {
    /// Tenths of a GDP point per year.
    pub deficit: i8,
    /// Hundredths of a point.
    pub growth: i8,
    /// Gauge points.
    pub tension: i8,
    /// Vote orientation.
    pub orient: i8,
    /// Tenths of %, per electorate.
    pub opinion: [i8; ELEC_COUNT as usize],
    /// Tenths of a point per quarter, per pillar.
    pub pillar: [i8; PIL_TOTAL as usize],
}

const fn bl(
    deficit: i8,
    growth: i8,
    tension: i8,
    orient: i8,
    opinion: [i8; ELEC_COUNT as usize],
    pillar: [i8; PIL_TOTAL as usize],
) -> BudLine {
    BudLine {
        deficit,
        growth,
        tension,
        orient,
        opinion,
        pillar,
    }
}

/// `bud_line` (budget.c:16-23), in `BUD_*` order.
pub static BUD_LINE: [BudLine; BUD_LINES] = [
    bl(5, 5, -2, -15, [10, 3, -3, 10, 3], [3, 0, 0, 0, 0, 0]),
    bl(3, 5, 0, -10, [2, 5, 3, 0, 10], [1, 0, 3, 0, 0, 0]),
    bl(3, 0, 0, 15, [2, 3, 2, 8, -3], [0, 0, 0, 0, 3, 1]),
    bl(4, 10, -1, -10, [0, 3, 3, -2, 8], [0, 1, 0, 3, 0, 0]),
    bl(-6, -10, 2, 0, [-6, -10, -8, -6, -3], [0, 0, 0, 0, 0, 0]),
    bl(-5, -15, -1, -20, [3, 0, -10, -2, 2], [0, -3, 0, 0, 0, 0]),
];

/// Asymmetric multiplier of the levels -2..+2, halved afterwards (budget.c:27).
static BUD_MULT: [i8; 5] = [-5, -2, 0, 2, 3];
/// Same for taxes, with the opposite asymmetry (budget.c:30).
static BUD_MULT_TAX: [i8; 5] = [-3, -2, 0, 2, 5];
/// Sensitivity of each electorate to the deficit (budget.c:33).
static BUD_K_SERIOUS: [u8; ELEC_COUNT as usize] = [0, 3, 10, 6, 0];

const MARKET_DIV: i32 = 7;

#[inline(always)]
fn lvl_ok(l: i8) -> i8 {
    l.clamp(BUD_LVL_MIN, BUD_LVL_MAX)
}

/// Plan in force (budget.c:82-86).
#[inline]
pub fn sim_budget_current_plan(c: &Country) -> BudgetPlan {
    BudgetPlan { lvl: c.budget_lvl }
}

/// Deficit of the plan relative to balance, in tenths of a GDP point per year (budget.c:112-118).
pub fn sim_plan_deficit(p: &BudgetPlan) -> i16 {
    let mut d: i32 = 0;
    for (&l, line) in p.lvl.iter().zip(BUD_LINE.iter()) {
        d += lvl_ok(l) as i32 * line.deficit as i32;
    }
    d as i16
}

/// Effect on the growth trend, in hundredths of a point (budget.c:120-126).
pub fn sim_plan_growth(p: &BudgetPlan) -> i16 {
    let mut g: i32 = 0;
    for (&l, line) in p.lvl.iter().zip(BUD_LINE.iter()) {
        g += lvl_ok(l) as i32 * line.growth as i32;
    }
    g as i16
}

/// Effect on the tension target, in points (budget.c:128-134).
pub fn sim_plan_tension(p: &BudgetPlan) -> i16 {
    let mut t: i32 = 0;
    for (&l, line) in p.lvl.iter().zip(BUD_LINE.iter()) {
        t += lvl_ok(l) as i32 * line.tension as i32;
    }
    t as i16
}

/// Value of a level times 2; the caller halves the result (budget.c:137-141).
fn asym(line: usize, lvl: i8, v: i32) -> i32 {
    let m = if line >= BUD_IMPOT_MENAGES {
        &BUD_MULT_TAX
    } else {
        &BUD_MULT
    };
    m[(lvl_ok(lvl) - BUD_LVL_MIN) as usize] as i32 * v
}

/// Effect on the opinion target of an electorate, in tenths of % (budget.c:149-162).
/// Invalid electorate: 0.
pub fn sim_plan_opinion(p: &BudgetPlan, e: u8) -> i16 {
    if e >= ELEC_COUNT {
        return 0;
    }
    let e = e as usize;
    let mut t: i32 = 0;
    for (i, (&l, line)) in p.lvl.iter().zip(BUD_LINE.iter()).enumerate() {
        t += asym(i, l, line.opinion[e] as i32);
    }
    t /= 2;
    let d = sim_plan_deficit(p) as i32;
    t -= d * BUD_K_SERIOUS[e] as i32 / 10;
    if d > 0 {
        t -= d * d / MARKET_DIV;
    }
    t as i16
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::Hash;

    // Expected values printed by the C reference (budget.c at v4.1, compiled for the PC).
    #[test]
    fn sample_plans_match_c() {
        // (levels, [deficit, growth, tension], opinion per electorate + invalid one)
        let cases = [
            ([0, 0, 0, 0, 0, 0], [0, 0, 0], [0, 0, 0, 0, 0, 0]),
            ([1, 1, 0, 1, 0, 0], [12, 20, -3], [-8, -12, -29, -19, 1, 0]),
            (
                [-1, 0, 0, -1, 1, 0],
                [-15, -25, 5],
                [-16, -12, 7, -5, -14, 0],
            ),
            (
                [2, 2, 2, 2, -2, -2],
                [52, 90, -8],
                [-361, -365, -404, -381, -358, 0],
            ),
            (
                [-2, -2, -2, -2, 2, 2],
                [-52, -90, 8],
                [-42, -45, -5, -29, -47, 0],
            ),
            (
                [127, -128, 3, -3, 127, -128],
                [0, -10, 4],
                [-6, -36, -21, 20, -55, 0],
            ),
        ];
        for (lvl, effects, opinion) in cases {
            let c = Country {
                budget_lvl: lvl,
                ..Country::default()
            };
            let p = sim_budget_current_plan(&c);
            assert_eq!(p.lvl, lvl); // copied as is, not clamped
            assert_eq!(
                [
                    sim_plan_deficit(&p),
                    sim_plan_growth(&p),
                    sim_plan_tension(&p)
                ],
                effects
            );
            assert_eq!(
                core::array::from_fn(|e| sim_plan_opinion(&p, e as u8)),
                opinion
            );
        }
    }

    /// Every plan with levels in -3..=3 (7^6), hence clamping included.
    #[test]
    fn all_plans_match_c() {
        let mut h = Hash::new();
        for k in 0..117_649 {
            let mut n = k;
            let mut p = BudgetPlan::default();
            for l in p.lvl.iter_mut() {
                *l = (n % 7 - 3) as i8;
                n /= 7;
            }
            h.add(sim_plan_deficit(&p) as i32);
            h.add(sim_plan_growth(&p) as i32);
            h.add(sim_plan_tension(&p) as i32);
            for e in 0..=ELEC_COUNT {
                h.add(sim_plan_opinion(&p, e) as i32);
            }
        }
        assert_eq!(h.0, 0x15E6_A491);
    }
}
