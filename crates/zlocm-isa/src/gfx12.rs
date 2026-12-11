//! GFX12 instruction decoding, for gfx1250. Opcode names come from `tables/gfx1250.rs`, generated from ROCm's
//! disassembler by `tools/gen-isa.sh`; field layouts are the GFX12 encodings, as ROCm's assembler encodes them.
//!
//! Instructions decode to the GFX9 decoder's [`Inst`], with GFX12's own mnemonics. Scalar registers keep the GFX9
//! numbering of [`Operand::S`]: GFX12's m0 (125) is `S(M0)`, and its null register (124), which reads 0 and drops
//! what is written, is `Special(NULL)`. A dual-issue instruction (VOPD) is its X operation, with the Y operation in
//! [`Inst::dual`].

#[path = "tables/gfx1250.rs"]
mod table;

use crate::gfx9::sext;
pub use crate::gfx9::{EXEC, Error, Format, Inst, M0, Mods, Operand, SCC, Scale, VCC};

/// The null register, as `Operand::Special`.
pub const NULL: u16 = 124;

/// A scalar register or source code: GFX12's own numbering to the decoder's.
fn sreg(code: u32) -> Operand {
    match code {
        124 => Operand::Special(NULL),
        125 => Operand::S(M0),
        _ => Operand::src(code),
    }
}

/// Decodes every instruction of `code`.
pub fn decode_all(code: &[u8]) -> Result<Vec<Inst>, Error> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < code.len() {
        let i = decode(code, at as u32)?;
        at += i.len as usize;
        out.push(i);
    }
    Ok(out)
}

