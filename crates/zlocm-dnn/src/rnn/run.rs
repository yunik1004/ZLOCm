//! Running MIOpen RNNs on cuDNN: workspace and reserve sizes, forward (training and inference), backward data and
//! backward weights, for the legacy API (one descriptor per time step: packed batches that do not grow, or padded
//! with `miopenRNNIOWithPadding`) and the sequence tensor API (`miopenRNNForward` and its backward functions).
//!
//! The workspace MIOpen's callers allocate holds, in order: cuDNN's workspace (the backward-weights call reads what
//! the backward-data call left there, as with MIOpen), a cuDNN weight space the parameters are copied into from
//! MIOpen's layout, one for the weight gradients, and the sequence lengths cuDNN reads on the device. The reserve
//! is cuDNN's.

use super::{RnnDesc, rnn};
use crate::cudnn::{self, CudnnStatus, Desc, call, cudnn_fns};
use crate::entry::{BAD_PARM, R, Status, check, deref, status};
use crate::handle::{Handle, handle};
use crate::seqtensor::{SeqTensorDesc, seq_tensor};
use crate::tensor::{TensorDesc, tensor};
use std::ffi::{c_int, c_void};
use zlocm_dnn_sys::miopenRNNBaseLayout_t::*;
use zlocm_dnn_sys::miopenRNNBiasMode_t::*;
use zlocm_dnn_sys::miopenRNNFWDMode_t::*;
use zlocm_dnn_sys::miopenRNNInputMode_t::*;
use zlocm_dnn_sys::miopenRNNPaddingMode_t::*;
use zlocm_dnn_sys::*;

cudnn_fns! {
    pub struct RnnFns {
        fn cudnnCreateRNNDescriptor(d: *mut Desc) -> CudnnStatus;
        fn cudnnDestroyRNNDescriptor(d: Desc) -> CudnnStatus;
        fn cudnnSetRNNDescriptor_v8(d: Desc, algo: u32, cell: u32, bias: u32, dir: u32, input: u32, dt: u32,
            math_prec: u32, math_type: u32, input_size: i32, hidden: i32, proj: i32, layers: i32, dropout: Desc,
            aux: u32) -> CudnnStatus;
        fn cudnnCreateRNNDataDescriptor(d: *mut Desc) -> CudnnStatus;
        fn cudnnDestroyRNNDataDescriptor(d: Desc) -> CudnnStatus;
        fn cudnnSetRNNDataDescriptor(d: Desc, dt: u32, layout: u32, max_seq: c_int, batch: c_int, vector: c_int,
            seq_lens: *const c_int, fill: *mut c_void) -> CudnnStatus;
        fn cudnnGetRNNWeightSpaceSize(h: cudnn::Handle, d: Desc, size: *mut usize) -> CudnnStatus;
        fn cudnnGetRNNWeightParams(h: cudnn::Handle, d: Desc, layer: i32, size: usize, w: *const c_void, lin: i32,
            m: Desc, m_addr: *mut *mut c_void, b: Desc, b_addr: *mut *mut c_void) -> CudnnStatus;
        fn cudnnGetRNNTempSpaceSizes(h: cudnn::Handle, d: Desc, mode: u32, x: Desc, ws: *mut usize, rs: *mut usize)
            -> CudnnStatus;
        fn cudnnRNNForward(h: cudnn::Handle, d: Desc, mode: u32, seq: *const i32, xd: Desc, x: *const c_void,
            yd: Desc, y: *mut c_void, hd: Desc, hx: *const c_void, hy: *mut c_void, cd: Desc, cx: *const c_void,
            cy: *mut c_void, w_size: usize, w: *const c_void, ws_size: usize, ws: *mut c_void, rs_size: usize,
            rs: *mut c_void) -> CudnnStatus;
        fn cudnnRNNBackwardData_v8(h: cudnn::Handle, d: Desc, seq: *const i32, yd: Desc, y: *const c_void,
            dy: *const c_void, xd: Desc, dx: *mut c_void, hd: Desc, hx: *const c_void, dhy: *const c_void,
            dhx: *mut c_void, cd: Desc, cx: *const c_void, dcy: *const c_void, dcx: *mut c_void, w_size: usize,
            w: *const c_void, ws_size: usize, ws: *mut c_void, rs_size: usize, rs: *mut c_void) -> CudnnStatus;
        fn cudnnRNNBackwardWeights_v8(h: cudnn::Handle, d: Desc, add: u32, seq: *const i32, xd: Desc,
            x: *const c_void, hd: Desc, hx: *const c_void, yd: Desc, y: *const c_void, w_size: usize,
            dw: *mut c_void, ws_size: usize, ws: *mut c_void, rs_size: usize, rs: *mut c_void) -> CudnnStatus;
    }
}

