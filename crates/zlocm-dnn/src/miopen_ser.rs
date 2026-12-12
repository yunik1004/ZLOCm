//! MIOpen 7.2.4's own serialized solutions and execution plans, read as zlocm's: what a program saved with MIOpen
//! (`miopenSaveSolution`, `MIOPEN_ATTR_EXECUTION_PLAN_JSON_REPRESENTATION`) loads and runs here.
//!
//! Both are the MessagePack form of MIOpen's JSON (`nlohmann::json`'s `to_json` of `Solution` in `solution.cpp`,
//! `Problem` in `problem.cpp` and the descriptors', and of `ExecutionPlan` in `graphapi/execution_plan.hpp`). A
//! solution's AMD code objects (`kernels`, `binaries`) and tuning (`perf_cfg`) mean nothing on cuDNN and are
//! skipped. Its solver, a name of MIOpen's solver registry, becomes a solution of the same kind: a convolution
//! solver's MIOpen algorithm class (`find::class_solution_id`, the algorithm picked when it runs), the zlocm solver
//! of the other operators and fused problems. An execution plan's engine is one of MIOpen's two executors: a find
//! 2.0 solution (base64 in the plan) with the graph's tensor ids mapped to its arguments, or MIOpen's convolution,
//! bias, residual add and ReLU forward pattern.

use crate::activation::Activation;
use crate::conv::ConvDesc;
use crate::entry::{BAD_PARM, R, check};
use crate::find::{ANY_CLASS, Container, Problem, RunArg, RunArgs, Solution, class_solution_id, run_solution, solver};
use crate::fusion::{ConvBiasActivation, conv_bias_activation};
use crate::handle::handle;
use crate::mha::MhaDesc;
use crate::msgpack::{self, MALFORMED, Value};
use crate::ops_find::Operator;
use crate::softmax::Softmax;
use crate::tensor::TensorDesc;
use std::collections::BTreeMap;
use std::ffi::c_void;
use zlocm_dnn_sys::miopenConvAlgorithm_t::*;
use zlocm_dnn_sys::miopenConvolutionMode_t::*;
use zlocm_dnn_sys::miopenProblemDirection_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_dnn_sys::*;

/// `Solution::SerializationMetadata::Current()`.
pub const SOLUTION_VALIDATION: u64 = 0x1234_5678_9abc_def0;
pub const SOLUTION_VERSION: u64 = 1;

/// `ExecutionPlan::SerializationMetadata::current()`.
pub const PLAN_MAGIC: u64 = 0xa4c9_c159_7ed9_e1ac;
pub const PLAN_VERSION: u64 = 1;

/// The integers of an array.
fn ints<T: TryFrom<i128>>(v: &Value) -> R<Vec<T>> {
    v.array()?.iter().map(Value::as_).collect()
}

/// A `TensorDescriptor` (`lengths`, `strides`, `packed`, `type`); `packed` follows from the others.
fn tensor(v: &Value) -> R<TensorDesc> {
    let (lens, strides) = (ints::<usize>(v.at("lengths")?)?, ints::<usize>(v.at("strides")?)?);
    v.at("packed")?.boolean()?;
    TensorDesc::make(v.at("type")?.as_()?, None, lens, Some(strides))
}

/// A `ConvolutionDescriptor`. Its padding mode is MIOpen's default in all that MIOpen's API makes.
fn conv(v: &Value) -> R<ConvDesc> {
    let spatial: usize = v.at("spatialDim")?.as_()?;
    let pads: Vec<i32> = ints(v.at("pads")?)?;
    let mut c = ConvDesc::new(v.at("mode")?.as_()?, pads, ints(v.at("strides")?)?, ints(v.at("dilations")?)?)?;
    check(c.pads.len() == spatial, "spatial dimensions")?;
    check(v.at("paddingMode")?.as_::<u32>()? == miopenPaddingMode_t::miopenPaddingDefault, "padding mode")?;
    c.trans_pads = ints(v.at("transOutputPads")?)?;
    check(c.trans_pads.len() == spatial, "output padding")?;
    c.groups = v.at("groupCount")?.as_()?;
    check(c.groups >= 1, "group count")?;
    v.at("lowpQuant")?.float()?;
    c.fp16_alt = v.at("attribute")?.at("gfx90aFp16alt")?.at("value")?.as_()?;
    Ok(c)
}

