//! rocBLAS functions cuBLAS has no counterpart for, composed of cuBLAS calls and zlocm's kernels:
//! - gemmt (the uplo triangle of a general product): cuBLAS's GEMM into the handle's device memory, from a copy of
//!   C, and the triangle copied back;
//! - trtri (a triangular matrix's inverse): the identity solved against the triangle by cuBLAS's trsm (from a copy
//!   in the handle's device memory when it works in place);
//! - cspr and zspr (complex symmetric packed rank-1 update), geam_ex (min-plus and plus-min products) and syrk_ex
//!   (mixed-precision rank-k update): zlocm's kernels;
//! - trsm_ex and its batched forms: rocBLAS's trsm of the compute type (cuBLAS's), without the caller's inverse
//!   blocks, which only make rocBLAS's faster.
#![allow(clippy::missing_safety_doc, clippy::too_many_arguments, non_snake_case)]

use crate::aux::copy_2d;
use crate::convert::{diagonal, elem_size, fill};
use crate::cublas::{self, Cu, compute};
use crate::gemm::host_value;
use crate::handle::Handle;
use crate::kernels::{self, code};
use std::ffi::c_void;
use zlocm_kernels::args;
use zlocm_rocblas_sys::rocblas_datatype_::*;
use zlocm_rocblas_sys::rocblas_diagonal_::*;
use zlocm_rocblas_sys::rocblas_fill_::*;
use zlocm_rocblas_sys::rocblas_geam_ex_operation_::*;
use zlocm_rocblas_sys::rocblas_operation_::*;
use zlocm_rocblas_sys::rocblas_status_::*;
use zlocm_rocblas_sys::*;

fn is_trans(t: rocblas_operation) -> bool {
    matches!(t, rocblas_operation_none | rocblas_operation_transpose | rocblas_operation_conjugate_transpose)
}

fn is_uplo(u: rocblas_fill) -> bool {
    matches!(u, rocblas_fill_upper | rocblas_fill_lower)
}

/// rocBLAS's datatype, cuBLAS's compute type and the kernels' `identity` kind of s, d, c and z.
fn types(letter: char) -> (rocblas_datatype, u32, i32) {
    match letter {
        's' => (rocblas_datatype_f32_r, compute::C32F, 0),
        'd' => (rocblas_datatype_f64_r, compute::C64F, 1),
        'c' => (rocblas_datatype_f32_c, compute::C32F, 2),
        _ => (rocblas_datatype_f64_c, compute::C64F, 3),
    }
}

