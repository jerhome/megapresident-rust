// Functions as GCC may compile them: only the low bits of d0 that carry the value are meaningful.
    .text
    .globl  bench_dirty_bool
bench_dirty_bool:
    move.w  6(%sp),%d0
    or.l    #0xFFFFFF00,%d0
    rts

    .globl  bench_dirty_u16
bench_dirty_u16:
    move.w  6(%sp),%d0
    or.l    #0xFFFF0000,%d0
    rts
