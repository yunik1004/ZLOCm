#!/usr/bin/env bash
# The built libamdhip64.so.7 exports exactly the real library's symbols, each with the real version
# (zlocm-hip-sys/exports.txt), except the two __gnu_*_ieee helpers left out on purpose (zlocm-hip/src/extra.rs).
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
lib=$("$root/tools/build-hip.sh")
diff <(grep -v -e '^#' -e '^__gnu_' "$root/crates/zlocm-hip-sys/exports.txt" | sort) \
     <(nm -D --defined-only --with-symbol-versions "$lib" | awk '$2 != "A" {print $3}' | sed 's/@@*/ /' | sort)
[[ $(readelf -d "$lib" | grep -o 'soname: \[[^]]*\]') == 'soname: [libamdhip64.so.7]' ]]
echo "exports ok: $(grep -vc -e '^#' -e '^__gnu_' "$root/crates/zlocm-hip-sys/exports.txt") symbols, soname libamdhip64.so.7"
# The built libhipblas.so.3 and libhipblaslt.so.1 export exactly the real ones' functions (hipBLASLt: those of
# its own API), from zlocm-blas-sys.
{ read -r blas; read -r blaslt; } < <("$root/tools/build-blas.sh")
for lib in "$blas" "$blaslt"; do
  so=$(basename "$lib") name=${so%%.so*}; list=$root/crates/zlocm-blas-sys/exports-${name#lib}.txt
  diff <(grep -v '^#' "$list" | sort) <(nm -D --defined-only "$lib" | awk '$2 != "A" {print $3}' | sort)
  [[ $(readelf -d "$lib" | grep -o 'soname: \[[^]]*\]') == "soname: [$so]" ]]
  echo "exports ok: $(grep -vc '^#' "$list") symbols, soname $so"
done
# The built librccl.so.1 exports exactly RCCL's functions (zlocm-rccl/exports-rccl.txt).
rccl=$("$root/tools/build-rccl.sh")
list=$root/crates/zlocm-rccl/exports-rccl.txt
diff <(grep -v '^#' "$list" | sort) <(nm -D --defined-only "$rccl" | awk '$2 != "A" {print $3}' | sort)
[[ $(readelf -d "$rccl" | grep -o 'soname: \[[^]]*\]') == "soname: [librccl.so.1]" ]]
echo "exports ok: $(grep -vc '^#' "$list") symbols, soname librccl.so.1"
