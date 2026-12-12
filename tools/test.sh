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
source "$(dirname "$0")/lib.sh"
cd "$root"
image=
[[ ${1:-} == --image ]] && image=${2:?--image needs an image}
step() { printf '\n== %s\n' "$*"; }
# Standard input without the lines of test binaries that have no tests.
quiet() { grep -vE '^(test result: ok\. 0 passed.*|running 0 tests|)$' || true; }
# zlocm-hip's tests ARGS, quietly.
hip_tests() { cargo test -q -p zlocm-hip "$@" 2>&1 | quiet; }
# The instruction tests: one kernel file each, compiled for both architectures.
isa=(--test valu --test valu12 --test convert --test scalar --test memory --test matrix2)
step fmt; cargo fmt --check
step clippy; cargo clippy -q --all-targets -- -D warnings
# The GPU tests first under compute-sanitizer, which fails them on any bad memory access or CUDA API error (an
# error a test expects is one zlocm returns itself, never one CUDA reports), before anything runs on the GPU bare.
# Not the RCCL test: NCCL itself makes CUDA calls that fail by design (probing the driver's entry points).
# One test thread: under the sanitizer, two threads loading modules at once (cuFFT's lazily loaded kernels and
# zlocm's own) deadlock inside libcuda and the sanitizer's module hooks, which never happens without it.
sanitizer=$(command -v compute-sanitizer || echo /usr/local/cuda/bin/compute-sanitizer)
if [[ -x $sanitizer ]] && nvidia-smi -L >/dev/null 2>&1; then
  step "GPU tests under compute-sanitizer"
  cargo test -q --no-run --message-format=json -p zlocm-hip -p zlocm-blas -p zlocm-fft -p zlocm-rand -p zlocm-solver \
    -p zlocm-rocblas -p zlocm-rocsparse -p zlocm-rocsolver 2>/dev/null |
    python3 -c 'import json, sys
for l in sys.stdin:
    m = json.loads(l)
    if m.get("executable") and m["target"]["name"] != "trap":
        print(m["manifest_path"].rsplit("/", 1)[0], m["executable"])' |
    while read -r dir exe; do
      (cd "$dir" && ZLOCM_CACHE=off "$sanitizer" --tool memcheck --error-exitcode 1 --require-cuda-init no --print-limit 5 "$exe" \
        --test-threads=1 -q 2>&1 | quiet
        exit "${PIPESTATUS[0]}")
    done
fi
step "unit and CUDA tests"
# With ptxas at hand the translation tests also assemble every instruction form's translation.
ptxas=$(command -v ptxas || echo /usr/local/cuda/bin/ptxas)
[[ -x $ptxas ]] && export ZLOCM_PTXAS=$ptxas
cargo test -q 2>&1 | quiet
step "kernel tests as gfx1250"
ZLOCM_ARCH=gfx1250 hip_tests --test kernels --test features --test runtime --test trap "${isa[@]}"
ptxc=$(tools/build-ptxcompiler.sh)
if [[ -n $ptxc ]]; then
  step "kernel tests with functions compiled apart (nvPTXCompiler)"
  ZLOCM_PTXCOMPILER=$ptxc ZLOCM_SPLIT_BYTES=0 ZLOCM_CACHE=off hip_tests --test kernels --test features
