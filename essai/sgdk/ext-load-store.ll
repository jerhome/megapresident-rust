; Miscompile of LLVM M68k (pinned llc a3d24e4a4eb6 and rustc's 23.1.6), found by the call bench on 2026-12-23:
; an extending load whose only use is a store becomes one wide memory-to-memory move, and the extension is lost.
;
;   llc -mtriple=m68k-unknown-none-elf -mcpu=M68000 -O2 ext-load-store.ll -o -
;
; Wrong: `move.l (%a0), (%a1)`. Right: the value read with `move.w`, extended in a register, then stored.
target triple = "m68k-unknown-none-elf"

define void @zext_u16_to_u32(ptr %from, ptr %to) {
  %v = load i16, ptr %from, align 2
  %wide = zext i16 %v to i32
  store i32 %wide, ptr %to, align 2
  ret void
}
