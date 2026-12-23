//! Cases of `election`. The `ElectionResult`, or the four opponents, are in the output area of the state, filled
//! beforehand: the padding bytes (5 and 23) and what follows the result must keep their filling. The previews take a
//! `const Country *`: a Rust side that wrote would differ from the C.

use super::{OUT_FILL, Outcome, Sweep, bound_states};
use crate::{Bench, COUNTRY_WORDS, Func, RANDOM_CASES, State};
use mp_core::election::{CAND_POOL_COUNT, ELECTION_OPPONENTS, ElectionResult};
use mp_core::sim_state::{Country, ORIENT_COUNT, THEME_COUNT};

const POOL: usize = CAND_POOL_COUNT as usize;

sides! {
    sim_player_orientation / ref_sim_player_orientation(c: *const Country) -> i8;
    election_opponents / ref_election_opponents(orientation: u8, out: *mut u8);
    sim_campaign_popularity / ref_sim_campaign_popularity(c: *const Country) -> i16;
    sim_election / ref_sim_election(c: *mut Country, out: *mut ElectionResult);
    sim_mandate_score / ref_sim_mandate_score(c: *const Country, reelected: u8) -> u16;
}

unsafe extern "C" {
    static cand_orientation: [i8; POOL];
    static ref_cand_orientation: [i8; POOL];
}

const CAND_ORIENTATION: Func = Func::named("cand_orientation");
const PLAYER_ORIENTATION: Func = Func::named("sim_player_orientation");
const OPPONENTS: Func = Func::named("election_opponents");
const CAMPAIGN: Func = Func::named("sim_campaign_popularity");
const ELECTION: Func = Func::named("sim_election");
const SCORE: Func = Func::named("sim_mandate_score");

fn filled(before: &State) -> State {
    let mut s = *before;
    s.0[COUNTRY_WORDS..].fill(OUT_FILL);
    s
}

fn player_orientation(b: &mut Bench, before: &State) -> Outcome {
    b.case(
        PLAYER_ORIENTATION,
        [0; 3],
        before,
        // SAFETY: valid `Country`; every orientation is defined.
        |s| unsafe { ref_sim_player_orientation(s.country()) as u32 },
        // SAFETY: as above.
        |s| unsafe { sim_player_orientation(s.country()) as u32 },
    )
}

fn opponents(b: &mut Bench, orientation: u8) -> Outcome {
    b.case(
        OPPONENTS,
        [orientation as u32, 0, 0],
        &filled(&State::ZERO),
        |s| {
            let (_, out) = s.country_and_out::<[u8; ELECTION_OPPONENTS]>();
            // SAFETY: `out` has `ELECTION_OPPONENTS` writable bytes.
            unsafe { ref_election_opponents(orientation, out.cast()) };
            0
        },
        |s| {
            let (_, out) = s.country_and_out::<[u8; ELECTION_OPPONENTS]>();
            // SAFETY: as above.
            unsafe { election_opponents(orientation, out.cast()) };
            0
        },
    )
}

fn campaign(b: &mut Bench, before: &State) -> Outcome {
    b.case(
        CAMPAIGN,
        [0; 3],
        before,
        // SAFETY: valid `Country`; an unknown theme gives no bonus.
        |s| unsafe { ref_sim_campaign_popularity(s.country()) as u32 },
        // SAFETY: as above.
        |s| unsafe { sim_campaign_popularity(s.country()) as u32 },
    )
}

fn election(b: &mut Bench, before: &State) -> Outcome {
    b.case(
        ELECTION,
        [0; 3],
        &filled(before),
        |s| {
            let (c, out) = s.country_and_out::<ElectionResult>();
            // SAFETY: valid exclusive `Country`; `out` is an aligned, writable `ElectionResult` outside it.
            unsafe { ref_sim_election(c, out) };
            0
        },
        |s| {
            let (c, out) = s.country_and_out::<ElectionResult>();
            // SAFETY: as above.
            unsafe { sim_election(c, out) };
            0
        },
    )
}

fn score(b: &mut Bench, before: &State, reelected: u8) -> Outcome {
    b.case(
        SCORE,
        [reelected as u32, 0, 0],
        before,
        // SAFETY: valid `Country`; every value is defined.
        |s| unsafe { ref_sim_mandate_score(s.country(), reelected) as u32 },
        // SAFETY: as above.
        |s| unsafe { sim_mandate_score(s.country(), reelected) as u32 },
    )
}

