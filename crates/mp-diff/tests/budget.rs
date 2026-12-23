//! Differential tests of `budget`: C reference against `mp_core::budget`; return value, plans, `VoteResult`,
//! outputs and the whole `Country` compared after every call. With `tests/leaves.rs`, which covers
//! `sim_budget_current_plan`, `sim_plan_deficit`, `sim_plan_growth`, `sim_plan_tension` and `sim_plan_opinion`
//! (every plan of levels -3..=3, electorates out of bounds), the 25 functions of `budget.h` are compared.
//!
//! Domain where the C is defined:
//! - `sim_budget_definitive_reading`: `bud_amend_line <= 6` (index `bud_amend_line - 1` of the 6 levels). Beyond
//!   it the C is undefined and Rust panics; only the refusals that come before the index (`budget_done == 0`,
//!   no political capital) are compared with larger values;
//! - everything else: every value, `turns_per_year == 0` included (`sim_budget_due` returns before dividing).

use mp_core::budget::*;
use mp_core::parliament::VoteResult;
use mp_core::sim_state::*;
use mp_diff::country::compare_country;
use mp_diff::r#gen::{Gen, bounds};
use mp_diff::{Calls, check, compare, refc};

const MODULE: &str = "budget";

/// Compares one return value.
fn same<T: PartialEq + std::fmt::Debug>(
    calls: &mut Calls,
    function: &'static str,
    input: impl FnOnce() -> String,
    c: T,
    rust: T,
) {
    calls.tick(function);
    check(compare(MODULE, function, input, "return", c, rust));
}

/// A result no vote can produce, so that a missing or unwanted write shows.
fn preset_vote() -> VoteResult {
    VoteResult {
        pour: [0xAA; 5],
        score: [0x2AAA; 5],
        votes_pour: 0xAAAA,
        votes_contre: 0x5555,
        adopted: 0xAB,
    }
}

fn compare_vote(
    function: &'static str,
    input: &dyn Fn() -> String,
    c: &VoteResult,
    r: &VoteResult,
) {
    // No `..`: a field added to `VoteResult` must be listed here.
    let VoteResult {
        pour,
        score,
        votes_pour,
        votes_contre,
        adopted,
    } = *c;
    check(compare(MODULE, function, input, "pour", pour, r.pour));
    check(compare(MODULE, function, input, "score", score, r.score));
    check(compare(
        MODULE,
        function,
        input,
        "votes_pour",
        votes_pour,
        r.votes_pour,
    ));
    check(compare(
        MODULE,
        function,
        input,
        "votes_contre",
        votes_contre,
        r.votes_contre,
    ));
    check(compare(
        MODULE, function, input, "adopted", adopted, r.adopted,
    ));
}

/// The functions of a plan alone.
fn plan(calls: &mut Calls, seen: &mut Calls, p: &BudgetPlan, pil: u8) {
    let input = || format!("lvl={:?}", p.lvl);
    let a = refc::budget::plan_preset(p);
    same(
        calls,
        "sim_budget_plan_preset",
        input,
        a,
        sim_budget_plan_preset(p),
    );
    seen.tick(match a {
        BUDGET_RIGUEUR => "preset: rigueur",
        BUDGET_EQUILIBRE => "preset: equilibre",
        BUDGET_RELANCE => "preset: relance",
        _ => "preset: none",
    });
    let a = refc::budget::insincere_malus(p);
    same(
        calls,
        "sim_plan_insincere_malus",
        input,
        a,
        sim_plan_insincere_malus(p),
    );
    seen.tick(if a == 0 { "malus: none" } else { "malus: some" });
    for pil in [0, 1, 2, 3, 4, 5, pil] {
        let input = || format!("lvl={:?}, pil={pil}", p.lvl);
        let (a, b) = (refc::budget::pillar(p, pil), sim_plan_pillar(p, pil));
        same(calls, "sim_plan_pillar", input, a, b);
        if pil >= PIL_TOTAL {
            seen.tick("pillar out of bounds");
        }
    }
    let (mut a, mut b) = (*p, *p);
    refc::budget::plan_clamp(&mut a);
    sim_budget_plan_clamp(&mut b);
    same(calls, "sim_budget_plan_clamp", input, a, b);
    let (mut a, mut b) = (*p, *p);
    refc::budget::reconduct_plan(&mut a);
    sim_budget_reconduct_plan(&mut b);
    same(calls, "sim_budget_reconduct_plan", input, a, b);
    if p.lvl.iter().any(|l| !(-2..=2).contains(l)) {
        seen.tick("reconduct: level out of bounds");
    }
}

