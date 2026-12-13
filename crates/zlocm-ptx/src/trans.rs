//! The transcendental VALU operations (`v_rcp`, `v_rsq`, `v_sqrt`, `v_exp`, `v_log`, `v_sin`, `v_cos` of f16, f32
//! and f64, and gfx1250's bf16 ones) and the division macro's steps (`v_div_scale`, `v_div_fmas`, `v_div_fixup`).
//!
//! AMD documents the transcendentals' accuracy, not their tables: 1 ulp for the f32 ones with denormal inputs and
//! results flushed (CDNA 4 ISA 12.8, `V_EXP_F32` to `V_SQRT_F32`; LLVM scales around them for that reason), 2^29 ulp
//! with denormals for f64 `rcp`/`rsq`/`sqrt`, 0.51 ulp with denormals for the f16 ones (LLVM's
//! `SITargetLowering::lowerFastUnsafeFDIV`), and `sin`/`cos` of the input in turns ("full range input is supported":
//! `V_SIN_F32(-MaxFloat)` is 0, `V_COS_F32(0.25)` is 0). Each result here is the exact function rounded once to the
//! result format (to nearest even): f32 `rcp`/`sqrt` by PTX's correctly rounded instructions, the others from an f64
//! evaluation (Taylor series, error below 2^-60 relative) rounded to odd at 53 bits before the final rounding.
//! Wherever AMD's hardware rounds correctly the bits agree; where its approximation does not (within its documented
//! bound), they cannot be known without its tables.
//!
//! NaN results follow the ISA's examples: a NaN input comes back quieted, an invalid operation (`log(-1)`,
//! `sqrt(-inf)`, `sin(inf)`) gives the negative default NaN (0xFFC00000, 0xFE00, 0xFFF8000000000000).

use std::fmt::Write;

/// Registers of a template's block: `%tc` (and `%tC`) keep the input bits, `%tf` its f32 value, `%ty` the f64 result.
const DECL: &str = ".reg .f64 %ty, %tz, %tp, %tq; .reg .f32 %tf, %tg, %th; .reg .b32 %tb, %tc, %td, %te; \
                    .reg .b64 %tB, %tC; .reg .pred %tP, %tQ; .reg .b16 %tH;";

fn lit(x: f64) -> String {
    format!("0d{:016X}", x.to_bits())
}

/// `acc` = the polynomial with coefficients `c` (constant term first) at `x`, by Horner's rule.
fn horner(out: &mut String, acc: &str, x: &str, c: &[f64]) {
    let (last, rest) = c.split_last().unwrap();
    write!(out, "mov.f64 {acc}, {}; ", lit(*last)).unwrap();
    for k in rest.iter().rev() {
        write!(out, "fma.rn.f64 {acc}, {acc}, {x}, {}; ", lit(*k)).unwrap();
    }
}

fn factorial(n: u32) -> f64 {
    (1..=n).map(f64::from).product()
}

