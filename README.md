# ZLOCm

Run ROCm programs, container images included, on NVIDIA GPUs: ZLUDA the other way round. zlocm's
`libamdhip64.so.7`, `libhipblas.so.3`, `libhipblaslt.so.1`, `librccl.so.1`, `librocsparse.so.1`, `libhipsparse.so.4`
and `libhipsparselt.so.0` are mounted over ROCm's (or linked in their place in a Python environment), so the image itself stays unchanged: its host code runs as
is, HIP calls run on the CUDA driver, its AMD GPU kernels are translated to PTX, BLAS calls run on cuBLAS and
cuBLASLt, sparse calls on cuSPARSE, and collectives on NCCL.

It is for testing a ROCm stack where there is no AMD GPU. It checks that a program runs and computes the right
results, not how fast it would be on AMD hardware.

## Status

In a ROCm 7.2.4 image with torch 2.11, on an RTX A6000:

```
$ tools/run.sh IMAGE python /zlocm/tests/image/torch_smoke.py
is_available True count 1
AMD Instinct MI355X | gfx950:sramecc+:xnack- | mem GiB 47.4 | CUs 256 | warp 64
device tensor cuda:0
back on host tensor([1., 2., 3.])
1M-element round trip ok
```

- Every symbol of ROCm 7.2.4's `libamdhip64.so.7`, with its symbol version, is exported (523 of 525; two unused
  helpers are left out), and every one is implemented (texture and surface functions refuse as AMD's runtime does
  on these devices).
- Devices, contexts, memory, streams and events run on CUDA.
- gfx950 kernels (and gfx1250's, with `ZLOCM_ARCH=gfx1250`) are translated to PTX at their first use: torch's
  elementwise ops, reductions, sort, scan, softmax, layer norm and indexing compute the same results as on the CPU;
  every gfx950 kernel of libtorch_hip translates, and so does every opcode of both architectures in every encoded
  form. Compiled kernels are cached on disk (`~/.cache/zlocm`), so a kernel is compiled once per machine; `zlocm
  precompile` fills the cache with the large functions kernels share (torch's dtype-casting ones), after which a
  mixed-dtype op compiles in a second or two.
- torch's matrix multiplications run on NVIDIA's libraries:
  - through zlocm's hipBLASLt on cuBLASLt: `mm`, `addmm`, `linear` and `bmm` in fp32, fp16 and bf16;
  - through zlocm's hipBLAS on cuBLAS: float64 and complex products, `mv`, `dot`, triangular solves and batched
    LU solves;
  - rocBLAS's GEMMs (torch's `preferred_blas_library("cublas")`), through zlocm's `hipblaslt_ext` on cuBLASLt.
- All 1191 hipBLAS functions are implemented, and every function of hipBLASLt's C API and `hipblaslt_ext` C++
  classes.
- torch.sparse runs on cuSPARSE through zlocm's hipSPARSE: CSR, COO and BSR products with dense matrices and
  vectors, `addmm`, sparse-sparse products and sums, triangular solves, `sampled_addmm` and layout conversions, in
  fp32, fp64, complex64 and complex128 (CSR products in fp16 and bf16 too). All 546 hipSPARSE functions and all 32
  hipSPARSELt functions (on cuSPARSELt) are implemented.
  - through zlocm's rocBLAS on cuBLAS: fp16 and bf16 GEMMs torch sends to rocBLAS (`preferred_blas_library("cublas")`,
    `TORCH_BLAS_PREFER_HIPBLASLT=0`), and TunableOp's rocBLAS solutions, which are cuBLAS's algorithms.
- All 1191 hipBLAS functions are implemented, all 1214 C functions of rocBLAS, and every function of hipBLASLt's C
  API and `hipblaslt_ext` C++ classes.
- The libraries' own kernels are translated too, MFMA and buffer instructions included: convolutions run MIOpen's
  kernels (hand-written Winograd assembly), attention runs AOTriton's (fp32, causal,
  bf16).
- All 965 C functions of rocSOLVER are implemented, on cuSOLVER, cuBLAS and zlocm's kernels, on rocBLAS's handles
  (ROCm's or zlocm's): torch's batched `torch.linalg.eigh` runs rocSOLVER's strided-batched syevd on cuSOLVER.
