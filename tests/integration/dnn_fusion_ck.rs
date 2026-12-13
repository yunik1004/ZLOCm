//! zlocm-dnn (`fusion`, `conv::ck::run_fused`, `ck_select::fused_sums`): MIOpen 7.2.4's composable-kernel fusion
//! solvers on gfx950 running the instance each selects (its factory's first supporting the problem) with its output
//! operation, bit for bit against a CPU port of what that instance computes (`common/ck_port.rs`: its blockwise
//! order) and close to the reference convolution: `ConvCKIgemmGrpFwdActivFused` (convolution + RELU, CLIPPEDRELU
//! or CLAMP as CK's `Clamp`, bfloat16's on the float sum) and `ConvCKIgemmGrpFwdBiasActivFused` (with a bias, CK's
//! `AddClamp`, half's in half) through fusion plans in float, half and bfloat16, NCHW (no workspace: MIOpen's
//! needs one for its transposes) and
//! NHWC, 2 and 3 spatial dimensions; `ConvCKIgemmFwdBiasResAddActivFused` (`ScaleAddScaleAddRelu`, z and the bias
//! float for int8) through `miopenConvolutionBiasActivationForward` in NHWC and NDHWC. The Winograd fusion solver
//! is turned off so that the CK ones take the plans. Fails without a CUDA device.

#[path = "common/ck_port.rs"]
mod ck_port;
#[path = "common/conv_ref.rs"]
mod conv_ref;
#[path = "common/conv_solve.rs"]
mod conv_solve;
#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dnn.rs"]
mod dnn;
#[path = "common/num.rs"]
mod num;

use ck_port::*;
use conv_ref::*;
use conv_solve::*;
use dnn::*;
use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_dnn::*;

const RELU: u32 = miopenActivationMode_t::miopenActivationRELU;
const CLIPPED: u32 = miopenActivationMode_t::miopenActivationCLIPPEDRELU;
const CLAMP: u32 = miopenActivationMode_t::miopenActivationCLAMP;

/// A handle, the Winograd fusion solver turned off before the binary's first MIOpen call.
fn fusion_handle() -> Option<miopenHandle_t> {
    static ENV: std::sync::Once = std::sync::Once::new();
    ENV.call_once(|| {
        // SAFETY: every test of the binary waits here until the variable is set, before any reads it.
        unsafe { std::env::set_var("MIOPEN_DEBUG_AMD_WINOGRAD_RXS_F2X3_G1", "0") };
    });
    handle()
}

/// An activation: mode, alpha, beta.
#[derive(Clone, Copy)]
struct Act(u32, f64, f64);

/// CK's operation on an output element: clamped to [lo, hi] (`Clamp`), the bias added first (`AddClamp`), or
/// RELU of `a1 · result + a2 · z + bias` (`ScaleAddScaleAddRelu`).
#[derive(Clone, Copy)]
enum Op {
    Clamp(f32, f32),
    BiasClamp(f32, f32),
    ScaleAddRelu(f32, f32),
}

/// `GetOutElementOp`'s bounds: RELU up to the data type's `NumericLimits::Max` (bfloat16's an unsigned short's).
fn bounds(t: T, a: Act) -> (f32, f32) {
    match a.0 {
        RELU => (
            0.0,
            match t {
                T::F16 => 65504.0,
                T::BF16 => 65535.0,
                _ => f32::MAX,
            },
        ),
        CLIPPED => (0.0, a.1 as f32),
        _ => (a.1 as f32, a.2 as f32),
    }
}

fn clamp(v: f32, lo: f32, hi: f32) -> f32 {
    if v > lo { if v < hi { v } else { hi } } else { lo }
}

/// The operation on the float sum `acc` (int8: the sum's low byte) with z and the bias: on the C-shuffle value (the
/// sum in the data type) but for bfloat16's clamp (`DoElementwiseBeforeCShuffle`); half's `AddClamp` adds in half
/// and compares with the bounds in half; `c · a1 + a2 · z + bias` with its first product fused.
fn fused(t: T, op: Op, acc: f32, z: f32, bias: f32) -> f32 {
    let x = t.round(acc);
    match op {
        Op::Clamp(lo, hi) => t.round(clamp(if t == T::BF16 { acc } else { x }, lo, hi)),
        Op::BiasClamp(lo, hi) if t == T::F16 => {
            clamp(half_of(f64::from(x) + f64::from(bias)), t.round(lo), t.round(hi))
        }
        Op::BiasClamp(lo, hi) => t.round(clamp(x + bias, lo, hi)),
        Op::ScaleAddRelu(a1, a2) => {
            let r = x.mul_add(a1, a2 * z) + bias;
            let r = if r > 0.0 { r } else { 0.0 };
            if t == T::I8 { cvt_i8(r) } else { t.round(r) }
        }
    }
}

