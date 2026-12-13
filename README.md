# ZLOCm

ZLOCm runs existing ROCm binaries on NVIDIA GPUs. It replaces ROCm libraries and translates `gfx950` and
`gfx1250` kernels to PTX on first use.

ZLOCm implements HIP on the CUDA driver. Its math and collective libraries use cuBLAS, cuBLASLt, cuSPARSE,
cuSPARSELt, cuSOLVER, cuFFT, cuDNN and NCCL alongside native and translated kernels. The HSA runtime uses HIP.
AMD SMI and ROCm SMI use NVML.

Use ZLOCm to check ROCm application behavior on NVIDIA hardware. Measure AMD performance on an AMD GPU.

## Quick start

Install Rust 1.88 or newer, a C compiler, binutils, Python 3, an NVIDIA driver and the CUDA 13 toolkit on Linux.
For `zlocm-run`, enable NVIDIA CDI in Docker and use a ROCm 7.2.4 environment with PyTorch 2.11.
[Build requirements](docs/DEVELOPMENT.md#requirements)

```sh
rustup target add x86_64-unknown-linux-musl
cargo zlocm-run IMAGE python -c 'import torch; print(torch.cuda.get_device_name())'
```

Pass the Docker reference as `IMAGE`. `cargo zlocm-run` builds and mounts the replacement libraries over the
copies in ROCm and packages such as PyTorch. The runner checks for optional NVIDIA dependencies before mounting
the libraries that need them. Set `ZLOCM_LOG=trace` to log API calls.
[Run options and dependencies](docs/DEVELOPMENT.md#run-a-rocm-image-on-zlocm)

### Use an existing Python environment

Set `VENV` to the path of an environment with a ROCm PyTorch wheel. Run the ABI check, then install the links.

```sh
cargo zlocm-check-compat VENV
cargo zlocm-install VENV
```

If the installer prints an nvPTXCompiler path, set `ZLOCM_PTXCOMPILER` to it to compile large kernels in parts.
For `torch.distributed`, install `nvidia-nccl-cu13` in `VENV` or set `ZLOCM_NCCL` to the path of `libnccl.so.2`.
The installer attempts rollback on failure and reports any backups it could not restore. Restore the original
libraries from a successful install with `cargo zlocm-install --undo VENV`. Run `cargo zlocm-diagnose` to check
backend dependencies or pass a running process's PID to see which ROCm and NVIDIA libraries it loaded.
[Host setup](docs/DEVELOPMENT.md#without-docker)

## Compatibility

- HIP reports the NVIDIA device with `gfx950` kernel properties by default. Set `ZLOCM_ARCH=gfx950` for the
  AMD wave64 profile or `ZLOCM_ARCH=gfx1250` for the AMD wave32 profile. [Architecture profiles](docs/ARCHITECTURE.md#architecture-profiles)
- The ROCm 7.2.4 reference run on an RTX A6000 passed 35 application tests, including PyTorch, Triton, `torch.compile`,
  single-rank `torch.distributed`, aiter and SGLang. The instruction tests cover every encoded form on both
  supported source architectures. [Test inventory](tests/README.md) · [Verification results](docs/WORK_ITEMS.md#verification)
- Host tests cover PyTorch wheels for ROCm 7.0, 7.1 and 7.2. PyTorch 2.15.0 with ROCm 7.14.1 passed import, basic
  GPU tensor and matrix operations, and single-rank RCCL collectives after library replacement.
  [Compatibility results](docs/WORK_ITEMS.md#compatibility)
- Use the Kineto plugin for PyTorch profiling, the ROCProfiler bridge for `rocprofv3`, or
  `GPU_CLR_PROFILE_OUTPUT` for a HIP trace file. [GPU profiling](docs/DEVELOPMENT.md#record-a-hip-trace)
- HSA samples AMD instruction addresses in translated AQL kernels, shares VMM allocations through CUDA IMEX,
  and exports DMA-BUF descriptors for supported GPU allocations. [HSA runtime](docs/ARCHITECTURE.md#the-hsa-runtime) · [IMEX setup](docs/DEVELOPMENT.md#the-hsa-runtime)
- gfx1250 clusters support split barriers and take their dimensions from the code object, HIP launches and graphs,
  or extended HSA dispatch packets. HIP and HSA launches can prefetch strided regions into L2 on Ampere and later.
  [Cluster translation](docs/ARCHITECTURE.md#5-ptx) · [Launch behavior](docs/ARCHITECTURE.md#7-launch)
- rocSPARSE descriptor factorizations support strided CSR batches and both 32-bit and 64-bit indices.
  [rocSPARSE tests](docs/DEVELOPMENT.md#rocsparse)
- The staged rocSHMEM wrapper supports Triton symmetric memory across local PyTorch ranks. The tests
  exercise two processes on one NVIDIA GPU. [Triton rocSHMEM](docs/DEVELOPMENT.md#stage-rocshmem-device-libraries-for-triton)
- hipFile can use cuFile for direct GPU file I/O on a supported GPUDirect Storage path. hipFile can fall back
  to POSIX I/O when compatibility mode is enabled. [GPU file I/O requirements](docs/DEVELOPMENT.md#use-direct-gpu-file-io)

## Contributing

Run `python3 tests/run.py run cpu` for CPU checks. The runner saves the logs and a report you can pass to `retry`.
[Test commands and prerequisites](docs/DEVELOPMENT.md#tests)

- Build commands, tests and generators. [Development guide](docs/DEVELOPMENT.md)
- HIP dispatch, kernel translation and library internals. [Architecture](docs/ARCHITECTURE.md)
- ABI rules, test placement and GPU checks. [Repository rules](AGENTS.md)
- Implemented follow-ups, measurements and hardware checks. [Follow-up results](docs/WORK_ITEMS.md)

## Credits and license

ZLOCm follows ZLUDA's approach to generated bindings and replacement libraries. [ZLUDA](https://github.com/vosen/ZLUDA)

The project uses the Apache License 2.0 and keeps the notices on imported code. The build places pinned AMD
libraries and their notices in `target/zlocm/rocm`. [License](LICENSE)
