//! AMD's device math as MIOpen 7.2.4's OpenCL kernels take it on gfx950, on the CPU: the functions of
//! crates/zlocm-kernels/cu/amd_math.h operation for operation (ROCm 7.2.4's ocml and LLVM's AMDGPU lowerings, see
//! there), with the gfx950 instructions AMD does not specify to the bit computed as zlocm's translator computes them
//! (crates/zlocm-ptx/src/trans.rs). For the tests' ports of MIOpen's kernels (`#[path = "common/ocml.rs"]`); halves
//! are their bits.
#![allow(dead_code)]
// `min(..).max(..)` keeps the instructions' NaN behaviour, which `clamp` would not.
#![allow(clippy::manual_clamp)]

use std::f64::consts::LN_2;

fn f32b(bits: u32) -> f32 {
    f32::from_bits(bits)
}

/// A denormal flushed to a zero of its sign (PTX's `.ftz`).
fn ftz(x: f32) -> f32 {
    if x.is_subnormal() { 0f32.copysign(x) } else { x }
}

/// The translator's NaN rules for an f32 instruction: a NaN input comes back quieted, a NaN result is 0xFFC00000.
fn nan_rules(x: f32, r: f32) -> f32 {
    if x.is_nan() {
        f32::from_bits(x.to_bits() | 0x40_0000)
    } else if r.is_nan() {
        f32b(0xffc0_0000)
    } else {
        r
    }
}

/// `acc` = the polynomial with coefficients `c` (constant term first) at `x`, by Horner's rule with fused steps.
fn horner(x: f64, c: &[f64]) -> f64 {
    let (last, rest) = c.split_last().unwrap();
    rest.iter().rev().fold(*last, |acc, k| acc.mul_add(x, *k))
}

fn factorial(n: u32) -> f64 {
    (1..=n).map(f64::from).product()
}

/// `v_exp_f32`: 2^x, 2^n e^(f ln 2) for n = rint(x), to f^15 / 15!, its denormal results flushed.
pub fn v_exp_f32(x: f32) -> f32 {
    let g = x.round_ties_even();
    let z = f64::from(x - g) * LN_2;
    let c: Vec<f64> = (0..16).map(|n| 1.0 / factorial(n)).collect();
    let p = horner(z, &c);
    // PTX's min and max (a NaN gives the other operand), not clamp, which keeps a NaN.
    #[allow(clippy::manual_clamp)]
    let n = g.min(300.0).max(-300.0) as i32;
    let mut y = p * f64::from_bits(((n + 1023) as u64) << 52);
    if x == f32::NEG_INFINITY {
        y = 0.0;
    }
    if x == f32::INFINITY {
        y = f64::INFINITY;
    }
    nan_rules(x, ftz(y as f32))
}

/// `v_log_f32`: log2 of x (a denormal flushed), 2 atanh(s) / ln 2 of s = (m - 1) / (m + 1) to s^25.
pub fn v_log_f32(x: f32) -> f32 {
    let f = ftz(x);
    let b = f.to_bits() as i32;
    let d = b.wrapping_sub(0x3F35_04F3) >> 23;
    let m = f64::from(f32::from_bits(b.wrapping_sub(d << 23) as u32));
    let s = (m - 1.0) / (m + 1.0);
    let c: Vec<f64> = (0..13).map(|k| 2.0 / f64::from(2 * k + 1) / LN_2).collect();
    let mut y = horner(s * s, &c) * s + f64::from(d);
    if f == 0.0 {
        y = f64::NEG_INFINITY;
    }
    if f < 0.0 {
        y = f64::NAN;
    }
    if f == f32::INFINITY {
        y = f64::INFINITY;
    }
    nan_rules(x, y as f32)
}

/// `v_rcp_f32`: 1 / x correctly rounded, denormals flushed.
pub fn v_rcp_f32(x: f32) -> f32 {
    nan_rules(x, ftz(1.0 / ftz(x)))
}

/// `v_sqrt_f32`: sqrt(x) correctly rounded, denormals flushed.
pub fn v_sqrt_f32(x: f32) -> f32 {
    nan_rules(x, ftz(ftz(x).sqrt()))
}

