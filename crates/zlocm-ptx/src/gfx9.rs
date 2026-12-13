//! GFX9 instruction semantics in PTX. Most instructions are a row of a table: source types, result type and a PTX
//! template; the rest have their own function. Template placeholders: `$0`-`$2` sources, `$d` the result, `$D` the
//! destination's current value, `$e $f` 32-bit and `$E $F` 64-bit temporaries, `$p` a predicate, `$k`/`$K` the
//! sign-/zero-extended SOPK immediate, `$L` the lanes below this one in the low mask word (`v_mbcnt_lo`), `$H` the
//! same in the high word.

use crate::{Em, Error, Result, unsupported};

#[path = "buffer.rs"]
mod buffer;
#[path = "convert.rs"]
mod convert;
#[path = "excp.rs"]
mod excp;
#[path = "memory.rs"]
mod memory;
#[path = "mfma.rs"]
mod mfma;
#[path = "minmax.rs"]
mod minmax;
#[path = "swmmac.rs"]
mod swmmac;
#[path = "trans.rs"]
mod trans;
#[path = "valu12.rs"]
mod valu12;
#[path = "valu_more.rs"]
mod valu_more;
pub(crate) use memory::gfx12 as gfx12_memory;
#[path = "scalar.rs"]
pub(crate) mod scalar;
pub(crate) use mfma::cvt_scale_pk;
use std::fmt::Write;
use zlocm_isa::gfx9::{EXEC, EXECZ, Format, Inst, M0, Operand, SCC, VCC, VCCZ};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ty {
    B32,
    U32,
    I32,
    F32,
    /// A half in the low 16 bits of a 32-bit register.
    F16,
    B64,
    U64,
    I64,
    F64,
}

impl Ty {
    fn parse(s: &str) -> Ty {
        match s {
            "b32" => Ty::B32,
            "u32" => Ty::U32,
            "i32" => Ty::I32,
            "f32" => Ty::F32,
            "f16" => Ty::F16,
            "b64" => Ty::B64,
            "u64" => Ty::U64,
            "i64" => Ty::I64,
            "f64" => Ty::F64,
            _ => panic!("type {s}"),
        }
    }
    fn wide(self) -> bool {
        matches!(self, Ty::B64 | Ty::U64 | Ty::I64 | Ty::F64)
    }
    fn float(self) -> bool {
        matches!(self, Ty::F32 | Ty::F64 | Ty::F16)
    }
}

/// `(sources, result)` of a signature like `"f32 f32 -> f32"`; result `None` for `"-> "`.
fn signature(sig: &str) -> (Vec<Ty>, Option<Ty>) {
    let (src, dst) = sig.split_once("->").unwrap();
    (src.split_whitespace().map(Ty::parse).collect(), dst.split_whitespace().next().map(Ty::parse))
}

pub fn is_branch(i: &Inst) -> bool {
    (i.format == Format::Sopp && (i.name == "s_branch" || i.name.starts_with("s_cbranch_"))) || scalar::is_branch(i)
}

pub fn inst(em: &mut Em, i: &Inst) -> Result<()> {
    match i.format {
        Format::Sopp => sopp(em, i),
        Format::Smem => smem(em, i),
        Format::Sop1 | Format::Sop2 | Format::Sopk | Format::Sopc => salu(em, i),
        Format::Vop1 | Format::Vop2 | Format::Vop3 | Format::Vopc | Format::Vop3p => valu(em, i),
        Format::Flat | Format::Global | Format::Scratch => flat(em, i),
        Format::Ds => ds(em, i),
        // Cache write-back / invalidation, the halves of a release / acquire fence: a PTX fence orders the same.
        Format::Mubuf if matches!(i.name, "buffer_wbl2" | "buffer_inv" | "buffer_wbinvl1" | "buffer_wbinvl1_vol") => {
            let scope = if i.mods.cache & 0b101 == 0b101 { "sys" } else { "gpu" };
            em.line(format!("fence.acq_rel.{scope}"));
            Ok(())
        }
        Format::Mubuf | Format::Mtbuf => buffer::buffer(em, i),
        Format::Tensor => unsupported("tensor data mover"),
    }
}

// Operands.

fn inline_f32(code: u8) -> u32 {
    match code {
        240 => 0x3f00_0000,
        241 => 0xbf00_0000,
        242 => 0x3f80_0000,
        243 => 0xbf80_0000,
        244 => 0x4000_0000,
        245 => 0xc000_0000,
        246 => 0x4080_0000,
        247 => 0xc080_0000,
        _ => 0x3e22_f983,
    }
}

fn inline_f64(code: u8) -> u64 {
    match code {
        240 => 0x3fe0_0000_0000_0000,
        241 => 0xbfe0_0000_0000_0000,
        242 => 0x3ff0_0000_0000_0000,
        243 => 0xbff0_0000_0000_0000,
        244 => 0x4000_0000_0000_0000,
        245 => 0xc000_0000_0000_0000,
        246 => 0x4010_0000_0000_0000,
        247 => 0xc010_0000_0000_0000,
        _ => 0x3fc4_5f30_6dc9_c882,
    }
}

fn inline_f16(code: u8) -> u32 {
    match code {
        240 => 0x3800,
        241 => 0xb800,
        242 => 0x3c00,
        243 => 0xbc00,
        244 => 0x4000,
        245 => 0xc000,
        246 => 0x4400,
        247 => 0xc400,
        _ => 0x3118,
    }
}

fn imm32(bits: u32, ty: Ty) -> String {
    if ty == Ty::F32 { format!("0f{bits:08X}") } else { format!("0x{bits:X}") }
}

fn imm64(bits: u64, ty: Ty) -> String {
    if ty == Ty::F64 { format!("0d{bits:016X}") } else { format!("0x{bits:X}") }
}

/// A GFX12 WMMA (`mfma::wmma`).
pub(crate) fn wmma(em: &mut Em, i: &Inst) -> Result<()> {
    mfma::wmma(em, i)
}

/// A 32-bit source, of lane half `h` when it is a vector register.
fn src32(em: &mut Em, o: Operand, h: usize, ty: Ty) -> Result<String> {
    Ok(match o {
        Operand::S(n) => format!("%s{n}"),
        Operand::V(n) => em.v(n, h),
        Operand::Int(i) => imm32(i as u32, ty),
        Operand::Float(c) if ty == Ty::F16 => imm32(inline_f16(c), ty),
        Operand::Float(c) => imm32(inline_f32(c), ty),
        Operand::Lit(x) => imm32(x, ty),
        Operand::Special(SCC) => {
            let t = em.t();
            em.line(format!("selp.u32 {t}, 1, 0, %scc"));
            t
        }
        Operand::Special(c @ (VCCZ | EXECZ)) => {
            let (t, p) = mask_zero(em, if c == VCCZ { VCC } else { EXEC });
            em.line(format!("selp.u32 {t}, 1, 0, {p}"));
            t
        }
        // An aperture read as 32 bits is its high dword; gfx1250's flat scratch base is two halves.
        Operand::Special(c @ 235..=238) => imm32((aperture(c) >> 32) as u32, ty),
        Operand::Special(c @ 230..=231) => imm32((crate::PRIVATE_APERTURE >> (32 * (c - 230))) as u32, ty),
        o => return unsupported(format!("operand {o:?}")),
    })
}

/// Whether the lane mask in `s[r:r+1]` is zero: the predicate, and the temporary its OR is in.
fn mask_zero(em: &mut Em, r: u8) -> (String, String) {
    let (t, p) = (em.t(), em.p());
    em.line(format!("or.b32 {t}, %s{r}, %s{}; setp.eq.b32 {p}, {t}, 0", r + 1));
    (t, p)
}

/// `src_shared_base`, `src_shared_limit`, `src_private_base`, `src_private_limit`.
fn aperture(code: u16) -> u64 {
    match code {
        235 => crate::SHARED_APERTURE,
        236 => crate::SHARED_APERTURE | 0xFFFF_FFFF,
        237 => crate::PRIVATE_APERTURE,
        _ => crate::PRIVATE_APERTURE | 0xFFFF_FFFF,
    }
}

/// A 64-bit source (a register pair).
fn src64(em: &mut Em, o: Operand, h: usize, ty: Ty) -> Result<String> {
    Ok(match o {
        Operand::S(n) => {
            let d = em.d();
            em.line(format!("mov.b64 {d}, {{%s{n}, %s{}}}", n + 1));
            d
        }
        Operand::V(n) => {
            let (d, lo, hi) = (em.d(), em.v(n, h), em.v(n + 1, h));
            em.line(format!("mov.b64 {d}, {{{lo}, {hi}}}"));
            d
        }
        Operand::Int(i) => imm64(i as i64 as u64, ty),
        Operand::Float(c) => imm64(inline_f64(c), ty),
        // A 64-bit float takes a literal as its high half; an integer zero-extends it.
        Operand::Lit(x) => imm64(if ty == Ty::F64 { (x as u64) << 32 } else { x as u64 }, ty),
        Operand::Lit64(x) => imm64(x, ty),
        Operand::Special(c @ 235..=238) => imm64(aperture(c), Ty::B64),
        // gfx1250's `src_flat_scratch_base`: generic private addresses are it plus the private offset.
        Operand::Special(230) => imm64(crate::PRIVATE_APERTURE, Ty::B64),
        o => return unsupported(format!("64-bit operand {o:?}")),
    })
}

fn src(em: &mut Em, o: Operand, h: usize, ty: Ty) -> Result<String> {
    if ty.wide() { src64(em, o, h, ty) } else { src32(em, o, h, ty) }
}

fn put_scalar(em: &mut Em, dst: Operand, v: &str, ty: Ty) -> Result<()> {
    let Operand::S(n) = dst else { return unsupported(format!("scalar result to {dst:?}")) };
    if n >= 128 {
        // Codes 128 and up name constants and read-only sources (src_shared_base, src_scc, ...), no register a
        // write could change: taken as discarded.
        return Ok(());
    }
    if ty.wide() {
        em.line(format!("mov.b64 {{%s{n}, %s{}}}, {v}", n + 1));
    } else {
        em.line(format!("mov.b32 %s{n}, {v}"));
    }
    Ok(())
}

/// `v_permlane32_swap_b32 vdst, vsrc` swaps lanes 32-63 of vdst with lanes 0-31 of vsrc: here the high half of
/// one register with the low half of the other in each thread. `v_permlane16_swap_b32` swaps lanes 16-31 of each
/// 32 of vdst with lanes 0-15 of vsrc. A lane takes its new value where it is active.
fn permlane_swap(em: &mut Em, i: &Inst) -> Result<()> {
    let (Operand::V(d), Operand::V(s)) = (i.dst, i.src[0]) else { return unsupported("permlane swap operands") };
    if i.name == "v_permlane32_swap_b32" {
        let (dh, sl) = (em.v(d, 1), em.v(s, 0));
        let (e0, e1) = (em.exec(0), em.exec(1));
        put_vector(em, Operand::V(d), 1, &sl, Ty::B32, &e1)?;
        put_vector(em, Operand::V(s), 0, &dh, Ty::B32, &e0)?;
        return Ok(());
    }
    for h in 0..em.halves {
        let (dv, sv, dx, sx, high) = (em.v(d, h), em.v(s, h), em.t(), em.t(), em.p());
        em.line(format!("shfl.sync.bfly.b32 {dx}, {dv}, 16, 31, 0xffffffff"));
        em.line(format!("shfl.sync.bfly.b32 {sx}, {sv}, 16, 31, 0xffffffff"));
        let e = em.exec(h);
        let (eh, el) = (em.p(), em.p());
        em.line(format!("setp.ge.u32 {high}, %lane, 16; and.pred {eh}, {high}, {e}"));
        em.line(format!("not.pred {el}, {high}; and.pred {el}, {el}, {e}"));
        put_vector(em, Operand::V(d), h, &sx, Ty::B32, &eh)?;
        put_vector(em, Operand::V(s), h, &dx, Ty::B32, &el)?;
    }
    Ok(())
}

/// `v_permlane16_b32` / `v_permlanex16_b32` (one lane per thread): lane i reads src0 from lane sel + 16 r of its
/// own row of 16 (the other row for x16), sel being the 4-bit field i mod 8 of src1 (i mod 16 < 8) or src2. Unless
/// OPSEL[0] (fetch inactive) is set, a lane whose source is inactive keeps its value, or writes 0 with OPSEL[1].
pub(crate) fn permlane16(em: &mut Em, i: &Inst) -> Result<()> {
    if em.halves != 1 {
        return unsupported("v_permlane16 in a wave of 64");
    }
    let Operand::V(d) = i.dst else { return unsupported("permlane16 operands") };
    let src = src32(em, i.src[0], 0, Ty::B32)?;
    let (lo, hi) = (src32(em, i.src[1], 0, Ty::B32)?, src32(em, i.src[2], 0, Ty::B32)?);
    let (r, w, sel, from, v, p) = (em.t(), em.t(), em.t(), em.t(), em.t(), em.p());
    em.line(format!("and.b32 {r}, %lane, 15; setp.lt.u32 {p}, {r}, 8; selp.b32 {w}, {lo}, {hi}, {p}"));
    em.line(format!("and.b32 {r}, {r}, 7; shl.b32 {r}, {r}, 2; shr.u32 {sel}, {w}, {r}; and.b32 {sel}, {sel}, 15"));
    let row = if i.name == "v_permlanex16_b32" { "xor.b32 {from}, {from}, 16" } else { "" };
    em.line(format!("and.b32 {from}, %lane, 16; {}", row.replace("{from}", &from)));
    em.line(format!("add.u32 {from}, {from}, {sel}; shfl.sync.idx.b32 {v}, {src}, {from}, 31, -1"));
    if i.mods.op_sel & 1 == 0 {
        let (bit, keep) = (em.t(), em.p());
        em.line(format!("shr.u32 {bit}, %s{EXEC}, {from}; and.b32 {bit}, {bit}, 1; setp.eq.u32 {keep}, {bit}, 0"));
        let old = em.v(d, 0);
        let fill = if i.mods.op_sel & 2 != 0 { "0".to_string() } else { old };
        em.line(format!("@{keep} mov.b32 {v}, {fill}"));
    }
    let e = em.exec(0);
    put_vector(em, Operand::V(d), 0, &v, Ty::B32, &e)
}

/// Writes a vector result. The write takes effect after the instruction (`Em::commit`): every lane reads its
/// sources before any lane writes, and one lane half's result must not change what the other half reads.
fn put_vector(em: &mut Em, dst: Operand, h: usize, v: &str, ty: Ty, exec: &str) -> Result<()> {
    match dst {
        // As two 32-bit writes, which `Em::line` makes selects.
        Operand::V(n) if ty.wide() => {
            let (lo, hi, tl, th, e) = (em.v(n, h), em.v(n + 1, h), em.t(), em.t(), snapshot(em, exec));
            em.line(format!("mov.b64 {{{tl}, {th}}}, {v}"));
            em.pending.push(format!("@{e} mov.b32 {lo}, {tl}"));
            em.pending.push(format!("@{e} mov.b32 {hi}, {th}"));
        }
        Operand::V(n) => {
            let (r, e) = (em.v(n, h), snapshot(em, exec));
            // A constant stays as it is until the write; a register is copied.
            let t = if !v.starts_with('%') {
                v.to_string()
            } else {
                let t = em.t();
                em.line(format!("mov.b32 {t}, {v}"));
                t
            };
            em.pending.push(format!("@{e} mov.b32 {r}, {t}"));
        }
        d => return unsupported(format!("vector result to {d:?}")),
    }
    Ok(())
}

/// A predicate holding `p`'s value now, for a write made at the end of the instruction: exec's own (`%ex<h>` stays
/// as it is until then), others copied.
fn snapshot(em: &mut Em, p: &str) -> String {
    if p.starts_with("%ex") {
        return p.to_string();
    }
    let e = em.p();
    em.line(format!("mov.pred {e}, {p}"));
    e
}

struct Fill<'a> {
    srcs: &'a [String],
    d: &'a str,
    cur: Option<&'a str>,
    imm: i32,
    lt: (&'a str, &'a str),
}

fn fill(em: &mut Em, tmpl: &str, f: &Fill) -> String {
    let mut out = String::new();
    let (mut e, mut ff, mut ee, mut fff, mut p) = (None, None, None, None, None);
    let mut chars = tmpl.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '$' {
            out.push(c);
            continue;
        }
        let k = chars.next().unwrap();
        let s = match k {
            '0'..='2' => f.srcs[k as usize - '0' as usize].clone(),
            'd' => f.d.to_string(),
            'D' => f.cur.expect("template reads $D").to_string(),
            'e' => e.get_or_insert_with(|| em.t()).clone(),
            'f' => ff.get_or_insert_with(|| em.t()).clone(),
            'E' => ee.get_or_insert_with(|| em.d()).clone(),
            'F' => fff.get_or_insert_with(|| em.d()).clone(),
            'p' => p.get_or_insert_with(|| em.p()).clone(),
            'k' => format!("{}", f.imm as i16 as i32),
            'K' => format!("{}", f.imm as u16),
            'L' => f.lt.0.to_string(),
            'H' => f.lt.1.to_string(),
            _ => panic!("template placeholder ${k}"),
        };
        out.push_str(&s);
    }
    out
}

// Scalar ALU.

/// How a scalar instruction sets SCC beyond its template.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scc {
    Keep,
    /// SCC = result != 0.
    NonZero,
}

