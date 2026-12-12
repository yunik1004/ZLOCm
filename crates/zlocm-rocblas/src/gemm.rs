//! rocBLAS's mixed-precision GEMMs (`rocblas_gemm_ex`, `_batched_ex`, `_strided_batched_ex`, and their `_64` forms)
//! on cuBLAS's `cublasGemmStridedBatchedEx_64` and `cublasGemmBatchedEx_64`, with rocBLAS's argument checks and its
//! separate output D (C copied to D first, cuBLAS then updating D in place); int8 products of shapes cuBLAS refuses
//! run on zlocm's kernel. rocBLAS's solution indices are cuBLAS's algorithms: solutions 1 to 24 are
//! `CUBLAS_GEMM_ALGO0` to `ALGO23`, 0 and the negative ones its default (`rocblas_gemm_ex_get_solutions` lists 1 to
//! 24 for every type combination rocBLAS takes).
#![allow(clippy::missing_safety_doc, clippy::too_many_arguments)]

use crate::blas::pointers;
use crate::convert::{datatype, elem_size, operation};
use crate::cublas::{self, Cu, compute};
use crate::handle::Handle;
use crate::kernels;
use std::ffi::c_void;
use zlocm_kernels::{Shape, args};
use zlocm_rocblas_sys::rocblas_datatype_::*;
use zlocm_rocblas_sys::rocblas_gemm_algo_::*;
use zlocm_rocblas_sys::rocblas_gemm_flags_::*;
use zlocm_rocblas_sys::rocblas_operation_::*;
use zlocm_rocblas_sys::rocblas_status_::*;
use zlocm_rocblas_sys::*;

/// The solutions `rocblas_gemm_ex_get_solutions` lists: 1 to `SOLUTIONS`, cuBLAS's algorithms 0 to 23.
pub const SOLUTIONS: i32 = 24;

/// A GEMM as rocBLAS's `_ex` functions take it; with `arrays`, a, b, c and d are arrays of `batch` pointers.
#[derive(Clone, Copy)]
pub struct Gemm {
    pub ta: rocblas_operation,
    pub tb: rocblas_operation,
    pub m: i64,
    pub n: i64,
    pub k: i64,
    pub alpha: *const c_void,
    pub a: *const c_void,
    pub a_type: rocblas_datatype,
    pub lda: i64,
    pub sa: i64,
    pub b: *const c_void,
    pub b_type: rocblas_datatype,
    pub ldb: i64,
    pub sb: i64,
    pub beta: *const c_void,
    pub c: *const c_void,
    pub c_type: rocblas_datatype,
    pub ldc: i64,
    pub sc: i64,
    pub d: *mut c_void,
    pub d_type: rocblas_datatype,
    pub ldd: i64,
    pub sd: i64,
    pub batch: i64,
    pub compute: rocblas_datatype,
    pub arrays: bool,
}

/// The value (real and imaginary parts) of the host scalar `p` of type `t`.
///
/// # Safety
/// `p` points at a `t`.
pub unsafe fn host_value(p: *const c_void, t: rocblas_datatype) -> (f64, f64) {
    // SAFETY: the caller's.
    unsafe {
        match t {
            rocblas_datatype_f16_r => (f64::from(crate::log::half(*p.cast::<u16>(), false)), 0.),
            rocblas_datatype_bf16_r => (f64::from(crate::log::half(*p.cast::<u16>(), true)), 0.),
            rocblas_datatype_f32_r => (f64::from(*p.cast::<f32>()), 0.),
            rocblas_datatype_f64_r => (*p.cast::<f64>(), 0.),
            rocblas_datatype_i32_r => (f64::from(*p.cast::<i32>()), 0.),
            rocblas_datatype_f32_c => (f64::from(*p.cast::<f32>()), f64::from(*p.cast::<f32>().add(1))),
            rocblas_datatype_f64_c => (*p.cast::<f64>(), *p.cast::<f64>().add(1)),
            _ => (f64::NAN, 0.),
        }
    }
}

