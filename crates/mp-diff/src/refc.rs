//! Bindings to the C reference, symbols renamed `ref_*` by `build.rs`.

use mp_core::rng::Rng;

unsafe extern "C" {
    fn ref_rng_seed(r: *mut Rng, seed: u32);
    fn ref_rng_next(r: *mut Rng) -> u32;
    fn ref_rng_below(r: *mut Rng, n: u16) -> u16;
    fn ref_rng_range(r: *mut Rng, lo: i16, hi: i16) -> i16;
}

/// C reference of `rng.c`, on the same `#[repr(C)]` struct as the Rust version.
pub mod rng {
    use super::*;

    pub fn seed(r: &mut Rng, seed: u32) {
        // SAFETY: `r` is a valid exclusive reference to a `#[repr(C)]` `Rng`, the layout of `Rng` in rng.h.
        unsafe { ref_rng_seed(r, seed) }
    }

    pub fn next(r: &mut Rng) -> u32 {
        // SAFETY: as in `seed`.
        unsafe { ref_rng_next(r) }
    }

    pub fn below(r: &mut Rng, n: u16) -> u16 {
        // SAFETY: as in `seed`.
        unsafe { ref_rng_below(r, n) }
    }

    pub fn range(r: &mut Rng, lo: i16, hi: i16) -> i16 {
        // SAFETY: as in `seed`.
        unsafe { ref_rng_range(r, lo, hi) }
    }
}
