//! Translation of `src/sim/budget.c` / `budget.h` (reference tag v4.1): detailed yearly budget.

use crate::cohab::sim_cohab_camp;
use crate::effects::{EFF_DEFIANCE, sim_apply_effect};
use crate::parliament::{VoteResult, parl_group_score, parl_threshold, parl_vote};
use crate::senate::sim_senate_has_majority;
use crate::sim::{sim_mandate_over, sim_player_orientation, sim_quarter};
use crate::sim_state::*;

/// Political capital spent to force the budget through (budget.h:19).
pub const BUDGET_493_CP: u8 = 4;
/// Political capital spent on the definitive reading (budget.h:20).
pub const BUDGET_SENATE_CP: u8 = 1;

// Results of the actions (budget.h:22-23).
pub const BUDGET_OK: u8 = 0;
pub const BUDGET_ERR_NOT_DUE: u8 = 1;
pub const BUDGET_ERR_ID: u8 = 2;
pub const BUDGET_ERR_CP: u8 = 3;
pub const BUDGET_ERR_NO_AMEND: u8 = 4;

/// Budget plan (`BudgetPlan`, budget.h:26), 6 bytes: level (-2..+2) of each line; for taxes,
/// + is a rise.
#[repr(C)]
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

/// `bud_preset` (budget.c:36-40), in `BUDGET_*` order.
static BUD_PRESET: [[i8; BUD_LINES]; BUDGET_COUNT as usize] =
    [[-1, 0, 0, -1, 1, 0], [0, 0, 0, 0, 0, 0], [1, 1, 0, 1, 0, 0]];

/// Plans of the opposition prime minister, by camp (budget.c:43-47).
static BUD_COHAB: [[i8; BUD_LINES]; ORIENT_COUNT as usize] = [
    [1, 1, 0, 1, 0, 1],
    [0, 0, 0, 0, 0, 0],
    [-1, 0, 1, -1, 0, -1],
];

/// Share of the gap to 50 that a pillar loses each quarter (budget.c:49).
const PILLAR_RECALL: i32 = 12;
/// Opinion loss: deficit squared / 7 (budget.c:50).
const MARKET_DIV: i32 = 7;
/// Deficit above which the budget is "insincere" (budget.c:51).
const INSINCERE_DEFICIT: i16 = 15;

#[inline(always)]
fn lvl_ok(l: i8) -> i8 {
    l.clamp(BUD_LVL_MIN, BUD_LVL_MAX)
}

/// One level towards 0; `l` must not be 0 (budget.c:231 and 292).
#[inline(always)]
fn step_back(l: i8) -> i8 {
    if l > 0 { l - 1 } else { l + 1 }
}

// `inline(always)` on the public functions: the C-ABI wrappers in mp-ffi must not be bare tail
// calls, which LLVM emits as BRA.L (see regions.rs).

/// 1 if the budget of the year must be presented now: 4th quarter, not adopted yet, no
/// cohabitation (budget.c:55-61). Defined for `turns_per_year == 0`: the mandate is then over.
#[inline(always)]
pub fn sim_budget_due(c: &Country) -> u8 {
    if c.status != STATUS_PLAYING || c.budget_done != 0 {
        return 0;
    }
    if sim_mandate_over(c) != 0 {
        return 0;
    }
    if c.cohab != 0 {
        return 0;
    }
    (sim_quarter(c) == 3) as u8
}

/// Plan of a preset, the balanced one if `preset` is invalid (budget.c:64-69).
#[inline(always)]
pub fn sim_budget_preset_plan(preset: u8) -> BudgetPlan {
    let preset = if preset >= BUDGET_COUNT {
        BUDGET_EQUILIBRE
    } else {
        preset
    };
    BudgetPlan {
        lvl: BUD_PRESET[preset as usize],
    }
}

/// Preset with exactly this plan (levels not clamped), `BUDGET_PERSO` if none
/// (budget.c:71-80).
#[inline(always)]
pub fn sim_budget_plan_preset(p: &BudgetPlan) -> u8 {
    for (b, preset) in BUD_PRESET.iter().enumerate() {
        // Not `==` on the arrays, which may become a call to `memcmp`.
        if p.lvl.iter().zip(preset).all(|(l, q)| l == q) {
            return b as u8;
        }
    }
    BUDGET_PERSO
}

