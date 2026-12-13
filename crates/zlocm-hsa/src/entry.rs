//! What the entry points of libhsa-runtime64 return when a call panics (`zlocm_entry`): `HSA_STATUS_ERROR` for a
//! status (and `u32::MAX`-free zero for indexes and values, which ROCr's `CATCHRET` also returns as a default).

use zlocm_hsa_sys::*;

pub use zlocm_entry::FromC;

/// libhsa-runtime64.
pub struct Hsa;

/// A status (`hsa_status_t`) or a `uint32_t` index (`hsa_amd_signal_wait_any`): the same C type.
impl zlocm_entry::Ret<Hsa> for u32 {
    fn unimplemented() -> Self {
        HSA_STATUS_ERROR
    }
    fn failure(&self) -> Option<i64> {
        (*self != HSA_STATUS_SUCCESS && *self >= HSA_STATUS_ERROR).then_some(i64::from(*self))
    }
}

/// A signal value.
impl zlocm_entry::Ret<Hsa> for i64 {
    fn unimplemented() -> Self {
        0
    }
}

/// A queue index.
impl zlocm_entry::Ret<Hsa> for u64 {
    fn unimplemented() -> Self {
        0
    }
}

impl zlocm_entry::Ret<Hsa> for () {
    fn unimplemented() -> Self {}
}

/// Runs an implemented entry point.
pub fn call<R: zlocm_entry::Ret<Hsa>>(name: &str, f: impl FnOnce() -> R) -> R {
    zlocm_entry::call::<Hsa, R>(name, f)
}

/// An entry point zlocm does not implement: logged once.
#[allow(dead_code)]
pub fn unimplemented<R: zlocm_entry::Ret<Hsa>>(name: &str) -> R {
    zlocm_entry::unimplemented::<Hsa, R>(name)
}
