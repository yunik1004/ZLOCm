//! The per-GPU `HSA_CU_MASK` syntax used by ROCr's `Flag::parse_masks`.

use std::collections::BTreeMap;

fn indices(text: &str, max: u32) -> Option<Vec<u32>> {
    let mut ids = Vec::new();
    for item in text.split_terminator(',') {
        let (start, end) = item.split_once('-').map_or((item, item), |(start, end)| {
            // ROCr's splitter ignores an empty final field.
            (start, if end.is_empty() { start } else { end })
        });
        let (start, end) = (start.parse::<u32>().ok()?, end.parse::<u32>().ok()?);
        if end < start {
            return None;
        }
        ids.extend(start..=end.min(max));
    }
    ids.sort_unstable();
    (!ids.is_empty() && ids.windows(2).all(|pair| pair[0] != pair[1])).then_some(ids)
}

fn mask(text: &str, max_cu: u32) -> Option<Vec<u32>> {
    if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        if !hex.bytes().all(|ch| ch.is_ascii_hexdigit()) {
            return None;
        }
        let mut words = hex
            .as_bytes()
            .rchunks(8)
            .take(max_cu as usize / 32 + 1)
            .map(|chunk| u32::from_str_radix(std::str::from_utf8(chunk).ok()?, 16).ok())
            .collect::<Option<Vec<_>>>()?;
        words.truncate(words.iter().rposition(|&word| word != 0)? + 1);
        Some(words)
    } else {
        let ids = indices(text, max_cu)?;
        let mut words = vec![0; *ids.last()? as usize / 32 + 1];
        for id in ids {
            words[id as usize / 32] |= 1 << (id % 32);
        }
        Some(words)
    }
}

/// Reads valid sets left to right and stops at the first malformed or repeated set. The topology's bounds use
/// ROCr's inclusive parser limits, with actual device widths applied later when making each queue's mask.
pub fn parse(text: &str, max_gpu: u32, max_cu: u32) -> BTreeMap<u32, Vec<u32>> {
    let text: String = text.chars().filter(|ch| !ch.is_ascii_whitespace() && *ch != '\x0b').collect();
    let mut per_gpu = BTreeMap::new();
    for set in text.split_terminator(';') {
        let mut fields = set.split_terminator(':');
        let (Some(gpus), Some(cus), None) = (fields.next(), fields.next(), fields.next()) else { break };
        let (Some(ids), Some(mask)) = (indices(gpus, max_gpu), mask(cus, max_cu)) else { break };
        if ids.iter().any(|id| per_gpu.contains_key(id)) {
            break;
        }
        per_gpu.extend(ids.into_iter().map(|id| (id, mask.clone())));
    }
    per_gpu
}

/// Checks ROCr's requirement to enable the adjacent CU pair of every selected WGP.
pub fn enables_complete_wgps(mask: &[u32]) -> bool {
    mask.iter().all(|&word| (word ^ (word >> 1)) & 0x5555_5555 == 0)
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-isa/hsa_cu_mask.rs"]
mod tests;
