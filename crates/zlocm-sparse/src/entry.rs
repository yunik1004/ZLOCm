//! libhipsparse's side of what every entry point shares (`zlocm_entry`): its return values.

use zlocm_sparse_sys::hipsparseStatus_t::*;

pub use zlocm_entry::FromC;

/// libhipsparse, the library whose return values `Ret` gives.
pub struct Sparse;

/// A return type of libhipsparse's entry points.
pub trait Ret: zlocm_entry::Ret<Sparse> {}
impl<R: zlocm_entry::Ret<Sparse>> Ret for R {}

// `hipsparseStatus_t` is `c_uint`.
impl zlocm_entry::Ret<Sparse> for u32 {
    fn unimplemented() -> Self {
        HIPSPARSE_STATUS_NOT_SUPPORTED
    }
    fn panicked() -> Self {
        HIPSPARSE_STATUS_INTERNAL_ERROR
    }
    fn failure(&self) -> Option<i64> {
        (*self != HIPSPARSE_STATUS_SUCCESS).then_some(i64::from(*self))
    }
}

impl zlocm_entry::Ret<Sparse> for *const std::ffi::c_char {
    fn unimplemented() -> Self {
        c"(zlocm: unimplemented)".as_ptr()
    }
}

/// Runs an implemented entry point.
pub fn call<R: Ret>(name: &str, f: impl FnOnce() -> R) -> R {
    zlocm_entry::call::<Sparse, R>(name, f)
}

/// An entry point zlocm does not implement: logged once (every time with `ZLOCM_LOG=trace`). The stubs
/// `sparse_entry_points!` makes for exports it is not given call it; there are none.
#[allow(dead_code)]
pub fn unimplemented<R: Ret>(name: &str) -> R {
    zlocm_entry::unimplemented::<Sparse, R>(name)
}
