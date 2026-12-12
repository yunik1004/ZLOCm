# Development

## Requirements

- Rust 1.85 or newer, and a C compiler (`cc`) to link the library.
- For the CUDA tests: an NVIDIA GPU and driver (`libcuda.so.1`). Without one they pass without testing anything.
- For running ROCm images: Docker with the NVIDIA container toolkit's CDI devices (`--device nvidia.com/gpu=all`)
  and a ROCm image. The examples call it `IMAGE` (one with ROCm 7.2.4 and torch 2.11);
  scripts that need one take it as an argument or from `ZLOCM_IMAGE`.

## Build

```
cargo build                    # every crate
tools/build-hip.sh             # target/zlocm/libamdhip64.so.7 (release; --debug for a debug build)
tools/build-blas.sh            # target/zlocm/libhipblas.so.3 and libhipblaslt.so.1
tools/build-rccl.sh            # target/zlocm/librccl.so.1
tools/build-ptxcompiler.sh     # target/zlocm/libnvptxcompiler.so (CUDA's static nvPTXCompiler made shared)
```

These scripts are the only way to get usable libraries: `cargo build` produces the static libraries they link
(see "Symbols and versions" in [ARCHITECTURE.md](ARCHITECTURE.md)).

## Run a ROCm image on zlocm

```
tools/run.sh IMAGE python -c "import torch; print(torch.cuda.get_device_name())"
```

`tools/run.sh` builds the libraries and mounts them over every `libamdhip64.so*`, `libhipblas.so*`,
`libhipblaslt.so*` and `librccl.so*` in the image (ROCm's, torch's and triton's copies). It also mounts the host's cuBLAS and cuBLASLt
and `tests/` (at `/zlocm/tests`), then runs the command with the GPU.

| variable | values |
|---|---|
| `ZLOCM_LOG` | `unimplemented` (default): each unimplemented function once; `trace`: every call; `off` |
| `ZLOCM_ARCH` | the architecture devices report: `gfx950` (default) or `gfx1250` |
| `ZLOCM_CACHE` | the directory of compiled kernels (`~/.cache/zlocm` by default, mounted into the container), or `off` |
| `ZLOCM_NCCL` | the host's libnccl.so.2 that `tools/run.sh` mounts (none by default: then RCCL calls fail, saying so); in the container or on the host, the NCCL librccl loads (else the `nvidia-nccl` wheel beside torch, else the loader's path) |
| `ZLOCM_GLOBAL_LDS` | `1`: every kernel's LDS in global memory, as a kernel needing more than a block can have runs (for tests) |
| `ZLOCM_MODEL` | for `tools/test.sh --image`: a Hugging Face model's directory sglang decodes with (Qwen2.5-0.5B-Instruct) |
| `ZLOCM_COMPILE_THREADS` | threads compiling a kernel's functions at once (nvPTXCompiler), the cores up to 8 by default |
| `ZLOCM_CUBLAS`, `ZLOCM_CUBLASLT` | the host's libcublas and libcublasLt that `tools/run.sh` mounts (from `/usr/local/cuda/lib64` by default); in the container, the paths libhipblas and libhipblaslt load |

A kernel whose compilation takes more than 10 seconds says so on stderr (`zlocm: kernel ...: ... compiled by CUDA
in ... s (cached)`); the next process loads it from the cache. Delete the directory to empty it; entries of old
translations are not removed by themselves.

## Find what to implement next

Run the workload and read the log: the first `zlocm: unimplemented <name>` before a failure is the next function.
To see everything a workload calls:

```
ZLOCM_LOG=trace tools/run.sh IMAGE python script.py 2>&1 | grep '^zlocm:' | sort | uniq -c | sort -rn
```

## Implement a HIP function

1. Print its generated signature: `tools/sig.py hipFoo`.
2. Write `hipFoo(...)` with that signature in the module of its area under `crates/zlocm-hip/src/imp/` (`device`,
   `context`, `memory`, `stream`, ...). A pointer to one value that must not be null (an output, or a struct read)
   is taken as `Option<&mut T>` / `Option<&T>` (`entry::FromC` converts it): `let Some(p) = p else { return
   hipErrorInvalidValue };`, then plain reads and writes. Without raw pointer or handle arguments left, it is a
   `pub fn`; otherwise `pub unsafe fn`. Use the helpers in `imp/ctx.rs`:
   `ctx::bind()` for the driver with the current device's context made current, `cu!` for a CUDA call whose
   error is returned, `tri!` for a `Result<_, hipError_t>`.
