//! zlocm-dnn (`ops_nn`): MIOpen's batch normalization, pooling and LRN through the library's C
//! functions, against CPU references. Returns early, passing, without a CUDA device or cuDNN.

#![allow(non_upper_case_globals)]

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dnn.rs"]
mod dnn;
#[path = "common/num.rs"]
mod num;
#[path = "common/ocml.rs"]
mod ocml;

use dnn::*;
use miopenDataType_t::*;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use zlocm_dnn::*;

/// Row-major strides of `lens`.
fn packed_strides(lens: &[usize]) -> Vec<usize> {
    let mut s = vec![1; lens.len()];
    for i in (0..lens.len() - 1).rev() {
        s[i] = s[i + 1] * lens[i + 1];
    }
    s
}

/// The offset of the row-major index `i` over `lens` with `strides`.
fn offset(mut i: usize, lens: &[usize], strides: &[usize]) -> usize {
    let mut off = 0;
    for d in (0..lens.len()).rev() {
        off += (i % lens[d]) * strides[d];
        i /= lens[d];
    }
    off
}

/// Device data of type `t` holding the logical values `v` placed by `strides`, and the values as stored.
fn upload_as(t: u32, v: &[f32], lens: &[usize], strides: &[usize]) -> (*mut c_void, Vec<f32>) {
    let space = (0..lens.len()).map(|d| (lens[d] - 1) * strides[d]).sum::<usize>() + 1;
    let stored: Vec<f32> = v
        .iter()
        .map(|&x| match t {
            miopenHalf => num::from_f16(num::half(x)),
            miopenBFloat16 => num::from_bf16(num::bf16(x)),
            _ => x,
        })
        .collect();
    let p = match t {
        miopenDouble => {
            let mut b = vec![0f64; space];
            for (i, &x) in stored.iter().enumerate() {
                b[offset(i, lens, strides)] = x as f64;
            }
            dev(&b)
        }
        miopenFloat => {
            let mut b = vec![0f32; space];
            for (i, &x) in stored.iter().enumerate() {
                b[offset(i, lens, strides)] = x;
            }
            dev(&b)
        }
        _ => {
            let mut b = vec![0u16; space];
            for (i, &x) in stored.iter().enumerate() {
                b[offset(i, lens, strides)] = if t == miopenHalf { num::half(x) } else { num::bf16(x) };
            }
            dev(&b)
        }
    };
    (p, stored)
}

/// The logical values of a device tensor of type `t`.
fn download_as(t: u32, p: *mut c_void, lens: &[usize], strides: &[usize]) -> Vec<f32> {
    let n: usize = lens.iter().product();
    let space = (0..lens.len()).map(|d| (lens[d] - 1) * strides[d]).sum::<usize>() + 1;
    let raw: Vec<f32> = match t {
        miopenFloat => peek::<f32>(p, space),
        miopenDouble => peek::<f64>(p, space).into_iter().map(|v| v as f32).collect(),
        miopenHalf => peek::<u16>(p, space).into_iter().map(num::from_f16).collect(),
        _ => peek::<u16>(p, space).into_iter().map(num::from_bf16).collect(),
    };
    (0..n).map(|i| raw[offset(i, lens, strides)]).collect()
}

fn desc(t: u32, lens: &[usize], strides: &[usize]) -> miopenTensorDescriptor_t {
    strided(t, lens, strides)
}

// ---------------------------------------------------------------------------------------------------------------
// Batch normalization

/// The feature of logical element `i` and the features' count.
fn feature(i: usize, lens: &[usize], spatial: bool) -> usize {
    let s: usize = lens[2..].iter().product();
    let c = (i / s) % lens[1];
    if spatial { c } else { c * s + i % s }
}

struct BnRef {
    y: Vec<f32>,
    mean: Vec<f64>,
    var: Vec<f64>,
}

fn bn_ref(x: &[f32], lens: &[usize], spatial: bool, scale: &[f32], bias: &[f32], eps: f64) -> BnRef {
    let f = scale.len();
    let (mut sum, mut cnt) = (vec![0.0; f], vec![0usize; f]);
    for (i, &v) in x.iter().enumerate() {
        let k = feature(i, lens, spatial);
        sum[k] += v as f64;
        cnt[k] += 1;
    }
    let mean: Vec<f64> = sum.iter().zip(&cnt).map(|(s, &c)| s / c as f64).collect();
    let mut var = vec![0.0; f];
    for (i, &v) in x.iter().enumerate() {
        let k = feature(i, lens, spatial);
        var[k] += (v as f64 - mean[k]).powi(2) / cnt[k] as f64;
    }
    let y = x
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let k = feature(i, lens, spatial);
            (scale[k] as f64 * (v as f64 - mean[k]) / (var[k] + eps).sqrt() + bias[k] as f64) as f32
        })
        .collect();
    BnRef { y, mean, var }
}

