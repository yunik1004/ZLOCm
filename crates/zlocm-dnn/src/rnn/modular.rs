//! MIOpen's modular LSTM solvers and its multi-stream LSTM forward, for the unidirectional linear-input LSTM without
//! dropout they serve (ROCm 7.2.4): the forward (`RNNModularSingleStreamFWD`), backward data
//! (`RNNModularSingleStreamBWD`, `RNNModularMultiStreamBWD`) and backward weights (`RNNModularSingleStreamBWWeights`,
//! `RNNModularMultiStreamBWWeights`) of `rnn/Solutions/*.cpp` built of the steps of `rnn/Solutions/Base/*.cpp`, their
//! dynamic variants (`RNNDynamicModular*`: the sequences rounded up to a virtual length, x, y, dx and dy padded
//! through the workspace, the input GEMMs in power-of-two chunks, `rnn/algorithms/dynamic_algo_utils.hpp`), and
//! `RNNForwardMS` (`ocl/rnnocl.cpp:260-1178`), whose time chunks run on pool streams in the spiral or the old
//! master-slave order. Every step is MIOpen's call with its arguments: `CallGemm` on rocBLAS for the GEMMs of
//! `rnn/base_ops.hpp` (row-major, alpha 1, beta 1 to accumulate), `OpTensor`, `CopyTensor`, `SetTensor`, the LSTM
//! hidden-state kernels and ReducAddBias. The layouts are `rnn/tmp_buffer_utils.hpp`'s: per layer `6 H` elements per
//! row (gates I, F, O, G, then the cell and the hidden state) over the rows of all steps, the reserve's activated
//! cells after all layers (`H` per row), the weights and biases MIOpen's parameter layout.
//!
//! The multi-stream code waits on events as MIOpen's does, but where MIOpen's events leave a race or skip a write
//! (deliberate deviations): in `RNNForwardMS` the first layer's second chunk of input GEMMs (extra stream 2) waits
//! for the biases stream 1 adds, and the other layers' first chunks for the biases stream 2 adds (MIOpen has no
//! event between them); with one chunk of steps the spiral dispatch writes layer 0's hy and cy (MIOpen never does).
//! A status `CallGemm` returns (`miopenStatusNotImplemented` with no GEMM backend) fails the modular solvers' call
//! (MIOpen's ignore it and go on: a deliberate deviation); `RNNForwardMS` throws "GEMM execution failure" on it.

use super::RnnDesc;
use super::ms::{Controller, Event, ROOT};
use super::prim::{Dev, Kind, LstmBwd, LstmFwd};
use crate::entry::R;
use crate::rocblas::GemmError;
use crate::tensor::TensorDesc;
use zlocm_dnn_sys::miopenStatus_t::*;

/// A modular layout: `rnn/tmp_buffer_utils.hpp` for one direction (`GeneralLstmRedBuffer`, `GeneralLstmTempBuffer`,
/// `WeightsBufferDescriptor`, `BatchController`, `HiddenBuffersDescriptor`, `IOBufferDescriptor`).
pub struct Lay {
    /// The hidden size.
    pub h: usize,
    /// The input vector.
    pub in_vec: usize,
    pub layers: usize,
    /// The batch of each step and their prefix sums (`BatchController`).
    pub batches: Vec<usize>,
    sums: Vec<usize>,
    /// The hidden-state descriptor's batch (`HiddenBuffersDescriptor::getMiniBatchSize`).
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

    pub fn seq(&self) -> usize {
        self.batches.len()
    }

    /// `getTotalBatchSum`.
    pub fn total(&self) -> usize {
        self.sums[self.seq()]
    }

    /// `getBatchSum(t)`.
    fn sum(&self, t: usize) -> usize {
        self.sums[t]
    }

    /// `getGateBlockOffset(layer, row)`.
    fn gate(&self, l: usize, b: usize) -> usize {
        l * 6 * self.h * self.total() + b * 6 * self.h
    }

    /// `getGasOffset(layer, row, gate)`: I 0, F 1, O 2, G 3, the cell 4, the hidden state 5.
    fn gas(&self, l: usize, b: usize, k: usize) -> usize {
        self.gate(l, b) + k * self.h
    }

    /// `getHiddenStateOffset`.
    fn ht(&self, l: usize, b: usize) -> usize {
        self.gas(l, b, 5)
    }

    /// `getActiveCellOffset`.
    fn act(&self, l: usize, b: usize) -> usize {
        6 * self.h * self.total() * self.layers + (l * self.total() + b) * self.h
    }

    /// The workspace's elements (`GeneralLstmTempBuffer::getBufferSize`).
    pub fn ws_elems(&self) -> usize {
        6 * self.h * self.total() * self.layers
    }

    /// The reserve's elements (`GeneralLstmRedBuffer::getBufferSize`).
    pub fn rs_elems(&self) -> usize {
        7 * self.h * self.total() * self.layers
    }

    /// `hiddenHxCxInfo.getOffset(layer, row)`.
    fn hx(&self, l: usize, b: usize) -> usize {
        (l * self.hy_n + b) * self.h
    }

    /// The input width of layer `l`'s input matrices.
    fn xvec(&self, l: usize) -> usize {
        if l == 0 { self.in_vec } else { self.h }
    }

    /// `getMatrixXinOff(layer)`.
    fn wx(&self, l: usize) -> usize {
        if l == 0 { 0 } else { 4 * self.h * (self.in_vec + self.h) + (l - 1) * 8 * self.h * self.h }
    }

    /// `getMatrixHidOff(layer)`.
    fn wh(&self, l: usize) -> usize {
        self.wx(l) + 4 * self.h * self.xvec(l)
    }

    /// `getBiasXinOff(layer)`.
    fn bx(&self, l: usize) -> usize {
        4 * self.h * (self.in_vec + self.h) + (self.layers - 1) * 8 * self.h * self.h + l * 8 * self.h
    }

    /// `getBiasHidOff(layer)`.
    fn bh(&self, l: usize) -> usize {
        self.bx(l) + 4 * self.h
    }
}

