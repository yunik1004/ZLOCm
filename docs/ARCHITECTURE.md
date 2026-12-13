# Architecture

ZLOCm runs ROCm host code on Linux and executes its GPU workloads on NVIDIA hardware. It mounts its replacement
libraries over the installed ROCm libraries at run time. The project targets ROCm compatibility on NVIDIA hardware.

## Layers

```text
ROCm application
  HIP calls ────────────────▶ zlocm-hip ────────────▶ CUDA driver
    gfx950 / gfx1250 code ──▶ zlocm-loader ────────▶ zlocm-isa ──▶ zlocm-ptx ──▶ CUDA JIT
  Library calls ────────────▶ ZLOCm libraries ─────▶ NVIDIA libraries and ZLOCm kernels
  HSA and SMI calls ─────────▶ zlocm-hsa / zlocm-smi ▶ HIP and NVML
```

`zlocm-loader` reads code objects, their metadata and relocations. `zlocm-isa` decodes instructions using its
generated opcode tables. `zlocm-ptx` translates the decoded programs. HIP submits the resulting kernels through
the `zlocm-cuda` driver table. [Kernel path](#the-kernel-path)

`zlocm-entry` provides the ABI call boundaries and `zlocm-kernels` provides context and launch support to the
library implementations. `zlocm-so` links the replacements. The CLI uses the same registry to build, mount and
check them. [Library registry](../crates/zlocm-libs/src/lib.rs) · [Math libraries](#math-libraries)

## The HIP layer

### One list of entry points

`crates/zlocm-hip-sys/src/hip.rs` declares the HIP runtime API. `zlocm-bindgen` generates it from ROCm 7.2.4's
headers, running inside a ROCm image where libclang and the headers are (`cargo xtask bindgen`). The same run writes
`crates/zlocm-hip-sys/exports.txt`: every symbol the real `libamdhip64.so.7` exports, with its symbol version.

`zlocm-hip-macros::hip_entry_points!` reads both files at compile time. For each declared function the real
library exports, it emits an `extern "C"` definition with the declared signature:

- names in its first list (`crates/zlocm-hip/src/lib.rs`) call `crate::imp::<name>`, which has the same
  signature, and report themselves to HIP's tracer (`crate::tracer`, below) with their arguments as
  `hip_prof_str.h`'s `hip_api_data_t` records them (`hip.rs` declares it, with the API ids);
- names in its second list (empty) would return `hipErrorNotSupported` without being logged as unimplemented;
- every other name would return `hipErrorNotSupported` (or the return type's equivalent) and log itself once; no
  export is left to it.

Texture and surface objects and references (`imp/texture.rs`) check their arguments in the order AMD's runtime does,
then return `hipErrorNotSupported`, as it does on these devices: gfx950 and gfx1250 have no image instructions
(`hipDeviceAttributeImageSupport` is 0). Binding a reference looks it up among those `__hipRegisterTexture`
registered first (`hipErrorInvalidSymbol` for another), as AMD's `getStatGlobalVar` does.

HIP's tracing interface (`hipRegisterTracerCallback`, which roctracer hooks; `crates/zlocm-hip/src/tracer.rs`) works
as CLR's `api_callbacks_spawner_t` and ROCclr's `activity_prof`: around each API call the registered function is asked
whether that API is traced, and when it is, the call takes the correlation id it wrote, records its arguments and calls
its `phase_enter` and then `phase_exit`. Each kernel dispatch, copy, fill and marker (event record) asks whether its
operation kind is traced, commits to a record, and delivers an `activity_record_t` when it completes: its command type,
the bytes copied or the kernel's name, the device's agent node and the stream's queue id, and its start and end on the
host's `CLOCK_BOOTTIME` (ROCr's system clock, which roctracer and zlocm's HSA runtime read), timed by a host function
enqueued before and one after it. Nothing is enqueued while no tracer follows operations, nor for operations
captured into a graph (they are not commands).

26 exports have no declaration in any public header: the registration calls hipcc puts in every HIP binary's
constructors (`__hipRegisterFatBinary`, `__hipRegisterFunction`, ...), `__hipPush/PopCallConfiguration`, two
C++-mangled launch functions, legacy `R0000` variants, GL interop and debugger and tracer hooks. 24 of them are
written by hand in `crates/zlocm-hip/src/extra.rs`, with signatures from ROCm's CLR sources; the other two are
left out (below). The same run of `cargo xtask bindgen` writes `api-names.txt`, the names `hipApiName` gives, and
`api-tables.txt`, the layout of HIP's dispatch tables (below).

This follows ZLUDA's `zluda_bindgen` and `cuda_macros`.

### Dispatch tables and profilers

AMD's runtime keeps its API in three dispatch tables (`HipDispatchTable`, `HipCompilerDispatchTable`,
`HipToolsDispatchTable` of `hip/amd_detail/hip_api_trace.hpp`): each export calls through its table's entry, and the
first use of a table registers it with rocprofiler-register (`rocprofiler_register_library_api_table`, named "hip",
"hip_compiler" and "hip_tools", version `7 * 10000 + 2 * 100`), which lets a tool such as rocprofiler-sdk
(`rocprofv3 --hip-trace`) replace entries with wrappers before any call goes through them. zlocm does the same:

- `crates/zlocm-hip-sys/api-tables.txt` lists each table's fields in order with the function each holds (after the
  header's renaming macros: `hipChooseDevice_fn` holds `hipChooseDeviceR0600`) and the step version that added it,
  generated by zlocm-bindgen's `hip` run from the header;
- `hip_entry_points!` emits the tables with the header's layout (`size`, then one address per field) as statics
  (`HIP_DISPATCH_TABLE`, ...). A generated export's body becomes `table_<name>`, which the entry starts at; the export
  loads its table's registration state and the entry, and calls it. The tracer's report (`crate::tracer::Api`) is
  in the body, as `HIP_INIT_API` is in AMD's. The hand-written exports a table holds (`extra.rs`, `#[dispatched]`)
  do the same; entries of functions zlocm does not export are null, as AMD's `hipExtHostAlloc_fn` and
  `__hipReportDevices_fn` are. The exports without an entry (`hipChooseDevice`, `hipGetDeviceProperties` of before
  6.0, `hipRegisterTracerCallback`, ...) call their body directly, as AMD's do;
- `crates/zlocm-hip/src/dispatch.rs` registers a table on its first call when the loader finds
  librocprofiler-register.so.0 (AMD's runtime links it; zlocm opens it, global, and does nothing without it), with
  the import functions rocprofiler-register is given (`rocprofiler_register_import_hip`, ..., not exported, as in
  AMD's library). A call made while its table is being registered (by the tool's initialization) goes to the entry
  as it stands. Once the driver is initialized, the devices' UUIDs go to the tools table's `__hipReportDevices` when
  a tool has set it, as AMD's runtime reports its devices.

### Symbols and versions

Binaries linked against ROCm import versioned symbols (`hipMalloc@hip_4.2`, 17 versions from `hip_4.2` to
`hip_7.2`). The dynamic loader refuses a library that lacks a version a binary needs, so zlocm's library carries
the same versions.

A Rust `cdylib` cannot: rustc passes its own version script, exporting every `#[no_mangle]` function of every crate
in it without versions, which a second script cannot narrow. Each library is therefore a binary target of
`crates/zlocm-so` (`#![no_main]`, the crate linked in), whose build script links it with `-shared`, the real soname
(`libamdhip64.so.7`) and a version script made from the export list (`exports.txt`; `zlocm_libs::Lib::version_script`).
Its file is `target/<profile>/libamdhip64`; zlocm's programs and tests place it as `target/zlocm/libamdhip64.so.7`.
The `exports` test checks the result against `exports.txt`.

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
taking only write-combined from their flags. Coherent host memory (hipHostMalloc's default, and its coherent,
mapped, NUMA-user and uncached flags, as CLR decides) and fine-grained device memory (`hipExtMallocWithFlags` with
`hipDeviceMallocFinegrained` or signal memory) are CUDA managed memory: CUDA's mapped host memory is not atomic
between host and device on PCIe GPUs, managed memory is (`imp/memory.rs`). Coherent host memory prefers the host,
every device maps it, and pointer queries report it as host memory; non-coherent host memory is pinned. Copies use
`cuMemcpy` / `cuMemcpyAsync` whatever the `hipMemcpyKind`, since with unified addressing every pointer says where it
lives. CUDA's stream memory operations refuse managed memory, so waits, writes and batches of them on it run as
zlocm's one-thread kernels on the stream (`imp/wait.rs`; a batch in order, in one launch per 160 operations).

CU masks (`hipExtStreamCreateWithCUMask`, `ROC_GLOBAL_CU_MASK`) are SM partitions of CUDA green contexts
(`imp/cumask.rs`). Each device's SMs are split once into the smallest groups CUDA allows (2 SMs before compute
capability 9.0, 8 after); the physical CUs are spread over the groups in order, and a mask gets the groups its CUs
fall in, so disjoint masks run on disjoint SMs. A masked stream is an ordinary CUDA stream whose kernels run on a
stream of the green context, ordered with it by two events; a graph launched on it runs an execution made again with
its kernel nodes bound to the green context (CLR runs a graph's kernels on the launching stream's queue); graph
nodes' graphs are inlined there (edges keep their data), since CUDA keeps their kernels' context, and changes to the
execution (child graphs included) are mirrored on zlocm's copy of its graph. A launch of a different execution than
the last one made of the same execution waits for that launch, as CUDA orders one execution's launches. A global mask
applies to every stream, and the device reports the CUs it leaves; cooperative launches use the global mask's
partition, not a stream's.

Graph memory nodes are zlocm's, as CLR's are its own (`imp/graphmem.rs`), not CUDA's memory nodes, which CUDA
neither clones, nests, nor instantiates twice. An allocation node (`hipGraphAddMemAllocNode`, or `hipMallocAsync`
captured) reserves its address when it is made, as CLR's `ReserveAddress` does, and is a host node of zlocm's
function and the allocation's record; a free node likewise. Such a graph holds only plain nodes, so it clones, nests
and runs on CU masks' partitions. A launch backs the allocations it runs with memory of the device's graph pool,
which keeps freed memory until `hipDeviceGraphMemTrim`; the nodes' functions count used memory in stream order, and
memory goes back to the pool on the host once a free has run. Until then the address keeps its memory (CLR unmaps it
when the free runs), and while no memory backs it the address is mapped to one placeholder block, so CUDA takes it
for device memory when it is captured into a copy. The API checks and the pool's attributes are CLR's: a free node
takes an allocation node's address once, a graph with memory nodes instantiates once, a launch again while its
allocations are not freed fails unless the execution frees them on launch, and high watermarks reset to 0 only.

### Devices and contexts

HIP has a current device per thread. zlocm keeps it in a thread local and, before any call that needs a context,
makes that device's CUDA primary context current on the thread (`crates/zlocm-hip/src/imp/ctx.rs`). Primary
contexts are retained on first use and kept for the life of the process.

A device reports two kinds of properties (`crates/zlocm-hip/src/imp/device.rs`):

- what AMD kernel code depends on, from the kernel architecture's profile (`ZLOCM_ARCH`, gfx950 when unset):
  `gcnArchName`, wave size, `major.minor` (9.5 for gfx950) and LDS as `sharedMemPerBlock` (160 KiB on gfx950).
  Programs pick their kernels and size wave-dependent work by these, and check their kernels' LDS against it
  (aiter refuses a kernel whose LDS is larger): a kernel needing more than the GPU's blocks have runs with its LDS
  in global memory (see Launch).
- everything else, by default from the CUDA device: its name (`cuDeviceGetName`), multiprocessor count,
  registers, thread, block and grid limits, memory size, clocks, L2, PCI location, UUID.

With `ZLOCM_ARCH` set, devices report that architecture's whole profile instead, an AMD Instinct device: its name
(AMD Instinct MI355X for gfx950), compute units (256), LDS as `sharedMemPerBlock`, registers as AMD's runtime
counts them, 2048 threads a CU, XCCs and PCI chip ID, for programs (aiter) that check their kernels against an
AMD device's figures. Reporting 256 compute units on a GPU with fewer SMs keeps results the same but changes how
persistent kernels spread over the GPU.

HIP caches static device properties per thread and device. Each property query applies the current
`ROC_GLOBAL_CU_MASK` to the cached physical CU count. This lets repeated Tensile queries reuse device attributes
and keeps the reported CU count responsive to the mask.

`hipGetProcAddress` gives the form of a function a HIP version names, as AMD's does: for a version from 6.0 the
`R0600` one where there is one (`hipGetDeviceProperties` then fills the 6.0 `hipDeviceProp_t`), for an earlier
one the `R0000`, and with `hipEnablePerThreadDefaultStream` the `_spt` form where there is one. It finds them
among the library's own exports, which works when the library was loaded `RTLD_LOCAL` (Triton loads it so).

Cache and shared memory bank configurations are checked and change nothing, as in AMD's runtime (its header: AMD
devices have no reconfigurable cache or banks): `hipDeviceGetCacheConfig` is `hipFuncCachePreferNone` and
`hipDeviceGetSharedMemConfig` 4-byte banks whatever was set, and the `hipCtx` forms of the setters and of
`hipCtxGetCacheConfig` are `hipErrorNotSupported`. Deliberate deviation: `hipCtxGetSharedMemConfig` refuses a null
pointer (`hipErrorInvalidValue`), which AMD's writes through.

The context API is CLR's (hip_context.cpp) over each device's primary context: a context stack per thread apart
from the current device (`hipCtxCreate` pushes without making the context current, `hipCtxPopCurrent` pops without
changing the device, `hipCtxPushCurrent` and `hipCtxSetCurrent` make it current), `hipCtxCreate`'s flags reported
by `hipGetDeviceFlags`, `hipCtxSynchronize`, `hipCtxGetFlags` and `hipCtxGetApiVersion` `hipErrorNotSupported`,
`hipCtxEnablePeerAccess` and `hipCtxDisablePeerAccess` no-ops, and `hipDevicePrimaryCtxGetState` flags 0. zlocm's
own libraries synchronize with the CUDA driver's `cuCtxSynchronize`. Deliberate deviations: `hipCtxCreate` and
`hipCtxGetCurrent` refuse a null output (`hipErrorInvalidValue`), which AMD's writes through, and
`hipCtxSetCurrent` and `hipCtxPushCurrent` refuse a handle that is no primary context (`hipErrorInvalidContext`),
which AMD's takes for a device.

`hipDeviceGetAttribute` answers every attribute of ROCm 7.2.4 as AMD's runtime does, and `hipErrorInvalidValue`
for those it does not answer either; memory capabilities are CUDA's, as zlocm's memory functions are.

Programs that ask ROCm's tools what GPUs there are (aiter, sglang) find them through zlocm's `rocminfo` and
`offload-arch` (`crates/zlocm-cli`), which zlocm-run mounts over the image's (those read the KFD driver, which a
CUDA machine lacks): each NVIDIA GPU is an agent of the kernel architecture (name, ISA, wave size), with its own
memory, and the real GPU's name and multiprocessor count as marketing name and compute units (the profile's with
`ZLOCM_ARCH` set); `offload-arch` prints the kernel architecture.

### Streams, graphs and cooperative launches

Streams, events and graphs are CUDA's, so capture and graph semantics are CUDA's, except for the functions CLR
checks during a capture. zlocm keeps the captures as CLR does (`imp/capture.rs`): every capture; one in global or
thread-local mode is its thread's (`tls.capture_streams_`), one in global mode every thread's
(`g_captureStreams`); and the thread's capture mode (`hipThreadExchangeStreamCaptureMode`). Each function CLR
checks runs CLR's check at CLR's place among its argument checks and answers as CLR: a refused call returns CLR's
code without reaching CUDA, after invalidating exactly the captures CLR invalidates; zlocm invalidates one by
querying its stream in relaxed mode (CUDA refuses a capturing stream's query and invalidates that capture alone),
so `hipStreamIsCapturing`, `hipStreamGetCaptureInfo`, work on the stream (`hipErrorStreamCaptureInvalidated`) and
`hipStreamEndCapture` (`hipErrorStreamCaptureInvalidated`, no graph) see it as CLR's would. A call the check lets
through runs in relaxed mode while any capture lasts, so CUDA neither refuses nor invalidates where CLR does not.
With no capture each check reads one counter. The checks:

- `CHECK_STREAM_CAPTURE_SUPPORTED` (by the caller's mode: thread-local, its own captures; global, its own or else
  every global one; relaxed, none; invalidated, `hipErrorStreamCaptureUnsupported`): `hipMalloc`, `hipMallocPitch`,
  `hipMemAllocPitch`, `hipMalloc3D`, `hipFree`, `hipHostMalloc`, `hipMallocHost`, `hipMemAllocHost`,
  `hipHostAlloc`, `hipHostFree`, `hipFreeHost`, `hipHostRegister`, `hipHostUnregister`, the array functions
  (`hipArrayCreate`, `hipArray3DCreate`, `hipMallocArray`, `hipMalloc3DArray`, `hipFreeArray`, `hipArrayDestroy`,
  `hipArrayGetInfo`, `hipArrayGetDescriptor`, `hipArray3DGetDescriptor`), the mipmapped ones
  (`hipMipmappedArrayCreate`, `hipMallocMipmappedArray`, `hipMipmappedArrayDestroy`, `hipFreeMipmappedArray`,
  `hipGetMipmappedArrayLevel`), `hipMemPrefetchAsync` (and `_v2`), `hipModuleUnload`; and first in
  `hipMallocManaged` and `hipMemAdvise` (and `_v2`).
- `!tls.capture_streams_.empty() || !g_captureStreams.empty()` (whatever the caller's mode,
  `hipErrorStreamCaptureUnsupported`, nothing invalidated), after the arguments: `hipMallocManaged` (whose flags are
  exactly `hipMemAttachGlobal` or `hipMemAttachHost` and size not 0, else `hipErrorInvalidValue`), `hipMemAdvise`
  (and `_v2`), `hipDeviceSetCacheConfig`, `hipDeviceSetSharedMemConfig`, `hipDeviceSetMemPool`, `hipMemPoolCreate`,
  `hipMemPoolDestroy`, `hipDestroySurfaceObject`.
- `CHECK_SUPPORTED_DURING_CAPTURE` (any capture: all invalidated, `hipErrorStreamCaptureUnsupported`):
  `hipDeviceSynchronize`.
- `CHECK_STREAM_CAPTURING` (any capture: all invalidated, `hipErrorStreamCaptureImplicit`): the synchronous copies
  and fills (`hipMemcpy`, `hipMemcpyHtoD` / `DtoH` / `DtoD`, `hipMemcpyPeer`, `hipMemcpyToSymbol`,
  `hipMemcpyFromSymbol`, `hipMemcpyParam2D`, `hipMemcpy2D`, the array copies, `hipMemcpy3D`, `hipDrvMemcpy3D`,
  `hipMemset`, `hipMemsetD8` / `D16` / `D32`, `hipMemset2D`, `hipMemsetD2D8` / `16` / `32`, `hipMemset3D`, and
  their `_spt` forms), and `hipStreamAddCallback` on the null stream while a blocking stream captures.
- `StreamCaptureOngoing` (`hipErrorStreamCaptureUnsupported`) in `hipStreamSynchronize`, `hipStreamQuery`,
  `hipMemcpyWithStream` and `hipStreamSetAttribute`: a capturing stream's capture invalidated, an invalidated one
  refused; another stream checked by the caller's mode (relaxed, none; global, every global capture invalidated if
  any; then its own); the null stream not at all. `hipEventSynchronize` and `hipEventQuery` check an event the same
  way (`checkEventCaptureRestrictions`), and refuse one recorded in a capture that lasts with
  `hipErrorCapturedEvent`, invalidating it; `hipStreamAddCallback` on a capturing stream invalidates it.