/// `cudnnRNNDataLayout_t` values.
const SEQ_MAJOR_UNPACKED: u32 = 0;
const SEQ_MAJOR_PACKED: u32 = 1;
const BATCH_MAJOR_UNPACKED: u32 = 2;
/// `cudnnForwardMode_t` values.
const FWD_INFERENCE: u32 = 0;
const FWD_TRAINING: u32 = 1;
/// `CUDNN_RNN_PADDED_IO_ENABLED`.
const PADDED_IO: u32 = 1;
/// `CUDNN_DEFAULT_MATH`, `CUDNN_TENSOR_OP_MATH` and `CUDNN_FMA_MATH`.
const TENSOR_OP_MATH: u32 = 1;
const FMA_MATH: u32 = 3;
/// Alignment of the parts of the workspace.
const ALIGN: usize = 256;

/// The shape of one call's inputs and outputs.
#[derive(Clone, Debug)]
pub struct Io {
    /// `cudnnRNNDataLayout_t`.
    layout: u32,
    max_seq: usize,
    batch: usize,
    in_vec: usize,
    out_vec: usize,
    seq_lens: Vec<i32>,
    /// The value written into the padding of outputs (one element), if any.
    fill: Option<Vec<u8>>,
}

/// The shape of the legacy API's per-step descriptors `x` (and `y`, checked against it).
fn legacy_io(r: &RnnDesc, x: &[&TensorDesc], y: Option<&[&TensorDesc]>) -> R<Io> {
    check(!x.is_empty() && x[0].lens.len() >= 2, "RNN input descriptors")?;
    check(x[0].dtype == r.dtype, "data type mismatch between descriptors")?;
    let batches: Vec<usize> = x.iter().map(|t| t.lens[0]).collect();
    check(batches[0] > 0, "input batch is zero")?;
    check(batches.windows(2).all(|w| w[1] <= w[0]), "batch size must not ascend")?;
    let out_vec = r.hsize * r.dirs();
    if let Some(y) = y {
        check(y.len() == x.len(), "as many output descriptors as input ones")?;
        for (a, b) in x.iter().zip(y) {
            check(b.lens.len() >= 2 && b.lens[0] == a.lens[0] && b.lens[1] == out_vec, "RNN output descriptors")?;
        }
    }
    let seq_lens = (0..batches[0]).map(|b| batches.iter().filter(|&&n| n > b).count() as i32).collect();
    let padded = r.padding == miopenRNNIOWithPadding;
    Ok(Io {
        layout: if padded { SEQ_MAJOR_UNPACKED } else { SEQ_MAJOR_PACKED },
        max_seq: x.len(),
        batch: batches[0],
        in_vec: x[0].lens[1],
        out_vec,
        seq_lens,
        fill: padded.then(|| vec![0; r.type_size()]),
    })
}

