#!/usr/bin/env bash
# Usage: test_hybrid.sh REFDIR HOSTLIB.a TRANSLATED...
# Runs the C tests of the v4.1 extraction REFDIR on the PC, with the translated modules (src/sim/<name>.c)
# removed from its SIM_SRC and replaced by the host static lib of mp-ffi (whole archive).
set -euo pipefail
REF=$(realpath "$1"); LIB=$(realpath "$2"); shift 2
cd "$REF"
db=$(make -pn test 2>/dev/null)
sim=$(printf '%s\n' "$db" | sed -n 's/^SIM_SRC := //p')
cflags=$(printf '%s\n' "$db" | sed -n 's/^HOST_CFLAGS := //p')
[ -n "$sim" ] && [ -n "$cflags" ] || { echo "SIM_SRC/HOST_CFLAGS introuvables dans le Makefile de $REF" >&2; exit 1; }
for m in "$@"; do
  case " $sim " in *" src/sim/$m.c "*) ;; *) echo "module $m absent de SIM_SRC" >&2; exit 1 ;; esac
  sim=" $sim "
  sim=${sim// src\/sim\/$m.c / }
done
rm -f out/host/tests
make -s test SIM_SRC="$sim" HOST_CFLAGS="$cflags -Wl,--whole-archive $LIB -Wl,--no-whole-archive"
