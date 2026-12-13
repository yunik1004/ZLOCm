//! hipSPARSE's own auxiliary functions (`amd_detail/hipsparse_auxiliary.cpp`, `hipsparse_generic_auxiliary.cpp`):
//! the handle, version and status strings, the enum getters of a matrix descriptor, and the generic API's sparse
//! matrix descriptor, which wraps rocSPARSE's with the SpMV state `hipsparseSpMV` keeps between calls.
#![allow(non_snake_case, clippy::missing_safety_doc, clippy::too_many_arguments)]

use crate::rocsparse::*;
use crate::util::*;
use std::ffi::{c_char, c_int, c_void};
use zlocm_sparse_sys::hipsparseStatus_t::*;
use zlocm_sparse_sys::*;

/// hipSPARSE's version (`hipsparse-version.h` of ROCm 7.2.4): 4.2.0, and its revision (`hipsparseVersionTweak`).
const VERSION: (c_int, c_int, c_int) = (4, 2, 0);
const TWEAK: &str = "dabb6df2b9";

/// Writes `v` through `p` when it is not null.
///
/// # Safety
/// `p` is null or valid for a write.
pub unsafe fn out<T>(p: *mut T, v: T) {
    if !p.is_null() {
        // SAFETY: the caller's contract.
        unsafe { *p = v };
    }
}

/// `p` if `keep`, else null (`x != nullptr ? &y : nullptr`).
pub fn when<T, U>(keep: *mut U, p: *mut T) -> *mut T {
    if keep.is_null() { std::ptr::null_mut() } else { p }
}

pub unsafe fn hipsparseCreate(handle: *mut hipsparseHandle_t) -> Status {
    if handle.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    // hipGetDevice: zlocm's HIP device is the CUDA device of the current context, or device 0.
    st(unsafe { rocsparse_create_handle(handle.cast()) })
}

pub fn hipsparseGetErrorName(status: Status) -> *const c_char {
    // SAFETY: rocSPARSE's static strings.
    unsafe { rocsparse_get_status_name(roc_status(status)) }
}

pub fn hipsparseGetErrorString(status: Status) -> *const c_char {
    // SAFETY: rocSPARSE's static strings.
    unsafe { rocsparse_get_status_description(roc_status(status)) }
}

pub unsafe fn hipsparseGetVersion(handle: hipsparseHandle_t, version: *mut c_int) -> Status {
    if handle.is_null() {
        return HIPSPARSE_STATUS_NOT_INITIALIZED;
    }
    // ROCm's hipSPARSE writes through `version` unchecked (a null one faults); zlocm refuses it.
    if version.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    unsafe { out(version, VERSION.0 * 100000 + VERSION.1 * 100 + VERSION.2) };
    HIPSPARSE_STATUS_SUCCESS
}

