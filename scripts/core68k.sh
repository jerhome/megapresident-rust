#!/usr/bin/env bash
# Usage: core68k.sh OUT.a [LLC]
# Builds mp-ffi (with core, build-std) for the plain 68000 into OUT.a.
#  - LLC set (path of an up-to-date llc, M68k, with the fix of LLVM #152816): rustc stops after the fat-LTO input
#    (-C save-temps keeps the merged module "lto.after-restriction.bc"), opt runs the same LTO pipeline rustc would
#    (lto<O2>; the functions carry optsize), the given llc makes the object. With rustc's own llc (23.1.6) this chain
#    gives a byte-identical object (measured 2026-12-20, 6 528 bytes). The object holds only code reachable from the
#    exports: no compiler_builtins, no unused core, so strip_builtins is not needed.
#  - LLC empty: rustc alone (rustc's LLVM, with the CCR bug), then strip_builtins. Kept for the counter-proof.
# Then the 68000 scanner (long branches, CCR clobbered between a flag setter and its reader) must pass.
set -euo pipefail
. "$(dirname "$0")/lib.sh"
OUT=$(realpath -m "${1:?OUT.a}")
LLC=${2:-}
TARGET=m68k-unknown-none-elf
cd "$ROOT"
mkdir -p "$(dirname "$OUT")"
if [ -z "$LLC" ]; then
  cargo build --release -p mp-ffi --target $TARGET -Zbuild-std=core
  scripts/strip_builtins.sh target/$TARGET/release/libmp_ffi.a "$OUT"
else
  [ -x "$LLC" ] || { echo "core68k: llc not executable: $LLC" >&2; exit 1; }
  BIN=$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin
  [ -x "$BIN/opt" ] || { echo "core68k: missing opt (rustup component add llvm-tools)" >&2; exit 1; }
  TD=target/core68k
  cargo rustc --release -p mp-ffi --target $TARGET -Zbuild-std=core --target-dir $TD --crate-type=staticlib \
    -- -C save-temps
  BC=$(ls -t $TD/$TARGET/release/build/mp-ffi/*/out/*lto.after-restriction.bc | head -1)
  W=$TD/llc; mkdir -p $W
  "$BIN/opt" -passes='lto<O2>' "$BC" -o $W/lto.bc
  "$LLC" -mtriple=$TARGET -mcpu=M68000 -O2 -filetype=obj -function-sections -data-sections \
    $W/lto.bc -o $W/mpcore.o
  echo "core68k: llc $("$LLC" --version | sed -n 's/^ *LLVM version //p;2q' | head -1)  $(cat "$(dirname "$LLC")/LLVM_COMMIT" 2>/dev/null || true)"
  rm -f "$OUT"; "$BIN/llvm-ar" rcs "$OUT" $W/mpcore.o
fi
scripts/scan68k.sh "$OUT"