`hipStreamBeginCaptureToGraph` refuses edge data with `hipErrorNotSupported` before any other check, as CLR's, and
beginning a capture on a stream in capture is `hipErrorIllegalState` with the capture untouched (CUDA's
beginning, with the query of the stream's flags before it, invalidates it). A capture is forgotten when CUDA's ends (`hipStreamEndCapture`, invalidated or not) or its stream is destroyed.
Deliberate deviation: a capture whose stream another thread destroys is forgotten for its own thread too; CLR
forgets it only for the destroying thread, so the thread that began it is refused these functions from then on.
Differences that remain: CLR invalidates a capture's origin stream only, CUDA the whole capture (streams joined to
it by an event wait too); CUDA refuses its legacy stream while a blocking stream captures (and invalidates that
capture), where CLR synchronizes, queries and copies on the null stream (`hipStreamSynchronize`, `hipStreamQuery`,
`hipMemcpyWithStream` and the other null-stream functions) and lets the capture go on; CUDA counts some functions
CLR does not check as unsafe during a capture (`hipStreamGetFlags` of a capturing stream in global mode
invalidates its capture and the global ones).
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
| compute units (reported with `ZLOCM_ARCH` set) | 256 | unknown (reported as 256) |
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
reported architecture (`extract_for`: in a compressed bundle, of any of LLVM's versions and either zlib or zstd, it
decompresses as a stream and keeps only that architecture's entries) and reads its kernels: the 64-byte kernel descriptor, the msgpack metadata
(`NT_AMDGPU_METADATA`: arguments, hidden arguments, sizes) and the code.

### 2. Loading the code object

On the program's first use on a device, its `PT_LOAD` segments are copied to device memory and its relocations
applied as ROCr's loader applies them (`Program::device_image`): `R_AMDGPU_RELATIVE64`, and `ABS64`, `ABS32`,
`ABS32_LO` and `ABS32_HI` to its own symbols; another type, or a symbol it does not define, fails the load with
`hipErrorNoBinaryForGpu`, as AMD's runtime fails the program's build. Constant data, jump tables and `__device__`
variables (`__hipRegisterVar`, `hipModuleGetGlobal`, `hipMemcpyToSymbol`) live there, and `s_getpc_b64` returns
addresses in it. Where it is loaded is a launch parameter (`codebase`), not a constant in the PTX, so the PTX of a
kernel is the same in every process and its compiled form can be cached.

### 3. Decoding

`zlocm-isa` decodes both architectures into one instruction type (`crates/zlocm-isa/src/inst.rs`):

- gfx950 (`gfx9.rs`): SOP*, SMEM, VOP1/2/3/3P/C with DPP and SDWA, FLAT / GLOBAL / SCRATCH, DS, MUBUF / MTBUF,
  and the 16-byte scaled MFMA;
- gfx1250 (`gfx12.rs`): the same plus VOPD / VOPD3 dual issue, DPP8, 64-bit literals, VBUFFER and the tensor data
  mover (`tensor_load_to_lds`, `tensor_store_from_lds`).

The opcode tables are generated by disassembling every opcode with the image's own `llvm-mc` (`cargo xtask gen-isa`).
gfx1250 mnemonics are renamed to their gfx950 equivalents where one exists (`crates/zlocm-ptx/src/gfx12.rs`), so
most of the translation is shared.

Every opcode of both architectures translates, and so does every form its encoding reaches: VOP3 modifiers (abs,
neg, clamp, omod, op_sel, integer clamp), SDWA, DPP16 and DPP8, literal, inline-constant and `null` operands, memory
flags and offsets. The same run of `cargo xtask gen-isa` writes `tests/data/<arch>/opcodes.txt` (one instruction of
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
  the kernel did not compute there goes to one of the addresses it may hold (return addresses, every
  `s_getpc`-relative address in the kernel and every code address the image's relocations write into memory, a
  table of jump targets), compared in turn; any other address traps (the hardware would run whatever bytes are
  there, which no compiler emits a jump to);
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
- VOP3 abs and neg of a float source act on its sign bit (bit 15 of a 16-bit one), NaNs included.
- Transcendentals (`crates/zlocm-ptx/src/trans.rs`): `v_rcp`, `v_rsq`, `v_sqrt`, `v_exp`, `v_log`, `v_sin`, `v_cos`
  of every type give the exact function rounded once to nearest (f32 `rcp` / `sqrt` by PTX's correctly rounded
  instructions, the rest from an f64 evaluation rounded to odd first), with the ISA's flushing (f32 denormal inputs
  of `rcp`, `rsq`, `sqrt`, `log` and results of `rcp` and `exp`), its sine and cosine of turns reduced exactly
  (`V_SIN_F32(-MaxFloat)` = 0, `V_COS_F32(0.25)` = 0) and its NaNs (an invalid operation gives the negative default
  NaN, a NaN input comes back quieted). AMD documents only their accuracy (1 ulp for f32, 0.51 for f16, 2^29 ulp
  for f64): the bits agree with the hardware's wherever its approximation rounds correctly; its tables are not
  published. The division steps follow the ISA's pseudocode: `v_div_scale` scales by 2^±64 (2^±128) and sets VCC,
  `v_div_fmas` scales back with one rounding, `v_div_fixup` keeps the quotient's magnitude or gives the special
  value; hipcc's division sequence gives the correctly rounded quotient through them (tests/integration/hip_trans.rs).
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
  an aligned dwordx2 / x4 is one vector access. Accesses with sc0 / sc1 are acquire (loads) or release (stores), at
  system scope with both (LLVM's memory model for gfx942 / gfx950), else at GPU scope; an atomic with sc1 is
  PTX's `.sys`, else `.gpu`; nt, a cache hint, changes nothing. Cache write-back and invalidation are fences. f64 atomic min / max are compare-and-swap loops. As on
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
  time and the instruction is made in each form that differs, the one MODE names running. What PTX has no
  modifier for is made by hand (`scalar::emulate`): denormals flushed on input only or output only, f64 denormals
  flushed, f16 arithmetic rounded up, down or toward zero (truncated from its exact value). Matrix and dot products,
  small-float and bf16 conversions and the transcendentals ignore MODE. Float minimum, maximum and median follow
  the ISA's pseudocode (`minmax.rs`: MODE.IEEE quiets a signaling NaN, -0 below +0), clamp keeps a NaN under
  DX10_CLAMP clear, OMOD is ignored under IEEE or with output denormals kept. On gfx950 `s_getreg_b32` reads
  HW_ID and XCC_ID from the warp and SM numbers (the SM's XCC its number modulo 8), STATUS from the wave's SCC,
  EXEC, VCC and workgroup size (TRAP_EN set: s_trap aborts the dispatch as ROCm's handler does), MODE and TRAPSTS
  as written, and 0 for the rest (the runtime's queue, pipe and VMID fields, allocation and performance
  registers). gfx1250 reads MODE and EXCP_FLAG_USER, 0 for the others (no gfx1250 register layout is public). FP16_OVFL clamps f16 and FP8 results and MFMA f32 results that
  overflowed and saturates MFMA i32 sums. A gfx950 kernel that enables float exceptions
  or reads TRAPSTS has its float arithmetic checked (`scalar::exceptions`; transcendentals, division steps,
  minimum / maximum / median and compares by `excp.rs` from sources and result): TRAPSTS.EXCP per lane, the wave's
  read by `redux.sync`, a trap where MODE.EXCP_EN enables. MODE's DEBUG is kept for
  `s_getreg` but change nothing translated; a write to a read-only or privileged register changes nothing, as on
  the hardware.
  Between `s_set_gpr_idx_on` and `s_set_gpr_idx_off`, a `v_mov_b32` writing a VGPR indexed by M0 writes each VGPR
  the kernel allocates whose index matches, and one reading an indexed VGPR selects among them; any other VALU
  instruction has its indexed sources gathered into spare registers the same way, runs on those, and its result
  is scattered to the VGPR the index names. `s_setvskip` sets VSKIP, during which vector instructions are skipped (it is
  ANDed out of EXEC). `ds_swizzle_b32` is a shuffle in its quad-permute or bitmask (and, or, xor within 32 lanes) form.
  `s_trap` prints the wave's state and traps, except `s_trap 3` (`llvm.debugtrap`), which ROCm's trap handler
  returns from at once with no debugger attached (LLVM AMDGPUUsage). `s_sethalt 1` and `s_sendmsghalt` trap too: a halted wave waits for a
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
- **Cut in pieces.** A function or kernel defaults to 16,000 lines per piece, or 2,048 when its translated body
  exceeds 4 MiB. `ZLOCM_RUN_LINES` overrides the size. In `crates/zlocm-ptx/src/split.rs`, each region becomes a
  function called with the state it uses and EXEC. It returns the exit to its caller, which takes the branch. A region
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
`hipExtModuleLaunchKernel`'s global sizes need not be multiples of the workgroup's: the last workgroup of a
dimension is partial, with the remainder as its size (`hidden_remainder_*`, the packet), as on AMD; a kernel compiled
with uniform workgroups (`uniform_work_group_size`) refuses such a launch with `hipErrorInvalidValue`, as CLR does.
`hipExtAnyOrderLaunch` keeps the stream's order (CUDA has no unordered launch), a stronger ordering than it allows.

The hidden arguments AMD's device library reads are filled as CLR fills them (`kernel.rs`, `write_hidden`): the
hostcall buffer, the heap of device `malloc` (`hidden_heap_v1`, starting at `hipLimitMallocHeapSize`: 8 MiB unless
`hipDeviceSetLimit` sets it, as CLR's `HIP_INITIAL_DM_SIZE`) and the multi-grid sync argument. The hostcall buffer is
ockl's (`crates/zlocm-hip/src/hostcall.rs`): the GPU reaches the packets at system scope in mapped host memory
on devices with native host atomics or host-preferred managed memory on other devices. A listener thread serves
each device's packets as CLR's `hostcall.cpp` does: `printf` (the format and arguments ockl sends, printed with the C library's
`printf`), `malloc` and `free` of the device heap, and function calls. Device memory for the heap's large blocks
comes from VMM memory (2 MiB slabs and a per-device arena mapped before the first allocation request). The asking wave spins
while it is served, so the listener makes no CUDA call that can wait for running kernels (a stream synchronization
after `cuMemAllocAsync` could, and deadlocked one run in twenty). `s_memtime` counts at the 1 GHz CLR reports as
`clockInstructionRate` (the SM clock scaled by a module constant set at load), `s_memrealtime` at 100 MHz.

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
no decoded instruction reaches. An encoding the decoder does not know is translated as `v_illegal` (the hardware's illegal
instruction exception), so a kernel fails only if it reaches it. At run time a computed jump, a call, an `s_add_pc_i64` by a register, a fork, a join
or an `s_rfe` to an address outside those the kernel may go to traps (a jump in a kernel that computes no address
always does), as do `s_trap` (but `s_trap 3`), `v_illegal`, `s_sethalt 1`, `s_sendmsghalt`, `s_code_end` and a
signal of a named barrier whose expected count is 0 (a hang on the hardware). Neither architecture has image (MIMG) instructions.

Correctness is checked against hipcc-compiled feature kernels with CPU-computed results, and against torch's CPU
results. There is no intermediate representation: each instruction becomes PTX directly.

## Math libraries

ZLUDA does not translate cuBLAS's kernels; it replaces cuBLAS with a library forwarding to rocBLAS. zlocm does the same
in reverse, which removes the hardest kernels to translate (hand-written MFMA assembly) and runs matrix multiplication
at the native library's speed. Done: `libhipblaslt` to cuBLASLt, `libhipblas` and `librocblas` to cuBLAS, `librccl` to
NCCL, `librocsolver` to cuSOLVER (with `libhipsolver` AMD's on it), `librocsparse` to cuSPARSE (and `libhipsparse` on
it), `libhipsparselt` to cuSPARSELt, `libMIOpen` to cuDNN, rocFFT / hipFFT / hipFFTW to cuFFT and AMD SMI / ROCm SMI to NVML;
`libhiprtc` compiles with the image's comgr as AMD's does. rocRAND / hipRAND are
zlocm's own libraries running rocRAND's engines compiled for CUDA, and its host code on the CPU for host generators.
`libhsa-runtime64` (below) runs on zlocm's HIP itself.

### Devices and contexts of the math libraries

zlocm's HIP makes the current device's context current lazily (`hipSetDevice` only records the device), so when a math
library is called the current CUDA context may be another device's, or none. Every entry point of the libraries above
but RCCL and hipBLAS runs in `zlocm_kernels::device::entry` (`crates/zlocm-kernels/src/device.rs`): it asks HIP's
current device of the process's libamdhip64 (`hipGetDevice`; without one, the current context's device, else 0), pushes
that device's primary context for the call, and pops what it pushed when the call returns. Calls into ROCm libraries
temporarily restore the caller's context and restore it again if HIP binds a device during the call. A handle keeps
the context it was made in, as ROCm's handles keep their device,
and a call on it switches there (`device::bind`, popped with the rest): MIOpen's, rocBLAS's and rocSPARSE's handles hold
it (and hipSOLVER's, which are rocBLAS's, and hipSPARSE's, which are rocSPARSE's); hipSPARSELt's handles are NVIDIA's,
so that library records each handle's context by address (`device::Owners`) and its entry points with a first argument
`handle` switch to it (`entry::call_on`). A rocRAND generator keeps the context its state was made in, a rocFFT / hipFFT
plan its device. rocSOLVER calls on a rocBLAS handle, which it reaches only through rocBLAS's API, in the context of the
handle's stream (else of its workspace). The NVIDIA handles libraries keep for themselves (rocSOLVER's cuSOLVER and
cuBLAS handles) are kept per context. zlocm-kernels loads its modules in relaxed stream capture mode, so a kernel's
first use while a stream is captured neither fails nor invalidates the capture.

### RCCL

RCCL is NCCL ported to HIP, with NCCL's API, values and structures (`ncclConfig_t` of RCCL 2.27 is NCCL 2.27's, which
later NCCLs read by its `size` and `version`). Under zlocm a HIP stream is a CUDA stream and a HIP device the CUDA
device of the same number in its primary context, so `crates/zlocm-rccl` passes nearly every call to NCCL as it came
(`forward!`), mapping NCCL's later results to RCCL's (`ncclTimeout` to `ncclRemoteError`, as RCCL reports a peer that
does not answer; anything else to `ncclInternalError`). What programs read of the library is RCCL 2.27.7's:
`ncclGetVersion` (22707) and `ncclGetErrorString`'s texts; windows register nothing (`ncclCommWindowRegister` gives a
null window, as RCCL does on ROCm, where it does not use the virtual memory API), and NCCL gets RCCL's default for that
(`NCCL_CUMEM_ENABLE=0`, unless set); `RCCL_*` settings, which choose RCCL's own algorithms, transports and diagnostics,
are reported once as having no effect, but for those NCCL has an equivalent of, which set it (unless the program did):
`RCCL_LL128_FORCE_ENABLE` names LL128 in `NCCL_PROTO`, and `RCCL_LOG_ROCTX` (RCCL's profiler ranges, off by default)
is `NCCL_NVTX_DISABLE`'s inverse. `ncclCommInitRankScalable` falls back to `ncclCommInitRankConfig` with the
first identifier on NCCLs before 2.23; `ncclResetDebugInit` is NCCL's. All-to-all, all-to-all-v, gather and scatter
are grouped sends and receives, as RCCL's are (its pivot all-to-all is off by default; a failed send returns at once,
leaving the group open, as RCCL's `NCCLCHECK` inside its group does). RCCL's own calls answer as its release build
does: `ncclAllReduceWithBias` is NCCL's all-reduce followed by a PTX kernel combining the result with the bias by the
operation on the same stream (`bias.rs`: an average or pre-multiplied sum adds it after the division or the scaling,
as RCCL's store does; inside a group, once the outermost `ncclGroupEnd` has enqueued the collectives; on a nonblocking
communicator, once the program's `ncclCommGetAsyncError` finds them enqueued, so no call waits). A null bias is
`ncclInvalidArgument`; a communicator of one rank runs RCCL's one-rank collective, a copy without the bias; a device
whose `gcnArchName` is not gfx942 or gfx950 is `ncclInvalidUsage`, RCCL having the kernels for those only, found where
RCCL prepares a group's tasks: at once alone, at the end of the caller's group inside one, whose operations are then
discarded (NCCL's group is made to fail by a send to no rank, and its end answers RCCL's error).

fp8 reductions (all-reduce, reduce, reduce-scatter, and the all-reduce with bias), which NCCL refuses below sm_90, are
zlocm's (`fp8.rs`): each rank's bytes move with NCCL as 8-bit integers (an all-gather, a gather to the root, an
all-to-all) into scratch memory the communicator keeps per stream (reused from the start once nothing placed in it
can still be waiting, so steady use allocates nothing), and a PTX kernel reduces the ranks' slices in rank order on the
stream, after the move as a bias is. The arithmetic is RCCL's on gfx950: sums in half precision converted back
without saturation (`hadd`), products, minima and maxima in single precision saturated (`rccl_float8(float)`), an
average or pre-multiplied sum scaling each rank's value first by an fp8 scalar (the average's `rccl_float8(1.0 /
nRanks)`); a pre-multiplied sum for fp8 is made in NCCL for 8-bit integers, zlocm keeping its scalar. Where NCCL lacks
them (before 2.27 / 2.22), `ncclCommShrink` is made of NCCL's calls. It sorts the list in place and checks
that each excluded rank belongs to the communicator, appears once and differs from the caller. The first
remaining rank sends its unique id to the others over the parent, and
each joins a new communicator; `ncclGroupSimulateEnd` closes a level, and at the outermost checks the record and
discards the group as above, the estimate left as the program set it. MSCCL's
`mscclLoadAlgo`, `mscclRunAlgo` and `mscclUnloadAlgo`, deprecated in RCCL 2.27, do nothing and succeed; and
`rcclGetAlgoInfo` returns `ncclInvalidUsage`, as RCCL built without `RCCL_EXPOSE_STATIC` does. Translating RCCL's
kernels instead works but is no use: its six generic kernels are 5,445 functions, 9.8 GB of PTX, hours of ptxas. NCCL
is loaded at first use from `ZLOCM_NCCL`, the `nvidia-nccl` wheel beside torch, or the loader's path.

### hipBLAS and hipBLASLt

`crates/zlocm-blas` builds `libhipblas.so.3` and `libhipblaslt.so.1` the way `zlocm-hip` builds libamdhip64:

- **Generated entry points.** `zlocm-bindgen` generates `crates/zlocm-blas-sys/src/blas.rs` from both libraries'
  C headers in one run, since they share their types. `cargo xtask bindgen` also writes the export lists:
  - `exports-hipblas.txt`: the real libhipblas's 1191 functions.
  - `exports-hipblaslt.txt`: the functions of hipBLASLt's own API the real libhipblaslt exports, which are 41 C
    functions and 179 `hipblaslt_ext` C++ functions. It leaves out the standard-library and rocRoller template
    instances the real library also exports; importers get those from libstdc++.
- **Implemented.** `blas_entry_points!` defines each library's C functions, calling the `hipblas` or `hipblaslt`
  module, and would stub an export not implemented, logging itself and returning `HIPBLAS_STATUS_NOT_SUPPORTED`; none
  is left. hipBLASLt's 220 symbols are every symbol of the real library
  that any library in the image imports (torch, rocBLAS, MIOpen), so loading succeeds under `RTLD_NOW`.
- **Linking.** zlocm-so links the one crate twice, each library exporting only its own
  list. The real libraries have no symbol versions.
- **Loading NVIDIA's libraries.** At run time cuBLAS and cuBLASLt are loaded from `ZLOCM_CUBLAS` and `ZLOCM_CUBLASLT`,
  else CUDA 13's then 12's, each by name from the loader path, then from `/usr/local/cuda/lib64`. zlocm-run mounts
  the host's copies side by side under their sonames: libcublas finds libcublasLt beside itself, and both need nothing
  but libc and the driver.

hipBLAS is AMD's: ROCm 7.2.4's `hipblas.cpp` on zlocm's rocBLAS and rocSOLVER, so that its semantics are theirs.

- **hipBLAS on rocBLAS.** A hipBLAS handle is a rocBLAS handle. `crates/zlocm-blas/build.rs` pairs each export with
  the rocBLAS function of its name and the same parameters (1116 of 1191), converting the enumerations as hipBLAS's
  `hipblasConvert*` do (`HIPBLAS_STATUS_INVALID_ENUM` for an unknown value, `NOT_SUPPORTED` for a math mode rocBLAS
  lacks), and retries triangular solves and inversions with the device memory rocBLAS asks for, as
  `HIPBLAS_DEMAND_ALLOC`. `hipblas.rs` writes the rest as `hipblas.cpp` does: handle and status functions, the 32-bit
  strided GEMMs (strides of `INT_MAX` or more refused), the `GemmEx` family (hipBLAS's type combinations only, one
  algorithm, the flags rocBLAS takes) and the LAPACK-style functions on rocSOLVER (`getrf` or `getrf_npvt`,
  `geqrf_ptr_batched`, `getri_outofplace`, host `info` checks). librocblas.so.5 and librocsolver.so.0 are found in
  the process (`RTLD_NOLOAD`, then the global scope) or loaded by soname, as the real library's `DT_NEEDED` entries
  load them.
- **hipBLASLt on cuBLASLt.** cuBLASLt's handles, descriptors, layouts and preferences are hipBLASLt's; streams and
  device pointers are CUDA's.
- **zlocm's GEMM kernel** (`kernels/gemm.cu`, `own.rs`) computes what cuBLASLt cannot, with hipBLASLt's epilogue
  (`epilogue_func` of its clients) and TensileLite's activations: the `_EXT` epilogues (Swish, clamp, sigmoid, with
  bias and aux; sigmoid writes E, as rocBLASLt's `is_e_enabled` says), `EPILOGUE_ACT_ARG0/1_EXT`,
  `COMPUTE_INPUT_TYPE_A/B_EXT`, outer-vector and VEC32_UE8M0 (MX) scales of A and B (the MX scales laid out as
  hipBLASLt's `mxDataGen` lays them: blocks of 32 along K, stored as the data are), the alpha vector (hipblaslt_ext's,
  and hipBLASLt's for any pointer mode but host: rocBLASLt takes alpha as a device vector of M and beta from the
  host then), the gradient epilogues (DGELU, DGELU_BGRAD, BGRADA, BGRADB: the bias gradient is a second kernel, the
  sums of A's rows, B's columns or D's rows), 64-bit float and int8 products, products cuBLASLt has no algorithm for
  on the GPU, and grouped products whose `UserArguments` are in device memory, which it reads there. The `_EXT`
  attributes, epilogue and pointer mode are kept beside the cuBLASLt descriptor (by its address); its products run
  on the kernel, which is one algorithm (index `INT_MAX`). Products of 16-bit floats (and 8-bit ones, exact in
  them) run on tensor cores with `mma.sync`: aligned 16-bit data on a fast path (128 x 256 tiles, four cp.async
  stages, ldmatrix over XOR-swizzled shared memory; about half cuBLASLt's speed at 4096^3 on an RTX A6000), the
  rest through registers; Hopper's `wgmma` would need an `sm_90a` build, which the fat binary has not. The module
  is loaded at `hipblasLtCreate`, so no product waits for it.
- **Checks** made as rocBLASLt makes them, whichever library runs the product: a bias for a bias epilogue and E for
  an E one (`INVALID_VALUE`), E's leading dimension and batch stride (by default M, and the leading dimension times
  N: neither set is too small), A's and B's scale formats alike once both are set; scale modes VEC16_UE4M3,
  VEC128_32F and BLK128x128_32F are invalid values; alpha and beta are 32-bit or 64-bit floats or 32-bit integers
  (`hipblasLtMatmulDescCreate`); preferences keep any search mode, and null data, a size of 0 or another attribute
  is an invalid value.
- **hipblaslt_ext** (`ext.rs`): the C++ classes under their Itanium names. The value classes hold one pointer to
  a Rust box; `GemmInstance` keeps the header's layout, since callers inline its destructor: `m_data` is a
  `std::shared_ptr` whose control block, built with libstdc++'s layout, frees the instance's problems. A problem's
  descriptors are built when it is set; `GroupedGemm::run(deviceUserArgs)` is one launch of the kernel.
- **hipblaslt_internal_ostream** and `hipblaslt_abort` are AMD's C++ (`csrc/hipblaslt_ostream.cpp`), built without
  optimization so that every inline member and template instance the real library exports is emitted.
- **Extension operations** (`ops.rs`): softmax, layer normalization and absolute maximum are PTX kernels written
  there, loaded into each context on first use.
- **Converted** (`convert.rs`): compute types, statuses, and the numbering of the descriptor, layout and
  matrix-transform attributes. Data types, epilogues, pointer modes, orders, scale modes and preference attributes
  have the same values.
- **Refused** with `HIPBLAS_STATUS_NOT_SUPPORTED`: AMD's FNUZ 8-bit data and compute types and its tiled `COL16`
  orders. A type or attribute hipBLASLt does not know either is `HIPBLAS_STATUS_INVALID_VALUE`, as ROCm's hipBLASLt
  answers it.
- **ROCm's hipBLASLt beside each handle** (`real.rs`). ROCm 7.2.4's own libhipblaslt (MIT) is part of zlocm, as
  librocfft is: the build (`zlocm_cli::rocm_blas`, for zlocm-run and zlocm-install) takes it from ROCm's hipBLASLt
  package (`ZLOCM_HIPBLASLT_DEB`, else downloaded once from repo.radeon.com into zlocm's cache, checked against
  pinned SHA-256 sums) with gfx950's TensileLite library files and their lazy-loading map
  (`hipblaslt/library/*gfx950*`, `TensileLiteLibrary_lazy_Mapping.dat`) and its own dependencies (librocroller,
  libroctx64, libamd_comgr), into `target/zlocm/rocm` as `libhipblaslt.rocm` (its soname patched so that it never
  stands in for zlocm's `libhipblaslt.so.1`). zlocm-run mounts the directory at /zlocm/rocm (`ZLOCM_HIPBLASLT`). It
  is opened with `RTLD_DEEPBIND` (`zlocm_entry::open_rocm`), its dependencies first from its directory or beside
  zlocm's libraries, libamdhip64 among them, so that its HIP calls reach zlocm's and never a host's ROCm. Every
  zlocm handle, descriptor, layout and preference has a twin there, made, set, copied and destroyed with it
  (`real::{handle, desc_*, layout_*, pref_*}`, kept by address; cuBLASLt gives every creation in a context the
  same handle, so its real one lasts until the last `hipblasLtDestroy`), and every answer about algorithms is that
  library's on gfx950 (`ZLOCM_ARCH` unset or gfx950): `hipblasLtMatmulAlgoGetHeuristic` (indices, workspace sizes,
  order), `hipblaslt_ext::getAllAlgos`, `getAlgosFromIndex`, `getIndexFromAlgo` (the index in the algorithm's
  first 4 bytes), `matmulIsAlgoSupported`, `matmulIsTuned`, `getSolutionNameFromAlgo` and `getKernelNameFromAlgo`,
  and `GemmInstance`'s `algoGetHeuristic`, `isAlgoSupported` (with `GemmTuning`) and the workspace its
  `initialize` asks for, for `Gemm` and `GroupedGemm` alike (`RealInstance`, built from the same problems).
  zlocm's answers are the real library's, an index meaning the same TensileLite solution as on an MI355X. Without
  the library on gfx950 these answer `HIPBLAS_STATUS_NOT_INITIALIZED`; for gfx1250, whose library ROCm 7.2.4 does
  not ship, zlocm keeps its own algorithms (`algo.rs`): a mixed-radix number of the cuBLASLt configuration's static
  fields in the index, the runtime fields in the spare bytes, `GemmTuning`'s split-K and workgroup mapping as
  cuBLASLt's split-K and CTA swizzling.
- **Running a product.** By default cuBLASLt (or zlocm's kernel) computes it whatever TensileLite solution the
  algorithm names: the solution is checked against the problem first (`isSolutionSupported`: one that does not
  support it, or wants more workspace than given, is `HIPBLAS_STATUS_INVALID_VALUE`), then cuBLASLt picks its own
  algorithm. TensileLite's tile order, split-K and stream-K partial sums are not reproduced, so results agree with
  gfx950's to rounding. `ZLOCM_TENSILE=1` (exact mode) runs the product in the real library instead
  (`hipblasLtMatmul`, `GemmInstance::run`, `GroupedGemm::run`): AMD's kernel object, translated by zlocm's HIP,
  bit for bit as on gfx950. zlocm's kernel's index (`INT_MAX`) runs zlocm's kernel in either mode.
- **AMD's bugs, handled.** hipBLASLt 7.2.4 dereferences a null solution for an algorithm with a negative index
  (`isSolutionSupported`, reached from `matmulIsAlgoSupported`, `hipblasLtMatmul` and the instances' checks);
  zlocm answers `HIPBLAS_STATUS_INVALID_VALUE` without calling it. TensileLite's analytical ranking
  (`PredictionLibrary.hpp`) casts rocisa's data type to origami's, whose enumeration has an `Int4` rocisa's lacks,
  so every type from `Int64` on is one off: OCP Float8 becomes `BFloat8Float8_fnuz`, which gfx950's latency table
  lacks ("Latency not found ... Returning latency value of 32" on stderr), and the 8-bit tiles are ranked as if
  slow. That changes only which correct solution is ranked first; zlocm keeps AMD's ranking (and the warning), so
  that its indices stay those of a real MI355X.
- **Benchmark values** (`perf.rs`). With `HIPBLASLT_BENCH_PERF` or `HIPBLASLT_BENCH_PERF_ALL` set, each
  `hipblasLtMatmul` records TensileLite's granularities and static performance model of its problem, for the macro
  tile and split-K of the cuBLASLt algorithm that runs it and the compute units HIP reports, the wave granularity
  with gfx950's wavefront and SIMDs and a workgroup of 256 (cuBLASLt does not say its block's); the
  `hipblasltGet*` getters read them (zero until then, as hipBLASLt's).

### rocFFT, hipFFT and hipFFTW

`crates/zlocm-fft` builds `librocfft.so.0`, `libhipfft.so.0` and `libhipfftw.so` (29, 50 and 52 C functions,
`exports-*.txt` from `cargo xtask bindgen`) from one crate over cuFFT (`libcufft.so.12`). It keeps ROCm's
layering: hipFFT and hipFFTW are ports of AMD's sources (`hipfft.cpp`, `hipfftw.cpp`) onto rocFFT's model of a
transform, and only that model (`transform.rs`) talks to cuFFT.

- **rocFFT's model.** A plan holds a placement, transform type, precision, up to three lengths and a batch, and a
  description: array types, offsets, strides and distances, or fields of bricks, and a scale factor. Defaults,
  array-type checks, dimension sorting and field validation are ported from rocFFT's `plan.cpp`.
- **ROCm's rocFFT beside each plan** (`real.rs`). ROCm 7.2.4's own librocfft (MIT) is part of zlocm: the build
  (`zlocm_cli::rocm_rocfft`, for zlocm-run and zlocm-install) takes it with its kernel cache from ROCm's rocFFT
  package, downloaded once from repo.radeon.com (or `ZLOCM_ROCFFT_DEB`) into zlocm's cache and checked against pinned
  SHA-256 sums, into `target/zlocm/rocm`, and fails, saying how to get it, when it cannot. zlocm-run mounts that
  directory at /zlocm/rocm (`ZLOCM_ROCFFT`); zlocm-install's links lead to zlocm's build, beside which it is found.
  zlocm-fft makes no plan without it (a program loading zlocm's library some other way): `rocfft_setup` returns
  `rocfft_status_failure` and so does every plan creation, saying once on stderr that ROCm's librocfft is missing
  and that `ZLOCM_ROCFFT` names it. hipFFT, which does not read its `rocfft_setup`'s status, then answers its plan
  functions as AMD's does when no rocFFT plan was made (`HIPFFT_PARSE_ERROR`, hipfft.cpp:819-820), and hipFFTW gives
  a null plan. It is opened with `RTLD_DEEPBIND` so that its HIP calls reach zlocm's
  libamdhip64, set up and cleaned up with zlocm's, and each zlocm plan makes ROCm's plan of the same description
  first: ROCm's answer (a refusal included) is the plan's. Its kernels are AMD code from its kernel cache
  (the package's `rocfft_kernel_cache.db`, `ROCFFT_RTC_SYS_CACHE_PATH`), which zlocm translates, so they compute
  as on gfx950, bit for bit. A plan runs on ROCm's when cuFFT cannot run it as rocFFT computes: half precision (cuFFT
  has no half-precision arithmetic of rocFFT's factorizations, nor lengths other than powers of two), and layouts
  cuFFT cannot address (planar data, strides that are not multiples, fields other than those of a
  multi-device plan, which zlocm gathers and scatters around ROCm's plan of the transform without them, below), with
  no gather or scatter pass; any execution with callbacks; the rest stays on cuFFT. The work buffer size is ROCm's for every plan (a cuFFT plan's
  own work area is then allocated with the plan). Calls into it run outside the contexts zlocm's entry pushed
  (`zlocm_kernels::device::outside`), as a program's own calls would.
- **On cuFFT.** A plan whose two sides cuFFT can address runs as one `cufftXtExec` on the user's buffers. That means
  interleaved data, no fields, and each stride a multiple of the previous one and at least its length. A scale
  other than 1 adds a pass over the output, which multiplies in the transform's precision (rocFFT's `StoreOps`:
  `float(scale) * float(x)` in single precision; `strided_copy`, `cu/fft.cu`). The plan's own cuFFT work area is
  allocated with it. Any other plan runs on ROCm's. cuFFT plans are made with
  `cufftXtMakePlanMany`, auto-allocation off, and shared by all plans of the same shape on a device. Each execution
  sets the stream and work area under the cuFFT plan's lock.
- **Devices.** A plan belongs to HIP's current device (`hipGetDevice`, from the loaded libamdhip64) and runs in that
  device's primary context.
- **Multi-device plans** (`multi.rs`). Where rocFFT builds its optimized multi-device plan
  (`BuildOptMultiDevicePlan`, plan.cpp:2629-2925: a complex transform out of place, fields on both sides, a dimension
  whole in every input brick and another whole in every output brick but split in the input), zlocm builds the same
  graph: each input brick's whole dimensions transformed on the brick's device (`C2CField`), a transpose to bricks
  with the next dimensions whole (`MakeFieldDimContiguous`), each brick intersection packed, sent and unpacked
  (`GlobalTransposeP2P`), the last dimensions transformed on the output bricks' devices. A transform runs as cuFFT
  plans made on its device, batched over its longest other dimension. Temporary buffers are leased from a pool as
  rocFFT's `TempBufferLease` and allocated with the plan, as are per-device streams, events and cuFFT work areas, so
  the work buffer size is 0. Items wait for their antecedents through events; the user's stream waits for all, and
  the execution returns once they complete, as rocFFT's `Execute` waits on its item events (not while the stream is
  captured). Other plans with fields, and executions with callbacks, run on ROCm's plan.
- **Work buffers.** The sizes are ROCm's plan's. A smaller one given is `rocfft_status_invalid_work_buffer`; an
  execution on ROCm's plan without one allocates it as rocFFT's `ExecuteAsync` does (transform.cpp:480-501), and one
  on cuFFT uses the plan's own work area. hipFFT allocates the plan's work area unless auto-allocation is off.
- **hipFFT.** A handle holds a rocFFT plan per placement and direction its type has, picked at execution by whether
  input and output are the same buffer, as AMD's hipFFT does. `hipfftXtSetGPUs` splits the data into bricks along
  the batch (else the slowest dimension), which `hipfftXtMalloc`, `hipfftXtMemcpy` and `hipfftXtExecDescriptor*`
  address; several entries for one device are allowed. `hipfftGetVersion` is rocFFT 1.0.36's `10036`.
- **hipFFTW.** FFTW's interface as AMD's hipFFTW gives it, also on cuFFT, not on cuFFTW. Its soname is unversioned.
  - Host data, pageable or page-locked, is staged through device buffers the plan owns. Device and managed data
    are used in place. The pointer kinds come from `cuPointerGetAttributes`.
  - An execution returns once it is complete whenever host memory is involved (hipFFTW waits only for host-visible
    output), so host buffers may be reused at once. Executions of one plan from several threads take its staging
    lock in turn. `FFTW_PRESERVE_INPUT` on a 1-D C2R plan copies device input to a plan buffer first, since cuFFT
    overwrites a C2R input.
  - `fftw_malloc` gives page-locked memory within `HIPFFTW_BYTE_SIZE_LIMIT_PINNED_HOST_ALLOC`, then pageable
    memory within `HIPFFTW_BYTE_SIZE_LIMIT_PAGEABLE_HOST_ALLOC`. `fftw_free` frees its blocks with the
    allocating function, device and managed memory with the device's free, other pageable memory with the C
    allocator's; page-locked memory the program registered is left to it. A size that overflows gives null.
  - A failure gives a null plan or nothing, and is described on stderr when `HIPFFTW_LOG_EXCEPTIONS` is a positive
    number.
  - Planning flags are checked as hipFFTW checks them (`FFTW_WISDOM_ONLY` unsupported). The cost, flops, time limit,
    printing and cleanup functions do nothing, as in hipFFTW.
- **Callbacks.** rocFFT's load and store callbacks and hipFFT's `hipfftXtSetCallback` are device functions of the
  program's own HIP code, which zlocm translates. With ROCm's librocfft beside the plan they run fused in its
  kernels, as rocFFT runs them: zlocm names the callbacks' functions to its libamdhip64 (`zlocmCalling`, by
  `hipGetProcAddress`, for the calling thread), whose `hipModuleLaunchKernel` then translates the module's kernel
  together with the program those functions belong to (`Program::with_code_calling`, the module keeping its code
  object), so the kernel's call through the callback pointer reaches the callback's translation; ROCm's library
  alone, which does not name them, traps there. For a side without a callback rocFFT calls its own default one
  (`SetDefaultCallback`, powX.cpp:441-524, read with `hipMemcpyFromSymbol` from its fat binary); zlocm's
  libamdhip64 adds a function pointer read so while callbacks are named, and translates the kernel with the other
  program's image placed beside the first (`Image::displaced`): a call through a pointer compares the full 64-bit
  address there, and the callee runs with its own program's code base, so its code and data are where its image
  lies in device memory, however far apart. Callbacks are keyed by device as rocFFT's `DeviceCallbackMap`
  (`callback_map.cpp`): a side without fields has its first callback for the device current at execution; with
  fields each array entry belongs to its brick's device and a second function for one device fails the execution.
  Callbacks with planar data fail at execution (`rocfft_status_failure`) and shared memory for them is
  `rocfft_status_invalid_arg_value`, as in rocFFT; hipFFT keeps a shared size per side and hands it over with every
  later callback, as hipFFT does. An address where no function of a loaded program starts fails the execution.
- **Fields.** The first field of a side is validated as rocFFT's `ValidateFields` does, and fields of planar data
  are `rocfft_status_failure`; the bricks of further fields must lie inside the transform. A plan with fields that
  rocFFT does not build its multi-device plan of (one field a side, `multi.rs`) runs as rocFFT's single-device
  fallback means it to (`GatherScatterSingleDevicePlan`), built by zlocm (`Graph::fields`, `Run::Fields`): each
  input brick copied into its place in a buffer on the plan's device laid out by the description's strides and
  distance (bricks on another device packed there, sent and unpacked), ROCm's plan of the transform without fields
  run on that buffer, and its result copied out to every output brick; the buffers are allocated with the plan, the
  execution waits for its items as rocFFT's multi-device executions do. Buffer pointers are numbered across a side's
  fields in order; input fields are gathered in order (a later field's bricks replace an earlier one's data where
  they meet), and every output field receives the whole result. Callbacks there are the plan's device's, called on
  the gathered layout, as in rocFFT's fallback plan. Deliberate deviation: ROCm 7.2.4's own plans of fields are
  broken (a second input field: `rocfft_status_failure` after corrupting the heap, a `free` of an invalid pointer
  inside librocfft; further output fields crash; an input split into bricks of which one is strided or not
  contiguous in the field reads memory it never wrote: the contiguous bricks are not moved into the transform's
  buffer and the others are packed past their temporary buffers, so callbacks with such fields see wrong data too),
  so ROCm's plan beside a zlocm plan with fields is always made without them (its work buffer size is then that
  plan's; a multi-device plan's is 0, as rocFFT's). An execution of the multi-device plan with callbacks, which ROCm
  7.2.4's multi-device plan fails (`rocfft_status_failure`), runs gathered too, its buffers and ROCm's plan's work
  area made at the first such execution; half precision with fields always runs gathered.
- **Offsets.** A description's offsets (in elements of the side's array type, one per buffer of planar data) are
  applied to the buffers of each side without fields: the data starts there on cuFFT and on ROCm's plan, whose
  kernels and callbacks see the moved pointers as rocFFT's own offsets (`ptr_offset`, powX.cpp) are seen; data an
  offset leaves unaligned for cuFFT runs on ROCm's plan. Deliberate deviation: ROCm 7.2.4's rocFFT keeps them only
  for printing and rocfft-bench (plan.cpp:442-453, 774-775, 3718-3727), its plans reading from each buffer's start.
- **Empty dimensions.** A length of 0, or no dimensions, is `rocfft_status_invalid_dimensions` before ROCm's plan
  is made. Deliberate deviation: ROCm 7.2.4's rocFFT checks neither, never returns from a plan of a length of 0,
  and reads before its lengths without dimensions. A batch of 0 is ROCm's to answer (its plan is made; its
  execution fails).
- **Kernel cache.** Between `rocfft_setup` and `rocfft_cleanup` rocFFT's kernel cache is a cache of the cuFFT plans
  zlocm's plans run on: it keeps them alive; `rocfft_cache_serialize` writes their shapes (`ZLOCMFFT`, then
  little-endian words), and `rocfft_cache_deserialize` makes the plan of each shape, so later plans of those shapes
  find it made. A real rocFFT's cache (an SQLite database of AMD code objects) is accepted with nothing taken; any
  other buffer fails. Outside setup the three functions fail, as rocFFT's do.
- **Logging.** `rocfft_setup` reads `ROCFFT_LAYER` and the `ROCFFT_LOG_*_PATH` files as rocFFT does (`log.rs`): the
  trace layer (1) writes a line per API call with rocFFT's argument names and formatting, the bench layer (2) each
  plan's `rocfft-bench --token` line. hipFFT's calls into rocFFT are traced as AMD's hipFFT makes them (`rocfft_setup`
  at its first plan, the descriptions, fields, plans, work sizes and execution infos of `hipfft.cpp`), and failures
  write rocFFT's trace text (callbacks with planar data, conflicting callbacks). The layers about rocFFT's kernels
  (profile, plan, kernelio, rtc, tuning, graph) are ROCm's librocfft's, which writes them for its plan of each of
  zlocm's and for the executions it runs (its setup sees `ROCFFT_LAYER` without the trace and bench bits, which are
  zlocm's).
