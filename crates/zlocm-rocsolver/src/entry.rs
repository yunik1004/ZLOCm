//! librocsolver's side of what every entry point shares (`zlocm_entry`): its return values.

use zlocm_rocsolver_sys::rocblas_status_::*;

pub use zlocm_entry::FromC;

/// librocsolver, the library whose return values `Ret` gives.
pub struct Solver;

/// A return type of librocsolver's entry points.
pub trait Ret: zlocm_entry::Ret<Solver> {}
impl<R: zlocm_entry::Ret<Solver>> Ret for R {}

// `rocblas_status` is `c_uint`.
impl zlocm_entry::Ret<Solver> for u32 {
    fn unimplemented() -> Self {
        rocblas_status_not_implemented
    }
    fn panicked() -> Self {
        rocblas_status_internal_error
    }
    fn failure(&self) -> Option<i64> {
        (*self != rocblas_status_success).then_some(i64::from(*self))
    }
}

/// Runs an implemented entry point (logged as rocSOLVER's logger does when one is active).
pub fn call<R: Ret>(name: &str, f: impl FnOnce() -> R) -> R {
    if name.starts_with("rocsolver_log_") || !crate::imp::aux::logging() {
        return zlocm_entry::call::<Solver, R>(name, f);
    }
    let start = std::time::Instant::now();
    let r = zlocm_entry::call::<Solver, R>(name, f);
    crate::imp::aux::log_call(name, start);
    r
}

/// An entry point zlocm does not implement: logged once (every time with `ZLOCM_LOG=trace`).
#[allow(dead_code)]
pub fn unimplemented<R: Ret>(name: &str) -> R {
    zlocm_entry::unimplemented::<Solver, R>(name)
}
