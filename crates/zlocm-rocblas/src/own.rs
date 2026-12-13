//! rocBLAS functions cuBLAS has no counterpart for, composed of cuBLAS calls and zlocm's kernels:
//! - gemmt (the uplo triangle of a general product): the generic GEMM kernel writing the triangle alone;
//! - cspr and zspr (complex symmetric packed rank-1 update), geam_ex (min-plus and plus-min products) and syrk_ex
//!   (mixed-precision rank-k update): zlocm's kernels.
#![allow(clippy::missing_safety_doc, clippy::too_many_arguments, non_snake_case)]

use crate::convert::elem_size;
use crate::cublas::compute;
use crate::gemm::host_value;
use crate::generic::Op;
use crate::handle::Handle;
use crate::kernels::{self, code};
use std::ffi::c_void;
use zlocm_kernels::args;
use zlocm_rocblas_sys::rocblas_datatype_::*;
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
    let (t, _, _) = types(letter);
    // SAFETY: the caller's handle.
    unsafe {
        Handle::with(handle, |h| {
            // rocBLAS's RETURN_ZERO_DEVICE_MEMORY_SIZE_IF_QUERIED, before the argument checks.
            if h.query {
                return rocblas_status_size_unchanged;
            }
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
                // The triangle alone, in one pass of the generic GEMM kernel (fill 1 upper, 2 lower), as rocBLAS's
                // gemmt kernel writes it.
                use crate::generic::{self, Op, Sc, Shape as S};
                let g = generic::of_datatype(t).unwrap_or(0);
                let op = |o| match o {
                    rocblas_operation_none => 0,
                    rocblas_operation_transpose => 1,
                    _ => 2,
                };
                let (alpha, beta) = (Sc::of(h, alpha, 0, g), Sc::of(h, beta, 0, g));
                let (a, b) = (Op::strided(A, 0, lda, 0, g), Op::strided(B, 0, ldb, 0, g));
                let c = Op::strided(C, 0, ldc, 0, g);
                let fill = if uplo == rocblas_fill_upper { 1 } else { 2 };
                generic::gemm_kernel(
                    h,
                    g,
                    op(ta),
                    op(tb),
                    n,
                    n,
                    k,
                    alpha,
                    a,
                    S::GENERAL,
                    b,
                    S::GENERAL,
                    beta,
                    c,
                    fill,
                    0,
                    1,
                )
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

/// The typed functions of gemmt.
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
            if std::ptr::eq(C, D) && ldc != ldd {
                return rocblas_status_invalid_size;
            }
            if m == 0 || n == 0 {
                return rocblas_status_success;
            }
            // As rocBLAS: A and B are needed for a product (k > 0, alpha not 0 on the host), C for beta not 0.
            let host = h.pointer_mode == 0;
            if beta.is_null() || D.is_null() || (k > 0 && alpha.is_null()) {
                return rocblas_status_invalid_pointer;
            }
            // SAFETY: the caller's host scalars, of the compute type.
            if k > 0 && host && host_value(alpha, compute_type) != (0., 0.) && (A.is_null() || B.is_null()) {
                return rocblas_status_invalid_pointer;
            }
            // SAFETY: as above.
            if host && host_value(beta, compute_type) != (0., 0.) && C.is_null() {
                return rocblas_status_invalid_pointer;
            }
            if std::ptr::eq(C, D) && c_type != d_type {
                return rocblas_status_invalid_value;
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

#[unsafe(no_mangle)]
unsafe extern "C" fn rocblas_herk_ex(
    handle: rocblas_handle,
    uplo: rocblas_fill,
    trans: rocblas_operation,
    n: rocblas_int,
    k: rocblas_int,
    alpha: *const c_void,
    a: *const c_void,
    a_type: rocblas_datatype,
    lda: rocblas_int,
    beta: *const c_void,
    c: *mut c_void,
    c_type: rocblas_datatype,
    ldc: rocblas_int,
    compute_type: rocblas_datatype,
) -> rocblas_status {
    crate::entry::call("rocblas_herk_ex", Vec::new, || unsafe {
        Handle::blas(handle, |h| {
            herk_ex(
                h,
                uplo,
                trans,
                n.into(),
                k.into(),
                alpha,
                Op::strided(a, 0, lda.into(), 0, a_type as i32),
                beta,
                Op::strided(c, 0, ldc.into(), 0, c_type as i32),
                compute_type,
                1,
                h.pointer_mode != 0,
            )
        })
    })
}

/// Runs mixed-precision HERK for strided complex matrices with real double scalars.
///
/// # Safety
/// `a` and `c` describe valid device operands, and `alpha` and `beta` are in the indicated address space.
pub(crate) unsafe fn herk_ex(
    h: &Handle,
    uplo: rocblas_fill,
    trans: rocblas_operation,
    n: i64,
    k: i64,
    alpha: *const c_void,
    a: Op,
    beta: *const c_void,
    c: Op,
    compute_type: rocblas_datatype,
    batch: i64,
    device_scalars: bool,
) -> rocblas_status {
    if !is_uplo(uplo) || !matches!(trans, rocblas_operation_none | rocblas_operation_conjugate_transpose) {
        return rocblas_status_invalid_value;
    }
    let trans = trans == rocblas_operation_conjugate_transpose;
    if n < 0 || k < 0 || a.ld < if trans { k } else { n } || c.ld < n || batch < 0 {
        return rocblas_status_invalid_size;
    }
    if n == 0 || batch == 0 {
        return rocblas_status_success;
    }
    let kernel = match (a.ty as rocblas_datatype, c.ty as rocblas_datatype, compute_type) {
        (rocblas_datatype_f32_c, rocblas_datatype_f32_c, rocblas_datatype_f64_c) => "herk_ex_c",
        (rocblas_datatype_f32_c, rocblas_datatype_f64_c, rocblas_datatype_f64_c) => "herk_ex_z",
        _ => return rocblas_status_not_implemented,
    };
    if beta.is_null() || (k != 0 && alpha.is_null()) {
        return rocblas_status_invalid_pointer;
    }
    let (ad, ah, bd, bh) = if device_scalars {
        if c.p == 0 || (k != 0 && a.p == 0) {
            return rocblas_status_invalid_pointer;
        }
        (alpha as u64, kernels::Scalar::default(), beta as u64, kernels::Scalar::default())
    } else {
        // SAFETY: validated non-null pointers to host doubles. HERK does not use alpha when k is zero.
        let (alpha, beta) = unsafe { (if k == 0 { 0.0 } else { *alpha.cast::<f64>() }, *beta.cast::<f64>()) };
        if alpha == 0.0 && beta == 1.0 {
            return rocblas_status_success;
        }
        if c.p == 0 || (alpha != 0.0 && a.p == 0) {
            return rocblas_status_invalid_pointer;
        }
        (0, kernels::Scalar { lo: alpha.to_bits(), hi: 0 }, 0, kernels::Scalar { lo: beta.to_bits(), hi: 0 })
    };
    let upper = i32::from(uplo == rocblas_fill_upper);
    let trans = i32::from(trans);
    let mut shape = kernels::linear(n * n);
    shape.grid.1 = batch.min(65535) as u32;
    // SAFETY: the kernel parameters match its signature and device memory is the caller's.
    unsafe {
        kernels::launch(
            h,
            kernel,
            shape,
            &args![upper, trans, n, k, ad, ah, a.p, a.off, a.ld, a.stride, bd, bh, c.p, c.off, c.ld, c.stride, batch],
        )
    }
}
