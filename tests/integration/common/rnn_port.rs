//! A CPU port of MIOpen's packed legacy RNN code (`ocl/rnnocl.cpp`: `RNNForwardTrainingPackedTensors`,
//! `RNNForwardInferencePacked`, `RNNBackwardDataPackedTensors`, `RNNBackwardWeightsPackedTensors`), its modular LSTM
//! solvers (`rnn/Solutions`: single-stream, the multi-stream backward's chunks, the dynamic variants) and its
//! multi-stream LSTM forward (`RNNForwardMS`'s chunks, in an order its events allow) in float, step for
//! step in MIOpen's order on host copies of the reserve, workspace and outputs: the element-wise operations in
//! MIOpen's arithmetic (Op2dTensorLite, Op2dTensorSquash, MIOpenNeuron's activations, LSTMFwdHidUpdate and
//! LSTMBwdHidUpdate, the dropout kernel, ReducAddBias's ReduceTensor), each GEMM rocBLAS's result for the
//! `GemmDescriptor` `rnnocl.cpp` builds (the oracle: common/rocblas_ref.rs on device copies of the operands). The
//! step order and offsets follow `rnnocl.cpp` as `crates/zlocm-dnn/src/rnn/fwd.rs`, `bwd.rs` and
//! `modular.rs` transcribe it.
//! Included with `#[path = "common/rnn_port.rs"]`; uses the including file's `dnn`, `ocml`, `rocblas_ref` and
//! `xorwow` modules.
#![allow(dead_code, clippy::too_many_arguments)]

use super::dnn::{dev, free, peek};
use super::{ocml, rocblas_ref, xorwow};
use std::cell::RefCell;
use zlocm_dnn::miopenDataType_t::miopenFloat;
use zlocm_dnn::miopenRNNAlgo_t::*;
use zlocm_dnn::miopenRNNMode_t::*;

type R = Result<(), u32>;

/// The network: MIOpen's descriptor fields the legacy code reads.
pub struct Net {
    pub mode: u32,
    pub algo: u32,
    pub layers: usize,
    pub bias: bool,
}

impl Net {
    fn has_bias(&self) -> bool {
        self.bias
    }
}

/// A packed call's shape in `rnnocl.cpp`'s names (as `src/rnn.rs` `Shape`), the dropout between layers as its rate
/// and seed.
pub struct Shape {
    pub in_n: Vec<usize>,
    pub batch_n: usize,
    pub hy_d: usize,
    pub hy_n: usize,
    pub hy_h: usize,
    pub bi: usize,
    pub in_h: usize,
    pub in_stride: usize,
    pub ws_scale: usize,
    pub n_hidden: usize,
    pub skip: bool,
    pub layers: usize,
    pub dropout: Option<(f32, u64)>,
}

impl Shape {
    /// `rnnocl.cpp:2943`: the reserve element where the dropout outputs start.
    fn drop_rsv_start(&self, r: &Net) -> usize {
        let h2 = self.layers * self.batch_n * self.hy_h * self.bi * self.ws_scale;
        if r.algo == miopenRNNdefault && r.mode == miopenLSTM {
            h2 + self.layers * self.batch_n * self.hy_h * self.bi
        } else {
            2 * h2
        }
    }
}

/// A matrix: its buffer's address (see `Sim::base`) plus the first element, and its row stride in elements.
#[derive(Clone, Copy)]
pub struct Mat {
    p: u64,
    rs: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Add,
    Mul,
    Copy,
    Sigmoid,
    Tanh,
    Relu,
    Fill,
}

/// `LSTMFwdHidUpdate`'s arguments (element offsets).
#[derive(Default)]
struct LstmFwd {
    cx: u64,
    rs: u64,
    hy_h: i64,
    hy_stride: i64,
    cx_offset: i64,
    i_offset: i64,
    f_offset: i64,
    o_offset: i64,
    c_offset: i64,
    cell_offset: i64,
    cell_offset_pre: i64,
    activ_cell_offset: i64,
    hidden_offset: i64,
    use_cx: i32,
    is_seq_begin: i32,
    direction: i32,
    cur_batch: i32,
    use_batch: i32,
    inference: i32,
}

/// `LSTMBwdHidUpdate`'s arguments (element offsets).
#[derive(Default)]
struct LstmBwd {
    cx: u64,
    dcy: u64,
    rs: u64,
    ws: u64,
    hy_h: i64,
    hy_stride: i64,
    cx_offset: i64,
    dcy_offset: i64,
    i_offset: i64,
    f_offset: i64,
    o_offset: i64,
    c_offset: i64,
    activ_cell_offset: i64,
    cell_offset_pre: i64,
    di_offset: i64,
    df_offset: i64,
    do_offset: i64,
    dc_offset: i64,
    dcell_offset: i64,
    dcell_offset_pre: i64,
    dhidden_offset: i64,
    f_offset_pre: i64,
    use_cx: i32,
    use_dcy: i32,
    is_seq_begin: i32,
    is_seq_end: i32,
    direction: i32,
    cur_batch: i32,
    use_batch: i32,
    use_batch2: i32,
}

/// Host buffers addressed as MIOpen's device ones: buffer `i` at `(i + 1) << 40`, element `e` 4 `e` bytes past it;
/// address 0 is a null buffer.
pub struct Sim {
    bufs: RefCell<Vec<Vec<f32>>>,
    rb: rocblas_ref::Rb,
}

const SHIFT: u32 = 40;

/// MIOpen's float sigmoid, `1 / (1 + exp(-x))` with OpenCL's division (`activation_functions.h:59`).
fn sigmoid(x: f32) -> f32 {
    ocml::divf(1.0, 1.0 + ocml::expf(-x))
}

/// MIOpenNeuron's activations as the RNN's descriptors set them (`rnnocl.cpp:1502-1512`, alpha and beta 1).
fn activ(kind: Kind, x: f32) -> f32 {
    match kind {
        Kind::Sigmoid => sigmoid(x),
        Kind::Tanh => 1.0 * ocml::tanhf(1.0 * x),
        _ => x * if x > 0.0 { 1.0 } else { 0.0 },
    }
}

/// Their derivatives times `dy` (`activation_functions.h`: `:337`, `:318`, `:299`).
fn activ_diff(kind: Kind, dy: f32, x: f32, y: f32) -> f32 {
    match kind {
        Kind::Sigmoid => (dy * y) * (1.0 - y),
        Kind::Tanh => (dy * 1.0) * (1.0 - ocml::divf(y * y, 1.0)),
        _ => dy * if x > 0.0 { 1.0 } else { 0.0 },
    }
}

impl Sim {
    pub fn new() -> Sim {
        Sim { bufs: RefCell::new(vec![]), rb: rocblas_ref::Rb::new() }
    }

    /// Adds a buffer holding `v`; its address.
    pub fn buf(&self, v: Vec<f32>) -> u64 {
        let mut b = self.bufs.borrow_mut();
        b.push(v);
        (b.len() as u64) << SHIFT
    }

    /// A buffer's address when `v` is not empty, else the null address.
    pub fn opt(&self, v: &[f32]) -> u64 {
        if v.is_empty() { 0 } else { self.buf(v.to_vec()) }
    }

    /// The contents of the buffer at `p`.
    pub fn get(&self, p: u64) -> Vec<f32> {
        self.bufs.borrow()[(p >> SHIFT) as usize - 1].clone()
    }

    /// The first `n` bytes of the buffer at `p`.
    pub fn bytes(&self, p: u64, n: usize) -> Vec<u8> {
        self.get(p).iter().flat_map(|v| v.to_ne_bytes()).take(n).collect()
    }

    /// Bytes of an element.
    fn ts(&self) -> usize {
        4
    }

    fn at(&self, base: u64, off: usize) -> u64 {
        base + (off * 4) as u64
    }

    fn mat(&self, base: u64, off: usize, rs: usize) -> Mat {
        Mat { p: self.at(base, off), rs }
    }

    /// The buffer and element of address `p`.
    fn loc(p: u64) -> (usize, usize) {
        ((p >> SHIFT) as usize - 1, ((p & ((1 << SHIFT) - 1)) / 4) as usize)
    }

    fn rd(&self, p: u64, e: usize) -> f32 {
        let (b, o) = Self::loc(p);
        self.bufs.borrow()[b][o + e]
    }

    fn wr(&self, p: u64, e: usize, v: f32) {
        let (b, o) = Self::loc(p);
        self.bufs.borrow_mut()[b][o + e] = v;
    }

    fn m(&self, m: Mat, r: usize, c: usize) -> f32 {
        self.rd(m.p, r * m.rs + c)
    }

    fn set(&self, m: Mat, r: usize, c: usize, v: f32) {
        self.wr(m.p, r * m.rs + c, v)
    }

    /// `SetTensor` to 0.
    fn zero(&self, base: u64, off: usize, elements: usize) -> R {
        let (b, o) = Self::loc(self.at(base, off));
        self.bufs.borrow_mut()[b][o..o + elements].fill(0.0);
        Ok(())
    }

    /// `CallGemm` of the row-major descriptor `rnnocl.cpp` builds (no batch, alpha 1, float, not deterministic):
    /// rocBLAS's `rocblas_gemm_ex` on device copies of the buffers from the operands' first elements on, C copied
    /// back.
    fn gemm(
        &self,
        trans: (bool, bool),
        mnk: (usize, usize, usize),
        ld: (usize, usize, usize),
        beta: f32,
        (a, ao): (u64, usize),
        (b, bo): (u64, usize),
        (c, co): (u64, usize),
    ) -> R {
        let tail = |p: u64, off: usize| {
            let (i, o) = Self::loc(self.at(p, off));
            self.bufs.borrow()[i][o..].to_vec()
        };
        let (ha, hb, hc) = (tail(a, ao), tail(b, bo), tail(c, co));
        let (pa, pb, pc) = (dev(&ha), dev(&hb), dev(&hc));
        let g = rocblas_ref::Rm { dtype: miopenFloat, trans, mnk, ld, ab: (1.0, beta), flags: 0 };
        self.rb.gemm(g, pa, pb, pc);
        let out = peek::<f32>(pc, hc.len());
        let (i, o) = Self::loc(self.at(c, co));
        self.bufs.borrow_mut()[i][o..].copy_from_slice(&out);
        for p in [pa, pb, pc] {
            free(p);
        }
        Ok(())
    }

    /// `OpTensor` (Op2dTensorLite, `MIOpenTensorKernels.cl:710-800`, nothing fused), `CopyTensor`, `SetTensor` to
    /// `alpha[0]` and activation forward on `rows` x `cols`; `b` broadcasts its row when `b_rows` is 1.
    fn op(&self, kind: Kind, rows: usize, cols: usize, alpha: [f32; 3], a: Mat, b: Mat, b_rows: usize, c: Mat) -> R {
        let b = if b_rows == 1 { Mat { rs: 0, ..b } } else { b };
        for r in 0..rows {
            for k in 0..cols {
                let v = match kind {
                    Kind::Copy => self.m(a, r, k),
                    Kind::Fill => alpha[0],
                    Kind::Sigmoid | Kind::Tanh | Kind::Relu => activ(kind, self.m(a, r, k)),
                    _ => {
                        let x = self.m(a, r, k) * alpha[0];
                        let y = self.m(b, r, k) * alpha[1];
                        let v = if kind == Kind::Add { x + y } else { x * y };
                        (if alpha[2] == 0.0 { 0.0 } else { self.m(c, r, k) * alpha[2] }) + v
                    }
                };
                self.set(c, r, k, v);
            }
        }
        Ok(())
    }

    fn copy(&self, rows: usize, cols: usize, src: Mat, dst: Mat) -> R {
        self.op(Kind::Copy, rows, cols, [0.0; 3], src, src, rows, dst)
    }

    fn activ(&self, kind: Kind, rows: usize, cols: usize, x: Mat, y: Mat) -> R {
        self.op(kind, rows, cols, [0.0; 3], x, x, rows, y)
    }

