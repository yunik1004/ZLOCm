# Roadmap

Each step ends with something that runs in an unchanged ROCm image (ROCm 7.2.4, torch 2.11) or a ROCm torch wheel.

| step | goal | status |
|---|---|---|
| 1 | `libamdhip64.so.7` exports every symbol of ROCm 7.2.4's, with its version, generated from the headers | done |
| 2 | `import torch` in the image runs on it | done: 1718 fat binaries and 135,573 kernels registered |
| 3 | devices, contexts, memory, streams, events on CUDA: `torch.cuda.is_available()`, tensors copied to and from the GPU | done: the A6000 is an "AMD Instinct MI355X, gfx950" to torch |
| 4a | torch kernels translated from gfx950 to PTX and launched through `hipLaunchKernel` | done: elementwise, reductions, sort, scan, softmax, layer norm, indexing; all 57,627 of libtorch_hip's gfx950 kernels translate |
| 4b | `libhipblaslt` and `libhipblas` replaced by libraries forwarding to cuBLASLt and cuBLAS: torch matmul | done: `mm`, `addmm`, `linear`, `bmm` in fp32 / fp16 / bf16 on cuBLASLt; float64 / complex products, `mv`, `dot`, triangular and LU solves on cuBLAS |
| 4c | `librccl` replaced by a library forwarding to NCCL: torch.distributed | done: all-reduce, broadcast, all-gather, reduce-scatter, all-to-all(-v), send / receive, one rank on one GPU |
| 4d | ROCm 7.0, 7.1 and 7.2 torch wheels without Docker (`tools/install-host.sh`) | done: torch 2.10, 2.13, 2.14.1 pass `torch_ops.py`; ROCm 6 has no gfx950 |
| 5 | the kernels torch's common operations use | done: every operator of torch's OpInfo database (random ones aside) in float32 / float16 / bfloat16 / int64 / bool, forward and float32 backward, agrees with the CPU (`torch_opinfo.py`: 2276 ok, 289 skipped where op_db skips the CPU comparison or PyTorch refuses the case, 0 failed); a result outside op_db's tolerance passes when it is as close to the float64 result as the CPU's (twice its error plus 4 ulp), a tie or a 16-bit scan rounded as the GPU adds. Convolutions (MIOpen, rocBLAS's Tensile GEMMs), attention (AOTriton), SVD / QR / eigh / Cholesky / inverse (rocSOLVER) run |
| 6 | Triton: kernels the AMD backend compiles at run time (`hipModuleLoadData`) | done: `tl.dot` in fp32 / fp16 / bf16 / fp8, `tl.dot_scaled` with fp8 and fp4, reductions, scans, atomics, flash attention (`triton_ops.py`); torch.compile's Inductor kernels, max-autotune included, match eager mode (`torch_compile.py`) |
| 7 | aiter's hand-written assembly kernels (`.co`) | done: top-k softmax, the bf16 and fp4 GEMMs, paged attention (bf16 and fp8 caches) match the CPU (`aiter_asm.py`); aiter's own tests pass for fmha v3 forward and backward, MLA prefill and decode, paged attention, fp8 block-scale and int8 GEMMs and the two-stage MoE (by its `logits_diff`); kernels needing more LDS than a block can have (99 KiB on an RTX A6000) keep it in global memory. aiter's skinny fp8 GEMM (`wvSplitKQ`) is wrong for K not a multiple of 2048 as it would be on MI355X: lanes past K feed MFMA the chunk they last loaded |
| 8 | an LLM inference engine's decode path end to end in the image | done: sglang with its gfx950 defaults (aiter's attention, composable_kernel's prefill, HIP graphs) decodes Qwen2.5-0.5B-Instruct greedily, every token the CPU's float32 model would pick or within 0.25 of its log-probability (`sglang_decode.py`, `ZLOCM_MODEL`) |
| 9 | gfx1250: second source architecture (wave32, WMMA), checking the IR's boundaries | done for the test kernels: every gfx1250 test kernel translates and the kernel, runtime and trap tests pass as gfx1250 (`ZLOCM_ARCH=gfx1250`); all 35 of the image's aiter gfx1250 assembly kernels translate and assemble (`zlocm check`, 5 minutes, ptxas at most 5 GB each); the sparse WMMA and `s_get_barrier_state` layouts are pantheonsim's reading of the CDNA 5 ISA, not checked on hardware |

## Coverage

- Every gfx950 kernel of the 7.2.4 image's libraries translates (`zlocm coverage`): libtorch_hip, rocBLAS and its
  Tensile library, rocSPARSE, rocSOLVER, MAGMA, RCCL, and hipSPARSELt and its Tensile library (112,354 kernels),
  and so does every gfx950 kernel of the ROCm 7.0, 7.1 and 7.2 torch wheels' libraries.
- Instructions: every opcode of gfx950 and gfx1250, in every form its encoding reaches (modifiers, SDWA, DPP16 and
  DPP8, constant and `null` operands, integer clamp), translates as a kernel's only instruction
  (`every_*_opcode_translates`, `every_*_form_translates` over `tests/data/<arch>/opcodes.txt` and `forms.txt`). What
  the code around an instruction may leave unknown is in "What fails" in [ARCHITECTURE.md](ARCHITECTURE.md).
- hipBLAS: all 1191 functions, most on their cuBLAS counterparts; batched forms cuBLAS lacks loop over the
  unbatched function, and LAPACK-style ones (getrf, getrs, geqrf, gels, trtri) use cuBLAS's batched solvers.
- rocBLAS: all 1214 C functions, most on their cuBLAS counterparts; batched and `_64` forms cuBLAS lacks loop, the
  mixed-type `_ex` functions, geam_ex, syrk_ex and int8 GEMMs run zlocm's kernels; gemm_ex's solution indices are
  cuBLAS's algorithms; rocBLAS's device memory API, logging layers and numerics checks are its own.
- rocSOLVER: all 965 C functions, on rocBLAS's handles through rocBLAS's public C API alone (ROCm's rocBLAS or
  zlocm's); the drivers cuSOLVER has run on it (problems over 32, a problem at a time, a contiguous batch of syevd as
  one batched call), the rest and small problems on zlocm's kernels, the sparse refactorization (cuSOLVER's Rf being
  gone from CUDA 13) too.
