//! GFX9 exception flags of the float instructions whose PTX is not a plain IEEE operation (`scalar::exceptions`
//! checks those): the transcendentals, the division macro's steps, minimum, maximum and median, and compares. Each
//! is checked from its sources (read before it runs) and its result, per lane half, as the CDNA 4 ISA defines them
//! (best reading where its pseudocode does not say; evidence in docs/ROADMAP.md):
//!
//! - `v_rcp`, `v_rsq`, `v_sqrt`, `v_exp`, `v_log`, `v_sin`, `v_cos` (and the legacy `exp`/`log`): invalid for a
//!   signaling NaN source or a NaN from a non-NaN one (`log(-1)`, `sqrt(-1)`, `sin(inf)`), input denormal,
//!   divide by zero where `rcp`, `rsq` or `log` of zero (or of a flushed denormal) gives an infinity, overflow for
//!   another infinity from a finite source, inexact unless the result is exact (`rcp`/`sqrt` by the residual,
//!   `rsq`/`log` of a power of 4/2, `exp` of an integer, `sin`/`cos` of a multiple of a quarter turn), underflow
//!   where a tiny result is inexact.
//! - `v_rcp_iflag_f32`: "can raise integer DIV_BY_ZERO exception but cannot raise floating-point exceptions": the
//!   integer flag for a zero (or denormal, flushed) source.
//! - `v_div_scale`: invalid for a signaling NaN source and input denormal only (`v_div_fixup` "generates any
//!   invalid, denormal and divide-by-zero exceptions that are a result of the division").
//! - `v_div_fmas`: as an fma (inexact: rounded toward -infinity and toward +infinity differ).
//! - `v_div_fixup`: invalid for a signaling NaN denominator or numerator, 0/0 or inf/inf; divide by zero for a
//!   finite nonzero over zero; input denormal; and for a finite nonzero quotient of finite operands, inexact where
//!   quotient times denominator is not the numerator, overflow where it is infinite, underflow where tiny and inexact.
//! - `v_min`, `v_max`, `v_min3`, `v_max3`, `v_med3`, `v_minimum3`, `v_maximum3` and packed `v_pk_min`/`v_pk_max`
//!   (the halves op_sel / op_sel_hi pick): invalid for a signaling NaN source, in IEEE mode (MODE.IEEE: "opcodes that
//!   support exception flag gathering quiet and propagate signaling NaN inputs").
//! - `v_cmp`/`v_cmpx` of floats: in IEEE mode, invalid for a signaling NaN source, and for a quiet one too for
//!   IEEE 754's signaling predicates (`lt`, `le`, `gt`, `ge` and their negations `nlt`, `nle`, `ngt`, `nge`);
//!   `eq`, `neq`, `lg`, `nlg`, `o`, `u`, `f`, `tru` are quiet (as C's `islessgreater` is). `v_cmp_class` raises none.
//!
//! DPP and SDWA forms are checked on the values the instruction reads (the DPP lane's, 0 for an invalid read with
//! bound_ctrl; the SDWA selection) in the lanes that execute: a DPP lane whose row or bank mask is clear, or whose
//! read is invalid without bound_ctrl, writes nothing and raises nothing. Matrix, dot and small-float instructions
//! raise none (the ISA states none for them).

use super::{Ty, src, vsrc};
use crate::Em;
use zlocm_isa::gfx9::{Inst, Operand};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Op {
    Rcp,
    Rsq,
    Sqrt,
    Exp,
    Log,
    Trig,
    Iflag,
    Scale,
    Fmas,
    Fixup,
    MinMax,
    Compare { signaling: bool },
}

/// An instruction checked here: its operation, float width, float sources and whether it is packed f16.
#[derive(Clone, Copy, Debug)]
pub(super) struct Checked {
    pub op: Op,
    pub width: u32,
    pub srcs: usize,
    pub packed: bool,
}