/// `v_rsq_f32`: 1 / sqrt(x) of x (a denormal flushed), rounded once.
pub fn v_rsq_f32(x: f32) -> f32 {
    nan_rules(x, (1.0 / f64::from(ftz(x)).sqrt()) as f32)
}

/// v_ldexp_f32: x 2^e, rounded once.
pub fn ldx32(x: f32, e: i32) -> f32 {
    (f64::from(x) * 2f64.powi(e.clamp(-400, 400))) as f32
}

/// v_frexp_mant_f32 and v_frexp_exp_i32_f32: the significand in [0.5, 1) and exponent of a finite nonzero x, else x
/// and 0.
pub fn frexp(x: f32) -> (f32, i32) {
    if !x.is_finite() || x == 0.0 {
        return (x, 0);
    }
    let e = ((f64::from(x).to_bits() >> 52) & 0x7ff) as i32 - 1022;
    (ldx32(x, -e), e)
}

/// `expf` (LLVM's lowering of llvm.exp.f32): v_exp_f32 of x log2(e) less its nearest integer n, in extended
/// precision, times 2^n.
pub fn expf(x: f32) -> f32 {
    let c = f32b(0x3fb8_aa3b);
    let ph = x * c;
    let pl = x.mul_add(f32b(0x32a5_705f), x.mul_add(c, -ph));
    let e = ph.round_ties_even();
    let r = ldx32(v_exp_f32((ph - e) + pl), e as i32);
    let r = if x < f32b(0xc2ce_8ed0) { 0.0 } else { r };
    if x > f32b(0x42b1_7218) { f32::INFINITY } else { r }
}

/// `logf` (LLVM's lowering of llvm.log.f32): log2 by v_log_f32 (of x scaled by 2^32 when it is denormal) times ln 2
/// in extended precision.
pub fn logf(x: f32) -> f32 {
    let scaled = x < f32::MIN_POSITIVE;
    let y = v_log_f32(ldx32(x, if scaled { 32 } else { 0 }));
    let (c, cc) = (f32b(0x3f31_7217), f32b(0x3377_d1cf));
    let h = y * c;
    let r = h + y.mul_add(cc, y.mul_add(c, -h));
    let r = if y.abs() < f32::INFINITY { r } else { y };
    r - if scaled { f32b(0x41b1_7218) } else { 0.0 }
}

/// `exp2` (LLVM's lowering of llvm.exp2.f32).
pub fn exp2f(x: f32) -> f32 {
    let scaled = x < -126.0;
    ldx32(v_exp_f32(x + if scaled { 64.0 } else { 0.0 }), if scaled { -64 } else { 0 })
}

/// `log2` (LLVM's lowering of llvm.log2.f32).
pub fn log2f(x: f32) -> f32 {
    let scaled = x < f32::MIN_POSITIVE;
    v_log_f32(ldx32(x, if scaled { 32 } else { 0 })) - if scaled { 32.0 } else { 0.0 }
}

/// OpenCL's `sqrt` of float.
pub fn sqrtf(x: f32) -> f32 {
    let scaled = x < f32::MIN_POSITIVE;
    ldx32(v_sqrt_f32(ldx32(x, if scaled { 32 } else { 0 })), if scaled { -16 } else { 0 })
}

/// ocml's `rsqrt` of float (rsqrtF.cl).
pub fn rsqrtf(x: f32) -> f32 {
    if x < f32::MIN_POSITIVE { v_rsq_f32(x * f32b(0x4b80_0000)) * f32b(0x4580_0000) } else { v_rsq_f32(x) }
}

/// OpenCL's float division a / b (2.5 ulp).
pub fn divf(a: f32, b: f32) -> f32 {
    let ((ma, ea), (mb, eb)) = (frexp(a), frexp(b));
    ldx32(ma * v_rcp_f32(mb), ea - eb)
}

/// ocml's `tanh` of float (tanhF.cl).
pub fn tanhf(x: f32) -> f32 {
    let y = x.abs();
    let z = if y < 0.625 {
        let y2 = y * y;
        let p = [0xbd5c_1c4e, 0x3e08_8382, 0xbeaa_aa99]
            .iter()
            .fold(y2.mul_add(f32b(0xbbba_c73d), f32b(0x3ca9_08c9)), |p, &k| y2.mul_add(p, f32b(k)));
        y2.mul_add(y * p, y)
    } else {
        let t = expf(2.0 * y);
        (-2f32).mul_add(v_rcp_f32(t + 1.0), 1.0)
    };
    z.copysign(x)
}