/// The fields of the record of the mandate at the same level everywhere.
fn record(c: &mut Country, now: i16, start: i16) {
    c.pillars = [now; _];
    c.pillars_start = [start; _];
    c.unemployment = 900;
    c.unemployment_start = 900;
    c.debt = now;
    c.debt_start = start;
}

/// Every orientation and theme, with a president from very unpopular (eliminated) to very popular (first).
fn elections(b: &mut Bench, base: &State) -> Outcome {
    for orientation in 0..=ORIENT_COUNT {
        for theme in 0..=THEME_COUNT {
            for opinion in [0, 250, 350, 420, 500, 1000] {
                for seed in [1, 0x1234_5678, 0x9ABC_DEF0, 0x0F1E_2D3D] {
                    let before = base.restrict(|c| {
                        c.orientation = orientation;
                        c.theme = theme;
                        c.opinion = [opinion; _];
                        record(c, 500, 500);
                        c.rng.state = seed;
                    });
                    election(b, &before)?;
                }
                let before = base.restrict(|c| {
                    c.orientation = orientation;
                    c.theme = theme;
                    c.opinion = [opinion; _];
                    record(c, 500, 500);
                });
                campaign(b, &before)?;
            }
        }
    }
    Ok(())
}

/// Credibility of each theme and record of the mandate past their clamps, score past both ends.
fn records(b: &mut Bench, base: &State) -> Outcome {
    let levels = [i16::MIN, -1000, 0, 500, 1000, i16::MAX];
    for now in levels {
        for start in levels {
            for theme in 0..THEME_COUNT {
                let before = base.restrict(|c| {
                    record(c, now, start);
                    c.unemployment_start = now;
                    c.unemployment = start;
                    c.theme = theme;
                    c.budget_lvl = [if now > start { -1 } else { 1 }; _];
                });
                campaign(b, &before)?;
                election(b, &before)?;
                score(b, &before, 0)?;
                score(b, &before, 1)?;
            }
        }
    }
    Ok(())
}

/// [`Sweep::game_state`], then the fields only `election` reads.
fn state(sw: &mut Sweep) -> State {
    let mut s = sw.game_state();
    let c = s.country();
    let r = sw.next();
    // Three states out of four with a theme and a record of a game, and the whole scale of popularity.
    if r & 3 != 0 {
        c.theme = (r >> 8) as u8 % (THEME_COUNT + 1);
        c.unemployment_start = 200 + sw.below(2301) as i16;
        for v in &mut c.pillars_start {
            *v = sw.below(1001) as i16;
        }
    }
    s
}

pub fn run(b: &mut Bench) -> Outcome {
    for i in 0..CAND_POOL_COUNT {
        b.case(
            CAND_ORIENTATION,
            [i as u32, 0, 0],
            &State::ZERO,
            // SAFETY: constant tables of `CAND_POOL_COUNT` entries.
            |_| unsafe { ref_cand_orientation[i as usize] as u32 },
            // SAFETY: as above.
            |_| unsafe { cand_orientation[i as usize] as u32 },
        )?;
    }
    for orientation in 0..=u8::MAX {
        opponents(b, orientation)?;
    }
    for before in &bound_states() {
        player_orientation(b, before)?;
        campaign(b, before)?;
        election(b, before)?;
        for reelected in [0, 1, u8::MAX] {
            score(b, before, reelected)?;
        }
    }
    let mut sw = Sweep(0xDEF1_3579);
    let base = sw.game_state();
    for orientation in 0..=u8::MAX {
        player_orientation(b, &base.restrict(|c| c.orientation = orientation))?;
        let before = base.restrict(|c| c.theme = orientation);
        campaign(b, &before)?;
    }
    elections(b, &base)?;
    records(b, &base)?;
    for _ in 0..RANDOM_CASES {
        let before = state(&mut sw);
        let r = sw.next();
        player_orientation(b, &before)?;
        opponents(b, r as u8)?;
        campaign(b, &before)?;
        election(b, &before)?;
        score(b, &before, (r >> 8) as u8 & 3)?;
    }
    Ok(())
}