/// The shape of the sequence tensors `x` and `y` (`y` gives the padding marker).
fn seq_io(r: &RnnDesc, x: &SeqTensorDesc, y: Option<&SeqTensorDesc>) -> R<Io> {
    check(x.dtype == r.dtype, "data type mismatch between descriptors")?;
    let layout = match x.layout {
        miopenRNNDataSeqMajorNotPadded => SEQ_MAJOR_PACKED,
        miopenRNNDataSeqMajorPadded => SEQ_MAJOR_UNPACKED,
        miopenRNNDataBatchMajorPadded => BATCH_MAJOR_UNPACKED,
        _ => return Err(BAD_PARM),
    };
    check(x.batch > 0 && x.max_seq > 0, "empty sequence tensor")?;
    let out_vec = r.hsize * r.dirs();
    if let Some(y) = y {
        check(y.layout == x.layout && y.seq_lens == x.seq_lens && y.dtype == x.dtype, "x and y sequence tensors")?;
        check(y.vector == out_vec, "y's vector length is the hidden size times the directions")?;
    }
    Ok(Io {
        layout,
        max_seq: x.max_seq,
        batch: x.batch,
        in_vec: x.vector,
        out_vec,
        seq_lens: x.seq_lens.clone(),
        fill: y.filter(|y| !y.padding.is_empty()).map(|y| y.padding.clone()),
    })
}

/// The cuDNN dropout descriptor between layers: the MIOpen dropout descriptor's, or none.
fn dropout(r: &RnnDesc, h: &mut Handle) -> R<Desc> {
    if r.dropout.is_null() { Ok(std::ptr::null_mut()) } else { crate::dropout::cudnn_dropout(r.dropout, h) }
}

/// cuDNN's descriptors of one call, destroyed on drop, and the parts of the workspace.
struct Net {
    f: &'static RnnFns,
    cudnn: cudnn::Handle,
    rnn: Desc,
    x: Desc,
    y: Desc,
    hc: cudnn::Tensor,
    weight_space: usize,
    /// cuDNN's workspace (the larger of training's and inference's) and reserve (training's).
    ws: usize,
    rs: usize,
}

impl Drop for Net {
    fn drop(&mut self) {
        // SAFETY: descriptors this value made.
        unsafe {
            if !self.x.is_null() {
                (self.f.cudnnDestroyRNNDataDescriptor)(self.x);
            }
            if !self.y.is_null() {
                (self.f.cudnnDestroyRNNDataDescriptor)(self.y);
            }
            if !self.rnn.is_null() {
                (self.f.cudnnDestroyRNNDescriptor)(self.rnn);
            }
        }
    }
}

fn align(n: usize) -> usize {
    n.div_ceil(ALIGN) * ALIGN
}

impl Net {
    fn new(h: &mut Handle, r: &RnnDesc, io: &Io) -> R<Self> {
        let f = RnnFns::get()?;
        check(r.gates > 0 && r.hsize > 0 && r.layers > 0, "the RNN descriptor is not set")?;
        if r.input_mode == miopenRNNskip {
            check(io.in_vec == r.hsize, "in skip mode the input size must be the hidden size")?;
        }
        let dropout = dropout(r, h)?;
        let cudnn = h.cudnn()?;
        let dt = cudnn::data_type(r.dtype)?;
        let mut net = Self {
            f,
            cudnn,
            rnn: std::ptr::null_mut(),
            x: std::ptr::null_mut(),
            y: std::ptr::null_mut(),
            hc: cudnn::Tensor::with(&[r.layers * r.dirs(), io.batch, r.hsize], &[io.batch * r.hsize, r.hsize, 1], dt)?,
            weight_space: 0,
            ws: 0,
            rs: 0,
        };
        call!(f.cudnnCreateRNNDescriptor(&mut net.rnn))?;
        let half = dt == cudnn::dt::HALF;
        let aux = if io.layout == SEQ_MAJOR_PACKED { 0 } else { PADDED_IO };
        call!(f.cudnnSetRNNDescriptor_v8(
            net.rnn,
            0,
            r.mode,
            if r.bias == miopenRNNwithBias { 2 } else { 0 },
            r.dir,
            r.input_mode,
            dt,
            cudnn::dt::FLOAT,
            if half { TENSOR_OP_MATH } else { FMA_MATH },
            io.in_vec as i32,
            r.hsize as i32,
            r.hsize as i32,
            r.layers as i32,
            dropout,
            aux
        ))?;
        let mut fill = io.fill.clone();
        for (d, vec, fill) in [(&mut net.x, io.in_vec, None), (&mut net.y, io.out_vec, fill.as_mut())] {
            call!(f.cudnnCreateRNNDataDescriptor(d))?;
            let fill = fill.map_or(std::ptr::null_mut(), |v| v.as_mut_ptr().cast());
            call!(f.cudnnSetRNNDataDescriptor(
                *d,
                dt,
                io.layout,
                io.max_seq as c_int,
                io.batch as c_int,
                vec as c_int,
                io.seq_lens.as_ptr(),
                fill
            ))?;
        }
        call!(f.cudnnGetRNNWeightSpaceSize(cudnn, net.rnn, &mut net.weight_space))?;
        let (mut ws_train, mut rs, mut ws_inf, mut unused) = (0, 0, 0, 0);
        call!(f.cudnnGetRNNTempSpaceSizes(cudnn, net.rnn, FWD_TRAINING, net.x, &mut ws_train, &mut rs))?;
        call!(f.cudnnGetRNNTempSpaceSizes(cudnn, net.rnn, FWD_INFERENCE, net.x, &mut ws_inf, &mut unused))?;
        net.ws = ws_train.max(ws_inf);
        net.rs = rs;
        Ok(net)
    }

