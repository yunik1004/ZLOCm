# Development

How the pieces fit is in [ARCHITECTURE.md](ARCHITECTURE.md); the rules every change follows are in
[AGENTS.md](../AGENTS.md).

## Requirements

- Rust 1.88 or newer, a C compiler (`cc`), binutils (`nm`, `readelf`) and Python 3.
- For the GPU tests: an NVIDIA GPU and driver (`libcuda.so.1`). Without one they pass without testing anything.
- The CUDA toolkit (`/usr/local/cuda`), for cuBLAS and cuBLASLt, `ptxas` (`zlocm check`, `zlocm precompile`),
  `compute-sanitizer` (`tools/test.sh`) and `libnvptxcompiler_static.a` (`tools/build-ptxcompiler.sh`). Each step
  that lacks its part is skipped or says so.
- For running ROCm images: Docker with the NVIDIA container toolkit's CDI devices (`--device nvidia.com/gpu=all`)
  and a ROCm image. The examples call it `IMAGE` (one with ROCm 7.2.4 and torch 2.11); scripts take it as an
  argument, the generators also from `ZLOCM_IMAGE`.

## Build

```
cargo build                            # every crate
tools/build-hip.sh                     # target/zlocm/libamdhip64.so.7 (release; --debug for a debug build)
tools/build-blas.sh                    # target/zlocm/libhipblas.so.3 and libhipblaslt.so.1
tools/build-rccl.sh                    # target/zlocm/librccl.so.1
tools/build-ptxcompiler.sh             # target/zlocm/libnvptxcompiler.so (CUDA's static nvPTXCompiler made shared)
cargo build --release -p zlocm-tools   # target/release/zlocm, the command line tool
```

The build scripts are the only way to get usable libraries: `cargo build` produces the static libraries they link
(see "Symbols and versions" in [ARCHITECTURE.md](ARCHITECTURE.md)).

## Run a ROCm image on zlocm

```
tools/run.sh [-v VOLUME | -e VAR[=VALUE]]... IMAGE COMMAND...
tools/run.sh IMAGE python -c "import torch; print(torch.cuda.get_device_name())"
```