- **Other answers.** Communicators other than `rocfft_comm_none` fail, as in ROCm's librocfft, built without MPI;
  the type stays in the description, so its plans need fields on both sides, as rocFFT's.

### rocRAND and hipRAND

`crates/zlocm-rand` builds `librocrand.so.1` and `libhiprand.so.1` (33 and 30 C functions, librocrand's five
`rocrand_h_*` tables and libhiprand's type information of `hiprandStatus`, `hiprand/typeinfo.cpp`) from one crate, on
no NVIDIA library but the driver. The real libraries' other exports are left out: the host handles of rocRAND's
kernels (`rocrand_impl::*` template instances), `std::bad_variant_access`'s type information (libstdc++'s) and the
HIP compiler's `__hip_cuid_*` markers, which no program refers to.
A generator handle is a boxed `generator::Generator` in both APIs, as a hipRAND generator is a rocRAND one on AMD.
hipRAND's functions convert the type, ordering or direction-vector set to rocRAND's (an unknown one is
`HIPRAND_STATUS_TYPE_ERROR`), call the rocRAND function and convert its status, as hipRAND's `amd_detail` does; a
hipRAND host generator is rocRAND's blocking one. Every function has rocRAND's semantics: the statuses of null and
bad arguments, which orderings, offsets, seeds, dimensions and 64-bit outputs each type takes, its default seeds,
when its state is made again, and Sobol's lengths in whole points.

- **On rocRAND's engines.** Every type runs on rocRAND 7.2.4's engine headers, unchanged (`cu/rocrand/`, MIT), its
  distribution functors (`cu/rng/distributions.hpp`) and MT19937's octo engine (`cu/rng/mt19937_octo_engine.hpp`),
  with the device paths of its generation and engine-initialization kernels (`cu/rand.cu`), launched with the grid
  rocRAND takes on gfx950 and with
  rocRAND's seeding, offsets and bookkeeping between calls:
  - XORWOW, MRG32K3A, MRG31K3P and LFSR113: 512 blocks of 256 threads, 131072 engines kept in the generator, made
    from the seed with the offset spread over them, and the index of the next one;
  - PHILOX4_32_10 and the four Threefry types: 1024 blocks of 256 threads, each thread's engine made from the seed and
    the position of the generator's next number;
  - MTGP32: 512 engines of one block each, made from the seed and MTGP32's 11213 parameter sets (vendored unchanged,
    placed in device memory); the body of rocRAND's host-only `rocrand_make_state_mtgp32` runs as a kernel;
  - MT19937: 8192 engines (256 blocks of 256 threads, eight threads an engine), each the seed's state jumped ahead by
    rocRAND's jump-ahead kernel with its jump table (`cu/src/rocrand_mt19937_precomputed.cpp`, vendored unchanged,
    turned into bytes by `build.rs`, copied to the device at each initialization as rocRAND does), and rocRAND's
    short and long generation kernels over the inputs left from the last call;
  - the four Sobol types: rocRAND's Sobol kernel and engines, scrambled ones with rocRAND's scrambling. rocRAND 7.2.4
    gives that kernel the direction vectors in place of the scramble constants (its `sobol_generator_template` takes
    both from `get_direction_vectors`), so dimension `d` of a scrambled generator is scrambled with word `d` of the
    scrambled direction vectors; zlocm does the same. A device copy of the whole table of the type's vectors is made
    in a context when its first generator of the type is created, synchronously, as rocRAND's process-wide
    `sobol_constant_accessor` makes its copy, and initialization copies nothing.
- **Orderings.** An ordering decides a launch configuration in rocRAND only (`get_generator_config`):
  `ROCRAND_ORDERING_PSEUDO_DYNAMIC` takes the configuration tuned for the device's architecture, which
  `parse_gcn_arch` finds only from gfx900 to gfx1201, so on gfx950 (and gfx1250) it is the default one, as every
  other ordering's; XORWOW's `ROCRAND_ORDERING_PSEUDO_SEEDED` has no effect of its own (`xorwow.hpp`'s `m_order`
  reaches only `host_config`, `get_least_common_grid_size` and `dynamic_dispatch`, where `is_ordering_dynamic` holds
  for `PSEUDO_DYNAMIC` and `QUASI_DEFAULT` only, so it runs as `PSEUDO_DEFAULT`). Each type accepts rocRAND's
  orderings for it, and setting one makes the state again.
- **Device math.** The math functions rocRAND's distributions take are librocrand's on gfx950
  (`crates/zlocm-kernels/cu/amd_math.h`, shared with zlocm-dnn's ports of MIOpen's kernels), as hipcc builds them
  there: `logf` and `expf` as LLVM's AMDGPU lowerings (v_log_f32 / v_exp_f32 with extended-precision range reduction
  and scaling), `__sincosf` as v_sin_f32 and v_cos_f32, double `sqrt` as LLVM's v_rsq_f64 and Newton-Raphson
  sequence, double `log`, `exp` and `sincospi` as ROCm-Device-Libs' ocml code, and half normals and log-normals in
  half precision with ocml's f16 `sin` and `cos` and the f32 instructions `hlog`, `hsqrt` and `h2exp` take: operation
  for operation, every rounding explicit. The gfx950 instructions whose bits AMD does not specify (v_log_f32,
  v_exp_f32, v_sin_f32, v_cos_f32, v_rsq_f64, v_rcp_f64) are computed with the same PTX as zlocm's translator runs
  them, so normals and log-normals are the bits of real librocrand's kernels run through zlocm; on an AMD GPU they can
  differ where those instructions round differently.
