# Architecture

zlocm runs ROCm programs, container images included, on GPUs that are not AMD. It is ZLUDA the other way round:
ZLUDA replaces CUDA's libraries so CUDA programs run on AMD GPUs; zlocm replaces ROCm's so ROCm programs run on
NVIDIA GPUs. The image is never changed: zlocm's libraries are mounted over ROCm's.

The goal is correctness, so that a ROCm stack can be tested without AMD hardware. Performance is not a goal: it
cannot answer how fast a program is on an AMD GPU.

## Layers

```
ROCm image (unchanged)
  torch, SGLang, aiter, ...   host code: runs as is on the x86 CPU
        │ HIP API calls
  ┌─────▼──────────────────────────────────────────────┐
  │ zlocm-hip: libamdhip64.so.7                         │  device, context, memory, stream, event,
  │   HIP call ─▶ CUDA driver call (zlocm-cuda)         │  module, launch, occupancy, symbols
  │   hipLaunchKernel ─▶ kernel path                    │
  └─────┬──────────────────────────────────────────────┘
        │ gfx950 code object
  ┌─────▼──────────────────────────────────────────────┐
  │ kernel path                                         │
  │   zlocm-loader  code object, descriptor, metadata,  │
  │                 load image (segments, relocations)  │
  │   zlocm-isa     profiles; gfx950 decoder            │  opcode tables generated from llvm-mc
  │   zlocm-ptx     gfx950 machine code ─▶ PTX          │  ─▶ cuModuleLoadDataEx, cuLaunchKernel
  │   zlocm-ir, zlocm-interp                            │  skeletons, unused by the path
  └────────────────────────────────────────────────────┘
  ┌────────────────────────────────────────────────────┐
  │ zlocm-blas: libhipblaslt.so.1 ─▶ cuBLASLt           │  torch matmul, linear algebra
  │             libhipblas.so.3   ─▶ cuBLAS             │
  └────────────────────────────────────────────────────┘
  math libraries (planned): MIOpen ─▶ cuDNN, hipFFT ─▶ cuFFT, ...
```

## The HIP layer

### One list of entry points

`crates/zlocm-hip-sys/src/hip.rs` declares the HIP runtime API. `zlocm-bindgen` generates it from ROCm 7.2.4's
headers, running inside a ROCm image where libclang and the headers are (`tools/bindgen.sh`). The same run writes
`crates/zlocm-hip-sys/exports.txt`: every symbol the real `libamdhip64.so.7` exports, with its symbol version.

`zlocm-hip-macros::hip_entry_points!` reads both files at compile time. For each declared function the real
library exports, it emits an `extern "C"` definition with the declared signature:

- names listed in `crates/zlocm-hip/src/lib.rs` call `crate::imp::<name>`, which has the same signature;
- every other name returns `hipErrorNotSupported` (or the return type's equivalent) and logs itself once.

26 exports have no declaration in any public header: the registration calls hipcc puts in every HIP binary's
constructors (`__hipRegisterFatBinary`, `__hipRegisterFunction`, ...), `__hipPush/PopCallConfiguration`, two
C++-mangled launch functions, legacy `R0000` variants and GL interop. They are written by hand in
`crates/zlocm-hip/src/extra.rs`, with signatures from ROCm's CLR sources.

This follows ZLUDA's `zluda_bindgen` and `cuda_macros`.

### Symbols and versions

Binaries linked against ROCm import versioned symbols (`hipMalloc@hip_4.2`, 17 versions from `hip_4.2` to
`hip_7.2`). The dynamic loader refuses a library that lacks a version a binary needs, so zlocm's library carries
the same versions.

A Rust `cdylib` cannot: rustc passes its own anonymous version script, which the linker will not combine with a
named one. `zlocm-hip` is therefore built as a static library and `tools/build-hip.sh` links
`target/zlocm/libamdhip64.so.7` with the soname `libamdhip64.so.7` and a version script made from `exports.txt`.
`tests/image/check_exports.sh` checks the result against `exports.txt`.

Left out: `__gnu_f2h_ieee` and `__gnu_h2f_ieee`. Rust's compiler_builtins defines both with hidden visibility,
which wins at link time, and no binary in the ROCm 7.2.4 image imports them from libamdhip64.

### Every entry point

`crates/zlocm-hip/src/entry.rs` wraps every call:

- a panic becomes `hipErrorUnknown` instead of unwinding into C;
- an error result becomes the thread's last error, which `hipGetLastError` returns and clears (it and
  `hipPeekAtLastError` do not set it themselves);
