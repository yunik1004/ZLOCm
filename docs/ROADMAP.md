# Roadmap

The reference stack is ROCm 7.2.4 with PyTorch 2.11. Results from the host wheel checks are listed separately where
applicable. The [development guide](DEVELOPMENT.md#tests) has the commands for repeating these checks.

## Milestones

| step | goal | status |
|---|---|---|
| 1 | `libamdhip64.so.7` exports every symbol of ROCm 7.2.4's, with its version, generated from the headers | done |
| 2 | `import torch` in the image runs on it | done: 1718 fat binaries and 135,573 kernels registered |
| 3 | devices, contexts, memory, streams, events on CUDA: `torch.cuda.is_available()`, tensors copied to and from the GPU | done: PyTorch enumerates the NVIDIA device and runs `gfx950` kernels in the default mode |
| 4a | torch kernels translated from gfx950 to PTX and launched through `hipLaunchKernel` | done: elementwise, reductions, sort, scan, softmax, layer norm, indexing; all 57,627 of libtorch_hip's gfx950 kernels translate |
| 4b | `libhipblaslt` and `libhipblas` replaced by libraries forwarding to cuBLASLt and cuBLAS: torch matmul | done: `mm`, `addmm`, `linear`, `bmm` in fp32 / fp16 / bf16 on cuBLASLt; float64 / complex products, `mv`, `dot`, triangular and LU solves on cuBLAS |
| 4c | `librccl` replaced by a library forwarding to NCCL: torch.distributed | done: all-reduce, broadcast, all-gather, reduce-scatter, all-to-all(-v), send / receive, one rank on one GPU |
| 4d | ROCm 7.0, 7.1 and 7.2 torch wheels without Docker (`cargo zlocm-install`) | done: torch 2.10, 2.13, 2.14.1 pass `torch_ops.py`; ROCm 6 has no gfx950 |
| 5 | the kernels used by common PyTorch operations | done: the reference OpInfo run visited 663 operator entries with zero failures and honored PyTorch's case skips. It compares forward results and float32 backward to CPU references. MIOpen convolutions, AOTriton attention and rocSOLVER factorizations are covered by separate application tests. |
| 6 | Triton: kernels the AMD backend compiles at run time (`hipModuleLoadData`) | done: `tl.dot` in fp32 / fp16 / bf16 / fp8, `tl.dot_scaled` with fp8 and fp4, reductions, scans, atomics, flash attention (`triton_ops.py`); torch.compile's Inductor kernels, max-autotune included, match eager mode (`torch_compile.py`) |
| 7 | aiter's hand-written assembly kernels (`.co`) | done: top-k softmax, the bf16 and fp4 GEMMs, paged attention (bf16 and fp8 caches) match the CPU (`aiter_asm.py`); aiter's own tests pass for fmha v3 forward and backward, MLA prefill and decode, paged attention, fp8 block-scale and int8 GEMMs and the two-stage MoE (by its `logits_diff`); kernels needing more LDS than a block can have (99 KiB on an RTX A6000) keep it in global memory. aiter's skinny fp8 GEMM (`wvSplitKQ`) is wrong for K not a multiple of 2048 as it would be on MI355X: lanes past K feed MFMA the chunk they last loaded |
| 8 | an LLM inference engine's decode path end to end in the image | done: sglang with its gfx950 defaults (aiter's attention, composable_kernel's prefill, HIP graphs) decodes Qwen2.5-0.5B-Instruct greedily, every token the CPU's float32 model would pick or within 0.25 of its log-probability (`sglang_decode.py`, `ZLOCM_MODEL`) |
| 9 | gfx1250: second source architecture (wave32, WMMA), checking the IR's boundaries | done for the test kernels: every gfx1250 test kernel translates and the kernel and runtime tests pass as gfx1250 (`ZLOCM_ARCH=gfx1250`), with the GPU fault test gated separately; all 35 of the image's aiter gfx1250 assembly kernels translate and assemble (`zlocm check`, 5 minutes, ptxas at most 5 GB each); the sparse WMMA and `s_get_barrier_state` layouts are pantheonsim's reading of the CDNA 5 ISA, not checked on hardware |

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
- rocBLAS: all 1214 C functions and the 918 C++ exports (`rocblas_internal_*` templates and
  `rocblas_internal_ostream`, which the real rocSOLVER runs on), most on their cuBLAS counterparts; most
  strided-batched forms cuBLAS lacks run every batch in one launch of zlocm's generic kernels, the other batched and
  `_64` forms loop. The mixed-type `_ex` functions use cuBLAS and ZLOCm's kernels. On `gfx950`, solution indices,
  validation and fitness queries come from ROCm's rocBLAS. The default compute path uses cuBLAS and ZLOCm kernels.
  `ZLOCM_TENSILE=1` runs the supported GEMMs through translated Tensile kernels. `gfx1250` uses cuBLAS solution IDs.
  The PyTorch test exercises TunableOp with rocBLAS solutions.
- rocSOLVER: all 965 C functions, on rocBLAS's handles through rocBLAS's public C API alone (ROCm's rocBLAS or
  zlocm's); the drivers cuSOLVER has run on it (problems over 32, a problem at a time, a contiguous batch of syevd as
  one batched call), the rest and small problems on zlocm's kernels, the sparse refactorization (cuSOLVER's Rf being
  gone from CUDA 13) too.
