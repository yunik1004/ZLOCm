//! zlocm-dnn (`rnn`): MIOpen's RNNs against a CPU reference of MIOpen 7.2.4's semantics: MIOpen's parameter layout
//! and the queries on it, layer parameter and bias copies, workspace and reserve sizes (MIOpen's formulas, worked by
//! hand), forward (training and inference) and backward (data and weights) of ReLU and tanh RNNs, LSTMs and GRUs, one
//! or two directions, several layers, with and without biases, linear and skip input, the default, fundamental and
//! rounded-dynamic algorithms, over packed variable-length batches, padded IO and the sequence tensor API, in float
//! and half, with dropout between layers (the masks in the reserve against a CPU model of MIOpen's XORWOW dropout).
//! The reference runs in f64 with MIOpen's gate order, both biases on every row (MIOpen's legacy code leaves the
//! hidden bias out of rows with no previous step when hx is null; zlocm's fixes that, as its modular and multi-stream
//! LSTM solvers do).
//! Gradients are central differences of a weighted sum of the outputs. The element-wise kernels (MIOpenNeuron's
//! activations, LSTMFwdHidUpdate and LSTMBwdHidUpdate), the OpTensor steps of the GRU and the fundamental LSTM
//! (Op2dTensorLite) and the bias gradients (ReducAddBias's ReduceTensor, Op2dTensorSquash, Op2dTensorLite) are
//! checked bit for bit in the reserve, workspace and dw against CPU ports of MIOpen's arithmetic and order
//! (`common/ocml.rs`), float and half. Where MIOpen runs its legacy code (not the modular LSTM solver's training and
//! backward, not the multi-stream inference), the float networks' reserve, backward-data workspace, y, hy, cy, dx,
//! dhx, dcx and dw are checked bit for bit against a CPU port of that code in MIOpen's order whose GEMMs are rocBLAS's
//! results for MIOpen's arguments (`common/rnn_port.rs`). Fails without a CUDA device.

#![allow(non_upper_case_globals, clippy::needless_range_loop, clippy::too_many_arguments)]

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dnn.rs"]
mod dnn;
#[path = "common/num.rs"]
mod num;
#[path = "common/ocml.rs"]
mod ocml;
#[path = "common/process.rs"]
mod process;
#[path = "common/rnn_port.rs"]
mod rnn_port;
#[path = "common/rocblas_ref.rs"]
mod rocblas_ref;
#[path = "common/xorwow.rs"]
mod xorwow;

use dnn::*;
use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_dnn::*;

