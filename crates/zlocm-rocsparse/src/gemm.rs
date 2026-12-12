//! Sparse sums and products of CSR and BSR matrices (rocSPARSE's "extra" functions), on `product`'s kernels:
//! `csrgeam` (C = alpha * A + beta * B), `csrgemm` (C = alpha * A * B + beta * D, alpha or beta null leaving its
//! term out), their BSR forms, and the stages of each (C's row offsets and count, its columns, its values).

use crate::core::*;
use crate::descr::*;
use crate::product::{self, Ix, Src, Terms};
use std::ffi::c_void;
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    csrgeam_nnz => [rocsparse_csrgeam_nnz],
    csrgeam => [rocsparse_scsrgeam, rocsparse_dcsrgeam, rocsparse_ccsrgeam, rocsparse_zcsrgeam],
    csrgemm_buffer_size => [rocsparse_scsrgemm_buffer_size, rocsparse_dcsrgemm_buffer_size,
        rocsparse_ccsrgemm_buffer_size, rocsparse_zcsrgemm_buffer_size],
    csrgemm_nnz => [rocsparse_csrgemm_nnz],
    csrgemm => [rocsparse_scsrgemm, rocsparse_dcsrgemm, rocsparse_ccsrgemm, rocsparse_zcsrgemm],
    csrgemm_symbolic => [rocsparse_csrgemm_symbolic],
    csrgemm_numeric => [rocsparse_scsrgemm_numeric, rocsparse_dcsrgemm_numeric, rocsparse_ccsrgemm_numeric,
        rocsparse_zcsrgemm_numeric],
    bsrgeam_nnzb => [rocsparse_bsrgeam_nnzb],
    bsrgeam => [rocsparse_sbsrgeam, rocsparse_dbsrgeam, rocsparse_cbsrgeam, rocsparse_zbsrgeam],
    bsrgemm_buffer_size => [rocsparse_sbsrgemm_buffer_size, rocsparse_dbsrgemm_buffer_size,
        rocsparse_cbsrgemm_buffer_size, rocsparse_zbsrgemm_buffer_size],
    bsrgemm_nnzb => [rocsparse_bsrgemm_nnzb],
    bsrgemm => [rocsparse_sbsrgemm, rocsparse_dbsrgemm, rocsparse_cbsrgemm, rocsparse_zbsrgemm],
);

/// The buffer size the product functions ask for (they allocate their workspaces themselves).
const BUFFER: usize = 256;

/// What `*_buffer_size` decided for a product, kept in its info (rocSPARSE's `csrgemm_info`): whether it multiplies
/// (alpha given, and A and B not empty) and adds (beta given, and D not empty).
#[derive(Clone, Copy, Debug)]
pub struct GemmFlags {
    pub mul: bool,
    pub add: bool,
}

pub const GEMM_KEY: &str = "csrgemm";

/// A matrix argument: its descriptor, number of entries (blocks for BSR), values, offsets and indices.
#[derive(Clone, Copy)]
struct Mat {
    descr: rocsparse_mat_descr,
    nnz: rocsparse_int,
    val: *const c_void,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
}

impl Mat {
    fn new<T>(descr: rocsparse_mat_descr, nnz: i32, val: *const T, ptr: *const i32, ind: *const i32) -> Self {
        Self { descr, nnz, val: val.cast(), ptr, ind }
    }

    /// Its descriptor, `INVALID_POINTER` when null.
    fn d(&self) -> Result<&MatDescr> {
        // SAFETY: a descriptor, the API's contract.
        unsafe { MatDescr::get(self.descr) }
    }

    /// Checks its arrays for `rows` rows: offsets always, indices (and values when `values`) when not empty.
    fn arrays(&self, rows: i32, values: bool) -> Result {
        size!(self.nnz);
        if rows >= 0 {
            ptr!(self.ptr);
        }
        if self.nnz > 0 {
            ptr!(self.ind);
            if values {
                ptr!(self.val);
            }
        }
        Ok(())
    }