/// gemmt of type `letter` (s, d, c, z).
unsafe fn gemmt(
    handle: rocblas_handle,
    letter: char,
    uplo: rocblas_fill,
    ta: rocblas_operation,
    tb: rocblas_operation,
    n: i64,
    k: i64,
    alpha: *const c_void,
    A: *const c_void,
    lda: i64,
    B: *const c_void,
    ldb: i64,
    beta: *const c_void,
    C: *mut c_void,
    ldc: i64,
) -> rocblas_status {
    let (t, ct, _) = types(letter);
    let es = elem_size(t) as i64;
    // SAFETY: the caller's handle.
    unsafe {
        Handle::with(handle, |h| {
            if !is_trans(ta) || !is_trans(tb) || !is_uplo(uplo) {
                return rocblas_status_invalid_value;
            }
            if n < 0 || k < 0 {
                return rocblas_status_invalid_size;
            }
            let rows_a = if ta == rocblas_operation_none { n } else { k };
            let rows_b = if tb == rocblas_operation_none { k } else { n };
            if rows_a > lda || rows_b > ldb || n > ldc {
                return rocblas_status_invalid_size;
            }
            if n == 0 {
                return rocblas_status_success;
            }
            if h.query {
                return h.set_optimal(&[(n * n * es) as usize]);
            }
            if (k > 0 && alpha.is_null()) || beta.is_null() {
                return rocblas_status_invalid_pointer;
            }
            let mut k = k;
            if h.pointer_mode == 0 {
                let calc_ab = k > 0 && host_value(alpha, t) != (0., 0.);
                let beta_one = host_value(beta, t) == (1., 0.);
                if !calc_ab && beta_one {
                    return rocblas_status_success;
                }
                if (calc_ab && (A.is_null() || B.is_null())) || C.is_null() {
                    return rocblas_status_invalid_pointer;
                }
                if !calc_ab {
                    k = 0;
                }
            } else if C.is_null() {
                return rocblas_status_invalid_pointer;
            }
            h.timed(|h| {
                let m = h.malloc(&[(n * n * es) as usize]);
                if !m.success {
                    return rocblas_status_memory_error;
                }
                let w = m.pointers[0] as *mut c_void;
                let (width, ld) = ((n * es) as usize, (ldc * es) as usize);
                let s = copy_2d(width, n as usize, C, ld, w, width, Some(h.stream));
                if s != rocblas_status_success {
                    return s;
                }
                let (Some(cta), Some(ctb)) = (crate::convert::operation(ta), crate::convert::operation(tb)) else {
                    return rocblas_status_invalid_value;
                };
                let dt = crate::convert::datatype(t).unwrap_or(0);
                let s = cublas::cublas!(cublasGemmEx_64(
                    h.cublas,
                    cta,
                    ctb,
                    n,
                    n,
                    k,
                    alpha,
                    A,
                    dt,
                    lda,
                    B,
                    dt,
                    ldb,
                    beta,
                    w,
                    dt,
                    n,
                    ct,
                    cublas::algo::DEFAULT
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
                        u32,
                        i32,
                    ));
                if s != rocblas_status_success {
                    return s;
                }
                let upper = i32::from(uplo == rocblas_fill_upper);
                let bytes = es as i32;
                kernels::launch(h, "copy_triangle", kernels::linear(n * n), &args![upper, bytes, n, w, n, C, ldc])
            })
        })
    }
}

/// trtri of type `letter`.
unsafe fn trtri(
    handle: rocblas_handle,
    letter: char,
    uplo: rocblas_fill,
    diag: rocblas_diagonal,
    n: i64,
    A: *const c_void,
    lda: i64,
    invA: *mut c_void,
    ldinvA: i64,
) -> rocblas_status {
    let (t, _, kind) = types(letter);
    let es = elem_size(t) as i64;
    let in_place = std::ptr::eq(A, invA);
    // SAFETY: the caller's handle.
    unsafe {
        Handle::with(handle, |h| {
            if !is_uplo(uplo) || !matches!(diag, rocblas_diagonal_non_unit | rocblas_diagonal_unit) {
                return rocblas_status_invalid_value;
            }
            if n < 0 || lda < n || ldinvA < n {
                return rocblas_status_invalid_size;
            }
            if n == 0 {
                return rocblas_status_success;
            }
            if h.query {
                return if in_place { h.set_optimal(&[(n * n * es) as usize]) } else { rocblas_status_size_unchanged };
            }
            if A.is_null() || invA.is_null() {
                return rocblas_status_invalid_pointer;
            }
            h.timed(|h| {
                let m = h.malloc(&[if in_place { (n * n * es) as usize } else { 0 }]);
                if !m.success {
                    return rocblas_status_memory_error;
                }
                let (src, ld) = if in_place {
                    let w = m.pointers[0] as *mut c_void;
                    let s = copy_2d(
                        (n * es) as usize,
                        n as usize,
                        A,
                        (lda * es) as usize,
                        w,
                        (n * es) as usize,
                        Some(h.stream),
                    );
                    if s != rocblas_status_success {
                        return s;
                    }
                    (w.cast_const(), n)
                } else {
                    (A, lda)
                };
                let s = kernels::launch(h, "identity", kernels::linear(n * n), &args![kind, n, invA, ldinvA]);
                if s != rocblas_status_success {
                    return s;
                }
                let (Some(u), Some(dg)) = (fill(uplo), diagonal(diag)) else { return rocblas_status_invalid_value };
                // The scalar 1 of the type, from the host.
                let one: [f64; 2] = [1., 0.];
                let onef: [f32; 2] = [1., 0.];
                let alpha: *const c_void =
                    if matches!(letter, 's' | 'c') { onef.as_ptr().cast() } else { one.as_ptr().cast() };
                let set_mode = |mode: u32| cublas::cublas!(cublasSetPointerMode_v2(h.cublas, mode) as fn(Cu, u32));
                if h.pointer_mode != 0 {
                    or_return!(crate::handle::ok(set_mode(0)));
                }
                macro_rules! trsm {
                    ($f:ident) => {
                        cublas::cublas!($f(h.cublas, 0u32, u, 0u32, dg, n, n, alpha, src, ld, invA, ldinvA)
                            as fn(
                                Cu,
                                u32,
                                u32,
                                u32,
                                u32,
                                i64,
                                i64,
                                *const c_void,
                                *const c_void,
                                i64,
                                *mut c_void,
                                i64,
                            ))
                    };
                }
                let s = match letter {
                    's' => trsm!(cublasStrsm_v2_64),
                    'd' => trsm!(cublasDtrsm_v2_64),
                    'c' => trsm!(cublasCtrsm_v2_64),
                    _ => trsm!(cublasZtrsm_v2_64),
                };
                if h.pointer_mode != 0 {
                    set_mode(h.pointer_mode);
                }
                s
            })
        })
    }
}

