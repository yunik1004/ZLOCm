//! csritilu0: the incomplete LU factorization by fixed-point iterations (Chow and Patel), on zlocm's kernels.
//! Everything lives in the caller's buffer, as rocSPARSE keeps it there: a header (the options and iterations),
//! each row's diagonal index, the convergence history, the norms and the previous iterate. Each sweep computes
//! every entry from the previous iterate (rocSPARSE's algorithms differ in how they order the updates; all
//! converge to the same factors). The correction and residual norms are relative to the matrix's largest entry.
#![allow(clippy::too_many_arguments)] // the C API's signatures and what they pass on

use crate::core::*;
use crate::descr::*;
use crate::kernels;
use crate::pivot::*;
use std::ffi::c_void;
use zlocm_kernels::args;
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    itilu0_buffer_size => [rocsparse_csritilu0_buffer_size],
    preprocess => [rocsparse_csritilu0_preprocess],
    compute => [rocsparse_scsritilu0_compute, rocsparse_dcsritilu0_compute, rocsparse_ccsritilu0_compute,
        rocsparse_zcsritilu0_compute],
    compute_ex => [rocsparse_scsritilu0_compute_ex, rocsparse_dcsritilu0_compute_ex,
        rocsparse_ccsritilu0_compute_ex, rocsparse_zcsritilu0_compute_ex],
    history => [rocsparse_scsritilu0_history, rocsparse_dcsritilu0_history, rocsparse_ccsritilu0_history,
        rocsparse_zcsritilu0_history],
);

const STOPPING: i32 = 2;
const NRM_CORRECTION: i32 = 4;
const NRM_RESIDUAL: i32 = 8;
const HISTORY: i32 = 16;

/// The header at the start of the buffer.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
struct Header {
    options: i32,
    /// The iterations the history holds.
    niter: i32,
    /// The iterations the history has room for.
    nmaxiter: i32,
    m: i32,
    nnz: i32,
}

/// Where the parts of the buffer start, for `m` rows, `nnz` entries and `nmaxiter` iterations.
struct Layout {
    diag: usize,
    corr: usize,
    resid: usize,
    nrm: usize,
    old: usize,
    size: usize,
}

impl Layout {
    fn new(m: i64, nnz: i64, nmaxiter: i64) -> Self {
        let diag = 256;
        let corr = diag + bytes_of::<i32>(m as usize);
        let resid = corr + bytes_of::<f64>(nmaxiter as usize);
        let nrm = resid + bytes_of::<f64>(nmaxiter as usize);
        let old = nrm + 256;
        let size = old + bytes_of::<[f64; 2]>(nnz as usize);
        Self { diag, corr, resid, nrm, old, size }
    }
}

fn check_common(alg: rocsparse_itilu0_alg, options: i32, m: i32, nnz: i32) -> Result {
    ensure!(alg <= rocsparse_itilu0_alg_::rocsparse_itilu0_alg_sync_split_fusion, INVALID_VALUE);
    ensure!(options >= 0, INVALID_VALUE);
    size!(m, nnz);
    Ok(())
}

fn check_datatype(datatype: rocsparse_datatype) -> Result {
    use rocsparse_datatype_::*;
    ensure!(
        matches!(
            datatype,
            rocsparse_datatype_f32_r | rocsparse_datatype_f64_r | rocsparse_datatype_f32_c | rocsparse_datatype_f64_c
        ),
        INVALID_VALUE
    );
    Ok(())
}

unsafe fn itilu0_buffer_size(
    handle: rocsparse_handle,
    alg: rocsparse_itilu0_alg,
    options: rocsparse_int,
    nmaxiter: rocsparse_int,
    m: rocsparse_int,
    nnz: rocsparse_int,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    base: rocsparse_index_base,
    datatype: rocsparse_datatype,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    check_common(alg, options, m, nnz)?;
    ensure!(nmaxiter >= 0, INVALID_VALUE);
    arr!(m, ptr);
    arr!(nnz, ind);
    ensure!(base <= 1, INVALID_VALUE);
    check_datatype(datatype)?;
    ptr!(buffer_size);
    // SAFETY: a host pointer, the API's contract.
    unsafe { buffer_size.write(Layout::new(m as i64, nnz as i64, nmaxiter as i64).size) };
    Ok(())
}

