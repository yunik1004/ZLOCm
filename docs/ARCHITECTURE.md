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
        │ HIP, hipBLAS(Lt) and RCCL calls
  ┌─────▼──────────────────────────────────────────────┐
  │ zlocm-hip: libamdhip64.so.7                        │  device, context, memory, stream, event,
  │   HIP call ─▶ CUDA driver call (zlocm-cuda)        │  module, launch, graph, occupancy, symbols
  │   kernel launch ─▶ kernel path                     │
  └─────┬──────────────────────────────────────────────┘
        │ gfx950 / gfx1250 code object
  ┌─────▼──────────────────────────────────────────────┐
  │ kernel path                                        │
  │   zlocm-loader  code object, descriptor, metadata, │
  │                 load image (segments, relocations) │
  │   zlocm-isa     profiles; GFX9 and GFX12 decoders  │  opcode tables generated from llvm-mc
  │   zlocm-ptx     AMD GPU machine code ─▶ PTX        │  ─▶ cuLink*, cuModuleLoadDataEx, cuLaunchKernel
  └────────────────────────────────────────────────────┘
  ┌────────────────────────────────────────────────────┐
  │ zlocm-blas: libhipblaslt.so.1 ─▶ cuBLASLt          │  torch matmul, linear algebra
  │             libhipblas.so.3   ─▶ cuBLAS            │
  │ zlocm-rccl: librccl.so.1      ─▶ NCCL              │  torch.distributed
  └────────────────────────────────────────────────────┘
  zlocm-entry: the entry points of all four; zlocm-cuda: the CUDA driver API of libamdhip64 and zlocm-blas
