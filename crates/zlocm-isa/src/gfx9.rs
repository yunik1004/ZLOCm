//! GFX9 instruction decoding, for gfx950. Opcode names come from `tables/gfx950.rs`, generated from ROCm's
//! disassembler by `tools/gen-isa.sh`; field layouts are the GFX9 encodings (AMD's CDNA3/CDNA4 ISA references).

#[path = "tables/gfx950.rs"]
mod table;

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Format {
    Sop1,
    Sop2,
    Sopk,
    Sopc,
    Sopp,
    Smem,
    Vop1,
    Vop2,
    Vopc,
    Vop3,
    Vop3p,
    Flat,
    Scratch,
    Global,
    Ds,
    Mubuf,
    Mtbuf,
    /// GFX12's tensor data mover (`tensor_load_to_lds`, `tensor_store_from_lds`): its descriptor's four SGPR groups
    /// are `src[0]` (4 SGPRs), `src[1]` (8), `src[2]` and `dst` (4 each, or `Operand::None`).
    Tensor,
}

/// An instruction operand as encoded; how many dwords it spans follows from the instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Operand {
    #[default]
    None,
    /// A scalar register by encoding, so one array holds them all: s0-s101, vcc 106-107, ttmp 108-123, m0 124,
    /// exec 126-127.
    S(u8),
    V(u16),
    /// An accumulation register (`a0`-`a255`).
    A(u16),
    /// An inline integer constant (-16..=64).
    Int(i32),
    /// An inline float constant by its code (240-248); its value depends on the operand's type.
    Float(u8),
    /// A 32-bit literal that followed the instruction.
    Lit(u32),
    /// A 64-bit literal that followed the instruction (gfx1250's source code 254).
    Lit64(u64),
    /// Any other source code: 235-238 apertures, 251 vccz, 252 execz, 253 scc, 254 lds direct.
    Special(u16),
}

pub const VCC: u8 = 106;
pub const M0: u8 = 124;
pub const EXEC: u8 = 126;
pub const VCCZ: u16 = 251;
pub const EXECZ: u16 = 252;
pub const SCC: u16 = 253;

impl Operand {
    /// A 9-bit vector-ALU source (an 8-bit scalar source is the same below 256).
    pub(crate) fn src(code: u32) -> Operand {
        match code {
            0..=127 => Operand::S(code as u8),
            128..=192 => Operand::Int(code as i32 - 128),
            193..=208 => Operand::Int(192 - code as i32),
            240..=248 => Operand::Float(code as u8),
            256..=511 => Operand::V(code as u16 - 256),
            _ => Operand::Special(code as u16),
        }
    }
}

/// The modifiers and cache bits an instruction may carry; zero where its format has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Mods {
    pub abs: u8,
    pub neg: u8,
    pub neg_hi: u8,
    pub op_sel: u8,
    pub op_sel_hi: u8,
    pub clamp: bool,
    pub omod: u8,
    /// glc/sc0 (bit 0), slc/nt (bit 1), sc1 (bit 2).
    pub cache: u8,
    /// MUBUF/MTBUF offen (bit 0), idxen (bit 1); DS gds (bit 2); LDS-direct load (bit 3); GFX12 scale_offset
    /// (bit 4: the VGPR offset counts elements of the access's size, not bytes).
    pub flags: u8,
    /// A matrix instruction's A-block broadcast (CBSZ: from one block to 2^cbsz), the block broadcast (ABID), and
    /// B's lane pattern (BLGP).
    pub cbsz: u8,
    pub abid: u8,
    pub blgp: u8,
    /// The DPP or SDWA control dword of a VOP1/VOP2/VOPC instruction (GFX12: of VOP3 too).
    pub dpp: Option<u32>,
    /// Whether the DPP dword is GFX12's DPP8: a lane select of 3 bits for each lane of 8, from bit 8.
    pub dpp8: bool,
    pub sdwa: Option<u32>,
    /// A GFX12 scaled WMMA's block scales, or a gfx950 scaled MFMA's.
    pub scale: Option<Scale>,
}