    /// Activation backward (alpha 1, beta 0): `dx = f'(x, y) dy`.
    fn activ_bwd(&self, kind: Kind, rows: usize, cols: usize, y: Mat, dy: Mat, x: Mat, dx: Mat) -> R {
        for r in 0..rows {
            for k in 0..cols {
                let v = activ_diff(kind, self.m(dy, r, k), self.m(x, r, k), self.m(y, r, k));
                self.set(dx, r, k, v);
            }
        }
        Ok(())
    }

    /// Op2dTensorSquash with add (`MIOpenTensorKernelsHip.cpp:161-340`): per column `c = beta c`, then row after row
    /// `c += a alpha0 + b[r] alpha1` (that sum fused).
    fn squash(&self, rows: usize, cols: usize, alpha: [f32; 3], a: Mat, b: Mat, c: Mat) -> R {
        for k in 0..cols {
            let av = if alpha[0] != 0.0 { self.m(a, 0, k) * alpha[0] } else { 0.0 };
            let mut v = if alpha[2] != 0.0 { self.m(c, 0, k) * alpha[2] } else { 0.0 };
            for r in 0..rows {
                v += if alpha[1] != 0.0 { self.m(b, r, k).mul_add(alpha[1], av) } else { av + 0.0 };
            }
            self.set(c, 0, k, v);
        }
        Ok(())
    }

    /// LSTMFwdHidUpdate (`MIOpenRNNHiddenStateUpdate.cl:71-195`): `s = i c + f c_prev` fused (`:170`), `h = o tanh(s)`.
    fn lstm_fwd(&self, a: LstmFwd) -> R {
        let total = (a.cur_batch as i64 * a.hy_h).max(1);
        let rs = |o: i64| self.rd(a.rs, o as usize);
        let set = |o: i64, v: f32| self.wr(a.rs, o as usize, v);
        for gid in 0..total {
            let (b, h) = (gid / a.hy_h, gid % a.hy_h);
            let rsv = b * a.hy_stride + h;
            let i = sigmoid(rs(a.i_offset + rsv));
            let f = sigmoid(rs(a.f_offset + rsv));
            let o = sigmoid(rs(a.o_offset + rsv));
            let c = ocml::tanhf(rs(a.c_offset + rsv));
            let cx = || self.rd(a.cx, (a.cx_offset + gid) as usize);
            let prev = if a.is_seq_begin != 0 {
                if a.use_cx != 0 { cx() } else { 0.0 }
            } else if b < a.use_batch as i64 {
                rs(a.cell_offset_pre + rsv)
            } else if a.direction == 1 && a.use_cx != 0 {
                cx()
            } else {
                0.0
            };
            let s = i.mul_add(c, f * prev);
            let tc = ocml::tanhf(s);
            if a.inference == 0 {
                set(a.i_offset + rsv, i);
                set(a.f_offset + rsv, f);
                set(a.o_offset + rsv, o);
                set(a.c_offset + rsv, c);
            }
            set(a.cell_offset + rsv, s);
            if a.inference == 0 {
                set(a.activ_cell_offset + b * a.hy_stride / 6 + h, tc);
            }
            set(a.hidden_offset + rsv, o * tc);
        }
        Ok(())
    }

    /// LSTMBwdHidUpdate (`MIOpenRNNHiddenStateUpdate.cl:199-447`): the next step's `dc f` fused into `dc` (`:306`).
    fn lstm_bwd(&self, a: LstmBwd) -> R {
        let total = (a.cur_batch as i64 * a.hy_h).max(1);
        let rs = |o: i64| self.rd(a.rs, o as usize);
        let ws = |o: i64| self.rd(a.ws, o as usize);
        let set = |o: i64, v: f32| self.wr(a.ws, o as usize, v);
        let tanh_diff = |dy: f32, y: f32| dy * (1.0 - y * y);
        let sig_diff = |dy: f32, y: f32| (dy * y) * (1.0 - y);
        for gid in 0..total {
            let (b, h) = (gid / a.hy_h, gid % a.hy_h);
            let rsv = b * a.hy_stride + h;
            let dh = ws(a.dhidden_offset + rsv);
            let (o, i, c) = (rs(a.o_offset + rsv), rs(a.i_offset + rsv), rs(a.c_offset + rsv));
            let tc = rs(a.activ_cell_offset + b * a.hy_stride / 6 + h);
            let mut dcx = tanh_diff(dh * o, tc);
            let dcy = || self.rd(a.dcy, (a.dcy_offset + gid) as usize);
            let cx = || self.rd(a.cx, (a.cx_offset + gid) as usize);
            if a.is_seq_end != 0 {
                if a.use_dcy != 0 {
                    dcx += dcy();
                }
            } else if b < a.use_batch as i64 {
                dcx = ws(a.dcell_offset_pre + rsv).mul_add(rs(a.f_offset_pre + rsv), dcx);
            } else if a.direction == 0 && a.use_dcy != 0 {
                dcx += dcy();
            }
            let df = if a.is_seq_begin != 0 {
                if a.use_cx != 0 { cx() * dcx } else { 0.0 }
            } else if b < a.use_batch2 as i64 {
                rs(a.cell_offset_pre + rsv) * dcx
            } else if a.direction == 1 && a.use_cx != 0 {
                cx() * dcx
            } else {
                0.0
            };
            let f = rs(a.f_offset + rsv);
            set(a.df_offset + rsv, sig_diff(df, f));
            set(a.di_offset + rsv, sig_diff(c * dcx, i));
            set(a.do_offset + rsv, sig_diff(tc * dh, o));
            set(a.dc_offset + rsv, tanh_diff(i * dcx, c));
            set(a.dcell_offset + rsv, dcx);
            set(a.dhidden_offset + rsv, dh);
        }
        Ok(())
    }

    /// The dropout kernel (`MIOpenDropoutHIP.cpp`) on the `rows` x `cols` matrices `x` and `y`: forward draws the
    /// masks of `rocrand_init(seed, i, 0)` (element `e` the `e / threads`-th draw of state `e % threads`; the states
    /// never advance) and writes them as bytes at byte `mask_at` of `rs`; backward reads them there. `y = x / (1 -
    /// rate)` where kept, else 0.
    fn dropout(
        &self,
        (rate, seed): (f32, u64),
        rows: usize,
        cols: usize,
        x: Mat,
        y: Mat,
        rs: u64,
        mask_at: usize,
        bwd: bool,
    ) {
        let n = rows * cols;
        let (b, o) = Self::loc(rs);
        let masks: Vec<u8> = if bwd {
            let bufs = self.bufs.borrow();
            let bytes: Vec<u8> = bufs[b].iter().flat_map(|v| v.to_ne_bytes()).collect();
            bytes[o * 4 + mask_at..][..n].to_vec()
        } else {
            let threads = 256 * 64.min(n.div_ceil(256));
            let mut states = xorwow::rocrand_states(seed, threads);
            (0..n).map(|e| u8::from(xorwow::uniform(&mut states[e % threads]) > rate)).collect()
        };
        let scale = if rate == 1.0 { 0.0 } else { 1.0 / (1.0 - rate) };
        for r in 0..rows {
            for k in 0..cols {
                let v = if masks[r * cols + k] != 0 { self.m(x, r, k) * scale } else { 0.0 };
                self.set(y, r, k, v);
            }
        }
        if !bwd {
            let mut bufs = self.bufs.borrow_mut();
            let buf = &mut bufs[b];
            for (e, &m) in masks.iter().enumerate() {
                let byte = o * 4 + mask_at + e;
                let mut w = buf[byte / 4].to_ne_bytes();
                w[byte % 4] = m;
                buf[byte / 4] = f32::from_ne_bytes(w);
            }
        }
    }

    /// ReducAddBias's ReduceTensor (`rnnocl.cpp:130-165`): the one row `dw += sum of the rows of x`, an add reduction
    /// in float, alpha and beta 1; up to 64 rows one thread's fold over the rows zero padded to a multiple of 8.
    fn reduce_rows(&self, rows: usize, cols: usize, x: Mat, dw: Mat) {
        assert!(rows <= 64, "the thread-wise reduction only");
        for k in 0..cols {
            let mut acc = 0f32;
            for r in 0..rows.div_ceil(8) * 8 {
                acc += if r < rows { self.m(x, r, k) } else { 0.0 };
            }
            self.set(dw, 0, k, self.m(dw, 0, k).mul_add(1.0, acc));
        }
    }
}
/// The buffers and shape of a forward.
pub struct Fwd<'s> {
    pub s: &'s Shape,
    pub training: bool,
    pub x: u64,
    pub hx: u64,
    pub cx: u64,
    pub w: u64,
    pub y: u64,
    pub hy: u64,
    pub cy: u64,
    /// The reserve space (training) or workspace (inference) and its size in elements, all of which is zeroed.
    pub rs: u64,
    pub rs_elems: usize,
}

