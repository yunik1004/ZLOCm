//! cuSPARSE: loaded once (`zlocm_entry::open_nvidia`), its statuses as rocSPARSE's, and its descriptors made from
//! rocSPARSE's arguments for one call.

use crate::core::*;
use std::sync::OnceLock;
pub use zlocm_rocsparse_sys::cusparse::*;

/// cuSPARSE, loaded once; `Err` says why it could not be.
pub fn lib() -> std::result::Result<&'static Cusparse, &'static str> {
    static LIB: OnceLock<std::result::Result<Cusparse, String>> = OnceLock::new();
    LIB.get_or_init(|| {
        let lib = zlocm_entry::open_nvidia("libcusparse.so.12")?;
        // SAFETY: cuSPARSE's functions have the generated signatures.
        unsafe { Cusparse::from_library(lib) }.map_err(|e| format!("libcusparse.so.12: {e}"))
    })
    .as_ref()
    .map_err(String::as_str)
}

/// cuSPARSE, or `INTERNAL_ERROR` (logged once) when it cannot be loaded.
pub fn cusparse() -> Result<&'static Cusparse> {
    lib().map_err(|e| {
        zlocm_entry::warn_once(e);
        INTERNAL_ERROR
    })
}

/// A cuSPARSE status as rocSPARSE's.
pub fn check(s: cusparseStatus_t::Type) -> Result {
    use cusparseStatus_t::*;
    match s {
        CUSPARSE_STATUS_SUCCESS => Ok(()),
        CUSPARSE_STATUS_NOT_INITIALIZED => Err(INVALID_HANDLE),
        CUSPARSE_STATUS_ALLOC_FAILED | CUSPARSE_STATUS_INSUFFICIENT_RESOURCES => Err(MEMORY_ERROR),
        CUSPARSE_STATUS_INVALID_VALUE => Err(INVALID_VALUE),
        CUSPARSE_STATUS_ARCH_MISMATCH => Err(ARCH_MISMATCH),
        CUSPARSE_STATUS_ZERO_PIVOT => Err(ZERO_PIVOT),
        CUSPARSE_STATUS_NOT_SUPPORTED => Err(NOT_IMPLEMENTED),
        _ => Err(INTERNAL_ERROR),
    }
}

/// Calls cuSPARSE's function `f` with the arguments, checking its status: `nv!(cusparseSetStream(h, s))`.
macro_rules! nv {
    ($f:ident($($a:expr),* $(,)?)) => {{
        let lib = $crate::nv::cusparse()?;
        // SAFETY: the arguments are valid for the call, as the caller checked or rocSPARSE's API requires.
        $crate::nv::check(unsafe { (lib.$f)($($a),*) })
    }};
}
pub(crate) use nv;

/// A rocSPARSE operation as cuSPARSE's.
pub fn op(trans: u32) -> Result<cusparseOperation_t::Type> {
    use zlocm_rocsparse_sys::rocsparse_operation_::*;
    Ok(match trans {
        rocsparse_operation_none => cusparseOperation_t::CUSPARSE_OPERATION_NON_TRANSPOSE,
        rocsparse_operation_transpose => cusparseOperation_t::CUSPARSE_OPERATION_TRANSPOSE,
        rocsparse_operation_conjugate_transpose => cusparseOperation_t::CUSPARSE_OPERATION_CONJUGATE_TRANSPOSE,
        _ => return Err(INVALID_VALUE),
    })
}

/// A rocSPARSE direction as cuSPARSE's.
pub fn dir(d: u32) -> Result<cusparseDirection_t::Type> {
    use zlocm_rocsparse_sys::rocsparse_direction_::*;
    Ok(match d {
        rocsparse_direction_row => cusparseDirection_t::CUSPARSE_DIRECTION_ROW,
        rocsparse_direction_column => cusparseDirection_t::CUSPARSE_DIRECTION_COLUMN,
        _ => return Err(INVALID_VALUE),
    })
}

/// A cuSPARSE legacy matrix descriptor, destroyed when dropped.
pub struct MatDescr(pub cusparseMatDescr_t);