/// ocml's `expm1` of float (expm1F.cl).
pub fn expm1f(x: f32) -> f32 {
    let fn_ = (x * f32b(0x3fb8_aa3b)).round_ties_even();
    let t = (-fn_).mul_add(f32b(0xb102_e308), (-fn_).mul_add(f32b(0x3f31_7218), x));
    let p = [0x3c08_87f9, 0x3d2a_aa81, 0x3e2a_aaab, 0x3f00_0000]
        .iter()
        .fold(t.mul_add(f32b(0x3951_33b1), f32b(0x3ab6_9700)), |p, &k| t.mul_add(p, f32b(k)));
    let p = t.mul_add(t * p, t);
    let s = if fn_ == 128.0 { f32b(0x7f00_0000) } else { ldx32(1.0, fn_ as i32) };
    let mut z = s.mul_add(p, s - 1.0);
    if fn_ == 128.0 {
        z *= 2.0;
    }
    if x > f32b(0x42b1_7217) {
        z = f32::INFINITY;
    }
    if x < -17.0 { -1.0 } else { z }
}

/// ocml's `erf` of float (erfF.cl).
pub fn erff(x: f32) -> f32 {
    let ax = x.abs();
    let r = if ax < 1.0 {
        let t = ax * ax;
        let p = [0xbcda_c9b8, 0x3de7_03be, 0xbec0_9330, 0x3e03_75d0]
            .iter()
            .fold(t.mul_add(f32b(0xba13_45e1), f32b(0x3ba1_0414)), |p, &k| t.mul_add(p, f32b(k)));
        ax.mul_add(p, ax)
    } else {
        let p = [0x3b7c_d369, 0xbcc6_18b2, 0x3dda_74e4, 0x3f22_8afd, 0x3e03_c728]
            .iter()
            .fold(ax.mul_add(f32b(0x378e_98ab), f32b(0xb9c6_8948)), |p, &k| ax.mul_add(p, f32b(k)));
        1.0 - expf(-ax.mul_add(p, ax))
    };
    r.copysign(x)
}

// ocml's ep.h for float: pairs (hi, lo).

#[derive(Clone, Copy)]
struct Ff {
    hi: f32,
    lo: f32,
}

fn fadd(a: f32, b: f32) -> Ff {
    let s = a + b;
    Ff { hi: s, lo: b - (s - a) }
}

fn nrm(a: Ff) -> Ff {
    fadd(a.hi, a.lo)
}

fn onrm(a: Ff) -> Ff {
    let s = a.hi + a.lo;
    let t = a.lo - (s - a.hi);
    let s = if a.hi.is_infinite() { a.hi } else { s };
    Ff { hi: s, lo: if s.is_infinite() { 0.0 } else { t } }
}

fn fsub(a: f32, b: f32) -> Ff {
    let d = a - b;
    Ff { hi: d, lo: (a - d) - b }
}

fn add(a: f32, b: f32) -> Ff {
    let s = a + b;
    let d = s - a;
    Ff { hi: s, lo: (a - (s - d)) + (b - d) }
}

fn mul(a: f32, b: f32) -> Ff {
    let p = a * b;
    Ff { hi: p, lo: a.mul_add(b, -p) }
}

fn sqr(a: Ff) -> Ff {
    let p = a.hi * a.hi;
    let lo = a.hi.mul_add(2.0 * a.lo, a.hi.mul_add(a.hi, -p));
    nrm(Ff { hi: p, lo })
}

fn fadd_pf(a: Ff, b: f32) -> Ff {
    let mut s = fadd(a.hi, b);
    s.lo += a.lo;
    nrm(s)
}

fn fadd_fp(a: f32, b: Ff) -> Ff {
    let mut s = fadd(a, b.hi);
    s.lo += b.lo;
    nrm(s)
}

fn add_pp(a: Ff, b: Ff) -> Ff {
    let mut s = add(a.hi, b.hi);
    let t = add(a.lo, b.lo);
    s.lo += t.hi;
    let mut s = nrm(s);
    s.lo += t.lo;
    nrm(s)
}

