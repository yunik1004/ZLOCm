#!/usr/bin/env bash
# Builds target/zlocm/libhipblas.so.3 and target/zlocm/libhipblaslt.so.1 from the zlocm-blas static library: each
# with the real library's soname, exporting exactly its list in zlocm-blas-sys (exports-hipblas.txt,
# exports-hipblaslt.txt; the real libraries have no symbol versions). Prints both paths.
# usage: tools/build-blas.sh [--debug]
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
profile=release; flag=--release
[[ ${1:-} == --debug ]] && { profile=debug; flag=; }
cargo build $flag -q -p zlocm-blas --manifest-path "$root/Cargo.toml"
out=$root/target/zlocm; mkdir -p "$out"
for lib in hipblas:3 hipblaslt:1; do
  name=${lib%:*} so=lib${lib%:*}.so.${lib#*:}
  { echo "{"; echo "  global:"; grep -v '^#' "$root/crates/zlocm-blas-sys/exports-$name.txt" | sed 's/.*/    &;/'
    echo "  local: *;"; echo "};"; } > "$out/lib$name.map"
  cc -shared -o "$out/$so" -Wl,-soname,"$so" -Wl,--version-script="$out/lib$name.map" \
    -Wl,--whole-archive "$root/target/$profile/libzlocm_blas.a" -Wl,--no-whole-archive -lpthread -ldl -lm -lgcc_s -lc
  echo "$out/$so"
done
