#!/usr/bin/env bash
# Compiles tests/data/kernels/*.hip into code objects tests/data/<arch>/<name>.co with an image's hipcc, plus their
# disassembly (<name>.s, with encodings: the decoder tests read it). A source whose first line is `// arch: A B` is
# compiled only for those. Usage: tests/data/build.sh [IMAGE]
set -euo pipefail
image=${1:-${ZLOCM_IMAGE:?give a ROCm image as the argument or in ZLOCM_IMAGE}}
here=$(cd "$(dirname "$0")" && pwd)
docker run --rm --entrypoint bash -v "$here:/data" "$image" -c '
set -e
for arch in gfx950 gfx1250; do
  mkdir -p /data/$arch
  for src in /data/kernels/*.hip; do
    n=$(basename "$src" .hip)
    archs=$(head -1 "$src" | sed -n "s|^// arch: ||p")
    [ -n "$archs" ] && ! echo " $archs " | grep -q " $arch " && continue
    /opt/rocm/bin/hipcc -O3 --offload-arch=$arch --genco --no-gpu-bundle-output -o /data/$arch/$n.co "$src"
    /opt/rocm/llvm/bin/llvm-objdump -d /data/$arch/$n.co > /data/$arch/$n.s
  done
done
chown -R '"$(id -u):$(id -g)"' /data'
ls -l "$here"/gfx*/
