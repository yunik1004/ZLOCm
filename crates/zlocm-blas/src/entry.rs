//! libhipblas's and libhipblaslt's side of what every entry point shares (`zlocm_entry`): their return values.

use zlocm_blas_sys::hipblasStatus_t::*;

pub use zlocm_entry::FromC;

/// libhipblas and libhipblaslt, the libraries whose return values `Ret` gives.
pub struct Blas;

/// A return type of libhipblas's and libhipblaslt's entry points.
pub trait Ret: zlocm_entry::Ret<Blas> {}
impl<R: zlocm_entry::Ret<Blas>> Ret for R {}

// `hipblasStatus_t` is `c_uint`.
impl zlocm_entry::Ret<Blas> for u32 {
    fn unimplemented() -> Self {
        HIPBLAS_STATUS_NOT_SUPPORTED
    }
    fn panicked() -> Self {
        HIPBLAS_STATUS_INTERNAL_ERROR
    }
    fn failure(&self) -> Option<i64> {
        (*self != HIPBLAS_STATUS_SUCCESS).then_some(i64::from(*self))
    }
}

impl zlocm_entry::Ret<Blas> for *const std::ffi::c_char {
    fn unimplemented() -> Self {
        c"(zlocm: unimplemented)".as_ptr()
    }
}

impl zlocm_entry::Ret<Blas> for () {
    fn unimplemented() -> Self {}
}

impl zlocm_entry::Ret<Blas> for std::ffi::c_int {
    fn unimplemented() -> Self {
        0
    }
}

impl zlocm_entry::Ret<Blas> for usize {
    fn unimplemented() -> Self {
        0
    }
}

impl zlocm_entry::Ret<Blas> for f64 {
    fn unimplemented() -> Self {
        0.0
    }
}

/// Runs an implemented entry point.
pub fn call<R: Ret>(name: &str, f: impl FnOnce() -> R) -> R {
    zlocm_entry::call::<Blas, R>(name, f)
}

/// An entry point zlocm does not implement yet: logged once (every time with `ZLOCM_LOG=trace`). The stubs
/// `blas_entry_points!` makes for exports it is not given call it; there are none now.
#[allow(dead_code)]
pub fn unimplemented<R: Ret>(name: &str) -> R {
    zlocm_entry::unimplemented::<Blas, R>(name)
}