#[rustfmt::skip]
const SALU: &[(&str, &str, Scc, &str)] = &[
    ("s_add_u32", "u32 u32 -> u32", Scc::Keep, "add.cc.u32 $d, $0, $1; addc.u32 $e, 0, 0; setp.ne.u32 %scc, $e, 0"),
    ("s_sub_u32", "u32 u32 -> u32", Scc::Keep, "sub.cc.u32 $d, $0, $1; subc.u32 $e, 0, 0; setp.ne.u32 %scc, $e, 0"),
    ("s_addc_u32", "u32 u32 -> u32", Scc::Keep, "cvt.u64.u32 $E, $0; cvt.u64.u32 $F, $1; add.u64 $E, $E, $F; selp.u64 $F, 1, 0, %scc; add.u64 $E, $E, $F; cvt.u32.u64 $d, $E; shr.u64 $E, $E, 32; setp.ne.u64 %scc, $E, 0"),
    ("s_subb_u32", "u32 u32 -> u32", Scc::Keep, "selp.u32 $e, 1, 0, %scc; sub.u32 $d, $0, $1; sub.u32 $d, $d, $e; cvt.u64.u32 $E, $1; cvt.u64.u32 $F, $e; add.u64 $E, $E, $F; cvt.u64.u32 $F, $0; setp.gt.u64 %scc, $E, $F"),
    ("s_add_i32", "u32 u32 -> u32", Scc::Keep, "add.u32 $d, $0, $1; xor.b32 $e, $0, $d; xor.b32 $f, $1, $d; and.b32 $e, $e, $f; setp.lt.s32 %scc, $e, 0"),
    ("s_sub_i32", "u32 u32 -> u32", Scc::Keep, "sub.u32 $d, $0, $1; xor.b32 $e, $0, $1; xor.b32 $f, $0, $d; and.b32 $e, $e, $f; setp.lt.s32 %scc, $e, 0"),
    ("s_min_i32", "i32 i32 -> i32", Scc::Keep, "min.s32 $d, $0, $1; setp.lt.s32 %scc, $0, $1"),
    ("s_min_u32", "u32 u32 -> u32", Scc::Keep, "min.u32 $d, $0, $1; setp.lt.u32 %scc, $0, $1"),
    ("s_max_i32", "i32 i32 -> i32", Scc::Keep, "max.s32 $d, $0, $1; setp.gt.s32 %scc, $0, $1"),
    ("s_max_u32", "u32 u32 -> u32", Scc::Keep, "max.u32 $d, $0, $1; setp.gt.u32 %scc, $0, $1"),
    ("s_cselect_b32", "b32 b32 -> b32", Scc::Keep, "selp.b32 $d, $0, $1, %scc"),
    ("s_cselect_b64", "b64 b64 -> b64", Scc::Keep, "selp.b64 $d, $0, $1, %scc"),
    ("s_and_b32", "b32 b32 -> b32", Scc::NonZero, "and.b32 $d, $0, $1"),
    ("s_and_b64", "b64 b64 -> b64", Scc::NonZero, "and.b64 $d, $0, $1"),
    ("s_or_b32", "b32 b32 -> b32", Scc::NonZero, "or.b32 $d, $0, $1"),
    ("s_or_b64", "b64 b64 -> b64", Scc::NonZero, "or.b64 $d, $0, $1"),
    ("s_xor_b32", "b32 b32 -> b32", Scc::NonZero, "xor.b32 $d, $0, $1"),
    ("s_xor_b64", "b64 b64 -> b64", Scc::NonZero, "xor.b64 $d, $0, $1"),
    ("s_andn2_b32", "b32 b32 -> b32", Scc::NonZero, "not.b32 $e, $1; and.b32 $d, $0, $e"),
    ("s_andn2_b64", "b64 b64 -> b64", Scc::NonZero, "not.b64 $E, $1; and.b64 $d, $0, $E"),
    ("s_orn2_b32", "b32 b32 -> b32", Scc::NonZero, "not.b32 $e, $1; or.b32 $d, $0, $e"),
    ("s_orn2_b64", "b64 b64 -> b64", Scc::NonZero, "not.b64 $E, $1; or.b64 $d, $0, $E"),
    ("s_nand_b32", "b32 b32 -> b32", Scc::NonZero, "and.b32 $d, $0, $1; not.b32 $d, $d"),
    ("s_nand_b64", "b64 b64 -> b64", Scc::NonZero, "and.b64 $d, $0, $1; not.b64 $d, $d"),
    ("s_nor_b32", "b32 b32 -> b32", Scc::NonZero, "or.b32 $d, $0, $1; not.b32 $d, $d"),
    ("s_nor_b64", "b64 b64 -> b64", Scc::NonZero, "or.b64 $d, $0, $1; not.b64 $d, $d"),
    ("s_xnor_b32", "b32 b32 -> b32", Scc::NonZero, "xor.b32 $d, $0, $1; not.b32 $d, $d"),
    ("s_xnor_b64", "b64 b64 -> b64", Scc::NonZero, "xor.b64 $d, $0, $1; not.b64 $d, $d"),
    ("s_lshl_b32", "b32 u32 -> b32", Scc::NonZero, "and.b32 $e, $1, 31; shl.b32 $d, $0, $e"),
    ("s_lshl_b64", "b64 u32 -> b64", Scc::NonZero, "and.b32 $e, $1, 63; shl.b64 $d, $0, $e"),
    ("s_lshr_b32", "b32 u32 -> b32", Scc::NonZero, "and.b32 $e, $1, 31; shr.b32 $d, $0, $e"),
    ("s_lshr_b64", "b64 u32 -> b64", Scc::NonZero, "and.b32 $e, $1, 63; shr.b64 $d, $0, $e"),
    ("s_ashr_i32", "i32 u32 -> i32", Scc::NonZero, "and.b32 $e, $1, 31; shr.s32 $d, $0, $e"),
    ("s_ashr_i64", "i64 u32 -> i64", Scc::NonZero, "and.b32 $e, $1, 63; shr.s64 $d, $0, $e"),
    ("s_bfm_b32", "u32 u32 -> b32", Scc::Keep, "and.b32 $e, $0, 31; shl.b32 $d, 1, $e; sub.u32 $d, $d, 1; and.b32 $e, $1, 31; shl.b32 $d, $d, $e"),
    ("s_bfm_b64", "u32 u32 -> b64", Scc::Keep, "and.b32 $e, $0, 63; shl.b64 $d, 1, $e; sub.u64 $d, $d, 1; and.b32 $e, $1, 63; shl.b64 $d, $d, $e"),
    ("s_mul_i32", "u32 u32 -> u32", Scc::Keep, "mul.lo.u32 $d, $0, $1"),
    ("s_mul_hi_u32", "u32 u32 -> u32", Scc::Keep, "mul.hi.u32 $d, $0, $1"),
    ("s_mul_hi_i32", "i32 i32 -> i32", Scc::Keep, "mul.hi.s32 $d, $0, $1"),
    ("s_bfe_u32", "u32 u32 -> u32", Scc::NonZero, "bfe.u32 $e, $1, 0, 5; bfe.u32 $f, $1, 16, 7; bfe.u32 $d, $0, $e, $f"),
    ("s_bfe_i32", "i32 u32 -> i32", Scc::NonZero, "bfe.u32 $e, $1, 0, 5; bfe.u32 $f, $1, 16, 7; bfe.s32 $d, $0, $e, $f"),
    ("s_bfe_u64", "u64 u32 -> u64", Scc::NonZero, "bfe.u32 $e, $1, 0, 6; bfe.u32 $f, $1, 16, 7; bfe.u64 $d, $0, $e, $f"),
    ("s_bfe_i64", "i64 u32 -> i64", Scc::NonZero, "bfe.u32 $e, $1, 0, 6; bfe.u32 $f, $1, 16, 7; bfe.s64 $d, $0, $e, $f"),
    ("s_absdiff_i32", "i32 i32 -> i32", Scc::NonZero, "sub.s32 $d, $0, $1; abs.s32 $d, $d"),
    ("s_lshl1_add_u32", "u32 u32 -> u32", Scc::Keep, "cvt.u64.u32 $E, $0; shl.b64 $E, $E, 1; cvt.u64.u32 $F, $1; add.u64 $E, $E, $F; cvt.u32.u64 $d, $E; shr.u64 $E, $E, 32; setp.ne.u64 %scc, $E, 0"),
    ("s_lshl2_add_u32", "u32 u32 -> u32", Scc::Keep, "cvt.u64.u32 $E, $0; shl.b64 $E, $E, 2; cvt.u64.u32 $F, $1; add.u64 $E, $E, $F; cvt.u32.u64 $d, $E; shr.u64 $E, $E, 32; setp.ne.u64 %scc, $E, 0"),
    ("s_lshl3_add_u32", "u32 u32 -> u32", Scc::Keep, "cvt.u64.u32 $E, $0; shl.b64 $E, $E, 3; cvt.u64.u32 $F, $1; add.u64 $E, $E, $F; cvt.u32.u64 $d, $E; shr.u64 $E, $E, 32; setp.ne.u64 %scc, $E, 0"),
    ("s_lshl4_add_u32", "u32 u32 -> u32", Scc::Keep, "cvt.u64.u32 $E, $0; shl.b64 $E, $E, 4; cvt.u64.u32 $F, $1; add.u64 $E, $E, $F; cvt.u32.u64 $d, $E; shr.u64 $E, $E, 32; setp.ne.u64 %scc, $E, 0"),
    ("s_pack_ll_b32_b16", "b32 b32 -> b32", Scc::Keep, "prmt.b32 $d, $0, $1, 0x5410"),
    ("s_pack_lh_b32_b16", "b32 b32 -> b32", Scc::Keep, "prmt.b32 $d, $0, $1, 0x7610"),
    ("s_pack_hh_b32_b16", "b32 b32 -> b32", Scc::Keep, "prmt.b32 $d, $0, $1, 0x7632"),
    // SOP1
    ("s_mov_b32", "b32 -> b32", Scc::Keep, "mov.b32 $d, $0"),
    ("s_mov_b64", "b64 -> b64", Scc::Keep, "mov.b64 $d, $0"),
    ("s_cmov_b32", "b32 -> b32", Scc::Keep, "selp.b32 $d, $0, $D, %scc"),
    ("s_cmov_b64", "b64 -> b64", Scc::Keep, "selp.b64 $d, $0, $D, %scc"),
    ("s_not_b32", "b32 -> b32", Scc::NonZero, "not.b32 $d, $0"),
    ("s_not_b64", "b64 -> b64", Scc::NonZero, "not.b64 $d, $0"),
    ("s_brev_b32", "b32 -> b32", Scc::Keep, "brev.b32 $d, $0"),
    ("s_brev_b64", "b64 -> b64", Scc::Keep, "brev.b64 $d, $0"),
    ("s_bcnt0_i32_b32", "b32 -> u32", Scc::NonZero, "popc.b32 $d, $0; sub.u32 $d, 32, $d"),
    ("s_bcnt0_i32_b64", "b64 -> u32", Scc::NonZero, "popc.b64 $d, $0; sub.u32 $d, 64, $d"),
    ("s_bcnt1_i32_b32", "b32 -> u32", Scc::NonZero, "popc.b32 $d, $0"),
    ("s_bcnt1_i32_b64", "b64 -> u32", Scc::NonZero, "popc.b64 $d, $0"),
    ("s_ff1_i32_b32", "b32 -> u32", Scc::Keep, "brev.b32 $e, $0; bfind.shiftamt.u32 $d, $e"),
    ("s_ff1_i32_b64", "b64 -> u32", Scc::Keep, "brev.b64 $E, $0; bfind.shiftamt.u64 $d, $E"),
    ("s_ff0_i32_b32", "b32 -> u32", Scc::Keep, "not.b32 $e, $0; brev.b32 $e, $e; bfind.shiftamt.u32 $d, $e"),
    ("s_ff0_i32_b64", "b64 -> u32", Scc::Keep, "not.b64 $E, $0; brev.b64 $E, $E; bfind.shiftamt.u64 $d, $E"),
    ("s_flbit_i32_b32", "b32 -> u32", Scc::Keep, "bfind.shiftamt.u32 $d, $0"),
    ("s_flbit_i32_b64", "b64 -> u32", Scc::Keep, "bfind.shiftamt.u64 $d, $0"),
    ("s_flbit_i32", "i32 -> u32", Scc::Keep, "bfind.shiftamt.s32 $d, $0"),
    ("s_flbit_i32_i64", "i64 -> u32", Scc::Keep, "bfind.shiftamt.s64 $d, $0"),
    ("s_sext_i32_i8", "b32 -> b32", Scc::Keep, "cvt.s32.s8 $d, $0"),
    ("s_sext_i32_i16", "b32 -> b32", Scc::Keep, "cvt.s32.s16 $d, $0"),
    ("s_bitset0_b32", "u32 -> b32", Scc::Keep, "and.b32 $e, $0, 31; shl.b32 $e, 1, $e; not.b32 $e, $e; and.b32 $d, $D, $e"),
    ("s_bitset1_b32", "u32 -> b32", Scc::Keep, "and.b32 $e, $0, 31; shl.b32 $e, 1, $e; or.b32 $d, $D, $e"),
    ("s_bitset0_b64", "u32 -> b64", Scc::Keep, "and.b32 $e, $0, 63; shl.b64 $E, 1, $e; not.b64 $E, $E; and.b64 $d, $D, $E"),
    ("s_bitset1_b64", "u32 -> b64", Scc::Keep, "and.b32 $e, $0, 63; shl.b64 $E, 1, $e; or.b64 $d, $D, $E"),
    ("s_abs_i32", "i32 -> i32", Scc::NonZero, "abs.s32 $d, $0"),
    ("s_and_saveexec_b64", "b64 -> b64", Scc::Keep, "mov.b64 $d, {%s126, %s127}; and.b64 $E, $0, $d; mov.b64 {%s126, %s127}, $E; setp.ne.b64 %scc, $E, 0"),
    ("s_or_saveexec_b64", "b64 -> b64", Scc::Keep, "mov.b64 $d, {%s126, %s127}; or.b64 $E, $0, $d; mov.b64 {%s126, %s127}, $E; setp.ne.b64 %scc, $E, 0"),
    ("s_xor_saveexec_b64", "b64 -> b64", Scc::Keep, "mov.b64 $d, {%s126, %s127}; xor.b64 $E, $0, $d; mov.b64 {%s126, %s127}, $E; setp.ne.b64 %scc, $E, 0"),
    ("s_andn2_saveexec_b64", "b64 -> b64", Scc::Keep, "mov.b64 $d, {%s126, %s127}; not.b64 $E, $d; and.b64 $E, $0, $E; mov.b64 {%s126, %s127}, $E; setp.ne.b64 %scc, $E, 0"),
    ("s_orn2_saveexec_b64", "b64 -> b64", Scc::Keep, "mov.b64 $d, {%s126, %s127}; not.b64 $E, $d; or.b64 $E, $0, $E; mov.b64 {%s126, %s127}, $E; setp.ne.b64 %scc, $E, 0"),
    ("s_nand_saveexec_b64", "b64 -> b64", Scc::Keep, "mov.b64 $d, {%s126, %s127}; and.b64 $E, $0, $d; not.b64 $E, $E; mov.b64 {%s126, %s127}, $E; setp.ne.b64 %scc, $E, 0"),
    ("s_nor_saveexec_b64", "b64 -> b64", Scc::Keep, "mov.b64 $d, {%s126, %s127}; or.b64 $E, $0, $d; not.b64 $E, $E; mov.b64 {%s126, %s127}, $E; setp.ne.b64 %scc, $E, 0"),
    ("s_xnor_saveexec_b64", "b64 -> b64", Scc::Keep, "mov.b64 $d, {%s126, %s127}; xor.b64 $E, $0, $d; not.b64 $E, $E; mov.b64 {%s126, %s127}, $E; setp.ne.b64 %scc, $E, 0"),
    ("s_andn1_saveexec_b64", "b64 -> b64", Scc::Keep, "mov.b64 $d, {%s126, %s127}; not.b64 $E, $0; and.b64 $E, $E, $d; mov.b64 {%s126, %s127}, $E; setp.ne.b64 %scc, $E, 0"),
    ("s_orn1_saveexec_b64", "b64 -> b64", Scc::Keep, "mov.b64 $d, {%s126, %s127}; not.b64 $E, $0; or.b64 $E, $E, $d; mov.b64 {%s126, %s127}, $E; setp.ne.b64 %scc, $E, 0"),
    ("s_andn1_wrexec_b64", "b64 -> b64", Scc::Keep, "mov.b64 $E, {%s126, %s127}; not.b64 $d, $0; and.b64 $d, $d, $E; mov.b64 {%s126, %s127}, $d; setp.ne.b64 %scc, $d, 0"),
    ("s_andn2_wrexec_b64", "b64 -> b64", Scc::Keep, "mov.b64 $E, {%s126, %s127}; not.b64 $E, $E; and.b64 $d, $0, $E; mov.b64 {%s126, %s127}, $d; setp.ne.b64 %scc, $d, 0"),
    // GFX12 (wave32): the exec mask is exec_lo.
    ("s_and_saveexec_b32", "b32 -> b32", Scc::Keep, "mov.b32 $d, %s126; and.b32 %s126, $0, $d; setp.ne.b32 %scc, %s126, 0"),
    ("s_or_saveexec_b32", "b32 -> b32", Scc::Keep, "mov.b32 $d, %s126; or.b32 %s126, $0, $d; setp.ne.b32 %scc, %s126, 0"),
    ("s_xor_saveexec_b32", "b32 -> b32", Scc::Keep, "mov.b32 $d, %s126; xor.b32 %s126, $0, $d; setp.ne.b32 %scc, %s126, 0"),
    ("s_andn2_saveexec_b32", "b32 -> b32", Scc::Keep, "mov.b32 $d, %s126; not.b32 $e, $d; and.b32 %s126, $0, $e; setp.ne.b32 %scc, %s126, 0"),
    ("s_orn2_saveexec_b32", "b32 -> b32", Scc::Keep, "mov.b32 $d, %s126; not.b32 $e, $d; or.b32 %s126, $0, $e; setp.ne.b32 %scc, %s126, 0"),
    ("s_nand_saveexec_b32", "b32 -> b32", Scc::Keep, "mov.b32 $d, %s126; and.b32 $e, $0, $d; not.b32 %s126, $e; setp.ne.b32 %scc, %s126, 0"),
    ("s_nor_saveexec_b32", "b32 -> b32", Scc::Keep, "mov.b32 $d, %s126; or.b32 $e, $0, $d; not.b32 %s126, $e; setp.ne.b32 %scc, %s126, 0"),
    ("s_xnor_saveexec_b32", "b32 -> b32", Scc::Keep, "mov.b32 $d, %s126; xor.b32 $e, $0, $d; not.b32 %s126, $e; setp.ne.b32 %scc, %s126, 0"),
    ("s_andn1_saveexec_b32", "b32 -> b32", Scc::Keep, "mov.b32 $d, %s126; not.b32 $e, $0; and.b32 %s126, $e, $d; setp.ne.b32 %scc, %s126, 0"),
    ("s_orn1_saveexec_b32", "b32 -> b32", Scc::Keep, "mov.b32 $d, %s126; not.b32 $e, $0; or.b32 %s126, $e, $d; setp.ne.b32 %scc, %s126, 0"),
    ("s_andn1_wrexec_b32", "b32 -> b32", Scc::Keep, "not.b32 $d, $0; and.b32 $d, $d, %s126; mov.b32 %s126, $d; setp.ne.b32 %scc, $d, 0"),
    ("s_andn2_wrexec_b32", "b32 -> b32", Scc::Keep, "not.b32 $e, %s126; and.b32 $d, $0, $e; mov.b32 %s126, $d; setp.ne.b32 %scc, $d, 0"),
    ("s_add_nc_u64", "u64 u64 -> u64", Scc::Keep, "add.u64 $d, $0, $1"),
    ("s_sub_nc_u64", "u64 u64 -> u64", Scc::Keep, "sub.u64 $d, $0, $1"),
    ("s_mul_u64", "u64 u64 -> u64", Scc::Keep, "mul.lo.u64 $d, $0, $1"),
    // GFX12 scalar float.
    ("s_add_f32", "f32 f32 -> f32", Scc::Keep, "add.rn.f32 $d, $0, $1"),
    ("s_sub_f32", "f32 f32 -> f32", Scc::Keep, "sub.rn.f32 $d, $0, $1"),
    ("s_mul_f32", "f32 f32 -> f32", Scc::Keep, "mul.rn.f32 $d, $0, $1"),
    ("s_min_num_f32", "f32 f32 -> f32", Scc::Keep, "min.f32 $d, $0, $1"),
    ("s_max_num_f32", "f32 f32 -> f32", Scc::Keep, "max.f32 $d, $0, $1"),
    ("s_fmac_f32", "f32 f32 -> f32", Scc::Keep, "fma.rn.f32 $d, $0, $1, $D"),
    ("s_fmaak_f32", "f32 f32 f32 -> f32", Scc::Keep, "fma.rn.f32 $d, $0, $1, $2"),
    ("s_fmamk_f32", "f32 f32 f32 -> f32", Scc::Keep, "fma.rn.f32 $d, $0, $2, $1"),
    ("s_cvt_f32_i32", "i32 -> f32", Scc::Keep, "cvt.rn.f32.s32 $d, $0"),
    ("s_cvt_f32_u32", "u32 -> f32", Scc::Keep, "cvt.rn.f32.u32 $d, $0"),
    ("s_cvt_i32_f32", "f32 -> i32", Scc::Keep, "cvt.rzi.s32.f32 $d, $0"),
    ("s_cvt_u32_f32", "f32 -> u32", Scc::Keep, "cvt.rzi.u32.f32 $d, $0"),
    ("s_ceil_f32", "f32 -> f32", Scc::Keep, "cvt.rpi.f32.f32 $d, $0"),
    ("s_floor_f32", "f32 -> f32", Scc::Keep, "cvt.rmi.f32.f32 $d, $0"),
    ("s_trunc_f32", "f32 -> f32", Scc::Keep, "cvt.rzi.f32.f32 $d, $0"),
    ("s_rndne_f32", "f32 -> f32", Scc::Keep, "cvt.rni.f32.f32 $d, $0"),
    ("s_cmp_lt_f32", "f32 f32 ->", Scc::Keep, "setp.lt.f32 %scc, $0, $1"),
    ("s_cmp_eq_f32", "f32 f32 ->", Scc::Keep, "setp.eq.f32 %scc, $0, $1"),
    ("s_cmp_le_f32", "f32 f32 ->", Scc::Keep, "setp.le.f32 %scc, $0, $1"),
    ("s_cmp_gt_f32", "f32 f32 ->", Scc::Keep, "setp.gt.f32 %scc, $0, $1"),
    ("s_cmp_lg_f32", "f32 f32 ->", Scc::Keep, "setp.ne.f32 %scc, $0, $1"),
    ("s_cmp_ge_f32", "f32 f32 ->", Scc::Keep, "setp.ge.f32 %scc, $0, $1"),
    ("s_cmp_neq_f32", "f32 f32 ->", Scc::Keep, "setp.neu.f32 %scc, $0, $1"),
    // SOPC
    ("s_cmp_eq_i32", "i32 i32 ->", Scc::Keep, "setp.eq.s32 %scc, $0, $1"),
    ("s_cmp_lg_i32", "i32 i32 ->", Scc::Keep, "setp.ne.s32 %scc, $0, $1"),
    ("s_cmp_gt_i32", "i32 i32 ->", Scc::Keep, "setp.gt.s32 %scc, $0, $1"),
    ("s_cmp_ge_i32", "i32 i32 ->", Scc::Keep, "setp.ge.s32 %scc, $0, $1"),
    ("s_cmp_lt_i32", "i32 i32 ->", Scc::Keep, "setp.lt.s32 %scc, $0, $1"),
    ("s_cmp_le_i32", "i32 i32 ->", Scc::Keep, "setp.le.s32 %scc, $0, $1"),
    ("s_cmp_eq_u32", "u32 u32 ->", Scc::Keep, "setp.eq.u32 %scc, $0, $1"),
    ("s_cmp_lg_u32", "u32 u32 ->", Scc::Keep, "setp.ne.u32 %scc, $0, $1"),
    ("s_cmp_gt_u32", "u32 u32 ->", Scc::Keep, "setp.gt.u32 %scc, $0, $1"),
    ("s_cmp_ge_u32", "u32 u32 ->", Scc::Keep, "setp.ge.u32 %scc, $0, $1"),
    ("s_cmp_lt_u32", "u32 u32 ->", Scc::Keep, "setp.lt.u32 %scc, $0, $1"),
    ("s_cmp_le_u32", "u32 u32 ->", Scc::Keep, "setp.le.u32 %scc, $0, $1"),
    ("s_cmp_eq_u64", "u64 u64 ->", Scc::Keep, "setp.eq.u64 %scc, $0, $1"),
    ("s_cmp_lg_u64", "u64 u64 ->", Scc::Keep, "setp.ne.u64 %scc, $0, $1"),
    ("s_bitcmp0_b32", "b32 u32 ->", Scc::Keep, "and.b32 $e, $1, 31; shr.b32 $e, $0, $e; and.b32 $e, $e, 1; setp.eq.u32 %scc, $e, 0"),
    ("s_bitcmp1_b32", "b32 u32 ->", Scc::Keep, "and.b32 $e, $1, 31; shr.b32 $e, $0, $e; and.b32 $e, $e, 1; setp.ne.u32 %scc, $e, 0"),
    ("s_bitcmp0_b64", "b64 u32 ->", Scc::Keep, "and.b32 $e, $1, 63; shr.b64 $E, $0, $e; and.b64 $E, $E, 1; setp.eq.u64 %scc, $E, 0"),
    ("s_bitcmp1_b64", "b64 u32 ->", Scc::Keep, "and.b32 $e, $1, 63; shr.b64 $E, $0, $e; and.b64 $E, $E, 1; setp.ne.u64 %scc, $E, 0"),
    // SOPK: the destination is also the first operand ($D), the immediate is $k / $K.
    ("s_movk_i32", " -> b32", Scc::Keep, "mov.b32 $d, $k"),
    ("s_cmovk_i32", " -> b32", Scc::Keep, "selp.b32 $d, $k, $D, %scc"),
    ("s_cmpk_eq_i32", " ->", Scc::Keep, "setp.eq.s32 %scc, $D, $k"),
    ("s_cmpk_lg_i32", " ->", Scc::Keep, "setp.ne.s32 %scc, $D, $k"),
    ("s_cmpk_gt_i32", " ->", Scc::Keep, "setp.gt.s32 %scc, $D, $k"),
    ("s_cmpk_ge_i32", " ->", Scc::Keep, "setp.ge.s32 %scc, $D, $k"),
    ("s_cmpk_lt_i32", " ->", Scc::Keep, "setp.lt.s32 %scc, $D, $k"),
    ("s_cmpk_le_i32", " ->", Scc::Keep, "setp.le.s32 %scc, $D, $k"),
    ("s_cmpk_eq_u32", " ->", Scc::Keep, "setp.eq.u32 %scc, $D, $K"),
    ("s_cmpk_lg_u32", " ->", Scc::Keep, "setp.ne.u32 %scc, $D, $K"),
    ("s_cmpk_gt_u32", " ->", Scc::Keep, "setp.gt.u32 %scc, $D, $K"),
    ("s_cmpk_ge_u32", " ->", Scc::Keep, "setp.ge.u32 %scc, $D, $K"),
    ("s_cmpk_lt_u32", " ->", Scc::Keep, "setp.lt.u32 %scc, $D, $K"),
    ("s_cmpk_le_u32", " ->", Scc::Keep, "setp.le.u32 %scc, $D, $K"),
    ("s_addk_i32", " -> b32", Scc::Keep, "add.u32 $d, $D, $k; xor.b32 $e, $D, $d; xor.b32 $f, $d, $k; and.b32 $e, $e, $f; setp.lt.s32 %scc, $e, 0"),
    ("s_mulk_i32", " -> b32", Scc::Keep, "mul.lo.u32 $d, $D, $k"),
];

/// The offset in the code object of the address in `s[pair:pair+1]` (32 bits, and all 64), and a predicate for
/// comparing it.
fn code_offset(em: &mut Em, pair: u8) -> (String, String, String) {
    let (a, t, p) = (em.d(), em.t(), em.p());
    em.line(format!("mov.b64 {a}, {{%s{pair}, %s{}}}; sub.u64 {a}, {a}, %codebase; cvt.u32.u64 {t}, {a}", pair + 1));
    (t, p, a)
}

/// `s_swappc_b64` (call: the return address to dst, then a PTX call of the callee) and `s_setpc_b64` (a jump to a
/// known address in the function, or else its return).
fn call(em: &mut Em, i: &Inst) -> Result<()> {
    if em.dead.contains(&i.offset) {
        em.line("trap");
        return Ok(());
    }
    if let Some(&t) = em.local_calls.get(&i.offset) {
        // A subroutine of the kernel: the return address, then a jump.
        let ret = em.d();
        em.line(format!("add.u64 {ret}, %codebase, {}", i.offset + i.len));
        put_scalar(em, i.dst, &ret, Ty::B64)?;
        em.line(format!("bra.uni L{t}"));
        return Ok(());
    }
    // s_call_b64 is s_swappc_b64 to a PC-relative immediate address.
    if i.name == "s_swappc_b64" || i.name == "s_call_b64" {
        let ret = em.d();
        em.line(format!("add.u64 {ret}, %codebase, {}", i.offset + 4));
        put_scalar(em, i.dst, &ret, Ty::B64)?;
        let Some(targets) = em.calls.get(&i.offset).cloned() else { return unsupported("call target not known") };
        // The call sequence, once the callee's state is known.
        if let [t] = targets[..] {
            let _ = writeln!(em.body, "\t//@call {t}");
        } else {
            // One of several functions, by the address in the source pair; any other traps.
            let Operand::S(pair) = i.src[0] else { return unsupported("call source") };
            let (t, p, a) = code_offset(em, pair);
            let at = i.offset;
            for c in &targets {
                // A function of another code object's image runs where that image lies (`Image::displaced`).
                match em.call_deltas.get(c) {
                    Some(&d) => {
                        let full = i64::from(*c).wrapping_add(d);
                        em.line(format!("setp.eq.s64 {p}, {a}, {full}; @{p} bra.uni C{at}_{c}"));
                    }
                    None => em.line(format!("setp.eq.u32 {p}, {t}, {c}; @{p} bra.uni C{at}_{c}")),
                }
            }
            em.line("trap");
            for c in &targets {
                let _ = writeln!(em.body, "C{at}_{c}:\n\t//@call {c}\n\tbra.uni C{at}_E;");
            }
            let _ = writeln!(em.body, "C{at}_E:");
        }
        em.refresh_exec();
        return Ok(());
    }
    if let Some(&t) = em.jumps.get(&i.offset) {
        em.line(format!("bra.uni L{t}"));
    } else if !em.func && !em.indirect.is_empty() {
        // To one of the addresses it may go to; anything else traps.
        let Operand::S(pair) = i.src[0] else { return unsupported("jump source") };
        let (t, p, _) = code_offset(em, pair);
        for c in em.indirect.clone() {
            em.line(format!("setp.eq.u32 {p}, {t}, {c}; @{p} bra.uni L{c}"));
        }
        em.line("trap");
    } else if em.func {
        // To an address the code did not compute: the return.
        em.line("bra.uni ZRET");
    } else {
        em.line("trap");
    }
    Ok(())
}

fn salu(em: &mut Em, i: &Inst) -> Result<()> {
    if let Some(done) = scalar::salu(em, i) {
        return done;
    }
    if matches!(i.name, "s_swappc_b64" | "s_setpc_b64" | "s_call_b64") {
        return call(em, i);
    }
    if i.name == "s_set_gpr_idx_on" {
        // M0[7:0] is the index, M0[15:12] the operands it applies to; the mode field is the raw ssrc1 field.
        let Operand::S(mode) = i.src[1] else { return unsupported("gpr index mode") };
        let n = src32(em, i.src[0], 0, Ty::B32)?;
        em.line(format!("and.b32 %s{M0}, {n}, 0xFF; or.b32 %s{M0}, %s{M0}, {}", (mode as u32 & 15) << 12));
        em.gpr_idx = Some(mode & 15);
        return Ok(());
    }
    if i.name == "s_setvskip" {
        // VSKIP = bit src1[4:0] of src0: while set, vector instructions are skipped.
        em.vskip = match (i.src[0], i.src[1]) {
            (Operand::Int(0), _) => None,
            (a, b) => {
                let (x, n, p) = (src32(em, a, 0, Ty::B32)?, src32(em, b, 0, Ty::B32)?, em.p());
                let t = em.t();
                em.line(format!(
                    "and.b32 {t}, {n}, 31; shr.u32 {t}, {x}, {t}; and.b32 {t}, {t}, 1; setp.ne.u32 {p}, {t}, 0"
                ));
                Some(p)
            }
        };
        em.refresh_exec();
        return Ok(());
    }
    if i.name == "s_getreg_b32" {
        let (id, off, bits, _) = hwreg(i.imm);
        let v = em.t();
        match id {
            4 | 20 => hw_id(em, id, &v),
            2 => status(em, &v),
            1 => em.line(format!("mov.b32 {v}, {:#x}", em.mode)),
            // Others (TRAPSTS without writes, GPR_ALLOC, LDS_ALLOC, IB_STS, the performance snapshots...): zero.
            _ => em.line(format!("mov.b32 {v}, 0")),
        }
        let d = em.t();
        em.line(format!("bfe.u32 {d}, {v}, {off}, {bits}"));
        return put_scalar(em, i.dst, &d, Ty::B32);
    }
    if i.name == "s_getpc_b64" {
        // The address of the next instruction, in the code object's copy in device memory.
        let pc = em.d();
        em.line(format!("add.u64 {pc}, %codebase, {}", i.offset + 4));
        return put_scalar(em, i.dst, &pc, Ty::B64);
    }
    let Some(&(_, sig, scc, tmpl)) = SALU.iter().chain(scalar::SALU).find(|r| r.0 == i.name) else {
        return unsupported("scalar instruction");
    };
    let (tys, dst) = signature(sig);
    let srcs = tys.iter().zip(i.src).map(|(&t, o)| src(em, o, 0, t)).collect::<Result<Vec<_>>>()?;
    let width = dst.unwrap_or(Ty::B32);
    let d = em.temp(width.wide());
    let cur = if tmpl.contains("$D") { Some(src(em, i.dst, 0, width)?) } else { None };
    let text = fill(em, tmpl, &Fill { srcs: &srcs, d: &d, cur: cur.as_deref(), imm: i.imm, lt: ("", "") });
    em.line(text);
    if scc == Scc::NonZero {
        em.line(format!("setp.ne.{} %scc, {d}, 0", if width.wide() { "b64" } else { "b32" }));
    }
    if let Some(t) = dst {
        put_scalar(em, i.dst, &d, t)?;
    }
    Ok(())
}

/// HW_ID (4) or gfx950's XCC_ID (20) into `v`, from the SM a warp runs on, as HIP's `__smid` composes them back
/// (amd_device_functions.h: XCC_ID[3:0], HW_ID's SE_ID[14:13] and CU_ID[11:8]): the SM's XCC is its number modulo
/// the profile's 8 XCCs (AMD spreads workgroups over XCCs by turns), and of the rest, 16 compute units to a shader
/// engine. The wave's slot is %warpid (WAVE_ID[3:0], SIMD_ID[5:4]); the queue, pipe, VMID and thread-group fields,
/// which the runtime and its scheduling decide, read 0.
fn hw_id(em: &mut Em, id: u32, v: &str) {
    const XCCS: u32 = 8;
    let (t, u) = (em.t(), em.t());
    em.line(format!("mov.u32 {t}, %smid"));
    if id == 20 {
        em.line(format!("rem.u32 {v}, {t}, {XCCS}"));
        return;
    }
    em.line(format!("div.u32 {t}, {t}, {XCCS}; mov.u32 {v}, %warpid; and.b32 {v}, {v}, 0x3F"));
    em.line(format!("bfi.b32 {v}, {t}, {v}, 8, 4; shr.u32 {u}, {t}, 4; bfi.b32 {v}, {u}, {v}, 13, 2"));
}

/// STATUS (2) into `v`: SCC [0], TRAP_EN [6] (ROCm's runtime installs a trap handler for every queue), EXECZ [9],
/// VCCZ [10], IN_TG [11] (the workgroup has more than one wave), VALID [16]; the priorities, trace, debug and
/// export bits a compute wave outside a trap handler has clear read 0.
fn status(em: &mut Em, v: &str) {
    let (t, p) = (em.t(), em.p());
    em.line(format!("selp.b32 {v}, 0x10041, 0x10040, %scc"));
    for (bit, base) in [(9, EXEC), (10, VCC)] {
        let (lo, hi) = (base as usize, base as usize + 1);
        em.line(format!("or.b32 {t}, %s{lo}, %s{hi}; setp.eq.u32 {p}, {t}, 0; @{p} or.b32 {v}, {v}, {}", 1 << bit));
    }
    em.line(format!("setp.gt.u32 {p}, %bsize, {}; @{p} or.b32 {v}, {v}, 0x800", 32 * em.halves));
}

/// An LDS barrier arrive of 1 at the LDS byte address `at` where `exec` (`memory::arrive`).
pub(crate) fn lds_arrive(em: &mut Em, label: &str, exec: &str, at: &str) {
    memory::arrive(em, label, exec, at);
}

/// `s_trap 3`, `llvm.debugtrap`: with no debugger attached ROCm's trap handler returns at once and the wave goes
/// on (LLVM AMDGPUUsage, "AMDGPU Trap Handler for AMDHSA OS": "If debugger not enabled then behaves as a
/// no-operation"). Every other trap ID (2, `llvm.trap`, the rest reserved) halts the wave and puts its queue in the
/// error state: the dispatch aborts.
pub(crate) fn debugtrap(i: &Inst) -> bool {
    i.name == "s_trap" && i.imm & 0xFF == 3
}

fn sopp(em: &mut Em, i: &Inst) -> Result<()> {
    if let Some(done) = scalar::sopp(em, i) {
        return done;
    }
    let target = i.target();
    match i.name {
        "s_nop" | "s_waitcnt" | "s_setprio" | "s_sleep" | "s_icache_inv" | "s_incperflevel" | "s_decperflevel"
        | "s_ttracedata" | "s_sendmsg" | "s_wakeup" => {}
        // The saved and ordered-pixel-shader forms only differ in what they signal to a context-switch trap
        // handler or the pixel shader export ordering, neither of which a compute dispatch has.
        "s_endpgm" | "s_endpgm_saved" | "s_endpgm_ordered_ps_done" => em.end_program(),
        "s_set_gpr_idx_off" => {
            em.line(format!("and.b32 %s{M0}, %s{M0}, 0xFFFF0FFF"));
            em.gpr_idx = None;
        }
        "s_barrier" => em.line("bar.sync 0"),
        "s_trap" if debugtrap(i) => {}
        // An undecodable instruction (`crate::illegal`): an illegal instruction exception.
        "v_illegal" => em.line("trap"),
        "s_trap" => {
            // Report where the wave trapped (lane 0), with its scalar registers, then abort as AMD's trap handler
            // would.
            em.uses_trap_print = true;
            let (p, fa, va) = (em.p(), em.d(), em.d());
            let skip = format!("T{}", i.offset);
            em.line(format!("setp.ne.u32 {p}, %lane, 0; @{p} bra {skip}"));
            let t = em.t();
            em.line(format!(
                "mov.u32 {t}, %ctaid.x; st.local.u32 [trapbuf+0], {}; st.local.u32 [trapbuf+4], {t}",
                i.offset
            ));
            em.line("st.local.u32 [trapbuf+8], %wave");
            for k in 0..crate::TRAP_SGPRS {
                em.line(format!("st.local.u32 [trapbuf+{}], %s{k}", 12 + 4 * k));
            }
            em.print("trapfmt", "trapbuf", &fa, &va);
            let _ = writeln!(em.body, "{skip}:");
            em.line("trap");
        }
        "s_branch" => em.line(format!("bra.uni L{target}")),
        "s_cbranch_scc0" => em.line(format!("@!%scc bra.uni L{target}")),
        "s_cbranch_scc1" => em.line(format!("@%scc bra.uni L{target}")),
        "s_cbranch_vccz" | "s_cbranch_vccnz" | "s_cbranch_execz" | "s_cbranch_execnz" => {
            let (_, p) = mask_zero(em, if i.name.contains("vcc") { VCC } else { EXEC });
            let not = if i.name.ends_with("nz") { "!" } else { "" };
            em.line(format!("@{not}{p} bra.uni L{target}"));
        }
        _ => return unsupported("program control instruction"),
    }
    Ok(())
}

