//! zlocm-dnn (`newops`): MIOpen's newer operations (layer, T5 and group normalization, concatenation, getitem's
//! backward pass, rotary embedding, PReLU's backward pass, GLU, k-th value, margin losses, sum/product and extreme
//! reductions, fused Adam) on the GPU against CPU references, with strided inputs, workspace queries and refusals.
//! The normalizations, concatenation, getitem, rotary embedding, PReLU, GLU, k-th value, the margin losses and Adam
//! match to the bit CPU ports of MIOpen's (and Composable Kernel's) algorithms and arithmetic in their order, with
//! AMD's device math (`common/ocml.rs` and the double functions below) where MIOpen's HIP kernels call it; getitem's
//! atomic additions only where their order cannot change the sum. Fails without a CUDA device or cuDNN.

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dnn.rs"]
mod dnn;
#[path = "common/num.rs"]
mod num;
#[path = "common/ocml.rs"]
mod ocml;

use dnn::*;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use zlocm_dnn::*;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenNormMode_t::*;

const BAD: u32 = miopenStatus_t::miopenStatusBadParm;
/// MIOpen's status for a problem none of its solvers applies to ("No solver found").
const NO_SOLVER: u32 = miopenStatus_t::miopenStatusNotImplemented;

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

/// Asserts `got` equals `want` bit for bit.
#[track_caller]
fn same(got: &[f32], want: &[f32]) {
    assert_eq!(got.len(), want.len(), "lengths");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert_eq!(g.to_bits(), w.to_bits(), "element {i}: got {g}, want {w}");
    }
}

/// Asserts `got` equals `want` bit for bit (doubles).
#[track_caller]
fn same64(got: &[f64], want: &[f64]) {
    assert_eq!(got.len(), want.len(), "lengths");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert_eq!(g.to_bits(), w.to_bits(), "element {i}: got {g}, want {w}");
    }
}

/// `v` rounded to halves to nearest, as the kernels store them.
fn to_halves(v: &[f32]) -> Vec<u16> {
    v.iter().map(|&x| ocml::f2h(x)).collect()
}

/// MIOpen's `rsqrt` of a float: ocml's rsqrt of the double, rounded back.
fn rsqrt_acc(v: f32) -> f32 {
    ocml::rsqrt_f64(v.into()) as f32
}

/// MIOpen's bias correction 1 - pow(beta, step), in double.
fn bias_correction(beta: f32, step: u32) -> f64 {
    1.0 - ocml::pow_f64(beta.into(), step.into())
}

/// MIOpen's halving tree over its LOCAL_SIZE slots `l` (kernels/MIOpenLayerNorm.cpp:89-97 and the other
/// normalizations): for i = len / 2 down to 1, slot j += slot j + i for j < i; slot 0.
fn tree(mut l: Vec<f32>) -> f32 {
    let mut i = l.len() / 2;
    while i > 0 {
        for j in 0..i {
            l[j] += l[j + i];
        }
        i /= 2;
    }
    l[0]
}

/// A normalization kernel's sum over `n` items: thread t of `local` folds `term` over items t, t + local, ...
/// from 0, then `tree`.
fn lane_sum(n: usize, local: usize, term: impl Fn(f32, usize) -> f32) -> f32 {
    tree((0..local).map(|t| (t..n).step_by(local).fold(0.0, &term)).collect())
}

/// MIOpen's layer normalization (LayernormFwd, AddLayernormFwdContiguous; GroupNormFwdContiguous with `local`
/// 1024) of rows of `inner`: sums of x and of x x (unfused), mean, var = fma(-mean, mean, sum(x x) / n), rstd,
/// y = fma((x - mean) rstd, weight, bias), `wb` giving weight and bias of an element: (y, mean, rstd).
fn norm_ref(
    x: &[f32],
    inner: usize,
    local: usize,
    eps: f32,
    wb: &dyn Fn(usize) -> (f32, f32),
) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
    let (mut y, mut ms, mut rs) = (vec![0.0; x.len()], vec![], vec![]);
    let n = inner as f32;
    for (r, row) in x.chunks(inner).enumerate() {
        let m = lane_sum(inner, local, |s, i| s + row[i]) / n;
        let q = lane_sum(inner, local, |q, i| q + row[i] * row[i]);
        let rstd = rsqrt_acc((-m).mul_add(m, q / n) + eps);
        for (i, v) in row.iter().enumerate() {
            let (wv, bv) = wb(r * inner + i);
            y[r * inner + i] = ((v - m) * rstd).mul_add(wv, bv);
        }
        ms.push(m);
        rs.push(rstd);
    }
    (y, ms, rs)
}

/// `norm_ref` of layer normalization, with weight and bias by an element's place in the row (else 1 and 0).
fn ln_ref(x: &[f32], inner: usize, w: Option<(&[f32], &[f32])>, eps: f32) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
    norm_ref(x, inner, 256, eps, &|e| w.map_or((1.0, 0.0), |(w, b)| (w[e % inner], b[e % inner])))
}

/// Composable Kernel's layer normalization as MIOpen runs it (kernels/new_norm.cu `ck_ln_fwd`): 64 threads a row,
/// a Welford update per element, the threads merged in a halving tree, rstd = 1 / v_sqrt_f32(var + eps),
/// y = fma((x - mean) rstd, w, b), or (x - mean) rstd without `w`: (y, mean, rstd).
fn ck_ref(x: &[f32], inner: usize, w: Option<(&[f32], &[f32])>, eps: f32) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
    let (mut y, mut ms, mut rs) = (vec![0.0; x.len()], vec![], vec![]);
    for (r, row) in x.chunks(inner).enumerate() {
        let mut l: Vec<(f32, f32, i32)> = (0..64)
            .map(|t| {
                (t..inner).step_by(64).fold((0.0, 0.0, 0), |(m, v, c), i| {
                    let (xv, c) = (row[i], c + 1);
                    if xv.is_nan() {
                        return (xv, xv, c);
                    }
                    let d = xv - m;
                    let m = m + d / c as f32;
                    (m, d.mul_add(xv - m, v), c)
                })
            })
            .collect();
        let mut o = 32;
        while o > 0 {
            for t in 0..o {
                let ((ma, va, ca), (mb, vb, cb)) = (l[t], l[t + o]);
                let c = ca + cb;
                let q = if c == 0 { 0.0 } else { cb as f32 / c as f32 };
                let d = mb - ma;
                l[t] = (d.mul_add(q, ma), va + (d * d * ca as f32).mul_add(q, vb), c);
            }
            o /= 2;
        }
        let (m, v, c) = l[0];
        let rstd = 1.0 / ocml::v_sqrt_f32(v / c as f32 + eps);
        for (i, xv) in row.iter().enumerate() {
            let d = (xv - m) * rstd;
            y[r * inner + i] = w.map_or(d, |(w, b)| d.mul_add(w[i], b[i]));
        }
        ms.push(m);
        rs.push(rstd);
    }
    (y, ms, rs)
}

/// MIOpen's weight and bias gradients over rows of `inner` in order (rstd and mean by row): with `split` p,
/// LayernormBwdWeightBiasParallel's partial sums of rows i, i + p, ... (dy rstd (x - mean) unfused) rounded to
/// float, then LayernormBwdReduceSum's sums of them; else LayernormBwdWeightBias's sums, with `fused`
/// (STRIDE, g, f) the dw term of row r fused when r / STRIDE >= g and r % STRIDE < f. Without `mean`, T5's dw
/// (fma(rstd, dy x, sum)) and no db: (dw, db).
fn wb_ref(
    x: &[f32],
    dy: &[f32],
    mean: Option<&[f32]>,
    rstd: &[f32],
    inner: usize,
    split: usize,
    (stride, from, fused): (usize, usize, usize),
) -> [Vec<f32>; 2] {
    let rows = x.len() / inner;
    let dw_term = |s: f32, o: usize, e: usize, fused: bool| match mean {
        Some(m) if fused => (x[e] - m[o]).mul_add(rstd[o] * dy[e], s),
        Some(m) => s + rstd[o] * dy[e] * (x[e] - m[o]),
        None => rstd[o].mul_add(dy[e] * x[e], s),
    };
    let col = |i: usize, rows: &mut dyn Iterator<Item = usize>, fused: &dyn Fn(usize) -> bool| {
        rows.fold((0f32, 0f32), |(sw, sb), o| (dw_term(sw, o, o * inner + i, fused(o)), sb + dy[o * inner + i]))
    };
    let sums: Vec<(f32, f32)> = if split == 0 {
        let fused = |o: usize| o / stride >= from && o % stride < fused;
        (0..inner).map(|i| col(i, &mut (0..rows), &fused)).collect()
    } else {
        let parts: Vec<Vec<(f32, f32)>> = (0..split)
            .map(|p| (0..inner).map(|i| col(i, &mut (p..rows).step_by(split), &|_| false)).collect())
            .collect();
        (0..inner).map(|i| parts.iter().fold((0.0, 0.0), |(w, b), part| (w + part[i].0, b + part[i].1))).collect()
    };
    [sums.iter().map(|s| s.0).collect(), sums.iter().map(|s| s.1).collect()]
}

/// MIOpen's layer normalization gradients (LayernormBwd, then `wb_ref`) over rows of `inner`: sums of dy w and
/// dy w x (unfused) through the tree, a = rstd^3 (1 / n) fma(-sum(dy w), mean, sum(dy w x)),
/// b = fma(rstd sum(dy w), 1 / n, -(a mean)), dx = rstd dy w - a x - b: (dx, dw, db).
fn ln_bwd_ref(x: &[f32], dy: &[f32], w: &[f32], mean: &[f32], rstd: &[f32], inner: usize) -> [Vec<f32>; 3] {
    let mut dx = vec![0.0; x.len()];
    let scale = 1.0 / inner as f32;
    let rows = x.len() / inner;
    for r in 0..rows {
        let (m, rs) = (mean[r], rstd[r]);
        let e = |i: usize| r * inner + i;
        let s1 = lane_sum(inner, 256, |s, i| s + dy[e(i)] * w[i]);
        let s2 = lane_sum(inner, 256, |s, i| s + dy[e(i)] * w[i] * x[e(i)]);
        let a = rs * rs * rs * scale * (-s1).mul_add(m, s2);
        let bb = (rs * s1).mul_add(scale, -(a * m));
        for i in 0..inner {
            dx[e(i)] = rs * dy[e(i)] * w[i] - a * x[e(i)] - bb;
        }
    }
    let [dw, db] = wb_ref(x, dy, Some(mean), rstd, inner, miopen_split(inner, rows), (1, 0, usize::from(rows <= 32)));
    [dx, dw, db]
}

/// miopenLayerNormForward with weight and bias, mean and rstd: the status.
#[allow(clippy::too_many_arguments)]
fn ln_fwd(
    h: miopenHandle_t,
    [xd, wd, bd, yd, md]: [miopenTensorDescriptor_t; 5],
    [xp, wp, bp, yp, mp, rp]: [*mut c_void; 6],
    dim: i32,
) -> u32 {
    unsafe { miopenLayerNormForward(h, MIOPEN_WEIGHT_BIAS, xd, xp, wd, wp, bd, bp, 1e-5, dim, yd, yp, md, mp, md, rp) }
}

/// miopenLayerNormBackward with weight, all outputs: the status.
fn ln_bwd(
    h: miopenHandle_t,
    [dyd, xd, wd, md, rd, dxd]: [miopenTensorDescriptor_t; 6],
    [dyp, xp, wp, mp, rp, dxp, dwp, dbp]: [*mut c_void; 8],
    dim: i32,
) -> u32 {
    unsafe {
        miopenLayerNormBackward(
            h,
            MIOPEN_WEIGHT_BIAS,
            null_mut(),
            0,
            dyd,
            dyp,
            xd,
            xp,
            wd,
            wp,
            md,
            mp,
            rd,
            rp,
            dim,
            dxd,
            dxp,
            wd,
            dwp,
            wd,
            dbp,
        )
    }
}

/// Layer normalization forward and backward. A packed x whose memory order mixes the normalized dimensions with the
/// rows (no layout for 3 dimensions) is read by its own strides, its rows the logical ones; MIOpen's kernels read
/// its memory as the row-major tensor of its lengths, normalizing rows of unrelated elements.
#[test]
fn layer_norm_forward_and_backward() {
    let Some(h) = handle() else { return };
    let lens = [3, 4, 5];
    let (n, inner) = (60, 20);
    let x = data(n, 1);
    let w: Vec<f32> = data(inner, 2).iter().map(|v| v + 1.0).collect();
    let b = data(inner, 3);
    let eps = 1e-5;
    // x permuted in memory, dimension 2 outermost.
    let xs = permuted(&lens, &[2, 0, 1]);
    let xd = strided(miopenFloat, &lens, &xs);
    let xm = scatter(&x, &lens, &xs);
    let xp = dev(&xm);
    let yd = f32_tensor(&lens);
    let (wd, bd, md) = (f32_tensor(&[inner]), f32_tensor(&[inner]), f32_tensor(&[3, 1]));
    let (wp, bp) = (dev(&w), dev(&b));
    let (yp, mp, rp) = (zeros::<f32>(n), zeros::<f32>(3), zeros::<f32>(3));
    ok(ln_fwd(h, [xd, wd, bd, yd, md], [xp, wp, bp, yp, mp, rp], 1));
    let (wy, wm, wr) = ln_ref(&x, inner, Some((&w, &b)), eps);
    same(&peek::<f32>(yp, n), &wy);
    same(&peek::<f32>(mp, 3), &wm);
    same(&peek::<f32>(rp, 3), &wr);

    // Without affine, mean and rstd not written: their descriptors are still required.
    let y2 = zeros::<f32>(n);
    let fwd_plain = |wd, md| unsafe {
        miopenLayerNormForward(
            h,
            MIOPEN_ELEMENTWISE_AFFINE,
            xd,
            xp,
            wd,
            null(),
            wd,
            null(),
            eps,
            1,
            yd,
            y2,
            md,
            null_mut(),
            md,
            null_mut(),
        )
    };
    ok(fwd_plain(wd, md));
    same(&peek::<f32>(y2, n), &ln_ref(&x, inner, None, eps).0);
    assert_eq!(fwd_plain(nil(), md), BAD);
    assert_eq!(fwd_plain(wd, nil()), BAD);
    free(y2);

    // Backward, x read as in the forward pass.
    let dy = data(n, 4);
    let mut size = 7;
    ok(unsafe {
        miopenGetLayerNormBackwardWorkspaceSize(h, MIOPEN_WEIGHT_BIAS, yd, xd, wd, md, md, 1, yd, wd, bd, &mut size)
    });
    assert_eq!(size, 0);
    let (dyp, dxp, dwp, dbp) = (dev(&dy), zeros::<f32>(n), zeros::<f32>(inner), zeros::<f32>(inner));
    ok(ln_bwd(h, [yd, xd, wd, md, md, yd], [dyp, xp, wp, mp, rp, dxp, dwp, dbp], 1));
    let [wdx, wdw, wdb] = ln_bwd_ref(&x, &dy, &w, &wm, &wr, inner);
    same(&get(dxp, n), &wdx);
    same(&get(dwp, inner), &wdw);
    same(&get(dbp, inner), &wdb);

    // A normalized dimension past the tensor's is refused.
    assert_eq!(ln_fwd(h, [xd, wd, bd, yd, md], [xp, wp, bp, yp, mp, rp], 4), NO_SOLVER);
    // Mismatched x and y types are refused.
    let hd = tensor(miopenHalf, &lens);
    assert_eq!(ln_fwd(h, [xd, wd, bd, hd, md], [xp, wp, bp, yp, mp, rp], 1), NO_SOLVER);
    // Nine dimensions (MIOpen has no limit): 12 rows of 5, mean and rstd not written.
    let l9 = [1, 3, 1, 2, 1, 2, 1, 1, 5];
    let (x9, w9, m9) = (f32_tensor(&l9), f32_tensor(&[5]), f32_tensor(&[12]));
    let (w5, b5) = (dev(&w[..5]), dev(&b[..5]));
    ok(ln_fwd(h, [x9, w9, w9, x9, m9], [xp, w5, b5, yp, null_mut(), null_mut()], 7));
    let (wy, _, _) = ln_ref(&xm, 5, Some((&w[..5], &b[..5])), eps);
    same(&peek::<f32>(yp, n), &wy);
    free(w5);
    free(b5);
    for p in [xp, yp, wp, bp, mp, rp, dyp] {
        free(p);
    }
}

