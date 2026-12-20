#!/usr/bin/env bash
# Usage: scan68k.sh LIB.a
# Disassembles a static lib or ELF with the SGDK objdump (-m68000) and runs tools/scan68k on the listing: long
# branches (68020+), undecodable words, flags clobbered by a MOVE between a flag setter and its reader (LLVM #152816).
# Exit status 1 if anything is found. Replaces scan_long_branches.sh.
set -euo pipefail
. "$(dirname "$0")/lib.sh"
LIB=$(realpath "$1")
cd "$ROOT"
docker run --rm -v "$(dirname "$LIB")":/w -w /w --entrypoint sh "$SGDK_IMAGE" -c \
  "m68k-elf-objdump -d -m68000 $(basename "$LIB")" \
  | cargo run -q --release -p scan68k