fn fadd_pp(a: Ff, b: Ff) -> Ff {
    let mut s = fadd(a.hi, b.hi);
    s.lo += a.lo + b.lo;
    nrm(s)
}

fn fsub_pp(a: Ff, b: Ff) -> Ff {
    let mut d = fsub(a.hi, b.hi);
    d.lo = d.lo + a.lo - b.lo;
    nrm(d)
}

fn ldx(a: Ff, e: i32) -> Ff {
    Ff { hi: ldx32(a.hi, e), lo: ldx32(a.lo, e) }
}

fn mul_pf(a: Ff, b: f32) -> Ff {
    let mut p = mul(a.hi, b);
    p.lo = a.lo.mul_add(b, p.lo);
    nrm(p)
}

fn mul_fp(a: f32, b: Ff) -> Ff {
    let mut p = mul(a, b.hi);
    p.lo = a.mul_add(b.lo, p.lo);
    nrm(p)
}

fn omul_fp(a: f32, b: Ff) -> Ff {
    let mut p = mul(a, b.hi);
    p.lo = a.mul_add(b.lo, p.lo);
    onrm(p)
}

fn mul_pp(a: Ff, b: Ff) -> Ff {
    let mut p = mul(a.hi, b.hi);
    p.lo = a.lo.mul_add(b.hi, a.hi.mul_add(b.lo, p.lo));
    nrm(p)
}

fn div_fp(a: f32, b: Ff) -> Ff {
    let r = v_rcp_f32(b.hi);
    let qhi = a * r;
    let p = mul_fp(qhi, b);
    let mut d = fsub(a, p.hi);
    d.lo -= p.lo;
    fadd(qhi, (d.hi + d.lo) * r)
}

fn div_pp(a: Ff, b: Ff) -> Ff {
    let y = v_rcp_f32(b.hi);
    let qhi = a.hi * y;
    let r = fsub_pp(a, mul_fp(qhi, b));
    let qmi = r.hi * y;
    let r = fsub_pp(r, mul_fp(qmi, b));
    let qlo = r.hi * y;
    let mut q = fadd(qhi, qmi);
    q.lo += qlo;
    nrm(q)
}

const LN2: Ff = Ff { hi: f32::from_bits(0x3f31_7218), lo: f32::from_bits(0xb102_e308) };

/// ocml's private `epln` (eplnF.cl).
fn epln(a: f32) -> Ff {
    let (m, e) = frexp(a);
    let b = i32::from(m < f32b(0x3f2a_aaab));
    let m = ldx32(m, b);
    let e = e - b;
    let x = div_fp(m - 1.0, fadd(1.0, m));
    let s = sqr(x);
    let t = s.hi;
    let p = t.mul_add(t.mul_add(f32b(0x3e76_c4e1), f32b(0x3e91_f4c4)), f32b(0x3ecc_cdef));
    let c3 = Ff { hi: f32b(0x3f2a_aaaa), lo: f32b(0x3173_9010) };
    add_pp(mul_pf(LN2, e as f32), fadd_pp(ldx(x, 1), mul_pp(mul_pp(s, x), fadd_pp(c3, mul_pf(s, p)))))
}

/// ocml's private `lnep` (lnepF.cl).
fn lnep(a: Ff, ea: i32) -> f32 {
    let (ma, eh) = frexp(a.hi);
    let b = i32::from(ma < f32b(0x3f2a_aaab));
    let e = eh - b;
    let m = ldx(a, -e);
    let x = div_pp(fadd_fp(-1.0, m), fadd_fp(1.0, m));
    let s = x.hi * x.hi;
    let p = s.mul_add(s.mul_add(f32b(0x3e9b_6dac), f32b(0x3ecc_95a3)), f32b(0x3f2a_aada));
    add_pp(mul_pf(LN2, (e + ea) as f32), fadd_pf(ldx(x, 1), s * x.hi * p)).hi
}

/// ocml's private `expep` (expepF.cl).
fn expep(mut x: Ff) -> f32 {
    let d = if x.hi == f32b(0x42b1_7218) { f32b(0x3700_0000) } else { 0.0 };
    x.hi -= d;
    x.lo += d;
    let z = expf(x.hi);
    if z.is_infinite() { z } else { z.mul_add(x.lo, z) }
}

