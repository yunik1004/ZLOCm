//! Unit tests of `zlocm-isa/src/gfx12.rs`, compiled as its `tests` module (private items in reach).

use super::*;

fn le(ws: &[u32]) -> Vec<u8> {
    ws.iter().flat_map(|w| w.to_le_bytes()).collect()
}

/// Every instruction ROCm's disassembler printed for the gfx1250 test code objects, decoded from its encoding
/// words: same mnemonic (a dual-issue instruction's X and Y), same length.
#[test]
fn decodes_what_llvm_objdump_printed() {
    let mut n = 0;
    for s in [
        include_str!("../../data/gfx1250/basic.s"),
        include_str!("../../data/gfx1250/features.s"),
        include_str!("../../data/gfx1250/cooperative.s"),
    ] {
        for line in s.lines() {
            let Some((asm, enc)) = line.trim().split_once("//") else { continue };
            let Some((_, words)) = enc.split_once(": ") else { continue };
            let words: Vec<u32> = words
                .split_whitespace()
                .take_while(|w| !w.starts_with('<'))
                .map(|w| u32::from_str_radix(w, 16).unwrap())
                .collect();
            let strip = |m: &str| -> String {
                ["_e64_dpp", "_dpp", "_e32", "_e64"].iter().fold(m.to_string(), |m, s| m.trim_end_matches(s).into())
            };
            let i = decode(&le(&words), 0).unwrap_or_else(|e| panic!("{line}: {e}"));
            assert_eq!(i.name, strip(asm.split_whitespace().next().unwrap()), "{line}");
            assert_eq!(i.len as usize, 4 * words.len(), "{line}");
            if let Some((_, y)) = asm.split_once("::") {
                assert_eq!(i.dual.as_ref().map(|d| d.name), Some(y.split_whitespace().next().unwrap()), "{line}");
            }
            n += 1;
        }
    }
    assert!(n > 1000, "only {n} instructions in the data");
}

#[test]
fn fields_of_known_encodings() {
    // s_load_b32 s5, s[2:3], s7 offset:0x10
    let i = decode(&le(&[0xF4000141, 0x0E000010]), 0).unwrap();
    assert_eq!((i.dst, i.src[0], i.src[1], i.imm), (Operand::S(5), Operand::S(2), Operand::S(7), 0x10));
    // s_load_b32 s5, s[2:3], -0x10: no soffset (null)
    let i = decode(&le(&[0xF4000141, 0xF8FFFFF0]), 0).unwrap();
    assert_eq!((i.src[1], i.imm), (Operand::None, -0x10));
    // s_mov_b32 s2, exec_lo; s_load_b64 s[4:5], s[2:3], m0
    assert_eq!(decode(&le(&[0xBE82007E]), 0).unwrap().src[0], Operand::S(EXEC));
    assert_eq!(decode(&le(&[0xF4002101, 0xFA000000]), 0).unwrap().src[1], Operand::S(M0));
    // global_load_b32 v1, v0, s[2:3] scale_offset
    let i = decode(&le(&[0xEE050002, 0x00010001, 0]), 0).unwrap();
    assert_eq!((i.dst, i.src[0], i.src[2], i.mods.flags), (Operand::V(1), Operand::V(0), Operand::S(2), 16));
    // global_store_b32 v1, v7, s[2:3] offset:-4
    let i = decode(&le(&[0xEE068002, 0x03800000, 0xFFFFFC01]), 0).unwrap();
    assert_eq!((i.dst, i.src[0], i.src[1], i.imm), (Operand::None, Operand::V(1), Operand::V(7), -4));
    // global_atomic_add_u32 v5, v1, v7, s[2:3] th:TH_ATOMIC_RETURN
    assert_eq!(decode(&le(&[0xEE0D4002, 0x03900005, 1]), 0).unwrap().mods.cache & 1, 1);
    // scratch_load_b32 v5, off, s3; scratch_load_b32 v5, v1, off
    let i = decode(&le(&[0xED050003, 5, 0]), 0).unwrap();
    assert_eq!((i.src[0], i.src[2]), (Operand::None, Operand::S(3)));
    let i = decode(&le(&[0xED05007C, 0x00020005, 1]), 0).unwrap();
    assert_eq!((i.src[0], i.src[2]), (Operand::V(1), Operand::None));
    // buffer_load_b32 v5, v1, s[4:7], s8 offen offset:16
    let i = decode(&le(&[0xC4050008, 0x40800805, 0x00001001]), 0).unwrap();
    assert_eq!(
        (i.dst, i.src, i.imm, i.mods.flags),
        (Operand::V(5), [Operand::V(1), Operand::S(4), Operand::S(8)], 16, 1)
    );
    // ds_load_2addr_b32 v[4:5], v1 offset0:3 offset1:9
    let i = decode(&le(&[0xD8DC0903, 0x04000001]), 0).unwrap();
    assert_eq!((i.name, i.dst, i.src[0], i.imm), ("ds_load_2addr_b32", Operand::V(4), Operand::V(1), 0x903));
    // v_cmpx_gt_i32_e64 s3, v0 writes exec
    let i = decode(&le(&[0xD4C4007E, 0x00020003]), 0).unwrap();
    assert_eq!((i.dst, i.src[0], i.src[1]), (Operand::S(EXEC), Operand::S(3), Operand::V(0)));
    // v_add_co_u32 v5, s7, v1, v2; v_add_co_ci_u32_e64 v1, s5, v2, v3, s6
    let i = decode(&le(&[0xD7000705, 0x00020501]), 0).unwrap();
    assert_eq!((i.dst, i.sdst), (Operand::V(5), Operand::S(7)));
    let i = decode(&le(&[0xD5200501, 0x001A0702]), 0).unwrap();
    assert_eq!((i.sdst, i.src[2]), (Operand::S(5), Operand::S(6)));
    // v_mov_b64_e32 v[4:5], lit64(0x1234567800000000)
    let i = decode(&le(&[0x7E083AFE, 0, 0x12345678]), 0).unwrap();
    assert_eq!((i.len, i.src[0]), (12, Operand::Lit64(0x1234_5678_0000_0000)));
    // v_bitop3_b32 v5, v1, v2, v3 bitop3:0x96: the truth table in neg, abs and omod, as on gfx950
    let i = decode(&le(&[0xD6340205, 0xD40E0501]), 0).unwrap();
    assert_eq!((i.mods.neg, i.mods.abs, i.mods.omod), (0x96 & 7, 0x96 >> 3 & 7, 0x96 >> 6));
    // v_add_f32_e64_dpp v5, v3, v4 row_shr:1; v_mov_b32_dpp v5, v3 dpp8:[7,6,5,4,3,2,1,0]
    let i = decode(&le(&[0xD5030005, 0x000208FA, 0xFF011103]), 0).unwrap();
    assert_eq!((i.len, i.src[0], i.mods.dpp, i.mods.dpp8), (12, Operand::V(3), Some(0xFF011103), false));
    let i = decode(&le(&[0x7E0A02E9, 0x05397703]), 0).unwrap();
    assert_eq!((i.src[0], i.mods.dpp, i.mods.dpp8), (Operand::V(3), Some(0x05397703), true));
}