/// PTX computing `%ty` (f64) = `op` of the f32 value in `%tf`; `flush` makes an f32 denormal input a signed zero
/// first (the f32 `rsq` and `log`).
fn core(op: &str, flush: bool) -> String {
    let mut s = String::new();
    if flush {
        s.push_str("mul.rn.ftz.f32 %tf, %tf, 0f3F800000; ");
    }
    match op {
        "rcp" => s.push_str("cvt.f64.f32 %tz, %tf; rcp.rn.f64 %ty, %tz; "),
        "sqrt" => s.push_str("cvt.f64.f32 %tz, %tf; sqrt.rn.f64 %ty, %tz; "),
        "rsq" => s.push_str("cvt.f64.f32 %tz, %tf; sqrt.rn.f64 %tp, %tz; rcp.rn.f64 %ty, %tp; "),
        "exp" => {
            // 2^x = 2^n e^(f ln 2), n = rint(x), |f| <= 1/2 (both exact); e^y to y^15 / 15!.
            s.push_str("cvt.rni.f32.f32 %tg, %tf; sub.rn.f32 %th, %tf, %tg; cvt.f64.f32 %tz, %th; ");
            write!(s, "mul.rn.f64 %tz, %tz, {}; ", lit(std::f64::consts::LN_2)).unwrap();
            let c: Vec<f64> = (0..16).map(|n| 1.0 / factorial(n)).collect();
            horner(&mut s, "%tp", "%tz", &c);
            s.push_str(concat!(
                "min.f32 %tg, %tg, 0f43960000; max.f32 %tg, %tg, 0fC3960000; cvt.rzi.s32.f32 %tb, %tg; ",
                "add.s32 %tb, %tb, 1023; cvt.u64.u32 %tB, %tb; shl.b64 %tB, %tB, 52; mov.b64 %tq, %tB; ",
                "mul.rn.f64 %ty, %tp, %tq; ",
                "setp.eq.f32 %tP, %tf, 0fFF800000; @%tP mov.f64 %ty, 0d0000000000000000; ",
                "setp.eq.f32 %tP, %tf, 0f7F800000; @%tP mov.f64 %ty, 0d7FF0000000000000; "
            ));
        }
        "log" => {
            // x = 2^e m, m in [1/sqrt 2, sqrt 2); log2 m = s P(s^2), s = (m - 1)/(m + 1), P = 2 atanh(s)/(s ln 2)'s
            // series to s^24.
            s.push_str(concat!(
                "mov.b32 %tb, %tf; sub.s32 %td, %tb, 0x3F3504F3; shr.s32 %td, %td, 23; shl.b32 %te, %td, 23; ",
                "sub.s32 %tb, %tb, %te; mov.b32 %tg, %tb; cvt.f64.f32 %tz, %tg; ",
                "sub.rn.f64 %tp, %tz, 0d3FF0000000000000; add.rn.f64 %tq, %tz, 0d3FF0000000000000; ",
                "div.rn.f64 %tp, %tp, %tq; mul.rn.f64 %tq, %tp, %tp; "
            ));
            let c: Vec<f64> = (0..13).map(|k| 2.0 / f64::from(2 * k + 1) / std::f64::consts::LN_2).collect();
            horner(&mut s, "%ty", "%tq", &c);
            s.push_str(concat!(
                "mul.rn.f64 %ty, %ty, %tp; cvt.rn.f64.s32 %tz, %td; add.rn.f64 %ty, %ty, %tz; ",
                "setp.eq.f32 %tP, %tf, 0f00000000; @%tP mov.f64 %ty, 0dFFF0000000000000; ",
                "setp.lt.f32 %tP, %tf, 0f00000000; @%tP mov.f64 %ty, 0dFFF8000000000000; ",
                "setp.eq.f32 %tP, %tf, 0f7F800000; @%tP mov.f64 %ty, 0d7FF0000000000000; "
            ));
        }
        "sin" | "cos" => {
            // x in turns: r = x - rint(x) and t = r - q/4, q = rint(4r), are exact; sin(2 pi t) and cos(2 pi t)
            // (|2 pi t| <= pi/4) to t^17 and t^18 give the result by the quadrant q (+1 for cos). An exact zero is
            // +0, but sin(+-0) = +-0.
            s.push_str(concat!(
                "cvt.rni.f32.f32 %tg, %tf; sub.rn.f32 %th, %tf, %tg; mul.rn.f32 %tg, %th, 0f40800000; ",
                "cvt.rni.f32.f32 %tg, %tg; fma.rn.f32 %th, %tg, 0fBE800000, %th; cvt.rzi.s32.f32 %tb, %tg; "
            ));
            if op == "cos" {
                s.push_str("add.s32 %tb, %tb, 1; ");
            }
            write!(
                s,
                "cvt.f64.f32 %tz, %th; mul.rn.f64 %tz, %tz, {}; mul.rn.f64 %tq, %tz, %tz; ",
                lit(std::f64::consts::TAU)
            )
            .unwrap();
            let sin: Vec<f64> = (0..9).map(|k| (-1f64).powi(k as i32) / factorial(2 * k + 1)).collect();
            let cos: Vec<f64> = (0..10).map(|k| (-1f64).powi(k as i32) / factorial(2 * k)).collect();
            horner(&mut s, "%tp", "%tq", &sin);
            s.push_str("mul.rn.f64 %tp, %tp, %tz; ");
            horner(&mut s, "%ty", "%tq", &cos);
            s.push_str(concat!(
                "and.b32 %td, %tb, 1; setp.ne.u32 %tP, %td, 0; selp.f64 %ty, %ty, %tp, %tP; ",
                "and.b32 %td, %tb, 2; setp.ne.u32 %tP, %td, 0; @%tP neg.f64 %ty, %ty; ",
                "setp.eq.f64 %tP, %ty, 0d0000000000000000; @%tP mov.f64 %ty, 0d0000000000000000; "
            ));
            if op == "sin" {
                s.push_str("setp.eq.f32 %tP, %tf, 0f00000000; @%tP cvt.f64.f32 %ty, %tf; ");
            }
        }
        _ => unreachable!("transcendental {op}"),
    }
    s
}

