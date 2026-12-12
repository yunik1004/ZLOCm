//! What rocBLAS checks of every BLAS call, from its arguments by name: null pointers (`pointers`), and with
//! `ROCBLAS_CHECK_NUMERICS` or `rocblas_set_check_numerics_mode` the NaN, Inf, zero and denormal values of its
//! vectors and matrices (`numerics`): inputs before the call, outputs after, a line on standard error for each in
//! the info mode (or the warn mode, for those with NaN, Inf or denormals) and `rocblas_status_check_numerics_fail`
//! in the fail mode.

use crate::entry::{Scalar, Value};
use crate::handle::{Handle, cu_ok, driver};
use crate::kernels;
use std::ffi::c_void;
use zlocm_rocblas_sys::rocblas_check_numerics_mode_::*;
use zlocm_rocblas_sys::rocblas_status;
use zlocm_rocblas_sys::rocblas_status_::*;

fn int(args: &[(&str, Value)], name: &str) -> Option<i64> {
    args.iter().find(|(n, _)| *n == name).and_then(|(_, v)| match *v {
        Value::Int(i) => Some(i),
        Value::Uint(u) => i64::try_from(u).ok(),
        _ => None,
    })
}

/// `rocblas_status_invalid_pointer` if a pointer argument is null while every size the call has (`m`, `n`, `k`,
/// `batch_count`) is positive.
pub fn pointers(args: &[(&str, Value)]) -> Result<(), rocblas_status> {
    let empty = ["m", "n", "k", "batch_count"].iter().any(|s| int(args, s).is_some_and(|v| v <= 0));
    if !empty && args.iter().any(|(_, v)| matches!(v, Value::Ptr(p, _) if p.is_null())) {
        return Err(rocblas_status_invalid_pointer);
    }
    Ok(())
}

/// Whether the `trans*` argument `name` is "none" (rocBLAS's or cuBLAS's value of it).
fn none(args: &[(&str, Value)], name: &str) -> bool {
    int(args, name).is_none_or(|t| t == 0 || t == 111)
}

/// The shape (rows, columns, leading dimension or increment, whether a vector) of the operand `name`, if checked.
fn shape(args: &[(&str, Value)], name: &str) -> Option<(i64, i64, i64, bool)> {
    let (m, n, k) = (int(args, "m"), int(args, "n"), int(args, "k"));
    let trans = args.iter().any(|(a, _)| *a == "trans");
    match name {
        "x" | "y" => {
            let inc = int(args, &format!("inc{name}"))?;
            let len = match (m, trans) {
                (Some(m), true) => {
                    let n = n?;
                    if (name == "x") == none(args, "trans") { n } else { m }
                }
                (Some(m), false) if name == "x" => m,
                _ => n?,
            };
            Some((1, len, inc, true))
        }
        "A" | "a" | "B" | "b" | "C" | "c" | "D" | "d" => {
            let ld = int(args, &format!("ld{}", name.to_ascii_lowercase()))?;
            let op = format!("trans{}", name.to_ascii_uppercase());
            let (rows, cols) = match (name, m, n, k) {
                ("A" | "a", Some(m), Some(_), Some(k)) => (m, k),
                ("B" | "b", Some(_), Some(n), Some(k)) => (k, n),
                ("A" | "a" | "B" | "b", Some(m), Some(n), None) if args.iter().any(|(a, _)| *a == op) => (m, n),
                ("C" | "c" | "D" | "d", Some(m), Some(n), _) => (m, n),
                (_, None, Some(n), _) => (n, n),
                _ => return None,
            };
            let (rows, cols) = if none(args, &op) { (rows, cols) } else { (cols, rows) };
            Some((rows, cols, ld, false))
        }
        _ => None,
    }
}

/// The kernel checking elements of `kind`, and their size.
fn kernel(kind: Scalar) -> Option<(&'static str, i64)> {
    Some(match kind {
        Scalar::Half => ("numerics_h", 2),
        Scalar::Bf16 => ("numerics_b", 2),
        Scalar::F32 => ("numerics_s", 4),
        Scalar::F64 => ("numerics_d", 8),
        Scalar::C32 => ("numerics_c", 8),
        Scalar::C64 => ("numerics_z", 16),
        _ => return None,
    })
}

