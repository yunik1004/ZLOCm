//! zlocm-dnn (`fusion`): fusion plans against a CPU reference: convolution + bias + ReLU (the convolution's beta
//! never read), convolution + CLAMP (NCHW, no workspace), convolution + leaky ReLU, batch normalization
//! inference + activation, training + activation (statistics included), backward + activation backward;
//! `miopenConvolutionBiasActivationForward` in NHWC (and its refusals: an activation other than ReLU, NCHW); the
//! chains no MIOpen 7.2.4 fusion solver takes on gfx950 (`miopenStatusUnsupportedOp`, an empty plan
//! `miopenStatusUnknownError`); operator queries, algorithms, workspace; fused find 2.0 problems (a solution per
//! applicable fusion solver, none for an unfusable chain), single activation and batch normalization problems refused
//! (`miopenStatusNotImplemented`), softmax. Returns early, passing, without a CUDA device or cuDNN.

#[path = "common/conv_ref.rs"]
mod conv_ref;
#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dnn.rs"]
mod dnn;
#[path = "common/num.rs"]
mod num;

use conv_ref::*;
use dnn::*;
use miopenTensorArgumentId_t::*;
use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_dnn::*;

const RELU: u32 = miopenActivationMode_t::miopenActivationRELU;
const NOT_IMPLEMENTED: u32 = miopenStatus_t::miopenStatusNotImplemented;
const UNSUPPORTED: u32 = miopenStatus_t::miopenStatusUnsupportedOp;

fn conv_desc(s: &Shape) -> miopenConvolutionDescriptor_t {
    let mut c = null_mut();
    ok(unsafe { miopenCreateConvolutionDescriptor(&mut c) });
    let i = |v: &[usize]| v.iter().map(|&x| x as i32).collect::<Vec<_>>();
    let (p, st, d) = (i(&s.pad), i(&s.stride), i(&s.dil));
    ok(unsafe { miopenInitConvolutionNdDescriptor(c, p.len() as i32, p.as_ptr(), st.as_ptr(), d.as_ptr(), 0) });
    c
}

fn activ(mode: u32, a: f64, b: f64, g: f64) -> miopenActivationDescriptor_t {
    let mut d = null_mut();
    ok(unsafe { miopenCreateActivationDescriptor(&mut d) });
    ok(unsafe { miopenSetActivationDescriptor(d, mode, a, b, g) });
    d
}

fn shape() -> Shape {
    Shape {
        n: 2,
        c: 3,
        k: 4,
        g: 1,
        input: vec![6, 5],
        kernel: vec![3, 3],
        pad: vec![1, 1],
        stride: vec![1, 1],
        dil: vec![1, 1],
    }
}

/// Channel of flat index `i` of an N, C, spatial... tensor with `sp` spatial elements and `c` channels.
fn ch(i: usize, c: usize, sp: usize) -> usize {
    (i / sp) % c
}

fn relu(v: f32) -> f32 {
    v.max(0.0)
}

/// An allocator whose memory holds 0x3f bytes (about 0.75 as float), not zeros.
unsafe extern "C" fn dirty_alloc(_: *mut c_void, bytes: usize) -> *mut c_void {
    let p = zeros::<u8>(bytes);
    let d = zlocm_cuda::driver().unwrap();
    assert_eq!(unsafe { (d.cuMemsetD8_v2)(p as u64, 0x3f, bytes.max(1)) }, 0);
    p
}

unsafe extern "C" fn dirty_free(_: *mut c_void, p: *mut c_void) {
    let d = zlocm_cuda::driver().unwrap();
    assert_eq!(unsafe { (d.cuCtxSynchronize)() }, 0);
    free(p);
}