impl Gemm {
    /// cuBLAS's compute type for the types rocBLAS's gemm_ex takes, else `None`.
    pub fn compute_type(&self) -> Option<u32> {
        let (a, b, c, d, t) = (self.a_type, self.b_type, self.c_type, self.d_type, self.compute);
        if a != b || c != d {
            return None;
        }
        Some(match (a, c, t) {
            (rocblas_datatype_f64_r, rocblas_datatype_f64_r, rocblas_datatype_f64_r) => compute::C64F,
            (rocblas_datatype_f32_r, rocblas_datatype_f32_r, rocblas_datatype_f32_r) => compute::C32F,
            (rocblas_datatype_f16_r, rocblas_datatype_f16_r, rocblas_datatype_f16_r) => compute::C16F,
            (rocblas_datatype_f16_r, rocblas_datatype_f16_r | rocblas_datatype_f32_r, rocblas_datatype_f32_r) => {
                compute::C32F
            }
            (rocblas_datatype_bf16_r, rocblas_datatype_bf16_r | rocblas_datatype_f32_r, rocblas_datatype_f32_r) => {
                compute::C32F
            }
            (rocblas_datatype_i8_r, rocblas_datatype_i32_r, rocblas_datatype_i32_r) => compute::C32I,
            (rocblas_datatype_f32_c, rocblas_datatype_f32_c, rocblas_datatype_f32_c) => compute::C32F,
            (rocblas_datatype_f64_c, rocblas_datatype_f64_c, rocblas_datatype_f64_c) => compute::C64F,
            _ => return None,
        })
    }

    /// rocBLAS's argument checks (`rocblas_gemm_ex_arg_check`): `Err` with the status to return, `success` for a
    /// quick return and `size_unchanged` in a device memory size query.
    ///
    /// # Safety
    /// In host pointer mode, alpha and beta are null or point at the compute type.
    pub unsafe fn check(&self, h: &Handle, get_solutions: bool) -> Result<(), rocblas_status> {
        let trans = |t| {
            matches!(t, rocblas_operation_none | rocblas_operation_transpose | rocblas_operation_conjugate_transpose)
        };
        if !trans(self.ta) || !trans(self.tb) {
            return Err(rocblas_status_invalid_value);
        }
        if self.m < 0 || self.n < 0 || self.k < 0 || self.batch < 0 {
            return Err(rocblas_status_invalid_size);
        }
        let (ka, kb) = (
            if self.ta == rocblas_operation_none { self.m } else { self.k },
            if self.tb == rocblas_operation_none { self.k } else { self.n },
        );
        if self.ldc < self.m || self.ldd < self.m || self.lda < ka || self.ldb < kb {
            return Err(rocblas_status_invalid_size);
        }
        if self.m == 0 || self.n == 0 || self.batch == 0 {
            return Err(rocblas_status_success);
        }
        if h.query {
            return Err(rocblas_status_size_unchanged);
        }
        if (self.k != 0 && self.alpha.is_null()) || self.beta.is_null() || (self.d.is_null() && !get_solutions) {
            return Err(rocblas_status_invalid_pointer);
        }
        let host = h.pointer_mode == 0;
        // SAFETY: the caller's host scalars.
        if !get_solutions && host && self.c.is_null() && unsafe { host_value(self.beta, self.compute) } != (0., 0.) {
            return Err(rocblas_status_invalid_pointer);
        }
        if !get_solutions
            && host
            && self.k != 0
            && (self.a.is_null() || self.b.is_null())
            // SAFETY: as above.
            && unsafe { host_value(self.alpha, self.compute) } != (0., 0.)
        {
            return Err(rocblas_status_invalid_pointer);
        }
        if std::ptr::eq(self.c, self.d) {
            if self.ldc != self.ldd {
                return Err(rocblas_status_invalid_size);
            }
            if self.c_type != self.d_type {
                return Err(rocblas_status_invalid_value);
            }
        }
        Ok(())
    }

