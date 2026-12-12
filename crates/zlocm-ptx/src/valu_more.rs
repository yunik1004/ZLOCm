//! Vector instructions outside `gfx9.rs`'s table, shared by gfx950 and gfx1250 where both have them: 16-bit ops with
//! their VOP3 `op_sel` and high-half rules, cube map, SAD and byte-packing ops, normalized conversions. Semantics are
//! the CDNA3/CDNA4 ISA pseudocode (the CDNA2 ISA for `v_screen_partition_4se_b32` and the legacy exp/log).

use super::{
    Em, Format, Inst, Operand, Result, Ty, float_mods, output_mods, src, src32, src64, unsupported, vput, vsrc,
};

/// What a 16-bit result does to the other half of its destination register.
#[derive(Clone, Copy, PartialEq, Eq)]
enum High {
    /// Zeroed (GFX9's VOP1/VOP2 16-bit ops).
    Zero,
    /// Kept (GFX10+ 16-bit ops, GFX9's VOP3 op_sel ops).
    Keep,
    /// The `_legacy` f16 ops: zeroed, unless op_sel[3] puts the result in the high half, which keeps the low one.
    Legacy,
}

/// `v_screen_partition_4se_b32`'s 256-entry table of 4-bit SE masks (CDNA2 ISA), one hex digit each.
const SCREEN_PARTITION: &str = concat!(
    "137f5fff7fffffff",
    "f26efafffbffffff",
    "df4cff5fffdfffff",
    "9bf8fffafffeffff",
    "ffff4cdf6fffefff",
    "fffff89bf99ffdff",
    "ffff7f13ff9fffbf",
    "ffff6ef26ff6fff7",
    "bfffffff23bfafff",
    "f7fffffff19df5ff",
    "ffefffffef8cffaf",
    "fffdffff67f4fff5",
    "9fffdfffffff8cef",
    "f66ffefffffff467",
    "ff6fff7fffffbf23",
    "9ff9fffbffff9df1",
);

/// Translates `i` if it is one of this module's instructions.
pub(super) fn inst(em: &mut Em, i: &Inst) -> Option<Result<()>> {
    let gfx9 = em.family == zlocm_isa::Family::Gfx9;
    let high = match i.name {
        "v_add_i16" | "v_sub_i16" | "v_med3_f16" | "v_ashr_pk_i8_i32" | "v_ashr_pk_u8_i32" | "v_fmamk_f16"
        | "v_fmaak_f16" => High::Keep,
        "v_madmk_f16" | "v_madak_f16" => High::Zero,
        // GFX9 zeroes the high half of 16-bit VOP1 results (LLVM's zeroesHigh16BitsOfDest lists the frexp ones; the
        // norm conversions are taken to do the same), GFX10+ keeps it.
        "v_frexp_mant_f16" | "v_frexp_exp_i16_f16" | "v_cvt_norm_i16_f16" | "v_cvt_norm_u16_f16" => {
            if gfx9 {
                High::Zero
            } else {
                High::Keep
            }
        }
        "v_mad_legacy_f16"
        | "v_fma_legacy_f16"
        | "v_div_fixup_legacy_f16"
        | "v_mad_legacy_u16"
        | "v_mad_legacy_i16" => High::Legacy,
        "v_mad_u16" | "v_mad_i16" => High::Keep,
        "v_mad_u32_u16" | "v_mad_i32_i16" => return Some(word(em, i)),
        // With clamp; without, they are rows of gfx9.rs's table.
        "v_mul_i32_i24" | "v_mul_u32_u24" | "v_mad_i32_i24" | "v_mad_u32_u24"
            if i.mods.clamp && i.format == Format::Vop3 =>
        {
            return Some(word(em, i));
        }
        "v_log_legacy_f32" => {
            // As v_log_f32 (the CDNA2 ISA: log2 with legacy semantics; GCN's pseudocode is v_log_f32's).
            return Some(super::valu(em, &Inst { name: "v_log_f32", ..i.clone() }));
        }
        "v_qsad_pk_u16_u8" | "v_mqsad_pk_u16_u8" | "v_mqsad_u32_u8" => return Some(qsad(em, i)),
        "v_cvt_off_f32_i4"
        | "v_prng_b32"
        | "v_screen_partition_4se_b32"
        | "v_exp_legacy_f32"
        | "v_cubeid_f32"
        | "v_cubesc_f32"
        | "v_cubetc_f32"
        | "v_cubema_f32"
        | "v_lerp_u8"
        | "v_sad_u8"
        | "v_sad_hi_u8"
        | "v_sad_u16"
        | "v_sad_u32"
        | "v_msad_u8"
        | "v_cvt_pk_u8_f32"
        | "v_cvt_pkaccum_u8_f32"
        | "v_cvt_pknorm_i16_f32"
        | "v_cvt_pknorm_u16_f32"
        | "v_cvt_pk_norm_i16_f32"
        | "v_cvt_pk_norm_u16_f32"
        | "v_cvt_pknorm_i16_f16"
        | "v_cvt_pknorm_u16_f16"
        | "v_cvt_pk_norm_i16_f16"
        | "v_cvt_pk_norm_u16_f16"
        | "v_cvt_pk_i16_f32"
        | "v_cvt_pk_u16_f32" => return Some(word(em, i)),
        _ => return None,
    };
    Some(half(em, i, high))
}

