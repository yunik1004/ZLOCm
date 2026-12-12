//! Tridiagonal and pentadiagonal solvers: gtsv, gtsv_no_pivot, gtsv_no_pivot_strided_batch,
//! gtsv_interleaved_batch and gpsv_interleaved_batch forward to cuSPARSE's gtsv2, gtsv2_nopivot,
//! gtsv2StridedBatch, gtsvInterleavedBatch and gpsvInterleavedBatch. cuSPARSE needs three rows or more, rocSPARSE
//! two: systems of two rows are solved by zlocm's kernel. cuSPARSE's interleaved batches are dense: a batch with a
//! larger stride is solved in a compact copy. cuSPARSE's buffers are allocated by each call.
#![allow(clippy::too_many_arguments)] // the C API's signatures and what they pass on

use crate::core::*;
use crate::descr::*;
use crate::kernels;
use crate::pivot::*;
use std::ffi::c_void;
use zlocm_kernels::args;
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    gtsv_buffer_size => [rocsparse_sgtsv_buffer_size, rocsparse_dgtsv_buffer_size, rocsparse_cgtsv_buffer_size,
        rocsparse_zgtsv_buffer_size],
    gtsv => [rocsparse_sgtsv, rocsparse_dgtsv, rocsparse_cgtsv, rocsparse_zgtsv],
    gtsv_no_pivot_buffer_size => [rocsparse_sgtsv_no_pivot_buffer_size, rocsparse_dgtsv_no_pivot_buffer_size,
        rocsparse_cgtsv_no_pivot_buffer_size, rocsparse_zgtsv_no_pivot_buffer_size],
    gtsv_no_pivot => [rocsparse_sgtsv_no_pivot, rocsparse_dgtsv_no_pivot, rocsparse_cgtsv_no_pivot,
        rocsparse_zgtsv_no_pivot],
    strided_buffer_size => [rocsparse_sgtsv_no_pivot_strided_batch_buffer_size,
        rocsparse_dgtsv_no_pivot_strided_batch_buffer_size, rocsparse_cgtsv_no_pivot_strided_batch_buffer_size,
        rocsparse_zgtsv_no_pivot_strided_batch_buffer_size],
    strided => [rocsparse_sgtsv_no_pivot_strided_batch, rocsparse_dgtsv_no_pivot_strided_batch,
        rocsparse_cgtsv_no_pivot_strided_batch, rocsparse_zgtsv_no_pivot_strided_batch],
    interleaved_buffer_size => [rocsparse_sgtsv_interleaved_batch_buffer_size,
        rocsparse_dgtsv_interleaved_batch_buffer_size, rocsparse_cgtsv_interleaved_batch_buffer_size,
        rocsparse_zgtsv_interleaved_batch_buffer_size],
    interleaved => [rocsparse_sgtsv_interleaved_batch, rocsparse_dgtsv_interleaved_batch,
        rocsparse_cgtsv_interleaved_batch, rocsparse_zgtsv_interleaved_batch],
    gpsv_buffer_size => [rocsparse_sgpsv_interleaved_batch_buffer_size,
        rocsparse_dgpsv_interleaved_batch_buffer_size, rocsparse_cgpsv_interleaved_batch_buffer_size,
        rocsparse_zgpsv_interleaved_batch_buffer_size],
    gpsv => [rocsparse_sgpsv_interleaved_batch, rocsparse_dgpsv_interleaved_batch,
        rocsparse_cgpsv_interleaved_batch, rocsparse_zgpsv_interleaved_batch],
);

fn put_size(buffer_size: *mut usize) -> Result {
    ptr!(buffer_size);
    // SAFETY: a host pointer, the API's contract.
    unsafe { buffer_size.write(SMALL_BUFFER) };
    Ok(())
}

/// Checks a gtsv's arguments: m > 1, ldb >= m, the arrays when there are right-hand sides.
unsafe fn gtsv_check<T>(
    handle: rocsparse_handle,
    m: i32,
    n: i32,
    dl: *const T,
    d: *const T,
    du: *const T,
    b: *const T,
    ldb: i32,
) -> Result<&'static mut Handle> {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    size!(m);
    ensure!(m > 1, INVALID_SIZE);
    size!(n);
    ensure!(ldb >= m.max(1), INVALID_SIZE);
    arr!(n, dl, d, du, b);
    Ok(h)
}