pub fn forward(d: &Sim, r: &Net, f: &Fwd) -> R {
    let s = f.s;
    let (in_n, batch_n, seq_len) = (&s.in_n, s.batch_n, s.in_n.len());
    let (hy_d, hy_n, hy_h, bi) = (s.hy_d, s.hy_n, s.hy_h, s.bi);
    let in_h = s.in_h;
    let n_layers = r.layers;
    let in_stride = s.in_stride;
    let hy_stride = hy_h * bi * s.ws_scale;
    let out_stride = hy_h * bi;
    let wei_stride = hy_h * bi * s.n_hidden;
    let uni_stride = hy_h;
    let bi_stride = hy_h * bi;
    let wei_shift_bias = (in_h + hy_h + (bi * hy_h + hy_h) * (n_layers - 1)) * wei_stride;
    let train = f.training;
    // The activated values: past the gates in training, in place in inference.
    let act2 = if train { n_layers * batch_n * hy_stride } else { 0 };
    let use_dropout = train && s.dropout.is_some();
    let (rs, w) = (f.rs, f.w);
    let lstm_kernel = r.algo == miopenRNNdefault;

    d.zero(rs, 0, f.rs_elems)?;
    if f.hy != 0 || (r.mode == miopenLSTM && f.cy != 0) {
        if f.hy != 0 {
            d.zero(f.hy, 0, hy_d * hy_n * hy_h)?;
        }
        if r.mode == miopenLSTM && f.cy != 0 {
            d.zero(f.cy, 0, hy_d * hy_n * hy_h)?;
        }
    }
    let (wei_len, hid_off) = match r.mode {
        miopenLSTM => (hy_h * 4, bi * hy_h * 5),
        miopenGRU => (hy_h * 3, bi * hy_h * 3),
        _ => (hy_h, if train { n_layers * batch_n * hy_stride } else { 0 }),
    };
    let activ = if r.mode == miopenRNNRELU { Kind::Relu } else { Kind::Tanh };
    macro_rules! sp {
        ($o:expr) => {
            d.mat(rs, $o, hy_stride)
        };
    }
    let one = [1.0, 1.0, 0.0];

    for li in 0..n_layers {
        let hid_shift = li * batch_n * hy_stride;
        let hx_shift = li * hy_n * bi_stride;
        let mut wei_shift_bias_temp = wei_shift_bias + li * 2 * wei_stride;
        if li == 0 {
            if s.skip {
                for gi in 0..s.n_hidden * bi {
                    d.copy(batch_n, hy_h, d.mat(f.x, 0, in_stride), sp!(gi * hy_h))?;
                }
            } else {
                d.gemm(
                    (false, true),
                    (batch_n, wei_len * bi, in_h),
                    (in_stride, in_stride, hy_stride),
                    1.0,
                    (f.x, 0),
                    (w, 0),
                    (rs, hid_shift),
                )?;
            }
        } else {
            let wei_shift = (in_h + hy_h) * wei_stride + (li - 1) * (bi * hy_h + hy_h) * wei_stride;
            let mut prelayer_shift = (li - 1) * batch_n * hy_stride + hid_off;
            if use_dropout {
                let dd = s.dropout.expect("dropout");
                let drop_rsv_size = batch_n * hy_h * bi;
                let drop_rsv_start = s.drop_rsv_start(r);
                let drop_out_offset = drop_rsv_start + (li - 1) * batch_n * hy_h * bi;
                let drop_rsv_offset =
                    (drop_rsv_start + (n_layers - 1) * batch_n * hy_h * bi) * d.ts() + (li - 1) * drop_rsv_size;
                let (x, y) = (d.mat(rs, prelayer_shift, hy_stride), d.mat(rs, drop_out_offset, hy_h * bi));
                d.dropout(dd, batch_n, hy_h * bi, x, y, rs, drop_rsv_offset, false);
                prelayer_shift = drop_out_offset;
            }
            d.gemm(
                (false, true),
                (batch_n, wei_len * bi, hy_h * bi),
                (if use_dropout { hy_h * bi } else { hy_stride }, bi_stride, hy_stride),
                1.0,
                (rs, prelayer_shift),
                (w, wei_shift),
                (rs, hid_shift),
            )?;
        }

        if r.has_bias() {
            let wb = d.mat(w, wei_shift_bias_temp, wei_stride);
            d.op(Kind::Add, batch_n, wei_stride, one, sp!(hid_shift), wb, 1, sp!(hid_shift))?;
        }
        if r.mode == miopenGRU {
            for bs in 0..bi {
                let c = hid_shift + bs * wei_len + 2 * hy_h;
                d.copy(batch_n, hy_h, sp!(c), sp!(hid_shift + hid_off + bs * hy_h))?;
                d.op(Kind::Add, batch_n, hy_h, [0.0; 3], sp!(c), sp!(c), batch_n, sp!(c))?;
            }
        }
        // The hidden bias onto every row, hx or not (MIOpen's leaves it out of rows with no previous step in their
        // direction when hx is null: a deliberate deviation).
        if r.has_bias() {
            wei_shift_bias_temp += wei_stride;
            let wb = d.mat(w, wei_shift_bias_temp, wei_stride);
            d.op(Kind::Add, batch_n, wei_stride, one, sp!(hid_shift), wb, 1, sp!(hid_shift))?;
        }

        // From the hidden state.
        let mut bacc = 0;
        let mut baccbi = batch_n;
        for ti in 0..seq_len {
            baccbi -= in_n[seq_len - 1 - ti];
            let wei_shift = in_h * wei_stride + li * (bi * hy_h + hy_h) * wei_stride;
            let mut pretime_shift = 0;
            let mut use_time = 0;
            for ri in 0..bi {
                let cur_time = if ri == 0 { ti } else { seq_len - 1 - ti };
                let cur_batch = if ri == 0 { bacc } else { baccbi };
                let offset = hid_shift + cur_batch * hy_stride;
                if ti > 0 {
                    pretime_shift = if ri == 0 {
                        hid_shift + (bacc - in_n[ti - 1]) * hy_stride
                    } else {
                        hid_shift + (baccbi + in_n[seq_len - 1 - ti]) * hy_stride
                    };
                    use_time = if ri == 0 { ti } else { seq_len - ti };
                }
                let (n_cur, n_use) = (in_n[cur_time], in_n[use_time]);
                if n_cur == 0 {
                    continue;
                }
                let hgemm = |d: &Sim, rows: usize, a: (u64, usize), lda: usize, c: usize| {
                    d.gemm(
                        (false, true),
                        (rows, wei_len, hy_h),
                        (lda, uni_stride, hy_stride),
                        1.0,
                        a,
                        (w, wei_shift + ri * wei_len * uni_stride),
                        (rs, c),
                    )
                };
                if ti == 0 {
                    if f.hx != 0 {
                        hgemm(d, n_cur, (f.hx, hx_shift + ri * hy_n * hy_h), uni_stride, offset + ri * wei_len)?;
                    }
                } else {
                    if ri == 1 && f.hx != 0 && n_cur > n_use {
                        hgemm(
                            d,
                            n_cur - n_use,
                            (f.hx, hx_shift + ri * hy_n * hy_h + n_use * hy_h),
                            uni_stride,
                            offset + ri * wei_len + n_use * hy_stride,
                        )?;
                    }
                    if n_use > 0 {
                        hgemm(d, n_use, (rs, pretime_shift + hid_off + ri * hy_h), hy_stride, offset + ri * wei_len)?;
                    }
                }

                // Update the hidden state.
                let g = offset + ri * wei_len;
                match r.mode {
                    miopenRNNRELU | miopenRNNTANH => {
                        d.activ(activ, n_cur, hy_h, sp!(g), sp!(g + act2))?;
                    }
                    miopenLSTM if lstm_kernel => {
                        let cell = offset + bi * wei_len + ri * hy_h;
                        d.lstm_fwd(LstmFwd {
                            cx: f.cx,
                            rs: d.at(rs, 0),
                            hy_h: hy_h as i64,
                            hy_stride: hy_stride as i64,
                            cx_offset: (hx_shift + ri * hy_n * hy_h) as i64,
                            i_offset: g as i64,
                            f_offset: (g + hy_h) as i64,
                            o_offset: (g + 2 * hy_h) as i64,
                            c_offset: (g + 3 * hy_h) as i64,
                            cell_offset: cell as i64,
                            cell_offset_pre: (pretime_shift + bi * wei_len + ri * hy_h) as i64,
                            activ_cell_offset: if train {
                                ((li * batch_n + cur_batch) * bi * hy_h + ri * hy_h + n_layers * batch_n * hy_stride)
                                    as i64
                            } else {
                                0
                            },
                            hidden_offset: (offset + hid_off + ri * hy_h) as i64,
                            use_cx: i32::from(f.cx != 0),
                            is_seq_begin: i32::from(ti == 0),
                            direction: ri as i32,
                            cur_batch: n_cur as i32,
                            use_batch: n_use as i32,
                            inference: i32::from(!train),
                        })?;
                    }
                    miopenLSTM => lstm_fundamental(d, s, f, li, ti, ri, offset, pretime_shift, use_time, act2)?,
                    _ => gru(
                        d,
                        s,
                        f,
                        (li, ti, ri),
                        offset,
                        pretime_shift,
                        (use_time, cur_time),
                        (act2, hid_off, wei_len),
                    )?,
                }
            }
            bacc += in_n[ti];
        }

        // hy and cy.
        if f.hy != 0 || (r.mode == miopenLSTM && f.cy != 0) {
            let mut bacc = batch_n;
            let mut baccbi = 0;
            for ti in (0..seq_len).rev() {
                bacc -= in_n[ti];
                for ri in 0..bi {
                    let cur_time = if ri == 0 { ti } else { seq_len - 1 - ti };
                    let cur_batch = if ri == 0 { bacc } else { baccbi };
                    let mut use_batch = 0;
                    if ti < seq_len - 1 {
                        let use_time = if ri == 0 { ti + 1 } else { seq_len - 2 - ti };
                        use_batch = in_n[use_time];
                    }
                    if in_n[cur_time] > use_batch {
                        let offset = hid_shift + cur_batch * hy_stride;
                        let rows = in_n[cur_time] - use_batch;
                        let dst = hx_shift + ri * hy_n * hy_h + use_batch * hy_h;
                        if f.hy != 0 {
                            let src = offset + hid_off + ri * hy_h + use_batch * hy_stride;
                            d.copy(rows, hy_h, sp!(src), d.mat(f.hy, dst, uni_stride))?;
                        }
                        if r.mode == miopenLSTM && f.cy != 0 {
                            let src = offset + bi * wei_len + ri * hy_h + use_batch * hy_stride;
                            d.copy(rows, hy_h, sp!(src), d.mat(f.cy, dst, uni_stride))?;
                        }
                    }
                }
                baccbi += in_n[seq_len - 1 - ti];
            }
        }
    }
    let prelayer_shift = (n_layers - 1) * batch_n * hy_stride + hid_off;
    d.copy(batch_n, hy_h * bi, sp!(prelayer_shift), d.mat(f.y, 0, out_stride))
}

/// The LSTM cell of algorithms other than `miopenRNNdefault`: activations and cell update as separate operations
/// (`ocl/rnnocl.cpp:3517-3797`), the activated gates and `tanh(c)` past the gates in training; in inference `tanh(c)`
/// goes to the hidden slot (`:2034-2290`).
#[allow(clippy::too_many_arguments)]
fn lstm_fundamental(
    d: &Sim,
    s: &Shape,
    f: &Fwd,
    li: usize,
    ti: usize,
    ri: usize,
    offset: usize,
    pretime_shift: usize,
    use_time: usize,
    act2: usize,
) -> R {
    let (hy_h, bi, hy_n) = (s.hy_h, s.bi, s.hy_n);
    let hy_stride = hy_h * bi * s.ws_scale;
    let wei_len = hy_h * 4;
    let hid_off = bi * hy_h * 5;
    let hx_shift = li * hy_n * hy_h * bi;
    let rs = f.rs;
    let sp = |off: usize| d.mat(rs, off, hy_stride);
    let hxm = |off: usize| d.mat(f.cx, off, hy_h);
    let cur_time = if ri == 0 { ti } else { s.in_n.len() - 1 - ti };
    let (n_cur, n_use) = (s.in_n[cur_time], s.in_n[use_time]);
    let g = offset + ri * wei_len;
    let cell = offset + bi * wei_len + ri * hy_h;
    let mul = [1.0, 1.0, 1.0];
    d.activ(Kind::Sigmoid, n_cur, hy_h * 3, sp(g), sp(g + act2))?;
    d.activ(Kind::Tanh, n_cur, hy_h, sp(g + 3 * hy_h), sp(g + 3 * hy_h + act2))?;
    d.op(Kind::Mul, n_cur, hy_h, mul, sp(g + act2), sp(g + 3 * hy_h + act2), n_cur, sp(cell))?;
    if ti == 0 {
        if f.cx != 0 {
            let c = hxm(hx_shift + ri * hy_n * hy_h);
            d.op(Kind::Mul, n_cur, hy_h, mul, sp(g + hy_h + act2), c, n_cur, sp(cell))?;
        }
    } else {
        if ri == 1 && f.cx != 0 && n_cur > n_use {
            let rows = n_cur - n_use;
            let c = hxm(hx_shift + ri * hy_n * hy_h + n_use * hy_h);
            let o = n_use * hy_stride;
            d.op(Kind::Mul, rows, hy_h, mul, sp(g + hy_h + o + act2), c, rows, sp(cell + o))?;
        }
        if n_use > 0 {
            let pre = sp(pretime_shift + bi * wei_len + ri * hy_h);
            d.op(Kind::Mul, n_use, hy_h, mul, sp(g + hy_h + act2), pre, n_use, sp(cell))?;
        }
    }
    let hidden = offset + hid_off + ri * hy_h;
    if f.training {
        d.activ(Kind::Tanh, n_cur, hy_h, sp(cell), sp(cell + act2))?;
        d.op(Kind::Mul, n_cur, hy_h, mul, sp(g + 2 * hy_h + act2), sp(cell + act2), n_cur, sp(hidden))
    } else {
        d.activ(Kind::Tanh, n_cur, hy_h, sp(cell), sp(hidden))?;
        d.op(Kind::Mul, n_cur, hy_h, [1.0, 1.0, 0.0], sp(g + 2 * hy_h), sp(hidden), n_cur, sp(hidden))
    }
}

