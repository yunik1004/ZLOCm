//! rocBLAS's mixed-precision level-1 functions (`rocblas_axpy_ex`, `dot_ex`, `dotc_ex`, `nrm2_ex`, `rot_ex`,
//! `scal_ex`, and their `_64` forms) and the half / bfloat16 ones (`rocblas_haxpy`, `hdot`, `bfdot`) on zlocm's
//! kernels, for the type combinations rocBLAS takes (others are `rocblas_status_not_implemented`), with rocBLAS's
//! checks and quick returns. Reductions run in one block; their host results go through the handle's device memory.
//! The batched forms (generated, `batched_own!`) call these once per batch.
#![allow(clippy::missing_safety_doc, clippy::too_many_arguments)]

use crate::convert::elem_size;
use crate::gemm::host_value;
use crate::generic;
use crate::handle::{Handle, cu_ok, driver};
use crate::kernels::{self, code};
use std::ffi::c_void;
use zlocm_kernels::args;
use zlocm_rocblas_sys::rocblas_datatype_::*;
use zlocm_rocblas_sys::rocblas_status_::*;
use zlocm_rocblas_sys::*;

/// The type letters of `types` if they are one of `combos` (each the letters of a kernel's types).
fn combo(types: &[rocblas_datatype], combos: &[&str]) -> Option<String> {
    let letters: String = types.iter().map(|&t| code(t)).collect::<Option<_>>()?;
    combos.contains(&letters.as_str()).then_some(letters)
}

/// The kernel name for `letters` under `prefix`: `axpy_h_h_h_s`.
fn name(prefix: &str, letters: &str) -> String {
    let mut s = prefix.to_string();
    for l in letters.chars() {
        s.push('_');
        s.push(l);
    }
    s
}

/// (alpha, x, y, execution) of rocBLAS's axpy_ex.
const AXPY: &[&str] = &["hhhs", "shhs", "bbbs", "sbbs", "hhhh", "ssss", "dddd", "cccc", "zzzz"];
/// (alpha, x, execution) of scal_ex.
const SCAL: &[&str] = &["hhs", "shs", "hhh", "bbs", "sbs", "sss", "ddd", "ccc", "zzz", "scc", "dzz"];
/// (x and y, c and s, execution) of rot_ex.
const ROT: &[&str] = &["bbs", "hhs", "sss", "ddd", "ccc", "csc", "zzz", "zdz"];
/// (x and y, result, execution) of dot_ex.
const DOT: &[&str] = &["hhh", "bbs", "hhs", "sss", "ddd", "ccc", "zzz", "sdd"];
/// (x, result, execution) of nrm2_ex.
const NRM2: &[&str] = &["hhs", "bbs", "sss", "ddd", "css", "zdd"];

pub unsafe fn rocblas_axpy_ex_64(
    handle: rocblas_handle,
    n: i64,
    alpha: *const c_void,
    alpha_type: rocblas_datatype,
    x: *const c_void,
    x_type: rocblas_datatype,
    incx: i64,
    y: *mut c_void,
    y_type: rocblas_datatype,
    incy: i64,
    execution_type: rocblas_datatype,
) -> rocblas_status {
    // SAFETY: the caller's handle.
    unsafe {
        Handle::blas(handle, |h| {
            if n <= 0 {
                return rocblas_status_success;
            }
            if alpha.is_null() {
                return rocblas_status_invalid_pointer;
            }
            let Some(t) = combo(&[alpha_type, x_type, y_type, execution_type], AXPY) else {
                return rocblas_status_not_implemented;
            };
            // SAFETY: a host alpha of its type.
            if h.pointer_mode == 0 && host_value(alpha, alpha_type) == (0., 0.) {
                return rocblas_status_success;
            }
            if x.is_null() || y.is_null() {
                return rocblas_status_invalid_pointer;
            }
            let (ad, ah) = kernels::scalar(h, alpha, elem_size(alpha_type) as usize);
            kernels::launch(h, &name("axpy", &t), kernels::linear(n), &args![n, ad, ah, x, incx, y, incy])
        })
    }
}