    /// The general matrix it is, `NOT_IMPLEMENTED` for other types.
    fn general(&self) -> Result {
        ensure!(self.d()?.mtype == rocsparse_matrix_type_::rocsparse_matrix_type_general, NOT_IMPLEMENTED);
        Ok(())
    }

    fn src(&self) -> Result<Src> {
        Ok(Src::new(self.ptr, self.ind, self.val, self.d()?.base))
    }
}

/// Writes a count the API returns through `dst` (device memory in device pointer mode).
fn put_count(h: &Handle, dst: *mut rocsparse_int, v: i64) -> Result {
    ptr!(dst);
    ensure!(v <= i32::MAX as i64, INVALID_SIZE);
    if h.device_scalars() {
        upload(h.stream, dst, &[v as i32])
    } else {
        // SAFETY: a host pointer in host pointer mode, the API's contract.
        unsafe { dst.write(v as i32) };
        Ok(())
    }
}

/// Fills C's `m + 1` row offsets with its base (an empty C).
fn empty_offsets(h: &Handle, m: i32, cp: *mut i32, base: u32) -> Result {
    if cp.is_null() {
        return Ok(());
    }
    upload(h.stream, cp, &vec![base as i32; m as usize + 1])
}

// --- csrgeam / bsrgeam ---

/// The structure stage of a sum: C's row offsets and count.
#[allow(clippy::too_many_arguments)]
unsafe fn geam_nnz_common(
    handle: rocsparse_handle,
    m: i32,
    n: i32,
    a: Mat,
    b: Mat,
    descr_c: rocsparse_mat_descr,
    cp: *mut i32,
    nnz_c: *mut i32,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    size!(m, n);
    let (_, _) = (a.d()?, b.d()?);
    // SAFETY: a descriptor, the API's contract.
    let dc = unsafe { MatDescr::get(descr_c) }?;
    size!(a.nnz, b.nnz);
    ptr!(nnz_c);
    if m == 0 || n == 0 || (a.nnz == 0 && b.nnz == 0) {
        put_count(h, nnz_c, 0)?;
        if a.nnz == 0 && b.nnz == 0 {
            empty_offsets(h, m, cp, dc.base)?;
        }
        return Ok(());
    }
    a.arrays(m, false)?;
    b.arrays(m, false)?;
    ptr!(cp);
    a.general()?;
    b.general()?;
    let t = Terms { a: Src::NONE, b: Src::NONE, d1: a.src()?, d2: b.src()? };
    let counts = product::row_counts(h, Ix::II, m as i64, &t)?;
    let nnz = product::write_offsets(h, Ix::II, &counts, cp.cast(), dc.base)?;
    put_count(h, nnz_c, nnz)
}

/// The numeric stage of a sum, C's columns included.
#[allow(clippy::too_many_arguments)]
unsafe fn geam_common<T: Scalar>(
    handle: rocsparse_handle,
    mb: i32,
    nb: i32,
    bd: i32,
    dircol: bool,
    alpha: *const T,
    a: Mat,
    beta: *const T,
    b: Mat,
    descr_c: rocsparse_mat_descr,
    val_c: *mut T,
    cp: *const i32,
    ci: *mut i32,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    size!(mb, nb);
    ptr!(alpha, beta);
    let (_, _) = (a.d()?, b.d()?);
    // SAFETY: a descriptor, the API's contract.
    let dc = unsafe { MatDescr::get(descr_c) }?;
    size!(a.nnz, b.nnz);
    if mb == 0 || nb == 0 || (a.nnz == 0 && b.nnz == 0) {
        return Ok(());
    }
    a.arrays(mb, true)?;
    b.arrays(mb, true)?;
    ptr!(cp, ci, val_c);
    a.general()?;
    b.general()?;
    let t = Terms { a: Src::NONE, b: Src::NONE, d1: a.src()?, d2: b.src()? };
    product::write_cols(h, Ix::II, mb as i64, &t, cp.cast(), ci.cast(), dc.base)?;
    let scal = [product::none(), h.scal(alpha)?, h.scal(beta)?];
    product::write_values(h, Ix::II, mb as i64, bd as i64, dircol, &t, scal, cp.cast(), ci.cast(), dc.base, val_c)
}

