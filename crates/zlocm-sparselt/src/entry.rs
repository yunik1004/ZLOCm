//! libhipsparselt's side of what every entry point shares (`zlocm_entry`): its return values.

use zlocm_sparse_sys::hipsparseStatus_t::*;

pub use zlocm_entry::FromC;

/// libhipsparselt, the library whose return values `Ret` gives.
pub struct SparseLt;

/// A return type of libhipsparselt's entry points.
pub trait Ret: zlocm_entry::Ret<SparseLt> {}
impl<R: zlocm_entry::Ret<SparseLt>> Ret for R {}

// `hipsparseStatus_t` is `c_uint`.
impl zlocm_entry::Ret<SparseLt> for u32 {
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

impl zlocm_entry::Ret<SparseLt> for () {
    fn unimplemented() -> Self {}
}

/// Runs an implemented entry point in the HIP device's context (`zlocm_kernels::device::entry`).
pub fn call<R: Ret>(name: &str, f: impl FnOnce() -> R) -> R {
    zlocm_entry::call::<SparseLt, R>(name, || zlocm_kernels::device::entry(f))
}

/// The context each handle was made in (its address to the context), current for the calls on it.
pub static HANDLES: zlocm_kernels::device::Owners = zlocm_kernels::device::Owners::new();

/// Runs an implemented entry point on a handle (its first argument, by address): in the HIP device's context, or the
/// context the handle was made in if it is one of [`HANDLES`].
pub fn call_on<R: Ret>(name: &str, handle: *const std::ffi::c_void, f: impl FnOnce() -> R) -> R {
    zlocm_entry::call::<SparseLt, R>(name, || {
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

/// A handle passed by value (`hipsparseLtGetGitRevision`'s), whose address is none the library knows.
impl HandleArg for zlocm_sparse_sys::hipsparseLtHandle_t {
    fn address(&self) -> *const std::ffi::c_void {
        std::ptr::null()
    }
}

/// An entry point zlocm does not implement: logged once (every time with `ZLOCM_LOG=trace`). The stubs
/// `sparse_entry_points!` makes for exports it is not given call it; there are none.
#[allow(dead_code)]
pub fn unimplemented<R: Ret>(name: &str) -> R {
    zlocm_entry::unimplemented::<SparseLt, R>(name)
}
