//! Multi-head attention: MIOpen's MHA descriptor (`miopenCreate/Set/GetMhaDescriptor`) and the execution of its
//! find-2.0 problems (forward and backward), as MIOpen's naive solvers `MhaForward` and `MhaBackward` compute them,
//! on zlocm's kernels (`kernels/mha.cu`).
//!
//! The tensors are [N, H, S, D] (K, Q, V, O, and dO, dQ, dK, dV backward), M and ZInv [N, H, S, 1] float, the
//! optional bias [N, H, S, S] float, the scales, descales, amaxes and dropout probability 1-element float tensors,
//! the dropout seed and offset 1-element 64-bit integers. Forward:
//!
//! - `QxK = scale * Q K^T` per (n, h);
//! - per row, `v = QxK * descaleQ * descaleK - bias`, `M = max v`, `ZInv = 1 / sum exp(v - M)`,
//!   `P = exp(v - M) * ZInv`, `AmaxS = max P`, `S = dropped ? 0 : P * scaleS / (1 - p)` (as the element type);
//! - `O = S V * descaleS * descaleV * scaleO` (as the element type), `AmaxO = max |S V * descaleS * descaleV|`.
//!
//! Backward recomputes P from QxK, M and ZInv with the forward's dropout, then
//! `dS = (dO V^T * descaleDO * descaleV * (1 - p) - rowsum(dO * O) * descaleDO * descaleO * (1 - p)) * scale * P`,
//! `dQ = dS K`, `dK = dS^T Q`, `dV = (P * scaleS)^T dO`, each descaled, scaled and its amax taken as MIOpen does.
//! Element types: float, or fp8 FNUZ (E4M3) with dO float or bf8 FNUZ (E5M2), as MIOpen's solvers take them.
//!
//! Dropout reproduces MIOpen's random numbers (rocRAND's XORWOW as MIOpen seeds it, with MIOpen's thread layout for
//! the row length), so the same seed and offset drop the same scores. The bias is subtracted, as MIOpen's kernels do
//! (its CPU reference adds it). A causal mask (`miopenTensorMhaMask` pointing at `miopenMhaMaskCausal`) excludes the
//! scores past each query's own position, forward and backward; MIOpen's naive solvers ignore the mask.

use crate::entry::{R, Status, call, check as ensure, deref, status};
use crate::handle::{Handle, handle};
use crate::kernels::launch;
use crate::object::{self, Kind};
use crate::tensor::{TensorDesc, tensor, type_size};
use std::collections::HashMap;
use std::ffi::c_void;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_dnn_sys::miopenTensorArgumentId_t::*;
use zlocm_dnn_sys::*;
use zlocm_kernels::{Kernels, Shape, args};

static MHA: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/mha.fatbin")));

/// A MIOpen MHA descriptor: the scale of `Q K^T`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MhaDesc {
    pub scale: f32,
}

impl Default for MhaDesc {
    /// Scale 1 (MIOpen leaves it unset until `miopenSetMhaDescriptor`).
    fn default() -> Self {
        Self { scale: 1.0 }
    }
}

impl Kind for MhaDesc {
    const TAG: u64 = 0x7a6c_6f63_6d68_6130;
}

/// The descriptor `d`.
pub fn mha<'a>(d: miopenMhaDescriptor_t) -> R<&'a MhaDesc> {
    object::get::<MhaDesc, _>(d)
}

pub fn miopenCreateMhaDescriptor(d: Option<&mut miopenMhaDescriptor_t>) -> Status {
    status(object::create(d, MhaDesc::default()))
}

pub fn miopenSetMhaDescriptor(d: miopenMhaDescriptor_t, scale: f32) -> Status {
    status(object::get_mut::<MhaDesc, _>(d).map(|m| m.scale = scale))
}

pub fn miopenGetMhaDescriptor(d: miopenMhaDescriptor_t, scale: Option<&mut f32>) -> Status {
    status((|| {
        let m = mha(d)?;
        *deref(scale)? = m.scale;
        Ok(())
    })())
}

/// A problem's tensors by argument id: the descriptor (none for `miopenTensorMhaMask`, whose pointer is host memory
/// holding a `miopenMhaMask_t`) and the device pointer.
pub type Args<'a> = HashMap<miopenTensorArgumentId_t::Type, (Option<&'a TensorDesc>, *mut c_void)>;