#[test]
fn conv_bias_activation_plan() {
    let Some(h) = handle() else { return };
    let s = shape();
    let (xl, wl, yl) = (s.xl(), s.wl(), s.yl());
    let (x, w, b) = (data(numel(&xl), 1), data(numel(&wl), 2), data(s.k, 3));
    let (xd, wd, yd, bd) = (f32_tensor(&xl), f32_tensor(&wl), f32_tensor(&yl), f32_tensor(&[1, s.k, 1, 1]));
    let c = conv_desc(&s);
    let (xp, wp, bp, yp) = (dev(&x), dev(&w), dev(&b), zeros::<f32>(numel(&yl)));
    let mut plan = null_mut();
    ok(unsafe { miopenCreateFusionPlan(&mut plan, miopenFusionDirection_t::miopenVerticalFusion, xd) });
    let (mut co, mut bo, mut ao) = (null_mut(), null_mut(), null_mut());
    ok(unsafe { miopenCreateOpConvForward(plan, &mut co, c, wd) });
    ok(unsafe { miopenCreateOpBiasForward(plan, &mut bo, bd) });
    ok(unsafe { miopenCreateOpActivationForward(plan, &mut ao, RELU) });
    let mut got = null_mut();
    ok(unsafe { miopenFusionPlanGetOp(plan, 1, &mut got) });
    assert_eq!(got, bo);
    assert_eq!(unsafe { miopenFusionPlanGetOp(plan, 3, &mut got) }, 3);
    let mut algos = [0u32; 4];
    let mut n = 0;
    ok(unsafe { miopenFusionPlanConvolutionGetAlgo(plan, 4, &mut n, algos.as_mut_ptr()) });
    assert_eq!(&algos[..n as usize], &[1, 3]);
    let mut ws = 7;
    ok(unsafe { miopenFusionPlanGetWorkSpaceSize(h, plan, &mut ws, 0) });
    let mut args = null_mut();
    ok(unsafe { miopenCreateOperatorArgs(&mut args) });
    let (one, zero) = (1f32, 0f32);
    let (a, z) = ab(&one, &zero);
    ok(unsafe { miopenSetOpArgsConvForward(args, co, a, z, wp) });
    ok(unsafe { miopenSetOpArgsBiasForward(args, bo, a, z, bp) });
    ok(unsafe { miopenSetOpArgsActivForward(args, ao, a, z, 0.0, 0.0, 0.0) });
    // Arguments of another kind of operator.
    assert_eq!(unsafe { miopenSetOpArgsBiasForward(args, co, a, z, bp) }, 3);
    // Not compiled yet.
    assert_eq!(unsafe { miopenExecuteFusionPlan(h, plan, xd, xp, yd, yp, args) }, 3);
    ok(unsafe { miopenCompileFusionPlan(h, plan) });
    // The output descriptor must be the plan's.
    assert_eq!(unsafe { miopenExecuteFusionPlan(h, plan, xd, xp, xd, yp, args) }, 3);
    let wsp = zeros::<u8>(ws.max(1));
    ok(unsafe { miopenExecuteFusionPlan_v2(h, plan, xd, xp, yd, yp, args, wsp, ws) });
    let sp = yl[2] * yl[3];
    let want: Vec<f32> = ref_fwd(&s, &x, &w).iter().enumerate().map(|(i, v)| relu(v + b[ch(i, s.k, sp)])).collect();
    close(&peek::<f32>(yp, want.len()), &want, 1e-4);
    // The convolution's beta does not blend the scratch it writes for the bias (memory of an allocator that gives
    // it dirty).
    let (a1, b1) = ab(&one, &one);
    ok(unsafe { miopenSetOpArgsConvForward(args, co, a1, b1, wp) });
    ok(unsafe { miopenSetAllocator(h, Some(dirty_alloc), Some(dirty_free), null_mut()) });
    ok(unsafe { miopenExecuteFusionPlan_v2(h, plan, xd, xp, yd, yp, args, wsp, ws) });
    close(&peek::<f32>(yp, want.len()), &want, 1e-4);
    ok(unsafe { miopenSetAllocator(h, None, None, null_mut()) });
    ok(unsafe { miopenSetOpArgsConvForward(args, co, a, z, wp) });
    // The workspace size does not depend on the algorithm.
    let mut ws3 = 7;
    ok(unsafe { miopenFusionPlanGetWorkSpaceSize(h, plan, &mut ws3, 3) });
    assert_eq!(ws3, ws);
    // The one-call form refuses an activation other than ReLU, and NCHW (only the NHWC residual-add solver takes
    // its plan of convolution, z, bias and activation).
    let leaky = activ(miopenActivationMode_t::miopenActivationLEAKYRELU, 0.1, 0.0, 0.0);
    let relu_d = activ(RELU, 0.0, 0.0, 0.0);
    let (a1, a2) = (2f32, 0.5f32);
    let cba = |act, xd, wd, zd, yd, zp, yp| unsafe {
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
            ws,
            (&a2 as *const f32).cast(),
            zd,
            zp,
            bd,
            bp,
            act,
            yd,
            yp,
        )
    };
    assert_eq!(cba(leaky, xd, wd, yd, yd, yp, yp), NOT_IMPLEMENTED);
    assert_eq!(cba(relu_d, xd, wd, yd, yd, yp, yp), UNSUPPORTED);
    // NHWC: y = relu(2 conv(x, w) + 0.5 z + b), with x, w, z and y in NHWC memory.
    let nhwc = |l: &[usize]| strided(miopenDataType_t::miopenFloat, l, &[l[1] * l[2] * l[3], 1, l[3] * l[1], l[1]]);
    let to_nhwc = |v: &[f32], l: &[usize]| {
        let mut o = vec![0f32; v.len()];
        for (i, &e) in v.iter().enumerate() {
            let (n, k, r) = (i / (l[1] * l[2] * l[3]), (i / (l[2] * l[3])) % l[1], i % (l[2] * l[3]));
            o[(n * l[2] * l[3] + r) * l[1] + k] = e;
        }
        o
    };
    let (xn, wn, yn) = (nhwc(&xl), nhwc(&wl), nhwc(&yl));
    let zv = data(numel(&yl), 4);
    let (xnp, wnp, znp, ynp) =
        (dev(&to_nhwc(&x, &xl)), dev(&to_nhwc(&w, &wl)), dev(&to_nhwc(&zv, &yl)), zeros::<f32>(zv.len()));
    let cba_nhwc = unsafe {
        miopenConvolutionBiasActivationForward(
            h,
            (&a1 as *const f32).cast(),
            xn,
            xnp,
            wn,
            wnp,
            c,
            0,
            wsp,
            ws,
            (&a2 as *const f32).cast(),
            yn,
            znp,
            bd,
            bp,
            relu_d,
            yn,
            ynp,
        )
    };
    ok(cba_nhwc);
    let want: Vec<f32> =
        ref_fwd(&s, &x, &w).iter().enumerate().map(|(i, v)| relu(2.0 * v + 0.5 * zv[i] + b[ch(i, s.k, sp)])).collect();
    close(&peek::<f32>(ynp, want.len()), &to_nhwc(&want, &yl), 1e-4);
    for p in [xp, wp, bp, yp, wsp, xnp, wnp, znp, ynp] {
        free(p);
    }
    ok(unsafe { miopenDestroyOperatorArgs(args) });
    ok(unsafe { miopenDestroyFusionPlan(plan) });
    ok(unsafe { miopenDestroy(h) });
}