/// The functions that read a state and a plan.
fn preview(calls: &mut Calls, c: &Country, p: &BudgetPlan) {
    let input = || format!("lvl={:?}, country={c:?}", p.lvl);
    let (a, b) = (refc::budget::orientation(c, p), sim_plan_orientation(c, p));
    same(calls, "sim_plan_orientation", input, a, b);
    let a = refc::budget::senate_amend_line(c, p);
    let b = sim_budget_senate_amend_line(c, p);
    same(calls, "sim_budget_senate_amend_line", input, a, b);
    let (mut a, mut b) = (preset_vote(), preset_vote());
    refc::budget::preview(c, p, &mut a);
    sim_budget_plan_preview(c, p, &mut b);
    calls.tick("sim_budget_plan_preview");
    compare_vote("sim_budget_plan_preview", &input, &a, &b);
}

/// The functions that only read the state.
fn read(calls: &mut Calls, seen: &mut Calls, c: &Country) {
    let input = || format!("country={c:?}");
    let a = refc::budget::due(c);
    same(calls, "sim_budget_due", input, a, sim_budget_due(c));
    let tpy = u16::from(c.turns_per_year);
    // Same order as the C.
    let reason = if c.status != STATUS_PLAYING {
        "not due: game over"
    } else if c.budget_done != 0 {
        "not due: already adopted"
    } else if refc::sim::mandate_over(c) != 0 {
        "not due: mandate over"
    } else if c.cohab != 0 {
        "not due: cohabitation"
    } else if (u16::from(c.turn) % tpy) * 4 / tpy != 3 {
        "not due: other quarter"
    } else {
        "due"
    };
    assert_eq!(a != 0, reason == "due", "{reason}: {c:?}");
    seen.tick(reason);
    if tpy == 0 {
        seen.tick("due: turns_per_year 0");
    }
    let (a, b) = (refc::budget::amended_line(c), sim_budget_amended_line(c));
    same(calls, "sim_budget_amended_line", input, a, b);
    let (a, b) = (refc::budget::cohab_plan(c), sim_cohab_plan(c));
    same(calls, "sim_cohab_plan", input, a, b);
    seen.tick(match (c.cohab != 0, refc::cohab::camp(c)) {
        (false, _) => "cohab plan: no cohabitation",
        (true, ORIENT_GAUCHE) => "cohab plan: left",
        (true, ORIENT_CENTRE) => "cohab plan: centre",
        (true, _) => "cohab plan: right",
    });
    if c.cohab_def_adj == i8::MIN || c.cohab_def_adj == i8::MAX {
        seen.tick("cohab plan: extreme adjustment");
    }
}

/// Compares the states and counts what the Senate did to an adopted plan.
fn adopted_state(
    function: &'static str,
    input: &dyn Fn() -> String,
    seen: &mut Calls,
    c: &Country,
    rust: &Country,
) {
    check(compare_country(MODULE, function, input, c, rust));
    seen.tick(match (function, c.bud_amend_line != 0) {
        ("sim_budget_plan_vote", true) => "voted and amended",
        ("sim_budget_plan_vote", false) => "voted, not amended",
        (_, true) => "forced and amended",
        (_, false) => "forced, not amended",
    });
    seen.tick(match c.bud_amend_line {
        0 => "senate: no amendment",
        1 => "senate: line 1",
        2 => "senate: line 2",
        3 => "senate: line 3",
        4 => "senate: line 4",
        6 => "senate: line 6",
        // Households' taxes have no orientation: never amended.
        line => panic!("line {line} amended: {}", input()),
    });
}