#[allow(clippy::too_many_arguments)]
unsafe fn csrgeam_nnz(
    handle: rocsparse_handle,
    m: i32,
    n: i32,
    descr_a: rocsparse_mat_descr,
    nnz_a: i32,
    ptr_a: *const i32,
    ind_a: *const i32,
    descr_b: rocsparse_mat_descr,
    nnz_b: i32,
    ptr_b: *const i32,
    ind_b: *const i32,
    descr_c: rocsparse_mat_descr,
    ptr_c: *mut i32,
    nnz_c: *mut i32,
) -> Result {
    let nul = std::ptr::null::<f32>();
    let (a, b) = (Mat::new(descr_a, nnz_a, nul, ptr_a, ind_a), Mat::new(descr_b, nnz_b, nul, ptr_b, ind_b));
    // SAFETY: the API's contract.
    unsafe { geam_nnz_common(handle, m, n, a, b, descr_c, ptr_c, nnz_c) }
}

#[allow(clippy::too_many_arguments)]
unsafe fn csrgeam<T: Scalar>(
    handle: rocsparse_handle,
    m: i32,
    n: i32,
    alpha: *const T,
    descr_a: rocsparse_mat_descr,
    nnz_a: i32,
    val_a: *const T,
    ptr_a: *const i32,
    ind_a: *const i32,
    beta: *const T,
    descr_b: rocsparse_mat_descr,
    nnz_b: i32,
    val_b: *const T,
    ptr_b: *const i32,
    ind_b: *const i32,
    descr_c: rocsparse_mat_descr,
    val_c: *mut T,
    ptr_c: *const i32,
    ind_c: *mut i32,
) -> Result {
    let (a, b) = (Mat::new(descr_a, nnz_a, val_a, ptr_a, ind_a), Mat::new(descr_b, nnz_b, val_b, ptr_b, ind_b));
    // SAFETY: the API's contract.
    unsafe { geam_common(handle, m, n, 1, false, alpha, a, beta, b, descr_c, val_c, ptr_c, ind_c) }
}

/// Checks a BSR direction and block dimension.
fn bsr_dims(dir: rocsparse_direction, block_dim: i32) -> Result<bool> {
    ensure!(dir <= rocsparse_direction_::rocsparse_direction_column, INVALID_VALUE);
    ensure!(block_dim > 0, INVALID_SIZE);
    Ok(dir == rocsparse_direction_::rocsparse_direction_column)
}

#[allow(clippy::too_many_arguments)]
unsafe fn bsrgeam_nnzb(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    mb: i32,
    nb: i32,
    block_dim: i32,
    descr_a: rocsparse_mat_descr,
    nnzb_a: i32,
    ptr_a: *const i32,
    ind_a: *const i32,
    descr_b: rocsparse_mat_descr,
    nnzb_b: i32,
    ptr_b: *const i32,
    ind_b: *const i32,
    descr_c: rocsparse_mat_descr,
    ptr_c: *mut i32,
    nnzb_c: *mut i32,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    bsr_dims(dir, block_dim)?;
    let nul = std::ptr::null::<f32>();
    let (a, b) = (Mat::new(descr_a, nnzb_a, nul, ptr_a, ind_a), Mat::new(descr_b, nnzb_b, nul, ptr_b, ind_b));
    // SAFETY: the API's contract.
    unsafe { geam_nnz_common(handle, mb, nb, a, b, descr_c, ptr_c, nnzb_c) }
}

