//! MIOpen's fusion plans, `miopenConvolutionBiasActivationForward`, and fused find 2.0 problems.
//!
//! A plan compiles when one of MIOpen 7.2.4's fusion solvers applicable on gfx950 takes it
//! (`projects/miopen/src/fusion.cpp` `Compile`, the solvers of `GetAllFusionSolvers`), else it is
//! `miopenStatusUnsupportedOp`; an empty plan is `miopenStatusUnknownError` (the batch normalization solvers'
//! `MIOPEN_THROW("")`). The solvers and what they take:
//!
//! - `BnFwdInferActivationFused`, `BnFwdTrgActivationFused`, `BnBwdTrgActivationFused`: batch normalization
//!   inference, training or backward followed by activation forward (backward), any modes, though compiling fails
//!   (`miopenStatusUnknownError`) for double data (`bn_fused::builds`);
//! - `ConvCKIgemmGrpFwdActivFused` and `ConvCKIgemmGrpFwdBiasActivFused`: convolution (and bias), then RELU,
//!   CLIPPEDRELU or CLAMP; half, bfloat16 or float, NCHW or NHWC (NCDHW, NDHWC), an instance of CK's clamp (bias
//!   and clamp) factory supporting the problem;
//! - `ConvCKIgemmFwdBiasResAddActivFused`: convolution, z (`TensorScaleAdd`), bias, RELU, NHWC (NDHWC) only, an
//!   instance of CK's 3-dimensional `ScaleAddScaleAddRelu` factory supporting the problem;
//! - `ConvBinWinogradRxSf2x3g1Fused`: convolution, then bias, activation or both (RELU or LEAKYRELU), float NCHW,
//!   one group, equal strides of 1 or 2, no dilation, within its shader's size limits;
//!
//! the convolution ones with packed tensors of one type, none cast, sizes that fit an int, and a convolution that is
//! not deterministic; each can be turned off by its `MIOPEN_DEBUG_*` variable. Every fusion solver is of MIOpen's
//! fusion primitive, so the algorithm `miopenFusionPlanConvolutionSetAlgo` sets selects none, and the workspace size
//! ignores the algorithm too; the direction a plan is created with is never read (`fusion_dir`). Of gfx950's other
//! fusion solvers, `ConvCKIgemmFwdBiasActivFused` applies on gfx908, gfx90a and gfx942 only and
//! `ConvOclDirectFwdFused` on gfx8, gfx90 and gfx103 only (`ConvOclDirectFwd`); `ConvBiasActivAsm1x1U` is assembly.
//!
//! The CK solvers run the instance they select (the factory's first supporting the problem) through zlocm's port
//! of CK's grouped forward instances (`conv::ck::run_fused`) with its output operation: `Clamp`, `AddClamp` (the
//! bias a D tensor) or `ScaleAddScaleAddRelu` (z and the bias D tensors, the convolution's alpha and z's), the
//! activation's bounds as `GetOutElementOp` makes them (`clamp_bounds`). The Winograd solver's plan runs as one
//! pass over the output: the convolution writes it (its alpha and beta never read), then bias and the activation
//! apply in place. Batch normalization runs with the activation inside MIOpen's fused kernels (`bn_fused.rs`).
//! Nothing is allocated.

use crate::activation::{Activation, activation, activation_forward};
use crate::bn_fused::{self, Bwd, Fwd};
use crate::conv::algo::{Buffers, Dir as ConvDir, Problem as AlgoProblem, add_tensor};
use crate::conv::api::{Op as ConvOp, buffers as conv_buffers, problem as conv_problem};
use crate::conv::ck::{self, Fused};
use crate::conv::ck_grouped::{self, AlphaBeta};
use crate::conv::view::View;
use crate::conv::{ConvDesc, conv};
use crate::entry::{BAD_PARM, R, Status, check, deref, status};
use crate::find::{Container, FindBuffers, FindOptions, Problem, RunArgs, Solution, arg};
use crate::handle::{Handle, handle};
use crate::object::{self, Kind};
use crate::ops_find::Operator;
use crate::solvers::ids as solver;
use crate::tensor::{TensorDesc, packed_strides, tensor};
use std::collections::HashMap;
use std::ffi::{c_int, c_void};
use zlocm_dnn_sys::miopenActivationMode_t::*;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenProblemDirection_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_dnn_sys::miopenTensorArgumentId_t::*;
use zlocm_dnn_sys::*;

/// MIOpen's fusion solvers zlocm implements, by registry id (`projects/miopen/src/solver.cpp`).
pub mod fused {
    pub const WINOGRAD_RXS_F2X3_G1: u64 = 131;
    pub const BN_INFERENCE: u64 = super::solver::BN_INFERENCE_ACTIVATION_FUSED;
    pub const BN_TRAINING: u64 = super::solver::BN_TRAINING_ACTIVATION_FUSED;
    pub const BN_BACKWARD: u64 = super::solver::BN_BACKWARD_ACTIVATION_FUSED;
    pub const CK_BIAS_RES_ADD_ACTIV: u64 = 152;
    pub const CK_GRP_BIAS_ACTIV: u64 = 182;
    pub const CK_GRP_ACTIV: u64 = 183;
}

/// An operator of a plan, with what it was created with.
#[derive(Clone, Debug, PartialEq)]
pub enum FusionOp {
    ConvForward {
        conv: ConvDesc,
        w: TensorDesc,
    },
    ActivForward {
        mode: u32,
    },
    ActivBackward {
        mode: u32,
    },
    BiasForward {
        bias: TensorDesc,
    },
    BnInference {
        mode: u32,
        param: TensorDesc,
    },
    BnForward {
        mode: u32,
        running: bool,
    },
    BnBackward {
        mode: u32,
    },
    /// `y = x + alpha * z` (`miopenConvolutionBiasActivationForward`'s z).
    ScaleAdd {
        z: TensorDesc,
    },
}

impl FusionOp {
    /// The operator's output descriptor for input `input`.
    pub(crate) fn output(&self, input: &TensorDesc) -> R<TensorDesc> {
        match self {
            FusionOp::ConvForward { conv, w } => conv.output(input, w),
            FusionOp::ScaleAdd { z } => Ok(z.clone()),
            _ => Ok(input.clone()),
        }
    }

    fn activ_mode(&self) -> Option<u32> {
        match self {
            FusionOp::ActivForward { mode } => Some(*mode),
            _ => None,
        }
    }
}

/// An operator descriptor (`miopenFusionOpDescriptor_t`): its position in its plan and the operator.
pub struct OpDesc {
    pub idx: usize,
    pub op: FusionOp,
}

impl Kind for OpDesc {
    const TAG: u64 = 0x7a6c_6f63_6d66_6f64;
}

/// A fusion plan: the input's descriptor, the operators (descriptors the plan owns), the output's descriptor after
/// the last, the fusion solver it compiled to, and the convolution algorithm set with
/// `miopenFusionPlanConvolutionSetAlgo` (which selects no solver, as in MIOpen).
pub struct Plan {
    pub input: TensorDesc,
    pub output: TensorDesc,
    pub ops: Vec<*mut OpDesc>,
    pub solver: Option<u64>,
    pub algo: Option<u32>,
}

impl Kind for Plan {
    const TAG: u64 = 0x7a6c_6f63_6d66_706c;
}

