//! Differential test bench (ADR 0004): the C reference of each translated module (built by `build.rs` with
//! its symbols renamed `ref_*`) against its Rust version in `mp-core`, on the same inputs, with the whole state
//! compared field by field after every call.
//!
//! This crate is test-only (never linked into the ROM): it is the one place besides `mp-ffi` that calls C, so
//! it opts out of the workspace `unsafe_code` lint, with a `SAFETY:` comment per block.
//!
//! Adding a module: its `.c` and exported symbols go in `build.rs`, its bindings in [`refc`], its comparisons in
//! `tests/<module>.rs`, built from [`compare`] and [`Calls`].

#![allow(unsafe_code)]

use std::fmt::{Debug, Display};

pub mod refc;

/// First difference found: where, on which input, in which field, with both values.
#[derive(Debug)]
pub struct Mismatch {
    pub module: &'static str,
    pub function: &'static str,
    pub input: String,
    pub field: &'static str,
    pub c: String,
    pub rust: String,
}

impl Display for Mismatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "differential mismatch: module {}, function {}, input [{}], field {}: C = {}, Rust = {}",
            self.module, self.function, self.input, self.field, self.c, self.rust
        )
    }
}

/// Compares one field. `input` is only built on a mismatch.
pub fn compare<T: PartialEq + Debug>(
    module: &'static str,
    function: &'static str,
    input: impl FnOnce() -> String,
    field: &'static str,
    c: T,
    rust: T,
) -> Result<(), Mismatch> {
    if c == rust {
        return Ok(());
    }
    Err(Mismatch {
        module,
        function,
        input: input(),
        field,
        c: format!("{c:?}"),
        rust: format!("{rust:?}"),
    })
}

/// Counts the calls made by a test, to check that a sweep is as large as announced.
#[derive(Default, Debug)]
pub struct Calls(pub u64);

impl Calls {
    pub fn tick(&mut self) {
        self.0 += 1;
    }
}

/// Small deterministic generator for the sweeps, independent of the code under test (splitmix64).
pub struct Sweep(pub u64);

impl Sweep {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}
