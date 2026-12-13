//! Conversions between f32/f16/bf16 and the OCP small floats (FP8 E4M3, BF8 E5M2, FP6 E2M3, BF6 E3M2, FP4 E2M1)
//! that round stochastically, pack many values, or are gfx1250's own, plus the stochastic f32 to f16/bf16 ones.
//!
//! A conversion to a small float follows ROCm's model of the hardware (amd_hip_ocp_host.hpp `from_float` and
//! `from_float_sr`, their MX path): a subnormal input is normalized, the E8M0 scale's exponent is subtracted from
//! the input's, and the significand is rounded to nearest even or, stochastically, has the seed's top bits added
//! one place below the kept ones and is truncated (as the ISA documents say: "add a random value ... then
//! truncate"). NaN or a NaN scale gives the format's NaN, infinity and values past the largest exponent its
//! out-of-range code (FP8 0x7F, BF8 0x7B, the largest magnitude for FP6/BF6/FP4), all with the input's sign.
//! Multi-value stochastic conversions take a new seed per value from V_PRNG_B32 as the CDNA4/CDNA5 ISA
//! pseudocode does.
//!
//! On gfx1250, clamp turns V_CVT_PK_FP8_F32, V_CVT_SR_FP8_F32 and V_CVT_F32_FP8 into conversions to or from E5M3
//! (CDNA5 ISA 7.6 and 7.12): an unsigned float of bias 15 with no infinity, 0xFF its NaN, 0xFE (114688) its largest
//! and 0x01 (2^-17) its smallest value. Overflow is NaN, or with MODE.FP16_OVFL the largest (as FP8's).

use super::mfma::{Elem, element};
use super::{Ty, put_vector, src32, vput, vsrc};
use crate::{Em, Result, unsupported};
use zlocm_isa::Family;
use zlocm_isa::gfx9::{Format, Inst, Operand};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Small {
    Fp8,
    Bf8,
    Fp6,
    Bf6,
    Fp4,
    E5m3,
}

impl Small {
    fn parse(s: &str) -> Option<Small> {
        Some(match s {
            "fp8" => Small::Fp8,
            "bf8" => Small::Bf8,
            "fp6" => Small::Fp6,
            "bf6" => Small::Bf6,
            "fp4" => Small::Fp4,
            _ => return None,
        })
    }

    fn bits(self) -> u32 {
        match self {
            Small::Fp8 | Small::Bf8 | Small::E5m3 => 8,
            Small::Fp6 | Small::Bf6 => 6,
            Small::Fp4 => 4,
        }
    }

    fn elem(self) -> Elem {
        match self {
            Small::Fp8 => Elem::Fp8,
            Small::Bf8 => Elem::Bf8,
            Small::Fp6 => Elem::Fp6,
            Small::Bf6 => Elem::Bf6,
            Small::Fp4 => Elem::Fp4,
            Small::E5m3 => unreachable!("E5M3 is decoded by `convert` itself"),
        }
    }

    /// Mantissa bits, bias, smallest and largest normal exponents, the NaN code and the out-of-range code.
    fn params(self) -> (u32, i32, i32, i32, u32, u32) {
        match self {
            Small::Fp8 => (3, 7, -6, 8, 0x7F, 0x7F),
            Small::Bf8 => (2, 15, -14, 15, 0x7E, 0x7B),
            Small::Fp6 => (3, 1, 0, 2, 0x1F, 0x1F),
            Small::Bf6 => (2, 3, -2, 4, 0x1F, 0x1F),
            Small::Fp4 => (1, 1, 0, 2, 0x7, 0x7),
            Small::E5m3 => (3, 15, -14, 16, 0xFF, 0xFF),
        }
    }
}

/// A 32- or 16-bit float.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Wide {
    F32,
    F16,
    Bf16,
}

impl Wide {
    fn parse(s: &str) -> Option<Wide> {
        Some(match s {
            "f32" => Wide::F32,
            "f16" => Wide::F16,
            "bf16" => Wide::Bf16,
            _ => return None,
        })
    }

    /// Mantissa bits below which an f32 holding a value of this type has zeros.
    fn low_zeros(self) -> u32 {
        match self {
            Wide::F32 => 0,
            Wide::F16 => 13,
            Wide::Bf16 => 16,
        }
    }
}

/// Whether `convert` translates `i`.
pub(super) fn handles(em: &Em, i: &Inst) -> bool {
    parse(i.name).is_some() || e5m3(em, i).is_some()
}