/// The descriptors a forward problem must have (the bias is optional).
const FORWARD: &[u32] = &[
    miopenTensorMhaK,
    miopenTensorMhaQ,
    miopenTensorMhaV,
    miopenTensorMhaDescaleK,
    miopenTensorMhaDescaleQ,
    miopenTensorMhaDescaleV,
    miopenTensorMhaDescaleS,
    miopenTensorMhaScaleS,
    miopenTensorMhaScaleO,
    miopenTensorMhaDropoutProbability,
    miopenTensorMhaDropoutSeed,
    miopenTensorMhaDropoutOffset,
    miopenTensorMhaO,
    miopenTensorMhaAmaxO,
    miopenTensorMhaAmaxS,
    miopenTensorMhaM,
    miopenTensorMhaZInv,
];

/// The descriptors a backward problem must have.
const BACKWARD: &[u32] = &[
    miopenTensorMhaK,
    miopenTensorMhaQ,
    miopenTensorMhaV,
    miopenTensorMhaO,
    miopenTensorMhaDO,
    miopenTensorMhaM,
    miopenTensorMhaZInv,
    miopenTensorMhaDescaleK,
    miopenTensorMhaDescaleQ,
    miopenTensorMhaDescaleV,
    miopenTensorMhaDescaleS,
    miopenTensorMhaDescaleO,
    miopenTensorMhaDescaleDO,
    miopenTensorMhaDescaleDS,
    miopenTensorMhaScaleS,
    miopenTensorMhaScaleDS,
    miopenTensorMhaScaleDQ,
    miopenTensorMhaScaleDK,
    miopenTensorMhaScaleDV,
    miopenTensorMhaDropoutProbability,
    miopenTensorMhaDropoutSeed,
    miopenTensorMhaDropoutOffset,
    miopenTensorMhaDQ,
    miopenTensorMhaDK,
    miopenTensorMhaDV,
    miopenTensorMhaAmaxDQ,
    miopenTensorMhaAmaxDK,
    miopenTensorMhaAmaxDV,
    miopenTensorMhaAmaxDS,
];

fn required(backward: bool) -> &'static [u32] {
    if backward { BACKWARD } else { FORWARD }
}

/// The ids of the scalar (1-element) tensors of a direction's problem.
fn scalars(backward: bool) -> impl Iterator<Item = u32> {
    required(backward).iter().copied().filter(|&id| {
        !matches!(
            id,
            miopenTensorMhaK
                | miopenTensorMhaQ
                | miopenTensorMhaV
                | miopenTensorMhaO
                | miopenTensorMhaDO
                | miopenTensorMhaM
                | miopenTensorMhaZInv
                | miopenTensorMhaDQ
                | miopenTensorMhaDK
                | miopenTensorMhaDV
        )
    })
}

/// The kernels' code of an element type: 0 float, 1 fp8 FNUZ, 2 bf8 FNUZ.
fn code(t: u32) -> i32 {
    match t {
        miopenFloat8_fnuz => 1,
        miopenBFloat8_fnuz => 2,
        _ => 0,
    }
}

/// N, H, S, D of a problem whose descriptors `check` accepted.
fn dims(descs: &HashMap<u32, &TensorDesc>) -> (usize, usize, usize, usize) {
    let l = &descs[&miopenTensorMhaK].lens;
    (l[0], l[1], l[2], l[3])
}