/// Whether `i` is checked here, and how.
pub(super) fn checked(i: &Inst) -> Option<Checked> {
    let name = i.name;
    let width = match name.rsplit('_').next()? {
        "f16" => 16,
        "f32" => 32,
        "f64" => 64,
        _ => return None,
    };
    let base = name.strip_prefix("v_")?;
    let (op, srcs) = if let Some(c) = base.strip_prefix("cmpx_").or_else(|| base.strip_prefix("cmp_")) {
        let pred = c.split('_').next()?;
        let signaling = match pred {
            "lt" | "le" | "gt" | "ge" | "nlt" | "nle" | "ngt" | "nge" => true,
            "eq" | "neq" | "lg" | "nlg" | "o" | "u" | "f" | "tru" => false,
            _ => return None,
        };
        (Op::Compare { signaling }, 2)
    } else {
        let stem = base.rsplit_once('_')?.0;
        match stem {
            "rcp" => (Op::Rcp, 1),
            "rsq" => (Op::Rsq, 1),
            "sqrt" => (Op::Sqrt, 1),
            "exp" | "exp_legacy" => (Op::Exp, 1),
            "log" | "log_legacy" => (Op::Log, 1),
            "sin" | "cos" => (Op::Trig, 1),
            "rcp_iflag" => (Op::Iflag, 1),
            "div_scale" => (Op::Scale, 3),
            "div_fmas" => (Op::Fmas, 3),
            "div_fixup" | "div_fixup_legacy" => (Op::Fixup, 3),
            "min" | "max" | "pk_min" | "pk_max" => (Op::MinMax, 2),
            "min3" | "max3" | "med3" | "minimum3" | "maximum3" | "pk_minimum3" | "pk_maximum3" => (Op::MinMax, 3),
            _ => return None,
        }
    };
    Some(Checked { op, width, srcs, packed: base.starts_with("pk_") })
}

/// A value's class, as predicates.
struct Facts {
    nan: String,
    snan: String,
    inf: String,
    zero: String,
    den: String,
}

/// Format constants of a `w`-wide float: magnitude mask, infinity, quiet bit, smallest normal, mantissa mask and
/// its width.
fn format(w: u32) -> (u64, u64, u64, u64, u64, u32) {
    match w {
        16 => (0x7FFF, 0x7C00, 0x200, 0x400, 0x3FF, 10),
        32 => (0x7FFF_FFFF, 0x7F80_0000, 0x40_0000, 0x80_0000, 0x7F_FFFF, 23),
        _ => (0x7FFF_FFFF_FFFF_FFFF, 0x7FF0_0000_0000_0000, 1 << 51, 1 << 52, (1 << 52) - 1, 52),
    }
}

/// The register width a `w`-wide float is held in.
fn reg(w: u32) -> u32 {
    if w == 64 { 64 } else { 32 }
}

fn temp(em: &mut Em, w: u32) -> String {
    if w == 64 { em.d() } else { em.t() }
}

fn classify(em: &mut Em, x: &str, w: u32) -> Facts {
    let (mag, inf, quiet, min, _, _) = format(w);
    let r = reg(w);
    let m = temp(em, w);
    let f = Facts { nan: em.p(), snan: em.p(), inf: em.p(), zero: em.p(), den: em.p() };
    let q = temp(em, w);
    em.line(format!(
        "and.b{r} {m}, {x}, {mag:#x}; setp.gt.u{r} {}, {m}, {inf:#x}; and.b{r} {q}, {x}, {quiet:#x}; \
         setp.eq.and.u{r} {}, {q}, 0, {}; setp.eq.u{r} {}, {m}, {inf:#x}; setp.eq.u{r} {}, {m}, 0; \
         setp.lt.u{r} {}, {m}, {min:#x}; setp.ne.and.u{r} {}, {m}, 0, {}",
        f.nan, f.snan, f.nan, f.inf, f.zero, f.den, f.den, f.den
    ));
    f
}