- hipBLASLt: the C API and `hipblaslt_ext`, including grouped GEMM, tuning and algorithm queries. Queries such as
  `getAllAlgos` and `matmulIsTuned` use ROCm's companion library on `gfx950`. The default execution path uses cuBLASLt
  and ZLOCm kernels. `ZLOCM_TENSILE=1` executes supported matmuls through translated TensileLite kernels.
- hipSPARSE: all 546 functions over rocSPARSE. rocSPARSE supplies sparse products and solves, conversions, analysis
  and factorization through cuSPARSE and ZLOCm's kernels. PyTorch exercises CSR, COO and BSR layouts, including
  supported half and bfloat16 products. rocSPARSE 7.2.4 rejects SpMM with float32 compute and half or bfloat16
  output. The PyTorch fixture checks that status. hipSPARSELt exposes 32 functions on cuSPARSELt and handles
  rocSPARSELt's compressed matrices.
- MIOpen: the C API and the C++ ABI used by MIOpenDriver. Convolution dispatch includes cuDNN, translated Winograd
  and GTC assembly, CK, FFT and GEMM solvers. PyTorch exercises convolutions, normalization, RNNs and CTC loss.
  The assembly test exercises all 184 half and bfloat16 GTC backward-weight kernels, including under memcheck.
- RCCL: NCCL's API on NCCL with RCCL 2.27.7's version, error texts and window registration, all-to-all(-v), gather and
  scatter as grouped sends and receives (as RCCL's, a failure leaving the group open), all-reduce with bias as NCCL's
  all-reduce and a bias kernel (one rank: RCCL's copy without the bias; another architecture refused at the group's
  end; nonblocking communicators without waiting), fp8 reductions below sm_90 with zlocm's kernels in RCCL's gfx950
  arithmetic, `ncclCommShrink` / `ncclGroupSimulateEnd` of NCCL's other calls on NCCLs without them, and
  `RCCL_LL128_FORCE_ENABLE` / `RCCL_LOG_ROCTX` mapped to NCCL's settings; MSCCL's deprecated calls succeed without
  effect and `rcclGetAlgoInfo` returns `ncclInvalidUsage`, as RCCL's release build does. Not RCCL's: the collectives'
  reduction order (NCCL's algorithms), the `RCCL_*` settings NCCL has no equivalent of (RCCL's own algorithms,
  transports and diagnostics, the latency profiler), and a simulated group's estimate on NCCLs before 2.22.
- rocFFT / hipFFT / hipFFTW on cuFFT, with rocFFT's multi-device plan (each brick transformed on its device, transposed
  between devices), callbacks keyed per device, scale in the transform's precision, and the trace and bench logging
  layers (hipFFT's calls into rocFFT traced). ROCm 7.2.4's librocfft, which the build fetches from ROCm's package
  (pinned, cached) and zlocm-run mounts, makes every plan (without it setup and plan creation fail): half precision at
  any length, layouts cuFFT cannot address and fields other than a multi-device plan's run ROCm's own
  kernels, translated, equal to ROCm's bit for bit; callbacks run fused in them; work buffer sizes are ROCm's; the plan,
  profile, kernelio, rtc, tuning and graph layers are ROCm's. `rocfft_plan_get_print` prints no kernel tree.
- HIP: all 523 exports, on the CUDA driver (`crates/zlocm-hip/src/imp`): strided, 3D and array copies, managed and
  virtual memory, pools, IPC, peer access, stream operations and capture, graphs, cooperative launches, external memory
  and semaphores, contexts and the library API, `__managed__` variables, stream waits with masks and unsigned order, and
  the stack size limit of kernels with a dynamic stack. `hipLink*` links SPIR-V with ROCm's comgr
  (`libamd_comgr.so.3`, found in the image) and refuses the rest, as AMD's does; hipRTC (`libhiprtc.so.7`) compiles
  with it as AMD's does. Texture and surface objects and references check their arguments and return
  `hipErrorNotSupported`, as AMD's runtime does on these devices (`hipDeviceAttributeImageSupport` is 0, and HIP's
  headers make the device-side texture functions unavailable for gfx950 and gfx1250). Device printf, malloc and free
  run on the hostcall service; roctracer's API and activity callbacks are called (`hipRegisterTracerCallback`).
  `hipGetCmdName` names every command kind of AMD's runtime.