/// PTX rounding `%ty` to odd at f32 precision into `%tg` (exact, or the truncation with its last bit set), which
/// a narrower format rounds from as from `%ty`.
const TO_ODD_F32: &str = "cvt.rz.f32.f64 %tg, %ty; cvt.f64.f32 %tz, %tg; setp.ne.f64 %tP, %tz, %ty; \
                          mov.b32 %tb, %tg; @%tP or.b32 %tb, %tb, 1; mov.b32 %tg, %tb; ";

const OPS: &[&str] = &["rcp", "rsq", "sqrt", "exp", "log", "sin", "cos"];

/// The template (`$0` the source, `$d` the result, as `gfx9::VALU`'s) of the transcendental `v_<op>_<type>`;
/// `v_rcp_iflag_f32` is `v_rcp_f32`.
pub(crate) fn template(name: &str) -> Option<String> {
    let (op, ty) = name.strip_prefix("v_")?.rsplit_once('_')?;
    let op = if op == "rcp_iflag" { "rcp" } else { op };
    if !OPS.contains(&op) {
        return None;
    }
    let mut s = format!("{{ {DECL} ");
    match ty {
        "f32" => {
            s.push_str("mov.b32 %tc, $0; mov.b32 %tf, $0; ");
            match op {
                "rcp" => s.push_str("rcp.rn.ftz.f32 %tg, %tf; "),
                "sqrt" => s.push_str("sqrt.rn.ftz.f32 %tg, %tf; "),
                _ => {
                    s.push_str(&core(op, matches!(op, "rsq" | "log")));
                    // exp's denormal results are flushed; sin's and cos's are kept.
                    let ftz = if op == "exp" { ".ftz" } else { "" };
                    write!(s, "cvt.rn{ftz}.f32.f64 %tg, %ty; ").unwrap();
                }
            }
            s.push_str(concat!(
                "mov.b32 %tb, %tg; setp.nan.f32 %tP, %tg, %tg; @%tP mov.b32 %tb, 0xFFC00000; ",
                "mov.b32 %tf, %tc; setp.nan.f32 %tQ, %tf, %tf; or.b32 %tc, %tc, 0x400000; @%tQ mov.b32 %tb, %tc; ",
                "mov.b32 $d, %tb; }"
            ));
        }
        "f16" => {
            s.push_str("mov.b32 %tc, $0; cvt.u16.u32 %tH, $0; cvt.f32.f16 %tf, %tH; ");
            s.push_str(&core(op, false));
            s.push_str(TO_ODD_F32);
            s.push_str(concat!(
                "cvt.rn.f16.f32 %tH, %tg; cvt.u32.u16 %tb, %tH; setp.nan.f32 %tP, %tg, %tg; @%tP mov.b32 %tb, 0xFE00; ",
                "cvt.u16.u32 %tH, %tc; cvt.f32.f16 %tf, %tH; setp.nan.f32 %tQ, %tf, %tf; and.b32 %tc, %tc, 0xFFFF; ",
                "or.b32 %tc, %tc, 0x200; @%tQ mov.b32 %tb, %tc; mov.b32 $d, %tb; }"
            ));
        }
        "f64" => {
            s.push_str("mov.b64 %tC, $0; mov.b64 %tz, $0; ");
            match op {
                "rcp" => s.push_str("rcp.rn.f64 %ty, %tz; "),
                "sqrt" => s.push_str("sqrt.rn.f64 %ty, %tz; "),
                "rsq" => s.push_str("sqrt.rn.f64 %tp, %tz; rcp.rn.f64 %ty, %tp; "),
                _ => return None,
            }
            s.push_str(concat!(
                "mov.b64 %tB, %ty; setp.nan.f64 %tP, %ty, %ty; @%tP mov.b64 %tB, 0xFFF8000000000000; ",
                "setp.nan.f64 %tQ, %tz, %tz; or.b64 %tC, %tC, 0x0008000000000000; @%tQ mov.b64 %tB, %tC; ",
                "mov.b64 $d, %tB; }"
            ));
        }
        _ => return None,
    }
    Some(s)
}

