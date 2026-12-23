//! Cases of `opinion`.

use super::{Outcome, Sweep, bound_states};
use crate::{Bench, Func, RANDOM_CASES, State};
use mp_core::sim_state::{Country, ELEC_COUNT};

sides! {
    sim_opinion_target / ref_sim_opinion_target(c: *const Country, electorate: u8) -> i16;
    sim_opinion_update / ref_sim_opinion_update(c: *mut Country);
}

const TARGET: Func = Func::named("sim_opinion_target");
const UPDATE: Func = Func::named("sim_opinion_update");

/// Largest `debt - debt_start` the C computes: above, `ex * ex` overflows its `s32` (opinion.c:58-60).
const DEBT_GAP_MAX: i32 = 46_370;

/// Where the C is defined: `orientation` indexes a table of 3, and the debt gap is bounded. A gap above the bound is
/// brought to the bound itself. `turns_per_year != 0` is already true of every state.
fn domain(c: &mut Country) {
    c.orientation %= 3;
    if c.debt as i32 - c.debt_start as i32 > DEBT_GAP_MAX {
        c.debt_start = (c.debt as i32 - DEBT_GAP_MAX) as i16;
    }
}

fn target(b: &mut Bench, before: &State, electorate: u8) -> Outcome {
    b.case(
        TARGET,
        [electorate as u32, 0, 0],
        before,
        // SAFETY: valid `Country` in `domain`; `electorate < ELEC_COUNT`.
        |s| unsafe { ref_sim_opinion_target(s.country(), electorate) as u32 },
        // SAFETY: as above.
        |s| unsafe { sim_opinion_target(s.country(), electorate) as u32 },
    )
}

fn update(b: &mut Bench, before: &State) -> Outcome {
    b.case(
        UPDATE,
        [0; 3],
        before,
        |s| {
            // SAFETY: valid exclusive `Country` in `domain`, `turns_per_year != 0`.
            unsafe { ref_sim_opinion_update(s.country()) };
            0
        },
        |s| {
            // SAFETY: as above.
            unsafe { sim_opinion_update(s.country()) };
            0
        },
    )
}

fn all(b: &mut Bench, before: &State) -> Outcome {
    for electorate in 0..ELEC_COUNT {
        target(b, before, electorate)?;
    }
    update(b, before)
}

pub fn run(b: &mut Bench) -> Outcome {
    for before in &bound_states() {
        all(b, &before.restrict(domain))?;
    }
    let mut sw = Sweep(0x4567_89AB);
    // Around the threshold of the market penalty (30) and up to the largest gap, on a state of a game.
    let base = sw.game_state().restrict(domain);
    for (debt, debt_start) in [
        (29, 0),
        (30, 0),
        (31, 0),
        (59, 0),
        (i16::MAX, -13_602),
        (i16::MAX, -13_603),
        (13_602, i16::MIN),
        (i16::MIN, i16::MAX),
    ] {
        let before = base.restrict(|c| {
            c.debt = debt;
            c.debt_start = debt_start;
        });
        all(b, &before)?;
    }
    for _ in 0..RANDOM_CASES {
        let before = sw.game_state().restrict(domain);
        let electorate = sw.below(ELEC_COUNT as u32) as u8;
        target(b, &before, electorate)?;
        update(b, &before)?;
    }
    Ok(())
}
