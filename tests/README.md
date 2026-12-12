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
| `fft_rocfft.rs` | zlocm-fft (`fft_rocfft`) | rocFFT on cuFFT against a CPU DFT: complex and real transforms of rank 1 to 3 in half, single and double precision, in and out of place; strides, offsets, planar data and scale (staged); fields of bricks; version, errors, work buffers, callback setters, cache, communicators |
| `fft_hipfft.rs` | zlocm-fft (`fft_hipfft`) | hipFFT against a CPU DFT: every plan and exec function, embeds, strides and distances, sizes and estimates, work areas, scale, streams, Xt plans in half / single / double, callback types checked, Xt descriptors over bricks (`hipfftXtSetGPUs` with device 0 twice), version |
| `fft_hipfftw.rs` | zlocm-fft (`fft_hipfftw`) | hipFFTW against a CPU DFT: every plan function of both precisions on pageable, page-locked and device memory, the new-array executes, allocation, flag checks, the functions that do nothing |
| `fft_callbacks.rs` | zlocm-fft (`fft_callbacks`) | rocFFT's and hipFFT's load and store callbacks (`data/kernels/fft_callbacks.hip`, loaded through zlocm-hip linked into the test) against a CPU DFT with the same callbacks: complex transforms with strides, offsets and scale in half, single and double precision, real forward and inverse, hipFFT's `hipfftXtSetCallback` and clearing; an address no function starts at fails |
| `rand.rs` | zlocm-rand (`rand`) | every generator type, device and host (MT19937 on the device only: its host generator runs the same device path, and each MT19937 generator costs minutes under the sanitizer), against real rocRAND's outputs (`data/rand/`): integers, uniforms and Poisson bit for bit (at offsets, unaligned, and millions of values by hash), normals within a rounding; scramble constants and direction vectors |
| `rand_curand.rs` | zlocm-rand (`rand_curand`) | plain Sobol32 and Sobol64 points, from rocRAND's kernel on cuRAND's direction vectors, against cuRAND's own, on several dimensions and offsets |
| `rand_api.rs` | zlocm-rand (`rand_api`) | rocRAND's and hipRAND's statuses for every bad argument and setting of every type, hipRAND against rocRAND, a CPU Threefry across calls and offsets, the distribution of every output of every type, discrete distributions in device memory |
| `sparse.rs` | zlocm-sparse (`sparse`) | hipSPARSE on cuSPARSE against the CPU: handles, descriptors, statuses, sparse level 1, csrmv / csrmm / bsrmv / bsrmm / gemvi / gemmi / hybmv, csrsv2 / csrsm2 / bsrsv2 / bsrsm2 with their zero pivots; skipped without cuSPARSE |
| `sparse_convert.rs` | zlocm-sparse (`sparse_convert`) | hipSPARSE's format conversions (COO, CSR, CSC, BSR, GEBSR, HYB, dense), sorts, compression and pruning against the CPU |
| `sparse_solve.rs` | zlocm-sparse (`sparse_solve`) | hipSPARSE's incomplete factorizations (IC0, ILU0, CSR and BSR), tridiagonal and pentadiagonal solvers, coloring and unsorted CSR against the CPU |
| `sparse_generic.rs` | zlocm-sparse (`sparse_generic`) | hipSPARSE's generic API (vectors, matrices in every format, SpMV, SpMM, SpSV, SpSM, SpGEMM, SDDMM, dense conversions) and csrgeam / csrgemm(2) against the CPU |
| `sparselt.rs` | zlocm-sparselt (`sparselt`) | hipSPARSELt on cuSPARSELt against the CPU: descriptors, attributes, pruning, compression, matmuls with every activation, the search, `hipsparselt_abort`; skipped without cuSPARSELt |
| `solver.rs` | zlocm-solver (`solver`) | hipSOLVER's dense APIs on cuSOLVER against the CPU, every regular and hipsolverDn function for the four types (generic tests over `common/solver_api.rs`): LU, Cholesky and its batches, QR, bidiagonal and tridiagonal reductions with their Q, SVD (gesvd, gesvdj and its batches, gesvda), eigensolvers (syevd, syevdx, syevj, the generalized ones), sytrf, gels, gesv, the 64-bit API, handles, parameter objects and statuses; skipped without cuSOLVER |
| `solver_sparse.rs` | zlocm-solver (`solver_sparse`) | hipSOLVER's sparse solves (csrlsvchol, csrlsvqr) and refactorization (setup, analysis, refactor, solve, factors, settings, batches and zero pivots) on cuSOLVER against the CPU; skipped without cuSOLVER |
| `rocblas_blas.rs` | zlocm-rocblas (`rocblas_blas`) | every BLAS function of rocBLAS (1155: each type, batched, strided-batched and `_64` form, and the `_ex` functions over their type combinations) on cuBLAS and zlocm's kernels against the CPU, through the harness `common/rocblas.rs` and the per-family problems and references of `common/rocblas_families.rs`; one test per function, generated by `tools/gen-rocblas-tests.py`; skipped without cuBLAS |
| `rocblas.rs` | zlocm-rocblas (`rocblas`) | rocBLAS beyond its BLAS functions: handles, modes, streams and events, the device memory API (size queries, borrowing, set sizes and workspaces), vector and matrix copies, versions and statuses, gemm_ex's solutions, argument checks, int8 and half products, the `_ex` refusals, numerics checks, the logging layers, `rocblas_abort`; skipped without cuBLAS |
| `rocsolver_fact.rs` | zlocm-rocsolver (`rocsolver_fact`) | rocSOLVER's factorizations and solves in every precision and form (plain, batched, strided batched, `_64`, `info32`) against the CPU: getf2 / getrf with and without pivots, getrs, gesv, getri and its forms, laswp, trtri, potf2 / potrf, potrs, posv, potri, lauum, sytf2 / sytrf, lasyf, the block tridiagonal geblttrf / geblttrs and their interleaved forms; singular problems' info and kept data |
| `rocsolver_qr.rs` | zlocm-rocsolver (`rocsolver_qr`) | the Householder routines: QR, LQ, QL and RQ factorizations, org* / ung*, orm* / unm*, gels, gebrd, labrd, sytrd / hetrd, latrd, orgbr, ormbr, orgtr, ormtr, sygst / hegst, larfg, larf, larft, larfb, lacgv, lasr |
| `rocsolver_eig.rs` | zlocm-rocsolver (`rocsolver_eig`) | the eigenproblem: sterf, steqr, stedc, stedcj, stedcx, stebz, stein, bdsqr, bdsvdx, and the drivers syev / heev and their d, dj, j, x, dx and `_inplace` forms, sygv / hegv and theirs, against CPU eigenvalues and eigenvector residuals |
| `rocsolver_svd.rs` | zlocm-rocsolver (`rocsolver_svd`) | gesvd (every vector option), gesdd, gesvdj, gesvdx and the forms with V not transposed |
| `rocsolver_aux.rs` | zlocm-rocsolver (`rocsolver_aux`) | the export table, handles and streams, copies, the version, algorithm modes, the logger, argument checks, the device memory size query, rfinfo and the sparse refactorization (sumlu, splitlu, analysis, LU and Cholesky refactorization, solve) |
| `rocsolver_on_rocblas.rs` | zlocm-rocsolver (`rocsolver_on_rocblas`) | the same library on zlocm's rocBLAS handles (zlocm-rocblas linked in): streams, copies, the size query and borrowed workspace, drivers on the kernel and cuSOLVER paths |
| `rccl.rs` | zlocm-rccl (`rccl`) | RCCL on NCCL, one rank: collectives, all-reduce with bias (in and out of groups), MSCCL's and `rcclGetAlgoInfo`'s release answers; skipped without NCCL |
| `dnn_handle.rs` | zlocm-dnn (`handle`) | MIOpen's handles, streams, allocators, profiling, versions, error strings and tensor descriptors (layouts, vectorized, cast types, refusals) |
| `dnn_conv.rs` | zlocm-dnn (`conv`) | convolutions on cuDNN against a CPU reference: forward, backward data and weights through Find and through solutions and Immediate, 1-, 2- and 3-D, grouped, dilated, transposed with output padding, NHWC and strided filters, half and int8, the direct kernels, bias forward and backward, descriptors, attributes and find modes |
| `dnn_find.rs` | zlocm-dnn (`find`) | the find 2.0 API on convolution problems of each direction and transposed: Find, RunSolution with the problem's or given descriptors, options, saved and loaded solutions, solver ids, tuning policies, refusals |
| `dnn_fusion.rs` | zlocm-dnn (`fusion`) | fusion plans (convolution + bias + activation, batch normalization inference, training and backward with activations), `miopenConvolutionBiasActivationForward`, fused and single find 2.0 problems (activation, softmax, batch normalization) against the CPU |
| `dnn_ops.rs`, `dnn_ops_nn.rs` | zlocm-dnn (`ops`, `ops_nn`) | activations, OpTensor, set, scale and transform, softmax, reductions; batch normalization (every type, layout and mode, with activations), pooling, LRN, dropout, CTC loss, against the CPU |
| `dnn_rnn.rs` | zlocm-dnn (`rnn`) | RNNs (ReLU, tanh, LSTM, GRU; directions, layers, biases, packed and padded batches, seq-tensor layouts, half) against a CPU RNN and finite differences; the parameter layout queries and copies |
| `dnn_newops.rs` | zlocm-dnn (`newops`) | the newer operations (normalizations, cat, getitem, RoPE, PReLU, GLU, kthvalue, losses, reductions, fused Adam and AdamW) against the CPU |
| `dnn_mha.rs` | zlocm-dnn (`mha`) | multi-head attention forward and backward (float, fp8; dropout, bias, causal mask) against a CPU port of MIOpen's semantics, the fp8 backward with MIOpen's 8-bit rounding and saturation, and dropout against draws of rocRAND's own XORWOW |
| `dnn_backend.rs` | zlocm-dnn (`backend`) | the backend (graph) API: convolution, pointwise, fused convolution and attention graphs on cuDNN's and zlocm's engines against the CPU, every plan also read back from its serialized form and checked again; MIOpen's 8-bit attention graphs, forward and backward, against a CPU model of its MHA solvers' fp8 rounding, and with dropout against the MHA problem run directly; serialized plan refusals, attribute rules, descriptors placed in caller memory, the name tables against both headers |
| `dnn_miopen_formats.rs` | zlocm-dnn (`miopen_formats`) | solutions and execution plans in MIOpen 7.2.4's own MessagePack form, built as its `to_json` writes them: convolutions of each direction and algorithm class, activation and fused problems, find 2.0 and convolution + bias + residual add + ReLU plans, run against the CPU; MIOpen's refusals |
| `dnn_memvfs.rs` | zlocm-dnn (`memvfs`) | MIOpen's in-memory SQLite VFS in the host's SQLite |
| `rocsparse_aux.rs` | zlocm-rocsparse (`aux`) | rocSPARSE's handle, matrix descriptors, infos, the generic API's descriptors of every format, statuses, debug switches, the undeclared exports |
| `rocsparse_level1.rs`, `rocsparse_level2.rs`, `rocsparse_level3.rs` | zlocm-rocsparse (`level1`, `level2`, `level3`) | sparse vector operations, products with a vector (CSR, COO, ELL, BSR, GEBSR, HYB, dense) and with a matrix, and CSR to HYB and back, against the CPU |
| `rocsparse_solve.rs`, `rocsparse_precond.rs`, `rocsparse_gtsv.rs`, `rocsparse_spsv.rs` | zlocm-rocsparse (`solve`, `precond`, `gtsv`, `spsv`) | triangular solves, incomplete factorizations with zero and singular pivots (rocALUTION's call sequence among them), iterative solves and factorizations, tridiagonal and pentadiagonal solvers, the generic solve API |
| `rocsparse_conversion.rs`, `rocsparse_util.rs`, `rocsparse_prune.rs` | zlocm-rocsparse (`conversion`, `util`, `prune`) | format conversions, sorts and permutations; compression, coloring, matrix checks, padding; pruning by threshold and percentage |
| `rocsparse_extra.rs`, `rocsparse_generic.rs` | zlocm-rocsparse (`extra`, `generic`) | sparse sums and products (CSR, BSR, their stages), and the generic API: SpMV, SpMM, SpGEMM, SpGEAM, SDDMM, conversions, extract, in every format and the mixed-precision types |

Helpers in `common/`:

- `mod.rs` (as `mod common`): code objects, device memory and launches through zlocm's HIP;
- `num.rs`: number formats and deterministic data;
- `cuda.rs`: a context and device memory through the CUDA driver, for the hipBLAS, RCCL, FFT, rocRAND, hipSOLVER,
  rocBLAS, rocSOLVER and rocSPARSE tests;
- `dft.rs`: a CPU DFT and half / single / double data, for the FFT tests;
- `rocblas.rs`, `rocblas_families.rs`: the harness of `rocblas_blas.rs` (operands placed as each form takes them:
  plain, pointer arrays, strides, host or device scalars; results against the CPU within the type's precision) and its
  problems and CPU references by family (axpy to rotmg, gemv to tbsv, gemm to trtri, the `_ex` functions);
- `lapack.rs`: complex matrices and the CPU's references (LU, Cholesky, Jacobi singular values and eigenvalues,
  Householder products, Bunch-Kaufman products) for the hipSOLVER tests;
- `solver_api.rs`: the per-type hipSOLVER functions of `solver.rs`'s generic tests (`tools/gen-hipsolver.py`);
- `dnn.rs`, `conv_ref.rs`: the zlocm-dnn tests' handle (skipping without a GPU or cuDNN, and holding the GPU
  for the test, since cuDNN's graph capture fails other threads' synchronizing calls), tensors and device memory;
  a CPU convolution of any dimension count;