/// Source `k` as a 16-bit value in the low half (the bits above are not defined): the half VOP3 `op_sel` picks,
/// with the float modifiers when `float`.
fn src16(em: &mut Em, i: &Inst, k: usize, h: usize, float: bool) -> Result<String> {
    if i.format != Format::Vop3 || i.mods.op_sel >> k & 1 == 0 {
        return vsrc(em, i, k, h, if float { Ty::F16 } else { Ty::B32 });
    }
    let raw = if i.mods.dpp.is_some() { vsrc(em, i, k, h, Ty::B32)? } else { src32(em, i.src[k], h, Ty::F16)? };
    let t = em.t();
    em.line(format!("shr.u32 {t}, {raw}, 16"));
    Ok(if float { float_mods(em, t, Ty::F16, i.mods.abs >> k & 1 == 1, i.mods.neg >> k & 1 == 1) } else { t })
}

/// The f32 value of the f16 in the low half of `x`.
fn h2f(em: &mut Em, x: &str) -> String {
    let f = em.t();
    em.line(format!("{{ .reg .b16 %a; cvt.u16.u32 %a, {x}; cvt.f32.f16 {f}, %a; }}"));
    f
}

/// `f` rounded to f16, in the low half.
fn f2h(em: &mut Em, f: &str) -> String {
    let r = em.t();
    em.line(format!("{{ .reg .b16 %a; cvt.rn.f16.f32 %a, {f}; cvt.u32.u16 {r}, %a; }}"));
    r
}

/// A VOP3 f16 result with its output modifiers (omod, then clamp to [0, 1], NaN to 0).
fn out16(em: &mut Em, i: &Inst, r: String) -> String {
    if i.format != Format::Vop3 || (i.mods.omod == 0 && !i.mods.clamp) {
        return r;
    }
    let o = em.t();
    let scale = ["", "0x4000", "0x4400", "0x3800"][i.mods.omod as usize & 3];
    let mut text = format!("{{ .reg .b16 %a, %k; cvt.u16.u32 %a, {r}; ");
    if !scale.is_empty() {
        text += &format!("mov.b16 %k, {scale}; mul.rn.f16 %a, %a, %k; ");
    }
    if i.mods.clamp {
        text += "mov.b16 %k, 0; max.f16 %a, %a, %k; mov.b16 %k, 0x3C00; min.f16 %a, %a, %k; ";
    }
    em.line(format!("{text}cvt.u32.u16 {o}, %a; }}"));
    o
}

/// The f16 operation `op` (`$0`..`$2` the b16 operands, `%r` the result) on the low halves of `srcs`. The block's
/// registers are `%h`-named: `%s<n>` would hide the SGPRs a source may name.
fn f16_op(em: &mut Em, srcs: &[String], op: &str) -> String {
    let r = em.t();
    let mut text = String::from("{ .reg .b16 %hr, %h0, %h1, %h2; ");
    for (k, s) in srcs.iter().enumerate() {
        text += &format!("cvt.u16.u32 %h{k}, {s}; ");
    }
    let op = op.replace("%r", "%hr").replace("$0", "%h0").replace("$1", "%h1").replace("$2", "%h2");
    em.line(format!("{text}{op}; cvt.u32.u16 {r}, %hr; }}"));
    r
}

/// The 16-bit result `r` (low half) placed in the destination register as `high` and VOP3 op_sel[3] say.
fn place16(em: &mut Em, i: &Inst, h: usize, r: &str, high: High) -> Result<String> {
    let lo = em.t();
    em.line(format!("and.b32 {lo}, {r}, 0xFFFF"));
    let to_high = i.format == Format::Vop3 && i.mods.op_sel >> 3 & 1 == 1;
    if high != High::Keep && !to_high {
        return Ok(lo);
    }
    let (cur, d) = (src(em, i.dst, h, Ty::B32)?, em.t());
    if to_high {
        em.line(format!("prmt.b32 {d}, {cur}, {lo}, 0x5410"));
    } else {
        em.line(format!("prmt.b32 {d}, {lo}, {cur}, 0x7610"));
    }
    Ok(d)
}

