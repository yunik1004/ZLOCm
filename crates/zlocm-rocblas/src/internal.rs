//! The work of rocBLAS's internal C++ templates (`rocblas_internal_*`, which rocSOLVER calls): `csrc/internal.cpp`
//! defines them, with rocBLAS's names and signatures, over these functions, which run `generic`'s operations on the
//! handle's stream. Scalars come as rocBLAS's templates take them (a pointer the handle's pointer mode says is the
//! host's or the device's, with a batch stride); results of reductions go to the host in host pointer mode, the
//! stream waited for, as rocBLAS's.
#![allow(clippy::too_many_arguments, clippy::missing_safety_doc)]

use crate::generic::{self, Op, Reduce, Sc, Shape};
use crate::handle::{Handle, cu_ok, driver};
use std::ffi::c_void;
use zlocm_rocblas_sys::rocblas_status_::*;
use zlocm_rocblas_sys::{rocblas_datatype, rocblas_fill, rocblas_handle, rocblas_operation, rocblas_status};

/// A scalar as a template takes it: a pointer (host or device, as the handle's pointer mode says; always the
/// host's: `host`), its batch stride, its type.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ScIn {
    pub p: *const c_void,
    pub stride: i64,
    pub ty: i32,
    pub host: i32,
}

/// Runs `f` on the handle, its context current.
///
/// # Safety
/// `handle` is null or a live handle.
unsafe fn run(handle: rocblas_handle, f: impl FnOnce(&mut Handle) -> rocblas_status) -> rocblas_status {
    // SAFETY: the caller's.
    zlocm_kernels::device::entry(|| unsafe { Handle::with(handle, f) })
}

/// The scalar as the handle's pointer mode reads it.
///
/// # Safety
/// As [`Sc::of`].
unsafe fn sc(h: &Handle, s: ScIn) -> Sc {
    // SAFETY: the caller's.
    unsafe { Sc::at(h.pointer_mode != 0 && s.host == 0, s.p, s.stride, s.ty) }
}

macro_rules! entry {
    ($(fn $name:ident($($a:ident: $t:ty),* $(,)?) |$h:ident| $body:expr;)*) => {
        $(
            #[unsafe(no_mangle)]
            pub unsafe extern "C" fn $name(handle: rocblas_handle, $($a: $t),*) -> rocblas_status {
                // SAFETY: the template's arguments, as rocBLAS's take them.
                unsafe { run(handle, |$h| $body) }
            }
        )*
    };
}

