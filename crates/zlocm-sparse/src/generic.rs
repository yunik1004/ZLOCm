//! The generic API where hipSPARSE and cuSPARSE 12 differ: COO matrices in array-of-structures form (one array of
//! row, column pairs), which cuSPARSE 12 dropped, setting only the batch count of a sparse matrix, and `SpSM_solve`'s
//! buffer argument.
//!
//! A COO array-of-structures matrix is a cuSPARSE COO matrix over two index arrays of zlocm's; every function that
//! computes with a sparse matrix (`Refresh`) splits the pairs into them before and joins them back after, on the
//! handle's stream, so it sees the matrix as it is and its results land where hipSPARSE puts them.
#![allow(non_snake_case, clippy::missing_safety_doc, clippy::too_many_arguments)]

use crate::nv::{self, Ctx, Status, check, ensure};
use std::collections::HashMap;
use std::ffi::{c_int, c_void};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};
use zlocm_cuda::CUdeviceptr;
use zlocm_sparse_sys::hipsparseFormat_t::*;
use zlocm_sparse_sys::hipsparseIndexType_t::*;
use zlocm_sparse_sys::hipsparseStatus_t::*;
use zlocm_sparse_sys::*;

/// What zlocm keeps of a sparse-matrix descriptor beside cuSPARSE: its array-of-structures indices, and the batch
/// strides last set (for `hipsparseSpMatSetStridedBatch`).
#[derive(Default)]
struct Extra {
    aos: Option<Aos>,
    coo_stride: i64,
    csr_strides: (i64, i64),
}

/// The pairs of a COO array-of-structures matrix (`ind`, the caller's), and the row and column arrays cuSPARSE's
/// descriptor holds (zlocm's).
struct Aos {
    ind: *mut c_void,
    rows: CUdeviceptr,
    cols: CUdeviceptr,
    nnz: u64,
    wide: i32,
}

// SAFETY: device addresses, used under the registry's lock.
unsafe impl Send for Aos {}

impl Drop for Aos {
    fn drop(&mut self) {
        nv::free(self.rows);
        nv::free(self.cols);
    }
}

/// The descriptors with something kept, by address; and how many hold array-of-structures indices.
static EXTRAS: Mutex<Option<HashMap<usize, Extra>>> = Mutex::new(None);
static AOS_COUNT: AtomicUsize = AtomicUsize::new(0);

fn extras() -> MutexGuard<'static, Option<HashMap<usize, Extra>>> {
    EXTRAS.lock().unwrap_or_else(|e| e.into_inner())
}

/// The array-of-structures matrices among the descriptors of a call, split before it and joined after.
pub struct Refresh {
    ctx: Option<Ctx>,
    mats: Vec<(*mut c_void, CUdeviceptr, CUdeviceptr, u64, i32)>,
}

impl Refresh {
    /// Splits the indices of each of `mats` that is an array-of-structures matrix, on `handle`'s stream.
    ///
    /// # Safety
    /// `mats` are sparse-matrix descriptors or null; their arrays are device memory of their size.
    pub unsafe fn new(handle: hipsparseHandle_t, mats: &[*const c_void]) -> Result<Self, Status> {
        let mut r = Self { ctx: None, mats: Vec::new() };
        if AOS_COUNT.load(Ordering::Relaxed) == 0 {
            return Ok(r);
        }
        if let Some(map) = extras().as_ref() {
            for m in mats {
                if let Some(Extra { aos: Some(a), .. }) = map.get(&(*m as usize)) {
                    r.mats.push((a.ind, a.rows, a.cols, a.nnz, a.wide));
                }
            }
        }
        if r.mats.is_empty() {
            return Ok(r);
        }
        let ctx = Ctx::new(handle)?;
        for &(ind, rows, cols, nnz, wide) in &r.mats {
            // SAFETY: the caller's matrix and zlocm's arrays of its size.
            unsafe { ctx.launch("aos_split", nnz, &zlocm_kernels::args![nnz, ind, rows, cols, wide])? };
        }
        r.ctx = Some(ctx);
        Ok(r)
    }
}

impl Drop for Refresh {
    fn drop(&mut self) {
        if let Some(ctx) = &self.ctx {
            for &(ind, rows, cols, nnz, wide) in &self.mats {
                // SAFETY: as in `new`.
                let _ = unsafe { ctx.launch("aos_join", nnz, &zlocm_kernels::args![nnz, ind, rows, cols, wide]) };
            }
        }
    }
}