```

## The HIP layer

### One list of entry points

`crates/zlocm-hip-sys/src/hip.rs` declares the HIP runtime API. `zlocm-bindgen` generates it from ROCm 7.2.4's
headers, running inside a ROCm image where libclang and the headers are (`tools/bindgen.sh`). The same run writes
`crates/zlocm-hip-sys/exports.txt`: every symbol the real `libamdhip64.so.7` exports, with its symbol version.

`zlocm-hip-macros::hip_entry_points!` reads both files at compile time. For each declared function the real
library exports, it emits an `extern "C"` definition with the declared signature:

- names in its first list (`crates/zlocm-hip/src/lib.rs`) call `crate::imp::<name>`, which has the same
  signature;
- names in its second list (texture and surface objects and references) return `hipErrorNotSupported` without being
  logged as unimplemented, as AMD's runtime does on these devices: gfx950 and gfx1250 have no image instructions;
- every other name would return `hipErrorNotSupported` (or the return type's equivalent) and log itself once; no
  export is left to it.

26 exports have no declaration in any public header: the registration calls hipcc puts in every HIP binary's
constructors (`__hipRegisterFatBinary`, `__hipRegisterFunction`, ...), `__hipPush/PopCallConfiguration`, two
C++-mangled launch functions, legacy `R0000` variants, GL interop and debugger and tracer hooks. 24 of them are
written by hand in `crates/zlocm-hip/src/extra.rs`, with signatures from ROCm's CLR sources; the other two are
left out (below). The same run of `tools/bindgen.sh` writes `api-names.txt`, the names `hipApiName` gives.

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

`crates/zlocm-entry` wraps every call of every zlocm library (libamdhip64, libhipblas, libhipblaslt, librccl); each
library's `entry.rs` (librccl's `lib.rs`) gives its own return values:

- a panic becomes an error (`hipErrorUnknown`, `HIPBLAS_STATUS_INTERNAL_ERROR`, `ncclInternalError`) instead of
  unwinding into C;
- `ZLOCM_LOG` selects logging, alike in every library: `unimplemented` (default; each unimplemented function and
  each warning once), `trace` (every call and every failure) or `off`;
- in libamdhip64, an error result becomes the thread's last error, which `hipGetLastError` returns and clears (it
  and `hipPeekAtLastError` and `hipExtGetLastError` do not set it themselves).

The libraries they load in turn (cuBLAS, cuBLASLt, NCCL) are opened by one helper (`zlocm_entry::open_first`), each
from its own list of places. libamdhip64 and the BLAS libraries call the CUDA driver through `zlocm-cuda`'s one
table.

### Handles pass through

HIP was modelled on CUDA, so its handles map one to one and are passed through without translation tables:

| HIP | CUDA |
|---|---|
| device pointer | `CUdeviceptr` |
| `hipStream_t` | `CUstream`; null and `hipStreamPerThread` (2) mean the same in both |
| `hipEvent_t` | `CUevent` |
| `hipCtx_t` | the device's primary `CUcontext` |
| `hipError_t` | `CUresult`: HIP took over CUDA's codes |

Stream, event and host-registration flags also have the same bits; host allocations are always portable and mapped,
taking only write-combined from their flags. Fine-grained device memory (`hipExtMallocWithFlags` with
`hipDeviceMallocFinegrained` or signal memory), which the host sees coherently, is CUDA managed memory. Copies use
`cuMemcpy` / `cuMemcpyAsync` whatever the `hipMemcpyKind`, since with unified addressing every pointer says where it
lives.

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
one the `R0000`, and with `hipEnablePerThreadDefaultStream` the `_spt` form where there is one. It finds them
among the library's own exports, which works when the library was loaded `RTLD_LOCAL` (Triton loads it so).

`hipDeviceGetAttribute` answers every attribute of ROCm 7.2.4 as AMD's runtime does, and `hipErrorInvalidValue`
for those it does not answer either; memory capabilities are CUDA's, as zlocm's memory functions are.

Programs that ask ROCm's tools what GPUs there are (aiter, sglang) find them through `tools/rocminfo` and
`tools/offload-arch`, which `tools/run.sh` mounts over the image's (those read the KFD driver, which a CUDA machine
lacks): each NVIDIA GPU is an agent of the profile's architecture, name and compute units, with its own memory.

### Streams, graphs and cooperative launches

Streams, events and graphs are CUDA's, so capture and graph semantics are CUDA's; where AMD's agree (a device
synchronization in another thread while a stream captures fails and invalidates the capture) the tests check it.
A multi-device cooperative launch (`hipLaunchCooperativeKernelMultiDevice`) waits for earlier work on all its
streams and makes later work wait for all its launches, unless `NoPreSync` / `NoPostSync` say otherwise.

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
translated from machine code, one kernel at a time, when it is first used on a device: launched, asked about
(occupancy, block size) or put in a graph.

### 1. Finding the code

`__hipRegisterFatBinary` / `__hipRegisterFunction` record each binary and its kernels' host stubs;
`hipModuleLoadData` takes a code object, a bundle or a fat binary. `zlocm-loader` picks the code object of the
reported architecture (`extract_for`: in a zstd-compressed bundle it decompresses as a stream and keeps only that
architecture's entries) and reads its kernels: the 64-byte kernel descriptor, the msgpack metadata
(`NT_AMDGPU_METADATA`: arguments, hidden arguments, sizes) and the code.

### 2. Loading the code object

On the program's first use on a device, its `PT_LOAD` segments are copied to device memory and its
`R_AMDGPU_RELATIVE64` relocations applied (`Program::device_image`). Constant data, jump tables and `__device__`
variables (`__hipRegisterVar`, `hipModuleGetGlobal`, `hipMemcpyToSymbol`) live there, and `s_getpc_b64` returns
addresses in it. Where it is loaded is a launch parameter (`codebase`), not a constant in the PTX, so the PTX of a
kernel is the same in every process and its compiled form can be cached.

### 3. Decoding

`zlocm-isa` decodes both architectures into one instruction type (`crates/zlocm-isa/src/inst.rs`):

- gfx950 (`gfx9.rs`): SOP*, SMEM, VOP1/2/3/3P/C with DPP and SDWA, FLAT / GLOBAL / SCRATCH, DS, MUBUF / MTBUF,
  and the 16-byte scaled MFMA;
- gfx1250 (`gfx12.rs`): the same plus VOPD / VOPD3 dual issue, DPP8, 64-bit literals, VBUFFER and the tensor data
  mover (`tensor_load_to_lds`, `tensor_store_from_lds`).

The opcode tables are generated by disassembling every opcode with the image's own `llvm-mc` (`tools/gen-isa.sh`).
gfx1250 mnemonics are renamed to their gfx950 equivalents where one exists (`crates/zlocm-ptx/src/gfx12.rs`), so
most of the translation is shared.

Every opcode of both architectures translates, and so does every form its encoding reaches: VOP3 modifiers (abs,
neg, clamp, omod, op_sel, integer clamp), SDWA, DPP16 and DPP8, literal, inline-constant and `null` operands, memory
flags and offsets. The same run of `tools/gen-isa.sh` writes `tests/data/<arch>/opcodes.txt` (one instruction of
each opcode) and `forms.txt` (every form llvm-mc decodes when one bit of each opcode's encoding is flipped, or its
src0 replaced by a constant or an SDWA / DPP word, forms that differ only in register numbers and values counted
once); the census tests (`every_*_opcode_translates`, `every_*_form_translates` in `tests/unit/zlocm-ptx/lib.rs`)
translate each line as a kernel's only instruction. Left out: encodings llvm-mc marks invalid, and jumps and calls
through a register nothing in the kernel sets.

What is translated is what the kernel's entry reaches:

- branches, and `s_setpc_b64` jumps to computed addresses (jump tables, and Tensile's long branches through a
  register set to a constant);
- functions called with `s_swappc_b64`, each a PTX `.func` translated once per module. The callee's address comes
  from the `s_getpc` + PC-relative-add pattern or the GOT, looked for in the 512 instructions before the call:
  branches out of that window are allowed, branches into it only from after the call along a path that does not
  write the register pair (loops around the call). Failing that, a pair written only by one `s_getpc` sequence in
  the whole kernel holds its address; callee-saved SGPRs keep it across calls. A function's parameters are the
  registers it and its callees use (passed in and back, four per `.param` move); its return (an `s_setpc_b64` to
  an address it did not compute) is `ret`. A call through a register set to one of several functions (Tensile's
  activation functions) compares the address against each and calls the matching one; a call through a pointer
  read from memory (a function table, a virtual call) does the same over the functions whose address the code
  object's relocations write into memory, and traps on any other address;
- `s_call_b64` subroutines of the kernel's own code (MIOpen's hand-written kernels): a jump, and an `s_setpc_b64`
  the kernel did not compute there goes to one of the addresses it may hold (return addresses and every
  `s_getpc`-relative address in the kernel), compared in turn;
- GFX9's fork and join (`s_cbranch_i_fork`, `s_cbranch_g_fork`, `s_cbranch_join`): the control stack is kept as
  the ISA has it (MODE.CSP and 128-bit entries in SGPRs), and a join goes to one of the kernel's fork points;
  `s_rfe_b64` outside a trap handler is a jump, `s_add_pc_i64` by a constant a branch, by a register a jump to one
  of the addresses the kernel's other jumps may go to (`crates/zlocm-ptx/src/scalar.rs`);
- the 256 bytes of code at the entry that load preloaded kernel arguments into SGPRs, which preloading hardware
  skips and zlocm runs.

### 4. Execution model

- A wave of 64 lanes is one 32-thread warp: each thread runs lanes `l` and `l + 32` (two "halves", registers
  `%v<n>_0` / `%v<n>_1`), so cross-lane operations (DPP, `ds_bpermute`, `readlane`, ballots) stay inside a warp
  (`shfl.sync`, `vote.sync`). A gfx1250 wave of 32 lanes is one warp with one lane per thread.
- AMD control flow is scalar: SGPRs are ordinary registers, equal in every thread of the warp, and branches are
  `bra.uni`; vector instructions are predicated on the lane's exec bit. A 64-bit lane mask keeps half `h` in
  `s[base + h]` at bit `%laneid`.
- Every lane reads its sources before any lane writes: vector results are committed at the end of each
  instruction. MFMA ignores exec, as the ISA says: it reads and writes every lane (aiter's skinny GEMMs pass it
  lanes past the end of K).
- A wave's VGPRs start as 0 (PTX's would be undefined; such kernels read registers they never loaded). AGPRs,
  which gfx950 code also uses as spill space, are more vector registers.
- VOP3 abs and neg of a 16-bit float source act on bit 15. `v_log_f32` is accurate to an ulp or two, as AMD's is
  (`lg2.approx`'s error is absolute: thousands of ulps near 1), and `v_exp_f32` within about one.
- Vector instructions no compiler builtin reaches are translated from the ISA's pseudocode
  (`crates/zlocm-ptx/src/valu_more.rs`: 16-bit ops with their op_sel and high-half rules, cube map, SAD, byte
  packing, normalized conversions; `valu12.rs`: GFX12's 16-bit and bf16 arithmetic, IEEE minimum / maximum, integer
  min / max chains, lane permutations, relatively indexed moves, `v_perm_pk16_*`). A 16-bit result is written to
  the half op_sel (or GFX12's true16 register field) picks, the other half kept, except where GFX9 zeroes it.

### 5. PTX

The entry takes the kernarg segment and an HSA dispatch packet as parameters; the prologue sets up the user and
system SGPRs and VGPR work-item ids the descriptor asks for. `.maxntid` comes from the kernel's maximum workgroup
size, since two lanes per thread double register use.

- **Memory.** LDS is dynamic shared memory, scratch is `.local` per half. FLAT addresses are told apart by zlocm's
  apertures (`src_shared_base`, `src_private_base`): a FLAT access becomes one access at a CUDA generic address
  (shared or local window by the aperture). Unaligned accesses, legal on AMD, call byte-by-byte helper functions;
  an aligned dwordx2 / x4 is one vector access. Accesses with sc0 / sc1 are acquire (loads) or release (stores) at
  GPU scope; cache write-back and invalidation are fences. f64 atomic min / max are compare-and-swap loops. As on
  AMD hardware, LDS accesses past the workgroup's allocation are dropped (stores, DS atomics, loads to LDS) or read
  0 (loads); MIOpen's Winograd kernels park idle lanes' stores there. `global_load_lds_dword{,x3,x4}` write each
  lane's dwords to LDS at M0 plus the offset plus the lane's place, as do gfx950's `scratch_load_lds_*`.
  Read-modify-writes PTX has no atomic for are compare-and-swap loops (`crates/zlocm-ptx/src/memory.rs`), as are
  the LDS exchanges and conditional exchanges; `ds_permute_b32` is the ISA's push, `ds_bpermute_fi_b32` reads
  inactive lanes too. gfx1250's monitored and cluster loads are plain loads (a cluster is the workgroup), its block
  loads and stores move the VGPRs M0's bits pick, and its add-tid ones address by lane number.
- **Buffers** (MUBUF, `crates/zlocm-ptx/src/buffer.rs`). The address comes from the 128-bit resource and the range
  is checked per dword as the ISA does: by index with idxen, by soffset plus offset otherwise whatever the stride
  (aiter's paged attention reads past its query rows through stride-4 resources, which must read 0; Tensile's GEMMs
  read the rows past K of their last K tile through soffset, which the ISA's formula leaves out but the hardware
  counts), never for add_tid without idxen. A resource with data format 0 is disabled (with add_tid, an untyped
  access takes those bits as stride bits instead). A swizzled resource interleaves records as the ISA's swizzled
  addressing says, GFX9's element size taken as 4 bytes (it has no field for it). A load to LDS writes a dword (a
  byte or short extended) or, for 3 and 4 dwords, 16 bytes a lane. Typed accesses (MTBUF and `buffer_*_format_*`,
  `memory::typed`) convert each component as the format says: loads as the CDNA4 ISA describes, stores, which no
  ISA describes, by the rules of the D3D formats.
- **Registers and modes** (`crates/zlocm-ptx/src/scalar.rs`). `s_memtime` reads `%clock64`, `s_memrealtime` the
  global timer at 100 MHz. MODE is tracked: where every path to an instruction sets its rounding and denormal fields
  alike (from the descriptor's initial MODE, `s_setreg`, `s_round_mode`, `s_denorm_mode`), a float instruction is
  made with them (`.rz`, `.rm`, `.rp`; `.ftz` where the mode flushes); elsewhere MODE is kept in a register at run
  time and the instruction is made in each form that differs, the one MODE names running. Matrix and dot products,
  small-float and bf16 conversions and the transcendental approximations ignore MODE. `s_getreg_b32` reads HW_ID
  from the warp and SM numbers, MODE and TRAPSTS (gfx1250: EXCP_FLAG_USER) as written, and 0 for the others (one
  XCC, no trap handler). MODE's exception enables, DEBUG, DX10 clamp, IEEE and FP16 overflow fields are kept for
  `s_getreg` but change nothing translated; a write to a read-only or privileged register changes nothing, as on
  the hardware.
  Between `s_set_gpr_idx_on` and `s_set_gpr_idx_off`, a `v_mov_b32` writing a VGPR indexed by M0 writes each VGPR
  the kernel allocates whose index matches, and one reading an indexed VGPR selects among them; any other VALU
  instruction has its indexed sources gathered into spare registers the same way, runs on those, and its result
  is scattered to the VGPR the index names. `s_setvskip` sets VSKIP, during which vector instructions are skipped (it is
  ANDed out of EXEC). `ds_swizzle_b32` is a shuffle in its quad-permute or bitmask (and, or, xor within 32 lanes) form.
  `s_trap` prints the wave's state and traps. `s_sethalt 1` and `s_sendmsghalt` trap too: a halted wave waits for a
  debugger to resume it, and there is none.
- **Conversions.** The OCP 8-bit float conversions (`v_cvt_*fp8*`, `v_cvt_*bf8*`, the `scalef32` forms multiplying
  by their scale) are integer arithmetic, since sm_86 has no fp8 types; so are gfx950's fp4 (E2M1) ones, which
  round to nearest even and saturate at 6 (NaN too, with its sign), a byte picked by OPSEL as hipcc's builtins set
  it. gfx1250's `v_cvt_scale_pk8` / `pk16` scale by one E8M0 byte of a lane's scale register, picked by `scale_sel`
  as composable_kernel's `scaled_type_convert.hpp` tabulates it. The stochastic-rounding, many-value packing and
  gfx1250's own conversions (`crates/zlocm-ptx/src/convert.rs`) follow ROCm's model of the hardware
  (`amd_hip_ocp_host.hpp`, `from_float` and `from_float_sr`): stochastic rounding adds the seed's top bits one place
  below the kept ones and truncates, multi-value forms take a new seed per value from `v_prng_b32`. On gfx1250,
  clamp makes `v_cvt_pk_fp8_f32`, `v_cvt_sr_fp8_f32` and `v_cvt_f32_fp8` convert to or from E5M3 (unsigned, bias 15,
  no infinity).
- **MFMA** (`crates/zlocm-ptx/src/mfma.rs`) is an unrolled product: for each output element of each half, the
  lanes holding its A and B inputs (from AMD's layouts, with CBSZ / ABID / BLGP) are fetched by `shfl.sync` and
  accumulated with `fma` (f32, f16, bf16, fp8 / bf8 converted in software), `dp4a` (i8) or f64 `fma`. ABID counts
  only with a nonzero CBSZ; the f64 forms take BLGP as the negation of A, B and C (CDNA 4 ISA).
  - In the f8f6f4 forms CBSZ and BLGP give the formats of A and B instead (fp8, bf8, fp6, bf6, fp4: 8, 6 or 4
    registers per lane), and a 6-bit element may straddle two registers. An 8-bit operand (256 bits a lane) is two
    128-bit chunks: the lane groups take turns along k a chunk at a time (32x32x64: lanes 0-31 hold k 0-15 and
    32-47), as composable_kernel's "NumAccess of 2" says and Triton's `dot_scaled` results confirm; 4- and 6-bit
    operands are contiguous.
  - The scaled forms (`v_mfma_scale_f32_*_f8f6f4`, a 16-byte instruction whose `v_mfma_ld_scale_b32` prefix names
    the scale registers and, in OPSEL / OPSEL_HI, the byte) multiply each product by the E8M0 scales of its
    32-element block, row `i`'s block `b` held by lane `i + m * b`.
  - Sparse MFMA (`v_smfmac`) holds two of every four A elements along k, in the dense layout of half the k, with
    two index bits per element in src2 (the set ABID picks): each product takes the B element of the four the
    index names.
  - GFX950's lane swaps (`v_permlane{16,32}_swap`) are shuffles; transposing LDS reads (`ds_read_b64_tr_b{4,8,16}`,
    and gfx1250's `ds_load_tr{4,8}_b64` / `ds_load_tr16_b128` taken to follow the same layout, the one Triton's
    lowering of the gfx950 ones assumes; the 6-bit `ds_read_b96_tr_b6` / `ds_load_tr6_b96` and gfx1250's
    `global_load_tr*` too) read each element where its source lane's address says.
- **WMMA** (`mfma::wmma`): f32, f16, bf16, fp8 / bf8, iu8, GFX12's iu4, f8f6f4 with the formats in OPSEL / OPSEL_HI
  (reserved codes read as FP8), 32x16x128 f4, the scaled forms with E8M0, E5M3 or E4M3 block scales, and the sparse
  forms (16-bit of depth 64, 8-bit of depth 128), whose A and B are moved by shuffles from the sparse layouts of the
  CDNA 5 ISA (as pantheonsim reads it) into the dense ones, A expanded by its 2:4 index; INDEX_KEY 1 reads the
  index from its second half, and NEG_LO / NEG_HI of a 16-bit sparse A negate its low and high halves. GFX12's
  sparse WMMAs (`v_swmmac_*`, `crates/zlocm-ptx/src/swmmac.rs`) are expanded into the layout of the dense WMMA of
  the same depth (RDNA 4's, from AMD's matrix instruction calculator). In A and B, k goes to the two lane halves by
  turns, 128 bits at a time (6-bit elements 32 at a time; GFX12's 16-bit WMMAs of depth 16, 64 bits). A `null` A
  or B reads zeros; an integer WMMA's CLAMP saturates to i32. Each kind of WMMA is one PTX function, a loop over k on
  local copies of A and B (`Em::outline`, which also holds the transposing reads and the fp8 conversion): aiter's
  attention kernels have nearly 3,000 WMMAs: written out at each, or as calls of an unrolled function (whose registers
  ptxas saves the kernel's around at every call), they take ptxas over 15 minutes or 14 GB; as these loops, about 70
  seconds and 3 GB.
- **gfx1250 specifics.**
  - Workgroup ids come in TTMP registers (architected SGPRs); `s_wait_*` and `s_delay_alu` are no-ops.
  - VGPR numbers past 255 come from `s_set_vgpr_msb` (2 bits each for src0, src1, src2 and the destination, as
    LLVM assigns them per encoding); `v_movrel*` index VGPRs by M0.
  - Buffer resources hold a 57-bit base and a 45-bit record count.
  - `v_permlane16` / `v_permlanex16` are shuffles; scalar float ops are PTX float ops.
  - The asynchronous global-LDS copies are made as the instruction runs.
  - The cluster barrier is the workgroup's (no launch makes clusters). Named barriers follow LLVM's model of them:
    an expected count of waves per id, set by `s_barrier_init` or a signal whose M0 gives one, lowered by
    `s_barrier_leave`, kept in a small `.shared` array with the counts `s_barrier_signal_isfirst` needs. A signal
    is PTX barrier `id` over that many warps (barrier 16, past PTX's, is a count and generation in shared memory),
    and `s_get_barrier_state` reads that state.

### 6. Compiling

- **Whole.** CUDA's JIT (`cuLink*`) makes a cubin of the PTX, loaded with `cuModuleLoadDataEx`. It is cached on
  disk (`crates/zlocm-hip/src/cache.rs`) under a hash of the PTX, the target and the driver version, in
  `ZLOCM_CACHE` (default `$XDG_CACHE_HOME/zlocm`, else `~/.cache/zlocm`; `off` for none). Most kernels compile
  in well under a second.
- **In parts.** Kernels that call torch's dtype-casting functions (`LoadWithCast` / `StoreWithCast`: 25,000 to 49,000
  instructions, 8 to 19 MB of PTX) take ptxas one to two minutes and up to 9 GB compiled whole. Those functions are the
  same in every kernel calling them, so a kernel whose functions pass 4 MiB of PTX (`ZLOCM_SPLIT_BYTES` lowers it: the
  tests compile every kernel with functions so) is also translated in parts (`Module::parts`): each function compiles
  alone to a relocatable cubin with nvPTXCompiler (`crates/zlocm-hip/src/ptxc.rs`, when `ZLOCM_PTXCOMPILER` names it),
  cached apart under nvPTXCompiler's version, and the kernel's own PTX is linked with them; the next kernel calling them
  compiles in about a second. A kernel with `ZLOCM_TRACE` points or named barriers is never made in parts. All of a
  kernel's parts compile on up to 8 threads (`ZLOCM_COMPILE_THREADS`), and a process compiles PTX over 4 MiB one at a
  time. Without nvPTXCompiler a kernel compiles whole, unless its functions pass 256 MiB of PTX: such a kernel is made
  only in parts (`Module::ptx` is empty), and its launch fails. `zlocm precompile` compiles a library's functions into
  the cache ahead of time.
- **Cut in pieces.** A function or kernel of more than 16,000 lines is cut into pieces (`crates/zlocm-ptx/src/split.rs`,
  `ZLOCM_RUN_LINES`): regions of that many lines become functions called with the state they name (and EXEC); the
  branches leaving a region are its exits, and the piece returns which it took for its caller to branch there. A region
  may also be entered at an instruction's label from outside it (a case of a switch on the dtype, a loop's head): those
  are its entries, the caller's label setting the entry's number and branching back to the call, the piece branching
  there first. A piece makes the values a called function makes for itself, so the kernel's or function's own start (up
  to `//@begin`) never goes into one, nor its parameters. The compiler's out-of-line blocks (a rare path put far after
  the code, branching back into its middle) are first moved next to the branch to them, jumped over (`split::place`).
  ptxas's memory grows faster than a function's size: torch's largest dtype-casting function (22 MB of PTX) takes it
  over 50 GB uncut, and cut in pieces about 4 minutes and 2 GB; the cast functions of the mixed-dtype `hypot` and `add`
  kernels, which only entries let be cut, take two to ten minutes of ptxas each uncut, and cut 10 to 40 seconds. The
  unit tests put every piece back where it is called and compare with the code uncut (out-of-line blocks placed alike).
