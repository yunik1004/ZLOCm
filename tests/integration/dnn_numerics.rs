//! zlocm-dnn (`numerics`): MIOpen's activations, softmax, pooling, tensor operations, reductions and LRN computed as
//! MIOpen 7.2.4's kernels compute them, against CPU references that follow those kernels' order of operations and
//! precision, bit for bit, transcendental functions and division as MIOpen's kernels take them on gfx950
//! (`common/ocml.rs`). Returns early, passing, without a CUDA device or cuDNN.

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
use zlocm_dnn::miopenSoftmaxAlgorithm_t::*;
use zlocm_dnn::miopenSoftmaxMode_t::*;
use zlocm_dnn::miopenStatus_t::*;
use zlocm_dnn::*;

/// The bits of `got` and `want` agree, element by element.
#[track_caller]
fn same(got: &[f32], want: &[f32]) {
    assert_eq!(got.len(), want.len(), "lengths");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert!(g.to_bits() == w.to_bits() || (g.is_nan() && w.is_nan()), "element {i}: got {g:e}, want {w:e}");
    }
}

/// The spacing of halves around `x`.
fn quantum(x: f32) -> f64 {
    let e = (x.abs() as f64).log2().floor().max(-14.0);
    2f64.powi(e as i32 - 10)
}

/// `x` rounded to half (to nearest, ties to even) and back, as half arithmetic rounds each result.
fn h(x: f32) -> f32 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    let q = quantum(x);
    let r = (x as f64 / q).round_ties_even() * q;
    if r.abs() > 65504.0 { f32::INFINITY.copysign(x) } else { r as f32 }
}

/// `x` (exact in double) rounded once to half, as a half fused multiply-add or operation rounds it.
fn h64(x: f64) -> f32 {
    let f = x as f32;
    if f as f64 == x { h(f) } else { h(f + (x - f as f64).signum() as f32 * f32::EPSILON * f.abs() / 4.0) }
}

/// half 1.12.0's conversion MIOpen's host code makes of a parameter: toward zero.
fn h_trunc(x: f32) -> f32 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    let q = quantum(x);
    let r = (x as f64 / q).trunc() * q;
    if x.abs() >= 65520.0 { f32::INFINITY.copysign(x) } else { r as f32 }
}

fn activation_desc(mode: u32, a: f64, b: f64, g: f64) -> miopenActivationDescriptor_t {
    let mut d = null_mut();
    ok(unsafe { miopenCreateActivationDescriptor(&mut d) });
    ok(unsafe { miopenSetActivationDescriptor(d, mode, a, b, g) });
    d
}

/// MIOpen's forward activation in float (activation_functions.h).
fn activ_f32(mode: u32, x: f32, a: f32, b: f32, g: f32) -> f32 {
    match mode {
        0 => x,
        1 => ocml::divf(1.0, 1.0 + ocml::expf(-x)),
        2 => b * ocml::tanhf(a * x),
        3 => x * if x > 0.0 { 1.0 } else { 0.0 },
        4 if x > 0.0 => x + ocml::logf(1.0 + ocml::expf(-x)),
        4 => ocml::logf(1.0 + ocml::expf(x)),
        5 => x.abs(),
        6 => {
            let arg = x.mul_add(b, a);
            if arg <= 1e-6 { 0.0 } else { ocml::powf(arg, g) }
        }
        7 => a.min(x.max(0.0)),
        8 => x * if x > 0.0 { 1.0 } else { a },
        _ if x > 0.0 => x,
        _ => a * (ocml::expf(x) - 1.0),
    }
}

/// MIOpen's activation gradient in float, `ds` its beta * gamma.
fn activ_diff_f32(mode: u32, dy: f32, x: f32, y: f32, a: f32, b: f32, ds: f32) -> f32 {
    match mode {
        0 => dy,
        1 => dy * y * (1.0 - y),
        2 if b.abs() <= 1e-6 => 0.0,
        2 => dy * a * (b - ocml::divf(y * y, b)),
        3 => dy * if x > 0.0 { 1.0 } else { 0.0 },
        4 => {
            let e = ocml::expf(x.min(50.0));
            ocml::divf(dy * e, e + 1.0)
        }
        5 => dy * if x > 0.0 { 1.0 } else { -1.0 },
        6 => {
            let arg = x.mul_add(b, a);
            if arg <= 1e-6 { 0.0 } else { ocml::divf(ds * y, arg) }
        }
        7 => dy * if x > 0.0 && x <= a { 1.0 } else { 0.0 },
        8 => dy * if x > 0.0 { 1.0 } else { a },
        9 => dy * if x > 0.0 { 1.0 } else { y + a },
        _ => dy * if x > a && x <= b { 1.0 } else { 0.0 },
    }
}

/// MIOpen's forward activation in half (MIOpenNeuron.cl with `_FLOAT` half): half arithmetic, ocml's half functions
/// and OpenCL's half division; `a`, `b`, `g` the parameters as half bits.
fn activ_f16(mode: u32, x: u16, a: u16, b: u16, g: u16) -> u16 {
    let f = num::from_f16;
    let r = ocml::f2h;
    let (one, xf) = (0x3c00, f(x));
    match mode {
        1 => ocml::hdiv(one, r(1.0 + f(ocml::hexp(x ^ 0x8000)))),
        2 => r(f(b) * f(ocml::htanh(r(f(a) * xf)))),
        4 if xf > 0.0 => r(xf + f(ocml::hlog(r(1.0 + f(ocml::hexp(x ^ 0x8000)))))),
        4 => ocml::hlog(r(1.0 + f(ocml::hexp(x)))),
        6 => {
            let arg = ocml::hfma(x, b, a);
            if f(arg) <= f(r(1e-4)) { 0 } else { ocml::hpow(arg, g) }
        }
        _ if xf > 0.0 => x,
        _ => r(f(a) * f(r(f(ocml::hexp(x)) - 1.0))),
    }
}

/// MIOpen's activation gradient in half for the modes with a division or transcendental, `ds` beta * gamma's bits.
fn activ_diff_f16(mode: u32, dy: u16, x: u16, y: u16, a: u16, b: u16, ds: u16) -> u16 {
    let f = num::from_f16;
    let r = ocml::f2h;
    match mode {
        2 if f(b).abs() <= f(r(1e-4)) => 0,
        2 => r(f(r(f(dy) * f(a))) * f(r(f(b) - f(ocml::hdiv(r(f(y) * f(y)), b))))),
        4 => {
            let e = ocml::hexp(r(f(x).min(50.0)));
            ocml::hdiv(r(f(dy) * f(e)), r(f(e) + 1.0))
        }
        _ => {
            let arg = ocml::hfma(x, b, a);
            if f(arg) <= f(r(1e-4)) { 0 } else { ocml::hdiv(r(f(ds) * f(y)), arg) }
        }
    }
}

#[test]
fn activation_float_as_miopen() {
    let Some(hd) = handle() else { return };
    let shape = [2, 4, 32, 32];
    let n = 8192;
    let t = f32_tensor(&shape);
    let mut x: Vec<f32> = data(n, 11).iter().map(|v| v * 12.0).collect();
    x[0] = -0.0;
    x[1] = 0.0;
    let dy = data(n, 12);
    let (xp, dyp) = (dev(&x), dev(&dy));
    let (one, zero) = (1.0f32, 0.0f32);
    let (al, be) = ab(&one, &zero);
    for mode in 0..=10u32 {
        let (a, b, g) = (0.7f64, 1.3f64, 2.5f64);
        let d = activation_desc(mode, a, b, g);
        let (af, bf, gf) = (a as f32, b as f32, g as f32);
        let yp = zeros::<f32>(n);
        let y: Vec<f32> = if mode == 10 {
            x.iter().map(|&v| af.max(bf.min(v))).collect()
        } else {
            ok(unsafe { miopenActivationForward(hd, d, al, t, xp, be, t, yp) });
            let y: Vec<f32> = peek(yp, n);
            same(&y, &x.iter().map(|&v| activ_f32(mode, v, af, bf, gf)).collect::<Vec<_>>());
            y
        };
        let yp2 = dev(&y);
        let dxp = zeros::<f32>(n);
        ok(unsafe { miopenActivationBackward(hd, d, al, t, yp2, t, dyp, t, xp, be, t, dxp) });
        let dx: Vec<f32> = host(dxp, n);
        let ds = (b * g) as f32;
        same(&dx, &(0..n).map(|i| activ_diff_f32(mode, dy[i], x[i], y[i], af, bf, ds)).collect::<Vec<_>>());
        free(yp);
        free(yp2);
        ok(unsafe { miopenDestroyActivationDescriptor(d) });
    }
    free(xp);
    free(dyp);
}

#[test]
fn activation_half_arithmetic_and_parameters() {
    use miopenDataType_t::*;
    let Some(hd) = handle() else { return };
    let n = 64;
    let t = tensor(miopenHalf, &[4, 16]);
    let x: Vec<u16> = data(n, 13).iter().map(|&v| num::half(v * 4.0)).collect();
    let xf: Vec<f32> = x.iter().map(|&v| num::from_f16(v)).collect();
    let (one, zero) = (1.0f32, 0.0f32);
    let (al, be) = ab(&one, &zero);
    // Leaky ReLU and clipped ReLU with parameters half rounds differently toward zero and to nearest; power with its
    // fused multiply-add in half.
    for (mode, a, b, g) in [(8u32, 0.1f64, 0.0f64, 0.0f64), (7, 1.0009765, 0.0, 0.0), (6, 0.3, 0.7, 1.0)] {
        let d = activation_desc(mode, a, b, g);
        let (xp, yp) = (dev(&x), zeros::<u16>(n));
        ok(unsafe { miopenActivationForward(hd, d, al, t, xp, be, t, yp) });
        let y: Vec<f32> = host::<u16>(yp, n).into_iter().map(num::from_f16).collect();
        let (ah, bh) = (h_trunc(a as f32), h_trunc(b as f32));
        let want: Vec<f32> = xf
            .iter()
            .map(|&v| match mode {
                8 => h(v * if v > 0.0 { 1.0 } else { ah }),
                7 => ah.min(v.max(0.0)),
                _ => {
                    let arg = h(v.mul_add(bh, ah));
                    if arg <= h(1e-4) { 0.0 } else { arg }
                }
            })
            .collect();
        same(&y, &want);
        free(xp);
        ok(unsafe { miopenDestroyActivationDescriptor(d) });
    }
}

/// Every half through the modes with a transcendental or a division, forward and backward, bit for bit (a NaN as
/// any NaN).
#[test]
fn activation_half_transcendentals() {
    let Some(hd) = handle() else { return };
    let n = 65536;
    let t = tensor(miopenDataType_t::miopenHalf, &[64, 1024]);
    let x: Vec<u16> = (0..=u16::MAX).collect();
    let dy: Vec<u16> = data(n, 14).iter().map(|&v| ocml::f2h(v * 2.0)).collect();
    let (xp, dyp) = (dev(&x), dev(&dy));
    let (one, zero) = (1.0f32, 0.0f32);
    let (al, be) = ab(&one, &zero);
    let same_h = |what: &str, got: &[u16], want: &[u16]| {
        let nan = |v: u16| v & 0x7c00 == 0x7c00 && v & 0x3ff != 0;
        if let Some(i) = (0..n).find(|&i| got[i] != want[i] && !(nan(got[i]) && nan(want[i]))) {
            panic!("{what}: x {:#06x}: got {:#06x}, want {:#06x}", x[i], got[i], want[i]);
        }
    };
    for (mode, a, b, g) in
        [(1u32, 0.0, 0.0, 0.0), (2, 0.7, 1.3, 0.0), (4, 0.0, 0.0, 0.0), (6, 0.3, 0.7, 2.5), (9, 0.6, 0.0, 0.0)]
    {
        let d = activation_desc(mode, a, b, g);
        let p = |v: f64| num::half(h_trunc(v as f32));
        let (ah, bh, gh, dsh) = (p(a), p(b), p(g), p(b * g));
        let (yp, dxp) = (zeros::<u16>(n), zeros::<u16>(n));
        ok(unsafe { miopenActivationForward(hd, d, al, t, xp, be, t, yp) });
        let y: Vec<u16> = peek(yp, n);
        let want: Vec<u16> = x.iter().map(|&v| activ_f16(mode, v, ah, bh, gh)).collect();
        same_h(&format!("mode {mode} forward"), &y, &want);
        if mode != 1 && mode != 9 {
            ok(unsafe { miopenActivationBackward(hd, d, al, t, yp, t, dyp, t, xp, be, t, dxp) });
            let dx: Vec<u16> = peek(dxp, n);
            let want: Vec<u16> = (0..n).map(|i| activ_diff_f16(mode, dy[i], x[i], y[i], ah, bh, dsh)).collect();
            same_h(&format!("mode {mode} backward"), &dx, &want);
        }
        free(yp);
        free(dxp);
        ok(unsafe { miopenDestroyActivationDescriptor(d) });
    }
    free(xp);
    free(dyp);
}