/// The status `CallGemm` returns, failing the call (MIOpen's modular solvers ignore `RnnBaseFunctions`' results and
/// go on after a failed GEMM: a deliberate deviation).
fn gemm_status(r: Result<(), GemmError>) -> R {
    r.map_err(|e| e.status)
}

/// `RnnBaseFunctions::FWD_GEMM`: `c[m, 4H] (+)= a[m, k] W[4H, k]^T`, nothing for no rows.
#[allow(clippy::too_many_arguments)]
fn fwd_gemm(
    d: &Dev,
    m: usize,
    k: usize,
    (a, ao, lda): (u64, usize, usize),
    (w, wo): (u64, usize),
    (c, co): (u64, usize),
    h: usize,
    beta: f32,
) -> R {
    if m == 0 {
        return Ok(());
    }
    gemm_status(d.gemm_call((false, true), (m, 4 * h, k), (lda, k, 6 * h), beta, (a, ao), (w, wo), (c, co)))
}

/// `RnnBaseFunctions::BWD_GEMM_Hidden_Prop`: `c[m, n] (+)= g[m, 4H] W[4H, n]` (`ldc` c's row stride), nothing for no
/// rows.
#[allow(clippy::too_many_arguments)]
fn bwd_gemm(
    d: &Dev,
    m: usize,
    n: usize,
    (g, go): (u64, usize),
    (w, wo): (u64, usize),
    (c, co, ldc): (u64, usize, usize),
    h: usize,
    beta: f32,
) -> R {
    if m == 0 {
        return Ok(());
    }
    gemm_status(d.gemm_call((false, false), (m, n, 4 * h), (6 * h, n, ldc), beta, (g, go), (w, wo), (c, co)))
}

/// `RnnBaseFunctions::BWWei_GEMM`: `dw[4H, n] += g[k, 4H]^T a[k, n]` (`lda` a's row stride), nothing for no rows.
#[allow(clippy::too_many_arguments)]
fn wei_gemm(
    d: &Dev,
    k: usize,
    n: usize,
    (g, go): (u64, usize),
    (a, ao, lda): (u64, usize, usize),
    (dw, dwo): (u64, usize),
    h: usize,
) -> R {
    if k == 0 {
        return Ok(());
    }
    gemm_status(d.gemm_call((true, false), (4 * h, n, k), (6 * h, lda, n), 1.0, (g, go), (a, ao), (dw, dwo)))
}

/// `getLowerBoundPow2`: the least power of two not below `v` (0 for 0).
fn lower_bound_pow2(v: usize) -> usize {
    if v == 0 { 0 } else { v.next_power_of_two() }
}

/// The rows of the step chunks `MaskedPow2Range(steps)` walks (the powers of two of `steps`, smallest first), as
/// (first row, rows).
fn pow2_chunks(lay: &Lay) -> Vec<(usize, usize)> {
    let steps = lay.seq();
    let mut out = vec![];
    let mut t = 0;
    for bit in 0..usize::BITS {
        let step = 1usize << bit;
        if steps & step == 0 {
            continue;
        }
        let off = lay.sum(t);
        let end = if t + step == steps { lay.total() } else { lay.sum(t + step) };
        out.push((off, end - off));
        t += step;
    }
    out
}

/// The rows of `RNNModuleAlgoDynamic::PropHiddenY`'s chunks: the powers of two of the steps, largest first.
fn pow2_chunks_desc(lay: &Lay) -> Vec<(usize, usize)> {
    let steps = lay.seq();
    let mut out = vec![];
    let (mut t, mut step) = (0, lower_bound_pow2(steps));
    while t < steps {
        if (steps - t) & step != 0 {
            let off = lay.sum(t);
            let end = if t + step == steps { lay.total() } else { lay.sum(t + step) };
            out.push((off, end - off));
            t += step;
        }
        step >>= 1;
    }
    out
}

/// `RNNTensorBaseLayoutConverter::ConvertInputTensorGPUData` between the sequence-major packed tensor of the real
/// batches `in_n` at `pk` and its sequence-major padded copy at `pad` (`in_n[0]` rows a step), one copy per step.
fn convert(d: &Dev, in_n: &[usize], vec: usize, pk: u64, pad: u64, to_padded: bool) -> R {
    let mut row = 0;
    for (t, &n) in in_n.iter().enumerate() {
        let (p, q) = (d.mat(pk, row * vec, vec), d.mat(pad, t * in_n[0] * vec, vec));
        if to_padded { d.copy(n, vec, p, q) } else { d.copy(n, vec, q, p) }?;
        row += n;
    }
    Ok(())
}

