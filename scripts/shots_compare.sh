#!/usr/bin/env bash
# Usage: shots_compare.sh DIR DEMO...
# For each demo N, captures SHOT_RUNS (default 3) times DIR/c_N.bin and DIR/hybrid_N.bin in BlastEm, SHOT_WAIT
# seconds (default 6) after start, then compares the PNGs pixel by pixel (compare -metric AE).
# The emulator runs in real time and an animated cursor makes captures of the SAME ROM differ by a few dozen
# pixels, so a difference is real only if NO hybrid capture equals ANY C capture. Prints one line per demo
# (with the smallest difference found); exit status 1 on a real difference or a failed capture.
set -euo pipefail
. "$(dirname "$0")/lib.sh"
DIR=$(realpath "$1"); shift
WAIT=${SHOT_WAIT:-6}; RUNS=${SHOT_RUNS:-3}
mkdir -p "$DIR/shots"
status=0
for n in "$@"; do
  ok=1
  for i in $(seq "$RUNS"); do
    for k in c hybrid; do
      # A capture can fail when the machine is loaded (window not found yet): retry twice.
      got=0
      for _ in 1 2 3; do
        if "$ROOT/scripts/run_rom.sh" "$DIR/${k}_$n.bin" "$DIR/shots/${k}_${n}_$i.png" "$WAIT" >/dev/null 2>&1; then got=1; break; fi
      done
      [ "$got" = 1 ] || ok=0
    done
  done
  [ "$ok" = 1 ] || { echo "demo $n : ECHEC de capture"; status=1; continue; }
  best=""
  for i in $(seq "$RUNS"); do
    for j in $(seq "$RUNS"); do
      ae=$(compare -metric AE "$DIR/shots/c_${n}_$i.png" "$DIR/shots/hybrid_${n}_$j.png" null: 2>&1 || true)
      ae=${ae%% *}
      if [ -z "$best" ] || [ "$ae" -lt "$best" ] 2>/dev/null; then best=$ae; fi
    done
  done
  if [ "$best" = "0" ]; then echo "demo $n : identique (une capture hybride égale une capture C, $RUNS x $RUNS)"
  else echo "demo $n : ECART réel, minimum $best px sur $RUNS x $RUNS captures (voir $DIR/shots)"; status=1; fi
done
exit $status