/// The address of a scalar memory access: base (a pair, or a buffer resource's base address) plus the offsets.
pub(crate) fn smem_address(em: &mut Em, i: &Inst) -> Result<String> {
    let Operand::S(base) = i.src[0] else { return unsupported("scalar memory base") };
    let a = em.d();
    em.line(format!("mov.b64 {a}, {{%s{base}, %s{}}}", base + 1));
    if i.name.starts_with("s_buffer") {
        // Buffer resource: base address in bits 0-47.
        em.line(format!("and.b64 {a}, {a}, 0xFFFFFFFFFFFF"));
    }
    if i.imm != 0 {
        em.line(format!("add.s64 {a}, {a}, {}", i.imm));
    }
    if let Operand::S(off) = i.src[1] {
        let t = em.d();
        em.line(format!("cvt.u64.u32 {t}, %s{off}; add.s64 {a}, {a}, {t}"));
    }
    Ok(a)
}

/// `-v`, of 64 bits if `wide`, else 32.
fn negated(em: &mut Em, v: &str, wide: bool) -> String {
    let t = em.temp(wide);
    em.line(format!("neg.s{} {t}, {v}", if wide { 64 } else { 32 }));
    t
}

/// The PTX operation and type of the integer atomic `op` (`add`, `smin`, `cmpswap`, ...) on 32 or (`wide`) 64 bits,
/// whether it negates the operand, and whether it compares and swaps; None for others.
fn integer_atomic(op: &str, wide: bool) -> Option<(String, bool, bool)> {
    let (ptx, ty, neg, cas) = match op {
        "swap" => ("exch", "b", false, false),
        "cmpswap" => ("cas", "b", false, true),
        "add" => ("add", "u", false, false),
        "sub" => ("add", "u", true, false),
        "smin" => ("min", "s", false, false),
        "umin" => ("min", "u", false, false),
        "smax" => ("max", "s", false, false),
        "umax" => ("max", "u", false, false),
        "and" => ("and", "b", false, false),
        "or" => ("or", "b", false, false),
        "xor" => ("xor", "b", false, false),
        "inc" | "dec" if !wide => (op, "u", false, false),
        _ => return None,
    };
    Some((format!("{ptx}.{ty}{}", if wide { 64 } else { 32 }), neg, cas))
}

/// A scalar atomic (`s_atomic_*`, `s_buffer_atomic_*`): the wave's one access, made by the warp's first thread,
/// whose result (the old value, with glc) every thread then has.
fn scalar_atomic(em: &mut Em, i: &Inst, op: &str) -> Result<()> {
    let (op, wide) = match op.strip_suffix("_x2") {
        Some(o) => (o, true),
        None => (op, false),
    };
    let Some((ptx, neg, cas)) = integer_atomic(op, wide) else { return unsupported("scalar memory instruction") };
    let Operand::S(data) = i.dst else { return unsupported("scalar atomic data") };
    let a = smem_address(em, i)?;
    let ty = if wide { Ty::B64 } else { Ty::B32 };
    let mut v = src(em, Operand::S(data), 0, ty)?;
    if neg {
        v = negated(em, &v, wide);
    }
    let (r, first, lane) = (em.temp(wide), em.p(), em.t());
    em.line(format!("mov.u32 {lane}, %laneid; setp.eq.u32 {first}, {lane}, 0"));
    if cas {
        let cmp = src(em, Operand::S(data + if wide { 2 } else { 1 }), 0, ty)?;
        em.line(format!("@{first} atom.{ptx} {r}, [{a}], {cmp}, {v}"));
    } else {
        em.line(format!("@{first} atom.{ptx} {r}, [{a}], {v}"));
    }
    if i.mods.cache & 1 == 1 {
        if wide {
            let (lo, hi) = (em.t(), em.t());
            em.line(format!("mov.b64 {{{lo}, {hi}}}, {r}"));
            em.line(format!(
                "shfl.sync.idx.b32 %s{data}, {lo}, 0, 31, -1; shfl.sync.idx.b32 %s{}, {hi}, 0, 31, -1",
                data + 1
            ));
        } else {
            em.line(format!("shfl.sync.idx.b32 %s{data}, {r}, 0, 31, -1"));
        }
    }
    Ok(())
}

fn smem(em: &mut Em, i: &Inst) -> Result<()> {
    if let Some(done) = scalar::smem(em, i) {
        return done;
    }
    if let Some(op) = i.name.strip_prefix("s_atomic_").or_else(|| i.name.strip_prefix("s_buffer_atomic_")) {
        return scalar_atomic(em, i, op);
    }
    let n = match i.name {
        "s_load_dword" | "s_buffer_load_dword" => 1,
        "s_load_dwordx2" | "s_buffer_load_dwordx2" => 2,
        "s_load_dwordx4" | "s_buffer_load_dwordx4" => 4,
        "s_load_dwordx8" | "s_buffer_load_dwordx8" => 8,
        "s_load_dwordx16" | "s_buffer_load_dwordx16" => 16,
        "s_load_b96" | "s_buffer_load_b96" => 3,
        "s_store_dword" | "s_buffer_store_dword" => 1,
        "s_store_dwordx2" | "s_buffer_store_dwordx2" => 2,
        "s_store_dwordx4" | "s_buffer_store_dwordx4" => 4,
        "s_dcache_inv" | "s_dcache_wb" | "s_dcache_inv_vol" | "s_dcache_wb_vol" => return Ok(()),
        // s_memtime counts at the 1 GHz AMD's runtime reports (SM clocks scaled by the module's factor, fine-grained
        // where %globaltimer may tick only every microsecond), s_memrealtime a constant 100 MHz clock (%globaltimer
        // counts ns).
        "s_memtime" | "s_memrealtime" => {
            let d = em.d();
            if i.name == "s_memtime" {
                let (k, lo) = (em.d(), em.d());
                em.uses_clock = true;
                em.line(format!("ld.const.u64 {k}, [{}]; mov.u64 {d}, %clock64", crate::CLOCK_SCALE));
                em.line(format!("mul.lo.u64 {lo}, {d}, {k}; mul.hi.u64 {d}, {d}, {k}"));
                em.line(format!("shr.b64 {lo}, {lo}, 32; shl.b64 {d}, {d}, 32; or.b64 {d}, {d}, {lo}"));
            } else {
                em.line(format!("mov.u64 {d}, %globaltimer; div.u64 {d}, {d}, 10"));
            }
            return put_scalar(em, i.dst, &d, Ty::B64);
        }
        _ => return unsupported("scalar memory instruction"),
    };
    let Operand::S(dst) = i.dst else { return unsupported("scalar memory data") };
    let a = smem_address(em, i)?;
    // A store is the wave's, whatever exec: every thread stores the same scalar value to the same address.
    let store = i.name.contains("store");
    for k in 0..n {
        if store {
            em.line(format!("st.b32 [{a}+{}], %s{}", 4 * k, dst as usize + k));
        } else {
            em.line(format!("ld.b32 %s{}, [{a}+{}]", dst as usize + k, 4 * k));
        }
    }
    Ok(())
}

// Vector ALU.

/// The template of a `VALU` entry `trans.rs` writes.
const TRANS: &str = "trans";

/// The template of a `VALU` entry `minmax.rs` writes.
const MINMAX: &str = "minmax";

