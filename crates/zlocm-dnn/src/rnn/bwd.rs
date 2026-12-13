//! MIOpen's packed RNN backward data (`RNNBackwardDataPackedTensors`, `ocl/rnnocl.cpp:4225-5812`) and backward
//! weights (`RNNBackwardWeightsPackedTensors`, `:5912-6683`), step for step. Backward data leaves the gates'
//! gradients in the workspace (layer by layer, at the forward's reserve offsets) and, for a GRU, writes into the
//! reserve space; backward weights reads both.
//!
//! The hidden bias gradient sums every row, a null `hx` being a zero initial state (`docs/ARCHITECTURE.md`, MIOpen).

use super::prim::{Dev, Kind, LstmBwd};
use super::{RnnDesc, Shape};
use crate::entry::R;
use crate::tensor::TensorDesc;
use zlocm_dnn_sys::miopenRNNAlgo_t::*;
use zlocm_dnn_sys::miopenRNNMode_t::*;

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

pub fn backward_data(d: &mut Dev, r: &RnnDesc, b: &BwdData) -> R {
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
            if let Some(dd) = s.dropout.as_ref() {
                let drop_in = TensorDesc::make(r.dtype, None, vec![batch_n, hy_h * bi], Some(vec![hy_stride, 1]))?;
                let drop_rsv_size = batch_n * hy_h * bi;
                let drop_rsv_start = s.drop_rsv_start(r);
                let drop_rsv_offset =
                    (drop_rsv_start + (n_layers - 1) * batch_n * hy_h * bi) * d.ts() + li * drop_rsv_size;
                crate::dropout::dropout_apply(
                    d.h,
                    dd,
                    &drop_in,
                    &drop_in,
                    ws,
                    &drop_in,
                    ws,
                    rs,
                    drop_rsv_size,
                    [hid_shift + dhd_off, hid_shift + dhd_off, drop_rsv_offset],
                    true,
                )?;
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
fn lstm_fundamental_bwd(d: &Dev, s: &Shape, b: &BwdData, t: &Step) -> R {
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
fn gru_bwd(d: &Dev, s: &Shape, b: &BwdData, t: &Step) -> R {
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

pub fn backward_weights(d: &mut Dev, r: &RnnDesc, b: &BwdWeights) -> R {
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
    let wgemm = |d: &Dev, (m, n, k): (usize, usize, usize), (lda, ldb, ldc), a: (u64, usize), bb: (u64, usize), c| {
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
            // ReducAddBias (`ocl/rnnocl.cpp:89-218`, `:6180-6207`), its workspace past the main one.
            let main = r.main_ws(batch_n);
            let red = (b.ws + main as u64, b.ws_size.saturating_sub(main));
            reduce_add_bias(d, r, (ws, hid_shift, hy_stride), batch_n, (dw, dw_bias_offset), wei_stride, red)?;
        }

        if r.mode == miopenGRU {
            for ri in 0..bi {
                let src = d.mat(rs, hid_shift + hid_off + ri * hy_h + act2, hy_stride);
                d.copy(batch_n, hy_h, src, wsm!(hid_shift + 2 * hy_h + ri * wei_len))?;
            }
        }

        if r.has_bias() {
            let wei_shift = wei_shift_bias + li * 2 * wei_stride + wei_stride;
            let one = [1.0, 1.0, 0.0];
            // Every row, as the forward adds the hidden bias to every row: the input bias's gradient copied, the
            // GRU's over its c gate's feedback. MIOpen's legacy code sums only rows with a previous step in their
            // direction when hx is null (`ocl/rnnocl.cpp:6244-6361`).
            if r.mode == miopenGRU {
                let dwm = d.mat(dw, wei_shift, wei_stride);
                d.squash(batch_n, wei_stride, one, dwm, wsm!(hid_shift), dwm)?;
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

/// `getReductionAlgo` (`rnn/rnn_util.cpp:36`): `MIOPEN_RNNWRW_REDUCTION`, 1 when unset.
pub(super) fn reduction_algo() -> u64 {
    crate::env::num("MIOPEN_RNNWRW_REDUCTION").unwrap_or(1)
}

/// `ReducAddBias` (`ocl/rnnocl.cpp:89-218`; `rnn/Solutions/Base/bw_weights_modular.cpp:35-172` alike): the one row
/// of `cols` elements of dw at `dw_off` plus the sum of the `rows` rows of the workspace at `(ws_off, ws_stride)`
/// (tensors `[1, rows, cols]` and `[1, 1, cols]`), by `MIOPEN_RNNWRW_REDUCTION`: 0 the squashed `OpTensor` add, 1 an
/// add ReduceTensor computing in float with NaN propagated, 2 a GEMM of a row of ones (set by `SetTensor` in the
/// reduction workspace `red`) by the rows into dw (`CallGemm`, beta 1; a status it returns is logged and passed
/// over, `checkGemmStatusAndLog`), 3 `rocblas_sgemv` of the rows by that row of ones (float only, its status
/// unchecked), other values nothing. One row is copied.
pub(super) fn reduce_add_bias(
    d: &mut Dev,
    r: &RnnDesc,
    (ws, ws_off, ws_stride): (u64, usize, usize),
    rows: usize,
    (dw, dw_off): (u64, usize),
    cols: usize,
    (red_ws, red_ws_size): (u64, usize),
) -> R {
    use zlocm_dnn_sys::miopenNanPropagation_t::MIOPEN_PROPAGATE_NAN;
    if rows == 1 {
        return d.copy(1, cols, d.mat(ws, ws_off, ws_stride), d.mat(dw, dw_off, cols));
    }
    let dwm = d.mat(dw, dw_off, cols);
    match reduction_algo() {
        0 => d.squash(rows, cols, [0.0, 1.0, 1.0], dwm, d.mat(ws, ws_off, ws_stride), dwm),
        1 => {
            let desc = |lens: Vec<usize>, strides: Vec<usize>| TensorDesc {
                dtype: r.dtype,
                lens,
                strides,
                layout: None,
                vector: 1,
                cast: None,
            };
            let ws_desc = desc(vec![1, rows, cols], vec![rows * ws_stride, ws_stride, 1]);
            let dw_desc = desc(vec![1, 1, cols], vec![cols, cols, 1]);
            let red = crate::reduce::Reduce { nan: MIOPEN_PROPAGATE_NAN, ..Default::default() };
            let (src, dst) = (d.at(ws, ws_off), d.at(dw, dw_off));
            crate::reduce::reduce_tensor(d.h, &red, 0, 0, red_ws, red_ws_size, 1.0, &ws_desc, src, 1.0, &dw_desc, dst)
        }
        algo @ (2 | 3) => {
            d.fill(1, rows, 1.0, d.mat(red_ws, 0, rows))?;
            if algo == 2 {
                return d.gemm(
                    (false, false),
                    (1, cols, rows),
                    (rows, ws_stride, cols),
                    1.0,
                    (red_ws, 0),
                    (ws, ws_off),
                    (dw, dw_off),
                );
            }
            if r.dtype != zlocm_dnn_sys::miopenDataType_t::miopenFloat {
                return Err(crate::errors::throw(
                    zlocm_dnn_sys::miopenStatus_t::miopenStatusInternalError,
                    "ocl/rnnocl.cpp",
                    216,
                    "rocblas_sgemv wrong Type",
                ));
            }
            d.sgemv((cols, rows), (d.at(ws, ws_off), ws_stride), red_ws, d.at(dw, dw_off))
        }
        _ => Ok(()),
    }
}