/// The virtual sequence length of the dynamic solvers (`roundedDynamicLengths`).
pub fn rounded_len(seq: usize) -> usize {
    let lb = lower_bound_pow2(seq);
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

/// The buffers of a forward.
pub struct FwdArgs {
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

/// The real batches of a dynamic solver's call (`realBatchController`); the layout is then the virtual one.
type Real<'a> = Option<&'a [usize]>;

/// `RNNModularSingleStreamFWD::ComputeFWD` (training), or with `real` `RNNDynamicModularSingleStreamFWD`'s.
pub fn forward(d: &mut Dev, lay: &Lay, a: &FwdArgs, real: Real) -> R {
    if lay.layers == 0 || lay.seq() == 0 {
        return Ok(());
    }
    let (h, l_n) = (lay.h, lay.layers);
    let rs = a.rs;
    // The x and y the steps read and write: the real ones, or the dynamic solver's padded copies in the workspace
    // past its main part (`createRuntimeArgsExt`).
    let (x, y) = match real {
        Some(rn) => {
            let tx = d.at(a.ws, lay.ws_elems());
            (tx, d.at(tx, rn[0] * rn.len() * lay.in_vec))
        }
        None => (a.x, a.y),
    };
    // PrepareWriteBuffers.
    d.zero(rs, 0, lay.rs_elems())?;
    for p in [a.hy, a.cy] {
        if p != 0 {
            d.zero(p, 0, l_n * lay.hy_n * h)?;
        }
    }
    if let Some(rn) = real {
        d.zero(x, 0, lay.total() * lay.in_vec)?;
        convert(d, rn, lay.in_vec, a.x, x, true)?;
    }
    // PropX.
    let xin = |d: &Dev, (off, rows): (usize, usize)| {
        fwd_gemm(
            d,
            rows,
            lay.in_vec,
            (x, off * lay.in_vec, lay.in_vec),
            (a.w, lay.wx(0)),
            (rs, lay.gate(0, off)),
            h,
            1.0,
        )
    };
    if real.is_some() {
        for c in pow2_chunks(lay) {
            xin(d, c)?;
        }
    } else {
        xin(d, (0, lay.total()))?;
    }
    // AddBias.
    if lay.bias {
        for l in 0..l_n {
            let g = d.mat(rs, lay.gate(l, 0), 6 * h);
            for b in [lay.bh(l), lay.bx(l)] {
                d.op(Kind::Add, lay.total(), 4 * h, [1.0, 1.0, 0.0], g, d.mat(a.w, b, 4 * h), 1, g)?;
            }
        }
    }
    let seq = real.map_or(lay.seq(), <[usize]>::len);
    for l in 0..l_n {
        if l != 0 {
            let hidden_y = |d: &Dev, (off, rows): (usize, usize)| {
                fwd_gemm(d, rows, h, (rs, lay.ht(l - 1, off), 6 * h), (a.w, lay.wx(l)), (rs, lay.gate(l, off)), h, 1.0)
            };
            if real.is_some() {
                for c in pow2_chunks_desc(lay) {
                    hidden_y(d, c)?;
                }
            } else {
                hidden_y(d, (0, lay.total()))?;
            }
        }
        for t in 0..seq {
            if t == 0 {
                // PropHxCx.
                if a.hx != 0 {
                    let rows = lay.batches[0];
                    fwd_gemm(d, rows, h, (a.hx, lay.hx(l, 0), h), (a.w, lay.wh(l)), (rs, lay.gate(l, 0)), h, 1.0)?;
                }
            } else {
                // PropHiddenHt.
                let rows = lay.batches[t];
                let (prev, cur) = (lay.ht(l, lay.sum(t - 1)), lay.gate(l, lay.sum(t)));
                fwd_gemm(d, rows, h, (rs, prev, 6 * h), (a.w, lay.wh(l)), (rs, cur), h, 1.0)?;
            }
            // UpdateHStatePerTimeSeq.
            let (off, prev) = (lay.sum(t), lay.sum(if t == 0 { t } else { t - 1 }));
            let n = lay.batches[t] as i32;
            d.lstm_fwd(LstmFwd {
                cx: a.cx,
                rs: d.at(rs, 0),
                hy_h: h as i64,
                hy_stride: 6 * h as i64,
                cx_offset: lay.hx(l, 0) as i64,
                i_offset: lay.gas(l, off, 0) as i64,
                f_offset: lay.gas(l, off, 1) as i64,
                o_offset: lay.gas(l, off, 2) as i64,
                c_offset: lay.gas(l, off, 3) as i64,
                cell_offset: lay.gas(l, off, 4) as i64,
                cell_offset_pre: lay.gas(l, prev, 4) as i64,
                activ_cell_offset: lay.act(l, off) as i64,
                hidden_offset: lay.gas(l, off, 5) as i64,
                use_cx: i32::from(a.cx != 0),
                is_seq_begin: i32::from(t == 0),
                direction: 0,
                cur_batch: n,
                use_batch: n,
                inference: 0,
            })?;
            // PropHyCy, the gaps by the real batches.
            if a.hy != 0 || a.cy != 0 {
                let bs = real.unwrap_or(&lay.batches);
                let gap = if t == seq - 1 { bs[t] } else { bs[t] - bs[t + 1] };
                let gap_off = if t == seq - 1 { 0 } else { bs[t] - gap };
                if gap > 0 {
                    let row = lay.sum(t) + gap_off;
                    for (p, k) in [(a.hy, 5), (a.cy, 4)] {
                        if p != 0 {
                            d.copy(gap, h, d.mat(rs, lay.gas(l, row, k), 6 * h), d.mat(p, lay.hx(l, gap_off), h))?;
                        }
                    }
                }
            }
        }
    }
    // PropY.
    d.copy(lay.total(), h, d.mat(rs, lay.ht(l_n - 1, 0), 6 * h), d.mat(y, 0, h))?;
    if let Some(rn) = real {
        convert(d, rn, h, a.y, y, false)?;
    }
    Ok(())
}

/// The buffers of a backward data.
pub struct BwdArgs {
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

/// `RNNBackwardDataModularAlgo`'s steps on a layout, the real batches for the dynamic solver.
struct Bwd<'a> {
    lay: &'a Lay,
    a: &'a BwdArgs,
    real: Real<'a>,
    /// The dx the steps write: the real one or the dynamic solver's padded copy.
    dx: u64,
}

impl Bwd<'_> {
    /// The batches the per-step operations read: the real ones.
    fn rb(&self) -> &[usize] {
        self.real.unwrap_or(&self.lay.batches)
    }

    /// The steps the time loops walk.
    fn seq(&self) -> usize {
        self.rb().len()
    }

    /// `PropDhy` (forward direction): dhy's rows that end at step `t` added to the hidden state's gradient.
    fn prop_dhy(&self, d: &Dev, l: usize, t: usize) -> R {
        let (lay, a) = (self.lay, self.a);
        if a.dhy == 0 {
            return Ok(());
        }
        let rb = self.rb();
        let first = t == self.seq() - 1;
        let prev = if first { 0 } else { rb[t + 1] };
        let rows = rb[t] - prev;
        if rows == 0 {
            return Ok(());
        }
        let ws = d.mat(a.ws, lay.ht(l, lay.sum(t) + prev), 6 * lay.h);
        d.op(Kind::Add, rows, lay.h, [1.0, 1.0, 0.0], d.mat(a.dhy, lay.hx(l, prev), lay.h), ws, rows, ws)
    }

    /// `UpdateHStatePerTimeSeq` (`LSTMBackwardHiddenStateUpdate`) at step `t`.
    fn update(&self, d: &Dev, l: usize, t: usize) -> R {
        let (lay, a, h) = (self.lay, self.a, self.lay.h);
        let rb = self.rb();
        let (first, last) = (t == self.seq() - 1, t == 0);
        let cur_b = rb[t];
        let dcy_use = if first { cur_b } else { rb[t + 1] };
        let cur = lay.sum(t);
        let prev = if first { cur } else { lay.sum(t + 1) };
        let next = if last { cur } else { lay.sum(t - 1) };
        d.lstm_bwd(LstmBwd {
            cx: a.cx,
            dcy: a.dcy,
            rs: d.at(a.rs, 0),
            ws: d.at(a.ws, 0),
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
            cur_batch: cur_b as i32,
            use_batch: dcy_use as i32,
            use_batch2: cur_b as i32,
        })
    }

    /// `PropHiddenDht` at step `t` (above 0): the gates' gradient into the previous step's hidden state.
    fn hidden_dht(&self, d: &Dev, l: usize, t: usize) -> R {
        let (lay, a, h) = (self.lay, self.a, self.lay.h);
        let rows = lay.batches[t];
        let c = (a.ws, lay.ht(l, lay.sum(t - 1)), 6 * h);
        bwd_gemm(d, rows, h, (a.ws, lay.gate(l, lay.sum(t))), (a.w, lay.wh(l)), c, h, 1.0)
    }

    /// `PropDhxDcx` at step 0.
    fn dhx_dcx(&self, d: &Dev, l: usize) -> R {
        let (lay, a, h) = (self.lay, self.a, self.lay.h);
        if a.dhx == 0 && a.dcx == 0 {
            return Ok(());
        }
        let rows = lay.batches[0];
        if rows == 0 {
            return Ok(());
        }
        let hx = lay.hx(l, 0);
        if a.dhx != 0 {
            bwd_gemm(d, rows, h, (a.ws, lay.gate(l, 0)), (a.w, lay.wh(l)), (a.dhx, hx, h), h, 1.0)?;
        }
        if a.dcx != 0 {
            let dcx = d.mat(a.dcx, hx, h);
            let (st, f) = (d.mat(a.ws, lay.gas(l, 0, 4), 6 * h), d.mat(a.rs, lay.gas(l, 0, 1), 6 * h));
            d.op(Kind::Mul, rows, h, [1.0, 1.0, 1.0], st, f, rows, dcx)?;
        }
        Ok(())
    }

    /// `PropHiddenDy` of rows `off..off + rows`: layer `l`'s gates' gradient into layer `l - 1`'s hidden state.
    fn hidden_dy(&self, d: &Dev, l: usize, (off, rows): (usize, usize)) -> R {
        let (lay, a, h) = (self.lay, self.a, self.lay.h);
        let c = (a.ws, lay.ht(l - 1, off), 6 * h);
        bwd_gemm(d, rows, h, (a.ws, lay.gate(l, off)), (a.w, lay.wx(l)), c, h, 1.0)
    }

    /// `PropDx` of rows `off..off + rows`.
    fn prop_dx(&self, d: &Dev, (off, rows): (usize, usize)) -> R {
        let (lay, a, h) = (self.lay, self.a, self.lay.h);
        let c = (self.dx, off * lay.in_vec, lay.in_vec);
        bwd_gemm(d, rows, lay.in_vec, (a.ws, lay.gate(0, off)), (a.w, lay.wx(0)), c, h, 0.0)
    }

    /// The rows of the steps `lo..=hi` (`PropHiddenDy` and `PropDx` of a step range).
    fn rows(&self, lo: usize, hi: usize) -> (usize, usize) {
        let lay = self.lay;
        (lay.sum(lo), lay.sum(hi) - lay.sum(lo) + lay.batches[hi])
    }

    /// The whole-sequence `PropHiddenDy` or `PropDx` of layer `l`: one GEMM, power-of-two chunks for the dynamic
    /// solver.
    fn down(&self, d: &Dev, l: usize) -> R {
        let chunks = if self.real.is_some() { pow2_chunks(self.lay) } else { vec![(0, self.lay.total())] };
        for c in chunks {
            if l != 0 { self.hidden_dy(d, l, c) } else { self.prop_dx(d, c) }?;
        }
        Ok(())
    }

    /// `PrepareWriteBuffers` and `PropDy` (the dynamic solver's padded dy zeroed and filled first).
    fn prologue(&self, d: &Dev) -> R {
        let (lay, a, h) = (self.lay, self.a, self.lay.h);
        d.zero(a.ws, 0, lay.ws_elems())?;
        for p in [a.dhx, a.dcx] {
            if p != 0 {
                d.zero(p, 0, lay.layers * lay.hy_n * h)?;
            }
        }
        let dy = match self.real {
            Some(rn) => {
                let tdy = d.at(self.dx, rn[0] * rn.len() * lay.in_vec);
                d.zero(tdy, 0, lay.total() * h)?;
                convert(d, rn, h, a.dy, tdy, true)?;
                tdy
            }
            None => a.dy,
        };
        d.copy(lay.total(), h, d.mat(dy, 0, h), d.mat(a.ws, lay.ht(lay.layers - 1, 0), 6 * h))
    }

    /// `RNNModularMultiStreamBWD::ChunkDispatch` of the `cs` steps that end `time_off` steps before the last, of
    /// the layer `layer_off` below the top.
    fn chunk(&self, d: &Dev, cs: usize, time_off: usize, layer_off: usize) -> R {
        let seq = self.seq();
        let l = self.lay.layers - layer_off - 1;
        let mut t = seq - time_off;
        for _ in 0..cs {
            if t == 0 {
                break;
            }
            t -= 1;
            if t != seq - 1 {
                self.hidden_dht(d, l, t + 1)?;
            }
            self.prop_dhy(d, l, t)?;
            self.update(d, l, t)?;
            if t == 0 {
                self.dhx_dcx(d, l)?;
            }
        }
        let t = seq - time_off;
        if t != 0 {
            let first = t - 1;
            let last = if cs > first { 0 } else { first - (cs - 1) };
            let c = self.rows(last, first);
            if l != 0 { self.hidden_dy(d, l, c) } else { self.prop_dx(d, c) }?;
        }
        Ok(())
    }
}

/// `RNNBwdMSIsFast`: `MIOPEN_RNNBWDMS_EXP` (or for the weights `MIOPEN_RNNBWMS_EXP`) set true, or 32 steps or
/// more and the variable not set false, except float x of lengths (224, 32, 224) with h of (8, 224, 1000).
pub fn ms_fast(var: &'static str, float: bool, x: [usize; 3], hl: [usize; 3]) -> bool {
    if crate::env::enabled(var) {
        return true;
    }
    if float && x == [224, 32, 224] && hl == [8, 224, 1000] {
        return false;
    }
    x[1] >= 32 && !crate::env::disabled(var)
}

/// `ModularBackward`: the dynamic solver for `real`, else the multi-stream one when `multi_stream`
/// (`RNNBwdMSIsFast`), else the single-stream one.
pub fn backward_data(d: &mut Dev, lay: &Lay, a: &BwdArgs, real: Real, multi_stream: bool) -> R {
    let dx = match real {
        Some(_) => d.at(a.ws, lay.ws_elems()),
        None => a.dx,
    };
    let b = Bwd { lay, a, real, dx };
    if lay.layers == 0 || lay.seq() == 0 || b.seq() == 0 {
        return Ok(());
    }
    if multi_stream && real.is_none() {
        return Controller::run(d, Controller::default_extra(), |d, c| {
            b.prologue(d)?;
            c.all_wait_root()?;
            let seq = lay.seq();
            let cs = seq.div_ceil(16);
            let chunks = seq.div_ceil(cs);
            spiral(d, c, lay.layers, seq, cs, chunks, |d, cs, t, l| b.chunk(d, cs, t, l))?;
            c.root_wait_all()
        });
    }
    b.prologue(d)?;
    let seq = b.seq();
    for l in (0..lay.layers).rev() {
        for t in (0..seq).rev() {
            b.prop_dhy(d, l, t)?;
            b.update(d, l, t)?;
            if t != 0 { b.hidden_dht(d, l, t) } else { b.dhx_dcx(d, l) }?;
        }
        b.down(d, l)?;
    }
    if let Some(rn) = real {
        convert(d, rn, lay.in_vec, a.dx, dx, false)?;
    }
    Ok(())
}

/// `SpiralDispatch::Start` of `rnn/Solutions/bwd_multi_stream.cpp`: rounds over the layers (from the top), each
/// dispatching its next chunk of `cs` steps when the layer above is far enough, on the pool streams in turn, after
/// waiting for its previous chunk and the layer above's same chunk.
#[allow(clippy::too_many_arguments)]
fn spiral(
    d: &mut Dev,
    c: &Controller,
    layers: usize,
    seq: usize,
    cs: usize,
    chunks: usize,
    mut f: impl FnMut(&Dev, usize, usize, usize) -> R,
) -> R {
    let events: Vec<Vec<Event>> =
        (0..layers).map(|_| (0..chunks).map(|_| Event::new()).collect::<R<_>>()).collect::<R<_>>()?;
    let (first, round) = if c.size() > 1 { (1, c.size() - 1) } else { (0, 1) };
    let mut state = vec![0usize; layers];
    let mut new_state = vec![0usize; layers];
    loop {
        state.copy_from_slice(&new_state);
        let mut nothing = true;
        let mut it = 0;
        for l in 0..layers {
            let stream = first + it;
            let chunk = new_state[l] / cs;
            let t = chunk * cs;
            let ready = seq > t && (l == 0 || state[l - 1] >= (t + cs).min(seq));
            if !ready {
                continue;
            }
            if chunk > 0 {
                c.wait(&events[l][chunk - 1], stream)?;
            }
            if l > 0 {
                c.wait(&events[l - 1][chunk], stream)?;
            }
            c.change(d.h, stream);
            f(d, cs, t, l)?;
            new_state[l] += cs;
            c.record(&events[l][chunk], stream)?;
            c.change(d.h, ROOT);
            it = (it + 1) % round;
            nothing = false;
        }
        if nothing {
            return Ok(());
        }
    }
}

/// The buffers of a backward weights.
pub struct WeiArgs {
    pub x: u64,
    pub hx: u64,
    pub dw: u64,
    /// `GetParamsSize` in elements.
    pub dw_elems: usize,
    pub ws: u64,
    pub ws_size: usize,
    pub rs: u64,
}

/// `RNNBackwardWeightsModularAlgo`'s steps.
struct Wei<'a> {
    lay: &'a Lay,
    a: &'a WeiArgs,
    real: Real<'a>,
    /// The x the input GEMMs read (the dynamic solver's padded copy) and the free workspace past it.
    x: u64,
    free: (u64, usize),
}

