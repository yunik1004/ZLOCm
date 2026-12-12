//! Unit tests of `zlocm-ptx/src/gfx9.rs`, compiled as its `tests` module (private items in reach).

use super::*;

fn setreg_imm(hwreg: u32, offset: u32, size: u32, value: u32) -> Inst {
    Inst {
        offset: 0,
        len: 8,
        format: Format::Sopk,
        op: 0,
        name: "s_setreg_imm32_b32",
        dst: Operand::None,
        sdst: Operand::None,
        src: [Operand::Lit(value), Operand::None, Operand::None],
        imm: (hwreg | offset << 6 | (size - 1) << 11) as i32,
        mods: Default::default(),
        dual: None,
    }
}

#[test]
fn mode_denormal_writes_are_kept_for_getreg() {
    let mut em = Em::new(2);
    // CK's attention kernels keep f32 denormals: MODE[5:4] = 3.
    setreg(&mut em, &setreg_imm(1, 4, 2, 3)).unwrap();
    assert_eq!(em.mode, 0x3F0);
    let mut get = setreg_imm(1, 0, 32, 0);
    get.name = "s_getreg_b32";
    get.dst = Operand::S(5);
    get.src[0] = Operand::None;
    salu(&mut em, &get).unwrap();
    assert!(em.body.contains("mov.b32 %t0, 0x3f0"), "{}", em.body);
    // Round to nearest may be written too.
    setreg(&mut em, &setreg_imm(1, 0, 8, 0xC0)).unwrap();
    assert_eq!(em.mode, 0x3C0);
}

#[test]
fn other_mode_writes_are_refused() {
    let mut em = Em::new(2);
    // Another rounding mode, another field of MODE, another register, a value from a register.
    assert!(setreg(&mut em, &setreg_imm(1, 0, 4, 3)).is_err());
    assert!(setreg(&mut em, &setreg_imm(1, 8, 2, 0)).is_err());
    assert!(setreg(&mut em, &setreg_imm(2, 0, 1, 0)).is_err());
    let mut from_reg = setreg_imm(1, 4, 2, 3);
    from_reg.src[0] = Operand::S(4);
    assert!(setreg(&mut em, &from_reg).is_err());
    assert_eq!(em.mode, 0x3C0);
}

#[test]
fn sixteen_bit_medians_are_vector_instructions() {
    for name in ["v_med3_i16", "v_med3_u16"] {
        assert!(VALU.iter().any(|r| r.0 == name), "{name}");
    }
}

/// VOP3 abs and neg of a conversion from a 16-bit float act on its sign, bit 15 (PyTorch's f16 losses take
/// `v_cvt_f32_f16_e64 v14, |v12|`).
#[test]
fn sixteen_bit_conversions_keep_their_source_modifiers() {
    for (name, abs, neg) in [("v_cvt_f32_f16", 1, 0), ("v_cvt_f32_bf16", 0, 1)] {
        let mut em = Em::new(2);
        let mut i = setreg_imm(0, 0, 1, 0);
        i.format = Format::Vop3;
        i.name = name;
        i.dst = Operand::V(14);
        i.src[0] = Operand::V(12);
        i.mods.abs = abs;
        i.mods.neg = neg;
        valu(&mut em, &i).unwrap();
        let op = if abs == 1 { "and.b32 %t0, %v12_0, 0x7FFF" } else { "xor.b32 %t0, %v12_0, 0x8000" };
        assert!(em.body.contains(op), "{name}: {}", em.body);
    }
}
