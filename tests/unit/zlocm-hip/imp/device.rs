//! Unit tests of `zlocm-hip/src/imp/device.rs`, compiled as its `tests` module (private items in reach).

#[test]
fn names_are_truncated_and_terminated() {
    let mut buf = [1 as std::ffi::c_char; 6];
    assert_eq!(super::write_str(buf.as_mut_ptr(), 6, "MI355X!"), zlocm_hip_sys::hipSuccess);
    assert_eq!(unsafe { std::ffi::CStr::from_ptr(buf.as_ptr()) }.to_str().unwrap(), "MI355");
    assert_eq!(super::write_str(buf.as_mut_ptr(), 0, "x"), zlocm_hip_sys::hipErrorInvalidValue);
}

#[test]
fn arch_versions() {
    assert_eq!(super::arch_version("gfx950"), (9, 5));
    assert_eq!(super::arch_version("gfx1250"), (12, 5));
}
