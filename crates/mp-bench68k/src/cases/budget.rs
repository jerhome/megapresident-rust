//! Cases of `budget`. Every `BudgetPlan` and `VoteResult` lies in the output area of the state, filled beforehand: a
//! side writing the neighbours of a plan, the padding of a vote, a `const` input or the state in a preview differs.
//! `bud_amend_line` stays in `0..=6` for the definitive reading only: beyond, the C writes out of the plan.

use super::{OUT_FILL, Outcome, Sweep, bound_states};
use crate::{Bench, COUNTRY_WORDS, Func, RANDOM_CASES, State};
use mp_core::budget::BudgetPlan;
use mp_core::parliament::{GROUP_SEATS_START, VoteResult};
use mp_core::sim_state::{
    BUD_LINES, BUDGET_COUNT, Country, ELEC_COUNT, GRP_COUNT, PIL_TOTAL, STATUS_DESTITUE,
    STATUS_PLAYING,
};

/// The output area: a vote, then a plan at an odd offset (its alignment is 1), with filled bytes on both sides.
#[repr(C)]
struct Area {
    vote: VoteResult,
    gap: u8,
    plan: BudgetPlan,
    tail: [u8; 3],
}
const _: () = assert!(core::mem::offset_of!(Area, plan) == 23 && size_of::<Area>() == 32);

sides! {
    sim_budget_due / ref_sim_budget_due(c: *const Country) -> u8;
    sim_budget_preset_plan / ref_sim_budget_preset_plan(preset: u8, out: *mut BudgetPlan);
    sim_budget_plan_preset / ref_sim_budget_plan_preset(p: *const BudgetPlan) -> u8;
    sim_budget_current_plan / ref_sim_budget_current_plan(c: *const Country, out: *mut BudgetPlan);
    sim_budget_plan_clamp / ref_sim_budget_plan_clamp(p: *mut BudgetPlan);
    sim_plan_orientation / ref_sim_plan_orientation(c: *const Country, p: *const BudgetPlan) -> i8;
    sim_plan_deficit / ref_sim_plan_deficit(p: *const BudgetPlan) -> i16;
    sim_plan_growth / ref_sim_plan_growth(p: *const BudgetPlan) -> i16;
    sim_plan_tension / ref_sim_plan_tension(p: *const BudgetPlan) -> i16;
    sim_plan_opinion / ref_sim_plan_opinion(p: *const BudgetPlan, electorate: u8) -> i16;
    sim_budget_line_opinion / ref_sim_budget_line_opinion(line: u8, lvl: i8, electorate: u8) -> i16;
    sim_plan_pillar / ref_sim_plan_pillar(p: *const BudgetPlan, pillar: u8) -> i16;
    sim_plan_insincere_malus / ref_sim_plan_insincere_malus(p: *const BudgetPlan) -> i16;
    sim_budget_plan_preview / ref_sim_budget_plan_preview(c: *const Country, p: *const BudgetPlan, out: *mut VoteResult);
    sim_budget_senate_amend_line / ref_sim_budget_senate_amend_line(c: *const Country, p: *const BudgetPlan) -> u8;
    sim_budget_plan_vote / ref_sim_budget_plan_vote(c: *mut Country, p: *const BudgetPlan, out: *mut VoteResult) -> u8;
    sim_budget_plan_force / ref_sim_budget_plan_force(c: *mut Country, p: *const BudgetPlan) -> u8;
    sim_budget_amended_line / ref_sim_budget_amended_line(c: *const Country) -> u8;
    sim_budget_definitive_reading / ref_sim_budget_definitive_reading(c: *mut Country) -> u8;
    sim_budget_reconduct_plan / ref_sim_budget_reconduct_plan(p: *mut BudgetPlan);
    sim_cohab_plan / ref_sim_cohab_plan(c: *const Country, out: *mut BudgetPlan);
    sim_cohab_set_defense / ref_sim_cohab_set_defense(c: *mut Country, adjust: i8);
    budget_quarter_update / ref_budget_quarter_update(c: *mut Country);
    budget_set_current / ref_budget_set_current(c: *mut Country, p: *const BudgetPlan);
    budget_year_close / ref_budget_year_close(c: *mut Country, reconduit: *mut u8, gov: *mut u8) -> u8;
}

