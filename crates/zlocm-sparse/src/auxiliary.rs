//! hipSPARSE's own auxiliary functions: its version and status strings, copying a matrix descriptor, and the info
//! objects and HYB matrices cuSPARSE 12 no longer has, which are zlocm's (`Pivot`, `Gemm2`, `Hyb`).
#![allow(non_snake_case, clippy::missing_safety_doc)]

use crate::nv::{self, Status, check, ensure, nv};
use std::ffi::{c_char, c_int};
use zlocm_cuda::CUdeviceptr;
use zlocm_rocsparse_sys::cusparse::libraryPropertyType_t::*;
use zlocm_sparse_sys::hipsparseStatus_t::*;
use zlocm_sparse_sys::*;

/// hipSPARSE's version (ROCm 7.2.4's, `hipsparse-version.h`): 4.2.0, and its git revision.
const VERSION: (c_int, c_int, c_int) = (4, 2, 0);
const REVISION: &str = "dabb6df2b9";

pub unsafe fn hipsparseGetVersion(handle: hipsparseHandle_t, version: *mut c_int) -> Status {
    if handle.is_null() {
        return HIPSPARSE_STATUS_NOT_INITIALIZED;
    }
    if version.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    // SAFETY: the caller's int.
    unsafe { *version = VERSION.0 * 100000 + VERSION.1 * 100 + VERSION.2 };
    HIPSPARSE_STATUS_SUCCESS
}

/// hipSPARSE's revision and, where ROCm's names rocSPARSE's, cuSPARSE's version: "dabb6df2b9 (cuSPARSE 12.7.3)".
pub unsafe fn hipsparseGetGitRevision(handle: hipsparseHandle_t, rev: *mut c_char) -> Status {
    if handle.is_null() {
        return HIPSPARSE_STATUS_NOT_INITIALIZED;
    }
    if rev.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let nv = or_return!(nv());
    let mut v = [0; 3];
    for (p, out) in [MAJOR_VERSION, MINOR_VERSION, PATCH_LEVEL].into_iter().zip(&mut v) {
        // SAFETY: writes the property.
        or_return!(check(unsafe { nv.api.cusparseGetProperty(p, out) }));
    }
    let text = format!("{REVISION} (cuSPARSE {}.{}.{})\0", v[0], v[1], v[2]);
    // SAFETY: the caller's buffer, which ROCm's hipSPARSE fills with up to 256 bytes.
    unsafe { std::ptr::copy_nonoverlapping(text.as_ptr().cast(), rev, text.len().min(256)) };
    HIPSPARSE_STATUS_SUCCESS
}

/// rocSPARSE's name and description of each hipSPARSE status, as ROCm's hipSPARSE returns them.
fn status_text(status: Status) -> (&'static std::ffi::CStr, &'static std::ffi::CStr) {
    match status {
        HIPSPARSE_STATUS_SUCCESS => (c"rocsparse_status_success", c"rocsparse operation was successful"),
        HIPSPARSE_STATUS_NOT_INITIALIZED => {
            (c"rocsparse_status_not_initialized", c"descriptor has not been initialized")
        }
        HIPSPARSE_STATUS_ALLOC_FAILED => (c"rocsparse_status_memory_error", c"failed memory allocation, copy, dealloc"),
        HIPSPARSE_STATUS_INVALID_VALUE => (c"rocsparse_status_invalid_value", c"invalid value parameter"),
        HIPSPARSE_STATUS_ARCH_MISMATCH => (c"rocsparse_status_arch_mismatch", c"device arch is not supported"),
        HIPSPARSE_STATUS_ZERO_PIVOT => (c"rocsparse_status_zero_pivot", c"encountered zero pivot"),
        HIPSPARSE_STATUS_NOT_SUPPORTED => (c"rocsparse_status_not_implemented", c"function is not implemented"),
        HIPSPARSE_STATUS_MAPPING_ERROR
        | HIPSPARSE_STATUS_EXECUTION_FAILED
        | HIPSPARSE_STATUS_INTERNAL_ERROR
        | HIPSPARSE_STATUS_MATRIX_TYPE_NOT_SUPPORTED
        | HIPSPARSE_STATUS_INSUFFICIENT_RESOURCES => {
            (c"rocsparse_status_internal_error", c"other internal library failure")
        }
        _ => (c"Unrecognized status code", c"Unrecognized status code"),
    }
}

pub fn hipsparseGetErrorName(status: Status) -> *const c_char {
    status_text(status).0.as_ptr()
}

pub fn hipsparseGetErrorString(status: Status) -> *const c_char {
    status_text(status).1.as_ptr()
}

