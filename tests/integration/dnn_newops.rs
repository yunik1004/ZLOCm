//! zlocm-dnn (`newops`): MIOpen's newer operations (layer, T5 and group normalization, concatenation, getitem's
//! backward pass, rotary embedding, PReLU's backward pass, GLU, k-th value, margin losses, sum/product and extreme
//! reductions, fused Adam) on the GPU against CPU references, with strided inputs, workspace queries and refusals.
//! Returns early, passing, without a CUDA device or cuDNN.

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dnn.rs"]
mod dnn;
#[path = "common/num.rs"]
mod num;

use dnn::*;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use zlocm_dnn::*;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenNormMode_t::*;

const BAD: u32 = miopenStatus_t::miopenStatusBadParm;

fn nil() -> miopenTensorDescriptor_t {
    null_mut()
}

/// The memory offset of the row-major element `i` of `lens` with `strides`.
fn offset(mut i: usize, lens: &[usize], strides: &[usize]) -> usize {
    let mut o = 0;
    for d in (0..lens.len()).rev() {
        o += (i % lens[d]) * strides[d];
        i /= lens[d];
    }
    o
}

/// Strides of `lens` laid out with dimension order `order` (outermost first).
fn permuted(lens: &[usize], order: &[usize]) -> Vec<usize> {
    let mut s = vec![0; lens.len()];
    let mut acc = 1;
    for &d in order.iter().rev() {
        s[d] = acc;
        acc *= lens[d];
    }
    s
}

/// `v` (row-major over `lens`) placed at `strides` in a buffer of `fill` elsewhere.
fn scatter(v: &[f32], lens: &[usize], strides: &[usize]) -> Vec<f32> {
    let space = lens.iter().zip(strides).map(|(l, s)| (l - 1) * s).sum::<usize>() + 1;
    let mut b = vec![f32::NAN; space];
    for (i, &x) in v.iter().enumerate() {
        b[offset(i, lens, strides)] = x;
    }
    b
}

fn get(p: *mut c_void, n: usize) -> Vec<f32> {
    host::<f32>(p, n)
}

/// `v` as halves, truncated, magnitudes under 2^-14 (half's subnormals) flushed to zero.
fn halves(v: &[f32]) -> Vec<u16> {
    v.iter().map(|&x| num::half(if x.abs() < 6.2e-5 { 0.0 } else { x })).collect()
}

fn from_halves(v: &[u16]) -> Vec<f32> {
    v.iter().map(|&x| num::from_f16(x)).collect()
}

fn to_bf16(v: &[f32]) -> Vec<u16> {
    v.iter().map(|&x| num::bf16(x)).collect()
}

/// Rounds through half precision.
fn rh(v: &[f32]) -> Vec<f32> {
    from_halves(&halves(v))
}

/// Layer normalization over rows of `inner`: (y, mean, rstd).
fn ln_ref(x: &[f32], inner: usize, w: Option<(&[f32], &[f32])>, eps: f32) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
    let (mut y, mut ms, mut rs) = (vec![0.0; x.len()], vec![], vec![]);
    for (r, row) in x.chunks(inner).enumerate() {
        let m = row.iter().sum::<f32>() / inner as f32;
        let var = row.iter().map(|v| (v - m) * (v - m)).sum::<f32>() / inner as f32;
        let rstd = 1.0 / (var + eps).sqrt();
        for (i, v) in row.iter().enumerate() {
            let (wv, bv) = w.map_or((1.0, 0.0), |(w, b)| (w[i], b[i]));
            y[r * inner + i] = (v - m) * rstd * wv + bv;
        }
        ms.push(m);
        rs.push(rstd);
    }
    (y, ms, rs)
}

#[test]
fn layer_norm_forward_and_backward() {
    let Some(h) = handle() else { return };
    let lens = [3, 4, 5];
    let (n, inner) = (60, 20);
    let x = data(n, 1);
    let w: Vec<f32> = data(inner, 2).iter().map(|v| v + 1.0).collect();
    let b = data(inner, 3);
    let eps = 1e-5;
    // x permuted in memory, y packed.
    let xs = permuted(&lens, &[2, 0, 1]);
    let xd = strided(miopenFloat, &lens, &xs);
    let xp = dev(&scatter(&x, &lens, &xs));
    let yd = f32_tensor(&lens);
    let (wd, bd, md) = (f32_tensor(&[inner]), f32_tensor(&[inner]), f32_tensor(&[3, 1]));
    let (wp, bp) = (dev(&w), dev(&b));
    let (yp, mp, rp) = (zeros::<f32>(n), zeros::<f32>(3), zeros::<f32>(3));
    ok(unsafe {
        miopenLayerNormForward(h, MIOPEN_WEIGHT_BIAS, xd, xp, wd, wp, bd, bp, eps, 1, yd, yp, md, mp, md, rp)
    });
    let (wy, wm, wr) = ln_ref(&x, inner, Some((&w, &b)), eps);
    close(&peek::<f32>(yp, n), &wy, 1e-4);
    close(&peek::<f32>(mp, 3), &wm, 1e-5);
    close(&peek::<f32>(rp, 3), &wr, 1e-4);

    // Without affine, mean and rstd omitted.
    let y2 = zeros::<f32>(n);
    ok(unsafe {
        miopenLayerNormForward(
            h,
            MIOPEN_ELEMENTWISE_AFFINE,
            xd,
            xp,
            nil(),
            null(),
            nil(),
            null(),
            eps,
            1,
            yd,
            y2,
            nil(),
            null_mut(),
            nil(),
            null_mut(),
        )
    });
    close(&get(y2, n), &ln_ref(&x, inner, None, eps).0, 1e-4);

    // Backward.
    let dy = data(n, 4);
    let mut size = 7;
    ok(unsafe {
        miopenGetLayerNormBackwardWorkspaceSize(h, MIOPEN_WEIGHT_BIAS, yd, xd, wd, md, md, 1, yd, wd, bd, &mut size)
    });
    assert_eq!(size, 0);
    let (dyp, dxp, dwp, dbp) = (dev(&dy), zeros::<f32>(n), zeros::<f32>(inner), zeros::<f32>(inner));
    ok(unsafe {
        miopenLayerNormBackward(
            h,
            MIOPEN_WEIGHT_BIAS,
            null_mut(),
            0,
            yd,
            dyp,
            xd,
            xp,
            wd,
            wp,
            md,
            mp,
            md,
            rp,
            1,
            yd,
            dxp,
            wd,
            dwp,
            bd,
            dbp,
        )
    });
    let (mut wdx, mut wdw, mut wdb) = (vec![0.0; n], vec![0.0; inner], vec![0.0; inner]);
    for r in 0..3 {
        let (m, rs) = (wm[r], wr[r]);
        let (mut s1, mut s2) = (0.0, 0.0);
        for i in 0..inner {
            let g = dy[r * inner + i] * w[i];
            s1 += g;
            s2 += g * x[r * inner + i];
        }
        let sc = 1.0 / inner as f32;
        let a = rs * rs * rs * sc * (s2 - s1 * m);
        let bb = rs * s1 * sc - a * m;
        for i in 0..inner {
            let e = r * inner + i;
            wdx[e] = rs * dy[e] * w[i] - a * x[e] - bb;
            wdw[i] += dy[e] * (x[e] - m) * rs;
            wdb[i] += dy[e];
        }
    }
    close(&get(dxp, n), &wdx, 1e-3);
    close(&get(dwp, inner), &wdw, 1e-4);
    close(&get(dbp, inner), &wdb, 1e-4);

    // A normalized dimension past the tensor's is refused.
    assert_eq!(
        unsafe {
            miopenLayerNormForward(h, MIOPEN_WEIGHT_BIAS, xd, xp, wd, wp, bd, bp, eps, 4, yd, yp, md, mp, md, rp)
        },
        miopenStatus_t::miopenStatusNotImplemented
    );
    // Mismatched x and y types are refused.
    let hd = tensor(miopenHalf, &lens);
    assert_ne!(
        unsafe {
            miopenLayerNormForward(h, MIOPEN_WEIGHT_BIAS, xd, xp, wd, wp, bd, bp, eps, 1, hd, yp, md, mp, md, rp)
        },
        0
    );
    for p in [xp, yp, wp, bp, mp, rp, dyp] {
        free(p);
    }
}