/// What MIOpen's layer-normalization solvers refuse ("No solver found"): a tensor of the checked set not packed,
/// mismatched types or lengths of x and y (dy and dx), a normalized dimension out of range (not for T5); types
/// other than half, float and bfloat16 fail to build (UnknownError). x2 and the backward mean are not checked; the
/// workspace queries answer 0 either way.
#[test]
fn layer_norm_refusals() {
    let Some(h) = handle() else { return };
    let lens = [4, 6];
    let n = 24;
    let p = |k| dev(&data(k, 30));
    let (x, w, b, y, m, r, dy, dx, dw, db) = (p(n), p(6), p(6), p(n), p(4), p(4), p(n), p(n), p(6), p(6));
    let xd = f32_tensor(&lens);
    let (wd, md) = (f32_tensor(&[6]), f32_tensor(&[4]));
    // Unpacked: a gap after each row.
    let gap = strided(miopenFloat, &lens, &[8, 1]);
    let wgap = strided(miopenFloat, &[6], &[2]);
    let mgap = strided(miopenFloat, &[4], &[2]);
    let fwd = [x, w, b, y, m, r];
    ok(ln_fwd(h, [xd, wd, wd, xd, md], fwd, 1));
    for (i, d) in [gap, wgap, wgap, gap, mgap].into_iter().enumerate() {
        let mut ds = [xd, wd, wd, xd, md];
        ds[i] = d;
        assert_eq!(ln_fwd(h, ds, fwd, 1), NO_SOLVER, "forward, tensor {i} unpacked");
    }
    assert_eq!(ln_fwd(h, [xd, wd, wd, f32_tensor(&[6, 4]), md], fwd, 1), NO_SOLVER);
    assert_eq!(ln_fwd(h, [xd, wd, wd, xd, md], fwd, -1), NO_SOLVER);
    let dd = tensor(miopenDouble, &lens);
    let (wdd, mdd) = (tensor(miopenDouble, &[6]), tensor(miopenDouble, &[4]));
    assert_eq!(ln_fwd(h, [dd, wdd, wdd, dd, mdd], fwd, 1), miopenStatus_t::miopenStatusUnknownError);

    // Backward: dy, x, weight, rstd, dx, dw, db must be packed; mean need not be.
    let bwd = [dy, x, w, m, r, dx, dw, db];
    ok(ln_bwd(h, [xd, xd, wd, md, md, xd], bwd, 1));
    ok(ln_bwd(h, [xd, xd, wd, mgap, md, xd], bwd, 1));
    for (i, d) in [(0, gap), (1, gap), (2, wgap), (4, mgap), (5, gap)] {
        let mut ds = [xd, xd, wd, md, md, xd];
        ds[i] = d;
        assert_eq!(ln_bwd(h, ds, bwd, 1), NO_SOLVER, "backward, tensor {i} unpacked");
    }
    assert_eq!(ln_bwd(h, [xd, xd, wd, md, md, f32_tensor(&[6, 4])], bwd, 1), NO_SOLVER);
    assert_eq!(ln_bwd(h, [xd, xd, wd, md, md, xd], bwd, 3), NO_SOLVER);
    let mut size = 5;
    ok(unsafe {
        miopenGetLayerNormBackwardWorkspaceSize(h, MIOPEN_WEIGHT_BIAS, gap, xd, wd, md, md, 9, xd, wd, wd, &mut size)
    });
    assert_eq!(size, 0);
    assert_eq!(
        unsafe {
            miopenGetLayerNormBackwardWorkspaceSize(
                h,
                MIOPEN_WEIGHT_BIAS,
                xd,
                xd,
                nil(),
                md,
                md,
                1,
                xd,
                wd,
                wd,
                &mut size,
            )
        },
        BAD
    );

    // AddLayerNorm: as the forward pass; x2 unchecked (an unpacked x2 is read as x's shape).
    let add = |x2d, yd| unsafe {
        miopenAddLayerNormForward(
            h,
            MIOPEN_WEIGHT_BIAS_FUSED_ADD,
            xd,
            x,
            x2d,
            dy,
            wd,
            w,
            wd,
            b,
            1e-5,
            1,
            yd,
            y,
            md,
            m,
            md,
            r,
        )
    };
    ok(add(gap, xd));
    assert_eq!(add(xd, gap), NO_SOLVER);

    // T5: x, weight, y, rstd packed (forward), dy, x, weight, rstd, dx, dw (backward); no normalized dimension.
    let t5f =
        |xd, yd, rd| unsafe { miopenT5LayerNormForward(h, MIOPEN_WEIGHT_BIAS_T5, xd, x, wd, w, 1e-6, yd, y, rd, r) };
    ok(t5f(xd, xd, md));
    assert_eq!(t5f(gap, xd, md), NO_SOLVER);
    assert_eq!(t5f(xd, xd, mgap), NO_SOLVER);
    assert_eq!(t5f(xd, tensor(miopenHalf, &lens), md), NO_SOLVER);
    let t5b = |dyd, rd| unsafe {
        miopenT5LayerNormBackward(h, MIOPEN_WEIGHT_BIAS_T5, null_mut(), 0, dyd, dy, xd, x, wd, w, rd, r, xd, dx, wd, dw)
    };
    ok(t5b(xd, md));
    assert_eq!(t5b(gap, md), NO_SOLVER);
    assert_eq!(t5b(xd, mgap), NO_SOLVER);
    ok(unsafe {
        miopenGetT5LayerNormBackwardWorkspaceSize(h, MIOPEN_WEIGHT_BIAS_T5, gap, xd, wd, md, xd, wd, &mut size)
    });
    assert_eq!(size, 0);
    for q in [x, w, b, y, m, r, dy, dx, dw, db] {
        free(q);
    }
}

/// An NHWC x normalized from dimension 2 on: MIOpen's kernel walks x's layout (STRIDE = C), rows ordered N, H, C.
/// y, dy and dx (packed) are addressed by their own descriptors, and mean and rstd {N, C, H} by theirs, where
/// MIOpen's kernels take x's offsets for y, dy and dx and store mean and rstd in the rows' order.
#[test]
fn layer_norm_nhwc() {
    let Some(h) = handle() else { return };
    let lens = [2, 3, 4, 5];
    let (nn, c, hh, ww) = (2, 3, 4, 5);
    let n = 120;
    let xs = permuted(&lens, &[0, 2, 3, 1]);
    let xl = data(n, 40);
    let xm = scatter(&xl, &lens, &xs);
    let (xd, yd) = (strided(miopenFloat, &lens, &xs), f32_tensor(&lens));
    let w: Vec<f32> = data(ww, 41).iter().map(|v| v + 1.0).collect();
    let b = data(ww, 42);
    let (wd, md) = (f32_tensor(&[ww]), f32_tensor(&[nn, c, hh]));
    let (xp, wp, bp, yp, mp, rp) = (dev(&xm), dev(&w), dev(&b), zeros::<f32>(n), zeros::<f32>(24), zeros::<f32>(24));
    ok(ln_fwd(h, [xd, wd, wd, yd, md], [xp, wp, bp, yp, mp, rp], 3));
    // MIOpen's rows o * C + c (o = n H + h, STRIDE C) of W elements, element i at o W C + i C + c of memory; mean
    // and rstd of row r at element (n, c, h) of theirs.
    let at = |r: usize, i: usize| (r / c) * ww * c + i * c + r % c;
    let rows_of = |m: &[f32]| (0..24 * ww).map(|e| m[at(e / ww, e % ww)]).collect::<Vec<_>>();
    // Row r's element i at (n, c, h, i) of a packed NCHW tensor.
    let to_nchw = |v: &[f32]| {
        let mut out = vec![0.0; n];
        for (e, &val) in v.iter().enumerate() {
            let (r, i) = (e / ww, e % ww);
            let (o, cc) = (r / c, r % c);
            out[((o / hh * c + cc) * hh + o % hh) * ww + i] = val;
        }
        out
    };
    let xr = rows_of(&xm);
    let (wy, wm, wr) = ln_ref(&xr, ww, Some((&w, &b)), 1e-5);
    let by_desc = |v: &[f32]| (0..24).map(|e| v[(e / (c * hh) * hh + e % hh) * c + e / hh % c]).collect::<Vec<_>>();
    same(&peek::<f32>(yp, n), &to_nchw(&wy));
    same(&peek::<f32>(mp, 24), &by_desc(&wm));
    same(&peek::<f32>(rp, 24), &by_desc(&wr));

    let dyl = data(n, 43);
    let dym = scatter(&dyl, &lens, &xs);
    let (dyp, dxp, dwp, dbp) = (dev(&dym), zeros::<f32>(n), zeros::<f32>(ww), zeros::<f32>(ww));
    // dy NHWC as x, dx NCHW.
    ok(ln_bwd(h, [xd, xd, wd, md, md, yd], [dyp, xp, wp, mp, rp, dxp, dwp, dbp], 3));
    // The weight-gradient pass sums the rows in that order, every term fused (hiprtc unrolls 8 groups of 3 rows
    // of 5 whole).
    let dyr = rows_of(&dym);
    let [wdx, _, _] = ln_bwd_ref(&xr, &dyr, &w, &wm, &wr, ww);
    let [wdw, wdb] = wb_ref(&xr, &dyr, Some(&wm), &wr, ww, 0, (c, 0, c));
    same(&get(dxp, n), &to_nchw(&wdx));
    same(&get(dwp, ww), &wdw);
    same(&get(dbp, ww), &wdb);
    for p in [xp, wp, bp, yp, mp, rp, dyp] {
        free(p);
    }
}

/// Layer normalization of tensors in different layouts, each addressed by its own strides: an NCHW x with an NHWC
/// y, and an NHWC x normalized from dimension 1 (each row walked in memory order, as MIOpen's kernel walks it) with
/// a {C, H, W} weight. MIOpen's kernels take x's memory offsets for every tensor, so they write y transposed and
/// apply weight element i to the row's i-th element in memory. Mean of another type than the data is refused
/// (BadParm), where MIOpen's kernels write it in the data's type.
#[test]
fn layer_norm_layouts() {
    let Some(h) = handle() else { return };
    let lens = [2, 3, 4, 5];
    let (n, inner) = (120, 60);
    let nhwc = permuted(&lens, &[0, 2, 3, 1]);
    let x = data(n, 44);
    let w: Vec<f32> = data(inner, 45).iter().map(|v| v + 1.0).collect();
    let b = data(inner, 46);
    let (wd, md) = (f32_tensor(&lens[1..]), f32_tensor(&[2]));
    let (wp, bp, mp, rp) = (dev(&w), dev(&b), zeros::<f32>(2), zeros::<f32>(2));
    // x NCHW, y NHWC.
    let (xp, yp) = (dev(&x), zeros::<f32>(n));
    ok(ln_fwd(h, [f32_tensor(&lens), wd, wd, strided(miopenFloat, &lens, &nhwc), md], [xp, wp, bp, yp, mp, rp], 1));
    let (wy, wm, wr) = ln_ref(&x, inner, Some((&w, &b)), 1e-5);
    let y = get(yp, n);
    same(&(0..n).map(|g| y[offset(g, &lens, &nhwc)]).collect::<Vec<_>>(), &wy);
    same(&peek::<f32>(mp, 2), &wm);
    same(&peek::<f32>(rp, 2), &wr);
    // x and y NHWC: a row's element e in memory is (h, w, c), weight element c H W + h W + w.
    let xd = strided(miopenFloat, &lens, &nhwc);
    let yp = zeros::<f32>(n);
    ok(ln_fwd(h, [xd, wd, wd, xd, md], [xp, wp, bp, yp, mp, rp], 1));
    let at = |e: usize| {
        let (c, hw) = (e % 3, e % inner / 3);
        c * 20 + hw
    };
    let (wy, _, _) = norm_ref(&x, inner, 256, 1e-5, &|e| (w[at(e)], b[at(e)]));
    same(&get(yp, n), &wy);
    // Mean of half with float data.
    let hm = tensor(miopenHalf, &[2]);
    let yp = zeros::<f32>(n);
    assert_eq!(ln_fwd(h, [xd, wd, wd, xd, hm], [xp, wp, bp, yp, mp, rp], 1), BAD);
    for p in [xp, wp, bp, yp, mp, rp] {
        free(p);
    }
}

/// NHWC weight and bias gradients in one pass (STRIDE C, rows o C + c), the dw terms fused as hiprtc's gfx950 builds
/// of LayernormBwdWeightBias fuse them for each case's type, OUTER_SIZE N, C and INNER_SIZE H W: every term where
/// LLVM unrolls the loops whole, else none, the first C - 11 of each group of C rows (C 12 to 31; half: 25,
/// bfloat16: 21), or (bfloat16, C 27 and 28) every one after the first group. Half and bfloat16 rows come in pairs
/// whose products cancel, so that each fused second term leaves its product's rounding error where an unfused one
/// leaves zero.
#[test]
fn layer_norm_nhwc_weight_gradients() {
    let Some(h) = handle() else { return };
    // (type, N, C, H, W, (first fused group, fused rows of each group)), as the builds show.
    let cases = [
        (miopenFloat, 20, 2, 8, 8, (0, 2)),
        (miopenFloat, 21, 2, 8, 8, (0, 0)),
        (miopenFloat, 11, 4, 10, 10, (0, 4)),
        (miopenFloat, 12, 4, 10, 10, (0, 0)),
        (miopenFloat, 3, 12, 8, 8, (0, 12)),
        (miopenFloat, 4, 12, 8, 8, (0, 1)),
        (miopenFloat, 2, 16, 5, 6, (0, 16)),
        (miopenFloat, 3, 16, 5, 6, (0, 5)),
        (miopenFloat, 5, 24, 8, 8, (0, 13)),
        (miopenFloat, 3, 31, 8, 8, (0, 20)),
        (miopenFloat, 13, 32, 8, 8, (0, 32)),
        (miopenFloat, 14, 32, 8, 8, (0, 0)),
        (miopenFloat, 3, 33, 8, 8, (0, 0)),
        (miopenHalf, 3, 20, 8, 8, (0, 9)),
        (miopenHalf, 2, 25, 8, 8, (0, 14)),
        (miopenHalf, 7, 26, 8, 8, (0, 26)),
        (miopenHalf, 8, 26, 8, 8, (0, 0)),
        (miopenBFloat16, 2, 12, 10, 10, (0, 12)),
        (miopenBFloat16, 3, 12, 10, 10, (0, 1)),
        (miopenBFloat16, 4, 21, 8, 8, (0, 10)),
        (miopenBFloat16, 7, 22, 8, 8, (0, 22)),
        (miopenBFloat16, 5, 27, 8, 8, (1, 27)),
        (miopenBFloat16, 8, 28, 8, 8, (0, 0)),
    ];
    let runs = cases.into_iter().flat_map(|case| (0..1 + usize::from(case.0 != miopenFloat)).map(move |m| (case, m)));
    for (k, ((t, nn, c, hh, ww, (from, fused)), shift)) in runs.enumerate() {
        let (rows, inner) = (nn * c, hh * ww);
        let n = rows * inner;
        let round = |v: Vec<f32>| match t {
            miopenDataType_t::miopenFloat => v,
            miopenDataType_t::miopenHalf => from_halves(&to_halves(&v)),
            _ => to_bf16(&v).iter().map(|&b| num::from_bf16(b)).collect(),
        };
        let bits = |v: &[f32]| match t {
            miopenDataType_t::miopenFloat => v.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
            miopenDataType_t::miopenHalf => to_halves(v).iter().map(|&x| x.into()).collect(),
            _ => to_bf16(v).iter().map(|&x| x.into()).collect(),
        };
        let put = |v: &[f32]| match t {
            miopenDataType_t::miopenFloat => dev(v),
            miopenDataType_t::miopenHalf => dev(&to_halves(v)),
            _ => dev(&to_bf16(v)),
        };
        let fetch = |p| match t {
            miopenDataType_t::miopenFloat => get(p, inner).iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
            _ => host::<u16>(p, inner).iter().map(|&x| x.into()).collect(),
        };
        // x, dy, mean and rstd in MIOpen's row order; for half and bfloat16 x near 100 and mean near 0.01 (so that
        // x - mean has more bits than a product can keep), rows `shift` + 2 j + 1 repeating the row before with dy
        // negated and the unpaired rows' dy zero (half and bfloat16 run with `shift` 0 and 1, so that each row is
        // the second of a pair once).
        let seed = 60 + 4 * k as u32;
        let paired = t != miopenFloat;
        let scale = if paired { 100.0 } else { 1.0 };
        let mut xr = round(data(n, seed).iter().map(|v| v * scale).collect());
        let mut dyr = round(data(n, seed + 1).iter().map(|v| v * 4.0).collect());
        let mut mean = round(data(rows, seed + 2).iter().map(|v| v / scale).collect());
        let mut rstd = round(data(rows, seed + 3).iter().map(|v| v.abs() + 0.5).collect());
        if paired {
            dyr[..shift * inner].fill(0.0);
            for r in (shift + 1..rows).step_by(2) {
                (mean[r], rstd[r]) = (mean[r - 1], rstd[r - 1]);
                for i in 0..inner {
                    xr[r * inner + i] = xr[(r - 1) * inner + i];
                    dyr[r * inner + i] = -dyr[(r - 1) * inner + i];
                }
            }
            if (rows - shift) % 2 == 1 {
                dyr[(rows - 1) * inner..].fill(0.0);
            }
        }
        // Row o C + c's element i at o H W C + i C + c of memory.
        let to_memory = |v: &[f32]| {
            let mut out = vec![0.0; n];
            for (e, &val) in v.iter().enumerate() {
                let (r, i) = (e / inner, e % inner);
                out[(r / c) * inner * c + i * c + r % c] = val;
            }
            out
        };
        let lens = [nn, c, hh, ww];
        let xd = strided(t, &lens, &permuted(&lens, &[0, 2, 3, 1]));
        let (wd, md) = (tensor(t, &[hh, ww]), tensor(t, &[nn, c]));
        let (xp, dyp, mp, rp) = (put(&to_memory(&xr)), put(&to_memory(&dyr)), put(&mean), put(&rstd));
        let (dwp, dbp) = (zeros::<f32>(inner), zeros::<f32>(inner));
        ok(unsafe {
            miopenLayerNormBackward(
                h,
                MIOPEN_ELEMENTWISE_AFFINE,
                null_mut(),
                0,
                xd,
                dyp,
                xd,
                xp,
                wd,
                null(),
                md,
                mp,
                md,
                rp,
                2,
                xd,
                null_mut(),
                wd,
                dwp,
                wd,
                dbp,
            )
        });
        let [wdw, wdb] = wb_ref(&xr, &dyr, Some(&mean), &rstd, inner, 0, (c, from, fused));
        assert_eq!(fetch(dwp), bits(&wdw), "dw, case {k}");
        assert_eq!(fetch(dbp), bits(&wdb), "db, case {k}");
        for p in [xp, dyp, mp, rp] {
            free(p);
        }
    }
}