/// The GRU cell (`ocl/rnnocl.cpp:3798-4005`): z and r activated, `c = tanh(r (W_c h + b_c) + x part)`, `h = (1 - z)
/// c + z h_prev`; training keeps `W_c h + b_c` in the second half of the hidden slot.
#[allow(clippy::too_many_arguments)]
fn gru(
    d: &Sim,
    s: &Shape,
    f: &Fwd,
    (li, ti, ri): (usize, usize, usize),
    offset: usize,
    pretime_shift: usize,
    (use_time, cur_time): (usize, usize),
    (act2, hid_off, wei_len): (usize, usize, usize),
) -> R {
    let (hy_h, bi, hy_n) = (s.hy_h, s.bi, s.hy_n);
    let hy_stride = hy_h * bi * s.ws_scale;
    let hx_shift = li * hy_n * hy_h * bi;
    let rs = f.rs;
    let sp = |off: usize| d.mat(rs, off, hy_stride);
    let hxm = |off: usize| d.mat(f.hx, off, hy_h);
    let (n_cur, n_use) = (s.in_n[cur_time], s.in_n[use_time]);
    let g = offset + ri * wei_len;
    let c = g + 2 * hy_h;
    let hidden = offset + hid_off + ri * hy_h;
    d.activ(Kind::Sigmoid, n_cur, 2 * hy_h, sp(g), sp(g + act2))?;
    if f.training {
        d.copy(n_cur, hy_h, sp(c), sp(hidden + act2))?;
    }
    let one = [1.0, 1.0, 0.0];
    d.op(Kind::Mul, n_cur, hy_h, one, sp(g + hy_h + act2), sp(c), n_cur, sp(c))?;
    d.op(Kind::Add, n_cur, hy_h, one, sp(c), sp(hidden), n_cur, sp(c))?;
    d.activ(Kind::Tanh, n_cur, hy_h, sp(c), sp(c + act2))?;
    d.op(Kind::Mul, n_cur, hy_h, [-1.0, 1.0, 0.0], sp(g + act2), sp(c + act2), n_cur, sp(hidden))?;
    d.op(Kind::Add, n_cur, hy_h, one, sp(c + act2), sp(hidden), n_cur, sp(hidden))?;
    let acc = [1.0, 1.0, 1.0];
    if ti == 0 {
        if f.hx != 0 {
            d.op(Kind::Mul, n_cur, hy_h, acc, sp(g + act2), hxm(hx_shift + ri * hy_n * hy_h), n_cur, sp(hidden))?;
        }
    } else {
        if ri == 1 && f.hx != 0 && n_cur > n_use {
            let rows = n_cur - n_use;
            let o = n_use * hy_stride;
            let h = hxm(hx_shift + ri * hy_n * hy_h + n_use * hy_h);
            d.op(Kind::Mul, rows, hy_h, acc, sp(g + o + act2), h, rows, sp(hidden + o))?;
        }
        if n_use > 0 {
            let pre = sp(pretime_shift + hid_off + ri * hy_h);
            d.op(Kind::Mul, n_use, hy_h, acc, sp(g + act2), pre, n_use, sp(hidden))?;
        }
    }
    Ok(())
}

/// The buffers of a backward data call.
pub struct BwdData<'s> {
    pub s: &'s Shape,
    pub dy: u64,
    pub dhy: u64,
    pub dcy: u64,
    pub w: u64,
    pub hx: u64,
    pub cx: u64,
    pub dx: u64,
    pub dhx: u64,
    pub dcx: u64,
    /// The workspace and its size in elements, all of which is zeroed.
    pub ws: u64,
    pub ws_elems: usize,
    pub rs: u64,
}

pub fn backward_data(d: &Sim, r: &Net, b: &BwdData) -> R {
    let s = b.s;
    let (in_n, batch_n, seq_len) = (&s.in_n, s.batch_n, s.in_n.len());
    let (hy_d, hy_n, hy_h, bi) = (s.hy_d, s.hy_n, s.hy_h, s.bi);
    let in_h = s.in_h;
    let n_layers = r.layers;
    let in_stride = s.in_stride;
    let hy_stride = hy_h * bi * s.ws_scale;
    let out_stride = hy_h * bi;
    let wei_stride = hy_h * bi * s.n_hidden;
    let uni_stride = hy_h;
    let bi_stride = hy_h * bi;
    let act2 = n_layers * batch_n * hy_stride;
    let (ws, rs, w) = (b.ws, b.rs, b.w);
    let lstm_kernel = r.algo == miopenRNNdefault;

    d.zero(ws, 0, b.ws_elems)?;
    if b.dhx != 0 || (r.mode == miopenLSTM && b.dcx != 0) {
        if b.dhx != 0 {
            d.zero(b.dhx, 0, hy_d * hy_n * hy_h)?;
        }
        if r.mode == miopenLSTM && b.dcx != 0 {
            d.zero(b.dcx, 0, hy_d * hy_n * hy_h)?;
        }
    }
    let wei_len = hy_h * s.n_hidden;
    let wei_len_t = if r.mode == miopenGRU { hy_h * 2 } else { wei_len };
    let dhd_off = bi * hy_h * (s.ws_scale - 1);
    let activ = if r.mode == miopenRNNRELU { Kind::Relu } else { Kind::Tanh };
    macro_rules! wsm {
        ($o:expr) => {
            d.mat(ws, $o, hy_stride)
        };
    }
    macro_rules! rsm {
        ($o:expr) => {
            d.mat(rs, $o, hy_stride)
        };
    }
    let one = [1.0, 1.0, 0.0];
    let acc = [1.0, 1.0, 1.0];
    let (mut use_time, mut pre_batch, mut use_time2, mut pre_batch2) = (0usize, 0usize, 0usize, 0usize);

    for li in (0..n_layers).rev() {
        let wei_shift = (in_h + hy_h) * wei_stride + li * (bi * hy_h + hy_h) * wei_stride;
        let hid_shift = li * batch_n * hy_stride;
        let hx_shift = li * hy_n * bi_stride;
        let weitime_shift = in_h * wei_stride + li * (bi * hy_h + hy_h) * wei_stride;

        if li == n_layers - 1 {
            d.copy(batch_n, hy_h * bi, d.mat(b.dy, 0, out_stride), wsm!(hid_shift + dhd_off))?;
        } else {
            let prelayer_shift = (li + 1) * batch_n * hy_stride;
            d.gemm(
                (false, false),
                (batch_n, hy_h * bi, wei_len * bi),
                (hy_stride, bi_stride, hy_stride),
                1.0,
                (ws, prelayer_shift),
                (w, wei_shift),
                (ws, hid_shift + dhd_off),
            )?;
            if let Some(dd) = s.dropout {
                let drop_rsv_size = batch_n * hy_h * bi;
                let drop_rsv_start = s.drop_rsv_start(r);
                let drop_rsv_offset =
                    (drop_rsv_start + (n_layers - 1) * batch_n * hy_h * bi) * d.ts() + li * drop_rsv_size;
                let x = d.mat(ws, hid_shift + dhd_off, hy_stride);
                d.dropout(dd, batch_n, hy_h * bi, x, x, rs, drop_rsv_offset, true);
            }
        }

        let mut bacc = batch_n;
        let mut baccbi = 0;
        for ti in (0..seq_len).rev() {
            bacc -= in_n[ti];
            for ri in 0..bi {
                let cur_time = if ri == 0 { ti } else { seq_len - 1 - ti };
                let cur_batch = if ri == 0 { bacc } else { baccbi };
                let offset = hid_shift + cur_batch * hy_stride;
                if ti < seq_len - 1 {
                    use_time = if ri == 0 { ti + 1 } else { seq_len - 1 - ti };
                    pre_batch = if ri == 0 { bacc + in_n[ti] } else { baccbi - in_n[seq_len - 2 - ti] };
                }
                if ti > 0 {
                    use_time2 = if ri == 0 { ti } else { seq_len - ti };
                    pre_batch2 = if ri == 0 { bacc - in_n[ti - 1] } else { baccbi + in_n[seq_len - 1 - ti] };
                }
                let n_cur = in_n[cur_time];
                if n_cur == 0 {
                    continue;
                }
                let dh = offset + dhd_off + ri * hy_h;
                if ti == seq_len - 1 {
                    if b.dhy != 0 {
                        let dhy = d.mat(b.dhy, hx_shift + ri * hy_n * hy_h, uni_stride);
                        d.op(Kind::Add, n_cur, hy_h, one, dhy, wsm!(dh), n_cur, wsm!(dh))?;
                    }
                } else {
                    let n_use = in_n[use_time];
                    if ri == 0 && b.dhy != 0 && n_cur > n_use {
                        let rows = n_cur - n_use;
                        let dhy = d.mat(b.dhy, hx_shift + ri * hy_n * hy_h + n_use * hy_h, uni_stride);
                        let o = dh + n_use * hy_stride;
                        d.op(Kind::Add, rows, hy_h, one, dhy, wsm!(o), rows, wsm!(o))?;
                    }
                    let pretime_shift = li * batch_n * hy_stride + pre_batch * hy_stride + ri * wei_len;
                    if n_use > 0 {
                        if r.mode == miopenGRU {
                            let hs = pretime_shift - ri * 2 * hy_h + dhd_off;
                            d.op(Kind::Mul, n_use, hy_h, acc, wsm!(hs), rsm!(pretime_shift + act2), n_use, wsm!(dh))?;
                            d.copy(
                                n_use,
                                hy_h,
                                wsm!(pretime_shift + 2 * hy_h),
                                wsm!(offset + ri * wei_len + 2 * hy_h),
                            )?;
                            d.copy(n_use, hy_h, rsm!(hs + act2), wsm!(pretime_shift + 2 * hy_h))?;
                        }
                        d.gemm(
                            (false, false),
                            (n_use, hy_h, wei_len),
                            (hy_stride, uni_stride, hy_stride),
                            1.0,
                            (ws, pretime_shift),
                            (w, weitime_shift + ri * wei_len * uni_stride),
                            (ws, dh),
                        )?;
                        if r.mode == miopenGRU {
                            d.copy(
                                n_use,
                                hy_h,
                                wsm!(offset + ri * wei_len + 2 * hy_h),
                                wsm!(pretime_shift + 2 * hy_h),
                            )?;
                        }
                    }
                }

                let g = offset + ri * wei_len;
                match r.mode {
                    miopenRNNRELU | miopenRNNTANH => {
                        d.activ_bwd(activ, n_cur, hy_h, rsm!(g + act2), wsm!(g), rsm!(g), wsm!(g))?;
                    }
                    miopenLSTM if lstm_kernel => {
                        let n_use = in_n[use_time];
                        d.lstm_bwd(LstmBwd {
                            cx: b.cx,
                            dcy: b.dcy,
                            rs: d.at(rs, 0),
                            ws: d.at(ws, 0),
                            hy_h: hy_h as i64,
                            hy_stride: hy_stride as i64,
                            cx_offset: (hx_shift + ri * hy_n * hy_h) as i64,
                            dcy_offset: (hx_shift + ri * hy_n * hy_h) as i64,
                            i_offset: g as i64,
                            f_offset: (g + hy_h) as i64,
                            o_offset: (g + 2 * hy_h) as i64,
                            c_offset: (g + 3 * hy_h) as i64,
                            activ_cell_offset: ((li * batch_n + cur_batch) * bi * hy_h + ri * hy_h + act2) as i64,
                            cell_offset_pre: (li * batch_n * hy_stride
                                + pre_batch2 * hy_stride
                                + bi * wei_len
                                + ri * hy_h) as i64,
                            di_offset: g as i64,
                            df_offset: (g + hy_h) as i64,
                            do_offset: (g + 2 * hy_h) as i64,
                            dc_offset: (g + 3 * hy_h) as i64,
                            dcell_offset: (offset + bi * wei_len + ri * hy_h) as i64,
                            dcell_offset_pre: (li * batch_n * hy_stride
                                + pre_batch * hy_stride
                                + bi * wei_len
                                + ri * hy_h) as i64,
                            dhidden_offset: dh as i64,
                            f_offset_pre: (li * batch_n * hy_stride + pre_batch * hy_stride + hy_h + ri * wei_len)
                                as i64,
                            use_cx: i32::from(b.cx != 0),
                            use_dcy: i32::from(b.dcy != 0),
                            is_seq_begin: i32::from(ti == 0),
                            is_seq_end: i32::from(ti == seq_len - 1),
                            direction: ri as i32,
                            cur_batch: n_cur as i32,
                            use_batch: n_use as i32,
                            use_batch2: in_n[use_time2] as i32,
                        })?;
                    }
                    miopenLSTM => {
                        let t = Step { li, ti, ri, offset, cur_time, use_time, pre_batch, use_time2, pre_batch2 };
                        lstm_fundamental_bwd(d, s, b, &t)?;
                    }
                    _ => {
                        let t = Step { li, ti, ri, offset, cur_time, use_time, pre_batch, use_time2, pre_batch2 };
                        gru_bwd(d, s, b, &t)?;
                    }
                }
            }
            baccbi += in_n[seq_len - 1 - ti];
        }

        if b.dhx != 0 || (r.mode == miopenLSTM && b.dcx != 0) {
            let mut bacc = 0;
            let mut baccbi = batch_n;
            for ti in 0..seq_len {
                baccbi -= in_n[seq_len - 1 - ti];
                for ri in 0..bi {
                    let cur_time = if ri == 0 { ti } else { seq_len - 1 - ti };
                    let cur_batch = if ri == 0 { bacc } else { baccbi };
                    use_time = 0;
                    let mut use_batch = 0;
                    if ti > 0 {
                        use_time = if ri == 0 { ti - 1 } else { seq_len - ti };
                        use_batch = in_n[use_time];
                    }
                    if in_n[cur_time] <= use_batch {
                        continue;
                    }
                    let rows = in_n[cur_time] - use_batch;
                    let pretime_shift = li * batch_n * hy_stride + cur_batch * hy_stride;
                    let p = pretime_shift + use_batch * hy_stride;
                    let hxo = hx_shift + ri * hy_n * hy_h + use_batch * hy_h;
                    if b.dhx != 0 {
                        if r.mode == miopenGRU {
                            let dst = rsm!(p + dhd_off + ri * hy_h + act2);
                            d.op(
                                Kind::Mul,
                                rows,
                                hy_h,
                                one,
                                wsm!(p + 2 * hy_h + ri * wei_len),
                                rsm!(p + hy_h + ri * wei_len + act2),
                                rows,
                                dst,
                            )?;
                            d.gemm(
                                (false, false),
                                (rows, hy_h, hy_h),
                                (hy_stride, uni_stride, uni_stride),
                                0.0,
                                (rs, p + dhd_off + ri * hy_h + act2),
                                (w, weitime_shift + 2 * hy_h * uni_stride + ri * wei_len * uni_stride),
                                (b.dhx, hxo),
                            )?;
                            let dhx = d.mat(b.dhx, hxo, uni_stride);
                            d.op(
                                Kind::Mul,
                                rows,
                                hy_h,
                                acc,
                                wsm!(p + dhd_off + ri * hy_h),
                                rsm!(p + ri * wei_len + act2),
                                rows,
                                dhx,
                            )?;
                        }
                        d.gemm(
                            (false, false),
                            (rows, hy_h, wei_len_t),
                            (hy_stride, uni_stride, uni_stride),
                            1.0,
                            (ws, p + ri * wei_len),
                            (w, weitime_shift + ri * wei_len * uni_stride),
                            (b.dhx, hxo),
                        )?;
                    }
                    if r.mode == miopenLSTM && b.dcx != 0 {
                        let dcx = d.mat(b.dcx, hxo, uni_stride);
                        let f_gate = p + hy_h + ri * wei_len + if lstm_kernel { 0 } else { act2 };
                        d.op(Kind::Mul, rows, hy_h, acc, wsm!(p + bi * wei_len + ri * hy_h), rsm!(f_gate), rows, dcx)?;
                    }
                }
                bacc += in_n[ti];
            }
        }
    }

    if s.skip {
        let dx = d.mat(b.dx, 0, in_stride);
        d.copy(batch_n, hy_h, wsm!(0), dx)?;
        for gi in 1..s.n_hidden * bi {
            d.op(Kind::Add, batch_n, hy_h, one, wsm!(gi * hy_h), dx, batch_n, dx)?;
        }
        Ok(())
    } else {
        d.gemm(
            (false, false),
            (batch_n, in_h, wei_len * bi),
            (hy_stride, in_stride, in_stride),
            0.0,
            (ws, 0),
            (w, 0),
            (b.dx, 0),
        )
    }
}