- HSA runtime: ROCr 7.2.4's API and the versioned `_amdgpu_r_debug` symbol on zlocm's HIP. The API includes agents,
  pools, signals, AQL queues, executables and AMD's extensions. ROCm's rocminfo runs on it. The HSA integration
  test dispatches a `gfx950` kernel through an AQL queue and checks the clock used by roctracer. What ROCr itself refuses without the KFD's
  support (PC sampling, SPM, dma-buf, interop, images on gfx950) is refused the same way.
- AMD SMI and ROCm SMI: all 192 `amdsmi_*` functions and all 116 of ROCm SMI, on NVML, with the real libraries'
  argument checks and statuses; what NVIDIA has no counterpart for returns what they return on a GPU without it
  ("AMD SMI and ROCm SMI" in [ARCHITECTURE.md](ARCHITECTURE.md)). torch's device queries, the amd-smi and rocm-smi
  tools and RCCL's topology calls run on them.
- Compile time: kernels calling torch's dtype-casting functions (918 of libtorch_hip's carry over 8 MB of PTX) compile
  their shared functions once per machine, apart and cached; the next kernel calling them takes about a second (float
  `hypot` with a bf16 argument: 144 s the first time, its two functions, then 1.6 s; `atan2`, sharing one of them, 41
  s). How: "Compiling" in [ARCHITECTURE.md](ARCHITECTURE.md).

Programs using libraries such as rocALUTION, hipTensor, MAGMA, AOTriton, Composable Kernel and aiter can use the
replacement libraries or run their kernels through the translator. The sections below describe the limits of that
coverage.

## Known gaps

- The amd-smi and rocm-smi tools initialize their library only when `/sys/module/amdgpu` says amdgpu is live, which
  a host with NVIDIA GPUs does not have; `tests/image/smi_cli.py` answers that check to run them. AMD SMI's CPER
  decoding (`amdsmi_get_afids_from_cper`) checks a record's header but yields no field IDs.
