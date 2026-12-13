# Development

Use this guide to build, run and verify ZLOCm. [Requirements](#requirements) · [Tests](#tests) ·
[Environment variables](#environment-variables) · [Regenerate](#regenerate)

See [Architecture](ARCHITECTURE.md) for implementation details and [AGENTS.md](../AGENTS.md) for repository rules.

## Requirements

- Rust 1.88 or newer with the `x86_64-unknown-linux-musl` target (`rustup target add x86_64-unknown-linux-musl`:
  zlocm's `rocminfo` and `offload-arch` are linked statically, to run in any image), a C compiler (`cc`), binutils
  (`nm`, `readelf`) and Python 3.
- For the tests: an NVIDIA GPU and driver (`libcuda.so.1`). Without one, or without anything else a test needs, the
  test fails, saying what is missing.
- The CUDA 13 toolkit (`/usr/local/cuda`), for cuBLAS and cuBLASLt, `ptxas` (`zlocm check`, `zlocm precompile`, the
  translation tests), `compute-sanitizer` (the sanitizer test) and `libnvptxcompiler_static.a` (zlocm-so's
  `libnvptxcompiler.so`).
- For running ROCm images: Docker with the NVIDIA container toolkit's CDI devices (`--device nvidia.com/gpu=all`)
  and a ROCm image. The examples call it `IMAGE` (one with ROCm 7.2.4 and torch 2.11); programs take it as an
  argument, the tests and the generators from `ZLOCM_IMAGE`.

## Build

```
cargo build                            # every crate, and every library (zlocm-so) in target/debug
cargo build --release                  # the same in target/release
cargo build --release -p zlocm-tools   # target/release/zlocm, the command line tool
```

`crates/zlocm-so` links each library (`LIBS` of `crates/zlocm-libs`) as a shared library with the real one's soname
and exports (see "Symbols and versions" in [ARCHITECTURE.md](ARCHITECTURE.md)): `target/<profile>/libamdhip64`,
`libhipblas`, `libhipblaslt`, `librccl`, `libhipfft`, ..., `libMIOpen`; its build script makes CUDA's static
nvPTXCompiler a shared `libnvptxcompiler.so` in its output directory (none when the toolkit has none). Cargo names a
binary target's file after the target, so these files lack the soname's `.so.N`: zlocm's programs and tests build
the release ones and place each under its soname in `target/zlocm` (`target/zlocm/libamdhip64.so.7`,
`libhipblas.so.3`, ..., `libnvptxcompiler.so`), which is where to take them from (`zlocm_cli::build`). The CLI build also stages checksum-pinned AMD rocFFT,
rocBLAS, hipBLASLt and roctracer packages. It fetches them on first use and accepts local package paths through
`ZLOCM_ROCFFT_DEB`, `ZLOCM_ROCBLAS_DEB`, `ZLOCM_HIPBLASLT_DEB` and `ZLOCM_ROCTRACER_DEB`.

`.cargo/config.toml` defines the CLI commands. Run them from the repository. The run, install and compatibility
commands build the replacement libraries as needed.

```
cargo zlocm-run IMAGE COMMAND...       # COMMAND in a ROCm image on zlocm (below)
cargo zlocm-check-compat DIR...        # compare the exported ABI of the libraries eligible for host install
cargo zlocm-install [--undo] DIR...    # zlocm's libraries linked in place of those under DIR ("Without Docker")
```

## Run a ROCm image on zlocm

```
cargo zlocm-run [-v VOLUME | -e VAR[=VALUE]]... IMAGE COMMAND...
cargo zlocm-run IMAGE python -c "import torch; print(torch.cuda.get_device_name())"
```

`zlocm-run` builds the replacement libraries and bind-mounts them over matching files under ROCm, PyTorch, Triton
and other installed packages. The library list and NVIDIA dependencies are defined in
[`zlocm-libs::LIBS`](../crates/zlocm-libs/src/lib.rs). A library with NVIDIA dependencies is replaced when all of them
are available. `ZLOCM_KEEP` retains selected installed libraries. The runner also mounts `rocminfo`, `offload-arch`,
the pinned AMD companion libraries, the CUDA dependencies, the kernel cache and `tests/` at `/zlocm/tests`.

Use `-v` for additional mounts and `-e` for environment variables. The runner passes selected variables through
itself, including `ZLOCM_LOG` and `ZLOCM_ARCH`. See the [environment variable reference](#environment-variables).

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
| `ZLOCM_KEEP` | zlocm-run | space-separated sonames of math libraries (`LIBS` of `crates/zlocm-libs`) that stay the image's own, which then run translated (the `rocrand_bits` test sets `librocrand.so.1`) |
| `ZLOCM_MODEL` | application suite (`image`) | local Hugging Face model directory for the SGLang decode test (Qwen2.5-0.5B-Instruct) |
| `ZLOCM_FAULT_TESTS` | zlocm-hip tests | `1` enables the intentional GPU trap test, including when selected by the architecture test runner |
| `HIPRTC_COMPILE_OPTIONS_APPEND`, `HIPRTC_LINK_OPTIONS_APPEND`, `HIPRTC_USE_RUNTIME_UNBUNDLER`, `GPU_ENABLE_WGP_MODE` | libhiprtc, libamdhip64 (`hipLink*`) | as AMD's: options appended to every hipRTC compile; (read, unused, as AMD's); `1` or `true`: bundled bitcode in links unbundled by the runtime; `0`: hipRTC compiles with `-mcumode` |
| `ROC_GLOBAL_CU_MASK` | libamdhip64 | a hex CU mask every stream's kernels and graphs run under, as CLR's: and'ed with a stream's own mask, cooperative launches too; the device reports the CUs it leaves (SM partitions, `imp/cumask.rs`) |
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
| `ZLOCM_VERBOSE` | `zlocm coverage`, `check` | print failing kernels and where translation time goes |
| `ZLOCM_PTXAS` | the translation tests (`zlocm-ptx`) | the ptxas that assembles every instruction form's translation (else the path's, else `/usr/local/cuda/bin`'s; the tests fail without one) |
| `ZLOCM_PTXAS_MIB` | `zlocm check`, `precompile` | memory ptxas runs may use together (three quarters of the available by default) |
| `ZLOCM_SM`, `ZLOCM_MAX_KIB`, `ZLOCM_LIST_ONLY` | `zlocm precompile` | target (86 by default); leave out larger functions; only list those left to compile, writing their PTX to a directory |

zlocm-run passes on `ZLOCM_LOG`, `ZLOCM_ARCH`, `ZLOCM_TRACE`, `ZLOCM_TENSILE`, `ZLOCM_CACHE`, `ZLOCM_DUMP` and the
libraries it mounts; any other variable needs `-e` (`cargo zlocm-run -e ZLOCM_GLOBAL_LDS=1 IMAGE ...`).

A kernel whose compilation takes 10 seconds or more says so on stderr (`zlocm: kernel ...: translated in ... s, ... PTX
lines compiled by CUDA in ... s (cached)`); the next process loads it from the cache. Delete the directory to empty it;
entries of old translations are not removed by themselves.

## Find what to implement next

Run the workload and read the log: the first `zlocm: unimplemented <name>` before a failure is the next function.
To see everything a workload calls:

```
ZLOCM_LOG=trace cargo zlocm-run IMAGE python script.py 2>&1 | grep '^zlocm:' | sort | uniq -c | sort -rn
```

## Implement a function

### HIP

1. Print its generated signature: `cargo xtask sig hipFoo`.
2. Write `hipFoo(...)` with that signature in the module of its area under `crates/zlocm-hip/src/imp/` (`device`,
   `memory`, `stream`, `graph`, `launch`, ...). A pointer to one value that must not be null (an output, or a
   struct read) is taken as `Option<&mut T>` / `Option<&T>` (`entry::FromC` converts it): `let Some(p) = p else {
   return hipErrorInvalidValue };`, then plain reads and writes. Without raw pointer or handle arguments left, it
   is a `pub fn`; otherwise `pub unsafe fn`. Use the helpers in `imp/ctx.rs` (`ctx::bind()` for the driver with
   the current device's context made current, `cu!` for a CUDA call whose error is returned, `tri!` for a
   `Result<_, hipError_t>`) and `imp/conv.rs` (pointers, streams, memory locations).
3. Add the name to the list in `crates/zlocm-hip/src/lib.rs`: `cargo xtask implement hipFoo`. The macro fails to
   compile if the name is not an exported declaration, and if the signatures differ (beyond those Options).
4. Add a test: GPU behaviour in `tests/integration/hip_cuda.rs` (plain API) or `hip_runtime.rs` (copies, managed
   and virtual memory, pools, streams, graphs, cooperative launches), or `tests/unit/zlocm-hip/` when no GPU is
   involved.
5. A CUDA driver function not yet loaded goes into the `driver!` list in `crates/zlocm-cuda/src/lib.rs`, with its
   exported symbol name (`cuMemAlloc_v2`, not the header's `cuMemAlloc`).

Exports no header declares are written by hand in `crates/zlocm-hip/src/extra.rs`.

### hipBLAS and hipBLASLt

hipBLAS is AMD's port onto rocBLAS and rocSOLVER: `crates/zlocm-blas/build.rs` generates, at build time, each
function that passes its arguments to the rocBLAS function of its name; a function hipBLAS's `hipblas.cpp` writes
otherwise is written by hand in `crates/zlocm-blas/src/hipblas.rs` and named in build.rs's `BY_HAND` lists. A hipBLASLt
function is written in `hipblaslt.rs` with the generated signature and listed in `blas_entry_points!`
(`crates/zlocm-blas/src/lib.rs`); a `hipblaslt_ext` C++ function is written in `ext.rs` under its mangled name,
listed in the macro's last list. Tests go to `tests/integration/blas.rs` or `blaslt.rs`.

### hipSPARSE and hipSPARSELt

A hipSPARSE function is a translation of ROCm's `amd_detail` one into zlocm-rocsparse's `rocsparse_*`, in the module
of `crates/zlocm-sparse/src/` of its kind (`thin.rs`: argument conversion only, `conversion.rs`, `generic.rs`,
`auxiliary.rs`); a semantic fix belongs in zlocm-rocsparse. hipSPARSELt's functions are in
`crates/zlocm-sparselt/src/hipsparselt.rs`, its kernels in `kernels/sparselt.cu`, the C++ symbols it exports in
`csrc/hipsparselt_ostream.cpp`.
Tests go to `tests/integration/sparse*.rs` and `sparselt.rs`.

### rocSPARSE

A function of `crates/zlocm-rocsparse/exports-rocsparse.txt` is written in the module of its family (`level1.rs`,
`level2.rs`, `solve.rs`, `precond.rs`, `conversion.rs`, `generic.rs`, `gdescr.rs`, ...) with the generated signature's
argument types (references for pointers it writes, as `FromC` converts) and listed in that module's
`rocsparse_entry_points!`; one not declared by the header is written by hand in `extra.rs`. Kernels go to
`cu/<family>.cu` (one fat binary each, listed in `fatbins!` of `src/kernels.rs`), instantiated per type with the
`INST_*` macros of `cu/common.cuh`; nvcc compiles the changed files only, in parallel. Tests go to
`tests/integration/rocsparse_<family>.rs`, with the helpers of `common/sparse.rs` (random CSR matrices, CPU references,
one test body for the four value types).

### RCCL

`crates/zlocm-rccl/exports-rccl.txt` (written by hand) lists librccl's exports; each is defined in
`crates/zlocm-rccl/src/lib.rs`, most as `forward!` to NCCL's function of the same name (all-reduce with bias in
`bias.rs`). Tests go to
`tests/integration/rccl.rs` and `tests/image/torch_rccl.py`.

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
their packet processor), `exec.rs` (code objects, executables, the loader extension) and `ext.rs` (images, PC
sampling, the rest); `hip.rs` holds the HIP functions it calls. Follow ROCr 7.2.4's source for values and errors and
cite it. Tests go to `tests/integration/hsa.rs`, `tests/image/hsa_dispatch.c` (the `hsa_dispatch` test) and the
`hsa_rocminfo` test. ROCm's rocminfo needs `HSA_ENABLE_DTIF=1` to skip its KFD check (zlocm-run mounts zlocm's own
`rocminfo` over it otherwise).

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
`cargo zlocm-install --undo VENV` restores the original files. PyTorch wheels for ROCm 7.0, 7.1 and 7.2 have been
tested. ROCm 6 predates the supported source ISAs. [Library registry](../crates/zlocm-libs/src/lib.rs)

## Kernels

```
target/release/zlocm ptx FILE KERNEL [SM]     # the PTX of one kernel in FILE (code object or binary), for ZLOCM_ARCH
target/release/zlocm coverage FILE...         # how many kernels translate, and why the others do not
target/release/zlocm check FILE...            # coverage, plus each translation assembled by ptxas
target/release/zlocm precompile FILE...       # compile the shared functions of FILE's kernels into the cache
target/release/zlocm extract OUT LIST         # the code objects of the files in LIST, once each, by content hash
```

`zlocm coverage` translates on every core (`ZLOCM_THREADS` to limit it: a whole library needs about 2 GB of memory
per thread) and writes nothing. Over a whole library it runs inside the image (mount `target/release/zlocm`) or on a
copy of the library. `ZLOCM_VERBOSE=1` prints each failing kernel's name, and where translation time goes (a
histogram and the slowest kernels, with their PTX size).