/// The PTX template of the `VALU` entry `name` whose template is `tmpl`.
fn template(em: &mut Em, name: &str, tmpl: &'static str) -> std::borrow::Cow<'static, str> {
    if tmpl == MINMAX {
        // GFX12 has no MODE.IEEE (its min / max are other instructions' aliases).
        let ieee = if em.family == zlocm_isa::Family::Gfx9 { scalar::mode_is(em, 0x200, 0x200) } else { "0".into() };
        return minmax::template(name, &ieee).expect("a minimum or maximum").into();
    }
    if tmpl != TRANS {
        return tmpl.into();
    }
    match name.strip_prefix("v_div_fixup_") {
        // The f16 one keeps the high half.
        Some("f16") => (trans::div_fixup("f16") + "; and.b32 $e, $D, 0xFFFF0000; or.b32 $d, $d, $e").into(),
        Some(ty) => trans::div_fixup(ty).into(),
        None => trans::template(name).expect("a transcendental").into(),
    }
}

#[rustfmt::skip]
const VALU: &[(&str, &str, &str)] = &[
    // VOP1
    ("v_mov_b32", "b32 -> b32", "mov.b32 $d, $0"),
    ("v_mov_b64", "b64 -> b64", "mov.b64 $d, $0"),
    ("v_not_b32", "b32 -> b32", "not.b32 $d, $0"),
    ("v_bfrev_b32", "b32 -> b32", "brev.b32 $d, $0"),
    ("v_ffbh_u32", "b32 -> b32", "bfind.shiftamt.u32 $d, $0"),
    ("v_ffbl_b32", "b32 -> b32", "brev.b32 $e, $0; bfind.shiftamt.u32 $d, $e"),
    ("v_ffbh_i32", "i32 -> b32", "bfind.shiftamt.s32 $d, $0"),
    ("v_cvt_f32_i32", "i32 -> f32", "cvt.rn.f32.s32 $d, $0"),
    ("v_cvt_f32_u32", "u32 -> f32", "cvt.rn.f32.u32 $d, $0"),
    ("v_cvt_i32_f32", "f32 -> i32", "cvt.rzi.s32.f32 $d, $0"),
    ("v_cvt_u32_f32", "f32 -> u32", "cvt.rzi.u32.f32 $d, $0"),
    ("v_cvt_rpi_i32_f32", "f32 -> i32", "add.f32 $e, $0, 0f3F000000; cvt.rmi.s32.f32 $d, $e"),
    ("v_cvt_flr_i32_f32", "f32 -> i32", "cvt.rmi.s32.f32 $d, $0"),
    ("v_cvt_f16_f32", "f32 -> b32", "{ .reg .b16 %h; cvt.rn.f16.f32 %h, $0; cvt.u32.u16 $d, %h; }"),
    ("v_cvt_f32_f16", "f16 -> f32", "{ .reg .b16 %l, %h; mov.b32 {%l, %h}, $0; cvt.f32.f16 $d, %l; }"),
    ("v_cvt_f32_ubyte0", "u32 -> f32", "bfe.u32 $e, $0, 0, 8; cvt.rn.f32.u32 $d, $e"),
    ("v_cvt_f32_ubyte1", "u32 -> f32", "bfe.u32 $e, $0, 8, 8; cvt.rn.f32.u32 $d, $e"),
    ("v_cvt_f32_ubyte2", "u32 -> f32", "bfe.u32 $e, $0, 16, 8; cvt.rn.f32.u32 $d, $e"),
    ("v_cvt_f32_ubyte3", "u32 -> f32", "bfe.u32 $e, $0, 24, 8; cvt.rn.f32.u32 $d, $e"),
    ("v_cvt_f32_f64", "f64 -> f32", "cvt.rn.f32.f64 $d, $0"),
    ("v_cvt_f64_f32", "f32 -> f64", "cvt.f64.f32 $d, $0"),
    ("v_cvt_f64_i32", "i32 -> f64", "cvt.rn.f64.s32 $d, $0"),
    ("v_cvt_f64_u32", "u32 -> f64", "cvt.rn.f64.u32 $d, $0"),
    ("v_cvt_i32_f64", "f64 -> i32", "cvt.rzi.s32.f64 $d, $0"),
    ("v_cvt_u32_f64", "f64 -> u32", "cvt.rzi.u32.f64 $d, $0"),
    ("v_rcp_f32", "f32 -> f32", TRANS),
    ("v_rcp_iflag_f32", "f32 -> f32", TRANS),
    ("v_rsq_f32", "f32 -> f32", TRANS),
    ("v_sqrt_f32", "f32 -> f32", TRANS),
    ("v_exp_f32", "f32 -> f32", TRANS),
    ("v_log_f32", "f32 -> f32", TRANS),
    ("v_sin_f32", "f32 -> f32", TRANS),
    ("v_cos_f32", "f32 -> f32", TRANS),
    ("v_floor_f32", "f32 -> f32", "cvt.rmi.f32.f32 $d, $0"),
    ("v_ceil_f32", "f32 -> f32", "cvt.rpi.f32.f32 $d, $0"),
    ("v_trunc_f32", "f32 -> f32", "cvt.rzi.f32.f32 $d, $0"),
    ("v_rndne_f32", "f32 -> f32", "cvt.rni.f32.f32 $d, $0"),
    ("v_fract_f32", "f32 -> f32", "cvt.rmi.f32.f32 $e, $0; sub.f32 $d, $0, $e; min.f32 $d, $d, 0f3F7FFFFF"),
    ("v_rcp_f64", "f64 -> f64", TRANS),
    ("v_rsq_f64", "f64 -> f64", TRANS),
    ("v_sqrt_f64", "f64 -> f64", TRANS),
    ("v_floor_f64", "f64 -> f64", "cvt.rmi.f64.f64 $d, $0"),
    ("v_ceil_f64", "f64 -> f64", "cvt.rpi.f64.f64 $d, $0"),
    ("v_trunc_f64", "f64 -> f64", "cvt.rzi.f64.f64 $d, $0"),
    ("v_rndne_f64", "f64 -> f64", "cvt.rni.f64.f64 $d, $0"),
    ("v_fract_f64", "f64 -> f64", "cvt.rmi.f64.f64 $E, $0; sub.f64 $d, $0, $E; min.f64 $d, $d, 0d3FEFFFFFFFFFFFFF"),
    // VOP2
    ("v_add_f32", "f32 f32 -> f32", "add.rn.f32 $d, $0, $1"),
    ("v_sub_f32", "f32 f32 -> f32", "sub.rn.f32 $d, $0, $1"),
    ("v_subrev_f32", "f32 f32 -> f32", "sub.rn.f32 $d, $1, $0"),
    ("v_mul_f32", "f32 f32 -> f32", "mul.rn.f32 $d, $0, $1"),
    ("v_mul_legacy_f32", "f32 f32 -> f32", "mul.rn.f32 $d, $0, $1; setp.eq.f32 $p, $0, 0f00000000; @$p mov.b32 $d, 0; setp.eq.f32 $p, $1, 0f00000000; @$p mov.b32 $d, 0"),
    ("v_min_f32", "f32 f32 -> f32", MINMAX),
    ("v_max_f32", "f32 f32 -> f32", MINMAX),
    ("v_min_i32", "i32 i32 -> i32", "min.s32 $d, $0, $1"),
    ("v_max_i32", "i32 i32 -> i32", "max.s32 $d, $0, $1"),
    ("v_min_u32", "u32 u32 -> u32", "min.u32 $d, $0, $1"),
    ("v_max_u32", "u32 u32 -> u32", "max.u32 $d, $0, $1"),
    ("v_lshrrev_b32", "u32 b32 -> b32", "and.b32 $e, $0, 31; shr.b32 $d, $1, $e"),
    ("v_ashrrev_i32", "u32 i32 -> i32", "and.b32 $e, $0, 31; shr.s32 $d, $1, $e"),
    ("v_lshlrev_b32", "u32 b32 -> b32", "and.b32 $e, $0, 31; shl.b32 $d, $1, $e"),
    ("v_and_b32", "b32 b32 -> b32", "and.b32 $d, $0, $1"),
    ("v_or_b32", "b32 b32 -> b32", "or.b32 $d, $0, $1"),
    ("v_xor_b32", "b32 b32 -> b32", "xor.b32 $d, $0, $1"),
    ("v_xnor_b32", "b32 b32 -> b32", "xor.b32 $d, $0, $1; not.b32 $d, $d"),
    ("v_add_u32", "u32 u32 -> u32", "add.u32 $d, $0, $1"),
    ("v_sub_u32", "u32 u32 -> u32", "sub.u32 $d, $0, $1"),
    ("v_subrev_u32", "u32 u32 -> u32", "sub.u32 $d, $1, $0"),
    ("v_add_i32", "i32 i32 -> i32", "add.s32 $d, $0, $1"),
    ("v_sub_i32", "i32 i32 -> i32", "sub.s32 $d, $0, $1"),
    ("v_mul_i32_i24", "i32 i32 -> i32", "bfe.s32 $e, $0, 0, 24; bfe.s32 $f, $1, 0, 24; mul.lo.s32 $d, $e, $f"),
    ("v_mul_hi_i32_i24", "i32 i32 -> i32", "bfe.s32 $e, $0, 0, 24; bfe.s32 $f, $1, 0, 24; mul.hi.s32 $d, $e, $f"),
    ("v_mul_u32_u24", "u32 u32 -> u32", "and.b32 $e, $0, 0xFFFFFF; and.b32 $f, $1, 0xFFFFFF; mul.lo.u32 $d, $e, $f"),
    ("v_mul_hi_u32_u24", "u32 u32 -> u32", "and.b32 $e, $0, 0xFFFFFF; and.b32 $f, $1, 0xFFFFFF; mul.hi.u32 $d, $e, $f"),
    ("v_fmac_f32", "f32 f32 -> f32", "fma.rn.f32 $d, $0, $1, $D"),
    ("v_mac_f32", "f32 f32 -> f32", "mul.rn.f32 $d, $0, $1; add.rn.f32 $d, $d, $D"),
    ("v_fmac_f64", "f64 f64 -> f64", "fma.rn.f64 $d, $0, $1, $D"),
    ("v_fmamk_f32", "f32 f32 f32 -> f32", "fma.rn.f32 $d, $0, $2, $1"),
    ("v_fmaak_f32", "f32 f32 f32 -> f32", "fma.rn.f32 $d, $0, $1, $2"),
    ("v_fmamk_f64", "f64 f64 f64 -> f64", "fma.rn.f64 $d, $0, $2, $1"),
    ("v_fmaak_f64", "f64 f64 f64 -> f64", "fma.rn.f64 $d, $0, $1, $2"),
    ("v_madmk_f32", "f32 f32 f32 -> f32", "mul.rn.f32 $d, $0, $2; add.rn.f32 $d, $d, $1"),
    ("v_madak_f32", "f32 f32 f32 -> f32", "mul.rn.f32 $d, $0, $1; add.rn.f32 $d, $d, $2"),
    // ldexp in three exact power-of-two steps, each within the normal range.
    ("v_ldexp_f32", "f32 i32 -> f32", "min.s32 $e, $1, 378; max.s32 $e, $e, -378; div.s32 $f, $e, 3; sub.s32 $e, $e, $f; sub.s32 $e, $e, $f; add.s32 $f, $f, 127; shl.b32 $f, $f, 23; mul.rn.f32 $d, $0, $f; mul.rn.f32 $d, $d, $f; add.s32 $e, $e, 127; shl.b32 $e, $e, 23; mul.rn.f32 $d, $d, $e"),
    ("v_frexp_mant_f32", "f32 -> f32", "mov.b32 $e, $0; and.b32 $f, $e, 0x7F800000; setp.eq.u32 $p, $f, 0; @$p mul.rn.f32 $e, $e, 0f4F800000; and.b32 $f, $e, 0x807FFFFF; or.b32 $d, $f, 0x3F000000; and.b32 $f, $e, 0x7FFFFFFF; setp.eq.u32 $p, $f, 0; @$p mov.b32 $d, $0; setp.ge.u32 $p, $f, 0x7F800000; @$p mov.b32 $d, $0"),
    ("v_frexp_exp_i32_f32", "f32 -> i32", "mov.b32 $e, $0; mov.b32 $d, 0; and.b32 $f, $e, 0x7F800000; setp.eq.u32 $p, $f, 0; @$p mul.rn.f32 $e, $e, 0f4F800000; @$p mov.b32 $d, -32; bfe.u32 $f, $e, 23, 8; add.s32 $d, $d, $f; sub.s32 $d, $d, 126; and.b32 $f, $e, 0x7FFFFFFF; setp.eq.u32 $p, $f, 0; @$p mov.b32 $d, 0; setp.ge.u32 $p, $f, 0x7F800000; @$p mov.b32 $d, 0"),
    ("v_frexp_mant_f64", "f64 -> f64", "mov.b64 $E, $0; and.b64 $F, $E, 0x7FF0000000000000; setp.eq.u64 $p, $F, 0; @$p mul.rn.f64 $E, $E, 0d43F0000000000000; and.b64 $F, $E, 0x800FFFFFFFFFFFFF; or.b64 $d, $F, 0x3FE0000000000000; and.b64 $F, $E, 0x7FFFFFFFFFFFFFFF; setp.eq.u64 $p, $F, 0; @$p mov.b64 $d, $0; setp.ge.u64 $p, $F, 0x7FF0000000000000; @$p mov.b64 $d, $0"),
    ("v_frexp_exp_i32_f64", "f64 -> i32", "mov.b64 $E, $0; mov.b32 $d, 0; and.b64 $F, $E, 0x7FF0000000000000; setp.eq.u64 $p, $F, 0; @$p mul.rn.f64 $E, $E, 0d43F0000000000000; @$p mov.b32 $d, -64; shr.u64 $F, $E, 52; cvt.u32.u64 $e, $F; and.b32 $e, $e, 0x7FF; add.s32 $d, $d, $e; sub.s32 $d, $d, 1022; and.b64 $F, $E, 0x7FFFFFFFFFFFFFFF; setp.eq.u64 $p, $F, 0; @$p mov.b32 $d, 0; setp.ge.u64 $p, $F, 0x7FF0000000000000; @$p mov.b32 $d, 0"),
    // VOP3
    ("v_fma_f32", "f32 f32 f32 -> f32", "fma.rn.f32 $d, $0, $1, $2"),
    ("v_mad_f32", "f32 f32 f32 -> f32", "mul.rn.f32 $d, $0, $1; add.rn.f32 $d, $d, $2"),
    ("v_fma_f64", "f64 f64 f64 -> f64", "fma.rn.f64 $d, $0, $1, $2"),
    ("v_add_f64", "f64 f64 -> f64", "add.rn.f64 $d, $0, $1"),
    ("v_mul_f64", "f64 f64 -> f64", "mul.rn.f64 $d, $0, $1"),
    ("v_min_f64", "f64 f64 -> f64", MINMAX),
    ("v_max_f64", "f64 f64 -> f64", MINMAX),
    ("v_mul_lo_u32", "u32 u32 -> u32", "mul.lo.u32 $d, $0, $1"),
    ("v_mul_hi_u32", "u32 u32 -> u32", "mul.hi.u32 $d, $0, $1"),
    ("v_mul_hi_i32", "i32 i32 -> i32", "mul.hi.s32 $d, $0, $1"),
    ("v_bfe_u32", "u32 u32 u32 -> u32", "and.b32 $e, $1, 31; and.b32 $f, $2, 31; bfe.u32 $d, $0, $e, $f"),
    ("v_bfe_i32", "i32 u32 u32 -> i32", "and.b32 $e, $1, 31; and.b32 $f, $2, 31; bfe.s32 $d, $0, $e, $f"),
    ("v_bfi_b32", "b32 b32 b32 -> b32", "and.b32 $d, $0, $1; not.b32 $e, $0; and.b32 $e, $e, $2; or.b32 $d, $d, $e"),
    ("v_bfm_b32", "u32 u32 -> b32", "and.b32 $e, $0, 31; shl.b32 $d, 1, $e; sub.u32 $d, $d, 1; and.b32 $e, $1, 31; shl.b32 $d, $d, $e"),
    ("v_alignbit_b32", "b32 b32 u32 -> b32", "shf.r.wrap.b32 $d, $1, $0, $2"),
    ("v_alignbyte_b32", "b32 b32 u32 -> b32", "and.b32 $e, $2, 3; shl.b32 $e, $e, 3; shf.r.wrap.b32 $d, $1, $0, $e"),
    ("v_min3_f32", "f32 f32 f32 -> f32", MINMAX),
    ("v_max3_f32", "f32 f32 f32 -> f32", MINMAX),
    ("v_min3_i32", "i32 i32 i32 -> i32", "min.s32 $d, $0, $1; min.s32 $d, $d, $2"),
    ("v_max3_i32", "i32 i32 i32 -> i32", "max.s32 $d, $0, $1; max.s32 $d, $d, $2"),
    ("v_min3_u32", "u32 u32 u32 -> u32", "min.u32 $d, $0, $1; min.u32 $d, $d, $2"),
    ("v_max3_u32", "u32 u32 u32 -> u32", "max.u32 $d, $0, $1; max.u32 $d, $d, $2"),
    ("v_med3_f32", "f32 f32 f32 -> f32", MINMAX),
    ("v_med3_i32", "i32 i32 i32 -> i32", "min.s32 $d, $0, $1; max.s32 $e, $0, $1; min.s32 $e, $e, $2; max.s32 $d, $d, $e"),
    ("v_med3_u32", "u32 u32 u32 -> u32", "min.u32 $d, $0, $1; max.u32 $e, $0, $1; min.u32 $e, $e, $2; max.u32 $d, $d, $e"),
    ("v_lshl_add_u32", "b32 u32 u32 -> u32", "and.b32 $e, $1, 31; shl.b32 $d, $0, $e; add.u32 $d, $d, $2"),
    ("v_add_lshl_u32", "u32 u32 u32 -> u32", "add.u32 $d, $0, $1; and.b32 $e, $2, 31; shl.b32 $d, $d, $e"),
    ("v_add3_u32", "u32 u32 u32 -> u32", "add.u32 $d, $0, $1; add.u32 $d, $d, $2"),
    ("v_lshl_or_b32", "b32 u32 b32 -> b32", "and.b32 $e, $1, 31; shl.b32 $d, $0, $e; or.b32 $d, $d, $2"),
    ("v_and_or_b32", "b32 b32 b32 -> b32", "and.b32 $d, $0, $1; or.b32 $d, $d, $2"),
    ("v_or3_b32", "b32 b32 b32 -> b32", "or.b32 $d, $0, $1; or.b32 $d, $d, $2"),
    ("v_xad_u32", "b32 b32 u32 -> u32", "xor.b32 $d, $0, $1; add.u32 $d, $d, $2"),
    ("v_mad_u32_u24", "u32 u32 u32 -> u32", "and.b32 $e, $0, 0xFFFFFF; and.b32 $f, $1, 0xFFFFFF; mad.lo.u32 $d, $e, $f, $2"),
    // The element op of v_pk_mad_u16 / v_pk_mad_i16 (the scalar ones are valu_more.rs's).
    ("v_mad_u16", "u32 u32 u32 -> u32", "mad.lo.u32 $d, $0, $1, $2; and.b32 $d, $d, 0xFFFF"),
    ("v_mad_i32_i24", "i32 i32 i32 -> i32", "bfe.s32 $e, $0, 0, 24; bfe.s32 $f, $1, 0, 24; mad.lo.s32 $d, $e, $f, $2"),
    ("v_bcnt_u32_b32", "b32 u32 -> u32", "popc.b32 $d, $0; add.u32 $d, $d, $1"),
    ("v_mbcnt_lo_u32_b32", "b32 u32 -> u32", "and.b32 $e, $0, $L; popc.b32 $d, $e; add.u32 $d, $d, $1"),
    ("v_mbcnt_hi_u32_b32", "b32 u32 -> u32", "and.b32 $e, $0, $H; popc.b32 $d, $e; add.u32 $d, $d, $1"),
    ("v_cvt_pkrtz_f16_f32", "f32 f32 -> b32", "{ .reg .b16 %l, %h; cvt.rz.f16.f32 %l, $0; cvt.rz.f16.f32 %h, $1; mov.b32 $d, {%l, %h}; }"),
    ("v_lshlrev_b64", "u32 b64 -> b64", "and.b32 $e, $0, 63; shl.b64 $d, $1, $e"),
    ("v_lshrrev_b64", "u32 b64 -> b64", "and.b32 $e, $0, 63; shr.b64 $d, $1, $e"),
    ("v_ashrrev_i64", "u32 i64 -> i64", "and.b32 $e, $0, 63; shr.s64 $d, $1, $e"),
    ("v_lshl_add_u64", "b64 u32 u64 -> u64", "and.b32 $e, $1, 63; shl.b64 $d, $0, $e; add.u64 $d, $d, $2"),
    // GFX12
    ("v_add_nc_u64", "u64 u64 -> u64", "add.u64 $d, $0, $1"),
    ("v_sub_nc_u64", "u64 u64 -> u64", "sub.u64 $d, $0, $1"),
    ("v_mul_u64", "u64 u64 -> u64", "mul.lo.u64 $d, $0, $1"),
    ("v_mad_u32", "u32 u32 u32 -> u32", "mad.lo.u32 $d, $0, $1, $2"),
    ("v_ldexp_f64", "f64 i32 -> f64", "min.s32 $e, $1, 2200; max.s32 $e, $e, -2200; shr.s32 $f, $e, 1; sub.s32 $e, $e, $f; add.s32 $f, $f, 1023; cvt.u64.u32 $E, $f; shl.b64 $E, $E, 52; mul.rn.f64 $d, $0, $E; add.s32 $e, $e, 1023; cvt.u64.u32 $E, $e; shl.b64 $E, $E, 52; mul.rn.f64 $d, $d, $E"),
    ("v_add_u16", "u32 u32 -> u32", "add.u32 $d, $0, $1; and.b32 $d, $d, 0xFFFF"),
    ("v_sub_u16", "u32 u32 -> u32", "sub.u32 $d, $0, $1; and.b32 $d, $d, 0xFFFF"),
    ("v_subrev_u16", "u32 u32 -> u32", "sub.u32 $d, $1, $0; and.b32 $d, $d, 0xFFFF"),
    ("v_mul_lo_u16", "u32 u32 -> u32", "mul.lo.u32 $d, $0, $1; and.b32 $d, $d, 0xFFFF"),
    ("v_lshlrev_b16", "u32 u32 -> u32", "and.b32 $e, $0, 15; shl.b32 $d, $1, $e; and.b32 $d, $d, 0xFFFF"),
    ("v_lshrrev_b16", "u32 u32 -> u32", "and.b32 $e, $0, 15; and.b32 $f, $1, 0xFFFF; shr.b32 $d, $f, $e"),
    ("v_ashrrev_i16", "u32 u32 -> u32", "and.b32 $e, $0, 15; bfe.s32 $f, $1, 0, 16; shr.s32 $d, $f, $e; and.b32 $d, $d, 0xFFFF"),
    ("v_max_u16", "u32 u32 -> u32", "and.b32 $e, $0, 0xFFFF; and.b32 $f, $1, 0xFFFF; max.u32 $d, $e, $f"),
    ("v_min_u16", "u32 u32 -> u32", "and.b32 $e, $0, 0xFFFF; and.b32 $f, $1, 0xFFFF; min.u32 $d, $e, $f"),
    ("v_max_i16", "u32 u32 -> u32", "bfe.s32 $e, $0, 0, 16; bfe.s32 $f, $1, 0, 16; max.s32 $d, $e, $f; and.b32 $d, $d, 0xFFFF"),
    ("v_min_i16", "u32 u32 -> u32", "bfe.s32 $e, $0, 0, 16; bfe.s32 $f, $1, 0, 16; min.s32 $d, $e, $f; and.b32 $d, $d, 0xFFFF"),
    ("v_med3_u16", "u32 u32 u32 -> u32", "and.b32 $e, $0, 0xFFFF; and.b32 $f, $1, 0xFFFF; min.u32 $d, $e, $f; max.u32 $e, $e, $f; and.b32 $f, $2, 0xFFFF; min.u32 $e, $e, $f; max.u32 $d, $d, $e"),
    ("v_med3_i16", "u32 u32 u32 -> u32", "bfe.s32 $e, $0, 0, 16; bfe.s32 $f, $1, 0, 16; min.s32 $d, $e, $f; max.s32 $e, $e, $f; bfe.s32 $f, $2, 0, 16; min.s32 $e, $e, $f; max.s32 $d, $d, $e; and.b32 $d, $d, 0xFFFF"),
    ("v_max3_u16", "u32 u32 u32 -> u32", "and.b32 $e, $0, 0xFFFF; and.b32 $f, $1, 0xFFFF; max.u32 $d, $e, $f; and.b32 $e, $2, 0xFFFF; max.u32 $d, $d, $e"),
    ("v_min3_u16", "u32 u32 u32 -> u32", "and.b32 $e, $0, 0xFFFF; and.b32 $f, $1, 0xFFFF; min.u32 $d, $e, $f; and.b32 $e, $2, 0xFFFF; min.u32 $d, $d, $e"),
    ("v_max3_i16", "u32 u32 u32 -> u32", "bfe.s32 $e, $0, 0, 16; bfe.s32 $f, $1, 0, 16; max.s32 $d, $e, $f; bfe.s32 $e, $2, 0, 16; max.s32 $d, $d, $e; and.b32 $d, $d, 0xFFFF"),
    ("v_min3_i16", "u32 u32 u32 -> u32", "bfe.s32 $e, $0, 0, 16; bfe.s32 $f, $1, 0, 16; min.s32 $d, $e, $f; bfe.s32 $e, $2, 0, 16; min.s32 $d, $d, $e; and.b32 $d, $d, 0xFFFF"),
    ("v_cvt_f16_u16", "u32 -> b32", "{ .reg .b16 %a; and.b32 $e, $0, 0xFFFF; cvt.rn.f16.u32 %a, $e; cvt.u32.u16 $d, %a; }"),
    ("v_cvt_f16_i16", "u32 -> b32", "{ .reg .b16 %a; bfe.s32 $e, $0, 0, 16; cvt.rn.f16.s32 %a, $e; cvt.u32.u16 $d, %a; }"),
    ("v_cvt_u16_f16", "f16 -> u32", "{ .reg .b16 %a; cvt.u16.u32 %a, $0; cvt.rzi.u32.f16 $d, %a; min.u32 $d, $d, 0xFFFF; }"),
    ("v_cvt_i16_f16", "f16 -> u32", "{ .reg .b16 %a; cvt.u16.u32 %a, $0; cvt.rzi.s32.f16 $d, %a; min.s32 $d, $d, 32767; max.s32 $d, $d, -32768; and.b32 $d, $d, 0xFFFF; }"),
    ("v_add_f16", "f16 f16 -> b32", "{ .reg .b16 %a, %b; cvt.u16.u32 %a, $0; cvt.u16.u32 %b, $1; add.rn.f16 %a, %a, %b; cvt.u32.u16 $d, %a; }"),
    ("v_sub_f16", "f16 f16 -> b32", "{ .reg .b16 %a, %b; cvt.u16.u32 %a, $0; cvt.u16.u32 %b, $1; sub.rn.f16 %a, %a, %b; cvt.u32.u16 $d, %a; }"),
    ("v_subrev_f16", "f16 f16 -> b32", "{ .reg .b16 %a, %b; cvt.u16.u32 %a, $0; cvt.u16.u32 %b, $1; sub.rn.f16 %a, %b, %a; cvt.u32.u16 $d, %a; }"),
    ("v_mul_f16", "f16 f16 -> b32", "{ .reg .b16 %a, %b; cvt.u16.u32 %a, $0; cvt.u16.u32 %b, $1; mul.rn.f16 %a, %a, %b; cvt.u32.u16 $d, %a; }"),
    ("v_max_f16", "f16 f16 -> b32", MINMAX),
    ("v_min_f16", "f16 f16 -> b32", MINMAX),
    ("v_fmac_f16", "f16 f16 -> b32", "{ .reg .b16 %a, %b, %c; cvt.u16.u32 %a, $0; cvt.u16.u32 %b, $1; cvt.u16.u32 %c, $D; fma.rn.f16 %a, %a, %b, %c; cvt.u32.u16 $d, %a; }"),
    ("v_mac_f16", "f16 f16 -> b32", "{ .reg .b16 %a, %b, %c; cvt.u16.u32 %a, $0; cvt.u16.u32 %b, $1; cvt.u16.u32 %c, $D; mul.rn.f16 %a, %a, %b; add.rn.f16 %a, %a, %c; cvt.u32.u16 $d, %a; }"),
    ("v_fma_f16", "f16 f16 f16 -> b32", "{ .reg .b16 %a, %b, %c; cvt.u16.u32 %a, $0; cvt.u16.u32 %b, $1; cvt.u16.u32 %c, $2; fma.rn.f16 %a, %a, %b, %c; cvt.u32.u16 $d, %a; }; and.b32 $e, $D, 0xFFFF0000; or.b32 $d, $d, $e"),
    ("v_mad_f16", "f16 f16 f16 -> b32", "{ .reg .b16 %a, %b, %c; cvt.u16.u32 %a, $0; cvt.u16.u32 %b, $1; cvt.u16.u32 %c, $2; mul.rn.f16 %a, %a, %b; add.rn.f16 %a, %a, %c; cvt.u32.u16 $d, %a; }; and.b32 $e, $D, 0xFFFF0000; or.b32 $d, $d, $e"),
    ("v_div_fixup_f16", "f16 f16 f16 -> b32", TRANS),
    ("v_rcp_f16", "f16 -> b32", TRANS),
    ("v_sqrt_f16", "f16 -> b32", TRANS),
    ("v_rsq_f16", "f16 -> b32", TRANS),
    ("v_log_f16", "f16 -> b32", TRANS),
    ("v_exp_f16", "f16 -> b32", TRANS),
    ("v_sin_f16", "f16 -> b32", TRANS),
    ("v_cos_f16", "f16 -> b32", TRANS),
    ("v_fract_f16", "f16 -> b32", "{ .reg .b16 %a; cvt.u16.u32 %a, $0; cvt.f32.f16 $e, %a; cvt.rmi.f32.f32 $f, $e; sub.f32 $e, $e, $f; min.f32 $e, $e, 0f3F7FE000; cvt.rn.f16.f32 %a, $e; cvt.u32.u16 $d, %a; }"),
    ("v_floor_f16", "f16 -> b32", "{ .reg .b16 %a; cvt.u16.u32 %a, $0; cvt.rmi.f16.f16 %a, %a; cvt.u32.u16 $d, %a; }"),
    ("v_ceil_f16", "f16 -> b32", "{ .reg .b16 %a; cvt.u16.u32 %a, $0; cvt.rpi.f16.f16 %a, %a; cvt.u32.u16 $d, %a; }"),
    ("v_trunc_f16", "f16 -> b32", "{ .reg .b16 %a; cvt.u16.u32 %a, $0; cvt.rzi.f16.f16 %a, %a; cvt.u32.u16 $d, %a; }"),
    ("v_rndne_f16", "f16 -> b32", "{ .reg .b16 %a; cvt.u16.u32 %a, $0; cvt.rni.f16.f16 %a, %a; cvt.u32.u16 $d, %a; }"),
    ("v_ldexp_f16", "f16 i32 -> b32", "{ .reg .b16 %a; cvt.u16.u32 %a, $0; cvt.f32.f16 $e, %a; min.s32 $f, $1, 64; max.s32 $f, $f, -64; add.s32 $f, $f, 127; shl.b32 $f, $f, 23; mul.rn.f32 $e, $e, $f; cvt.rn.f16.f32 %a, $e; cvt.u32.u16 $d, %a; }"),
    ("v_max3_f16", "f16 f16 f16 -> b32", MINMAX),
    ("v_min3_f16", "f16 f16 f16 -> b32", MINMAX),
    ("v_cvt_pk_f16_f32", "f32 f32 -> b32", "{ .reg .b16 %l, %h; cvt.rn.f16.f32 %l, $0; cvt.rn.f16.f32 %h, $1; mov.b32 $d, {%l, %h}; }"),
    ("v_pack_b32_f16", "f16 f16 -> b32", "prmt.b32 $d, $0, $1, 0x5410"),
    ("v_cvt_pk_u16_u32", "u32 u32 -> b32", "min.u32 $e, $0, 0xFFFF; min.u32 $f, $1, 0xFFFF; prmt.b32 $d, $e, $f, 0x5410"),
    ("v_cvt_pk_i16_i32", "i32 i32 -> b32", "min.s32 $e, $0, 32767; max.s32 $e, $e, -32768; min.s32 $f, $1, 32767; max.s32 $f, $f, -32768; prmt.b32 $d, $e, $f, 0x5410"),
    ("v_sat_pk_u8_i16", "b32 -> b32", "bfe.s32 $e, $0, 0, 16; max.s32 $e, $e, 0; min.s32 $e, $e, 255; bfe.s32 $f, $0, 16, 16; max.s32 $f, $f, 0; min.s32 $f, $f, 255; shl.b32 $f, $f, 8; or.b32 $d, $e, $f"),
    ("v_cvt_f32_bf16", "b32 -> f32", "shl.b32 $d, $0, 16"),
    ("v_cvt_pk_bf16_f32", "f32 f32 -> b32", "cvt.rn.bf16x2.f32 $d, $1, $0"),
    // Division steps (`trans.rs`); v_div_fmas reads VCC and is translated apart.
    ("v_div_fmas_f32", "f32 f32 f32 -> f32", TRANS),
    ("v_div_fmas_f64", "f64 f64 f64 -> f64", TRANS),
    ("v_div_fixup_f32", "f32 f32 f32 -> f32", TRANS),
    ("v_div_fixup_f64", "f64 f64 f64 -> f64", TRANS),
];

/// VOP3 float source modifiers: abs/neg apply to float sources only.
fn modify(em: &mut Em, i: &Inst, k: usize, v: String, ty: Ty) -> String {
    // A bf16 source's modifiers are its sign bit, as an f16's.
    let ty = if i.name == "v_cvt_f32_bf16" { Ty::F16 } else { ty };
    if i.format != Format::Vop3 || !ty.float() {
        return v;
    }
    float_mods(em, v, ty, i.mods.abs >> k & 1 == 1, i.mods.neg >> k & 1 == 1)
}

fn float_mods(em: &mut Em, mut v: String, ty: Ty, abs: bool, neg: bool) -> String {
    for (on, op) in [(abs, "abs"), (neg, "neg")] {
        if !on {
            continue;
        }
        let r = em.temp(ty.wide());
        match (ty, op) {
            (Ty::F16, "abs") => em.line(format!("and.b32 {r}, {v}, 0x7FFF")),
            (Ty::F16, _) => em.line(format!("xor.b32 {r}, {v}, 0x8000")),
            // Sign-bit operations, as AMD's modifiers are: PTX abs and neg may return a canonical NaN for a NaN.
            (Ty::F64, "abs") => em.line(format!("and.b64 {r}, {v}, 0x7FFFFFFFFFFFFFFF")),
            (Ty::F64, _) => em.line(format!("xor.b64 {r}, {v}, 0x8000000000000000")),
            (_, "abs") => em.line(format!("and.b32 {r}, {v}, 0x7FFFFFFF")),
            _ => em.line(format!("xor.b32 {r}, {v}, 0x80000000")),
        }
        v = r;
    }
    v
}

/// Source `k` of a vector instruction for lane half `h`, with its modifiers: VOP3 abs/neg, or SDWA selection,
/// sign extension and abs/neg, or the DPP lane it comes from.
fn vsrc(em: &mut Em, i: &Inst, k: usize, h: usize, ty: Ty) -> Result<String> {
    if let Some(w) = i.mods.sdwa {
        let mut o = i.src[k];
        if k == 1
            && w >> 31 & 1 == 1
            && let Operand::V(n) = o
        {
            o = Operand::S(n as u8);
        }
        let raw = src32(em, o, h, if ty == Ty::F16 { Ty::F16 } else { Ty::B32 })?;
        let f = if k == 0 { w >> 16 } else { w >> 24 };
        let (sel, sext, neg, abs) = (f & 7, f >> 3 & 1 == 1, f >> 4 & 1 == 1, f >> 5 & 1 == 1);
        let v = if sel >= 6 {
            raw
        } else {
            let (off, len) = if sel < 4 { (8 * sel, 8) } else { (16 * (sel - 4), 16) };
            let t = em.t();
            em.line(format!("bfe.{} {t}, {raw}, {off}, {len}", if sext { "s32" } else { "u32" }));
            t
        };
        return Ok(if ty.float() { float_mods(em, v, ty, abs, neg) } else { v });
    }
    if let (Some(w), 0) = (i.mods.dpp, k) {
        let (lane, valid) = dpp_lane(em, w, i.mods.dpp8.then_some(i.mods.dpp8_fi), h);
        let Operand::V(n) = i.src[0] else { return unsupported("DPP source") };
        let vals: Vec<String> = (0..em.halves).map(|h| em.v(n, h)).collect();
        let mut a = gather(em, &vals, &lane);
        // An invalid read (out of range, or an inactive lane not fetched) is 0; `vput` may not write the lane.
        em.line(format!("@!{valid} mov.b32 {a}, 0"));
        if ty.wide() {
            // Both dwords from the lane the control names. CDNA4 calls only row_newbcast legal for 64-bit data;
            // the others are taken to move the pair as the DPP_CTRL table moves a dword.
            let vals: Vec<String> = (0..em.halves).map(|h| em.v(n + 1, h)).collect();
            let (b, d) = (gather(em, &vals, &lane), em.d());
            em.line(format!("@!{valid} mov.b32 {b}, 0; mov.b64 {d}, {{{a}, {b}}}"));
            a = d;
        }
        if i.format == Format::Vop3 {
            // GFX12's VOP3 DPP: the VOP3 modifiers.
            return Ok(modify(em, i, 0, a, ty));
        }
        // VOP3P's neg / neg_hi apply, not DPP16's abs / neg (CDNA5 ISA 7.9): the caller's.
        return Ok(if ty.float() && !i.mods.dpp8 && i.format != Format::Vop3p {
            float_mods(em, a, ty, w >> 21 & 1 == 1, w >> 20 & 1 == 1)
        } else {
            a
        });
    }
    let v = src(em, i.src[k], h, ty)?;
    let v = modify(em, i, k, v, ty);
    if let (Some(w), 1, false, false) = (i.mods.dpp, k, i.mods.dpp8, matches!(i.format, Format::Vop3 | Format::Vop3p)) {
        return Ok(if ty.float() { float_mods(em, v, ty, w >> 23 & 1 == 1, w >> 22 & 1 == 1) } else { v });
    }
    Ok(v)
}

/// Lane `lane` (in the wave) of the vector register whose halves in this thread are `vals`: every thread takes
/// part in the shuffles.
fn gather(em: &mut Em, vals: &[String], lane: &str) -> String {
    let (idx, a) = (em.t(), em.t());
    em.line(format!("and.b32 {idx}, {lane}, 31"));
    em.line(format!("shfl.sync.idx.b32 {a}, {}, {idx}, 31, 0xffffffff", vals[0]));
    if let [_, high] = vals {
        let (b, hi) = (em.t(), em.p());
        em.line(format!("setp.ge.u32 {hi}, {lane}, 32"));
        em.line(format!("shfl.sync.idx.b32 {b}, {high}, {idx}, 31, 0xffffffff"));
        em.line(format!("selp.b32 {a}, {b}, {a}, {hi}"));
    }
    a
}

/// The lane DPP control `w` (GFX12's DPP8 lane selects when `dpp8` is `Some(fetch inactive)`) reads for lane half
/// `h`, and whether that read is valid (in range, and active unless the control fetches inactive lanes). An invalid
/// read is 0; it disables the lane's write only for DPP16 without bound_ctrl and FI (`vput`; CDNA5 ISA table 41).
fn dpp_lane(em: &mut Em, w: u32, dpp8: Option<bool>, h: usize) -> (String, String) {
    let ctrl = w >> 8 & 0x1ff;
    let (l, src, valid, t) = (em.t(), em.t(), em.p(), em.t());
    em.line(format!("add.u32 {l}, %lane, {}", 32 * h));
    em.line(format!("setp.eq.u32 {valid}, 0, 0"));
    let lanes = 32 * em.halves;
    if let Some(fi) = dpp8 {
        // Lane l of each 8 reads lane select l of the 24 bits from bit 8: DPP8 0 from an inactive lane, DPP8FI its
        // value (CDNA5 ISA 7.9.2).
        em.line(format!(
            "and.b32 {t}, {l}, 7; mul.lo.u32 {t}, {t}, 3; shr.u32 {t}, {}, {t}; and.b32 {t}, {t}, 7",
            w >> 8
        ));
        em.line(format!("and.b32 {src}, {l}, 0xFFFFFFF8; or.b32 {src}, {src}, {t}"));
        if fi {
            return (src, valid);
        }
        return active_source(em, src, valid);
    }
    let row_lane = |em: &mut Em| {
        let r = em.t();
        em.line(format!("and.b32 {r}, {l}, 15"));
        r
    };
    match ctrl {
        0x000..=0x0ff => {
            em.line(format!("and.b32 {t}, {l}, 3; shl.b32 {t}, {t}, 1; shr.b32 {t}, {ctrl}, {t}; and.b32 {t}, {t}, 3"));
            em.line(format!("and.b32 {src}, {l}, 0xFFFFFFFC; or.b32 {src}, {src}, {t}"));
        }
        0x101..=0x10f => {
            let (n, r) = (ctrl & 15, row_lane(em));
            em.line(format!("add.u32 {src}, {l}, {n}; add.u32 {t}, {r}, {n}; setp.lt.u32 {valid}, {t}, 16"));
        }
        0x111..=0x11f => {
            let (n, r) = (ctrl & 15, row_lane(em));
            em.line(format!("sub.u32 {src}, {l}, {n}; setp.ge.u32 {valid}, {r}, {n}"));
        }
        0x121..=0x12f => {
            let n = ctrl & 15;
            em.line(format!(
                "sub.u32 {t}, {l}, {n}; and.b32 {t}, {t}, 15; and.b32 {src}, {l}, 0xFFFFFFF0; or.b32 {src}, {src}, {t}"
            ));
        }
        0x130 => em.line(format!("add.u32 {src}, {l}, 1; setp.lt.u32 {valid}, {src}, 64")),
        0x134 => em.line(format!("add.u32 {src}, {l}, 1; and.b32 {src}, {src}, 63")),
        0x138 => em.line(format!("sub.u32 {src}, {l}, 1; setp.ge.u32 {valid}, {l}, 1")),
        0x13c => em.line(format!("sub.u32 {src}, {l}, 1; and.b32 {src}, {src}, 63")),
        0x140 => em.line(format!(
            "and.b32 {t}, {l}, 15; sub.u32 {t}, 15, {t}; and.b32 {src}, {l}, 0xFFFFFFF0; or.b32 {src}, {src}, {t}"
        )),
        0x141 => em.line(format!(
            "and.b32 {t}, {l}, 7; sub.u32 {t}, 7, {t}; and.b32 {src}, {l}, 0xFFFFFFF8; or.b32 {src}, {src}, {t}"
        )),
        0x142 if em.family == zlocm_isa::Family::Gfx9 => {
            em.line(format!("and.b32 {src}, {l}, 0xFFFFFFF0; sub.u32 {src}, {src}, 1; setp.ge.u32 {valid}, {l}, 16"))
        }
        // GFX12 row_share (lane n of the row) and row_xmask (the lane xor n in the row).
        0x150..=0x15f => em.line(format!("and.b32 {src}, {l}, 0xFFFFFFF0; or.b32 {src}, {src}, {}", ctrl & 15)),
        0x160..=0x16f => em.line(format!("xor.b32 {src}, {l}, {}", ctrl & 15)),
        _ => em.line(format!("mov.u32 {src}, 31; setp.ge.u32 {valid}, {l}, 32")),
    }
    em.line(format!("and.b32 {src}, {src}, {}", lanes - 1));
    if fetch_inactive(em, w) {
        return (src, valid);
    }
    active_source(em, src, valid)
}

/// GFX12's DPP16 FI bit: inactive lanes are read too (GFX9 has no such bit).
fn fetch_inactive(em: &Em, w: u32) -> bool {
    w >> 18 & 1 == 1 && em.family == zlocm_isa::Family::Gfx12
}

/// `valid` and'ed with whether lane `src` is active.
fn active_source(em: &mut Em, src: String, valid: String) -> (String, String) {
    let (b, e, act) = (em.t(), em.t(), em.p());
    em.line(format!("shr.u32 {b}, {src}, 5; setp.eq.u32 {act}, {b}, 0; selp.b32 {e}, %s{EXEC}, %s{}, {act}", EXEC + 1));
    em.line(format!("and.b32 {b}, {src}, 31; shr.b32 {e}, {e}, {b}; and.b32 {e}, {e}, 1; setp.ne.u32 {act}, {e}, 0"));
    em.line(format!("and.pred {valid}, {valid}, {act}"));
    (src, valid)
}

/// Whether DPP16 control `w` lets lane half `h` (active by `exec`) write: row and bank masks, and invalid reads
/// without bound_ctrl, disable the write.
fn dpp_writes(em: &mut Em, w: u32, h: usize, exec: &str) -> String {
    let (row_mask, bank_mask, bound_ctrl) = (w >> 28 & 0xf, w >> 24 & 0xf, w >> 19 & 1 == 1);
    let (_, valid) = dpp_lane(em, w, None, h);
    let (t, p, q) = (em.t(), em.p(), em.p());
    em.line(format!("and.pred {p}, {exec}, 1"));
    em.line(format!("shr.u32 {t}, %lane, 4; add.u32 {t}, {t}, {}; shr.u32 {t}, {row_mask}, {t}; and.b32 {t}, {t}, 1; setp.ne.u32 {q}, {t}, 0; and.pred {p}, {p}, {q}", 2 * h));
    em.line(format!("shr.u32 {t}, %lane, 2; and.b32 {t}, {t}, 3; shr.u32 {t}, {bank_mask}, {t}; and.b32 {t}, {t}, 1; setp.ne.u32 {q}, {t}, 0; and.pred {p}, {p}, {q}"));
    if !bound_ctrl && !fetch_inactive(em, w) {
        em.line(format!("and.pred {p}, {p}, {valid}"));
    }
    p
}

/// Writes a vector result of lane half `h` under `exec`, through SDWA destination selection or DPP write masks.
fn vput(em: &mut Em, i: &Inst, h: usize, v: &str, ty: Ty, exec: &str) -> Result<()> {
    if let Some(w) = i.mods.dpp {
        if i.mods.dpp8 {
            // Every lane is written; a read of an inactive lane is 0.
            return put_vector(em, i.dst, h, v, ty, exec);
        }
        let p = dpp_writes(em, w, h, exec);
        return put_vector(em, i.dst, h, v, ty, &p);
    }
    let Some(w) = i.mods.sdwa.filter(|_| i.format != Format::Vopc) else {
        return put_vector(em, i.dst, h, v, ty, exec);
    };
    let (sel, unused, clamp, omod) = (w >> 8 & 7, w >> 11 & 3, w >> 13 & 1 == 1, w >> 14 & 3);
    let mut v = v.to_string();
    if ty == Ty::F32 && (clamp || omod != 0) {
        let r = em.t();
        em.line(format!("mov.b32 {r}, {v}"));
        if let Some(scale) = omod_scale(omod, false) {
            em.line(format!("mul.rn.f32 {r}, {r}, {scale}"));
        }
        if clamp {
            em.line(format!("cvt.sat.f32.f32 {r}, {r}"));
        }
        v = r;
    }
    if sel >= 6 {
        return put_vector(em, i.dst, h, &v, ty, exec);
    }
    let (off, len) = if sel < 4 { (8 * sel, 8) } else { (16 * (sel - 4), 16) };
    let r = em.t();
    match unused {
        0 => em.line(format!("bfe.u32 {r}, {v}, 0, {len}; shl.b32 {r}, {r}, {off}")),
        1 => em.line(format!("bfe.s32 {r}, {v}, 0, {len}; shl.b32 {r}, {r}, {off}")),
        _ => {
            let old = src(em, i.dst, h, Ty::B32)?;
            em.line(format!("bfi.b32 {r}, {v}, {old}, {off}, {len}"));
        }
    }
    put_vector(em, i.dst, h, &r, ty, exec)
}

/// The factor of output modifier `omod` (1: x2, 2: x4, 3: /2), as an f32 or (`wide`) f64 immediate; None for 0.
fn omod_scale(omod: u32, wide: bool) -> Option<&'static str> {
    Some(match (omod, wide) {
        (0, _) => return None,
        (1, false) => "0f40000000",
        (2, false) => "0f40800000",
        (3, false) => "0f3F000000",
        (1, true) => "0d4000000000000000",
        (2, true) => "0d4010000000000000",
        _ => "0d3FE0000000000000",
    })
}

