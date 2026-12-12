//! Unit tests of `zlocm-isa/src/gfx9.rs`, compiled as its `tests` module (private items in reach).

use super::*;

/// Every instruction ROCm's disassembler printed for tests/data/gfx950/basic.co, decoded from its encoding words:
/// same mnemonic, same length.
#[test]
fn decodes_what_llvm_objdump_printed() {
    let s = include_str!("../../data/gfx950/basic.s");
    let mut n = 0;
    for line in s.lines() {
        let Some((asm, enc)) = line.trim().split_once("//") else { continue };
        let Some((_, words)) = enc.split_once(": ") else { continue };
        let words: Vec<u32> = words
            .split_whitespace()
            .take_while(|w| !w.starts_with('<'))
            .map(|w| u32::from_str_radix(w, 16).unwrap())
            .collect();
        let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        let mnemonic = asm.split_whitespace().next().unwrap();
        let want = mnemonic.trim_end_matches("_e32").trim_end_matches("_e64");
        let i = decode(&bytes, 0).unwrap_or_else(|e| panic!("{line}: {e}"));
        assert_eq!(i.name, want, "{line}");
        assert_eq!(i.len as usize, bytes.len(), "{line}");
        n += 1;
    }
    assert!(n > 100, "only {n} instructions in the data");
}

#[test]
fn fields_of_known_encodings() {
    let le = |ws: &[u32]| ws.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>();
    // s_load_dwordx8 s[4:11], s[0:1], 0x0
    let i = decode(&le(&[0xC00E0100, 0]), 0).unwrap();
    assert_eq!((i.name, i.dst, i.src[0], i.imm), ("s_load_dwordx8", Operand::S(4), Operand::S(0), 0));
    // s_cbranch_scc0 17 at 0x24 goes to 0x6c
    let i = decode(&le(&[0xBF840011]), 0x24).unwrap_err();
    assert_eq!(i, Error::Truncated { offset: 0x24 });
    let mut code = vec![0; 0x24];
    code.extend(le(&[0xBF840011]));
    assert_eq!(decode(&code, 0x24).unwrap().target(), 0x6c);
    // v_pk_fma_f32 v[2:3], s[12:13], s[12:13], v[2:3] op_sel:[0,1,0] op_sel_hi:[0,1,1]
    let i = decode(&le(&[0xD3B05002, 0x1408180C]), 0).unwrap();
    assert_eq!(
        (i.name, i.dst, i.src),
        ("v_pk_fma_f32", Operand::V(2), [Operand::S(12), Operand::S(12), Operand::V(2)])
    );
    assert_eq!((i.mods.op_sel, i.mods.op_sel_hi), (0b010, 0b110));
    // global_load_dwordx4 v[2:5], v1, s[4:5]
    let i = decode(&le(&[0xDC5C8000, 0x02040001]), 0).unwrap();
    assert_eq!(
        (i.format, i.dst, i.src),
        (Format::Global, Operand::V(2), [Operand::V(1), Operand::V(0), Operand::S(4)])
    );
    // v_or_b32_e32 v4, 0x100, v0: a literal
    let i = decode(&le(&[0x280800FF, 0x100]), 0).unwrap();
    assert_eq!((i.src[0], i.src[1], i.len), (Operand::Lit(0x100), Operand::V(0), 8));
    // v_cmp_gt_i32_e64 s[0:1], s6, v4
    let i = decode(&le(&[0xD0C40000, 0x00020806]), 0).unwrap();
    assert_eq!((i.name, i.dst, i.src[0], i.src[1]), ("v_cmp_gt_i32", Operand::S(0), Operand::S(6), Operand::V(4)));
}

#[test]
fn agpr_moves_name_agprs() {
    // v_accvgpr_read_b32 v3, a0 / v_accvgpr_write_b32 a1, 0 / global_load_dword a0, v2, s[4:5] (gfx950).
    let code: Vec<u8> = [0xD3D84003u32, 0x18000100, 0xD3D94001, 0x18000080, 0xDC508000, 0x00840002]
        .iter()
        .flat_map(|w| w.to_le_bytes())
        .collect();
    let i = decode_all(&code).unwrap();
    assert_eq!((i[0].dst, i[0].src[0]), (Operand::V(3), Operand::A(0)));
    assert_eq!((i[1].dst, i[1].src[0]), (Operand::A(1), Operand::Int(0)));
    assert_eq!(i[2].dst, Operand::A(0));
}

#[test]
fn matrix_instruction_fields() {
    let le = |ws: &[u32]| ws.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>();
    // v_mfma_f32_16x16x4_4b_f16 v[2:17], v[20:21], v[24:25], v[2:17] cbsz:1 abid:1 blgp:3
    let i = decode(&le(&[0xD3C90902, 0x640A3114]), 0).unwrap();
    assert_eq!(
        (i.name, i.dst, i.src),
        ("v_mfma_f32_16x16x4_4b_f16", Operand::V(2), [Operand::V(20), Operand::V(24), Operand::V(2)])
    );
    assert_eq!((i.mods.cbsz, i.mods.abid, i.mods.blgp, i.mods.neg, i.mods.clamp), (1, 1, 3, 0, false));
    // v_mfma_f32_32x32x8_f16 a[0:15], v[0:1], a[16:17], a[0:15]: acc_cd (bit 15) and B's AGPR bit (60)
    let i = decode(&le(&[0xD3CC8000, 0x14022100 | 1 << 28]), 0).unwrap();
    assert_eq!((i.dst, i.src), (Operand::A(0), [Operand::V(0), Operand::A(16), Operand::A(0)]));
    // v_mfma_f32_16x16x16_f16 v[0:3], v[4:5], v[6:7], 0: C an inline constant
    let i = decode(&le(&[0xD3CD0000, 0x02020D04]), 0).unwrap();
    assert_eq!(i.src[2], Operand::Int(0));
}

/// gfx950's scaled MFMA: the `v_mfma_ld_scale_b32` prefix's scale registers and bytes, on the MFMA after it.
#[test]
fn scaled_matrix_instruction() {
    let le = |ws: &[u32]| ws.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>();
    // v_mfma_scale_f32_32x32x64_f8f6f4 v[0:15], v[44:51], v[28:35], v[0:15], v19, v18 op_sel:[1,1,0]
    let i = decode(&le(&[0xD3AC1800, 0x00022513, 0xD3AE0800, 0x0402392C]), 0).unwrap();
    assert_eq!((i.name, i.len, i.dst), ("v_mfma_scale_f32_32x32x64_f8f6f4", 16, Operand::V(0)));
    assert_eq!(i.src, [Operand::V(44), Operand::V(28), Operand::V(0)]);
    let sc = i.mods.scale.unwrap();
    assert_eq!((sc.a, sc.b, sc.a_byte, sc.b_byte), (Operand::V(19), Operand::V(18), 1, 1));
    assert_eq!((i.mods.cbsz, i.mods.blgp), (0, 0));
}