/// The byte of src0 a VOP3 FP8/BF8 to wider float conversion picks with op_sel[1:0]: gfx1250 numbers it with
/// op_sel[0] as its high bit (LLVM's byte_sel encoding; CDNA5's "OPSEL[0:1]", "Byte select bits are reversed").
pub(super) fn src_byte(em: &Em, i: &Inst) -> u32 {
    let sel = i.mods.op_sel as u32;
    if em.family == Family::Gfx12 { (sel & 1) << 1 | (sel >> 1 & 1) } else { sel & 3 }
}

/// gfx1250's E5M3 forms of FP8 conversions (clamp set).
fn e5m3(em: &Em, i: &Inst) -> Option<Op> {
    if em.family != Family::Gfx12 || !i.mods.clamp {
        return None;
    }
    let (to, from, scaled) = (Small::E5m3, Wide::F32, false);
    Some(match i.name {
        "v_cvt_sr_fp8_f32" => Op::ToSmall { to, from, count: 1, sr: true, scaled, pair: false },
        "v_cvt_pk_fp8_f32" => Op::ToSmall { to, from, count: 2, sr: false, scaled, pair: true },
        "v_cvt_f32_fp8" => Op::F32FromE5m3,
        _ => return None,
    })
}

/// What an instruction converts.
#[derive(Clone, Copy, Debug)]
enum Op {
    /// `count` wide values (of src0, with src1 interleaved for `2xpk16`) to small floats, `sr` stochastically,
    /// `scaled` by an f32 scale operand.
    ToSmall { to: Small, from: Wide, count: u32, sr: bool, scaled: bool, pair: bool },
    /// `count` small floats to wide values times the scale of src1.
    FromSmall { from: Small, to: Wide, count: u32 },
    /// One FP8/BF8 byte to an f16 half (`scaled` by src1).
    F16FromByte { from: Small, scaled: bool },
    /// gfx1250's two FP8/BF8 bytes of a word to two f16s.
    PkF16FromBytes { from: Small },
    /// Stochastic f32 to f16 or bf16: gfx950's one into a half, gfx1250's two packed.
    SrHalf { to: Wide, packed: bool },
    /// gfx1250's E5M3 byte to an f32.
    F32FromE5m3,
}

fn parse(name: &str) -> Option<Op> {
    let rest = name.strip_prefix("v_cvt_")?;
    let mut sr = false;
    let (scaled, rest) = match rest.strip_prefix("scalef32_") {
        Some(r) => (true, r),
        None => (false, rest),
    };
    let rest = match rest.strip_prefix("sr_") {
        Some(r) => {
            sr = true;
            r
        }
        None => rest,
    };
    let (count, rest, pair) = if let Some(r) = rest.strip_prefix("2xpk16_") {
        (32, r, true)
    } else if let Some((pk, r)) = rest.strip_prefix("pk").and_then(|r| r.split_once('_')) {
        (if pk.is_empty() { 2 } else { pk.parse().ok()? }, r, false)
    } else {
        (1, rest, false)
    };
    let (a, b) = rest.split_once('_')?;
    match (Small::parse(a), Wide::parse(a), Small::parse(b), Wide::parse(b)) {
        (Some(to), _, _, Some(from)) => {
            let ok = match (scaled, sr, count) {
                // v_cvt_sr_{fp8,bf8}_{f32,f16} and their scalef32 forms.
                (_, true, 1) => to.bits() == 8 && (scaled || from != Wide::Bf16),
                // v_cvt_scalef32_sr_pk_fp4_*; the RNE one is gfx9.rs's.
                (true, true, 2) => to == Small::Fp4,
                // gfx1250's v_cvt_pk_{fp8,bf8}_f16.
                (false, false, 2) => to.bits() == 8 && from == Wide::F16,
                (true, _, 8) => to.bits() != 6,
                (true, _, 16) => to.bits() == 6,
                (true, _, 32) => to.bits() == 6 && (sr || from != Wide::F32 || pair),
                _ => false,
            };
            ok.then_some(Op::ToSmall { to, from, count, sr, scaled, pair })
        }
        (_, Some(to), Some(from), _) if !sr => match (scaled, count, to) {
            (true, 32, _) if from.bits() == 6 => Some(Op::FromSmall { from, to, count }),
            (true, 1, Wide::F16) if from.bits() == 8 => Some(Op::F16FromByte { from, scaled }),
            (false, 1, Wide::F16) if from.bits() == 8 => Some(Op::F16FromByte { from, scaled }),
            (false, 2, Wide::F16) if from.bits() == 8 => Some(Op::PkF16FromBytes { from }),
            _ => None,
        },
        (_, Some(to), _, Some(Wide::F32)) if sr && !scaled && to != Wide::F32 => match count {
            1 => Some(Op::SrHalf { to, packed: false }),
            2 => Some(Op::SrHalf { to, packed: true }),
            _ => None,
        },
        _ => None,
    }
}