pub unsafe fn rocblas_scal_ex_64(
    handle: rocblas_handle,
    n: i64,
    alpha: *const c_void,
    alpha_type: rocblas_datatype,
    x: *mut c_void,
    x_type: rocblas_datatype,
    incx: i64,
    execution_type: rocblas_datatype,
) -> rocblas_status {
    // SAFETY: the caller's handle.
    unsafe {
        Handle::blas(handle, |h| {
            if n <= 0 || incx <= 0 {
                return rocblas_status_success;
            }
            let Some(t) = combo(&[alpha_type, x_type, execution_type], SCAL) else {
                return rocblas_status_not_implemented;
            };
            if alpha.is_null() {
                return rocblas_status_invalid_pointer;
            }
            // SAFETY: a host alpha of its type.
            if h.pointer_mode == 0 && host_value(alpha, alpha_type) == (1., 0.) {
                return rocblas_status_success;
            }
            if x.is_null() {
                return rocblas_status_invalid_pointer;
            }
            let (ad, ah) = kernels::scalar(h, alpha, elem_size(alpha_type) as usize);
            kernels::launch(h, &name("scal", &t), kernels::linear(n), &args![n, ad, ah, x, incx])
        })
    }
}

pub unsafe fn rocblas_rot_ex_64(
    handle: rocblas_handle,
    n: i64,
    x: *mut c_void,
    x_type: rocblas_datatype,
    incx: i64,
    y: *mut c_void,
    y_type: rocblas_datatype,
    incy: i64,
    c: *const c_void,
    s: *const c_void,
    cs_type: rocblas_datatype,
    execution_type: rocblas_datatype,
) -> rocblas_status {
    // SAFETY: the caller's handle.
    unsafe {
        Handle::blas(handle, |h| {
            if n <= 0 {
                return rocblas_status_success;
            }
            if x.is_null() || y.is_null() || c.is_null() || s.is_null() {
                return rocblas_status_invalid_pointer;
            }
            if x_type != y_type {
                return rocblas_status_not_implemented;
            }
            let Some(t) = combo(&[x_type, cs_type, execution_type], ROT) else {
                return rocblas_status_not_implemented;
            };
            let size = elem_size(cs_type) as usize;
            let ((cd, ch), (sd, sh)) = (kernels::scalar(h, c, size), kernels::scalar(h, s, size));
            kernels::launch(h, &name("rot", &t), kernels::linear(n), &args![n, x, incx, y, incy, cd, ch, sd, sh])
        })
    }
}

/// rocBLAS's workspace for a reduction of `n` elements into `ex` (`rocblas_reduction_workspace_size` with NB 512:
/// a partial result per 512 elements and one more), the size a query reports.
fn rocblas_workspace(n: i64, ex: rocblas_datatype) -> usize {
    let blocks = (n.max(1) - 1) / 512 + 1;
    (blocks + 1) as usize * elem_size(ex) as usize
}

/// A zero result for an empty reduction: on the device (in the handle's stream) or the host.
unsafe fn zero(h: &Handle, result: *mut c_void, result_type: rocblas_datatype) -> rocblas_status {
    let size = elem_size(result_type) as usize;
    let d = or_return!(driver());
    // SAFETY: the caller's result, of its type.
    unsafe {
        if h.pointer_mode != 0 {
            or_return!(cu_ok((d.cuMemsetD8Async)(result as u64, 0, size, h.stream)));
        } else {
            std::ptr::write_bytes(result.cast::<u8>(), 0, size);
        }
    }
    rocblas_status_success
}

/// The reduction `what` of x (and y) in `ex` into `result` (of `result_type`, on the device or the host), as
/// rocBLAS's multi-block reduction: partial results a block in the handle's workspace, then one final block. A
/// result for the host cannot be read back in a capture of the stream: `rocblas_status_internal_error` there,
/// nothing run (see [`Handle::host_result_in_capture`]).
unsafe fn reduce(
    h: &mut Handle,
    what: generic::Reduce,
    ex: i32,
    n: i64,
    x: generic::Op,
    y: generic::Op,
    result: *mut c_void,
    result_type: i32,
) -> rocblas_status {
    let host = h.pointer_mode == 0;
    if host && h.host_result_in_capture() {
        return rocblas_status_internal_error;
    }
    let m = h.malloc(&[generic::reduction_workspace(n, ex, 1)]);
    if !m.success {
        return rocblas_status_memory_error;
    }
    let out = generic::Op::strided(result, 0, 1, 0, result_type);
    // SAFETY: the workspace holds the partials; the caller's result.
    unsafe { generic::reduce(h, ex, what, n, x, y, 1, out, host, m.pointers[0]) }
}

/// The generic type code of `t`, as the kernels take it (complex `ex` for a complex `x`: nrm2's sums of squares).
fn ty(t: rocblas_datatype) -> i32 {
    generic::of_datatype(t).unwrap_or(-1)
}