use miopenDataType_t::*;
use miopenRNNAlgo_t::*;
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
        self.desc_with(dtype, null_mut(), miopenRNNdefault)
    }
    fn desc_with(&self, dtype: u32, drop: miopenDropoutDescriptor_t, algo: u32) -> miopenRNNDescriptor_t {
        let mut d = null_mut();
        ok(unsafe { miopenCreateRNNDescriptor(&mut d) });
        ok(unsafe {
            miopenSetRNNDescriptor_V2(
                d,
                self.hidden as i32,
                self.layers as i32,
                drop,
                self.skip as u32,
                self.bi as u32,
                self.mode,
                self.bias as u32,
                algo,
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

/// What the reference does besides the cells.
#[derive(Clone, Default)]
struct Opts {
    /// Factors of each layer's input after the first (the dropout masks over the scale), empty for none.
    drop: Vec<f64>,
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
    o: &Opts,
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
        if o.drop.is_empty() || layer + 1 == c.layers {
            inp = out;
        } else {
            inp = out.iter().zip(&o.drop).map(|(v, m)| v * m).collect();
        }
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
    /// The backward weights' status.
    bww: u32,
    /// The reserve after the training forward.
    rs: Vec<u8>,
    /// The workspace and the reserve after the backward data.
    ws_bwd: Vec<u8>,
    rs_bwd: Vec<u8>,
}

#[allow(clippy::too_many_arguments)]
fn run_legacy(
    h: miopenHandle_t,
    c: &Cfg,
    desc: miopenRNNDescriptor_t,
    dtype: u32,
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
    let half = dtype == miopenHalf;
    // Device copies of float values (exact in half for half), and back.
    let dev = |v: &[f32]| if half { dev(&v.iter().map(|&x| num::half(x)).collect::<Vec<u16>>()) } else { dev(v) };
    let host = |p: *mut c_void, n: usize| -> Vec<f32> {
        if half { host::<u16>(p, n).into_iter().map(num::from_f16).collect() } else { host::<f32>(p, n) }
    };
    let peek_t = |p: *mut c_void, n: usize| -> Vec<f32> {
        if half { peek::<u16>(p, n).into_iter().map(num::from_f16).collect() } else { peek::<f32>(p, n) }
    };
    let xs = step_descs(dtype, batches, c.input);
    let ys = step_descs(dtype, batches, hd * dirs);
    let hdesc = if c.mode == miopenLSTM {
        // PyTorch pads the legacy hidden-state descriptors with trailing singletons.
        tensor(dtype, &[c.layers * dirs, b0, hd, 1, 1])
    } else {
        tensor(dtype, &[c.layers * dirs, b0, hd])
    };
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
    let y = peek_t(yp, rows * hd * dirs);
    let (hy, cy) = (peek_t(hyp, hn), peek_t(cyp, hn));
    let rs_bytes = peek::<u8>(rs, rs_size);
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
    let y_inf = host(yi, rows * hd * dirs);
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
    let (ws_bwd, rs_bwd) = (peek::<u8>(ws, ws_size), peek::<u8>(rs, rs_size));
    // dw starts dirty: MIOpen sets it.
    let dwp = dev(&vec![7.0f32; total]);
    let bww = unsafe {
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
    };
    let out = Gpu {
        y,
        hy,
        cy,
        y_inf,
        dx: host(dxp, rows * c.input),
        dhx: host(dhxp, hn),
        dcx: host(dcxp, hn),
        dw: host(dwp, total),
        bww,
        rs: rs_bytes,
        ws_bwd,
        rs_bwd,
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

/// The dropout masks MIOpen's `DropoutKernel` draws over `n` elements with the states of `rocrand_init(seed, i, 0)`:
/// element `e` is the `e / threads`-th draw of state `e % threads` (a tensor whose third squashed length is 1, as an
/// RNN's `[rows, width]` is). The states never advance, so every layer draws the same masks.
fn rnn_masks(seed: u64, rate: f32, n: usize) -> Vec<u8> {
    let threads = 256 * 64.min(n.div_ceil(256));
    let mut states = xorwow::rocrand_states(seed, threads);
    let mut m = vec![0u8; n];
    for e in 0..n {
        m[e] = u8::from(xorwow::uniform(&mut states[e % threads]) > rate);
    }
    m
}

/// The floats of `b`'s bytes.
fn floats(b: &[u8]) -> Vec<f32> {
    b.as_chunks::<4>().0.iter().map(|c| f32::from_ne_bytes(*c)).collect()
}

/// MIOpen's float sigmoid, `1 / (1 + exp(-x))` with OpenCL's division (`activation_functions.h:59`).
fn sig32(x: f32) -> f32 {
    ocml::divf(1.0, 1.0 + ocml::expf(-x))
}

/// MIOpen's half sigmoid, in half arithmetic.
fn sig16(x: u16) -> u16 {
    ocml::hdiv(0x3c00, hadd(0x3c00, ocml::hexp(x ^ 0x8000)))
}

fn hadd(a: u16, b: u16) -> u16 {
    ocml::f2h(ocml::h2f(a) + ocml::h2f(b))
}

fn hmul(a: u16, b: u16) -> u16 {
    ocml::f2h(ocml::h2f(a) * ocml::h2f(b))
}

#[track_caller]
fn same(what: &str, at: usize, got: f32, want: f32) {
    assert_eq!(got.to_bits(), want.to_bits(), "{what} [{at}]: got {got}, want {want}");
}

/// A float network's element-wise steps as MIOpen's kernels compute them, over the reserve and workspace MIOpen's
/// legacy code lays out (`src/rnn/fwd.rs`, `src/rnn/bwd.rs`): rows packed by step, `hy_stride` floats each, layer
/// after layer; the activations past the gates (`act2`).
struct Cells<'a> {
    c: &'a Cfg,
    algo: u32,
    batches: &'a [usize],
    /// cx and dcy ([layers * dirs, batch0, hidden]), empty when not given.
    cx: &'a [f32],
    dcy: &'a [f32],
}

impl Cells<'_> {
    fn rows(&self) -> usize {
        self.batches.iter().sum()
    }

    fn hy_stride(&self) -> usize {
        let scale = match self.c.mode {
            miopenLSTM => 6,
            miopenGRU => 4,
            _ => 1,
        };
        self.c.hidden * self.c.dirs() * scale
    }

    /// The packed row of step `t`'s sample `b`.
    fn row(&self, t: usize, b: usize) -> usize {
        self.batches[..t].iter().sum::<usize>() + b
    }

    /// The row whose cell an LSTM step takes as its previous one in direction `ri` (the kernel's branches): the
    /// step before in that direction, where the sample is there.
    fn prev(&self, t: usize, b: usize, ri: usize) -> Option<usize> {
        let seq = self.batches.len();
        if ri == 0 {
            (t > 0).then(|| self.row(t - 1, b))
        } else {
            (t + 1 < seq && b < self.batches[t + 1]).then(|| self.row(t + 1, b))
        }
    }

    /// The row whose step takes this one's cell as its previous one.
    fn next(&self, t: usize, b: usize, ri: usize) -> Option<usize> {
        let seq = self.batches.len();
        if ri == 0 {
            (t + 1 < seq && b < self.batches[t + 1]).then(|| self.row(t + 1, b))
        } else {
            (t > 0).then(|| self.row(t - 1, b))
        }
    }

    /// The element of cx and dcy of (layer, direction, sample, unit).
    fn state(&self, v: &[f32], li: usize, ri: usize, b: usize, k: usize) -> Option<f32> {
        let (h, b0) = (self.c.hidden, self.batches[0]);
        (!v.is_empty()).then(|| v[((li * self.c.dirs() + ri) * b0 + b) * h + k])
    }

    /// Checks the training reserve `rs` and, for the default LSTM, the backward-data workspace `ws` bit for bit:
    /// MIOpenNeuron's activations (ReLU and tanh RNNs, GRU gates, the fundamental LSTM's gates and cell) and
    /// LSTMFwdHidUpdate's and LSTMBwdHidUpdate's outputs.
    fn check(&self, rs: &[f32], ws: &[f32], what: &str) {
        let (h, bi, layers, rows) = (self.c.hidden, self.c.dirs(), self.c.layers, self.rows());
        let hs = self.hy_stride();
        let act2 = layers * rows * hs;
        let what = format!("element-wise {what}");
        let tanh = ocml::tanhf;
        let relu = |x: f32| x * if x > 0.0 { 1.0 } else { 0.0 };
        match self.c.mode {
            miopenRNNRELU | miopenRNNTANH => {
                let f = if self.c.mode == miopenRNNRELU { relu } else { tanh };
                for i in 0..act2 {
                    same(&what, i, rs[act2 + i], f(rs[i]));
                }
            }
            miopenGRU => {
                for r in 0..layers * rows {
                    for ri in 0..bi {
                        for k in 0..3 * h {
                            let i = r * hs + ri * 3 * h + k;
                            same(&what, i, rs[act2 + i], if k < 2 * h { sig32(rs[i]) } else { tanh(rs[i]) });
                        }
                    }
                }
            }
            _ if self.algo != miopenRNNdefault => {
                for r in 0..layers * rows {
                    for ri in 0..bi {
                        for k in 0..4 * h {
                            let i = r * hs + ri * 4 * h + k;
                            same(&what, i, rs[act2 + i], if k < 3 * h { sig32(rs[i]) } else { tanh(rs[i]) });
                        }
                        for k in 0..h {
                            let i = r * hs + bi * 4 * h + ri * h + k;
                            same(&what, i, rs[act2 + i], tanh(rs[i]));
                        }
                    }
                }
            }
            _ => self.check_lstm(rs, ws, &what),
        }
    }

    /// LSTMFwdHidUpdate's (activated gates in place, the cell, tanh of the cell past the gates, the hidden state)
    /// and LSTMBwdHidUpdate's outputs.
    fn check_lstm(&self, rs: &[f32], ws: &[f32], what: &str) {
        let (h, bi, rows) = (self.c.hidden, self.c.dirs(), self.rows());
        let hs = self.hy_stride();
        let act2 = self.c.layers * rows * hs;
        let tanh = ocml::tanhf;
        let dtanh = |dy: f32, y: f32| dy * (1.0 - y * y);
        let dsig = |dy: f32, y: f32| dy * y * (1.0 - y);
        for li in 0..self.c.layers {
            for (t, &n) in self.batches.iter().enumerate() {
                for b in 0..n {
                    let row = self.row(t, b);
                    let base = (li * rows + row) * hs;
                    for ri in 0..bi {
                        for k in 0..h {
                            let g = base + ri * 4 * h + k;
                            let (i, f, o, c) = (rs[g], rs[g + h], rs[g + 2 * h], rs[g + 3 * h]);
                            let cell = |r: usize| (li * rows + r) * hs + bi * 4 * h + ri * h + k;
                            let prev = match self.prev(t, b, ri) {
                                Some(p) => Some(rs[cell(p)]),
                                None => self.state(self.cx, li, ri, b, k),
                            };
                            let s = i.mul_add(c, f * prev.unwrap_or(0.0));
                            same(what, cell(row), rs[cell(row)], s);
                            let ac = act2 + (li * rows + row) * bi * h + ri * h + k;
                            let tc = rs[ac];
                            same(what, ac, tc, tanh(s));
                            let hid = base + bi * 5 * h + ri * h + k;
                            same(what, hid, rs[hid], o * tc);

                            // The backward.
                            let dh = ws[hid];
                            let mut dcx = dtanh(dh * o, tc);
                            match self.next(t, b, ri) {
                                Some(nr) => {
                                    let fpre = rs[(li * rows + nr) * hs + ri * 4 * h + h + k];
                                    dcx = ws[cell(nr)].mul_add(fpre, dcx);
                                }
                                None => {
                                    if let Some(d) = self.state(self.dcy, li, ri, b, k) {
                                        dcx += d;
                                    }
                                }
                            }
                            let df = prev.map_or(0.0, |p| p * dcx);
                            let bw = format!("{what} backward");
                            same(&bw, cell(row), ws[cell(row)], dcx);
                            same(&bw, g, ws[g], dsig(c * dcx, i));
                            same(&bw, g + h, ws[g + h], dsig(df, f));
                            same(&bw, g + 2 * h, ws[g + 2 * h], dsig(tc * dh, o));
                            same(&bw, g + 3 * h, ws[g + 3 * h], dtanh(i * dcx, c));
                        }
                    }
                }
            }
        }
    }
}

/// A tensor element in MIOpen's arithmetic of its type: float, or half computed in half.
trait El: Copy + std::fmt::Debug {
    /// `x` rounded to the type, to nearest.
    fn of(x: f32) -> Self;
    fn f(self) -> f32;
    fn mul(self, b: Self) -> Self;
    fn add(self, b: Self) -> Self;
    fn sub(self, b: Self) -> Self;
    /// `self * b + c` rounded once.
    fn fma(self, b: Self, c: Self) -> Self;
    fn bits(self) -> u32;
}

impl El for f32 {
    fn of(x: f32) -> Self {
        x
    }
    fn f(self) -> f32 {
        self
    }
    fn mul(self, b: Self) -> Self {
        self * b
    }
    fn add(self, b: Self) -> Self {
        self + b
    }
    fn sub(self, b: Self) -> Self {
        self - b
    }
    fn fma(self, b: Self, c: Self) -> Self {
        self.mul_add(b, c)
    }
    fn bits(self) -> u32 {
        self.to_bits()
    }
}

/// A half, as its bits.
#[derive(Clone, Copy, Debug)]
struct H(u16);

impl El for H {
    fn of(x: f32) -> Self {
        H(ocml::f2h(x))
    }
    fn f(self) -> f32 {
        ocml::h2f(self.0)
    }
    fn mul(self, b: Self) -> Self {
        H(ocml::hfma(self.0, b.0, 0x8000))
    }
    fn add(self, b: Self) -> Self {
        H(ocml::hfma(self.0, 0x3c00, b.0))
    }
    fn sub(self, b: Self) -> Self {
        H(ocml::hfma(b.0, 0xbc00, self.0))
    }
    fn fma(self, b: Self, c: Self) -> Self {
        H(ocml::hfma(self.0, b.0, c.0))
    }
    fn bits(self) -> u32 {
        u32::from(self.0)
    }
}

/// Elements of type `T` from float values exact in `T`.
fn els<T: El>(v: &[f32]) -> Vec<T> {
    v.iter().map(|&x| T::of(x)).collect()
}

#[track_caller]
fn same_el<T: El>(what: &str, at: usize, got: T, want: T) {
    assert_eq!(got.bits(), want.bits(), "{what} [{at}]: got {got:?} ({}), want {want:?} ({})", got.f(), want.f());
}

/// Op2dTensorLite's element (MIOpenTensorKernels.cl:710-800): `op(a alpha0, b alpha1)` (miopenAdd or miopenMul, a
/// function: nothing fused) added to 0 when beta is 0, else to `c beta`.
fn lite<T: El>(mul: bool, (a, alpha0): (T, f32), (b, alpha1): (T, f32), c: Option<(T, f32)>) -> T {
    let (x, y) = (a.mul(T::of(alpha0)), b.mul(T::of(alpha1)));
    let v = if mul { x.mul(y) } else { x.add(y) };
    match c {
        Some((c, beta)) => c.mul(T::of(beta)).add(v),
        None => T::of(0.0).add(v),
    }
}

/// The OpTensor steps (Op2dTensorLite) of a training forward in the reserve `rs` of the legacy layout: the GRU's
/// hidden state `h = (0 + (c + (-z) c)) + z h_prev` (`src/rnn/fwd.rs` `gru`, `ocl/rnnocl.cpp:3798-4005`), the
/// fundamental LSTM's cell `s = (0 + i g) + f s_prev` and hidden state `0 + o tanh(s)` (`lstm_fundamental`,
/// `:3517-3797`), from the activations the reserve holds; `hx` and `cx` the initial states (empty when not given).
fn check_optensor_fwd<T: El>(c: &Cfg, batches: &[usize], rs: &[T], hx: &[T], cx: &[T], what: &str) {
    let cells = Cells { c, algo: miopenRNNfundamental, batches, cx: &[], dcy: &[] };
    let (h, bi, rows) = (c.hidden, c.dirs(), cells.rows());
    let hs = cells.hy_stride();
    let act2 = c.layers * rows * hs;
    let b0 = batches[0];
    let state = |v: &[T], li: usize, ri: usize, b: usize, k: usize| {
        (!v.is_empty()).then(|| v[((li * bi + ri) * b0 + b) * h + k])
    };
    let what = format!("OpTensor {what}");
    for li in 0..c.layers {
        let at = |r: usize| (li * rows + r) * hs;
        for (t, &n) in batches.iter().enumerate() {
            for b in 0..n {
                let row = cells.row(t, b);
                for ri in 0..bi {
                    let prev = cells.prev(t, b, ri);
                    for k in 0..h {
                        if c.mode == miopenGRU {
                            let g = act2 + at(row) + ri * 3 * h + k;
                            let (z, ca) = (rs[g], rs[g + 2 * h]);
                            let hid = |r: usize| at(r) + bi * 3 * h + ri * h + k;
                            let t1 = lite(true, (z, -1.0), (ca, 1.0), None);
                            let t2 = lite(false, (ca, 1.0), (t1, 1.0), None);
                            let hp = prev.map(|p| rs[hid(p)]).or_else(|| state(hx, li, ri, b, k));
                            let want = hp.map_or(t2, |hp| lite(true, (z, 1.0), (hp, 1.0), Some((t2, 1.0))));
                            same_el(&what, hid(row), rs[hid(row)], want);
                        } else {
                            let g = act2 + at(row) + ri * 4 * h + k;
                            let (i, f, o, gc) = (rs[g], rs[g + h], rs[g + 2 * h], rs[g + 3 * h]);
                            let cell = |r: usize| at(r) + bi * 4 * h + ri * h + k;
                            let mut s = lite(true, (i, 1.0), (gc, 1.0), Some((T::of(0.0), 1.0)));
                            if let Some(p) = prev.map(|p| rs[cell(p)]).or_else(|| state(cx, li, ri, b, k)) {
                                s = lite(true, (f, 1.0), (p, 1.0), Some((s, 1.0)));
                            }
                            same_el(&what, cell(row), rs[cell(row)], s);
                            let hid = at(row) + bi * 5 * h + ri * h + k;
                            let want = lite(true, (o, 1.0), (rs[act2 + cell(row)], 1.0), Some((T::of(0.0), 1.0)));
                            same_el(&what, hid, rs[hid], want);
                        }
                    }
                }
            }
        }
    }
}

/// MIOpenNeuron's tanh and sigmoid derivatives in `T` (alpha and beta 1, activation_functions.h:318, :337):
/// `dy (1 - y y / 1)` and `dy y (1 - y)`.
fn dtanh_el<T: El>(dy: T, y: T) -> T {
    dy.mul(T::of(1.0)).mul(T::of(1.0).sub(y.mul(y)))
}

fn dsig_el<T: El>(dy: T, y: T) -> T {
    dy.mul(y).mul(T::of(1.0).sub(y))
}

/// The OpTensor steps (Op2dTensorLite) of a backward data, from the hidden-state gradients `dh` it leaves in the
/// workspace `ws`, the training forward's reserve `rs` and the reserve `rs_bwd` it leaves (`src/rnn/bwd.rs`,
/// `ocl/rnnocl.cpp:4874-5400`), each step's output as the workspace or reserve keeps it:
/// - the fundamental LSTM's cell gradient `dc = tanh'(0 + dh o) + dcy` (no later step; `0 + (dcy + .)`) or
///   `+ dc_next f_next` (`. 1 + (dc_next f_next)`), and the gates' `0 + dc c~`, `0 + dc s_prev` (s_prev the previous
///   cell or cx), `0 + dh tanh(s)`, `0 + dc i` through the sigmoid's and tanh's derivatives;
/// - the GRU's `dc~ = tanh'(0 + (dh + (0 + dh (-z))))`, `dr = sigmoid'(0 + dc~ (W_c h + b_c))`, the reserve's
///   `0 + dc~ r`, and `dz = sigmoid'((0 + h_prev dh) 1 + (-c~) dh)` (h_prev the previous hidden state or hx).
///
/// The gates without a previous state and no initial one are not checked (no step writes them).
fn check_optensor_bwd<T: El>(
    c: &Cfg,
    batches: &[usize],
    (rs, rs_bwd, ws): (&[T], &[T], &[T]),
    st: [&[T]; 3],
    what: &str,
) {
    let [hx, cx, dcy] = st;
    let cells = Cells { c, algo: miopenRNNfundamental, batches, cx: &[], dcy: &[] };
    let (h, bi, rows) = (c.hidden, c.dirs(), cells.rows());
    let hs = cells.hy_stride();
    let act2 = c.layers * rows * hs;
    let b0 = batches[0];
    let state = |v: &[T], li: usize, ri: usize, b: usize, k: usize| {
        (!v.is_empty()).then(|| v[((li * bi + ri) * b0 + b) * h + k])
    };
    let what = format!("backward OpTensor {what}");
    let mul = |a: T, b: T| lite(true, (a, 1.0), (b, 1.0), None);
    for li in 0..c.layers {
        let at = |r: usize| (li * rows + r) * hs;
        for (t, &n) in batches.iter().enumerate() {
            for b in 0..n {
                let row = cells.row(t, b);
                for ri in 0..bi {
                    let (prev, next) = (cells.prev(t, b, ri), cells.next(t, b, ri));
                    for k in 0..h {
                        if c.mode == miopenGRU {
                            let g = at(row) + ri * 3 * h + k;
                            let (z, r, ca) = (rs[act2 + g], rs[act2 + g + h], rs[act2 + g + 2 * h]);
                            let hid = |r: usize| at(r) + bi * 3 * h + ri * h + k;
                            let dh = ws[hid(row)];
                            let t1 = lite(true, (dh, 1.0), (z, -1.0), None);
                            let dc = dtanh_el(lite(false, (dh, 1.0), (t1, 1.0), None), ca);
                            same_el(&what, g + 2 * h, ws[g + 2 * h], dc);
                            same_el(&what, g + h, ws[g + h], dsig_el(mul(dc, rs[act2 + hid(row)]), r));
                            same_el(&what, act2 + hid(row), rs_bwd[act2 + hid(row)], mul(dc, r));
                            if let Some(hp) = prev.map(|p| rs[hid(p)]).or_else(|| state(hx, li, ri, b, k)) {
                                let dz = lite(true, (ca, -1.0), (dh, 1.0), Some((mul(hp, dh), 1.0)));
                                same_el(&what, g, ws[g], dsig_el(dz, z));
                            }
                        } else {
                            let g = at(row) + ri * 4 * h + k;
                            let gate = |r: usize, q: usize| rs[act2 + at(r) + ri * 4 * h + q * h + k];
                            let (i, f, o, gc) = (gate(row, 0), gate(row, 1), gate(row, 2), gate(row, 3));
                            let cell = |r: usize| at(r) + bi * 4 * h + ri * h + k;
                            let dh = ws[at(row) + bi * 5 * h + ri * h + k];
                            let tc = rs[act2 + cell(row)];
                            let mut dc = dtanh_el(mul(dh, o), tc);
                            match next {
                                Some(nr) => dc = lite(true, (ws[cell(nr)], 1.0), (gate(nr, 1), 1.0), Some((dc, 1.0))),
                                None => {
                                    if let Some(d) = state(dcy, li, ri, b, k) {
                                        dc = lite(false, (d, 1.0), (dc, 1.0), None);
                                    }
                                }
                            }
                            same_el(&what, cell(row), ws[cell(row)], dc);
                            if let Some(p) = prev.map(|p| rs[cell(p)]).or_else(|| state(cx, li, ri, b, k)) {
                                same_el(&what, g + h, ws[g + h], dsig_el(mul(dc, p), f));
                            }
                            same_el(&what, g, ws[g], dsig_el(mul(dc, gc), i));
                            same_el(&what, g + 2 * h, ws[g + 2 * h], dsig_el(mul(dh, tc), o));
                            same_el(&what, g + 3 * h, ws[g + 3 * h], dtanh_el(mul(dc, i), gc));
                        }
                    }
                }
            }
        }
    }
}

/// The method `crate::reduce` picks for `len` rows into `inv > 1` outputs (`method`, reducetensor.cpp:57-201): 1
/// thread-wise up to 64 rows, 2 wavefront-wise up to 256, 3 block-wise up to 1024, 4 multiblock past it.
fn reduce_method(len: usize) -> u32 {
    match len {
        0..=64 => 1,
        65..=256 => 2,
        257..=1024 => 3,
        _ => 4,
    }
}

/// `binop_with_nan_check` of the add reduction, NaN propagated.
fn red_add(acc: f32, v: f32) -> f32 {
    if v.is_nan() { v } else { acc + v }
}

/// One output's fold in float over `f(k)` for `k < len` (0 past it) by `method` (`kernels/ops_reduce.cu`): 1 a
/// thread's sequential fold in steps of 8; 2 a 64-lane wavefront, each lane folding 2 of every 128 rows, its
/// results' halving tree (lanes `l` and `l + s`, s = 32 ... 1) added in turn; 3 a 256-thread block, each thread
/// folding 2 of every 512 rows (its own and the one 256 past it), the halving tree (s = 128 ... 1) added in turn,
/// over `blocks` blocks of 256 rows from `start`.
fn red_fold(method: u32, f: &dyn Fn(usize) -> f32, len: usize, (start, blocks): (usize, usize)) -> f32 {
    let at = |k: usize| if k < len { f(k) } else { 0.0 };
    let tree = |mut b: Vec<f32>| {
        let mut s = b.len() / 2;
        while s > 0 {
            for l in 0..s {
                b[l] = red_add(b[l], b[l + s]);
            }
            s /= 2;
        }
        b[0]
    };
    match method {
        1 => (0..len.div_ceil(8) * 8).fold(0.0, |a, k| red_add(a, at(k))),
        2 => (0..len).step_by(128).fold(0.0, |a, base| {
            let lanes = (0..64).map(|l| red_add(red_add(0.0, at(base + 2 * l)), at(base + 2 * l + 1))).collect();
            red_add(a, tree(lanes))
        }),
        _ => (0..blocks).step_by(2).fold(0.0, |a, rb| {
            let base = start + rb * 256;
            let nb = if rb + 2 < blocks { 2 } else { blocks - rb };
            let threads = (0..256).map(|t| (0..nb).fold(0.0, |l, q| red_add(l, at(base + q * 256 + t)))).collect();
            red_add(a, tree(threads))
        }),
    }
}

/// `dst + alpha 1 * sum_k f(k)` as `crate::reduce::reduce_tensor` computes the add reduction of `len` rows (more
/// than one output, float compute, NaN propagated, alpha and beta 1) for one output: the fold of
/// `reduce_method(len)`; the multiblock's `min(ceil(len / 1024), 32)` groups of `ceil(ceil(len / groups) / 512) *
/// 512` rows folded block-wise, each partial stored as `T`, then folded thread-wise (16 groups or fewer) or
/// wavefront-wise; the sum rounded to `T` and fused with `dst * 1`.
fn reduce_rows<T: El>(len: usize, f: &dyn Fn(usize) -> f32, dst: T) -> T {
    let acc = match reduce_method(len) {
        4 => {
            let groups = len.div_ceil(1024).min(32);
            let rspb = len.div_ceil(groups).div_ceil(512) * 512;
            let partials: Vec<f32> =
                (0..groups).map(|g| T::of(red_fold(3, f, len, (g * rspb, rspb / 256))).f()).collect();
            let second = if groups <= 16 { 1 } else { 2 };
            red_fold(second, &|g| partials[g], groups, (0, 0))
        }
        m => red_fold(m, f, len, (0, len.div_ceil(256))),
    };
    dst.fma(T::of(1.0), T::of(acc))
}

/// The bias gradients of a backward weights call (`src/rnn/bwd.rs`, `ocl/rnnocl.cpp:6180-6380`) from the
/// workspace `ws` and the reserve `rs` the backward data leaves, against `dw`: the input bias the sum of the layer's rows
/// (ReducAddBias of `MIOPEN_RNNWRW_REDUCTION` 1: an add ReduceTensor in float, NaN propagated, alpha and beta 1 onto
/// the zeroed dw in `reduce_rows`'s order;
/// of 0: the squashed OpTensor's sequential sum; of 2 and 3 rocBLAS's, taken as given), or the one row; the hidden
/// bias its copy, the GRU's (but the modular LSTM solver's, `all_bias`) the squashed OpTensor over the rows with the
/// c gate's feedback copied in (Op2dTensorSquash: `c += a + b[r]` from 0, `a` the zeroed dw), with or without an
/// initial state (MIOpen's legacy code sums only rows with a previous step without one).
fn check_bias_grads<T: El>(c: &Cfg, batches: &[usize], ws: &[T], rs: &[T], dw: &[T], all_bias: bool, what: &str) {
    let cells = Cells { c, algo: miopenRNNdefault, batches, cx: &[], dcy: &[] };
    let (h, bi, rows, layers) = (c.hidden, c.dirs(), cells.rows(), c.layers);
    let hs = cells.hy_stride();
    let wei_len = h * c.gates();
    let wei_stride = wei_len * bi;
    let act2 = layers * rows * hs;
    let what = format!("bias gradient {what}");
    let biases = dw.len() - 2 * layers * wei_stride;
    let zero = T::of(0.0);
    let mut ws = ws.to_vec();
    for li in 0..layers {
        let hid_shift = li * rows * hs;
        let wsr = |ws: &[T], r: usize, k: usize| ws[hid_shift + r * hs + k];
        let (b1, b2) = (biases + li * 2 * wei_stride, biases + li * 2 * wei_stride + wei_stride);
        let mut want = vec![zero; 2 * wei_stride];
        let algo = reduction_algo();
        for k in 0..wei_stride {
            want[k] = if rows == 1 {
                wsr(&ws, 0, k)
            } else if algo == 0 {
                (0..rows).fold(zero, |v, r| v.add(wsr(&ws, r, k).fma(T::of(1.0), zero)))
            } else if algo != 1 {
                // rocBLAS's sums (`reduction_algos`): the CPU port checks them.
                dw[b1 + k]
            } else {
                reduce_rows(rows, &|r| wsr(&ws, r, k).f(), zero)
            };
        }
        if c.mode == miopenGRU {
            for r in 0..rows {
                for ri in 0..bi {
                    for k in 0..h {
                        let src = act2 + hid_shift + r * hs + bi * 3 * h + ri * h + k;
                        ws[hid_shift + r * hs + 2 * h + ri * wei_len + k] = rs[src];
                    }
                }
            }
        }
        for k in 0..wei_stride {
            want[wei_stride + k] = if c.mode == miopenGRU && !all_bias {
                let a = zero.mul(T::of(1.0));
                (0..rows).fold(zero, |v, r| v.add(wsr(&ws, r, k).fma(T::of(1.0), a)))
            } else {
                want[k]
            };
        }
        for k in 0..wei_stride {
            same_el(&what, b1 + k, dw[b1 + k], want[k]);
            same_el(&what, b2 + k, dw[b2 + k], want[wei_stride + k]);
        }
    }
}

#[track_caller]
fn same_bits(what: &str, got: &[f32], want: &[f32]) {
    assert_eq!(got.len(), want.len(), "{what}: lengths");
    if let Some(i) = (0..got.len()).find(|&i| got[i].to_bits() != want[i].to_bits()) {
        panic!("{what} [{i}]: got {}, want {} (CPU port, rocBLAS GEMMs)", got[i], want[i]);
    }
}

/// The inputs of one float legacy-API case, x, dy and dx packed by step.
struct Case<'a> {
    c: &'a Cfg,
    algo: u32,
    batches: &'a [usize],
    rate: f32,
    x: &'a [f32],
    w: &'a [f32],
    hx: &'a [f32],
    cx: &'a [f32],
    dy: &'a [f32],
    dhy: &'a [f32],
    dcy: &'a [f32],
}

/// `MIOPEN_RNNWRW_REDUCTION` (1 when unset).
fn reduction_algo() -> u64 {
    std::env::var("MIOPEN_RNNWRW_REDUCTION").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(1)
}

/// Whether `var` is set true (`env::enabled`), or set false (`env::disabled`).
fn env_on(var: &str) -> bool {
    std::env::var(var).is_ok_and(|v| v == "1")
}

fn env_off(var: &str) -> bool {
    std::env::var(var).is_ok_and(|v| v == "0")
}

/// MIOpen's solver choice for a float legacy-API case (`ocl/rnnocl.cpp`, `rnn/selector.cpp`) under the process's
/// variables.
struct Choice {
    /// `RNNForwardMS` for inference and for training.
    ms_inference: bool,
    ms_training: bool,
    /// The modular LSTM solvers for training and backward, their dynamic variants, the multi-stream backward data.
    modular: bool,
    dynamic: bool,
    ms_backward: bool,
}

fn choice(c: &Cfg, algo: u32, steps: usize, rate: f32) -> Choice {
    let lstm_uni = c.mode == miopenLSTM && !c.bi && !c.skip;
    let fast = |var: &str| env_on(var) || (steps >= 32 && !env_off(var));
    let ms = lstm_uni && algo == miopenRNNdefault && c.layers > 1 && fast("MIOPEN_RNNFWD_EXP");
    let modular = lstm_uni && rate == 0.0 && (algo == miopenRNNdefault || algo == miopenRNNroundedDynamic);
    let dynamic = modular
        && (algo == miopenRNNroundedDynamic || (algo == miopenRNNdefault && env_on("MIOPEN_RNN_DYNAMIC_FORCE")));
    Choice {
        ms_inference: ms,
        ms_training: ms && !dynamic && rate == 0.0,
        modular,
        dynamic,
        ms_backward: modular && !dynamic && fast("MIOPEN_RNNBWDMS_EXP"),
    }
}

/// The GPU's outputs bit for bit against the CPU port of the code MIOpen runs (common/rnn_port.rs: MIOpen's order,
/// its element-wise arithmetic, rocBLAS's GEMMs): its legacy code, its modular LSTM solvers (single-stream,
/// multi-stream backward, dynamic) and its multi-stream forward, as `choice` picks them. `y`, `y_inf` and `dx`
/// packed; `ws_at` the elements before the packed body's workspace.
fn check_port(k: &Case, gpu: &Gpu, (y, y_inf, dx): (&[f32], &[f32], &[f32]), ws_at: usize, what: &str) {
    use rnn_port::*;
    let c = k.c;
    let lstm = c.mode == miopenLSTM;
    let ch = choice(c, k.algo, k.batches.len(), k.rate);
    let (ws_scale, n_hidden) = match c.mode {
        miopenLSTM => (6, 4),
        miopenGRU => (4, 3),
        _ => (1, 1),
    };
    let rows: usize = k.batches.iter().sum();
    let s = Shape {
        in_n: k.batches.to_vec(),
        batch_n: rows,
        hy_d: c.layers * c.dirs(),
        hy_n: k.batches[0],
        hy_h: c.hidden,
        bi: c.dirs(),
        in_h: if c.skip { 0 } else { c.input },
        in_stride: c.input,
        ws_scale,
        n_hidden,
        skip: c.skip,
        layers: c.layers,
        dropout: (k.rate != 0.0).then_some((k.rate, 7)),
    };
    let net = Net { mode: c.mode, algo: k.algo, layers: c.layers, bias: c.bias };
    let lay = Lay::new(c.hidden, c.input, c.layers, k.batches.to_vec(), k.batches[0], c.bias);
    let virt =
        Lay::new(c.hidden, c.input, c.layers, vec![k.batches[0]; rounded_len(k.batches.len())], k.batches[0], c.bias);
    let (mlay, real) = if ch.dynamic { (&virt, Some(k.batches)) } else { (&lay, None) };
    let d = Sim::new();
    let hn = c.layers * c.dirs() * k.batches[0] * c.hidden;
    let width = rows * c.hidden * c.dirs();
    let (x, w, hx, cx) = (d.buf(k.x.to_vec()), d.buf(k.w.to_vec()), d.opt(k.hx), d.opt(k.cx));
    let ws_len = gpu.ws_bwd.len() / 4 - ws_at;
    let what = format!("port {what}");
    let ws = d.buf(vec![0.0; ws_len]);
    let yb = d.buf(vec![0.0; width]);
    if ch.ms_inference {
        let a = MFwd { x, hx, cx, w, y: yb, hy: 0, cy: 0, ws: 0, rs: 0 };
        ms_forward(&d, &lay, &a, ws, ws_len, false).unwrap();
    } else {
        let f = Fwd { s: &s, training: false, x, hx, cx, w, y: yb, hy: 0, cy: 0, rs: ws, rs_elems: ws_len };
        forward(&d, &net, &f).unwrap();
    }
    same_bits(&format!("y inference {what}"), y_inf, &d.get(yb));
    // The reserve's bytes: the dropout masks end it.
    let rs_len = gpu.rs.len().div_ceil(4);
    let (rs, yb, hy) = (d.buf(vec![0.0; rs_len]), d.buf(vec![0.0; width]), d.buf(vec![0.0; hn]));
    let cy = if lstm { d.buf(vec![0.0; hn]) } else { 0 };
    let fws = d.buf(vec![0.0; ws_len]);
    let a = MFwd { x, hx, cx, w, y: yb, hy, cy, ws: fws, rs };
    if ch.ms_training {
        ms_forward(&d, &lay, &a, rs, rs_len, true).unwrap();
    } else if ch.modular {
        modular_forward(&d, mlay, &a, real).unwrap();
    } else {
        let f = Fwd { s: &s, training: true, x, hx, cx, w, y: yb, hy, cy, rs, rs_elems: rs_len };
        forward(&d, &net, &f).unwrap();
    }
    assert!(gpu.rs == d.bytes(rs, gpu.rs.len()), "reserve {what}");
    same_bits(&format!("y {what}"), y, &d.get(yb));
    same_bits(&format!("hy {what}"), &gpu.hy, &d.get(hy));
    if lstm {
        same_bits(&format!("cy {what}"), &gpu.cy, &d.get(cy));
    }
    let (dyb, dhy, dcy) = (d.buf(k.dy.to_vec()), d.opt(k.dhy), d.opt(k.dcy));
    let (dxb, dhx) = (d.buf(vec![0.0; rows * c.input]), d.buf(vec![0.0; hn]));
    let dcx = if lstm { d.buf(vec![0.0; hn]) } else { 0 };
    if ch.modular {
        let a = MBwd { dy: dyb, dhy, dcy, cx, w, dx: dxb, dhx, dcx, ws, rs };
        modular_backward_data(&d, mlay, &a, real, ch.ms_backward).unwrap();
    } else {
        let b = BwdData { s: &s, dy: dyb, dhy, dcy, w, hx, cx, dx: dxb, dhx, dcx, ws, ws_elems: ws_len, rs };
        backward_data(&d, &net, &b).unwrap();
    }
    same_bits(&format!("backward data workspace {what}"), &floats(&gpu.ws_bwd)[ws_at..], &d.get(ws));
    assert!(gpu.rs_bwd == d.bytes(rs, gpu.rs.len()), "backward data reserve {what}");
    same_bits(&format!("dx {what}"), dx, &d.get(dxb));
    same_bits(&format!("dhx {what}"), &gpu.dhx, &d.get(dhx));
    if lstm {
        same_bits(&format!("dcx {what}"), &gpu.dcx, &d.get(dcx));
    }
    if gpu.bww != 0 {
        return;
    }
    let dw = d.buf(vec![7.0; gpu.dw.len()]);
    if ch.modular {
        let a = MWei { x, hx, dw, dw_elems: gpu.dw.len(), ws, rs };
        modular_backward_weights(&d, mlay, &a, real).unwrap();
    } else {
        let b = BwdWeights { s: &s, x, hx, dw, dw_elems: gpu.dw.len(), ws, ws_size: ws_len * 4, rs };
        backward_weights(&d, &net, &b).unwrap();
    }
    same_bits(&format!("dw {what}"), &gpu.dw, &d.get(dw));
}

/// Runs one configuration through the legacy API and checks every output against the reference.
fn check_legacy(h: miopenHandle_t, c: Cfg, batches: &[usize], with_state: bool, padded: bool) {
    check_full(h, c, batches, with_state, padded, 0.0, miopenRNNdefault);
}

/// `check_legacy` with dropout of `rate` between layers (seed 7) and the algorithm `algo`: training and inference
/// against the reference with MIOpen's biases, the masks in the reserve at MIOpen's offsets against the CPU model.
fn check_full(h: miopenHandle_t, c: Cfg, batches: &[usize], with_state: bool, padded: bool, rate: f32, algo: u32) {
    let states_size = 16384 * 40;
    let (states, dd) = if rate != 0.0 {
        let states = zeros::<u8>(states_size);
        let mut dd = null_mut();
        ok(unsafe { miopenCreateDropoutDescriptor(&mut dd) });
        let rng = miopenRNGType_t::MIOPEN_RNG_PSEUDO_XORWOW;
        ok(unsafe { miopenSetDropoutDescriptor(dd, h, rate, states, states_size, 7, false, false, rng) });
        (states, dd)
    } else {
        (null_mut(), null_mut())
    };
    let desc = c.desc_with(miopenFloat, dd, algo);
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
    let width = rows * c.hidden * c.dirs();
    let masks = if rate != 0.0 { rnn_masks(7, rate, width) } else { vec![] };
    let scale = 1.0 / (1.0 - rate as f64);
    let train = Opts { drop: masks.iter().map(|&m| m as f64 * scale).collect() };
    let infer = Opts::default();
    let r = reference(&c, &lay, &w, batches, &x, &hx, &cx, &train);
    let ri = reference(&c, &lay, &w, batches, &x, &hx, &cx, &infer);
    let (xg, gy) = if padded {
        (unpack(&x, batches, c.input, 0.0), unpack(&g.0, batches, c.hidden * c.dirs(), 0.0))
    } else {
        (x.clone(), g.0.clone())
    };
    let gpu = run_legacy(
        h,
        &c,
        desc,
        miopenFloat,
        batches,
        lay.total,
        &f32s(&xg),
        &f32s(&w),
        &f32s(&hx),
        &f32s(if lstm { &cx } else { &[] }),
        &(f32s(&gy), f32s(&g.1), f32s(&g.2)),
        padded,
    );
    let (y, y_inf, dx) = if padded {
        let w = c.hidden * c.dirs();
        (pack(&as64(&gpu.y), batches, w), pack(&as64(&gpu.y_inf), batches, w), pack(&as64(&gpu.dx), batches, c.input))
    } else {
        (as64(&gpu.y), as64(&gpu.y_inf), as64(&gpu.dx))
    };
    let what = format!("{c:?} batches {batches:?} state {with_state} padded {padded} dropout {rate} algo {algo}");
    let ch = choice(&c, algo, batches.len(), rate);
    // The modular solver's bias reduction works under every `MIOPEN_RNNWRW_REDUCTION` (zlocm's fix).
    assert_eq!(gpu.bww, 0, "backward weights {what}");
    let tol = 2e-4;
    near(&format!("y {what}"), &f32s(&y), &r.0, tol);
    near(&format!("y inference {what}"), &f32s(&y_inf), &ri.0, tol);
    // RNNForwardMS's spiral dispatch writes layer 0's hy and cy of one step too (zlocm's fix; MIOpen's never does).
    let (want_hy, want_cy) = (r.1.clone(), r.2.clone());
    near(&format!("hy {what}"), &gpu.hy, &want_hy, tol);
    if lstm {
        near(&format!("cy {what}"), &gpu.cy, &want_cy, tol);
    }
    if rate != 0.0 {
        // The masks follow the dropout outputs of every layer but the last (`ocl/rnnocl.cpp:3032`): after the gates
        // and cells of the default LSTM, else after both halves of the reserve.
        let (ws_scale, bi) = (
            match c.mode {
                miopenLSTM => 6,
                miopenGRU => 4,
                _ => 1,
            },
            c.dirs(),
        );
        let h2 = c.layers * rows * c.hidden * bi * ws_scale;
        let start = if lstm && algo == miopenRNNdefault { h2 + c.layers * rows * c.hidden * bi } else { 2 * h2 };
        let mask_at = (start + (c.layers - 1) * width) * 4;
        for li in 1..c.layers {
            assert_eq!(gpu.rs[mask_at + (li - 1) * width..][..width], masks[..], "masks of layer {li} {what}");
        }
    }
    let cx32 = f32s(if lstm { &cx } else { &[] });
    let dcy = if lstm { f32s(&g.2) } else { vec![] };
    let ws_at = if padded { rows * (c.input + c.hidden * c.dirs()) } else { 0 };
    let (x32, w32, hx32, dy32, dhy32) = (f32s(&x), f32s(&w), f32s(&hx), f32s(&g.0), f32s(&g.1));
    let case =
        Case { c: &c, algo, batches, rate, x: &x32, w: &w32, hx: &hx32, cx: &cx32, dy: &dy32, dhy: &dhy32, dcy: &dcy };
    check_port(&case, &gpu, (&f32s(&y), &f32s(&y_inf), &f32s(&dx)), ws_at, &what);
    let cells = Cells { c: &c, algo, batches, cx: &cx32, dcy: &dcy };
    // The padded API's backward packs dy and dx at the front of the workspace (`src/rnn/run.rs`).
    let rs = floats(&gpu.rs);
    let ws_bwd = floats(&gpu.ws_bwd);
    // The dynamic solvers lay out the steps of the rounded-up virtual length; the CPU port checks them.
    if !ch.dynamic {
        cells.check(&rs, &ws_bwd[ws_at..], &what);
        if c.mode == miopenGRU || (lstm && algo == miopenRNNfundamental) {
            check_optensor_fwd(&c, batches, &rs, &f32s(&hx), &cx32, &what);
            let steps = (&rs[..], &floats(&gpu.rs_bwd)[..], &ws_bwd[ws_at..]);
            check_optensor_bwd(&c, batches, steps, [&f32s(&hx), &cx32, &dcy], &what);
        }
        if c.bias {
            let gw = &floats(&gpu.rs_bwd);
            check_bias_grads(&c, batches, &ws_bwd[ws_at..], gw, &gpu.dw, ch.modular, &what);
        }
    }
    let l = |w: &[f64], x: &[f64], hx: &[f64], cx: &[f64]| {
        loss(&reference(&c, &lay, w, batches, x, hx, cx, &train), &g, lstm)
    };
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
    if !dd.is_null() {
        ok(unsafe { miopenDestroyDropoutDescriptor(dd) });
        free(states);
    }
}

#[test]
fn legacy_forward_and_backward() {
    let Some(h) = handle() else { return };
    for mode in [miopenRNNRELU, miopenRNNTANH, miopenLSTM, miopenGRU] {
        for bi in [false, true] {
            let c = Cfg { mode, hidden: 4, layers: 2, bi, bias: true, skip: false, input: 3 };
            check_legacy(h, c, &[3, 3, 2, 1], true, false);
            // Without hx (a zero initial state): the hidden bias on every row, first steps included (both
            // directions, batches that shrink), where MIOpen's legacy code leaves it out of first steps.
            check_legacy(h, c, &[3, 2, 2, 1], false, false);
            check_legacy(h, c, &[2, 2, 2], false, false);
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
fn algorithms() {
    let Some(h) = handle() else { return };
    // The fundamental algorithm's LSTM: OpTensor and activation steps instead of the LSTM kernel, no modular solver.
    for bi in [false, true] {
        let c = Cfg { mode: miopenLSTM, hidden: 3, layers: 2, bi, bias: true, skip: false, input: 4 };
        for state in [true, false] {
            check_full(h, c, &[3, 2, 2, 1], state, false, 0.0, miopenRNNfundamental);
        }
    }
    // The rounded-dynamic algorithm trains the unidirectional linear LSTM (MIOpen's modular solver) and infers with
    // the legacy code: every bias on every row in both.
    let c = Cfg { mode: miopenLSTM, hidden: 3, layers: 2, bi: false, bias: true, skip: false, input: 4 };
    for state in [true, false] {
        check_full(h, c, &[3, 3, 2, 1, 1], state, false, 0.0, miopenRNNroundedDynamic);
    }
    // The multi-stream forward MIOpen picks to infer a default-algorithm unidirectional multi-layer LSTM of 32 steps or
    // more adds both biases everywhere, as training's modular solver does.
    let c = Cfg { mode: miopenLSTM, hidden: 2, layers: 2, bi: false, bias: true, skip: false, input: 2 };
    let mut batches = vec![2usize; 20];
    batches.extend([1usize; 12]);
    check_legacy(h, c, &batches, false, false);
    check_legacy(h, c, &batches[..31], false, false);
    ok(unsafe { miopenDestroy(h) });
}

/// In a child run (`ZLOCM_RNN_REDUCTION` set, `MIOPEN_RNNWRW_REDUCTION` as the parent gives it): legacy-code
/// networks with biases over several rows, every output against the reference and bit for bit against the CPU port,
/// whose bias reduction follows the same variable.
#[test]
fn reduction_child() {
    if std::env::var_os("ZLOCM_RNN_REDUCTION").is_none() {
        return;
    }
    let Some(h) = handle() else { return };
    for (mode, bi) in [(miopenGRU, true), (miopenRNNTANH, false), (miopenLSTM, true), (miopenLSTM, false)] {
        let c = Cfg { mode, hidden: 4, layers: 2, bi, bias: true, skip: false, input: 3 };
        check_legacy(h, c, &[3, 3, 2, 1], true, false);
        check_legacy(h, c, &[1], true, false);
    }
    ok(unsafe { miopenDestroy(h) });
}

/// The bias gradient's reductions of `MIOPEN_RNNWRW_REDUCTION` (`ReducAddBias`, `ocl/rnnocl.cpp:89-218`): 0 the
/// squashed OpTensor add, 2 rocBLAS's GEMM of a row of ones by the rows, 3 `rocblas_sgemv`, each in a child run
/// (the variable is read once per process) of `reduction_child`. The modular LSTM solver's own ReducAddBias
/// (`rnn/Solutions/Base/bw_weights_modular.cpp`) reduces as the legacy code's for 0, 2 and 3 (zlocm's fix: MIOpen's
/// fails for 0, OpTensor refusing its 2D non-standard squash, and reduces nothing for 2 and 3).
#[test]
fn reduction_algos() {
    if handle().is_none() {
        return;
    }
    for algo in ["0", "2", "3"] {
        let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
        cmd.args(["reduction_child", "--exact", "--nocapture"]);
        cmd.env("ZLOCM_RNN_REDUCTION", "1").env("MIOPEN_RNNWRW_REDUCTION", algo);
        let out = process::run(&format!("reduction_child {algo}"), cmd);
        assert!(out.contains("1 passed"), "{out}");
    }
}

/// In a child run (`ZLOCM_RNN_NO_GEMM` set, `MIOPEN_GEMM_ENFORCE_BACKEND` 3: no GEMM backend): the modular LSTM
/// solver's training forward fails with the status `CallGemm` gives (MIOpen's ignores it and returns success).
#[test]
fn no_gemm_child() {
    if std::env::var_os("ZLOCM_RNN_NO_GEMM").is_none() {
        return;
    }
    let Some(h) = handle() else { return };
    let c = Cfg { mode: miopenLSTM, hidden: 2, layers: 2, bi: false, bias: true, skip: false, input: 3 };
    let batches = [2usize, 1];
    let desc = c.desc(miopenFloat);
    let xs = step_descs(miopenFloat, &batches, c.input);
    let ys = step_descs(miopenFloat, &batches, c.hidden);
    let hdesc = tensor(miopenFloat, &[c.layers, batches[0], c.hidden]);
    let (mut ws_size, mut rs_size, mut w_size) = (0, 0, 0);
    ok(unsafe { miopenGetRNNWorkspaceSize(h, desc, 2, xs.as_ptr(), &mut ws_size) });
    ok(unsafe { miopenGetRNNTrainingReserveSize(h, desc, 2, xs.as_ptr(), &mut rs_size) });
    ok(unsafe { miopenGetRNNParamsSize(h, desc, xs[0], &mut w_size, miopenFloat) });
    let wdesc = tensor(miopenFloat, &[w_size / 4]);
    let (xp, wp, yp) = (zeros::<f32>(3 * c.input), zeros::<u8>(w_size), zeros::<f32>(3 * c.hidden));
    let (ws, rs) = (zeros::<u8>(ws_size), zeros::<u8>(rs_size));
    let st = unsafe {
        miopenRNNForwardTraining(
            h,
            desc,
            2,
            xs.as_ptr(),
            xp,
            hdesc,
            null_mut(),
            hdesc,
            null_mut(),
            wdesc,
            wp,
            ys.as_ptr(),
            yp,
            hdesc,
            null_mut(),
            hdesc,
            null_mut(),
            ws,
            ws_size,
            rs,
            rs_size,
        )
    };
    assert_eq!(st, miopenStatus_t::miopenStatusNotImplemented);
    for p in [xp, wp, yp, ws, rs] {
        free(p);
    }
    ok(unsafe { miopenDestroyRNNDescriptor(desc) });
    ok(unsafe { miopenDestroy(h) });
}

/// `no_gemm_child` in a child run (the variable is read once per process).
#[test]
fn no_gemm() {
    if handle().is_none() {
        return;
    }
    let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
    cmd.args(["no_gemm_child", "--exact", "--nocapture"]);
    cmd.env("ZLOCM_RNN_NO_GEMM", "1").env("MIOPEN_GEMM_ENFORCE_BACKEND", "3");
    let out = process::run("no_gemm_child", cmd);
    assert!(out.contains("1 passed"), "{out}");
}

/// In a child run (`ZLOCM_RNN_MS` set, the solver variables as the parent gives them): unidirectional LSTMs MIOpen
/// gives its multi-stream forward or its modular solvers under those variables, every output against the reference
/// and bit for bit against the CPU port, which picks the solvers by the same variables.
#[test]
fn ms_child() {
    if std::env::var_os("ZLOCM_RNN_MS").is_none() {
        return;
    }
    let Some(h) = handle() else { return };
    for layers in [2, 3] {
        let c = Cfg { mode: miopenLSTM, hidden: 2, layers, bi: false, bias: true, skip: false, input: 3 };
        // 32 steps, 52 rows.
        let mut long = vec![2usize; 20];
        long.extend([1usize; 12]);
        for batches in [&long[..], &[3, 2, 2, 1, 1][..], &[2][..]] {
            for state in [true, false] {
                check_legacy(h, c, batches, state, false);
            }
        }
    }
    ok(unsafe { miopenDestroy(h) });
}

/// MIOpen's solver variables, each set in a child run of `ms_child`: `RNNForwardMS`'s old master-slave dispatch
/// (`MIOPEN_RNNFWD_MS_DISPATCH` 0, also with 2 extra streams), the multi-stream forward and backward for short
/// sequences (`MIOPEN_RNNFWD_EXP`, `MIOPEN_RNNBWDMS_EXP`, `MIOPEN_RNNBWMS_EXP`) and not for long ones, the dynamic
/// solvers for the default algorithm (`MIOPEN_RNN_DYNAMIC_FORCE`), the streams without the reserved ones
/// (`MIOPEN_MS_WA_FIX` 0) and with one extra stream for the backward.
#[test]
fn ms_variables() {
    if handle().is_none() {
        return;
    }
    let runs: [&[(&str, &str)]; 7] = [
        &[("MIOPEN_RNNFWD_MS_DISPATCH", "0")],
        &[("MIOPEN_RNNFWD_MS_DISPATCH", "0"), ("MIOPEN_RNN_MS_STREAM_CNT", "2")],
        &[("MIOPEN_RNNFWD_EXP", "1"), ("MIOPEN_RNNBWDMS_EXP", "1"), ("MIOPEN_RNNBWMS_EXP", "1")],
        &[("MIOPEN_RNNFWD_EXP", "0"), ("MIOPEN_RNNBWDMS_EXP", "0"), ("MIOPEN_RNNBWMS_EXP", "0")],
        &[("MIOPEN_RNN_DYNAMIC_FORCE", "1")],
        &[("MIOPEN_MS_WA_FIX", "0"), ("MIOPEN_RNNFWD_EXP", "1")],
        &[("MIOPEN_RNNFWD_EXP", "0"), ("MIOPEN_RNN_MS_STREAM_CNT", "1"), ("MIOPEN_RNNBWDMS_EXP", "1")],
    ];
    for vars in runs {
        let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
        cmd.args(["ms_child", "--exact", "--nocapture"]).env("ZLOCM_RNN_MS", "1");
        for (k, v) in vars {
            cmd.env(k, v);
        }
        let out = process::run(&format!("ms_child {vars:?}"), cmd);
        assert!(out.contains("1 passed"), "{out}");
    }
}

/// Workspace and reserve sizes, worked by hand from MIOpen's formulas (`rnn.cpp` `GetWorkspaceSize`,
/// `GetReserveSize`, `GetMaxWorkspaceSize`; `ReductionWorkspaceSize`; `RNNLayoutTransformTotalTmpSpace`;
/// `GetTmpSpaceSizeDynamicAlgo`).
#[test]
fn sizes() {
    let Some(h) = handle() else { return };
    let legacy = |c: Cfg, dtype: u32, batches: &[usize], padded: bool, drop: miopenDropoutDescriptor_t, algo: u32| {
        let desc = c.desc_with(dtype, drop, algo);
        if padded {
            ok(unsafe { miopenSetRNNPaddingMode(desc, 1) });
        }
        let xs = step_descs(dtype, batches, c.input);
        let (mut ws, mut rs) = (0, 0);
        ok(unsafe { miopenGetRNNWorkspaceSize(h, desc, batches.len() as i32, xs.as_ptr(), &mut ws) });
        ok(unsafe { miopenGetRNNTrainingReserveSize(h, desc, batches.len() as i32, xs.as_ptr(), &mut rs) });
        ok(unsafe { miopenDestroyRNNDescriptor(desc) });
        (ws, rs)
    };
    let cfg = |mode, hidden, layers, bi, input| Cfg { mode, hidden, layers, bi, bias: true, skip: false, input };
    let none = null_mut();
    // Main workspace workspaceScale * layers * rows * hidden * 4 * dirs, the reduction's 4096 bytes (one block: at
    // most 1024 rows), reserve twice the main (an LSTM of the default algorithm: half, plus layers * rows * hidden).
    let tanh = cfg(miopenRNNTANH, 4, 2, false, 5);
    assert_eq!(legacy(tanh, miopenFloat, &[3, 2, 1], false, none, 0), (192 + 4096, 384));
    let lstm = cfg(miopenLSTM, 3, 2, true, 4);
    assert_eq!(legacy(lstm, miopenFloat, &[2, 2], false, none, 0), (1152 + 4096, 1344));
    // Padded IO: the packed x and y in front.
    assert_eq!(legacy(lstm, miopenFloat, &[2, 2], true, none, 0), (64 + 96 + 1152 + 4096, 1344));
    // The fundamental LSTM keeps both halves of the reserve.
    assert_eq!(legacy(lstm, miopenFloat, &[2, 2], false, none, miopenRNNfundamental).1, 2304);
    // One row: no reduction.
    assert_eq!(legacy(cfg(miopenGRU, 2, 1, false, 3), miopenFloat, &[1], false, none, 0), (32, 64));
    // More than 1024 rows: multi-block reductions of ceil(rows / 256) blocks (one invariant) or invariant *
    // min(ceil(rows / 1024), 32) blocks, one partial sum each (half: 4 more bytes).
    assert_eq!(
        legacy(cfg(miopenRNNTANH, 1, 1, false, 2), miopenFloat, &[1100], false, none, 0),
        (4400 + 20 + 4096, 8800)
    );
    let gru = cfg(miopenGRU, 4, 1, false, 2);
    assert_eq!(legacy(gru, miopenFloat, &[700, 700], false, none, 0), (89600 + 96 + 4096, 179200));
    assert_eq!(legacy(gru, miopenHalf, &[700, 700], false, none, 0), (44800 + 48 + 4100, 89600));
    // Dropout: its outputs (layers - 1) * rows * hidden elements and masks as many bytes, times the directions.
    let states = zeros::<u8>(16384 * 40);
    let mut dd = null_mut();
    ok(unsafe { miopenCreateDropoutDescriptor(&mut dd) });
    let rng = miopenRNGType_t::MIOPEN_RNG_PSEUDO_XORWOW;
    ok(unsafe { miopenSetDropoutDescriptor(dd, h, 0.5, states, 16384 * 40, 7, false, false, rng) });
    assert_eq!(legacy(lstm, miopenFloat, &[2, 2], false, dd, 0), (1152 + 4096, 1464));
    // Rounded dynamic (unidirectional linear LSTM without dropout): 5 steps round to 8, 16 virtual rows; workspace
    // 6 * layers * rows * hidden, the reduction of 4 * hidden over the rows, x and y; reserve 7 * layers * rows * hidden.
    let dynamic = cfg(miopenLSTM, 3, 2, false, 4);
    assert_eq!(legacy(dynamic, miopenFloat, &[2; 5], false, none, 2), (2304 + 4096 + 256 + 192, 2688));
    // Sequence tensors: batch * max_seq rows; layouts other than sequence-major packed add the transform's
    // temporaries (max(2 * hidden states (LSTM: and cells) of 3 (inference 2) copies, twice the larger of x and y)
    // plus x and y).
    let desc = lstm.desc(miopenFloat);
    let lens = [4, 3, 1];
    let temp = |layout: u32, mode: u32| {
        let xd = seq_desc(layout, 4, &lens, 4, None);
        let (mut ws, mut rs) = (0, 0);
        ok(unsafe { miopenGetRNNTempSpaceSizes(h, desc, xd, mode, &mut ws, &mut rs) });
        ok(unsafe { miopenDestroySeqTensorDescriptor(xd) });
        (ws, rs)
    };
    assert_eq!(temp(1, 0), (3456 + 4096, 4032));
    assert_eq!(temp(2, 0), (1344 + 3456 + 4096, 4032));
    assert_eq!(temp(3, 1), (1056 + 3456 + 4096, 0));
    ok(unsafe { miopenDestroyRNNDescriptor(desc) });
    ok(unsafe { miopenDestroyDropoutDescriptor(dd) });
    free(states);
    ok(unsafe { miopenDestroy(h) });
}

#[test]
fn dropout_masks_and_gradients() {
    let Some(h) = handle() else { return };
    for (mode, layers, bi) in
        [(miopenRNNTANH, 2, false), (miopenLSTM, 3, true), (miopenGRU, 2, true), (miopenLSTM, 2, false)]
    {
        let c = Cfg { mode, hidden: 3, layers, bi, bias: true, skip: false, input: 4 };
        for state in [true, false] {
            check_full(h, c, &[3, 2, 2, 1], state, false, 0.5, miopenRNNdefault);
        }
    }
    // The fundamental LSTM's masks follow both halves of its reserve.
    let c = Cfg { mode: miopenLSTM, hidden: 3, layers: 2, bi: true, bias: true, skip: false, input: 4 };
    check_full(h, c, &[2, 2, 1], true, false, 0.25, miopenRNNfundamental);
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

/// The samples longest first, stable (MIOpen's `GetSamplesDescendingOrder`).
fn descending(lens: &[usize]) -> Vec<usize> {
    let mut o: Vec<usize> = (0..lens.len()).collect();
    o.sort_by(|&a, &b| lens[b].cmp(&lens[a]));
    o
}

/// Hidden states `[layers * dirs, batch, hidden]` with the samples in `order`.
fn permute_hidden(v: &[f64], order: &[usize], hidden: usize) -> Vec<f64> {
    let batch = order.len();
    let mut out = vec![0.0; v.len()];
    for l in 0..v.len() / (batch * hidden) {
        for (i, &b) in order.iter().enumerate() {
            out[(l * batch + i) * hidden..][..hidden].copy_from_slice(&v[(l * batch + b) * hidden..][..hidden]);
        }
    }
    out
}

/// The rows of a sequence tensor in `layout` as packed rows of the reference (time-major, samples longest first).
fn to_packed(v: &[f64], layout: u32, max_seq: usize, lens: &[usize], width: usize) -> Vec<f64> {
    let batch = lens.len();
    let mut out = vec![];
    for t in 0..max_seq {
        for b in descending(lens) {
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
    // Unsorted lengths (padded layouts only) run sorted longest first, the hidden states reordered to match: the
    // reference sees the samples in that order.
    for (layout, mode, bi, lens) in [
        (1u32, miopenGRU, true, [4usize, 3, 1]),
        (2, miopenLSTM, false, [4, 3, 1]),
        (3, miopenLSTM, true, [1, 4, 3]),
        (2, miopenRNNRELU, true, [3, 1, 4]),
        (3, miopenGRU, false, [4, 1, 4]),
    ] {
        let order = descending(&lens);
        let batches: Vec<usize> = (0..4).map(|t| lens.iter().filter(|&&l| l > t).count()).collect();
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
        let sorted = |v: &[f64]| permute_hidden(v, &order, c.hidden);
        let sorted32 = |v: &[f32]| f32s(&sorted(&as64(v)));
        let (hxs, cxs) = (sorted(&hx), sorted(&cx));
        let r = reference(&c, &lay, &w, &batches, &xr, &hxs, &cxs, &Opts::default());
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
        let what = format!("{c:?} layout {layout} lengths {lens:?}");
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
        near(&format!("hy {what}"), &sorted32(&peek::<f32>(hyp, hn)), &r.1, 2e-4);
        if mode == miopenLSTM {
            near(&format!("cy {what}"), &sorted32(&peek::<f32>(cyp, hn)), &r.2, 2e-4);
        }
        // Inference into a second buffer gives the same y; bit for bit where it runs the training's code (not the
        // unidirectional LSTM, which trains with the modular solver: its biases go in another order).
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
                rs,
                rs_size,
            )
        });
        let yi = host::<f32>(yi, rows * ywidth);
        if mode == miopenLSTM && !bi {
            near(&format!("y inference {what}"), &yi, &as64(&y), 1e-6);
        } else {
            assert_eq!(yi, y);
        }
        // Backward: gradients of the weighted sum, padding of dy ignored.
        let lstm = mode == miopenLSTM;
        let g = (num::values(r.0.len(), 47), num::values(hn, 53), num::values(hn, 59));
        let gy_tensor: Vec<f64> = if padded {
            let mut v = num::values(rows * ywidth, 61);
            let mut s = 0;
            for t in 0..max_seq {
                for &b in &order {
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
        let gs = (g.0.clone(), sorted(&g.1), sorted(&g.2));
        let l = |w: &[f64], x: &[f64], hx: &[f64], cx: &[f64]| {
            loss(&reference(&c, &lay, w, &batches, x, hx, cx, &Opts::default()), &gs, lstm)
        };
        let dx = host::<f32>(dxp, rows * c.input);
        let dx = if padded { f32s(&to_packed(&as64(&dx), layout, max_seq, &lens, c.input)) } else { dx };
        near(&format!("dx {what}"), &dx, &grad(&xr, |v| l(&w, v, &hxs, &cxs)), 2e-3);
        near(&format!("dhx {what}"), &sorted32(&host::<f32>(dhxp, hn)), &grad(&hxs, |v| l(&w, &xr, v, &cxs)), 2e-3);
        if lstm {
            let dcx = sorted32(&host::<f32>(dcxp, hn));
            near(&format!("dcx {what}"), &dcx, &grad(&cxs, |v| l(&w, &xr, &hxs, v)), 2e-3);
        }
        near(&format!("dw {what}"), &host::<f32>(dwp, lay.total), &grad(&w, |v| l(v, &xr, &hxs, &cxs)), 2e-3);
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
                    rs,
                    rs_size,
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
    let r = reference(&c, &lay, &w, &batches, &x, &hx, &[], &Opts::default());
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
    // LSTMFwdHidUpdate in half, bit for bit: inference leaves the gates' inputs in the workspace (rows packed by
    // step, 6 * 2 * hidden halves each), the cell and hidden state past them; no cx.
    let wsv = peek::<u16>(ws, ws_size / 2);
    let (hh, hs) = (c.hidden, 12 * c.hidden);
    let row = |t: usize, b: usize| batches[..t].iter().sum::<usize>() + b;
    for li in 0..c.layers {
        for (t, &n) in batches.iter().enumerate() {
            for b in 0..n {
                let base = (li * rows + row(t, b)) * hs;
                for ri in 0..2 {
                    let prev = if ri == 0 {
                        (t > 0).then(|| row(t - 1, b))
                    } else {
                        (t + 1 < batches.len() && b < batches[t + 1]).then(|| row(t + 1, b))
                    };
                    for k in 0..hh {
                        let g = base + ri * 4 * hh + k;
                        let (i, f, o, cc) =
                            (sig16(wsv[g]), sig16(wsv[g + hh]), sig16(wsv[g + 2 * hh]), wsv[g + 3 * hh]);
                        let cell = |r: usize| (li * rows + r) * hs + 8 * hh + ri * hh + k;
                        let p = prev.map_or(0, |r| wsv[cell(r)]);
                        let s = ocml::hfma(i, ocml::htanh(cc), hmul(f, p));
                        let at = cell(row(t, b));
                        assert_eq!(wsv[at], s, "half cell [{at}]");
                        let hid = base + 10 * hh + ri * hh + k;
                        assert_eq!(wsv[hid], hmul(o, ocml::htanh(s)), "half hidden [{hid}]");
                    }
                }
            }
        }
    }
    for p in [ws, xp, wp, hxp] {
        free(p);
    }
    ok(unsafe { miopenDestroyRNNDescriptor(desc) });
    ok(unsafe { miopenDestroy(h) });
}

/// The bias gradient's reduction (ReducAddBias's ReduceTensor, `crate::reduce`) past the thread-wise fold, bit for
/// bit in float and half through the RNN's backward weights: a GRU over 100 rows (wavefront-wise), 300 (block-wise),
/// 1200 (multiblock, 2 groups, the second pass thread-wise) and 17000 (multiblock, 17 groups, the second pass
/// wavefront-wise), the method derived from the row count as `crate::reduce` derives it.
#[test]
fn bias_reduction_paths() {
    let Some(h) = handle() else { return };
    // Values exact in half and normal there (`run_legacy` uploads through `num::half`).
    let q = |v: Vec<f64>| -> Vec<f32> {
        v.iter().map(|&x| if x.abs() < 1.0 / 16384.0 { 0.0 } else { ocml::h2f(ocml::f2h(x as f32)) }).collect()
    };
    let halves = |b: &[u8]| -> Vec<H> { b.as_chunks::<2>().0.iter().map(|c| H(u16::from_ne_bytes(*c))).collect() };
    let c = Cfg { mode: miopenGRU, hidden: 2, layers: 2, bi: true, bias: true, skip: false, input: 2 };
    for (step, method) in [(50usize, 2u32), (150, 3), (600, 4), (8500, 4)] {
        let batches = [step, step];
        let rows = 2 * step;
        assert_eq!(reduce_method(rows), method);
        for dtype in [miopenFloat, miopenHalf] {
            let half = dtype == miopenHalf;
            let desc = c.desc(dtype);
            let lay = layout(&c, desc, tensor(dtype, &[step, c.input]), if half { 2 } else { 4 });
            let hn = c.layers * c.dirs() * step * c.hidden;
            let (w, x, hx) = (q(params(&lay, 3)), q(num::values(rows * c.input, 5)), q(num::values(hn, 9)));
            let g = (q(num::values(rows * c.hidden * c.dirs(), 19)), q(num::values(hn, 23)), vec![]);
            let gpu = run_legacy(h, &c, desc, dtype, &batches, lay.total, &x, &w, &hx, &[], &g, false);
            let what = format!("{rows} rows (method {method}) half {half}");
            if half {
                let (ws, rs) = (halves(&gpu.ws_bwd), halves(&gpu.rs_bwd));
                check_bias_grads(&c, &batches, &ws, &rs, &els::<H>(&gpu.dw), false, &what);
            } else {
                let (ws, rs) = (floats(&gpu.ws_bwd), floats(&gpu.rs_bwd));
                check_bias_grads(&c, &batches, &ws, &rs, &gpu.dw, false, &what);
            }
            ok(unsafe { miopenDestroyRNNDescriptor(desc) });
        }
    }
    ok(unsafe { miopenDestroy(h) });
}

/// Half networks' OpTensor steps and bias gradients bit for bit, in half arithmetic: a GRU and the fundamental
/// LSTM, both directions, with and without initial states, trained forward and backward.
#[test]
fn half_optensor_steps() {
    let Some(h) = handle() else { return };
    let batches = [3usize, 3, 2, 1];
    let rows: usize = batches.iter().sum();
    let q = |v: Vec<f64>| -> Vec<f32> { v.iter().map(|&x| num::from_f16(num::half(x as f32))).collect() };
    let halves = |b: &[u8]| -> Vec<H> { b.as_chunks::<2>().0.iter().map(|c| H(u16::from_ne_bytes(*c))).collect() };
    for (mode, algo) in [(miopenGRU, miopenRNNdefault), (miopenLSTM, miopenRNNfundamental)] {
        for state in [true, false] {
            let c = Cfg { mode, hidden: 4, layers: 2, bi: true, bias: true, skip: false, input: 3 };
            let lstm = mode == miopenLSTM;
            let desc = c.desc_with(miopenHalf, null_mut(), algo);
            let lay = layout(&c, desc, tensor(miopenHalf, &[batches[0], c.input]), 2);
            let hn = c.layers * c.dirs() * batches[0] * c.hidden;
            let (w, x) = (q(params(&lay, 3)), q(num::values(rows * c.input, 5)));
            let (hx, cx) = if state { (q(num::values(hn, 9)), q(num::values(hn, 13))) } else { (vec![], vec![]) };
            let cx: &[f32] = if lstm { &cx } else { &[] };
            let width = rows * c.hidden * c.dirs();
            let g = (q(num::values(width, 19)), q(num::values(hn, 23)), q(num::values(hn, 29)));
            let gpu = run_legacy(h, &c, desc, miopenHalf, &batches, lay.total, &x, &w, &hx, cx, &g, false);
            assert_eq!(gpu.bww, 0);
            let what = format!("half {c:?} state {state}");
            let rs = halves(&gpu.rs);
            check_optensor_fwd(&c, &batches, &rs, &els(&hx), &els(cx), &what);
            let (ws, rs_bwd) = (halves(&gpu.ws_bwd), halves(&gpu.rs_bwd));
            let dcy: &[f32] = if lstm { &g.2 } else { &[] };
            check_optensor_bwd(&c, &batches, (&rs, &rs_bwd, &ws), [&els(&hx), &els(cx), &els(dcy)], &what);
            check_bias_grads(&c, &batches, &ws, &rs_bwd, &els::<H>(&gpu.dw), false, &what);
            ok(unsafe { miopenDestroyRNNDescriptor(desc) });
        }
    }
    ok(unsafe { miopenDestroy(h) });
}

/// Dropout between layers: each training forward drops the same elements (MIOpen's dropout states never advance),
/// differently from no dropout, inference applies none, and the backward passes run on the forward's reserve.
#[test]
fn dropout_between_layers() {
    let Some(h) = handle() else { return };
    let (hidden, batch, steps) = (8usize, 3usize, 4usize);
    let states_size = 16384 * 40;
    let states = zeros::<u8>(states_size);
    let mut dd = null_mut();
    ok(unsafe { miopenCreateDropoutDescriptor(&mut dd) });
    let rng = miopenRNGType_t::MIOPEN_RNG_PSEUDO_XORWOW;
    ok(unsafe { miopenSetDropoutDescriptor(dd, h, 0.5, states, states_size, 7, false, false, rng) });
    let make = |drop: miopenDropoutDescriptor_t| {
        let mut d = null_mut();
        ok(unsafe { miopenCreateRNNDescriptor(&mut d) });
        ok(unsafe { miopenSetRNNDescriptor_V2(d, hidden as i32, 2, drop, 0, 0, miopenRNNTANH, 1, 0, miopenFloat) });
        d
    };
    let (with, without) = (make(dd), make(null_mut()));
    let xs = step_descs(miopenFloat, &vec![batch; steps], hidden);
    let ys = step_descs(miopenFloat, &vec![batch; steps], hidden);
    let hd = f32_tensor(&[2, batch, hidden]);
    let mut params = 0;
    ok(unsafe { miopenGetRNNParamsSize(h, with, xs[0], &mut params, miopenFloat) });
    let w = dev(&data(params / 4, 3));
    let n = batch * steps * hidden;
    let x = dev(&data(n, 4));
    let run = |d, training: bool| -> (Vec<f32>, *mut c_void, *mut c_void, usize, usize) {
        let (mut ws_size, mut rs_size) = (0, 0);
        ok(unsafe { miopenGetRNNWorkspaceSize(h, d, steps as i32, xs.as_ptr(), &mut ws_size) });
        ok(unsafe { miopenGetRNNTrainingReserveSize(h, d, steps as i32, xs.as_ptr(), &mut rs_size) });
        let (ws, rs, y) = (zeros::<u8>(ws_size), zeros::<u8>(rs_size), zeros::<f32>(n));
        let n_ = null_mut();
        ok(unsafe {
            if training {
                miopenRNNForwardTraining(
                    h,
                    d,
                    steps as i32,
                    xs.as_ptr(),
                    x,
                    hd,
                    n_,
                    hd,
                    n_,
                    hd,
                    w,
                    ys.as_ptr(),
                    y,
                    hd,
                    n_,
                    hd,
                    n_,
                    ws,
                    ws_size,
                    rs,
                    rs_size,
                )
            } else {
                miopenRNNForwardInference(
                    h,
                    d,
                    steps as i32,
                    xs.as_ptr(),
                    x,
                    hd,
                    n_,
                    hd,
                    n_,
                    hd,
                    w,
                    ys.as_ptr(),
                    y,
                    hd,
                    n_,
                    hd,
                    n_,
                    ws,
                    ws_size,
                )
            }
        });
        (host::<f32>(y, n), ws, rs, ws_size, rs_size)
    };
    let (a, ws, rs, ws_size, rs_size) = run(with, true);
    let (b, ws2, rs2, ..) = run(with, true);
    let (c, ws3, rs3, ..) = run(without, true);
    let (i, ws4, rs4, ..) = run(with, false);
    assert_eq!(a, b);
    assert_ne!(a, c);
    assert_eq!(i, c);
    // Backward data and weights on the first forward's reserve.
    let (dy, dx, dw) = (dev(&data(n, 5)), zeros::<f32>(n), zeros::<f32>(params / 4));
    let y = dev(&a);
    let n_ = null_mut();
    ok(unsafe {
        miopenRNNBackwardData(
            h,
            with,
            steps as i32,
            ys.as_ptr(),
            y,
            ys.as_ptr(),
            dy,
            hd,
            n_,
            hd,
            n_,
            hd,
            w,
            hd,
            n_,
            hd,
            n_,
            xs.as_ptr(),
            dx,
            hd,
            n_,
            hd,
            n_,
            ws,
            ws_size,
            rs,
            rs_size,
        )
    });
    ok(unsafe {
        miopenRNNBackwardWeights(
            h,
            with,
            steps as i32,
            xs.as_ptr(),
            x,
            hd,
            n_,
            ys.as_ptr(),
            y,
            hd,
            dw,
            ws,
            ws_size,
            rs,
            rs_size,
        )
    });
    let (gx, gw) = (host::<f32>(dx, n), host::<f32>(dw, params / 4));
    assert!(gx.iter().all(|v| v.is_finite()) && gx.iter().any(|&v| v != 0.0));
    assert!(gw.iter().all(|v| v.is_finite()) && gw.iter().any(|&v| v != 0.0));
    for p in [ws, rs, ws2, rs2, ws3, rs3, ws4, rs4, dy, y, w, x, states] {
        free(p);
    }
    for d in [with, without] {
        ok(unsafe { miopenDestroyRNNDescriptor(d) });
    }
    ok(unsafe { miopenDestroyDropoutDescriptor(dd) });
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
    // A workspace too small: MIOpen's "Workspace is required" (`MIOPEN_THROW` without a status: UnknownError).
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
        miopenStatus_t::miopenStatusUnknownError
    );
    // Null input, hidden-state descriptors of differing ranks, hidden lengths that do not give the outputs: BadParm.
    let hd2 = f32_tensor(&[2, 2]);
    let hd4 = f32_tensor(&[1, 2, 4]);
    for (xp, cxd, hyd) in [(null_mut(), hd, hd), (x, hd2, hd), (x, hd4, hd4)] {
        let s = unsafe {
            miopenRNNForwardInference(
                h,
                desc,
                2,
                xs.as_ptr(),
                xp,
                hyd,
                null_mut(),
                cxd,
                null_mut(),
                hd,
                w,
                ys.as_ptr(),
                y,
                hyd,
                null_mut(),
                cxd,
                null_mut(),
                ws,
                size,
            )
        };
        assert_eq!(s, 3);
    }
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
    assert_eq!(peek::<f32>(y, 6), vec![0.0; 6]);
    for p in [ws, x, w] {
        free(p);
    }
    // miopenRNNroundedDynamic trains only the unidirectional linear-input LSTM without dropout.
    let mut rd = null_mut();
    ok(unsafe { miopenCreateRNNDescriptor(&mut rd) });
    let dyn_algo = miopenRNNAlgo_t::miopenRNNroundedDynamic;
    ok(unsafe { miopenSetRNNDescriptor_V2(rd, 2, 1, null_mut(), 0, 0, miopenRNNTANH, 0, dyn_algo, miopenFloat) });
    let mut rs_size = 0;
    ok(unsafe { miopenGetRNNTrainingReserveSize(h, rd, 2, xs.as_ptr(), &mut rs_size) });
    ok(unsafe { miopenGetRNNWorkspaceSize(h, rd, 2, xs.as_ptr(), &mut size) });
    let (ws, x, w, rsp) = (zeros::<u8>(size), zeros::<f32>(6), zeros::<f32>(8), zeros::<u8>(rs_size));
    let train = |d| unsafe {
        miopenRNNForwardTraining(
            h,
            d,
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
            rsp,
            rs_size,
        )
    };
    assert_eq!(train(rd), 3);
    // Inference runs the default algorithm.
    ok(unsafe {
        miopenRNNForwardInference(
            h,
            rd,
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
    ok(train(desc));
    ok(unsafe { miopenDestroyRNNDescriptor(rd) });
    for p in [ws, x, w, rsp] {
        free(p);
    }
    // An unset descriptor cannot run.
    let mut d = null_mut();
    ok(unsafe { miopenCreateRNNDescriptor(&mut d) });
    assert_eq!(unsafe { miopenGetRNNWorkspaceSize(h, d, 2, xs.as_ptr(), &mut size) }, 3);
    ok(unsafe { miopenDestroyRNNDescriptor(d) });
    ok(unsafe { miopenDestroyRNNDescriptor(desc) });
    free(y);
    ok(unsafe { miopenDestroy(h) });
}