/// `"<hipSPARSE revision> (rocSPARSE <major>.<minor>.<patch>-<rocSPARSE revision>)"`, at most 256 bytes.
pub unsafe fn hipsparseGetGitRevision(handle: hipsparseHandle_t, rev: *mut c_char) -> Status {
    if handle.is_null() {
        return HIPSPARSE_STATUS_NOT_INITIALIZED;
    }
    if rev.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let mut roc_rev = [0 as c_char; 64];
    roc!(rocsparse_get_git_rev(handle.cast(), roc_rev.as_mut_ptr()));
    let mut ver = 0;
    roc!(rocsparse_get_version(handle.cast(), &mut ver));
    let roc_rev: Vec<u8> = roc_rev.iter().take_while(|&&c| c != 0).take(64).map(|&c| c as u8).collect();
    let text = format!(
        "{TWEAK} (rocSPARSE {}.{}.{}-{})",
        ver / 100000,
        ver / 100 % 1000,
        ver % 100,
        String::from_utf8_lossy(&roc_rev)
    );
    let n = text.len().min(255);
    // SAFETY: snprintf(rev, 256, ...): the caller's buffer holds 256 bytes.
    unsafe {
        std::ptr::copy_nonoverlapping(text.as_ptr().cast(), rev, n);
        *rev.add(n) = 0;
    }
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseGetPointerMode(handle: hipsparseHandle_t, mode: *mut hipsparsePointerMode_t::Type) -> Status {
    let mut m = 0;
    let status = unsafe { rocsparse_get_pointer_mode(handle.cast(), &mut m) };
    if status == rocsparse_status_::rocsparse_status_success {
        unsafe { out(mode, ptr_mode_hip(m)) };
    }
    st(status)
}

pub unsafe fn hipsparseGetMatType(descrA: hipsparseMatDescr_t) -> hipsparseMatrixType_t::Type {
    mat_type_hip(unsafe { rocsparse_get_mat_type(descrA.cast()) })
}

pub unsafe fn hipsparseGetMatFillMode(descrA: hipsparseMatDescr_t) -> hipsparseFillMode_t::Type {
    fill_hip(unsafe { rocsparse_get_mat_fill_mode(descrA.cast()) })
}

pub unsafe fn hipsparseGetMatDiagType(descrA: hipsparseMatDescr_t) -> hipsparseDiagType_t::Type {
    diag_hip(unsafe { rocsparse_get_mat_diag_type(descrA.cast()) })
}

pub unsafe fn hipsparseGetMatIndexBase(descrA: hipsparseMatDescr_t) -> hipsparseIndexBase_t::Type {
    base_hip(unsafe { rocsparse_get_mat_index_base(descrA.cast()) })
}

/// `csru2csrInfo`: the permutation `csru2csr` sorted by, kept for `csr2csru`.
pub struct Csru2csrInfo {
    pub size: c_int,
    pub p: *mut c_int,
}

pub unsafe fn hipsparseCreateCsru2csrInfo(info: *mut csru2csrInfo_t) -> Status {
    if info.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let b = Box::new(Csru2csrInfo { size: 0, p: std::ptr::null_mut() });
    unsafe { *info = Box::into_raw(b).cast() };
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseDestroyCsru2csrInfo(info: csru2csrInfo_t) -> Status {
    let info = info.cast::<Csru2csrInfo>();
    if !info.is_null() {
        // SAFETY: made by hipsparseCreateCsru2csrInfo.
        let i = unsafe { &mut *info };
        if !i.p.is_null() {
            hip!(free(i.p.cast()));
            i.size = 0;
        }
        // SAFETY: as above, not used again.
        drop(unsafe { Box::from_raw(info) });
    }
    HIPSPARSE_STATUS_SUCCESS
}

/// `hipsparseSpMVDescr_st`: rocSPARSE's SpMV descriptor of a sparse matrix and what `hipsparseSpMV` did with it.
pub struct SpMvState {
    pub descr: rocsparse_spmv_descr,
    pub analysis_called: bool,
    pub implicit_analysis_called: bool,
    pub buffer_size_analysis: usize,
    pub buffer_size_compute: usize,
    pub buffer: *mut c_void,
    pub compute_subsequent: bool,
    pub buffer_size_called: bool,
}

impl Default for SpMvState {
    fn default() -> Self {
        Self {
            descr: std::ptr::null_mut(),
            analysis_called: false,
            implicit_analysis_called: false,
            buffer_size_analysis: 0,
            buffer_size_compute: 0,
            buffer: std::ptr::null_mut(),
            compute_subsequent: false,
            buffer_size_called: false,
        }
    }
}

impl Drop for SpMvState {
    fn drop(&mut self) {
        // `~hipsparseSpMVDescr_st`: `(void)hipFree(buffer)`; the rocSPARSE descriptor is not destroyed.
        let _ = free(self.buffer);
    }
}

/// `hipsparseSpMatDescr_st`: rocSPARSE's sparse matrix descriptor and the matrix's SpMV state.
pub struct SpMat {
    pub spmat: rocsparse_spmat_descr,
    pub spmv: std::cell::UnsafeCell<SpMvState>,
}

impl SpMat {
    fn new() -> *mut SpMat {
        Box::into_raw(Box::new(SpMat { spmat: std::ptr::null_mut(), spmv: Default::default() }))
    }
}

/// `to_rocsparse_spmat_descr`: rocSPARSE's descriptor of a hipSPARSE one (null for null).
///
/// # Safety
/// `m` is null or a live descriptor hipSPARSE made.
pub unsafe fn spmat(m: *const SpMat) -> rocsparse_spmat_descr {
    // SAFETY: the caller's contract.
    if m.is_null() { std::ptr::null_mut() } else { unsafe { (*m).spmat } }
}

/// `to_rocsparse_const_spmat_descr`.
///
/// # Safety
/// As [`spmat`].
pub unsafe fn const_spmat(m: *const SpMat) -> rocsparse_const_spmat_descr {
    unsafe { spmat(m) }
}

/// The SpMV state of a hipSPARSE descriptor (`get_hip_spmv_descr`, mutable through a const descriptor).
///
/// # Safety
/// `m` is a live descriptor hipSPARSE made, not used by another thread meanwhile.
#[allow(clippy::mut_from_ref)]
pub unsafe fn spmv_state<'a>(m: *const SpMat) -> &'a mut SpMvState {
    // SAFETY: the caller's contract.
    unsafe { &mut *(*m).spmv.get() }
}

/// `spMatDescr[0] = new hipsparseSpMatDescr_st()`, then rocSPARSE's constructor on its descriptor; deleted again if
/// that fails.
unsafe fn create(out_descr: *mut *mut SpMat, f: impl FnOnce(*mut rocsparse_spmat_descr) -> rocsparse_status) -> Status {
    if out_descr.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let m = SpMat::new();
    // SAFETY: the caller's pointer.
    unsafe { *out_descr = m };
    // SAFETY: just made.
    let status = st(f(unsafe { &mut (*m).spmat }));
    if status != HIPSPARSE_STATUS_SUCCESS {
        // SAFETY: made above; the caller's pointer keeps its now dangling value, as in hipSPARSE.
        drop(unsafe { Box::from_raw(m) });
    }
    status
}

pub unsafe fn hipsparseCreateCoo(
    spMatDescr: *mut hipsparseSpMatDescr_t,
    rows: i64,
    cols: i64,
    nnz: i64,
    cooRowInd: *mut c_void,
    cooColInd: *mut c_void,
    cooValues: *mut c_void,
    cooIdxType: hipsparseIndexType_t::Type,
    idxBase: hipsparseIndexBase_t::Type,
    valueType: hipDataType::Type,
) -> Status {
    unsafe {
        create(spMatDescr.cast(), |d| {
            rocsparse_create_coo_descr(
                d,
                rows,
                cols,
                nnz,
                cooRowInd,
                cooColInd,
                cooValues,
                itype(cooIdxType),
                base(idxBase),
                dtype(valueType),
            )
        })
    }
}

pub unsafe fn hipsparseCreateConstCoo(
    spMatDescr: *mut hipsparseConstSpMatDescr_t,
    rows: i64,
    cols: i64,
    nnz: i64,
    cooRowInd: *const c_void,
    cooColInd: *const c_void,
    cooValues: *const c_void,
    cooIdxType: hipsparseIndexType_t::Type,
    idxBase: hipsparseIndexBase_t::Type,
    valueType: hipDataType::Type,
) -> Status {
    unsafe {
        create(spMatDescr.cast(), |d| {
            rocsparse_create_const_coo_descr(
                d.cast(),
                rows,
                cols,
                nnz,
                cooRowInd,
                cooColInd,
                cooValues,
                itype(cooIdxType),
                base(idxBase),
                dtype(valueType),
            )
        })
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn hipsparseCreateSlicedEll(
    descr: *mut hipsparseSpMatDescr_t,
    rows: i64,
    cols: i64,
    nnz: i64,
    values_size: i64,
    slice_size: i64,
    offsets: *mut c_void,
    indices: *mut c_void,
    values: *mut c_void,
    offsets_type: hipsparseIndexType_t::Type,
    indices_type: hipsparseIndexType_t::Type,
    index_base: hipsparseIndexBase_t::Type,
    value_type: hipDataType::Type,
) -> Status {
    crate::entry::call("hipsparseCreateSlicedEll", || unsafe {
        create(descr.cast(), |out| {
            rocsparse_create_sell_descr(
                out,
                rows,
                cols,
                nnz,
                slice_size,
                values_size,
                offsets,
                indices,
                values,
                itype(offsets_type),
                itype(indices_type),
                base(index_base),
                dtype(value_type),
            )
        })
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn hipsparseCreateConstSlicedEll(
    descr: *mut hipsparseConstSpMatDescr_t,
    rows: i64,
    cols: i64,
    nnz: i64,
    values_size: i64,
    slice_size: i64,
    offsets: *const c_void,
    indices: *const c_void,
    values: *const c_void,
    offsets_type: hipsparseIndexType_t::Type,
    indices_type: hipsparseIndexType_t::Type,
    index_base: hipsparseIndexBase_t::Type,
    value_type: hipDataType::Type,
) -> Status {
    crate::entry::call("hipsparseCreateConstSlicedEll", || unsafe {
        create(descr.cast(), |out| {
            rocsparse_create_const_sell_descr(
                out.cast(),
                rows,
                cols,
                nnz,
                slice_size,
                values_size,
                offsets,
                indices,
                values,
                itype(offsets_type),
                itype(indices_type),
                base(index_base),
                dtype(value_type),
            )
        })
    })
}

fn block_direction(layout: hipsparseOrder_t::Type) -> rocsparse_direction {
    if layout == hipsparseOrder_t::HIPSPARSE_ORDER_ROW {
        rocsparse_direction_::rocsparse_direction_row
    } else {
        rocsparse_direction_::rocsparse_direction_column
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn hipsparseCreateBsr(
    descr: *mut hipsparseSpMatDescr_t,
    mb: i64,
    nb: i64,
    nnzb: i64,
    row_block_dim: i64,
    col_block_dim: i64,
    offsets: *mut c_void,
    indices: *mut c_void,
    values: *mut c_void,
    offsets_type: hipsparseIndexType_t::Type,
    indices_type: hipsparseIndexType_t::Type,
    index_base: hipsparseIndexBase_t::Type,
    value_type: hipDataType::Type,
    layout: hipsparseOrder_t::Type,
) -> Status {
    crate::entry::call("hipsparseCreateBsr", || {
        if row_block_dim != col_block_dim {
            return HIPSPARSE_STATUS_INVALID_VALUE;
        }
        unsafe {
            create(descr.cast(), |out| {
                rocsparse_create_bsr_descr(
                    out,
                    mb,
                    nb,
                    nnzb,
                    block_direction(layout),
                    row_block_dim,
                    offsets,
                    indices,
                    values,
                    itype(offsets_type),
                    itype(indices_type),
                    base(index_base),
                    dtype(value_type),
                )
            })
        }
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn hipsparseCreateConstBsr(
    descr: *mut hipsparseConstSpMatDescr_t,
    mb: i64,
    nb: i64,
    nnzb: i64,
    row_block_dim: i64,
    col_block_dim: i64,
    offsets: *const c_void,
    indices: *const c_void,
    values: *const c_void,
    offsets_type: hipsparseIndexType_t::Type,
    indices_type: hipsparseIndexType_t::Type,
    index_base: hipsparseIndexBase_t::Type,
    value_type: hipDataType::Type,
    layout: hipsparseOrder_t::Type,
) -> Status {
    type Create = unsafe extern "C" fn(
        *mut rocsparse_const_spmat_descr,
        i64,
        i64,
        i64,
        rocsparse_direction,
        i64,
        *const c_void,
        *const c_void,
        *const c_void,
        rocsparse_indextype,
        rocsparse_indextype,
        rocsparse_index_base,
        rocsparse_datatype,
    ) -> rocsparse_status;
    static CREATE: std::sync::OnceLock<Option<Create>> = std::sync::OnceLock::new();
    crate::entry::call("hipsparseCreateConstBsr", || {
        if descr.is_null() || row_block_dim != col_block_dim {
            return HIPSPARSE_STATUS_INVALID_VALUE;
        }
        let create_bsr = CREATE.get_or_init(|| unsafe {
            library().as_ref().ok()?.get::<Create>(b"rocsparse_create_const_bsr_descr\0").ok().map(|f| *f)
        });
        let Some(create_bsr) = create_bsr else { return HIPSPARSE_STATUS_NOT_SUPPORTED };
        unsafe {
            create(descr.cast(), |out| {
                create_bsr(
                    out.cast(),
                    mb,
                    nb,
                    nnzb,
                    block_direction(layout),
                    row_block_dim,
                    offsets,
                    indices,
                    values,
                    itype(offsets_type),
                    itype(indices_type),
                    base(index_base),
                    dtype(value_type),
                )
            })
        }
    })
}

pub unsafe fn hipsparseCreateBlockedEll(
    spMatDescr: *mut hipsparseSpMatDescr_t,
    rows: i64,
    cols: i64,
    ellBlockSize: i64,
    ellCols: i64,
    ellColInd: *mut c_void,
    ellValue: *mut c_void,
    ellIdxType: hipsparseIndexType_t::Type,
    idxBase: hipsparseIndexBase_t::Type,
    valueType: hipDataType::Type,
) -> Status {
    unsafe {
        create(spMatDescr.cast(), |d| {
            rocsparse_create_bell_descr(
                d,
                rows,
                cols,
                rocsparse_direction_::rocsparse_direction_column,
                ellBlockSize,
                ellCols,
                ellColInd,
                ellValue,
                itype(ellIdxType),
                base(idxBase),
                dtype(valueType),
            )
        })
    }
}

pub unsafe fn hipsparseCreateConstBlockedEll(
    spMatDescr: *mut hipsparseConstSpMatDescr_t,
    rows: i64,
    cols: i64,
    ellBlockSize: i64,
    ellCols: i64,
    ellColInd: *const c_void,
    ellValue: *const c_void,
    ellIdxType: hipsparseIndexType_t::Type,
    idxBase: hipsparseIndexBase_t::Type,
    valueType: hipDataType::Type,
) -> Status {
    unsafe {
        create(spMatDescr.cast(), |d| {
            rocsparse_create_const_bell_descr(
                d.cast(),
                rows,
                cols,
                rocsparse_direction_::rocsparse_direction_column,
                ellBlockSize,
                ellCols,
                ellColInd,
                ellValue,
                itype(ellIdxType),
                base(idxBase),
                dtype(valueType),
            )
        })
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
    unsafe {
        create(spMatDescr.cast(), |d| {
            rocsparse_create_coo_aos_descr(
                d,
                rows,
                cols,
                nnz,
                cooInd,
                cooValues,
                itype(cooIdxType),
                base(idxBase),
                dtype(valueType),
            )
        })
    }
}

pub unsafe fn hipsparseCreateCsr(
    spMatDescr: *mut hipsparseSpMatDescr_t,
    rows: i64,
    cols: i64,
    nnz: i64,
    csrRowOffsets: *mut c_void,
    csrColInd: *mut c_void,
    csrValues: *mut c_void,
    csrRowOffsetsType: hipsparseIndexType_t::Type,
    csrColIndType: hipsparseIndexType_t::Type,
    idxBase: hipsparseIndexBase_t::Type,
    valueType: hipDataType::Type,
) -> Status {
    unsafe {
        create(spMatDescr.cast(), |d| {
            rocsparse_create_csr_descr_SWDEV_453599(
                d,
                rows,
                cols,
                nnz,
                csrRowOffsets,
                csrColInd,
                csrValues,
                itype(csrRowOffsetsType),
                itype(csrColIndType),
                base(idxBase),
                dtype(valueType),
            )
        })
    }
}

pub unsafe fn hipsparseCreateConstCsr(
    spMatDescr: *mut hipsparseConstSpMatDescr_t,
    rows: i64,
    cols: i64,
    nnz: i64,
    csrRowOffsets: *const c_void,
    csrColInd: *const c_void,
    csrValues: *const c_void,
    csrRowOffsetsType: hipsparseIndexType_t::Type,
    csrColIndType: hipsparseIndexType_t::Type,
    idxBase: hipsparseIndexBase_t::Type,
    valueType: hipDataType::Type,
) -> Status {
    unsafe {
        create(spMatDescr.cast(), |d| {
            rocsparse_create_const_csr_descr(
                d.cast(),
                rows,
                cols,
                nnz,
                csrRowOffsets,
                csrColInd,
                csrValues,
                itype(csrRowOffsetsType),
                itype(csrColIndType),
                base(idxBase),
                dtype(valueType),
            )
        })
    }
}

pub unsafe fn hipsparseCreateCsc(
    spMatDescr: *mut hipsparseSpMatDescr_t,
    rows: i64,
    cols: i64,
    nnz: i64,
    cscColOffsets: *mut c_void,
    cscRowInd: *mut c_void,
    cscValues: *mut c_void,
    cscColOffsetsType: hipsparseIndexType_t::Type,
    cscRowIndType: hipsparseIndexType_t::Type,
    idxBase: hipsparseIndexBase_t::Type,
    valueType: hipDataType::Type,
) -> Status {
    unsafe {
        create(spMatDescr.cast(), |d| {
            rocsparse_create_csc_descr(
                d,
                rows,
                cols,
                nnz,
                cscColOffsets,
                cscRowInd,
                cscValues,
                itype(cscColOffsetsType),
                itype(cscRowIndType),
                base(idxBase),
                dtype(valueType),
            )
        })
    }
}

pub unsafe fn hipsparseCreateConstCsc(
    spMatDescr: *mut hipsparseConstSpMatDescr_t,
    rows: i64,
    cols: i64,
    nnz: i64,
    cscColOffsets: *const c_void,
    cscRowInd: *const c_void,
    cscValues: *const c_void,
    cscColOffsetsType: hipsparseIndexType_t::Type,
    cscRowIndType: hipsparseIndexType_t::Type,
    idxBase: hipsparseIndexBase_t::Type,
    valueType: hipDataType::Type,
) -> Status {
    unsafe {
        create(spMatDescr.cast(), |d| {
            rocsparse_create_const_csc_descr(
                d.cast(),
                rows,
                cols,
                nnz,
                cscColOffsets,
                cscRowInd,
                cscValues,
                itype(cscColOffsetsType),
                itype(cscRowIndType),
                base(idxBase),
                dtype(valueType),
            )
        })
    }
}

pub unsafe fn hipsparseDestroySpMat(spMatDescr: hipsparseConstSpMatDescr_t) -> Status {
    let m = spMatDescr as *mut SpMat;
    roc!(rocsparse_destroy_spmat_descr(const_spmat(m)));
    if !m.is_null() {
        // SAFETY: made by a hipsparseCreate* constructor, not used again.
        drop(unsafe { Box::from_raw(m) });
    }
    HIPSPARSE_STATUS_SUCCESS
}

/// The getters' enum outputs: rocSPARSE's values, written as hipSPARSE's where the caller asked for them.
macro_rules! getter {
    ($name:ident($($p:ident: $t:ty),*) => $roc:ident($($a:expr),*) { $($o:ident: $rt:ident => $conv:ident),* }) => {
        pub unsafe fn $name($($p: $t),*) -> Status {
            $(let mut $rt = Default::default();)*
            $(let $rt = (&raw mut $rt, $o);)*
            roc!($roc($($a),*));
            $(unsafe { out($rt.1, $conv(*$rt.0)) };)*
            HIPSPARSE_STATUS_SUCCESS
        }
    };
}

type IndexTypeOut = *mut hipsparseIndexType_t::Type;
type BaseOut = *mut hipsparseIndexBase_t::Type;
type DataTypeOut = *mut hipDataType::Type;

getter!(hipsparseSpVecGet(spVecDescr: hipsparseSpVecDescr_t, size: *mut i64, nnz: *mut i64, indices: *mut *mut c_void,
    values: *mut *mut c_void, idxType: IndexTypeOut, idxBase: BaseOut, valueType: DataTypeOut)
    => rocsparse_spvec_get(spVecDescr.cast(), size, nnz, indices, values, when(idxType, it.0), when(idxBase, ib.0),
        when(valueType, dt.0))
    { idxType: it => itype_hip, idxBase: ib => base_hip, valueType: dt => dtype_hip });

getter!(hipsparseConstSpVecGet(spVecDescr: hipsparseConstSpVecDescr_t, size: *mut i64, nnz: *mut i64,
    indices: *mut *const c_void, values: *mut *const c_void, idxType: IndexTypeOut, idxBase: BaseOut,
    valueType: DataTypeOut)
    => rocsparse_const_spvec_get(spVecDescr.cast(), size, nnz, indices, values, when(idxType, it.0),
        when(idxBase, ib.0), when(valueType, dt.0))
    { idxType: it => itype_hip, idxBase: ib => base_hip, valueType: dt => dtype_hip });

getter!(hipsparseSpVecGetIndexBase(spVecDescr: hipsparseConstSpVecDescr_t, idxBase: BaseOut)
    => rocsparse_spvec_get_index_base(spVecDescr.cast(), when(idxBase, ib.0))
    { idxBase: ib => base_hip });

getter!(hipsparseBlockedEllGet(spMatDescr: hipsparseSpMatDescr_t, rows: *mut i64, cols: *mut i64,
    ellBlockSize: *mut i64, ellCols: *mut i64, ellColInd: *mut *mut c_void, ellValue: *mut *mut c_void,
    ellIdxType: IndexTypeOut, idxBase: BaseOut, valueType: DataTypeOut)
    => rocsparse_bell_get(spmat(spMatDescr.cast()), rows, cols, &mut 0, ellBlockSize, ellCols, ellColInd, ellValue,
        when(ellIdxType, it.0), when(idxBase, ib.0), when(valueType, dt.0))
    { ellIdxType: it => itype_hip, idxBase: ib => base_hip, valueType: dt => dtype_hip });

getter!(hipsparseConstBlockedEllGet(spMatDescr: hipsparseConstSpMatDescr_t, rows: *mut i64, cols: *mut i64,
    ellBlockSize: *mut i64, ellCols: *mut i64, ellColInd: *mut *const c_void, ellValue: *mut *const c_void,
    ellIdxType: IndexTypeOut, idxBase: BaseOut, valueType: DataTypeOut)
    => rocsparse_const_bell_get(const_spmat(spMatDescr.cast()), rows, cols, &mut 0, ellBlockSize, ellCols, ellColInd,
        ellValue, when(ellIdxType, it.0), when(idxBase, ib.0), when(valueType, dt.0))
    { ellIdxType: it => itype_hip, idxBase: ib => base_hip, valueType: dt => dtype_hip });

getter!(hipsparseCooGet(spMatDescr: hipsparseSpMatDescr_t, rows: *mut i64, cols: *mut i64, nnz: *mut i64,
    cooRowInd: *mut *mut c_void, cooColInd: *mut *mut c_void, cooValues: *mut *mut c_void, idxType: IndexTypeOut,
    idxBase: BaseOut, valueType: DataTypeOut)
    => rocsparse_coo_get(spmat(spMatDescr.cast()), rows, cols, nnz, cooRowInd, cooColInd, cooValues,
        when(idxType, it.0), when(idxBase, ib.0), when(valueType, dt.0))
    { idxType: it => itype_hip, idxBase: ib => base_hip, valueType: dt => dtype_hip });

getter!(hipsparseConstCooGet(spMatDescr: hipsparseConstSpMatDescr_t, rows: *mut i64, cols: *mut i64,
    nnz: *mut i64, cooRowInd: *mut *const c_void, cooColInd: *mut *const c_void, cooValues: *mut *const c_void,
    idxType: IndexTypeOut, idxBase: BaseOut, valueType: DataTypeOut)
    => rocsparse_const_coo_get(const_spmat(spMatDescr.cast()), rows, cols, nnz, cooRowInd, cooColInd, cooValues,
        when(idxType, it.0), when(idxBase, ib.0), when(valueType, dt.0))
    { idxType: it => itype_hip, idxBase: ib => base_hip, valueType: dt => dtype_hip });

getter!(hipsparseCooAoSGet(spMatDescr: hipsparseSpMatDescr_t, rows: *mut i64, cols: *mut i64, nnz: *mut i64,
    cooInd: *mut *mut c_void, cooValues: *mut *mut c_void, idxType: IndexTypeOut, idxBase: BaseOut,
    valueType: DataTypeOut)
    => rocsparse_coo_aos_get(spmat(spMatDescr.cast()), rows, cols, nnz, cooInd, cooValues, when(idxType, it.0),
        when(idxBase, ib.0), when(valueType, dt.0))
    { idxType: it => itype_hip, idxBase: ib => base_hip, valueType: dt => dtype_hip });

getter!(hipsparseCsrGet(spMatDescr: hipsparseSpMatDescr_t, rows: *mut i64, cols: *mut i64, nnz: *mut i64,
    csrRowOffsets: *mut *mut c_void, csrColInd: *mut *mut c_void, csrValues: *mut *mut c_void,
    csrRowOffsetsType: IndexTypeOut, csrColIndType: IndexTypeOut, idxBase: BaseOut, valueType: DataTypeOut)
    => rocsparse_csr_get(spmat(spMatDescr.cast()), rows, cols, nnz, csrRowOffsets, csrColInd, csrValues,
        when(csrRowOffsetsType, rt.0), when(csrColIndType, ct.0), when(idxBase, ib.0), when(valueType, dt.0))
    { csrRowOffsetsType: rt => itype_hip, csrColIndType: ct => itype_hip, idxBase: ib => base_hip,
      valueType: dt => dtype_hip });

getter!(hipsparseConstCsrGet(spMatDescr: hipsparseConstSpMatDescr_t, rows: *mut i64, cols: *mut i64,
    nnz: *mut i64, csrRowOffsets: *mut *const c_void, csrColInd: *mut *const c_void, csrValues: *mut *const c_void,
    csrRowOffsetsType: IndexTypeOut, csrColIndType: IndexTypeOut, idxBase: BaseOut, valueType: DataTypeOut)
    => rocsparse_const_csr_get(const_spmat(spMatDescr.cast()), rows, cols, nnz, csrRowOffsets, csrColInd,
        csrValues, when(csrRowOffsetsType, rt.0), when(csrColIndType, ct.0), when(idxBase, ib.0),
        when(valueType, dt.0))
    { csrRowOffsetsType: rt => itype_hip, csrColIndType: ct => itype_hip, idxBase: ib => base_hip,
      valueType: dt => dtype_hip });

getter!(hipsparseCscGet(spMatDescr: hipsparseSpMatDescr_t, rows: *mut i64, cols: *mut i64, nnz: *mut i64,
    cscColOffsets: *mut *mut c_void, cscRowInd: *mut *mut c_void, cscValues: *mut *mut c_void,
    cscColOffsetsType: IndexTypeOut, cscRowIndType: IndexTypeOut, idxBase: BaseOut, valueType: DataTypeOut)
    => rocsparse_csc_get(spmat(spMatDescr.cast()), rows, cols, nnz, cscColOffsets, cscRowInd, cscValues,
        when(cscColOffsetsType, ct.0), when(cscRowIndType, rt.0), when(idxBase, ib.0), when(valueType, dt.0))
    { cscColOffsetsType: ct => itype_hip, cscRowIndType: rt => itype_hip, idxBase: ib => base_hip,
      valueType: dt => dtype_hip });

getter!(hipsparseConstCscGet(spMatDescr: hipsparseConstSpMatDescr_t, rows: *mut i64, cols: *mut i64,
    nnz: *mut i64, cscColOffsets: *mut *const c_void, cscRowInd: *mut *const c_void, cscValues: *mut *const c_void,
    cscColOffsetsType: IndexTypeOut, cscRowIndType: IndexTypeOut, idxBase: BaseOut, valueType: DataTypeOut)
    => rocsparse_const_csc_get(const_spmat(spMatDescr.cast()), rows, cols, nnz, cscColOffsets, cscRowInd,
        cscValues, when(cscColOffsetsType, ct.0), when(cscRowIndType, rt.0), when(idxBase, ib.0),
        when(valueType, dt.0))
    { cscColOffsetsType: ct => itype_hip, cscRowIndType: rt => itype_hip, idxBase: ib => base_hip,
      valueType: dt => dtype_hip });

getter!(hipsparseSpMatGetFormat(spMatDescr: hipsparseConstSpMatDescr_t, format: *mut hipsparseFormat_t::Type)
    => rocsparse_spmat_get_format(const_spmat(spMatDescr.cast()), when(format, f.0))
    { format: f => format_hip });

getter!(hipsparseSpMatGetIndexBase(spMatDescr: hipsparseConstSpMatDescr_t, idxBase: BaseOut)
    => rocsparse_spmat_get_index_base(const_spmat(spMatDescr.cast()), when(idxBase, ib.0))
    { idxBase: ib => base_hip });

getter!(hipsparseDnVecGet(dnVecDescr: hipsparseDnVecDescr_t, size: *mut i64, values: *mut *mut c_void,
    valueType: DataTypeOut)
    => rocsparse_dnvec_get(dnVecDescr.cast(), size, values, when(valueType, dt.0))
    { valueType: dt => dtype_hip });

getter!(hipsparseConstDnVecGet(dnVecDescr: hipsparseConstDnVecDescr_t, size: *mut i64,
    values: *mut *const c_void, valueType: DataTypeOut)
    => rocsparse_const_dnvec_get(dnVecDescr.cast(), size, values, when(valueType, dt.0))
    { valueType: dt => dtype_hip });

getter!(hipsparseDnMatGet(dnMatDescr: hipsparseDnMatDescr_t, rows: *mut i64, cols: *mut i64, ld: *mut i64,
    values: *mut *mut c_void, valueType: DataTypeOut, order: *mut hipsparseOrder_t::Type)
    => rocsparse_dnmat_get(dnMatDescr.cast(), rows, cols, ld, values, when(valueType, dt.0), when(order, o.0))
    { valueType: dt => dtype_hip, order: o => order_hip });

getter!(hipsparseConstDnMatGet(dnMatDescr: hipsparseConstDnMatDescr_t, rows: *mut i64, cols: *mut i64,
    ld: *mut i64, values: *mut *const c_void, valueType: DataTypeOut, order: *mut hipsparseOrder_t::Type)
    => rocsparse_const_dnmat_get(dnMatDescr.cast(), rows, cols, ld, values, when(valueType, dt.0), when(order, o.0))
    { valueType: dt => dtype_hip, order: o => order_hip });