- `ZLOCM_LOG` selects logging: `unimplemented` (default; each unimplemented function once), `trace` (every
  call) or `off`.

### Handles pass through

HIP was modelled on CUDA, so its handles map one to one and are passed through without translation tables:

| HIP | CUDA |
|---|---|
| device pointer | `CUdeviceptr` |
| `hipStream_t` | `CUstream`; null and `hipStreamPerThread` (2) mean the same in both |
| `hipEvent_t` | `CUevent` |
| `hipCtx_t` | the device's primary `CUcontext` |
| `hipError_t` | `CUresult`: HIP took over CUDA's codes |

Stream, event, host-allocation and host-registration flags also have the same bits. Copies use `cuMemcpy` /
`cuMemcpyAsync` whatever the `hipMemcpyKind`, since with unified addressing every pointer says where it lives.

### Devices and contexts

HIP has a current device per thread. zlocm keeps it in a thread local and, before any call that needs a context,
makes that device's CUDA primary context current on the thread (`crates/zlocm-hip/src/imp/ctx.rs`). Primary
contexts are retained on first use and kept for the life of the process.

A device reports two kinds of properties (`crates/zlocm-hip/src/imp/device.rs`):

- what it is, from the architecture profile chosen by `ZLOCM_ARCH` (default `gfx950`): name, `gcnArchName`,
  wave size, compute units, LDS size, `major.minor` (9.5 for gfx950). Kernels compiled for the architecture may
  assume these.
- what it has, from the CUDA device: memory size, clocks, L2, PCI location, UUID. `sharedMemPerBlock` is the
  profile's LDS (160 KiB on gfx950), which aiter checks its kernels against, though a CUDA block may have less
  (99 KiB on an RTX A6000): a kernel needing more has its LDS in global memory (see Launch).

Reporting the profile's compute units (256 for an MI355X) on a GPU with fewer SMs keeps results the same but
changes how persistent kernels spread over the GPU.

`hipGetProcAddress` gives the form of a function a HIP version names, as AMD's does: for a version from 6.0 the
`R0600` one where there is one (`hipGetDeviceProperties` then fills the 6.0 `hipDeviceProp_t`), for an earlier
one the `R0000`. It finds them among the library's own exports, which works when the library was loaded
`RTLD_LOCAL` (Triton loads it so).

Programs that ask ROCm's tools what GPUs there are (aiter, sglang) find them through `tools/rocminfo` and
`tools/offload-arch`, which `tools/run.sh` mounts over the image's (those read the KFD driver, which a CUDA machine
lacks): each NVIDIA GPU is an agent of the profile's architecture, name and compute units, with its own memory.

### Architecture profiles

`crates/zlocm-isa/src/lib.rs` holds one row per supported source architecture. Each value was checked against
ROCm 7.2.4's compiler in the image: wave size from code object metadata, LDS limit from the compiler's error,
matrix ISA from which builtins compile, `EF_AMDGPU_MACH` from compiled objects.