/// Plan in force, not clamped (budget.c:82-86).
#[inline(always)]
pub fn sim_budget_current_plan(c: &Country) -> BudgetPlan {
    BudgetPlan { lvl: c.budget_lvl }
}

/// Clamps every level to -2..+2 (budget.c:88-92).
#[inline(always)]
pub fn sim_budget_plan_clamp(p: &mut BudgetPlan) {
    for l in p.lvl.iter_mut() {
        *l = lvl_ok(*l);
    }
}

/// Puts a plan in force, once clamped (budget.c:94-101).
#[inline(always)]
pub fn budget_set_current(c: &mut Country, p: &BudgetPlan) {
    let mut q = *p;
    sim_budget_plan_clamp(&mut q);
    c.budget_lvl = q.lvl;
    c.budget = sim_budget_plan_preset(&q);
}

/// Vote orientation of the plan, -100 (left) to +100 (right) (budget.c:104-110).
#[inline(always)]
pub fn sim_plan_orientation(c: &Country, p: &BudgetPlan) -> i8 {
    let mut o: i32 = sim_player_orientation(c) as i32 / 2;
    for (&l, line) in p.lvl.iter().zip(BUD_LINE.iter()) {
        o += lvl_ok(l) as i32 * line.orient as i32;
    }
    sim_clamp(o, -100, 100) as i8
}

/// Deficit of the plan relative to balance, in tenths of a GDP point per year (budget.c:112-118).
#[inline(always)]
pub fn sim_plan_deficit(p: &BudgetPlan) -> i16 {
    let mut d: i32 = 0;
    for (&l, line) in p.lvl.iter().zip(BUD_LINE.iter()) {
        d += lvl_ok(l) as i32 * line.deficit as i32;
    }
    d as i16
}

/// Effect on the growth trend, in hundredths of a point (budget.c:120-126).
#[inline(always)]
pub fn sim_plan_growth(p: &BudgetPlan) -> i16 {
    let mut g: i32 = 0;
    for (&l, line) in p.lvl.iter().zip(BUD_LINE.iter()) {
        g += lvl_ok(l) as i32 * line.growth as i32;
    }
    g as i16
}

/// Effect on the tension target, in points (budget.c:128-134).
#[inline(always)]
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

/// Effect of a single line on an electorate, in tenths of %, without the deficit
/// (budget.c:143-147). Invalid line or electorate: 0.
#[inline(always)]
pub fn sim_budget_line_opinion(line: u8, lvl: i8, e: u8) -> i16 {
    if line as usize >= BUD_LINES || e >= ELEC_COUNT {
        return 0;
    }
    let line = line as usize;
    (asym(line, lvl, BUD_LINE[line].opinion[e as usize] as i32) / 2) as i16
}

/// Effect on the opinion target of an electorate, in tenths of % (budget.c:149-162).
/// Invalid electorate: 0.
#[inline(always)]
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

/// Effect on a pillar per quarter, in tenths of a point (budget.c:164-171). Invalid pillar: 0.
#[inline(always)]
pub fn sim_plan_pillar(p: &BudgetPlan, pil: u8) -> i16 {
    if pil >= PIL_TOTAL {
        return 0;
    }
    let mut t: i32 = 0;
    for (i, (&l, line)) in p.lvl.iter().zip(BUD_LINE.iter()).enumerate() {
        t += asym(i, l, line.pillar[pil as usize] as i32);
    }
    (t / 2) as i16
}

/// Vote score lost with each group other than the player's by an "insincere" budget
/// (budget.c:173-177).
#[inline(always)]
pub fn sim_plan_insincere_malus(p: &BudgetPlan) -> i16 {
    let d = sim_plan_deficit(p);
    if d > INSINCERE_DEFICIT {
        (d - INSINCERE_DEFICIT) / 2
    } else {
        0
    }
}

/// `parl_vote` with the insincerity malus (budget.c:181-198). Like it, writes every field of
/// `out`, not the padding.
// Inlined too: `sim_budget_plan_preview` is nothing but this call.
#[inline(always)]
fn plan_vote(c: &Country, p: &BudgetPlan, out: &mut VoteResult) {
    let malus = sim_plan_insincere_malus(p);
    let o = sim_plan_orientation(c, p);
    if malus == 0 {
        parl_vote(c, o, out);
        return;
    }
    out.votes_pour = 0;
    out.votes_contre = 0;
    for g in 0..GRP_COUNT {
        let i = g as usize;
        let mut s = parl_group_score(c, g, o);
        if g != c.player_group {
            s -= malus;
        }
        out.score[i] = s;
        out.pour[i] = (s >= parl_threshold(c, g)) as u8;
        if out.pour[i] != 0 {
            out.votes_pour = out.votes_pour.wrapping_add(c.seats[i]);
        } else {
            out.votes_contre = out.votes_contre.wrapping_add(c.seats[i]);
        }
    }
    out.adopted = (out.votes_pour >= SEATS_MAJORITY) as u8;
}