/// PTX for gfx1250's bf16 `op` (one of `OPS`) of the f32 value `x` (a bf16 widened), as bf16 bits (zero-extended)
/// into `d`; `bits` holds the source's bf16 bits.
pub(crate) fn bf16(op: &str, x: &str, bits: &str, d: &str) -> String {
    let mut s = format!("{{ {DECL} mov.b32 %tc, {bits}; mov.b32 %tf, {x}; ");
    s.push_str(&core(op, false));
    s.push_str(TO_ODD_F32);
    write!(
        s,
        "cvt.rn.bf16.f32 %tH, %tg; cvt.u32.u16 %tb, %tH; setp.nan.f32 %tP, %tg, %tg; @%tP mov.b32 %tb, 0xFFC0; \
         setp.nan.f32 %tQ, %tf, %tf; and.b32 %tc, %tc, 0xFFFF; or.b32 %tc, %tc, 0x40; @%tQ mov.b32 %tb, %tc; \
         mov.b32 {d}, %tb; }}"
    )
    .unwrap();
    s
}

/// Whether `op` is one of the operations `bf16` computes.
pub(crate) fn is_op(op: &str) -> bool {
    OPS.contains(&op)
}

/// The constants of the division steps for f32 (`wide` false) or f64: (type, bits, exponent position,
/// magnitude mask, infinity, default NaN, 2^scale, 2^-scale, scale exponent threshold of the
/// numerator over the denominator, "numerator tiny" exponent, largest |d| whose reciprocal is normal, smallest
/// normal).
struct Div {
    f: &'static str,
    b: &'static str,
    pos: u32,
    mag: &'static str,
    inf: &'static str,
    nan: &'static str,
    up: &'static str,
    down: &'static str,
    far: u32,
    tiny: u32,
    rcp_normal: &'static str,
    normal: &'static str,
}

const DIV32: Div = Div {
    f: "f32",
    b: "b32",
    pos: 23,
    mag: "0x7FFFFFFF",
    inf: "0x7F800000",
    nan: "0xFFC00000",
    up: "0f5F800000",
    down: "0f1F800000",
    far: 96,
    tiny: 23,
    rcp_normal: "0x7E800000",
    normal: "0x00800000",
};

