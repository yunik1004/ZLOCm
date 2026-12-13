//! MIOpen's packed RNN forward, training (`RNNForwardTrainingPackedTensors`, `ocl/rnnocl.cpp:2710-4083`) and
//! inference (`RNNForwardInferencePacked`, `:1313-2566`), step for step: the input GEMM (or the skip copies), the
//! biases, per time step and direction the hidden GEMM and the cell update, hy and cy, and y. Training keeps the
//! gates' inputs in the reserve space and their activations `act2` past them (`nLayers * batch_n * hy_stride`);
//! inference computes in place in the workspace and drops nothing.
//!
//! The hidden bias goes to every row, a null `hx` being a zero initial state (`docs/ARCHITECTURE.md`, MIOpen).

use super::prim::{Dev, Kind, LstmFwd};
use super::{RnnDesc, Shape};
use crate::entry::R;
use crate::tensor::TensorDesc;
use zlocm_dnn_sys::miopenRNNAlgo_t::*;
use zlocm_dnn_sys::miopenRNNMode_t::*;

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

pub fn forward(d: &mut Dev, r: &RnnDesc, f: &Fwd) -> R {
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
                let dd = s.dropout.as_ref().expect("dropout");
                let dt = r.dtype;
                let drop_in = TensorDesc::make(dt, None, vec![batch_n, hy_h * bi], Some(vec![hy_stride, 1]))?;
                let drop_out = TensorDesc::make(dt, None, vec![batch_n, hy_h * bi], Some(vec![hy_h * bi, 1]))?;
                let drop_rsv_size = batch_n * hy_h * bi;
                let drop_rsv_start = s.drop_rsv_start(r);
                let drop_out_offset = drop_rsv_start + (li - 1) * batch_n * hy_h * bi;
                let drop_rsv_offset =
                    (drop_rsv_start + (n_layers - 1) * batch_n * hy_h * bi) * d.ts() + (li - 1) * drop_rsv_size;
                crate::dropout::dropout_apply(
                    d.h,
                    dd,
                    &drop_in,
                    &drop_in,
                    rs,
                    &drop_out,
                    rs,
                    rs,
                    drop_rsv_size,
                    [prelayer_shift, drop_out_offset, drop_rsv_offset],
                    false,
                )?;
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
        if r.has_bias() {
            // Every row, hx given or not (a null hx is a zero initial state); MIOpen's legacy code leaves the hidden
            // bias out of each direction's first-step rows when hx is null (`ocl/rnnocl.cpp:1699-1816`,
            // `:3178-3297`).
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
                let hgemm = |d: &Dev, rows: usize, a: (u64, usize), lda: usize, c: usize| {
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
    d: &Dev,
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
    d: &Dev,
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