    /// Copies C to D, batch by batch (nothing when they are the same, or when beta is 0 on the host and cuBLAS
    /// will not read them).
    unsafe fn copy_c(&self, h: &Handle) -> rocblas_status {
        if self.c.is_null() || std::ptr::eq(self.c, self.d) {
            return rocblas_status_success;
        }
        // SAFETY: the host beta of the compute type.
        if h.pointer_mode == 0 && unsafe { host_value(self.beta, self.compute) } == (0., 0.) {
            return rocblas_status_success;
        }
        let es = elem_size(self.c_type) as i64;
        let (width, rows) = ((self.m * es) as usize, self.n as usize);
        let (cs, ds) = if self.arrays {
            // SAFETY: the arrays of `batch` pointers.
            unsafe {
                (
                    or_return!(pointers(h, self.c.cast::<*const c_void>(), self.batch as usize)),
                    or_return!(pointers(h, self.d.cast::<*mut c_void>().cast_const(), self.batch as usize)),
                )
            }
        } else {
            let at = |p: *const c_void, s: i64, i: i64| p.wrapping_byte_offset((i * s * es) as isize);
            (
                (0..self.batch).map(|i| at(self.c, self.sc, i)).collect(),
                (0..self.batch).map(|i| at(self.d, self.sd, i).cast_mut()).collect(),
            )
        };
        for (c, d) in cs.into_iter().zip(ds) {
            // SAFETY: the caller's matrices, `n` columns of `m` elements at their leading dimensions.
            let s = unsafe {
                crate::aux::copy_2d(
                    width,
                    rows,
                    c,
                    (self.ldc * es) as usize,
                    d,
                    (self.ldd * es) as usize,
                    Some(h.stream),
                )
            };
            if s != rocblas_status_success {
                return s;
            }
        }
        rocblas_status_success
    }

    /// D = alpha op(A) op(B) + beta C, with cuBLAS's algorithm `algo`; the arguments checked.
    pub unsafe fn run(&self, h: &Handle, algo: i32) -> rocblas_status {
        let Some(ct) = self.compute_type() else { return rocblas_status_not_implemented };
        let (Some(ta), Some(tb)) = (operation(self.ta), operation(self.tb)) else {
            return rocblas_status_invalid_value;
        };
        let (Some(at), Some(bt), Some(dt)) = (datatype(self.a_type), datatype(self.b_type), datatype(self.d_type))
        else {
            return rocblas_status_not_implemented;
        };
        // SAFETY: the caller's operands.
        let s = unsafe { self.copy_c(h) };
        if s != rocblas_status_success {
            return s;
        }
        let s = if self.arrays {
            cublas::cublas!(cublasGemmBatchedEx_64(
                h.cublas, ta, tb, self.m, self.n, self.k, self.alpha, self.a, at, self.lda, self.b, bt, self.ldb,
                self.beta, self.d, dt, self.ldd, self.batch, ct, algo
            )
                as fn(
                    Cu,
                    u32,
                    u32,
                    i64,
                    i64,
                    i64,
                    *const c_void,
                    *const c_void,
                    u32,
                    i64,
                    *const c_void,
                    u32,
                    i64,
                    *const c_void,
                    *mut c_void,
                    u32,
                    i64,
                    i64,
                    u32,
                    i32,
                ))
        } else {
            cublas::cublas!(cublasGemmStridedBatchedEx_64(
                h.cublas, ta, tb, self.m, self.n, self.k, self.alpha, self.a, at, self.lda, self.sa, self.b, bt,
                self.ldb, self.sb, self.beta, self.d, dt, self.ldd, self.sd, self.batch, ct, algo
            )
                as fn(
                    Cu,
                    u32,
                    u32,
                    i64,
                    i64,
                    i64,
                    *const c_void,
                    *const c_void,
                    u32,
                    i64,
                    i64,
                    *const c_void,
                    u32,
                    i64,
                    i64,
                    *const c_void,
                    *mut c_void,
                    u32,
                    i64,
                    i64,
                    i64,
                    u32,
                    i32,
                ))
        };
        if s == rocblas_status_not_implemented && ct == compute::C32I {
            crate::log::internal("rocblas_gemm_ex: int8 GEMM on zlocm's kernel (cuBLAS does not take its shape)");
            // SAFETY: as above.
            return unsafe { self.int8(h) };
        }
        s
    }

