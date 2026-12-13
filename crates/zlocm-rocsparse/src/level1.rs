//! Sparse level 1: a sparse vector (values and indices) against a dense one.

use crate::core::*;
use crate::descr::*;
use crate::kernels;
use crate::nv::{self, nv};
use std::ffi::c_void;
use zlocm_kernels::args;
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    axpyi => [rocsparse_saxpyi, rocsparse_daxpyi, rocsparse_caxpyi, rocsparse_zaxpyi],
    doti => [rocsparse_sdoti, rocsparse_ddoti, rocsparse_cdoti, rocsparse_zdoti],
    dotci => [rocsparse_cdotci, rocsparse_zdotci],
    gthr => [rocsparse_sgthr, rocsparse_dgthr, rocsparse_cgthr, rocsparse_zgthr],
    gthrz => [rocsparse_sgthrz, rocsparse_dgthrz, rocsparse_cgthrz, rocsparse_zgthrz],
    roti => [rocsparse_sroti, rocsparse_droti],
    sctr => [rocsparse_ssctr, rocsparse_dsctr, rocsparse_csctr, rocsparse_zsctr],
    isctr => [rocsparse_isctr],
    axpby => [rocsparse_axpby],
    gather => [rocsparse_gather],
    scatter => [rocsparse_scatter],
    rot => [rocsparse_rot],
    spvv => [rocsparse_spvv],
);

/// `y[x_ind[i] - base] += alpha * x_val[i]`.
unsafe fn axpyi<T: Scalar>(
    handle: rocsparse_handle,
    nnz: rocsparse_int,
    alpha: *const T,
    x_val: *const T,
    x_ind: *const rocsparse_int,
    y: *mut T,
    base: rocsparse_index_base,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ensure!(base <= 1, INVALID_VALUE);
    size!(nnz);
    if nnz == 0 {
        return Ok(());
    }
    let alpha = h.scal(alpha)?;
    ptr!(x_val, x_ind, y);
    let n = nnz as i64;
    // SAFETY: the arrays hold `nnz` values and `y` every index, the API's contract.
    unsafe { h.launch(&kernels::level1, &format!("axpyi_{}", T::T), n as u64, &args![n, alpha, x_val, x_ind, y, base]) }
}

/// The sum of `x_val[i] * y[x_ind[i] - base]`, `x_val` conjugated when `conj`.
#[allow(clippy::too_many_arguments)]
unsafe fn dot<T: Scalar>(
    handle: rocsparse_handle,
    nnz: rocsparse_int,
    x_val: *const T,
    x_ind: *const rocsparse_int,
    y: *const T,
    result: *mut T,
    base: rocsparse_index_base,
    conj: bool,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ensure!(base <= 1, INVALID_VALUE);
    size!(nnz);
    if nnz == 0 && !result.is_null() {
        return h.result(result, |r| memset(h.stream, r.cast(), 0, size_of::<T>()));
    }
    ptr!(x_val, x_ind, y, result);
    let n = nnz as i64;
    h.result(result, |r| {
        let shape = zlocm_kernels::Shape { grid: (1, 1, 1), block: (256, 1, 1), shared: 0 };
        // SAFETY: the arrays hold `nnz` values and `y` every index, the API's contract; `r` one value.
        unsafe {
            h.launch_shape(
                &kernels::level1,
                &format!("doti_{}_i32", T::T),
                shape,
                &args![n, x_val, x_ind, y, r, base, conj],
            )
        }
    })
}

/// `result = sum x_val[i] * y[x_ind[i] - base]`.
unsafe fn doti<T: Scalar>(
    handle: rocsparse_handle,
    nnz: rocsparse_int,
    x_val: *const T,
    x_ind: *const rocsparse_int,
    y: *const T,
    result: *mut T,
    base: rocsparse_index_base,
) -> Result {
    // SAFETY: the caller's.
    unsafe { dot(handle, nnz, x_val, x_ind, y, result, base, false) }
}

/// `result = sum conj(x_val[i]) * y[x_ind[i] - base]`.
unsafe fn dotci<T: Scalar>(
    handle: rocsparse_handle,
    nnz: rocsparse_int,
    x_val: *const T,
    x_ind: *const rocsparse_int,
    y: *const T,
    result: *mut T,
    base: rocsparse_index_base,
) -> Result {
    // SAFETY: the caller's.
    unsafe { dot(handle, nnz, x_val, x_ind, y, result, base, true) }
}

