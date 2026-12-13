const MAGIC: &[u8] = b"__CLANG_OFFLOAD_BUNDLE__";
const CCOB_MAGIC: &[u8] = b"CCOB";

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