    /// The int8 GEMM on zlocm's kernel, C already copied to D.
    unsafe fn int8(&self, h: &Handle) -> rocblas_status {
        // SAFETY: host scalars are i32s in host pointer mode.
        let (alpha_d, alpha_h) = unsafe { kernels::scalar(h, self.alpha, 4) };
        // SAFETY: as above.
        let (beta_d, beta_h) = unsafe { kernels::scalar(h, self.beta, 4) };
        let (ta, tb) = (i32::from(self.ta != rocblas_operation_none), i32::from(self.tb != rocblas_operation_none));
        let blocks = kernels::linear(self.m * self.n).grid.0;
        let mut done = 0i64;
        while done < self.batch {
            let chunk = (self.batch - done).min(65535);
            let (a, b, d, aa, ba, da);
            if self.arrays {
                let at = |p: *const c_void| p.wrapping_byte_offset((done * 8) as isize) as u64;
                (a, b, d, aa, ba, da) = (0u64, 0u64, 0u64, at(self.a), at(self.b), at(self.d));
            } else {
                (a, b, d) = (
                    self.a as u64 + (done * self.sa) as u64,
                    self.b as u64 + (done * self.sb) as u64,
                    self.d as u64 + (done * self.sd * 4) as u64,
                );
                (aa, ba, da) = (0u64, 0u64, 0u64);
            }
            let shape = Shape { grid: (blocks, chunk as u32, 1), block: (256, 1, 1), shared: 0 };
            let (m, n, k, lda, ldb, ldd, sa, sb, sd) =
                (self.m, self.n, self.k, self.lda, self.ldb, self.ldd, self.sa, self.sb, self.sd);
            // SAFETY: gemm_i8's parameters; the operands are the caller's.
            let s = unsafe {
                kernels::launch(
                    h,
                    "gemm_i8",
                    shape,
                    &args![
                        ta, tb, m, n, k, alpha_d, alpha_h, a, aa, lda, sa, b, ba, ldb, sb, beta_d, beta_h, d, da, ldd,
                        sd
                    ],
                )
            };
            if s != rocblas_status_success {
                return s;
            }
            done += chunk;
        }
        rocblas_status_success
    }
}

/// cuBLAS's algorithm for rocBLAS's `algo` and `solution_index`: `Err(rocblas_status_invalid_value)` for an index
/// that names no solution.
pub fn algorithm(algo: rocblas_gemm_algo, solution_index: i32) -> Result<i32, rocblas_status> {
    if algo != rocblas_gemm_algo_solution_index || solution_index <= 0 {
        return Ok(cublas::algo::DEFAULT);
    }
    if solution_index > SOLUTIONS {
        return Err(rocblas_status_invalid_value);
    }
    Ok(cublas::algo::ALGO0 + solution_index - 1)
}

/// Runs `g` on the handle: checks, the solution (only checked with `rocblas_gemm_flags_check_solution_index`), the
/// product.
unsafe fn gemm(
    handle: rocblas_handle,
    g: Gemm,
    algo: rocblas_gemm_algo,
    solution_index: i32,
    flags: u32,
) -> rocblas_status {
    // SAFETY: the caller's handle.
    unsafe {
        Handle::with(handle, |h| {
            if let Err(s) = g.check(h, false) {
                return s;
            }
            if g.compute_type().is_none() {
                return rocblas_status_not_implemented;
            }
            let algo = or_return!(algorithm(algo, solution_index));
            if flags & rocblas_gemm_flags_check_solution_index != 0 {
                return rocblas_status_success;
            }
            h.timed(|h| crate::check::numerics(h, "rocblas_gemm_ex", &[], || g.run(h, algo)))
        })
    }
}

/// Lists the solutions of `g` as rocBLAS's `getAllSolutions`.
unsafe fn solutions(handle: rocblas_handle, g: Gemm, list_array: *mut i32, list_size: *mut i32) -> rocblas_status {
    // SAFETY: the caller's handle.
    unsafe {
        Handle::with(handle, |h| {
            if let Err(s) = g.check(h, true) {
                return s;
            }
            if g.compute_type().is_none() {
                return rocblas_status_not_implemented;
            }
            list(list_array, list_size)
        })
    }
}