/// The block scales of a scaled WMMA (`v_wmma_scale[16]_*`): A's (src0's) and B's (src1's) scale registers, which
/// half of the lanes each is read from (MATRIX_A_SCALE / MATRIX_B_SCALE: lanes 16-31 when set), their formats
/// (0: E8M0, 1: E5M3, 2: E4M3) and whether blocks are 16 elements of k (`scale16`, 8 scales in a register pair)
/// rather than 32 (4 scales in a register). A gfx950 scaled MFMA (`v_mfma_scale_*`) has E8M0 scales, one per lane,
/// in byte `a_byte` and `b_byte` of its registers (op_sel and op_sel_hi of the prefix, low and high bit).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scale {
    pub a: Operand,
    pub b: Operand,
    pub a_high: bool,
    pub b_high: bool,
    pub a_fmt: u8,
    pub b_fmt: u8,
    pub block16: bool,
    pub a_byte: u8,
    pub b_byte: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inst {
    /// Byte offset of the instruction in the code decoded.
    pub offset: u32,
    /// Bytes, literal and extension dwords included.
    pub len: u32,
    pub format: Format,
    pub op: u16,
    /// The mnemonic without encoding suffix (`v_add_f32`, not `v_add_f32_e64`).
    pub name: &'static str,
    /// The (vector or scalar) destination; the data register of a store.
    pub dst: Operand,
    /// A second, scalar destination: the carry-out of VOP3b and of VOP2 carry ops is here.
    pub sdst: Operand,
    /// Sources in encoding order. Memory: address (DS, FLAT, MUBUF vaddr), data (DS data0, FLAT data), and the
    /// third is the scalar base (SMEM sbase is `src[0]`, FLAT saddr, MUBUF srsrc in `src[1]` with soffset in `src[2]`).
    pub src: [Operand; 3],
    /// Branch offset in dwords (SOPP), 16-bit immediate (SOPK), memory offset (SMEM, FLAT, DS offset0 | offset1 << 8,
    /// MUBUF), or MTBUF format (dfmt | nfmt << 4) shifted left 16 above the offset.
    pub imm: i32,
    pub mods: Mods,
    /// The second (Y) operation of a GFX12 dual-issue instruction (VOPD), this being the first (X): both read their
    /// sources before either writes. Its offset is this one's, its length 0.
    pub dual: Option<Box<Inst>>,
}

impl Inst {
    /// The byte offset a branch goes to.
    pub fn target(&self) -> u32 {
        (self.offset as i64 + 4 + self.imm as i64 * 4) as u32
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// An encoding or opcode gfx950 does not have, or one this decoder does not know yet.
    Unknown {
        offset: u32,
        word: u32,
        what: &'static str,
    },
    Truncated {
        offset: u32,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Unknown { offset, word, what } => write!(f, "{what} at {offset:#x}: {word:#010x}"),
            Error::Truncated { offset } => write!(f, "instruction at {offset:#x} runs past the code"),
        }
    }
}

impl std::error::Error for Error {}

pub(crate) fn sext(v: u32, bits: u32) -> i32 {
    ((v << (32 - bits)) as i32) >> (32 - bits)
}

