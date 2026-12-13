# Follow-up results

Results for all 29 follow-ups on a host with one RTX A6000. [Test commands](DEVELOPMENT.md#tests)

## Implementation

| Work item | Result |
|---|---|
| CPER field ID extraction | `amdsmi_get_afids_from_cper` matched the pinned AMD decoder's field IDs, counts and short-output behavior. Tests check statuses for malformed and truncated records. [Section parser](../crates/zlocm-smi/src/cper.rs) |
| GPU modules held by graphs | Replay passed after unloading the original module, cloning the graph and editing executable nodes. Tests checked that module allocations survive queued work and are released after it completes. Older CUDA drivers without graph-node lookup retain modules attached by source-node edits until process exit. [Graph lifetime](ARCHITECTURE.md#lifetime) |
| Installer rollback | A forced failure partway through an install restored the originals. A retry succeeded, and tests preserved existing backups. [Installer transaction](../crates/zlocm-cli/src/install.rs) |

## Instructions and device profiles

| Work item | Result |
|---|---|
| Low-precision conversions | FP4, FP6, FP8 and BF16 boundary tests passed under memcheck on the applicable ISA paths. Cases cover rounding, saturation and special values where the format defines them. |
| `gfx1250` WMMA operand layout | One-position inputs checked lane, register and scale placement in dense, sparse and block-scaled forms. The tests passed on the A6000 under memcheck. |
| `gfx1250` transposing loads | Position-dependent data verified the lane and register layout of packed 4-, 6-, 8- and 16-bit loads from LDS and global memory under memcheck. |
| Arithmetic corner cases | Tests passed for division overflow and underflow, floating-point exception flags, reciprocals and transcendental results against the implemented ISA rules and CPU references. |
| MI455X profile fields | Public specifications and aiter's device query support 256 WGPs. The XCC count and PCI device ID still need authoritative values. [Architecture profiles](ARCHITECTURE.md#architecture-profiles) |
| AMD reference comparison | The capture runner compared `gfx1250` output bytes on the A6000 across PTX split settings and cache states. Comparing with AMD hardware requires an AMD capture. [Capture commands](DEVELOPMENT.md#compare-amd-and-nvidia-output-bytes) |

## Performance and resource use

| Work item | Result |
|---|---|
| Large-kernel compilation | Measured translation, assembly and peak memory at multiple split sizes, plus cold and warm cache runs. At 256 and 1,024 lines per piece, `many_vgprs` produced the same 128 output bytes as the CPU reference and passed memcheck. Two larger attention kernels reached their time limits. [Measurements](DEVELOPMENT.md#measure-kernel-compilation) |
| Concurrent kernel cache | Two processes published a complete entry for the same kernel. An interrupted writer left no published entry. The tests checked reuse, checksum failures and misses when the driver version changes. |
| Runtime overhead | Measured CUDA and ZLOCm on the same A6000 with matching inputs. The benchmark checks its outputs before timing device queries, kernel and SAXPY submission, and idle-stream synchronization. [Benchmarks](DEVELOPMENT.md#runtime-measurements) |
| Long-running workloads | Completed 192,088 PyTorch iterations in 30 seconds after warm-up, with sampled CPU output checks. Live GPU allocations, open files and thread count stayed constant. [Benchmarks](DEVELOPMENT.md#runtime-measurements) |

## Runtime and library tests

| Work item | Result |
|---|---|
| SMI CLI results | `amd-smi` and `rocm-smi` device lists, memory and sensor output passed comparison with NVML. The tests also checked unavailable sensors. |
| Graph replay and workspace ordering | rocBLAS, rocSOLVER and rocSPARSE passed memcheck with stream changes, workspace reuse and handle destruction around graph replay. |
| HIP context and device transitions | Tests passed for context restoration, non-default streams, device reset, CU mask changes and the queried device properties. |
| Math library precision and layouts | MIOpen, FFT, sparse and solver regression cases passed with odd extents, padded or strided operands, supported mixed types and queried workspace sizes. |
| Loader errors and cleanup | Checked error returns for truncated code objects and malformed metadata. Repeated module loads and unloads released resources for both source ISAs under memcheck. |
| Profiler trace correlation | Asynchronous kernel and copy activity matched HIP calls by correlation ID, stream and timestamp. The trace tests checked activity on each graph replay. |
| Cross-process HIP IPC | Two processes shared memory and an event on the A6000. Stale-handle status after the owner exited matched the CUDA driver. |

## Compatibility

| Work item | Result |
|---|---|
| ROCm ABI across versions | Across 39 sampled libraries from 7.0, 7.1 and 7.2 wheels, SONAMEs and C API exports matched. The full export check passed for 29 libraries. Ten differed in internal C++ symbols. Fifteen wheel libraries resolved their dependencies to ZLOCm with `RTLD_NOW`. [7.0 wheels](https://download.pytorch.org/whl/rocm7.0/torch/) · [7.1 wheels](https://download.pytorch.org/whl/rocm7.1/torch/) · [7.2 wheels](https://download.pytorch.org/whl/rocm7.2/torch/) |
| Application test cases | Expanded PyTorch, Triton, `torch.compile` and SGLang cases passed, including single-rank asynchronous RCCL on a non-default stream. [Verification](#verification) |
| ROCm 7.14.1 and PyTorch 2.15.0 | After replacement, PyTorch imported and passed GPU copies, tensor arithmetic, matrix multiplication, and single-rank all-reduce and both forms of all-to-all on the A6000. RCCL now requests the versioned ROCm SMI SONAME and finds it in split SDK packages. [PyTorch wheel](https://download.pytorch.org/whl/rocm7.14/torch/) |
| hipFFTW wisdom-only planning | The pinned hipFFTW release rejected `FFTW_WISDOM_ONLY` before and after creating a matching plan. The regression test checks that result. [Current behavior](ARCHITECTURE.md#rocfft-hipfft-and-hipfftw) |
| Additional code object forms | The loader reads LLVM offload records v1 through v3, including compressed v3 records and records in host ELF sections. The CLI reads kernel objects from regular and thin archives. [Package parser](../crates/zlocm-loader/src/offload.rs) · [CLI inputs](DEVELOPMENT.md#kernels) |

The ROCm 7.14.1 audit matched SONAMEs and exports for all 22 compared library files. RCCL's symmetric
all-gather stub forwarded a real 4 KiB packet to the vendor library. HIP loaded its gfx950 kernel from a
HIPK archive and the kernel copied aligned and unaligned inputs under memcheck.

GPU checks covered HIP execution contexts, managed globals and batch memory, HSA queues and copies, MIOpen
batch normalization, hipFFTW's 18 new planners, solver calls and sparse matrix operations. The HIP chunk profiler
reported CUDA timestamps, launch arguments and copy addresses for submitted operations and graph replays. RCCL's one-rank
reduction passed memcheck with device and immediate scalars. rocSPARSE's descriptor-based incomplete Cholesky,
LU and LDLT passed strided CSR batch tests with independent pivots. The CSR tests covered mixed-width index
arrays. Cholesky and LU passed BSR tests with 64-bit indices in both block orders.

With the Kineto plugin, PyTorch traced GPU kernels and a device-to-host copy alongside its CPU and HIP API
events, including when its first CUDA allocation happened inside the profiling context.
Two PyTorch ranks on one A6000 each verified the 243 words received from the peer via a Triton rocSHMEM
kernel. Fixed and launch-selected gfx1250 cluster tests exchanged 256 words per launch and varied all three
dimensions. The cooperative test ran 16 workgroups with 320 KiB of LDS each, checked residency on a CU-masked
stream, and verified three graph replays after the module was unloaded. Multicast and tensor DMA loads preserved
non-receiving workgroups' LDS. In 24 clustered launches, register multicast also preserved excluded workgroups'
VGPRs. Nested functions read each workgroup's LDS and synchronized two cluster barrier
generations. Named and workgroup barriers signaled and waited independently in each workgroup. Separate wide graph
executables replayed captured parameter snapshots after the source executable was destroyed. Compute Sanitizer
reported zero errors.

HSA batch copy swapped GPU buffers, resolved device pointer slots and signaled a memory word after a
masked wait. With both POSIX descriptors and CUDA IMEX, a second process imported a GPU allocation after
the exporter released its last explicit handle. It read the parent's data and wrote back through the shared
allocation. Both tests checked the read-only mapping permissions. A separate test duplicated the POSIX export
socket and verified that retiring the export still stopped new imports. A GPU wrote to a pageable SVM reservation
before HSA moved its pages back to the CPU and marked them reclaimable. Compute Sanitizer reported zero errors.

HIP batch waits held device streams for both unsigned widths. The maximum 256-operation batch completed in
stream order. Atomic stream writes added and subtracted on device and coherent host allocations. Compute
Sanitizer reported zero errors.

AIS wrote and read a GPU buffer using its compatibility path. The test checked a short read at EOF
and a positioned write through a descriptor opened with `O_APPEND`. With compatibility disabled,
the local NVMe file returned an unsupported-storage status and zero bytes.
NVIDIA's native tool also rejected direct I/O on that file.

HSA exported a GPU memory pool allocation as a Linux DMA-BUF. The kernel recognized the descriptor and kept
it open after the HSA allocation was freed. The reported byte offset identified the requested subrange.

The extended HSA packet test exchanged peer data with 2×1, 2×2, and 16×1 clusters and checked that an unsatisfied
dependency held the queue before launch. Kernels read the original ordinary and extended AQL packet headers
through their dispatch pointers, including in launches with metadata prefetch. Ordinary AQL workgroups
published data between split barrier operations. The test covered partial groups, called functions, and
LDS backed by both shared and device memory.

Counted HSA handles shared a ring, doorbell, index counters, and CUDA stream. Work submitted before release
still completed. The least-used selection and shutdown cleanup passed under Compute Sanitizer.

Nsight traced both L2 prefetch policies on the target kernel's CUDA stream, including on a CU-masked stream and
after device reset. The gfx1250 fixture checked the user kernel's output and capture behavior. Compute Sanitizer
reported zero memory errors.

The HSA metadata fixture traced prefetches from absolute addresses and kernarg pointers ahead of standard
and extended dispatches. Reusing the ring slot without metadata launched only the user kernel.

The RCCL ABI exposes 45 HIP launch tokens. All resolved to registered vendor kernels. A direct launch
through the AllGather token copied 273 bytes with aligned and unaligned offsets under memcheck.
Two vendor RCCL ranks on one A6000 created device communicators, registered symmetric windows, and
verified the GPU write from each peer. The vendor allocated the LLA2A resource requested by the test.
NCCL 2.32.7 registered a symmetric window and resolved its peer pointer. The test verified a GPU write
through that pointer at byte offset 64. With NVLS disabled, the LSA multicast query returned a null
address and the explicit query rejected a null handle. NCCL 2.27.5 reported both multicast queries as
unavailable and passed the world-team fallback and a GPU AllReduce.
Compute Sanitizer reported zero memory errors.

HSA software PC sampling recorded AMD instruction addresses and logical wave state from gfx950 and gfx1250
AQL dispatches. It reported all eight workgroups in both gfx1250 cluster layouts. Queue mask tests measured
disjoint physical SM sets and CUDA stream priorities. `HSA_CU_MASK` also limited default and named HIP streams
and graph replay to the allowed SMs. AMD SMI's PCIe replay, recovery, and NAK counts matched NVML, which also
verified the ECC InfoROM checksum.

The standalone ROCProfiler bridge recorded two PyTorch kernels and a 512-byte device-to-host copy
in the native `rocprofv3` database. Perfetto parsed the same activities from the automatic HIP trace.

## Tools and distribution

| Work item | Result |
|---|---|
| Library selection diagnostics | `zlocm-diagnose` reports backend dependencies and mapped library paths. The host-install test checked a running program's mappings before install, after install and after undo. [Host setup](DEVELOPMENT.md#without-docker) |
| Translation error locations | An injected compiler failure showed the PTX location, AMD instruction address and kernel name. |
| Test scheduling and replay | The runner has separate CPU, GPU and application entry points. It replayed an injected failure from its saved report and preserved the first run's results. [Test runner](DEVELOPMENT.md#tests) |
| Distribution smoke test | A fresh Python environment loaded the production HIP replacement, passed the versioned ABI check and called `hipRuntimeGetVersion`. Undo restored the original file's SHA-256 digest. |

## Verification

The ROCm image suite passed all 35 tests in one run, including the application workloads and library consumers.
The ABI export and host install and restore checks passed in the same workspace run.
[Reproduce the checks](DEVELOPMENT.md#tests)

The ROCm 7.14.1 changes passed format, Clippy, export, and host install and restore checks. Targeted
Compute Sanitizer checks reported zero errors for HIP execution contexts and managed globals, HSA
queues and copies, MIOpen batch normalization, rocSOLVER solves and GEMM, and rocSPARSE factorizations.

PyTorch OpInfo passed 2,276 checks and skipped 289. The updated rocBLAS test checks all six TunableOp outputs
against CPU results and confirms that PyTorch profiled a rocBLAS candidate. [TunableOp candidate loop](https://github.com/pytorch/pytorch/blob/v2.11.0/aten/src/ATen/cuda/tunable/TunableOp.h#L248)

Across five rounds of 4,000 calls, median kernel submission took 2.919 µs on CUDA and 3.411 µs through HIP.
SAXPY submission took 2.851 µs through cuBLAS and 3.276 µs through hipBLAS. In the 30-second PyTorch run, live
GPU allocations stayed at 79,889,920 bytes, open file descriptors at 38 and threads at 99. Resident host memory
rose by 360,448 bytes after warm-up. [Benchmark commands](DEVELOPMENT.md#runtime-measurements)

## Checks that need other hardware or software

- AMD arithmetic bits, undocumented layouts and performance need `gfx950` and `gfx1250` hardware captures.
- The MI455X XCC count and PCI device ID need authoritative specifications or device queries.
- RCCL's inter-device transports and topology checks need multiple GPUs.