pub(super) fn convert(em: &mut Em, i: &Inst) -> Result<()> {
    let Some(op) = e5m3(em, i).or_else(|| parse(i.name)) else { return unsupported("conversion") };
    let gfx12 = em.family == Family::Gfx12;
    let Operand::V(d) = i.dst else { return unsupported("conversion destination") };
    for h in 0..em.halves {
        let e = em.exec(h);
        match op {
            Op::ToSmall { to, from, count, sr, scaled, pair } => {
                let values = wide_values(em, i, h, from, count, pair)?;
                // Operands after the values: the seed (stochastic forms), then the scale.
                let first = if pair { 2 } else { 1 };
                let seed = if sr { Some(src32(em, i.src[first], h, Ty::B32)?) } else { None };
                let field = if scaled {
                    let s = src32(em, i.src[first + sr as usize], h, Ty::B32)?;
                    let f = em.t();
                    em.line(format!("bfe.u32 {f}, {s}, 23, 8"));
                    f
                } else {
                    "127".to_string()
                };
                let seeds = seed.map(|s| seeds(em, &s, count, gfx12 && count >= 8));
                let codes: Vec<String> = (0..values.len())
                    .map(|k| encode(em, &values[k], &field, seeds.as_ref().map(|r| r[k].as_str()), to, from))
                    .collect();
                let bits = to.bits() * count;
                if bits <= 8 {
                    // Into the byte op_sel[3:2] picks, the others kept.
                    let mut b = codes[0].clone();
                    if count == 2 {
                        b = em.t();
                        em.line(format!("bfi.b32 {b}, {}, {}, 4, 4", codes[1], codes[0]));
                    }
                    put_bits(em, i, h, &b, 8 * (i.mods.op_sel >> 2 & 3) as u32, 8, &e)?;
                } else if bits == 16 {
                    // gfx1250's v_cvt_pk_{fp8,bf8}_f16: into the word op_sel[3] picks.
                    let b = em.t();
                    em.line(format!("bfi.b32 {b}, {}, {}, 8, 8", codes[1], codes[0]));
                    put_bits(em, i, h, &b, 16 * (i.mods.op_sel >> 3 & 1) as u32, 16, &e)?;
                } else {
                    for (k, w) in pack(em, &codes, to.bits()).iter().enumerate() {
                        put(em, i, Operand::V(d + k as u16), h, w, Ty::B32, &e)?;
                    }
                }
            }
            Op::FromSmall { from, to, count } => {
                let factor = factor(em, i, h, 1)?;
                let words = (0..(count * from.bits()).div_ceil(32))
                    .map(|k| word(em, i.src[0], k as u16, h))
                    .collect::<Result<Vec<_>>>()?;
                let mut values = Vec::new();
                for k in 0..count {
                    let (at, off) = ((k * from.bits() / 32) as usize, k * from.bits() % 32);
                    let x = if off + from.bits() > 32 {
                        let t = em.t();
                        em.line(format!("shf.r.clamp.b32 {t}, {}, {}, {off}", words[at], words[at + 1]));
                        element(em, &t, 0, from.elem())
                    } else {
                        element(em, &words[at], off, from.elem())
                    };
                    em.line(format!("mul.rn.f32 {x}, {x}, {factor}"));
                    values.push(x);
                }
                write_wide(em, i, d, h, &values, to, &e)?;
            }
            Op::F16FromByte { from, scaled } => {
                let v = vsrc(em, i, 0, h, Ty::B32)?;
                let byte = src_byte(em, i);
                let b = em.t();
                em.line(format!("bfe.u32 {b}, {v}, {}, 8", 8 * byte));
                let half = if scaled {
                    let x = element(em, &b, 0, from.elem());
                    let f = factor(em, i, h, 1)?;
                    em.line(format!("mul.rn.f32 {x}, {x}, {f}"));
                    to_half(em, &x, Wide::F16)
                } else {
                    small_to_f16(em, &b, from)
                };
                let hi = i.mods.op_sel >> 3 & 1 == 1;
                if gfx12 && !hi {
                    // gfx1250 writes {16'h0, result} (ISA 7.6.2).
                    put(em, i, i.dst, h, &half, Ty::B32, &e)?;
                } else {
                    put_bits(em, i, h, &half, if hi { 16 } else { 0 }, 16, &e)?;
                }
            }
            Op::PkF16FromBytes { from } => {
                let v = vsrc(em, i, 0, h, Ty::B32)?;
                let w = em.t();
                em.line(format!("bfe.u32 {w}, {v}, {}, 16", 16 * (i.mods.op_sel & 1) as u32));
                let (lo, hi) = (em.t(), em.t());
                em.line(format!("bfe.u32 {lo}, {w}, 0, 8; bfe.u32 {hi}, {w}, 8, 8"));
                let (lo, hi) = (small_to_f16(em, &lo, from), small_to_f16(em, &hi, from));
                let r = em.t();
                em.line(format!("bfi.b32 {r}, {hi}, {lo}, 16, 16"));
                put(em, i, i.dst, h, &r, Ty::B32, &e)?;
            }
            Op::SrHalf { to, packed } => {
                if packed {
                    // gfx1250: S0 + S2[15:0] and S1 + S2[31:16] as integers, then truncated.
                    let (x, y, s) = (f32_src(em, i, 0, h)?, f32_src(em, i, 1, h)?, src32(em, i.src[2], h, Ty::B32)?);
                    let (rl, rh) = (em.t(), em.t());
                    em.line(format!("and.b32 {rl}, {s}, 0xFFFF; shr.u32 {rh}, {s}, 16"));
                    let (a, b) = (sr_half(em, &x, &rl, to), sr_half(em, &y, &rh, to));
                    let r = em.t();
                    em.line(format!("bfi.b32 {r}, {b}, {a}, 16, 16"));
                    put(em, i, i.dst, h, &r, Ty::B32, &e)?;
                } else {
                    // gfx950: f32_to_{f16,bf16}_sr is not spelled out; the seed's top bits are added one place
                    // below the kept ones, as for its 8-bit conversions (S1[31:12] for 3 mantissa bits).
                    let (x, s) = (f32_src(em, i, 0, h)?, src32(em, i.src[1], h, Ty::B32)?);
                    let r = em.t();
                    em.line(format!("shr.u32 {r}, {s}, {}", if to == Wide::F16 { 19 } else { 16 }));
                    let v = sr_half(em, &x, &r, to);
                    put_bits(em, i, h, &v, 16 * (i.mods.op_sel >> 3 & 1) as u32, 16, &e)?;
                }
            }
            Op::F32FromE5m3 => {
                let v = vsrc(em, i, 0, h, Ty::B32)?;
                let (b, x, p) = (em.t(), em.t(), em.p());
                // Exponent and mantissa moved to f32's, times 2^(127 - 15); 0xFF is NaN.
                em.line(format!("bfe.u32 {b}, {v}, {}, 8; shl.b32 {x}, {b}, 20", 8 * src_byte(em, i)));
                em.line(format!("mul.rn.f32 {x}, {x}, 0f77800000; setp.eq.u32 {p}, {b}, 255"));
                em.line(format!("@{p} mov.b32 {x}, 0x7FC00000"));
                put(em, i, i.dst, h, &x, Ty::F32, &e)?;
            }
        }
    }
    Ok(())
}

