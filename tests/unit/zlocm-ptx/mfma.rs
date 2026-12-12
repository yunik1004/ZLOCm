//! Unit tests of `zlocm-ptx/src/mfma.rs`, compiled as its `tests` module.

use super::*;

const NAMES: &[&str] = &[
    "v_mfma_f32_32x32x1_2b_f32",
    "v_mfma_f32_16x16x1_4b_f32",
    "v_mfma_f32_4x4x1_16b_f32",
    "v_mfma_f32_32x32x2_f32",
    "v_mfma_f32_16x16x4_f32",
    "v_mfma_f32_32x32x4_2b_f16",
    "v_mfma_f32_16x16x4_4b_f16",
    "v_mfma_f32_4x4x4_16b_f16",
    "v_mfma_f32_32x32x8_f16",
    "v_mfma_f32_16x16x16_f16",
    "v_mfma_f32_16x16x32_f16",
    "v_mfma_f32_32x32x16_bf16",
    "v_mfma_i32_32x32x16_i8",
    "v_mfma_i32_16x16x64_i8",
    "v_mfma_f64_16x16x4_f64",
    "v_mfma_f64_4x4x4_4b_f64",
    "v_mfma_f32_16x16x32_bf8_fp8",
];

#[test]
fn shapes_from_names() {
    let s = shape("v_mfma_f32_32x32x4_2b_f16").unwrap();
    assert_eq!((s.m, s.n, s.k, s.blocks, s.a, s.out), (32, 32, 4, 2, Elem::F16, Elem::F32));
    let s = shape("v_mfma_f32_32x32x16_bf8_fp8").unwrap();
    assert_eq!((s.a, s.b, s.blocks), (Elem::Bf8, Elem::Fp8, 1));
    assert_eq!(shape("v_mfma_i32_16x16x64_i8").unwrap().out, Elem::I8);
    assert_eq!(shape("v_mfma_f32_16x16x128_f8f6f4"), None);
}

#[test]
fn f8f6f4_formats_come_from_cbsz_and_blgp() {
    let s = shape_of("v_mfma_f32_16x16x128_f8f6f4", 2, 4).unwrap();
    assert_eq!((s.m, s.n, s.k, s.blocks, s.a, s.b, s.out), (16, 16, 128, 1, Elem::Fp6, Elem::Fp4, Elem::F32));
    let s = shape_of("v_mfma_f32_32x32x64_f8f6f4", 1, 3).unwrap();
    assert_eq!((s.m, s.k, s.a, s.b), (32, 64, Elem::Bf8, Elem::Bf6));
    assert_eq!(shape_of("v_mfma_f32_32x32x64_f8f6f4", 5, 0), None);
    assert_eq!(shape_of("v_mfma_scale_f32_32x32x64_f8f6f4", 4, 0).unwrap().a, Elem::Fp4);
    // Other MFMAs keep their broadcast and lane pattern fields.
    assert_eq!(shape_of("v_mfma_f32_32x32x16_bf8_fp8", 1, 3), shape("v_mfma_f32_32x32x16_bf8_fp8"));
}

/// Every element of A, B and D has one place, and every place of a lane's operand holds one element.
#[test]
fn layouts_are_one_to_one() {
    for name in NAMES {
        let s = shape(name).unwrap();
        let mut d = std::collections::HashSet::new();
        for b in 0..s.blocks {
            for i in 0..s.m {
                for j in 0..s.n {
                    let (lane, e) = s.output(i, j, b);
                    assert!(lane < 64 && e < s.outputs_per_lane(), "{name} D[{i}][{j}].{b}");
                    assert!(d.insert((lane, e)), "{name}: D[{i}][{j}].{b} shares a place");
                }
            }
        }
        let mut a = std::collections::HashSet::new();
        for b in 0..s.blocks {
            for i in 0..s.m {
                for k in 0..s.k {
                    let (lane, e) = s.input(s.m, i, k, b);
                    assert!(lane < 64, "{name} A[{i}][{k}].{b}");
                    assert!(a.insert((lane, e)), "{name}: A[{i}][{k}].{b} shares a place");
                }
            }
        }
        assert_eq!(a.len() as u32, s.m * s.k * s.blocks);
    }
}

/// Places AMD's calculator gives.
#[test]
fn known_places() {
    let s = shape("v_mfma_f32_32x32x8_f16").unwrap();
    assert_eq!(s.output(5, 3, 0), (35, 1));
    assert_eq!(s.input(32, 7, 6, 0), (39, 2));
    let s = shape("v_mfma_f32_16x16x16_f16").unwrap();
    assert_eq!(s.input(16, 3, 9, 0), (35, 1));
    assert_eq!(s.output(6, 2, 0), (18, 2));
    let s = shape("v_mfma_f32_4x4x1_16b_f32").unwrap();
    assert_eq!(s.output(3, 1, 5), (21, 3));
    let s = shape("v_mfma_f64_16x16x4_f64").unwrap();
    assert_eq!(s.output(5, 7, 0), (23, 1));
    assert_eq!((a_block(5, 1, 1), b_lane(50, 3), b_lane(3, 6)), (5, 2, 35));
}

/// 8-bit floats of an `f8f6f4` MFMA are in two 128-bit chunks per lane, the lane groups' in turn along k; 4-bit
/// ones, 128 bits a lane, run on.
#[test]
fn f8f6f4_eight_bit_operands_are_chunked() {
    let s = shape_of("v_mfma_f32_32x32x64_f8f6f4", 0, 4).unwrap();
    assert_eq!(s.input_of(32, 5, 0, 0, Elem::Fp8), (5, 0));
    assert_eq!(s.input_of(32, 5, 16, 0, Elem::Fp8), (37, 0));
    assert_eq!(s.input_of(32, 5, 33, 0, Elem::Fp8), (5, 17));
    assert_eq!(s.input_of(32, 5, 33, 0, Elem::Fp4), (37, 1));
    let s = shape_of("v_mfma_f32_16x16x128_f8f6f4", 0, 0).unwrap();
    assert_eq!(s.input_of(16, 3, 80, 0, Elem::Fp8), (3 + 16, 16));
}

/// MFMA ignores exec: every lane's D is written, even in a branch most lanes skip (aiter's skinny GEMMs read the
/// results of lanes past the end of K).
#[test]
fn every_lane_is_written() {
    let mut em = Em::new(2);
    let i = Inst {
        offset: 0,
        len: 8,
        format: zlocm_isa::gfx9::Format::Vop3p,
        op: 0,
        name: "v_mfma_f32_4x4x1_16b_f32",
        dst: Operand::V(0),
        sdst: Operand::None,
        src: [Operand::V(8), Operand::V(9), Operand::V(0)],
        imm: 0,
        mods: Default::default(),
        dual: None,
    };
    mfma(&mut em, &i).unwrap();
    let writes: Vec<_> = em.pending.iter().filter(|l| l.contains("mov.b32 %v")).collect();
    assert!(!writes.is_empty(), "{:?}", em.pending);
    assert!(writes.iter().all(|l| !l.contains("%ex")), "{writes:?}");
    // Except when s_setvskip skips vector instructions.
    em.pending.clear();
    em.vskip = Some("%vs".into());
    mfma(&mut em, &i).unwrap();
    assert!(
        em.pending.iter().filter(|l| l.contains("mov.b32 %v")).all(|l| l.starts_with("@!%vs ")),
        "{:?}",
        em.pending
    );
}