/// Gathers `x_val[i] = y[x_ind[i] - base]`, zeroing those entries of `y` when `zero`.
unsafe fn gather_into<T: Scalar>(
    handle: rocsparse_handle,
    nnz: rocsparse_int,
    y: *mut T,
    x_val: *mut T,
    x_ind: *const rocsparse_int,
    base: rocsparse_index_base,
    zero: bool,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ensure!(base <= 1, INVALID_VALUE);
    size!(nnz);
    if nnz == 0 {
        return Ok(());
    }
    ptr!(y, x_val, x_ind);
    let n = nnz as i64;
    // SAFETY: the arrays hold `nnz` values and `y` every index, the API's contract.
    unsafe { h.launch(&kernels::level1, &format!("gthr_{}", T::T), n as u64, &args![n, y, x_val, x_ind, base, zero]) }
}

unsafe fn gthr<T: Scalar>(
    handle: rocsparse_handle,
    nnz: rocsparse_int,
    y: *const T,
    x_val: *mut T,
    x_ind: *const rocsparse_int,
    base: rocsparse_index_base,
) -> Result {
    // SAFETY: the caller's; `y` is only read.
    unsafe { gather_into(handle, nnz, y as *mut T, x_val, x_ind, base, false) }
}

unsafe fn gthrz<T: Scalar>(
    handle: rocsparse_handle,
    nnz: rocsparse_int,
    y: *mut T,
    x_val: *mut T,
    x_ind: *const rocsparse_int,
    base: rocsparse_index_base,
) -> Result {
    // SAFETY: the caller's.
    unsafe { gather_into(handle, nnz, y, x_val, x_ind, base, true) }
}

/// Applies the Givens rotation (`c`, `s`) to the sparse `x` and `y` at its indices.
#[allow(clippy::too_many_arguments)]
unsafe fn roti<T: Scalar>(
    handle: rocsparse_handle,
    nnz: rocsparse_int,
    x_val: *mut T,
    x_ind: *const rocsparse_int,
    y: *mut T,
    c: *const T,
    s: *const T,
    base: rocsparse_index_base,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    size!(nnz);
    if nnz > 0 {
        ptr!(x_val, x_ind, y);
    }
    ptr!(c, s);
    ensure!(base <= 1, INVALID_VALUE);
    if nnz == 0 {
        return Ok(());
    }
    let (c, s) = (h.scal(c)?, h.scal(s)?);
    let n = nnz as i64;
    // SAFETY: the arrays hold `nnz` values and `y` every index, the API's contract.
    unsafe { h.launch(&kernels::level1, &format!("roti_{}", T::T), n as u64, &args![n, x_val, x_ind, y, c, s, base]) }
}

/// Scatters `y[x_ind[i] - base] = x_val[i]` with the kernel of suffix `t`.
unsafe fn scatter_with<T>(
    handle: rocsparse_handle,
    nnz: rocsparse_int,
    x_val: *const T,
    x_ind: *const rocsparse_int,
    y: *mut T,
    base: rocsparse_index_base,
    t: &str,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ensure!(base <= 1, INVALID_VALUE);
    size!(nnz);
    if nnz == 0 {
        return Ok(());
    }
    ptr!(x_val, x_ind, y);
    let n = nnz as i64;
    // SAFETY: the arrays hold `nnz` values and `y` every index, the API's contract.
    unsafe { h.launch(&kernels::level1, &format!("sctr_{t}"), n as u64, &args![n, x_val, x_ind, y, base]) }
}

unsafe fn sctr<T: Scalar>(
    handle: rocsparse_handle,
    nnz: rocsparse_int,
    x_val: *const T,
    x_ind: *const rocsparse_int,
    y: *mut T,
    base: rocsparse_index_base,
) -> Result {
    // SAFETY: the caller's.
    unsafe { scatter_with(handle, nnz, x_val, x_ind, y, base, T::T) }
}

unsafe fn isctr(
    handle: rocsparse_handle,
    nnz: rocsparse_int,
    x_val: *const rocsparse_int,
    x_ind: *const rocsparse_int,
    y: *mut rocsparse_int,
    base: rocsparse_index_base,
) -> Result {
    // SAFETY: the caller's.
    unsafe { scatter_with(handle, nnz, x_val, x_ind, y, base, "i") }
}

use rocsparse_datatype_::*;
use rocsparse_indextype_::*;

/// cuSPARSE's descriptor of the sparse vector `x`, its value type `NOT_IMPLEMENTED` unless one of `types`.
fn nv_spvec(x: &SpVec, types: &[rocsparse_datatype]) -> Result<nv::SpVec> {
    ensure!(matches!(x.idx_type, rocsparse_indextype_i32 | rocsparse_indextype_i64), NOT_IMPLEMENTED);
    ensure!(types.contains(&x.data_type), NOT_IMPLEMENTED);
    let (it, dt) = (nv::index_type(x.idx_type)?, nv::data_type(x.data_type)?);
    let mut d = std::ptr::null_mut();
    nv!(cusparseCreateSpVec(&mut d, x.size, x.nnz, x.idx, x.val, it, x.base, dt))?;
    Ok(nv::SpVec(d))
}