impl Wei<'_> {
    fn x_input(&self, d: &Dev, l: usize) -> R {
        let (lay, a, h) = (self.lay, self.a, self.lay.h);
        let chunks = if self.real.is_some() { pow2_chunks(lay) } else { vec![(0, lay.total())] };
        for (off, rows) in chunks {
            if l == 0 {
                // PhisXInputWeights.
                let x = (self.x, off * lay.in_vec, lay.in_vec);
                wei_gemm(d, rows, lay.in_vec, (a.ws, lay.gate(0, off)), x, (a.dw, lay.wx(0)), h)?;
            } else {
                // HiddenXInputWeights.
                let hp = (a.rs, lay.ht(l - 1, off), 6 * h);
                wei_gemm(d, rows, h, (a.ws, lay.gate(l, off)), hp, (a.dw, lay.wx(l)), h)?;
            }
        }
        Ok(())
    }

    /// `BiasUpdate`: ReducAddBias of `rnn/Solutions/Base/bw_weights_modular.cpp` on the 2D gates' gradient into
    /// the input bias, copied to the hidden bias.
    fn bias(&self, d: &mut Dev, r: &RnnDesc, l: usize) -> R {
        let (lay, a, h) = (self.lay, self.a, self.lay.h);
        if !lay.bias {
            return Ok(());
        }
        let rows = lay.total();
        let (g, dwb) = (lay.gate(l, 0), lay.bx(l));
        if rows == 1 {
            d.copy(1, 4 * h, d.mat(a.ws, g, 6 * h), d.mat(a.dw, dwb, 8 * h))?;
        } else {
            match super::bwd::reduction_algo() {
                1 => {
                    use zlocm_dnn_sys::miopenNanPropagation_t::MIOPEN_PROPAGATE_NAN;
                    let desc = |lens: Vec<usize>, strides: Vec<usize>| TensorDesc {
                        dtype: r.dtype,
                        lens,
                        strides,
                        layout: None,
                        vector: 1,
                        cast: None,
                    };
                    let ws_desc = desc(vec![rows, 4 * h], vec![6 * h, 1]);
                    let dw_desc = desc(vec![1, 4 * h], vec![8 * h, 1]);
                    let red = crate::reduce::Reduce { nan: MIOPEN_PROPAGATE_NAN, ..Default::default() };
                    let (src, dst) = (d.at(a.ws, g), d.at(a.dw, dwb));
                    let (rw, rws) = self.free;
                    crate::reduce::reduce_tensor(d.h, &red, 0, 0, rw, rws, 1.0, &ws_desc, src, 1.0, &dw_desc, dst)?;
                }
                // MIOpen's 2D tensors fail OpTensor's squash (0, `miopenStatusUnknownError`) and its 2 and 3 reduce
                // nothing, leaving the bias gradients 0; zlocm reduces as the legacy code does for these settings.
                _ => super::bwd::reduce_add_bias(d, r, (a.ws, g, 6 * h), rows, (a.dw, dwb), 4 * h, self.free)?,
            }
        }
        d.copy(1, 4 * h, d.mat(a.dw, dwb, 8 * h), d.mat(a.dw, lay.bh(l), 8 * h))
    }

    /// `PhisHStateWeights` and `HiddenHStateWeights` of layer `l`.
    fn hidden(&self, d: &Dev, l: usize) -> R {
        let (lay, a, h) = (self.lay, self.a, self.lay.h);
        let seq = self.real.map_or(lay.seq(), <[usize]>::len);
        let rb = self.real.unwrap_or(&lay.batches);
        if a.hx != 0 {
            // Only step 0 reads hx forward.
            let k = rb[0];
            let shift = lay.batches[0] - k;
            let hx = (a.hx, lay.hx(l, shift), h);
            wei_gemm(d, k, h, (a.ws, lay.gate(l, shift)), hx, (a.dw, lay.wh(l)), h)?;
        }
        if seq < 2 {
            return Ok(());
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
        Ok(())
    }
}

