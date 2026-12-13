//! zlocm's port of what MIOpen's composable-kernel convolution instances compute, on the CPU: each output element
//! summed in the selected instance's order (`zlocm_dnn::ck_select::Sums`), its K batches met as the instance
//! meets them, and the alpha-beta operation. Included with `#[path = "common/ck_port.rs"]` beside `conv_solve.rs`
//! (`dnn_conv_ck.rs`, `dnn_fusion_ck.rs`).
#![allow(dead_code)]

use super::conv_solve::{G, T};
use zlocm_dnn::ck_select::Sums;

/// The GEMM k of each product in turn over `k` padded to whole blocks, as CK's loops walk it: K blocks; in a block
/// the `KPack` steps of each lane group's run (lane group g holding block positions g x kpb / mg on);
/// `BlockwiseGemmXdlops..._v1::Run`'s MFMAs per step; each MFMA's lane groups, `k_per_blk` values each.
pub fn ck_walk(k: usize, s: &Sums) -> Vec<usize> {
    let mut v = Vec::new();
    let per_thread = s.kpb / s.mg;
    for kb in 0..k.div_ceil(s.kpb) {
        for step in (0..per_thread).step_by(s.kpack) {
            for mfma in 0..s.kpack / s.mk {
                for lane_group in 0..s.mg {
                    for e in 0..s.mk {
                        v.push(kb * s.kpb + lane_group * per_thread + step + mfma * s.mk + e);
                    }
                }
            }
        }
    }
    v
}

/// Packed NCHW-ordered values laid out with `strides`, and back.
pub fn relayout(v: &[f32], l: &[usize], strides: &[usize], to: bool) -> Vec<f32> {
    let mut out = vec![0f32; v.len()];
    for (i, &x) in v.iter().enumerate() {
        let (mut r, mut off) = (i, 0);
        for d in (0..l.len()).rev() {
            off += (r % l[d]) * strides[d];
            r /= l[d];
        }
        if to {
            out[off] = x;
        } else {
            out[i] = v[off];
        }
    }
    out
}

/// The alpha-beta operation: none, Scale (alpha · result) or Bilinear (alpha · result + beta · the old output), and
/// whether it scales the float sum (CK's forward bfloat16 Scale, `DoElementwiseBeforeCShuffle`).
#[derive(Clone, Copy)]
pub struct Epi {
    pub case: u8,
    pub alpha: f32,
    pub beta: f32,
    pub early: bool,
}

/// An exact value rounded to half, to nearest even (11 significant bits; subnormals in steps of 2^-24).
pub fn half_of(x: f64) -> f32 {
    let a = x.abs();
    if a >= 65520.0 {
        return (x.signum() * f64::INFINITY) as f32;
    }
    let q = if a < 2f64.powi(-14) { 2f64.powi(-24) } else { 2f64.powi(a.log2().floor() as i32 - 10) };
    ((x / q).round_ties_even() * q) as f32
}

/// float to int8 as AMD's `v_cvt_i32_f32` (toward zero, saturating, NaN 0), the low byte.
pub fn cvt_i8(v: f32) -> f32 {
    f32::from((v as i32) as i8)
}

/// CK's operation on the sum converted to the data type (`x`), the old output `d`.
pub fn epilogue(t: T, acc: f32, d: f32, e: Epi) -> f32 {
    if e.case == 0 {
        return t.round(acc);
    }
    if e.early {
        return t.round(e.alpha * acc);
    }
    let x = t.round(acc);
    let h = |v: f32| t.round(v);
    match (e.case, t) {
        (1, T::F16) => half_of(f64::from(h(e.alpha)) * f64::from(x)),
        (1, _) => t.round(e.alpha * x),
        (_, T::F16) => half_of(f64::from(h(e.alpha)).mul_add(f64::from(x), f64::from(h(h(e.beta) * d)))),
        _ => t.round(e.alpha.mul_add(x, e.beta * d)),
    }
}

/// One output element of the port: `gk` the GEMM's K, `ab(q)` the operands of k `q`, `d` the old output.
/// int8 sums exactly in 32 bits and wraps to 8; the others sum each K batch from zero in `ck_walk`'s order with
/// fused multiply-adds, then meet as `s.store` says (in batch order).
pub fn sum(t: T, s: &Sums, e: Epi, gk: usize, ab: &dyn Fn(usize) -> (f32, f32), d: f32) -> f32 {
    if t == T::I8 {
        let acc = (0..gk).fold(0i32, |acc, q| {
            let (a, b) = ab(q);
            acc.wrapping_add(a as i32 * b as i32)
        });
        let x = f32::from(acc as i8);
        return match e.case {
            0 => x,
            1 => cvt_i8(e.alpha * x),
            _ => cvt_i8(e.alpha.mul_add(x, e.beta * d)),
        };
    }
    let (mut in_t, mut in_f, mut acc) = (0f32, 0f32, 0f32);
    for b in 0..s.kb {
        let (start, len) = match s.kb {
            1 => (0, gk),
            _ => (b * s.chunk, if b + 1 < s.kb { s.chunk } else { s.last }),
        };
        acc = 0.0;
        for loc in ck_walk(len, s) {
            let (x, y) = if loc < len && start + loc < gk { ab(start + loc) } else { (0.0, 0.0) };
            acc = x.mul_add(y, acc);
        }
        in_t = t.round(in_t + t.round(acc));
        in_f += acc;
    }
    match s.store {
        1 => in_t,
        2 => match e.case {
            0 => t.round(in_f),
            1 => t.round(in_f * e.alpha),
            _ => t.round(e.alpha.mul_add(in_f, e.beta * d)),
        },
        _ => epilogue(t, acc, d, e),
    }
}