/// Finds each row's diagonal entry (`ZERO_PIVOT` when one is missing or there are no entries) and writes the
/// header.
unsafe fn preprocess(
    handle: rocsparse_handle,
    alg: rocsparse_itilu0_alg,
    options: rocsparse_int,
    nmaxiter: rocsparse_int,
    m: rocsparse_int,
    nnz: rocsparse_int,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    base: rocsparse_index_base,
    datatype: rocsparse_datatype,
    buffer_size: usize,
    buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    check_common(alg, options, m, nnz)?;
    ensure!(nmaxiter >= 0, INVALID_VALUE);
    arr!(m, ptr);
    arr!(nnz, ind);
    ensure!(base <= 1, INVALID_VALUE);
    check_datatype(datatype)?;
    arr!(buffer_size, buffer);
    if m == 0 {
        return Ok(());
    }
    ensure!(nnz > 0, ZERO_PIVOT);
    let l = Layout::new(m as i64, nnz as i64, nmaxiter as i64);
    ensure!(buffer_size >= l.size, INVALID_SIZE);
    let b = buffer.cast::<u8>();
    let hd = Header { options, niter: 0, nmaxiter, m, nnz };
    upload(h.stream, b.cast::<Header>(), &[hd])?;
    let piv = DevMem::from_slice(h.stream, &[i32::MAX])?;
    // SAFETY: inside the buffer, `l.size` bytes long.
    let diag = unsafe { b.add(l.diag) }.cast::<i32>();
    let (n, base, p) = (m as i64, base as i32, piv.as_ptr::<i32>());
    // SAFETY: the matrix holds what `m` says; `diag` m values.
    unsafe { h.launch(&kernels::prec, "find_diag_i", n as u64, &args![n, ptr, ind, base, diag, p]) }?;
    ensure!(download1(h.stream, p)? == i32::MAX, ZERO_PIVOT);
    Ok(())
}

unsafe fn compute<T: Scalar>(
    handle: rocsparse_handle,
    alg: rocsparse_itilu0_alg,
    options: rocsparse_int,
    nmaxiter: *mut rocsparse_int,
    tol: T::Real,
    m: rocsparse_int,
    nnz: rocsparse_int,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    val: *const T,
    ilu0: *mut T,
    base: rocsparse_index_base,
    buffer_size: usize,
    buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    unsafe {
        compute_ex(handle, alg, options, nmaxiter, 0, tol, m, nnz, ptr, ind, val, ilu0, base, buffer_size, buffer)
    }
}