#[test]
fn layer_norm_half_and_add() {
    let Some(h) = handle() else { return };
    let (rows, inner) = (5, 33);
    let n = rows * inner;
    let x = rh(&data(n, 5));
    let x2 = rh(&data(n, 6));
    let w = rh(&data(inner, 7));
    let b = rh(&data(inner, 8));
    let hd = tensor(miopenHalf, &[rows, inner]);
    let wd = tensor(miopenHalf, &[inner]);
    let (xp, wp, bp, yp) = (dev(&halves(&x)), dev(&halves(&w)), dev(&halves(&b)), zeros::<u16>(n));
    ok(unsafe {
        miopenLayerNormForward(
            h,
            MIOPEN_WEIGHT_BIAS,
            hd,
            xp,
            wd,
            wp,
            wd,
            bp,
            1e-5,
            1,
            hd,
            yp,
            nil(),
            null_mut(),
            nil(),
            null_mut(),
        )
    });
    close(&from_halves(&host::<u16>(yp, n)), &ln_ref(&x, inner, Some((&w, &b)), 1e-5).0, 1e-2);

    // AddLayerNorm in float: normalization of x + x2.
    let fd = f32_tensor(&[rows, inner]);
    let wfd = f32_tensor(&[inner]);
    let (xp, x2p, wp, bp, yp) = (dev(&x), dev(&x2), dev(&w), dev(&b), zeros::<f32>(n));
    let (mp, rp, md) = (zeros::<f32>(rows), zeros::<f32>(rows), f32_tensor(&[rows]));
    let sum: Vec<f32> = x.iter().zip(&x2).map(|(a, b)| a + b).collect();
    ok(unsafe {
        miopenAddLayerNormForward(
            h,
            MIOPEN_WEIGHT_BIAS_FUSED_ADD,
            fd,
            xp,
            fd,
            x2p,
            wfd,
            wp,
            wfd,
            bp,
            1e-5,
            1,
            fd,
            yp,
            md,
            mp,
            md,
            rp,
        )
    });
    let (wy, wm, _) = ln_ref(&sum, inner, Some((&w, &b)), 1e-5);
    close(&peek::<f32>(yp, n), &wy, 1e-4);
    close(&get(mp, rows), &wm, 1e-5);
    ok(unsafe {
        miopenAddLayerNormForward(
            h,
            MIOPEN_ELEMENTWISE_AFFINE_FUSED_ADD,
            fd,
            xp,
            fd,
            x2p,
            nil(),
            null(),
            nil(),
            null(),
            1e-5,
            1,
            fd,
            yp,
            nil(),
            null_mut(),
            nil(),
            null_mut(),
        )
    });
    close(&get(yp, n), &ln_ref(&sum, inner, None, 1e-5).0, 1e-4);
    for p in [xp, x2p, wp, bp, rp] {
        free(p);
    }
}

#[test]
fn t5_layer_norm() {
    let Some(h) = handle() else { return };
    let (rows, inner) = (6, 50);
    let n = rows * inner;
    let x = data(n, 9);
    let w = data(inner, 10);
    let dy = data(n, 11);
    let eps = 1e-6;
    let xd = f32_tensor(&[2, 3, inner]);
    let (wd, rd) = (f32_tensor(&[inner]), f32_tensor(&[2, 3, 1]));
    let (xp, wp, yp, rp) = (dev(&x), dev(&w), zeros::<f32>(n), zeros::<f32>(rows));
    ok(unsafe { miopenT5LayerNormForward(h, MIOPEN_WEIGHT_BIAS_T5, xd, xp, wd, wp, eps, xd, yp, rd, rp) });
    let rstd: Vec<f32> =
        x.chunks(inner).map(|r| 1.0 / (r.iter().map(|v| v * v).sum::<f32>() / inner as f32 + eps).sqrt()).collect();
    let wy: Vec<f32> = (0..n).map(|e| x[e] * rstd[e / inner] * w[e % inner]).collect();
    close(&get(yp, n), &wy, 1e-4);
    close(&peek::<f32>(rp, rows), &rstd, 1e-4);

    let yp = zeros::<f32>(n);
    ok(unsafe {
        miopenT5LayerNormForward(h, MIOPEN_ELEMENTWISE_AFFINE_T5, xd, xp, nil(), null(), eps, xd, yp, nil(), null_mut())
    });
    let wy: Vec<f32> = (0..n).map(|e| x[e] * rstd[e / inner]).collect();
    close(&get(yp, n), &wy, 1e-4);

    let mut size = 1;
    ok(unsafe {
        miopenGetT5LayerNormBackwardWorkspaceSize(h, MIOPEN_WEIGHT_BIAS_T5, xd, xd, wd, rd, xd, wd, &mut size)
    });
    assert_eq!(size, 0);
    let (dyp, dxp, dwp) = (dev(&dy), zeros::<f32>(n), zeros::<f32>(inner));
    ok(unsafe {
        miopenT5LayerNormBackward(
            h,
            MIOPEN_WEIGHT_BIAS_T5,
            null_mut(),
            0,
            xd,
            dyp,
            xd,
            xp,
            wd,
            wp,
            rd,
            rp,
            xd,
            dxp,
            wd,
            dwp,
        )
    });
    let (mut wdx, mut wdw) = (vec![0.0; n], vec![0.0; inner]);
    for r in 0..rows {
        let rs = rstd[r];
        let ds: f32 = (0..inner).map(|i| dy[r * inner + i] * x[r * inner + i] * w[i]).sum();
        let a = ds * rs * rs * rs / inner as f32;
        for i in 0..inner {
            let e = r * inner + i;
            wdx[e] = rs * dy[e] * w[i] - a * x[e];
            wdw[i] += dy[e] * x[e] * rs;
        }
    }
    close(&get(dxp, n), &wdx, 1e-3);
    close(&get(dwp, inner), &wdw, 1e-4);
    for p in [xp, wp, rp, dyp] {
        free(p);
    }
}