| | gfx950 (MI355X) | gfx1250 (MI455X) |
|---|---|---|
| encoding family | GFX9 | GFX12 |
| wave size | 64 | 32 |
| LDS per workgroup | 160 KiB | 320 KiB |
| matrix instructions | MFMA | WMMA |
| `EF_AMDGPU_MACH` | 0x4f | 0x49 |
| compute units | 256 | unknown (reported as 256) |
| VGPRs a lane addresses (comgr's ISA metadata) | 512 | 1024 |
| XCCs | 8 | unknown (reported as 1) |
| PCI device ID (pci.ids) | 0x75a3 | unknown (reported as 0) |

## The kernel path

A HIP binary's kernels are AMD GPU machine code. ROCm ships no intermediate form comparable to PTX, so kernels are
translated from machine code, one kernel at a time, when it is first launched on a device.

1. **Finding the code.** `__hipRegisterFatBinary` / `__hipRegisterFunction` record each binary and its kernels'
   host stubs; `hipModuleLoadData` takes a code object, a bundle or a fat binary. `zlocm-loader` picks the code
   object of the reported architecture (`extract_for`: in a zstd-compressed bundle, decompressing as a stream and
   keeping only that architecture's entries, not the whole bundle) and reads its kernels: the 64-byte kernel
   descriptor, the msgpack metadata (`NT_AMDGPU_METADATA`: arguments, hidden arguments, sizes) and the code.
2. **Loading the code object.** Per device, its `PT_LOAD` segments are copied to device memory and its
   `R_AMDGPU_RELATIVE64` relocations applied (`Program::base`). Constant data, jump tables and `__device__`
   variables (`__hipRegisterVar`, `hipModuleGetGlobal`, `hipMemcpyToSymbol`) live there, and `s_getpc_b64` returns
   addresses in it. Where it is loaded is a launch parameter (`codebase`), not a constant in the PTX, so the PTX
   of a kernel is the same in every process and its compiled form can be cached.
3. **Decoding.** `zlocm-isa` decodes gfx950 instructions (SOP*, SMEM, VOP1/2/3/3P/C with DPP and SDWA, FLAT /
   GLOBAL / SCRATCH, DS, MUBUF) and gfx1250's (`gfx12.rs`: the same plus VOPD / VOPD3 dual issue, DPP8, 64-bit
   literals, VBUFFER) into one instruction type; gfx1250 mnemonics are renamed to their gfx950 equivalents where
   one exists (`crates/zlocm-ptx/src/gfx12.rs`), so most of the translation is shared. Its opcode tables are
   generated by disassembling every opcode with the image's own `llvm-mc` (`tools/gen-isa.sh`). The code translated is what is reachable from the kernel's entry, following
   branches and `s_setpc_b64` jumps to computed addresses (jump tables, and Tensile's long branches through a
   register set to a constant). A function called with `s_swappc_b64`
   (its address resolved from the `s_getpc` + PC-relative-add pattern, or the GOT) becomes a PTX `.func`.
   The pattern is looked for in the 512 instructions before the call: branches out of that window are allowed,
   branches into it are not unless they come from after the call along a path that does not write the register
   pair (loops around the call). Failing that, a pair written only by one `s_getpc` sequence in the whole kernel
   holds its address; callee-saved SGPRs keep it across calls. Each callee is
   translated once per module; its parameters are the registers it and its callees use (passed in and back,
   four per `.param` move); its return (an `s_setpc_b64` to an address it did not compute) is `ret`. In a kernel,
   `s_call_b64` is a subroutine of the kernel's own code (MIOpen's hand-written kernels): a jump, and an
   `s_setpc_b64` the kernel did not compute there goes to one of the addresses it may hold (return addresses
   and every `s_getpc`-relative address in the kernel), compared in turn. Kernel arguments preloaded into SGPRs
   are loaded by the 256 bytes of code at the entry, which preloading hardware skips and zlocm runs.