/// Decodes the instruction at byte `offset` of `code`.
pub fn decode(code: &[u8], offset: u32) -> Result<Inst, Error> {
    let word = |n: u32| -> Result<u32, Error> {
        let at = (offset + 4 * n) as usize;
        code.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).ok_or(Error::Truncated { offset })
    };
    let w = word(0)?;
    let unknown = |what| Error::Unknown { offset, word: w, what };
    let named = |table: &[&'static str], op: u32, what| {
        table.get(op as usize).copied().filter(|n| !n.is_empty()).ok_or(Error::Unknown { offset, word: w, what })
    };
    let mut i = Inst {
        offset,
        len: 4,
        format: Format::Sop2,
        op: 0,
        name: "",
        dst: Operand::None,
        sdst: Operand::None,
        src: [Operand::None; 3],
        imm: 0,
        mods: Mods::default(),
        dual: None,
    };
    let top9 = w >> 23;
    if w >> 30 == 0b10 {
        match top9 {
            0x17D => {
                i.format = Format::Sop1;
                i.op = ((w >> 8) & 0xff) as u16;
                i.name = named(&table::SOP1, i.op as u32, "SOP1 opcode")?;
                i.dst = sreg((w >> 16) & 0x7f);
                i.src[0] = sreg(w & 0xff);
            }
            0x17E => {
                i.format = Format::Sopc;
                i.op = ((w >> 16) & 0x7f) as u16;
                i.name = named(&table::SOPC, i.op as u32, "SOPC opcode")?;
                i.src = [sreg(w & 0xff), sreg((w >> 8) & 0xff), Operand::None];
            }
            0x17F => {
                i.format = Format::Sopp;
                i.op = ((w >> 16) & 0x7f) as u16;
                i.name = named(&table::SOPP, i.op as u32, "SOPP opcode")?;
                i.imm = w as u16 as i16 as i32;
            }
            _ if w >> 28 == 0xB => {
                i.format = Format::Sopk;
                i.op = ((w >> 23) & 0x1f) as u16;
                i.name = named(&table::SOPK, i.op as u32, "SOPK opcode")?;
                i.dst = sreg((w >> 16) & 0x7f);
                i.imm = w as u16 as i16 as i32;
                if i.name == "s_setreg_imm32_b32" {
                    i.src[0] = Operand::Lit(word(1)?);
                    i.len = 8;
                }
            }
            _ => {
                i.format = Format::Sop2;
                i.op = ((w >> 23) & 0x7f) as u16;
                i.name = named(&table::SOP2, i.op as u32, "SOP2 opcode")?;
                i.dst = sreg((w >> 16) & 0x7f);
                i.src = [sreg(w & 0xff), sreg((w >> 8) & 0xff), Operand::None];
                if matches!(i.name, "s_fmaak_f32" | "s_fmamk_f32") {
                    // K, the literal after the instruction, as src2.
                    i.src[2] = Operand::Special(255);
                }
            }
        }
    } else if w >> 26 == 0b111101 {
        let w1 = word(1)?;
        i.len = 8;
        i.format = Format::Smem;
        i.op = ((w >> 13) & 0x3f) as u16;
        i.name = named(&table::SMEM, i.op as u32, "SMEM opcode")?;
        i.dst = sreg((w >> 6) & 0x7f);
        i.src[0] = Operand::S(((w & 0x3f) * 2) as u8);
        i.imm = sext(w1 & 0xff_ffff, 24);
        let soffset = sreg(w1 >> 25);
        if soffset != Operand::Special(NULL) {
            i.src[1] = soffset;
        }
        i.mods.cache = cache((w >> 23) & 3, (w >> 21) & 3, false);
    } else if w >> 31 == 0 {
        let (src0, rest) = match w >> 25 {
            0x3F => {
                i.format = Format::Vop1;
                i.op = ((w >> 9) & 0xff) as u16;
                i.name = named(&table::VOP1, i.op as u32, "VOP1 opcode")?;
                i.dst = if i.name == "v_readfirstlane_b32" {
                    sreg((w >> 17) & 0xff)
                } else {
                    Operand::V(((w >> 17) & 0xff) as u16)
                };
                (w & 0x1ff, Operand::None)
            }
            0x3E => {
                i.format = Format::Vopc;
                i.op = ((w >> 17) & 0xff) as u16;
                i.name = named(&table::VOPC, i.op as u32, "VOPC opcode")?;
                // v_cmpx writes exec only.
                i.dst = Operand::S(if i.name.starts_with("v_cmpx") { EXEC } else { VCC });
                (w & 0x1ff, Operand::V(((w >> 9) & 0xff) as u16))
            }
            _ => {
                i.format = Format::Vop2;
                i.op = ((w >> 25) & 0x3f) as u16;
                i.name = named(&table::VOP2, i.op as u32, "VOP2 opcode")?;
                i.dst = Operand::V(((w >> 17) & 0xff) as u16);
                (w & 0x1ff, Operand::V(((w >> 9) & 0xff) as u16))
            }
        };
        i.src[0] = sreg(src0);
        i.src[1] = rest;
        i.len = extension(&mut i, 0, &word)?;
        if i.name.ends_with("mk_f32")
            || i.name.ends_with("ak_f32")
            || i.name.ends_with("mk_f16")
            || i.name.ends_with("ak_f16")
        {
            i.src[2] = Operand::Lit(word(i.len / 4)?);
            i.len += 4;
        } else if i.name.ends_with("mk_f64") || i.name.ends_with("ak_f64") {
            i.src[2] = Operand::Lit64(word(i.len / 4)? as u64 | (word(i.len / 4 + 1)? as u64) << 32);
            i.len += 8;
        }
        if i.format == Format::Vop2 && CARRY_OUT.contains(&i.name) {
            i.sdst = Operand::S(VCC);
        }
    } else if w >> 24 == 0xD0 && (w >> 16) & 0xbf == 0x31 {
        // The tensor data mover. ROCm 7.2.4's LLVM encodes its opcode 0x71 with bit 0 set, the toolchain aiter's
        // gfx1250 kernels were built with 0x31; bit 14 tells a store.
        let (w1, w2) = (word(1)?, word(2)?);
        i.len = 12;
        i.format = Format::Tensor;
        i.name = if (w >> 14) & 1 == 1 { "tensor_store_from_lds" } else { "tensor_load_to_lds" };
        let group = |b: u32| if b & 0xff == 0x7c { Operand::None } else { Operand::S((b & 0xff) as u8) };
        i.src = [group(w2), group(w2 >> 8), group(w2 >> 16)];
        i.dst = group(w2 >> 24);
        i.mods.cache = cache((w1 >> 20) & 7, (w1 >> 18) & 3, false);
    } else if w >> 26 == 0b110101 {
        let w1 = word(1)?;
        i.len = 8;
        i.format = Format::Vop3;
        i.op = ((w >> 16) & 0x3ff) as u16;
        i.name = named(&table::VOP3, i.op as u32, "VOP3 opcode")?;
        i.src = [sreg(w1 & 0x1ff), sreg((w1 >> 9) & 0x1ff), sreg((w1 >> 18) & 0x1ff)];
        i.mods.clamp = (w >> 15) & 1 == 1;
        i.mods.omod = ((w1 >> 27) & 3) as u8;
        i.mods.neg = ((w1 >> 29) & 7) as u8;
        if i.op < 256 {
            // v_cmpx's destination field holds exec.
            i.dst = sreg(w & 0xff);
            i.mods.abs = ((w >> 8) & 7) as u8;
        } else if CARRY_OUT.contains(&i.name) || VOP3B.contains(&i.name) {
            i.dst = Operand::V((w & 0xff) as u16);
            i.sdst = sreg((w >> 8) & 0x7f);
        } else {
            i.dst = if matches!(i.name, "v_readlane_b32" | "v_readfirstlane_b32") {
                sreg(w & 0xff)
            } else {
                Operand::V((w & 0xff) as u16)
            };
            i.mods.abs = ((w >> 8) & 7) as u8;
            i.mods.op_sel = ((w >> 11) & 0xf) as u8;
        }
        i.len = extension(&mut i, 8, &word)?;
    } else if w >> 24 == 0xCC && matches!((w >> 16) & 0x7f, 0x35 | 0x3a) {
        // A scaled WMMA: this 8-byte prefix with the scales, then the WMMA it scales.
        let w1 = word(1)?;
        let mut base = decode(code, offset + 8)?;
        base.name = match (base.name, (w >> 16) & 0x7f) {
            ("v_wmma_f32_16x16x128_f8f6f4", 0x35) => "v_wmma_scale_f32_16x16x128_f8f6f4",
            ("v_wmma_f32_16x16x128_f8f6f4", _) => "v_wmma_scale16_f32_16x16x128_f8f6f4",
            ("v_wmma_f32_32x16x128_f4", 0x35) => "v_wmma_scale_f32_32x16x128_f4",
            ("v_wmma_f32_32x16x128_f4", _) => "v_wmma_scale16_f32_32x16x128_f4",
            _ => return Err(unknown("scaled WMMA")),
        };
        base.offset = offset;
        base.len += 8;
        base.mods.scale = Some(Scale {
            a: sreg(w1 & 0x1ff),
            b: sreg((w1 >> 9) & 0x1ff),
            a_high: (w >> 11) & 1 == 1,
            b_high: (w1 >> 27) & 1 == 1,
            a_fmt: ((w1 >> 29) & 3) as u8,
            b_fmt: ((w >> 8) & 3) as u8,
            block16: (w >> 16) & 0x7f == 0x3a,
        });
        return Ok(base);
    } else if w >> 24 == 0xCC {
        let w1 = word(1)?;
        i.len = 8;
        i.format = Format::Vop3p;
        i.op = ((w >> 16) & 0xff) as u16;
        i.name = named(&table::VOP3P, i.op as u32, "VOP3P opcode")?;
        i.dst = Operand::V((w & 0xff) as u16);
        i.src = [sreg(w1 & 0x1ff), sreg((w1 >> 9) & 0x1ff), sreg((w1 >> 18) & 0x1ff)];
        i.mods.neg_hi = ((w >> 8) & 7) as u8;
        i.mods.op_sel = ((w >> 11) & 7) as u8;
        i.mods.op_sel_hi = ((w1 >> 27) & 3) as u8 | (((w >> 14) & 1) << 2) as u8;
        i.mods.clamp = (w >> 15) & 1 == 1;
        i.mods.neg = ((w1 >> 29) & 7) as u8;
        i.len = extension(&mut i, 8, &word)?;
    } else if w >> 26 == 0b110010 {
        vopd(&mut i, w, word(1)?, &word, &named)?;
    } else if w >> 24 == 0xCF {
        vopd3(&mut i, w, word(1)?, word(2)?, &named)?;
    } else if w >> 26 == 0b110110 {
        let w1 = word(1)?;
        i.len = 8;
        i.format = Format::Ds;
        i.op = ((w >> 18) & 0xff) as u16;
        i.name = named(&table::DS, i.op as u32, "DS opcode")?;
        i.dst = Operand::V((w1 >> 24) as u16);
        i.src = [
            Operand::V((w1 & 0xff) as u16),
            Operand::V(((w1 >> 8) & 0xff) as u16),
            Operand::V(((w1 >> 16) & 0xff) as u16),
        ];
        i.imm = (w & 0xffff) as i32;
    } else if matches!(w >> 24, 0xEC..=0xEE) {
        let (w1, w2) = (word(1)?, word(2)?);
        i.len = 12;
        i.op = ((w >> 14) & 0xff) as u16;
        let (format, table, what) = match w >> 24 {
            0xEC => (Format::Flat, &table::VFLAT, "FLAT opcode"),
            0xED => (Format::Scratch, &table::VSCRATCH, "SCRATCH opcode"),
            _ => (Format::Global, &table::VGLOBAL, "GLOBAL opcode"),
        };
        i.format = format;
        i.name = named(table, i.op as u32, what)?;
        i.dst = if i.name.contains("store") { Operand::None } else { Operand::V((w1 & 0xff) as u16) };
        // A scratch address takes a VGPR only with SVE.
        i.src[0] = if format == Format::Scratch && (w1 >> 17) & 1 == 0 {
            Operand::None
        } else {
            Operand::V((w2 & 0xff) as u16)
        };
        i.src[1] = Operand::V(((w1 >> 23) & 0xff) as u16);
        if w & 0x7f != 0x7c {
            i.src[2] = sreg(w & 0x7f);
        }
        i.imm = sext(w2 >> 8, 24);
        i.mods.cache = cache((w1 >> 20) & 7, (w1 >> 18) & 3, i.name.contains("atomic"));
        i.mods.flags = (((w1 >> 16) & 1) << 4) as u8;
    } else if w >> 24 == 0xC4 {
        let (w1, w2) = (word(1)?, word(2)?);
        i.len = 12;
        i.format = Format::Mubuf;
        i.op = ((w >> 14) & 0xff) as u16;
        i.name = named(&table::VBUFFER, i.op as u32, "VBUFFER opcode")?;
        i.dst = Operand::V((w1 & 0xff) as u16);
        let soffset = sreg(w & 0x7f);
        i.src = [
            Operand::V((w2 & 0xff) as u16),
            Operand::S(((w1 >> 9) & 0x7f) as u8),
            if soffset == Operand::Special(NULL) { Operand::Int(0) } else { soffset },
        ];
        i.imm = (w2 >> 8) as i32;
        i.mods.cache = cache((w1 >> 20) & 7, (w1 >> 18) & 3, i.name.contains("atomic"));
        i.mods.flags = ((w1 >> 30) & 1) as u8 | (((w1 >> 31) & 1) << 1) as u8;
    } else {
        return Err(unknown("encoding"));
    }
    if matches!(i.format, Format::Sop1 | Format::Sop2 | Format::Sopc) {
        literal(&mut i, 4, &word)?;
    }
    Ok(i)
}