/// Weight and bias gradients summed as MIOpen 7.2.4 sums them: one pass of a thread a column, the terms fused up
/// to 32 rows (LLVM unrolling LayernormBwdWeightBias whole) and not past them, or, where the solvers split the rows
/// (`miopen_split`), partial sums into the workspace and a second pass; T5's alike. Too small a workspace is
/// refused.
#[test]
fn layer_norm_weight_gradients() {
    let Some(h) = handle() else { return };
    let bwd = |[xd, wd, md]: [miopenTensorDescriptor_t; 3], [dyp, xp, mp, rp, dwp, dbp]: [*mut c_void; 6], ws, size| unsafe {
        miopenLayerNormBackward(
            h,
            MIOPEN_ELEMENTWISE_AFFINE,
            ws,
            size,
            xd,
            dyp,
            xd,
            xp,
            wd,
            null(),
            md,
            mp,
            md,
            rp,
            1,
            xd,
            null_mut(),
            wd,
            dwp,
            wd,
            dbp,
        )
    };
    for (rows, inner) in [(32, 24), (33, 24), (4096, 64)] {
        let n = rows * inner;
        let (x, dy) = (data(n, 50), data(n, 51));
        let mean = data(rows, 52);
        let rstd: Vec<f32> = data(rows, 53).iter().map(|v| v.abs() + 0.5).collect();
        let (xd, wd, md) = (f32_tensor(&[rows, inner]), f32_tensor(&[inner]), f32_tensor(&[rows]));
        let (xp, dyp, mp, rp) = (dev(&x), dev(&dy), dev(&mean), dev(&rstd));
        let (dwp, dbp) = (zeros::<f32>(inner), zeros::<f32>(inner));
        let split = miopen_split(inner, rows);
        let mut size = 1;
        ok(unsafe {
            miopenGetLayerNormBackwardWorkspaceSize(h, MIOPEN_WEIGHT_BIAS, xd, xd, wd, md, md, 1, xd, wd, wd, &mut size)
        });
        assert_eq!(size, 2 * split * inner * 4);
        let ws = zeros::<u8>(size.max(1));
        let ptrs = [dyp, xp, mp, rp, dwp, dbp];
        if split > 0 {
            assert_eq!(bwd([xd, wd, md], ptrs, ws, size - 1), BAD);
        }
        ok(bwd([xd, wd, md], ptrs, ws, size));
        let [wdw, wdb] = wb_ref(&x, &dy, Some(&mean), &rstd, inner, split, (1, 0, usize::from(rows <= 32)));
        same(&get(dwp, inner), &wdw);
        same(&get(dbp, inner), &wdb);

        // T5's weight gradient over the same rows.
        let dwp = zeros::<f32>(inner);
        ok(unsafe {
            miopenGetT5LayerNormBackwardWorkspaceSize(h, MIOPEN_WEIGHT_BIAS_T5, xd, xd, wd, md, xd, wd, &mut size)
        });
        assert_eq!(size, split * inner * 4);
        let t5 = |size| unsafe {
            miopenT5LayerNormBackward(
                h,
                MIOPEN_ELEMENTWISE_AFFINE_T5,
                ws,
                size,
                xd,
                dyp,
                xd,
                xp,
                wd,
                null(),
                md,
                rp,
                xd,
                null_mut(),
                wd,
                dwp,
            )
        };
        if split > 0 {
            assert_eq!(t5(size - 1), BAD);
        }
        ok(t5(size));
        same(&get(dwp, inner), &wb_ref(&x, &dy, None, &rstd, inner, split, (1, 0, 1))[0]);
        for p in [xp, dyp, mp, rp, ws] {
            free(p);
        }
    }
}

/// MIOpen's Composable Kernel layer normalization (Layernorm2DCKForward, Layernorm4DCKForward), which it runs on
/// gfx950 for float x of rank 2 or 4 normalized from dimension 1 with more than 32 rows: CK's Welford algorithm
/// (`ck_ref`); elsewhere MIOpen's own kernel. `MIOPEN_ELEMENTWISE_AFFINE` normalizes alone on both, where MIOpen's CK
/// solvers apply weight and bias whatever the mode.
#[test]
fn layer_norm_ck_path() {
    let Some(h) = handle() else { return };
    // (lengths, x's type, whether the CK solver applies)
    for (lens, t, ck) in [
        (vec![40, 24], miopenFloat, true),
        (vec![33, 2, 3, 4], miopenFloat, true),
        (vec![35, 1, 10, 30], miopenFloat, true),
        (vec![34, 64], miopenFloat, true),
        (vec![36, 129], miopenFloat, true),
        (vec![32, 24], miopenFloat, false),
        (vec![40, 2, 12], miopenFloat, false),
        (vec![40, 24], miopenHalf, false),
    ] {
        let rows = lens[0];
        let inner: usize = lens[1..].iter().product();
        let n = rows * inner;
        let half = t == miopenHalf;
        let q = |v: &[f32]| if half { rh(v) } else { v.to_vec() };
        let up = |v: &[f32]| if half { dev(&halves(v)) } else { dev(v) };
        let w: Vec<f32> = q(&data(inner, 41).iter().map(|v| v + 1.0).collect::<Vec<_>>());
        let b = q(&data(inner, 42));
        let x = q(&data(n, 43));
        let (xp, wp, bp) = (up(&x), up(&w), up(&b));
        for mode in [MIOPEN_ELEMENTWISE_AFFINE, MIOPEN_WEIGHT_BIAS] {
            let (yp, mp, rp) = (up(&vec![0.0; n]), up(&vec![0.0; rows]), up(&vec![0.0; rows]));
            let (xd, wd, md) = (tensor(t, &lens), tensor(t, &lens[1..]), tensor(t, &[rows]));
            ok(unsafe { miopenLayerNormForward(h, mode, xd, xp, wd, wp, wd, bp, 1e-5, 1, xd, yp, md, mp, md, rp) });
            let wb = (mode == MIOPEN_WEIGHT_BIAS).then_some((&w[..], &b[..]));
            let (wy, wm, wr) = if ck { ck_ref(&x, inner, wb, 1e-5) } else { ln_ref(&x, inner, wb, 1e-5) };
            if half {
                assert_eq!(peek::<u16>(yp, n), to_halves(&wy));
                assert_eq!(peek::<u16>(mp, rows), to_halves(&wm));
                assert_eq!(peek::<u16>(rp, rows), to_halves(&wr));
            } else {
                same(&peek::<f32>(yp, n), &wy);
                same(&peek::<f32>(mp, rows), &wm);
                same(&peek::<f32>(rp, rows), &wr);
            }
            for p in [yp, mp, rp] {
                free(p);
            }
        }
        for p in [xp, wp, bp] {
            free(p);
        }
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
            tensor(miopenHalf, &[rows]),
            null_mut(),
            tensor(miopenHalf, &[rows]),
            null_mut(),
        )
    });
    assert_eq!(host::<u16>(yp, n), to_halves(&ln_ref(&x, inner, Some((&w, &b)), 1e-5).0));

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
    let (wy, wm, wr) = ln_ref(&sum, inner, Some((&w, &b)), 1e-5);
    same(&peek::<f32>(yp, n), &wy);
    same(&get(mp, rows), &wm);
    same(&peek::<f32>(rp, rows), &wr);
    ok(unsafe {
        miopenAddLayerNormForward(
            h,
            MIOPEN_ELEMENTWISE_AFFINE_FUSED_ADD,
            fd,
            xp,
            fd,
            x2p,
            wfd,
            null(),
            wfd,
            null(),
            1e-5,
            1,
            fd,
            yp,
            md,
            null_mut(),
            md,
            null_mut(),
        )
    });
    same(&get(yp, n), &ln_ref(&sum, inner, None, 1e-5).0);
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
    // MIOpen's T5LayernormFwdContiguous: rstd = rsqrt(sum(x x) / n + eps), each square fused into its thread's sum,
    // y = x rstd w.
    let rstd: Vec<f32> = x
        .chunks(inner)
        .map(|r| rsqrt_acc(lane_sum(inner, 256, |q, i| r[i].mul_add(r[i], q)) / inner as f32 + eps))
        .collect();
    let wy: Vec<f32> = (0..n).map(|e| x[e] * rstd[e / inner] * w[e % inner]).collect();
    same(&get(yp, n), &wy);
    same(&peek::<f32>(rp, rows), &rstd);

    let yp = zeros::<f32>(n);
    ok(unsafe {
        miopenT5LayerNormForward(h, MIOPEN_ELEMENTWISE_AFFINE_T5, xd, xp, wd, null(), eps, xd, yp, rd, null_mut())
    });
    let wy: Vec<f32> = (0..n).map(|e| x[e] * rstd[e / inner]).collect();
    same(&get(yp, n), &wy);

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
    // MIOpen's T5LayernormBwdContiguous: a = sum(dy x w) rstd rstd rstd (1 / n), dx = rstd dy w - a x; the weight
    // gradient T5LayernormBwdWeightContiguous's.
    let mut wdx = vec![0.0; n];
    for r in 0..rows {
        let rs = rstd[r];
        let ds = lane_sum(inner, 256, |s, i| (dy[r * inner + i] * x[r * inner + i]).mul_add(w[i], s));
        let a = ds * rs * rs * rs * (1.0 / inner as f32);
        for (i, &wi) in w.iter().enumerate() {
            let e = r * inner + i;
            wdx[e] = rs * dy[e] * wi - a * x[e];
        }
    }
    same(&get(dxp, n), &wdx);
    same(&get(dwp, inner), &wb_ref(&x, &dy, None, &rstd, inner, 0, (1, 0, 1))[0]);
    for p in [xp, wp, rp, dyp] {
        free(p);
    }
}

#[test]
fn group_norm() {
    let Some(h) = handle() else { return };
    // MIOpen's solver wants batch times groups at least 32 and fewer than 64 channels a group.
    let lens = [16, 6, 3, 4];
    let (n, c, g, sp) = (1152, 6, 3, 12);
    let x = data(n, 12);
    let w = data(c, 13);
    let b = data(c, 14);
    // A packed NHWC x with an NCHW y: each addressed by its own strides, where MIOpen's GroupNormFwdContiguous reads
    // x in memory order as the row-major tensor of its lengths and writes y at x's offsets.
    let xs = permuted(&lens, &[0, 2, 3, 1]);
    let xd = strided(miopenFloat, &lens, &xs);
    let yd = f32_tensor(&lens);
    let (wd, md) = (f32_tensor(&[c]), f32_tensor(&[16, g]));
    let xl = x.clone();
    let x = scatter(&x, &lens, &xs);
    let (xp, wp, bp) = (dev(&x), dev(&w), dev(&b));
    let (yp, mp, rp) = (zeros::<f32>(n), zeros::<f32>(16 * g), zeros::<f32>(16 * g));
    ok(unsafe {
        miopenGroupNormForward(h, MIOPEN_WEIGHT_BIAS, xd, xp, wd, wp, wd, bp, g as u64, 1e-5, yd, yp, md, mp, md, rp)
    });
    // MIOpen's GroupNormFwdContiguous: layer normalization's mean and rstd over rows of a group's channels with
    // 1024 threads, then fma((x - mean) rstd, weight[c], bias[c]).
    let inner = c / g * sp;
    let (_, m0, r0) = norm_ref(&xl, inner, 1024, 1e-5, &|_| (1.0, 0.0));
    let want: Vec<f32> =
        (0..n).map(|e| ((xl[e] - m0[e / inner]) * r0[e / inner]).mul_add(w[(e / sp) % c], b[(e / sp) % c])).collect();
    same(&peek::<f32>(yp, n), &want);
    same(&peek::<f32>(mp, 16 * g), &m0);
    same(&peek::<f32>(rp, 16 * g), &r0);
    // One group: 16 rows, under the solver's 32.
    let (m1, r1) = (f32_tensor(&[16, 1]), zeros::<f32>(16));
    let st = unsafe {
        miopenGroupNormForward(h, MIOPEN_WEIGHT_BIAS, xd, xp, wd, wp, wd, bp, 1, 1e-5, yd, yp, m1, r1, m1, r1)
    };
    assert_eq!(st, NO_SOLVER);
    free(r1);
    let gn = |mode, [xd, wd, bd, yd, md, rd]: [miopenTensorDescriptor_t; 6], g: u64| unsafe {
        miopenGroupNormForward(h, mode, xd, xp, wd, wp, bd, bp, g, 1e-5, yd, yp, md, mp, rd, rp)
    };
    // Every descriptor is required, whatever the mode (BadParm); so are lengths of x and y alike, groups dividing
    // the channels and 3 dimensions.
    for i in 0..6 {
        let mut d = [xd, wd, wd, yd, md, md];
        d[i] = nil();
        assert_eq!(gn(MIOPEN_ELEMENTWISE_AFFINE, d, 3), BAD, "descriptor {i}");
    }
    assert_eq!(gn(MIOPEN_WEIGHT_BIAS, [xd, wd, wd, f32_tensor(&[16, 6, 12]), md, md], 3), BAD);
    assert_eq!(gn(MIOPEN_WEIGHT_BIAS, [xd, wd, wd, yd, md, md], 4), BAD);
    assert_eq!(gn(MIOPEN_WEIGHT_BIAS, [xd, wd, wd, yd, md, md], 0), BAD);
    let x2 = f32_tensor(&[96, 12]);
    assert_eq!(gn(MIOPEN_WEIGHT_BIAS, [x2, wd, wd, x2, md, md], 3), BAD);
    // Types: x, y, weight and bias alike even when the mode ignores weight and bias, mean and rstd alike; all six
    // packed.
    let hw = tensor(miopenHalf, &[c]);
    assert_eq!(gn(MIOPEN_ELEMENTWISE_AFFINE, [xd, hw, hw, yd, md, md], 3), NO_SOLVER);
    assert_eq!(gn(MIOPEN_WEIGHT_BIAS, [xd, wd, wd, yd, md, tensor(miopenDouble, &[16, g])], 3), NO_SOLVER);
    let gap = strided(miopenFloat, &[16, g], &[2 * g, 1]);
    assert_eq!(gn(MIOPEN_WEIGHT_BIAS, [xd, wd, wd, yd, gap, gap], 3), NO_SOLVER);
    // Mean and rstd of another type than x: refused (BadParm), where MIOpen's kernel writes them in x's type.
    let dd = tensor(miopenDouble, &[16, g]);
    assert_eq!(gn(MIOPEN_WEIGHT_BIAS, [xd, wd, wd, yd, dd, dd], 3), BAD);
    free(mp);
    free(rp);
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
    // Rows longer than the 1024 threads: {32, 4, 40, 30} in 2 groups, 2400 elements a row.
    let (lens, g) = ([32, 4, 40, 30], 2);
    let (n, c, inner) = (153600, 4, 2400);
    let x = data(n, 15);
    let (w, b) = (data(c, 16), data(c, 17));
    let (xd, wd, md) = (f32_tensor(&lens), f32_tensor(&[c]), f32_tensor(&[32, g]));
    let (xp, wp, bp, yp, mp, rp) = (dev(&x), dev(&w), dev(&b), zeros::<f32>(n), zeros::<f32>(64), zeros::<f32>(64));
    ok(unsafe {
        miopenGroupNormForward(h, MIOPEN_WEIGHT_BIAS, xd, xp, wd, wp, wd, bp, g as u64, 1e-5, xd, yp, md, mp, md, rp)
    });
    let (wy, wm, wr) = norm_ref(&x, inner, 1024, 1e-5, &|e| (w[e / 1200 % c], b[e / 1200 % c]));
    same(&get(yp, n), &wy);
    same(&get(mp, 64), &wm);
    same(&get(rp, 64), &wr);
    for p in [xp, wp, bp] {
        free(p);
    }
}