const DUE: Func = Func::named("sim_budget_due");
const PRESET_PLAN: Func = Func::named("sim_budget_preset_plan");
const PLAN_PRESET: Func = Func::named("sim_budget_plan_preset");
const CURRENT_PLAN: Func = Func::named("sim_budget_current_plan");
const CLAMP: Func = Func::named("sim_budget_plan_clamp");
const ORIENTATION: Func = Func::named("sim_plan_orientation");
const DEFICIT: Func = Func::named("sim_plan_deficit");
const GROWTH: Func = Func::named("sim_plan_growth");
const TENSION: Func = Func::named("sim_plan_tension");
const OPINION: Func = Func::named("sim_plan_opinion");
const LINE_OPINION: Func = Func::named("sim_budget_line_opinion");
const PILLAR: Func = Func::named("sim_plan_pillar");
const MALUS: Func = Func::named("sim_plan_insincere_malus");
const PREVIEW: Func = Func::named("sim_budget_plan_preview");
const AMEND_LINE: Func = Func::named("sim_budget_senate_amend_line");
const VOTE: Func = Func::named("sim_budget_plan_vote");
const FORCE: Func = Func::named("sim_budget_plan_force");
const AMENDED_LINE: Func = Func::named("sim_budget_amended_line");
const DEFINITIVE: Func = Func::named("sim_budget_definitive_reading");
const RECONDUCT: Func = Func::named("sim_budget_reconduct_plan");
const COHAB_PLAN: Func = Func::named("sim_cohab_plan");
const SET_DEFENSE: Func = Func::named("sim_cohab_set_defense");
const QUARTER_UPDATE: Func = Func::named("budget_quarter_update");
const SET_CURRENT: Func = Func::named("budget_set_current");
const YEAR_CLOSE: Func = Func::named("budget_year_close");

/// Returned value of a function, as compared by the bench.
trait Ret {
    fn word(self) -> u32;
}

impl Ret for () {
    fn word(self) -> u32 {
        0
    }
}

macro_rules! ret_int {
    ($($t:ty),*) => {$(
        impl Ret for $t {
            fn word(self) -> u32 {
                self as u32
            }
        }
    )*};
}
ret_int!(u8, i8, i16);

fn parts(s: &mut State) -> (*mut Country, *mut Area) {
    let (c, a) = s.country_and_out::<Area>();
    (c, a)
}

/// One case of `$reference` against `$name`, their arguments built from the `Country` and the output area.
macro_rules! cmp {
    ($b:expr, $func:expr, $args:expr, $before:expr, $reference:ident / $name:ident,
     |$c:ident, $a:ident| ($($arg:expr),*)) => {
        $b.case(
            $func,
            $args,
            $before,
            |s| {
                let ($c, $a) = parts(s);
                // SAFETY: `$c` is valid and exclusive, `$a` an aligned, initialized area outside it; the arguments
                // are within the domain of the function.
                Ret::word(unsafe { $reference($($arg),*) })
            },
            |s| {
                let ($c, $a) = parts(s);
                // SAFETY: as above.
                Ret::word(unsafe { $name($($arg),*) })
            },
        )
    };
}

fn filled(before: &State) -> State {
    let mut s = *before;
    s.0[COUNTRY_WORDS..].fill(OUT_FILL);
    s
}

/// The filled state with `lvl` as the plan of its area.
fn with_plan(before: &State, lvl: [i8; BUD_LINES]) -> State {
    let mut s = filled(before);
    let (_, a) = parts(&mut s);
    // SAFETY: `a` is the output area of `s`, exclusively borrowed; a `BudgetPlan` is bytes only.
    unsafe { (&raw mut (*a).plan).write(BudgetPlan { lvl }) };
    s
}

fn plan_preset(b: &mut Bench, s: &State) -> Outcome {
    cmp!(
        b,
        PLAN_PRESET,
        [0; 3],
        s,
        ref_sim_budget_plan_preset / sim_budget_plan_preset,
        |_c, a| (&raw const (*a).plan)
    )
}