/// VOP3's output modifiers (CDNA 4 ISA 6.5, "Output modifiers"): OMOD scales the result, flushing denormal and -0
/// results to zero, unless MODE.IEEE is set or the type's output denormals are enabled (MODE.FP_DENORM 2 or 3),
/// where the hardware ignores it (as LLVM's SIFoldOperands says); clamp saturates to [0, 1], a NaN to 0 under
/// MODE.DX10_CLAMP and passed through otherwise, -0 to -0. GFX12 has neither mode bit: OMOD applies, clamp takes NaN to 0.
fn output_mods(em: &mut Em, i: &Inst, v: String, ty: Ty) -> Result<String> {
    if i.format != Format::Vop3 || !ty.float() || (i.mods.omod == 0 && !i.mods.clamp) {
        return Ok(v);
    }
    let wide = ty.wide();
    let gfx9 = em.family == zlocm_isa::Family::Gfx9;
    let (t, b) = if wide { ("f64", "b64") } else { ("f32", "b32") };
    let r = em.temp(wide);
    em.line(format!("mov.{b} {r}, {v}"));
    if let Some(s) = omod_scale(i.mods.omod as u32, wide) {
        // IEEE off and output denormals flushed: MODE[9] = 0, MODE.FP_DENORM's output bit (5 or 7) clear.
        let out_den = if ty == Ty::F32 { 0x20 } else { 0x80 };
        let p = if gfx9 { scalar::mode_is(em, 0x200 | out_den, 0) } else { "1".to_string() };
        if p != "0" {
            let (q, g) = (if p == "1" { String::new() } else { format!("@{p} ") }, em.temp(wide));
            if wide {
                let (e, z) = (em.d(), em.p());
                em.line(format!("mul.rn.f64 {g}, {r}, {s}; add.rn.f64 {g}, {g}, 0d0000000000000000"));
                em.line(format!("and.b64 {e}, {g}, 0x7FF0000000000000; setp.eq.u64 {z}, {e}, 0; @{z} mov.b64 {g}, 0"));
            } else {
                em.line(format!("mul.rn.ftz.f32 {g}, {r}, {s}; add.rn.ftz.f32 {g}, {g}, 0f00000000"));
            }
            em.line(format!("{q}mov.{b} {r}, {g}"));
        }
    }
    if i.mods.clamp {
        // -0 stays -0 (as LLVM folds a clamp of -0); PTX's saturation gives +0.
        let (n, c, z) = (em.p(), em.temp(wide), em.p());
        em.line(
            format!(
                "setp.nan.{t} {n}, {r}, {r}; cvt.sat.{t}.{t} {c}, {r}; setp.eq.{t} {z}, {r}, 0d0000000000000000; \
             @{z} mov.{b} {c}, {r}"
            )
            .replace("0d0000000000000000", if wide { "0d0000000000000000" } else { "0f00000000" }),
        );
        let dx10 = if gfx9 { scalar::mode_is(em, 0x100, 0x100) } else { "1".to_string() };
        match dx10.as_str() {
            "1" => em.line(format!("mov.{b} {r}, {c}")),
            "0" => em.line(format!("@!{n} mov.{b} {r}, {c}")),
            p => em.line(format!("not.pred {n}, {n}; or.pred {n}, {n}, {p}; @{n} mov.{b} {r}, {c}")),
        }
    }
    Ok(r)
}

/// `v_trig_preop_f64`: 53 bits of 2/pi for Payne-Hanek reduction, from segment src1 of the table, past the
/// bits src0's exponent makes irrelevant; as LLVM folds it (AMDGPUInstCombineIntrinsic.cpp).
fn trig_preop(em: &mut Em, i: &Inst) -> Result<()> {
    em.uses_two_by_pi = true;
    for h in 0..em.halves {
        let x = src64(em, i.src[0], h, Ty::B64)?;
        let seg = src32(em, i.src[1], h, Ty::B32)?;
        let (exp, shift, t, idx) = (em.t(), em.t(), em.t(), em.t());
        let (p, big) = (em.p(), em.p());
        let (hi, lo, a, r) = (em.d(), em.d(), em.d(), em.d());
        em.line(format!("shr.u64 {a}, {x}, 52; cvt.u32.u64 {exp}, {a}; and.b32 {exp}, {exp}, 0x7FF"));
        em.line(format!("and.b32 {shift}, {seg}, 31; mul.lo.u32 {shift}, {shift}, 53"));
        em.line(format!("sub.u32 {t}, {exp}, 1077; setp.gt.u32 {p}, {exp}, 1077; @{p} add.u32 {shift}, {shift}, {t}"));
        // Past the table's end: 0.
        em.line(format!("shr.u32 {idx}, {shift}, 5; setp.ge.u32 {p}, {idx}, {}", crate::TWO_BY_PI.len() - 2));
        em.line(format!("min.u32 {idx}, {idx}, {}; shl.b32 {idx}, {idx}, 2", crate::TWO_BY_PI.len() - 3));
        em.line(format!(
            "mov.u64 {a}, zlocm_two_by_pi; cvta.const.u64 {a}, {a}; cvt.u64.u32 {r}, {idx}; add.u64 {a}, {a}, {r}"
        ));
        let (w0, w1, w2) = (em.t(), em.t(), em.t());
        em.line(format!("ld.const.u32 {w0}, [{a}]; ld.const.u32 {w1}, [{a}+4]; ld.const.u32 {w2}, [{a}+8]"));
        em.line(format!("mov.b64 {hi}, {{{w1}, {w0}}}; mov.b32 {t}, 0; mov.b64 {lo}, {{{t}, {w2}}}"));
        // A shift by 64 gives 0 in PTX, so no case for a whole-word shift.
        em.line(format!(
            "and.b32 {t}, {shift}, 31; shl.b64 {hi}, {hi}, {t}; sub.u32 {t}, 64, {t}; shr.b64 {lo}, {lo}, {t}"
        ));
        em.line(format!("or.b64 {hi}, {hi}, {lo}; shr.b64 {hi}, {hi}, 11; cvt.rn.f64.u64 {r}, {hi}"));
        // Scaled by 2^(-53 - shift (+128 for huge src0)), in two exact-range steps.
        let (sc, k) = (em.t(), em.t());
        em.line(format!("neg.s32 {sc}, {shift}; sub.s32 {sc}, {sc}, 53; setp.ge.u32 {big}, {exp}, 1968; @{big} add.s32 {sc}, {sc}, 128"));
        for half in 0..2 {
            if half == 0 {
                em.line(format!("shr.s32 {k}, {sc}, 1"));
            } else {
                em.line(format!("shr.s32 {t}, {sc}, 1; sub.s32 {k}, {sc}, {t}"));
            }
            em.line(format!(
                "add.s32 {k}, {k}, 1023; cvt.u64.u32 {lo}, {k}; shl.b64 {lo}, {lo}, 52; mov.b64 {a}, {lo}"
            ));
            em.line(format!("mul.rn.f64 {r}, {r}, {a}"));
        }
        em.line(format!("@{p} mov.f64 {r}, 0d0000000000000000"));
        let e = em.exec(h);
        vput(em, i, h, &r, Ty::F64, &e)?;
    }
    Ok(())
}

fn valu(em: &mut Em, i: &Inst) -> Result<()> {
    if let Some(mode) = em.gpr_idx {
        return indexed(em, i, mode);
    }
    // v_movrel*: a move whose source (s), destination (d) or both registers are offset by M0.
    let movrel = match i.name {
        "v_movrels_b32" => 1,
        "v_movreld_b32" => 8,
        "v_movrelsd_b32" => 9,
        _ => 0,
    };
    if movrel != 0 {
        return indexed(em, &Inst { name: "v_mov_b32", ..i.clone() }, movrel);
    }
    if i.format == Format::Vopc || i.name.starts_with("v_cmp") {
        return compare(em, i);
    }
    if let Some(r) = valu_more::inst(em, i) {
        return r;
    }
    if let Some(done) = valu12::valu(em, i) {
        return done;
    }
    let extended = i.mods.dpp.is_some() || i.mods.sdwa.is_some();
    let carries = matches!(
        i.name,
        "v_add_co_u32" | "v_sub_co_u32" | "v_subrev_co_u32" | "v_addc_co_u32" | "v_subb_co_u32" | "v_subbrev_co_u32"
    ) || i.name.starts_with("v_dot");
    let eight_bit = i.name.contains("fp8") || i.name.contains("bf8");
    if extended
        && !VALU.iter().any(|r| r.0 == i.name)
        && i.name != "v_cndmask_b32"
        && !carries
        && !eight_bit
        && !convert::handles(em, i)
    {
        return unsupported("DPP/SDWA form");
    }
    if matches!(i.name, "v_accvgpr_write_b32" | "v_accvgpr_read_b32" | "v_accvgpr_mov_b32") {
        // AGPRs are registers like VGPRs here (numbered from AGPR_BASE).
        for h in 0..em.halves {
            let v = src32(em, i.src[0], h, Ty::B32)?;
            let e = em.exec(h);
            put_vector(em, i.dst, h, &v, Ty::B32, &e)?;
        }
        return Ok(());
    }
    if i.name == "v_permlane32_swap_b32" || i.name == "v_permlane16_swap_b32" {
        return permlane_swap(em, i);
    }
    if i.name.starts_with("v_mfma") {
        return mfma::mfma(em, i);
    }
    if i.name.starts_with("v_smfmac") {
        return mfma::smfmac(em, i);
    }
    if i.name.starts_with("v_dot") {
        return dot(em, i);
    }
    if i.format == Format::Vop3p {
        return packed(em, i);
    }
    match i.name {
        // v_pipeflush only orders the hardware pipeline, which PTX does not expose.
        "v_nop" | "v_pipeflush" => return Ok(()),
        // Clears the wave's exception status: TRAPSTS.EXCP, bits 8:0.
        "v_clrexcp" => {
            em.line("and.b32 %s129, %s129, 0xFFFFFE00");
            return Ok(());
        }
        "v_cndmask_b32" => return cndmask(em, i),
        "v_add_co_u32" | "v_sub_co_u32" | "v_subrev_co_u32" | "v_addc_co_u32" | "v_subb_co_u32"
        | "v_subbrev_co_u32" => return carry(em, i),
        "v_readfirstlane_b32" | "v_readlane_b32" => return readlane(em, i),
        "v_writelane_b32" => return writelane(em, i),
        "v_mad_u64_u32" | "v_mad_i64_i32" => return mad64(em, i),
        "v_perm_b32" => return perm(em, i),
        _ if convert::handles(em, i) => return convert::convert(em, i),
        _ if eight_bit => return fp8(em, i),
        _ if i.name.starts_with("v_cvt_scalef32_pk_") && i.name.contains("fp4") => return fp4(em, i),
        "v_trig_preop_f64" => return trig_preop(em, i),
        "v_swap_b32" => {
            let (Operand::V(a), Operand::V(b)) = (i.dst, i.src[0]) else { return unsupported("v_swap operands") };
            for h in 0..em.halves {
                let (va, vb, t, e) = (em.v(a, h), em.v(b, h), em.t(), em.exec(h));
                em.line(format!("mov.b32 {t}, {va}; @{e} mov.b32 {va}, {vb}; @{e} mov.b32 {vb}, {t}"));
            }
            return Ok(());
        }
        "v_bitop3_b32" | "v_bitop3_b16" => {
            // The truth table is spread over the neg, abs and omod fields; PTX lop3 indexes it the same way.
            let lut = i.mods.neg as u32 | (i.mods.abs as u32) << 3 | (i.mods.omod as u32) << 6;
            for h in 0..em.halves {
                let a = src32(em, i.src[0], h, Ty::B32)?;
                let b = src32(em, i.src[1], h, Ty::B32)?;
                let c = src32(em, i.src[2], h, Ty::B32)?;
                let d = em.t();
                em.line(format!("lop3.b32 {d}, {a}, {b}, {c}, {lut}"));
                if i.name.ends_with("b16") {
                    em.line(format!("and.b32 {d}, {d}, 0xFFFF"));
                }
                let e = em.exec(h);
                put_vector(em, i.dst, h, &d, Ty::B32, &e)?;
            }
            return Ok(());
        }
        "v_div_scale_f32" | "v_div_scale_f64" => {
            let wide = i.name.ends_with("f64");
            let ty = if wide { Ty::F64 } else { Ty::F32 };
            let mut vcc = Vec::new();
            for h in 0..em.halves {
                let mut s = Vec::new();
                for k in 0..3 {
                    let v = vsrc(em, i, k, h, ty)?;
                    s.push(modify(em, i, k, v, ty));
                }
                let (d, p) = (em.temp(ty.wide()), em.p());
                em.line(trans::div_scale(wide, &s[0], &s[1], &s[2], &d, &p));
                let e = em.exec(h);
                put_vector(em, i.dst, h, &d, ty, &e)?;
                vcc.push(p);
            }
            return em.put_mask(i.sdst, &vcc);
        }
        "v_div_fmas_f32" | "v_div_fmas_f64" => {
            let wide = i.name.ends_with("f64");
            let ty = if wide { Ty::F64 } else { Ty::F32 };
            for h in 0..em.halves {
                let mut s = Vec::new();
                for k in 0..3 {
                    let v = vsrc(em, i, k, h, ty)?;
                    s.push(modify(em, i, k, v, ty));
                }
                let (d, m) = (em.temp(ty.wide()), em.bit(VCC, h));
                em.line(trans::div_fmas(wide, &s[0], &s[1], &s[2], &m, &d));
                let d = output_mods(em, i, d, ty)?;
                let e = em.exec(h);
                vput(em, i, h, &d, ty, &e)?;
            }
            return Ok(());
        }
        _ => {}
    }
    let Some(&(_, sig, mut tmpl)) = VALU.iter().find(|r| r.0 == i.name) else {
        return unsupported("vector instruction");
    };
    if i.mods.clamp && i.format == Format::Vop3 {
        // Integer clamp saturates instead of wrapping.
        if let Some(sat) = match i.name {
            "v_add_u32" => Some("not.b32 $e, $1; min.u32 $e, $0, $e; add.u32 $d, $e, $1"),
            "v_sub_u32" => Some("max.u32 $e, $0, $1; sub.u32 $d, $e, $1"),
            "v_subrev_u32" => Some("max.u32 $e, $1, $0; sub.u32 $d, $e, $0"),
            "v_add_i32" => Some("add.sat.s32 $d, $0, $1"),
            "v_sub_i32" => Some("sub.sat.s32 $d, $0, $1"),
            "v_add_u16" => {
                Some("and.b32 $d, $0, 0xFFFF; and.b32 $e, $1, 0xFFFF; add.u32 $d, $d, $e; min.u32 $d, $d, 0xFFFF")
            }
            "v_sub_u16" => {
                Some("and.b32 $d, $0, 0xFFFF; and.b32 $e, $1, 0xFFFF; max.u32 $d, $d, $e; sub.u32 $d, $d, $e")
            }
            "v_subrev_u16" => {
                Some("and.b32 $d, $1, 0xFFFF; and.b32 $e, $0, 0xFFFF; max.u32 $d, $d, $e; sub.u32 $d, $d, $e")
            }
            n if n.contains("_u32") || n.contains("_i32") || n.contains("_u16") || n.contains("_i16") => {
                // Integer ops where clamp has no effect on gfx9 (logic, shifts) pass; others are not known.
                if n.starts_with("v_add") || n.starts_with("v_sub") || n.starts_with("v_mad") || n.starts_with("v_mul")
                {
                    return unsupported("integer clamp");
                }
                None
            }
            _ => None,
        } {
            tmpl = sat;
        }
    }
    let tmpl = template(em, i.name, tmpl);
    let tmpl = tmpl.as_ref();
    let (tys, dst) = signature(sig);
    let dst = dst.expect("vector ops have a result");
    let op_sel16 = i.format == Format::Vop3 && OP_SEL16.contains(&i.name);
    for h in 0..em.halves {
        let mut srcs = Vec::new();
        for (k, &t) in tys.iter().enumerate() {
            // A VOP3 f16 source, or a 16-bit integer one of an op_sel op, is the half its op_sel bit picks.
            srcs.push(if t == Ty::F16 || (op_sel16 && t == Ty::U32) {
                valu_more::src16(em, i, k, h, t == Ty::F16)?
            } else {
                vsrc(em, i, k, h, t)?
            });
        }
        let d = em.temp(dst.wide());
        let cur = if tmpl.contains("$D") { Some(src(em, i.dst, h, dst)?) } else { None };
        let lt = if h == 0 { ("%lmasklt", "0") } else { ("0xFFFFFFFF", "%lmasklt") };
        let text = fill(em, tmpl, &Fill { srcs: &srcs, d: &d, cur: cur.as_deref(), imm: 0, lt });
        em.line(text);
        let mut d = output_mods(em, i, d, dst)?;
        if op_sel16 && i.mods.op_sel >> 3 & 1 == 1 {
            // op_sel[3]: the 16-bit result goes to the destination's high half, the low half kept.
            let (cur, hi) = (src(em, i.dst, h, Ty::B32)?, em.t());
            em.line(format!("prmt.b32 {hi}, {cur}, {d}, 0x5410"));
            d = hi;
        }
        let e = em.exec(h);
        vput(em, i, h, &d, dst, &e)?;
    }
    Ok(())
}

/// The table's 16-bit-result ops that take VOP3 `op_sel` (LLVM's GFX9 `VOP3_OPSEL` forms): each source the half its
/// bit picks, op_sel[3] the destination half the result goes to.
const OP_SEL16: &[&str] = &[
    "v_fma_f16",
    "v_mad_f16",
    "v_div_fixup_f16",
    "v_max3_f16",
    "v_min3_f16",
    "v_max3_u16",
    "v_min3_u16",
    "v_med3_u16",
    "v_max3_i16",
    "v_min3_i16",
    "v_med3_i16",
];

/// A vector instruction between `s_set_gpr_idx_on` and `s_set_gpr_idx_off`, or a `v_movrel*`: its operands named in the
/// mode (1: source, 8: destination) are offset by the index in M0[7:0]. A `v_mov_b32` is translated, with an indexed
/// source (the compiler's dynamic read of a register array: a choice among the registers the index may name), an
/// indexed destination (its dynamic store: a write to each register the index may name, the one it does name taking
/// it), or both.
fn indexed(em: &mut Em, i: &Inst, mode: u8) -> Result<()> {
    if mode & scalar::M0_MODE != 0 {
        return scalar::indexed_at_run_time(em, i, mode);
    }
    let ("v_mov_b32", Operand::V(base), None, None) = (i.name, i.dst, i.mods.dpp, i.mods.sdwa) else {
        return indexed_any(em, i, mode);
    };
    if mode & !9 != 0 || mode == 0 {
        // Other operands, or those indexed known only at run time.
        return indexed_any(em, i, mode);
    }
    let idx = em.t();
    em.line(format!("and.b32 {idx}, %s{M0}, 0xFF"));
    let vals: Vec<String> = match (mode & 1, i.src[0]) {
        (1, Operand::V(from)) => (0..em.halves)
            .map(|h| {
                let v = em.t();
                pick_indexed(em, &idx, &v, from, from, h);
                v
            })
            .collect(),
        // A source that is not a VGPR is read as it is (null: 0); the ISA indexes VGPRs only.
        _ => (0..em.halves).map(|h| src32(em, i.src[0], h, Ty::B32)).collect::<Result<_>>()?,
    };
    if mode & 8 == 0 {
        for (h, v) in vals.iter().enumerate() {
            let e = em.exec(h);
            put_vector(em, Operand::V(base), h, v, Ty::B32, &e)?;
        }
        return Ok(());
    }
    for k in base..indexed_end(base, em.vgprs) {
        let hit = em.p();
        em.line(format!("setp.eq.u32 {hit}, {idx}, {}", k - base));
        for (h, v) in vals.iter().enumerate() {
            let (e, p) = (em.exec(h), em.p());
            em.line(format!("and.pred {p}, {hit}, {e}"));
            put_vector(em, Operand::V(k), h, v, Ty::B32, &p)?;
        }
    }
    Ok(())
}

/// The end of the register file an indexed operand at register `r` may reach: the AGPRs' for an AGPR, else the
/// kernel's `vgprs` VGPRs (at least `r`).
fn indexed_end(r: u16, vgprs: u16) -> u16 {
    if r >= crate::AGPR_BASE { crate::AGPR_BASE + 256 } else { vgprs.max(r + 1) }
}

/// `v` = half `h` of the register `idx` names, counting from `base`, among those from `first` (`base` or past it)
/// to the end of its file (`indexed_end`); 0 past the end.
fn pick_indexed(em: &mut Em, idx: &str, v: &str, base: u16, first: u16, h: usize) {
    let hit = em.p();
    em.line(format!("mov.b32 {v}, 0"));
    for k in first..indexed_end(base, em.vgprs) {
        let x = em.v(k, h);
        em.line(format!("setp.eq.u32 {hit}, {idx}, {}; @{hit} mov.b32 {v}, {x}", k - first));
    }
}

/// Registers standing for indexed operands: operand k's (sources 0-2, the destination 3) from `INDEXED + 64 k`;
/// above the VGPRs and AGPRs (`AGPR_BASE` + 256).
const INDEXED: u16 = crate::AGPR_BASE + 256;

/// Any other vector instruction with indexed operands (mode bits 1, 2, 4: sources 0-2; 8: the destination; all of
/// them, each by M0 at run time, under `scalar::M0_MODE`): the instruction runs on registers of its own
/// (`INDEXED`), each register of an indexed operand it uses read from the one the index names, among those from
/// it to the end of its file, and a destination's (read first, as lanes it does not write keep their value)
/// written back there.
fn indexed_any(em: &mut Em, i: &Inst, mode: u8) -> Result<()> {
    let may = if mode & scalar::M0_MODE != 0 { 15 } else { mode };
    let mut j = i.clone();
    let mut slots = Vec::new();
    for (k, bit) in [1u8, 2, 4, 8].into_iter().enumerate() {
        let o = if k == 3 { &mut j.dst } else { &mut j.src[k] };
        if may & bit != 0
            && let Operand::V(r) = *o
        {
            let at = INDEXED + 64 * k as u16;
            *o = Operand::V(at);
            slots.push((bit, r, at));
        }
    }
    let start = em.body.len();
    em.gpr_idx = None;
    let done = valu(em, &j);
    em.gpr_idx = Some(mode);
    done?;
    em.commit();
    let text = em.body.split_off(start);
    let used = crate::registers(&text);
    let m0 = em.t();
    em.line(format!("and.b32 {m0}, %s{M0}, 0xFF"));
    let mut back = Vec::new();
    for (bit, r, at) in slots {
        let idx = scalar::indexed_operand(em, &m0, bit, mode);
        for w in 0..64 {
            for h in 0..em.halves {
                if !used.contains(&crate::Reg::V(at + w, h as u8)) {
                    continue;
                }
                let v = em.v(at + w, h);
                pick_indexed(em, &idx, &v, r, r + w, h);
                if bit == 8 {
                    back.push((idx.clone(), r + w, h, v));
                }
            }
        }
    }
    em.body.push_str(&text);
    for (idx, first, h, v) in back {
        let hit = em.p();
        for k in first..indexed_end(first, em.vgprs) {
            let to = em.v(k, h);
            em.line(format!("setp.eq.u32 {hit}, {idx}, {}; @{hit} mov.b32 {to}, {v}", k - first));
        }
    }
    Ok(())
}

/// The f32 value (bits) of the OCP FP8 (E4M3) or BF8 (E5M2, `bf8`) byte in the low 8 bits of `b`.
fn from_fp8(em: &mut Em, b: &str, bf8: bool) -> String {
    let d = em.t();
    if bf8 {
        // E5M2 is the high byte of an f16.
        em.line(format!("shl.b32 {d}, {b}, 8; {{ .reg .b16 %h; cvt.u16.u32 %h, {d}; cvt.f32.f16 {d}, %h; }}"));
        return d;
    }
    let (a, s, p) = (em.t(), em.t(), em.p());
    em.line(format!("and.b32 {a}, {b}, 0x7F; shl.b32 {d}, {a}, 20; add.u32 {d}, {d}, 0x3C000000"));
    em.line(format!("and.b32 {s}, {b}, 7; cvt.rn.f32.u32 {s}, {s}; mul.f32 {s}, {s}, 0f3B000000"));
    em.line(format!("setp.lt.u32 {p}, {a}, 8; selp.b32 {d}, {s}, {d}, {p}"));
    em.line(format!("setp.eq.u32 {p}, {a}, 0x7F; selp.b32 {d}, 0x7FC00000, {d}, {p}"));
    em.line(format!("and.b32 {s}, {b}, 0x80; shl.b32 {s}, {s}, 24; or.b32 {d}, {d}, {s}"));
    d
}

/// The OCP FP8 (E4M3) or BF8 (E5M2, `bf8`) byte of the f32 `x`, rounded to nearest even, as gfx950 converts
/// (ROCm's model of it, amd_hip_ocp_host.hpp): out of range and infinities are NaN (0x7F) in FP8, which has no
/// infinity, and saturate to the largest finite value (0x7B) in BF8, whose NaN is 0x7E. One function of the module.
fn to_fp8(em: &mut Em, x: &str, bf8: bool) -> String {
    let name = if bf8 { "zlocm_to_bf8" } else { "zlocm_to_fp8" };
    let out = em.outline(name, &[x.to_string()], None, false, |em| {
        let x = em.v(0, 0);
        Ok(vec![to_fp8_inline(em, &x, bf8)])
    });
    let r = out.expect("the conversion has no failure").remove(0);
    if !bf8 {
        fp8_overflow(em, &r, x, None, 0x7F);
    }
    r
}

/// MODE.FP16_OVFL in a conversion to FP8 (E4M3), whose code `r` (in the low byte) was made from the f32 bits `x`
/// (scaled by the E8M0 `field`, if any): set, an infinity or a value past the largest becomes the largest, 0x7E
/// with its sign, where it is NaN clear (CDNA 4 ISA 7.3, "CVT_*FP8_F32 and CVT*_BF8_F32 FP16_OVFL rule"). BF8
/// saturates either way in ROCm's model of gfx950 (amd_hip_ocp_host.hpp, `inf<E5M2, true>`), which zlocm follows.
/// gfx1250's E5M3 (`mag` 0xFF, no sign) likewise: 0xFF (NaN) or, with FP16_OVFL, 0xFE (CDNA 5 ISA 7.12: "convert
/// F32 into E5M3, with FP16_OVFL controlling overflow behavior").
pub(crate) fn fp8_overflow(em: &mut Em, r: &str, x: &str, field: Option<&str>, mag: u32) {
    let on = scalar::mode_is(em, 1 << 23, 1 << 23);
    if on == "0" {
        return;
    }
    let (t, p, q) = (em.t(), em.p(), em.p());
    em.line(format!("and.b32 {t}, {r}, {mag:#x}; setp.eq.u32 {p}, {t}, {mag:#x}"));
    em.line(format!("and.b32 {t}, {x}, 0x7FFFFFFF; setp.le.u32 {q}, {t}, 0x7F800000; and.pred {p}, {p}, {q}"));
    if let Some(f) = field {
        em.line(format!("setp.ne.u32 {q}, {f}, 255; and.pred {p}, {p}, {q}"));
    }
    if on != "1" {
        em.line(format!("and.pred {p}, {p}, {on}"));
    }
    em.line(format!("@{p} xor.b32 {r}, {r}, 1"));
}

fn to_fp8_inline(em: &mut Em, x: &str, bf8: bool) -> String {
    let (rebias, shift, normal, scale, max, over, nan) = if bf8 {
        (0x3800_0000u32, 21, 0x3880_0000u32, "0f47800000", 0x7B, 0x7B, 0x7E)
    } else {
        (0x3C00_0000, 20, 0x3C80_0000, "0f44000000", 0x7E, 0x7F, 0x7F)
    };
    let (a, s, r, l, p) = (em.t(), em.t(), em.t(), em.t(), em.p());
    em.line(format!("and.b32 {a}, {x}, 0x7FFFFFFF; mul.f32 {s}, {a}, {scale}; cvt.rni.u32.f32 {s}, {s}"));
    em.line(format!(
        "sub.u32 {r}, {a}, {rebias}; shr.u32 {l}, {r}, {shift}; and.b32 {l}, {l}, 1; add.u32 {r}, {r}, {}; add.u32 {r}, {r}, {l}; shr.u32 {r}, {r}, {shift}",
        (1u32 << (shift - 1)) - 1
    ));
    em.line(format!("setp.lt.u32 {p}, {a}, {normal}; selp.b32 {r}, {s}, {r}, {p}"));
    em.line(format!("setp.gt.u32 {p}, {r}, {max}; selp.b32 {r}, {over}, {r}, {p}"));
    em.line(format!("setp.gt.u32 {p}, {a}, 0x7F800000; selp.b32 {r}, {nan}, {r}, {p}"));
    em.line(format!("shr.u32 {s}, {x}, 24; and.b32 {s}, {s}, 0x80; or.b32 {r}, {r}, {s}"));
    r
}