- hipBLASLt: every function of the C API and `hipblaslt_ext`. `getAllAlgos` lists the algorithms cuBLASLt finds for
  a 1024 x 1024 x 1024 problem, which callers check against theirs; `matmulIsTuned` is 0 for every problem, cuBLASLt
  having no tuned sizes; the benchmark client's values (`hipblasltGet*Granularity`, `hipblasltGetCUs`, ...) model the
  last matmul as TensileLite would when `HIPBLASLT_BENCH_PERF` asks for them.
- hipSPARSE: all 546 functions, 370 on their cuSPARSE counterparts; those cuSPARSE 12 dropped on its generic API
  (csrmv, csrmm, csrsv2, csrsm2, csrgemm, csrgemm2) and zlocm's kernels (level 1, gemmi, csrgeam, dense
  conversions, the HYB format). hipSPARSELt: all 32 functions on cuSPARSELt, the activations cuSPARSELt lacks by a
  kernel after the matmul.
- MIOpen: all 271 C functions, on cuDNN where it has the operation (convolutions, batch normalization, RNNs, CTC,
  softmax, pooling, LRN, reductions, the backend API) and zlocm's kernels for the rest (the newer operations,
  attention, max pooling's indices, dropout, a direct convolution every problem can use); fusion plans run any chain
  of their operators. torch's convolutions, batch normalization, RNNs and CTC loss agree with the CPU
  (`torch_miopen.py`).
- RCCL: NCCL's API on NCCL, all-to-all(-v), gather and scatter as grouped sends and receives, all-reduce with bias as
  NCCL's all-reduce and a bias kernel; MSCCL's deprecated calls succeed without effect and `rcclGetAlgoInfo` returns
  `ncclInvalidUsage`, as RCCL's release build does.
- HIP: all 523 exports, on the CUDA driver (`crates/zlocm-hip/src/imp`): strided, 3D and array copies, managed and
  virtual memory, pools, IPC, peer access, stream operations and capture, graphs, cooperative launches, external memory
  and semaphores, contexts and the library API, `__managed__` variables, stream waits with masks and unsigned order, and
  the stack size limit of kernels with a dynamic stack. `hipLink*` links LLVM bitcode and relocatable code objects with
  ROCm's comgr (`libamd_comgr.so.3`, found in the image). Texture and surface objects and references return
  `hipErrorNotSupported`, as AMD's runtime does on these devices (`hipDeviceAttributeImageSupport` is 0, and HIP's
  headers make the device-side texture functions unavailable for gfx950 and gfx1250); registering a texture or surface
  reference (`__hipRegisterTexture`, `__hipRegisterSurface`) records nothing. `hipGetCmdName` names every command kind
  of AMD's runtime.
- Compile time: kernels calling torch's dtype-casting functions (918 of libtorch_hip's carry over 8 MB of PTX) compile
  their shared functions once per machine, apart and cached; the next kernel calling them takes about a second (float
  `hypot` with a bf16 argument: 144 s the first time, its two functions, then 1.6 s; `atan2`, sharing one of them, 41
  s). How: "Compiling" in [ARCHITECTURE.md](ARCHITECTURE.md).

