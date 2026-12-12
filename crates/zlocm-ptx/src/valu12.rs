//! Vector ALU instructions of GFX12 (gfx1250) and the packed and IEEE minimum / maximum ones gfx950 shares with it:
//! 16-bit operations on register halves, bf16 arithmetic and transcendentals, `minimum` / `maximum` (IEEE 754-2019,
//! NaN-propagating) and `_num` (minimumNumber / maximumNumber) selections, integer min / max chains, lane
//! permutations and relatively indexed moves, and the 4-bit-indexed table lookups (`v_perm_pk16_*`).
//!
//! A 16-bit operand is the half of its register VOP3's `op_sel` picks (bit 3 the destination's) or, in a GFX12
//! VOP1 encoding, the half bit 7 of its register field picks (true16: `v<n>.h` is field 128 + n); a 16-bit result
//! is written to that half alone, the other half kept.

use super::{Ty, indexed_end, inline_f16, inline_f32, output_mods, pick_indexed, put_vector, src32};
use super::{dpp_lane, float_mods, gather, src, src64, vput, vsrc};
use crate::{Em, Result, unsupported};
use zlocm_isa::Family;
use zlocm_isa::gfx9::{EXEC, Format, Inst, M0, Operand, VCC};

/// A floating-point element format.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fk {
    F16,
    Bf16,
    F32,
    F64,
}

impl Fk {
    fn parse(s: &str) -> Option<Fk> {
        Some(match s {
            "f16" => Fk::F16,
            "bf16" => Fk::Bf16,
            "f32" => Fk::F32,
            "f64" => Fk::F64,
            _ => return None,
        })
    }
    fn wide(self) -> bool {
        self == Fk::F64
    }
    fn half(self) -> bool {
        matches!(self, Fk::F16 | Fk::Bf16)
    }
    /// The PTX type its values are compared and computed in.
    fn ptx(self) -> &'static str {
        if self.wide() { "f64" } else { "f32" }
    }
    fn bits(self) -> &'static str {
        if self.wide() { "b64" } else { "b32" }
    }
    fn sign(self) -> u64 {
        match self {
            Fk::F16 | Fk::Bf16 => 0x8000,
            Fk::F32 => 0x8000_0000,
            Fk::F64 => 0x8000_0000_0000_0000,
        }
    }
    /// The quiet bit of a NaN.
    fn quiet(self) -> u64 {
        match self {
            Fk::F16 => 0x200,
            Fk::Bf16 => 0x40,
            Fk::F32 => 0x40_0000,
            Fk::F64 => 0x8_0000_0000_0000,
        }
    }
}

/// The element type of an instruction's operands.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Elem {
    F(Fk),
    I { bits: u32, signed: bool },
}

impl Elem {
    fn half(self) -> bool {
        match self {
            Elem::F(f) => f.half(),
            Elem::I { bits, .. } => bits == 16,
        }
    }
    fn wide(self) -> bool {
        match self {
            Elem::F(f) => f.wide(),
            Elem::I { bits, .. } => bits == 64,
        }
    }
}

/// Translates `i` if it is one of this module's instructions.
pub(super) fn valu(em: &mut Em, i: &Inst) -> Option<Result<()>> {
    // DPP forms here are gfx1250's (GFX12 DPP: DPP16 and DPP8 on VOP3 / VOP3P too).
    let dpp = i.mods.dpp.is_some() && em.family == Family::Gfx12;
    let vgpr0 = matches!(i.src[0], Operand::V(_));
    Some(match i.name {
        // Encoding 0 (LLVM's V_ILLEGAL): an illegal instruction, which traps and cannot be masked (CDNA5 ISA,
        // TRAP_CTRL; with no trap handler the wave halts).
        "v_illegal" => {
            em.line("trap");
            Ok(())
        }
        // A scalar destination code past 127 (src_scc and the like): "writes to an out of range SGPR are ignored"
        // (RDNA4 / CDNA5 ISA, SGPR rules).
        "v_readfirstlane_b32" | "v_readlane_b32" if matches!(i.dst, Operand::Special(_)) => Ok(()),
        "v_swap_b32" | "v_permlane16_swap_b32" if !vgpr0 => swap_constant(em, i),
        "v_cndmask_b16" => cndmask16(em, i),
        "v_permlane_down_b32" | "v_permlane_xor_b32" => permlane_group(em, i),
        "v_permlane_idx_gen_b32" => idx_gen(em, i),
        n if n.starts_with("v_s_") => pseudo_scalar(em, i),
        // DPP forms of instructions whose translation reads src0 through `vsrc` and writes through `vput`.
        "v_addc_co_u32" | "v_subb_co_u32" | "v_subbrev_co_u32" if dpp => super::carry(em, i),
        "v_perm_b32" if dpp => super::perm(em, i),
        "v_bitop3_b32" if dpp => bitop3(em, i),
        // A 16-bit operation with OPSEL on GFX12 (CDNA5 ISA, table 34): halves in, a half out, the other kept.
        "v_bitop3_b16" if em.family == Family::Gfx12 => bitop3(em, i),
        n if n.starts_with("v_fma_mix") && (dpp || n.contains("bf16")) => fma_mix(em, i),
        // RDNA3 / RDNA4 ISA: "performs no operation in wave32 mode", the halves it swaps being one: D = S0.
        "v_permlane64_b32" => permlane64(em, i),
        "v_permlane16_var_b32" | "v_permlanex16_var_b32" => permlane16_var(em, i),
        "v_movrelsd_2_b32" | "v_swaprel_b32" => relative(em, i),
        "v_perm_pk16_b4_u4" | "v_perm_pk16_b6_u4" | "v_perm_pk16_b8_u4" => perm_pk16(em, i),
        "v_pk_fmac_f16" => pk_fmac(em, i),
        "v_not_b16" => {
            scalar(em, i, 1, Elem::I { bits: 16, signed: false }, true, |em, s| int(em, "not", s, 16, false, false))
        }
        "v_cvt_i32_i16" | "v_cvt_u32_u16" => {
            let signed = i.name == "v_cvt_i32_i16";
            scalar(em, i, 1, Elem::I { bits: 16, signed }, false, |_, s| Ok(s[0].clone()))
        }
        "v_sat_pk4_i4_i8" | "v_sat_pk4_u4_u8" => sat_pk4(em, i),
        name => {
            let (op, elem, packed) = parse(name)?;
            let n = arity(op);
            if packed {
                pk(em, i, op, n, elem)
            } else {
                let half = elem.half();
                match elem {
                    Elem::F(fk) => scalar(em, i, n, elem, half, |em, s| float(em, op, s, fk)),
                    Elem::I { bits, signed } => {
                        let relu = i.mods.clamp;
                        scalar(em, i, n, elem, half, |em, s| int(em, op, s, bits, signed, relu))
                    }
                }
            }
        }
    })
}