#[test]
fn activation_refusals_and_addressing() {
    use miopenDataType_t::*;
    let Some(hd) = handle() else { return };
    let (one, zero) = (1.0f32, 0.0f32);
    let (al, be) = ab(&one, &zero);
    let d = activation_desc(3, 0.0, 0.0, 0.0);
    // bfloat16 and double are not MIOpen's activation types.
    for (dt, st) in [(miopenBFloat16, miopenStatusNotImplemented), (miopenDouble, miopenStatusNotImplemented)] {
        let t = tensor(dt, &[2, 8]);
        let p = zeros::<f64>(16);
        assert_eq!(unsafe { miopenActivationForward(hd, d, al, t, p, be, t, p) }, st);
        free(p);
    }
    // A channels-last input whose batch stride is C * H * W: MIOpen's neuron kernel reads its memory in order.
    let lens = [2, 3, 2, 2];
    let xs = strided(miopenFloat, &lens, &[12, 1, 6, 3]);
    let ys = f32_tensor(&lens);
    let x: Vec<f32> = (0..24).map(|i| i as f32 - 12.0).collect();
    let (xp, yp) = (dev(&x), zeros::<f32>(24));
    ok(unsafe { miopenActivationForward(hd, d, al, xs, xp, be, ys, yp) });
    let y: Vec<f32> = host(yp, 24);
    let want: Vec<f32> = x.iter().map(|&v| v * if v > 0.0 { 1.0 } else { 0.0 }).collect();
    same(&y, &want);
    // A 5-D tensor neither packed nor of rows: no solver.
    let x5 = strided(miopenFloat, &[2, 1, 1, 2, 2], &[8, 4, 4, 2, 1]);
    let y5 = f32_tensor(&[2, 1, 1, 2, 2]);
    assert_eq!(unsafe { miopenActivationForward(hd, d, al, x5, xp, be, y5, yp) }, miopenStatusNotImplemented);
    free(xp);
}

/// `miopenOpTensor` of float tensors with factors `al0`, `al1`, `beta`.
#[allow(clippy::too_many_arguments)]
fn op_tensor(
    hd: miopenHandle_t,
    op: u32,
    f: [f32; 3],
    ta: miopenTensorDescriptor_t,
    ap: *mut std::ffi::c_void,
    tb: miopenTensorDescriptor_t,
    bp: *mut std::ffi::c_void,
    tc: miopenTensorDescriptor_t,
    cp: *mut std::ffi::c_void,
) -> u32 {
    let p = |v: &f32| (v as *const f32).cast();
    unsafe { miopenOpTensor(hd, op, p(&f[0]), ta, ap, p(&f[1]), tb, bp, p(&f[2]), tc, cp) }
}

#[test]
fn op_tensor_float_kernels() {
    let Some(hd) = handle() else { return };
    let f = [1.3f32, -0.7, 0.3];
    let [a0, a1, be] = f;
    // 4-D, B a bias (1, C, 1, 1): OpTensorFwdBias, OpenCL: op(a*al0, b*al1), then beta * c fused.
    let lens = [2, 3, 4, 5];
    let n = 120;
    let (a, b, c) = (data(n, 21), data(3, 22), data(n, 23));
    let t = f32_tensor(&lens);
    let tb = f32_tensor(&[1, 3, 1, 1]);
    for op in 0..4u32 {
        let (ap, bp, cp) = (dev(&a), dev(&b), dev(&c));
        ok(op_tensor(hd, op, f, t, ap, tb, bp, t, cp));
        let want: Vec<f32> = (0..n)
            .map(|i| {
                let (x, y) = (a[i] * a0, b[(i / 20) % 3] * a1);
                let r = match op {
                    0 => x + y,
                    1 => x * y,
                    2 => {
                        if x < y {
                            x
                        } else {
                            y
                        }
                    }
                    _ => {
                        if x > y {
                            x
                        } else {
                            y
                        }
                    }
                };
                be.mul_add(c[i], r)
            })
            .collect();
        same(&host::<f32>(cp, n), &want);
        free(ap);
        free(bp);
    }
    // 4-D packed, B as C: Op4dTensorLite, HIP: the sum fused with a*al0, then with c*beta.
    let (ap, bp, cp) = (dev(&a), dev(&c), dev(&c));
    ok(op_tensor(hd, 0, f, t, ap, t, bp, t, cp));
    let want: Vec<f32> = (0..n).map(|i| c[i].mul_add(be, a[i].mul_add(a0, c[i] * a1))).collect();
    same(&host::<f32>(cp, n), &want);
    free(ap);
    free(bp);
    // 2-D: Op2dTensorGeneric, HIP: op(b*al1, a*al0) + c*beta, a product of products fused first.
    let t2 = f32_tensor(&[12, 10]);
    let tb2 = f32_tensor(&[1, 10]);
    let (ap, bp, cp) = (dev(&a), dev(&b[..1].repeat(10)), dev(&c));
    let bv = b[0];
    ok(op_tensor(hd, 1, f, t2, ap, tb2, bp, t2, cp));
    let want: Vec<f32> = (0..n).map(|i| (bv * a1).mul_add(a[i] * a0, c[i] * be)).collect();
    same(&host::<f32>(cp, n), &want);
    free(ap);
    free(bp);
    // 1-D, beta 0: Op1dTensorGeneric, C not read.
    let t1 = f32_tensor(&[n]);
    let (ap, bp) = (dev(&a), dev(&c));
    let cp = dev(&vec![f32::NAN; n]);
    ok(op_tensor(hd, 0, [a0, a1, 0.0], t1, ap, t1, bp, t1, cp));
    let want: Vec<f32> = (0..n).map(|i| a[i].mul_add(a0, c[i] * a1)).collect();
    same(&host::<f32>(cp, n), &want);
    free(ap);
    free(bp);
    // 2-D, C transposed (strides 1, 3): the walk ends once C's pointer passes 3 = lengths[0] * strides[0], so
    // only the elements at offsets 0, 1, 2 are written, as MIOpen's kernel leaves the others.
    let tc = strided(miopenDataType_t::miopenFloat, &[3, 4], &[1, 3]);
    let (ap, bp) = (dev(&a[..12]), dev(&c[..12]));
    let cp = dev(&[7.0f32; 12]);
    ok(op_tensor(hd, 0, [1.0, 1.0, 0.0], tc, ap, tc, bp, tc, cp));
    let got = host::<f32>(cp, 12);
    let mut want = vec![7.0f32; 12];
    for i in 0..3 {
        want[i] = a[i] + c[i];
    }
    same(&got, &want);
    free(ap);
    free(bp);
}

#[test]
fn op_tensor_half_and_refusals() {
    use miopenDataType_t::*;
    let Some(hd) = handle() else { return };
    let n = 120;
    let lens = [2, 3, 4, 5];
    let enc = |v: &[f32]| -> Vec<u16> { v.iter().map(|&x| num::half(h(x))).collect() };
    let (a, b, c) = (enc(&data(n, 31)), enc(&data(n, 32)), enc(&data(n, 33)));
    let dec = |v: &[u16]| -> Vec<f32> { v.iter().map(|&x| num::from_f16(x)).collect() };
    let (af, bf, cf) = (dec(&a), dec(&b), dec(&c));
    let t = tensor(miopenHalf, &lens);
    // Half arithmetic, the factors rounded toward zero: Op4dTensorLite's fused multiply-adds each rounded to half.
    let f = [1.3f32, -0.7, 0.3];
    let (a0, a1, be) = (h_trunc(f[0]), h_trunc(f[1]), h_trunc(f[2]));
    let (ap, bp, cp) = (dev(&a), dev(&b), dev(&c));
    ok(op_tensor(hd, 0, f, t, ap, t, bp, t, cp));
    let got = dec(&host::<u16>(cp, n));
    let want: Vec<f32> = (0..n)
        .map(|i| {
            let r = h64(af[i] as f64 * a0 as f64 + h(bf[i] * a1) as f64);
            h64(cf[i] as f64 * be as f64 + r as f64)
        })
        .collect();
    same(&got, &want);
    free(ap);
    free(bp);
    // Op2dTensorLite (rank 3 of batch 1): each product, the operation, c * beta and the sum rounded to half.
    let t3 = tensor(miopenHalf, &[1, 6, 20]);
    for op in 0..4u32 {
        let (ap, bp, cp) = (dev(&a), dev(&b), dev(&c));
        ok(op_tensor(hd, op, f, t3, ap, t3, bp, t3, cp));
        let got = dec(&host::<u16>(cp, n));
        let want: Vec<f32> = (0..n)
            .map(|i| {
                let r = h64(tensor_op(op, f64::from(h(af[i] * a0)), f64::from(h(bf[i] * a1))));
                h64(f64::from(h(cf[i] * be)) + f64::from(r))
            })
            .collect();
        same(&got, &want);
        free(ap);
        free(bp);
    }
    // bfloat16: MIOpen's tensor kernels name no bfloat16 type and fail to build.
    let tb = tensor(miopenBFloat16, &lens);
    let p = zeros::<u16>(n);
    assert_eq!(op_tensor(hd, 0, f, tb, p, tb, p, tb, p), miopenStatusUnknownError);
    free(p);
}

/// Float or double arithmetic of the tensor operations' CPU forms.
trait Fl: Copy + PartialOrd + std::ops::Mul<Output = Self> + std::ops::Add<Output = Self> {
    const ZERO: Self;
    fn fma(self, b: Self, c: Self) -> Self;
}

impl Fl for f32 {
    const ZERO: Self = 0.0;
    fn fma(self, b: Self, c: Self) -> Self {
        self.mul_add(b, c)
    }
}

impl Fl for f64 {
    const ZERO: Self = 0.0;
    fn fma(self, b: Self, c: Self) -> Self {
        self.mul_add(b, c)
    }
}

/// `miopenAdd` ... `miopenMax` of MIOpen's tensor kernels.
fn tensor_op<T: Fl>(op: u32, x: T, y: T) -> T {
    match op {
        0 => x + y,
        1 => x * y,
        2 => {
            if x < y {
                x
            } else {
                y
            }
        }
        _ => {
            if x > y {
                x
            } else {
                y
            }
        }
    }
}

/// One element of `C = op(al0 A, al1 B) + beta C` as MIOpen's tensor kernels compute it, by kernel: 2 the OpenCL
/// ones of a whole expression (OpTensorFwdBias, OpTensorLeadingOnes, Op4dTensorGeneric, Op5dTensorGeneric: the
/// operation a call, beta * c fused into its sum), 4 Op2dTensorLite (OpenCL, `c *= beta; c += op(...)` as two
/// statements), 1 Op2dTensorGeneric and Op3dTensorGeneric (HIP, contracted across the inlined operation).
fn op_form<T: Fl>(form: u32, op: u32, a: T, b: T, c: T, [al0, al1, beta]: [T; 3]) -> T {
    match form {
        2 => {
            let r = tensor_op(op, a * al0, b * al1);
            if beta == T::ZERO { r } else { beta.fma(c, r) }
        }
        4 => {
            let r = tensor_op(op, a * al0, b * al1);
            if beta == T::ZERO { T::ZERO + r } else { c * beta + r }
        }
        _ => match op {
            0 => c.fma(beta, b.fma(al1, a * al0)),
            1 => (b * al1).fma(a * al0, c * beta),
            _ => c.fma(beta, tensor_op(op, b * al1, a * al0)),
        },
    }
}

/// The kernels `op_tensor_float_kernels` leaves: Op2dTensorLite (rank 3 of batch 1, with and without beta),
/// Op3dTensorGeneric (rank 3), Op5dTensorGeneric (rank 5), Op4dTensorGeneric (rank 4, B broadcast over C only),
/// each operation, in float, and OpTensorFwdBias and Op2dTensorLite in double.
#[test]
fn op_tensor_float_forms() {
    let Some(hd) = handle() else { return };
    let f = [1.3f32, -0.7, 0.3];
    let cases: [(&[usize], &[usize], u32); 5] = [
        (&[1, 6, 20], &[1, 6, 20], 4),
        (&[1, 6, 20], &[1, 1, 20], 4),
        (&[2, 3, 20], &[1, 3, 1], 1),
        (&[2, 3, 2, 2, 5], &[1, 3, 1, 1, 1], 2),
        (&[2, 3, 4, 5], &[2, 1, 4, 5], 2),
    ];
    for (lens, blens, form) in cases {
        let n: usize = lens.iter().product();
        let (a, b, c) = (data(n, 41), data(blens.iter().product(), 42), data(n, 43));
        let (t, tb) = (f32_tensor(lens), f32_tensor(blens));
        // B's element of C's element i.
        let bi = |i: usize| {
            let (mut i, mut o, mut s) = (i, 0, 1);
            for d in (0..lens.len()).rev() {
                if blens[d] != 1 {
                    o += (i % lens[d]) * s;
                }
                s *= blens[d];
                i /= lens[d];
            }
            o
        };
        for beta in [f[2], 0.0] {
            for op in 0..4u32 {
                let (ap, bp, cp) = (dev(&a), dev(&b), dev(&c));
                ok(op_tensor(hd, op, [f[0], f[1], beta], t, ap, tb, bp, t, cp));
                let want: Vec<f32> =
                    (0..n).map(|i| op_form(form, op, a[i], b[bi(i)], c[i], [f[0], f[1], beta])).collect();
                for (i, (g, w)) in host::<f32>(cp, n).iter().zip(&want).enumerate() {
                    assert_eq!(g.to_bits(), w.to_bits(), "{lens:?} B {blens:?} op {op} beta {beta} element {i}");
                }
                free(ap);
                free(bp);
            }
        }
    }
    // Double: the factors converted from float.
    use miopenDataType_t::miopenDouble;
    let fd = f.map(f64::from);
    for (lens, blens, form) in [([2usize, 3, 4, 5], [1usize, 3, 1, 1], 2), ([1, 6, 20, 1], [1, 6, 20, 1], 0)] {
        let n: usize = lens.iter().product();
        let a: Vec<f64> = data(n, 44).iter().map(|&v| f64::from(v) * (1.0 + 1e-9)).collect();
        let bn: usize = blens.iter().product();
        let b: Vec<f64> = data(bn, 45).iter().map(|&v| f64::from(v) / 3.0).collect();
        let c: Vec<f64> = data(n, 46).iter().map(|&v| f64::from(v) * 7.0).collect();
        let (t, tb) = (tensor(miopenDouble, &lens), tensor(miopenDouble, &blens));
        for op in 0..4u32 {
            let (ap, bp, cp) = (dev(&a), dev(&b), dev(&c));
            ok(op_tensor(hd, op, f, t, ap, tb, bp, t, cp));
            let got = host::<f64>(cp, n);
            for i in 0..n {
                let bv = if bn == n { b[i] } else { b[i / 20 % 3] };
                // Rank 4 packed with B as C: Op4dTensorLite (HIP), the sum fused with a * al0, then with c * beta.
                let w = if form == 0 {
                    let r =
                        if op == 0 { a[i].mul_add(fd[0], bv * fd[1]) } else { tensor_op(op, a[i] * fd[0], bv * fd[1]) };
                    c[i].mul_add(fd[2], r)
                } else {
                    op_form(form, op, a[i], bv, c[i], fd)
                };
                assert_eq!(got[i].to_bits(), w.to_bits(), "double {lens:?} op {op} element {i}");
            }
            free(ap);
            free(bp);
        }
    }
}

