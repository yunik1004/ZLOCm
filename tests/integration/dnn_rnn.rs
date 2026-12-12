//! zlocm-dnn (`rnn`): MIOpen's RNNs on cuDNN against a CPU reference: MIOpen's parameter layout and the queries on
//! it, layer parameter and bias copies, forward (training and inference) and backward (data and weights) of ReLU and
//! tanh RNNs, LSTMs and GRUs, one or two directions, several layers, with and without biases, linear and skip input,
//! over packed variable-length batches, padded IO and the sequence tensor API, in float and half. The reference runs
//! in f64 with MIOpen's gate order; gradients are central differences of a weighted sum of the outputs. Returns early,
//! passing, without a CUDA device or cuDNN.

#![allow(non_upper_case_globals, clippy::needless_range_loop, clippy::too_many_arguments)]

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dnn.rs"]
mod dnn;
#[path = "common/num.rs"]
mod num;

use dnn::*;
use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_dnn::*;

use miopenDataType_t::*;
use miopenRNNMode_t::*;

/// A network's settings.
#[derive(Clone, Copy, Debug)]
struct Cfg {
    mode: u32,
    hidden: usize,
    layers: usize,
    bi: bool,
    bias: bool,
    skip: bool,
    input: usize,
}

impl Cfg {
    fn dirs(&self) -> usize {
        if self.bi { 2 } else { 1 }
    }
    fn gates(&self) -> usize {
        match self.mode {
            miopenLSTM => 4,
            miopenGRU => 3,
            _ => 1,
        }
    }
    fn desc(&self, dtype: u32) -> miopenRNNDescriptor_t {
        let mut d = null_mut();
        ok(unsafe { miopenCreateRNNDescriptor(&mut d) });
        ok(unsafe {
            miopenSetRNNDescriptor_V2(
                d,
                self.hidden as i32,
                self.layers as i32,
                null_mut(),
                self.skip as u32,
                self.bi as u32,
                self.mode,
                self.bias as u32,
                0,
                dtype,
            )
        });
        d
    }
}

/// Per-step descriptors [batch_t, vec].
fn step_descs(dtype: u32, batches: &[usize], vec: usize) -> Vec<miopenTensorDescriptor_t> {
    batches.iter().map(|&b| tensor(dtype, &[b, vec])).collect()
}

/// Where each matrix and bias is in the parameter buffer: (pseudo-layer, id) -> (offset, rows, cols).
struct Layout {
    mats: Vec<Vec<Option<(usize, usize, usize)>>>,
    biases: Vec<Vec<Option<usize>>>,
    total: usize,
}

fn layout(c: &Cfg, desc: miopenRNNDescriptor_t, x0: miopenTensorDescriptor_t, ts: usize) -> Layout {
    let pd = f32_tensor(&[1]);
    let n = c.gates();
    let first = |l: usize| if c.bi { l <= 1 } else { l < 1 };
    let mut mats = vec![];
    let mut biases = vec![];
    for l in 0..c.layers * c.dirs() {
        let mut m = vec![];
        let mut b = vec![];
        for id in 0..2 * n {
            if c.skip && first(l) && id < n {
                assert_eq!(unsafe { miopenGetRNNLayerParamOffset(desc, l as i32, x0, id as i32, pd, null_mut()) }, 3);
                m.push(None);
            } else {
                let mut off = 0;
                ok(unsafe { miopenGetRNNLayerParamOffset(desc, l as i32, x0, id as i32, pd, &mut off) });
                let (mut t, mut dims, mut st) = (0, [0i32; 2], [0i32; 2]);
                ok(unsafe { miopenGetTensorDescriptor(pd, &mut t, dims.as_mut_ptr(), st.as_mut_ptr()) });
                m.push(Some((off, dims[0] as usize, dims[1] as usize)));
            }
            if c.bias {
                let mut off = 0;
                ok(unsafe { miopenGetRNNLayerBiasOffset(desc, l as i32, x0, id as i32, pd, &mut off) });
                b.push(Some(off));
            } else {
                b.push(None);
            }
        }
        mats.push(m);
        biases.push(b);
    }
    let mut total = 0;
    ok(unsafe {
        miopenGetRNNParamsSize(dummy_handle(), desc, x0, &mut total, if ts == 2 { miopenHalf } else { miopenFloat })
    });
    Layout { mats, biases, total: total / ts }
}

/// A handle for queries that need one but do no GPU work: creating it needs only a context.
fn dummy_handle() -> miopenHandle_t {
    thread_local!(static H: std::cell::Cell<miopenHandle_t> = const { std::cell::Cell::new(null_mut()) });
    H.with(|h| {
        if h.get().is_null() {
            let mut n = null_mut();
            ok(unsafe { miopenCreate(&mut n) });
            h.set(n);
        }
        h.get()
    })
}

fn sigmoid(x: f64) -> f64 {
    1.0 / (1.0 + (-x).exp())
}

