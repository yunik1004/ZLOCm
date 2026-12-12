#!/usr/bin/env bash
# Regenerates the rocRAND reference vectors in this directory: builds hipstub.c
# (HIP runtime stub) and gen.cpp inside a ROCm 7.2.4 image, then runs gen.cpp
# against the image's real librocrand host generators (CPU only, no GPU) with
# the stub LD_PRELOADed. Usage: gen.sh <rocm-7.2.4-image>
set -euo pipefail
img=${1:?usage: gen.sh IMAGE}
dir=$(cd "$(dirname "$0")" && pwd)
docker run --rm --user "$(id -u):$(id -g)" -v "$dir":/work -w /work --entrypoint bash "$img" -c '
set -euo pipefail
cd /work
b=$(mktemp -d)
/opt/rocm/bin/amdclang -O1 -fPIC -shared -D__HIP_PLATFORM_AMD__ -I/opt/rocm/include \
  -Wl,--version-script=hipstub.map hipstub.c -o "$b/libhipstub.so"
/opt/rocm/bin/amdclang++ -std=c++17 -O1 -D__HIP_PLATFORM_AMD__ -I/opt/rocm/include gen.cpp \
  -L/opt/rocm/lib -lrocrand -Wl,-rpath,/opt/rocm/lib -o "$b/gen"
HIP_VISIBLE_DEVICES= LD_PRELOAD="$b/libhipstub.so" "$b/gen" /work
'