/// MIOpenSoftmax.cl's threads per row: 256, or BATCH_SIZE for rows shorter than 256 (softmax.cpp:58-108).
fn softmax_threads(vs: usize) -> usize {
    if vs >= 256 {
        return 256;
    }
    let q = 256 / vs;
    256 / if q == 1 { 2 } else { q.next_power_of_two() }
}

/// Each of `g` threads folding elements t, t + g, ... with `fold`, then the halving tree with `pair`.
fn tree<T: Copy>(vals: &[T], g: usize, init: T, fold: impl Fn(T, T) -> T, pair: impl Fn(T, T) -> T) -> T {
    let mut l: Vec<T> = (0..g).map(|t| vals.iter().skip(t).step_by(g).fold(init, |acc, &v| fold(acc, v))).collect();
    let mut k = g / 2;
    while k > 0 {
        for b in 0..k {
            l[b] = pair(l[b], l[b + k]);
        }
        k /= 2;
    }
    l[0]
}

/// MIOpenSoftmax.cl's LogAddExp in float.
fn log_add_exp(x: f32, y: f32) -> f32 {
    let a = x.max(y);
    if a <= -1e20 {
        return -1e20;
    }
    let b = x.min(y);
    if b <= -1e20 {
        return a;
    }
    let c = b - a;
    if c <= -1e20 { a } else { a + ocml::logf(ocml::expf(c) + 1.0) }
}

/// MIOpen's softmax forward of packed float N, C, H, W `x` into `y0` (`y = alpha * softmax + beta * y0`) as its kernels
/// compute it: `AttnSoftmax` (MIOpenSoftmaxAttn.cpp) for ACCURATE INSTANCE rows with alpha 1 and beta 0, longer
/// than 16 or at most 1024 of them, its `threads` per row (nextPow2 of the length, 64 to 256) folding then pairing
/// in a tree, `1 / sum` correctly rounded times each `expf`; else MIOpenSoftmax.cl's `SoftmaxForward` with
/// `softmax_threads` per row, its halving trees, OpenCL's division (`divf`) and `beta` fused.
#[allow(clippy::too_many_arguments)]
fn softmax_fwd_ref(lens: [usize; 4], mode: u32, alg: u32, alpha: f32, beta: f32, x: &[f32], y0: &[f32]) -> Vec<f32> {
    let [b, c, hh, w] = lens;
    let instance = mode == MIOPEN_SOFTMAX_MODE_INSTANCE;
    let (rows, len, sp) = if instance { (b, c * hh * w, 1) } else { (b * hh * w, c, hh * w) };
    let mut y = y0.to_vec();
    let attn = instance && alg == MIOPEN_SOFTMAX_ACCURATE && alpha == 1.0 && beta == 0.0 && (len > 16 || rows <= 1024);
    for r in 0..rows {
        let (bn, s) = (r / sp, r % sp);
        let idx: Vec<usize> = (0..len).map(|i| (bn * len + i) * sp + s).collect();
        let v: Vec<f32> = idx.iter().map(|&k| x[k]).collect();
        if attn {
            let t = if len == 1 { 2 } else { len.next_power_of_two() }.clamp(64, 256);
            let pair_tree = |mut l: Vec<f32>, op: &dyn Fn(f32, f32) -> f32| {
                let mut k = 1;
                while k < t {
                    for i in (0..t).step_by(2 * k) {
                        l[i] = op(l[i + k], l[i]);
                    }
                    k *= 2;
                }
                l[0]
            };
            let m: Vec<f32> = (0..t)
                .map(|i| v.iter().skip(i + t).step_by(t).fold(if i < len { v[i] } else { f32::MIN }, |m, &e| e.max(m)))
                .collect();
            let mx = pair_tree(m, &|a, b| a.max(b));
            let e: Vec<f32> = (0..t)
                .map(|i| {
                    let first = if i < len { ocml::expf(v[i] - mx) } else { 0.0 };
                    v.iter().skip(i + t).step_by(t).fold(first, |s, &e| ocml::expf(e - mx) + s)
                })
                .collect();
            let rs = 1.0 / pair_tree(e, &|a, b| a + b);
            for (&k, &e) in idx.iter().zip(&v) {
                y[k] = ocml::expf(e - mx) * rs;
            }
            continue;
        }
        let g = softmax_threads(len);
        let mx = if alg == MIOPEN_SOFTMAX_FAST { 0.0 } else { tree(&v, g, f32::MIN, |t, e| e.max(t), f32::max) };
        let sum = if alg == MIOPEN_SOFTMAX_LOG {
            tree(&v, g, -1e20, |t, e| log_add_exp(e - mx, t), log_add_exp)
        } else {
            tree(&v, g, 0.0, |t, e| t + ocml::expf(if alg == MIOPEN_SOFTMAX_FAST { e } else { e - mx }), |a, b| a + b)
        };
        for (&k, &e) in idx.iter().zip(&v) {
            let mut o = if alg == MIOPEN_SOFTMAX_FAST { e } else { e - mx };
            if alg != MIOPEN_SOFTMAX_LOG {
                o = ocml::expf(o);
            }
            o = if alg == MIOPEN_SOFTMAX_LOG { o - sum } else { ocml::divf(o, sum) };
            if alpha != 1.0 {
                o *= alpha;
            }
            if beta != 0.0 {
                o = y0[k].mul_add(beta, o);
            }
            y[k] = o;
        }
    }
    y
}

/// MIOpenSoftmax.cl's `SoftmaxBackward` (ACCURATE, CHANNEL) over packed N, C, H, W in float or half arithmetic.
#[allow(clippy::too_many_arguments)]
fn softmax_bwd_ref(lens: [usize; 4], y: &[f32], dy: &[f32], dx: &[f32], alpha: f32, beta: f32, half: bool) -> Vec<f32> {
    let [n, c, hh, w] = lens;
    let sp = hh * w;
    let g = softmax_threads(c);
    let r = |v: f64| if half { h64(v) } else { v as f32 };
    let mut out = dx.to_vec();
    for b in 0..n {
        for s in 0..sp {
            let idx: Vec<usize> = (0..c).map(|i| (b * c + i) * sp + s).collect();
            let pairs: Vec<(f32, f32)> = idx.iter().map(|&k| (y[k], dy[k])).collect();
            let dot = tree(
                &pairs.iter().map(|&p| (p, 0.0f32)).collect::<Vec<_>>(),
                g,
                ((0.0, 0.0), 0.0),
                |acc, ((yv, gv), _)| ((0.0, 0.0), r(yv as f64 * gv as f64 + acc.1 as f64)),
                |a, b| ((0.0, 0.0), r(a.1 as f64 + b.1 as f64)),
            )
            .1;
            for &k in &idx {
                let mut v = r((r(dy[k] as f64 - dot as f64)) as f64 * y[k] as f64);
                if alpha != 1.0 {
                    v = if half { h(v * alpha) } else { v * alpha };
                }
                if beta != 0.0 {
                    v = if half { h(dx[k].mul_add(beta, v)) } else { dx[k].mul_add(beta, v) };
                }
                out[k] = v;
            }
        }
    }
    out
}

fn softmax_desc_run_bwd(
    hd: miopenHandle_t,
    t: miopenTensorDescriptor_t,
    alpha: f32,
    beta: f32,
    ptrs: [*mut std::ffi::c_void; 3],
) {
    let (al, be) = ab(&alpha, &beta);
    ok(unsafe {
        miopenSoftmaxBackward_V2(
            hd,
            al,
            t,
            ptrs[0],
            t,
            ptrs[1],
            be,
            t,
            ptrs[2],
            MIOPEN_SOFTMAX_ACCURATE,
            MIOPEN_SOFTMAX_MODE_CHANNEL,
        )
    });
}

#[test]
fn softmax_backward_order_and_precision() {
    use miopenDataType_t::*;
    let Some(hd) = handle() else { return };
    // 300 channels: CSR-vector (256 threads per row); 5 channels: CSR-stream (4 threads per row).
    for lens in [[2usize, 300, 2, 2], [3, 5, 2, 3]] {
        let n: usize = lens.iter().product();
        let y: Vec<f32> = data(n, 41).iter().map(|v| h(v.abs())).collect();
        let dy: Vec<f32> = data(n, 42).iter().map(|&v| h(v)).collect();
        let dx: Vec<f32> = data(n, 43).iter().map(|&v| h(v)).collect();
        for (alpha, beta) in [(1.0f32, 0.0f32), (0.7, 0.3)] {
            let t = f32_tensor(&lens);
            let (yp, dyp, dxp) = (dev(&y), dev(&dy), dev(&dx));
            softmax_desc_run_bwd(hd, t, alpha, beta, [yp, dyp, dxp]);
            same(&host::<f32>(dxp, n), &softmax_bwd_ref(lens, &y, &dy, &dx, alpha, beta, false));
            free(yp);
            free(dyp);
            let th = tensor(miopenHalf, &lens);
            let enc = |v: &[f32]| -> Vec<u16> { v.iter().map(|&x| num::half(x)).collect() };
            let (yp, dyp, dxp) = (dev(&enc(&y)), dev(&enc(&dy)), dev(&enc(&dx)));
            softmax_desc_run_bwd(hd, th, alpha, beta, [yp, dyp, dxp]);
            let got: Vec<f32> = host::<u16>(dxp, n).into_iter().map(num::from_f16).collect();
            same(&got, &softmax_bwd_ref(lens, &y, &dy, &dx, alpha, beta, true));
            free(yp);
            free(dyp);
        }
    }
}

/// The offsets of a tensor's elements in logical (row-major) order.
fn offsets(lens: &[usize], strides: &[usize]) -> Vec<usize> {
    let mut out = vec![0usize];
    for (&l, &st) in lens.iter().zip(strides) {
        out = out.iter().flat_map(|&o| (0..l).map(move |i| o + i * st)).collect();
    }
    out
}

/// Softmax forward of tensors MIOpen 7.2.4 addresses wrongly (ARCHITECTURE.md, MIOpen's deviations): a W stride
/// other than 1 (which MIOpen takes as 1), five dimensions (of which MIOpen takes the first four) and three (MIOpen
/// reading a fourth past the descriptor's), each bit for bit the softmax of the same values as packed N, C, H, W,
/// the elements outside the tensor untouched; five dimensions whose middle ones are not one dimension refused.
#[test]
fn softmax_any_rank_and_w_stride() {
    let Some(hd) = handle() else { return };
    let (one, zero) = (1.0f32, 0.0f32);
    let (al, be) = ab(&one, &zero);
    let cases: [(&[usize], &[usize], [usize; 4]); 3] = [
        (&[2, 7, 3, 5], &[210, 30, 10, 2], [2, 7, 3, 5]),
        (&[2, 6, 2, 3, 4], &[144, 24, 12, 4, 1], [2, 6, 6, 4]),
        (&[3, 10, 4], &[40, 4, 1], [3, 10, 4, 1]),
    ];
    for (lens, strides, four) in cases {
        let span = lens.iter().zip(strides).map(|(&l, &s)| (l - 1) * s).sum::<usize>() + 1;
        let at = offsets(lens, strides);
        let x: Vec<f32> = data(span, 53).iter().map(|v| v * 4.0).collect();
        let xl: Vec<f32> = at.iter().map(|&o| x[o]).collect();
        let fill = vec![7.0f32; span];
        for mode in [MIOPEN_SOFTMAX_MODE_CHANNEL, MIOPEN_SOFTMAX_MODE_INSTANCE] {
            for alg in [MIOPEN_SOFTMAX_ACCURATE, MIOPEN_SOFTMAX_LOG] {
                let t = strided(miopenDataType_t::miopenFloat, lens, strides);
                let (xp, yp) = (dev(&x), dev(&fill));
                ok(unsafe { miopenSoftmaxForward_V2(hd, al, t, xp, be, t, yp, alg, mode) });
                let y = host::<f32>(yp, span);
                let want = softmax_fwd_ref(four, mode, alg, 1.0, 0.0, &xl, &vec![0.0; xl.len()]);
                same(&at.iter().map(|&o| y[o]).collect::<Vec<_>>(), &want);
                let mut outside = vec![true; span];
                at.iter().for_each(|&o| outside[o] = false);
                assert!((0..span).filter(|&o| outside[o]).all(|o| y[o] == 7.0), "{lens:?}: wrote outside the tensor");
                free(xp);
            }
        }
    }
    // N, C, D, H, W with H outside D: D and H are not one dimension.
    let t = strided(miopenDataType_t::miopenFloat, &[2, 3, 4, 5, 6], &[360, 120, 6, 24, 1]);
    let (xp, yp) = (zeros::<f32>(720), zeros::<f32>(720));
    let (acc, chan) = (MIOPEN_SOFTMAX_ACCURATE, MIOPEN_SOFTMAX_MODE_CHANNEL);
    assert_eq!(unsafe { miopenSoftmaxForward_V2(hd, al, t, xp, be, t, yp, acc, chan) }, miopenStatusBadParm);
    free(xp);
    free(yp);
}

