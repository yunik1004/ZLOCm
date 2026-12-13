//! Unit tests of `zlocm-loader/src/lib.rs`, compiled as its `tests` module (private items in reach).

use super::*;
use crate::bundle::tests::{ccob_v3, plain};

#[path = "../common/offload.rs"]
mod fixtures;
use fixtures::pack;

#[test]
fn extracts_clang_packager_objects() {
    let packed = include_bytes!("../../data/offload-gfx1250.bin");
    let basic = include_bytes!("../../data/gfx1250/basic.co");
    assert_eq!(offload_record_size(&packed[..32]).unwrap(), Some(packed.len()));
    assert_eq!(offload_record_size(&basic[..32]).unwrap(), None);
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

#[test]
fn extracts_linked_amd_objects_from_a_shared_v2_entry_table() {
    let gfx950 = include_bytes!("../../data/gfx950/basic.co");
    let gfx1250 = include_bytes!("../../data/gfx1250/basic.co");
    let packed = pack(2, &[(0, gfx950), (2, b"BC\xc0\xde"), (1, gfx1250)]);
    let objects = extract(&packed).unwrap();
    assert_eq!(objects.iter().map(|object| object.mach).collect::<Vec<_>>(), [0x4f, 0x49]);
    assert_eq!(objects[0].data, gfx950);
    assert_eq!(objects[1].data, gfx1250);

    let chosen = extract_for(&packed, 0x49).unwrap();
    assert_eq!(chosen.len(), 1);
    assert_eq!(chosen[0].data, gfx1250);

    let v1 = include_bytes!("../../data/offload-gfx1250.bin");
    let both_versions = [packed.as_slice(), v1.as_slice()].concat();
    assert_eq!(offload_record_size(&both_versions[..32]).unwrap(), Some(packed.len()));
    assert_eq!(extract_for(&both_versions, 0x49).unwrap().len(), 2);
}

#[test]
fn extracts_uncompressed_zlib_and_zstd_v3_offload_records() {
    use std::io::Write;

    let gfx950 = include_bytes!("../../data/gfx950/basic.co");
    let gfx1250 = include_bytes!("../../data/gfx1250/basic.co");
    let plain = pack(3, &[(0, gfx950), (1, gfx1250)]);
    let body = &plain[40..];
    let mut zlib = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    zlib.write_all(body).unwrap();
    let compressed = [zlib.finish().unwrap(), zstd::stream::encode_all(body, 1).unwrap()];

    let mut combined = plain.clone();
    for payload in compressed {
        let mut record = plain[..40].to_vec();
        let size = record.len() + payload.len();
        record[8..16].copy_from_slice(&(size as u64).to_le_bytes());
        record[32..40].copy_from_slice(&(plain.len() as u64).to_le_bytes());
        record.extend(payload);
        assert_eq!(offload_record_size(&record[..40]).unwrap(), Some(size));
        let objects = extract_for(&record, 0x49).unwrap();
        assert_eq!(objects.len(), 1);
        assert_eq!(objects[0].data, gfx1250);
        record.resize(size.next_multiple_of(8), 0);
        combined.extend(record);
    }

    let objects = extract_for(&combined, 0x4f).unwrap();
    assert_eq!(objects.len(), 3);
    assert!(objects.iter().all(|object| object.data == gfx950));
}

/// An ELF64 host object containing the requested sections, including duplicate names.
fn host_elf(sections: &[(&str, u32, &[u8])]) -> Vec<u8> {
    let mut host = vec![0; 64];
    host[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    host[16..18].copy_from_slice(&object::elf::ET_REL.to_le_bytes());
    host[18..20].copy_from_slice(&object::elf::EM_X86_64.to_le_bytes());
    host[20..24].copy_from_slice(&1u32.to_le_bytes());
    host[52..54].copy_from_slice(&64u16.to_le_bytes());
    host[58..60].copy_from_slice(&64u16.to_le_bytes());
    host[60..62].copy_from_slice(&((sections.len() + 2) as u16).to_le_bytes());
    host[62..64].copy_from_slice(&1u16.to_le_bytes());

    let mut strings = b"\0.shstrtab\0".to_vec();
    let mut headers = vec![[0u8; 64]];
    let section_header = |name: u32, kind: u32, offset: usize, len: usize| {
        let mut header = [0; 64];
        header[..4].copy_from_slice(&name.to_le_bytes());
        header[4..8].copy_from_slice(&kind.to_le_bytes());
        header[24..32].copy_from_slice(&(offset as u64).to_le_bytes());
        header[32..40].copy_from_slice(&(len as u64).to_le_bytes());
        header[48..56].copy_from_slice(&8u64.to_le_bytes());
        header
    };
    headers.push([0; 64]);
    for &(name, kind, data) in sections {
        headers.push(section_header(strings.len() as u32, kind, host.len(), data.len()));
        strings.extend_from_slice(name.as_bytes());
        strings.push(0);
        host.extend_from_slice(data);
        host.resize(host.len().next_multiple_of(8), 0);
    }
    headers[1] = section_header(1, object::elf::SHT_STRTAB, host.len(), strings.len());
    host.extend(strings);
    host.resize(host.len().next_multiple_of(8), 0);
    let shoff = host.len() as u64;
    host[40..48].copy_from_slice(&shoff.to_le_bytes());
    host.extend(headers.into_iter().flatten());
    host
}

#[test]
fn collects_all_host_offload_sections_and_prefers_the_hip_bundle() {
    let basic950 = include_bytes!("../../data/gfx950/basic.co");
    let features950 = include_bytes!("../../data/gfx950/features.co");
    let basic1250 = include_bytes!("../../data/gfx1250/basic.co");
    let features1250 = include_bytes!("../../data/gfx1250/features.co");
    let host = host_elf(&[
        (".llvm.offloading", SHT_LLVM_OFFLOADING, &pack(3, &[(1, basic1250)])),
        (".hip_fatbin", object::elf::SHT_PROGBITS, &plain(&[("hipv4-amdgcn--gfx950", basic950)])),
        (".llvm.offloading", object::elf::SHT_PROGBITS, &pack(2, &[(1, features950)])),
        (".embedded.device", SHT_LLVM_OFFLOADING, &pack(3, &[(1, features1250)])),
    ]);
    let all = extract(&host).unwrap();
    assert_eq!(all.len(), 4);
    let gfx1250 = extract_for(&host, 0x49).unwrap();
    assert_eq!(gfx1250.len(), 2);
    assert_eq!(gfx1250[0].data, basic1250);
    assert_eq!(gfx1250[1].data, features1250);
    let gfx950 = extract_for(&host, 0x4f).unwrap();
    assert_eq!(gfx950.len(), 2);
    assert_eq!(gfx950[0].data, basic950);
    assert_eq!(gfx950[1].data, features950);
    assert_eq!(extract_first_for(&host, 0x4f).unwrap().unwrap().data, basic950);
    assert_eq!(extract_first_for(&host, 0x49).unwrap().unwrap().data, basic1250);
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