/// GFX9's cache bits from a temporal hint and a scope: glc for an atomic that returns (TH_ATOMIC_RETURN) and for
/// device or system scope, sc1 too for system scope.
fn cache(th: u32, scope: u32, atomic: bool) -> u8 {
    let glc = if atomic { th & 1 == 1 } else { scope >= 2 };
    glc as u8 | ((scope == 3) as u8) << 2
}

/// The literal of an instruction whose words end at byte `at`: a 32-bit one for source code 255, a 64-bit one
/// (gfx1250) for 254. Returns the instruction's length.
fn literal(i: &mut Inst, at: u32, word: &dyn Fn(u32) -> Result<u32, Error>) -> Result<u32, Error> {
    if i.src.contains(&Operand::Special(255)) {
        let lit = Operand::Lit(word(at / 4)?);
        i.src.iter_mut().filter(|s| **s == Operand::Special(255)).for_each(|s| *s = lit);
        i.len = at + 4;
    } else if i.src.contains(&Operand::Special(254)) {
        let lit = Operand::Lit64(word(at / 4)? as u64 | (word(at / 4 + 1)? as u64) << 32);
        i.src.iter_mut().filter(|s| **s == Operand::Special(254)).for_each(|s| *s = lit);
        i.len = at + 8;
    } else {
        i.len = at;
    }
    Ok(i.len)
}