impl Drop for Plan {
    fn drop(&mut self) {
        for &p in &self.ops {
            let _ = object::destroy::<OpDesc, _>(p);
        }
    }
}

/// Whether `MIOPEN_<name>` is set to a false value (MIOpen's `env::disabled`).
fn env_disabled(name: &str) -> bool {
    std::env::var(name)
        .is_ok_and(|v| matches!(v.to_ascii_lowercase().as_str(), "0" | "disable" | "disabled" | "no" | "off" | "false"))
}

/// The dimension orders of the layouts a convolution problem tries in turn (`HeuristicUpdateLayouts`): NCHW, NHWC,
/// CHWN, NCDHW, NDHWC.
const LAYOUTS: [(&str, &[usize]); 5] = [
    ("NCHW", &[0, 1, 2, 3]),
    ("NHWC", &[0, 2, 3, 1]),
    ("CHWN", &[1, 2, 3, 0]),
    ("NCDHW", &[0, 1, 2, 3, 4]),
    ("NDHWC", &[0, 2, 3, 4, 1]),
];

/// MIOpen's `IsPossibleLayout4D5D`: the strides in the order of `order` do not increase (those of dimensions of
/// length 1 skipped unless `strict`).
pub(crate) fn possible_layout(t: &TensorDesc, order: &[usize], strict: bool) -> bool {
    if t.vector != 1 || !matches!(t.lens.len(), 4 | 5) || order.len() != t.lens.len() {
        return false;
    }
    let s: Vec<usize> = order.iter().filter(|&&d| strict || t.lens[d] != 1).map(|&d| t.strides[d]).collect();
    s.windows(2).all(|w| w[0] >= w[1])
}

/// A tensor's own layout string (`GetLayout_str`): its dimensions by decreasing stride (then length), stably.
pub(crate) fn layout_str(t: &TensorDesc) -> String {
    let names = if t.lens.len() == 5 { "NCDHW" } else { "NCHW" };
    if t.vector != 1 || !matches!(t.lens.len(), 4 | 5) {
        return "UNKNOWN".into();
    }
    let mut p: Vec<usize> = (0..t.lens.len()).collect();
    p.sort_by(|&a, &b| (t.strides[b], t.lens[b]).cmp(&(t.strides[a], t.lens[a])));
    p.iter().map(|&i| names.as_bytes()[i] as char).collect()
}

/// The layout a convolution problem gives its three tensors: the first of `LAYOUTS` all three can have (strictly,
/// then ignoring dimensions of length 1), else each its own (`conv::ProblemDescription::HeuristicUpdateLayouts`).
fn problem_layouts(ts: [&TensorDesc; 3]) -> [String; 3] {
    for strict in [true, false] {
        for (name, order) in LAYOUTS {
            if ts.iter().all(|t| possible_layout(t, order, strict)) {
                return [name.into(), name.into(), name.into()];
            }
        }
    }
    ts.map(layout_str)
}

/// The convolution problem of a plan's first operator: x, w, y and the convolution.
struct ConvProblem<'a> {
    x: &'a TensorDesc,
    w: &'a TensorDesc,
    y: TensorDesc,
    conv: &'a ConvDesc,
    layouts: [String; 3],
}

impl ConvProblem<'_> {
    fn all(&self, f: impl Fn(&TensorDesc) -> bool) -> bool {
        f(self.x) && f(self.w) && f(&self.y)
    }

    fn layout(&self, a: &str, b: &str) -> bool {
        self.layouts.iter().all(|l| l == a || l == b) && self.layouts.iter().all(|l| l == &self.layouts[0])
    }

    /// Whether NHWC (NDHWC) is the problem's layout (`IsLayoutNHWC`).
    fn nhwc(&self) -> bool {
        self.layout("NHWC", "NDHWC") && self.layouts[0] == if self.x.lens.len() == 4 { "NHWC" } else { "NDHWC" }
    }

    /// Whether NCHW (NCDHW) is the problem's layout (`IsLayoutDefault`).
    fn default_layout(&self) -> bool {
        self.layout("NCHW", "NCDHW") && self.layouts[0] == if self.x.lens.len() == 4 { "NCHW" } else { "NCDHW" }
    }

    /// The checks every CK fusion solver makes first: not cast, not deterministic, packed, dimensions that fit an
    /// int, one data type, 2 or 3 spatial dimensions.
    fn ck_common(&self) -> bool {
        let fits = |t: &TensorDesc| t.lens.iter().chain(&t.strides).all(|&v| v <= i32::MAX as usize);
        self.all(|t| t.cast.is_none())
            && !self.conv.is_deterministic()
            && self.all(TensorDesc::is_packed)
            && self.all(fits)
            && self.all(|t| t.dtype == self.x.dtype)
            && matches!(self.x.lens.len(), 4 | 5)
    }

    /// `ConvCKIgemmGrpFwdActivFused` (`Clamp`) and `ConvCKIgemmGrpFwdBiasActivFused` (`BiasClamp`) past their
    /// operator checks: an instance of the factory supports the problem (`CheckCKApplicability`).
    fn ck_grp(&self, ab: AlphaBeta) -> bool {
        matches!(self.x.dtype, miopenBFloat16 | miopenHalf | miopenFloat)
            && self.all(|t| t.dtype == self.x.dtype)
            && self.ck_common()
            && (self.nhwc() || self.default_layout())
            && self.ck_plan(ab).is_some()
    }

    /// The forward problem the CK fusion solvers pose (`GetConvProblem(0, Forward)`).
    fn forward(&self) -> AlgoProblem {
        AlgoProblem {
            dir: ConvDir::Fwd,
            x: self.x.clone(),
            w: self.w.clone(),
            y: self.y.clone(),
            conv: self.conv.clone(),
        }
    }

    /// What the instance a CK fusion solver selects computes ([`ck_grouped::fused`]).
    fn ck_plan(&self, ab: AlphaBeta) -> Option<ck_grouped::Plan> {
        ck_grouped::fused(&View::of(&self.forward()), ab).map(|(_, p)| p)
    }

    /// `ConvCKIgemmFwdBiasResAddActivFused` past its operator checks: `Err` for a data type its instances lack
    /// (MIOpen's `MIOPEN_THROW("Unsupported datatype")`), else whether an instance supports the problem.
    fn ck_res_add(&self) -> R<bool> {
        if !(self.ck_common() && self.nhwc()) {
            return Ok(false);
        }
        match self.x.dtype {
            miopenHalf | miopenFloat | miopenBFloat16 | miopenInt8 => {
                Ok(self.ck_plan(AlphaBeta::ScaleAddRelu).is_some())
            }
            _ => Err(miopenStatusUnknownError),
        }
    }

    /// `ConvBinWinogradRxSf2x3g1Fused` past its operator checks (`WinoCommonIsApplicable`, gfx950's branch,
    /// `IsShaderConstraintsMetV30`).
    fn winograd(&self) -> bool {
        let c = self.conv;
        if !(self.x.lens.len() == 4
            && self.all(|t| t.dtype == miopenFloat)
            && self.all(TensorDesc::is_packed)
            && self.all(|t| t.lens.iter().chain(&t.strides).all(|&v| v <= i32::MAX as usize))
            && self.default_layout()
            && c.mode != miopenConvolutionMode_t::miopenTranspose
            && matches!(c.strides[1], 1 | 2)
            && c.strides[0] == c.strides[1]
            && c.dilations.iter().all(|&d| d == 1)
            && self.all(|t| t.cast.is_none())
            && c.groups <= 1)
        {
            return false;
        }
        let [n, ch, h, w] = [self.x.lens[0], self.x.lens[1], self.x.lens[2], self.x.lens[3]].map(|v| v as f64);
        let [k, r, s] = [self.w.lens[0], self.w.lens[2], self.w.lens[3]].map(|v| v as f64);
        let [oh, ow] = [self.y.lens[2], self.y.lens[3]].map(|v| v as f64);
        let (ph, pw) = (f64::from(c.pads[0]), f64::from(c.pads[1]));
        let lim = |e: i32| 2f64.powi(e);
        [n, ch, h, w, k, s, r, oh, ow, pw, ph].iter().all(|&v| v < lim(16))
            && h * w < lim(29)
            && k * r * s < lim(28)
            && (ch + 1.0) * h * w < lim(30)
            && (ch + 1.0) * r * s < lim(22)
            && (k + 1.0) * oh * ow < lim(30)
    }

    /// The workspace a CK grouped solver asks for (`GetWorkspaceSizeLayoutTransformConv`): none for NHWC, else the
    /// three tensors packed, each padded to 256 bytes.
    fn ck_grp_workspace(&self) -> usize {
        if self.nhwc() {
            return 0;
        }
        [self.x, self.w, &self.y].iter().map(|t| (t.elements() * t.type_size()).next_multiple_of(256)).sum()
    }
}