/// `ModularBackwardWeights`: the dynamic solver for `real`, else the multi-stream one when `multi_stream`
/// (`RNNBwWeightMSIsFast`), else the single-stream one.
pub fn backward_weights(d: &mut Dev, r: &RnnDesc, lay: &Lay, a: &WeiArgs, real: Real, multi_stream: bool) -> R {
    if lay.layers == 0 || lay.seq() == 0 {
        return Ok(());
    }
    let main = lay.ws_elems() * d.ts();
    let free = (a.ws + main as u64, a.ws_size.wrapping_sub(main));
    let (x, free) = match real {
        Some(rn) => {
            let bytes = rn[0] * rn.len() * lay.in_vec * d.ts();
            (free.0, (free.0 + bytes as u64, free.1.wrapping_sub(bytes)))
        }
        None => (a.x, free),
    };
    let w = Wei { lay, a, real, x, free };
    d.zero(a.dw, 0, a.dw_elems)?;
    if multi_stream && real.is_none() {
        return Controller::run(d, Controller::default_extra(), |d, c| {
            c.all_wait_root()?;
            let size = c.size();
            let first = if size > 1 { 1 } else { 0 };
            let tmp_round = if size > 1 { size - first } else { 1 };
            let bias_stream = first + tmp_round - 1;
            let round = if bias_stream != first { tmp_round - 1 } else { tmp_round };
            c.change(d.h, bias_stream);
            for l in 0..lay.layers {
                w.bias(d, r, l)?;
            }
            for l in 0..lay.layers {
                c.change(d.h, first + l % round);
                w.x_input(d, l)?;
                w.hidden(d, l)?;
            }
            c.root_wait_all()
        });
    }
    if let Some(rn) = real {
        // realXProp.
        d.zero(x, 0, rn[0] * rn.len() * lay.in_vec)?;
        convert(d, rn, lay.in_vec, a.x, x, true)?;
    }
    for l in 0..lay.layers {
        w.x_input(d, l)?;
        w.bias(d, r, l)?;
        w.hidden(d, l)?;
    }
    Ok(())
}