/// cspr and zspr: AP += alpha x x^T.
unsafe fn spr(
    handle: rocblas_handle,
    letter: char,
    uplo: rocblas_fill,
    n: i64,
    alpha: *const c_void,
    x: *const c_void,
    incx: i64,
    AP: *mut c_void,
) -> rocblas_status {
    let (t, _, _) = types(letter);
    // SAFETY: the caller's handle.
    unsafe {
        Handle::blas(handle, |h| {
            if !is_uplo(uplo) {
                return rocblas_status_invalid_value;
            }
            if n < 0 || incx == 0 {
                return rocblas_status_invalid_size;
            }
            if n == 0 {
                return rocblas_status_success;
            }
            if alpha.is_null() {
                return rocblas_status_invalid_pointer;
            }
            if h.pointer_mode == 0 && host_value(alpha, t) == (0., 0.) {
                return rocblas_status_success;
            }
            if x.is_null() || AP.is_null() {
                return rocblas_status_invalid_pointer;
            }
            let (ad, ah) = kernels::scalar(h, alpha, elem_size(t) as usize);
            let upper = i32::from(uplo == rocblas_fill_upper);
            let name = if letter == 'c' { "spr_c" } else { "spr_z" };
            kernels::launch(h, name, kernels::linear(n * n), &args![upper, n, ad, ah, x, incx, AP])
        })
    }
}

/// The typed functions of gemmt, trtri and spr.
macro_rules! typed {
    ($(gemmt $name:ident $l:literal $T:ty, $int:ty;)*) => {$(
        pub unsafe fn $name(
            handle: rocblas_handle, uplo: rocblas_fill, transA: rocblas_operation, transB: rocblas_operation, n: $int,
            k: $int, alpha: *const $T, A: *const $T, lda: $int, B: *const $T, ldb: $int, beta: *const $T, C: *mut $T,
            ldc: $int,
        ) -> rocblas_status {
            // SAFETY: the caller's arguments.
            unsafe {
                gemmt(handle, $l, uplo, transA, transB, n.into(), k.into(), alpha.cast(), A.cast(), lda.into(),
                    B.cast(), ldb.into(), beta.cast(), C.cast(), ldc.into())
            }
        }
    )*};
}

typed! {
    gemmt rocblas_sgemmt 's' f32, rocblas_int;
    gemmt rocblas_dgemmt 'd' f64, rocblas_int;
    gemmt rocblas_cgemmt 'c' rocblas_float_complex, rocblas_int;
    gemmt rocblas_zgemmt 'z' rocblas_double_complex, rocblas_int;
    gemmt rocblas_sgemmt_64 's' f32, i64;
    gemmt rocblas_dgemmt_64 'd' f64, i64;
    gemmt rocblas_cgemmt_64 'c' rocblas_float_complex, i64;
    gemmt rocblas_zgemmt_64 'z' rocblas_double_complex, i64;
}