/// One time step and direction of the backward loop, with MIOpen's running indices.
struct Step {
    li: usize,
    ti: usize,
    ri: usize,
    offset: usize,
    cur_time: usize,
    use_time: usize,
    pre_batch: usize,
    use_time2: usize,
    pre_batch2: usize,
}

/// The LSTM cell's backward for algorithms other than `miopenRNNdefault` (`ocl/rnnocl.cpp:4874-5180`).
fn lstm_fundamental_bwd(d: &Sim, s: &Shape, b: &BwdData, t: &Step) -> R {
    let (hy_h, bi, hy_n, batch_n) = (s.hy_h, s.bi, s.hy_n, s.batch_n);
    let hy_stride = hy_h * bi * s.ws_scale;
    let wei_len = hy_h * 4;
    let dhd_off = bi * hy_h * 5;
    let act2 = s.layers * batch_n * hy_stride;
    let (ws, rs) = (b.ws, b.rs);
    let (li, ti, ri, offset) = (t.li, t.ti, t.ri, t.offset);
    let hx_shift = li * hy_n * hy_h * bi;
    let seq_len = s.in_n.len();
    let n_cur = s.in_n[t.cur_time];
    let wsm = |o: usize| d.mat(ws, o, hy_stride);
    let rsm = |o: usize| d.mat(rs, o, hy_stride);
    let hxm = |p: u64, o: usize| d.mat(p, o, hy_h);
    let one = [1.0, 1.0, 0.0];
    let g = offset + ri * wei_len;
    let cell = offset + bi * wei_len + ri * hy_h;
    let dh = offset + dhd_off + ri * hy_h;
    let gs = hx_shift + ri * hy_n * hy_h;

    d.op(Kind::Mul, n_cur, hy_h, one, wsm(dh), rsm(g + 2 * hy_h + act2), n_cur, wsm(cell))?;
    d.activ_bwd(Kind::Tanh, n_cur, hy_h, rsm(cell + act2), wsm(cell), rsm(cell), wsm(cell))?;
    if ti == seq_len - 1 {
        if b.dcy != 0 {
            d.op(Kind::Add, n_cur, hy_h, one, hxm(b.dcy, gs), wsm(cell), n_cur, wsm(cell))?;
        }
    } else {
        let n_use = s.in_n[t.use_time];
        if ri == 0 && b.dcy != 0 && n_cur > n_use {
            let rows = n_cur - n_use;
            let o = cell + n_use * hy_stride;
            d.op(Kind::Add, rows, hy_h, one, hxm(b.dcy, gs + n_use * hy_h), wsm(o), rows, wsm(o))?;
        }
        let pretime_shift = li * batch_n * hy_stride + t.pre_batch * hy_stride;
        let rows = n_use;
        let pre_cell = wsm(pretime_shift + bi * wei_len + ri * hy_h);
        let pre_f = rsm(pretime_shift + hy_h + ri * wei_len + act2);
        d.op(Kind::Mul, rows, hy_h, [1.0, 1.0, 1.0], pre_cell, pre_f, rows, wsm(cell))?;
    }
    if ti == 0 {
        if b.cx != 0 {
            d.op(Kind::Mul, n_cur, hy_h, one, wsm(cell), hxm(b.cx, gs), n_cur, wsm(g + hy_h))?;
        }
    } else {
        let n_use2 = s.in_n[t.use_time2];
        if ri == 1 && b.cx != 0 && n_cur > n_use2 {
            let rows = n_cur - n_use2;
            let o = n_use2 * hy_stride;
            let c = hxm(b.cx, gs + n_use2 * hy_h);
            d.op(Kind::Mul, rows, hy_h, one, wsm(cell + o), c, rows, wsm(g + hy_h + o))?;
        }
        if n_use2 > 0 {
            let pretime_shift = li * batch_n * hy_stride + t.pre_batch2 * hy_stride;
            let pre = rsm(pretime_shift + bi * wei_len + ri * hy_h);
            d.op(Kind::Mul, n_use2, hy_h, one, wsm(cell), pre, n_use2, wsm(g + hy_h))?;
        }
    }
    d.op(Kind::Mul, n_cur, hy_h, one, wsm(cell), rsm(g + 3 * hy_h + act2), n_cur, wsm(g))?;
    d.op(Kind::Mul, n_cur, hy_h, one, wsm(dh), rsm(cell + act2), n_cur, wsm(g + 2 * hy_h))?;
    d.op(Kind::Mul, n_cur, hy_h, one, wsm(cell), rsm(g + act2), n_cur, wsm(g + 3 * hy_h))?;
    let c = g + 3 * hy_h;
    d.activ_bwd(Kind::Tanh, n_cur, hy_h, rsm(c + act2), wsm(c), rsm(c), wsm(c))?;
    d.activ_bwd(Kind::Sigmoid, n_cur, 3 * hy_h, rsm(g + act2), wsm(g), rsm(g), wsm(g))
}

/// The GRU cell's backward (`ocl/rnnocl.cpp:5181-5400`); it writes `dc~ r'` into the reserve space's hidden slot,
/// which backward weights reads.
fn gru_bwd(d: &Sim, s: &Shape, b: &BwdData, t: &Step) -> R {
    let (hy_h, bi, hy_n, batch_n) = (s.hy_h, s.bi, s.hy_n, s.batch_n);
    let hy_stride = hy_h * bi * s.ws_scale;
    let wei_len = hy_h * 3;
    let dhd_off = bi * hy_h * 3;
    let act2 = s.layers * batch_n * hy_stride;
    let (ws, rs) = (b.ws, b.rs);
    let (li, ti, ri, offset) = (t.li, t.ti, t.ri, t.offset);
    let hid_shift = li * batch_n * hy_stride;
    let hx_shift = li * hy_n * hy_h * bi;
    let n_cur = s.in_n[t.cur_time];
    let wsm = |o: usize| d.mat(ws, o, hy_stride);
    let rsm = |o: usize| d.mat(rs, o, hy_stride);
    let g = offset + ri * wei_len;
    let c = g + 2 * hy_h;
    let dh = offset + dhd_off + ri * hy_h;
    let gs = hx_shift + ri * hy_n * hy_h;
    let one = [1.0, 1.0, 0.0];

    d.op(Kind::Mul, n_cur, hy_h, [1.0, -1.0, 0.0], wsm(dh), rsm(g + act2), n_cur, wsm(c))?;
    d.op(Kind::Add, n_cur, hy_h, one, wsm(dh), wsm(c), n_cur, wsm(c))?;
    d.activ_bwd(Kind::Tanh, n_cur, hy_h, rsm(c + act2), wsm(c), rsm(c), wsm(c))?;
    d.op(Kind::Mul, n_cur, hy_h, one, wsm(c), rsm(dh + act2), n_cur, wsm(g + hy_h))?;
    d.op(Kind::Mul, n_cur, hy_h, one, wsm(c), rsm(g + hy_h + act2), n_cur, rsm(dh + act2))?;
    if ti == 0 {
        if b.hx != 0 {
            d.op(Kind::Mul, n_cur, hy_h, one, d.mat(b.hx, gs, hy_h), wsm(dh), n_cur, wsm(g))?;
        }
    } else {
        let n_use2 = s.in_n[t.use_time2];
        if ri == 1 && b.hx != 0 && n_cur > n_use2 {
            let rows = n_cur - n_use2;
            let o = n_use2 * hy_stride;
            let h = d.mat(b.hx, gs + n_use2 * hy_h, hy_h);
            d.op(Kind::Mul, rows, hy_h, one, h, wsm(dh + o), rows, wsm(g + o))?;
        }
        if n_use2 > 0 {
            let pre = rsm(hid_shift + t.pre_batch2 * hy_stride + dhd_off + ri * hy_h);
            d.op(Kind::Mul, n_use2, hy_h, one, pre, wsm(dh), n_use2, wsm(g))?;
        }
    }
    d.op(Kind::Mul, n_cur, hy_h, [-1.0, 1.0, 1.0], rsm(c + act2), wsm(dh), n_cur, wsm(g))?;
    d.activ_bwd(Kind::Sigmoid, n_cur, 2 * hy_h, rsm(g + act2), wsm(g), rsm(g), wsm(g))
}

/// The buffers of a backward weights call.
pub struct BwdWeights<'s> {
    pub s: &'s Shape,
    pub x: u64,
    pub hx: u64,
    pub dw: u64,
    /// The elements of `dw` (`GetParamsSize`), all of which are zeroed first.
    pub dw_elems: usize,
    pub ws: u64,
    /// The workspace's bytes.
    pub ws_size: usize,
    pub rs: u64,
}

