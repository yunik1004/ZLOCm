//! Implemented entry points, with the generated signatures. HIP handles map one to one onto CUDA's: a device
//! pointer is a `CUdeviceptr`, a `hipStream_t` a `CUstream` (null and `hipStreamPerThread` = 2 have the same
//! meaning in both), a `hipEvent_t` a `CUevent`. CUDA error codes are HIP's (HIP took them over), so they pass
//! through unchanged.
#![allow(non_snake_case, non_upper_case_globals, clippy::missing_safety_doc, clippy::too_many_arguments)]

mod arrays;
mod context;
mod copy;
pub(crate) mod ctx;
mod device;
mod errors;
mod extmem;
mod graph;
mod launch;
mod link;
mod memory;
mod stream;
mod vmm;

pub use arrays::*;
pub use context::*;
pub use copy::*;
pub use device::*;
pub use extmem::*;
pub use graph::*;
pub use launch::*;
pub use link::*;
pub use memory::*;
pub use stream::*;
pub use vmm::*;

use std::ffi::{c_char, c_int};
use zlocm_hip_sys::{hipError_t, hipErrorInvalidValue, hipSuccess};

/// HIP version this library stands in for: ROCm 7.2.4's `HIP_VERSION` (7 * 10^7 + 2 * 10^5 + 53211).
const HIP_VERSION: c_int = 70_253_211;

/// The name of a HIP API id of the tracing interface (`hip_api_id_t`), `unknown` for another number: as ROCm's
/// `hip_prof_str.h` names them.
pub unsafe fn hipApiName(id: u32) -> *const c_char {
    static NAMES: std::sync::OnceLock<std::collections::HashMap<u32, std::ffi::CString>> = std::sync::OnceLock::new();
    let names = NAMES.get_or_init(|| {
        include_str!("../../../zlocm-hip-sys/api-names.txt")
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let (id, name) = l.split_once(' ')?;
                Some((id.parse().ok()?, std::ffi::CString::new(name).ok()?))
            })
            .collect()
    });
    names.get(&id).map_or(c"unknown".as_ptr(), |n| n.as_ptr())
}

pub unsafe fn hipGetErrorName(e: hipError_t) -> *const c_char {
    errors::error_name(e).unwrap_or(c"hipErrorUnknown").as_ptr()
}

pub unsafe fn hipGetErrorString(e: hipError_t) -> *const c_char {
    unsafe { hipGetErrorName(e) }
}

pub unsafe fn hipGetLastError() -> hipError_t {
    crate::entry::take_last_error()
}

/// The same as `hipGetLastError`: the error of the thread's last failed call, which this resets.
pub unsafe fn hipExtGetLastError() -> hipError_t {
    crate::entry::take_last_error()
}

pub unsafe fn hipPeekAtLastError() -> hipError_t {
    crate::entry::peek_last_error()
}

pub unsafe fn hipRuntimeGetVersion(v: *mut c_int) -> hipError_t {
    if v.is_null() {
        return hipErrorInvalidValue;
    }
    unsafe { v.write(HIP_VERSION) };
    hipSuccess
}

pub unsafe fn hipDriverGetVersion(v: *mut c_int) -> hipError_t {
    unsafe { hipRuntimeGetVersion(v) }
}

#[cfg(test)]
#[path = "../../../../tests/unit/zlocm-hip/imp.rs"]
mod tests;