/// `RNNForwardMSIsSupported` and `RNNForwardMSIsFast` (`ocl/rnnocl.cpp:50-72`): a default-algorithm multi-layer
/// unidirectional LSTM without skip input or dropout, of 32 steps or more unless `MIOPEN_RNNFWD_EXP` decides.
pub fn ms_forward_applies(r: &RnnDesc, dropout: bool, seq: usize) -> bool {
    use zlocm_dnn_sys::miopenRNNAlgo_t::miopenRNNdefault;
    use zlocm_dnn_sys::miopenRNNDirectionMode_t::miopenRNNunidirection;
    use zlocm_dnn_sys::miopenRNNInputMode_t::miopenRNNskip;
    use zlocm_dnn_sys::miopenRNNMode_t::miopenLSTM;
    let supported = r.mode == miopenLSTM
        && r.algo == miopenRNNdefault
        && !dropout
        && r.layers > 1
        && r.dir == miopenRNNunidirection
        && r.input_mode != miopenRNNskip;
    let fast = crate::env::enabled("MIOPEN_RNNFWD_EXP") || (seq >= 32 && !crate::env::disabled("MIOPEN_RNNFWD_EXP"));
    supported && fast
}

/// "GEMM execution failure" (`ocl/rnnocl.cpp:587`, `:703`) for any status `CallGemm` gives.
fn ms_gemm(r: Result<(), GemmError>, line: u32) -> R {
    r.map_err(|_| crate::errors::throw(miopenStatusUnknownError, "ocl/rnnocl.cpp", line, "GEMM execution failure"))
}