impl Plan {
    pub fn new(input: TensorDesc) -> Self {
        Self { output: input.clone(), input, ops: Vec::new(), solver: None, algo: None }
    }

    pub(crate) fn op(&self, i: usize) -> &FusionOp {
        // SAFETY: the plan's operator descriptors live as long as the plan.
        &unsafe { &*self.ops[i].cast::<ObjView>() }.value.op
    }

    /// Appends `op` (its input the plan's output so far) and returns its descriptor.
    pub fn add(&mut self, op: FusionOp) -> R<*mut OpDesc> {
        let out = op.output(&self.output)?;
        let mut p = std::ptr::null_mut();
        object::create(Some(&mut p), OpDesc { idx: self.ops.len(), op })?;
        self.ops.push(p);
        self.output = out;
        self.solver = None;
        Ok(p)
    }

    /// The convolution problem when the plan starts with a convolution.
    fn conv_problem(&self) -> R<Option<ConvProblem<'_>>> {
        let Some(FusionOp::ConvForward { conv, w }) = self.ops.first().map(|_| self.op(0)) else { return Ok(None) };
        let y = conv.output(&self.input, w)?;
        let layouts = problem_layouts([&self.input, w, &y]);
        Ok(Some(ConvProblem { x: &self.input, w, y, conv, layouts }))
    }

    /// The fusion solvers that take the plan, in MIOpen's order (`GetAllFusionSolvers`).
    pub fn applicable(&self) -> R<Vec<u64>> {
        if self.ops.is_empty() {
            return Err(miopenStatusUnknownError);
        }
        let kinds: Vec<&FusionOp> = (0..self.ops.len()).map(|i| self.op(i)).collect();
        let mut out = Vec::new();
        let bn = |name: &str, first: fn(&FusionOp) -> bool, second: fn(&FusionOp) -> bool| {
            !env_disabled(name) && kinds.len() == 2 && first(kinds[0]) && second(kinds[1])
        };
        let activ = |o: &FusionOp| matches!(o, FusionOp::ActivForward { .. });
        if bn("MIOPEN_DEBUG_BN_FWDINFER_ACTIV_FUSED", |o| matches!(o, FusionOp::BnInference { .. }), activ) {
            out.push(fused::BN_INFERENCE);
        }
        if bn("MIOPEN_DEBUG_BN_FWDTRG_ACTIV_FUSED", |o| matches!(o, FusionOp::BnForward { .. }), activ) {
            out.push(fused::BN_TRAINING);
        }
        if bn(
            "MIOPEN_DEBUG_BN_BWDTRG_ACTIV_FUSED",
            |o| matches!(o, FusionOp::BnBackward { .. }),
            |o| matches!(o, FusionOp::ActivBackward { .. }),
        ) {
            out.push(fused::BN_BACKWARD);
        }
        let Some(cp) = self.conv_problem().ok().flatten() else { return Ok(out) };
        let mode = |i: usize| kinds.get(i).and_then(|o| o.activ_mode());
        let ck_activ = |i: usize| {
            mode(i).is_some_and(|m| {
                [miopenActivationRELU, miopenActivationCLIPPEDRELU, miopenActivationCLAMP].contains(&m)
            })
        };
        let bias = |i: usize| matches!(kinds.get(i), Some(FusionOp::BiasForward { .. }));
        if kinds.len() == 2
            && ck_activ(1)
            && !env_disabled("MIOPEN_DEBUG_CONV_CK_IGEMM_GRP_FWD_ACTIV")
            && cp.ck_grp(AlphaBeta::Clamp)
        {
            out.push(fused::CK_GRP_ACTIV);
        }
        if kinds.len() == 3
            && bias(1)
            && ck_activ(2)
            && !env_disabled("MIOPEN_DEBUG_CONV_CK_IGEMM_GRP_FWD_BIAS_ACTIV")
            && cp.ck_grp(AlphaBeta::BiasClamp)
        {
            out.push(fused::CK_GRP_BIAS_ACTIV);
        }
        if !env_disabled("MIOPEN_DEBUG_CONV_CK_IGEMM_FWD_BIAS_RES_ADD_ACTIV")
            && kinds.len() == 4
            && matches!(kinds[1], FusionOp::ScaleAdd { .. })
            && bias(2)
            && mode(3) == Some(miopenActivationRELU)
            && cp.ck_res_add()?
        {
            out.push(fused::CK_BIAS_RES_ADD_ACTIV);
        }
        let wino_activ = |i: usize| mode(i).is_none_or(|m| m == miopenActivationRELU || m == miopenActivationLEAKYRELU);
        if !env_disabled("MIOPEN_DEBUG_AMD_WINOGRAD_RXS_F2X3_G1")
            && kinds.len() <= 3
            && kinds.get(1).is_none_or(|o| bias(1) || o.activ_mode().is_some())
            && kinds.get(2).is_none_or(|o| o.activ_mode().is_some())
            && wino_activ(1)
            && wino_activ(2)
            && cp.winograd()
        {
            out.push(fused::WINOGRAD_RXS_F2X3_G1);
        }
        Ok(out)
    }

    /// The workspace each solver asks for (`GetWorkspaceSize`).
    pub(crate) fn solver_workspace(&self, id: u64) -> usize {
        match (id, self.conv_problem()) {
            (fused::CK_GRP_ACTIV | fused::CK_GRP_BIAS_ACTIV, Ok(Some(cp))) => cp.ck_grp_workspace(),
            _ => 0,
        }
    }

    /// The workspace `miopenFusionPlanGetWorkSpaceSize` reports (`GetWorkspaceSizeImmed`): the plan's convolution's
    /// `miopenConvolutionForwardGetWorkSpaceSize`, whatever the algorithm.
    pub fn workspace(&self, h: &mut Handle) -> R<usize> {
        match self.conv_problem()? {
            Some(cp) => Ok(conv_problem(ConvOp::Forward, cp.conv, cp.x, cp.w, &cp.y)?.max_workspace(h)),
            None => Ok(0),
        }
    }

    /// Compiles the plan to the solver MIOpen's immediate fallback picks: the Winograd one when it applies (the only
    /// one with a positive WTI), else the last applicable one (equal negative WTIs, which MIOpen's sort reverses).
    pub fn compile(&mut self) -> R {
        let v = self.applicable()?;
        let wino = v.contains(&fused::WINOGRAD_RXS_F2X3_G1);
        let chosen = if wino { Some(fused::WINOGRAD_RXS_F2X3_G1) } else { v.last().copied() };
        let chosen = chosen.ok_or(miopenStatusUnsupportedOp)?;
        if matches!(chosen, fused::BN_INFERENCE | fused::BN_TRAINING | fused::BN_BACKWARD) {
            bn_fused::builds(self.input.dtype)?;
        }
        self.solver = Some(chosen);
        Ok(())
    }
}