/// The `count` wide source values as f32 bits: from consecutive registers of src0 (f32) or their halves (16-bit
/// types, low first); with `pair` src0's and src1's alternate.
fn wide_values(em: &mut Em, i: &Inst, h: usize, from: Wide, count: u32, pair: bool) -> Result<Vec<String>> {
    let reg = |em: &mut Em, k: u32| -> Result<String> {
        let (n, k) = if pair { ((k % 2) as usize, k / 2) } else { (0, k) };
        let per = if from == Wide::F32 { 1 } else { 2 };
        match (i.mods.dpp, n, k / per) {
            // DPP reads src0's register from another lane.
            (Some(_), 0, 0) => vsrc(em, i, 0, h, Ty::B32),
            (Some(_), 0, _) => unsupported("DPP source of several registers"),
            _ => word(em, i.src[n], (k / per) as u16, h),
        }
    };
    let mut out = Vec::new();
    for k in 0..count {
        let v = reg(em, k)?;
        let x = match from {
            Wide::F32 => {
                let src = if pair { k % 2 } else { 0 } as usize;
                sign_mods(em, i, src, v)
            }
            _ => {
                // A single 16-bit value is the half op_sel[0] picks; packed ones go low, high.
                let hi = if count == 1 { i.mods.op_sel & 1 == 1 } else { k % 2 == 1 };
                let v = half_mods(em, i, v);
                half_bits(em, &v, hi, from)
            }
        };
        out.push(x);
    }
    Ok(out)
}