/// (operation, element type, packed) of an instruction this module computes element by element.
fn parse(name: &'static str) -> Option<(&'static str, Elem, bool)> {
    const FLOAT: &[&str] = &[
        "minimum",
        "maximum",
        "minimum3",
        "maximum3",
        "minimummaximum",
        "maximumminimum",
        "minmax_num",
        "maxmin_num",
        "min_num",
        "max_num",
        "min3_num",
        "max3_num",
        "fma",
        "add",
        "mul",
        "tanh",
        "rcp",
        "sqrt",
        "rsq",
        "log",
        "exp",
        "sin",
        "cos",
        "fma_dx9_zero",
        "mullit",
    ];
    const INT: &[&str] =
        &["and", "or", "xor", "xor3", "add_max", "add_min", "maxmin", "minmax", "max3", "min3", "min", "max"];
    let rest = name.strip_prefix("v_")?;
    let (rest, packed) = match rest.strip_prefix("pk_") {
        Some(r) => (r, true),
        None => (rest, false),
    };
    let (op, ty) = rest.rsplit_once('_')?;
    let elem = if let Some(fk) = Fk::parse(ty) {
        if !FLOAT.contains(&op) {
            return None;
        }
        Elem::F(fk)
    } else {
        let (signed, bits) = match ty {
            "i16" => (true, 16),
            "u16" | "b16" => (false, 16),
            "i32" => (true, 32),
            "u32" | "b32" => (false, 32),
            "i64" => (true, 64),
            "u64" => (false, 64),
            _ => return None,
        };
        if !INT.contains(&op) {
            return None;
        }
        Elem::I { bits, signed }
    };
    // Which names are this module's: the rest are gfx9.rs's.
    let mine = match (elem, packed) {
        (Elem::F(Fk::Bf16), _) => true,
        (Elem::F(_), true) => matches!(op, "minimum" | "maximum" | "minimum3" | "maximum3" | "min3_num" | "max3_num"),
        (Elem::F(Fk::F32), false) => {
            !matches!(op, "fma" | "add" | "mul" | "rcp" | "sqrt" | "rsq" | "log" | "exp" | "sin" | "cos")
        }
        (Elem::F(Fk::F64), false) => matches!(op, "minimum" | "maximum"),
        (Elem::F(Fk::F16), false) => {
            !matches!(op, "fma" | "add" | "mul" | "rcp" | "sqrt" | "rsq" | "log" | "exp" | "sin" | "cos")
        }
        (Elem::I { bits: 16, .. }, true) => matches!(op, "add_max" | "add_min" | "max3" | "min3"),
        (Elem::I { bits: 16, .. }, false) => matches!(op, "and" | "or" | "xor"),
        (Elem::I { bits: 32, .. }, false) => matches!(op, "xor3" | "add_max" | "add_min" | "maxmin" | "minmax"),
        (Elem::I { bits: 64, .. }, false) => matches!(op, "min" | "max"),
        _ => false,
    };
    mine.then_some((op, elem, packed))
}

fn arity(op: &str) -> usize {
    match op {
        "tanh" | "rcp" | "sqrt" | "rsq" | "log" | "exp" | "sin" | "cos" | "not" => 1,
        "minimum" | "maximum" | "min_num" | "max_num" | "add" | "mul" | "and" | "or" | "xor" | "min" | "max" => 2,
        _ => 3,
    }
}

/// A VOP3 source's or (non-VOP3) DPP source's (abs, neg) modifiers.
fn mods(i: &Inst, k: usize) -> (bool, bool) {
    if let Some(w) = i.mods.sdwa {
        let f = if k == 0 { w >> 16 } else { w >> 24 };
        return (f >> 5 & 1 == 1, f >> 4 & 1 == 1);
    }
    if i.format == Format::Vop3 {
        return (i.mods.abs >> k & 1 == 1, i.mods.neg >> k & 1 == 1);
    }
    match i.mods.dpp {
        Some(w) if !i.mods.dpp8 && k < 2 => {
            let (a, n) = if k == 0 { (21, 20) } else { (23, 22) };
            (w >> a & 1 == 1, w >> n & 1 == 1)
        }
        _ => (false, false),
    }
}

/// The register a 16-bit operand `o` (source `k`, or 3 for the destination) names, and whether it is the high half.
fn half_of(em: &Em, i: &Inst, o: Operand, k: usize) -> (Operand, bool) {
    if i.format == Format::Vop3 {
        return (o, i.mods.op_sel >> k & 1 == 1);
    }
    match o {
        Operand::V(n) if em.family == Family::Gfx12 && n % 256 >= 128 => (Operand::V(n - 128), true),
        o => (o, false),
    }
}

/// The value of an inline float constant `c` as a 16-bit element of format `elem`.
fn inline16(c: u8, elem: Elem) -> u32 {
    if elem == Elem::F(Fk::Bf16) { inline_f32(c) >> 16 } else { inline_f16(c) }
}

/// Source `k` of a 16-bit operation for lane half `h`: its 16 bits, zero-extended (sign-extended for a signed
/// integer), with float modifiers.
fn src16(em: &mut Em, i: &Inst, k: usize, h: usize, elem: Elem) -> Result<String> {
    let (o, hi) = half_of(em, i, i.src[k], k);
    let raw = match o {
        Operand::Float(c) => format!("{}", inline16(c, elem)),
        o => {
            let mut j = i.clone();
            j.src[k] = o;
            vsrc(em, &j, k, h, Ty::B32)?
        }
    };
    let t = em.t();
    let ext = if let Elem::I { signed: true, .. } = elem { "s32" } else { "u32" };
    em.line(format!("bfe.{ext} {t}, {raw}, {}, 16", 16 * hi as u32));
    if let Elem::F(_) = elem {
        let (abs, neg) = mods(i, k);
        if abs {
            em.line(format!("and.b32 {t}, {t}, 0x7FFF"));
        }
        if neg {
            em.line(format!("xor.b32 {t}, {t}, 0x8000"));
        }
    }
    Ok(t)
}

/// Writes the 16-bit result `v` (low bits) of lane half `h` to its half of the destination.
fn put16(em: &mut Em, i: &Inst, h: usize, v: &str) -> Result<()> {
    let (dst, hi) = half_of(em, i, i.dst, 3);
    let old = src32(em, dst, h, Ty::B32)?;
    let r = em.t();
    em.line(format!("bfi.b32 {r}, {v}, {old}, {}, 16", 16 * hi as u32));
    let e = em.exec(h);
    vput(em, &Inst { dst, ..i.clone() }, h, &r, Ty::B32, &e)
}

/// `x`'s value in the type its format computes in (f32 for 16-bit formats).
fn value(em: &mut Em, x: &str, fk: Fk) -> String {
    match fk {
        Fk::F32 | Fk::F64 => x.to_string(),
        Fk::F16 => {
            let t = em.t();
            em.line(format!("{{ .reg .b16 %a; cvt.u16.u32 %a, {x}; cvt.f32.f16 {t}, %a; }}"));
            t
        }
        Fk::Bf16 => {
            let t = em.t();
            em.line(format!("shl.b32 {t}, {x}, 16"));
            t
        }
    }
}

/// The f32 `v` rounded (to nearest even) to format `fk`, as its bits.
fn round(em: &mut Em, v: &str, fk: Fk) -> String {
    let ty = match fk {
        Fk::F16 => "f16",
        Fk::Bf16 => "bf16",
        _ => return v.to_string(),
    };
    let t = em.t();
    em.line(format!("{{ .reg .b16 %a; cvt.rn.{ty}.f32 %a, {v}; cvt.u32.u16 {t}, %a; }}"));
    t
}

