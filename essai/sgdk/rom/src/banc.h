// SGDK call bench (trial, step A): what both sides define, and what main.c gives them.
#ifndef BANC_H
#define BANC_H

#include <genesis.h>

#define BENCH_VALUES 27   // VALUES of banc/src/names.rs, checked by the driver

// Defined by c_side.c or by banc (Rust).
u16 bench_draw(void);
void bench_cells(void);
void bench_values(u32 *out);
const u16 *bench_pointer(u16 i);

// Defined by main.c and dirty.s.
const u16 *bench_c_pointer(u16 i);
u16 bench_c_callback(u16 (*callback)(u16, s8, u32), u16 n);
u8 bench_dirty_bool(u16 v);
u16 bench_dirty_u16(u16 v);
void banc_marker(void);

#endif
