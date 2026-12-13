use super::*;
use crate::tests::common::inst;
use zlocm_isa::gfx9::Format;

fn vop(name: &'static str) -> Inst {
    inst(Format::Vop3, name, Operand::V(0), [Operand::V(1), Operand::V(2), Operand::V(3)])
}

/// Which instructions are checked here, and how; matrix, dot, small-float and class tests are not.
#[test]
fn checked_instructions() {
    let op = |name| checked(&vop(name)).map(|c| (c.op, c.width, c.srcs, c.packed));
    assert_eq!(op("v_rcp_f32"), Some((Op::Rcp, 32, 1, false)));
    assert_eq!(op("v_exp_legacy_f32"), Some((Op::Exp, 32, 1, false)));
    assert_eq!(op("v_sqrt_f64"), Some((Op::Sqrt, 64, 1, false)));
    assert_eq!(op("v_div_fixup_legacy_f16"), Some((Op::Fixup, 16, 3, false)));
    assert_eq!(op("v_med3_f32"), Some((Op::MinMax, 32, 3, false)));
    assert_eq!(op("v_pk_max_f16"), Some((Op::MinMax, 16, 2, true)));
    assert_eq!(op("v_cmp_lt_f32"), Some((Op::Compare { signaling: true }, 32, 2, false)));
    assert_eq!(op("v_cmpx_nge_f16"), Some((Op::Compare { signaling: true }, 16, 2, false)));
    assert_eq!(op("v_cmp_lg_f64"), Some((Op::Compare { signaling: false }, 64, 2, false)));
    for name in ["v_cmp_class_f32", "v_cmp_lt_i32", "v_add_f32", "v_dot2_f32_f16", "v_mfma_f32_32x32x8_f16"] {
        assert_eq!(op(name), None, "{name}");
    }
}

/// A DPP form is checked on the lane it reads (a shuffle), where its row and bank masks let it write.
#[test]
fn dpp_reads_the_source_lane() {
    let mut i = inst(Format::Vop2, "v_max_f32", Operand::V(0), [Operand::V(1), Operand::V(2), Operand::None]);
    i.mods.dpp = Some(0xFF01_1108);
    let mut em = Em::new(2);
    em.mode = 0x200;
    em.line("FAKE");
    wrap(&mut em, &i, 0, checked(&i).unwrap());
    let before = &em.body[..em.body.find("FAKE").unwrap()];
    assert!(before.contains("shfl.sync.idx.b32") && before.contains("%lane, 4"), "{before}");
}

/// The checks read each half's sources and active lane before the instruction, flag after it into TRAPSTS, and
/// trap where enabled; in non-IEEE mode a maximum is left alone.
#[test]
fn checks_wrap_the_instruction() {
    let i = vop("v_max_f32");
    let c = checked(&i).unwrap();
    let mut em = Em::new(2);
    em.mode = 0x200 | 1 << 12;
    em.line("FAKE");
    wrap(&mut em, &i, 0, c);
    let body = &em.body;
    let at = body.find("FAKE").unwrap();
    assert!(body[..at].contains("%ex0") && body[..at].contains("%ex1") && body[..at].contains("%v1_1"), "{body}");
    assert_eq!(body[at..].matches("or.b32 %s129, %s129").count(), 2, "{body}");
    assert!(body[at..].contains("trap"), "{body}");
    let mut em = Em::new(2);
    em.mode = 0;
    em.line("FAKE");
    wrap(&mut em, &i, 0, c);
    assert_eq!(em.body, "\tFAKE;\n");
    // rcp_iflag: the integer divide-by-zero flag only, and no trap when none is enabled.
    let i = vop("v_rcp_iflag_f32");
    let mut em = Em::new(1);
    em.mode = 0;
    wrap(&mut em, &i, 0, checked(&i).unwrap());
    assert!(em.body.contains(", 64;") && !em.body.contains(", 32;") && !em.body.contains("trap"), "{}", em.body);
}
