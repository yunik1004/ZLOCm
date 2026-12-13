//! Multi-head attention: MIOpen's MHA descriptor (`miopenCreate/Set/GetMhaDescriptor`) and the execution of its
//! find-2.0 problems (forward and backward), as MIOpen's naive solvers `MhaForward` and `MhaBackward` compute them,
//! on zlocm's kernels (`kernels/mha.cu`).
//!
//! The tensors are [N, H, S, D] (K, Q, V, O, and dO, dQ, dK, dV backward), M and ZInv [N, H, S, 1] float, the
//! optional bias [N, H, S, S] float, the scales, descales, amaxes and dropout probability 1-element float tensors,
//! the dropout seed and offset 1-element 64-bit integers. Forward:
//!
//! - `QxK = scale * Q K^T` per (n, h);
//! - per row, `v = QxK * descaleQ * descaleK + bias` (`-inf` past the row's own position under the causal mask),
//!   `M = max v`, `ZInv = 1 / sum exp(v - M)`, `P = exp(v - M) * ZInv`, `AmaxS = max P`, `S = dropped ? 0 : P * scaleS / (1 - p)` (as the element type);
//! - `O = S V * descaleS * descaleV * scaleO` (as the element type), `AmaxO = max |S V * descaleS * descaleV|`.
//!
//! Backward recomputes P from QxK, M and ZInv with the forward's dropout (and the bias and mask, when given), then
//! `dS = (dO V^T * descaleDO * descaleV * (1 - p) - rowsum(dO * O) * descaleDO * descaleO * (1 - p)) * scale * P`,
//! `dQ = dS K`, `dK = dS^T Q`, `dV = (P * scaleS)^T dO`, each descaled, scaled and its amax taken as MIOpen does.
//! Element type: float. MIOpen's solvers take fp8 FNUZ only with `USE_ROCBLAS_EX3`, which ROCm 7.2.4's build (rocBLAS
//! 5) leaves false, so 8-bit problems have no solution, as there. The GEMMs are MIOpen's `mha_common.hpp` `gemm` on
//! rocBLAS; the backward runs on MIOpen's two pool streams as `MhaBackward`'s invoker does (`handle.rs`).
//!
//! Dropout reproduces MIOpen's random numbers (rocRAND's XORWOW as MIOpen seeds it, with MIOpen's thread layout for
//! the row length), so the same seed and offset drop the same scores; the skip-ahead matrices live in the kernels'
//! module (filled once per context), so the workspace is MIOpen's (`SplitBufferToWorkspace` of
//! `projects/miopen/src/solver/mha/`). The bias and the mask (`miopenTensorMhaMask`, a host `miopenMhaMask_t`:
//! causal masks the scores past the row's own position, any other value none) are applied in every path of both
//! directions; MIOpen 7.2.4's kernels differ (`docs/ARCHITECTURE.md`, MIOpen). MIOpen 7.2.4 has no other attention
//! solvers, so half and bfloat16 problems have no solution there either.

use crate::entry::{R, Status, call, check as ensure, deref, status};
use crate::handle::{Handle, handle};
use crate::kernels::launch;
use crate::object::{self, Kind};
use crate::rocblas;
use crate::tensor::{TensorDesc, tensor, type_size};
use std::collections::HashMap;
use std::ffi::c_void;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_dnn_sys::miopenTensorArgumentId_t::*;
use zlocm_dnn_sys::*;
use zlocm_kernels::{Kernels, Shape, args};

pub(crate) static MHA: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/mha.fatbin")));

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
/// the gradients) or dO not float, S or D past 32 bits.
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
    let bias = descs.get(&miopenTensorMhaBias);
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
        // fp8 FNUZ K (and bf8 FNUZ dO) only with `USE_ROCBLAS_EX3`, false in ROCm 7.2.4's build.
        && k.dtype == miopenFloat
        && big.iter().filter(|&&id| id != miopenTensorMhaDO).all(|id| descs[id].dtype == k.dtype)
        && (!backward || descs[&miopenTensorMhaDO].dtype == miopenFloat)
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