/// Checks a problem's descriptors as MIOpen's MHA problem and solvers do: `miopenStatusInvalidValue` when one the
/// direction needs is missing (MIOpen's `GetTensorDescriptorChecked`); `miopenStatusBadParm` for lengths that do
/// not make one attention problem (K, Q, V, O and the gradients [N, H, S, D], M and ZInv [N, H, S, 1], the bias
/// [N, H, S, S], the scalars at least 1 element); `miopenStatusUnsupportedOp` when no solver applies (MIOpen then
/// finds no solution): a tensor not packed in [N, H, S, D] order, M, ZInv or the bias not float, K, Q, V, O (and
/// the gradients) not all float or all fp8 FNUZ, dO not float or bf8 FNUZ, S or D past 32 bits.
pub fn check(backward: bool, descs: &HashMap<u32, &TensorDesc>) -> R {
    for id in required(backward) {
        if !descs.contains_key(id) {
            if zlocm_entry::tracing() {
                eprintln!("zlocm: MIOpen: MHA problem is missing tensor descriptor {id}");
            }
            return Err(miopenStatusInvalidValue);
        }
    }
    let k = descs[&miopenTensorMhaK];
    ensure(k.lens.len() == 4 && k.vector == 1, "MHA tensors must be [N, H, S, D]")?;
    let (n, h, s, d) = dims(descs);
    let big: &[u32] = if backward {
        &[
            miopenTensorMhaQ,
            miopenTensorMhaV,
            miopenTensorMhaO,
            miopenTensorMhaDO,
            miopenTensorMhaDQ,
            miopenTensorMhaDK,
            miopenTensorMhaDV,
        ]
    } else {
        &[miopenTensorMhaQ, miopenTensorMhaV, miopenTensorMhaO]
    };
    for id in big {
        ensure(descs[id].lens == k.lens && descs[id].vector == 1, "MHA tensors differ in lengths")?;
    }
    for id in [miopenTensorMhaM, miopenTensorMhaZInv] {
        ensure(descs[&id].lens == [n, h, s, 1] && descs[&id].vector == 1, "M and ZInv must be [N, H, S, 1]")?;
    }
    let bias = descs.get(&miopenTensorMhaBias).filter(|_| !backward);
    if let Some(b) = bias {
        ensure(b.lens == [n, h, s, s] && b.vector == 1, "the MHA bias must be [N, H, S, S]")?;
    }
    for id in scalars(backward) {
        ensure(descs[&id].elements() >= 1, "MHA scalar tensors need an element")?;
    }
    // The solvers' conditions.
    let mut row_major: Vec<u32> = big.to_vec();
    row_major.extend([miopenTensorMhaK, miopenTensorMhaM, miopenTensorMhaZInv]);
    let applies = s <= u32::MAX as usize
        && d <= u32::MAX as usize
        && row_major.iter().all(|id| descs[id].is_contiguous())
        && bias.is_none_or(|b| b.is_contiguous() && b.dtype == miopenFloat)
        && [miopenTensorMhaM, miopenTensorMhaZInv].iter().all(|id| descs[id].dtype == miopenFloat)
        && matches!(k.dtype, miopenFloat | miopenFloat8_fnuz)
        && big.iter().filter(|&&id| id != miopenTensorMhaDO).all(|id| descs[id].dtype == k.dtype)
        && (!backward || matches!(descs[&miopenTensorMhaDO].dtype, miopenFloat | miopenBFloat8_fnuz))
        && scalars(backward).all(|id| match id {
            miopenTensorMhaDropoutSeed | miopenTensorMhaDropoutOffset => type_size(descs[&id].dtype) == 8,
            _ => descs[&id].dtype == miopenFloat,
        });
    if !applies {
        if zlocm_entry::tracing() {
            eprintln!("zlocm: MIOpen: no MHA solver applies to the problem");
        }
        return Err(miopenStatusUnsupportedOp);
    }
    Ok(())
}

/// Bytes of the random-number skip-ahead matrix (160 rows of 5 words).
const JUMP: usize = 160 * 5 * 4;

/// Offsets and total of the workspace's parts, each 256-byte aligned: forward, a float [N H S, max(S, D)] and the
/// softmax output [N H S, S] of the element type; backward, float QxK, dOxV/dS [N H S, S], dOxO/SxdO
/// [N H S, max(S, D)], dSxK and dSxQ [N H S, D], and dS of the element type when not float. The skip-ahead matrix
/// last.
fn parts(backward: bool, n: usize, h: usize, s: usize, d: usize, t: u32) -> (Vec<usize>, usize) {
    let rows = n * h * s;
    let sizes = if backward {
        vec![
            rows * s * 4,
            rows * s * 4,
            rows * s.max(d) * 4,
            rows * d * 4,
            rows * d * 4,
            if t == miopenFloat { 0 } else { rows * s * type_size(t) },
            JUMP,
        ]
    } else {
        vec![rows * s.max(d) * 4, rows * s * type_size(t), JUMP]
    };
    let mut offsets = Vec::with_capacity(sizes.len());
    let mut at = 0;
    for size in sizes {
        offsets.push(at);
        at += size.div_ceil(256) * 256;
    }
    (offsets, at)
}

