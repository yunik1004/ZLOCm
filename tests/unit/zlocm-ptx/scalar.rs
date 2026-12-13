//! Unit tests of `zlocm-ptx/src/scalar.rs`, compiled as its `tests` module (private items in reach).

use super::*;
use crate::tests::common;

#[test]
fn rounding_and_flushing_follow_the_class_fields() {
    let add = "\tadd.rn.f32 %t0, %t1, %t2;\n";
    // f32 toward zero (MODE[1:0] = 3), denormals kept (MODE[5:4] = 3).
    assert_eq!(rewrite(add, Class::F32, 0x33), "\tadd.rz.f32 %t0, %t1, %t2;\n");
    // Flushed (MODE[5:4] = 0), rounding up: after the rounding, before the type.
    assert_eq!(rewrite(add, Class::F32, 0x01), "\tadd.rp.ftz.f32 %t0, %t1, %t2;\n");
    // The f16 / f64 fields do not touch an f32 instruction.
    assert_eq!(rewrite(add, Class::F32, 0xCC | 0x30), add);
    // f16 arithmetic toward zero by hand (truncated from its exact value, PTX's f16 rounds to nearest only); a
    // conversion to f16 toward zero.
    let f16 = "\t{ .reg .b16 %h;\n\tcvt.rn.f16.f32 %h, %t1;\n\tadd.rn.f16 %h, %h, %h;\n\t}\n";
    let got = rewrite(f16, Class::F16, 0xCC);
    assert!(got.contains("cvt.rz.f16.f32") && got.contains("add.rz.f64") && !got.contains("add.rn.f16"), "{got}");
    // Denormals flushed on output only (MODE[5:4] = 1): the result flushed by hand, the sources as they are.
    let got = rewrite(add, Class::F32, 0x10);
    assert!(got.contains("add.rn.f32 %zr, %zs0, %zs1") && got.contains("selp.b32 %zr"), "{got}");
    assert!(got.contains("mov.b32 %zs0, %t1") && got.contains("mov.b32 %t0, %zr"), "{got}");
    // f64 denormals flushed (MODE[7:6] = 0), which PTX has no .ftz for.
    let got = rewrite("\tmul.rn.f64 %d0, %d1, %d2;\n", Class::F64, 0x00);
    assert!(got.contains("mul.rn.f64 %zr") && got.contains("selp.b64 %zs0") && got.contains("selp.b64 %zr"), "{got}");
    // Compares and integer operations stay.
    let other = "\tsetp.lt.f32 %p0, %t1, %t2;\n\tadd.u32 %t3, %t3, 1;\n";
    assert_eq!(rewrite(other, Class::F32, 0x03), other);
}

#[test]
fn copies_of_code_get_their_own_labels() {
    let text = "ZX1:\n\t@%p0 bra ZX1;\n\tbra ZX10;\n";
    assert_eq!(relabel(text, "_m1"), "ZX1_m1:\n\t@%p0 bra ZX1_m1;\n\tbra ZX10;\n");
}

#[test]
fn instructions_follow_the_mode_fields_of_their_type() {
    let none = [Operand::None; 3];
    let inst = |name: &'static str, format| common::inst(format, name, Operand::V(0), none);
    assert!(class(&inst("v_add_f32", Format::Vop2)) == Some(Class::F32));
    assert!(class(&inst("v_cvt_f16_f32", Format::Vop1)) == Some(Class::F16));
    assert!(class(&inst("v_fma_f64", Format::Vop3)) == Some(Class::F64));
    assert!(class(&inst("v_exp_f32", Format::Vop1)).is_none());
    assert!(class(&inst("v_mfma_f32_16x16x16_f16", Format::Vop3p)).is_none());
}

/// Float exceptions: each float statement's flags go into TRAPSTS for its lane's half, and an enabled one traps;
/// other statements are left alone.
#[test]
fn exceptions_flag_and_trap() {
    let text = "\tmov.b32 %t0, %v1_0;\n\tmul.rn.f32 %t1, %t0, %t0;\n\tmul.rn.f32 %t2, %v1_1, %v1_1;\n";
    let got = exceptions(text, 2, Some(1 << 3));
    assert!(got.starts_with("\tmov.b32 %t0, %v1_0;\n"), "{got}");
    assert!(got.contains("@!%ex0 mov.b32 %xf, 0") && got.contains("@!%ex1 mov.b32 %xf, 0"), "{got}");
    assert!(got.contains("mul.rm.f32 %xz") && got.contains("mul.rp.f32 %xu"), "{got}");
    assert!(got.contains("or.b32 %s129, %s129, %xf") && got.contains("and.b32 %xe, %xf, 0x8"), "{got}");
    assert!(got.contains("@%xq trap"), "{got}");
    // Nothing enabled: flags only.
    assert!(!exceptions(text, 2, Some(0)).contains("trap"));
    // MODE at run time.
    assert!(exceptions(text, 1, None).contains("shr.u32 %xe, %s128, 12"));
}