/// Instructions with a 16-bit result.
fn half(em: &mut Em, i: &Inst, high: High) -> Result<()> {
    for h in 0..em.halves {
        let r = match i.name {
            "v_add_i16" | "v_sub_i16" => {
                let (a, b, r) = (src16(em, i, 0, h, false)?, src16(em, i, 1, h, false)?, em.t());
                let op = &i.name[2..5];
                if i.mods.clamp && i.format == Format::Vop3 {
                    // Clamp saturates to the signed 16-bit range (LLVM selects saddsat / ssubsat to it).
                    let (x, y) = (em.t(), em.t());
                    em.line(format!("bfe.s32 {x}, {a}, 0, 16; bfe.s32 {y}, {b}, 0, 16; {op}.s32 {r}, {x}, {y}"));
                    em.line(format!("min.s32 {r}, {r}, 32767; max.s32 {r}, {r}, -32768"));
                } else {
                    em.line(format!("{op}.u32 {r}, {a}, {b}"));
                }
                r
            }
            "v_mad_u16" | "v_mad_i16" | "v_mad_legacy_u16" | "v_mad_legacy_i16" => {
                // Clamp saturates in the 16-bit domain (CDNA4 ISA: "Supports saturation"), computed exactly in 32 bits.
                let s = [src16(em, i, 0, h, false)?, src16(em, i, 1, h, false)?, src16(em, i, 2, h, false)?];
                let (ext, ty) = if i.name.contains("_i16") { ("s32", "s") } else { ("u32", "u") };
                let r = em.t();
                let v: Vec<String> = s
                    .iter()
                    .map(|x| {
                        let t = em.t();
                        em.line(format!("bfe.{ext} {t}, {x}, 0, 16"));
                        t
                    })
                    .collect();
                em.line(format!("mad.lo.{ty}32 {r}, {}, {}, {}", v[0], v[1], v[2]));
                if i.mods.clamp && i.format == Format::Vop3 {
                    let (lo, hi) = if ty == "s" { (-32768, 32767) } else { (0, 65535) };
                    em.line(format!("min.{ty}32 {r}, {r}, {hi}; max.{ty}32 {r}, {r}, {lo}"));
                }
                r
            }
            "v_ashr_pk_i8_i32" | "v_ashr_pk_u8_i32" => {
                let (a, b, s) = (vsrc(em, i, 0, h, Ty::I32)?, vsrc(em, i, 1, h, Ty::I32)?, vsrc(em, i, 2, h, Ty::U32)?);
                let (n, x, y, r) = (em.t(), em.t(), em.t(), em.t());
                let (lo, hi) = if i.name.contains("i8") { (-128, 127) } else { (0, 255) };
                em.line(format!("and.b32 {n}, {s}, 31; shr.s32 {x}, {a}, {n}; shr.s32 {y}, {b}, {n}"));
                em.line(format!("max.s32 {x}, {x}, {lo}; min.s32 {x}, {x}, {hi}; and.b32 {x}, {x}, 0xFF"));
                em.line(format!("max.s32 {y}, {y}, {lo}; min.s32 {y}, {y}, {hi}; and.b32 {y}, {y}, 0xFF"));
                em.line(format!("shl.b32 {y}, {y}, 8; or.b32 {r}, {x}, {y}"));
                r
            }
            "v_med3_f16" => {
                let s = [src16(em, i, 0, h, true)?, src16(em, i, 1, h, true)?, src16(em, i, 2, h, true)?];
                // With a NaN source, v_min3_f16 (whose min ignores a NaN operand); else the median.
                let r = f16_op(
                    em,
                    &s,
                    "{ .reg .b16 %x, %y; .reg .pred %n, %m; min.f16 %x, $0, $1; max.f16 %y, $0, $1; \
                     min.f16 %y, %y, $2; max.f16 %r, %x, %y; min.f16 %x, %x, $2; setp.nan.f16 %n, $0, $1; \
                     setp.nan.f16 %m, $2, $2; or.pred %n, %n, %m; @%n mov.b16 %r, %x; }",
                );
                out16(em, i, r)
            }
            "v_mad_legacy_f16" | "v_fma_legacy_f16" => {
                let s = [src16(em, i, 0, h, true)?, src16(em, i, 1, h, true)?, src16(em, i, 2, h, true)?];
                let op = if i.name == "v_mad_legacy_f16" {
                    "mul.rn.f16 %r, $0, $1; add.rn.f16 %r, %r, $2"
                } else {
                    "fma.rn.f16 %r, $0, $1, $2"
                };
                let r = f16_op(em, &s, op);
                out16(em, i, r)
            }
            "v_div_fixup_legacy_f16" => {
                // As v_div_fixup_f16 here: the numerator (src2) divided exactly by the denominator (src1).
                let (n, d) = (src16(em, i, 2, h, true)?, src16(em, i, 1, h, true)?);
                let (n, d, q) = (h2f(em, &n), h2f(em, &d), em.t());
                em.line(format!("div.rn.f32 {q}, {n}, {d}"));
                let r = f2h(em, &q);
                out16(em, i, r)
            }
            "v_madmk_f16" | "v_madak_f16" | "v_fmamk_f16" | "v_fmaak_f16" => {
                // The constant K is src2; madmk / fmamk multiply by it, madak / fmaak add it.
                let s = [vsrc(em, i, 0, h, Ty::F16)?, vsrc(em, i, 1, h, Ty::F16)?, vsrc(em, i, 2, h, Ty::F16)?];
                let op = match i.name {
                    "v_madmk_f16" => "mul.rn.f16 %r, $0, $2; add.rn.f16 %r, %r, $1",
                    "v_madak_f16" => "mul.rn.f16 %r, $0, $1; add.rn.f16 %r, %r, $2",
                    "v_fmamk_f16" => "fma.rn.f16 %r, $0, $2, $1",
                    _ => "fma.rn.f16 %r, $0, $1, $2",
                };
                f16_op(em, &s, op)
            }
            "v_frexp_mant_f16" | "v_frexp_exp_i16_f16" => {
                // In f32, where every f16 (subnormals too) is normal: the significand in [0.5, 1) or the exponent;
                // an infinity or NaN is returned as it is (exponent 0), as is a zero.
                let x = src16(em, i, 0, h, true)?;
                let f = h2f(em, &x);
                let (b, p, q) = (em.t(), em.p(), em.p());
                em.line(format!(
                    "and.b32 {b}, {f}, 0x7FFFFFFF; setp.eq.u32 {p}, {b}, 0; setp.ge.u32 {q}, {b}, 0x7F800000"
                ));
                em.line(format!("or.pred {p}, {p}, {q}"));
                if i.name == "v_frexp_mant_f16" {
                    let m = em.t();
                    em.line(format!("and.b32 {m}, {f}, 0x807FFFFF; or.b32 {m}, {m}, 0x3F000000"));
                    let r = f2h(em, &m);
                    em.line(format!("@{p} mov.b32 {r}, {x}"));
                    out16(em, i, r)
                } else {
                    let r = em.t();
                    em.line(format!("bfe.u32 {r}, {f}, 23, 8; sub.s32 {r}, {r}, 126; @{p} mov.b32 {r}, 0"));
                    r
                }
            }
            "v_cvt_norm_i16_f16" | "v_cvt_norm_u16_f16" => {
                let x = src16(em, i, 0, h, true)?;
                let f = h2f(em, &x);
                norm(em, &f, i.name.contains("_i16"))
            }
            _ => return unsupported("vector instruction"),
        };
        let v = place16(em, i, h, &r, high)?;
        let e = em.exec(h);
        vput(em, i, h, &v, Ty::B32, &e)?;
    }
    Ok(())
}

