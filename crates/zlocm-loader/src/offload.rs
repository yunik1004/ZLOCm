//! The LLVM v1 OffloadBinary wrapper used by clang-offload-packager.

use crate::{Error, Result};

pub(crate) const MAGIC: &[u8] = &[0x10, 0xff, 0x10, 0xad];

/// Object payloads in the raw package or in the concatenated records of `.llvm.offloading`.
pub(crate) fn images(mut bytes: &[u8]) -> Result<Vec<&[u8]>> {
    let mut objects = Vec::new();
    while !bytes.is_empty() {
        let header = bytes.get(..32).ok_or_else(|| malformed("truncated header"))?;
        if !header.starts_with(MAGIC) {
            return Err(malformed("invalid magic"));
        }
        let version = u32::from_le_bytes(header[4..8].try_into().unwrap());
        if version != 1 {
            return Err(Error::Unsupported(format!("LLVM offload package version {version}")));
        }
        let total = field(header, 8)?;
        let record = bytes.get(..total).ok_or_else(|| malformed("truncated record"))?;
        let entry_offset = field(header, 16)?;
        let entry_size = field(header, 24)?;
        if entry_offset < header.len() || entry_size < 40 {
            return Err(malformed("invalid entry layout"));
        }
        let entry = slice(record, entry_offset, entry_size)?;
        // The packager derives the kind from the extension, so an input ending in .co has IMG_None.
        let kind = u16::from_le_bytes(entry[..2].try_into().unwrap());
        if matches!(kind, 0 | 1) {
            let offset = field(entry, 24)?;
            let size = field(entry, 32)?;
            if offset < entry_offset + entry_size {
                return Err(malformed("image overlaps metadata"));
            }
            objects.push(slice(record, offset, size)?);
        }
        bytes = &bytes[total..];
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