#[test]
fn cat_forward() {
    let Some(h) = handle() else { return };
    // MIOpen's solver wants an output of at least 1000000 elements.
    const L: usize = 100_000;
    let parts = [[2, 1, L], [2, 2, L], [2, 3, L]];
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
    let yd = f32_tensor(&[2, 6, L]);
    let yp = zeros::<f32>(12 * L);
    ok(unsafe { miopenCatForward(h, 3, descs.as_ptr(), ptrs.as_ptr(), yd, yp, 1) });
    let mut want = vec![];
    for n in 0..2 {
        for (i, l) in parts.iter().enumerate() {
            want.extend_from_slice(&datas[i][n * l[1] * L..(n + 1) * l[1] * L]);
        }
    }
    same(&peek::<f32>(yp, 12 * L), &want);
    // A smaller output: no solver.
    let small: Vec<_> = [[2, 1, 3], [2, 2, 3]].iter().map(|l| f32_tensor(l)).collect();
    let st = unsafe { miopenCatForward(h, 2, small.as_ptr(), ptrs.as_ptr(), f32_tensor(&[2, 3, 3]), yp, 1) };
    assert_eq!(st, NO_SOLVER);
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
    // Multiples of 2^-10 under 1 in magnitude, whose sums in any order are exact: the order of MIOpen's atomic
    // additions (MIOpenGetitem.cpp:124) is the threads' as they come, so only such sums have one result.
    let dy = dyadic(&data(9, 30));
    let id = tensor(miopenInt32, &[3]);
    let mut size = 0;
    ok(unsafe { miopenGetGetitemWorkspaceSize(h, 1, &id, &mut size) });
    assert_eq!(size, (3 + 1) * 4);
    let (ws, ip, dyp) = (zeros::<u8>(size), dev(&index).cast_const(), dev(&dy));
    let dx0 = dyadic(&data(12, 31));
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
    same(&get(dxp, 12), &want);
    assert_eq!(host::<i32>(ep, 1), [0]);

    // An out-of-range index sets the error, and dy's elements it selects add nothing (MIOpen's kernel adds them at
    // the address its unwritten workspace slot gives).
    let bad: [i32; 3] = [0, 9, 1];
    let (bp, ep, dxp) = (dev(&bad).cast_const(), zeros::<i32>(1), zeros::<f32>(12));
    ok(unsafe {
        miopenGetitemBackward(h, ws, size, dyd, dyp, 1, &id, &bp, dxd, dxp, ed, ep, 1, dims.as_ptr(), 0, null(), 0)
    });
    assert_eq!(host::<i32>(ep, 1), [-1]);
    let mut want = vec![0.0; 12];
    want[..3].copy_from_slice(&dy[..3]);
    want[3..6].copy_from_slice(&dy[6..9]);
    same(&peek::<f32>(dxp, 12), &want);

    // Index descriptors of different lengths are refused.
    let id2 = [id, tensor(miopenInt32, &[2])];
    assert_eq!(unsafe { miopenGetGetitemWorkspaceSize(h, 2, id2.as_ptr(), &mut size) }, BAD);
    // dy and dx of different types: no solver (backward_getitem.cpp:61-62).
    let ep = zeros::<i32>(1);
    let hd = tensor(miopenHalf, &[3, 3]);
    assert_eq!(
        unsafe {
            miopenGetitemBackward(h, ws, size, hd, dyp, 1, &id, &ip, dxd, dxp, ed, ep, 1, dims.as_ptr(), 0, null(), 0)
        },
        NO_SOLVER
    );
    for p in [ws, dyp, dxp] {
        free(p);
    }
    free(ip.cast_mut());
    free(bp.cast_mut());

    // `IsLargeIndex` (backward_getitem.cpp:44-56): dy's length over dx's along an indexed dimension at most 400.
    // dx {1, 3}; dy {k, 3} gathers row 0 k times.
    for k in [400usize, 401] {
        let id = tensor(miopenInt32, &[k]);
        let mut size = 0;
        ok(unsafe { miopenGetGetitemWorkspaceSize(h, 1, &id, &mut size) });
        let dy = dyadic(&data(k * 3, 32));
        let (ws, ip, dyp, dxp) = (zeros::<u8>(size), zeros::<i32>(k).cast_const(), dev(&dy), zeros::<f32>(3));
        let (dyd, dxd) = (f32_tensor(&[k, 3]), f32_tensor(&[1, 3]));
        let st = unsafe {
            miopenGetitemBackward(h, ws, size, dyd, dyp, 1, &id, &ip, dxd, dxp, ed, ep, 1, dims.as_ptr(), 0, null(), 0)
        };
        if k == 400 {
            ok(st);
            let want: Vec<f32> = (0..3).map(|j| (0..k).map(|r| dy[r * 3 + j]).sum()).collect();
            same(&peek::<f32>(dxp, 3), &want);
        } else {
            assert_eq!(st, NO_SOLVER);
        }
        for p in [ws, dyp, dxp, ip.cast_mut()] {
            free(p);
        }
    }
    free(ep);
}

/// `v` rounded to multiples of 2^-10.
fn dyadic(v: &[f32]) -> Vec<f32> {
    v.iter().map(|x| (x * 1024.0).round() / 1024.0).collect()
}

/// MIOpen's float_to_bfloat16 without MIOPEN_USE_RNE_BFLOAT16 (bfloat16_dev.hpp:65-111), as the solvers of RoPE,
/// PReLU and getitem build their kernels: the high half, a NaN with a nonzero low half keeping a mantissa bit.
fn bf16_trunc(x: f32) -> u16 {
    let u = x.to_bits();
    let u = if !u & 0x7f80_0000 == 0 && u & 0xffff != 0 { u | 0x10000 } else { u };
    (u >> 16) as u16
}

/// Getitem's `offset` and slices. `offset` moves dx's index along dimension 0 only, where MIOpen's kernel moves dy's
/// too (reading past dy); a slice start..end by step addresses dx's elements start, start + step, ..., where MIOpen
/// drops the start. Indexed dimensions out of order, and dy longer than the index along its dimension, are refused.
#[test]
fn getitem_offsets_and_slices() {
    let Some(h) = handle() else { return };
    let (ed, dxd) = (tensor(miopenInt32, &[1]), f32_tensor(&[4, 3]));
    // dy {2, 2} = dx[1:, index] with index {2, 0} along dimension 1 and offset 1.
    let index: [i32; 2] = [2, 0];
    let id = tensor(miopenInt32, &[2]);
    let mut size = 0;
    ok(unsafe { miopenGetGetitemWorkspaceSize(h, 1, &id, &mut size) });
    let dy = dyadic(&data(4, 35));
    let (ws, ip, ep, dyp, dxp) =
        (zeros::<u8>(size), dev(&index).cast_const(), zeros::<i32>(1), dev(&dy), zeros::<f32>(12));
    let dims = [1i32];
    ok(unsafe {
        miopenGetitemBackward(
            h,
            ws,
            size,
            f32_tensor(&[2, 2]),
            dyp,
            1,
            &id,
            &ip,
            dxd,
            dxp,
            ed,
            ep,
            1,
            dims.as_ptr(),
            0,
            null(),
            1,
        )
    });
    let mut want = vec![0.0; 12];
    for r in 0..2 {
        for j in 0..2 {
            want[(r + 1) * 3 + index[j] as usize] += dy[r * 2 + j];
        }
    }
    same(&peek::<f32>(dxp, 12), &want);
    // An offset taking dy past dx: refused.
    let st = unsafe {
        miopenGetitemBackward(
            h,
            ws,
            size,
            f32_tensor(&[2, 2]),
            dyp,
            1,
            &id,
            &ip,
            dxd,
            dxp,
            ed,
            ep,
            1,
            dims.as_ptr(),
            0,
            null(),
            3,
        )
    };
    assert_eq!(st, BAD);
    // dy longer than the index along its dimension: refused.
    let st = unsafe {
        miopenGetitemBackward(
            h,
            ws,
            size,
            f32_tensor(&[2, 3]),
            dyp,
            1,
            &id,
            &ip,
            dxd,
            dxp,
            ed,
            ep,
            1,
            dims.as_ptr(),
            0,
            null(),
            0,
        )
    };
    assert_eq!(st, BAD);
    // Two indexes on dimensions 1 then 0: refused.
    let (id2, ip2) = ([id, id], [ip, ip]);
    ok(unsafe { miopenGetGetitemWorkspaceSize(h, 2, id2.as_ptr(), &mut size) });
    let ws2 = zeros::<u8>(size);
    let dims2 = [1i32, 0];
    let st = unsafe {
        miopenGetitemBackward(
            h,
            ws2,
            size,
            f32_tensor(&[2]),
            dyp,
            2,
            id2.as_ptr(),
            ip2.as_ptr(),
            dxd,
            dxp,
            ed,
            ep,
            2,
            dims2.as_ptr(),
            0,
            null(),
            0,
        )
    };
    assert_eq!(st, BAD);
    // No index, dx[1:4:2] (rows 1 and 3) taking dy {2, 3}.
    let dy = dyadic(&data(6, 36));
    let (dyp2, dxp2) = (dev(&dy), zeros::<f32>(12));
    let slice = [0i32, 1, 4, 2];
    ok(unsafe {
        miopenGetitemBackward(
            h,
            null_mut(),
            0,
            f32_tensor(&[2, 3]),
            dyp2,
            0,
            null(),
            null(),
            dxd,
            dxp2,
            ed,
            ep,
            0,
            null(),
            1,
            slice.as_ptr(),
            0,
        )
    });
    let mut want = vec![0.0; 12];
    want[3..6].copy_from_slice(&dy[..3]);
    want[9..12].copy_from_slice(&dy[3..6]);
    same(&get(dxp2, 12), &want);
    for p in [ws, ws2, ep, dyp, dxp, dyp2] {
        free(p);
    }
    free(ip.cast_mut());
}

/// Half and bfloat16 getitem backward: half adds in half; bfloat16 adds dy's value to dx in float and truncates the
/// sum (one addition per element here), where MIOpen's kernel reaches hip_atomic.hpp's `ushort` overload and adds
/// dy's bits as an integer.
#[test]
fn getitem_backward_half_and_bfloat16() {
    let Some(h) = handle() else { return };
    // dx {4, 3}; dy {3, 3} = dx[index], index {2, -1, 0}.
    let index: [i32; 3] = [2, -1, 0];
    let id = tensor(miopenInt32, &[3]);
    let mut size = 0;
    ok(unsafe { miopenGetGetitemWorkspaceSize(h, 1, &id, &mut size) });
    let (ws, ip, ep) = (zeros::<u8>(size), dev(&index).cast_const(), zeros::<i32>(1));
    let (ed, dims) = (tensor(miopenInt32, &[1]), [0i32]);
    let (dy, dx0) = (data(9, 33), data(12, 34));
    let rows = |k: usize| if index[k] < 0 { index[k] + 4 } else { index[k] } as usize;
    for dt in [miopenHalf, miopenBFloat16] {
        let enc = |v: &[f32]| if dt == miopenHalf { halves(v) } else { to_bf16(v) };
        let (dyb, dxb) = (enc(&dy), enc(&dx0));
        let (dyp, dxp) = (dev(&dyb), dev(&dxb));
        let (dyd, dxd) = (tensor(dt, &[3, 3]), tensor(dt, &[4, 3]));
        ok(unsafe {
            miopenGetitemBackward(h, ws, size, dyd, dyp, 1, &id, &ip, dxd, dxp, ed, ep, 1, dims.as_ptr(), 0, null(), 0)
        });
        let mut want = dxb.clone();
        for k in 0..3 {
            for j in 0..3 {
                let (o, g) = (rows(k) * 3 + j, dyb[k * 3 + j]);
                want[o] = if dt == miopenHalf {
                    ocml::f2h(num::from_f16(want[o]) + num::from_f16(g))
                } else {
                    ((num::from_bf16(want[o]) + num::from_bf16(g)).to_bits() >> 16) as u16
                };
            }
        }
        assert_eq!(host::<u16>(dxp, 12), want, "{dt}");
        free(dyp);
    }
    for p in [ws, ep, ip.cast_mut()] {
        free(p);
    }
}

/// MIOpen's RoPE (MIOpenRoPE.cpp) of `x` (as floats) as hipcc builds it on gfx950: float `x c + r s` with both
/// products rounded, half and bfloat16 `fma(x, c, r s)`, before the conversion to the stored type. `-x` is the
/// negated value for bfloat16 too, where MIOpen's kernel negates the bits as an integer.
fn rope_ref(x: &[f32], c: &[f32], s: &[f32], backward: bool, fused: bool) -> Vec<f32> {
    let rot = c.len();
    let neg = |i: usize| -x[i];
    (0..x.len())
        .map(|i| {
            let f = i % rot;
            let (r, sv) = if backward {
                (
                    if i.is_multiple_of(2) { x[i + 1] } else { neg(i - 1) },
                    if f.is_multiple_of(2) { s[f + 1] } else { s[f - 1] },
                )
            } else {
                (if i.is_multiple_of(2) { neg(i + 1) } else { x[i - 1] }, s[f])
            };
            if fused { x[i].mul_add(c[f], r * sv) } else { x[i] * c[f] + r * sv }
        })
        .collect()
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
    same(&get(yp, n), &rope_ref(&x, &c, &s, false, false));
    let dxp = zeros::<f32>(n);
    ok(unsafe { miopenRoPEBackward(h, xd, xp, cd, cp, cd, sp, xd, dxp) });
    same(&get(dxp, n), &rope_ref(&x, &c, &s, true, false));
    // Half and bfloat16: cos and sin are the user's, read as x's type.
    for dt in [miopenHalf, miopenBFloat16] {
        let enc = |v: &[f32]| if dt == miopenHalf { halves(v) } else { to_bf16(v) };
        let dec = |v: &[u16]| -> Vec<f32> {
            if dt == miopenHalf { from_halves(v) } else { v.iter().map(|&b| num::from_bf16(b)).collect() }
        };
        let (xb, cb, sb) = (enc(&x), enc(&c), enc(&s));
        let (xv, cv, sv) = (dec(&xb), dec(&cb), dec(&sb));
        let round = |v: f32| -> u16 { if dt == miopenHalf { ocml::f2h(v) } else { bf16_trunc(v) } };
        let (td, ctd) = (tensor(dt, &[2, 3, 4]), tensor(dt, &[3, 4]));
        let (xp, cp, sp) = (dev(&xb), dev(&cb), dev(&sb));
        for backward in [false, true] {
            let yp = zeros::<u16>(n);
            ok(unsafe {
                if backward {
                    miopenRoPEBackward(h, td, xp, ctd, cp, ctd, sp, td, yp)
                } else {
                    miopenRoPEForward(h, td, xp, ctd, cp, ctd, sp, td, yp)
                }
            });
            let want: Vec<u16> = rope_ref(&xv, &cv, &sv, backward, true).into_iter().map(round).collect();
            assert_eq!(host::<u16>(yp, n), want, "{dt}, backward {backward}");
        }
        for p in [xp, cp, sp] {
            free(p);
        }
    }
    assert_eq!(unsafe { miopenRoPEForward(h, xd, xp, cd, cp, f32_tensor(&[12]), sp, xd, dxp) }, BAD);
    // IsAllContiguous (include/miopen/rope/problem_description.hpp:81-90): x, cos, sin and y (dy, dx) contiguous;
    // IsSameType: x and y. Each refusal is "No solver found".
    let yp = zeros::<f32>(n);
    let xt = strided(miopenFloat, &[2, 3, 4], &[1, 8, 2]);
    let ct = strided(miopenFloat, &[3, 4], &[1, 3]);
    let call = |backward: bool, xd, cd, sd, yd| unsafe {
        if backward {
            miopenRoPEBackward(h, xd, xp, cd, cp, sd, sp, yd, yp)
        } else {
            miopenRoPEForward(h, xd, xp, cd, cp, sd, sp, yd, yp)
        }
    };
    for b in [false, true] {
        let f = |xd, cd, sd, yd| call(b, xd, cd, sd, yd);
        assert_eq!(f(xt, cd, cd, xd), NO_SOLVER);
        assert_eq!(f(xd, ct, ct, xd), NO_SOLVER);
        assert_eq!(f(xd, cd, ct, xd), NO_SOLVER);
        assert_eq!(f(xd, cd, cd, xt), NO_SOLVER);
        assert_eq!(f(xd, cd, cd, tensor(miopenHalf, &[2, 3, 4])), NO_SOLVER);
    }
    for p in [xp, cp, sp, yp] {
        free(p);
    }
}

/// PReLU's per-element weight gradients in the view's order (MIOpenPReLU.cpp:62-65): 0 where x > 0, else x dy.
fn prelu_collect(x: &[f32], g: &[f32]) -> Vec<f32> {
    x.iter().zip(g).map(|(&x, &g)| if x > 0.0 { 0.0 } else { x * g }).collect()
}