3. Add the name to the list in `crates/zlocm-hip/src/lib.rs`: `tools/implement.py hipFoo`. The macro fails to
   compile if the name is not an exported declaration, and if the signatures differ (beyond those Options).
4. Add a test to `tests/integration/hip_cuda.rs`, or to `tests/unit/zlocm-hip/` when no GPU is involved.
5. A CUDA driver function not yet loaded goes into the `driver!` list in `crates/zlocm-cuda/src/lib.rs`, with
   its exported symbol name (`cuMemAlloc_v2`, not the header's `cuMemAlloc`).

Exports no header declares are written by hand in `crates/zlocm-hip/src/extra.rs`.

## Without Docker

A Python environment with a ROCm torch wheel runs on zlocm too, with no ROCm installed:

```
uv venv VENV && uv pip install --python VENV/bin/python --index-url https://download.pytorch.org/whl/rocm7.2 torch
tools/check-compat.sh VENV       # every symbol its ROCm libraries export, zlocm's builds of them do
tools/install-host.sh VENV       # each of them moved to <file>.rocm and linked to zlocm's build
export ZLOCM_PTXCOMPILER=...     # the path install-host.sh prints
uv pip install --python VENV/bin/python nvidia-nccl-cu13    # NCCL, for torch.distributed
VENV/bin/python tests/image/torch_ops.py
```

Links, not `LD_LIBRARY_PATH` or `LD_PRELOAD`: torch finds its bundled copies through its RPATH first, and the
loader would then load two. `tools/install-host.sh --undo VENV` puts ROCm's back. Checked so: torch 2.10 (ROCm 7.0),
2.13 (7.1) and 2.14.1 (7.2). ROCm 6 is out of reach: its runtime and libraries predate gfx950.

## Kernels

```
target/release/zlocm ptx FILE KERNEL [SM]     # the PTX of one gfx950 kernel in FILE (code object or binary)
target/release/zlocm coverage FILE...         # how many kernels translate, and why the others do not
target/release/zlocm check FILE...            # coverage, plus each translation assembled by ptxas
target/release/zlocm precompile FILE...       # compile the shared functions of FILE's kernels into the cache
tools/gen-isa.sh [IMAGE]                      # regenerate the gfx950 opcode tables from the image's llvm-mc
tests/data/build.sh [IMAGE]                   # recompile tests/data/kernels/*.hip with the image's hipcc
```

`zlocm coverage` translates on every core (`ZLOCM_THREADS` to limit it: a whole library needs about 2 GB of memory
per thread) and writes nothing. Over a whole library it runs inside the image (mount `target/release/zlocm`) or on a
copy of the library. `ZLOCM_VERBOSE=1` prints each failing kernel's name, and where translation time goes (a
histogram and the slowest kernels, with their PTX size).

`zlocm precompile` fills `~/.cache/zlocm` with the functions that kernels compile apart (torch's dtype-casting
functions: about 600 MB for libtorch_hip.so, a few minutes of ptxas each), so that no process pays for them. It
needs as much memory as ptxas does: run it in a memory-capped scope. `ZLOCM_MAX_KIB` leaves out larger functions;
`ZLOCM_LIST_ONLY=DIR` lists those left to compile and writes their PTX to DIR.

Functions and kernels over 16,000 lines of PTX are cut into pieces (`ZLOCM_RUN_LINES` sets the length). After
changing the translation, `cargo test -p zlocm-ptx` checks that every test kernel cut in pieces of 7 and 40 lines is
the uncut code once the pieces are put back, and `tools/test.sh` runs the kernel tests with pieces of 7 lines. Run
new kernel code on the GPU under `compute-sanitizer --tool memcheck` first (`ZLOCM_CACHE=off`): it reports a bad
access as an error instead of faulting the GPU.

Debugging a kernel that runs but computes the wrong thing, in `tools/run.sh`:

- `ZLOCM_DUMP=DIR` writes each code object (`<hash>.co`) and each kernel's PTX (`<hash>-<name prefix>-<name hash>.ptx`, the full
  name on its first line). Disassemble with the image's `llvm-objdump -d`.
- `ZLOCM_TRACE='[KERNEL_PART@]PC:REG,REG;...'` prints the registers (`v<n>`, `s<n>`, `exec`, `vcc`) of every
  active lane before the instruction at code-object address `PC` (hex, as `llvm-objdump` shows it).
- `ZLOCM_DOCKER_ARGS="-v /usr/local/cuda:/usr/local/cuda:ro"` lets the container run the host's
  `compute-sanitizer`, which finds misaligned and out-of-bounds accesses of translated kernels.