/// The gfx950 mnemonic equal to `name`, when gfx950 has that instruction.
pub fn mnemonic(name: &str) -> Option<&'static str> {
    let tables: [&[&'static str]; 17] = [
        &table::SOP1,
        &table::SOP2,
        &table::SOPK,
        &table::SOPC,
        &table::SOPP,
        &table::SMEM,
        &table::VOP1,
        &table::VOP2,
        &table::VOPC,
        &table::VOP3,
        &table::VOP3P,
        &table::FLAT,
        &table::SCRATCH,
        &table::GLOBAL,
        &table::DS,
        &table::MUBUF,
        &table::MTBUF,
    ];
    tables.iter().flat_map(|t| t.iter()).find(|n| !n.is_empty() && **n == name).copied()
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
                i.dst = Operand::S(((w >> 16) & 0x7f) as u8);
                i.src[0] = Operand::src(w & 0xff);
            }
            0x17E => {
                i.format = Format::Sopc;
                i.op = ((w >> 16) & 0x7f) as u16;
                i.name = named(&table::SOPC, i.op as u32, "SOPC opcode")?;
                i.src = [Operand::src(w & 0xff), Operand::src((w >> 8) & 0xff), Operand::None];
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
                i.dst = Operand::S(((w >> 16) & 0x7f) as u8);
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
                i.dst = Operand::S(((w >> 16) & 0x7f) as u8);
                i.src = [Operand::src(w & 0xff), Operand::src((w >> 8) & 0xff), Operand::None];
            }
        }
    } else if w >> 26 == 0b110000 {
        let w1 = word(1)?;
        i.len = 8;
        i.format = Format::Smem;
        i.op = ((w >> 18) & 0xff) as u16;
        i.name = named(&table::SMEM, i.op as u32, "SMEM opcode")?;
        i.dst = Operand::S(((w >> 6) & 0x7f) as u8);
        i.src[0] = Operand::S(((w & 0x3f) * 2) as u8);
        i.mods.cache = ((w >> 16) & 1) as u8;
        let (imm, soe) = ((w >> 17) & 1 == 1, (w >> 14) & 1 == 1);
        if imm {
            i.imm = sext(w1 & 0x1f_ffff, 21);
            if soe {
                i.src[1] = Operand::S(((w1 >> 25) & 0x7f) as u8);
            }
        } else {
            i.src[1] = Operand::S((w1 & 0x7f) as u8);
        }
    } else if w >> 31 == 0 {
        let (src0, rest) = match w >> 25 {
            0x3F => {
                i.format = Format::Vop1;
                i.op = ((w >> 9) & 0xff) as u16;
                i.name = named(&table::VOP1, i.op as u32, "VOP1 opcode")?;
                i.dst = if i.name == "v_readfirstlane_b32" {
                    Operand::S(((w >> 17) & 0xff) as u8)
                } else {
                    Operand::V(((w >> 17) & 0xff) as u16)
                };
                (w & 0x1ff, Operand::None)
            }
            0x3E => {
                i.format = Format::Vopc;
                i.op = ((w >> 17) & 0xff) as u16;
                i.name = named(&table::VOPC, i.op as u32, "VOPC opcode")?;
                i.dst = Operand::S(VCC);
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
        i.src[0] = Operand::src(src0);
        i.src[1] = rest;
        match src0 {
            255 => {
                i.src[0] = Operand::Lit(word(1)?);
                i.len = 8;
            }
            250 => {
                let d = word(1)?;
                i.src[0] = Operand::V((d & 0xff) as u16);
                i.mods.dpp = Some(d);
                i.len = 8;
            }
            249 => {
                let d = word(1)?;
                i.src[0] =
                    if (d >> 23) & 1 == 1 { Operand::S((d & 0xff) as u8) } else { Operand::V((d & 0xff) as u16) };
                i.mods.sdwa = Some(d);
                i.len = 8;
            }
            _ => {}
        }
        if i.name.ends_with("mk_f32")
            || i.name.ends_with("ak_f32")
            || i.name.ends_with("mk_f16")
            || i.name.ends_with("ak_f16")
        {
            i.src[2] = Operand::Lit(word(i.len / 4)?);
            i.len += 4;
        }
        if i.format == Format::Vop2 && CARRY_OUT.contains(&i.name) {
            i.sdst = Operand::S(VCC);
        }
    } else if top9 == 0x1A7 && (w >> 16) & 0x7f == 0x2c {
        // gfx950's scaled MFMA: this 8-byte prefix (`v_mfma_ld_scale_b32`) with the scales, then the MFMA it scales.
        let w1 = word(1)?;
        let mut base = decode(code, offset + 8)?;
        base.name = match base.name {
            "v_mfma_f32_16x16x128_f8f6f4" => "v_mfma_scale_f32_16x16x128_f8f6f4",
            "v_mfma_f32_32x32x64_f8f6f4" => "v_mfma_scale_f32_32x32x64_f8f6f4",
            _ => return Err(unknown("scaled MFMA")),
        };
        base.offset = offset;
        base.len += 8;
        let (op_sel, op_sel_hi) = ((w >> 11) & 7, (w1 >> 27) & 3);
        base.mods.scale = Some(Scale {
            a: Operand::src(w1 & 0x1ff),
            b: Operand::src((w1 >> 9) & 0x1ff),
            a_high: false,
            b_high: false,
            a_fmt: 0,
            b_fmt: 0,
            block16: false,
            a_byte: (op_sel & 1 | (op_sel_hi & 1) << 1) as u8,
            b_byte: (op_sel >> 1 & 1 | (op_sel_hi >> 1 & 1) << 1) as u8,
        });
        return Ok(base);
    } else if top9 == 0x1A7 {
        let w1 = word(1)?;
        i.len = 8;
        i.format = Format::Vop3p;
        i.op = ((w >> 16) & 0x7f) as u16;
        i.name = named(&table::VOP3P, i.op as u32, "VOP3P opcode")?;
        i.dst = Operand::V((w & 0xff) as u16);
        i.src = [Operand::src(w1 & 0x1ff), Operand::src((w1 >> 9) & 0x1ff), Operand::src((w1 >> 18) & 0x1ff)];
        i.mods.neg_hi = ((w >> 8) & 7) as u8;
        i.mods.op_sel = ((w >> 11) & 7) as u8;
        i.mods.op_sel_hi = ((w1 >> 27) & 3) as u8 | (((w >> 14) & 1) << 2) as u8;
        i.mods.clamp = (w >> 15) & 1 == 1;
        i.mods.neg = ((w1 >> 29) & 7) as u8;
        if i.name.starts_with("v_mfma") || i.name.starts_with("v_smfmac") {
            // VOP3P-MAI: the clamp, op_sel and neg fields are acc_cd (D and C are AGPRs), CBSZ / ABID, A's and B's
            // AGPR bits and BLGP.
            let acc = |o: Operand, a: bool| match o {
                Operand::V(n) if a => Operand::A(n),
                o => o,
            };
            let acc_cd = (w >> 15) & 1 == 1;
            i.dst = acc(i.dst, acc_cd);
            i.src[0] = acc(i.src[0], (w1 >> 27) & 1 == 1);
            i.src[1] = acc(i.src[1], (w1 >> 28) & 1 == 1);
            // A sparse MFMA's src2 is its index register, a VGPR; its C is D.
            i.src[2] = acc(i.src[2], acc_cd && !i.name.starts_with("v_smfmac"));
            i.mods = Mods {
                cbsz: ((w >> 8) & 7) as u8,
                abid: ((w >> 11) & 0xf) as u8,
                blgp: ((w1 >> 29) & 7) as u8,
                ..Mods::default()
            };
        }
    } else if w >> 26 == 0b110100 {
        let w1 = word(1)?;
        i.len = 8;
        i.format = Format::Vop3;
        i.op = ((w >> 16) & 0x3ff) as u16;
        i.name = named(&table::VOP3, i.op as u32, "VOP3 opcode")?;
        i.src = [Operand::src(w1 & 0x1ff), Operand::src((w1 >> 9) & 0x1ff), Operand::src((w1 >> 18) & 0x1ff)];
        i.mods.clamp = (w >> 15) & 1 == 1;
        i.mods.omod = ((w1 >> 27) & 3) as u8;
        i.mods.neg = ((w1 >> 29) & 7) as u8;
        if i.op < 256 {
            i.dst = Operand::S((w & 0xff) as u8);
            i.mods.abs = ((w >> 8) & 7) as u8;
        } else if CARRY_OUT.contains(&i.name) || VOP3B.contains(&i.name) {
            i.dst = Operand::V((w & 0xff) as u16);
            i.sdst = Operand::S(((w >> 8) & 0x7f) as u8);
        } else {
            i.dst = if matches!(i.name, "v_readlane_b32" | "v_readfirstlane_b32") {
                Operand::S((w & 0xff) as u8)
            } else {
                Operand::V((w & 0xff) as u16)
            };
            i.mods.abs = ((w >> 8) & 7) as u8;
            i.mods.op_sel = ((w >> 11) & 0xf) as u8;
        }
    } else if w >> 26 == 0b110111 {
        let w1 = word(1)?;
        i.len = 8;
        let seg = (w >> 14) & 3;
        i.op = ((w >> 18) & 0x7f) as u16;
        let (format, table, what) = match seg {
            0 => (Format::Flat, &table::FLAT, "FLAT opcode"),
            1 => (Format::Scratch, &table::SCRATCH, "SCRATCH opcode"),
            2 => (Format::Global, &table::GLOBAL, "GLOBAL opcode"),
            _ => return Err(unknown("FLAT segment 3")),
        };
        i.format = format;
        // gfx950's wide loads to LDS have opcodes of their own, which the opcode tables (from the disassembler, which
        // takes them only with their LDS operand) leave out: as the loads they are, with the LDS bit.
        let lds_wide = match (seg, i.op) {
            (2, 0x7d) => Some("global_load_dwordx4"),
            (2, 0x7e) => Some("global_load_dwordx3"),
            _ => None,
        };
        i.name = match lds_wide {
            Some(n) => n,
            None => named(table, i.op as u32, what)?,
        };
        let acc = (w1 >> 23) & 1 == 1;
        let reg = |r: u32| if acc { Operand::A(r as u16) } else { Operand::V(r as u16) };
        i.dst = reg(w1 >> 24);
        // Scratch addresses take a VGPR only with SVE (bit 13).
        i.src[0] = if seg == 1 && (w >> 13) & 1 == 0 { Operand::None } else { Operand::V((w1 & 0xff) as u16) };
        i.src[1] = reg((w1 >> 8) & 0xff);
        let saddr = (w1 >> 16) & 0x7f;
        if seg != 0 && saddr != 0x7f {
            i.src[2] = Operand::S(saddr as u8);
        }
        i.imm = if seg == 0 { (w & 0xfff) as i32 } else { sext(w & 0x1fff, 13) };
        i.mods.cache = ((w >> 16) & 1) as u8 | (((w >> 17) & 1) << 1) as u8 | (((w >> 25) & 1) << 2) as u8;
        if seg != 1 {
            i.mods.flags = (((w >> 13) & 1 | lds_wide.is_some() as u32) << 3) as u8;
        }
        if i.name.contains("store") {
            i.dst = Operand::None;
        }
    } else if w >> 26 == 0b110110 {
        let w1 = word(1)?;
        i.len = 8;
        i.format = Format::Ds;
        i.op = ((w >> 17) & 0xff) as u16;
        i.name = named(&table::DS, i.op as u32, "DS opcode")?;
        let acc = (w >> 25) & 1 == 1;
        let reg = |r: u32| if acc { Operand::A(r as u16) } else { Operand::V(r as u16) };
        i.dst = reg(w1 >> 24);
        i.src = [Operand::V((w1 & 0xff) as u16), reg((w1 >> 8) & 0xff), reg((w1 >> 16) & 0xff)];
        i.imm = (w & 0xffff) as i32;
        i.mods.flags = (((w >> 16) & 1) << 2) as u8;
    } else if w >> 26 == 0b111000 || w >> 26 == 0b111010 {
        let w1 = word(1)?;
        i.len = 8;
        if w >> 26 == 0b111000 {
            i.format = Format::Mubuf;
            i.op = ((w >> 18) & 0x7f) as u16;
            i.name = named(&table::MUBUF, i.op as u32, "MUBUF opcode")?;
            i.imm = (w & 0xfff) as i32;
            i.mods.cache = ((w >> 14) & 1) as u8 | (((w >> 17) & 1) << 1) as u8 | (((w >> 15) & 1) << 2) as u8;
            i.mods.flags = (((w >> 16) & 1) << 3) as u8;
        } else {
            i.format = Format::Mtbuf;
            i.op = ((w >> 15) & 0xf) as u16;
            i.name = named(&table::MTBUF, i.op as u32, "MTBUF opcode")?;
            i.imm = (w & 0xfff) as i32 | ((((w >> 19) & 0xf) | ((w >> 23) & 7) << 4) << 16) as i32;
            i.mods.cache = ((w >> 14) & 1) as u8;
        }
        i.mods.flags |= ((w >> 12) & 1) as u8 | (((w >> 13) & 1) << 1) as u8;
        let acc = (w1 >> 23) & 1 == 1;
        i.dst = if acc { Operand::A(((w1 >> 8) & 0xff) as u16) } else { Operand::V(((w1 >> 8) & 0xff) as u16) };
        i.src = [Operand::V((w1 & 0xff) as u16), Operand::S((((w1 >> 16) & 0x1f) * 4) as u8), Operand::src(w1 >> 24)];
    } else {
        return Err(unknown("encoding"));
    }
    if matches!(i.format, Format::Sop1 | Format::Sop2 | Format::Sopc) && i.src.contains(&Operand::Special(255)) {
        let lit = Operand::Lit(word(1)?);
        i.src.iter_mut().filter(|s| **s == Operand::Special(255)).for_each(|s| *s = lit);
        i.len = 8;
    }
    // The AGPR moves name AGPRs in VGPR fields: the destination of a write, the source of a read.
    let agpr = |o: Operand| if let Operand::V(n) = o { Operand::A(n) } else { o };
    match i.name {
        "v_accvgpr_write_b32" => i.dst = agpr(i.dst),
        "v_accvgpr_read_b32" => i.src[0] = agpr(i.src[0]),
        "v_accvgpr_mov_b32" => (i.dst, i.src[0]) = (agpr(i.dst), agpr(i.src[0])),
        _ => {}
    }
    Ok(i)
}

/// VOP2 instructions whose 32-bit form writes a carry to vcc, and whose VOP3 form has a scalar destination.
const CARRY_OUT: &[&str] =
    &["v_add_co_u32", "v_sub_co_u32", "v_subrev_co_u32", "v_addc_co_u32", "v_subb_co_u32", "v_subbrev_co_u32"];

/// Other VOP3 instructions with a scalar destination (VOP3b).
const VOP3B: &[&str] = &["v_div_scale_f32", "v_div_scale_f64", "v_mad_u64_u32", "v_mad_i64_i32"];

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-isa/gfx9.rs"]
mod tests;
