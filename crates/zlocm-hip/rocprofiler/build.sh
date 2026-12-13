#!/bin/sh
# Build against the ROCProfiler SDK that will load the bridge.
set -eu

if [ "$#" -lt 2 ] || [ "$#" -gt 4 ]; then
    echo "usage: $0 ROCM_INCLUDE_DIR OUTPUT.so [SDK_INCLUDE_DIR [CUDA_INCLUDE_DIR]]" >&2
    exit 2
fi

rocm_include=$1
output=$2
sdk_include=${3:-$rocm_include}
cuda_include=${4:-${CUDA_HOME:-/usr/local/cuda}/include}
source_dir=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)

"${CXX:-c++}" -std=c++20 -O2 -fPIC -shared -fvisibility=hidden \
    -D__HIP_PLATFORM_AMD__ -isystem "$rocm_include" -isystem "$sdk_include" -isystem "$cuda_include" \
    "$source_dir/profiler.cpp" -ldl -o "$output"