/// The reference: y (packed or padded like x), hy and cy, from x (packed: rows of each step's batch), w in MIOpen's
/// layout, hx and cx ([layers * dirs, batch0, hidden], zeros when empty).
fn reference(
    c: &Cfg,
    lay: &Layout,
    w: &[f64],
    batches: &[usize],
    x: &[f64],
    hx: &[f64],
    cx: &[f64],
) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let (h, n, d) = (c.hidden, c.gates(), c.dirs());
    let b0 = batches[0];
    let starts: Vec<usize> = batches
        .iter()
        .scan(0, |s, &b| {
            let v = *s;
            *s += b;
            Some(v)
        })
        .collect();
    let rows: usize = batches.iter().sum();
    let mut inp: Vec<f64> = x.to_vec();
    let mut in_vec = c.input;
    let mut hy = vec![0.0; c.layers * d * b0 * h];
    let mut cy = vec![0.0; c.layers * d * b0 * h];
    for layer in 0..c.layers {
        let mut out = vec![0.0; rows * h * d];
        for dir in 0..d {
            let pl = layer * d + dir;
            let mat = |id: usize, row: usize, v: &[f64]| -> f64 {
                match lay.mats[pl][id] {
                    None => v[row],
                    Some((off, _, cols)) => (0..cols).map(|k| w[off + row * cols + k] * v[k]).sum(),
                }
            };
            let bias = |id: usize, row: usize| lay.biases[pl][id].map_or(0.0, |o| w[o + row]);
            let mut hs: Vec<Vec<f64>> = (0..b0)
                .map(|b| if hx.is_empty() { vec![0.0; h] } else { hx[(pl * b0 + b) * h..][..h].to_vec() })
                .collect();
            let mut cs: Vec<Vec<f64>> = (0..b0)
                .map(|b| if cx.is_empty() { vec![0.0; h] } else { cx[(pl * b0 + b) * h..][..h].to_vec() })
                .collect();
            let order: Vec<usize> =
                if dir == 0 { (0..batches.len()).collect() } else { (0..batches.len()).rev().collect() };
            for &t in &order {
                for b in 0..batches[t] {
                    let xv = &inp[(starts[t] + b) * in_vec..][..in_vec];
                    let hp = hs[b].clone();
                    let pre = |g: usize, r: usize| mat(g, r, xv) + bias(g, r) + mat(n + g, r, &hp) + bias(n + g, r);
                    let mut hn = vec![0.0; h];
                    for r in 0..h {
                        match c.mode {
                            miopenRNNRELU => hn[r] = pre(0, r).max(0.0),
                            miopenRNNTANH => hn[r] = pre(0, r).tanh(),
                            miopenLSTM => {
                                let (i, f, o, g) =
                                    (sigmoid(pre(0, r)), sigmoid(pre(1, r)), sigmoid(pre(2, r)), pre(3, r).tanh());
                                let cn = f * cs[b][r] + i * g;
                                cs[b][r] = cn;
                                hn[r] = o * cn.tanh();
                            }
                            _ => {
                                let z = sigmoid(pre(0, r));
                                let rr = sigmoid(pre(1, r));
                                let nn =
                                    (mat(2, r, xv) + bias(2, r) + rr * (mat(n + 2, r, &hp) + bias(n + 2, r))).tanh();
                                hn[r] = (1.0 - z) * nn + z * hp[r];
                            }
                        }
                    }
                    hs[b] = hn.clone();
                    out[(starts[t] + b) * h * d + dir * h..][..h].copy_from_slice(&hn);
                }
            }
            for b in 0..b0 {
                hy[(pl * b0 + b) * h..][..h].copy_from_slice(&hs[b]);
                cy[(pl * b0 + b) * h..][..h].copy_from_slice(&cs[b]);
            }
        }
        inp = out;
        in_vec = h * d;
    }
    (inp, hy, cy)
}

/// The weighted sum of the outputs the gradients are of.
fn loss(o: &(Vec<f64>, Vec<f64>, Vec<f64>), g: &(Vec<f64>, Vec<f64>, Vec<f64>), lstm: bool) -> f64 {
    let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
    dot(&o.0, &g.0) + dot(&o.1, &g.1) + if lstm { dot(&o.2, &g.2) } else { 0.0 }
}

/// Central differences of `f` at `v`.
fn grad(v: &[f64], f: impl Fn(&[f64]) -> f64) -> Vec<f64> {
    let e = 1e-6;
    let mut v = v.to_vec();
    (0..v.len())
        .map(|i| {
            let o = v[i];
            v[i] = o + e;
            let a = f(&v);
            v[i] = o - e;
            let b = f(&v);
            v[i] = o;
            (a - b) / (2.0 * e)
        })
        .collect()
}

fn f32s(v: &[f64]) -> Vec<f32> {
    v.iter().map(|&x| x as f32).collect()
}

fn as64(v: &[f32]) -> Vec<f64> {
    v.iter().map(|&x| x as f64).collect()
}

/// Asserts `got` within `tol` of `want` (absolute, plus relative to `want`).
#[track_caller]
fn near(what: &str, got: &[f32], want: &[f64], tol: f64) {
    assert_eq!(got.len(), want.len(), "{what}: lengths");
    for (i, (&g, &w)) in got.iter().zip(want).enumerate() {
        assert!((g as f64 - w).abs() <= tol * (1.0 + w.abs()), "{what}[{i}]: got {g}, want {w}");
    }
}

/// Random parameters with the matrices and biases set and the rest zero (as torch leaves them).
fn params(lay: &Layout, seed: u32) -> Vec<f64> {
    let r = num::values(lay.total, seed);
    r.iter().map(|v| v * 0.6).collect()
}