/// How `pick` chooses.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sel {
    /// IEEE 754-2019 minimum / maximum: a NaN operand gives that NaN quieted, a signaling one first, else src0's;
    /// -0 is below +0.
    Minimum,
    Maximum,
    /// minimumNumber / maximumNumber: a NaN operand gives the other; both NaN, src0 quieted.
    MinNum,
    MaxNum,
}

/// `a` or `b` (bits of format `fk`) as `sel` chooses, the selection RDNA4's and CDNA4's pseudocode makes.
fn pick(em: &mut Em, a: &str, b: &str, fk: Fk, sel: Sel) -> String {
    let max = matches!(sel, Sel::Maximum | Sel::MaxNum);
    let (va, vb, t, bt) = (value(em, a, fk), value(em, b, fk), fk.ptx(), fk.bits());
    let (first, eq, neg, na, nb) = (em.p(), em.p(), em.p(), em.p(), em.p());
    let (s, r) = (em.temp(fk.wide()), em.temp(fk.wide()));
    em.line(format!("setp.{}.{t} {first}, {va}, {vb}; setp.eq.{t} {eq}, {va}, {vb}", if max { "gt" } else { "lt" }));
    // Equal zeros: the minimum is the negative one, the maximum the positive one.
    em.line(format!("and.{bt} {s}, {a}, {:#X}; setp.{}.{bt} {neg}, {s}, 0", fk.sign(), if max { "eq" } else { "ne" }));
    em.line(format!("and.pred {neg}, {neg}, {eq}; or.pred {first}, {first}, {neg}; selp.{bt} {r}, {a}, {b}, {first}"));
    em.line(format!("setp.nan.{t} {na}, {va}, {va}; setp.nan.{t} {nb}, {vb}, {vb}"));
    let q = fk.quiet();
    if matches!(sel, Sel::MinNum | Sel::MaxNum) {
        // A NaN src0 already chose src1.
        em.line(format!("@{nb} mov.{bt} {r}, {a}; and.pred {eq}, {na}, {nb}; @{eq} or.{bt} {r}, {a}, {q:#X}"));
    } else {
        let (sa, sb) = (em.p(), em.p());
        em.line(format!("and.{bt} {s}, {a}, {q:#X}; setp.eq.and.{bt} {sa}, {s}, 0, {na}"));
        em.line(format!("and.{bt} {s}, {b}, {q:#X}; setp.eq.and.{bt} {sb}, {s}, 0, {nb}"));
        // src1's NaN when src0 is not one, or src1's is signaling and src0's is not.
        em.line(format!(
            "not.pred {sa}, {sa}; and.pred {sb}, {sb}, {sa}; not.pred {neg}, {na}; or.pred {sb}, {sb}, {neg}"
        ));
        em.line(format!("and.pred {sb}, {sb}, {nb}; @{na} or.{bt} {r}, {a}, {q:#X}; @{sb} or.{bt} {r}, {b}, {q:#X}"));
    }
    r
}

/// tanh of the f32 `x` as CDNA5's pseudocode bounds it: |x| below 1/1024, 1 from 8 on, else |x| P(x^2) (tanh's Taylor
/// series to x^19) below 0.55 and 1 - 2 / (e^2|x| + 1) above (within two ulps); negated if x < 0, so -0 gives +0.
fn tanh(em: &mut Em, x: &str) -> String {
    const C: [u32; 10] = [
        0x3F800000, 0xBEAAAAAB, 0x3E088889, 0xBD5D0DD1, 0x3CB327A4, 0xBC11371B, 0x3B6B69E8, 0xBABED1B2, 0x3A1AAC12,
        0xB97ABEBC,
    ];
    let (ax, z, p, e, q) = (em.t(), em.t(), em.t(), em.t(), em.p());
    em.line(format!("abs.f32 {ax}, {x}; mul.rn.f32 {z}, {x}, {x}; mov.b32 {p}, 0f{:08X}", C[9]));
    for c in C[..9].iter().rev() {
        em.line(format!("fma.rn.f32 {p}, {p}, {z}, 0f{c:08X}"));
    }
    em.line(format!("mul.rn.f32 {p}, {p}, {ax}; mul.rn.f32 {e}, {ax}, 0f4038AA3B; ex2.approx.f32 {e}, {e}"));
    em.line(format!(
        "add.rn.f32 {e}, {e}, 0f3F800000; div.rn.f32 {e}, 0f40000000, {e}; sub.rn.f32 {e}, 0f3F800000, {e}"
    ));
    em.line(format!("setp.lt.f32 {q}, {ax}, 0f3F0CCCCD; @{q} mov.b32 {e}, {p}"));
    em.line(format!("setp.lt.f32 {q}, {ax}, 0f3A800000; @{q} mov.b32 {e}, {ax}"));
    em.line(format!("setp.ge.f32 {q}, {ax}, 0f41000000; @{q} mov.b32 {e}, 0f3F800000"));
    em.line(format!("setp.lt.f32 {q}, {x}, 0f00000000; @{q} neg.f32 {e}, {e}"));
    e
}