macro_rules! typed_trtri {
    ($($name:ident $l:literal $T:ty;)*) => {$(
        pub unsafe fn $name(
            handle: rocblas_handle, uplo: rocblas_fill, diag: rocblas_diagonal, n: rocblas_int, A: *const $T,
            lda: rocblas_int, invA: *mut $T, ldinvA: rocblas_int,
        ) -> rocblas_status {
            // SAFETY: the caller's arguments.
            unsafe { trtri(handle, $l, uplo, diag, n.into(), A.cast(), lda.into(), invA.cast(), ldinvA.into()) }
        }
    )*};
}

typed_trtri! {
    rocblas_strtri 's' f32;
    rocblas_dtrtri 'd' f64;
    rocblas_ctrtri 'c' rocblas_float_complex;
    rocblas_ztrtri 'z' rocblas_double_complex;
}

macro_rules! typed_spr {
    ($($name:ident $l:literal $T:ty, $int:ty;)*) => {$(
        pub unsafe fn $name(
            handle: rocblas_handle, uplo: rocblas_fill, n: $int, alpha: *const $T, x: *const $T, incx: $int,
            AP: *mut $T,
        ) -> rocblas_status {
            // SAFETY: the caller's arguments.
            unsafe { spr(handle, $l, uplo, n.into(), alpha.cast(), x.cast(), incx.into(), AP.cast()) }
        }
    )*};
}

typed_spr! {
    rocblas_cspr 'c' rocblas_float_complex, rocblas_int;
    rocblas_zspr 'z' rocblas_double_complex, rocblas_int;
    rocblas_cspr_64 'c' rocblas_float_complex, i64;
    rocblas_zspr_64 'z' rocblas_double_complex, i64;
}

pub unsafe fn rocblas_geam_ex(
    handle: rocblas_handle,
    transA: rocblas_operation,
    transB: rocblas_operation,
    m: rocblas_int,
    n: rocblas_int,
    k: rocblas_int,
    alpha: *const c_void,
    A: *const c_void,
    a_type: rocblas_datatype,
    lda: rocblas_int,
    B: *const c_void,
    b_type: rocblas_datatype,
    ldb: rocblas_int,
    beta: *const c_void,
    C: *const c_void,
    c_type: rocblas_datatype,
    ldc: rocblas_int,
    D: *mut c_void,
    d_type: rocblas_datatype,
    ldd: rocblas_int,
    compute_type: rocblas_datatype,
    geam_ex_op: rocblas_geam_ex_operation,
) -> rocblas_status {
    let (m, n, k, lda, ldb, ldc, ldd) =
        (i64::from(m), i64::from(n), i64::from(k), i64::from(lda), i64::from(ldb), i64::from(ldc), i64::from(ldd));
    // SAFETY: the caller's handle.
    unsafe {
        Handle::blas(handle, |h| {
            if !is_trans(transA) || !is_trans(transB) {
                return rocblas_status_invalid_value;
            }
            if !matches!(geam_ex_op, rocblas_geam_ex_operation_min_plus | rocblas_geam_ex_operation_plus_min) {
                return rocblas_status_invalid_value;
            }
            if m < 0 || n < 0 || k < 0 {
                return rocblas_status_invalid_size;
            }
            let rows_a = if transA == rocblas_operation_none { m } else { k };
            let rows_b = if transB == rocblas_operation_none { k } else { n };
            if lda < rows_a || ldb < rows_b || ldc < m || ldd < m {
                return rocblas_status_invalid_size;
            }
            if m == 0 || n == 0 {
                return rocblas_status_success;
            }
            if alpha.is_null() || beta.is_null() || A.is_null() || B.is_null() || C.is_null() || D.is_null() {
                return rocblas_status_invalid_pointer;
            }
            if std::ptr::eq(C, D) && (ldc != ldd || c_type != d_type) {
                return if ldc != ldd { rocblas_status_invalid_size } else { rocblas_status_invalid_value };
            }
            let same = [a_type, b_type, c_type, d_type].iter().all(|&t| t == compute_type);
            let letter = match compute_type {
                rocblas_datatype_f16_r => 'h',
                rocblas_datatype_f32_r => 's',
                rocblas_datatype_f64_r => 'd',
                _ => return rocblas_status_not_implemented,
            };
            if !same {
                return rocblas_status_not_implemented;
            }
            let size = elem_size(compute_type) as usize;
            let ((ad, ah), (bd, bh)) = (kernels::scalar(h, alpha, size), kernels::scalar(h, beta, size));
            let (op, ta, tb) = (
                geam_ex_op as i32,
                i32::from(transA != rocblas_operation_none),
                i32::from(transB != rocblas_operation_none),
            );
            kernels::launch(
                h,
                &format!("geam_ex_{letter}"),
                kernels::linear(m * n),
                &args![op, ta, tb, m, n, k, ad, ah, A, lda, B, ldb, bd, bh, C, ldc, D, ldd],
            )
        })
    }
}