#[test]
fn softmax_forward_paths() {
    let Some(hd) = handle() else { return };
    // Instance mode of packed float rows (AttnSoftmax) and channel mode (MIOpenSoftmax.cl), accurate and log.
    for (lens, mode) in [
        ([4usize, 40, 1, 1], MIOPEN_SOFTMAX_MODE_INSTANCE),
        ([2, 300, 1, 1], MIOPEN_SOFTMAX_MODE_INSTANCE),
        ([2, 300, 2, 2], MIOPEN_SOFTMAX_MODE_CHANNEL),
        ([3, 5, 2, 3], MIOPEN_SOFTMAX_MODE_CHANNEL),
    ] {
        let n: usize = lens.iter().product();
        let x: Vec<f32> = data(n, 51).iter().map(|v| v * 4.0).collect();
        let y0: Vec<f32> = data(n, 52);
        for (alg, alpha, beta) in [
            (MIOPEN_SOFTMAX_ACCURATE, 1.0f32, 0.0f32),
            (MIOPEN_SOFTMAX_LOG, 1.0, 0.0),
            (MIOPEN_SOFTMAX_FAST, 1.0, 0.0),
            (MIOPEN_SOFTMAX_ACCURATE, 0.5, 0.25),
        ] {
            let t = f32_tensor(&lens);
            let (xp, yp) = (dev(&x), dev(&y0));
            let (al, be) = ab(&alpha, &beta);
            ok(unsafe { miopenSoftmaxForward_V2(hd, al, t, xp, be, t, yp, alg, mode) });
            let got = host::<f32>(yp, n);
            same(&got, &softmax_fwd_ref(lens, mode, alg, alpha, beta, &x, &y0));
            free(xp);
        }
    }
}

/// A pooling problem of packed N, C, D, H, W data (a 2-dimensional one has depth 1, window 1, padding 0).
#[derive(Clone, Copy)]
struct PoolCase {
    lens: [usize; 5],
    out: [usize; 3],
    k: [i64; 3],
    p: [i64; 3],
    s: [i64; 3],
}

impl PoolCase {
    /// For each output in order: its window's start and end, unclipped, per dimension.
    fn window(&self, o: [i64; 3]) -> ([i64; 3], [i64; 3]) {
        let st = [0, 1, 2].map(|a| o[a] * self.s[a] - self.p[a]);
        (st, [0, 1, 2].map(|a| st[a] + self.k[a]))
    }
}

/// v_max of `best` and `v` (fmaxf of pooling_functions.h): -0 below +0, `best` (never NaN) for a NaN `v`.
fn amd_max(best: f32, v: f32) -> f32 {
    if v > best {
        v
    } else if v == best {
        f32::from_bits(best.to_bits() & v.to_bits())
    } else {
        best
    }
}

/// MIOpen's pooling of `x` (mode 0 max, 1 average excluding padding, 2 including it) in its kernels' order, `r`
/// rounding to the data's type: the output, the indices within the window, within the image (as MIOpen's driver,
/// mloPoolingHost.hpp, expects them). The tiled kernels (MIOpenPooling.cpp, MIOpenPoolingND.cpp) take maxima by
/// fmax unless `save` and the excluding average's reciprocal by v_rcp_f32; the `naive` one
/// (MIOpenPoolingForwardNaive.cpp) by `>` and `1 / n`.
fn pool_ref(x: &[f32], c: &PoolCase, mode: u32, save: bool, naive: bool, r: impl Fn(f32) -> f32) -> [Vec<f32>; 3] {
    let [n, ch, dd, hh, ww] = c.lens;
    let sp = [dd as i64, hh as i64, ww as i64];
    let (mut y, mut mw, mut mi) = (vec![], vec![], vec![]);
    for b in 0..n * ch {
        for od in 0..c.out[0] as i64 {
            for oh in 0..c.out[1] as i64 {
                for ow in 0..c.out[2] as i64 {
                    let (st, en) = c.window([od, oh, ow]);
                    let lo = [0, 1, 2].map(|a| st[a].max(0));
                    let hi = [0, 1, 2].map(|a| en[a].min(sp[a]));
                    let at = |d: i64, h: i64, w: i64| x[b * dd * hh * ww + ((d * sp[1] + h) * sp[2] + w) as usize];
                    let (mut best, mut iw, mut ii, mut acc) = (f32::MIN, 0.0, 0.0, 0.0f32);
                    for d in lo[0]..hi[0] {
                        for h in lo[1]..hi[1] {
                            for w in lo[2]..hi[2] {
                                let v = at(d, h, w);
                                acc += v;
                                if !save && !naive {
                                    best = amd_max(best, v);
                                } else if v > best {
                                    best = v;
                                    iw = (((d - st[0]) * c.k[1] + h - st[1]) * c.k[2] + w - st[2]) as f32;
                                    ii = ((d * sp[1] + h) * sp[2] + w) as f32;
                                }
                            }
                        }
                    }
                    let cnt: i64 = (0..3).map(|a| hi[a] - lo[a]).product();
                    let full: i64 = c.k.iter().product();
                    let inv = match mode {
                        _ if naive => 1.0 / (if mode == 1 { cnt.max(1) } else { full }) as f32,
                        1 => ocml::v_rcp_f32(cnt.max(1) as f32),
                        _ => 1.0 / full as f32,
                    };
                    y.push(if mode == 0 { best } else { r(acc * inv) });
                    mw.push(iw);
                    mi.push(ii);
                }
            }
        }
    }
    [y, mw, mi]
}

/// The backward of `pool_ref`: each input's covering outputs in order, max adding the gradients whose saved index
/// (`mask`, within the image when `image`) names it, rounding each sum with `r`; averages add gradient times
/// reciprocal into a float sum, fused (MIOpenPoolingBwd.cpp) or not (MIOpenPoolingBwdND.cpp).
#[allow(clippy::too_many_arguments)]
fn pool_bwd_ref(
    dy: &[f32],
    mask: &[f32],
    image: bool,
    c: &PoolCase,
    mode: u32,
    fused: bool,
    r: impl Fn(f32) -> f32,
) -> Vec<f32> {
    let [n, ch, dd, hh, ww] = c.lens;
    let sp = [dd as i64, hh as i64, ww as i64];
    let out = c.out.map(|o| o as i64);
    let mut dx = vec![];
    for b in 0..n * ch {
        for d in 0..sp[0] {
            for h in 0..sp[1] {
                for w in 0..sp[2] {
                    let pos = [d, h, w];
                    let range = |a: usize| {
                        let q = pos[a] + c.p[a];
                        let lo = if q < c.k[a] { 0 } else { (q - c.k[a]) / c.s[a] + 1 };
                        lo..(q / c.s[a] + 1).min(out[a])
                    };
                    let (mut sum, mut acc) = (0.0f32, 0.0f32);
                    for od in range(0) {
                        for oh in range(1) {
                            for ow in range(2) {
                                let o =
                                    b * c.out.iter().product::<usize>() + ((od * out[1] + oh) * out[2] + ow) as usize;
                                let (st, en) = c.window([od, oh, ow]);
                                if mode == 0 {
                                    let want = if image {
                                        (d * sp[1] + h) * sp[2] + w
                                    } else {
                                        ((d - st[0]) * c.k[1] + h - st[1]) * c.k[2] + w - st[2]
                                    };
                                    if mask[o] == want as f32 {
                                        sum = r(sum + dy[o]);
                                    }
                                } else {
                                    let cnt: i64 = (0..3).map(|a| en[a].min(sp[a]) - st[a].max(0)).product();
                                    let inv = if mode == 1 {
                                        ocml::v_rcp_f32(cnt.max(1) as f32)
                                    } else {
                                        1.0 / c.k.iter().product::<i64>() as f32
                                    };
                                    acc = if fused { dy[o].mul_add(inv, acc) } else { acc + dy[o] * inv };
                                }
                            }
                        }
                    }
                    dx.push(if mode == 0 { sum } else { r(acc) });
                }
            }
        }
    }
    dx
}

/// Device data of the type `dt` holding `v` (each exact in it) at the positions `at` gives (packed when `None`).
fn pool_dev(dt: u32, v: &[f32], at: Option<&dyn Fn(usize) -> usize>) -> *mut std::ffi::c_void {
    let end = (0..v.len()).map(|i| at.map_or(i, |f| f(i)) + 1).max().unwrap_or(0);
    let mut m = vec![0.0f32; end];
    for (i, &x) in v.iter().enumerate() {
        m[at.map_or(i, |f| f(i))] = x;
    }
    if dt == miopenDataType_t::miopenHalf {
        dev(&m.iter().map(|&x| num::half(x)).collect::<Vec<u16>>())
    } else {
        dev(&m)
    }
}

/// `n` values of device data of the type `dt`, read at the positions `at` gives; freed.
fn pool_host(dt: u32, p: *mut std::ffi::c_void, n: usize, at: Option<&dyn Fn(usize) -> usize>) -> Vec<f32> {
    let m: Vec<f32> = if dt == miopenDataType_t::miopenHalf {
        host::<u16>(p, n).into_iter().map(num::from_f16).collect()
    } else {
        host::<f32>(p, n)
    };
    (0..n).map(|i| m[at.map_or(i, |f| f(i))]).collect()
}

/// A tensor's lengths, strides, and the memory position of each element of its packed N, C, D, H, W order.
type Layout = (Vec<usize>, Vec<usize>, Box<dyn Fn(usize) -> usize>);

/// Runs a pooling forward (saving indices of the index mode `image` when given) and, when `fused` is given, the
/// backward, against `pool_ref` and `pool_bwd_ref`: outputs, the saved indices (8-bit), gradients, bit for bit.
/// `nhwc` lays both tensors out channels last.
#[allow(clippy::too_many_arguments)]
fn pool_check(
    hd: miopenHandle_t,
    dt: u32,
    c: &PoolCase,
    mode: u32,
    image: Option<u32>,
    naive: bool,
    fused: Option<bool>,
    nhwc: bool,
    x: &[f32],
    dy: &[f32],
) {
    let r = |v: f32| if dt == miopenDataType_t::miopenHalf { h(v) } else { v };
    let three = c.lens[2] > 1 || c.k[0] > 1;
    let shape = |sp: [usize; 3]| -> Layout {
        let [n, ch] = [c.lens[0], c.lens[1]];
        let [d, h, w] = sp;
        let lens: Vec<usize> = if three { vec![n, ch, d, h, w] } else { vec![n, ch, h, w] };
        // Strides of N, C, D, H, W channels last, and the memory position of a packed NCDHW index.
        let st5 =
            if nhwc { [d * h * w * ch, 1, h * w * ch, w * ch, ch] } else { [ch * d * h * w, d * h * w, h * w, w, 1] };
        let strides: Vec<usize> = if three { st5.to_vec() } else { vec![st5[0], st5[1], st5[3], st5[4]] };
        let at = move |i: usize| {
            let (wi, hi, di, ci, ni) =
                (i % w, (i / w) % h, (i / (w * h)) % d, (i / (w * h * d)) % ch, i / (w * h * d * ch));
            ni * st5[0] + ci * st5[1] + di * st5[2] + hi * st5[3] + wi * st5[4]
        };
        (lens, strides, Box::new(at))
    };
    let (xl, xs, xat) = shape([c.lens[2], c.lens[3], c.lens[4]]);
    let (yl, ys, yat) = shape(c.out);
    let (xd, yd) = (strided(dt, &xl, &xs), strided(dt, &yl, &ys));
    let (n, m) = (x.len(), dy.len());
    let mut d = null_mut();
    ok(unsafe { miopenCreatePoolingDescriptor(&mut d) });
    let w: Vec<i32> = c.k.iter().map(|&v| v as i32).collect();
    let p: Vec<i32> = c.p.iter().map(|&v| v as i32).collect();
    let s: Vec<i32> = c.s.iter().map(|&v| v as i32).collect();
    let off = if three { 0 } else { 1 };
    ok(unsafe {
        miopenSetNdPoolingDescriptor(d, mode, 3 - off as i32, w[off..].as_ptr(), p[off..].as_ptr(), s[off..].as_ptr())
    });
    ok(unsafe { miopenSetPoolingWorkSpaceIndexMode(d, image.unwrap_or(0)) });
    let (one, zero) = (1.0f32, 0.0f32);
    let (al, be) = ab(&one, &zero);
    let [want, mw, mi] = pool_ref(x, c, mode, image.is_some(), naive, r);
    let (xp, yp) = (pool_dev(dt, x, Some(&*xat)), zeros::<f32>(m));
    let ws = if image.is_some() { zeros::<u8>(m) } else { null_mut() };
    // MIOpen's driver passes the workspace with size 0: MIOpen does not measure it.
    ok(unsafe { miopenPoolingForward(hd, d, al, xd, xp, be, yd, yp, image.is_some(), ws, 0) });
    same(&pool_host(dt, yp, m, Some(&*yat)), &want);
    let mask = if image == Some(1) { mi } else { mw };
    if mode == 0 && image.is_some() {
        let got: Vec<f32> = peek::<u8>(ws, m).into_iter().map(f32::from).collect();
        assert_eq!(got, mask, "indices, image {image:?}");
    }
    if let Some(fused) = fused {
        let (dyp, dxp) = (pool_dev(dt, dy, Some(&*yat)), zeros::<f32>(n));
        ok(unsafe { miopenPoolingBackward(hd, d, al, yd, null_mut(), yd, dyp, xd, null_mut(), be, xd, dxp, ws) });
        let want = pool_bwd_ref(dy, &mask, image == Some(1), c, mode, fused, r);
        same(&pool_host(dt, dxp, n, Some(&*xat)), &want);
        free(dyp);
    } else if mode == 0 && image == Some(0) && three {
        // No backward solver takes indices within the window of 3-dimensional pooling.
        let dxp = zeros::<f32>(n);
        let st = unsafe { miopenPoolingBackward(hd, d, al, yd, null_mut(), yd, yp, xd, null_mut(), be, xd, dxp, ws) };
        assert_eq!(st, miopenStatusNotImplemented);
        free(dxp);
    }
    free(xp);
    if !ws.is_null() {
        free(ws);
    }
    ok(unsafe { miopenDestroyPoolingDescriptor(d) });
}