/// The reference: the activation of `a1 · conv + a2 · z + bias`.
fn reference(a: Act, v: f32) -> f32 {
    match a.0 {
        RELU => v.max(0.0),
        CLIPPED => v.clamp(0.0, a.1 as f32),
        _ => v.clamp(a.1 as f32, a.2 as f32),
    }
}

fn activ_desc(a: Act) -> miopenActivationDescriptor_t {
    let mut d = null_mut();
    ok(unsafe { miopenCreateActivationDescriptor(&mut d) });
    ok(unsafe { miopenSetActivationDescriptor(d, a.0, a.1, a.2, 0.0) });
    d
}

/// A fused problem: shape, data type, NHWC (else NCHW), solver (183 activation, 182 bias and activation, 152 the
/// residual add), activation.
struct Case {
    s: Shape,
    t: T,
    nhwc: bool,
    id: u64,
    act: Act,
}

/// Runs the case and compares the result with the CPU port's bits for the instance the solver selects, and with the
/// reference; returns the instance's type string.
fn check(h: miopenHandle_t, k: &Case) -> &'static str {
    let (s, t) = (&k.s, k.t);
    let g = G::of(s);
    let (xl, wl, yl) = (s.xl(), s.wl(), s.yl());
    let int8 = t == T::I8;
    let rnd = |n: usize, seed: u32| {
        let v = num::values_f32(n, seed);
        v.into_iter().map(|x| if int8 { x.round() } else { t.round(x) }).collect::<Vec<_>>()
    };
    let (x, w) = (rnd(numel(&xl), 3), rnd(numel(&wl), 5));
    // z and the bias: float for int8 (the residual-add instances' D types).
    let dt = if int8 { T::F32 } else { t };
    let z: Vec<f32> = num::values_f32(numel(&yl), 7).into_iter().map(|v| dt.round(v)).collect();
    let bias: Vec<f32> = num::values_f32(s.k, 9).into_iter().map(|v| dt.round(0.5 * v)).collect();
    let st = |l: &[usize]| {
        if k.nhwc { nhwc_strides(l) } else { (0..l.len()).map(|d| l[d + 1..].iter().product()).collect() }
    };
    let (xs, wst, ys) = (st(&xl), st(&wl), st(&yl));
    let (xd, wd, yd) = (strided(t.miopen(), &xl, &xs), strided(t.miopen(), &wl, &wst), strided(t.miopen(), &yl, &ys));
    let mut bl = vec![1; yl.len()];
    bl[1] = s.k;
    let bd = strided(t.miopen(), &bl, &(0..bl.len()).map(|d| bl[d + 1..].iter().product()).collect::<Vec<_>>());
    let c = conv_desc(s);
    let sums = zlocm_dnn::ck_select::fused_sums(xd, wd, yd, c, k.id)
        .unwrap_or_else(|| panic!("solver {} {t:?}: no instance", k.id));
    let up = |v: &[f32], l: &[usize], strides: &[usize]| t.upload(&relayout(v, l, strides, true));
    let (xp, wp, yp) = (up(&x, &xl, &xs), up(&w, &wl, &wst), t.upload(&vec![0.0; numel(&yl)]));
    let (zp, bp) = (dt.upload(&relayout(&z, &yl, &ys, true)), dt.upload(&bias));
    let ws_size = 1 << 20;
    let wsp = zeros::<u8>(ws_size);
    let (lo, hi) = bounds(t, k.act);
    let (one, zero) = (1f32, 0f32);
    let (a1, a2) = (2f32, 0.5f32);
    let (op, scale) = match k.id {
        152 => {
            ok(unsafe {
                miopenConvolutionBiasActivationForward(
                    h,
                    (&a1 as *const f32).cast(),
                    xd,
                    xp,
                    wd,
                    wp,
                    c,
                    0,
                    wsp,
                    ws_size,
                    (&a2 as *const f32).cast(),
                    yd,
                    zp,
                    bd,
                    bp,
                    activ_desc(k.act),
                    yd,
                    yp,
                )
            });
            (Op::ScaleAddRelu(a1, a2), (a1, a2))
        }
        id => {
            let mut plan = null_mut();
            ok(unsafe { miopenCreateFusionPlan(&mut plan, miopenFusionDirection_t::miopenVerticalFusion, xd) });
            let (mut co, mut bo, mut ao) = (null_mut(), null_mut(), null_mut());
            ok(unsafe { miopenCreateOpConvForward(plan, &mut co, c, wd) });
            if id == 182 {
                ok(unsafe { miopenCreateOpBiasForward(plan, &mut bo, bd) });
            }
            ok(unsafe { miopenCreateOpActivationForward(plan, &mut ao, k.act.0) });
            ok(unsafe { miopenCompileFusionPlan(h, plan) });
            let mut args = null_mut();
            ok(unsafe { miopenCreateOperatorArgs(&mut args) });
            let (pa, pz) = (&one as *const f32 as *const c_void, &zero as *const f32 as *const c_void);
            ok(unsafe { miopenSetOpArgsConvForward(args, co, pa, pz, wp) });
            if id == 182 {
                ok(unsafe { miopenSetOpArgsBiasForward(args, bo, pa, pz, bp) });
            }
            ok(unsafe { miopenSetOpArgsActivForward(args, ao, pa, pz, k.act.1, k.act.2, 0.0) });
            if k.nhwc {
                ok(unsafe { miopenExecuteFusionPlan_v2(h, plan, xd, xp, yd, yp, args, wsp, ws_size) });
            } else {
                ok(unsafe { miopenExecuteFusionPlan(h, plan, xd, xp, yd, yp, args) });
            }
            ok(unsafe { miopenDestroyOperatorArgs(args) });
            ok(unsafe { miopenDestroyFusionPlan(plan) });
            let op = if id == 182 { Op::BiasClamp(lo, hi) } else { Op::Clamp(lo, hi) };
            (op, (1.0, 0.0))
        }
    };
    let e = Epi { case: 0, alpha: 1.0, beta: 0.0, early: false };
    let acc = cpu_fwd(&g, if int8 { T::I8 } else { T::F32 }, &sums, e, &x, &w, &vec![0.0; numel(&yl)]);
    let osp = g.osp();
    let bias_of = |i: usize| if k.id == 183 { 0.0 } else { bias[(i / osp) % s.k] };
    let want: Vec<f32> = (0..acc.len()).map(|i| fused(t, op, acc[i], z[i], bias_of(i))).collect();
    let got = relayout(&t.download(yp, want.len()), &yl, &ys, false);
    if let Some(bad) = (0..got.len()).find(|&i| got[i].to_bits() != want[i].to_bits()) {
        panic!(
            "solver {} {t:?} {:?}: GPU and the CPU port differ at {bad}: {} against {}",
            k.id, sums.id, got[bad], want[bad]
        );
    }
    let conv = ref_fwd(s, &x, &w);
    let reference: Vec<f32> = (0..conv.len())
        .map(|i| {
            let zt = if k.id == 152 { scale.1 * z[i] } else { 0.0 };
            reference(k.act, scale.0 * conv[i] + zt + bias_of(i))
        })
        .collect();
    // int8: the conversion truncates (by less than 1).
    let tol = match t {
        T::F32 => 1e-4,
        T::I8 => 0.999,
        _ => 3e-2,
    };
    close(&got, &reference, tol);
    for p in [xp, wp, yp, zp, bp, wsp] {
        free(p);
    }
    sums.id.unwrap()
}

