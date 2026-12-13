# Roadmap

The reference stack uses ROCm 7.2.4 and PyTorch 2.11. [Reproduce the checks](DEVELOPMENT.md#tests) ·
[Follow-up results](WORK_ITEMS.md)

## Milestones

| Milestone | Verified result |
|---|---|
| HIP ABI | `libamdhip64.so.7` covers the 523 pinned HIP exports and the 41 additions in the ROCm 7.14.1 audit. [Symbol policy](ARCHITECTURE.md#symbols-and-versions) |
| PyTorch import | Importing PyTorch registers 1,718 fat binaries and 135,573 kernels. `torch.cuda.is_available()` finds the CUDA device, and tensors copy to and from it. |
| ROCm 7.14.1 | PyTorch 2.15.0 passed import, GPU tensor operations and single-rank collectives on the A6000. [Compatibility results](WORK_ITEMS.md#compatibility) |
| `gfx950` translation | ZLOCm translates all 57,627 gfx950 kernels in libtorch_hip. PyTorch tests exercise elementwise operations, reductions, sort, scan, softmax, layer norm and indexing through `hipLaunchKernel`. |
| Dense linear algebra | cuBLASLt runs fp32, fp16 and bf16 `mm`, `addmm`, `linear` and `bmm`. cuBLAS handles float64 and complex products, `mv`, `dot`, and triangular and LU solves. |
| `torch.distributed` | RCCL uses NCCL for all-reduce, broadcast, all-gather, reduce-scatter, all-to-all and its variable-count form, and send and receive. The reference test uses one rank on one GPU. |
| Host installation | `torch_ops.py` passed with PyTorch 2.10, 2.13 and 2.14.1 on ROCm 7.0, 7.1 and 7.2 wheels. The installer recovered from a forced failure. A fresh Python environment loaded the replacement HIP library, and `--undo` restored the original SHA-256 digest. |
| PyTorch operators | The OpInfo run passed 2,276 checks and skipped 289. It compares forward and float32 backward with CPU results. Separate tests cover MIOpen convolution, AOTriton attention and rocSOLVER factorizations. |
| Triton and Inductor | `triton_ops.py` checks runtime-compiled `tl.dot` in fp32, fp16, bf16 and fp8, `tl.dot_scaled` with fp8 and fp4, reductions, scans, atomics and flash attention. `torch_compile.py` compares Inductor with eager execution, including max-autotune. |
| aiter assembly | `aiter_asm.py` checks top-k softmax, bf16 and FP4 GEMMs and paged attention with bf16 and FP8 caches. aiter's own tests cover fmha v3 forward and backward, MLA prefill and decode, paged attention, FP8 block-scale and int8 GEMMs, and two-stage MoE (`logits_diff`). A kernel that exceeds device LDS capacity uses global memory. The RTX A6000 provides 99 KiB per block. For `wvSplitKQ`, lanes past K reuse their last chunk when K is not a multiple of 2048, reproducing aiter's incorrect result on MI355X. |
| SGLang decode | With the `gfx950` defaults, SGLang decodes Qwen2.5-0.5B-Instruct using aiter attention, Composable Kernel prefill and HIP graphs. Each token matches the float32 CPU model's choice or comes within 0.25 of its log probability. Set `ZLOCM_MODEL` for `sglang_decode.py`. |
| `gfx1250` translation | The wave32 and WMMA tests pass with `ZLOCM_ARCH=gfx1250`. The intentional GPU fault test uses its own opt-in. `zlocm check` translates and assembles all 35 aiter gfx1250 assembly kernels in five minutes, with ptxas using at most 5 GB per kernel. The sparse WMMA and `s_get_barrier_state` layouts follow pantheonsim's reading of CDNA 5 and await a hardware comparison. |

## Coverage

- `zlocm coverage` translates all 112,354 gfx950 kernels in the reference copies of libtorch_hip, rocBLAS and
  Tensile, rocSPARSE, rocSOLVER, MAGMA, RCCL, and hipSPARSELt and its Tensile library. It also translates the
  gfx950 kernels in the libraries bundled with the ROCm 7.0, 7.1 and 7.2 PyTorch wheels.
- The instruction census translates each opcode and encoded form in `tests/data/<arch>/opcodes.txt` and
  `forms.txt` as a one-instruction kernel. It covers modifiers, SDWA, DPP16 and DPP8, constants, `null` operands
  and integer clamp for both architectures. The tests are `every_*_opcode_translates` and
  `every_*_form_translates`. [Translation failures](ARCHITECTURE.md#what-fails)
- hipBLAS implements 1,191 functions, most through cuBLAS. For a batched form that cuBLAS lacks, it calls the
  unbatched function in a loop. LAPACK-style calls such as getrf, getrs, geqrf, gels and trtri use the batched solvers.
- rocBLAS: all 1214 C functions and the 918 C++ exports (`rocblas_internal_*` templates and
  `rocblas_internal_ostream`, which the real rocSOLVER runs on), most on their cuBLAS counterparts; most
  strided-batched forms cuBLAS lacks run every batch in one launch of zlocm's generic kernels, the other batched and
  `_64` forms loop. The mixed-type `_ex` functions use cuBLAS and ZLOCm's kernels. On `gfx950`, solution indices,
  validation and fitness queries come from ROCm's rocBLAS. The default compute path uses cuBLAS and ZLOCm kernels.
  `ZLOCM_TENSILE=1` runs the supported GEMMs through translated Tensile kernels. `gfx1250` uses cuBLAS solution IDs.
  The PyTorch test exercises TunableOp with rocBLAS solutions.
- rocSOLVER exposes 965 C functions and uses ROCm or ZLOCm rocBLAS handles through the public C API. It calls
  cuSOLVER when an equivalent driver exists and the problem size exceeds 32. It dispatches a contiguous batch
  of `syevd` as one call. ZLOCm's kernels cover small problems, sparse refactorization and operations cuSOLVER lacks.
  CUDA 13 omits cuSOLVER's Rf API.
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
- RCCL uses NCCL with RCCL 2.27.7's version, error strings and window registration. It implements all-to-all,
  variable-count all-to-all, gather and scatter with grouped sends and receives. An error leaves the group open,
  as in RCCL. All-reduce with bias uses NCCL plus a bias kernel. A single rank copies the input. Nonblocking
  communicators return without a wait. ZLOCm runs FP8 reductions in gfx950 arithmetic below sm_90 and rejects
  an unsupported architecture for all-reduce with bias at group end. It provides fallbacks for `ncclCommShrink`
  and `ncclGroupSimulateEnd` and maps `RCCL_LL128_FORCE_ENABLE` and `RCCL_LOG_ROCTX` to NCCL settings. Deprecated
  MSCCL calls succeed without effect. `rcclGetAlgoInfo` returns `ncclInvalidUsage`. NCCL sets collective reduction
  order. RCCL-specific algorithms, transports and diagnostics require the original runtime. NCCL versions before
  2.22 lack simulated-group timing estimates.
- rocFFT, hipFFT and hipFFTW use cuFFT. Multi-device plans transform each brick on its device and transpose across
  devices. Callbacks are device-specific and scaling uses the transform precision. The trace includes hipFFT
  calls into rocFFT. ZLOCm requires the pinned ROCm 7.2.4 librocfft for setup and plan creation. It runs translated
  ROCm kernels for half precision, layouts beyond cuFFT's address modes and fields outside multi-device plans.
  These paths preserve ROCm's work buffer sizes, fused callbacks and results. The original library supplies plan,
  profile, kernelio, rtc, tuning and graph logs. `rocfft_plan_get_print` omits the kernel tree.
- HIP covers strided, 3D and array copies, managed and virtual
  memory, pools, IPC, peer access, stream capture, graphs, cooperative launch, external memory and semaphores,
  contexts, the library API and `__managed__` variables. Stream memory operations support masks, unsigned
  comparisons, and atomic add and subtract.
  Kernels with dynamic stacks honor the stack size limit. `hipLink*` accepts SPIR-V through `libamd_comgr.so.3`,
  and hipRTC uses comgr for compilation. gfx1250 HIP launches and HSA metadata packets support strided L2 prefetch
  on Ampere and later.
  Texture and surface calls validate arguments and return
  `hipErrorNotSupported` for gfx950 and gfx1250, where HIP reports `hipDeviceAttributeImageSupport = 0`. The
  hostcall service handles device printf, malloc and free. roctracer uses `hipRegisterTracerCallback` for API
  and activity callbacks. `hipGetCmdName` returns AMD's command names.
- HSA runtime: ROCr 7.2.4's API and the versioned `_amdgpu_r_debug` symbol on zlocm's HIP. The API includes agents,
  pools, signals, AQL queues, executables and AMD's extensions. ROCm's rocminfo runs on it. The HSA integration
  tests run regular and extended AQL dispatches, share counted queue rings, and check the clock used by roctracer.
  Software PC sampling produces host-trap records for translated AQL dispatches. HSA exports DMA-BUF descriptors from CUDA device
  allocations on supported GPUs. SPM, graphics import and images on `gfx950` return the corresponding ROCr failure
  statuses.
- AMD SMI and ROCm SMI use NVML for device lists, memory, sensors and PCIe health counters.
  AMD SMI validates the ECC InfoROM checksum through NVML. `amdsmi_get_afids_from_cper` matches
  the pinned AMD decoder's field IDs and counts for the supplied records. [SMI architecture](ARCHITECTURE.md#amd-smi-and-rocm-smi)
- The JIT compiles and caches shared dtype-casting functions apart from each PyTorch kernel. In libtorch_hip,
  918 kernels carry over 8 MB of PTX. The recorded bf16 `hypot` run took 144 seconds for the first compile and
  1.6 seconds with its two functions cached. `atan2`, which shares one of those functions, took 41 seconds.
  [Compilation](ARCHITECTURE.md#6-compiling)

rocALUTION, hipTensor, MAGMA, AOTriton, Composable Kernel and aiter use ZLOCm's replacement libraries, translated
kernels or both.

## Compatibility limits

- `amd-smi` and `rocm-smi` check `/sys/module/amdgpu` before loading their libraries. The CLI test supplies the
  expected result on NVIDIA hosts. CPER collection requires root and a driver exposing `nvmlSystemGetCPER_v1`.
  To decode a captured record, pass its bytes to `amdsmi_get_afids_from_cper`.
- HIP reports 256 WGPs for the MI455X profile. It uses fallback values of 1 for the XCC count and 0 for the PCI
  device ID.
- Some RCCL device-side APIs require the AMD runtime. The HIP chunk profiler requires CUDA 13.1 CUPTI.
  [Version results](WORK_ITEMS.md#compatibility)
- Hardware comparisons are pending for gfx1250 WMMA, transposing reads (4, 6, 8 and 16 bits in LDS and global
  memory), and MI355X FP8 conversions and sparse-MFMA index bits. The gfx1250 dense WMMA layout assigns blocks of
  128 bits from K to alternating lane halves, with 32 elements per block for 6-bit types. Scale blocks follow K.
  The M, N and D placements and scale lanes match aiter's test comments. An unscaled product alone cannot identify
  the K order. gfx1250 transposing reads follow gfx950's layout. GFX12's depth-16 WMMA and sparse WMMA layouts use
  AMD's RDNA 4 matrix calculator. CDNA 5 sparse WMMA follows pantheonsim's interpretation. `s_get_barrier_state`
  follows the fields in CDNA 5 ISA section 5.6.2.
- gfx1250 kernels exchange LDS data across workgroups using fixed or launch-selected cluster dimensions.
  The cooperative path supports split barriers, a full workgroup's LDS in device memory, and HIP stream
  capture. [Cluster translation](ARCHITECTURE.md#5-ptx)
- ZLOCm follows AMD's documented rounding, denormal and FP16_OVFL rules for matrix and dot products. AMD's ISA
  and LLVM intrinsics leave the order and width of the K-step accumulation unspecified. ZLOCm accumulates fused
  multiply-adds in K order in f32, i32 or f64. MI355X can differ in the last bits if it rounds after adding a block
  of products.
- ZLOCm returns correctly rounded results for `v_rcp`, `v_rsq`, `v_sqrt`, `v_exp`, `v_log`, `v_sin` and `v_cos`.
  AMD documents error bounds of 1 ulp for f32, 2^29 ulp for f64 and 0.51 ulp for f16. Comparing exact bits needs
  gfx950 hardware results.

### Instruction interpretations

The following implementations resolve details that the instruction manuals leave open.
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
- MODE's rounding and denormal fields govern arithmetic. Comparisons, min and max, dot products, low-precision
  conversions and transcendentals follow their instruction rules. For MFMA, the f32 inputs A and B honor the f32
  input flush mode (CDNA 4 section 7.4). gfx950 floating-point dot products flush both input and output denormals
  (CDNA 4 section 6.4). PTX conversions to f16 use round-to-nearest or round-toward-zero.
- IEEE mode selects the signaling-NaN rules for min, max and median. DX10 clamp maps a clamped NaN to 0. ZLOCm
  ignores OMOD in IEEE mode or when the mode preserves output denormals. FP16_OVFL clamps f16 overflow to
  ±65,504 and preserves true infinities. It clamps FP8 conversions to `0x7E` and MFMA f32 overflows to ±MAX.
  MFMA i32 saturates once after adding C. The ISA leaves the saturation order open.
- On gfx950, enabling exceptions through `COMPUTE_PGM_RSRC2` or `MODE.EXCP_EN`, or reading `TRAPSTS`, enables
  checks on floating-point arithmetic and conversions. ZLOCm records invalid, input denormal, divide by zero,
  overflow, underflow and inexact in `TRAPSTS.EXCP` for active lanes. An enabled exception traps. The translator
  omits these checks in kernels that neither enable exceptions nor read `TRAPSTS`.
- `excp.rs` derives flags from operands and results where the ISA leaves details open. `v_div_fixup` reports
  invalid, denormal and divide by zero, plus overflow, underflow and inexact. It detects inexactness by comparing
  the quotient times the denominator with the numerator. `v_div_scale` reports signaling-NaN invalid and input
  denormal. `v_div_fmas` follows FMA. `v_rcp_iflag_f32` reports the integer divide-by-zero flag.
- A transcendental raises inexact unless its result is exact. The checks use a residual for `rcp` and `sqrt`,
  powers of 4 or 2 for `rsq` and `log`, integer inputs for `exp`, and quarter turns for `sin` and `cos`. In IEEE
  mode, min, max and median report invalid for signaling NaNs. Comparisons also report invalid for quiet NaNs
  with the signaling predicates (`lt le gt ge nlt nle ngt nge`). `lg` and `nlg` use quiet predicates like C's
  `islessgreater`.
- DPP and SDWA check the values their forms read. DPP checks lanes that write, and packed forms follow `op_sel`
  and `op_sel_hi`. The translator omits these exception checks for matrix, dot and small-float instructions, and
  for gfx1250, whose exception register layout awaits public documentation. It preserves DEBUG for `s_getreg`.
- 64-bit DPP sources move as a pair under any DPP control (CDNA 4 calls only row_newbcast legal for them); a
  scalar write to a constant or `src_*` operand code (`v_readfirstlane_b32 src_flat_scratch_base_hi, v0`) is
  dropped.
- A kernel that switches GPR indexing (MODE.GPR_IDX_EN) or gfx1250's VGPR MSBs from a register anywhere carries,
  with each vector instruction, its indexed form, taken when the run-time state asks for it: correct, and large.
- A recursing kernel with a dynamic stack has CUDA's per-thread stack raised to 16 times the AMD stack size limit,
  an estimate of PTX frames, which carry the callee's registers: no frame bound is known before ptxas.

### Timing on NVIDIA

A device with fewer SMs than the emulated profile's CU count schedules persistent kernels differently. The first
ptxas compilation can take minutes for the largest kernels. Measure AMD performance on AMD hardware.