fn vote(calls: &mut Calls, seen: &mut Calls, c: &mut Country, rust: &mut Country, p: &BudgetPlan) {
    let before = *c;
    let name = "sim_budget_plan_vote";
    let input = || format!("lvl={:?}, before={before:?}", p.lvl);
    let (mut out_c, mut out_rust) = (preset_vote(), preset_vote());
    let a = refc::budget::plan_vote(c, p, &mut out_c);
    let b = sim_budget_plan_vote(rust, p, &mut out_rust);
    same(calls, name, input, a, b);
    compare_vote(name, &input, &out_c, &out_rust);
    if a != BUDGET_OK {
        assert_eq!(a, BUDGET_ERR_NOT_DUE);
        assert_eq!(
            (out_c, *c),
            (preset_vote(), before),
            "refused: nothing written"
        );
        check(compare_country(MODULE, name, &input, c, rust));
        seen.tick("vote refused");
        return;
    }
    let malus = refc::budget::insincere_malus(p) != 0;
    if out_c.adopted != 0 {
        seen.tick(if malus {
            "adopted with malus"
        } else {
            "adopted without malus"
        });
        adopted_state(name, &input, seen, c, rust);
    } else {
        seen.tick(if malus {
            "rejected with malus"
        } else {
            "rejected without malus"
        });
        check(compare_country(MODULE, name, &input, c, rust));
    }
}

fn force(calls: &mut Calls, seen: &mut Calls, c: &mut Country, rust: &mut Country, p: &BudgetPlan) {
    let before = *c;
    let name = "sim_budget_plan_force";
    let input = || format!("lvl={:?}, before={before:?}", p.lvl);
    let a = refc::budget::plan_force(c, p);
    let b = sim_budget_plan_force(rust, p);
    same(calls, name, input, a, b);
    match a {
        BUDGET_OK => {
            adopted_state(name, &input, seen, c, rust);
            seen.tick("forced");
            let others = (0..GRP_COUNT).filter(|&g| g != before.player_group);
            if others
                .into_iter()
                .any(|g| before.relation[usize::from(g)] == 0)
            {
                seen.tick("forced with a relation at 0");
            }
        }
        _ => {
            check(compare_country(MODULE, name, &input, c, rust));
            assert_eq!(*c, before, "refused: nothing written");
            seen.tick(match a {
                BUDGET_ERR_NOT_DUE => "force refused: not due",
                BUDGET_ERR_CP => "force refused: CP",
                _ => panic!("unexpected result {a}"),
            });
        }
    }
}

/// `bud_amend_line` is brought back to 0..=6 where the C would use it as an index.
fn reading(calls: &mut Calls, seen: &mut Calls, c: &mut Country, rust: &mut Country) {
    if c.bud_amend_line > 6 && c.budget_done != 0 && c.cp != 0 {
        c.bud_amend_line %= 7;
        rust.bud_amend_line = c.bud_amend_line;
    }
    let before = *c;
    let name = "sim_budget_definitive_reading";
    let input = || format!("before={before:?}");
    let a = refc::budget::definitive_reading(c);
    let b = sim_budget_definitive_reading(rust);
    same(calls, name, input, a, b);
    check(compare_country(MODULE, name, &input, c, rust));
    if a != BUDGET_OK {
        assert_eq!(*c, before, "refused: nothing written");
    }
    seen.tick(match a {
        BUDGET_ERR_NO_AMEND if before.bud_amend_line == 0 => "reading refused: no amendment",
        BUDGET_ERR_NO_AMEND => "reading refused: not adopted",
        BUDGET_ERR_CP => "reading refused: CP",
        _ => [
            "reading: line 1",
            "reading: line 2",
            "reading: line 3",
            "reading: line 4",
            "reading: line 5",
            "reading: line 6",
        ][usize::from(before.bud_amend_line - 1)],
    });
}

