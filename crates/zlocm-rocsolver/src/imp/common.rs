//! What the routines share: argument checks, statuses, enumerations, and small device operations.

pub use crate::Status;
pub use crate::arg::{Buf, Elem, Ints};
pub use crate::imp::nvx;
use crate::rocblas::rocblas;
pub use crate::run::Run;
pub use crate::run::UTIL;
pub use zlocm_kernels::args;
pub use zlocm_rocsolver_sys::rocblas_handle;
pub use zlocm_rocsolver_sys::rocblas_status_::*;

/// The real type of precision T.
pub type Re<T> = <T as Elem>::Real;

/// Problems up to this order go to the kernels even where cuSOLVER has the routine (one block per problem beats a
/// cuSOLVER call per problem there).
pub const SMALL: i64 = 32;

/// Whether `handle` is in rocBLAS's device memory size query mode.
#[allow(clippy::not_unsafe_ptr_arg_deref)] // rocBLAS checks the handle; this function does not dereference it
pub fn query(handle: rocblas_handle) -> bool {
    // SAFETY: rocBLAS's API on the caller's handle.
    rocblas().is_ok_and(|rb| unsafe { (rb.rocblas_is_device_memory_size_query)(handle) })
}

/// rocSOLVER's argument check: the handle, then values (enumerations), then sizes, then pointers (except in a size
/// query).
pub fn check(handle: rocblas_handle, values: bool, sizes: bool, pointers: bool) -> Result<(), Status> {
    if handle.is_null() {
        Err(rocblas_status_invalid_handle)
    } else if !values {
        Err(rocblas_status_invalid_value)
    } else if !sizes {
        Err(rocblas_status_invalid_size)
    } else if !pointers && !query(handle) {
        Err(rocblas_status_invalid_pointer)
    } else {
        Ok(())
    }
}

/// `check`, returning its failure from the enclosing function.
#[macro_export]
macro_rules! ck {
    ($h:expr, $values:expr, $sizes:expr, $pointers:expr) => {
        if let Err(s) = $crate::imp::common::check($h, $values, $sizes, $pointers) {
            return s;
        }
    };
}

/// The status of a run's result.
pub fn st(r: Result<(), Status>) -> Status {
    match r {
        Ok(()) => rocblas_status_success,
        Err(s) => s,
    }
}

/// Whether the pointer of `b` is given (a batch of none needs none).
pub fn has<T>(b: &Buf<T>) -> bool {
    !b.is_null()
}

/// `rocblas_fill`: Some(upper) for upper or lower.
pub fn upper(uplo: u32) -> Option<bool> {
    match uplo {
        121 => Some(true),
        122 => Some(false),
        _ => None,
    }
}

/// `rocblas_operation` as the kernels' trans character ('N', 'T', 'C'); for a real T 'C' is 'T'.
pub fn trans<T: Elem>(op: u32) -> Option<i32> {
    match op {
        111 => Some(b'N' as i32),
        112 => Some(b'T' as i32),
        113 => Some(if T::COMPLEX { b'C' } else { b'T' } as i32),
        _ => None,
    }
}

/// `rocblas_side`: Some(left) for left or right.
pub fn left(side: u32) -> Option<bool> {
    match side {
        141 => Some(true),
        142 => Some(false),
        _ => None,
    }
}

/// Sets each problem's first `n` integers of `x` to `value`.
pub fn set_ints(run: &Run, x: Ints, n: i64, value: i64, batch: i64) -> Result<(), Status> {
    if x.is_null() || n <= 0 {
        return Ok(());
    }
    run.launch(&UTIL, "ints_set", "", batch, &args![n, x, value, batch])
}

/// Copies each problem's first `n` integers of `src` to `dst`, adding `add`.
pub fn copy_ints(run: &Run, src: Ints, dst: Ints, n: i64, add: i64, batch: i64) -> Result<(), Status> {
    if dst.is_null() || n <= 0 {
        return Ok(());
    }
    run.launch(&UTIL, "ints_copy", "", batch, &args![n, src, dst, add, batch])
}

/// B := op(A) (op 0 none, 1 transpose, 2 conjugate transpose), B m x n, for the problems whose `when` is not 0 (all
/// without `when`).
pub fn lacpy<T: Elem>(
    run: &Run,
    m: i64,
    n: i64,
    a: Buf<T>,
    lda: i64,
    b: Buf<T>,
    ldb: i64,
    op: i32,
    when: Ints,
    batch: i64,
) -> Result<(), Status> {
    if m <= 0 || n <= 0 {
        return Ok(());
    }
    run.launch(&UTIL, "lacpy", T::P, batch, &args![m, n, a, lda, b, ldb, op, when, batch])
}

/// Sets each problem's first `n` elements of x (of the real type when `real`) to zero.
pub fn zero_fill<T: Elem>(run: &Run, x: Buf<T>, n: i64, real: bool, batch: i64) -> Result<(), Status> {
    if x.is_null() || n <= 0 {
        return Ok(());
    }
    run.launch(&UTIL, "zero_fill", T::P, batch, &args![n, x, real as i32, batch])
}

/// The integer array in the workspace that cuSOLVER's `int` results go to, one per problem.
pub fn info32(run: &mut Run, batch: i64) -> Ints {
    run.work::<i32>(1, batch).cast()
}

/// The batch's matrices (m x n, leading dimension ld) at addresses the host can name for NVIDIA's one-problem calls:
/// `a` itself, unless it is an array of device pointers under stream capture (the pointers cannot be read then),
/// when a strided copy in stream-ordered scratch memory stands in for it ([`unstage`] copies it back).
pub fn stage<T: Elem>(run: &mut Run, a: Buf<T>, m: i64, n: i64, ld: i64, batch: i64) -> Result<Buf<T>, Status> {
    if !run.capturing || a.arr == 0 || a.is_null() || m <= 0 || n <= 0 || batch <= 0 {
        return Ok(a);
    }
    let p = run.scratch((ld * n * batch) as usize * size_of::<T>())?;
    let w = Buf::new(p as _, ld * n);
    lacpy(run, m, n, a, ld, w, ld, 0, Ints::null(), batch)?;
    Ok(w)
}

/// Copies a [`stage`]d copy back into `a`.
pub fn unstage<T: Elem>(
    run: &Run,
    staged: Buf<T>,
    a: Buf<T>,
    m: i64,
    n: i64,
    ld: i64,
    batch: i64,
) -> Result<(), Status> {
    if staged.p == a.p {
        return Ok(());
    }
    lacpy(run, m, n, staged, ld, a, ld, 0, Ints::null(), batch)
}
