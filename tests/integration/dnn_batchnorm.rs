//! zlocm-dnn (`batchnorm`): batch normalization bit for bit against a CPU port of MIOpen 7.2.4's kernels for gfx950
//! (`projects/miopen/src/kernels/MIOpenBatchNorm*`): each kernel variant's sums in its order (per-thread loops, the
//! 64-lane DPP tree of `gcn_reduce2` and the waves added in order, or `lds_reduce2_2d`'s halving tree), its fused
//! multiply-adds and its float or double reciprocal square roots, in float, half and bfloat16, over shapes that make
//! MIOpen's heuristics pick each variant (asserted through `zlocm_dnn::bn_select`). `MIOPEN_DEVICE_CU` is 256, an
//! MI355X's compute units, so NHWC's choices are gfx950's. v_rsq and v_rcp are taken as the exact value rounded once,
//! as zlocm's kernels take them.

#![allow(non_upper_case_globals)]

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dnn.rs"]
mod dnn;
#[path = "common/gfx950.rs"]
mod gfx950;
#[path = "common/num.rs"]
mod num;

use dnn::*;
use gfx950::*;
use miopenBatchNormMode_t::*;
use miopenDataType_t::*;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use zlocm_dnn::bn_select::{Kid, Problem};
use zlocm_dnn::*;

/// The stored bits of `v` in type `t` (f32 bits for float).
fn store(t: u32, v: f32) -> u32 {
    match t {
        miopenFloat => v.to_bits(),
        miopenHalf => u32::from(f16_rne(v)),
        _ => u32::from(bf16_mio(v)),
    }
}

fn load(t: u32, b: u32) -> f32 {
    match t {
        miopenFloat => f32::from_bits(b),
        miopenHalf => num::from_f16(b as u16),
        _ => num::from_bf16(b as u16),
    }
}

fn upload(t: u32, bits: &[u32]) -> *mut c_void {
    if t == miopenFloat { dev(bits) } else { dev(&bits.iter().map(|&b| b as u16).collect::<Vec<u16>>()) }
}

fn download(t: u32, p: *mut c_void, n: usize) -> Vec<u32> {
    if t == miopenFloat { peek::<u32>(p, n) } else { peek::<u16>(p, n).into_iter().map(u32::from).collect() }
}

// ---------------------------------------------------------------------------------------------------------------
// Problems

#[derive(Clone, Copy)]
struct Act {
    mode: i32,
    alpha: f32,
    beta: f32,
}

const NONE: Act = Act { mode: 0, alpha: 0.0, beta: 0.0 };

impl Act {
    fn fwd(&self, v: f32, hip: bool) -> f32 {
        match self.mode {
            3 => 0f32.max(v),
            7 if hip => self.alpha.min(v.max(0.0)),
            7 => 0f32.max(self.alpha.min(v)),
            10 => self.alpha.max(self.beta.min(v)),
            _ => v,
        }
    }

    fn bwd(&self, dy: f32, xhat: f32, s: f32, b: f32) -> f32 {
        if self.mode == 0 {
            return dy;
        }
        let t = fma(s, xhat, b);
        let pass = match self.mode {
            3 => t > 0.0,
            7 => t > 0.0 && t <= self.alpha,
            _ => t > self.alpha && t <= self.beta,
        };
        if pass { dy } else { 0.0 }
    }
}

/// A problem: type, N, C, HW (a 4-D tensor N x C x H x W, H * W = hw), layout and activation.
#[derive(Clone, Copy)]
struct P {
    t: u32,
    n: usize,
    c: usize,
    hw: usize,
    nhwc: bool,
    act: Act,
}

impl P {
    fn new(t: u32, n: usize, c: usize, hw: usize, nhwc: bool) -> Self {
        Self { t, n, c, hw, nhwc, act: NONE }
    }
    fn chw(&self) -> usize {
        self.c * self.hw
    }
    fn nhw(&self) -> usize {
        self.n * self.hw
    }
    fn len(&self) -> usize {
        self.n * self.chw()
    }
    fn inhw(&self) -> f32 {
        (1.0 / self.nhw() as f64) as f32
    }
    /// The channel of memory index `i`.
    fn channel(&self, i: usize) -> usize {
        if self.nhwc { i % self.c } else { (i / self.hw) % self.c }
    }
    fn select(&self, backward: bool, stash: usize) -> Kid {
        Problem {
            n: self.n,
            c: self.c,
            hw: self.hw,
            nhwc: self.nhwc,
            float: self.t == miopenFloat,
            half: self.t == miopenHalf,
            backward,
            min_wg: (0.6f32 * 256.0) as usize,
        }
        .default_kid(stash)
    }
    fn desc(&self) -> miopenTensorDescriptor_t {
        let (n, c, h, w) = (self.n, self.c, 1, self.hw);
        let strides = if self.nhwc { [c * h * w, 1, w * c, c] } else { [c * h * w, h * w, w, 1] };
        strided(self.t, &[n, c, h, w], &strides)
    }
}

/// The per-thread (sum, fused multiply-add) pairs of one kernel pass: `sum += s`, `fma = fma(p, q, fma)`.
#[derive(Clone, Copy, Default)]
struct Acc {
    s: f32,
    f: f32,
}

impl Acc {
    fn add(&mut self, (s, p, q): (f32, f32, f32)) {
        self.s += s;
        self.f = fma(p, q, self.f);
    }
}

/// One work-group per channel (variants 0, 1, 3) reduced by `gcn_reduce2`: the sums and fused sums of `threads`.
fn reduce_single(acc: &[Acc], scale: f32) -> (f32, f32) {
    let s: Vec<f32> = acc.iter().map(|a| a.s).collect();
    let f: Vec<f32> = acc.iter().map(|a| a.f).collect();
    (gcn(&s) * scale, gcn(&f) * scale)
}

