//! Differential tests of `institutions`: C reference against `mp_core::institutions`; return value, the whole
//! `Country`, the `LegislativeResult` and the outputs of the end of quarter compared after every call.
//! `sim_in_bloc`, `sim_bloc_seats`, `sim_has_majority` and `sim_impeach_votes` are covered by `tests/leaves.rs`.
//!
//! Domain where the C is defined: every value (each electoral weight is at least 5, the defences and the group
//! of a negotiation are checked before they are used as a shift or an index).

use mp_core::institutions::*;
use mp_core::parliament::GROUP_SEATS_START;
use mp_core::sim_state::*;
use mp_diff::country::compare_country;
use mp_diff::r#gen::{Gen, bounds};
use mp_diff::refc::institutions::EndTurn;
use mp_diff::{Calls, check, compare, refc};

const MODULE: &str = "institutions";

const FUNCTIONS: [&str; 10] = [
    "sim_legislatives",
    "sim_can_dissolve",
    "sim_dissolve",
    "sim_opposition_seats",
    "sim_censure_threat",
    "sim_censure_votes",
    "sim_impeach_pending",
    "sim_defense_available",
    "sim_defend",
    "inst_end_turn_quarter",
];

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

/// A result no election can produce, so that a missing write shows.
fn preset() -> LegislativeResult {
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

fn compare_result(
    function: &'static str,
    input: &dyn Fn() -> String,
    c: &LegislativeResult,
    r: &LegislativeResult,
) {
    macro_rules! fields {
        ($($f:ident),*) => {{
            // No `..`: a field added to `LegislativeResult` must be listed here.
            let LegislativeResult { $($f),* } = *c;
            $(check(compare(MODULE, function, input, stringify!($f), $f, r.$f));)*
        }};
    }
    fields!(
        seats_before,
        seats_after,
        bloc_before,
        bloc_after,
        majority,
        won,
        cohab_started,
        cohab_ended
    );
}

/// The four functions that only read the state, `sim_can_dissolve` apart.
fn read(calls: &mut Calls, c: &Country) {
    let input = || format!("country={c:?}");
    macro_rules! one {
        ($name:literal, $reference:ident, $rust:ident) => {
            same(
                calls,
                $name,
                input,
                refc::institutions::$reference(c),
                $rust(c),
            )
        };
    }
    one!(
        "sim_opposition_seats",
        opposition_seats,
        sim_opposition_seats
    );
    one!("sim_censure_threat", censure_threat, sim_censure_threat);
    one!("sim_censure_votes", censure_votes, sim_censure_votes);
    one!("sim_impeach_pending", impeach_pending, sim_impeach_pending);
}

fn can_dissolve(calls: &mut Calls, seen: &mut Calls, c: &Country) -> u8 {
    let input = || format!("country={c:?}");
    let a = refc::institutions::can_dissolve(c);
    same(calls, "sim_can_dissolve", input, a, sim_can_dissolve(c));
    // Same order as the C tests.
    let reason = if c.status != STATUS_PLAYING {
        "refused: game over"
    } else if refc::sim::mandate_over(c) != 0 {
        "refused: mandate over"
    } else if c.impeach != IMPEACH_NONE {
        "refused: impeachment"
    } else if c.dissolve_turn == 0 {
        "accepted: dissolve_turn 0"
    } else if i32::from(c.dissolve_turn) > i32::from(c.turn) + 1 {
        "refused: dissolve_turn in the future"
    } else if a == 0 {
        "refused: too soon"
    } else {
        "accepted: a year later"
    };
    assert_eq!(a != 0, reason.starts_with("accepted"), "{reason}: {c:?}");
    seen.tick(reason);
    if c.turn == u8::MAX {
        seen.tick("can_dissolve at turn 255");
    }
    a
}

/// Ties of the largest remainders, found by computing the weights again from the C functions.
fn ties(seen: &mut Calls, before: &Country, after: &Country) {
    let core = i32::from(refc::sim::core_opinion(before));
    let score = (3 * i32::from(refc::sim::popularity(before)) + core) / 4;
    let mut rng = before.rng;
    let w: [i32; 5] = core::array::from_fn(|g| {
        let k = match (g as i32 - i32::from(before.player_group)).abs() {
            0 => 25,
            1 => 10,
            _ => -15,
        };
        let noise = i32::from(refc::rng::range(&mut rng, -60, 60));
        let f = (1000 + (score - 420) * k / 10 + noise).clamp(300, 2000);
        (i32::from(GROUP_SEATS_START[g]) * f / 1000 * f / 1000).max(5)
    });
    let sum: i32 = w.iter().sum();
    let mut seats = w.map(|w| w * 577 / sum);
    let mut rem = w.map(|w| w * 577 % sum);
    let (mut tie, mut decisive) = (false, false);
    let mut left = 577 - seats.iter().sum::<i32>();
    while left > 0 {
        let max = *rem.iter().max().unwrap();
        let best = rem.iter().position(|&r| r == max).unwrap();
        let equal = rem.iter().filter(|&&r| r == max).count() as i32;
        tie |= equal > 1;
        decisive |= equal > left;
        seats[best] += 1;
        rem[best] = -1;
        left -= 1;
    }
    // The witness is only worth something if it gives the seats of the C.
    assert_eq!(seats, after.seats.map(i32::from), "{before:?}");
    if tie {
        seen.tick("remainder tie");
    }
    if decisive {
        seen.tick("remainder tie, one seat short");
    }
}

fn outcome(seen: &mut Calls, before: &Country, r: &LegislativeResult) {
    seen.tick(if r.majority != 0 {
        "majority"
    } else {
        "no majority"
    });
    seen.tick(if r.won != 0 { "won" } else { "lost" });
    seen.tick(match (before.cohab != 0, r.won != 0) {
        (false, false) => "cohabitation starts",
        (true, true) => "cohabitation ends",
        (true, false) => "cohabitation goes on",
        (false, true) => "no cohabitation",
    });
    if before.turn == u8::MAX {
        seen.tick("elections at turn 255");
    }
}

/// `sim_legislatives` with a result, then without (NULL).
fn legislatives(calls: &mut Calls, seen: &mut Calls, c: &mut Country, rust: &mut Country) {
    let before = *c;
    let input = || format!("before={before:?}");
    let name = "sim_legislatives";
    let (mut null_c, mut null_rust) = (before, *rust);

    let (mut out_c, mut out_rust) = (preset(), preset());
    refc::institutions::legislatives(c, Some(&mut out_c));
    sim_legislatives(rust, Some(&mut out_rust));
    calls.tick(name);
    check(compare_country(MODULE, name, &input, c, rust));
    compare_result(name, &input, &out_c, &out_rust);
    outcome(seen, &before, &out_c);
    ties(seen, &before, c);

    refc::institutions::legislatives(&mut null_c, None);
    sim_legislatives(&mut null_rust, None);
    calls.tick(name);
    seen.tick("legislatives, out NULL");
    let input = || format!("out=NULL, before={before:?}");
    check(compare_country(MODULE, name, &input, &null_c, &null_rust));
    check(compare_country(MODULE, name, &input, c, &null_rust));
}

fn dissolve(calls: &mut Calls, seen: &mut Calls, c: &mut Country, rust: &mut Country, out: bool) {
    let before = *c;
    let input = || format!("out={out}, before={before:?}");
    let name = "sim_dissolve";
    let allowed = can_dissolve(calls, seen, c);
    let (mut out_c, mut out_rust) = (preset(), preset());
    let a = refc::institutions::dissolve(c, out.then_some(&mut out_c));
    let b = sim_dissolve(rust, out.then_some(&mut out_rust));
    same(calls, name, input, a, b);
    check(compare_country(MODULE, name, &input, c, rust));
    compare_result(name, &input, &out_c, &out_rust);
    assert_eq!(a, allowed);
    if a == 0 {
        assert_eq!((out_c, *c), (preset(), before), "refused: nothing written");
        seen.tick("dissolve refused");
    } else {
        seen.tick(if out {
            "dissolved, out set"
        } else {
            "dissolved, out NULL"
        });
    }
}

fn available(calls: &mut Calls, seen: &mut Calls, c: &Country, d: u8) {
    let input = || format!("d={d}, country={c:?}");
    let a = refc::institutions::defense_available(c, d);
    let b = sim_defense_available(c, d);
    same(calls, "sim_defense_available", input, a, b);
    seen.tick(if c.impeach != IMPEACH_DEFENSE {
        "no defence: no procedure"
    } else if d >= DEFENSE_COUNT {
        "no defence: unknown"
    } else if c.impeach_def & (1 << d) != 0 {
        "no defence: already used"
    } else if a == 0 {
        match d {
            DEFENSE_TV => "no defence: CP for TV",
            DEFENSE_NEGOCIER => "no defence: CP for negotiation",
            _ => panic!("sacrifice refused: {c:?}"),
        }
    } else {
        "defence available"
    });
}

fn defend(
    calls: &mut Calls,
    seen: &mut Calls,
    c: &mut Country,
    rust: &mut Country,
    (d, group): (u8, u8),
) {
    let before = *c;
    available(calls, seen, c, d);
    let input = || format!("d={d}, group={group}, before={before:?}");
    let ok = refc::institutions::defense_available(&before, d);
    let a = refc::institutions::defend(c, d, group);
    let b = sim_defend(rust, d, group);
    same(calls, "sim_defend", input, a, b);
    check(compare_country(MODULE, "sim_defend", &input, c, rust));
    if a == 0 {
        assert_eq!(*c, before, "refused: nothing written");
        if ok != 0 {
            assert_eq!(d, DEFENSE_NEGOCIER);
            seen.tick(if group >= GRP_COUNT {
                "negotiation refused: invalid group"
            } else {
                "negotiation refused: player group"
            });
        }
    } else {
        seen.tick(match d {
            DEFENSE_TV => "defended: TV",
            DEFENSE_SACRIFICE => "defended: sacrifice",
            _ => "defended: negotiation",
        });
    }
}

const PRESET: EndTurn = EndTurn {
    censure: 0xA1,
    censure_votes: 0xB1B1,
    new_pm: 0xA2,
    impeach: 0xA3,
    impeach_votes: 0xB2B2,
    impeach_senate_votes: 0xB3B3,
};

fn end_turn(calls: &mut Calls, seen: &mut Calls, c: &mut Country, rust: &mut Country) {
    let before = *c;
    let input = || format!("before={before:?}");
    let name = "inst_end_turn_quarter";
    let mut a = PRESET;
    let mut b = PRESET;
    refc::institutions::end_turn_quarter(c, &mut a);
    inst_end_turn_quarter(
        rust,
        &mut b.censure,
        &mut b.censure_votes,
        &mut b.new_pm,
        &mut b.impeach,
        &mut b.impeach_votes,
        &mut b.impeach_senate_votes,
    );
    calls.tick(name);
    check(compare_country(MODULE, name, &input, c, rust));
    macro_rules! outputs {
        ($($f:ident),*) => {{
            let EndTurn { $($f),* } = a;
            $(check(compare(MODULE, name, input, stringify!($f), $f, b.$f));)*
            $(if $f == PRESET.$f {
                seen.tick(concat!("not written: ", stringify!($f)));
            })*
        }};
    }
    outputs!(
        censure,
        censure_votes,
        new_pm,
        impeach,
        impeach_votes,
        impeach_senate_votes
    );

    match a.impeach {
        IMP_EV_ENGAGEE => seen.tick("impeachment engaged"),
        IMP_EV_REJETEE => seen.tick("impeachment rejected"),
        IMP_EV_VOTEE => seen.tick("impeachment voted"),
        _ => {}
    }
    if before.impeach != IMPEACH_DEFENSE && before.impeach_cool != 0 {
        assert_eq!(c.impeach_cool, before.impeach_cool - 1);
        seen.tick("cooldown");
    }
    // No motion is looked at on the quarter of a vote or of a new procedure.
    if a.impeach != PRESET.impeach {
        return;
    }
    match a.censure {
        CENSURE_REJETEE => seen.tick("censure rejected"),
        CENSURE_ADOPTEE => {
            seen.tick("censure adopted");
            seen.tick(match before.pm {
                PM_TECHNOCRATE => "replaced: technocrate",
                PM_RASSEMBLEUR => "replaced: rassembleur",
                PM_REFORMATEUR => "replaced: reformateur",
                PM_NONE => "replaced: none",
                PM_OPPOSITION => "replaced: opposition",
                _ => "replaced: out of range",
            });
            if before.censures == u8::MAX {
                seen.tick("censures at 255");
            }
        }
        _ => seen.tick("no censure"),
    }
}

/// Every function on one state.
fn all(calls: &mut Calls, seen: &mut Calls, g: &mut Gen, s: &Country) {
    read(calls, s);
    can_dissolve(calls, seen, s);
    let (mut c, mut rust) = (*s, *s);
    legislatives(calls, seen, &mut c, &mut rust);
    let out = g.below(2) == 0;
    let (mut c, mut rust) = (*s, *s);
    dissolve(calls, seen, &mut c, &mut rust, out);
    // A second time: refused after a success.
    dissolve(calls, seen, &mut c, &mut rust, !out);
    let (mut c, mut rust) = (*s, *s);
    end_turn(calls, seen, &mut c, &mut rust);
    read(calls, &c);
    for d in 0..=DEFENSE_COUNT {
        available(calls, seen, s, d);
        let group = match g.below(4) {
            0 => s.player_group,
            1 => g.any_u8(),
            _ => g.below(5) as u8,
        };
        let (mut c, mut rust) = (*s, *s);
        defend(calls, seen, &mut c, &mut rust, (d, group));
        defend(calls, seen, &mut c, &mut rust, (d, group));
    }
}

/// A generated state pushed towards the thresholds of the module.
fn state(g: &mut Gen) -> Country {
    let mut c = g.country();
    if g.below(2) == 0 {
        c.status = STATUS_PLAYING;
    }
    if g.below(2) == 0 {
        c.impeach = g.below(2) as u8;
        c.impeach_cool = g.below(3) as u8;
        c.impeach_def = g.below(8) as u8;
        c.cp = g.below(6) as u8;
    }
    // Scandal, defiance and a hostile parliament.
    if g.below(3) == 0 {
        c.gauges[JAUGE_SCANDALE as usize] = g.range(60, 100) as u8;
        c.gauges[JAUGE_DEFIANCE as usize] = g.range(55, 100) as u8;
        c.relation = core::array::from_fn(|_| g.below(60) as u8);
        c.relation_base = core::array::from_fn(|_| g.below(60) as u8);
        c.player_group = g.below(5) as u8;
    }
    // An opposition that tables a motion but lacks the votes.
    if g.below(16) == 0 {
        c.gauges[JAUGE_SCANDALE as usize] = g.below(30) as u8;
        c.gauges[JAUGE_DEFIANCE as usize] = g.range(60, 75) as u8;
        c.relation = core::array::from_fn(|_| g.range(38, 49) as u8);
    }
    if g.below(2) == 0 {
        c.cohab = g.below(2) as u8;
        c.pm = [0, 1, 2, 3, 4, 255][g.below(6) as usize];
    }
    if g.below(8) == 0 {
        c.censures = u8::MAX;
    }
    if g.below(16) == 0 {
        c.turn = u8::MAX;
    }
    c
}

const SEEN: &[&str] = &[
    "majority",
    "no majority",
    "won",
    "lost",
    "cohabitation starts",
    "cohabitation ends",
    "cohabitation goes on",
    "no cohabitation",
    "elections at turn 255",
    "legislatives, out NULL",
    "remainder tie",
    "remainder tie, one seat short",
    "refused: game over",
    "refused: mandate over",
    "refused: impeachment",
    "refused: too soon",
    "refused: dissolve_turn in the future",
    "accepted: dissolve_turn 0",
    "accepted: a year later",
    "can_dissolve at turn 255",
    "dissolve refused",
    "dissolved, out set",
    "dissolved, out NULL",
    "no defence: no procedure",
    "no defence: unknown",
    "no defence: already used",
    "no defence: CP for TV",
    "no defence: CP for negotiation",
    "defence available",
    "defended: TV",
    "defended: sacrifice",
    "defended: negotiation",
    "negotiation refused: invalid group",
    "negotiation refused: player group",
    "impeachment engaged",
    "impeachment rejected",
    "impeachment voted",
    "cooldown",
    "no censure",
    "censure rejected",
    "censure adopted",
    "replaced: technocrate",
    "replaced: rassembleur",
    "replaced: reformateur",
    "replaced: none",
    "replaced: opposition",
    "replaced: out of range",
    "censures at 255",
    "not written: censure",
    "not written: censure_votes",
    "not written: new_pm",
    "not written: impeach",
    "not written: impeach_votes",
    "not written: impeach_senate_votes",
];

#[test]
fn result_size() {
    assert_eq!(refc::institutions::result_size(), 28);
    assert_eq!(core::mem::size_of::<LegislativeResult>(), 28);
}

#[test]
fn bounds_and_sweeps() {
    let mut calls = Calls::default();
    let mut seen = Calls::default();
    let mut g = Gen::new(81);
    for s in bounds() {
        all(&mut calls, &mut seen, &mut g, &s);
    }
    // The dissolution delay: every (turn, dissolve_turn).
    for tpy in [1, 4, 12, 51, 52, u8::MAX] {
        for turn in 0..=u8::MAX {
            for dissolve_turn in 0..=u8::MAX {
                let mut c = Country::default();
                (c.turn, c.dissolve_turn, c.turns_per_year) = (turn, dissolve_turn, tpy);
                can_dissolve(&mut calls, &mut seen, &c);
            }
        }
    }
    // Every defence, set of used defences, political capital and group.
    let base = g.realistic();
    for d in [0, 1, 2, 3, 31, 32, u8::MAX] {
        for used in 0..=u8::MAX {
            for cp in [0, 1, 2, 3, 4, u8::MAX] {
                let mut s = base;
                (s.impeach, s.impeach_def, s.cp) = (IMPEACH_DEFENSE, used, cp);
                available(&mut calls, &mut seen, &s, d);
                for group in [0, 4, s.player_group, 5, u8::MAX] {
                    let (mut c, mut rust) = (s, s);
                    defend(&mut calls, &mut seen, &mut c, &mut rust, (d, group));
                }
            }
        }
    }
    for _ in 0..60_000 {
        let s = state(&mut g);
        all(&mut calls, &mut seen, &mut g, &s);
    }
    seen.require("institutions outcomes", SEEN, 100, 0);
    calls.require("institutions bounds", &FUNCTIONS, 60_000, 1_000_000);
}

/// Quarters of one game: defences, dissolutions, end of quarter, elections.
#[test]
fn sequences() {
    let mut calls = Calls::default();
    let mut seen = Calls::default();
    let mut g = Gen::new(82);
    for _ in 0..5_000 {
        let mut c = state(&mut g);
        let mut rust = c;
        for _ in 0..61 {
            read(&mut calls, &c);
            let play = (g.below(4) as u8, g.below(6) as u8);
            defend(&mut calls, &mut seen, &mut c, &mut rust, play);
            match g.below(16) {
                0..=2 => dissolve(&mut calls, &mut seen, &mut c, &mut rust, g.below(2) == 0),
                3 => legislatives(&mut calls, &mut seen, &mut c, &mut rust),
                _ => {}
            }
            end_turn(&mut calls, &mut seen, &mut c, &mut rust);
            // The same change on both sides: time passes, the mood swings.
            let turn = c.turn.wrapping_add(1);
            (c.turn, rust.turn) = (turn, turn);
            if g.below(4) == 0 {
                let gauges = core::array::from_fn(|_| g.range(30, 100) as u8);
                let relation = core::array::from_fn(|_| g.below(101) as u8);
                (c.gauges, rust.gauges) = (gauges, gauges);
                (c.relation, rust.relation) = (relation, relation);
                (c.cp, rust.cp) = (8, 8);
            }
        }
    }
    calls.require(
        "institutions sequences",
        &["sim_defend", "inst_end_turn_quarter"],
        300_000,
        1_000_000,
    );
}