fi
step "kernel tests with code cut in pieces of 7 lines"
ZLOCM_RUN_LINES=7 ZLOCM_CACHE=off hip_tests --test kernels --test features --test matrix "${isa[@]}"
ZLOCM_ARCH=gfx1250 ZLOCM_RUN_LINES=7 ZLOCM_CACHE=off hip_tests --test kernels --test features "${isa[@]}"
step "kernel tests with LDS in global memory (in pieces of 7 lines too)"
ZLOCM_GLOBAL_LDS=1 hip_tests --test kernels --test features --test matrix "${isa[@]}"
ZLOCM_ARCH=gfx1250 ZLOCM_GLOBAL_LDS=1 hip_tests --test kernels --test features "${isa[@]}"
ZLOCM_GLOBAL_LDS=1 ZLOCM_RUN_LINES=7 ZLOCM_CACHE=off hip_tests --test features
step exports; tests/image/check_exports.sh
if [[ -n $image ]]; then
  step "library consumers in $image"; tests/image/check_consumers.sh "$image"
  step "torch smoke in $image"; ZLOCM_LOG=off tools/run.sh "$image" python /zlocm/tests/image/torch_smoke.py
  step "torch ops in $image"; ZLOCM_LOG=off tools/run.sh "$image" python /zlocm/tests/image/torch_ops.py
  step "torch.fft in $image"; ZLOCM_LOG=off tools/run.sh "$image" python /zlocm/tests/image/torch_fft.py
  step "torch random numbers in $image"; ZLOCM_LOG=off tools/run.sh "$image" python /zlocm/tests/image/torch_rand.py
  step "torch.sparse in $image"; ZLOCM_LOG=off tools/run.sh "$image" python /zlocm/tests/image/torch_sparse.py
  step "hipSOLVER's sparse solves on hipSPARSE in $image"; tools/run.sh "$image" bash -c '/opt/rocm/llvm/bin/clang++ \
    -std=c++17 -O1 -D__HIP_PLATFORM_AMD__ -I/opt/rocm/include /zlocm/tests/image/hipsolver_sparse.cpp -L/opt/rocm/lib \
    -lhipsolver -lhipsparse -lamdhip64 -Wl,-rpath,/opt/rocm/lib -o /tmp/hipsolver_sparse && /tmp/hipsolver_sparse'
  step "torch.linalg in $image"; ZLOCM_LOG=off tools/run.sh "$image" python /zlocm/tests/image/torch_linalg.py
  step "torch on rocBLAS in $image"
  ZLOCM_LOG=off tools/run.sh -e TORCH_BLAS_PREFER_HIPBLASLT=0 "$image" python /zlocm/tests/image/torch_rocblas.py
  step "torch on rocSOLVER in $image"; ZLOCM_LOG=off tools/run.sh "$image" python /zlocm/tests/image/torch_rocsolver.py
  # Each operator's result a line of target/opinfo.jsonl.
  step "torch OpInfo in $image"; : > target/opinfo.jsonl
  ZLOCM_LOG=off tools/run.sh -v "$root/target/opinfo.jsonl:/zlocm/opinfo.jsonl" "$image" bash -c \
    'cd /tmp && PYTHONPATH=/zlocm/tests/image/stubs python /zlocm/tests/image/torch_opinfo.py --log /zlocm/opinfo.jsonl'
  step "Triton in $image"; tools/run.sh "$image" bash -c 'cd /tmp && python /zlocm/tests/image/triton_ops.py'
  step "torch.compile in $image"
  tools/run.sh "$image" bash -c 'cd /tmp && python /zlocm/tests/image/torch_compile.py 2>&1 |
    grep -vE "^(E[0-9]+ .*select_algorithm|  triton_|Autotune|AUTOTUNE|SingleProcess|\{)"; exit ${PIPESTATUS[0]}'
  if [[ -n ${ZLOCM_NCCL:-} ]]; then
    step "torch.distributed on RCCL in $image"; tools/run.sh "$image" python -W ignore /zlocm/tests/image/torch_rccl.py
  fi
  # aiter's modules (built at first use, minutes each) kept in target/aiter-jit.
  mkdir -p target/aiter-jit
  step "aiter kernels in $image"
  ZLOCM_LOG=off tools/run.sh -v "$root/target/aiter-jit:/aiterjit" -e AITER_JIT_DIR=/aiterjit "$image" bash -c \
    'cd /tmp && python /zlocm/tests/image/aiter_asm.py 2>&1 | grep -v "^\[aiter\]"; exit ${PIPESTATUS[0]}'
  if [[ -n ${ZLOCM_MODEL:-} ]]; then
    # Each file mounted as what it links to: a Hugging Face snapshot's files are links into ../../blobs.
    model=()
    for f in "$ZLOCM_MODEL"/*; do model+=(-v "$(readlink -f "$f"):/zlocm/model/$(basename "$f"):ro"); done
    step "sglang decode in $image"; ZLOCM_LOG=off tools/run.sh "${model[@]}" "$image" bash -c \
      'cd /tmp && python /zlocm/tests/image/sglang_decode.py /zlocm/model'
  fi
  step "hipblaslt_ext in $image"; tools/run.sh "$image" bash -c '/opt/rocm/llvm/bin/clang++ -std=c++17 -O1 \
    -D__HIP_PLATFORM_AMD__ -I/opt/rocm/include /zlocm/tests/image/hipblaslt_ext.cpp -L/opt/rocm/lib -lhipblaslt \
    -lamdhip64 -Wl,-rpath,/opt/rocm/lib -o /tmp/hipblaslt_ext && /tmp/hipblaslt_ext'
  step "rocALUTION on rocSPARSE in $image"; tools/run.sh "$image" bash -c '/opt/rocm/llvm/bin/clang++ -std=c++17 -O1 \
    -I/opt/rocm/include /zlocm/tests/image/rocalution_solve.cpp -L/opt/rocm/lib -lrocalution -Wl,-rpath,/opt/rocm/lib \
    -o /tmp/rocalution_solve && /tmp/rocalution_solve'
  for arch in gfx950 gfx1250; do
    step "hipLink as $arch in $image"; ZLOCM_ARCH=$arch tools/run.sh "$image" bash -c "set -e; cd /tmp
      for p in kernel device; do /opt/rocm/bin/hipcc -O3 -fgpu-rdc --cuda-device-only -emit-llvm -c \\
        --offload-arch=$arch -o \$p.bc /zlocm/tests/image/hip_link_\$p.hip; done
      /opt/rocm/bin/hipcc -O1 -o hip_link /zlocm/tests/image/hip_link.cpp && ./hip_link kernel.bc device.bc"
  done
fi
step "all passed"