#[test]
fn group_norm() {
    let Some(h) = handle() else { return };
    let lens = [2, 6, 3, 4];
    let (n, c, g, sp) = (144, 6, 3, 12);
    let x = data(n, 12);
    let w = data(c, 13);
    let b = data(c, 14);
    let xs = permuted(&lens, &[0, 2, 3, 1]); // NHWC
    let xd = strided(miopenFloat, &lens, &xs);
    let yd = f32_tensor(&lens);
    let (wd, md) = (f32_tensor(&[c]), f32_tensor(&[2, g]));
    let (xp, wp, bp) = (dev(&scatter(&x, &lens, &xs)), dev(&w), dev(&b));
    let (yp, mp, rp) = (zeros::<f32>(n), zeros::<f32>(2 * g), zeros::<f32>(2 * g));
    ok(unsafe {
        miopenGroupNormForward(h, MIOPEN_WEIGHT_BIAS, xd, xp, wd, wp, wd, bp, g as u64, 1e-5, yd, yp, md, mp, md, rp)
    });
    let inner = c / g * sp;
    let (y0, m0, r0) = ln_ref(&x, inner, None, 1e-5);
    let want: Vec<f32> = (0..n).map(|e| y0[e] * w[(e / sp) % c] + b[(e / sp) % c]).collect();
    close(&peek::<f32>(yp, n), &want, 1e-4);
    close(&get(mp, 2 * g), &m0, 1e-5);
    close(&get(rp, 2 * g), &r0, 1e-4);
    assert_eq!(
        unsafe {
            miopenGroupNormForward(
                h,
                MIOPEN_WEIGHT_BIAS,
                xd,
                xp,
                wd,
                wp,
                wd,
                bp,
                4,
                1e-5,
                yd,
                yp,
                nil(),
                null_mut(),
                nil(),
                null_mut(),
            )
        },
        BAD
    );
    for p in [xp, wp, bp, yp] {
        free(p);
    }
}

#[test]
fn cat_forward() {
    let Some(h) = handle() else { return };
    let parts = [[2, 1, 3], [2, 2, 3], [2, 3, 3]];
    let datas: Vec<Vec<f32>> = parts.iter().enumerate().map(|(i, l)| data(l.iter().product(), 20 + i as u32)).collect();
    // The second input is strided (transposed last two dimensions).
    let descs: Vec<_> = parts
        .iter()
        .enumerate()
        .map(|(i, l)| if i == 1 { strided(miopenFloat, l, &permuted(l, &[0, 2, 1])) } else { f32_tensor(l) })
        .collect();
    let ptrs: Vec<*const c_void> = parts
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let s = if i == 1 { permuted(l, &[0, 2, 1]) } else { permuted(l, &[0, 1, 2]) };
            dev(&scatter(&datas[i], l, &s)).cast_const()
        })
        .collect();
    let yd = f32_tensor(&[2, 6, 3]);
    let yp = zeros::<f32>(36);
    ok(unsafe { miopenCatForward(h, 3, descs.as_ptr(), ptrs.as_ptr(), yd, yp, 1) });
    let mut want = vec![];
    for n in 0..2 {
        for (i, l) in parts.iter().enumerate() {
            want.extend_from_slice(&datas[i][n * l[1] * 3..(n + 1) * l[1] * 3]);
        }
    }
    close(&peek::<f32>(yp, 36), &want, 0.0);
    // Lengths not summing to the output's.
    assert_eq!(unsafe { miopenCatForward(h, 2, descs.as_ptr(), ptrs.as_ptr(), yd, yp, 1) }, BAD);
    assert_eq!(unsafe { miopenCatForward(h, 3, descs.as_ptr(), ptrs.as_ptr(), yd, yp, 3) }, BAD);
    free(yp);
    for p in ptrs {
        free(p.cast_mut());
    }
}