4. **Execution model.** A wave of 64 lanes is one 32-thread warp: each thread runs lanes `l` and `l + 32` (two
   "halves", registers `%v<n>_0` / `%v<n>_1`). So cross-lane operations (DPP, `ds_bpermute`, `readlane`,
   ballots) stay inside a warp (`shfl.sync`, `vote.sync`). A gfx1250 wave of 32 lanes is one warp with one lane
   per thread. AMD control flow is scalar: SGPRs are ordinary
   registers, equal in every thread of the warp, and branches are `bra.uni`; vector instructions are predicated
   on the lane's exec bit. A 64-bit lane mask keeps half `h` in `s[base + h]` at bit `%laneid`. Every lane reads
   its sources before any lane writes: vector results are committed at the end of each instruction. MFMA ignores
   exec, as the ISA says: it reads and writes every lane (aiter's skinny GEMMs pass it lanes past the end of K).
   A wave's VGPRs start as 0 (PTX's would be undefined; such kernels read registers they never loaded). VOP3 abs
   and neg of a 16-bit float source act on bit 15. `v_log_f32` is accurate to an ulp or two, as AMD's is
   (`lg2.approx`'s error is absolute: thousands of ulps near 1), and `v_exp_f32` within about one.
5. **PTX.** The entry takes the kernarg segment and an HSA dispatch packet as parameters; the prologue sets up
   the user and system SGPRs and VGPR work-item ids the descriptor asks for. LDS is dynamic shared memory,
   scratch is `.local` per half, FLAT addresses are told apart by zlocm's apertures (`src_shared_base`,
   `src_private_base`): a FLAT access becomes one access at a CUDA generic address (shared or local window by
   the aperture). Unaligned memory accesses, legal on AMD, call byte-by-byte helper functions; an aligned
   dwordx2 / x4 is one vector access. Accesses with sc0 / sc1 are acquire (loads) or release (stores) at GPU
   scope; cache write-back / invalidation are fences. `s_memtime` reads `%clock64`, `s_memrealtime` the global
   timer at 100 MHz. Between `s_set_gpr_idx_on` and `s_set_gpr_idx_off`, a `v_mov_b32` writing a VGPR indexed by
   M0 writes each VGPR the kernel allocates whose index matches, and one reading an indexed VGPR selects among them;
   any other VALU instruction has its indexed sources gathered into spare registers the same way, runs on those,
   and its result is scattered to the VGPR the index names. `s_setvskip` sets VSKIP, while which vector
   instructions are skipped (it is ANDed out of EXEC). `ds_swizzle_b32` is a shuffle in its quad-permute or
   bitmask (and, or, xor within 32 lanes) form.
   `s_getreg_b32` reads HW_ID from the warp and SM numbers, MODE as the `s_setreg`s before it in the code left it,
   and 0 for the others (one XCC, no traps). `s_setreg` of MODE's denormal fields is kept for that (translated code
   keeps denormals whatever they say: PTX without `.ftz`); any other register, field or rounding mode is refused.
   The OCP 8-bit float conversions (`v_cvt_*fp8*`, `v_cvt_*bf8*`, the `scalef32` forms multiplying by their
   scale) are integer arithmetic: sm_86 has no fp8 types; so are gfx950's fp4 (E2M1) ones, which round to nearest
   even and saturate at 6, a byte picked by OPSEL as hipcc's builtins set it. `global_load_lds_dword{,x3,x4}`
   write each lane's dwords to LDS at M0 plus the offset plus the lane's place, as many dwords per lane. f64 atomic min / max are compare-and-swap loops.
   A call through a register the code sets to one of several functions (Tensile's activation functions) compares
   the address against each and calls the matching one. `s_trap` prints the wave's state and traps. As on AMD
   hardware, LDS accesses past the work-group's allocation are dropped (stores) or read 0 (loads); MIOpen's
   Winograd kernels park idle lanes' stores there.
   Buffer (MUBUF) accesses compute the address from the 128-bit resource and check the range per dword as the
   ISA does (`crates/zlocm-ptx/src/buffer.rs`): by index with idxen, by soffset plus offset otherwise whatever the
   stride (aiter's paged attention reads past its query rows through stride-4 resources, which must read 0; Tensile's
   GEMMs read the rows past K of their last K tile through soffset, which the ISA's formula leaves out but the
   hardware counts), never for add_tid without idxen; a resource with data format 0 is disabled. LDS writes past the workgroup's LDS (DS atomics,
   loads to LDS) are dropped. MFMA (`crates/zlocm-ptx/src/mfma.rs`)
   is an unrolled product: for each output element of each half, the lanes holding its A and B inputs (from AMD's
   layouts, with CBSZ / ABID / BLGP) are fetched by `shfl.sync` and accumulated with `fma` (f32, f16, bf16,
   fp8 / bf8 converted in software), `dp4a` (i8) or f64 `fma`. In the f8f6f4 forms CBSZ and BLGP give the formats
   of A and B instead (fp8, bf8, fp6, bf6, fp4: 8, 6 or 4 registers per lane), and a 6-bit element may straddle
   two registers. An 8-bit operand (256 bits a lane) is two 128-bit chunks: the lane groups take turns along k a
   chunk at a time (32x32x64: lanes 0-31 hold k 0-15 and 32-47), as composable_kernel's "NumAccess of 2" says
   and Triton's `dot_scaled` results confirm; 4- and 6-bit operands are contiguous. The scaled forms
   (`v_mfma_scale_f32_*_f8f6f4`, a 16-byte instruction whose `v_mfma_ld_scale_b32` prefix names the scale
   registers and, in OPSEL / OPSEL_HI, the byte) multiply each product by the E8M0 scales of its 32-element block,
   row `i`'s block `b` held by lane `i + m * b`. Sparse MFMA (`v_smfmac`) holds two of every four A elements along k, in the dense layout of half
   the k, with two index bits per element in src2 (the set ABID picks): each product takes the B element of the
   four the index names. GFX950's lane swaps (`v_permlane{16,32}_swap`) are shuffles; transposing LDS reads
   (`ds_read_b64_tr_b{4,8,16}`, and gfx1250's `ds_load_tr{4,8}_b64` / `ds_load_tr16_b128` taken to follow the same
   layout, the one Triton's lowering of the gfx950 ones assumes) read each element where its source lane's address
   says.
   `.maxntid` comes from the kernel's maximum workgroup size, since two lanes per thread double register use.
   gfx1250 specifics: workgroup ids come in TTMP registers (architected SGPRs), `s_wait_*` and `s_delay_alu` are
   no-ops, VGPR numbers past 255 come from `s_set_vgpr_msb` (2 bits each for src0, src1, src2 and the destination,
   as LLVM assigns them per encoding), `v_movrel*` index VGPRs by M0, buffer resources hold a 57-bit base and a
   45-bit record count, `v_permlane16` / `v_permlanex16` are shuffles, the asynchronous global-LDS copies are made
   as the instruction runs, the cluster barrier is the workgroup's (no launch makes clusters), named barriers
   follow LLVM's model of them (an expected count of waves per id, set by `s_barrier_init` or a signal whose M0
   gives one, lowered by `s_barrier_leave`; kept in a small `.shared` array with the counts `s_barrier_signal_isfirst`
   needs) and a signal is PTX barrier `id` over that many warps (barrier 16, past PTX's, a count and generation in
   shared memory), `s_get_barrier_state` reading that state, and scalar float ops are PTX float ops. `v_cvt_scale_pk8` / `pk16` scale by one E8M0 byte of a lane's
   scale register, picked by `scale_sel` as composable_kernel's `scaled_type_convert.hpp` tabulates it. WMMA (`mfma::wmma`: f32, f16, bf16, fp8 / bf8, iu8, f8f6f4 with the formats in OPSEL /
   OPSEL_HI, 32x16x128 f4, the scaled forms with E8M0, E5M3 or E4M3 block scales, and the sparse forms,
   16-bit of depth 64 and 8-bit of depth 128, whose A and B the sparse layouts of the CDNA 5 ISA (as pantheonsim
   reads it) are moved into the dense ones by shuffles and A expanded by its 2:4 index) is one PTX function per kind
   of WMMA, a loop over k on local copies of A and B (`Em::outline`, which also holds the transposing reads and the
   fp8 conversion): aiter's attention kernels have nearly 3,000 WMMAs, which written out at each, or calling an
   unrolled function (whose registers ptxas saves the kernel's around at every call), took ptxas over 15 minutes
   or 14 GB; now about 70 seconds and 3 GB.
6. **Compiling.** CUDA's JIT (`cuLink*`) makes a cubin of the PTX, kept on disk by a hash of the PTX, the target
   and the driver version (`crates/zlocm-hip/src/cache.rs`, `ZLOCM_CACHE`). Most kernels compile in well under a
   second, but kernels that call torch's dtype-casting functions (tens of thousands of instructions) take ptxas
   one to two minutes and up to 9 GB. Those functions are the same in every kernel calling them, so such a kernel
   (functions over 4 MB of PTX) is also translated in parts (`Module::parts`): each function compiles alone to a
   relocatable cubin (nvPTXCompiler, `crates/zlocm-hip/src/ptxc.rs`, when `ZLOCM_PTXCOMPILER` names it), cached
   apart, and the kernel's own PTX is linked with them; the next kernel calling them compiles in about a second
   (`ZLOCM_SPLIT_BYTES` lowers the 4 MB: the tests compile every kernel with functions so). `zlocm precompile`
   compiles a library's functions into the cache ahead of time.
   A function or kernel of more than 16,000 lines is also cut into pieces (`crates/zlocm-ptx/src/split.rs`,
   `ZLOCM_RUN_LINES`): regions of that many lines become functions called with the state they name (and EXEC);
   the branches leaving a region are its exits, and the piece returns which it took for its caller to branch there.
   A region may also be entered at an instruction's label from outside it (a case of a switch on the dtype, a
   loop's head): those are its entries, the caller's label setting the entry's number and branching back to the
   call, the piece branching there first. A piece makes the values a called function makes for itself, so the
   kernel's or function's own start (up to `//@begin`) never goes into one, nor its parameters. The compiler's
   out-of-line blocks (a rare path put far after the code, branching back into its middle) are first moved next to
   the branch to them, jumped over (`split::place`). ptxas's memory grows faster than a function's size: torch's
   largest dtype-casting function (22 MB of PTX) took it over 50 GB, and cut in pieces about 4 minutes and 2 GB;
   the cast functions of the mixed-dtype `hypot` and `add` kernels, which only entries let be cut, went from two
   to ten minutes of ptxas each to 10 to 40 seconds. The unit tests put every piece back where it is called and
   compare with the code uncut (out-of-line blocks placed alike).
   The cache makes all of it once per machine, and a process compiles PTX over 4 MB one at a time; a kernel's
   other functions compile on up to 8 threads (`ZLOCM_COMPILE_THREADS`).
   A kernel's functions are translated on every core, twice: once for the registers each names (the state its
   callers pass), then for its definition, so that no more than the result is held (RCCL's generic kernels are
   1,800 functions and 3 GB of PTX). A kernel of over a million instructions is translated alone in the process;
   one whose functions pass 256 MB of PTX is made only in parts (`Module::ptx` is empty).
