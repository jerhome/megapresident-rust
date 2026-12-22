//! Differential tests of `cohab`: C reference against `mp_core::cohab`; return value and the whole `Country`
//! compared after every call. `sim_law_sovereign` is covered by `tests/leaves.rs`.
//!
//! Domain where the C is defined:
//! - `sim_cohab_next_law`, `cohab_government_quarter`: `cohab_group < 5` (index of `group_orientation`) during a
//!   cohabitation; the states here also keep `n_pending <= 8`;
//! - everything else: every value.

use mp_core::cohab::*;
use mp_core::laws::{LAW_DEFS, LOI_COUNT};
use mp_core::sim_state::*;
use mp_diff::country::compare_country;
use mp_diff::r#gen::{Gen, bounds};
use mp_diff::{Calls, check, compare, refc};

const MODULE: &str = "cohab";

const FUNCTIONS: [&str; 6] = [
    "sim_cohabitation",
    "sim_cohab_camp",
    "sim_cohab_next_law",
    "cohab_start",
    "cohab_end",
    "cohab_government_quarter",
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

/// The three functions that only read the state.
fn read(calls: &mut Calls, seen: &mut Calls, c: &Country) {
    let input = || format!("country={c:?}");
    let (a, b) = (refc::cohab::cohabitation(c), sim_cohabitation(c));
    same(calls, "sim_cohabitation", input, a, b);
    let (a, b) = (refc::cohab::camp(c), sim_cohab_camp(c));
    same(calls, "sim_cohab_camp", input, a, b);
    let (a, b) = (refc::cohab::next_law(c), sim_cohab_next_law(c));
    same(calls, "sim_cohab_next_law", input, a, b);
    seen.tick(if a < LOI_COUNT { "law found" } else { "no law" });
}

fn start(calls: &mut Calls, seen: &mut Calls, c: &mut Country, rust: &mut Country) {
    let before = *c;
    refc::cohab::start(c);
    cohab_start(rust);
    calls.tick("cohab_start");
    let input = || format!("before={before:?}");
    check(compare_country(MODULE, "cohab_start", &input, c, rust));
    if before.cohab != 0 {
        seen.tick("start repeated");
        return;
    }
    seen.tick("start");
    if before.cohabitations == u8::MAX {
        seen.tick("cohabitations at 255");
    }
    // Another group outside the bloc has as many seats as the chosen one.
    let best = usize::from(c.cohab_group);
    if (0..GRP_COUNT).any(|g| {
        usize::from(g) != best
            && refc::institutions::in_bloc(&before, g) == 0
            && before.seats[usize::from(g)] == before.seats[best]
    }) {
        seen.tick("seat tie");
    }
}

fn end(calls: &mut Calls, seen: &mut Calls, c: &mut Country, rust: &mut Country) {
    let before = *c;
    refc::cohab::end(c);
    cohab_end(rust);
    calls.tick("cohab_end");
    let input = || format!("before={before:?}");
    check(compare_country(MODULE, "cohab_end", &input, c, rust));
    seen.tick(if before.cohab == 0 {
        "end repeated"
    } else {
        "end"
    });
}

fn quarter(calls: &mut Calls, seen: &mut Calls, c: &mut Country, rust: &mut Country) {
    let before = *c;
    let a = refc::cohab::government_quarter(c);
    let b = cohab_government_quarter(rust);
    let input = || format!("before={before:?}");
    same(calls, "cohab_government_quarter", input, a, b);
    let name = "cohab_government_quarter";
    check(compare_country(MODULE, name, &input, c, rust));
    if before.cohab == 0 || before.status != STATUS_PLAYING {
        assert_eq!((a, c.rng), (0, before.rng), "no draw expected");
        seen.tick(if before.cohab == 0 {
            "no draw, no cohabitation"
        } else {
            "no draw, game over"
        });
        return;
    }
    let mut once = before.rng;
    let roll = once.below(100);
    assert_eq!(c.rng, once, "exactly one draw");
    if roll >= COHAB_LAW_PCT {
        assert_eq!(a, 0);
        seen.tick("draw lost");
    } else if a == 0 {
        seen.tick("draw won, no law");
    } else {
        seen.tick("draw won, law");
        if before.gov_laws == u8::MAX {
            seen.tick("gov_laws at 255");
        }
    }
}

/// Every function on one state, then start and end repeated.
fn all(calls: &mut Calls, seen: &mut Calls, s: &Country) {
    read(calls, seen, s);
    let (mut c, mut rust) = (*s, *s);
    quarter(calls, seen, &mut c, &mut rust);
    let (mut c, mut rust) = (*s, *s);
    start(calls, seen, &mut c, &mut rust);
    start(calls, seen, &mut c, &mut rust);
    quarter(calls, seen, &mut c, &mut rust);
    read(calls, seen, &c);
    end(calls, seen, &mut c, &mut rust);
    end(calls, seen, &mut c, &mut rust);
    let (mut c, mut rust) = (*s, *s);
    end(calls, seen, &mut c, &mut rust);
}

/// Brings a generated state back into the domain.
fn domain(mut c: Country) -> Country {
    c.cohab_group %= GRP_COUNT;
    c.n_pending %= SIM_MAX_PENDING as u8 + 1;
    c
}

/// A state of the domain, pushed towards the interesting values.
fn state(g: &mut Gen) -> Country {
    let mut c = domain(g.country());
    if g.below(2) == 0 {
        c.status = STATUS_PLAYING;
    }
    if g.below(8) == 0 {
        (c.cohabitations, c.gov_laws) = (u8::MAX, u8::MAX);
    }
    if g.below(4) == 0 {
        c.seats = core::array::from_fn(|_| g.below(3) as u16);
    }
    c
}

#[test]
fn bounds_and_sweeps() {
    let mut calls = Calls::default();
    let mut seen = Calls::default();
    let mut g = Gen::new(71);
    for s in bounds() {
        all(&mut calls, &mut seen, &domain(s));
    }
    // The camp does not index anything: every (cohab, group).
    for cohab in 0..=u8::MAX {
        for group in 0..=u8::MAX {
            let mut c = g.realistic();
            (c.cohab, c.cohab_group) = (cohab, group);
            let (a, b) = (refc::cohab::camp(&c), sim_cohab_camp(&c));
            let input = || format!("cohab={cohab}, group={group}");
            same(&mut calls, "sim_cohab_camp", input, a, b);
        }
    }
    // Every seat tie, for every player group (out of range included).
    for pattern in 0..3u32.pow(5) {
        for player in [0, 1, 2, 3, 4, 5, 6, 127, u8::MAX] {
            for top in [1, u16::MAX / 2] {
                let mut s = g.realistic();
                s.cohab = 0;
                s.player_group = player;
                s.seats = core::array::from_fn(|i| (pattern / 3u32.pow(i as u32) % 3) as u16 * top);
                let (mut c, mut rust) = (s, s);
                start(&mut calls, &mut seen, &mut c, &mut rust);
            }
        }
    }
    // Every law adopted but one (then all of them), for every government group.
    for group in 0..GRP_COUNT {
        for left in 0..=LOI_COUNT {
            for n in [0, 7, 8] {
                let mut s = g.realistic();
                (s.cohab, s.cohab_group, s.n_pending) = (1, group, n);
                s.status = STATUS_PLAYING;
                s.laws_adopted.w = [u32::MAX; 2];
                if left < LOI_COUNT {
                    s.laws_adopted.w[usize::from(left / 32)] &= !(1 << (left % 32));
                }
                read(&mut calls, &mut seen, &s);
                let open = left < LOI_COUNT && LAW_DEFS[usize::from(left)].sovereign == 0 && n < 8;
                assert_eq!(sim_cohab_next_law(&s), if open { left } else { LOI_COUNT });
                for seed in 0..16 {
                    let mut t = s;
                    t.rng.seed(seed);
                    t.gov_laws = if seed % 2 == 0 { u8::MAX } else { 254 };
                    let (mut c, mut rust) = (t, t);
                    quarter(&mut calls, &mut seen, &mut c, &mut rust);
                }
            }
        }
    }
    for _ in 0..60_000 {
        let s = state(&mut g);
        all(&mut calls, &mut seen, &s);
    }
    seen.require(
        "cohab outcomes",
        &[
            "law found",
            "no law",
            "start",
            "start repeated",
            "end",
            "end repeated",
            "seat tie",
            "cohabitations at 255",
            "gov_laws at 255",
            "no draw, no cohabitation",
            "no draw, game over",
            "draw lost",
            "draw won, law",
            "draw won, no law",
        ],
        100,
        0,
    );
    calls.require("cohab bounds", &FUNCTIONS, 60_000, 500_000);
}

/// Quarters of one game: the cohabitation starts and ends, the government adopts its laws.
#[test]
fn sequences() {
    let mut calls = Calls::default();
    let mut seen = Calls::default();
    let mut g = Gen::new(72);
    for _ in 0..5_000 {
        let mut c = state(&mut g);
        let mut rust = c;
        for _ in 0..80 {
            match g.below(8) {
                0 => start(&mut calls, &mut seen, &mut c, &mut rust),
                1 => end(&mut calls, &mut seen, &mut c, &mut rust),
                _ => {}
            }
            read(&mut calls, &mut seen, &c);
            quarter(&mut calls, &mut seen, &mut c, &mut rust);
            // The queue empties from time to time.
            if g.below(6) == 0 {
                (c.n_pending, rust.n_pending) = (0, 0);
            }
        }
    }
    calls.require(
        "cohab sequences",
        &["sim_cohab_next_law", "cohab_government_quarter"],
        400_000,
        1_000_000,
    );
}