#[test]
fn getitem_backward() {
    let Some(h) = handle() else { return };
    // dx {4, 3}; dy {3, 3} gathered by x[index] with index {3, -4, 3} along dimension 0.
    let index: [i32; 3] = [3, -4, 3];
    let dy = data(9, 30);
    let id = tensor(miopenInt32, &[3]);
    let mut size = 0;
    ok(unsafe { miopenGetGetitemWorkspaceSize(h, 1, &id, &mut size) });
    assert_eq!(size, (3 + 1) * 4);
    let (ws, ip, dyp) = (zeros::<u8>(size), dev(&index).cast_const(), dev(&dy));
    let dx0 = data(12, 31);
    let dxp = dev(&dx0);
    let (dyd, dxd) = (f32_tensor(&[3, 3]), f32_tensor(&[4, 3]));
    let ed = tensor(miopenInt32, &[1]);
    let ep = zeros::<i32>(1);
    let dims = [0i32];
    ok(unsafe {
        miopenGetitemBackward(h, ws, size, dyd, dyp, 1, &id, &ip, dxd, dxp, ed, ep, 1, dims.as_ptr(), 0, null(), 0)
    });
    let mut want = dx0.clone();
    for (k, &i) in index.iter().enumerate() {
        let r = if i < 0 { i + 4 } else { i } as usize;
        for j in 0..3 {
            want[r * 3 + j] += dy[k * 3 + j];
        }
    }
    close(&get(dxp, 12), &want, 1e-6);
    assert_eq!(host::<i32>(ep, 1), [0]);

    // An out-of-range index sets the error.
    let bad: [i32; 3] = [0, 9, 1];
    let (bp, ep, dxp) = (dev(&bad).cast_const(), zeros::<i32>(1), zeros::<f32>(12));
    ok(unsafe {
        miopenGetitemBackward(h, ws, size, dyd, dyp, 1, &id, &bp, dxd, dxp, ed, ep, 1, dims.as_ptr(), 0, null(), 0)
    });
    assert_eq!(host::<i32>(ep, 1), [-1]);

    // Index descriptors of different lengths are refused.
    let id2 = [id, tensor(miopenInt32, &[2])];
    assert_eq!(unsafe { miopenGetGetitemWorkspaceSize(h, 2, id2.as_ptr(), &mut size) }, BAD);
    for p in [ws, dyp, dxp] {
        free(p);
    }
    free(ip.cast_mut());
    free(bp.cast_mut());
}

#[test]
fn rope() {
    let Some(h) = handle() else { return };
    let (n, rot) = (2 * 3 * 4, 12);
    let x = data(n, 40);
    let c = data(rot, 41);
    let s = data(rot, 42);
    let (xd, cd) = (f32_tensor(&[2, 3, 4]), f32_tensor(&[3, 4]));
    let (xp, cp, sp, yp) = (dev(&x), dev(&c), dev(&s), zeros::<f32>(n));
    ok(unsafe { miopenRoPEForward(h, xd, xp, cd, cp, cd, sp, xd, yp) });
    let want: Vec<f32> = (0..n)
        .map(|i| {
            let f = i % rot;
            let r = if i % 2 == 0 { -x[i + 1] } else { x[i - 1] };
            x[i] * c[f] + r * s[f]
        })
        .collect();
    close(&get(yp, n), &want, 1e-5);
    let dxp = zeros::<f32>(n);
    ok(unsafe { miopenRoPEBackward(h, xd, xp, cd, cp, cd, sp, xd, dxp) });
    let want: Vec<f32> = (0..n)
        .map(|i| {
            let f = i % rot;
            let r = if i % 2 == 0 { x[i + 1] } else { -x[i - 1] };
            let sv = if f % 2 == 0 { s[f + 1] } else { s[f - 1] };
            x[i] * c[f] + r * sv
        })
        .collect();
    close(&get(dxp, n), &want, 1e-5);
    assert_eq!(unsafe { miopenRoPEForward(h, xd, xp, cd, cp, f32_tensor(&[12]), sp, xd, dxp) }, BAD);
    for p in [xp, cp, sp] {
        free(p);
    }
}

#[test]
fn prelu_backward() {
    let Some(h) = handle() else { return };
    let lens = [2, 3, 5];
    let n = 30;
    let x = data(n, 50);
    let w = data(3, 51);
    let g = data(n, 52);
    let xs = permuted(&lens, &[1, 0, 2]);
    let xd = strided(miopenFloat, &lens, &xs);
    let (fd, wd) = (f32_tensor(&lens), f32_tensor(&[3]));
    let mut size = 1;
    ok(unsafe { miopenGetPReLUBackwardWorkspaceSize(h, xd, wd, &mut size) });
    assert_eq!(size, 0);
    let (xp, wp, gp, dxp, dwp) = (dev(&scatter(&x, &lens, &xs)), dev(&w), dev(&g), zeros::<f32>(n), zeros::<f32>(3));
    ok(unsafe { miopenPReLUBackward(h, null_mut(), 0, xd, xp, wd, wp, fd, gp, fd, dxp, wd, dwp) });
    let mut wdw = vec![0.0; 3];
    let wdx: Vec<f32> = (0..n)
        .map(|i| {
            let ch = (i / 5) % 3;
            if x[i] > 0.0 {
                g[i]
            } else {
                wdw[ch] += x[i] * g[i];
                w[ch] * g[i]
            }
        })
        .collect();
    close(&get(dxp, n), &wdx, 1e-6);
    close(&get(dwp, 3), &wdw, 1e-5);
    // A single weight.
    let (w1d, w1p, dw1p) = (f32_tensor(&[1]), dev(&[0.25f32]), zeros::<f32>(1));
    ok(unsafe { miopenPReLUBackward(h, null_mut(), 0, xd, xp, w1d, w1p, fd, gp, nil(), null_mut(), w1d, dw1p) });
    let s: f32 = (0..n).filter(|&i| x[i] <= 0.0).map(|i| x[i] * g[i]).sum();
    close(&get(dw1p, 1), &[s], 1e-5);
    // A weight neither 1 nor the channels long.
    assert_eq!(unsafe { miopenGetPReLUBackwardWorkspaceSize(h, xd, f32_tensor(&[2]), &mut size) }, BAD);
    for p in [xp, wp, gp, w1p] {
        free(p);
    }
}

#[test]
fn glu() {
    let Some(h) = handle() else { return };
    for dim in [0u32, 2] {
        let lens = [4, 3, 6];
        let mut half = lens;
        half[dim as usize] /= 2;
        let n = 72;
        let x = data(n, 60 + dim);
        let g = data(n / 2, 62 + dim);
        let (xd, hd) = (f32_tensor(&lens), f32_tensor(&half));
        let (xp, yp, gp, dxp) = (dev(&x), zeros::<f32>(n / 2), dev(&g), zeros::<f32>(n));
        ok(unsafe { miopenGLUForward(h, xd, xp, hd, yp, dim) });
        let sig = |v: f32| 1.0 / (1.0 + (-v).exp());
        // Element i of the half: its offsets in the first and second halves.
        let pos = |i: usize| -> (usize, usize) {
            let a = offset(i, &half, &permuted(&lens, &[0, 1, 2]));
            let step = half[dim as usize] * permuted(&lens, &[0, 1, 2])[dim as usize];
            (a, a + step)
        };
        let want: Vec<f32> = (0..n / 2)
            .map(|i| {
                let (a, b) = pos(i);
                x[a] * sig(x[b])
            })
            .collect();
        close(&get(yp, n / 2), &want, 1e-5);
        ok(unsafe { miopenGLUBackward(h, xd, xp, hd, gp, xd, dxp, dim) });
        let mut want = vec![0.0; n];
        for (i, gv) in g.iter().enumerate() {
            let (a, b) = pos(i);
            let s = sig(x[b]);
            want[a] = s * gv;
            want[b] = (1.0 - s) * s * gv * x[a];
        }
        close(&get(dxp, n), &want, 1e-5);
        free(xp);
        free(gp);
    }
}