/// Variant 0's per-thread passes over channel `ch` (MIOpenBatchNorm*Spatial.cl, `MIO_BN_SEGMENT`): `term` of each
/// memory index (`None` past the tensor).
fn pass_v0(p: &P, threads: usize, ch: usize, term: &dyn Fn(Option<usize>) -> (f32, f32, f32)) -> Vec<Acc> {
    let (hw, nhw, chw, nchw) = (p.hw, p.nhw(), p.chw(), p.len());
    let t1 = threads / hw;
    let seg = (hw * if t1 == 0 { 1 } else { t1 }).min(nhw);
    let nloopm = nhw.div_ceil(seg) - 1;
    let segihw = seg / hw;
    let mut acc = vec![Acc::default(); threads];
    for (lid, a) in acc.iter_mut().enumerate().take(seg) {
        let (chwid, lidihw) = (ch * hw + lid % hw, lid / hw);
        for n in 0..nloopm {
            a.add(term(Some((n * segihw + lidihw) * chw + chwid)));
        }
        let index = (nloopm * segihw + lidihw) * chw + chwid;
        a.add(term((index < nchw).then_some(index)));
    }
    acc
}

/// Variant 1's index of element `l` of channel `ch`.
fn v1_at(p: &P, ch: usize, l: usize) -> usize {
    let (nidx, hwidx) = (l / p.hw, l % p.hw);
    if p.nhwc { nidx * p.chw() + hwidx * p.c + ch } else { nidx * p.chw() + ch * p.hw + hwidx }
}

/// Variant 1's statistics pass: one element per thread and stride, NCHW planes of 4096 or more four at a time
/// (forward: the tail at lid * 4 + LESS4; backward: lid + LESS4 for lid < REM4).
fn stats_v1(p: &P, threads: usize, ch: usize, x: &[f32], backward: bool) -> Vec<Acc> {
    let nhw = p.nhw();
    let mut acc = vec![Acc::default(); threads];
    let sq = |a: &mut Acc, v: f32| a.add((v, v, v));
    if !p.nhwc && p.hw >= 4096 {
        let grprd = threads * 4;
        let rem4 = nhw % grprd;
        let less4 = nhw - rem4;
        let four = |a: &mut Acc, i: usize| {
            for j in 0..4 {
                a.s += x[i + j];
            }
            for j in 0..4 {
                a.f = fma(x[i + j], x[i + j], a.f);
            }
        };
        for (lid, a) in acc.iter_mut().enumerate() {
            let mut k = lid * 4;
            while k < less4 {
                four(a, v1_at(p, ch, k));
                k += grprd;
            }
            if rem4 > 0 && (!backward || lid < rem4) {
                let i = v1_at(p, ch, if backward { lid + less4 } else { lid * 4 + less4 });
                if i < p.len() - 3 {
                    four(a, i);
                }
            }
        }
    } else {
        let rem = nhw % threads;
        let less = nhw - rem;
        for (lid, a) in acc.iter_mut().enumerate() {
            let mut k = lid;
            while k < less {
                sq(a, x[v1_at(p, ch, k)]);
                k += threads;
            }
            if lid < rem {
                let i = v1_at(p, ch, lid + less);
                sq(a, if i < p.len() { x[i] } else { 0.0 });
            }
        }
    }
    acc
}

/// Variant 3's pass: a thread per position of the plane over N.
fn pass_v3(p: &P, threads: usize, ch: usize, term: &dyn Fn(usize) -> (f32, f32, f32)) -> Vec<Acc> {
    let mut acc = vec![Acc::default(); threads];
    for (lid, a) in acc.iter_mut().enumerate().take(p.hw) {
        for n in 0..p.n {
            a.add(term(n * p.chw() + ch * p.hw + lid));
        }
    }
    acc
}

/// Variant 2's geometry of `kid`.
struct V2 {
    vec: usize,
    yl: usize,
    zl: usize,
    nelem: usize,
    yf: usize,
    zf: usize,
    ngrps: usize,
    ngrps2: usize,
    gcn: bool,
}

impl V2 {
    fn of(p: &P, kid: Kid) -> Self {
        let Kid::Multiple { vec, xl, yl, zl, nelem } = kid else { panic!("not variant 2: {kid:?}") };
        let (n, c, hw) = (p.n, p.c, p.hw);
        let yg = if p.nhwc { yl * hw.div_ceil(yl) } else { yl * (hw / vec).div_ceil(yl) };
        let zg = zl * (n / nelem).div_ceil(zl);
        let (mut yf, mut zf) = (yl, zl);
        if p.nhwc && c % 2 == 0 && xl % 2 == 0 {
            zf = zg / zl * zl;
            yf = xl * yl * zl / 2 / zf;
        }
        let vx = if p.nhwc { vec } else { 1 };
        let ldsgcn = xl * yl * zl / 64;
        Self { vec, yl, zl, nelem, yf, zf, ngrps: yg / yl, ngrps2: zg / zl, gcn: xl == 1 && ldsgcn != 1 && vx == 1 }
    }

    /// The (vx, vy) vector of a thread.
    fn v(&self, p: &P) -> (usize, usize) {
        if p.nhwc { (self.vec, 1) } else { (1, self.vec) }
    }