#[test]
fn layout_and_queries() {
    if !cuda::context() || zlocm_entry::open_nvidia("libcudnn.so.9").is_err() {
        return;
    }
    for mode in [miopenRNNRELU, miopenRNNTANH, miopenLSTM, miopenGRU] {
        for (bi, layers, bias, skip) in [
            (false, 1, true, false),
            (true, 3, true, false),
            (false, 2, false, false),
            (true, 2, true, true),
            (false, 3, true, true),
        ] {
            let c = Cfg { mode, hidden: 6, layers, bi, bias, skip, input: if skip { 6 } else { 5 } };
            let desc = c.desc(miopenFloat);
            let x0 = f32_tensor(&[3, c.input]);
            let lay = layout(&c, desc, x0, 4);
            // Every matrix and bias is inside the buffer; together they cover it exactly once.
            let mut cover = vec![0u8; lay.total];
            let n = c.gates();
            for (l, m) in lay.mats.iter().enumerate() {
                // torch's view: each half's matrices follow one another.
                let mut end = None;
                for (id, e) in m.iter().enumerate() {
                    let Some((off, r, cols)) = *e else { continue };
                    if id != 0 && id != n {
                        assert_eq!(Some(off), end, "{c:?} layer {l} id {id}");
                    }
                    end = Some(off + r * cols);
                    let mut size = 0;
                    ok(unsafe { miopenGetRNNLayerParamSize(dummy_handle(), desc, l as i32, x0, id as i32, &mut size) });
                    assert_eq!(size, 4 * r * cols);
                    assert_eq!(r, c.hidden);
                    let want_cols = if id >= n {
                        c.hidden
                    } else if l < c.dirs() {
                        c.input
                    } else {
                        c.hidden * c.dirs()
                    };
                    assert_eq!(cols, want_cols, "{c:?} layer {l} id {id}");
                    cover[off..off + r * cols].iter_mut().for_each(|v| *v += 1);
                }
                for e in lay.biases[l].iter().flatten() {
                    cover[*e..*e + c.hidden].iter_mut().for_each(|v| *v += 1);
                }
            }
            assert!(cover.iter().all(|&v| v == 1), "{c:?}: parameters overlap or leave gaps");
            // Biases follow every matrix, as MIOpen lays them out.
            if bias {
                let first_bias = lay.biases.iter().flatten().flatten().min().copied().unwrap();
                let last_mat = lay.mats.iter().flatten().flatten().map(|(o, r, cc)| o + r * cc).max().unwrap();
                assert_eq!(first_bias, last_mat);
                let mut bs = 0;
                ok(unsafe { miopenGetRNNLayerBiasSize(dummy_handle(), desc, 0, 0, &mut bs) });
                assert_eq!(bs, 4 * c.hidden);
            }
            // The parameter descriptor: rows of input, hidden and bias vectors.
            let wd = f32_tensor(&[1]);
            ok(unsafe { miopenGetRNNParamsDescriptor(dummy_handle(), desc, x0, wd, miopenFloat) });
            let (mut t, mut dims, mut st) = (0, [0i32; 2], [0i32; 2]);
            ok(unsafe { miopenGetTensorDescriptor(wd, &mut t, dims.as_mut_ptr(), st.as_mut_ptr()) });
            assert_eq!(dims[0] as usize * dims[1] as usize, lay.total, "{c:?}");
            ok(unsafe { miopenDestroyRNNDescriptor(desc) });
        }
    }
    // Skip mode needs the input size to be the hidden size.
    let c = Cfg { mode: miopenGRU, hidden: 4, layers: 1, bi: false, bias: true, skip: true, input: 3 };
    let desc = c.desc(miopenFloat);
    let mut size = 0;
    assert_eq!(unsafe { miopenGetRNNParamsSize(dummy_handle(), desc, f32_tensor(&[2, 3]), &mut size, miopenFloat) }, 3);
    // Hand-computed offsets of a bidirectional two-layer LSTM (hidden 2, input 3).
    let c = Cfg { mode: miopenLSTM, hidden: 2, layers: 2, bi: true, bias: true, skip: false, input: 3 };
    let desc = c.desc(miopenFloat);
    let x0 = f32_tensor(&[1, 3]);
    let lay = layout(&c, desc, x0, 4);
    assert_eq!(lay.mats[0][0], Some((0, 2, 3)));
    assert_eq!(lay.mats[1][0], Some((24, 2, 3)));
    assert_eq!(lay.mats[0][4], Some((48, 2, 2)));
    assert_eq!(lay.mats[1][4], Some((64, 2, 2)));
    assert_eq!(lay.mats[2][0], Some((80, 2, 4)));
    assert_eq!(lay.mats[3][0], Some((112, 2, 4)));
    assert_eq!(lay.mats[2][4], Some((144, 2, 2)));
    assert_eq!(lay.mats[3][7], Some((172, 2, 2)));
    assert_eq!(lay.biases[0][0], Some(176));
    assert_eq!(lay.biases[1][0], Some(184));
    assert_eq!(lay.biases[0][4], Some(192));
    assert_eq!(lay.biases[3][7], Some(176 + 64 - 2));
    assert_eq!(lay.total, 176 + 64);
    // Descriptor getters and the padding mode.
    let (mut hs, mut ly, mut im, mut dm, mut rm, mut bm, mut am, mut dt) = (0, 0, 9, 9, 9, 9, 9, 9);
    let mut dd = 1 as miopenDropoutDescriptor_t;
    ok(unsafe {
        miopenGetRNNDescriptor_V2(desc, &mut hs, &mut ly, &mut dd, &mut im, &mut dm, &mut rm, &mut bm, &mut am, &mut dt)
    });
    assert_eq!((hs, ly, im, dm, rm, bm, am, dt), (2, 2, 0, 1, miopenLSTM, 1, 0, miopenFloat));
    assert!(dd.is_null());
    ok(unsafe { miopenSetRNNDescriptor(desc, 7, 3, 1, 0, miopenGRU, 0, 1, miopenHalf) });
    ok(unsafe { miopenGetRNNDescriptor(desc, &mut rm, &mut am, &mut im, &mut dm, &mut bm, &mut hs, &mut ly) });
    assert_eq!((rm, am, im, dm, bm, hs, ly), (miopenGRU, 1, 1, 0, 0, 7, 3));
    let mut pm = 9;
    ok(unsafe { miopenGetRNNPaddingMode(desc, &mut pm) });
    assert_eq!(pm, 0);
    ok(unsafe { miopenSetRNNPaddingMode(desc, 1) });
    ok(unsafe { miopenGetRNNPaddingMode(desc, &mut pm) });
    assert_eq!(pm, 1);
    assert_eq!(unsafe { miopenSetRNNPaddingMode(desc, 5) }, 3);
    assert_eq!(unsafe { miopenSetRNNDescriptor(desc, 7, 3, 0, 0, miopenGRU, 0, 0, miopenDouble) }, 3);
    // Input and hidden tensor sizes: packed, then padded.
    ok(unsafe { miopenSetRNNDescriptor(desc, 4, 2, 0, 1, miopenLSTM, 1, 0, miopenFloat) });
    let mut xs = step_descs(miopenFloat, &[3, 2, 2], 5);
    let mut bytes = 0;
    ok(unsafe { miopenGetRNNInputTensorSize(dummy_handle(), desc, 3, xs.as_mut_ptr(), &mut bytes) });
    assert_eq!(bytes, 7 * 5 * 4);
    ok(unsafe { miopenGetRNNHiddenTensorSize(dummy_handle(), desc, 3, xs.as_mut_ptr(), &mut bytes) });
    assert_eq!(bytes, 3 * 4 * 2 * 4 * 2);
    ok(unsafe { miopenSetRNNPaddingMode(desc, 1) });
    ok(unsafe { miopenGetRNNInputTensorSize(dummy_handle(), desc, 3, xs.as_mut_ptr(), &mut bytes) });
    assert_eq!(bytes, 9 * 5 * 4);
    ok(unsafe { miopenDestroyRNNDescriptor(desc) });
}