- torch.distributed's `nccl` backend runs on NVIDIA's NCCL through zlocm's RCCL: all-reduce, broadcast,
  all-gather, reduce-scatter, all-to-all and send/receive; RCCL's all-reduce with bias too. NCCL comes from the `nvidia-nccl-cu13` wheel in the
  environment, or `ZLOCM_NCCL`.
- ROCm 7.0, 7.1 and 7.2 are supported: torch 2.10 (ROCm 7.0), 2.13 (7.1) and 2.14.1 (7.2) wheels run torch's op
  tests on the host, and every gfx950 kernel of their libraries translates, as in the ROCm 7.2.4 image. ROCm 6 cannot be supported: its runtime and its libraries know no gfx950 or gfx1250.
- Triton's AMD backend compiles kernels for gfx950 at run time and they run (`hipModuleLoadData`): `tl.dot` in
  fp32, fp16, bf16 and fp8, `tl.dot_scaled` with fp8 and fp4 operands, reductions, scans, atomics and flash
  attention; torch.compile's Inductor kernels, max-autotune included, give eager mode's results.
- An LLM decodes end to end in sglang with its defaults for gfx950 (aiter's attention, composable_kernel's
  prefill, HIP graphs), every token the model on the CPU would pick or one within 0.25 of its log-probability.
- aiter's hand-written gfx950 assembly kernels run (MoE top-k softmax, bf16 and MXFP4 GEMMs, attention), and its
  HIP kernels (composable_kernel GEMMs, skinny GEMMs).