fn year_close(calls: &mut Calls, seen: &mut Calls, c: &mut Country, rust: &mut Country) {
    let before = *c;
    let name = "budget_year_close";
    let input = || format!("before={before:?}");
    let (mut rec_c, mut gov_c, mut rec_rust, mut gov_rust) = (0xA1, 0xA2, 0xA1, 0xA2);
    let a = refc::budget::year_close(c, &mut rec_c, &mut gov_c);
    let b = budget_year_close(rust, &mut rec_rust, &mut gov_rust);
    same(calls, name, input, a, b);
    check(compare_country(MODULE, name, &input, c, rust));
    check(compare(MODULE, name, input, "reconduit", rec_c, rec_rust));
    check(compare(MODULE, name, input, "gov", gov_c, gov_rust));
    seen.tick(match (rec_c, gov_c) {
        (0, 1) => "close: cohabitation",
        (1, 0) => "close: reconducted",
        (0, 0) => "close: adopted",
        _ => panic!("reconduit={rec_c}, gov={gov_c}"),
    });
    if a != 0 {
        seen.tick("close: amended line returned");
    }
}

fn quarter(calls: &mut Calls, seen: &mut Calls, c: &mut Country, rust: &mut Country) {
    let before = *c;
    let name = "budget_quarter_update";
    let input = || format!("before={before:?}");
    refc::budget::quarter_update(c);
    budget_quarter_update(rust);
    calls.tick(name);
    check(compare_country(MODULE, name, &input, c, rust));
    for (&v, &w) in before.pillars.iter().zip(&c.pillars) {
        seen.tick(match w {
            PILLAR_MIN => "pillar at the minimum",
            PILLAR_MAX => "pillar at the maximum",
            _ => "pillar inside",
        });
        if v == i16::MIN || v == i16::MAX {
            seen.tick("pillar from an i16 bound");
        }
    }
}

fn set_current(calls: &mut Calls, c: &mut Country, rust: &mut Country, p: &BudgetPlan) {
    let before = *c;
    let name = "budget_set_current";
    let input = || format!("lvl={:?}, before={before:?}", p.lvl);
    refc::budget::set_current(c, p);
    budget_set_current(rust, p);
    calls.tick(name);
    check(compare_country(MODULE, name, &input, c, rust));
}

fn set_defense(calls: &mut Calls, c: &mut Country, rust: &mut Country, adjust: i8) {
    let name = "sim_cohab_set_defense";
    let before = *c;
    let input = || format!("adjust={adjust}, before={before:?}");
    refc::budget::cohab_set_defense(c, adjust);
    sim_cohab_set_defense(rust, adjust);
    calls.tick(name);
    check(compare_country(MODULE, name, &input, c, rust));
}

/// A plan: levels of the game, of -3..=3, or any byte.
fn any_plan(g: &mut Gen) -> BudgetPlan {
    let kind = g.below(4);
    BudgetPlan {
        lvl: std::array::from_fn(|_| match kind {
            0 => g.any_i8(),
            1 => g.range(-3, 3) as i8,
            _ => g.range(-2, 2) as i8,
        }),
    }
}

