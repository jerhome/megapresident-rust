//! Differential tests of `senate`: C reference against `mp_core::senate`; return value, the whole `Country` and
//! the `before` seats compared after every call.
//!
//! Domain where the C is defined:
//! - `sim_senate_renew`: every Senate seat count under 12 000 (else `w * total` overflows `s32`);
//! - `sim_senate_renewal_due`: `turns_per_year != 0` unless `turn == 0`;
//! - `sim_senate_renewal_in`: `turns_per_year != 0`;
//! - everything else: every value (the `u16` sums wrap, `sim_senate_init` cannot overflow).

use mp_core::senate::*;
use mp_core::sim_state::*;
use mp_diff::country::compare_country;
use mp_diff::r#gen::{Gen, bounds};
use mp_diff::{Calls, check, compare, refc};

const MODULE: &str = "senate";

/// Largest seat count for which `sim_senate_renew` is defined.
const SEATS_LIMIT: u16 = 11_999;

fn domain(mut c: Country) -> Country {
    for s in c.senate.iter_mut() {
        if *s > SEATS_LIMIT {
            *s = SEATS_LIMIT - *s % (SEATS_LIMIT + 1);
        }
    }
    c
}

/// The functions that only read the state.
fn read(calls: &mut Calls, c: &Country) {
    let input = || format!("country={c:?}");
    macro_rules! one {
        ($name:literal, $reference:ident, $rust:ident) => {{
            calls.tick($name);
            check(compare(
                MODULE,
                $name,
                input,
                "return",
                refc::senate::$reference(c),
                $rust(c),
            ));
        }};
    }
    one!("sim_senate_bloc_seats", bloc_seats, sim_senate_bloc_seats);
    one!(
        "sim_senate_has_majority",
        has_majority,
        sim_senate_has_majority
    );
    one!(
        "sim_senate_support_seats",
        support_seats,
        sim_senate_support_seats
    );
    one!(
        "sim_impeach_senate_votes",
        impeach_votes,
        sim_impeach_senate_votes
    );
    one!(
        "sim_impeach_would_pass",
        impeach_would_pass,
        sim_impeach_would_pass
    );
    one!(
        "sim_senate_renewal_due",
        renewal_due,
        sim_senate_renewal_due
    );
    one!("sim_senate_renewal_in", renewal_in, sim_senate_renewal_in);
}

fn init(calls: &mut Calls, c: &mut Country, rust: &mut Country) {
    let before = *c;
    refc::senate::init(c);
    sim_senate_init(rust);
    calls.tick("sim_senate_init");
    let input = || format!("before={before:?}");
    check(compare_country(MODULE, "sim_senate_init", &input, c, rust));
}

/// `with_before`: pass a `before` array, else NULL.
fn renew(calls: &mut Calls, c: &mut Country, rust: &mut Country, with_before: bool) {
    let start = *c;
    let input = || format!("with_before={with_before}, before={start:?}");
    if with_before {
        let (mut a, mut b) = ([0xAAAA; 5], [0xAAAA; 5]);
        refc::senate::renew(c, Some(&mut a));
        sim_senate_renew(rust, Some(&mut b));
        check(compare(
            MODULE,
            "sim_senate_renew",
            input,
            "out before",
            a,
            b,
        ));
        calls.tick("sim_senate_renew(before)");
    } else {
        refc::senate::renew(c, None);
        sim_senate_renew(rust, None);
        calls.tick("sim_senate_renew(NULL)");
    }
    check(compare_country(MODULE, "sim_senate_renew", &input, c, rust));
}

#[test]
fn bounds_of_all_arguments() {
    let mut calls = Calls::default();
    let mut g = Gen::new(41);
    let mut states: Vec<Country> = bounds().to_vec();
    states.extend((0..2_000).map(|_| g.country()));
    for s in [0, 1, 347, 348, 349, SEATS_LIMIT] {
        for player in 0..=u8::MAX {
            let mut c = g.realistic();
            (c.senate, c.player_group) = ([s; 5], player);
            states.push(c);
        }
    }
    // The derived seed of the noise is 0: the fallback state of `rng_seed`.
    for turn in 0..=u8::MAX {
        let mut c = g.realistic();
        (c.turn, c.rng.state) = (turn, 0x5E4A_7E00 ^ (u32::from(turn) << 8));
        states.push(c);
    }
    for s in &states {
        read(&mut calls, s);
        for with_before in [false, true] {
            let (mut c, mut rust) = (domain(*s), domain(*s));
            renew(&mut calls, &mut c, &mut rust, with_before);
        }
        let (mut c, mut rust) = (*s, *s);
        init(&mut calls, &mut c, &mut rust);
    }
    // Every (turns_per_year, turn) for a few mandates, and turns_per_year == 0 at turn 0.
    let mut c = g.realistic();
    for mandate in [0, 1, 2, 51, 52, u8::MAX] {
        for tpy in 1..=u8::MAX {
            for turn in 0..=u8::MAX {
                (c.mandate, c.turns_per_year, c.turn) = (mandate, tpy, turn);
                let input = || format!("mandate={mandate}, tpy={tpy}, turn={turn}");
                calls.tick("sim_senate_renewal_due");
                check(compare(
                    MODULE,
                    "sim_senate_renewal_due",
                    input,
                    "return",
                    refc::senate::renewal_due(&c),
                    sim_senate_renewal_due(&c),
                ));
                calls.tick("sim_senate_renewal_in");
                check(compare(
                    MODULE,
                    "sim_senate_renewal_in",
                    input,
                    "return",
                    refc::senate::renewal_in(&c),
                    sim_senate_renewal_in(&c),
                ));
            }
        }
    }
    (c.turns_per_year, c.turn) = (0, 0);
    assert_eq!(refc::senate::renewal_due(&c), sim_senate_renewal_due(&c));
    calls.require(
        "senate bounds",
        &["sim_senate_renew(before)", "sim_senate_renew(NULL)"],
        2_000,
        0,
    );
}

/// Successive renewals of one Senate, opinion and relations moving: a small difference accumulates.
#[test]
fn sequences() {
    let mut calls = Calls::default();
    let mut g = Gen::new(42);
    for _ in 0..6_500 {
        let mut c = domain(g.country());
        let mut rust = c;
        init(&mut calls, &mut c, &mut rust);
        for step in 0..20 {
            let other = g.country();
            for s in [&mut c, &mut rust] {
                s.opinion = other.opinion;
                s.relation = other.relation;
                s.relation_base = other.relation_base;
                s.gauges = other.gauges;
                s.rng = other.rng;
                s.turn = s.turn.wrapping_add(other.turns_per_year);
            }
            renew(&mut calls, &mut c, &mut rust, step % 2 == 0);
            read(&mut calls, &c);
        }
    }
    calls.require(
        "senate sequences",
        &[
            "sim_senate_renew(before)",
            "sim_senate_renew(NULL)",
            "sim_senate_bloc_seats",
            "sim_impeach_senate_votes",
            "sim_senate_renewal_due",
        ],
        65_000,
        1_000_000,
    );
}
