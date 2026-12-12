//! zlocm-rocblas's CUDA kernels (`kernels/rocblas.cu`, compiled by nvcc at build time) and how they are launched.

use crate::handle::Handle;
use std::ffi::c_void;
use zlocm_kernels::{Kernels, Shape};
use zlocm_rocblas_sys::rocblas_datatype_::*;
use zlocm_rocblas_sys::rocblas_status_::*;
use zlocm_rocblas_sys::{rocblas_datatype, rocblas_status};

static KERNELS: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/rocblas.fatbin")));

/// `CUDA_ERROR_NOT_FOUND`: no kernel of the name (a type combination rocBLAS lacks).
const NOT_FOUND: i32 = 500;

/// A scalar passed by value: the bytes of a host scalar, up to a double complex.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Scalar {
    pub lo: u64,
    pub hi: u64,
}

/// A kernel's scalar argument: the device pointer in device pointer mode, else null and the `bytes` bytes at `p`.
///
/// # Safety
/// In host pointer mode, `p` is null or points at `bytes` readable bytes.
pub unsafe fn scalar(h: &Handle, p: *const c_void, bytes: usize) -> (u64, Scalar) {
    if h.pointer_mode != 0 {
        return (p as u64, Scalar::default());
    }
    let mut s = Scalar::default();
    if !p.is_null() {
        // SAFETY: the caller's; at most 16 bytes.
        unsafe { std::ptr::copy_nonoverlapping(p.cast::<u8>(), (&raw mut s).cast::<u8>(), bytes.min(16)) };
    }
    (0, s)
}

/// The letter of `t` in kernel names: h (f16), b (bf16), s, d, c, z.
pub fn code(t: rocblas_datatype) -> Option<char> {
    Some(match t {
        rocblas_datatype_f16_r => 'h',
        rocblas_datatype_bf16_r => 'b',
        rocblas_datatype_f32_r => 's',
        rocblas_datatype_f64_r => 'd',
        rocblas_datatype_f32_c => 'c',
        rocblas_datatype_f64_c => 'z',
        _ => return None,
    })
}

/// Launches `name` with `shape` on the handle's stream: `rocblas_status_not_implemented` when there is no such
/// kernel.
///
/// # Safety
/// `args` are the kernel's parameters, in order and of its types, and what they point at is valid for it.
pub unsafe fn launch(h: &Handle, name: &str, shape: Shape, args: &[*const c_void]) -> rocblas_status {
    // SAFETY: the caller's.
    match unsafe { KERNELS.launch(name, shape, h.stream, args) } {
        Ok(()) => rocblas_status_success,
        Err(NOT_FOUND) => rocblas_status_not_implemented,
        Err(e) => crate::handle::cuda_status(e),
    }
}

/// Threads over `n` elements, 256 a block and at most 65535 blocks (the kernels loop over the rest).
pub fn linear(n: i64) -> Shape {
    Shape::linear((n.max(1) as u64).min(65535 * 256), 256)
}

/// One block of 1024 threads: the reductions.
pub fn reduction() -> Shape {
    Shape { grid: (1, 1, 1), block: (1024, 1, 1), shared: 0 }
}
