//! libhipsolver's side of what every entry point shares (`zlocm_entry`): its return values.

use zlocm_solver_sys::hipsolverStatus_t::*;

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

/// Runs an implemented entry point in the HIP device's context (`zlocm_kernels::device::entry`).
pub fn call<R: Ret>(name: &str, f: impl FnOnce() -> R) -> R {
    zlocm_entry::call::<Solver, R>(name, || zlocm_kernels::device::entry(f))
}

/// The context each handle was made in (its address to the context), current for the calls on it.
pub static HANDLES: zlocm_kernels::device::Owners = zlocm_kernels::device::Owners::new();

/// Runs an implemented entry point on a handle (its first argument, by address): in the HIP device's context, or the
/// context the handle was made in if it is one of [`HANDLES`].
pub fn call_on<R: Ret>(name: &str, handle: *const std::ffi::c_void, f: impl FnOnce() -> R) -> R {
    zlocm_entry::call::<Solver, R>(name, || {
        zlocm_kernels::device::entry(|| {
            // A handle whose context cannot be made current runs in the HIP device's, and fails there if it must.
            let _ = HANDLES.bind(handle);
            f()
        })
    })
}

/// The address a `handle` argument passes ([`call_on`]): its value, a pointer.
pub trait HandleArg {
    fn address(&self) -> *const std::ffi::c_void;
}

impl<T> HandleArg for *mut T {
    fn address(&self) -> *const std::ffi::c_void {
        self.cast()
    }
}

impl<T> HandleArg for *const T {
    fn address(&self) -> *const std::ffi::c_void {
        self.cast()
    }
}

/// An argument as the implementation takes it: itself, or a `const` pointer as a `mut` one (hipsolverDn functions
/// declare `const` what the regular functions they call take as `mut`, as AMD's hipSOLVER casts it).
pub trait Arg<T> {
    fn arg(self) -> T;
}

impl<T> Arg<T> for T {
    fn arg(self) -> T {
        self
    }
}

impl<T> Arg<*mut T> for *const T {
    fn arg(self) -> *mut T {
        self.cast_mut()
    }
}

/// An entry point zlocm does not implement: `solver_entry_points!` makes none, as every export is implemented.
#[allow(dead_code)]
pub fn unimplemented<R: Ret>(name: &str) -> R {
    zlocm_entry::unimplemented::<Solver, R>(name)
}
