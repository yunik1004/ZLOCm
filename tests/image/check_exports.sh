#!/usr/bin/env bash
# The built libraries export exactly their lists' symbols, each with the soname of its file name:
# libamdhip64.so.7 the real library's symbols, each with the real version (zlocm-hip-sys/exports.txt), except the two
# __gnu_*_ieee helpers left out on purpose (zlocm-hip/src/extra.rs); libhipblas.so.3 and libhipblaslt.so.1 the real
# ones' functions (hipBLASLt: those of its own API), from zlocm-blas-sys; librccl.so.1 RCCL's functions
# (zlocm-rccl/exports-rccl.txt); each math library its list's functions, with their versions when the list has them.
set -euo pipefail
source "$(dirname "$0")/../../tools/lib.sh"
check() { # LIB LIST [nm option]
  local so list
  so=$(basename "$1") list=$(grep -v -e '^#' -e '^__gnu_' "$2" | sort)
  diff <(echo "$list") <(nm -D --defined-only ${3:-} "$1" | awk '$2 != "A" {print $3}' | sed 's/@@*/ /' | sort)
  [[ $(soname "$1") == "$so" ]]
  echo "exports ok: $(wc -l <<< "$list") symbols, soname $so"
}
build_all
check "${zlocm[hip]}" "$root/crates/zlocm-hip-sys/exports.txt" --with-symbol-versions
check "${zlocm[hipblas]}" "$root/crates/zlocm-blas-sys/exports-hipblas.txt"
check "${zlocm[hipblaslt]}" "$root/crates/zlocm-blas-sys/exports-hipblaslt.txt"
check "${zlocm[rccl]}" "$root/crates/zlocm-rccl/exports-rccl.txt"
for line in "${math_libs[@]}"; do
  read -r so crate _ <<< "$line"
  name=${so%%.so*}
  list=$root/crates/$crate/exports-${name#lib}.txt
  # A list with versions ("name version") is compared with the library's versions.
  if grep -v '^#' "$list" | grep -q ' '; then check "${zlocm[$so]}" "$list" --with-symbol-versions; else
    check "${zlocm[$so]}" "$list"; fi
done
