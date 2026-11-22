#!/usr/bin/env bash
# Usage: partie.sh REFDIR HOSTLIB.a TRANSLATED...
# Reference game on the PC (ADR 0004): tests/partie/{partie.c,main_pc.c} linked with (1) the 100 % C core of the
# extraction REFDIR, (2) the same core without the translated modules (src/sim/<name>.c) plus the host static lib
# of mp-ffi (whole archive). Both traces must be identical; prints the first differences otherwise.
set -euo pipefail
. "$(dirname "$0")/lib.sh"
REF=$(realpath "$1"); LIB=$(realpath "$2"); shift 2
OUT=$ROOT/out/partie
mkdir -p "$OUT"
cflags=(-std=c99 -Wall -Wextra -Werror -O1 -I"$REF/src" -I"$ROOT/tests/partie")
driver=("$ROOT/tests/partie/partie.c" "$ROOT/tests/partie/main_pc.c")
core=("$REF"/src/sim/*.c "$REF"/src/content/*.c)
hyb=()
for f in "${core[@]}"; do
  skip=0
  for m in "$@"; do [ "$f" = "$REF/src/sim/$m.c" ] && skip=1; done
  [ "$skip" = 1 ] || hyb+=("$f")
done
[ "${#hyb[@]}" -eq $((${#core[@]} - $#)) ] || { echo "partie: module translated absent de $REF/src/sim" >&2; exit 1; }
gcc "${cflags[@]}" -o "$OUT/c" "${driver[@]}" "${core[@]}"
gcc "${cflags[@]}" -o "$OUT/hybrid" "${driver[@]}" "${hyb[@]}" -Wl,--whole-archive "$LIB" -Wl,--no-whole-archive
"$OUT/c" >"$OUT/trace_c.txt"
"$OUT/hybrid" >"$OUT/trace_hybrid.txt"
if cmp -s "$OUT/trace_c.txt" "$OUT/trace_hybrid.txt"; then
  echo "partie: traces identiques ($(wc -l <"$OUT/trace_c.txt") lignes, $(grep -c ' turn ' "$OUT/trace_c.txt") tours)"
  tail -1 "$OUT/trace_c.txt"
else
  echo "partie: ECART entre la référence C et la version hybride" >&2
  n=$(diff "$OUT/trace_c.txt" "$OUT/trace_hybrid.txt" | sed -n '1s/^\([0-9]*\).*/\1/p') || true
  echo "premier écart, ligne $n de la trace :" >&2
  echo "  C     : $(sed -n "${n}p" "$OUT/trace_c.txt")" >&2
  echo "  hybride : $(sed -n "${n}p" "$OUT/trace_hybrid.txt")" >&2
  exit 1
fi