- `sparse.rs`: the rocSPARSE tests' handle (failing when a CUDA device has no working cuSPARSE), random CSR
  matrices and CPU references, one test body for the four value types (`typed!`); `l23.rs` and `prec.rs` hold the
  product and solver tests' references.
- `rocsolver.rs`: the rocSOLVER tests' harness: functions by name (`rs!`), batches in every form, complex double
  matrices and the CPU's references; with `rocblas_mock.rs`, a stand-in for the rocBLAS functions rocSOLVER resolves
  (poisoning the workspace it lends), or `rocblas_zlocm.rs`, zlocm's rocBLAS. `ZLOCM_ROCSOLVER_TEST_CALLS=FILE` lists
  the functions the tests call, to compare with `exports-rocsolver.txt`.

The others are included with `#[path]` where `mod common` does not fit.

`hip_valu.rs` to `hip_matrix2.rs` above are the instruction tests: `tools/test.sh` runs them as gfx950 and gfx1250,
cut in pieces and with LDS in global memory (its `isa` list).

On a machine with an NVIDIA GPU, `tools/test.sh` first runs the tests of zlocm-hip, zlocm-blas, zlocm-fft,
zlocm-rand, zlocm-solver, zlocm-rocblas, zlocm-rocsparse and zlocm-rocsolver (bar `hip_trap.rs`; not `rccl.rs`, as NCCL makes CUDA
calls that fail by design) under `compute-sanitizer --tool memcheck`, one test thread at a time (two threads loading
CUDA modules at once deadlock inside libcuda under the sanitizer), and fails on any bad memory access or CUDA API
error. So a test of an error checks one zlocm returns itself (`assert_eq!(..., hipErrorInvalidValue)`), and zlocm's own code asks CUDA only
questions it answers without an error (`cuPointerGetAttributes`, not `cuPointerGetAttribute`, to tell host memory).

