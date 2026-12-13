//! Unit tests of `zlocm-loader/src/lib.rs`, compiled as its `tests` module (private items in reach).

use super::*;
use crate::bundle::tests::{ccob_v3, plain};

#[test]
fn extracts_clang_packager_objects() {
    let packed = include_bytes!("../../data/offload-gfx1250.bin");
    let basic = include_bytes!("../../data/gfx1250/basic.co");
    let objects = extract_for(packed, 0x49).unwrap();
    assert_eq!(objects.len(), 1);
    assert_eq!(objects[0].data, basic);
    assert!(extract_for(packed, 0x4f).unwrap().is_empty());
    assert!(extract(&packed[..packed.len() - 1]).is_err());

    let mut records = [packed.as_slice(), packed.as_slice()].concat();
    // The linker wrapper packages device bitcode as IMG_Bitcode (2).
    records[32..34].copy_from_slice(&2u16.to_le_bytes());
    records[packed.len() + 32..packed.len() + 34].copy_from_slice(&1u16.to_le_bytes());
    let objects = extract(&records).unwrap();
    assert_eq!(objects.len(), 1);
    assert_eq!(objects[0].data, basic);
}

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