/// ocml's `log1p` of float (log1pF.cl).
pub fn log1pf(x: f32) -> f32 {
    let mut z = lnep(add(1.0, x), 0);
    if x == f32::INFINITY {
        z = x;
    }
    if x < -1.0 {
        z = f32::NAN;
    }
    if x == -1.0 {
        z = f32::NEG_INFINITY;
    }
    if x.abs() < f32b(0x3380_0000) { x } else { z }
}

fn is_integer(x: f32) -> bool {
    x.trunc() == x
}

/// ocml's `pow` of float (powF.cl over powF_base.h).
pub fn powf(mut x: f32, mut y: f32) -> f32 {
    if x == 1.0 {
        y = 1.0;
    }
    if y == 0.0 {
        x = 1.0;
    }
    let ax = x.abs();
    let expylnx = expep(omul_fp(y, epln(ax)));
    let odd = is_integer(y) && !is_integer(0.5 * y);
    let mut ret = expylnx.copysign(if odd { x } else { 1.0 });
    if x < 0.0 && !is_integer(y) {
        ret = f32::NAN;
    }
    let ay = y.abs();
    if ay.is_infinite() {
        let y_is_neg_inf = y != ay;
        ret = if ax == 1.0 {
            ax
        } else if (ax < 1.0) ^ y_is_neg_inf {
            0.0
        } else {
            ay
        };
    }
    if ax.is_infinite() || x == 0.0 {
        let m = if (x == 0.0) ^ (y < 0.0) { 0.0 } else { f32::INFINITY };
        ret = m.copysign(if odd { x } else { 0.0 });
    }
    if x.is_nan() || y.is_nan() { f32::NAN } else { ret }
}

// Half precision: bits.

/// A half's value.
pub fn h2f(h: u16) -> f32 {
    let s: f64 = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
    let e = i32::from((h >> 10) & 0x1f);
    let m = f64::from(h & 0x3ff);
    if e == 31 {
        return if m == 0.0 {
            (s * f64::INFINITY) as f32
        } else {
            f32::from_bits(0x7fc0_0000 | (u32::from(h & 0x3ff) << 13))
        };
    }
    let v = if e == 0 { m * 2f64.powi(-24) } else { (1024.0 + m) * 2f64.powi(e - 25) };
    (s * v) as f32
}

/// `x` rounded to half, to nearest even.
pub fn f2h(x: f32) -> u16 {
    if x.is_nan() {
        return ((x.to_bits() >> 16) & 0x8000) as u16 | 0x7e00 | ((x.to_bits() >> 13) & 0x3ff) as u16;
    }
    f2h_64(f64::from(x))
}

/// The double `x` (not a NaN) rounded once to half, to nearest even.
fn f2h_64(x: f64) -> u16 {
    let sign = if x.is_sign_negative() { 0x8000 } else { 0 };
    let a = x.abs();
    if a >= 65520.0 {
        return sign | 0x7c00;
    }
    if a < 2f64.powi(-14) {
        return sign | (a * 2f64.powi(24)).round_ties_even() as u16;
    }
    let e = ((a.to_bits() >> 52) & 0x7ff) as i32 - 1023;
    let m = (a * 2f64.powi(10 - e)).round_ties_even() as u32;
    let (e, m) = if m == 2048 { (e + 1, 1024) } else { (e, m) };
    sign | (((e + 15) as u16) << 10) | (m - 1024) as u16
}

/// Half's fused multiply-add a * b + c, rounded once (exact in double: halves' products have 22 bits, their sums
/// span less than 53).
pub fn hfma(a: u16, b: u16, c: u16) -> u16 {
    let r = f64::from(h2f(a)).mul_add(f64::from(h2f(b)), f64::from(h2f(c)));
    if r.is_nan() { 0x7e00 } else { f2h_64(r) }
}

/// ocml's `exp` of half (expH.cl).
pub fn hexp(x: u16) -> u16 {
    f2h(v_exp_f32(h2f(x) * f32b(0x3fb8_aa3b)))
}

/// ocml's `log` of half (logH.cl), its product an f32 fma rounded to half.
pub fn hlog(x: u16) -> u16 {
    f2h(v_log_f32(h2f(x)).mul_add(f32b(0x3f31_7218), 0.0))
}

