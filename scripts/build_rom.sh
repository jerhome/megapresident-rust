#!/usr/bin/env bash
# Usage: build_rom.sh DIR OUT.bin [EXTRA_FLAGS] [LIBMD]
# Builds the SGDK ROM of the project tree DIR (a v4.1 extraction) in the pinned image, like the v4.1 Makefile
# (tools/sgdk_os.mk, -fstack-protector-strong). EXTRA_FLAGS: more compiler flags (e.g. -DMP_DEBUG_SCREEN=5).
# LIBMD: replaces the SGDK libmd link variable (paths as seen in the container, /src = DIR).
# Copies DIR/out/rom.bin to OUT.bin and DIR/out/symbol.txt to OUT.sym.
set -euo pipefail
. "$(dirname "$0")/lib.sh"
DIR=$(realpath "$1"); OUT=$(realpath -m "$2"); EXTRA=${3:-}; LIBMD=${4:-}
mkdir -p "$DIR/out" "$(dirname "$OUT")"
rm -rf "$DIR/out/src" "$DIR/out/rom.out" "$DIR/out/rom.bin"
printf '%s' "-fstack-protector-strong${EXTRA:+ $EXTRA}" >"$DIR/out/dbgflags.txt"
args=(-f /src/tools/sgdk_os.mk release EXTRA_FLAGS=@/src/out/dbgflags.txt)
[ -z "$LIBMD" ] || args+=("LIBMD=$LIBMD")
docker run --rm "${DOCKER_USER_ARGS[@]}" -e HOME=/tmp -v "$DIR":/src --entrypoint make "$SGDK_IMAGE" "${args[@]}" \
  >"$DIR/out/build.log" 2>&1 || { tail -30 "$DIR/out/build.log" >&2; exit 1; }
cp "$DIR/out/rom.bin" "$OUT"
cp "$DIR/out/symbol.txt" "${OUT%.bin}.sym"
rm -rf "$DIR/out/src" "$DIR/out/rom.out" "$DIR/out/rom.bin"
echo "$OUT"
