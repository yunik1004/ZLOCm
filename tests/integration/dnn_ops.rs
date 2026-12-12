//! zlocm-dnn (`ops`): MIOpen's activations, tensor operations, softmax and reductions through the library's C
//! functions, against CPU references. Returns early, passing, without a CUDA device or cuDNN.

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dnn.rs"]
mod dnn;
#[path = "common/num.rs"]
mod num;

use dnn::*;
use std::ptr::null_mut;
use zlocm_dnn::*;

const SHAPE: [usize; 4] = [2, 3, 4, 5];
const N: usize = 120;

/// MIOpen's activation of `x` (alpha, beta, gamma as the descriptor's).
fn activ(mode: u32, x: f64, a: f64, b: f64, g: f64) -> f64 {
    match mode {
        0 => x,
        1 => 1.0 / (1.0 + (-x).exp()),
        2 => b * (a * x).tanh(),
        3 => x.max(0.0),
        4 => {
            if x > 0.0 {
                x + (-x).exp().ln_1p()
            } else {
                x.exp().ln_1p()
            }
        }
        5 => x.abs(),
        6 => {
            let arg = a + b * x;
            if arg <= 1e-6 { 0.0 } else { arg.powf(g) }
        }
        7 => x.max(0.0).min(a),
        8 => {
            if x > 0.0 {
                x
            } else {
                a * x
            }
        }
        9 => {
            if x > 0.0 {
                x
            } else {
                a * (x.exp() - 1.0)
            }
        }
        _ => x.min(b).max(a),
    }
}

/// Its derivative times dy, from x and y.
fn activ_diff(mode: u32, dy: f64, x: f64, y: f64, a: f64, b: f64, g: f64) -> f64 {
    match mode {
        0 => dy,
        1 => dy * y * (1.0 - y),
        2 => dy * a * (b - y * y / b),
        3 => {
            if x > 0.0 {
                dy
            } else {
                0.0
            }
        }
        4 => dy * x.exp() / (x.exp() + 1.0),
        5 => dy * x.signum(),
        6 => {
            let arg = a + b * x;
            if arg <= 1e-6 { 0.0 } else { dy * b * g * y / arg }
        }
        7 => {
            if x > 0.0 && x <= a {
                dy
            } else {
                0.0
            }
        }
        8 => dy * if x > 0.0 { 1.0 } else { a },
        9 => dy * if x > 0.0 { 1.0 } else { y + a },
        _ => {
            if x > a && x <= b {
                dy
            } else {
                0.0
            }
        }
    }
}

fn activation_desc(mode: u32, a: f64, b: f64, g: f64) -> miopenActivationDescriptor_t {
    let mut d = null_mut();
    ok(unsafe { miopenCreateActivationDescriptor(&mut d) });
    ok(unsafe { miopenSetActivationDescriptor(d, mode, a, b, g) });
    d
}

