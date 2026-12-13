//! zlocm-dnn (`ops`): MIOpen's activations, tensor operations, softmax and reductions through the library's C
//! functions, against CPU references. Fails without a CUDA device or cuDNN.

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dnn.rs"]
mod dnn;
#[path = "common/num.rs"]
mod num;
#[path = "common/ocml.rs"]
mod ocml;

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
            // MIOpen's gradient of the power mode leaves out dy (activation_functions.h:359-373).
            let _ = dy;
            if arg <= 1e-6 { 0.0 } else { b * g * y / arg }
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
            // MIOpen takes alpha 1 and beta 0 only; its clamp mode's forward kernel does not build.
            let y0 = data(N, 3);
            let yp = dev(&y0);
            let half = 0.5f32;
            let st = unsafe { miopenActivationForward(h, d, ab(&one, &half).0, t, xp, ab(&one, &half).1, t, yp) };
            assert_eq!(st, miopenStatus_t::miopenStatusUnknownError);
            if mode == 10 {
                let st = unsafe { miopenActivationForward(h, d, ab(&one, &zero).0, t, xp, ab(&one, &zero).1, t, yp) };
                assert_eq!(st, miopenStatus_t::miopenStatusUnknownError);
                // The gradient runs; y is f(x).
                let yv: Vec<f32> = x.iter().map(|&v| activ(mode, v as f64, a, b, g) as f32).collect();
                free(yp);
                let yp = dev(&yv);
                let dxp = zeros::<f32>(N);
                let (al, be) = ab(&one, &zero);
                ok(unsafe { miopenActivationBackward(h, d, al, t, yp, t, dyp, t, xp, be, t, dxp) });
                let dx: Vec<f32> = host(dxp, N);
                let want: Vec<f32> =
                    (0..N).map(|i| activ_diff(mode, dy[i] as f64, x[i] as f64, yv[i] as f64, a, b, g) as f32).collect();
                close(&dx, &want, 1e-3);
                free(yp);
                ok(unsafe { miopenDestroyActivationDescriptor(d) });
                continue;
            }
            ok(unsafe { miopenActivationForward(h, d, ab(&one, &zero).0, t, xp, ab(&one, &zero).1, t, yp) });
            let y: Vec<f32> = peek(yp, N);
            let dxp = zeros::<f32>(N);
            let (al, be) = ab(&one, &zero);
            let two = 2.0f32;
            assert_eq!(
                unsafe { miopenActivationBackward(h, d, ab(&two, &zero).0, t, yp, t, dyp, t, xp, be, t, dxp) },
                miopenStatus_t::miopenStatusUnknownError
            );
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