/// One float element of operation `op` on the sources `s` (bits of format `fk`), as bits of `fk`.
fn float(em: &mut Em, op: &str, s: &[String], fk: Fk) -> Result<String> {
    use Sel::*;
    let two = |em: &mut Em, x: Sel, y: Sel| {
        let r = pick(em, &s[0], &s[1], fk, x);
        pick(em, &r, &s[2], fk, y)
    };
    Ok(match op {
        "minimum" => pick(em, &s[0], &s[1], fk, Minimum),
        "maximum" => pick(em, &s[0], &s[1], fk, Maximum),
        "min_num" => pick(em, &s[0], &s[1], fk, MinNum),
        "max_num" => pick(em, &s[0], &s[1], fk, MaxNum),
        "minimum3" => two(em, Minimum, Minimum),
        "maximum3" => two(em, Maximum, Maximum),
        "minimummaximum" => two(em, Minimum, Maximum),
        "maximumminimum" => two(em, Maximum, Minimum),
        "min3_num" => two(em, MinNum, MinNum),
        "max3_num" => two(em, MaxNum, MaxNum),
        "minmax_num" => two(em, MinNum, MaxNum),
        "maxmin_num" => two(em, MaxNum, MinNum),
        "fma" | "add" | "mul" => {
            // One rounding: add is x * 1 + y, mul x * y + (-0).
            let ty = if fk == Fk::Bf16 { "bf16" } else { "f16" };
            let one = if fk == Fk::Bf16 { "0x3F80" } else { "0x3C00" };
            let (b, c) = match op {
                "fma" => (s[1].clone(), s[2].clone()),
                "add" => (one.to_string(), s[1].clone()),
                _ => (s[1].clone(), "0x8000".to_string()),
            };
            let r = em.t();
            em.line(format!(
                "{{ .reg .b16 %a, %b, %c; cvt.u16.u32 %a, {}; cvt.u16.u32 %b, {b}; cvt.u16.u32 %c, {c}; fma.rn.{ty} %a, %a, %b, %c; cvt.u32.u16 {r}, %a; }}",
                s[0]
            ));
            r
        }
        "tanh" | "rcp" | "sqrt" | "rsq" | "log" | "exp" | "sin" | "cos" => {
            let x = value(em, &s[0], fk);
            let r = match op {
                "tanh" => tanh(em, &x),
                _ => {
                    let r = em.t();
                    let text = match op {
                        "rcp" => format!("rcp.rn.f32 {r}, {x}"),
                        "sqrt" => format!("sqrt.rn.f32 {r}, {x}"),
                        "rsq" => format!("rsqrt.approx.f32 {r}, {x}"),
                        "log" => format!("lg2.approx.f32 {r}, {x}"),
                        "exp" => format!("ex2.approx.f32 {r}, {x}"),
                        // The input counts turns.
                        "sin" => format!("mul.rn.f32 {r}, {x}, 0f40C90FDB; sin.approx.f32 {r}, {r}"),
                        _ => format!("mul.rn.f32 {r}, {x}, 0f40C90FDB; cos.approx.f32 {r}, {r}"),
                    };
                    em.line(text);
                    r
                }
            };
            round(em, &r, fk)
        }
        // V_FMA_LEGACY_F32 renamed: src2 + 0.0 when src0 or src1 is zero (as LLVM folds int_amdgcn_fma_legacy: -0
        // gives +0, a signaling NaN is quieted), else the fma.
        "fma_dx9_zero" => {
            let (r, z) = (em.t(), em.p());
            em.line(format!("fma.rn.f32 {r}, {}, {}, {}; setp.eq.f32 {z}, {}, 0f00000000", s[0], s[1], s[2], s[0]));
            em.line(format!(
                "setp.eq.or.f32 {z}, {}, 0f00000000, {z}; @{z} add.rn.f32 {r}, {}, 0f00000000",
                s[1], s[2]
            ));
            r
        }
        // -FLT_MAX when src1 is -FLT_MAX, -inf or NaN or src2 is not above 0 (or NaN), else src0 * src1 with
        // 0 * x = 0 (RDNA3 ISA pseudocode, CDNA5's description).
        "mullit" => {
            let (r, z, c) = (em.t(), em.p(), em.p());
            em.line(format!("mul.rn.f32 {r}, {}, {}; setp.eq.f32 {z}, {}, 0f00000000", s[0], s[1], s[0]));
            em.line(format!("setp.eq.or.f32 {z}, {}, 0f00000000, {z}; @{z} mov.b32 {r}, 0", s[1]));
            em.line(format!("setp.le.f32 {c}, {}, 0fFF7FFFFF; setp.nan.or.f32 {c}, {}, {}, {c}", s[1], s[1], s[2]));
            em.line(format!("setp.le.or.f32 {c}, {}, 0f00000000, {c}; @{c} mov.b32 {r}, 0fFF7FFFFF", s[2]));
            r
        }
        _ => return unsupported(format!("float operation {op}")),
    })
}

/// One integer element of operation `op` on `s` (extended to 32 bits for 16-bit elements), as `bits` bits; `relu`
/// (the clamp bit) makes a negative signed add_max / add_min or 16-bit min3 / max3 result 0.
fn int(em: &mut Em, op: &str, s: &[String], bits: u32, signed: bool, relu: bool) -> Result<String> {
    let w = bits == 64;
    let ty = format!("{}{}", if signed { "s" } else { "u" }, if w { 64 } else { 32 });
    let r = em.temp(w);
    let (lo, hi): (i64, i64) = match (bits, signed) {
        (16, true) => (-32768, 32767),
        (16, false) => (0, 65535),
        _ => (0, 0),
    };
    // A saturating add of the first two sources into `r`.
    let sat_add = |em: &mut Em| match bits {
        16 => em.line(format!("add.s32 {r}, {}, {}; min.s32 {r}, {r}, {hi}; max.s32 {r}, {r}, {lo}", s[0], s[1])),
        _ if signed => em.line(format!("add.sat.s32 {r}, {}, {}", s[0], s[1])),
        _ => em.line(format!("not.b32 {r}, {}; min.u32 {r}, {}, {r}; add.u32 {r}, {r}, {}", s[1], s[0], s[1])),
    };
    let b = if w { "b64" } else { "b32" };
    match op {
        "not" => em.line(format!("not.b32 {r}, {}", s[0])),
        "and" | "or" | "xor" => em.line(format!("{op}.{b} {r}, {}, {}", s[0], s[1])),
        "xor3" => em.line(format!("xor.b32 {r}, {}, {}; xor.b32 {r}, {r}, {}", s[0], s[1], s[2])),
        // The add saturates whatever the clamp bit says (CDNA5; LLVM selects saddsat / uaddsat to them unclamped).
        "add_max" | "add_min" => {
            sat_add(em);
            em.line(format!("{}.{ty} {r}, {r}, {}", &op[4..], s[2]));
            // "The CLAMP bit is used to control RELU of the final result" (CDNA5): max(r, 0), nothing to do unsigned.
            if relu && signed {
                em.line(format!("max.s32 {r}, {r}, 0"));
            }
        }
        "min" | "max" => em.line(format!("{op}.{ty} {r}, {}, {}", s[0], s[1])),
        "min3" | "max3" => {
            em.line(format!("{0}.{ty} {r}, {1}, {2}; {0}.{ty} {r}, {r}, {3}", &op[..3], s[0], s[1], s[2]));
            // "CLAMP is RELU for MIN3/MAX3 on I16 data, and ignored for V_PK_MAX3_U16 and V_PK_MIN3_U16" (CDNA5 7.7).
            if relu && signed && bits == 16 {
                em.line(format!("max.s32 {r}, {r}, 0"));
            }
        }
        "minmax" => em.line(format!("min.{ty} {r}, {}, {}; max.{ty} {r}, {r}, {}", s[0], s[1], s[2])),
        "maxmin" => em.line(format!("max.{ty} {r}, {}, {}; min.{ty} {r}, {r}, {}", s[0], s[1], s[2])),
        _ => return unsupported(format!("integer operation {op}")),
    }
    if bits == 16 {
        em.line(format!("and.b32 {r}, {r}, 0xFFFF"));
    }
    Ok(r)
}

/// VOP3 output modifiers of a 16-bit float result.
fn out16(em: &mut Em, i: &Inst, d: String, fk: Fk) -> String {
    if i.format != Format::Vop3 || (i.mods.omod == 0 && !i.mods.clamp) {
        return d;
    }
    let v = value(em, &d, fk);
    let r = em.t();
    em.line(format!("mov.b32 {r}, {v}"));
    if let Some(s) = super::omod_scale(i.mods.omod as u32, false) {
        em.line(format!("mul.rn.f32 {r}, {r}, {s}"));
    }
    if i.mods.clamp {
        em.line(format!("cvt.sat.f32.f32 {r}, {r}"));
    }
    round(em, &r, fk)
}