#[test]
fn activations_all_modes() {
    let Some(h) = handle() else { return };
    let t = f32_tensor(&SHAPE);
    let x: Vec<f32> = data(N, 1).iter().map(|v| v * 2.0).collect();
    let dy = data(N, 2);
    let (xp, dyp) = (dev(&x), dev(&dy));
    let (one, zero) = (1.0f32, 0.0f32);
    for mode in 0..=10u32 {
        for &(a, b, g) in &[(0.7, 1.3, 2.0), (1.0, 1.0, 1.0)] {
            let (a, b, g) = if mode == 10 { (-0.4, 0.6, 0.0) } else { (a, b, g) };
            let d = activation_desc(mode, a, b, g);
            let (mut m, mut ga, mut gb, mut gg) = (99, 0.0, 0.0, 0.0);
            ok(unsafe { miopenGetActivationDescriptor(d, &mut m, &mut ga, &mut gb, &mut gg) });
            assert_eq!((m, ga, gb, gg), (mode, a, b, g));
            // y = 1 * f(x) + 0.5 * y0, then dx = f'(x) dy.
            let y0 = data(N, 3);
            let yp = dev(&y0);
            let half = 0.5f32;
            ok(unsafe { miopenActivationForward(h, d, ab(&one, &half).0, t, xp, ab(&one, &half).1, t, yp) });
            let y: Vec<f32> = peek(yp, N);
            let want: Vec<f32> =
                x.iter().zip(&y0).map(|(&v, &o)| (activ(mode, v as f64, a, b, g) + 0.5 * o as f64) as f32).collect();
            close(&y, &want, 1e-4);
            ok(unsafe { miopenActivationForward(h, d, ab(&one, &zero).0, t, xp, ab(&one, &zero).1, t, yp) });
            let y: Vec<f32> = peek(yp, N);
            let dxp = zeros::<f32>(N);
            let (al, be) = ab(&one, &zero);
            ok(unsafe { miopenActivationBackward(h, d, al, t, yp, t, dyp, t, xp, be, t, dxp) });
            let dx: Vec<f32> = host(dxp, N);
            let want: Vec<f32> =
                (0..N).map(|i| activ_diff(mode, dy[i] as f64, x[i] as f64, y[i] as f64, a, b, g) as f32).collect();
            close(&dx, &want, 1e-3);
            free(yp);
            ok(unsafe { miopenDestroyActivationDescriptor(d) });
        }
    }
    free(xp);
    free(dyp);
}

#[test]
fn activation_half_and_strided() {
    use miopenDataType_t::*;
    let Some(h) = handle() else { return };
    let x = data(N, 4);
    let (one, zero) = (1.0f32, 0.0f32);
    let (al, be) = ab(&one, &zero);
    for mode in [3u32, 8, 4] {
        let d = activation_desc(mode, 0.1, 1.0, 1.0);
        let t = tensor(miopenHalf, &SHAPE);
        let xh: Vec<u16> = x.iter().map(|&v| num::half(v)).collect();
        let (xp, yp) = (dev(&xh), zeros::<u16>(N));
        ok(unsafe { miopenActivationForward(h, d, al, t, xp, be, t, yp) });
        let y: Vec<f32> = host::<u16>(yp, N).into_iter().map(num::from_f16).collect();
        let want: Vec<f32> = xh.iter().map(|&v| activ(mode, num::from_f16(v) as f64, 0.1, 1.0, 1.0) as f32).collect();
        close(&y, &want, 2e-3);
        free(xp);
    }
    // A strided input (every other element of the innermost dimension) into a packed output.
    let d = activation_desc(9, 0.5, 0.0, 0.0);
    let big = data(2 * N, 5);
    let xs = strided(miopenDataType_t::miopenFloat, &SHAPE, &[120, 40, 10, 2]);
    let t = f32_tensor(&SHAPE);
    let (xp, yp) = (dev(&big), zeros::<f32>(N));
    ok(unsafe { miopenActivationForward(h, d, al, xs, xp, be, t, yp) });
    let y: Vec<f32> = host(yp, N);
    let want: Vec<f32> = (0..N).map(|i| activ(9, big[2 * i] as f64, 0.5, 0.0, 0.0) as f32).collect();
    close(&y, &want, 1e-5);
    free(xp);
}