/// ocml's `tanh` of half (tanhH.cl).
pub fn htanh(hx: u16) -> u16 {
    let x = h2f(hx) * f32b(0x3fb8_aa3b);
    let (a, b) = (v_exp_f32(x), v_exp_f32(-x));
    let r = f2h((a - b).mul_add(v_rcp_f32(a + b), 0.0));
    if h2f(hx).abs() > 4.5 { (hx & 0x8000) | 0x3c00 } else { r }
}

/// ocml's `pow` of half (powH.cl over powH_base.h).
pub fn hpow(mut x: u16, mut y: u16) -> u16 {
    if h2f(x) == 1.0 {
        y = 0x3c00;
    }
    if h2f(y) == 0.0 {
        x = 0x3c00;
    }
    let (xf, yf) = (h2f(x), h2f(y));
    let ax = xf.abs();
    let p = v_exp_f32(yf * v_log_f32(ax));
    let int = is_integer(yf);
    let half_y = h2f(f2h(0.5 * yf));
    let odd = int && !is_integer(half_y);
    let sgn = if odd { x & 0x8000 } else { 0 };
    let mut ret = (f2h(p) & 0x7fff) | sgn;
    if xf < 0.0 && !int {
        ret = 0x7e00;
    }
    let ay = yf.abs();
    if ay.is_infinite() {
        let y_is_neg_inf = yf != ay;
        ret = if ax == 1.0 {
            x & 0x7fff
        } else if (ax < 1.0) ^ y_is_neg_inf {
            0
        } else {
            y & 0x7fff
        };
    }
    if ax.is_infinite() || xf == 0.0 {
        ret = (if (xf == 0.0) ^ (yf < 0.0) { 0 } else { 0x7c00 }) | sgn;
    }
    if xf.is_nan() || yf.is_nan() { 0x7e00 } else { ret }
}

/// `v_rsq_f16` (ocml's `rsqrt` of half): 1 / sqrt(x) rounded once.
pub fn hrsqrt(x: u16) -> u16 {
    let f = h2f(x);
    if f.is_nan() {
        return x | 0x200;
    }
    let r = 1.0 / f64::from(f).sqrt();
    if r.is_nan() {
        return 0xfe00;
    }
    // Rounded to odd at f32 precision, then to half: once.
    let g = r as f32;
    let g = if f64::from(g) == r {
        g
    } else {
        let t = if f64::from(g).abs() > r.abs() { f32::from_bits(g.to_bits() - 1) } else { g };
        f32::from_bits(t.to_bits() | 1)
    };
    f2h(g)
}

/// OpenCL's half division n / d: v_rcp_f32 and two v_fma_mix corrections, the last error kept to its sign and
/// exponent, rounded to half and fixed up by v_div_fixup_f16.
pub fn hdiv(n: u16, d: u16) -> u16 {
    let (fn_, fd) = (h2f(n), h2f(d));
    let r = v_rcp_f32(fd);
    let q = fn_ * r;
    let e = (-fd).mul_add(q, fn_);
    let q = e.mul_add(r, q);
    let e = (-fd).mul_add(q, fn_);
    let t = f32::from_bits((e * r).to_bits() & 0xff80_0000);
    let q = f2h(t + q);
    let (aq, ad, an) = (q & 0x7fff, d & 0x7fff, n & 0x7fff);
    let sg = (d ^ n) & 0x8000;
    let mut x = sg | aq;
    if ad == 0x7c00 || an == 0 {
        x = sg;
    }
    if ad == 0 || an == 0x7c00 {
        x = sg | 0x7c00;
    }
    if (ad == 0x7c00 && an == 0x7c00) || (ad == 0 && an == 0) {
        x = 0xfe00;
    }
    if ad > 0x7c00 {
        x = d | 0x200;
    }
    if an > 0x7c00 {
        x = n | 0x200;
    }
    x
}

// Double precision: amd_math.h's double functions (v_rsq_f64 and v_rcp_f64 as zlocm's translator runs them: the
// correctly rounded square root, then reciprocal).

/// `v_rsq_f64`.
pub fn v_rsq_f64(x: f64) -> f64 {
    1.0 / x.sqrt()
}

/// x 2^e, exact while the result is normal.
fn ldexp64(x: f64, e: i32) -> f64 {
    let half = e / 2;
    x * 2f64.powi(half) * 2f64.powi(e - half)
}

