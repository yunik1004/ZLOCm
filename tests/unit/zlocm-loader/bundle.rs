//! Unit tests of `zlocm-loader/src/bundle.rs`, compiled as its `tests` module (private items in reach).

use super::*;

/// A plain bundle of `(triple, data)` entries, laid out as clang-offload-bundler does.
pub fn plain(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let header: usize = MAGIC.len() + 8 + entries.iter().map(|(t, _)| 24 + t.len()).sum::<usize>();
    let mut out = MAGIC.to_vec();
    out.extend((entries.len() as u64).to_le_bytes());
    let mut off = header;
    for (t, d) in entries {
        out.extend((off as u64).to_le_bytes());
        out.extend((d.len() as u64).to_le_bytes());
        out.extend((t.len() as u64).to_le_bytes());
        out.extend(t.as_bytes());
        off += d.len();
    }
    for (_, d) in entries {
        out.extend(*d);
    }
    out
}

pub fn ccob_v3(raw: &[u8]) -> Vec<u8> {
    let z = zstd::bulk::compress(raw, 3).unwrap();
    let mut out = CCOB_MAGIC.to_vec();
    out.extend(3u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(((32 + z.len()) as u64).to_le_bytes());
    out.extend((raw.len() as u64).to_le_bytes());
    out.extend(0u64.to_le_bytes());
    out.extend(z);
    out
}

#[test]
fn plain_round_trip() {
    let b = plain(&[("host-x86_64-unknown-linux-gnu-", b""), ("hipv4-amdgcn-amd-amdhsa--gfx950", b"ELF!")]);
    let (e, len) = parse_plain(&b, &|_| true).unwrap();
    assert_eq!(len, b.len());
    assert_eq!(e[1].triple, "hipv4-amdgcn-amd-amdhsa--gfx950");
    assert_eq!(e[1].data, b"ELF!");
}

#[test]
fn fatbin_of_padded_compressed_and_plain_bundles() {
    let mut sec = ccob_v3(&plain(&[("hipv4-amdgcn-amd-amdhsa--gfx950", b"one")]));
    sec.resize(4096, 0);
    sec.extend(plain(&[("hipv4-amdgcn-amd-amdhsa--gfx1250", b"two")]));
    let e = parse_fatbin(&sec, &|_| true).unwrap();
    assert_eq!(e.iter().map(|e| e.data.as_slice()).collect::<Vec<_>>(), [b"one", b"two"]);
}

#[test]
fn truncated_bundle_is_an_error_not_a_panic() {
    let b = plain(&[("t", b"data")]);
    assert!(parse_plain(&b[..b.len() - 2], &|_| true).is_err());
    assert!(parse_compressed(&ccob_v3(&b[..b.len() - 2]), &|_| true).is_err());
    assert!(decompress(&ccob_v3(b"x")[..20]).is_err());
}

#[test]
fn length_from_header_and_entry_table_only() {
    let b = plain(&[("host-x86_64-unknown-linux-gnu-", b""), ("hipv4-amdgcn-amd-amdhsa--gfx950", b"code object")]);
    let peek = |b: &[u8]| {
        let b = b.to_vec();
        move |at: usize, len: usize| b[at.min(b.len())..(at + len).min(b.len())].to_vec()
    };
    assert_eq!(length(peek(&b)).unwrap(), b.len());
    let c = ccob_v3(&b);
    assert_eq!(length(peek(&c)).unwrap(), c.len());
    assert!(length(peek(b"neither")).is_err());
}

#[test]
fn only_wanted_entries_are_kept_and_compressed_ones_are_streamed() {
    // The wanted entry between two large ones.
    let big = vec![7u8; 3 << 24];
    let b = plain(&[("a", &big), ("b-gfx950", b"WANT this object"), ("c", &big)]);
    let keep = |head: &[u8]| head.starts_with(b"WANT");
    let (plain_kept, len) = parse_plain(&b, &keep).unwrap();
    assert_eq!(len, b.len());
    let c = ccob_v3(&b);
    let (kept, clen) = parse_compressed(&c, &keep).unwrap();
    assert_eq!(clen, c.len());
    for e in [plain_kept, kept] {
        assert_eq!(e.len(), 1);
        assert_eq!((e[0].triple.as_str(), e[0].data.as_slice()), ("b-gfx950", &b"WANT this object"[..]));
    }
    // The same as decompressing the whole bundle and parsing it.
    let (raw, _) = decompress(&c).unwrap();
    assert_eq!(parse_plain(&raw, &|_| true).unwrap().0.len(), 3);
}