const DIV64: Div = Div {
    f: "f64",
    b: "b64",
    pos: 52,
    mag: "0x7FFFFFFFFFFFFFFF",
    inf: "0x7FF0000000000000",
    nan: "0xFFF8000000000000",
    up: "0d47F0000000000000",
    down: "0d37F0000000000000",
    far: 768,
    tiny: 53,
    rcp_normal: "0x7FD0000000000000",
    normal: "0x0010000000000000",
};

/// PTX of `v_div_scale_f32` / `_f64` (CDNA 4 ISA pseudocode): `out` = `a` (S0), scaled by 2^64 (2^128 for f64)
/// or its inverse, and `vcc` (a predicate) whether the quotient `n` / `d` needs scaling back. The pseudocode's
/// "1.0 / S1 == DENORM" reads as the reciprocal being denormal in the operation's own format, and, when the
/// quotient is too, the denominator scales down (its "ldexp(S0, 64)" there would overflow an f32 denominator above
/// 2^126): the readings under which the compiler's division sequence (LLVM's `lowerFDIV_FAST`, as hipcc emits it)
/// gives the correctly rounded quotient, which tests/integration/hip_trans.rs checks.
pub(crate) fn div_scale(wide: bool, a: &str, d: &str, n: &str, out: &str, vcc: &str) -> String {
    let c = if wide { &DIV64 } else { &DIV32 };
    let Div { f, b, mag, inf, normal, .. } = *c;
    let pos = c.pos;
    let i = if wide { "u64" } else { "u32" };
    let mut s = format!(
        "{{ .reg .{b} %ud, %un, %uq, %x; .reg .b32 %ed, %en; .reg .{f} %fq; .reg .pred %done, %c, %p, %eqd, %eqn; \
         mov.{b} {out}, {a}; setp.ne.b32 {vcc}, 0, 0; and.{b} %ud, {d}, {mag}; and.{b} %un, {n}, {mag}; \
         shr.{i} %x, %ud, {pos}; cvt.u32.{i} %ed, %x; shr.{i} %x, %un, {pos}; cvt.u32.{i} %en, %x; \
         sub.s32 %ed, %en, %ed; setp.eq.{f} %eqd, {a}, {d}; setp.eq.{f} %eqn, {a}, {n}; div.rn.{f} %fq, {n}, {d}; \
         mov.{b} %uq, %fq; and.{b} %uq, %uq, {mag}; "
    );
    // (condition, sets VCC, scales only when S0 equals: d, n or any, factor)
    s.push_str(&format!(
        "setp.eq.{b} %c, %un, 0; setp.eq.or.{b} %c, %ud, 0, %c; @%c mov.{b} {out}, {}; mov.pred %done, %c; ",
        c.nan.replace("0xFF", "0x7F")
    ));
    let case = |s: &mut String, cond: String, sets: bool, only: Option<&str>, factor: Option<&str>| {
        s.push_str(&cond);
        s.push_str("not.pred %p, %done; and.pred %c, %c, %p; or.pred %done, %done, %c; ");
        if sets {
            s.push_str(&format!("or.pred {vcc}, {vcc}, %c; "));
        }
        if let Some(k) = factor {
            match only {
                Some(e) => s.push_str(&format!("and.pred %p, %c, {e}; @%p mul.rn.{f} {out}, {a}, {k}; ")),
                None => s.push_str(&format!("@%c mul.rn.{f} {out}, {a}, {k}; ")),
            }
        }
    };
    let (up, down) = (c.up, c.down);
    let rcp_den = format!("setp.gt.{i} %c, %ud, {}; setp.lt.and.{i} %c, %ud, {inf}, %c; ", c.rcp_normal);
    let q_den = format!("setp.lt.{i} %p, %uq, {normal}; setp.ne.and.{i} %p, %uq, 0, %p; ");
    case(&mut s, format!("setp.ge.s32 %c, %ed, {}; ", c.far), true, Some("%eqd"), Some(up));
    case(&mut s, format!("setp.lt.{i} %c, %ud, {normal}; "), false, None, Some(up));
    case(&mut s, format!("{rcp_den}{q_den}and.pred %c, %c, %p; "), true, Some("%eqd"), Some(down));
    case(&mut s, rcp_den.clone(), false, None, Some(down));
    case(&mut s, format!("{q_den}mov.pred %c, %p; "), true, Some("%eqn"), Some(up));
    case(&mut s, format!("setp.le.s32 %c, %en, {}; ", c.tiny), false, None, Some(up));
    s.push('}');
    s
}