- **Translating.** A kernel's functions are translated on every core, twice: once for the registers each names (the
  state its callers pass), then for its definition, so that no more than the result is held (an RCCL generic kernel is
  up to 1,800 functions and 3 GB of PTX). A kernel of over a million instructions is translated alone in the process.

A compilation of 10 seconds or more says so on stderr, with the translation's time. The cache makes all of it once per
machine.

ptxas's time grows about linearly with a function's size, its memory faster. What ptxas spends its time on, measured on
torch's mixed-dtype `pow` (121 s and 8.9 GB whole): a fifth of the time and 40% of the memory are the warp votes
(`vote.sync`, two per `v_cmp`: wave64 on 32 threads), and predicated writes cost more than selects (so masked VGPR
writes are selects: 20% less time). Cutting at straight runs alone leaves the cost where it is (the rest, 180,000 lines
of short blocks, takes ptxas over 25 minutes); cutting regions with branches in them is what removes it. A call per
vote, `redux.sync` for votes, in-line unaligned accesses and lower `-O` levels make no difference.

### 7. Launch

The grid is unchanged; a workgroup of `T` work-items is `ceil(T / 64) * 32` threads (`T` rounded up to 32 on
gfx1250). zlocm fills the hidden arguments and the packet, and passes LDS size as dynamic shared memory (allowed
above 48 KiB). A kernel needing more than the architecture's LDS fails its launch with `hipErrorInvalidValue`.

A kernel with a dynamic stack (recursion, variable-size allocas: `kernel_code_properties` bit 11) is translated with
a private segment of at least the device's stack size limit (`crates/zlocm-hip/src/stack.rs`), as ROCm's runtime
launches it: `hipDeviceSetLimit(hipLimitStackSize)` sets it, 1024 bytes until set, rounded up to 16 and no more
than scratch can address per lane. A kernel that recurses (its PTX functions call themselves) also raises CUDA's
per-thread stack to 16 times that limit, an estimate of the PTX frames, which carry the callee's registers.

A kernel needing more LDS than a block can have on the device besides its own shared variables (gfx950 allows
160 KiB, an RTX A6000 99 KiB) runs a second translation whose LDS is global memory (`translate_global_lds`): from
its load when its own LDS is that large, else from the first launch asking that much, said once on stderr. Its
LDS is a pool for the kernel of one slot per workgroup that can be resident (SMs times blocks per SM), passed as a
fourth parameter; a header (slot count, stride, offset of slot 0) and a flag word per slot lead it. Thread 0 of
each workgroup takes a free slot (`atom.cas` from slot `ctaid.x` mod n) and keeps the slot's address and number,
the LDS size, the pool's address and a count of ended warps in 32 bytes of shared memory; every LDS access is to
that slot, and the last warp to end frees it. `ZLOCM_GLOBAL_LDS=1` puts every kernel's LDS there, which the
kernel tests also run with.

### Lifetime