/// Writes the solution list (`*list_size` of them into `list_array`, padded with 0), or its length when `list_array`
/// is null.
unsafe fn list(list_array: *mut i32, list_size: *mut i32) -> rocblas_status {
    if list_size.is_null() {
        return rocblas_status_invalid_pointer;
    }
    // SAFETY: the caller's list and its size.
    unsafe {
        if list_array.is_null() {
            *list_size = SOLUTIONS;
            return rocblas_status_success;
        }
        for i in 0..(*list_size).max(0) {
            *list_array.add(i as usize) = if i < SOLUTIONS { i + 1 } else { 0 };
        }
    }
    rocblas_status_success
}

/// The `get_solutions_by_type` problem: a 4 x 4 x 4 product of the types.
fn by_type(input: rocblas_datatype, output: rocblas_datatype, compute: rocblas_datatype, batched: bool) -> Gemm {
    let dummy: *const c_void = std::ptr::NonNull::<u64>::dangling().as_ptr().cast_const().cast();
    Gemm {
        ta: rocblas_operation_none,
        tb: rocblas_operation_none,
        m: 4,
        n: 4,
        k: 4,
        alpha: dummy,
        a: dummy,
        a_type: input,
        lda: 4,
        sa: 16,
        b: dummy,
        b_type: input,
        ldb: 4,
        sb: 16,
        beta: dummy,
        c: dummy,
        c_type: output,
        ldc: 4,
        sc: 16,
        d: dummy.cast_mut(),
        d_type: output,
        ldd: 4,
        sd: 16,
        batch: 1,
        compute,
        arrays: batched,
    }
}

/// A `Gemm` from rocBLAS's argument list (`$sa`... the strides, 0 when unbatched or batched by arrays).
macro_rules! gemm_of {
    ($ta:expr, $tb:expr, $m:expr, $n:expr, $k:expr, $alpha:expr, $a:expr, $at:expr, $lda:expr, $sa:expr, $b:expr,
     $bt:expr, $ldb:expr, $sb:expr, $beta:expr, $c:expr, $ct:expr, $ldc:expr, $sc:expr, $d:expr, $dt:expr,
     $ldd:expr, $sd:expr, $batch:expr, $compute:expr, $arrays:expr) => {
        Gemm {
            ta: $ta,
            tb: $tb,
            m: $m as i64,
            n: $n as i64,
            k: $k as i64,
            alpha: $alpha,
            a: $a,
            a_type: $at,
            lda: $lda as i64,
            sa: $sa,
            b: $b,
            b_type: $bt,
            ldb: $ldb as i64,
            sb: $sb,
            beta: $beta,
            c: $c,
            c_type: $ct,
            ldc: $ldc as i64,
            sc: $sc,
            d: $d,
            d_type: $dt,
            ldd: $ldd as i64,
            sd: $sd,
            batch: $batch as i64,
            compute: $compute,
            arrays: $arrays,
        }
    };
}

/// `rocblas_gemm_ex` and `rocblas_gemm_ex_64`.
macro_rules! gemm_ex {
    ($($name:ident: $int:ty;)*) => {$(
        pub unsafe fn $name(
            handle: rocblas_handle, transA: rocblas_operation, transB: rocblas_operation, m: $int, n: $int, k: $int,
            alpha: *const c_void, a: *const c_void, a_type: rocblas_datatype, lda: $int, b: *const c_void,
            b_type: rocblas_datatype, ldb: $int, beta: *const c_void, c: *const c_void, c_type: rocblas_datatype,
            ldc: $int, d: *mut c_void, d_type: rocblas_datatype, ldd: $int, compute_type: rocblas_datatype,
            algo: rocblas_gemm_algo, solution_index: i32, flags: u32,
        ) -> rocblas_status {
            let g = gemm_of!(transA, transB, m, n, k, alpha, a, a_type, lda, 0, b, b_type, ldb, 0, beta, c, c_type,
                ldc, 0, d, d_type, ldd, 0, 1, compute_type, false);
            // SAFETY: the caller's arguments.
            unsafe { gemm(handle, g, algo, solution_index, flags) }
        }
    )*};
}