#[test]
fn dual_issue_operands() {
    // v_dual_mov_b32 v2, 0x1234 :: v_dual_mov_b32 v7, 0x1234: one literal for both
    let i = decode(&le(&[0xCA1000FF, 0x020600FF, 0x1234]), 0).unwrap();
    let y = i.dual.as_deref().unwrap();
    assert_eq!((i.len, i.dst, i.src[0]), (12, Operand::V(2), Operand::Lit(0x1234)));
    assert_eq!((y.len, y.dst, y.src[0]), (0, Operand::V(7), Operand::Lit(0x1234)));
    // v_dual_fmaak_f32 v2, v3, v4, 0x1234 :: v_dual_mov_b32 v7, v8
    let i = decode(&le(&[0xC8500903, 0x02060108, 0x1234]), 0).unwrap();
    assert_eq!(i.src, [Operand::V(3), Operand::V(4), Operand::Lit(0x1234)]);
    // v_dual_cndmask_b32 v2, v3, v4 :: v_dual_cndmask_b32 v7, v8, v9: vcc
    let i = decode(&le(&[0xCA520903, 0x02061308]), 0).unwrap();
    assert_eq!(i.dual.as_deref().unwrap().src, [Operand::V(8), Operand::V(9), Operand::S(VCC)]);
    // v_dual_fma_f32 v2, v3, -v4, v5 :: v_dual_fma_f32 v7, v8, v9, -v10
    let i = decode(&le(&[0xCF4D3103, 0x05044508, 0x070A0902]), 0).unwrap();
    let y = i.dual.as_deref().unwrap();
    assert_eq!((i.dst, i.src, i.mods.neg), (Operand::V(2), [Operand::V(3), Operand::V(4), Operand::V(5)], 2));
    assert_eq!((y.dst, y.src, y.mods.neg), (Operand::V(7), [Operand::V(8), Operand::V(9), Operand::V(10)], 4));
    // v_dual_mov_b32 v2, v3 :: v_dual_bitop2_b32 v7, v8, v9 bitop3:0x80
    let y = *decode(&le(&[0xCF212103, 0x00000108, 0x07800902]), 0).unwrap().dual.unwrap();
    assert_eq!((y.name, y.src, y.imm), ("v_dual_bitop2_b32", [Operand::V(8), Operand::V(9), Operand::Int(0)], 0x80));
    // v_dual_cndmask_b32 v2, v3, v4, s5 :: v_dual_cndmask_b32 v7, v8, v9, s5
    let i = decode(&le(&[0xCF249103, 0x05040108, 0x07050902]), 0).unwrap();
    assert_eq!(i.src[2], Operand::S(5));
}