    /// The per-group pass (MeanVariance, DScaleDBias) for channel `ch`: each group's (sum, fused sum) after its
    /// reduction, indexed [ygroup][zgroup]; `term` of a memory index.
    fn groups(&self, p: &P, ch: usize, term: &dyn Fn(usize) -> (f32, f32, f32)) -> Vec<Vec<(f32, f32)>> {
        let (vx, vy) = self.v(p);
        let (xgid, comp) = (ch / vx, ch % vx);
        let (xstride, ystride) = if p.nhwc { (1, p.c) } else { (p.hw, 1) };
        let mut out = vec![vec![(0.0, 0.0); self.ngrps2]; self.ngrps];
        for (gy, row) in out.iter_mut().enumerate() {
            for (gz, cell) in row.iter_mut().enumerate() {
                let mut acc = vec![Acc::default(); self.yl * self.zl];
                for zl in 0..self.zl {
                    for yl in 0..self.yl {
                        let (ygid, zgid) = (gy * self.yl + yl, gz * self.zl + zl);
                        if ygid * vy >= p.hw || zgid >= p.n {
                            continue;
                        }
                        let a = &mut acc[yl + zl * self.yl];
                        let base = zgid * self.nelem * p.chw() + ygid * ystride * vy + xgid * xstride * vx;
                        for nn in 0..self.nelem {
                            let i = base + nn * p.chw();
                            if vx > 1 {
                                a.add(term(i + comp));
                            } else {
                                let terms: Vec<_> = (0..vy).map(|j| term(i + j)).collect();
                                for t in &terms {
                                    a.s += t.0;
                                }
                                for t in &terms {
                                    a.f = fma(t.1, t.2, a.f);
                                }
                            }
                        }
                    }
                }
                *cell = self.reduce(&acc, self.yl * self.zl);
            }
        }
        out
    }

    fn reduce(&self, acc: &[Acc], size: usize) -> (f32, f32) {
        let s: Vec<f32> = acc.iter().map(|a| a.s).collect();
        let f: Vec<f32> = acc.iter().map(|a| a.f).collect();
        if self.gcn { (gcn(&s), gcn(&f)) } else { (lds2d(&s, size), lds2d(&f, size)) }
    }

    /// The final kernels' sum of every group's pair, scaled.
    fn finish(&self, g: &[Vec<(f32, f32)>], scale: f32) -> (f32, f32) {
        let mut acc = vec![Acc::default(); self.yf * self.zf];
        for zf in 0..self.zf {
            for yf in 0..self.yf {
                let a = &mut acc[yf + zf * self.yf];
                let mut zo = zf;
                while zo < self.ngrps2 {
                    let mut yo = yf;
                    while yo < self.ngrps {
                        a.s += g[yo][zo].0;
                        a.f += g[yo][zo].1;
                        yo += self.yf;
                    }
                    zo += self.zf;
                }
            }
        }
        let (s, f) = self.reduce(&acc, self.yf * self.zf);
        (s * scale, f * scale)
    }
}

// ---------------------------------------------------------------------------------------------------------------
// References

struct Fwd {
    y: Vec<u32>,
    mean: Vec<f32>,
    inv: Vec<f32>,
    rm: Vec<f32>,
    rv: Vec<f32>,
}

/// Spatial training of `x` (memory order, as stored) by `kid`.
#[allow(clippy::too_many_arguments)]
fn fwd_ref(p: &P, kid: Kid, x: &[f32], scale: &[f32], bias: &[f32], eps: f64, factor: f64, r0: (f32, f32)) -> Fwd {
    let mut r = Fwd { y: vec![0; p.len()], mean: vec![], inv: vec![], rm: vec![], rv: vec![] };
    let small = (p.hw < 256 && p.n < 256) || (p.hw < 100 && p.n <= 256);
    let threads = if small { 256 } else { 1024 };
    let v2 = matches!(kid, Kid::Multiple { .. }).then(|| V2::of(p, kid));
    for ch in 0..p.c {
        let (mean, var) = match kid {
            Kid::Single(0) => reduce_single(
                &pass_v0(p, threads, ch, &|i| {
                    let v = i.map_or(0.0, |i| x[i]);
                    (v, v, v)
                }),
                p.inhw(),
            ),
            Kid::Single(1) => reduce_single(&stats_v1(p, threads, ch, x, false), p.inhw()),
            Kid::Single(3) => reduce_single(&pass_v3(p, threads, ch, &|i| (x[i], x[i], x[i])), p.inhw()),
            Kid::Single(v) => panic!("variant {v}"),
            Kid::Multiple { .. } => {
                let v2 = v2.as_ref().unwrap();
                v2.finish(&v2.groups(p, ch, &|i| (x[i], x[i], x[i])), p.inhw())
            }
        };
        let mut var = fma(-mean, mean, var);
        if var < 0.0 {
            var = 0.0;
        }
        let inv = rsqrt32(var + eps as f32);
        let f = factor as f32;
        r.rm.push(fma(mean, f, fma(-f, r0.0, r0.0)));
        let nf = p.nhw() as f32;
        let adjust = if p.nhw() == 1 { var } else { var * (nf / (nf - 1.0)) };
        r.rv.push(fma(1.0 - f, r0.1, f * adjust));
        r.mean.push(mean);
        r.inv.push(inv);
    }
    let hip = kid == Kid::Single(1);
    for (i, y) in r.y.iter_mut().enumerate() {
        let ch = p.channel(i);
        let v = fma(scale[ch], (x[i] - r.mean[ch]) * r.inv[ch], bias[ch]);
        *y = store(p.t, p.act.fwd(v, hip));
    }
    r
}

struct Bwd {
    dx: Vec<u32>,
    ds: Vec<f32>,
    db: Vec<f32>,
}

