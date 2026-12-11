//! Unit tests of `zlocm-hip/src/entry.rs`, compiled as its `tests` module (private items in reach).

use super::*;

#[test]
fn unimplemented_returns_not_supported_and_sets_last_error() {
    take_last_error();
    let r: hipError_t = unimplemented("hipTestUnimplemented");
    assert_eq!(r, hipErrorNotSupported);
    assert_eq!(peek_last_error(), hipErrorNotSupported);
    assert_eq!(take_last_error(), hipErrorNotSupported);
    assert_eq!(peek_last_error(), hipSuccess);
}

#[test]
fn panic_becomes_unknown_error_not_unwind() {
    let r: hipError_t = call("hipTestPanics", || panic!("boom"));
    assert_eq!(r, hipErrorUnknown);
    take_last_error();
}

#[test]
fn last_error_queries_do_not_overwrite_it() {
    take_last_error();
    let _: hipError_t = call("hipTestFails", || hipErrorInvalidValue);
    let _: hipError_t = call("hipPeekAtLastError", || hipErrorNotSupported);
    assert_eq!(take_last_error(), hipErrorInvalidValue);
}

#[test]
fn success_keeps_the_previous_error() {
    take_last_error();
    let _: hipError_t = call("hipTestFails", || hipErrorInvalidValue);
    let _: hipError_t = call("hipTestSucceeds", || hipSuccess);
    assert_eq!(take_last_error(), hipErrorInvalidValue);
}
