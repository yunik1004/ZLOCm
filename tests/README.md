# Tests

All of zlocm's tests, run by `tools/test.sh` (what it runs, in which modes: "Tests" in
[DEVELOPMENT.md](../docs/DEVELOPMENT.md)).

## `unit/<crate>/<module>.rs`

Unit tests of one module, private items included (profiles, bundle parsing, instruction decoding, translation, entry
semantics, registration, error names), compiled as that module's `tests` module (`unit/zlocm-ptx/common.rs` holds
helpers the zlocm-ptx tests share): the module declares `#[cfg(test)] #[path = "..."] mod tests;` at its end. A new file
goes to `unit/<crate>/` at the module's path under `src/` (`src/imp/mod.rs` → `imp.rs`). They need nothing; `cargo test`
runs them.

`unit/zlocm-ptx/lib.rs` holds the census tests: `every_gfx950_opcode_translates`, `every_gfx1250_opcode_translates`,
`every_gfx950_form_translates` and `every_gfx1250_form_translates` translate each line of `data/<arch>/opcodes.txt`
(one instruction of each opcode) and `data/<arch>/forms.txt` (every form the opcodes' encodings reach) as the only
instruction of a kernel, and list those that do not translate, with why. `every_gfx950_form_assembles` and
`every_gfx1250_form_assembles` assemble each form's translation with the ptxas `ZLOCM_PTXAS` names (for sm_86), and
pass trivially without it.

## `integration/`

Public API tests on this machine's CUDA driver, each a `[[test]]` target of its crate's `Cargo.toml` (the target
name in parentheses: `cargo test -p zlocm-hip --test runtime`). Without an NVIDIA GPU they return early, so
`cargo test` passes anywhere.

| file | crate (target) | what |
|---|---|---|
| `hip_cuda.rs` | zlocm-hip (`cuda`) | the HIP API: properties, attributes, copies, streams, events, pointers |
| `hip_runtime.rs` | zlocm-hip (`runtime`) | the HIP runtime beyond plain allocation and launches: copies, managed and virtual memory, pools, streams and their waits on a value (masked, unsigned), graphs, modules, cooperative launches |
| `hip_kernels.rs`, `hip_features.rs` | zlocm-hip (`kernels`, `features`) | hipcc-compiled kernels (`data/`) translated and run, against the CPU: indexing, divergence, shuffles, DPP, packed math, division, LDS atomics, occupancy |
| `hip_matrix.rs` | zlocm-hip (`matrix`) | gfx950 kernels (`data/kernels/matrix.hip`) against the CPU: 24 MFMA forms and a chain, buffer loads / stores / atomics, disabled buffers, integer dot products, lane swaps, transposing LDS reads, bf16 packing, LDS bounds, kernel subroutines, large argument blocks |
| `hip_valu.rs` | zlocm-hip (`valu`) | vector ALU instructions no builtin reaches (`data/kernels/valu.hip`, inline assembly) against the CPU: SAD, cube map, byte packing, normalized conversions, 16-bit ops with their op_sel and high-half rules |
| `hip_valu12.rs` | zlocm-hip (`valu12`) | GFX12-era and packed vector instructions (`valu12.hip`), one per kernel: 16-bit and bf16 arithmetic, IEEE minimum / maximum, lane permutations, relative moves, table lookups; those gfx950 has on both architectures, the rest as gfx1250 |
| `hip_convert.rs` | zlocm-hip (`convert`) | small-float conversions (`convert.hip`) bit for bit against a CPU model of ROCm's (`amd_hip_ocp_host.hpp`): stochastic rounding, packs of 8 to 32 values, gfx1250's FP8 and E5M3 |
| `hip_scalar.rs` | zlocm-hip (`scalar`) | scalar instructions (`scalar.hip`): lane masks, SGPR indexing, MODE's rounding and denormal fields, hardware registers, fork and join, scalar scratch and atomics, GFX12's scalar float and program control |
| `hip_memory.rs` | zlocm-hip (`memory`) | memory instructions (`memory.hip`): LDS read-modify-writes, exchanges and permutes, transposing reads, 64-bit and conditional atomics, typed and swizzled buffers (gfx950), gfx1250's LDS barriers, monitored, cluster, add-tid and block loads |
| `hip_matrix2.rs` | zlocm-hip (`matrix2`) | matrix instructions beyond `hip_matrix.rs` (`matrix2.hip`): gfx950's MFMAs with ABID and CBSZ 0 and f64 MFMAs negating by BLGP; gfx1250's GFX12 4-bit and sparse WMMAs, sparse WMMAs with INDEX_KEY 1, a reserved f8f6f4 format, block-scaled and clamped WMMAs, null A; kernels with a dynamic stack (recursion, variable-size arrays) and the stack size limit on both |
| `hip_managed.rs` | zlocm-hip (`managed`) | `__managed__` variables (`managed.hip`) registered as hipcc's host code registers them, read and written from the host and by a kernel |
| `hip_trap.rs` | zlocm-hip (`trap`) | a trap aborts the kernel and the next synchronization fails. Its own process, as a trap breaks the context; runs only with `ZLOCM_FAULT_TESTS=1`, as the fault may take down other work on the GPU |
| `blas.rs` | zlocm-blas (`blas`) | hipBLAS on cuBLAS against the CPU: double and complex GEMM, half-precision strided batched GemmEx, trsm, batched LU solve, forwarded and looped batched functions, LAPACK-style functions, triangular inverses, half dots, handles, statuses, math modes; skipped without cuBLAS |
| `blaslt.rs` | zlocm-blas (`blaslt`) | hipBLASLt on cuBLASLt against the CPU: GEMMs with transposes, batches and epilogues, attributes and their refusals, matrix transforms, the extension operations, the benchmark client's values and `matmulIsTuned`; skipped without cuBLASLt |
| `rccl.rs` | zlocm-rccl (`rccl`) | RCCL on NCCL, one rank: collectives, all-reduce with bias (in and out of groups), MSCCL's and `rcclGetAlgoInfo`'s release answers; skipped without NCCL |

Helpers in `common/`:

- `mod.rs` (as `mod common`): code objects, device memory and launches through zlocm's HIP;
- `num.rs`: number formats and deterministic data;
- `cuda.rs`: a context and device memory through the CUDA driver, for the hipBLAS and RCCL tests.

The last two are included with `#[path]` where `mod common` does not fit.

`hip_valu.rs` to `hip_matrix2.rs` above are the instruction tests: `tools/test.sh` runs them as gfx950 and gfx1250,
cut in pieces and with LDS in global memory (its `isa` list).

On a machine with an NVIDIA GPU, `tools/test.sh` first runs the tests of zlocm-hip and zlocm-blas (bar
`hip_trap.rs`; not `rccl.rs`, as NCCL makes CUDA calls that fail by design) under `compute-sanitizer --tool
memcheck`, and fails on any bad memory access or CUDA API error. So a test of an error checks one zlocm returns
itself (`assert_eq!(..., hipErrorInvalidValue)`), and zlocm's own code asks CUDA only questions it answers without
an error (`cuPointerGetAttributes`, not `cuPointerGetAttribute`, to tell host memory).

## `data/`

`kernels/*.hip`, compiled by `data/build.sh [IMAGE]` with an image's hipcc into `<arch>/<name>.co` and its
disassembly `<arch>/<name>.s`, both checked in (a source whose first line is `// arch: A B` only for those):

| file | what | tests |
|---|---|---|
| `basic.hip`, `features.hip`, `cooperative.hip` | indexing, divergence, shuffles, DPP, packed math, LDS, occupancy; cooperative launches | `hip_kernels.rs`, `hip_features.rs`, `hip_runtime.rs`, `hip_trap.rs`; the zlocm-ptx unit tests (`basic.co` holds the census tests' kernel) |
| `matrix.hip` | gfx950's MFMAs, buffers, dot products, lane swaps, transposing reads, subroutines | `hip_matrix.rs` |
| `valu.hip`, `valu12.hip`, `convert.hip`, `scalar.hip`, `memory.hip`, `matrix2.hip` | one instruction group each, mostly in inline assembly | the instruction tests above |
| `managed.hip` | `__managed__` variables and a kernel using them | `hip_managed.rs` |

`<arch>/opcodes.txt` and `<arch>/forms.txt`, the census tests' lists, are written by `tools/gen-isa.sh`, not by
`build.sh`.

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
