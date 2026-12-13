//! ROCr metadata packet version 0.0 and its gfx1250 launch descriptor.

use zlocm_hip_sys::AqlPrefetchRegion;
use zlocm_hsa_sys::*;

pub(crate) const BYTES: usize = 256;
pub(crate) const HEADERS: [usize; 4] = [0, 64, 128, 192];
pub(crate) const INVALID: u32 = HSA_PACKET_TYPE_INVALID;
const DESCRIPTOR: usize = 204;
const PREFETCH: usize = 224;
const UNIT: u32 = 256;
const MASK24: u32 = (1 << 24) - 1;

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

/// Reads the prefetch tiles accompanying a published dispatch. The remaining metadata preload fields are an
/// optimization for loading the same kernel descriptor and argument words already read by the runtime.
pub(crate) fn prefetch(
    packet: &[u8; BYTES],
    packet_type: u32,
    args: &[u8],
) -> Result<Option<[AqlPrefetchRegion; 2]>, hsa_status_t> {
    let header = word(packet, 0);
    if header & 0xff == INVALID {
        return Ok(None);
    }
    let invalid = HSA_STATUS_ERROR_INVALID_PACKET_FORMAT;
    let unsupported = HSA_STATUS_ERROR_NOT_SUPPORTED;
    if header != packet_type || HEADERS[1..].iter().any(|&at| word(packet, at) != header) {
        return Err(invalid);
    }
    let descriptor = &packet[DESCRIPTOR..];
    match descriptor[0] {
        0 => return Ok(None),
        1 => {}
        _ => return Err(unsupported),
    }
    if descriptor[3] != 0
        || descriptor[10..14].iter().any(|&b| b != 0)
        || word(descriptor, 16) != 0
        || word(descriptor, 4) & !0x3ff != 0
    {
        return Err(invalid);
    }
    // AMD-specific dispatch priority, power-management and shader-engine scheduling overrides.
    if descriptor[1..3].iter().any(|&b| b != 0)
        || descriptor[4..10].iter().any(|&b| b != 0)
        || descriptor[14..16].iter().any(|&b| b != 0)
    {
        return Err(unsupported);
    }
    let mut regions = [AqlPrefetchRegion::default(); 2];
    for (i, region) in regions.iter_mut().enumerate() {
        let at = PREFETCH + i * 16;
        let [control, low, high, stride] = std::array::from_fn(|word_index| word(packet, at + 4 * word_index));
        let mode = stride >> 30;
        if mode == 0 {
            continue;
        }
        let temporal = (control >> 1) & 3;
        let scope = (control >> 3) & 3;
        let permission = (low >> 4) & 3;
        if mode == 3 || scope < 2 || permission == 3 || low & 0xc0 != 0 || high >> 25 != 0 || stride & 0x3f00_0000 != 0
        {
            return Err(invalid);
        }
        if temporal & 1 != 0 || scope != 2 || permission != 0 {
            return Err(unsupported);
        }
        let address = match mode {
            1 => (u64::from(high) << 32) | u64::from(low & !0xff),
            2 => {
                let offset = (low >> 8) as usize;
                if high != 0 || offset >= 4096 || !offset.is_multiple_of(8) {
                    return Err(invalid);
                }
                let pointer = args.get(offset..offset + 8).ok_or(invalid)?;
                u64::from_le_bytes(pointer.try_into().unwrap())
            }
            _ => unreachable!(),
        };
        let width = (((control >> 5) & 0x7ff) + 1) * UNIT;
        let height = (control >> 16) + 1;
        let stride = (stride & MASK24) * UNIT;
        if address == 0 || !address.is_multiple_of(u64::from(UNIT)) {
            return Err(invalid);
        }
        *region = AqlPrefetchRegion { address, width, height, stride, high: temporal >> 1 };
    }
    Ok(regions.iter().any(|r| r.width != 0).then_some(regions))
}