/// The operator of a problem, by its index in MIOpen's `OperatorDescriptor` variant.
fn operator(primitive: i128, v: &Value) -> R<Operator> {
    Ok(match primitive {
        0 => Operator::Conv(conv(v)?),
        1 => {
            let p: Vec<f64> = v.at("params")?.array()?.iter().map(Value::float).collect::<R<_>>()?;
            let [alpha, beta, gamma] = p[..] else { return Err(MALFORMED) };
            Operator::Activation(Activation { mode: v.at("mode")?.as_()?, alpha, beta, gamma })
        }
        2 => Operator::Bias,
        3 => Operator::Softmax(Softmax {
            alpha: v.at("alpha")?.float()? as f32,
            beta: v.at("beta")?.float()? as f32,
            algorithm: v.at("algorithm")?.as_()?,
            mode: v.at("mode")?.as_()?,
        }),
        4 => Operator::Mha(MhaDesc { scale: v.at("scale")?.float()? as f32 }),
        5 => Operator::Batchnorm { mode: v.at("mode")?.as_()?, running: v.at("runningMeanVariance")?.boolean()? },
        // `VisitType` finds no alternative: MIOpen's "Invalid type index".
        _ => return Err(miopenStatusInternalError),
    })
}

/// A `Problem`: direction, tensors (an array of `[argument id, descriptor]`, as the JSON library writes a map of
/// non-string keys), primitive and operator.
fn problem(v: &Value) -> R<Problem> {
    let dir: u32 = v.at("direction")?.as_()?;
    let mut tensors = BTreeMap::new();
    for t in v.at("tensors")?.array()? {
        let [id, d] = t.array()? else { return Err(MALFORMED) };
        tensors.insert(id.as_()?, tensor(d)?);
    }
    let op = operator(v.at("primitive")?.int()?, v.at("operator")?)?;
    Ok(Problem { op, dir, tensors })
}

/// A `ProblemContainer`: a problem (type 0) or fused problems (type 1).
fn container(v: &Value) -> R<Container> {
    let value = v.at("value")?;
    Ok(match v.at("problem_type")?.int()? {
        0 => Container::Single(problem(value)?),
        1 => Container::Fused(value.at("problems")?.array()?.iter().map(problem).collect::<R<_>>()?),
        _ => return Err(miopenStatusInternalError),
    })
}

/// The MIOpen algorithm class of a convolution solver of MIOpen's registry, by its name (`SolverDbId`).
fn class_of(name: &str) -> u32 {
    let lower = name.to_ascii_lowercase();
    if lower == "fft" {
        miopenConvolutionAlgoFFT
    } else if lower.contains("wino") {
        miopenConvolutionAlgoWinograd
    } else if lower.starts_with("gemm") {
        miopenConvolutionAlgoGEMM
    } else if lower.contains("igemm") || lower.contains("implicitgemm") {
        miopenConvolutionAlgoImplicitGEMM
    } else if lower.starts_with("conv") {
        miopenConvolutionAlgoDirect
    } else {
        ANY_CLASS
    }
}

/// zlocm's solver id for MIOpen's solver `name` of the problem `c`.
fn solver_id(name: &str, c: &Container) -> u64 {
    match c {
        Container::Fused(_) => solver::FUSION,
        Container::Single(p) => match p.op {
            Operator::Conv(_) => class_solution_id(p.dir, class_of(name)),
            Operator::Activation(_) => solver::ACTIVATION,
            Operator::Bias => solver::BIAS,
            Operator::Batchnorm { .. } => solver::BATCHNORM,
            Operator::Softmax(_) => solver::SOFTMAX,
            Operator::Mha(_) if p.dir == miopenProblemDirectionForward => solver::MHA_FORWARD,
            Operator::Mha(_) => solver::MHA_BACKWARD,
        },
    }
}

/// A `Solution`. Statuses as MIOpen's `from_json`: `miopenStatusInvalidValue` for another validation number,
/// `miopenStatusVersionMismatch` for another version, `miopenStatusUnknownError` for missing or mistyped members.
fn solution(v: &Value) -> R<Solution> {
    let header = v.at("header")?;
    if header.at("validation")?.as_::<u64>()? != SOLUTION_VALIDATION {
        return Err(miopenStatusInvalidValue);
    }
    if header.at("version")?.as_::<u64>()? != SOLUTION_VERSION {
        return Err(miopenStatusVersionMismatch);
    }
    let time = v.at("time")?.float()? as f32;
    let workspace = v.at("workspace")?.as_()?;
    let name = v.at("solver")?.string()?;
    let problem = container(v.at("problem")?)?;
    if let Some(p) = v.member("perf_cfg") {
        p.string()?;
    }
    Ok(Solution { solver: solver_id(name, &problem), problem, time, workspace })
}

