#!/usr/bin/env bash
# All of zlocm's tests. Without arguments: formatting, lints, unit tests, the CUDA tests (which pass trivially on a
# machine without an NVIDIA GPU), the kernel tests again as gfx1250 and the export check. With --image IMAGE: also
# the torch tests (torch's OpInfo operators among them: hours the first time, while their kernels compile into the
# cache), Triton's kernels and torch.compile (compiled for gfx950 at run time), aiter's assembly and HIP kernels, the
# hipblaslt_ext C++ test (compiled with the image's clang against its headers) and the hipLink test (bitcode linked
# by the image's comgr) in that ROCm image (needs Docker with the NVIDIA container toolkit), torch.distributed on
# zlocm's RCCL when ZLOCM_NCCL names the host's libnccl.so.2 (the RCCL test of the CUDA tests also needs it, unless
# NCCL is on the loader's path), and sglang's decode when ZLOCM_MODEL names a Hugging Face model's directory (a
# small one: Qwen2.5-0.5B-Instruct).
# The GPU tests run under compute-sanitizer first (any memory or CUDA API error fails them). The trap test, which
# faults the GPU, runs only with ZLOCM_FAULT_TESTS=1: on a GPU no other work uses.
# usage: tools/test.sh [--image IMAGE]
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
image=
[[ ${1:-} == --image ]] && image=${2:?--image needs an image}
step() { printf '\n== %s\n' "$*"; }
step fmt; cargo fmt --check
step clippy; cargo clippy -q --all-targets -- -D warnings
# The GPU tests first under compute-sanitizer, which fails them on any bad memory access or CUDA API error (an
# error a test expects is one zlocm returns itself, never one CUDA reports), before anything runs on the GPU bare.
# Not the RCCL test: NCCL itself makes CUDA calls that fail by design (probing the driver's entry points).
sanitizer=$(command -v compute-sanitizer || echo /usr/local/cuda/bin/compute-sanitizer)
if [[ -x $sanitizer ]] && nvidia-smi -L >/dev/null 2>&1; then
  step "GPU tests under compute-sanitizer"
  cargo test -q --no-run --message-format=json -p zlocm-hip -p zlocm-blas 2>/dev/null |
    python3 -c 'import json, sys
for l in sys.stdin:
    m = json.loads(l)
    if m.get("executable") and m["target"]["name"] != "trap":
        print(m["manifest_path"].rsplit("/", 1)[0], m["executable"])' |
    while read -r dir exe; do
      (cd "$dir" && ZLOCM_CACHE=off "$sanitizer" --tool memcheck --error-exitcode 1 --require-cuda-init no --print-limit 5 "$exe" \
        --test-threads=1 -q 2>&1 | { grep -vE '^(test result: ok\. 0 passed.*|running 0 tests|)$' || true; }
        exit "${PIPESTATUS[0]}")
    done
fi
step "unit and CUDA tests"
cargo test -q 2>&1 | { grep -vE '^(test result: ok\. 0 passed.*|running 0 tests|)$' || true; }
step "kernel tests as gfx1250"
ZLOCM_ARCH=gfx1250 cargo test -q -p zlocm-hip --test kernels --test features --test runtime --test trap 2>&1 |
  { grep -vE '^(test result: ok\. 0 passed.*|running 0 tests|)$' || true; }
ptxc=$(tools/build-ptxcompiler.sh)
if [[ -n $ptxc ]]; then
  step "kernel tests with functions compiled apart (nvPTXCompiler)"
  ZLOCM_PTXCOMPILER=$ptxc ZLOCM_SPLIT_BYTES=0 ZLOCM_CACHE=off cargo test -q -p zlocm-hip --test kernels --test features 2>&1 |
    { grep -vE '^(test result: ok\. 0 passed.*|running 0 tests|)$' || true; }
fi
step "kernel tests with code cut in pieces of 7 lines"
ZLOCM_RUN_LINES=7 ZLOCM_CACHE=off cargo test -q -p zlocm-hip --test kernels --test features --test matrix 2>&1 |
  { grep -vE '^(test result: ok\. 0 passed.*|running 0 tests|)$' || true; }
ZLOCM_ARCH=gfx1250 ZLOCM_RUN_LINES=7 ZLOCM_CACHE=off cargo test -q -p zlocm-hip --test kernels --test features 2>&1 |
  { grep -vE '^(test result: ok\. 0 passed.*|running 0 tests|)$' || true; }
