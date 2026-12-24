#!/usr/bin/env bash
# Usage: partie68k.sh REFDIR LIBMPCORE.a LIBMD TRANSLATED...
# Reference game on the 68000 (ADR 0004): builds two SGDK ROMs of tests/partie (100 % C core of REFDIR, and the
# same core without the translated modules + the Rust lib LIBMPCORE.a linked through LIBMD), runs both in BlastEm
# until the final screen (green backdrop), captures it and compares the two captures pixel by pixel.
# Final screen: global checksum of every game, number of turns. It is captured as soon as the backdrop is green;
# PARTIE_MAX (seconds, default 600) is the limit, far above the usual duration (a loaded machine is slower).
# PARTIE_BUILD_ONLY=c|hybrid|all: only builds the C ROM, the hybrid one, or both, and stops (cargo xtask pile, vitesse).
# PARTIE_OUT: output directory (default out/partie68k); PARTIE_FLAGS: more C flags (vitesse: -DPARTIE_CLOCK).
set -euo pipefail
. "$(dirname "$0")/lib.sh"
REF=$(realpath "$1"); LIB=$(realpath "$2"); LIBMD=$3; shift 3
OUT=${PARTIE_OUT:-$ROOT/out/partie68k}
MAX=${PARTIE_MAX:-600}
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
  [ -z "${PARTIE_FLAGS:-}" ] || args+=("EXTRA_FLAGS=$PARTIE_FLAGS")
  docker run --rm "${DOCKER_USER_ARGS[@]}" -e HOME=/tmp -v "$d":/src --entrypoint make "$SGDK_IMAGE" "${args[@]}" \
    >"$d/out/build.log" 2>&1 || { tail -30 "$d/out/build.log" >&2; exit 1; }
  cp "$d/out/rom.bin" "$OUT/$name.bin"
  rm -rf "$d/out/src" "$d/out/rom.out"
}
# Runs ROM until the backdrop is green, captures it to PNG and echoes the duration.
capture() {
  local t=$SECONDS
  # BlastEm renders the VDP green 0x88 as srgb(0,146,0): accept any pure green.
  "$ROOT/scripts/run_rom.sh" "$1" "$2" "$MAX" '^srgb\(0,(1[0-9][0-9]|2[0-9][0-9]),0\)$' >/dev/null || return 1
  echo $((SECONDS - t))
}

mkdir -p "$OUT"
if [ "${PARTIE_BUILD_ONLY:-}" = c ]; then stage c; build c; exit 0; fi
if [ "${PARTIE_BUILD_ONLY:-}" != hybrid ]; then stage c; fi
stage hybrid "$@"
cp "$LIB" "$OUT/hybrid/libmpcore.a"
if [ "${PARTIE_BUILD_ONLY:-}" != hybrid ]; then build c; fi
build hybrid "$LIBMD"
echo "partie68k: ROMs construites ($(( $(date +%s) - start )) s)"
[ -z "${PARTIE_BUILD_ONLY:-}" ] || exit 0
# Both at once: most of the time is spent waiting, and run_rom.sh gives each emulator its own display.
capture "$OUT/c.bin" "$OUT/c.png" >"$OUT/c.wait" & cpid=$!
capture "$OUT/hybrid.bin" "$OUT/hybrid.png" >"$OUT/hybrid.wait" & hpid=$!
ok=1
wait "$cpid" || { echo "partie68k: ROM C : écran final jamais atteint" >&2; ok=0; }
wait "$hpid" || { echo "partie68k: ROM hybride : écran final jamais atteint" >&2; ok=0; }
[ "$ok" = 1 ] || exit 1
wc_=$(cat "$OUT/c.wait"); wh_=$(cat "$OUT/hybrid.wait")
echo "partie68k: écran final atteint (C : ${wc_} s, hybride : ${wh_} s)"
ae=$(compare -metric AE "$OUT/c.png" "$OUT/hybrid.png" null: 2>&1 || true); ae=${ae%% *}
if [ "$ae" = "0" ]; then
  echo "partie68k: captures identiques (0 pixel de différence), $(( $(date +%s) - start )) s au total"
else
  echo "partie68k: ECART entre la ROM C et la ROM hybride : $ae pixels (voir $OUT/c.png et $OUT/hybrid.png)" >&2
  exit 1
fi