/// The f64 value of `x`, a `w`-wide float's bits.
fn widen(em: &mut Em, x: &str, w: u32) -> String {
    let d = em.d();
    match w {
        16 => em.line(format!(
            "{{ .reg .b16 %eh; .reg .f32 %ef; cvt.u16.u32 %eh, {x}; cvt.f32.f16 %ef, %eh; cvt.f64.f32 {d}, %ef; }}"
        )),
        32 => em.line(format!("{{ .reg .f32 %ef; mov.b32 %ef, {x}; cvt.f64.f32 {d}, %ef; }}")),
        _ => em.line(format!("mov.b64 {d}, {x}")),
    }
    d
}

/// The predicate `a | b`, `a & b`, `a & !b` into a new predicate.
fn or(em: &mut Em, a: &str, b: &str) -> String {
    let p = em.p();
    em.line(format!("or.pred {p}, {a}, {b}"));
    p
}
fn and(em: &mut Em, a: &str, b: &str) -> String {
    let p = em.p();
    em.line(format!("and.pred {p}, {a}, {b}"));
    p
}
fn and_not(em: &mut Em, a: &str, b: &str) -> String {
    let p = em.p();
    em.line(format!("not.pred {p}, {b}; and.pred {p}, {p}, {a}"));
    p
}
fn any(em: &mut Em, ps: &[&String]) -> String {
    let p = em.p();
    em.line(format!("setp.ne.u32 {p}, 0, 0"));
    for q in ps {
        em.line(format!("or.pred {p}, {p}, {q}"));
    }
    p
}

/// Source `k` of half `h` as `w`-wide bits (an f16 one in the low half, by its op_sel), saved.
fn source(em: &mut Em, i: &Inst, k: usize, h: usize, w: u32, packed: bool) -> super::Result<String> {
    let ty = match w {
        16 => Ty::F16,
        32 => Ty::F32,
        _ => Ty::F64,
    };
    // DPP and SDWA: the value the instruction reads (from the DPP lane, by the SDWA selection).
    let extended = i.mods.dpp.is_some() || i.mods.sdwa.is_some();
    let v = if extended { vsrc(em, i, k, h, if packed { Ty::B32 } else { ty })? } else { src(em, i.src[k], h, ty)? };
    let x = temp(em, w);
    let r = reg(w);
    if w == 16 && !packed && !extended && i.mods.op_sel >> k & 1 != 0 {
        em.line(format!("shr.b32 {x}, {v}, 16"));
    } else {
        em.line(format!("mov.b{r} {x}, {v}"));
    }
    Ok(x)
}

/// The result of half `h`: the destination's bits (an f16 one in the low half).
fn result(em: &mut Em, i: &Inst, h: usize, w: u32) -> Option<String> {
    let Operand::V(n) = i.dst else { return None };
    let x = temp(em, w);
    if w == 64 {
        let (lo, hi) = (em.v(n, h), em.v(n + 1, h));
        em.line(format!("mov.b64 {x}, {{{lo}, {hi}}}"));
    } else if w == 16 && (i.mods.op_sel >> 3 & 1 != 0 || i.mods.sdwa.is_some_and(|s| s >> 8 & 7 == 5)) {
        let v = em.v(n, h);
        em.line(format!("shr.b32 {x}, {v}, 16"));
    } else {
        let v = em.v(n, h);
        em.line(format!("mov.b32 {x}, {v}"));
    }
    Some(x)
}

/// Instruction `i`, whose code starts at byte `start` of the body, with the checks of `c`: flags into TRAPSTS and
/// the trap where enabled (`scalar::raise`).
pub(super) fn wrap(em: &mut Em, i: &Inst, start: usize, c: Checked) {
    let text = em.body.split_off(start);
    if checks(em, i, c, &text).is_err() {
        // A source not read again here (the instruction read it): left unchecked.
        em.body.truncate(start);
        em.body.push_str(&text);
    }
}

