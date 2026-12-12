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
