//! Unit tests of `zlocm-ptx/src/gfx9.rs`, compiled as its `tests` module (private items in reach).

use super::*;
use crate::tests::common;

fn setreg_imm(hwreg: u32, offset: u32, size: u32, value: u32) -> Inst {
    let i = common::inst(
        Format::Sopk,
        "s_setreg_imm32_b32",
        Operand::None,
        [Operand::Lit(value), Operand::None, Operand::None],
    );
    Inst { imm: (hwreg | offset << 6 | (size - 1) << 11) as i32, ..i }
}

#[test]
fn mode_writes_are_kept_for_getreg() {
    let mut em = Em::new(2);
    // CK's attention kernels keep f32 denormals: MODE[5:4] = 3.
    scalar::setreg(&mut em, &setreg_imm(1, 4, 2, 3)).unwrap();
    assert_eq!(em.mode, 0x3F0);
    let mut get = setreg_imm(1, 0, 32, 0);
    get.name = "s_getreg_b32";
    get.dst = Operand::S(5);
    get.src[0] = Operand::None;
    salu(&mut em, &get).unwrap();
    assert!(em.body.contains("mov.b32 %t0, 0x3f0"), "{}", em.body);
    // Another rounding mode, too.
    scalar::setreg(&mut em, &setreg_imm(1, 0, 8, 0xC3)).unwrap();
    assert_eq!(em.mode, 0x3C3);
}

#[test]
fn read_only_registers_ignore_writes() {
    let mut em = Em::new(2);
    // HW_ID, STATUS and TBA_LO, from an immediate or a register.
    for id in [4, 2, 16] {
        scalar::setreg(&mut em, &setreg_imm(id, 0, 32, 0x1234)).unwrap();
        let mut from_reg = setreg_imm(id, 0, 32, 0);
        from_reg.name = "s_setreg_b32";
        from_reg.src[0] = Operand::None;
        from_reg.dst = Operand::S(4);
        scalar::setreg(&mut em, &from_reg).unwrap();
    }
    assert!(em.body.is_empty(), "{}", em.body);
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

/// Scopes of coherent accesses (LLVM's memory model for gfx942 / gfx950): sc0 sc1 a system-scope load or store,
/// sc1 a system-scope atomic; sc1 alone on a load, or nothing on an atomic, the agent's.
#[test]
fn cache_bits_give_the_scope() {
    let run = |name: &'static str, cache: u8, srcs: [Operand; 3]| {
        let mut em = Em::new(2);
        let mut i = common::inst(Format::Global, name, Operand::V(4), srcs);
        i.mods.cache = cache;
        flat(&mut em, &i).unwrap();
        em.body
    };
    let load = [Operand::V(0), Operand::None, Operand::None];
    assert!(run("global_load_dword", 0b101, load).contains("ld.acquire.sys.global"));
    assert!(run("global_load_dword", 0b100, load).contains("ld.acquire.gpu.global"));
    let atomic = [Operand::V(0), Operand::V(2), Operand::None];
    let sys = run("global_atomic_add", 0b100, atomic);
    assert!(sys.contains("atom.sys.global.add") && !sys.contains("atom.global"), "{sys}");
    let gpu = run("global_atomic_add", 0b001, atomic);
    assert!(gpu.contains("atom.global.add") && !gpu.contains(".sys"), "{gpu}");
}

/// STATUS reads SCC, TRAP_EN, EXECZ, VCCZ, IN_TG and VALID from the wave's state; XCC_ID and HW_ID from the SM.
#[test]
fn status_and_ids_come_from_the_wave() {
    for (id, want) in [(2, "0x10041, 0x10040, %scc"), (20, "rem.u32"), (4, "%warpid")] {
        let mut em = Em::new(2);
        let mut get = setreg_imm(id, 0, 32, 0);
        get.name = "s_getreg_b32";
        get.dst = Operand::S(5);
        get.src[0] = Operand::None;
        salu(&mut em, &get).unwrap();
        assert!(em.body.contains(want), "{id}: {}", em.body);
    }
}

/// A VOP3 f16 source of the table's ops is the half its op_sel bit picks: v_pack_b32_f16 op_sel:[1,1] (MIOpen's GTC
/// kernels' packing of the high halves) shifts both sources down.
#[test]
fn vop3_f16_sources_take_the_op_sel_half() {
    let mut i =
        common::inst(Format::Vop3, "v_pack_b32_f16", Operand::V(0), [Operand::V(1), Operand::V(2), Operand::None]);
    let shifts = |i: &Inst| {
        let mut em = Em::new(1);
        valu(&mut em, i).unwrap();
        em.body.matches(", 16;").count() + em.body.matches(", 16\n").count()
    };
    let low = shifts(&i);
    i.mods.op_sel = 0b11;
    assert_eq!(shifts(&i), low + 2);
    i.mods.op_sel = 0b10;
    assert_eq!(shifts(&i), low + 1);
}

/// The table's 16-bit VOP3 op_sel ops: integer sources take the half their bit picks too, and op_sel[3] writes the
/// result to the destination's high half, the low half kept.
#[test]
fn vop3_op_sel_16_bit_ops_take_and_write_halves() {
    let srcs = [Operand::V(1), Operand::V(2), Operand::V(3)];
    let body = |name: &'static str, op_sel: u8| {
        let mut i = common::inst(Format::Vop3, name, Operand::V(0), srcs);
        i.mods.op_sel = op_sel;
        let mut em = Em::new(1);
        valu(&mut em, &i).unwrap();
        em.body
    };
    let shifts = |b: &str| b.matches(", 16;").count() + b.matches(", 16\n").count();
    for name in ["v_max3_u16", "v_med3_i16", "v_fma_f16", "v_min3_f16"] {
        assert_eq!(shifts(&body(name, 0b111)), shifts(&body(name, 0)) + 3, "{name}");
        assert!(!body(name, 0b111).contains("0x5410"), "{name}");
        assert!(body(name, 0b1000).contains("0x5410"), "{name}");
    }
}