/// cuSPARSE's descriptor of the dense vector `y`.
fn nv_dnvec(y: &DnVec) -> Result<nv::DnVec> {
    let mut d = std::ptr::null_mut();
    nv!(cusparseCreateDnVec(&mut d, y.size, y.values, nv::data_type(y.data_type)?))?;
    Ok(nv::DnVec(d))
}

/// The value types of `rocsparse_axpby` and `rocsparse_rot` with 32- and 64-bit indices.
const FLOATS: [rocsparse_datatype; 4] =
    [rocsparse_datatype_f32_r, rocsparse_datatype_f64_r, rocsparse_datatype_f32_c, rocsparse_datatype_f64_c];
/// The value types of `rocsparse_gather` and `rocsparse_scatter`.
const MOVABLE: [rocsparse_datatype; 7] = [
    rocsparse_datatype_i8_r,
    rocsparse_datatype_f16_r,
    rocsparse_datatype_bf16_r,
    rocsparse_datatype_f32_r,
    rocsparse_datatype_f64_r,
    rocsparse_datatype_f32_c,
    rocsparse_datatype_f64_c,
];

/// The handle, sparse and dense vector after rocSPARSE's checks of the generic level 1 functions: pointers, then
/// matching value types.
///
/// # Safety
/// Each pointer is null or what the API's constructor made.
unsafe fn vectors<'a>(
    handle: rocsparse_handle,
    x: rocsparse_const_spvec_descr,
    y: rocsparse_const_dnvec_descr,
) -> Result<(&'a mut Handle, &'a SpVec, &'a DnVec)> {
    // SAFETY: the caller's.
    let h = unsafe { Handle::get(handle) }?;
    // SAFETY: the caller's.
    let (x, y) = unsafe { (SpVec::get(x)?, DnVec::get(y)?) };
    ensure!(x.data_type == y.data_type, NOT_IMPLEMENTED);
    Ok((h, x, y))
}

/// `y = alpha * x + beta * y` (x sparse, y dense): cuSPARSE's Axpby.
unsafe fn axpby(
    handle: rocsparse_handle,
    alpha: *const c_void,
    x: rocsparse_const_spvec_descr,
    beta: *const c_void,
    y: rocsparse_dnvec_descr,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    ptr!(alpha, x, beta, y);
    // SAFETY: the API's contract.
    let (h, x, y) = unsafe { vectors(handle, x, y) }?;
    let xd = nv_spvec(x, &FLOATS)?;
    if y.size == 0 {
        return Ok(());
    }
    let yd = nv_dnvec(y)?;
    nv!(cusparseAxpby(h.nv()?, alpha, xd.0, beta, yd.0))
}

/// `x = y[x's indices]`: cuSPARSE's Gather.
unsafe fn gather(handle: rocsparse_handle, y: rocsparse_const_dnvec_descr, x: rocsparse_spvec_descr) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    ptr!(y, x);
    // SAFETY: the API's contract.
    let (h, x, y) = unsafe { vectors(handle, x, y) }?;
    let xd = nv_spvec(x, &MOVABLE)?;
    if x.nnz == 0 {
        return Ok(());
    }
    let yd = nv_dnvec(y)?;
    nv!(cusparseGather(h.nv()?, yd.0, xd.0))
}

/// `y[x's indices] = x`: cuSPARSE's Scatter.
unsafe fn scatter(handle: rocsparse_handle, x: rocsparse_const_spvec_descr, y: rocsparse_dnvec_descr) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    ptr!(x, y);
    // SAFETY: the API's contract.
    let (h, x, y) = unsafe { vectors(handle, x, y) }?;
    let xd = nv_spvec(x, &MOVABLE)?;
    if x.nnz == 0 {
        return Ok(());
    }
    let yd = nv_dnvec(y)?;
    nv!(cusparseScatter(h.nv()?, xd.0, yd.0))
}

/// The Givens rotation (`c`, `s`) of the sparse `x` and the dense `y` at x's indices: cuSPARSE's Rot.
unsafe fn rot(
    handle: rocsparse_handle,
    c: *const c_void,
    s: *const c_void,
    x: rocsparse_spvec_descr,
    y: rocsparse_dnvec_descr,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    ptr!(c, s, x, y);
    // SAFETY: the API's contract.
    let (h, x, y) = unsafe { vectors(handle, x, y) }?;
    let xd = nv_spvec(x, &FLOATS)?;
    if x.nnz == 0 {
        return Ok(());
    }
    let yd = nv_dnvec(y)?;
    nv!(cusparseRot(h.nv()?, c, s, xd.0, yd.0))
}

/// Whether rocSPARSE's spvv computes in `compute` on values of type `t`.
fn spvv_types(compute: rocsparse_datatype, t: rocsparse_datatype) -> bool {
    match t {
        rocsparse_datatype_f16_r | rocsparse_datatype_bf16_r => compute == rocsparse_datatype_f32_r,
        rocsparse_datatype_i8_r => matches!(compute, rocsparse_datatype_f32_r | rocsparse_datatype_i32_r),
        _ => FLOATS.contains(&t) && compute == t,
    }
}