/// What MIOpen 7.2.4's activation solvers take (solver/activ/fwd_0.cpp, fwd_1.cpp, bwd_0.cpp): equal element
/// counts; all packed, any rank, each read in memory order; otherwise 1 to 4 dimensions forward, or 2 to 5 with
/// all but the last two of length 1 and rows not packed (both directions). Anything else is "No solver found".
#[test]
fn activation_solver_limits() {
    use miopenDataType_t::*;
    use miopenStatus_t::*;
    let Some(h) = handle() else { return };
    let (one, zero) = (1.0f32, 0.0f32);
    let (al, be) = ab(&one, &zero);
    let d = activation_desc(9, 0.5, 0.0, 0.0);
    let f = |v: f32| activ(9, v as f64, 0.5, 0.0, 0.0) as f32;
    let big = data(2 * N, 60);
    let xp = dev(&big);
    // x packed NHWC, y packed NCHW: elementwise in memory order.
    let xs = strided(miopenFloat, &SHAPE, &[60, 1, 15, 3]);
    let t = f32_tensor(&SHAPE);
    let yp = zeros::<f32>(N);
    ok(unsafe { miopenActivationForward(h, d, al, xs, xp, be, t, yp) });
    let want: Vec<f32> = big[..N].iter().map(|&v| f(v)).collect();
    close(&peek::<f32>(yp, N), &want, 1e-5);
    // 9 packed dimensions; packed tensors of other lengths but as many elements.
    let t9 = f32_tensor(&[2, 1, 3, 1, 2, 1, 2, 1, 5]);
    ok(unsafe { miopenActivationForward(h, d, al, t9, xp, be, t9, yp) });
    close(&peek::<f32>(yp, N), &want, 1e-5);
    ok(unsafe { miopenActivationForward(h, d, al, f32_tensor(&[N]), xp, be, f32_tensor(&[2, 60]), yp) });
    close(&peek::<f32>(yp, N), &want, 1e-5);
    assert_eq!(
        unsafe { miopenActivationForward(h, d, al, f32_tensor(&[N]), xp, be, f32_tensor(&[60]), yp) },
        miopenStatusNotImplemented
    );
    // A bfloat16 tensor is refused before anything else (activ_api.cpp:120-125).
    let tb = tensor(miopenBFloat16, &SHAPE);
    assert_eq!(unsafe { miopenActivationForward(h, d, al, tb, xp, be, tb, yp) }, miopenStatusNotImplemented);
    // Strided, 5 dimensions: none, unless all but the last two have length 1 (ActivFwdSolver0's 2D case, whose
    // MIOpenActiveFwd2DLite reads rows at the second-last stride, their elements contiguous: the last stride unread).
    let x5 = strided(miopenFloat, &[2, 3, 2, 2, 5], &[120, 40, 20, 10, 2]);
    let y5 = f32_tensor(&[2, 3, 2, 2, 5]);
    assert_eq!(unsafe { miopenActivationForward(h, d, al, x5, xp, be, y5, yp) }, miopenStatusNotImplemented);
    let x2 = strided(miopenFloat, &[1, 1, 1, 24, 5], &[240, 240, 240, 10, 2]);
    let y2 = f32_tensor(&[1, 1, 1, 24, 5]);
    ok(unsafe { miopenActivationForward(h, d, al, x2, xp, be, y2, yp) });
    let want2: Vec<f32> = (0..N).map(|i| f(big[i / 5 * 10 + i % 5])).collect();
    close(&peek::<f32>(yp, N), &want2, 1e-5);
    // Backward: ActivBwdSolver0 alone. Packed (x NHWC, the rest NCHW) in memory order; strided 4 dimensions refused.
    let dy = data(N, 61);
    let (dyp, dxp) = (dev(&dy), zeros::<f32>(N));
    let y: Vec<f32> = big[..N].iter().map(|&v| f(v)).collect();
    free(yp);
    let yp = dev(&y);
    ok(unsafe { miopenActivationBackward(h, d, al, t, yp, t, dyp, xs, xp, be, t, dxp) });
    let want: Vec<f32> =
        (0..N).map(|i| activ_diff(9, dy[i] as f64, big[i] as f64, y[i] as f64, 0.5, 0.0, 0.0) as f32).collect();
    close(&peek::<f32>(dxp, N), &want, 1e-4);
    let x4 = strided(miopenFloat, &SHAPE, &[120, 40, 10, 2]);
    assert_eq!(
        unsafe { miopenActivationBackward(h, d, al, t, yp, t, dyp, x4, xp, be, t, dxp) },
        miopenStatusNotImplemented
    );
    for p in [xp, yp, dyp, dxp] {
        free(p);
    }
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
                // OpTensorFwdBias: beta * c fused into the sum (exact here: beta 1).
                be.mul_add(c0[i], r)
            })
            .collect();
        assert_eq!(bits(&c), bits(&want), "op {op}");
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
    // SubTensorOpWithTransform: mad(x, alpha, y * beta), a fused multiply-add.
    let want: Vec<f32> = (0..N).map(|i| big[2 * i].mul_add(3.0, -c0[i])).collect();
    assert_eq!(bits(&y), bits(&want));
    free(xp);
    // int32 (and double, bfloat16): the transform kernel names no type for it and does not build.
    let (xp, yp) = (zeros::<i32>(N), zeros::<i32>(N));
    let (al, bt) = (2.0f32, 0.0f32);
    let st =
        unsafe { miopenTransformTensor(h, (&al as *const f32).cast(), ti, xp, (&bt as *const f32).cast(), ti, yp) };
    assert_eq!(st, miopenStatus_t::miopenStatusUnknownError);
    for t in [miopenDouble, miopenBFloat16] {
        let td = tensor(t, &SHAPE);
        let st =
            unsafe { miopenTransformTensor(h, (&al as *const f32).cast(), td, xp, (&bt as *const f32).cast(), td, yp) };
        assert_eq!(st, miopenStatus_t::miopenStatusUnknownError);
    }
    free(xp);
    free(yp);
}

