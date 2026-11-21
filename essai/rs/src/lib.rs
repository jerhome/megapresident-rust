//! Essai : vérifie l'appel croisé GCC (SGDK) <-> LLVM (rustc) sur 68000.
#![cfg_attr(not(test), no_std)]

pub mod rng;

use core::mem::{offset_of, size_of};

/// Mixed-width fields: exercises 68000 alignment (i32 aligned on 2 bytes).
#[repr(C)]
pub struct Mixed {
    pub a: u8,
    pub b: u32,
    pub c: s8,
    pub d: i16,
    pub e: [u8; 3],
    pub f: i32,
}
#[allow(non_camel_case_types)]
type s8 = i8;

#[unsafe(no_mangle)]
pub extern "C" fn essai_add(a: u16, b: u16) -> u32 {
    a as u32 + b as u32
}

#[unsafe(no_mangle)]
pub extern "C" fn essai_neg(a: i16, b: i8) -> i16 {
    a.wrapping_mul(b as i16) - 1
}

#[unsafe(no_mangle)]
pub extern "C" fn essai_div(a: i32, b: i32) -> i32 {
    // 32-bit division: the 68000 has no instruction for it, needs a libcall.
    if b == 0 { 0 } else { a / b + a % b }
}

#[unsafe(no_mangle)]
pub extern "C" fn essai_mul32(a: u32, b: u32) -> u32 {
    a.wrapping_mul(b)
}

/// # Safety
/// `m` points to a valid, exclusive `Mixed`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn essai_touch(m: *mut Mixed) -> *mut Mixed {
    // SAFETY: caller guarantees a valid exclusive pointer.
    let m = unsafe { &mut *m };
    m.a = m.a.wrapping_add(1);
    m.b = m.b.wrapping_mul(3);
    m.c = -m.c;
    m.d = m.d.wrapping_sub(1000);
    m.e[2] = m.e[0] ^ m.e[1];
    m.f = m.f.wrapping_neg();
    m
}

/// Layout as seen by Rust: size, then offsets of b..f.
#[unsafe(no_mangle)]
pub extern "C" fn essai_layout(i: u8) -> u16 {
    (match i {
        0 => size_of::<Mixed>(),
        1 => offset_of!(Mixed, b),
        2 => offset_of!(Mixed, c),
        3 => offset_of!(Mixed, d),
        4 => offset_of!(Mixed, e),
        5 => offset_of!(Mixed, f),
        _ => 0xFFFF,
    }) as u16
}


/// # Safety
/// `r` points to a valid, exclusive `Rng`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn essai_rng_next(r: *mut rng::Rng) -> u32 {
    // SAFETY: forwarded caller guarantee.
    unsafe { rng::rng_next(r) }
}

#[cfg(not(test))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
