//! Differential tests of `economy`: C reference against `mp_core::economy`, the whole `Country` compared
//! after every call.
//!
//! Domain where the C is defined: every `Country` with `turns_per_year != 0` (divisor). No index, no sum can
//! overflow `s32`.

use mp_core::economy::sim_economy_update;
use mp_core::sim_state::*;
use mp_diff::country::compare_country;
use mp_diff::r#gen::{Gen, bounds};
use mp_diff::{Calls, check, refc};

const MODULE: &str = "economy";

fn update(calls: &mut Calls, c: &mut Country, rust: &mut Country) {
    let before = *c;
    refc::economy::update(c);
    sim_economy_update(rust);
    calls.tick("sim_economy_update");
    let input = || format!("before={before:?}");
    check(compare_country(
        MODULE,
        "sim_economy_update",
        &input,
        c,
        rust,
    ));
}

fn once(calls: &mut Calls, mut c: Country) {
    let mut rust = c;
    update(calls, &mut c, &mut rust);
}

#[test]
fn bounds_of_all_arguments() {
    let mut calls = Calls::default();
    let mut g = Gen::new(21);
    for s in bounds() {
        for pm in 0..=PM_OPPOSITION {
            let mut c = s;
            c.pm = pm;
            once(&mut calls, c);
        }
    }
    let base = g.realistic();
    for v in i16::MIN..=i16::MAX {
        let mut c = base;
        c.debt = v;
        once(&mut calls, c);
        let mut c = base;
        c.unemployment = v;
        once(&mut calls, c);
    }
    for tpy in 1..=u8::MAX {
        for acc in [i16::MIN, -1, 0, 1, i16::MAX] {
            let mut c = g.country();
            c.turns_per_year = tpy;
            (c.debt_acc, c.acc_growth, c.acc_unemp, c.acc_tension) = (acc, acc, acc, acc);
            once(&mut calls, c);
        }
    }
    // Every plan of levels -2..=2, above the debt of the risk premium.
    for k in 0..15_625u32 {
        let mut c = base;
        c.debt = 1201;
        let mut n = k;
        for l in c.budget_lvl.iter_mut() {
            *l = (n % 5) as i8 - 2;
            n /= 5;
        }
        once(&mut calls, c);
    }
    calls.require("economy bounds", &["sim_economy_update"], 140_000, 0);
}

/// Turns played on one country: a small difference accumulates. The budget and the pillars move.
#[test]
fn sequences() {
    let mut calls = Calls::default();
    let mut g = Gen::new(22);
    for _ in 0..16_700 {
        let mut c = g.country();
        let mut rust = c;
        for step in 0..60 {
            if step % 12 == 11 {
                let other = g.country();
                for s in [&mut c, &mut rust] {
                    s.budget_lvl = other.budget_lvl;
                    s.pillars = other.pillars;
                    s.pm = other.pm;
                }
            }
            update(&mut calls, &mut c, &mut rust);
        }
    }
    calls.require(
        "economy sequences",
        &["sim_economy_update"],
        1_000_000,
        1_000_000,
    );
}