/// PTX of `v_div_fmas_f32` / `_f64`: `out` = fma(`a`, `b`, `c`), times 2^64 (f64: 2^128) when `vcc` and the
/// exponent of `c` (the scaled quotient) is at least the bias, else 2^-64 (2^-128): RDNA 3's pseudocode, which
/// undoes `div_scale` in both directions (CDNA 4's text gives a fixed 2^32 / 2^64). Rounded once: a quotient
/// scaled into the denormals is the exact fma's (round to odd at 53 bits for f32; for f64, below 2^-1022, the
/// truncated fma rounded to the denormal grid by hand).
pub(crate) fn div_fmas(wide: bool, a: &str, b: &str, c: &str, vcc: &str, out: &str) -> String {
    if !wide {
        return format!(
            "{{ .reg .f64 %a, %b, %c, %z, %u, %v; .reg .b64 %w; .reg .b32 %e; .reg .pred %p; \
             cvt.f64.f32 %a, {a}; cvt.f64.f32 %b, {b}; cvt.f64.f32 %c, {c}; fma.rz.f64 %z, %a, %b, %c; \
             fma.rm.f64 %u, %a, %b, %c; fma.rp.f64 %v, %a, %b, %c; setp.ne.f64 %p, %u, %v; mov.b64 %w, %z; @%p or.b64 %w, %w, 1; \
             mov.b64 %z, %w; mov.b32 %e, {c}; bfe.u32 %e, %e, 23, 8; setp.ge.u32 %p, %e, 127; \
             selp.f64 %u, 0d43F0000000000000, 0d3BF0000000000000, %p; @{vcc} mul.rn.f64 %z, %z, %u; \
             cvt.rn.f32.f64 {out}, %z; }}"
        );
    }
    format!(
        "{{ .reg .f64 %z, %u, %m, %v, %g, %fl, %r; .reg .b64 %w; .reg .pred %p, %q, %t, %up, %o; \
         fma.rn.f64 {out}, {a}, {b}, {c}; mov.b64 %w, {c}; shr.u64 %w, %w, 52; and.b64 %w, %w, 0x7FF; \
         setp.ge.u64 %q, %w, 1023; mul.rn.f64 %v, {out}, 0d37F0000000000000; \
         fma.rz.f64 %z, {a}, {b}, {c}; fma.rm.f64 %u, {a}, {b}, {c}; fma.rp.f64 %m, {a}, {b}, {c}; \
         setp.ne.f64 %p, %u, %m; \
         abs.f64 %g, %z; setp.lt.f64 %t, %g, 0d0810000000000000; mul.rn.f64 %g, %g, 0d7B10000000000000; \
         cvt.rzi.f64.f64 %fl, %g; sub.rn.f64 %r, %g, %fl; cvt.rzi.u64.f64 %w, %fl; and.b64 %w, %w, 1; \
         setp.ne.u64 %o, %w, 0; or.pred %o, %o, %p; setp.eq.f64 %up, %r, 0d3FE0000000000000; and.pred %up, %up, %o; \
         setp.gt.or.f64 %up, %r, 0d3FE0000000000000, %up; @%up add.rn.f64 %fl, %fl, 0d3FF0000000000000; \
         mul.rn.f64 %fl, %fl, 0d0000000000000001; setp.lt.f64 %o, %z, 0d0000000000000000; @%o neg.f64 %fl, %fl; \
         @%t mov.f64 %v, %fl; @%q mul.rn.f64 %v, {out}, 0d47F0000000000000; @{vcc} mov.f64 {out}, %v; }}"
    )
}