unsafe fn gtsv_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    dl: *const T,
    d: *const T,
    du: *const T,
    b: *const T,
    ldb: rocsparse_int,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { gtsv_check(handle, m, n, dl, d, du, b, ldb) }?;
    put_size(buffer_size)
}

unsafe fn gtsv_no_pivot_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    dl: *const T,
    d: *const T,
    du: *const T,
    b: *const T,
    ldb: rocsparse_int,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { gtsv_check(handle, m, n, dl, d, du, b, ldb) }?;
    put_size(buffer_size)
}

/// Solves the `n` columns of B with the m x m tridiagonal matrix (`pivot`: with partial pivoting).
unsafe fn gtsv_any<T: Scalar>(
    handle: rocsparse_handle,
    m: i32,
    n: i32,
    dl: *const T,
    d: *const T,
    du: *const T,
    b: *mut T,
    ldb: i32,
    temp_buffer: *mut c_void,
    pivot: bool,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { gtsv_check(handle, m, n, dl, d, du, b, ldb) }?;
    if n == 0 {
        return Ok(());
    }
    ptr!(temp_buffer);
    if m == 2 {
        let (nn, ld) = (n as i64, ldb as i64);
        // SAFETY: the diagonals hold 2 values; B `n` columns of `ldb`.
        return unsafe {
            h.launch(&kernels::prec, &format!("gtsv_m2_{}", T::T), nn as u64, &args![nn, dl, d, du, b, ld])
        };
    }
    let nh = h.nv()?;
    let mut size = 0usize;
    let s = &mut size;
    if pivot {
        tnv!(T, gtsv2_bufferSizeExt(nh, m, n, dl, d, du, b, ldb, s))?;
    } else {
        tnv!(T, gtsv2_nopivot_bufferSizeExt(nh, m, n, dl, d, du, b, ldb, s))?;
    }
    let buf = DevMem::new(h.stream, size.max(1))?;
    let bp = buf.as_ptr::<c_void>();
    if pivot {
        tnv!(T, gtsv2(nh, m, n, dl, d, du, b, ldb, bp))
    } else {
        tnv!(T, gtsv2_nopivot(nh, m, n, dl, d, du, b, ldb, bp))
    }
}

unsafe fn gtsv<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    dl: *const T,
    d: *const T,
    du: *const T,
    b: *mut T,
    ldb: rocsparse_int,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { gtsv_any(handle, m, n, dl, d, du, b, ldb, temp_buffer, true) }
}

unsafe fn gtsv_no_pivot<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    dl: *const T,
    d: *const T,
    du: *const T,
    b: *mut T,
    ldb: rocsparse_int,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { gtsv_any(handle, m, n, dl, d, du, b, ldb, temp_buffer, false) }
}

// --- strided batches: system k's element i at k * batch_stride + i ---

unsafe fn strided_check<T>(
    handle: rocsparse_handle,
    m: i32,
    dl: *const T,
    d: *const T,
    du: *const T,
    x: *const T,
    count: i32,
    stride: i32,
) -> Result<&'static mut Handle> {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    size!(m);
    ensure!(m > 1, INVALID_SIZE);
    ensure!(stride >= m, INVALID_SIZE);
    size!(count);
    arr!(count, dl, d, du, x);
    Ok(h)
}

unsafe fn strided_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    dl: *const T,
    d: *const T,
    du: *const T,
    x: *const T,
    count: rocsparse_int,
    stride: rocsparse_int,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { strided_check(handle, m, dl, d, du, x, count, stride) }?;
    put_size(buffer_size)
}

