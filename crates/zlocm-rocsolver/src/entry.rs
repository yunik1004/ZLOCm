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

/// Runs an implemented entry point in the HIP device's context (`zlocm_kernels::device::entry`).
pub fn call<R: Ret>(name: &str, f: impl FnOnce() -> R) -> R {
    zlocm_entry::call::<Solver, R>(name, || zlocm_kernels::device::entry(f))
}

/// A scalar argument of a typed function as rocSOLVER's logger prints it.
pub trait LogArg {
    fn log_arg(self) -> crate::log::Arg;
}
macro_rules! log_int {
    ($($t:ty),*) => {$(
        impl LogArg for $t {
            fn log_arg(self) -> crate::log::Arg {
                crate::log::Arg::Int(self as i64)
            }
        }
    )*};
}
log_int!(i32, i64, u32, u16, usize);
impl LogArg for f32 {
    fn log_arg(self) -> crate::log::Arg {
        crate::log::Arg::Single(self)
    }
}
impl LogArg for f64 {
    fn log_arg(self) -> crate::log::Arg {
        crate::log::Arg::Real(self)
    }
}
impl<T> LogArg for *mut T {
    fn log_arg(self) -> crate::log::Arg {
        crate::log::Arg::Ptr(self as usize)
    }
}
impl<T> LogArg for *const T {
    fn log_arg(self) -> crate::log::Arg {
        crate::log::Arg::Ptr(self as usize)
    }
}

/// [`call`] of a typed function, logged as rocSOLVER's ROCSOLVER_ENTER_TOP logs it when a logger is active, with
/// `args` its scalar arguments named.
pub fn call_logged<const N: usize>(
    name: &str,
    args: impl FnOnce() -> [crate::log::Named; N],
    f: impl FnOnce() -> u32,
) -> u32 {
    if !crate::log::enabled() {
        return call(name, f);
    }
    let args = args();
    let Some(c) = crate::log::enter(name, &args) else { return call(name, f) };
    let r = call(name, f);
    crate::log::exit(c, r == rocblas_status_success && !size_query(&args));
    r
}

/// Whether the call's handle queries workspace sizes (its routine returns before its template).
fn size_query(args: &[crate::log::Named]) -> bool {
    let Some(&(_, _, crate::log::Arg::Ptr(h))) = args.iter().find(|a| a.0 == "handle") else { return false };
    let Ok(rb) = crate::rocblas::rocblas() else { return false };
    // SAFETY: rocBLAS's function on the caller's handle.
    h != 0 && unsafe { (rb.rocblas_is_device_memory_size_query)(h as zlocm_rocsolver_sys::rocblas_handle) }
}

/// An entry point zlocm does not implement: logged once (every time with `ZLOCM_LOG=trace`).
#[allow(dead_code)]
pub fn unimplemented<R: Ret>(name: &str) -> R {
    zlocm_entry::unimplemented::<Solver, R>(name)
}