/// The bits of `v`.
fn bits(v: &[f32]) -> Vec<u32> {
    v.iter().map(|x| x.to_bits()).collect()
}

/// MIOpen's set, scale and transform of half data and the types their kernels do not build for: the transform
/// tells alpha 1 and beta 0 apart from the factors read as floats and takes them into the kernel read as halves.
#[test]
fn transform_half_and_scalar_types() {
    use miopenDataType_t::*;
    use miopenStatus_t::*;
    let Some(h) = handle() else { return };
    let th = tensor(miopenHalf, &SHAPE);
    let x: Vec<u16> = data(N, 60).iter().map(|&v| ocml::f2h(v)).collect();
    let y0: Vec<u16> = data(N, 61).iter().map(|&v| ocml::f2h(v)).collect();
    let xf: Vec<f32> = x.iter().map(|&b| ocml::h2f(b)).collect();
    // A float alpha of 2 is, read as a half, 0: y = x * 0 (beta 0).
    let (two, zero) = (2.0f32, 0.0f32);
    let (xp, yp) = (dev(&x), dev(&y0));
    ok(unsafe { miopenTransformTensor(h, (&two as *const f32).cast(), th, xp, (&zero as *const f32).cast(), th, yp) });
    let want: Vec<u16> = xf.iter().map(|&v| ocml::f2h(v * 0.0)).collect();
    assert_eq!(host::<u16>(yp, N), want);
    // Halves 3 and -1 with high halves that make neither float 1 nor 0: y = fma(x, 3, y * -1) in half.
    let (al, be) = ([num::half(3.0), 0x3f80u16], [num::half(-1.0), 0u16]);
    let yp = dev(&y0);
    ok(unsafe { miopenTransformTensor(h, al.as_ptr().cast(), th, xp, be.as_ptr().cast(), th, yp) });
    let want: Vec<u16> = (0..N).map(|i| ocml::hfma(x[i], num::half(3.0), y0[i] ^ 0x8000)).collect();
    assert_eq!(host::<u16>(yp, N), want);
    // Float alpha 1 and beta 0 (whatever their halves): a copy.
    let one = 1.0f32;
    let yp = dev(&y0);
    ok(unsafe { miopenTransformTensor(h, (&one as *const f32).cast(), th, xp, (&zero as *const f32).cast(), th, yp) });
    assert_eq!(host::<u16>(yp, N), x);
    free(xp);
    // Set and scale of doubles: the scalar kernel names no double type and does not build; scale takes half, float,
    // int32 and double only.
    let (td, tb) = (tensor(miopenDouble, &SHAPE), tensor(miopenBFloat16, &SHAPE));
    let p = zeros::<f64>(N);
    let v = 1.5f64;
    assert_eq!(unsafe { miopenSetTensor(h, td, p, (&v as *const f64).cast()) }, miopenStatusUnknownError);
    assert_eq!(unsafe { miopenScaleTensor(h, td, p, (&v as *const f64).cast()) }, miopenStatusUnknownError);
    let s = num::bf16(2.0);
    assert_eq!(unsafe { miopenScaleTensor(h, tb, p, (&s as *const u16).cast()) }, miopenStatusBadParm);
    // bfloat16 set: the value's bits.
    let s = num::bf16(-2.75);
    ok(unsafe { miopenSetTensor(h, tb, p, (&s as *const u16).cast()) });
    assert!(host::<u16>(p, N).iter().all(|&b| b == s));
    // Scale: one rounded product, in half and in float.
    let (a, k) = (ocml::f2h(1.7), 1.7f32);
    let (hp, fp) = (dev(&x), dev(&xf));
    ok(unsafe { miopenScaleTensor(h, th, hp, (&a as *const u16).cast()) });
    ok(unsafe { miopenScaleTensor(h, tensor(miopenFloat, &SHAPE), fp, (&k as *const f32).cast()) });
    let ah = ocml::h2f(a);
    assert_eq!(host::<u16>(hp, N), xf.iter().map(|&v| ocml::f2h(v * ah)).collect::<Vec<_>>());
    assert_eq!(bits(&host::<f32>(fp, N)), bits(&xf.iter().map(|&v| v * k).collect::<Vec<_>>()));
}

