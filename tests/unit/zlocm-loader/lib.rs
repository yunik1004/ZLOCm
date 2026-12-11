//! Unit tests of `zlocm-loader/src/lib.rs`, compiled as its `tests` module (private items in reach).

use super::*;
use crate::bundle::tests::{ccob_v3, plain};

/// The 64-byte header of an AMD GPU ELF for `mach`.
fn amdgpu_elf(mach: u8) -> Vec<u8> {
    let mut h = vec![0u8; 64];
    h[..4].copy_from_slice(b"\x7fELF");
    (h[4], h[5]) = (2, 1);
    h[18..20].copy_from_slice(&EM_AMDGPU.to_le_bytes());
    h[48..52].copy_from_slice(&(0x500u32 | mach as u32).to_le_bytes());
    h
}

#[test]
fn mach_identifies_known_archs() {
    assert_eq!(amdgpu_mach(&amdgpu_elf(0x4f)), Some(0x4f));
    let co = CodeObject { mach: 0x49, data: amdgpu_elf(0x49) };
    assert_eq!(co.profile().unwrap().name, "gfx1250");
    assert_eq!(amdgpu_mach(b"\x7fELF not amdgpu"), None);
}

#[test]
fn extract_skips_host_entry_of_compressed_bundle() {
    let b = ccob_v3(&plain(&[("host-x86_64-unknown-linux-gnu-", b""), ("hipv4-amdgcn--gfx950", &amdgpu_elf(0x4f))]));
    let cos = extract(&b).unwrap();
    assert_eq!(cos.len(), 1);
    assert_eq!(cos[0].profile().unwrap().name, "gfx950");
}