fn totals(b: &mut Bench, s: &State) -> Outcome {
    cmp!(
        b,
        DEFICIT,
        [0; 3],
        s,
        ref_sim_plan_deficit / sim_plan_deficit,
        |_c, a| (&raw const (*a).plan)
    )?;
    cmp!(
        b,
        GROWTH,
        [0; 3],
        s,
        ref_sim_plan_growth / sim_plan_growth,
        |_c, a| (&raw const (*a).plan)
    )?;
    cmp!(
        b,
        TENSION,
        [0; 3],
        s,
        ref_sim_plan_tension / sim_plan_tension,
        |_c, a| (&raw const (*a).plan)
    )?;
    cmp!(
        b,
        MALUS,
        [0; 3],
        s,
        ref_sim_plan_insincere_malus / sim_plan_insincere_malus,
        |_c, a| (&raw const (*a).plan)
    )
}

fn opinion(b: &mut Bench, s: &State, e: u8) -> Outcome {
    cmp!(
        b,
        OPINION,
        [e as u32, 0, 0],
        s,
        ref_sim_plan_opinion / sim_plan_opinion,
        |_c, a| (&raw const (*a).plan, e)
    )
}

fn pillar(b: &mut Bench, s: &State, p: u8) -> Outcome {
    cmp!(
        b,
        PILLAR,
        [p as u32, 0, 0],
        s,
        ref_sim_plan_pillar / sim_plan_pillar,
        |_c, a| (&raw const (*a).plan, p)
    )
}

fn line_opinion(b: &mut Bench, s: &State, line: u8, lvl: i8, e: u8) -> Outcome {
    cmp!(
        b,
        LINE_OPINION,
        [line as u32, lvl as u32, e as u32],
        s,
        ref_sim_budget_line_opinion / sim_budget_line_opinion,
        |_c, _a| (line, lvl, e)
    )
}

fn orientation(b: &mut Bench, s: &State) -> Outcome {
    cmp!(
        b,
        ORIENTATION,
        [0; 3],
        s,
        ref_sim_plan_orientation / sim_plan_orientation,
        |c, a| (c, &raw const (*a).plan)
    )
}

fn preview(b: &mut Bench, s: &State) -> Outcome {
    cmp!(
        b,
        PREVIEW,
        [0; 3],
        s,
        ref_sim_budget_plan_preview / sim_budget_plan_preview,
        |c, a| (c, &raw const (*a).plan, &raw mut (*a).vote)
    )
}

fn amend_line(b: &mut Bench, s: &State) -> Outcome {
    cmp!(
        b,
        AMEND_LINE,
        [0; 3],
        s,
        ref_sim_budget_senate_amend_line / sim_budget_senate_amend_line,
        |c, a| (c, &raw const (*a).plan)
    )
}

fn vote(b: &mut Bench, s: &State) -> Outcome {
    cmp!(
        b,
        VOTE,
        [0; 3],
        s,
        ref_sim_budget_plan_vote / sim_budget_plan_vote,
        |c, a| (c, &raw const (*a).plan, &raw mut (*a).vote)
    )
}

fn force(b: &mut Bench, s: &State) -> Outcome {
    cmp!(
        b,
        FORCE,
        [0; 3],
        s,
        ref_sim_budget_plan_force / sim_budget_plan_force,
        |c, a| (c, &raw const (*a).plan)
    )
}

fn set_current(b: &mut Bench, s: &State) -> Outcome {
    cmp!(
        b,
        SET_CURRENT,
        [0; 3],
        s,
        ref_budget_set_current / budget_set_current,
        |c, a| (c, &raw const (*a).plan)
    )
}

fn clamp(b: &mut Bench, s: &State) -> Outcome {
    cmp!(
        b,
        CLAMP,
        [0; 3],
        s,
        ref_sim_budget_plan_clamp / sim_budget_plan_clamp,
        |_c, a| (&raw mut (*a).plan)
    )
}

fn reconduct(b: &mut Bench, s: &State) -> Outcome {
    cmp!(
        b,
        RECONDUCT,
        [0; 3],
        s,
        ref_sim_budget_reconduct_plan / sim_budget_reconduct_plan,
        |_c, a| (&raw mut (*a).plan)
    )
}

fn preset_plan(b: &mut Bench, s: &State, preset: u8) -> Outcome {
    cmp!(
        b,
        PRESET_PLAN,
        [preset as u32, 0, 0],
        &filled(s),
        ref_sim_budget_preset_plan / sim_budget_preset_plan,
        |_c, a| (preset, &raw mut (*a).plan)
    )
}

fn due(b: &mut Bench, s: &State) -> Outcome {
    cmp!(
        b,
        DUE,
        [0; 3],
        s,
        ref_sim_budget_due / sim_budget_due,
        |c, _a| (c)
    )
}