#[test]
fn tensor_operations() {
    use miopenDataType_t::*;
    let Some(h) = handle() else { return };
    let a = data(N, 6);
    let b = data(3, 7);
    let c0 = data(N, 8);
    let (ta, tb) = (f32_tensor(&SHAPE), f32_tensor(&[1, 3, 1, 1]));
    let (a1, a2, be) = (2.0f32, 0.5f32, 1.0f32);
    for op in 0..4u32 {
        let (ap, bp, cp) = (dev(&a), dev(&b), dev(&c0));
        ok(unsafe {
            miopenOpTensor(
                h,
                op,
                (&a1 as *const f32).cast(),
                ta,
                ap,
                (&a2 as *const f32).cast(),
                tb,
                bp,
                (&be as *const f32).cast(),
                ta,
                cp,
            )
        });
        let c: Vec<f32> = host(cp, N);
        let want: Vec<f32> = (0..N)
            .map(|i| {
                let (x, y) = (2.0 * a[i], 0.5 * b[(i / 20) % 3]);
                let r = match op {
                    0 => x + y,
                    1 => x * y,
                    2 => x.min(y),
                    _ => x.max(y),
                };
                r + c0[i]
            })
            .collect();
        close(&c, &want, 1e-5);
        free(ap);
        free(bp);
    }
    // Set and scale, floating point and integer.
    let p = zeros::<f32>(N);
    let v = 2.5f32;
    ok(unsafe { miopenSetTensor(h, ta, p, (&v as *const f32).cast()) });
    let s = -2.0f32;
    ok(unsafe { miopenScaleTensor(h, ta, p, (&s as *const f32).cast()) });
    assert!(host::<f32>(p, N).iter().all(|&x| x == -5.0));
    let ti = tensor(miopenInt32, &SHAPE);
    let p = zeros::<i32>(N);
    let v = 7i32;
    ok(unsafe { miopenSetTensor(h, ti, p, (&v as *const i32).cast()) });
    let s = 3i32;
    ok(unsafe { miopenScaleTensor(h, ti, p, (&s as *const i32).cast()) });
    assert!(host::<i32>(p, N).iter().all(|&x| x == 21));
    let th = tensor(miopenHalf, &SHAPE);
    let p = dev(&vec![num::half(1.5); N]);
    let s = num::half(-2.0);
    ok(unsafe { miopenScaleTensor(h, th, p, (&s as *const u16).cast()) });
    assert!(host::<u16>(p, N).iter().all(|&x| num::from_f16(x) == -3.0));
    // Transform: strided float with alpha and beta; integer copy.
    let big = data(2 * N, 9);
    let xs = strided(miopenFloat, &SHAPE, &[120, 40, 10, 2]);
    let (xp, yp) = (dev(&big), dev(&c0));
    let (al, bt) = (3.0f32, -1.0f32);
    ok(unsafe { miopenTransformTensor(h, (&al as *const f32).cast(), xs, xp, (&bt as *const f32).cast(), ta, yp) });
    let y: Vec<f32> = host(yp, N);
    let want: Vec<f32> = (0..N).map(|i| 3.0 * big[2 * i] - c0[i]).collect();
    close(&y, &want, 1e-5);
    free(xp);
    let xi: Vec<i32> = (0..N as i32).collect();
    let (xp, yp) = (dev(&xi), zeros::<i32>(N));
    let (al, bt) = (2.0f32, 0.0f32);
    ok(unsafe { miopenTransformTensor(h, (&al as *const f32).cast(), ti, xp, (&bt as *const f32).cast(), ti, yp) });
    assert_eq!(host::<i32>(yp, N), xi.iter().map(|v| 2 * v).collect::<Vec<_>>());
    free(xp);
}

/// Softmax over C (channel mode) or C, H, W (instance mode) of N, C, H, W data; log-softmax for algorithm 2.
fn softmax_ref(x: &[f32], algo: u32, mode: u32) -> Vec<f32> {
    let (n, c, s) = (SHAPE[0], SHAPE[1], SHAPE[2] * SHAPE[3]);
    let mut y = vec![0.0; x.len()];
    let groups: Vec<Vec<usize>> = if mode == 1 {
        (0..n).flat_map(|i| (0..s).map(move |p| (0..c).map(|k| (i * c + k) * s + p).collect())).collect()
    } else {
        (0..n).map(|i| (i * c * s..(i + 1) * c * s).collect()).collect()
    };
    for g in groups {
        let m = g.iter().map(|&i| x[i] as f64).fold(f64::MIN, f64::max);
        let sum: f64 = g.iter().map(|&i| (x[i] as f64 - m).exp()).sum();
        for &i in &g {
            y[i] = if algo == 2 { (x[i] as f64 - m - sum.ln()) as f32 } else { ((x[i] as f64 - m).exp() / sum) as f32 };
        }
    }
    y
}

