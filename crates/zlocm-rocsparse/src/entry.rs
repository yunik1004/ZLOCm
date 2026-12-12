//! librocsparse's side of what every entry point shares (`zlocm_entry`): its return values, and implementations
//! returning `Result` (`Out`).

use std::ffi::{c_char, c_int};
use zlocm_rocsparse_sys::rocsparse_status_::*;

pub use zlocm_entry::FromC;

/// librocsparse, the library whose return values `Ret` gives.
pub struct Sparse;

/// A return type of librocsparse's entry points.
pub trait Ret: zlocm_entry::Ret<Sparse> {}
impl<R: zlocm_entry::Ret<Sparse>> Ret for R {}

// `rocsparse_status` and the enums `rocsparse_get_mat_*` return are `c_uint`.
impl zlocm_entry::Ret<Sparse> for u32 {
    fn unimplemented() -> Self {
        rocsparse_status_not_implemented
    }
    fn panicked() -> Self {
        rocsparse_status_internal_error
    }
    fn failure(&self) -> Option<i64> {
        (*self != rocsparse_status_success).then_some(i64::from(*self))
    }
}

impl zlocm_entry::Ret<Sparse> for *const c_char {
    fn unimplemented() -> Self {
        c"(zlocm: unimplemented)".as_ptr()
    }
}

impl zlocm_entry::Ret<Sparse> for () {
    fn unimplemented() -> Self {}
}

impl zlocm_entry::Ret<Sparse> for c_int {
    fn unimplemented() -> Self {
        0
    }
}

/// Runs an implemented entry point.
pub fn call<R: Ret>(name: &str, f: impl FnOnce() -> R) -> R {
    zlocm_entry::call::<Sparse, R>(name, f)
}

/// What an implementation returns, as its entry point returns it `R`: `R` itself, or `Result<(), status>`.
pub trait Out<R> {
    fn out(self) -> R;
}

impl<R> Out<R> for R {
    fn out(self) -> R {
        self
    }
}

impl Out<u32> for Result<(), u32> {
    fn out(self) -> u32 {
        self.err().unwrap_or(rocsparse_status_success)
    }
}
