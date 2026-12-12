#!/usr/bin/env bash
# Compiles callbacks.hip into callbacks.co, an offload bundle of code objects for gfx950 and gfx1250, with an image's
# hipcc. Usage: crates/zlocm-fft/hip/build.sh [IMAGE]
set -euo pipefail
image=${1:-${ZLOCM_IMAGE:?give a ROCm image as the argument or in ZLOCM_IMAGE}}
here=$(cd "$(dirname "$0")" && pwd)
docker run --rm --entrypoint bash -v "$here:/data" "$image" -c '
set -e
/opt/rocm/bin/hipcc -O3 --offload-arch=gfx950 --offload-arch=gfx1250 --genco -o /data/callbacks.co /data/callbacks.hip
chown '"$(id -u):$(id -g)"' /data/callbacks.co'
ls -l "$here/callbacks.co"
