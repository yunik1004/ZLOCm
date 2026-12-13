//! Running MIOpen RNNs with MIOpen's own algorithm (`ocl/rnnocl.cpp`, ROCm 7.2.4): workspace and reserve sizes as
//! `rnn.cpp` computes them, the legacy API (one descriptor per time step: packed batches that do not grow, or padded
//! with `miopenRNNIOWithPadding`, converted through the front of the workspace as `RNNTensorPaddingConverter` does)
//! and the sequence tensor API (`miopenRNNForward` and its backward functions; layouts other than sequence-major
//! packed sorted and packed through the workspace as `rnn/Solutions/rnn_transformer.cpp` does). The packed bodies
//! are MIOpen's choice of solver (`packed`): the legacy code in `fwd` and `bwd`, the modular LSTM solvers and the
//! multi-stream LSTM forward in `modular`, all built of the operations of `prim` (rocBLAS GEMMs and zlocm kernels).
//!
//! MIOpen's refusals hold: null data,
//! hidden-state descriptors of differing ranks, outputs not the hidden size times the directions,
//! `miopenRNNroundedDynamic` outside the unidirectional linear-input LSTM without dropout (training and backward), a
//! workspace or reserve smaller than the sizes given.

use super::bwd::{BwdData, BwdWeights, backward_data, backward_weights};
use super::fwd::{Fwd, forward};
use super::modular;
use super::prim::Dev;
use super::{RnnDesc, Shape, rnn};
use crate::entry::{BAD_PARM, R, Status, check, deref, status};
use crate::handle::handle;
use crate::seqtensor::{SeqTensorDesc, seq_tensor};
use crate::tensor::{TensorDesc, tensor};
use std::ffi::{c_int, c_void};
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenRNNAlgo_t::*;
use zlocm_dnn_sys::miopenRNNBaseLayout_t::*;
use zlocm_dnn_sys::miopenRNNDirectionMode_t::*;
use zlocm_dnn_sys::miopenRNNFWDMode_t::*;
use zlocm_dnn_sys::miopenRNNInputMode_t::*;
use zlocm_dnn_sys::miopenRNNMode_t::*;
use zlocm_dnn_sys::miopenRNNPaddingMode_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_dnn_sys::*;

/// Fails with `miopenStatusUnknownError` (MIOpen's `MIOPEN_THROW` without a status) unless `c`.
fn throw(c: bool, what: &str) -> R {
    if c {
        return Ok(());
    }
    if zlocm_entry::tracing() {
        eprintln!("zlocm: MIOpen: RNN: {what}");
    }
    Err(miopenStatusUnknownError)
}

/// The wavefront width `ReduceTensorDescriptor::GetWorkspaceSize` reads from the handle (gfx950: 64).
const WAVE: usize = 64;

/// `ReduceTensorDescriptor::GetWorkspaceSize` (`reducetensor.cpp:446`) of an add reduction of `to_reduce` rows into
/// `invariant` elements, block size 256.
fn reduce_ws(invariant: usize, to_reduce: usize, ts: usize) -> usize {
    let block = 256;
    let multi_block_grid = if invariant == 1 {
        (to_reduce > block * 4).then(|| to_reduce.div_ceil(block))
    } else if to_reduce <= WAVE || to_reduce <= block || to_reduce <= block * 4 {
        None
    } else {
        Some(invariant * to_reduce.div_ceil(block * 4).min(32))
    };
    multi_block_grid.unwrap_or(0) * ts + 4096
}

impl RnnDesc {
    /// `workspaceScale` and `nHiddenTensorsPerLayer` (`rnn.cpp:279-445`).
    pub fn scales(&self) -> (usize, usize) {
        match self.mode {
            miopenLSTM => (6, 4),
            miopenGRU => (4, 3),
            _ => (1, 1),
        }
    }

    pub fn has_bias(&self) -> bool {
        self.bias == miopenRNNBiasMode_t::miopenRNNwithBias
    }

    /// The dropout descriptor when its rate is not 0 (MIOpen's `use_dropout`).
    pub fn active_dropout(&self) -> R<Option<crate::dropout::Dropout>> {
        if self.dropout.is_null() {
            return Ok(None);
        }
        let d = *crate::dropout::dropout(self.dropout)?;
        Ok((d.dropout != 0.0).then_some(d))
    }

    /// `ReductionWorkspaceSize` (`rnn_util.hpp:323-372`) by `MIOPEN_RNNWRW_REDUCTION`: 1 the add ReduceTensor's
    /// workspace (4 bytes more for half), 2 and 3 a row of ones, other values none; none for one row.
    fn reduction_ws(&self, batch_len_sum: usize) -> usize {
        if batch_len_sum == 1 {
            return 0;
        }
        let (_, n_hidden) = self.scales();
        let ts = self.type_size();
        match super::bwd::reduction_algo() {
            1 => reduce_ws(self.hsize * self.dirs() * n_hidden, batch_len_sum, ts) + if ts == 2 { 4 } else { 0 },
            2 | 3 => batch_len_sum * ts,
            _ => 0,
        }
    }

    /// `GetMainSolWorkspaceSize` in bytes.
    pub(super) fn main_ws(&self, batch_len_sum: usize) -> usize {
        self.scales().0 * self.layers * batch_len_sum * self.hsize * self.type_size() * self.dirs()
    }

    /// `GetReserveSize(batchLenSum)` (`rnn.cpp:571`).
    fn reserve_bytes(&self, batch_len_sum: usize) -> R<usize> {
        let ts = self.type_size();
        let mut x = 2 * self.scales().0 * self.layers * batch_len_sum * self.hsize * ts;
        if (self.algo == miopenRNNdefault || self.algo == miopenRNNroundedDynamic) && self.mode == miopenLSTM {
            x /= 2;
            x += self.layers * batch_len_sum * self.hsize * ts;
        }
        if self.active_dropout()?.is_some() {
            x += (self.layers - 1) * batch_len_sum * self.hsize * ts;
            x += (self.layers - 1) * batch_len_sum * self.hsize;
        }
        Ok(x * self.dirs())
    }