A program's translations are kept per kernel and device, as long as the program lives. `hipModuleUnload` drops the
program once no launch in progress holds it (a launch already prepared still runs): its CUDA modules, LDS pools and
device image are freed (freeing waits for work still running), and its function handles then fail with
`hipErrorInvalidResourceHandle`. A kernel launched into a capturing stream, or made a graph node, is kept for the rest
of the process with its program, since a graph may run after the module is gone. A fat binary's program is never freed:
it is unregistered at exit, when other threads may still launch its kernels.

### What fails

A kernel that cannot be translated fails its launch with `hipErrorNotSupported` and says why on stderr once
(`unimplemented kernel NAME: unsupported: ... (at 0x...: mnemonic)`); a translation that ptxas or nvPTXCompiler rejects
fails with `hipErrorInvalidImage` and their log. Every instruction translates (the census in Decoding); what is
refused is a kernel of the other wave size (wave32 on gfx950, wave64 on gfx1250), which ROCm's compiler does not
produce, and a descriptor whose user SGPR count disagrees with the user SGPRs it enables. GPR indexing switched by
an `s_setreg_b32` from a register, or on while M0's operand mode is not known, and gfx1250's VGPR MSBs written from
a register are chosen at run time: each operand they affect reads and writes the register its run-time value picks.

The other refusals in `crates/zlocm-ptx/src` (`unsupported(...)` on an operand kind or encoding) are sanity checks
no decoded instruction reaches. At run time a computed jump, a call, an `s_add_pc_i64` by a register, a fork, a join
or an `s_rfe` to an address outside those the kernel may go to traps (a jump in a kernel that computes no address
always does), as do `s_trap`, `v_illegal`, `s_sethalt 1`, `s_sendmsghalt`,
`s_code_end`, a named barrier of id past 16 or expected count 0, and the tensor data mover's iteration and atomic
barriers. Neither architecture has image (MIMG) instructions.

Correctness is checked against hipcc-compiled feature kernels with CPU-computed results, and against torch's CPU
results. There is no intermediate representation: each instruction becomes PTX directly.

## Math libraries

ZLUDA does not translate cuBLAS's kernels; it replaces cuBLAS with a library forwarding to rocBLAS. zlocm does the same
in reverse, which removes the hardest kernels to translate (hand-written MFMA assembly) and runs matrix multiplication
at the native library's speed. Done: `libhipblaslt` to cuBLASLt, `libhipblas` and `librocblas` to cuBLAS, `librccl`
to NCCL, `libhipsolver` and `librocsolver` to cuSOLVER, `libhipsparse` and `librocsparse` to cuSPARSE,
`libhipsparselt` to cuSPARSELt, `libMIOpen` to cuDNN and rocFFT / hipFFT / hipFFTW to cuFFT. rocRAND / hipRAND are
zlocm's own libraries running rocRAND's engines compiled for CUDA (cuRAND gives only Sobol's direction vectors).

### RCCL

RCCL is NCCL ported to HIP, with NCCL's API, values and structures (`ncclConfig_t` of RCCL 2.27 is NCCL 2.27's, which
later NCCLs read by its `size` and `version`). Under zlocm a HIP stream is a CUDA stream and a HIP device the CUDA
device of the same number in its primary context, so `crates/zlocm-rccl` passes nearly every call to NCCL as it came
(`forward!`), only mapping NCCL's later results (`ncclTimeout`) to `ncclInternalError`. All-to-all, all-to-all-v, gather
and scatter, which NCCL has only lately, are grouped sends and receives. RCCL's own calls answer as its release build
does: `ncclAllReduceWithBias` is NCCL's all-reduce followed by a PTX kernel combining the bias by the operation on the
same stream (`bias.rs`: an average or pre-multiplied sum adds it; inside a group, once the outermost `ncclGroupEnd` has
enqueued the collectives; a null bias is `ncclInvalidArgument`, and as gfx1250 `ncclInvalidUsage`, RCCL having the
kernels for gfx942 and gfx950 only); MSCCL's `mscclLoadAlgo`, `mscclRunAlgo` and `mscclUnloadAlgo`, deprecated in RCCL
2.27, do nothing and succeed; and `rcclGetAlgoInfo` returns `ncclInvalidUsage`, as RCCL built without
`RCCL_EXPOSE_STATIC` does. Translating RCCL's kernels instead works but is no use: its six generic kernels are 5,445
functions, 9.8 GB of PTX, hours of ptxas. NCCL is loaded at first use from `ZLOCM_NCCL`, the `nvidia-nccl` wheel beside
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
  module, and would stub an export not implemented, logging itself and returning `HIPBLAS_STATUS_NOT_SUPPORTED`; none
  is left. hipBLASLt's 220 symbols are every symbol of the real library
  that any library in the image imports (torch, rocBLAS, MIOpen), so loading succeeds under `RTLD_NOW`.
- **Linking.** `tools/build-blas.sh` links the one static library twice, each library exporting only its own
  list. The real libraries have no symbol versions.
- **Loading NVIDIA's libraries.** At run time cuBLAS and cuBLASLt are loaded from `ZLOCM_CUBLAS` and `ZLOCM_CUBLASLT`,
  else CUDA 13's then 12's, each by name from the loader path, then from `/usr/local/cuda/lib64`. `tools/run.sh` mounts
  the host's copies side by side under their sonames: libcublas finds libcublasLt beside itself, and both need nothing
  but libc and the driver.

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
  types, sides, the GEMM algorithm (`HIPBLAS_GEMM_DEFAULT` only), compute types, statuses, and the numbering of
  the descriptor, layout and matrix-transform attributes.
- **Shared values:** data types, epilogues, pointer and atomics modes, row and column orders, scale modes and
  preference attributes.
- **Refused** with `HIPBLAS_STATUS_NOT_SUPPORTED`: what NVIDIA's libraries lack, which is AMD's FNUZ 8-bit data and
  compute types, its tiled `COL16` orders and hipBLASLt's `_EXT` epilogues and attributes. A type or attribute hipBLASLt
  does not know either is `HIPBLAS_STATUS_INVALID_VALUE`, as ROCm's hipBLASLt answers it.
- **Algorithms.** A hipBLASLt algorithm is 16 bytes and a workspace size, and cannot hold cuBLASLt's 64. So a
  heuristic result's algorithm holds a tag and an index into a table of the cuBLASLt algorithms seen, each stored
  once. `hipblaslt_ext::matmulIsTuned` returns 0 (cuBLASLt has no table of tuned sizes), -1 for a null argument.