- A kernel needing more LDS than a block can have on the GPU (101,376 bytes on an RTX A6000, against gfx950's
  160 KiB; aiter's MXFP4 GEMMs and attention ask that much) has its LDS in global memory: each workgroup takes a
  slot of a pool for the kernel. `ZLOCM_GLOBAL_LDS=1` makes every kernel do that (for tests).

## Quick start

Needs Rust, a C compiler, Docker with the NVIDIA container toolkit, and a ROCm image.

```
tools/test.sh                                          # build and test
tools/run.sh IMAGE python -c "import torch; print(torch.cuda.get_device_name())"
ZLOCM_LOG=trace tools/run.sh IMAGE python script.py    # log every call
```

Without Docker, in a Python environment with a ROCm torch wheel (from download.pytorch.org/whl/rocm7.x):

```
tools/check-compat.sh VENV          # zlocm exports every API symbol that environment's ROCm libraries do
tools/install-host.sh VENV          # link zlocm's libraries in their place (--undo puts them back)
export ZLOCM_PTXCOMPILER=...        # the path install-host.sh prints: large kernels compile in parts
uv pip install --python VENV/bin/python nvidia-nccl-cu13   # for torch.distributed
```

`ZLOCM_ARCH` picks the architecture devices report: `gfx950` (MI355X, default) or `gfx1250` (MI455X). The other
variables, and every command: [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md). What is open and what is known not to
hold: [docs/ROADMAP.md](docs/ROADMAP.md).

## Layout

| path | what |
|---|---|
| `crates/zlocm-hip` | `libamdhip64.so.7`: HIP entry points over the CUDA driver |
| `crates/zlocm-hip-sys` | HIP declarations and the real library's export list, generated from ROCm 7.2.4 |
| `crates/zlocm-hip-macros` | emits libamdhip64's, libhipblas's, libhipblaslt's, libhipsolver's, librocblas's, librocsolver's, librocsparse's, libhipsparse's and libhipsparselt's entry points from their declarations |
| `crates/zlocm-blas` | `libhipblas.so.3` and `libhipblaslt.so.1`: hipBLAS and hipBLASLt entry points over cuBLAS and cuBLASLt |
| `crates/zlocm-rccl` | `librccl.so.1`: RCCL entry points over NCCL |
| `crates/zlocm-fft` | `librocfft.so.0`, `libhipfft.so.0` and `libhipfftw.so`: rocFFT, hipFFT and hipFFTW entry points over cuFFT |
| `crates/zlocm-fft-sys` | rocFFT, hipFFT and hipFFTW declarations, generated from ROCm 7.2.4 |
| `crates/zlocm-rand` | `librocrand.so.1` and `libhiprand.so.1`: rocRAND and hipRAND entry points over rocRAND's engines compiled for CUDA (Sobol direction vectors from cuRAND) |
| `crates/zlocm-rand-sys` | rocRAND and hipRAND declarations, generated from ROCm 7.2.4 |
| `crates/zlocm-solver` | `libhipsolver.so.1`: hipSOLVER entry points over cuSOLVER, cuBLAS and cuSPARSE |
| `crates/zlocm-solver-sys` | hipSOLVER declarations, generated from ROCm 7.2.4 |
| `crates/zlocm-rocblas` | `librocblas.so.5`: rocBLAS entry points over cuBLAS and zlocm's kernels |
| `crates/zlocm-rocblas-sys` | rocBLAS declarations, generated from ROCm 7.2.4 |
| `crates/zlocm-rocsolver` | `librocsolver.so.0`: rocSOLVER entry points over cuSOLVER, cuBLAS and zlocm's kernels, on rocBLAS's handles |
| `crates/zlocm-rocsolver-sys` | rocSOLVER declarations, generated from ROCm 7.2.4 |
| `crates/zlocm-rocsparse` | `librocsparse.so.1`: rocSPARSE entry points over cuSPARSE and its own CUDA kernels |
| `crates/zlocm-dnn` | `libMIOpen.so.1`: MIOpen entry points over cuDNN and its own CUDA kernels |
| `crates/zlocm-dnn-sys` | MIOpen declarations, generated from ROCm 7.2.4 (the export list: `zlocm-dnn/exports-MIOpen.txt`) |
| `crates/zlocm-rocsparse-sys` | rocSPARSE and cuSPARSE declarations, generated from ROCm 7.2.4 and CUDA 13 (the export list: `zlocm-rocsparse/exports-rocsparse.txt`) |
| `crates/zlocm-blas-sys` | hipBLAS and hipBLASLt declarations and the real libraries' export lists, generated from ROCm 7.2.4 |
| `crates/zlocm-sparse` | `libhipsparse.so.4`: hipSPARSE entry points over cuSPARSE 12 and zlocm's kernels |
| `crates/zlocm-sparselt` | `libhipsparselt.so.0`: hipSPARSELt entry points over cuSPARSELt |
| `crates/zlocm-sparse-sys` | hipSPARSE and hipSPARSELt declarations (from ROCm 7.2.4) and cuSPARSELt's; cuSPARSE's are zlocm-rocsparse-sys's |
| `crates/zlocm-bindgen` | the generator, run inside a ROCm image |
| `crates/zlocm-cuda` | the CUDA driver API, loaded from `libcuda.so.1` at run time: one table libamdhip64 and the BLAS libraries call through |
| `crates/zlocm-entry` | what every library's entry points share: logging (`ZLOCM_LOG`), panics as errors, unimplemented functions, library search |
| `crates/zlocm-isa` | supported AMD architectures (gfx950, gfx1250) as data; their instruction decoders |
| `crates/zlocm-loader` | AMD GPU code objects: fat binaries, offload bundles (plain and zstd-compressed), ELF, kernels and their metadata |
| `crates/zlocm-ptx` | kernel translation: gfx950 and gfx1250 machine code to PTX |
| `crates/zlocm-tools` | `zlocm` command line: code object extraction, kernel translation, coverage, cache filling |
| `tools/` | build, run, test and generation scripts |
| `tests/` | all tests: unit (`unit/<crate>/`), integration, image ([tests/README.md](tests/README.md)) |
| `docs/` | [architecture](docs/ARCHITECTURE.md), [development](docs/DEVELOPMENT.md), [roadmap](docs/ROADMAP.md) |

## Credits

zlocm follows the structure of [ZLUDA](https://github.com/vosen/ZLUDA) (Apache-2.0 / MIT): generated bindings,
entry points emitted from them, and math libraries replaced rather than translated.

## License

zlocm is licensed under the [Apache License 2.0](LICENSE). Code taken from ZLUDA keeps its notice.