/// MIOpen's Reduce1dSum (MIOpenReduceSum.cpp:70-90) as MultiWeightsBackward launches it on gfx950, one wavefront of
/// 64 per weight: lane t adds in double the collected gradients i = t, t + 64, ... of `outer * inner`, then the
/// wavefront sums the lanes' floats (warp_reduce: lane l += lane l + d for d = 32 down to 1).
fn reduce_1d_sum(ws: &[f32], numel: usize, inner: usize, outer: usize) -> Vec<f32> {
    (0..numel)
        .map(|c| {
            let mut lanes: Vec<f32> = (0..64)
                .map(|t| {
                    (t..outer * inner)
                        .step_by(64)
                        .map(|i| ws[i / inner * numel * inner + c * inner + i % inner] as f64)
                        .sum::<f64>() as f32
                })
                .collect();
            let mut d = 32;
            while d > 0 {
                for l in 0..d {
                    lanes[l] += lanes[l + d];
                }
                d /= 2;
            }
            lanes[0]
        })
        .collect()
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
    // MIOpen's workspace: the per-element gradients (float); a single weight adds the first reduction's partial
    // sums, each part padded to 256 bytes.
    ok(unsafe { miopenGetPReLUBackwardWorkspaceSize(h, xd, wd, &mut size) });
    assert_eq!(size, n * 4);
    let mut size1 = 0;
    ok(unsafe { miopenGetPReLUBackwardWorkspaceSize(h, xd, f32_tensor(&[1]), &mut size1) });
    assert_eq!(size1, 512);
    let wsp = zeros::<u8>(size1);
    let (xp, wp, gp, dxp, dwp) = (dev(&scatter(&x, &lens, &xs)), dev(&w), dev(&g), zeros::<f32>(n), zeros::<f32>(3));
    assert_eq!(unsafe { miopenPReLUBackward(h, wsp, size - 1, xd, xp, wd, wp, fd, gp, fd, dxp, wd, dwp) }, BAD);
    ok(unsafe { miopenPReLUBackward(h, wsp, size, xd, xp, wd, wp, fd, gp, fd, dxp, wd, dwp) });
    let wdx: Vec<f32> = (0..n).map(|i| if x[i] > 0.0 { g[i] } else { w[(i / 5) % 3] * g[i] }).collect();
    let collected = prelu_collect(&x, &g);
    same(&get(dxp, n), &wdx);
    same(&get(dwp, 3), &reduce_1d_sum(&collected, 3, 5, 2));
    // A single weight.
    let (w1d, w1p, dw1p) = (f32_tensor(&[1]), dev(&[0.25f32]), zeros::<f32>(1));
    ok(unsafe { miopenPReLUBackward(h, wsp, size1, xd, xp, w1d, w1p, fd, gp, nil(), null_mut(), w1d, dw1p) });
    same(&get(dw1p, 1), &[loss_sum(&collected)]);
    // 65536 gradients, every one -0 (x < 0, dy +0): two full levels of 256, whose added zeros make each sum +0.
    let (zd, nz) = (f32_tensor(&[256, 256]), 65536);
    let mut sizez = 0;
    ok(unsafe { miopenGetPReLUBackwardWorkspaceSize(h, zd, w1d, &mut sizez) });
    let (xz, gz, wsz, dwz) = (dev(&vec![-1.0f32; nz]), zeros::<f32>(nz), zeros::<u8>(sizez), dev(&[1.0f32]));
    ok(unsafe { miopenPReLUBackward(h, wsz, sizez, zd, xz, w1d, w1p, zd, gz, nil(), null_mut(), w1d, dwz) });
    same(&get(dwz, 1), &[loss_sum(&vec![-0.0; nz])]);
    assert_eq!(peek::<f32>(wsz, 1)[0].to_bits(), (-0.0f32).to_bits());
    for p in [xz, gz, wsz] {
        free(p);
    }
    // A single weight over 70000 elements: MIOpen's reductions of 256 at a time, three levels.
    let big = [7, 10000];
    let nb = 70000;
    let (xb, gb) = (data(nb, 53), data(nb, 54));
    let bd = f32_tensor(&big);
    let mut sizeb = 0;
    ok(unsafe { miopenGetPReLUBackwardWorkspaceSize(h, bd, w1d, &mut sizeb) });
    assert_eq!(sizeb, (nb * 4).next_multiple_of(256) + (nb.div_ceil(256) * 4).next_multiple_of(256));
    let (xbp, gbp, wsb, dwb) = (dev(&xb), dev(&gb), zeros::<u8>(sizeb), zeros::<f32>(1));
    ok(unsafe { miopenPReLUBackward(h, wsb, sizeb, bd, xbp, w1d, w1p, bd, gbp, nil(), null_mut(), w1d, dwb) });
    same(&get(dwb, 1), &[loss_sum(&prelu_collect(&xb, &gb))]);
    // A weight per channel over 9000 elements each: 141 or 140 per lane of Reduce1dSum's wavefront.
    let (lm, nm) = ([3usize, 4, 3000], 36000);
    let (xm, gm, w4) = (data(nm, 55), data(nm, 56), data(4, 57));
    let (md, w4d) = (f32_tensor(&lm), f32_tensor(&[4]));
    let mut sizem = 0;
    ok(unsafe { miopenGetPReLUBackwardWorkspaceSize(h, md, w4d, &mut sizem) });
    let (xmp, gmp, w4p, wsm, dwm) = (dev(&xm), dev(&gm), dev(&w4), zeros::<u8>(sizem), zeros::<f32>(4));
    ok(unsafe { miopenPReLUBackward(h, wsm, sizem, md, xmp, w4d, w4p, md, gmp, nil(), null_mut(), w4d, dwm) });
    same(&get(dwm, 4), &reduce_1d_sum(&prelu_collect(&xm, &gm), 4, 3000, 3));
    for p in [xmp, gmp, w4p, wsm] {
        free(p);
    }
    for p in [xbp, gbp, wsb, wsp] {
        free(p);
    }
    // A weight neither 1 nor the channels long.
    assert_eq!(unsafe { miopenGetPReLUBackwardWorkspaceSize(h, xd, f32_tensor(&[2]), &mut size) }, BAD);
    for p in [xp, wp, gp, w1p] {
        free(p);
    }
}

/// MIOpen's sigmoid 1 / (1 + exp(-v)) with ocml's exp (MIOpenGLU.cpp:34).
fn sigmoid(v: f32) -> f32 {
    1.0 / (1.0 + ocml::expf(-v))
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
        // MIOpen's GLU solvers split dimension 0 only.
        if dim != 0 {
            assert_eq!(unsafe { miopenGLUForward(h, xd, xp, hd, yp, dim) }, NO_SOLVER);
            assert_eq!(unsafe { miopenGLUBackward(h, xd, xp, hd, gp, xd, dxp, dim) }, NO_SOLVER);
            for p in [xp, yp, gp, dxp] {
                free(p);
            }
            continue;
        }
        ok(unsafe { miopenGLUForward(h, xd, xp, hd, yp, dim) });
        let sig = sigmoid;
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
        same(&get(yp, n / 2), &want);
        ok(unsafe { miopenGLUBackward(h, xd, xp, hd, gp, xd, dxp, dim) });
        let mut want = vec![0.0; n];
        for (i, gv) in g.iter().enumerate() {
            let (a, b) = pos(i);
            let s = sig(x[b]);
            want[a] = s * gv;
            want[b] = (1.0 - s) * s * gv * x[a];
        }
        same(&get(dxp, n), &want);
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
    let want: Vec<f32> = (0..32).map(|i| x[i] * sigmoid(x[i + 32])).collect();
    assert_eq!(host::<u16>(yp, 32), to_bf16(&want));
    free(xp);
}

/// MIOpen's radix encoding of a float or half (as a float) for kthvalue: NaN the largest, then the order of the
/// values, -0 below +0.
fn radix_key(v: f32) -> u32 {
    let b = v.to_bits();
    if v.is_nan() {
        u32::MAX
    } else if b & 0x8000_0000 != 0 {
        !b
    } else {
        b | 0x8000_0000
    }
}

#[test]
fn kthvalue() {
    let Some(h) = handle() else { return };
    // MIOpen's solver wants the dimension of stride 1 and length at least 300, of a tensor of 2 to 5 dimensions.
    let (rows, len, k) = (3, 337, 5);
    let mut x = data(rows * len, 70);
    x[3] = x[10]; // a tie
    // A NaN with the sign set: MIOpen's encoding (radix.hpp:83-93) ranks every NaN above everything else.
    x[len + 7] = f32::from_bits(0xffc0_0000);
    let lens = [rows, len];
    let xd = f32_tensor(&lens);
    let (yd, id) = (f32_tensor(&[rows]), tensor(miopenInt64, &[rows]));
    let (xp, yp, ip) = (dev(&x), zeros::<f32>(rows), zeros::<u64>(rows));
    ok(unsafe { miopenKthvalueForward(h, xd, xp, yd, yp, id, ip.cast(), k, 1, false) });
    let (mut wv, mut wi) = (vec![], vec![]);
    for r in 0..rows {
        let row = &x[r * len..(r + 1) * len];
        let mut s = row.to_vec();
        s.sort_by_key(|&v| radix_key(v));
        let v = s[k - 1];
        wv.push(v);
        wi.push(row.iter().position(|&e| e.to_bits() == v.to_bits()).unwrap() as u64);
    }
    same(&peek::<f32>(yp, rows), &wv);
    assert_eq!(peek::<u64>(ip, rows), wi);
    // Stored transposed (dimension 1 strided), or along dimension 0 (3 long): no solver.
    let xs = strided(miopenFloat, &lens, &permuted(&lens, &[1, 0]));
    assert_eq!(unsafe { miopenKthvalueForward(h, xs, xp, yd, yp, id, ip.cast(), k, 1, false) }, NO_SOLVER);
    let (y0, i0) = (f32_tensor(&[len]), tensor(miopenInt64, &[len]));
    let (y0p, i0p) = (zeros::<f32>(len), zeros::<u64>(len));
    assert_eq!(unsafe { miopenKthvalueForward(h, xd, xp, y0, y0p, i0, i0p.cast(), 2, 0, false) }, NO_SOLVER);
    free(y0p);
    free(i0p);

    // Half, keeping the dimension.
    let xh = halves(&x);
    let (hd, yhd) = (tensor(miopenHalf, &[rows, len]), tensor(miopenHalf, &[rows, 1]));
    let ihd = tensor(miopenInt64, &[rows, 1]);
    let (xhp, yhp, ihp) = (dev(&xh), zeros::<u16>(rows), zeros::<u64>(rows));
    ok(unsafe { miopenKthvalueForward(h, hd, xhp, yhd, yhp, ihd, ihp.cast(), 2, 1, true) });
    let got = from_halves(&host::<u16>(yhp, rows));
    for r in 0..rows {
        let mut row: Vec<f32> = (0..len).map(|c| num::from_f16(xh[r * len + c])).collect();
        row.sort_by_key(|&v| radix_key(v));
        assert_eq!(got[r], row[1], "row {r}");
    }
    free(ihp);
    // Bfloat16: its NaNs rank above everything too, the sign's too (MIOpen 7.2.4 ranks one with the sign set below
    // -infinity): the largest of a row holding -NaN and +infinity is the NaN.
    let mut xb = to_bf16(&x[..len]);
    xb[11] = 0xffc1;
    xb[20] = 0x7f80;
    let (bd, ybd, ibd) = (tensor(miopenBFloat16, &[1, len]), tensor(miopenBFloat16, &[1]), tensor(miopenInt64, &[1]));
    let (xbp, ybp, ibp) = (dev(&xb), zeros::<u16>(1), zeros::<u64>(1));
    for (kk, want) in [(len, (0xffc1u16, 11u64)), (len - 1, (0x7f80, 20))] {
        ok(unsafe { miopenKthvalueForward(h, bd, xbp, ybd, ybp, ibd, ibp.cast(), kk, 1, false) });
        assert_eq!((peek::<u16>(ybp, 1)[0], peek::<u64>(ibp, 1)[0]), want, "k {kk}");
    }
    for p in [xbp, ybp, ibp] {
        free(p);
    }
    // Bfloat16 with the sign-set NaN, k 1 (the smallest), along dim -1 (the last, as MIOpen wraps it): the NaN
    // ranks above everything, as for float and half, where MIOpen's encoding of bfloat16 (read as `ushort`, whose
    // `isnan` never holds) ranks a sign-set NaN below -inf.
    let xb = to_bf16(&x);
    let bd = tensor(miopenBFloat16, &[rows, len]);
    let (xbp, ybp, ibp) = (dev(&xb), zeros::<u16>(rows), zeros::<u64>(rows));
    ok(unsafe {
        miopenKthvalueForward(h, bd, xbp, tensor(miopenBFloat16, &[rows]), ybp, id, ibp.cast(), 1, -1, false)
    });
    let got = host::<u16>(ybp, rows);
    for r in 0..rows {
        let mut row: Vec<f32> = (0..len).map(|c| num::from_bf16(xb[r * len + c])).collect();
        row.sort_by_key(|&v| radix_key(v));
        assert_eq!(num::from_bf16(got[r]).to_bits(), row[0].to_bits(), "row {r}");
    }
    assert!(!num::from_bf16(got[1]).is_nan());
    for p in [xbp, ibp] {
        free(p);
    }
    // k past the dimension's length.
    assert_eq!(unsafe { miopenKthvalueForward(h, xd, xp, yd, yp, id, ip.cast(), len + 1, 1, false) }, BAD);
    for p in [xp, xhp, yp, ip] {
        free(p);
    }
}

/// MIOpen's `block_reduce` of at most 256 floats as gfx950 runs it (kernels/block_reduce.hpp): in each wavefront of
/// 64, lane l += lane l + d for d = 32 down to 1; then the same over the four wavefronts' sums and 60 zeros.
fn block_reduce(v: &[f32]) -> f32 {
    let wave = |w: &mut [f32]| {
        let mut d = 32;
        while d > 0 {
            for l in 0..d {
                w[l] += w[l + d];
            }
            d /= 2;
        }
        w[0]
    };
    let mut s = [0f32; 256];
    s[..v.len()].copy_from_slice(v);
    let mut sums = [0f32; 64];
    for (k, c) in s.chunks_mut(64).enumerate() {
        sums[k] = wave(c);
    }
    wave(&mut sums)
}

