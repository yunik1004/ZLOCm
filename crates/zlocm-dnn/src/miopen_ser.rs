//! MIOpen 7.2.4's own serialized solutions and execution plans: what `miopenSaveSolution` writes and reads, and what
//! a program saved with MIOpen (`miopenSaveSolution`, `MIOPEN_ATTR_EXECUTION_PLAN_JSON_REPRESENTATION`) loads and
//! runs here.
//!
//! Both are the MessagePack form of MIOpen's JSON (`nlohmann::json`'s `to_json` of `Solution` in `solution.cpp`,
//! `Problem` in `problem.cpp` and the descriptors', and of `ExecutionPlan` in `graphapi/execution_plan.hpp`). A
//! solution's solver, a name of MIOpen's solver registry, keeps its registry id (`crate::solvers`): a convolution
//! solver runs as cuDNN's algorithm it stands for, else one of its MIOpen algorithm class picked when it runs. Its
//! tuning (`perf_cfg`) is kept and written again; its AMD kernels (`kernels`, `binaries`) are kept and not run, and,
//! as MIOpen's, a solution loaded with them does not save again. An execution plan's engine is one of MIOpen's two
//! executors: a find 2.0 solution (base64 in the plan) with the graph's tensor ids mapped to its arguments, or
//! MIOpen's convolution, bias, residual add and ReLU forward pattern.

use crate::activation::Activation;
use crate::conv::ConvDesc;
use crate::entry::{BAD_PARM, R, check};
use crate::find::{Container, Problem, RunArg, RunArgs, Solution, Tensors, run_solution};
use crate::fusion::{ConvBiasActivation, conv_bias_activation};
use crate::handle::handle;
use crate::mha::MhaDesc;
use crate::msgpack::{self, MALFORMED, Value};
use crate::ops_find::Operator;
use crate::softmax::Softmax;
use crate::solvers;
use crate::tensor::TensorDesc;
use std::collections::BTreeMap;
use std::ffi::c_void;
use zlocm_dnn_sys::miopenConvolutionMode_t::*;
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