/// A VOP1 / VOP3 instruction of `n` sources of type `elem`, its result `f` makes (16 bits if `dst16`).
fn scalar(
    em: &mut Em,
    i: &Inst,
    n: usize,
    elem: Elem,
    dst16: bool,
    f: impl Fn(&mut Em, &[String]) -> Result<String>,
) -> Result<()> {
    if i.mods.sdwa.is_some() {
        return unsupported("SDWA form");
    }
    for h in 0..em.halves {
        let mut s = Vec::new();
        for k in 0..n {
            s.push(match elem {
                e if e.half() => src16(em, i, k, h, e)?,
                Elem::F(Fk::F32) => vsrc(em, i, k, h, Ty::F32)?,
                Elem::F(_) => vsrc(em, i, k, h, Ty::F64)?,
                Elem::I { bits: 64, .. } => vsrc(em, i, k, h, Ty::U64)?,
                _ => vsrc(em, i, k, h, Ty::B32)?,
            });
        }
        let d = f(em, &s)?;
        let d = match elem {
            Elem::F(fk) if fk.half() => out16(em, i, d, fk),
            Elem::F(fk) => output_mods(em, i, d, if fk.wide() { Ty::F64 } else { Ty::F32 })?,
            _ => d,
        };
        if dst16 {
            put16(em, i, h, &d)?;
        } else {
            let e = em.exec(h);
            vput(em, i, h, &d, if elem.wide() { Ty::B64 } else { Ty::B32 }, &e)?;
        }
    }
    Ok(())
}

/// `v_sat_pk4_i4_i8` / `v_sat_pk4_u4_u8`: the four bytes of a dword, each saturated to 4 bits (signed: -8..7,
/// unsigned: 0..15), packed into 16 bits, byte k in bits 4k+3:4k.
fn sat_pk4(em: &mut Em, i: &Inst) -> Result<()> {
    let signed = i.name == "v_sat_pk4_i4_i8";
    let (ext, lo, hi) = if signed { ("s32", -8, 7) } else { ("u32", 0, 15) };
    for h in 0..em.halves {
        let x = vsrc(em, i, 0, h, Ty::B32)?;
        let (r, b) = (em.t(), em.t());
        em.line(format!("mov.b32 {r}, 0"));
        for k in 0..4 {
            em.line(format!(
                "bfe.{ext} {b}, {x}, {}, 8; min.s32 {b}, {b}, {hi}; max.s32 {b}, {b}, {lo}; bfi.b32 {r}, {b}, {r}, {}, 4",
                8 * k,
                4 * k
            ));
        }
        put16(em, i, h, &r)?;
    }
    Ok(())
}

/// A VOP3P instruction of `n` sources computed per 16-bit element: `op_sel` picks each source's half for the low
/// element, `op_sel_hi` for the high one; `neg` / `neg_hi` negate float sources; clamp clamps float results to
/// [0, 1], and is the ReLU of the signed integer add_max / add_min / min3 / max3 ones.
fn pk(em: &mut Em, i: &Inst, op: &str, n: usize, elem: Elem) -> Result<()> {
    if i.format != Format::Vop3p {
        return unsupported("packed instruction encoding");
    }
    for h in 0..em.halves {
        let mut raw = Vec::new();
        for &o in &i.src[..n] {
            raw.push(match o {
                Operand::Float(c) => format!("{}", inline16(c, elem)),
                o => src32(em, o, h, Ty::B32)?,
            });
        }
        let mut res = Vec::new();
        for part in 0..2 {
            let mut s = Vec::new();
            for (k, x) in raw.iter().enumerate() {
                let hi = (if part == 0 { i.mods.op_sel } else { i.mods.op_sel_hi }) >> k & 1;
                let t = em.t();
                let ext = if let Elem::I { signed: true, .. } = elem { "s32" } else { "u32" };
                em.line(format!("bfe.{ext} {t}, {x}, {}, 16", 16 * hi));
                if matches!(elem, Elem::F(_)) && (if part == 0 { i.mods.neg } else { i.mods.neg_hi }) >> k & 1 == 1 {
                    em.line(format!("xor.b32 {t}, {t}, 0x8000"));
                }
                s.push(t);
            }
            res.push(element(em, i, op, &s, elem)?);
        }
        let d = em.t();
        em.line(format!("prmt.b32 {d}, {}, {}, 0x5410", res[0], res[1]));
        let e = em.exec(h);
        put_vector(em, i.dst, h, &d, Ty::B32, &e)?;
    }
    Ok(())
}

/// One element of a packed operation, clamped if the instruction clamps a float result.
fn element(em: &mut Em, i: &Inst, op: &str, s: &[String], elem: Elem) -> Result<String> {
    match elem {
        Elem::F(fk) => {
            let r = float(em, op, s, fk)?;
            if !i.mods.clamp {
                return Ok(r);
            }
            let v = value(em, &r, fk);
            let c = em.t();
            em.line(format!("cvt.sat.f32.f32 {c}, {v}"));
            Ok(round(em, &c, fk))
        }
        Elem::I { bits, signed } => int(em, op, s, bits, signed, i.mods.clamp),
    }
}

/// `v_pk_fmac_f16` (VOP2, or gfx950's VOP3): each f16 half of the destination += src0's times src1's, fused. A
/// constant src0 is both halves; VOP3, DPP or SDWA abs / neg act on both halves of a source. An SDWA form computes
/// on the selected (extended) sources and writes as dst_sel says, its clamp and omod acting on each half.
fn pk_fmac(em: &mut Em, i: &Inst) -> Result<()> {
    let out = match i.mods.sdwa {
        Some(w) => {
            let mut j = i.clone();
            (j.format, j.mods.clamp, j.mods.omod) = (Format::Vop3, w >> 13 & 1 == 1, (w >> 14 & 3) as u8);
            j
        }
        None => i.clone(),
    };
    for h in 0..em.halves {
        let mut raw = Vec::new();
        for k in 0..2 {
            let x = match i.src[k] {
                Operand::Float(c) => format!("{}", inline_f16(c) * 0x1_0001),
                Operand::Int(v) => format!("{}", (v as u32 & 0xFFFF) * 0x1_0001),
                Operand::Lit(v) => format!("{}", (v & 0xFFFF) * 0x1_0001),
                _ => vsrc(em, i, k, h, Ty::B32)?,
            };
            let (abs, neg) = mods(i, k);
            let t = em.t();
            em.line(format!("mov.b32 {t}, {x}"));
            if abs {
                em.line(format!("and.b32 {t}, {t}, 0x7FFF7FFF"));
            }
            if neg {
                em.line(format!("xor.b32 {t}, {t}, 0x80008000"));
            }
            raw.push(t);
        }
        raw.push(src(em, i.dst, h, Ty::B32)?);
        let mut res = Vec::new();
        for part in 0..2 {
            let s: Vec<String> = raw
                .iter()
                .map(|x| {
                    let t = em.t();
                    em.line(format!("bfe.u32 {t}, {x}, {}, 16", 16 * part));
                    t
                })
                .collect();
            let r = float(em, "fma", &s, Fk::F16)?;
            res.push(out16(em, &out, r, Fk::F16));
        }
        let d = em.t();
        em.line(format!("prmt.b32 {d}, {}, {}, 0x5410", res[0], res[1]));
        let e = em.exec(h);
        vput(em, i, h, &d, Ty::B32, &e)?;
    }
    Ok(())
}

/// `v_permlane64_b32` in a wave of 32: each active lane takes its own src0.
fn permlane64(em: &mut Em, i: &Inst) -> Result<()> {
    for h in 0..em.halves {
        let v = src32(em, i.src[0], h, Ty::B32)?;
        let e = em.exec(h);
        put_vector(em, i.dst, h, &v, Ty::B32, &e)?;
    }
    Ok(())
}

