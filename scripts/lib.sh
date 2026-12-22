# Shared settings for the scripts (sourced, not executed).
# ROOT: repository root. SGDK_IMAGE: pinned image (default read from the Makefile).
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
SGDK_IMAGE=${SGDK_IMAGE:-$(sed -n 's/^SGDK_IMAGE *?= *//p' "$ROOT/Makefile")}
# SGDK_DOCKER_USER: "uid:gid" passed as docker run -u (default: the caller); set it empty to pass no -u
# (needed when the Docker daemon maps the caller to root inside the container, e.g. rootless Docker).
SGDK_DOCKER_USER=${SGDK_DOCKER_USER-$(id -u):$(id -g)}
DOCKER_USER_ARGS=(); [ -z "$SGDK_DOCKER_USER" ] || DOCKER_USER_ARGS=(-u "$SGDK_DOCKER_USER")
BLASTEM=${BLASTEM:-$ROOT/../mega-president/tools/blastem64-0.6.2/blastem}
