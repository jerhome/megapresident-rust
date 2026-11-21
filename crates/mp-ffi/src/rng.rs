//! Exports of `sim/rng.h`.

use mp_core::rng::Rng;

/// # Safety
/// `r` points to a valid `Rng` not aliased during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rng_seed(r: *mut Rng, seed: u32) {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/rng.h contract).
    unsafe { &mut *r }.seed(seed);
}

/// # Safety
/// `r` points to a valid `Rng` not aliased during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rng_next(r: *mut Rng) -> u32 {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/rng.h contract).
    unsafe { &mut *r }.next_u32()
}

/// # Safety
/// `r` points to a valid `Rng` not aliased during the call; `n > 0`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rng_below(r: *mut Rng, n: u16) -> u16 {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/rng.h contract).
    unsafe { &mut *r }.below(n)
}

/// # Safety
/// `r` points to a valid `Rng` not aliased during the call; `lo <= hi`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rng_range(r: *mut Rng, lo: i16, hi: i16) -> i16 {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/rng.h contract).
    unsafe { &mut *r }.range(lo, hi)
}