#[test]
fn softmax() {
    let Some(h) = handle() else { return };
    let t = f32_tensor(&SHAPE);
    let x = data(N, 10);
    let dy = data(N, 11);
    let (one, zero) = (1.0f32, 0.0f32);
    let (al, be) = ab(&one, &zero);
    let (xp, dyp) = (dev(&x), dev(&dy));
    for algo in 0..3u32 {
        for mode in 0..2u32 {
            let yp = zeros::<f32>(N);
            ok(unsafe { miopenSoftmaxForward_V2(h, al, t, xp, be, t, yp, algo, mode) });
            let y: Vec<f32> = peek(yp, N);
            let want = softmax_ref(&x, algo, mode);
            close(&y, &want, 1e-5);
            let dxp = zeros::<f32>(N);
            ok(unsafe { miopenSoftmaxBackward_V2(h, al, t, yp, t, dyp, be, t, dxp, algo, mode) });
            let dx: Vec<f32> = host(dxp, N);
            // dx = y * (dy - sum(dy y)) or, for log-softmax, dy - exp(y) sum(dy).
            let (n, c, s) = (SHAPE[0], SHAPE[1], SHAPE[2] * SHAPE[3]);
            let groups: Vec<Vec<usize>> = if mode == 1 {
                (0..n).flat_map(|i| (0..s).map(move |p| (0..c).map(|k| (i * c + k) * s + p).collect())).collect()
            } else {
                (0..n).map(|i| (i * c * s..(i + 1) * c * s).collect()).collect()
            };
            let mut want = vec![0.0f32; N];
            for g in groups {
                if algo == 2 {
                    let sum: f32 = g.iter().map(|&i| dy[i]).sum();
                    for &i in &g {
                        want[i] = dy[i] - y[i].exp() * sum;
                    }
                } else {
                    let sum: f32 = g.iter().map(|&i| dy[i] * y[i]).sum();
                    for &i in &g {
                        want[i] = y[i] * (dy[i] - sum);
                    }
                }
            }
            close(&dx, &want, 1e-5);
            free(yp);
        }
    }
    let yp = zeros::<f32>(N);
    ok(unsafe { miopenSoftmaxForward(h, al, t, xp, be, t, yp) });
    close(&peek::<f32>(yp, N), &softmax_ref(&x, 1, 1), 1e-5);
    let dxp = zeros::<f32>(N);
    ok(unsafe { miopenSoftmaxBackward(h, al, t, yp, t, dyp, be, t, dxp) });
    assert!(host::<f32>(dxp, N).iter().any(|&v| v != 0.0));
    let mut d = null_mut();
    ok(unsafe { miopenCreateSoftmaxDescriptor(&mut d) });
    ok(unsafe { miopenSetSoftmaxDescriptor(d, 0.5, 0.25, 2, 0) });
    let (mut a, mut b, mut g, mut m) = (0.0, 0.0, 9, 9);
    ok(unsafe { miopenGetSoftmaxDescriptor(d, &mut a, &mut b, &mut g, &mut m) });
    assert_eq!((a, b, g, m), (0.5, 0.25, 2, 0));
}