/// The layout of the boxes `object::create` makes (tag, then the value), to read a plan's operators.
#[repr(C)]
struct ObjView {
    _tag: u64,
    value: OpDesc,
}

/// Arguments of one operator (`miopenSetOpArgs*`): what MIOpen's fusion kernels read of them (a convolution's beta,
/// an activation's alpha and beta, activation backward's x and batch normalization's alpha and beta are not).
#[derive(Clone, Copy, Debug)]
pub enum OpArgs {
    Conv { alpha: f32, w: u64 },
    Activ { a: Activation },
    ActivBwd { a: Activation, y: u64 },
    Bias { b: u64 },
    BnInference { scale: u64, bias: u64, mean: u64, var: u64, eps: f64 },
    BnForward { rmean: u64, rvar: u64, smean: u64, sinv: u64, scale: u64, bias: u64, factor: f64, eps: f64 },
    BnBackward { x: u64, scale: u64, bias: u64, dscale: u64, dbias: u64, smean: u64, sinv: u64 },
    ScaleAdd { alpha: f32, z: u64 },
}

/// `miopenOperatorArgs_t`: each operator's arguments by its position.
#[derive(Default)]
pub struct OperatorArgs(pub HashMap<usize, OpArgs>);

impl Kind for OperatorArgs {
    const TAG: u64 = 0x7a6c_6f63_6d6f_7061;
}

/// The descriptor's position and operator.
fn op_desc<'a>(d: miopenFusionOpDescriptor_t) -> R<&'a OpDesc> {
    object::get::<OpDesc, _>(d)
}

fn plan<'a>(p: miopenFusionPlanDescriptor_t) -> R<&'a mut Plan> {
    object::get_mut::<Plan, _>(p)
}

fn same(a: &TensorDesc, b: &TensorDesc) -> bool {
    a.dtype == b.dtype && a.lens == b.lens && a.strides == b.strides
}

/// Runs a compiled plan from `input` to `output` with `args`, in workspace `ws` of `wss` bytes.
#[allow(clippy::too_many_arguments)]
pub fn execute(
    h: &mut Handle,
    p: &Plan,
    input: &TensorDesc,
    ip: u64,
    output: &TensorDesc,
    op: u64,
    args: &OperatorArgs,
    ws: u64,
    wss: usize,
) -> R {
    check(same(output, &p.output), "fusion: the output descriptors differ")?;
    check(same(input, &p.input), "fusion: the input descriptors differ")?;
    let solver = p.solver.ok_or(BAD_PARM)?;
    check(ip != 0 && op != 0, "fusion: null input or output")?;
    let get = |i: usize| args.0.get(&i).copied().ok_or(BAD_PARM);
    let activ = |i: usize| match get(i)? {
        OpArgs::Activ { a } => Ok((a, 0)),
        OpArgs::ActivBwd { a, y } => Ok((a, y)),
        _ => Err(BAD_PARM),
    };
    match (solver, p.op(0), get(0)?) {
        (
            fused::BN_INFERENCE,
            FusionOp::BnInference { mode, .. },
            OpArgs::BnInference { scale, bias, mean, var, eps },
        ) => {
            let (a, _) = activ(1)?;
            let b = Fwd { mode: *mode, x: input, xp: ip, yp: op, scale, bias, eps, act: &a };
            bn_fused::inference(h, &b, mean, var)
        }
        (
            fused::BN_TRAINING,
            FusionOp::BnForward { mode, running },
            OpArgs::BnForward { rmean, rvar, smean, sinv, scale, bias, factor, eps },
        ) => {
            let (a, _) = activ(1)?;
            let b = Fwd { mode: *mode, x: input, xp: ip, yp: op, scale, bias, eps, act: &a };
            let (rmean, rvar) = if *running { (rmean, rvar) } else { (0, 0) };
            bn_fused::training(h, &b, factor, rmean, rvar, smean, sinv)
        }
        (
            fused::BN_BACKWARD,
            FusionOp::BnBackward { mode },
            OpArgs::BnBackward { x, scale, bias, dscale, dbias, smean, sinv },
        ) => {
            // The plan's input is the gradient of the activation's output, its output the gradient of x.
            let (a, y) = activ(1)?;
            let b = Bwd { x: output, xp: x, yp: y, dyp: ip, dxp: op, scale, bias, dscale, dbias, smean, sinv, act: &a };
            bn_fused::backward(h, &b, *mode)
        }
        (fused::WINOGRAD_RXS_F2X3_G1, FusionOp::ConvForward { conv, w }, OpArgs::Conv { w: wp, .. })
            if crate::conv::asm::available() =>
        {
            check(wp != 0, "fusion: null filter")?;
            let pr = conv_problem(ConvOp::Forward, conv, input, w, output)?;
            let mut f = crate::conv::wino::Fused { bias: None, leaky: None };
            for i in 1..p.ops.len() {
                match (p.op(i), get(i)?) {
                    (FusionOp::BiasForward { .. }, OpArgs::Bias { b }) => {
                        check(b != 0, "fusion: null bias")?;
                        f.bias = Some(b);
                    }
                    (FusionOp::ActivForward { mode }, OpArgs::Activ { a }) => {
                        f.leaky = Some(if *mode == miopenActivationLEAKYRELU { a.alpha as f32 } else { 0.0 });
                    }
                    _ => return Err(BAD_PARM),
                }
            }
            let cus = crate::newop::compute_units(h)?;
            crate::conv::wino::run_fused(h, &pr, ip, wp, op, &f, cus)
        }
        (
            fused::CK_GRP_ACTIV | fused::CK_GRP_BIAS_ACTIV | fused::CK_BIAS_RES_ADD_ACTIV,
            FusionOp::ConvForward { .. },
            OpArgs::Conv { alpha, w: wp },
        ) => {
            check(wp != 0, "fusion: null filter")?;
            let cp = p.conv_problem()?.ok_or(BAD_PARM)?;
            ck_fused(
                h,
                p,
                &cp,
                solver,
                args,
                alpha,
                conv_buffers(ConvOp::Forward, false, ip, wp, op, ws as *mut c_void, wss),
            )
        }
        (_, FusionOp::ConvForward { conv, w }, OpArgs::Conv { w: wp, .. }) => {
            check(wp != 0, "fusion: null filter")?;
            // The Winograd kernel (assembly, run as the convolution, bias and activation) reads neither the
            // convolution's alpha nor its beta.
            let pr = conv_problem(ConvOp::Forward, conv, input, w, output)?;
            let b = conv_buffers(ConvOp::Forward, false, ip, wp, op, ws as *mut c_void, wss);
            let algos = pr.candidates(h, None, b.ws_size);
            pr.run(h, &algos, b, 1.0, 0.0)?;
            for i in 1..p.ops.len() {
                match (p.op(i), get(i)?) {
                    (FusionOp::BiasForward { bias }, OpArgs::Bias { b }) => {
                        check(b != 0, "fusion: null bias")?;
                        let mut lens = vec![1; output.lens.len()];
                        lens[1] = output.lens[1];
                        let bd = TensorDesc {
                            dtype: bias.dtype,
                            strides: packed_strides(&lens, 1),
                            lens,
                            layout: None,
                            vector: 1,
                            cast: None,
                        };
                        add_tensor(h, 1.0, &bd, b, 1.0, output, op)?;
                    }
                    (FusionOp::ActivForward { mode }, OpArgs::Activ { a }) => {
                        let a = Activation { mode: *mode, ..a };
                        activation_forward(h, &a, 1.0, output, op, 0.0, output, op)?;
                    }
                    _ => return Err(BAD_PARM),
                }
            }
            Ok(())
        }
        _ => Err(BAD_PARM),
    }
}

