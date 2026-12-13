//! Implemented entry points, with the generated signatures. HIP handles map one to one onto CUDA's: a device
//! pointer is a `CUdeviceptr`, a `hipStream_t` a `CUstream` (null and `hipStreamPerThread` = 2 have the same
//! meaning in both), a `hipEvent_t` a `CUevent`. CUDA error codes are HIP's (HIP took them over), so they pass
//! through unchanged.
#![allow(non_snake_case, non_upper_case_globals, clippy::missing_safety_doc, clippy::too_many_arguments)]

mod arrays;
pub(crate) mod capture;
mod compat;
mod context;
mod conv;
mod copy;
pub(crate) mod ctx;
pub(crate) mod cumask;
pub(crate) mod device;
mod errors;
mod execution;
mod extmem;
pub(crate) mod graph;
pub(crate) mod graph_resources;
pub(crate) mod graphmem;
mod launch;
mod link;
pub(crate) mod memory;
mod reset;
#[cfg(target_os = "linux")]
mod storage;
mod stream;
pub(crate) mod texture;
mod vmm;
mod wait;

pub use arrays::*;
pub use context::*;
pub use copy::*;
pub use cumask::{hipExtStreamCreateWithCUMask, hipExtStreamGetCUMask};
pub use device::*;
pub use extmem::*;
pub use graph::*;
pub use launch::*;
pub use link::*;
pub use memory::*;
pub use reset::hipDeviceReset;
pub use stream::*;
pub use texture::*;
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
    errors::error_string(e).as_ptr()
}

pub fn hipGetLastError() -> hipError_t {
    crate::entry::take_last_error()
}

/// The same as `hipGetLastError`: the error of the thread's last failed call, which this resets.
pub fn hipExtGetLastError() -> hipError_t {
    crate::entry::take_last_error()
}

pub fn hipPeekAtLastError() -> hipError_t {
    crate::entry::peek_last_error()
}

pub fn hipRuntimeGetVersion(v: Option<&mut c_int>) -> hipError_t {
    let Some(v) = v else { return hipErrorInvalidValue };
    *v = HIP_VERSION;
    hipSuccess
}

pub fn hipDriverGetVersion(v: Option<&mut c_int>) -> hipError_t {
    hipRuntimeGetVersion(v)
}

#[cfg(test)]
#[path = "../../../../tests/unit/zlocm-hip/imp.rs"]
mod tests;