/// Preview of the vote on this plan (budget.c:200-203).
#[inline(always)]
pub fn sim_budget_plan_preview(c: &Country, p: &BudgetPlan, out: &mut VoteResult) {
    plan_vote(c, p, out);
}

/// Line + 1 with the most left-leaning contribution, the first one on a tie; 0 if none leans
/// left (budget.c:208-217).
#[inline(always)]
fn amend_line_of(p: &BudgetPlan) -> u8 {
    let mut worst: i32 = 0;
    let mut best = 0;
    for (i, (&l, line)) in p.lvl.iter().zip(BUD_LINE.iter()).enumerate() {
        let v = lvl_ok(l) as i32 * line.orient as i32;
        if v < worst {
            worst = v;
            best = (i + 1) as u8;
        }
    }
    best
}

/// Line + 1 that the Senate would amend, 0 if none, during a cohabitation or if the
/// presidential bloc holds the Senate (budget.c:219-223).
#[inline(always)]
pub fn sim_budget_senate_amend_line(c: &Country, p: &BudgetPlan) -> u8 {
    if c.cohab != 0 || sim_senate_has_majority(c) != 0 {
        return 0;
    }
    amend_line_of(p)
}

/// Moves the amended line one level towards 0 (budget.c:226-232). Its level is never 0: its
/// contribution is negative.
#[inline(always)]
fn amend_apply(c: &mut Country, p: &mut BudgetPlan, line1: u8) {
    let i = (line1 - 1) as usize;
    c.bud_amend_line = line1;
    c.bud_amend_from = p.lvl[i];
    p.lvl[i] = step_back(p.lvl[i]);
}

/// Puts an adopted plan in force, amended by the Senate if it can (budget.c:235-246).
fn budget_adopt(c: &mut Country, p: &BudgetPlan) {
    let mut q = *p;
    sim_budget_plan_clamp(&mut q);
    c.bud_amend_line = 0;
    c.bud_amend_from = 0;
    let am = sim_budget_senate_amend_line(c, &q);
    if am != 0 {
        amend_apply(c, &mut q, am);
    }
    budget_set_current(c, &q);
    c.budget_done = 1;
}

/// Vote on the plan: `BUDGET_OK` if it took place, adopted or not; `out` is untouched if it is
/// refused (budget.c:248-255).
#[inline(always)]
pub fn sim_budget_plan_vote(c: &mut Country, p: &BudgetPlan, out: &mut VoteResult) -> u8 {
    if sim_budget_due(c) == 0 {
        return BUDGET_ERR_NOT_DUE;
    }
    plan_vote(c, p, out);
    if out.adopted != 0 {
        budget_adopt(c, p);
    } else {
        sim_apply_effect(c, EFF_DEFIANCE, 3);
    }
    BUDGET_OK
}

/// Forces the plan through without a vote; the Senate may still amend it (budget.c:257-269).
#[inline(always)]
pub fn sim_budget_plan_force(c: &mut Country, p: &BudgetPlan) -> u8 {
    if sim_budget_due(c) == 0 {
        return BUDGET_ERR_NOT_DUE;
    }
    if c.cp < BUDGET_493_CP {
        return BUDGET_ERR_CP;
    }
    c.cp -= BUDGET_493_CP;
    budget_adopt(c, p);
    sim_apply_effect(c, EFF_DEFIANCE, 8);
    for g in 0..GRP_COUNT {
        if g != c.player_group {
            let r = &mut c.relation[g as usize];
            *r = sim_clamp(*r as i32 - 1, 0, RELATION_MAX) as u8;
        }
    }
    BUDGET_OK
}

/// Line + 1 amended by the Senate in the budget in force, 0 if none (budget.c:271).
#[inline(always)]
pub fn sim_budget_amended_line(c: &Country) -> u8 {
    c.bud_amend_line
}

