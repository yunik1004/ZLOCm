//! Unit tests of `zlocm-ptx/src/gfx12.rs`, compiled as its `tests` module (private items in reach).

use super::*;
use crate::tests::common;

#[test]
fn gfx12_names_become_gfx9_ones() {
    for (gfx12, gfx9) in [
        ("s_add_co_u32", "s_add_u32"),
        ("s_add_co_ci_u32", "s_addc_u32"),
        ("s_and_not1_b64", "s_andn2_b64"),
        ("s_and_not1_saveexec_b32", "s_andn2_saveexec_b32"),
        ("s_load_b256", "s_load_dwordx8"),
        ("s_buffer_load_b64", "s_buffer_load_dwordx2"),
        ("s_get_pc_i64", "s_getpc_b64"),
        ("s_swap_pc_i64", "s_swappc_b64"),
        ("s_clz_i32_u32", "s_flbit_i32_b32"),
        ("v_add_nc_u32", "v_add_u32"),
        ("v_max_num_f32", "v_max_f32"),
        ("v_add_co_ci_u32", "v_addc_co_u32"),
        ("v_mad_co_u64_u32", "v_mad_u64_u32"),
        ("v_dual_mul_dx9_zero_f32", "v_mul_legacy_f32"),
        ("v_dual_fmac_f32", "v_fmac_f32"),
        ("v_dual_dot2acc_f32_f16", "v_dot2c_f32_f16"),
        ("ds_load_2addr_b32", "ds_read2_b32"),
        ("ds_store_2addr_stride64_b64", "ds_write2st64_b64"),
        ("ds_load_u16_d16_hi", "ds_read_u16_d16_hi"),
        ("ds_storexchg_rtn_b32", "ds_wrxchg_rtn_b32"),
        ("ds_max_num_f32", "ds_max_f32"),
        ("global_load_b128", "global_load_dwordx4"),
        ("global_load_d16_hi_b16", "global_load_short_d16_hi"),
        ("global_store_b8", "global_store_byte"),
        ("scratch_store_d16_hi_b16", "scratch_store_short_d16_hi"),
        ("global_atomic_add_u32", "global_atomic_add"),
        ("global_atomic_max_i64", "global_atomic_smax_x2"),
        ("flat_atomic_cmpswap_b32", "flat_atomic_cmpswap"),
        ("global_atomic_add_f32", "global_atomic_add_f32"),
        ("buffer_load_u8", "buffer_load_ubyte"),
        ("buffer_atomic_min_u32", "buffer_atomic_umin"),
    ] {
        assert_eq!(gfx9_name(gfx12), gfx9, "{gfx12}");
    }
    // Same name on both, and GFX12's own instructions, stay.
    for same in ["v_mov_b32", "s_mov_b32", "v_cndmask_b32", "v_add_nc_u64", "v_mad_u32", "s_wait_kmcnt", "s_load_b96"] {
        assert_eq!(gfx9_name(same), same);
    }
}

fn inst(name: &'static str, dst: Operand, src: [Operand; 3]) -> Inst {
    common::inst(Format::Vop3, name, dst, src)
}

#[test]
fn null_reads_zero_and_drops_writes() {
    let i = lower(inst("s_add_co_u32", Operand::Special(NULL), [Operand::Special(NULL), Operand::S(3), Operand::None]));
    assert_eq!((i.name, i.dst, i.src[0]), ("s_add_u32", Operand::S(DISCARD), Operand::Int(0)));
}

#[test]
fn compare_and_store_takes_gfx9_operand_order() {
    let i = lower(inst("ds_cmpstore_rtn_b32", Operand::V(0), [Operand::V(1), Operand::V(2), Operand::V(3)]));
    assert_eq!((i.name, i.src), ("ds_cmpst_rtn_b32", [Operand::V(1), Operand::V(3), Operand::V(2)]));
}

#[test]
fn dual_bitop2_is_bitop3_with_a_zero_input() {
    let mut y = inst("v_dual_bitop2_b32", Operand::V(7), [Operand::V(8), Operand::V(9), Operand::Int(0)]);
    y.imm = 0x96;
    let mut x = inst("v_dual_add_nc_u32", Operand::V(2), [Operand::V(3), Operand::V(4), Operand::None]);
    x.dual = Some(Box::new(y));
    let x = lower(x);
    let y = x.dual.as_deref().unwrap();
    assert_eq!((x.name, y.name), ("v_add_u32", "v_bitop3_b32"));
    assert_eq!((y.mods.neg, y.mods.abs, y.mods.omod), (0x96 & 7, 0x96 >> 3 & 7, 0x96 >> 6));
}

#[test]
fn vgpr_msbs_extend_each_operand_by_its_field() {
    use Operand::V;
    // src0 +256, src1 +512, src2 +768, dst +256.
    let msb = 1 | 2 << 2 | 3 << 4 | 1 << 6;
    let w = high_vgprs(&inst("v_fma_f32", V(4), [V(1), V(2), V(3)]), msb);
    assert_eq!((w.dst, w.src), (V(260), [V(257), V(514), V(771)]));
    // v_fmamk's VGPR second source takes src2's field; its K is untouched.
    let w = high_vgprs(&inst("v_fmamk_f32", V(4), [V(1), V(2), Operand::Int(7)]), msb);
    assert_eq!((w.dst, w.src), (V(260), [V(257), V(770), Operand::Int(7)]));
    // Scalar operands keep their numbers.
    let w = high_vgprs(&inst("v_add_f32", V(4), [Operand::S(3), V(2), Operand::None]), msb);
    assert_eq!(w.src, [Operand::S(3), V(514), Operand::None]);
}

#[test]
fn mode_writes_set_vgpr_msbs_in_their_rotated_order() {
    let mut em = Em::new(1);
    // MODE[19:12] = 0b01_00_00_10: dst field 2, src2 field 1 -> s_set_vgpr_msb's src2 1 (bits 5:4), dst 2 (7:6).
    let mut i = inst("s_setreg_imm32_b32", Operand::None, [Operand::Lit(0b0100_0010), Operand::None, Operand::None]);
    i.imm = 1 | 12 << 6 | 7 << 11;
    setreg(&mut em, &i).unwrap();
    assert_eq!(em.vgpr_msb, 1 << 4 | 2 << 6);
    // MODE[24] and register 26 change nothing.
    i.imm = 1 | 24 << 6;
    setreg(&mut em, &i).unwrap();
    i.imm = 26 | 1 << 11;
    setreg(&mut em, &i).unwrap();
    assert_eq!(em.vgpr_msb, 1 << 4 | 2 << 6);
    // The rounding mode is kept for the float instructions after it.
    i.imm = 1 | 3 << 11;
    setreg(&mut em, &i).unwrap();
    assert_eq!(em.mode & 0xF, 2);
}

/// Named barriers past 16 are not allocated: S_NOP behaviour (CDNA 5 ISA 5.6.2), not a trap.
#[test]
fn unallocated_named_barriers_do_nothing() {
    for name in ["s_barrier_init", "s_barrier_signal"] {
        let mut em = Em::new(1);
        em.family = zlocm_isa::Family::Gfx12;
        let i = common::inst(Format::Sop1, name, Operand::None, [Operand::S(124), Operand::None, Operand::None]);
        named_barrier(&mut em, &i).unwrap();
        assert!(em.body.contains("setp.gt.u32") && em.body.contains("or.pred"), "{name}: {}", em.body);
        let before_skip = em.body.split("bra.uni").next().unwrap();
        assert!(!before_skip.contains("trap"), "{name}: {}", em.body);
    }
}
