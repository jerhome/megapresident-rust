//! Differential tests of `election`: C reference against `mp_core::election`; return value, the whole
//! `Country` (draws included) and every field of `ElectionResult` compared after every call.
//!
//! Domain where the C is defined: every value (ids are built by the module, themes are checked, every
//! intermediate fits in `i32`, the narrowing conversions wrap with GCC and Clang).
//!
//! Outside reach: in a duel between two opponents (player eliminated) the two shares of the first round are too
//! close for the second round to reach its bounds.

use mp_core::election::*;
use mp_core::sim_state::*;
use mp_diff::country::compare_country;
use mp_diff::r#gen::{Gen, bounds};
use mp_diff::{Calls, check, compare, refc};

const MODULE: &str = "election";

const FUNCTIONS: [&str; 5] = [
    "sim_player_orientation",
    "election_opponents",
    "sim_campaign_popularity",
    "sim_election",
    "sim_mandate_score",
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
fn preset() -> ElectionResult {
    ElectionResult {
        cand: [0xA5; 5],
        round1: [-1234; 5],
        finalist: [0x5A; 2],
        round2: [-4321; 2],
        elected: 0xC3,
    }
}

fn compare_result(input: &dyn Fn() -> String, c: &ElectionResult, r: &ElectionResult) {
    macro_rules! fields {
        ($($f:ident),*) => {{
            // No `..`: a field added to `ElectionResult` must be listed here.
            let ElectionResult { $($f),* } = *c;
            $(check(compare(MODULE, "sim_election", input, stringify!($f), $f, r.$f));)*
        }};
    }
    fields!(cand, round1, finalist, round2, elected);
}

/// Names the situations met by one election (from the result of the reference).
fn record(seen: &mut Calls, before: &Country, pop: i16, out: &ElectionResult) {
    seen.tick(match before.orientation {
        ORIENT_GAUCHE => "orientation left",
        ORIENT_CENTRE => "orientation centre",
        ORIENT_DROITE => "orientation right",
        _ => "orientation unknown",
    });
    seen.tick(match before.theme {
        THEME_EMPLOI => "theme emploi",
        THEME_SECURITE => "theme securite",
        THEME_POUVOIR_ACHAT => "theme pouvoir d'achat",
        THEME_ECOLOGIE => "theme ecologie",
        THEME_SANTE_RETRAITES => "theme sante",
        THEME_NONE => "theme none",
        _ => "theme unknown",
    });
    if pop == 0 {
        seen.tick("popularity 0");
    }
    if pop == 1000 {
        seen.tick("popularity 1000");
    }
    let sum = |v: &[i16]| v.iter().map(|&x| i32::from(x)).sum::<i32>();
    assert_eq!(sum(&out.round1), 1000, "round1 of {before:?}");
    assert_eq!(sum(&out.round2), 1000, "round2 of {before:?}");
    seen.tick("both rounds sum to 1000");

    let r1 = out.round1;
    if r1[0] == 40 {
        seen.tick("R1 min");
    }
    if r1[0] == 600 {
        seen.tick("R1 max");
    }

    let player = out.finalist.iter().position(|&f| f == CAND_JOUEUR);
    seen.tick(match (player, out.elected) {
        (Some(0), 0) => "player first, beaten",
        (Some(0), _) => "player first, elected",
        (Some(_), 0) => "player second, beaten",
        (Some(_), _) => "player second, elected",
        (None, _) => "player eliminated",
    });
    if let Some(i) = player {
        if out.round2[i] == 150 {
            seen.tick("R2 min");
        }
        if out.round2[i] == 850 {
            seen.tick("R2 max");
        }
        if out.round2[i] == 500 {
            seen.tick("R2 tie, player beaten");
        }
    }
    for f in out.finalist {
        let duel = player.is_none();
        let name = match (f, duel) {
            (CAND_GAUCHE_RADICALE, false) => "radical left against the player",
            (CAND_ECOLO, false) => "green against the player",
            (CAND_CENTRE, false) => "centre against the player",
            (CAND_DROITE, false) => "right against the player",
            (CAND_NATIONALISTE, false) => "nationalist against the player",
            (CAND_GAUCHE_RADICALE, true) => "radical left in a duel",
            (CAND_ECOLO, true) => "green in a duel",
            (CAND_CENTRE, true) => "centre in a duel",
            (CAND_DROITE, true) => "right in a duel",
            (CAND_NATIONALISTE, true) => "nationalist in a duel",
            _ => continue,
        };
        seen.tick(name);
    }

    // Ties of the first round.
    let max = *r1.iter().max().unwrap();
    if r1[0] == max && r1[1..].contains(&max) {
        seen.tick("tie for first with the player");
    }
    if r1[1..].iter().filter(|&&v| v == max).count() > 1 {
        seen.tick("tie for first between opponents");
    }
    let second = {
        let mut v = r1;
        v.sort_unstable();
        v[3]
    };
    if second < max && r1[0] == second && r1[1..].contains(&second) {
        // An opponent leads: the search of the second starts at the player, who keeps the place on a tie.
        assert_eq!(out.finalist[1], CAND_JOUEUR, "tie for second of {before:?}");
        seen.tick("tie for second, won by the player");
    }
}

fn election(calls: &mut Calls, seen: &mut Calls, start: &Country) {
    let input = || format!("before={start:?}");
    let (mut c, mut rust) = (*start, *start);
    let (mut out_c, mut out_r) = (preset(), preset());
    let pop = refc::election::campaign_popularity(start);
    refc::election::election(&mut c, &mut out_c);
    sim_election(&mut rust, &mut out_r);
    calls.tick("sim_election");
    compare_result(&input, &out_c, &out_r);
    check(compare_country(MODULE, "sim_election", &input, &c, &rust));
    record(seen, start, pop, &out_c);
}

fn mandate_score(calls: &mut Calls, seen: &mut Calls, c: &Country, reelected: u8) {
    let input = || format!("reelected={reelected}, country={c:?}");
    let (a, b) = (
        refc::election::mandate_score(c, reelected),
        sim_mandate_score(c, reelected),
    );
    seen.tick(match (a, reelected) {
        (0, 0) => "score 0",
        (0, _) => "score 0, reelected",
        (u16::MAX, 0) => "score capped",
        (u16::MAX, _) => "score capped, reelected",
        (_, 0) => "score between",
        _ => "score between, reelected",
    });
    same(calls, "sim_mandate_score", input, a, b);
}

/// Orientation, campaign popularity, election and score of one state.
fn country(calls: &mut Calls, seen: &mut Calls, c: &Country, reelected: u8) {
    let input = || format!("country={c:?}");
    let (a, b) = (
        refc::election::player_orientation(c),
        sim_player_orientation(c),
    );
    same(calls, "sim_player_orientation", input, a, b);
    let (a, b) = (
        refc::election::campaign_popularity(c),
        sim_campaign_popularity(c),
    );
    same(calls, "sim_campaign_popularity", input, a, b);
    election(calls, seen, c);
    mandate_score(calls, seen, c, reelected);
}

/// A game state where the player is close to the opponents: ties and every ranking happen.
fn contested(g: &mut Gen) -> Country {
    let mut c = g.realistic();
    c.orientation = if g.below(8) == 0 {
        g.range(3, 255) as u8
    } else {
        g.below(3) as u8
    };
    c.theme = if g.below(8) == 0 {
        g.range(6, 255) as u8
    } else {
        g.below(6) as u8
    };
    let level = g.range(150, 700);
    for o in c.opinion.iter_mut() {
        *o = (level + g.range(-60, 60)) as i16;
    }
    c
}

/// A state at one of the ends of the popularity and of the record of the mandate.
fn landslide(g: &mut Gen) -> Country {
    let mut c = contested(g);
    let good = g.below(2) == 0;
    let (opinion, pillar, unemployment) = if good {
        (1000, 1000, 200)
    } else {
        (0, 0, 2500)
    };
    c.opinion = [opinion; 5];
    c.pillars = [pillar; 6];
    c.pillars_start = [1000 - pillar; 6];
    c.unemployment = unemployment;
    c.unemployment_start = 2700 - unemployment;
    c
}

#[test]
fn table_and_size() {
    check(compare(
        MODULE,
        "cand_orientation",
        || "table".into(),
        "cand_orientation",
        *refc::election::cand_orientation(),
        CAND_ORIENTATION,
    ));
    assert_eq!(
        refc::election::result_size() as usize,
        core::mem::size_of::<ElectionResult>()
    );
}

#[test]
fn election_module() {
    let mut calls = Calls::default();
    let mut seen = Calls::default();
    let mut g = Gen::new(11);

    for orientation in 0..=u8::MAX {
        let (mut a, mut b) = ([0xA5; ELECTION_OPPONENTS], [0xA5; ELECTION_OPPONENTS]);
        refc::election::opponents(orientation, &mut a);
        election_opponents(orientation, &mut b);
        let input = || format!("orientation={orientation}");
        same(&mut calls, "election_opponents", input, a, b);
        let mut c = g.realistic();
        c.orientation = orientation;
        country(&mut calls, &mut seen, &c, orientation);
    }
    for c in bounds() {
        for reelected in [0, 1, u8::MAX] {
            country(&mut calls, &mut seen, &c, reelected);
        }
    }
    for k in 0..400_000u32 {
        let c = match k % 4 {
            0 => g.country(),
            1 => landslide(&mut g),
            _ => contested(&mut g),
        };
        country(&mut calls, &mut seen, &c, (k / 4 % 2) as u8);
    }
    // Score at its cap and at 0, out of the reach of a game.
    for _ in 0..20_000 {
        let mut c = g.wild();
        let high = g.below(2) == 0;
        let (v, w) = if high {
            (i16::MAX, i16::MIN)
        } else {
            (i16::MIN, i16::MAX)
        };
        c.opinion = [v; 5];
        c.pillars = [v; 6];
        c.pillars_start = [w; 6];
        for reelected in [0, 1] {
            mandate_score(&mut calls, &mut seen, &c, reelected);
        }
    }

    calls.require(MODULE, &FUNCTIONS, 256, 1_000_000);
    seen.require(
        "outcomes",
        &[
            "player first, elected",
            "player first, beaten",
            "player second, elected",
            "player second, beaten",
            "player eliminated",
            "radical left against the player",
            "green against the player",
            "centre against the player",
            "right against the player",
            "nationalist against the player",
            "radical left in a duel",
            "green in a duel",
            "centre in a duel",
            "right in a duel",
            "nationalist in a duel",
            "tie for first with the player",
            "tie for first between opponents",
            "tie for second, won by the player",
            "R2 tie, player beaten",
            "R1 min",
            "R1 max",
            "R2 min",
            "R2 max",
            "orientation left",
            "orientation centre",
            "orientation right",
            "orientation unknown",
            "theme emploi",
            "theme securite",
            "theme pouvoir d'achat",
            "theme ecologie",
            "theme sante",
            "theme none",
            "theme unknown",
            "popularity 0",
            "popularity 1000",
            "both rounds sum to 1000",
            "score 0",
            "score 0, reelected",
            "score between",
            "score between, reelected",
            "score capped",
            "score capped, reelected",
        ],
        10,
        0,
    );
}
