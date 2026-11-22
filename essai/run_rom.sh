#!/usr/bin/env bash
# Usage: run_rom.sh ROM PNG [seconds] — runs ROM in BlastEm on a private Xvfb, captures the window.
set -euo pipefail
ROM=$1; PNG=$2; WAIT=${3:-3}
BLASTEM=/workspace/other/mega-president/tools/blastem64-0.6.2/blastem
D=$((90 + RANDOM % 100))
Xvfb :$D -screen 0 640x480x24 >/dev/null 2>&1 & XPID=$!
trap 'kill -9 $BPID $XPID 2>/dev/null || true' EXIT
sleep 1
export DISPLAY=:$D SDL_VIDEODRIVER=x11 SDL_AUDIODRIVER=dummy
"$BLASTEM" -r E "$ROM" >/dev/null 2>&1 & BPID=$!
wid=""
for _ in $(seq 100); do wid=$(xwininfo -root -tree | awk '/BlastEm/ {print $1; exit}'); [ -n "$wid" ] && break; sleep 0.1; done
[ -n "$wid" ] || { echo "fenêtre BlastEm introuvable" >&2; exit 1; }
sleep "$WAIT"
xwd -id "$wid" -silent | convert xwd:- -filter point -resize 50% "$PNG"
echo "$PNG"