- **Benchmark values** (`perf.rs`). With `HIPBLASLT_BENCH_PERF` or `HIPBLASLT_BENCH_PERF_ALL` set, each
  `hipblasLtMatmul` records TensileLite's granularities and static performance model of its problem, for the macro
  tile and split-K of the cuBLASLt algorithm that runs it and the compute units HIP reports; the
  `hipblasltGet*` getters read them (zero until then, as hipBLASLt's).

### rocFFT, hipFFT and hipFFTW

`crates/zlocm-fft` builds `librocfft.so.0`, `libhipfft.so.0` and `libhipfftw.so` (29, 50 and 52 C functions,
`exports-*.txt` from `tools/bindgen.sh`) from one static library over cuFFT (`libcufft.so.12`). It keeps ROCm's
layering: hipFFT and hipFFTW are ports of AMD's sources (`hipfft.cpp`, `hipfftw.cpp`) onto rocFFT's model of a
transform, and only that model (`transform.rs`) talks to cuFFT.

- **rocFFT's model.** A plan holds a placement, transform type, precision, up to three lengths and a batch, and a
  description: array types, offsets, strides and distances, or fields of bricks, and a scale factor. Defaults,
  array-type checks, dimension sorting and field validation are ported from rocFFT's `plan.cpp`.
- **On cuFFT.** A plan whose two sides cuFFT can address runs as one `cufftXtExec` on the user's buffers. That means
  interleaved data, no fields, and each stride a multiple of the previous one and at least its length. A scale
  other than 1 adds a pass over the output. Any other plan runs staged, its packed buffers part of the work buffer:
  `strided_copy` (`cu/fft.cu`) gathers the input into a packed buffer, cuFFT transforms it, and `strided_copy`
  scatters the result with the scale. Planar data, any strides, offsets and bricks take this path. A half-precision
  transform cuFFT cannot plan (lengths not powers of two) runs in single precision there. cuFFT plans are made with
  `cufftXtMakePlanMany`, auto-allocation off, and shared by all plans of the same shape on a device. Each execution
  sets the stream and work area under the cuFFT plan's lock.
- **Devices.** A plan belongs to HIP's current device (`hipGetDevice`, from the loaded libamdhip64) and runs in that
  device's primary context. A brick on another device is copied through a buffer on the plan's.
- **Work buffers.** `rocfft_execute` without a work buffer allocates one on the stream (`cuMemAllocAsync`). A smaller
  one is `rocfft_status_invalid_work_buffer`. hipFFT allocates the plan's work area unless auto-allocation is off.
- **hipFFT.** A handle holds a rocFFT plan per placement and direction its type has, picked at execution by whether
  input and output are the same buffer, as AMD's hipFFT does. `hipfftXtSetGPUs` splits the data into bricks along
  the batch (else the slowest dimension), which `hipfftXtMalloc`, `hipfftXtMemcpy` and `hipfftXtExecDescriptor*`
  address; several entries for one device are allowed. `hipfftGetVersion` is rocFFT 1.0.36's `10036`.
- **hipFFTW.** FFTW's interface as AMD's hipFFTW gives it, also on cuFFT, not on cuFFTW. Its soname is unversioned.
  - Host data, pageable or page-locked, is staged through device buffers the plan owns. Device and managed data
    are used in place. The pointer kinds come from `cuPointerGetAttributes`.
  - An execution returns once results on host-visible memory are complete.
  - `fftw_malloc` gives page-locked memory within `HIPFFTW_BYTE_SIZE_LIMIT_PINNED_HOST_ALLOC`, then pageable
    memory within `HIPFFTW_BYTE_SIZE_LIMIT_PAGEABLE_HOST_ALLOC`. `fftw_free` frees any kind.
  - A failure gives a null plan or nothing, and is described on stderr when `HIPFFTW_LOG_EXCEPTIONS` is a positive
    number.
  - Planning flags are checked as hipFFTW checks them (`FFTW_WISDOM_ONLY` unsupported). The cost, flops, time limit,
    printing and cleanup functions do nothing, as in hipFFTW.
- **Callbacks.** rocFFT's load and store callbacks and hipFFT's `hipfftXtSetCallback` are device functions of the
  program's own HIP code, which zlocm translates. An execution with one runs staged: a load pass calls the load
  callback for each input element, `cb(buffer, offset, data, shared)`, into the packed buffer; cuFFT transforms it;
  a store pass calls `cb(buffer, offset, element, data, shared)` for each output element, scaled. Without a load
  (store) callback the gather (scatter) is `strided_copy`'s. The passes are the kernels of
  `crates/zlocm-fft/hip/callbacks.hip`, an AMD code object for gfx950 and gfx1250 (`hip/build.sh`). zlocm-fft
  launches them through `zlocmLaunchWithFunction`, an entry of zlocm's libamdhip64 for zlocm's own libraries that
  `hipGetProcAddress` gives (no export: the export list is AMD's). It finds the program whose image on the current
  device holds the callback's address, requires a function to start there, and translates the pass's code object
  appended to that program's image, as one program (cached per program, code object and function). The pass's call
  through the pointer then goes to the callback's translation with the AMD calling convention of every call, and
  runs on the program's image in device memory. The callback's data is the first of the per-device array. A
  half-precision transform cuFFT runs in single precision converts around the passes. Fields, planar data and
  shared memory for callbacks are refused (`rocfft_status_failure`, `rocfft_status_invalid_arg_value`), and an
  address where no function of a loaded program starts fails the execution.
- **Other answers.** rocFFT's kernel cache does not exist: `rocfft_cache_serialize` gives an empty buffer and
  `rocfft_cache_deserialize` accepts any. Communicators other than `rocfft_comm_none` fail, as in a rocFFT built
  without MPI. A field of planar data, and more than one field per side, are `rocfft_status_failure`.

### rocRAND and hipRAND

`crates/zlocm-rand` builds `librocrand.so.1` and `libhiprand.so.1` (33 and 30 C functions) from one static library.
A generator handle is a boxed `generator::Generator` in both APIs, as a hipRAND generator is a rocRAND one on AMD.
hipRAND's functions convert the type, ordering or direction-vector set to rocRAND's (an unknown one is
`HIPRAND_STATUS_TYPE_ERROR`), call the rocRAND function and convert its status, as hipRAND's `amd_detail` does; a
hipRAND host generator is rocRAND's blocking one. Every function has rocRAND's semantics: the statuses of null and
bad arguments, which orderings, offsets, seeds, dimensions and 64-bit outputs each type takes, its default seeds,
when its state is made again, and Sobol's lengths in whole points.

- **On cuRAND.** Only the Sobol direction vectors come from cuRAND (`curandGetDirectionVectors32/64` of
  `libcurand.so.10`, loaded on first use): they are rocRAND's, byte for byte. No generation runs on cuRAND.
- **On rocRAND's engines.** Every type runs on rocRAND 7.2.4's engine headers, unchanged (`cu/rocrand/`, MIT), its
  distribution functors (`cu/rng/distributions.hpp`) and MT19937's octo engine (`cu/rng/mt19937_octo_engine.hpp`),
  with the device paths of its generation and engine-initialization kernels (`cu/rand.cu`), launched with the grid
  rocRAND takes on gfx950 (its tuning tables have no gfx950 entry, so every ordering takes the defaults) and with
  rocRAND's seeding, offsets and bookkeeping between calls:
  - XORWOW, MRG32K3A, MRG31K3P and LFSR113: 512 blocks of 256 threads, 131072 engines kept in the generator, made
    from the seed with the offset spread over them, and the index of the next one;
  - PHILOX4_32_10 and the four Threefry types: 1024 blocks of 256 threads, each thread's engine made from the seed and
    the position of the generator's next number;
  - MTGP32: 512 engines of one block each, made from the seed and MTGP32's 11213 parameter sets (vendored unchanged,
    placed in device memory); the body of rocRAND's host-only `rocrand_make_state_mtgp32` runs as a kernel;
  - MT19937: 8192 engines (256 blocks of 256 threads, eight threads an engine), each the seed's state jumped ahead by
    rocRAND's jump-ahead kernel with its jump table (`cu/src/rocrand_mt19937_precomputed.cpp`, vendored unchanged,
    turned into bytes by `build.rs`), and rocRAND's short and long generation kernels over the inputs left from the
    last call;
  - the four Sobol types: rocRAND's Sobol kernel and engines, scrambled ones with rocRAND's scrambling. rocRAND 7.2.4
    gives that kernel the direction vectors in place of the scramble constants (its `sobol_generator_template` takes
    both from `get_direction_vectors`), so dimension `d` of a scrambled generator is scrambled with word `d` of the
    scrambled direction vectors; zlocm does the same.
- **Host generators** generate on the device into scratch memory at the host buffer's address modulo 256, which
  decides how rocRAND's kernels split the output, and copy back before returning.
- **Tables.** Poisson and discrete tables are built on the host in rocRAND's order of floating-point operations with
  glibc's `lgamma`; a `rocrand_discrete_distribution_st` and its arrays are in device memory. The direction vectors
  are cuRAND's (rocRAND's, byte for byte); the scrambled ones and the scramble constants (`std::mt19937`) are made on
  the host on first use.
