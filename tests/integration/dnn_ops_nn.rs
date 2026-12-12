//! zlocm-dnn (`ops_nn`): MIOpen's batch normalization, pooling, LRN, dropout and CTC loss through the library's C
//! functions, against CPU references. Returns early, passing, without a CUDA device or cuDNN.

#![allow(non_upper_case_globals)]

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dnn.rs"]
mod dnn;
#[path = "common/num.rs"]
mod num;

use dnn::*;
use miopenDataType_t::*;
use std::ffi::{c_int, c_void};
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
        bn_case(h, miopenFloat, &l4, &nhwc, mode, 1e-4);
        bn_case(h, miopenHalf, &l4, &nchw, mode, 1e-2);
    }
    bn_case(h, miopenBFloat16, &l4, &nchw, miopenBNSpatial, 3e-2);
    // Double data with the float parameters miopenDeriveBNTensorDescriptor describes: the kernels' path.
    bn_case(h, miopenDouble, &l4, &nhwc, miopenBNSpatial, 1e-4);
    bn_case(h, miopenDouble, &l4, &nchw, miopenBNPerActivation, 1e-4);
    bn_case(h, miopenBFloat16, &l4, &nhwc, miopenBNPerActivation, 3e-2);
    let l5 = [2usize, 3, 2, 3, 4];
    bn_case(h, miopenFloat, &l5, &packed_strides(&l5), miopenBNSpatial, 1e-4);
    bn_case(h, miopenHalf, &l5, &packed_strides(&l5), miopenBNPerActivation, 1e-2);
    let l3 = [4usize, 3, 7];
    bn_case(h, miopenFloat, &l3, &packed_strides(&l3), miopenBNSpatial, 1e-4);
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
    // ELU(alpha 0.5) after training normalization.
    let mut act = null_mut();
    ok(unsafe { miopenCreateActivationDescriptor(&mut act) });
    ok(unsafe { miopenSetActivationDescriptor(act, miopenActivationMode_t::miopenActivationELU, 0.5, 0.0, 0.0) });
    let elu = |z: f32| if z > 0.0 { z } else { 0.5 * (z.exp() - 1.0) };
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
    close(&peek::<f32>(yp, n), &r.y.iter().map(|&z| elu(z)).collect::<Vec<_>>(), 1e-4);
    // Inference with the batch statistics as estimates (variance biased) and leaky ReLU.
    let (mp, vp) = (dev(&f64s(&r.mean)), dev(&f64s(&r.var)));
    let mut leaky = null_mut();
    ok(unsafe { miopenCreateActivationDescriptor(&mut leaky) });
    ok(unsafe {
        miopenSetActivationDescriptor(leaky, miopenActivationMode_t::miopenActivationLEAKYRELU, 0.1, 0.0, 0.0)
    });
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
    close(&peek::<f32>(yp, n), &r.y.iter().map(|&z| if z > 0.0 { z } else { 0.1 * z }).collect::<Vec<_>>(), 1e-4);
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
    // Backward through ELU: dz = dy * elu'(z), then batch normalization's backward of dz; with the saved statistics
    // and without.
    let dy = data(n, 33);
    let dz: Vec<f32> = r.y.iter().zip(&dy).map(|(&z, &g)| if z > 0.0 { g } else { g * (elu(z) + 0.5) }).collect();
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
            y.push(match mode {
                0 => best,
                1 => sum / cnt.max(1) as f32,
                _ => sum / ksz as f32,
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
        close(&peek::<f32>(yp, m_out), &want, 1e-5);
        if mode == miopenPoolingMax {
            let got: Vec<usize> = peek::<u8>(ws, m_out).into_iter().map(usize::from).collect();
            assert_eq!(got, mask);
        }
        // Backward: max sends dy to the saved index; average spreads it over the window.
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
                    let div = if mode == miopenPoolingAverage { cnt as f32 } else { 6.0 };
                    for (hh, ww) in cells {
                        want[nc * 42 + hh * 6 + ww] += g / div;
                    }
                }
            }
        }
        close(&host::<f32>(dxp, n), &want, 1e-5);
        for p in [yp, ws, dyp] {
            free(p);
        }
        ok(unsafe { miopenDestroyPoolingDescriptor(d) });
    }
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
    close(&peek::<f32>(yp, m_out), &want, 1e-6);
    let got: Vec<usize> = peek::<u16>(ws, m_out).into_iter().map(usize::from).collect();
    assert_eq!(got, image);
    let dy = data(m_out, 43);
    let (dyp, dxp) = (dev(&dy), zeros::<f32>(n));
    ok(unsafe { miopenPoolingBackward(h, d, al, yd, null(), yd, dyp, xd, null(), be, xd, dxp, ws) });
    let mut want = vec![0.0f32; n];
    for (o, &g) in dy.iter().enumerate() {
        want[(o / 36) * 336 + image[o]] += g;
    }
    close(&host::<f32>(dxp, n), &want, 1e-6);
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

