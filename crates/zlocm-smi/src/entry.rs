//! What the entry points of libamd_smi and librocm_smi64 return when a call panics (`zlocm_entry`), one marker type
//! per library: `AMDSMI_STATUS_INTERNAL_EXCEPTION` and `RSMI_STATUS_INTERNAL_EXCEPTION`. Every export is
//! implemented; an unimplemented one would return `AMDSMI_STATUS_NOT_SUPPORTED` / `RSMI_STATUS_NOT_YET_IMPLEMENTED`.

use zlocm_smi_sys::*;

pub use zlocm_entry::FromC;

/// libamd_smi.
pub struct AmdSmi;
/// librocm_smi64.
pub struct Rsmi;

impl zlocm_entry::Ret<AmdSmi> for amdsmi_status_t::Type {
    fn unimplemented() -> Self {
        amdsmi_status_t::AMDSMI_STATUS_NOT_SUPPORTED
    }
    fn panicked() -> Self {
        amdsmi_status_t::AMDSMI_STATUS_INTERNAL_EXCEPTION
    }
    fn failure(&self) -> Option<i64> {
        (*self != amdsmi_status_t::AMDSMI_STATUS_SUCCESS).then_some(i64::from(*self))
    }
}

impl zlocm_entry::Ret<AmdSmi> for () {
    fn unimplemented() -> Self {}
}

impl zlocm_entry::Ret<AmdSmi> for *const std::ffi::c_char {
    fn unimplemented() -> Self {
        c"UNKNOWN".as_ptr()
    }
}

impl zlocm_entry::Ret<Rsmi> for rsmi_status_t::Type {
    fn unimplemented() -> Self {
        rsmi_status_t::RSMI_STATUS_NOT_YET_IMPLEMENTED
    }
    fn panicked() -> Self {
        rsmi_status_t::RSMI_STATUS_INTERNAL_EXCEPTION
    }
    fn failure(&self) -> Option<i64> {
        (*self != rsmi_status_t::RSMI_STATUS_SUCCESS).then_some(i64::from(*self))
    }
}

/// In a library's implementing module: what `library_entry_points!` calls there besides the implementations, which are
/// `call` (an implemented entry point), `unimplemented` (one that is not; none is left) and `FromC`.
macro_rules! library_entry {
    ($lib:ty) => {
        pub use crate::entry::FromC;

        /// Runs an implemented entry point.
        pub fn call<R: zlocm_entry::Ret<$lib>>(name: &str, f: impl FnOnce() -> R) -> R {
            zlocm_entry::call::<$lib, R>(name, f)
        }

        /// An entry point zlocm does not implement: logged once.
        #[allow(dead_code)]
        pub fn unimplemented<R: zlocm_entry::Ret<$lib>>(name: &str) -> R {
            zlocm_entry::unimplemented::<$lib, R>(name)
        }
    };
}