## `data/`

`kernels/*.hip`, compiled by `data/build.sh [IMAGE]` with an image's hipcc into `<arch>/<name>.co` and its
disassembly `<arch>/<name>.s`, both checked in (a source whose first line is `// arch: A B` only for those):

| file | what | tests |
|---|---|---|
| `basic.hip`, `features.hip`, `cooperative.hip` | indexing, divergence, shuffles, DPP, packed math, LDS, occupancy; cooperative launches | `hip_kernels.rs`, `hip_features.rs`, `hip_runtime.rs`, `hip_trap.rs`; the zlocm-ptx unit tests (`basic.co` holds the census tests' kernel) |
| `matrix.hip` | gfx950's MFMAs, buffers, dot products, lane swaps, transposing reads, subroutines | `hip_matrix.rs` |
| `valu.hip`, `valu12.hip`, `convert.hip`, `scalar.hip`, `memory.hip`, `matrix2.hip` | one instruction group each, mostly in inline assembly | the instruction tests above |
| `managed.hip` | `__managed__` variables and a kernel using them | `hip_managed.rs` |
| `fft_callbacks.hip` | rocFFT / hipFFT load and store callbacks of each element type, in `__device__` pointer variables | `fft_callbacks.rs` |

`<arch>/opcodes.txt` and `<arch>/forms.txt`, the census tests' lists, are written by `tools/gen-isa.sh`, not by
`build.sh`.

`rand/*.txt` are real rocRAND 7.2.4's host-generator outputs (`rand/gen.cpp`, run by `rand/gen.sh IMAGE` on the CPU
with `rand/hipstub.c` in place of the HIP runtime), read by `rand.rs`.