/// The workspace bytes a problem `check` accepted takes (MIOpen's parts plus the dropout skip-ahead matrix).
pub fn workspace(backward: bool, descs: &HashMap<u32, &TensorDesc>) -> usize {
    let (n, h, s, d) = dims(descs);
    parts(backward, n, h, s, d, descs[&miopenTensorMhaK].dtype).1
}

/// MIOpen's block size for rows of `x` elements: the next power of two above 1, within 64 and 256 (one AMD
/// wavefront to four).
fn threads(x: usize) -> u32 {
    (x.max(2).next_power_of_two()).clamp(64, 256) as u32
}

/// One block of `threads` per row, for `rows` rows (blocks loop over the rest past 2^20).
fn per_row(rows: usize, threads: u32) -> Shape {
    Shape { grid: (rows.clamp(1, 1 << 20) as u32, 1, 1), block: (threads, 1, 1), shared: 0 }
}

/// Batched `C[z] = alpha * op(A[z]) op(B[z])` into float (see `mha_gemm`).
#[allow(clippy::too_many_arguments)]
fn gemm(
    h: &Handle,
    (a, ta, trans_a): (u64, i32, bool),
    (b, tb, trans_b): (u64, i32, bool),
    c: u64,
    (m, n, k): (usize, usize, usize),
    (lda, ldb, ldc): (usize, usize, usize),
    (sa, sb, sc): (usize, usize, usize),
    alpha: f32,
    batch: usize,
) -> R {
    let shape = Shape {
        grid: (n.div_ceil(16) as u32, m.div_ceil(16) as u32, batch.clamp(1, 65535) as u32),
        block: (16, 16, 1),
        shared: 0,
    };
    let (m, n, k, lda, ldb, ldc) = (m as i32, n as i32, k as i32, lda as i32, ldb as i32, ldc as i32);
    let (sa, sb, sc, batch) = (sa as i64, sb as i64, sc as i64, batch as i64);
    let (trans_a, trans_b) = (i32::from(trans_a), i32::from(trans_b));
    // SAFETY: the buffers hold the batches of the shapes given (the caller's checked descriptors and workspace).
    unsafe {
        launch(
            &MHA,
            h,
            "mha_gemm",
            shape,
            &args![a, ta, b, tb, c, m, n, k, lda, ldb, ldc, sa, sb, sc, trans_a, trans_b, alpha, batch],
        )
    }
}