/// A reduced loss of `items` (each already divided by the count for the mean) as MIOpen sums it:
/// ReduceSumFLOATACCUM passes over each 256 until at most 256 are left, then ReduceSum.
fn loss_sum(items: &[f32]) -> f32 {
    let mut v = items.to_vec();
    while v.len() > 256 {
        v = v.chunks(256).map(block_reduce).collect();
    }
    block_reduce(&v)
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
    // MIOpen's log1p(exp(-x t)) with ocml's functions.
    let l: Vec<f32> = (0..n).map(|i| ocml::log1pf(ocml::expf(-x[i] * t[i]))).collect();
    let mut size = 0;
    ok(unsafe { miopenGetSoftMarginLossForwardWorkspaceSize(h, xd, td, td, MIOPEN_LOSS_REDUCTION_NONE, &mut size) });
    assert_eq!(size, 0);
    let yp = zeros::<f32>(n);
    ok(unsafe { miopenSoftMarginLossForward(h, xd, xp, td, tp, td, yp, MIOPEN_LOSS_REDUCTION_NONE, null_mut(), 0) });
    same(&get(yp, n), &l);
    // Reduced: each item over n in float for the mean, then MIOpen's sums.
    for (red, div) in [(MIOPEN_LOSS_REDUCTION_SUM, 1.0), (MIOPEN_LOSS_REDUCTION_MEAN, n as f32)] {
        ok(unsafe { miopenGetSoftMarginLossForwardWorkspaceSize(h, xd, td, od, red, &mut size) });
        assert!(size > 0);
        let (ws, yp) = (zeros::<u8>(size), zeros::<f32>(1));
        ok(unsafe { miopenSoftMarginLossForward(h, xd, xp, td, tp, od, yp, red, ws, size) });
        let items: Vec<f32> = l.iter().map(|v| v / div).collect();
        same(&get(yp, 1), &[loss_sum(&items)]);
        // Too small a workspace.
        assert_eq!(unsafe { miopenSoftMarginLossForward(h, xd, xp, td, tp, od, yp, red, ws, size - 1) }, BAD);
        free(ws);
    }
    // 70000 items: three passes of 256-float sums.
    let big = 70000;
    let (bx, bt) = (data(big, 85), data(big, 86));
    let (bd, bxp, btp) = (f32_tensor(&[big]), dev(&bx), dev(&bt));
    let bl: Vec<f32> = (0..big).map(|i| ocml::log1pf(ocml::expf(-bx[i] * bt[i]))).collect();
    for (red, div) in [(MIOPEN_LOSS_REDUCTION_SUM, 1.0), (MIOPEN_LOSS_REDUCTION_MEAN, big as f32)] {
        ok(unsafe { miopenGetSoftMarginLossForwardWorkspaceSize(h, bd, bd, od, red, &mut size) });
        assert_eq!(size, (big * 4).next_multiple_of(256) + (big.div_ceil(256) * 4).next_multiple_of(256));
        let (ws, yp) = (zeros::<u8>(size), zeros::<f32>(1));
        ok(unsafe { miopenSoftMarginLossForward(h, bd, bxp, bd, btp, od, yp, red, ws, size) });
        let items: Vec<f32> = bl.iter().map(|v| v / div).collect();
        same(&get(yp, 1), &[loss_sum(&items)]);
        free(ws);
    }
    free(bxp);
    free(btp);
    // Backward, mean reduction with a one-element output gradient and with a full one.
    let g = data(n, 82);
    let (gp, g1p, dxp) = (dev(&g), dev(&[0.5f32]), zeros::<f32>(n));
    ok(unsafe { miopenSoftMarginLossBackward(h, xd, xp, td, tp, td, gp, td, dxp, MIOPEN_LOSS_REDUCTION_NONE) });
    // MIOpen's -t / (exp(x t) + 1) dy, over n for the mean.
    let d = |i: usize, gv: f32| -t[i] / (ocml::expf(x[i] * t[i]) + 1.0) * gv;
    same(&peek::<f32>(dxp, n), &(0..n).map(|i| d(i, g[i])).collect::<Vec<_>>());
    ok(unsafe { miopenSoftMarginLossBackward(h, xd, xp, td, tp, od, g1p, td, dxp, MIOPEN_LOSS_REDUCTION_MEAN) });
    same(&get(dxp, n), &(0..n).map(|i| d(i, 0.5) / n as f32).collect::<Vec<_>>());

    // Multi-margin loss over {6, 4}, p 1 and 2, a target out of range.
    let (nn, c) = (6, 4);
    let inp = data(nn * c, 83);
    let w: Vec<f32> = data(c, 84).iter().map(|v| v + 1.5).collect();
    let tg: [i64; 6] = [0, 3, 2, 1, 7, 3];
    let (id, tdd, wd) = (f32_tensor(&[nn, c]), tensor(miopenInt64, &[nn]), f32_tensor(&[c]));
    let (ip, tgp, wp) = (dev(&inp), dev(&tg), dev(&w));
    let margin = 0.7;
    // A target out of range is a loss of 0, unreduced and in the sums (the output starts at 9, the workspace at
    // 0.25), where MIOpen's kernel writes nothing and its sums read the stale workspace item.
    for p in [1i64, 2] {
        let per: Vec<f32> = (0..nn)
            .map(|i| {
                let y = tg[i] as usize;
                if y >= c {
                    return 0.0;
                }
                // MIOpen's terms w[y] max(0, margin - x[y] + x[k])^p, each fused into the sum.
                (0..c).filter(|&k| k != y).fold(0f32, |s, k| {
                    let v = margin - inp[i * c + y] + inp[i * c + k];
                    if v < 0.0 { s } else { w[y].mul_add(if p == 2 { v * v } else { v }, s) }
                }) / c as f32
            })
            .collect();
        let (ond, op) = (f32_tensor(&[nn]), dev(&[9.0f32; 6]));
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
        same(&get(op, nn), &per);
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
        let (ws, op) = (dev(&vec![0.25f32; size / 4]), zeros::<f32>(1));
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
        let items: Vec<f32> = per.iter().map(|&v| v / nn as f32).collect();
        same(&get(op, 1), &[loss_sum(&items)]);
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
    // x is not contiguous: SumForward does not apply; MIOpen's query answers SIZE_MAX and the reduction finds no
    // solver.
    ok(unsafe { miopenGetReduceCalculationWorkspaceSize(h, xd, 1, MIOPEN_REDUCE_CALCULATION_SUM, yd, &mut size) });
    assert_eq!(size, usize::MAX);
    let yp = zeros::<f32>(12);
    let sum = MIOPEN_REDUCE_CALCULATION_SUM;
    assert_eq!(unsafe { miopenReduceCalculationForward(h, 0, null_mut(), 0, xd, xp, 1, sum, yd, yp) }, NO_SOLVER);
    // Contiguous x runs.
    let cd = f32_tensor(&lens);
    let cp = dev(&x);
    let col = |a: usize, b: usize| (0..5).map(move |k| (a * 5 + k) * 4 + b);
    for op in [MIOPEN_REDUCE_CALCULATION_SUM, MIOPEN_REDUCE_CALCULATION_PROD] {
        for nan in [MIOPEN_REDUCE_CALCULATION_NOT_PROPAGATE_NAN, MIOPEN_REDUCE_CALCULATION_PROPAGATE_NAN] {
            let yp = zeros::<f32>(12);
            ok(unsafe { miopenReduceCalculationForward(h, nan, null_mut(), 0, cd, cp, 1, op, yd, yp) });
            let prod = op == MIOPEN_REDUCE_CALCULATION_PROD;
            let want = calc_ref(&x, [3, 5, 4], prod, nan == MIOPEN_REDUCE_CALCULATION_NOT_PROPAGATE_NAN, 0, &|v| v);
            same_f32(&get(yp, 12), &want);
        }
    }
    // MIOpen's refusals (reducecalculation.cpp, forward_sum.cpp:44-60): an op other than sum and product, a bad
    // dimension, y with the reduced dimension kept, types that differ, the last dimension, a problem left to ROCm's
    // PyTorch, a type its kernels do not build for.
    let run =
        |xd, xp, dim, op, yd| unsafe { miopenReduceCalculationForward(h, 0, null_mut(), 0, xd, xp, dim, op, yd, yp) };
    assert_eq!(run(cd, cp, 1, 7, yd), miopenStatus_t::miopenStatusUnsupportedOp);
    assert_eq!(run(cd, cp, 3, sum, yd), BAD);
    assert_eq!(run(cd, cp, 1, sum, f32_tensor(&[3, 1, 4])), BAD);
    assert_eq!(run(cd, cp, 1, sum, tensor(miopenHalf, &[3, 4])), NO_SOLVER);
    assert_eq!(run(cd, cp, 2, sum, f32_tensor(&[3, 5])), NO_SOLVER);
    let n_out = 256 * 4 * cuda::multiprocessors() / 64;
    let (bx, by) = (f32_tensor(&[n_out, 128, 1]), f32_tensor(&[n_out, 1]));
    let bp = zeros::<f32>(n_out * 128);
    let byp = zeros::<f32>(n_out);
    assert_eq!(unsafe { miopenReduceCalculationForward(h, 0, null_mut(), 0, bx, bp, 1, sum, by, byp) }, NO_SOLVER);
    let dp = zeros::<f64>(n);
    assert_eq!(
        run(tensor(miopenDouble, &lens), dp, 1, sum, tensor(miopenDouble, &[3, 4])),
        miopenStatus_t::miopenStatusUnknownError
    );
    free(bp);
    free(byp);
    free(dp);
    free(cp);
    // Extremes, a NaN first in one row (kept: no comparison with it holds) and second in another (passed over), in
    // float and as bfloat16 (the value's own bits back, its NaN's payload included).
    x[0] = f32::from_bits(0x7fc1_0000);
    let idd = tensor(miopenInt32, &[3, 4]);
    for t in [miopenFloat, miopenBFloat16] {
        let xp2 = if t == miopenFloat {
            dev(&x)
        } else {
            dev(&x.iter().map(|v| (v.to_bits() >> 16) as u16).collect::<Vec<_>>())
        };
        let xr: Vec<f32> = if t == miopenFloat {
            x.clone()
        } else {
            x.iter().map(|v| f32::from_bits(v.to_bits() & !0xffff)).collect()
        };
        let (fd, td) = (tensor(t, &lens), tensor(t, &[3, 4]));
        for op in [
            MIOPEN_REDUCE_EXTREME_ARGMIN,
            MIOPEN_REDUCE_EXTREME_ARGMAX,
            MIOPEN_REDUCE_EXTREME_MIN,
            MIOPEN_REDUCE_EXTREME_MAX,
        ] {
            let (yp, ip) = (zeros::<f32>(12), zeros::<i32>(12));
            let ypass = if op <= MIOPEN_REDUCE_EXTREME_ARGMAX { null_mut() } else { yp };
            ok(unsafe { miopenReduceExtremeForward(h, fd, xp2, 1, op, td, ypass, idd, ip) });
            let gy: Vec<u32> = if t == miopenFloat {
                host::<u32>(yp, 12)
            } else {
                host::<u16>(yp, 12).into_iter().map(|b| u32::from(b) << 16).collect()
            };
            let gi = host::<i32>(ip, 12);
            for a in 0..3 {
                for b in 0..4 {
                    let vals: Vec<f32> = col(a, b).map(|e| xr[e]).collect();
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
                    assert_eq!(gi[a * 4 + b], best as i32, "type {t} op {op} ({a}, {b})");
                    if op > MIOPEN_REDUCE_EXTREME_ARGMAX {
                        assert_eq!(gy[a * 4 + b], vals[best].to_bits(), "type {t} op {op} ({a}, {b})");
                    }
                }
            }
        }
        free(xp2);
    }
    free(xp);
}

/// Sums or products along the middle of `lens` (outer, reduced, inner) of `x` in MIOpenReduceCalculation.cpp's
/// order, in float, a sum from 0 and a product from 1 (MIOpen 7.2.4 folds both from 0), NaNs skipped when
/// `nan_skip` (MIOPEN_REDUCE_CALCULATION_NOT_PROPAGATE_NAN) and propagated otherwise (MIOpen zeroes them when asked
/// to propagate), each partial and result stored as `round` keeps it: with `split` > 0, SumForward's and
/// ProdForward's `split` partials of the elements p, p + split, ... reduced in turn.
fn calc_ref(
    x: &[f32],
    lens: [usize; 3],
    prod: bool,
    nan_skip: bool,
    split: usize,
    round: &dyn Fn(f32) -> f32,
) -> Vec<f32> {
    let [outer, len, inner] = lens;
    let fold = |vals: &mut dyn Iterator<Item = f32>| {
        vals.filter(|v| !(nan_skip && v.is_nan()))
            .fold(if prod { 1f32 } else { 0f32 }, |acc, v| if prod { acc * v } else { acc + v })
    };
    let mut out = vec![];
    for o in 0..outer {
        for i in 0..inner {
            let at = |k: usize| x[(o * len + k) * inner + i];
            let acc = if split == 0 {
                fold(&mut (0..len).map(at))
            } else {
                fold(&mut (0..split).map(|q| round(fold(&mut (q..len).step_by(split).map(at)))))
            };
            out.push(round(acc));
        }
    }
    out
}

/// The bits of `got` and `want` agree, NaNs aside.
#[track_caller]
fn same_f32(got: &[f32], want: &[f32]) {
    assert_eq!(got.len(), want.len());
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert!(g.to_bits() == w.to_bits() || (g.is_nan() && w.is_nan()), "element {i}: got {g:e}, want {w:e}");
    }
}

/// Sums and products long enough for SumForward and ProdForward to split them into partials (with each CU of the
/// device 1024 work items: 256 x CUs outputs of 64 elements, 4 partials each), in float, half and bfloat16, NaNs
/// skipped or propagated; products of values near 1, so that they neither vanish nor overflow.
#[test]
fn reduce_calculation_as_miopen() {
    let Some(h) = handle() else { return };
    use zlocm_dnn_sys::miopenReduceCalculationNanPropagation_t::*;
    use zlocm_dnn_sys::miopenReduceCalculationOp_t::*;
    let cus = cuda::multiprocessors();
    let (outer, len, inner) = (cus, 64, 256);
    let n = outer * len * inner;
    let need = 1024 * cus;
    let mut split = 1;
    while split * outer * inner < need && (split as f64) < (len as f64).sqrt() {
        split *= 2;
    }
    assert_eq!(split, 4);
    let mut x: Vec<f32> = data(n, 140).iter().map(|v| v * 3.0).collect();
    x[5 * inner + 7] = f32::NAN;
    let (xd, yd) = (|t| tensor(t, &[outer, len, inner]), |t| tensor(t, &[outer, inner]));
    let ident = |v: f32| v;
    let half = |v: f32| ocml::h2f(ocml::f2h(v));
    let bf16 = |v: f32| f32::from_bits(u32::from(bf16_trunc(v)) << 16);
    let cases: [(u32, &dyn Fn(f32) -> f32); 3] = [(miopenFloat, &ident), (miopenHalf, &half), (miopenBFloat16, &bf16)];
    for (t, round) in cases {
        let xs: Vec<f32> = x.iter().map(|&v| round(v)).collect();
        let xp = if t == miopenFloat {
            dev(&xs)
        } else if t == miopenHalf {
            dev(&xs.iter().map(|&v| ocml::f2h(v)).collect::<Vec<_>>())
        } else {
            dev(&xs.iter().map(|&v| bf16_trunc(v)).collect::<Vec<_>>())
        };
        for (op, nan) in [
            (MIOPEN_REDUCE_CALCULATION_SUM, MIOPEN_REDUCE_CALCULATION_NOT_PROPAGATE_NAN),
            (MIOPEN_REDUCE_CALCULATION_SUM, MIOPEN_REDUCE_CALCULATION_PROPAGATE_NAN),
            (MIOPEN_REDUCE_CALCULATION_PROD, MIOPEN_REDUCE_CALCULATION_NOT_PROPAGATE_NAN),
            (MIOPEN_REDUCE_CALCULATION_PROD, MIOPEN_REDUCE_CALCULATION_PROPAGATE_NAN),
        ] {
            let prod = op == MIOPEN_REDUCE_CALCULATION_PROD;
            let xs: Vec<f32> = if prod { xs.iter().map(|&v| round(1.0 + v / 64.0)).collect() } else { xs.clone() };
            let xp = if !prod {
                xp
            } else if t == miopenFloat {
                dev(&xs)
            } else if t == miopenHalf {
                dev(&xs.iter().map(|&v| ocml::f2h(v)).collect::<Vec<_>>())
            } else {
                dev(&xs.iter().map(|&v| bf16_trunc(v)).collect::<Vec<_>>())
            };
            let yp = zeros::<f32>(outer * inner);
            ok(unsafe { miopenReduceCalculationForward(h, nan, null_mut(), 0, xd(t), xp, 1, op, yd(t), yp) });
            let got: Vec<f32> = if t == miopenFloat {
                get(yp, outer * inner)
            } else if t == miopenHalf {
                host::<u16>(yp, outer * inner).into_iter().map(ocml::h2f).collect()
            } else {
                host::<u16>(yp, outer * inner).into_iter().map(|b| f32::from_bits(u32::from(b) << 16)).collect()
            };
            let want = calc_ref(
                &xs,
                [outer, len, inner],
                prod,
                nan == MIOPEN_REDUCE_CALCULATION_NOT_PROPAGATE_NAN,
                split,
                round,
            );
            same_f32(&got, &want);
            // The NaN (row 0, inner index 7) propagates to its result unless skipped.
            assert_eq!(got[7].is_nan(), nan == MIOPEN_REDUCE_CALCULATION_PROPAGATE_NAN);
            if prod {
                free(xp);
            }
        }
        free(xp);
    }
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

/// Adam's arithmetic type (MIOpen's CTYPE): float, or double for double parameters, with HIP's square root.
trait Ctype: Copy + PartialOrd + std::ops::Neg<Output = Self> {
    const DOUBLE: bool;
    fn of(x: f64) -> Self;
    fn to(self) -> f64;
    fn add(self, b: Self) -> Self;
    fn sub(self, b: Self) -> Self;
    fn mul(self, b: Self) -> Self;
    fn div(self, b: Self) -> Self;
    fn fma(self, b: Self, c: Self) -> Self;
    fn sqrt(self) -> Self;
}

macro_rules! ctype {
    ($t:ty, $double:expr, $sqrt:expr) => {
        impl Ctype for $t {
            const DOUBLE: bool = $double;
            fn of(x: f64) -> Self {
                x as $t
            }
            fn to(self) -> f64 {
                self.into()
            }
            fn add(self, b: Self) -> Self {
                self + b
            }
            fn sub(self, b: Self) -> Self {
                self - b
            }
            fn mul(self, b: Self) -> Self {
                self * b
            }
            fn div(self, b: Self) -> Self {
                self / b
            }
            fn fma(self, b: Self, c: Self) -> Self {
                self.mul_add(b, c)
            }
            fn sqrt(self) -> Self {
                $sqrt(self)
            }
        }
    };
}
ctype!(f32, false, f32::sqrt);
ctype!(f64, true, ocml::sqrt_f64);

/// The moments' update as hiprtc compiles MIOpenAdam.cpp for gfx950: two products added in float, one product fused
/// into the other in double (Adam fusing the old moment's, Transformers' AdamW the gradient's).
fn moments<C: Ctype>(m: C, v: C, g: C, b1: C, b2: C, transformers: bool) -> (C, C) {
    let (o1, o2) = (C::of(1.0).sub(b1), C::of(1.0).sub(b2));
    if !C::DOUBLE {
        (m.mul(b1).add(g.mul(o1)), v.mul(b2).add(g.mul(g).mul(o2)))
    } else if transformers {
        (o1.fma(g, m.mul(b1)), o2.fma(g.mul(g), v.mul(b2)))
    } else {
        (m.fma(b1, o1.mul(g)), v.fma(b2, o2.mul(g.mul(g))))
    }
}

/// One Adam step on the CPU as kernels/new_adam.cu computes it in `C`, gradients divided by `scale`:
/// (param, m, v, vmax).
fn adam_ref<C: Ctype>([p, g, m, v, vm]: [&[f64]; 5], scale: Option<f64>, step: u32, o: Opt) -> [Vec<f64>; 4] {
    let c = |x: f32| C::of(x.into());
    let (bc1, bc2) = (C::of(bias_correction(o.b1, step)), C::of(bias_correction(o.b2, step)));
    let (lr, wd) = (c(o.lr), c(o.wd));
    let mut out = [p.to_vec(), m.to_vec(), v.to_vec(), vm.to_vec()];
    for i in 0..p.len() {
        let mut gr = C::of(g[i]);
        if let Some(s) = scale {
            gr = gr.div(C::of(s));
        }
        if o.maximize {
            gr = -gr;
        }
        let mut pv = C::of(p[i]);
        if o.wd != 0.0 {
            if o.adamw {
                pv = (-lr.mul(wd)).fma(pv, pv);
            } else {
                gr = pv.fma(wd, gr);
            }
        }
        let (mv, vv) = moments(C::of(m[i]), C::of(v[i]), gr, c(o.b1), c(o.b2), false);
        let mut x = vv;
        if o.amsgrad {
            let xi = C::of(vm[i]);
            x = if xi > vv { xi } else { vv };
            out[3][i] = x.to();
        }
        let denom = x.sqrt().div(bc2.sqrt()).add(c(o.eps));
        out[0][i] = pv.sub(lr.div(bc1).mul(mv).div(denom)).to();
        out[1][i] = mv.to();
        out[2][i] = vv.to();
    }
    out
}

/// `adam_ref` in float over float vectors.
#[allow(clippy::too_many_arguments)]
fn adam_ref32(
    p: &[f32],
    g: &[f32],
    m: &[f32],
    v: &[f32],
    vm: &[f32],
    scale: Option<f64>,
    step: u32,
    o: Opt,
) -> [Vec<f32>; 4] {
    let w = |x: &[f32]| -> Vec<f64> { x.iter().map(|&x| x.into()).collect() };
    adam_ref::<f32>([&w(p), &w(g), &w(m), &w(v), &w(vm)], scale, step, o).map(|r| r.iter().map(|&x| x as f32).collect())
}

/// `x` (a value of the arithmetic type) stored as the MIOpen data type `t` and read back.
fn stored_as(t: u32, x: f64) -> f64 {
    match t {
        miopenDataType_t::miopenDouble => x,
        miopenDataType_t::miopenFloat => (x as f32).into(),
        miopenDataType_t::miopenHalf => ocml::h2f(ocml::f2h(x as f32)).into(),
        _ => unreachable!(),
    }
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
        let want = adam_ref32(&p, &g, &m, &v, &vm, None, 3, o);
        same(&get(pp, n), &want[0]);
        same(&get(mp, n), &want[1]);
        same(&get(vp, n), &want[2]);
        same(&get(vmp, n), &want[3]);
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
        let want = if inf {
            [p.clone(), m.clone(), v.clone(), vec![]]
        } else {
            adam_ref32(&p, &gs, &m, &v, &vm, Some(8.0), 5, o)
        };
        same(&get(po, n), &want[0]);
        assert_eq!(host::<u16>(p16, n), to_halves(&want[0]));
        same(&get(mo, n), &want[1]);
        same(&get(vo, n), &want[2]);
        assert_eq!(host::<i32>(so, 1), [if inf { 4 } else { 5 }]);
        assert_eq!(host::<i32>(si, 1), [4]);
        for q in [pi, gp, mi, vi, sc, fi] {
            free(q);
        }
    }
}