## `image/`

Tests of the built libraries, and in ROCm images (`tools/run.sh` mounts this directory at `/zlocm/tests`):

| file | what | needs |
|---|---|---|
| `check_exports.sh` | the linked libraries' symbols, and libamdhip64's versions, against their export lists | `cc`, binutils |
| `torch_smoke.py` | torch: device discovery, host <-> device copies | image |
| `torch_ops.py` | torch operations on translated kernels, hipBLASLt and hipBLAS, against the CPU | image |
| `torch_sparse.py` | torch.sparse on hipSPARSE against dense CPU results: CSR / COO / BSR products, addmm, sparse-sparse products and sums, CSR and BSR triangular solves, sampled_addmm, conversions | image |
| `hipsolver_sparse.cpp` | hipSOLVER's sparse solves (csrlsvchol, csrlsvqr) with a matrix descriptor of zlocm's hipSPARSE, zero- and one-based, compiled with the image's clang | image |
| `torch_rocblas.py` | torch on rocBLAS against the CPU (`TORCH_BLAS_PREFER_HIPBLASLT=0`): mm, addmm and bmm in six types through `rocblas_gemm_ex` and `rocblas_gemm_strided_batched_ex`, TunableOp on rocBLAS's solutions, `torch._int_mm`, versions and statuses | image |
| `torch_rand.py` | torch's random functions with zlocm's hipRAND loaded (torch draws from hipRAND's device-side Philox in its own kernels), and every hipRAND output through the libhiprand torch loads | image |
| `torch_rocsolver.py` | torch.linalg.eigh and eigvalsh on rocSOLVER against the CPU, batched (torch's `rocsolver_{s,d}syevd_strided_batched`, seen in rocSOLVER's trace) and single, four types; torch loads with immediate binding | image |
| `torch_linalg.py` | torch.linalg on hipSOLVER against the CPU, four types, single and batched: LU, Cholesky, QR, SVD, eigh, LDL | image |
| `torch_opinfo.py` | every operator of torch's OpInfo database against the CPU, forward and backward, each result a line of `target/opinfo.jsonl`; `stubs/` holds the one module of torch's test tools the image lacks | image |
| `triton_ops.py` | Triton kernels compiled at run time: math, reductions, `tl.dot`, scaled fp8 / fp4 dots, attention | image |
| `torch_compile.py` | torch.compile: Inductor's Triton kernels and max-autotune | image |
| `torch_fft.py` | torch.fft (fft, ifft, rfft, irfft, fft2, rfft2, fftn, hfft, ihfft and the rest) on hipFFT in half, float and double, batched and strided, against the CPU | image |
| `torch_miopen.py` | torch's MIOpen paths on zlocm-dnn against the CPU: convolutions (1-, 2-, 3-D, groups, dilation, transposed, backward; immediate mode, Find, benchmark), batch normalization (train, eval, backward), LSTM, GRU and RNN (directions, layers, packed, backward), CTC loss | image, `ZLOCM_NVIDIA_LIBS` naming cuDNN |
| `torch_rccl.py` | torch.distributed on RCCL, one rank | image, `ZLOCM_NCCL` |
| `aiter_asm.py` | aiter's assembly kernels and its skinny FP8 GEMM against the CPU (its modules kept in `target/aiter-jit`) | image |
| `sglang_decode.py` | an LLM's decode in sglang against the model on the CPU | image, `ZLOCM_MODEL` |
| `hipblaslt_ext.cpp` | hipblaslt_ext's C++ API, compiled with the image's clang against its header: Gemm, GroupedGemm with device arguments, algorithm functions, moves, deletion through the base class | image |
| `rocalution_solve.cpp` | rocALUTION's HIP backend (ROCm's) on zlocm's rocSPARSE, compiled with the image's clang: products in each matrix format, matrix sums and products, CG, BiCGStab, GMRES, FGMRES and FCG with Jacobi, ILU(0), IC(0), ILUT, iterative ILU(0), multicolored SGS and ILU and AMG preconditioners, against the host | image |
| `hip_link.cpp`, `hip_link_kernel.hip`, `hip_link_device.hip` | bitcode of two pieces linked by `hipLinkComplete`, for gfx950 and gfx1250 | image |
