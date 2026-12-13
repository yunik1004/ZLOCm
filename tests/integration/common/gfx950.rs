//! gfx950's float operations as MIOpen's batch normalization kernels use them, and their reductions, on the CPU:
//! for the batch normalization tests' ports of MIOpen's kernels (`#[path = "common/gfx950.rs"]`). v_rsq and v_rcp
//! are taken as the exact value rounded once, as zlocm's kernels take them.
#![allow(dead_code)]

pub fn fma(a: f32, b: f32, c: f32) -> f32 {
    a.mul_add(b, c)
}

/// v_rsq_f32 as zlocm takes it: a denormal input flushed, 1 / sqrt rounded once.
pub fn amd_rsq32(x: f32) -> f32 {
    if x.is_nan() {
        return f32::from_bits(x.to_bits() | 0x40_0000);
    }
    let x = if x.abs() < f32::MIN_POSITIVE { 0f32.copysign(x) } else { x };
    let r = (1.0 / f64::from(x).sqrt()) as f32;
    if r.is_nan() { f32::from_bits(0xffc0_0000) } else { r }
}

/// OCML's rsqrt of float.
pub fn rsqrt32(x: f32) -> f32 {
    if x < f32::MIN_POSITIVE { amd_rsq32(x * 16777216.0) * 4096.0 } else { amd_rsq32(x) }
}

/// OCML's rsqrt of double: v_rsq_f64 and a Newton step.
pub fn rsqrt64(x: f64) -> f64 {
    let y0 = 1.0 / x.sqrt();
    let xs = if x == 0.0 || x == f64::INFINITY { y0 } else { x };
    let t = xs * -y0;
    let e = t.mul_add(y0, 1.0);
    let u = y0 * e;
    let p = e.mul_add(0.375, 0.5);
    u.mul_add(p, y0)
}

pub fn frexp(x: f32) -> (f32, i32) {
    let b = x.to_bits();
    let e = ((b >> 23) & 0xff) as i32;
    if e == 0 {
        let (m, k) = frexp(x * 33554432.0);
        return (m, k - 25);
    }
    (f32::from_bits((b & 0x807f_ffff) | (126 << 23)), e - 126)
}

/// OpenCL's float division on gfx950.
pub fn ocl_div(a: f32, b: f32) -> f32 {
    if !a.is_finite() || !b.is_finite() || a == 0.0 || b == 0.0 {
        return a / b;
    }
    let ((ma, ea), (mb, eb)) = (frexp(a), frexp(b));
    let q = ma * (1.0 / mb);
    (f64::from(q) * 2f64.powi(ea - eb)) as f32
}

/// f32 to f16 bits, to nearest even.
pub fn f16_rne(x: f32) -> u16 {
    let b = x.to_bits();
    let s = ((b >> 16) & 0x8000) as u16;
    let a = x.abs();
    if x.is_nan() {
        return s | 0x7e00;
    }
    if a >= 65520.0 {
        return s | 0x7c00;
    }
    if a < 6.103_515_6e-5 {
        return s | (f64::from(a) * 16777216.0).round_ties_even() as u16;
    }
    let e = ((b >> 23) & 0xff) - 112;
    let mant = b & 0x7f_ffff;
    let mut h = (e << 10) | (mant >> 13);
    let rem = mant & 0x1fff;
    if rem > 0x1000 || (rem == 0x1000 && h & 1 == 1) {
        h += 1;
    }
    s | h as u16
}

/// MIOpen's float_to_bfloat16.
pub fn bf16_mio(x: f32) -> u16 {
    let mut u = x.to_bits();
    if !u & 0x7f80_0000 == 0 {
        if u & 0xffff != 0 {
            u |= 0x10000;
        }
    } else {
        u = u.wrapping_add(0x7fff + ((u >> 16) & 1));
    }
    (u >> 16) as u16
}

/// `gcn_reduce2`'s sum of one value per thread: each wave of 64 as the DPP binary tree, then the waves in order.
pub fn gcn(v: &[f32]) -> f32 {
    let mut total = 0f32;
    for wave in v.chunks(64) {
        let mut a = wave.to_vec();
        let mut s = 1;
        while s < 64 {
            for l in (0..64).step_by(2 * s) {
                a[l] += a[l + s];
            }
            s *= 2;
        }
        total += a[0];
    }
    total
}

/// `lds_reduce2_2d`'s sum over `size` rows of one column (`v[row]`).
pub fn lds2d(v: &[f32], size: usize) -> f32 {
    let mut a = v.to_vec();
    let mut red = size >> 1;
    while red > 0 {
        for r in 0..red {
            a[r] += a[r + red];
        }
        red >>= 1;
    }
    a[0]
}
