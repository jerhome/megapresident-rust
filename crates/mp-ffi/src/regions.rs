//! Exports of `sim/regions.h`.

use mp_core::regions::{self, RegionProfile};
use mp_core::sim_state::{Country, REG_COUNT};

/// Fixed profiles of the regions (`extern const RegionProfile region_profiles[REG_COUNT]`),
/// byte for byte the same data as the C table; read-only, so it stays in ROM.
// The copy is the price of mp-core being `forbid(unsafe_code)`: `no_mangle` is an unsafe attribute.
#[unsafe(no_mangle)]
#[allow(non_upper_case_globals)]
pub static region_profiles: [RegionProfile; REG_COUNT] = regions::REGION_PROFILES;

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_region_popularity(c: *const Country, region: u8) -> i16 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/regions.h contract).
    regions::sim_region_popularity(unsafe { &*c }, region)
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_region_gap_target(c: *const Country, region: u8) -> i16 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/regions.h contract).
    regions::sim_region_gap_target(unsafe { &*c }, region)
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_region_init(c: *mut Country) {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/regions.h contract).
    regions::sim_region_init(unsafe { &mut *c });
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call; `turns_per_year != 0`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_region_update(c: *mut Country) {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/regions.h contract).
    regions::sim_region_update(unsafe { &mut *c });
}