    /// `CheckDynamicAlgoSelection` (`rnn/selector.cpp:108`): the rounded-dynamic algorithm, or the default one with
    /// `MIOPEN_RNN_DYNAMIC_FORCE`.
    fn dynamic(&self, training: bool) -> R<bool> {
        let algo = self.algo == miopenRNNroundedDynamic
            || (self.algo == miopenRNNdefault && crate::env::enabled("MIOPEN_RNN_DYNAMIC_FORCE"));
        Ok(training
            && algo
            && self.dir == miopenRNNunidirection
            && self.input_mode == miopenRNNlinear
            && self.mode == miopenLSTM
            && self.active_dropout()?.is_none())
    }

    /// The modular LSTM solver's choice (`ocl/rnnocl.cpp:2826`, `:4325`, `:6024`): unidirectional linear-input LSTM
    /// without dropout, default or rounded-dynamic algorithm.
    fn modular(&self) -> R<bool> {
        Ok(self.dir == miopenRNNunidirection
            && self.input_mode == miopenRNNlinear
            && self.mode == miopenLSTM
            && self.active_dropout()?.is_none()
            && (self.algo == miopenRNNdefault || self.algo == miopenRNNroundedDynamic))
    }

    /// `GetTmpSpaceSizeDynamicAlgo` (`rnn/algorithms/dynamic_algo_utils.hpp:255`) for `batch` sequences of up to
    /// `seq` steps: the modular sizes of the virtual tensor whose length is rounded up (`roundedDynamicLengths`),
    /// plus its x and y.
    fn dynamic_sizes(&self, batch: usize, seq: usize, in_vec: usize) -> (usize, usize) {
        let len = modular::rounded_len(seq);
        let total = batch * len;
        let (h, ts, l) = (self.hsize, self.type_size(), self.layers);
        let red = if self.has_bias() { reduce_ws(4 * h, total, ts) + if ts == 2 { 4 } else { 0 } } else { 0 };
        let ws = 6 * l * total * h * ts + red + total * in_vec * ts + total * h * ts;
        (ws, 7 * l * total * h * ts)
    }

    /// `GetWorkspaceSize` of the legacy API (`rnn.cpp:521`) for per-step batches `in_n` of `in_vec` inputs.
    fn legacy_ws(&self, in_n: &[usize], in_vec: usize) -> R<usize> {
        let bn: usize = in_n.iter().sum();
        let pad = if self.padding == miopenRNNIOWithPadding { self.padded_tmp(bn, in_vec) } else { 0 };
        if self.dynamic(true)? {
            return Ok(pad + self.dynamic_sizes(in_n[0], in_n.len(), in_vec).0);
        }
        Ok(pad + self.reduction_ws(bn) + self.main_ws(bn))
    }

    /// `GetReserveSize` of the legacy API (`rnn.cpp:611`).
    fn legacy_rs(&self, in_n: &[usize], in_vec: usize) -> R<usize> {
        if self.dynamic(true)? {
            return Ok(self.dynamic_sizes(in_n[0], in_n.len(), in_vec).1);
        }
        self.reserve_bytes(in_n.iter().sum())
    }

    /// `GetTempPackedBuffersSpace`: the packed x and y of `bn` rows the padded legacy API converts through.
    fn padded_tmp(&self, bn: usize, in_vec: usize) -> usize {
        self.type_size() * bn * (in_vec + self.hsize * self.dirs())
    }

    /// `RNNTransformerWorkspaceSize` (`rnn/Solutions/rnn_transformer.cpp:102`) in elements.
    fn transform_tmp(&self, batch: usize, seq: usize, in_vec: usize, training: bool) -> usize {
        let (h, bi) = (self.hsize, self.dirs());
        let (xin, yout) = (batch * seq * in_vec, batch * seq * h * bi);
        let transform_ws = 2 * xin.max(yout);
        let cnt = if training { 3 } else { 2 };
        let h_tmp = cnt * batch * h * self.layers * bi;
        let hc = if self.mode == miopenLSTM { 2 * h_tmp } else { h_tmp };
        hc.max(transform_ws) + xin + yout
    }

    /// `GetMaxWorkspaceSize` of the sequence tensor `x` (`rnn.cpp:504`).
    fn seq_ws(&self, x: &SeqTensorDesc, training: bool) -> R<usize> {
        let total = x.batch * x.max_seq;
        let tmp = if x.layout == miopenRNNDataSeqMajorNotPadded {
            0
        } else {
            self.transform_tmp(x.batch, x.max_seq, x.vector, training) * self.type_size()
        };
        if self.dynamic(training)? {
            return Ok(tmp + self.dynamic_sizes(x.batch, x.max_seq, x.vector).0);
        }
        Ok(tmp + self.reduction_ws(total) + self.main_ws(total))
    }

    /// `GetMaxReserveSize` of the sequence tensor `x` (`rnn.cpp:593`).
    fn seq_rs(&self, x: &SeqTensorDesc) -> R<usize> {
        if self.dynamic(true)? {
            return Ok(self.dynamic_sizes(x.batch, x.max_seq, x.vector).1);
        }
        self.reserve_bytes(x.max_seq * x.batch)
    }
}

/// What a call computes.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Op {
    Inference,
    Training,
    BackwardData,
    BackwardWeights,
}

/// Pointers of a call: 0 for null.
#[derive(Clone, Copy, Default)]
struct Ptrs {
    x: u64,
    hx: u64,
    cx: u64,
    w: u64,
    y: u64,
    hy: u64,
    cy: u64,
    dy: u64,
    dhy: u64,
    dcy: u64,
    dx: u64,
    dhx: u64,
    dcx: u64,
    dw: u64,
    ws: u64,
    ws_size: usize,
    rs: u64,
    rs_size: usize,
}