#[test]
fn layer_parameters_and_biases() {
    let Some(h) = handle() else { return };
    let c = Cfg { mode: miopenGRU, hidden: 3, layers: 2, bi: true, bias: true, skip: false, input: 5 };
    let desc = c.desc(miopenFloat);
    let x0 = f32_tensor(&[2, 5]);
    let lay = layout(&c, desc, x0, 4);
    let wd = f32_tensor(&[1]);
    let w = zeros::<f32>(lay.total);
    let pd = f32_tensor(&[1]);
    // Set a non-square matrix (layer 1, id 1: 3 x 5): MIOpen writes it with strides (1, rows).
    let m: Vec<f32> = (0..15).map(|i| i as f32).collect();
    let md = f32_tensor(&[3, 5]);
    let mp = dev(&m);
    ok(unsafe { miopenSetRNNLayerParam(h, desc, 1, x0, wd, w, 1, md, mp) });
    let (off, _, _) = lay.mats[1][1].unwrap();
    let got = peek::<f32>(w, lay.total);
    for r in 0..3 {
        for k in 0..5 {
            assert_eq!(got[off + r + k * 3], m[r * 5 + k]);
        }
    }
    // Get reads the row-major matrix at its offset, and sets the descriptor.
    let out = zeros::<f32>(15);
    ok(unsafe { miopenGetRNNLayerParam(h, desc, 1, x0, wd, w, 1, pd, out) });
    assert_eq!(host::<f32>(out, 15), got[off..off + 15].to_vec());
    let (mut t, mut dims, mut st) = (0, [0i32; 2], [0i32; 2]);
    ok(unsafe { miopenGetTensorDescriptor(pd, &mut t, dims.as_mut_ptr(), st.as_mut_ptr()) });
    assert_eq!(dims, [3, 5]);
    // Biases round-trip.
    let b: Vec<f32> = vec![1.5, -2.0, 3.25];
    let bp = dev(&b);
    let bd = f32_tensor(&[3]);
    ok(unsafe { miopenSetRNNLayerBias(h, desc, 3, x0, wd, w, 4, bd, bp) });
    let got = peek::<f32>(w, lay.total);
    let bo = lay.biases[3][4].unwrap();
    assert_eq!(&got[bo..bo + 3], &b[..]);
    let out = zeros::<f32>(3);
    ok(unsafe { miopenGetRNNLayerBias(h, desc, 3, x0, wd, w, 4, pd, out) });
    assert_eq!(host::<f32>(out, 3), b);
    // Null data: Set refuses, Get only describes.
    assert_eq!(unsafe { miopenSetRNNLayerBias(h, desc, 3, x0, wd, w, 4, bd, std::ptr::null()) }, 3);
    ok(unsafe { miopenGetRNNLayerParam(h, desc, 2, x0, wd, w, 0, pd, null_mut()) });
    ok(unsafe { miopenGetTensorDescriptor(pd, &mut t, dims.as_mut_ptr(), st.as_mut_ptr()) });
    assert_eq!(dims, [3, 6]);
    // Out-of-range ids.
    assert_eq!(unsafe { miopenGetRNNLayerParam(h, desc, 4, x0, wd, w, 0, pd, null_mut()) }, 3);
    free(w);
    ok(unsafe { miopenDestroy(h) });
}

/// Everything one legacy-API case computes on the GPU.
struct Gpu {
    y: Vec<f32>,
    hy: Vec<f32>,
    cy: Vec<f32>,
    y_inf: Vec<f32>,
    dx: Vec<f32>,
    dhx: Vec<f32>,
    dcx: Vec<f32>,
    dw: Vec<f32>,
}