- **Host generators** run on the CPU, as rocRAND's do: rocRAND 7.2.4's host code (`host/rng/`, its
  `library/src/rng` vendored with the device launches left out; `host/host.cpp` instantiates its host kernels under
  the device kernels' names, with the same parameters), compiled by the host compiler without the C++ runtime, its
  HIP calls (`hipLaunchHostFunc`, `hipDeviceSynchronize`, `hipStreamGetFlags`) made over the CUDA driver
  (`src/host.rs`). Engines and tables are in host memory; a blocking generator (`rocrand_create_generator_host_blocking`,
  hipRAND's host generators) runs on the calling thread, one of `rocrand_create_generator_host` in host functions of
  its stream. The device is synchronized where rocRAND's `host_system` synchronizes it: around a host generator's
  allocations and frees (its initialization and destruction) and MT19937's initialization.
- **Tables.** Poisson and discrete tables are built on the host in rocRAND's order of floating-point operations with
  glibc's `lgamma`; a `rocrand_discrete_distribution_st` and its arrays are in device memory. A generator's Poisson
  tables are allocated at initialization for the largest tabled lambda (page-locked staging memory and device
  arrays); a generation with another lambda enqueues a host function writing them into the staging memory and
  asynchronous copies to the device arrays, as rocRAND's `poisson_distribution_manager` (no allocation or
  synchronization in a generation, which a graph can capture). The direction vectors and the MT19937 jump table are
  librocrand's exported tables (`rocrand_h_sobol32_direction_vectors` and the like, `tables.rs`): the direction
  vectors built at build time from Joe and Kuo's numbers (`data/new-joe-kuo-6.21201`, vendored) as rocRAND's
  generator programs build them, byte for byte rocRAND's; the scramble constants (`std::mt19937`) are made on the
  host on first use.
- **Bit for bit with rocRAND** (checked against real rocRAND's outputs, device and host generators): every type
  (XORWOW, MRG32K3A, MRG31K3P, LFSR113, MTGP32, MT19937, PHILOX4_32_10, the four Threefry types, Sobol32, Sobol64 and
  their scrambled types), for integers, uniforms and Poisson, at offsets, at unaligned outputs and across millions of
  values; the direction vectors and scramble constants. Host generators in every output, normals, log-normals and
  Poisson above lambda 4000 included (the host math is glibc's, as rocRAND's). Device generators' normals and
  log-normals (float, double and half) and Poisson above lambda 4000 too, against real librocrand's gfx950 kernels
  run through zlocm's translator (the `rocrand_bits` image test). A deliberate deviation: rocRAND's MT19937 host
  generators write the head and tail of an output of several values a call from an emulated lane's uninitialized
  array (one `is_extra_thread` flag for the eight lanes of `generate_short_mt19937`); zlocm's keeps a flag per lane
  and writes the device generator's values there.
- **Other answers.** Where rocRAND or hipRAND would crash or terminate (a null output pointer for a generator,
  distribution, table or constants; an unknown hipRAND direction-vector set), zlocm returns
  `ROCRAND_STATUS_OUT_OF_RANGE` or `HIPRAND_STATUS_TYPE_ERROR`; a NaN lambda, which rocRAND's `lambda <= 0.0` lets
  through to a table size cast from NaN (undefined), is out of range.

### AMD SMI and ROCm SMI

`crates/zlocm-smi` builds `libamd_smi.so.26` and `librocm_smi64.so.1`, which torch (memory used, utilization,
temperature, power, and the UUIDs `CUDA_VISIBLE_DEVICES` names), RCCL (topology), and the amd-smi and rocm-smi tools
query. Both answer from NVML, loaded at run time, as ROCm 7.2.4's libraries answer on a GPU with what NVML reports.

- **Identity is HIP's.** A GPU is ROCm SMI's device in PCI order, its name, device ID, `gfx` target, compute units
  and XCDs those zlocm-hip reports (the `ZLOCM_ARCH` profile's; the GPU's own name and multiprocessor count without
  it), its vendor AMD's. The unique ID (`rsmi_dev_unique_id_get`, AMD SMI's ASIC serial) is the first eight bytes of
  NVIDIA's UUID, the half HIP's UUID shares, so torch matches devices across HIP and AMD SMI. What the device has is
  NVIDIA's: memory, PCIe link, power, energy (in ROCm SMI's 15.3 µJ units), clocks, fans, temperatures (NVIDIA's GPU
  sensor is the junction, its memory sensor the VRAM's; there is no edge sensor), ECC counts, retired pages, processes
  and peer access (NVLink as XGMI).
- **Statuses are the real library's.** `rsmi.rs` checks arguments in `rocm_smi.cc`'s order: a device out of range,
  then a null result (`RSMI_STATUS_INVALID_ARGS` for a query the device supports, `NOT_SUPPORTED` for one it does
  not, as `CHK_SUPPORT`), then root for a setter. `amdsmi.rs` is AMD SMI's layer over ROCm SMI as `amd_smi.cc` is:
  the initialization's reference count, sockets keyed by PCI location, `rsmi_wrapper`'s handle checks and status map,
  and its composite queries (activity, power, clocks, PCIe, violation status) from the GPU metrics table, which
  `metrics.rs` fills from NVML (accumulators kept per device for the activity counters; power-cap and thermal
  throttling time as the PPT and socket-thermal residencies).
- **What NVIDIA has no counterpart for** returns what the real library returns on a GPU without it: `NOT_SUPPORTED`
  for voltages, overdrive, power profiles, GTT memory, firmware versions, XGMI errors and hive, partitions, PTL,
  SoC P-states, XGMI power-down, process isolation, performance counters, RAS EEPROM and bad-page threshold, CPER
  records; the setters with no NVML counterpart refuse after the root check. The CPU side (E-SMI) behaves as on a host
  without its drivers: initialization with CPUs returns E-SMI's `ESMI_NO_DRV` and a CPU query an E-SMI error.
- **Setters** that NVML has (power cap, locked graphics and memory clocks, fan speed) need root, as ROCm SMI's do.
- libamd_smi exports only the `amdsmi_*` functions; the real one also exports its C++ internals and E-SMI's
  functions, which nothing outside it calls.

### hipSPARSE and hipSPARSELt

`crates/zlocm-sparse` builds `libhipsparse.so.4` on zlocm's rocSPARSE, as ROCm's hipSPARSE is a layer over
rocSPARSE, and `crates/zlocm-sparselt` builds `libhipsparselt.so.0` on cuSPARSELt 0.10 (`libcusparseLt.so.0`), both
linked by zlocm-so from `LIBS` of `crates/zlocm-libs`. `zlocm-bindgen` generates `crates/zlocm-sparse-sys` from the
hipSPARSE and hipSPARSELt headers (`sparse.rs`) and cuSPARSELt's (`cusparselt.rs`); `sparse_entry_points!` defines
every export of `exports-hipsparse.txt` (546 functions) and `exports-hipsparselt.txt` (32 functions and the 41 C++
symbols the real library exports) from its declaration, calling the crate's `hipsparse` or `hipsparselt` module.

- **hipSPARSE.** Each function is a translation of ROCm 7.2.4's `projects/hipsparse/library/src/amd_detail` into a
  call of the process's rocSPARSE, AMD's or zlocm's, as AMD's library calls the `librocsparse.so.1` it needs, so
  the two share rocSPARSE's state: `src/rocsparse.rs` resolves each `rocsparse_*` at first use (generated by
  `build.rs` from zlocm-rocsparse-sys's declarations) in the library loaded by its soname or torch's, else in the
  global scope, else loads it (`libhipsparse.so.4`'s RUNPATH is `$ORIGIN`). A hipSPARSE handle,
  matrix descriptor, info and generic descriptor is rocSPARSE's, the enums are converted as hipSPARSE's
  `hipsparse2rocsparse_*` do, and rocSPARSE's statuses as `rocSPARSEStatusToHIPStatus` (a null handle is
  `HIPSPARSE_STATUS_INVALID_VALUE` but in `hipsparseGetVersion` and `hipsparseGetGitRevision`). An enum value
  hipSPARSE's conversions throw on (`std::terminate` in ROCm) is `HIPSPARSE_STATUS_INTERNAL_ERROR`. The semantics,
  buffer sizes, zero pivots, HYB widths, COO array-of-structures refusals and allocations are therefore rocSPARSE's
  (below). Version, revision and status names are hipSPARSE's 4.2.0 and rocSPARSE's strings.
- **hipSPARSELt.** Its opaque structures (11024 bytes) hold cuSPARSELt's (512 bytes) first, as hipSPARSELt's own
  NVIDIA backend keeps them; zlocm records after them each matrix's layout and each matmul descriptor's and plan's
  activation and workspace. Matrices are checked as rocSPARSELt's `validateMatrixArgs` (FNUZ 8-bit types and int32
  are `HIPSPARSE_STATUS_NOT_SUPPORTED`), matmuls take the type combinations of its `valid_matmul_datatypes` and
  f32 or int32 computation only (16F, TF32 and TF32_FAST are `HIPSPARSE_STATUS_NOT_SUPPORTED`, as hipSPARSELt's
  `HIPComputetypeToRocSparseLtComputetype`), and the split-K algorithm attributes, set or read, which rocSPARSELt
  does not have, are `HIPSPARSE_STATUS_NOT_SUPPORTED`. A compressed matrix is rocSPARSELt's (the values of every
  batch, then a metadata byte per 8 elements of each row, of `rocsparselt_compress.cpp`'s layout and size, no
  compression buffer), made by `compress_*` of `kernels/sparselt.cu`; a matmul or search makes it dense in the
  workspace (`decompress_*`), compresses that with cuSPARSELt there and multiplies cuSPARSELt's, the plan's
  workspace size holding those regions before the product's. hipSPARSELt has one activation where cuSPARSELt
  has ReLU and GELU switches:
  those two are cuSPARSELt's, and abs, leaky ReLU, sigmoid and tanh are rocSPARSELt's, applied before the
  conversion to D as rocSPARSELt's kernels do. For f32 D a kernel
  (`kernels/sparselt.cu`) applies them to D on the matmul's first stream once its other streams are done; for
  16-bit float and int8 D the plan holds a second cuSPARSELt plan of the product alone, into int32 or two 16-bit
  floats summing to the f32 product (in the workspace), which a kernel scales, adds C and the bias to, activates
  and converts once. That plan follows the configuration of the user's algorithm selection at each matmul, and its
  search times every configuration over the selection's search iterations and sets the fastest on the selection,
  as rocSPARSELt's. A selection has rocSPARSELt's configurations on gfx950: `CONFIG_MAX_ID` is the number of
  solutions of the Tensile logic of the problem's types, transposes and structured side (at most 10, whatever the
  sizes; the `hipsparselt_configs` image test compares it with the real library's), ids are checked as rocSPARSELt
  checks them, and id `i` runs on cuSPARSELt's configuration `i mod` its count; a search writes back the id it
  chose. The
  bias types are rocSPARSELt's for gfx950: f32, or D's 16-bit float type, added by that kernel where it is not the
  default; others have no algorithm (`HIPSPARSE_STATUS_NOT_SUPPORTED`). Pruning and its check are rocSPARSELt's
  kernels (`prune_strip_*`, `prune_tile_*`, `prune_check_*`: the pair of largest L1 norm per group of 4, the best of
  its 90 tile patterns picked as its 32-thread reduction picks it). A matrix or matmul rocSPARSELt takes and
  cuSPARSELt refuses (8-bit integers in other layouts than A transposed and B not in column-major order or of sizes
  cuSPARSELt lacks, OCP's 8-bit floats on GPUs without them) runs on zlocm's kernels instead: its descriptors,
  selection and plan are zlocm's records alone (the matrix's attributes as rocSPARSELt sets them, the matmul
  descriptor checked as rocSPARSELt's `validateMatmulDescrArgs`), and a matmul makes the structured operand dense
  in the workspace, multiplies in 32 bits (`gemm_*`: int32 for int8, f32 for floats, as rocSPARSELt accumulates) and
  finishes with the epilogue kernel (`finish_*`: alpha, beta C, bias, activation, rounding to D). A matrix's batch
  stride defaults to rocSPARSELt's (`cols * ld` in column-major order, `rows * ld` in row-major), 0 repeating it.
  `hipsparselt_abort` and the C++ symbols the real library exports (its ostream class, the string conversions of
  compute and activation types) are a port of hipSPARSELt's `hipsparselt_ostream.cpp` (`csrc/`).

### hipSOLVER

`crates/zlocm-solver` builds `libhipsolver.so.1` (zlocm-so, as listed in `LIBS` of `crates/zlocm-libs`): AMD's
hipSOLVER of ROCm 7.2.4 (its `amd_detail` sources) ported to Rust, on rocBLAS and rocSOLVER as AMD's is. Its 528
functions are the real library's exports (`exports-hipsolver.txt`, declarations in `crates/zlocm-solver-sys` from the
hipSOLVER headers); every one is implemented, statement for statement where AMD's code decides anything:

- **On the process's rocBLAS and rocSOLVER** (`roc.rs`). Their public C functions are resolved at run time from the
  library loaded by its soname (librocblas.so.5, librocsolver.so.0), else from any definition in the process, else by
  loading the soname, as AMD's libhipsolver links them; zlocm's or AMD's serve. All numerics are rocSOLVER's.
- **Handles** (`handle.rs`). A hipSOLVER handle is a rocBLAS handle (torch casts it to one): its stream is
  rocBLAS's, its deterministic mode rocBLAS's atomics mode, and `ROCSOLVER_LAYER` / `ROCSOLVER_LEVELS` start and end
  rocSOLVER's logging with it. The gesvdj and syevj parameter objects are AMD's: tolerance 0 (rocSOLVER's default),
  100 sweeps, eigenvalues sorted; the sweeps and residual of the last call are read with a synchronous copy and only
  after an unbatched call (`HIPSOLVER_STATUS_NOT_SUPPORTED` after a batched one, as AMD's). Their device memory keeps
  the residuals at 8-byte alignment (AMD's at 4, which AMD's GPUs store doubles at and NVIDIA's fault on).
- **The regular API** (`typed.rs`, generic over the element type) and the hipsolverDn API (`dn.rs`: the regular
  function of the same name, and the few AMD's writes otherwise: gesvd's size the largest of the job pairs', getrf
  sized first, getrs, potrs and their batches without a workspace, gesvdaStridedBatched on rocSOLVER's gesvdx). A
  `_bufferSize` function is rocSOLVER's device memory size query on the handle, in bytes for gebrd, geqrf, getrf,
  getrs, potrf, potri, potrs (and batches), gels and gesv, in elements of the matrix type for the rest unless
  `HIPSOLVER_BUFFERSIZE_RETURN_BYTES` is set (read at each call). A function sets the caller's workspace on the
  handle (`rocblas_set_workspace`); without one rocBLAS manages the handle's memory, as AMD's. Where AMD's keeps a
  piece of the caller's workspace for itself (gesvd's and syevd's E, gesvda's counts) the rest starts at the piece
  rounded up to rocBLAS's 64-byte chunk, which the sizes have room for, rather than right after it (NVIDIA's GPUs
  fault on the misaligned accesses AMD's take). Conversions are AMD's: gesvd's jobs in upper case only (lower case
  `HIPSOLVER_STATUS_INVALID_VALUE`), an unknown enum `HIPSOLVER_STATUS_INVALID_ENUM`, returned where AMD's throws.
  A deliberate deviation: AMD's leaves the size query on when a conversion throws inside it, so later calls on the
  handle answer as size queries and compute nothing; zlocm's ends the query on every return path (`roc::Query`).
  gels and gesv with X over B are rocSOLVER's in-place ones, and `niters` is untouched (AMD's documents it as not
  referenced: rocSOLVER does no iterative refinement); getrf without pivots (null `devIpiv`) is rocSOLVER's getrf_npvt; syevdx and sygvdx are rocSOLVER's
  `_inplace` forms; gesvdj is rocSOLVER's gesvdj with V not transposed; non-batched syevj sorts whatever the
  parameters say, as AMD's.
- **The 64-bit API** (`dense64.rs`): rocSOLVER's `_64` routines (getrf and potrf in their `info32` forms, potrs its
  32-bit one), the host workspace unused; `hipsolverDnSetAdvOptions` is `HIPSOLVER_STATUS_NOT_SUPPORTED`.
- **Refactorization API** (`refactor.rs`) on rocSOLVER's `csrrf` routines (sumlu, analysis, refactlu, solve,
  splitlu), on a rocBLAS handle of its own (the null stream) and one device buffer per set of sizes, its pieces
  128-byte aligned (AMD's leaves A's unaligned). As AMD's, the setters and the batched functions (with
  `hipsolverRfBatchZeroPivot`) are `HIPSOLVER_STATUS_NOT_SUPPORTED` and the getters give the defaults.
- **Sparse API** (`sparse.rs`), AMD's shipped build, which loads rocSPARSE and CHOLMOD at run time:
  `hipsolverSpCreate` is `HIPSOLVER_STATUS_NOT_SUPPORTED` unless librocsparse.so.1 and libcholmod.so.5 / .4 / .3 load
  (the ROCm container has no CHOLMOD). csrlsvchol orders and analyses with CHOLMOD and factors with rocSOLVER's
  `csrrf` Cholesky routines, csrlsvcholHost is CHOLMOD's, csrlsvqr is rocSPARSE's csr2dense and rocSOLVER's gels
  (with AMD's per-call device memory and synchronous copies; its `reorder` and `tolerance` unreferenced, as AMD's
  documents, `reorder` checked for C and Z only, as AMD's). A deliberate deviation: with a positive tolerance AMD's
  csrlsvchol `cholmod_drop`s the lower triangle of CHOLMOD's pattern copy of A (which the analysis ignores), then
  builds the factor's pattern from it and, for a 1-based A, gives it to rocSOLVER with all of A's values, so the
  solve is wrong; zlocm's drops nothing there (csrlsvcholHost's drop, of values, is AMD's). A
  descriptor is read through hipSPARSE's getters when that library is loaded. `csr2dense` receives a rocSPARSE
  descriptor with the same index base.

### rocBLAS

`crates/zlocm-rocblas` builds `librocblas.so.5` (zlocm-so, `LIBS` of `crates/zlocm-libs`) over cuBLAS. Its
1214 functions are the real library's C exports (`exports-rocblas.txt`; declarations in `crates/zlocm-rocblas-sys`,
read from rocBLAS's C header with its beta features, the solution queries); `math_entry_points!` defines each through
`entry::call`, and every one is implemented. Semantics are rocBLAS 7.2.4's, read from its source: argument checks and
their order, quick returns, pointer modes, the device memory protocol.

- **Generated forwarding.** `cargo xtask gen rocblas` writes `src/forward.rs`: one macro
  line per function. 390 pass to their cuBLAS counterpart (`_v2`, `_64`) with the enums converted
  (`convert.rs`: operations 111.. to 0.., fill modes, diagonals, sides, data types; statuses back). 628 batched,
  strided-batched and `_64` forms cuBLAS lacks loop over the unbatched cuBLAS call, 80 over one of zlocm's own (the
  `_ex` level-1 functions, trtri, gemmt, spr), and 6 32-bit forms widen to their `_64` core. The other 110 are
  written by hand (hgemm's six among them). The strided-batched forms of the level-1 functions (axpy, scal, copy,
  swap, dot, nrm2, asum, iamax, iamin, rot), ger, symv, hemv, syr, her, syr2, her2, trsv, trmv, the banded and packed
  functions (gbmv, sbmv, hbmv, tbmv, tbsv, spmv, hpmv, tpmv, tpsv, spr, spr2, hpr, hpr2), symm, hemm, syrk, herk,
  syr2k, her2k, syrkx, herkx, trsm, trmm, dgmm and geam, and of rotg, rotmg and rotm in device pointer mode, run every
  batch in one launch of the generic kernels (`strided.rs`, below) when their arguments are valid and their sizes
  positive; argument errors and quick returns take the per-batch calls, whose statuses are cuBLAS's checks'. rotg
  and rotmg in host pointer mode loop, computing on the host as rocBLAS does, and rocBLAS refuses rotm's batched
  forms there. The strided forms on zlocm's own functions (gemmt, cspr, zspr, rotg and rotmg `_64`) take the same
  path, looping over those functions where it does not apply.
  gemm, gemv and trsm take cuBLAS's own batched forms, and gemm_batched_ex copies C to D on the
  device. The looped forms taking arrays of pointers read them on the device, as rocBLAS's kernels do: the generator
  gives each operand its layout in a batch's memory (rocBLAS's sizes per family: vectors, matrices, packed
  triangles, scalars), a kernel (`batch_gather`) gathers every batch's into workspace, packed (vectors at increment
  +-1, matrices at leading dimension = rows), the calls run there and the written operands are scattered back,
  touched elements only, null pointers skipped; the workspace is the handle's memory, else stream-ordered memory
  (always for the 80 on zlocm's functions, which borrow the handle's). So every batched form runs in stream order
  without waiting and is capturable. Arrays in the host's pageable memory (which rocBLAS does not take) are read
  there; rotg and rotmg in host pointer mode read theirs on the host, as rocBLAS does, which a capture refuses for
  device arrays. rotm's batched and strided-batched forms return `rocblas_status_not_implemented` in host pointer
  mode after rocBLAS's checks (its input numerics check included), as rocBLAS does. Reductions (dot, nrm2, asum, amax,
  amin, their `_ex` and batched forms) of a nonempty vector in host pointer mode, whose result rocBLAS reads back
  with a stream synchronization, return `rocblas_status_internal_error` in a capture of the handle's stream
  (rocBLAS's status for a HIP call refused there), the capture left valid; empty ones, and rotg and rotmg (computed
  on the host), run. In a capture int8 GEMMs run on zlocm's kernel (cuBLAS refusing a shape would invalidate it).
  The numerics checks are skipped in a capture, as rocBLAS does.
- **Handles** (`handle.rs`, `aux.rs`). A handle owns a cuBLAS handle on the current context and device. cuBLAS's
  workspace is the handle's device memory not borrowed (`cublasSetWorkspace`, kept current as memory is borrowed and
  returned and after `cublasSetStream`), as rocBLAS gives Tensile `get_available_workspace()`; none while the
  handle's memory is unallocated or per borrow. It keeps rocBLAS's state: stream, pointer mode, atomics
  mode (set on cuBLAS: `ROCBLAS_DEFAULT_ATOMICS_MODE`, not allowed by default), math mode (xf32 is gfx942's alone, so
  it stays the default), performance metric, solution fitness query, start and stop events recorded around each call,
  check-numerics mode (`ROCBLAS_CHECK_NUMERICS`). `rocblas_pointer_to_mode` asks CUDA for the pointer's memory type
  and device address.
- **Device memory** (`memory.rs`): rocBLAS's protocol, which rocSOLVER and hipBLAS's callers use on the handles. A
  handle's memory has rocBLAS's size (`ROCBLAS_DEVICE_MEMORY_SIZE`, else
  `rocblas_device_malloc_set_default_memory_size`'s, else 128 MiB; per borrow on the stream with
  `ROCBLAS_STREAM_ORDER_ALLOC`) but, unlike rocBLAS's, is allocated by the first operation or borrow, outside a
  capture. It is allocated and grown on the handle's stream. The handle records how it acquired the workspace and
  releases stream-ordered allocations in stream order. In a capture of the stream a first borrow takes graph
  memory instead, and growth fails with `rocblas_status_memory_error` (as rocBLAS's, whose hipFree and hipMalloc HIP
  refuses there), nothing allocated outside the graph. It keeps a size set by
  `rocblas_set_device_memory_size`, and uses the caller's from `rocblas_set_workspace`. Borrowing
  (`rocblas_device_malloc_alloc`, freed last in first out) hands out 64-byte aligned pieces. A size query
  (`rocblas_start_device_memory_size_query`) makes each function return `rocblas_status_size_increased` or
  `size_unchanged` with what it would borrow, doing nothing. The functions forwarded to cuBLAS (`blas.rs`'s
  macros) report what rocBLAS's do, at the point of its `*_impl` where it answers (`query.rs`, by rocBLAS's formulas
  in `csrc/query.cpp`): the reductions' workspace (asum, nrm2, iamax, iamin, dot, the 64-bit API's chunking
  included), gemv's, and after their argument checks (`argcheck.rs`, which also refuses invalid sizes before null
  pointers outside a query) hemv's, symv's, trmv's, tpmv's, tbmv's and trsv's; syrk and herk report the GEMM-only
  algorithm's on gfx942 and gfx90a only, the others nothing. The variadic C functions are written in C
  (`csrc/variadic.c`, compiled by the `cc` crate) and pass their sizes as an array to Rust.