- MI455X's compute unit count, XCC count and PCI device ID are not known: gfx1250 devices report 256, 1 and 0.
- Not checked on hardware: the gfx1250 WMMA layouts (k goes to the two lane halves by turns, 128 bits at a time, 6-bit
  elements 32 at a time, as the CDNA 5 ISA's tables give them; scale blocks follow that; the M, N and D placement and
  the scale lanes agree with aiter's WMMA tests' comments; a product alone cannot tell k orders apart), GFX12's 16-bit
  WMMAs of depth 16 and sparse WMMAs (AMD's matrix instruction calculator for RDNA 4), gfx1250's transposing reads
  (LDS and global, 4-, 6-, 8- and 16-bit: taken to follow gfx950's layout), the CDNA 5 sparse WMMA layout (pantheonsim's reading of the CDNA 5 ISA;
  `s_get_barrier_state`'s matches the CDNA 5 ISA's 5.6.2 text field for field), and on MI355X the fp8 conversions and
  sparse-MFMA index bits.
- gfx1250 clusters: none is ever made, as with ROCm 7.2.4 itself: its HIP has no cluster launch attribute
  (`hipLaunchAttributeID` stops at MemSyncDomain), clang rejects `cluster_dims` ("unknown attribute ... ignored")
  and the HSA headers have no cluster field, so every dispatch's cluster is its workgroup (HW_REG_IB_STS2 and
  ttmp6 read no cluster). Cluster barriers, cluster loads and TDM workgroup masks therefore act on the workgroup,
  which is exact on every GPU; a mapping to CUDA clusters (sm_90+) would have no launch to serve.
- MFMA / WMMA / dot accumulation: AMD documents that matrix and dot products round to nearest even, keep (or, for
  f32 MFMA inputs, flush by MODE) denormals and clamp by FP16_OVFL, which zlocm does, but not the order or width in
  which a k-step's products are summed (CDNA 3 / 4 "Matrix fused-multiply-add", CDNA 5 WMMA, LLVM's AMDGPU backend
  models them as intrinsics with no numeric contract): zlocm sums the products one fused multiply-add at a time in
  k order, in f32 (i32, f64), so its last bits can differ from MI355X's where the hardware adds a block's products
  together before rounding. No hardware output is at hand to settle it.
- Transcendental bits: AMD publishes the accuracy of `v_rcp`, `v_rsq`, `v_sqrt`, `v_exp`, `v_log`, `v_sin` and
  `v_cos` (1 ulp for f32, 2^29 ulp for f64, 0.51 ulp for f16), not the tables its hardware computes them with, and
  no gfx950 outputs are at hand: zlocm gives the correctly rounded result, which is the hardware's wherever the
  hardware rounds correctly and within its documented bound elsewhere.
