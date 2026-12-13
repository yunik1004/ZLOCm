#!/usr/bin/env bash
set -euo pipefail

if [[ $# != 5 ]]; then
    echo "usage: bash xtask/rocshmem-torch/build.sh ROCM_SYSTEMS SDK ROCSHMEM_CONFIG STOCK_LIBRARY OUTPUT" >&2
    exit 2
fi

here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
vendor=$1
sdk=$(realpath -- "$2")
config=$(realpath -- "$3")
stock=$(realpath -- "$4")
output=$(realpath -m -- "$5")
commit=ca887ee80abfb82671fe1d6d8da708a713438e05
stock_hash=618cb1021710f652cb88d2e239a405390c5499a55e320475dfd0cf4629be392e
config_hash=81dda3ceb87282c9661d2ec76f2cac9415edeafc527cbfcc1d98298c0788c44b

check_sha256() {
    local actual
    actual=$(sha256sum < "$1")
    if [[ ${actual%% *} != "$2" ]]; then
        echo "$1 has SHA-256 ${actual%% *}, expected $2" >&2
        exit 1
    fi
}

check_sha256 "$config" "$config_hash"
check_sha256 "$stock" "$stock_hash"
if [[ -e $output || -L $output ]]; then
    echo "$output already exists" >&2
    exit 1
fi

mkdir -p -- "$(dirname -- "$output")"
build=$(mktemp -d -- "$(dirname -- "$output")/.rocshmem-torch.XXXXXX")
trap 'rm -rf -- "$build"' EXIT
mkdir -p -- "$build/source" "$build/include/rocshmem" "$build/output"
git -C "$vendor" archive "$commit" projects/rocshmem | tar xf - -C "$build/source"
patch -s -d "$build/source" -p1 -i "$here/host-allocations.patch"
cp -- "$config" "$build/include/rocshmem/rocshmem_config.h"

upstream=$build/source/projects/rocshmem
stage=$build/output
native=libtorch_rocshmem.rocm.so
cp -- "$stock" "$stage/$native"
patchelf --set-soname "$native" "$stage/$native"
"$sdk/lib/llvm/bin/clang++" -std=c++17 -O2 -fPIC -shared -x hip \
    --offload-host-only --offload-arch=gfx950 --rocm-path="$sdk" -nogpulib \
    -I "$sdk/include" -I "$upstream/src" -I "$upstream/include" -I "$build/include" -I "$build/include/rocshmem" \
    "$here/sidecar.hip" -L "$stage" -Wl,-rpath,'$ORIGIN' -Wl,-soname,libtorch_rocshmem.so \
    -Wl,--version-script,"$here/exports.map" -Wl,--no-as-needed -l:"$native" -o "$stage/libtorch_rocshmem.so"
printf '%s\n' "$stock_hash" > "$stage/libtorch_rocshmem.original.sha256"
cp -- "$here/LICENSE-rocshmem.md" "$stage/"
mv -T --no-clobber -- "$stage" "$output"
if [[ -d $stage ]]; then
    echo "$output already exists" >&2
    exit 1
fi
printf '%s\n' "$output"