/// Spatial backward by `kid`; `saved` the saved mean and 1 / sqrt(variance + eps), else recomputed.
#[allow(clippy::too_many_arguments)]
fn bwd_ref(
    p: &P,
    kid: Kid,
    x: &[f32],
    dy: &[f32],
    scale: &[f32],
    bias: &[f32],
    eps: f64,
    saved: Option<(&[f32], &[f32])>,
) -> Bwd {
    let mut r = Bwd { dx: vec![0; p.len()], ds: vec![], db: vec![] };
    let threads = 1024;
    let v2 = matches!(kid, Kid::Multiple { .. }).then(|| V2::of(p, kid));
    let (mut means, mut invs) = (vec![], vec![]);
    for ch in 0..p.c {
        let (mean, inv) = match saved {
            Some((m, i)) => (m[ch], i[ch]),
            None => {
                let (mean, var) = match kid {
                    Kid::Single(0) => reduce_single(
                        &pass_v0(p, threads, ch, &|i| {
                            let v = i.map_or(0.0, |i| x[i]);
                            (v, v, v)
                        }),
                        p.inhw(),
                    ),
                    Kid::Single(1) => reduce_single(&stats_v1(p, threads, ch, x, true), p.inhw()),
                    Kid::Single(_) => reduce_single(&pass_v3(p, threads, ch, &|i| (x[i], x[i], x[i])), p.inhw()),
                    Kid::Multiple { .. } => {
                        let v2 = v2.as_ref().unwrap();
                        v2.finish(&v2.groups(p, ch, &|i| (x[i], x[i], x[i])), p.inhw())
                    }
                };
                let var = fma(-mean, mean, var).max(0.0);
                let inv = if v2.is_some() { rsqrt32(var + eps as f32) } else { rsqrt64(f64::from(var) + eps) as f32 };
                (mean, inv)
            }
        };
        means.push(mean);
        invs.push(inv);
        let (s, b) = (scale[ch], if p.act.mode != 0 { bias[ch] } else { 0.0 });
        let xhat = |i: usize| (x[i] - mean) * inv;
        let term = |i: usize| {
            let xh = xhat(i);
            let d = p.act.bwd(dy[i], xh, s, b);
            (d, xh, d)
        };
        let (db, ds) = match kid {
            Kid::Single(0) => reduce_single(
                &pass_v0(p, threads, ch, &|i| match i {
                    Some(i) => term(i),
                    None => {
                        let xh = if saved.is_some() { 0.0 } else { (0.0 - mean) * inv };
                        let d = p.act.bwd(0.0, xh, s, b);
                        (d, xh, d)
                    }
                }),
                1.0,
            ),
            Kid::Single(1) => {
                let (nhw, grprd) = (p.nhw(), if p.nhwc { threads } else { threads * 4 });
                let w = if p.nhwc { 1 } else { 4 };
                let less4 = nhw - nhw % grprd;
                let mut acc = vec![Acc::default(); threads];
                let group = |a: &mut Acc, i: usize| {
                    let t: Vec<_> = (0..w).map(|j| term(i + j)).collect();
                    for e in &t {
                        a.s += e.0;
                    }
                    for e in &t {
                        a.f = fma(e.1, e.2, a.f);
                    }
                };
                for (lid, a) in acc.iter_mut().enumerate() {
                    let mut k = lid * w;
                    while k < less4 {
                        group(a, v1_at(p, ch, k));
                        k += grprd;
                    }
                    if nhw % grprd > 0 {
                        let i = v1_at(p, ch, lid * w + less4);
                        if i + w <= p.len() {
                            group(a, i);
                        }
                    }
                }
                reduce_single(&acc, 1.0)
            }
            Kid::Single(_) => reduce_single(&pass_v3(p, threads, ch, &term), 1.0),
            Kid::Multiple { .. } => {
                let v2 = v2.as_ref().unwrap();
                v2.finish(&v2.groups(p, ch, &term), 1.0)
            }
        };
        r.ds.push(ds);
        r.db.push(db);
    }
    let nhw = p.nhw() as f32;
    for (i, out) in r.dx.iter_mut().enumerate() {
        let ch = p.channel(i);
        let (s, b) = (scale[ch], if p.act.mode != 0 { bias[ch] } else { 0.0 });
        let xhat = (x[i] - means[ch]) * invs[ch];
        let d = p.act.bwd(dy[i], xhat, s, b);
        let t1 = fma(nhw, d, -r.db[ch]);
        let t2 = -xhat * r.ds[ch];
        let t3 = (s * invs[ch]) * p.inhw();
        *out = store(p.t, t3 * (t2 + t1));
    }
    r
}

// ---------------------------------------------------------------------------------------------------------------
// Runs

/// Device inputs of `p`: x and dy (as stored and as values), scale and bias.
struct Data {
    xb: Vec<u32>,
    x: Vec<f32>,
    dyb: Vec<u32>,
    dy: Vec<f32>,
    scale: Vec<f32>,
    bias: Vec<f32>,
}

fn inputs(p: &P, features: usize, seed: u32) -> Data {
    let xb: Vec<u32> = data(p.len(), seed).iter().map(|v| store(p.t, v * 3.0 + 0.5)).collect();
    let dyb: Vec<u32> = data(p.len(), seed + 1).iter().map(|&v| store(p.t, v)).collect();
    Data {
        x: xb.iter().map(|&b| load(p.t, b)).collect(),
        dy: dyb.iter().map(|&b| load(p.t, b)).collect(),
        xb,
        dyb,
        scale: data(features, seed + 2).iter().map(|v| v + 1.5).collect(),
        bias: data(features, seed + 3),
    }
}

fn act_desc(a: Act) -> miopenActivationDescriptor_t {
    if a.mode == 0 {
        return null_mut();
    }
    let mut d = null_mut();
    ok(unsafe { miopenCreateActivationDescriptor(&mut d) });
    ok(unsafe { miopenSetActivationDescriptor(d, a.mode as u32, f64::from(a.alpha), f64::from(a.beta), 0.0) });
    d
}

fn bits(v: &[f32]) -> Vec<u32> {
    v.iter().map(|f| f.to_bits()).collect()
}

#[track_caller]
fn same(what: &str, got: &[u32], want: &[u32]) {
    assert_eq!(got.len(), want.len(), "{what}: lengths");
    if let Some(i) = (0..got.len()).find(|&i| got[i] != want[i]) {
        panic!("{what}: element {i}: got {:#x}, want {:#x}", got[i], want[i]);
    }
}