/// A vector instruction's DPP control word (src0 250: DPP16; 233, 234: DPP8) or literal after its first `words` bytes (4 for VOP1/2/C, 8
/// for VOP3 and VOP3P). Returns the instruction's length.
fn extension(i: &mut Inst, words: u32, word: &dyn Fn(u32) -> Result<u32, Error>) -> Result<u32, Error> {
    let at = words.max(4);
    match i.src[0] {
        Operand::Special(250) => {
            let d = word(at / 4)?;
            i.src[0] = Operand::V((d & 0xff) as u16);
            i.mods.dpp = Some(d);
            Ok(at + 4)
        }
        Operand::Special(233 | 234) => {
            let d = word(at / 4)?;
            i.src[0] = Operand::V((d & 0xff) as u16);
            i.mods.dpp = Some(d);
            i.mods.dpp8 = true;
            Ok(at + 4)
        }
        _ => literal(i, at, word),
    }
}

type Named<'a> = dyn Fn(&[&'static str], u32, &'static str) -> Result<&'static str, Error> + 'a;

/// The operands of one operation of a dual-issue instruction, by its mnemonic: `src0`, `vsrc1`, `vsrc2` (VOPD3)
/// and the destination; a v_dual_cndmask_b32 reads its condition from `vsrc2`, vcc in VOPD.
fn dual_op(name: &'static str, dst: u32, src0: Operand, vsrc1: u32, vsrc2: Option<u32>, at: u32) -> Inst {
    let three = vsrc2.is_some();
    let base = name.trim_start_matches("v_dual_");
    let (format, src) = match base {
        "mov_b32" => (Format::Vop1, [src0, Operand::None, Operand::None]),
        "cndmask_b32" => (
            if three { Format::Vop3 } else { Format::Vop2 },
            [src0, Operand::V(vsrc1 as u16), vsrc2.map_or(Operand::S(VCC), sreg)],
        ),
        // The truth table in vsrc2's field; the third input is zero.
        "bitop2_b32" => (Format::Vop3, [src0, Operand::V(vsrc1 as u16), Operand::Int(0)]),
        _ if base.starts_with("fma_") => {
            (Format::Vop3, [src0, Operand::V(vsrc1 as u16), Operand::V(vsrc2.unwrap_or(0) as u16)])
        }
        _ => (Format::Vop2, [src0, Operand::V(vsrc1 as u16), Operand::None]),
    };
    Inst {
        offset: at,
        len: 0,
        format,
        op: 0,
        name,
        dst: Operand::V(dst as u16),
        sdst: Operand::None,
        src,
        imm: if base == "bitop2_b32" { vsrc2.unwrap_or(0) as i32 } else { 0 },
        mods: Mods::default(),
        dual: None,
    }
}