/// The flags (NaN, Inf, zero, denormal) of operand `p`.
fn flags(h: &Handle, p: *const c_void, kind: Scalar, (rows, cols, ld, vector): (i64, i64, i64, bool)) -> [u32; 4] {
    let mut out = [0u32; 4];
    let Some((name, size)) = kernel(kind) else { return out };
    if rows <= 0 || cols <= 0 || ld == 0 || p.is_null() {
        return out;
    }
    let Ok(d) = driver() else { return out };
    // A vector of negative increment from its last element; its elements are columns of one row.
    let (p, ld, inc) = if vector {
        let start = if ld < 0 { (1 - cols) * ld } else { 0 };
        (p.wrapping_byte_offset((start * size) as isize), ld, 0i64)
    } else {
        (p, ld, 1)
    };
    let mut dev = 0u64;
    // SAFETY: 16 bytes of the device's, zeroed on the handle's stream, the kernel's flags, read back and freed.
    unsafe {
        if (d.cuMemAlloc_v2)(&mut dev, 16) != 0 {
            return out;
        }
        let ok = cu_ok((d.cuMemsetD32Async)(dev, 0, 4, h.stream)).is_ok()
            && kernels::launch(
                h,
                name,
                kernels::linear(rows * cols),
                &zlocm_kernels::args![rows, cols, p, ld, inc, dev],
            ) == rocblas_status_success
            && cu_ok((d.cuStreamSynchronize)(h.stream)).is_ok();
        if ok {
            (d.cuMemcpyDtoHAsync_v2)(out.as_mut_ptr().cast(), dev, 16, h.stream);
            (d.cuStreamSynchronize)(h.stream);
        }
        (d.cuMemFree_v2)(dev);
    }
    out
}

/// Checks the operands of `args` (input, or output: the mutable ones) as `rocblas_check_numerics_abnormal_struct`.
fn check(h: &Handle, function: &str, args: &[(&str, Value)], input: bool) -> rocblas_status {
    let mode = h.check_numerics;
    let mut status = rocblas_status_success;
    for &(name, v) in args {
        let Value::Ptr(p, kind) = v else { continue };
        // Outputs are the operands that change: y, B (trsm, trmm), C, D; the rest are inputs.
        let output = matches!(name, "y" | "C" | "c" | "D" | "d") || name == "x" && !args.iter().any(|(a, _)| *a == "y");
        if !input && !output {
            continue;
        }
        let Some(shape) = shape(args, name) else { continue };
        let [nan, inf, zero, denorm] = flags(h, p, kind, shape);
        let abnormal = nan != 0 || inf != 0 || denorm != 0 && mode & rocblas_check_numerics_mode_only_nan_inf == 0;
        if mode & rocblas_check_numerics_mode_info != 0 || mode & rocblas_check_numerics_mode_warn != 0 && abnormal {
            eprintln!(
                "Function name:\t{function} :- {} :\t has_NaN {nan} has_zero {zero} has_Inf {inf} has_denorm {denorm}",
                if input { "Input" } else { "Output" }
            );
        }
        if abnormal && mode & rocblas_check_numerics_mode_fail != 0 {
            status = rocblas_status_check_numerics_fail;
        }
    }
    status
}

/// Runs `f`, checking the numerics of `args` before and after when the handle's mode asks.
pub fn numerics(
    h: &Handle,
    function: &str,
    args: &[(&str, Value)],
    f: impl FnOnce() -> rocblas_status,
) -> rocblas_status {
    if h.check_numerics == 0 {
        return f();
    }
    let s = check(h, function, args, true);
    if s != rocblas_status_success {
        return s;
    }
    let s = f();
    if s != rocblas_status_success {
        return s;
    }
    check(h, function, args, false)
}