/// Spatial training then backward (saved statistics and recomputed) of `p`, the kernels `fwd` and `bwd` (unsaved)
/// picks, against the references.
fn spatial_case(h: miopenHandle_t, p: P, fwd: Kid, bwd: Option<Kid>) {
    let ctx = format!("{} n{} c{} hw{} {}", p.t, p.n, p.c, p.hw, if p.nhwc { "NHWC" } else { "NCHW" });
    assert_eq!(p.select(false, 2), fwd, "{ctx}: forward kernel");
    let d = inputs(&p, p.c, 40);
    let (xd, pd) = (p.desc(), strided(miopenFloat, &[1, p.c, 1, 1], &[p.c, 1, 1, 1]));
    let act = act_desc(p.act);
    let (one, zero) = (1.0f32, 0.0f32);
    let (al, be) = (&one as *const f32 as *mut c_void, &zero as *const f32 as *mut c_void);
    let (xp, yp) = (upload(p.t, &d.xb), upload(p.t, &vec![0; p.len()]));
    let (sp, bp) = (dev(&d.scale), dev(&d.bias));
    let (rm, rv) = (dev(&vec![0.1f32; p.c]), dev(&vec![0.9f32; p.c]));
    let (sm, si) = (zeros::<f32>(p.c), zeros::<f32>(p.c));
    let (eps, factor) = (1e-5, 0.3);
    ok(unsafe {
        miopenBatchNormForwardTrainingActivation(
            h,
            miopenBNSpatial,
            al,
            be,
            xd,
            xp,
            xd,
            yp,
            pd,
            pd,
            pd,
            pd,
            sp,
            bp,
            factor,
            rm,
            rv,
            eps,
            sm,
            si,
            act,
        )
    });
    let r = fwd_ref(&p, fwd, &d.x, &d.scale, &d.bias, eps, factor, (0.1, 0.9));
    same(&format!("{ctx}: y"), &download(p.t, yp, p.len()), &r.y);
    same(&format!("{ctx}: saved mean"), &peek::<u32>(sm, p.c), &bits(&r.mean));
    same(&format!("{ctx}: saved inverse"), &peek::<u32>(si, p.c), &bits(&r.inv));
    same(&format!("{ctx}: running mean"), &peek::<u32>(rm, p.c), &bits(&r.rm));
    same(&format!("{ctx}: running variance"), &peek::<u32>(rv, p.c), &bits(&r.rv));
    if let Some(bwd) = bwd {
        let (a, b) = ab(&one, &zero);
        for saved in [false, true] {
            let kid = p.select(true, if saved { 2 } else { 4 });
            if !saved {
                assert_eq!(kid, bwd, "{ctx}: backward kernel");
            }
            let (dyp, dxp) = (upload(p.t, &d.dyb), upload(p.t, &vec![0; p.len()]));
            let (ds, db) = (zeros::<f32>(p.c), zeros::<f32>(p.c));
            let (m, i) = if saved { (sm as *const c_void, si as *const c_void) } else { (null(), null()) };
            ok(unsafe {
                miopenBatchNormBackwardActivation(
                    h,
                    miopenBNSpatial,
                    a,
                    b,
                    a,
                    b,
                    xd,
                    xp,
                    xd,
                    dyp,
                    xd,
                    dxp,
                    pd,
                    pd,
                    pd,
                    pd,
                    sp,
                    bp,
                    ds,
                    db,
                    eps,
                    m,
                    i,
                    act,
                )
            });
            let stats = saved.then_some((r.mean.as_slice(), r.inv.as_slice()));
            let w = bwd_ref(&p, kid, &d.x, &d.dy, &d.scale, &d.bias, eps, stats);
            let what = format!("{ctx} saved {saved} {kid:?}");
            same(&format!("{what}: dscale"), &peek::<u32>(ds, p.c), &bits(&w.ds));
            same(&format!("{what}: dbias"), &peek::<u32>(db, p.c), &bits(&w.db));
            same(&format!("{what}: dx"), &download(p.t, dxp, p.len()), &w.dx);
            for q in [dyp, dxp, ds, db] {
                free(q);
            }
        }
    }
    for q in [xp, yp, sp, bp, rm, rv, sm, si] {
        free(q);
    }
}

fn mib(vec: usize, xl: usize, yl: usize, zl: usize, nelem: usize) -> Kid {
    Kid::Multiple { vec, xl, yl, zl, nelem }
}

fn setup() -> Option<miopenHandle_t> {
    // SAFETY: set before any MIOpen call of this binary reads it; the tests' GPU lock serializes them.
    unsafe { std::env::set_var("MIOPEN_DEVICE_CU", "256") };
    handle()
}

#[test]
fn spatial_single_kernels() {
    let Some(h) = setup() else { return };
    let (v0, v1, v3) = (Kid::Single(0), Kid::Single(1), Kid::Single(3));
    for t in [miopenFloat, miopenHalf, miopenBFloat16] {
        // Variant 0 both ways; 256 threads forward, 1024 backward.
        spatial_case(h, P::new(t, 4, 3, 30, false), v0, Some(v0));
        // Variant 1: 1100 positions; 4100 (four at a time, the tails at their quirky offsets).
        spatial_case(h, P::new(t, 2, 2, 1100, false), v1, Some(v1));
        spatial_case(h, P::new(t, 2, 2, 4100, false), v1, Some(v1));
        // Variant 3 both ways: H * W in (512, 1024], N < 32 (and N < 3, else variant 2 forward).
        spatial_case(h, P::new(t, 2, 2, 600, false), v3, Some(v3));
    }
    // Backward variant 3 by N > 64 and H * W in (160, 512].
    spatial_case(h, P::new(miopenFloat, 65, 2, 200, false), v0, Some(v3));
    // Mixed precision: variant 1 forward by H * W > 512 (N >= 32), backward by H * W in (60, 200) for half.
    spatial_case(h, P::new(miopenHalf, 40, 2, 700, false), v1, Some(v1));
    spatial_case(h, P::new(miopenHalf, 4, 2, 100, false), v0, Some(v1));
    // Activations, each kernel's.
    for (mode, alpha, beta) in [(3, 0.0, 0.0), (7, 0.7, 0.0), (10, -0.4, 0.9)] {
        let act = Act { mode, alpha, beta };
        spatial_case(h, P { act, ..P::new(miopenFloat, 4, 3, 30, false) }, v0, Some(v0));
        spatial_case(h, P { act, ..P::new(miopenHalf, 2, 2, 1100, false) }, v1, Some(v1));
        spatial_case(h, P { act, ..P::new(miopenBFloat16, 2, 2, 600, false) }, v3, Some(v3));
    }
}