/// The bounds of the clamp the CK fusion solvers make of an activation (`GetOutElementOp`): RELU `[0, the data
/// type's largest value]` (`ck::NumericLimits`: half 65504, float's largest; bfloat16, an unsigned short to CK,
/// 65535), CLIPPEDRELU `[0, alpha]`, CLAMP `[alpha, beta]`; another mode is `miopenStatusInternalError`.
pub(crate) fn clamp_bounds(a: &Activation, dtype: u32) -> R<(f32, f32)> {
    match a.mode {
        miopenActivationRELU => Ok((
            0.0,
            match dtype {
                miopenHalf => 65504.0,
                miopenBFloat16 => 65535.0,
                _ => f32::MAX,
            },
        )),
        miopenActivationCLIPPEDRELU => Ok((0.0, a.alpha as f32)),
        miopenActivationCLAMP => Ok((a.alpha as f32, a.beta as f32)),
        _ => Err(miopenStatusInternalError),
    }
}

/// Runs CK fusion solver `solver` on the plan's convolution: the instance it selects with its output operation
/// (the convolution's `alpha` read by the residual-add one only). The port reads NCHW tensors in place, so it needs
/// no workspace: MIOpen transposes them into one, fails without it (`ValidateWorkspacePointer`, so
/// `miopenExecuteFusionPlan` cannot run such a plan) and overruns one of the size `miopenFusionPlanGetWorkSpaceSize`
/// reports (the convolution's, not the transposes'), a deliberate deviation. A null z is read as zeros (MIOpen
/// hands the null pointer to the kernel).
fn ck_fused(h: &mut Handle, p: &Plan, cp: &ConvProblem, solver: u64, args: &OperatorArgs, alpha: f32, b: Buffers) -> R {
    let get = |i: usize| args.0.get(&i).copied().ok_or(BAD_PARM);
    let bias = |i: usize| match get(i)? {
        OpArgs::Bias { b } if b != 0 => Ok(b),
        OpArgs::Bias { .. } => Err(miopenStatusBadParm),
        _ => Err(BAD_PARM),
    };
    let bounds = |i: usize| match (p.op(i), get(i)?) {
        (FusionOp::ActivForward { mode }, OpArgs::Activ { a }) => {
            clamp_bounds(&Activation { mode: *mode, ..a }, cp.x.dtype)
        }
        _ => Err(BAD_PARM),
    };
    let (ab, f) = match solver {
        fused::CK_GRP_ACTIV => {
            let (lo, hi) = bounds(1)?;
            (AlphaBeta::Clamp, Fused::Clamp { lo, hi })
        }
        fused::CK_GRP_BIAS_ACTIV => {
            let (lo, hi) = bounds(2)?;
            (AlphaBeta::BiasClamp, Fused::BiasClamp { bias: bias(1)?, lo, hi })
        }
        _ => {
            let OpArgs::ScaleAdd { alpha: alpha2, z } = get(1)? else { return Err(BAD_PARM) };
            (AlphaBeta::ScaleAddRelu, Fused::ScaleAddRelu { alpha1: alpha, alpha2, z, bias: bias(2)? })
        }
    };
    let plan = cp.ck_plan(ab).ok_or(miopenStatusInternalError)?;
    ck::run_fused(h, &cp.forward(), b, plan, f)
}

pub fn miopenCreateFusionPlan(
    out: Option<&mut miopenFusionPlanDescriptor_t>,
    _dir: miopenFusionDirection_t::Type,
    input: miopenTensorDescriptor_t,
) -> Status {
    status((|| object::create(out, Plan::new(tensor(input)?.clone())))())
}

pub fn miopenDestroyFusionPlan(p: miopenFusionPlanDescriptor_t) -> Status {
    status(object::destroy::<Plan, _>(p))
}

pub fn miopenCompileFusionPlan(h: miopenHandle_t, p: miopenFusionPlanDescriptor_t) -> Status {
    status((|| {
        let hd = handle(h)?;
        crate::fusion_db::compile(hd, plan(p)?)
    })())
}

pub fn miopenFusionPlanGetOp(
    p: miopenFusionPlanDescriptor_t,
    idx: c_int,
    out: Option<&mut miopenFusionOpDescriptor_t>,
) -> Status {
    status((|| {
        let pl = plan(p)?;
        let out = deref(out)?;
        let i = usize::try_from(idx).map_err(|_| BAD_PARM)?;
        *out = pl.ops.get(i).copied().ok_or(BAD_PARM)?.cast();
        Ok(())
    })())
}

pub fn miopenFusionPlanGetWorkSpaceSize(
    h: miopenHandle_t,
    p: miopenFusionPlanDescriptor_t,
    size: Option<&mut usize>,
    _algo: miopenConvFwdAlgorithm_t::Type,
) -> Status {
    status((|| {
        let size = deref(size)?;
        *size = plan(p)?.workspace(handle(h)?)?;
        Ok(())
    })())
}

/// MIOpen's list: direct and Winograd.
pub fn miopenFusionPlanConvolutionGetAlgo(
    p: miopenFusionPlanDescriptor_t,
    request: c_int,
    returned: Option<&mut c_int>,
    algos: *mut miopenConvFwdAlgorithm_t::Type,
) -> Status {
    use miopenConvFwdAlgorithm_t::*;
    status((|| {
        plan(p)?;
        let returned = deref(returned)?;
        let list = [miopenConvolutionFwdAlgoDirect, miopenConvolutionFwdAlgoWinograd];
        let n = request.clamp(0, list.len() as c_int);
        check(n == 0 || !algos.is_null(), "null algorithms")?;
        for (i, &a) in list.iter().take(n as usize).enumerate() {
            // SAFETY: room for `request` algorithms (the API's contract).
            unsafe { *algos.add(i) = a };
        }
        *returned = n;
        Ok(())
    })())
}