7. **Launch.** The grid is unchanged; a workgroup of `T` work-items is `ceil(T / 64) * 32` threads (`T` rounded
   up to 32 on gfx1250). zlocm fills
   the hidden arguments and the packet, and passes LDS size as dynamic shared memory (allowed above 48 KiB). A
   kernel needing more than the architecture's LDS fails its launch with `hipErrorInvalidValue`. One needing more
   than a block can have on the device (gfx950 allows 160 KiB, an RTX A6000 99 KiB), said once on stderr, runs a
   second translation of the kernel whose LDS is global memory (`translate_global_lds`): a pool for the kernel of
   one slot per workgroup that can be resident (SMs times blocks per SM), passed as a fourth parameter. A header
   (slot count, stride, offset of slot 0) and a flag word per slot lead it. Thread 0 of each workgroup takes a free
   slot (`atom.cas` from slot `ctaid.x` mod n) and keeps its address, the LDS size and a count of ended warps in 32
   bytes of shared memory; every LDS access is to that slot, and the last warp to end frees it. `ZLOCM_GLOBAL_LDS=1`
   puts every kernel's LDS there, which the kernel tests also run with.

Not translated yet: typed (MTBUF / format) and swizzled buffer accesses, `ds_read_b96_tr_b6`, stochastic-rounding
conversions; on gfx1250 sparse WMMAs with INDEX_KEY other
than 0. Neither architecture has image (MIMG) instructions.
AGPRs, which gfx950 code also uses as spill space, are more vector registers. A kernel
that cannot be translated fails its launch with `hipErrorNotSupported` and the reason on stderr. `zlocm-interp`, the
planned CPU reference, is not used: correctness is checked against hipcc-compiled feature kernels and torch's CPU
results instead.

