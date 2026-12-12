//! Unit tests of `zlocm-entry/src/lib.rs`, compiled as its `tests` module.

use super::*;

/// A library whose entry points return a code, 9 when unimplemented and 8 when they panicked.
struct Lib;

impl Ret<Lib> for u32 {
    fn unimplemented() -> Self {
        9
    }
    fn panicked() -> Self {
        8
    }
    fn failure(&self) -> Option<i64> {
        (*self != 0).then_some(i64::from(*self))
    }
}

#[test]
fn levels_parse_as_documented() {
    assert_eq!(parse_level(Some("off")), Log::Off);
    assert_eq!(parse_level(Some("trace")), Log::Trace);
    assert_eq!(parse_level(Some("unimplemented")), Log::Unimplemented);
    assert_eq!(parse_level(None), Log::Unimplemented);
    assert!(Log::Off < Log::Unimplemented && Log::Unimplemented < Log::Trace);
}

#[test]
fn a_panic_returns_the_panicked_value() {
    let r: u32 = call::<Lib, _>("test_panics", || panic!("boom"));
    assert_eq!(r, 8);
    let r: u32 = call::<Lib, _>("test_returns", || 3);
    assert_eq!(r, 3);
}

#[test]
fn unimplemented_returns_the_unimplemented_value() {
    assert_eq!(unimplemented::<Lib, u32>("test_unimplemented"), 9);
}

#[test]
fn the_first_library_that_loads_is_taken() {
    let missing = "/nonexistent/libzlocm-missing.so".to_string();
    let err = open_first([missing.clone()]).err().unwrap();
    assert!(err.contains("libzlocm-missing"), "{err}");
    assert!(open_first([missing, "libc.so.6".to_string()]).is_ok());
}

/// Here this crate is linked into the test executable, so that is the object found.
#[test]
fn own_path_names_the_loaded_object() {
    let found = std::fs::canonicalize(own_path().unwrap()).unwrap();
    assert_eq!(found, std::fs::canonicalize(std::env::current_exe().unwrap()).unwrap());
}
