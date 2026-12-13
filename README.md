# ZLOCm

ZLOCm runs ROCm applications on NVIDIA GPUs. It provides drop-in ROCm libraries and translates `gfx950` and
`gfx1250` GPU code to PTX at run time. Applications keep their existing host binaries and GPU code objects.

HIP runs on the CUDA driver. The math and collective libraries use cuBLAS, cuBLASLt, cuSPARSE, cuSPARSELt,
cuSOLVER, cuFFT, cuDNN and NCCL alongside ZLOCm's own kernels and translated ROCm kernels. The HSA runtime runs
on HIP, and AMD SMI and ROCm SMI use NVML. The project checks ROCm compatibility on NVIDIA hardware. AMD
performance measurements require AMD hardware.

## Quick start

Build on Linux with Rust 1.88 or newer, a C compiler, binutils, Python 3, an NVIDIA driver and the CUDA 13 toolkit.
The run command also needs Docker with NVIDIA CDI devices enabled. Use a ROCm 7.2.4 environment with PyTorch 2.11
for the examples below. [Build requirements](docs/DEVELOPMENT.md#requirements)

```sh
rustup target add x86_64-unknown-linux-musl
cargo zlocm-run IMAGE python -c 'import torch; print(torch.cuda.get_device_name())'
```

`IMAGE` is the Docker reference to run. `cargo zlocm-run` builds the libraries and mounts them over ROCm's at run
time. It applies the same overrides to copies shipped with applications such as PyTorch. Libraries with optional
NVIDIA dependencies are replaced when those dependencies are installed. Set `ZLOCM_LOG=trace` to log API calls.
[Run options and dependencies](docs/DEVELOPMENT.md#run-a-rocm-image-on-zlocm)

### Use an existing Python environment

```sh
cargo zlocm-check-compat VENV
cargo zlocm-install VENV
# To restore the environment's original libraries:
cargo zlocm-install --undo VENV
```

`VENV` is the path to a Python environment with a ROCm PyTorch wheel. The check compares the ABI of libraries
eligible for host installation.
When the installer prints an nvPTXCompiler path, set `ZLOCM_PTXCOMPILER` to that path to enable separate
compilation of large kernels. For `torch.distributed`, install `nvidia-nccl-cu13` in that environment or point
`ZLOCM_NCCL` to `libnccl.so.2`.
[Host setup](docs/DEVELOPMENT.md#without-docker)

## Compatibility

- The default mode reports the NVIDIA device with `gfx950` kernel metadata. Set `ZLOCM_ARCH=gfx950` or
  `ZLOCM_ARCH=gfx1250` to use the corresponding AMD device profile. `gfx950` uses wave64 and `gfx1250` uses
  wave32. [Architecture profiles](docs/ARCHITECTURE.md#architecture-profiles)
- The integration suite exercises PyTorch operations, sparse and linear algebra, Triton, `torch.compile`,
  `torch.distributed`, aiter kernels and SGLang decode. The ISA tests cover encoded instruction forms on both
  architectures. [Test inventory](tests/README.md)
- ROCm 7.0, 7.1 and 7.2 PyTorch wheels have been tested through the host installer. Coverage varies by library
  and architecture. [Coverage and known gaps](docs/ROADMAP.md)

## Contributing

- [Development guide](docs/DEVELOPMENT.md) covers building, testing, debugging, environment variables and regeneration.
- [Architecture](docs/ARCHITECTURE.md) traces the HIP entry points, translation and library implementations.
- [Repository rules](AGENTS.md) cover ABI, test placement and GPU validation.

## Credits and license

ZLOCm follows [ZLUDA](https://github.com/vosen/ZLUDA) for generated bindings and replacement libraries. ZLOCm is
licensed under the [Apache License 2.0](LICENSE). Imported code retains its notices. The build stages several
pinned AMD libraries with their notices under `target/zlocm/rocm`.