/// VOPD: X and Y, each a VOP1/VOP2-like operation; one literal serves both.
fn vopd(i: &mut Inst, w: u32, w1: u32, word: &dyn Fn(u32) -> Result<u32, Error>, named: &Named) -> Result<(), Error> {
    let xname = named(&table::VOPDX, (w >> 22) & 0xf, "VOPD X opcode")?;
    let yname = named(&table::VOPDY, (w >> 17) & 0x1f, "VOPD Y opcode")?;
    let vdstx = w1 >> 24;
    // Y writes a register of the other parity than X.
    let vdsty = ((w1 >> 17) & 0x7f) << 1 | ((vdstx & 1) ^ 1);
    let mut x = dual_op(xname, vdstx, sreg(w & 0x1ff), (w >> 9) & 0xff, None, i.offset);
    let mut y = dual_op(yname, vdsty, sreg(w1 & 0x1ff), (w1 >> 9) & 0xff, None, i.offset);
    let mut len = 8;
    let lit_k = |n: &str| n.ends_with("mk_f32") || n.ends_with("ak_f32");
    if [x.src[0], y.src[0]].contains(&Operand::Special(255)) || lit_k(xname) || lit_k(yname) {
        let lit = Operand::Lit(word(2)?);
        len = 12;
        for o in [&mut x, &mut y] {
            if o.src[0] == Operand::Special(255) {
                o.src[0] = lit;
            }
            if lit_k(o.name) {
                o.src[2] = lit;
            }
        }
    }
    *i = Inst { len, format: x.format, dual: Some(Box::new(y)), ..x };
    Ok(())
}