/// The power of two the f32 scale `s` of a `scalef32` conversion stands for: its exponent alone (2^-127 for
/// exponent 0, NaN for 255).
fn scale_factor(em: &mut Em, s: &str) -> String {
    let (f, p) = (em.t(), em.p());
    em.line(format!("and.b32 {f}, {s}, 0x7F800000; setp.eq.u32 {p}, {f}, 0; @{p} mov.b32 {f}, 0x00400000"));
    em.line(format!("setp.eq.u32 {p}, {f}, 0x7F800000; @{p} mov.b32 {f}, 0x7FC00000"));
    f
}

/// `x` divided by the scale factor `s`, with the sign of a NaN, which div drops (`s` is positive).
fn divide(em: &mut Em, x: &str, s: &str) -> String {
    let (q, sign) = (em.t(), em.t());
    em.line(format!("div.rn.f32 {q}, {x}, {s}; and.b32 {sign}, {x}, 0x80000000; or.b32 {q}, {q}, {sign}"));
    q
}

/// The 16-bit float half (`hi`) of `v` as f32: bf16 or f16, an f16 NaN with its sign (which cvt drops) when
/// `nan_sign`.
fn half_f32(em: &mut Em, v: &str, hi: bool, bf16: bool, nan_sign: bool) -> String {
    let f = em.t();
    if bf16 {
        let op = if hi { "and.b32" } else { "shl.b32" };
        em.line(format!("{op} {f}, {v}, {}", if hi { "0xFFFF0000" } else { "16" }));
        return f;
    }
    let sign = nan_sign.then(|| em.t());
    em.line(format!(
        "{{ .reg .b16 %l, %h; mov.b32 {{%l, %h}}, {v}; cvt.f32.f16 {f}, {}; }}",
        if hi { "%h" } else { "%l" }
    ));
    match sign {
        Some(sign) if hi => em.line(format!("and.b32 {sign}, {v}, 0x80000000; or.b32 {f}, {f}, {sign}")),
        Some(sign) => {
            em.line(format!("shl.b32 {sign}, {v}, 16; and.b32 {sign}, {sign}, 0x80000000; or.b32 {f}, {f}, {sign}"))
        }
        None => {}
    }
    f
}

/// Conversions between f32/f16/bf16 and the OCP 8-bit floats. Sources pick their byte (or 16-bit word of two
/// bytes) with SDWA, or in VOP3 with `op_sel`; packing into 8-bit floats writes the word `op_sel[3]` picks and
/// keeps the other. The `scalef32` forms scale by 2^e, e the exponent of their f32 scale operand (the last; an
/// exponent of 255 is a NaN scale): conversions from 8-bit floats multiply by it, conversions to them divide.
/// DPP reads src0 from another lane and masks the write; CDNA4 limits DPP to row_newbcast for 64-bit input data
/// only, so gfx950's v_cvt_pk_f32_fp8/bf8 (a 32-bit input) take every DPP control.
fn fp8(em: &mut Em, i: &Inst) -> Result<()> {
    let bf8 = i.name.contains("bf8");
    let vop3 = i.format == Format::Vop3;
    let Operand::V(d) = i.dst else { return unsupported("fp8 destination") };
    for h in 0..em.halves {
        let e = em.exec(h);
        // The source shifted to its selected byte (`unit` 8) or word (16).
        let picked = |em: &mut Em, unit: u32, sel: u32| -> Result<String> {
            let v = vsrc(em, i, 0, h, Ty::B32)?;
            if !vop3 || sel == 0 {
                return Ok(v);
            }
            let t = em.t();
            em.line(format!("shr.u32 {t}, {v}, {}", unit * sel));
            Ok(t)
        };
        let byte = |em: &mut Em, v: &str, k: u32| {
            let t = em.t();
            em.line(format!("bfe.u32 {t}, {v}, {}, 8", 8 * k));
            t
        };
        let factor = |em: &mut Em, k: usize| -> Result<String> {
            let s = vsrc(em, i, k, h, Ty::B32)?;
            Ok(scale_factor(em, &s))
        };
        let scale = |em: &mut Em, f: String| -> Result<String> {
            if !i.name.contains("scalef32") {
                return Ok(f);
            }
            let s = factor(em, 1)?;
            em.line(format!("mul.f32 {f}, {f}, {s}"));
            Ok(f)
        };
        // The two 8-bit floats of the word op_sel[0] picks, as scaled f32s.
        let pair = |em: &mut Em| -> Result<Vec<String>> {
            let v = picked(em, 16, (i.mods.op_sel & 1) as u32)?;
            let mut out = Vec::new();
            for k in 0..2 {
                let b = byte(em, &v, k);
                let f = from_fp8(em, &b, bf8);
                out.push(scale(em, f)?);
            }
            Ok(out)
        };
        // Two bytes into the word op_sel[3] picks of the destination, the other word kept.
        let pack = |em: &mut Em, bx: &str, by: &str| -> Result<()> {
            let cur = src(em, i.dst, h, Ty::B32)?;
            let r = em.t();
            em.line(format!(
                "bfi.b32 {by}, {by}, {bx}, 8, 8; bfi.b32 {r}, {by}, {cur}, {}, 16",
                if i.mods.op_sel >> 3 & 1 == 1 { 16 } else { 0 }
            ));
            convert::put(em, i, i.dst, h, &r, Ty::B32, &e)
        };
        match i.name {
            "v_cvt_f32_fp8" | "v_cvt_f32_bf8" | "v_cvt_scalef32_f32_fp8" | "v_cvt_scalef32_f32_bf8" => {
                let v = picked(em, 8, convert::src_byte(em, i))?;
                let b = byte(em, &v, 0);
                let f = from_fp8(em, &b, bf8);
                let f = scale(em, f)?;
                convert::put(em, i, i.dst, h, &f, Ty::F32, &e)?;
            }
            "v_cvt_pk_f32_fp8" | "v_cvt_pk_f32_bf8" | "v_cvt_scalef32_pk_f32_fp8" | "v_cvt_scalef32_pk_f32_bf8" => {
                let out = pair(em)?;
                for (k, f) in out.iter().enumerate() {
                    convert::put(em, i, Operand::V(d + k as u16), h, f, Ty::F32, &e)?;
                }
            }
            "v_cvt_scalef32_pk_f16_fp8"
            | "v_cvt_scalef32_pk_f16_bf8"
            | "v_cvt_scalef32_pk_bf16_fp8"
            | "v_cvt_scalef32_pk_bf16_bf8" => {
                let out = pair(em)?;
                let r = em.t();
                let ty = if i.name.contains("_pk_bf16_") { "bf16x2" } else { "f16x2" };
                em.line(format!("cvt.rn.{ty}.f32 {r}, {}, {}", out[1], out[0]));
                convert::put(em, i, i.dst, h, &r, Ty::B32, &e)?;
            }
            "v_cvt_pk_fp8_f32" | "v_cvt_pk_bf8_f32" | "v_cvt_scalef32_pk_fp8_f32" | "v_cvt_scalef32_pk_bf8_f32" => {
                let (mut x, mut y) = (convert::signed_f32(em, i, 0, h)?, convert::signed_f32(em, i, 1, h)?);
                if i.name.contains("scalef32") {
                    let s = factor(em, 2)?;
                    (x, y) = (divide(em, &x, &s), divide(em, &y, &s));
                }
                let (bx, by) = (to_fp8(em, &x, bf8), to_fp8(em, &y, bf8));
                pack(em, &bx, &by)?;
            }
            "v_cvt_scalef32_pk_fp8_f16"
            | "v_cvt_scalef32_pk_bf8_f16"
            | "v_cvt_scalef32_pk_fp8_bf16"
            | "v_cvt_scalef32_pk_bf8_bf16" => {
                let v = vsrc(em, i, 0, h, Ty::B32)?;
                let v = convert::half_mods(em, i, v);
                let bf16 = i.name.ends_with("bf16");
                let s = factor(em, 1)?;
                let (x, y) = (half_f32(em, &v, false, bf16, true), half_f32(em, &v, true, bf16, true));
                let (x, y) = (divide(em, &x, &s), divide(em, &y, &s));
                let (bx, by) = (to_fp8(em, &x, bf8), to_fp8(em, &y, bf8));
                pack(em, &bx, &by)?;
            }
            _ => return unsupported("vector instruction"),
        }
    }
    Ok(())
}

/// The f32 value of the OCP E2M1 (FP4) code in the low 4 bits of `c`: its magnitude bits moved to f32's exponent,
/// times 2^126 (subnormal 0.5 included).
fn from_fp4(em: &mut Em, c: &str) -> String {
    let (f, s) = (em.t(), em.t());
    em.line(format!("and.b32 {f}, {c}, 7; shl.b32 {f}, {f}, 22; mul.rn.f32 {f}, {f}, 0f7E800000"));
    em.line(format!("and.b32 {s}, {c}, 8; shl.b32 {s}, {s}, 28; or.b32 {f}, {f}, {s}"));
    f
}

/// The E2M1 code of the f32 `x`, rounded to nearest even and saturated (to 6): the magnitude counts the boundaries
/// it is past (ties to the even code: 0.25 to 0, 0.75 to 1, 1.25 to 1, 1.75 to 2, 2.5 to 2, 3.5 to 4, 5 to 4). A NaN
/// is the largest magnitude (7), with its sign, as in ROCm's model (amd_hip_ocp_host.hpp, E2M1 `nan()`).
fn to_fp4(em: &mut Em, x: &str) -> String {
    let (a, c, k, p) = (em.t(), em.t(), em.t(), em.p());
    em.line(format!("abs.f32 {a}, {x}; mov.b32 {c}, 0"));
    for (bound, at) in [
        ("0f3E800000", "gt"),
        ("0f3F400000", "ge"),
        ("0f3FA00000", "gt"),
        ("0f3FE00000", "ge"),
        ("0f40200000", "gt"),
        ("0f40600000", "ge"),
        ("0f40A00000", "gt"),
    ] {
        em.line(format!("setp.{at}.f32 {p}, {a}, {bound}; selp.u32 {k}, 1, 0, {p}; add.u32 {c}, {c}, {k}"));
    }
    em.line(format!("setp.nan.f32 {p}, {x}, {x}; @{p} mov.b32 {c}, 7"));
    em.line(format!("shr.u32 {k}, {x}, 28; and.b32 {k}, {k}, 8; or.b32 {c}, {c}, {k}"));
    c
}

/// gfx950's scaled conversions between f32/f16/bf16 pairs and two E2M1 (FP4) values in a byte, the scale an f32
/// whose exponent alone counts (as `fp8`'s): to FP4 the values are divided by it and the byte is the one
/// op_sel[2] | op_sel[3] << 1 picks of the destination (the others kept); from FP4 the byte op_sel[1:0] picks of
/// the source is multiplied by it.
fn fp4(em: &mut Em, i: &Inst) -> Result<()> {
    let Operand::V(d) = i.dst else { return unsupported("fp4 destination") };
    for h in 0..em.halves {
        let e = em.exec(h);
        let factor = |em: &mut Em, k: usize| -> Result<String> {
            let s = vsrc(em, i, k, h, Ty::B32)?;
            Ok(scale_factor(em, &s))
        };
        if i.name.starts_with("v_cvt_scalef32_pk_fp4_") {
            let (x, y, s) = if i.name.ends_with("_f32") {
                (convert::signed_f32(em, i, 0, h)?, convert::signed_f32(em, i, 1, h)?, factor(em, 2)?)
            } else {
                let v = vsrc(em, i, 0, h, Ty::B32)?;
                let v = convert::half_mods(em, i, v);
                let bf16 = i.name.ends_with("bf16");
                (half_f32(em, &v, false, bf16, true), half_f32(em, &v, true, bf16, true), factor(em, 1)?)
            };
            let (x, y) = (divide(em, &x, &s), divide(em, &y, &s));
            let (cx, cy) = (to_fp4(em, &x), to_fp4(em, &y));
            let at = 8 * (i.mods.op_sel >> 2 & 3) as u32;
            let cur = src(em, i.dst, h, Ty::B32)?;
            let r = em.t();
            em.line(format!("bfi.b32 {cy}, {cy}, {cx}, 4, 4; bfi.b32 {r}, {cy}, {cur}, {at}, 8"));
            put_vector(em, i.dst, h, &r, Ty::B32, &e)?;
            continue;
        }
        let v = vsrc(em, i, 0, h, Ty::B32)?;
        let s = factor(em, 1)?;
        let byte = em.t();
        em.line(format!("bfe.u32 {byte}, {v}, {}, 8", 8 * (i.mods.op_sel & 3) as u32));
        let mut out = Vec::new();
        for k in 0..2 {
            let c = em.t();
            em.line(format!("shr.u32 {c}, {byte}, {}", 4 * k));
            let f = from_fp4(em, &c);
            em.line(format!("mul.f32 {f}, {f}, {s}"));
            out.push(f);
        }
        match i.name {
            "v_cvt_scalef32_pk_f32_fp4" => {
                for (k, f) in out.iter().enumerate() {
                    put_vector(em, Operand::V(d + k as u16), h, f, Ty::F32, &e)?;
                }
            }
            "v_cvt_scalef32_pk_f16_fp4" | "v_cvt_scalef32_pk_bf16_fp4" => {
                let r = em.t();
                let ty = if i.name.contains("bf16") { "bf16x2" } else { "f16x2" };
                em.line(format!("cvt.rn.{ty}.f32 {r}, {}, {}", out[1], out[0]));
                put_vector(em, i.dst, h, &r, Ty::B32, &e)?;
            }
            _ => return unsupported("vector instruction"),
        }
    }
    Ok(())
}

fn cndmask(em: &mut Em, i: &Inst) -> Result<()> {
    let mask = match i.format {
        Format::Vop3 => match i.src[2] {
            Operand::S(n) => n,
            o => return unsupported(format!("cndmask mask {o:?}")),
        },
        _ => VCC,
    };
    for h in 0..em.halves {
        let a = vsrc(em, i, 0, h, Ty::B32)?;
        let a = modify(em, i, 0, a, Ty::F32);
        let b = vsrc(em, i, 1, h, Ty::B32)?;
        let b = modify(em, i, 1, b, Ty::F32);
        let (m, d) = (em.bit(mask, h), em.t());
        em.line(format!("selp.b32 {d}, {b}, {a}, {m}"));
        let e = em.exec(h);
        vput(em, i, h, &d, Ty::B32, &e)?;
    }
    Ok(())
}

/// Integer add/sub with carry-out (and carry-in for `addc`/`subb`), the carry a lane mask.
fn carry(em: &mut Em, i: &Inst) -> Result<()> {
    let rev = i.name.contains("rev");
    let carry_in = i.name.contains("addc") || i.name.contains("subb");
    let sub = i.name.contains("sub");
    let cin_mask = match (i.format, carry_in) {
        (_, false) => None,
        (Format::Vop3, true) => match i.src[2] {
            Operand::S(n) => Some(n),
            o => return unsupported(format!("carry-in {o:?}")),
        },
        _ => Some(VCC),
    };
    let extended = i.mods.dpp.is_some() || i.mods.sdwa.is_some();
    let mut outs = Vec::new();
    for h in 0..em.halves {
        let (mut a, mut b) = if extended {
            (vsrc(em, i, 0, h, Ty::U32)?, vsrc(em, i, 1, h, Ty::U32)?)
        } else {
            (src32(em, i.src[0], h, Ty::U32)?, src32(em, i.src[1], h, Ty::U32)?)
        };
        if rev {
            std::mem::swap(&mut a, &mut b);
        }
        let (wa, wb, d, c) = (em.d(), em.d(), em.t(), em.p());
        em.line(format!("cvt.u64.u32 {wa}, {a}; cvt.u64.u32 {wb}, {b}"));
        if let Some(m) = cin_mask {
            let (bit, t) = (em.bit(m, h), em.d());
            em.line(format!("selp.u64 {t}, 1, 0, {bit}"));
            // a - b - c = a - (b + c); a + b + c.
            em.line(format!("add.u64 {wb}, {wb}, {t}"));
            if !sub {
                em.line(format!("add.u64 {wa}, {wa}, {t}; sub.u64 {wb}, {wb}, {t}"));
            }
        }
        if sub {
            em.line(format!("setp.gt.u64 {c}, {wb}, {wa}; sub.u64 {wa}, {wa}, {wb}"));
        } else {
            em.line(format!("add.u64 {wa}, {wa}, {wb}; setp.gt.u64 {c}, {wa}, 0xFFFFFFFF"));
        }
        em.line(format!("cvt.u32.u64 {d}, {wa}"));
        // Clamp saturates in the unsigned 32-bit domain (CDNA4 ISA: "Supports saturation"); the carry is kept.
        if i.mods.clamp && i.format == Format::Vop3 || i.mods.sdwa.is_some_and(|w| w >> 13 & 1 == 1) {
            em.line(format!("@{c} mov.b32 {d}, {}", if sub { 0 } else { u32::MAX }));
        }
        let e = em.exec(h);
        if extended {
            vput(em, i, h, &d, Ty::U32, &e)?;
        } else {
            put_vector(em, i.dst, h, &d, Ty::U32, &e)?;
        }
        let q = em.p();
        em.line(format!("and.pred {q}, {c}, {e}"));
        outs.push(q);
    }
    em.put_mask(i.sdst, &outs)
}

/// `v_mad_u64_u32` / `v_mad_i64_i32`: 64-bit `src0 * src1 + src2`, the carry a lane mask.
fn mad64(em: &mut Em, i: &Inst) -> Result<()> {
    let signed = i.name == "v_mad_i64_i32";
    let mut outs = Vec::new();
    for h in 0..em.halves {
        let a = src32(em, i.src[0], h, Ty::U32)?;
        let b = src32(em, i.src[1], h, Ty::U32)?;
        let c = src64(em, i.src[2], h, Ty::U64)?;
        let (d, p) = (em.d(), em.p());
        let w = if signed { "s32" } else { "u32" };
        em.line(format!("mul.wide.{w} {d}, {a}, {b}; add.u64 {d}, {d}, {c}; setp.lt.u64 {p}, {d}, {c}"));
        let e = em.exec(h);
        put_vector(em, i.dst, h, &d, Ty::U64, &e)?;
        let q = em.p();
        em.line(format!("and.pred {q}, {p}, {e}"));
        outs.push(q);
    }
    if i.sdst == Operand::None { Ok(()) } else { em.put_mask(i.sdst, &outs) }
}

fn readlane(em: &mut Em, i: &Inst) -> Result<()> {
    let r = em.t();
    let vals: Vec<String> = (0..em.halves).map(|h| src32(em, i.src[0], h, Ty::B32)).collect::<Result<_>>()?;
    let (lane, t) = (em.t(), em.t());
    if i.name == "v_readfirstlane_b32" {
        // The first active lane; lane 0 when none is.
        let p = em.p();
        em.line(format!("brev.b32 {t}, %s{EXEC}; bfind.shiftamt.u32 {lane}, {t}; setp.eq.u32 {p}, %s{EXEC}, 0"));
        em.line(format!(
            "brev.b32 {t}, %s{}; bfind.shiftamt.u32 {t}, {t}; add.u32 {t}, {t}, 32; @{p} mov.b32 {lane}, {t}",
            EXEC + 1
        ));
        em.line(format!("setp.gt.u32 {p}, {lane}, {}; @{p} mov.b32 {lane}, 0", 32 * em.halves - 1));
    } else if let Operand::Int(n) = i.src[1] {
        // A lane known now: one shuffle, of its half.
        let n = n as usize % (32 * em.halves);
        em.line(format!("shfl.sync.idx.b32 {r}, {}, {}, 31, 0xffffffff", vals[n / 32], n % 32));
        return put_scalar(em, i.dst, &r, Ty::B32);
    } else {
        let s = src32(em, i.src[1], 0, Ty::U32)?;
        em.line(format!("and.b32 {lane}, {s}, {}", 32 * em.halves - 1));
    }
    let a = gather(em, &vals, &lane);
    em.line(format!("mov.b32 {r}, {a}"));
    put_scalar(em, i.dst, &r, Ty::B32)
}

fn writelane(em: &mut Em, i: &Inst) -> Result<()> {
    let v = src32(em, i.src[0], 0, Ty::B32)?;
    let s = src32(em, i.src[1], 0, Ty::U32)?;
    let lane = em.t();
    em.line(format!("and.b32 {lane}, {s}, {}", 32 * em.halves - 1));
    for h in 0..em.halves {
        let p = em.p();
        em.line(format!(
            "sub.u32 {lane}, {lane}, {}; setp.eq.u32 {p}, {lane}, %lane; add.u32 {lane}, {lane}, {}",
            32 * h,
            32 * h
        ));
        put_vector(em, i.dst, h, &v, Ty::B32, &p)?;
    }
    Ok(())
}

fn compare(em: &mut Em, i: &Inst) -> Result<()> {
    let name = i.name.strip_prefix("v_cmpx_").or_else(|| i.name.strip_prefix("v_cmp_")).unwrap();
    let exec_too = i.name.starts_with("v_cmpx_");
    let (op, ty) = name.rsplit_once('_').ok_or_else(|| Error::Unsupported("compare".into()))?;
    // (PTX type compared, source type, 16-bit extraction)
    let (pty, src_ty, narrow) = match ty {
        "f32" => ("f32", Ty::F32, ""),
        "f64" => ("f64", Ty::F64, ""),
        "i32" => ("s32", Ty::I32, ""),
        "u32" => ("u32", Ty::U32, ""),
        "i64" => ("s64", Ty::I64, ""),
        "u64" => ("u64", Ty::U64, ""),
        "i16" => ("s32", Ty::I32, "bfe.s32 $d, $0, 0, 16"),
        "u16" => ("u32", Ty::U32, "and.b32 $d, $0, 0xFFFF"),
        "f16" => ("f32", Ty::F16, "{ .reg .b16 %h; cvt.u16.u32 %h, $0; cvt.f32.f16 $d, %h; }"),
        _ => return unsupported(format!("{ty} compare")),
    };
    let float = src_ty.float();
    let cmp = match (op, float) {
        ("lt", _) => "lt",
        ("eq", _) => "eq",
        ("le", _) => "le",
        ("gt", _) => "gt",
        ("ge", _) => "ge",
        ("ne", false) | ("lg", _) => "ne",
        ("o", true) => "num",
        ("u", true) => "nan",
        ("nge", true) => "ltu",
        ("nlg", true) => "equ",
        ("ngt", true) => "leu",
        ("nle", true) => "gtu",
        ("neq", true) => "neu",
        ("nlt", true) => "geu",
        ("f" | "t" | "tru", _) => "",
        ("class", true) => "class",
        _ => return unsupported("compare"),
    };
    let dst = match i.mods.sdwa {
        Some(w) if w >> 15 & 1 == 1 => Operand::S((w >> 8 & 0x7f) as u8),
        _ => i.dst,
    };
    let mut outs = Vec::new();
    for h in 0..em.halves {
        let p = em.p();
        if cmp.is_empty() {
            em.line(format!("setp.{}.u32 {p}, 0, 0", if op == "f" { "ne" } else { "eq" }));
        } else if cmp == "class" {
            let a = vsrc(em, i, 0, h, src_ty)?;
            let m = vsrc(em, i, 1, h, Ty::U32)?;
            class(em, &a, &m, src_ty, &p);
        } else {
            let mut v = Vec::new();
            for k in 0..2 {
                let x = vsrc(em, i, k, h, src_ty)?;
                v.push(if narrow.is_empty() {
                    x
                } else {
                    let d = em.t();
                    let text = fill(em, narrow, &Fill { srcs: &[x], d: &d, cur: None, imm: 0, lt: ("", "") });
                    em.line(text);
                    d
                });
            }
            em.line(format!("setp.{cmp}.{pty} {p}, {}, {}", v[0], v[1]));
        }
        let e = em.exec(h);
        em.line(format!("and.pred {p}, {p}, {e}"));
        outs.push(p);
    }
    em.put_mask(dst, &outs)?;
    if exec_too {
        em.put_mask(Operand::S(EXEC), &outs)?;
    }
    Ok(())
}

/// `v_cmp_class`: whether `a`'s class is one of the mask's (bit 0 signaling NaN, 1 quiet NaN, 2 -inf, 3 -normal,
/// 4 -denormal, 5 -0, 6 +0, 7 +denormal, 8 +normal, 9 +inf).
fn class(em: &mut Em, a: &str, mask: &str, ty: Ty, out: &str) {
    let (e, quiet, k) = (em.t(), em.t(), em.t());
    let (s, z, p, q, pq) = (em.p(), em.p(), em.p(), em.p(), em.p());
    let max = if ty.wide() {
        let (m, lo, hi) = (em.d(), em.t(), em.t());
        em.line(format!("mov.b64 {{{lo}, {hi}}}, {a}; shl.b64 {m}, {a}, 12; setp.eq.u64 {z}, {m}, 0"));
        em.line(format!(
            "shr.u64 {m}, {m}, 63; cvt.u32.u64 {quiet}, {m}; bfe.u32 {e}, {hi}, 20, 11; setp.lt.s32 {s}, {hi}, 0"
        ));
        0x7ff
    } else if ty == Ty::F16 {
        let (m, x) = (em.t(), em.t());
        em.line(format!("and.b32 {x}, {a}, 0xFFFF; and.b32 {m}, {x}, 0x3FF; setp.eq.u32 {z}, {m}, 0"));
        em.line(format!("bfe.u32 {quiet}, {x}, 9, 1; bfe.u32 {e}, {x}, 10, 5; setp.ge.u32 {s}, {x}, 0x8000"));
        0x1f
    } else {
        let (m, x) = (em.t(), em.t());
        em.line(format!("mov.b32 {x}, {a}; and.b32 {m}, {x}, 0x7FFFFF; setp.eq.u32 {z}, {m}, 0"));
        em.line(format!("bfe.u32 {quiet}, {x}, 22, 1; bfe.u32 {e}, {x}, 23, 8; setp.lt.s32 {s}, {x}, 0"));
        0xff
    };
    em.line(format!("selp.u32 {k}, 3, 8, {s}"));
    em.line(format!(
        "setp.eq.u32 {p}, {e}, 0; @{p} selp.u32 {k}, 4, 7, {s}; and.pred {q}, {p}, {z}; @{q} selp.u32 {k}, 5, 6, {s}"
    ));
    em.line(format!("setp.eq.u32 {p}, {e}, {max}; @{p} selp.u32 {k}, 2, 9, {s}"));
    em.line(format!("and.pred {q}, {p}, !{z}; setp.ne.u32 {pq}, {quiet}, 0; @{q} selp.u32 {k}, 1, 0, {pq}"));
    em.line(format!("shr.b32 {k}, {mask}, {k}; and.b32 {k}, {k}, 1; setp.ne.u32 {out}, {k}, 0"));
}

/// `v_perm_b32`: byte `k` of the result is chosen by byte `k` of src2 from the bytes of `{src0, src1}` (0-3 src1,
/// 4-7 src0); 8-11 replicate a sign bit (src1 bit 15, 31, src0 bit 15, 31), 12 is 0x00 and above is 0xFF.
fn perm(em: &mut Em, i: &Inst) -> Result<()> {
    for h in 0..em.halves {
        let a = vsrc(em, i, 0, h, Ty::B32)?;
        let b = src32(em, i.src[1], h, Ty::B32)?;
        let c = src32(em, i.src[2], h, Ty::B32)?;
        let (d, sel, byte, sign, p) = (em.t(), em.t(), em.t(), em.t(), em.p());
        em.line(format!("mov.b32 {d}, 0"));
        for k in 0..4 {
            em.line(format!("bfe.u32 {sel}, {c}, {}, 8; and.b32 {byte}, {sel}, 7; prmt.b32 {byte}, {b}, {a}, {byte}; and.b32 {byte}, {byte}, 0xFF", 8 * k));
            // Sign replication: bit 15 or 31 of src1 (8, 9) or src0 (10, 11).
            em.line(format!("setp.ge.u32 {p}, {sel}, 10; selp.b32 {sign}, {a}, {b}, {p}; and.b32 {byte}, {sel}, 1; shl.b32 {byte}, {byte}, 4; add.u32 {byte}, {byte}, 15; shr.u32 {sign}, {sign}, {byte}; and.b32 {sign}, {sign}, 1; mul.lo.u32 {sign}, {sign}, 0xFF"));
            em.line(format!("bfe.u32 {sel}, {c}, {}, 8; and.b32 {byte}, {sel}, 7; prmt.b32 {byte}, {b}, {a}, {byte}; and.b32 {byte}, {byte}, 0xFF", 8 * k));
            em.line(format!("setp.ge.u32 {p}, {sel}, 8; @{p} mov.b32 {byte}, {sign}; setp.eq.u32 {p}, {sel}, 12; @{p} mov.b32 {byte}, 0; setp.gt.u32 {p}, {sel}, 12; @{p} mov.b32 {byte}, 0xFF"));
            em.line(format!("shl.b32 {byte}, {byte}, {}; or.b32 {d}, {d}, {byte}", 8 * k));
        }
        let e = em.exec(h);
        vput(em, i, h, &d, Ty::B32, &e)?;
    }
    Ok(())
}

