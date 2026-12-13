//! zlocm-dnn (`bn_fused`): fusion plans' batch normalization with an activation against a CPU port of MIOpen
//! 7.2.4's fused kernels for gfx950 (`projects/miopen/src/kernels/MIOpenBatchNormActiv*.cl`, the variants
//! `projects/miopen/src/solver/batchnorm/*_fused.cpp` picks): each variant's per-thread sums in their order, the
//! 64-lane DPP tree of `gcn_reduce2` and the waves added in order, the fused multiply-adds, float or double
//! reciprocal square roots, OpenCL's divisions and the activations, in float, half (FPMIX: float arithmetic) and
//! bfloat16 (BFPMIX: float arithmetic, results rounded to nearest even).
//! The activations' transcendentals are OpenCL's float built-ins as MIOpen's kernels take them (`common/ocml.rs`:
//! ROCm 7.2.4's ocml and LLVM's lowerings, with gfx950's v_exp_f32, v_log_f32 and v_rcp_f32 as zlocm's translator
//! computes them), so every output is compared bit for bit. The plans MIOpen 7.2.4 fails to build though documented
//! (bfloat16, forward CLAMP, backward per activation) run as its sources intend; double plans fail to compile with
//! `miopenStatusUnknownError`.

#![allow(non_upper_case_globals)]

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dnn.rs"]
mod dnn;
#[path = "common/gfx950.rs"]
mod gfx950;
#[path = "common/num.rs"]
mod num;
#[path = "common/ocml.rs"]
mod ocml;

use dnn::*;
use gfx950::*;
use miopenActivationMode_t::*;
use miopenBatchNormMode_t::*;
use miopenDataType_t::*;
use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_dnn::*;

const UNKNOWN: u32 = miopenStatus_t::miopenStatusUnknownError;

// ---------------------------------------------------------------------------------------------------------------
// Data

/// MIOpen's float_to_bfloat16 (bfloat16_dev.hpp, bfloat16.hpp): round to nearest even; a NaN keeps its high half,
/// the low mantissa bit set where the dropped half was not 0.
fn bf16_rne(v: f32) -> u16 {
    let u = v.to_bits();
    let u = if u & 0x7f80_0000 == 0x7f80_0000 {
        if u & 0xffff != 0 { u | 0x1_0000 } else { u }
    } else {
        u.wrapping_add(0x7fff + ((u >> 16) & 1))
    };
    (u >> 16) as u16
}

fn store(t: u32, v: f32) -> u32 {
    match t {
        miopenFloat => v.to_bits(),
        miopenBFloat16 => u32::from(bf16_rne(v)),
        _ => u32::from(f16_rne(v)),
    }
}

fn load(t: u32, b: u32) -> f32 {
    match t {
        miopenFloat => f32::from_bits(b),
        miopenBFloat16 => f32::from_bits(b << 16),
        _ => num::from_f16(b as u16),
    }
}

fn upload(t: u32, bits: &[u32]) -> *mut c_void {
    if t == miopenFloat { dev(bits) } else { dev(&bits.iter().map(|&b| b as u16).collect::<Vec<u16>>()) }
}

fn download(t: u32, p: *mut c_void, n: usize) -> Vec<u32> {
    if t == miopenFloat { peek::<u32>(p, n) } else { peek::<u16>(p, n).into_iter().map(u32::from).collect() }
}

