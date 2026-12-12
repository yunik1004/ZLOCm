#!/usr/bin/env bash
# Runs a command in a ROCm image with zlocm's libamdhip64, libhipblas, libhipblaslt and librccl mounted over every
# copy of the real ones (ROCm's, and the ones torch and triton bundle), tools/rocminfo and tools/offload-arch over its
# rocminfo and offload-arch (which need the HSA runtime and KFD), the host's cuBLAS, cuBLASLt and (when
# ZLOCM_NCCL names it) NCCL for them to load,
# nvPTXCompiler made a shared library (tools/build-ptxcompiler.sh, when the host's CUDA toolkit has it), and the
# repository's tests/ at /zlocm/tests. The image itself is not changed.
# usage: tools/run.sh [-v VOLUME | -e VAR[=VALUE]]... IMAGE COMMAND...   (-v and -e as docker run's)
# env: ZLOCM_LOG (off | unimplemented | trace), ZLOCM_ARCH, ZLOCM_TRACE, ZLOCM_DUMP (a host directory),
#      ZLOCM_CACHE (the host directory of compiled kernels, ~/.cache/zlocm by default, or off),
#      ZLOCM_CUBLAS, ZLOCM_CUBLASLT (the host's libcublas and libcublasLt, from /usr/local/cuda/lib64 by default),
#      ZLOCM_NCCL (the host's libnccl.so.2, for librccl: none by default),
#      ZLOCM_DOCKER_ARGS (more docker run arguments, e.g. "-v /usr/local/cuda:/usr/local/cuda:ro" to run
#      compute-sanitizer from the host's CUDA toolkit)
set -euo pipefail
source "$(dirname "$0")/lib.sh"
args=()
while [[ ${1:-} == -[ve] ]]; do args+=("$1" "${2:?$1 needs an argument}"); shift 2; done
image=${1:?usage: tools/run.sh [-v VOLUME | -e VAR[=VALUE]]... IMAGE COMMAND...}; shift
build_all
mounts=()
while read -r real; do
  case $real in
    */rocminfo | */offload-arch) mounts+=(-v "$root/tools/${real##*/}:$real:ro") ;;
    *) mounts+=(-v "${zlocm[$(lib_kind "$real")]}:$real:ro") ;;
  esac
done < <(docker run --rm --entrypoint bash "$image" -c \
  'find / -xdev \( "$@" -o -name rocminfo -o -name offload-arch \) -type f 2>/dev/null' find "${rocm_libs[@]}")
# Both under their sonames in one directory: libcublas finds libcublasLt beside itself.
for lib in CUBLAS:"${ZLOCM_CUBLAS:-/usr/local/cuda/lib64/libcublas.so.13}" \
  CUBLASLT:"${ZLOCM_CUBLASLT:-/usr/local/cuda/lib64/libcublasLt.so.13}"; do
  path=$(readlink -f "${lib#*:}")
  so=$(soname "$path")
  mounts+=(-v "$path:/zlocm/lib/$so:ro" -e "ZLOCM_${lib%%:*}=/zlocm/lib/$so")
done
[[ -n ${ZLOCM_NCCL:-} ]] && mounts+=(-v "$(readlink -f "$ZLOCM_NCCL"):/zlocm/lib/libnccl.so.2:ro" \
  -e ZLOCM_NCCL=/zlocm/lib/libnccl.so.2)
ptxc=$("$root/tools/build-ptxcompiler.sh")
[[ -n $ptxc ]] && mounts+=(-v "$ptxc:/zlocm/lib/libnvptxcompiler.so:ro" -e ZLOCM_PTXCOMPILER=/zlocm/lib/libnvptxcompiler.so)
# Compiled kernels persist between containers. The directory is made here, so it is the user's (the cubins
# containers write in it are root's).
cache=${ZLOCM_CACHE:-$HOME/.cache/zlocm}
if [ "$cache" = off ]; then cache_args=(-e ZLOCM_CACHE=off); else
  mkdir -p "$cache"; cache_args=(-e ZLOCM_CACHE=/zlocm/cache -v "$(cd "$cache" && pwd):/zlocm/cache")
fi
exec docker run --rm --device nvidia.com/gpu=all -e ZLOCM_LOG="${ZLOCM_LOG:-unimplemented}" -e ZLOCM_ARCH -e ZLOCM_TRACE \
  ${ZLOCM_DOCKER_ARGS:-} "${args[@]}" -v "$root/tests:/zlocm/tests:ro" "${cache_args[@]}" ${ZLOCM_DUMP:+-e ZLOCM_DUMP=/zlocm/dump -v "$ZLOCM_DUMP:/zlocm/dump"} "${mounts[@]}" \
  --entrypoint "" "$image" "$@"