/// VOP3P instructions. Packed ops compute a low and a high result: `op_sel` picks each source's half (dword
/// for 32-bit ops) for the low one and `op_sel_hi` for the high one, `neg`/`neg_hi` negate float sources.
fn packed(em: &mut Em, i: &Inst) -> Result<()> {
    if i.name.starts_with("v_fma_mix") {
        return fma_mix(em, i);
    }
    // (sources, element type, template computing one element, 32-bit elements)
    let (n, ty, op, wide): (usize, Ty, &str, bool) = match i.name {
        "v_pk_fma_f32" => (3, Ty::F32, "fma.rn.f32 $d, $0, $1, $2", true),
        "v_pk_mul_f32" => (2, Ty::F32, "mul.rn.f32 $d, $0, $1", true),
        "v_pk_add_f32" => (2, Ty::F32, "add.rn.f32 $d, $0, $1", true),
        "v_pk_mov_b32" => (2, Ty::B32, "mov.b32 $d, $0", true),
        name => {
            let scalar = match name {
                "v_pk_add_f16" => "v_add_f16",
                "v_pk_mul_f16" => "v_mul_f16",
                "v_pk_max_f16" => "v_max_f16",
                "v_pk_min_f16" => "v_min_f16",
                "v_pk_fma_f16" => "v_pk_fma_f16",
                "v_pk_add_u16" | "v_pk_add_i16" => "v_add_u16",
                "v_pk_sub_u16" | "v_pk_sub_i16" => "v_sub_u16",
                "v_pk_mul_lo_u16" => "v_mul_lo_u16",
                "v_pk_mad_u16" | "v_pk_mad_i16" => "v_mad_u16",
                "v_pk_lshlrev_b16" => "v_lshlrev_b16",
                "v_pk_lshrrev_b16" => "v_lshrrev_b16",
                "v_pk_ashrrev_i16" => "v_ashrrev_i16",
                "v_pk_max_u16" => "v_max_u16",
                "v_pk_min_u16" => "v_min_u16",
                "v_pk_max_i16" => "v_max_i16",
                "v_pk_min_i16" => "v_min_i16",
                _ => return unsupported("packed instruction"),
            };
            const FMA16: &str = "{ .reg .b16 %a, %b, %c; cvt.u16.u32 %a, $0; cvt.u16.u32 %b, $1; cvt.u16.u32 %c, $2; fma.rn.f16 %a, %a, %b, %c; cvt.u32.u16 $d, %a; }";
            let (sig, t) = if scalar == "v_pk_fma_f16" {
                ("f16 f16 f16 -> b32", FMA16)
            } else {
                let r = VALU.iter().find(|r| r.0 == scalar).unwrap();
                (r.1, r.2)
            };
            let (tys, _) = signature(sig);
            (tys.len(), tys[0], t, false)
        }
    };
    let element = match i.name {
        "v_pk_max_f16" => "v_max_f16",
        "v_pk_min_f16" => "v_min_f16",
        n => n,
    };
    let op = template(em, element, op);
    let op = op.as_ref();
    for h in 0..em.halves {
        let mut res = Vec::new();
        for part in 0..2 {
            let mut srcs = Vec::new();
            for k in 0..n {
                // v_pk_mov_b32: both selects are in op_sel (low result src0[op_sel[0]], high src1[op_sel[1]]).
                let sel = if part == 0 || i.name == "v_pk_mov_b32" { i.mods.op_sel } else { i.mods.op_sel_hi } >> k & 1;
                let mut v = if wide {
                    let o = match i.src[k] {
                        Operand::S(r) => Operand::S(r + sel),
                        Operand::V(r) => Operand::V(r + sel as u16),
                        o => o,
                    };
                    src32(em, o, h, ty)?
                } else {
                    let x = src32(em, i.src[k], h, if ty == Ty::F16 { Ty::F16 } else { Ty::B32 })?;
                    let t = em.t();
                    em.line(format!("bfe.u32 {t}, {x}, {}, 16", 16 * sel));
                    t
                };
                let neg = if part == 0 { i.mods.neg } else { i.mods.neg_hi } >> k & 1 == 1;
                if neg && ty.float() {
                    v = float_mods(em, v, ty, false, true);
                }
                srcs.push(v);
            }
            // v_pk_mov_b32 takes the low result from src0 and the high one from src1.
            if i.name == "v_pk_mov_b32" && part == 1 {
                srcs.swap(0, 1);
            }
            let d = em.t();
            let text = fill(em, op, &Fill { srcs: &srcs, d: &d, cur: None, imm: 0, lt: ("", "") });
            em.line(text);
            res.push(d);
        }
        if wide {
            let d = em.d();
            em.line(format!("mov.b64 {d}, {{{}, {}}}", res[0], res[1]));
            let e = em.exec(h);
            put_vector(em, i.dst, h, &d, Ty::B64, &e)?;
        } else {
            let d = em.t();
            em.line(format!("prmt.b32 {d}, {}, {}, 0x5410", res[0], res[1]));
            let e = em.exec(h);
            put_vector(em, i.dst, h, &d, Ty::B32, &e)?;
        }
    }
    Ok(())
}

/// The dot products `v_dot<n>[c]_<result>_<element>`: the sum of the products of the n elements packed in two
/// dwords, onto src2 (or, the `c` forms, onto the destination). Integer forms wrap, or with clamp saturate; the float
/// forms accumulate in f32 by fused multiply-adds, on gfx950 flushing input and output denormals whatever MODE says
/// (CDNA 4 ISA 6.4: "V_DOT2 instructions operating on floating point data do not support denormal and rounding
/// modes. They flush input and output denorms").
fn dot(em: &mut Em, i: &Inst) -> Result<()> {
    let name = i.name.strip_prefix("v_dot").unwrap();
    let (count, rest) = name.split_at(1);
    let n: u32 = count.parse().map_err(|_| Error::Unsupported("dot product".into()))?;
    let acc_dst = rest.starts_with('c');
    let Some((result, elem)) = rest.trim_start_matches('c').trim_start_matches('_').split_once('_') else {
        return unsupported("dot product");
    };
    let bits = 32 / n;
    let signed = elem.starts_with('i');
    for h in 0..em.halves {
        let ty = if result == "f32" { Ty::F32 } else { Ty::B32 };
        let (mut a, mut b) = (vsrc(em, i, 0, h, Ty::B32)?, vsrc(em, i, 1, h, Ty::B32)?);
        if let (Some(w), false, "f16" | "bf16", false) = (i.mods.dpp, i.mods.dpp8, elem, i.format == Format::Vop3p) {
            // DPP abs / neg of a packed source act on both halves, as for v_pk_fmac_f16.
            for (v, k) in [(&mut a, 0), (&mut b, 1)] {
                let (abs, neg) = (w >> (21 + 2 * k) & 1 == 1, w >> (20 + 2 * k) & 1 == 1);
                if abs || neg {
                    let t = em.t();
                    em.line(format!("and.b32 {t}, {v}, {}", if abs { "0x7FFF7FFF" } else { "0xFFFFFFFF" }));
                    em.line(format!("xor.b32 {t}, {t}, {}", if neg { "0x80008000" } else { "0" }));
                    *v = t;
                }
            }
        }
        let c = if acc_dst { src(em, i.dst, h, ty)? } else { src32(em, i.src[2], h, ty)? };
        let d = em.t();
        match elem {
            "f16" | "bf16" => {
                let (x, y) = (em.t(), em.t());
                let flush = em.family == zlocm_isa::Family::Gfx9;
                let ftz = if flush { ".ftz" } else { "" };
                em.line(format!("mov.b32 {d}, {c}"));
                if flush && elem == "f16" {
                    // f16 denormals, normal in f32, flushed by hand (bf16's and the f32 ones by `.ftz`).
                    for v in [&mut a, &mut b] {
                        let (t, m) = (em.t(), em.t());
                        em.line(format!("and.b32 {m}, {v}, 0x7C007C00; mov.b32 {t}, {v}"));
                        for (exp, keep) in [(0x7C00, 0xFFFF8000u32), (0x7C00_0000, 0x8000FFFF)] {
                            let p = em.p();
                            em.line(format!(
                                "and.b32 {x}, {m}, {exp:#x}; setp.eq.u32 {p}, {x}, 0; @{p} and.b32 {t}, {t}, {keep:#x}"
                            ));
                        }
                        *v = t;
                    }
                }
                for k in 0..2 {
                    if elem == "f16" {
                        em.line(format!(
                            "{{ .reg .b16 %x, %y; mov.b32 {{%x, %y}}, {a}; cvt.f32.f16 {x}, {}; mov.b32 {{%x, %y}}, {b}; cvt.f32.f16 {y}, {}; }}",
                            if k == 0 { "%x" } else { "%y" },
                            if k == 0 { "%x" } else { "%y" }
                        ));
                    } else if k == 0 {
                        em.line(format!("shl.b32 {x}, {a}, 16; shl.b32 {y}, {b}, 16"));
                    } else {
                        em.line(format!("and.b32 {x}, {a}, 0xFFFF0000; and.b32 {y}, {b}, 0xFFFF0000"));
                    }
                    em.line(format!("fma.rn{ftz}.f32 {d}, {x}, {y}, {d}"));
                }
            }
            "i8" | "u8" if !i.mods.clamp => {
                let s = if signed { "s32" } else { "u32" };
                em.line(format!("dp4a.{s}.{s} {d}, {a}, {b}, {c}"));
            }
            _ => {
                // In 64 bits, so that clamp can saturate.
                let (sum, x, y, w) = (em.d(), em.t(), em.t(), em.d());
                let ext = if signed { "s" } else { "u" };
                em.line(format!("cvt.{ext}64.{ext}32 {sum}, {c}"));
                for k in 0..n {
                    em.line(format!(
                        "bfe.{ext}32 {x}, {a}, {}, {bits}; bfe.{ext}32 {y}, {b}, {}, {bits}; mul.wide.{ext}32 {w}, {x}, {y}; add.s64 {sum}, {sum}, {w}",
                        k * bits,
                        k * bits
                    ));
                }
                if i.mods.clamp {
                    if signed {
                        em.line(format!("min.s64 {sum}, {sum}, 2147483647; max.s64 {sum}, {sum}, -2147483648"));
                    } else {
                        em.line(format!("min.u64 {sum}, {sum}, 4294967295"));
                    }
                }
                em.line(format!("cvt.u32.u64 {d}, {sum}"));
            }
        }
        let e = em.exec(h);
        vput(em, i, h, &d, Ty::B32, &e)?;
    }
    Ok(())
}

/// `v_fma_mix_f32` / `v_fma_mixlo_f16` / `v_fma_mixhi_f16`: an f32 fma whose sources are each f32, or (with
/// `op_sel_hi`) the f16 half `op_sel` picks; `neg_hi` is abs here. The f16 forms round into one half of the
/// destination and keep the other.
fn fma_mix(em: &mut Em, i: &Inst) -> Result<()> {
    for h in 0..em.halves {
        let mut srcs = Vec::new();
        for k in 0..3 {
            let x = src32(em, i.src[k], h, Ty::F32)?;
            let v = if i.mods.op_sel_hi >> k & 1 == 1 {
                let x = src32(em, i.src[k], h, Ty::F16)?;
                let t = em.t();
                let half = 16 * (i.mods.op_sel >> k & 1);
                em.line(format!(
                    "{{ .reg .b16 %a; bfe.u32 {t}, {x}, {half}, 16; cvt.u16.u32 %a, {t}; cvt.f32.f16 {t}, %a; }}"
                ));
                t
            } else {
                x
            };
            srcs.push(float_mods(em, v, Ty::F32, i.mods.neg_hi >> k & 1 == 1, i.mods.neg >> k & 1 == 1));
        }
        let d = em.t();
        em.line(format!("fma.rn.f32 {d}, {}, {}, {}", srcs[0], srcs[1], srcs[2]));
        if i.mods.clamp {
            em.line(format!("cvt.sat.f32.f32 {d}, {d}"));
        }
        if i.name != "v_fma_mix_f32" {
            let old = src(em, i.dst, h, Ty::B32)?;
            let off = if i.name == "v_fma_mixhi_f16" { 16 } else { 0 };
            em.line(format!("{{ .reg .b16 %a; cvt.rn.f16.f32 %a, {d}; cvt.u32.u16 {d}, %a; }}"));
            em.line(format!("bfi.b32 {d}, {d}, {old}, {off}, 16"));
        }
        let e = em.exec(h);
        put_vector(em, i.dst, h, &d, Ty::B32, &e)?;
    }
    Ok(())
}

// Memory.

/// A FLAT, GLOBAL or SCRATCH load or store: dwords moved, PTX element type, and for d16 forms which half
/// (`Some(false)` low, `Some(true)` high) of the register it uses, the other half kept.
#[derive(Clone, Copy)]
struct Access {
    load: bool,
    n: usize,
    ty: &'static str,
    d16: Option<bool>,
}

/// Bytes of an access of type `ty` (b32, u16, s16, b16, u8, s8, b8).
fn type_bytes(ty: &str) -> usize {
    match ty {
        "b32" => 4,
        "u16" | "s16" | "b16" => 2,
        _ => 1,
    }
}

fn access(name: &str) -> Option<Access> {
    let (_, rest) = name.split_once('_')?;
    let (kind, what) = rest.split_once('_')?;
    let load = match kind {
        "load" => true,
        "store" => false,
        _ => return None,
    };
    let hi = what.ends_with("_hi");
    let what = what.trim_end_matches("_hi");
    let (n, ty, d16) = match what {
        "ubyte" => (1, "u8", None),
        "sbyte" => (1, "s8", None),
        "ushort" => (1, "u16", None),
        "sshort" => (1, "s16", None),
        "byte" => (1, "b8", None),
        "short" => (1, "b16", None),
        "dword" | "b32" => (1, "b32", None),
        "dwordx2" | "b64" => (2, "b32", None),
        "dwordx3" => (3, "b32", None),
        "dwordx4" | "b128" => (4, "b32", None),
        "ubyte_d16" => (1, "u8", Some(hi)),
        "sbyte_d16" => (1, "s8", Some(hi)),
        "short_d16" => (1, "b16", Some(hi)),
        "byte_d16" => (1, "b8", Some(hi)),
        _ => return None,
    };
    Some(Access { load, n, ty, d16 })
}

/// The address of a FLAT/GLOBAL access (64-bit generic or global), or of a SCRATCH access (64-bit local), for
/// lane half `h`.
fn address(em: &mut Em, i: &Inst, h: usize) -> Result<String> {
    let a = em.d();
    // GFX12's scale_offset: the VGPR offset counts elements of the access's size.
    let shift = if i.mods.flags & 16 == 0 {
        0
    } else {
        match access(i.name) {
            Some(acc) => (acc.n * type_bytes(acc.ty)).trailing_zeros(),
            None if i.name.ends_with("_b128") => 4,
            None if i.name.ends_with("_b8") => 0,
            None if i.name.ends_with("_x2") || i.name.ends_with("64") => 3,
            None => 2,
        }
    };
    if i.format == Format::Scratch {
        // Offset in the lane's private segment: immediate + VGPR (with SVE) + SGPR.
        let off = em.t();
        em.line(format!("mov.b32 {off}, {}", i.imm));
        if let Operand::V(v) = i.src[0] {
            let mut r = em.v(v, h);
            if shift > 0 {
                let t = em.t();
                em.line(format!("shl.b32 {t}, {r}, {shift}"));
                r = t;
            }
            em.line(format!("add.u32 {off}, {off}, {r}"));
        }
        if let Operand::S(s) = i.src[2] {
            em.line(format!("add.u32 {off}, {off}, %s{s}"));
        }
        em.line(format!("cvt.u64.u32 {a}, {off}; add.u64 {a}, {a}, %priv{h}"));
        return Ok(a);
    }
    let Operand::V(addr) = i.src[0] else { return unsupported("address") };
    match i.src[2] {
        Operand::S(s) => {
            let (off, w) = (em.v(addr, h), em.d());
            em.line(format!("mov.b64 {a}, {{%s{s}, %s{}}}; cvt.u64.u32 {w}, {off}", s + 1));
            if shift > 0 {
                em.line(format!("shl.b64 {w}, {w}, {shift}"));
            }
            em.line(format!("add.u64 {a}, {a}, {w}"));
        }
        _ => {
            let (lo, hi) = (em.v(addr, h), em.v(addr + 1, h));
            em.line(format!("mov.b64 {a}, {{{lo}, {hi}}}"));
        }
    }
    if i.imm != 0 {
        em.line(format!("add.s64 {a}, {a}, {}", i.imm));
    }
    Ok(a)
}

/// The ordering of a coherent access, which sc0 / sc1 ask for (past the CU's cache: what flags other workgroups
/// poll need), as AMD orders them (s_waitcnt between them): acquire for loads, release for stores, at system scope
/// with both (LLVM's memory model for gfx942 / gfx950: sc0 sc1 is a system-scope access; GFX12's SCOPE_SYS
/// decodes to both), else at GPU scope (sc1 alone is the agent's; sc0 alone, the workgroup's, is kept at GPU scope
/// too, a stronger ordering than it asks); None without.
fn coherence(i: &Inst, load: bool) -> Option<&'static str> {
    Some(match (i.mods.cache & 0b101, load) {
        (0, _) => return None,
        (0b101, true) => ".acquire.sys",
        (0b101, false) => ".release.sys",
        (_, true) => ".acquire.gpu",
        (_, false) => ".release.gpu",
    })
}

fn flat(em: &mut Em, i: &Inst) -> Result<()> {
    if i.mods.flags & 8 != 0 {
        return load_to_lds(em, i);
    }
    let space = match i.format {
        Format::Global => ".global",
        Format::Scratch => ".local",
        _ => "",
    };
    if i.name.contains("_atomic_") {
        return atomic(em, i, space, &mut |em: &mut Em, h| Ok((address(em, i, h)?, None)));
    }
    let Some(acc) = access(i.name) else { return unsupported("memory instruction") };
    if i.format == Format::Scratch {
        em.uses_scratch = true;
    }
    if i.format == Format::Flat {
        return flat_apertures(em, i, acc);
    }
    let receive = (em.cluster.is_some() && i.name.starts_with("cluster_load_"))
        .then(|| crate::cluster::receives_load(em, &format!("%s{M0}")));
    let load_space = if receive.is_some() {
        Some(cluster_load_space(i))
    } else {
        coherence(i, acc.load).filter(|_| i.format == Format::Global).map(|o| format!("{o}.global"))
    };
    let space = load_space.as_deref().unwrap_or(space);
    for h in 0..em.halves {
        let a = address(em, i, h)?;
        let mut e = em.exec(h);
        if let Some(receive) = &receive {
            let active = em.p();
            em.line(format!("and.pred {active}, {receive}, {e}"));
            e = active;
        }
        access_half(em, i, acc, space, &a, &e, h)?;
    }
    Ok(())
}

/// Half `h`'s lanes' part of a load or store `acc` at `a` in `space`.
fn access_half(em: &mut Em, i: &Inst, acc: Access, space: &str, a: &str, e: &str, h: usize) -> Result<()> {
    let mut e = e.to_string();
    if (acc.n == 2 || acc.n == 4) && acc.d16.is_none() {
        // An aligned dwordx2 / x4 is one vector access, as on AMD: a 16-byte {flag, value} written by one
        // workgroup is never seen half written by another. Unaligned, it goes dword by dword below.
        let Operand::V(d) = (if acc.load { i.dst } else { i.src[1] }) else {
            return unsupported("vector memory register");
        };
        let regs: Vec<String> = (0..acc.n).map(|k| em.v(d + k as u16, h)).collect();
        let (t, al, rest) = (em.t(), em.p(), em.p());
        em.line(format!("cvt.u32.u64 {t}, {a}; and.b32 {t}, {t}, {}; setp.eq.u32 {al}, {t}, 0", 4 * acc.n - 1));
        em.line(format!("and.pred {rest}, !{al}, {e}; and.pred {al}, {al}, {e}"));
        let list = regs.join(", ");
        if acc.load {
            em.line(format!("@{al} ld{space}.v{}.b32 {{{list}}}, [{a}]", acc.n));
        } else {
            em.line(format!("@{al} st{space}.v{}.b32 [{a}], {{{list}}}", acc.n));
        }
        e = rest;
    }
    for k in 0..acc.n {
        if acc.load {
            let Operand::V(d) = i.dst else { return unsupported("load destination") };
            let r = em.v(d + k as u16, h);
            match acc.d16 {
                None => mem_access(em, &e, space, a, 4 * k as i32, &r, acc.ty, true),
                Some(hi) => {
                    let t = em.t();
                    mem_access(em, &e, space, a, 0, &t, acc.ty, true);
                    em.line(format!("@{e} bfi.b32 {r}, {t}, {r}, {}, 16", if hi { 16 } else { 0 }));
                }
            }
        } else {
            let Operand::V(d) = i.src[1] else { return unsupported("store data") };
            let r = em.v(d + k as u16, h);
            match acc.d16 {
                Some(true) => {
                    let t = em.t();
                    em.line(format!("shr.u32 {t}, {r}, 16"));
                    mem_access(em, &e, space, a, 0, &t, acc.ty, false);
                }
                _ => mem_access(em, &e, space, a, 4 * k as i32, &r, acc.ty, false),
            }
        }
    }
    Ok(())
}

/// Where half `h`'s lane writes the `dwords` dwords of a load to LDS: M0[17:0] + `offset` + 4 x dwords x lane (the
/// lane in the wave; 16 bytes a lane for 3 dwords, as the ISA says), `%ldsbase` added.
fn lds_destination(em: &mut Em, offset: i32, dwords: usize, h: usize) -> String {
    let (l, dwords) = (em.t(), dwords.next_power_of_two());
    em.line(format!(
        "and.b32 {l}, %s{M0}, 0x3FFFF; add.u32 {l}, {l}, %ldsbase; add.u32 {l}, {l}, {offset}; mad.lo.u32 {l}, %lane, {}, {l}",
        4 * dwords
    ));
    if h == 1 {
        em.line(format!("add.u32 {l}, {l}, {}", 32 * 4 * dwords));
    }
    l
}

/// The LDS address in VGPR `addr` of lane half `h`, `%ldsbase` added.
fn lds_address(em: &mut Em, addr: u16, h: usize) -> String {
    let a = em.t();
    let av = em.v(addr, h);
    em.line(format!("add.u32 {a}, %ldsbase, {av}"));
    a
}

/// A global or scratch load to LDS (`global_load_lds_*`, `scratch_load_lds_*`): each active lane's dwords (a
/// narrower element extended to one) go to LDS at M0[17:0] + the offset + 4 x dwords x lane, the offset added to the
/// memory address too.
fn load_to_lds(em: &mut Em, i: &Inst) -> Result<()> {
    let Some(acc) = access(i.name).filter(|a| a.load && i.format != Format::Flat) else {
        return unsupported("load to LDS");
    };
    let from = if i.format == Format::Scratch { ".local" } else { ".global" };
    em.uses_scratch |= i.format == Format::Scratch;
    let n = acc.n;
    for h in 0..em.halves {
        let a = address(em, i, h)?;
        let e = em.exec(h);
        let l = lds_destination(em, i.imm, n, h);
        // Past the workgroup's LDS (`%ldsend`) a dword is dropped, as on AMD.
        let inside: Vec<String> = (0..n)
            .map(|c| {
                let (end, p) = (em.t(), em.p());
                em.line(format!(
                    "add.u32 {end}, {l}, {}; setp.le.u32 {p}, {end}, %ldsend; and.pred {p}, {p}, {e}",
                    4 * c + 4
                ));
                p
            })
            .collect();
        let (space, l) = em.lds_at(&l);
        for (c, p) in inside.iter().enumerate() {
            let t = em.t();
            em.line(format!("mov.b32 {t}, 0"));
            mem_access(em, &e, from, &a, 4 * c as i32, &t, acc.ty, true);
            em.line(format!("@{p} st{space}.b32 [{l}+{}], {t}", 4 * c));
        }
    }
    Ok(())
}

/// A FLAT load or store, whose address may point into the LDS or scratch aperture: made a CUDA generic address
/// (shared or local window by the high dword, else the address itself) for one generic access.
fn flat_apertures(em: &mut Em, i: &Inst, acc: Access) -> Result<()> {
    em.uses_scratch = true;
    let space = coherence(i, acc.load).unwrap_or("");
    for h in 0..em.halves {
        let a = address(em, i, h)?;
        let e = em.exec(h);
        let (hi, lo, sh, pr, sg, pg) = (em.t(), em.t(), em.p(), em.p(), em.d(), em.d());
        em.line(format!("mov.b64 {{{lo}, {hi}}}, {a}"));
        // gfx1250's private addresses carry the lane in bits 52-56 (wave64: 51-56), which select its own scratch
        // (LLVM's addrspacecast with globally addressable scratch); here every lane's are its own.
        em.line(format!(
            "setp.eq.u32 {sh}, {hi}, {}; and.b32 {lo}, {hi}, 0xFE07FFFF; setp.eq.u32 {pr}, {lo}, {}",
            crate::SHARED_APERTURE >> 32,
            crate::PRIVATE_APERTURE >> 32
        ));
        em.line(format!("mov.b64 {{{lo}, {hi}}}, {a}"));
        em.line(format!("add.u32 {hi}, %ldsbase, {lo}"));
        match em.lds_at(&hi) {
            (".shared", _) => em.line(format!("cvt.u64.u32 {sg}, {hi}; cvta.shared.u64 {sg}, {sg}")),
            (_, g) => em.line(format!("cvta.global.u64 {sg}, {g}")),
        }
        em.line(format!("cvt.u64.u32 {pg}, {lo}; add.u64 {pg}, {pg}, %priv{h}; cvta.local.u64 {pg}, {pg}"));
        em.line(format!("selp.b64 {a}, {sg}, {a}, {sh}; selp.b64 {a}, {pg}, {a}, {pr}"));
        access_half(em, i, acc, space, &a, &e, h)?;
    }
    Ok(())
}

/// The address of half `h`'s lanes' atomic, and whether it is made (else the lane's is dropped), if not all are.
type AtomicAddress<'a> = dyn FnMut(&mut Em, usize) -> Result<(String, Option<String>)> + 'a;

/// FLAT/GLOBAL/buffer atomics (the data in `src[1]`); with glc (sc0) the destination gets the value before the
/// operation.
/// FLAT/GLOBAL/buffer atomics; at system scope (sc1, as LLVM's memory model for gfx942 and gfx950 sets it on a
/// system-scope atomic; GFX12's SCOPE_SYS decodes to it) PTX's `.sys` scope, else its default `.gpu`.
fn atomic(em: &mut Em, i: &Inst, space: &str, address: &mut AtomicAddress) -> Result<()> {
    let start = em.body.len();
    let done = atomic_at(em, i, space, address);
    if i.mods.cache & 4 != 0 {
        let text = em.body.split_off(start).replace("atom.", "atom.sys.");
        em.body.push_str(&text);
    }
    done
}