/// Values of type `t` (bits and value): `data` scaled by `mul` and shifted by `add`.
fn values(t: u32, n: usize, seed: u32, mul: f32, add: f32) -> (Vec<u32>, Vec<f32>) {
    let b: Vec<u32> = data(n, seed).iter().map(|v| store(t, v * mul + add)).collect();
    let v = b.iter().map(|&b| load(t, b)).collect();
    (b, v)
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

/// `half_float::half(v)` of half 1.12.0 (rounded toward zero), as MIOpen's invoker converts half parameters.
fn half_trunc(v: f32) -> u16 {
    let b = v.to_bits();
    let sign = ((b >> 16) & 0x8000) as u16;
    let (exp, man) = ((b >> 23) & 0xff, b & 0x7f_ffff);
    let mag = match exp {
        255 => 0x7c00 | (man >> 13) as u16,
        143.. => 0x7c00,
        113..=142 => (((exp - 112) << 10) | (man >> 13)) as u16,
        103..=112 => ((0x80_0000 | man) >> (126 - exp)) as u16,
        _ => 0,
    };
    sign | mag
}

// ---------------------------------------------------------------------------------------------------------------
// The activation (activation_functions.h)

#[derive(Clone, Copy, Debug)]
struct Act {
    mode: u32,
    alpha: f64,
    beta: f64,
    gamma: f64,
}

const fn act(mode: u32, alpha: f64, beta: f64, gamma: f64) -> Act {
    Act { mode, alpha, beta, gamma }
}

/// The activation as the kernel built for `t` takes it: `_FLOAT` parameters widened to float.
struct K {
    mode: u32,
    alpha: f32,
    beta: f32,
    gamma: f32,
    ds: f32,
    eps: f32,
}

impl K {
    fn of(a: &Act, t: u32) -> Self {
        let p = |v: f64| match t {
            miopenHalf => num::from_f16(half_trunc(v as f32)),
            miopenBFloat16 => load(t, store(t, v as f32)),
            _ => v as f32,
        };
        let eps = if t == miopenHalf { num::from_f16(0x0011) } else { 1e-6 };
        K { mode: a.mode, alpha: p(a.alpha), beta: p(a.beta), gamma: p(a.gamma), ds: p(a.beta * a.gamma), eps }
    }

    fn fwd(&self, x: f32) -> f32 {
        match self.mode {
            1 => ocl_div(1.0, 1.0 + ocml::expf(-x)),
            2 => self.beta * ocml::tanhf(self.alpha * x),
            3 => x * if x > 0.0 { 1.0 } else { 0.0 },
            4 if x > 0.0 => x + ocml::logf(1.0 + ocml::expf(-x)),
            4 => ocml::logf(1.0 + ocml::expf(x)),
            5 => x.abs(),
            6 => {
                let arg = fma(x, self.beta, self.alpha);
                if arg <= self.eps { 0.0 } else { ocml::powf(arg, self.gamma) }
            }
            7 => self.alpha.min(x.max(0.0)),
            8 => x * if x > 0.0 { 1.0 } else { self.alpha },
            9 if x > 0.0 => x,
            9 => self.alpha * (ocml::expf(x) - 1.0),
            10 => self.alpha.max(self.beta.min(x)),
            _ => x,
        }
    }

    fn bwd(&self, dy: f32, x: f32, y: f32) -> f32 {
        match self.mode {
            1 => dy * y * (1.0 - y),
            2 if self.beta.abs() <= self.eps => 0.0,
            2 => dy * self.alpha * (self.beta - ocl_div(y * y, self.beta)),
            3 => dy * if x > 0.0 { 1.0 } else { 0.0 },
            4 => {
                let e = ocml::expf(x.min(50.0));
                ocl_div(dy * e, e + 1.0)
            }
            5 => dy * if x > 0.0 { 1.0 } else { -1.0 },
            6 => {
                let arg = fma(x, self.beta, self.alpha);
                if arg <= self.eps { 0.0 } else { ocl_div(self.ds * y, arg) }
            }
            7 => dy * if x > 0.0 && x <= self.alpha { 1.0 } else { 0.0 },
            8 => dy * if x > 0.0 { 1.0 } else { self.alpha },
            9 => dy * if x > 0.0 { 1.0 } else { y + self.alpha },
            10 => dy * if x > self.alpha && x <= self.beta { 1.0 } else { 0.0 },
            _ => dy,
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The kernels' schedules

/// A problem: type, N, C, H and W of packed NCHW x.
#[derive(Clone, Copy, Debug)]
struct P {
    t: u32,
    n: usize,
    c: usize,
    h: usize,
    w: usize,
}

impl P {
    fn hw(&self) -> usize {
        self.h * self.w
    }
    fn len(&self) -> usize {
        self.n * self.c * self.hw()
    }
    fn inhw(&self) -> f32 {
        1.0 / (self.n * self.hw()) as f32
    }
    fn ch(&self, i: usize) -> usize {
        i / self.hw() % self.c
    }
}

/// What one thread's loop reads: element `At(i)`, a zero term (variant 0's tail past the tensor), or four-wide
/// reads' elements past the tensor (0 read).
#[derive(Clone, Copy)]
enum E {
    At(usize),
    Zero,
    Past,
}

/// The work-group size and variant of the spatial training (forward_per_activation_fused.cpp) or backward
/// (backward_per_activation_fused.cpp) solver.
fn variant(p: &P, backward: bool) -> (u32, usize) {
    let hw = p.hw();
    match hw {
        1025.. => (1, 1024),
        513..=1024 if backward && p.n >= 32 => (1, hw.div_ceil(64) * 64),
        513..=1024 => (3, hw.div_ceil(64) * 64),
        _ => (0, 1024),
    }
}

/// Each thread's elements of channel `ch`, in order, for variant `v` with `grp` threads; `wide` for four-wide reads.
fn schedule(p: &P, v: u32, grp: usize, wide: bool, ch: usize) -> Vec<Vec<E>> {
    let (hw, nhw) = (p.hw(), p.n * p.hw());
    let (chw, nchw) = (p.c * hw, p.len());
    let at = |l: usize| l / hw * chw + ch * hw + l % hw;
    let mut out = vec![Vec::new(); grp];
    for (lid, t) in out.iter_mut().enumerate() {
        match v {
            0 => {
                let seg = (hw * (grp / hw)).min(nhw);
                let nloop = nhw.div_ceil(seg);
                let (segihw, nloopm) = (seg / hw, nloop - 1);
                if lid >= seg {
                    continue;
                }
                let base = ch * hw + lid % hw;
                for n in 0..nloopm {
                    t.push(E::At((n * segihw + lid / hw) * chw + base));
                }
                let i = (nloopm * segihw + lid / hw) * chw + base;
                t.push(if i < nchw { E::At(i) } else { E::Zero });
            }
            1 if wide => {
                let grprd = grp * 4;
                let less4 = nhw - nhw % grprd;
                let four = |t: &mut Vec<E>, i: usize| {
                    for j in i..i + 4 {
                        t.push(if j < nchw { E::At(j) } else { E::Past });
                    }
                };
                for k in (lid * 4..less4).step_by(grprd) {
                    four(t, at(k));
                }
                if nhw % grprd != 0 && at(lid * 4 + less4) < nchw {
                    four(t, at(lid * 4 + less4));
                }
            }
            1 => {
                let less = nhw - nhw % grp;
                for k in (lid..less).step_by(grp) {
                    t.push(E::At(at(k)));
                }
                if lid < nhw % grp {
                    t.push(E::At(at(lid + less)));
                }
            }
            _ => {
                if lid < hw {
                    t.extend((0..p.n).map(|n| E::At(n * chw + ch * hw + lid)));
                }
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------------------------
// References

struct Fwd {
    y: Vec<u32>,
    smean: Vec<f32>,
    sinv: Vec<f32>,
    rmean: Vec<f32>,
    rvar: Vec<f32>,
}

/// MIOpenBatchNormActivFwdTrain{Spatial,PerActivation} of x with running statistics `r0` updated by 0.1.
#[allow(clippy::too_many_arguments)]
fn train_ref(p: &P, spatial: bool, k: &K, x: &[f32], sc: &[f32], bi: &[f32], eps: f64, r0: &[f32], v0: &[f32]) -> Fwd {
    let hw = p.hw();
    let f = 0.1f32;
    let features = if spatial { p.c } else { p.c * hw };
    let mut r = Fwd {
        y: vec![0; p.len()],
        smean: vec![0.0; features],
        sinv: vec![0.0; features],
        rmean: r0.to_vec(),
        rvar: v0.to_vec(),
    };
    for fi in 0..features {
        let members: Vec<usize> = if spatial {
            (0..p.n).flat_map(|n| (0..hw).map(move |q| (n * p.c + fi) * hw + q)).collect()
        } else {
            (0..p.n).map(|n| n * p.c * hw + fi).collect()
        };
        let (mean, var, inv);
        if spatial {
            let (v, grp) = variant(p, false);
            let mut ms = vec![0f32; grp];
            let mut vs = vec![0f32; grp];
            for (lid, t) in schedule(p, v, grp, hw >= 4096, fi).iter().enumerate() {
                for e in t {
                    let a = if let E::At(i) = e { x[*i] } else { 0.0 };
                    ms[lid] += a;
                    vs[lid] = fma(a, a, vs[lid]);
                }
            }
            mean = gcn(&ms) * p.inhw();
            var = fma(-mean, mean, gcn(&vs) * p.inhw());
            inv = if v == 1 { rsqrt64(f64::from(var) + eps) as f32 } else { rsqrt32(var + eps as f32) };
            let nf = (p.n * hw) as f32;
            let adjust = if p.n * hw == 1 { var } else { var * (nf / (nf - 1.0)) };
            r.rvar[fi] = fma(1.0 - f, r.rvar[fi], f * adjust);
        } else {
            let (mut s, mut q) = (0f32, 0f32);
            for &i in &members {
                s += x[i];
                q = fma(x[i], x[i], q);
            }
            let nf = p.n as f32;
            mean = ocl_div(s, nf);
            var = fma(-mean, mean, ocl_div(q, nf));
            inv = rsqrt64(f64::from(var) + eps) as f32;
            let nd = f64::from(nf);
            let adjust = if p.n == 1 { var } else { (f64::from(var) * (nd / (nd - 1.0))) as f32 };
            r.rvar[fi] = fma(1.0 - f, r.rvar[fi], f * adjust);
        }
        r.rmean[fi] = fma(mean, f, fma(-f, r.rmean[fi], r.rmean[fi]));
        r.smean[fi] = mean;
        r.sinv[fi] = inv;
        for &i in &members {
            r.y[i] = store(p.t, k.fwd(fma(sc[fi], (x[i] - mean) * inv, bi[fi])));
        }
    }
    r
}

struct Bwd {
    dx: Vec<u32>,
    dscale: Vec<f32>,
    dbias: Vec<f32>,
}

/// MIOpenBatchNormActivBwdSpatial with the saved statistics.
#[allow(clippy::too_many_arguments)]
fn bwd_ref(p: &P, k: &K, x: &[f32], y: &[f32], dy: &[f32], sc: &[f32], bi: &[f32], sm: &[f32], si: &[f32]) -> Bwd {
    let mut r = Bwd { dx: vec![0; p.len()], dscale: vec![0.0; p.c], dbias: vec![0.0; p.c] };
    let (v, grp) = variant(p, true);
    let nhw = (p.n * p.hw()) as f32;
    for ch in 0..p.c {
        let (mean, inv, s, b) = (sm[ch], si[ch], sc[ch], bi[ch]);
        let term = |xv: f32, dv: f32, yv: f32| {
            let xhat = (xv - mean) * inv;
            (xhat, k.bwd(dv, fma(xhat, s, b), yv))
        };
        let mut dss = vec![0f32; grp];
        let mut dbs = vec![0f32; grp];
        for (lid, t) in schedule(p, v, grp, true, ch).iter().enumerate() {
            for e in t {
                let (xhat, d) = match *e {
                    E::At(i) => term(x[i], dy[i], y[i]),
                    E::Past => term(0.0, 0.0, 0.0),
                    E::Zero => (0.0, 0.0),
                };
                dbs[lid] += d;
                dss[lid] = fma(xhat, d, dss[lid]);
            }
        }
        let (ds, db) = (gcn(&dss), gcn(&dbs));
        r.dscale[ch] = ds;
        r.dbias[ch] = db;
        for i in (0..p.len()).filter(|&i| p.ch(i) == ch) {
            let (xhat, d) = term(x[i], dy[i], y[i]);
            let (t1, t2, t3) = (fma(nhw, d, -db), -xhat * ds, s * inv * p.inhw());
            r.dx[i] = store(p.t, t3 * (t2 + t1));
        }
    }
    r
}

/// MIOpenBatchNormActivBwdPerActivation with the saved statistics: per feature, two passes over N.
#[allow(clippy::too_many_arguments)]
fn bwd_pa_ref(p: &P, k: &K, x: &[f32], y: &[f32], dy: &[f32], sc: &[f32], bi: &[f32], sm: &[f32], si: &[f32]) -> Bwd {
    let chw = p.c * p.hw();
    let mut r = Bwd { dx: vec![0; p.len()], dscale: vec![0.0; chw], dbias: vec![0.0; chw] };
    let nf = p.n as f32;
    for f in 0..chw {
        let (mean, inv, s, b) = (sm[f], si[f], sc[f], bi[f]);
        let term = |i: usize| {
            let xhat = (x[i] - mean) * inv;
            (xhat, k.bwd(dy[i], fma(xhat, s, b), y[i]))
        };
        let (mut ds, mut db, mut dxhat, mut dxhathat) = (0f32, 0f32, 0f32, 0f32);
        for n in 0..p.n {
            let (xhat, d) = term(n * chw + f);
            db += d;
            ds = fma(xhat, d, ds);
            let t1 = s * d;
            dxhat += t1;
            dxhathat = fma(t1, xhat, dxhathat);
        }
        for n in 0..p.n {
            let i = n * chw + f;
            let (xhat, d) = term(i);
            let t1 = fma(xhat, dxhathat, dxhat);
            r.dx[i] = store(p.t, ocl_div(inv, nf) * fma(nf, d * s, -t1));
        }
        r.dscale[f] = ds;
        r.dbias[f] = db;
    }
    r
}

// ---------------------------------------------------------------------------------------------------------------
// Plans

fn x_desc(p: &P) -> miopenTensorDescriptor_t {
    tensor(p.t, &[p.n, p.c, p.h, p.w])
}

fn param_desc(p: &P, spatial: bool) -> miopenTensorDescriptor_t {
    if spatial { f32_tensor(&[1, p.c, 1, 1]) } else { f32_tensor(&[1, p.c, p.h, p.w]) }
}

fn mode(spatial: bool) -> u32 {
    if spatial { miopenBNSpatial } else { miopenBNPerActivation }
}

/// A plan of batch normalization (`bn` makes its operator) and activation `a` (forward or backward), compiled:
/// the plan and the two operators, or the compile status.
fn plan(
    h: miopenHandle_t,
    xd: miopenTensorDescriptor_t,
    a: u32,
    backward: bool,
    bn: &dyn Fn(miopenFusionPlanDescriptor_t, &mut miopenFusionOpDescriptor_t) -> u32,
) -> Result<(miopenFusionPlanDescriptor_t, miopenFusionOpDescriptor_t, miopenFusionOpDescriptor_t), u32> {
    let (mut pl, mut b, mut ac) = (null_mut(), null_mut(), null_mut());
    ok(unsafe { miopenCreateFusionPlan(&mut pl, 0, xd) });
    ok(bn(pl, &mut b));
    if backward {
        ok(unsafe { miopenCreateOpActivationBackward(pl, &mut ac, a) });
    } else {
        ok(unsafe { miopenCreateOpActivationForward(pl, &mut ac, a) });
    }
    match unsafe { miopenCompileFusionPlan(h, pl) } {
        0 => Ok((pl, b, ac)),
        s => {
            ok(unsafe { miopenDestroyFusionPlan(pl) });
            Err(s)
        }
    }
}

/// Training then inference with activation `a` on `p`, against the references.
fn forward_case(h: miopenHandle_t, p: P, spatial: bool, a: Act) {
    let ctx = format!("{p:?} spatial {spatial} {a:?}");
    let k = K::of(&a, p.t);
    let features = if spatial { p.c } else { p.c * p.hw() };
    let (xb, x) = values(p.t, p.len(), 31, 3.0, 0.5);
    let (sc, bi) = (data(features, 32).iter().map(|v| v + 1.5).collect::<Vec<_>>(), data(features, 33));
    let (r0, v0) = (data(features, 34), data(features, 35).iter().map(|v| v.abs() + 0.5).collect::<Vec<_>>());
    let eps = 1e-5;
    let (xd, pd) = (x_desc(&p), param_desc(&p, spatial));
    let (one, zero) = (1f32, 0f32);
    let (al, be) = ab(&one, &zero);
    let (xp, yp, scp, bip) = (upload(p.t, &xb), upload(p.t, &vec![0; p.len()]), dev(&sc), dev(&bi));
    let (rmp, rvp, smp, sip) = (dev(&r0), dev(&v0), zeros::<f32>(features), zeros::<f32>(features));
    // Training.
    let bn = |pl, b: &mut _| unsafe { miopenCreateOpBatchNormForward(pl, b, mode(spatial), true) };
    let (pl, b, ac) = plan(h, xd, a.mode, false, &bn).unwrap_or_else(|s| panic!("{ctx}: compile {s}"));
    let mut args = null_mut();
    ok(unsafe { miopenCreateOperatorArgs(&mut args) });
    ok(unsafe { miopenSetOpArgsBatchNormForward(args, b, al, be, scp, bip, smp, sip, rmp, rvp, 0.1, eps) });
    ok(unsafe { miopenSetOpArgsActivForward(args, ac, al, be, a.alpha, a.beta, a.gamma) });
    ok(unsafe { miopenExecuteFusionPlan(h, pl, xd, xp, xd, yp, args) });
    let want = train_ref(&p, spatial, &k, &x, &sc, &bi, eps, &r0, &v0);
    same(&format!("{ctx}: training y"), &download(p.t, yp, p.len()), &want.y);
    same(&format!("{ctx}: saved mean"), &peek::<u32>(smp, features), &bits(&want.smean));
    same(&format!("{ctx}: saved inv"), &peek::<u32>(sip, features), &bits(&want.sinv));
    same(&format!("{ctx}: running mean"), &peek::<u32>(rmp, features), &bits(&want.rmean));
    same(&format!("{ctx}: running var"), &peek::<u32>(rvp, features), &bits(&want.rvar));
    ok(unsafe { miopenDestroyOperatorArgs(args) });
    ok(unsafe { miopenDestroyFusionPlan(pl) });
    // Inference with the running statistics as the estimates.
    let bn = |pl, b: &mut _| unsafe { miopenCreateOpBatchNormInference(pl, b, mode(spatial), pd) };
    let (pl, b, ac) = plan(h, xd, a.mode, false, &bn).unwrap_or_else(|s| panic!("{ctx}: compile {s}"));
    ok(unsafe { miopenCreateOperatorArgs(&mut args) });
    ok(unsafe { miopenSetOpArgsBatchNormInference(args, b, al, be, scp, bip, rmp, rvp, eps) });
    ok(unsafe { miopenSetOpArgsActivForward(args, ac, al, be, a.alpha, a.beta, a.gamma) });
    ok(unsafe { miopenExecuteFusionPlan(h, pl, xd, xp, xd, yp, args) });
    let want: Vec<u32> = (0..p.len())
        .map(|i| {
            let f = if spatial { p.ch(i) } else { i % features };
            let inv = rsqrt64(f64::from(want.rvar[f]) + eps) as f32;
            store(p.t, k.fwd(fma(sc[f], (x[i] - want.rmean[f]) * inv, bi[f])))
        })
        .collect();
    same(&format!("{ctx}: inference y"), &download(p.t, yp, p.len()), &want);
    ok(unsafe { miopenDestroyOperatorArgs(args) });
    ok(unsafe { miopenDestroyFusionPlan(pl) });
    for q in [xp, yp, scp, bip, rmp, rvp, smp, sip] {
        free(q);
    }
    ok(unsafe { miopenDestroyTensorDescriptor(xd) });
    ok(unsafe { miopenDestroyTensorDescriptor(pd) });
}

/// Backward with activation `a` on `p` (y, the activation's output, arbitrary data), against the reference.
fn backward_case(h: miopenHandle_t, p: P, spatial: bool, a: Act) {
    let ctx = format!("{p:?} spatial {spatial} {a:?}");
    let k = K::of(&a, p.t);
    let features = if spatial { p.c } else { p.c * p.hw() };
    let (xb, x) = values(p.t, p.len(), 41, 3.0, 0.5);
    let (yb, y) = values(p.t, p.len(), 42, 1.0, 0.25);
    let (dyb, dy) = values(p.t, p.len(), 43, 1.0, 0.0);
    let (sc, bi) = (data(features, 44).iter().map(|v| v + 1.5).collect::<Vec<_>>(), data(features, 45));
    let (sm, si) = (data(features, 46), data(features, 47).iter().map(|v| v.abs() + 0.5).collect::<Vec<_>>());
    let xd = x_desc(&p);
    let (one, zero) = (1f32, 0f32);
    let (al, be) = ab(&one, &zero);
    let (xp, yp, dyp, dxp) = (upload(p.t, &xb), upload(p.t, &yb), upload(p.t, &dyb), upload(p.t, &vec![0; p.len()]));
    let (scp, bip, smp, sip) = (dev(&sc), dev(&bi), dev(&sm), dev(&si));
    let (dsp, dbp) = (zeros::<f32>(features), zeros::<f32>(features));
    let bn = |pl, b: &mut _| unsafe { miopenCreateOpBatchNormBackward(pl, b, mode(spatial)) };
    let (pl, b, ac) = plan(h, xd, a.mode, true, &bn).unwrap_or_else(|s| panic!("{ctx}: compile {s}"));
    let mut args = null_mut();
    ok(unsafe { miopenCreateOperatorArgs(&mut args) });
    ok(unsafe { miopenSetOpArgsBatchNormBackward(args, b, al, be, xp, scp, bip, dsp, dbp, smp, sip) });
    ok(unsafe { miopenSetOpArgsActivBackward(args, ac, al, be, yp, null_mut(), a.alpha, a.beta, a.gamma) });
    ok(unsafe { miopenExecuteFusionPlan(h, pl, xd, dyp, xd, dxp, args) });
    let want = if spatial { bwd_ref } else { bwd_pa_ref }(&p, &k, &x, &y, &dy, &sc, &bi, &sm, &si);
    let (dx, ds, db) = (download(p.t, dxp, p.len()), peek::<u32>(dsp, features), peek::<u32>(dbp, features));
    same(&format!("{ctx}: dx"), &dx, &want.dx);
    same(&format!("{ctx}: dscale"), &ds, &bits(&want.dscale));
    same(&format!("{ctx}: dbias"), &db, &bits(&want.dbias));
    ok(unsafe { miopenDestroyOperatorArgs(args) });
    ok(unsafe { miopenDestroyFusionPlan(pl) });
    for q in [xp, yp, dyp, dxp, scp, bip, smp, sip, dsp, dbp] {
        free(q);
    }
    ok(unsafe { miopenDestroyTensorDescriptor(xd) });
}

const fn pr(t: u32, n: usize, c: usize, h: usize, w: usize) -> P {
    P { t, n, c, h, w }
}

/// The activations: every mode, with parameters half and bfloat16 cannot hold exactly.
const ACTS: [Act; 11] = [
    act(miopenActivationPASTHRU, 0.0, 0.0, 0.0),
    act(miopenActivationLOGISTIC, 0.0, 0.0, 0.0),
    act(miopenActivationTANH, 0.7, 1.3, 0.0),
    act(miopenActivationRELU, 0.0, 0.0, 0.0),
    act(miopenActivationSOFTRELU, 0.0, 0.0, 0.0),
    act(miopenActivationABS, 0.0, 0.0, 0.0),
    act(miopenActivationPOWER, 1.1, 0.3, 1.7),
    act(miopenActivationCLIPPEDRELU, 0.7, 0.0, 0.0),
    act(miopenActivationLEAKYRELU, 0.3, 0.0, 0.0),
    act(miopenActivationELU, 0.9, 0.0, 0.0),
    act(miopenActivationCLAMP, -0.3, 0.9, 0.0),
];

const TYPES: [u32; 3] = [miopenFloat, miopenHalf, miopenBFloat16];

#[test]
fn forward_spatial_variants() {
    let Some(h) = handle() else { return };
    for t in TYPES {
        // Variant 0 (one and several rounds), 3, 1 one element at a time, 1 four-wide (a plane of 4097 read across
        // its end).
        for p in
            [pr(t, 3, 2, 7, 9), pr(t, 40, 2, 10, 10), pr(t, 5, 3, 20, 30), pr(t, 3, 2, 30, 50), pr(t, 2, 2, 17, 241)]
        {
            for a in ACTS {
                forward_case(h, p, true, a);
            }
        }
    }
    ok(unsafe { miopenDestroy(h) });
}

#[test]
fn forward_per_activation() {
    let Some(h) = handle() else { return };
    for t in TYPES {
        for p in [pr(t, 5, 3, 4, 5), pr(t, 1, 2, 3, 3), pr(t, 7, 2, 30, 20)] {
            for a in ACTS {
                forward_case(h, p, false, a);
            }
        }
    }
    ok(unsafe { miopenDestroy(h) });
}

#[test]
fn backward_spatial_variants() {
    let Some(h) = handle() else { return };
    for t in TYPES {
        // Variant 0 (one and several rounds), 3, 1 with a thread per position (N of 32), 1 with 1024 threads (a
        // plane of 4097 read across its end).
        for p in [
            pr(t, 3, 2, 7, 9),
            pr(t, 40, 2, 10, 10),
            pr(t, 5, 3, 20, 30),
            pr(t, 32, 2, 20, 30),
            pr(t, 3, 2, 30, 50),
            pr(t, 2, 2, 17, 241),
        ] {
            for a in ACTS {
                backward_case(h, p, true, a);
            }
        }
    }
    ok(unsafe { miopenDestroy(h) });
}

/// Backward per activation (MIOpen 7.2.4's kernel does not build; zlocm runs it as its source intends): planes of up
/// to 64 positions (work-groups of 64) and more (256, several work-groups along the plane), N of 1 too.
#[test]
fn backward_per_activation() {
    let Some(h) = handle() else { return };
    for t in TYPES {
        for p in [pr(t, 5, 3, 4, 5), pr(t, 1, 2, 3, 3), pr(t, 7, 2, 30, 20)] {
            for a in ACTS {
                backward_case(h, p, false, a);
            }
        }
    }
    ok(unsafe { miopenDestroy(h) });
}

/// Double data fails to compile in every direction and mode; float, half and bfloat16 compile.
#[test]
fn double_plans_fail_to_compile() {
    let Some(h) = handle() else { return };
    let compile = |p: P, spatial: bool, a: u32, which: u32| {
        let (xd, pd) = (x_desc(&p), param_desc(&p, spatial));
        let bn = |pl, b: &mut _| unsafe {
            match which {
                0 => miopenCreateOpBatchNormInference(pl, b, mode(spatial), pd),
                1 => miopenCreateOpBatchNormForward(pl, b, mode(spatial), true),
                _ => miopenCreateOpBatchNormBackward(pl, b, mode(spatial)),
            }
        };
        let r = plan(h, xd, a, which == 2, &bn).map(|(pl, _, _)| ok(unsafe { miopenDestroyFusionPlan(pl) }));
        ok(unsafe { miopenDestroyTensorDescriptor(xd) });
        ok(unsafe { miopenDestroyTensorDescriptor(pd) });
        r
    };
    let p = pr(miopenDouble, 2, 3, 4, 5);
    for which in 0..3 {
        for spatial in [true, false] {
            for a in [miopenActivationRELU, miopenActivationCLAMP] {
                let r = compile(p, spatial, a, which);
                assert_eq!(r, Err(UNKNOWN), "double, op {which}, spatial {spatial}, mode {a}");
                for t in TYPES {
                    assert_eq!(compile(P { t, ..p }, spatial, a, which), Ok(()), "type {t}, op {which}, mode {a}");
                }
            }
        }
    }
    ok(unsafe { miopenDestroy(h) });
}