/// `v_permlane16_var_b32` / `v_permlanex16_var_b32` (one lane per thread): lane i reads src0 from lane s of its own
/// row of 16 (the other row for x16), s being bits 3:0 of its src1. Unless OPSEL[0] (fetch inactive) is set, a lane
/// whose source is inactive keeps its value, or writes 0 with OPSEL[1]; as `v_permlane16_b32`.
fn permlane16_var(em: &mut Em, i: &Inst) -> Result<()> {
    if em.halves != 1 {
        return unsupported("v_permlane16_var in a wave of 64");
    }
    let Operand::V(d) = i.dst else { return unsupported("permlane16_var operands") };
    let x = src32(em, i.src[0], 0, Ty::B32)?;
    let sel = src32(em, i.src[1], 0, Ty::B32)?;
    let (from, s, v) = (em.t(), em.t(), em.t());
    let row = if i.name == "v_permlanex16_var_b32" { format!("; xor.b32 {from}, {from}, 16") } else { String::new() };
    em.line(format!("and.b32 {from}, %lane, 16{row}; and.b32 {s}, {sel}, 15; add.u32 {from}, {from}, {s}"));
    em.line(format!("shfl.sync.idx.b32 {v}, {x}, {from}, 31, -1"));
    if i.mods.op_sel & 1 == 0 {
        let (bit, keep) = (em.t(), em.p());
        em.line(format!("shr.u32 {bit}, %s{EXEC}, {from}; and.b32 {bit}, {bit}, 1; setp.eq.u32 {keep}, {bit}, 0"));
        let fill = if i.mods.op_sel & 2 != 0 { "0".to_string() } else { em.v(d, 0) };
        em.line(format!("@{keep} mov.b32 {v}, {fill}"));
    }
    let e = em.exec(0);
    put_vector(em, Operand::V(d), 0, &v, Ty::B32, &e)
}

/// `v_movrelsd_2_b32`: VGPR dst + M0[25:16] = VGPR src0 + M0[9:0]; `v_swaprel_b32` swaps those two registers
/// (RDNA3 ISA pseudocode). Indices reach to the end of the kernel's VGPRs; past them a source reads 0. A source that
/// is not a VGPR is read as it is and not written (null: reads 0, writes ignored). The move takes DPP's lane
/// selection and write masks, and abs / neg on the sign bit (input modifiers apply to V_MOVREL*: CDNA5 ISA 7.2.2.1).
fn relative(em: &mut Em, i: &Inst) -> Result<()> {
    let Operand::V(d) = i.dst else { return unsupported("relative move operands") };
    let s = match i.src[0] {
        Operand::V(s) => Some(s),
        _ => None,
    };
    let (is, id) = (em.t(), em.t());
    em.line(format!("and.b32 {is}, %s{M0}, 0x3FF; bfe.u32 {id}, %s{M0}, 16, 10"));
    let swap = i.name == "v_swaprel_b32";
    let mut from = Vec::new();
    for h in 0..em.halves {
        from.push(match s {
            Some(s) => {
                let t = em.t();
                pick_indexed(em, &is, &t, s, s, h);
                t
            }
            None => src32(em, i.src[0], h, Ty::B32)?,
        });
    }
    let back: Vec<String> = (0..em.halves)
        .filter(|_| swap && s.is_some())
        .map(|h| {
            let t = em.t();
            pick_indexed(em, &id, &t, d, d, h);
            t
        })
        .collect();
    for h in 0..em.halves {
        let mut v = from[h].clone();
        let mut write = em.exec(h);
        if let (Some(w), false) = (i.mods.dpp, swap) {
            let (lane, valid) = dpp_lane(em, w, i.mods.dpp8.then_some(i.mods.dpp8_fi), h);
            v = gather(em, &from, &lane);
            em.line(format!("@!{valid} mov.b32 {v}, 0"));
            write = dpp_write(em, i, h, &write);
        }
        if !swap {
            let (abs, neg) = mods(i, 0);
            v = sign_mods(em, v, abs, neg);
        }
        let mut targets = vec![(d, &id, v)];
        if let (Some(s), Some(b)) = (s, back.get(h)) {
            targets.push((s, &is, b.clone()));
        }
        for (base, idx, v) in targets {
            for k in base..indexed_end(base, em.vgprs) {
                let p = em.p();
                em.line(format!("setp.eq.and.u32 {p}, {idx}, {}, {write}", k - base));
                put_vector(em, Operand::V(k), h, &v, Ty::B32, &p)?;
            }
        }
    }
    Ok(())
}

/// abs / neg of the 32-bit `v` as its sign bit.
fn sign_mods(em: &mut Em, v: String, abs: bool, neg: bool) -> String {
    if !abs && !neg {
        return v;
    }
    let t = em.t();
    em.line(format!("mov.b32 {t}, {v}"));
    if abs {
        em.line(format!("and.b32 {t}, {t}, 0x7FFFFFFF"));
    }
    if neg {
        em.line(format!("xor.b32 {t}, {t}, 0x80000000"));
    }
    t
}

/// Whether DPP lets lane half `h` write where `exec` does: DPP16's row and bank masks, and without bound_ctrl a
/// valid source lane (as `vput`); DPP8 writes every lane.
fn dpp_write(em: &mut Em, i: &Inst, h: usize, exec: &str) -> String {
    let Some(w) = i.mods.dpp.filter(|_| !i.mods.dpp8) else { return exec.to_string() };
    let (row_mask, bank_mask, bound_ctrl) = (w >> 28 & 0xf, w >> 24 & 0xf, w >> 19 & 1 == 1);
    let (_, valid) = dpp_lane(em, w, None, h);
    let (t, p, q) = (em.t(), em.p(), em.p());
    em.line(format!("and.pred {p}, {exec}, 1"));
    em.line(format!("shr.u32 {t}, %lane, 4; add.u32 {t}, {t}, {}; shr.u32 {t}, {row_mask}, {t}; and.b32 {t}, {t}, 1; setp.ne.u32 {q}, {t}, 0; and.pred {p}, {p}, {q}", 2 * h));
    em.line(format!("shr.u32 {t}, %lane, 2; and.b32 {t}, {t}, 3; shr.u32 {t}, {bank_mask}, {t}; and.b32 {t}, {t}, 1; setp.ne.u32 {q}, {t}, 0; and.pred {p}, {p}, {q}"));
    if !bound_ctrl && !super::fetch_inactive(em, w) {
        em.line(format!("and.pred {p}, {p}, {valid}"));
    }
    p
}

/// `v_swap_b32` / `v_permlane16_swap_b32` whose second register is not a VGPR: null, which reads 0 and ignores
/// writes (CDNA5 ISA's operand table); another scalar or constant is taken the same way. The VGPR gets that value
/// (in v_permlane16_swap, lanes 16-31 of each 32: row 1 takes the other operand's row 0).
fn swap_constant(em: &mut Em, i: &Inst) -> Result<()> {
    for h in 0..em.halves {
        let v = src32(em, i.src[0], h, Ty::B32)?;
        let mut e = em.exec(h);
        if i.name == "v_permlane16_swap_b32" {
            let p = em.p();
            em.line(format!("setp.ge.and.u32 {p}, %lane, 16, {e}"));
            e = p;
        }
        put_vector(em, i.dst, h, &v, Ty::B32, &e)?;
    }
    Ok(())
}