/// The 32-bit src0 `v` of 16-bit floats with its VOP3 abs and neg, on the sign bits of both halves (of a NaN
/// too): the ISA applies them to the operand's 16-bit value, whichever half the instruction reads.
pub(super) fn half_mods(em: &mut Em, i: &Inst, v: String) -> String {
    let (abs, neg) = (i.mods.abs & 1 == 1, i.mods.neg & 1 == 1);
    if i.format != Format::Vop3 || !(abs || neg) {
        return v;
    }
    let t = em.t();
    em.line(format!("and.b32 {t}, {v}, {}", if abs { "0x7FFF7FFF" } else { "0xFFFFFFFF" }));
    if neg {
        em.line(format!("xor.b32 {t}, {t}, 0x80008000"));
    }
    t
}

/// The f32 source `k` of a vector instruction (DPP's lane for src0) with its VOP3 abs and neg on the sign bit.
pub(super) fn signed_f32(em: &mut Em, i: &Inst, k: usize, h: usize) -> Result<String> {
    let v = vsrc(em, i, k, h, Ty::B32)?;
    let v = in_register(em, v);
    Ok(sign_mods(em, i, k, v))
}

/// The 32-bit bits `v` of a source in a register, as f32 instructions take it.
fn in_register(em: &mut Em, v: String) -> String {
    if v.starts_with('%') {
        return v;
    }
    let t = em.t();
    em.line(format!("mov.b32 {t}, {v}"));
    t
}

/// The f32 source `k` with its VOP3 abs and neg, which act on the sign bit (of a NaN too).
fn f32_src(em: &mut Em, i: &Inst, k: usize, h: usize) -> Result<String> {
    let v = if k == 0 && i.mods.dpp.is_some() { vsrc(em, i, 0, h, Ty::B32)? } else { src32(em, i.src[k], h, Ty::B32)? };
    let v = in_register(em, v);
    Ok(sign_mods(em, i, k, v))
}

fn sign_mods(em: &mut Em, i: &Inst, k: usize, v: String) -> String {
    let (abs, neg) = (i.mods.abs >> k & 1 == 1, i.mods.neg >> k & 1 == 1);
    if i.format != Format::Vop3 || !(abs || neg) {
        return v;
    }
    let t = em.t();
    em.line(format!("and.b32 {t}, {v}, {}", if abs { "0x7FFFFFFF" } else { "0xFFFFFFFF" }));
    if neg {
        em.line(format!("xor.b32 {t}, {t}, 0x80000000"));
    }
    t
}

/// The f32 bits of the f16 or bf16 half (`hi`) of `v`, a NaN keeping its sign.
fn half_bits(em: &mut Em, v: &str, hi: bool, from: Wide) -> String {
    let x = em.t();
    if from == Wide::Bf16 {
        if hi {
            em.line(format!("and.b32 {x}, {v}, 0xFFFF0000"));
        } else {
            em.line(format!("shl.b32 {x}, {v}, 16"));
        }
        return x;
    }
    let s = em.t();
    em.line(format!(
        "{{ .reg .b16 %l, %h; mov.b32 {{%l, %h}}, {v}; cvt.f32.f16 {x}, {}; }}",
        if hi { "%h" } else { "%l" }
    ));
    em.line(format!(
        "shl.b32 {s}, {v}, {}; and.b32 {s}, {s}, 0x80000000; or.b32 {x}, {x}, {s}",
        if hi { 0 } else { 16 }
    ));
    x
}

