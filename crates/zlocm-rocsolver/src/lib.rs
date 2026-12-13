//! Drop-in `librocsolver.so.0` over NVIDIA's cuSOLVER and cuBLAS, with CUDA kernels (`kernels/`, compiled by nvcc)
//! for what they lack. Every function the real library exports is defined here with its exact signature
//! (`rocsolver_entry_points!`): each typed one calls the generic routine of `imp` named after it, with its arrays as
//! [`Buf`]s. rocSOLVER's handle is rocBLAS's; its stream and device memory come from rocBLAS's C API (`rocblas`).
// `nv!` passes its caller's arguments to the NVIDIA function inside the call's unsafe block, by design.
#![allow(clippy::macro_metavars_in_unsafe)]

mod arg;
mod compat;
mod compat_gemm;
mod entry;
pub mod imp;
mod log;
#[macro_use]
mod nv;
mod rocblas;
#[macro_use]
mod run;

pub use arg::{Buf, Elem, Ints};
/// The live cuSOLVER / cuBLAS handle sets of a thread (for the tests: an exited thread destroyed its sets).
#[doc(hidden)]
pub use nv::live_handles;
use zlocm_rocsolver_sys::*;

/// `rocblas_status`.
pub type Status = u32;

/// What a routine knows of the exported function that called it.
pub struct Ctx {
    /// The function's name.
    pub name: &'static str,
    /// 0 plain, 1 batched (arrays of pointers), 2 strided batched.
    pub form: u8,
}

impl Ctx {
    pub const fn new(name: &'static str, form: u8) -> Self {
        Self { name, form }
    }
}

zlocm_hip_macros::rocsolver_entry_points!([]);