/// `rocblas_gemm_batched_ex` and its `_64`.
macro_rules! gemm_batched_ex {
    ($($name:ident: $int:ty;)*) => {$(
        pub unsafe fn $name(
            handle: rocblas_handle, transA: rocblas_operation, transB: rocblas_operation, m: $int, n: $int, k: $int,
            alpha: *const c_void, a: *const c_void, a_type: rocblas_datatype, lda: $int, b: *const c_void,
            b_type: rocblas_datatype, ldb: $int, beta: *const c_void, c: *const c_void, c_type: rocblas_datatype,
            ldc: $int, d: *mut c_void, d_type: rocblas_datatype, ldd: $int, batch_count: $int,
            compute_type: rocblas_datatype, algo: rocblas_gemm_algo, solution_index: i32, flags: u32,
        ) -> rocblas_status {
            let g = gemm_of!(transA, transB, m, n, k, alpha, a, a_type, lda, 0, b, b_type, ldb, 0, beta, c, c_type,
                ldc, 0, d, d_type, ldd, 0, batch_count, compute_type, true);
            // SAFETY: the caller's arguments.
            unsafe { gemm(handle, g, algo, solution_index, flags) }
        }
    )*};
}

/// `rocblas_gemm_strided_batched_ex` and its `_64`.
macro_rules! gemm_strided_batched_ex {
    ($($name:ident: $int:ty;)*) => {$(
        pub unsafe fn $name(
            handle: rocblas_handle, transA: rocblas_operation, transB: rocblas_operation, m: $int, n: $int, k: $int,
            alpha: *const c_void, a: *const c_void, a_type: rocblas_datatype, lda: $int, stride_a: rocblas_stride,
            b: *const c_void, b_type: rocblas_datatype, ldb: $int, stride_b: rocblas_stride, beta: *const c_void,
            c: *const c_void, c_type: rocblas_datatype, ldc: $int, stride_c: rocblas_stride, d: *mut c_void,
            d_type: rocblas_datatype, ldd: $int, stride_d: rocblas_stride, batch_count: $int,
            compute_type: rocblas_datatype, algo: rocblas_gemm_algo, solution_index: i32, flags: u32,
        ) -> rocblas_status {
            let g = gemm_of!(transA, transB, m, n, k, alpha, a, a_type, lda, stride_a, b, b_type, ldb, stride_b,
                beta, c, c_type, ldc, stride_c, d, d_type, ldd, stride_d, batch_count, compute_type, false);
            // SAFETY: the caller's arguments.
            unsafe { gemm(handle, g, algo, solution_index, flags) }
        }
    )*};
}

gemm_ex! {
    rocblas_gemm_ex: rocblas_int;
    rocblas_gemm_ex_64: i64;
}
gemm_batched_ex! {
    rocblas_gemm_batched_ex: rocblas_int;
    rocblas_gemm_batched_ex_64: i64;
}
gemm_strided_batched_ex! {
    rocblas_gemm_strided_batched_ex: rocblas_int;
    rocblas_gemm_strided_batched_ex_64: i64;
}

pub unsafe fn rocblas_gemm_ex_get_solutions(
    handle: rocblas_handle,
    transA: rocblas_operation,
    transB: rocblas_operation,
    m: rocblas_int,
    n: rocblas_int,
    k: rocblas_int,
    alpha: *const c_void,
    a: *const c_void,
    a_type: rocblas_datatype,
    lda: rocblas_int,
    b: *const c_void,
    b_type: rocblas_datatype,
    ldb: rocblas_int,
    beta: *const c_void,
    c: *const c_void,
    c_type: rocblas_datatype,
    ldc: rocblas_int,
    d: *mut c_void,
    d_type: rocblas_datatype,
    ldd: rocblas_int,
    compute_type: rocblas_datatype,
    _algo: rocblas_gemm_algo,
    _flags: u32,
    list_array: *mut rocblas_int,
    list_size: *mut rocblas_int,
) -> rocblas_status {
    let g = gemm_of!(
        transA,
        transB,
        m,
        n,
        k,
        alpha,
        a,
        a_type,
        lda,
        0,
        b,
        b_type,
        ldb,
        0,
        beta,
        c,
        c_type,
        ldc,
        0,
        d,
        d_type,
        ldd,
        0,
        1,
        compute_type,
        false
    );
    // SAFETY: the caller's arguments.
    unsafe { solutions(handle, g, list_array, list_size) }
}

