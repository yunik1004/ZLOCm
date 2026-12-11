//! Clang offload bundles, plain (`__CLANG_OFFLOAD_BUNDLE__`) and compressed (`CCOB`), and the `.hip_fatbin`
//! section that concatenates them.

use crate::{Error, Result};

/// Magic of a plain offload bundle.
pub const MAGIC: &[u8] = b"__CLANG_OFFLOAD_BUNDLE__";
/// Magic of a compressed offload bundle.
pub const CCOB_MAGIC: &[u8] = b"CCOB";
const ZSTD_MAGIC: &[u8] = &[0x28, 0xb5, 0x2f, 0xfd];

/// One entry of a bundle: a target triple (e.g. `hipv4-amdgcn-amd-amdhsa--gfx950`) and its object.
#[derive(Clone, Debug)]
pub struct Entry {
    pub triple: String,
    pub data: Vec<u8>,
}

fn u64_at(b: &[u8], at: usize) -> Result<u64> {
    let s = b.get(at..at + 8).ok_or_else(|| Error::Format(format!("truncated at {at}")))?;
    Ok(u64::from_le_bytes(s.try_into().unwrap()))
}

fn u32_at(b: &[u8], at: usize) -> Result<u32> {
    let s = b.get(at..at + 4).ok_or_else(|| Error::Format(format!("truncated at {at}")))?;
    Ok(u32::from_le_bytes(s.try_into().unwrap()))
}

fn u16_at(b: &[u8], at: usize) -> Result<u16> {
    let s = b.get(at..at + 2).ok_or_else(|| Error::Format(format!("truncated at {at}")))?;
    Ok(u16::from_le_bytes(s.try_into().unwrap()))
}

/// Entries of a plain bundle, and the bundle's length (the end of its last entry).
pub fn parse_plain(b: &[u8]) -> Result<(Vec<Entry>, usize)> {
    if !b.starts_with(MAGIC) {
        return Err(Error::Format("not an offload bundle".into()));
    }
    let n = u64_at(b, MAGIC.len())? as usize;
    let mut at = MAGIC.len() + 8;
    let (mut entries, mut end) = (Vec::with_capacity(n.min(64)), at);
    for _ in 0..n {
        let (off, size, tlen) = (u64_at(b, at)? as usize, u64_at(b, at + 8)? as usize, u64_at(b, at + 16)? as usize);
        at += 24;
        let triple = b.get(at..at + tlen).ok_or_else(|| Error::Format("truncated triple".into()))?;
        at += tlen;
        let data = b.get(off..off + size).ok_or_else(|| Error::Format(format!("entry {off}+{size} out of range")))?;
        entries.push(Entry { triple: String::from_utf8_lossy(triple).into_owned(), data: data.to_vec() });
        end = end.max(off + size).max(at);
    }
    Ok((entries, end))
}

/// The plain bundle inside a compressed one, and the compressed bundle's length. Versions 2 (32-bit sizes) and
/// 3 (64-bit sizes) carry their total length; version 1 does not and is refused.
pub fn decompress(b: &[u8]) -> Result<(Vec<u8>, usize)> {
    if !b.starts_with(CCOB_MAGIC) {
        return Err(Error::Format("not a compressed offload bundle".into()));
    }
    let version = u16_at(b, 4)?;
    let (total, raw_size, payload) = match version {
        2 => (u32_at(b, 8)? as usize, u32_at(b, 12)? as usize, 24),
        3 => (u64_at(b, 8)? as usize, u64_at(b, 16)? as usize, 32),
        v => return Err(Error::Unsupported(format!("compressed offload bundle version {v}"))),
    };
    let body = b.get(payload..total).ok_or_else(|| Error::Format(format!("CCOB length {total} past end")))?;
    if !body.starts_with(ZSTD_MAGIC) {
        return Err(Error::Unsupported("compressed offload bundle that is not zstd".into()));
    }
    let raw = zstd::bulk::decompress(body, raw_size).map_err(|e| Error::Format(format!("zstd: {e}")))?;
    Ok((raw, total))
}

/// Entries of one bundle at the start of `b`, plain or compressed, and its length in `b`.
pub fn parse(b: &[u8]) -> Result<(Vec<Entry>, usize)> {
    if b.starts_with(CCOB_MAGIC) {
        let (raw, len) = decompress(b)?;
        Ok((parse_plain(&raw)?.0, len))
    } else {
        parse_plain(b)
    }
}

/// The length of the bundle (plain or compressed) whose bytes `peek(offset, len)` returns, reading only its header
/// and entry table: for a bundle in memory whose size nobody passed along, as hipcc's fat binary wrapper points to.
pub fn length(peek: impl Fn(usize, usize) -> Vec<u8>) -> Result<usize> {
    let head = peek(0, 32);
    if head.starts_with(CCOB_MAGIC) {
        return match u16_at(&head, 4)? {
            2 => Ok(u32_at(&head, 8)? as usize),
            3 => Ok(u64_at(&head, 8)? as usize),
            v => Err(Error::Unsupported(format!("compressed offload bundle version {v}"))),
        };
    }
    if !head.starts_with(MAGIC) {
        return Err(Error::Format("not an offload bundle".into()));
    }
    let n = u64_at(&head, MAGIC.len())? as usize;
    let (mut at, mut end) = (MAGIC.len() + 8, 0);
    for _ in 0..n {
        let e = peek(at, 24);
        let (off, size, tlen) = (u64_at(&e, 0)? as usize, u64_at(&e, 8)? as usize, u64_at(&e, 16)? as usize);
        at += 24 + tlen;
        end = end.max(off + size);
    }
    Ok(end.max(at))
}

/// Entries of every bundle in a `.hip_fatbin` section. Bundles are aligned and padded, so after each one the next
/// starts at the next magic.
pub fn parse_fatbin(section: &[u8]) -> Result<Vec<Entry>> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(start) = next_magic(section, at) {
        let (entries, len) = parse(&section[start..])?;
        out.extend(entries);
        at = start + len.max(1);
    }
    Ok(out)
}

fn next_magic(b: &[u8], from: usize) -> Option<usize> {
    (from..b.len()).find(|&i| b[i..].starts_with(CCOB_MAGIC) || b[i..].starts_with(MAGIC))
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-loader/bundle.rs"]
pub(crate) mod tests;
