#!/usr/bin/env bash
# Usage: run_rom.sh ROM PNG [seconds] — runs ROM in BlastEm on a private Xvfb, captures the window
# (320x240, the 640x480 window halved without smoothing). BLASTEM overrides the emulator path.
set -euo pipefail
. "$(dirname "$0")/lib.sh"
ROM=$1; PNG=$2; WAIT=${3:-3}
[ -x "$BLASTEM" ] || { echo "BlastEm introuvable : $BLASTEM" >&2; exit 1; }
mkdir -p "$(dirname "$PNG")"
XPID=""; BPID=""
# Xvfb picks a free display itself (-displayfd) so parallel runs cannot collide.
DFILE=$(mktemp)
cleanup() {
  # SIGTERM is not enough for BlastEm once its display is gone: finish with SIGKILL.
  kill $BPID $XPID 2>/dev/null || true; sleep 0.3
  kill -9 $BPID $XPID 2>/dev/null || true
  rm -f "$DFILE"
}
trap cleanup EXIT
Xvfb -displayfd 3 -screen 0 640x480x24 3>"$DFILE" >/dev/null 2>&1 & XPID=$!
D=""
for _ in $(seq 100); do D=$(tr -d '\n' <"$DFILE"); [ -n "$D" ] && break; sleep 0.1; done
[ -n "$D" ] || { echo "Xvfb n'a pas démarré" >&2; exit 1; }
export DISPLAY=:$D SDL_VIDEODRIVER=x11 SDL_AUDIODRIVER=dummy
"$BLASTEM" -r E "$ROM" >/dev/null 2>&1 & BPID=$!
wid=""
for _ in $(seq 100); do
  wid=$(xwininfo -root -tree | awk '/BlastEm/ {print $1; exit}')
  [ -n "$wid" ] && break
  sleep 0.1
done
[ -n "$wid" ] || { echo "fenêtre BlastEm introuvable" >&2; exit 1; }
sleep "$WAIT"
xwd -id "$wid" -silent | convert xwd:- -filter point -resize 50% "$PNG"
echo "$PNG"
