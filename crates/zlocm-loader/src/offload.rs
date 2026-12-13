//! LLVM OffloadBinary v1 through v3 records used by clang-offload-packager and llvm-offload-binary.

use crate::{Error, Result};
use std::io::Read;
use std::ops::Range;

/// Magic of an LLVM offload record.
pub const MAGIC: &[u8] = &[0x10, 0xff, 0x10, 0xad];
const ENTRY_SIZE: usize = 40;
const V3_HEADER_SIZE: usize = 40;

struct Header {
    version: u32,
    size: usize,
    inflated_size: usize,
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
        // V1 stores one entry's byte size. Later versions store the number of entries.
        let layout = field(header, 24)?;
        let (entry_count, entry_bytes) = match version {
            1 => (1, layout),
            2 | 3 => (layout, layout.checked_mul(ENTRY_SIZE).ok_or_else(|| malformed("entry table size overflow"))?),
            _ => return Err(Error::Unsupported(format!("LLVM offload package version {version}"))),
        };
        let size = field(header, 8)?;
        let (header_size, inflated_size) =
            if version == 3 { (V3_HEADER_SIZE, field(bytes, 32)?) } else { (header.len(), 0) };
        if size < header_size || entry_offset < header_size || entry_bytes < ENTRY_SIZE {
            return Err(malformed("invalid entry layout"));
        }
        if inflated_size != 0 && (entry_offset != header_size || inflated_size > isize::MAX as usize) {
            return Err(malformed("invalid compressed record layout"));
        }
        let body_end = if inflated_size == 0 { size } else { inflated_size };
        let end = entry_offset
            .checked_add(entry_bytes)
            .filter(|&end| end <= body_end)
            .ok_or_else(|| malformed("entry table lies outside its record"))?;
        Ok(Self { version, size, inflated_size, entries: entry_offset..end, entry_count })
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

/// Visits each object payload, releasing a record's decompression buffer before reading the next record.
pub(crate) fn visit_images(mut bytes: &[u8], mut visit: impl FnMut(&[u8])) -> Result<()> {
    while !bytes.is_empty() {
        let Header { version, size, inflated_size, entries, entry_count } = Header::parse(bytes)?;
        let record = bytes.get(..size).ok_or_else(|| malformed("truncated record"))?;
        let inflated;
        let (body, base) = if inflated_size == 0 {
            (record, 0)
        } else {
            inflated = decompress(&record[V3_HEADER_SIZE..], inflated_size - V3_HEADER_SIZE)?;
            (inflated.as_slice(), V3_HEADER_SIZE)
        };
        let table_end = entries.end;
        let entries = &body[entries.start - base..entries.end - base];
        let (entries, _) = entries.as_chunks::<ENTRY_SIZE>();
        for entry in &entries[..entry_count] {
            // The packager derives the kind from the extension, so an input ending in .co has IMG_None.
            let kind = u16::from_le_bytes(entry[..2].try_into().unwrap());
            let flags = u32::from_le_bytes(entry[4..8].try_into().unwrap());
            if matches!(kind, 0 | 1) && !(version >= 2 && flags & 1 != 0) {
                let offset = field(entry, 24)?;
                let size = field(entry, 32)?;
                if offset < table_end {
                    return Err(malformed("image overlaps metadata"));
                }
                visit(slice(body, offset - base, size)?);
            }
        }
        // The compressed size in a v3 header excludes padding to the next 8-byte boundary. A memory loader can
        // supply just the declared bytes of its single record.
        let next = if version == 3 && size < bytes.len() { size.next_multiple_of(8) } else { size };
        bytes = bytes.get(next..).ok_or_else(|| malformed("truncated record padding"))?;
    }
    Ok(())
}

fn decompress(body: &[u8], size: usize) -> Result<Vec<u8>> {
    let reader: Box<dyn Read + '_> = if body.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]) {
        Box::new(zstd::stream::read::Decoder::with_buffer(body).map_err(|e| malformed(&format!("zstd: {e}")))?)
    } else {
        Box::new(flate2::bufread::ZlibDecoder::new(body))
    };
    let mut inflated = Vec::new();
    reader.take(size as u64 + 1).read_to_end(&mut inflated).map_err(|e| malformed(&format!("decompressing: {e}")))?;
    if inflated.len() != size {
        return Err(malformed("decompressed size does not match the header"));
    }
    Ok(inflated)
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
