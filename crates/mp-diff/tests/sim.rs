//! Differential tests of `sim`, the game turn: C reference against `mp_core::sim`; return value, the whole
//! `Country` (draws included) and every field of `TurnReport`, `VoteResult` and `LegislativeResult` compared
//! after every call, then whole games of two mandates played with the same decisions on both sides.
//!
//! Covered by `tests/leaves.rs` and not repeated here (only played inside the games): `elec_weight`,
//! `sim_popularity`, `sim_core_opinion`, `sim_mandate_turns`, `sim_mandate_over`, `sim_quarter_tick`,
//! `sim_year`, `sim_quarter`, `sim_step`, `sim_pillar_progress`, `sim_theme_bonus`, `sim_law_adopt`,
//! `sim_change_pm`.
//!
//! Domains where the C is undefined, kept out (checked with `-fsanitize=undefined` on the reference):
//! - `sim_end_turn` of a running game: `turns_per_year == 0` (division), `orientation >= 3` (index of
//!   `orient_affinity`), `n_pending > 8` (`law_process_pending` leaves `pending`), `cohab_group >= 5` in a
//!   cohabitation (index of `group_orientation`, when the government draws a law), a Senate seat count of
//!   12 000 or more (overflow in the renewal). A finished game returns before all of them: any value.
//! - `sim_can_force_law`, `sim_force_law`: `turns_per_year == 0` (only reached if the law passes the first
//!   refusals).
//! - `sim_start_second_mandate`: `n_pending > 8`.
//! - `sim_budget_definitive_reading`: `bud_amend_line > 6`.
//!
//! `n_pending > 8` is defined in `sim_propose_law` and `sim_force_law` (refused), and tried there.

use mp_core::actions::*;
use mp_core::budget::*;
use mp_core::election::*;
use mp_core::events::*;
use mp_core::institutions::*;
use mp_core::laws::*;
use mp_core::parliament::VoteResult;
use mp_core::sim::*;
use mp_core::sim_state::*;
use mp_diff::country::compare_country;
use mp_diff::r#gen::{Gen, bounds};
use mp_diff::{Calls, check, compare, refc};

const MODULE: &str = "sim";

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

/// One function that changes the state: return value and whole `Country`.
fn act<T: Copy + PartialEq + std::fmt::Debug>(
    calls: &mut Calls,
    function: &'static str,
    (c, rust): (&mut Country, &mut Country),
    reference: impl FnOnce(&mut Country) -> T,
    translated: impl FnOnce(&mut Country) -> T,
) -> T {
    let before = *c;
    let input = || format!("before={before:?}");
    let a = reference(c);
    let b = translated(rust);
    calls.tick(function);
    check(compare(MODULE, function, input, "return", a, b));
    check(compare_country(MODULE, function, &input, c, rust));
    a
}

macro_rules! same_fields {
    ($function:expr, $input:expr, $c:expr, $r:expr, $type:ident { $($f:ident),* }) => {{
        // No `..`: a field added to the structure must be listed here.
        let $type { $($f),* } = $c;
        $(check(compare(MODULE, $function, $input, stringify!($f), $f, $r.$f));)*
    }};
}

/// A report no turn can produce, so that a missing or an extra write shows.
fn preset_report() -> TurnReport {
    TurnReport {
        n_matured: 0xA1,
        matured: [0xA2; SIM_MAX_PENDING],
        cp_gain: 0xA3,
        popularity_before: -12345,
        popularity_after: -23456,
        censure: 0xA4,
        censure_votes: 0xB1B1,
        new_pm: 0xA5,
        impeach: 0xA6,
        impeach_votes: 0xB2B2,
        budget_reconduit: 0xA7,
        affair: 0xA8,
        impeach_senate_votes: 0xB3B3,
        gov_law: 0xA9,
        budget_gov: 0xAA,
        senate_renewed: 0xAB,
        senate_before: [0xB4B4; 5],
        senate_amend: 0xAC,
    }
}

fn preset_vote() -> VoteResult {
    VoteResult {
        pour: [0xC1; 5],
        score: [-3333; 5],
        votes_pour: 0xC2C2,
        votes_contre: 0xC3C3,
        adopted: 0xC4,
    }
}

fn preset_legislative() -> LegislativeResult {
    LegislativeResult {
        seats_before: [0xA5A5; 5],
        seats_after: [0x5A5A; 5],
        bloc_before: 0xB1B1,
        bloc_after: 0xB2B2,
        majority: 0xC1,
        won: 0xC2,
        cohab_started: 0xC3,
        cohab_ended: 0xC4,
    }
}