/// Lane `32 h + %lane`'s bit of the lane mask `o`: an SGPR (pair) or a constant (sign-extended to 64 bits).
fn lane_bit(em: &mut Em, o: Operand, h: usize) -> Result<String> {
    if let Operand::S(n) = o {
        return Ok(em.bit(n, h));
    }
    let v = src64(em, o, h, Ty::B64)?;
    let (t, s, p) = (em.d(), em.t(), em.p());
    em.line(format!(
        "add.u32 {s}, %lane, {}; shr.b64 {t}, {v}, {s}; and.b64 {t}, {t}, 1; setp.ne.b64 {p}, {t}, 0",
        32 * h
    ));
    Ok(p)
}

/// `v_cndmask_b16` (CDNA5 pseudocode): D.u16 = mask[lane] ? S1.u16 : S0.u16, the mask VCC or VOP3's src2; abs and
/// neg act on the sign bits ("suitable for negating or taking the absolute value").
fn cndmask16(em: &mut Em, i: &Inst) -> Result<()> {
    let elem = Elem::F(Fk::F16);
    for h in 0..em.halves {
        let a = src16(em, i, 0, h, elem)?;
        let b = src16(em, i, 1, h, elem)?;
        let m = if i.format == Format::Vop3 { lane_bit(em, i.src[2], h)? } else { em.bit(VCC, h) };
        let d = em.t();
        em.line(format!("selp.b32 {d}, {b}, {a}, {m}"));
        put16(em, i, h, &d)?;
    }
    Ok(())
}

/// `v_permlane_down_b32` / `v_permlane_xor_b32` (CDNA5 pseudocode; LLVM defines them for wave32 only): in groups of
/// S2 lanes, a lane reads src0 of the lane min(S1, S2) above it (its own past the group's end), or of its lane xor
/// S1[5:0] (its own when S1 >= 32 or that lane is past the group's end), inactive lanes included; active lanes are
/// written. A width over 32 makes no group, so writes nothing; so does 0 (the pseudocode divides by it).
fn permlane_group(em: &mut Em, i: &Inst) -> Result<()> {
    if em.halves != 1 {
        return unsupported("v_permlane_down / xor in a wave of 64");
    }
    let x = src32(em, i.src[0], 0, Ty::B32)?;
    let s1 = src32(em, i.src[1], 0, Ty::B32)?;
    let w = src32(em, i.src[2], 0, Ty::B32)?;
    let (ww, g, base, j, n, from, t, v) = (em.t(), em.t(), em.t(), em.t(), em.t(), em.t(), em.t(), em.t());
    let (ok, p) = (em.p(), em.p());
    em.line(format!("max.u32 {ww}, {w}, 1; div.u32 {g}, %lane, {ww}; mul.lo.u32 {base}, {g}, {ww}"));
    em.line(format!("sub.u32 {j}, %lane, {base}; div.u32 {n}, 32, {ww}; setp.lt.u32 {ok}, {g}, {n}"));
    em.line(format!("setp.ne.and.u32 {ok}, {w}, 0, {ok}"));
    if i.name == "v_permlane_down_b32" {
        em.line(format!("min.u32 {t}, {s1}, {ww}; add.u32 {t}, {j}, {t}; setp.lt.u32 {p}, {t}, {ww}"));
        em.line(format!("add.u32 {from}, {base}, {t}; @!{p} mov.u32 {from}, %lane"));
    } else {
        em.line(format!("and.b32 {t}, {s1}, 63; xor.b32 {from}, %lane, {t}; add.u32 {t}, {base}, {ww}"));
        em.line(format!("setp.ge.u32 {p}, {from}, {t}; setp.ge.or.u32 {p}, {s1}, 32, {p}; @{p} mov.u32 {from}, %lane"));
    }
    em.line(format!("and.b32 {from}, {from}, 31; shfl.sync.idx.b32 {v}, {x}, {from}, 31, -1"));
    let e = em.exec(0);
    em.line(format!("and.pred {ok}, {ok}, {e}"));
    put_vector(em, i.dst, 0, &v, Ty::B32, &ok)
}

/// `v_permlane_idx_gen_b32` (CDNA5 pseudocode): ((S0[5:0] & (S1 - 1)) + (lane & ~(S1 - 1))) * 4, the address
/// DS_BPERMUTE reads that lane of the group at.
fn idx_gen(em: &mut Em, i: &Inst) -> Result<()> {
    for h in 0..em.halves {
        let a = src32(em, i.src[0], h, Ty::B32)?;
        let b = src32(em, i.src[1], h, Ty::B32)?;
        let (m, t, l) = (em.t(), em.t(), em.t());
        em.line(format!("sub.u32 {m}, {b}, 1; and.b32 {t}, {a}, 63; and.b32 {t}, {t}, {m}; not.b32 {m}, {m}"));
        em.line(format!(
            "add.u32 {l}, %lane, {}; and.b32 {l}, {l}, {m}; add.u32 {t}, {t}, {l}; shl.b32 {t}, {t}, 2",
            32 * h
        ));
        let e = em.exec(h);
        put_vector(em, i.dst, h, &t, Ty::B32, &e)?;
    }
    Ok(())
}

/// `v_s_*`, the pseudo-scalar transcendentals (CDNA5 ISA 7.10): the VALU operation of the same name on an SGPR or
/// constant (an f16 in bits 15:0, OPSEL unused) into an SGPR (an f16 zero-extended), whatever EXEC is.
fn pseudo_scalar(em: &mut Em, i: &Inst) -> Result<()> {
    let name = format!("v_{}", &i.name[4..]);
    let Some(&(_, sig, tmpl)) = super::VALU.iter().find(|r| r.0 == name) else {
        return unsupported("pseudo-scalar operation");
    };
    let ty = super::signature(sig).0[0];
    let x = src32(em, i.src[0], 0, ty)?;
    let x = super::modify(em, i, 0, x, ty);
    let d = em.t();
    let text = super::fill(em, tmpl, &super::Fill { srcs: &[x], d: &d, cur: None, imm: 0, lt: ("%lmasklt", "0") });
    em.line(text);
    let d = if ty == Ty::F16 { out16(em, i, d, Fk::F16) } else { output_mods(em, i, d, Ty::F32)? };
    super::put_scalar(em, i.dst, &d, Ty::B32)
}

