#!/usr/bin/env bash
# Removes compiler_builtins from a Rust staticlib: its symbol aliases use BRA.L (68020+).
# The C side (SGDK libgcc, libmd) provides __divsi3, __mulsi3, memcpy...
set -euo pipefail
IN=$(realpath "$1"); OUT=$(realpath -m "$2")
cp "$IN" "$OUT"
docker run --rm -u "$(id -u):$(id -g)" -v "$(dirname "$OUT")":/w -w /w --entrypoint sh ghcr.io/stephane-d/sgdk:latest -c \
  "m68k-elf-ar t $(basename "$OUT") | grep '^compiler_builtins' | xargs -r m68k-elf-ar d $(basename "$OUT")"