`tools/run.sh` builds the libraries and mounts them over every `libamdhip64.so*`, `libhipblas.so*`,
`libhipblaslt.so*` and `librccl.so*` in the image (ROCm's, torch's and triton's copies), and `tools/rocminfo` and
`tools/offload-arch` over the image's (which read the KFD driver a CUDA machine lacks). It also mounts the host's
cuBLAS and cuBLASLt, NCCL when `ZLOCM_NCCL` names it, nvPTXCompiler when the CUDA toolkit has it, the kernel cache,
and `tests/` (at `/zlocm/tests`), then runs the command with the GPU. `-v` and `-e` are passed to `docker run`:
more mounts, and the variables it does not pass on by itself (below).

## Environment variables

| variable | read by | values |
|---|---|---|
| `ZLOCM_LOG` | every library | `unimplemented` (default): each unimplemented function and each warning once; `trace`: every call and every failure; `off` |
| `ZLOCM_ARCH` | libamdhip64, libhipblaslt, `tools/rocminfo`, `tools/offload-arch`, `zlocm` | the architecture devices report and `zlocm` translates for: `gfx950` (default) or `gfx1250` |
| `ZLOCM_CACHE` | libamdhip64, `zlocm precompile`; `tools/run.sh` | the directory of compiled kernels (`$XDG_CACHE_HOME/zlocm`, else `~/.cache/zlocm`), or `off`; for `tools/run.sh`, the host directory to mount (`~/.cache/zlocm` by default) |
| `ZLOCM_PTXCOMPILER` | libamdhip64 | `libnvptxcompiler.so`: kernels with large functions compile in parts (`tools/run.sh` mounts it) |
| `ZLOCM_COMPILE_THREADS` | libamdhip64 | threads compiling a kernel's parts at once: the cores up to 8 by default |
| `ZLOCM_GLOBAL_LDS` | libamdhip64 | `1`: every kernel's LDS in global memory, the way a kernel that needs more LDS than a block can have runs (for tests) |
| `ZLOCM_SPLIT_BYTES` | libamdhip64, `zlocm` | PTX of a kernel's functions above which it is made in parts (4 MiB; the tests set 0) |
| `ZLOCM_RUN_LINES` | libamdhip64, `zlocm` | lines of PTX above which code is cut in pieces (16,000; the tests set 7) |
| `ZLOCM_DUMP` | libamdhip64 | a directory to write each code object and each kernel's PTX to (in `tools/run.sh`, a host directory) |
| `ZLOCM_TRACE` | libamdhip64, `zlocm` | `[KERNEL_PART@]PC:REG,REG;...`: registers printed before instructions (see Kernels) |
| `ZLOCM_CUBLAS`, `ZLOCM_CUBLASLT` | libhipblas, libhipblaslt; `tools/run.sh` | the libcublas and libcublasLt to load; for `tools/run.sh`, the host's to mount (`/usr/local/cuda/lib64` by default) |
| `ZLOCM_NVIDIA_LIBS` | libhipsolver, librocsparse, libMIOpen, libhipsparselt and the other math libraries; set by `tools/run.sh`; read by `tools/bindgen.sh` | colon-separated directories searched first for NVIDIA's libraries (cuSOLVER, cuSPARSE, cuDNN, cuSPARSELt, cuFFT, cuRAND, ...), before the loader's path and `/usr/local/cuda/lib64`; cuDNN and cuSPARSELt are not in the CUDA toolkit, so libMIOpen and libhipsparselt are replaced only when it names their directories (`tools/bindgen.sh` reads cuSPARSELt's header from the `include` beside its directory) |
| `MIOPEN_FIND_MODE` | libMIOpen | new convolution descriptors' find mode, as MIOpen's: `NORMAL`/`1`, `FAST`/`2`, `HYBRID`/`3`, `DYNAMIC_HYBRID`/`5` (the default), `TRUST_VERIFY`/`6`, `TRUST_VERIFY_FULL`/`7`; normal and trust-verify modes benchmark cuDNN's algorithms in Find |
| `ZLOCM_NCCL` | librccl; `tools/run.sh`, `tools/test.sh` | the libnccl.so.2 to load (else the `nvidia-nccl` wheel beside torch, else the loader's path); for the scripts, the host's to mount (none by default: then RCCL calls fail, saying so) |
| `ROCSPARSE_DEBUG`, `ROCSPARSE_DEBUG_ARGUMENTS_VERBOSE`, `ROCSPARSE_DEBUG_KERNEL_LAUNCH`, `ROCSPARSE_DEBUG_FORCE_HOST_ASSERT`, `ROCSPARSE_DEBUG_WARNINGS`, `ROCSPARSE_ROCTX` | librocsparse | `1`: the switch's start value, as rocSPARSE's (`rocsparse_state_debug*`, `rocsparse_state_roctx`); zlocm logs by `ZLOCM_LOG` alone |
| `ZLOCM_IMAGE` | `tools/bindgen.sh`, `tools/gen-isa.sh`, `tests/data/build.sh`, `crates/zlocm-fft/hip/build.sh` | the ROCm image, where none is given |
| `ZLOCM_DOCKER_ARGS` | `tools/run.sh` | more `docker run` arguments |
| `ZLOCM_MODEL` | `tools/test.sh --image` | a Hugging Face model's directory sglang decodes with (Qwen2.5-0.5B-Instruct) |
| `HIPBLASLT_BENCH_PERF`, `HIPBLASLT_BENCH_PERF_ALL` | libhipblaslt | set: each matmul records the benchmark client's values (`hipblasltGet*Granularity`, `hipblasltGetCUs`, ...), as hipBLASLt's do |
| `HIPFFTW_BYTE_SIZE_LIMIT_PINNED_HOST_ALLOC`, `HIPFFTW_BYTE_SIZE_LIMIT_PAGEABLE_HOST_ALLOC` | libhipfftw | bytes up to which `fftw_malloc` gives page-locked, then pageable, host memory (unlimited by default), as hipFFTW's |
| `HIPFFTW_LOG_EXCEPTIONS` | libhipfftw | a positive number: each failure described on stderr, as hipFFTW's |
| `ROCBLAS_LAYER` | librocblas | rocBLAS's logging layers, added: 1 trace, 2 bench, 4 profile, 8 zlocm's internal notes |
| `ROCBLAS_LOG_PATH`, `ROCBLAS_LOG_TRACE_PATH`, `ROCBLAS_LOG_BENCH_PATH`, `ROCBLAS_LOG_PROFILE_PATH` | librocblas | the files the layers write to (the layer's own, else `ROCBLAS_LOG_PATH`), else standard error |
| `ROCBLAS_DEVICE_MEMORY_SIZE` | librocblas | a handle's device memory in bytes, which it then does not grow (128 MiB by default, growing) |
| `ROCBLAS_STREAM_ORDER_ALLOC` | librocblas | `1`: handles allocate their device memory on their stream |
| `ROCBLAS_DEFAULT_ATOMICS_MODE` | librocblas | `1`: new handles allow atomics (cuBLAS's atomics mode) |
| `ROCBLAS_CHECK_NUMERICS` | librocblas | new handles' numerics checks, added: 1 info, 2 warn, 4 fail, 8 NaN and infinity only |
| `ROCSOLVER_LAYER`, `ROCSOLVER_LEVELS` | librocsolver, read by `rocsolver_log_begin` | rocSOLVER's logging layers, added (1 trace, 2 bench, 4 profile), and its maximum depth (1) |
| `ROCSOLVER_LOG_PATH`, `ROCSOLVER_LOG_TRACE_PATH`, `ROCSOLVER_LOG_BENCH_PATH`, `ROCSOLVER_LOG_PROFILE_PATH` | librocsolver | the files the layers write to (the layer's own, else `ROCSOLVER_LOG_PATH`), else standard error |
| `ZLOCM_ROCSOLVER_TEST_CALLS` | zlocm-rocsolver's tests | a file each test appends the names of the rocSOLVER functions it calls to (to check that the tests call every one) |
| `ZLOCM_FAULT_TESTS` | the tests | `1`: also run the trap test, which faults the GPU (on a GPU nothing else uses) |
| `ZLOCM_THREADS` | `zlocm coverage`, `check`, `precompile` | threads to work on (one per core by default) |
| `ZLOCM_VERBOSE` | `zlocm coverage`, `check` | print failing kernels and where translation time goes |
| `ZLOCM_PTXAS` | the translation tests (`zlocm-ptx`) | a ptxas that assembles every instruction form's translation (`tools/test.sh` sets it when ptxas is at hand) |
| `ZLOCM_PTXAS_MIB` | `zlocm check`, `precompile` | memory ptxas runs may use together (three quarters of the available by default) |
| `ZLOCM_SM`, `ZLOCM_MAX_KIB`, `ZLOCM_LIST_ONLY` | `zlocm precompile` | target (86 by default); leave out larger functions; only list those left to compile, writing their PTX to a directory |

`tools/run.sh` passes on `ZLOCM_LOG`, `ZLOCM_ARCH`, `ZLOCM_TRACE`, `ZLOCM_CACHE`, `ZLOCM_DUMP` and the libraries it
mounts; any other variable needs `-e` (`tools/run.sh -e ZLOCM_GLOBAL_LDS=1 IMAGE ...`).

A kernel whose compilation takes 10 seconds or more says so on stderr (`zlocm: kernel ...: translated in ... s, ... PTX
lines compiled by CUDA in ... s (cached)`); the next process loads it from the cache. Delete the directory to empty it;
entries of old translations are not removed by themselves.

## Find what to implement next

Run the workload and read the log: the first `zlocm: unimplemented <name>` before a failure is the next function.
To see everything a workload calls:

```
ZLOCM_LOG=trace tools/run.sh IMAGE python script.py 2>&1 | grep '^zlocm:' | sort | uniq -c | sort -rn
```

## Implement a function

### HIP

1. Print its generated signature: `tools/sig.py hipFoo`.
2. Write `hipFoo(...)` with that signature in the module of its area under `crates/zlocm-hip/src/imp/` (`device`,
   `memory`, `stream`, `graph`, `launch`, ...). A pointer to one value that must not be null (an output, or a
   struct read) is taken as `Option<&mut T>` / `Option<&T>` (`entry::FromC` converts it): `let Some(p) = p else {
   return hipErrorInvalidValue };`, then plain reads and writes. Without raw pointer or handle arguments left, it
   is a `pub fn`; otherwise `pub unsafe fn`. Use the helpers in `imp/ctx.rs` (`ctx::bind()` for the driver with
   the current device's context made current, `cu!` for a CUDA call whose error is returned, `tri!` for a
   `Result<_, hipError_t>`) and `imp/conv.rs` (pointers, streams, memory locations).
3. Add the name to the list in `crates/zlocm-hip/src/lib.rs`: `tools/implement.py hipFoo`. The macro fails to
   compile if the name is not an exported declaration, and if the signatures differ (beyond those Options).
4. Add a test: GPU behaviour in `tests/integration/hip_cuda.rs` (plain API) or `hip_runtime.rs` (copies, managed
   and virtual memory, pools, streams, graphs, cooperative launches), or `tests/unit/zlocm-hip/` when no GPU is
   involved.
5. A CUDA driver function not yet loaded goes into the `driver!` list in `crates/zlocm-cuda/src/lib.rs`, with its
   exported symbol name (`cuMemAlloc_v2`, not the header's `cuMemAlloc`).

Exports no header declares are written by hand in `crates/zlocm-hip/src/extra.rs`.

### hipBLAS and hipBLASLt

hipBLAS functions that forward to cuBLAS are generated (see Regenerate); a function the generator cannot pair is
written by hand in `crates/zlocm-blas/src/hipblas.rs` or `more.rs`, which the generator then leaves out. A hipBLASLt
function is written in `hipblaslt.rs` with the generated signature and listed in `blas_entry_points!`
(`crates/zlocm-blas/src/lib.rs`); a `hipblaslt_ext` C++ function is written in `ext.rs` under its mangled name,
listed in the macro's last list. Tests go to `tests/integration/blas.rs` or `blaslt.rs`.

### hipSPARSE and hipSPARSELt

hipSPARSE functions that forward to cuSPARSE are generated (see Regenerate); a function the generator cannot pair is
written by hand in a module of `crates/zlocm-sparse/src/` (`level1.rs`, `level23.rs`, `other.rs`, `extra.rs`,
`generic.rs`, `auxiliary.rs`), kernels in `kernels/sparse.cu`, and the generator then leaves it out (a hand-written
module must not name a forwarded function). hipSPARSELt's functions are in `crates/zlocm-sparselt/src/hipsparselt.rs`.
Tests go to `tests/integration/sparse*.rs` and `sparselt.rs`.

### rocSPARSE

A function of `crates/zlocm-rocsparse/exports-rocsparse.txt` is written in the module of its family (`level1.rs`,
`level2.rs`, `solve.rs`, `precond.rs`, `conversion.rs`, `generic.rs`, `gdescr.rs`, ...) with the generated signature's
argument types (references for pointers it writes, as `FromC` converts) and listed in that module's
`rocsparse_entry_points!`; one not declared by the header is written by hand in `extra.rs`. Kernels go to
`cu/<family>.cu` (one fat binary each, listed in `fatbins!` of `src/kernels.rs`), instantiated per type with the
`INST_*` macros of `cu/common.cuh`; nvcc compiles the changed files only, in parallel. Tests go to
`tests/integration/rocsparse_<family>.rs`, with the helpers of `common/sparse.rs` (random CSR matrices, CPU references,
one test body for the four value types).

### RCCL

`crates/zlocm-rccl/exports-rccl.txt` (written by hand) lists librccl's exports; each is defined in
`crates/zlocm-rccl/src/lib.rs`, most as `forward!` to NCCL's function of the same name (all-reduce with bias in
`bias.rs`). Tests go to
`tests/integration/rccl.rs` and `tests/image/torch_rccl.py`.

### rocFFT, hipFFT and hipFFTW

Each function is written with its generated signature in `crates/zlocm-fft/src/rocfft.rs`, `hipfft.rs` or
`hipfftw.rs` and listed in that library's `library_entry_points!` (`crates/zlocm-fft/src/lib.rs`); the transforms
themselves are `transform.rs`'s (rocFFT's model on cuFFT, `cufft.rs`), its kernels in `cu/fft.cu`. Tests go to
`tests/integration/fft_rocfft.rs`, `fft_hipfft.rs`, `fft_hipfftw.rs`, `fft_callbacks.rs` and
`tests/image/torch_fft.py`. The callback passes are `crates/zlocm-fft/hip/callbacks.hip`, whose code object
`callbacks.co` is checked in; rebuild it with `crates/zlocm-fft/hip/build.sh [IMAGE]` after changing it.

### rocRAND and hipRAND

rocRAND's functions are `crates/zlocm-rand/src/rocrand.rs`, hipRAND's `hiprand.rs` (converting to rocRAND's), each
listed in its library's `library_entry_points!` (`src/lib.rs`); generators are `generator.rs`'s, on rocRAND's
engines and kernels compiled for NVIDIA (`cu/rocrand/`, `cu/rng/`, `cu/rand.cu`), with only Sobol's direction vectors
from cuRAND (`curand.rs`). Tests go to `tests/integration/rand.rs` (against
real rocRAND's outputs in `tests/data/rand/`), `rand_curand.rs`, `rand_api.rs` and `tests/image/torch_rand.py`.

## Without Docker

A Python environment with a ROCm torch wheel runs on zlocm too, with no ROCm installed:

```
uv venv VENV && uv pip install --python VENV/bin/python --index-url https://download.pytorch.org/whl/rocm7.2 torch
tools/check-compat.sh VENV       # every API symbol its ROCm libraries export, zlocm's builds of them do
tools/install-host.sh VENV       # each of them moved to <file>.rocm and linked to zlocm's build
export ZLOCM_PTXCOMPILER=...     # the path install-host.sh prints
uv pip install --python VENV/bin/python nvidia-nccl-cu13    # NCCL, for torch.distributed
VENV/bin/python tests/image/torch_ops.py
```

Links, not `LD_LIBRARY_PATH` or `LD_PRELOAD`: torch finds its bundled copies through its RPATH first, and the loader
would then load two. `tools/install-host.sh --undo VENV` puts ROCm's back. Checked with torch 2.10 (ROCm 7.0), 2.13
(7.1) and 2.14.1 (7.2). ROCm 6 is out of reach: its runtime and libraries predate gfx950.

## Kernels

```
target/release/zlocm ptx FILE KERNEL [SM]     # the PTX of one kernel in FILE (code object or binary), for ZLOCM_ARCH
target/release/zlocm coverage FILE...         # how many kernels translate, and why the others do not
target/release/zlocm check FILE...            # coverage, plus each translation assembled by ptxas
target/release/zlocm precompile FILE...       # compile the shared functions of FILE's kernels into the cache
target/release/zlocm extract OUT LIST         # the code objects of the files in LIST, once each, by content hash
```

`zlocm coverage` translates on every core (`ZLOCM_THREADS` to limit it: a whole library needs about 2 GB of memory
per thread) and writes nothing. Over a whole library it runs inside the image (mount `target/release/zlocm`) or on a
copy of the library. `ZLOCM_VERBOSE=1` prints each failing kernel's name, and where translation time goes (a
histogram and the slowest kernels, with their PTX size).

`zlocm precompile` fills the kernel cache (`ZLOCM_CACHE`) with the functions that kernels compile apart (torch's
dtype-casting functions: about 600 MB for libtorch_hip.so, a few minutes of ptxas each), so that no process pays for
them. It needs as much memory as ptxas does: run it in a memory-capped scope.

Functions and kernels over 16,000 lines of PTX are cut into pieces. After changing the translation, `cargo test -p
zlocm-ptx` checks that every test kernel cut in pieces of 7 and 40 lines is the uncut code once the pieces are put
back, and `tools/test.sh` runs the kernel tests with pieces of 7 lines. Run new kernel code on the GPU under
`compute-sanitizer --tool memcheck` first (`ZLOCM_CACHE=off`): it reports a bad access as an error instead of
faulting the GPU.

Debugging a kernel that runs but computes the wrong thing, in `tools/run.sh`:

- `ZLOCM_DUMP=DIR` writes each code object (`<hash>.co`) and each kernel's PTX (`<hash>-<name prefix>-<name hash>.ptx`,
  `-global-lds` before `.ptx` for a translation with LDS in global memory; the full name on its first line). Disassemble
  with the image's `llvm-objdump -d`.
- `ZLOCM_TRACE='[KERNEL_PART@]PC:REG,REG;...'` prints the registers (`v<n>`, `s<n>`, `exec`, `vcc`) of every
  active lane before the instruction at code-object address `PC` (hex, as `llvm-objdump` shows it).
- `ZLOCM_DOCKER_ARGS="-v /usr/local/cuda:/usr/local/cuda:ro"` lets the container run the host's
  `compute-sanitizer`, which finds misaligned and out-of-bounds accesses of translated kernels.
- A feature kernel in `tests/data/kernels/features.hip` with its test in `tests/integration/hip_features.rs`
  reproduces an instruction group in isolation. Single instructions in inline assembly, checked against a CPU
  model, go to the instruction tests' kernel files (`valu.hip`, `valu12.hip`, `convert.hip`, `scalar.hip`,
  `memory.hip`, `matrix2.hip`; [tests/README.md](../tests/README.md)).
- `cargo test -p zlocm-ptx every_` translates every opcode and every encoded form of both architectures
  (`tests/data/<arch>/opcodes.txt`, `forms.txt`) and lists those that fail, with why.

## Regenerate

Generated files are never edited by hand; rerun their generator.

| command | rewrites | from |
|---|---|---|
| `tools/bindgen.sh [IMAGE]` | `crates/zlocm-hip-sys`: `src/hip.rs`, `exports.txt`, `api-names.txt`; `crates/zlocm-blas-sys`: `src/blas.rs`, `exports-hipblas.txt`, `exports-hipblaslt.txt`; `crates/zlocm-fft-sys/src/fft.rs` and `crates/zlocm-fft/exports-{hipfft,hipfftw,rocfft}.txt`; `crates/zlocm-rand-sys/src/rand.rs` and `crates/zlocm-rand/exports-{hiprand,rocrand}.txt`; `crates/zlocm-solver-sys/src/solver.rs` and `crates/zlocm-solver/exports-hipsolver.txt`; `crates/zlocm-rocblas-sys/src/rocblas.rs` and `crates/zlocm-rocblas/exports-rocblas.txt`; `crates/zlocm-rocsparse-sys`: `src/rocsparse.rs`, `src/cusparse.rs` (from the CUDA toolkit's `cusparse.h`), and `crates/zlocm-rocsparse/exports-rocsparse.txt`; `crates/zlocm-sparse-sys`: `src/sparse.rs` and `src/cusparselt.rs` (from cuSPARSELt's header), with `crates/zlocm-sparse/exports-hipsparse.txt` and `crates/zlocm-sparselt/exports-hipsparselt.txt`; `crates/zlocm-rocsolver-sys/src/rocsolver.rs` and `crates/zlocm-rocsolver/exports-rocsolver.txt` |
| `tools/gen-hipsparse.py [LIBCUSPARSE]` | `crates/zlocm-sparse/src/forward.rs` and the `hipsparse` list of `sparse_entry_points!` | `sparse.rs`, zlocm-rocsparse-sys's `cusparse.rs` and the functions `libcusparse.so.12` exports; checks that every enum hipSPARSE and cuSPARSE share has the same values |
| `tools/gen-hipblas.py` | `crates/zlocm-blas/src/forward.rs` and the `hipblas` list of `blas_entry_points!` | `blas.rs` and the CUDA toolkit's `cublas_api.h` |
| `tools/gen-hipsolver.py` | `crates/zlocm-solver/src/nvidia.rs` (the NVIDIA tables and the trait `Lapack`), `src/forward.rs` (the hipSOLVER functions that forward) and `tests/integration/common/solver_api.rs` | `crates/zlocm-solver-sys/src/solver.rs`, the export list, the hand-written functions of `crates/zlocm-solver/src`, and the CUDA toolkit's cuSOLVER, cuBLAS and cuSPARSE headers |
| `tools/gen-rocblas.py` | `crates/zlocm-rocblas/src/forward.rs` (the rocBLAS functions that forward to cuBLAS, loop over a batch or narrow to a `_64` form) | `crates/zlocm-rocblas-sys/src/rocblas.rs`, the export list, the hand-written functions of `crates/zlocm-rocblas/src` and `csrc`, and the CUDA toolkit's `cublas_api.h` |
| `tools/gen-rocblas-tests.py` | `tests/integration/rocblas_blas.rs` (a test per BLAS function) | `crates/zlocm-rocblas-sys/src/rocblas.rs` and the export list |
| `tools/gen-isa.sh [IMAGE]` | the gfx950 and gfx1250 opcode tables, `crates/zlocm-isa/src/tables/`; the census lists `tests/data/<arch>/opcodes.txt` (one instruction of each opcode) and `forms.txt` (every form the opcodes' encodings reach) | every opcode disassembled by the image's `llvm-mc` (`tools/gen-isa.py`, `--encodings` and `--variants` for the lists) |
| `crates/zlocm-fft/hip/build.sh [IMAGE]` | `crates/zlocm-fft/hip/callbacks.co` (gfx950 and gfx1250 in one bundle) | `crates/zlocm-fft/hip/callbacks.hip`, with the image's hipcc |
| `tests/data/rand/gen.sh IMAGE` | `tests/data/rand/*.txt` | real rocRAND's host generators (`gen.cpp`) run on the CPU in the image, with `hipstub.c` in place of the HIP runtime |
| `tests/data/build.sh [IMAGE]` | `tests/data/<arch>/*.co` and their `.s` (a source whose first line is `// arch: A B` only for those) | `tests/data/kernels/*.hip`, with the image's hipcc |

After a ROCm upgrade, check what changed in the export lists, and run the census tests on the new `opcodes.txt` and
`forms.txt`: a new opcode or form shows there.

## Tests

```
tools/test.sh                               # everything that needs no image
tools/test.sh --image IMAGE                 # also the tests in a ROCm image
ZLOCM_FAULT_TESTS=1 tools/test.sh           # also the trap test, on a GPU nothing else uses
```

`tools/test.sh` runs, stopping at the first failure:

1. `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings`;
2. with an NVIDIA GPU, zlocm-hip's, zlocm-blas's, zlocm-fft's, zlocm-rand's, zlocm-solver's, zlocm-rocblas's and
   zlocm-rocsparse's tests under `compute-sanitizer --tool memcheck`, one test thread at a time (under the sanitizer
   two threads loading modules at once deadlock in libcuda; not the trap test; not RCCL's, as NCCL makes CUDA calls
   that fail by design);
3. every crate's tests (`cargo test`);
4. zlocm-hip's kernel, feature, runtime and trap tests and the instruction tests (`valu`, `valu12`, `convert`,
   `scalar`, `memory`, `matrix2`) as gfx1250;
5. the kernel tests again: the kernel and feature tests with every function compiled apart by nvPTXCompiler
   (`ZLOCM_SPLIT_BYTES=0`, when the CUDA toolkit has it; gfx950), then the kernel, feature and instruction tests cut
   in pieces of 7 lines and with LDS in global memory, on both architectures (`hip_matrix.rs` on gfx950 only);
6. `tests/image/check_exports.sh`: the linked libraries' symbols (and libamdhip64's versions);
7. with `--image`: in the image, torch (smoke, operations, torch.fft, every OpInfo operator: hours the first time, while
   their kernels compile into the cache; results in `target/opinfo.jsonl`), Triton, torch.compile, aiter's
   kernels (its modules kept in `target/aiter-jit`), `hipblaslt_ext`'s C++ API and `hipLink` as gfx950 and
   gfx1250; torch.distributed when `ZLOCM_NCCL` is set and sglang's decode when `ZLOCM_MODEL` is.

What each test file covers and how to add one: [tests/README.md](../tests/README.md).

## Working with images

- Images are tens of GB and hold thousands of code objects (an image's gfx950 objects alone are about 35 GB
  uncompressed). Check free space (`df -h`) before extracting from a whole image, and never write a disassembly
  per code object to disk: process one object at a time and keep only the result.
- Containers run as root, so files they write into a mounted directory are root's. Have the container `chown`
  them (`tools/bindgen.sh` does), or delete them through a container.
- Extract code objects with `zlocm extract OUT LIST` (paths in `LIST`, one per line): it writes each object of a
  known architecture once, by content hash, with `OUT/index.tsv` saying where each came from.