// ---------------------------------------------------------------------------------------------------------------
// Dropout

#[test]
fn dropout() {
    let Some(h) = handle() else { return };
    let lens = [4usize, 8, 16, 32];
    let n: usize = lens.iter().product();
    let x: Vec<f32> = data(n, 60).iter().map(|v| v + 2.0).collect();
    let td = f32_tensor(&lens);
    let (mut states_size, mut reserve_size) = (0, 0);
    ok(unsafe { miopenDropoutGetStatesSize(h, &mut states_size) });
    ok(unsafe { miopenDropoutGetReserveSpaceSize(td, &mut reserve_size) });
    assert_eq!(reserve_size, n);
    assert!(states_size >= 16384 * 24);
    let states = zeros::<u8>(states_size);
    let mut d = null_mut();
    ok(unsafe { miopenCreateDropoutDescriptor(&mut d) });
    let rng = miopenRNGType_t::MIOPEN_RNG_PSEUDO_XORWOW;
    ok(unsafe { miopenSetDropoutDescriptor(d, h, 0.3, states, states_size, 1234, false, false, rng) });
    let (mut rate, mut sp, mut seed, mut um, mut se, mut rm) = (0.0, null_mut(), 0, true, true, 9);
    ok(unsafe { miopenGetDropoutDescriptor(d, h, &mut rate, &mut sp, &mut seed, &mut um, &mut se, &mut rm) });
    assert_eq!((rate, sp, seed, um, se, rm), (0.3, states, 1234, false, false, rng));
    let (xp, yp, rp) = (dev(&x), zeros::<f32>(n), zeros::<u8>(n));
    ok(unsafe { miopenDropoutForward(h, d, td, td, xp, td, yp, rp, reserve_size) });
    let y: Vec<f32> = peek(yp, n);
    let mask: Vec<u8> = peek(rp, n);
    let scale = 1.0 / 0.7f32;
    for i in 0..n {
        if mask[i] == 1 {
            assert!((y[i] - x[i] * scale).abs() < 1e-5, "kept element {i}");
        } else {
            assert_eq!((mask[i], y[i]), (0, 0.0), "dropped element {i}");
        }
    }
    let dropped = mask.iter().filter(|&&m| m == 0).count() as f64 / n as f64;
    assert!((dropped - 0.3).abs() < 0.01, "dropped {dropped}");
    // Without state evolution the same states draw the same mask; backward applies it.
    let y2p = zeros::<f32>(n);
    ok(unsafe { miopenDropoutForward(h, d, td, td, xp, td, y2p, null_mut(), 0) });
    assert_eq!(host::<f32>(y2p, n), y);
    let dy = data(n, 61);
    let (dyp, dxp) = (dev(&dy), zeros::<f32>(n));
    ok(unsafe { miopenDropoutBackward(h, d, td, td, dyp, td, dxp, rp, reserve_size) });
    let want: Vec<f32> = (0..n).map(|i| if mask[i] == 1 { dy[i] * scale } else { 0.0 }).collect();
    close(&peek::<f32>(dxp, n), &want, 1e-6);
    ok(unsafe { miopenDropoutBackward(h, d, td, td, dyp, td, dxp, null_mut(), 0) });
    close(&peek::<f32>(dxp, n), &want, 1e-6);
    // use_mask: the reserve space's mask (inverted here) drives the forward.
    let inverted: Vec<u8> = mask.iter().map(|&m| 1 - m).collect();
    let rp2 = dev(&inverted);
    ok(unsafe { miopenRestoreDropoutDescriptor(d, h, 0.3, states, states_size, 1234, true, false, rng) });
    ok(unsafe { miopenDropoutForward(h, d, td, td, xp, td, yp, rp2, reserve_size) });
    let y3: Vec<f32> = host(yp, n);
    for i in 0..n {
        assert_eq!(y3[i] != 0.0, mask[i] == 0, "element {i}");
    }
    // Another seed, another mask.
    ok(unsafe { miopenSetDropoutDescriptor(d, h, 0.3, states, states_size, 99, false, false, rng) });
    ok(unsafe { miopenDropoutForward(h, d, td, td, xp, td, y2p, rp, reserve_size) });
    assert_ne!(host::<u8>(rp, n), mask);
    ok(unsafe { miopenDestroyDropoutDescriptor(d) });
    for p in [xp, dyp, dxp, rp2, states] {
        free(p);
    }
}