    /// Offsets of the weight space, the weight gradient space and the sequence lengths in the workspace, and its
    /// size.
    fn parts(&self, io: &Io) -> (usize, usize, usize, usize) {
        let w = align(self.ws);
        let dw = align(w + self.weight_space);
        let seq = align(dw + self.weight_space);
        (w, dw, seq, seq + 4 * io.batch)
    }

    /// The copies between MIOpen's parameter layout (element offset) and the cuDNN weight space at `space` (address),
    /// with their lengths in elements.
    fn copies(&self, r: &RnnDesc, input: usize, space: u64) -> R<Vec<(usize, u64, usize)>> {
        let dt = cudnn::dt::FLOAT;
        let (m, b) =
            (cudnn::Tensor::with(&[1, 1, 1], &[1, 1, 1], dt)?, cudnn::Tensor::with(&[1, 1, 1], &[1, 1, 1], dt)?);
        let f = self.f;
        let mut out = Vec::new();
        for layer in 0..r.layers * r.dirs() {
            for id in 0..2 * r.gates {
                let lin = r.cudnn_lin(id);
                let (mut ma, mut ba) = (std::ptr::null_mut(), std::ptr::null_mut());
                call!(f.cudnnGetRNNWeightParams(
                    self.cudnn,
                    self.rnn,
                    layer as i32,
                    self.weight_space,
                    space as *const c_void,
                    lin as i32,
                    m.0,
                    &mut ma,
                    b.0,
                    &mut ba
                ))?;
                if !ma.is_null() && !r.skipped(layer, id) {
                    let [rows, cols] = r.param_dims(input, layer, id);
                    out.push((r.param_offset(input, layer, id), ma as u64, rows * cols));
                }
                if !ba.is_null() && r.bias == miopenRNNwithBias {
                    out.push((r.bias_base(input) + r.bias_offset(layer, id), ba as u64, r.hsize));
                }
            }
        }
        Ok(out)
    }
}

/// The workspace and reserve bytes of `io` (`miopenGetRNNWorkspaceSize`, `miopenGetRNNTrainingReserveSize`).
fn sizes(h: miopenHandle_t, r: &RnnDesc, io: &Io) -> R<(usize, usize)> {
    let h = handle(h)?;
    let net = Net::new(h, r, io)?;
    Ok((net.parts(io).3, net.rs))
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
    ws: u64,
    ws_size: usize,
    rs: u64,
    rs_size: usize,
}

/// What a call computes.
#[derive(Clone, Copy, PartialEq)]
enum Op {
    Inference,
    Training,
    BackwardData,
    BackwardWeights,
}

fn p(v: u64) -> *mut c_void {
    v as *mut c_void
}

