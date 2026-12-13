//! What MIOpen's composable-kernel convolution solvers compute on a problem: the instance each selects without
//! tuning (`HeuristicInit`: KernelTuningNet, candidate selection, fixed choices, else the first valid instance) and
//! how zlocm's port of it (`kernels/conv_ck.cu`) sums each output element.

use crate::conv::api::{Op, problem};
use crate::conv::ck_grouped::{self as g, AlphaBeta, Store};
use crate::conv::desc::conv;
use crate::conv::view::View;
use crate::tensor::tensor;
use zlocm_dnn_sys::{miopenConvolutionDescriptor_t, miopenTensorDescriptor_t};

/// How each output element is summed: the blockwise order (K per block, `KPack`, values per MFMA lane group, lane
/// groups), the K batches (split-K, each batch's K but the last, the last's; each padded to whole blocks), how the
/// batches meet (0: one sum converted once; 1: each batch's sum converted and added in the data type onto zero;
/// 2: the batches added in float onto zero, then converted), and for the grouped solvers the selected instance: its
/// type string, and its factory ([`conv::ck_grouped`]'s `LISTS` index) and position there (as MIOpen finds it by
/// its type string, the first of that string).
///
/// [`conv::ck_grouped`]: crate::conv::ck_grouped
#[derive(Clone, Debug, PartialEq)]
pub struct Sums {
    pub kpb: usize,
    pub kpack: usize,
    pub mk: usize,
    pub mg: usize,
    pub kb: usize,
    pub chunk: usize,
    pub last: usize,
    pub store: u8,
    pub id: Option<&'static str>,
    pub at: Option<(usize, usize)>,
}

/// The sums of CK solver `id` on the problem MIOpen's `op` (0 forward, 1 backward data, 2 backward weights) poses
/// on `a`, `w`, `b` (as the operation's API orders them), with alpha and beta (the 3-dimensional solvers' Scale and
/// Bilinear lists for other than 1 and 0); `None` when the port does not run it.
#[allow(clippy::too_many_arguments)]
pub fn sums(
    op: usize,
    a: miopenTensorDescriptor_t,
    w: miopenTensorDescriptor_t,
    b: miopenTensorDescriptor_t,
    c: miopenConvolutionDescriptor_t,
    id: u64,
    alpha: f64,
    beta: f64,
) -> Option<Sums> {
    let op = match op {
        0 => Op::Forward,
        1 => Op::BackwardData,
        _ => Op::BackwardWeights,
    };
    let p = problem(op, conv(c).ok()?, tensor(a).ok()?, tensor(w).ok()?, tensor(b).ok()?).ok()?;
    let v = View::of(&p);
    let ab = AlphaBeta::of(alpha, beta)?;
    let plan = crate::conv::ck::plan(id, &v, ab)?;
    let grouped = matches!(id, 137 | 138 | 140 | 141 | 155 | 156);
    let choice = grouped.then(|| crate::conv::ck_ai::choose(id, &v, ab)).flatten();
    let at = choice.and_then(|c| g::place(&g::Ck::of(&v), ab, c.inst));
    let id = choice.map(|c| g::inst(c.inst).id);
    Some(Sums {
        kpb: plan.order.kpb,
        kpack: plan.order.kpack,
        mk: plan.order.mk,
        mg: plan.order.mg,
        kb: plan.kb,
        chunk: plan.chunk,
        last: plan.last,
        store: match plan.store {
            Store::Set => 0,
            Store::AtomicOnZero => 1,
            Store::FloatWorkspace => 2,
        },
        id,
        at,
    })
}

/// The sums of CK fusion solver `id` (152 `ConvCKIgemmFwdBiasResAddActivFused`, 182
/// `ConvCKIgemmGrpFwdBiasActivFused`, 183 `ConvCKIgemmGrpFwdActivFused`) on the forward problem of `x`, `w`, `y`:
/// the instance it selects ([`crate::conv::ck_grouped::fused`]); `None` when none supports the problem.
pub fn fused_sums(
    x: miopenTensorDescriptor_t,
    w: miopenTensorDescriptor_t,
    y: miopenTensorDescriptor_t,
    c: miopenConvolutionDescriptor_t,
    id: u64,
) -> Option<Sums> {
    let ab = match id {
        152 => AlphaBeta::ScaleAddRelu,
        182 => AlphaBeta::BiasClamp,
        183 => AlphaBeta::Clamp,
        _ => return None,
    };
    let (x, w, y) = (tensor(x).ok()?.clone(), tensor(w).ok()?.clone(), tensor(y).ok()?.clone());
    let p = crate::conv::algo::Problem { dir: crate::conv::algo::Dir::Fwd, x, w, y, conv: conv(c).ok()?.clone() };
    let (i, plan) = crate::conv::ck_grouped::fused(&View::of(&p), ab)?;
    Some(Sums {
        kpb: plan.order.kpb,
        kpack: plan.order.kpack,
        mk: plan.order.mk,
        mg: plan.order.mg,
        kb: plan.kb,
        chunk: plan.chunk,
        last: plan.last,
        store: 0,
        id: Some(crate::conv::ck_grouped::inst(i).id),
        at: None,
    })
}
