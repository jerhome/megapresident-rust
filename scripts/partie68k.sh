#!/usr/bin/env bash
# Usage: partie68k.sh REFDIR LIBMPCORE.a LIBMD TRANSLATED...
# Reference game on the 68000 (ADR 0004): builds two SGDK ROMs of tests/partie (100 % C core of REFDIR, and the
# same core without the translated modules + the Rust lib LIBMPCORE.a linked through LIBMD), runs both in BlastEm
# until the final screen (green backdrop), captures it and compares the two captures pixel by pixel.
# Final screen: global checksum of every game, number of turns. Captures retry with longer waits while the
# backdrop is not green; PARTIE_WAIT (seconds, default 60) is the first wait, PARTIE_TRIES (default 5) the number
# of attempts, each wait 1.6 times longer than the previous one.
# PARTIE_BUILD_ONLY=c|all: only builds the C ROM, or both, and stops (cargo xtask pile).
set -euo pipefail
. "$(dirname "$0")/lib.sh"
REF=$(realpath "$1"); LIB=$(realpath "$2"); LIBMD=$3; shift 3
OUT=$ROOT/out/partie68k
WAIT=${PARTIE_WAIT:-60}; TRIES=${PARTIE_TRIES:-5}
start=$(date +%s)

stage() {  # stage NAME [translated modules to leave out]
  local name=$1; shift
  local d=$OUT/$name
  rm -rf "$d"; mkdir -p "$d/src" "$d/out"
  cp -r "$REF/src/sim" "$REF/src/content" "$d/src/"
  for m in "$@"; do rm -f "$d/src/sim/$m.c"; done
  cp "$ROOT/tests/partie/partie.c" "$ROOT/tests/partie/partie.h" "$d/src/"
  cp "$ROOT/tests/partie/rom/main.c" "$d/src/main.c"
}
build() {  # build NAME [LIBMD]
  local name=$1 d=$OUT/$1; shift
  rm -rf "$d/out/src" "$d/out/rom.out" "$d/out/rom.bin"
  local args=(-f /sgdk/makefile.gen release)
  [ -z "${1:-}" ] || args+=("LIBMD=$1")
  docker run --rm "${DOCKER_USER_ARGS[@]}" -e HOME=/tmp -v "$d":/src --entrypoint make "$SGDK_IMAGE" "${args[@]}" \
    >"$d/out/build.log" 2>&1 || { tail -30 "$d/out/build.log" >&2; exit 1; }
  cp "$d/out/rom.bin" "$OUT/$name.bin"
  rm -rf "$d/out/src" "$d/out/rom.out"
}
# Captures ROM to PNG until the backdrop (pixel 2,2) is green; echoes the wait that worked.
capture() {
  local rom=$1 png=$2 w=$WAIT t px
  for t in $(seq "$TRIES"); do
    if "$ROOT/scripts/run_rom.sh" "$rom" "$png" "$w" >/dev/null 2>&1; then
      px=$(convert "$png" -format '%[pixel:p{2,2}]' info: 2>/dev/null || true)
      # BlastEm renders the VDP green 0x88 as srgb(0,146,0): accept any pure green.
      if [[ "$px" =~ ^srgb\(0,(1[0-9][0-9]|2[0-9][0-9]),0\)$ ]]; then echo "$w"; return 0; fi
      echo "  $(basename "$rom"): écran final non atteint après ${w}s (pixel $px)" >&2
    else
      echo "  $(basename "$rom"): capture échouée (${w}s)" >&2
    fi
    w=$((w * 16 / 10))
  done
  return 1
}

mkdir -p "$OUT"
if [ "${PARTIE_BUILD_ONLY:-}" = c ]; then stage c; build c; exit 0; fi
stage c
stage hybrid "$@"
cp "$LIB" "$OUT/hybrid/libmpcore.a"
build c
build hybrid "$LIBMD"
echo "partie68k: ROMs construites ($(( $(date +%s) - start )) s)"
[ -z "${PARTIE_BUILD_ONLY:-}" ] || exit 0
wc_=$(capture "$OUT/c.bin" "$OUT/c.png") || { echo "partie68k: ROM C : écran final jamais atteint" >&2; exit 1; }
wh_=$(capture "$OUT/hybrid.bin" "$OUT/hybrid.png") || { echo "partie68k: ROM hybride : écran final jamais atteint" >&2; exit 1; }
echo "partie68k: écran final atteint (C : ${wc_} s, hybride : ${wh_} s)"
ae=$(compare -metric AE "$OUT/c.png" "$OUT/hybrid.png" null: 2>&1 || true); ae=${ae%% *}
if [ "$ae" = "0" ]; then
  echo "partie68k: captures identiques (0 pixel de différence), $(( $(date +%s) - start )) s au total"
else
  echo "partie68k: ECART entre la ROM C et la ROM hybride : $ae pixels (voir $OUT/c.png et $OUT/hybrid.png)" >&2
  exit 1
fi
