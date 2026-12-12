#!/usr/bin/env bash
# Builds target/zlocm/librccl.so.1 from the zlocm-rccl static library: with RCCL's soname, exporting exactly
# crates/zlocm-rccl/exports-rccl.txt (RCCL has no symbol versions). Prints its path.
# It needs librocm_smi64.so, found beside it ($ORIGIN, the directory of the link or mount it is loaded by) or on the
# loader's path, as RCCL does: libtorch_hip calls rsmi_init and has it only through RCCL. A stub of that name is
# linked against for the entry, never shipped.
# usage: tools/build-rccl.sh [--debug]
set -euo pipefail
source "$(dirname "$0")/lib.sh"
build_crate zlocm-rccl "${1:-}"
version_script "$root/crates/zlocm-rccl/exports-rccl.txt" > "$out/librccl.map"
stub=$out/rccl-stub; mkdir -p "$stub"
echo 'void zlocm_rocm_smi_stub(void) {}' | cc -shared -x c -o "$stub/librocm_smi64.so" -Wl,-soname,librocm_smi64.so -
cc -shared -o "$out/librccl.so.1" -Wl,-soname,librccl.so.1 -Wl,--version-script="$out/librccl.map" \
  -Wl,-rpath,'$ORIGIN' -Wl,--whole-archive "$root/target/$profile/libzlocm_rccl.a" -Wl,--no-whole-archive \
  -Wl,--no-as-needed -L"$stub" -lrocm_smi64 -Wl,--as-needed -lpthread -ldl -lm -lgcc_s -lc
echo "$out/librccl.so.1"
