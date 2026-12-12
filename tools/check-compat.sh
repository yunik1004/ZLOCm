#!/usr/bin/env bash
# Checks that zlocm can stand in for the ROCm libraries under each DIR (a Python environment with ROCm's torch,
# /opt/rocm, ...): for every libamdhip64, libhipblas, libhipblaslt and librccl there, zlocm's build of the same
# soname exports every symbol the real one does (libamdhip64: with the same symbol version; libhipblaslt and
# librccl: their own functions); where install-host.sh linked zlocm in, the library it moved aside. Prints what is
# missing and fails if anything is.
# usage: tools/check-compat.sh DIR...
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
(($#)) || { echo "usage: tools/check-compat.sh DIR..." >&2; exit 2; }
hip=$("$root/tools/build-hip.sh")
{ read -r blas; read -r blaslt; } < <("$root/tools/build-blas.sh")
rccl=$("$root/tools/build-rccl.sh")
export LC_ALL=C
symbols() { # LIB KIND: the exported symbols of LIB that zlocm must have too
  case $2 in
    hip) nm -D --defined-only --with-symbol-versions "$1" | awk '$2 != "A" {print $3}' | sed 's/@@*/ /' |
           grep -v '^__gnu_' ;;
    hipblas) nm -D --defined-only "$1" | awk '$2 ~ /[TWi]/ {print $3}' ;;
    # Its functions, not the C++ library's templates it also exports.
    rccl) nm -D --defined-only "$1" | awk '$2 == "T" {print $3}' ;;
    hipblaslt) nm -D --defined-only "$1" | awk '$2 ~ /[TWi]/ {print $3}' | grep -E '^hipblas|13hipblaslt_ext' ;;
  esac | sort -u
}
failed=0
while IFS= read -r -d '' real; do
  # A link install-host.sh made: the real library is beside it, moved aside.
  if [[ -L $real ]]; then [[ -f $real.rocm ]] || continue; real=$real.rocm; fi
  case $real in
    */libamdhip64.so*) kind=hip ours=$hip ;;
    */libhipblaslt.so*) kind=hipblaslt ours=$blaslt ;;
    */librccl.so*) kind=rccl ours=$rccl ;;
    *) kind=hipblas ours=$blas ;;
  esac
  soname=$(readelf -d "$real" | sed -n 's/.*soname: \[\(.*\)\]/\1/p')
  if [[ $soname != "$(basename "$ours")" ]]; then
    echo "$real: soname $soname, zlocm builds $(basename "$ours")"; failed=1; continue
  fi
  missing=$(comm -23 <(symbols "$real" $kind) <(symbols "$ours" $kind))
  if [[ -n $missing ]]; then
    echo "$real ($soname): $(wc -l <<< "$missing") symbols missing:"; sed 's/^/  /' <<< "$missing"; failed=1
  else
    echo "$real ($soname): ok, $(symbols "$real" $kind | wc -l) symbols"
  fi
done < <(find "$@" \( -name "libamdhip64.so*" -o -name "libhipblas.so*" -o -name "libhipblaslt.so*" \
  -o -name "librccl.so*" \) ! -name "*.rocm" -print0)
exit $failed
