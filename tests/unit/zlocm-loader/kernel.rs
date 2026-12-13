//! Unit tests of `zlocm-loader/src/kernel.rs`, compiled as its `tests` module (private items in reach).

use super::*;

const BASIC: &[u8] = include_bytes!("../../data/gfx950/basic.co");

#[test]
fn kernels_of_a_hipcc_code_object() {
    let ks = kernels(BASIC).unwrap();
    let mut names: Vec<_> = ks.iter().map(|k| k.name.as_str()).collect();
    names.sort();
    assert_eq!(names, ["add_one", "clamp_diverge", "index_2d", "saxpy", "trap_when"]);
    let k = kernel(BASIC, "add_one").unwrap();
    assert_eq!((k.wavefront_size, k.kernarg_size, k.descriptor.kernarg_size), (64, 280, 280));
    // add_one(float* out, const float* in, int n), then the hidden arguments.
    let explicit: Vec<_> = k.args.iter().filter(|a| !a.hidden()).map(|a| (a.offset, a.size, a.kind.as_str())).collect();
    assert_eq!(explicit, [(0, 8, "global_buffer"), (8, 8, "global_buffer"), (16, 4, "by_value")]);
    assert!(k.args.iter().any(|a| a.kind == "hidden_group_size_x" && a.offset == 36 && a.size == 2));
    // s[0:1] kernarg pointer, s2 workgroup id x, v0 work-item id x.
    let d = k.descriptor;
    assert_eq!(d.user_sgprs(), [(UserSgpr::KernargSegmentPtr, 2)]);
    assert_eq!((d.user_sgpr_count(), d.workgroup_ids(), d.workitem_ids()), (2, [true, false, false], 0));
    // The code ends with s_endpgm.
    assert_eq!(k.code.len() % 4, 0);
    assert_eq!(&k.code[k.code.len() - 4..], &0xBF810000u32.to_le_bytes());
}

#[test]
fn msgpack_values() {
    use crate::msgpack::{Value, parse};
    let v = parse(&[0x82, 0xa1, b'a', 0x01, 0xa1, b'b', 0x92, 0xcd, 0x01, 0x00, 0xff]).unwrap();
    assert_eq!(v.get("a"), Some(&Value::Int(1)));
    assert_eq!(v.get("b").unwrap().as_array(), [Value::Int(256), Value::Int(-1)]);
    assert!(parse(&[0x92, 0x01]).is_err());
}

#[test]
fn truncated_objects_and_bad_metadata_fail_to_load() {
    assert!(kernels(&BASIC[..16]).is_err());
    assert!(image(&BASIC[..16]).is_err());

    let mut bad_offset = BASIC.to_vec();
    let key = b".offset";
    let value = bad_offset.windows(key.len()).position(|w| w == key).unwrap() + key.len();
    assert_eq!(bad_offset[value], 0);
    bad_offset[value] = 0xff;
    assert!(matches!(kernels(&bad_offset), Err(Error::Format(s)) if s.contains(".offset")));

    let mut outside_segment = BASIC.to_vec();
    outside_segment[value] = 0x7f;
    let size_key = b".kernarg_segment_size";
    let size = outside_segment.windows(size_key.len()).position(|w| w == size_key).unwrap() + size_key.len();
    // Replace the first kernel's MessagePack uint16 segment size with 1.
    assert_eq!(outside_segment[size], 0xcd);
    outside_segment[size + 1..size + 3].copy_from_slice(&1u16.to_be_bytes());
    // The descriptor still sets the minimum size, so shrink it as well.
    let mut copy = Vec::new();
    let file = object::File::parse(aligned(BASIC, &mut copy)).unwrap();
    let kd = file.symbols().find(|s| s.name() == Ok("add_one.kd")).unwrap().address();
    let section = file.sections().find(|s| (s.address()..s.address() + s.size()).contains(&kd)).unwrap();
    let (section_offset, _) = section.file_range().unwrap();
    let descriptor_size = (section_offset + (kd - section.address()) + 8) as usize;
    outside_segment[descriptor_size..descriptor_size + 4].copy_from_slice(&1u32.to_le_bytes());
    assert!(matches!(kernels(&outside_segment), Err(Error::Format(s)) if s.contains("exceeds its segment")));
}

#[test]
fn rejects_excessive_messagepack_nesting() {
    let mut input = vec![0x91; 128];
    input.push(0xc0);
    assert!(matches!(msgpack::parse(&input), Err(Error::Format(s)) if s.contains("nesting")));
}

#[test]
fn image_of_a_code_object() {
    let img = image(BASIC).unwrap();
    assert!(!img.segments.is_empty());
    let k = kernel(BASIC, "add_one").unwrap();
    // The kernel's code is in a segment, at its entry address.
    let (base, data) = img.segments.iter().find(|(a, d)| *a <= k.entry && k.entry < a + d.len() as u64).unwrap();
    let at = (k.entry - base) as usize;
    assert_eq!(&data[at..at + k.code.len()], &k.code[..]);
    assert!(img.size >= k.entry + k.code.len() as u64);
    assert!(img.symbols.iter().any(|(n, a, _)| n == "add_one.kd" && *a > 0));
    assert!(img.unsupported_relocations.is_empty());
}

/// `elf` with every symbol's size 0, as Tensile's assembled code objects have their kernels' symbols.
fn unsized_symbols(elf: &[u8]) -> Vec<u8> {
    let mut out = elf.to_vec();
    let u64_at = |b: &[u8], o: usize| u64::from_le_bytes(b[o..o + 8].try_into().unwrap()) as usize;
    let u32_at = |b: &[u8], o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let u16_at = |b: &[u8], o: usize| u16::from_le_bytes(b[o..o + 2].try_into().unwrap()) as usize;
    let (shoff, shentsize, shnum) = (u64_at(elf, 0x28), u16_at(elf, 0x3a), u16_at(elf, 0x3c));
    for s in 0..shnum {
        let h = shoff + s * shentsize;
        // SHT_SYMTAB and SHT_DYNSYM: 24-byte entries, st_size at 16.
        if matches!(u32_at(elf, h + 4), 2 | 11) {
            let (off, size) = (u64_at(elf, h + 0x18), u64_at(elf, h + 0x20));
            for e in (off..off + size).step_by(24) {
                out[e + 16..e + 24].fill(0);
            }
        }
    }
    out
}

#[test]
fn kernels_of_unsized_symbols_run_to_the_next_function() {
    let sized = kernels(BASIC).unwrap();
    let bare = kernels(&unsized_symbols(BASIC)).unwrap();
    assert_eq!(sized.len(), bare.len());
    for k in &sized {
        let u = bare.iter().find(|u| u.name == k.name).unwrap();
        assert_eq!(u.entry, k.entry, "{}", k.name);
        // Up to the next function or the end of the code: the kernel's code, maybe with the padding after it.
        assert!(u.code.len() >= k.code.len() && u.code.starts_with(&k.code), "{}", k.name);
        let padding = u.code[k.code.len()..].chunks(4).map(|w| u32::from_le_bytes(w.try_into().unwrap()));
        let words: std::collections::BTreeSet<u32> = padding.collect();
        // s_nop 0, s_code_end, zeros.
        assert!(words.iter().all(|w| [0xBF800000, 0xBF9F0000, 0].contains(w)), "{}: {words:x?}", k.name);
    }
}