/// `f32_to_snorm` / `f32_to_unorm` of f32 `f`: f times 32767 (65535) rounded to the nearest even integer and
/// saturated to [-32767, 32767] ([0, 65535]), NaN 0 (as GCN's pseudocode has it); the product is exact in f64.
fn norm(em: &mut Em, f: &str, signed: bool) -> String {
    let (d, r, p) = (em.d(), em.t(), em.p());
    if signed {
        em.line(format!("cvt.f64.f32 {d}, {f}; mul.rn.f64 {d}, {d}, 0d40DFFFC000000000; cvt.rni.s32.f64 {r}, {d}"));
        em.line(format!("min.s32 {r}, {r}, 32767; max.s32 {r}, {r}, -32767; and.b32 {r}, {r}, 0xFFFF"));
    } else {
        em.line(format!("cvt.f64.f32 {d}, {f}; mul.rn.f64 {d}, {d}, 0d40EFFFE000000000; cvt.rni.u32.f64 {r}, {d}"));
        em.line(format!("min.u32 {r}, {r}, 65535"));
    }
    em.line(format!("setp.nan.f32 {p}, {f}, {f}; @{p} mov.b32 {r}, 0"));
    r
}

/// |a - b| of unsigned values.
fn absdiff(em: &mut Em, a: &str, b: &str) -> String {
    let (x, y) = (em.t(), em.t());
    em.line(format!("max.u32 {x}, {a}, {b}; min.u32 {y}, {a}, {b}; sub.u32 {x}, {x}, {y}"));
    x
}