fn checks(em: &mut Em, i: &Inst, c: Checked, text: &str) -> super::Result<()> {
    let w = c.width;
    let ieee = matches!(c.op, Op::MinMax | Op::Compare { .. }).then(|| super::scalar::mode_is(em, 0x200, 0x200));
    if ieee.as_deref() == Some("0") {
        em.body.push_str(text);
        return Ok(());
    }
    // Before: each half's sources and whether its lane is active.
    let mut saved = Vec::new();
    for h in 0..em.halves {
        let active = match i.mods.dpp {
            Some(dpp) => super::dpp_writes(em, dpp, h, &format!("%ex{h}")),
            None => {
                let p = em.p();
                em.line(format!("mov.pred {p}, %ex{h}"));
                p
            }
        };
        let mut srcs = Vec::new();
        for k in 0..c.srcs {
            let x = source(em, i, k, h, if c.packed { 32 } else { w }, c.packed)?;
            if c.packed {
                // The halves the low and high results read.
                let hi = em.t();
                em.line(format!("shr.b32 {hi}, {x}, 16"));
                let pick = |sel: u8| if sel >> k & 1 != 0 { hi.clone() } else { x.clone() };
                srcs.push(pick(i.mods.op_sel));
                srcs.push(pick(i.mods.op_sel_hi));
            } else {
                srcs.push(x);
            }
        }
        saved.push((active, srcs));
    }
    em.body.push_str(text);
    em.commit();
    for (h, (active, srcs)) in saved.into_iter().enumerate() {
        let facts: Vec<Facts> = srcs.iter().map(|x| classify(em, x, w)).collect();
        let f = em.t();
        em.line(format!("mov.b32 {f}, 0"));
        let flag = |em: &mut Em, p: &str, bit: u32| em.line(format!("@{p} or.b32 {f}, {f}, {bit}"));
        let snan = any(em, &facts.iter().map(|x| &x.snan).collect::<Vec<_>>());
        let nan = any(em, &facts.iter().map(|x| &x.nan).collect::<Vec<_>>());
        let den = any(em, &facts.iter().map(|x| &x.den).collect::<Vec<_>>());
        match c.op {
            Op::MinMax => flag(em, &snan, 1),
            Op::Compare { signaling } => flag(em, if signaling { &nan } else { &snan }, 1),
            Op::Iflag => {
                let z = or(em, &facts[0].zero, &facts[0].den);
                flag(em, &z, 64);
            }
            Op::Scale => {
                flag(em, &snan, 1);
                flag(em, &den, 2);
            }
            Op::Fmas => {
                let Some(r) = result(em, i, h, w) else { continue };
                let rf = classify(em, &r, w);
                let inf = any(em, &facts.iter().map(|x| &x.inf).collect::<Vec<_>>());
                let made = and_not(em, &rf.nan, &nan);
                let invalid = or(em, &snan, &made);
                flag(em, &invalid, 1);
                flag(em, &den, 2);
                let special = or(em, &nan, &inf);
                let over = and_not(em, &rf.inf, &special);
                flag(em, &over, 8);
                // Inexact: the fma of the (modified) sources rounded toward -infinity and toward +infinity differ.
                let ft = format!("f{w}");
                let m: Vec<String> = (0..3).map(|k| modified(em, i, &srcs[k], k, w)).collect();
                let (z, u, x) = (temp(em, w), temp(em, w), em.p());
                let r2 = reg(w);
                em.line(format!(
                    "{{ .reg .{ft} %ea, %eb, %ec, %ez; mov.b{r2} %ea, {}; mov.b{r2} %eb, {}; mov.b{r2} %ec, {}; \
                     fma.rm.{ft} %ez, %ea, %eb, %ec; mov.b{r2} {z}, %ez; fma.rp.{ft} %ez, %ea, %eb, %ec; \
                     mov.b{r2} {u}, %ez; }}",
                    m[0], m[1], m[2]
                ));
                em.line(format!("setp.neu.{ft} {x}, {z}, {u}"));
                let x = and_not(em, &x, &special);
                underflow_inexact(em, &f, &r, w, &x);
            }
            Op::Fixup => {
                let Some(r) = result(em, i, h, w) else { continue };
                let rf = classify(em, &r, w);
                let (d, n) = (&facts[1], &facts[2]);
                let zz = and(em, &d.zero, &n.zero);
                let ii = and(em, &d.inf, &n.inf);
                let sn = or(em, &d.snan, &n.snan);
                let invalid = any(em, &[&zz, &ii, &sn]);
                flag(em, &invalid, 1);
                let dn = or(em, &d.den, &n.den);
                flag(em, &dn, 2);
                let n_special = any(em, &[&n.nan, &n.inf, &n.zero]);
                let div0 = and_not(em, &d.zero, &n_special);
                flag(em, &div0, 4);
                // A finite nonzero quotient of finite operands.
                let d_special = any(em, &[&d.nan, &d.inf, &d.zero]);
                let normal = any(em, &[&n_special, &d_special]);
                let normal = {
                    let p = em.p();
                    em.line(format!("not.pred {p}, {normal}"));
                    p
                };
                let over = and(em, &normal, &rf.inf);
                flag(em, &over, 8);
                // Inexact: |q|·|d| - |n| is not zero (one rounding of the exact value, in f64).
                let (mag, ..) = format(w);
                let r2 = reg(w);
                let mags: Vec<String> = [&r, &srcs[1], &srcs[2]]
                    .iter()
                    .map(|v| {
                        let t = temp(em, w);
                        em.line(format!("and.b{r2} {t}, {v}, {mag:#x}"));
                        widen(em, &t, w)
                    })
                    .collect();
                let (res, x) = (em.d(), em.p());
                em.line(format!(
                    "{{ .reg .f64 %ea, %eb, %ec; mov.b64 %ea, {}; mov.b64 %eb, {}; mov.b64 %ec, {}; neg.f64 %ec, %ec; \
                     fma.rn.f64 %ea, %ea, %eb, %ec; mov.b64 {res}, %ea; }}",
                    mags[0], mags[1], mags[2]
                ));
                em.line(format!("setp.ne.b64 {x}, {res}, 0; and.pred {x}, {x}, {normal}"));
                underflow_inexact(em, &f, &r, w, &x);
            }
            Op::Rcp | Op::Rsq | Op::Sqrt | Op::Exp | Op::Log | Op::Trig => {
                let Some(r) = result(em, i, h, w) else { continue };
                let rf = classify(em, &r, w);
                let s = &facts[0];
                let made = and_not(em, &rf.nan, &s.nan);
                let invalid = or(em, &snan, &made);
                flag(em, &invalid, 1);
                flag(em, &den, 2);
                let div0 = if matches!(c.op, Op::Rcp | Op::Rsq | Op::Log) {
                    let z = or(em, &s.zero, &s.den);
                    and(em, &z, &rf.inf)
                } else {
                    let p = em.p();
                    em.line(format!("setp.ne.u32 {p}, 0, 0"));
                    p
                };
                flag(em, &div0, 4);
                let special = any(em, &[&s.nan, &s.inf, &div0]);
                let over = and_not(em, &rf.inf, &special);
                flag(em, &over, 8);
                let exact = exact(em, c.op, &srcs[0], &r, w);
                let special = or(em, &special, &rf.nan);
                let x = {
                    let p = em.p();
                    em.line(format!("or.pred {p}, {special}, {exact}; not.pred {p}, {p}"));
                    p
                };
                underflow_inexact(em, &f, &r, w, &x);
            }
        }
        if let Some(p) = ieee.as_deref().filter(|p| *p != "1") {
            em.line(format!("@!{p} mov.b32 {f}, 0"));
        }
        em.line(format!("@!{active} mov.b32 {f}, 0"));
        super::scalar::raise(em, &f);
    }
    Ok(())
}