pub unsafe fn rocblas_gemm_batched_ex_get_solutions(
    handle: rocblas_handle,
    transA: rocblas_operation,
    transB: rocblas_operation,
    m: rocblas_int,
    n: rocblas_int,
    k: rocblas_int,
    alpha: *const c_void,
    a: *const c_void,
    a_type: rocblas_datatype,
    lda: rocblas_int,
    b: *const c_void,
    b_type: rocblas_datatype,
    ldb: rocblas_int,
    beta: *const c_void,
    c: *const c_void,
    c_type: rocblas_datatype,
    ldc: rocblas_int,
    d: *mut c_void,
    d_type: rocblas_datatype,
    ldd: rocblas_int,
    batch_count: rocblas_int,
    compute_type: rocblas_datatype,
    _algo: rocblas_gemm_algo,
    _flags: u32,
    list_array: *mut rocblas_int,
    list_size: *mut rocblas_int,
) -> rocblas_status {
    let g = gemm_of!(
        transA,
        transB,
        m,
        n,
        k,
        alpha,
        a,
        a_type,
        lda,
        0,
        b,
        b_type,
        ldb,
        0,
        beta,
        c,
        c_type,
        ldc,
        0,
        d,
        d_type,
        ldd,
        0,
        batch_count,
        compute_type,
        true
    );
    // SAFETY: the caller's arguments.
    unsafe { solutions(handle, g, list_array, list_size) }
}

pub unsafe fn rocblas_gemm_strided_batched_ex_get_solutions(
    handle: rocblas_handle,
    transA: rocblas_operation,
    transB: rocblas_operation,
    m: rocblas_int,
    n: rocblas_int,
    k: rocblas_int,
    alpha: *const c_void,
    a: *const c_void,
    a_type: rocblas_datatype,
    lda: rocblas_int,
    stride_a: rocblas_stride,
    b: *const c_void,
    b_type: rocblas_datatype,
    ldb: rocblas_int,
    stride_b: rocblas_stride,
    beta: *const c_void,
    c: *const c_void,
    c_type: rocblas_datatype,
    ldc: rocblas_int,
    stride_c: rocblas_stride,
    d: *mut c_void,
    d_type: rocblas_datatype,
    ldd: rocblas_int,
    stride_d: rocblas_stride,
    batch_count: rocblas_int,
    compute_type: rocblas_datatype,
    _algo: rocblas_gemm_algo,
    _flags: u32,
    list_array: *mut rocblas_int,
    list_size: *mut rocblas_int,
) -> rocblas_status {
    let g = gemm_of!(
        transA,
        transB,
        m,
        n,
        k,
        alpha,
        a,
        a_type,
        lda,
        stride_a,
        b,
        b_type,
        ldb,
        stride_b,
        beta,
        c,
        c_type,
        ldc,
        stride_c,
        d,
        d_type,
        ldd,
        stride_d,
        batch_count,
        compute_type,
        false
    );
    // SAFETY: the caller's arguments.
    unsafe { solutions(handle, g, list_array, list_size) }
}

pub unsafe fn rocblas_gemm_ex_get_solutions_by_type(
    handle: rocblas_handle,
    input_type: rocblas_datatype,
    output_type: rocblas_datatype,
    compute_type: rocblas_datatype,
    _flags: u32,
    list_array: *mut rocblas_int,
    list_size: *mut rocblas_int,
) -> rocblas_status {
    // SAFETY: the caller's arguments.
    unsafe { solutions(handle, by_type(input_type, output_type, compute_type, false), list_array, list_size) }
}

pub unsafe fn rocblas_gemm_batched_ex_get_solutions_by_type(
    handle: rocblas_handle,
    input_type: rocblas_datatype,
    output_type: rocblas_datatype,
    compute_type: rocblas_datatype,
    _flags: u32,
    list_array: *mut rocblas_int,
    list_size: *mut rocblas_int,
) -> rocblas_status {
    // SAFETY: the caller's arguments.
    unsafe { solutions(handle, by_type(input_type, output_type, compute_type, true), list_array, list_size) }
}