/// The shape of a packed call: per-step batches, the input vector and the hidden-state lengths `[hy_d, hy_n, hy_h]`
/// (MIOpen's `hy_d`, `hy_n`, `hy_h` of the hidden-state descriptor).
fn shape(r: &RnnDesc, in_n: Vec<usize>, in_vec: usize, hl: [usize; 3]) -> R<Shape> {
    let skip = r.input_mode == miopenRNNskip;
    let (ws_scale, n_hidden) = r.scales();
    Ok(Shape {
        batch_n: in_n.iter().sum(),
        in_n,
        hy_d: hl[0],
        hy_n: hl[1],
        hy_h: hl[2],
        bi: r.dirs(),
        in_h: if skip { 0 } else { in_vec },
        in_stride: in_vec,
        ws_scale,
        n_hidden,
        skip,
        layers: r.layers,
        dropout: r.active_dropout()?,
    })
}

/// The packed body's checks of MIOpen (`RNNForwardTrainingPackedTensors` and the others): positive lengths, outputs
/// of the hidden size times the directions, the input size in skip mode, a first batch and batches that do not grow.
fn check_packed(r: &RnnDesc, s: &Shape, out_vec: usize) -> R {
    check(s.in_stride > 0 && s.hy_h > 0 && s.hy_n > 0 && s.hy_d > 0 && out_vec > 0, "RNN lengths")?;
    check(out_vec == s.bi * s.hy_h, "Output size doesn't match hidden state size!")?;
    if r.input_mode == miopenRNNskip {
        check(s.in_stride == s.hy_h, "in skip mode the input size must be the hidden size")?;
    }
    check(s.in_n[0] > 0, "Input batch is ZERO!")?;
    check(s.in_n.windows(2).all(|w| w[1] <= w[0]), "Batch size must not ascend!")?;
    check(r.gates > 0 && r.layers > 0, "the RNN descriptor is not set")
}

/// MIOpen's refusal of `miopenRNNroundedDynamic` where its modular LSTM solver does not run (training forward and
/// backward: `ocl/rnnocl.cpp:2853`, `:4353`, `:6045`); inference runs the legacy code.
fn check_algo(r: &RnnDesc, op: Op) -> R {
    check(
        op == Op::Inference || r.algo != miopenRNNroundedDynamic || r.modular()?,
        "This configuration is not supported with algoMode=miopenRNNroundedDynamic",
    )
}

/// The function MIOpen logs a returned GEMM status from in `op`'s packed body (`Dev::func`).
fn gemm_func(op: Op) -> &'static str {
    match op {
        Op::Inference => "RNNForwardInferencePacked",
        Op::Training => "RNNForwardTrainingPackedTensors",
        Op::BackwardData => "RNNBackwardDataPackedTensors",
        Op::BackwardWeights => "checkGemmStatusAndLog",
    }
}

/// Runs the packed body of `op` on packed data (`a`'s x, y, dy and dx packed by time step) with the workspace and
/// reserve of `a`, by MIOpen's choice of solver (`ocl/rnnocl.cpp:1404`, `:2805-2858`, `:4325-4360`, `:6024-6050`,
/// `rnn/selector.cpp`): `RNNForwardMS` for inference and, unless the dynamic solver is chosen, training where it
/// applies (`modular::ms_forward_applies`); else for training and backward the modular solvers for the
/// unidirectional linear-input LSTM without dropout of the default or rounded-dynamic algorithm, the dynamic ones
/// with `CheckDynamicAlgoSelection` and the multi-stream backward ones where `RNNBwdMSIsFast` holds; else the legacy
/// code.
fn packed(d: &mut Dev, r: &RnnDesc, s: &Shape, op: Op, a: &Ptrs) -> R {
    check_algo(r, op)?;
    let ts = r.type_size();
    let seq = s.in_n.len();
    let lay = |batches: Vec<usize>| modular::Lay::new(s.hy_h, s.in_stride, r.layers, batches, s.hy_n, r.has_bias());
    let dynamic = r.dynamic(op != Op::Inference)?;
    let modular = op != Op::Inference && r.modular()?;
    // The dynamic solvers' virtual layout: every sequence as long as the rounded-up length.
    let virt = || lay(vec![s.in_n[0]; modular::rounded_len(seq)]);
    let real = dynamic.then_some(&s.in_n[..]);
    let lengths = ([s.in_n[0], seq, s.in_stride], [s.hy_d, s.hy_n, s.hy_h]);
    let float = r.dtype == miopenFloat;
    match op {
        Op::Inference | Op::Training => {
            let training = op == Op::Training;
            let fa =
                modular::FwdArgs { x: a.x, hx: a.hx, cx: a.cx, w: a.w, y: a.y, hy: a.hy, cy: a.cy, ws: a.ws, rs: a.rs };
            let dropout = training && s.dropout.is_some();
            if !dynamic && modular::ms_forward_applies(r, dropout, seq) {
                let (buf, bytes) = if training { (a.rs, a.rs_size) } else { (a.ws, a.ws_size) };
                return modular::forward_ms(d, &lay(s.in_n.clone()), &fa, buf, bytes, training);
            }
            if modular {
                return if dynamic {
                    modular::forward(d, &virt(), &fa, real)
                } else {
                    modular::forward(d, &lay(s.in_n.clone()), &fa, None)
                };
            }
            let (buf, size) = if training { (a.rs, a.rs_size) } else { (a.ws, a.ws_size) };
            let f = Fwd {
                s,
                training,
                x: a.x,
                hx: a.hx,
                cx: a.cx,
                w: a.w,
                y: a.y,
                hy: a.hy,
                cy: a.cy,
                rs: buf,
                rs_elems: size / ts,
            };
            forward(d, r, &f)
        }
        Op::BackwardData => {
            if modular {
                let ba = modular::BwdArgs {
                    dy: a.dy,
                    dhy: a.dhy,
                    dcy: a.dcy,
                    cx: a.cx,
                    w: a.w,
                    dx: a.dx,
                    dhx: a.dhx,
                    dcx: a.dcx,
                    ws: a.ws,
                    rs: a.rs,
                };
                if dynamic {
                    return modular::backward_data(d, &virt(), &ba, real, false);
                }
                let ms = modular::ms_fast("MIOPEN_RNNBWDMS_EXP", float, lengths.0, lengths.1);
                return modular::backward_data(d, &lay(s.in_n.clone()), &ba, None, ms);
            }
            let b = BwdData {
                s,
                dy: a.dy,
                dhy: a.dhy,
                dcy: a.dcy,
                w: a.w,
                hx: a.hx,
                cx: a.cx,
                dx: a.dx,
                dhx: a.dhx,
                dcx: a.dcx,
                ws: a.ws,
                ws_elems: a.ws_size / ts,
                rs: a.rs,
            };
            backward_data(d, r, &b)
        }
        Op::BackwardWeights => {
            let dw_elems = r.params_bytes(s.in_stride)? / ts;
            if modular {
                let wa =
                    modular::WeiArgs { x: a.x, hx: a.hx, dw: a.dw, dw_elems, ws: a.ws, ws_size: a.ws_size, rs: a.rs };
                if dynamic {
                    return modular::backward_weights(d, r, &virt(), &wa, real, false);
                }
                let ms = modular::ms_fast("MIOPEN_RNNBWMS_EXP", float, lengths.0, lengths.1);
                return modular::backward_weights(d, r, &lay(s.in_n.clone()), &wa, None, ms);
            }
            let b = BwdWeights { s, x: a.x, hx: a.hx, dw: a.dw, dw_elems, ws: a.ws, ws_size: a.ws_size, rs: a.rs };
            backward_weights(d, r, &b)
        }
    }
}