/// The bytes of a value of type `t`.
fn bytes_of_type(t: rocsparse_datatype) -> usize {
    match t {
        rocsparse_datatype_f64_c => 16,
        rocsparse_datatype_f64_r | rocsparse_datatype_f32_c => 8,
        _ => 4,
    }
}

/// `result = op(x) . y` in `compute`; with no buffer, the buffer's size: cuSPARSE's SpVV.
#[allow(clippy::too_many_arguments)]
unsafe fn spvv(
    handle: rocsparse_handle,
    trans: rocsparse_operation,
    x: rocsparse_const_spvec_descr,
    y: rocsparse_const_dnvec_descr,
    result: *mut c_void,
    compute: rocsparse_datatype,
    buffer_size: *mut usize,
    temp_buffer: *mut c_void,
) -> Result {
    use rocsparse_operation_::*;
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    ensure!((rocsparse_operation_none..=rocsparse_operation_conjugate_transpose).contains(&trans), INVALID_VALUE);
    nv::data_type(compute)?;
    ptr!(x, y, result);
    if temp_buffer.is_null() {
        ptr!(buffer_size);
    }
    // SAFETY: the API's contract.
    let (h, x, y) = unsafe { vectors(handle, x, y) }?;
    ensure!(matches!(x.idx_type, rocsparse_indextype_i32 | rocsparse_indextype_i64), NOT_IMPLEMENTED);
    ensure!(spvv_types(compute, x.data_type), NOT_IMPLEMENTED);
    let complex = matches!(compute, rocsparse_datatype_f32_c | rocsparse_datatype_f64_c);
    // A real product ignores `trans`; a complex one has no transpose.
    ensure!(!complex || trans != rocsparse_operation_transpose, NOT_IMPLEMENTED);
    let op = if complex && trans == rocsparse_operation_conjugate_transpose {
        nv::cusparseOperation_t::CUSPARSE_OPERATION_CONJUGATE_TRANSPOSE
    } else {
        nv::cusparseOperation_t::CUSPARSE_OPERATION_NON_TRANSPOSE
    };
    let xd = nv_spvec(x, &[x.data_type])?;
    let yd = nv_dnvec(y)?;
    let ct = nv::data_type(compute)?;
    let cu = h.nv()?;
    if temp_buffer.is_null() {
        let mut size = 0usize;
        nv!(cusparseSpVV_bufferSize(cu, op, xd.0, yd.0, result, ct, &mut size))?;
        // SAFETY: checked above, the API's contract.
        // The buffer holds cuSPARSE's workspace, or the host result computed on the device.
        return unsafe { put(buffer_size, size.max(bytes_of_type(compute)).max(4)) };
    }
    if x.nnz == 0 {
        let n = bytes_of_type(compute);
        if h.device_scalars() {
            return memset(h.stream, result, 0, n);
        }
        // SAFETY: a host result of the compute type, the API's contract.
        unsafe { std::ptr::write_bytes(result as *mut u8, 0, n) };
        return Ok(());
    }
    if FLOATS.contains(&x.data_type) {
        // cuSPARSE 12.7's SpVV computes no conjugate product; doti does every one of these types.
        let t = match x.data_type {
            rocsparse_datatype_f32_r => "s",
            rocsparse_datatype_f64_r => "d",
            rocsparse_datatype_f32_c => "c",
            _ => "z",
        };
        let i = if x.idx_type == rocsparse_indextype_i32 { "i32" } else { "i64" };
        let conj = op == nv::cusparseOperation_t::CUSPARSE_OPERATION_CONJUGATE_TRANSPOSE;
        let (n, xv, xi, yv, base) = (x.nnz, x.val, x.idx, y.values, x.base);
        let bytes = bytes_of_type(compute);
        let shape = zlocm_kernels::Shape { grid: (1, 1, 1), block: (256, 1, 1), shared: 0 };
        let run = |r: *mut u8| {
            // SAFETY: the vectors hold their entries and every index, the API's contract; `r` one value.
            unsafe {
                h.launch_shape(&kernels::level1, &format!("doti_{t}_{i}"), shape, &args![n, xv, xi, yv, r, base, conj])
            }
        };
        if h.device_scalars() {
            return run(result.cast());
        }
        run(temp_buffer.cast())?;
        let v = download(h.stream, temp_buffer.cast::<u8>(), bytes)?;
        // SAFETY: a host result of the compute type, the API's contract.
        unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), result as *mut u8, bytes) };
        return Ok(());
    }
    nv!(cusparseSpVV(cu, op, xd.0, yd.0, result, ct, temp_buffer))
}