pub unsafe fn rocblas_syrk_ex(
    handle: rocblas_handle,
    uplo: rocblas_fill,
    transA: rocblas_operation,
    n: rocblas_int,
    k: rocblas_int,
    alpha: *const c_void,
    A: *const c_void,
    a_type: rocblas_datatype,
    lda: rocblas_int,
    beta: *const c_void,
    C: *mut c_void,
    c_type: rocblas_datatype,
    ldc: rocblas_int,
    execution_type: rocblas_datatype,
) -> rocblas_status {
    let (n, k, lda, ldc) = (i64::from(n), i64::from(k), i64::from(lda), i64::from(ldc));
    // SAFETY: the caller's handle.
    unsafe {
        Handle::blas(handle, |h| {
            if !is_uplo(uplo) || !is_trans(transA) {
                return rocblas_status_invalid_value;
            }
            if n < 0 || k < 0 {
                return rocblas_status_invalid_size;
            }
            if ldc < n || lda < (if transA == rocblas_operation_none { n } else { k }) {
                return rocblas_status_invalid_size;
            }
            if n == 0 {
                return rocblas_status_success;
            }
            if alpha.is_null() || beta.is_null() {
                return rocblas_status_invalid_pointer;
            }
            let letters: Option<String> = [a_type, c_type, execution_type].iter().map(|&t| code(t)).collect();
            let Some(letters) = letters.filter(|l| ["bbs", "bss", "hhs", "hss", "ssd", "sdd"].contains(&l.as_str()))
            else {
                return rocblas_status_not_implemented;
            };
            let mut calc = k > 0;
            if h.pointer_mode == 0 {
                calc = calc && host_value(alpha, execution_type) != (0., 0.);
                if !calc && host_value(beta, execution_type) == (1., 0.) {
                    return rocblas_status_success;
                }
            }
            if C.is_null() || (calc && A.is_null()) {
                return rocblas_status_invalid_pointer;
            }
            let size = elem_size(execution_type) as usize;
            let ((ad, ah), (bd, bh)) = (kernels::scalar(h, alpha, size), kernels::scalar(h, beta, size));
            let (upper, trans) = (i32::from(uplo == rocblas_fill_upper), i32::from(transA != rocblas_operation_none));
            let l: Vec<char> = letters.chars().collect();
            kernels::launch(
                h,
                &format!("syrk_ex_{}_{}_{}", l[0], l[1], l[2]),
                kernels::linear(n * n),
                &args![upper, trans, n, k, ad, ah, A, lda, bd, bh, C, ldc],
            )
        })
    }
}

