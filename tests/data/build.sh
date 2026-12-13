#!/usr/bin/env bash
# Compiles tests/data/kernels/*.hip into code objects tests/data/<arch>/<name>.co with an image's hipcc, plus their
# disassembly (<name>.s, with encodings: the decoder tests read it). A source whose first line is `// arch: A B` is
# compiled only for those; a line `// hipcc: FLAGS` among the first two adds FLAGS to its compilation. Also compiles
# tests/data/spirv/*.hip into AMD SPIR-V modules spirv/<name>.spv (relocatable device code, as hipcc's amdgcnspirv
# device step makes it: clang's bitcode translated by amd-llvm-spirv), which hipLink links.
# Packages gfx1250/basic.co with clang-offload-packager for the loader tests.
# Usage: tests/data/build.sh [IMAGE]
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
    flags=$(head -2 "$src" | sed -n "s|^// hipcc: ||p")
    /opt/rocm/bin/hipcc -O3 $flags --offload-arch=$arch --genco --no-gpu-bundle-output -o /data/$arch/$n.co "$src"
    /opt/rocm/llvm/bin/llvm-objdump -d /data/$arch/$n.co > /data/$arch/$n.s
  done
done
/opt/rocm/llvm/bin/clang-offload-packager \
  --image=file=/data/gfx1250/basic.co,triple=amdgcn-amd-amdhsa,arch=gfx1250,kind=hip \
  -o /data/offload-gfx1250.bin
for src in /data/spirv/*.hip; do
  n=/data/spirv/$(basename "$src" .hip)
  /opt/rocm/bin/hipcc -O3 -nogpuinc -nogpulib -fgpu-rdc -cuid=$(basename $n) --offload-arch=amdgcnspirv \
    --offload-device-only -c -o $n.bc "$src"
  /opt/rocm/llvm/bin/amd-llvm-spirv --spirv-max-version=1.6 --spirv-ext=+all --spirv-allow-unknown-intrinsics \
    --spirv-lower-const-expr --spirv-preserve-auxdata $n.bc -o $n.spv
  rm $n.bc
done
chown -R '"$(id -u):$(id -g)"' /data'
ls -l "$here"/gfx*/ "$here"/spirv/