- **GEMM with types** (`gemm.rs`): `rocblas_gemm_ex`, its batched and strided-batched forms and their `_64` forms
  check their arguments as rocBLAS does, copy C to D when they differ (every batch in one launch: cuBLAS's GEMM reads
  and writes one matrix), and run `cublasGemm{Batched,StridedBatched}Ex_64` with rocBLAS's compute type for the
  combination. Half compute (hgemm's, gemm_ex's f16 compute) sums in half, as the HB kernels Tensile has for it on
  gfx950 (`v_pk_fma_f16`, one fused multiply-add per k, in k order): zlocm's `zl_gemm_hb` (`kernels/epilogue.cu`,
  64 x 64 tiles) does the same, then Tensile's half epilogue (alpha times the sum, plus beta C, each rounded to
  half). The partial order of a solution with StaggerU or GSU (k split across workgroups) is not reproduced; exact
  mode is. Single-compute half and bfloat16 products run as Tensile's gfx950 kernels compute them
  (`epilogue.rs`, `kernels/epilogue.cu`): cuBLAS sums in single precision (alpha 1, beta 0) into at most 32 MiB of
  the handle's memory (batches or column panels at a time), and a kernel applies Tensile's epilogue
  (`KernelWriterAssembly.py`'s applyAlpha and beta: half compute rounds the sum to half and uses `v_pk_mul_f16` /
  `v_pk_add_f16`, single compute `v_mul_f32` then one fused `v_fma_mix_f32` with beta C, rounded to D's type), C
  read only when beta is not 0. When the handle cannot lend that memory (a caller's workspace too small, a capture
  before the handle's memory is allocated) the whole product runs on a copy of zlocm-blas's tensor-core kernel
  (`mma.sync` m16n8k16, single-precision sums in registers) with the same epilogue, needing no memory. `rocblas_gemm_flags_fp16_alt_impl`
  and `_rnz` select Tensile solutions only gfx90a's library has (`tensile_host.cpp` sets them on the problem), and
  `stochastic_rounding` is read nowhere in rocBLAS 7.2.4 but `rocblas_gemm_flags_to_string`: both have no effect,
  as on gfx950. (Tensile's `ContractionProblem` keeps `m_stochasticRounding` false unless `setStochasticRounding`,
  which rocBLAS never calls, so its `StochasticRounding: true` solutions, gfx942's fp8 logic only, are never chosen.)
  Solutions are ROCm's rocBLAS's (`real.rs`): ROCm 7.2.4's librocblas (MIT), taken by the build with
  gfx950's Tensile library files (`rocblas/library/*gfx950*`, the fallback `.dat`s) from ROCm's rocBLAS package
  (`ZLOCM_ROCBLAS_DEB`) as libhipblaslt is (its `DT_NEEDED` on libhipblaslt patched to `libhipblaslt.rocm`, so
  that its hipBLASLt is ROCm's too), opened from `ZLOCM_ROCBLAS` with `RTLD_DEEPBIND`, one real handle per zlocm
  handle (made on first use; its stream, pointer, atomics and math modes and the fitness query mirrored before
  each call, which runs outside the contexts zlocm's entry pushed). On gfx950 `rocblas_gemm_ex_get_solutions`
  and `_by_type` (and the batched and strided forms) are its answers; a call naming a solution index other than
  0 and -1, or with `rocblas_gemm_flags_check_solution_index`, is checked by it (an index it has not is
  `rocblas_status_invalid_value`, as rocBLAS answers), and a call while the fitness query is set is its call
  (the fitness written, nothing computed). The product itself is zlocm's, as above. `ZLOCM_TENSILE=1` (exact mode)
  runs every `gemm_ex` form and `[sdczh]gemm{,_batched,_strided_batched}{,_64}` in ROCm's library: Tensile's
  kernels, translated by zlocm's HIP, as on gfx950 bit for bit. For gfx1250 (`ZLOCM_ARCH`), whose library ROCm
  7.2.4 does not ship, solutions 1 to 24 remain `CUBLAS_GEMM_ALGO0` to `ALGO23`. int8
  products cuBLAS refuses (its int8 GemmEx wants A transposed) run on the generic tiled GEMM kernel (products and
  sums exact in double, as int32 accumulation short of overflow). `rocblas_gemm_ex3` (fp8) is not
  among this library's exports.
- **zlocm's kernels** (`kernels/rocblas.cu`, through `zlocm-kernels`): the mixed-type `_ex` level-1 functions (axpy,
  scal, rot: each pair of rocBLAS's type combinations, computed in the execution type), geam_ex's min-plus and
  plus-min products, packed complex spr, syrk_ex's combinations and gemmt's triangle copy. dot_ex, dotc_ex and
  nrm2_ex (hdot and bfdot through them) run the generic two-pass reduction (a partial sum per block in the handle's
  memory, then one block), their size query reporting rocBLAS's workspace (`rocblas_reduction_workspace_size`, NB
  512). The rest by hand (`own.rs`) composes cuBLAS and the generic kernels: gemmt as the generic GEMM kernel
  writing the triangle alone (no device memory, as rocBLAS's). trsm, trsm_ex and trtri (`trsm.rs`,
  `kernels/trsm.cu`) are rocBLAS's algorithms over its kernels: trtri's inverted blocks of 16, or of 32 doubled by
  GEMMs; trsm's small kernels, block substitution or inverted diagonal blocks of 128 (the caller's inverse when it
  gives enough) chosen by rocBLAS's tables, in rocBLAS's workspace (its size in a query, its backup with
  `perf_degraded`); the GEMMs are cuBLAS's, so results agree with rocBLAS's to rounding.
- **Generic kernels** (`kernels/blas.cu`, `generic.rs`): BLAS operations on operands given as a base or an array of
  pointers, an offset, an increment or leading dimension and a batch stride, every batch in one launch, any element
  type loaded and stored in an execution type: axpy, scal, copy, swap, rot, rotm, rotg, rotmg, the two-pass
  reductions (dot, nrm2, asum; iamax and iamin with rocBLAS's `rocblas_index_value_t` partials), gemv, ger, symv,
  syr2, trmv, trsv, banded and packed products, solves and rank updates (gbmv, sbmv, hbmv, spmv, hpmv, tbmv, tpmv,
  tbsv, tpsv, spr, spr2, hpr, hpr2), dgmm, geam (with rocBLAS's in-place forms), a tiled GEMM over general, symmetric, Hermitian and triangular operand shapes writing all of C or
  a triangle (symm, syrk, syr2k and their Hermitian forms), trsm and trmm (recursive, on the GEMM), set and copy
  matrix, geam_ex and the numerics flags. They serve the strided-batched forms above and the internal templates.
- **Internal templates** (`csrc/`, `internal.rs`): the real library's 918 C++ exports, which the real rocSOLVER
  imports: `rocblas_internal_*` templates under rocBLAS's mangled names (declarations copied verbatim from rocBLAS's
  sources, `csrc/internal.hpp`; definitions generated from them, `csrc/internal_defs.inc`; explicit instantiations
  from the real export list, `csrc/instances.inc`), and `rocblas_internal_ostream` (rocBLAS's `rocblas_ostream.cpp`,
  with the std members the real library exports instantiated). The templates take rocBLAS's operands (offsets,
  strides, arrays of pointers, scalars by the pointer mode) to the generic kernels through `zlocm_rbi_*` entries; the
  workspace sizes (gemv, hemv/symv, trsm, trtri) are rocBLAS's formulas, and the reductions write within rocBLAS's
  workspace sizes. `rocblas_internal_get_device_prop` returns the HIP device properties of the handle's device,
  `get_arch_name` its `gcnArchName` up to the first colon; the numerics check templates report as rocBLAS's
  `rocblas_check_numerics_abnormal_struct`. The library links libstdc++ (NEEDED). The `rocsolver_on_rocblas` image
  test runs the image's own librocsolver on this library.
- **Numerics checks** (`check.rs`, around every BLAS entry point in `entry::call`): with a check-numerics mode set,
  the operands rocBLAS's `*_check_numerics` call sites check, per family (vector or matrix, its stored rows, columns
  and triangle, input or output, every batch), in rocBLAS's order, after its quick returns (`alpha` zero, `beta`
  one, `k` zero, ...), are scanned before and after the call for NaN, infinity, zero and denormal values (one kernel
  into the handle's 16-byte flag buffer and one wait per operand); rocBLAS's messages under the names it reports
  (an `_ex` function's precision's), and `rocblas_status_check_numerics_fail` in fail mode.
- **Logging** (`log.rs`): `ROCBLAS_LAYER`'s trace, bench and profile layers write each function's lines as its rocBLAS
  7.2.4 implementation does (`SPECS`, generated from its `log_trace`, `log_bench` and `log_profile` calls): its
  arguments in its order, scalars by value (read back in device pointer mode), enumerations as letters, numbers as
  C++ streams write them, the atomics mode last, `rocblas-bench` options with `--api 1` for `_64` functions, and at
  exit the profile's YAML per call site; the handle functions trace themselves as rocBLAS's do. The files are
  `ROCBLAS_LOG_TRACE_PATH`, `_BENCH_PATH`, `_PROFILE_PATH` or `ROCBLAS_LOG_PATH`'s (truncated when first opened),
  else standard error. The internal layer (8) opens the trace's file and writes nothing: rocBLAS writes its Tensile
  and hipBLASLt calls there; zlocm's own notes (the int8 kernel, host arrays of pointers) go to standard error with
  `ZLOCM_LOG=trace`. One call site's profile lines come in the order first made (rocBLAS's in its hash map's).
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
  pointer mode before each forwarded call. Handle and descriptor storage that can outlive a stream change is ready
  when created. Temporary storage is allocated and released in stream order. `rocsparse_copy_mat_info` shares the
  analyses of the info it copies.
- **Forwarded to cuSPARSE** where it has the operation with rocSPARSE's meaning: `csrmv` of general and
  triangular matrices and `csrmm` (SpMV, SpMM), `bsrmv`, `bsrxmv`, `bsrmm`, the generic level 1 (`axpby`,
  `gather`, `scatter`, `rot`), and conversions (`csr2csc` by `Csr2cscEx2`, `coo2csr`, `csr2coo`, `csr2bsr`,
  `bsr2csr`, `gebsr2csr`, `csr2gebsr`, `gebsr2gebsr`, `gebsr2gebsc`, `nnz`, the sorts).
- **Own kernels** (`cu/*.cu`) for the rest: level 1 (`axpyi`, `doti`, `gthr`, `sctr`, `roti`, `spvv`); symmetric
  `csrmv`, `coomv`, `ellmv`, `gebsrmv`, `gemvi`, `gemmi`, `gebsrmm`; ELL and HYB formats and their conversions;
  dense to and from sparse; `csrgeam`, `csrgemm`, `bsrgeam`, `bsrgemm` with rocSPARSE's stages; the generic API
  (SpMV in both versions, SpMM, SpGEMM, SpGEAM, SDDMM, dense / sparse / sparse-to-sparse conversion, extract) over
  every format as (row, column, value position) triples, reading and writing values through a run-time type switch,
  so rocSPARSE's mixed-precision combinations (f16, bf16, i8 into i32 or f32) need no code per type; `csritsv` and
  `csritilu0` (rocSPARSE's iterations); compression, pruning, `check_matrix_*`, `bsrpad_value`, permutations; and
  `csrcolor` (rocSPARSE's coloring rounds, the reordering finished on the host); triangular solves (`csrsv`,
  `csrsm`, `bsrsv`, `bsrsm`, SpSV and SpSM of CSR and COO with 32- or 64-bit indices) and incomplete factorizations
  (`csrilu0`, `csric0`, `bsrilu0`, `bsric0`) as rocSPARSE's kernels compute them, value by value in AMD's order
  (`cu/amd.cuh`: each operation rounded as AMD's, complex arithmetic as `rocsparse_complex_num`'s, 64-lane
  wavefront sums), on rocSPARSE's analysis data (`trm.rs`); the tridiagonal solvers (`cu/gtsv.cu`: `gtsv`'s
  padded spike solver with Bunch-Kaufman pivots, `gtsv_no_pivot`'s and its strided batch's cyclic and parallel
  cyclic reductions and Thomas solves, chosen by size as rocSPARSE's; grids rocSPARSE gives more than 65535 rows of
  blocks launched in parts) and the interleaved tridiagonal and pentadiagonal batch solvers (Thomas, LU, QR;
  Householder and Givens QR), their work arrays in the caller's buffer laid out and sized as rocSPARSE's. The kernels are templates over the
  four value types (and 32/64-bit indices) instantiated under `extern "C"` names (`axpyi_d`) and launched by name;
  a scalar comes as `Scal<T>` (a device pointer or the value), so one kernel serves both pointer modes. Where
  rocSPARSE returns `not_implemented` (a Hermitian `csrmv`, an ELL `spsm`, integer SpGEMM), so does zlocm.
- **Analyses and pivots.** A `mat_info` keeps rocSPARSE's triangular analyses per routine family and (operation,
  fill mode), reused across families in rocSPARSE's orders under the `reuse` policy (rocALUTION's ILU analysis and
  its two triangular ones share one); `*_clear` removes them. Zero pivots are found where rocSPARSE's kernels find
  them (missing diagonals at analysis, zero values at solve or factorization), singular pivots by the tolerance set
  on the info, and `*_zero_pivot` answers them as rocSPARSE does, by pointer mode.
- **Buffers.** cuSPARSE's work buffers are allocated inside the call (`cuMemAllocAsync` on the handle's stream), so
  most `*_buffer_size` functions report a small fixed size (256 bytes) instead of rocSPARSE's; `csritilu0` keeps
  its state in the caller's buffer, as rocSPARSE does.
- **Not quite rocSPARSE.** `csritilu0` sweeps Jacobi-style (all entries from the previous iterate) instead of in
  place; both converge to the same factors.
- **Deliberate deviations: rocSPARSE 7.2.4's bugs.** Everything else matches rocSPARSE; these compute the correct
  result instead.
  - SpMM's nnz split in device pointer mode with alpha 0 and beta 1: ROCm 7.2.4 skips the product kernels, yet its
    block reduction adds the buffer's tails, which nothing wrote, to C; zlocm's reduction returns too, leaving
    C = beta C as the other algorithms do.
  - SpMM's merge path and nnz split and bsrmm of blocks larger than 1: ROCm 7.2.4 computes the first batch of a
    batched SpMM only; zlocm computes every batch at the descriptors' batch strides, as row split does (the
    analysis redone for each batch when A's batches have offsets of their own, batch 0's left in the buffer; a BSR
    batch's values at the columns' and values' stride times block_dim^2).
  - SpMM's bsrmm of blocks larger than 1 with B conjugate-transposed: ROCm 7.2.4's BSR kernels conjugate nothing;
    zlocm's conjugate B, as csrmm's kernels and bsrmm of blocks of 1 do.
  - sparse_to_sparse's value conversion (`convert_array`, in the COO, COO AOS and CSR conversions and those
    between matrices of one format): ROCm 7.2.4 has kernels for f32 to f64, c32 to c64, f32, f64 or c64 to c32 and
    f64 to f32 only, and for every other pair of different data types an empty kernel that returns success and
    writes nothing. zlocm converts every pair of rocSPARSE's ten data types whose source is real or target complex
    (rounded to nearest; integer targets truncated towards zero and saturated, NaN to 0; a real source's imaginary
    part 0), printing the largest error |s - t| as rocSPARSE prints its rounding error; a complex source and a real
    target, which have no conversion, are `not_implemented` at the compute stage, before anything is written.
  - SDDMM: ROCm 7.2.4 ignores the batch counts (the first batch computed); zlocm computes every batch of C, A and
    B each batched as C or of one batch shared by all (other counts `invalid_value` at compute), C's arrays at the
    offsets' and columns' and values' strides (CSR, CSC) or the batch stride (COO, COO AOS, ELL), in both
    algorithms.
  - csrsm (and SpSM through it) with one right-hand side and B conjugate-transposed: ROCm 7.2.4 solves with
    csrsv's kernel on B unconjugated; zlocm conjugates B first, as with more right-hand sides.
  - csric0 with a row c lacking its diagonal that a later row i reads: ROCm 7.2.4 takes entry diag_i - 1 for L_cc
    and sums over the entries from row c's start to it, which span rows c + 1 .. i - 1 that may still be being
    factored (results differ run to run); zlocm reads the same entries but waits for those rows first, giving the
    in-order result. The values after a structural zero pivot are otherwise rocSPARSE's (its documentation leaves
    them open and reports the pivot); csrilu0 reads only row c there and needs nothing.
- **Debugging switches** (`rocsparse_enable_debug*`, `rocsparse_state_roctx`, ...) are rocSPARSE's, read from the
  same `ROCSPARSE_DEBUG*` and `ROCSPARSE_ROCTX` variables, with their effects: refused arguments recorded into the
  argument descriptor and printed on stderr as `rocsparse_argdescr.cpp` prints them, failed calls traced on stdout
  (`rocSPARSE.error.trace`) at each `RETURN_IF_ROCSPARSE_ERROR` they pass, launch failures returned only under
  `ROCSPARSE_DEBUG_KERNEL_LAUNCH` (with `hipGetLastError` checked before the launch, and HIP's code, name and
  description traced: CUDA's codes are HIP's; in code rocSPARSE throws from, such as the block factorizations'
  launchers, as "throwing exception due to hip error detected", the C function tracing "exception detected"), and NVTX ranges under ROCTX where rocSPARSE has
  `ROCSPARSE_ROUTINE_TRACE` (`libnvToolsExt.so.1`, else NVTX 3's injection through `NVTX_INJECTION64_PATH`).
  `rocsparse_entry_points!` gives each entry point its header's parameters and the shape of rocSPARSE's C function
  (`entry::Body`); an implementation runs rocSPARSE's templates as `entry::routine`s (nested ranges, their
  `__FUNCTION__` naming the checks, launches and traces in them) and spells its checks as rocSPARSE's source does
  (`checkarg*!`: argument index, name and condition text); a routine entered inside one of its own name is that
  routine (no second range, one trace), so helpers shared by several families can model the steps they make
  (`trm_analysis` pushes the ranges of rocSPARSE's identity permutations, radix sorts and, transposed, its
  coo2csr/csr2coo/gthr). The
  triangular solves, incomplete factorizations, tridiagonal and pentadiagonal solvers and the generic
  spsv/spsm/spitsv/sptrsv/sptrsm are spelled so; other families log under the entry point's name, numbered by the
  header's parameters.
- **Kernels load whole.** `rocsparse_create_handle` loads every module with all its functions
  (`Kernels::ready_all`, once per context), as HIP loads rocSPARSE's code object: under CUDA's lazy loading a
  kernel would otherwise load at its first launch, and a load failing for want of device memory would be a launch
  failure rocSPARSE does not report.

### MIOpen

`crates/zlocm-dnn` builds `libMIOpen.so.1` (MIOpen 3.5.1 of ROCm 7.2.4) on cuDNN 9 (`libcudnn.so.9`, loaded at first
use like the other NVIDIA libraries). Its 271 functions are the real library's C exports, each with the real symbol
version `MIOPEN_HIP_1`, which torch's references name (`exports-MIOpen.txt`; declarations in `crates/zlocm-dnn-sys`,
from MIOpen's header with its beta API; zlocm-so's version script and the `exports` test take an export list's
second column as the symbol's version). `dnn_entry_points!` defines each through `entry::call`, and every one is
implemented; the five the header does not declare (`miopenGetTensorCastType`, `miopenHiddenSetConvolutionFindMode` and
its getter, `miopenConvolutionABBackwardWeightsGetWorkSpaceSize`, `miopen_sqlite3_memvfs_init`) are written by hand.
Semantics are MIOpen 7.2.4's, read from its source: argument checks, statuses, defaults, layouts.