// ---------------------------------------------------------------------------------------------------------------
// CTC loss

fn lse(v: &[f64]) -> f64 {
    let m = v.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    if m == f64::NEG_INFINITY { m } else { m + v.iter().map(|x| (x - m).exp()).sum::<f64>().ln() }
}

/// The loss and the occupancy (posterior of each class at each step) of one sequence's log-probabilities.
fn ctc_ref(lp: &[Vec<f64>], labels: &[usize], blank: usize) -> (f64, Vec<Vec<f64>>) {
    let t_len = lp.len();
    let mut ext = vec![blank];
    for &l in labels {
        ext.push(l);
        ext.push(blank);
    }
    let s_len = ext.len();
    let ninf = f64::NEG_INFINITY;
    let mut al = vec![vec![ninf; s_len]; t_len];
    let mut bt = vec![vec![ninf; s_len]; t_len];
    al[0][0] = lp[0][ext[0]];
    if s_len > 1 {
        al[0][1] = lp[0][ext[1]];
    }
    for t in 1..t_len {
        for s in 0..s_len {
            let mut v = vec![al[t - 1][s]];
            if s >= 1 {
                v.push(al[t - 1][s - 1]);
            }
            if s >= 2 && ext[s] != blank && ext[s] != ext[s - 2] {
                v.push(al[t - 1][s - 2]);
            }
            al[t][s] = lse(&v) + lp[t][ext[s]];
        }
    }
    bt[t_len - 1][s_len - 1] = lp[t_len - 1][ext[s_len - 1]];
    if s_len > 1 {
        bt[t_len - 1][s_len - 2] = lp[t_len - 1][ext[s_len - 2]];
    }
    for t in (0..t_len - 1).rev() {
        for s in 0..s_len {
            let mut v = vec![bt[t + 1][s]];
            if s + 1 < s_len {
                v.push(bt[t + 1][s + 1]);
            }
            if s + 2 < s_len && ext[s] != blank && ext[s] != ext[s + 2] {
                v.push(bt[t + 1][s + 2]);
            }
            bt[t][s] = lse(&v) + lp[t][ext[s]];
        }
    }
    let logp = lse(&[al[t_len - 1][s_len - 1], if s_len > 1 { al[t_len - 1][s_len - 2] } else { ninf }]);
    let a = lp[0].len();
    let mut occ = vec![vec![0.0; a]; t_len];
    for t in 0..t_len {
        for s in 0..s_len {
            occ[t][ext[s]] += (al[t][s] + bt[t][s] - lp[t][ext[s]] - logp).exp();
        }
    }
    (-logp, occ)
}

