//! C functions of the bench called from Rust (`rom/src/main.c`, `rom/src/dirty.s`), checked like `sgdk-sys::ffi`.

/// Address returned by a C function whose type is `const u16 *`: declared `u32`, so that it is read in `d0`.
pub type AddrU16 = u32;

unsafe extern "C" {
    pub fn bench_c_pointer(i: u16) -> AddrU16;
    pub fn bench_c_callback(callback: extern "C" fn(u16, i8, u32) -> u16, n: u16) -> u16;
    pub fn bench_dirty_bool(v: u16) -> u8;
    pub fn bench_dirty_u16(v: u16) -> u16;
    pub fn banc_marker();
}