- **Environment** (`env.rs`, `log.rs`, `logcmd.rs`, `errors.rs`, `check_numerics.rs`). MIOpen's variables are read once,
  parsed as `env.hpp` parses them. `MIOPEN_ENABLE_LOGGING` logs every call MIOpen logs as its `MIOPEN_LOG_FUNCTION`
  does: `dnn_entry_points!` reads `log-functions.txt` (per function: the real library's `__PRETTY_FUNCTION__`, the
  arguments MIOpen's macro names, at most 16, with the expressions of the entry point's arguments, variants by an
  argument's value, and the driver-command handler), and the entry point logs before running; `log.rs` prints each
  value as MIOpen's `LogParam` (a pointer to a value as the value, null as `nullptr`, arrays as `{ a b }`, floats as
  `%g`) and each descriptor as its `operator<<`. `MIOPEN_ENABLE_LOGGING_CMD` prints the `MIOpenDriver` commands of
  MIOpen's `LogCmd*` functions (`logcmd.rs`, ported from them); one deliberate difference: MIOpen 7.2.4's
  `LogCmdTensorOp` dereferences a null alpha or beta and its commands index lengths past a descriptor's dimensions;
  here a null scale prints no command and a missing length prints 0. Where MIOpen throws and zlocm refuses at the same
  place (null outputs, dropout's checks, Find with no algorithm, invokers missing, numerics), the error prints as
  MIOpen's `try_` prints it, with MIOpen's source path and line. The convolution switches remove the cuDNN
  algorithms whose MIOpen class or standing solver they turn off; `MIOPEN_CHECK_NUMERICS` scans the tensors on the
  host at MIOpen's call sites, as `checkNumericsImpl`. One deliberate difference: MIOpen 7.2.4's kernel scans the
  first `GetElementSize` elements of memory whatever the tensor's strides, so a strided tensor's gaps count and its
  last elements are missed, and starts the statistics' minimum and maximum from 0; here the tensor's own elements
  are scanned and the minimum and maximum are theirs. Softmax
  problems have MIOpen's two solvers: find 2.0 reports `AttnSoftmax` (1 ms) where it applies and `Softmax` (2 ms),
  each run as its own kernel, and the softmax API picks the first applying, both under their switches. Variables of
  MIOpen's own solvers, kernels, compilers, tuning and AI heuristics have nothing to act on.
- **Objects.** Handles, descriptors, problems, solutions, plans and backend descriptors are tagged Rust boxes behind
  MIOpen's opaque pointers (`object.rs`), so a null or mistaken pointer is `miopenStatusBadParm`. A handle holds its
  stream (a CUDA stream), a cuDNN handle made on first use, its rocBLAS handle, the program's allocator,
  profiling's last time, and MIOpen's pool of extra streams (`handlehip.cpp`'s `stream_pool`: non-blocking streams
  made on request, each with its own rocBLAS and hipBLASLt handle, which the MHA backward and the multi-stream RNN
  solvers switch to as MIOpen's do).
- **GEMMs on rocBLAS** (`rocblas.rs`). MIOpen's GEMMs go to the process's `librocblas.so.5` (zlocm's rocBLAS, which
  MIOpen's own dependency on librocblas would load), resolved at first use: the library already loaded by its soname,
  else a definition in the global scope, else the soname loaded with `RTLD_GLOBAL`. Each handle makes its rocBLAS
  handle when it is made and sets it to the handle's stream there and in `miopenSetStream` (`handlehip.cpp`'s
  `rhandle`); rocBLAS's workspace is left as rocBLAS manages it, as MIOpen leaves it, and no GEMM sets a stream or
  allocates, so GEMMs capture as rocBLAS's do. `CallGemm`, `CallGemmStridedBatched` and
  `CallGemmStridedBatchedSequential` are `gemm_v2.cpp`'s: the backend enforced (`MIOPEN_GEMM_ENFORCE_BACKEND`; MIOpen
  7.2.4's library NEEDs `libhipblaslt.so.1`, so it is built with `MIOPEN_USE_HIPBLASLT` and backend 5 runs on the
  process's hipBLASLt, resolved at run time as rocBLAS is, with `gemm_v2.cpp`'s hipBLASLt call), the row-major
  descriptor turned column-major, atomics off
  for a deterministic descriptor, `rocblas_gemm_ex` / `rocblas_gemm_strided_batched_ex` with the descriptor's types,
  float compute (int32 for int8), the standard algorithm, solution index 0 and `rocblas_gemm_flags_fp16_alt_impl` for
  half when the descriptor asks for it; double, int64 and 8-bit floating types fail as MIOpen's (rocBLAS 5 has no
  gemm_ex3). They serve the exported `miopen::CallGemm*`, the RNNs (`rnnocl.cpp`'s descriptors) and the convolution
  GEMM solvers (int8 problems as MIOpen's invokers: int8 in, int32 compute and output, then `CastTensor` into a
  float y). One deliberate difference: MIOpen 7.2.4's backward-data and backward-weights GEMM solvers
  (`GemmBwdBase`, `GemmWrwBase`) accept int8 tensors and their int8 GEMM writes int32 results into the int8 dx or dw
  (`gemm_v2.cpp:736-767`), past the tensor; here they do not apply to int8 problems, which the naive solvers take.
  The legacy and immediate calls check their tensors first as MIOpen's `ValidateTensors` does
  (`convolutionocl.cpp:698-772`). Attention's GEMMs are `mha_common.hpp`'s `rocblas_gemm_strided_batched_ex` with atomics off. The
  products are rocBLAS's, so they equal what rocBLAS gives for the same call, as on AMD; Tensile's internal order on
  AMD is the stated limit.
- **C++ interface** (`cxx.rs`, `cxx_api.rs`, `env.rs`). Besides the C API, the library exports what programs built
  against MIOpen's internals link, MIOpenDriver among them: the `miopen::` C++ functions the driver calls
  (`TensorDescriptor` constructors and getters, `DeriveBNTensorDescriptor`, `BuildReshaped4DTensorDescriptor`,
  `PoolingDescriptor`, `ConvolutionDescriptor` getters, `Handle::Finish`, `CallGemm`, logging helpers, `solver::Id`, the
  C++-linkage tensor getters), MIOpen's `MIOPEN_*` environment variable objects and SQLite's `sqlite3_api`, with the
  Itanium names and layouts of libstdc++ and of MIOpen 7.2.4's classes. Tensor, convolution, pooling and dropout
  descriptors start with MIOpen's own C++ object, which the C handle addresses, so `miopen::deref(desc)` reads and
  assigns them in place; a `TensorDescriptor` the program constructs in its own memory is a valid C handle too, as in
  MIOpen, where the handle is the object. Where MIOpen throws and the program does not catch, these print MIOpen's
  message and abort.
- **On cuDNN** where it has the operation with MIOpen's meaning: convolutions, floating-point tensor scale.
- **MIOpen's numerics** (`activation.rs`, `optensor.rs`, `softmax.rs`, `pooling.rs`, `lrn.rs`, `reduce.rs` on
  `kernels/ops_{activ,optensor,softmax,pool,lrn,reduce}.cu`, `numerics.rs`, `prec.cuh`). These operations run the
  algorithms of the kernels MIOpen 7.2.4's solvers pick, in their order and precision: half data computes in half
  where MIOpen's kernels do; parameters reach the kernels as MIOpen's host code converts them (half ones toward
  zero); OpenCL divisions are AMD's compiler's lowering for their 2.5-ulp precision (`divf`, half's `hdiv`), HIP's
  correctly rounded; expressions are fused where the kernels' compilers contract them. Activations use MIOpen's formulas and its Lite or generic addressing, with OpenCL's built-ins and
  division in float and half as MIOpen's kernels take them on gfx950 (`prec.cuh` on `amd_math.h`), so their results
  are bit for bit those of MIOpenNeuron.cl run through zlocm. Floating-point OpTensor
  picks MIOpen's kernel by shape and reproduces each kernel's form of `beta * C + op(alpha0 * A, alpha1 * B)`, and the
  generic HIP kernel's walk. Softmax uses MIOpen's thread count per row, its fold-then-halving trees and its
  attention-softmax path. One deliberate difference: MIOpen 7.2.4's softmax takes a tensor's first four lengths and
  strides as N, C, H, W and W's stride as 1 (`tien<4>`, `std::ignore`), so it reads past the descriptor for fewer
  than four dimensions, leaves out the rest of a longer tensor and addresses a strided W wrongly; here fewer
  dimensions are followed by ones, the dimensions between C and the last make H (refused with
  `miopenStatusBadParm` unless their strides make one dimension), W's stride is the descriptor's, and rows,
  lengths and positions past `int` are refused rather than wrapped. Pooling compares max in the data type and
  averages with MIOpen's divisors, writing
  MIOpen's index workspace, one index per element of y in the order of its lengths. One deliberate difference: MIOpen
  7.2.4's tiled kernels on strided NCHW/NCDHW tensors store each index at y's own offset and the backward reads it
  at dy's (`MIOpenPooling.cpp:240-251`, `MIOpenPoolingND.cpp:206-214`), past the `y.elements()` indices its
  workspace size holds where y has gaps, and at other places where dy's strides differ from y's; here the indices
  are always in that packed order, as MIOpen's naive and transposing solvers keep them. LRN slides MIOpen's running sums over channels or tiles, saves the scale in the
  workspace in the data type, and the backward reads it back. Reductions are the legacy composable kernel's thread,
  wavefront (64), block (256) and multiblock methods with their trees, partials and workspace size, in the
  descriptor's compute type, the L2 norm's squares fused into the sums where hiprtc contracts them (every square of
  the thread-wise kernel, a wavefront lane's first square into its sum with the second). The transform is
  SubTensorOpWithTransform's `mad` forms; set copies the value's bits. Bitwise agreement is out of reach for transcendental functions (ROCm's OCML against
  CUDA's) and for the hardware's approximate reciprocal, which is replaced by a correctly rounded one.
- **Convolutions** (`conv/`). Forward, backward data and backward weights, 1- to 3-dimensional (1-D as 2-D), grouped,
  transposed (MIOpen's transposed forward is cuDNN's backward data with the roles exchanged, and back), in any strides.
  A solution or algorithm is a cuDNN algorithm or MIOpen's direct naive convolutions (`kernels/conv.cu`), which need no
  workspace: a port of `naive_conv.cpp`'s non-packed kernels (double sums for float, half and bfloat16, wrapping int32
  for int8 with int8, int32 or float output, each in its kernel's loop order: channels outermost for NCHW and NCDHW,
  innermost for NHWC and NDHWC, batch then output positions for backward weights; `applyalphaBetaUpdate`, the first
  product fused as AMD's compiler contracts it) and of `fp8_naive_conv.cpp`'s for problems with an FNUZ float8 or
  bfloat8 tensor or a cast type (each element of a tensor with a cast type converted to it by `hip_float8.hpp`'s
  conversions, clipping, rounded as the descriptor's FP8 rounding mode says, stochastic with `draft_rng`'s bits of the
  element, the thread of MIOpen's launch and the seed; double sums in the layout's order; the sum converted to the
  written type). The kernel is the one `ConvDirectNaiveConvKernelName` names, by direction, layout (every tensor
  NCHW / NCDHW or NHWC / NDHWC, else MIOpen's "Unsupported layout") and types. Deliberate deviations, where MIOpen
  7.2.4's naive path is wrong (zlocm does what it means to do):
  - Tensors not packed are read and written where their strides say, the group's stride C's times C per group (K's
    for y and the filter). MIOpen's invokers take the stride left of C divided by the group count (N's for NCHW,
    W's for NHWC; `SplitStrideCtoGC`, `conv_direct_naive_conv.hpp`) and sort each stride array ascending
    (`MakeStrideArray`) before the kernels read them by position, so padding there reads other elements.
  - 8-bit floating and cast problems run. MIOpen's solver asks for `naive_conv_ab_nonpacked_*` and passes strides,
    alpha and beta while `fp8_naive_conv.cpp` defines `naive_conv_nonpacked_*` of packed 2-D NCHW only
    (`fp8_kern_types.h:61-63`), so `hipModuleGetFunction` fails (`hipoc_kernel.hpp:225-231`) and with it immediate
    mode, CompileSolution and every Find of such a problem (`PrepareInvoker` is outside `EvaluateInvokers`' try,
    `solver_finders.cpp:261-265`). zlocm runs them in every layout, dimension count and strides, with alpha and beta.
  - Within those: a tensor without a cast type is read as it is (`fp8_kern_types.h` defaults every cast type to
    float8, converting a float filter, say, against `miopenSetTensorCastType`'s meaning); the forward kernel's filter
    random bits come from the filter element (`fp8_naive_conv.cpp` reads the input at the filter's index); an 8-bit
    element's random bits are its own byte (`draft_rng` reads 4 bytes from it); a bfloat8 value cast to float8, or
    back, converts by value (`hip_float8.hpp`'s converting constructor rebuilds the source kind, keeping the bits);
    bfloat16 converts through float (`hip_f8(hip_bfloat16)` is declared, never defined).
  - 3-D int8 output runs (low byte of the int32 sum); `naive_conv.cpp` defines no such kernel, so MIOpen fails.
  Only the naive kernels take int8, 8-bit floating and cast problems and filters neither packed NCHW nor NHWC;
  where MIOpen has no solver the call is `miopenStatusUnknownError`. Solver ids are MIOpen 7.2.4's registry ids
  (`solvers.rs`, with each solver's name, primitive, algorithm and the directions its `IsApplicable` admits). The
  solvers a problem has are those MIOpen 7.2.4 applies on gfx950 (`conv/gfx950.rs`: `IsApplicable`, `IsDynamic`,
  `GetWorkspaceSize` and `GetWti` under gfx950's xdlops, wave64, the device's compute units and `MIOPEN_DEBUG_*`
  defaults):
  `fft`, the assembly Winograd `ConvBinWinoRxS<3,2>`, `<2,3>` and `ConvBinWinogradRxSf2x3g1` (its WTI from MIOpen's
  shader model), the naive, GEMM, assembly GTC NHWC and composable-kernel solvers; the OpenCL direct and older
  assembly, static-CK and MLIR solvers never apply there. The composable-kernel solvers search CK's instance lists
  (`conv/ck.rs` for the non-grouped ones; `conv/ck_table.rs`, generated from composable_kernel's instance lists by
  `crates/zlocm-dnn/gen/ck_instances.py`, and `conv/ck_grouped.rs` for the grouped ones and the fusion solvers'
  `Clamp`, bias-and-clamp and `ScaleAddScaleAddRelu` factories: each factory's instances in
  order, each device operation's `IsSupportedArgument` on the problem `CKArgs` poses): an instance supporting the
  problem decides `IsCKApplicable`, and the grouped backward-weights solvers' workspace is the most a supported
  instance's `GetWorkSpaceSize` gives (the two-stage instances' float result for half and bfloat16; which pipelined
  instances CK accepts also depends on the split-K it deduces from the compiled kernels' occupancy, AMD machine
  code, but no workspace does). The GEMM
  solvers take no 8-bit floating or cast tensors (MIOpen 7.2.4's rocBLAS 5.2.0 has no gemm_ex3). Without a find-db record `GetSolution` and its count are the
  immediate-mode fallback (`GetSolutionsFallback`; none with `MIOPEN_DEBUG_CONV_IMMED_FALLBACK=0`): TunaNet's ranking
  of the dynamic solvers that apply and fit (time 10 x rank; off with `MIOPEN_DEBUG_ENABLE_AI_IMMED_MODE_FALLBACK=0`)
  where the device's model loads (gfx950 uses `gfx942.tn.model` and `gfx942_metadata.tn.model`, as MIOpen's
  `GetModel`, other devices but gfx90a gfx908's; data files MIOpen ships in its system database directory, read from
  `MIOPEN_SYSTEM_DB_PATH` or `../share/miopen/db` beside the library; `conv/tunanet.rs` evaluates the frugally-deep
  network, checked against the test vectors in MIOpen's file) and takes the problem (2-D, NCHW or NHWC, equal
  strides and dilations, float, half or bfloat16), else the WTI's (time 10 / WTI); none is
  `miopenStatusNotImplemented`.
  Find (legacy and find 2.0) is MIOpen 7.2.4's `FindConvolution` over its databases (`conv/finddb.rs`, `db.rs`): in
  fast and hybrid find modes the best solution of the problem's find-db record, or without one the fallback's best,
  which hybrid modes do not take (but TunaNet's in the trust-verify modes, and any with
  `MIOPEN_DEBUG_FORCE_IMMED_MODE_FALLBACK`); the trust-verify modes, given no user record, time the system record's
  (or TunaNet's) solutions and keep them in the user find-db when the first is within `MIOPEN_VERIFY_TOLERANCE_PCT`
  (15%) of its recorded time (TunaNet's: faster than its second), else run normal Find (`VerifiedFDBSolution`); else
  normal Find, which uses the user find-db's record when the handle has prepared each of its
  solvers (a previous Find, compile or immediate run on that handle and network configuration) and otherwise runs
  and times every applicable solver whose workspace fits (`conv/solve.rs`; dynamic ones only in the dynamic hybrid
  and trust-verify modes; `MIOPEN_DEBUG_FIND_ONLY_SOLVER` restricts them), storing every result unless a solver was left out for want of
  workspace (`MIOPEN_FIND_CONV_INSUFFICIENT_WORKSPACE_ALLOW_FINDDB_UPDATE` stores them anyway); with
  `MIOPEN_DEVICE_ARCH` set it evaluates nothing, as MIOpen's `EvaluateInvokers`. Results are the
  best of each algorithm class, by time, and Find registers each on the handle, as MIOpen's invokers:
  `miopenConvolutionForward` and the backward runs use that choice alone (no fallback; `miopenStatusUnknownError`
  when no Find ran for the problem on the handle) and refuse alpha and beta other than 1 and 0 in 2 dimensions
  (`miopenStatusNotImplemented`, `ValidateAlphaBeta`). In 3 dimensions they apply them, a deliberate deviation:
  MIOpen 7.2.4 keys the invoker by a network config that ends in the alpha-beta case (`GetAlphaBetaCaseStr`,
  `problem_description.cpp:210`) while Find registers it under the default case, so other alpha and beta find no
  invoker (`miopenStatusUnknownError`), and alpha 0 with beta not 0 throws (`miopenStatusInvalidValue`). `MIOPEN_FIND_ENFORCE` makes every mode normal; `DB_CLEAN`
  (or the handle's `DbClean` tuning policy, which overrides it) removes the found solvers' entries from the user
  perf-db; zlocm's solvers have no tuning, so search and update change no perf-db. Immediate mode counts and
  returns the find-db record's solutions (valid, applicable, by time), else the fallback's. Workspace queries
  return, as `ConvolutionDescriptor::GetWorkSpaceSize`, the fallback solver's need in the fast mode and otherwise the
  most any solver Find would evaluate needs (dynamic ones only in the dynamic hybrid mode). Immediate and `CompileSolution` take any convolution solver of the
  direction (another direction or primitive is `miopenStatusBadParm`, as MIOpen's). What a solver runs on: the naive
  ones on the naive kernels; the GEMM ones (`GemmFwd1x1_0_1`, `GemmFwd1x1_0_2`, `GemmFwdRest`, `GemmBwd1x1_stride1`,
  `GemmBwd1x1_stride2`, `GemmBwdRest`, `GemmWrw1x1_stride1`, `GemmWrwUniversal`) as their invokers (`conv/gemm.rs`):
  the GEMMs on rocBLAS with `CreateGemm*Descriptor*`'s descriptors, the convolution's deterministic attribute and the
  direction's FP16 alternate implementation, and the copies (im2col, `transpose_NCHW2CNHW` / `CNHW2NCHW`) and
  `MIOpenCol2Im{2,3}d.cpp`'s col2im (float sums, half and bfloat16 clamp) as zlocm kernels (`kernels/conv_gemm.cu`;
  deliberate deviation: int8 `GemmFwd1x1_0_2` puts its int32 output at the next whole element past the doubled
  transposed input, its workspace 2 bytes larger when N C pixels is odd, where MIOpen's output overlaps the input's
  last 2 bytes while the GEMM reads them);
  float, half and bfloat16 (double fails in rocBLAS, as MIOpen's), alpha 1 and beta 0, else cuDNN's GEMM-class
  algorithms; `fft` on zlocm's port of
  `MIOpenConvFFT.cl` (`kernels/conv_fft.cuh`, generated from the OpenCL file by mechanical substitutions: one module
  per image size, direction and complex-GEMM variant, the sizes MIOpen compiles in passed as a kernel argument, and
  the lanes a branch leaves out passing its barriers as AMD's per-wavefront barrier lets them; the seven launches,
  their shapes and the workspace layout of `fft::GetSolution`; alpha 1 and beta 0, else cuDNN's FFT algorithms). Its
  float arithmetic rounds as MIOpen's comgr build of the OpenCL does (no fast math, denormals kept, clang contracting
  a multiply into the add or subtract of the same expression): `kernels/conv_fft_prelude.cuh` makes each rounding
  explicit, and the tests compare it bit for bit with the same source compiled for the CPU
  (`tests/integration/cpu/`, linked into the test binaries by the crate's build script). The 7×7 backward-data
  transform addresses each weight filter separately. MIOpen 7.2.4 uses one base for a group of 16 transposed filters,
  which can read past the weight buffer when the output channel count is not a multiple of 16. The 27×27 transform
  uses the general complex GEMM when the reduction has a partial group of 16 channels, which MIOpen 7.2.4 drops.
  The composable-kernel
  solvers (128, 129, 137, 138, 140, 141, 155, 156) on zlocm's port of the CK instance each selects without tuning
  (`conv/ck.rs`, `conv/ck_ai.rs`, `kernels/conv_ck.cu`; float, half, bfloat16 and int8, no cast tensors: MIOpen's
  138, 140 and 156 take them, lacking the others' `IsTensorsCasted` check, and ignore the cast types (`CKArgs`), a
  deliberate deviation that leaves those problems to the naive solvers; alpha 1 and beta 0, and the 3-D solvers' Scale and Bilinear lists for other alpha and beta, else cuDNN's
  implicit-GEMM algorithms). The
  non-grouped ones take the first supported instance in the factory's order. The grouped ones take what
  `HeuristicInit` takes: in 2 dimensions KernelTuningNet (`ai::tuning::ModelSetParams` on the solver's encoder and
  decoder, LSTMs `conv/tunanet.rs` evaluates as frugally-deep does; gfx950 uses gfx942's files) narrowing the valid
  instances by their type strings' parameters, backward weights also choosing split-K; in 3 dimensions the forward
  solver's index override and fixed choices for half and bfloat16, then candidate selection (each valid instance,
  with each split-K the solver accepts for backward weights, scored by the dot product of the problem's and the
  instance's encodings, `std::sort` of libstdc++ ordering ties); the first valid instance with split-K 1 when the
  models are off (`MIOPEN_DEBUG_*_AI_HEUR=0`), missing, fail (a candidate the metadata cannot encode stops candidate
  selection) or for int8. The port computes CK's GEMM of the convolution (backward data one GEMM per filter phase,
  positions no tap reaches 0; the GEMM's K padded to whole blocks with zeros) with each output element summed in the
  order CK's blockwise XDL GEMM gives it, the same for every pipeline version and scheduler (K blocks in turn; in a
  block the MFMA lane groups' consecutive runs, `KPack` values a lane per MFMA call and the MFMA's lane groups in turn
  within each, 2 lane groups for 32 x 32 MFMAs and 4 for 16 x 16; one fused multiply-add per product in an MFMA's k
  order, as zlocm-ptx's translation of `v_mfma_f32_*` computes it, `crates/zlocm-ptx/src/mfma.rs`), then one
  conversion to the type. int8 sums exactly in 32 bits and keeps the low byte. Backward weights with split-K above 1
  sum each K batch (CK's partition: equal batches of whole blocks, the explicit GEMM's `KRead` lengths) from zero and
  meet as the instance stores: the one-stage instances add each batch's converted sum atomically onto the zeroed
  weights (the Xdl instance also without split-K), the two-stage ones add float sums into the zeroed workspace and
  convert once, the multiple-D ones the same, then the alpha-beta operation. On AMD the atomic adds land in the
  order the work-groups arrive, which varies from run to run with three or more batches (nondeterministic on AMD
  too); the port adds them in batch order, one of the orders AMD can produce. Scale and Bilinear apply CK's
  element-wise operation to the sum converted to the type (half in half arithmetic, the bilinear form one fused
  multiply-add; int8 through `v_cvt_i32_f32`'s truncation), except the forward bfloat16 Scale, which scales the float
  sum. AMD documents no internal summation order for MFMA: the port matches gfx950 bit for bit as far as zlocm-ptx's
  model of MFMA (sequential, each product fused and rounded in k order, inputs and denormals exact) matches the
  hardware.
  The assembly solvers, Winograd RxS (`conv/wino.rs`: `ConvBinWinoRxS<3,2>`, `<2,3>`, `ConvBinWinogradRxSf2x3g1`)
  and the GTC NHWC implicit GEMMs (`conv/gtc.rs`: forward, backward data and weights), run MIOpen's own kernels
  (`conv/asm.rs`): `asm/gfx950.zst`, generated by `cargo xtask gen miopen-asm`, holds every gfx950 code
  object of theirs (the V30 `Conv_Winograd_v30_3_1_*.s` shaders and every `igemm_*_gtcx35_nhwc_*.s`), each source
  with its `.include`s inlined as MIOpen's build embeds it and assembled by ROCm 7.2.4's comgr as
  `comgr::BuildAsm` does, with the solution's options and defines. They load through the process's HIP runtime
  (`hipModuleLoadData`; zlocm-hip translates the machine code to PTX with zlocm-ptx, MFMA included) and launch with
  `hipExtModuleLaunchKernel`, MIOpen's work-item sizes and one argument buffer laid out as `OpKernelArg`s. Winograd
  takes `GetSolution`'s arguments (the V30 shader's flags, strides and roles per direction, `n_groups` from
  `GetBestNGroupParam` or the device's compute units); GTC takes its default performance config (`HeuristicInit`
  over the config lists and macro tiles of `conv/gtc_table.rs`, generated by `cargo xtask gen miopen-gtc`)
  and its invoker's steps: the output, or the float buffer half and bfloat16 accumulate in when the GEMM's K is split
  across workgroups, cleared; NCHW tensors copied to and from NHWC in the workspace (MIOpen's batched transposes,
  plain copies); the kernel; `CastTensor` of the float buffer (half rounded to nearest even, forward clamped at
  65504; bfloat16 by `float_to_bfloat16` with RNE). Split kernels add with atomics in the order workgroups arrive,
  as on AMD. Without a HIP runtime with those functions the solvers run as the others below. Every other solver
  runs on a cuDNN algorithm of its class that fits the workspace (implicit GEMM: precomputed then implicit; Winograd:
  fused then nonfused; FFT: FFT then tiled), else the naive kernels. FP32 never uses TF32, as MIOpen's results would not.
- **Databases** (`db.rs`). The files are MIOpen 7.2.4's, as its shipped build keeps them (text perf-db, find-db
  caching on): the user find-db `<user db>/<basename>.HIP.3_5_1_dabb6df2b9.ufdb.txt` and perf-db `...udb.txt`
  (`MIOPEN_USER_DB_PATH`, default `~/.config/miopen/`, `~` expanded as `ExpandUser`), the system find-db
  `<system db>/<basename>.HIP.fdb.txt` read only (`MIOPEN_SYSTEM_DB_PATH`, default `share/miopen/db` beside the
  library's directory; ROCm 7.2.4 ships none for gfx950). The basename is the device's `DbId` (`gfx950`,
  `MIOPEN_DEVICE_ARCH` and `MIOPEN_DEBUG_ENFORCE_DEVICE` apply) and its compute units (`_N` up to 64, else
  hexadecimal): the `ZLOCM_ARCH` profile's (gfx950: 256, `gfx950100`), else the GPU's multiprocessors. Keys are
  `conv::ProblemDescription`'s `Serialize` (find-db) and `VisitAll` (perf-db), 1-D problems keyed as the 2-D ones
  zlocm runs (MIOpen keys none); a find-db entry is `solver:time,workspace,algorithm` with the time as `%g`, a
  record's entries in the order of libstdc++'s `unordered_map` (`stdhash.rs`). A line is replaced through a
  temporary file under `miopen-lockfiles/<file>.lock` (an `fcntl` write lock and a process mutex); a process reads
  a user database once and again only when `<file>.time` records a later write (`RamDb`), each write recording the
  `steady_clock` time there. Fusion plans have their own find-db (`...HIP.3_5_1_dabb6df2b9.fusion.ufdb.txt`,
  system `<basename>.HIP.fusion.fdb.txt`); the system find-db's path is decided once per process by whichever asks
  first, as MIOpen's function-local static. `MIOPEN_DEBUG_DISABLE_FIND_DB` turns the find-db off. No kernel cache
  (`.ukdb`) is read or written: zlocm compiles no kernels at run time (cuDNN's and its own are built, MIOpen's
  assembly kernels assembled ahead of time into `asm/gfx950.zst`), so there is nothing to cache; so
  `MIOPEN_DEBUG_DISABLE_SQL_WAL`, which only sets the SQLite kernel cache's journal mode, has nothing to apply to.
- **Find 2.0** (`find.rs`, `ops_find.rs`). Problems hold copies of their operator descriptors and tensors by
  argument id; fused problems propagate descriptors as MIOpen's. Convolution problems find and benchmark cuDNN's
  algorithms and the direct kernels; softmax problems have `AttnSoftmax` and `Softmax` where they apply, attention
  problems one solution; activation, bias and batch normalization problems alone are `miopenStatusNotImplemented`
  in Find and Run, as MIOpen's (`Problem::FindSolutions`, `Solution::Run`); fused problems have one solution per
  applicable fusion solver (`FindFusion`), none when no solver takes the chain.
  Solutions save and load as MIOpen 7.2.4's (`miopen_ser.rs`): nlohmann's `to_msgpack` of the solution's JSON, the
  problem's tensors in the order of its `unordered_map` (so a solution loaded and saved again lists them reordered,
  as MIOpen's), the solver's registry name (`INVALID_SOLVER_ID_<id>` for an id MIOpen does not know), time,
  workspace and `perf_cfg`. A loaded solution keeps its `perf_cfg` and its kernels and code objects; the kernels are
  not run (a convolution solver runs the cuDNN algorithm it stands for, else its class's fastest fitting the
  workspace given, else another, else the direct kernels), and a solution loaded with kernels does not save again
  (`miopenStatusInvalidValue`, as MIOpen's). zlocm's solutions carry no kernels, with or without
  `miopenSetFindOptionAttachBinaries`: they have no AMD code objects, and NVIDIA binaries in their place would make
  MIOpen fail to load them. Same and Valid padding modes load and run with the pads as given, as MIOpen computes.
  Find's softmax, attention and fusion solutions carry MIOpen's solver ids (`Softmax`, `MhaForward`,
  `ConvCKIgemmGrpFwdBiasActivFused`, `ConvBinWinogradRxSf2x3g1Fused`, `BnFwdInferActivationFused`, ...).
- **Fusion plans** (`fusion.rs`, `fusion_db.rs`). Compiling follows `FusionPlanDescriptor::Compile`: the solver
  compiled before for the plan's network configuration on the handle; else in fast and hybrid fusion find modes
  (`MIOPEN_FIND_MODE_FUSION`, fast by default; normal under `MIOPEN_FIND_ENFORCE`) the fusion find-db record's
  fastest entry, or without one (fast mode only) the immediate fallback's choice below; else normal Find, which
  times each applicable solver without workspace (those needing one left out, the record then not stored unless
  `MIOPEN_FIND_CONV_INSUFFICIENT_WORKSPACE_ALLOW_FINDDB_UPDATE`), stores the record under the plan's key and compiles
  the first solution in MIOpen's finder order. A record naming a solver that does not take the plan is
  `miopenStatusUnsupportedOp`. A plan compiles when a fusion solver MIOpen 7.2.4 applies on gfx950 takes it,
  else it is `miopenStatusUnsupportedOp` (an empty plan `miopenStatusUnknownError`): batch normalization inference,
  training or backward with an activation (`Bn*ActivationFused`); convolution (+ bias) + RELU, CLIPPEDRELU or CLAMP
  in NCHW or NHWC, half, bfloat16 or float (`ConvCKIgemmGrpFwd(Bias)ActivFused`); convolution + z + bias + RELU in
  NHWC (`ConvCKIgemmFwdBiasResAddActivFused`); float NCHW convolution + bias and/or RELU or LEAKYRELU within the
  Winograd shader's limits (`ConvBinWinogradRxSf2x3g1Fused`), each with MIOpen's `IsApplicable` conditions and
  `MIOPEN_DEBUG_*` switches; the CK ones when an instance of their factory supports the problem
  (`CheckCKApplicability`: CK's `Clamp` and bias-and-clamp lists in the forward lists' order, the bias's D tensor
  keeping the large-tensor instances out; the 3-D-only `ScaleAddScaleAddRelu` list, a 2-D problem taken as depth 1,
  where MIOpen's `CKArgs` leaves its strides shifted and one unset). Conv + bias + batch norm chains
  (`ConvOclDirectFwdFused`, whose `ConvOclDirectFwd` runs on gfx8, gfx90 and gfx103 only), `ConvCKIgemmFwdBiasActivFused`
  (gfx908, gfx90a and gfx942 only) the other Winograd solvers and `ConvBiasActivAsm1x1U` (applicable where `ConvAsm1x1U` is: gfx90x
  only) are not applicable on gfx950. `SetConvAlgo` selects nothing (every fusion solver is of the fusion primitive), the workspace size
  ignores the algorithm, and the plan direction is never read, as MIOpen's. The CK solvers run the instance they
  select (`HeuristicInit`: the factory's first supporting the problem, `conv::ck_grouped::fused`) on zlocm's port of
  CK's grouped forward instances (`conv::ck::run_fused`, `kernels/conv_ck.cu`) with the instance's output operation:
  `Clamp` (the bounds `GetOutElementOp` makes of the activation: RELU up to the type's `NumericLimits::Max`, 65535
  for bfloat16; bfloat16's on the float sum), `AddClamp` (the bias a D tensor; half's added and compared in half) or
  `ScaleAddScaleAddRelu` (z and the bias D tensors, float for int8; the convolution's alpha and z's); the port reads
  NCHW problems in place, so they need no workspace. Deliberate deviation: MIOpen transposes them into the workspace,
  fails without one (`miopenStatusInvalidValue`, so `miopenExecuteFusionPlan` cannot run such a plan) and overruns
  the size `miopenFusionPlanGetWorkSpaceSize` reports (the convolution's, not the transposes').
  The Winograd solver runs MIOpen's Winograd kernel with its bias and activation flags (as the assembly
  solvers above, `conv::wino::run_fused`; without a HIP runtime, as the convolution, cuDNN or the direct kernels,
  then bias and activation in place), the convolution's alpha and beta never read; batch normalization runs
  MIOpen's fused kernels (below). `miopenConvolutionBiasActivationForward` is MIOpen's plan of convolution, z, bias
  and activation: ReLU only (`miopenStatusNotImplemented` otherwise), NHWC only (a null z read as zeros).
- **Batch normalization** (`batchnorm.rs`, `bn_select.rs`, `kernels/ops_bn.cu`). MIOpen 7.2.4's kernels as gfx950
  runs them, ported to CUDA operation for operation, and its choice of them. The solvers are those
  `ocl/batchnormocl.cpp` tries: `BnFwdTrainingSpatial`, `BnFwdTrainingPerActivation`, `BnBwdTrainingSpatial`,
  `BnBwdTrainingPerActivation`, `BnFwdInference` (7.2.4 has no applicable CK batch-norm solver: `BnCKFwdInference`,
  `BnCKBwdBackward` and `BnCKFwdTraining` are removed registrations). The spatial ones take the first kernel id of
  `HeuristicInit` (`batchnorm/common_spatial.hpp`: `UseMultiple`, `DefaultConfigSpatialSingle` and
  `DefaultConfigSpatialMultiple`, `GetLocalConfigNHWC` with `0.6 * compute units`, `IsSpatialMultipleApplicable`,
  `GetStashMethod`); 7.2.4 ships no tuned batch-norm configurations, and tuning is not done. Variants: 0 (a work-group
  per channel over hw-long segments), 1 (the HIP kernel for training, the OpenCL one for backward: strides over
  N * HW, NCHW four at a time, including MIOpen's tail offsets), 3 (a thread per plane position looping over N), 2
  (several work-groups per channel: MeanVariance, FinalMeanVariance and Norm, or DScaleDBias, FinalDScaleDBias and
  DX, with MIOpen's stash of partial sums in y or dx, methods 0, 1 and 2); the per-activation and inference kernels.
  Reductions are MIOpen's: `gcn_reduce2` (each 64-lane wave's DPP tree, emulated in shared memory, then the waves'
  sums in order) or `lds_reduce2_2d`'s halving tree; fused multiply-adds where AMD's compiler forms them (`mad`, and
  `a * b + c` within one expression), float division as OCML's 2.5-ulp sequence where the kernel divides at run
  time, float rsqrt as OCML's (denormal scaling around v_rsq_f32) and the double rsqrt of the backward and
  per-activation statistics as OCML's v_rsq_f64 and Newton step; half rounded to nearest even and bfloat16 by MIOpen's
  `float_to_bfloat16`. v_rsq_f32, v_rsq_f64 and v_rcp_f32 are taken as zlocm's translator takes them (the exact value
  rounded once), which the hardware's 1-ulp instructions need not match. Fusion plans (`bn_fused.rs`, `bnf_*`) run
  the kernels of MIOpen's `BnFwdInferActivationFused`, `BnFwdTrgActivationFused` and `BnBwdTrgActivationFused`
  (`MIOpenBatchNormActiv*.cl`) as those solvers pick them: spatial training variant 1 above 1024 positions per
  plane, 3 above 512, else 0; backward the same but variant 1 also above 512 when N is 32 or more; per-activation
  training, backward and inference per feature; float, or half with float arithmetic (FPMIX), the activation's
  parameters converted as the invokers convert them (half by `half_float`, toward zero), every MIOpenNeuron mode. They differ
  from the plain kernels: no variance clamp, training variant 1 four-wide only from 4096 positions and reading across
  the plane's end as MIOpen's does, backward from the saved statistics with the activation's y as given. The
  activations' exp, log, tanh and pow and OpenCL's division are amd_math.h's ports of ROCm 7.2.4's ocml and LLVM
  lowerings, so every result is MIOpen's kernel's run through zlocm, bit for bit. Double data, which the plans are
  not documented for and the kernels define no `_FLOAT` for, fails to compile (`miopenStatusUnknownError`). One
  deliberate difference: MIOpen 7.2.4 fails to build three documented kinds of plan (`use-fusion-api.rst`: batch
  normalization and activation for FP32, FP16 and BFP16, all modes, all activations), which zlocm builds as the
  sources intend: bfloat16 data (the solvers define only `MIOPEN_USE_FP16` or `MIOPEN_USE_FP32` and pass no
  activation parameters for it; here batchnorm_functions.h's `MIOPEN_USE_BFPMIX`, float arithmetic, the parameters
  `miopen::bfloat16`, rounded to nearest even, results by `float_to_bfloat16`), the forward CLAMP (the dispatch calls
  an undefined `ActivationFunction_ClampU`; here `ActivationFunction_Clamp`, max(alpha, min(beta, x))), and backward
  per activation (`MIOpenBatchNormActivBwdPerAct.cl:141` reads dy through an undefined `FLOAT2FLOAPREC`; here
  `FLOAT2FLOATPREC`, the kernel otherwise MIOpen's, in work-groups of 64 or 256 along the plane). No workspace and no allocation. MIOpen's checks in its order: null buffers, dimension counts, types, an
  unpacked x in training, fewer than 3 dimensions and scaling factors other than 1/0 are `miopenStatusBadParm`
  (training's factors `miopenStatusUnknownError`); double data, 3-D problems (but per-activation training) and
  other activations have no solver (`miopenStatusNotImplemented`), except a spatial backward with H * W = 1, which
  MIOpen's `BnBwdTrainingPerActivation::IsApplicable` takes (its kernel would write C * H * W gradients past H * W =
  1, refused here).
- **RNNs** (`rnn.rs`, `rnn/`). MIOpen's own algorithm (`ocl/rnnocl.cpp`), not cuDNN's RNN: the packed forward
  (training and inference), backward data and backward weights are transcribed step for step (`rnn/fwd.rs`,
  `rnn/bwd.rs`) on MIOpen's parameter layout (all matrices, then all biases; gates i, f, o, g and z, r, n), with
  MIOpen's GEMMs on rocBLAS (`rocblas.rs`, `CallGemm` with `rnnocl.cpp`'s descriptors) and its OpTensor, activation and LSTM
  cell steps as zlocm kernels (`kernels/rnn.cu`, float arithmetic for half). Workspace and reserve hold what MIOpen's
  hold, at MIOpen's offsets and of MIOpen's sizes (`rnn.cpp`: main workspace, the rocBLAS reduction's, the padded and
  sequence-tensor conversions' temporaries, `roundedDynamic`'s), so backward weights reads what backward data left.
  The legacy path reads the first three lengths of hidden-state descriptors, including descriptors PyTorch pads with
  trailing dimensions. Inter-layer dropout is MIOpen's (`dropout_apply`: XORWOW states, masks in the reserve). The bias gradient is
  `ReducAddBias` by `MIOPEN_RNNWRW_REDUCTION` (0 the squashed OpTensor, 1 ReduceTensor, 2 `CallGemm` of a row of
  ones, 3 `rocblas_sgemv`). One deliberate difference: MIOpen 7.2.4's legacy code, given a null hx, leaves the
  hidden bias out of each direction's first-step rows in the forward and out of its gradient
  (`ocl/rnnocl.cpp:1699-1816`, `:3178-3297`, `:6244-6361`), so a null hx is not the zero initial state its API
  documents and its own modular solvers compute; here the hidden bias goes to every row and its gradient sums every
  row, with hx null as with hx zero.
  The unidirectional linear LSTM takes MIOpen's other solvers where `rnnocl.cpp` and `rnn/selector.cpp` pick them
  (`rnn/modular.rs`, streams and events in `rnn/ms.rs` as `MultiStreamController`'s): `RNNForwardMS` (default
  algorithm, more than one layer, without dropout, 32 steps or more or `MIOPEN_RNNFWD_EXP`) for inference and
  training, its spiral or old master-slave dispatch over the pool's streams; the modular solvers (default or
  rounded-dynamic algorithm without dropout) for training, backward data and backward weights, single-stream,
  multi-stream (`MIOPEN_RNNBWDMS_EXP`, `MIOPEN_RNNBWMS_EXP`, 32 steps or more) or dynamic (rounded-dynamic, or
  `MIOPEN_RNN_DYNAMIC_FORCE`: the steps of the rounded-up virtual length, x and y padded in the workspace), with
  their layouts (6 H per row and layer, the activated cells after), their GEMM chunks and their bias reduction on
  2D tensors (`MIOPEN_RNNWRW_REDUCTION` 1 ReduceTensor; 0, 2 and 3 as the legacy code's `ReducAddBias`). These add
  both biases to every row. Deliberate deviations, each a MIOpen bug: MIOpen's modular bias reduction fails for 0
  (OpTensor refuses the 2D squash, `miopenStatusUnknownError`) and reduces nothing for 2 and 3 (bias gradients 0);
  in `RNNForwardMS` layer 0's second chunk of input GEMMs (stream 2) accumulates onto the biases stream 1 adds, and
  the other layers' first chunks onto biases stream 2 adds, with no event between them, where zlocm records the
  two missing events (stream 2 waits for layer 0's biases; every dispatch stream waits for stream 2's stage 0), the
  order MIOpen's calls intend; with one chunk of steps MIOpen's spiral dispatch never writes layer 0's hy and cy,
  zlocm writes them; MIOpen's modular solvers ignore a failed `CallGemm` (`miopenStatusNotImplemented` with no GEMM
  backend) and go on, where zlocm's fail the call with its status; where MIOpen indexes past its streams (`MIOPEN_RNN_MS_STREAM_CNT` below what a dispatch uses),
  zlocm fails with `miopenStatusInternalError`. Padded legacy IO and sequence tensors other than sequence-major
  packed go through the workspace as MIOpen's converters do (samples sorted longest first, hidden states reordered).
  MIOpen's refusals hold: null data, hidden-state descriptors of differing ranks, outputs other than hidden size
  times directions, `miopenRNNroundedDynamic` outside the unidirectional linear-input LSTM without dropout when
  training, a workspace or reserve smaller than the sizes reported (`miopenStatusUnknownError`; the sequence-tensor
  calls ask for the training reserve's size even for inference, as MIOpen's do).
- **Dropout** (`dropout.rs`, `kernels/ops_dropout.cu`). MIOpen 7.2.4's: the states are rocRAND XORWOW states (40
  bytes, 16384 of them) as `InitKernelStateHIP` makes them with `rocrand_init(seed, id, 0)` (rocRAND's own device
  header, vendored by zlocm-rand), and `DropoutKernel`'s walk over the tensors squashed to 5 dimensions decides which
  state draws which element's mask; the states never advance, the mask is one byte per element in the reserve space.
  Kept elements are `x * (T)scale` in x's type (half by half, double by the float scale widened, int8 and int32 by
  the scale truncated); bfloat16 and the 8-bit float types, which the kernel names no type for, fail to build
  (`miopenStatusUnknownError`). Two deliberate differences: MIOpen 7.2.4 reads two elements per index where the
  squashed third length is even (`dropoutocl.cpp:256`, `RD_BLCK` 2) while decomposing the index one element at a
  time, so neighbouring threads race on the same elements and the tensor's last part is never written; here every
  index is one element, as MIOpen's walk is for an odd third length. And it builds the kernel with float arithmetic
  for every type but half, reading double, int8 and int32 data as floats; here each runs in its own type.
- **CTC loss** (`ctc.rs`, `kernels/ops_ctc.cu`). MIOpen 7.2.4's checks, workspace size and layout (lengths, offsets,
  repeats and labels as ints, then log-probabilities, forward variables and backward rows), the host arrays in one
  copy into the workspace, the log-softmax by the library's softmax, and a port of `CTCLossGPU`: float accumulating
  the gradient by atomic log-add-exp, half by MIOpen's two-thread path in half arithmetic; without the softmax layer
  the input is taken as log-probabilities, as MIOpen's kernel takes it. Labels in device memory (beyond MIOpen, which
  reads host memory) are read back first. One deliberate difference: MIOpen 7.2.4's `CTCLossGPU` mishandles an
  empty label sequence (the backward start indexes the position before the first as an unsigned offset, reading and
  writing far outside the workspace and gradient, the forward start reads a label slot it never wrote, and the loss
  takes the previous step's forward variable as a second final state), reads before its forward variables for a
  sequence of no input steps and leaves that loss unwritten, leaves the gradient past each input length as it was,
  accumulates the float gradient at the probabilities' strides (`MIOpenCTCLoss.cl:376`: a strided gradient tensor,
  or one beside the softmax's packed output, takes the sums at the wrong elements), and accepts negative label ids
  (`ctc.cpp:80`, `ocl/ctcocl.cpp:93`: rows read before each step's); here an empty sequence starts and ends at its
  one position, no input steps give loss 0, the gradient past each input length is 0, the gradient is addressed by
  its own strides, and negative label ids are refused as ids past the classes are.
- **Device math** of the kernels ported from MIOpen's OpenCL ones (`crates/zlocm-kernels/cu/amd_math.h`, beside
  rocRAND's): OpenCL's float and half built-ins as MIOpen 7.2.4 builds them through comgr (`-cl-std=CL2.0 -O3`, no
  `-cl-fast-relaxed-math` or `-cl-denorms-are-zero`, `src/comgr.cpp:170-196`) for gfx950: `exp`, `log`, `exp2`,
  `log2`, `sqrt` as LLVM's lowerings, `rsqrt`, `tanh`, `pow`, `expm1`, `log1p`, `erf` (and half `exp`, `log`, `tanh`,
  `pow`, `rsqrt`) as ROCm 7.2.4's ocml code, float and half division as LLVM's OpenCL sequences, operation for
  operation, with the instructions AMD does not specify (v_exp_f32, v_log_f32, v_rcp_f32, v_rsq_f32, v_sqrt_f32,
  v_rsq_f16) in the translator's PTX (its unit test `amd_math_copy_is_the_translation` compares the text), so a port
  gives the bits MIOpen's real kernel gives run through zlocm. `tests/integration/common/ocml.rs` is the same on the
  CPU, for the tests' references.
- **Own kernels** (`kernels/*.cu`, compiled by nvcc at build time) for what cuDNN lacks or computes differently: the
  operations of MIOpen's numerics, batch normalization, dropout and the CTC loss (above), the newer operations (layer,
  T5, add-layer and group normalization, cat, getitem, RoPE, PReLU, GLU, kthvalue, margin losses, reductions, the fused
  Adam and AdamW variants; PReLU backward through MIOpen's workspace and reductions), and multi-head attention
  (`mha.rs`; GEMMs on rocBLAS as `mha_common.hpp`'s, the backward's on the handle's pool streams with their own
  rocBLAS handles as MIOpen's invoker runs them, except that the pool streams first wait for the root stream's
  earlier work, a deliberate deviation: MIOpen's start without, racing the row dot and the caller's writes): forward
  and backward in float only, as MIOpen 7.2.4's solvers
  take without `USE_ROCBLAS_EX3` (its library imports no `rocblas_gemm_ex3`: fp8 problems and attention graphs have
  no solution; MIOpen has no half or bfloat16 attention solver), MIOpen's workspace sizes, dropout reproducing MIOpen's generator (rocRAND XORWOW
  in its wave64 layout, skip-ahead matrices in the kernel module). One deliberate difference: MIOpen 7.2.4's attention
  kernels subtract the bias where its own reference adds it (`test/gtest/mha_helper.hpp:398-401`, `:444-446`:
  `QxK * descaleQ * descaleK + bias`), past 256 scores a row (`SoftMaxCommon`) put it into the row maximum only,
  scaled, and leave it out of Z and P (`MIOpenSoftmaxAttn.cpp:395-436`), ignore it in the backward, which recomputes
  P without it, and ignore the documented causal mask (`miopenMhaMaskCausal`, stored by `solution.cpp`, read by no
  solver); here the bias is added after the descales in every path of both directions (the backward takes it, as
  `solution.cpp` accepts it in either direction), and the causal mask, given in either direction, takes the scores
  past each row's own position out of the softmax (0 in P and dS, their dropout numbers still drawn). Each takes what MIOpen 7.2.4's solvers take and reads tensors as its kernels do: layer
  normalizations need the tensors MIOpen's `IsAllPacked` checks packed and walk x in its memory order (an NHWC x in its
  layout past `normalized_dim` 1, as MIOpen's STRIDE; on a CK device, `ZLOCM_ARCH` or gfx950, float x of rank 2 or 4
  normalized from dimension 1 with over 32 rows takes Composable Kernel's arithmetic), sum and product reductions run only what SumForward and ProdForward take (one
  type, contiguous, not the last dimension, not a problem MIOpen leaves to ROCm's PyTorch), activations read all-packed
  tensors in memory order at any rank and take alpha 1 and beta 0 only (`miopenStatusUnknownError` otherwise), Adam
  takes every float, half, double, int8 and int32 pairing MIOpen's kernel compiles and reads the gradient scale and
  the found-inf flag in their descriptors' types (int32 and a one-byte bool without one; a deliberate difference:
  MIOpen 7.2.4's kernels read `int32_t*` and `bool*` whatever the descriptors say, so a float scale divides by its
  bits and an int32 flag of 256 or a float 1.0 reads as unset). The newer operations' workspace
  queries answer MIOpen's sizes (its compute units are `MIOPEN_DEVICE_CU`, else the device's multiprocessors); integer
  OpTensor follows MIOpen's HIP kernels (int arithmetic, factors truncated as its x86 host does), int8 refused where
  MIOpen's solver is an OpenCL kernel, which does not build for `int8_t`; transform flattens x and y consistently to at
  most 5 dimensions. One deliberate difference: MIOpen 7.2.4's normalization kernels address every tensor at x's
  memory offsets and in x's type whatever its descriptor says (MIOpenLayerNorm.cpp, MIOpenGroupNorm.cpp,
  MIOpenT5LayerNorm.cpp; a y, dy or dx of another layout is written transposed, a weight read in x's memory order,
  mean and rstd stored in the rows' memory order, `forward_groupnorm.cpp` writing mean and rstd in x's type); here
  every tensor is read and written at its own strides, element for element of x's logical index, and tensors of
  another type than the data are refused (`miopenStatusBadParm`). One deliberate difference: MIOpen 7.2.4's Composable
  Kernel layer normalization (`forward_layernorm2d_ck.cpp:95-117`, `forward_layernorm4d_ck.cpp` likewise) applies
  weight and bias under `MIOPEN_ELEMENTWISE_AFFINE`; here that mode normalizes alone on every path. One deliberate
  difference: MIOpen 7.2.4's soft-margin loss and PReLU backward view tensors past five dimensions through
  `get_inner_expanded_tv<5>` (`tensor_view_utils.hpp:36-60`: the first five lengths and strides, the first index
  running over every element), reading and writing the wrong elements and past the tensor even when it is packed;
  here each element is addressed by its own index at any rank, and getitem, whose kernel has five dimensions,
  refuses more (`miopenStatusBadParm`). One deliberate difference: MIOpen 7.2.4's getitem backward
  (`MIOpenGetitem.cpp`, `backward_getitem.cpp`) leaves an out-of-range index's workspace slot unwritten and then adds
  dy at the address it holds, moves dy's index as well as dx's by `offset` (documented as dx's offset), drops a
  slice's start, places the error flags at an offset ignoring the number of indexes, adds a bfloat16 dy's bits to dx
  as an integer (`hip_atomic.hpp:48`), and takes indexed dimensions in any order, a dy longer than the index, an
  offset past dx and an error tensor too small; here an out-of-range index adds nothing (the error still set to -1),
  `offset` moves dx's index alone, a slice starts at its start, bfloat16 adds dy's value, and those parameters are
  refused (`miopenStatusBadParm`). One deliberate difference: MIOpen 7.2.4's RoPE (`MIOpenRoPE.cpp:47-48, 77`)
  negates a bfloat16 by negating its bits as an integer; here the value is negated. One deliberate difference: MIOpen 7.2.4's
  kthvalue (`radix.hpp:78`) tests a bfloat16 for NaN as an integer, which never holds, so a NaN with the sign set
  ranks below every value; here every NaN ranks above every value for bfloat16 as for float and half. One deliberate difference: MIOpen 7.2.4's multi-margin loss
  (`MIOpenMultiMarginLoss.cpp:56-59, 81-82`) writes nothing for a sample whose target is outside [0, C), leaving the
  unreduced output as it was and the reductions summing the workspace's stale item; here that sample's loss is 0.
  One deliberate difference: MIOpen 7.2.4 also writes the last workgroup's columns past a row in the layer
  normalizations' weight and bias gradients (`MIOpenLayerNorm.cpp:206`, `MIOpenT5LayerNorm.cpp:135`), runs the loss
  and PReLU kernels without checking the workspace's size, writes FusedAdamWithOutput's step through a null
  `stateStepOut` (`MIOpenAdam.cpp:397-402`), reads kthvalue's lengths at `dim` before checking it
  (`kthvalue/problem_description.hpp:52`), and copies cat's 1-byte types past an odd tail (`MIOpenCat.cpp:51-57`);
  here no write leaves its tensor, workspaces are checked against the queries' sizes, a null output is not written,
  and arguments are checked before they are used.
- **Backend (graph) API** (`backend/`). Descriptors with MIOpen's attribute rules. A finalized operation graph
  has MIOpen 7.2.4's engines (`find_engine.cpp` `findEngines`): its graph is tested against MIOpen's patterns in
  MIOpen's order, `MHA_Fwd_F8_Pattern`, `MHA_Bwd_F8_Pattern`, `ConvBiasResAddActive_Fwd_Pattern`, by MIOpen's
  isomorphism test (`opgraph.cpp` `isIsomorphic`: node and edge counts, operation names, degrees, source-to-sink
  paths; `pattern.rs`), and any other graph has none. An attention graph's engines would be the find 2.0 solutions of
  the 8-bit MHA problem its tensors map to (`mha.rs`), of which MIOpen 7.2.4's build has none, so it has no engine; the convolution + bias +
  residual add + ReLU graph has one engine, MIOpen's `ConvBiasResAddActivForwardExecutor`. Heuristics give the
  graph's engines with SM count 0. A plan's JSON representation is MIOpen's bytes (`serial.rs`): nlohmann's
  MessagePack of the header (MIOpen's magic number, version 1), the engine configuration (executor, global index,
  SM count) and the intermediate ids, members in key order and floats as float 32 where that holds them; reading
  one gives a plan without a handle that runs as its executor, and writing it again gives the executor as MIOpen
  writes it after reading (the find 2.0 solution loaded and saved again).
- **SQLite.** `miopen_sqlite3_memvfs_init` is MIOpen's in-memory SQLite VFS (`memvfs.rs`), taking SQLite's
  functions from the routine table SQLite passes.
- **Tensor operations** (`optensor.rs`) follow MIOpen's `TransformTensor` and `OpTensor` (`tensor.cpp`): integer
  OpTensor runs zlocm's kernel with the factors truncated to the type and integer arithmetic; more than 5 dimensions
  are refused; the int8 transform of 3 or more dimensions is MIOpen's channel-padding copy (y zeroed first, alpha 1
  and beta 0 only, else `miopenStatusNotImplemented`); the others run for half and float, the types
  SubTensorOpWithTransform's OpenCL source names (bfloat16, double and int32, which MIOpen's host accepts, fail to
  build: `miopenStatusUnknownError`), with alpha 1 and beta 0 told from the factors read as floats and the kernel's
  factors read as the data type, as MIOpen's `visit_float`; set and scale flatten their tensor as MIOpen's, so any
  number of dimensions that flattens within cuDNN's and the kernels' 8 runs, and refuse double, which the scalar
  kernel names no type for. The sum and product reductions (`miopenReduceCalculationForward`) are
  MIOpenReduceCalculation.cpp's order, with SumForward's split into partials stored in the data type (bfloat16
  truncated, the kernels' build leaving `MIOPEN_USE_RNE_BFLOAT16` undefined). One deliberate difference: MIOpen
  7.2.4's kernels fold a product from 0 (so it is always a signed 0 or NaN) and zero NaNs when
  `MIOPEN_REDUCE_CALCULATION_PROPAGATE_NAN` is asked; here a product folds from 1, NaNs propagate under
  `MIOPEN_REDUCE_CALCULATION_PROPAGATE_NAN` and are skipped under `MIOPEN_REDUCE_CALCULATION_NOT_PROPAGATE_NAN`, as
  the API documents. Another: MIOpen 7.2.4's RoPE and getitem kernels read bfloat16 as `ushort` and treat its bits as
  an integer where they mean its value (`MIOpenRoPE.cpp:48, 77` negate the bits, so `-x` is another number;
  getitem's backward reaches hip_atomic.hpp's `ushort` overload, which adds dy's bits converted to float as an
  integer); here RoPE flips the sign and getitem adds dy's value, in float, the sum truncated to bfloat16 as that
  overload truncates it. Likewise kthvalue's radix encoding (`radix.hpp:79-84`) tests `isnan` of
  the integer, so a bfloat16 NaN with the sign set ranks below -infinity; here every NaN ranks above everything, as
  for float and half. Kthvalue's index of a value held more than once is whichever thread's store lands last in
  MIOpen (`MIOpenKthvalue.cpp:118-131`, a race); here the first position holding it. RoPE's even elements of an
  odd-length tensor pair with an element past its end, which MIOpen reads; here that element counts as zero. The newer operations refuse with
  `miopenStatusNotImplemented` ("No solver found") where MIOpen's only solver does not apply: cat under 1000000
  output elements, more than 8 inputs or unpacked; GLU off dimension 0, non-contiguous or not float, half or
  bfloat16; kthvalue unless the dimension has stride 1 and length 300 or more in 2 to 5 dimensions; group
  normalization with batch × groups under 32 or 64 channels a group or more; getitem with dy over 400 times dx
  along an indexed dimension; RoPE on non-contiguous tensors.
- **Refused or different.** FNUZ data types are refused by cuDNN-backed operations (`miopenStatusUnsupportedOp`);
  the cuDNN-backed operations' workspace and reserve sizes are cuDNN's needs, not MIOpen's formulas;
  `miopenGetConvolutionDescriptor` of a non-2-D descriptor is `miopenStatusUnknownError`, as MIOpen's.

### rocSOLVER

`crates/zlocm-rocsolver` builds `librocsolver.so.0` (zlocm-so, `LIBS` of `crates/zlocm-libs`) over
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
  `rocblas_internal_*` C++ functions, which the real rocSOLVER imports (and zlocm's rocBLAS exports). Each thread keeps a cuSOLVER and a cuBLAS
  handle per context, set to the rocBLAS handle's stream for each call.
- **Workspace.** Each function sizes its device workspace first: in a size query it reports the size to rocBLAS and
  returns; otherwise it borrows the memory from the handle (`rocblas_device_malloc_alloc`). cuSOLVER's own
  workspaces, whose size cuSOLVER gives only once called, are allocated on the stream (`cuMemAllocAsync`) and freed
  after the call.
- **Batches past 32 on rocSOLVER's blocked algorithms** (`src/imp/bat.rs`, `kernels/batch.cu`): getrf (its
  `getrf_get_blksize` block sizes, with and without pivots), getrs, potrf (`POTRF_BLOCKSIZE`), potrs and geqrf (blocked
  past 128, nb 64) of a batch (pointer arrays, or more than one strided problem) run as rocSOLVER runs them: panel
  kernels over the whole batch and cuBLAS's batched trsm / gemm (`*Batched_64`) on device pointer arrays a kernel
  builds, plus a batched herk kernel; no host loop, read or wait, so they capture. One strided problem takes cuSOLVER.
- **rocSOLVER's Jacobi kernels** (`kernels/jacobi_rocsolver.cuh`, its roclapack_syevj_heevj.hpp over
  `kernels/jacobi_compat.cuh`; `src/imp/jacobi.rs`): syevj / heevj with its single kernel up to order 58 and its
  blocked sweeps beyond (the host reads the batch's converged count after each sweep, as rocSOLVER does), its
  residual, sweep count, tolerance, sort and info; sygvj / hegvj (potrf, sygst, syevj, sygv_update_info, trsm or trmm)
  and gesvdj / gesvdj_notransv (syevj of -A^H A or -A A^H, then QR or LQ of the product, rocSOLVER's
  gesvdj_finalize).
- **cuSOLVER where it has the routine,** one problem at a time (pointer arrays read to the host), for problems over 32
  (`SMALL`): getrf (with and without pivots), getrs, potrf, potrs and geqrf of one problem, and gesvd and gesdd of
  one problem (a batch takes the device steps of the hybrid-mode path: gebd2, orgbr and the bdsqr kernel).
- **rocSOLVER's tridiagonal and bidiagonal solvers** (`kernels/tridiag.cuh`, `kernels/stedc.cu`, `imp/stedc.rs`),
  ports of rocSOLVER 3.32's device code with its constants (eps = `numeric_limits::epsilon`, its ssfmin / ssfmax and
  the scaling by anorm / ssfmax they imply): sterf is `run_sterf` (one thread per problem) and steqr `run_steqr`
  (64 threads, the rotations applied by its lasr), at every size. stedc from order 16 is rocSOLVER's level-wise
  divide and conquer: the divide (ceil(log2 n) - 4 levels), steqr on the sub-blocks, then per level its kernels in
  its order (update_splits, deflation of zero components, sort, candidate flags, deflation count and apply,
  rotation, sort, the secular equation by seq_solve / seq_solve_ext with tol eps, rescale, the new vectors, their
  product with the merged block's vectors, update), and the final product with C (or the real-to-complex copy) and
  sort; the merges' info is ignored, as rocSOLVER ignores it. The level's product (one padded n x n x n
  rocsolver_gemm, or per merge block for a single problem over 1024) and local_gemm (C V, complex C as its real
  and imaginary parts in turn; stedc's, stedcj's and stedcx's one implementation, its copies in pieces of at most
  65535 problems) are rocsolver_gemm calls on the crate's rocBLAS gemm path (cuBLAS), where rocSOLVER's run
  Tensile's kernels: their rounding is cuBLAS's. The per-block form's device pointer arrays (merge blocks of two
  sizes, each size one batched gemm) are written on the stream by one kernel from rocSOLVER's halving table, where
  rocSOLVER builds them on the host and copies them with hipMemcpyAsync: no host wait, and a captured graph replays
  them. stedc leaves E's elements at the split points, as rocSOLVER does. bdsvdx
  is rocSOLVER's: the 2n Golub-Kahan tridiagonal, stebz ((-vu, -vl] or indices il..iu, 1..n for all, abstol 0),
  stein and syevx's sort with vectors, then S = -eigenvalues and U, V rearranged from the vectors times sqrt(2).
  gesvdx is rocSOLVER's selective path: QR or LQ first for a thin matrix (m >= 1.6 n or n >= 1.6 m) and gebrd of
  its triangle, else gebrd of A; bdsvdx; then U and V^H (V for the notransv form) from bdsvdx's vectors by ormbr
  (and ormqr / ormlq), nsv_max columns or rows. syev / heev (sytrd, orgtr and steqr, or sterf), syevd / heevd
  (sytrd, stedc of the tridiagonal into a workspace, ormtr and the copy into A; stedc runs without vectors too, as
  rocSOLVER's GPU mode does), syevdj / heevdj (syevj, ascending with abstol 0 and 20 sweeps, without vectors or
  below order 16; else sytrd, stedcj of the tridiagonal into a workspace, ormtr and the copy), and sygv / sygvd /
  sygvdj (potrf, sygst, those steps, sygv_update_info, the back-transformation) run
  rocSOLVER's steps in every case, the n = 1 case as syev_scalar_case; their sytrd, orgtr and ormtr, syevx's
  and syevdx's, and gesvdx's geqrf / gelqf, gebrd, ormbr, ormqr and ormlq are the blocked routines of `imp/blk.rs`
  with rocSOLVER's switch sizes. stedcj is rocsolver_stedcj_template
  (`kernels/stedcj.cu`, `imp/stedcj.rs`) for every n > 1 in every mode: split at off-diagonal elements below
  eps sqrt|d_j| sqrt|d_j+1|, each split block divided into 2^levels sub-blocks (stedcj_num_levels' table) solved
  as full matrices by run_syevj (20 sweeps), the merges level by level (mergePrepare, mergeValues with the
  secular solvers of `kernels/secular.cuh`, mergeVectors' internal product, mergeUpdate), then C := C V and the
  shell sort. A deliberate deviation: without vectors rocSOLVER's (whose stedcj notes "evect = N is not implemented")
  still multiplies a C given at ldc >= n, and a null C faults its gemm; zlocm's leaves C unreferenced, as stedc
  documents for evect none. C V is stedc's local_gemm. stedcx is
  rocsolver_stedcx_template (`kernels/stedcx.cu`, `imp/stedcx.rs`; its merge kernels and sort are stedcj's,
  `kernels/dc_merge.cuh`): stebz's splitting (run_stebz_splitting, with the search range (vl, vu] it derives for an
  index range), the split blocks divided by the same table and solved by run_steqr (unordered), the merges, the
  synthesis (the eigenvalues in [vl, vu], or those whose Sturm count at the midpoint to the next is in il..iu, and
  their vectors moved to the front), then local_gemm's C := C V (rocsolver_gemm as `l3::rgemm`, cuBLAS's gemm; a
  complex C by its real and imaginary parts) and the shell sort of the nev eigenpairs. A deliberate deviation:
  without vectors rocSOLVER's still multiplies and sorts C; zlocm's leaves C unreferenced, as stedc documents for
  evect none (C must still be non-null, as rocSOLVER checks).
- **rocSOLVER's own steps** where its results depend on them: syevx / heevx and sygvx / hegvx (every form) run
  sytrd, stebz with `abstol` (rocSOLVER's bisection: its splitting, Gershgorin bounds, tolerance and convergence
  test), stein (LAPACK's inverse iteration with rocSOLVER's random start, ifail and info) and ormtr, sygvx after
  potrf and sygst, with rocSOLVER's sort, info merge and back-transformation of h_nev vectors. syevdx / heevdx and
  sygvdx / hegvdx are rocSOLVER's syevdx steps (the `_inplace` forms with the vectors in A and the reduced A
  copied for ormtr, nev copied to the host after a wait, as rocSOLVER does): with vectors from SYEVDX_MIN_DC_SIZE
  (16) on, stedcx (evect tridiagonal) into Z and ormtr of its h_nev first columns; below it and without vectors,
  those steps with abstol 0.
- **Kernels for the rest and for small problems** (one 256-thread block per problem, the whole batch in one launch):
  the unblocked factorizations (getf2, potf2, LQ, QL, RQ, sytf2 / sytrf with Bunch-Kaufman pivots, the block
  tridiagonal geblttrf / geblttrs and their interleaved forms), generation and application of Q (org* / ung*,
  orm* / unm*, larf, larfg, larft, larfb), bidiagonal and tridiagonal reductions (gebrd, labrd, sytrd, latrd),
  sygst, inverses (getri, trtri, potri, lauum), laswp, lasr, lacgv, gels (QR or LQ, B kept when A is rank
  deficient), and the tridiagonal and bidiagonal solvers: stebz, stein and bdsqr
  (LAPACK's dbdsqr: thread 0 iterates, the block applies the rotations; negative singular values made positive
  through V^H's rows and sorted as rocSOLVER's bdsqr_finalize; a NaN or infinity in the input gives rocSOLVER's
  all-NaN result and info n).
  gesv and posv keep B of a singular problem, as rocSOLVER does.
- **Algorithm modes** (`rocsolver_set_alg_mode`, per handle, with rocSOLVER's quirks of an unset handle and invalid
  values). GPU mode is the default; hybrid mode (`src/imp/hybrid.rs`) runs on the host what rocSOLVER runs there:
  sterf (`run_sterf`), steqr with vectors (`run_steqr_hybrid`: the rotations of each step copied to the device and
  applied to C by lasr, the sort's swaps on the device) and bdsqr (LAPACK 3.10's dbdsqr, each rotation set applied
  on the device with the stream synchronised, then bdsqr_finalize on the device), with the copies and
  synchronisation that implies. Deliberate deviations (sterf and steqr, device and host): rocSOLVER 7.2.4 scales
  a block of norm above ssfmax or below ssfmin by the inverse of LAPACK's factor (`anorm / ssfmax`), away from the
  bound, which overflows or underflows (a single-precision block of norm 1e25 gives wrong eigenvalues); here it is
  scaled towards the bound and back, as LAPACK's dlascl does. Its `run_steqr` and `run_steqr_hybrid` un-scale a
  block from the last iteration's start (`lsv` is reassigned inside the iteration loops), which leaves the rest of
  a scaled block's eigenvalues scaled; here the block scaled is un-scaled, the iteration's start kept apart. Their
  callers follow rocSOLVER: stedc (sterf without
  vectors, steqr below 16), syev / heev and sygv / hegv (sterf or steqr), syevd / heevd and sygvd / hegvd (sterf
  without vectors, stedc's steqr below 16 with them), gesvd
  (gebd2, orgbr, the hybrid bdsqr; E gets the bidiagonal's off-diagonal). `ZLOCM_ROCSOLVER_TEST_HOST_PATHS=FILE`
  records each host run for the tests.
- **Stream capture.** A call on a stream being captured never reads, writes or waits from the host (`Run::read`,
  `write` and `sync` return rocSOLVER's status for a failed HIP call there, internal_error, before reaching the
  driver, so the capture stays valid). The blocked batches and the Jacobi routines up to order 58 capture as they
  are. Batches of device pointers for cuSOLVER's one-problem calls are copied to stream-ordered scratch memory and
  back; gesdd takes
  the bidiagonal reduction and the bdsqr kernel. Where rocSOLVER itself waits for the device (gesvd and bdsqr with
  more than one singular value, the Jacobi routines past order 58, the `_inplace` forms, hybrid mode) the call returns
  internal_error. cuSOLVER's handle is made on a thread's first call, which must precede a capture.
- **Per-thread handles** are destroyed in their context when the thread exits; cuSOLVER's 64-bit API's host
  workspace is a fresh buffer per call, freed by a host function on the stream once the call is past (kept under
  capture, where the graph reads it whenever it runs).
- **Sparse refactorization** (`csrrf_*`, `imp/rf.rs`, `kernels/rf.cu`): rocSOLVER 3.32's sequences on this
  crate's kernels in place of rocSPARSE's. The analysis reads T's pattern on the host and stores in the rfinfo
  each row's diagonal position, the rows' level orders for the lower and upper triangles, and T's transpose with
  its upper triangle's level order; the refactorizations copy P A Q' (A's lower triangle into Q' A Q's) onto T and
  run csrilu0 / csric0, and the solve permutes B and runs csrsv (one column) or csrsm (several), each a kernel
  with a warp or block per row taken in level order, waiting on the flags of the rows it depends on. Every value
  is rounded as rocSPARSE rounds it on gfx950 (its fma order, its 64-lane wavefront sums), so the factors and
  solutions agree bit for bit. Refactorization and solve can be captured and need no host wait. On one stream
  they use the handle's workspace. Each routine requests (and answers a size query with) exactly
  rocSOLVER's workspace: its `*_getMemorySize`, with rocSPARSE 7.2.4's csrsv / csrsm / csrilu0 / csric0 buffer
  sizes and rocPRIM's radix sort and scan storage for gfx950 computed from their sources (a buffer-size call
  rocSPARSE refuses for null arrays counting 0, as rocSOLVER ignores its status), and the kernels work within it.
  rocSOLVER's own kernels run on the handle's stream of the call, rocSPARSE's part (the whole analysis, the
  incomplete factorization, the triangular solves) on the stream the handle had when the rfinfo was created (its
  rocSPARSE handle's), with the same ordering as ROCm. If the streams differ, factorization and solve allocate
  their row-completion flags on the rfinfo stream and release them there after its kernels. The rfinfo records
  which triangular solves rocSPARSE has analysed. An analysis with right-hand sides adds L and U (L') to them,
  kept by later analyses
  (rocSPARSE's reuse policy), one with nrhs = 0 adds none; a solve whose L or U (L') is missing returns
  `rocblas_status_invalid_pointer` there, B left as the earlier steps made it (rocSPARSE's csrsv status; its
  csrsm would fault). A refactorization or solve without an analysis in its mode, or for another order or number
  of entries than analysed (which rocSPARSE would misread), is `rocblas_status_internal_error`; a size query with
  a null rfinfo and n > 0 (a fault in rocSOLVER) is `rocblas_status_invalid_pointer`. sumlu and splitlu are
  rocSOLVER's kernels, splitlu's single-block layout up to order 64. rocSOLVER has no batched csrrf: the batch is
  one problem.
- **Extras:** the version (`3.32.0.dabb6df2b9`) and rocSOLVER's logger (`src/log.rs`): `rocsolver_log_begin` reads
  `ROCSOLVER_LAYER`, `ROCSOLVER_LEVELS` and the log paths (each file headed by the versions). The entry points pass
  their scalar arguments named (`rocsolver_entry_points!`); `src/log/logtab.rs`, generated from rocSOLVER's sources,
  gives each function's ROCSOLVER_ENTER_TOP arguments (the rocsolver-bench line, enumerations as its letters) and
  the ROCSOLVER_ENTER of the template it calls: the trace tree holds that level-1 line when the template runs, the
  profile its calls and its time on the stream (events, waited for at the call's exit as rocSOLVER's asynchronous
  logger does). Deeper levels are the internal calls: a routine on rocSOLVER's algorithm wraps each internal step in
  `logged!(rocsolver|rocblas|kernel ...)` with the name and arguments of the ROCSOLVER_ENTER, ROCBLAS_ENTER or
  ROCSOLVER_LAUNCH_KERNEL rocSOLVER logs there (kernels only in kernel mode); the trace indents them by level down
  to `ROCSOLVER_LEVELS`, the profile nests them under their callers ("in nested functions"). Instrumented: the
  batched getrf (getf2, getrf_row_permutate, trsm_lower/upper, gemm with its rocBLAS gemm), potrf (reset_info,
  potf2, chk_positive, trsm, syrk/herk), geqrf (geqr2, larft, larfb), getrs (laswp, trsm), potrs, and the Jacobi
  syevj/sygvj/gesvdj (their kernels, potrf, sygst_hegst, syevj_heevj, geqrf/gelqf, orgqr/orglq, trmm/trsm). A
  step zlocm fuses into one kernel logs as the steps rocSOLVER logs at that level, nothing deeper (getrf's panel is
  getf2 then the interchanges; potrf's diagonal block is reset_info, potf2, chk_positive). Routines still on
  cuSOLVER log their level-1 entry alone; moved onto rocSOLVER's algorithm, they add `logged!` at the same call
  sites.

### hipRTC and hipLink

hipRTC has no NVIDIA counterpart to replace it with: it compiles HIP source to AMD GPU code objects, which zlocm's
libamdhip64 then loads like any other. `crates/zlocm-rtc` builds `libhiprtc.so.7` doing what ROCm 7.2.4's does
(clr's `hipamd/src/hiprtc`), through the same compiler: ROCm's code object manager (`libamd_comgr.so.3`) of the
image, loaded at run time by `crates/zlocm-comgr`, which follows clr's `hip_comgr_helper.cpp` step for step (the
same comgr actions, options and logs). So programs get the code objects AMD's hipRTC makes:

- a program includes HIP's runtime header `hiprtc_runtime.h` (`__hipRTC_header`, from the image's
  `libhiprtc-builtins.so.7`; `--hiprtc-no-builtin-header` leaves it out) and is compiled with AMD's options (`-O3`,
  `--hip-version=7.2.53211`, the `HIP_VERSION_*` macros, `HIPRTC_COMPILE_OPTIONS_APPEND`, `-mcumode` when
  `GPU_ENABLE_WGP_MODE` is off) to an executable, or with `-fgpu-rdc` to bitcode with the device libraries;
- the architecture is the first `--offload-arch=` (or nvcc's `--gpu-architecture=`) option's, else the current
  device's `gcnArchName`, asked of the libamdhip64 the process uses (the one beside the library, the one loaded, or
  `libamdhip64.so`);
- name expressions are appended to the source as AMD's are and mapped to their symbols by comgr;
  `hiprtcVersion` is 9.0, the error strings and every refusal are AMD's.

`hiprtcLink*` and libamdhip64's `hipLink*` share clr's `LinkProgram` (`zlocm_comgr::link`): inputs are added as
comgr data (a SPIR-V bundle unbundled by comgr, bundled bitcode by the runtime with `HIPRTC_USE_RUNTIME_UNBUNDLER`),
SPIR-V translated to bitcode, all bitcode linked, compiled with `-O<level>` and the IR-to-ISA options and linked to
an executable. As in AMD's runtime, `hipLinkAddData` / `hipLinkAddFile` take SPIR-V only (LLVM bitcode and CUDA's
input types are `hipErrorInvalidValue`) and `hipLinkCreate` refuses CUDA's options; hipRTC's links take bitcode and
refuse SPIR-V. The info and error log buffers are recorded and never written, as AMD's are (`hiprtc.h` documents
them as CUDA only). Deliberate deviation: a SPIR-V link translates every module and links them all; AMD's keeps only
the first module comgr translates (`extractByteCodeBinary` takes index 0), so the code of the others is lost.

`__hipGetPCH` gives the precompiled HIP headers AMD's libamdhip64 embeds, built on first use as clr's
`hip_embed_pch.sh` builds them (the image's clang, `hip/hip_runtime.h` and `hip/hip_fp16.h`, for wave64 or, compiled
for gfx1030, wave32, by the device's wave size).

### The HSA runtime

`crates/zlocm-hsa` is `libhsa-runtime64.so.1`. It implements ROCr 7.2.4's C API on top of zlocm's HIP and exports
the `_amdgpu_r_debug` rendezvous at `ROCR_1`. The rendezvous is an empty loader map with version zero to indicate an
inactive debugger protocol. The runtime uses the process's loaded `libamdhip64.so.7` or the program's own HIP
symbols when available, then falls back to loading the library. It calls HIP for operations on the device. ROCm's own tools (`rocminfo`,
roctracer's timestamps, rocprofiler, OpenMP offload) and programs written to HSA run on it. Values and errors follow
ROCr's sources (`runtime.cpp`, `amd_gpu_agent.cpp`, `amd_cpu_agent.cpp`, `amd_memory_region.cpp`, `isa.cpp`,
`loader/executable.cpp`, `hsa_ext_amd.cpp`), cited in the code.

- **Runtime.** `hsa_init` / `hsa_shut_down` count references as ROCr does. The runtime also counts as open while
  the process has `libamdhip64.so.7` loaded: AMD's HIP opens ROCr itself, and roctracer reads
  `HSA_SYSTEM_INFO_TIMESTAMP` from a HIP program without calling `hsa_init`. The system clock is `CLOCK_BOOTTIME`
  in nanoseconds and its frequency `1e9 / clock_getres`, as ROCr's; the GPU clock (agent ticks) runs at 100 MHz.
- **Agents and pools.** One CPU agent (node 0: `/proc/cpuinfo`, `/sys` caches) and one GPU agent per HIP device
  (nodes 1..): every `hsa_agent_info_t` and `hsa_amd_agent_info_t` attribute, with ROCr's constants (queue sizes 0x40
  to 0x20000, workgroup 1024, grid limits, vendor "AMD", `GPU-<uuid>`) and the device's attributes (CUs, clocks, bus
  width, L2, PCI location, memory). The ISA is the device's `gcnArchName` (`amdgcn-amd-amdhsa--gfx950:sramecc+:xnack-`),
  from ROCr's ISA table (generic ISAs included, with its compatibility rules). The CPU has ROCr's fine, extended fine,
  kernarg and coarse system pools, a GPU its coarse and extended fine VRAM and its LDS (group) pool; regions are the
  same objects. Access, hops and link info follow `GetAccessInfo`. No image support (ROCr reports none for gfx9.4 and
  9.5, and zlocm's HIP has no texture path): every image format's capability is 0.
- **Memory.** System pools allocate page-locked, mapped memory (`hipHostMalloc`), GPU pools `hipMalloc` /
  `hipExtMallocWithFlags`, recorded in an allocation map that pointer info, user data, deallocation callbacks and IPC
  read (HIP's own allocations answer through `hipPointerGetAttributes`). Copies are `hipMemcpy`; asynchronous copies
  (plain, on an engine, rectangular), fills and prefetches run on worker threads once their dependency signals are 0,
  then decrement their completion signal. Locking is `hipHostRegister`; virtual memory HIP's VMM functions; IPC memory
  and IPC signals name shared memory files (HIP's 64-byte IPC handle does not fit HSA's 32 bytes).
- **Signals.** An `amd_signal_t` in page-locked memory (the handle is its address, as ROCr's), so kernels can read and
  write it too. Waits follow `Signal::WaitMultiple`: conditions, timeouts in system ticks, polling for 200 µs, then
  sleeping between polls (woken at once by any change made through the API). Asynchronous handlers run on one thread.
- **Queues.** An `amd_queue_v2_t` and its ring of AQL packets in page-locked memory, a doorbell signal, and a packet
  processor thread per queue: it waits for the packet at the read index to get a valid header, runs it, signals its
  completion signal, then marks it invalid and advances the read index, as ROCr's packet processors do. A kernel
  dispatch packet names a kernel object (below); its kernarg segment goes to `hipExtModuleLaunchKernel` with
  `HIP_LAUNCH_PARAM_BUFFER_POINTER` on the queue's stream (zlocm's HIP writes the hidden arguments itself), dynamic
  LDS is the packet's group size minus the kernel's fixed size, and the processor waits for the kernel before the next
  packet (packets run in order). Barrier-AND, barrier-OR and AMD barrier-value packets wait on the host. With
  profiling on, the completion signal carries the kernel's start and end (HIP events anchored to the host clock). An
  unknown packet or kernel object inactivates the queue and calls its error callback (ROCr's default prints the
  error and aborts).
- **Executables.** A code object loaded for a GPU agent is loaded as a HIP module on its device (`hipModuleLoadData`,
  translated as any other). Its symbols are its non-local `.kd` kernel descriptors and variables, agent symbols named
  as in the ELF (`add.kd`). A kernel's object is its 64-byte descriptor copied to page-locked memory (so programs can
  read its fields, as they read ROCr's), mapped to the module's function; a variable's address is the module's global
  (`hipModuleGetGlobal`). Legacy code objects, readers from files and memory, and the AMD loader extension (loaded code
  objects, URIs, the executable of an address) are there; segment descriptors are none, the code living in HIP's
  modules.
- **What ROCr would refuse here.** The finalizer is absent (`hsa_ext_null`: not initialized), PC sampling, SPM and
  graphics interop fail as ROCr does without the KFD support, dma-buf export fails (`HSA_AMD_SYSTEM_INFO_DMABUF_SUPPORTED`
  is false), pool migration returns ROCr's own "not implemented" result, and there are no SDMA engines (copies are
  blits). `_amdgpu_r_debug` exports an empty loader map with version zero. Translated kernels run on the CUDA device
  without ROCr's debugger protocol.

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