/// Runs a problem `check` accepts with the buffers of `args` (every tensor the direction needs, a device pointer
/// each, and optionally the bias and the mask), and `ws_size` bytes of workspace at `ws` (at least `workspace`):
/// `miopenStatusInvalidValue` for a missing buffer, `miopenStatusBadParm` for a short workspace or an unknown mask.
pub fn run(h: &Handle, desc: &MhaDesc, backward: bool, args: &Args, ws: *mut c_void, ws_size: usize) -> R {
    let descs: HashMap<u32, &TensorDesc> = args.iter().filter_map(|(&id, (d, _))| d.map(|d| (id, d))).collect();
    check(backward, &descs)?;
    let buf = |id: u32| -> R<u64> {
        match args.get(&id) {
            Some((_, p)) if !p.is_null() => Ok(*p as u64),
            _ => Err(miopenStatusInvalidValue),
        }
    };
    for &id in required(backward) {
        buf(id)?;
    }
    let causal = match args.get(&miopenTensorMhaMask) {
        Some((_, p)) if !p.is_null() => {
            // SAFETY: MIOpen's contract: the mask argument points at a host miopenMhaMask_t.
            match unsafe { *(*p as *const u32) } {
                miopenMhaMask_t::miopenMhaMaskNone => 0i32,
                miopenMhaMask_t::miopenMhaMaskCausal => 1,
                _ => return Err(miopenStatusBadParm),
            }
        }
        _ => 0,
    };
    let (n, hh, s, d) = dims(&descs);
    let t = descs[&miopenTensorMhaK].dtype;
    let (off, total) = parts(backward, n, hh, s, d, t);
    ensure(!ws.is_null() && ws_size >= total, "MHA workspace too small")?;
    let part = |i: usize| ws as u64 + off[i] as u64;
    let rows = n * hh * s;
    let nh = n * hh;
    let (seq, rows64, dd) = (s as u32, rows as u64, d as u32);
    let tk = code(t);
    let jump = part(off.len() - 1);
    // SAFETY: one block of 160 threads writes the matrix into its workspace part.
    unsafe {
        let offset = buf(miopenTensorMhaDropoutOffset)?;
        launch(
            &MHA,
            h,
            "mha_rng_jump",
            Shape { grid: (1, 1, 1), block: (160, 1, 1), shared: 0 },
            &args![offset, jump],
        )?;
    }
    let (sd, ss, sdd) = (s * d, s * s, s * d);
    if !backward {
        let (f32ws, sws) = (part(0), part(1));
        h.zero(buf(miopenTensorMhaAmaxS)?, 4)?;
        h.zero(buf(miopenTensorMhaAmaxO)?, 4)?;
        let (q, k, v) = (buf(miopenTensorMhaQ)?, buf(miopenTensorMhaK)?, buf(miopenTensorMhaV)?);
        gemm(h, (q, tk, false), (k, tk, true), f32ws, (s, s, d), (d, d, s), (sd, sd, ss), desc.scale, nh)?;
        let bias = match args.get(&miopenTensorMhaBias) {
            Some((_, p)) => *p as u64,
            None => 0,
        };
        let a = args![
            f32ws,
            sws,
            tk,
            buf(miopenTensorMhaM)?,
            buf(miopenTensorMhaZInv)?,
            bias,
            buf(miopenTensorMhaAmaxS)?,
            buf(miopenTensorMhaDescaleQ)?,
            buf(miopenTensorMhaDescaleK)?,
            buf(miopenTensorMhaScaleS)?,
            buf(miopenTensorMhaDropoutSeed)?,
            buf(miopenTensorMhaDropoutOffset)?,
            buf(miopenTensorMhaDropoutProbability)?,
            jump,
            seq,
            rows64,
            causal
        ];
        // SAFETY: the scores [rows, S] in the workspace, the checked tensors' buffers.
        unsafe { launch(&MHA, h, "mha_softmax", per_row(rows, threads(s)), &a)? };
        gemm(h, (sws, tk, false), (v, tk, false), f32ws, (s, d, s), (s, d, d), (ss, sdd, sdd), 1.0, nh)?;
        scale_reduce(
            h,
            f32ws,
            (buf(miopenTensorMhaO)?, tk),
            buf(miopenTensorMhaAmaxO)?,
            (buf(miopenTensorMhaDescaleS)?, buf(miopenTensorMhaDescaleV)?, buf(miopenTensorMhaScaleO)?),
            rows * d,
        )
    } else {
        let tdo = code(descs[&miopenTensorMhaDO].dtype);
        let (qxk, doxv, doxo, dsxk, dsxq) = (part(0), part(1), part(2), part(3), part(4));
        let (ds, tds) = if t == miopenFloat { (doxv, 0) } else { (part(5), tk) };
        let (q, k, v) = (buf(miopenTensorMhaQ)?, buf(miopenTensorMhaK)?, buf(miopenTensorMhaV)?);
        let (o, dout) = (buf(miopenTensorMhaO)?, buf(miopenTensorMhaDO)?);
        let a = args![
            dout,
            tdo,
            o,
            tk,
            doxo,
            buf(miopenTensorMhaDescaleDO)?,
            buf(miopenTensorMhaDescaleO)?,
            buf(miopenTensorMhaDropoutProbability)?,
            dd,
            rows64
        ];
        // SAFETY: dO and O [rows, D], dOxO [rows] in the workspace.
        unsafe { launch(&MHA, h, "mha_row_dot", per_row(rows, threads(d)), &a)? };
        for id in [miopenTensorMhaAmaxDS, miopenTensorMhaAmaxDV, miopenTensorMhaAmaxDQ, miopenTensorMhaAmaxDK] {
            h.zero(buf(id)?, 4)?;
        }
        gemm(h, (q, tk, false), (k, tk, true), qxk, (s, s, d), (d, d, s), (sd, sd, ss), desc.scale, nh)?;
        gemm(h, (dout, tdo, false), (v, tk, true), doxv, (s, s, d), (d, d, s), (sd, sd, ss), 1.0, nh)?;
        let a = args![
            qxk,
            doxv,
            ds,
            tds,
            buf(miopenTensorMhaM)?,
            buf(miopenTensorMhaZInv)?,
            doxo,
            buf(miopenTensorMhaAmaxDS)?,
            buf(miopenTensorMhaDescaleQ)?,
            buf(miopenTensorMhaDescaleK)?,
            buf(miopenTensorMhaDescaleDO)?,
            buf(miopenTensorMhaDescaleV)?,
            buf(miopenTensorMhaScaleS)?,
            buf(miopenTensorMhaScaleDS)?,
            buf(miopenTensorMhaDropoutSeed)?,
            buf(miopenTensorMhaDropoutOffset)?,
            buf(miopenTensorMhaDropoutProbability)?,
            jump,
            desc.scale,
            seq,
            rows64,
            causal
        ];
        // SAFETY: the [rows, S] workspace parts and the checked tensors' buffers.
        unsafe { launch(&MHA, h, "mha_bwd_attention", per_row(rows, threads(s)), &a)? };
        gemm(h, (ds, tds, false), (k, tk, false), dsxk, (s, d, s), (s, d, d), (ss, sdd, sdd), 1.0, nh)?;
        gemm(h, (ds, tds, true), (q, tk, false), dsxq, (s, d, s), (s, d, d), (ss, sdd, sdd), 1.0, nh)?;
        let descale_ds = buf(miopenTensorMhaDescaleDS)?;
        scale_reduce(
            h,
            dsxk,
            (buf(miopenTensorMhaDQ)?, tk),
            buf(miopenTensorMhaAmaxDQ)?,
            (descale_ds, buf(miopenTensorMhaDescaleK)?, buf(miopenTensorMhaScaleDQ)?),
            rows * d,
        )?;
        scale_reduce(
            h,
            dsxq,
            (buf(miopenTensorMhaDK)?, tk),
            buf(miopenTensorMhaAmaxDK)?,
            (descale_ds, buf(miopenTensorMhaDescaleQ)?, buf(miopenTensorMhaScaleDK)?),
            rows * d,
        )?;
        gemm(h, (qxk, 0, true), (dout, tdo, false), doxo, (s, d, s), (s, d, d), (ss, sdd, sdd), 1.0, nh)?;
        scale_reduce(
            h,
            doxo,
            (buf(miopenTensorMhaDV)?, tk),
            buf(miopenTensorMhaAmaxDV)?,
            (buf(miopenTensorMhaDescaleS)?, buf(miopenTensorMhaDescaleDO)?, buf(miopenTensorMhaScaleDV)?),
            rows * d,
        )
    }
}