#[test]
fn glu_bfloat16() {
    let Some(h) = handle() else { return };
    let x: Vec<f32> = to_bf16(&data(64, 65)).iter().map(|&b| num::from_bf16(b)).collect();
    let (xd, yd) = (tensor(miopenBFloat16, &[8, 8]), tensor(miopenBFloat16, &[4, 8]));
    let (xp, yp) = (dev(&to_bf16(&x)), zeros::<u16>(32));
    ok(unsafe { miopenGLUForward(h, xd, xp, yd, yp, 0) });
    let got: Vec<f32> = host::<u16>(yp, 32).iter().map(|&b| num::from_bf16(b)).collect();
    let want: Vec<f32> = (0..32).map(|i| x[i] / (1.0 + (-x[i + 32]).exp())).collect();
    close(&got, &want, 1e-2);
    free(xp);
}

#[test]
fn kthvalue() {
    let Some(h) = handle() else { return };
    let (rows, len, k) = (3, 37, 5);
    let mut x = data(rows * len, 70);
    x[3] = x[10]; // a tie
    // Stored transposed: dimension 1 strided.
    let lens = [rows, len];
    let xs = permuted(&lens, &[1, 0]);
    let xd = strided(miopenFloat, &lens, &xs);
    let (yd, id) = (f32_tensor(&[rows]), tensor(miopenInt64, &[rows]));
    let (xp, yp, ip) = (dev(&scatter(&x, &lens, &xs)), zeros::<f32>(rows), zeros::<u64>(rows));
    ok(unsafe { miopenKthvalueForward(h, xd, xp, yd, yp, id, ip.cast(), k, 1, false) });
    let (mut wv, mut wi) = (vec![], vec![]);
    for r in 0..rows {
        let row = &x[r * len..(r + 1) * len];
        let mut s = row.to_vec();
        s.sort_by(f32::total_cmp);
        let v = s[k - 1];
        wv.push(v);
        wi.push(row.iter().position(|&e| e == v).unwrap() as u64);
    }
    close(&get(yp, rows), &wv, 0.0);
    assert_eq!(host::<u64>(ip, rows), wi);

    // Half, keeping the dimension, along dimension 0.
    let xh = halves(&x);
    let (hd, yhd) = (tensor(miopenHalf, &[rows, len]), tensor(miopenHalf, &[1, len]));
    let ihd = tensor(miopenInt64, &[1, len]);
    let (xhp, yhp, ihp) = (dev(&xh), zeros::<u16>(len), zeros::<u64>(len));
    ok(unsafe { miopenKthvalueForward(h, hd, xhp, yhd, yhp, ihd, ihp.cast(), 2, 0, true) });
    let got = from_halves(&host::<u16>(yhp, len));
    for c in 0..len {
        let mut col: Vec<f32> = (0..rows).map(|r| num::from_f16(xh[r * len + c])).collect();
        col.sort_by(f32::total_cmp);
        assert_eq!(got[c], col[1], "column {c}");
    }
    free(ihp);
    // k past the dimension's length.
    assert_eq!(unsafe { miopenKthvalueForward(h, xd, xp, yd, yp, id, ip.cast(), len + 1, 1, false) }, BAD);
    free(xp);
    free(xhp);
}