/// `v`'s positive values +0, its values above -0.5 -0: windows whose maximum is zero of either sign, first.
fn signed_zeros(v: &[f32]) -> Vec<f32> {
    v.iter()
        .map(|&x| {
            if x > 0.0 {
                0.0
            } else if x > -0.5 {
                -0.0
            } else {
                x
            }
        })
        .collect()
}

#[test]
fn pooling_2d_as_miopen() {
    use miopenDataType_t::*;
    use miopenPoolingMode_t::*;
    let Some(hd) = handle() else { return };
    let lens = [2usize, 3, 7, 9];
    let olens = [2usize, 3, 4, 5];
    let c = PoolCase { lens: [2, 3, 1, 7, 9], out: [1, 4, 5], k: [1, 3, 2], p: [0, 1, 1], s: [1, 2, 2] };
    let (n, m) = (lens.iter().product::<usize>(), olens.iter().product::<usize>());
    // Halves, some repeated (zeros of both signs among them), so maxima tie.
    let x: Vec<f32> = data(n, 61).iter().map(|v| h((v * 8.0).round() / 4.0)).collect();
    let dy: Vec<f32> = data(m, 62).iter().map(|&v| h(v)).collect();
    // Zeros of both signs among negatives: maxima taken without saving indices (fmax) are +0 where `>` keeps -0.
    let xz = signed_zeros(&x);
    let (one, zero, half_) = (1.0f32, 0.0f32, 0.5f32);
    for dt in [miopenFloat, miopenHalf] {
        for mode in [miopenPoolingMax, miopenPoolingAverage, miopenPoolingAverageInclusive] {
            // MIOpenPooling.cpp forward, MIOpenPoolingBwd.cpp backward (fused), NCHW and NHWC (transposed).
            for nhwc in [false, true] {
                for image in [0u32, 1] {
                    pool_check(hd, dt, &c, mode, Some(image), false, Some(true), nhwc, &x, &dy);
                }
            }
            if mode == miopenPoolingMax {
                pool_check(hd, dt, &c, mode, None, false, None, false, &xz, &dy);
            }
            // Factors other than 1 and 0: a MIOPEN_THROW without a status.
            let mut d = null_mut();
            ok(unsafe { miopenCreatePoolingDescriptor(&mut d) });
            ok(unsafe { miopenSet2dPoolingDescriptor(d, mode, 3, 2, 1, 1, 2, 2) });
            let (xd, yd) = (tensor(dt, &lens), tensor(dt, &olens));
            let (al, be) = ab(&half_, &zero);
            let (xp, yp) = (zeros::<f32>(n), zeros::<f32>(m));
            let st = unsafe { miopenPoolingForward(hd, d, al, xd, xp, be, yd, yp, false, null_mut(), 0) };
            assert_eq!(st, miopenStatusUnknownError);
            free(xp);
            free(yp);
            ok(unsafe { miopenDestroyPoolingDescriptor(d) });
        }
    }
    // y and dy with rows padded to 8: the indices stay in y's packed order (MIOpen 7.2.4's MIOpenPooling.cpp writes
    // each at its output's offset, past the workspace's y.elements(), and MIOpenPoolingBwd.cpp reads it at dy's).
    {
        let ys = [3 * 4 * 8, 4 * 8, 8, 1];
        let at = |i: usize| (i / 20) * 32 + (i % 20) / 5 * 8 + i % 5;
        let (xd, yd) = (tensor(miopenFloat, &lens), strided(miopenFloat, &olens, &ys));
        let mut d = null_mut();
        ok(unsafe { miopenCreatePoolingDescriptor(&mut d) });
        ok(unsafe { miopenSet2dPoolingDescriptor(d, miopenPoolingMax, 3, 2, 1, 1, 2, 2) });
        ok(unsafe { miopenSetPoolingWorkSpaceIndexMode(d, 1) });
        let [want, _, mi] = pool_ref(&x, &c, 0, true, false, |v| v);
        let (al, be) = ab(&one, &zero);
        let (xp, yp, ws) = (dev(&x), zeros::<f32>(6 * 32), zeros::<u8>(6 * 32));
        ok(unsafe { miopenPoolingForward(hd, d, al, xd, xp, be, yd, yp, true, ws, 0) });
        let (y, w) = (host::<f32>(yp, 6 * 32), host::<u8>(ws, 6 * 32));
        same(&(0..m).map(|i| y[at(i)]).collect::<Vec<_>>(), &want);
        assert_eq!(w[..m].iter().map(|&v| f32::from(v)).collect::<Vec<_>>(), mi);
        let (wsp, dyp, dxp) = (dev(&w), pool_dev(miopenFloat, &dy, Some(&at)), zeros::<f32>(n));
        ok(unsafe { miopenPoolingBackward(hd, d, al, yd, null_mut(), yd, dyp, xd, null_mut(), be, xd, dxp, wsp) });
        same(&host::<f32>(dxp, n), &pool_bwd_ref(&dy, &mi, true, &c, 0, true, |v| v));
        for p in [xp, wsp, dyp] {
            free(p);
        }
        ok(unsafe { miopenDestroyPoolingDescriptor(d) });
    }
    // bfloat16: no solver.
    let mut d = null_mut();
    ok(unsafe { miopenCreatePoolingDescriptor(&mut d) });
    ok(unsafe { miopenSet2dPoolingDescriptor(d, 0, 3, 2, 1, 1, 2, 2) });
    let (xd, yd) = (tensor(miopenBFloat16, &lens), tensor(miopenBFloat16, &olens));
    let (xp, yp, ws) = (zeros::<u16>(n), zeros::<u16>(m), zeros::<u8>(m));
    let (al, be) = ab(&one, &zero);
    assert_eq!(unsafe { miopenPoolingForward(hd, d, al, xd, xp, be, yd, yp, true, ws, m) }, miopenStatusNotImplemented);
    // A null workspace with indices to save: MIOpen's std::invalid_argument.
    let (xd, yd) = (f32_tensor(&lens), f32_tensor(&olens));
    let st = unsafe { miopenPoolingForward(hd, d, al, xd, xp, be, yd, yp, true, null_mut(), 0) };
    assert_eq!(st, miopenStatusUnknownError);
    free(xp);
    free(yp);
    free(ws);
}

#[test]
fn pooling_3d_as_miopen() {
    use miopenDataType_t::*;
    use miopenPoolingMode_t::*;
    let Some(hd) = handle() else { return };
    // Windows 2 by 3 by 2 over 5 by 6 by 7 (210 places, 8-bit image indices).
    let c = PoolCase { lens: [2, 2, 5, 6, 7], out: [2, 3, 3], k: [2, 3, 2], p: [0, 1, 1], s: [2, 2, 3] };
    let (n, m) = (c.lens.iter().product::<usize>(), 2 * 2 * c.out.iter().product::<usize>());
    let x: Vec<f32> = data(n, 63).iter().map(|v| h((v * 8.0).round() / 4.0)).collect();
    let dy: Vec<f32> = data(m, 64).iter().map(|&v| h(v)).collect();
    let xz = signed_zeros(&x);
    // A window past the tiled kernel's private memory (float: 32 by 64 by 16 places), served by the naive one.
    let big = PoolCase { lens: [1, 2, 16, 16, 16], out: [1, 1, 1], k: [16, 16, 16], p: [1, 1, 1], s: [16, 16, 16] };
    let xb: Vec<f32> = data(2 * 4096, 65).iter().map(|v| (v * 8.0).round() / 4.0).collect();
    for dt in [miopenFloat, miopenHalf] {
        for mode in [miopenPoolingMax, miopenPoolingAverage, miopenPoolingAverageInclusive] {
            // MIOpenPoolingND.cpp forward, MIOpenPoolingBwdND.cpp backward (not fused), NCDHW and NDHWC.
            for nhwc in [false, true] {
                pool_check(hd, dt, &c, mode, Some(1), false, Some(false), nhwc, &x, &dy);
            }
            if mode == miopenPoolingMax {
                // Indices within the window: MIOpenPoolingForwardNaive.cpp, no backward.
                pool_check(hd, dt, &c, mode, Some(0), true, None, false, &xz, &dy);
                pool_check(hd, dt, &c, mode, None, false, None, false, &xz, &dy);
            }
        }
    }
    for mode in [miopenPoolingMax, miopenPoolingAverage, miopenPoolingAverageInclusive] {
        pool_check(hd, miopenFloat, &big, mode, None, true, None, false, &xb, &[0.0; 2]);
    }
}

/// MIOpen's LRN scale `K + sum * aoa` (fused) per element of packed N, C, H, W `x`, its sums of squares built as
/// MIOpenLRNFwd.cl builds them, `r` rounding each operation to the data's type.
#[allow(clippy::too_many_arguments)]
fn lrn_scale_ref(x: &[f32], lens: [usize; 4], cross: bool, n: usize, aoa: f32, k: f32, half: bool) -> Vec<f32> {
    let r = |v: f64| if half { h64(v) } else { v as f32 };
    let add = |a: f32, b: f32| r(a as f64 + b as f64);
    let sub = |a: f32, b: f32| r(a as f64 - b as f64);
    let [bn, c, hh, ww] = lens;
    let (pre, pad) = ((n - 1) / 2, n - (n - 1) / 2 - 1);
    let fin = |acc: f32| r(acc as f64 * aoa as f64 + k as f64);
    let mut out = vec![0.0f32; x.len()];
    if cross {
        for b in 0..bn {
            for p in 0..hh * ww {
                let sq = |ci: usize| {
                    if ci < c {
                        let v = x[(b * c + ci) * hh * ww + p];
                        r(v as f64 * v as f64)
                    } else {
                        0.0
                    }
                };
                let mut acc = 0.0f32;
                for ci in 0..c + pad {
                    if ci < n || ci < c {
                        acc = add(acc, sq(ci));
                    }
                    if ci >= n {
                        acc = sub(acc, sq(ci - n));
                    }
                    if ci >= pad && ci - pad < c {
                        out[(b * c + ci - pad) * hh * ww + p] = fin(acc);
                    }
                }
            }
        }
        return out;
    }
    let (nv, nh) = (if hh <= 8 { 1 } else { 2 }, if ww <= 8 { 1 } else { 2 });
    for plane in 0..bn * c {
        for ty in (0..hh).step_by(nv) {
            for tx in (0..ww).step_by(nh) {
                let v = |jj: usize, ii: usize| {
                    let (rr, cc) = ((ty + jj) as i64 - pre as i64, (tx + ii) as i64 - pre as i64);
                    if rr < 0 || rr >= hh as i64 || cc < 0 || cc >= ww as i64 {
                        return 0.0;
                    }
                    let b = x[plane * hh * ww + rr as usize * ww + cc as usize];
                    r(b as f64 * b as f64)
                };
                let mut acc = [[0.0f32; 2]; 2];
                let (mut psx, mut psxy) = (0.0f32, [0.0f32; 2]);
                let mut jj = 0;
                if nv > 1 {
                    let mut ii = 0;
                    while ii < nh - 1 {
                        psx = v(0, ii);
                        psxy[0] = add(psxy[0], psx);
                        ii += 1;
                    }
                    while ii < n {
                        psxy[0] = add(psxy[0], v(0, ii));
                        ii += 1;
                    }
                    while ii < n + nh - 1 {
                        psxy[ii - n + 1] = add(psxy[ii - n], sub(v(0, ii), psx));
                        ii += 1;
                    }
                    for i in 0..nh {
                        acc[0][i] = add(acc[0][i], psxy[i]);
                    }
                    jj = 1;
                }
                while jj < n {
                    let mut mov = 0.0f32;
                    let mut ii = 0;
                    while ii < nh - 1 {
                        psx = v(jj, ii);
                        mov = add(mov, psx);
                        ii += 1;
                    }
                    while ii < n {
                        mov = add(mov, v(jj, ii));
                        ii += 1;
                    }
                    acc[0][0] = add(acc[0][0], mov);
                    while ii < n + nh - 1 {
                        mov = add(mov, sub(v(jj, ii), psx));
                        acc[0][ii - n + 1] = add(acc[0][ii - n + 1], mov);
                        ii += 1;
                    }
                    jj += 1;
                }
                while jj < n + nv - 1 {
                    let mut ii = 0;
                    while ii < nh - 1 {
                        psx = v(jj, ii);
                        acc[1][0] = add(acc[1][0], psx);
                        ii += 1;
                    }
                    while ii < n {
                        acc[1][0] = add(acc[1][0], v(jj, ii));
                        ii += 1;
                    }
                    let ii1 = ii;
                    while ii < n + nh - 1 {
                        acc[1][ii - n + 1] = add(acc[1][ii - n], v(jj, ii));
                        acc[1][ii - n + 1] = sub(acc[1][ii - n + 1], psx);
                        ii += 1;
                    }
                    for ii in ii1..n + nh - 1 {
                        acc[1][ii - n + 1] = add(acc[1][ii - n + 1], acc[0][ii - n + 1]);
                        acc[1][ii - n + 1] = sub(acc[1][ii - n + 1], psxy[ii - n + 1]);
                    }
                    acc[1][0] = sub(acc[1][0], psxy[0]);
                    acc[1][0] = add(acc[1][0], acc[0][0]);
                    jj += 1;
                }
                for kk in 0..nv {
                    for l in 0..nh {
                        if ty + kk < hh && tx + l < ww {
                            out[plane * hh * ww + (ty + kk) * ww + tx + l] = fin(acc[kk][l]);
                        }
                    }
                }
            }
        }
    }
    out
}