/// dx, dscale, dbias of batch normalization.
fn bn_bwd_ref(
    x: &[f32],
    dy: &[f32],
    lens: &[usize],
    spatial: bool,
    scale: &[f32],
    eps: f64,
) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
    let r = bn_ref(x, lens, spatial, scale, scale, eps);
    let f = scale.len();
    let m = x.len() / f;
    let (mut sdy, mut sdyx) = (vec![0.0f64; f], vec![0.0f64; f]);
    let xhat = |i: usize, k: usize| (x[i] as f64 - r.mean[k]) / (r.var[k] + eps).sqrt();
    for (i, &g) in dy.iter().enumerate() {
        let k = feature(i, lens, spatial);
        sdy[k] += g as f64;
        sdyx[k] += g as f64 * xhat(i, k);
    }
    let dx = (0..x.len())
        .map(|i| {
            let k = feature(i, lens, spatial);
            let inv = 1.0 / (r.var[k] + eps).sqrt();
            (scale[k] as f64 * inv / m as f64 * (m as f64 * dy[i] as f64 - sdy[k] - xhat(i, k) * sdyx[k])) as f32
        })
        .collect();
    (dx, sdyx.iter().map(|&v| v as f32).collect(), sdy.iter().map(|&v| v as f32).collect())
}

fn f64s(v: &[f64]) -> Vec<f32> {
    v.iter().map(|&x| x as f32).collect()
}

/// Training, inference and backward of one configuration against the references.
fn bn_case(h: miopenHandle_t, t: u32, lens: &[usize], strides: &[usize], mode: u32, tol: f32) {
    let spatial = mode == miopenBatchNormMode_t::miopenBNSpatial;
    let n: usize = lens.iter().product();
    let x: Vec<f32> = data(n, 20).iter().map(|v| v * 3.0 + 0.5).collect();
    let xd = desc(t, lens, strides);
    let mut pd = null_mut();
    ok(unsafe { miopenCreateTensorDescriptor(&mut pd) });
    ok(unsafe { miopenDeriveBNTensorDescriptor(pd, xd, mode) });
    let (mut pt, mut nb) = (99, 0);
    ok(unsafe { miopenGetTensorDescriptorSize(pd, &mut nb) });
    let (mut plens, mut pstr) = (vec![0i32; nb as usize], vec![0i32; nb as usize]);
    ok(unsafe { miopenGetTensorDescriptor(pd, &mut pt, plens.as_mut_ptr(), pstr.as_mut_ptr()) });
    assert_eq!(pt, miopenFloat);
    let f: usize = plens.iter().map(|&l| l as usize).product();
    let want_f = if spatial { lens[1] } else { lens[1..].iter().product() };
    assert_eq!(f, want_f);
    let scale: Vec<f32> = data(f, 21).iter().map(|v| v + 1.5).collect();
    let bias = data(f, 22);
    let (xp, xs) = upload_as(t, &x, lens, strides);
    let yp = upload_as(t, &vec![0.0; n], lens, strides).0;
    let (sp, bp) = (dev(&scale), dev(&bias));
    let (rm, rv) = (dev(&vec![0.1f32; f]), dev(&vec![0.9f32; f]));
    let (sm, si) = (zeros::<f32>(f), zeros::<f32>(f));
    let eps = 1e-5;
    let (one, zero) = (1.0f32, 0.0f32);
    let (al, be) = (&one as *const f32 as *mut c_void, &zero as *const f32 as *mut c_void);
    ok(unsafe {
        miopenBatchNormalizationForwardTraining(h, mode, al, be, xd, xp, xd, yp, pd, sp, bp, 0.3, rm, rv, eps, sm, si)
    });
    let r = bn_ref(&xs, lens, spatial, &scale, &bias, eps);
    close(&download_as(t, yp, lens, strides), &r.y, tol);
    let m = (n / f) as f64;
    let want_rm: Vec<f32> = r.mean.iter().map(|&v| (0.7 * 0.1 + 0.3 * v) as f32).collect();
    let want_rv: Vec<f32> = r.var.iter().map(|&v| (0.7 * 0.9 + 0.3 * v * m / (m - 1.0)) as f32).collect();
    close(&peek::<f32>(rm, f), &want_rm, 1e-4);
    close(&peek::<f32>(rv, f), &want_rv, 1e-3);
    close(&peek::<f32>(sm, f), &f64s(&r.mean), 1e-4);
    let inv: Vec<f64> = r.var.iter().map(|v| 1.0 / (v + eps).sqrt()).collect();
    close(&peek::<f32>(si, f), &f64s(&inv), 1e-3);
    // Inference with the running statistics.
    let (em, ev) = (peek::<f32>(rm, f), peek::<f32>(rv, f));
    ok(unsafe { miopenBatchNormalizationForwardInference(h, mode, al, be, xd, xp, xd, yp, pd, sp, bp, rm, rv, eps) });
    let want: Vec<f32> = xs
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let k = feature(i, lens, spatial);
            (scale[k] as f64 * (v as f64 - em[k] as f64) / (ev[k] as f64 + eps).sqrt() + bias[k] as f64) as f32
        })
        .collect();
    close(&download_as(t, yp, lens, strides), &want, tol);
    // Backward with the saved statistics.
    let dy: Vec<f32> = data(n, 23);
    let (dyp, dys) = upload_as(t, &dy, lens, strides);
    let dxp = upload_as(t, &vec![0.0; n], lens, strides).0;
    let (ds, db) = (zeros::<f32>(f), zeros::<f32>(f));
    let (a, b) = ab(&one, &zero);
    ok(unsafe {
        miopenBatchNormalizationBackward(h, mode, a, b, a, b, xd, xp, xd, dyp, xd, dxp, pd, sp, ds, db, eps, sm, si)
    });
    let (wdx, wds, wdb) = bn_bwd_ref(&xs, &dys, lens, spatial, &scale, eps);
    close(&download_as(t, dxp, lens, strides), &wdx, tol * 4.0);
    close(&peek::<f32>(ds, f), &wds, 2e-3);
    close(&peek::<f32>(db, f), &wdb, 2e-3);
    for p in [xp, yp, sp, bp, rm, rv, sm, si, dyp, dxp, ds, db] {
        free(p);
    }
}