unsafe fn strided<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    dl: *const T,
    d: *const T,
    du: *const T,
    x: *mut T,
    count: rocsparse_int,
    stride: rocsparse_int,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { strided_check(handle, m, dl, d, du, x, count, stride) }?;
    if count == 0 {
        return Ok(());
    }
    ptr!(temp_buffer);
    if m == 2 {
        // SAFETY: the batch holds `count` systems of `stride`.
        return unsafe { m2_batch(h, count, dl, d, du, x, stride as i64, 1) };
    }
    let nh = h.nv()?;
    let mut size = 0usize;
    tnv!(T, gtsv2StridedBatch_bufferSizeExt(nh, m, dl, d, du, x, count, stride, &mut size))?;
    let buf = DevMem::new(h.stream, size.max(1))?;
    tnv!(T, gtsv2StridedBatch(nh, m, dl, d, du, x, count, stride, buf.as_ptr::<c_void>()))
}

/// Solves `count` systems of two rows, element i of system k at k * sb + i * si.
///
/// # Safety
/// The arrays hold the systems.
unsafe fn m2_batch<T: Scalar>(
    h: &Handle,
    count: i32,
    dl: *const T,
    d: *const T,
    du: *const T,
    x: *mut T,
    sb: i64,
    si: i64,
) -> Result {
    let c = count as i64;
    let name = format!("gtsv_m2_batch_{}", T::T);
    // SAFETY: the caller's.
    unsafe { h.launch(&kernels::prec, &name, c as u64, &args![c, dl, d, du, x, sb, si]) }
}

// --- interleaved batches: system k's element i at i * batch_stride + k ---

unsafe fn interleaved_check<T>(
    handle: rocsparse_handle,
    alg: rocsparse_gtsv_interleaved_alg,
    m: i32,
    dl: *const T,
    d: *const T,
    du: *const T,
    x: *const T,
    count: i32,
    stride: i32,
) -> Result<&'static mut Handle> {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ensure!(alg <= rocsparse_gtsv_interleaved_alg_::rocsparse_gtsv_interleaved_alg_qr, INVALID_VALUE);
    size!(m);
    ensure!(m > 1, INVALID_SIZE);
    size!(count);
    ensure!(stride >= count, INVALID_SIZE);
    arr!(count, dl, d, du, x);
    Ok(h)
}

/// cuSPARSE's algorithm of rocSPARSE's (the default: QR, as rocSPARSE's).
fn algo(alg: rocsparse_gtsv_interleaved_alg) -> i32 {
    use rocsparse_gtsv_interleaved_alg_::*;
    match alg {
        rocsparse_gtsv_interleaved_alg_thomas => 0,
        rocsparse_gtsv_interleaved_alg_lu => 1,
        _ => 2,
    }
}

unsafe fn interleaved_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    alg: rocsparse_gtsv_interleaved_alg,
    m: rocsparse_int,
    dl: *const T,
    d: *const T,
    du: *const T,
    x: *const T,
    count: rocsparse_int,
    stride: rocsparse_int,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { interleaved_check(handle, alg, m, dl, d, du, x, count, stride) }?;
    put_size(buffer_size)
}

/// Compact copies of interleaved arrays (stride `count`), or the arrays themselves when already compact; `back`
/// copies the compact arrays' values to the strided ones.
struct Compact<T> {
    mem: Vec<DevMem>,
    ptrs: Vec<*mut T>,
}

impl<T: Scalar> Compact<T> {
    fn new(h: &Handle, arrays: &[*mut T], m: i32, count: i32, stride: i32) -> Result<Self> {
        let mut c = Self { mem: vec![], ptrs: vec![] };
        for &a in arrays {
            if stride == count {
                c.ptrs.push(a);
                continue;
            }
            let mem = DevMem::new(h.stream, m as usize * count as usize * size_of::<T>())?;
            strided_copy(h, m as i64, count as i64, a, stride as i64, mem.as_ptr(), count as i64)?;
            c.ptrs.push(mem.as_ptr());
            c.mem.push(mem);
        }
        Ok(c)
    }

    /// Copies compact array `k` back to `dst`.
    fn back(&self, h: &Handle, k: usize, dst: *mut T, m: i32, count: i32, stride: i32) -> Result {
        if stride == count {
            return Ok(());
        }
        strided_copy(h, m as i64, count as i64, self.ptrs[k], count as i64, dst, stride as i64)
    }
}

