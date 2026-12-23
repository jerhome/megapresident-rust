; Extending loads (ADR 0007, third bug): without m68k-extending-load.patch, llc selects a load of the wide size, which puts
; the narrow value in the wrong bytes (big-endian) and takes the others from the next bytes in memory. A sound llc reads
; the narrow size into a data register, then extends it.
; `cargo xtask llvm-m68k --check` reads the narrow size from the names: <extension>_<narrow>_<wide>[_<variant>].
target triple = "m68k-unknown-none-elf"
define void @zext_8_16(ptr %from, ptr %to) {
  %v = load i8, ptr %from, align 1
  %wide = zext i8 %v to i16
  store i16 %wide, ptr %to, align 2
  ret void
}
define void @zext_8_16_disp(ptr %from, ptr %to) {
  %p = getelementptr i8, ptr %from, i32 6
  %q = getelementptr i8, ptr %to, i32 8
  %v = load i8, ptr %p, align 1
  %wide = zext i8 %v to i16
  store i16 %wide, ptr %q, align 2
  ret void
}
define void @zext_8_16_index(ptr %from, ptr %to, i32 %i) {
  %p = getelementptr i8, ptr %from, i32 %i
  %q = getelementptr i8, ptr %to, i32 %i
  %v = load i8, ptr %p, align 1
  %wide = zext i8 %v to i16
  store i16 %wide, ptr %q, align 2
  ret void
}
define void @zext_8_16_volatile(ptr %from, ptr %to) {
  %v = load volatile i8, ptr %from, align 1
  %wide = zext i8 %v to i16
  store volatile i16 %wide, ptr %to, align 2
  ret void
}
define void @zext_8_32(ptr %from, ptr %to) {
  %v = load i8, ptr %from, align 1
  %wide = zext i8 %v to i32
  store i32 %wide, ptr %to, align 2
  ret void
}
define void @zext_8_32_disp(ptr %from, ptr %to) {
  %p = getelementptr i8, ptr %from, i32 6
  %q = getelementptr i8, ptr %to, i32 8
  %v = load i8, ptr %p, align 1
  %wide = zext i8 %v to i32
  store i32 %wide, ptr %q, align 2
  ret void
}
define void @zext_8_32_index(ptr %from, ptr %to, i32 %i) {
  %p = getelementptr i8, ptr %from, i32 %i
  %q = getelementptr i8, ptr %to, i32 %i
  %v = load i8, ptr %p, align 1
  %wide = zext i8 %v to i32
  store i32 %wide, ptr %q, align 2
  ret void
}
define void @zext_8_32_volatile(ptr %from, ptr %to) {
  %v = load volatile i8, ptr %from, align 1
  %wide = zext i8 %v to i32
  store volatile i32 %wide, ptr %to, align 2
  ret void
}
define void @zext_16_32(ptr %from, ptr %to) {
  %v = load i16, ptr %from, align 2
  %wide = zext i16 %v to i32
  store i32 %wide, ptr %to, align 2
  ret void
}
define void @zext_16_32_disp(ptr %from, ptr %to) {
  %p = getelementptr i8, ptr %from, i32 6
  %q = getelementptr i8, ptr %to, i32 8
  %v = load i16, ptr %p, align 2
  %wide = zext i16 %v to i32
  store i32 %wide, ptr %q, align 2
  ret void
}
define void @zext_16_32_index(ptr %from, ptr %to, i32 %i) {
  %p = getelementptr i8, ptr %from, i32 %i
  %q = getelementptr i8, ptr %to, i32 %i
  %v = load i16, ptr %p, align 2
  %wide = zext i16 %v to i32
  store i32 %wide, ptr %q, align 2
  ret void
}
define void @zext_16_32_volatile(ptr %from, ptr %to) {
  %v = load volatile i16, ptr %from, align 2
  %wide = zext i16 %v to i32
  store volatile i32 %wide, ptr %to, align 2
  ret void
}
define void @sext_8_16(ptr %from, ptr %to) {
  %v = load i8, ptr %from, align 1
  %wide = sext i8 %v to i16
  store i16 %wide, ptr %to, align 2
  ret void
}
define void @sext_8_16_disp(ptr %from, ptr %to) {
  %p = getelementptr i8, ptr %from, i32 6
  %q = getelementptr i8, ptr %to, i32 8
  %v = load i8, ptr %p, align 1
  %wide = sext i8 %v to i16
  store i16 %wide, ptr %q, align 2
  ret void
}
define void @sext_8_16_index(ptr %from, ptr %to, i32 %i) {
  %p = getelementptr i8, ptr %from, i32 %i
  %q = getelementptr i8, ptr %to, i32 %i
  %v = load i8, ptr %p, align 1
  %wide = sext i8 %v to i16
  store i16 %wide, ptr %q, align 2
  ret void
}
define void @sext_8_16_volatile(ptr %from, ptr %to) {
  %v = load volatile i8, ptr %from, align 1
  %wide = sext i8 %v to i16
  store volatile i16 %wide, ptr %to, align 2
  ret void
}
define void @sext_8_32(ptr %from, ptr %to) {
  %v = load i8, ptr %from, align 1
  %wide = sext i8 %v to i32
  store i32 %wide, ptr %to, align 2
  ret void
}
define void @sext_8_32_disp(ptr %from, ptr %to) {
  %p = getelementptr i8, ptr %from, i32 6
  %q = getelementptr i8, ptr %to, i32 8
  %v = load i8, ptr %p, align 1
  %wide = sext i8 %v to i32
  store i32 %wide, ptr %q, align 2
  ret void
}
define void @sext_8_32_index(ptr %from, ptr %to, i32 %i) {
  %p = getelementptr i8, ptr %from, i32 %i
  %q = getelementptr i8, ptr %to, i32 %i
  %v = load i8, ptr %p, align 1
  %wide = sext i8 %v to i32
  store i32 %wide, ptr %q, align 2
  ret void
}
define void @sext_8_32_volatile(ptr %from, ptr %to) {
  %v = load volatile i8, ptr %from, align 1
  %wide = sext i8 %v to i32
  store volatile i32 %wide, ptr %to, align 2
  ret void
}
define void @sext_16_32(ptr %from, ptr %to) {
  %v = load i16, ptr %from, align 2
  %wide = sext i16 %v to i32
  store i32 %wide, ptr %to, align 2
  ret void
}
define void @sext_16_32_disp(ptr %from, ptr %to) {
  %p = getelementptr i8, ptr %from, i32 6
  %q = getelementptr i8, ptr %to, i32 8
  %v = load i16, ptr %p, align 2
  %wide = sext i16 %v to i32
  store i32 %wide, ptr %q, align 2
  ret void
}
define void @sext_16_32_index(ptr %from, ptr %to, i32 %i) {
  %p = getelementptr i8, ptr %from, i32 %i
  %q = getelementptr i8, ptr %to, i32 %i
  %v = load i16, ptr %p, align 2
  %wide = sext i16 %v to i32
  store i32 %wide, ptr %q, align 2
  ret void
}
define void @sext_16_32_volatile(ptr %from, ptr %to) {
  %v = load volatile i16, ptr %from, align 2
  %wide = sext i16 %v to i32
  store volatile i32 %wide, ptr %to, align 2
  ret void
}

; The shift drops the extended bits: the load becomes any-extending. Volatile and aligned to the wide size, it was widened.
define i16 @anyext_8_16_volatile(ptr %from) {
  %v = load volatile i8, ptr %from, align 2
  %wide = zext i8 %v to i16
  %high = shl i16 %wide, 8
  ret i16 %high
}
define i32 @anyext_8_32_volatile(ptr %from) {
  %v = load volatile i8, ptr %from, align 4
  %wide = zext i8 %v to i32
  %high = shl i32 %wide, 24
  ret i32 %high
}
define i32 @anyext_16_32_volatile(ptr %from) {
  %v = load volatile i16, ptr %from, align 4
  %wide = zext i16 %v to i32
  %high = shl i32 %wide, 16
  ret i32 %high
}