/// Compiles a plan of convolution (shape `s`, NCHW float, dilation `dil`) and the operators `more` adds.
fn compile_conv_plan(
    h: miopenHandle_t,
    s: &Shape,
    more: &dyn Fn(miopenFusionPlanDescriptor_t) -> Vec<miopenFusionOpDescriptor_t>,
) -> (u32, miopenFusionPlanDescriptor_t, miopenFusionOpDescriptor_t, Vec<miopenFusionOpDescriptor_t>) {
    let (xd, wd) = (f32_tensor(&s.xl()), f32_tensor(&s.wl()));
    let mut plan = null_mut();
    ok(unsafe { miopenCreateFusionPlan(&mut plan, miopenFusionDirection_t::miopenHorizontalFusion, xd) });
    let mut co = null_mut();
    ok(unsafe { miopenCreateOpConvForward(plan, &mut co, conv_desc(s), wd) });
    let ops = more(plan);
    (unsafe { miopenCompileFusionPlan(h, plan) }, plan, co, ops)
}

fn add_activ(plan: miopenFusionPlanDescriptor_t, mode: u32) -> miopenFusionOpDescriptor_t {
    let mut o = null_mut();
    ok(unsafe { miopenCreateOpActivationForward(plan, &mut o, mode) });
    o
}