fn current_plan(b: &mut Bench, s: &State) -> Outcome {
    cmp!(
        b,
        CURRENT_PLAN,
        [0; 3],
        &filled(s),
        ref_sim_budget_current_plan / sim_budget_current_plan,
        |c, a| (c, &raw mut (*a).plan)
    )
}

fn cohab_plan(b: &mut Bench, s: &State) -> Outcome {
    cmp!(
        b,
        COHAB_PLAN,
        [0; 3],
        &filled(s),
        ref_sim_cohab_plan / sim_cohab_plan,
        |c, a| (c, &raw mut (*a).plan)
    )
}

fn amended_line(b: &mut Bench, s: &State) -> Outcome {
    cmp!(
        b,
        AMENDED_LINE,
        [0; 3],
        s,
        ref_sim_budget_amended_line / sim_budget_amended_line,
        |c, _a| (c)
    )
}

fn set_defense(b: &mut Bench, s: &State, adjust: i8) -> Outcome {
    cmp!(
        b,
        SET_DEFENSE,
        [adjust as u32, 0, 0],
        s,
        ref_sim_cohab_set_defense / sim_cohab_set_defense,
        |c, _a| (c, adjust)
    )
}

fn definitive(b: &mut Bench, s: &State) -> Outcome {
    let s = s.restrict(|c| c.bud_amend_line = c.bud_amend_line.min(BUD_LINES as u8));
    cmp!(
        b,
        DEFINITIVE,
        [0; 3],
        &s,
        ref_sim_budget_definitive_reading / sim_budget_definitive_reading,
        |c, _a| (c)
    )
}

fn quarter_update(b: &mut Bench, s: &State) -> Outcome {
    cmp!(
        b,
        QUARTER_UPDATE,
        [0; 3],
        s,
        ref_budget_quarter_update / budget_quarter_update,
        |c, _a| (c)
    )
}

/// The two outputs are two bytes of the plan area, so that their neighbours stay filled.
fn year_close(b: &mut Bench, s: &State) -> Outcome {
    cmp!(
        b,
        YEAR_CLOSE,
        [0; 3],
        &filled(s),
        ref_budget_year_close / budget_year_close,
        |c, a| (c, &raw mut (*a).gap, &raw mut (*a).tail[1])
    )
}

/// The functions of `Country` alone.
fn of_country(b: &mut Bench, s: &State) -> Outcome {
    due(b, s)?;
    current_plan(b, s)?;
    cohab_plan(b, s)?;
    amended_line(b, s)?;
    definitive(b, s)?;
    quarter_update(b, s)?;
    year_close(b, s)
}

/// Every function taking a plan, `s` holding it: previews with every electorate and pillar, then the writers.
fn of_plan(b: &mut Bench, s: &State) -> Outcome {
    plan_preset(b, s)?;
    totals(b, s)?;
    for e in [0, 1, 2, 3, 4, ELEC_COUNT, u8::MAX] {
        opinion(b, s, e)?;
    }
    for p in [0, 1, 2, 3, 4, 5, PIL_TOTAL, u8::MAX] {
        pillar(b, s, p)?;
    }
    orientation(b, s)?;
    preview(b, s)?;
    amend_line(b, s)?;
    vote(b, s)?;
    force(b, s)?;
    set_current(b, s)?;
    clamp(b, s)?;
    reconduct(b, s)
}

/// A running game on which the budget is due, outside cohabitation, with capital to force it.
fn open(c: &mut Country) {
    c.status = STATUS_PLAYING;
    c.turns_per_year = 4;
    c.turn = 3;
    c.mandate = 0;
    c.budget_done = 0;
    c.cohab = 0;
    c.cp = 15;
    c.player_group = 1;
    c.pm = 0;
    c.orientation = 1;
    c.seats = GROUP_SEATS_START;
    c.relation = [55; _];
    c.senate = [70; _];
}

const PLANS: [[i8; BUD_LINES]; 7] = [
    // The three presets.
    [-1, 0, 0, -1, 1, 0],
    [0; BUD_LINES],
    [1, 1, 0, 1, 0, 0],
    // Largest deficit (malus), largest surplus, then two beyond the clamp.
    [2, 2, 2, 2, -2, -2],
    [-2, -2, -2, -2, 2, 2],
    [127; BUD_LINES],
    [-128; BUD_LINES],
];

