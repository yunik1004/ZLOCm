# Tests

All of zlocm's tests, run by `tools/test.sh` (what it runs, in which modes: "Tests" in
[DEVELOPMENT.md](../docs/DEVELOPMENT.md)).

## `unit/<crate>/<module>.rs`

Unit tests of one module, private items included (profiles, bundle parsing, instruction decoding, translation, entry
semantics, registration, error names), compiled as that module's `tests` module (`unit/zlocm-ptx/common.rs` holds
helpers the zlocm-ptx tests share): the module declares `#[cfg(test)] #[path = "..."] mod tests;` at its end. A new file
goes to `unit/<crate>/` at the module's path under `src/` (`src/imp/mod.rs` → `imp.rs`). They need nothing; `cargo test`
runs them.

## `integration/`

Public API tests on this machine's CUDA driver, each a `[[test]]` target of its crate's `Cargo.toml` (the target
name in parentheses: `cargo test -p zlocm-hip --test runtime`). Without an NVIDIA GPU they return early, so
`cargo test` passes anywhere.

| file | crate (target) | what |
|---|---|---|
| `hip_cuda.rs` | zlocm-hip (`cuda`) | the HIP API: properties, attributes, copies, streams, events, pointers |
| `hip_runtime.rs` | zlocm-hip (`runtime`) | the HIP runtime beyond plain allocation and launches: copies, managed and virtual memory, pools, streams, graphs, modules, cooperative launches |
| `hip_kernels.rs`, `hip_features.rs` | zlocm-hip (`kernels`, `features`) | hipcc-compiled kernels (`data/`) translated and run, against the CPU: indexing, divergence, shuffles, DPP, packed math, division, LDS atomics, occupancy |
| `hip_matrix.rs` | zlocm-hip (`matrix`) | gfx950 kernels (`data/kernels/matrix.hip`) against the CPU: 24 MFMA forms and a chain, buffer loads / stores / atomics, disabled buffers, integer dot products, lane swaps, transposing LDS reads, bf16 packing, LDS bounds, kernel subroutines, large argument blocks |
| `hip_trap.rs` | zlocm-hip (`trap`) | a trap aborts the kernel and the next synchronization fails. Its own process, as a trap breaks the context; runs only with `ZLOCM_FAULT_TESTS=1`, as the fault may take down other work on the GPU |
| `blas.rs` | zlocm-blas (`blas`) | hipBLAS on cuBLAS against the CPU: double and complex GEMM, half-precision strided batched GemmEx, trsm, batched LU solve, forwarded and looped batched functions, LAPACK-style functions, triangular inverses, half dots, handles, statuses, math modes; skipped without cuBLAS |
| `blaslt.rs` | zlocm-blas (`blaslt`) | hipBLASLt on cuBLASLt against the CPU: GEMMs with transposes, batches and epilogues, attributes and their refusals, matrix transforms, the extension operations; skipped without cuBLASLt |
| `rccl.rs` | zlocm-rccl (`rccl`) | RCCL on NCCL, one rank; skipped without NCCL |

Helpers in `common/`:

- `mod.rs` (as `mod common`): code objects, device memory and launches through zlocm's HIP;
- `num.rs`: number formats and deterministic data;
- `cuda.rs`: a context and device memory through the CUDA driver, for the hipBLAS and RCCL tests.

The last two are included with `#[path]` where `mod common` does not fit.

On a machine with an NVIDIA GPU, `tools/test.sh` first runs the tests of zlocm-hip and zlocm-blas (bar
`hip_trap.rs`; not `rccl.rs`, as NCCL makes CUDA calls that fail by design) under `compute-sanitizer --tool
memcheck`, and fails on any bad memory access or CUDA API error. So a test of an error checks one zlocm returns
itself (`assert_eq!(..., hipErrorInvalidValue)`), and zlocm's own code asks CUDA only questions it answers without
an error (`cuPointerGetAttributes`, not `cuPointerGetAttribute`, to tell host memory).

## `data/`

`kernels/*.hip`, compiled by `data/build.sh [IMAGE]` with an image's hipcc into `<arch>/<name>.co` and its
disassembly `<arch>/<name>.s`, both checked in.

## `image/`

Tests of the built libraries, and in ROCm images (`tools/run.sh` mounts this directory at `/zlocm/tests`):

| file | what | needs |
|---|---|---|
| `check_exports.sh` | the linked libraries' symbols, and libamdhip64's versions, against their export lists | `cc`, binutils |
| `torch_smoke.py` | torch: device discovery, host <-> device copies | image |
| `torch_ops.py` | torch operations on translated kernels, hipBLASLt and hipBLAS, against the CPU | image |
| `torch_opinfo.py` | every operator of torch's OpInfo database against the CPU, forward and backward, each result a line of `target/opinfo.jsonl`; `stubs/` holds the one module of torch's test tools the image lacks | image |
| `triton_ops.py` | Triton kernels compiled at run time: math, reductions, `tl.dot`, scaled fp8 / fp4 dots, attention | image |
| `torch_compile.py` | torch.compile: Inductor's Triton kernels and max-autotune | image |
| `torch_rccl.py` | torch.distributed on RCCL, one rank | image, `ZLOCM_NCCL` |
| `aiter_asm.py` | aiter's assembly kernels and its skinny FP8 GEMM against the CPU (its modules kept in `target/aiter-jit`) | image |
| `sglang_decode.py` | an LLM's decode in sglang against the model on the CPU | image, `ZLOCM_MODEL` |
| `hipblaslt_ext.cpp` | hipblaslt_ext's C++ API, compiled with the image's clang against its header: Gemm, GroupedGemm with device arguments, algorithm functions, moves, deletion through the base class | image |
| `hip_link.cpp`, `hip_link_kernel.hip`, `hip_link_device.hip` | bitcode of two pieces linked by `hipLinkComplete`, for gfx950 and gfx1250 | image |