#[test]
fn conv_chains() {
    let Some(h) = handle() else { return };
    let s = shape();
    let (xl, wl, yl) = (s.xl(), s.wl(), s.yl());
    let (x, w) = (data(numel(&xl), 31), data(numel(&wl), 32));
    let (xd, yd) = (f32_tensor(&xl), f32_tensor(&yl));
    let (xp, wp, yp) = (dev(&x), dev(&w), zeros::<f32>(numel(&yl)));
    let conv_out = ref_fwd(&s, &x, &w);
    let (one, zero) = (1f32, 0f32);
    let (a, z) = ab(&one, &zero);
    // Convolution + CLAMP (CK grouped) and + leaky ReLU (Winograd), in a plan created horizontal.
    for (mode, pa, pb, f) in [
        (
            miopenActivationMode_t::miopenActivationCLAMP,
            -0.2,
            0.3,
            &(|v: f32| v.clamp(-0.2, 0.3)) as &dyn Fn(f32) -> f32,
        ),
        (miopenActivationMode_t::miopenActivationLEAKYRELU, 0.1, 0.0, &|v: f32| if v > 0.0 { v } else { 0.1 * v }),
    ] {
        let (st, plan, co, ops) = compile_conv_plan(h, &s, &|p| vec![add_activ(p, mode)]);
        ok(st);
        let mut args = null_mut();
        ok(unsafe { miopenCreateOperatorArgs(&mut args) });
        ok(unsafe { miopenSetOpArgsConvForward(args, co, a, z, wp) });
        ok(unsafe { miopenSetOpArgsActivForward(args, ops[0], a, z, pa, pb, 0.0) });
        // The CK solver runs NCHW without a workspace (MIOpen's requires one it cannot get here).
        ok(unsafe { miopenExecuteFusionPlan(h, plan, xd, xp, yd, yp, args) });
        let want: Vec<f32> = conv_out.iter().map(|&v| f(v)).collect();
        close(&peek::<f32>(yp, want.len()), &want, 1e-4);
        ok(unsafe { miopenDestroyOperatorArgs(args) });
        ok(unsafe { miopenDestroyFusionPlan(plan) });
    }
    // Chains no fusion solver takes on gfx950.
    let tanh = miopenActivationMode_t::miopenActivationTANH;
    let (st, plan, ..) = compile_conv_plan(h, &s, &|p| vec![add_activ(p, tanh)]);
    assert_eq!(st, UNSUPPORTED, "convolution + tanh");
    ok(unsafe { miopenDestroyFusionPlan(plan) });
    let pd = f32_tensor(&[1, s.k, 1, 1]);
    let (st, plan, ..) = compile_conv_plan(h, &s, &|p| {
        let (mut b, mut n) = (null_mut(), null_mut());
        ok(unsafe { miopenCreateOpBiasForward(p, &mut b, pd) });
        ok(unsafe { miopenCreateOpBatchNormInference(p, &mut n, miopenBatchNormMode_t::miopenBNSpatial, pd) });
        vec![b, n, add_activ(p, RELU)]
    });
    assert_eq!(st, UNSUPPORTED, "convolution + bias + batch norm + ReLU (ConvOclDirectFwdFused: not gfx950)");
    ok(unsafe { miopenDestroyFusionPlan(plan) });
    let dilated = Shape { dil: vec![2, 2], pad: vec![2, 2], ..shape() };
    let leaky = miopenActivationMode_t::miopenActivationLEAKYRELU;
    let (st, plan, ..) = compile_conv_plan(h, &dilated, &|p| vec![add_activ(p, leaky)]);
    assert_eq!(st, UNSUPPORTED, "dilated convolution + leaky ReLU");
    ok(unsafe { miopenDestroyFusionPlan(plan) });
    // Bias + ReLU, and an empty plan.
    let mut plan = null_mut();
    ok(unsafe { miopenCreateFusionPlan(&mut plan, 0, xd) });
    assert_eq!(unsafe { miopenCompileFusionPlan(h, plan) }, miopenStatus_t::miopenStatusUnknownError);
    let mut b = null_mut();
    ok(unsafe { miopenCreateOpBiasForward(plan, &mut b, f32_tensor(&[1, s.c, 1, 1])) });
    add_activ(plan, RELU);
    assert_eq!(unsafe { miopenCompileFusionPlan(h, plan) }, UNSUPPORTED);
    ok(unsafe { miopenDestroyFusionPlan(plan) });
    for p in [xp, wp, yp] {
        free(p);
    }
    ok(unsafe { miopenDestroy(h) });
}

/// Per-channel statistics of x (N, C, S): mean and biased variance.
fn stats(x: &[f32], c: usize, sp: usize) -> (Vec<f64>, Vec<f64>) {
    let per = x.len() / c;
    let mut mean = vec![0f64; c];
    let mut var = vec![0f64; c];
    for (i, &v) in x.iter().enumerate() {
        mean[ch(i, c, sp)] += v as f64 / per as f64;
    }
    for (i, &v) in x.iter().enumerate() {
        let k = ch(i, c, sp);
        var[k] += (v as f64 - mean[k]).powi(2) / per as f64;
    }
    (mean, var)
}

