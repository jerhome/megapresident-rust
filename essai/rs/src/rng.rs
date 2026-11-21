//! Translation of mega-president v4.1 src/sim/rng.c (xorshift32).

#[repr(C)]
pub struct Rng {
    pub state: u32,
}

/// # Safety
/// `r` points to a valid, exclusive `Rng`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rng_seed(r: *mut Rng, seed: u32) {
    // SAFETY: caller guarantees a valid exclusive pointer.
    let r = unsafe { &mut *r };
    // xorshift must never have a zero state.
    r.state = if seed != 0 { seed } else { 0x2545_F491 };
}

/// # Safety
/// `r` points to a valid, exclusive `Rng`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rng_next(r: *mut Rng) -> u32 {
    // SAFETY: caller guarantees a valid exclusive pointer.
    let r = unsafe { &mut *r };
    let mut x = r.state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    r.state = x;
    x
}

/// Uniform in [0, n); n > 0. 16x16->32 multiply, no division.
///
/// # Safety
/// `r` points to a valid, exclusive `Rng`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rng_below(r: *mut Rng, n: u16) -> u16 {
    // SAFETY: forwarded caller guarantee.
    let hi = (unsafe { rng_next(r) } >> 16) as u16;
    ((hi as u32 * n as u32) >> 16) as u16
}

/// Uniform in [lo, hi]; lo <= hi. Mirrors C int promotion then truncation.
///
/// # Safety
/// `r` points to a valid, exclusive `Rng`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rng_range(r: *mut Rng, lo: i16, hi: i16) -> i16 {
    let span = (hi as i32 - lo as i32 + 1) as u16;
    // SAFETY: forwarded caller guarantee.
    let b = unsafe { rng_below(r, span) } as i16;
    (lo as i32 + b as i32) as i16
}
