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

/// A v2 record with a shared table followed by one payload per entry and no string metadata.
fn pack_v2(images: &[(u16, &[u8])]) -> Vec<u8> {
    let mut packed = vec![0; 32 + images.len() * 40];
    packed[..4].copy_from_slice(offload::MAGIC);
    packed[4..8].copy_from_slice(&2u32.to_le_bytes());
    packed[16..24].copy_from_slice(&32u64.to_le_bytes());
    packed[24..32].copy_from_slice(&(images.len() as u64).to_le_bytes());
    for (index, (kind, image)) in images.iter().enumerate() {
        let offset = packed.len() as u64;
        let start = 32 + index * 40;
        let entry = &mut packed[start..start + 40];
        entry[..2].copy_from_slice(&kind.to_le_bytes());
        entry[24..32].copy_from_slice(&offset.to_le_bytes());
        entry[32..40].copy_from_slice(&(image.len() as u64).to_le_bytes());
        packed.extend_from_slice(image);
    }
    packed.resize(packed.len().next_multiple_of(8), 0);
    let size = packed.len() as u64;
    packed[8..16].copy_from_slice(&size.to_le_bytes());
    packed
}

#[test]
fn extracts_linked_amd_objects_from_a_shared_v2_entry_table() {
    let gfx950 = include_bytes!("../../data/gfx950/basic.co");
    let gfx1250 = include_bytes!("../../data/gfx1250/basic.co");
    let packed = pack_v2(&[(0, gfx950), (2, b"BC\xc0\xde"), (1, gfx1250)]);
    let objects = extract(&packed).unwrap();
    assert_eq!(objects.iter().map(|object| object.mach).collect::<Vec<_>>(), [0x4f, 0x49]);
    assert_eq!(objects[0].data, gfx950);
    assert_eq!(objects[1].data, gfx1250);

    let chosen = extract_for(&packed, 0x49).unwrap();
    assert_eq!(chosen.len(), 1);
    assert_eq!(chosen[0].data, gfx1250);

    let v1 = include_bytes!("../../data/offload-gfx1250.bin");
    let both_versions = [packed.as_slice(), v1.as_slice()].concat();
    assert_eq!(extract_for(&both_versions, 0x49).unwrap().len(), 2);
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