#[test]
fn batch_norm_plans() {
    let Some(h) = handle() else { return };
    let (n, c, hh, ww) = (2, 3, 4, 5);
    let sp = hh * ww;
    let xl = [n, c, hh, ww];
    let x = data(numel(&xl), 11);
    let (scale, bias) = (data(c, 12), data(c, 13));
    let mean: Vec<f32> = data(c, 14);
    let var: Vec<f32> = data(c, 15).iter().map(|v| v.abs() + 0.5).collect();
    let (xd, pd) = (f32_tensor(&xl), f32_tensor(&[1, c, 1, 1]));
    let (xp, sp_, bp, mp, vp) = (dev(&x), dev(&scale), dev(&bias), dev(&mean), dev(&var));
    let yp = zeros::<f32>(x.len());
    let eps = 1e-5;
    let (one, zero) = (1f32, 0f32);
    let (a, z) = ab(&one, &zero);
    // Inference + logistic.
    let mut plan = null_mut();
    ok(unsafe { miopenCreateFusionPlan(&mut plan, 0, xd) });
    let (mut bn, mut ac) = (null_mut(), null_mut());
    ok(unsafe { miopenCreateOpBatchNormInference(plan, &mut bn, miopenBatchNormMode_t::miopenBNSpatial, pd) });
    ok(unsafe { miopenCreateOpActivationForward(plan, &mut ac, miopenActivationMode_t::miopenActivationLOGISTIC) });
    ok(unsafe { miopenCompileFusionPlan(h, plan) });
    let mut args = null_mut();
    ok(unsafe { miopenCreateOperatorArgs(&mut args) });
    ok(unsafe { miopenSetOpArgsBatchNormInference(args, bn, a, z, sp_, bp, mp, vp, eps) });
    ok(unsafe { miopenSetOpArgsActivForward(args, ac, a, z, 0.0, 0.0, 0.0) });
    ok(unsafe { miopenExecuteFusionPlan(h, plan, xd, xp, xd, yp, args) });
    let want: Vec<f32> = x
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let k = ch(i, c, sp);
            let t = scale[k] as f64 * (v as f64 - mean[k] as f64) / (var[k] as f64 + eps).sqrt() + bias[k] as f64;
            (1.0 / (1.0 + (-t).exp())) as f32
        })
        .collect();
    close(&peek::<f32>(yp, x.len()), &want, 1e-5);
    ok(unsafe { miopenDestroyOperatorArgs(args) });
    ok(unsafe { miopenDestroyFusionPlan(plan) });
    // Training + ReLU, then backward + ReLU backward.
    let (rm, rv) = (dev(&vec![0f32; c]), dev(&vec![1f32; c]));
    let (sm, si) = (zeros::<f32>(c), zeros::<f32>(c));
    ok(unsafe { miopenCreateFusionPlan(&mut plan, 0, xd) });
    ok(unsafe { miopenCreateOpBatchNormForward(plan, &mut bn, miopenBatchNormMode_t::miopenBNSpatial, true) });
    ok(unsafe { miopenCreateOpActivationForward(plan, &mut ac, RELU) });
    ok(unsafe { miopenCompileFusionPlan(h, plan) });
    ok(unsafe { miopenCreateOperatorArgs(&mut args) });
    assert_eq!(
        unsafe { miopenSetOpArgsBatchNormForward(args, bn, a, z, sp_, bp, sm, si, null_mut(), rv, 0.1, eps) },
        3
    );
    ok(unsafe { miopenSetOpArgsBatchNormForward(args, bn, a, z, sp_, bp, sm, si, rm, rv, 0.1, eps) });
    ok(unsafe { miopenSetOpArgsActivForward(args, ac, a, z, 0.0, 0.0, 0.0) });
    ok(unsafe { miopenExecuteFusionPlan(h, plan, xd, xp, xd, yp, args) });
    let (bm, bv) = stats(&x, c, sp);
    let per = (n * sp) as f64;
    let norm = |i: usize, v: f32| {
        let k = ch(i, c, sp);
        scale[k] as f64 * (v as f64 - bm[k]) / (bv[k] + eps).sqrt() + bias[k] as f64
    };
    let bn_out: Vec<f64> = x.iter().enumerate().map(|(i, &v)| norm(i, v)).collect();
    let want: Vec<f32> = bn_out.iter().map(|&t| t.max(0.0) as f32).collect();
    close(&peek::<f32>(yp, x.len()), &want, 1e-4);
    close(&peek::<f32>(sm, c), &bm.iter().map(|&v| v as f32).collect::<Vec<_>>(), 1e-5);
    close(&peek::<f32>(si, c), &bv.iter().map(|&v| (1.0 / (v + eps).sqrt()) as f32).collect::<Vec<_>>(), 1e-4);
    close(&peek::<f32>(rm, c), &bm.iter().map(|&v| (0.1 * v) as f32).collect::<Vec<_>>(), 1e-5);
    let unbiased: Vec<f32> = bv.iter().map(|&v| (0.9 + 0.1 * v * per / (per - 1.0)) as f32).collect();
    close(&peek::<f32>(rv, c), &unbiased, 1e-4);
    ok(unsafe { miopenDestroyOperatorArgs(args) });
    ok(unsafe { miopenDestroyFusionPlan(plan) });
    // Backward: dy is the gradient of relu(bn(x)).
    let dy = data(x.len(), 16);
    let (dyp, dxp, dsc, dbi) = (dev(&dy), zeros::<f32>(x.len()), zeros::<f32>(c), zeros::<f32>(c));
    ok(unsafe { miopenCreateFusionPlan(&mut plan, 0, xd) });
    ok(unsafe { miopenCreateOpBatchNormBackward(plan, &mut bn, miopenBatchNormMode_t::miopenBNSpatial) });
    ok(unsafe { miopenCreateOpActivationBackward(plan, &mut ac, RELU) });
    ok(unsafe { miopenCompileFusionPlan(h, plan) });
    ok(unsafe { miopenCreateOperatorArgs(&mut args) });
    ok(unsafe { miopenSetOpArgsBatchNormBackward(args, bn, a, z, xp, sp_, bp, dsc, dbi, sm, si) });
    ok(unsafe { miopenSetOpArgsActivBackward(args, ac, a, z, yp, null_mut(), 0.0, 0.0, 0.0) });
    ok(unsafe { miopenExecuteFusionPlan(h, plan, xd, dyp, xd, dxp, args) });
    let g: Vec<f64> = dy.iter().zip(&bn_out).map(|(&d, &t)| if t > 0.0 { d as f64 } else { 0.0 }).collect();
    let mut sg = vec![0f64; c];
    let mut sgx = vec![0f64; c];
    for (i, &v) in x.iter().enumerate() {
        let k = ch(i, c, sp);
        let xh = (v as f64 - bm[k]) / (bv[k] + eps).sqrt();
        sg[k] += g[i];
        sgx[k] += g[i] * xh;
    }
    let dx: Vec<f32> = x
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let k = ch(i, c, sp);
            let inv = 1.0 / (bv[k] + eps).sqrt();
            let xh = (v as f64 - bm[k]) * inv;
            (scale[k] as f64 * inv / per * (per * g[i] - sg[k] - xh * sgx[k])) as f32
        })
        .collect();
    close(&peek::<f32>(dxp, x.len()), &dx, 1e-4);
    close(&peek::<f32>(dsc, c), &sgx.iter().map(|&v| v as f32).collect::<Vec<_>>(), 1e-4);
    close(&peek::<f32>(dbi, c), &sg.iter().map(|&v| v as f32).collect::<Vec<_>>(), 1e-4);
    ok(unsafe { miopenDestroyOperatorArgs(args) });
    ok(unsafe { miopenDestroyFusionPlan(plan) });
    for p in [xp, sp_, bp, mp, vp, yp, rm, rv, sm, si, dyp, dxp, dsc, dbi] {
        free(p);
    }
    ok(unsafe { miopenDestroy(h) });
}