/// `out = in * da * db * scale` over `n` floats, `amax = max |in * da * db|` (zeroed before).
fn scale_reduce(h: &Handle, input: u64, (out, t): (u64, i32), amax: u64, (da, db, sc): (u64, u64, u64), n: usize) -> R {
    h.zero(amax, 4)?;
    let n = n as u64;
    // SAFETY: `n` floats at `input`, `n` elements of type `t` at `out`, 1-element floats.
    unsafe {
        launch(&MHA, h, "mha_scale_reduce", crate::kernels::linear(n), &args![input, out, t, amax, da, db, sc, n])
    }
}

/// The tensors of a problem in C form: (argument id, descriptor or null, buffer).
type CArgs<'a> = &'a [(u32, miopenTensorDescriptor_t, *mut c_void)];

fn c_args<'a>(a: CArgs) -> R<Args<'a>> {
    let mut out = Args::new();
    for &(id, d, p) in a {
        let d = if d.is_null() { None } else { Some(tensor(d)?) };
        out.insert(id, (d, p));
    }
    Ok(out)
}

/// `check` then `workspace` over C descriptors, for tests: the workspace bytes, or the status.
#[doc(hidden)]
pub fn mha_workspace_c(backward: bool, a: CArgs) -> R<usize> {
    let args = c_args(a)?;
    let descs: HashMap<u32, &TensorDesc> = args.iter().filter_map(|(&id, (d, _))| d.map(|d| (id, d))).collect();
    check(backward, &descs)?;
    Ok(workspace(backward, &descs))
}

/// `run` over C handles and descriptors, for tests.
#[doc(hidden)]
pub fn mha_run_c(
    h: miopenHandle_t,
    d: miopenMhaDescriptor_t,
    backward: bool,
    a: CArgs,
    ws: *mut c_void,
    ws_size: usize,
) -> Status {
    call("mha_run_c", || {
        status((|| {
            let desc = *mha(d)?;
            let args = c_args(a)?;
            let h = handle(h)?;
            run(h, &desc, backward, &args, ws, ws_size)
        })())
    })
}
