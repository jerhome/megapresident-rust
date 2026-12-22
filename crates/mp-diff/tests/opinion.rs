//! Differential tests of `opinion`: C reference against `mp_core::opinion`, the return value or the whole
//! `Country` compared after every call.
//!
//! Domain where the C is defined:
//! - `orientation < 3` (row of `orient_affinity`);
//! - electorate `< 5` (index of the tables);
//! - `debt - debt_start <= 46_370`: above, `ex * ex` overflows `s32` (opinion.c:67);
//! - `turns_per_year != 0` (divisor of the update, and of the wear of the second mandate).
//!
//! The sequences also run `sim_economy_update` before each opinion update (the order of a turn), so that
//! the opinion reads the state the economy leaves; its own module is `economy.rs`.

use mp_core::economy::sim_economy_update;
use mp_core::opinion::*;
use mp_core::sim_state::*;
use mp_diff::country::compare_country;
use mp_diff::r#gen::{Gen, bounds};
use mp_diff::{Calls, check, compare, refc};

const MODULE: &str = "opinion";

/// Largest `debt - debt_start` for which the C is defined.
const DEBT_GAP: i32 = 46_370;

/// Brings the fields used as indices or squared back into the domain.
fn domain(mut c: Country) -> Country {
    c.orientation %= ORIENT_COUNT;
    if i32::from(c.debt) - i32::from(c.debt_start) > DEBT_GAP {
        c.debt_start = (i32::from(c.debt) - DEBT_GAP) as i16;
    }
    c
}

fn target(calls: &mut Calls, c: &Country, e: u8) {
    calls.tick("sim_opinion_target");
    let input = || format!("e={e}, country={c:?}");
    check(compare(
        MODULE,
        "sim_opinion_target",
        input,
        "return",
        refc::opinion::target(c, e),
        sim_opinion_target(c, e),
    ));
}

fn update(calls: &mut Calls, c: &mut Country, rust: &mut Country) {
    let before = *c;
    refc::opinion::update(c);
    sim_opinion_update(rust);
    calls.tick("sim_opinion_update");
    let input = || format!("before={before:?}");
    check(compare_country(
        MODULE,
        "sim_opinion_update",
        &input,
        c,
        rust,
    ));
}

#[test]
fn bounds_of_all_arguments() {
    let mut calls = Calls::default();
    let mut g = Gen::new(11);
    for s in bounds() {
        for orientation in 0..ORIENT_COUNT {
            for pm in 0..=PM_OPPOSITION {
                let mut c = domain(s);
                (c.orientation, c.pm) = (orientation, pm);
                for e in 0..ELEC_COUNT {
                    target(&mut calls, &c, e);
                }
                let mut rust = c;
                update(&mut calls, &mut c, &mut rust);
            }
        }
    }
    // Every debt gap around the reference and up to the largest defined one.
    let mut c = g.realistic();
    for gap in -100..=DEBT_GAP {
        let start = (-gap / 2).clamp(i32::from(i16::MIN), 0);
        (c.debt, c.debt_start) = ((start + gap) as i16, start as i16);
        target(&mut calls, &c, (gap.unsigned_abs() % 5) as u8);
    }
    // Every (turns_per_year, turn), both mandates: wear and grace erosion.
    let base = g.realistic();
    for tpy in 1..=u8::MAX {
        for turn in 0..=u8::MAX {
            let mut c = base;
            (c.turns_per_year, c.turn, c.mandate) = (tpy, turn, (turn ^ tpy) & 1);
            let mut rust = c;
            update(&mut calls, &mut c, &mut rust);
        }
    }
    calls.require("opinion bounds", &["sim_opinion_update"], 60_000, 0);
}

#[test]
fn random_targets() {
    let mut calls = Calls::default();
    let mut g = Gen::new(12);
    for _ in 0..150_000 {
        let c = domain(g.country());
        for e in 0..ELEC_COUNT {
            target(&mut calls, &c, e);
        }
    }
    calls.require("opinion targets", &["sim_opinion_target"], 750_000, 0);
}

/// Turns played on one country: a small difference accumulates.
#[test]
fn sequences() {
    let mut calls = Calls::default();
    let mut g = Gen::new(13);
    for _ in 0..5_000 {
        let mut c = domain(g.country());
        let mut rust = c;
        for _ in 0..60 {
            sim_economy_update(&mut c);
            sim_economy_update(&mut rust);
            update(&mut calls, &mut c, &mut rust);
            for s in [&mut c, &mut rust] {
                s.turn = s.turn.wrapping_add(1);
            }
        }
    }
    calls.require("opinion sequences", &["sim_opinion_update"], 300_000, 0);
}