/// The seeds of `count` values of a stochastic conversion from `seed`: V_PRNG_B32 applied k times for value k
/// (gfx950), or on gfx1250's 8- and 16-value forms (`halves`) half k % 2 of it applied k / 2 times. The ISA leaves
/// how a 16-bit half takes part unsaid; it is taken here as the seed's top half, the bits a 32-bit seed's rounding
/// uses.
fn seeds(em: &mut Em, seed: &str, count: u32, halves: bool) -> Vec<String> {
    let mut r = seed.to_string();
    let mut out = Vec::new();
    for k in 0..count {
        if k > 0 && (!halves || k % 2 == 0) {
            let (n, t) = (em.t(), em.t());
            em.line(format!("shl.b32 {n}, {r}, 1; shr.s32 {t}, {r}, 31; and.b32 {t}, {t}, 197; xor.b32 {n}, {n}, {t}"));
            r = n;
        }
        if halves {
            let t = em.t();
            let op = if k % 2 == 0 { "shl.b32" } else { "and.b32" };
            em.line(format!("{op} {t}, {r}, {}", if k % 2 == 0 { "16" } else { "0xFFFF0000" }));
            out.push(t);
        } else {
            out.push(r.clone());
        }
    }
    out
}

/// The small-float code (in the low bits) of the f32 bits `x` of a `from` value, scaled by the E8M0 exponent
/// `field` (127 for none), rounded to nearest even or with the seed `seed`. One function of the module per kind.
fn encode(em: &mut Em, x: &str, field: &str, seed: Option<&str>, to: Small, from: Wide) -> String {
    let name = format!("zlocm_enc_{to:?}_{from:?}_{}", if seed.is_some() { "sr" } else { "rne" }).to_lowercase();
    let args = [x.to_string(), field.to_string(), seed.unwrap_or("0").to_string()];
    let out = em.outline(&name, &args, None, false, |em| {
        let (x, f, r) = (em.v(0, 0), em.v(1, 0), em.v(2, 0));
        Ok(vec![encode_inline(em, &x, &f, seed.map(|_| r.as_str()), to, from)])
    });
    let code = out.expect("the conversion has no failure").remove(0);
    match to {
        Small::Fp8 => super::fp8_overflow(em, &code, x, Some(field), 0x7F),
        Small::E5m3 => super::fp8_overflow(em, &code, x, Some(field), 0xFF),
        _ => {}
    }
    code
}

