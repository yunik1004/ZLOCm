# Development

[Requirements](#requirements) · [Tests](#tests) · [Environment variables](#environment-variables) ·
[Regenerate](#regenerate) · [Architecture](ARCHITECTURE.md) · [Repository rules](../AGENTS.md)

## Requirements

- Install Rust 1.88 or newer, a C compiler (`cc`), binutils (`nm`, `readelf`) and Python 3. Add the
  `x86_64-unknown-linux-musl` Rust target to build static `rocminfo` and `offload-arch` binaries.
- Install the NVIDIA driver (`libcuda.so.1`) and CUDA 13 toolkit (`/usr/local/cuda`). The toolkit supplies cuBLAS,
  cuBLASLt, `ptxas`, `compute-sanitizer` and `libnvptxcompiler_static.a`. `zlocm-so` builds its shared
  `libnvptxcompiler.so` from the archive.
- Run GPU tests on an NVIDIA GPU. Tests report which dependency they need if it is missing.
- For ROCm workloads under Docker, enable NVIDIA CDI devices (`--device nvidia.com/gpu=all`). Use a ROCm 7.2.4
  environment with PyTorch 2.11. Pass its Docker reference as `IMAGE` in the commands below, or as `ZLOCM_IMAGE`
  for the tests and generators.

## Build

```
cargo build                            # every crate, and every library (zlocm-so) in target/debug
cargo build --release                  # the same in target/release
cargo build --release -p zlocm-tools   # target/release/zlocm, the command line tool
```

`crates/zlocm-so` uses `zlocm-libs::LIBS` to link each replacement with the original library's SONAME and exports.
Cargo writes binaries such as `target/<profile>/libamdhip64` without the `.so.N` suffix. The CLI and tests stage the
release builds under their SONAMEs in `target/zlocm`, including `libamdhip64.so.7` and `libhipblas.so.3`. Use files
from that directory. The build also stages `libnvptxcompiler.so` if the toolkit provides the archive.
[Symbols and versions](ARCHITECTURE.md#symbols-and-versions)

Add symbols from newer ROCm releases to the supplemental manifests in `crates/zlocm-libs/src`.
Regenerate the pinned manifests with `cargo xtask bindgen` against the reference release. Link
and stage each supported SONAME separately, as with `libhipfftw.so` and `libhipfftw.so.0`.

The CLI fetches and caches checksum-pinned AMD rocFFT, rocBLAS, hipBLASLt and roctracer packages. Use
`ZLOCM_ROCFFT_DEB`, `ZLOCM_ROCBLAS_DEB`, `ZLOCM_HIPBLASLT_DEB` and `ZLOCM_ROCTRACER_DEB` to supply local copies.
Run the aliases from the repository root. Each builds the replacement libraries it needs.

```
cargo zlocm-run IMAGE COMMAND...       # COMMAND in a ROCm image on zlocm (below)
cargo zlocm-check-compat DIR...        # compare the exported ABI of the libraries eligible for host install
cargo zlocm-install [--undo] DIR...    # install or restore host library links ("Without Docker")
cargo zlocm-diagnose [PID]            # inspect host dependencies and a process's mapped libraries
```

## Run a ROCm image on zlocm

```
cargo zlocm-run [-v VOLUME | -e VAR[=VALUE]]... IMAGE COMMAND...
cargo zlocm-run IMAGE python -c "import torch; print(torch.cuda.get_device_name())"
```

`zlocm-run` builds the replacements and mounts them over matching libraries in ROCm, PyTorch, Triton and other
installed packages. The runner checks the NVIDIA dependencies for each replacement. Set `ZLOCM_KEEP` to retain
selected ROCm libraries. The runner also mounts `rocminfo`, `offload-arch`, the pinned AMD companion libraries,
CUDA dependencies, the kernel cache and `tests/` at `/zlocm/tests`. [Library registry](../crates/zlocm-libs/src/lib.rs)

Pass extra mounts with `-v` and variables with `-e`. The runner forwards selected variables such as `ZLOCM_LOG`
and `ZLOCM_ARCH`. [Environment variables](#environment-variables)

### Profile GPU activity in PyTorch

Build the Kineto plugin with the headers from the PyTorch installation you will profile. The build uses
the matching split SDK's HIP headers by default. Pass their include directory as the third argument
when they are installed elsewhere.

```sh
crates/zlocm-hip/kineto/build.sh "$torch_package_dir" "$output_dir/libzlocm-kineto.so"
```

Place the plugin beside `libamdhip64.so.7` or point `ZLOCM_KINETO_PLUGIN` to it. The runner mounts the
plugin when you set that variable on the host. `torch.profiler.profile` then records NVIDIA kernels
and copies from CUDA 13.1 CUPTI alongside CPU and HIP API events.

### Record a HIP trace

Set `GPU_CLR_PROFILE_OUTPUT` before starting the workload. Use a `.pftrace` suffix for Perfetto protobuf
or `.json` for Chrome trace JSON. HIP appends the process ID before the extension and writes the trace
at normal exit. CUDA 13.1 CUPTI supplies kernel and copy measurements.

```sh
GPU_CLR_PROFILE_OUTPUT=/tmp/workload.pftrace python workload.py
```

### Profile GPU activity with rocprofv3

Build the bridge against ROCProfiler SDK 1.3.2 and the installed ROCm HIP headers. Pass the two include
directories separately for a split SDK.

```sh
crates/zlocm-hip/rocprofiler/build.sh "$rocm_include" "$output_dir/libzlocm-rocprofiler.so" "$sdk_include"
rocprofv3 --preload "$output_dir/libzlocm-rocprofiler.so" \
  --hip-trace --kernel-trace --memory-copy-trace --output-format csv rocpd -- python workload.py
```

Set `ZLOCM_ROCPROFILER_PLUGIN` to the host library path for `zlocm-run` and pass
`--preload /zlocm/lib/libzlocm-rocprofiler.so` to `rocprofv3` inside the container. Native SDK records
contain measured CUDA kernels and copies. Their native CPU-to-GPU correlation IDs are unset.

### Use direct GPU file I/O

hipFile uses cuFile for 4 KiB-aligned requests on local ext4, XFS or raw block devices opened with
`O_DIRECT`. Direct transfers require a storage path supported by NVIDIA GPUDirect Storage. For NVMe
over `nvidia-fs`, use a compatible NVMe driver. Systems that support native PCI P2PDMA can use that
path for NVMe. [NVIDIA GDS storage requirements](https://docs.nvidia.com/gpudirect-storage/release-notes/mlnx-ofed-doca-and-file-system-requirements.html)

Set `allow_compat_mode` and `force_compat_mode` to `false` in the cuFile configuration. Set
`HIPFILE_ALLOW_COMPAT_MODE=false` to require direct I/O for hipFile and HSA Infinity Storage (AIS).
With compatibility mode enabled, either API can use POSIX I/O and GPU copies when direct I/O is unavailable.
AIS compatibility writes preserve the requested offset on descriptors opened with `O_APPEND` on Linux 6.9 and later.
[Linux positioned I/O](https://man7.org/linux/man-pages/man2/pwritev2.2.html)

Run the AIS fixture with `ZLOCM_TEST_AIS_DIRECT_DIRECTORY` set to a writable directory on the target
filesystem. The test opens its file with `O_DIRECT` and checks transferred bytes. With compatibility
disabled, an unsupported path returns `-ENODEV` with zero bytes transferred. Confirm a direct transfer
with the storage backend counters.

### Stage rocSHMEM device libraries for Triton

```sh
cargo zlocm-install --rocshmem-bitcode "$rocshmem_dir"
export ROCSHMEM_LIB_DIR="$rocshmem_dir"
```

The installer stages ROCm 7.14.1's device libraries for `gfx950` and `gfx1250`. Triton uses the
directory to link rocSHMEM device calls. The runner mounts the same directory when the variable
is set on the host.

To use PyTorch's symmetric allocator, also build the rocSHMEM host wrapper. Pass a
`rocm-systems` checkout containing the revision pinned by the script, the ROCm SDK root, the
`rocshmem_config.h` from ROCm 7.14.1's rocSHMEM development package, and the original PyTorch
`libtorch_rocshmem.so`. The build uses the SDK's Clang and requires `patchelf`.

```sh
bash xtask/rocshmem-torch/build.sh "$rocm_systems" "$rocm_sdk_root" "$rocshmem_config_h" \
    "$torch_package_dir/lib/libtorch_rocshmem.so" "$rocshmem_host_stage"
export ZLOCM_ROCSHMEM_TORCH_DIR="$rocshmem_host_stage"
```

The runner checks the PyTorch library's digest and mounts both host libraries next to each other.
It enables PTX function splitting for this mode by default.

For multiple ranks on one host, the wrapper exchanges CUDA host-NUMA allocation descriptors over
Unix sockets. The test checks the rank and PE count in Triton and puts 243 words across ranks in
each direction. The two-rank test ran with both processes on an NVIDIA RTX A6000.

```sh
cargo zlocm-run -e ROCSHMEM_HEAP_SIZE=67108864 "$image" \
    python -m torch.distributed.run --standalone --nproc-per-node=2 /zlocm/tests/image/rocshmem_triton.py
```

## Environment variables

| variable | read by | values |
|---|---|---|
| `ZLOCM_LOG` | every library | `unimplemented` (default): each unimplemented function and each warning once; `trace`: every call and every failure; `off` |
| `ZLOCM_ARCH` | libamdhip64, libhipblaslt, `rocminfo`, `offload-arch`, `zlocm` | unset (default): devices report the real GPU (name, multiprocessors, limits) with gfx950's `gcnArchName`, wave size, `major.minor` and LDS, and kernels are gfx950's; `gfx950` or `gfx1250`: the architecture whose kernels run and `zlocm` translates for, and whose whole profile devices report (AMD Instinct MI355X or MI455X: name, CUs, LDS, registers, thread limits) |
| `ZLOCM_CACHE` | libamdhip64, `zlocm precompile`; zlocm-run | the directory of compiled kernels (`$XDG_CACHE_HOME/zlocm`, else `~/.cache/zlocm`), or `off`; for zlocm-run, the host directory to mount (`~/.cache/zlocm` by default) |
| `ZLOCM_PTXCOMPILER` | libamdhip64 | `libnvptxcompiler.so`: kernels with large functions compile in parts (zlocm-run mounts it) |
| `ZLOCM_COMPILE_THREADS` | libamdhip64 | threads compiling a kernel's parts at once: the cores up to 8 by default |
| `ZLOCM_GLOBAL_LDS` | libamdhip64 | `1`: every kernel's LDS in global memory, the way a kernel that needs more LDS than a block can have runs (for tests) |
| `ZLOCM_SPLIT_BYTES` | libamdhip64, `zlocm` | PTX of a kernel's functions above which it is made in parts (4 MiB; the tests set 0) |
| `ZLOCM_RUN_LINES` | libamdhip64, `zlocm` | lines of PTX above which code is cut in pieces (16,000 by default, or 2,048 when a function's translated body exceeds 4 MiB) |
| `ZLOCM_DUMP` | libamdhip64 | a directory to write each code object and each kernel's PTX to (in zlocm-run, a host directory) |
| `ZLOCM_TRACE` | libamdhip64, `zlocm` | `[KERNEL_PART@]PC:REG,REG;...`: registers printed before instructions (see Kernels) |
| `ZLOCM_CUBLAS`, `ZLOCM_CUBLASLT` | libhipblas, libhipblaslt; zlocm-run | the libcublas and libcublasLt to load; for zlocm-run, the host's to mount (`/usr/local/cuda/lib64` by default) |
| `ZLOCM_ROCBLAS`, `ZLOCM_HIPBLASLT` | librocblas, libhipblaslt; set by zlocm-run | ROCm 7.2.4's own librocblas.so.5 and libhipblaslt (renamed `libhipblaslt.rocm`), whose answers about solutions and algorithms zlocm's give on gfx950 (heuristics, solution lists, indices, checks, workspace sizes, `matmulIsTuned`, the fitness query) and which run products in exact mode; default `rocm/FILE` beside zlocm's build (`target/zlocm/rocm`), else `/zlocm/rocm/FILE`, where zlocm-run mounts them; missing on gfx950, those answers fail (`HIPBLAS_STATUS_NOT_INITIALIZED`, `rocblas_status_not_implemented`) |
| `ZLOCM_TENSILE` | librocblas, libhipblaslt | `1` (exact mode): GEMMs run in ROCm's rocBLAS and hipBLASLt (`gemm_ex` forms, `[sdczh]gemm` and their batched, strided and `_64` forms; `hipblasLtMatmul`, `GemmInstance::run`, `GroupedGemm::run`), Tensile's and TensileLite's kernels translated, bit for bit as on gfx950; unset or `0` (default): solutions are AMD's but cuBLAS, cuBLASLt and zlocm's kernels compute, with Tensile's half sums and epilogues |
| `ZLOCM_ROCBLAS_DEB`, `ZLOCM_HIPBLASLT_DEB`, `ZLOCM_ROCTRACER_DEB` | the build (`zlocm_cli::build`: zlocm-run, zlocm-install), the rocBLAS and hipBLASLt tests | local copies of ROCm 7.2.4's rocBLAS (`rocblas_5.2.0.70204-93~24.04_amd64.deb`), hipBLASLt (`hipblaslt_1.2.2.70204-93~24.04_amd64.deb`) and roctracer (libroctx64, `roctracer_4.1.70204.70204-93~24.04_amd64.deb`) packages, used instead of downloading them; SHA-256 pinned, as `ZLOCM_ROCFFT_DEB`. Only the libraries and gfx950's Tensile files are kept |
| `ZLOCM_NVIDIA_LIBS` | librocsolver, librocsparse, libMIOpen, libhipsparselt and the other math libraries; set by zlocm-run; read by `cargo xtask bindgen` | colon-separated directories searched first for NVIDIA's libraries (cuSOLVER, cuSPARSE, cuDNN, cuSPARSELt, cuFFT, cuRAND, ...), before the loader's path and `/usr/local/cuda/lib64`; cuDNN and cuSPARSELt are not in the CUDA toolkit, so libMIOpen and libhipsparselt are replaced only when it names their directories (`cargo xtask bindgen` reads cuSPARSELt's header from the `include` beside its directory) |
| `MIOPEN_FIND_MODE` | libMIOpen | new convolution descriptors' find mode, as MIOpen's: `NORMAL`/`1`, `FAST`/`2`, `HYBRID`/`3`, `DYNAMIC_HYBRID`/`5` (the default), `TRUST_VERIFY`/`6`, `TRUST_VERIFY_FULL`/`7`; fast and hybrid modes take the find-db's best solution, normal Find benchmarks and writes the user find-db |
| `MIOPEN_FIND_ENFORCE` | libMIOpen | as MIOpen's: `NONE`/`1` (default), `DB_UPDATE`/`2`, `SEARCH`/`3`, `SEARCH_DB_UPDATE`/`4`, `DB_CLEAN`/`5`; any but none makes convolution Find normal, `DB_CLEAN` removes the found solvers' user perf-db entries (a handle's tuning policy other than none overrides it there) |
| `MIOPEN_USER_DB_PATH` | libMIOpen | the user find-db and perf-db directory (`~/.config/miopen/` by default, `~` expanded); the MIOpen tests use `target/tmp/miopen-user-db/<pid>` unless it is set, the find-db tests a directory of their own |
| `MIOPEN_SYSTEM_DB_PATH` | libMIOpen | the system find-db directory (`share/miopen/db` beside the library's directory by default), read only |
| `MIOPEN_DEBUG_DISABLE_FIND_DB` | libMIOpen | `1`: no find-db is read or written |
| `MIOPEN_DEVICE_ARCH`, `MIOPEN_DEBUG_ENFORCE_DEVICE` | libMIOpen | the device name the databases' file names start with, as MIOpen's |
| `MIOPEN_FIND_MODE_FUSION` | libMIOpen | fusion plans' find mode (same values as `MIOPEN_FIND_MODE`, default `FAST`): fast and hybrid modes take the fusion find-db's record, fast mode without one the immediate fallback; normal Find times the applicable fusion solvers and writes `<basename>.HIP.3_5_1_dabb6df2b9.fusion.ufdb.txt` |
| `MIOPEN_DEBUG_CONV_IMMED_FALLBACK` | libMIOpen | `0`: convolutions' immediate fallback returns nothing (immediate mode without a find-db record: no solutions, the count `miopenStatusNotImplemented`) |
| `MIOPEN_DEBUG_ENABLE_AI_IMMED_MODE_FALLBACK` | libMIOpen | `0`: the immediate fallback skips TunaNet and gives the solvers' WTI estimates (10 / WTI ms, gfx950's `GetWti`); otherwise TunaNet ranks 2-D problems with MIOpen's model files from `MIOPEN_SYSTEM_DB_PATH` (gfx950: gfx942's `gfx942.tn.model` and `gfx942_metadata.tn.model`) |
| `MIOPEN_DEBUG_FORCE_IMMED_MODE_FALLBACK` | libMIOpen | `1`: hybrid find modes take the immediate fallback's best solution instead of running normal Find when the find-db has no record |
| `MIOPEN_VERIFY_TOLERANCE_PCT` | libMIOpen | trust-verify find modes: how much slower than its system find-db time (percent, default 15) a re-timed solution may be and still be trusted |
| `MIOPEN_FIND_CONV_INSUFFICIENT_WORKSPACE_ALLOW_FINDDB_UPDATE` | libMIOpen | `1`: normal Find stores its results in the user find-db even when a solver was left out for want of workspace (otherwise the record is not written) |
| `MIOPEN_DEBUG_DISABLE_SQL_WAL` | libMIOpen | not applicable: it sets the journal mode of MIOpen's SQLite kernel cache, which zlocm does not have |
| `MIOPEN_ENABLE_LOGGING` | libMIOpen | `1`: each API call MIOpen 7.2.4 logs is printed to stderr as `MIOPEN_LOG_FUNCTION` prints it: the function's `__PRETTY_FUNCTION__`, then each argument (at most 16) as `name = value`, descriptors as MIOpen's `operator<<` writes them |
| `MIOPEN_ENABLE_LOGGING_CMD` | libMIOpen | `1`: the `MIOpenDriver` command line of each operation MIOpen logs one for (convolutions, Find, pooling, batch normalization, softmax, reductions, RNNs, fusion, find 2.0, ...), as `Command [<function>] ./bin/MIOpenDriver ...` |
| `MIOPEN_ENABLE_LOGGING_MPMT`, `MIOPEN_ENABLE_LOGGING_ELAPSED_TIME`, `MIOPEN_ENABLE_LOGGING_DATE_TIME` | libMIOpen | `1`: the log prefix gains the host name and thread id, the milliseconds since the previous line, the UTC date and time, as MIOpen's `LoggingPrefix` |
| `MIOPEN_LOG_LEVEL` | libMIOpen | MIOpen's logging level, 0 (default: 4, warnings) to 7; `miopen::debug::LoggingQuiet` (set by the program, unless `MIOPEN_DEBUG_LOGGING_QUIETING_DISABLE`) caps it at errors and silences the call and command logs. `MIOpen Error: <host>:<MIOpen source path>:<line>: <message>` lines, where MIOpen throws and zlocm refuses at the same place, print at any level |
| `MIOPEN_DEBUG_CONV_DIRECT`, `_GEMM`, `_FFT`, `_WINOGRAD`, `_IMPLICIT_GEMM` | libMIOpen | `0`: the convolution algorithm class is off: Find, Immediate-mode solutions and workspace queries leave out its cuDNN algorithms (the direct kernels for `DIRECT`); a Find with nothing left fails, as MIOpen's ("No suitable algorithm") |
| `MIOPEN_DEBUG_CONV_DIRECT_NAIVE_CONV_FWD`, `_BWD`, `_WRW`, and the switches of the solvers zlocm reports for cuDNN's algorithms (`MIOPEN_DEBUG_CONV_IMPLICIT_GEMM_HIP_FWD_XDLOPS`, `MIOPEN_DEBUG_AMD_WINOGRAD_RXS_F2X3`, ...: `solver_switch` in `conv/algo.rs`) | libMIOpen | `0`: that solver, and so the algorithm it stands for, is off (the naive ones unless the program sets `miopen::debug::AlwaysEnableConvDirectNaive`) |
| `MIOPEN_DEBUG_FIND_ONLY_SOLVER` | libMIOpen | `;`-separated solver ids or names: Find reports only those; a value naming no solver fails Find (`miopenStatusBadParm`) |
| `MIOPEN_DEBUG_COMPILE_ONLY` | libMIOpen | `1`: convolution Find searches, then fails with `miopenStatusGpuOperationsSkipped`, as MIOpen's |
| `MIOPEN_DEBUG_CONVOLUTION_DETERMINISTIC` | libMIOpen | set: overrides every convolution descriptor's deterministic attribute (`1`: deterministic algorithms only, and the GEMM solvers' rocBLAS calls with atomics off) |
| `MIOPEN_DEBUG_ATTN_NAIVE_FWD`, `MIOPEN_DEBUG_ATTN_NAIVE_BWD` | libMIOpen | `0`: find 2.0 attention problems of that direction have no solution, and the backend's attention graphs of that direction no engine |
| `MIOPEN_DEBUG_ATTN_SOFTMAX`, `MIOPEN_DEBUG_OCL_SOFTMAX` | libMIOpen | `0`: MIOpen's `AttnSoftmax` (packed float ACCURATE INSTANCE forward rows, alpha 1, beta 0) or `Softmax` solver is off: find 2.0 leaves it out, the softmax API (and CTC loss's softmax) uses the other, and with neither applying fails with `miopenStatusNotImplemented` ("No solver found.") |
| `MIOPEN_CHECK_NUMERICS` | libMIOpen | a bit mask, as MIOpen's: inputs and outputs of convolutions, pooling, batch normalization, dropout and find 2.0 convolution runs are scanned for zeros, NaNs and infinities; 0x01 logs each check (Info), 0x02 abnormal ones (Warning), 0x04 fails the call (`miopenStatusInternalError`), 0x08 aborts, 0x10 adds statistics |
| `MIOPEN_DUMP_TENSOR_PATH` | libMIOpen | with `MIOPEN_CHECK_NUMERICS`: a convolution with an abnormal tensor writes its tensors to `<path>_x.bin`, `_w.bin`, `_y.bin` (backward: `_dy`, `_dx`, `_dw`) |
| `MIOPEN_GEMM_ENFORCE_BACKEND` | libMIOpen | MIOpen's GEMM backend for every `CallGemm*` (RNNs, convolution GEMM solvers, `miopen::CallGemm`): `1` rocBLAS, `3` none (the GEMM is `miopenStatusNotImplemented`), `5` hipBLASLt (the process's `libhipblaslt.so.1`) |
| `MIOPEN_RNNWRW_REDUCTION` | libMIOpen | the RNN bias gradient's reduction (`ReducAddBias`): `0` the squashed OpTensor, `1` (default) ReduceTensor, `2` a GEMM of a row of ones, `3` `rocblas_sgemv` (the modular LSTM solver too, where MIOpen's fails for `0` and reduces nothing for `2` and `3`); other values nothing |
| `MIOPEN_RNN_DYNAMIC_FORCE` | libMIOpen | `1`: training and backward of the default algorithm take the dynamic modular LSTM solvers where rounded-dynamic would |
| `MIOPEN_RNNFWD_EXP`, `MIOPEN_RNNBWDMS_EXP`, `MIOPEN_RNNBWMS_EXP` | libMIOpen | `1`: the multi-stream LSTM forward, backward data or backward weights for any length; `0`: never; unset: from 32 steps |
| `MIOPEN_RNNFWD_MS_DISPATCH` | libMIOpen | the multi-stream forward's order: `1` (default) spiral over streams 1 to 4, others the old master-slave order on streams 1 and 2 |
| `MIOPEN_RNN_MS_STREAM_CNT` | libMIOpen | the multi-stream RNN solvers' extra streams (default 4) |
| `MIOPEN_MS_WA_FIX` | libMIOpen | `0`: the multi-stream controller takes the pool's first streams instead of skipping the reserved ones |
| `MIOPEN_DEBUG_CONVOLUTION_ATTRIB_FP16_ALT_IMPL` | libMIOpen | the convolution GEMM solvers' FP16 alternate implementation in place of the attribute: `1` on in every direction, `0` off, others on backward only (rocBLAS's `fp16_alt_impl` flag for half) |
| `ZLOCM_NCCL` | librccl; zlocm-run, the tests | the libnccl.so.2 to load (else the `nvidia-nccl` wheel beside torch, else the loader's path); for zlocm-run, the host's to mount (none by default: then RCCL calls fail, saying so; the tests fail without it) |
| `ROCSPARSE_DEBUG`, `ROCSPARSE_DEBUG_ARGUMENTS_VERBOSE`, `ROCSPARSE_DEBUG_KERNEL_LAUNCH`, `ROCSPARSE_DEBUG_FORCE_HOST_ASSERT`, `ROCSPARSE_DEBUG_WARNINGS`, `ROCSPARSE_ROCTX` | librocsparse | `1`: the switch's start value, as rocSPARSE's (`rocsparse_state_debug*`, `rocsparse_state_roctx`), with rocSPARSE's effects (argument messages on stderr, error traces on stdout, launch errors returned, NVTX ranges) |
| `ZLOCM_IMAGE` | application tests, `cargo xtask bindgen`, `cargo xtask gen-isa`, `tests/data/build.sh` | the ROCm image used by the application suite and the default for generator commands without a positional image argument |
| `ZLOCM_DOCKER_ARGS` | zlocm-run | more `docker run` arguments. When `ZLOCM_NCCL` names a host library, zlocm-run sets `--shm-size=1g` before these arguments |
| `ZLOCM_KEEP` | zlocm-run | space-separated sonames of ROCm math libraries or RCCL to retain. With `librccl.so.1`, the runner defaults `RCCL_USE_AMD_SMI_LIB` to `1` so ROCm RCCL uses the mounted AMD SMI replacement |
| `ZLOCM_RCCL_BACKEND` | librccl, zlocm-run | `rocm` selects the original RCCL communicator and device APIs for the process. The default uses NCCL |
| `ZLOCM_RCCL_ORIGINAL` | librccl | optional path to the original ROCm RCCL library for its communicator backend and HIP launch tokens. With a split SDK, keep its device archive in the installed package structure |
| `ZLOCM_KINETO_PLUGIN` | libamdhip64, zlocm-run | optional path to the Kineto plugin built against the PyTorch installation being profiled |
| `GPU_CLR_PROFILE_OUTPUT` | libamdhip64 | path for a PID-suffixed HIP trace file. Pass it with `-e` to `zlocm-run` and mount the output directory |
| `ZLOCM_ROCPROFILER_PLUGIN` | zlocm-run | host path to the ROCProfiler bridge. The runner mounts it at `/zlocm/lib/libzlocm-rocprofiler.so` |
| `CUFILE_ENV_PATH_JSON` | cuFile, zlocm-run | path to a cuFile configuration file. The runner mounts the supplied file for hipFile's GPU direct I/O |
| `ZLOCM_ROCSHMEM_TORCH_DIR` | zlocm-run | directory containing the staged PyTorch rocSHMEM host wrapper and its preserved vendor library. The runner checks the installed PyTorch library's digest before mounting them |
| `ZLOCM_MODEL` | application suite (`image`) | local Hugging Face model directory for the SGLang decode test (Qwen2.5-0.5B-Instruct) |
| `ZLOCM_FAULT_TESTS` | zlocm-hip tests | `1` enables the intentional GPU trap test, including when selected by the architecture test runner |
| `HIPRTC_COMPILE_OPTIONS_APPEND`, `HIPRTC_LINK_OPTIONS_APPEND`, `HIPRTC_USE_RUNTIME_UNBUNDLER`, `GPU_ENABLE_WGP_MODE` | libhiprtc, libamdhip64 (`hipLink*`) | as AMD's: options appended to every hipRTC compile; (read, unused, as AMD's); `1` or `true`: bundled bitcode in links unbundled by the runtime; `0`: hipRTC compiles with `-mcumode` |
| `ROC_GLOBAL_CU_MASK` | libamdhip64 | Device-wide hexadecimal CU mask for kernel launches and graphs, including cooperative launches. HIP reports the CU count it leaves. |
| `HSA_CU_MASK` | libhsa-runtime64, libamdhip64 | Per-GPU queue mask using ROCr syntax. Separate entries with semicolons. For example, `0:32-35,56-59;1:0xff` selects physical CU ranges on GPU 0 and a hexadecimal mask on GPU 1. |
| `HSA_CU_MASK_SKIP_INIT` | libhsa-runtime64, libamdhip64 | Set to `1` to skip the HSA mask when creating an ordinary queue. Explicit queue masks and AQL mask resets still apply it. |
| `HSA_COOP_CU_COUNT` | libhsa-runtime64 | With `1`, a GPU restricted by `HSA_CU_MASK` reports zero cooperative CUs through HSA. |
| `GPU_MAX_HW_QUEUES` | libhsa-runtime64 | Maximum underlying counted queues per GPU and priority. The default is 4. Further acquisitions use the least-shared queue. |
| `HSA_COUNTED_QUEUE_SIZE` | libhsa-runtime64 | Number of packets per counted queue ring. The default is 16,384. |
| `HIP_HOST_COHERENT` | libamdhip64 | non-zero: hipHostMalloc's memory is coherent unless asked non-coherent (CLR's), as it already is with no flags |
| `ROCM_PATH` | libamdhip64 (`__hipGetPCH`) | the ROCm whose clang and headers build the precompiled headers (`/opt/rocm` by default) |
| `HIPBLASLT_BENCH_PERF`, `HIPBLASLT_BENCH_PERF_ALL` | libhipblaslt | set: each matmul records the benchmark client's values (`hipblasltGet*Granularity`, `hipblasltGetCUs`, ...), as hipBLASLt's do |
| `HIPFFTW_BYTE_SIZE_LIMIT_PINNED_HOST_ALLOC`, `HIPFFTW_BYTE_SIZE_LIMIT_PAGEABLE_HOST_ALLOC` | libhipfftw | bytes up to which `fftw_malloc` gives page-locked, then pageable, host memory (unlimited by default), as hipFFTW's |
| `ROCFFT_LAYER`, `ROCFFT_LOG_TRACE_PATH`, `ROCFFT_LOG_BENCH_PATH`, `ROCFFT_LOG_*_PATH` | librocfft (read by `rocfft_setup`), libhipfft | rocFFT's logging layers (a `strtol` base-0 mask): 1 traces each API call (hipFFT's into rocFFT too), 2 writes each plan's `rocfft-bench` command, to the path's file (truncated) or stderr; the others (plan, profile, kernelio, rtc, tuning, graph) are written by ROCm's librocfft beside zlocm's (`ZLOCM_ROCFFT`), else their files stay empty |
| `ZLOCM_ROCFFT` | librocfft; set by zlocm-run | ROCm 7.2.4's own librocfft.so.0, run beside zlocm's (half precision, layouts cuFFT cannot address, callbacks, work sizes, kernel logging); default `rocm/librocfft.so.0` beside zlocm's build (`target/zlocm/rocm`, which zlocm-install's links lead to), else `/zlocm/rocm/librocfft.so.0`, where zlocm-run mounts it; missing, `rocfft_setup` and every plan creation fail (`rocfft_status_failure`; hipFFT's plans `HIPFFT_PARSE_ERROR`), saying so once; the zlocm-fft tests set it to the package's copy in `target/tmp/rocm-7.2.4` |
| `ZLOCM_ROCFFT_DEB` | the build (`zlocm_cli::build`: zlocm-run, zlocm-install) | a local copy of ROCm 7.2.4's rocFFT package (`rocfft_1.0.36.70204-93~24.04_amd64.deb`), used instead of downloading it from repo.radeon.com; its SHA-256 must be the pinned one. The package is unpacked once into `ZLOCM_CACHE/rocm-7.2.4` and the build fails when it cannot be had (the zlocm-fft tests fetch it too) |
| `ZLOCM_COMGR_DEB`, `ZLOCM_HIP_RUNTIME_DEB` | the zlocm-fft tests (`tests/integration/common/rocm.rs`), zlocm-dnn's `conv_ck_amd`; comgr also the build and the rocBLAS and hipBLASLt tests | local copies of ROCm 7.2.4's `comgr_3.0.0.70204-93~24.04_amd64.deb` and `hip-runtime-amd_7.2.53211.70204-93~24.04_amd64.deb`, used instead of downloading them (pinned, unpacked once into `ZLOCM_CACHE/rocm-7.2.4`): their libamd_comgr.so.3 and libhiprtc-builtins.so.7, with which zlocm-rtc, linked into the tests, compiles the kernels ROCm's librocfft builds, and composable_kernel's instances |
| `ZLOCM_CK_DEB` | zlocm-dnn's `conv_ck_amd` | a local copy of ROCm 7.2.4's `composablekernel-dev_1.2.0.70204-93~24.04_amd64.deb` (1.1 GB), used instead of downloading it (pinned, unpacked once into `ZLOCM_CACHE/rocm-7.2.4/ck`, 27 MB of headers kept): composable_kernel's headers, whose instances the test compiles |
| `ROCFFT_RTC_SYS_CACHE_PATH` | ROCm's librocfft | its kernel cache: zlocm sets it, when unset, to the package's `rocfft/rocfft_kernel_cache.db` beside ROCm's librocfft |
| `HIPFFTW_LOG_EXCEPTIONS` | libhipfftw | a positive number: each failure described on stderr, as hipFFTW's |
| `HIPSOLVER_BUFFERSIZE_RETURN_BYTES` | libhipsolver | set: the `_bufferSize` functions AMD's hipSOLVER reads it in (orgqr, syevd, gesvd, sytrf and the others of ARCHITECTURE.md's hipSOLVER section) give, and their functions take, workspace sizes in bytes, as AMD's |
| `ROCBLAS_LAYER` | librocblas | rocBLAS's logging layers, added: 1 trace, 2 bench, 4 profile, 8 internal (its file opened, nothing written) |
| `ROCBLAS_LOG_PATH`, `ROCBLAS_LOG_TRACE_PATH`, `ROCBLAS_LOG_BENCH_PATH`, `ROCBLAS_LOG_PROFILE_PATH` | librocblas | the files the layers write to (the layer's own, else `ROCBLAS_LOG_PATH`; truncated when first opened), else standard error |
| `ROCBLAS_DEVICE_MEMORY_SIZE` | librocblas | a handle's device memory in bytes, which it then does not grow (128 MiB by default, growing) |
| `ROCBLAS_STREAM_ORDER_ALLOC` | librocblas | `1`: handles allocate their device memory on their stream |
| `ROCBLAS_DEFAULT_ATOMICS_MODE` | librocblas | `1`: new handles allow atomics (cuBLAS's atomics mode) |
| `ROCBLAS_CHECK_NUMERICS` | librocblas | new handles' numerics checks, added: 1 info, 2 warn, 4 fail, 8 NaN and infinity only |
| `ROCSOLVER_LAYER`, `ROCSOLVER_LEVELS` | librocsolver, read by `rocsolver_log_begin` | rocSOLVER's logging layers, added (1 trace, 2 bench, 4 profile), and its maximum depth (1) |
| `ROCSOLVER_LOG_PATH`, `ROCSOLVER_LOG_TRACE_PATH`, `ROCSOLVER_LOG_BENCH_PATH`, `ROCSOLVER_LOG_PROFILE_PATH` | librocsolver | the files the layers write to (the layer's own, else `ROCSOLVER_LOG_PATH`), else standard error |
| `ZLOCM_ROCSOLVER_TEST_CALLS` | zlocm-rocsolver's tests | a file each test appends the names of the rocSOLVER functions it calls to (to check that the tests call every one) |
| `ZLOCM_THREADS` | `zlocm coverage`, `check`, `precompile` | threads to work on (one per core by default) |
| `ZLOCM_VERBOSE` | `zlocm coverage`, `check` | print failed kernels and translation timings. On rejection, `check` retries with annotations to tie ptxas's line number to the AMD instruction when possible. |
| `ZLOCM_PTXAS` | the translation tests (`zlocm-ptx`) | the ptxas that assembles every instruction form's translation (else the path's, else `/usr/local/cuda/bin`'s; the tests fail without one) |
| `ZLOCM_PTXAS_MIB` | `zlocm check`, `precompile` | memory ptxas runs may use together (three quarters of the available by default) |
| `ZLOCM_SM`, `ZLOCM_MAX_KIB`, `ZLOCM_LIST_ONLY` | `zlocm precompile` | target (86 by default); leave out larger functions; only list those left to compile, writing their PTX to a directory |

zlocm-run passes on `ZLOCM_LOG`, `ZLOCM_ARCH`, `ZLOCM_TRACE`, `ZLOCM_TENSILE`, `ZLOCM_CACHE`, `ZLOCM_DUMP` and the
libraries it mounts; any other variable needs `-e` (`cargo zlocm-run -e ZLOCM_GLOBAL_LDS=1 IMAGE ...`).

A kernel whose compilation takes 10 seconds or more says so on stderr (`zlocm: kernel ...: translated in ... s, ... PTX
lines compiled by CUDA in ... s (cached)`); the next process loads it from the cache. Delete the directory to empty it;
entries of old translations are not removed by themselves.

## Find what to implement next

Run the workload with `ZLOCM_LOG=trace`. Look for the first `zlocm: unimplemented <name>` before the failure.
This command counts the trace lines and sorts them by frequency.

```
ZLOCM_LOG=trace cargo zlocm-run IMAGE python script.py 2>&1 | grep '^zlocm:' | sort | uniq -c | sort -rn
```

## Implement a function

### HIP

1. Run `cargo xtask sig hipFoo` to print the generated signature.
2. Implement `hipFoo` in the matching module under `crates/zlocm-hip/src/imp/`, such as `memory` or `stream`. For
   a required pointer to one value, accept `Option<&mut T>` or `Option<&T>` through `entry::FromC`. Return
   `hipErrorInvalidValue` for `None`. Use `pub unsafe fn` for implementations that take raw pointers or handles.
   Use `pub fn` for the others.
3. Use `ctx::bind()` in `imp/ctx.rs` to set the current device's context before calling CUDA. Return CUDA errors
   with `cu!` and propagate `Result<_, hipError_t>` with `tri!`. Use `imp/conv.rs` for pointer, stream and memory
   location conversion.
4. Run `cargo xtask implement hipFoo` to register the function in `crates/zlocm-hip/src/lib.rs`. The entry point
   macro rejects unexported names and signature mismatches, allowing the reference wrappers above.
5. Put GPU tests in `tests/integration/hip_cuda.rs` for the basic API or `hip_runtime.rs` for memory, streams,
   graphs and cooperative launches. Put CPU-only tests under `tests/unit/zlocm-hip/`.

Add driver calls to the `driver!` list in `crates/zlocm-cuda/src/lib.rs`. Use the exported symbol name, such as
`cuMemAlloc_v2`. Put HIP exports without header declarations in `crates/zlocm-hip/src/extra.rs`.

### hipBLAS and hipBLASLt

`crates/zlocm-blas/build.rs` generates hipBLAS entries that forward to the rocBLAS function of the same name.
Implement the remaining entries in `crates/zlocm-blas/src/hipblas.rs` using AMD's `hipblas.cpp` and add them to the
`BY_HAND` lists in `build.rs`.

Implement hipBLASLt functions in `hipblaslt.rs` with their generated signatures. Add them to `blas_entry_points!`
in `crates/zlocm-blas/src/lib.rs`. Put `hipblaslt_ext` functions in `ext.rs` under their mangled C++ names and add
them to the macro's last list when they belong to the pinned ABI. Add newer exports to the supplemental
manifests registered under `libhipblaslt.so.1`. Use `tests/integration/blas.rs` or `blaslt.rs` for tests.

### hipSPARSE and hipSPARSELt

Port the ROCm `amd_detail` hipSPARSE function to calls into `zlocm-rocsparse`. Pick the matching module under
`crates/zlocm-sparse/src/`. `thin.rs` converts arguments. `conversion.rs`, `generic.rs` and `auxiliary.rs` cover
their API groups. Fix sparse operation semantics in `zlocm-rocsparse`.

Put hipSPARSELt functions in `crates/zlocm-sparselt/src/hipsparselt.rs`, kernels in `kernels/sparselt.cu` and the
exported C++ symbols in `csrc/hipsparselt_ostream.cpp`. Add tests in `tests/integration/sparse*.rs` or `sparselt.rs`.

### rocSPARSE

Implement functions from `crates/zlocm-rocsparse/exports-rocsparse.txt` in their family modules and register them
in `rocsparse_entry_points!`. Use the generated argument types or the references that `FromC` accepts for pointer
outputs. Put exports without header declarations in `extra.rs`.

Add kernels to `cu/<family>.cu` and register each fat binary in `fatbins!` in `src/kernels.rs`. Use `INST_*` in
`cu/common.cuh` to instantiate the kernel per type. nvcc recompiles changed files in parallel. Put tests in
`tests/integration/rocsparse_<family>.rs`. The helpers in `common/sparse.rs` build CSR inputs and CPU references
for the four value types.

The descriptor factorization tests exercise 32-bit and 64-bit index arrays, including mixed widths.
Run `cargo test -p zlocm-rocsparse --test precond rocm714_descriptor` to check the CSR and BSR paths.

### RCCL

Add exports by hand to `crates/zlocm-rccl/exports-rccl.txt` and implement them in `crates/zlocm-rccl/src/lib.rs`.
Use `forward!` for calls that map to the NCCL function of the same name. `bias.rs` implements all-reduce with bias.
Test in `tests/integration/rccl.rs` and `tests/image/torch_rccl.py`.
The device test checks world, LSA and rail team queries, slot counts, and the LSA, LLA2A and GIN resource
requirements. If NCCL omits its world-team helpers, ZLOCm uses the communicator's rank and rank count.

Set `ZLOCM_RCCL_BACKEND=rocm` to select the vendor communicator and scheduler. Enable its VMM path
with `NCCL_CUMEM_ENABLE=1` for device communicators and symmetric windows. ZLOCm uses pinned CUDA
device VMM for RCCL's AMD uncached allocation type and preserves the allocation's sharing and RDMA
flags. RCCL checks its peer transport requirements. ZLOCm initializes RCCL 2.30.4's AMD SMI function
table through a single-rank communicator before concurrent rank initialization. Keep the provider's
HIPK archive in the SDK package layout so HIP can load its kernels.

Put the replacement libraries on the loader path and set `rocm_rccl` to the vendor `librccl.so.1` in the
ROCm 7.14.1 SDK. The following test uses two ranks and grouped calls to `ncclCommInitRank` on one GPU.

```sh
ZLOCM_RCCL_BACKEND=rocm ZLOCM_RCCL_ORIGINAL="$rocm_rccl" RCCL_USE_AMD_SMI_LIB=1 \
  NCCL_CUMEM_ENABLE=1 NCCL_CUMEM_HOST_ENABLE=0 NCCL_MULTI_RANK_GPU_ENABLE=1 \
  python tests/image/rccl_device.py --ranks 2 --grouped-init
```

To check host symmetric windows with NCCL 2.32.7, leave `ZLOCM_RCCL_BACKEND` unset. The test registers
a GPU allocation and checks a GPU write through the peer pointer. It disables NVLS and verifies that
the LSA multicast query succeeds with a null address. The explicit multicast query rejects a null handle.

```sh
NCCL_CUMEM_ENABLE=1 NCCL_CUMEM_HOST_ENABLE=0 NCCL_WIN_ENABLE=1 \
  python tests/image/rccl_device.py --nccl-windows enabled
```

To check NCCL 2.27.5, set `older_nccl` to its `libnccl.so.2` and leave `ZLOCM_RCCL_BACKEND` unset.
The team test verifies the world team, rank conversion, slot counts, and one GPU AllReduce. The window test
verifies that the multicast queries return `ncclInvalidUsage` and preserve their output pointers.

```sh
ZLOCM_NCCL="$older_nccl" python tests/image/rccl_device.py --legacy-host-teams
ZLOCM_NCCL="$older_nccl" NCCL_CUMEM_ENABLE=1 NCCL_CUMEM_HOST_ENABLE=0 NCCL_WIN_ENABLE=1 \
  python tests/image/rccl_device.py --nccl-windows legacy
```

### rocFFT, hipFFT and hipFFTW

Each function is written with its generated signature in `crates/zlocm-fft/src/rocfft.rs`, `hipfft.rs` or
`hipfftw.rs` and listed in that library's `library_entry_points!` (`crates/zlocm-fft/src/lib.rs`); the transforms
themselves are `transform.rs`'s (rocFFT's model, each plan made with ROCm's librocfft, `real.rs`, and run on it or
on cuFFT, `cufft.rs`), its kernels in `cu/fft.cu`. Tests go to `tests/integration/fft_rocfft.rs`, `fft_hipfft.rs`,
`fft_hipfftw.rs`, `fft_callbacks.rs`, `tests/image/rocfft_real.py` and `tests/image/torch_fft.py`. The host tests run
ROCm 7.2.4's librocfft on zlocm-hip and zlocm-rtc linked into them (`tests/integration/common/rocm.rs`): their first
run downloads ROCm's rocFFT, comgr and HIP runtime packages (170 MB, pinned) into zlocm's cache and builds two stub
sonames with the C compiler.

### rocRAND and hipRAND

rocRAND's functions are `crates/zlocm-rand/src/rocrand.rs`, hipRAND's `hiprand.rs` (converting to rocRAND's), each
listed in its library's `library_entry_points!` (`src/lib.rs`); generators are `generator.rs`'s, on rocRAND's
engines and kernels compiled for NVIDIA (`cu/rocrand/`, `cu/rng/`, `cu/rand.cu`; the device math librocrand
computes with on gfx950 in `crates/zlocm-kernels/cu/amd_math.h`); host generators run rocRAND's host code (`host/`,
`src/host.rs`); rocRAND's tables are `tables.rs`'s, the Sobol ones built by `build.rs` from
`data/new-joe-kuo-6.21201`. Tests go to
`tests/integration/rand.rs` (against real rocRAND's outputs in `tests/data/rand/`), `rand_curand.rs`, `rand_api.rs`,
`tests/image/torch_rand.py` and `tests/image/rocrand_bits.cpp` (the `rocrand_bits` test: against real librocrand's
device kernels, translated).

### The HSA runtime

`crates/zlocm-hsa`'s entry points are listed in `library_entry_points!` (`src/lib.rs`), each implemented in its
module: `system.rs` (init, system information, extension tables), `info.rs` (agent, region, pool and cache
information), `isa.rs` (ROCr's ISA table), `signal.rs` and `signal_ops.rs`, `memory.rs`, `queue.rs` (AQL queues and
their packet processor), `exec.rs` (code objects, executables, the loader extension), `pc_sampling.rs`
(sampling sessions) and `ext.rs` (other extensions). `hip.rs` loads the HIP functions HSA calls. Consult
the matching ROCr source for values and error codes. Use `tests/integration/hsa.rs` and the `hsa_dispatch`
and `hsa_rocminfo` image tests. The runner mounts ZLOCm's `rocminfo`. Set `HSA_ENABLE_DTIF=1` if you
use ROCm's `rocminfo` to bypass its KFD check.

`queue_descriptor_and_setters_schedule_real_dispatches` checks the CUDA priority reported for each dispatched
kernel and the physical SMs that ran it before and after updating the queue's mask.
`queue_masks_keep_physical_indices_under_a_global_mask` exercises high physical CU indices with `ROC_GLOBAL_CU_MASK`.
`hsa_cu_mask_limits_queue_creation_and_reset` checks those indices with both masks and the skip-init setting.
`rocr_cu_mask_limits_ordinary_hip_queues` checks the same settings on default and explicit HIP streams and graph replay.
`counted_queues_share_aql_rings_and_keep_published_work` checks shared ring and doorbell identity, least-used queue
selection, and completion of work submitted through a released handle.
The loader regression checks the reported GPU addresses against relocated variables, then modifies GPU memory and
checks that the loader's host image retains the original bytes.
`memory::exports_gpu_pool_as_a_dma_buf` checks CUDA-directed capability reporting, an unaligned subrange's byte offset,
the Linux descriptor, and descriptor lifetime after freeing the HSA allocation.
The VMM tests check concurrent mapping and free, callbacks registered on interior addresses, and the list of
GPU agents with access to a mapping. They also check permission updates across contiguous mappings
and reject updates that cross an unmapped gap.

HSA batch copy resolves indirect addresses after dependency waits and supports SWAP and raw memory notifications.
It maps traffic classes to CUDA stream priorities, which affect compute kernels on those streams.
[CUDA stream priorities](https://docs.nvidia.com/cuda/cuda-driver-api/group__CUDA__STREAM.html)

Reserve SVM with `HSA_AMD_VMEM_ADDRESS_NO_REGISTER`.
After the dependency signals clear, HSA migrates GPU-backed pageable ranges to the CPU on HMM systems,
then marks the pages reclaimable with `MADV_FREE`.

By default, HSA fabric export passes a CUDA POSIX allocation descriptor to same-user processes on the same host.
Releasing the final export lease stops new imports even if a forked child still holds a socket descriptor.
Previously imported descriptors remain valid.
To use CUDA IMEX, give both processes access to the same IMEX channel and set `ZLOCM_HSA_FABRIC_DIR` to one
shared directory owned by their effective user with mode `0700`. An HSA handle names the file containing the
full CUDA handle. The export stays available while the allocation has an explicit HSA reference or an active
virtual mapping. Use a fresh directory per job on a filesystem that supports hard links. The cross-process test
ran on one A6000.
Cross-node verification requires multiple IMEX nodes.
[CUDA IMEX requirements](https://docs.nvidia.com/cuda/archive/13.1.1/cuda-driver-api/group__CUDA__VA.html)

With the ROCm 7.14.1 headers and the replacement libraries, compile the fabric test. In an environment with
the IMEX channel already available, run it under Compute Sanitizer to check both directions of the GPU transfer.

```sh
cc -D__HIP_PLATFORM_AMD__ -I "$rocm_include" tests/image/hsa_fabric.c \
  -L "$zlocm_lib" -l:libhsa-runtime64.so.1 -l:libamdhip64.so.7 -o /tmp/zlocm-hsa-fabric
fabric_dir=$(mktemp -d)
LD_LIBRARY_PATH="$zlocm_lib" ZLOCM_HSA_FABRIC_DIR="$fabric_dir" \
  compute-sanitizer --target-processes all --tool memcheck --error-exitcode 1 /tmp/zlocm-hsa-fabric
rmdir "$fabric_dir"
```

### AMD SMI and ROCm SMI

One crate, `crates/zlocm-smi`, is linked into both libraries, each exporting its list (`exports-amd_smi.txt`: the
real libamd_smi's `amdsmi_*` functions; `exports-rocm_smi64.txt`). ROCm SMI's functions are `src/rsmi.rs`, on NVML
(`nvml.rs`, loaded at run time) and the device's identity (`dev.rs`: the architecture profile's, as zlocm-hip
reports it); the GPU metrics table both libraries return is `metrics.rs`'s. AMD SMI's functions are `src/amdsmi.rs`,
built on ROCm SMI's the way AMD SMI is (`rsmi_wrapper`'s checks, `rsmi_status_map`). A function the GPU has no
counterpart for returns what the real library returns on hardware without the feature, cited in its comment. Tests
go to `tests/integration/smi_rsmi.rs`, `smi_amdsmi.rs` (against NVML read directly, `common/nvml.rs`) and
`tests/image/smi_torch.py`, `smi_cli.sh`, `smi_rccl.py`. A setter is tested only for its argument and permission
errors: with valid arguments it would change the GPU.

## Without Docker

A Python environment with a ROCm torch wheel runs on zlocm too, with no ROCm installed:

```
uv venv VENV && uv pip install --python VENV/bin/python --index-url https://download.pytorch.org/whl/rocm7.2 torch
cargo zlocm-check-compat VENV    # compare symbol names, versions and sonames of eligible libraries
cargo zlocm-install VENV         # each of them moved to <file>.rocm and linked to zlocm's build in target/zlocm
export ZLOCM_PTXCOMPILER=...     # the path zlocm-install prints last
uv pip install --python VENV/bin/python nvidia-nccl-cu13    # NCCL, for torch.distributed
VENV/bin/python tests/image/torch_ops.py
```

Both commands select libraries with no additional NVIDIA dependency in the library registry. These include HIP,
hipBLAS, hipBLASLt, RCCL and hipRTC. The symlinks preserve the lookup path PyTorch uses for its bundled libraries.
`cargo zlocm-install --undo VENV` restores the original files. The compatibility results list the tested
PyTorch wheels, including PyTorch 2.15.0 with the split ROCm 7.14.1 SDK packages.
[Wheel compatibility](WORK_ITEMS.md#compatibility)

Use `--replacement-dir DIR` with `zlocm-install` or `zlocm-check-compat` to reuse staged libraries without a
rebuild. Pass `--all` to compare every recognized replacement ABI, including libraries the host installer skips
because they use NVIDIA dependencies. The ABI checker reads saved `.rocm` files even if installation stopped
before creating the links. It reports an error if it finds no libraries to compare. Pass the library path to
retry or undo an interrupted install for that file.

Before `--undo` changes any files, it checks whether a restore would overwrite a regular file. If an install or
restore fails partway, the installer attempts to roll back the files it changed and reports any rollback failures.
[Wheel audit and version results](WORK_ITEMS.md#compatibility)

```sh
cargo zlocm-check-compat --all --replacement-dir target/zlocm VENV
```

Use `cargo zlocm-diagnose PID` to see the ROCm and NVIDIA libraries a running program mapped. The report reads the
process's `/proc` entries, including the source path of a ZLOCm library mounted over a packaged copy. Without a
PID it reports the current host's library dependencies and replacement choices under `ZLOCM_KEEP`.

## Kernels

```
target/release/zlocm ptx FILE KERNEL [SM]     # the PTX of one kernel in FILE (code object or binary), for ZLOCM_ARCH
target/release/zlocm coverage FILE...         # how many kernels translate, and why the others do not
target/release/zlocm check FILE...            # coverage, plus each translation assembled by ptxas
target/release/zlocm precompile FILE...       # compile the shared functions of FILE's kernels into the cache
target/release/zlocm extract OUT LIST         # the code objects of the files in LIST, once each, by content hash
```

The kernel tools also read static archives. Thin archives can refer to object files or to individual members of
another archive. Keep the referenced files available. Relative paths resolve from the thin archive's directory.
[GNU archive formats](https://sourceware.org/binutils/docs/binutils/ar.html)

`zlocm coverage` translates on all cores and writes no files. Set `ZLOCM_THREADS` to cap parallel work. Translating
an entire library can use about 2 GB per thread. Run against a library copy or mount `target/release/zlocm` over a
path in the container. Set `ZLOCM_VERBOSE=1` for failed kernel names, the timing histogram and PTX sizes for the
slowest kernels.

`zlocm precompile` caches shared functions that would otherwise compile on demand. The dtype-casting functions
in `libtorch_hip.so` use about 600 MB of cache and can take a few minutes each in ptxas. Use a memory-capped scope
for the compiler.

`cargo test -p zlocm-ptx` reassembles 7- and 40-line PTX pieces and compares them with the uncut kernels. The
`zlocm-hip` `variants` test runs kernels with 7-line pieces. Run new GPU kernel code under memcheck with
`ZLOCM_CACHE=off`. [GPU memory checks](#gpu-memory-checks)

- Set `ZLOCM_DUMP=DIR` to write code objects (`<hash>.co`) and PTX (`<hash>-<name prefix>-<name hash>.ptx`).
  The PTX filename ends in `-global-lds.ptx` when the kernel uses global LDS, and its first line gives the full
  kernel name. Disassemble the object with `llvm-objdump -d`.
- Set `ZLOCM_TRACE='[KERNEL_PART@]PC:REG,REG;...'` to print `v<n>`, `s<n>`, `exec` or `vcc` for active lanes
  before the instruction at hex address `PC`. Use the address from `llvm-objdump`.
- Set `ZLOCM_DOCKER_ARGS="-v /usr/local/cuda:/usr/local/cuda:ro"` to run the host's `compute-sanitizer`
  against translated kernels in the container.
- Add an instruction group to `tests/data/kernels/features.hip` and test it in `tests/integration/hip_features.rs`.
  Use `valu.hip`, `valu12.hip`, `convert.hip`, `scalar.hip`, `memory.hip` or `matrix2.hip` for inline assembly
  that tests one instruction against a CPU model. [Test inventory](../tests/README.md)
- Run `cargo test -p zlocm-ptx every_` to check both ISAs against `tests/data/<arch>/opcodes.txt` and `forms.txt`.
  The census lists the opcode or form and its error when translation fails.

### Compare AMD and NVIDIA output bytes

Use the same linked code object, launch dimensions and argument order on both systems. This example calls
`add_one` on four float32 values. Each argument describes raw input bytes, an output allocation or a u32 scalar.
Capture with ROCm's libamdhip64 on AMD. On NVIDIA, set `ZLOCM_ARCH` to the code object's architecture and pass
ZLOCm's `libamdhip64.so.7` to `--library`.

```sh
python3 tests/reference/amd.py record --block 32 tests/data/gfx1250/basic.co add_one \
  out:16 in:000000000000803f000080bf0000a040 u32:4 > amd.json
python3 tests/reference/amd.py compare amd.json zlocm.json
```

The capture records the object's SHA-256, architecture, name, launch settings and argument bytes. The comparator
checks that both runs used the same case, then reports the first different output byte. Device names and HIP
versions are descriptive and can differ.

### Measure kernel compilation

Measure translation and assembly in separate processes. Set `FILE` and `KERNEL` to the code object and symbol,
and choose output paths for `PTX` and `CUBIN`. Repeat with each `ZLOCM_RUN_LINES` value and record the wall time
and peak resident memory. For runtime cache measurements, launch the same kernel from two fresh processes
using the same initially empty `ZLOCM_CACHE`.

```sh
for lines in 256 512 1024; do
  ZLOCM_ARCH=gfx1250 ZLOCM_RUN_LINES="$lines" \
    /usr/bin/time -f 'translation %es %MK peak RSS' target/release/zlocm ptx "$FILE" "$KERNEL" 86 > "$PTX"
  /usr/bin/time -f 'assembly %es %MK peak RSS' timeout 180s ptxas -arch=sm_86 -o "$CUBIN" "$PTX"
done
```

The pinned aiter `bwd_hd128_odo_bf16.co` on a Threadripper PRO 5975WX produced the following medians from three
runs with `ptxas` 13.1.115 targeting `sm_86`.

| Run lines | Emitted PTX lines | Translation | Translator peak RSS | Assembly | Assembler peak RSS |
|---:|---:|---:|---:|---:|---:|
| 256 | 12,649 | 0.02 s | 5.7 MiB | 0.52 s | 69.6 MiB |
| 512 | 11,728 | 0.02 s | 6.2 MiB | 0.40 s | 62.6 MiB |
| 1,024 | 11,035 | 0.02 s | 5.7 MiB | 0.34 s | 61.7 MiB |

The `gfx1250` `many_vgprs` kernel in `features.co` is 15,336 bytes of AMD code and keeps 384 values per lane.
Single runs on the same host produced the following results.

| Run lines | Emitted PTX lines | Split functions | Translation | Translator peak RSS | Assembly | Assembler peak RSS |
|---:|---:|---:|---:|---:|---:|---:|
| 256 | 17,897 | 45 | 0.05 s | 7.7 MiB | 4.43 s | 117.7 MiB |
| 1,024 | 15,479 | 11 | 0.03 s | 7.2 MiB | 1.65 s | 103.1 MiB |

On an RTX A6000 with caching disabled, both split sizes produced the same 128 output bytes as the CPU
reference, and memcheck reported zero errors. The integration test uses the same inputs and CPU reference.

```sh
for lines in 256 1024; do
  ZLOCM_ARCH=gfx1250 ZLOCM_CACHE=off ZLOCM_RUN_LINES="$lines" \
    cargo test -p zlocm-hip --test features more_than_256_vgprs -- --exact
done
```

At 1,024, 2,048 and 4,096 run lines, `fmha_bf16_pertokenBf16_hd64_128x256.co` translated in 0.21–0.24 s and
assembly exceeded 45 s with 1.2–1.9 GiB peak RSS. The larger `mla_a8w8_qh8_1tg_8mx3_32nx4_np_3p.co` translated
in 1.19–1.99 s and assembly exceeded 180 s with 13.4–14.9 GiB peak RSS.

On an RTX A6000, the `add_one` capture above took 0.78 s with an empty cache and 0.42 s with the cache populated,
including Python and HIP startup. With caching disabled, separate runs at 7 and 40 run lines also produced the same
output bytes.

## Regenerate

Regenerate generated files from their inputs. `cargo xtask help` lists the generators built into the workspace.
Commands that take a ROCm image use its headers, libraries or compiler tools and write output as the calling user.

| command | rewrites | from |
|---|---|---|
| `cargo xtask bindgen [IMAGE]` | ROCm bindings and ABI export manifests, including HIP dispatch tables and NVIDIA sparse bindings. See [Bindings and exports](#bindings-and-exports). | headers and shared libraries from the ROCm environment, plus local cuSPARSE and cuSPARSELt headers |
| `cargo xtask gen hipsolver` | `tests/integration/common/solver_api.rs` (zlocm-solver itself has no generated code) | `crates/zlocm-solver-sys/src/solver.rs` and the export list |
| `cargo xtask gen rocblas [CUBLAS_API_H]` | `crates/zlocm-rocblas/src/forward.rs` (cuBLAS forwarding and batch or integer-width adapters) | `crates/zlocm-rocblas-sys/src/rocblas.rs`, the export list, the hand-written functions of `crates/zlocm-rocblas/src` and `csrc`, and the CUDA toolkit's `cublas_api.h` |
| `cargo xtask gen rocblas-tests` | `tests/integration/rocblas_blas.rs` and `tests/integration/rocblas_capture.rs` | `crates/zlocm-rocblas-sys/src/rocblas.rs` and the export list |
| `cargo xtask gen rocsolver-log SRC` | `crates/zlocm-rocsolver/src/log/logtab.rs` (each typed function's rocsolver-bench arguments and level-1 template trace line, for the logger) | rocSOLVER 7.2.4's sources: SRC is a checkout's `rocsolver/library/src` (ROCSOLVER_ENTER_TOP of each impl, ROCSOLVER_ENTER of the template it calls) |
| `cargo xtask gen-isa [IMAGE]` | `crates/zlocm-isa/src/tables/` and `tests/data/<arch>/{opcodes,forms}.txt` for gfx950 and gfx1250 | the instruction encodings disassembled with ROCm's `llvm-mc` |
| `tests/data/rand/gen.sh IMAGE` | `tests/data/rand/*.txt` | real rocRAND's host generators (`gen.cpp`) run on the CPU in the image, with `hipstub.c` in place of the HIP runtime |
| `crates/zlocm-dnn/gen/ck_instances.py CK OUT ORIGINS` | `crates/zlocm-dnn/src/conv/ck_table.rs` (each grouped-convolution instance MIOpen's CK solvers search on gfx950, and each factory's instances in order) and `tests/integration/common/ck_origins.rs` (where each factory instance comes from in composable_kernel's headers: its C++ type and the headers declaring it, for `dnn_conv_ck_amd.rs`) | composable_kernel's instance lists and device-operation headers: CK is a checkout's `projects/composablekernel` of the rocm-libraries release MIOpen is built from |
| `cargo xtask gen miopen-asm MIOPEN COMGR` | `crates/zlocm-dnn/asm/gfx950.zst` (MIOpen's Winograd V30 and GTC NHWC assembly kernels, assembled for gfx950 as MIOpen's `comgr::BuildAsm` assembles them; one zstd frame of name, size, code object records) | MIOpen's sources (MIOPEN is a checkout's `projects/miopen` of the rocm-libraries release MIOpen is built from) and ROCm 7.2.4's `libamd_comgr.so.3` (COMGR) |
| `cargo xtask gen miopen-gtc MIOPEN` | `crates/zlocm-dnn/src/conv/gtc_table.rs` (the GTC NHWC solvers' performance-config lists and `HeuristicInit` macro tiles) | MIOpen's `src/solver/conv/conv_asm_implicit_gemm_gtc_{fwd,bwd,wrw}_nhwc.cpp` |
| `python3 crates/zlocm-dnn/kernels/conv_fft.py MIOpenConvFFT.cl crates/zlocm-dnn/kernels/conv_fft.cuh` | the CUDA port of MIOpen's FFT kernels | ROCm 7.2.4's `MIOpenConvFFT.cl` |
| `tests/data/build.sh [IMAGE]` | `tests/data/<arch>/*.co` and their `.s`, plus `tests/data/offload-gfx1250.bin` | `tests/data/kernels/*.hip`, with the image's hipcc and clang-offload-packager. A `// arch: A B` first line limits the architectures. |

After a ROCm upgrade, compare the export lists and run the census tests against the new `opcodes.txt` and `forms.txt`.

### Bindings and exports

`cargo xtask bindgen` regenerates the source modules below. Bindings live under the corresponding `*-sys/src/`
directory. For generated ABI manifests, use the paths in `zlocm-libs::LIBS`. RCCL maintains its export list by
hand. [Library registry](../crates/zlocm-libs/src/lib.rs) · [Bindgen](../crates/zlocm-bindgen/src/main.rs)

| library family | generated bindings and additional files |
|---|---|
| HIP | `hip.rs` and the `api-names.txt` and `api-tables.txt` files in `crates/zlocm-hip-sys/` |
| hipBLAS and hipBLASLt | `blas.rs` |
| hipSOLVER, rocBLAS and rocSOLVER | `solver.rs`, `rocblas.rs` and `rocsolver.rs` |
| rocSPARSE, hipSPARSE and hipSPARSELt | `rocsparse.rs`, `cusparse.rs`, `sparse.rs` and `cusparselt.rs` |
| rocFFT, hipFFT and hipFFTW | `fft.rs` |
| rocRAND and hipRAND | `rand.rs` |
| MIOpen | `miopen.rs` |
| HSA, hipRTC, AMD SMI and ROCm SMI | `hsa.rs`, `hiprtc.rs` and `smi.rs` |

## Tests

Run the workspace checks before submitting a change. The full test run needs an NVIDIA GPU and CUDA driver,
`ptxas`, Compute Sanitizer, Docker with NVIDIA CDI, `ZLOCM_IMAGE`, `ZLOCM_MODEL`, `ZLOCM_NCCL` and the NVIDIA
library dependencies in `ZLOCM_NVIDIA_LIBS` when they are outside the toolkit. The kernel variants also need
nvPTXCompiler. The first run can fetch the pinned packages listed above. The `hip_trace` test uses `apt` for its
rocprofiler dependency. Each test that needs a missing dependency reports how to provide it.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
ZLOCM_IMAGE=IMAGE cargo test --workspace --no-fail-fast
```

Run a suite on its own while making changes. The workspace command also runs the unit tests and library integration
tests. [Test inventory](../tests/README.md)

| command | coverage |
|---|---|
| `cargo test -p zlocm-ptx` | translation, PTX splitting and the opcode and encoded-form census for both ISAs |
| `cargo test -p zlocm-cli --test exports` | released symbols and symbol versions against the ABI manifests |
| `cargo test -p zlocm-hip --test variants` | alternate ISA, separate compilation, small PTX pieces and global LDS |
| `cargo test -p zlocm-cli --test sanitizer -- --nocapture` | Compute Sanitizer memcheck on supported GPU test binaries |
| `ZLOCM_IMAGE=IMAGE cargo test -p zlocm-cli --test image` | application compatibility, including library consumers, PyTorch, Triton, SGLang and the HSA and SMI tools |

### HIP link tests

Run `cargo test -p zlocm-comgr --lib` to check bundle selection and SPIR-V marker conversion on the CPU.
The HIP link test uses ROCm 7.2.4's COMGR by default. Set `ZLOCM_TEST_COMGR` to the path to
`libamd_comgr.so.3` from another SDK. The retry test checks both kernel symbols and exercises raw SPIR-V
and plain and compressed bundles on the CPU.

```sh
ZLOCM_TEST_COMGR=/path/to/libamd_comgr.so.3 ZLOCM_ARCH=gfx1250 \
  cargo test -p zlocm-hip --test link spirv_link_can_retry_after_incomplete_or_rejected_input -- --exact
```

### Cluster tests

Set `rocm_clang` to the Clang executable from the ROCm 7.14.1 SDK to compile the cluster fixtures. With the
replacement HIP library on `LD_LIBRARY_PATH`, run the translation checks and the GPU test with the gfx1250 profile.
The cooperative case checks grid capacity on the full device and on a CU-masked stream, split barriers,
early workgroup departure, and up to 320 KiB of LDS per workgroup. It reads back the captured kernel parameters,
clones the graph, unloads the module, and verifies three replays across two executables.

```sh
"$rocm_clang" --target=amdgcn-amd-amdhsa -mcpu=gfx1250 -mcode-object-version=6 -nogpulib -O2 \
  tests/data/kernels/cluster.ll -o /tmp/cluster.hsaco
sed 's/"2,1,1"/"1024,1024,1024"/' tests/data/kernels/cluster.ll > /tmp/cluster-dynamic.ll
"$rocm_clang" --target=amdgcn-amd-amdhsa -mcpu=gfx1250 -mcode-object-version=6 -nogpulib -O2 \
  /tmp/cluster-dynamic.ll -o /tmp/cluster-dynamic.hsaco
"$rocm_clang" --target=amdgcn-amd-amdhsa -mcpu=gfx1250 -mcode-object-version=6 -nogpulib -O2 \
  tests/data/kernels/cooperative_cluster.ll -o /tmp/cluster-cooperative.hsaco
ZLOCM_ARCH=gfx1250 target/release/zlocm check /tmp/cluster.hsaco /tmp/cluster-dynamic.hsaco /tmp/cluster-cooperative.hsaco
ZLOCM_ARCH=gfx1250 compute-sanitizer --tool memcheck --error-exitcode 1 \
  python tests/image/hip_cluster.py /tmp/cluster.hsaco /tmp/cluster-dynamic.hsaco /tmp/cluster-cooperative.hsaco
```

The explicit node tests check cluster attributes, argument ownership, cloning, and executable updates. The wide
test also checks independent barrier storage, child graph replacement, CU-masked execution, and capture of an
already instantiated executable.

```sh
ZLOCM_ARCH=gfx1250 compute-sanitizer --tool memcheck --error-exitcode 1 \
  python -B tests/image/hip_cluster_explicit_graph.py /tmp/cluster.hsaco /tmp/cluster-dynamic.hsaco
ZLOCM_ARCH=gfx1250 compute-sanitizer --tool memcheck --error-exitcode 1 \
  python -B tests/image/hip_cluster_wide_graph.py /tmp/cluster-cooperative.hsaco
```

The same flags build the multicast, tensor DMA, and call fixtures. They verify GPU results using fused blocks,
separate blocks with shared LDS, and separate blocks with LDS in device memory.
The named-barrier fixture checks that signaling returns before waiting and that each workgroup has its own state.

```sh
for case in multicast tensor local_call callable named workgroup; do
  "$rocm_clang" --target=amdgcn-amd-amdhsa -mcpu=gfx1250 -mcode-object-version=6 -nogpulib -O2 \
    "tests/data/kernels/cluster_$case.ll" -o "/tmp/cluster-$case.hsaco"
  ZLOCM_ARCH=gfx1250 target/release/zlocm check "/tmp/cluster-$case.hsaco"
  ZLOCM_ARCH=gfx1250 compute-sanitizer --tool memcheck --error-exitcode 1 \
    python -B "tests/image/hip_cluster_$case.py" "/tmp/cluster-$case.hsaco"
done
```

The HSA cluster tests check dispatch packet contents, dependency ordering, and peer data in fused and separate-block
launches. The ordinary AQL test checks publication between split workgroup barrier operations, including in
partial workgroups and called functions. The sampling fixture checks every logical workgroup and a sampled PC
inside a called function.

```sh
"$rocm_clang" --target=amdgcn-amd-amdhsa -mcpu=gfx1250 -mcode-object-version=6 -nogpulib -O2 \
  tests/data/kernels/cluster_aql.ll -o /tmp/cluster-aql.hsaco
"$rocm_clang" --target=amdgcn-amd-amdhsa -mcpu=gfx1250 -mcode-object-version=6 -nogpulib -O2 \
  tests/data/kernels/cluster_sampling.ll -o /tmp/cluster-sampling.hsaco
"$rocm_clang" --target=amdgcn-amd-amdhsa -mcpu=gfx1250 -mcode-object-version=6 -nogpulib -O2 \
  tests/data/kernels/cluster_workgroup.ll -o /tmp/cluster-workgroup.hsaco
ZLOCM_ARCH=gfx1250 target/release/zlocm check /tmp/cluster-aql.hsaco /tmp/cluster-sampling.hsaco /tmp/cluster-workgroup.hsaco
ZLOCM_ARCH=gfx1250 ZLOCM_TEST_CLUSTER_WORKGROUP_CODE_OBJECT=/tmp/cluster-workgroup.hsaco ZLOCM_SPLIT_BYTES=0 \
  cargo test -p zlocm-hsa --test hsa cluster::ordinary_aql_workgroups_can_publish_after_a_split_signal -- --exact
ZLOCM_ARCH=gfx1250 ZLOCM_TEST_CLUSTER_AQL_CODE_OBJECT=/tmp/cluster-aql.hsaco \
  cargo test -p zlocm-hsa --test hsa cluster::extended_aql_packets_select_the_cluster_shape -- --exact
ZLOCM_ARCH=gfx1250 ZLOCM_TEST_CLUSTER_SAMPLING_CODE_OBJECT=/tmp/cluster-sampling.hsaco \
  cargo test -p zlocm-hsa --test hsa sampling::pc_sampling_records_cluster_workgroup_coordinates -- --exact
```

### HIP and HSA prefetch tests

The HIP prefetch fixture checks both launch APIs, invalid descriptors, and stream capture. Set `rocm_sdk` to the
ROCm 7.14.1 SDK root and `zlocm_lib` to the directory with the staged HIP library. The fixture tests expected CUDA
API errors during capture invalidation, so run memcheck with API error reporting disabled.

```sh
"$rocm_clang" --target=amdgcn-amd-amdhsa -mcpu=gfx1250 -mcode-object-version=6 -nogpulib -O2 \
  tests/data/kernels/prefetch.ll -o /tmp/prefetch.hsaco
cc -std=c11 -D__HIP_PLATFORM_AMD__ -I "$rocm_sdk/include" tests/image/hip_prefetch.c \
  -L "$zlocm_lib" -l:libamdhip64.so.7 -o /tmp/hip-prefetch
ZLOCM_ARCH=gfx1250 LD_LIBRARY_PATH="$zlocm_lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" \
  compute-sanitizer --tool memcheck --report-api-errors no --error-exitcode 1 /tmp/hip-prefetch /tmp/prefetch.hsaco
```

Use `nsys profile --trace=cuda --cuda-graph-trace=node --sample=none --cpuctxsw=none` with the same environment
to record GPU order. `nsys stats --report cuda_gpu_trace` shows the prefetch and user kernel on the same stream.

The HSA fixture reuses `prefetch.hsaco` to exercise both metadata addressing modes and verify that a reused
ring slot carries no stale prefetch request.

```sh
ZLOCM_ARCH=gfx1250 ZLOCM_TEST_PREFETCH_CODE_OBJECT=/tmp/prefetch.hsaco \
  cargo test -p zlocm-hsa --test hsa metadata::metadata_prefetches_both_address_modes -- --exact
```

### Run and replay test suites

Pass the case name and `-- --exact` to run a single application test. PyTorch OpInfo writes its per-case results to
`target/opinfo.jsonl`. The first run compiles kernels that subsequent runs can load from the kernel cache.

```sh
ZLOCM_IMAGE=IMAGE cargo test -p zlocm-cli --test image torch_rocblas -- --exact --nocapture
```

`tests/run.py` saves each job's log and exit status under `target/checks` by default. Use `--out DIR` before the
subcommand to choose a directory. If Cargo fails to start, the runner logs the error for that job and continues.
Pass the saved `report.json` to `retry` to rerun failed and unfinished jobs in a separate directory.

The CPU group needs `ptxas` for the ISA census. The GPU group runs native tests and Compute Sanitizer. Pass
`--case` once per exact application test name.

```sh
python3 tests/run.py run cpu
python3 tests/run.py run gpu
ZLOCM_IMAGE=IMAGE python3 tests/run.py run app --case torch_smoke --case torch_soak
python3 tests/run.py retry target/checks/RUN/report.json
python3 tests/run.py compare REFERENCE CANDIDATE --case consumers --case torch_smoke
```

`compare` runs each case against both references and keeps their output and exit codes. Use
`zlocm-check-compat --all DIR` on the corresponding library files to separate ABI differences from execution
failures. For an unversioned symbol, the check accepts a replacement's default ELF version. For a versioned
symbol, it checks the exact version. Use the export and application tests to check the linked libraries and
the behavior of their entry points.

### Runtime measurements

Run `python3 tests/bench_runtime.py --library-dir target/zlocm` to compare CUDA and ZLOCm on one GPU. The script
checks the kernel and SAXPY results, warms both paths and reports the median host call time across rounds. The
measurements cover device queries, kernel and SAXPY submission, and synchronization on an idle stream. They
include Python FFI cost.

Use the `torch_soak` application test to check a repeated PyTorch workload. The test logs GPU live and reserved
memory, free device memory, resident host memory, open file descriptors and threads after warm-up. It checks
output values and live GPU allocations at each sample. Run `torch_soak.py --iterations N --sample-every M` to
change the iteration count and sampling frequency. Add `--seconds S` to keep the workload running for at least
that many seconds after warm-up. [Measured results](WORK_ITEMS.md#verification)

```sh
cargo zlocm-run IMAGE python /zlocm/tests/image/torch_soak.py --seconds 30 --sample-every 4096
```

### GPU memory checks

The sanitizer runner uses `cargo test --no-run` to build GPU test executables. It disables the kernel cache and
runs one test thread per executable because concurrent module loads can deadlock under instrumentation. The runner
excludes the trap test, the variant runner and RCCL. NCCL can return errors when probing driver features.

Memcheck reports CUDA API errors for ordinary tests. The runner suppresses that reporting for HIP capture, reset,
invalid-capture and stale IPC handle tests that assert those errors. Memory checking still runs in those cases. It sets
`ZLOCM_TEST_MEMCHECK=1` to omit wall-clock assertions in the two large rocSOLVER benchmarks while preserving their
numerical checks. Regular runs enforce those timing assertions.

For new translation code that moves state or addresses, run the translation tests and `zlocm check` before running
the affected kernel tests under memcheck. To check a single test executable, build it and use the executable path
Cargo prints in place of `TEST_EXE`.

```sh
cargo test -p zlocm-hip --test kernels --no-run
ZLOCM_CACHE=off compute-sanitizer --tool memcheck --error-exitcode 1 TEST_EXE --test-threads=1
```

The trap test is opt-in through `ZLOCM_FAULT_TESTS=1`. It intentionally faults the GPU and can affect other
processes on that device.

## Working with images

- Check free space with `df -h` before extracting from a whole image. The gfx950 objects can occupy about 35 GB
  uncompressed. Process one object at a time and save only the analysis results.
- Use `docker run --user` for mounted output, as `cargo xtask` does. Delete root-owned output through a container.
- Pass `zlocm extract OUT LIST` one path per line in `LIST`. The tool reuses an existing object if its bytes match
  and records saved objects in `OUT/index.tsv`. `OUT/machs.tsv` counts the objects found in the inputs. The command
  reports output errors and exits unsuccessfully after processing the remaining inputs.
