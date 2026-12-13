//! libMIOpen's side of what every entry point shares (`zlocm_entry`): its return values, and the `Result` the
//! implementations work in.

use zlocm_dnn_sys::miopenStatus_t::*;

pub use zlocm_entry::FromC;

/// A `miopenStatus_t`.
pub type Status = u32;

/// What an implementation returns: a value, or the failure status.
pub type R<T = ()> = Result<T, Status>;

/// libMIOpen, the library whose return values `Ret` gives.
pub struct Dnn;

/// A return type of libMIOpen's entry points.
pub trait Ret: zlocm_entry::Ret<Dnn> {}
impl<R: zlocm_entry::Ret<Dnn>> Ret for R {}

// `miopenStatus_t` is `c_uint`.
impl zlocm_entry::Ret<Dnn> for u32 {
    fn unimplemented() -> Self {
        miopenStatusNotImplemented
    }
    fn panicked() -> Self {
        miopenStatusInternalError
    }
    fn failure(&self) -> Option<i64> {
        (*self != miopenStatusSuccess).then_some(i64::from(*self))
    }
}

impl zlocm_entry::Ret<Dnn> for *const std::ffi::c_char {
    fn unimplemented() -> Self {
        c"(zlocm: unimplemented)".as_ptr()
    }
}

impl zlocm_entry::Ret<Dnn> for std::ffi::c_int {
    fn unimplemented() -> Self {
        miopenStatusNotImplemented as std::ffi::c_int
    }
}

/// Runs an implemented entry point in the HIP device's context (`zlocm_kernels::device::entry`).
pub fn call<R: Ret>(name: &str, f: impl FnOnce() -> R) -> R {
    zlocm_entry::call::<Dnn, R>(name, || zlocm_kernels::device::entry(f))
}

/// An entry point zlocm does not implement: logged once (every time with `ZLOCM_LOG=trace`). The stubs
/// `dnn_entry_points!` makes for exports it is not given call it; there are none.
#[allow(dead_code)]
pub fn unimplemented<R: Ret>(name: &str) -> R {
    zlocm_entry::unimplemented::<Dnn, R>(name)
}

/// The status of an implementation's result.
pub fn status(r: R) -> Status {
    match r {
        Ok(()) => miopenStatusSuccess,
        Err(s) => s,
    }
}

/// `miopenStatusBadParm`, the status of a null or wrong argument.
pub const BAD_PARM: Status = miopenStatusBadParm;

/// Fails with `miopenStatusBadParm` unless `c`; logs `what` with `ZLOCM_LOG=trace`.
pub fn check(c: bool, what: &str) -> R {
    if c {
        Ok(())
    } else {
        if zlocm_entry::tracing() {
            eprintln!("zlocm: MIOpen: {what}");
        }
        Err(BAD_PARM)
    }
}

/// `p`'s value, or `miopenStatusBadParm` when it is null, with MIOpen's "Dereferencing nullptr" error printed
/// (`miopen::deref`).
pub fn deref<T>(p: Option<T>) -> R<T> {
    p.ok_or_else(crate::errors::null)
}