/// Runs `op` of the RNN `r` on inputs shaped as `io`.
fn execute(h: miopenHandle_t, r: &RnnDesc, io: &Io, op: Op, a: Ptrs) -> R {
    let h = handle(h)?;
    h.timed(|h| {
        let net = Net::new(h, r, io)?;
        let (w_off, dw_off, seq_off, total) = net.parts(io);
        check(a.ws != 0 && a.ws_size >= total, "workspace is required")?;
        if op != Op::Inference {
            check(a.rs != 0 || net.rs == 0, "reserve space is required")?;
            check(a.rs_size >= net.rs, "reserve space is too small")?;
        }
        let (space, dspace, seq) = (a.ws + w_off as u64, a.ws + dw_off as u64, a.ws + seq_off as u64);
        let lens: Vec<u8> = io.seq_lens.iter().flat_map(|l| l.to_ne_bytes()).collect();
        h.upload(seq, &lens)?;
        let ts = r.type_size();
        let f = net.f;
        let seq = seq as *const i32;
        let (ws, ws_size) = (p(a.ws), net.ws);
        match op {
            Op::BackwardWeights => {
                check(a.x != 0 && a.dx != 0, "null x or dw")?;
                h.zero(dspace, net.weight_space)?;
                call!(f.cudnnRNNBackwardWeights_v8(
                    net.cudnn,
                    net.rnn,
                    0,
                    seq,
                    net.x,
                    p(a.x),
                    net.hc.0,
                    p(a.hx),
                    net.y,
                    p(a.y),
                    net.weight_space,
                    p(dspace),
                    ws_size,
                    ws,
                    a.rs_size,
                    p(a.rs)
                ))?;
                // MIOpen sets the gradients (it zeroes dw first): the parts cuDNN has no counterpart of stay zero.
                h.zero(a.dx, r.params_bytes(io.in_vec)?)?;
                for (o, c, n) in net.copies(r, io.in_vec, dspace)? {
                    h.copy(a.dx + (o * ts) as u64, c, n * ts)?;
                }
                Ok(())
            }
            _ => {
                check(a.w != 0, "null weights")?;
                for (o, c, n) in net.copies(r, io.in_vec, space)? {
                    h.copy(c, a.w + (o * ts) as u64, n * ts)?;
                }
                if op == Op::BackwardData {
                    check(a.dy != 0 && a.dx != 0 && a.y != 0, "null y, dy or dx")?;
                    call!(f.cudnnRNNBackwardData_v8(
                        net.cudnn,
                        net.rnn,
                        seq,
                        net.y,
                        p(a.y),
                        p(a.dy),
                        net.x,
                        p(a.dx),
                        net.hc.0,
                        p(a.hx),
                        p(a.dhy),
                        p(a.dhx),
                        net.hc.0,
                        p(a.cx),
                        p(a.dcy),
                        p(a.dcx),
                        net.weight_space,
                        p(space),
                        ws_size,
                        ws,
                        a.rs_size,
                        p(a.rs)
                    ))
                } else {
                    check(a.x != 0 && a.y != 0, "null x or y")?;
                    let training = op == Op::Training;
                    call!(f.cudnnRNNForward(
                        net.cudnn,
                        net.rnn,
                        if training { FWD_TRAINING } else { FWD_INFERENCE },
                        seq,
                        net.x,
                        p(a.x),
                        net.y,
                        p(a.y),
                        net.hc.0,
                        p(a.hx),
                        p(a.hy),
                        net.hc.0,
                        p(a.cx),
                        p(a.cy),
                        net.weight_space,
                        p(space),
                        ws_size,
                        ws,
                        if training { a.rs_size } else { 0 },
                        if training { p(a.rs) } else { std::ptr::null_mut() }
                    ))
                }
            }
        }
    })
}

/// The per-step descriptors `d[0..n]`.
unsafe fn descs<'a>(d: *const miopenTensorDescriptor_t, n: c_int) -> R<Vec<&'a TensorDesc>> {
    check(n > 0, "sequence length must be positive")?;
    // SAFETY: `n` descriptors (the API's contract).
    unsafe { crate::tensor::slice(d, n) }?.iter().map(|&t| tensor(t)).collect()
}