#[allow(clippy::too_many_arguments)]
fn run_legacy(
    h: miopenHandle_t,
    c: &Cfg,
    desc: miopenRNNDescriptor_t,
    batches: &[usize],
    total: usize,
    x: &[f32],
    w: &[f32],
    hx: &[f32],
    cx: &[f32],
    g: &(Vec<f32>, Vec<f32>, Vec<f32>),
    padded: bool,
) -> Gpu {
    let (hd, dirs) = (c.hidden, c.dirs());
    let seq = batches.len();
    let b0 = batches[0];
    let step_b: Vec<usize> = if padded { vec![b0; seq] } else { batches.to_vec() };
    let _ = step_b;
    let xs = step_descs(miopenFloat, batches, c.input);
    let ys = step_descs(miopenFloat, batches, hd * dirs);
    let hdesc = f32_tensor(&[c.layers * dirs, b0, hd]);
    let rows: usize = if padded { seq * b0 } else { batches.iter().sum() };
    let (mut ws_size, mut rs_size) = (0, 0);
    ok(unsafe { miopenGetRNNWorkspaceSize(h, desc, seq as i32, xs.as_ptr(), &mut ws_size) });
    ok(unsafe { miopenGetRNNTrainingReserveSize(h, desc, seq as i32, xs.as_ptr(), &mut rs_size) });
    let ws = zeros::<u8>(ws_size);
    let rs = zeros::<u8>(rs_size);
    let (xp, wp) = (dev(x), dev(w));
    let hxp = if hx.is_empty() { null_mut() } else { dev(hx) };
    let cxp = if cx.is_empty() { null_mut() } else { dev(cx) };
    let hn = c.layers * dirs * b0 * hd;
    let (yp, hyp, cyp) = (zeros::<f32>(rows * hd * dirs), zeros::<f32>(hn), zeros::<f32>(hn));
    let lstm = c.mode == miopenLSTM;
    ok(unsafe {
        miopenRNNForwardTraining(
            h,
            desc,
            seq as i32,
            xs.as_ptr(),
            xp,
            hdesc,
            hxp,
            hdesc,
            cxp,
            hdesc,
            wp,
            ys.as_ptr(),
            yp,
            hdesc,
            hyp,
            hdesc,
            if lstm { cyp } else { null_mut() },
            ws,
            ws_size,
            rs,
            rs_size,
        )
    });
    let y = peek::<f32>(yp, rows * hd * dirs);
    let (hy, cy) = (peek::<f32>(hyp, hn), peek::<f32>(cyp, hn));
    // Inference: the same outputs, hy and cy not wanted.
    let yi = zeros::<f32>(rows * hd * dirs);
    ok(unsafe {
        miopenRNNForwardInference(
            h,
            desc,
            seq as i32,
            xs.as_ptr(),
            xp,
            hdesc,
            hxp,
            hdesc,
            cxp,
            hdesc,
            wp,
            ys.as_ptr(),
            yi,
            hdesc,
            null_mut(),
            hdesc,
            null_mut(),
            ws,
            ws_size,
        )
    });
    let y_inf = host::<f32>(yi, rows * hd * dirs);
    // Backward data, then weights with the workspace backward data left.
    let (dyp, dhyp, dcyp) = (dev(&g.0), dev(&g.1), dev(&g.2));
    let (dxp, dhxp, dcxp) = (zeros::<f32>(rows * c.input), zeros::<f32>(hn), zeros::<f32>(hn));
    ok(unsafe {
        miopenRNNBackwardData(
            h,
            desc,
            seq as i32,
            ys.as_ptr(),
            yp,
            ys.as_ptr(),
            dyp,
            hdesc,
            dhyp,
            hdesc,
            if lstm { dcyp } else { null_mut() },
            hdesc,
            wp,
            hdesc,
            hxp,
            hdesc,
            cxp,
            xs.as_ptr(),
            dxp,
            hdesc,
            dhxp,
            hdesc,
            if lstm { dcxp } else { null_mut() },
            ws,
            ws_size,
            rs,
            rs_size,
        )
    });
    // dw starts dirty: MIOpen sets it.
    let dwp = dev(&vec![7.0f32; total]);
    ok(unsafe {
        miopenRNNBackwardWeights(
            h,
            desc,
            seq as i32,
            xs.as_ptr(),
            xp,
            hdesc,
            hxp,
            ys.as_ptr(),
            yp,
            hdesc,
            dwp,
            ws,
            ws_size,
            rs,
            rs_size,
        )
    });
    let out = Gpu {
        y,
        hy,
        cy,
        y_inf,
        dx: host(dxp, rows * c.input),
        dhx: host(dhxp, hn),
        dcx: host(dcxp, hn),
        dw: host(dwp, total),
    };
    for p in [ws, rs, xp, wp, yp, hyp, cyp, dyp, dhyp, dcyp] {
        free(p);
    }
    for p in [hxp, cxp] {
        if !p.is_null() {
            free(p);
        }
    }
    out
}

/// Packs padded rows [seq][b0] into the packed ones of `batches`, and back.
fn pack(v: &[f64], batches: &[usize], width: usize) -> Vec<f64> {
    let b0 = batches[0];
    batches.iter().enumerate().flat_map(|(t, &b)| v[t * b0 * width..][..b * width].to_vec()).collect()
}
fn unpack(v: &[f64], batches: &[usize], width: usize, fill: f64) -> Vec<f64> {
    let b0 = batches[0];
    let mut out = vec![fill; batches.len() * b0 * width];
    let mut s = 0;
    for (t, &b) in batches.iter().enumerate() {
        out[t * b0 * width..][..b * width].copy_from_slice(&v[s..s + b * width]);
        s += b * width;
    }
    out
}

/// Runs one configuration through the legacy API and checks every output against the reference.
fn check_legacy(h: miopenHandle_t, c: Cfg, batches: &[usize], with_state: bool, padded: bool) {
    let desc = c.desc(miopenFloat);
    if padded {
        ok(unsafe { miopenSetRNNPaddingMode(desc, 1) });
    }
    let x0 = f32_tensor(&[batches[0], c.input]);
    let lay = layout(&c, desc, x0, 4);
    let rows: usize = batches.iter().sum();
    let hn = c.layers * c.dirs() * batches[0] * c.hidden;
    let w = params(&lay, 7);
    let x = num::values(rows * c.input, 11);
    let (hx, cx) = if with_state { (num::values(hn, 13), num::values(hn, 17)) } else { (vec![], vec![]) };
    let lstm = c.mode == miopenLSTM;
    let g = (num::values(rows * c.hidden * c.dirs(), 19), num::values(hn, 23), num::values(hn, 29));
    let r = reference(&c, &lay, &w, batches, &x, &hx, &cx);
    let (xg, gy) = if padded {
        (unpack(&x, batches, c.input, 0.0), unpack(&g.0, batches, c.hidden * c.dirs(), 0.0))
    } else {
        (x.clone(), g.0.clone())
    };
    let gpu = run_legacy(
        h,
        &c,
        desc,
        batches,
        lay.total,
        &f32s(&xg),
        &f32s(&w),
        &f32s(&hx),
        &f32s(if lstm { &cx } else { &[] }),
        &(f32s(&gy), f32s(&g.1), f32s(&g.2)),
        padded,
    );
    let (y, dx) = if padded {
        (pack(&as64(&gpu.y), batches, c.hidden * c.dirs()), pack(&as64(&gpu.dx), batches, c.input))
    } else {
        (as64(&gpu.y), as64(&gpu.dx))
    };
    let what = format!("{c:?} batches {batches:?} state {with_state} padded {padded}");
    let tol = 2e-4;
    near(&format!("y {what}"), &f32s(&y), &r.0, tol);
    near(&format!("y inference {what}"), &gpu.y_inf, &as64(&gpu.y), 1e-6);
    near(&format!("hy {what}"), &gpu.hy, &r.1, tol);
    if lstm {
        near(&format!("cy {what}"), &gpu.cy, &r.2, tol);
    }
    let l = |w: &[f64], x: &[f64], hx: &[f64], cx: &[f64]| loss(&reference(&c, &lay, w, batches, x, hx, cx), &g, lstm);
    let tol = 2e-3;
    near(&format!("dx {what}"), &f32s(&dx), &grad(&x, |v| l(&w, v, &hx, &cx)), tol);
    if with_state {
        near(&format!("dhx {what}"), &gpu.dhx, &grad(&hx, |v| l(&w, &x, v, &cx)), tol);
        if lstm {
            near(&format!("dcx {what}"), &gpu.dcx, &grad(&cx, |v| l(&w, &x, &hx, v)), tol);
        }
    }
    near(&format!("dw {what}"), &gpu.dw, &grad(&w, |v| l(v, &x, &hx, &cx)), tol);
    ok(unsafe { miopenDestroyRNNDescriptor(desc) });
}

