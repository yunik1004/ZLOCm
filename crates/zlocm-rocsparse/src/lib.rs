//! Drop-in `librocsparse.so.1` over NVIDIA's cuSPARSE and zlocm's own CUDA kernels. Every C function the real
//! library exports is defined here with the signature rocSPARSE's header declares (`rocsparse_entry_points!` in each
//! module), or by hand where the header declares none (`extra`): operations cuSPARSE has forward to it, the rest
//! run kernels of `cu/` (`kernels`).

#![allow(non_upper_case_globals)] // rocSPARSE's and cuSPARSE's enum values in patterns

mod aux;
mod color;
mod conversion;
mod core;
mod csrmv;
mod debug;
mod descr;
mod entry;
mod extra;
mod factorization;
mod gdescr;
mod gemm;
mod generic;
mod gtsv;
mod handle;
mod hyb;
mod itilu0;
mod kernels;
mod l23;
mod level1;
mod level2;
mod level3;
mod nv;
mod nvtx;
mod pivot;
mod precond;
mod product;
mod prune;
mod rocblas;
mod rsp;
mod sconv;
mod sddmm;
mod solve;
mod sort;
mod spgx;
mod spmm;
mod spmv;
mod spmvf;
mod sptrsv;
mod trm;
mod util;