/// A generated state pushed towards the conditions of the module.
fn state(g: &mut Gen) -> Country {
    let mut c = g.country();
    // The budget is due.
    if g.below(2) == 0 {
        c.status = STATUS_PLAYING;
        c.budget_done = 0;
        c.cohab = 0;
        c.turns_per_year = if g.below(2) == 0 { 4 } else { 12 };
        let tpy = i32::from(c.turns_per_year);
        c.turn = (g.range(0, 4) * tpy + g.range(tpy * 3 / 4, tpy - 1)) as u8;
    }
    if g.below(2) == 0 {
        c.cp = g.below(8) as u8;
    }
    // A favourable Assembly.
    if g.below(3) == 0 {
        c.relation = std::array::from_fn(|_| g.range(50, 100) as u8);
    }
    if g.below(8) == 0 {
        c.relation[g.below(5) as usize] = 0;
        c.player_group = g.below(5) as u8;
    }
    // A Senate the presidential bloc does not hold, or does.
    if g.below(2) == 0 {
        let held = g.below(4) == 0;
        c.senate = [if held { 0 } else { 70 }; 5];
        if held {
            c.player_group = g.below(5) as u8;
            c.senate[usize::from(c.player_group)] = 300;
        }
    }
    if g.below(3) == 0 {
        c.cohab = 1;
        c.cohab_group = g.below(6) as u8;
    }
    if g.below(8) == 0 {
        c.cohab_def_adj = if g.below(2) == 0 { i8::MIN } else { i8::MAX };
    }
    c
}

/// Every function that uses a state, on one state.
fn all(calls: &mut Calls, seen: &mut Calls, g: &mut Gen, s: &Country, p: &BudgetPlan) {
    read(calls, seen, s);
    preview(calls, s, p);
    let (mut c, mut rust) = (*s, *s);
    vote(calls, seen, &mut c, &mut rust, p);
    reading(calls, seen, &mut c, &mut rust);
    reading(calls, seen, &mut c, &mut rust);
    let (mut c, mut rust) = (*s, *s);
    force(calls, seen, &mut c, &mut rust, p);
    reading(calls, seen, &mut c, &mut rust);
    year_close(calls, seen, &mut c, &mut rust);
    let (mut c, mut rust) = (*s, *s);
    reading(calls, seen, &mut c, &mut rust);
    let (mut c, mut rust) = (*s, *s);
    year_close(calls, seen, &mut c, &mut rust);
    let (mut c, mut rust) = (*s, *s);
    quarter(calls, seen, &mut c, &mut rust);
    let (mut c, mut rust) = (*s, *s);
    set_current(calls, &mut c, &mut rust, p);
    let adjust = g.any_i8();
    set_defense(calls, &mut c, &mut rust, adjust);
}

#[test]
fn plan_size() {
    assert_eq!(refc::budget::plan_size(), 6);
    assert_eq!(core::mem::size_of::<BudgetPlan>(), 6);
}