#[test]
fn legacy_forward_and_backward() {
    let Some(h) = handle() else { return };
    for mode in [miopenRNNRELU, miopenRNNTANH, miopenLSTM, miopenGRU] {
        for bi in [false, true] {
            let c = Cfg { mode, hidden: 4, layers: 2, bi, bias: true, skip: false, input: 3 };
            check_legacy(h, c, &[3, 3, 2, 1], true, false);
        }
    }
    // No bias, no initial state, three layers; skip input; one step.
    check_legacy(
        h,
        Cfg { mode: miopenLSTM, hidden: 3, layers: 3, bi: false, bias: false, skip: false, input: 2 },
        &[2, 1],
        false,
        false,
    );
    check_legacy(
        h,
        Cfg { mode: miopenGRU, hidden: 3, layers: 2, bi: true, bias: true, skip: true, input: 3 },
        &[2, 2, 1],
        true,
        false,
    );
    check_legacy(
        h,
        Cfg { mode: miopenRNNTANH, hidden: 5, layers: 1, bi: false, bias: true, skip: true, input: 5 },
        &[3],
        true,
        false,
    );
    ok(unsafe { miopenDestroy(h) });
}

#[test]
fn legacy_padded_io() {
    let Some(h) = handle() else { return };
    check_legacy(
        h,
        Cfg { mode: miopenLSTM, hidden: 3, layers: 2, bi: true, bias: true, skip: false, input: 4 },
        &[3, 2, 2, 1],
        true,
        true,
    );
    check_legacy(
        h,
        Cfg { mode: miopenRNNRELU, hidden: 4, layers: 1, bi: false, bias: true, skip: false, input: 2 },
        &[2, 1],
        true,
        true,
    );
    ok(unsafe { miopenDestroy(h) });
}

/// A sequence tensor of `lens` (per batch element) in `layout`.
fn seq_desc(layout: u32, max_seq: usize, lens: &[i32], vec: usize, marker: Option<f32>) -> miopenSeqTensorDescriptor_t {
    let mut d = null_mut();
    ok(unsafe { miopenCreateSeqTensorDescriptor(&mut d) });
    let mut m = marker.unwrap_or(0.0);
    let mp = if marker.is_some() { (&mut m as *mut f32).cast::<c_void>() } else { null_mut() };
    ok(unsafe {
        miopenSetRNNDataSeqTensorDescriptor(
            d,
            miopenFloat,
            layout,
            max_seq as i32,
            lens.len() as i32,
            vec as i32,
            lens.as_ptr(),
            mp,
        )
    });
    d
}

#[test]
fn sequence_tensors() {
    let lens = [3, 1, 2];
    let d = seq_desc(3, 4, &lens, 5, Some(-1.5));
    let (mut t, mut l, mut ms, mut b, mut v) = (9, 9, 0, 0, 0);
    let mut got = [0i32; 2];
    let mut marker = 0f32;
    ok(unsafe {
        miopenGetRNNDataSeqTensorDescriptor(
            d,
            &mut t,
            &mut l,
            &mut ms,
            &mut b,
            &mut v,
            2,
            got.as_mut_ptr(),
            (&mut marker as *mut f32).cast(),
        )
    });
    assert_eq!((t, l, ms, b, v, got, marker), (miopenFloat, 3, 4, 3, 5, [3, 1], -1.5));
    // A length past the longest sequence, an unknown layout.
    let bad = [5, 1];
    assert_eq!(unsafe { miopenSetRNNDataSeqTensorDescriptor(d, miopenFloat, 1, 4, 2, 5, bad.as_ptr(), null_mut()) }, 3);
    assert_eq!(
        unsafe { miopenSetRNNDataSeqTensorDescriptor(d, miopenFloat, 0, 4, 2, 5, lens.as_ptr(), null_mut()) },
        3
    );
    ok(unsafe { miopenDestroySeqTensorDescriptor(d) });
}

/// The rows of a sequence tensor in `layout` as packed rows of the reference (time-major, sorted by length).
fn to_packed(v: &[f64], layout: u32, max_seq: usize, lens: &[usize], width: usize) -> Vec<f64> {
    let batch = lens.len();
    let mut out = vec![];
    for t in 0..max_seq {
        for b in 0..batch {
            if t < lens[b] {
                let row = if layout == 3 { b * max_seq + t } else { t * batch + b };
                out.extend_from_slice(&v[row * width..][..width]);
            }
        }
    }
    out
}