`zlocm precompile` fills the kernel cache (`ZLOCM_CACHE`) with the functions that kernels compile apart (torch's
dtype-casting functions: about 600 MB for libtorch_hip.so, a few minutes of ptxas each), so that no process pays for
them. It needs as much memory as ptxas does: run it in a memory-capped scope.

Long PTX functions and kernels are cut into pieces before CUDA compilation. After changing the translation, `cargo test -p
zlocm-ptx` checks that every test kernel cut in pieces of 7 and 40 lines is the uncut code once the pieces are put
back, and zlocm-hip's `variants` test runs the kernel tests with pieces of 7 lines. Run new kernel code on the GPU under
`compute-sanitizer --tool memcheck` first (`ZLOCM_CACHE=off`). The tool reports invalid accesses during the test.
[GPU memory checks](#gpu-memory-checks)

Debugging a kernel that runs but computes the wrong thing, in zlocm-run:

- `ZLOCM_DUMP=DIR` writes each code object (`<hash>.co`) and each kernel's PTX (`<hash>-<name prefix>-<name hash>.ptx`,
  `-global-lds` before `.ptx` for a translation with LDS in global memory; the full name on its first line). Disassemble
  with the image's `llvm-objdump -d`.
- `ZLOCM_TRACE='[KERNEL_PART@]PC:REG,REG;...'` prints the registers (`v<n>`, `s<n>`, `exec`, `vcc`) of every
  active lane before the instruction at code-object address `PC` (hex, as `llvm-objdump` shows it).
