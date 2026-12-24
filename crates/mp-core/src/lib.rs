//! Simulation core of Mega Président, translated module by module from the C reference
//! (mega-president tag v4.1, `src/sim/`). Safe Rust only; the C ABI lives in `mp-ffi`.
#![no_std]
#![forbid(unsafe_code)]

pub mod actions;
pub mod budget;
pub mod cohab;
pub mod economy;
pub mod effects;
pub mod election;
pub mod events;
pub mod institutions;
pub mod laws;
pub mod opinion;
pub mod parliament;
pub mod regions;
pub mod rng;
pub mod senate;
pub mod sim;
pub mod sim_state;

#[cfg(test)]
mod test_util;
