//! Helpers of the convolution solver tests (`dnn_conv_solvers.rs`, `dnn_conv_ck.rs`): descriptors, the data types
//! with their rounding, the problem's figures in 3 spatial dimensions, NHWC strides and the solutions MIOpen lists.
//! Included with `#[path = "common/conv_solve.rs"]` beside `conv_ref.rs`, `cuda.rs`, `dnn.rs` and `num.rs`.
#![allow(dead_code)]

use super::conv_ref::*;
use super::dnn::*;
use super::num;
use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_dnn::*;

pub fn conv_desc(s: &Shape) -> miopenConvolutionDescriptor_t {
    let mut c = null_mut();
    ok(unsafe { miopenCreateConvolutionDescriptor(&mut c) });
    let i = |v: &[usize]| v.iter().map(|&x| x as i32).collect::<Vec<_>>();
    let (p, st, d) = (i(&s.pad), i(&s.stride), i(&s.dil));
    ok(unsafe { miopenInitConvolutionNdDescriptor(c, p.len() as i32, p.as_ptr(), st.as_ptr(), d.as_ptr(), 0) });
    ok(unsafe { miopenSetConvolutionGroupCount(c, s.g as i32) });
    c
}

#[allow(clippy::too_many_arguments)]
pub fn shape(n: usize, c: usize, k: usize, g: usize, hw: &[usize], r: &[usize], p: usize, s: usize, d: usize) -> Shape {
    let sd = hw.len();
    Shape {
        n,
        c,
        k,
        g,
        input: hw.to_vec(),
        kernel: r.to_vec(),
        pad: vec![p; sd],
        stride: vec![s; sd],
        dil: vec![d; sd],
    }
}

/// f32 to f16 bits, to nearest even (subnormals included).
pub fn f16_rne(x: f32) -> u16 {
    let b = x.to_bits();
    let s = ((b >> 16) & 0x8000) as u16;
    let a = x.abs();
    if x.is_nan() {
        return s | 0x7e00;
    }
    if a >= 65520.0 {
        return s | 0x7c00;
    }
    if a < 2f32.powi(-14) {
        return s | (a * 2f32.powi(24)).round_ties_even() as u16;
    }
    let mut e = ((b >> 23) & 0xff) as i32 - 127 + 15;
    let (mut m, rem) = ((b & 0x7fffff) >> 13, b & 0x1fff);
    if rem > 0x1000 || (rem == 0x1000 && m & 1 == 1) {
        m += 1;
        if m == 0x400 {
            m = 0;
            e += 1;
        }
    }
    s | (e as u16) << 10 | m as u16
}

/// A data type of the tests: float, half, bfloat16 or int8 (whole values in range), its rounding of a float and its
/// bytes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum T {
    F32,
    F16,
    BF16,
    I8,
}

impl T {
    pub fn round(self, v: f32) -> f32 {
        match self {
            T::F32 => v,
            T::F16 => num::from_f16(f16_rne(v)),
            T::BF16 => num::from_bf16(num::bf16(v)),
            T::I8 => v,
        }
    }
    pub fn miopen(self) -> miopenDataType_t::Type {
        match self {
            T::F32 => miopenDataType_t::miopenFloat,
            T::F16 => miopenDataType_t::miopenHalf,
            T::BF16 => miopenDataType_t::miopenBFloat16,
            T::I8 => miopenDataType_t::miopenInt8,
        }
    }
    pub fn upload(self, v: &[f32]) -> *mut c_void {
        match self {
            T::F32 => dev(v),
            T::F16 => dev(&v.iter().map(|&x| f16_rne(x)).collect::<Vec<u16>>()),
            T::BF16 => dev(&v.iter().map(|&x| num::bf16(x)).collect::<Vec<u16>>()),
            T::I8 => dev(&v.iter().map(|&x| x as i8).collect::<Vec<i8>>()),
        }
    }
    pub fn download(self, p: *mut c_void, n: usize) -> Vec<f32> {
        match self {
            T::F32 => peek::<f32>(p, n),
            T::F16 => peek::<u16>(p, n).into_iter().map(num::from_f16).collect(),
            T::BF16 => peek::<u16>(p, n).into_iter().map(num::from_bf16).collect(),
            T::I8 => peek::<i8>(p, n).into_iter().map(f32::from).collect(),
        }
    }
}

