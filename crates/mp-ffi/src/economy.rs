//! Export of `src/sim/economy.c` (declared in `sim/sim.h`).

use mp_core::economy;
use mp_core::sim_state::Country;

/// # Safety
/// `c` points to a valid `Country` not aliased during the call; `turns_per_year != 0`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_economy_update(c: *mut Country) {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/sim.h contract).
    economy::sim_economy_update(unsafe { &mut *c });
}
