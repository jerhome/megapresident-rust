#!/usr/bin/env bash
# Usage: build_demos.sh OUTDIR REFDIR HYBRIDDIR LIBMD SCRIPT DEMO...
# Builds demo ROMs (v4.1 rom-demo mechanism: -DMP_DEBUG_SCREEN=N, -DMP_DEBUG_SCRIPT="...") for each demo:
# OUTDIR/c_N.bin (from REFDIR) and OUTDIR/hybrid_N.bin (from HYBRIDDIR, linked with LIBMD).
set -euo pipefail
. "$(dirname "$0")/lib.sh"
OUTDIR=$1; REF=$2; HYB=$3; LIBMD=$4; SCRIPT=$5; shift 5
mkdir -p "$OUTDIR"
for n in "$@"; do
  flags="-DMP_DEBUG_SCREEN=$n"
  [ -z "$SCRIPT" ] || flags="$flags -DMP_DEBUG_SCRIPT=\"\\\"$SCRIPT\\\"\""
  "$ROOT/scripts/build_rom.sh" "$REF" "$OUTDIR/c_$n.bin" "$flags" >/dev/null
  "$ROOT/scripts/build_rom.sh" "$HYB" "$OUTDIR/hybrid_$n.bin" "$flags" "$LIBMD" >/dev/null
  echo "demo $n : ok"
done