entry! {
    fn zlocm_rbi_herk_ex(uplo: rocblas_fill, trans: rocblas_operation, n: i64, k: i64,
                        alpha: *const c_void, a: Op, beta: *const c_void, c: Op,
                        compute_type: rocblas_datatype, batch: i64) |h| {
        // rocBLAS's HERK template takes host scalars after its public dispatch has staged them.
        crate::own::herk_ex(h, uplo, trans, n, k, alpha, a, beta, c, compute_type, batch, false)
    };
    fn zlocm_rbi_axpy(ex: i32, n: i64, alpha: ScIn, x: Op, y: Op, batch: i64) |h| {
        let alpha = sc(h, alpha);
        generic::axpy(h, ex, n, alpha, x, y, batch)
    };
    fn zlocm_rbi_scal(ex: i32, n: i64, alpha: ScIn, x: Op, batch: i64) |h| {
        let alpha = sc(h, alpha);
        generic::scal(h, ex, n, alpha, x, batch)
    };
    fn zlocm_rbi_copy(n: i64, x: Op, y: Op, swap: i32, batch: i64) |h| generic::copy(h, n, x, y, swap != 0, batch);
    fn zlocm_rbi_rot(ex: i32, n: i64, x: Op, y: Op, c: ScIn, s: ScIn, batch: i64) |h| {
        let (c, s) = (sc(h, c), sc(h, s));
        generic::rot(h, ex, n, x, y, c, s, batch)
    };
    fn zlocm_rbi_rotm(n: i64, x: Op, y: Op, param: Op, host: *const f64, batch: i64) |h| {
        let mut hp = [0f64; 5];
        if !host.is_null() {
            // The template's five host values (the entry's body is unsafe).
            hp.copy_from_slice(std::slice::from_raw_parts(host, 5));
        }
        generic::rotm(h, n, x, y, param, hp, batch)
    };
    fn zlocm_rbi_rotg(a: Op, b: Op, c: Op, s: Op, batch: i64) |h| generic::rotg(h, a, b, c, s, batch);
    fn zlocm_rbi_rotmg(d1: Op, d2: Op, x1: Op, y1: Op, param: Op, batch: i64) |h| {
        generic::rotmg(h, d1, d2, x1, y1, param, batch)
    };
    fn zlocm_rbi_reduce(ex: i32, what: i32, n: i64, x: Op, y: Op, batch: i64, result: *mut c_void, rty: i32,
                        work: *mut c_void) |h| {
        let what = match what {
            0 => Reduce::Dot(false),
            1 => Reduce::Dot(true),
            2 => Reduce::Nrm2,
            _ => Reduce::Asum,
        };
        reduce(h, ex, what, n, x, y, batch, result, rty, work)
    };
    fn zlocm_rbi_amax(min: i32, wide: i32, n: i64, x: Op, batch: i64, result: *mut c_void, rty: i32,
                      work: *mut c_void) |h| {
        amax(h, min != 0, wide != 0, n, x, batch, result, rty, work)
    };
    fn zlocm_rbi_gemv(ex: i32, trans: i32, m: i64, n: i64, alpha: ScIn, a: Op, x: Op, beta: ScIn, y: Op,
                      batch: i64) |h| {
        let (alpha, beta) = (sc(h, alpha), sc(h, beta));
        generic::gemv(h, ex, trans, m, n, alpha, a, x, beta, y, batch)
    };
    fn zlocm_rbi_ger(ex: i32, conj: i32, m: i64, n: i64, alpha: ScIn, x: Op, y: Op, a: Op, batch: i64) |h| {
        let alpha = sc(h, alpha);
        generic::ger(h, ex, conj != 0, m, n, alpha, x, y, a, batch)
    };
    fn zlocm_rbi_symv(ex: i32, herm: i32, upper: i32, n: i64, alpha: ScIn, a: Op, x: Op, beta: ScIn, y: Op,
                      batch: i64) |h| {
        let (alpha, beta) = (sc(h, alpha), sc(h, beta));
        generic::symv(h, ex, herm != 0, upper != 0, n, alpha, a, x, beta, y, batch)
    };
    fn zlocm_rbi_syr2(ex: i32, herm: i32, upper: i32, n: i64, alpha: ScIn, x: Op, y: Op, a: Op, batch: i64) |h| {
        let alpha = sc(h, alpha);
        let y = (y.p != 0).then_some(y);
        generic::syr2(h, ex, herm != 0, upper != 0, n, alpha, x, y, a, batch)
    };
    fn zlocm_rbi_trmv(ex: i32, upper: i32, trans: i32, unit: i32, n: i64, a: Op, x: Op, w: *mut c_void, ws: i64,
                      batch: i64) |h| {
        generic::trmv(h, ex, upper != 0, trans, unit != 0, n, a, x, w as u64, ws, batch)
    };
    fn zlocm_rbi_trsv(ex: i32, upper: i32, trans: i32, unit: i32, n: i64, a: Op, x: Op, batch: i64) |h| {
        generic::trsv(h, ex, upper != 0, trans, unit != 0, n, a, x, batch)
    };
    fn zlocm_rbi_gemm(ex: i32, ta: i32, tb: i32, m: i64, n: i64, k: i64, alpha: ScIn, a: Op, b: Op, beta: ScIn,
                      c: Op, batch: i64) |h| {
        let (alpha, beta) = (sc(h, alpha), sc(h, beta));
        generic::gemm(h, ex, ta, tb, m, n, k, alpha, a, b, beta, c, batch)
    };
    fn zlocm_rbi_gemm_shaped(ex: i32, ta: i32, tb: i32, m: i64, n: i64, k: i64, alpha: ScIn, a: Op, sa: Shape,
                             b: Op, sb: Shape, beta: ScIn, c: Op, fill: i32, herm: i32, batch: i64) |h| {
        let (alpha, beta) = (sc(h, alpha), sc(h, beta));
        if m <= 0 || n <= 0 || batch <= 0 || (k <= 0 || alpha.is_zero()) && beta.is_one() {
            return rocblas_status_success;
        }
        generic::gemm_kernel(h, ex, ta, tb, m, n, k, alpha, a, sa, b, sb, beta, c, fill, herm, batch)
    };
    fn zlocm_rbi_trsm(ex: i32, batched: i32, wide: i32, left: i32, upper: i32, trans: i32, unit: i32, m: i64, n: i64,
                      alpha: ScIn, a: Op, b: Op, batch: i64, optimal: i32, w_x: *mut c_void, w_inv: *mut c_void,
                      supplied: Op, supplied_size: i64) |h| {
        let alpha = sc(h, alpha);
        let t = crate::trsm::Tri { left: left != 0, upper: upper != 0, trans, unit: unit != 0, m, n };
        crate::trsm::internal(h, ex, batched != 0, wide != 0, t, alpha, a, b, batch, optimal != 0, w_x as u64,
            w_inv as u64, supplied, supplied_size)
    };
    fn zlocm_rbi_trmm(ex: i32, left: i32, upper: i32, trans: i32, unit: i32, m: i64, n: i64, alpha: ScIn, a: Op,
                      b: Op, c: Op, batch: i64) |h| {
        let alpha = sc(h, alpha);
        generic::trmm(h, ex, left != 0, upper != 0, trans, unit != 0, m, n, alpha, a, b, c, batch)
    };
    fn zlocm_rbi_trtri(ex: i32, upper: i32, unit: i32, n: i64, a: Op, sub_a: i64, inv: Op, sub_inv: i64, batch: i64,
                       sub_batch: i64, c: Op) |h| {
        crate::trsm::internal_trtri(h, ex, upper != 0, unit != 0, n, a, sub_a, inv, sub_inv, batch, sub_batch, c)
    };
    fn zlocm_rbi_geam_ex(ex: i32, op: i32, ta: i32, tb: i32, m: i64, n: i64, k: i64, alpha: ScIn, a: Op, b: Op,
                         beta: ScIn, c: Op, d: Op, batch: i64) |h| {
        let (alpha, beta) = (sc(h, alpha), sc(h, beta));
        generic::geam_ex(h, ex, op, ta != 0, tb != 0, (m, n, k), alpha, a, b, beta, c, d, batch)
    };
    fn zlocm_rbi_abnormal(rows: i64, cols: i64, fill: i32, m: Op, batch: i64, flags: *mut [u32; 4]) |h| {
        // The template's four flags on the host (the entry's body is unsafe).
        let flags = &mut *flags;
        match crate::check::abnormal(h, rows, cols, fill, m, batch) {
            Ok(Some(f)) => {
                *flags = f;
                rocblas_status_success
            }
            Ok(None) => rocblas_status_continue,
            Err(s) => s,
        }
    };
}