#[test]
fn margin_losses() {
    let Some(h) = handle() else { return };
    use zlocm_dnn_sys::miopenLossReductionMode_t::*;
    // Soft margin loss over a strided {5, 7}.
    let lens = [5, 7];
    let n = 35;
    let x = data(n, 80);
    let t: Vec<f32> = data(n, 81).iter().map(|v| if *v > 0.0 { 1.0 } else { -1.0 }).collect();
    let xs = permuted(&lens, &[1, 0]);
    let xd = strided(miopenFloat, &lens, &xs);
    let (td, od) = (f32_tensor(&lens), f32_tensor(&[1]));
    let (xp, tp) = (dev(&scatter(&x, &lens, &xs)), dev(&t));
    let l: Vec<f32> = (0..n).map(|i| (1.0 + (-x[i] * t[i]).exp()).ln()).collect();
    let mut size = 0;
    ok(unsafe { miopenGetSoftMarginLossForwardWorkspaceSize(h, xd, td, td, MIOPEN_LOSS_REDUCTION_NONE, &mut size) });
    assert_eq!(size, 0);
    let yp = zeros::<f32>(n);
    ok(unsafe { miopenSoftMarginLossForward(h, xd, xp, td, tp, td, yp, MIOPEN_LOSS_REDUCTION_NONE, null_mut(), 0) });
    close(&get(yp, n), &l, 1e-5);
    for (red, scale) in [(MIOPEN_LOSS_REDUCTION_SUM, 1.0), (MIOPEN_LOSS_REDUCTION_MEAN, 1.0 / n as f32)] {
        ok(unsafe { miopenGetSoftMarginLossForwardWorkspaceSize(h, xd, td, od, red, &mut size) });
        assert!(size > 0);
        let (ws, yp) = (zeros::<u8>(size), zeros::<f32>(1));
        ok(unsafe { miopenSoftMarginLossForward(h, xd, xp, td, tp, od, yp, red, ws, size) });
        close(&get(yp, 1), &[l.iter().sum::<f32>() * scale], 1e-5);
        // Too small a workspace.
        assert_eq!(unsafe { miopenSoftMarginLossForward(h, xd, xp, td, tp, od, yp, red, ws, size - 1) }, BAD);
        free(ws);
    }
    // Backward, mean reduction with a one-element output gradient and with a full one.
    let g = data(n, 82);
    let (gp, g1p, dxp) = (dev(&g), dev(&[0.5f32]), zeros::<f32>(n));
    ok(unsafe { miopenSoftMarginLossBackward(h, xd, xp, td, tp, td, gp, td, dxp, MIOPEN_LOSS_REDUCTION_NONE) });
    let d = |i: usize, gv: f32| -t[i] / ((x[i] * t[i]).exp() + 1.0) * gv;
    close(&peek::<f32>(dxp, n), &(0..n).map(|i| d(i, g[i])).collect::<Vec<_>>(), 1e-5);
    ok(unsafe { miopenSoftMarginLossBackward(h, xd, xp, td, tp, od, g1p, td, dxp, MIOPEN_LOSS_REDUCTION_MEAN) });
    close(&get(dxp, n), &(0..n).map(|i| d(i, 0.5) / n as f32).collect::<Vec<_>>(), 1e-5);

    // Multi-margin loss over {6, 4}, p 1 and 2, a target out of range.
    let (nn, c) = (6, 4);
    let inp = data(nn * c, 83);
    let w: Vec<f32> = data(c, 84).iter().map(|v| v + 1.5).collect();
    let tg: [i64; 6] = [0, 3, 2, 1, 7, 3];
    let (id, tdd, wd) = (f32_tensor(&[nn, c]), tensor(miopenInt64, &[nn]), f32_tensor(&[c]));
    let (ip, tgp, wp) = (dev(&inp), dev(&tg), dev(&w));
    let margin = 0.7;
    for p in [1i64, 2] {
        let per: Vec<f32> = (0..nn)
            .map(|i| {
                let y = tg[i] as usize;
                if y >= c {
                    return 0.0;
                }
                (0..c)
                    .filter(|&k| k != y)
                    .map(|k| {
                        let v = (margin - inp[i * c + y] + inp[i * c + k]).max(0.0);
                        w[y] * if p == 2 { v * v } else { v }
                    })
                    .sum::<f32>()
                    / c as f32
            })
            .collect();
        let (ond, op) = (f32_tensor(&[nn]), zeros::<f32>(nn));
        ok(unsafe {
            miopenGetMultiMarginLossForwardWorkspaceSize(
                h,
                id,
                tdd,
                wd,
                ond,
                p,
                margin,
                MIOPEN_LOSS_REDUCTION_NONE,
                &mut size,
            )
        });
        assert_eq!(size, 0);
        ok(unsafe {
            miopenMultiMarginLossForward(
                h,
                id,
                ip,
                tdd,
                tgp.cast_const(),
                wd,
                wp,
                ond,
                op,
                p,
                margin,
                MIOPEN_LOSS_REDUCTION_NONE,
                null_mut(),
                0,
            )
        });
        close(&get(op, nn), &per, 1e-5);
        ok(unsafe {
            miopenGetMultiMarginLossForwardWorkspaceSize(
                h,
                id,
                tdd,
                wd,
                od,
                p,
                margin,
                MIOPEN_LOSS_REDUCTION_MEAN,
                &mut size,
            )
        });
        let (ws, op) = (zeros::<u8>(size), zeros::<f32>(1));
        ok(unsafe {
            miopenMultiMarginLossForward(
                h,
                id,
                ip,
                tdd,
                tgp.cast_const(),
                wd,
                wp,
                od,
                op,
                p,
                margin,
                MIOPEN_LOSS_REDUCTION_MEAN,
                ws,
                size,
            )
        });
        close(&get(op, 1), &[per.iter().sum::<f32>() / nn as f32], 1e-5);
        free(ws);
    }
    assert_eq!(
        unsafe {
            miopenGetMultiMarginLossForwardWorkspaceSize(
                h,
                id,
                tdd,
                wd,
                od,
                3,
                margin,
                MIOPEN_LOSS_REDUCTION_SUM,
                &mut size,
            )
        },
        BAD
    );
    for p in [xp, tp, gp, g1p, ip, tgp, wp] {
        free(p);
    }
}

#[test]
fn reductions() {
    let Some(h) = handle() else { return };
    use zlocm_dnn_sys::miopenReduceCalculationNanPropagation_t::*;
    use zlocm_dnn_sys::miopenReduceCalculationOp_t::*;
    use zlocm_dnn_sys::miopenReduceExtremeOp_t::*;
    let lens = [3, 5, 4];
    let n = 60;
    let mut x: Vec<f32> = data(n, 90).iter().map(|v| v + 1.0).collect();
    x[7] = f32::NAN;
    let xs = permuted(&lens, &[2, 0, 1]);
    let xd = strided(miopenFloat, &lens, &xs);
    let xp = dev(&scatter(&x, &lens, &xs));
    let yd = f32_tensor(&[3, 4]);
    let mut size = 9;
    ok(unsafe { miopenGetReduceCalculationWorkspaceSize(h, xd, 1, MIOPEN_REDUCE_CALCULATION_SUM, yd, &mut size) });
    assert_eq!(size, 0);
    let col = |a: usize, b: usize| (0..5).map(move |k| (a * 5 + k) * 4 + b);
    for (op, nan) in [
        (MIOPEN_REDUCE_CALCULATION_SUM, MIOPEN_REDUCE_CALCULATION_NOT_PROPAGATE_NAN),
        (MIOPEN_REDUCE_CALCULATION_PROD, MIOPEN_REDUCE_CALCULATION_NOT_PROPAGATE_NAN),
        (MIOPEN_REDUCE_CALCULATION_SUM, MIOPEN_REDUCE_CALCULATION_PROPAGATE_NAN),
    ] {
        let yp = zeros::<f32>(12);
        ok(unsafe { miopenReduceCalculationForward(h, nan, null_mut(), 0, xd, xp, 1, op, yd, yp) });
        let got = get(yp, 12);
        for a in 0..3 {
            for b in 0..4 {
                let vals = col(a, b).map(|e| if x[e].is_nan() && nan == 0 { 0.0 } else { x[e] });
                let want = if op == MIOPEN_REDUCE_CALCULATION_SUM { vals.sum::<f32>() } else { vals.product() };
                let g = got[a * 4 + b];
                assert!(g == want || (g - want).abs() <= 1e-5 * want.abs().max(1.0) || (g.is_nan() && want.is_nan()));
            }
        }
    }
    assert_eq!(
        unsafe {
            miopenReduceCalculationForward(h, 0, null_mut(), 0, xd, xp, 3, MIOPEN_REDUCE_CALCULATION_SUM, yd, xp)
        },
        BAD
    );
    // Extremes on a NaN-free copy.
    x[7] = 0.5;
    let xp2 = dev(&x);
    let fd = f32_tensor(&lens);
    let idd = tensor(miopenInt32, &[3, 4]);
    for op in [
        MIOPEN_REDUCE_EXTREME_ARGMIN,
        MIOPEN_REDUCE_EXTREME_ARGMAX,
        MIOPEN_REDUCE_EXTREME_MIN,
        MIOPEN_REDUCE_EXTREME_MAX,
    ] {
        let (yp, ip) = (zeros::<f32>(12), zeros::<i32>(12));
        let ypass = if op <= MIOPEN_REDUCE_EXTREME_ARGMAX { null_mut() } else { yp };
        ok(unsafe { miopenReduceExtremeForward(h, fd, xp2, 1, op, yd, ypass, idd, ip) });
        let (gy, gi) = (get(yp, 12), host::<i32>(ip, 12));
        for a in 0..3 {
            for b in 0..4 {
                let vals: Vec<f32> = col(a, b).map(|e| x[e]).collect();
                let mut best = 0;
                for k in 1..5 {
                    let better = if op == MIOPEN_REDUCE_EXTREME_ARGMAX || op == MIOPEN_REDUCE_EXTREME_MAX {
                        vals[best] < vals[k]
                    } else {
                        vals[best] > vals[k]
                    };
                    if better {
                        best = k;
                    }
                }
                assert_eq!(gi[a * 4 + b], best as i32);
                if op > MIOPEN_REDUCE_EXTREME_ARGMAX {
                    assert_eq!(gy[a * 4 + b], vals[best]);
                }
            }
        }
    }
    free(xp);
    free(xp2);
}