step "kernel tests with LDS in global memory (in pieces of 7 lines too)"
ZLOCM_GLOBAL_LDS=1 cargo test -q -p zlocm-hip --test kernels --test features --test matrix 2>&1 |
  { grep -vE '^(test result: ok\. 0 passed.*|running 0 tests|)$' || true; }
ZLOCM_ARCH=gfx1250 ZLOCM_GLOBAL_LDS=1 cargo test -q -p zlocm-hip --test kernels --test features 2>&1 |
  { grep -vE '^(test result: ok\. 0 passed.*|running 0 tests|)$' || true; }
ZLOCM_GLOBAL_LDS=1 ZLOCM_RUN_LINES=7 ZLOCM_CACHE=off cargo test -q -p zlocm-hip --test features 2>&1 |
  { grep -vE '^(test result: ok\. 0 passed.*|running 0 tests|)$' || true; }
step exports; tests/image/check_exports.sh
if [[ -n $image ]]; then
  step "torch smoke in $image"; ZLOCM_LOG=off tools/run.sh "$image" python /zlocm/tests/image/torch_smoke.py
  step "torch ops in $image"; ZLOCM_LOG=off tools/run.sh "$image" python /zlocm/tests/image/torch_ops.py
  step "torch OpInfo in $image"; ZLOCM_LOG=off tools/run.sh "$image" bash -c \
    'cd /tmp && PYTHONPATH=/zlocm/tests/image/stubs python /zlocm/tests/image/torch_opinfo.py --log /tmp/opinfo.jsonl'
  step "Triton in $image"; tools/run.sh "$image" bash -c 'cd /tmp && python /zlocm/tests/image/triton_ops.py'
  step "torch.compile in $image"; tools/run.sh "$image" bash -c 'set -o pipefail; cd /tmp && python /zlocm/tests/image/torch_compile.py 2>&1 |
    grep -vE "^(E[0-9]+ .*select_algorithm|  triton_|Autotune|AUTOTUNE|SingleProcess|\{)"'
  if [[ -n ${ZLOCM_NCCL:-} ]]; then
    step "torch.distributed on RCCL in $image"; tools/run.sh "$image" python -W ignore /zlocm/tests/image/torch_rccl.py
  fi
  # aiter's modules (built at first use, minutes each) kept in target/aiter-jit.
  mkdir -p target/aiter-jit
  step "aiter kernels in $image"
  ZLOCM_DOCKER_ARGS="${ZLOCM_DOCKER_ARGS:-} -v $root/target/aiter-jit:/aiterjit -e AITER_JIT_DIR=/aiterjit" \
    ZLOCM_LOG=off tools/run.sh "$image" bash -c \
    'cd /tmp && python /zlocm/tests/image/aiter_asm.py 2>&1 | grep -v "^\[aiter\]"; exit ${PIPESTATUS[0]}'
  if [[ -n ${ZLOCM_MODEL:-} ]]; then
    # Each file mounted as what it links to: a Hugging Face snapshot's files are links into ../../blobs.
    model=""
    for f in "$ZLOCM_MODEL"/*; do model+=" -v $(readlink -f "$f"):/zlocm/model/$(basename "$f"):ro"; done
    step "sglang decode in $image"; ZLOCM_DOCKER_ARGS="${ZLOCM_DOCKER_ARGS:-}$model" \
      ZLOCM_LOG=off tools/run.sh "$image" bash -c 'cd /tmp && python /zlocm/tests/image/sglang_decode.py /zlocm/model'
  fi
  step "hipblaslt_ext in $image"; tools/run.sh "$image" bash -c '/opt/rocm/llvm/bin/clang++ -std=c++17 -O1 \
    -D__HIP_PLATFORM_AMD__ -I/opt/rocm/include /zlocm/tests/image/hipblaslt_ext.cpp -L/opt/rocm/lib -lhipblaslt \
    -lamdhip64 -Wl,-rpath,/opt/rocm/lib -o /tmp/hipblaslt_ext && /tmp/hipblaslt_ext'
  for arch in gfx950 gfx1250; do
    step "hipLink as $arch in $image"; ZLOCM_ARCH=$arch tools/run.sh "$image" bash -c "set -e; cd /tmp
      for p in kernel device; do /opt/rocm/bin/hipcc -O3 -fgpu-rdc --cuda-device-only -emit-llvm -c \\
        --offload-arch=$arch -o \$p.bc /zlocm/tests/image/hip_link_\$p.hip; done
      /opt/rocm/bin/hipcc -O1 -o hip_link /zlocm/tests/image/hip_link.cpp && ./hip_link kernel.bc device.bc"
  done
fi
step "all passed"