/// The port's forward on the CPU: K = (z, y, x, channel), zeros in the padding.
pub fn cpu_fwd(g: &G, t: T, s: &Sums, e: Epi, x: &[f32], w: &[f32], old: &[f32]) -> Vec<f32> {
    let (cg, kg, fsp, osp) = (g.c / g.g, g.k / g.g, g.fsp(), g.osp());
    let gk = fsp * cg;
    (0..g.n * g.k * osp)
        .map(|idx| {
            let (pix, k, n) = (idx % osp, (idx / osp) % g.k, idx / osp / g.k);
            let ab = |q: usize| {
                let (c, r) = (q % cg, q / cg);
                (g.im2col(x, n, (k / kg) * cg + c, r, pix), w[(k * cg + c) * fsp + r])
            };
            sum(t, s, e, gk, &ab, old[idx])
        })
        .collect()
}

/// The port's backward data on the CPU: each dx the GEMM of its filter phase over K = (dot z, dot y, dot x,
/// output channel), empty where no tap reaches.
pub fn cpu_bwd(g: &G, t: T, s: &Sums, e: Epi, w: &[f32], dy: &[f32], old: &[f32]) -> Vec<f32> {
    let (cg, kg, fsp, osp, isp) = (g.c / g.g, g.k / g.g, g.fsp(), g.osp(), g.isp());
    let gcd = |mut a: usize, mut b: usize| {
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a
    };
    (0..g.n * g.c * isp)
        .map(|idx| {
            let (pix, c, n) = (idx % isp, (idx / isp) % g.c, idx / isp / g.c);
            let at = G::split(pix, g.i);
            let (mut phase, mut tilde, mut dots) = ([0usize; 3], [0usize; 3], [0usize; 3]);
            for d in 0..3 {
                tilde[d] = g.st[d] / gcd(g.st[d], g.dil[d]);
                let ph = (0..tilde[d]).find(|&ph| {
                    ((at[d] + g.pad[d]) as isize - (ph * g.dil[d]) as isize).rem_euclid(g.st[d] as isize) == 0
                });
                dots[d] = match ph {
                    Some(ph) if ph < g.f[d] => (g.f[d] - ph).div_ceil(tilde[d]),
                    _ => 0,
                };
                phase[d] = ph.unwrap_or(0);
            }
            let gk = dots.iter().product::<usize>() * kg;
            let ab = |q: usize| {
                let (ko, r) = ((c / cg) * kg + q % kg, q / kg);
                let dot = [r / (dots[1] * dots[2]), (r / dots[2]) % dots[1], r % dots[2]];
                let f: Vec<usize> = (0..3).map(|d| phase[d] + dot[d] * tilde[d]).collect();
                let wv = w[(ko * cg + c % cg) * fsp + (f[0] * g.f[1] + f[1]) * g.f[2] + f[2]];
                let mut opix = Some(0usize);
                for d in 0..3 {
                    let num = (at[d] + g.pad[d]) as isize - (f[d] * g.dil[d]) as isize;
                    let od = num / g.st[d] as isize;
                    opix = opix.filter(|_| num >= 0 && (od as usize) < g.o[d]).map(|p| p * g.o[d] + od as usize);
                }
                (opix.map_or(0.0, |p| dy[(n * g.k + ko) * osp + p]), wv)
            };
            sum(t, s, e, gk, &ab, old[idx])
        })
        .collect()
}

/// The port's backward weights on the CPU: K = (image, output pixel).
pub fn cpu_wrw(g: &G, t: T, s: &Sums, e: Epi, x: &[f32], dy: &[f32], old: &[f32]) -> Vec<f32> {
    let (cg, kg, fsp, osp) = (g.c / g.g, g.k / g.g, g.fsp(), g.osp());
    let gk = g.n * osp;
    (0..g.k * cg * fsp)
        .map(|idx| {
            let (r, cl, k) = (idx % fsp, (idx / fsp) % cg, idx / fsp / cg);
            let ab = |q: usize| {
                let (pix, n) = (q % osp, q / osp);
                (dy[(n * g.k + k) * osp + pix], g.im2col(x, n, (k / kg) * cg + cl, r, pix))
            };
            sum(t, s, e, gk, &ab, old[idx])
        })
        .collect()
}
