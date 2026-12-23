#!/usr/bin/env bash
# Usage: run_rom.sh ROM PNG [seconds [REGEX]] — runs ROM in BlastEm on a private Xvfb, captures the window
# (320x240, the 640x480 window halved without smoothing). BLASTEM overrides the emulator path.
# With REGEX, looks at pixel 2,2 (backdrop) every 2 s and captures as soon as it matches; seconds is then the limit,
# and the status is 1 if it is reached (last screen left in PNG) or if the emulator dies.
set -euo pipefail
. "$(dirname "$0")/lib.sh"
ROM=$1; PNG=$2; WAIT=${3:-3}; REGEX=${4:-}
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
end=$((SECONDS + 60))  # A loaded machine may take more than 10 s to open the window.
while [ "$SECONDS" -lt "$end" ]; do
  # A failure here is not final: BlastEm may replace its window while the tree is read.
  wid=$(xwininfo -root -tree 2>/dev/null | awk '/BlastEm/ {print $1; exit}') || wid=""
  [ -n "$wid" ] && break
  kill -0 "$BPID" 2>/dev/null || { echo "BlastEm s'est arrêté au démarrage" >&2; exit 1; }
  sleep 0.1
done
[ -n "$wid" ] || { echo "fenêtre BlastEm introuvable" >&2; exit 1; }
shot() { xwd -id "$wid" -silent | convert xwd:- -filter point -resize 50% "$PNG"; }
if [ -z "$REGEX" ]; then
  sleep "$WAIT"
else
  end=$((SECONDS + WAIT))
  while sleep 2; do
    kill -0 "$BPID" 2>/dev/null || { echo "BlastEm s'est arrêté" >&2; exit 1; }
    shot; px=$(convert "$PNG" -format '%[pixel:p{2,2}]' info:)
    [[ "$px" =~ $REGEX ]] && break
    [ "$SECONDS" -lt "$end" ] || { echo "écran attendu non atteint après ${WAIT}s (pixel $px)" >&2; exit 1; }
  done
  sleep 1  # The capture that matched may have caught a half-drawn frame: take another one.
fi
shot
echo "$PNG"