- Semantics the ISA documents leave open, settled by a reading of them (each at its code):
  - The division steps: CDNA 4's `v_div_fmas` scales by a fixed 2^32 (f64: 2^64) where `v_div_scale` scales by
    2^±64 (2^±128); RDNA 3's direction by the scaled quotient's exponent is taken. `v_div_scale`'s "1.0 / S1 ==
    DENORM" is the reciprocal denormal in the instruction's format, and with a denormal quotient too the denominator
    scales down (the text's up would overflow it); `v_div_fixup`'s OVERFLOW case tests the quotient's exponent (the
    text's denominator is always taken earlier), UNDERFLOW is zero. Under these hipcc's division sequence gives the
    correctly rounded quotient for every case tested, overflow and denormal quotients included.
  - CDNA 5's table of dense 8-bit WMMA A has k 64 bits at a time where its block-scale F8 and sparse 8-bit B tables
    have 128; 128 is kept for every 8-bit form, whose k order shows in no unscaled result (`mfma::wmma_run`).
  - NEG_LO / NEG_HI of a sparse WMMA's 16-bit A negate the low and high halves of its registers, as RDNA 4's ISA says;
    CDNA 5's does not say. Reserved f8f6f4 format codes read as FP8, LLVM's operand size for them.
  - An E4M3 block scale's bit 7 is its sign (CDNA 5's table gives 7 bits). E5M3 has no sign: a negative input
    converts to 0, as AMD's float to unsigned conversions saturate; its overflow is NaN, or with FP16_OVFL 0xFE (CDNA
    5 ISA: "with FP16_OVFL controlling overflow behavior").
  - FP4 conversion of NaN gives the largest magnitude with its sign, as ROCm's model (`amd_hip_ocp_host.hpp`) has it.
  - snorm / unorm conversions round to nearest even and saturate, NaN 0 (GCN's pseudocode); GFX9 zeroes the high half
    of `v_cvt_norm_*_f16` as LLVM says it does of the `frexp` ones.
  - `v_log_legacy_f32` is `v_log_f32`; `v_exp_legacy_f32` is `2^x`, 0 below -126 (no denormal results).
  - VOP3, DPP and SDWA abs / neg of `v_pk_fmac_f16` (and DPP's of packed sources) act on both halves of a source.
  - Clamp on the SAD ops saturates the unsigned result, as for `v_add_u32`.
  - Typed buffer stores convert values by the rules of the D3D formats AMD's hardware serves; GFX9's swizzled
    resources, which have no element size field, take 4 bytes.
  - MODE: the rounding and denormal fields apply to arithmetic, not to compares, minimum and maximum, dot products,
    small-float and bf16 conversions or transcendentals (each of which the ISA gives its own rule); of MFMAs only
    the f32 ones' A and B follow the f32 input-denormal flush (CDNA 4 7.4); gfx950's float dot products
    flush input and output denormals (CDNA 4 6.4). Conversions to f16 round to nearest or
    toward zero only (PTX's). IEEE selects the minimum / maximum / median pseudocode's signaling-NaN case; DX10
    clamp takes a clamped NaN to 0; OMOD is ignored under IEEE or with output denormals kept (the ISA's "Output
    modifiers"; LLVM folds none there). FP16_OVFL clamps f16 arithmetic and conversion overflows to +/-65504 (a
    true infinity kept), FP8 conversions' to 0x7E and MFMA f32 overflows to +/-MAX, and saturates MFMA i32 sums
    (once, C added last: the ISA does not say when). On gfx950 a kernel that enables float
    exceptions (COMPUTE_PGM_RSRC2 or a MODE write to EXCP_EN) or reads TRAPSTS has every float arithmetic and
    conversion statement checked: invalid, input denormal, divide by zero, overflow, underflow and inexact go
    into TRAPSTS.EXCP for active lanes, and an enabled one traps (other kernels pay nothing). The transcendentals,
    division steps, minimum / maximum / median and compares are checked from their sources and results (`excp.rs`),
    where the ISA's pseudocode is silent by best reading: `v_div_fixup` raises the division's invalid, denormal and
    divide-by-zero (its text: "generate any invalid, denormal and divide-by-zero exceptions that are a result of the
    division") plus overflow / underflow / inexact of the quotient (quotient times denominator against numerator),
    `v_div_scale` only signaling-NaN invalid and input denormal, `v_div_fmas` as an fma, `v_rcp_iflag_f32` only the
    integer divide by zero ("cannot raise floating-point exceptions"); a transcendental is inexact unless its result
    is exact (residual for `rcp`/`sqrt`, powers of 4 / 2 for `rsq` / `log`, integers for `exp`, quarter turns for
    `sin` / `cos`); min / max / median raise invalid for a signaling NaN and compares also for a quiet one under
    IEEE 754's signaling predicates (`lt le gt ge nlt nle ngt nge`; `lg` / `nlg` quiet as C's `islessgreater`),
    both only in IEEE mode (MODE.IEEE: "opcodes that support exception flag gathering"). DPP / SDWA forms are
    checked on the values they read (DPP: only lanes that write; packed: the halves op_sel / op_sel_hi pick). Not
    checked: matrix, dot and small-float instructions (MFMA "Exceptions: Not Supported"),
    and gfx1250 (its exception registers differ and no public layout is at hand). DEBUG is kept for `s_getreg` and changes nothing.
  - 64-bit DPP sources move as a pair under any DPP control (CDNA 4 calls only row_newbcast legal for them); a
    scalar write to a constant or `src_*` operand code (`v_readfirstlane_b32 src_flat_scratch_base_hi, v0`) is
    dropped.
  - A kernel that switches GPR indexing (MODE.GPR_IDX_EN) or gfx1250's VGPR MSBs from a register anywhere carries,
    with each vector instruction, its indexed form, taken when the run-time state asks for it: correct, and large.
  - A recursing kernel with a dynamic stack has CUDA's per-thread stack raised to 16 times the AMD stack size limit,
    an estimate of PTX frames, which carry the callee's registers: no frame bound is known before ptxas.
- Performance is not modelled: a GPU with fewer SMs than the profile's compute units gives the same results but
  spreads persistent kernels differently, and ptxas takes minutes over the largest kernels the first time.