#[test]
fn spatial_multiple_kernels() {
    let Some(h) = setup() else { return };
    // NCHW: vectors of 4, 2 and 1 reduced by gcn_reduce2; 64-thread groups by lds_reduce2_2d; a stash in N
    // (method 1) where the last group of H * W holds less than the statistics.
    spatial_case(h, P::new(miopenFloat, 4, 2, 600, false), mib(4, 1, 256, 1, 4), Some(Kid::Single(3)));
    spatial_case(h, P::new(miopenFloat, 4, 2, 602, false), mib(2, 1, 512, 1, 4), None);
    spatial_case(h, P::new(miopenFloat, 4, 2, 601, false), mib(1, 1, 1024, 1, 4), None);
    spatial_case(h, P::new(miopenFloat, 769, 1, 160, false), mib(4, 1, 64, 1, 769), None);
    for t in [miopenFloat, miopenHalf] {
        spatial_case(h, P::new(t, 769, 1, 1025, false), mib(1, 1, 1024, 1, 769), None);
    }
    // NHWC: always variant 2 first; vectors of channels, final kernels of 2 columns; half with odd C (stash method
    // 2, or variant 1 where the stash does not fit), bfloat16 with even C.
    spatial_case(h, P::new(miopenFloat, 4, 8, 30, true), mib(4, 2, 64, 1, 4), Some(mib(4, 2, 64, 1, 4)));
    spatial_case(h, P::new(miopenHalf, 4, 3, 30, true), mib(1, 4, 32, 1, 4), Some(Kid::Single(1)));
    spatial_case(h, P::new(miopenBFloat16, 2, 6, 30, true), mib(1, 8, 16, 1, 2), Some(mib(1, 8, 16, 1, 2)));
    let act = Act { mode: 10, alpha: -0.4, beta: 0.9 };
    spatial_case(h, P { act, ..P::new(miopenHalf, 4, 8, 30, true) }, mib(4, 2, 64, 1, 4), None);
}

/// Per-activation training and backward (MIOpenBatchNormFwdTrainPerAct.cl, MIOpenBatchNormBwdPerAct.cl).
#[test]
fn per_activation() {
    let Some(h) = setup() else { return };
    for t in [miopenFloat, miopenHalf, miopenBFloat16] {
        for (n, c, hw) in [(4usize, 3usize, 30usize), (5, 2, 100)] {
            let p = P::new(t, n, c, hw, false);
            let f = c * hw;
            let d = inputs(&p, f, 50);
            let xd = p.desc();
            let pd = strided(miopenFloat, &[1, c, 1, hw], &[f, hw, hw, 1]);
            let (one, zero) = (1.0f32, 0.0f32);
            let (al, be) = (&one as *const f32 as *mut c_void, &zero as *const f32 as *mut c_void);
            let (xp, yp) = (upload(t, &d.xb), upload(t, &vec![0; p.len()]));
            let (sp, bp) = (dev(&d.scale), dev(&d.bias));
            let (rm, rv) = (dev(&vec![0.1f32; f]), dev(&vec![0.9f32; f]));
            let (sm, si) = (zeros::<f32>(f), zeros::<f32>(f));
            let (eps, factor) = (1e-5, 0.3);
            ok(unsafe {
                miopenBatchNormalizationForwardTraining(
                    h,
                    miopenBNPerActivation,
                    al,
                    be,
                    xd,
                    xp,
                    xd,
                    yp,
                    pd,
                    sp,
                    bp,
                    factor,
                    rm,
                    rv,
                    eps,
                    sm,
                    si,
                )
            });
            let (mut y, mut mean, mut inv, mut wrm, mut wrv) = (vec![0; p.len()], vec![], vec![], vec![], vec![]);
            let invn = 1.0 / n as f32;
            let fct = factor as f32;
            for a in 0..f {
                let at = |k: usize| k * f + a;
                let mut m = 0f32;
                for k in 0..n {
                    m += d.x[at(k)];
                }
                m *= invn;
                let mut v = 0f32;
                for k in 0..n {
                    let e = d.x[at(k)] - m;
                    v = fma(e, e, v);
                }
                v *= invn;
                let iv = rsqrt64(f64::from(v) + eps) as f32;
                for k in 0..n {
                    y[at(k)] = store(t, fma(d.scale[a], (d.x[at(k)] - m) * iv, d.bias[a]));
                }
                wrm.push(fma(m, fct, fma(-fct, 0.1, 0.1)));
                let nd = f64::from(n as f32);
                let adjust = (f64::from(v) * (nd / (nd - 1.0))) as f32;
                wrv.push(fma(1.0 - fct, 0.9, fct * adjust));
                mean.push(m);
                inv.push(iv);
            }
            let ctx = format!("per-activation {t} n{n} c{c} hw{hw}");
            same(&format!("{ctx}: y"), &download(t, yp, p.len()), &y);
            same(&format!("{ctx}: saved mean"), &peek::<u32>(sm, f), &bits(&mean));
            same(&format!("{ctx}: saved inverse"), &peek::<u32>(si, f), &bits(&inv));
            same(&format!("{ctx}: running mean"), &peek::<u32>(rm, f), &bits(&wrm));
            same(&format!("{ctx}: running variance"), &peek::<u32>(rv, f), &bits(&wrv));
            let (a, b) = ab(&one, &zero);
            for saved in [false, true] {
                let (dyp, dxp) = (upload(t, &d.dyb), upload(t, &vec![0; p.len()]));
                let (ds, db) = (zeros::<f32>(f), zeros::<f32>(f));
                let (m, i) = if saved { (sm as *const c_void, si as *const c_void) } else { (null(), null()) };
                ok(unsafe {
                    miopenBatchNormalizationBackward(
                        h,
                        miopenBNPerActivation,
                        a,
                        b,
                        a,
                        b,
                        xd,
                        xp,
                        xd,
                        dyp,
                        xd,
                        dxp,
                        pd,
                        sp,
                        ds,
                        db,
                        eps,
                        m,
                        i,
                    )
                });
                let nf = n as f32;
                let (mut dx, mut wds, mut wdb) = (vec![0; p.len()], vec![], vec![]);
                for ai in 0..f {
                    let at = |k: usize| k * f + ai;
                    let (mm, iv) = if saved {
                        (mean[ai], inv[ai])
                    } else {
                        let mut mm = 0f32;
                        for k in 0..n {
                            mm += d.x[at(k)];
                        }
                        mm = ocl_div(mm, nf);
                        let mut v = 0f32;
                        for k in 0..n {
                            let e = d.x[at(k)] - mm;
                            v = fma(e, e, v);
                        }
                        v = ocl_div(v, nf);
                        (mm, rsqrt64(f64::from(v) + eps) as f32)
                    };
                    let s = d.scale[ai];
                    let (mut pdb, mut pds, mut dxhat, mut dxhathat) = (0f32, 0f32, 0f32, 0f32);
                    for k in 0..n {
                        let xh = (d.x[at(k)] - mm) * iv;
                        let g = d.dy[at(k)];
                        pdb += g;
                        pds = fma(xh, g, pds);
                        let t1 = s * g;
                        dxhat += t1;
                        dxhathat = fma(t1, xh, dxhathat);
                    }
                    for k in 0..n {
                        let xh = (d.x[at(k)] - mm) * iv;
                        let t1 = fma(xh, dxhathat, dxhat);
                        let t2 = fma(nf, d.dy[at(k)] * s, -t1);
                        dx[at(k)] = store(t, ocl_div(iv, nf) * t2);
                    }
                    wds.push(pds);
                    wdb.push(pdb);
                }
                let what = format!("{ctx} saved {saved}");
                same(&format!("{what}: dscale"), &peek::<u32>(ds, f), &bits(&wds));
                same(&format!("{what}: dbias"), &peek::<u32>(db, f), &bits(&wdb));
                same(&format!("{what}: dx"), &download(t, dxp, p.len()), &dx);
                for q in [dyp, dxp, ds, db] {
                    free(q);
                }
            }
            for q in [xp, yp, sp, bp, rm, rv, sm, si] {
                free(q);
            }
        }
    }
}