fn ctc_case(h: miopenHandle_t, blank: i32, softmax: bool, device_labels: bool) {
    let (t, n, a) = (8usize, 2usize, 5usize);
    let seqs: Vec<Vec<i32>> = match blank {
        0 => vec![vec![1, 2, 2], vec![3, 1]],
        2 => vec![vec![1, 3, 3], vec![4, 0]],
        _ => vec![vec![1, 2, 2], vec![4, 0]],
    };
    let input_lengths = [8i32, 6];
    let raw = data(t * n * a, 70);
    // Activations, or probabilities (softmax of them) when MIOpen applies no softmax.
    let mut input = vec![0f32; t * n * a];
    let mut logp = vec![vec![vec![0f64; a]; t]; n];
    for tt in 0..t {
        for b in 0..n {
            let row: Vec<f64> = (0..a).map(|c| raw[(tt * n + b) * a + c] as f64 * 2.0).collect();
            let l = lse(&row);
            for c in 0..a {
                logp[b][tt][c] = row[c] - l;
                input[(tt * n + b) * a + c] = if softmax { row[c] as f32 } else { (row[c] - l).exp() as f32 };
            }
        }
    }
    let pd = f32_tensor(&[t, n, a]);
    let mut d = null_mut();
    ok(unsafe { miopenCreateCTCLossDescriptor(&mut d) });
    ok(unsafe { miopenSetCTCLossDescriptor(d, miopenFloat, blank, softmax) });
    let (mut dt, mut gb, mut gs) = (9, 9, !softmax);
    ok(unsafe { miopenGetCTCLossDescriptor(d, &mut dt, &mut gb, &mut gs) });
    assert_eq!((dt, gb, gs), (miopenFloat, blank, softmax));
    let labels: Vec<i32> = seqs.concat();
    let label_lengths: Vec<i32> = seqs.iter().map(|s| s.len() as i32).collect();
    let (lp, llp, ilp): (*const c_int, *const c_int, *const c_int);
    let bufs;
    if device_labels {
        bufs = [dev(&labels), dev(&label_lengths), dev(&input_lengths)];
        (lp, llp, ilp) = (bufs[0].cast(), bufs[1].cast(), bufs[2].cast());
    } else {
        bufs = [null_mut(); 3];
        (lp, llp, ilp) = (labels.as_ptr(), label_lengths.as_ptr(), input_lengths.as_ptr());
    }
    let mut ws_size = 0;
    ok(unsafe { miopenGetCTCLossWorkspaceSize(h, pd, pd, lp, llp, ilp, 0, d, &mut ws_size) });
    let (ip, costs, grads, ws) = (dev(&input), zeros::<f32>(n), zeros::<f32>(t * n * a), zeros::<u8>(ws_size));
    ok(unsafe { miopenCTCLoss(h, pd, ip, lp, llp, ilp, costs, pd, grads, 0, d, ws, ws_size) });
    let got_cost: Vec<f32> = host(costs, n);
    let got_grad: Vec<f32> = host(grads, t * n * a);
    for b in 0..n {
        let il = input_lengths[b] as usize;
        let labs: Vec<usize> = seqs[b].iter().map(|&l| l as usize).collect();
        let (loss, occ) = ctc_ref(&logp[b][..il], &labs, blank as usize);
        close(&[got_cost[b]], &[loss as f32], 1e-4);
        for tt in 0..t {
            for c in 0..a {
                let want = if tt >= il {
                    0.0
                } else if softmax {
                    logp[b][tt][c].exp() - occ[tt][c]
                } else {
                    -occ[tt][c] / logp[b][tt][c].exp()
                };
                let g = got_grad[(tt * n + b) * a + c];
                assert!((g as f64 - want).abs() < 1e-3 * want.abs().max(1.0), "grad t {tt} b {b} c {c}: {g} vs {want}");
            }
        }
    }
    for p in [ip, ws].into_iter().chain(bufs.into_iter().filter(|p| !p.is_null())) {
        free(p);
    }
    ok(unsafe { miopenDestroyCTCLossDescriptor(d) });
}

#[test]
fn ctc_loss() {
    let Some(h) = handle() else { return };
    ctc_case(h, 0, true, false);
    ctc_case(h, 0, true, true);
    ctc_case(h, 2, true, false);
    ctc_case(h, 0, false, true);
    ctc_case(h, 3, false, false);
}