/// The template (`$0` the quotient, `$1` the denominator, `$2` the numerator, `$d` the result: low 16 bits for
/// f16) of `v_div_fixup_<ty>` (CDNA 4 ISA pseudocode): the quotient's magnitude with the sign of the division, or
/// the special result of NaN, zero and infinite operands; f32 and f64 also give +-0 (UNDERFLOW) when the
/// numerator's exponent is more than 150 (1075) below the denominator's, else +-inf (OVERFLOW) when the quotient's
/// exponent is all ones. The pseudocode tests the denominator's there, which earlier cases always take; the
/// quotient's is the reading under which the compiler's sequence gives an overflowing quotient as infinity (its
/// Newton-Raphson steps make it NaN).
pub(crate) fn div_fixup(ty: &str) -> String {
    let (b, mag, inf, quiet, nan, sign, under, pos) = match ty {
        "f16" => ("b32", "0x7FFF", "0x7C00", "0x0200", "0xFE00", "0x8000", None, 10),
        "f32" => ("b32", "0x7FFFFFFF", "0x7F800000", "0x00400000", "0xFFC00000", "0x80000000", Some(150), 23),
        _ => (
            "b64",
            "0x7FFFFFFFFFFFFFFF",
            "0x7FF0000000000000",
            "0x0008000000000000",
            "0xFFF8000000000000",
            "0x8000000000000000",
            Some(1075),
            52,
        ),
    };
    let u = if b == "b64" { "u64" } else { "u32" };
    let mut s = format!(
        "{{ .reg .{b} %q, %d, %n, %aq, %ad, %an, %sg, %x; .reg .b32 %ed, %en; .reg .pred %p; \
         mov.{b} %q, $0; mov.{b} %d, $1; mov.{b} %n, $2; "
    );
    if ty == "f16" {
        s.push_str("and.b32 %q, %q, 0xFFFF; and.b32 %d, %d, 0xFFFF; and.b32 %n, %n, 0xFFFF; ");
    }
    s.push_str(&format!(
        "and.{b} %aq, %q, {mag}; and.{b} %ad, %d, {mag}; and.{b} %an, %n, {mag}; xor.{b} %sg, %d, %n; \
         and.{b} %sg, %sg, {sign}; or.{b} %x, %sg, %aq; "
    ));
    if let Some(k) = under {
        s.push_str(&format!(
            "shr.{u} %q, %ad, {pos}; cvt.u32.{u} %ed, %q; shr.{u} %q, %an, {pos}; cvt.u32.{u} %en, %q; \
             sub.s32 %en, %en, %ed; setp.ge.{u} %p, %aq, {inf}; @%p or.{b} %x, %sg, {inf}; \
             setp.lt.s32 %p, %en, -{k}; @%p mov.{b} %x, %sg; "
        ));
    }
    s.push_str(&format!(
        "setp.eq.{u} %p, %ad, {inf}; setp.eq.or.{u} %p, %an, 0, %p; @%p mov.{b} %x, %sg; \
         setp.eq.{u} %p, %ad, 0; setp.eq.or.{u} %p, %an, {inf}, %p; @%p or.{b} %x, %sg, {inf}; \
         setp.eq.{u} %p, %ad, {inf}; setp.eq.and.{u} %p, %an, {inf}, %p; @%p mov.{b} %x, {nan}; \
         setp.eq.{u} %p, %ad, 0; setp.eq.and.{u} %p, %an, 0, %p; @%p mov.{b} %x, {nan}; \
         setp.gt.{u} %p, %ad, {inf}; @%p or.{b} %x, %d, {quiet}; \
         setp.gt.{u} %p, %an, {inf}; @%p or.{b} %x, %n, {quiet}; mov.{b} $d, %x; }}"
    ));
    s
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-ptx/trans.rs"]
mod tests;