## Math libraries

ZLUDA does not translate cuBLAS's kernels; it replaces cuBLAS with a library forwarding to rocBLAS. zlocm does
the same in reverse, which removes the hardest kernels to translate (hand-written MFMA assembly) and runs matrix
multiplication at the native library's speed. Done: `libhipblaslt` to cuBLASLt, `libhipblas` to cuBLAS and
`librccl` to NCCL. Planned: MIOpen to cuDNN, hipFFT / rocFFT to cuFFT, rocSPARSE to cuSPARSE.

### RCCL

RCCL is NCCL ported to HIP, with NCCL's API, values and structures (`ncclConfig_t` of RCCL 2.27 is NCCL 2.27's,
which later NCCLs read by its `size` and `version`). Under zlocm a HIP stream is a CUDA stream and a HIP device
the CUDA device of the same number in its primary context, so `crates/zlocm-rccl` passes nearly every call to
NCCL as it came (`forward!`), only mapping results past RCCL's (`ncclTimeout`). All-to-all, all-to-all-v, gather
and scatter, which NCCL has only lately, are grouped sends and receives; RCCL's own MSCCL and all-reduce with bias
are refused. Translating RCCL's kernels instead works but is no use: its six generic kernels are 5,445 functions,
9.8 GB of PTX, hours of ptxas. NCCL is loaded at first use from `ZLOCM_NCCL`, the `nvidia-nccl` wheel beside
torch, or the loader's path.

