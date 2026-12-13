//! Unit tests of `zlocm-ptx/src/valu12.rs`, compiled as its `tests` module (private items in reach).

use super::*;

#[test]
fn names_split_into_operation_and_element() {
    let f = |fk| Elem::F(fk);
    for (name, op, elem, packed) in [
        ("v_minimum3_f32", "minimum3", f(Fk::F32), false),
        ("v_pk_min3_num_f16", "min3_num", f(Fk::F16), true),
        ("v_pk_fma_bf16", "fma", f(Fk::Bf16), true),
        ("v_pk_add_max_u16", "add_max", Elem::I { bits: 16, signed: false }, true),
        ("v_max_i64", "max", Elem::I { bits: 64, signed: true }, false),
    ] {
        assert!(parse(name) == Some((op, elem, packed)), "{name}");
    }
    // gfx9.rs's instructions stay there.
    for name in [
        "v_add_f16",
        "v_add_u16",
        "v_pk_add_f16",
        "v_pk_max_i16",
        "v_min_f32",
        "v_fma_f32",
        "v_max3_i32",
        "v_med3_f16",
        "v_add_i16",
    ] {
        assert!(parse(name).is_none(), "{name}");
    }
}

#[test]
fn true16_registers_name_halves() {
    let mut em = Em::new(1);
    em.family = Family::Gfx12;
    let mut i = crate::tests::common::inst(Format::Vop1, "v_not_b16", Operand::V(130), [Operand::V(3); 3]);
    assert_eq!(half_of(&em, &i, i.dst, 3), (Operand::V(2), true));
    assert_eq!(half_of(&em, &i, i.src[0], 0), (Operand::V(3), false));
    i.format = Format::Vop3;
    i.mods.op_sel = 0b1001;
    assert_eq!(half_of(&em, &i, i.dst, 3), (Operand::V(130), true));
    assert_eq!(half_of(&em, &i, i.src[0], 0), (Operand::V(3), true));
    assert_eq!(half_of(&em, &i, i.src[1], 1), (Operand::V(3), false));
}

/// Encoding 0 is v_illegal on gfx1250, which traps and ends the path; v_s_* write the SGPR their VDST names.
#[test]
fn gfx1250_illegal_and_pseudo_scalar_decode() {
    let i = zlocm_isa::gfx12::decode(&[0; 4], 0).unwrap();
    assert_eq!((i.name, i.len), ("v_illegal", 4));
    let mut em = Em::new(1);
    em.family = Family::Gfx12;
    valu(&mut em, &i).unwrap().unwrap();
    assert!(em.body.contains("trap;"));
    // v_s_exp_f32 s4, s0
    let i = zlocm_isa::gfx12::decode(&[0x04, 0x00, 0x80, 0xd6, 0, 0, 0, 0], 0).unwrap();
    assert_eq!((i.name, i.dst, i.src[0]), ("v_s_exp_f32", Operand::S(4), Operand::S(0)));
}

/// A VOP3P source through DPP16 takes no abs / neg from the DPP dword (CDNA5 ISA 7.9); a VOP2 one does.
#[test]
fn dpp16_modifiers_skip_vop3p() {
    for (format, mods) in [(Format::Vop3p, false), (Format::Vop2, true)] {
        let mut em = Em::new(1);
        em.family = Family::Gfx12;
        let mut i = crate::tests::common::inst(format, "v_x", Operand::V(1), [Operand::V(2); 3]);
        i.mods.dpp = Some(0xFFF0_00E4);
        for k in 0..2 {
            vsrc(&mut em, &i, k, 0, Ty::F32).unwrap();
        }
        // abs and neg are sign-bit operations.
        let (abs, neg) = (em.body.contains("0x7FFFFFFF"), em.body.contains("0x80000000"));
        assert_eq!(abs && neg, mods, "{format:?}");
    }
}
