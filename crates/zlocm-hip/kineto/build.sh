#!/bin/sh
# Build against the same PyTorch wheel that will load the plug-in.
set -eu

if [ "$#" -lt 2 ] || [ "$#" -gt 3 ]; then
    echo "usage: $0 TORCH_PACKAGE_DIR OUTPUT.so [ROCM_INCLUDE_DIR]" >&2
    exit 2
fi

torch_dir=$1
output=$2
rocm_include=${3:-$(dirname "$torch_dir")/_rocm_sdk_core/include}
source_dir=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
torch_library=$torch_dir/lib/libtorch_cpu.so
build_id=$(readelf -n "$torch_library" | awk '/Build ID:/ {print $3; exit}')
case $build_id in
    ''|*[!0-9a-f]*) echo "No GNU build ID on $torch_library" >&2; exit 1 ;;
esac

"${CXX:-c++}" -std=c++20 -O2 -fPIC -shared -fvisibility=hidden \
    -D__HIP_PLATFORM_AMD__ -D"ZLOCM_TORCH_BUILD_ID=\"$build_id\"" \
    -I"$torch_dir/include" -I"$rocm_include" \
    "$source_dir/profiler.cpp" -L"$torch_dir/lib" -Wl,--no-undefined -l:libtorch_cpu.so \
    -o "$output"