/// Iterates from the factors `ilu0` holds (L strictly lower with a unit diagonal, U upper, on A's pattern): each
/// check of the stopping criterion follows `nfreeiter` sweeps without one. Converged when the residual
/// max |A - LU| / max |A| is at most `tol` (with the stopping criterion option): `*nmaxiter` then becomes the
/// iterations made. A residual that is not finite is a zero pivot.
unsafe fn compute_ex<T: Scalar>(
    handle: rocsparse_handle,
    alg: rocsparse_itilu0_alg,
    options: rocsparse_int,
    nmaxiter: *mut rocsparse_int,
    nfreeiter: rocsparse_int,
    tol: T::Real,
    m: rocsparse_int,
    nnz: rocsparse_int,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    val: *const T,
    ilu0: *mut T,
    base: rocsparse_index_base,
    buffer_size: usize,
    buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    check_common(alg, options, m, nnz)?;
    ptr!(nmaxiter);
    size!(nfreeiter);
    let tol = tol.re();
    if tol < 0.0 {
        return Err(INVALID_VALUE);
    }
    arr!(m, ptr);
    arr!(nnz, ind, val, ilu0);
    ensure!(base <= 1, INVALID_VALUE);
    arr!(buffer_size, buffer);
    if m == 0 {
        return Ok(());
    }
    ensure!(nnz > 0, ZERO_PIVOT);
    let b = buffer.cast::<u8>();
    let mut hd = download1(h.stream, b.cast::<Header>().cast_const())?;
    ensure!(hd.m == m && hd.nnz == nnz, INVALID_VALUE);
    // SAFETY: a host pointer, the API's contract.
    let maxiter = unsafe { *nmaxiter };
    size!(maxiter);
    let l = Layout::new(m as i64, nnz as i64, hd.nmaxiter as i64);
    ensure!(buffer_size >= l.size, INVALID_SIZE);
    // SAFETY: inside the buffer, `l.size` bytes long.
    let at = |o: usize| unsafe { b.add(o) };
    let (diag, nrm, old) = (at(l.diag).cast::<i32>(), at(l.nrm).cast::<f64>(), at(l.old).cast::<T>());
    let (n, nz, base) = (m as i64, nnz as i64, base as i32);
    let t = T::T;
    // max |A|.
    upload(h.stream, nrm, &[0.0f64; 3])?;
    let nrm_a = nrm.wrapping_add(2);
    // SAFETY: `val` holds `nnz` values; `nrm_a` is in the buffer.
    unsafe { h.launch(&kernels::prec, &format!("nrminf_{t}"), nz as u64, &args![nz, val, nrm_a]) }?;
    let norm_a = download1(h.stream, nrm_a)?.max(f64::MIN_POSITIVE);
    let sweep = |p: *mut f64| -> Result {
        copy(h.stream, old.cast(), ilu0.cast(), nnz as usize * size_of::<T>())?;
        let args = args![n, ptr, ind, val, diag, base, old, ilu0, p];
        // SAFETY: the pattern holds what `m` says; `old` and `ilu0` `nnz` values; `p` null or in the buffer.
        unsafe { h.launch(&kernels::prec, &format!("itilu0_sweep_{t}"), n as u64, &args) }
    };
    let stopping = options & STOPPING != 0;
    let history = options & HISTORY != 0;
    let mut niter = maxiter;
    let mut result = Ok(());
    for iter in 0..maxiter {
        for _ in 0..nfreeiter {
            sweep(std::ptr::null_mut())?;
        }
        upload(h.stream, nrm, &[0.0f64; 2])?;
        sweep(nrm)?;
        let r = nrm.wrapping_add(1);
        let args = args![n, ptr, ind, val, base, ilu0.cast_const(), r];
        // SAFETY: as the sweep; `r` in the buffer.
        unsafe { h.launch(&kernels::prec, &format!("itilu0_resid_{t}"), n as u64, &args) }?;
        let v = download(h.stream, nrm.cast_const(), 2)?;
        let (corr, resid) = (v[0] / norm_a, v[1] / norm_a);
        if history && iter < hd.nmaxiter {
            upload(h.stream, at(l.corr).cast::<f64>().wrapping_add(iter as usize), &[corr])?;
            upload(h.stream, at(l.resid).cast::<f64>().wrapping_add(iter as usize), &[resid])?;
            hd.niter = (iter + 1).min(hd.nmaxiter);
        }
        if stopping {
            if !resid.is_finite() {
                niter = iter + 1;
                result = Err(ZERO_PIVOT);
                break;
            }
            if resid <= tol {
                niter = iter + 1;
                break;
            }
        }
    }
    if niter < maxiter || result.is_err() {
        // SAFETY: a host pointer, the API's contract.
        unsafe { nmaxiter.write(niter) };
    }
    if !history {
        hd.niter = 0;
    }
    hd.options = options;
    upload(h.stream, b.cast::<Header>(), &[hd])?;
    sync(h.stream)?;
    result
}

/// The history of the last compute: `*niter` iterations, the corrections in `data[0..niter]` and the residuals in
/// `data[niter..2 niter]` (each as its option asked). `INTERNAL_ERROR` when the history option was not given.
unsafe fn history<R: Scalar>(
    handle: rocsparse_handle,
    alg: rocsparse_itilu0_alg,
    niter: *mut rocsparse_int,
    data: *mut R,
    buffer_size: usize,
    buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    ensure!(alg <= rocsparse_itilu0_alg_::rocsparse_itilu0_alg_sync_split_fusion, INVALID_VALUE);
    ptr!(niter, data);
    arr!(buffer_size, buffer);
    let b = buffer.cast::<u8>();
    let hd = download1(h.stream, b.cast::<Header>().cast_const())?;
    // SAFETY: a host pointer, the API's contract.
    unsafe { niter.write(hd.niter) };
    ensure!(hd.options & HISTORY != 0, INTERNAL_ERROR);
    let k = hd.niter as usize;
    let l = Layout::new(hd.m as i64, hd.nnz as i64, hd.nmaxiter as i64);
    for (on, off, at) in [(NRM_CORRECTION, l.corr, 0), (NRM_RESIDUAL, l.resid, k)] {
        if hd.options & on != 0 {
            // SAFETY: inside the buffer.
            let v = download(h.stream, unsafe { b.add(off) }.cast::<f64>().cast_const(), k)?;
            for (i, x) in v.into_iter().enumerate() {
                // SAFETY: a host array of 2 niter values, the API's contract.
                unsafe { data.add(at + i).write(R::from_f64(x)) };
            }
        }
    }
    Ok(())
}