/// `v` in device memory as the MIOpen data type `t` (integers truncated, as `as` does).
fn dev_as(t: u32, v: &[f64]) -> *mut c_void {
    let f: Vec<f32> = v.iter().map(|&x| x as f32).collect();
    match t {
        miopenDataType_t::miopenDouble => dev(v),
        miopenDataType_t::miopenFloat => dev(&f),
        miopenDataType_t::miopenHalf => dev(&halves(&f)),
        miopenDataType_t::miopenInt32 => dev(&v.iter().map(|&x| x as i32).collect::<Vec<_>>()),
        miopenDataType_t::miopenInt8 => dev(&v.iter().map(|&x| x as i8).collect::<Vec<_>>()),
        _ => unreachable!(),
    }
}

/// The `n` values of the MIOpen data type `t` at `p`, which is freed.
fn host_as(t: u32, p: *mut c_void, n: usize) -> Vec<f64> {
    match t {
        miopenDataType_t::miopenDouble => host::<f64>(p, n),
        miopenDataType_t::miopenFloat => host::<f32>(p, n).iter().map(|&x| x.into()).collect(),
        miopenDataType_t::miopenHalf => from_halves(&host::<u16>(p, n)).iter().map(|&x| x.into()).collect(),
        miopenDataType_t::miopenInt32 => host::<i32>(p, n).iter().map(|&x| x.into()).collect(),
        miopenDataType_t::miopenInt8 => host::<i8>(p, n).iter().map(|&x| x.into()).collect(),
        _ => unreachable!(),
    }
}

/// miopenFusedAdam in place over parameters of type `pt` and gradients of type `gt`, with mixed precision where a
/// gradient scale is given (an int32 in memory under a descriptor of `st`): (param, m, v, vmax) after the step, or
/// the status.
#[allow(clippy::too_many_arguments)]
fn amp_adam(
    h: miopenHandle_t,
    (pt, gt): (u32, u32),
    [p, g, m, v, vm]: [&[f64]; 5],
    scale: Option<(u32, i32)>,
    step: u32,
    o: Opt,
) -> Result<[Vec<f64>; 4], u32> {
    let n = p.len();
    let (pd, gd) = (tensor(pt, &[n]), tensor(gt, &[n]));
    let (pp, gp, mp, vp, vmp) = (dev_as(pt, p), dev_as(gt, g), dev_as(pt, m), dev_as(pt, v), dev_as(pt, vm));
    let (sd, sc) = match scale {
        Some((st, s)) => (tensor(st, &[1]), dev(&[s])),
        None => (nil(), null_mut()),
    };
    let status = unsafe {
        miopenFusedAdam(
            h,
            pd,
            pp,
            gd,
            gp,
            pd,
            mp,
            pd,
            vp,
            pd,
            vmp,
            nil(),
            null_mut(),
            step,
            o.lr,
            o.b1,
            o.b2,
            o.wd,
            o.eps,
            o.amsgrad,
            o.maximize,
            o.adamw,
            sd,
            sc,
            nil(),
            null(),
        )
    };
    free(gp);
    if !sc.is_null() {
        free(sc);
    }
    let out = [host_as(pt, pp, n), host_as(pt, mp, n), host_as(pt, vp, n), host_as(pt, vmp, n)];
    if status == 0 { Ok(out) } else { Err(status) }
}

/// Adam without mixed precision (no gradient scale, no found-inf) on half and on double parameters and gradients:
/// plain, amsgrad with L2 decay and maximize, AdamW's decay; half computing in float and stored rounded, double in
/// double, bit for bit.
#[test]
fn fused_adam_half_and_double() {
    let Some(h) = handle() else { return };
    let n = 500;
    let q = |v: Vec<f32>| -> Vec<f64> { rh(&v).iter().map(|&x| x.into()).collect() };
    let (p, g, m) = (q(data(n, 130)), q(data(n, 131)), q(data(n, 132)));
    let v = q(data(n, 133).iter().map(|x| x.abs() * 0.1).collect());
    let vm = q(data(n, 134).iter().map(|x| x.abs() * 0.1).collect());
    for o in [
        Opt { lr: 1e-2, b1: 0.9, b2: 0.999, wd: 0.0, eps: 1e-8, amsgrad: false, maximize: false, adamw: false },
        Opt { lr: 1e-2, b1: 0.9, b2: 0.99, wd: 0.1, eps: 1e-8, amsgrad: true, maximize: true, adamw: false },
        Opt { lr: 1e-3, b1: 0.8, b2: 0.99, wd: 0.05, eps: 1e-6, amsgrad: false, maximize: false, adamw: true },
    ] {
        for t in [miopenHalf, miopenDouble] {
            // Double values in thirds, so that the products round.
            let third =
                |x: &[f64]| -> Vec<f64> { x.iter().map(|x| if t == miopenDouble { x / 3.0 } else { *x }).collect() };
            let (p, g, m, v, vm) = (third(&p), third(&g), third(&m), third(&v), third(&vm));
            let ins = [&p[..], &g, &m, &v, &vm];
            let want =
                if t == miopenDouble { adam_ref::<f64>(ins, None, 3, o) } else { adam_ref::<f32>(ins, None, 3, o) };
            let got = amp_adam(h, (t, t), ins, None, 3, o).unwrap();
            for (k, (gv, wv)) in got.iter().zip(&want).enumerate() {
                if k == 3 && !o.amsgrad {
                    continue;
                }
                same64(gv, &wv.iter().map(|&x| stored_as(t, x)).collect::<Vec<_>>());
            }
        }
    }
}

/// Every pair of parameter and (mixed-precision) gradient types MIOpen's Adam kernel compiles for: float, half,
/// double, int8 and int32, conversions to integers truncating toward zero, saturating at int32's range and keeping
/// int32's low 8 bits for int8; bfloat16 refused (BadParm), 8-bit floats failing to build (UnknownError).
#[test]
fn fused_adam_type_pairs() {
    let Some(h) = handle() else { return };
    let n = 300;
    let o = Opt { lr: 1e-2, b1: 0.9, b2: 0.999, wd: 0.01, eps: 1e-8, amsgrad: true, maximize: false, adamw: false };
    // Values every type in the test holds exactly.
    let q = |v: Vec<f32>| -> Vec<f64> { rh(&v).iter().map(|&x| x.into()).collect() };
    let p = q(data(n, 120));
    let m = q(data(n, 122));
    let v = q(data(n, 123).iter().map(|x| x.abs() * 0.1).collect());
    let vm = q(data(n, 124).iter().map(|x| x.abs() * 0.1).collect());
    let g = q(data(n, 121));
    // amsgrad with L2 decay, and maximize with AdamW's decay.
    let o2 = Opt { amsgrad: false, maximize: true, adamw: true, wd: 0.05, ..o };
    for o in [o, o2] {
        for (pt, gt) in [
            (miopenDouble, miopenFloat),
            (miopenFloat, miopenDouble),
            (miopenDouble, miopenHalf),
            (miopenHalf, miopenDouble),
            (miopenFloat, miopenInt8),
            (miopenDouble, miopenInt32),
            (miopenHalf, miopenHalf),
        ] {
            // Integer gradients carry two decimals, the scale undoing them; other gradients are doubled.
            let int = gt == miopenInt8 || gt == miopenInt32;
            let scale = if int { 100 } else { 2 };
            let gs: Vec<f64> = g.iter().map(|x| if int { (x * 100.0).round() } else { x * 2.0 }).collect();
            // Double parameters in thirds, so that the moments' products round.
            let third =
                |x: &[f64]| -> Vec<f64> { x.iter().map(|x| if pt == miopenDouble { x / 3.0 } else { *x }).collect() };
            let (p, m, v, vm) = (third(&p), third(&m), third(&v), third(&vm));
            let ins = [&p[..], &gs, &m, &v, &vm];
            let want = if pt == miopenDouble {
                adam_ref::<f64>(ins, Some(scale.into()), 2, o)
            } else {
                adam_ref::<f32>(ins, Some(scale.into()), 2, o)
            };
            let got = amp_adam(h, (pt, gt), ins, Some((miopenInt32, scale)), 2, o).unwrap();
            for (gv, wv) in got.iter().zip(&want) {
                same64(gv, &wv.iter().map(|&x| stored_as(pt, x)).collect::<Vec<_>>());
            }
        }
    }

    // The scale is read in its descriptor's type (MIOpen 7.2.4 reads int32 whatever the descriptor says,
    // kernels/MIOpenAdam.cpp:186): 4 as float, half, double or int8 divides by 4.
    let gs: Vec<f64> = g.iter().map(|x| x * 4.0).collect();
    let want = adam_ref::<f32>([&p, &gs, &m, &v, &vm], Some(4.0), 2, o);
    let four = [(miopenFloat, 4f32.to_bits() as i32), (miopenHalf, 0x4400), (miopenInt8, 4), (miopenInt32, 4)];
    for (st, bits) in four {
        let got = amp_adam(h, (miopenFloat, miopenFloat), [&p, &gs, &m, &v, &vm], Some((st, bits)), 2, o).unwrap();
        for (gv, wv) in got.iter().zip(&want) {
            same64(gv, &wv.iter().map(|&x| stored_as(miopenFloat, x)).collect::<Vec<_>>());
        }
    }

    // The found-inf flag is set when nonzero in its descriptor's type (MIOpen 7.2.4 reads a bool's byte): a float
    // 1.0 or an int32 256 skips the step, leaving the parameters as they were.
    for (ft, bits) in [(miopenFloat, 1f32.to_bits() as i32), (miopenInt32, 256), (miopenFloat, 0)] {
        let pd = tensor(miopenFloat, &[n]);
        let (pp, gp, mp, vp) =
            (dev_as(miopenFloat, &p), dev_as(miopenFloat, &g), dev_as(miopenFloat, &m), dev_as(miopenFloat, &v));
        let (fd, fi) = (tensor(ft, &[1]), dev(&[bits]));
        ok(unsafe {
            miopenFusedAdam(
                h,
                pd,
                pp,
                pd,
                gp,
                pd,
                mp,
                pd,
                vp,
                nil(),
                null_mut(),
                nil(),
                null_mut(),
                1,
                0.1,
                0.9,
                0.99,
                0.0,
                1e-8,
                false,
                false,
                false,
                nil(),
                null(),
                fd,
                fi,
            )
        });
        let got = host_as(miopenFloat, pp, n);
        assert_eq!(got == p, bits != 0, "found-inf {ft} {bits:#x}");
        for q in [gp, mp, vp, fi] {
            free(q);
        }
    }

    // Integer parameters: AdamW's decay with a negative rate scales them by 1 - lr * wd (the zero gradient leaves
    // the moments at zero and the update at zero), then truncates: int32 saturates, int8 keeps the low 8 bits.
    let o = Opt { lr: 1.0, b1: 0.9, b2: 0.999, wd: -1.0, eps: 1e-8, amsgrad: false, maximize: false, adamw: true };
    let p32 = [100.0, -7.0, 2e9, -2e9, 3.0];
    let z = [0.0; 5];
    let got = amp_adam(h, (miopenInt32, miopenFloat), [&p32, &z, &z, &z, &z], Some((miopenInt32, 1)), 1, o).unwrap();
    assert_eq!(got[0], [200.0, -14.0, i32::MAX.into(), i32::MIN.into(), 6.0]);
    assert_eq!(got[1], z);
    let o = Opt { wd: -0.5, ..o };
    let p8 = [100.0, -3.0, 60.0, -100.0];
    let z = [0.0; 4];
    let got = amp_adam(h, (miopenInt8, miopenHalf), [&p8, &z, &z, &z, &z], Some((miopenInt32, 1)), 1, o).unwrap();
    // 150 wraps to -106, -4.5 truncates to -4, -150 wraps to 106.
    assert_eq!(got[0], [-106.0, -4.0, 90.0, 106.0]);

    // bfloat16 is refused; 8-bit floats and int64 build no kernel.
    for (pt, gt, want) in [
        (miopenBFloat16, miopenFloat, BAD),
        (miopenFloat, miopenBFloat16, BAD),
        (miopenFloat8_fnuz, miopenFloat, miopenStatus_t::miopenStatusUnknownError),
        (miopenFloat, miopenBFloat8_fnuz, miopenStatus_t::miopenStatusUnknownError),
        (miopenInt64, miopenFloat, miopenStatus_t::miopenStatusUnknownError),
    ] {
        let (pd, gd, sd) = (tensor(pt, &[1]), tensor(gt, &[1]), tensor(miopenInt32, &[1]));
        let (pp, sc) = (dev(&[0u64]), dev(&[1i32]));
        let got = unsafe {
            miopenFusedAdam(
                h,
                pd,
                pp,
                gd,
                pp,
                pd,
                pp,
                pd,
                pp,
                nil(),
                null_mut(),
                nil(),
                null_mut(),
                1,
                0.1,
                0.9,
                0.99,
                0.0,
                1e-8,
                false,
                false,
                false,
                sd,
                sc,
                nil(),
                null(),
            )
        };
        assert_eq!(got, want, "{pt} {gt}");
        free(pp);
        free(sc);
    }
}

/// Transformers' AdamW (lr, beta1, beta2, weight decay, eps).
type Hyper = (f32, f32, f32, f32, f32);

/// Transformers' AdamW step size for a negative one: the learning rate without bias correction; with it, MIOpen's
/// kernel computes it from a device step in CTYPE from ocml's pow (kernels/MIOpenAdam.cpp:576-588), its host in float
/// from the C library's (solver/adam/transformers_adam_w.cpp:159-174).
fn t_step_size<C: Ctype>((lr, b1, b2, _, _): Hyper, step: u32, device: bool, correct: bool) -> f32 {
    if !correct {
        lr
    } else if device {
        let bc = |b: f32| C::of(bias_correction(b, step));
        C::of(lr.into()).mul(bc(b2).sqrt()).div(bc(b1)).to() as f32
    } else {
        let bc = |b: f32| (1.0 - f64::from(b).powf(step.into())) as f32;
        lr * bc(b2).sqrt() / bc(b1)
    }
}

/// One Transformers AdamW step on the CPU in `C` as kernels/new_adam.cu computes it (MIOpenAdam.cpp:405-439) with
/// step size `ss`, gradients divided by `scale`: (param, m, v).
fn tadam_ref<C: Ctype>([p, g, m, v]: [&[f64]; 4], scale: Option<f64>, ss: f32, hp: Hyper) -> [Vec<f64>; 3] {
    let (lr, b1, b2, wd, eps) = hp;
    let c = |x: f32| C::of(x.into());
    let lr_wd = c(lr * wd);
    let mut out = [p.to_vec(), m.to_vec(), v.to_vec()];
    for i in 0..p.len() {
        let mut gr = C::of(g[i]);
        if let Some(s) = scale {
            gr = gr.div(C::of(s));
        }
        let (mv, vv) = moments(C::of(m[i]), C::of(v[i]), gr, c(b1), c(b2), true);
        let pv = C::of(p[i]).sub(c(ss).mul(mv).div(vv.sqrt().add(c(eps))));
        out[0][i] = (-lr_wd).fma(pv, pv).to();
        out[1][i] = mv.to();
        out[2][i] = vv.to();
    }
    out
}

/// What a Transformers AdamW call takes besides the tensors: the step counter in device memory (none for the scalar
/// step), the scalar step, the step size, the int32 gradient scale and found-inf flag (mixed precision when either is
/// given) and whether to write a half copy of the parameters.
struct TCall {
    step_in: Option<i32>,
    step: u32,
    step_size: f32,
    scale: Option<i32>,
    inf: Option<bool>,
    fp16: bool,
}