/// MIOpen 7.2.4's integer tensor operations and int8 transform against CPU references
/// (projects/miopen/src/tensor.cpp:1796-1990, 2109-2150).
#[test]
fn integer_tensor_operations() {
    use miopenDataType_t::*;
    use miopenStatus_t::*;
    let Some(h) = handle() else { return };
    let f = |v: &f32| (v as *const f32).cast::<std::ffi::c_void>();
    // int8 C = op(2.7 A, -1.5 B) + 1 C, B broadcast over C in 3 dimensions (Op3dTensorGeneric, a HIP kernel): the
    // factors truncated (2, -1), the arithmetic in int, the result wrapping into int8.
    let l3 = [2, 3, 20];
    let (ta, tb) = (tensor(miopenInt8, &l3), tensor(miopenInt8, &[1, 3, 1]));
    let a: Vec<i8> = (0..N).map(|i| (i as i32 % 23 - 11) as i8).collect();
    let b: Vec<i8> = vec![5, -7, 3];
    let c0: Vec<i8> = (0..N).map(|i| (i as i32 % 17 * 7 - 50) as i8).collect();
    let (a1, a2, be) = (2.7f32, -1.5f32, 1.0f32);
    // 200 as int8 through the host's int32 truncation: -56 (not saturated to 127).
    let big = 200.0f32;
    for (op, a1, k1) in [(0, a1, 2), (1, a1, 2), (2, a1, 2), (3, a1, 2), (0, big, -56)] {
        let (ap, bp, cp) = (dev(&a), dev(&b), dev(&c0));
        ok(unsafe { miopenOpTensor(h, op, f(&a1), ta, ap, f(&a2), tb, bp, f(&be), ta, cp) });
        let want: Vec<i8> = (0..N)
            .map(|i| {
                let (x, y) = (k1 * i32::from(a[i]), -i32::from(b[(i / 20) % 3]));
                let r = match op {
                    0 => x + y,
                    1 => x * y,
                    2 => x.min(y),
                    _ => x.max(y),
                };
                (r + i32::from(c0[i])) as i8
            })
            .collect();
        assert_eq!(host::<i8>(cp, N), want, "op {op}, alpha1 {a1}");
        free(ap);
        free(bp);
    }
    // int8 problems MIOpen gives an OpenCL kernel fail to build (int8_t is no OpenCL C type): rank 4 with B of
    // shape (1, C, 1, 1) (OpTensorFwdBias) or not all packed alike (OpTensorLeadingOnes, Op4dTensorGeneric), rank 3
    // of batch 1 (Op2dTensorLite), rank 5 (Op5dTensorGeneric). Rank 4, all packed, B as C runs (Op4dTensorLite).
    let (p, q) = (zeros::<i8>(N), zeros::<i8>(N));
    let i8t = |l: &[usize]| tensor(miopenInt8, l);
    // Every other element of the innermost dimension: not packed.
    let strided4 = {
        let mut d = null_mut();
        ok(unsafe { miopenCreateTensorDescriptor(&mut d) });
        ok(unsafe { miopenSetTensorDescriptor(d, miopenInt8, 4, [2, 3, 4, 2].as_ptr(), [60, 20, 5, 2].as_ptr()) });
        d
    };
    for (at, bt, ct, want) in [
        (i8t(&SHAPE), i8t(&[1, 3, 1, 1]), i8t(&SHAPE), miopenStatusUnknownError),
        (i8t(&SHAPE), i8t(&[1, 1, 1, 1]), i8t(&SHAPE), miopenStatusUnknownError),
        (i8t(&SHAPE), i8t(&[2, 1, 4, 5]), i8t(&SHAPE), miopenStatusUnknownError),
        (strided4, strided4, strided4, miopenStatusUnknownError),
        (i8t(&[1, 6, 20]), i8t(&[1, 6, 20]), i8t(&[1, 6, 20]), miopenStatusUnknownError),
        (i8t(&[2, 3, 2, 2, 5]), i8t(&[2, 3, 2, 2, 5]), i8t(&[2, 3, 2, 2, 5]), miopenStatusUnknownError),
        (i8t(&SHAPE), i8t(&SHAPE), i8t(&SHAPE), miopenStatusSuccess),
        (i8t(&[2, 6, 10]), i8t(&[2, 6, 10]), i8t(&[2, 6, 10]), miopenStatusSuccess),
    ] {
        let st = unsafe { miopenOpTensor(h, 0, f(&a1), at, p, f(&a2), bt, p, f(&be), ct, q) };
        assert_eq!(st, want);
    }
    free(p);
    free(q);
    // int32 arithmetic wraps in int before the operation: max(4 * 2^30, 5) is max(0, 5).
    let ti = tensor(miopenInt32, &[1, 3, 1, 1]);
    let (four, one, zero) = (4.0f32, 1.0f32, 0.0f32);
    let (ap, bp, cp) = (dev(&[1i32 << 30, 1, -3]), dev(&[5i32, -5, 2]), zeros::<i32>(3));
    ok(unsafe { miopenOpTensor(h, 3, f(&four), ti, ap, f(&one), ti, bp, f(&zero), ti, cp) });
    assert_eq!(host::<i32>(cp, 3), [5, 4, 2]);
    free(ap);
    free(bp);
    // More than 5 dimensions: MIOpen's tensor operations refuse them (problem_description.hpp:71-74).
    let t6 = tensor(miopenFloat, &[1, 2, 1, 3, 2, 2]);
    let (p, q) = (zeros::<f32>(24), zeros::<f32>(24));
    let st = unsafe { miopenOpTensor(h, 0, f(&a1), t6, p, f(&a2), t6, p, f(&be), t6, q) };
    assert_eq!(st, miopenStatusUnknownError);
    free(p);
    free(q);
    // Set and scale flatten their tensor as MIOpen's: 9 dimensions, packed or every other element (one dimension
    // each).
    let lens9 = [2, 1, 3, 1, 2, 1, 2, 1, 5];
    let (f9, i9) = (tensor(miopenFloat, &lens9), tensor(miopenInt32, &lens9));
    let (v, s, iv, is) = (1.5f32, -2.0f32, 7i32, 3i32);
    let (fp, ip) = (zeros::<f32>(120), zeros::<i32>(120));
    ok(unsafe { miopenSetTensor(h, f9, fp, f(&v)) });
    ok(unsafe { miopenScaleTensor(h, f9, fp, f(&s)) });
    ok(unsafe { miopenSetTensor(h, i9, ip, (&iv as *const i32).cast()) });
    ok(unsafe { miopenScaleTensor(h, i9, ip, (&is as *const i32).cast()) });
    assert!(host::<f32>(fp, 120).iter().all(|&x| x == -3.0));
    assert!(host::<i32>(ip, 120).iter().all(|&x| x == 21));
    // Every other element of the innermost dimension (length 5, stride 2).
    let strides9: Vec<i32> = [120, 120, 40, 40, 20, 20, 10, 10, 2].to_vec();
    let dims9: Vec<i32> = lens9.iter().map(|&l| l as i32).collect();
    let mut g9 = null_mut();
    ok(unsafe { miopenCreateTensorDescriptor(&mut g9) });
    ok(unsafe { miopenSetTensorDescriptor(g9, miopenFloat, 9, dims9.as_ptr(), strides9.as_ptr()) });
    let gp = zeros::<f32>(240);
    ok(unsafe { miopenSetTensor(h, g9, gp, f(&v)) });
    let got = host::<f32>(gp, 240);
    assert!(got.iter().enumerate().all(|(i, &x)| x == if i % 2 == 0 { 1.5 } else { 0.0 }));
    // int8 transform of 4 channels (packed copy, y zeroed first); alpha 2 is not implemented, after the zeroing.
    let t4 = tensor(miopenInt8, &[2, 4, 3, 5]);
    let x: Vec<i8> = (0..N).map(|i| i as i8).collect();
    let (one, two, zero) = (1.0f32, 2.0f32, 0.0f32);
    let (xp, yp) = (dev(&x), dev(&[9i8; N]));
    ok(unsafe { miopenTransformTensor(h, f(&one), t4, xp, f(&zero), t4, yp) });
    assert_eq!(host::<i8>(yp, N), x);
    let yp = dev(&[9i8; N]);
    let st = unsafe { miopenTransformTensor(h, f(&two), t4, xp, f(&zero), t4, yp) };
    assert_eq!(st, miopenStatusNotImplemented);
    assert!(host::<i8>(yp, N).iter().all(|&v| v == 0));
    // 3 channels: y's channels are no multiple of 4; 2 dimensions: int8 outside the channel copy is unsupported.
    let yp = zeros::<i8>(N);
    let t3 = tensor(miopenInt8, &[2, 3, 4, 5]);
    assert_eq!(unsafe { miopenTransformTensor(h, f(&one), t3, xp, f(&zero), t3, yp) }, miopenStatusUnknownError);
    let t2 = tensor(miopenInt8, &[2, 60]);
    assert_eq!(unsafe { miopenTransformTensor(h, f(&one), t2, xp, f(&zero), t2, yp) }, miopenStatusUnknownError);
    free(xp);
    free(yp);
}