unsafe fn dot(
    handle: rocblas_handle,
    n: i64,
    x: *const c_void,
    x_type: rocblas_datatype,
    incx: i64,
    y: *const c_void,
    y_type: rocblas_datatype,
    incy: i64,
    result: *mut c_void,
    result_type: rocblas_datatype,
    execution_type: rocblas_datatype,
    conj: bool,
) -> rocblas_status {
    // SAFETY: the caller's handle.
    unsafe {
        Handle::with(handle, |h| {
            if h.query {
                return if n <= 0 {
                    rocblas_status_size_unchanged
                } else {
                    h.set_optimal(&[rocblas_workspace(n, execution_type)])
                };
            }
            h.timed(|h| {
                if n <= 0 {
                    if result.is_null() {
                        return rocblas_status_invalid_pointer;
                    }
                    return zero(h, result, result_type);
                }
                if x.is_null() || y.is_null() || result.is_null() {
                    return rocblas_status_invalid_pointer;
                }
                if x_type != y_type {
                    return rocblas_status_not_implemented;
                }
                if combo(&[x_type, result_type, execution_type], DOT).is_none() {
                    return rocblas_status_not_implemented;
                }
                let (xo, yo) =
                    (generic::Op::strided(x, 0, incx, 0, ty(x_type)), generic::Op::strided(y, 0, incy, 0, ty(y_type)));
                reduce(h, generic::Reduce::Dot(conj), ty(execution_type), n, xo, yo, result, ty(result_type))
            })
        })
    }
}

pub unsafe fn rocblas_dot_ex_64(
    handle: rocblas_handle,
    n: i64,
    x: *const c_void,
    x_type: rocblas_datatype,
    incx: i64,
    y: *const c_void,
    y_type: rocblas_datatype,
    incy: i64,
    result: *mut c_void,
    result_type: rocblas_datatype,
    execution_type: rocblas_datatype,
) -> rocblas_status {
    // SAFETY: the caller's arguments.
    unsafe { dot(handle, n, x, x_type, incx, y, y_type, incy, result, result_type, execution_type, false) }
}

pub unsafe fn rocblas_dotc_ex_64(
    handle: rocblas_handle,
    n: i64,
    x: *const c_void,
    x_type: rocblas_datatype,
    incx: i64,
    y: *const c_void,
    y_type: rocblas_datatype,
    incy: i64,
    result: *mut c_void,
    result_type: rocblas_datatype,
    execution_type: rocblas_datatype,
) -> rocblas_status {
    // SAFETY: the caller's arguments.
    unsafe { dot(handle, n, x, x_type, incx, y, y_type, incy, result, result_type, execution_type, true) }
}

pub unsafe fn rocblas_nrm2_ex_64(
    handle: rocblas_handle,
    n: i64,
    x: *const c_void,
    x_type: rocblas_datatype,
    incx: i64,
    results: *mut c_void,
    result_type: rocblas_datatype,
    execution_type: rocblas_datatype,
) -> rocblas_status {
    // SAFETY: the caller's handle.
    unsafe {
        Handle::with(handle, |h| {
            if h.query {
                return if n <= 0 || incx <= 0 {
                    rocblas_status_size_unchanged
                } else {
                    h.set_optimal(&[rocblas_workspace(n, execution_type)])
                };
            }
            h.timed(|h| {
                if results.is_null() {
                    return rocblas_status_invalid_pointer;
                }
                if n <= 0 || incx <= 0 {
                    return zero(h, results, result_type);
                }
                if x.is_null() {
                    return rocblas_status_invalid_pointer;
                }
                if combo(&[x_type, result_type, execution_type], NRM2).is_none() {
                    return rocblas_status_not_implemented;
                }
                // Complex x: the sums of squares in the complex type of the execution type, the result its real part.
                let ex = if generic::complex(ty(x_type)) { ty(x_type) } else { ty(execution_type) };
                let xo = generic::Op::strided(x, 0, incx, 0, ty(x_type));
                reduce(h, generic::Reduce::Nrm2, ex, n, xo, xo, results, ty(result_type))
            })
        })
    }
}

/// The 32-bit forms, on the `_64` ones.
macro_rules! narrow_ex {
    ($($name:ident => $wide:ident($($arg:ident: $ty:ty),*) [$($int:ident),*];)*) => {$(
        pub unsafe fn $name(handle: rocblas_handle, $($arg: $ty),*) -> rocblas_status {
            $(let $int = i64::from($int);)*
            // SAFETY: the caller's arguments.
            unsafe { $wide(handle, $($arg),*) }
        }
    )*};
}