/// The per-step descriptors `d[0..n]`.
unsafe fn descs<'a>(d: *const miopenTensorDescriptor_t, n: c_int) -> R<Vec<&'a TensorDesc>> {
    check(n > 0, "sequence length must be positive")?;
    // SAFETY: `n` descriptors (the API's contract).
    unsafe { crate::tensor::slice(d, n) }?.iter().map(|&t| tensor(t)).collect()
}

/// The per-step batches and input vector of the legacy descriptors `x`, checking `y`'s batches and widths.
fn legacy_batches(r: &RnnDesc, x: &[&TensorDesc], y: Option<&[&TensorDesc]>) -> R<(Vec<usize>, usize)> {
    check(r.gates > 0 && r.hsize > 0 && r.layers > 0, "the RNN descriptor is not set")?;
    check(!x.is_empty() && x.iter().all(|t| t.lens.len() >= 2), "RNN input descriptors")?;
    check(x[0].dtype == r.dtype, "Data type mismatch between descriptors")?;
    check(x[0].lens[0] > 0, "Input batch is ZERO!")?;
    check(x.windows(2).all(|w| w[1].lens[0] <= w[0].lens[0]), "Batch size must not ascend!")?;
    if let Some(y) = y {
        check(y.len() == x.len(), "as many output descriptors as input ones")?;
        for (a, b) in x.iter().zip(y) {
            check(b.lens.len() >= 2 && b.lens[0] == a.lens[0], "Input batch length != output batch length")?;
        }
    }
    Ok((x.iter().map(|t| t.lens[0]).collect(), x[0].lens[1]))
}

/// The padded legacy API's copies between the padded layout (`in_n[0]` rows per step) and the packed one
/// (`RNNTensorPaddingConverter::ConvertTensorData`), one 2D copy per step.
fn convert_padded(d: &Dev, in_n: &[usize], vec: usize, src: u64, dst: u64, src_padded: bool) -> R {
    let mut packed_row = 0;
    for (t, &n) in in_n.iter().enumerate() {
        let padded = d.mat(if src_padded { src } else { dst }, t * in_n[0] * vec, vec);
        let packed = d.mat(if src_padded { dst } else { src }, packed_row * vec, vec);
        if src_padded {
            d.copy(n, vec, padded, packed)?;
        } else {
            d.copy(n, vec, packed, padded)?;
        }
        packed_row += n;
    }
    Ok(())
}