/// ocml's `rsqrt` of double (rsqrtD.cl).
pub fn rsqrt_f64(x: f64) -> f64 {
    let y0 = v_rsq_f64(x);
    let e = (y0 * -x).mul_add(y0, 1.0);
    let y1 = (y0 * e).mul_add(e.mul_add(0.375, 0.5), y0);
    if y0 > 0.0 && y0 < f64::INFINITY { y1 } else { y0 }
}

/// LLVM's AMDGPU lowering of the square root of a double.
pub fn sqrt_f64(x: f64) -> f64 {
    let scaled = x < f64::from_bits(0x1000_0000_0000_0000);
    let xs = if scaled { ldexp64(x, 256) } else { x };
    let y = v_rsq_f64(xs);
    let mut g = xs * y;
    let mut h = y * 0.5;
    let r = (-h).mul_add(g, 0.5);
    g = g.mul_add(r, g);
    let mut d = (-g).mul_add(g, xs);
    h = h.mul_add(r, h);
    g = d.mul_add(h, g);
    d = (-g).mul_add(g, xs);
    g = d.mul_add(h, g);
    g = if scaled { ldexp64(g, -128) } else { g };
    if xs == 0.0 || xs == f64::INFINITY { xs } else { g }
}

/// ocml's `exp` of double (expD_base.h).
pub fn exp_f64(x: f64) -> f64 {
    let dn = (x * f64::from_bits(0x3ff7_1547_652b_82fe)).round_ties_even();
    let t =
        (-dn).mul_add(f64::from_bits(0x3c7a_bc9e_3b39_803f), (-dn).mul_add(f64::from_bits(0x3fe6_2e42_fefa_39ef), x));
    let c: [u64; 11] = [
        0x3e5a_de15_6a5d_cb37,
        0x3e92_8af3_fca7_ab0c,
        0x3ec7_1dee_623f_de64,
        0x3efa_0199_7c89_e6b0,
        0x3f2a_01a0_1476_1f6e,
        0x3f56_c16c_1852_b7b0,
        0x3f81_1111_1112_2322,
        0x3fa5_5555_5555_02a1,
        0x3fc5_5555_5555_5511,
        0x3fe0_0000_0000_000b,
        0x3ff0_0000_0000_0000,
    ];
    let mut p = c.iter().skip(1).fold(f64::from_bits(c[0]), |p, &k| t.mul_add(p, f64::from_bits(k)));
    p = t.mul_add(p, 1.0);
    if x > 1024.0 {
        f64::INFINITY
    } else if x < -1075.0 {
        0.0
    } else {
        ldexp64(p, dn as i32)
    }
}

/// A pair (hi, lo) of ocml's ep.h: hi + lo with |lo| at most half an ulp of hi.
#[derive(Clone, Copy)]
struct Dd(f64, f64);

/// ep.h's `fadd`: a + b as a pair, |a| >= |b|.
fn fadd_d(a: f64, b: f64) -> Dd {
    let s = a + b;
    Dd(s, b - (s - a))
}

/// ep.h's `add`: a + b as a pair.
fn add_d(a: f64, b: f64) -> Dd {
    let s = a + b;
    let bb = s - a;
    Dd(s, (a - (s - bb)) + (b - bb))
}