/// Each line at each step from -3 to +3 and at the ends of `i8`, on an empty plan and on the largest deficit.
fn plans(b: &mut Bench, base: &State) -> Outcome {
    let base = base.restrict(open);
    for lvl in PLANS {
        of_plan(b, &with_plan(&base, lvl))?;
    }
    for start in [[0; BUD_LINES], PLANS[3]] {
        for line in 0..BUD_LINES {
            for level in [-128, -127, -3, -2, -1, 0, 1, 2, 3, 126, 127] {
                let mut lvl = start;
                lvl[line] = level;
                of_plan(b, &with_plan(&base, lvl))?;
            }
        }
    }
    Ok(())
}

/// Every level for every line, valid or not, and every electorate; every preset; every defence adjustment.
fn arguments(b: &mut Bench, base: &State) -> Outcome {
    for line in [0, 1, 2, 3, 4, 5, BUD_LINES as u8, u8::MAX] {
        for lvl in i8::MIN..=i8::MAX {
            for e in [0, 1, 2, 3, 4, ELEC_COUNT, u8::MAX] {
                line_opinion(b, base, line, lvl, e)?;
            }
        }
    }
    for x in 0..=u8::MAX {
        preset_plan(b, base, x)?;
        set_defense(b, base, x as i8)?;
    }
    Ok(())
}

/// Refused (every reason), adopted, rejected, amended or not by the Senate, with and without malus.
fn actions(b: &mut Bench, base: &State) -> Outcome {
    let base = base.restrict(open);
    let refusals: [fn(&mut Country); 6] = [
        |c| c.status = STATUS_DESTITUE,
        |c| c.budget_done = 1,
        |c| c.turn = 23,
        |c| c.cohab = 1,
        |c| c.turn = 2,
        |c| c.turns_per_year = 0,
    ];
    for refusal in refusals {
        let s = with_plan(&base.restrict(refusal), PLANS[2]);
        due(b, &s)?;
        vote(b, &s)?;
        force(b, &s)?;
    }
    // A single line leaning left enough to be amended: 0, 1, 3 and 5 raised, 2 lowered.
    let amendable: [[i8; BUD_LINES]; 5] = [
        [2, 0, 0, 0, 0, 0],
        [0, 2, 0, 0, 0, 0],
        [0, 0, -2, 0, 0, 0],
        [0, 0, 0, 2, 0, 0],
        [0, 0, 0, 0, 0, 2],
    ];
    for relation in [0, 40, 55, 75, 100] {
        for senate in [0, 34, 35, 70] {
            let s = base.restrict(|c| {
                c.relation = [relation; _];
                c.senate = [senate; _];
                c.gauges = [0; _];
            });
            for lvl in PLANS.into_iter().chain(amendable) {
                let s = with_plan(&s, lvl);
                preview(b, &s)?;
                amend_line(b, &s)?;
                vote(b, &s)?;
                force(b, &s)?;
            }
        }
    }
    for cp in [0, 1, 3, 4, 5, u8::MAX] {
        for relation in [0, 1, 100, 101, u8::MAX] {
            for player_group in [0, 4, GRP_COUNT, u8::MAX] {
                let s = base.restrict(|c| {
                    c.cp = cp;
                    c.relation = [relation; _];
                    c.player_group = player_group;
                });
                force(b, &with_plan(&s, PLANS[3]))?;
            }
        }
    }
    Ok(())
}

/// The definitive reading (refusals, each amended line), then the three ways of closing a year.
fn closings(b: &mut Bench, base: &State) -> Outcome {
    let base = base.restrict(open);
    for line in 0..=BUD_LINES as u8 {
        for from in [i8::MIN, -2, 0, 2, i8::MAX] {
            for cp in [0, 1, 15] {
                for done in [0, 1] {
                    let s = base.restrict(|c| {
                        c.bud_amend_line = line;
                        c.bud_amend_from = from;
                        c.cp = cp;
                        c.budget_done = done;
                        c.budget_lvl = [1, -1, 0, 2, -2, 1];
                    });
                    definitive(b, &s)?;
                    amended_line(b, &s)?;
                    year_close(b, &s)?;
                }
            }
        }
    }
    // Cohabitation of the three camps.
    for cohab in [0, 1, u8::MAX] {
        for group in 0..GRP_COUNT {
            for adjust in [i8::MIN, -2, -1, 0, 1, 2, i8::MAX] {
                for done in [0, 1] {
                    let s = base.restrict(|c| {
                        c.cohab = cohab;
                        c.cohab_group = group;
                        c.cohab_def_adj = adjust;
                        c.budget_done = done;
                    });
                    cohab_plan(b, &s)?;
                    year_close(b, &s)?;
                }
            }
        }
    }
    Ok(())
}