#[allow(clippy::too_many_arguments)]
unsafe fn bsrgeam<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    mb: i32,
    nb: i32,
    block_dim: i32,
    alpha: *const T,
    descr_a: rocsparse_mat_descr,
    nnzb_a: i32,
    val_a: *const T,
    ptr_a: *const i32,
    ind_a: *const i32,
    beta: *const T,
    descr_b: rocsparse_mat_descr,
    nnzb_b: i32,
    val_b: *const T,
    ptr_b: *const i32,
    ind_b: *const i32,
    descr_c: rocsparse_mat_descr,
    val_c: *mut T,
    ptr_c: *const i32,
    ind_c: *mut i32,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    let dircol = bsr_dims(dir, block_dim)?;
    let (a, b) = (Mat::new(descr_a, nnzb_a, val_a, ptr_a, ind_a), Mat::new(descr_b, nnzb_b, val_b, ptr_b, ind_b));
    // SAFETY: the API's contract.
    unsafe { geam_common(handle, mb, nb, block_dim, dircol, alpha, a, beta, b, descr_c, val_c, ptr_c, ind_c) }
}

// --- csrgemm / bsrgemm ---

/// Checks a product's operations: valid, and none (rocSPARSE multiplies untransposed matrices only).
fn ops(trans_a: u32, trans_b: u32) -> Result {
    use rocsparse_operation_::*;
    let valid = |t: u32| (rocsparse_operation_none..=rocsparse_operation_conjugate_transpose).contains(&t);
    ensure!(valid(trans_a) && valid(trans_b), INVALID_VALUE);
    Ok(())
}

fn untransposed(trans_a: u32, trans_b: u32) -> Result {
    use rocsparse_operation_::*;
    ensure!(trans_a == rocsparse_operation_none && trans_b == rocsparse_operation_none, NOT_IMPLEMENTED);
    Ok(())
}

/// The flags a product's info holds; `INVALID_POINTER` when no buffer size was asked with it.
unsafe fn gemm_flags(info: rocsparse_mat_info) -> Result<GemmFlags> {
    // SAFETY: the API's contract.
    let info = unsafe { MatInfo::get(info) }?;
    info.slot::<GemmFlags>(GEMM_KEY).map(|f| *f).ok_or(INVALID_POINTER)
}

/// The checks of a product's matrices for what `f` says it does: A and B multiplied, D added.
fn gemm_checks(f: GemmFlags, m: i32, k: i32, a: &Mat, b: &Mat, d: &Mat, values: bool) -> Result {
    if f.mul {
        a.d()?;
        b.d()?;
        a.arrays(m, values)?;
        b.arrays(k, values)?;
        a.general()?;
        b.general()?;
    }
    if f.add {
        d.d()?;
        d.arrays(m, values)?;
        d.general()?;
    }
    Ok(())
}

/// The terms of a product with flags `f`.
fn gemm_terms(f: GemmFlags, a: &Mat, b: &Mat, d: &Mat) -> Result<Terms> {
    Ok(Terms {
        a: if f.mul { a.src()? } else { Src::NONE },
        b: if f.mul { b.src()? } else { Src::NONE },
        d1: if f.add { d.src()? } else { Src::NONE },
        d2: Src::NONE,
    })
}

/// The buffer size stage: decides the product's flags and keeps them in `info_c`.
#[allow(clippy::too_many_arguments)]
unsafe fn gemm_buffer_common(
    handle: rocsparse_handle,
    trans_a: u32,
    trans_b: u32,
    m: i32,
    n: i32,
    k: i32,
    alpha_null: bool,
    beta_null: bool,
    a: Mat,
    b: Mat,
    d: Mat,
    info_c: rocsparse_mat_info,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    // SAFETY: the API's contract.
    let info = unsafe { MatInfo::get(info_c) }?;
    let f = GemmFlags { mul: !alpha_null && k != 0 && a.nnz != 0 && b.nnz != 0, add: !beta_null && d.nnz != 0 };
    info.set(GEMM_KEY, f);
    ops(trans_a, trans_b)?;
    size!(m, n, k);
    ptr!(buffer_size);
    if !f.mul && !f.add {
        ensure!(!(alpha_null && beta_null), INVALID_POINTER);
        // SAFETY: checked above.
        unsafe { buffer_size.write(0) };
        return Ok(());
    }
    gemm_checks(f, m, k, &a, &b, &d, false)?;
    untransposed(trans_a, trans_b)?;
    // SAFETY: checked above.
    unsafe { buffer_size.write(BUFFER) };
    Ok(())
}