/// Underflow (a tiny result, zero included, that is inexact) and inexact (`x`) into the flags `f`.
fn underflow_inexact(em: &mut Em, f: &str, r: &str, w: u32, x: &str) {
    let (mag, _, _, min, _, _) = format(w);
    let r2 = reg(w);
    let (m, p) = (temp(em, w), em.p());
    em.line(format!("and.b{r2} {m}, {r}, {mag:#x}; setp.lt.and.u{r2} {p}, {m}, {min:#x}, {x}"));
    em.line(format!("@{p} or.b32 {f}, {f}, 16; @{x} or.b32 {f}, {f}, 32"));
}

/// Source `k`'s bits `x` with `i`'s absolute value and negation applied.
fn modified(em: &mut Em, i: &Inst, x: &str, k: usize, w: u32) -> String {
    let (mag, ..) = format(w);
    let r = reg(w);
    let t = temp(em, w);
    em.line(format!("mov.b{r} {t}, {x}"));
    if i.mods.dpp.is_some() || i.mods.sdwa.is_some() {
        // Read with them (`vsrc`).
        return t;
    }
    if i.mods.abs >> k & 1 != 0 {
        em.line(format!("and.b{r} {t}, {t}, {mag:#x}"));
    }
    if i.mods.neg >> k & 1 != 0 {
        em.line(format!("xor.b{r} {t}, {t}, {:#x}", mag + 1));
    }
    t
}

