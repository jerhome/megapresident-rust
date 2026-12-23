//! Rust side of the call bench: same functions, same names, as `rom/src/c_side.c`. This file is the frontier
//! (`unsafe`, as in `mp-ffi`); the drawing code is safe.
#![cfg_attr(target_os = "none", no_std)]
#![allow(unsafe_code)]

mod c_api;
pub mod draw;
mod names;
mod values;

use c_api::AddrU16;
use core::cell::Cell;

/// Number of values written by `bench_values` (`main` adds the last one).
const N: usize = names::VALUES.len() - 1;

#[unsafe(no_mangle)]
pub extern "C" fn bench_draw() -> u16 {
    draw::draw()
}

#[unsafe(no_mangle)]
pub extern "C" fn bench_cells() {
    draw::cells();
}

/// # Safety
/// `out` points to `BENCH_VALUES - 1` aligned `u32`, used by nobody else during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bench_values(out: *mut u32) {
    // SAFETY: guaranteed by the caller; `Cell<u32>` has the layout of `u32`.
    let out = unsafe { &*out.cast::<[Cell<u32>; N]>() };
    values::note(out);
}

static TABLE: [u16; 5] = [0x4001, 0x4002, 0x4003, 0x4004, 0x4005];

/// `const u16 *bench_pointer(u16)` for C.
#[unsafe(no_mangle)]
pub extern "C" fn bench_pointer(i: u16) -> AddrU16 {
    (&raw const TABLE[i as usize % TABLE.len()]).addr() as AddrU16
}

extern "C" fn on_call(a: u16, b: i8, c: u32) -> u16 {
    a.wrapping_mul(3).wrapping_add_signed(b as i16) ^ (c >> 16) as u16
}

fn c_pointer_target(i: u16) -> u16 {
    // SAFETY: returns the address of an entry of a constant table, `i` below 5.
    unsafe { *(c_api::bench_c_pointer(i) as usize as *const u16) }
}

fn callback_result(n: u16) -> u16 {
    // SAFETY: the C calls `on_call` once, before returning.
    unsafe { c_api::bench_c_callback(on_call, n) }
}

fn dirty_bool(v: u16) -> bool {
    // SAFETY: integers only.
    unsafe { c_api::bench_dirty_bool(v) != 0 }
}

fn dirty_u16(v: u16) -> u16 {
    // SAFETY: integers only.
    unsafe { c_api::bench_dirty_u16(v) }
}

/// The driver stops the ROM here.
fn marker() {
    // SAFETY: empty function.
    unsafe { c_api::banc_marker() }
}

#[cfg(target_os = "none")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    // The driver counts the silence as a failure.
    loop {}
}