#[test]
fn lrn_running_sums_as_miopen() {
    use miopenDataType_t::*;
    use miopenLRNMode_t::*;
    let Some(hd) = handle() else { return };
    let (one, zero) = (1.0f32, 0.0f32);
    let (al, be) = ab(&one, &zero);
    for (mode, nn, lens) in [
        (miopenLRNCrossChannel, 5u32, [2usize, 7, 3, 4]),
        (miopenLRNCrossChannel, 5, [2, 3, 2, 3]),
        (miopenLRNCrossChannel, 4, [1, 9, 2, 2]),
        (miopenLRNWithinChannel, 3, [2, 2, 10, 11]),
        (miopenLRNWithinChannel, 5, [1, 2, 5, 6]),
        (miopenLRNWithinChannel, 4, [1, 1, 10, 6]),
    ] {
        let (alpha, beta, k) = (0.7f64, 0.75f64, 1.3f64);
        let n: usize = lens.iter().product();
        let x: Vec<f32> = data(n, 71).iter().map(|v| h(v * 3.0)).collect();
        let cross = mode == miopenLRNCrossChannel;
        let area = if cross { nn as f64 } else { (nn * nn) as f64 };
        let mut d = null_mut();
        ok(unsafe { miopenCreateLRNDescriptor(&mut d) });
        ok(unsafe { miopenSetLRNDescriptor(d, mode, nn, alpha, beta, k) });
        for dt in [miopenFloat, miopenHalf] {
            let half = dt == miopenHalf;
            let (aoa, kk) = ((alpha / area) as f32, k as f32);
            let (aoa, kk) = if half { (h_trunc(aoa), h_trunc(kk)) } else { (aoa, kk) };
            let want = lrn_scale_ref(&x, lens, cross, nn as usize, aoa, kk, half);
            let t = tensor(dt, &lens);
            let (xp, yp, ws) = if half {
                let xh: Vec<u16> = x.iter().map(|&v| num::half(v)).collect();
                (dev(&xh), zeros::<u16>(n), zeros::<f32>(n))
            } else {
                (dev(&x), zeros::<f32>(n), zeros::<f32>(n))
            };
            ok(unsafe { miopenLRNForward(hd, d, al, t, xp, be, t, yp, true, ws) });
            let (got, y): (Vec<f32>, Vec<f32>) = if half {
                (
                    peek::<u16>(ws, n).into_iter().map(num::from_f16).collect(),
                    host::<u16>(yp, n).into_iter().map(num::from_f16).collect(),
                )
            } else {
                (peek::<f32>(ws, n), host::<f32>(yp, n))
            };
            same(&got, &want);
            // `y = x * exp(-beta * log(scale))` in the data's arithmetic (OpenCL's `exp` and `log`, half's for half).
            let yw: Vec<f32> = x
                .iter()
                .zip(&want)
                .map(|(&v, &s)| {
                    if half {
                        let (hb, hs) = (ocml::f2h(h_trunc(beta as f32)), ocml::f2h(s));
                        let e = ocml::hexp(ocml::f2h(h(-ocml::h2f(hb) * ocml::h2f(ocml::hlog(hs)))));
                        h(h(v) * ocml::h2f(e))
                    } else {
                        v * ocml::expf(-(beta as f32) * ocml::logf(s))
                    }
                })
                .collect();
            same(&y, &yw);
            free(xp);
            free(ws);
        }
        ok(unsafe { miopenDestroyLRNDescriptor(d) });
    }
}

#[test]
fn lrn_backward_reads_the_workspace() {
    use miopenDataType_t::*;
    use miopenLRNMode_t::*;
    let Some(hd) = handle() else { return };
    let (one, zero) = (1.0f32, 0.0f32);
    let (al, be) = ab(&one, &zero);
    // A workspace of ones: scale^-beta is exactly 1, the rest exact arithmetic in MIOpen's order.
    for (mode, nn, lens) in
        [(miopenLRNCrossChannel, 5u32, [2usize, 7, 3, 4]), (miopenLRNWithinChannel, 3, [1, 2, 5, 6])]
    {
        let (alpha, beta) = (0.7f64, 0.75f64);
        let n: usize = lens.iter().product();
        let [bn, c, hh, ww] = lens;
        let x: Vec<f32> = data(n, 81).iter().map(|&v| h(v)).collect();
        let y: Vec<f32> = data(n, 82).iter().map(|&v| h(v)).collect();
        let dy: Vec<f32> = data(n, 83).iter().map(|&v| h(v)).collect();
        let cross = mode == miopenLRNCrossChannel;
        let mut d = null_mut();
        ok(unsafe { miopenCreateLRNDescriptor(&mut d) });
        ok(unsafe { miopenSetLRNDescriptor(d, mode, nn, alpha, beta, 1.0) });
        for dt in [miopenFloat, miopenHalf] {
            let half = dt == miopenHalf;
            let r = |v: f64| if half { h64(v) } else { v as f32 };
            let tr = |v: f32| if half { h_trunc(v) } else { v };
            let nn = nn as usize;
            let (pre, pad) = ((nn - 1) / 2, nn - (nn - 1) / 2 - 1);
            let ratio_of = |i: usize| r(dy[i] as f64 * y[i] as f64);
            let mut want = vec![0.0f32; n];
            if cross {
                let ratio = tr((2.0 * alpha * beta / nn as f64) as f32);
                for b in 0..bn {
                    for p in 0..hh * ww {
                        let at = |ci: usize| (b * c + ci) * hh * ww + p;
                        let rr = |ci: usize| if ci < c { ratio_of(at(ci)) } else { 0.0 };
                        let mut acc = 0.0f32;
                        for ci in 0..c + pre {
                            if ci < nn || ci < c {
                                acc = r(acc as f64 + rr(ci) as f64);
                            }
                            if ci >= nn {
                                acc = r(acc as f64 - rr(ci - nn) as f64);
                            }
                            if ci >= pre && ci - pre < c {
                                let i = at(ci - pre);
                                let pr = r(r(ratio as f64 * x[i] as f64) as f64 * acc as f64);
                                want[i] = r(dy[i] as f64 - pr as f64);
                            }
                        }
                    }
                }
            } else {
                let (a2, b2) = (tr(alpha as f32), tr(beta as f32));
                for pl in 0..bn * c {
                    for r0 in 0..hh {
                        for c0 in 0..ww {
                            let mut acc = 0.0f32;
                            for k in 0..nn {
                                for q in 0..nn {
                                    let (rr, cc) =
                                        (r0 as i64 - pad as i64 + k as i64, c0 as i64 - pad as i64 + q as i64);
                                    if rr >= 0 && rr < hh as i64 && cc >= 0 && cc < ww as i64 {
                                        acc =
                                            r(acc as f64
                                                + ratio_of(pl * hh * ww + rr as usize * ww + cc as usize) as f64);
                                    }
                                }
                            }
                            let (hs, ws) = (r0 as i64 - pad as i64, c0 as i64 - pad as i64);
                            let area = ((hs + nn as i64).min((hh + pre) as i64) - hs)
                                * ((ws + nn as i64).min((ww + pre) as i64) - ws);
                            let num_ = r(r(2.0 * a2 as f64) as f64 * b2 as f64);
                            // OpenCL's division (`divf`, half's `hdiv`).
                            let adj = if half {
                                ocml::h2f(ocml::hdiv(ocml::f2h(num_), ocml::f2h(area as f32)))
                            } else {
                                ocml::divf(num_, area as f32)
                            };
                            let i = pl * hh * ww + r0 * ww + c0;
                            let pr = r(r(adj as f64 * x[i] as f64) as f64 * acc as f64);
                            want[i] = r(dy[i] as f64 - pr as f64);
                        }
                    }
                }
            }
            let t = tensor(dt, &lens);
            let enc = |v: &[f32]| -> *mut std::ffi::c_void {
                if half { dev(&v.iter().map(|&x| num::half(x)).collect::<Vec<u16>>()) } else { dev(v) }
            };
            let (xp, yp, dyp, ws) = (enc(&x), enc(&y), enc(&dy), enc(&vec![1.0f32; n]));
            let dxp = zeros::<f32>(n);
            ok(unsafe { miopenLRNBackward(hd, d, al, t, yp, t, dyp, t, xp, be, t, dxp, ws) });
            let got: Vec<f32> =
                if half { host::<u16>(dxp, n).into_iter().map(num::from_f16).collect() } else { host::<f32>(dxp, n) };
            same(&got, &want);
            for p in [xp, yp, dyp, ws] {
                free(p);
            }
        }
        ok(unsafe { miopenDestroyLRNDescriptor(d) });
    }
}

/// Within-channel LRN's backward against the derivative of its forward, `y = x (K + alpha / n^2 sum(x^2))^-beta`
/// over each element's n by n window: `dx_i = dy_i s_i^-beta - 2 alpha beta / n^2 x_i sum_j dy_j x_j s_j^(-beta-1)`
/// over the elements j whose window holds i, in f64, the edges included (MIOpen's backward cuts the window's area at
/// H + pre and W + pre, which no window passes, so its factor is the forward's n^2 everywhere).
#[test]
fn lrn_within_backward_is_the_gradient() {
    use miopenLRNMode_t::*;
    let Some(hd) = handle() else { return };
    let (one, zero) = (1.0f32, 0.0f32);
    let (al, be) = ab(&one, &zero);
    let (alpha, beta, k) = (0.7f64, 0.75f64, 1.3f64);
    for nn in [3u32, 4] {
        let lens = [1usize, 2, 5, 6];
        let [bn, c, hh, ww] = lens;
        let n: usize = lens.iter().product();
        let x: Vec<f32> = data(n, 91);
        let dy: Vec<f32> = data(n, 92);
        let mut d = null_mut();
        ok(unsafe { miopenCreateLRNDescriptor(&mut d) });
        ok(unsafe { miopenSetLRNDescriptor(d, miopenLRNWithinChannel, nn, alpha, beta, k) });
        let t = f32_tensor(&lens);
        let (xp, yp, ws, dyp, dxp) = (dev(&x), zeros::<f32>(n), zeros::<f32>(n), dev(&dy), zeros::<f32>(n));
        ok(unsafe { miopenLRNForward(hd, d, al, t, xp, be, t, yp, true, ws) });
        ok(unsafe { miopenLRNBackward(hd, d, al, t, yp, t, dyp, t, xp, be, t, dxp, ws) });
        let got = host::<f32>(dxp, n);
        let nn = nn as usize;
        let pre = (nn - 1) / 2;
        // The window of element (r, c): rows r - pre .. r - pre + n, columns likewise.
        let window = |r: usize, cc: usize| {
            let (r0, c0) = (r as i64 - pre as i64, cc as i64 - pre as i64);
            (r0..r0 + nn as i64).flat_map(move |a| (c0..c0 + nn as i64).map(move |b| (a, b)))
        };
        let inside = |a: i64, b: i64| a >= 0 && a < hh as i64 && b >= 0 && b < ww as i64;
        for pl in 0..bn * c {
            let at = |a: i64, b: i64| pl * hh * ww + a as usize * ww + b as usize;
            let s: Vec<f64> = (0..hh * ww)
                .map(|e| {
                    let sum: f64 = window(e / ww, e % ww)
                        .filter(|&(a, b)| inside(a, b))
                        .map(|(a, b)| (x[at(a, b)] as f64).powi(2))
                        .sum();
                    k + alpha / (nn * nn) as f64 * sum
                })
                .collect();
            for e in 0..hh * ww {
                let i = pl * hh * ww + e;
                let mut sum = 0.0;
                for (j, sj) in s.iter().enumerate() {
                    let holds = window(j / ww, j % ww).any(|(a, b)| a as usize == e / ww && b as usize == e % ww);
                    if holds {
                        let jj = pl * hh * ww + j;
                        sum += dy[jj] as f64 * x[jj] as f64 * sj.powf(-beta - 1.0);
                    }
                }
                let want = dy[i] as f64 * s[e].powf(-beta) - 2.0 * alpha * beta / (nn * nn) as f64 * x[i] as f64 * sum;
                let err = (got[i] as f64 - want).abs();
                assert!(err <= 1e-5 * want.abs().max(1.0), "n {nn}, element {i}: got {}, want {want}", got[i]);
            }
        }
        for p in [xp, yp, ws, dyp] {
            free(p);
        }
        ok(unsafe { miopenDestroyLRNDescriptor(d) });
    }
}

/// The data types of a reduction: float, half, double, int8, int32.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Ty {
    F,
    H,
    D,
    I8,
    I32,
}