- A feature kernel in `tests/data/kernels/features.hip` with its test in `tests/integration/hip_features.rs`
  reproduces an instruction group in isolation.

## Regenerate the bindings

```
tools/bindgen.sh [IMAGE]
```

rewrites `src/hip.rs` and `exports.txt` of `crates/zlocm-hip-sys`, and `src/blas.rs` and the two export lists of
`crates/zlocm-blas-sys`, from the image's ROCm. All are generated: do not edit them by hand. After a ROCm upgrade,
check what changed in the export lists.

hipBLAS functions that forward to cuBLAS are generated: `tools/gen-hipblas.py` reads `blas.rs` and the CUDA
toolkit's `cublas_api.h` and rewrites `crates/zlocm-blas/src/forward.rs` and the `hipblas` list of
`blas_entry_points!` in `crates/zlocm-blas/src/lib.rs`. Do not edit `forward.rs`; a function the script cannot pair
is written by hand in `hipblas.rs` or `more.rs` (which it then leaves out). A hipBLASLt function is written in
`crates/zlocm-blas/src/hipblaslt.rs` with the generated signature and listed in its `blas_entry_points!`; a
`hipblaslt_ext` C++ function is written in `ext.rs` under its mangled name, listed in the macro's last list.

## Tests

```
tools/test.sh                          # fmt, clippy -D warnings, unit + CUDA tests, export check
tools/test.sh --image IMAGE            # also the torch tests and tests/image/hipblaslt_ext.cpp in IMAGE
```

| where | what | needs |
|---|---|---|
| `tests/unit/<crate>/` | unit tests, each compiled as its module's `tests` module: profiles, bundle parsing, entry semantics, registration, error names | nothing |
| `tests/integration/hip_cuda.rs` | the HIP API on this machine's CUDA driver: properties, copies, streams, events, pointers | NVIDIA GPU (else skipped) |
| `tests/integration/hip_kernels.rs`, `hip_features.rs`, `hip_trap.rs` | hipcc-compiled kernels (`tests/data`) translated and run, against the CPU: indexing, divergence, shuffles, DPP, packed math, division, LDS atomics, occupancy, traps (`hip_trap.rs` faults the GPU, so it runs only with `ZLOCM_FAULT_TESTS=1`) | NVIDIA GPU (else skipped) |
| `tests/integration/hip_matrix.rs` | gfx950 kernels (`tests/data/kernels/matrix.hip`) against the CPU: 24 MFMA forms and a chain, buffer loads / stores / atomics, integer dot products, lane swaps, transposing LDS reads, bf16 packing, LDS bounds, kernel subroutines, disabled buffers, large argument blocks | NVIDIA GPU (else skipped) |
| `tests/integration/blas.rs` | zlocm's hipBLAS on this machine's cuBLAS against the CPU: double and complex GEMM, half-precision strided batched GemmEx, trsm, batched LU solve, handles and statuses, forwarded and looped batched functions, LAPACK-style functions, triangular inverses, half dots, math modes | NVIDIA GPU and cuBLAS (else skipped) |
| `tests/integration/blaslt.rs` | zlocm's hipBLASLt on this machine's cuBLASLt against the CPU: fp32 with a transpose, bf16 strided batches with a bias epilogue, attribute conversions, matrix transforms, the extension operations | NVIDIA GPU and cuBLASLt (else skipped) |
| `tests/image/check_exports.sh` | the linked libraries' symbols (and libamdhip64's versions) against their export lists | `cc`, binutils |
| `tests/image/torch_smoke.py` | torch in a ROCm image: device discovery, host <-> device copies | Docker, GPU, image |
| `tests/image/torch_ops.py` | torch operations on translated kernels, hipBLASLt and hipBLAS against the CPU | Docker, GPU, image |
| `tests/image/hipblaslt_ext.cpp` | hipblaslt_ext's C++ API built against the image's header: Gemm, GroupedGemm with device arguments, algorithm functions, moves, deletion through the base class | Docker, GPU, image |

Layout and how to add a test file: [tests/README.md](../tests/README.md).

## Working with images

- Images are tens of GB and hold thousands of code objects (an image's gfx950 objects alone are about 35 GB
  uncompressed). Check free space (`df -h`) before extracting from a whole image, and never write a disassembly
  per code object to disk: process one object at a time and keep only the result.
- Containers run as root, so files they write into a mounted directory are root's. Have the container `chown`
  them (`tools/bindgen.sh` does), or delete them through a container.
- Extract code objects with `zlocm extract OUT LIST` (paths in `LIST`, one per line): it writes each object of a
  known architecture once, by content hash, with `OUT/index.tsv` saying where each came from.
