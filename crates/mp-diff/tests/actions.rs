//! Differential tests of `actions`: C reference against `mp_core::actions`; return value, the whole `Country` and
//! the whole `RefResult` compared after every call.
//!
//! Domain where the C is defined: every value of every argument, `turns_per_year == 0` included (the mandate is
//! then over, before any division). The states here also keep `player_group < 5` and `n_pending <= 8`.

use mp_core::actions::*;
use mp_core::laws::LOI_COUNT;
use mp_core::sim_state::*;
use mp_diff::country::compare_country;
use mp_diff::r#gen::{Gen, bounds};
use mp_diff::{Calls, check, compare, refc};

const MODULE: &str = "actions";

const FUNCTIONS: [&str; 5] = [
    "sim_referendum_check",
    "sim_referendum_preview",
    "sim_referendum",
    "sim_reshuffle_check",
    "sim_reshuffle",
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

/// Field by field, to name the first difference.
fn same_result(function: &'static str, input: &dyn Fn() -> String, c: RefResult, rust: RefResult) {
    // No `..`: a field added to `RefResult` must be listed here.
    let RefResult {
        yes_elec,
        yes,
        adopted,
    } = c;
    check(compare(
        MODULE,
        function,
        input,
        "yes_elec",
        yes_elec,
        rust.yes_elec,
    ));
    check(compare(MODULE, function, input, "yes", yes, rust.yes));
    check(compare(
        MODULE,
        function,
        input,
        "adopted",
        adopted,
        rust.adopted,
    ));
}

/// A result that no call produces, to see what is written.
fn sentinel(g: &mut Gen) -> RefResult {
    RefResult {
        yes_elec: core::array::from_fn(|_| g.any_i16()),
        yes: -7,
        adopted: 0xA5,
    }
}

fn rfd_name(code: u8) -> &'static str {
    match code {
        RFD_OK => "rfd ok",
        RFD_ERR_ID => "rfd err id",
        RFD_ERR_CP => "rfd err cp",
        RFD_ERR_USED => "rfd err used",
        RFD_ERR_ADOPTED => "rfd err adopted",
        RFD_ERR_FULL => "rfd err full",
        RFD_ERR_STATE => "rfd err state",
        other => panic!("unexpected code {other}"),
    }
}

fn rsh_name(code: u8) -> &'static str {
    match code {
        RSH_OK => "rsh ok",
        RSH_ERR_CP => "rsh err cp",
        RSH_ERR_YEAR => "rsh err year",
        RSH_ERR_COHAB => "rsh err cohab",
        RSH_ERR_PM => "rsh err pm",
        RSH_ERR_STATE => "rsh err state",
        other => panic!("unexpected code {other}"),
    }
}

const OUTCOMES: [&str; 17] = [
    "rfd ok",
    "rfd err id",
    "rfd err cp",
    "rfd err used",
    "rfd err adopted",
    "rfd err full",
    "rfd err state",
    "rsh ok",
    "rsh err cp",
    "rsh err year",
    "rsh err cohab",
    "rsh err pm",
    "rsh err state",
    "won with out",
    "won without out",
    "lost with out",
    "lost without out",
];

fn preview(calls: &mut Calls, g: &mut Gen, c: &Country, id: u8) {
    let noise = sentinel(g);
    let (mut a, mut b) = (noise, noise);
    refc::actions::referendum_preview(c, id, &mut a);
    sim_referendum_preview(c, id, &mut b);
    calls.tick("sim_referendum_preview");
    let input = || format!("id={id}, country={c:?}");
    same_result("sim_referendum_preview", &input, a, b);
}

