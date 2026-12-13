/// A v2 record with a shared table followed by one payload per entry and no string metadata.
pub fn pack_v2(images: &[(u16, &[u8])]) -> Vec<u8> {
    let mut packed = vec![0; 32 + images.len() * 40];
    packed[..4].copy_from_slice(&[0x10, 0xff, 0x10, 0xad]);
    packed[4..8].copy_from_slice(&2u32.to_le_bytes());
    packed[16..24].copy_from_slice(&32u64.to_le_bytes());
    packed[24..32].copy_from_slice(&(images.len() as u64).to_le_bytes());
    for (index, (kind, image)) in images.iter().enumerate() {
        let offset = packed.len() as u64;
        let start = 32 + index * 40;
        let entry = &mut packed[start..start + 40];
        entry[..2].copy_from_slice(&kind.to_le_bytes());
        entry[24..32].copy_from_slice(&offset.to_le_bytes());
        entry[32..40].copy_from_slice(&(image.len() as u64).to_le_bytes());
        packed.extend_from_slice(image);
    }
    packed.resize(packed.len().next_multiple_of(8), 0);
    let size = packed.len() as u64;
    packed[8..16].copy_from_slice(&size.to_le_bytes());
    packed
}
