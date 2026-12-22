//! Differential tests of `parliament`: C reference against `mp_core::parliament`; return value, every field of
//! `VoteResult` and the whole `Country` compared after every call.
//!
//! Domain where the C is defined:
//! - `parl_group_score`: `group < 5` (index of `relation` and of `group_orientation`);
//! - everything else: every value (`parl_threshold` takes any group byte, the `u16` seat sums wrap,
//!   `parl_end_turn` does not divide by `turns_per_year`).
//!
//! `parl_after_vote` takes `adopted` and `pour` in Rust, a whole `VoteResult` in C: the other fields of the C
//! argument are filled with noise.

use mp_core::parliament::*;
use mp_core::sim_state::*;
use mp_diff::country::compare_country;
use mp_diff::r#gen::{Gen, bounds};
use mp_diff::{Calls, check, compare, refc};

const MODULE: &str = "parliament";

#[test]
fn tables_and_sizes() {
    let size = core::mem::size_of::<VoteResult>() as u32;
    assert_eq!(refc::parliament::vote_result_size(), size);
    let table = || "table".to_string();
    check(compare(
        MODULE,
        "group_orientation",
        table,
        "group_orientation",
        *refc::parliament::group_orientation(),
        GROUP_ORIENTATION,
    ));
    check(compare(
        MODULE,
        "group_seats_start",
        table,
        "group_seats_start",
        *refc::parliament::group_seats_start(),
        GROUP_SEATS_START,
    ));
}

fn affinity(calls: &mut Calls, law: i8, group: i8) {
    calls.tick("parl_affinity");
    check(compare(
        MODULE,
        "parl_affinity",
        || format!("law={law}, group={group}"),
        "return",
        refc::parliament::affinity(law, group),
        parl_affinity(law, group),
    ));
}

fn score(calls: &mut Calls, c: &Country, g: u8, law: i8) {
    calls.tick("parl_group_score");
    check(compare(
        MODULE,
        "parl_group_score",
        || format!("g={g}, law={law}, country={c:?}"),
        "return",
        refc::parliament::group_score(c, g, law),
        parl_group_score(c, g, law),
    ));
}

fn threshold(calls: &mut Calls, c: &Country, g: u8) {
    calls.tick("parl_threshold");
    check(compare(
        MODULE,
        "parl_threshold",
        || format!("g={g}, country={c:?}"),
        "return",
        refc::parliament::threshold(c, g),
        parl_threshold(c, g),
    ));
}

fn support(calls: &mut Calls, c: &Country) {
    calls.tick("parl_support_seats");
    check(compare(
        MODULE,
        "parl_support_seats",
        || format!("country={c:?}"),
        "return",
        refc::parliament::support_seats(c),
        parl_support_seats(c),
    ));
}

/// Vote on both sides, from the same garbage in `out`.
fn vote(calls: &mut Calls, c: &Country, law: i8, noise: u8) -> VoteResult {
    let mut a = VoteResult {
        pour: [noise; 5],
        score: [(u16::from(noise) * 257) as i16; 5],
        votes_pour: u16::from(noise) * 257,
        votes_contre: u16::from(noise),
        adopted: noise,
    };
    let mut b = a;
    refc::parliament::vote(c, law, &mut a);
    parl_vote(c, law, &mut b);
    calls.tick("parl_vote");
    let input = || format!("law={law}, country={c:?}");
    macro_rules! field {
        ($f:ident) => {
            check(compare(
                MODULE,
                "parl_vote",
                input,
                stringify!($f),
                a.$f,
                b.$f,
            ))
        };
    }
    field!(pour);
    field!(score);
    field!(votes_pour);
    field!(votes_contre);
    field!(adopted);
    a
}

fn after_vote(calls: &mut Calls, c: &mut Country, rust: &mut Country, law: i8, v: &VoteResult) {
    let before = *c;
    refc::parliament::after_vote(c, law, v);
    parl_after_vote(rust, law, v.adopted, &v.pour);
    calls.tick("parl_after_vote");
    let input = || format!("law={law}, v={v:?}, before={before:?}");
    check(compare_country(MODULE, "parl_after_vote", &input, c, rust));
}