#[test]
fn sequence_tensor_api() {
    let Some(h) = handle() else { return };
    // Lengths sorted longest first, so the reference's packed batches are the same sequences.
    let lens = [4usize, 3, 1];
    let batches = [3usize, 2, 2, 1];
    for (layout, mode, bi) in
        [(1u32, miopenGRU, true), (2, miopenLSTM, false), (3, miopenLSTM, true), (2, miopenRNNRELU, true)]
    {
        let c = Cfg { mode, hidden: 3, layers: 2, bi, bias: true, skip: false, input: 4 };
        let desc = c.desc(miopenFloat);
        let lay = layout_for(&c, desc);
        let (max_seq, batch) = (4, 3);
        let lens_i: Vec<i32> = lens.iter().map(|&l| l as i32).collect();
        let padded = layout != 1;
        let rows = if padded { max_seq * batch } else { lens.iter().sum() };
        let xd = seq_desc(layout, max_seq, &lens_i, c.input, None);
        let yd = seq_desc(layout, max_seq, &lens_i, c.hidden * c.dirs(), padded.then_some(-9.0));
        let hn = c.layers * c.dirs() * batch * c.hidden;
        let hdesc = f32_tensor(&[c.layers * c.dirs(), batch, c.hidden]);
        // Inputs in the tensor's own layout; the padding of x is garbage.
        let xv = num::values(rows * c.input, 31);
        let w = params(&lay, 37);
        let (hx, cx) = (num::values(hn, 41), num::values(hn, 43));
        let xr = if padded { to_packed(&xv, layout, max_seq, &lens, c.input) } else { xv.clone() };
        let r = reference(&c, &lay, &w, &batches, &xr, &hx, &cx);
        let (mut ws_size, mut rs_size) = (0, 0);
        ok(unsafe { miopenGetRNNTempSpaceSizes(h, desc, xd, 0, &mut ws_size, &mut rs_size) });
        let (ws, rs) = (zeros::<u8>(ws_size), zeros::<u8>(rs_size));
        let (xp, wp, hxp, cxp) = (dev(&f32s(&xv)), dev(&f32s(&w)), dev(&f32s(&hx)), dev(&f32s(&cx)));
        let ywidth = c.hidden * c.dirs();
        let (yp, hyp, cyp) = (dev(&vec![5.0f32; rows * ywidth]), zeros::<f32>(hn), zeros::<f32>(hn));
        let wbytes = lay.total * 4;
        ok(unsafe {
            miopenRNNForward(
                h, desc, 0, xd, xp, hdesc, hxp, hyp, hdesc, cxp, cyp, yd, yp, wp, wbytes, ws, ws_size, rs, rs_size,
            )
        });
        let y = peek::<f32>(yp, rows * ywidth);
        let what = format!("{c:?} layout {layout}");
        if padded {
            near(&format!("y {what}"), &f32s(&to_packed(&as64(&y), layout, max_seq, &lens, ywidth)), &r.0, 2e-4);
            // Padding holds the marker.
            for b in 0..batch {
                for t in lens[b]..max_seq {
                    let row = if layout == 3 { b * max_seq + t } else { t * batch + b };
                    assert!(y[row * ywidth..][..ywidth].iter().all(|&v| v == -9.0), "{what}: padding");
                }
            }
        } else {
            near(&format!("y {what}"), &y, &r.0, 2e-4);
        }
        near(&format!("hy {what}"), &peek::<f32>(hyp, hn), &r.1, 2e-4);
        if mode == miopenLSTM {
            near(&format!("cy {what}"), &peek::<f32>(cyp, hn), &r.2, 2e-4);
        }
        // Inference into a second buffer gives the same y.
        let (mut wsi, mut rsi) = (0, 77);
        ok(unsafe { miopenGetRNNTempSpaceSizes(h, desc, xd, 1, &mut wsi, &mut rsi) });
        assert_eq!(rsi, 77, "inference leaves the reserve size alone");
        let yi = dev(&vec![5.0f32; rows * ywidth]);
        ok(unsafe {
            miopenRNNForward(
                h,
                desc,
                1,
                xd,
                xp,
                hdesc,
                hxp,
                null_mut(),
                hdesc,
                cxp,
                null_mut(),
                yd,
                yi,
                wp,
                wbytes,
                ws,
                ws_size,
                null_mut(),
                0,
            )
        });
        assert_eq!(host::<f32>(yi, rows * ywidth), y);
        // Backward: gradients of the weighted sum, padding of dy ignored.
        let lstm = mode == miopenLSTM;
        let g = (num::values(r.0.len(), 47), num::values(hn, 53), num::values(hn, 59));
        let gy_tensor: Vec<f64> = if padded {
            let mut v = num::values(rows * ywidth, 61);
            let mut s = 0;
            for t in 0..max_seq {
                for b in 0..batch {
                    if t < lens[b] {
                        let row = if layout == 3 { b * max_seq + t } else { t * batch + b };
                        v[row * ywidth..][..ywidth].copy_from_slice(&g.0[s * ywidth..][..ywidth]);
                        s += 1;
                    }
                }
            }
            v
        } else {
            g.0.clone()
        };
        let (dyp, dhyp, dcyp) = (dev(&f32s(&gy_tensor)), dev(&f32s(&g.1)), dev(&f32s(&g.2)));
        let (dxp, dhxp, dcxp) = (zeros::<f32>(rows * c.input), zeros::<f32>(hn), zeros::<f32>(hn));
        ok(unsafe {
            miopenRNNBackwardSeqData(
                h,
                desc,
                yd,
                yp,
                dyp,
                hdesc,
                hxp,
                dhyp,
                dhxp,
                hdesc,
                cxp,
                if lstm { dcyp } else { null_mut() },
                if lstm { dcxp } else { null_mut() },
                xd,
                dxp,
                wp,
                wbytes,
                ws,
                ws_size,
                rs,
                rs_size,
            )
        });
        let dwp = zeros::<f32>(lay.total);
        ok(unsafe {
            miopenRNNBackwardWeightsSeqTensor(
                h, desc, xd, xp, hdesc, hxp, yd, yp, dwp, wbytes, ws, ws_size, rs, rs_size,
            )
        });
        let l =
            |w: &[f64], x: &[f64], hx: &[f64], cx: &[f64]| loss(&reference(&c, &lay, w, &batches, x, hx, cx), &g, lstm);
        let dx = host::<f32>(dxp, rows * c.input);
        let dx = if padded { f32s(&to_packed(&as64(&dx), layout, max_seq, &lens, c.input)) } else { dx };
        near(&format!("dx {what}"), &dx, &grad(&xr, |v| l(&w, v, &hx, &cx)), 2e-3);
        near(&format!("dhx {what}"), &host::<f32>(dhxp, hn), &grad(&hx, |v| l(&w, &xr, v, &cx)), 2e-3);
        if lstm {
            near(&format!("dcx {what}"), &host::<f32>(dcxp, hn), &grad(&cx, |v| l(&w, &xr, &hx, v)), 2e-3);
        }
        near(&format!("dw {what}"), &host::<f32>(dwp, lay.total), &grad(&w, |v| l(v, &xr, &hx, &cx)), 2e-3);
        // A weight space smaller than the parameters is refused.
        assert_eq!(
            unsafe {
                miopenRNNForward(
                    h,
                    desc,
                    1,
                    xd,
                    xp,
                    hdesc,
                    hxp,
                    null_mut(),
                    hdesc,
                    cxp,
                    null_mut(),
                    yd,
                    yi_dummy(),
                    wp,
                    wbytes - 4,
                    ws,
                    ws_size,
                    null_mut(),
                    0,
                )
            },
            3
        );
        for p in [ws, rs, xp, wp, hxp, cxp, yp, hyp, cyp, dyp, dhyp, dcyp] {
            free(p);
        }
        ok(unsafe { miopenDestroyRNNDescriptor(desc) });
    }
    ok(unsafe { miopenDestroy(h) });
}

