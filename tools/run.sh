#!/usr/bin/env bash
# Runs a command in a ROCm image with zlocm's libamdhip64, libhipblas, libhipblaslt and librccl mounted over every
# copy of the real ones (ROCm's, and the ones torch and triton bundle), and its math libraries (math_libs of
# tools/lib.sh: MIOpen, hipFFT, hipSPARSE, ...) over theirs when the NVIDIA libraries they load are found,
# tools/rocminfo and tools/offload-arch over its rocminfo and offload-arch (which need the HSA runtime and KFD), the
# host's cuBLAS, cuBLASLt, the NVIDIA math libraries and (when ZLOCM_NCCL names it) NCCL for them to load,
# nvPTXCompiler made a shared library (tools/build-ptxcompiler.sh, when the host's CUDA toolkit has it), and the
# repository's tests/ at /zlocm/tests. The image itself is not changed.
# usage: tools/run.sh [-v VOLUME | -e VAR[=VALUE]]... IMAGE COMMAND...   (-v and -e as docker run's)
# env: ZLOCM_LOG (off | unimplemented | trace), ZLOCM_ARCH, ZLOCM_TRACE, ZLOCM_DUMP (a host directory),
#      ZLOCM_CACHE (the host directory of compiled kernels, ~/.cache/zlocm by default, or off),
#      ZLOCM_CUBLAS, ZLOCM_CUBLASLT (the host's libcublas and libcublasLt, from /usr/local/cuda/lib64 by default),
#      ZLOCM_NCCL (the host's libnccl.so.2, for librccl: none by default),
#      ZLOCM_NVIDIA_LIBS (colon-separated directories searched for NVIDIA's math libraries before the CUDA toolkit's
#      /usr/local/cuda/lib64: cuDNN's and cuSPARSELt's, which the toolkit does not have),
#      ZLOCM_DOCKER_ARGS (more docker run arguments, e.g. "-v /usr/local/cuda:/usr/local/cuda:ro" to run
#      compute-sanitizer from the host's CUDA toolkit)
set -euo pipefail
source "$(dirname "$0")/lib.sh"
args=()
while [[ ${1:-} == -[ve] ]]; do args+=("$1" "${2:?$1 needs an argument}"); shift 2; done
image=${1:?usage: tools/run.sh [-v VOLUME | -e VAR[=VALUE]]... IMAGE COMMAND...}; shift
build_all
mounts=()
# NVIDIA libraries go to /zlocm/lib under their sonames, each once: libcublas finds libcublasLt beside itself,
# libcudnn its sub-libraries.
declare -A in_lib=()
nvidia_mount() { # PATH NAME
  [[ -n ${in_lib[$2]:-} ]] || { mounts+=(-v "$1:/zlocm/lib/$2:ro"); in_lib[$2]=1; }
}
for lib in CUBLAS:"${ZLOCM_CUBLAS:-/usr/local/cuda/lib64/libcublas.so.13}" \
  CUBLASLT:"${ZLOCM_CUBLASLT:-/usr/local/cuda/lib64/libcublasLt.so.13}"; do
  path=$(readlink -f "${lib#*:}")
  so=$(soname "$path")
  nvidia_mount "$path" "$so"
  mounts+=(-e "ZLOCM_${lib%%:*}=/zlocm/lib/$so")
done
# A math library is replaced when every NVIDIA library it loads is found; the image's own stays otherwise.
replaced=("${rocm_libs[@]}")
for line in "${math_libs[@]}"; do
  read -r so _ needs <<< "$line"
  files=()
  for need in $needs; do
    mapfile -t -O "${#files[@]}" files < <(nvidia_files "$need")
    [[ -n $(nvidia_path "$need") ]] || { echo "zlocm: $need not found: ${so%%.so*} stays the image's" >&2; continue 2; }
  done
  for f in "${files[@]}"; do nvidia_mount "${f% *}" "${f##* }"; done
  replaced+=(-o -name "${so%%.so*}.so*")
done
mounts+=(-e ZLOCM_NVIDIA_LIBS=/zlocm/lib)
while read -r real; do
  case $real in
    */rocminfo | */offload-arch) mounts+=(-v "$root/tools/${real##*/}:$real:ro") ;;
    *) mounts+=(-v "${zlocm[$(lib_kind "$real")]}:$real:ro") ;;
  esac
done < <(docker run --rm --entrypoint bash "$image" -c \
  'find / -xdev \( "$@" -o -name rocminfo -o -name offload-arch \) -type f 2>/dev/null' find "${replaced[@]}")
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