unsafe fn interleaved<T: Scalar>(
    handle: rocsparse_handle,
    alg: rocsparse_gtsv_interleaved_alg,
    m: rocsparse_int,
    dl: *mut T,
    d: *mut T,
    du: *mut T,
    x: *mut T,
    count: rocsparse_int,
    stride: rocsparse_int,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { interleaved_check(handle, alg, m, dl, d, du, x, count, stride) }?;
    if count == 0 {
        return Ok(());
    }
    ptr!(temp_buffer);
    if m == 2 {
        // SAFETY: the batch holds `count` systems interleaved with `stride`.
        return unsafe { m2_batch(h, count, dl, d, du, x, 1, stride as i64) };
    }
    let c = Compact::new(h, &[dl, d, du, x], m, count, stride)?;
    let (cl, cd, cu, cx) = (c.ptrs[0], c.ptrs[1], c.ptrs[2], c.ptrs[3]);
    let nh = h.nv()?;
    let a = algo(alg);
    let mut size = 0usize;
    tnv!(T, gtsvInterleavedBatch_bufferSizeExt(nh, a, m, cl, cd, cu, cx, count, &mut size))?;
    let buf = DevMem::new(h.stream, size.max(1))?;
    tnv!(T, gtsvInterleavedBatch(nh, a, m, cl, cd, cu, cx, count, buf.as_ptr::<c_void>()))?;
    c.back(h, 3, x, m, count, stride)
}

unsafe fn gpsv_check<T>(
    handle: rocsparse_handle,
    alg: rocsparse_gpsv_interleaved_alg,
    m: i32,
    arrays: [*const T; 6],
    count: i32,
    stride: i32,
) -> Result<&'static mut Handle> {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ensure!(alg <= rocsparse_gpsv_interleaved_alg_::rocsparse_gpsv_interleaved_alg_qr, INVALID_VALUE);
    size!(m);
    ensure!(m >= 3, INVALID_SIZE);
    for a in arrays {
        arr!(count, a);
    }
    size!(count, stride);
    ensure!(stride >= count, INVALID_SIZE);
    Ok(h)
}

unsafe fn gpsv_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    alg: rocsparse_gpsv_interleaved_alg,
    m: rocsparse_int,
    ds: *const T,
    dl: *const T,
    d: *const T,
    du: *const T,
    dw: *const T,
    x: *const T,
    count: rocsparse_int,
    stride: rocsparse_int,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { gpsv_check(handle, alg, m, [ds, dl, d, du, dw, x], count, stride) }?;
    put_size(buffer_size)
}

/// Pentadiagonal systems interleaved as gtsv_interleaved_batch's: ds and dw the second sub- and superdiagonals.
unsafe fn gpsv<T: Scalar>(
    handle: rocsparse_handle,
    alg: rocsparse_gpsv_interleaved_alg,
    m: rocsparse_int,
    ds: *mut T,
    dl: *mut T,
    d: *mut T,
    du: *mut T,
    dw: *mut T,
    x: *mut T,
    count: rocsparse_int,
    stride: rocsparse_int,
    temp_buffer: *mut c_void,
) -> Result {
    let arrays = [ds, dl, d, du, dw, x];
    // SAFETY: the API's contract.
    let h = unsafe { gpsv_check(handle, alg, m, arrays.map(|p| p.cast_const()), count, stride) }?;
    if count == 0 {
        return Ok(());
    }
    ptr!(temp_buffer);
    let c = Compact::new(h, &arrays, m, count, stride)?;
    let p = &c.ptrs;
    let nh = h.nv()?;
    let mut size = 0usize;
    tnv!(T, gpsvInterleavedBatch_bufferSizeExt(nh, 0, m, p[0], p[1], p[2], p[3], p[4], p[5], count, &mut size))?;
    let buf = DevMem::new(h.stream, size.max(1))?;
    let bp = buf.as_ptr::<c_void>();
    tnv!(T, gpsvInterleavedBatch(nh, 0, m, p[0], p[1], p[2], p[3], p[4], p[5], count, bp))?;
    c.back(h, 5, x, m, count, stride)
}