pub fn backward_weights(d: &Sim, r: &Net, b: &BwdWeights) -> R {
    let s = b.s;
    let (in_n, batch_n, seq_len) = (&s.in_n, s.batch_n, s.in_n.len());
    let (hy_n, hy_h, bi) = (s.hy_n, s.hy_h, s.bi);
    let in_h = s.in_h;
    let n_layers = r.layers;
    let in_stride = s.in_stride;
    let hy_stride = hy_h * bi * s.ws_scale;
    let wei_stride = hy_h * bi * s.n_hidden;
    let uni_stride = hy_h;
    let bi_stride = hy_h * bi;
    let act2 = n_layers * batch_n * hy_stride;
    let use_dropout = s.dropout.is_some();
    let wei_shift_bias = (in_h + hy_h + (bi * hy_h + hy_h) * (n_layers - 1)) * wei_stride;
    let (ws, rs, dw, x, hx) = (b.ws, b.rs, b.dw, b.x, b.hx);
    macro_rules! wsm {
        ($o:expr) => {
            d.mat(ws, $o, hy_stride)
        };
    }

    d.zero(dw, 0, b.dw_elems)?;
    let wei_len = hy_h * s.n_hidden;
    let hid_off = match r.mode {
        miopenLSTM => bi * hy_h * 5,
        miopenGRU => bi * hy_h * 3,
        _ => act2,
    };
    let wgemm = |d: &Sim, (m, n, k): (usize, usize, usize), (lda, ldb, ldc), a: (u64, usize), bb: (u64, usize), c| {
        d.gemm((true, false), (m, n, k), (lda, ldb, ldc), 1.0, a, bb, (dw, c))
    };

    for li in 0..n_layers {
        let hid_shift = li * batch_n * hy_stride;
        let dw_bias_offset = wei_shift_bias + li * 2 * wei_stride;
        if li == 0 {
            if !s.skip {
                wgemm(d, (wei_len * bi, in_h, batch_n), (hy_stride, in_stride, in_stride), (ws, 0), (x, 0), 0)?;
            }
        } else {
            let wei_shift = (in_h + hy_h) * wei_stride + (li - 1) * (bi * hy_h + hy_h) * wei_stride;
            let prelayer_shift = if use_dropout {
                s.drop_rsv_start(r) + (li - 1) * batch_n * hy_h * bi
            } else {
                (li - 1) * batch_n * hy_stride + hid_off
            };
            wgemm(
                d,
                (wei_len * bi, hy_h * bi, batch_n),
                (hy_stride, if use_dropout { hy_h * bi } else { hy_stride }, bi_stride),
                (ws, hid_shift),
                (rs, prelayer_shift),
                wei_shift,
            )?;
        }

        if r.has_bias() {
            // ReducAddBias (`ocl/rnnocl.cpp:89-218`, `:6180-6207`); a copy of the one row.
            if batch_n != 1 {
                reduce_bias(d, b, (hid_shift, hy_stride), dw_bias_offset, wei_stride)?;
            } else {
                d.copy(1, wei_stride, wsm!(hid_shift), d.mat(dw, dw_bias_offset, wei_stride))?;
            }
        }

        if r.mode == miopenGRU {
            for ri in 0..bi {
                let src = d.mat(rs, hid_shift + hid_off + ri * hy_h + act2, hy_stride);
                d.copy(batch_n, hy_h, src, wsm!(hid_shift + 2 * hy_h + ri * wei_len))?;
            }
        }

        // The hidden bias gradient of every row, hx or not (MIOpen's sums only rows with a previous step in their
        // direction when hx is null: a deliberate deviation).
        if r.has_bias() {
            let wei_shift = wei_shift_bias + li * 2 * wei_stride + wei_stride;
            if r.mode == miopenGRU {
                let dwm = d.mat(dw, wei_shift, wei_stride);
                d.squash(batch_n, wei_stride, [1.0, 1.0, 0.0], dwm, wsm!(hid_shift), dwm)?;
            } else {
                let src = d.mat(dw, dw_bias_offset, wei_stride);
                d.copy(1, wei_stride, src, d.mat(dw, dw_bias_offset + wei_stride, wei_stride))?;
            }
        }

        let hx_shift = li * hy_n * bi_stride;
        let wei_shift = in_h * wei_stride + li * (bi * hy_h + hy_h) * wei_stride;
        let comb_check = seq_len <= 2 || in_n[0] == in_n[seq_len - 2];
        if comb_check {
            for ri in 0..bi {
                let mut hid_shift = if ri == 0 { hid_shift } else { hid_shift + in_n[0] * (seq_len - 1) * hy_stride };
                let cur_time = if ri == 0 { 0 } else { seq_len - 1 };
                let wo = wei_shift + ri * wei_len * uni_stride;
                if in_n[cur_time] > 0 && hx != 0 {
                    let a = (ws, hid_shift + ri * wei_len);
                    let shape = (wei_len, hy_h, in_n[cur_time]);
                    wgemm(d, shape, (hy_stride, uni_stride, uni_stride), a, (hx, hx_shift + ri * hy_n * hy_h), wo)?;
                }
                if seq_len > 1 {
                    let last = in_n[seq_len - 1];
                    if ri == 1 && hx != 0 && in_n[0] > last {
                        let a = (ws, hid_shift + ri * wei_len - (in_n[0] - last) * hy_stride);
                        let bb = (hx, hx_shift + ri * hy_n * hy_h + last * hy_h);
                        wgemm(d, (wei_len, hy_h, in_n[0] - last), (hy_stride, uni_stride, uni_stride), a, bb, wo)?;
                    }
                    let base = li * batch_n * hy_stride;
                    hid_shift = if ri == 0 { base + in_n[0] * hy_stride } else { base };
                    let pretime_shift = if ri == 0 { base + hid_off } else { base + in_n[0] * hy_stride + hid_off };
                    let rows = in_n[0] * (seq_len - 2) + last;
                    let a = (ws, hid_shift + ri * wei_len);
                    let bb = (rs, pretime_shift + ri * hy_h);
                    wgemm(d, (wei_len, hy_h, rows), (hy_stride, hy_stride, uni_stride), a, bb, wo)?;
                }
            }
        } else {
            let mut bacc = 0;
            let mut baccbi = batch_n;
            let (mut use_time, mut pre_batch) = (0, 0);
            for ti in 0..seq_len {
                baccbi -= in_n[seq_len - 1 - ti];
                for ri in 0..bi {
                    let hid_shift = li * batch_n * hy_stride + if ri == 0 { bacc } else { baccbi } * hy_stride;
                    let cur_time = if ri == 0 { ti } else { seq_len - 1 - ti };
                    if ti > 0 {
                        pre_batch = if ri == 0 { bacc - in_n[ti - 1] } else { baccbi + in_n[seq_len - 1 - ti] };
                        use_time = if ri == 0 { ti } else { seq_len - ti };
                    }
                    let n_cur = in_n[cur_time];
                    if n_cur == 0 {
                        continue;
                    }
                    let wo = wei_shift + ri * wei_len * uni_stride;
                    if ti == 0 {
                        if hx != 0 {
                            let a = (ws, hid_shift + ri * wei_len);
                            let bb = (hx, hx_shift + ri * hy_n * hy_h);
                            wgemm(d, (wei_len, hy_h, n_cur), (hy_stride, uni_stride, uni_stride), a, bb, wo)?;
                        }
                    } else {
                        let n_use = in_n[use_time];
                        if ri == 1 && hx != 0 && n_cur > n_use {
                            let a = (ws, hid_shift + ri * wei_len + n_use * hy_stride);
                            let bb = (hx, hx_shift + ri * hy_n * hy_h + n_use * hy_h);
                            wgemm(d, (wei_len, hy_h, n_cur - n_use), (hy_stride, uni_stride, uni_stride), a, bb, wo)?;
                        }
                        let pretime_shift = li * batch_n * hy_stride + pre_batch * hy_stride + hid_off;
                        if n_use > 0 {
                            let a = (ws, hid_shift + ri * wei_len);
                            let bb = (rs, pretime_shift + ri * hy_h);
                            wgemm(d, (wei_len, hy_h, n_use), (hy_stride, hy_stride, uni_stride), a, bb, wo)?;
                        }
                    }
                }
                bacc += in_n[ti];
            }
        }
    }
    Ok(())
}

/// ReducAddBias (`ocl/rnnocl.cpp:89-218`): dw at `dw_off` plus the sum of the `batch_n` rows of the workspace at
/// `(ws_off, ws_stride)`, by the process's `MIOPEN_RNNWRW_REDUCTION` (1 when unset): 0 the squashed OpTensor add,
/// 1 the ReduceTensor, 2 rocBLAS's GEMM of a row of ones by the rows (beta 1), 3 rocBLAS's `rocblas_sgemv` of the
/// rows by ones, other values nothing.
fn reduce_bias(d: &Sim, b: &BwdWeights, (ws_off, ws_stride): (usize, usize), dw_off: usize, cols: usize) -> R {
    reduce_rows_into(d, (b.ws, ws_off, ws_stride), b.s.batch_n, (b.dw, dw_off), cols)
}

