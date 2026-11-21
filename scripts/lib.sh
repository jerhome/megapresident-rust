# Shared settings for the scripts (sourced, not executed).
# ROOT: repository root. SGDK_IMAGE: pinned image (default read from the Makefile).
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
SGDK_IMAGE=${SGDK_IMAGE:-$(sed -n 's/^SGDK_IMAGE *?= *//p' "$ROOT/Makefile")}
BLASTEM=${BLASTEM:-$ROOT/../mega-president/tools/blastem64-0.6.2/blastem}