pub fn miopenFusionPlanConvolutionSetAlgo(
    p: miopenFusionPlanDescriptor_t,
    algo: miopenConvFwdAlgorithm_t::Type,
) -> Status {
    status(plan(p).map(|p| p.algo = Some(algo)))
}

fn add_op(
    p: miopenFusionPlanDescriptor_t,
    out: Option<&mut miopenFusionOpDescriptor_t>,
    op: impl FnOnce() -> R<FusionOp>,
) -> Status {
    status((|| {
        let out = deref(out)?;
        let pl = plan(p)?;
        *out = pl.add(op()?)?.cast();
        Ok(())
    })())
}

pub fn miopenCreateOpConvForward(
    p: miopenFusionPlanDescriptor_t,
    out: Option<&mut miopenFusionOpDescriptor_t>,
    c: miopenConvolutionDescriptor_t,
    w: miopenTensorDescriptor_t,
) -> Status {
    add_op(p, out, || Ok(FusionOp::ConvForward { conv: conv(c)?.clone(), w: tensor(w)?.clone() }))
}

pub fn miopenCreateOpActivationForward(
    p: miopenFusionPlanDescriptor_t,
    out: Option<&mut miopenFusionOpDescriptor_t>,
    mode: miopenActivationMode_t::Type,
) -> Status {
    add_op(p, out, || Ok(FusionOp::ActivForward { mode }))
}

pub fn miopenCreateOpActivationBackward(
    p: miopenFusionPlanDescriptor_t,
    out: Option<&mut miopenFusionOpDescriptor_t>,
    mode: miopenActivationMode_t::Type,
) -> Status {
    add_op(p, out, || Ok(FusionOp::ActivBackward { mode }))
}

pub fn miopenCreateOpBiasForward(
    p: miopenFusionPlanDescriptor_t,
    out: Option<&mut miopenFusionOpDescriptor_t>,
    b: miopenTensorDescriptor_t,
) -> Status {
    add_op(p, out, || Ok(FusionOp::BiasForward { bias: tensor(b)?.clone() }))
}

pub fn miopenCreateOpBatchNormInference(
    p: miopenFusionPlanDescriptor_t,
    out: Option<&mut miopenFusionOpDescriptor_t>,
    mode: miopenBatchNormMode_t::Type,
    param: miopenTensorDescriptor_t,
) -> Status {
    add_op(p, out, || Ok(FusionOp::BnInference { mode, param: tensor(param)?.clone() }))
}

pub fn miopenCreateOpBatchNormForward(
    p: miopenFusionPlanDescriptor_t,
    out: Option<&mut miopenFusionOpDescriptor_t>,
    mode: miopenBatchNormMode_t::Type,
    running: bool,
) -> Status {
    add_op(p, out, || Ok(FusionOp::BnForward { mode, running }))
}

pub fn miopenCreateOpBatchNormBackward(
    p: miopenFusionPlanDescriptor_t,
    out: Option<&mut miopenFusionOpDescriptor_t>,
    mode: miopenBatchNormMode_t::Type,
) -> Status {
    add_op(p, out, || Ok(FusionOp::BnBackward { mode }))
}

pub fn miopenCreateOperatorArgs(out: Option<&mut miopenOperatorArgs_t>) -> Status {
    status(object::create(out, OperatorArgs::default()))
}

pub fn miopenDestroyOperatorArgs(a: miopenOperatorArgs_t) -> Status {
    status(object::destroy::<OperatorArgs, _>(a))
}

/// Sets the arguments of operator `d` when it is of the kind `f` accepts (`miopenStatusBadParm` otherwise).
fn set_args(
    a: miopenOperatorArgs_t,
    d: miopenFusionOpDescriptor_t,
    f: impl FnOnce(&FusionOp) -> Option<OpArgs>,
) -> Status {
    status((|| {
        let args = object::get_mut::<OperatorArgs, _>(a)?;
        let d = op_desc(d)?;
        let v = f(&d.op).ok_or(BAD_PARM)?;
        args.0.insert(d.idx, v);
        Ok(())
    })())
}

/// A float scaling factor, `default` for null.
fn factor(p: *const c_void, default: f32) -> f32 {
    // SAFETY: a float, when not null (MIOpen reads the fusion factors as float).
    if p.is_null() { default } else { unsafe { *p.cast::<f32>() } }
}

pub fn miopenSetOpArgsConvForward(
    a: miopenOperatorArgs_t,
    d: miopenFusionOpDescriptor_t,
    alpha: *const c_void,
    _beta: *const c_void,
    w: *const c_void,
) -> Status {
    set_args(a, d, |op| {
        matches!(op, FusionOp::ConvForward { .. }).then(|| OpArgs::Conv { alpha: factor(alpha, 1.0), w: w as u64 })
    })
}

#[allow(clippy::too_many_arguments)]
pub fn miopenSetOpArgsActivForward(
    a: miopenOperatorArgs_t,
    d: miopenFusionOpDescriptor_t,
    _alpha: *const c_void,
    _beta: *const c_void,
    aa: f64,
    ab: f64,
    ag: f64,
) -> Status {
    set_args(a, d, |op| match op {
        FusionOp::ActivForward { mode } => {
            Some(OpArgs::Activ { a: Activation { mode: *mode, alpha: aa, beta: ab, gamma: ag } })
        }
        _ => None,
    })
}

#[allow(clippy::too_many_arguments)]
pub fn miopenSetOpArgsActivBackward(
    a: miopenOperatorArgs_t,
    d: miopenFusionOpDescriptor_t,
    _alpha: *const c_void,
    _beta: *const c_void,
    y: *const c_void,
    _reserved: *const c_void,
    aa: f64,
    ab: f64,
    ag: f64,
) -> Status {
    set_args(a, d, |op| match op {
        FusionOp::ActivBackward { mode } => {
            Some(OpArgs::ActivBwd { a: Activation { mode: *mode, alpha: aa, beta: ab, gamma: ag }, y: y as u64 })
        }
        _ => None,
    })
}

#[allow(clippy::too_many_arguments)]
pub fn miopenSetOpArgsBatchNormInference(
    a: miopenOperatorArgs_t,
    d: miopenFusionOpDescriptor_t,
    _alpha: *const c_void,
    _beta: *const c_void,
    scale: *const c_void,
    bias: *const c_void,
    mean: *const c_void,
    var: *const c_void,
    eps: f64,
) -> Status {
    set_args(a, d, |op| {
        matches!(op, FusionOp::BnInference { .. }).then(|| OpArgs::BnInference {
            scale: scale as u64,
            bias: bias as u64,
            mean: mean as u64,
            var: var as u64,
            eps,
        })
    })
}

#[allow(clippy::too_many_arguments)]
pub fn miopenSetOpArgsBatchNormForward(
    a: miopenOperatorArgs_t,
    d: miopenFusionOpDescriptor_t,
    _alpha: *const c_void,
    _beta: *const c_void,
    scale: *const c_void,
    bias: *const c_void,
    smean: *mut c_void,
    sinv: *mut c_void,
    rmean: *mut c_void,
    rvar: *mut c_void,
    factor: f64,
    eps: f64,
) -> Status {
    if let Ok(OpDesc { op: FusionOp::BnForward { running: true, .. }, .. }) = op_desc(d)
        && (rmean.is_null() || rvar.is_null())
    {
        return BAD_PARM;
    }
    set_args(a, d, |op| {
        matches!(op, FusionOp::BnForward { .. }).then(|| OpArgs::BnForward {
            rmean: rmean as u64,
            rvar: rvar as u64,
            smean: smean as u64,
            sinv: sinv as u64,
            scale: scale as u64,
            bias: bias as u64,
            factor,
            eps,
        })
    })
}