fn encode_inline(em: &mut Em, x: &str, f: &str, seed: Option<&str>, to: Small, from: Wide) -> String {
    let (mb, bias, min, max, nan, over) = to.params();
    let k = 23 - mb;
    let [a, sg, ef, m, c, t, ex, diff, m24, sh, ms, cy, code] = std::array::from_fn(|_| em.t());
    let [pd, ps, p] = std::array::from_fn(|_| em.p());
    em.line(format!("and.b32 {a}, {x}, 0x7FFFFFFF; shr.u32 {sg}, {x}, 31; shl.b32 {sg}, {sg}, {}", to.bits() - 1));
    // Exponent and mantissa, a subnormal normalized; minus the scale's exponent.
    em.line(format!("shr.u32 {ef}, {a}, 23; and.b32 {m}, {a}, 0x7FFFFF; setp.eq.u32 {pd}, {ef}, 0"));
    em.line(format!("clz.b32 {c}, {m}; sub.s32 {c}, {c}, 8; shl.b32 {t}, {m}, {c}; and.b32 {t}, {t}, 0x7FFFFF"));
    em.line(format!("selp.b32 {m}, {t}, {m}, {pd}; sub.s32 {ex}, {ef}, 127; sub.s32 {t}, -126, {c}"));
    em.line(format!("selp.b32 {ex}, {t}, {ex}, {pd}; sub.s32 {ex}, {ex}, {f}; add.s32 {ex}, {ex}, 127"));
    // Below the smallest normal exponent: the significand shifted down (`lost` what falls off).
    em.line(format!("setp.lt.s32 {ps}, {ex}, {min}; sub.s32 {diff}, {min}, {ex}; min.s32 {diff}, {diff}, 31"));
    em.line(format!("max.s32 {diff}, {diff}, 0; or.b32 {m24}, {m}, 0x800000; shr.u32 {sh}, {m24}, {diff}"));
    em.line(format!("selp.b32 {ms}, {sh}, {m}, {ps}"));
    match seed {
        Some(r) => {
            let rr = em.t();
            em.line(format!("shr.u32 {rr}, {r}, {}", 9 + mb));
            if from.low_zeros() > 0 {
                em.line(format!("and.b32 {rr}, {rr}, {}", !((1u32 << from.low_zeros()) - 1)));
            }
            em.line(format!("add.u32 {ms}, {ms}, {rr}"));
        }
        None => {
            // To nearest even: bits lost below the significand count as a sticky bit 0.
            em.line(format!("shl.b32 {t}, {sh}, {diff}; setp.ne.u32 {p}, {t}, {m24}; and.pred {p}, {p}, {ps}"));
            em.line(format!("selp.b32 {t}, 1, 0, {p}; or.b32 {ms}, {ms}, {t}"));
            em.line(format!(
                "bfe.u32 {t}, {ms}, {k}, 1; add.u32 {ms}, {ms}, {t}; add.u32 {ms}, {ms}, {}",
                (1u32 << (k - 1)) - 1
            ));
        }
    }
    // A carry out of the significand is one more in the exponent.
    em.line(format!("setp.ge.u32 {p}, {ms}, 0x800000; selp.b32 {cy}, 1, 0, {p}"));
    em.line(format!("bfe.u32 {code}, {ms}, {k}, {mb}; add.s32 {t}, {ex}, {}; add.s32 {t}, {t}, {cy}", bias));
    em.line(format!("selp.b32 {t}, {cy}, {t}, {ps}; shl.b32 {t}, {t}, {mb}; or.b32 {code}, {code}, {t}"));
    em.line(format!("add.s32 {t}, {ex}, {cy}; setp.gt.s32 {p}, {t}, {max}; selp.b32 {code}, {over}, {code}, {p}"));
    em.line(format!("setp.eq.u32 {p}, {a}, 0; selp.b32 {code}, 0, {code}, {p}"));
    em.line(format!("setp.eq.u32 {p}, {a}, 0x7F800000; selp.b32 {code}, {over}, {code}, {p}"));
    em.line(format!("setp.gt.u32 {p}, {a}, 0x7F800000; @{p} mov.b32 {code}, {nan}"));
    em.line(format!("setp.eq.u32 {p}, {f}, 255; @{p} mov.b32 {code}, {nan}"));
    if to == Small::E5m3 {
        // E5M3 has no sign; the ISA leaves negative inputs unsaid: taken as 0, as AMD's float to unsigned
        // conversions saturate them (a NaN stays NaN).
        em.line(format!("setp.lt.s32 {p}, {x}, 0; setp.le.u32 {pd}, {a}, 0x7F800000; and.pred {p}, {p}, {pd}"));
        em.line(format!("@{p} mov.b32 {code}, 0"));
    } else {
        em.line(format!("or.b32 {code}, {code}, {sg}"));
    }
    code
}

/// `codes` of `bits` each packed from bit 0 up into words.
fn pack(em: &mut Em, codes: &[String], bits: u32) -> Vec<String> {
    let n = (codes.len() as u32 * bits).div_ceil(32) as usize;
    let words: Vec<String> = (0..n).map(|_| em.t()).collect();
    for w in &words {
        em.line(format!("mov.b32 {w}, 0"));
    }
    let t = em.t();
    for (k, c) in codes.iter().enumerate() {
        let (at, off) = ((k as u32 * bits / 32) as usize, k as u32 * bits % 32);
        em.line(format!("shl.b32 {t}, {c}, {off}; or.b32 {}, {}, {t}", words[at], words[at]));
        if off + bits > 32 {
            em.line(format!("shr.u32 {t}, {c}, {}; or.b32 {}, {}, {t}", 32 - off, words[at + 1], words[at + 1]));
        }
    }
    words
}

/// Register `k` of the source `o` of several registers: of a VGPR or SGPR range, or of a constant (null reads 0).
/// The ISA sign-extends integer constants for 64-bit sources and gives none wider; taken here as sign-extended,
/// float constants and literals in the low word with zeros above.
pub(super) fn word(em: &mut Em, o: Operand, k: u16, h: usize) -> Result<String> {
    let v = match o {
        Operand::V(n) => return Ok(em.v(n + k, h)),
        Operand::S(n) => return src32(em, Operand::S(n + k as u8), h, Ty::B32),
        _ if k == 0 => src32(em, o, h, Ty::B32)?,
        Operand::Int(x) if x < 0 => "0xFFFFFFFF".to_string(),
        _ => "0".to_string(),
    };
    // In a register, as instructions such as bfe take their source.
    let t = em.t();
    em.line(format!("mov.b32 {t}, {v}"));
    Ok(t)
}