pub unsafe fn miopenGetRNNWorkspaceSize(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    seq_len: c_int,
    x: *const miopenTensorDescriptor_t,
    bytes: Option<&mut usize>,
) -> Status {
    status((|| {
        let r = rnn(d)?;
        // SAFETY: the caller's.
        let io = legacy_io(r, &unsafe { descs(x, seq_len) }?, None)?;
        *deref(bytes)? = sizes(h, r, &io)?.0;
        Ok(())
    })())
}

pub unsafe fn miopenGetRNNTrainingReserveSize(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    seq_len: c_int,
    x: *const miopenTensorDescriptor_t,
    bytes: Option<&mut usize>,
) -> Status {
    status((|| {
        let r = rnn(d)?;
        // SAFETY: the caller's.
        let io = legacy_io(r, &unsafe { descs(x, seq_len) }?, None)?;
        *deref(bytes)? = sizes(h, r, &io)?.1;
        Ok(())
    })())
}

pub unsafe fn miopenGetRNNTempSpaceSizes(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    x: miopenSeqTensorDescriptor_t,
    mode: miopenRNNFWDMode_t::Type,
    ws: *mut usize,
    rs: *mut usize,
) -> Status {
    status((|| {
        let r = rnn(d)?;
        let mut io = seq_io(r, seq_tensor(x)?, None)?;
        // The sizes for the longest sequences the tensor admits (MIOpen's `GetMaxWorkspaceSize`).
        io.seq_lens = vec![io.max_seq as i32; io.batch];
        let (w, s) = sizes(h, r, &io)?;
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
unsafe fn legacy_forward(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    seq_len: c_int,
    x_desc: *const miopenTensorDescriptor_t,
    y_desc: *const miopenTensorDescriptor_t,
    op: Op,
    a: Ptrs,
) -> R {
    let r = rnn(d)?;
    // SAFETY: the caller's.
    let (x, y) = unsafe { (descs(x_desc, seq_len)?, descs(y_desc, seq_len)?) };
    let io = legacy_io(r, &x, Some(&y))?;
    execute(h, r, &io, op, a)
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenRNNForwardTraining(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    seq_len: c_int,
    x_desc: *const miopenTensorDescriptor_t,
    x: *const c_void,
    _hx_desc: miopenTensorDescriptor_t,
    hx: *const c_void,
    _cx_desc: miopenTensorDescriptor_t,
    cx: *const c_void,
    _w_desc: miopenTensorDescriptor_t,
    w: *const c_void,
    y_desc: *const miopenTensorDescriptor_t,
    y: *mut c_void,
    _hy_desc: miopenTensorDescriptor_t,
    hy: *mut c_void,
    _cy_desc: miopenTensorDescriptor_t,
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
    status(unsafe { legacy_forward(h, d, seq_len, x_desc, y_desc, Op::Training, a) })
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenRNNForwardInference(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    seq_len: c_int,
    x_desc: *const miopenTensorDescriptor_t,
    x: *const c_void,
    _hx_desc: miopenTensorDescriptor_t,
    hx: *const c_void,
    _cx_desc: miopenTensorDescriptor_t,
    cx: *const c_void,
    _w_desc: miopenTensorDescriptor_t,
    w: *const c_void,
    y_desc: *const miopenTensorDescriptor_t,
    y: *mut c_void,
    _hy_desc: miopenTensorDescriptor_t,
    hy: *mut c_void,
    _cy_desc: miopenTensorDescriptor_t,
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
    status(unsafe { legacy_forward(h, d, seq_len, x_desc, y_desc, Op::Inference, a) })
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenRNNBackwardData(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    seq_len: c_int,
    y_desc: *const miopenTensorDescriptor_t,
    y: *const c_void,
    _dy_desc: *const miopenTensorDescriptor_t,
    dy: *const c_void,
    _dhy_desc: miopenTensorDescriptor_t,
    dhy: *const c_void,
    _dcy_desc: miopenTensorDescriptor_t,
    dcy: *const c_void,
    _w_desc: miopenTensorDescriptor_t,
    w: *const c_void,
    _hx_desc: miopenTensorDescriptor_t,
    hx: *const c_void,
    _cx_desc: miopenTensorDescriptor_t,
    cx: *const c_void,
    dx_desc: *const miopenTensorDescriptor_t,
    dx: *mut c_void,
    _dhx_desc: miopenTensorDescriptor_t,
    dhx: *mut c_void,
    _dcx_desc: miopenTensorDescriptor_t,
    dcx: *mut c_void,
    ws: *mut c_void,
    ws_size: usize,
    rs: *mut c_void,
    rs_size: usize,
) -> Status {
    let a = Ptrs {
        y: y as u64,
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
    // SAFETY: the caller's.
    status(unsafe { legacy_forward(h, d, seq_len, dx_desc, y_desc, Op::BackwardData, a) })
}

/// `dw` travels in `Ptrs::dx` for the weights' gradient.
#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenRNNBackwardWeights(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    seq_len: c_int,
    x_desc: *const miopenTensorDescriptor_t,
    x: *const c_void,
    _hx_desc: miopenTensorDescriptor_t,
    hx: *const c_void,
    y_desc: *const miopenTensorDescriptor_t,
    y: *const c_void,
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
        y: y as u64,
        dx: dw as u64,
        ws: ws as u64,
        ws_size,
        rs: rs as u64,
        rs_size,
        ..Default::default()
    };
    // SAFETY: the caller's.
    status(unsafe { legacy_forward(h, d, seq_len, x_desc, y_desc, Op::BackwardWeights, a) })
}

/// The shape of a sequence-tensor call, checking the parameters' size.
fn seq_call(
    d: miopenRNNDescriptor_t,
    x: miopenSeqTensorDescriptor_t,
    y: miopenSeqTensorDescriptor_t,
    w_size: usize,
) -> R<(&'static RnnDesc, Io)> {
    let r = rnn(d)?;
    let io = seq_io(r, seq_tensor(x)?, Some(seq_tensor(y)?))?;
    check(w_size >= r.params_bytes(io.in_vec)?, "weight space is too small")?;
    Ok((r, io))
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenRNNForward(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    mode: miopenRNNFWDMode_t::Type,
    x_desc: miopenSeqTensorDescriptor_t,
    x: *const c_void,
    _h_desc: miopenTensorDescriptor_t,
    hx: *const c_void,
    hy: *mut c_void,
    _c_desc: miopenTensorDescriptor_t,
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
        let (r, io) = seq_call(d, x_desc, y_desc, w_size)?;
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
        execute(h, r, &io, op, a)
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenRNNBackwardSeqData(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    y_desc: miopenSeqTensorDescriptor_t,
    y: *const c_void,
    dy: *const c_void,
    _h_desc: miopenTensorDescriptor_t,
    hx: *const c_void,
    dhy: *const c_void,
    dhx: *mut c_void,
    _c_desc: miopenTensorDescriptor_t,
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
    status((|| {
        let (r, io) = seq_call(d, x_desc, y_desc, w_size)?;
        let a = Ptrs {
            y: y as u64,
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
        execute(h, r, &io, Op::BackwardData, a)
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenRNNBackwardWeightsSeqTensor(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    x_desc: miopenSeqTensorDescriptor_t,
    x: *const c_void,
    _h_desc: miopenTensorDescriptor_t,
    hx: *const c_void,
    y_desc: miopenSeqTensorDescriptor_t,
    y: *const c_void,
    dw: *mut c_void,
    w_size: usize,
    ws: *mut c_void,
    ws_size: usize,
    rs: *const c_void,
    rs_size: usize,
) -> Status {
    status((|| {
        let (r, io) = seq_call(d, x_desc, y_desc, w_size)?;
        let a = Ptrs {
            x: x as u64,
            hx: hx as u64,
            y: y as u64,
            dx: dw as u64,
            ws: ws as u64,
            ws_size,
            rs: rs as u64,
            rs_size,
            ..Default::default()
        };
        execute(h, r, &io, Op::BackwardWeights, a)
    })())
}
