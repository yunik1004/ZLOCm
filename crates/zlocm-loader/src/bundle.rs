//! Clang offload bundles, plain (`__CLANG_OFFLOAD_BUNDLE__`) and compressed (`CCOB`), and the `.hip_fatbin`
//! section that concatenates them.

use crate::{Error, Result};

/// Magic of a plain offload bundle.
pub const MAGIC: &[u8] = b"__CLANG_OFFLOAD_BUNDLE__";
/// Magic of a compressed offload bundle.
pub const CCOB_MAGIC: &[u8] = b"CCOB";
/// LLVM's `compression::Format` values a compressed bundle's method field holds.
const ZLIB: u16 = 0;
const ZSTD: u16 = 1;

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

/// How many leading bytes of an entry `parse`'s `keep` sees: an ELF64 header.
pub const HEAD: usize = 64;

/// One entry of a bundle's table.
struct Slot {
    triple: String,
    off: usize,
    size: usize,
}

/// The entry table of the plain bundle whose bytes `read` gives from the start (`read(n)`: the next `n` bytes),
/// and the end of the table.
fn table(read: &mut impl FnMut(usize) -> Result<Vec<u8>>) -> Result<(Vec<Slot>, usize)> {
    let head = read(MAGIC.len() + 8)?;
    if !head.starts_with(MAGIC) {
        return Err(Error::Format("not an offload bundle".into()));
    }
    let n = u64_at(&head, MAGIC.len())? as usize;
    let (mut slots, mut at) = (Vec::with_capacity(n.min(64)), head.len());
    for _ in 0..n {
        let e = read(24)?;
        let (off, size, tlen) = (u64_at(&e, 0)? as usize, u64_at(&e, 8)? as usize, u64_at(&e, 16)? as usize);
        let triple = read(tlen)?;
        at += 24 + tlen;
        slots.push(Slot { triple: String::from_utf8_lossy(&triple).into_owned(), off, size });
    }
    Ok((slots, at))
}

/// Entries of a plain bundle whose first `HEAD` bytes `keep` accepts, and the bundle's length (the end of its last
/// entry).
pub fn parse_plain(b: &[u8], keep: &dyn Fn(&[u8]) -> bool) -> Result<(Vec<Entry>, usize)> {
    parse_plain_matching(b, &|_, head| keep(head))
}

fn parse_plain_matching(b: &[u8], keep: &dyn Fn(&str, &[u8]) -> bool) -> Result<(Vec<Entry>, usize)> {
    let mut at = 0;
    let mut read = |n: usize| {
        let s = b.get(at..at + n).ok_or_else(|| Error::Format(format!("truncated at {at}")))?;
        at += n;
        Ok(s.to_vec())
    };
    let (slots, table_end) = table(&mut read)?;
    let (mut entries, mut end) = (Vec::new(), table_end);
    for slot in slots {
        let data = b
            .get(slot.off..slot.off + slot.size)
            .ok_or_else(|| Error::Format(format!("entry {}+{} out of range", slot.off, slot.size)))?;
        if keep(&slot.triple, &data[..data.len().min(HEAD)]) {
            entries.push(Entry { triple: slot.triple, data: data.to_vec() });
        }
        end = end.max(slot.off + slot.size);
    }
    Ok((entries, end))
}

/// A compressed bundle's parts: its compression method, its compressed data, the plain bundle's size, and the
/// compressed bundle's length. As LLVM's offload bundler writes them (`CompressedOffloadBundle`): version 1 has no
/// length (its data runs to the end of what holds it; the length is where its zlib or zstd stream ends), version 2
/// 32-bit sizes, version 3 64-bit ones; the method is zlib or zstd. AMD's runtime unbundles them with comgr, which
/// takes all three versions and both methods.
fn compressed(b: &[u8]) -> Result<(u16, &[u8], usize, usize)> {
    if !b.starts_with(CCOB_MAGIC) {
        return Err(Error::Format("not a compressed offload bundle".into()));
    }
    let version = u16_at(b, 4)?;
    let method = u16_at(b, 6)?;
    if method != ZLIB && method != ZSTD {
        return Err(Error::Unsupported(format!("compressed offload bundle method {method}")));
    }
    let (total, raw_size, payload) = match version {
        1 => (None, u32_at(b, 8)? as usize, 20),
        2 => (Some(u32_at(b, 8)? as usize), u32_at(b, 12)? as usize, 24),
        3 => (Some(u64_at(b, 8)? as usize), u64_at(b, 16)? as usize, 32),
        v => return Err(Error::Unsupported(format!("compressed offload bundle version {v}"))),
    };
    let total = match total {
        Some(t) => t,
        None => payload + stream_length(method, b.get(payload..).unwrap_or_default())?,
    };
    let body = b.get(payload..total).ok_or_else(|| Error::Format(format!("CCOB length {total} past end")))?;
    Ok((method, body, raw_size, total))
}

