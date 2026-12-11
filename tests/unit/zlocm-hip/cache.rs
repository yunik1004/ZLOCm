//! Unit tests of `zlocm-hip/src/cache.rs`, compiled as its `tests` module (private items in reach).

use super::*;

/// The key is the same in every build (FNV-1a, not the standard library's hasher), so a cache outlives rebuilds;
/// and it changes with the PTX, the target and the driver.
#[test]
fn keys_are_stable_and_distinct() {
    assert_eq!(fnv128(&[]), 0x6c62272e07bb014262b821756295c58d);
    assert_eq!(fnv128(&[b"a"]), fnv128(&[b"a"]));
    assert_ne!(fnv128(&[b"ab", b""]), fnv128(&[b"a", b"b"]));
    let k = key(".version 8.0", 86, 13010);
    assert_eq!(k.len(), 32);
    assert_ne!(k, key(".version 8.0 ", 86, 13010));
    assert_ne!(k, key(".version 8.0", 89, 13010));
    assert_ne!(k, key(".version 8.0", 86, 13020));
}

/// A function's object is keyed by its PTX, the target and nvPTXCompiler's version, apart from every cubin's key.
#[test]
fn object_keys_are_distinct() {
    let k = object_key(".version 8.0", 86, (13, 1));
    assert_eq!(k, object_key(".version 8.0", 86, (13, 1)));
    assert_ne!(k, object_key(".version 8.0", 86, (13, 2)));
    assert_ne!(k, object_key(".version 8.0", 89, (13, 1)));
    assert_ne!(k, key(".version 8.0", 86, 13010));
}