/// The sum of |a - b| over the four bytes (`masked`: leaving out those where b's byte is 0, `v_msad_u8`).
fn sad_bytes(em: &mut Em, a: &str, b: &str, masked: bool) -> String {
    let sum = em.t();
    em.line(format!("mov.b32 {sum}, 0"));
    for k in 0..4 {
        let (x, y) = (em.t(), em.t());
        em.line(format!("bfe.u32 {x}, {a}, {}, 8; bfe.u32 {y}, {b}, {}, 8", 8 * k, 8 * k));
        let d = absdiff(em, &x, &y);
        if masked {
            let p = em.p();
            em.line(format!("setp.eq.u32 {p}, {y}, 0; @{p} mov.b32 {d}, 0"));
        }
        em.line(format!("add.u32 {sum}, {sum}, {d}"));
    }
    sum
}

/// `acc + x`, saturated at `max` with clamp, else wrapping (truncated to `max`'s width). The ISA leaves clamp on
/// these SAD ops undescribed; it is taken to saturate the unsigned result, as it does for v_add_u32.
fn accumulate(em: &mut Em, acc: &str, x: &str, clamp: bool, max: u32) -> String {
    let r = em.t();
    if max == u32::MAX {
        if clamp {
            em.line(format!("not.b32 {r}, {acc}; min.u32 {r}, {r}, {x}; add.u32 {r}, {r}, {acc}"));
        } else {
            em.line(format!("add.u32 {r}, {acc}, {x}"));
        }
    } else {
        em.line(format!("add.u32 {r}, {acc}, {x}"));
        em.line(format!("{} {r}, {r}, {max}", if clamp { "min.u32" } else { "and.b32" }));
    }
    r
}