/// A result written to `dst` under `e`, through the instruction's DPP row and bank masks if it has them.
pub(super) fn put(em: &mut Em, i: &Inst, dst: Operand, h: usize, v: &str, ty: Ty, e: &str) -> Result<()> {
    if i.mods.dpp.is_none() {
        return put_vector(em, dst, h, v, ty, e);
    }
    vput(em, &Inst { dst, ..i.clone() }, h, v, ty, e)
}

/// `v`'s low `len` bits into the destination at bit `at`, its other bits kept.
fn put_bits(em: &mut Em, i: &Inst, h: usize, v: &str, at: u32, len: u32, e: &str) -> Result<()> {
    let cur = src32(em, i.dst, h, Ty::B32)?;
    let r = em.t();
    em.line(format!("bfi.b32 {r}, {v}, {cur}, {at}, {len}"));
    put(em, i, i.dst, h, &r, Ty::B32, e)
}

/// The power of two of the E8M0 exponent of src `k` (an f32): 2^(e - 127), 2^-127 for 0, NaN for 255.
fn factor(em: &mut Em, i: &Inst, h: usize, k: usize) -> Result<String> {
    let s = src32(em, i.src[k], h, Ty::B32)?;
    Ok(super::scale_factor(em, &s))
}

/// The f32 `x` rounded to an f16 or bf16 (in the low 16 bits).
fn to_half(em: &mut Em, x: &str, to: Wide) -> String {
    let r = em.t();
    let ty = if to == Wide::Bf16 { "bf16" } else { "f16" };
    em.line(format!("{{ .reg .b16 %c; cvt.rn.{ty}.f32 %c, {x}; cvt.u32.u16 {r}, %c; }}"));
    r
}

/// The f16 (low 16 bits) of the FP8 or BF8 byte `b`: exact; a BF8 is an f16's high byte.
fn small_to_f16(em: &mut Em, b: &str, from: Small) -> String {
    if from == Small::Bf8 {
        let r = em.t();
        em.line(format!("shl.b32 {r}, {b}, 8"));
        return r;
    }
    let x = element(em, b, 0, Elem::Fp8);
    to_half(em, &x, Wide::F16)
}

/// f32 values to registers from `d`: f32s one each, f16s or bf16s two each.
fn write_wide(em: &mut Em, i: &Inst, d: u16, h: usize, values: &[String], to: Wide, e: &str) -> Result<()> {
    if to == Wide::F32 {
        for (k, v) in values.iter().enumerate() {
            put(em, i, Operand::V(d + k as u16), h, v, Ty::F32, e)?;
        }
        return Ok(());
    }
    let ty = if to == Wide::Bf16 { "bf16x2" } else { "f16x2" };
    for (k, pair) in values.chunks(2).enumerate() {
        let r = em.t();
        em.line(format!("cvt.rn.{ty}.f32 {r}, {}, {}", pair[1], pair[0]));
        put(em, i, Operand::V(d + k as u16), h, &r, Ty::B32, e)?;
    }
    Ok(())
}

/// The f16 or bf16 (low 16 bits) of the f32 `x` with the integer `r` added to its bits and the rest truncated
/// (bf16: the high half; f16: rounded toward zero). Infinities and NaNs are converted unchanged.
fn sr_half(em: &mut Em, x: &str, r: &str, to: Wide) -> String {
    let (s, p, q, out) = (em.t(), em.p(), em.p(), em.t());
    em.line(format!(
        "and.b32 {s}, {x}, 0x7FFFFFFF; setp.lt.u32 {p}, {s}, 0x7F800000; setp.gt.u32 {q}, {s}, 0x7F800000"
    ));
    em.line(format!("add.u32 {s}, {x}, {r}; selp.b32 {s}, {s}, {x}, {p}"));
    if to == Wide::Bf16 {
        em.line(format!("shr.u32 {out}, {s}, 16"));
        // A NaN stays one (its payload's top bits may be zero).
        em.line(format!("@{q} or.b32 {out}, {out}, 0x40"));
    } else {
        em.line(format!("{{ .reg .b16 %c; cvt.rz.f16.f32 %c, {s}; cvt.u32.u16 {out}, %c; }}"));
    }
    out
}
