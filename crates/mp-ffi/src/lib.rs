//! C exports of the Rust core, with the C names and signatures of the reference
//! (ADR 0003): no pointer is ever returned (LLVM returns it in a0, GCC reads d0).
#![cfg_attr(target_os = "none", no_std)]
#![allow(unsafe_code)]

pub mod rng;

#[cfg(target_os = "none")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