#[allow(clippy::too_many_arguments)]
pub fn miopenSetOpArgsBatchNormBackward(
    a: miopenOperatorArgs_t,
    d: miopenFusionOpDescriptor_t,
    _alpha: *const c_void,
    _beta: *const c_void,
    x: *const c_void,
    scale: *const c_void,
    bias: *const c_void,
    dscale: *mut c_void,
    dbias: *mut c_void,
    smean: *const c_void,
    sinv: *const c_void,
) -> Status {
    set_args(a, d, |op| {
        matches!(op, FusionOp::BnBackward { .. }).then(|| OpArgs::BnBackward {
            x: x as u64,
            scale: scale as u64,
            bias: bias as u64,
            dscale: dscale as u64,
            dbias: dbias as u64,
            smean: smean as u64,
            sinv: sinv as u64,
        })
    })
}

pub fn miopenSetOpArgsBiasForward(
    a: miopenOperatorArgs_t,
    d: miopenFusionOpDescriptor_t,
    _alpha: *const c_void,
    _beta: *const c_void,
    b: *const c_void,
) -> Status {
    set_args(a, d, |op| matches!(op, FusionOp::BiasForward { .. }).then_some(OpArgs::Bias { b: b as u64 }))
}

#[allow(clippy::too_many_arguments)]
pub fn miopenExecuteFusionPlan_v2(
    h: miopenHandle_t,
    p: miopenFusionPlanDescriptor_t,
    id: miopenTensorDescriptor_t,
    input: *const c_void,
    od: miopenTensorDescriptor_t,
    output: *mut c_void,
    args: miopenOperatorArgs_t,
    ws: *mut c_void,
    wss: usize,
) -> Status {
    if ws.is_null() && wss != 0 {
        return miopenStatusBadParm;
    }
    status((|| {
        let hd = handle(h)?;
        let pl = plan(p)?;
        let args = object::get::<OperatorArgs, _>(args)?;
        let (i, o) = (tensor(id)?, tensor(od)?);
        hd.timed(|hd| execute(hd, pl, i, input as u64, o, output as u64, args, ws as u64, wss))
    })())
}

#[allow(clippy::too_many_arguments)]
pub fn miopenExecuteFusionPlan(
    h: miopenHandle_t,
    p: miopenFusionPlanDescriptor_t,
    id: miopenTensorDescriptor_t,
    input: *const c_void,
    od: miopenTensorDescriptor_t,
    output: *mut c_void,
    args: miopenOperatorArgs_t,
) -> Status {
    miopenExecuteFusionPlan_v2(h, p, id, input, od, output, args, std::ptr::null_mut(), 0)
}

/// `y = activation(alpha1 * conv(x, w) + alpha2 * z + bias)` as MIOpen's `ConvBiasActivFusion`: a plan of
/// convolution, z, bias and activation (z's descriptor required, its buffer skipped when null); an activation other
/// than RELU is `miopenStatusNotImplemented`, and only `ConvCKIgemmFwdBiasResAddActivFused` (NHWC) takes the plan.
#[allow(clippy::too_many_arguments)]
pub fn miopenConvolutionBiasActivationForward(
    h: miopenHandle_t,
    alpha1: *const c_void,
    xd: miopenTensorDescriptor_t,
    x: *const c_void,
    wd: miopenTensorDescriptor_t,
    w: *const c_void,
    cd: miopenConvolutionDescriptor_t,
    algo: miopenConvFwdAlgorithm_t::Type,
    ws: *mut c_void,
    wss: usize,
    alpha2: *const c_void,
    zd: miopenTensorDescriptor_t,
    z: *const c_void,
    bd: miopenTensorDescriptor_t,
    bias: *const c_void,
    ad: miopenActivationDescriptor_t,
    yd: miopenTensorDescriptor_t,
    y: *mut c_void,
) -> Status {
    status((|| {
        let hd = handle(h)?;
        let wss = if ws.is_null() { 0 } else { wss };
        conv_bias_activation(
            hd,
            &ConvBiasActivation {
                alpha1: factor(alpha1, 1.0),
                x: (tensor(xd)?, x as u64),
                w: (tensor(wd)?, w as u64),
                conv: conv(cd)?,
                algo: Some(algo),
                z: Some((factor(alpha2, 1.0), tensor(zd)?, z as u64)),
                bias: (tensor(bd)?, bias as u64),
                act: *activation(ad)?,
                y: (tensor(yd)?, y as u64),
            },
            ws as u64,
            wss,
        )
    })())
}

