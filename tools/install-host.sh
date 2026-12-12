#!/usr/bin/env bash
# Puts zlocm in place of ROCm's runtime on this machine, without Docker: every libamdhip64, libhipblas,
# libhipblaslt and librccl file under each DIR (a Python environment with ROCm's torch, /opt/rocm, ...) is moved
# aside to <file>.rocm and replaced by a link to zlocm's build of it. A link, not LD_LIBRARY_PATH or LD_PRELOAD: torch
# finds its own copies through its RPATH ($ORIGIN) before either, and links to one file make the loader load it once.
# --undo puts the moved files back. Afterwards, run programs as usual; to let zlocm compile kernels in parts, also
#   export ZLOCM_PTXCOMPILER=<the path this script prints>
# cuBLAS and cuBLASLt are found in /usr/local/cuda/lib64 or the loader's path (ZLOCM_CUBLAS / ZLOCM_CUBLASLT
# override them); NCCL, for librccl, in the environment's nvidia-nccl wheel (pip install nvidia-nccl-cu13) or the
# loader's path (ZLOCM_NCCL overrides it).
# usage: tools/install-host.sh [--undo] DIR...
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
undo=false
if [[ ${1:-} == --undo ]]; then undo=true; shift; fi
(($#)) || { echo "usage: tools/install-host.sh [--undo] DIR..." >&2; exit 2; }
if $undo; then
  find "$@" -name "*.rocm" \( -name "libamdhip64.so*" -o -name "libhipblas.so*" -o -name "libhipblaslt.so*" \
    -o -name "librccl.so*" \) -type f -print0 | while IFS= read -r -d '' moved; do
    mv -f "$moved" "${moved%.rocm}"
    echo "restored ${moved%.rocm}"
  done
  exit 0
fi
hip=$("$root/tools/build-hip.sh")
{ read -r blas; read -r blaslt; } < <("$root/tools/build-blas.sh")
rccl=$("$root/tools/build-rccl.sh")
find "$@" \( -name "libamdhip64.so*" -o -name "libhipblas.so*" -o -name "libhipblaslt.so*" -o -name "librccl.so*" \) \
  ! -name "*.rocm" -type f -print0 | while IFS= read -r -d '' real; do
  case $real in
    */libamdhip64.so*) ours=$hip ;;
    */libhipblaslt.so*) ours=$blaslt ;;
    */librccl.so*) ours=$rccl ;;
    *) ours=$blas ;;
  esac
  mv "$real" "$real.rocm"
  ln -s "$ours" "$real"
  echo "linked $real"
done
"$root/tools/build-ptxcompiler.sh"