pub unsafe fn hipsparseCopyMatDescr(dest: hipsparseMatDescr_t, src: hipsparseMatDescr_t) -> Status {
    let nv = or_return!(nv());
    or_return!(ensure(!dest.is_null() && !src.is_null()));
    let (d, s) = (dest.cast(), src.cast());
    // SAFETY: two cuSPARSE matrix descriptors.
    unsafe {
        let api = &nv.api;
        or_return!(check(api.cusparseSetMatType(d, api.cusparseGetMatType(s))));
        or_return!(check(api.cusparseSetMatFillMode(d, api.cusparseGetMatFillMode(s))));
        or_return!(check(api.cusparseSetMatDiagType(d, api.cusparseGetMatDiagType(s))));
        nv::status(check(api.cusparseSetMatIndexBase(d, api.cusparseGetMatIndexBase(s))))
    }
}

/// A `csrsv2Info_t` or `csrsm2Info_t`: the first zero pivot the analysis found, in device memory (`i32::MAX` for
/// none), allocated by the first analysis.
#[derive(Default)]
pub struct Pivot {
    pub dev: CUdeviceptr,
}

impl Drop for Pivot {
    fn drop(&mut self) {
        nv::free(self.dev);
    }
}

/// A `csrgemm2Info_t`: whether the product (alpha given) and the sum (beta given) are computed, as
/// `csrgemm2_bufferSizeExt` found.
#[derive(Default)]
pub struct Gemm2 {
    pub mul: bool,
    pub add: bool,
}

/// A HYB matrix: an ELL part (column-major `m` x `width`, column -1 for padding) and a COO part whose row `i` holds
/// its entries `coo_ptr[i]..coo_ptr[i + 1]`, all indices zero-based; in device memory.
#[derive(Default)]
pub struct Hyb {
    pub m: i32,
    pub n: i32,
    pub width: i32,
    pub coo_nnz: i32,
    pub ell_val: CUdeviceptr,
    pub ell_col: CUdeviceptr,
    pub coo_ptr: CUdeviceptr,
    pub coo_val: CUdeviceptr,
    pub coo_row: CUdeviceptr,
    pub coo_col: CUdeviceptr,
}

impl Hyb {
    /// Frees the matrix's arrays.
    pub fn clear(&mut self) {
        for p in [self.ell_val, self.ell_col, self.coo_ptr, self.coo_val, self.coo_row, self.coo_col] {
            nv::free(p);
        }
        // The old value's arrays are freed: forgotten, not dropped (which would clear it again).
        std::mem::forget(std::mem::take(self));
    }
}

impl Drop for Hyb {
    fn drop(&mut self) {
        self.clear();
    }
}

/// Writes a new boxed `T` to `out`.
unsafe fn create<T: Default, P>(out: *mut *mut P) -> Status {
    if out.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    // SAFETY: the caller's pointer.
    unsafe { *out = Box::into_raw(Box::<T>::default()).cast() };
    HIPSPARSE_STATUS_SUCCESS
}

/// Frees what `create` made; nothing for null.
unsafe fn destroy<T, P>(p: *mut P) -> Status {
    if !p.is_null() {
        // SAFETY: made by `create::<T>`.
        drop(unsafe { Box::from_raw(p.cast::<T>()) });
    }
    HIPSPARSE_STATUS_SUCCESS
}

/// The object behind a handle `create::<T>` made.
pub unsafe fn object<'a, T, P>(p: *mut P) -> Result<&'a mut T, Status> {
    // SAFETY: the caller's: made by `create::<T>` and not used elsewhere during the call.
    unsafe { p.cast::<T>().as_mut() }.ok_or(HIPSPARSE_STATUS_INVALID_VALUE)
}

pub unsafe fn hipsparseCreateCsrsv2Info(info: *mut csrsv2Info_t) -> Status {
    unsafe { create::<Pivot, _>(info) }
}

pub unsafe fn hipsparseDestroyCsrsv2Info(info: csrsv2Info_t) -> Status {
    unsafe { destroy::<Pivot, _>(info) }
}

pub unsafe fn hipsparseCreateCsrsm2Info(info: *mut csrsm2Info_t) -> Status {
    unsafe { create::<Pivot, _>(info) }
}

pub unsafe fn hipsparseDestroyCsrsm2Info(info: csrsm2Info_t) -> Status {
    unsafe { destroy::<Pivot, _>(info) }
}

pub unsafe fn hipsparseCreateCsrgemm2Info(info: *mut csrgemm2Info_t) -> Status {
    unsafe { create::<Gemm2, _>(info) }
}

pub unsafe fn hipsparseDestroyCsrgemm2Info(info: csrgemm2Info_t) -> Status {
    unsafe { destroy::<Gemm2, _>(info) }
}

pub unsafe fn hipsparseCreateHybMat(hybA: *mut hipsparseHybMat_t) -> Status {
    unsafe { create::<Hyb, _>(hybA) }
}

pub unsafe fn hipsparseDestroyHybMat(hybA: hipsparseHybMat_t) -> Status {
    unsafe { destroy::<Hyb, _>(hybA) }
}