/// Brings a running game back where `sim_end_turn` is defined (see the top of the file).
fn bound(c: &mut Country) {
    if c.status != STATUS_PLAYING {
        return;
    }
    c.turns_per_year = c.turns_per_year.max(1);
    c.orientation %= ORIENT_COUNT;
    c.n_pending %= SIM_MAX_PENDING as u8 + 1;
    c.cohab_group %= GRP_COUNT;
    for s in c.senate.iter_mut() {
        *s %= 12_000;
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Report {
    Preset,
    Zeroed,
    Null,
}

/// `sim_end_turn`, everything compared; counts the situations met, seen from the reference.
fn end_turn(
    calls: &mut Calls,
    seen: &mut Calls,
    c: &mut Country,
    rust: &mut Country,
    mode: Report,
) -> TurnReport {
    const F: &str = "sim_end_turn";
    let before = *c;
    let input = || format!("report={mode:?}, before={before:?}");
    let preset = match mode {
        Report::Zeroed => TurnReport::default(),
        _ => preset_report(),
    };
    let (mut a, mut b) = (preset, preset);
    let null = mode == Report::Null;
    refc::sim::end_turn(c, (!null).then_some(&mut a));
    sim_end_turn(rust, (!null).then_some(&mut b));
    calls.tick(F);
    check(compare_country(MODULE, F, &input, c, rust));
    same_fields!(
        F,
        input,
        a,
        b,
        TurnReport {
            n_matured,
            matured,
            cp_gain,
            popularity_before,
            popularity_after,
            censure,
            censure_votes,
            new_pm,
            impeach,
            impeach_votes,
            budget_reconduit,
            affair,
            impeach_senate_votes,
            gov_law,
            budget_gov,
            senate_renewed,
            senate_before,
            senate_amend
        }
    );
    if null {
        seen.tick("report NULL");
        // The state must not depend on the report.
        let mut other = before;
        refc::sim::end_turn(&mut other, Some(&mut a));
        check(compare_country(MODULE, F, &input, &other, rust));
        return a;
    }
    seen.tick(match mode {
        Report::Preset => "report preset",
        _ => "report zeroed",
    });
    if before.status != STATUS_PLAYING {
        seen.tick("game already over");
        if before.turns_per_year == 0 {
            seen.tick("game over, turns_per_year 0");
        }
        assert_eq!(*c, before);
        assert_eq!(a.matured, preset.matured);
        assert_eq!(a.senate_before, preset.senate_before);
        return a;
    }
    let n = usize::from(a.n_matured);
    assert_eq!(
        a.matured[n..],
        preset.matured[n..],
        "written past n_matured"
    );
    if n < SIM_MAX_PENDING && mode == Report::Preset {
        seen.tick("matured tail untouched");
    }
    if a.senate_renewed == 0 {
        assert_eq!(a.senate_before, preset.senate_before);
        seen.tick("senate_before untouched");
    } else {
        assert_eq!(a.senate_before, before.senate);
        seen.tick("senate renewed");
    }
    let tpy = i32::from(before.turns_per_year);
    seen.tick(match tpy {
        4 => "4 turns a year",
        12 => "12 turns a year",
        _ => "other turns a year",
    });
    let quarter = refc::sim::quarter_tick(c) != 0;
    seen.tick(if quarter {
        "quarter end"
    } else {
        "inside a quarter"
    });
    if (i32::from(before.turn) + 1) % tpy == 0 {
        seen.tick("year end");
    }
    if refc::sim::mandate_over(&before) == 0 && refc::sim::mandate_over(c) != 0 {
        seen.tick("last turn of a mandate");
    }
    if before.turn == u8::MAX {
        seen.tick("turn 255");
    }
    if c.status == STATUS_DESTITUE {
        seen.tick("removed during the turn");
        assert_eq!(a.senate_renewed, 0);
        if refc::senate::renewal_due(c) != 0 {
            seen.tick("removed, renewal skipped");
        }
    }
    let mut flag = |met: bool, name: &'static str| {
        if met {
            seen.tick(name);
        }
    };
    flag(a.affair != 0, "affair");
    flag(a.gov_law != 0, "government law");
    flag(a.budget_reconduit != 0, "budget carried over");
    flag(a.budget_gov != 0, "budget imposed");
    flag(a.senate_amend != 0, "budget amended");
    flag(a.censure == CENSURE_REJETEE, "censure rejected");
    flag(a.censure == CENSURE_ADOPTEE, "censure adopted");
    flag(a.impeach == IMP_EV_ENGAGEE, "impeachment engaged");
    flag(a.impeach == IMP_EV_REJETEE, "impeachment rejected");
    flag(n > 0, "laws matured");
    flag(n == SIM_MAX_PENDING, "eight laws matured");
    flag(a.cp_gain > 0, "capital earned");
    flag(a.cp_gain > 3, "capital gain wraps");
    a
}

const TURN_SEEN: &[&str] = &[
    "report NULL",
    "report preset",
    "report zeroed",
    "game already over",
    "game over, turns_per_year 0",
    "matured tail untouched",
    "senate_before untouched",
    "senate renewed",
    "4 turns a year",
    "12 turns a year",
    "other turns a year",
    "quarter end",
    "inside a quarter",
    "year end",
    "last turn of a mandate",
    "turn 255",
    "removed during the turn",
    "removed, renewal skipped",
    "affair",
    "government law",
    "budget carried over",
    "budget imposed",
    "budget amended",
    "censure rejected",
    "censure adopted",
    "impeachment engaged",
    "impeachment rejected",
    "laws matured",
    "eight laws matured",
    "capital earned",
    "capital gain wraps",
];

/// A new game from random settings, the same on both sides.
fn new_game(calls: &mut Calls, g: &mut Gen) -> (Country, Country) {
    let s = SimSetup {
        orientation: g.below(3) as u8,
        pm: g.below(4) as u8,
        difficulty: g.below(3) as u8,
        turns_per_year: if g.below(2) == 0 { 4 } else { 12 },
        seed: g.any_u32(),
    };
    let mut c = refc::sim::dirty_country(|| g.any_u8());
    let mut rust = c;
    act(
        calls,
        "sim_init_ex",
        (&mut c, &mut rust),
        |c| refc::sim::init_ex(c, &s),
        |c| sim_init_ex(c, &s),
    );
    (c, rust)
}

/// A state for one end of turn: generated, pushed towards the rare branches, then bounded.
fn turn_state(calls: &mut Calls, g: &mut Gen) -> Country {
    let mut c = match g.below(4) {
        0 => new_game(calls, g).0,
        _ => g.country(),
    };
    if g.below(8) != 0 {
        c.status = STATUS_PLAYING;
    } else if g.below(4) == 0 {
        c.status = STATUS_DESTITUE;
        c.turns_per_year = 0;
    }
    if g.below(2) == 0 {
        c.turns_per_year = if g.below(2) == 0 { 4 } else { 12 };
        // End of a year, of a mandate, of a Senate term.
        c.turn = match g.below(4) {
            0 => c.turns_per_year * 5 - 1,
            1 => c.turns_per_year * (1 + g.below(5) as u8) - 1,
            2 => c.turns_per_year * 3 - 1,
            _ => g.below(61) as u8,
        };
        c.mandate = g.below(2) as u8;
    }
    if g.below(32) == 0 {
        c.turn = u8::MAX;
    }
    if g.below(6) == 0 {
        // The queue full, every law due.
        c.n_pending = SIM_MAX_PENDING as u8;
        for p in c.pending.iter_mut() {
            (p.law, p.turns_left) = (g.below(42) as u8, g.below(2) as u8);
        }
    }
    if g.below(4) == 0 {
        c.gauges[JAUGE_SCANDALE as usize] = g.range(60, 100) as u8;
        c.gauges[JAUGE_DEFIANCE as usize] = g.range(55, 100) as u8;
        c.relation = core::array::from_fn(|_| g.below(60) as u8);
        c.relation_base = core::array::from_fn(|_| g.below(60) as u8);
    }
    if g.below(3) == 0 {
        c.impeach = g.below(2) as u8;
        c.impeach_cool = g.below(2) as u8;
    }
    if g.below(16) == 0 {
        // An opposition that tables a motion but lacks the votes.
        c.gauges[JAUGE_DEFIANCE as usize] = g.range(62, 75) as u8;
        c.relation = core::array::from_fn(|_| g.range(40, 49) as u8);
        c.cohab = 0;
    }
    if g.below(3) == 0 {
        c.cohab = 1;
        c.cohab_group = g.below(5) as u8;
    }
    if g.below(3) == 0 {
        c.budget_done = g.below(2) as u8;
        c.bud_amend_line = g.below(7) as u8;
    }
    bound(&mut c);
    c
}

#[test]
fn sizes() {
    assert_eq!(refc::sim::sizes(), [8, 42]);
    assert_eq!(core::mem::size_of::<SimSetup>(), 8);
    assert_eq!(core::mem::size_of::<TurnReport>(), 42);
}

#[test]
fn init() {
    let mut calls = Calls::default();
    let mut g = Gen::new(100);
    let one = |calls: &mut Calls, g: &mut Gen, s: SimSetup| {
        let mut c = refc::sim::dirty_country(|| g.any_u8());
        let mut rust = c;
        let input = || format!("{s:?}");
        refc::sim::init_ex(&mut c, &s);
        sim_init_ex(&mut rust, &s);
        calls.tick("sim_init_ex");
        check(compare_country(MODULE, "sim_init_ex", &input, &c, &rust));
    };
    for orientation in [0, 1, 2, 3, 4, 127, 128, 255] {
        for pm in [0, 1, 2, 3, 4, 255] {
            for difficulty in [0, 1, 2, 3, 128, 255] {
                for turns_per_year in [0, 1, 4, 11, 12, 13, 52, 255] {
                    for k in 0..48 {
                        let seed = match k {
                            0 => 0,
                            1 => 1,
                            2 => u32::MAX,
                            3 => 0x8000_0000,
                            4 => 0x2545_F491,
                            _ => g.any_u32(),
                        };
                        let s = SimSetup {
                            orientation,
                            pm,
                            difficulty,
                            turns_per_year,
                            seed,
                        };
                        one(&mut calls, &mut g, s);
                    }
                }
            }
        }
    }
    // Every value of each setting.
    for v in 0..=u8::MAX {
        for field in 0..4 {
            let mut s = SimSetup {
                orientation: 1,
                pm: 1,
                difficulty: 1,
                turns_per_year: 12,
                seed: g.any_u32(),
            };
            match field {
                0 => s.orientation = v,
                1 => s.pm = v,
                2 => s.difficulty = v,
                _ => s.turns_per_year = v,
            }
            one(&mut calls, &mut g, s);
        }
    }
    calls.require("sim init", &["sim_init_ex"], 100_000, 100_000);
}

fn propose(calls: &mut Calls, seen: &mut Calls, start: &Country, id: u8) {
    const F: &str = "sim_propose_law";
    let input = || format!("id={id}, before={start:?}");
    let (mut c, mut rust) = (*start, *start);
    let (mut a, mut b) = (preset_vote(), preset_vote());
    let x = refc::sim::propose_law(&mut c, id, &mut a);
    let y = sim_propose_law(&mut rust, id, &mut b);
    same(calls, F, input, x, y);
    check(compare_country(MODULE, F, &input, &c, &rust));
    same_fields!(
        F,
        input,
        a,
        b,
        VoteResult {
            pour,
            score,
            votes_pour,
            votes_contre,
            adopted
        }
    );
    if x != LAW_OK {
        assert_eq!((a, c), (preset_vote(), *start), "refused: nothing written");
    }
    seen.tick(match x {
        LAW_OK if a.adopted != 0 => "proposed: adopted",
        LAW_OK => "proposed: rejected",
        LAW_ERR_ID => "proposed: unknown id",
        LAW_ERR_STATE => "proposed: game over",
        LAW_ERR_ADOPTED => "proposed: already adopted",
        LAW_ERR_COHAB => "proposed: cohabitation",
        LAW_ERR_CP => "proposed: capital",
        LAW_ERR_FULL => "proposed: queue full",
        _ => "proposed: other",
    });
}

fn force(calls: &mut Calls, seen: &mut Calls, start: &Country, id: u8) {
    let input = || format!("id={id}, before={start:?}");
    let can = refc::sim::can_force_law(start, id);
    same(
        calls,
        "sim_can_force_law",
        input,
        can,
        sim_can_force_law(start, id),
    );
    let (mut c, mut rust) = (*start, *start);
    let x = act(
        calls,
        "sim_force_law",
        (&mut c, &mut rust),
        |c| refc::sim::force_law(c, id),
        |c| sim_force_law(c, id),
    );
    assert_eq!(x, can);
    if x != LAW_OK {
        assert_eq!(c, *start, "refused: nothing written");
    } else if refc::sim::year(start) == u8::MAX {
        assert_eq!(c.art49_year, 0);
        seen.tick("forced in year 255");
    }
    seen.tick(match x {
        LAW_OK => "forced",
        LAW_ERR_ID => "force: unknown id",
        LAW_ERR_STATE => "force: game over",
        LAW_ERR_ADOPTED => "force: already adopted",
        LAW_ERR_COHAB => "force: cohabitation",
        LAW_ERR_493 => "force: already used this year",
        LAW_ERR_CP => "force: capital",
        LAW_ERR_FULL => "force: queue full",
        _ => "force: other",
    });
}

/// Every refusal of the two ways of passing a law, alone and on top of the others: the first one of the C wins.
#[test]
fn laws() {
    let mut calls = Calls::default();
    let mut seen = Calls::default();
    let mut g = Gen::new(101);
    let cheap = g.realistic();
    for id in (0..=LOI_COUNT + 1).chain([128, u8::MAX]) {
        for flags in 0..8u8 {
            for cp_over in [-99i32, -1, 0, 3, 4, 5, 15] {
                for n_pending in [0, 7, 8, 9, 255] {
                    for art49 in 0..3 {
                        let mut s = cheap;
                        bound(&mut s);
                        s.status = flags & 1;
                        s.laws_adopted.w = [0; 2];
                        if flags & 2 != 0 {
                            law_mask_set(&mut s.laws_adopted, id);
                        }
                        s.cohab = (flags >> 2) & 1;
                        s.n_pending = n_pending;
                        s.pm = g.below(4) as u8;
                        let cost = refc::sim::law_cost(&s, id);
                        same(
                            &mut calls,
                            "sim_law_cost",
                            || format!("id={id}, {s:?}"),
                            cost,
                            sim_law_cost(&s, id),
                        );
                        s.cp = (i32::from(cost) + cp_over).clamp(0, 255) as u8;
                        s.art49_year = match art49 {
                            0 => 0,
                            1 => refc::sim::year(&s).wrapping_add(1),
                            _ => refc::sim::year(&s).wrapping_add(2),
                        };
                        // `propose` with a queue of more than 8 laws is refused before any access.
                        propose(&mut calls, &mut seen, &s, id);
                        force(&mut calls, &mut seen, &s, id);
                    }
                }
            }
        }
    }
    for k in 0..150_000u32 {
        let mut s = g.country();
        if g.below(2) == 0 {
            s.status = STATUS_PLAYING;
            s.cp = g.below(16) as u8;
            s.n_pending = g.below(9) as u8;
            s.laws_adopted.w = [g.any_u32() & g.any_u32(), g.any_u32() & g.any_u32()];
        }
        if g.below(32) == 0 {
            (s.turn, s.turns_per_year) = (u8::MAX, 1);
        }
        let id = if g.below(8) == 0 {
            g.any_u8()
        } else {
            (k % u32::from(LOI_COUNT)) as u8
        };
        let (a, b) = (refc::sim::law_cost(&s, id), sim_law_cost(&s, id));
        let input = || format!("id={id}, {s:?}");
        same(&mut calls, "sim_law_cost", input, a, b);
        propose(&mut calls, &mut seen, &s, id);
        force(&mut calls, &mut seen, &s, id);
    }
    seen.require(
        "law outcomes",
        &[
            "proposed: adopted",
            "proposed: rejected",
            "proposed: unknown id",
            "proposed: game over",
            "proposed: already adopted",
            "proposed: cohabitation",
            "proposed: capital",
            "proposed: queue full",
            "forced",
            "forced in year 255",
            "force: unknown id",
            "force: game over",
            "force: already adopted",
            "force: cohabitation",
            "force: already used this year",
            "force: capital",
            "force: queue full",
        ],
        20,
        0,
    );
    calls.require(
        "sim laws",
        &[
            "sim_law_cost",
            "sim_propose_law",
            "sim_can_force_law",
            "sim_force_law",
        ],
        100_000,
        600_000,
    );
}

/// The functions that only read, then television.
fn read(calls: &mut Calls, seen: &mut Calls, c: &Country) {
    let input = || format!("country={c:?}");
    macro_rules! one {
        ($name:literal, $reference:ident, $rust:ident) => {
            same(calls, $name, input, refc::sim::$reference(c), $rust(c))
        };
    }
    one!("sim_election_due", election_due, sim_election_due);
    one!("sim_game_over", game_over, sim_game_over);
    one!("sim_tv_flop_chance", tv_flop_chance, sim_tv_flop_chance);
    one!("sim_tv_available", tv_available, sim_tv_available);
    one!("sim_cp_gain", cp_gain, sim_cp_gain);
    one!(
        "sim_cp_turns_to_next",
        cp_turns_to_next,
        sim_cp_turns_to_next
    );
    one!("sim_score_first", score_first, sim_score_first);
    one!("sim_score_total", score_total, sim_score_total);
    seen.tick(match refc::sim::cp_gain(c) {
        1 => "gain 1",
        2 => "gain 2",
        3 => "gain 3",
        _ => "gain other",
    });
    seen.tick(match refc::sim::cp_turns_to_next(c) {
        1 => "next in 1",
        2 => "next in 2",
        3 => "next in 3",
        _ => "next other",
    });
    if refc::sim::score_total(c) == u16::MAX {
        seen.tick("score capped");
    }
}

fn tv(calls: &mut Calls, seen: &mut Calls, c: &mut Country, rust: &mut Country) {
    let before = *c;
    let x = act(calls, "sim_tv", (c, rust), refc::sim::tv, sim_tv);
    if x >= TV_ERR_CP {
        assert_eq!(*c, before, "refused: nothing written");
    }
    seen.tick(match x {
        TV_SUCCES => "tv success",
        TV_FLOP => "tv flop",
        TV_ERR_USED => "tv refused: used",
        _ if before.status != STATUS_PLAYING => "tv refused: game over",
        _ => "tv refused: capital",
    });
}

fn set_theme(calls: &mut Calls, c: &mut Country, rust: &mut Country, theme: u8) {
    act(
        calls,
        "sim_set_theme",
        (c, rust),
        |c| refc::sim::set_theme(c, theme),
        |c| sim_set_theme(c, theme),
    );
}

#[test]
fn television_capital_themes_and_scores() {
    let mut calls = Calls::default();
    let mut seen = Calls::default();
    let mut g = Gen::new(102);
    let base = g.realistic();
    for fatigue in 0..=u8::MAX {
        for cp in [0, 1, 2, 3, u8::MAX] {
            for (turn, tv_turn) in [(0, 0), (0, 1), (7, 8), (7, 7), (254, 255), (255, 0)] {
                for status in [0, 1, 255] {
                    let mut s = base;
                    (s.tv_fatigue, s.cp, s.turn, s.tv_turn, s.status) =
                        (fatigue, cp, turn, tv_turn, status);
                    s.rng.state = g.any_u32() | 1;
                    read(&mut calls, &mut seen, &s);
                    let (mut c, mut rust) = (s, s);
                    tv(&mut calls, &mut seen, &mut c, &mut rust);
                    tv(&mut calls, &mut seen, &mut c, &mut rust);
                }
            }
        }
        if fatigue % 16 == 0 {
            let (mut c, mut rust) = (base, base);
            for theme in 0..=u8::MAX {
                set_theme(&mut calls, &mut c, &mut rust, theme);
            }
        }
    }
    for tpy in 0..=u8::MAX {
        for turn in 0..=u8::MAX {
            let mut c = base;
            (c.turns_per_year, c.turn) = (tpy, turn);
            read(&mut calls, &mut seen, &c);
        }
    }
    for c in bounds() {
        read(&mut calls, &mut seen, &c);
    }
    for _ in 0..100_000 {
        let mut s = g.country();
        if g.below(4) == 0 {
            s.score_first = u16::MAX - g.below(1500) as u16;
        }
        read(&mut calls, &mut seen, &s);
        let (mut c, mut rust) = (s, s);
        tv(&mut calls, &mut seen, &mut c, &mut rust);
        set_theme(&mut calls, &mut c, &mut rust, g.any_u8());
    }
    seen.require(
        "television and capital outcomes",
        &[
            "tv success",
            "tv flop",
            "tv refused: used",
            "tv refused: capital",
            "tv refused: game over",
            "gain 1",
            "gain 2",
            "gain 3",
            "next in 1",
            "next in 2",
            "next in 3",
            "score capped",
        ],
        100,
        0,
    );
    calls.require(
        "sim television, capital, scores",
        &[
            "sim_tv",
            "sim_tv_flop_chance",
            "sim_tv_available",
            "sim_cp_gain",
            "sim_cp_turns_to_next",
            "sim_score_first",
            "sim_score_total",
            "sim_election_due",
            "sim_game_over",
        ],
        100_000,
        1_000_000,
    );
    calls.require("sim themes", &["sim_set_theme"], 100_000, 0);
}

#[test]
fn end_of_turn() {
    let mut calls = Calls::default();
    let mut seen = Calls::default();
    let mut g = Gen::new(103);
    for mut s in bounds() {
        for status in [STATUS_PLAYING, STATUS_DESTITUE] {
            s.status = status;
            bound(&mut s);
            for mode in [Report::Preset, Report::Zeroed, Report::Null] {
                let (mut c, mut rust) = (s, s);
                end_turn(&mut calls, &mut seen, &mut c, &mut rust, mode);
            }
        }
    }
    // A finished game takes any value, the ones the running game cannot take included.
    for _ in 0..5_000 {
        let mut c = g.wild();
        c.status = 1 + g.below(255) as u8;
        if g.below(4) == 0 {
            c.turns_per_year = 0;
        }
        let mut rust = c;
        end_turn(&mut calls, &mut seen, &mut c, &mut rust, Report::Preset);
    }
    // Every (turns_per_year, turn), mandate 0 and 1.
    let base = g.realistic();
    for tpy in 1..=u8::MAX {
        for turn in 0..=u8::MAX {
            let mut c = base;
            (c.turns_per_year, c.turn, c.mandate, c.status) = (tpy, turn, turn & 1, STATUS_PLAYING);
            bound(&mut c);
            let mut rust = c;
            end_turn(&mut calls, &mut seen, &mut c, &mut rust, Report::Preset);
        }
    }
    for _ in 0..150_000 {
        let mut c = turn_state(&mut calls, &mut g);
        let mut rust = c;
        let mode = match g.below(8) {
            0 => Report::Null,
            1 => Report::Zeroed,
            _ => Report::Preset,
        };
        end_turn(&mut calls, &mut seen, &mut c, &mut rust, mode);
        // A second turn on the state left by the first one.
        bound(&mut c);
        bound(&mut rust);
        end_turn(&mut calls, &mut seen, &mut c, &mut rust, Report::Preset);
    }
    seen.require("end of turn outcomes", TURN_SEEN, 20, 0);
    calls.require("sim end of turn", &["sim_end_turn"], 300_000, 300_000);
}

fn second_mandate(
    calls: &mut Calls,
    seen: &mut Calls,
    c: &mut Country,
    rust: &mut Country,
    out: bool,
) {
    const F: &str = "sim_start_second_mandate";
    let before = *c;
    let input = || format!("out={out}, before={before:?}");
    let (mut a, mut b) = (preset_legislative(), preset_legislative());
    refc::sim::start_second_mandate(c, out.then_some(&mut a));
    sim_start_second_mandate(rust, out.then_some(&mut b));
    calls.tick(F);
    check(compare_country(MODULE, F, &input, c, rust));
    same_fields!(
        F,
        input,
        a,
        b,
        LegislativeResult {
            seats_before,
            seats_after,
            bloc_before,
            bloc_after,
            majority,
            won,
            cohab_started,
            cohab_ended
        }
    );
    const PENDING: [&str; 9] = [
        "0 laws pending",
        "1 law pending",
        "2 laws pending",
        "3 laws pending",
        "4 laws pending",
        "5 laws pending",
        "6 laws pending",
        "7 laws pending",
        "8 laws pending",
    ];
    seen.tick(PENDING[usize::from(before.n_pending)]);
    seen.tick(if out { "out set" } else { "out NULL" });
    seen.tick(match (before.cohab != 0, c.cohab != 0) {
        (false, true) => "cohabitation starts",
        (true, false) => "cohabitation ends",
        (true, true) => "cohabitation goes on",
        (false, false) => "no cohabitation",
    });
}

#[test]
fn start_of_second_mandate() {
    let mut calls = Calls::default();
    let mut seen = Calls::default();
    let mut g = Gen::new(104);
    for k in 0..120_000u32 {
        let mut s = g.country();
        s.n_pending = (k % 9) as u8;
        for p in s.pending.iter_mut() {
            if g.below(4) != 0 {
                p.law = g.below(u32::from(LOI_COUNT)) as u8;
            }
        }
        let (mut c, mut rust) = (s, s);
        second_mandate(&mut calls, &mut seen, &mut c, &mut rust, g.below(2) == 0);
    }
    seen.require(
        "second mandate outcomes",
        &[
            "0 laws pending",
            "1 law pending",
            "2 laws pending",
            "3 laws pending",
            "4 laws pending",
            "5 laws pending",
            "6 laws pending",
            "7 laws pending",
            "8 laws pending",
            "out set",
            "out NULL",
            "cohabitation starts",
            "cohabitation ends",
            "cohabitation goes on",
            "no cohabitation",
        ],
        1_000,
        0,
    );
    calls.require(
        "sim second mandate",
        &["sim_start_second_mandate"],
        120_000,
        120_000,
    );
}

/// One decision of the player, or a shock, drawn once and played on both sides.
fn decision(calls: &mut Calls, seen: &mut Calls, g: &mut Gen, c: &mut Country, r: &mut Country) {
    let defs = refc::events::defs();
    let law = g.below(u32::from(LOI_COUNT) + 1) as u8;
    match g.below(14) {
        0 | 1 => {
            let (before_c, before_r) = (*c, *r);
            assert_eq!(before_c, before_r);
            propose(calls, seen, &before_c, law);
            let (mut a, mut b) = (preset_vote(), preset_vote());
            refc::sim::propose_law(c, law, &mut a);
            sim_propose_law(r, law, &mut b);
        }
        2 => {
            force(calls, seen, c, law);
            refc::sim::force_law(c, law);
            sim_force_law(r, law);
        }
        3 => tv(calls, seen, c, r),
        4 => {
            // The budget, at any time: refused when not due.
            let p = BudgetPlan {
                lvl: core::array::from_fn(|_| g.range(-2, 2) as i8),
            };
            if g.below(2) == 0 {
                let (mut a, mut b) = (preset_vote(), preset_vote());
                act(
                    calls,
                    "sim_budget_plan_vote",
                    (c, r),
                    |c| refc::budget::plan_vote(c, &p, &mut a),
                    |c| sim_budget_plan_vote(c, &p, &mut b),
                );
                assert_eq!(a, b);
            } else {
                act(
                    calls,
                    "sim_budget_plan_force",
                    (c, r),
                    |c| refc::budget::plan_force(c, &p),
                    |c| sim_budget_plan_force(c, &p),
                );
            }
        }
        5 => {
            act(
                calls,
                "sim_budget_definitive_reading",
                (c, r),
                refc::budget::definitive_reading,
                sim_budget_definitive_reading,
            );
            let adjust = g.range(-2, 2) as i8;
            act(
                calls,
                "sim_cohab_set_defense",
                (c, r),
                |c| refc::budget::cohab_set_defense(c, adjust),
                |c| sim_cohab_set_defense(c, adjust),
            );
        }
        6 => {
            let id = act(calls, "events_draw", (c, r), refc::events::draw, |c| {
                events_draw(defs, c)
            });
            if id >= 0 {
                let choice = g.below(4) as u8;
                act(
                    calls,
                    "events_choose",
                    (c, r),
                    |c| refc::events::choose(c, id as u8, choice),
                    |c| events_choose(defs, c, id as u8, choice),
                );
            }
        }
        7 => {
            let (mut a, mut b) = (preset_legislative(), preset_legislative());
            act(
                calls,
                "sim_dissolve",
                (c, r),
                |c| refc::institutions::dissolve(c, Some(&mut a)),
                |c| sim_dissolve(c, Some(&mut b)),
            );
            assert_eq!(a, b);
        }
        8 => {
            let (d, group) = (g.below(3) as u8, g.below(5) as u8);
            act(
                calls,
                "sim_defend",
                (c, r),
                |c| refc::institutions::defend(c, d, group),
                |c| sim_defend(c, d, group),
            );
        }
        9 => {
            let pm = g.below(3) as u8;
            act(
                calls,
                "sim_reshuffle",
                (c, r),
                |c| refc::actions::reshuffle(c, pm),
                |c| sim_reshuffle(c, pm),
            );
            act(
                calls,
                "sim_change_pm",
                (c, r),
                |c| refc::sim::change_pm(c, pm),
                |c| sim_change_pm(c, pm),
            );
        }
        10 => {
            let (mut a, mut b) = (RefResult::default(), RefResult::default());
            act(
                calls,
                "sim_referendum",
                (c, r),
                |c| refc::actions::referendum(c, law, Some(&mut a)),
                |c| sim_referendum(c, law, Some(&mut b)),
            );
            assert_eq!(a, b);
        }
        11 => {
            // A shock: scandal and mistrust, or a windfall of capital.
            let (key, value) = match g.below(5) {
                0 => (mp_core::effects::EFF_SCANDALE, 30),
                1 => (mp_core::effects::EFF_DEFIANCE, 40),
                2 => (mp_core::effects::EFF_POP_TOUS, -15),
                3 => (mp_core::effects::EFF_POP_TOUS, 15),
                _ => (mp_core::effects::EFF_CP, 15),
            };
            act(
                calls,
                "sim_apply_effect",
                (c, r),
                |c| refc::effects::apply(c, key, value),
                |c| mp_core::effects::sim_apply_effect(c, key, value),
            );
        }
        _ => {}
    }
}

/// Plays until the mandate is over or the president is removed.
fn mandate(calls: &mut Calls, seen: &mut Calls, g: &mut Gen, c: &mut Country, r: &mut Country) {
    while refc::sim::mandate_over(c) == 0 && c.status == STATUS_PLAYING {
        for _ in 0..g.below(4) {
            decision(calls, seen, g, c, r);
        }
        read(calls, seen, c);
        let mode = if g.below(8) == 0 {
            Report::Null
        } else {
            Report::Preset
        };
        end_turn(calls, seen, c, r, mode);
    }
}

/// Whole games of two mandates. A defeated president also plays the second one (the API allows it), so that
/// every game that is not ended by a removal is 10 years long.
#[test]
fn whole_games() {
    let mut calls = Calls::default();
    let mut seen = Calls::default();
    let mut g = Gen::new(105);
    let mut games = 0;
    while games < 3_500 {
        games += 1;
        let (mut c, mut r) = new_game(&mut calls, &mut g);
        mandate(&mut calls, &mut seen, &mut g, &mut c, &mut r);
        if c.status != STATUS_PLAYING {
            seen.tick("game: removed in the first mandate");
            end_turn(&mut calls, &mut seen, &mut c, &mut r, Report::Preset);
            read(&mut calls, &mut seen, &c);
            continue;
        }
        read(&mut calls, &mut seen, &c);
        set_theme(&mut calls, &mut c, &mut r, g.below(6) as u8);
        let (mut a, mut b) = (ElectionResult::default(), ElectionResult::default());
        act(
            &mut calls,
            "sim_election",
            (&mut c, &mut r),
            |c| refc::election::election(c, &mut a),
            |c| sim_election(c, &mut b),
        );
        assert_eq!(a, b);
        seen.tick(if a.elected != 0 {
            "game: reelected"
        } else {
            "game: defeated"
        });
        second_mandate(&mut calls, &mut seen, &mut c, &mut r, g.below(2) == 0);
        mandate(&mut calls, &mut seen, &mut g, &mut c, &mut r);
        seen.tick(if c.status == STATUS_PLAYING {
            "game: two mandates"
        } else {
            "game: removed in the second mandate"
        });
        read(&mut calls, &mut seen, &c);
    }
    seen.require(
        "games",
        &[
            "game: removed in the first mandate",
            "game: removed in the second mandate",
            "game: reelected",
            "game: defeated",
            "proposed: adopted",
            "proposed: rejected",
            "forced",
            "tv success",
            "tv flop",
            "government law",
            "budget carried over",
            "budget imposed",
            "budget amended",
            "censure adopted",
            "senate renewed",
            "cohabitation starts",
        ],
        10,
        0,
    );
    seen.require("games of two mandates", &["game: two mandates"], 2_000, 0);
    calls.require("sim whole games", &["sim_end_turn"], 150_000, 1_000_000);
}