/// A `ConvolutionDescriptor`. Its padding mode (MIOpen's API makes only the default; its JSON carries Same, Valid or
/// any number) changes nothing of a problem whose tensors are given: MIOpen 7.2.4 reads it unchecked and computes
/// with the pads as given, the mode deciding only output lengths it derives when a problem has none
/// (`projects/miopen/src/convolution.cpp:298-352`, `problem.cpp:863-875`) and the asymmetric padding some AMD solvers
/// refuse (`projects/miopen/src/include/miopen/conv/problem_description.hpp:251-258`).
fn conv(v: &Value) -> R<ConvDesc> {
    let spatial: usize = v.at("spatialDim")?.as_()?;
    let pads: Vec<i32> = ints(v.at("pads")?)?;
    let mut c = ConvDesc::new(v.at("mode")?.as_()?, pads, ints(v.at("strides")?)?, ints(v.at("dilations")?)?)?;
    check(c.pads.len() == spatial, "spatial dimensions")?;
    c.padding_mode = v.at("paddingMode")?.as_()?;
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
    let mut tensors = Tensors::default();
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

/// The id of MIOpen's solver `name` (`solver::Id(name)`, `projects/miopen/src/solver.cpp:172-177`): its registry
/// id, 0 (MIOpen's invalid id) for a name MIOpen 7.2.4 does not know.
fn solver_id(name: &str) -> u64 {
    solvers::by_name(name).map_or(0, |e| e.id)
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
    let perf_cfg = v.member("perf_cfg").map(|p| p.string().map(str::to_owned)).transpose()?;
    let mut kernels = Vec::new();
    // MIOpen reads `kernels` only with `binaries` (`solution.cpp:848-879`).
    if let Some(b) = v.member("binaries") {
        let programs: Vec<&[u8]> = b
            .array()?
            .iter()
            .map(|x| match x {
                Value::Bin(b) => Ok(&b[..]),
                _ => Err(MALFORMED),
            })
            .collect::<R<_>>()?;
        for k in v.at("kernels")?.array()? {
            let program: i32 = k.at("program")?.as_()?;
            let code = usize::try_from(program).ok().and_then(|i| programs.get(i)).ok_or(MALFORMED)?;
            kernels.push(Kernel {
                name: k.at("name")?.string()?.to_owned(),
                file: k.at("file")?.string()?.to_owned(),
                local_work_dims: ints(k.at("local_work_dims")?)?,
                global_work_dims: ints(k.at("global_work_dims")?)?,
                code: code.to_vec(),
            });
        }
    }
    let mut s = Solution::new(problem, solver_id(name), time, workspace);
    s.perf_cfg = perf_cfg;
    s.kernels = kernels;
    Ok(s)
}

/// A kernel of a solution MIOpen saved with its code object (`Solution::KernelInfo`).
#[derive(Clone, Debug, PartialEq)]
pub struct Kernel {
    pub name: String,
    pub file: String,
    pub local_work_dims: Vec<u64>,
    pub global_work_dims: Vec<u64>,
    /// The AMD code object of the kernel's program.
    pub code: Vec<u8>,
}

fn int_array<T: Copy + Into<i128>>(v: &[T]) -> Value {
    Value::Array(v.iter().map(|&x| Value::Int(x.into())).collect())
}

/// `to_json(TensorDescriptor)`.
fn tensor_json(t: &TensorDesc) -> Value {
    let lens: Vec<u64> = t.lens.iter().map(|&x| x as u64).collect();
    let strides: Vec<u64> = t.strides.iter().map(|&x| x as u64).collect();
    Value::map(vec![
        ("lengths", int_array(&lens)),
        ("strides", int_array(&strides)),
        ("packed", Value::Bool(t.is_packed())),
        ("type", Value::Int(t.dtype.into())),
    ])
}

/// `to_json` of a problem's operator descriptor, and its index in `OperatorDescriptor`.
fn operator_json(op: &Operator) -> (u32, Value) {
    let f32v = |x: f32| Value::Float(f64::from(x));
    match op {
        Operator::Conv(c) => (
            0,
            Value::map(vec![
                ("spatialDim", Value::Int(c.spatial() as i128)),
                ("mode", Value::Int(c.mode.into())),
                ("paddingMode", Value::Int(c.padding_mode.into())),
                ("pads", int_array(&c.pads)),
                ("strides", int_array(&c.strides)),
                ("dilations", int_array(&c.dilations)),
                ("transOutputPads", int_array(&c.trans_pads)),
                ("groupCount", Value::Int(c.groups.into())),
                ("lowpQuant", Value::Float(1.0)),
                (
                    "attribute",
                    Value::map(vec![("gfx90aFp16alt", Value::map(vec![("value", Value::Int(c.fp16_alt.into()))]))]),
                ),
            ]),
        ),
        Operator::Activation(a) => (
            1,
            Value::map(vec![
                ("mode", Value::Int(a.mode.into())),
                ("params", Value::Array(vec![Value::Float(a.alpha), Value::Float(a.beta), Value::Float(a.gamma)])),
            ]),
        ),
        // `nlohmann::json{}`: null.
        Operator::Bias => (2, Value::Nil),
        Operator::Softmax(s) => (
            3,
            Value::map(vec![
                ("alpha", f32v(s.alpha)),
                ("beta", f32v(s.beta)),
                ("algorithm", Value::Int(s.algorithm.into())),
                ("mode", Value::Int(s.mode.into())),
            ]),
        ),
        Operator::Mha(m) => (4, Value::map(vec![("scale", f32v(m.scale))])),
        Operator::Batchnorm { mode, running } => {
            (5, Value::map(vec![("mode", Value::Int((*mode).into())), ("runningMeanVariance", Value::Bool(*running))]))
        }
    }
}

/// `to_json(Problem)`: the tensors as `[id, descriptor]` pairs in the map's order.
fn problem_json(p: &Problem) -> Value {
    let tensors = p.tensors.iter().map(|(id, d)| Value::Array(vec![Value::Int(id.into()), tensor_json(d)])).collect();
    let (primitive, op) = operator_json(&p.op);
    Value::map(vec![
        ("direction", Value::Int(p.dir.into())),
        ("tensors", Value::Array(tensors)),
        ("primitive", Value::Int(primitive.into())),
        ("operator", op),
    ])
}

/// `to_json(ProblemContainer)`.
fn container_json(c: &Container) -> Value {
    match c {
        Container::Single(p) => Value::map(vec![("problem_type", Value::Int(0)), ("value", problem_json(p))]),
        Container::Fused(v) => Value::map(vec![
            ("problem_type", Value::Int(1)),
            ("value", Value::map(vec![("problems", Value::Array(v.iter().map(problem_json).collect()))])),
        ]),
    }
}

/// The bytes `miopenSaveSolution` writes: `to_msgpack` of `to_json(Solution)` (`solution.cpp:720-817`). The solver
/// is its registry name (`INVALID_SOLVER_ID_0` for id 0, `solver::Id::ToString`), `perf_cfg` is written when the
/// solution has one, and a solution with kernels is MIOpen's loaded one, which it refuses to save again
/// (`miopenStatusInvalidValue`, `solution.cpp:740-744`): its programs come from memory without their code object.
pub fn save_solution(s: &Solution) -> R<Vec<u8>> {
    if !s.kernels.is_empty() {
        return Err(miopenStatusInvalidValue);
    }
    let name = solvers::by_id(s.solver).map_or_else(|| format!("INVALID_SOLVER_ID_{}", s.solver), |e| e.name.into());
    let mut members = vec![
        (
            "header",
            Value::map(vec![
                ("validation", Value::Int(SOLUTION_VALIDATION.into())),
                ("version", Value::Int(SOLUTION_VERSION.into())),
            ]),
        ),
        ("time", Value::Float(f64::from(s.time))),
        ("workspace", Value::Int(s.workspace as i128)),
        ("solver", Value::Str(name)),
        ("problem", container_json(&s.problem)),
    ];
    if let Some(p) = &s.perf_cfg {
        members.push(("perf_cfg", Value::str(p)));
    }
    let mut out = Vec::new();
    Value::map(members).write_json(&mut out);
    Ok(out)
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
pub fn base64(s: &str) -> Option<Vec<u8>> {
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
    Find20 { solution: Box<Solution>, args: BTreeMap<i64, u32> },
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
            let solution = crate::find::load(&bytes).map_err(|_| miopenStatusInternalError)?;
            let mut args = BTreeMap::new();
            for pair in e.at("id_to_argument_map")?.array()? {
                let [id, arg] = pair.array()? else { return Err(MALFORMED) };
                args.insert(id.as_()?, arg.as_()?);
            }
            Executor::Find20 { solution: Box::new(solution), args }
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

    /// Runs the plan on the handle `h` with the graph tensors `ids` at `ptrs` and the workspace `ws`.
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
                // MIOpen hands the variant pack's workspace and the solution's size to `miopenRunSolution`
                // (graphapi/engine.cpp:140-147), allocating none: a null one where the solution needs one fails
                // ("Run Solution failed", a `MIOPEN_THROW_IF`: `miopenStatusUnknownError`) instead of reaching kernels.
                let wss = solution.workspace;
                if ws.is_null() && wss > 0 {
                    return Err(miopenStatusUnknownError);
                }
                run_solution(hd, solution, &run, ws as u64, wss)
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
