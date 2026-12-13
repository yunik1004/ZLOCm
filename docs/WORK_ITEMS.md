# Follow-up work

Proposed changes and tests for the single-GPU NVIDIA development host. [Test commands](DEVELOPMENT.md#tests)

## Implementation

| Work item | Change and test |
|---|---|
| CPER field ID extraction | Decode AMD field IDs in `amdsmi_get_afids_from_cper`. Check IDs, counts and status codes for valid, truncated and malformed records and undersized output arrays. Compare available fixtures with the pinned AMD SMI release. [Current implementation](../crates/zlocm-smi/src/amdsmi.rs#L1947) |
| GPU modules held by graphs | Release a captured module after the last graph or executable that uses it is gone and its queued work completes. Test replay after module unload and after cloning the graph. Track GPU memory across creation and destruction cycles. [Current lifetime rules](ARCHITECTURE.md#lifetime) |
| Installer rollback | Restore originals if the installer moves them aside and fails to create their links. Force a failure partway through an install, then check that a retry succeeds. [Current installer](../crates/zlocm-cli/src/bin/zlocm-install.rs#L63) |

## Instructions and device profiles

| Work item | Change and test |
|---|---|
| Low-precision conversions | Compare FP4, FP6, FP8 and BF16 conversions with the ISA or CPU reference. Use values at rounding and saturation boundaries, plus signed zero, subnormals, NaN and infinity where the format defines them. |
| `gfx1250` WMMA operand layout | Vary one input position to see which lanes, registers and scales feed the result. Compare dense, sparse and block-scaled forms with the documented layout and compiler operands. |
| `gfx1250` transposing loads | Fill LDS and global memory with position-dependent data. Check the lane and register layout of packed 4-, 6-, 8- and 16-bit loads. |
| Arithmetic corner cases | Compare division overflow and underflow, floating-point exception flags, reciprocals and transcendental results with the specification and CPU results. |
| MI455X profile fields | Compare reported values with public specifications or compiler output. Record the source and test each field you change. [Architecture profiles](ARCHITECTURE.md#architecture-profiles) |
| AMD reference comparison | Write a runner that records the architecture, kernel, inputs and output bits. Test its comparison rules on NVIDIA and use the same format for AMD captures. |

## Performance and resource use

| Work item | Change and test |
|---|---|
| Large-kernel compilation | Measure translation time, `ptxas` time and peak memory. Measure cached runs on their own. Compare split sizes on large kernels and check that the selected inputs produce identical results. [PTX compilation](ARCHITECTURE.md#6-compiling) |
| Concurrent kernel cache | Run two processes compiling the same kernel, interrupt a cache write and repeat after a driver change. Check that ZLOCm reuses valid entries and rebuilds invalid ones. |
| Runtime overhead | Compare ZLOCm and native CUDA on the same GPU with the same inputs. Time API calls, kernel submission, synchronization and library calls. |
| Long-running workloads | Repeat PyTorch or SGLang workloads. After warm-up, track GPU and process memory, open files and thread counts across iterations. |

## Runtime and library tests

| Work item | Change and test |
|---|---|
| SMI CLI results | Compare `amd-smi` and `rocm-smi` device lists, memory and sensors with NVML. Check how the tools report unavailable sensors. |
| Graph replay and workspace ordering | Run rocBLAS, rocSOLVER and rocSPARSE graph replays under memcheck. Exercise stream changes, workspace reuse and handle destruction at the documented points. |
| HIP context and device transitions | Repeat calls across context switches, non-default streams, resets and CU mask changes. Check context restoration and which device properties the caller sees. |
| Math library precision and layouts | Add MIOpen, FFT, sparse and solver cases with odd extents, strided operands, supported mixed types and workspaces of the queried size. |
| Loader errors and cleanup | Pass truncated code objects and malformed metadata to the loader and check the errors. Verify that repeated module loads and unloads release resources. |
| Profiler trace correlation | Join HIP calls with asynchronous kernel and copy activity using correlation IDs, streams and timestamps. Check which events each graph replay emits. |
| Cross-process HIP IPC | Open and close imported memory and events from two processes on one GPU. Check the statuses after the owning process exits. |

## Compatibility

| Work item | Change and test |
|---|---|
| ROCm ABI across versions | Compare SONAMEs and symbol versions for the available ROCm 7.0, 7.1 and 7.2 libraries. Run programs that import those symbols. |
| Application test cases | Add input sizes, dtypes and execution modes to the PyTorch, Triton, `torch.compile` and SGLang tests. Record how single-rank RCCL behaves on the host. |
| New ROCm and PyTorch releases | Run the current reference stack and a newer release. Record ABI changes, translation failures and differences in application results. |
| hipFFTW wisdom-only planning | Check how the pinned hipFFTW release handles `FFTW_WISDOM_ONLY`. If it warrants a change, test saved-plan reuse and the response to a missing plan. [Current behavior](ARCHITECTURE.md#rocfft-hipfft-and-hipfftw) |
| Additional code object forms | Find an application that uses a rejected compressed bundle or ELF relocation. Add support with a fixture that reproduces each confirmed case. [Bundle parser](../crates/zlocm-loader/src/bundle.rs) · [ELF loader](../crates/zlocm-loader/src/kernel.rs) |

## Tools and distribution

| Work item | Change and test |
|---|---|
| Library selection diagnostics | Report the loaded library paths, active replacements and missing NVIDIA dependencies. Compare the report with a running program's loaded libraries. |
| Translation error locations | Link a failed compiler diagnostic to the PTX location, AMD instruction address and kernel name. Check the output with a known failure. |
| Test scheduling and replay | Give CPU-only, single-GPU and long application tests separate entry points. Record the arguments needed to rerun a failing case. |
| Distribution smoke test | Install into a fresh Python environment and check dependencies and ABI versions. Run an application, undo the install and verify the original files. |

## Checks that need other hardware or software

Use real `gfx950` and `gfx1250` results to check AMD arithmetic bits, undocumented layouts and performance.
Confirm MI455X property values with authoritative specifications or device queries. Use multiple GPUs for RCCL
and topology tests across devices. Testing `gfx1250` clusters across workgroups requires a ROCm runtime and
compiler that can launch them.
