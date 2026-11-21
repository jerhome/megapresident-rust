#!/usr/bin/env bash
# Lists code that a plain 68000 cannot run, in a static lib or ELF:
# 68020+ long branches (opcode 0x6xFF) and anything objdump -m68000 cannot decode (.short/.word).
set -euo pipefail
LIB=$(realpath "$1")
docker run --rm -v "$(dirname "$LIB")":/w -w /w --entrypoint sh ghcr.io/stephane-d/sgdk:latest -c \
  "m68k-elf-objdump -d -m68000 $(basename "$LIB") 2>/dev/null" \
  | awk '/^[0-9a-f]+ <.*>:$/ {fn=$2}
         /^ *[0-9a-f]+:\t6[0-9a-f]ff / || /\t\.(short|word|long)\t/ {print fn, $0}'