## Open

Nothing. Every ROCm math library with an NVIDIA counterpart is a drop-in on it (hipBLAS(Lt), rocBLAS, hipSOLVER,
rocSOLVER, hipSPARSE(Lt), rocSPARSE, MIOpen, hipFFT / hipFFTW / rocFFT, hipRAND / rocRAND, RCCL); the libraries
without one (rocALUTION, hipTensor, MAGMA, AOTriton, composable_kernel's and aiter's kernels) run on them or run their
kernels translated.

## Known gaps

- MI455X's compute unit count, XCC count and PCI device ID are not known: gfx1250 devices report 256, 1 and 0.
- Not checked on hardware: the gfx1250 WMMA layouts (k goes to the two lane halves by turns, 128 bits at a time, 6-bit
  elements 32 at a time, as the CDNA 5 ISA's tables give them; scale blocks follow that; the M, N and D placement and
  the scale lanes agree with aiter's WMMA tests' comments; a product alone cannot tell k orders apart), GFX12's 16-bit
  WMMAs of depth 16 and sparse WMMAs (AMD's matrix instruction calculator for RDNA 4), gfx1250's transposing reads
  (LDS and global, 4-, 6-, 8- and 16-bit: taken to follow gfx950's layout), the CDNA 5 sparse WMMA and
  `s_get_barrier_state` layouts (pantheonsim's reading of the CDNA 5 ISA), and on MI355X the fp8 conversions and
  sparse-MFMA index bits.
- Semantics the ISA documents leave open, settled by a reading of them (each at its code):
  - CDNA 5's table of dense 8-bit WMMA A has k 64 bits at a time where its block-scale F8 and sparse 8-bit B tables
    have 128; 128 is kept for every 8-bit form, whose k order shows in no unscaled result (`mfma::wmma_run`).
  - NEG_LO / NEG_HI of a sparse WMMA's 16-bit A negate the low and high halves of its registers, as RDNA 4's ISA says;
    CDNA 5's does not say. Reserved f8f6f4 format codes read as FP8, LLVM's operand size for them.
  - An E4M3 block scale's bit 7 is its sign (CDNA 5's table gives 7 bits). E5M3 has no sign: a negative input
    converts to 0, as AMD's float to unsigned conversions saturate; its overflow is NaN, FP16_OVFL taken as its
    default 0 (not modelled).
  - FP4 conversion of NaN gives the largest magnitude with its sign, as ROCm's model (`amd_hip_ocp_host.hpp`) has it.
  - snorm / unorm conversions round to nearest even and saturate, NaN 0 (GCN's pseudocode); GFX9 zeroes the high half
    of `v_cvt_norm_*_f16` as LLVM says it does of the `frexp` ones.
  - `v_log_legacy_f32` is `v_log_f32`; `v_exp_legacy_f32` is `2^x`, 0 below -126 (no denormal results).
  - VOP3, DPP and SDWA abs / neg of `v_pk_fmac_f16` (and DPP's of packed sources) act on both halves of a source.
  - Clamp on the SAD ops saturates the unsigned result, as for `v_add_u32`.
  - Typed buffer stores convert values by the rules of the D3D formats AMD's hardware serves; GFX9's swizzled
    resources, which have no element size field, take 4 bytes.
  - MODE: the rounding and denormal fields apply to arithmetic, not to compares, minimum and maximum, matrix and dot
    products, small-float and bf16 conversions or transcendental approximations. f16 arithmetic rounds to nearest
    whatever MODE says (PTX has no other f16 rounding), conversions to f16 to nearest or toward zero; f64 denormals
    are never flushed (PTX has no f64 `.ftz`). DX10 clamp, IEEE, the exception enables and FP16_OVFL are kept for
    `s_getreg` but change nothing: VALU NaN handling is PTX's and no trap is taken.
  - 64-bit DPP sources move as a pair under any DPP control (CDNA 4 calls only row_newbcast legal for them); a
    scalar write to a constant or `src_*` operand code (`v_readfirstlane_b32 src_flat_scratch_base_hi, v0`) is
    dropped.
  - A kernel that switches GPR indexing (MODE.GPR_IDX_EN) or gfx1250's VGPR MSBs from a register anywhere carries,
    with each vector instruction, its indexed form, taken when the run-time state asks for it: correct, and large.
  - A recursing kernel with a dynamic stack has CUDA's per-thread stack raised to 16 times the AMD stack size limit,
    an estimate of PTX frames, which carry the callee's registers: no frame bound is known before ptxas.
- Performance is not modelled: a GPU with fewer SMs than the profile's compute units gives the same results but
  spreads persistent kernels differently, and ptxas takes minutes over the largest kernels the first time.
