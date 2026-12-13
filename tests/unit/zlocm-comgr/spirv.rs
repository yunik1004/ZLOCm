use super::*;

const LEGACY: &[u8] = include_bytes!("../../data/spirv/link_second.spv");

fn decode_words(data: &[u8], decode: fn([u8; 4]) -> u32) -> Vec<u32> {
    let (chunks, tail) = data.as_chunks::<4>();
    assert!(tail.is_empty());
    chunks.iter().copied().map(decode).collect()
}

fn marker_length_id(code: &[Instruction<'_>], marker: u32) -> u32 {
    let var = definition(code, OP_VARIABLE, 2, marker).unwrap();
    let pointer = definition(code, OP_TYPE_POINTER, 1, var[1]).unwrap();
    definition(code, OP_TYPE_ARRAY, 1, pointer[3]).unwrap()[3]
}

#[test]
fn replaces_only_the_legacy_marker_type() {
    let original = decode_words(LEGACY, u32::from_le_bytes);
    let original_code = instructions(&original).unwrap();
    let original_marker = marker_id(&original_code).unwrap();
    let original_length = marker_length_id(&original_code, original_marker);

    let normalized = normalize_embedded_marker(LEGACY).unwrap();
    let updated = decode_words(&normalized, u32::from_le_bytes);
    let updated_code = instructions(&updated).unwrap();
    assert_eq!(marker_id(&updated_code), Some(original_marker));
    let updated_length = marker_length_id(&updated_code, original_marker);
    assert_eq!(definition(&updated_code, OP_CONSTANT, 2, updated_length).unwrap()[3], 1);
    assert_eq!(
        definition(&updated_code, OP_CONSTANT, 2, original_length),
        definition(&original_code, OP_CONSTANT, 2, original_length)
    );
    assert!(normalize_embedded_marker(&normalized).is_none());
}

#[test]
fn preserves_word_byte_order_and_ignores_other_globals() {
    let mut words = decode_words(LEGACY, u32::from_le_bytes);
    let big_endian: Vec<_> = words.iter().flat_map(|word| word.to_be_bytes()).collect();
    let normalized = normalize_embedded_marker(&big_endian).unwrap();
    assert_eq!(
        decode_words(&normalized, u32::from_be_bytes),
        decode_words(&normalize_embedded_marker(LEGACY).unwrap(), u32::from_le_bytes)
    );

    let code = instructions(&words).unwrap();
    let marker = marker_id(&code).unwrap();
    let name = code.iter().find(|i| i.opcode() == OP_NAME && i.words[1] == marker).unwrap();
    let first_byte = name.offset + 2;
    words[first_byte] ^= 1;
    let renamed: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
    assert!(normalize_embedded_marker(&renamed).is_none());
    assert!(normalize_embedded_marker(&LEGACY[..LEGACY.len() - 1]).is_none());
}