/// ReducAddBias's body: `rows` rows of `cols` at `(ws, ws_off, ws_stride)` added onto the row at `(dw, dw_off)`.
fn reduce_rows_into(
    d: &Sim,
    (ws, ws_off, ws_stride): (u64, usize, usize),
    rows: usize,
    (dwp, dw_off): (u64, usize),
    cols: usize,
) -> R {
    let (x, dw) = (d.mat(ws, ws_off, ws_stride), d.mat(dwp, dw_off, cols));
    let algo = std::env::var("MIOPEN_RNNWRW_REDUCTION").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(1);
    match algo {
        0 => d.squash(rows, cols, [0.0, 1.0, 1.0], dw, x, dw),
        1 => {
            d.reduce_rows(rows, cols, x, dw);
            Ok(())
        }
        2 => {
            let ones = d.buf(vec![1.0; rows]);
            d.gemm(
                (false, false),
                (1, cols, rows),
                (rows, ws_stride, cols),
                1.0,
                (ones, 0),
                (ws, ws_off),
                (dwp, dw_off),
            )
        }
        3 => {
            let tail = |p: u64| {
                let (i, o) = Sim::loc(p);
                d.bufs.borrow()[i][o..].to_vec()
            };
            let (ha, hy) = (tail(x.p), tail(dw.p));
            let (pa, px, py) = (dev(&ha), dev(&vec![1f32; rows]), dev(&hy));
            d.rb.sgemv((cols, rows), pa, ws_stride, px, py);
            let out = peek::<f32>(py, hy.len());
            let (i, o) = Sim::loc(dw.p);
            d.bufs.borrow_mut()[i][o..].copy_from_slice(&out);
            for p in [pa, px, py] {
                free(p);
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// A modular layout (`rnn/tmp_buffer_utils.hpp`, one direction): per layer `6 H` elements per row (gates I, F, O,
/// G, the cell, the hidden state), the reserve's activated cells after all layers, MIOpen's weights.
pub struct Lay {
    pub h: usize,
    pub in_vec: usize,
    pub layers: usize,
    pub batches: Vec<usize>,
    sums: Vec<usize>,
    pub hy_n: usize,
    pub bias: bool,
}

impl Lay {
    pub fn new(h: usize, in_vec: usize, layers: usize, batches: Vec<usize>, hy_n: usize, bias: bool) -> Self {
        let mut sums = vec![0; batches.len() + 1];
        for (t, &b) in batches.iter().enumerate() {
            sums[t + 1] = sums[t] + b;
        }
        Self { h, in_vec, layers, batches, sums, hy_n, bias }
    }
    fn seq(&self) -> usize {
        self.batches.len()
    }
    pub fn total(&self) -> usize {
        self.sums[self.seq()]
    }
    fn sum(&self, t: usize) -> usize {
        self.sums[t]
    }
    fn gate(&self, l: usize, b: usize) -> usize {
        (l * self.total() + b) * 6 * self.h
    }
    fn gas(&self, l: usize, b: usize, k: usize) -> usize {
        self.gate(l, b) + k * self.h
    }
    fn ht(&self, l: usize, b: usize) -> usize {
        self.gas(l, b, 5)
    }
    fn act(&self, l: usize, b: usize) -> usize {
        6 * self.h * self.total() * self.layers + (l * self.total() + b) * self.h
    }
    pub fn ws_elems(&self) -> usize {
        6 * self.h * self.total() * self.layers
    }
    pub fn rs_elems(&self) -> usize {
        7 * self.h * self.total() * self.layers
    }
    fn hx(&self, l: usize, b: usize) -> usize {
        (l * self.hy_n + b) * self.h
    }
    fn xvec(&self, l: usize) -> usize {
        if l == 0 { self.in_vec } else { self.h }
    }
    fn wx(&self, l: usize) -> usize {
        if l == 0 { 0 } else { 4 * self.h * (self.in_vec + self.h) + (l - 1) * 8 * self.h * self.h }
    }
    fn wh(&self, l: usize) -> usize {
        self.wx(l) + 4 * self.h * self.xvec(l)
    }
    fn bx(&self, l: usize) -> usize {
        4 * self.h * (self.in_vec + self.h) + (self.layers - 1) * 8 * self.h * self.h + l * 8 * self.h
    }
    fn bh(&self, l: usize) -> usize {
        self.bx(l) + 4 * self.h
    }
}

/// `roundedDynamicLengths` (`rnn/algorithms/dynamic_algo_utils.hpp`): the dynamic solvers' virtual length.
pub fn rounded_len(seq: usize) -> usize {
    let lb = seq.next_power_of_two();
    let mut mask = lb;
    for _ in 0..4 {
        mask = (mask >> 1) | lb;
    }
    let mut len = seq & mask & !3;
    if seq > len {
        len += (lb >> 4).max(4);
    }
    len
}

/// `RnnBaseFunctions::FWD_GEMM` (`rnn/base_ops.hpp`): `c[m, 4H] (+)= a[m, k] W[4H, k]^T`.
fn fwd_gemm(
    d: &Sim,
    m: usize,
    k: usize,
    (a, ao, lda): (u64, usize, usize),
    w: (u64, usize),
    c: (u64, usize),
    h: usize,
) -> R {
    if m == 0 {
        return Ok(());
    }
    d.gemm((false, true), (m, 4 * h, k), (lda, k, 6 * h), 1.0, (a, ao), w, c)
}

/// `BWD_GEMM_Hidden_Prop`: `c[m, n] (+)= g[m, 4H] W[4H, n]`.
fn bwd_gemm(
    d: &Sim,
    m: usize,
    n: usize,
    g: (u64, usize),
    w: (u64, usize),
    (c, co, ldc): (u64, usize, usize),
    h: usize,
    beta: f32,
) -> R {
    if m == 0 {
        return Ok(());
    }
    d.gemm((false, false), (m, n, 4 * h), (6 * h, n, ldc), beta, g, w, (c, co))
}

/// `BWWei_GEMM`: `dw[4H, n] += g[k, 4H]^T a[k, n]`.
fn wei_gemm(
    d: &Sim,
    k: usize,
    n: usize,
    g: (u64, usize),
    (a, ao, lda): (u64, usize, usize),
    dw: (u64, usize),
    h: usize,
) -> R {
    if k == 0 {
        return Ok(());
    }
    d.gemm((true, false), (4 * h, n, k), (6 * h, lda, n), 1.0, g, (a, ao), dw)
}

/// `MaskedPow2Range` over the steps (smallest power first) as row chunks.
fn pow2_chunks(lay: &Lay) -> Vec<(usize, usize)> {
    let (steps, mut t, mut out) = (lay.seq(), 0, vec![]);
    for bit in 0..usize::BITS {
        let step = 1usize << bit;
        if steps & step != 0 {
            let end = if t + step == steps { lay.total() } else { lay.sum(t + step) };
            out.push((lay.sum(t), end - lay.sum(t)));
            t += step;
        }
    }
    out
}

/// The dynamic `PropHiddenY`'s chunks: largest power first.
fn pow2_chunks_desc(lay: &Lay) -> Vec<(usize, usize)> {
    let (steps, mut t, mut step, mut out) = (lay.seq(), 0, lay.seq().next_power_of_two(), vec![]);
    while t < steps {
        if (steps - t) & step != 0 {
            let end = if t + step == steps { lay.total() } else { lay.sum(t + step) };
            out.push((lay.sum(t), end - lay.sum(t)));
            t += step;
        }
        step >>= 1;
    }
    out
}

/// Packed rows of the real batches `in_n` to and from their sequence-major padded copy (`in_n[0]` rows a step).
fn convert(d: &Sim, in_n: &[usize], vec: usize, pk: u64, pad: u64, to_padded: bool) -> R {
    let mut row = 0;
    for (t, &n) in in_n.iter().enumerate() {
        let (p, q) = (d.mat(pk, row * vec, vec), d.mat(pad, t * in_n[0] * vec, vec));
        if to_padded { d.copy(n, vec, p, q) } else { d.copy(n, vec, q, p) }?;
        row += n;
    }
    Ok(())
}

/// The buffers of a modular forward; `ws` holds the dynamic solver's padded x and y.
pub struct MFwd {
    pub x: u64,
    pub hx: u64,
    pub cx: u64,
    pub w: u64,
    pub y: u64,
    pub hy: u64,
    pub cy: u64,
    pub ws: u64,
    pub rs: u64,
}

/// One step's `LSTMForwardHiddenStateUpdate` of a modular layout (training unless `inference`).
fn lstm_step(d: &Sim, lay: &Lay, a: &MFwd, buf: u64, l: usize, t: usize, pre: usize, inference: bool) -> R {
    let (h, off) = (lay.h, lay.sum(t));
    d.lstm_fwd(LstmFwd {
        cx: a.cx,
        rs: buf,
        hy_h: h as i64,
        hy_stride: 6 * h as i64,
        cx_offset: lay.hx(l, 0) as i64,
        i_offset: lay.gas(l, off, 0) as i64,
        f_offset: lay.gas(l, off, 1) as i64,
        o_offset: lay.gas(l, off, 2) as i64,
        c_offset: lay.gas(l, off, 3) as i64,
        cell_offset: lay.gas(l, off, 4) as i64,
        cell_offset_pre: pre as i64,
        activ_cell_offset: lay.act(l, off) as i64,
        hidden_offset: lay.gas(l, off, 5) as i64,
        use_cx: i32::from(a.cx != 0),
        is_seq_begin: i32::from(t == 0),
        direction: 0,
        cur_batch: lay.batches[t] as i32,
        use_batch: lay.batches[t] as i32,
        inference: i32::from(inference),
    })
}

/// `RNNModularSingleStreamFWD::ComputeFWD` (`rnn/Solutions/fwd_s_stream.cpp`, steps of
/// `rnn/Solutions/Base/fw_data_modular.cpp`), or with `real` (the real batches; `lay` the virtual layout) the
/// dynamic solver's.
pub fn modular_forward(d: &Sim, lay: &Lay, a: &MFwd, real: Option<&[usize]>) -> R {
    let (h, rs) = (lay.h, a.rs);
    let (x, y) = match real {
        Some(rn) => {
            let tx = d.at(a.ws, lay.ws_elems());
            (tx, d.at(tx, rn[0] * rn.len() * lay.in_vec))
        }
        None => (a.x, a.y),
    };
    d.zero(rs, 0, lay.rs_elems())?;
    for p in [a.hy, a.cy] {
        if p != 0 {
            d.zero(p, 0, lay.layers * lay.hy_n * h)?;
        }
    }
    if let Some(rn) = real {
        d.zero(x, 0, lay.total() * lay.in_vec)?;
        convert(d, rn, lay.in_vec, a.x, x, true)?;
    }
    let chunks = if real.is_some() { pow2_chunks(lay) } else { vec![(0, lay.total())] };
    for (off, rows) in chunks {
        fwd_gemm(d, rows, lay.in_vec, (x, off * lay.in_vec, lay.in_vec), (a.w, 0), (rs, lay.gate(0, off)), h)?;
    }
    if lay.bias {
        for l in 0..lay.layers {
            let g = d.mat(rs, lay.gate(l, 0), 6 * h);
            for b in [lay.bh(l), lay.bx(l)] {
                d.op(Kind::Add, lay.total(), 4 * h, [1.0, 1.0, 0.0], g, d.mat(a.w, b, 4 * h), 1, g)?;
            }
        }
    }
    let rb = real.unwrap_or(&lay.batches);
    let seq = rb.len();
    for l in 0..lay.layers {
        if l != 0 {
            let chunks = if real.is_some() { pow2_chunks_desc(lay) } else { vec![(0, lay.total())] };
            for (off, rows) in chunks {
                fwd_gemm(d, rows, h, (rs, lay.ht(l - 1, off), 6 * h), (a.w, lay.wx(l)), (rs, lay.gate(l, off)), h)?;
            }
        }
        for t in 0..seq {
            if t == 0 {
                if a.hx != 0 {
                    let hx = (a.hx, lay.hx(l, 0), h);
                    fwd_gemm(d, lay.batches[0], h, hx, (a.w, lay.wh(l)), (rs, lay.gate(l, 0)), h)?;
                }
            } else {
                let hp = (rs, lay.ht(l, lay.sum(t - 1)), 6 * h);
                fwd_gemm(d, lay.batches[t], h, hp, (a.w, lay.wh(l)), (rs, lay.gate(l, lay.sum(t))), h)?;
            }
            let pre = lay.gas(l, lay.sum(t.saturating_sub(1)), 4);
            lstm_step(d, lay, a, rs, l, t, pre, false)?;
            if a.hy != 0 || a.cy != 0 {
                let gap = if t == seq - 1 { rb[t] } else { rb[t] - rb[t + 1] };
                let gap_off = if t == seq - 1 { 0 } else { rb[t] - gap };
                let row = lay.sum(t) + gap_off;
                for (p, k) in [(a.hy, 5), (a.cy, 4)] {
                    if p != 0 && gap > 0 {
                        d.copy(gap, h, d.mat(rs, lay.gas(l, row, k), 6 * h), d.mat(p, lay.hx(l, gap_off), h))?;
                    }
                }
            }
        }
    }
    d.copy(lay.total(), h, d.mat(rs, lay.ht(lay.layers - 1, 0), 6 * h), d.mat(y, 0, h))?;
    if let Some(rn) = real {
        convert(d, rn, h, a.y, y, false)?;
    }
    Ok(())
}

/// `RNNForwardMS` (`ocl/rnnocl.cpp:260-1178`) into `buf`, in an order its events allow: per layer the biases (the
/// input bias then the hidden one onto the zeroed buffer), then per chunk of `ceil(steps / 16)` steps the chunk's
/// input GEMM and each step's hidden GEMM and update; hy and cy (layer 0's of one step under the spiral dispatch
/// too: zlocm's fix); y.
pub fn ms_forward(d: &Sim, lay: &Lay, a: &MFwd, buf: u64, buf_elems: usize, training: bool) -> R {
    let (h, seq) = (lay.h, lay.seq());
    d.zero(buf, 0, buf_elems)?;
    let cs = seq.div_ceil(16);
    for l in 0..lay.layers {
        if lay.bias {
            let g = d.mat(buf, lay.gate(l, 0), 6 * h);
            for b in [lay.bx(l), lay.bh(l)] {
                d.op(Kind::Add, lay.total(), 4 * h, [1.0, 1.0, 0.0], g, d.mat(a.w, b, 4 * h), 1, g)?;
            }
        }
    }
    for l in 0..lay.layers {
        let mut start = 0;
        while start < seq {
            let cnt = cs.min(seq - start);
            let b0 = lay.sum(start);
            let (x, xo, lda) = if l > 0 { (buf, lay.ht(l - 1, b0), 6 * h) } else { (a.x, b0 * lay.in_vec, lay.in_vec) };
            let k = lay.xvec(l);
            let m = lay.sum(start + cnt) - b0;
            d.gemm(
                (false, true),
                (m, 4 * h, k),
                (lda, k, 6 * h),
                1.0,
                (x, xo),
                (a.w, lay.wx(l)),
                (buf, lay.gate(l, b0)),
            )?;
            for t in start..start + cnt {
                let (p, po, lda) =
                    if t == 0 { (a.hx, lay.hx(l, 0), h) } else { (buf, lay.ht(l, lay.sum(t - 1)), 6 * h) };
                if t != 0 || a.hx != 0 {
                    let g = (buf, lay.gate(l, lay.sum(t)));
                    d.gemm(
                        (false, true),
                        (lay.batches[t], 4 * h, h),
                        (lda, h, 6 * h),
                        1.0,
                        (p, po),
                        (a.w, lay.wh(l)),
                        g,
                    )?;
                }
                let pre = if t == 0 { 0 } else { lay.gas(l, lay.sum(t - 1), 4) };
                lstm_step(d, lay, a, buf, l, t, pre, !training)?;
            }
            start += cnt;
        }
        if a.hy != 0 || a.cy != 0 {
            if lay.batches[0] < lay.hy_n {
                for p in [a.hy, a.cy] {
                    if p != 0 {
                        d.zero(p, lay.hx(l, lay.batches[0]), (lay.hy_n - lay.batches[0]) * h)?;
                    }
                }
            }
            for t in (0..seq).rev() {
                let copy = if t == seq - 1 { lay.batches[t] } else { lay.batches[t] - lay.batches[t + 1] };
                if copy > 0 {
                    let rel = lay.batches[t] - copy;
                    for (p, k) in [(a.hy, 5), (a.cy, 4)] {
                        if p != 0 {
                            let src = d.mat(buf, lay.gas(l, lay.sum(t) + rel, k), 6 * h);
                            d.copy(copy, h, src, d.mat(p, lay.hx(l, rel), h))?;
                        }
                    }
                }
            }
        }
    }
    d.copy(lay.total(), h, d.mat(buf, lay.ht(lay.layers - 1, 0), 6 * h), d.mat(a.y, 0, h))
}

/// The buffers of a modular backward.
pub struct MBwd {
    pub dy: u64,
    pub dhy: u64,
    pub dcy: u64,
    pub cx: u64,
    pub w: u64,
    pub dx: u64,
    pub dhx: u64,
    pub dcx: u64,
    pub ws: u64,
    pub rs: u64,
}

/// `RNNModularSingleStreamBWD::ComputeBWD`; with `chunked` the multi-stream one's per-chunk steps and per-chunk
/// `PropHiddenDy` and `PropDx` (`rnn/Solutions/bwd_multi_stream.cpp` `ChunkDispatch`, chunks of `ceil(steps / 16)`
/// from the last step), in an order its events allow (layer after layer from the top); with `real` the dynamic
/// solver's.
pub fn modular_backward_data(d: &Sim, lay: &Lay, a: &MBwd, real: Option<&[usize]>, chunked: bool) -> R {
    let h = lay.h;
    let dx = if real.is_some() { d.at(a.ws, lay.ws_elems()) } else { a.dx };
    let rb = real.unwrap_or(&lay.batches);
    let seq = rb.len();
    d.zero(a.ws, 0, lay.ws_elems())?;
    for p in [a.dhx, a.dcx] {
        if p != 0 {
            d.zero(p, 0, lay.layers * lay.hy_n * h)?;
        }
    }
    let dy = match real {
        Some(rn) => {
            let tdy = d.at(dx, rn[0] * rn.len() * lay.in_vec);
            d.zero(tdy, 0, lay.total() * h)?;
            convert(d, rn, h, a.dy, tdy, true)?;
            tdy
        }
        None => a.dy,
    };
    d.copy(lay.total(), h, d.mat(dy, 0, h), d.mat(a.ws, lay.ht(lay.layers - 1, 0), 6 * h))?;
    let dhy = |l: usize, t: usize| -> R {
        if a.dhy == 0 {
            return Ok(());
        }
        let prev = if t == seq - 1 { 0 } else { rb[t + 1] };
        let rows = rb[t] - prev;
        let ws = d.mat(a.ws, lay.ht(l, lay.sum(t) + prev), 6 * h);
        d.op(Kind::Add, rows, h, [1.0, 1.0, 0.0], d.mat(a.dhy, lay.hx(l, prev), h), ws, rows, ws)
    };
    let update = |l: usize, t: usize| -> R {
        let (first, last) = (t == seq - 1, t == 0);
        let cur = lay.sum(t);
        let prev = if first { cur } else { lay.sum(t + 1) };
        let next = if last { cur } else { lay.sum(t - 1) };
        d.lstm_bwd(LstmBwd {
            cx: a.cx,
            dcy: a.dcy,
            rs: a.rs,
            ws: a.ws,
            hy_h: h as i64,
            hy_stride: 6 * h as i64,
            cx_offset: lay.hx(l, 0) as i64,
            dcy_offset: lay.hx(l, 0) as i64,
            i_offset: lay.gas(l, cur, 0) as i64,
            f_offset: lay.gas(l, cur, 1) as i64,
            o_offset: lay.gas(l, cur, 2) as i64,
            c_offset: lay.gas(l, cur, 3) as i64,
            activ_cell_offset: lay.act(l, cur) as i64,
            cell_offset_pre: lay.gas(l, next, 4) as i64,
            di_offset: lay.gas(l, cur, 0) as i64,
            df_offset: lay.gas(l, cur, 1) as i64,
            do_offset: lay.gas(l, cur, 2) as i64,
            dc_offset: lay.gas(l, cur, 3) as i64,
            dcell_offset: lay.gas(l, cur, 4) as i64,
            dcell_offset_pre: lay.gas(l, prev, 4) as i64,
            dhidden_offset: lay.gas(l, cur, 5) as i64,
            f_offset_pre: lay.gas(l, prev, 1) as i64,
            use_cx: i32::from(a.cx != 0),
            use_dcy: i32::from(a.dcy != 0),
            is_seq_begin: i32::from(last),
            is_seq_end: i32::from(first),
            direction: 0,
            cur_batch: rb[t] as i32,
            use_batch: if first { rb[t] } else { rb[t + 1] } as i32,
            use_batch2: rb[t] as i32,
        })
    };
    let dht = |l: usize, t: usize| {
        let c = (a.ws, lay.ht(l, lay.sum(t - 1)), 6 * h);
        bwd_gemm(d, lay.batches[t], h, (a.ws, lay.gate(l, lay.sum(t))), (a.w, lay.wh(l)), c, h, 1.0)
    };
    let dhx_dcx = |l: usize| -> R {
        let rows = lay.batches[0];
        if a.dhx != 0 {
            bwd_gemm(d, rows, h, (a.ws, lay.gate(l, 0)), (a.w, lay.wh(l)), (a.dhx, lay.hx(l, 0), h), h, 1.0)?;
        }
        if a.dcx != 0 {
            let (st, f) = (d.mat(a.ws, lay.gas(l, 0, 4), 6 * h), d.mat(a.rs, lay.gas(l, 0, 1), 6 * h));
            d.op(Kind::Mul, rows, h, [1.0, 1.0, 1.0], st, f, rows, d.mat(a.dcx, lay.hx(l, 0), h))?;
        }
        Ok(())
    };
    let down = |l: usize, (off, rows): (usize, usize)| {
        if l != 0 {
            let c = (a.ws, lay.ht(l - 1, off), 6 * h);
            bwd_gemm(d, rows, h, (a.ws, lay.gate(l, off)), (a.w, lay.wx(l)), c, h, 1.0)
        } else {
            let c = (dx, off * lay.in_vec, lay.in_vec);
            bwd_gemm(d, rows, lay.in_vec, (a.ws, lay.gate(0, off)), (a.w, 0), c, h, 0.0)
        }
    };
    for l in (0..lay.layers).rev() {
        if chunked {
            let cs = seq.div_ceil(16);
            let mut time_off = 0;
            while time_off < seq {
                let mut t = seq - time_off;
                for _ in 0..cs {
                    if t == 0 {
                        break;
                    }
                    t -= 1;
                    if t != seq - 1 {
                        dht(l, t + 1)?;
                    }
                    dhy(l, t)?;
                    update(l, t)?;
                    if t == 0 {
                        dhx_dcx(l)?;
                    }
                }
                let first = seq - time_off - 1;
                let last = if cs > first { 0 } else { first - (cs - 1) };
                down(l, (lay.sum(last), lay.sum(first) - lay.sum(last) + lay.batches[first]))?;
                time_off += cs;
            }
        } else {
            for t in (0..seq).rev() {
                dhy(l, t)?;
                update(l, t)?;
                if t != 0 { dht(l, t) } else { dhx_dcx(l) }?;
            }
            let chunks = if real.is_some() { pow2_chunks(lay) } else { vec![(0, lay.total())] };
            for c in chunks {
                down(l, c)?;
            }
        }
    }
    if let Some(rn) = real {
        convert(d, rn, lay.in_vec, a.dx, dx, false)?;
    }
    Ok(())
}

/// The buffers of a modular backward weights.
pub struct MWei {
    pub x: u64,
    pub hx: u64,
    pub dw: u64,
    pub dw_elems: usize,
    pub ws: u64,
    pub rs: u64,
}

/// `RNNModularSingleStreamBWWeights::Compute` (the multi-stream one runs the same operations), or with `real` the
/// dynamic solver's: per layer the input GEMMs, `BiasUpdate` (ReducAddBias of `bw_weights_modular.cpp` on 2D
/// tensors: `MIOPEN_RNNWRW_REDUCTION` 1 the ReduceTensor, the others as the legacy code's ReducAddBias (zlocm's fix:
/// MIOpen's fails for 0 and reduces nothing for 2 and 3); one row copied; the input
/// bias copied to the hidden one), the hx GEMM of step 0, the hidden GEMMs over runs of equal batches.
pub fn modular_backward_weights(d: &Sim, lay: &Lay, a: &MWei, real: Option<&[usize]>) -> R {
    let h = lay.h;
    let x = match real {
        Some(_) => d.at(a.ws, lay.ws_elems()),
        None => a.x,
    };
    d.zero(a.dw, 0, a.dw_elems)?;
    if let Some(rn) = real {
        d.zero(x, 0, rn[0] * rn.len() * lay.in_vec)?;
        convert(d, rn, lay.in_vec, a.x, x, true)?;
    }
    let rb = real.unwrap_or(&lay.batches);
    let seq = rb.len();
    let algo = std::env::var("MIOPEN_RNNWRW_REDUCTION").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(1);
    for l in 0..lay.layers {
        let chunks = if real.is_some() { pow2_chunks(lay) } else { vec![(0, lay.total())] };
        for (off, rows) in chunks {
            if l == 0 {
                let xa = (x, off * lay.in_vec, lay.in_vec);
                wei_gemm(d, rows, lay.in_vec, (a.ws, lay.gate(0, off)), xa, (a.dw, 0), h)?;
            } else {
                let hp = (a.rs, lay.ht(l - 1, off), 6 * h);
                wei_gemm(d, rows, h, (a.ws, lay.gate(l, off)), hp, (a.dw, lay.wx(l)), h)?;
            }
        }
        if lay.bias {
            let (g, dwb) = (d.mat(a.ws, lay.gate(l, 0), 6 * h), d.mat(a.dw, lay.bx(l), 8 * h));
            if lay.total() == 1 {
                d.copy(1, 4 * h, g, dwb)?;
            } else {
                match algo {
                    1 => d.reduce_rows(lay.total(), 4 * h, g, dwb),
                    _ => reduce_rows_into(d, (a.ws, lay.gate(l, 0), 6 * h), lay.total(), (a.dw, lay.bx(l)), 4 * h)?,
                }
            }
            d.copy(1, 4 * h, dwb, d.mat(a.dw, lay.bh(l), 8 * h))?;
        }
        if a.hx != 0 {
            let k = rb[0];
            let shift = lay.batches[0] - k;
            let hx = (a.hx, lay.hx(l, shift), h);
            wei_gemm(d, k, h, (a.ws, lay.gate(l, shift)), hx, (a.dw, lay.wh(l)), h)?;
        }
        let bs = &lay.batches;
        let mut start = 0;
        for i in 1..seq {
            if bs[i] != bs[start] || i == seq - 1 {
                let k = lay.sum(i - 1) - lay.sum(start) + bs[i];
                let hp = (a.rs, lay.ht(l, lay.sum(start)), 6 * h);
                wei_gemm(d, k, h, (a.ws, lay.gate(l, lay.sum(start + 1))), hp, (a.dw, lay.wh(l)), h)?;
                start = i;
            }
        }
    }
    Ok(())
}