/// Instructions with a 32-bit result.
fn word(em: &mut Em, i: &Inst) -> Result<()> {
    let clamp = i.mods.clamp && i.format == Format::Vop3;
    for h in 0..em.halves {
        let (r, ty) = match i.name {
            "v_mad_u32_u16" | "v_mad_i32_i16" | "v_mul_i32_i24" | "v_mul_u32_u24" | "v_mad_i32_i24"
            | "v_mad_u32_u24" => {
                // Exactly in 64 bits; clamp saturates to the 32-bit result's domain (the ISA leaves it undescribed
                // for these: taken as for the other integer ops, whose clamp saturates).
                let signed = i.name.contains("_i32_");
                let (ext, bits) = (if signed { "s" } else { "u" }, if i.name.contains("16") { 16 } else { 24 });
                let (a, b) = if bits == 16 {
                    (src16(em, i, 0, h, false)?, src16(em, i, 1, h, false)?)
                } else {
                    (vsrc(em, i, 0, h, Ty::B32)?, vsrc(em, i, 1, h, Ty::B32)?)
                };
                let (x, y, p, r) = (em.t(), em.t(), em.d(), em.t());
                em.line(format!(
                    "bfe.{ext}32 {x}, {a}, 0, {bits}; bfe.{ext}32 {y}, {b}, 0, {bits}; mul.wide.{ext}32 {p}, {x}, {y}"
                ));
                if i.name.starts_with("v_mad") {
                    let (c, w) = (vsrc(em, i, 2, h, Ty::B32)?, em.d());
                    em.line(format!("cvt.{ext}64.{ext}32 {w}, {c}; add.s64 {p}, {p}, {w}"));
                }
                if i.mods.clamp && i.format == Format::Vop3 {
                    if signed {
                        em.line(format!("min.s64 {p}, {p}, 2147483647; max.s64 {p}, {p}, -2147483648"));
                    } else {
                        em.line(format!("min.u64 {p}, {p}, 4294967295"));
                    }
                }
                em.line(format!("cvt.u32.u64 {r}, {p}"));
                (r, Ty::B32)
            }
            "v_cvt_off_f32_i4" => {
                // ((S0[3:0] ^ 8) / 16) - 0.5: -0.5 to 0.4375 in steps of 1/16.
                let (a, r) = (vsrc(em, i, 0, h, Ty::U32)?, em.t());
                em.line(format!("and.b32 {r}, {a}, 15; xor.b32 {r}, {r}, 8; cvt.rn.f32.u32 {r}, {r}"));
                em.line(format!("fma.rn.f32 {r}, {r}, 0f3D800000, 0fBF000000"));
                (r, Ty::F32)
            }
            "v_prng_b32" => {
                let (a, r, t) = (vsrc(em, i, 0, h, Ty::U32)?, em.t(), em.t());
                em.line(format!(
                    "shr.u32 {t}, {a}, 31; mul.lo.u32 {t}, {t}, 197; shl.b32 {r}, {a}, 1; xor.b32 {r}, {r}, {t}"
                ));
                (r, Ty::B32)
            }
            "v_screen_partition_4se_b32" => {
                // TABLE[S0[7:0]]: the 32-bit word of eight entries, then the entry's nibble.
                let (a, w, r, p) = (vsrc(em, i, 0, h, Ty::U32)?, em.t(), em.t(), em.p());
                em.line(format!("bfe.u32 {w}, {a}, 3, 5; mov.b32 {r}, 0"));
                for k in 0..32 {
                    let word = (0..8).fold(0u32, |acc, j| {
                        let n = SCREEN_PARTITION.as_bytes()[8 * k + j] as char;
                        acc | n.to_digit(16).unwrap() << (4 * j)
                    });
                    em.line(format!("setp.eq.u32 {p}, {w}, {k}; @{p} mov.b32 {r}, 0x{word:X}"));
                }
                em.line(format!(
                    "and.b32 {w}, {a}, 7; shl.b32 {w}, {w}, 2; shr.u32 {r}, {r}, {w}; and.b32 {r}, {r}, 15"
                ));
                (r, Ty::B32)
            }
            "v_exp_legacy_f32" => {
                // 2^x, 0 below -126 (GCN's pseudocode: no denormal results); NaN stays NaN.
                let (a, r, p) = (vsrc(em, i, 0, h, Ty::F32)?, em.t(), em.p());
                em.line(format!("ex2.approx.f32 {r}, {a}; setp.lt.f32 {p}, {a}, 0fC2FC0000; @{p} mov.b32 {r}, 0"));
                (r, Ty::F32)
            }
            "v_cubeid_f32" | "v_cubesc_f32" | "v_cubetc_f32" | "v_cubema_f32" => {
                let (x, y, z) = (vsrc(em, i, 0, h, Ty::F32)?, vsrc(em, i, 1, h, Ty::F32)?, vsrc(em, i, 2, h, Ty::F32)?);
                let (ax, ay, az, r) = (em.t(), em.t(), em.t(), em.t());
                let (zm, ym, n, q) = (em.p(), em.p(), em.p(), em.p());
                em.line(format!("abs.f32 {ax}, {x}; abs.f32 {ay}, {y}; abs.f32 {az}, {z}"));
                // zm: z is the major axis; ym: else y is.
                em.line(format!("setp.ge.f32 {zm}, {az}, {ax}; setp.ge.f32 {q}, {az}, {ay}; and.pred {zm}, {zm}, {q}"));
                em.line(format!("setp.ge.f32 {ym}, {ay}, {ax}"));
                let (nx, ny, nz) = (em.t(), em.t(), em.t());
                em.line(format!("neg.f32 {nx}, {x}; neg.f32 {ny}, {y}; neg.f32 {nz}, {z}"));
                match i.name {
                    "v_cubeid_f32" => em.line(format!(
                        "setp.lt.f32 {n}, {x}, 0f00000000; selp.f32 {r}, 0f3F800000, 0f00000000, {n}; \
                         setp.lt.f32 {n}, {y}, 0f00000000; selp.f32 {ax}, 0f40400000, 0f40000000, {n}; @{ym} mov.f32 {r}, {ax}; \
                         setp.lt.f32 {n}, {z}, 0f00000000; selp.f32 {ax}, 0f40A00000, 0f40800000, {n}; @{zm} mov.f32 {r}, {ax}"
                    )),
                    "v_cubesc_f32" => em.line(format!(
                        "setp.lt.f32 {n}, {x}, 0f00000000; selp.f32 {r}, {z}, {nz}, {n}; @{ym} mov.f32 {r}, {x}; \
                         setp.lt.f32 {n}, {z}, 0f00000000; selp.f32 {ax}, {nx}, {x}, {n}; @{zm} mov.f32 {r}, {ax}"
                    )),
                    "v_cubetc_f32" => em.line(format!(
                        "mov.f32 {r}, {ny}; setp.lt.f32 {n}, {y}, 0f00000000; selp.f32 {ax}, {nz}, {z}, {n}; \
                         @{ym} mov.f32 {r}, {ax}; @{zm} mov.f32 {r}, {ny}"
                    )),
                    _ => em.line(format!(
                        "mov.f32 {r}, {x}; @{ym} mov.f32 {r}, {y}; @{zm} mov.f32 {r}, {z}; mul.rn.f32 {r}, {r}, 0f40000000"
                    )),
                }
                (r, Ty::F32)
            }
            "v_lerp_u8" => {
                // Each byte: (a + b + c[bit 0 of the byte]) >> 1.
                let (a, b, c) = (vsrc(em, i, 0, h, Ty::U32)?, vsrc(em, i, 1, h, Ty::U32)?, vsrc(em, i, 2, h, Ty::U32)?);
                let r = em.t();
                em.line(format!("mov.b32 {r}, 0"));
                for k in 0..4 {
                    let (x, y, z) = (em.t(), em.t(), em.t());
                    em.line(format!(
                        "bfe.u32 {x}, {a}, {0}, 8; bfe.u32 {y}, {b}, {0}, 8; bfe.u32 {z}, {c}, {0}, 1; \
                         add.u32 {x}, {x}, {y}; add.u32 {x}, {x}, {z}; shr.u32 {x}, {x}, 1; bfi.b32 {r}, {x}, {r}, {0}, 8",
                        8 * k
                    ));
                }
                (r, Ty::B32)
            }
            "v_sad_u8" | "v_sad_hi_u8" | "v_sad_u16" | "v_sad_u32" | "v_msad_u8" => {
                let (a, b, c) = (vsrc(em, i, 0, h, Ty::U32)?, vsrc(em, i, 1, h, Ty::U32)?, vsrc(em, i, 2, h, Ty::U32)?);
                let sum = match i.name {
                    "v_sad_u32" => absdiff(em, &a, &b),
                    "v_sad_u16" => {
                        let (x, y, z, w) = (em.t(), em.t(), em.t(), em.t());
                        em.line(format!("and.b32 {x}, {a}, 0xFFFF; and.b32 {y}, {b}, 0xFFFF; shr.u32 {z}, {a}, 16; shr.u32 {w}, {b}, 16"));
                        let (lo, hi) = (absdiff(em, &x, &y), absdiff(em, &z, &w));
                        em.line(format!("add.u32 {lo}, {lo}, {hi}"));
                        lo
                    }
                    _ => {
                        let s = sad_bytes(em, &a, &b, i.name == "v_msad_u8");
                        if i.name == "v_sad_hi_u8" {
                            em.line(format!("shl.b32 {s}, {s}, 16"));
                        }
                        s
                    }
                };
                (accumulate(em, &c, &sum, clamp, u32::MAX), Ty::B32)
            }
            "v_cvt_pk_u8_f32" | "v_cvt_pkaccum_u8_f32" => {
                // f32_to_u8: rounded to the nearest even integer, saturated to [0, 255], NaN 0 (as GCN's
                // pseudocode has it), into the byte S1[1:0] of S2 (pkaccum: of the destination).
                let (f, s) = (vsrc(em, i, 0, h, Ty::F32)?, vsrc(em, i, 1, h, Ty::U32)?);
                let cur =
                    if i.name == "v_cvt_pk_u8_f32" { vsrc(em, i, 2, h, Ty::U32)? } else { src(em, i.dst, h, Ty::B32)? };
                let (v, at, r, p) = (em.t(), em.t(), em.t(), em.p());
                em.line(format!("cvt.rni.u32.f32 {v}, {f}; min.u32 {v}, {v}, 255"));
                em.line(format!("setp.nan.f32 {p}, {f}, {f}; @{p} mov.b32 {v}, 0"));
                em.line(format!("and.b32 {at}, {s}, 3; shl.b32 {at}, {at}, 3; bfi.b32 {r}, {v}, {cur}, {at}, 8"));
                (r, Ty::B32)
            }
            "v_cvt_pknorm_i16_f32" | "v_cvt_pknorm_u16_f32" | "v_cvt_pk_norm_i16_f32" | "v_cvt_pk_norm_u16_f32" => {
                let (a, b) = (vsrc(em, i, 0, h, Ty::F32)?, vsrc(em, i, 1, h, Ty::F32)?);
                let signed = i.name.contains("_i16");
                let (lo, hi, r) = (norm(em, &a, signed), norm(em, &b, signed), em.t());
                em.line(format!("prmt.b32 {r}, {lo}, {hi}, 0x5410"));
                (r, Ty::B32)
            }
            "v_cvt_pknorm_i16_f16" | "v_cvt_pknorm_u16_f16" | "v_cvt_pk_norm_i16_f16" | "v_cvt_pk_norm_u16_f16" => {
                let (a, b) = (src16(em, i, 0, h, true)?, src16(em, i, 1, h, true)?);
                let (a, b) = (h2f(em, &a), h2f(em, &b));
                let signed = i.name.contains("_i16");
                let (lo, hi, r) = (norm(em, &a, signed), norm(em, &b, signed), em.t());
                em.line(format!("prmt.b32 {r}, {lo}, {hi}, 0x5410"));
                (r, Ty::B32)
            }
            "v_cvt_pk_i16_f32" | "v_cvt_pk_u16_f32" => {
                // LLVM selects these for two fp_to_sint / fp_to_uint: truncation, saturated here as v_cvt_i32_f32 is.
                let (a, b) = (vsrc(em, i, 0, h, Ty::F32)?, vsrc(em, i, 1, h, Ty::F32)?);
                let (x, y, r, p) = (em.t(), em.t(), em.t(), em.p());
                if i.name == "v_cvt_pk_i16_f32" {
                    for (v, s) in [(&x, &a), (&y, &b)] {
                        em.line(format!("cvt.rzi.s32.f32 {v}, {s}; min.s32 {v}, {v}, 32767; max.s32 {v}, {v}, -32768"));
                    }
                } else {
                    for (v, s) in [(&x, &a), (&y, &b)] {
                        em.line(format!("cvt.rzi.u32.f32 {v}, {s}; min.u32 {v}, {v}, 65535"));
                    }
                }
                // NaN converts to 0.
                for (v, s) in [(&x, &a), (&y, &b)] {
                    em.line(format!("setp.nan.f32 {p}, {s}, {s}; @{p} mov.b32 {v}, 0"));
                }
                em.line(format!("prmt.b32 {r}, {x}, {y}, 0x5410"));
                (r, Ty::B32)
            }
            _ => return unsupported("vector instruction"),
        };
        let r = if ty == Ty::F32 { output_mods(em, i, r, ty)? } else { r };
        let e = em.exec(h);
        vput(em, i, h, &r, ty, &e)?;
    }
    Ok(())
}