/// Every plan with levels in -3..=3, then any byte.
#[test]
fn plans() {
    let mut calls = Calls::default();
    let mut seen = Calls::default();
    let mut g = Gen::new(101);
    for k in 0..117_649u32 {
        let mut n = k;
        let mut p = BudgetPlan::default();
        for l in p.lvl.iter_mut() {
            *l = (n % 7) as i8 - 3;
            n /= 7;
        }
        plan(&mut calls, &mut seen, &p, 6 + (k % 250) as u8);
        let mut s = state(&mut g);
        preview(&mut calls, &s, &p);
        // The same plan voted and forced on a state where the budget is due.
        (s.status, s.budget_done, s.cohab, s.turns_per_year, s.turn) = (0, 0, 0, 4, 3);
        s.cp = BUDGET_493_CP;
        let (mut c, mut rust) = (s, s);
        vote(&mut calls, &mut seen, &mut c, &mut rust, &p);
        let (mut c, mut rust) = (s, s);
        force(&mut calls, &mut seen, &mut c, &mut rust, &p);
    }
    for _ in 0..100_000 {
        let p = BudgetPlan {
            lvl: std::array::from_fn(|_| g.any_i8()),
        };
        let pil = g.any_u8();
        plan(&mut calls, &mut seen, &p, pil);
        preview(&mut calls, &state(&mut g), &p);
    }
    for line in [0, 1, 2, 3, 4, 5, 6, 7, u8::MAX] {
        for lvl in i8::MIN..=i8::MAX {
            for e in [0, 1, 2, 3, 4, 5, 6, u8::MAX] {
                let input = || format!("line={line}, lvl={lvl}, e={e}");
                let a = refc::budget::line_opinion(line, lvl, e);
                let b = sim_budget_line_opinion(line, lvl, e);
                same(&mut calls, "sim_budget_line_opinion", input, a, b);
            }
        }
    }
    for preset in 0..=u8::MAX {
        let input = || format!("preset={preset}");
        let a = refc::budget::preset_plan(preset);
        let b = sim_budget_preset_plan(preset);
        same(&mut calls, "sim_budget_preset_plan", input, a, b);
    }
    seen.require(
        "budget plans",
        &[
            "preset: rigueur",
            "preset: equilibre",
            "preset: relance",
            "preset: none",
            "malus: none",
            "malus: some",
            "pillar out of bounds",
            "reconduct: level out of bounds",
            "senate: no amendment",
            "senate: line 1",
            "senate: line 2",
            "senate: line 3",
            "senate: line 4",
            "senate: line 6",
        ],
        1,
        0,
    );
    calls.require(
        "budget plan functions",
        &[
            "sim_budget_preset_plan",
            "sim_budget_plan_preset",
            "sim_budget_plan_clamp",
            "sim_plan_orientation",
            "sim_budget_line_opinion",
            "sim_plan_insincere_malus",
            "sim_budget_senate_amend_line",
            "sim_budget_plan_force",
            "sim_budget_reconduct_plan",
        ],
        256,
        0,
    );
    calls.require(
        "budget plans",
        &[
            "sim_plan_pillar",
            "sim_budget_plan_preview",
            "sim_budget_plan_vote",
        ],
        100_000,
        1_000_000,
    );
}

const SEEN: &[&str] = &[
    "due",
    "not due: game over",
    "not due: already adopted",
    "not due: mandate over",
    "not due: cohabitation",
    "not due: other quarter",
    "due: turns_per_year 0",
    "cohab plan: no cohabitation",
    "cohab plan: left",
    "cohab plan: centre",
    "cohab plan: right",
    "cohab plan: extreme adjustment",
    "vote refused",
    "adopted without malus",
    "adopted with malus",
    "rejected without malus",
    "rejected with malus",
    "senate: no amendment",
    "senate: line 1",
    "senate: line 2",
    "senate: line 3",
    "senate: line 4",
    "senate: line 6",
    "voted and amended",
    "voted, not amended",
    "forced and amended",
    "forced, not amended",
    "forced",
    "forced with a relation at 0",
    "force refused: not due",
    "force refused: CP",
    "reading refused: no amendment",
    "reading refused: not adopted",
    "reading refused: CP",
    "reading: line 1",
    "reading: line 2",
    "reading: line 3",
    "reading: line 4",
    "reading: line 5",
    "reading: line 6",
    "close: cohabitation",
    "close: reconducted",
    "close: adopted",
    "close: amended line returned",
    "pillar at the minimum",
    "pillar at the maximum",
    "pillar inside",
    "pillar from an i16 bound",
];