/// Definitive reading: restores the level the Senate amended (budget.c:273-285). As in C,
/// `bud_amend_line` is at most `BUD_LINES` (a panic here beyond it, out of bounds in C).
#[inline(always)]
pub fn sim_budget_definitive_reading(c: &mut Country) -> u8 {
    if c.bud_amend_line == 0 || c.budget_done == 0 {
        return BUDGET_ERR_NO_AMEND;
    }
    if c.cp < BUDGET_SENATE_CP {
        return BUDGET_ERR_CP;
    }
    c.cp -= BUDGET_SENATE_CP;
    let mut p = sim_budget_current_plan(c);
    p.lvl[(c.bud_amend_line - 1) as usize] = c.bud_amend_from;
    budget_set_current(c, &p);
    c.bud_amend_line = 0;
    c.bud_amend_from = 0;
    BUDGET_OK
}

/// No budget adopted: each spending moves one level towards 0, taxes stay
/// (budget.c:288-293). Levels are not clamped.
#[inline(always)]
pub fn sim_budget_reconduct_plan(p: &mut BudgetPlan) {
    for l in p.lvl[..BUD_IMPOT_MENAGES].iter_mut() {
        if *l != 0 {
            *l = step_back(*l);
        }
    }
}

/// Plan imposed by the opposition prime minister, its security line adjusted by the president
/// (budget.c:295-304).
#[inline(always)]
pub fn sim_cohab_plan(c: &Country) -> BudgetPlan {
    let camp = if c.cohab != 0 {
        sim_cohab_camp(c)
    } else {
        ORIENT_CENTRE
    };
    let mut out = BudgetPlan {
        lvl: BUD_COHAB[camp as usize],
    };
    let a = c.cohab_def_adj.clamp(-1, 1);
    out.lvl[BUD_SECURITE] = lvl_ok(out.lvl[BUD_SECURITE] + a);
    out
}

/// President's choice on the security line, limited to -1..+1 (budget.c:306-309).
#[inline(always)]
pub fn sim_cohab_set_defense(c: &mut Country, adjust: i8) {
    c.cohab_def_adj = adjust.clamp(-1, 1);
}

/// Closes the budget year and returns the line + 1 amended during it (budget.c:311-331).
/// Always writes both outputs: `reconduit` is 1 without an adopted budget, `gov` is 1 when the
/// plan of the opposition prime minister applies.
#[inline(always)]
pub fn budget_year_close(c: &mut Country, reconduit: &mut u8, gov: &mut u8) -> u8 {
    let amended = c.bud_amend_line;
    *reconduit = 0;
    *gov = 0;
    if c.cohab != 0 {
        let p = sim_cohab_plan(c);
        budget_set_current(c, &p);
        *gov = 1;
    } else if c.budget_done == 0 {
        let mut p = sim_budget_current_plan(c);
        sim_budget_reconduct_plan(&mut p);
        budget_set_current(c, &p);
        *reconduit = 1;
    }
    c.budget_done = 0;
    c.bud_amend_line = 0;
    c.bud_amend_from = 0;
    amended
}