impl MatDescr {
    /// A general matrix with rocSPARSE's descriptor's base, fill and diagonal (cuSPARSE's legacy functions take
    /// the general type for triangular solves and factorizations).
    pub fn new(base: u32, fill: u32, diag: u32, mtype: u32) -> Result<Self> {
        let mut d = std::ptr::null_mut();
        nv!(cusparseCreateMatDescr(&mut d))?;
        let m = Self(d);
        nv!(cusparseSetMatIndexBase(d, base))?;
        nv!(cusparseSetMatFillMode(d, fill))?;
        nv!(cusparseSetMatDiagType(d, diag))?;
        nv!(cusparseSetMatType(d, mtype))?;
        Ok(m)
    }

    /// A general matrix with `base`.
    pub fn general(base: u32) -> Result<Self> {
        Self::new(base, 0, 0, 0)
    }
}

impl Drop for MatDescr {
    fn drop(&mut self) {
        if let Ok(lib) = lib() {
            // SAFETY: a descriptor this value made.
            unsafe { (lib.cusparseDestroyMatDescr)(self.0) };
        }
    }
}

/// A cuSPARSE generic sparse matrix descriptor, destroyed when dropped.
pub struct SpMat(pub cusparseSpMatDescr_t);

impl Drop for SpMat {
    fn drop(&mut self) {
        if let Ok(lib) = lib() {
            // SAFETY: a descriptor this value made.
            unsafe { (lib.cusparseDestroySpMat)(self.0) };
        }
    }
}

/// A cuSPARSE dense vector descriptor, destroyed when dropped.
pub struct DnVec(pub cusparseDnVecDescr_t);

impl Drop for DnVec {
    fn drop(&mut self) {
        if let Ok(lib) = lib() {
            // SAFETY: a descriptor this value made.
            unsafe { (lib.cusparseDestroyDnVec)(self.0) };
        }
    }
}

/// A cuSPARSE dense matrix descriptor, destroyed when dropped.
pub struct DnMat(pub cusparseDnMatDescr_t);

impl Drop for DnMat {
    fn drop(&mut self) {
        if let Ok(lib) = lib() {
            // SAFETY: a descriptor this value made.
            unsafe { (lib.cusparseDestroyDnMat)(self.0) };
        }
    }
}

/// A cuSPARSE sparse vector descriptor, destroyed when dropped.
pub struct SpVec(pub cusparseSpVecDescr_t);

impl Drop for SpVec {
    fn drop(&mut self) {
        if let Ok(lib) = lib() {
            // SAFETY: a descriptor this value made.
            unsafe { (lib.cusparseDestroySpVec)(self.0) };
        }
    }
}

/// `cusparseIndexType_t` of a rocSPARSE index type.
pub fn index_type(t: u32) -> Result<cusparseIndexType_t::Type> {
    use zlocm_rocsparse_sys::rocsparse_indextype_::*;
    Ok(match t {
        rocsparse_indextype_u16 => cusparseIndexType_t::CUSPARSE_INDEX_16U,
        rocsparse_indextype_i32 => cusparseIndexType_t::CUSPARSE_INDEX_32I,
        rocsparse_indextype_i64 => cusparseIndexType_t::CUSPARSE_INDEX_64I,
        _ => return Err(INVALID_VALUE),
    })
}

/// `cudaDataType` of a rocSPARSE data type.
pub fn data_type(t: u32) -> Result<u32> {
    use zlocm_rocsparse_sys::rocsparse_datatype_::*;
    Ok(match t {
        rocsparse_datatype_f16_r => 2,
        rocsparse_datatype_f32_r => 0,
        rocsparse_datatype_f64_r => 1,
        rocsparse_datatype_f32_c => 4,
        rocsparse_datatype_f64_c => 5,
        rocsparse_datatype_i8_r => 3,
        rocsparse_datatype_u8_r => 8,
        rocsparse_datatype_i32_r => 10,
        rocsparse_datatype_u32_r => 11,
        rocsparse_datatype_bf16_r => 14,
        _ => return Err(INVALID_VALUE),
    })
}
