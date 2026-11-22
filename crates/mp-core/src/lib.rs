//! Simulation core of Mega Président, translated module by module from the C reference
//! (mega-president tag v4.1, `src/sim/`). Safe Rust only; the C ABI lives in `mp-ffi`.
#![no_std]
#![forbid(unsafe_code)]

pub mod effects;
pub mod regions;
pub mod rng;
pub mod sim_state;
