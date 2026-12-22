; Indexed access to a local array (llvm/llvm-project#233572): without the patch, llc drops the index register and both
; functions access element 0. A sound llc keeps an indexed operand, e.g. (0,%a0,%d0), in each function.
target triple = "m68k-unknown-none-elf"
declare void @use(ptr)
define void @store_idx(i32 %i, i32 %v) {
  %a = alloca [5 x i32], align 2
  %p = getelementptr inbounds [5 x i32], ptr %a, i32 0, i32 %i
  store i32 %v, ptr %p, align 2
  call void @use(ptr %a)
  ret void
}
define i8 @load_idx(i32 %i) {
  %a = alloca [7 x i8], align 2
  call void @use(ptr %a)
  %p = getelementptr inbounds [7 x i8], ptr %a, i32 0, i32 %i
  %v = load i8, ptr %p, align 1
  ret i8 %v
}