impl Ty {
    fn int(self) -> bool {
        matches!(self, Ty::I8 | Ty::I32)
    }
    /// An exact result of arithmetic on values of this type, as the type keeps it: rounded, or wrapped.
    fn arith(self, v: f64) -> f64 {
        match self {
            Ty::F => v as f32 as f64,
            Ty::H => h64(v) as f64,
            Ty::D => v,
            Ty::I8 => (v as i64) as i8 as f64,
            Ty::I32 => (v as i64) as i32 as f64,
        }
    }
    fn mul(self, a: f64, b: f64) -> f64 {
        if self.int() { self.arith((a as i64).wrapping_mul(b as i64) as f64) } else { self.arith(a * b) }
    }
    fn fma(self, a: f64, b: f64, c: f64) -> f64 {
        match self {
            Ty::F => (a as f32).mul_add(b as f32, c as f32) as f64,
            Ty::H => h64(a.mul_add(b, c)) as f64,
            Ty::D => a.mul_add(b, c),
            _ => self.arith(self.mul(a, b) + c),
        }
    }
    /// `v` of type `from` converted to this type as gfx950 converts: rounded to nearest, or toward zero saturating
    /// (half through int16, the rest through int32, NaN 0) and wrapped.
    fn conv(self, from: Ty, v: f64) -> f64 {
        match (self, from) {
            (Ty::I8, Ty::H) => (v as i16) as i8 as f64,
            (Ty::I8, _) => (v as i32) as i8 as f64,
            (Ty::I32, _) => (v as i32) as f64,
            _ => self.arith(v),
        }
    }
    fn max(self) -> f64 {
        match self {
            Ty::F => f32::MAX as f64,
            Ty::H => 65504.0,
            Ty::D => f64::MAX,
            Ty::I8 => 127.0,
            Ty::I32 => i32::MAX as f64,
        }
    }
    fn lowest(self) -> f64 {
        match self {
            Ty::I8 => -128.0,
            Ty::I32 => i32::MIN as f64,
            _ => -self.max(),
        }
    }
    fn miopen(self) -> miopenDataType_t::Type {
        match self {
            Ty::F => miopenDataType_t::miopenFloat,
            Ty::H => miopenDataType_t::miopenHalf,
            Ty::D => miopenDataType_t::miopenDouble,
            Ty::I8 => miopenDataType_t::miopenInt8,
            Ty::I32 => miopenDataType_t::miopenInt32,
        }
    }
    fn upload(self, v: &[f64]) -> *mut std::ffi::c_void {
        match self {
            Ty::F => dev(&v.iter().map(|&x| x as f32).collect::<Vec<_>>()),
            Ty::H => dev(&v.iter().map(|&x| num::half(x as f32)).collect::<Vec<_>>()),
            Ty::D => dev(v),
            Ty::I8 => dev(&v.iter().map(|&x| x as i8).collect::<Vec<_>>()),
            Ty::I32 => dev(&v.iter().map(|&x| x as i32).collect::<Vec<_>>()),
        }
    }
    fn download(self, p: *mut std::ffi::c_void, n: usize) -> Vec<f64> {
        match self {
            Ty::F => host::<f32>(p, n).into_iter().map(f64::from).collect(),
            Ty::H => host::<u16>(p, n).into_iter().map(|b| num::from_f16(b) as f64).collect(),
            Ty::D => host::<f64>(p, n),
            Ty::I8 => host::<i8>(p, n).into_iter().map(f64::from).collect(),
            Ty::I32 => host::<i32>(p, n).into_iter().map(f64::from).collect(),
        }
    }
}

/// A reduction as MIOpen 7.2.4's composable-kernel reduction computes it.
#[derive(Clone, Copy)]
struct RedCfg {
    op: u32,
    nan: bool,
    idx: bool,
    src: Ty,
    comp: Ty,
    dst: Ty,
}

impl RedCfg {
    fn zero(&self) -> f64 {
        use miopenReduceTensorOp_t::*;
        match self.op {
            MIOPEN_REDUCE_TENSOR_MUL => 1.0,
            MIOPEN_REDUCE_TENSOR_MIN => self.comp.max(),
            MIOPEN_REDUCE_TENSOR_MAX => self.comp.lowest(),
            _ => 0.0,
        }
    }
    fn binop(&self, acc: &mut f64, v: f64) {
        use miopenReduceTensorOp_t::*;
        if self.nan && v.is_nan() {
            *acc = v;
            return;
        }
        match self.op {
            MIOPEN_REDUCE_TENSOR_MUL => *acc = self.comp.mul(*acc, v),
            MIOPEN_REDUCE_TENSOR_MIN => {
                if v < *acc {
                    *acc = v
                }
            }
            MIOPEN_REDUCE_TENSOR_MAX | MIOPEN_REDUCE_TENSOR_AMAX => {
                if *acc < v {
                    *acc = v
                }
            }
            _ => *acc = self.comp.arith(*acc + v),
        }
    }
    fn binop_i(&self, acc: &mut f64, v: f64, ai: &mut i32, vi: i32) {
        let changed = if self.nan && v.is_nan() {
            true
        } else if self.op == miopenReduceTensorOp_t::MIOPEN_REDUCE_TENSOR_MIN {
            v < *acc
        } else {
            *acc < v
        };
        if changed {
            *acc = v;
            *ai = vi;
        }
    }
}

/// One call over the elements `raw` (in the compute type) with their indices: `first` applies the pre-operation;
/// `method` 1 to 3 (a thread, a wavefront of 64, a block of 256 per output), or a block over
/// `[start, start + 256 * blocks)` for a multiblock partial.
fn red_call(c: &RedCfg, raw: &[f64], ids: &[i32], first: bool, method: u32, start: usize, blocks: usize) -> (f64, i32) {
    use miopenReduceTensorOp_t::*;
    let pad = c.comp.conv(c.src, c.src.conv(c.comp, c.zero()));
    let pre = |v: f64| {
        if !first {
            return v;
        }
        match c.op {
            MIOPEN_REDUCE_TENSOR_NORM1 | MIOPEN_REDUCE_TENSOR_AMAX => c.comp.arith(v.abs()),
            MIOPEN_REDUCE_TENSOR_NORM2 => c.comp.mul(v, v),
            _ => v,
        }
    };
    let rawk = |k: usize| if k < raw.len() { raw[k] } else { pad };
    let val = |k: usize| pre(rawk(k));
    let idk = |k: usize| {
        if ids.is_empty() {
            k as i32
        } else if k < ids.len() {
            ids[k]
        } else {
            0
        }
    };
    // The thread-wise kernel's squares fuse into its sum; NaN propagation selects a NaN square instead.
    let fused = first && c.op == MIOPEN_REDUCE_TENSOR_NORM2 && !c.idx;
    let square = |acc: f64, e: f64, x: f64| if c.nan && x.is_nan() { x } else { c.comp.fma(e, e, acc) };
    let fold = |acc: &mut f64, ai: &mut i32, k: usize| {
        if c.idx {
            c.binop_i(acc, val(k), ai, idk(k));
        } else if fused {
            *acc = square(*acc, rawk(k), val(k));
        } else {
            c.binop(acc, val(k));
        }
    };
    let (mut acc, mut ai) = (c.zero(), 0);
    let len = raw.len();
    match method {
        1 => {
            for k in 0..len.div_ceil(8) * 8 {
                fold(&mut acc, &mut ai, k);
            }
        }
        2 => {
            let mut base = 0;
            while base < len {
                let mut l: Vec<(f64, i32)> = (0..64)
                    .map(|lane| {
                        let (mut a, mut i) = (c.zero(), 0);
                        let k = base + lane * 2;
                        if fused {
                            // The first square fused into its sum with the rounded second.
                            return (square(val(k + 1), rawk(k), val(k + 1)), 0);
                        }
                        fold(&mut a, &mut i, k);
                        fold(&mut a, &mut i, k + 1);
                        (a, i)
                    })
                    .collect();
                tree_combine(c, &mut l, 64);
                if c.idx {
                    c.binop_i(&mut acc, l[0].0, &mut ai, l[0].1);
                } else {
                    c.binop(&mut acc, l[0].0);
                }
                base += 128;
            }
        }
        _ => {
            let blocks = if method == 3 { len.div_ceil(256) } else { blocks };
            let mut rb = 0;
            while rb < blocks {
                let base = start + rb * 256;
                let nb = if rb + 2 < blocks { 2 } else { blocks - rb };
                let chunk: Vec<(f64, i32)> = (0..512).map(|j| (val(base + j), idk(base + j))).collect();
                if !c.idx {
                    let mut col: Vec<(f64, i32)> = (0..256)
                        .map(|t| {
                            let mut a = c.zero();
                            for q in 0..nb {
                                c.binop(&mut a, chunk[q * 256 + t].0);
                            }
                            (a, 0)
                        })
                        .collect();
                    tree_combine(c, &mut col, 256);
                    c.binop(&mut acc, col[0].0);
                } else {
                    let (mut l, mut li) = (c.zero(), 0);
                    for q in 0..nb {
                        let mut row = chunk[q * 256..q * 256 + 256].to_vec();
                        tree_combine(c, &mut row, 256);
                        c.binop_i(&mut l, row[0].0, &mut li, row[0].1);
                    }
                    c.binop_i(&mut acc, l, &mut ai, li);
                }
                rb += 2;
            }
        }
    }
    (acc, ai)
}

/// The trees of the wavefront and block reductions: halving without indices, pairs of neighbours with them.
fn tree_combine(c: &RedCfg, v: &mut [(f64, i32)], n: usize) {
    if !c.idx {
        let mut s = n / 2;
        while s > 0 {
            for l in 0..s {
                let mut a = v[l].0;
                c.binop(&mut a, v[l + s].0);
                v[l].0 = a;
            }
            s /= 2;
        }
    } else {
        let mut s = 1;
        while s < n {
            for l in (0..n).step_by(2 * s) {
                let (mut a, mut i) = v[l];
                c.binop_i(&mut a, v[l + s].0, &mut i, v[l + s].1);
                v[l] = (a, i);
            }
            s *= 2;
        }
    }
}

/// MIOpen's result for one output: `raw` its elements in A's type, `prior` C's value.
fn red_ref(c: &RedCfg, raw: &[f64], inv: usize, alpha: f32, beta: f32, prior: f64) -> (f64, i32) {
    use miopenReduceTensorOp_t::*;
    let len = raw.len();
    let conv: Vec<f64> = raw.iter().map(|&v| c.comp.conv(c.src, v)).collect();
    // Both with one output (reducetensor.cpp:84-94) and with more (:108-120) beyond 4 blocks of 256.
    let (mut acc, ai) = if len > 1024 {
        let g = if inv == 1 { len.div_ceil(256) } else { len.div_ceil(1024).min(32) };
        let rspb = len.div_ceil(g).div_ceil(512) * 512;
        let parts: Vec<(f64, i32)> = (0..g)
            .map(|p| {
                let (a, i) = red_call(c, &conv, &[], true, 4, p * rspb, rspb / 256);
                (c.comp.conv(c.src, c.src.conv(c.comp, a)), i)
            })
            .collect();
        let (vals, ids): (Vec<f64>, Vec<i32>) = parts.into_iter().unzip();
        let m2 = if g <= 16 {
            1
        } else if g <= 256 {
            2
        } else {
            3
        };
        red_call(c, &vals, &ids, false, m2, 0, 0)
    } else {
        let m = if inv == 1 {
            3
        } else if len <= 64 {
            1
        } else if len <= 256 {
            2
        } else {
            3
        };
        red_call(c, &conv, &[], true, m, 0, 0)
    };
    if c.op == MIOPEN_REDUCE_TENSOR_AVG {
        acc = c.comp.mul(acc, c.comp.conv(Ty::F, (1.0f32 / len as f32) as f64));
    }
    if c.op == MIOPEN_REDUCE_TENSOR_NORM2 {
        acc = match c.comp {
            Ty::H => h((acc as f32).sqrt()) as f64,
            Ty::I8 | Ty::I32 => c.comp.conv(Ty::F, (acc as f32).sqrt() as f64),
            _ => (acc as f32).sqrt() as f64,
        };
    }
    let a = c.src.conv(Ty::F, alpha as f64);
    if a != 1.0 {
        acc = c.comp.mul(acc, c.comp.conv(c.src, a));
    }
    let mut d = c.dst.conv(c.comp, acc);
    let b = c.dst.conv(Ty::F, beta as f64);
    if b != 0.0 {
        d = c.dst.fma(prior, b, d);
    }
    (d, ai)
}