pub unsafe fn hipsparseCreateCooAoS(
    spMatDescr: *mut hipsparseSpMatDescr_t,
    rows: i64,
    cols: i64,
    nnz: i64,
    cooInd: *mut c_void,
    cooValues: *mut c_void,
    cooIdxType: hipsparseIndexType_t::Type,
    idxBase: hipsparseIndexBase_t::Type,
    valueType: hipDataType::Type,
) -> Status {
    or_return!(ensure(!spMatDescr.is_null() && nnz >= 0));
    let bytes = match cooIdxType {
        HIPSPARSE_INDEX_32I => 4,
        HIPSPARSE_INDEX_64I => 8,
        _ => return HIPSPARSE_STATUS_INVALID_VALUE,
    };
    let create = cu_fn!("cusparseCreateCoo": unsafe extern "C" fn(
        *mut hipsparseSpMatDescr_t, i64, i64, i64, *mut c_void, *mut c_void, *mut c_void, u32, u32, u32) -> u32);
    let n = nnz as usize * bytes;
    let rows_ = or_return!(nv::alloc(n));
    // One value owns both arrays, freeing them on any failure below.
    let mut aos = Aos { ind: cooInd, rows: rows_, cols: 0, nnz: nnz as u64, wide: (bytes == 8) as i32 };
    aos.cols = or_return!(nv::alloc(n));
    let (r, c) = (aos.rows as *mut c_void, aos.cols as *mut c_void);
    // SAFETY: the caller's arguments, with zlocm's index arrays.
    or_return!(check(unsafe { create(spMatDescr, rows, cols, nnz, r, c, cooValues, cooIdxType, idxBase, valueType) }));
    // SAFETY: written by the call.
    let key = unsafe { *spMatDescr } as usize;
    extras().get_or_insert_with(HashMap::new).insert(key, Extra { aos: Some(aos), ..Default::default() });
    AOS_COUNT.fetch_add(1, Ordering::Relaxed);
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseCooAoSGet(
    spMatDescr: hipsparseSpMatDescr_t,
    rows: *mut i64,
    cols: *mut i64,
    nnz: *mut i64,
    cooInd: *mut *mut c_void,
    cooValues: *mut *mut c_void,
    idxType: *mut hipsparseIndexType_t::Type,
    idxBase: *mut hipsparseIndexBase_t::Type,
    valueType: *mut hipDataType::Type,
) -> Status {
    let ind = match extras().as_ref().and_then(|m| m.get(&(spMatDescr as usize))) {
        Some(Extra { aos: Some(a), .. }) => a.ind,
        _ => return HIPSPARSE_STATUS_INVALID_VALUE,
    };
    let get = cu_fn!("cusparseCooGet": unsafe extern "C" fn(hipsparseSpMatDescr_t, *mut i64, *mut i64,
        *mut i64, *mut *mut c_void, *mut *mut c_void, *mut *mut c_void, *mut u32, *mut u32, *mut u32) -> u32);
    let (mut r, mut c) = (std::ptr::null_mut(), std::ptr::null_mut());
    // SAFETY: the caller's descriptor and outputs.
    or_return!(check(unsafe {
        get(spMatDescr, rows, cols, nnz, &mut r, &mut c, cooValues, idxType, idxBase, valueType)
    }));
    or_return!(ensure(!cooInd.is_null()));
    // SAFETY: the caller's output.
    unsafe { *cooInd = ind };
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseSpMatGetFormat(
    spMatDescr: hipsparseConstSpMatDescr_t,
    format: *mut hipsparseFormat_t::Type,
) -> Status {
    let get = cu_fn!("cusparseSpMatGetFormat": unsafe extern "C" fn(
        hipsparseConstSpMatDescr_t, *mut u32) -> u32);
    // SAFETY: the caller's descriptor and output.
    or_return!(check(unsafe { get(spMatDescr, format) }));
    if let Some(Extra { aos: Some(_), .. }) = extras().as_ref().and_then(|m| m.get(&(spMatDescr as usize))) {
        // SAFETY: written by the call.
        unsafe { *format = HIPSPARSE_FORMAT_COO_AOS };
    }
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseDestroySpMat(spMatDescr: hipsparseConstSpMatDescr_t) -> Status {
    let destroy = cu_fn!("cusparseDestroySpMat": unsafe extern "C" fn(hipsparseConstSpMatDescr_t) -> u32);
    if let Some(e) = extras().as_mut().and_then(|m| m.remove(&(spMatDescr as usize)))
        && e.aos.is_some()
    {
        AOS_COUNT.fetch_sub(1, Ordering::Relaxed);
    }
    // SAFETY: the caller's descriptor.
    unsafe { destroy(spMatDescr) }
}

pub unsafe fn hipsparseCooSetStridedBatch(
    spMatDescr: hipsparseSpMatDescr_t,
    batchCount: c_int,
    batchStride: i64,
) -> Status {
    let set = cu_fn!("cusparseCooSetStridedBatch": unsafe extern "C" fn(
        hipsparseSpMatDescr_t, c_int, i64) -> u32);
    // SAFETY: the caller's descriptor.
    or_return!(check(unsafe { set(spMatDescr, batchCount, batchStride) }));
    extras().get_or_insert_with(HashMap::new).entry(spMatDescr as usize).or_default().coo_stride = batchStride;
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseCsrSetStridedBatch(
    spMatDescr: hipsparseSpMatDescr_t,
    batchCount: c_int,
    offsetsBatchStride: i64,
    columnsValuesBatchStride: i64,
) -> Status {
    let set = cu_fn!("cusparseCsrSetStridedBatch": unsafe extern "C" fn(
        hipsparseSpMatDescr_t, c_int, i64, i64) -> u32);
    // SAFETY: the caller's descriptor.
    or_return!(check(unsafe { set(spMatDescr, batchCount, offsetsBatchStride, columnsValuesBatchStride) }));
    extras().get_or_insert_with(HashMap::new).entry(spMatDescr as usize).or_default().csr_strides =
        (offsetsBatchStride, columnsValuesBatchStride);
    HIPSPARSE_STATUS_SUCCESS
}

/// The batch count alone, as rocSPARSE sets it: with the strides last set for the matrix (zero, every batch the same
/// matrix, until set).
pub unsafe fn hipsparseSpMatSetStridedBatch(spMatDescr: hipsparseSpMatDescr_t, batchCount: c_int) -> Status {
    or_return!(ensure(!spMatDescr.is_null() && batchCount > 0));
    let mut format = 0;
    // SAFETY: the caller's descriptor.
    or_return!(check(unsafe { hipsparseSpMatGetFormat(spMatDescr, &mut format) }));
    let (coo, csr) = extras()
        .as_ref()
        .and_then(|m| m.get(&(spMatDescr as usize)))
        .map_or((0, (0, 0)), |e| (e.coo_stride, e.csr_strides));
    // SAFETY: the caller's descriptor.
    unsafe {
        match format {
            HIPSPARSE_FORMAT_COO | HIPSPARSE_FORMAT_COO_AOS => hipsparseCooSetStridedBatch(spMatDescr, batchCount, coo),
            HIPSPARSE_FORMAT_CSR | HIPSPARSE_FORMAT_CSC => {
                hipsparseCsrSetStridedBatch(spMatDescr, batchCount, csr.0, csr.1)
            }
            _ => HIPSPARSE_STATUS_NOT_SUPPORTED,
        }
    }
}

/// cuSPARSE's `SpSM_solve` has no buffer: the analysis's buffer, which the caller keeps, serves.
pub unsafe fn hipsparseSpSM_solve(
    handle: hipsparseHandle_t,
    opA: hipsparseOperation_t::Type,
    opB: hipsparseOperation_t::Type,
    alpha: *const c_void,
    matA: hipsparseConstSpMatDescr_t,
    matB: hipsparseConstDnMatDescr_t,
    matC: hipsparseDnMatDescr_t,
    computeType: hipDataType::Type,
    alg: hipsparseSpSMAlg_t::Type,
    spsmDescr: hipsparseSpSMDescr_t,
    _externalBuffer: *mut c_void,
) -> Status {
    let solve = cu_fn!("cusparseSpSM_solve": unsafe extern "C" fn(hipsparseHandle_t, u32, u32,
        *const c_void, hipsparseConstSpMatDescr_t, hipsparseConstDnMatDescr_t, hipsparseDnMatDescr_t, u32, u32,
        hipsparseSpSMDescr_t) -> u32);
    // SAFETY: the caller's matrix.
    let _refresh = or_return!(unsafe { Refresh::new(handle, &[matA as *const c_void]) });
    // SAFETY: the caller's arguments.
    unsafe { solve(handle, opA, opB, alpha, matA, matB, matC, computeType, alg, spsmDescr) }
}