narrow_ex! {
    rocblas_axpy_ex => rocblas_axpy_ex_64(n: rocblas_int, alpha: *const c_void, alpha_type: rocblas_datatype,
        x: *const c_void, x_type: rocblas_datatype, incx: rocblas_int, y: *mut c_void, y_type: rocblas_datatype,
        incy: rocblas_int, execution_type: rocblas_datatype) [n, incx, incy];
    rocblas_scal_ex => rocblas_scal_ex_64(n: rocblas_int, alpha: *const c_void, alpha_type: rocblas_datatype,
        x: *mut c_void, x_type: rocblas_datatype, incx: rocblas_int, execution_type: rocblas_datatype) [n, incx];
    rocblas_rot_ex => rocblas_rot_ex_64(n: rocblas_int, x: *mut c_void, x_type: rocblas_datatype, incx: rocblas_int,
        y: *mut c_void, y_type: rocblas_datatype, incy: rocblas_int, c: *const c_void, s: *const c_void,
        cs_type: rocblas_datatype, execution_type: rocblas_datatype) [n, incx, incy];
    rocblas_dot_ex => rocblas_dot_ex_64(n: rocblas_int, x: *const c_void, x_type: rocblas_datatype,
        incx: rocblas_int, y: *const c_void, y_type: rocblas_datatype, incy: rocblas_int, result: *mut c_void,
        result_type: rocblas_datatype, execution_type: rocblas_datatype) [n, incx, incy];
    rocblas_dotc_ex => rocblas_dotc_ex_64(n: rocblas_int, x: *const c_void, x_type: rocblas_datatype,
        incx: rocblas_int, y: *const c_void, y_type: rocblas_datatype, incy: rocblas_int, result: *mut c_void,
        result_type: rocblas_datatype, execution_type: rocblas_datatype) [n, incx, incy];
    rocblas_nrm2_ex => rocblas_nrm2_ex_64(n: rocblas_int, x: *const c_void, x_type: rocblas_datatype,
        incx: rocblas_int, results: *mut c_void, result_type: rocblas_datatype,
        execution_type: rocblas_datatype) [n, incx];
}

/// haxpy, hdot and bfdot (and their `_64`): the `_ex` functions of one type.
macro_rules! typed {
    ($($name:ident($int:ty) $kind:ident;)*) => {$(typed!(@ $kind $name $int);)*};
    (@ haxpy $name:ident $int:ty) => {
        pub unsafe fn $name(
            handle: rocblas_handle, n: $int, alpha: *const rocblas_half, x: *const rocblas_half, incx: $int,
            y: *mut rocblas_half, incy: $int,
        ) -> rocblas_status {
            const H: rocblas_datatype = rocblas_datatype_f16_r;
            // SAFETY: the caller's arguments.
            unsafe {
                rocblas_axpy_ex_64(handle, n.into(), alpha.cast(), H, x.cast(), H, incx.into(), y.cast(), H,
                    incy.into(), H)
            }
        }
    };
    (@ hdot $name:ident $int:ty) => {
        pub unsafe fn $name(
            handle: rocblas_handle, n: $int, x: *const rocblas_half, incx: $int, y: *const rocblas_half, incy: $int,
            result: *mut rocblas_half,
        ) -> rocblas_status {
            const H: rocblas_datatype = rocblas_datatype_f16_r;
            // SAFETY: the caller's arguments.
            unsafe {
                rocblas_dot_ex_64(handle, n.into(), x.cast(), H, incx.into(), y.cast(), H, incy.into(), result.cast(),
                    H, H)
            }
        }
    };
    (@ bfdot $name:ident $int:ty) => {
        pub unsafe fn $name(
            handle: rocblas_handle, n: $int, x: *const rocblas_bfloat16, incx: $int, y: *const rocblas_bfloat16,
            incy: $int, result: *mut rocblas_bfloat16,
        ) -> rocblas_status {
            const B: rocblas_datatype = rocblas_datatype_bf16_r;
            // SAFETY: the caller's arguments.
            unsafe {
                rocblas_dot_ex_64(handle, n.into(), x.cast(), B, incx.into(), y.cast(), B, incy.into(), result.cast(),
                    B, rocblas_datatype_f32_r)
            }
        }
    };
}

typed! {
    rocblas_haxpy(rocblas_int) haxpy;
    rocblas_haxpy_64(i64) haxpy;
    rocblas_hdot(rocblas_int) hdot;
    rocblas_hdot_64(i64) hdot;
    rocblas_bfdot(rocblas_int) bfdot;
    rocblas_bfdot_64(i64) bfdot;
}