/// `v_bitop3_b32` / `v_bitop3_b16`: the truth table { OMOD, ABS, NEG } looked up per bit, as PTX lop3 does (CDNA5
/// pseudocode); src0 through DPP; b16 on the halves OPSEL picks, its result into one half.
fn bitop3(em: &mut Em, i: &Inst) -> Result<()> {
    let lut = i.mods.neg as u32 | (i.mods.abs as u32) << 3 | (i.mods.omod as u32) << 6;
    let b16 = i.name == "v_bitop3_b16";
    for h in 0..em.halves {
        let s = if b16 {
            let e = Elem::I { bits: 16, signed: false };
            vec![src16(em, i, 0, h, e)?, src16(em, i, 1, h, e)?, src16(em, i, 2, h, e)?]
        } else {
            vec![vsrc(em, i, 0, h, Ty::B32)?, src32(em, i.src[1], h, Ty::B32)?, src32(em, i.src[2], h, Ty::B32)?]
        };
        let d = em.t();
        em.line(format!("lop3.b32 {d}, {}, {}, {}, {lut}", s[0], s[1], s[2]));
        if b16 {
            em.line(format!("and.b32 {d}, {d}, 0xFFFF"));
            put16(em, i, h, &d)?;
        } else {
            let e = em.exec(h);
            vput(em, i, h, &d, Ty::B32, &e)?;
        }
    }
    Ok(())
}

/// `v_fma_mix_f32` / `v_fma_mixlo_f16` / `v_fma_mixhi_f16` and their bf16 forms (CDNA5 pseudocode): an f32 fma of
/// sources each f32 or, with OPSEL_HI, the f16 / bf16 half OPSEL picks; NEG_HI is abs. The 16-bit forms round to
/// nearest even into one half of the destination and keep the other. src0 may come through DPP (VOP3P's neg / neg_hi
/// apply, DPP16's own modifiers do not: CDNA5 ISA 7.9). An inline constant is f32 or, as a 16-bit source, an f16 in
/// the low half, or for bf16 the f32 constant whose half OPSEL picks (CDNA5 ISA, inline constants).
fn fma_mix(em: &mut Em, i: &Inst) -> Result<()> {
    let bf = i.name.contains("bf16");
    let half = if i.name.contains("mixlo") {
        Some(0)
    } else if i.name.contains("mixhi") {
        Some(16)
    } else {
        None
    };
    for h in 0..em.halves {
        let mut s = Vec::new();
        for k in 0..3 {
            let narrow = i.mods.op_sel_hi >> k & 1 == 1;
            let ty = if narrow && !bf { Ty::F16 } else { Ty::F32 };
            let raw =
                if k == 0 && i.mods.dpp.is_some() { vsrc(em, i, 0, h, Ty::B32)? } else { src32(em, i.src[k], h, ty)? };
            let v = if narrow {
                let (t, at) = (em.t(), 16 * (i.mods.op_sel >> k & 1));
                // A constant into a register first: bfe takes none.
                em.line(format!("mov.b32 {t}, {raw}; bfe.u32 {t}, {t}, {at}, 16"));
                value(em, &t, if bf { Fk::Bf16 } else { Fk::F16 })
            } else {
                raw
            };
            s.push(float_mods(em, v, Ty::F32, i.mods.neg_hi >> k & 1 == 1, i.mods.neg >> k & 1 == 1));
        }
        let mut d = em.t();
        em.line(format!("fma.rn.f32 {d}, {}, {}, {}", s[0], s[1], s[2]));
        if i.mods.clamp {
            em.line(format!("cvt.sat.f32.f32 {d}, {d}"));
        }
        if let Some(at) = half {
            let r = round(em, &d, if bf { Fk::Bf16 } else { Fk::F16 });
            let old = src32(em, i.dst, h, Ty::B32)?;
            d = em.t();
            em.line(format!("bfi.b32 {d}, {r}, {old}, {at}, 16"));
        }
        let e = em.exec(h);
        vput(em, i, h, &d, Ty::B32, &e)?;
    }
    Ok(())
}

/// `v_perm_pk16_b{4,6,8}_u4`: 16 elements of w bits looked up in a table of 16 such entries, {src0, src1} with
/// src0 the high bits (entry j at bits w j of it), by the 16 4-bit indices of the 64 bits of src2 (index k at bits
/// 4 k); element k of the result at bits w k of the 16 w bits of the destination (CDNA5's description).
fn perm_pk16(em: &mut Em, i: &Inst) -> Result<()> {
    let w: u32 = match i.name {
        "v_perm_pk16_b4_u4" => 4,
        "v_perm_pk16_b6_u4" => 6,
        _ => 8,
    };
    let Operand::V(dst) = i.dst else { return unsupported("v_perm_pk16 destination") };
    for h in 0..em.halves {
        let idx = src64(em, i.src[2], h, Ty::B64)?;
        // The table as two 64-bit words.
        let (lo, hi) = (em.d(), em.d());
        match w {
            4 => {
                let (a, b) = (src32(em, i.src[0], h, Ty::B32)?, src32(em, i.src[1], h, Ty::B32)?);
                em.line(format!("mov.b64 {lo}, {{{b}, {a}}}; mov.b64 {hi}, 0"));
            }
            6 => {
                let (a, b) = (src32(em, i.src[0], h, Ty::B32)?, src64(em, i.src[1], h, Ty::B64)?);
                em.line(format!("mov.b64 {lo}, {b}; cvt.u64.u32 {hi}, {a}"));
            }
            _ => {
                let (a, b) = (src64(em, i.src[0], h, Ty::B64)?, src64(em, i.src[1], h, Ty::B64)?);
                em.line(format!("mov.b64 {lo}, {b}; mov.b64 {hi}, {a}"));
            }
        }
        let (olo, ohi, x, t) = (em.d(), em.d(), em.d(), em.d());
        let (p, q) = (em.t(), em.t());
        em.line(format!("mov.b64 {olo}, 0; mov.b64 {ohi}, 0"));
        for k in 0..16u32 {
            // Entry `p` = idx_k * w: shifts of 64 or more give 0.
            em.line(format!("{{ .reg .b64 %i; shr.b64 %i, {idx}, {}; cvt.u32.u64 {p}, %i; }}", 4 * k));
            em.line(format!("and.b32 {p}, {p}, 15; mul.lo.u32 {p}, {p}, {w}; shr.b64 {x}, {lo}, {p}"));
            em.line(format!("sub.u32 {q}, 64, {p}; shl.b64 {t}, {hi}, {q}; or.b64 {x}, {x}, {t}"));
            em.line(format!("sub.u32 {q}, {p}, 64; shr.b64 {t}, {hi}, {q}; or.b64 {x}, {x}, {t}"));
            em.line(format!("and.b64 {x}, {x}, {}", (1u32 << w) - 1));
            let at = k * w;
            if at < 64 {
                em.line(format!("shl.b64 {t}, {x}, {at}; or.b64 {olo}, {olo}, {t}"));
                if at + w > 64 {
                    em.line(format!("shr.b64 {t}, {x}, {}; or.b64 {ohi}, {ohi}, {t}", 64 - at));
                }
            } else {
                em.line(format!("shl.b64 {t}, {x}, {}; or.b64 {ohi}, {ohi}, {t}", at - 64));
            }
        }
        let words: Vec<String> = (0..4).map(|_| em.t()).collect();
        em.line(format!(
            "mov.b64 {{{}, {}}}, {olo}; mov.b64 {{{}, {}}}, {ohi}",
            words[0], words[1], words[2], words[3]
        ));
        let e = em.exec(h);
        for (j, v) in words.iter().take(w as usize / 2).enumerate() {
            put_vector(em, Operand::V(dst + j as u16), h, v, Ty::B32, &e)?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-ptx/valu12.rs"]
mod tests;
