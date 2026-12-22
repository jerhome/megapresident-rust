#!/usr/bin/env bash
# Usage: strip_builtins.sh IN.a OUT.a
# 1. Removes compiler_builtins from a Rust staticlib: its symbol aliases use BRA.L (68020+). The C side (SGDK
#    libgcc, libmd) provides __divsi3, __mulsi3, memcpy...
# 2. Garbage-collects the archive (ld -r --gc-sections). Roots = the exported C symbols: global code and data
#    (T, R, D, B) that are not Rust-mangled, e.g. the exported `region_profiles` table. build-std ships the whole
#    of `core` in one object, whose unused functions contain BRA.L; only code reachable from the exports stays
#    (and gets scanned).
set -euo pipefail
. "$(dirname "$0")/lib.sh"
IN=$(realpath "$1"); OUT=$(realpath -m "$2")
mkdir -p "$(dirname "$OUT")"
cp "$IN" "$OUT"
docker run --rm "${DOCKER_USER_ARGS[@]}" -v "$(dirname "$OUT")":/w -w /w --entrypoint sh "$SGDK_IMAGE" -c '
  a=$1; t=$(mktemp -d)
  m68k-elf-ar t "$a" | grep "^compiler_builtins" | xargs -r m68k-elf-ar d "$a"
  roots=$(m68k-elf-nm --defined-only -g "$a" 2>/dev/null | awk "(\$2==\"T\" || \$2==\"R\" || \$2==\"D\" || \$2==\"B\") && \$3 !~ /^_R/ {print \"-u \" \$3}")
  m68k-elf-ld -r --gc-sections $roots -o "$t/gc.o" --whole-archive "$a"
  rm -f "$a"; m68k-elf-ar rcs "$a" "$t/gc.o"
' sh "$(basename "$OUT")"