/// miopenTransformersAdamWWithOutput over parameters of type `pt` and gradients of type `gt`: (param, m, v) out, the
/// half copy (empty without) and the step counter out (0 without).
fn tadam_out(
    h: miopenHandle_t,
    (pt, gt): (u32, u32),
    [p, g, m, v]: [&[f64]; 4],
    hp: Hyper,
    correct: bool,
    c: TCall,
) -> ([Vec<f64>; 3], Vec<u16>, i32) {
    let n = p.len();
    let (pd, gd, hd, sd, fd) = (
        tensor(pt, &[n]),
        tensor(gt, &[n]),
        tensor(miopenHalf, &[n]),
        tensor(miopenInt32, &[1]),
        tensor(miopenInt8, &[1]),
    );
    let (pi, gp, mi, vi) = (dev_as(pt, p), dev_as(gt, g), dev_as(pt, m), dev_as(pt, v));
    let z = vec![0.0; n];
    let (po, mo, vo) = (dev_as(pt, &z), dev_as(pt, &z), dev_as(pt, &z));
    let p16 = if c.fp16 { zeros::<u16>(n) } else { null_mut() };
    let (si, so) = match c.step_in {
        Some(s) => (dev(&[s]), zeros::<i32>(1)),
        None => (null_mut(), null_mut()),
    };
    let sc = c.scale.map_or(null_mut(), |s| dev(&[s]));
    let fi = c.inf.map_or(null_mut(), |f| dev(&[u8::from(f)]));
    let (lr, b1, b2, wd, eps) = hp;
    ok(unsafe {
        miopenTransformersAdamWWithOutput(
            h,
            pd,
            pi,
            pd,
            po,
            if c.fp16 { hd } else { nil() },
            p16,
            gd,
            gp,
            pd,
            mi,
            pd,
            mo,
            pd,
            vi,
            pd,
            vo,
            if c.step_in.is_some() { sd } else { nil() },
            si,
            if c.step_in.is_some() { sd } else { nil() },
            so,
            c.step,
            lr,
            b1,
            b2,
            wd,
            eps,
            c.step_size,
            correct,
            if c.scale.is_some() { sd } else { nil() },
            sc,
            if c.inf.is_some() { fd } else { nil() },
            fi,
        )
    });
    let half = if c.fp16 { host::<u16>(p16, n) } else { vec![] };
    let step = if c.step_in.is_some() { host::<i32>(so, 1)[0] } else { 0 };
    for q in [pi, gp, mi, vi, si, sc, fi] {
        if !q.is_null() {
            free(q);
        }
    }
    ([host_as(pt, po, n), host_as(pt, mo, n), host_as(pt, vo, n)], half, step)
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
    let hp = (lr, b1, b2, wd, eps);
    let w = |x: &[f32]| -> Vec<f64> { x.iter().map(|&x| x.into()).collect() };
    let (p64, g64, m64, v64) = (w(&p), w(&g), w(&m), w(&v));
    // In float; `device`: a negative step size computed by the kernel from a device step, else by the host.
    let reference = |step: u32, step_size: f32, correct: bool, device: bool| -> [Vec<f32>; 3] {
        let ss = if step_size >= 0.0 { step_size } else { t_step_size::<f32>(hp, step, device, correct) };
        tadam_ref::<f32>([&p64, &g64, &m64, &v64], None, ss, hp).map(|r| r.iter().map(|&x| x as f32).collect())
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
        let want = reference(4, -1.0, correct, false);
        same(&get(pp, n), &want[0]);
        same(&get(mp, n), &want[1]);
        same(&get(vp, n), &want[2]);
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
    let want = reference(3, 5e-3, true, true);
    same(&get(po, n), &want[0]);
    same(&get(mo, n), &want[1]);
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
    same(&get(po2, n), &reference(3, -1.0, true, true)[0]);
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

    // Double parameters (CTYPE double, the gradient's products fused into the moments; values in thirds, so that the
    // products round): the host's float step size at step 4, then the kernel's double one from the device step 6
    // (step 7).
    let third = |x: &[f64]| -> Vec<f64> { x.iter().map(|x| x / 3.0).collect() };
    let (p3, g3, m3, v3) = (third(&p64), third(&g64), third(&m64), third(&v64));
    let ins = [&p3[..], &g3, &m3, &v3];
    let c = TCall { step_in: None, step: 4, step_size: -1.0, scale: None, inf: None, fp16: false };
    let (got, _, _) = tadam_out(h, (miopenDouble, miopenDouble), ins, hp, true, c);
    let want = tadam_ref::<f64>(ins, None, t_step_size::<f64>(hp, 4, false, true), hp);
    for (gv, wv) in got.iter().zip(&want) {
        same64(gv, wv);
    }
    let c = TCall { step_in: Some(6), step: 0, step_size: -1.0, scale: None, inf: None, fp16: false };
    let (got, _, step) = tadam_out(h, (miopenDouble, miopenDouble), ins, hp, true, c);
    let want = tadam_ref::<f64>(ins, None, t_step_size::<f64>(hp, 7, true, true), hp);
    for (gv, wv) in got.iter().zip(&want) {
        same64(gv, wv);
    }
    assert_eq!(step, 7);

    // Mixed precision: float or half parameters with half gradients scaled by 8 and a half copy of the parameters,
    // the scalar step 5 (TransformersAmpAdamWContiguous) and the device step 4 (...WithStep); a found infinity copies
    // the inputs and keeps the counter.
    let gs: Vec<f64> = rh(&g.iter().map(|x| x * 8.0).collect::<Vec<_>>()).iter().map(|&x| x.into()).collect();
    let ph: Vec<f64> = rh(&p).iter().map(|&x| x.into()).collect();
    let (mh, vh): (Vec<f64>, Vec<f64>) = (w(&rh(&m)), w(&rh(&v)));
    for (pt, ins) in [(miopenFloat, [&p64[..], &gs, &m64, &v64]), (miopenHalf, [&ph[..], &gs, &mh, &vh])] {
        for (step_in, inf) in [(None, false), (Some(4), false), (None, true), (Some(4), true)] {
            let c = TCall { step_in, step: 5, step_size: -1.0, scale: Some(8), inf: Some(inf), fp16: true };
            let (got, half, step) = tadam_out(h, (pt, miopenHalf), ins, hp, true, c);
            let want = if inf {
                [ins[0].to_vec(), ins[2].to_vec(), ins[3].to_vec()]
            } else {
                tadam_ref::<f32>(ins, Some(8.0), t_step_size::<f32>(hp, 5, step_in.is_some(), true), hp)
            };
            let stored: Vec<Vec<f64>> = want.iter().map(|w| w.iter().map(|&x| stored_as(pt, x)).collect()).collect();
            for (gv, wv) in got.iter().zip(&stored) {
                same64(gv, wv);
            }
            assert_eq!(half, stored[0].iter().map(|&x| ocml::f2h(x as f32)).collect::<Vec<_>>());
            assert_eq!(
                step,
                if step_in.is_none() {
                    0
                } else if inf {
                    4
                } else {
                    5
                }
            );
        }
    }
}

/// MIOpen's split of a two-pass reduction of `len` values into each of `n` outputs (layernorm/utils.hpp:57-83,
/// reduce/utils.hpp:37-64), 0 for none: 256 * 4 work items a compute unit wanted.
fn miopen_split(n: usize, len: usize) -> usize {
    let need = 256 * 4 * cuda::multiprocessors();
    if n > need || n * len <= need {
        return 0;
    }
    let mut p = 1;
    while p * n < need && (p as f64) < (len as f64).sqrt() {
        p *= 2;
    }
    p
}

/// Workspace queries answer MIOpen 7.2.4's sizes, the device's multiprocessors standing for its compute units:
/// split layer-normalization backward passes and sum reductions, PReLU's backward pass and the reduced losses
/// (`MultiBufferWorkspaceTraits`, parts padded to 256 bytes), `SIZE_MAX` where MIOpen has no solver.
#[test]
fn workspace_sizes_as_miopen() {
    use zlocm_dnn_sys::miopenLossReductionMode_t::*;
    use zlocm_dnn_sys::miopenReduceCalculationOp_t::*;
    let Some(h) = handle() else { return };
    let pad = |b: usize| b.next_multiple_of(256);
    let mut size = 7;
    // Layer normalization backward over 4096 rows of 64 floats: two partial sums of each column per split.
    let (xd, wd, md) = (f32_tensor(&[4096, 64]), f32_tensor(&[64]), f32_tensor(&[4096]));
    ok(unsafe {
        miopenGetLayerNormBackwardWorkspaceSize(h, MIOPEN_WEIGHT_BIAS, xd, xd, wd, md, md, 1, xd, wd, wd, &mut size)
    });
    let split = miopen_split(64, 4096);
    assert!(split > 0);
    assert_eq!(size, 2 * split * 64 * 4);
    ok(unsafe {
        miopenGetT5LayerNormBackwardWorkspaceSize(h, MIOPEN_WEIGHT_BIAS_T5, xd, xd, wd, md, xd, wd, &mut size)
    });
    assert_eq!(size, split * 64 * 4);
    // Half: the same in 2-byte elements.
    let (hd, hw, hm) = (tensor(miopenHalf, &[4096, 64]), tensor(miopenHalf, &[64]), tensor(miopenHalf, &[4096]));
    ok(unsafe {
        miopenGetLayerNormBackwardWorkspaceSize(h, MIOPEN_WEIGHT_BIAS, hd, hd, hw, hm, hm, 1, hd, hw, hw, &mut size)
    });
    assert_eq!(size, 2 * split * 64 * 2);

    // Sum and product over dimension 1 of 64 into 8192 outputs: a partial result of each output per split.
    let (x3, y3) = (f32_tensor(&[8192, 64, 1]), f32_tensor(&[8192, 1]));
    for op in [MIOPEN_REDUCE_CALCULATION_SUM, MIOPEN_REDUCE_CALCULATION_PROD] {
        ok(unsafe { miopenGetReduceCalculationWorkspaceSize(h, x3, 1, op, y3, &mut size) });
        assert_eq!(size, miopen_split(8192, 64) * 8192 * 4);
    }
    // Reducing the last dimension: no solver.
    ok(unsafe {
        miopenGetReduceCalculationWorkspaceSize(
            h,
            x3,
            2,
            MIOPEN_REDUCE_CALCULATION_SUM,
            f32_tensor(&[8192, 64]),
            &mut size,
        )
    });
    assert_eq!(size, usize::MAX);
    // A small reduction, unsplit.
    ok(unsafe {
        miopenGetReduceCalculationWorkspaceSize(
            h,
            f32_tensor(&[4, 5, 6]),
            1,
            MIOPEN_REDUCE_CALCULATION_SUM,
            f32_tensor(&[4, 6]),
            &mut size,
        )
    });
    assert_eq!(size, 0);

    // PReLU backward: one weight, a float per element and per 256 (any number of dimensions); per-channel weights,
    // a float per element.
    let px = f32_tensor(&[3, 100]);
    ok(unsafe { miopenGetPReLUBackwardWorkspaceSize(h, px, f32_tensor(&[1]), &mut size) });
    assert_eq!(size, pad(1200) + pad(8));
    ok(unsafe { miopenGetPReLUBackwardWorkspaceSize(h, px, f32_tensor(&[100]), &mut size) });
    assert_eq!(size, 1200);
    ok(unsafe { miopenGetPReLUBackwardWorkspaceSize(h, f32_tensor(&[2, 1, 1, 1, 1, 3]), f32_tensor(&[1]), &mut size) });
    assert_eq!(size, pad(24) + pad(4));

    // Reduced losses: a float per item and per 256 items.
    let (sd, od) = (f32_tensor(&[1000]), f32_tensor(&[1]));
    ok(unsafe { miopenGetSoftMarginLossForwardWorkspaceSize(h, sd, sd, od, MIOPEN_LOSS_REDUCTION_SUM, &mut size) });
    assert_eq!(size, pad(4000) + pad(16));
    let (id, td, mw) = (f32_tensor(&[10, 5]), tensor(miopenInt64, &[10]), f32_tensor(&[5]));
    ok(unsafe {
        miopenGetMultiMarginLossForwardWorkspaceSize(h, id, td, mw, od, 1, 1.0, MIOPEN_LOSS_REDUCTION_MEAN, &mut size)
    });
    assert_eq!(size, pad(40) + pad(4));
}

/// Soft-margin loss, PReLU's backward pass and getitem past five dimensions. The first two address every element
/// by its own index in each tensor, at any rank; MIOpen's kernels view such tensors through
/// `get_inner_expanded_tv<5>` (the first five lengths and strides, the first index running over every element), which
/// reads and writes the wrong elements and past the tensor (for a packed one too). Getitem, whose kernel has five
/// dimensions, refuses them (`miopenStatusBadParm`).
#[test]
fn six_dimensions() {
    use zlocm_dnn_sys::miopenLossReductionMode_t::*;
    let Some(h) = handle() else { return };
    let lens = [2, 3, 1, 1, 1, 2];
    // Two layouts of the 12 elements, and the packed one.
    let (sa, sb, sp) = ([3, 1, 1, 1, 1, 6], [1, 4, 4, 4, 4, 2], [6, 2, 2, 2, 2, 1]);
    let (da, db) = (strided(miopenFloat, &lens, &sa), strided(miopenFloat, &lens, &sb));
    let n = 12;
    let (a, b) = (|g| offset(g, &lens, &sa), |g| offset(g, &lens, &sb));
    let i: Vec<f32> = data(n, 70);
    let t: Vec<f32> = data(n, 71).iter().map(|v| if *v > 0.0 { 1.0 } else { -1.0 }).collect();
    let (ip, tp) = (dev(&i), dev(&t));
    // Soft-margin loss forward, unreduced: o[b(g)] = log1p(exp(-i[a(g)] t[b(g)])).
    let l = |g: usize| ocml::log1pf(ocml::expf(-i[a(g)] * t[b(g)]));
    let mut want = vec![0.0; n];
    for g in 0..n {
        want[b(g)] = l(g);
    }
    let op = zeros::<f32>(n);
    ok(unsafe { miopenSoftMarginLossForward(h, da, ip, db, tp, db, op, MIOPEN_LOSS_REDUCTION_NONE, null_mut(), 0) });
    same(&get(op, n), &want);
    // Summed.
    let od = f32_tensor(&[1]);
    let mut size = 0;
    ok(unsafe { miopenGetSoftMarginLossForwardWorkspaceSize(h, da, db, od, MIOPEN_LOSS_REDUCTION_SUM, &mut size) });
    let (ws, sp1) = (zeros::<u8>(size), zeros::<f32>(1));
    ok(unsafe { miopenSoftMarginLossForward(h, da, ip, db, tp, od, sp1, MIOPEN_LOSS_REDUCTION_SUM, ws, size) });
    same(&get(sp1, 1), &[loss_sum(&(0..n).map(l).collect::<Vec<_>>())]);
    // Backward, unreduced: d[b(g)] = -t / (exp(i t) + 1) dy[b(g)].
    let dy = data(n, 72);
    let (dyp, dp) = (dev(&dy), zeros::<f32>(n));
    ok(unsafe { miopenSoftMarginLossBackward(h, da, ip, db, tp, db, dyp, db, dp, MIOPEN_LOSS_REDUCTION_NONE) });
    let mut want = vec![0.0; n];
    for g in 0..n {
        let (x, y) = (i[a(g)], t[b(g)]);
        want[b(g)] = -y / (ocml::expf(x * y) + 1.0) * dy[b(g)];
    }
    same(&peek::<f32>(dp, n), &want);
    // A packed 6-dimension tensor: its 12 elements in order.
    let packed = strided(miopenFloat, &lens, &sp);
    ok(unsafe {
        miopenSoftMarginLossForward(h, packed, ip, packed, tp, packed, dp, MIOPEN_LOSS_REDUCTION_NONE, null_mut(), 0)
    });
    same(&peek::<f32>(dp, n), &(0..n).map(|g| ocml::log1pf(ocml::expf(-i[g] * t[g]))).collect::<Vec<_>>());

    // PReLU backward, a weight per channel (dimension 1: (g / 2) % 3).
    let w = data(3, 73);
    let (wp, dxp, dwp) = (dev(&w), zeros::<f32>(n), zeros::<f32>(3));
    let wd = f32_tensor(&[3]);
    let mut wss = 0;
    ok(unsafe { miopenGetPReLUBackwardWorkspaceSize(h, da, wd, &mut wss) });
    let wsp = zeros::<u8>(wss);
    ok(unsafe { miopenPReLUBackward(h, wsp, wss, da, ip, wd, wp, db, dyp, db, dxp, wd, dwp) });
    let mut wdx = vec![0.0; n];
    for g in 0..n {
        let (x, c) = (i[a(g)], g / 2 % 3);
        wdx[b(g)] = if x > 0.0 { dy[b(g)] } else { w[c] * dy[b(g)] };
    }
    same(&get(dxp, n), &wdx);
    // The weight gradients sum each channel's elements over outer (2) and inner (12 / 2 / 3).
    let collected: Vec<f32> = (0..n).map(|g| prelu_collect(&[i[a(g)]], &[dy[b(g)]])[0]).collect();
    same(&get(dwp, 3), &reduce_1d_sum(&collected, 3, 2, 2));

    // Getitem of 6-dimension tensors: refused.
    let id = tensor(miopenInt32, &[2]);
    let (ip2, ep) = (dev(&[0i32, 1]).cast_const(), zeros::<i32>(1));
    let (wsg, dims) = (zeros::<u8>(64), [0i32]);
    let st = unsafe {
        miopenGetitemBackward(
            h,
            wsg,
            64,
            db,
            dyp,
            1,
            &id,
            &ip2,
            da,
            dp,
            tensor(miopenInt32, &[1]),
            ep,
            1,
            dims.as_ptr(),
            0,
            null(),
            0,
        )
    };
    assert_eq!(st, BAD);
    for p in [ip, tp, dyp, wp, ws, wsp, wsg, ep, dp] {
        free(p);
    }
    free(ip2.cast_mut());
}