/// Offsets and total of the workspace's float parts, each 256-byte aligned (MIOpen's `MultiBufferWorkspaceTraits`
/// for float problems): forward, [N H S, max(S, D)] and the softmax output [N H S, S]; backward, QxK, dOxV/dS
/// [N H S, S], dOxO/SxdO [N H S, max(S, D)], dSxK and dSxQ [N H S, D], and an empty dS part (float dS lives in
/// dOxV).
fn parts(backward: bool, n: usize, h: usize, s: usize, d: usize) -> (Vec<usize>, usize) {
    let rows = n * h * s;
    let sizes = if backward {
        vec![rows * s * 4, rows * s * 4, rows * s.max(d) * 4, rows * d * 4, rows * d * 4, 0]
    } else {
        vec![rows * s.max(d) * 4, rows * s * 4]
    };
    let mut offsets = Vec::with_capacity(sizes.len());
    let mut at = 0;
    for size in sizes {
        offsets.push(at);
        at += size.div_ceil(256) * 256;
    }
    (offsets, at)
}

/// The workspace bytes a problem `check` accepted takes (MIOpen's `GetWorkspaceSize`).
pub fn workspace(backward: bool, descs: &HashMap<u32, &TensorDesc>) -> usize {
    let (n, h, s, d) = dims(descs);
    parts(backward, n, h, s, d).1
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

/// Batched row-major float `C[z] = alpha * op(A[z]) op(B[z])`: MIOpen's `mha_common.hpp` `gemm` on rocBLAS with the
/// handle's current rocBLAS handle (deterministic, as every MIOpen call site passes).
#[allow(clippy::too_many_arguments)]
fn gemm(
    h: &Handle,
    (a, trans_a): (u64, bool),
    (b, trans_b): (u64, bool),
    c: u64,
    (m, n, k): (usize, usize, usize),
    (lda, ldb, ldc): (usize, usize, usize),
    (sa, sb, sc): (usize, usize, usize),
    alpha: f32,
    batch: usize,
) -> R {
    let f = miopenFloat;
    let t = (trans_a, trans_b);
    rocblas::mha_gemm(h, t, (m, n, k), (lda, ldb, ldc), batch, (sa, sb, sc), alpha, (f, a), (f, b), c, true)
}

/// Contexts whose kernel module holds the skip-ahead matrices.
static POWERS: std::sync::Mutex<Vec<usize>> = std::sync::Mutex::new(Vec::new());

/// Fills the kernels' skip-ahead matrices in the current context (at handle creation), waiting for them.
pub fn prepare(h: &Handle) -> R {
    rng_powers(h)
}

/// Fills the kernels' skip-ahead matrices in the current context once, waiting for them the first time.
fn rng_powers(h: &Handle) -> R {
    let d = zlocm_cuda::driver().map_err(|_| miopenStatusNotInitialized)?;
    let mut ctx = std::ptr::null_mut();
    // SAFETY: writes the current context.
    if unsafe { (d.cuCtxGetCurrent)(&mut ctx) } != 0 {
        return Err(miopenStatusInternalError);
    }
    let mut done = POWERS.lock().unwrap_or_else(|e| e.into_inner());
    if done.contains(&(ctx as usize)) {
        return Ok(());
    }
    let one = Shape { grid: (1, 1, 1), block: (160, 1, 1), shared: 0 };
    // SAFETY: the kernel writes its module's matrices only.
    unsafe { launch(&MHA, h, "mha_rng_powers", one, &[])? };
    // SAFETY: the handle's stream.
    if unsafe { (d.cuStreamSynchronize)(h.stream) } != 0 {
        return Err(miopenStatusInternalError);
    }
    done.push(ctx as usize);
    Ok(())
}

/// Runs a problem `check` accepts with the buffers of `args` (every tensor the direction needs, a device pointer
/// each, and optionally the bias and the mask), and `ws_size` bytes of workspace at `ws` (at least `workspace`):
/// `miopenStatusInvalidValue` for a missing buffer, `miopenStatusBadParm` for a short workspace. The backward reserves two pool streams and runs as MIOpen's invoker: the row dot and two amax
/// zeroings on the root stream, `Q K^T` on pool stream 1 and `dO V^T` on pool stream 2 (each with an amax zeroing),
/// the attention step and `dS K`, `dS^T Q` on the root stream after both, the dQ and dK scalings on pool streams 1
/// and 2 after their GEMMs, `S^T dO` and the dV scaling on the root stream, which then waits for the pool streams;
/// each dependency an event made, recorded, waited on and destroyed in the call, as MIOpen's. Unlike MIOpen's
/// (a deliberate deviation), the pool streams first wait for the root stream's earlier work.
pub fn run(h: &mut Handle, desc: &MhaDesc, backward: bool, args: &Args, ws: *mut c_void, ws_size: usize) -> R {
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
    let (n, hh, s, d) = dims(&descs);
    let (off, total) = parts(backward, n, hh, s, d);
    ensure(!ws.is_null() && ws_size >= total, "MHA workspace too small")?;
    let part = |i: usize| ws as u64 + off[i] as u64;
    let rows = n * hh * s;
    let nh = n * hh;
    let (seq, rows64, dd) = (s as u32, rows as u64, d as u32);
    rng_powers(h)?;
    let (sd, ss) = (s * d, s * s);
    let (q, k, v) = (buf(miopenTensorMhaQ)?, buf(miopenTensorMhaK)?, buf(miopenTensorMhaV)?);
    // As MIOpen's `solution.cpp` reads them, in either direction: the bias buffer whenever the argument is given,
    // with or without a descriptor ([N, H, S, S] float when there is one, `check`), and the mask from the host
    // `miopenMhaMask_t` its pointer holds.
    let bias = args.get(&miopenTensorMhaBias).map_or(0, |(_, p)| *p as u64);
    let causal = match args.get(&miopenTensorMhaMask) {
        // SAFETY: the mask argument's pointer is the caller's host `miopenMhaMask_t`.
        Some((_, p)) if !p.is_null() => u32::from(unsafe { *p.cast::<u32>() } == miopenMhaMask_t::miopenMhaMaskCausal),
        _ => 0,
    };
    if !backward {
        let (f32ws, sws) = (part(0), part(1));
        h.zero(buf(miopenTensorMhaAmaxS)?, 4)?;
        h.zero(buf(miopenTensorMhaAmaxO)?, 4)?;
        gemm(h, (q, false), (k, true), f32ws, (s, s, d), (d, d, s), (sd, sd, ss), desc.scale, nh)?;
        let a = args![
            f32ws,
            sws,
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
            causal,
            seq,
            rows64
        ];
        // SAFETY: the scores [rows, S] in the workspace, the checked tensors' buffers.
        unsafe { launch(&MHA, h, "mha_softmax", per_row(rows, threads(s)), &a)? };
        gemm(h, (sws, false), (v, false), f32ws, (s, d, s), (s, d, d), (ss, sd, sd), 1.0, nh)?;
        scale_reduce(
            h,
            f32ws,
            buf(miopenTensorMhaO)?,
            buf(miopenTensorMhaAmaxO)?,
            (buf(miopenTensorMhaDescaleS)?, buf(miopenTensorMhaDescaleV)?, buf(miopenTensorMhaScaleO)?),
            rows * d,
        )
    } else {
        let (qxk, doxv, doxo, dsxk, dsxq) = (part(0), part(1), part(2), part(3), part(4));
        let ds = doxv;
        let (o, dout) = (buf(miopenTensorMhaO)?, buf(miopenTensorMhaDO)?);
        let amax = |id| buf(id);
        h.reserve_extra_streams(2)?;
        let a = args![
            dout,
            o,
            doxo,
            buf(miopenTensorMhaDescaleDO)?,
            buf(miopenTensorMhaDescaleO)?,
            buf(miopenTensorMhaDropoutProbability)?,
            dd,
            rows64
        ];
        // SAFETY: dO and O [rows, D], dOxO [rows] in the workspace.
        unsafe { launch(&MHA, h, "mha_row_dot", per_row(rows, threads(d)), &a)? };
        h.zero(amax(miopenTensorMhaAmaxDS)?, 4)?;
        h.zero(amax(miopenTensorMhaAmaxDV)?, 4)?;
        let r = (|| {
            // MIOpen's pool streams start without waiting for the root stream (its earlier work on the tensors, the
            // row dot into the workspace); zlocm makes each wait for it first.
            let (start1, start2) = (h.record_event()?, h.record_event()?);
            h.set_stream_from_pool(1);
            h.wait_event(start1)?;
            gemm(h, (q, false), (k, true), qxk, (s, s, d), (d, d, s), (sd, sd, ss), desc.scale, nh)?;
            let event_qxk = h.record_event()?;
            h.zero(amax(miopenTensorMhaAmaxDQ)?, 4)?;
            h.set_stream_from_pool(2);
            h.wait_event(start2)?;
            gemm(h, (dout, false), (v, true), doxv, (s, s, d), (d, d, s), (sd, sd, ss), 1.0, nh)?;
            let event_doxv = h.record_event()?;
            h.zero(amax(miopenTensorMhaAmaxDK)?, 4)?;
            h.set_stream_from_pool(0);
            h.wait_event(event_qxk)?;
            h.wait_event(event_doxv)?;
            let a = args![
                qxk,
                doxv,
                ds,
                buf(miopenTensorMhaM)?,
                buf(miopenTensorMhaZInv)?,
                doxo,
                amax(miopenTensorMhaAmaxDS)?,
                buf(miopenTensorMhaDescaleQ)?,
                buf(miopenTensorMhaDescaleK)?,
                buf(miopenTensorMhaDescaleDO)?,
                buf(miopenTensorMhaDescaleV)?,
                buf(miopenTensorMhaScaleS)?,
                buf(miopenTensorMhaScaleDS)?,
                buf(miopenTensorMhaDropoutSeed)?,
                buf(miopenTensorMhaDropoutOffset)?,
                buf(miopenTensorMhaDropoutProbability)?,
                bias,
                causal,
                desc.scale,
                seq,
                rows64
            ];
            // SAFETY: the [rows, S] workspace parts and the checked tensors' buffers.
            unsafe { launch(&MHA, h, "mha_bwd_attention", per_row(rows, threads(s)), &a)? };
            gemm(h, (ds, false), (k, false), dsxk, (s, d, s), (s, d, d), (ss, sd, sd), 1.0, nh)?;
            let event_bwd1 = h.record_event()?;
            gemm(h, (ds, true), (q, false), dsxq, (s, d, s), (s, d, d), (ss, sd, sd), 1.0, nh)?;
            let event_bwd2 = h.record_event()?;
            let descale_ds = buf(miopenTensorMhaDescaleDS)?;
            h.set_stream_from_pool(1);
            h.wait_event(event_bwd1)?;
            let scales = (descale_ds, buf(miopenTensorMhaDescaleK)?, buf(miopenTensorMhaScaleDQ)?);
            scale_reduce(h, dsxk, buf(miopenTensorMhaDQ)?, amax(miopenTensorMhaAmaxDQ)?, scales, rows * d)?;
            let event_bwd3 = h.record_event()?;
            h.set_stream_from_pool(2);
            h.wait_event(event_bwd2)?;
            let scales = (descale_ds, buf(miopenTensorMhaDescaleQ)?, buf(miopenTensorMhaScaleDK)?);
            scale_reduce(h, dsxq, buf(miopenTensorMhaDK)?, amax(miopenTensorMhaAmaxDK)?, scales, rows * d)?;
            let event_bwd4 = h.record_event()?;
            h.set_stream_from_pool(0);
            gemm(h, (qxk, true), (dout, false), doxo, (s, d, s), (s, d, d), (ss, sd, sd), 1.0, nh)?;
            let scales = (buf(miopenTensorMhaDescaleS)?, buf(miopenTensorMhaDescaleDO)?, buf(miopenTensorMhaScaleDV)?);
            scale_reduce(h, doxo, buf(miopenTensorMhaDV)?, amax(miopenTensorMhaAmaxDV)?, scales, rows * d)?;
            h.wait_event(event_bwd3)?;
            h.wait_event(event_bwd4)
        })();
        h.set_stream_from_pool(0);
        r
    }
}

/// MIOpen's `ScaleReduce`: `out = in * da * db * scale` over `n` floats, the maximum `|in * da * db|` into `amax`
/// (zeroed by the caller, as MIOpen's invokers do).
fn scale_reduce(h: &Handle, input: u64, out: u64, amax: u64, (da, db, sc): (u64, u64, u64), n: usize) -> R {
    let n = n as u64;
    // SAFETY: `n` floats at `input` and `out`, 1-element floats.
    unsafe { launch(&MHA, h, "mha_scale_reduce", crate::kernels::linear(n), &args![input, out, amax, da, db, sc, n]) }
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
