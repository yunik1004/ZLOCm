//! Normalizes the empty embedded-bitcode marker written by older Clang SPIR-V toolchains.

const MAGIC: u32 = 0x0723_0203;
const HEADER_WORDS: usize = 5;
const OP_NAME: u16 = 5;
const OP_TYPE_INT: u16 = 21;
const OP_TYPE_ARRAY: u16 = 28;
const OP_TYPE_POINTER: u16 = 32;
const OP_CONSTANT: u16 = 43;
const OP_CONSTANT_NULL: u16 = 46;
const OP_VARIABLE: u16 = 59;
const CROSS_WORKGROUP: u32 = 5;
const MARKER_NAME: &[u8] = b"llvm.embedded.module\0";

struct Instruction<'a> {
    offset: usize,
    words: &'a [u32],
}

impl Instruction<'_> {
    fn opcode(&self) -> u16 {
        self.words[0] as u16
    }
}

fn instructions(words: &[u32]) -> Option<Vec<Instruction<'_>>> {
    let mut list = Vec::new();
    let mut offset = HEADER_WORDS;
    while let Some(&header) = words.get(offset) {
        let count = (header >> 16) as usize;
        if count == 0 {
            return None;
        }
        let end = offset.checked_add(count)?;
        list.push(Instruction { offset, words: words.get(offset..end)? });
        offset = end;
    }
    Some(list)
}

fn definition<'a>(code: &[Instruction<'a>], opcode: u16, result: usize, id: u32) -> Option<&'a [u32]> {
    code.iter().find(|i| i.opcode() == opcode && i.words.get(result) == Some(&id)).map(|i| i.words)
}

fn marker_id(code: &[Instruction<'_>]) -> Option<u32> {
    code.iter().filter(|i| i.opcode() == OP_NAME).find_map(|i| {
        let [_, id, name @ ..] = i.words else { return None };
        let mut bytes = name.iter().flat_map(|word| word.to_le_bytes());
        (bytes.by_ref().take(MARKER_NAME.len()).eq(MARKER_NAME.iter().copied()) && bytes.all(|b| b == 0)).then_some(*id)
    })
}

fn rewrite_marker(words: &mut Vec<u32>) -> Option<()> {
    let code = instructions(words)?;
    let marker = marker_id(&code)?;
    let var = code.iter().find(|i| i.opcode() == OP_VARIABLE && i.words.get(2) == Some(&marker))?;
    let [var_op, pointer_id, _, CROSS_WORKGROUP, initializer_id] = var.words else { return None };
    let [ptr_op, _, CROSS_WORKGROUP, array_id] = definition(&code, OP_TYPE_POINTER, 1, *pointer_id)? else {
        return None;
    };
    let [array_op, _, element_id, len_id] = definition(&code, OP_TYPE_ARRAY, 1, *array_id)? else { return None };
    let [_, _, 8, 0] = definition(&code, OP_TYPE_INT, 1, *element_id)? else { return None };
    let [null_op, initializer_type, _] = definition(&code, OP_CONSTANT_NULL, 2, *initializer_id)? else {
        return None;
    };
    if initializer_type != array_id {
        return None;
    }
    let length = definition(&code, OP_CONSTANT, 2, *len_id)?;
    let [_, len_type, _, u32::MAX, rest @ ..] = length else { return None };
    let [_, _, width, 0] = definition(&code, OP_TYPE_INT, 1, *len_type)? else { return None };
    if !matches!((*width, rest), (32, []) | (64, [0])) {
        return None;
    }

    // Use private types and constants for the marker so a kernel's other globals keep their original types.
    let bound = words[3];
    let end = bound.checked_add(4)?;
    let [new_len, new_array, new_pointer, new_null] = [bound, bound + 1, bound + 2, bound + 3];
    let mut replacement = length.to_vec();
    replacement[2] = new_len;
    replacement[3] = 1;
    replacement.extend([*array_op, new_array, *element_id, new_len]);
    replacement.extend([*ptr_op, new_pointer, CROSS_WORKGROUP, new_array]);
    replacement.extend([*null_op, new_array, new_null]);
    replacement.extend([*var_op, new_pointer, marker, CROSS_WORKGROUP, new_null]);
    let start = var.offset;
    let stop = start + var.words.len();
    words[3] = end;
    words.splice(start..stop, replacement);
    Some(())
}

/// Converts the legacy empty marker to a one-byte zero array, as current Clang does (LLVM #166950).
pub(crate) fn normalize_embedded_marker(data: &[u8]) -> Option<Vec<u8>> {
    let (chunks, remainder) = data.as_chunks::<4>();
    if chunks.len() < HEADER_WORDS || !remainder.is_empty() {
        return None;
    }
    let big_endian = match chunks[0] {
        magic if magic == MAGIC.to_le_bytes() => false,
        magic if magic == MAGIC.to_be_bytes() => true,
        _ => return None,
    };
    let decode = if big_endian { u32::from_be_bytes } else { u32::from_le_bytes };
    let encode = if big_endian { u32::to_be_bytes } else { u32::to_le_bytes };
    let mut words: Vec<_> = chunks.iter().copied().map(decode).collect();
    rewrite_marker(&mut words)?;
    Some(words.into_iter().flat_map(encode).collect())
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-comgr/spirv.rs"]
mod tests;