/// Whether transcendental `op` of `x` giving `r` is exact (for finite `x`, a non-NaN result).
fn exact(em: &mut Em, op: Op, x: &str, r: &str, w: u32) -> String {
    let (_, inf, _, min, mant, bits) = format(w);
    let r2 = reg(w);
    let p = em.p();
    match op {
        // The residual 1 - r·x (rcp) or x - r·r (sqrt), rounded once from its exact value, is zero.
        Op::Rcp | Op::Sqrt => {
            let (xd, rd) = (widen(em, x, w), widen(em, r, w));
            let (a, b, c) = if op == Op::Rcp { (&rd, &xd, "0dBFF0000000000000") } else { (&rd, &rd, "%ec") };
            em.line(format!(
                "{{ .reg .f64 %ea, %eb, %ec; mov.b64 %ea, {a}; mov.b64 %eb, {b}; mov.b64 %ec, {xd}; neg.f64 %ec, %ec; \
                 fma.rn.f64 %ea, %ea, %eb, {c}; setp.eq.f64 {p}, %ea, 0d0000000000000000; }}"
            ));
        }
        // rsq of a power of 4 (an even exponent: an odd biased one), log of a power of 2: a zero mantissa of a
        // normal; log's must be positive.
        Op::Rsq | Op::Log => {
            let (t, e) = (temp(em, w), temp(em, w));
            em.line(format!(
                "and.b{r2} {t}, {x}, {mant:#x}; setp.eq.u{r2} {p}, {t}, 0; and.b{r2} {e}, {x}, {inf:#x}; \
                 setp.ne.and.u{r2} {p}, {e}, 0, {p}"
            ));
            if op == Op::Rsq {
                em.line(format!(
                    "shr.b{r2} {e}, {e}, {bits}; and.b{r2} {e}, {e}, 1; setp.ne.and.u{r2} {p}, {e}, 0, {p}"
                ));
            } else {
                let sign = format(w).0 + 1;
                em.line(format!("and.b{r2} {t}, {x}, {sign:#x}; setp.eq.and.u{r2} {p}, {t}, 0, {p}"));
            }
        }
        // exp of an integer whose power of 2 is a normal number.
        Op::Exp => {
            let xd = widen(em, x, w);
            let (m, q) = (temp(em, w), em.p());
            em.line(format!(
                "{{ .reg .f64 %ea; cvt.rni.f64.f64 %ea, {xd}; setp.eq.f64 {p}, %ea, {xd}; }}; \
                 and.b{r2} {m}, {r}, {:#x}; setp.ge.u{r2} {q}, {m}, {min:#x}; and.pred {p}, {p}, {q}; \
                 setp.lt.and.u{r2} {p}, {m}, {inf:#x}, {p}",
                format(w).0
            ));
        }
        // sin/cos (of turns) of a multiple of a quarter turn: 0 or ±1.
        _ => {
            let xd = widen(em, x, w);
            em.line(format!(
                "{{ .reg .f64 %ea, %eb; mul.f64 %ea, {xd}, 0d4010000000000000; cvt.rni.f64.f64 %eb, %ea; \
                 setp.eq.f64 {p}, %ea, %eb; }}"
            ));
        }
    }
    p
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-ptx/excp.rs"]
mod tests;