/// Pillars around the recall point and the bounds, under each uniform plan.
fn pillars(b: &mut Bench, base: &State) -> Outcome {
    for pillar in [
        i16::MIN,
        -1,
        0,
        1,
        488,
        499,
        500,
        501,
        512,
        999,
        1000,
        1001,
        i16::MAX,
    ] {
        for level in [i8::MIN, -2, -1, 0, 1, 2, i8::MAX] {
            let s = base.restrict(|c| {
                c.pillars = [pillar; _];
                c.budget_lvl = [level; _];
            });
            quarter_update(b, &s)?;
        }
    }
    Ok(())
}

/// Any level, mostly from -3 to +3.
fn level(sw: &mut Sweep) -> i8 {
    if sw.below(16) == 0 {
        sw.next() as i8
    } else {
        sw.below(7) as i8 - 3
    }
}

/// [`Sweep::game_state`], then the fields only `budget` reads: mostly a budget to present.
fn state(sw: &mut Sweep) -> State {
    let mut s = sw.game_state();
    let c = s.country();
    let r = sw.next();
    if r & 3 != 0 {
        c.status = STATUS_PLAYING;
        c.budget_done = 0;
        c.cohab = ((r >> 2) & 7 == 0) as u8;
        // Last quarter of one of the first five years.
        let tpy = c.turns_per_year;
        if tpy == 4 || tpy == 12 {
            c.turn = tpy * sw.below(5) as u8 + tpy / 4 * 3 + sw.below(tpy as u32 / 4) as u8;
        }
    } else {
        c.budget_done = (r >> 2) as u8 & 1;
    }
    c.cp = sw.below(16) as u8;
    c.cohab_group = sw.below(GRP_COUNT as u32) as u8;
    c.cohab_def_adj = level(sw);
    c.bud_amend_line = sw.below(BUD_LINES as u32 + 1) as u8;
    c.bud_amend_from = level(sw);
    if r >> 28 == 0 {
        for v in &mut c.budget_lvl {
            *v = sw.next() as i8;
        }
    }
    s
}

pub fn run(b: &mut Bench) -> Outcome {
    for before in &bound_states() {
        of_country(b, before)?;
        for lvl in PLANS {
            of_plan(b, &with_plan(before, lvl))?;
        }
    }
    let mut sw = Sweep(0x1234_ABCD);
    let base = sw.game_state();
    plans(b, &base)?;
    arguments(b, &base)?;
    actions(b, &base)?;
    closings(b, &base)?;
    pillars(b, &base)?;
    for _ in 0..RANDOM_CASES {
        let before = state(&mut sw);
        let mut lvl = [0; BUD_LINES];
        for v in &mut lvl {
            *v = level(&mut sw);
        }
        // One plan in eight is a preset, which random levels seldom hit.
        let preset = sw.below(8 * BUDGET_COUNT as u32) as usize;
        if preset < BUDGET_COUNT as usize {
            lvl = PLANS[preset];
        }
        let s = with_plan(&before, lvl);
        let r = sw.next();
        of_country(b, &s)?;
        plan_preset(b, &s)?;
        totals(b, &s)?;
        opinion(b, &s, r as u8 % (ELEC_COUNT + 1))?;
        pillar(b, &s, (r >> 8) as u8 % (PIL_TOTAL + 1))?;
        line_opinion(
            b,
            &s,
            (r >> 16) as u8 % (BUD_LINES as u8 + 1),
            lvl[0],
            (r >> 24) as u8 % (ELEC_COUNT + 1),
        )?;
        preset_plan(b, &s, sw.below(BUDGET_COUNT as u32 + 2) as u8)?;
        set_defense(b, &s, level(&mut sw))?;
        orientation(b, &s)?;
        preview(b, &s)?;
        amend_line(b, &s)?;
        vote(b, &s)?;
        force(b, &s)?;
        set_current(b, &s)?;
        clamp(b, &s)?;
        reconduct(b, &s)?;
    }
    Ok(())
}