/// Dword `k` of a 64- or 128-bit source.
fn dword(em: &mut Em, o: Operand, k: u16, h: usize) -> Result<String> {
    let o = match o {
        Operand::V(n) => Operand::V(n + k),
        Operand::S(n) => Operand::S(n + k as u8),
        // An inline integer extends its sign through the operand.
        Operand::Int(x) if k > 0 => Operand::Int(if x < 0 { -1 } else { 0 }),
        // An inline float is its f64 (as `src64` reads a 64-bit operand), zero past the first two dwords.
        Operand::Float(c) if k < 2 => Operand::Lit((super::inline_f64(c) >> (32 * k)) as u32),
        Operand::Lit(_) | Operand::Float(_) if k > 0 => Operand::Int(0),
        o => o,
    };
    src32(em, o, h, Ty::B32)
}

/// `v_qsad_pk_u16_u8`, `v_mqsad_pk_u16_u8` (four 16-bit sums in 64 bits) and `v_mqsad_u32_u8` (four 32-bit sums
/// in 128): the (masked) SAD of bytes k to k + 3 of the 64-bit src0 against src1, plus element k of src2.
fn qsad(em: &mut Em, i: &Inst) -> Result<()> {
    let clamp = i.mods.clamp && i.format == Format::Vop3;
    let (masked, wide) = (i.name != "v_qsad_pk_u16_u8", i.name == "v_mqsad_u32_u8");
    let Operand::V(dst) = i.dst else { return unsupported("SAD destination") };
    for h in 0..em.halves {
        let a = src64(em, i.src[0], h, Ty::B64)?;
        let b = src32(em, i.src[1], h, Ty::B32)?;
        let mut out = Vec::new();
        for k in 0..4u16 {
            let (d, w) = (em.d(), em.t());
            em.line(format!("shr.b64 {d}, {a}, {}; cvt.u32.u64 {w}, {d}", 8 * k));
            let s = sad_bytes(em, &w, &b, masked);
            let acc = if wide {
                dword(em, i.src[2], k, h)?
            } else {
                let (c, t) = (dword(em, i.src[2], k / 2, h)?, em.t());
                em.line(format!("bfe.u32 {t}, {c}, {}, 16", 16 * (k % 2)));
                t
            };
            out.push(accumulate(em, &acc, &s, clamp, if wide { u32::MAX } else { 0xFFFF }));
        }
        let words: Vec<String> = if wide {
            out
        } else {
            out.chunks(2)
                .map(|p| {
                    let t = em.t();
                    em.line(format!("prmt.b32 {t}, {}, {}, 0x5410", p[0], p[1]));
                    t
                })
                .collect()
        };
        let e = em.exec(h);
        for (k, pair) in words.chunks(2).enumerate() {
            let d = em.d();
            em.line(format!("mov.b64 {d}, {{{}, {}}}", pair[0], pair[1]));
            super::put_vector(em, Operand::V(dst + 2 * k as u16), h, &d, Ty::B64, &e)?;
        }
    }
    Ok(())
}