/// Quarterly drift of the pillars: budget, then recall towards 50 (budget.c:333-342).
#[inline(always)]
pub fn budget_quarter_update(c: &mut Country) {
    let p = sim_budget_current_plan(c);
    for i in 0..PIL_TOTAL {
        let v = c.pillars[i as usize] as i32;
        c.pillars[i as usize] = sim_clamp(
            v + sim_plan_pillar(&p, i) as i32 + (500 - v) / PILLAR_RECALL,
            PILLAR_MIN,
            PILLAR_MAX,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;
    use crate::test_util::{Hash, full};
    use core::mem::{align_of, size_of};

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

    fn byte(r: &mut Rng) -> u8 {
        (r.next_u32() >> 16) as u8
    }

    fn hash_plan(h: &mut Hash, p: &BudgetPlan) {
        for l in p.lvl {
            h.add(l as i32);
        }
    }

    /// The functions that `all_plans_match_c` leaves out, on the same plans.
    #[test]
    fn all_plan_previews_match_c() {
        let mut h = Hash::new();
        for k in 0..117_649 {
            let mut n = k;
            let mut p = BudgetPlan::default();
            for l in p.lvl.iter_mut() {
                *l = (n % 7 - 3) as i8;
                n /= 7;
            }
            for orientation in 0..ORIENT_COUNT {
                let c = Country {
                    orientation,
                    ..Country::default()
                };
                h.add(sim_plan_orientation(&c, &p) as i32);
            }
            for pil in 0..=PIL_TOTAL {
                h.add(sim_plan_pillar(&p, pil) as i32);
            }
            h.add(sim_plan_insincere_malus(&p) as i32);
            h.add(sim_budget_plan_preset(&p) as i32);
            h.add(sim_budget_senate_amend_line(&Country::default(), &p) as i32);
            let mut q = p;
            sim_budget_plan_clamp(&mut q);
            hash_plan(&mut h, &q);
            q = p;
            sim_budget_reconduct_plan(&mut q);
            hash_plan(&mut h, &q);
        }
        assert_eq!(h.0, 0x0B92_3287);
    }

    #[test]
    fn small_domains_match_c() {
        let mut h = Hash::new();
        for line in 0..=7 {
            for lvl in i8::MIN..=i8::MAX {
                for e in 0..=6 {
                    h.add(sim_budget_line_opinion(line, lvl, e) as i32);
                }
            }
        }
        for preset in 0..=u8::MAX {
            hash_plan(&mut h, &sim_budget_preset_plan(preset));
        }
        for adjust in i8::MIN..=i8::MAX {
            for cohab in 0..2 {
                for cohab_group in 0..=6 {
                    let mut c = Country {
                        cohab,
                        cohab_group,
                        cohab_def_adj: adjust,
                        ..Country::default()
                    };
                    hash_plan(&mut h, &sim_cohab_plan(&c));
                    sim_cohab_set_defense(&mut c, adjust);
                    h.add(c.cohab_def_adj as i32);
                }
            }
        }
        assert_eq!(h.0, 0xF2B9_31EC);
    }

    /// Every field read by the module; any byte if `wild`, except `bud_amend_line` (at most 6
    /// in C). The field order is the draw order.
    fn bud_country(r: &mut Rng, wild: bool) -> Country {
        let pick = |r: &mut Rng, n: u16| if wild { byte(r) } else { r.below(n) as u8 };
        let level = |r: &mut Rng| {
            if wild {
                byte(r) as i8
            } else {
                r.range(-2, 2) as i8
            }
        };
        let mut c = Country::default();
        for p in c.pillars.iter_mut() {
            *p = if wild { full(r) } else { r.range(0, 1000) };
        }
        for v in c.gauges.iter_mut().chain(c.relation.iter_mut()) {
            *v = pick(r, 101);
        }
        for (seats, unit) in [(&mut c.seats, 50), (&mut c.senate, 35)] {
            for s in seats.iter_mut() {
                *s = if wild {
                    full(r) as u16
                } else {
                    r.below(6) * unit
                };
            }
        }
        c.turn = pick(r, 64);
        c.turns_per_year = if wild {
            byte(r)
        } else if r.below(2) != 0 {
            12
        } else {
            4
        };
        c.orientation = pick(r, 3);
        c.player_group = pick(r, 5);
        c.cp = pick(r, 8);
        c.status = (r.below(8) == 0) as u8;
        c.budget = pick(r, 4);
        c.budget_done = (r.below(4) == 0) as u8;
        c.cohab = (r.below(4) == 0) as u8;
        c.cohab_group = pick(r, 5);
        for l in c.budget_lvl.iter_mut() {
            *l = level(r);
        }
        c.bud_amend_line = r.below(7) as u8;
        c.bud_amend_from = level(r);
        c.cohab_def_adj = level(r);
        c
    }

    /// Every field written by the module.
    fn hash_country(h: &mut Hash, c: &Country) {
        for v in c.pillars {
            h.add(v as i32);
        }
        for v in c.gauges.iter().chain(&c.relation) {
            h.add(*v as i32);
        }
        h.add(c.cp as i32);
        h.add(c.budget as i32);
        h.add(c.budget_done as i32);
        for l in c.budget_lvl {
            h.add(l as i32);
        }
        h.add(c.bud_amend_line as i32);
        h.add(c.bud_amend_from as i32);
        h.add(c.cohab_def_adj as i32);
    }

    fn hash_vote(h: &mut Hash, v: &VoteResult) {
        for (p, s) in v.pour.iter().zip(v.score) {
            h.add(*p as i32);
            h.add(s as i32);
        }
        h.add(v.votes_pour as i32);
        h.add(v.votes_contre as i32);
        h.add(v.adopted as i32);
    }

    #[test]
    fn generated_countries_match_c() {
        for (seed, wild, want) in [(2031, false, 0x8CF8_F07A), (2032, true, 0xB6EF_8979)] {
            let mut r = Rng { state: seed };
            let mut h = Hash::new();
            for _ in 0..50_000 {
                let c = bud_country(&mut r, wild);
                let mut p = BudgetPlan::default();
                for l in p.lvl.iter_mut() {
                    *l = if wild {
                        byte(&mut r) as i8
                    } else {
                        r.range(-2, 2) as i8
                    };
                }
                h.add(sim_budget_due(&c) as i32);
                h.add(sim_plan_orientation(&c, &p) as i32);
                h.add(sim_budget_senate_amend_line(&c, &p) as i32);
                h.add(sim_budget_amended_line(&c) as i32);
                hash_plan(&mut h, &sim_cohab_plan(&c));
                // Preset: a refused vote leaves the result untouched.
                let preset = VoteResult {
                    pour: [0xAA; 5],
                    score: [0x2AAA; 5],
                    votes_pour: 0xAAAA,
                    votes_contre: 0xAAAA,
                    adopted: 0xAA,
                };
                let mut v = preset;
                sim_budget_plan_preview(&c, &p, &mut v);
                hash_vote(&mut h, &v);

                let mut k = c;
                let mut v = preset;
                h.add(sim_budget_plan_vote(&mut k, &p, &mut v) as i32);
                hash_vote(&mut h, &v);
                hash_country(&mut h, &k);
                // Chained: reads the amendment that the vote may have just written.
                h.add(sim_budget_definitive_reading(&mut k) as i32);
                hash_country(&mut h, &k);

                let mut k = c;
                h.add(sim_budget_plan_force(&mut k, &p) as i32);
                hash_country(&mut h, &k);

                let mut k = c;
                h.add(sim_budget_definitive_reading(&mut k) as i32);
                hash_country(&mut h, &k);

                let mut k = c;
                let (mut reconduit, mut gov) = (0xA1, 0xA2);
                h.add(budget_year_close(&mut k, &mut reconduit, &mut gov) as i32);
                h.add(reconduit as i32);
                h.add(gov as i32);
                hash_country(&mut h, &k);

                let mut k = c;
                budget_quarter_update(&mut k);
                hash_country(&mut h, &k);

                let mut k = c;
                budget_set_current(&mut k, &p);
                hash_country(&mut h, &k);
            }
            assert_eq!(h.0, want, "wild: {wild}");
        }
    }

    #[test]
    fn plan_layout() {
        assert_eq!((size_of::<BudgetPlan>(), align_of::<BudgetPlan>()), (6, 1));
    }

    #[test]
    fn stimulus_forced_then_amended_then_restored() {
        let mut c = Country {
            relation: [55, 80, 55, 30, 15],
            seats: [75, 140, 160, 120, 82],
            senate: [22, 58, 50, 118, 58],
            turns_per_year: 4,
            turn: 3,
            player_group: GRP_G2,
            orientation: ORIENT_GAUCHE,
            cp: 5,
            budget: BUDGET_EQUILIBRE,
            ..Country::default()
        };
        let p = sim_budget_preset_plan(BUDGET_RELANCE);
        assert_eq!(sim_budget_plan_force(&mut c, &p), BUDGET_OK);
        assert_eq!(c.budget_lvl, [0, 1, 0, 1, 0, 0]);
        assert_eq!((c.bud_amend_line, c.bud_amend_from), (1, 1));
        assert_eq!((c.cp, c.budget, c.budget_done), (1, BUDGET_PERSO, 1));
        assert_eq!((c.gauges[2], c.relation), (8, [54, 80, 54, 29, 14]));
        assert_eq!(sim_budget_plan_force(&mut c, &p), BUDGET_ERR_NOT_DUE);

        assert_eq!(sim_budget_definitive_reading(&mut c), BUDGET_OK);
        assert_eq!((c.budget_lvl, c.budget), (p.lvl, BUDGET_RELANCE));
        assert_eq!((c.cp, c.bud_amend_line, c.bud_amend_from), (0, 0, 0));
        assert_eq!(sim_budget_definitive_reading(&mut c), BUDGET_ERR_NO_AMEND);
    }
}
