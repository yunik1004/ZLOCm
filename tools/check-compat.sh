#!/usr/bin/env bash
# Checks that zlocm can stand in for the ROCm libraries under each DIR (a Python environment with ROCm's torch,
# /opt/rocm, ...): for every libamdhip64, libhipblas, libhipblaslt and librccl there, zlocm's build of the same
# soname exports every symbol the real one does (libamdhip64: with the same symbol version; libhipblaslt and
# librccl: their own functions); where install-host.sh linked zlocm in, the library it moved aside. Prints what is
# missing and fails if anything is.
# usage: tools/check-compat.sh DIR...
set -euo pipefail
source "$(dirname "$0")/lib.sh"
(($#)) || { echo "usage: tools/check-compat.sh DIR..." >&2; exit 2; }
build_all
export LC_ALL=C
# The symbols of LIB of KIND that zlocm must export too: those of its API, but zlocm leaves libamdhip64's
# __gnu_*_ieee out (see zlocm-hip/src/extra.rs).
needed() { symbols "$1" "$2" | grep -v '^__gnu_'; } # LIB KIND
failed=0
while IFS= read -r -d '' real; do
  # A link install-host.sh made: the real library is beside it, moved aside.
  if [[ -L $real ]]; then [[ -f $real.rocm ]] || continue; real=$real.rocm; fi
  kind=$(lib_kind "$real") ours=${zlocm[$kind]}
  soname=$(soname "$real")
  if [[ $soname != "$(basename "$ours")" ]]; then
    echo "$real: soname $soname, zlocm builds $(basename "$ours")"; failed=1; continue
  fi
  missing=$(comm -23 <(needed "$real" "$kind") <(needed "$ours" "$kind"))
  if [[ -n $missing ]]; then
    echo "$real ($soname): $(wc -l <<< "$missing") symbols missing:"; sed 's/^/  /' <<< "$missing"; failed=1
  else
    echo "$real ($soname): ok, $(needed "$real" "$kind" | wc -l) symbols"
  fi
done < <(find "$@" \( "${rocm_libs[@]}" \) ! -name "*.rocm" -print0)
exit $failed
