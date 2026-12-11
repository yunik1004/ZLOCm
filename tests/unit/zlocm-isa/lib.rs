//! Unit tests of `zlocm-isa/src/lib.rs`, compiled as its `tests` module (private items in reach).

use super::*;

#[test]
fn lookup_ignores_target_features() {
    assert_eq!(profile("gfx950:sramecc+:xnack-").unwrap().wave_size, 64);
    assert_eq!(profile("gfx1250").unwrap().matrix, MatrixIsa::Wmma);
    assert!(profile("gfx942").is_none());
}

#[test]
fn names_are_unique() {
    for (i, a) in PROFILES.iter().enumerate() {
        assert!(PROFILES[i + 1..].iter().all(|b| b.name != a.name), "{}", a.name);
    }
}