#[test]
fn states() {
    let mut calls = Calls::default();
    let mut seen = Calls::default();
    let mut g = Gen::new(102);
    for s in bounds() {
        let p = sim_budget_current_plan(&s);
        all(&mut calls, &mut seen, &mut g, &s, &p);
    }
    // The calendar: every turn, every turns_per_year (0 included).
    for tpy in 0..=u8::MAX {
        for turn in 0..=u8::MAX {
            let mut c = Country::default();
            (c.turn, c.turns_per_year) = (turn, tpy);
            read(&mut calls, &mut seen, &c);
        }
    }
    // Every adjustment of the security line and every group of the prime minister.
    for adjust in i8::MIN..=i8::MAX {
        for group in 0..=u8::MAX {
            for cohab in [0, 1, u8::MAX] {
                let mut c = Country::default();
                (c.cohab, c.cohab_group, c.cohab_def_adj) = (cohab, group, adjust);
                c.turns_per_year = 4;
                read(&mut calls, &mut seen, &c);
            }
        }
        let (mut c, mut rust) = (Country::default(), Country::default());
        set_defense(&mut calls, &mut c, &mut rust, adjust);
    }
    // The definitive reading: every amended line, restored level and political capital.
    let base = g.realistic();
    for line in 0..=u8::MAX {
        for from in i8::MIN..=i8::MAX {
            for (done, cp) in [(0, 0), (0, 5), (1, 0), (1, 1), (u8::MAX, u8::MAX)] {
                if line > 6 && done != 0 && cp != 0 {
                    continue;
                }
                let mut s = base;
                (s.bud_amend_line, s.bud_amend_from, s.budget_done, s.cp) = (line, from, done, cp);
                let (mut c, mut rust) = (s, s);
                reading(&mut calls, &mut seen, &mut c, &mut rust);
            }
        }
    }
    // The pillars: every value of i16, under the plans that push them the most.
    for lvl in [
        [-2; 6],
        [2; 6],
        [0; 6],
        [i8::MIN; 6],
        [i8::MAX; 6],
        [2, 2, 2, 2, -2, -2],
    ] {
        for v in i16::MIN..=i16::MAX {
            let mut s = base;
            (s.budget_lvl, s.pillars) = (lvl, [v; PIL_TOTAL as usize]);
            let (mut c, mut rust) = (s, s);
            quarter(&mut calls, &mut seen, &mut c, &mut rust);
        }
    }
    for _ in 0..100_000 {
        let s = state(&mut g);
        let p = any_plan(&mut g);
        all(&mut calls, &mut seen, &mut g, &s, &p);
    }
    seen.require("budget outcomes", SEEN, 100, 0);
    calls.require(
        "budget states",
        &[
            "sim_budget_due",
            "sim_budget_amended_line",
            "sim_cohab_plan",
            "sim_budget_plan_vote",
            "sim_budget_plan_force",
            "sim_budget_definitive_reading",
            "budget_year_close",
            "budget_quarter_update",
            "budget_set_current",
            "sim_cohab_set_defense",
        ],
        100_000,
        1_000_000,
    );
}

/// Years of one game: preview, vote or force, definitive reading, pillars, end of year.
#[test]
fn sequences() {
    let mut calls = Calls::default();
    let mut seen = Calls::default();
    let mut g = Gen::new(103);
    for _ in 0..5_000 {
        let mut c = state(&mut g);
        (c.status, c.turns_per_year, c.turn) = (STATUS_PLAYING, 4, 0);
        let mut rust = c;
        for turn in 0..21 {
            (c.turn, rust.turn) = (turn, turn);
            read(&mut calls, &mut seen, &c);
            let p = any_plan(&mut g);
            preview(&mut calls, &c, &p);
            match g.below(4) {
                0 | 1 => vote(&mut calls, &mut seen, &mut c, &mut rust, &p),
                2 => force(&mut calls, &mut seen, &mut c, &mut rust, &p),
                _ => {}
            }
            if g.below(2) == 0 {
                reading(&mut calls, &mut seen, &mut c, &mut rust);
            }
            quarter(&mut calls, &mut seen, &mut c, &mut rust);
            if turn % 4 == 3 {
                year_close(&mut calls, &mut seen, &mut c, &mut rust);
            }
            // The same change on both sides: political capital back, cohabitations come and go.
            (c.cp, rust.cp) = (8, 8);
            if g.below(12) == 0 {
                let (cohab, group) = (g.below(2) as u8, g.below(5) as u8);
                (c.cohab, rust.cohab) = (cohab, cohab);
                (c.cohab_group, rust.cohab_group) = (group, group);
                set_defense(&mut calls, &mut c, &mut rust, g.any_i8());
            }
        }
    }
    calls.require(
        "budget sequences",
        &["sim_budget_plan_preview", "budget_quarter_update"],
        100_000,
        500_000,
    );
}