/// Adam's settings for the CPU reference.
#[derive(Clone, Copy)]
struct Opt {
    lr: f32,
    b1: f32,
    b2: f32,
    wd: f32,
    eps: f32,
    amsgrad: bool,
    maximize: bool,
    adamw: bool,
}

/// One Adam step on the CPU: (param, m, v, vmax).
fn adam_ref(p: &[f32], g: &[f32], m: &[f32], v: &[f32], vm: &[f32], step: u32, o: Opt) -> [Vec<f32>; 4] {
    let (bc1, bc2) = (1.0 - o.b1.powi(step as i32), 1.0 - o.b2.powi(step as i32));
    let mut out = [p.to_vec(), m.to_vec(), v.to_vec(), vm.to_vec()];
    for i in 0..p.len() {
        let mut gr = if o.maximize { -g[i] } else { g[i] };
        let mut pv = p[i];
        if o.wd != 0.0 {
            if o.adamw {
                pv -= o.lr * o.wd * pv;
            } else {
                gr += pv * o.wd;
            }
        }
        let mv = m[i] * o.b1 + gr * (1.0 - o.b1);
        let vv = v[i] * o.b2 + gr * gr * (1.0 - o.b2);
        let denom = if o.amsgrad {
            out[3][i] = vm[i].max(vv);
            out[3][i].sqrt() / bc2.sqrt() + o.eps
        } else {
            vv.sqrt() / bc2.sqrt() + o.eps
        };
        out[0][i] = pv - (o.lr / bc1) * mv / denom;
        out[1][i] = mv;
        out[2][i] = vv;
    }
    out
}

#[test]
fn fused_adam() {
    let Some(h) = handle() else { return };
    let n = 1000;
    let p = data(n, 100);
    let g = data(n, 101);
    let m = data(n, 102);
    let v: Vec<f32> = data(n, 103).iter().map(|x| x.abs() * 0.1).collect();
    let vm: Vec<f32> = data(n, 104).iter().map(|x| x.abs() * 0.1).collect();
    let d = f32_tensor(&[n]);
    for o in [
        Opt { lr: 1e-2, b1: 0.9, b2: 0.999, wd: 0.0, eps: 1e-8, amsgrad: false, maximize: false, adamw: false },
        Opt { lr: 1e-2, b1: 0.9, b2: 0.99, wd: 0.1, eps: 1e-8, amsgrad: true, maximize: true, adamw: false },
        Opt { lr: 1e-3, b1: 0.8, b2: 0.99, wd: 0.05, eps: 1e-6, amsgrad: false, maximize: false, adamw: true },
    ] {
        let (pp, gp, mp, vp, vmp) = (dev(&p), dev(&g), dev(&m), dev(&v), dev(&vm));
        ok(unsafe {
            miopenFusedAdam(
                h,
                d,
                pp,
                d,
                gp,
                d,
                mp,
                d,
                vp,
                if o.amsgrad { d } else { nil() },
                vmp,
                nil(),
                null_mut(),
                3,
                o.lr,
                o.b1,
                o.b2,
                o.wd,
                o.eps,
                o.amsgrad,
                o.maximize,
                o.adamw,
                nil(),
                null(),
                nil(),
                null(),
            )
        });
        let want = adam_ref(&p, &g, &m, &v, &vm, 3, o);
        close(&get(pp, n), &want[0], 1e-5);
        close(&get(mp, n), &want[1], 1e-6);
        close(&get(vp, n), &want[2], 1e-6);
        close(&get(vmp, n), &want[3], 1e-6);
        free(gp);
    }
    // amsgrad without max_exp_avg_sq.
    let o = Opt { lr: 1e-2, b1: 0.9, b2: 0.999, wd: 0.0, eps: 1e-8, amsgrad: true, maximize: false, adamw: false };
    let pp = dev(&p);
    assert_eq!(
        unsafe {
            miopenFusedAdam(
                h,
                d,
                pp,
                d,
                pp,
                d,
                pp,
                d,
                pp,
                nil(),
                null_mut(),
                nil(),
                null_mut(),
                1,
                o.lr,
                o.b1,
                o.b2,
                0.0,
                o.eps,
                true,
                false,
                false,
                nil(),
                null(),
                nil(),
                null(),
            )
        },
        BAD
    );
    free(pp);

    // Mixed precision with output: half gradients scaled by 8, a device step, a half copy of the parameters.
    let o = Opt { lr: 1e-2, b1: 0.9, b2: 0.999, wd: 0.01, eps: 1e-8, amsgrad: false, maximize: false, adamw: true };
    let gs: Vec<f32> = rh(&g.iter().map(|x| x * 8.0).collect::<Vec<_>>());
    let gh = halves(&gs);
    let hd = tensor(miopenHalf, &[n]);
    let (sd, fd) = (tensor(miopenInt32, &[1]), tensor(miopenInt8, &[1]));
    for inf in [false, true] {
        let (pi, po, p16, gp) = (dev(&p), zeros::<f32>(n), zeros::<u16>(n), dev(&gh));
        let (mi, mo, vi, vo) = (dev(&m), zeros::<f32>(n), dev(&v), zeros::<f32>(n));
        let (si, so, sc, fi) = (dev(&[4i32]), zeros::<i32>(1), dev(&[8i32]), dev(&[u8::from(inf)]));
        ok(unsafe {
            miopenFusedAdamWithOutput(
                h,
                d,
                pi,
                d,
                po,
                hd,
                p16,
                hd,
                gp,
                d,
                mi,
                d,
                mo,
                d,
                vi,
                d,
                vo,
                nil(),
                null_mut(),
                nil(),
                null_mut(),
                sd,
                si,
                sd,
                so,
                0,
                o.lr,
                o.b1,
                o.b2,
                o.wd,
                o.eps,
                false,
                false,
                true,
                sd,
                sc,
                fd,
                fi,
            )
        });
        let gr: Vec<f32> = gs.iter().map(|x| x / 8.0).collect();
        let want = if inf { [p.clone(), m.clone(), v.clone(), vec![]] } else { adam_ref(&p, &gr, &m, &v, &vm, 5, o) };
        close(&get(po, n), &want[0], 1e-5);
        close(&from_halves(&host::<u16>(p16, n)), &rh(&want[0]), 1e-3);
        close(&get(mo, n), &want[1], 1e-6);
        close(&get(vo, n), &want[2], 1e-6);
        assert_eq!(host::<i32>(so, 1), [if inf { 4 } else { 5 }]);
        assert_eq!(host::<i32>(si, 1), [4]);
        for q in [pi, gp, mi, vi, sc, fi] {
            free(q);
        }
    }
}

