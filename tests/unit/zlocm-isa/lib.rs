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

#[test]
fn mi455x_profile_reports_the_rocm_compute_count() {
    let d = &profile("gfx1250").unwrap().device;
    assert_eq!(d.compute_units, Some(256));
    assert_eq!((d.xccs, d.pci_chip_id), (None, None));
}

/// The instructions of an llvm-objdump listing (`mnemonic operands // offset: words`): each line, its text before
/// the comment, and its encoding as bytes.
pub(crate) fn objdump(listing: &str) -> impl Iterator<Item = (&str, &str, Vec<u8>)> {
    listing.lines().filter_map(|line| {
        let (asm, enc) = line.trim().split_once("//")?;
        let (_, words) = enc.split_once(": ")?;
        let bytes = words
            .split_whitespace()
            .take_while(|w| !w.starts_with('<'))
            .flat_map(|w| u32::from_str_radix(w, 16).unwrap().to_le_bytes())
            .collect();
        Some((line, asm, bytes))
    })
}