/// The length of the zlib or zstd stream at the start of `data`.
fn stream_length(method: u16, data: &[u8]) -> Result<usize> {
    if method == ZSTD {
        return zstd::zstd_safe::find_frame_compressed_size(data).map_err(|e| Error::Format(format!("zstd: {e}")));
    }
    let mut z = flate2::bufread::ZlibDecoder::new(data);
    std::io::copy(&mut z, &mut std::io::sink()).map_err(|e| Error::Format(format!("zlib: {e}")))?;
    Ok(z.total_in() as usize)
}

/// A reader of the plain bundle inside compressed data.
fn decoder<'a>(method: u16, body: &'a [u8]) -> Result<Box<dyn std::io::Read + 'a>> {
    Ok(if method == ZSTD {
        Box::new(zstd::stream::read::Decoder::with_buffer(body).map_err(|e| Error::Format(format!("zstd: {e}")))?)
    } else {
        Box::new(flate2::bufread::ZlibDecoder::new(body))
    })
}

/// The plain bundle inside a compressed one, and the compressed bundle's length.
pub fn decompress(b: &[u8]) -> Result<(Vec<u8>, usize)> {
    use std::io::Read;
    let (method, body, raw_size, total) = compressed(b)?;
    let mut raw = vec![0; raw_size];
    decoder(method, body)?.read_exact(&mut raw).map_err(|e| Error::Format(format!("decompressing: {e}")))?;
    Ok((raw, total))
}

/// Entries of a compressed bundle whose first `HEAD` bytes `keep` accepts, and its length: decompressed as a
/// stream, holding only the entries kept (a bundle of many architectures' objects can decompress to tens of GB).
pub fn parse_compressed(b: &[u8], keep: &dyn Fn(&[u8]) -> bool) -> Result<(Vec<Entry>, usize)> {
    parse_compressed_matching(b, &|_, head| keep(head))
}

fn parse_compressed_matching(b: &[u8], keep: &dyn Fn(&str, &[u8]) -> bool) -> Result<(Vec<Entry>, usize)> {
    let (method, body, raw_size, total) = compressed(b)?;
    let mut z = decoder(method, body)?;
    let mut at = 0;
    let mut read = |n: usize| {
        let mut v = vec![0; n];
        z.read_exact(&mut v).map_err(|e| Error::Format(format!("decompressing at {at}: {e}")))?;
        at += n;
        Ok(v)
    };
    let (mut slots, mut pos) = table(&mut read)?;
    slots.sort_by_key(|s| s.off);
    let mut entries = Vec::new();
    for slot in slots {
        if slot.off < pos || slot.off + slot.size > raw_size {
            return Err(Error::Format(format!("entry {}+{} out of order or range", slot.off, slot.size)));
        }
        skip(&mut read, slot.off - pos)?;
        let head = read(slot.size.min(HEAD))?;
        let rest = slot.size - head.len();
        if keep(&slot.triple, &head) {
            let mut data = head;
            data.extend(read(rest)?);
            entries.push(Entry { triple: slot.triple, data });
        } else {
            skip(&mut read, rest)?;
        }
        pos = slot.off + slot.size;
    }
    Ok((entries, total))
}

/// Reads and drops `n` bytes, a piece at a time.
fn skip(read: &mut impl FnMut(usize) -> Result<Vec<u8>>, mut n: usize) -> Result<()> {
    while n > 0 {
        let k = n.min(1 << 24);
        read(k)?;
        n -= k;
    }
    Ok(())
}

/// Entries of one bundle at the start of `b`, plain or compressed, whose first `HEAD` bytes `keep` accepts, and
/// the bundle's length in `b`.
pub fn parse(b: &[u8], keep: &dyn Fn(&[u8]) -> bool) -> Result<(Vec<Entry>, usize)> {
    parse_matching(b, &|_, head| keep(head))
}

/// Filters plain or compressed bundle entries by target ID and up to `HEAD` leading payload bytes.
pub fn parse_matching(b: &[u8], keep: &dyn Fn(&str, &[u8]) -> bool) -> Result<(Vec<Entry>, usize)> {
    if b.starts_with(CCOB_MAGIC) { parse_compressed_matching(b, keep) } else { parse_plain_matching(b, keep) }
}

/// The length of the bundle (plain or compressed) whose bytes `peek(offset, len)` returns, reading only its header
/// and entry table: for a bundle in memory whose size nobody passed along, as hipcc's fat binary wrapper points to.
pub fn length(peek: impl Fn(usize, usize) -> Vec<u8>) -> Result<usize> {
    let head = peek(0, 32);
    if head.starts_with(CCOB_MAGIC) {
        return match u16_at(&head, 4)? {
            // No length: the header and as many bytes as the plain bundle has, as AMD's runtime reads the word at 8
            // (its version 2 length; version 1's plain size) as the length to hand comgr.
            1 => Ok(20 + u32_at(&head, 8)? as usize),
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

/// Entries of every bundle in a `.hip_fatbin` section whose first `HEAD` bytes `keep` accepts. Bundles are aligned
/// and padded, so after each one the next starts at the next magic.
pub fn parse_fatbin(section: &[u8], keep: &dyn Fn(&[u8]) -> bool) -> Result<Vec<Entry>> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(start) = next_magic(section, at) {
        let (entries, len) = parse(&section[start..], keep)?;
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