/// A reduction's results: on the device (`result`, of type `rty`), or on the host through the workspace.
unsafe fn reduce(
    h: &Handle,
    ex: i32,
    what: Reduce,
    n: i64,
    x: Op,
    y: Op,
    batch: i64,
    result: *mut c_void,
    rty: i32,
    work: *mut c_void,
) -> rocblas_status {
    let host = h.pointer_mode == 0;
    if n <= 0 || batch <= 0 {
        // SAFETY: the caller's results.
        return unsafe { zero_results(h, result, batch, generic::esize(rty) as usize) };
    }
    let out = Op::strided(result, 0, 1, 0, rty);
    // SAFETY: the template's workspace (rocBLAS's reduction workspace) and results.
    unsafe { generic::reduce(h, ex, what, n, x, y, batch, out, host, work as u64) }
}

/// iamax's or iamin's results, as [`reduce`]'s.
unsafe fn amax(
    h: &Handle,
    min: bool,
    wide: bool,
    n: i64,
    x: Op,
    batch: i64,
    result: *mut c_void,
    rty: i32,
    work: *mut c_void,
) -> rocblas_status {
    let host = h.pointer_mode == 0;
    if n <= 0 || x.ld <= 0 || batch <= 0 {
        // SAFETY: the caller's results.
        return unsafe { zero_results(h, result, batch, generic::esize(rty) as usize) };
    }
    let out = Op::strided(result, 0, 1, 0, rty);
    // SAFETY: as above.
    unsafe { generic::amax(h, min, wide, n, x, batch, out, host, work as u64) }
}

/// rocBLAS's results of an empty reduction: zeros, set on the stream (device pointer mode) or on the host.
unsafe fn zero_results(h: &Handle, result: *mut c_void, batch: i64, size: usize) -> rocblas_status {
    if batch <= 0 || result.is_null() {
        return rocblas_status_success;
    }
    let bytes = batch as usize * size;
    if h.pointer_mode == 0 {
        // SAFETY: the caller's host results.
        unsafe { std::ptr::write_bytes(result.cast::<u8>(), 0, bytes) };
        return rocblas_status_success;
    }
    let d = match driver() {
        Ok(d) => d,
        Err(s) => return s,
    };
    // SAFETY: the caller's device results.
    cu_ok(unsafe { (d.cuMemsetD8Async)(result as u64, 0, bytes, h.stream) }).err().unwrap_or(rocblas_status_success)
}

/// The HIP device of the handle (for `rocblas_internal_get_device_prop`), or -1 for none.
///
/// # Safety
/// `handle` is null or a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zlocm_rbi_device(handle: rocblas_handle) -> i32 {
    // SAFETY: the caller's.
    unsafe { Handle::peek(handle) }.map_or(-1, |h| h.device)
}