/// The problem's figures right-aligned in 3 spatial dimensions.
pub struct G {
    pub n: usize,
    pub c: usize,
    pub k: usize,
    pub g: usize,
    pub i: [usize; 3],
    pub o: [usize; 3],
    pub f: [usize; 3],
    pub pad: [usize; 3],
    pub st: [usize; 3],
    pub dil: [usize; 3],
}

impl G {
    pub fn of(s: &Shape) -> G {
        let a = |v: &[usize], fill: usize| {
            let mut out = [fill; 3];
            out[3 - v.len()..].copy_from_slice(v);
            out
        };
        G {
            n: s.n,
            c: s.c,
            k: s.k,
            g: s.g,
            i: a(&s.input, 1),
            o: a(&s.out(), 1),
            f: a(&s.kernel, 1),
            pad: a(&s.pad, 0),
            st: a(&s.stride, 1),
            dil: a(&s.dil, 1),
        }
    }
    pub fn isp(&self) -> usize {
        self.i.iter().product()
    }
    pub fn osp(&self) -> usize {
        self.o.iter().product()
    }
    pub fn fsp(&self) -> usize {
        self.f.iter().product()
    }
    pub fn split(v: usize, l: [usize; 3]) -> [usize; 3] {
        [v / (l[1] * l[2]), (v / l[2]) % l[1], v % l[2]]
    }
    /// `im2col_at`: x at row (c, r) and output pixel `pix` of image n, 0 in the padding.
    pub fn im2col(&self, x: &[f32], n: usize, c: usize, r: usize, pix: usize) -> f32 {
        let (f, o) = (G::split(r, self.f), G::split(pix, self.o));
        let mut off = n * self.c + c;
        for d in 0..3 {
            let at = (o[d] * self.st[d] + f[d] * self.dil[d]) as isize - self.pad[d] as isize;
            if at < 0 || at >= self.i[d] as isize {
                return 0.0;
            }
            off = off * self.i[d] + at as usize;
        }
        x[off]
    }
}

/// The strides of packed NHWC / NDHWC (channels innermost) for lengths in NCHW order.
pub fn nhwc_strides(l: &[usize]) -> Vec<usize> {
    let n = l.len();
    let mut st = vec![0; n];
    let mut acc = 1;
    for d in std::iter::once(1).chain((2..n).rev()).chain([0]) {
        st[d] = acc;
        acc *= l[d];
    }
    st
}

/// The solutions of a problem: id, time and workspace, as `GetSolution` returns them.
pub fn solutions(
    h: miopenHandle_t,
    s: &Shape,
    t: miopenDataType_t::Type,
    nhwc: bool,
    dir: usize,
) -> Vec<(u64, f32, usize)> {
    let mk = |l: &[usize]| if nhwc { strided(t, l, &nhwc_strides(l)) } else { tensor(t, l) };
    let (xd, wd, yd) = (mk(&s.xl()), mk(&s.wl()), mk(&s.yl()));
    let c = conv_desc(s);
    let mut v = vec![miopenConvSolution_t::default(); 64];
    let mut got = 0;
    let mut count = 0;
    ok(unsafe {
        match dir {
            0 => miopenConvolutionForwardGetSolutionCount(h, wd, xd, c, yd, &mut count),
            1 => miopenConvolutionBackwardDataGetSolutionCount(h, yd, wd, c, xd, &mut count),
            _ => miopenConvolutionBackwardWeightsGetSolutionCount(h, yd, xd, c, wd, &mut count),
        }
    });
    ok(unsafe {
        match dir {
            0 => miopenConvolutionForwardGetSolution(h, wd, xd, c, yd, 64, &mut got, v.as_mut_ptr()),
            1 => miopenConvolutionBackwardDataGetSolution(h, yd, wd, c, xd, 64, &mut got, v.as_mut_ptr()),
            _ => miopenConvolutionBackwardWeightsGetSolution(h, yd, xd, c, wd, 64, &mut got, v.as_mut_ptr()),
        }
    });
    assert_eq!(count, got);
    v[..got].iter().map(|s| (s.solution_id, s.time, s.workspace_size)).collect()
}

pub fn has(v: &[(u64, f32, usize)], id: u64) -> Option<usize> {
    v.iter().find(|s| s.0 == id).map(|s| s.2)
}