/// The structure stage: C's row offsets and count.
#[allow(clippy::too_many_arguments)]
unsafe fn gemm_nnz_common(
    handle: rocsparse_handle,
    trans_a: u32,
    trans_b: u32,
    m: i32,
    n: i32,
    k: i32,
    a: Mat,
    b: Mat,
    d: Mat,
    descr_c: rocsparse_mat_descr,
    cp: *mut i32,
    nnz_c: *mut i32,
    info_c: rocsparse_mat_info,
    temp: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ptr!(info_c);
    // SAFETY: the API's contract.
    let f = unsafe { gemm_flags(info_c) }?;
    ops(trans_a, trans_b)?;
    size!(m, n, k);
    // SAFETY: a descriptor, the API's contract.
    let dc = unsafe { MatDescr::get(descr_c) }?;
    ptr!(nnz_c);
    if m >= 0 {
        ptr!(cp);
    }
    if !f.mul && !f.add {
        empty_offsets(h, m, cp, dc.base)?;
        return put_count(h, nnz_c, 0);
    }
    gemm_checks(f, m, k, &a, &b, &d, false)?;
    untransposed(trans_a, trans_b)?;
    ptr!(temp);
    if m == 0 || n == 0 {
        empty_offsets(h, m, cp, dc.base)?;
        return put_count(h, nnz_c, 0);
    }
    let t = gemm_terms(f, &a, &b, &d)?;
    let counts = product::row_counts(h, Ix::II, m as i64, &t)?;
    let nnz = product::write_offsets(h, Ix::II, &counts, cp.cast(), dc.base)?;
    put_count(h, nnz_c, nnz)
}

/// The column and value stages: C's columns when `cols`, its values when `val_c` is given.
#[allow(clippy::too_many_arguments)]
unsafe fn gemm_fill<T: Scalar>(
    handle: rocsparse_handle,
    trans_a: u32,
    trans_b: u32,
    m: i32,
    n: i32,
    k: i32,
    bd: i32,
    dircol: bool,
    alpha: *const T,
    a: Mat,
    b: Mat,
    beta: *const T,
    d: Mat,
    descr_c: rocsparse_mat_descr,
    cols: bool,
    val_c: *mut T,
    cp: *const i32,
    ci: *mut i32,
    info_c: rocsparse_mat_info,
    temp: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ptr!(info_c);
    // SAFETY: the API's contract.
    let f = unsafe { gemm_flags(info_c) }?;
    ops(trans_a, trans_b)?;
    size!(m, n, k);
    // SAFETY: a descriptor, the API's contract.
    let dc = unsafe { MatDescr::get(descr_c) }?;
    if !f.mul && !f.add {
        return Ok(());
    }
    let values = !val_c.is_null() || !cols;
    if f.mul && !val_c.is_null() {
        ptr!(alpha);
    }
    if f.add && !val_c.is_null() {
        ptr!(beta);
    }
    gemm_checks(f, m, k, &a, &b, &d, values)?;
    untransposed(trans_a, trans_b)?;
    ptr!(temp);
    if m == 0 || n == 0 {
        return Ok(());
    }
    ptr!(cp, ci);
    let t = gemm_terms(f, &a, &b, &d)?;
    if cols {
        product::write_cols(h, Ix::II, m as i64, &t, cp.cast(), ci.cast(), dc.base)?;
    }
    if val_c.is_null() {
        return Ok(());
    }
    let alpha = if f.mul { h.scal(alpha)? } else { product::none() };
    let beta = if f.add { h.scal(beta)? } else { product::none() };
    let scal = [alpha, beta, product::none()];
    product::write_values(h, Ix::II, m as i64, bd as i64, dircol, &t, scal, cp.cast(), ci.cast(), dc.base, val_c)
}