### hipBLAS and hipBLASLt

`crates/zlocm-blas` builds `libhipblas.so.3` and `libhipblaslt.so.1` the way `zlocm-hip` builds libamdhip64:

- **Generated entry points.** `zlocm-bindgen` generates `crates/zlocm-blas-sys/src/blas.rs` from both libraries'
  C headers in one run, since they share their types. `tools/bindgen.sh` also writes the export lists:
  - `exports-hipblas.txt`: the real libhipblas's 1191 functions.
  - `exports-hipblaslt.txt`: the functions of hipBLASLt's own API the real libhipblaslt exports, which are 41 C
    functions and 179 `hipblaslt_ext` C++ functions. It leaves out the standard-library and rocRoller template
    instances the real library also exports; importers get those from libstdc++.
- **Implemented.** `blas_entry_points!` defines each library's C functions, calling the `hipblas` or `hipblaslt`
  module, and stubs any export not implemented that logs itself and returns `HIPBLAS_STATUS_NOT_SUPPORTED`
  (`hipblaslt_ext::matmulIsTuned` is the only one). hipBLASLt's 220 symbols are every symbol of the real library
  that any library in the image imports (torch, rocBLAS, MIOpen), so loading succeeds under `RTLD_NOW`.
- **Linking.** `tools/build-blas.sh` links the one static library twice, each library exporting only its own
  list. The real libraries have no symbol versions.
- **Loading NVIDIA's libraries.** At run time cuBLAS and cuBLASLt are loaded from `ZLOCM_CUBLAS` and
  `ZLOCM_CUBLASLT`, else from the loader path or `/usr/local/cuda/lib64`. `tools/run.sh` mounts the host's copies
  side by side under their sonames: libcublas finds libcublasLt beside itself, and both need nothing but libc and
  the driver.

