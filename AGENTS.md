# AGENTS.md

zlocm runs unchanged ROCm images on NVIDIA GPUs: a drop-in `libamdhip64.so.7` over the CUDA driver, with AMD GPU kernels
translated to PTX, drop-in `libhipblas.so.3` / `libhipblaslt.so.1` over cuBLAS / cuBLASLt, and drop-in `librccl.so.1`
over NCCL. Read [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) before changing structure and
[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) for the workflows below in full.

## Commands

```
tools/test.sh                      # before finishing any change: fmt, clippy -D warnings, tests, export check
tools/test.sh --image IMAGE        # also after changing what programs see: the tests in a ROCm image
tools/run.sh IMAGE CMD...          # run CMD in a ROCm image on zlocm; ZLOCM_LOG=trace logs every call
tools/sig.py hipFoo                # generated signature of a HIP function
tools/implement.py hipFoo          # mark it implemented in crates/zlocm-hip/src/lib.rs
target/release/zlocm check FILE    # translate every kernel of FILE and assemble each with ptxas (no GPU)
```

`IMAGE` is a ROCm 7.2.4 image with torch 2.11. Every command, script and environment variable:
[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).

## Rules

- Generated files are never edited by hand; rerun their generator ("Regenerate" in DEVELOPMENT.md):
  `src/hip.rs`, `exports.txt` and `api-names.txt` of `crates/zlocm-hip-sys`, `src/blas.rs` and the export lists
  of `crates/zlocm-blas-sys`, `crates/zlocm-solver-sys/src/solver.rs` and `crates/zlocm-solver/exports-hipsolver.txt`,
  `crates/zlocm-rocblas-sys/src/rocblas.rs` and `crates/zlocm-rocblas/exports-rocblas.txt` (`tools/bindgen.sh`),
  `crates/zlocm-rocblas/src/forward.rs` (`tools/gen-rocblas.py`), `tests/integration/rocblas_blas.rs`
  (`tools/gen-rocblas-tests.py`), `crates/zlocm-blas/src/forward.rs` and the `hipblas` list of `blas_entry_points!`
  (`tools/gen-hipblas.py`), `src/nvidia.rs` and `src/forward.rs` of `crates/zlocm-solver` and
  `tests/integration/common/solver_api.rs` (`tools/gen-hipsolver.py`), `crates/zlocm-isa/src/tables/` and
  `tests/data/<arch>/opcodes.txt` and `forms.txt` (`tools/gen-isa.sh`), and the rest of `tests/data/<arch>/`
  (`tests/data/build.sh`).
- A HIP function is implemented in `crates/zlocm-hip/src/imp/<area>.rs` with the generated signature, then listed
  with `tools/implement.py`. A pointer argument it only reads or writes one value through, and must not be null, is
  taken as `Option<&T>` / `Option<&mut T>` instead (`entry::FromC`), so the body needs no unsafe code; the function
  is `pub fn` when no argument is a raw pointer or a handle (`hipStream_t` and the like are pointers), `pub unsafe
  fn` otherwise. Exports without a header declaration go in `crates/zlocm-hip/src/extra.rs`.
- Every entry point of every library goes through its `entry::call` or `entry::unimplemented` (`zlocm-entry`):
  no panic may unwind into C. The CUDA driver is called through `zlocm-cuda`'s table only.
- HIP handles pass through as CUDA handles (pointers, streams, events, contexts) and CUDA error codes pass through
  as HIP's. Keep it so unless a value really differs; then convert at the call and say why.
- What a device is (name, arch, wave size, CUs, LDS) comes from the `zlocm-isa` profile; what it has (memory,
  clocks, PCI) from the CUDA device. Profile values must be checked against ROCm's compiler or hardware, not
  guessed; unknown values stay `None`.
- Only gfx950 and gfx1250 are supported source architectures. Do not add others unless asked.
- Never change a ROCm image; mount over it (`tools/run.sh`).
- Disk: images hold tens of GB of code objects. Check `df -h` before bulk extraction, never write a disassembly or
  intermediate file per code object, and watch the size of anything a long run writes. Container-written files
  are root's: `chown` them from the container or delete them through one.
- Tests live under `tests/` ([tests/README.md](tests/README.md)): unit tests in `tests/unit/<crate>/`, linked to their
  module by `#[cfg(test)] #[path] mod tests;`; no inline test modules. Tests that need a GPU return early when
  they find no device, so `cargo test` passes anywhere.
- Every opcode and encoded form of both architectures translates; the census tests (`every_*_translates` in
  `tests/unit/zlocm-ptx/lib.rs`) keep it so. A new instruction's semantics come from the ISA's pseudocode, and a
  reading the documents leave open is said at the code and in ROADMAP's known gaps.
- A translation change that moves state or addresses (calls, cut pieces, memory accesses) is checked without the
  GPU first: the unit tests (`tests/unit/zlocm-ptx/`) and `zlocm check`, then the kernel tests under
  `compute-sanitizer --tool memcheck`. A bad address faults the whole GPU, and the GPU may be shared. The trap test
  faults the GPU too; it runs only with `ZLOCM_FAULT_TESTS=1`.
- Commit only when asked.

## Style

- rustfmt with `max_width = 120` (`rustfmt.toml`); clippy clean with `-D warnings`.
- Doc comments state what holds, in one or two sentences; no history or narration.
- As little `unsafe` as the code allows: no raw pointer where a reference does. `unsafe` blocks are as small as the
  call they wrap; public `unsafe fn` has a `# Safety` section unless it is an entry point's implementation.
- English in code and docs.

## Reference

[ZLUDA](https://github.com/vosen/ZLUDA) is the model: `zluda_bindgen` and `cuda_macros` for the generated entry
points, `zluda_blas*` / `zluda_dnn*` for library replacement, `ptx/src/pass` for compiler passes. It is
Apache-2.0 / MIT; code taken from it keeps its notice.