- `ZLOCM_DOCKER_ARGS="-v /usr/local/cuda:/usr/local/cuda:ro"` lets the container run the host's
  `compute-sanitizer`, which finds misaligned and out-of-bounds accesses of translated kernels.
- A feature kernel in `tests/data/kernels/features.hip` with its test in `tests/integration/hip_features.rs`
  reproduces an instruction group in isolation. Single instructions in inline assembly, checked against a CPU
  model, go to the instruction tests' kernel files (`valu.hip`, `valu12.hip`, `convert.hip`, `scalar.hip`,
  `memory.hip`, `matrix2.hip`; [tests/README.md](../tests/README.md)).
- `cargo test -p zlocm-ptx every_` translates every opcode and every encoded form of both architectures
  (`tests/data/<arch>/opcodes.txt`, `forms.txt`) and lists those that fail, with why.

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
| `tests/data/build.sh [IMAGE]` | `tests/data/<arch>/*.co` and their `.s` (a source whose first line is `// arch: A B` only for those) | `tests/data/kernels/*.hip`, with the image's hipcc |

After a ROCm upgrade, check what changed in the export lists, and run the census tests on the new `opcodes.txt` and
`forms.txt`: a new opcode or form shows there.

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

Run individual suites during development. The full workspace command runs these alongside the unit tests and
library integration tests. [Test inventory](../tests/README.md)