fn find_one(h: miopenHandle_t, p: miopenProblem_t) -> miopenSolution_t {
    let mut s = null_mut();
    let mut n = 0;
    ok(unsafe { miopenFindSolutions(h, p, null_mut(), &mut s, &mut n, 1) });
    assert_eq!(n, 1);
    s
}

/// The id of a solution's solver.
fn solver_id(s: miopenSolution_t) -> u64 {
    let mut id = 0;
    ok(unsafe { miopenGetSolutionSolverId(s, &mut id) });
    id
}

fn run(h: miopenHandle_t, s: miopenSolution_t, args: &[(u32, *mut c_void)]) {
    let t: Vec<miopenTensorArgument_t> =
        args.iter().map(|&(id, buffer)| miopenTensorArgument_t { id, descriptor: null_mut(), buffer }).collect();
    let mut ws = 0;
    ok(unsafe { miopenGetSolutionWorkspaceSize(s, &mut ws) });
    let wsp = zeros::<u8>(ws.max(1));
    ok(unsafe { miopenRunSolution(h, s, t.len(), t.as_ptr(), wsp, ws) });
    free(wsp);
}

/// Convolution + bias + activation `act` as fused find 2.0 problems.
fn fused_conv_problem(
    c: miopenConvolutionDescriptor_t,
    xd: miopenTensorDescriptor_t,
    wd: miopenTensorDescriptor_t,
    bd: miopenTensorDescriptor_t,
    act: miopenActivationDescriptor_t,
) -> [miopenProblem_t; 3] {
    let fwd = miopenProblemDirection_t::miopenProblemDirectionForward;
    let (mut pc, mut pb, mut pa) = (null_mut(), null_mut(), null_mut());
    ok(unsafe { miopenCreateConvProblem(&mut pc, c, fwd) });
    ok(unsafe { miopenSetProblemTensorDescriptor(pc, miopenTensorConvolutionX, xd) });
    ok(unsafe { miopenSetProblemTensorDescriptor(pc, miopenTensorConvolutionW, wd) });
    ok(unsafe { miopenCreateBiasProblem(&mut pb, fwd) });
    ok(unsafe { miopenSetProblemTensorDescriptor(pb, miopenTensorBias, bd) });
    ok(unsafe { miopenCreateActivationProblem(&mut pa, act, fwd) });
    ok(unsafe { miopenFuseProblems(pc, pb) });
    ok(unsafe { miopenFuseProblems(pc, pa) });
    [pc, pb, pa]
}