/// VOPD3: X and Y with up to three sources and negation of each.
fn vopd3(i: &mut Inst, w: u32, w1: u32, w2: u32, named: &Named) -> Result<(), Error> {
    let xname = named(&table::VOPD3X, (w >> 18) & 0x3f, "VOPD3 X opcode")?;
    let yname = named(&table::VOPD3Y, (w >> 12) & 0x3f, "VOPD3 Y opcode")?;
    let mut x = dual_op(xname, w2 & 0xff, sreg(w & 0x1ff), (w1 >> 16) & 0xff, Some(w1 >> 24), i.offset);
    let mut y = dual_op(yname, w2 >> 24, sreg(w1 & 0x1ff), (w2 >> 8) & 0xff, Some((w2 >> 16) & 0xff), i.offset);
    let neg = (w1 >> 9) & 0x3f;
    x.mods.neg = (neg & 7) as u8;
    y.mods.neg = (neg >> 3) as u8;
    for o in [&mut x, &mut y] {
        if o.format != Format::Vop3 && o.mods.neg != 0 {
            // A negated source takes the VOP3 form.
            o.format = Format::Vop3;
        }
    }
    *i = Inst { len: 12, format: x.format, dual: Some(Box::new(y)), ..x };
    Ok(())
}

/// VOP2 instructions whose 32-bit form writes a carry to vcc, and whose VOP3 form has a scalar destination.
const CARRY_OUT: &[&str] = &["v_add_co_ci_u32", "v_sub_co_ci_u32", "v_subrev_co_ci_u32"];

/// Other VOP3 instructions with a scalar destination (VOP3b).
const VOP3B: &[&str] = &[
    "v_add_co_u32",
    "v_sub_co_u32",
    "v_subrev_co_u32",
    "v_div_scale_f32",
    "v_div_scale_f64",
    "v_mad_co_u64_u32",
    "v_mad_co_i64_i32",
];

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-isa/gfx12.rs"]
mod tests;