/// The operands of `y = activation(alpha1 * conv(x, w) + alpha2 * z + bias)`: descriptors and buffers.
pub struct ConvBiasActivation<'a> {
    pub alpha1: f32,
    pub x: (&'a TensorDesc, u64),
    pub w: (&'a TensorDesc, u64),
    pub conv: &'a ConvDesc,
    pub algo: Option<u32>,
    /// `alpha2`, z's descriptor and buffer (the plan without z when `None`).
    pub z: Option<(f32, &'a TensorDesc, u64)>,
    pub bias: (&'a TensorDesc, u64),
    pub act: Activation,
    pub y: (&'a TensorDesc, u64),
}

/// Runs `y = activation(alpha1 * conv(x, w) + alpha2 * z + bias)` as MIOpen's `ConvBiasActivFusion`, with the
/// workspace `ws` of `wss` bytes.
pub fn conv_bias_activation(hd: &mut Handle, a: &ConvBiasActivation, ws: u64, wss: usize) -> R {
    if a.act.mode != miopenActivationRELU {
        return Err(miopenStatusNotImplemented);
    }
    let mut p = Plan::new(a.x.0.clone());
    p.algo = a.algo;
    let mut args = OperatorArgs::default();
    p.add(FusionOp::ConvForward { conv: a.conv.clone(), w: a.w.0.clone() })?;
    args.0.insert(0, OpArgs::Conv { alpha: a.alpha1, w: a.w.1 });
    if let Some((alpha2, zd, z)) = a.z {
        let i = p.ops.len();
        p.add(FusionOp::ScaleAdd { z: zd.clone() })?;
        args.0.insert(i, OpArgs::ScaleAdd { alpha: alpha2, z });
    }
    let i = p.ops.len();
    p.add(FusionOp::BiasForward { bias: a.bias.0.clone() })?;
    args.0.insert(i, OpArgs::Bias { b: a.bias.1 });
    let i = p.ops.len();
    p.add(FusionOp::ActivForward { mode: a.act.mode })?;
    args.0.insert(i, OpArgs::Activ { a: a.act });
    crate::fusion_db::compile(hd, &mut p)?;
    hd.timed(|hd| execute(hd, &p, a.x.0, a.x.1, a.y.0, a.y.1, &args, ws, wss))
}

/// The plan and arguments of a fused find 2.0 problem (`FusedProblem::AsFusionPlan`), with the buffers `buf` gives
/// for each argument id, and the input and output buffers. The plan is not compiled.
fn fused_plan(
    v: &[Problem],
    buf: &dyn Fn(u32, &TensorDesc) -> R<u64>,
    scalar: &dyn Fn(u32) -> R<f64>,
) -> R<(Plan, OperatorArgs, u64, u64)> {
    let first = v.first().ok_or(BAD_PARM)?;
    let last = v.last().ok_or(BAD_PARM)?;
    let input = first.tensor(first.input_id())?.clone();
    let mut p = Plan::new(input.clone());
    let mut args = OperatorArgs::default();
    for pr in v {
        let i = p.ops.len();
        let get = |id: u32| -> R<u64> { buf(id, pr.tensor(id)?) };
        let (op, a) = match (&pr.op, pr.dir) {
            (Operator::Conv(c), miopenProblemDirectionForward) => {
                let w = pr.tensor(miopenTensorConvolutionW)?.clone();
                (
                    FusionOp::ConvForward { conv: c.clone(), w },
                    OpArgs::Conv { alpha: 1.0, w: get(miopenTensorConvolutionW)? },
                )
            }
            (Operator::Activation(a), miopenProblemDirectionForward) => {
                (FusionOp::ActivForward { mode: a.mode }, OpArgs::Activ { a: *a })
            }
            (Operator::Activation(a), miopenProblemDirectionBackward) => {
                let y = buf(
                    miopenTensorActivationY,
                    pr.tensor(miopenTensorActivationY).or(pr.tensor(miopenTensorActivationX))?,
                )?;
                (FusionOp::ActivBackward { mode: a.mode }, OpArgs::ActivBwd { a: *a, y })
            }
            (Operator::Bias, miopenProblemDirectionForward) => (
                FusionOp::BiasForward { bias: pr.tensor(miopenTensorBias)?.clone() },
                OpArgs::Bias { b: get(miopenTensorBias)? },
            ),
            (Operator::Batchnorm { mode, running }, miopenProblemDirectionForward) => (
                FusionOp::BnForward { mode: *mode, running: *running },
                OpArgs::BnForward {
                    rmean: get(miopenTensorBatchnormRunningMean)?,
                    rvar: get(miopenTensorBatchnormRunningVariance)?,
                    smean: get(miopenTensorBatchnormSavedMean)?,
                    sinv: get(miopenTensorBatchnormSavedVariance)?,
                    scale: get(miopenTensorBatchnormScale)?,
                    bias: get(miopenTensorBatchnormBias)?,
                    factor: scalar(miopenScalarBatchnormExpAvgFactor)?,
                    eps: scalar(miopenScalarBatchnormEpsilon)?,
                },
            ),
            (Operator::Batchnorm { mode, .. }, miopenProblemDirectionBackward) => (
                FusionOp::BnBackward { mode: *mode },
                OpArgs::BnBackward {
                    x: get(miopenTensorBatchnormX)?,
                    scale: get(miopenTensorBatchnormScale)?,
                    bias: get(miopenTensorBatchnormBias)?,
                    dscale: get(miopenTensorBatchnormScaleDiff)?,
                    dbias: get(miopenTensorBatchnormBiasDiff)?,
                    smean: get(miopenTensorBatchnormSavedMean)?,
                    sinv: get(miopenTensorBatchnormSavedVariance)?,
                },
            ),
            (Operator::Batchnorm { mode, .. }, miopenProblemDirectionInference) => (
                FusionOp::BnInference { mode: *mode, param: pr.tensor(miopenTensorBatchnormEstimatedMean)?.clone() },
                OpArgs::BnInference {
                    scale: get(miopenTensorBatchnormScale)?,
                    bias: get(miopenTensorBatchnormBias)?,
                    mean: get(miopenTensorBatchnormEstimatedMean)?,
                    var: get(miopenTensorBatchnormEstimatedVariance)?,
                    eps: scalar(miopenScalarBatchnormEpsilon)?,
                },
            ),
            _ => return Err(miopenStatusUnsupportedOp),
        };
        p.add(op)?;
        args.0.insert(i, a);
    }
    let ip = buf(first.input_id(), &input)?;
    let op = buf(last.output_id(), last.tensor(last.output_id())?)?;
    Ok((p, args, ip, op))
}

/// The tensors of a fused problem, with ids, each once.
fn all_tensors(v: &[Problem]) -> Vec<(u32, &TensorDesc)> {
    let mut out: Vec<(u32, &TensorDesc)> = Vec::new();
    for p in v {
        for (id, d) in p.tensors.iter() {
            if !out.iter().any(|(i, _)| *i == id) {
                out.push((id, d));
            }
        }
    }
    out
}

/// A scalar argument (a double at a host address, MIOpen's convention), 0 for none.
fn read_scalar(p: u64) -> f64 {
    // SAFETY: a scalar argument's buffer is a host double (MIOpen reads it so).
    if p == 0 { 0.0 } else { unsafe { *(p as *const f64) } }
}

/// Find for fused problems (`FindFusion`): a solution for each applicable fusion solver within the workspace limit,
/// timed by one run of the plan; none when no solver applies.
pub fn find_fused(h: &mut Handle, v: &[Problem], o: &FindOptions, max: usize) -> R<Vec<Solution>> {
    let tensors = all_tensors(v);
    // Scalars are host doubles: the preallocated ones, else small placeholders (Find only times the plan).
    let scalar = |id: u32| Ok(o.tensors.get(&id).map_or(1e-5, |&p| read_scalar(p)));
    let (mut p, ..) = fused_plan(v, &|_, _| Ok(0), &scalar)?;
    let ids: Vec<u64> =
        p.applicable()?.into_iter().filter(|&id| p.solver_workspace(id) <= o.workspace_limit).take(max).collect();
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let bufs = FindBuffers::new(h, o, &tensors)?;
    let (_, args, ip, op) = fused_plan(v, &|id, _| Ok(bufs.get(id)), &scalar)?;
    p.compile()?;
    let workspace = p.workspace(h)?.min(o.workspace_limit);
    let ws = if workspace > 0 { Some(h.scratch(workspace)?) } else { None };
    let wsp = ws.as_ref().map_or(0, |s| s.ptr);
    let (input, output) = (p.input.clone(), p.output.clone());
    let time = h.measure(|h| execute(h, &p, &input, ip, &output, op, &args, wsp, workspace))?;
    Ok(ids
        .into_iter()
        .map(|solver| Solution::new(Container::Fused(v.to_vec()), solver, time, p.solver_workspace(solver)))
        .collect())
}

/// Runs a fused problem's solution of `solver` (any applicable one when it is not a fusion solver).
pub fn run_fused(h: &mut Handle, v: &[Problem], solver: u64, a: &RunArgs, ws: u64, wss: usize) -> R {
    let (mut p, args, ip, op) = fused_plan(
        v,
        &|id, _| {
            let pr = v.iter().find(|p| p.tensors.contains_key(&id)).ok_or(miopenStatusInvalidValue)?;
            arg(a, pr, id).map(|(_, p)| p)
        },
        &|id| Ok(read_scalar(a.get(&id).ok_or(miopenStatusInvalidValue)?.ptr)),
    )?;
    let applicable = p.applicable()?;
    if applicable.contains(&solver) {
        p.solver = Some(solver);
    } else {
        p.compile()?;
    }
    let (input, output) = (p.input.clone(), p.output.clone());
    h.timed(|h| execute(h, &p, &input, ip, &output, op, &args, ws, wss))
}