#[test]
fn find_problems() {
    let Some(h) = handle() else { return };
    let s = shape();
    let (xl, wl, yl) = (s.xl(), s.wl(), s.yl());
    let (x, w, b) = (data(numel(&xl), 21), data(numel(&wl), 22), data(s.k, 23));
    let (xd, wd, bd) = (f32_tensor(&xl), f32_tensor(&wl), f32_tensor(&[1, s.k, 1, 1]));
    let c = conv_desc(&s);
    let (xp, wp, bp, yp) = (dev(&x), dev(&w), dev(&b), zeros::<f32>(numel(&yl)));
    let fwd = miopenProblemDirection_t::miopenProblemDirectionForward;
    // Convolution + bias + tanh: no fusion solver, no solution.
    let tanh = activ(miopenActivationMode_t::miopenActivationTANH, 1.0, 1.0, 0.0);
    let ps = fused_conv_problem(c, xd, wd, bd, tanh);
    let mut sols = [null_mut(); 4];
    let mut n = 9;
    ok(unsafe { miopenFindSolutions(h, ps[0], null_mut(), sols.as_mut_ptr(), &mut n, 4) });
    assert_eq!(n, 0);
    for q in ps {
        ok(unsafe { miopenDestroyProblem(q) });
    }
    // Convolution + bias + ReLU: ConvCKIgemmGrpFwdBiasActivFused (182) and ConvBinWinogradRxSf2x3g1Fused (131),
    // in MIOpen's order (projects/miopen/src/fusion.cpp, solver.cpp).
    let relu_d = activ(RELU, 0.0, 0.0, 0.0);
    let ps = fused_conv_problem(c, xd, wd, bd, relu_d);
    assert_eq!(unsafe { miopenSetProblemTensorDescriptor(ps[0], miopenTensorBias, bd) }, 3);
    ok(unsafe { miopenFindSolutions(h, ps[0], null_mut(), sols.as_mut_ptr(), &mut n, 4) });
    assert_eq!(n, 2);
    assert_eq!((solver_id(sols[0]), solver_id(sols[1])), (182, 131));
    let sol = sols[1];
    let mut size = 0;
    ok(unsafe { miopenGetSolutionSize(sol, &mut size) });
    let mut blob = vec![0i8; size];
    ok(unsafe { miopenSaveSolution(sol, blob.as_mut_ptr()) });
    let mut loaded = null_mut();
    ok(unsafe { miopenLoadSolution(&mut loaded, blob.as_ptr(), size) });
    assert_eq!(solver_id(loaded), 131);
    let sp = yl[2] * yl[3];
    let want: Vec<f32> = ref_fwd(&s, &x, &w).iter().enumerate().map(|(i, v)| relu(v + b[ch(i, s.k, sp)])).collect();
    for q in [sols[0], loaded] {
        run(
            h,
            q,
            &[
                (miopenTensorConvolutionX, xp),
                (miopenTensorConvolutionW, wp),
                (miopenTensorBias, bp),
                (miopenTensorActivationY, yp),
            ],
        );
        close(&peek::<f32>(yp, want.len()), &want, 1e-4);
    }
    for q in [sols[0], sols[1], loaded] {
        ok(unsafe { miopenDestroySolution(q) });
    }
    for q in ps {
        ok(unsafe { miopenDestroyProblem(q) });
    }
    // A single activation problem: MIOpen's Find refuses it.
    let mut pf = null_mut();
    ok(unsafe { miopenCreateActivationProblem(&mut pf, tanh, fwd) });
    ok(unsafe { miopenSetProblemTensorDescriptor(pf, miopenTensorActivationX, xd) });
    ok(unsafe { miopenSetProblemTensorDescriptor(pf, miopenTensorActivationY, xd) });
    assert_eq!(unsafe { miopenFindSolutions(h, pf, null_mut(), sols.as_mut_ptr(), &mut n, 1) }, NOT_IMPLEMENTED);
    ok(unsafe { miopenDestroyProblem(pf) });
    // Softmax forward over channels.
    let mut sd = null_mut();
    ok(unsafe { miopenCreateSoftmaxDescriptor(&mut sd) });
    ok(unsafe {
        miopenSetSoftmaxDescriptor(
            sd,
            1.0,
            0.0,
            miopenSoftmaxAlgorithm_t::MIOPEN_SOFTMAX_ACCURATE,
            miopenSoftmaxMode_t::MIOPEN_SOFTMAX_MODE_CHANNEL,
        )
    });
    let mut ps = null_mut();
    ok(unsafe { miopenCreateSoftmaxProblem(&mut ps, sd, fwd) });
    ok(unsafe { miopenSetProblemTensorDescriptor(ps, miopenTensorSoftmaxX, xd) });
    ok(unsafe { miopenSetProblemTensorDescriptor(ps, miopenTensorSoftmaxY, xd) });
    let sol = find_one(h, ps);
    assert_eq!(solver_id(sol), 157, "Softmax");
    let so = zeros::<f32>(x.len());
    run(h, sol, &[(miopenTensorSoftmaxX, xp), (miopenTensorSoftmaxY, so)]);
    let isp = xl[2] * xl[3];
    let mut want = vec![0f32; x.len()];
    for nn in 0..xl[0] {
        for i in 0..isp {
            let idx = |k: usize| (nn * xl[1] + k) * isp + i;
            let m = (0..xl[1]).map(|k| x[idx(k)]).fold(f32::MIN, f32::max);
            let sum: f32 = (0..xl[1]).map(|k| (x[idx(k)] - m).exp()).sum();
            for k in 0..xl[1] {
                want[idx(k)] = (x[idx(k)] - m).exp() / sum;
            }
        }
    }
    close(&peek::<f32>(so, x.len()), &want, 1e-5);
    ok(unsafe { miopenDestroySolution(sol) });
    ok(unsafe { miopenDestroyProblem(ps) });
    // Batch normalization inference with its epsilon as a scalar argument.
    let mut pn = null_mut();
    ok(unsafe {
        miopenCreateBatchnormProblem(
            &mut pn,
            miopenBatchNormMode_t::miopenBNSpatial,
            false,
            miopenProblemDirection_t::miopenProblemDirectionInference,
        )
    });
    let pd = f32_tensor(&[1, xl[1], 1, 1]);
    for (id, d) in [
        (miopenTensorBatchnormX, xd),
        (miopenTensorBatchnormY, xd),
        (miopenTensorBatchnormScale, pd),
        (miopenTensorBatchnormBias, pd),
        (miopenTensorBatchnormEstimatedMean, pd),
        (miopenTensorBatchnormEstimatedVariance, pd),
    ] {
        ok(unsafe { miopenSetProblemTensorDescriptor(pn, id, d) });
    }
    assert_eq!(unsafe { miopenFindSolutions(h, pn, null_mut(), sols.as_mut_ptr(), &mut n, 1) }, NOT_IMPLEMENTED);
    // Fused with a ReLU: BnFwdInferActivationFused (132).
    let mut pa = null_mut();
    ok(unsafe { miopenCreateActivationProblem(&mut pa, relu_d, fwd) });
    ok(unsafe { miopenFuseProblems(pn, pa) });
    let sol = find_one(h, pn);
    assert_eq!(solver_id(sol), 132);
    let (sc, bi, me, va) = (vec![2f32; xl[1]], vec![-0.5f32; xl[1]], vec![0.25f32; xl[1]], vec![4f32; xl[1]]);
    let (scp, bip, mep, vap) = (dev(&sc), dev(&bi), dev(&me), dev(&va));
    let mut eps = 0.0f64;
    let ny = zeros::<f32>(x.len());
    run(
        h,
        sol,
        &[
            (miopenTensorBatchnormX, xp),
            (miopenTensorActivationY, ny),
            (miopenTensorBatchnormScale, scp),
            (miopenTensorBatchnormBias, bip),
            (miopenTensorBatchnormEstimatedMean, mep),
            (miopenTensorBatchnormEstimatedVariance, vap),
            (miopenScalarBatchnormEpsilon, (&mut eps as *mut f64).cast()),
        ],
    );
    let want: Vec<f32> = x.iter().map(|v| relu(2.0 * (v - 0.25) / 2.0 - 0.5)).collect();
    close(&peek::<f32>(ny, x.len()), &want, 1e-5);
    ok(unsafe { miopenDestroySolution(sol) });
    ok(unsafe { miopenDestroyProblem(pa) });
    ok(unsafe { miopenDestroyProblem(pn) });
    for p in [xp, wp, bp, yp, so, scp, bip, mep, vap, ny] {
        free(p);
    }
    ok(unsafe { miopenDestroy(h) });
}
