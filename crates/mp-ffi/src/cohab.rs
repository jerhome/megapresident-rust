//! Exports of `sim/cohab.h`.

use mp_core::cohab;
use mp_core::sim_state::Country;

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_cohabitation(c: *const Country) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/cohab.h contract).
    cohab::sim_cohabitation(unsafe { &*c })
}

#[unsafe(no_mangle)]
pub extern "C" fn sim_law_sovereign(law_id: u8) -> u8 {
    cohab::sim_law_sovereign(law_id)
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_cohab_camp(c: *const Country) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/cohab.h contract).
    cohab::sim_cohab_camp(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country`; during a cohabitation, `cohab_group < GRP_COUNT`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_cohab_next_law(c: *const Country) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/cohab.h contract).
    cohab::sim_cohab_next_law(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cohab_start(c: *mut Country) {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/cohab.h contract).
    cohab::cohab_start(unsafe { &mut *c });
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cohab_end(c: *mut Country) {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/cohab.h contract).
    cohab::cohab_end(unsafe { &mut *c });
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call; during a cohabitation,
/// `cohab_group < GRP_COUNT`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cohab_government_quarter(c: *mut Country) -> u8 {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/cohab.h contract).
    cohab::cohab_government_quarter(unsafe { &mut *c })
}
