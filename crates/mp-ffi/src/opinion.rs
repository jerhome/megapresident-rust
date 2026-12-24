//! Exports of `src/sim/opinion.c` (declared in `sim/sim.h`).

use mp_core::opinion;
use mp_core::sim_state::Country;

/// # Safety
/// `c` points to a valid `Country`; `turns_per_year != 0`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_opinion_target(c: *const Country, electorate: u8) -> i16 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/sim.h contract).
    opinion::sim_opinion_target(unsafe { &*c }, electorate)
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call; `turns_per_year != 0`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_opinion_update(c: *mut Country) {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/sim.h contract).
    opinion::sim_opinion_update(unsafe { &mut *c });
}
