#!/usr/bin/env bash
# Usage: core68k.sh OUT.a [LLC] [PACKAGE]
# Builds PACKAGE (default mp-ffi; mp-bench68k for the 68000 bench; with core, build-std) for the plain 68000 into OUT.a.
#  - LLC set (path of an up-to-date llc, M68k, with the fix of LLVM #152816): rustc stops after the fat-LTO input
#    (-C save-temps keeps the merged module "lto.after-restriction.bc"), opt runs the same LTO pipeline rustc would
#    (lto<O2>; the functions carry optsize), the given llc makes the object. With rustc's own llc (23.1.6) this chain
#    gives a byte-identical object (measured 2026-12-20, 6 528 bytes). The object holds only code reachable from the
#    exports: no compiler_builtins, no unused core, so strip_builtins is not needed.
#  - LLC empty: rustc alone (rustc's LLVM, with the CCR bug), then strip_builtins. Kept for the counter-proof.
# The llc must come with a file LLVM_COMMIT (next to it) equal to tools/llvm-commit (ADR 0007, decision 1); opt and
# llvm-ar (from the rustup llvm-tools component) must exist. Any mismatch is an error.
# Then the 68000 scanner (long branches, CCR clobbered between a flag setter and its reader) must pass.
set -euo pipefail
. "$(dirname "$0")/lib.sh"
OUT=$(realpath -m "${1:?OUT.a}")
LLC=${2:-}
PKG=${3:-mp-ffi}
TARGET=m68k-unknown-none-elf
cd "$ROOT"
mkdir -p "$(dirname "$OUT")"
if [ -z "$LLC" ]; then
  cargo build --release -p $PKG --target $TARGET -Zbuild-std=core
  scripts/strip_builtins.sh target/$TARGET/release/lib${PKG//-/_}.a "$OUT"
else
  [ -x "$LLC" ] || { echo "core68k: llc not found or not executable: $LLC" >&2; exit 1; }
  WANT=$(tr -d '[:space:]' < tools/llvm-commit)
  HAVE=$({ tr -d '[:space:]' < "$(dirname "$LLC")/LLVM_COMMIT"; } 2>/dev/null || true)
  [ -n "$HAVE" ] || { echo "core68k: no LLVM_COMMIT next to $LLC (expected $WANT, tools/llvm-commit)" >&2; exit 1; }
  [ "$HAVE" = "$WANT" ] || { echo "core68k: llc is LLVM $HAVE, tools/llvm-commit pins $WANT" >&2; exit 1; }
  BIN=$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin
  for t in opt llvm-ar; do
    [ -x "$BIN/$t" ] || { echo "core68k: missing $t in $BIN (rustup component add llvm-tools)" >&2; exit 1; }
  done
  TD=target/core68k
  REL=$TD/$TARGET/release
  # Deterministic input: drop the previous save-temps and force rustc to run again, then require exactly one .bc.
  find "$REL" -name '*lto.after-restriction.bc' -delete 2>/dev/null || true
  cargo clean -q -p $PKG --release --target $TARGET --target-dir $TD 2>/dev/null || true
  cargo rustc --release -p $PKG --target $TARGET -Zbuild-std=core --target-dir $TD --crate-type=staticlib \
    -- -C save-temps
  # No mapfile: the bash of macOS is 3.2.
  BCS=(); while IFS= read -r f; do BCS+=("$f"); done < <(find "$REL" -name '*lto.after-restriction.bc')
  [ "${#BCS[@]}" -eq 1 ] || { echo "core68k: expected exactly one lto.after-restriction.bc under $REL, found ${#BCS[@]}: ${BCS[*]:-none}" >&2; exit 1; }
  W=$TD/llc; mkdir -p $W
  "$BIN/opt" -passes='lto<O2>' "${BCS[0]}" -o $W/lto.bc
  # Same code and relocation models as .cargo/config.toml (code-model=medium; no PIC for a bare-metal ROM).
  "$LLC" -mtriple=$TARGET -mcpu=M68000 -O2 -code-model=medium -relocation-model=static -filetype=obj \
    -function-sections -data-sections $W/lto.bc -o $W/mpcore.o
  echo "core68k: llc $("$LLC" --version | sed -n 's/^ *LLVM version //p;2q' | head -1)  $HAVE"
  rm -f "$OUT"; "$BIN/llvm-ar" rcs "$OUT" $W/mpcore.o
fi
scripts/scan68k.sh "$OUT"