fn yi_dummy() -> *mut c_void {
    8 as *mut c_void
}

fn layout_for(c: &Cfg, desc: miopenRNNDescriptor_t) -> Layout {
    layout(c, desc, f32_tensor(&[1, c.input]), 4)
}

#[test]
fn half_precision() {
    let Some(h) = handle() else { return };
    let c = Cfg { mode: miopenLSTM, hidden: 8, layers: 2, bi: true, bias: true, skip: false, input: 6 };
    let desc = c.desc(miopenHalf);
    let x0 = tensor(miopenHalf, &[4, c.input]);
    let lay = layout(&c, desc, x0, 2);
    let batches = [4usize, 4, 3, 1];
    let rows: usize = batches.iter().sum();
    let hn = c.layers * 2 * 4 * c.hidden;
    // Values exact in half precision.
    let q = |v: Vec<f64>| -> Vec<f64> { v.iter().map(|x| num::from_f16(num::half(*x as f32)) as f64).collect() };
    let w = q(params(&lay, 3));
    let x = q(num::values(rows * c.input, 5));
    let hx = q(num::values(hn, 9));
    let r = reference(&c, &lay, &w, &batches, &x, &hx, &[]);
    let hv = |v: &[f64]| -> Vec<u16> { v.iter().map(|&x| num::half(x as f32)).collect() };
    let xs = step_descs(miopenHalf, &batches, c.input);
    let ys = step_descs(miopenHalf, &batches, c.hidden * 2);
    let hd = tensor(miopenHalf, &[c.layers * 2, 4, c.hidden]);
    let mut ws_size = 0;
    ok(unsafe { miopenGetRNNWorkspaceSize(h, desc, 4, xs.as_ptr(), &mut ws_size) });
    let ws = zeros::<u8>(ws_size);
    let (xp, wp, hxp) = (dev(&hv(&x)), dev(&hv(&w)), dev(&hv(&hx)));
    let (yp, hyp) = (zeros::<u16>(rows * c.hidden * 2), zeros::<u16>(hn));
    ok(unsafe {
        miopenRNNForwardInference(
            h,
            desc,
            4,
            xs.as_ptr(),
            xp,
            hd,
            hxp,
            hd,
            null_mut(),
            hd,
            wp,
            ys.as_ptr(),
            yp,
            hd,
            hyp,
            hd,
            null_mut(),
            ws,
            ws_size,
        )
    });
    let y: Vec<f32> = host::<u16>(yp, rows * c.hidden * 2).into_iter().map(num::from_f16).collect();
    let hy: Vec<f32> = host::<u16>(hyp, hn).into_iter().map(num::from_f16).collect();
    near("y half", &y, &r.0, 1e-2);
    near("hy half", &hy, &r.1, 1e-2);
    for p in [ws, xp, wp, hxp] {
        free(p);
    }
    ok(unsafe { miopenDestroyRNNDescriptor(desc) });
    ok(unsafe { miopenDestroy(h) });
}

#[test]
fn refusals() {
    let Some(h) = handle() else { return };
    let c = Cfg { mode: miopenRNNTANH, hidden: 2, layers: 1, bi: false, bias: false, skip: false, input: 2 };
    let desc = c.desc(miopenFloat);
    let xs = step_descs(miopenFloat, &[1, 2], 2);
    let mut size = 0;
    // Batches must not grow.
    assert_eq!(unsafe { miopenGetRNNWorkspaceSize(h, desc, 2, xs.as_ptr(), &mut size) }, 3);
    // A data type other than the descriptor's.
    let xs = step_descs(miopenHalf, &[2, 1], 2);
    assert_eq!(unsafe { miopenGetRNNWorkspaceSize(h, desc, 2, xs.as_ptr(), &mut size) }, 3);
    // A workspace too small.
    let xs = step_descs(miopenFloat, &[2, 1], 2);
    let ys = step_descs(miopenFloat, &[2, 1], 2);
    ok(unsafe { miopenGetRNNWorkspaceSize(h, desc, 2, xs.as_ptr(), &mut size) });
    let hd = f32_tensor(&[1, 2, 2]);
    let (ws, x, w, y) = (zeros::<u8>(size), zeros::<f32>(6), zeros::<f32>(8), zeros::<f32>(6));
    assert_eq!(
        unsafe {
            miopenRNNForwardInference(
                h,
                desc,
                2,
                xs.as_ptr(),
                x,
                hd,
                null_mut(),
                hd,
                null_mut(),
                hd,
                w,
                ys.as_ptr(),
                y,
                hd,
                null_mut(),
                hd,
                null_mut(),
                ws,
                size - 1,
            )
        },
        3
    );
    ok(unsafe {
        miopenRNNForwardInference(
            h,
            desc,
            2,
            xs.as_ptr(),
            x,
            hd,
            null_mut(),
            hd,
            null_mut(),
            hd,
            w,
            ys.as_ptr(),
            y,
            hd,
            null_mut(),
            hd,
            null_mut(),
            ws,
            size,
        )
    });
    assert_eq!(host::<f32>(y, 6), vec![0.0; 6]);
    for p in [ws, x, w] {
        free(p);
    }
    // An unset descriptor cannot run.
    let mut d = null_mut();
    ok(unsafe { miopenCreateRNNDescriptor(&mut d) });
    assert_eq!(unsafe { miopenGetRNNWorkspaceSize(h, d, 2, xs.as_ptr(), &mut size) }, 3);
    ok(unsafe { miopenDestroyRNNDescriptor(d) });
    ok(unsafe { miopenDestroyRNNDescriptor(desc) });
    ok(unsafe { miopenDestroy(h) });
}