#[test]
fn transformers_adam_w() {
    let Some(h) = handle() else { return };
    let n = 777;
    let p = data(n, 110);
    let g = data(n, 111);
    let m = data(n, 112);
    let v: Vec<f32> = data(n, 113).iter().map(|x| x.abs() * 0.1).collect();
    let d = f32_tensor(&[n]);
    let (lr, b1, b2, wd, eps) = (1e-2f32, 0.9f32, 0.99f32, 0.02f32, 1e-6f32);
    let reference = |step: u32, step_size: f32, correct: bool| -> [Vec<f32>; 3] {
        let ss = if step_size >= 0.0 {
            step_size
        } else if correct {
            lr * (1.0 - b2.powi(step as i32)).sqrt() / (1.0 - b1.powi(step as i32))
        } else {
            lr
        };
        let mut out = [p.clone(), m.clone(), v.clone()];
        for i in 0..n {
            let mv = m[i] * b1 + g[i] * (1.0 - b1);
            let vv = v[i] * b2 + g[i] * g[i] * (1.0 - b2);
            let mut pv = p[i] - ss * mv / (vv.sqrt() + eps);
            pv -= pv * lr * wd;
            out[0][i] = pv;
            out[1][i] = mv;
            out[2][i] = vv;
        }
        out
    };
    for correct in [true, false] {
        let (pp, gp, mp, vp) = (dev(&p), dev(&g), dev(&m), dev(&v));
        ok(unsafe {
            miopenTransformersAdamW(
                h,
                d,
                pp,
                d,
                gp,
                d,
                mp,
                d,
                vp,
                nil(),
                null_mut(),
                4,
                lr,
                b1,
                b2,
                wd,
                eps,
                correct,
                nil(),
                null(),
                nil(),
                null(),
            )
        });
        let want = reference(4, -1.0, correct);
        close(&get(pp, n), &want[0], 1e-5);
        close(&get(mp, n), &want[1], 1e-6);
        close(&get(vp, n), &want[2], 1e-6);
        free(gp);
    }
    // With output, an explicit step size and a device step (2 -> step 3, counter 3).
    let sd = tensor(miopenInt32, &[1]);
    let (pi, po, gp, mi, mo, vi, vo) =
        (dev(&p), zeros::<f32>(n), dev(&g), dev(&m), zeros::<f32>(n), dev(&v), zeros::<f32>(n));
    let (si, so) = (dev(&[2i32]), zeros::<i32>(1));
    ok(unsafe {
        miopenTransformersAdamWWithOutput(
            h,
            d,
            pi,
            d,
            po,
            nil(),
            null_mut(),
            d,
            gp,
            d,
            mi,
            d,
            mo,
            d,
            vi,
            d,
            vo,
            sd,
            si,
            sd,
            so,
            0,
            lr,
            b1,
            b2,
            wd,
            eps,
            5e-3,
            true,
            nil(),
            null(),
            nil(),
            null(),
        )
    });
    let want = reference(3, 5e-3, true);
    close(&get(po, n), &want[0], 1e-5);
    close(&get(mo, n), &want[1], 1e-6);
    assert_eq!(host::<i32>(so, 1), [3]);
    // The device step, computed step size.
    let (po2, so2, mo2, vo2) = (zeros::<f32>(n), zeros::<i32>(1), zeros::<f32>(n), zeros::<f32>(n));
    ok(unsafe {
        miopenTransformersAdamWWithOutput(
            h,
            d,
            pi,
            d,
            po2,
            nil(),
            null_mut(),
            d,
            gp,
            d,
            mi,
            d,
            mo2,
            d,
            vi,
            d,
            vo2,
            sd,
            si,
            sd,
            so2,
            0,
            lr,
            b1,
            b2,
            wd,
            eps,
            -1.0,
            true,
            nil(),
            null(),
            nil(),
            null(),
        )
    });
    close(&get(po2, n), &reference(3, -1.0, true)[0], 1e-5);
    for q in [so2, mo2, vo2] {
        free(q);
    }
    // A bfloat16 parameter is refused.
    let bd = tensor(miopenBFloat16, &[n]);
    let bp = dev(&to_bf16(&p));
    assert_eq!(
        unsafe {
            miopenTransformersAdamW(
                h,
                bd,
                bp,
                bd,
                bp,
                bd,
                bp,
                bd,
                bp,
                nil(),
                null_mut(),
                1,
                lr,
                b1,
                b2,
                wd,
                eps,
                true,
                nil(),
                null(),
                nil(),
                null(),
            )
        },
        BAD
    );
    for q in [pi, gp, mi, vi, vo, si, bp] {
        free(q);
    }
}