/// `RNNForwardMS` (`ocl/rnnocl.cpp:260-1178`) into `buf` of `buf_bytes` (the reserve in training, the workspace in
/// inference), the hidden-state batch `lay.hy_n`.
pub fn forward_ms(d: &mut Dev, lay: &Lay, a: &FwdArgs, buf: u64, buf_bytes: usize, training: bool) -> R {
    let stream_cnt = 4;
    Controller::run(d, Controller::default_extra(), |d, c| {
        c.change(d.h, ROOT);
        let seq = lay.seq();
        if seq == 0 {
            return Ok(());
        }
        let ms = Ms::new(lay, a, buf, training);
        let dispatch = crate::env::num("MIOPEN_RNNFWD_MS_DISPATCH").unwrap_or(1);
        // The highest stream index each dispatch uses; MIOpen indexes past its streams otherwise.
        let top = if dispatch == 1 { stream_cnt } else { 2 };
        if c.size() <= top {
            return Err(crate::errors::throw(
                miopenStatusInternalError,
                "ocl/rnnocl.cpp",
                1075,
                "RNNForwardMS: fewer streams than the dispatch uses (MIOPEN_RNN_MS_STREAM_CNT)",
            ));
        }
        let cs = seq.div_ceil(16);
        let chunks = seq.div_ceil(cs);
        let mut st = MsState {
            inx: vec![0; lay.layers],
            hx: vec![0; lay.layers],
            upd: vec![0; lay.layers],
            events: (0..lay.layers).map(|_| (0..chunks).map(|_| Event::new()).collect::<R<_>>()).collect::<R<_>>()?,
            cs,
        };
        d.h.zero(buf, buf_bytes)?;
        // Stage 0: layer 0's biases and first chunk on stream 1; the other layers' biases and layer 0's second
        // chunk of input GEMMs on stream 2, which stream 1 then waits for. MIOpen orders neither layer 0's biases
        // before that second chunk's GEMM accumulating onto them, nor the other layers' biases before their first
        // chunks on streams 3 and 4; zlocm adds the two waits (stream 2 on layer 0's biases, every stream of the
        // dispatch on stream 2's stage), so each GEMM accumulates onto the added biases.
        c.all_wait_root()?;
        c.change(d.h, 1);
        if lay.bias {
            ms.bias_add(d, 0)?;
        }
        let biased = Event::new()?;
        c.record(&biased, 1)?;
        ms.chunk(d, c, &mut st, 0, 1)?;
        c.change(d.h, 2);
        if lay.bias {
            for l in 1..lay.layers {
                ms.bias_add(d, l)?;
            }
        }
        c.wait(&biased, 2)?;
        ms.preload(d, &mut st, 0)?;
        {
            let e = Event::new()?;
            c.record(&e, 2)?;
            for stream in (1..=top).filter(|&s| s != 2) {
                c.wait(&e, stream)?;
            }
        }
        // A single chunk finishes layer 0 in stage 0, which the spiral never revisits; MIOpen leaves its hy and cy
        // unwritten there, zlocm writes them on stream 1.
        if dispatch == 1 && st.upd[0] >= seq {
            ms.hy_cy(d, c, 0, 1)?;
        }
        if dispatch == 1 {
            // Spiral, streams 1 to 4.
            let (first, round) = (1, stream_cnt);
            loop {
                let last = st.upd.clone();
                let mut nothing = true;
                let mut it = 0;
                for l in 0..lay.layers {
                    let stream = first + it;
                    let cur = last[l];
                    let ready = seq > cur && (l == 0 || last[l - 1] >= (cur + cs).min(seq));
                    if !ready {
                        continue;
                    }
                    let chunk = st.upd[l] / cs;
                    if chunk > 0 {
                        c.wait(&st.events[l][chunk - 1], stream)?;
                    }
                    if l > 0 {
                        c.wait(&st.events[l - 1][chunk], stream)?;
                    }
                    ms.chunk(d, c, &mut st, l, stream)?;
                    if st.upd[l] >= seq {
                        ms.hy_cy(d, c, l, stream)?;
                    }
                    it = (it + 1) % round;
                    nothing = false;
                }
                if nothing {
                    break;
                }
            }
        } else {
            // The old master-slave order on streams 1 and 2.
            let main = 1;
            let mut layer_stream = vec![2; lay.layers];
            layer_stream[0] = 1;
            for l in 0..lay.layers {
                c.change(d.h, main);
                if layer_stream[l] != main {
                    let chunk = st.upd[l] / cs;
                    if chunk > 0 {
                        c.wait(&st.events[l][chunk - 1], main)?;
                    }
                    layer_stream[l] = main;
                }
                let start = st.upd[l] / cs;
                let extra_max = start + if l + 1 < lay.layers - 1 { (chunks - start) / 2 } else { chunks };
                for chunk_id in start..chunks {
                    ms.dispatch_next(d, c, &mut st, l, layer_stream[l])?;
                    let mut e = l + 1;
                    while e < lay.layers {
                        let ec = st.upd[e] / cs;
                        if ec < extra_max && ec <= chunk_id {
                            break;
                        }
                        e += 1;
                    }
                    if e < lay.layers {
                        ms.dispatch_next(d, c, &mut st, e, layer_stream[e])?;
                    }
                }
                ms.hy_cy(d, c, l, main)?;
            }
        }
        c.change(d.h, ROOT);
        c.wait(&st.events[lay.layers - 1][chunks - 1], ROOT)?;
        let h = lay.h;
        d.copy(lay.total(), h, d.mat(buf, lay.ht(lay.layers - 1, 0), 6 * h), d.mat(a.y, 0, h))?;
        c.root_wait_all()
    })
}

/// `RNNForwardMS`'s per-layer progress: steps of input GEMMs, hidden GEMMs and updates issued, the chunks' end
/// events, the chunk length.
struct MsState {
    inx: Vec<usize>,
    hx: Vec<usize>,
    upd: Vec<usize>,
    events: Vec<Vec<Event>>,
    cs: usize,
}

/// `RNNForwardMS`'s lambdas.
struct Ms<'a> {
    lay: &'a Lay,
    a: &'a FwdArgs,
    buf: u64,
    training: bool,
}

impl<'a> Ms<'a> {
    fn new(lay: &'a Lay, a: &'a FwdArgs, buf: u64, training: bool) -> Self {
        Self { lay, a, buf, training }
    }