The APIs mirror NVIDIA's, so most calls pass through:

- **Passed through.** cuBLASLt's handles, descriptors, layouts and preferences are hipBLASLt's. Streams and device
  pointers are CUDA's already. hipBLAS's arguments are cuBLAS's in the same order: `tools/gen-hipblas.py` pairs
  each hipBLAS function with its cuBLAS counterpart (`_v2`, `_64`) and writes `forward.rs`, one macro line each
  that converts the enums and forwards. A batched or strided-batched form without a counterpart loops over the
  unbatched function (device pointer arrays read back first). The rest are written by hand (`hipblas.rs`,
  `more.rs`): LAPACK-style functions on cuBLAS's batched solvers with a batch of one, `trtri` as a triangular
  solve against the identity, packed complex rank-1 updates through a full matrix, half-precision dots and axpy
  in single precision.
- **hipblaslt_ext** (`ext.rs`): the C++ classes under their Itanium names. The value classes hold one pointer to
  a Rust box; `GemmInstance` keeps the header's layout, since callers inline its destructor: `m_data` is a
  `std::shared_ptr` whose control block, built with libstdc++'s layout, frees the instance's problems. A problem
  becomes hipBLASLt descriptors when it runs; grouped GEMMs run one problem after another, and device user
  arguments are read back on the stream first.
- **Extension operations** (`ops.rs`): softmax, layer normalization and absolute maximum are PTX kernels written
  there, loaded into each context on first use.
- **hipBLAS handles.** A hipBLAS handle is a real rocBLAS handle when rocBLAS is loaded, as it is in torch: torch
  casts its hipBLAS handle to a rocBLAS one to give rocBLAS a workspace (`rocblas_set_workspace`). A table maps
  each hipBLAS handle to its cuBLAS handle.
- **Converted** (`convert.rs`): operations (`HIPBLAS_OP_N` = 111 against `CUBLAS_OP_N` = 0), fill modes, diagonal
  types, sides, the GEMM algorithm, compute types, statuses, and the numbering of the descriptor and layout
  attributes.
- **Shared values:** data types, epilogues, pointer and atomics modes, orders, scale modes and preference
  attributes.
- **Refused** with `HIPBLAS_STATUS_NOT_SUPPORTED`: what NVIDIA's libraries lack, which is AMD's FNUZ 8-bit floats
  and hipBLASLt's `_EXT` epilogues and attributes.
- **Algorithms.** A hipBLASLt algorithm is 16 bytes and a workspace size, and cannot hold cuBLASLt's 64. So a
  heuristic result's algorithm holds a tag and an index into a table of the cuBLASLt algorithms seen, each stored
  once.

## Relation to ZLUDA

| ZLUDA | zlocm |
|---|---|
| `zluda_bindgen` | `zlocm-bindgen` |
| `cuda_macros` | `zlocm-hip-macros` |
| `zluda` (libcuda over HIP) | `zlocm-hip` (libamdhip64 over CUDA) |
| `ptx` compiler: PTX ─▶ LLVM ─▶ AMD GPU | kernel path: AMD GPU machine code ─▶ IR ─▶ PTX |
| `zluda_blas`, `zluda_blaslt` (cuBLAS(Lt) over hipBLAS(Lt)) | `zlocm-blas` (hipBLAS(Lt) over cuBLAS(Lt)) |
| `zluda_dnn`, `zluda_fft`, ... | planned library replacements |
| `zluda_trace` | `ZLOCM_LOG=trace` (calls), `ZLOCM_DUMP` (code objects, PTX), `ZLOCM_TRACE` (registers) |
| `zluda_cache` | `ZLOCM_CACHE`: cubins by PTX hash (translation itself still runs on each process's first launch) |
| `zluda_precompile` | `zlocm precompile` (functions kernels share); `zlocm extract` finds the code objects |

ZLUDA is dual-licensed Apache-2.0 / MIT; code taken from it keeps its notice.