#[test]
fn batch_norm() {
    use miopenBatchNormMode_t::*;
    let Some(h) = handle() else { return };
    let l4 = [4usize, 3, 5, 6];
    let nchw = packed_strides(&l4);
    let nhwc = [90, 1, 18, 3];
    for mode in [miopenBNSpatial, miopenBNPerActivation] {
        bn_case(h, miopenFloat, &l4, &nchw, mode, 1e-4);
        bn_case(h, miopenHalf, &l4, &nchw, mode, 1e-2);
    }
    // MIOpen's per-activation kernels address memory as packed NCHW whatever the strides: NHWC is spatial here.
    bn_case(h, miopenFloat, &l4, &nhwc, miopenBNSpatial, 1e-4);
    bn_case(h, miopenBFloat16, &l4, &nhwc, miopenBNSpatial, 3e-2);
    bn_case(h, miopenBFloat16, &l4, &nchw, miopenBNPerActivation, 3e-2);
    let l5 = [2usize, 3, 2, 3, 4];
    bn_case(h, miopenFloat, &l5, &packed_strides(&l5), miopenBNSpatial, 1e-4);
    bn_case(h, miopenHalf, &l5, &packed_strides(&l5), miopenBNPerActivation, 1e-2);
    bn_refusals(h);
}

/// MIOpen 7.2.4's refusals (`projects/miopen/src/ocl/batchnormocl.cpp`, `solver/batchnorm/*.cpp`): no solver for
/// double data, 3 dimensions (but per-activation training) or an activation outside PASTHRU, RELU, CLIPPEDRELU and
/// CLAMP (`miopenStatusNotImplemented`); scaling factors other than 1 and 0 (training: `miopenStatusUnknownError`,
/// else `miopenStatusBadParm`); an unpacked x in training (`miopenStatusBadParm`).
fn bn_refusals(h: miopenHandle_t) {
    use miopenBatchNormMode_t::*;
    use miopenStatus_t::*;
    let l4 = [2usize, 3, 4, 5];
    let n: usize = l4.iter().product();
    let (xp, yp) = (zeros::<f64>(2 * n), zeros::<f64>(2 * n));
    let (sp, bp, mp, vp) = (dev(&[1f32; 60]), dev(&[0f32; 60]), dev(&[0f32; 60]), dev(&[1f32; 60]));
    let (one, zero, two) = (1.0f32, 0.0f32, 2.0f32);
    let (al, be, al2) =
        (&one as *const f32 as *mut c_void, &zero as *const f32 as *mut c_void, &two as *const f32 as *mut c_void);
    let derive = |xd, mode| {
        let mut pd = null_mut();
        ok(unsafe { miopenCreateTensorDescriptor(&mut pd) });
        ok(unsafe { miopenDeriveBNTensorDescriptor(pd, xd, mode) });
        pd
    };
    let train = |xd, mode, al, act| {
        let pd = derive(xd, mode);
        unsafe {
            miopenBatchNormForwardTrainingActivation(
                h,
                mode,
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
                0.1,
                null_mut(),
                null_mut(),
                1e-5,
                null_mut(),
                null_mut(),
                act,
            )
        }
    };
    let infer = |xd, mode, al| {
        let pd = derive(xd, mode);
        unsafe { miopenBatchNormalizationForwardInference(h, mode, al, be, xd, xp, xd, yp, pd, sp, bp, mp, vp, 1e-5) }
    };
    let d64 = desc(miopenDouble, &l4, &packed_strides(&l4));
    assert_eq!(train(d64, miopenBNSpatial, al, null_mut()), miopenStatusNotImplemented);
    assert_eq!(infer(d64, miopenBNPerActivation, al), miopenStatusNotImplemented);
    let l3 = [4usize, 3, 5];
    let f3 = desc(miopenFloat, &l3, &packed_strides(&l3));
    assert_eq!(train(f3, miopenBNSpatial, al, null_mut()), miopenStatusNotImplemented);
    ok(train(f3, miopenBNPerActivation, al, null_mut()));
    assert_eq!(infer(f3, miopenBNSpatial, al), miopenStatusNotImplemented);
    let f4 = f32_tensor(&l4);
    let mut elu = null_mut();
    ok(unsafe { miopenCreateActivationDescriptor(&mut elu) });
    ok(unsafe { miopenSetActivationDescriptor(elu, miopenActivationMode_t::miopenActivationELU, 1.0, 0.0, 0.0) });
    assert_eq!(train(f4, miopenBNSpatial, al, elu), miopenStatusNotImplemented);
    // Per-activation training applies no activation, so any is accepted.
    ok(train(f4, miopenBNPerActivation, al, elu));
    assert_eq!(train(f4, miopenBNSpatial, al2, null_mut()), miopenStatusUnknownError);
    assert_eq!(infer(f4, miopenBNSpatial, al2), miopenStatusBadParm);
    let padded = desc(miopenFloat, &l4, &[160, 40, 10, 2]);
    assert_eq!(train(padded, miopenBNSpatial, al, null_mut()), miopenStatusBadParm);
    for p in [xp, yp, sp, bp, mp, vp] {
        free(p);
    }
}