/// The legacy API: MIOpen's entry checks (`RNNForwardTraining`, `RNNForwardInference`, `RNNBackwardData`,
/// `RNNBackwardWeights`), the padded conversion and the packed body. `hd[0]` is the hidden-state descriptor MIOpen
/// reads the lengths from; lengths other than the network's and at least the batch are refused.
#[allow(clippy::too_many_arguments)]
unsafe fn legacy(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    seq_len: c_int,
    x_desc: *const miopenTensorDescriptor_t,
    y_desc: *const miopenTensorDescriptor_t,
    hd: &[miopenTensorDescriptor_t],
    op: Op,
    a: Ptrs,
) -> R {
    let r = rnn(d)?;
    let data = match op {
        Op::Training | Op::Inference => [a.x, a.w, a.y],
        Op::BackwardData => [a.dx, a.w, a.dy],
        Op::BackwardWeights => [a.x, a.dw, 1],
    };
    check(data.iter().all(|&v| v != 0), "null data")?;
    let hd: Vec<&TensorDesc> = hd.iter().map(|&t| tensor(t)).collect::<R<_>>()?;
    check(hd.iter().all(|t| t.lens.len() == hd[0].lens.len()), "hidden-state descriptors of differing ranks")?;
    // SAFETY: the caller's.
    let (x, y) = unsafe { (descs(x_desc, seq_len)?, descs(y_desc, seq_len)?) };
    let (in_n, in_vec) = legacy_batches(r, &x, Some(&y))?;
    let out_vec = y[0].lens[1];
    // The legacy solver reads only the first three lengths. PyTorch pads these descriptors with trailing ones.
    let Some(&[layers, batch, hidden]) = hd[0].lens.first_chunk() else {
        return Err(BAD_PARM);
    };
    let hl = [layers, batch, hidden];
    check(hl.iter().all(|&l| l > 0), "hidden-state lengths")?;
    check(out_vec == r.dirs() * hl[2], "Output size doesn't match hidden state size!")?;
    check(hl[0] == r.layers * r.dirs() && hl[1] >= in_n[0] && hl[2] == r.hsize, "hidden-state lengths")?;
    let ws_need = r.legacy_ws(&in_n, in_vec)?;
    let rs_need = r.legacy_rs(&in_n, in_vec)?;
    if op != Op::Inference {
        throw(a.rs_size >= rs_need && a.rs != 0, "Reservespace is required")?;
    }
    throw(a.ws != 0 && a.ws_size >= ws_need, "Workspace is required")?;
    let s = shape(r, in_n, in_vec, hl)?;
    check_packed(r, &s, out_vec)?;
    let h = handle(h)?;
    h.timed(|h| {
        let mut dev = Dev::new(h, r.dtype == miopenHalf, gemm_func(op))?;
        if r.padding != miopenRNNIOWithPadding {
            return packed(&mut dev, r, &s, op, &a);
        }
        let ts = r.type_size();
        let (px, py) = (ts * s.batch_n * in_vec, ts * s.batch_n * out_vec);
        let mut p = a;
        let shift = (px + py) as u64;
        match op {
            Op::Training | Op::Inference => {
                (p.x, p.y) = (a.ws, a.ws + px as u64);
                if op == Op::Inference {
                    (p.ws, p.ws_size) = (a.ws + shift, a.ws_size - (px + py));
                }
                convert_padded(&dev, &s.in_n, in_vec, a.x, p.x, true)?;
                packed(&mut dev, r, &s, op, &p)?;
                convert_padded(&dev, &s.in_n, out_vec, p.y, a.y, false)
            }
            Op::BackwardData => {
                (p.dy, p.dx) = (a.ws, a.ws + py as u64);
                (p.ws, p.ws_size) = (a.ws + shift, a.ws_size - (px + py));
                convert_padded(&dev, &s.in_n, out_vec, a.dy, p.dy, true)?;
                packed(&mut dev, r, &s, op, &p)?;
                convert_padded(&dev, &s.in_n, in_vec, p.dx, a.dx, false)
            }
            Op::BackwardWeights => {
                p.x = a.ws;
                (p.ws, p.ws_size) = (a.ws + shift, a.ws_size - (px + py));
                convert_padded(&dev, &s.in_n, in_vec, a.x, p.x, true)?;
                packed(&mut dev, r, &s, op, &p)
            }
        }
    })
}

pub unsafe fn miopenGetRNNWorkspaceSize(
    _h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    seq_len: c_int,
    x: *const miopenTensorDescriptor_t,
    bytes: Option<&mut usize>,
) -> Status {
    status((|| {
        let r = rnn(d)?;
        // SAFETY: the caller's.
        let (in_n, in_vec) = legacy_batches(r, &unsafe { descs(x, seq_len) }?, None)?;
        *deref(bytes)? = r.legacy_ws(&in_n, in_vec)?;
        Ok(())
    })())
}

pub unsafe fn miopenGetRNNTrainingReserveSize(
    _h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    seq_len: c_int,
    x: *const miopenTensorDescriptor_t,
    bytes: Option<&mut usize>,
) -> Status {
    status((|| {
        let r = rnn(d)?;
        // SAFETY: the caller's.
        let (in_n, in_vec) = legacy_batches(r, &unsafe { descs(x, seq_len) }?, None)?;
        *deref(bytes)? = r.legacy_rs(&in_n, in_vec)?;
        Ok(())
    })())
}