/// ocml's eplnD.cl: ln a as a pair, a positive and finite.
fn epln_d(a: f64) -> Dd {
    // frexp
    let (s, k) = if a.is_subnormal() { (a * 2f64.powi(54), 54) } else { (a, 0) };
    let ea = ((s.to_bits() >> 52) & 0x7ff) as i32 - 1022;
    let m0 = s / 2f64.powi(ea);
    let ea = ea - k;
    let b = m0 < f64::from_bits(0x3fe5_5555_5555_5555);
    let m = m0 * if b { 2.0 } else { 1.0 };
    let e = ea - i32::from(b);
    let nm = m + -1.0;
    let dp = m + 1.0;
    let dl = m - (dp + -1.0);
    let mut r = 1.0 / dp;
    r = (-dp).mul_add(r, 1.0).mul_add(r, r);
    r = (-dp).mul_add(r, 1.0).mul_add(r, r);
    let q = nm * r;
    let pq = dp * q;
    let p = fadd_d(pq, q.mul_add(dl, q.mul_add(dp, -pq)));
    let t28 = nm - p.0;
    let t31 = ((nm - t28) - p.0) - p.1;
    let x = fadd_d(q, r * (t28 + t31));
    let xx = x.0 * x.0;
    let x2l = x.1 * 2.0;
    let s = fadd_d(xx, x.0.mul_add(x2l, x.0.mul_add(x.0, -xx)));
    let k: [u64; 9] = [
        0x3fbd_ee67_4222_de17,
        0x3fba_6564_9689_15a9,
        0x3fbe_25e4_3abe_935a,
        0x3fc1_10ef_47e6_c9c2,
        0x3fc3_b13b_cfa7_4449,
        0x3fc7_45d1_71bf_3c30,
        0x3fcc_71c7_1c77_92ce,
        0x3fd2_4924_9249_20da,
        0x3fd9_9999_9999_999c,
    ];
    let c = k[2..]
        .iter()
        .fold(s.0.mul_add(f64::from_bits(k[0]), f64::from_bits(k[1])), |c, &v| s.0.mul_add(c, f64::from_bits(v)));
    let de = f64::from(e);
    let l2 = f64::from_bits(0x3fe6_2e42_fefa_39ef);
    let el = de * l2;
    let le = fadd_d(el, de.mul_add(f64::from_bits(0x3c7a_bc9e_3b39_803f), de.mul_add(l2, -el)));
    let xs = x.0 * s.0;
    let x3 = fadd_d(xs, s.1.mul_add(x.0, s.0.mul_add(x.1, s.0.mul_add(x.0, -xs))));
    let sc = s.0 * c;
    let scp = fadd_d(sc, s.1.mul_add(c, s.0.mul_add(c, -sc)));
    let t77 = scp.0 + f64::from_bits(0x3fe5_5555_5555_5555);
    let t79 = scp.0 - (t77 + f64::from_bits(0xbfe5_5555_5555_5555));
    let pc = fadd_d(t77, (scp.1 + f64::from_bits(0x3c85_43b0_d5df_274d)) + t79);
    let t85 = x3.0 * pc.0;
    let y = fadd_d(t85, x3.1.mul_add(pc.0, x3.0.mul_add(pc.1, x3.0.mul_add(pc.0, -t85))));
    let z0 = fadd_d(x.0 * 2.0, y.0);
    let z = fadd_d(z0.0, (x2l + y.1) + z0.1);
    let h = add_d(le.0, z.0);
    let l = add_d(le.1, z.1);
    let u = fadd_d(h.0, l.0 + h.1);
    fadd_d(u.0, l.1 + u.1)
}

/// ocml's `pow` of double (powD.cl over powD_base.h): e^(y ln|x|) in pairs, then the special cases.
pub fn pow_f64(mut x: f64, mut y: f64) -> f64 {
    if x == 1.0 {
        y = 1.0;
    }
    if y == 0.0 {
        x = 1.0;
    }
    let ax = x.abs();
    let l = epln_d(ax);
    let ph = y * l.0;
    let pl = y.mul_add(l.1, y.mul_add(l.0, -ph));
    let sh = ph + pl;
    let sl = pl - (sh - ph);
    let hi = if ph.is_infinite() { ph } else { sh };
    let lo = if hi.is_infinite() { 0.0 } else { sl };
    let z = exp_f64(hi);
    let e = if z.is_infinite() { z } else { z.mul_add(lo, z) };
    let is_int = y.trunc() == y;
    let is_odd = is_int && (y * 0.5).trunc() != y * 0.5;
    let mut ret = e.copysign(if is_odd { x } else { 1.0 });
    if !is_int && x < 0.0 {
        ret = f64::NAN;
    }
    let ay = y.abs();
    if ay.is_infinite() {
        ret = if ax == 1.0 {
            1.0
        } else if (y != ay) ^ (ax < 1.0) {
            0.0
        } else {
            ay
        };
    }
    if x == 0.0 || ax.is_infinite() {
        ret = if (y < 0.0) ^ (x == 0.0) { 0.0 } else { f64::INFINITY }.copysign(if is_odd { x } else { 0.0 });
    }
    if x.is_nan() || y.is_nan() {
        ret = f64::NAN;
    }
    ret
}