/// The solution of bytes MIOpen's `miopenSaveSolution` wrote: one MessagePack value and nothing after it
/// (`from_msgpack`'s strict reading).
pub fn load_solution(b: &[u8]) -> R<Solution> {
    let (v, rest) = msgpack::read(b)?;
    if !rest.is_empty() {
        return Err(MALFORMED);
    }
    solution(&v)
}

/// MIOpen's base64 (`base64Decode`): the standard alphabet, padded to a multiple of four.
fn base64(s: &str) -> Option<Vec<u8>> {
    const CHARS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let b = s.as_bytes();
    if b.is_empty() || !b.len().is_multiple_of(4) {
        return None;
    }
    let body = b.strip_suffix(b"==").or_else(|| b.strip_suffix(b"=")).unwrap_or(b);
    let mut out = Vec::with_capacity(b.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0);
    for &c in body {
        acc = (acc << 6) | CHARS.iter().position(|&x| x == c)? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

/// A tensor of the graph API (`graphapi::Tensor`): a `TensorDescriptor` with `id` and `is_virtual`.
fn graph_tensor(v: &Value) -> R<(i64, TensorDesc)> {
    v.at("is_virtual")?.boolean()?;
    Ok((v.at("id")?.as_()?, tensor(v)?))
}

/// One of MIOpen's two graph executors, the engine of an execution plan it serialized.
pub enum Executor {
    /// `GraphExecutorFind20`: a find 2.0 solution and the argument id of each graph tensor id.
    Find20 { solution: Solution, args: BTreeMap<i64, u32> },
    /// `ConvBiasResAddActivForwardExecutor`: `y = relu(alpha1 * conv(x, w) + alpha2 * z + bias)`.
    ConvBiasResAddActiv(Box<ConvBiasResAddActiv>),
}

/// The operands of MIOpen's convolution + bias + residual add + ReLU executor, tensors with their graph ids.
pub struct ConvBiasResAddActiv {
    x: (i64, TensorDesc),
    w: (i64, TensorDesc),
    conv: ConvDesc,
    z: (i64, TensorDesc),
    bias: (i64, TensorDesc),
    y: (i64, TensorDesc),
    alpha1: f32,
    alpha2: f32,
    activation_alpha: f32,
}

/// The graph API's `Convolution` (`spatial_dims`, `dilations`, `filter_dtrides` as MIOpen spells it,
/// `pre_paddings`, `post_paddings`, `comp_type`, `mode`), with the group count, as the executor makes its
/// `ConvolutionDescriptor`: the post paddings become the transposed output padding.
fn graph_conv(v: &Value, groups: i32) -> R<ConvDesc> {
    const COMP_TYPES: [&str; 9] = [
        "miopenHalf",
        "miopenFloat",
        "miopenInt32",
        "miopenInt8",
        "miopenBFloat16",
        "miopenDouble",
        "miopenFloat8",
        "miopenBFloat8",
        "miopenInt64",
    ];
    let spatial: usize = v.at("spatial_dims")?.as_()?;
    if !COMP_TYPES.contains(&v.at("comp_type")?.string()?) {
        return Err(MALFORMED);
    }
    let mode = match v.at("mode")?.string()? {
        "miopenConvolution" => miopenConvolution,
        "miopenTranspose" => miopenTranspose,
        "miopenGroupConv" => miopenGroupConv,
        "miopenDepthwise" => miopenDepthwise,
        _ => return Err(MALFORMED),
    };
    let pre: Vec<i32> = ints(v.at("pre_paddings")?)?;
    let mut c = ConvDesc::new(mode, pre, ints(v.at("filter_dtrides")?)?, ints(v.at("dilations")?)?)?;
    c.trans_pads = ints(v.at("post_paddings")?)?;
    check(c.pads.len() == spatial && c.trans_pads.len() == spatial, "spatial dimensions")?;
    check(groups >= 1, "group count")?;
    c.groups = groups;
    Ok(c)
}

/// The executor of an `Engine` (`executor`, `global_index`, `sm_count`). An executor name MIOpen does not know is
/// its map's `at` failing (`miopenStatusUnknownError`); a find 2.0 solution that does not load is
/// `miopenStatusInternalError`, MIOpen's "Failed to deserialize Solution".
pub fn engine(v: &Value) -> R<Executor> {
    let e = v.at("executor")?;
    v.at("global_index")?.as_::<i64>()?;
    v.at("sm_count")?.as_::<i32>()?;
    Ok(match e.at("name")?.string()? {
        "GraphExecutorFind20" => {
            let bytes = base64(e.at("solution")?.string()?).ok_or(miopenStatusInternalError)?;
            let solution = crate::find::load_any(&bytes).map_err(|_| miopenStatusInternalError)?;
            let mut args = BTreeMap::new();
            for pair in e.at("id_to_argument_map")?.array()? {
                let [id, arg] = pair.array()? else { return Err(MALFORMED) };
                args.insert(id.as_()?, arg.as_()?);
            }
            Executor::Find20 { solution, args }
        }
        "ConvBiasResAddActivForwardExecutor" => Executor::ConvBiasResAddActiv(Box::new(ConvBiasResAddActiv {
            x: graph_tensor(e.at("x_tensor")?)?,
            w: graph_tensor(e.at("w_tensor")?)?,
            conv: graph_conv(e.at("convolution")?, e.at("group_count")?.as_()?)?,
            z: graph_tensor(e.at("z_tensor")?)?,
            bias: graph_tensor(e.at("bias_tensor")?)?,
            y: graph_tensor(e.at("y_tensor")?)?,
            alpha1: e.at("alpha1")?.float()? as f32,
            alpha2: e.at("alpha2")?.float()? as f32,
            activation_alpha: e.at("activation_alpha")?.float()? as f32,
        })),
        _ => return Err(MALFORMED),
    })
}

impl Executor {
    /// The workspace the plan reports: the solution's, none for the fused pattern.
    pub fn workspace(&self) -> usize {
        match self {
            Self::Find20 { solution, .. } => solution.workspace,
            Self::ConvBiasResAddActiv(_) => 0,
        }
    }

    /// Runs the plan on the handle `h` with the graph tensors `ids` at `ptrs` and the workspace `ws` (allocated
    /// when null and the plan needs one).
    pub fn execute(&self, h: miopenHandle_t, ids: &[i64], ptrs: &[*mut c_void], ws: *mut c_void) -> R {
        let hd = handle(h)?;
        let mem: BTreeMap<i64, u64> = ids.iter().zip(ptrs).map(|(&i, &p)| (i, p as u64)).collect();
        match self {
            Self::Find20 { solution, args } => {
                let mut run = RunArgs::new();
                for (&id, &ptr) in &mem {
                    // MIOpen: "couldn't find a variant pack tensor id in the map".
                    let arg = *args.get(&id).ok_or(miopenStatusInternalError)?;
                    run.insert(arg, RunArg { desc: None, ptr });
                }
                let wss = solution.workspace;
                let scratch;
                let ws = if ws.is_null() && wss > 0 {
                    scratch = hd.scratch(wss)?;
                    scratch.ptr
                } else {
                    ws as u64
                };
                run_solution(hd, solution, &run, ws, if ws == 0 { 0 } else { wss })
            }
            Self::ConvBiasResAddActiv(e) => {
                let ConvBiasResAddActiv { x, w, conv, z, bias, y, alpha1, alpha2, activation_alpha } = &**e;
                let at = |t: &(i64, TensorDesc)| mem.get(&t.0).copied().ok_or(BAD_PARM);
                let a = ConvBiasActivation {
                    alpha1: *alpha1,
                    x: (&x.1, at(x)?),
                    w: (&w.1, at(w)?),
                    conv,
                    algo: Some(miopenConvFwdAlgorithm_t::miopenConvolutionFwdAlgoImplicitGEMM),
                    z: Some((*alpha2, &z.1, at(z)?)),
                    bias: (&bias.1, at(bias)?),
                    act: Activation {
                        mode: miopenActivationMode_t::miopenActivationRELU,
                        alpha: f64::from(*activation_alpha),
                        beta: 1.0,
                        gamma: 1.0,
                    },
                    y: (&y.1, at(y)?),
                };
                conv_bias_activation(hd, &a, 0, 0)
            }
        }
    }
}