fn end_turn(calls: &mut Calls, c: &mut Country, rust: &mut Country) {
    let before = *c;
    refc::parliament::end_turn(c);
    parl_end_turn(rust);
    calls.tick("parl_end_turn");
    let input = || format!("before={before:?}");
    check(compare_country(MODULE, "parl_end_turn", &input, c, rust));
}

#[test]
fn bounds_of_all_arguments() {
    let mut calls = Calls::default();
    let mut g = Gen::new(31);
    for law in i8::MIN..=i8::MAX {
        for group in i8::MIN..=i8::MAX {
            affinity(&mut calls, law, group);
        }
    }
    let mut states: Vec<Country> = bounds().to_vec();
    states.extend((0..40).map(|_| g.country()));
    for s in &states {
        for law in i8::MIN..=i8::MAX {
            for group in 0..GRP_COUNT {
                score(&mut calls, s, group, law);
            }
            let v = vote(&mut calls, s, law, law as u8);
            let (mut c, mut rust) = (*s, *s);
            after_vote(&mut calls, &mut c, &mut rust, law, &v);
        }
        for group in 0..=u8::MAX {
            let mut c = *s;
            threshold(&mut calls, &c, group);
            c.player_group = group;
            threshold(&mut calls, &c, group);
        }
        support(&mut calls, s);
    }
    // The majority exactly at, under and over the threshold.
    for seats in SEATS_MAJORITY - 2..=SEATS_MAJORITY + 2 {
        let mut c = g.realistic();
        c.seats = [0, seats, 0, 577 - seats, 0];
        for player in 0..GRP_COUNT {
            c.player_group = player;
            for law in i8::MIN..=i8::MAX {
                vote(&mut calls, &c, law, 0);
            }
            for group in 0..GRP_COUNT {
                threshold(&mut calls, &c, group);
            }
        }
    }
    // Every popularity and every relation around the targets.
    let base = g.realistic();
    for opinion in i16::MIN..=i16::MAX {
        let mut c = base;
        c.opinion = [opinion; 5];
        c.turns_per_year = 4;
        c.pm = (opinion & 3) as u8;
        let mut rust = c;
        end_turn(&mut calls, &mut c, &mut rust);
    }
    for relation in 0..=u8::MAX {
        for turn in 0..=u8::MAX {
            let mut c = base;
            (c.relation, c.turn, c.turns_per_year) = ([relation; 5], turn, 12);
            let mut rust = c;
            end_turn(&mut calls, &mut c, &mut rust);
        }
    }
    calls.require(
        "parliament bounds",
        &["parl_affinity", "parl_group_score", "parl_end_turn"],
        50_000,
        0,
    );
}

/// Votes and turns played on one country: the relations accumulate.
#[test]
fn sequences() {
    let mut calls = Calls::default();
    let mut g = Gen::new(32);
    for _ in 0..3_500 {
        let mut c = g.country();
        let mut rust = c;
        for _ in 0..40 {
            let law = g.any_i8();
            let mut v = vote(&mut calls, &c, law, g.any_u8());
            after_vote(&mut calls, &mut c, &mut rust, law, &v);
            // Any byte as `adopted` and `pour`, not only the ones of a vote.
            if g.below(4) == 0 {
                v.adopted = g.any_u8() & g.any_u8();
                v.pour = [(); 5].map(|()| g.any_u8() & g.any_u8());
                after_vote(&mut calls, &mut c, &mut rust, law, &v);
            }
            end_turn(&mut calls, &mut c, &mut rust);
            score(&mut calls, &c, g.below(5) as u8, law);
            let group = g.any_u8() % 8;
            threshold(&mut calls, &c, group);
            support(&mut calls, &c);
            affinity(&mut calls, law, g.any_i8());
            for s in [&mut c, &mut rust] {
                s.turn = s.turn.wrapping_add(1);
            }
        }
    }
    calls.require(
        "parliament sequences",
        &[
            "parl_affinity",
            "parl_group_score",
            "parl_threshold",
            "parl_vote",
            "parl_after_vote",
            "parl_end_turn",
            "parl_support_seats",
        ],
        140_000,
        1_000_000,
    );
}