| command | coverage |
|---|---|
| `cargo test -p zlocm-ptx` | translation, PTX splitting and the opcode and encoded-form census for both ISAs |
| `cargo test -p zlocm-cli --test exports` | released symbols and symbol versions against the ABI manifests |
| `cargo test -p zlocm-hip --test variants` | alternate ISA, separate compilation, small PTX pieces and global LDS |
| `cargo test -p zlocm-cli --test sanitizer -- --nocapture` | Compute Sanitizer memcheck on supported GPU test binaries |
| `ZLOCM_IMAGE=IMAGE cargo test -p zlocm-cli --test image` | application compatibility, including library consumers, PyTorch, Triton, SGLang and the HSA and SMI tools |

Append a test name to select a single case, for example
`ZLOCM_IMAGE=IMAGE cargo test -p zlocm-cli --test image torch_smoke`. PyTorch OpInfo writes its per-case results to
`target/opinfo.jsonl`. JIT compilation makes the first run longer than a run using the kernel cache.

### GPU memory checks

The sanitizer runner builds the GPU test executables with `cargo test --no-run` and runs them under memcheck with
one test thread per executable. Concurrent module loading within a test process can deadlock under instrumentation.
It disables the kernel cache during these runs. The trap test, the nested variant runner and RCCL are outside the
sanitizer suite. RCCL's NCCL backend probes driver features with calls that may return errors by design.

Memcheck reports CUDA API errors for ordinary tests. The runner suppresses that reporting for HIP capture, reset
and invalid-capture tests that assert those errors. Memory checking still runs in those cases. It sets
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

- Images are tens of GB and hold thousands of code objects (an image's gfx950 objects alone are about 35 GB
  uncompressed). Check free space (`df -h`) before extracting from a whole image, and never write a disassembly
  per code object to disk: process one object at a time and keep only the result.
- Containers run as root, so files they write into a mounted directory are root's. Run the container as the
  calling user (`docker run --user`, as `cargo xtask` does), or delete them through a container.
- Extract code objects with `zlocm extract OUT LIST` (paths in `LIST`, one per line): it writes each object of a
  known architecture once, by content hash, with `OUT/index.tsv` saying where each came from.