#[test]
fn reduction_as_miopen() {
    use miopenReduceTensorOp_t::*;
    let Some(hd) = handle() else { return };
    let shapes: [(&[usize], &[usize]); 10] = [
        (&[5, 37], &[5, 1]),
        (&[3, 200], &[3, 1]),
        (&[2, 700], &[2, 1]),
        (&[1, 50], &[1, 1]),
        (&[4, 3, 50], &[1, 3, 1]),
        (&[3, 5000], &[3, 1]),
        (&[1, 3000], &[1, 1]),
        (&[6000], &[1]),
        (&[2, 40000], &[2, 1]),
        (&[70000], &[1]),
    ];
    let ops = [
        MIOPEN_REDUCE_TENSOR_ADD,
        MIOPEN_REDUCE_TENSOR_MUL,
        MIOPEN_REDUCE_TENSOR_MIN,
        MIOPEN_REDUCE_TENSOR_MAX,
        MIOPEN_REDUCE_TENSOR_AMAX,
        MIOPEN_REDUCE_TENSOR_AVG,
        MIOPEN_REDUCE_TENSOR_NORM1,
        MIOPEN_REDUCE_TENSOR_NORM2,
    ];
    let types = [
        (Ty::F, Ty::F, Ty::F),
        (Ty::H, Ty::F, Ty::H),
        (Ty::H, Ty::H, Ty::H),
        (Ty::D, Ty::D, Ty::D),
        (Ty::F, Ty::H, Ty::D),
        (Ty::I8, Ty::I8, Ty::I8),
        (Ty::I8, Ty::I32, Ty::I32),
        (Ty::I32, Ty::I32, Ty::I32),
        (Ty::I8, Ty::F, Ty::F),
        (Ty::I32, Ty::F, Ty::I8),
        (Ty::H, Ty::I32, Ty::H),
    ];
    for (si, &(lens, outs)) in shapes.iter().enumerate() {
        let n: usize = lens.iter().product();
        let nout: usize = outs.iter().product();
        let base: Vec<f64> = data(n, 90 + si as u32)
            .iter()
            .map(|&v| (v * 1.5 + 0.05) as f64)
            .map(|v| if v.abs() < 0.01 { 0.5 } else { v })
            .collect();
        let red: Vec<usize> = (0..lens.len()).filter(|&i| outs[i] == 1).collect();
        let inv: Vec<usize> = (0..lens.len()).filter(|&i| outs[i] != 1).collect();
        // The elements of each output in the merged to-reduce order.
        let pos = |o: usize, k: usize| {
            let (mut idx, mut o, mut k) = (vec![0; lens.len()], o, k);
            for &d in inv.iter().rev() {
                idx[d] = o % lens[d];
                o /= lens[d];
            }
            for &d in red.iter().rev() {
                idx[d] = k % lens[d];
                k /= lens[d];
            }
            idx.iter().zip(lens).fold(0, |a, (&i, &l)| a * l + i)
        };
        let len = n / nout;
        for &(src, comp, dst) in &types {
            for (oi, &op) in ops.iter().enumerate() {
                if (src, comp, dst) != (Ty::F, Ty::F, Ty::F) && oi % 2 == 1 && op != MIOPEN_REDUCE_TENSOR_NORM2 {
                    continue;
                }
                let x: Vec<f64> = base
                    .iter()
                    .map(|&v| match (op == MIOPEN_REDUCE_TENSOR_MUL, src.int()) {
                        (true, true) => [1.0, -1.0, 2.0, -3.0][(v.abs() * 97.0) as usize % 4],
                        (true, false) => 1.0 + v / 64.0,
                        (false, true) => (v * 60.0).round(),
                        (false, false) => v,
                    })
                    .map(|v| src.conv(Ty::D, v))
                    .collect();
                let idx = matches!(op, MIOPEN_REDUCE_TENSOR_MIN | MIOPEN_REDUCE_TENSOR_MAX | MIOPEN_REDUCE_TENSOR_AMAX);
                let cfg = RedCfg { op, nan: false, idx, src, comp, dst };
                let (alpha, beta) = match (oi, src.int() || dst.int()) {
                    (0, false) => (0.75f32, 0.5f32),
                    (0, true) => (2.0, 3.0),
                    _ => (1.0, 0.0),
                };
                let prior: Vec<f64> = (0..nout).map(|i| dst.conv(Ty::D, i as f64 * 2.25 - 3.0)).collect();
                let mut d = null_mut();
                ok(unsafe { miopenCreateReduceTensorDescriptor(&mut d) });
                ok(unsafe { miopenSetReduceTensorDescriptor(d, op, comp.miopen(), 0, u32::from(idx), 0) });
                let (ta, tc) = (tensor(src.miopen(), lens), tensor(dst.miopen(), outs));
                let (mut isz, mut wsz) = (0, 0);
                ok(unsafe { miopenGetReductionIndicesSize(hd, d, ta, tc, &mut isz) });
                ok(unsafe { miopenGetReductionWorkspaceSize(hd, d, ta, tc, &mut wsz) });
                assert_eq!(isz, if idx { nout * 4 } else { 0 });
                let (xp, cp, ip, wp) =
                    (src.upload(&x), dst.upload(&prior), zeros::<i32>(nout.max(1)), zeros::<u8>(wsz));
                let (al64, be64) = (alpha as f64, beta as f64);
                let (al, be) = if src == Ty::D {
                    ((&al64 as *const f64).cast(), (&be64 as *const f64).cast())
                } else {
                    ab(&alpha, &beta)
                };
                ok(unsafe { miopenReduceTensor(hd, d, ip, isz, wp, wsz, al, ta, xp, be, tc, cp) });
                let got = dst.download(cp, nout);
                let got_i = host::<i32>(ip, nout.max(1));
                for o in 0..nout {
                    let raw: Vec<f64> = (0..len).map(|k| x[pos(o, k)]).collect();
                    let (w, wi) = red_ref(&cfg, &raw, nout, alpha, beta, prior[o]);
                    assert!(
                        got[o].to_bits() == w.to_bits() || (got[o].is_nan() && w.is_nan()),
                        "{lens:?} op {op} {src:?}/{comp:?}/{dst:?} output {o}: got {:e}, want {w:e}",
                        got[o]
                    );
                    if idx {
                        assert_eq!(got_i[o], wi, "{lens:?} op {op} {src:?}/{comp:?}/{dst:?} index {o}");
                    }
                }
                free(xp);
                free(wp);
                ok(unsafe { miopenDestroyReduceTensorDescriptor(d) });
            }
        }
    }
}

/// A multiblock reduction (2 rows of 5000: 5 blocks a row, their partials in the workspace) given a workspace of
/// exactly its size 20 bytes past a 64-byte boundary, as the RNN's bias reduction gets one past an unaligned main
/// workspace: the result is the aligned workspace's bit for bit, and no byte around the workspace changes.
#[test]
fn reduction_unaligned_workspace() {
    use miopenReduceTensorOp_t::*;
    let Some(hd) = handle() else { return };
    let (lens, outs) = ([2usize, 5000], [2usize, 1]);
    let x: Vec<f32> = data(10000, 9);
    let (one, zero) = (1.0f32, 0.0f32);
    let (al, be) = ab(&one, &zero);
    let mut d = null_mut();
    ok(unsafe { miopenCreateReduceTensorDescriptor(&mut d) });
    ok(unsafe { miopenSetReduceTensorDescriptor(d, MIOPEN_REDUCE_TENSOR_ADD, miopenDataType_t::miopenFloat, 0, 0, 0) });
    let (ta, tc) = (f32_tensor(&lens), f32_tensor(&outs));
    let mut wsz = 0;
    ok(unsafe { miopenGetReductionWorkspaceSize(hd, d, ta, tc, &mut wsz) });
    assert_eq!(wsz, 2 * 5 * 4 + 4096);
    let xp = dev(&x);
    let run = |wp: *mut std::ffi::c_void| {
        let cp = zeros::<f32>(2);
        ok(unsafe { miopenReduceTensor(hd, d, null_mut(), 0, wp, wsz, al, ta, xp, be, tc, cp) });
        host::<f32>(cp, 2)
    };
    let aligned = zeros::<u8>(wsz);
    let want = run(aligned);
    let (lead, guard) = (20, 256);
    let fill = vec![0xa5u8; lead + wsz + guard];
    let buf = dev(&fill);
    // SAFETY: inside the buffer of `lead + wsz + guard` bytes.
    let got = run(unsafe { buf.cast::<u8>().add(lead) }.cast());
    same(&got, &want);
    let after = host::<u8>(buf, fill.len());
    assert!(after[..lead].iter().all(|&b| b == 0xa5), "bytes before the workspace changed");
    let past: Vec<usize> = (lead + wsz..fill.len()).filter(|&i| after[i] != 0xa5).collect();
    assert!(past.is_empty(), "bytes past the workspace changed: {} of them from {:?}", past.len(), past.first());
    free(xp);
    free(aligned);
    ok(unsafe { miopenDestroyReduceTensorDescriptor(d) });
}

#[test]
fn reduction_nan_and_refusals() {
    use miopenReduceTensorOp_t::*;
    let Some(hd) = handle() else { return };
    let (lens, outs) = ([3usize, 200], [3usize, 1]);
    let mut x: Vec<f64> = data(600, 7).iter().map(|&v| v as f64).collect();
    x[37] = f64::NAN;
    x[250] = f64::NAN;
    x[251] = f64::NAN;
    let (one, zero) = (1.0f32, 0.0f32);
    let (al, be) = ab(&one, &zero);
    for nan in [false, true] {
        let cfg = RedCfg { op: MIOPEN_REDUCE_TENSOR_MAX, nan, idx: true, src: Ty::F, comp: Ty::F, dst: Ty::F };
        let mut d = null_mut();
        ok(unsafe { miopenCreateReduceTensorDescriptor(&mut d) });
        ok(unsafe { miopenSetReduceTensorDescriptor(d, cfg.op, miopenDataType_t::miopenFloat, u32::from(nan), 1, 0) });
        let (ta, tc) = (tensor(miopenDataType_t::miopenFloat, &lens), tensor(miopenDataType_t::miopenFloat, &outs));
        let mut wsz = 0;
        ok(unsafe { miopenGetReductionWorkspaceSize(hd, d, ta, tc, &mut wsz) });
        assert_eq!(wsz, 64 + 4 + 64 + 4096);
        let (xp, cp, ip, wp) = (Ty::F.upload(&x), zeros::<f32>(3), zeros::<i32>(3), zeros::<u8>(wsz));
        let st = unsafe { miopenReduceTensor(hd, d, ip, 12, wp, wsz - 1, al, ta, xp, be, tc, cp) };
        assert_eq!(st, miopenStatusUnknownError);
        ok(unsafe { miopenReduceTensor(hd, d, ip, 12, wp, wsz, al, ta, xp, be, tc, cp) });
        let (got, got_i) = (Ty::F.download(cp, 3), host::<i32>(ip, 3));
        for o in 0..3 {
            let (w, wi) = red_ref(&cfg, &x[o * 200..o * 200 + 200], 3, 1.0, 0.0, 0.0);
            assert!(got[o].to_bits() == w.to_bits() || (got[o].is_nan() && w.is_nan()), "{o}: {} {w}", got[o]);
            assert_eq!(got_i[o], wi);
        }
        // bfloat16 names no kernel type: MIOpen's kernels do not build.
        let tb = tensor(miopenDataType_t::miopenBFloat16, &lens);
        let tcb = tensor(miopenDataType_t::miopenBFloat16, &outs);
        let st = unsafe { miopenReduceTensor(hd, d, ip, 12, wp, wsz, al, tb, xp, be, tcb, cp) };
        assert_eq!(st, miopenStatusUnknownError);
        free(xp);
        free(wp);
        // Flattened indices of another type than int32.
        let st = unsafe { miopenSetReduceTensorDescriptor(d, cfg.op, miopenDataType_t::miopenFloat, 0, 1, 1) };
        assert_eq!(st, miopenStatusUnknownError);
        ok(unsafe { miopenDestroyReduceTensorDescriptor(d) });
    }
}

/// Every operation with and without NaN propagation on data holding NaNs, by each method: a thread (40), a wavefront
/// (200), a block (700) and blocks (5000) per output, in float, half and double.
#[test]
fn reduction_nan_propagation() {
    use miopenReduceTensorOp_t::*;
    let Some(hd) = handle() else { return };
    let (one, zero) = (1.0f32, 0.0f32);
    for (si, len) in [40usize, 200, 700, 5000].into_iter().enumerate() {
        let nout = 3;
        let mut base: Vec<f64> = data(nout * len, 70 + si as u32)
            .iter()
            .map(|&v| if v.abs() < 0.01 { 0.5 } else { (v * 1.5) as f64 })
            .collect();
        // A NaN at a lane's first and at its second element, two in one lane; the last output has none.
        for k in [3, 6, 7, len + 1, len + len / 2, len + len / 2 + 1] {
            base[k] = f64::NAN;
        }
        for ty in [Ty::F, Ty::H, Ty::D] {
            for op in MIOPEN_REDUCE_TENSOR_ADD..=MIOPEN_REDUCE_TENSOR_NORM2 {
                for nan in [false, true] {
                    let x: Vec<f64> = base
                        .iter()
                        .map(|&v| if op == MIOPEN_REDUCE_TENSOR_MUL { 1.0 + v / 64.0 } else { v })
                        .map(|v| ty.conv(Ty::D, v))
                        .collect();
                    let idx =
                        matches!(op, MIOPEN_REDUCE_TENSOR_MIN | MIOPEN_REDUCE_TENSOR_MAX | MIOPEN_REDUCE_TENSOR_AMAX);
                    let cfg = RedCfg { op, nan, idx, src: ty, comp: ty, dst: ty };
                    let mut d = null_mut();
                    ok(unsafe { miopenCreateReduceTensorDescriptor(&mut d) });
                    ok(unsafe {
                        miopenSetReduceTensorDescriptor(d, op, ty.miopen(), u32::from(nan), u32::from(idx), 0)
                    });
                    let (ta, tc) = (tensor(ty.miopen(), &[nout, len]), tensor(ty.miopen(), &[nout, 1]));
                    let (mut isz, mut wsz) = (0, 0);
                    ok(unsafe { miopenGetReductionIndicesSize(hd, d, ta, tc, &mut isz) });
                    ok(unsafe { miopenGetReductionWorkspaceSize(hd, d, ta, tc, &mut wsz) });
                    let (xp, cp, ip, wp) = (ty.upload(&x), zeros::<f64>(nout), zeros::<i32>(nout), zeros::<u8>(wsz));
                    let (o64, z64) = (1.0f64, 0.0f64);
                    let (al, be) = if ty == Ty::D {
                        ((&o64 as *const f64).cast(), (&z64 as *const f64).cast())
                    } else {
                        ab(&one, &zero)
                    };
                    ok(unsafe { miopenReduceTensor(hd, d, ip, isz, wp, wsz, al, ta, xp, be, tc, cp) });
                    let (got, got_i) = (ty.download(cp, nout), host::<i32>(ip, nout));
                    for o in 0..nout {
                        let (w, wi) = red_ref(&cfg, &x[o * len..(o + 1) * len], nout, 1.0, 0.0, 0.0);
                        assert!(
                            got[o].to_bits() == w.to_bits() || (got[o].is_nan() && w.is_nan()),
                            "len {len} op {op} {ty:?} nan {nan} output {o}: got {:e}, want {w:e}",
                            got[o]
                        );
                        if idx {
                            assert_eq!(got_i[o], wi, "len {len} op {op} {ty:?} nan {nan} index {o}");
                        }
                    }
                    free(xp);
                    free(wp);
                    ok(unsafe { miopenDestroyReduceTensorDescriptor(d) });
                }
            }
        }
    }
}