pub unsafe fn rocblas_trsm_ex(
    handle: rocblas_handle,
    side: rocblas_side,
    uplo: rocblas_fill,
    transA: rocblas_operation,
    diag: rocblas_diagonal,
    m: rocblas_int,
    n: rocblas_int,
    alpha: *const c_void,
    A: *const c_void,
    lda: rocblas_int,
    B: *mut c_void,
    ldb: rocblas_int,
    _invA: *const c_void,
    _invA_size: rocblas_int,
    compute_type: rocblas_datatype,
) -> rocblas_status {
    use crate::blas::*;
    // SAFETY: the caller's arguments, of the compute type.
    unsafe {
        match compute_type {
            rocblas_datatype_f32_r => {
                rocblas_strsm(handle, side, uplo, transA, diag, m, n, alpha.cast(), A.cast(), lda, B.cast(), ldb)
            }
            rocblas_datatype_f64_r => {
                rocblas_dtrsm(handle, side, uplo, transA, diag, m, n, alpha.cast(), A.cast(), lda, B.cast(), ldb)
            }
            rocblas_datatype_f32_c => {
                rocblas_ctrsm(handle, side, uplo, transA, diag, m, n, alpha.cast(), A.cast(), lda, B.cast(), ldb)
            }
            rocblas_datatype_f64_c => {
                rocblas_ztrsm(handle, side, uplo, transA, diag, m, n, alpha.cast(), A.cast(), lda, B.cast(), ldb)
            }
            _ => rocblas_status_not_implemented,
        }
    }
}

pub unsafe fn rocblas_trsm_batched_ex(
    handle: rocblas_handle,
    side: rocblas_side,
    uplo: rocblas_fill,
    transA: rocblas_operation,
    diag: rocblas_diagonal,
    m: rocblas_int,
    n: rocblas_int,
    alpha: *const c_void,
    A: *const c_void,
    lda: rocblas_int,
    B: *mut c_void,
    ldb: rocblas_int,
    batch_count: rocblas_int,
    _invA: *const c_void,
    _invA_size: rocblas_int,
    compute_type: rocblas_datatype,
) -> rocblas_status {
    use crate::blas::*;
    macro_rules! call {
        ($f:ident) => {
            $f(
                handle,
                side,
                uplo,
                transA,
                diag,
                m,
                n,
                alpha.cast(),
                A.cast(),
                lda,
                B.cast_const().cast(),
                ldb,
                batch_count,
            )
        };
    }
    // SAFETY: the caller's arguments, arrays of pointers to the compute type.
    unsafe {
        match compute_type {
            rocblas_datatype_f32_r => call!(rocblas_strsm_batched),
            rocblas_datatype_f64_r => call!(rocblas_dtrsm_batched),
            rocblas_datatype_f32_c => call!(rocblas_ctrsm_batched),
            rocblas_datatype_f64_c => call!(rocblas_ztrsm_batched),
            _ => rocblas_status_not_implemented,
        }
    }
}

pub unsafe fn rocblas_trsm_strided_batched_ex(
    handle: rocblas_handle,
    side: rocblas_side,
    uplo: rocblas_fill,
    transA: rocblas_operation,
    diag: rocblas_diagonal,
    m: rocblas_int,
    n: rocblas_int,
    alpha: *const c_void,
    A: *const c_void,
    lda: rocblas_int,
    stride_A: rocblas_stride,
    B: *mut c_void,
    ldb: rocblas_int,
    stride_B: rocblas_stride,
    batch_count: rocblas_int,
    _invA: *const c_void,
    _invA_size: rocblas_int,
    _stride_invA: rocblas_stride,
    compute_type: rocblas_datatype,
) -> rocblas_status {
    use crate::blas::*;
    macro_rules! call {
        ($f:ident) => {
            $f(
                handle,
                side,
                uplo,
                transA,
                diag,
                m,
                n,
                alpha.cast(),
                A.cast(),
                lda,
                stride_A,
                B.cast(),
                ldb,
                stride_B,
                batch_count,
            )
        };
    }
    // SAFETY: the caller's arguments, of the compute type.
    unsafe {
        match compute_type {
            rocblas_datatype_f32_r => call!(rocblas_strsm_strided_batched),
            rocblas_datatype_f64_r => call!(rocblas_dtrsm_strided_batched),
            rocblas_datatype_f32_c => call!(rocblas_ctrsm_strided_batched),
            rocblas_datatype_f64_c => call!(rocblas_ztrsm_strided_batched),
            _ => rocblas_status_not_implemented,
        }
    }
}