#[test]
fn batch_norm_with_activation() {
    use miopenBatchNormMode_t::*;
    let Some(h) = handle() else { return };
    let lens = [4usize, 3, 5, 6];
    let n: usize = lens.iter().product();
    let x: Vec<f32> = data(n, 30).iter().map(|v| v * 2.0).collect();
    let xd = f32_tensor(&lens);
    let pd = f32_tensor(&[1, 3, 1, 1]);
    let scale: Vec<f32> = data(3, 31).iter().map(|v| v + 1.5).collect();
    let bias = data(3, 32);
    let (xp, yp, sp, bp) = (dev(&x), zeros::<f32>(n), dev(&scale), dev(&bias));
    let (rm, rv, sm, si) = (zeros::<f32>(3), dev(&[1.0f32; 3]), zeros::<f32>(3), zeros::<f32>(3));
    let eps = 1e-5;
    let (one, zero) = (1.0f32, 0.0f32);
    let (al, be) = (&one as *const f32 as *mut c_void, &zero as *const f32 as *mut c_void);
    let r = bn_ref(&x, &lens, true, &scale, &bias, eps);
    // Clipped ReLU (alpha 0.5) after training normalization.
    let mut act = null_mut();
    ok(unsafe { miopenCreateActivationDescriptor(&mut act) });
    ok(unsafe {
        miopenSetActivationDescriptor(act, miopenActivationMode_t::miopenActivationCLIPPEDRELU, 0.5, 0.0, 0.0)
    });
    let clipped = |z: f32| z.clamp(0.0, 0.5);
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
            0.1,
            rm,
            rv,
            eps,
            sm,
            si,
            act,
        )
    });
    close(&peek::<f32>(yp, n), &r.y.iter().map(|&z| clipped(z)).collect::<Vec<_>>(), 1e-4);
    // Inference with the batch statistics as estimates (variance biased) and CLAMP to [-0.2, 0.4].
    let (mp, vp) = (dev(&f64s(&r.mean)), dev(&f64s(&r.var)));
    let mut leaky = null_mut();
    ok(unsafe { miopenCreateActivationDescriptor(&mut leaky) });
    ok(unsafe { miopenSetActivationDescriptor(leaky, miopenActivationMode_t::miopenActivationCLAMP, -0.2, 0.4, 0.0) });
    ok(unsafe {
        miopenBatchNormForwardInferenceActivation(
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
            mp,
            vp,
            eps,
            leaky,
        )
    });
    close(&peek::<f32>(yp, n), &r.y.iter().map(|&z| z.clamp(-0.2, 0.4)).collect::<Vec<_>>(), 1e-4);
    // V2 forms without activation agree with the plain ones.
    ok(unsafe {
        miopenBatchNormalizationForwardInference_V2(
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
            mp,
            vp,
            eps,
        )
    });
    close(&peek::<f32>(yp, n), &r.y, 1e-4);
    ok(unsafe {
        miopenBatchNormalizationForwardTraining_V2(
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
            0.1,
            null_mut(),
            null_mut(),
            eps,
            null_mut(),
            null_mut(),
        )
    });
    close(&peek::<f32>(yp, n), &r.y, 1e-4);
    // Backward through the clipped ReLU: dz = dy where 0 < z <= 0.5, else 0, then batch normalization's backward of
    // dz; with the saved statistics and without.
    let dy = data(n, 33);
    let dz: Vec<f32> = r.y.iter().zip(&dy).map(|(&z, &g)| if z > 0.0 && z <= 0.5 { g } else { 0.0 }).collect();
    let (wdx, wds, wdb) = bn_bwd_ref(&x, &dz, &lens, true, &scale, eps);
    let (a, b) = ab(&one, &zero);
    for saved in [true, false] {
        let (dyp, dxp, ds, db) = (dev(&dy), zeros::<f32>(n), zeros::<f32>(3), zeros::<f32>(3));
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
        close(&host::<f32>(dxp, n), &wdx, 1e-3);
        close(&host::<f32>(ds, 3), &wds, 1e-3);
        close(&host::<f32>(db, 3), &wdb, 1e-3);
        // The V2 backward without activation, with data gradient blending (dx = 1 * dx' + 0 * dx).
        let (dxp, ds, db) = (zeros::<f32>(n), zeros::<f32>(3), zeros::<f32>(3));
        let dzp = dev(&dz);
        ok(unsafe {
            miopenBatchNormalizationBackward_V2(
                h,
                miopenBNSpatial,
                a,
                b,
                a,
                b,
                xd,
                xp,
                xd,
                dzp,
                xd,
                dxp,
                pd,
                pd,
                pd,
                pd,
                sp,
                ds,
                db,
                eps,
                m,
                i,
            )
        });
        close(&host::<f32>(dxp, n), &wdx, 1e-3);
        free(ds);
        free(db);
        free(dzp);
        free(dyp);
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Pooling

fn pool_desc_2d(mode: u32, k: [i32; 2], p: [i32; 2], s: [i32; 2]) -> miopenPoolingDescriptor_t {
    let mut d = null_mut();
    ok(unsafe { miopenCreatePoolingDescriptor(&mut d) });
    ok(unsafe { miopenSet2dPoolingDescriptor(d, mode, k[0], k[1], p[0], p[1], s[0], s[1]) });
    d
}

/// Pooling of N, C, spatial... data (`k`, `p`, `s` per spatial dimension): the output, and for max pooling the
/// window offset and image offset of each maximum.
/// The bits of `v`.
fn bits(v: &[f32]) -> Vec<u32> {
    v.iter().map(|x| x.to_bits()).collect()
}

fn pool_ref(
    x: &[f32],
    lens: &[usize],
    mode: u32,
    k: &[usize],
    p: &[usize],
    s: &[usize],
) -> (Vec<f32>, Vec<usize>, Vec<usize>) {
    let nd = k.len();
    let sp = &lens[2..];
    let out: Vec<usize> = (0..nd).map(|d| ((sp[d] + 2 * p[d] - k[d]) / s[d] + 1).max(1)).collect();
    let (mut y, mut mask, mut image) = (vec![], vec![], vec![]);
    let osz: usize = out.iter().product();
    let isz: usize = sp.iter().product();
    for nc in 0..lens[0] * lens[1] {
        for o in 0..osz {
            let mut oi = vec![0; nd];
            let mut r = o;
            for d in (0..nd).rev() {
                oi[d] = r % out[d];
                r /= out[d];
            }
            let (mut best, mut bm, mut bi, mut sum, mut cnt) = (f32::MIN, 0, 0, 0.0f32, 0usize);
            let ksz: usize = k.iter().product();
            for w in 0..ksz {
                let mut wi = vec![0; nd];
                let mut r = w;
                for d in (0..nd).rev() {
                    wi[d] = r % k[d];
                    r /= k[d];
                }
                let pos: Vec<i64> = (0..nd).map(|d| (oi[d] * s[d] + wi[d]) as i64 - p[d] as i64).collect();
                if (0..nd).any(|d| pos[d] < 0 || pos[d] >= sp[d] as i64) {
                    continue;
                }
                let mut flat = 0;
                for d in 0..nd {
                    flat = flat * sp[d] + pos[d] as usize;
                }
                let v = x[nc * isz + flat];
                if v > best {
                    (best, bm, bi) = (v, w, flat);
                }
                sum += v;
                cnt += 1;
            }
            // The window's reciprocal as the kernel takes it: approxRcp's v_rcp_f32 excluding padding, `1 / k`
            // including it.
            y.push(match mode {
                0 => best,
                1 => sum * ocml::v_rcp_f32(cnt.max(1) as f32),
                _ => sum * (1.0 / ksz as f32),
            });
            mask.push(bm);
            image.push(bi);
        }
    }
    (y, mask, image)
}

#[test]
fn pooling_2d() {
    use miopenPoolingMode_t::*;
    let Some(h) = handle() else { return };
    let lens = [2usize, 3, 7, 6];
    let n: usize = lens.iter().product();
    let x = data(n, 40);
    let xd = f32_tensor(&lens);
    let xp = dev(&x);
    let (one, zero) = (1.0f32, 0.0f32);
    let (al, be) = ab(&one, &zero);
    for mode in [miopenPoolingMax, miopenPoolingAverage, miopenPoolingAverageInclusive] {
        let d = pool_desc_2d(mode, [3, 2], [1, 1], [2, 2]);
        let (mut m, mut kh, mut kw, mut ph, mut pw, mut sh, mut sw) = (9, 0, 0, 0, 0, 0, 0);
        ok(unsafe { miopenGet2dPoolingDescriptor(d, &mut m, &mut kh, &mut kw, &mut ph, &mut pw, &mut sh, &mut sw) });
        assert_eq!((m, kh, kw, ph, pw, sh, sw), (mode, 3, 2, 1, 1, 2, 2));
        let (mut on, mut oc, mut oh, mut ow) = (0, 0, 0, 0);
        ok(unsafe { miopenGetPoolingForwardOutputDim(d, xd, &mut on, &mut oc, &mut oh, &mut ow) });
        assert_eq!((on, oc, oh, ow), (2, 3, 4, 4));
        let mut dims = [0i32; 4];
        ok(unsafe { miopenGetPoolingNdForwardOutputDim(d, xd, 4, dims.as_mut_ptr()) });
        assert_eq!(dims, [2, 3, 4, 4]);
        let olens = [2usize, 3, 4, 4];
        let m_out: usize = olens.iter().product();
        let yd = f32_tensor(&olens);
        let (mut it, mut im) = (9, 9);
        ok(unsafe { miopenGetPoolingIndexType(d, &mut it) });
        ok(unsafe { miopenGetPoolingWorkSpaceIndexMode(d, &mut im) });
        assert_eq!((it, im), (miopenIndexType_t::miopenIndexUint8, 0));
        let (mut ws1, mut ws2) = (0, 0);
        ok(unsafe { miopenPoolingGetWorkSpaceSize(yd, &mut ws1) });
        ok(unsafe { miopenPoolingGetWorkSpaceSizeV2(d, yd, &mut ws2) });
        assert_eq!(ws1, m_out);
        assert_eq!(ws2, if mode == miopenPoolingMax { m_out } else { 0 });
        let (yp, ws) = (zeros::<f32>(m_out), zeros::<u8>(m_out));
        ok(unsafe { miopenPoolingForward(h, d, al, xd, xp, be, yd, yp, true, ws, ws2) });
        let (want, mask, _) = pool_ref(&x, &lens, mode, &[3, 2], &[1, 1], &[2, 2]);
        assert_eq!(bits(&peek::<f32>(yp, m_out)), bits(&want));
        if mode == miopenPoolingMax {
            let got: Vec<usize> = peek::<u8>(ws, m_out).into_iter().map(usize::from).collect();
            assert_eq!(got, mask);
        }
        // Backward: max sends dy to the saved index; average spreads it over the window, each input summing its
        // outputs' gradients times their windows' reciprocals in the outputs' order, fused (MIOpenPoolingBwd.cpp).
        let dy = data(m_out, 41);
        let (dyp, dxp) = (dev(&dy), zeros::<f32>(n));
        ok(unsafe { miopenPoolingBackward(h, d, al, yd, yp, yd, dyp, xd, xp, be, xd, dxp, ws) });
        let mut want = vec![0.0f32; n];
        for (o, &g) in dy.iter().enumerate() {
            let nc = o / 16;
            let (oh, ow) = ((o % 16) / 4, o % 4);
            let cells: Vec<(usize, usize)> = (0..3)
                .flat_map(|kh| (0..2).map(move |kw| (kh, kw)))
                .filter_map(|(kh, kw)| {
                    let (hh, ww) = ((oh * 2 + kh) as i64 - 1, (ow * 2 + kw) as i64 - 1);
                    ((0..7).contains(&hh) && (0..6).contains(&ww)).then_some((hh as usize, ww as usize))
                })
                .collect();
            let cnt = cells.len();
            match mode {
                miopenPoolingMax => {
                    let w = mask[o];
                    let (hh, ww) = (oh * 2 + w / 2 - 1, ow * 2 + w % 2 - 1);
                    want[nc * 42 + hh * 6 + ww] += g;
                }
                _ => {
                    let inv = if mode == miopenPoolingAverage { ocml::v_rcp_f32(cnt as f32) } else { 1.0 / 6.0 };
                    for (hh, ww) in cells {
                        let a = &mut want[nc * 42 + hh * 6 + ww];
                        *a = g.mul_add(inv, *a);
                    }
                }
            }
        }
        assert_eq!(bits(&host::<f32>(dxp, n)), bits(&want));
        for p in [yp, ws, dyp] {
            free(p);
        }
        ok(unsafe { miopenDestroyPoolingDescriptor(d) });
    }
    // Max pooling into a y with gaps (rows of 5) and from a dy of other strides (planes of 20): the workspace holds
    // y.elements() indices in the order of y's lengths (MIOpen 7.2.4 stores them at y's offsets, past its end, and
    // reads them at dy's), so the result is the packed one.
    let d = pool_desc_2d(miopenPoolingMax, [3, 2], [1, 1], [2, 2]);
    let olens = [2usize, 3, 4, 4];
    let m_out: usize = olens.iter().product();
    let (ys, dys) = ([60usize, 20, 5, 1], [60usize, 20, 4, 1]);
    let (yd, dyd) = (desc(miopenFloat, &olens, &ys), desc(miopenFloat, &olens, &dys));
    let (yp, _) = upload_as(miopenFloat, &vec![0.0; m_out], &olens, &ys);
    let ws = zeros::<u8>(m_out);
    ok(unsafe { miopenPoolingForward(h, d, al, xd, xp, be, yd, yp, true, ws, m_out) });
    let (want, mask, _) = pool_ref(&x, &lens, miopenPoolingMax, &[3, 2], &[1, 1], &[2, 2]);
    assert_eq!(bits(&download_as(miopenFloat, yp, &olens, &ys)), bits(&want));
    let got: Vec<usize> = peek::<u8>(ws, m_out).into_iter().map(usize::from).collect();
    assert_eq!(got, mask);
    let dy = data(m_out, 42);
    let (dyp, _) = upload_as(miopenFloat, &dy, &olens, &dys);
    let dxp = zeros::<f32>(n);
    ok(unsafe { miopenPoolingBackward(h, d, al, yd, yp, dyd, dyp, xd, xp, be, xd, dxp, ws) });
    let mut want = vec![0.0f32; n];
    for (o, &g) in dy.iter().enumerate() {
        let (nc, oh, ow, w) = (o / 16, (o % 16) / 4, o % 4, mask[o]);
        want[nc * 42 + (oh * 2 + w / 2 - 1) * 6 + (ow * 2 + w % 2 - 1)] += g;
    }
    assert_eq!(bits(&host::<f32>(dxp, n)), bits(&want));
    for p in [yp, ws, dyp] {
        free(p);
    }
    ok(unsafe { miopenDestroyPoolingDescriptor(d) });
    free(xp);
}

#[test]
fn pooling_3d_max_image_indices() {
    let Some(h) = handle() else { return };
    let lens = [2usize, 2, 6, 7, 8];
    let n: usize = lens.iter().product();
    let x = data(n, 42);
    let (xd, xp) = (f32_tensor(&lens), dev(&x));
    let mut d = null_mut();
    ok(unsafe { miopenCreatePoolingDescriptor(&mut d) });
    let (k, p, s) = ([2i32, 3, 2], [0i32, 1, 1], [2i32, 2, 3]);
    ok(unsafe { miopenSetNdPoolingDescriptor(d, 0, 3, k.as_ptr(), p.as_ptr(), s.as_ptr()) });
    let (mut m, mut nb) = (9, 0);
    let (mut gk, mut gp, mut gs) = ([0i32; 3], [0i32; 3], [0i32; 3]);
    ok(unsafe {
        miopenGetNdPoolingDescriptor(d, 3, &mut m, &mut nb, gk.as_mut_ptr(), gp.as_mut_ptr(), gs.as_mut_ptr())
    });
    assert_eq!((m, nb, gk, gp, gs), (0, 3, k, p, s));
    let mut im = 9;
    ok(unsafe { miopenGetPoolingWorkSpaceIndexMode(d, &mut im) });
    assert_eq!(im, 1, "3-dimensional pooling indexes the image");
    // 336 spatial elements fit no 8-bit index: MIOpen refuses, 16-bit works.
    let mut dims = [0i32; 5];
    ok(unsafe { miopenGetPoolingNdForwardOutputDim(d, xd, 5, dims.as_mut_ptr()) });
    assert_eq!(dims, [2, 2, 3, 4, 3]);
    let olens = [2usize, 2, 3, 4, 3];
    let m_out: usize = olens.iter().product();
    let yd = f32_tensor(&olens);
    let (one, zero) = (1.0f32, 0.0f32);
    let (al, be) = ab(&one, &zero);
    let (yp, ws) = (zeros::<f32>(m_out), zeros::<u16>(m_out));
    assert_ne!(unsafe { miopenPoolingForward(h, d, al, xd, xp, be, yd, yp, true, ws, m_out * 2) }, 0);
    ok(unsafe { miopenSetPoolingIndexType(d, miopenIndexType_t::miopenIndexUint16) });
    let mut ws2 = 0;
    ok(unsafe { miopenPoolingGetWorkSpaceSizeV2(d, yd, &mut ws2) });
    assert_eq!(ws2, m_out * 2);
    ok(unsafe { miopenPoolingForward(h, d, al, xd, xp, be, yd, yp, true, ws, ws2) });
    let (want, _, image) = pool_ref(&x, &lens, 0, &[2, 3, 2], &[0, 1, 1], &[2, 2, 3]);
    assert_eq!(bits(&peek::<f32>(yp, m_out)), bits(&want));
    let got: Vec<usize> = peek::<u16>(ws, m_out).into_iter().map(usize::from).collect();
    assert_eq!(got, image);
    let dy = data(m_out, 43);
    let (dyp, dxp) = (dev(&dy), zeros::<f32>(n));
    ok(unsafe { miopenPoolingBackward(h, d, al, yd, null(), yd, dyp, xd, null(), be, xd, dxp, ws) });
    // Each input adds the gradients of the outputs whose index names it, in the outputs' order (MIOpenPoolingBwdND.cpp).
    let mut want = vec![0.0f32; n];
    for (o, &g) in dy.iter().enumerate() {
        want[(o / 36) * 336 + image[o]] += g;
    }
    assert_eq!(bits(&host::<f32>(dxp, n)), bits(&want));
}

// ---------------------------------------------------------------------------------------------------------------
// LRN

fn lrn_ref(x: &[f64], lens: &[usize], cross: bool, nn: usize, alpha: f64, beta: f64, k: f64) -> Vec<f64> {
    let (c, hh, ww) = (lens[1], lens[2], lens[3]);
    let pad = (nn as i64 - 1) / 2;
    (0..x.len())
        .map(|i| {
            let (w, h, ch, n) = (i % ww, (i / ww) % hh, (i / (ww * hh)) % c, i / (ww * hh * c));
            let at = |c2: i64, h2: i64, w2: i64| x[((n * c + c2 as usize) * hh + h2 as usize) * ww + w2 as usize];
            let mut sum = 0.0;
            if cross {
                for c2 in ch as i64 - pad..ch as i64 - pad + nn as i64 {
                    if c2 >= 0 && c2 < c as i64 {
                        sum += at(c2, h as i64, w as i64).powi(2);
                    }
                }
            } else {
                for h2 in h as i64 - pad..h as i64 - pad + nn as i64 {
                    for w2 in w as i64 - pad..w as i64 - pad + nn as i64 {
                        if h2 >= 0 && h2 < hh as i64 && w2 >= 0 && w2 < ww as i64 {
                            sum += at(ch as i64, h2, w2).powi(2);
                        }
                    }
                }
            }
            let area = if cross { nn as f64 } else { (nn * nn) as f64 };
            x[i] * (k + alpha / area * sum).powf(-beta)
        })
        .collect()
}

#[test]
fn lrn() {
    use miopenLRNMode_t::*;
    let Some(h) = handle() else { return };
    let lens = [2usize, 6, 4, 5];
    let n: usize = lens.iter().product();
    let x = data(n, 50);
    let td = f32_tensor(&lens);
    let mut ws_size = 0;
    ok(unsafe { miopenLRNGetWorkSpaceSize(td, &mut ws_size) });
    assert_eq!(ws_size, n * 4);
    let (one, zero) = (1.0f32, 0.0f32);
    let (al, be) = ab(&one, &zero);
    // Cross-channel n 5 and 4 (cuDNN's), 17 (the kernels'); within-channel 3.
    for (mode, nn, alpha, beta, k) in [
        (miopenLRNCrossChannel, 5u32, 1e-1, 0.75, 2.0),
        (miopenLRNCrossChannel, 4, 0.5, 0.6, 1.0),
        (miopenLRNCrossChannel, 17, 0.5, 0.6, 1.0),
        (miopenLRNWithinChannel, 3, 0.8, 0.75, 1.5),
    ] {
        let mut d = null_mut();
        ok(unsafe { miopenCreateLRNDescriptor(&mut d) });
        ok(unsafe { miopenSetLRNDescriptor(d, mode, nn, alpha, beta, k) });
        let (mut gm, mut gn, mut ga, mut gb, mut gk) = (9, 0, 0.0, 0.0, 0.0);
        ok(unsafe { miopenGetLRNDescriptor(d, &mut gm, &mut gn, &mut ga, &mut gb, &mut gk) });
        assert_eq!((gm, gn, ga, gb, gk), (mode, nn, alpha, beta, k));
        let cross = mode == miopenLRNCrossChannel;
        let (xp, yp, ws) = (dev(&x), zeros::<f32>(n), zeros::<f32>(n));
        ok(unsafe { miopenLRNForward(h, d, al, td, xp, be, td, yp, true, ws) });
        let x64: Vec<f64> = x.iter().map(|&v| v as f64).collect();
        let want: Vec<f32> =
            lrn_ref(&x64, &lens, cross, nn as usize, alpha, beta, k).iter().map(|&v| v as f32).collect();
        close(&peek::<f32>(yp, n), &want, 1e-5);
        // The gradient of sum(dy * y) by central differences.
        let dy = data(n, 51);
        let (dyp, dxp) = (dev(&dy), zeros::<f32>(n));
        ok(unsafe { miopenLRNBackward(h, d, al, td, yp, td, dyp, td, xp, be, td, dxp, ws) });
        let got: Vec<f32> = host(dxp, n);
        let loss = |v: &[f64]| -> f64 {
            lrn_ref(v, &lens, cross, nn as usize, alpha, beta, k).iter().zip(&dy).map(|(a, &b)| a * b as f64).sum()
        };
        let want: Vec<f32> = (0..n)
            .map(|i| {
                let (mut p, mut m) = (x64.clone(), x64.clone());
                p[i] += 1e-5;
                m[i] -= 1e-5;
                ((loss(&p) - loss(&m)) / 2e-5) as f32
            })
            .collect();
        close(&got, &want, 1e-3);
        for p in [xp, yp, ws, dyp] {
            free(p);
        }
        ok(unsafe { miopenDestroyLRNDescriptor(d) });
    }
}