/// Inference (MIOpenBatchNormFwdInfer{Spatial,PerAct}.cl): y = scale * (x - mean) * rsqrt(|var + eps|) + bias, the
/// spatial kernel's activation after.
#[test]
fn inference() {
    let Some(h) = setup() else { return };
    let act = Act { mode: 7, alpha: 0.8, beta: 0.0 };
    for t in [miopenFloat, miopenHalf, miopenBFloat16] {
        for nhwc in [false, true] {
            for mode in [miopenBNSpatial, miopenBNPerActivation] {
                let p = P { act, ..P::new(t, 3, 4, 30, nhwc) };
                let spatial = mode == miopenBNSpatial;
                let f = if spatial { p.c } else { p.chw() };
                let d = inputs(&p, f, 60);
                let mean: Vec<f32> = data(f, 64);
                let var: Vec<f32> = data(f, 65).iter().map(|v| v.abs() + 0.1).collect();
                let pd = if spatial {
                    strided(miopenFloat, &[1, p.c, 1, 1], &[p.c, 1, 1, 1])
                } else {
                    strided(miopenFloat, &[1, p.c, 1, p.hw], &[f, p.hw, p.hw, 1])
                };
                let (one, zero) = (1.0f32, 0.0f32);
                let (al, be) = (&one as *const f32 as *mut c_void, &zero as *const f32 as *mut c_void);
                let (xp, yp) = (upload(t, &d.xb), upload(t, &vec![0; p.len()]));
                let (sp, bp, mp, vp) = (dev(&d.scale), dev(&d.bias), dev(&mean), dev(&var));
                let ad = if spatial { act_desc(act) } else { null_mut() };
                let xd = p.desc();
                let eps = 1e-5;
                ok(unsafe {
                    miopenBatchNormForwardInferenceActivation(
                        h, mode, al, be, xd, xp, xd, yp, pd, pd, pd, pd, sp, bp, mp, vp, eps, ad,
                    )
                });
                // The kernels index parameters by c * cStride + p * hwStride, NHWC's cStride 1 and hwStride C.
                let want: Vec<u32> = (0..p.len())
                    .map(|i| {
                        let (c, q) = if nhwc { (i % p.c, (i % p.chw()) / p.c) } else { ((i / p.hw) % p.c, i % p.hw) };
                        let k = if spatial {
                            c
                        } else if nhwc {
                            c + q * p.c
                        } else {
                            c * p.hw + q
                        };
                        let inv = rsqrt32((var[k] + eps as f32).abs());
                        let v = fma(d.scale[k], (d.x[i] - mean[k]) * inv, d.bias[k]);
                        store(t, if spatial { act.fwd(v, false) } else { v })
                    })
                    .collect();
                same(&format!("inference {t} nhwc {nhwc} mode {mode}"), &download(t, yp, p.len()), &want);
                for q in [xp, yp, sp, bp, mp, vp] {
                    free(q);
                }
            }
        }
    }
}