#[allow(clippy::too_many_arguments)]
unsafe fn csrgemm_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    trans_a: u32,
    trans_b: u32,
    m: i32,
    n: i32,
    k: i32,
    alpha: *const T,
    descr_a: rocsparse_mat_descr,
    nnz_a: i32,
    ptr_a: *const i32,
    ind_a: *const i32,
    descr_b: rocsparse_mat_descr,
    nnz_b: i32,
    ptr_b: *const i32,
    ind_b: *const i32,
    beta: *const T,
    descr_d: rocsparse_mat_descr,
    nnz_d: i32,
    ptr_d: *const i32,
    ind_d: *const i32,
    info_c: rocsparse_mat_info,
    buffer_size: *mut usize,
) -> Result {
    let nul = std::ptr::null::<T>();
    let a = Mat::new(descr_a, nnz_a, nul, ptr_a, ind_a);
    let b = Mat::new(descr_b, nnz_b, nul, ptr_b, ind_b);
    let d = Mat::new(descr_d, nnz_d, nul, ptr_d, ind_d);
    // SAFETY: the API's contract.
    unsafe {
        gemm_buffer_common(
            handle,
            trans_a,
            trans_b,
            m,
            n,
            k,
            alpha.is_null(),
            beta.is_null(),
            a,
            b,
            d,
            info_c,
            buffer_size,
        )
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn csrgemm_nnz(
    handle: rocsparse_handle,
    trans_a: u32,
    trans_b: u32,
    m: i32,
    n: i32,
    k: i32,
    descr_a: rocsparse_mat_descr,
    nnz_a: i32,
    ptr_a: *const i32,
    ind_a: *const i32,
    descr_b: rocsparse_mat_descr,
    nnz_b: i32,
    ptr_b: *const i32,
    ind_b: *const i32,
    descr_d: rocsparse_mat_descr,
    nnz_d: i32,
    ptr_d: *const i32,
    ind_d: *const i32,
    descr_c: rocsparse_mat_descr,
    ptr_c: *mut i32,
    nnz_c: *mut i32,
    info_c: rocsparse_mat_info,
    temp: *mut c_void,
) -> Result {
    let nul = std::ptr::null::<f32>();
    let a = Mat::new(descr_a, nnz_a, nul, ptr_a, ind_a);
    let b = Mat::new(descr_b, nnz_b, nul, ptr_b, ind_b);
    let d = Mat::new(descr_d, nnz_d, nul, ptr_d, ind_d);
    // SAFETY: the API's contract.
    unsafe { gemm_nnz_common(handle, trans_a, trans_b, m, n, k, a, b, d, descr_c, ptr_c, nnz_c, info_c, temp) }
}

#[allow(clippy::too_many_arguments)]
unsafe fn csrgemm<T: Scalar>(
    handle: rocsparse_handle,
    trans_a: u32,
    trans_b: u32,
    m: i32,
    n: i32,
    k: i32,
    alpha: *const T,
    descr_a: rocsparse_mat_descr,
    nnz_a: i32,
    val_a: *const T,
    ptr_a: *const i32,
    ind_a: *const i32,
    descr_b: rocsparse_mat_descr,
    nnz_b: i32,
    val_b: *const T,
    ptr_b: *const i32,
    ind_b: *const i32,
    beta: *const T,
    descr_d: rocsparse_mat_descr,
    nnz_d: i32,
    val_d: *const T,
    ptr_d: *const i32,
    ind_d: *const i32,
    descr_c: rocsparse_mat_descr,
    val_c: *mut T,
    ptr_c: *const i32,
    ind_c: *mut i32,
    info_c: rocsparse_mat_info,
    temp: *mut c_void,
) -> Result {
    let a = Mat::new(descr_a, nnz_a, val_a, ptr_a, ind_a);
    let b = Mat::new(descr_b, nnz_b, val_b, ptr_b, ind_b);
    let d = Mat::new(descr_d, nnz_d, val_d, ptr_d, ind_d);
    ptr!(val_c);
    // SAFETY: the API's contract.
    unsafe {
        gemm_fill(
            handle, trans_a, trans_b, m, n, k, 1, false, alpha, a, b, beta, d, descr_c, true, val_c, ptr_c, ind_c,
            info_c, temp,
        )
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn csrgemm_symbolic(
    handle: rocsparse_handle,
    trans_a: u32,
    trans_b: u32,
    m: i32,
    n: i32,
    k: i32,
    descr_a: rocsparse_mat_descr,
    nnz_a: i32,
    ptr_a: *const i32,
    ind_a: *const i32,
    descr_b: rocsparse_mat_descr,
    nnz_b: i32,
    ptr_b: *const i32,
    ind_b: *const i32,
    descr_d: rocsparse_mat_descr,
    nnz_d: i32,
    ptr_d: *const i32,
    ind_d: *const i32,
    descr_c: rocsparse_mat_descr,
    nnz_c: i32,
    ptr_c: *const i32,
    ind_c: *mut i32,
    info_c: rocsparse_mat_info,
    temp: *mut c_void,
) -> Result {
    size!(nnz_c);
    let nul = std::ptr::null::<f32>();
    let a = Mat::new(descr_a, nnz_a, nul, ptr_a, ind_a);
    let b = Mat::new(descr_b, nnz_b, nul, ptr_b, ind_b);
    let d = Mat::new(descr_d, nnz_d, nul, ptr_d, ind_d);
    let (one, nulm) = (std::ptr::null::<f32>(), std::ptr::null_mut::<f32>());
    // SAFETY: the API's contract; no values are read or written.
    unsafe {
        gemm_fill(
            handle, trans_a, trans_b, m, n, k, 1, false, one, a, b, one, d, descr_c, true, nulm, ptr_c, ind_c, info_c,
            temp,
        )
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn csrgemm_numeric<T: Scalar>(
    handle: rocsparse_handle,
    trans_a: u32,
    trans_b: u32,
    m: i32,
    n: i32,
    k: i32,
    alpha: *const T,
    descr_a: rocsparse_mat_descr,
    nnz_a: i32,
    val_a: *const T,
    ptr_a: *const i32,
    ind_a: *const i32,
    descr_b: rocsparse_mat_descr,
    nnz_b: i32,
    val_b: *const T,
    ptr_b: *const i32,
    ind_b: *const i32,
    beta: *const T,
    descr_d: rocsparse_mat_descr,
    nnz_d: i32,
    val_d: *const T,
    ptr_d: *const i32,
    ind_d: *const i32,
    descr_c: rocsparse_mat_descr,
    nnz_c: i32,
    val_c: *mut T,
    ptr_c: *const i32,
    ind_c: *const i32,
    info_c: rocsparse_mat_info,
    temp: *mut c_void,
) -> Result {
    size!(nnz_c);
    let a = Mat::new(descr_a, nnz_a, val_a, ptr_a, ind_a);
    let b = Mat::new(descr_b, nnz_b, val_b, ptr_b, ind_b);
    let d = Mat::new(descr_d, nnz_d, val_d, ptr_d, ind_d);
    if nnz_c > 0 {
        ptr!(val_c);
    }
    // SAFETY: the API's contract; C's columns are only read.
    unsafe {
        gemm_fill(
            handle,
            trans_a,
            trans_b,
            m,
            n,
            k,
            1,
            false,
            alpha,
            a,
            b,
            beta,
            d,
            descr_c,
            false,
            val_c,
            ptr_c,
            ind_c as *mut i32,
            info_c,
            temp,
        )
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn bsrgemm_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    trans_a: u32,
    trans_b: u32,
    mb: i32,
    nb: i32,
    kb: i32,
    block_dim: i32,
    alpha: *const T,
    descr_a: rocsparse_mat_descr,
    nnzb_a: i32,
    ptr_a: *const i32,
    ind_a: *const i32,
    descr_b: rocsparse_mat_descr,
    nnzb_b: i32,
    ptr_b: *const i32,
    ind_b: *const i32,
    beta: *const T,
    descr_d: rocsparse_mat_descr,
    nnzb_d: i32,
    ptr_d: *const i32,
    ind_d: *const i32,
    info_c: rocsparse_mat_info,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    ptr!(info_c);
    bsr_dims(dir, block_dim)?;
    // SAFETY: the API's contract.
    unsafe {
        csrgemm_buffer_size(
            handle,
            trans_a,
            trans_b,
            mb,
            nb,
            kb,
            alpha,
            descr_a,
            nnzb_a,
            ptr_a,
            ind_a,
            descr_b,
            nnzb_b,
            ptr_b,
            ind_b,
            beta,
            descr_d,
            nnzb_d,
            ptr_d,
            ind_d,
            info_c,
            buffer_size,
        )
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn bsrgemm_nnzb(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    trans_a: u32,
    trans_b: u32,
    mb: i32,
    nb: i32,
    kb: i32,
    block_dim: i32,
    descr_a: rocsparse_mat_descr,
    nnzb_a: i32,
    ptr_a: *const i32,
    ind_a: *const i32,
    descr_b: rocsparse_mat_descr,
    nnzb_b: i32,
    ptr_b: *const i32,
    ind_b: *const i32,
    descr_d: rocsparse_mat_descr,
    nnzb_d: i32,
    ptr_d: *const i32,
    ind_d: *const i32,
    descr_c: rocsparse_mat_descr,
    ptr_c: *mut i32,
    nnzb_c: *mut i32,
    info_c: rocsparse_mat_info,
    temp: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    ptr!(info_c);
    bsr_dims(dir, block_dim)?;
    // SAFETY: the API's contract.
    unsafe {
        csrgemm_nnz(
            handle, trans_a, trans_b, mb, nb, kb, descr_a, nnzb_a, ptr_a, ind_a, descr_b, nnzb_b, ptr_b, ind_b,
            descr_d, nnzb_d, ptr_d, ind_d, descr_c, ptr_c, nnzb_c, info_c, temp,
        )
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn bsrgemm<T: Scalar>(
    handle: rocsparse_handle,
    dir: rocsparse_direction,
    trans_a: u32,
    trans_b: u32,
    mb: i32,
    nb: i32,
    kb: i32,
    block_dim: i32,
    alpha: *const T,
    descr_a: rocsparse_mat_descr,
    nnzb_a: i32,
    val_a: *const T,
    ptr_a: *const i32,
    ind_a: *const i32,
    descr_b: rocsparse_mat_descr,
    nnzb_b: i32,
    val_b: *const T,
    ptr_b: *const i32,
    ind_b: *const i32,
    beta: *const T,
    descr_d: rocsparse_mat_descr,
    nnzb_d: i32,
    val_d: *const T,
    ptr_d: *const i32,
    ind_d: *const i32,
    descr_c: rocsparse_mat_descr,
    val_c: *mut T,
    ptr_c: *const i32,
    ind_c: *mut i32,
    info_c: rocsparse_mat_info,
    temp: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    ptr!(info_c);
    let dircol = bsr_dims(dir, block_dim)?;
    let a = Mat::new(descr_a, nnzb_a, val_a, ptr_a, ind_a);
    let b = Mat::new(descr_b, nnzb_b, val_b, ptr_b, ind_b);
    let d = Mat::new(descr_d, nnzb_d, val_d, ptr_d, ind_d);
    ptr!(val_c);
    // SAFETY: the API's contract.
    unsafe {
        gemm_fill(
            handle, trans_a, trans_b, mb, nb, kb, block_dim, dircol, alpha, a, b, beta, d, descr_c, true, val_c, ptr_c,
            ind_c, info_c, temp,
        )
    }
}