fn atomic_at(em: &mut Em, i: &Inst, space: &str, address: &mut AtomicAddress) -> Result<()> {
    if i.format == Format::Scratch {
        return unsupported("scratch atomic");
    }
    let op = i.name.split_once("_atomic_").unwrap().1;
    let (base, wide) = match op.strip_suffix("_x2") {
        Some(b) => (b, true),
        None => (op, op.ends_with("f64")),
    };
    let float = |ptx: &str| (ptx.to_string(), false, false);
    let (ptx, neg, cas) = match base {
        "add_f32" => float("add.f32"),
        "add_f64" => float("add.f64"),
        "pk_add_f16" => float("add.noftz.f16x2"),
        "pk_add_bf16" => float("bf16x2"),
        "max_f64" => float("max.f64"),
        "min_f64" => float("min.f64"),
        _ => match (integer_atomic(base, wide), memory::rmw(base, wide)) {
            (Some(op), _) => op,
            (None, Some((op, wide, _))) => return memory::atomic(em, i, space, address, op, wide),
            (None, None) => return unsupported("atomic"),
        },
    };
    let returns = i.mods.cache & 1 == 1;
    let Operand::V(data) = i.src[1] else { return unsupported("atomic data") };
    let (w, ty) = if wide { (2, Ty::B64) } else { (1, Ty::B32) };
    for h in 0..em.halves {
        let (a, made) = address(em, h)?;
        let mut e = em.exec(h);
        if let Some(m) = made {
            let p = em.p();
            em.line(format!("and.pred {p}, {e}, {m}"));
            e = p;
        }
        let mut v = src(em, Operand::V(data), h, ty)?;
        if neg {
            v = negated(em, &v, wide);
        }
        let r = em.temp(wide);
        if ptx == "bf16x2" {
            // No bf16x2 atomic add before sm_90: a compare-and-swap loop.
            let (n, lo, hi, x, got, p) = (em.t(), em.t(), em.t(), em.t(), em.t(), em.p());
            let (top, done) = (format!("C{}_{h}", i.offset), format!("D{}_{h}", i.offset));
            em.line(format!("@!{e} bra {done}; ld{space}.b32 {r}, [{a}]"));
            let _ = writeln!(em.body, "{top}:");
            em.line(format!("shl.b32 {lo}, {r}, 16; shl.b32 {x}, {v}, 16; add.rn.f32 {lo}, {lo}, {x}"));
            em.line(format!("and.b32 {hi}, {r}, 0xFFFF0000; and.b32 {x}, {v}, 0xFFFF0000; add.rn.f32 {hi}, {hi}, {x}"));
            em.line(format!("cvt.rn.bf16x2.f32 {n}, {hi}, {lo}; atom{space}.cas.b32 {got}, [{a}], {r}, {n}"));
            em.line(format!("setp.ne.u32 {p}, {got}, {r}; mov.b32 {r}, {got}; @{p} bra {top}"));
            let _ = writeln!(em.body, "{done}:");
        } else if ptx == "max.f64" || ptx == "min.f64" {
            // No f64 min/max atomic in PTX: a compare-and-swap loop.
            let (n, got, p) = (em.d(), em.d(), em.p());
            let (top, done) = (format!("C{}_{h}", i.offset), format!("D{}_{h}", i.offset));
            em.line(format!("@!{e} bra {done}; ld{space}.b64 {r}, [{a}]"));
            let _ = writeln!(em.body, "{top}:");
            em.line(format!("{ptx} {n}, {r}, {v}; atom{space}.cas.b64 {got}, [{a}], {r}, {n}"));
            em.line(format!("setp.ne.b64 {p}, {got}, {r}; mov.b64 {r}, {got}; @{p} bra {top}"));
            let _ = writeln!(em.body, "{done}:");
        } else if cas {
            let cmp = src(em, Operand::V(data + w), h, ty)?;
            em.line(format!("@{e} atom{space}.{ptx} {r}, [{a}], {cmp}, {v}"));
        } else {
            em.line(format!("@{e} atom{space}.{ptx} {r}, [{a}], {v}"));
        }
        if returns {
            put_vector(em, i.dst, h, &r, ty, &e)?;
        }
    }
    Ok(())
}

fn ds(em: &mut Em, i: &Inst) -> Result<()> {
    let (off0, off1) = (i.imm & 0xff, (i.imm >> 8) & 0xff);
    let Operand::V(addr) = i.src[0] else { return unsupported("LDS address") };
    if memory::ds(em, i, addr)? {
        return Ok(());
    }
    if let Some(op) = ds_atomic_op(i.name) {
        return ds_atomic(em, i, addr, op);
    }
    if let Some(shift) = match i.name {
        "ds_write_b8_d16_hi" | "ds_write_b16_d16_hi" => Some(16),
        _ => None,
    } {
        // The high half of the data register.
        let Operand::V(d) = i.src[1] else { return unsupported("LDS store data") };
        let ty = if i.name.contains("b8") { "b8" } else { "b16" };
        for h in 0..em.halves {
            let a = lds_address(em, addr, h);
            let (t, r, e) = (em.t(), em.v(d, h), em.exec(h));
            em.line(format!("shr.u32 {t}, {r}, {shift}"));
            lds_access(em, &e, &a, i.imm, &t, ty, false);
        }
        return Ok(());
    }
    if let Some((ty, hi)) = match i.name {
        "ds_read_u8_d16" => Some(("u8", false)),
        "ds_read_u8_d16_hi" => Some(("u8", true)),
        "ds_read_i8_d16" => Some(("s8", false)),
        "ds_read_i8_d16_hi" => Some(("s8", true)),
        "ds_read_u16_d16" => Some(("u16", false)),
        "ds_read_u16_d16_hi" => Some(("u16", true)),
        _ => None,
    } {
        // Into one half of the destination; the other half stays.
        let Operand::V(d) = i.dst else { return unsupported("LDS load destination") };
        for h in 0..em.halves {
            let a = lds_address(em, addr, h);
            let (t, e) = (em.t(), em.exec(h));
            lds_access(em, &e, &a, i.imm, &t, ty, true);
            let r = em.v(d, h);
            em.line(format!("@{e} bfi.b32 {r}, {t}, {r}, {}, 16", if hi { 16 } else { 0 }));
        }
        return Ok(());
    }
    // (dwords per access, type, accesses: byte offsets from the address)
    let (n, ty, offs, load): (usize, &str, Vec<i32>, bool) = match i.name {
        "ds_read_b32" => (1, "b32", vec![i.imm], true),
        "ds_read_b64" => (2, "b32", vec![i.imm], true),
        "ds_read_b96" => (3, "b32", vec![i.imm], true),
        "ds_read_b128" => (4, "b32", vec![i.imm], true),
        "ds_read_u8" => (1, "u8", vec![i.imm], true),
        "ds_read_i8" => (1, "s8", vec![i.imm], true),
        "ds_read_u16" => (1, "u16", vec![i.imm], true),
        "ds_read_i16" => (1, "s16", vec![i.imm], true),
        "ds_read2_b32" => (1, "b32", vec![off0 * 4, off1 * 4], true),
        "ds_read2_b64" => (2, "b32", vec![off0 * 8, off1 * 8], true),
        "ds_read2st64_b32" => (1, "b32", vec![off0 * 256, off1 * 256], true),
        "ds_read2st64_b64" => (2, "b32", vec![off0 * 512, off1 * 512], true),
        "ds_write_b32" => (1, "b32", vec![i.imm], false),
        "ds_write_b64" => (2, "b32", vec![i.imm], false),
        "ds_write_b96" => (3, "b32", vec![i.imm], false),
        "ds_write_b128" => (4, "b32", vec![i.imm], false),
        "ds_write_b8" => (1, "b8", vec![i.imm], false),
        "ds_write_b16" => (1, "b16", vec![i.imm], false),
        "ds_write2_b32" => (1, "b32", vec![off0 * 4, off1 * 4], false),
        "ds_write2_b64" => (2, "b32", vec![off0 * 8, off1 * 8], false),
        "ds_write2st64_b32" => (1, "b32", vec![off0 * 256, off1 * 256], false),
        "ds_write2st64_b64" => (2, "b32", vec![off0 * 512, off1 * 512], false),
        "ds_bpermute_b32" | "ds_bpermute_fi_b32" => return permute(em, i),
        "ds_swizzle_b32" => return swizzle(em, i),
        "ds_read_b64_tr_b16" | "ds_load_tr16_b64" => return transpose_read(em, i, addr, 16, 64),
        "ds_read_b64_tr_b8" | "ds_load_tr8_b64" => return transpose_read(em, i, addr, 8, 64),
        "ds_read_b64_tr_b4" | "ds_load_tr4_b64" => return transpose_read(em, i, addr, 4, 64),
        "ds_load_tr16_b128" => return transpose_read(em, i, addr, 16, 128),
        _ => return unsupported("LDS instruction"),
    };
    for h in 0..em.halves {
        let a = lds_address(em, addr, h);
        let e = em.exec(h);
        for (j, off) in offs.iter().enumerate() {
            if matches!(n, 2 | 4) && ty == "b32" {
                // Aligned and inside, one vector access; else, dword by dword in a function.
                let regs = (0..n)
                    .map(|k| {
                        let o = if load { i.dst } else { i.src[1 + j] };
                        let Operand::V(r) = o else { return unsupported("LDS data register") };
                        Ok(em.v(r + if load { (j * n + k) as u16 } else { k as u16 }, h))
                    })
                    .collect::<Result<Vec<_>>>()?;
                let (t, end, fast, slow) = (em.t(), em.t(), em.p(), em.p());
                em.line(format!(
                    "add.u32 {t}, {a}, {off}; and.b32 {end}, {t}, {}; setp.eq.u32 {fast}, {end}, 0",
                    4 * n - 1
                ));
                em.line(format!("add.u32 {end}, {t}, {}; setp.le.u32 {slow}, {end}, %ldsend", 4 * n));
                em.line(format!(
                    "and.pred {fast}, {fast}, {slow}; and.pred {slow}, !{fast}, {e}; and.pred {fast}, {fast}, {e}"
                ));
                let list = regs.join(", ");
                let (space, ta) = em.lds_at(&t);
                if load {
                    em.line(format!("@{fast} ld{space}.v{n}.b32 {{{list}}}, [{ta}]"));
                    // Else the aligned words around it, shifted into place (inline: a call at every access
                    // would cost ptxas more than the code); a dword past the end reads 0.
                    let (base, shift, q) = (em.t(), em.t(), em.p());
                    em.line(format!("and.b32 {base}, {t}, -4; and.b32 {shift}, {t}, 3; shl.b32 {shift}, {shift}, 3"));
                    let (_, ba) = em.lds_at(&base);
                    let words: Vec<String> = (0..=n)
                        .map(|k| {
                            let w = em.t();
                            em.line(format!(
                                "add.u32 {end}, {base}, {}; setp.lt.u32 {q}, {end}, %ldsend; and.pred {q}, {q}, {slow}",
                                4 * k
                            ));
                            em.line(format!("mov.b32 {w}, 0; @{q} ld{space}.b32 {w}, [{ba}+{}]", 4 * k));
                            w
                        })
                        .collect();
                    for (k, r) in regs.iter().enumerate() {
                        let v = em.t();
                        em.line(format!("shf.r.wrap.b32 {v}, {}, {}, {shift}", words[k], words[k + 1]));
                        em.line(format!(
                            "add.u32 {end}, {t}, {}; setp.le.u32 {q}, {end}, %ldsend; and.pred {q}, {q}, {slow}",
                            4 * k + 4
                        ));
                        em.line(format!("@{slow} mov.b32 {r}, 0; @{q} mov.b32 {r}, {v}"));
                    }
                } else {
                    em.line(format!("@{fast} st{space}.v{n}.b32 [{ta}], {{{list}}}"));
                    let mut args = vec![t.clone()];
                    args.extend(regs.iter().cloned());
                    em.outline(&format!("zlocm_ds_st{n}"), &args, Some(&slow), true, |em| {
                        let a = em.v(0, 0);
                        for k in 0..n {
                            let r = em.v(1 + k as u16, 0);
                            lds_access(em, "%ex0", &a, 4 * k as i32, &r, "b32", false);
                        }
                        Ok(Vec::new())
                    })?;
                }
                continue;
            }
            for k in 0..n {
                let at = off + 4 * k as i32;
                if load {
                    let Operand::V(d) = i.dst else { return unsupported("LDS load destination") };
                    let r = em.v(d + (j * n + k) as u16, h);
                    lds_access(em, &e, &a, at, &r, ty, true);
                } else {
                    // Second access of write2 takes data1.
                    let Operand::V(d) = i.src[1 + j] else { return unsupported("LDS store data") };
                    let r = em.v(d + k as u16, h);
                    lds_access(em, &e, &a, at, &r, ty, false);
                }
            }
        }
    }
    Ok(())
}

/// `ds_read_b64_tr_b<w>` (GFX950) and GFX12's `ds_load_tr<w>_b64` / `ds_load_tr16_b128`: each lane reads `bits`
/// (64 or 128), `n = bits / w` elements, and the lanes of each 16 trade them. Lane `i` takes as its element `k` the
/// element `i % n` of lane `16 * (i / 16) + k * 16 / n + i % 16 / n`: for 16-bit elements in 64 bits, lane
/// `16 * (i / 16) + 4 * k + i % 16 / 4`. This is the layout Triton's lowering of the GFX950 instruction assumes; the
/// GFX12 ones are taken to follow it.
pub(crate) fn transpose_read(em: &mut Em, i: &Inst, addr: u16, w: u32, bits: u32) -> Result<()> {
    let Operand::V(d) = i.dst else { return unsupported("LDS load destination") };
    for h in 0..em.halves {
        let a = lds_address(em, addr, h);
        if i.imm != 0 {
            em.line(format!("add.u32 {a}, {a}, {}", i.imm));
        }
        let e = em.exec(h);
        // One function per kind, called with the address: the lanes it trades between are this half's.
        let out = em.outline(&format!("zlocm_ds_tr{w}_b{bits}"), &[a], Some(&e), false, |em| transpose(em, w, bits))?;
        for (j, r) in out.iter().enumerate() {
            put_vector(em, Operand::V(d + j as u16), h, r, Ty::B32, &e)?;
        }
    }
    Ok(())
}

/// The body of `transpose_read`'s function: its words, each element read from LDS where its lane's address (in
/// `%v0_0`, the source lane's, shuffled) says, by the lanes `%ex0` holds in.
fn transpose(em: &mut Em, w: u32, bits: u32) -> Result<Vec<String>> {
    let (n, words) = (bits / w, bits / 32);
    let ty = if w == 16 { "u16" } else { "u8" };
    let a = em.v(0, 0);
    // `group` is the first source lane, `off` the element's byte, `shift` its bits in that.
    let (group, off, shift, src, at, v, q) = (em.t(), em.t(), em.t(), em.t(), em.t(), em.t(), em.p());
    em.line(format!("and.b32 {group}, %lane, 15; shr.u32 {group}, {group}, {}", n.trailing_zeros()));
    em.line(format!("and.b32 {src}, %lane, 16; add.u32 {group}, {group}, {src}"));
    em.line(format!("and.b32 {off}, %lane, {}; mul.lo.u32 {off}, {off}, {w}", n - 1));
    em.line(format!("and.b32 {shift}, {off}, 7; shr.u32 {off}, {off}, 3"));
    let out: Vec<String> = (0..words).map(|_| em.t()).collect();
    for k in 0..n {
        em.line(format!("add.u32 {src}, {group}, {}; shfl.sync.idx.b32 {at}, {a}, {src}, 31, -1", k * 16 / n));
        em.line(format!(
            "add.u32 {at}, {at}, {off}; setp.lt.u32 {q}, {at}, %ldsend; and.pred {q}, {q}, %ex0; mov.b32 {v}, 0"
        ));
        let (space, aa) = em.lds_at(&at);
        em.line(format!("@{q} ld{space}.{ty} {v}, [{aa}]"));
        if w == 4 {
            em.line(format!("shr.u32 {v}, {v}, {shift}"));
        }
        let bit = k * w;
        let o = &out[(bit / 32) as usize];
        if bit.is_multiple_of(32) {
            em.line(format!("and.b32 {o}, {v}, {}", (1u64 << w) - 1));
        } else {
            em.line(format!("bfi.b32 {o}, {v}, {o}, {}, {w}", bit % 32));
        }
    }
    Ok(out)
}

/// GFX12's asynchronous copies between global memory and LDS, made here as the instruction runs (so the waits
/// for them have nothing to wait for): `global_load_async_to_lds_b<n>` reads the lane's global address and writes
/// LDS at its destination VGPR's address, `global_store_async_from_lds_b<n>` the other way, data VGPR holding the
/// LDS address. The immediate offset moves both.
pub(crate) fn async_lds(em: &mut Em, i: &Inst) -> Result<()> {
    let multicast = i.name.starts_with("cluster_load") && em.cluster.is_some();
    let load = i.name.starts_with("global_load") || i.name.starts_with("cluster_load");
    let bits: u32 = i.name.rsplit_once("_b").and_then(|(_, b)| b.parse().ok()).unwrap_or(0);
    let lds = if load { i.dst } else { i.src[1] };
    let Operand::V(l) = lds else { return unsupported("async LDS address") };
    if !matches!(bits, 8 | 32 | 64 | 128) {
        return unsupported("async LDS size");
    }
    let ty = if bits == 8 { "u8" } else { "b32" };
    let (n, step) = if bits == 8 { (1, 1) } else { (bits / 32, 4) };
    let global = Inst { imm: 0, ..i.clone() };
    let space = if multicast { cluster_load_space(i) } else { ".global".into() };
    for h in 0..em.halves {
        let g = address(em, &global, h)?;
        let (a, mut e) = (lds_address(em, l, h), em.exec(h));
        if multicast {
            // CDNA5 §10.7 delivers results to requesting waves. It may satisfy them separately at
            // timeout, and the zero mask delivers to the requesting workgroup.
            let allowed = crate::cluster::receives_load(em, &format!("%s{M0}"));
            em.line(format!("and.pred {allowed}, {allowed}, {e}"));
            e = allowed;
        }
        for k in 0..n {
            let (r, off) = (em.t(), i.imm + (step * k) as i32);
            em.line(format!("mov.b32 {r}, 0"));
            if load {
                mem_access(em, &e, &space, &g, off, &r, ty, true);
                lds_access(em, &e, &a, off, &r, if bits == 8 { "b8" } else { ty }, false);
            } else {
                lds_access(em, &e, &a, off, &r, ty, true);
                mem_access(em, &e, ".global", &g, off, &r, if bits == 8 { "b8" } else { ty }, false);
            }
        }
    }
    Ok(())
}

/// A cluster load bypasses the workgroup cache and honors its instruction's coherence scope.
pub(crate) fn cluster_load_space(i: &Inst) -> String {
    coherence(i, true).map_or_else(|| ".global.cg".into(), |scope| format!("{scope}.global"))
}

/// The LDS atomic `name` (`ds_<op>[_rtn]_<type>`): its PTX atom operation, whether it is 64-bit, and whether it
/// negates the data; None when it is not one.
fn ds_atomic_op(name: &str) -> Option<(&'static str, bool, bool)> {
    Some(match name.strip_prefix("ds_")?.replace("_rtn", "").as_str() {
        "add_u32" => ("add.u32", false, false),
        "sub_u32" => ("add.u32", false, true),
        "inc_u32" => ("inc.u32", false, false),
        "dec_u32" => ("dec.u32", false, false),
        "min_i32" => ("min.s32", false, false),
        "max_i32" => ("max.s32", false, false),
        "min_u32" => ("min.u32", false, false),
        "max_u32" => ("max.u32", false, false),
        "and_b32" => ("and.b32", false, false),
        "or_b32" => ("or.b32", false, false),
        "xor_b32" => ("xor.b32", false, false),
        "wrxchg_b32" => ("exch.b32", false, false),
        "add_f32" => ("add.f32", false, false),
        "cmpst_b32" => ("cas.b32", false, false),
        "add_u64" => ("add.u64", true, false),
        "sub_u64" => ("add.u64", true, true),
        "min_i64" => ("min.s64", true, false),
        "max_i64" => ("max.s64", true, false),
        "min_u64" => ("min.u64", true, false),
        "max_u64" => ("max.u64", true, false),
        "and_b64" => ("and.b64", true, false),
        "or_b64" => ("or.b64", true, false),
        "xor_b64" => ("xor.b64", true, false),
        "wrxchg_b64" => ("exch.b64", true, false),
        "add_f64" => ("add.f64", true, false),
        "cmpst_b64" => ("cas.b64", true, false),
        _ => return None,
    })
}

/// An LDS atomic, `op` as `ds_atomic_op` gives it.
fn ds_atomic(em: &mut Em, i: &Inst, addr: u16, (atom, wide, negate): (&str, bool, bool)) -> Result<()> {
    let rtn = i.name.contains("_rtn_");
    let data = |em: &mut Em, k: usize, h: usize| -> Result<String> {
        let Operand::V(d) = i.src[k] else { return unsupported("LDS atomic data") };
        src(em, Operand::V(d), h, if wide { Ty::B64 } else { Ty::B32 })
    };
    for h in 0..em.halves {
        let (a, e) = (lds_address(em, addr, h), em.exec(h));
        let mut v = data(em, 1, h)?;
        if negate {
            v = negated(em, &v, wide);
        }
        let old = em.temp(wide);
        // Past the workgroup's LDS (`%ldsend`) nothing is written and 0 returned, as on AMD.
        let (end, inside) = (em.t(), em.p());
        let bytes = i.imm as u32 + if wide { 8 } else { 4 };
        em.line(format!(
            "add.u32 {end}, {a}, {bytes}; setp.le.u32 {inside}, {end}, %ldsend; and.pred {inside}, {inside}, {e}"
        ));
        em.line(format!("mov.b{} {old}, 0", if wide { 64 } else { 32 }));
        let (space, a) = em.lds_at(&a);
        if atom.starts_with("cas") {
            // ds_cmpst: data0 is the value compared, data1 the one stored.
            let new = data(em, 2, h)?;
            em.line(format!("@{inside} atom{space}.{atom} {old}, [{a}+{}], {v}, {new}", i.imm));
        } else {
            em.line(format!("@{inside} atom{space}.{atom} {old}, [{a}+{}], {v}", i.imm));
        }
        if rtn {
            let Operand::V(d) = i.dst else { return unsupported("LDS atomic destination") };
            if wide {
                let (lo, hi) = (em.v(d, h), em.v(d + 1, h));
                em.line(format!("@{e} mov.b64 {{{lo}, {hi}}}, {old}"));
            } else {
                let r = em.v(d, h);
                em.line(format!("@{e} mov.b32 {r}, {old}"));
            }
        }
    }
    Ok(())
}

/// An LDS load or store of type `ty` at `addr + off` as AMD hardware makes it: past the work-group's allocation
/// (`%ldsend`) a store is dropped and a load reads 0. Kernels rely on it: MIOpen's Winograd convolutions park idle
/// lanes' stores at 64 KiB.
fn lds_access(em: &mut Em, exec: &str, addr: &str, off: i32, reg: &str, ty: &str, load: bool) {
    let (t, inside) = (em.t(), em.p());
    em.line(format!(
        "add.u32 {t}, {addr}, {off}; setp.lt.u32 {inside}, {t}, %ldsend; and.pred {inside}, {inside}, {exec}"
    ));
    if load {
        let outside = em.p();
        em.line(format!(
            "not.pred {outside}, {inside}; and.pred {outside}, {outside}, {exec}; @{outside} mov.b32 {reg}, 0"
        ));
    }
    let (space, at) = em.lds_at(addr);
    mem_access(em, &inside, space, &at, off, reg, ty, load);
}

/// One load or store of type `ty` (b32, u16, s16, b16, u8, s8, b8) at `addr + off` in `space` (".global",
/// ".shared", ".local" or "" for generic, maybe with an ordering; the address register is 32-bit for shared, else
/// 64-bit). AMD memory takes unaligned addresses; PTX does not, so an unaligned access calls a function that goes
/// byte by byte (`zlocm_ld16` and the like, in every module that needs them).
#[allow(clippy::too_many_arguments)]
fn mem_access(em: &mut Em, exec: &str, space: &str, addr: &str, off: i32, reg: &str, ty: &str, load: bool) {
    let size = type_bytes(ty);
    if size == 1 {
        if load {
            em.line(format!("@{exec} ld{space}.{ty} {reg}, [{addr}+{off}]"));
        } else {
            em.line(format!("@{exec} st{space}.{ty} [{addr}+{off}], {reg}"));
        }
        return;
    }
    let (t, aligned, unaligned) = (em.t(), em.p(), em.p());
    if space == ".shared" {
        em.line(format!("add.u32 {t}, {addr}, {off}"));
    } else {
        em.line(format!("cvt.u32.u64 {t}, {addr}; add.u32 {t}, {t}, {off}"));
    }
    em.line(format!("and.b32 {t}, {t}, {}; setp.eq.u32 {aligned}, {t}, 0", size - 1));
    em.line(format!("and.pred {unaligned}, !{aligned}, {exec}; and.pred {aligned}, {aligned}, {exec}"));
    if load {
        em.line(format!("@{aligned} ld{space}.{ty} {reg}, [{addr}+{off}]"));
    } else {
        em.line(format!("@{aligned} st{space}.{ty} [{addr}+{off}], {reg}"));
    }
    // The generic address, for the byte-by-byte function.
    em.uses_unaligned = true;
    let g = em.d();
    let window = if space.ends_with(".shared") {
        em.line(format!("@{unaligned} cvt.u64.u32 {g}, {addr}; @{unaligned} add.u64 {g}, {g}, {off}"));
        Some("shared")
    } else {
        em.line(format!("@{unaligned} add.u64 {g}, {addr}, {off}"));
        if space.ends_with(".local") {
            Some("local")
        } else if space.ends_with(".global") {
            Some("global")
        } else {
            None
        }
    };
    if let Some(w) = window {
        em.line(format!("@{unaligned} cvta.{w}.u64 {g}, {g}"));
    }
    let bits = 8 * size;
    if load {
        let v = em.t();
        em.line(format!("{{ .param .b64 a; .param .b32 r; st.param.b64 [a], {g}; @{unaligned} call (r), zlocm_ld{bits}, (a); ld.param.b32 {v}, [r]; }}"));
        if ty == "s16" {
            em.line(format!("@{unaligned} cvt.s32.s16 {v}, {v}"));
        }
        em.line(format!("@{unaligned} mov.b32 {reg}, {v}"));
    } else {
        em.line(format!("{{ .param .b64 a; .param .b32 v; st.param.b64 [a], {g}; st.param.b32 [v], {reg}; @{unaligned} call zlocm_st{bits}, (a, v); }}"));
    }
}

/// `ds_bpermute_b32`: each lane reads `data0` of lane `(addr + offset) / 4 % 64`, 0 if that lane is inactive;
/// `ds_bpermute_fi_b32` reads inactive lanes too.
fn permute(em: &mut Em, i: &Inst) -> Result<()> {
    let (Operand::V(addr), Operand::V(data)) = (i.src[0], i.src[1]) else { return unsupported("permute operands") };
    let vals: Vec<String> = (0..em.halves).map(|h| em.v(data, h)).collect();
    for h in 0..em.halves {
        let l = em.t();
        let av = em.v(addr, h);
        em.line(format!("add.u32 {l}, {av}, {}; shr.u32 {l}, {l}, 2; and.b32 {l}, {l}, {}", i.imm, 32 * em.halves - 1));
        // Inactive lanes read but do not write.
        let a = gather(em, &vals, &l);
        if i.name == "ds_bpermute_b32" {
            let p = memory::lane_active(em, &l);
            em.line(format!("@!{p} mov.b32 {a}, 0"));
        }
        let e = em.exec(h);
        put_vector(em, i.dst, h, &a, Ty::B32, &e)?;
    }
    Ok(())
}

/// `ds_swizzle_b32`: each lane reads `addr` of another lane in its 32, by the offset: with bit 15, of lane
/// (lane & ~3) | the 2-bit field (lane & 3) of the offset (a quad permute); else of lane
/// ((lane & and) | or) ^ xor, the masks in bits 4:0, 9:5 and 14:10.
fn swizzle(em: &mut Em, i: &Inst) -> Result<()> {
    let Operand::V(src) = i.src[0] else { return unsupported("swizzle operand") };
    let offset = i.imm as u32 & 0xffff;
    let l = em.t();
    if offset & 0x8000 != 0 {
        let q = em.t();
        em.line(format!(
            "and.b32 {q}, %lane, 3; shl.b32 {q}, {q}, 1; shr.b32 {q}, {}, {q}; and.b32 {q}, {q}, 3",
            offset & 0xff
        ));
        em.line(format!("and.b32 {l}, %lane, 28; or.b32 {l}, {l}, {q}"));
    } else {
        let (and, or, xor) = (offset & 31, offset >> 5 & 31, offset >> 10 & 31);
        em.line(format!("and.b32 {l}, %lane, {and}; or.b32 {l}, {l}, {or}; xor.b32 {l}, {l}, {xor}"));
    }
    let vals: Vec<String> = (0..em.halves)
        .map(|h| {
            let (v, x) = (em.t(), em.v(src, h));
            em.line(format!("shfl.sync.idx.b32 {v}, {x}, {l}, 31, -1"));
            v
        })
        .collect();
    for (h, v) in vals.iter().enumerate() {
        let e = em.exec(h);
        put_vector(em, i.dst, h, v, Ty::B32, &e)?;
    }
    Ok(())
}

/// The hardware register field an `s_getreg` / `s_setreg` simm16 names: register id [5:0], bit offset [10:6] and
/// bits - 1 [15:11], with the field's mask.
pub(crate) fn hwreg(simm: i32) -> (u32, u32, u32, u32) {
    let simm = simm as u32 & 0xffff;
    let (id, offset, size) = (simm & 0x3f, simm >> 6 & 0x1f, (simm >> 11 & 0x1f) + 1);
    (id, offset, size, (((1u64 << size) - 1) << offset) as u32)
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-ptx/gfx9.rs"]
mod tests;