/// MIOpen's backward of a spatial problem whose activation the spatial solver lacks falls to the per-activation
/// solver: with H * W = 1 that is the spatial result; past it MIOpen's kernel would write C * H * W gradients into
/// C, refused here.
#[test]
fn spatial_backward_fallback() {
    let Some(h) = setup() else { return };
    let tanh = Act { mode: 2, alpha: 1.0, beta: 1.0 };
    for hw in [1usize, 4] {
        let p = P { act: tanh, ..P::new(miopenFloat, 8, 3, hw, false) };
        let d = inputs(&p, p.c, 70);
        let (xd, pd) = (p.desc(), strided(miopenFloat, &[1, p.c, 1, 1], &[p.c, 1, 1, 1]));
        let act = act_desc(tanh);
        let (one, zero) = (1.0f32, 0.0f32);
        let (a, b) = ab(&one, &zero);
        let (xp, dyp, dxp) = (upload(p.t, &d.xb), upload(p.t, &d.dyb), upload(p.t, &vec![0; p.len()]));
        let (sp, bp, ds, db) = (dev(&d.scale), dev(&d.bias), zeros::<f32>(p.c), zeros::<f32>(p.c));
        let s = unsafe {
            miopenBatchNormBackwardActivation(
                h,
                miopenBNSpatial,
                a,
                b,
                a,
                b,
                xd,
                xp,
                xd,
                dyp,
                xd,
                dxp,
                pd,
                pd,
                pd,
                pd,
                sp,
                bp,
                ds,
                db,
                1e-5,
                null(),
                null(),
                act,
            )
        };
        if hw == 1 {
            ok(s);
            assert!(peek::<f32>(db, p.c).iter().zip(0..p.c).all(|(&g, c)| {
                let want: f32 = (0..p.n).map(|k| d.dy[k * p.c + c]).fold(0.0, |s, v| s + v);
                g == want
            }));
        } else {
            assert_eq!(s, miopenStatus_t::miopenStatusNotImplemented);
        }
        for q in [xp, dyp, dxp, sp, bp, ds, db] {
            free(q);
        }
    }
}

#[test]
fn separate_training_statistics_and_inverse_variance_inference() {
    let Some(h) = setup() else { return };
    let (one, zero) = (1.0f32, 0.0f32);
    let (a, b) = ab(&one, &zero);
    let (a, b) = (a.cast_mut(), b.cast_mut());
    let (xd, pd) = (f32_tensor(&[2, 1, 1, 1]), f32_tensor(&[1, 1, 1, 1]));
    let relu = act_desc(Act { mode: 3, alpha: 0.0, beta: 0.0 });
    let (x, y) = (dev(&[-1.0f32, 3.0]), zeros::<f32>(2));
    let (scale, bias) = (dev(&[one]), dev(&[zero]));
    let (previous_mean, previous_var) = (dev(&[5.0f32]), dev(&[10.0f32]));
    let (next_mean, next_var) = (zeros::<f32>(1), zeros::<f32>(1));
    let (mean, inverse_var) = (dev(&[1.0f32]), dev(&[0.25f32]));
    let mode = miopenBNSpatial;
    unsafe {
        ok(miopenBatchNormalizationForwardTraining_V3(
            h,
            mode,
            a,
            b,
            xd,
            x,
            xd,
            y,
            pd,
            pd,
            pd,
            pd,
            scale,
            bias,
            0.25,
            previous_mean,
            previous_var,
            next_mean,
            next_var,
            0.0,
            null_mut(),
            null_mut(),
        ));
        assert_eq!(peek::<f32>(y, 2), [-1.0, 1.0]);
        assert_eq!(peek::<f32>(next_mean, 1), [4.0]);
        assert_eq!(peek::<f32>(next_var, 1), [9.5]);
        ok(miopenBatchNormForwardTrainingActivation_V2(
            h,
            mode,
            a,
            b,
            xd,
            x,
            xd,
            y,
            pd,
            pd,
            pd,
            pd,
            scale,
            bias,
            0.25,
            previous_mean,
            previous_var,
            next_mean,
            next_var,
            0.0,
            null_mut(),
            null_mut(),
            relu,
        ));
        assert_eq!(peek::<f32>(y, 2), [0.0, 1.0]);
        assert_eq!(peek::<f32>(previous_mean, 1), [5.0]);
        assert_eq!(peek::<f32>(previous_var, 1), [10.0]);
        ok(miopenBatchNormalizationForwardInferenceInvVariance(
            h,
            mode,
            a,
            b,
            xd,
            x,
            xd,
            y,
            pd,
            pd,
            pd,
            pd,
            scale,
            bias,
            mean,
            inverse_var,
        ));
        assert_eq!(peek::<f32>(y, 2), [-0.5, 0.5]);
        ok(miopenBatchNormForwardInferenceActivationInvVariance(
            h,
            mode,
            a,
            b,
            xd,
            x,
            xd,
            y,
            pd,
            pd,
            pd,
            pd,
            scale,
            bias,
            mean,
            inverse_var,
            relu,
        ));
        assert_eq!(peek::<f32>(y, 2), [0.0, 0.5]);
        let singleton = f32_tensor(&[1, 1, 1, 1]);
        let status = miopenBatchNormalizationForwardTraining_V3(
            h,
            mode,
            a,
            b,
            singleton,
            x,
            singleton,
            y,
            pd,
            pd,
            pd,
            pd,
            scale,
            bias,
            0.25,
            previous_mean,
            previous_var,
            next_mean,
            next_var,
            0.0,
            null_mut(),
            null_mut(),
        );
        assert_eq!(status, miopenStatus_t::miopenStatusBadParm);
        ok(miopenDestroyTensorDescriptor(singleton));
        ok(miopenDestroyActivationDescriptor(relu));
        ok(miopenDestroyTensorDescriptor(xd));
        ok(miopenDestroyTensorDescriptor(pd));
        ok(miopenDestroy(h));
    }
    for p in [x, y, scale, bias, previous_mean, previous_var, next_mean, next_var, mean, inverse_var] {
        free(p);
    }
}
