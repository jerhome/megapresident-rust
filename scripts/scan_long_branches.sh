#!/usr/bin/env bash
# Usage: scan_long_branches.sh LIB.a
# Lists code that a plain 68000 cannot run, in a static lib or ELF: 68020+ long branches (opcode 0x6xFF) and
# anything objdump -m68000 cannot decode (.short/.word). Exit status 1 if anything is found.
set -euo pipefail
. "$(dirname "$0")/lib.sh"
LIB=$(realpath "$1")
found=$(docker run --rm -v "$(dirname "$LIB")":/w -w /w --entrypoint sh "$SGDK_IMAGE" -c \
  "m68k-elf-objdump -d -m68000 $(basename "$LIB") 2>/dev/null" \
  | awk '/^[0-9a-f]+ <.*>:$/ {fn=$2}
         /^ *[0-9a-f]+:\t6[0-9a-f]ff / || /\t\.(short|word|long)\t/ {print fn, $0}')
if [ -n "$found" ]; then
  printf '%s\n' "$found"
  echo "scan_long_branches: $LIB contains code a 68000 cannot run" >&2
  exit 1
fi
echo "scan_long_branches: $(basename "$LIB") clean"
