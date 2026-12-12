#!/usr/bin/env bash
# Builds target/zlocm/libhipblas.so.3 and target/zlocm/libhipblaslt.so.1 from the zlocm-blas static library: each
# with the real library's soname, exporting exactly its list in zlocm-blas-sys (exports-hipblas.txt,
# exports-hipblaslt.txt; the real libraries have no symbol versions). Prints both paths.
# usage: tools/build-blas.sh [--debug]
set -euo pipefail
source "$(dirname "$0")/lib.sh"
build_crate zlocm-blas "${1:-}"
for lib in hipblas:3 hipblaslt:1; do
  name=${lib%:*} so=lib${lib%:*}.so.${lib#*:}
  version_script "$root/crates/zlocm-blas-sys/exports-$name.txt" > "$out/lib$name.map"
  cc -shared -o "$out/$so" -Wl,-soname,"$so" -Wl,--version-script="$out/lib$name.map" \
    -Wl,--whole-archive "$root/target/$profile/libzlocm_blas.a" -Wl,--no-whole-archive -lpthread -ldl -lm -lgcc_s -lc
  echo "$out/$so"
done
