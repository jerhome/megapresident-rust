//! Exports of `sim/effects.h`.

use mp_core::effects;
use mp_core::sim_state::{Country, Effect};

/// # Safety
/// `c` points to a valid `Country` not aliased during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_apply_effect(c: *mut Country, key: u8, value: i8) {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/effects.h contract).
    effects::sim_apply_effect(unsafe { &mut *c }, key, value);
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call; `effects` points to `count`
/// valid `Effect` values (it may be dangling or null only if `count` is 0).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_apply_effects(c: *mut Country, effects: *const Effect, count: u8) {
    let list: &[Effect] = if count == 0 {
        &[]
    } else {
        // SAFETY: the C caller passes a constant array of at least `count` `Effect`s (2 bytes,
        // align 1, no padding), which nobody writes during the call.
        unsafe { core::slice::from_raw_parts(effects, count as usize) }
    };
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/effects.h contract); the
    // effects array is const data, distinct from the country.
    mp_core::effects::sim_apply_effects(unsafe { &mut *c }, list);
}

#[unsafe(no_mangle)]
pub extern "C" fn sim_effect_elec(key: u8) -> u8 {
    effects::sim_effect_elec(key)
}

#[unsafe(no_mangle)]
pub extern "C" fn sim_effect_scale(key: u8) -> i16 {
    effects::sim_effect_scale(key)
}
