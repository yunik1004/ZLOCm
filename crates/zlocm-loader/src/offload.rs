//! LLVM OffloadBinary v1 and v2 records used by clang-offload-packager and llvm-offload-binary.

use crate::{Error, Result};
use std::ops::Range;

pub(crate) const MAGIC: &[u8] = &[0x10, 0xff, 0x10, 0xad];
const ENTRY_SIZE: usize = 40;

struct Header {
    version: u32,
    size: usize,
    entries: Range<usize>,
    entry_count: usize,
}

impl Header {
    fn parse(bytes: &[u8]) -> Result<Self> {
        let header = bytes.get(..32).ok_or_else(|| malformed("truncated header"))?;
        if !header.starts_with(MAGIC) {
            return Err(malformed("invalid magic"));
        }
        let version = u32::from_le_bytes(header[4..8].try_into().unwrap());
        let entry_offset = field(header, 16)?;
        // The final header field is a byte size in v1 and an entry count in v2.
        let layout = field(header, 24)?;
        let (entry_count, entry_bytes) = match version {
            1 => (1, layout),
            2 => (layout, layout.checked_mul(ENTRY_SIZE).ok_or_else(|| malformed("entry table size overflow"))?),
            _ => return Err(Error::Unsupported(format!("LLVM offload package version {version}"))),
        };
        let size = field(header, 8)?;
        if entry_offset < header.len() || entry_bytes < ENTRY_SIZE {
            return Err(malformed("invalid entry layout"));
        }
        let end = entry_offset
            .checked_add(entry_bytes)
            .filter(|&end| end <= size)
            .ok_or_else(|| malformed("entry table lies outside its record"))?;
        Ok(Self { version, size, entries: entry_offset..end, entry_count })
    }
}

/// The size declared by the first LLVM offload record, or `None` if the prefix has a different format.
pub fn offload_record_size(bytes: &[u8]) -> Result<Option<usize>> {
    if !bytes.starts_with(MAGIC) {
        return Ok(None);
    }
    let size = Header::parse(bytes)?.size;
    if size > isize::MAX as usize {
        return Err(malformed("record is too large for a host slice"));
    }
    Ok(Some(size))
}

/// Object payloads in the raw package or in the concatenated records of `.llvm.offloading`.
pub(crate) fn images(mut bytes: &[u8]) -> Result<Vec<&[u8]>> {
    let mut objects = Vec::new();
    while !bytes.is_empty() {
        let Header { version, size, entries, entry_count } = Header::parse(bytes)?;
        let record = bytes.get(..size).ok_or_else(|| malformed("truncated record"))?;
        let table_end = entries.end;
        let entries = &record[entries];
        let (entries, _) = entries.as_chunks::<ENTRY_SIZE>();
        for entry in &entries[..entry_count] {
            // The packager derives the kind from the extension, so an input ending in .co has IMG_None.
            let kind = u16::from_le_bytes(entry[..2].try_into().unwrap());
            let flags = u32::from_le_bytes(entry[4..8].try_into().unwrap());
            if matches!(kind, 0 | 1) && !(version == 2 && flags & 1 != 0) {
                let offset = field(entry, 24)?;
                let size = field(entry, 32)?;
                if offset < table_end {
                    return Err(malformed("image overlaps metadata"));
                }
                objects.push(slice(record, offset, size)?);
            }
        }
        bytes = &bytes[size..];
    }
    Ok(objects)
}

fn field(record: &[u8], offset: usize) -> Result<usize> {
    let raw = slice(record, offset, 8)?;
    usize::try_from(u64::from_le_bytes(raw.try_into().unwrap())).map_err(|_| malformed("field exceeds host size"))
}

fn slice(record: &[u8], offset: usize, len: usize) -> Result<&[u8]> {
    offset
        .checked_add(len)
        .and_then(|end| record.get(offset..end))
        .ok_or_else(|| malformed("field lies outside its record"))
}

fn malformed(reason: &str) -> Error {
    Error::Format(format!("LLVM offload package: {reason}"))
}
