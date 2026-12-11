#!/usr/bin/env bash
# Builds target/zlocm/libnvptxcompiler.so: CUDA's nvPTXCompiler, which the toolkit ships as a static library only,
# as a shared one for zlocm-hip to load (ZLOCM_PTXCOMPILER; see crates/zlocm-hip/src/ptxc.rs). Prints its path, or
# nothing when the toolkit has no nvPTXCompiler (zlocm then compiles kernels whole).
# usage: tools/build-ptxcompiler.sh   env: CUDA_HOME (/usr/local/cuda by default)
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
lib=${CUDA_HOME:-/usr/local/cuda}/lib64/libnvptxcompiler_static.a
[[ -f $lib ]] || exit 0
out=$root/target/zlocm/libnvptxcompiler.so
if [[ ! -f $out || $lib -nt $out ]]; then
  mkdir -p "$root/target/zlocm"
  c++ -shared -o "$out.tmp" -Wl,--whole-archive "$lib" -Wl,--no-whole-archive -static-libstdc++ -static-libgcc \
    -lpthread -ldl -lm
  mv "$out.tmp" "$out"
fi
echo "$out"
