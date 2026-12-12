//! zlocm-dnn (`fusion`): fusion plans against a CPU reference: convolution + bias + ReLU, batch normalization
//! inference + activation, training + activation (statistics included), backward + activation backward;
//! `miopenConvolutionBiasActivationForward` with and without z; operator queries, algorithms, workspace and
//! refusals; fused and single find 2.0 problems (convolution + bias + activation, activation, batch normalization,
//! softmax). Returns early, passing, without a CUDA device or cuDNN.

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
    // The same through the one-call form, with z (alpha2 = 0.5) and a leaky ReLU (alpha 0.1).
    let zv = data(numel(&yl), 4);
    let zp = dev(&zv);
    let leaky = activ(miopenActivationMode_t::miopenActivationLEAKYRELU, 0.1, 0.0, 0.0);
    let (a1, a2) = (2f32, 0.5f32);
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
            ws,
            (&a2 as *const f32).cast(),
            yd,
            zp,
            bd,
            bp,
            leaky,
            yd,
            yp,
        )
    });
    let want: Vec<f32> = ref_fwd(&s, &x, &w)
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let t = 2.0 * v + 0.5 * zv[i] + b[ch(i, s.k, sp)];
            if t > 0.0 { t } else { 0.1 * t }
        })
        .collect();
    close(&peek::<f32>(yp, want.len()), &want, 1e-4);
    for p in [xp, wp, bp, yp, zp, wsp] {
        free(p);
    }
    ok(unsafe { miopenDestroyOperatorArgs(args) });
    ok(unsafe { miopenDestroyFusionPlan(plan) });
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

