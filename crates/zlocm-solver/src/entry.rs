//! libhipsolver's side of what every entry point shares (`zlocm_entry`): its return values.

use zlocm_solver_sys::hipsolverStatus_t::*;

pub use zlocm_entry::FromC;

/// libhipsolver, the library whose return values `Ret` gives.
pub struct Solver;

/// A return type of libhipsolver's entry points.
pub trait Ret: zlocm_entry::Ret<Solver> {}
impl<R: zlocm_entry::Ret<Solver>> Ret for R {}

// `hipsolverStatus_t` is `c_uint`.
impl zlocm_entry::Ret<Solver> for u32 {
    fn unimplemented() -> Self {
        HIPSOLVER_STATUS_NOT_SUPPORTED
    }
    fn panicked() -> Self {
        HIPSOLVER_STATUS_INTERNAL_ERROR
    }
    fn failure(&self) -> Option<i64> {
        (*self != HIPSOLVER_STATUS_SUCCESS).then_some(i64::from(*self))
    }
}

/// Runs an implemented entry point.
pub fn call<R: Ret>(name: &str, f: impl FnOnce() -> R) -> R {
    zlocm_entry::call::<Solver, R>(name, f)
}

/// An entry point zlocm does not implement: `solver_entry_points!` makes none, as every export is implemented.
#[allow(dead_code)]
pub fn unimplemented<R: Ret>(name: &str) -> R {
    zlocm_entry::unimplemented::<Solver, R>(name)
}
