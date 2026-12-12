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
  Tensile library, rocSPARSE, rocSOLVER, MAGMA, RCCL, and hipSPARSELt and its Tensile library (112,354 kernels).
  In the ROCm 7.0, 7.1 and 7.2 torch wheels, all but two of rocSPARSE's (dynamic stack).
- hipBLAS: all 1191 functions, most on their cuBLAS counterparts; batched forms cuBLAS lacks loop over the
  unbatched function, and LAPACK-style ones (getrf, getrs, geqrf, gels, trtri) use cuBLAS's batched solvers.
  rocBLAS itself stays ROCm's: its GEMMs go to zlocm's hipBLASLt (through `hipblaslt_ext`), its other kernels are
  translated.
- hipBLASLt: every function of the C API and `hipblaslt_ext` but `matmulIsTuned`. `getAllAlgos` lists the
  algorithms cuBLASLt finds for a 1024 x 1024 x 1024 problem, which callers check against theirs.
- HIP: every function the image's libraries import, on the CUDA driver (`crates/zlocm-hip/src/imp`): strided,
  3D and array copies, managed and virtual memory, pools, IPC, peer access, stream operations and capture, graphs,
  cooperative launches, external memory and semaphores, contexts and the library API. `hipLink*`
  links LLVM bitcode and relocatable code objects with ROCm's comgr (`libamd_comgr.so.3`, found in the image).
  Texture and surface objects and references return `hipErrorNotSupported`, as AMD's runtime does on these
  devices (`hipDeviceAttributeImageSupport` is 0, and HIP's headers make the device-side texture functions
  unavailable for gfx950 and gfx1250).
- Compile time: kernels calling torch's dtype-casting functions (918 of libtorch_hip's carry over 8 MB of PTX) compile
  their shared functions once per machine, apart and cached; the next kernel calling them takes about a second (float
  `hypot` with a bf16 argument: 144 s the first time, its two functions, then 1.6 s; `atan2`, sharing one of them, 41
  s). How: "Compiling" in [ARCHITECTURE.md](ARCHITECTURE.md).

## Open

- `hipblaslt_ext::matmulIsTuned` is not implemented; the benchmark-client measurements
  (`hipblasltGet*Granularity`, `hipblasltGetCUs`) are zero.
- Math libraries other than hipBLAS(Lt) and RCCL (MIOpen, rocFFT, rocSPARSE) are translated, not replaced by
  cuDNN, cuFFT or cuSPARSE.
- Not translated ("What fails" in [ARCHITECTURE.md](ARCHITECTURE.md)): typed (MTBUF) buffer accesses, sub-dword buffer
  loads to LDS, `ds_read_b96_tr_b6` / `ds_load_tr6_b96`, stochastic-rounding conversions, gfx1250 sparse WMMAs with
  INDEX_KEY other than 0, `s_setreg` other than of MODE's denormal fields, kernels of the other wave size, dynamic
  stacks. Swizzled buffer accesses trap.
- `zlocm-ir` and `zlocm-interp` (an IR and a CPU reference interpreter) are skeletons, used by nothing.

## Known gaps

- MI455X's compute unit count, XCC count and PCI device ID are not known: gfx1250 devices report 256, 1 and 0.
- Not checked on hardware: the gfx1250 WMMA layouts (k goes to the two lane halves by turns, 128 bits at a time, as
  aiter's gfx1250 GEMMs load A and B; scale blocks follow that; the M, N and D placement and the scale lanes agree with
  aiter's WMMA tests' comments; a product alone cannot tell k orders apart), gfx1250's transposing LDS reads (taken to
  follow gfx950's layout), the sparse WMMA and `s_get_barrier_state` layouts (pantheonsim's reading of the CDNA 5 ISA),
  and on MI355X the fp8 conversions and sparse-MFMA index bits.
- Performance is not modelled: a GPU with fewer SMs than the profile's compute units gives the same results but
  spreads persistent kernels differently, and ptxas takes minutes over the largest kernels the first time.
