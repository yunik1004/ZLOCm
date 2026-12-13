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
Restore the original libraries with `cargo zlocm-install --undo VENV`. [Host setup](docs/DEVELOPMENT.md#without-docker)

## Compatibility

- HIP reports the NVIDIA device with `gfx950` kernel properties by default. Set `ZLOCM_ARCH=gfx950` for the
  AMD wave64 profile or `ZLOCM_ARCH=gfx1250` for the AMD wave32 profile. [Architecture profiles](docs/ARCHITECTURE.md#architecture-profiles)
- The integration suite exercises PyTorch operations, sparse and linear algebra, Triton, `torch.compile`,
  `torch.distributed`, aiter kernels and SGLang decode. The ISA tests cover encoded instruction forms on both
  architectures. [Test inventory](tests/README.md)
- Host installer tests cover PyTorch wheels for ROCm 7.0, 7.1 and 7.2. [Compatibility by library and architecture](docs/ROADMAP.md)

## Contributing

- Build commands, tests and generators. [Development guide](docs/DEVELOPMENT.md)
- HIP dispatch, kernel translation and library internals. [Architecture](docs/ARCHITECTURE.md)
- ABI rules, test placement and GPU checks. [Repository rules](AGENTS.md)
- Proposed changes and their checks. [Follow-up work](docs/WORK_ITEMS.md)

## Credits and license

ZLOCm follows ZLUDA's approach to generated bindings and replacement libraries. [ZLUDA](https://github.com/vosen/ZLUDA)

The project uses the Apache License 2.0 and keeps the notices on imported code. The build places pinned AMD
libraries and their notices in `target/zlocm/rocm`. [License](LICENSE)
