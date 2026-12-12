//! What the decoders of every family share: decoded instructions ([`Inst`]), their operands and modifiers, decoding
//! errors, and reading an instruction's words.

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
    /// GFX12's DPP8FI (src0 234): DPP8 that reads inactive lanes too; plain DPP8 reads 0 from them.
    pub dpp8_fi: bool,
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
    /// An instruction of one dword at `offset` without operands, which a decoder fills in.
    pub(crate) fn new(offset: u32) -> Inst {
        Inst {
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
        }
    }

    /// The byte offset a branch goes to.
    pub fn target(&self) -> u32 {
        (self.offset as i64 + 4 + self.imm as i64 * 4) as u32
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// An encoding or opcode the architecture does not have, or one this decoder does not know yet.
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

/// The dwords of the instruction at byte `offset` of some code, as a decoder reads them.
pub(crate) struct Words<'a> {
    code: &'a [u8],
    offset: u32,
    /// The first dword.
    pub w: u32,
}

impl<'a> Words<'a> {
    pub fn new(code: &'a [u8], offset: u32) -> Result<Self, Error> {
        let mut words = Words { code, offset, w: 0 };
        words.w = words.get(0)?;
        Ok(words)
    }

    /// The instruction's byte offset.
    pub fn offset(&self) -> u32 {
        self.offset
    }

    /// Dword `n` of the instruction.
    pub fn get(&self, n: u32) -> Result<u32, Error> {
        let at = (self.offset + 4 * n) as usize;
        self.code
            .get(at..at + 4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
            .ok_or(Error::Truncated { offset: self.offset })
    }

    /// The error of an encoding or opcode `what` the decoder does not know.
    pub fn unknown(&self, what: &'static str) -> Error {
        Error::Unknown { offset: self.offset, word: self.w, what }
    }

    /// The mnemonic of opcode `op` in `table`, or the error of an unknown `what`.
    pub fn named(&self, table: &[&'static str], op: u32, what: &'static str) -> Result<&'static str, Error> {
        table.get(op as usize).copied().filter(|n| !n.is_empty()).ok_or_else(|| self.unknown(what))
    }
}

/// The opcode tables of the scalar ALU formats.
pub(crate) struct SopTables {
    pub sop1: &'static [&'static str],
    pub sop2: &'static [&'static str],
    pub sopk: &'static [&'static str],
    pub sopc: &'static [&'static str],
    pub sopp: &'static [&'static str],
}

/// A scalar ALU instruction (SOP1, SOP2, SOPK, SOPC, SOPP), whose encodings GFX9 and GFX12 share; `reg` gives the
/// operand of a scalar register or source code. A literal source stays `Special(255)`.
pub(crate) fn sop(i: &mut Inst, words: &Words, t: &SopTables, reg: fn(u32) -> Operand) -> Result<(), Error> {
    let w = words.w;
    match w >> 23 {
        0x17D => {
            i.format = Format::Sop1;
            i.op = ((w >> 8) & 0xff) as u16;
            i.name = words.named(t.sop1, i.op as u32, "SOP1 opcode")?;
            i.dst = reg((w >> 16) & 0x7f);
            i.src[0] = reg(w & 0xff);
        }
        0x17E => {
            i.format = Format::Sopc;
            i.op = ((w >> 16) & 0x7f) as u16;
            i.name = words.named(t.sopc, i.op as u32, "SOPC opcode")?;
            i.src = [reg(w & 0xff), reg((w >> 8) & 0xff), Operand::None];
        }
        0x17F => {
            i.format = Format::Sopp;
            i.op = ((w >> 16) & 0x7f) as u16;
            i.name = words.named(t.sopp, i.op as u32, "SOPP opcode")?;
            i.imm = w as u16 as i16 as i32;
        }
        _ if w >> 28 == 0xB => {
            i.format = Format::Sopk;
            i.op = ((w >> 23) & 0x1f) as u16;
            i.name = words.named(t.sopk, i.op as u32, "SOPK opcode")?;
            i.dst = reg((w >> 16) & 0x7f);
            i.imm = w as u16 as i16 as i32;
            if i.name == "s_setreg_imm32_b32" {
                i.src[0] = Operand::Lit(words.get(1)?);
                i.len = 8;
            }
        }
        _ => {
            i.format = Format::Sop2;
            i.op = ((w >> 23) & 0x7f) as u16;
            i.name = words.named(t.sop2, i.op as u32, "SOP2 opcode")?;
            i.dst = reg((w >> 16) & 0x7f);
            i.src = [reg(w & 0xff), reg((w >> 8) & 0xff), Operand::None];
        }
    }
    Ok(())
}

/// Whether a VOP1/VOP2 instruction takes a 32-bit constant after its words (`v_fmamk_f32`, `v_fmaak_f16`).
pub(crate) fn takes_k32(name: &str) -> bool {
    name.ends_with("mk_f32") || name.ends_with("ak_f32") || name.ends_with("mk_f16") || name.ends_with("ak_f16")
}