/// `sim_referendum_check`, then `sim_referendum` with and without `out`.
fn referendum(
    calls: &mut Calls,
    seen: &mut Calls,
    g: &mut Gen,
    c: &mut Country,
    rust: &mut Country,
    id: u8,
    with_out: bool,
) {
    let before = *c;
    let input = || format!("id={id}, out={with_out}, before={before:?}");
    let checked = refc::actions::referendum_check(c, id);
    let b = sim_referendum_check(rust, id);
    same(calls, "sim_referendum_check", input, checked, b);
    check(compare_country(
        MODULE,
        "sim_referendum_check",
        &input,
        c,
        rust,
    ));

    let noise = sentinel(g);
    let (mut out_c, mut out_rust) = (noise, noise);
    let a = refc::actions::referendum(c, id, with_out.then_some(&mut out_c));
    let b = sim_referendum(rust, id, with_out.then_some(&mut out_rust));
    same(calls, "sim_referendum", input, a, b);
    check(compare_country(MODULE, "sim_referendum", &input, c, rust));
    same_result("sim_referendum", &input, out_c, out_rust);
    assert_eq!(a, checked);
    seen.tick(rfd_name(a));
    if a != RFD_OK {
        assert_eq!(*c, before, "a refusal changes nothing, rng included");
        assert_eq!(out_rust, noise, "a refusal leaves `out` untouched");
        return;
    }
    // The queue grew by one law if and only if the people adopted it.
    let won = c.n_pending != before.n_pending;
    seen.tick(match (won, with_out) {
        (true, true) => "won with out",
        (true, false) => "won without out",
        (false, true) => "lost with out",
        (false, false) => "lost without out",
    });
    if with_out {
        assert_eq!(out_rust.adopted, u8::from(won));
    } else {
        assert_eq!(out_rust, noise);
    }
}

fn reshuffle(
    calls: &mut Calls,
    seen: &mut Calls,
    c: &mut Country,
    rust: &mut Country,
    pm: u8,
) -> u8 {
    let before = *c;
    let input = || format!("pm={pm}, before={before:?}");
    let checked = refc::actions::reshuffle_check(c, pm);
    let b = sim_reshuffle_check(rust, pm);
    same(calls, "sim_reshuffle_check", input, checked, b);
    check(compare_country(
        MODULE,
        "sim_reshuffle_check",
        &input,
        c,
        rust,
    ));
    let a = refc::actions::reshuffle(c, pm);
    let b = sim_reshuffle(rust, pm);
    same(calls, "sim_reshuffle", input, a, b);
    check(compare_country(MODULE, "sim_reshuffle", &input, c, rust));
    assert_eq!(a, checked);
    seen.tick(rsh_name(a));
    a
}

/// Brings a generated state back into the domain.
fn domain(mut c: Country) -> Country {
    c.player_group %= GRP_COUNT;
    c.n_pending %= SIM_MAX_PENDING as u8 + 1;
    c
}

/// A state of the domain, pushed towards the accepted actions and each refusal.
fn state(g: &mut Gen) -> Country {
    let mut c = domain(g.country());
    if g.below(4) != 0 {
        c.status = STATUS_PLAYING;
        if c.turns_per_year > 51 {
            c.turns_per_year = if g.below(2) == 0 { 4 } else { 12 };
        }
        c.turn = g.below(5 * u32::from(c.turns_per_year)) as u8;
        c.cp = g.below(16) as u8;
        c.referendum_done = u8::from(g.below(6) == 0);
        c.cohab = u8::from(g.below(6) == 0);
        c.reshuffle_year = g.below(7) as u8;
    }
    if g.below(16) == 0 {
        c.turns_per_year = 0;
    }
    if g.below(8) == 0 {
        c.n_pending = SIM_MAX_PENDING as u8;
    }
    c
}

/// An id that is often a law, sometimes anything.
fn law_id(g: &mut Gen) -> u8 {
    match g.below(8) {
        0 => g.any_u8(),
        _ => g.below(u32::from(LOI_COUNT)) as u8,
    }
}

#[test]
fn sizes() {
    assert_eq!(
        refc::actions::result_size(),
        core::mem::size_of::<RefResult>() as u32
    );
}

#[test]
fn bounds_of_all_arguments() {
    let mut calls = Calls::default();
    let mut seen = Calls::default();
    let mut g = Gen::new(81);
    let mut states: Vec<Country> = bounds().map(domain).to_vec();
    states.extend((0..800).map(|_| state(&mut g)));
    for s in &states {
        for id in 0..=u8::MAX {
            preview(&mut calls, &mut g, s, id);
            for with_out in [true, false] {
                let (mut c, mut rust) = (*s, *s);
                referendum(
                    &mut calls, &mut seen, &mut g, &mut c, &mut rust, id, with_out,
                );
            }
            let (mut c, mut rust) = (*s, *s);
            reshuffle(&mut calls, &mut seen, &mut c, &mut rust, id);
        }
    }
    seen.require("actions outcomes", &OUTCOMES, 100, 0);
    calls.require("actions bounds", &FUNCTIONS, 200_000, 1_000_000);
}