- **Bit for bit with rocRAND** (checked against real rocRAND's outputs, device and host generators): every type
  (XORWOW, MRG32K3A, MRG31K3P, LFSR113, MTGP32, MT19937, PHILOX4_32_10, the four Threefry types, Sobol32, Sobol64 and
  their scrambled types), for integers, uniforms and Poisson, at offsets, at unaligned outputs and across millions of
  values; the direction vectors and scramble constants. **Not bit for bit:** normals and log-normals of every type
  differ in the last bits (CUDA's `logf`, `__sincosf` and `sincospi` against AMD's; half ones are computed in single
  precision, as rocRAND's host generators do), and Poisson above lambda 4000 is within one.
- **Other answers.** Where rocRAND or hipRAND would crash or terminate (a null output pointer for a generator,
  distribution, table or constants; an unknown hipRAND direction-vector set), zlocm returns
  `ROCRAND_STATUS_OUT_OF_RANGE` or `HIPRAND_STATUS_TYPE_ERROR`; a NaN lambda is out of range.

### hipSPARSE and hipSPARSELt

`crates/zlocm-sparse` builds `libhipsparse.so.4` on cuSPARSE 12 (`libcusparse.so.12`) and `crates/zlocm-sparselt`
builds `libhipsparselt.so.0` on cuSPARSELt 0.10 (`libcusparseLt.so.0`), both linked by `tools/build-math.sh` from
the `math_libs` list of `tools/lib.sh`. `zlocm-bindgen` generates `crates/zlocm-sparse-sys` from the hipSPARSE and
hipSPARSELt headers (`sparse.rs`) and cuSPARSELt's (`cusparselt.rs`), and uses zlocm-rocsparse-sys's cuSPARSE
(`cusparse.rs`), both loaded at first use with `zlocm_entry::open_nvidia`; `sparse_entry_points!` defines every export of `exports-hipsparse.txt` (546 functions)
and `exports-hipsparselt.txt` (32) from its declaration, calling the crate's `hipsparse` or `hipsparselt` module.

- **Passed through.** hipSPARSE's NVIDIA backend is a thin layer over cuSPARSE, and its enums have cuSPARSE's values
  (`tools/gen-hipsparse.py` checks every pair), so a hipSPARSE handle, matrix descriptor and every info or generic
  descriptor cuSPARSE has is cuSPARSE's. The generator pairs each hipSPARSE function with the cuSPARSE function of
  the same name and argument types in `libcusparse.so.12`'s exports and writes `forward.rs`, one `forward!` line
  each (370 functions); `csr2cscEx2`'s algorithm, the one enum hipSPARSE numbers differently, is converted.
- **Dropped by cuSPARSE 12, written by hand** on its generic API: `csrmv`, `csrmm`, `csrmm2` (SpMV, SpMM; general
  matrices only), `csrsv2` and `csrsm2` (SpSV, SpSM: the analysis runs with the solve, in the caller's buffer; the
  analysis finds the first zero pivot with a kernel for `zeroPivot`), `csrgemm` and `csrgemm2` (SpGEMM into
  zlocm's memory, then a merge kernel computes `alpha A B + beta D`; the `Nnz` step runs SpGEMM on the structure with
  every value one), the COO array-of-structures format (split into row and column arrays around each call that
  reads it), and the strided-batch setters, whose strides it records.
- **zlocm's kernels** (`kernels/sparse.cu`, built by `zlocm-kernels-build`): sparse level 1 (`axpyi`, `doti`,
  `dotci`, `gthr`, `gthrz`, `roti`, `sctr`), `gemmi`, `csrgeam`, conversions between dense and CSR or CSC, and the
  HYB format, which cuSPARSE lacks: an ELL part (column-major, padded with column -1) of rocSPARSE's width for each
  partition type and a COO part for the rest, with `hybmv`, `csr2hyb` and `hyb2csr`.
- **Values cuSPARSE has differently:** `csr2gebsr_bufferSize` and `gebsr2gebsc_bufferSize` widen cuSPARSE's `int`,
  the double-precision pruning by percentage narrows its percentage to cuSPARSE's float, and `_bufferSize` forms
  cuSPARSE has only as `_bufferSizeExt` call those. Version, revision and status names are hipSPARSE's 4.2.0 and
  rocSPARSE's strings.
- **hipSPARSELt.** Its opaque structures (11024 bytes) hold cuSPARSELt's (512 bytes) first, as hipSPARSELt's own
  NVIDIA backend keeps them; zlocm records after them each matrix's layout and each matmul descriptor's and plan's
  activation. Compute types and split-K modes are converted; FNUZ 8-bit types are `HIPSPARSE_STATUS_NOT_SUPPORTED`.
  hipSPARSELt has one activation where cuSPARSELt has ReLU and GELU switches: those two are cuSPARSELt's, and abs,
  leaky ReLU, sigmoid and tanh (rocSPARSELt's definitions) a kernel (`kernels/sparselt.cu`) applies to D after the
  matmul, on its first stream. A bias type other than the one hipSPARSELt gives by default is not supported.
  `hipsparselt_abort`, which the real library exports undeclared, flushes C's streams and aborts.

### hipSOLVER

`crates/zlocm-solver` builds `libhipsolver.so.1` (`tools/build-math.sh`, as listed in `math_libs` of `tools/lib.sh`)
over cuSOLVER, with cuBLAS and cuSPARSE where cuSOLVER needs them. Its 528 functions are the real library's exports
(`exports-hipsolver.txt`, declarations in `crates/zlocm-solver-sys` from the hipSOLVER headers); every one is
implemented. hipSOLVER's semantics are those of AMD's build (rocSOLVER), where the NVIDIA build differs:

- **Three dense APIs, one implementation.** The regular API (`hipsolverSgetrf`, with `hipsolverHandle_t`) is generic
  over the element type in `dense.rs`, on the trait `Lapack` of cuSOLVER's and cuBLAS's typed functions. The
  hipsolverDn functions call the regular function of their name, as hipSOLVER does, or the generic one when there is
  none (`gesvdaStridedBatched`); the 64-bit API (`hipsolverDnXgetrf` and the parameter objects) passes to cuSOLVER's
  (`dn64.rs`). `tools/gen-hipsolver.py` writes the NVIDIA tables and `Lapack` (`nvidia.rs`) and every function that
  only forwards (`forward.rs`).
- **Workspaces.** A workspace is optional, as on AMD: without one, or one smaller than the size function asks for,
  the function takes device memory of its own on the handle's stream (`cuMemAllocAsync`). Sizes are in elements of
  the matrix type, gels's and gesv's in bytes; a hipsolverDn function that takes a workspace without its size trusts
  it to be what the size function asked for.
- **Composed where cuSOLVER does less.** gesvd and gebrd of wide matrices work on the conjugate transpose (gebrd's
  Householder vectors and scalars exchanged back); gesvdaStridedBatched of wide matrices too, exchanging U and V, and
  with a stride of S below min(m, n) through scratch (cuSOLVER reads and writes min(m, n) values per matrix).
  gesvdjBatched and syevjBatched of matrices over cuSOLVER's batched limit (32) loop over the batch. potrsBatched of
  several right-hand sides is two batched cuBLAS triangular solves; gels is QR (least squares, or for wide matrices
  the minimum-norm solution through the conjugate transpose's QR) and gesv LU, any shape, `X` over `B` allowed,
  `niters` untouched. getrf without pivots (null `devIpiv`) is cuSOLVER's getrf without pivoting; potrsBatched sets
  its infos to 0.
- **Handles.** A hipSOLVER handle owns a cuSOLVER and a cuBLAS handle, and is a real rocBLAS handle when rocBLAS is
  loaded: torch casts it to one for rocBLAS's workspace and for rocSOLVER's strided-batched syevd.
  `hipsolverSetStream` sets all three. The gesvdj and syevj parameter objects are cuSOLVER's.
- **Converted:** fill modes, operations, sides, eigen modes, types and ranges, deterministic modes and statuses; an
  unknown enum is `HIPSOLVER_STATUS_INVALID_ENUM`, a null or unknown handle `HIPSOLVER_STATUS_NOT_INITIALIZED`.
- **Sparse API** (`sparse.rs`): cuSOLVER's `csrlsvchol` and `csrlsvqr`. A matrix descriptor is hipSPARSE's: its type,
  base, fill mode and diagonal are read through the getters of the hipSPARSE the process loaded and set on a
  cuSPARSE descriptor for the call; with none loaded the matrix is general and 0-based.
- **Refactorization API** (`refactor.rs`): cuSOLVER's, whose enums have hipSOLVER's values, solving any number of
  right-hand sides (cuSOLVER's one at a time). cuSOLVER's batched analysis faults (it writes a device structure
  from the host), so a batch is one cuSOLVER handle per matrix set up like the caller's, and
  `hipsolverRfBatchZeroPivot` reads the first zero of U's diagonal from the factors. AMD's build refuses the batched
  functions and the setters (`HIPSOLVER_STATUS_NOT_SUPPORTED`); zlocm implements them.

### rocBLAS

`crates/zlocm-rocblas` builds `librocblas.so.5` (`tools/build-math.sh`, `math_libs` of `tools/lib.sh`) over cuBLAS. Its
1214 functions are the real library's C exports (`exports-rocblas.txt`; declarations in `crates/zlocm-rocblas-sys`,
read from rocBLAS's C header with its beta features, the solution queries); `math_entry_points!` defines each through
`entry::call`, and every one is implemented. Semantics are rocBLAS 7.2.4's, read from its source: argument checks and
their order, quick returns, pointer modes, the device memory protocol.

- **Generated forwarding.** `tools/gen-rocblas.py` writes `src/forward.rs`, as `tools/gen-hipblas.py` does for
  hipBLAS: one macro line per function. 396 pass to their cuBLAS counterpart (`_v2`, `_64`) with the enums converted
  (`convert.rs`: operations 111.. to 0.., fill modes, diagonals, sides, data types; statuses back). 628 batched,
  strided-batched and `_64` forms cuBLAS lacks loop over the unbatched cuBLAS call (a device pointer array read back
  first), 80 over one of zlocm's own (the `_ex` level-1 functions, trtri, gemmt, spr), and 6 32-bit forms widen to
  their `_64` core. The other 104 are written by hand.
- **Handles** (`handle.rs`, `aux.rs`). A handle owns a cuBLAS handle on the current context and device and a 32 MiB
  cuBLAS workspace (so its calls on a stream are capturable). It keeps rocBLAS's state: stream, pointer mode, atomics
  mode (set on cuBLAS: `ROCBLAS_DEFAULT_ATOMICS_MODE`, not allowed by default), math mode (xf32 is gfx942's alone, so
  it stays the default), performance metric, solution fitness query, start and stop events recorded around each call,
  check-numerics mode (`ROCBLAS_CHECK_NUMERICS`). `rocblas_pointer_to_mode` asks CUDA for the pointer's memory type
  and device address.
- **Device memory** (`memory.rs`): rocBLAS's protocol, which rocSOLVER and hipBLAS's callers use on the handles. A
  handle allocates its memory at creation (`ROCBLAS_DEVICE_MEMORY_SIZE`, else
  `rocblas_device_malloc_set_default_memory_size`'s, else 128 MiB; on the stream with
  `ROCBLAS_STREAM_ORDER_ALLOC`), grows it on demand while it manages it, keeps a size set by
  `rocblas_set_device_memory_size`, and uses the caller's from `rocblas_set_workspace`. Borrowing
  (`rocblas_device_malloc_alloc`, freed last in first out) hands out 64-byte aligned pieces. A size query
  (`rocblas_start_device_memory_size_query`) makes each function return `rocblas_status_size_increased` or
  `size_unchanged` with what it would borrow, doing nothing. The variadic C functions are written in C
  (`csrc/variadic.c`, compiled by the `cc` crate) and pass their sizes as an array to Rust.
- **GEMM with types** (`gemm.rs`): `rocblas_gemm_ex`, its batched and strided-batched forms and their `_64` forms
  check their arguments as rocBLAS does, copy C to D when they differ, and run `cublasGemm{Batched,StridedBatched}Ex_64`
  with rocBLAS's compute type for the combination. A solution index names a cuBLAS algorithm: solutions 1 to 24 are
  `CUBLAS_GEMM_ALGO0` to `ALGO23` (each runs on sm_86), 0 or less the default; `rocblas_gemm_ex_get_solutions` and
  `_by_type` list 1 to 24, and `rocblas_gemm_flags_check_solution_index` checks an index without computing. int8
  products cuBLAS refuses (its int8 GemmEx wants A transposed) run on zlocm's kernel. `rocblas_gemm_ex3` (fp8) is not
  among this library's exports.
- **zlocm's kernels** (`kernels/rocblas.cu`, through `zlocm-kernels`): the mixed-type `_ex` level-1 functions (axpy,
  scal, rot, dot, dotc, nrm2: each pair of rocBLAS's type combinations, computed in the execution type), geam_ex's
  min-plus and plus-min products, packed complex spr, syrk_ex's combinations, int8 GEMM, gemmt's triangle copy, and
  the numerics checks. The rest by hand (`own.rs`) composes cuBLAS: gemmt as a full product into borrowed memory and
  its triangle copied, trtri as a triangular solve against the identity, trsm_ex as trsm (its inverse argument,
  rocBLAS's speed-up, unused).
- **Numerics checks** (`check.rs`): with a check-numerics mode set, a function's matrix and vector arguments (by name
  and shape) are scanned before and after the call for NaN, infinity, zero and denormal values; rocBLAS's messages,
  and `rocblas_status_check_numerics_fail` in fail mode.
- **Logging** (`log.rs`): `ROCBLAS_LAYER`'s trace (each call and its arguments), bench (rocblas-bench command lines)
  and profile (call counts, written at exit) layers, to the files `ROCBLAS_LOG_TRACE_PATH`, `_BENCH_PATH`,
  `_PROFILE_PATH` or `ROCBLAS_LOG_PATH` name, else standard error; the internal layer (8) notes where zlocm departs
  from cuBLAS's path (the int8 kernel, unsupported math modes).
- **Not C:** rocBLAS also exports `rocblas_internal_*` C++ functions (its kernels' templates), which the image's
  rocSOLVER imports. They are not part of the C API and are not exported; rocSOLVER is replaced in turn.
### rocSPARSE

`crates/zlocm-rocsparse` builds `librocsparse.so.1` (rocSPARSE 4.2 of ROCm 7.2) on cuSPARSE 12 (`libcusparse.so.12`,
loaded at the first handle through `open_nvidia`) and its own CUDA kernels (`cu/*.cu`, compiled by nvcc at build time
through zlocm-kernels). It exports the real library's 711 C functions (`exports-rocsparse.txt`): the 700 its header
declares, defined by `rocsparse_entry_points!` from the generated declarations, and 11 written by hand (`extra.rs`):
the argument descriptor functions (`rocsparse_argdescr_*`) and `rocsparse_create_csr_descr_SWDEV_453599`, the CSR
constructor hipSPARSE calls, which takes null arrays for an empty matrix. rocALUTION's HIP backend, the image's other
consumer, takes 202 of them. `crates/zlocm-rocsparse-sys` holds both generated bindings: rocSPARSE's and cuSPARSE's
(the latter a table of function pointers loaded with libloading).

- **Objects.** Handles, matrix descriptors, `mat_info`, HYB matrices, color infos and the generic API's descriptors
  (sparse and dense vectors and matrices of every format, the SpMV, SpGEAM, SpTRSV, SpTRSM, sparse-to-sparse and
  extract descriptors) are Rust boxes behind rocSPARSE's opaque pointers, with rocSPARSE's argument checks and
  statuses (`rocsparse_status_invalid_size` for `nnz > m * n`, `invalid_value` for an unknown enum, in rocSPARSE's
  order). A handle holds its stream, pointer mode and a cuSPARSE handle, given the stream and
  pointer mode before each forwarded call. `rocsparse_copy_mat_info` shares the analyses of the info it copies.
- **Forwarded to cuSPARSE** where it has the operation with rocSPARSE's meaning: `csrmv` of general and
  triangular matrices and `csrmm` (SpMV, SpMM), `bsrmv`, `bsrxmv`, `bsrmm`, the generic level 1 (`axpby`,
  `gather`, `scatter`, `rot`), triangular solves and incomplete factorizations on the BSR routines cuSPARSE 12
  keeps (`bsrsv2`, `bsrsm2`, `bsrilu02`, `bsric02`, `csrilu02`, `csric02`; CSR as BSR of block size 1, since
  cuSPARSE 12 dropped `csrsv2` and `csrsm2`; `spsv` and `spsm` of 64-bit indices and COO on SpSV and SpSM),
  tridiagonal and pentadiagonal solvers (`gtsv2*`, `gpsvInterleavedBatch`; systems of 2 rows, which cuSPARSE
  refuses, on a kernel), and conversions (`csr2csc` by `Csr2cscEx2`, `coo2csr`, `csr2coo`, `csr2bsr`, `bsr2csr`,
  `gebsr2csr`, `csr2gebsr`, `gebsr2gebsr`, `gebsr2gebsc`, `nnz`, the sorts).
- **Own kernels** (`cu/*.cu`) for the rest: level 1 (`axpyi`, `doti`, `gthr`, `sctr`, `roti`, `spvv`); symmetric
  `csrmv`, `coomv`, `ellmv`, `gebsrmv`, `gemvi`, `gemmi`, `gebsrmm`; ELL and HYB formats and their conversions;
  dense to and from sparse; `csrgeam`, `csrgemm`, `bsrgeam`, `bsrgemm` with rocSPARSE's stages; the generic API
  (SpMV in both versions, SpMM, SpGEMM, SpGEAM, SDDMM, dense / sparse / sparse-to-sparse conversion, extract) over
  every format as (row, column, value position) triples, reading and writing values through a run-time type switch,
  so rocSPARSE's mixed-precision combinations (f16, bf16, i8 into i32 or f32) need no code per type; `csritsv` and
  `csritilu0` (rocSPARSE's iterations); compression, pruning, `check_matrix_*`, `bsrpad_value`, permutations; and
  `csrcolor` (rocSPARSE's coloring rounds, the reordering finished on the host). The kernels are templates over the
  four value types (and 32/64-bit indices) instantiated under `extern "C"` names (`axpyi_d`) and launched by name;
  a scalar comes as `Scal<T>` (a device pointer or the value), so one kernel serves both pointer modes. Where
  rocSPARSE returns `not_implemented` (a Hermitian `csrmv`, an ELL `spsm`, integer SpGEMM), so does zlocm.
- **Analyses and pivots.** A `mat_info` keeps each analysis by key (fill mode, operation, diagonal type), so
  rocALUTION's ILU analysis and its two triangular ones share one info; `*_clear` removes them. Zero pivots come from
  a check of the diagonal (missing entries at analysis, zero values at solve) or from cuSPARSE, singular pivots from
  the tolerance set on the info, and `*_zero_pivot` answers them as rocSPARSE does, by pointer mode.
- **Buffers.** cuSPARSE's work buffers are allocated inside the call (`cuMemAllocAsync` on the handle's stream), so
  most `*_buffer_size` functions report a small fixed size (256 bytes) instead of rocSPARSE's; `csritilu0` keeps
  its state in the caller's buffer, as rocSPARSE does.
- **Not quite rocSPARSE.** `csric0` of an indefinite matrix gives NaN (cuSPARSE) where rocSPARSE takes the square
  root of the absolute value; the row is reported as a singular pivot. `csritilu0` sweeps Jacobi-style (all entries
  from the previous iterate) instead of in place; both converge to the same factors.
- **Debugging switches** (`rocsparse_enable_debug*`, `rocsparse_state_roctx`, ...) hold what rocSPARSE's do, read
  from the same `ROCSPARSE_DEBUG*` and `ROCSPARSE_ROCTX` variables; zlocm logs through `ZLOCM_LOG`.

### MIOpen

`crates/zlocm-dnn` builds `libMIOpen.so.1` (MIOpen 3.5.1 of ROCm 7.2.4) on cuDNN 9 (`libcudnn.so.9`, loaded at first
use like the other NVIDIA libraries). Its 271 functions are the real library's C exports, each with the real symbol
version `MIOPEN_HIP_1`, which torch's references name (`exports-MIOpen.txt`; declarations in `crates/zlocm-dnn-sys`,
from MIOpen's header with its beta API; `tools/lib.sh`'s version script and `check_exports.sh` take an export list's
second column as the symbol's version). `dnn_entry_points!` defines each through `entry::call`, and every one is
implemented; the five the header does not declare (`miopenGetTensorCastType`, `miopenHiddenSetConvolutionFindMode` and
its getter, `miopenConvolutionABBackwardWeightsGetWorkSpaceSize`, `miopen_sqlite3_memvfs_init`) are written by hand.
Semantics are MIOpen 7.2.4's, read from its source: argument checks, statuses, defaults, layouts.

- **Objects.** Handles, descriptors, problems, solutions, plans and backend descriptors are tagged Rust boxes behind
  MIOpen's opaque pointers (`object.rs`), so a null or mistaken pointer is `miopenStatusBadParm`. A handle holds its
  stream (a CUDA stream), a cuDNN handle made on first use, the program's allocator, and profiling's last time.
- **On cuDNN** where it has the operation with MIOpen's meaning: convolutions, batch normalization, softmax, pooling
  (average), LRN (cross-channel within cuDNN's limits), activations cuDNN computes with MIOpen's formula, OpTensor,
  reductions, tensor set, scale and transform, RNNs (cuDNN's v8 API) and CTC loss.
- **Convolutions** (`conv/`). Forward, backward data and backward weights, 1- to 3-dimensional (1-D as 2-D),
  grouped, transposed (MIOpen's transposed forward is cuDNN's backward data with the roles exchanged, and back),
  in any strides (a filter cuDNN cannot take is copied packed into the workspace). A solution or algorithm is a cuDNN
  algorithm (`solution_id` 1000 + 100 × direction + algorithm, its MIOpen class by kind: GEMM, direct, FFT,
  Winograd, implicit GEMM), or zlocm's direct kernels (`kernels/conv.cu`, any type, int8 into int32 among them),
  which every problem has, needing no workspace. Find benchmarks cuDNN's algorithms (`cudnnFind*AlgorithmEx`) in
  normal and trust-verify find modes, under exhaustive search or a searching tuning policy, else ranks them by
  cuDNN's heuristics (MIOpen's fast and hybrid modes do not run kernels either); a run uses Find's choice for the
  algorithm class it is given when it fits the workspace, else the best that fits. Workspace queries return what
  cuDNN's best algorithms want (at most 256 MiB). FP32 never uses TF32, as MIOpen's results would not.
- **Find 2.0** (`find.rs`, `ops_find.rs`). Problems hold copies of their operator descriptors and tensors by
  argument id; fused problems propagate descriptors as MIOpen's. Convolution problems find and benchmark cuDNN's
  algorithms and the direct kernels; softmax and attention problems have one solution each; activation, bias and
  batch normalization problems (which MIOpen's Find refuses unless fused) and fused problems run as fusion plans.
  Solutions save to zlocm's own binary format (magic `zlocmSol`); `miopenLoadSolution` reads it and MIOpen 7.2.4's
  own MessagePack solutions (`miopen_ser.rs`): the problem as MIOpen's `to_json` wrote it, AMD code objects and
  tuning skipped, a convolution solver's name mapped to its MIOpen algorithm class, whose fastest cuDNN algorithm
  fitting the workspace given (else another, else the direct kernels) runs.
- **Fusion plans** (`fusion.rs`). A plan runs its operators one after another on the stream, scratch tensors
  between them: convolution (cuDNN or the direct kernels, of the class `SetAlgo` chose), bias, activation, batch
  normalization inference and training, and, for backward plans, in reverse: batch normalization backward then
  activation backward runs as MIOpen's fused kernel, recomputing the activation's input. MIOpen compiles only the
  chains its fused kernels implement; zlocm runs any chain whose tensors match. `miopenConvolutionBiasActivationForward`
  is such a plan with z added when given, for any activation mode (MIOpen's: ReLU only).
- **RNNs** (`rnn.rs`, `rnn/run.rs`). MIOpen's parameter layout (all matrices, then all biases; gate order i, f, o, g
  for LSTM and z, r, n for GRU) is copied to and from cuDNN's weight space each call, so torch's offsets through
  `miopenGetRNNLayerParamOffset` and its siblings address what MIOpen's would. The workspace MIOpen's size queries
  report holds cuDNN's workspace, weight space and weight gradients, which backward weights reads where backward data
  left them, as torch passes it; inter-layer dropout uses the MIOpen dropout descriptor's cuDNN twin.
- **Own kernels** (`kernels/*.cu`, compiled by nvcc at build time) for what cuDNN lacks or computes differently:
  activations outside cuDNN's set, max pooling with MIOpen's index workspace, within-channel LRN, dropout (MIOpen's
  mask in the reserve space), batch normalization where cuDNN refuses the types, the CTC loss's blank label and
  probability input, the newer operations (layer, T5, add-layer and group normalization, cat, getitem, RoPE, PReLU,
  GLU, kthvalue, margin losses, reductions, the fused Adam and AdamW variants), and multi-head attention
  (`mha.rs`): forward and backward in float and FNUZ fp8 with MIOpen's descales, scales and amaxes, dropout
  reproducing MIOpen's generator (rocRAND XORWOW in its wave64 layout), and the causal mask.
- **Backend (graph) API** (`backend/`). Descriptors with MIOpen's attribute rules; a finalized operation graph is
  built again as cuDNN backend descriptors (names and values translated by `names.rs`, checked against both
  headers), its engines cuDNN's heuristic ones (TF32 ones dropped for 32-bit graphs) and then zlocm's engine, which
  runs the graph an operation at a time (convolutions through `conv/`, the rest on `kernels/graph.cu`): the
  convolution + bias + residual + activation graph and attention built from basic operations, which cuDNN has no
  engine for on every GPU, and FNUZ fp8 conversions. A graph matching MIOpen's 8-bit attention patterns
  (`MHA_Fwd_F8_Pattern`, `MHA_Bwd_F8_Pattern`) has zlocm's engine alone, which runs it as MIOpen does, as the MHA
  problem whose tensors the pattern maps (`mha.rs`). A plan's JSON representation is MIOpen's MessagePack envelope (header,
  engine configuration, intermediate ids) under zlocm's magic number, its engine configuration the engine and the
  descriptors that make the graph, which reading makes again through the same attribute rules (`serial.rs`).
  Plans MIOpen 7.2.4 wrote (its magic number) are read too and run without a graph, as MIOpen's executors: a find
  2.0 solution with its tensor id map, or the convolution + bias + residual add + ReLU pattern; their bytes are
  given back as read.
- **SQLite.** `miopen_sqlite3_memvfs_init` is MIOpen's in-memory SQLite VFS (`memvfs.rs`), taking SQLite's
  functions from the routine table SQLite passes.
- **Refused or different.** FNUZ data types are refused by cuDNN-backed operations (`miopenStatusUnsupportedOp`);
  workspace and reserve sizes are cuDNN's needs, not MIOpen's formulas; `miopenGetConvolutionDescriptor` of a
  non-2-D descriptor is `miopenStatusUnknownError`, as MIOpen's. MIOpenDriver, which links MIOpen's C++ internals,
  cannot run on the replacement (`internal_consumers` of `tools/lib.sh`).

### rocSOLVER

`crates/zlocm-rocsolver` builds `librocsolver.so.0` (`tools/build-math.sh`, `math_libs` of `tools/lib.sh`) over
cuSOLVER and cuBLAS, with its own CUDA kernels (`kernels/*.cu`, through `zlocm-kernels`) for what they lack. Its 965
functions are the real library's C exports (`exports-rocsolver.txt`; declarations in `crates/zlocm-rocsolver-sys`,
generated from rocSOLVER's header, plus `src/extra.rs` for the exports the header does not declare);
`rocsolver_entry_points!` defines each through `entry::call`, converting the arguments of every precision and form
(plain, batched with pointer arrays, strided batched, `_64`, `info32`) to one generic implementation per routine
(`src/imp`), and every one is implemented. Semantics are rocSOLVER 3.32's (ROCm 7.2.4): argument checks in its
order (handle, values, sizes, pointers), info values, LAPACK's output layouts.

- **rocBLAS's handles, public C API only.** A rocSOLVER handle is a rocBLAS handle. The library resolves the rocBLAS
  functions it uses from the process (`src/rocblas.rs`: the loaded `librocblas.so.5`, else the process's symbols, else
  loading it): handles, streams, vector and matrix copies, and the device memory protocol
  (`rocblas_is_device_memory_size_query`, `rocblas_set_optimal_device_memory_size_impl`,
  `rocblas_device_malloc_*`). So it runs on ROCm's rocBLAS or zlocm's, and needs none of rocBLAS's
  `rocblas_internal_*` C++ functions, which the real rocSOLVER imports. Each thread keeps a cuSOLVER and a cuBLAS
  handle per context, set to the rocBLAS handle's stream for each call.
- **Workspace.** Each function sizes its device workspace first: in a size query it reports the size to rocBLAS and
  returns; otherwise it borrows the memory from the handle (`rocblas_device_malloc_alloc`). cuSOLVER's own
  workspaces, whose size cuSOLVER gives only once called, are allocated on the stream (`cuMemAllocAsync`) and freed
  after the call.
- **cuSOLVER where it has the routine,** one problem at a time (pointer arrays read to the host), for problems over 32
  (`SMALL`): getrf (with and without pivots), getrs, potrf, potrs, geqrf, syevd / heevd (and syev, syevdj),
  syevdx, sygvd, sygvdx, syevj, sygvj, gesvd, gesdd and gesvdj, the Jacobi ones with rocSOLVER's tolerance, sweeps
  and residual. A contiguous strided batch of syevd (torch's call: `lda = n`, strides n² and n) is one
  `cusolverDnXsyevBatched`. syevx, sygvx and their forms use syevdx / sygvdx (abstol is not used); the
  `_inplace` forms return nev on the host. gesvdx selects from the full SVD.
- **Kernels for the rest and for small problems** (one 256-thread block per problem, the whole batch in one launch):
  the unblocked factorizations (getf2, potf2, LQ, QL, RQ, sytf2 / sytrf with Bunch-Kaufman pivots, the block
  tridiagonal geblttrf / geblttrs and their interleaved forms), generation and application of Q (org* / ung*,
  orm* / unm*, larf, larfg, larft, larfb), bidiagonal and tridiagonal reductions (gebrd, labrd, sytrd, latrd),
  sygst, inverses (getri, trtri, potri, lauum), laswp, lasr, lacgv, gels (QR or LQ, B kept when A is rank
  deficient), and the tridiagonal and bidiagonal solvers: sterf, steqr, stedc and stedcj (implicit QL with shifts),
  stedcx, stebz (bisection), stein (inverse iteration), bdsqr and bdsvdx (one-sided Jacobi on the bidiagonal).
  gesv and posv keep B of a singular problem, as rocSOLVER does.
- **Sparse refactorization** (`csrrf_*`, `kernels/rf.cu`): cuSOLVER's Rf is gone from CUDA 13, so sumlu, splitlu,
  the LU and Cholesky refactorizations on the analysed pattern (P A Q' = L U, Q' A Q = L L') and the solves are
  kernels; the rfinfo records the mode and the analysis, and a refactorization or solve before an analysis in its
  mode is `rocblas_status_internal_error`.
- **Extras:** the version (`3.32.0.dabb6df2b9`), algorithm modes per handle (kept and reported; they choose no
  algorithm here), and the logger: `rocsolver_log_begin` reads `ROCSOLVER_LAYER`, `ROCSOLVER_LEVELS` and the log
  paths; trace and bench lines name each call, the profile counts calls and their host time.

## Relation to ZLUDA

| ZLUDA | zlocm |
|---|---|
| `zluda_bindgen` | `zlocm-bindgen` |
| `cuda_macros` | `zlocm-hip-macros` |
| `zluda` (libcuda over HIP) | `zlocm-hip` (libamdhip64 over CUDA) |
| `ptx` compiler: PTX ─▶ LLVM ─▶ AMD GPU | kernel path: AMD GPU machine code ─▶ PTX, decoded instructions translated directly |
| `zluda_blas`, `zluda_blaslt` (cuBLAS(Lt) over hipBLAS(Lt)) | `zlocm-blas` (hipBLAS(Lt) over cuBLAS(Lt)) |
| `zluda_dnn` (cuDNN over MIOpen) | `zlocm-dnn` (MIOpen over cuDNN) |
| `zluda_fft` (cuFFT over rocFFT) | `zlocm-fft` (rocFFT, hipFFT, hipFFTW over cuFFT) |
| `zluda_...` (others) | not started |
| `zluda_trace` | `ZLOCM_LOG=trace` (calls), `ZLOCM_DUMP` (code objects, PTX), `ZLOCM_TRACE` (registers) |
| `zluda_cache` | `ZLOCM_CACHE`: cubins by PTX hash (translation itself still runs on each process's first use) |
| `zluda_precompile` | `zlocm precompile` (functions kernels share); `zlocm extract` finds the code objects |

ZLUDA is dual-licensed Apache-2.0 / MIT; code taken from it keeps its notice.