pub unsafe fn miopenGetRNNTempSpaceSizes(
    _h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    x: miopenSeqTensorDescriptor_t,
    mode: miopenRNNFWDMode_t::Type,
    ws: *mut usize,
    rs: *mut usize,
) -> Status {
    status((|| {
        let r = rnn(d)?;
        let x = seq_tensor(x)?;
        check(x.dtype == r.dtype, "Data type mismatch between descriptors")?;
        let w = r.seq_ws(x, mode == miopenRNNTraining)?;
        let s = r.seq_rs(x)?;
        // SAFETY: each output is null or one value (the API's contract).
        unsafe {
            if let Some(ws) = ws.as_mut() {
                *ws = w;
            }
            if mode == miopenRNNTraining
                && let Some(rs) = rs.as_mut()
            {
                *rs = s;
            }
        }
        Ok(())
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenRNNForwardTraining(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    seq_len: c_int,
    x_desc: *const miopenTensorDescriptor_t,
    x: *const c_void,
    hx_desc: miopenTensorDescriptor_t,
    hx: *const c_void,
    cx_desc: miopenTensorDescriptor_t,
    cx: *const c_void,
    _w_desc: miopenTensorDescriptor_t,
    w: *const c_void,
    y_desc: *const miopenTensorDescriptor_t,
    y: *mut c_void,
    hy_desc: miopenTensorDescriptor_t,
    hy: *mut c_void,
    cy_desc: miopenTensorDescriptor_t,
    cy: *mut c_void,
    ws: *mut c_void,
    ws_size: usize,
    rs: *mut c_void,
    rs_size: usize,
) -> Status {
    let a = Ptrs {
        x: x as u64,
        hx: hx as u64,
        cx: cx as u64,
        w: w as u64,
        y: y as u64,
        hy: hy as u64,
        cy: cy as u64,
        ws: ws as u64,
        ws_size,
        rs: rs as u64,
        rs_size,
        ..Default::default()
    };
    // SAFETY: the caller's.
    status(unsafe { legacy(h, d, seq_len, x_desc, y_desc, &[hx_desc, cx_desc, hy_desc, cy_desc], Op::Training, a) })
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenRNNForwardInference(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    seq_len: c_int,
    x_desc: *const miopenTensorDescriptor_t,
    x: *const c_void,
    hx_desc: miopenTensorDescriptor_t,
    hx: *const c_void,
    cx_desc: miopenTensorDescriptor_t,
    cx: *const c_void,
    _w_desc: miopenTensorDescriptor_t,
    w: *const c_void,
    y_desc: *const miopenTensorDescriptor_t,
    y: *mut c_void,
    hy_desc: miopenTensorDescriptor_t,
    hy: *mut c_void,
    cy_desc: miopenTensorDescriptor_t,
    cy: *mut c_void,
    ws: *mut c_void,
    ws_size: usize,
) -> Status {
    let a = Ptrs {
        x: x as u64,
        hx: hx as u64,
        cx: cx as u64,
        w: w as u64,
        y: y as u64,
        hy: hy as u64,
        cy: cy as u64,
        ws: ws as u64,
        ws_size,
        ..Default::default()
    };
    // SAFETY: the caller's.
    status(unsafe { legacy(h, d, seq_len, x_desc, y_desc, &[hx_desc, cx_desc, hy_desc, cy_desc], Op::Inference, a) })
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenRNNBackwardData(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    seq_len: c_int,
    y_desc: *const miopenTensorDescriptor_t,
    _y: *const c_void,
    _dy_desc: *const miopenTensorDescriptor_t,
    dy: *const c_void,
    dhy_desc: miopenTensorDescriptor_t,
    dhy: *const c_void,
    dcy_desc: miopenTensorDescriptor_t,
    dcy: *const c_void,
    _w_desc: miopenTensorDescriptor_t,
    w: *const c_void,
    hx_desc: miopenTensorDescriptor_t,
    hx: *const c_void,
    cx_desc: miopenTensorDescriptor_t,
    cx: *const c_void,
    dx_desc: *const miopenTensorDescriptor_t,
    dx: *mut c_void,
    dhx_desc: miopenTensorDescriptor_t,
    dhx: *mut c_void,
    dcx_desc: miopenTensorDescriptor_t,
    dcx: *mut c_void,
    ws: *mut c_void,
    ws_size: usize,
    rs: *mut c_void,
    rs_size: usize,
) -> Status {
    let a = Ptrs {
        dy: dy as u64,
        dhy: dhy as u64,
        dcy: dcy as u64,
        w: w as u64,
        hx: hx as u64,
        cx: cx as u64,
        dx: dx as u64,
        dhx: dhx as u64,
        dcx: dcx as u64,
        ws: ws as u64,
        ws_size,
        rs: rs as u64,
        rs_size,
        ..Default::default()
    };
    let hd = [dhx_desc, dhy_desc, dcy_desc, hx_desc, cx_desc, dcx_desc];
    // SAFETY: the caller's.
    status(unsafe { legacy(h, d, seq_len, dx_desc, y_desc, &hd, Op::BackwardData, a) })
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenRNNBackwardWeights(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    seq_len: c_int,
    x_desc: *const miopenTensorDescriptor_t,
    x: *const c_void,
    hx_desc: miopenTensorDescriptor_t,
    hx: *const c_void,
    y_desc: *const miopenTensorDescriptor_t,
    _y: *const c_void,
    _dw_desc: miopenTensorDescriptor_t,
    dw: *mut c_void,
    ws: *mut c_void,
    ws_size: usize,
    rs: *const c_void,
    rs_size: usize,
) -> Status {
    let a = Ptrs {
        x: x as u64,
        hx: hx as u64,
        dw: dw as u64,
        ws: ws as u64,
        ws_size,
        rs: rs as u64,
        rs_size,
        ..Default::default()
    };
    // SAFETY: the caller's.
    status(unsafe { legacy(h, d, seq_len, x_desc, y_desc, &[hx_desc], Op::BackwardWeights, a) })
}

/// The per-step batches of sequences of lengths `lens` sorted longest first, over `max_seq` steps.
fn seq_batches(lens: &[usize], max_seq: usize) -> Vec<usize> {
    (0..max_seq).map(|t| lens.iter().filter(|&&l| l > t).count()).collect()
}

/// `GetSamplesDescendingOrder`: the samples by length, longest first, stable.
fn descending(lens: &[i32]) -> Vec<usize> {
    let mut v: Vec<usize> = (0..lens.len()).collect();
    v.sort_by(|&a, &b| lens[b].cmp(&lens[a]));
    v
}

/// The row stride and the offset of step `t` of sample `b` of a padded layout (elements).
fn padded_at(layout: u32, batch: usize, max_seq: usize, vec: usize, t: usize, b: usize) -> (usize, usize) {
    if layout == miopenRNNDataBatchMajorPadded {
        (max_seq * vec, (b * max_seq + t) * vec)
    } else {
        (batch * vec, (t * batch + b) * vec)
    }
}

/// Copies between a sequence tensor of a padded layout at `padded` and its sequence-major packed form at `pk` (samples
/// in `order`, longest first): per sample its steps when the order is not the identity or the layout is batch-major,
/// else one copy per step (`RNNTensorBaseLayoutConverter`'s reorder and repacking).
#[allow(clippy::too_many_arguments)]
fn convert_seq(d: &Dev, x: &SeqTensorDesc, vec: usize, order: &[usize], padded: u64, pk: u64, to_packed: bool) -> R {
    let lens: Vec<usize> = order.iter().map(|&b| x.seq_lens[b].max(0) as usize).collect();
    let in_n = seq_batches(&lens, x.max_seq);
    let mut prefix = vec![0; x.max_seq + 1];
    for t in 0..x.max_seq {
        prefix[t + 1] = prefix[t] + in_n[t];
    }
    let identity = order.iter().enumerate().all(|(i, &b)| i == b);
    if identity && x.layout == miopenRNNDataSeqMajorPadded {
        for t in 0..x.max_seq {
            let (rs, off) = padded_at(x.layout, x.batch, x.max_seq, vec, t, 0);
            let (p, q) = (d.mat(padded, off, rs.min(vec)), d.mat(pk, prefix[t] * vec, vec));
            if to_packed { d.copy(in_n[t], vec, p, q) } else { d.copy(in_n[t], vec, q, p) }?;
        }
        return Ok(());
    }
    for (j, (&b, &len)) in order.iter().zip(&lens).enumerate() {
        for (t, &row) in prefix.iter().enumerate().take(len) {
            let (_, off) = padded_at(x.layout, x.batch, x.max_seq, vec, t, b);
            let (p, q) = (d.mat(padded, off, vec), d.mat(pk, (row + j) * vec, vec));
            if to_packed { d.copy(1, vec, p, q) } else { d.copy(1, vec, q, p) }?;
        }
    }
    Ok(())
}

/// Reorders the samples (dimension 1) of hidden states `[layers, batch, h]`: row `i` of `dst` is row `from[i]` of
/// `src` (`ReorderHiddenTensorGPUData`).
fn reorder_hidden(d: &Dev, hl: [usize; 3], from: &[usize], src: u64, dst: u64) -> R {
    for (i, &b) in from.iter().enumerate() {
        d.copy(hl[0], hl[2], d.mat(src, b * hl[2], hl[1] * hl[2]), d.mat(dst, i * hl[2], hl[1] * hl[2]))?;
    }
    Ok(())
}

/// Fills the padded sequence tensor `x` at `p` with its padding marker (`FillSeqTensorByPaddingMarker`).
fn fill_marker(d: &Dev, x: &SeqTensorDesc, vec: usize, p: u64) -> R {
    if x.padding.is_empty() {
        return Ok(());
    }
    let v = match (x.dtype, x.padding.len()) {
        (miopenHalf, 2) => crate::optensor::half_to_f32(u16::from_le_bytes([x.padding[0], x.padding[1]])),
        (_, 4) => f32::from_le_bytes([x.padding[0], x.padding[1], x.padding[2], x.padding[3]]),
        _ => return Ok(()),
    };
    d.fill(x.batch * x.max_seq, vec, v, d.mat(p, 0, vec))
}

/// The sequence-tensor API: MIOpen's checks (`RNNForward`, `RNNBackwardData`, `RNNBackwardWeights` of `rnn.cpp`),
/// the layout transform through the workspace for layouts other than sequence-major packed
/// (`RNNTransformerForward` and the others), and the packed body.
#[allow(clippy::too_many_arguments)]
fn seq_api(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    x_desc: miopenSeqTensorDescriptor_t,
    y_desc: miopenSeqTensorDescriptor_t,
    h_desc: miopenTensorDescriptor_t,
    c_desc: miopenTensorDescriptor_t,
    w_size: usize,
    op: Op,
    a: Ptrs,
) -> R {
    let r = rnn(d)?;
    let (x, y) = (seq_tensor(x_desc)?, seq_tensor(y_desc)?);
    let data = match op {
        Op::Training | Op::Inference => [a.x, a.w, a.y],
        Op::BackwardData => [a.dx, a.w, a.dy],
        Op::BackwardWeights => [a.x, a.dw, 1],
    };
    check(data.iter().all(|&v| v != 0), "null data")?;
    let hd = tensor(h_desc)?;
    if op != Op::BackwardWeights {
        check(hd.lens.len() == tensor(c_desc)?.lens.len(), "hidden-state descriptors of differing ranks")?;
    }
    check(x.dtype == r.dtype, "Data type mismatch between descriptors")?;
    check(y.layout == x.layout && y.seq_lens == x.seq_lens && y.dtype == x.dtype, "x and y sequence tensors")?;
    check(x.batch > 0 && x.max_seq > 0, "empty sequence tensor")?;
    // MIOpen asks for the training reserve's size in every call, inference included (`rnn.cpp:1405`).
    throw(a.rs_size >= r.seq_rs(x)?, "Reservespace is required")?;
    let training = op != Op::Inference;
    throw(a.ws != 0 && a.ws_size >= r.seq_ws(x, training)?, "Workspace is required")?;
    check(w_size >= r.params_bytes(x.vector)?, "WeightSpace is too small")?;
    let hl = &hd.lens;
    check(
        hl.len() == 3 && hl[0] == r.layers * r.dirs() && hl[1] == x.batch && hl[2] == r.hsize,
        "hidden-state lengths",
    )?;
    let hl = [hl[0], hl[1], hl[2]];
    let order = descending(&x.seq_lens);
    let lens: Vec<usize> = order.iter().map(|&b| x.seq_lens[b].max(0) as usize).collect();
    let in_n = seq_batches(&lens, x.max_seq);
    let s = shape(r, in_n, x.vector, hl)?;
    check_packed(r, &s, y.vector)?;
    let (in_vec, out_vec) = (x.vector, y.vector);
    let h = handle(h)?;
    h.timed(|h| {
        let mut dev = Dev::new(h, r.dtype == miopenHalf, gemm_func(op))?;
        if x.layout == miopenRNNDataSeqMajorNotPadded {
            return packed(&mut dev, r, &s, op, &a);
        }
        let ts = r.type_size();
        let (px, py) = (x.batch * x.max_seq * in_vec * ts, x.batch * x.max_seq * out_vec * ts);
        let hbytes = (hl[0] * hl[1] * hl[2] * ts) as u64;
        let shift = (r.transform_tmp(x.batch, x.max_seq, in_vec, training) * ts) as u64;
        let mut p = a;
        (p.ws, p.ws_size) = (a.ws + shift, a.ws_size - shift as usize);
        let back: Vec<usize> = {
            let mut v = vec![0; order.len()];
            for (i, &b) in order.iter().enumerate() {
                v[b] = i;
            }
            v
        };
        match op {
            Op::Training | Op::Inference => {
                (p.x, p.y) = (a.ws, a.ws + px as u64);
                let tmp = a.ws + (px + py) as u64;
                let [thx, thy, tcx, tcy] = [0, 1, 2, 3].map(|i| tmp + i * hbytes);
                convert_seq(&dev, x, in_vec, &order, a.x, p.x, true)?;
                if a.hx != 0 {
                    reorder_hidden(&dev, hl, &order, a.hx, thx)?;
                    p.hx = thx;
                }
                if a.cx != 0 {
                    reorder_hidden(&dev, hl, &order, a.cx, tcx)?;
                    p.cx = tcx;
                }
                p.hy = if a.hy != 0 { thy } else { 0 };
                p.cy = if a.cy != 0 { tcy } else { 0 };
                packed(&mut dev, r, &s, op, &p)?;
                if a.hy != 0 {
                    reorder_hidden(&dev, hl, &back, thy, a.hy)?;
                }
                if a.cy != 0 {
                    reorder_hidden(&dev, hl, &back, tcy, a.cy)?;
                }
                fill_marker(&dev, y, out_vec, a.y)?;
                convert_seq(&dev, y, out_vec, &order, a.y, p.y, false)
            }
            Op::BackwardData => {
                (p.dy, p.dx) = (a.ws, a.ws + py as u64);
                let tmp = a.ws + (px + py) as u64;
                let [thx, tdhy, tdhx, tcx, tdcy, tdcx] = [0, 1, 2, 3, 4, 5].map(|i| tmp + i * hbytes);
                convert_seq(&dev, y, out_vec, &order, a.dy, p.dy, true)?;
                for (src, t, dst) in [(a.hx, thx, &mut p.hx), (a.dhy, tdhy, &mut p.dhy), (a.cx, tcx, &mut p.cx)] {
                    if src != 0 {
                        reorder_hidden(&dev, hl, &order, src, t)?;
                        *dst = t;
                    }
                }
                if a.dcy != 0 {
                    reorder_hidden(&dev, hl, &order, a.dcy, tdcy)?;
                    p.dcy = tdcy;
                }
                p.dhx = if a.dhx != 0 { tdhx } else { 0 };
                p.dcx = if a.dcx != 0 { tdcx } else { 0 };
                packed(&mut dev, r, &s, op, &p)?;
                if a.dhx != 0 {
                    reorder_hidden(&dev, hl, &back, tdhx, a.dhx)?;
                }
                if a.dcx != 0 {
                    reorder_hidden(&dev, hl, &back, tdcx, a.dcx)?;
                }
                fill_marker(&dev, x, in_vec, a.dx)?;
                convert_seq(&dev, x, in_vec, &order, a.dx, p.dx, false)
            }
            Op::BackwardWeights => {
                p.x = a.ws;
                let thx = a.ws + px as u64;
                convert_seq(&dev, x, in_vec, &order, a.x, p.x, true)?;
                if a.hx != 0 {
                    reorder_hidden(&dev, hl, &order, a.hx, thx)?;
                    p.hx = thx;
                }
                packed(&mut dev, r, &s, op, &p)
            }
        }
    })
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenRNNForward(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    mode: miopenRNNFWDMode_t::Type,
    x_desc: miopenSeqTensorDescriptor_t,
    x: *const c_void,
    h_desc: miopenTensorDescriptor_t,
    hx: *const c_void,
    hy: *mut c_void,
    c_desc: miopenTensorDescriptor_t,
    cx: *const c_void,
    cy: *mut c_void,
    y_desc: miopenSeqTensorDescriptor_t,
    y: *mut c_void,
    w: *const c_void,
    w_size: usize,
    ws: *mut c_void,
    ws_size: usize,
    rs: *mut c_void,
    rs_size: usize,
) -> Status {
    status((|| {
        let op = match mode {
            miopenRNNTraining => Op::Training,
            miopenRNNInference => Op::Inference,
            _ => return Err(BAD_PARM),
        };
        let a = Ptrs {
            x: x as u64,
            hx: hx as u64,
            cx: cx as u64,
            w: w as u64,
            y: y as u64,
            hy: hy as u64,
            cy: cy as u64,
            ws: ws as u64,
            ws_size,
            rs: rs as u64,
            rs_size,
            ..Default::default()
        };
        seq_api(h, d, x_desc, y_desc, h_desc, c_desc, w_size, op, a)
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenRNNBackwardSeqData(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    y_desc: miopenSeqTensorDescriptor_t,
    _y: *const c_void,
    dy: *const c_void,
    h_desc: miopenTensorDescriptor_t,
    hx: *const c_void,
    dhy: *const c_void,
    dhx: *mut c_void,
    c_desc: miopenTensorDescriptor_t,
    cx: *const c_void,
    dcy: *const c_void,
    dcx: *mut c_void,
    x_desc: miopenSeqTensorDescriptor_t,
    dx: *mut c_void,
    w: *const c_void,
    w_size: usize,
    ws: *mut c_void,
    ws_size: usize,
    rs: *mut c_void,
    rs_size: usize,
) -> Status {
    let a = Ptrs {
        dy: dy as u64,
        dhy: dhy as u64,
        dcy: dcy as u64,
        w: w as u64,
        hx: hx as u64,
        cx: cx as u64,
        dx: dx as u64,
        dhx: dhx as u64,
        dcx: dcx as u64,
        ws: ws as u64,
        ws_size,
        rs: rs as u64,
        rs_size,
        ..Default::default()
    };
    status(seq_api(h, d, x_desc, y_desc, h_desc, c_desc, w_size, Op::BackwardData, a))
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenRNNBackwardWeightsSeqTensor(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    x_desc: miopenSeqTensorDescriptor_t,
    x: *const c_void,
    h_desc: miopenTensorDescriptor_t,
    hx: *const c_void,
    y_desc: miopenSeqTensorDescriptor_t,
    _y: *const c_void,
    dw: *mut c_void,
    w_size: usize,
    ws: *mut c_void,
    ws_size: usize,
    rs: *const c_void,
    rs_size: usize,
) -> Status {
    let a = Ptrs {
        x: x as u64,
        hx: hx as u64,
        dw: dw as u64,
        ws: ws as u64,
        ws_size,
        rs: rs as u64,
        rs_size,
        ..Default::default()
    };
    status(seq_api(h, d, x_desc, y_desc, h_desc, h_desc, w_size, Op::BackwardWeights, a))
}