/// Every prime minister towards every other one, every year around `reshuffle_year`, every
/// `turns_per_year`.
#[test]
fn reshuffles() {
    let mut calls = Calls::default();
    let mut seen = Calls::default();
    let mut g = Gen::new(82);
    let mut done = [[0u32; PM_COUNT as usize]; 5];
    for from in 0..5u8 {
        for to in 0..=PM_COUNT {
            for tpy in 0..=u8::MAX {
                for turn in [0, tpy.wrapping_mul(2), tpy.wrapping_mul(5), u8::MAX] {
                    let mut s = domain(g.realistic());
                    (s.status, s.cohab, s.cp, s.pm) = (STATUS_PLAYING, 0, 10, from);
                    (s.turns_per_year, s.turn) = (tpy, turn);
                    let year = turn.checked_div(tpy).unwrap_or(0);
                    for last in [0, year, year.wrapping_add(1), year.wrapping_add(2)] {
                        s.reshuffle_year = last;
                        let (mut c, mut rust) = (s, s);
                        let r = reshuffle(&mut calls, &mut seen, &mut c, &mut rust, to);
                        if tpy == 0 {
                            assert_eq!(r, RSH_ERR_STATE);
                        }
                        if r == RSH_OK {
                            done[usize::from(from)][usize::from(to)] += 1;
                        }
                        // A second one in the same year, towards every profile.
                        for next in 0..PM_COUNT {
                            let (mut c2, mut rust2) = (c, rust);
                            reshuffle(&mut calls, &mut seen, &mut c2, &mut rust2, next);
                        }
                    }
                }
            }
        }
    }
    // `from` 3 and 4 are PM_NONE and PM_OPPOSITION left over, outside a cohabitation.
    for (from, row) in done.iter().enumerate() {
        for (to, n) in row.iter().enumerate() {
            assert_eq!(*n > 0, from != to, "reshuffle {from} -> {to}: {n}");
        }
    }
    calls.require(
        "actions reshuffles",
        &["sim_reshuffle_check", "sim_reshuffle"],
        100_000,
        0,
    );
}

/// Every law and every CP around the cost, won and lost, then turns of one game.
#[test]
fn sequences() {
    let mut calls = Calls::default();
    let mut seen = Calls::default();
    let mut g = Gen::new(83);
    for id in 0..LOI_COUNT {
        for cp in 0..16 {
            for opinion in [0, 450, 1000] {
                for seed in 0..8 {
                    let mut s = domain(g.realistic());
                    (s.status, s.turn, s.cp, s.referendum_done) = (STATUS_PLAYING, 1, cp, 0);
                    s.opinion = [opinion; 5];
                    s.laws_adopted.w = [0; 2];
                    s.n_pending %= SIM_MAX_PENDING as u8;
                    s.rng.seed(seed);
                    preview(&mut calls, &mut g, &s, id);
                    let (mut c, mut rust) = (s, s);
                    referendum(
                        &mut calls,
                        &mut seen,
                        &mut g,
                        &mut c,
                        &mut rust,
                        id,
                        seed % 2 == 0,
                    );
                }
            }
        }
    }
    for _ in 0..8_000 {
        let mut c = state(&mut g);
        let mut rust = c;
        for _ in 0..40 {
            let id = law_id(&mut g);
            let with_out = g.below(2) == 0;
            preview(&mut calls, &mut g, &c, id);
            referendum(
                &mut calls, &mut seen, &mut g, &mut c, &mut rust, id, with_out,
            );
            let pm = g.below(u32::from(PM_COUNT) + 1) as u8;
            reshuffle(&mut calls, &mut seen, &mut c, &mut rust, pm);
            let new_term = g.below(8) == 0;
            let cp = g.below(16) as u8;
            for s in [&mut c, &mut rust] {
                s.turn = s.turn.wrapping_add(1);
                s.cp = cp;
                if new_term {
                    (s.turn, s.referendum_done, s.n_pending) = (0, 0, 0);
                }
            }
        }
    }
    seen.require("actions sequence outcomes", &OUTCOMES, 1, 0);
    calls.require("actions sequences", &FUNCTIONS, 300_000, 1_000_000);
}
