//! Cases of `economy`. Defined for every state with `turns_per_year != 0`, which every state has.

use super::{Outcome, Sweep, bound_states};
use crate::{Bench, Func, RANDOM_CASES, State};
use mp_core::sim_state::Country;

sides! {
    sim_economy_update / ref_sim_economy_update(c: *mut Country);
}

const UPDATE: Func = Func::named("sim_economy_update");

fn update(b: &mut Bench, before: &State) -> Outcome {
    b.case(
        UPDATE,
        [0; 3],
        before,
        |s| {
            // SAFETY: valid exclusive `Country`, `turns_per_year != 0`.
            unsafe { ref_sim_economy_update(s.country()) };
            0
        },
        |s| {
            // SAFETY: as above.
            unsafe { sim_economy_update(s.country()) };
            0
        },
    )
}

pub fn run(b: &mut Bench) -> Outcome {
    for before in &bound_states() {
        update(b, before)?;
    }
    let mut sw = Sweep(0x5678_9ABC);
    for _ in 0..RANDOM_CASES {
        let before = sw.game_state();
        update(b, &before)?;
    }
    Ok(())
}
