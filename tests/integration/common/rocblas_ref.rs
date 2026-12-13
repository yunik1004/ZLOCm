//! Direct rocBLAS calls (the test binary's zlocm-rocblas, common/rocblas_links.rs) with the arguments MIOpen passes:
//! a row-major GEMM as `gemm_v2.cpp`'s `CallGemm*` hands it to `rocblas_gemm_ex` /
//! `rocblas_gemm_strided_batched_ex` (A and B swapped, float compute, the standard algorithm, solution index 0).
//! Included with `#[path = "common/rocblas_ref.rs"]`.
#![allow(dead_code)]

use std::ffi::c_void;
use zlocm_dnn::miopenDataType_t;
use zlocm_rocblas_sys::rocblas_datatype_::*;
use zlocm_rocblas_sys::*;

/// `rocblas_gemm_flags_fp16_alt_impl`.
pub const ALT_IMPL: u32 = 4;

/// A rocBLAS handle on the null stream.
pub struct Rb(pub rocblas_handle);

impl Drop for Rb {
    fn drop(&mut self) {
        // SAFETY: the handle `new` made.
        unsafe { rocblas_destroy_handle(self.0) };
    }
}

/// A row-major GEMM `C = alpha * op(A) op(B) + beta * C` of MIOpen's: the device pointers already at their offsets.
#[derive(Clone, Copy)]
pub struct Rm {
    pub dtype: miopenDataType_t::Type,
    pub trans: (bool, bool),
    pub mnk: (usize, usize, usize),
    pub ld: (usize, usize, usize),
    pub ab: (f32, f32),
    pub flags: u32,
}

fn rtype(t: miopenDataType_t::Type) -> (rocblas_datatype, usize) {
    match t {
        miopenDataType_t::miopenHalf => (rocblas_datatype_f16_r, 2),
        miopenDataType_t::miopenBFloat16 => (rocblas_datatype_bf16_r, 2),
        _ => (rocblas_datatype_f32_r, 4),
    }
}

fn op(t: bool) -> rocblas_operation {
    if t { rocblas_operation_::rocblas_operation_transpose } else { rocblas_operation_::rocblas_operation_none }
}

/// `p` advanced by `n` elements of `size` bytes.
pub fn at(p: *mut c_void, n: usize, size: usize) -> *mut c_void {
    p.cast::<u8>().wrapping_add(n * size).cast()
}

impl Rb {
    pub fn new() -> Rb {
        let mut h = std::ptr::null_mut();
        // SAFETY: writes one handle.
        assert_eq!(unsafe { rocblas_create_handle(&mut h) }, 0);
        Rb(h)
    }

    /// Bytes of an element of `t`.
    pub fn size(t: miopenDataType_t::Type) -> usize {
        rtype(t).1
    }

    /// `rocblas_set_atomics_mode`: 0 not allowed, 1 allowed.
    pub fn atomics(&self, mode: rocblas_atomics_mode) {
        // SAFETY: the handle.
        assert_eq!(unsafe { rocblas_set_atomics_mode(self.0, mode) }, 0);
    }

    /// `rocblas_gemm_ex` of `g` on A, B and C.
    pub fn gemm(&self, g: Rm, a: *const c_void, b: *const c_void, c: *mut c_void) {
        let (t, _) = rtype(g.dtype);
        let (m, n, k) = (g.mnk.0 as i32, g.mnk.1 as i32, g.mnk.2 as i32);
        let (lda, ldb, ldc) = (g.ld.0 as i32, g.ld.1 as i32, g.ld.2 as i32);
        let f32r = rocblas_datatype_f32_r;
        // SAFETY: the caller's buffers of the GEMM's shapes.
        let s = unsafe {
            rocblas_gemm_ex(
                self.0,
                op(g.trans.1),
                op(g.trans.0),
                n,
                m,
                k,
                (&raw const g.ab.0).cast(),
                b,
                t,
                ldb,
                a,
                t,
                lda,
                (&raw const g.ab.1).cast(),
                c,
                t,
                ldc,
                c,
                t,
                ldc,
                f32r,
                rocblas_gemm_algo_::rocblas_gemm_algo_standard,
                0,
                g.flags,
            )
        };
        assert_eq!(s, 0, "rocblas_gemm_ex");
    }

    /// `rocblas_sgemv` without transpose, alpha and beta 1, unit strides: `y = A x + y` for column-major A of
    /// `m` rows and `n` columns at `a` with leading dimension `lda`.
    pub fn sgemv(&self, (m, n): (usize, usize), a: *const c_void, lda: usize, x: *const c_void, y: *mut c_void) {
        let (alpha, beta) = (1f32, 1f32);
        // SAFETY: the caller's buffers of the product's shapes.
        let s = unsafe {
            rocblas_sgemv(
                self.0,
                rocblas_operation_::rocblas_operation_none,
                m as i32,
                n as i32,
                &alpha,
                a.cast(),
                lda as i32,
                x.cast(),
                1,
                &beta,
                y.cast(),
                1,
            )
        };
        assert_eq!(s, 0, "rocblas_sgemv");
    }

    /// `rocblas_gemm_strided_batched_ex` of `g` over `batch` batches at strides `(sa, sb, sc)` elements.
    pub fn gemm_sb(
        &self,
        g: Rm,
        batch: usize,
        (sa, sb, sc): (usize, usize, usize),
        a: *const c_void,
        b: *const c_void,
        c: *mut c_void,
    ) {
        let (t, _) = rtype(g.dtype);
        let (m, n, k) = (g.mnk.0 as i32, g.mnk.1 as i32, g.mnk.2 as i32);
        let (lda, ldb, ldc) = (g.ld.0 as i32, g.ld.1 as i32, g.ld.2 as i32);
        let f32r = rocblas_datatype_f32_r;
        // SAFETY: the caller's buffers of the GEMM's batches.
        let s = unsafe {
            rocblas_gemm_strided_batched_ex(
                self.0,
                op(g.trans.1),
                op(g.trans.0),
                n,
                m,
                k,
                (&raw const g.ab.0).cast(),
                b,
                t,
                ldb,
                sb as i64,
                a,
                t,
                lda,
                sa as i64,
                (&raw const g.ab.1).cast(),
                c,
                t,
                ldc,
                sc as i64,
                c,
                t,
                ldc,
                sc as i64,
                batch as i32,
                f32r,
                rocblas_gemm_algo_::rocblas_gemm_algo_standard,
                0,
                g.flags,
            )
        };
        assert_eq!(s, 0, "rocblas_gemm_strided_batched_ex");
    }
}
