//! Unit tests of `zlocm-hip/src/imp/mod.rs`, compiled as its `tests` module (private items in reach).

use super::*;
use std::ffi::CStr;

#[test]
fn error_names_come_from_the_headers() {
    let name = |e| unsafe { CStr::from_ptr(hipGetErrorName(e)) }.to_str().unwrap().to_owned();
    assert_eq!(name(hipSuccess), "hipSuccess");
    assert_eq!(name(zlocm_hip_sys::hipErrorNotSupported), "hipErrorNotSupported");
    assert_eq!(name(zlocm_hip_sys::hipErrorNoDevice), "hipErrorNoDevice");
    assert_eq!(name(123_456), "hipErrorUnknown");
}

#[test]
fn runtime_version_is_rocm_7_2_4() {
    let mut v = 0;
    assert_eq!(unsafe { hipRuntimeGetVersion(&mut v) }, hipSuccess);
    assert_eq!((v / 10_000_000, v / 100_000 % 100), (7, 2));
    assert_eq!(unsafe { hipRuntimeGetVersion(std::ptr::null_mut()) }, hipErrorInvalidValue);
}