    /// `call_bias_add` (beta 0): the input bias, then the hidden bias, onto all of layer `l`'s rows.
    fn bias_add(&self, d: &Dev, l: usize) -> R {
        let (lay, h) = (self.lay, self.lay.h);
        let g = d.mat(self.buf, lay.gate(l, 0), 6 * h);
        for b in [lay.bx(l), lay.bh(l)] {
            d.op(Kind::Add, lay.total(), 4 * h, [1.0, 1.0, 0.0], g, d.mat(self.a.w, b, 4 * h), 1, g)?;
        }
        Ok(())
    }

    /// `call_inx_next_chunk_preload`: the input GEMM of layer `l`'s next chunk of steps.
    fn preload(&self, d: &Dev, st: &mut MsState, l: usize) -> R {
        let (lay, h) = (self.lay, self.lay.h);
        let start = st.inx[l];
        let cnt = st.cs.min(lay.seq().saturating_sub(start));
        let b0 = lay.sum(start);
        let m = lay.sum(start + cnt) - b0;
        let k = lay.xvec(l);
        let (a, ao, lda) =
            if l > 0 { (self.buf, lay.ht(l - 1, b0), 6 * h) } else { (self.a.x, b0 * lay.in_vec, lay.in_vec) };
        let g = (self.buf, lay.gate(l, b0));
        ms_gemm(
            d.gemm_call((false, true), (m, 4 * h, k), (lda, k, 6 * h), 1.0, (a, ao), (self.a.w, lay.wx(l)), g),
            587,
        )?;
        st.inx[l] += cnt;
        Ok(())
    }

    /// `call_hx_gemm` and `call_hidden_state_update` of layer `l`'s next step.
    fn step(&self, d: &Dev, st: &mut MsState, l: usize) -> R {
        let (lay, h, seq) = (self.lay, self.lay.h, self.lay.seq());
        let t = st.hx[l];
        if t < seq {
            let (a, ao, lda) =
                if t == 0 { (self.a.hx, lay.hx(l, 0), h) } else { (self.buf, lay.ht(l, lay.sum(t - 1)), 6 * h) };
            if t != 0 || self.a.hx != 0 {
                let g = (self.buf, lay.gate(l, lay.sum(t)));
                let r = d.gemm_call(
                    (false, true),
                    (lay.batches[t], 4 * h, h),
                    (lda, h, 6 * h),
                    1.0,
                    (a, ao),
                    (self.a.w, lay.wh(l)),
                    g,
                );
                ms_gemm(r, 703)?;
            }
            st.hx[l] += 1;
        }
        let t = st.upd[l];
        if t < seq {
            let off = lay.sum(t);
            let n = lay.batches[t] as i32;
            d.lstm_fwd(LstmFwd {
                cx: self.a.cx,
                rs: d.at(self.buf, 0),
                hy_h: h as i64,
                hy_stride: 6 * h as i64,
                cx_offset: lay.hx(l, 0) as i64,
                i_offset: lay.gas(l, off, 0) as i64,
                f_offset: lay.gas(l, off, 1) as i64,
                o_offset: lay.gas(l, off, 2) as i64,
                c_offset: lay.gas(l, off, 3) as i64,
                cell_offset: lay.gas(l, off, 4) as i64,
                cell_offset_pre: if t == 0 { 0 } else { lay.gas(l, lay.sum(t - 1), 4) as i64 },
                activ_cell_offset: lay.act(l, off) as i64,
                hidden_offset: lay.gas(l, off, 5) as i64,
                use_cx: i32::from(self.a.cx != 0),
                is_seq_begin: i32::from(t == 0),
                direction: 0,
                cur_batch: n,
                use_batch: n,
                inference: i32::from(!self.training),
            })?;
            st.upd[l] += 1;
        }
        Ok(())
    }

    /// `call_next_chunk_compute` on `stream`: the chunk's input GEMM (layer 0's second chunk was preloaded), its
    /// steps, its end event.
    fn chunk(&self, d: &mut Dev, c: &Controller, st: &mut MsState, l: usize, stream: usize) -> R {
        c.change(d.h, stream);
        let chunk = st.upd[l] / st.cs;
        let chunk_time = st.cs.min(self.lay.seq() - chunk * st.cs);
        if !(l == 0 && chunk == 1) {
            self.preload(d, st, l)?;
        }
        for _ in 0..chunk_time {
            self.step(d, st, l)?;
        }
        c.record(&st.events[l][chunk], stream)
    }

    /// The old master-slave order's `dispatch_next_chunk`: after the layer below's same chunk.
    fn dispatch_next(&self, d: &mut Dev, c: &Controller, st: &mut MsState, l: usize, stream: usize) -> R {
        let chunk = st.upd[l] / st.cs;
        if l > 0 {
            c.wait(&st.events[l - 1][chunk], stream)?;
        }
        self.chunk(d, c, st, l, stream)
    }

    /// `call_hy_cy_update` on `stream`: the rows past the first step's batch zeroed, each sequence's last hidden
    /// state and cell copied.
    fn hy_cy(&self, d: &mut Dev, c: &Controller, l: usize, stream: usize) -> R {
        let (lay, a, h) = (self.lay, self.a, self.lay.h);
        if a.hy == 0 && a.cy == 0 {
            return Ok(());
        }
        c.change(d.h, stream);
        let base = lay.hx(l, 0);
        let (n0, maxb) = (lay.batches[0], lay.hy_n);
        if n0 < maxb {
            for p in [a.hy, a.cy] {
                if p != 0 {
                    d.zero(p, base + n0 * h, (maxb - n0) * h)?;
                }
            }
        }
        let seq = lay.seq();
        for t in (0..seq).rev() {
            let copy = if t == seq - 1 { lay.batches[t] } else { lay.batches[t] - lay.batches[t + 1] };
            if copy > 0 {
                let rel = lay.batches[t] - copy;
                let abs = lay.sum(t) + rel;
                for (p, k) in [(a.hy, 5), (a.cy, 4)] {
                    if p != 0 {
                        d.copy(copy, h, d.mat(self.buf, lay.gas(l, abs, k), 6 * h), d.mat(p, base + rel * h, h))?;
                    }
                }
            }
        }
        Ok(())
    }
}
