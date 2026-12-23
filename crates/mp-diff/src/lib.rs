//! Differential test bench (ADR 0004): the C reference of each translated module (built by `build.rs` with
//! its symbols renamed `ref_*`) against its Rust version in `mp-core`, on the same inputs, with the whole state
//! compared field by field after every call.
//!
//! This crate is test-only (never linked into the ROM): it is the one place besides `mp-ffi` that calls C, so
//! it opts out of the workspace `unsafe_code` lint, with a `SAFETY:` comment per block.
//!
//! # Adding a module (opinion, economy, parliament, senate...)
//!
//! 1. `build.rs`: add the exported symbols of its `.c` to `RENAMED` (all the C files are already compiled). A
//!    symbol left out keeps its C name and cannot be bound here.
//! 2. [`refc`]: a submodule with one safe wrapper per `ref_*` function.
//! 3. `tests/<module>.rs` (model: `tests/regions.rs`): bounds of every argument, then at least 1 000 000 calls,
//!    checked with [`Calls::require`]. States come from [`gen::Gen`], a whole `Country` is compared with
//!    [`country::compare_country`] after every call, other values with [`compare`].
//! 4. Restrict the inputs to where the C is defined, and write those limits at the top of the test file:
//!    `turns_per_year != 0` (every state of [`gen::Gen`] has it), no signed overflow, no index outside a table.
//!    [`gen::Gen::realistic`] keeps every index field in range; [`gen::Gen::wild`] and [`gen::Gen::edge`] do not
//!    (`orientation`, `pm`, `difficulty`, `theme`, `n_pending`, `pending[].law`...): bring the fields that the
//!    module uses as indices back into range after generation.
//! 5. A new field of `Country` breaks the build of [`country`] and [`gen`] until it is listed.
//! 6. Counter-proof: copy `out/ref`, change one line of the C module, run
//!    `MP_REF_DIR=<copy> cargo test --release -p mp-diff`: it must fail and name the function.

#![allow(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt::{Debug, Display};

pub mod country;
pub mod r#gen;
pub mod refc;

/// First difference found: where, on which input, in which field, with both values.
#[derive(Debug)]
pub struct Mismatch {
    pub module: &'static str,
    pub function: &'static str,
    pub input: String,
    pub field: String,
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
    field: &str,
    c: T,
    rust: T,
) -> Result<(), Box<Mismatch>> {
    if c == rust {
        return Ok(());
    }
    Err(Box::new(Mismatch {
        module,
        function,
        input: input(),
        field: field.to_string(),
        c: format!("{c:?}"),
        rust: format!("{rust:?}"),
    }))
}

/// Stops the test on the first difference, with its readable form.
#[track_caller]
pub fn check(r: Result<(), Box<Mismatch>>) {
    if let Err(m) = r {
        panic!("{m}");
    }
}

/// Counts the calls made to each function, to check that a sweep is as large as announced.
#[derive(Default, Debug)]
pub struct Calls(BTreeMap<&'static str, u64>);

impl Calls {
    pub fn tick(&mut self, function: &'static str) {
        *self.0.entry(function).or_default() += 1;
    }

    pub fn total(&self) -> u64 {
        self.0.values().sum()
    }

    /// Prints the counts (`--nocapture`), then fails if a listed function has fewer than `each` calls or if
    /// there are fewer than `total` calls in all.
    #[track_caller]
    pub fn require(&self, title: &str, functions: &[&str], each: u64, total: u64) {
        println!("{title}: {} calls {:?}", self.total(), self.0);
        for f in functions {
            let n = self.0.get(f).copied().unwrap_or(0);
            assert!(n >= each, "{title}: {f} called {n} times, {each} expected");
        }
        assert!(self.total() >= total, "{title}: {total} calls expected");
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
