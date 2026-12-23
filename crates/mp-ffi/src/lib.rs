//! C exports of the Rust core, with the C names and signatures of the reference
//! (ADR 0003): no pointer is ever returned (LLVM returns it in a0, GCC reads d0).
#![cfg_attr(target_os = "none", no_std)]
#![allow(unsafe_code)]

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

// Layout of the shared structures, checked for the 68000 only (ADR 0003): generated from
// tools/layout/layout.toml by tools/layout/layout.py.
#[cfg(target_arch = "m68k")]
mod layout_check;

#[cfg(target_os = "none")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