/// Convolution + activation and convolution + bias + activation (183, 182): RELU, CLIPPEDRELU and CLAMP in float,
/// half and bfloat16, NHWC and NCHW, 2 and 3 spatial dimensions, grouped.
#[test]
fn grouped_clamp() {
    let Some(h) = fusion_handle() else { return };
    let acts = [Act(RELU, 0.0, 0.0), Act(CLIPPED, 0.25, 0.0), Act(CLAMP, -0.2, 0.3)];
    let shapes = [
        shape(2, 8, 16, 1, &[7, 6], &[3, 3], 1, 1, 1),
        shape(1, 8, 8, 2, &[5, 6], &[1, 1], 0, 1, 1),
        shape(1, 8, 8, 1, &[3, 4, 5], &[2, 2, 3], 1, 1, 1),
    ];
    for (i, s) in shapes.iter().enumerate() {
        for t in [T::F32, T::F16, T::BF16] {
            for id in [183, 182] {
                let act = acts[(i + id as usize) % 3];
                check(h, &Case { s: s.clone(), t, nhwc: true, id, act });
                check(h, &Case { s: s.clone(), t, nhwc: false, id, act });
            }
        }
    }
    ok(unsafe { miopenDestroy(h) });
}

/// Convolution, z, bias and RELU through `miopenConvolutionBiasActivationForward` (152) in every type, NHWC 2D
/// (as depth 1) and NDHWC.
#[test]
fn residual_add() {
    let Some(h) = fusion_handle() else { return };
    let relu = Act(RELU, 0.0, 0.0);
    for s in [shape(2, 8, 16, 1, &[6, 5], &[3, 3], 1, 1, 1), shape(1, 8, 8, 1, &[3, 4, 5], &[2, 2, 3], 1, 1, 1)] {
        for t in [T::F32, T::F16, T::BF16, T::I8] {
            check(h, &Case { s: s.clone(), t, nhwc: true, id: 152, act: relu });
        }
    }
    ok(unsafe { miopenDestroy(h) });
}
