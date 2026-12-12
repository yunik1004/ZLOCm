# Tests

All of zlocm's tests, run by `tools/test.sh` (`--image IMAGE` adds the image tests).

| directory | what | how it is built and run |
|---|---|---|
| `unit/<crate>/<module>.rs` | unit tests of one module, private items included | the module declares `#[cfg(test)] #[path = "..."] mod tests;`; `cargo test` |
| `integration/` | public API tests on this machine's CUDA driver, skipped without an NVIDIA GPU: `hip_cuda.rs` (HIP API), `hip_kernels.rs` / `hip_features.rs` / `hip_matrix.rs` (translated kernels against the CPU), `hip_trap.rs` (its own process: a trap breaks the context), `blas.rs` / `blaslt.rs` (hipBLAS / hipBLASLt on cuBLAS / cuBLASLt), `rccl.rs` (RCCL on NCCL, one rank; skipped without NCCL); helpers in `common/` | `[[test]]` targets in the crate's `Cargo.toml`; `cargo test` |
| `data/` | `kernels/*.hip`, compiled by `data/build.sh` with an image's hipcc into `<arch>/<name>.co` and its disassembly `<name>.s` (both checked in) | `tests/data/build.sh [IMAGE]` |
| `image/` | the built library and ROCm images: `check_exports.sh` (the libraries' symbols, libamdhip64's versions), `torch_smoke.py` (torch in an image), `torch_ops.py` (torch operations against the CPU), `torch_opinfo.py` (every operator of torch's OpInfo database against the CPU, forward and backward; `stubs/` holds the one module of torch's test tools the image lacks), `triton_ops.py` (Triton kernels compiled at run time: math, reductions, `tl.dot`, scaled fp8 / fp4 dots, attention), `torch_compile.py` (torch.compile, Inductor's Triton kernels and max-autotune), `torch_rccl.py` (torch.distributed on RCCL, one rank; needs `ZLOCM_NCCL`), `aiter_asm.py` (aiter's assembly kernels and its skinny FP8 GEMM against the CPU; its modules kept in `target/aiter-jit`), `sglang_decode.py` (an LLM's decode in sglang against the model on the CPU; needs `ZLOCM_MODEL`) | `tools/test.sh`; `tools/run.sh` mounts this directory at `/zlocm/tests` |

A new unit test file goes to `unit/<crate>/` at the module's path under `src/` (`src/imp/mod.rs` → `imp.rs`),
with the `#[path]` declaration at the end of the module.

On a machine with an NVIDIA GPU, `tools/test.sh` first runs every GPU test (bar `hip_trap.rs`) under
`compute-sanitizer --tool memcheck`, and fails on any bad memory access or CUDA API error. So a test of an error
checks one zlocm returns itself (`assert_eq!(..., hipErrorInvalidValue)`), and zlocm's own code asks CUDA only
questions it answers without an error (`cuPointerGetAttributes`, not `cuPointerGetAttribute`, to tell host memory).