fn run(h: miopenHandle_t, s: miopenSolution_t, args: &[(u32, *mut c_void)]) {
    let t: Vec<miopenTensorArgument_t> =
        args.iter().map(|&(id, buffer)| miopenTensorArgument_t { id, descriptor: null_mut(), buffer }).collect();
    let mut ws = 0;
    ok(unsafe { miopenGetSolutionWorkspaceSize(s, &mut ws) });
    let wsp = zeros::<u8>(ws.max(1));
    ok(unsafe { miopenRunSolution(h, s, t.len(), t.as_ptr(), wsp, ws) });
    free(wsp);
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
    // Convolution + bias + tanh (alpha 1, beta 1: tanh(x)).
    let (mut pc, mut pb, mut pa) = (null_mut(), null_mut(), null_mut());
    ok(unsafe { miopenCreateConvProblem(&mut pc, c, fwd) });
    ok(unsafe { miopenSetProblemTensorDescriptor(pc, miopenTensorConvolutionX, xd) });
    ok(unsafe { miopenSetProblemTensorDescriptor(pc, miopenTensorConvolutionW, wd) });
    ok(unsafe { miopenCreateBiasProblem(&mut pb, fwd) });
    ok(unsafe { miopenSetProblemTensorDescriptor(pb, miopenTensorBias, bd) });
    let tanh = activ(miopenActivationMode_t::miopenActivationTANH, 1.0, 1.0, 0.0);
    ok(unsafe { miopenCreateActivationProblem(&mut pa, tanh, fwd) });
    ok(unsafe { miopenFuseProblems(pc, pb) });
    ok(unsafe { miopenFuseProblems(pc, pa) });
    assert_eq!(unsafe { miopenSetProblemTensorDescriptor(pc, miopenTensorBias, bd) }, 3);
    let sol = find_one(h, pc);
    let mut size = 0;
    ok(unsafe { miopenGetSolutionSize(sol, &mut size) });
    let mut blob = vec![0i8; size];
    ok(unsafe { miopenSaveSolution(sol, blob.as_mut_ptr()) });
    let mut loaded = null_mut();
    ok(unsafe { miopenLoadSolution(&mut loaded, blob.as_ptr(), size) });
    run(
        h,
        loaded,
        &[
            (miopenTensorConvolutionX, xp),
            (miopenTensorConvolutionW, wp),
            (miopenTensorBias, bp),
            (miopenTensorActivationY, yp),
        ],
    );
    let sp = yl[2] * yl[3];
    let want: Vec<f32> = ref_fwd(&s, &x, &w).iter().enumerate().map(|(i, v)| (v + b[ch(i, s.k, sp)]).tanh()).collect();
    close(&peek::<f32>(yp, want.len()), &want, 1e-4);
    for q in [sol, loaded] {
        ok(unsafe { miopenDestroySolution(q) });
    }
    for q in [pc, pb, pa] {
        ok(unsafe { miopenDestroyProblem(q) });
    }
    // A single activation problem, forward and backward.
    let (mut pf, mut pbw) = (null_mut(), null_mut());
    ok(unsafe { miopenCreateActivationProblem(&mut pf, tanh, fwd) });
    ok(unsafe { miopenSetProblemTensorDescriptor(pf, miopenTensorActivationX, xd) });
    ok(unsafe { miopenSetProblemTensorDescriptor(pf, miopenTensorActivationY, xd) });
    let ty = zeros::<f32>(x.len());
    let sol = find_one(h, pf);
    run(h, sol, &[(miopenTensorActivationX, xp), (miopenTensorActivationY, ty)]);
    let tv: Vec<f32> = x.iter().map(|v| v.tanh()).collect();
    close(&peek::<f32>(ty, x.len()), &tv, 1e-5);
    ok(unsafe { miopenDestroySolution(sol) });
    ok(unsafe {
        miopenCreateActivationProblem(&mut pbw, tanh, miopenProblemDirection_t::miopenProblemDirectionBackward)
    });
    for id in [miopenTensorActivationX, miopenTensorActivationY, miopenTensorActivationDY, miopenTensorActivationDX] {
        ok(unsafe { miopenSetProblemTensorDescriptor(pbw, id, xd) });
    }
    let dy = data(x.len(), 24);
    let (dyp, dxp) = (dev(&dy), zeros::<f32>(x.len()));
    let sol = find_one(h, pbw);
    run(
        h,
        sol,
        &[
            (miopenTensorActivationX, xp),
            (miopenTensorActivationY, ty),
            (miopenTensorActivationDY, dyp),
            (miopenTensorActivationDX, dxp),
        ],
    );
    let want: Vec<f32> = dy.iter().zip(&tv).map(|(d, t)| d * (1.0 - t * t)).collect();
    close(&peek::<f32>(dxp, x.len()), &want, 1e-5);
    ok(unsafe { miopenDestroySolution(sol) });
    for q in [pf, pbw] {
        ok(unsafe { miopenDestroyProblem(q) });
    }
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
    let sol = find_one(h, pn);
    let (sc, bi, me, va) = (vec![2f32; xl[1]], vec![0.5f32; xl[1]], vec![0.25f32; xl[1]], vec![4f32; xl[1]]);
    let (scp, bip, mep, vap) = (dev(&sc), dev(&bi), dev(&me), dev(&va));
    let mut eps = 0.0f64;
    let ny = zeros::<f32>(x.len());
    run(
        h,
        sol,
        &[
            (miopenTensorBatchnormX, xp),
            (miopenTensorBatchnormY, ny),
            (miopenTensorBatchnormScale, scp),
            (miopenTensorBatchnormBias, bip),
            (miopenTensorBatchnormEstimatedMean, mep),
            (miopenTensorBatchnormEstimatedVariance, vap),
            (miopenScalarBatchnormEpsilon, (&mut eps as *mut f64).cast()),
        ],
    );
    let want: Vec<f32> = x.iter().map(|v| 2.0 * (v - 0.25) / 2.0 + 0.5).collect();
    close(&peek::<f32>(ny, x.len()), &want, 1e-5);
    ok(unsafe { miopenDestroySolution(sol) });
    ok(unsafe { miopenDestroyProblem(pn) });
    for p in [xp, wp, bp, yp, ty, dyp, dxp, so, scp, bip, mep, vap, ny] {
        free(p);
    }
    ok(unsafe { miopenDestroy(h) });
}
