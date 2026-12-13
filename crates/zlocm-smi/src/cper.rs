//! CPER section parsing for the AMD SMI 26.2.2 AFID decoder. Offsets and GUIDs follow `amd_smi_cper.h` and
//! `amd_smi_cper.cc` in ROCm 7.2.4. The decoder receives register arrays only after the parser checks their sizes.

use std::ffi::c_int;
use std::mem::{offset_of, size_of};
use zlocm_smi_sys::amdsmi_cper_hdr_t;
use zlocm_smi_sys::amdsmi_status_t::*;

const HEADER: usize = size_of::<amdsmi_cper_hdr_t>();
const DESCRIPTOR: usize = 72;
const CONTEXT: usize = 128;
const REGISTER_WORDS: usize = 16;
const CRASH_DUMP: [u8; 16] =
    [0x78, 0x0c, 0xac, 0x32, 0x23, 0x26, 0xf6, 0x48, 0xb0, 0xd0, 0x73, 0x65, 0x72, 0x5f, 0xd6, 0xae];
const NONSTANDARD: [u8; 16] =
    [0x78, 0x0c, 0xac, 0x32, 0x23, 0x26, 0xf6, 0x48, 0x81, 0xa2, 0xac, 0x69, 0x17, 0x80, 0x55, 0x1d];
const PROCESSOR: [u8; 16] =
    [0xb0, 0xa0, 0x3e, 0xdc, 0x44, 0xa1, 0x97, 0x47, 0xb9, 0x5b, 0x53, 0xfa, 0x24, 0x2b, 0x6e, 0x1d];

unsafe extern "C" {
    fn decode_afid(registers: *const u64, words: usize, flags: u32, revision: u16, context_type: u16) -> c_int;
}

fn word(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..][..4].try_into().unwrap())
}

fn short(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(bytes[offset..][..2].try_into().unwrap())
}

/// The AFIDs in descriptor order. A malformed section is skipped and the other sections still decode.
pub fn afids(buffer: &[u8]) -> Result<impl Iterator<Item = u64> + '_, Type> {
    let header = buffer.get(..HEADER).ok_or(AMDSMI_STATUS_UNEXPECTED_SIZE)?;
    let length = word(header, offset_of!(amdsmi_cper_hdr_t, record_length)) as usize;
    if length > buffer.len() {
        return Err(AMDSMI_STATUS_UNEXPECTED_SIZE);
    }
    if &header[..4] != b"CPER" {
        return Err(AMDSMI_STATUS_UNEXPECTED_DATA);
    }
    let count = short(header, offset_of!(amdsmi_cper_hdr_t, sec_cnt)) as usize;
    let descriptors_end = HEADER + count * DESCRIPTOR;
    let record = &buffer[..length];
    let descriptors = record.get(HEADER..descriptors_end).ok_or(AMDSMI_STATUS_UNEXPECTED_SIZE)?;
    Ok(descriptors.as_chunks::<DESCRIPTOR>().0.iter().filter_map(move |d| {
        let offset = word(d, 0) as usize;
        if offset < descriptors_end {
            return None;
        }
        let size = word(d, 4) as usize;
        let section = record.get(offset..)?.get(..size)?;
        let guid: [u8; 16] = d[16..32].try_into().unwrap();
        decode(section, guid, word(d, 12), u16::from(d[9]))
    }))
}

fn decode(section: &[u8], guid: [u8; 16], flags: u32, revision: u16) -> Option<u64> {
    let words = match guid {
        // The pinned decoder reads four words from both boot and fatal crash dumps.
        CRASH_DUMP => 4,
        NONSTANDARD | PROCESSOR => {
            let mask = word(section.get(..4)?, 0);
            if (mask >> 2) & 63 != (mask >> 8) & 63 {
                return None;
            }
            REGISTER_WORDS
        }
        _ => return None,
    };
    let context = section.get(CONTEXT..)?.get(..16 + words * size_of::<u64>())?;
    let context_type = short(context, 0);
    let mut registers = [0; REGISTER_WORDS];
    for (register, &bytes) in registers.iter_mut().zip(context[16..].as_chunks::<8>().0) {
        *register = u64::from_le_bytes(bytes);
    }
    // SAFETY: the decoder receives the exact number of aligned, initialized registers for this section.
    let id = unsafe { decode_afid(registers.as_ptr(), words, flags, revision, context_type) };
    u64::try_from(id).ok()
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-smi/cper.rs"]
mod tests;