/// Transform flattens x and y consistently as MIOpen's `GetConsistentFlattenedTensorDescriptors` and runs
/// `SubTensorOpWithTransform<n>d` for up to 5 flattened dimensions (projects/miopen/src/tensor.cpp:1897-1913): 9
/// dimensions that merge into one run; 6 that merge into none fail (no 6-dimensional kernel).
#[test]
fn transform_flattening() {
    use miopenStatus_t::*;
    let Some(h) = handle() else { return };
    let f = |v: &f32| (v as *const f32).cast::<std::ffi::c_void>();
    let (al, bt) = (2.0f32, -1.0f32);
    let lens9 = [2, 1, 3, 1, 2, 1, 2, 1, 5];
    let xd = strided(miopenDataType_t::miopenFloat, &lens9, &[120, 120, 40, 40, 20, 20, 10, 10, 2]);
    let yd = f32_tensor(&lens9);
    let x = data(240, 50);
    let y0 = data(120, 51);
    let (xp, yp) = (dev(&x), dev(&y0));
    ok(unsafe { miopenTransformTensor(h, f(&al), xd, xp, f(&bt), yd, yp) });
    let want: Vec<f32> = (0..120).map(|i| x[2 * i].mul_add(2.0, -y0[i])).collect();
    assert_eq!(bits(&host::<f32>(yp, 120)), bits(&want));
    // Gaps between every dimension of x: 6 flattened dimensions.
    let lens6 = [2; 6];
    let xd = strided(miopenDataType_t::miopenFloat, &lens6, &[243, 81, 27, 9, 3, 1]);
    let yd = f32_tensor(&lens6);
    let yp = zeros::<f32>(64);
    assert_eq!(unsafe { miopenTransformTensor(h, f(&al), xd, xp, f(&bt), yd, yp) }, miopenStatusUnknownError);
    // 5 such dimensions run.
    let lens5 = [2; 5];
    let xd = strided(miopenDataType_t::miopenFloat, &lens5, &[81, 27, 9, 3, 1]);
    let yd = f32_tensor(&lens5);
    let zero = 0.0f32;
    ok(unsafe { miopenTransformTensor(h, f(&al), xd, xp, f(&zero), yd, yp) });
    let got = host::<f32>(yp, 32);
    for (i, g) in got.iter().enumerate() {
        let o: usize = (0..5).map(|d| (i >> (4 - d) & 1) * [81, 27, 9, 3, 1][d]).sum();
        assert_eq!(g.to_bits(), (2.0 * x[o]).to_bits(), "element {i}");
    }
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
                // 15 elements of each of 8 outputs: the thread-wise kernel's sequential fold, the average a product
                // by 1 / 15, the squares fused into the sum.
                let v = vals.iter().map(|p| p.1);
                let sum = |v: &mut dyn Iterator<Item = f32>| v.fold(0f32, |a, x| a + x);
                want.push(match op {
                    MIOPEN_REDUCE_TENSOR_ADD => sum(&mut v.into_iter()),
                    MIOPEN_REDUCE_TENSOR_MUL => v.fold(1f32, |a, x| a * x),
                    MIOPEN_REDUCE_TENSOR_MIN => v.fold(f32::MAX, f32::min),
                    MIOPEN_REDUCE_TENSOR_MAX => v.fold(f32::MIN, f32::max),
                    MIOPEN_REDUCE_TENSOR_AMAX => v.map(f32::abs).fold(0.0, f32::max),
                    MIOPEN_REDUCE_TENSOR_AVG => sum(&mut v.into_iter()) * (1.0 / 15.0),
                    MIOPEN_REDUCE_TENSOR_NORM1 => sum(&mut v.map(f32::abs)),
                    _ => v.fold(0f32, |a, x| x.mul_add(x, a)).sqrt(),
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
        assert_eq!(bits(&c), bits(&want), "op {op}");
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