#[test]
fn reductions() {
    use miopenReduceTensorOp_t::*;
    let Some(h) = handle() else { return };
    let x = data(N, 12);
    let (ta, tc) = (f32_tensor(&SHAPE), f32_tensor(&[2, 1, 4, 1]));
    let xp = dev(&x);
    let (one, zero) = (1.0f32, 0.0f32);
    let (al, be) = ab(&one, &zero);
    for op in [
        MIOPEN_REDUCE_TENSOR_ADD,
        MIOPEN_REDUCE_TENSOR_MUL,
        MIOPEN_REDUCE_TENSOR_MIN,
        MIOPEN_REDUCE_TENSOR_MAX,
        MIOPEN_REDUCE_TENSOR_AMAX,
        MIOPEN_REDUCE_TENSOR_AVG,
        MIOPEN_REDUCE_TENSOR_NORM1,
        MIOPEN_REDUCE_TENSOR_NORM2,
    ] {
        let mut d = null_mut();
        ok(unsafe { miopenCreateReduceTensorDescriptor(&mut d) });
        let idx = u32::from(matches!(op, MIOPEN_REDUCE_TENSOR_MIN | MIOPEN_REDUCE_TENSOR_MAX));
        ok(unsafe { miopenSetReduceTensorDescriptor(d, op, miopenDataType_t::miopenFloat, 0, idx, 0) });
        let (mut o, mut c, mut nan, mut i, mut it) = (99, 99, 99, 99, 99);
        ok(unsafe { miopenGetReduceTensorDescriptor(d, &mut o, &mut c, &mut nan, &mut i, &mut it) });
        assert_eq!((o, c, nan, i, it), (op, miopenDataType_t::miopenFloat, 0, idx, 0));
        let (mut isz, mut wsz) = (0, 0);
        ok(unsafe { miopenGetReductionIndicesSize(h, d, ta, tc, &mut isz) });
        ok(unsafe { miopenGetReductionWorkspaceSize(h, d, ta, tc, &mut wsz) });
        assert_eq!(isz, if idx == 1 { 8 * 4 } else { 0 });
        let (ip, wp, cp) = (zeros::<u8>(isz), zeros::<u8>(wsz), zeros::<f32>(8));
        ok(unsafe { miopenReduceTensor(h, d, ip, isz, wp, wsz, al, ta, xp, be, tc, cp) });
        let c: Vec<f32> = host(cp, 8);
        let mut want = vec![];
        let mut want_idx = vec![];
        for n in 0..2 {
            for hh in 0..4 {
                let vals: Vec<(usize, f32)> = (0..3)
                    .flat_map(|ch| (0..5).map(move |w| (ch, w)))
                    .map(|(ch, w)| (ch * 5 + w, x[((n * 3 + ch) * 4 + hh) * 5 + w]))
                    .collect();
                let v = vals.iter().map(|p| p.1);
                want.push(match op {
                    MIOPEN_REDUCE_TENSOR_ADD => v.sum(),
                    MIOPEN_REDUCE_TENSOR_MUL => v.product(),
                    MIOPEN_REDUCE_TENSOR_MIN => v.fold(f32::MAX, f32::min),
                    MIOPEN_REDUCE_TENSOR_MAX => v.fold(f32::MIN, f32::max),
                    MIOPEN_REDUCE_TENSOR_AMAX => v.map(f32::abs).fold(0.0, f32::max),
                    MIOPEN_REDUCE_TENSOR_AVG => v.sum::<f32>() / 15.0,
                    MIOPEN_REDUCE_TENSOR_NORM1 => v.map(f32::abs).sum(),
                    _ => v.map(|a| a * a).sum::<f32>().sqrt(),
                });
                let best = vals
                    .iter()
                    .max_by(
                        |a, b| if op == MIOPEN_REDUCE_TENSOR_MIN { b.1.total_cmp(&a.1) } else { a.1.total_cmp(&b.1) },
                    )
                    .unwrap();
                want_idx.push(best.0 as i32);
            }
        }
        close(&c, &want, 1e-5);
        if idx == 1 {
            assert_eq!(host::<i32>(ip, 8), want_idx, "indices of op {op}");
        } else {
            free(ip);
        }
        free(wp);
        ok(unsafe { miopenDestroyReduceTensorDescriptor(d) });
    }
    free(xp);
}
