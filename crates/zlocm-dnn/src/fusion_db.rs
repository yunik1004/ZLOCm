//! Compiling a fusion plan through MIOpen 7.2.4's fusion find modes and find-db (`FusionPlanDescriptor::Compile`,
//! `fusion.cpp:981-1105`): `MIOPEN_FIND_MODE_FUSION` (fast unless set; normal when `MIOPEN_FIND_ENFORCE` enforces
//! something), the plan's network configuration (`FusionDescription::MakeNetworkConfig`, also its find-db key), the
//! handle's fusion invoker, and the "fusion" find-db (`<base>.HIP.3_5_1_dabb6df2b9.fusion.ufdb.txt` in the user
//! database directory, `<base>.HIP.fusion.fdb.txt` in the system one).

use crate::activation::Activation;
use crate::conv::api::{Op as ConvOp, problem as conv_problem};
use crate::conv::finddb;
use crate::db::{self, FindDbData, Record, TextDb};
use crate::entry::R;
use crate::fusion::{FusionOp, OpArgs, OperatorArgs, Plan, execute};
use crate::handle::{Handle, Scratch};
use crate::solvers;
use crate::tensor::TensorDesc;
use zlocm_dnn_sys::miopenBatchNormMode_t::*;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;

/// `GetDataTypeName` (`problem_description_base.hpp:38-54`).
fn type_name(t: u32) -> String {
    match t {
        miopenFloat => "FP32".into(),
        miopenHalf => "FP16".into(),
        miopenInt8 => "INT8".into(),
        miopenInt32 => "INT32".into(),
        miopenBFloat16 => "BF16".into(),
        miopenDouble => "FP64".into(),
        miopenFloat8_fnuz => "FP8".into(),
        miopenBFloat8_fnuz => "BF8".into(),
        miopenInt64 => "INT64".into(),
        t => format!("Unknown({t})"),
    }
}

/// `TensorDescriptor::ToString`: the lengths, comma-separated.
fn lens(t: &TensorDesc) -> String {
    t.lens.iter().map(usize::to_string).collect::<Vec<_>>().join(", ")
}

/// `batchnorm::ProblemDescription::MakeNetworkConfig` (`batchnorm/problem_description.cpp:163-210`) of a fused batch
/// normalization (`FusionDescription::GetBnProblem`): x (and y, and dx) the operator's input; scale, bias, mean and
/// variance the parameter descriptor of inference and default (float) ones otherwise; no activation.
fn bn_config(dir: &str, mode: u32, x: &TensorDesc, param: Option<u32>, extra: &[bool]) -> R<String> {
    if x.lens.len() != 4 {
        return Err(miopenStatusBadParm);
    }
    let layout = crate::fusion::layout_str(x);
    let p = param.unwrap_or(miopenFloat);
    let mut s = format!("{}x1x{}x{}x{}", x.lens[1], x.lens[2], x.lens[3], x.lens[0]);
    s += &format!("x{layout}x{layout}");
    if dir == "Bwd" {
        s += &format!("x{layout}");
    }
    let (xt, pt) = (type_name(x.dtype), type_name(p));
    s += &format!("x{xt}x{xt}x{pt}x{pt}x{pt}x{pt}");
    if dir == "Bwd" {
        s += &format!("x{xt}");
    }
    let mix = matches!(x.dtype, miopenHalf | miopenBFloat16) && p == miopenFloat;
    s += &format!("x{}x{dir}", u8::from(mix));
    for &e in extra {
        s += &format!("x{}", u8::from(e));
    }
    let m = if mode == miopenBNPerActivation { 0 } else { 1 };
    Ok(s + &format!("x{m}x0"))
}

/// The plan's network configuration (`FusionDescription::MakeNetworkConfig`, the same as its find-db key): the input
/// and output lengths, each with "FP16" or "FP32", then each operator's configuration.
pub fn network_config(p: &Plan) -> R<String> {
    let half = |t: &TensorDesc| if t.dtype == miopenHalf { "FP16" } else { "FP32" };
    let mut s = format!("{}{}{}{}", lens(&p.input), half(&p.input), lens(&p.output), half(&p.output));
    let mut x = p.input.clone();
    for i in 0..p.ops.len() {
        let op = p.op(i);
        s += &match op {
            FusionOp::ConvForward { conv, w } => {
                let y = conv.output(&x, w)?;
                finddb::network_config(&conv_problem(ConvOp::Forward, conv, &x, w, &y)?)
            }
            FusionOp::BnInference { mode, param } => bn_config("Inf", *mode, &x, Some(param.dtype), &[])?,
            FusionOp::BnForward { mode, running } => bn_config("Trn", *mode, &x, None, &[true, *running])?,
            FusionOp::BnBackward { mode } => bn_config("Bwd", *mode, &x, None, &[true])?,
            FusionOp::BiasForward { .. } => "biasOn".into(),
            FusionOp::ScaleAdd { .. } => "tensorScaleAdd".into(),
            FusionOp::ActivForward { mode } => format!("ActivFwd{mode}"),
            FusionOp::ActivBackward { mode } => format!("ActivBwd{mode}"),
        };
        x = op.output(&x)?;
    }
    Ok(s)
}

/// `MIOPEN_FIND_MODE_FUSION` (`FindMode(Primitive::Fusion)`, `find_controls.cpp:259-268`), fast when unset.
fn find_mode() -> i32 {
    crate::conv::desc::find_mode_value("MIOPEN_FIND_MODE_FUSION", 2)
}

/// The algorithm name a fusion solver's find-db entries carry (`Id::GetAlgo(Forward)`: its registered algorithm,
/// direct when it has none).
fn algorithm(id: u64) -> String {
    finddb::algo_name(solvers::by_id(id).and_then(|e| e.algo).unwrap_or(1), crate::conv::algo::Dir::Fwd)
}

/// The user's "fusion" find-db, unless `MIOPEN_DEBUG_DISABLE_FIND_DB` is on.
fn user_db(h: &mut Handle) -> R<Option<TextDb>> {
    if crate::env::enabled("MIOPEN_DEBUG_DISABLE_FIND_DB") {
        return Ok(None);
    }
    Ok(Some(TextDb::open(db::user_find_db(&finddb::basename(h)?, "fusion"))))
}

/// `GetSolutions(FusionContext, ...)` (`fusion.cpp:922-975`): the "fusion" find-db record's entries of valid solver
/// ids (applicable or not), with their times.
fn db_solutions(h: &mut Handle, key: &str) -> R<Vec<(f32, u64)>> {
    let Some(user) = user_db(h)? else { return Ok(Vec::new()) };
    let r = match user.find(key) {
        Some(r) => Some(r),
        None => db::system_find_db(&finddb::basename(h)?, "fusion").and_then(|f| TextDb::open_read(f).find(key)),
    };
    let Some(r) = r else { return Ok(Vec::new()) };
    Ok(r.entries()
        .filter_map(|(name, values)| Some((FindDbData::parse(values)?.time, solvers::by_name(name)?.id)))
        .collect())
}

/// Buffers for timing a plan (`AllocateBuffersAndMakeFusionInvokeParams`, `fusion.cpp:135-332`): every argument of
/// every operator, the input and the output, and no workspace; activations get 0.5 for alpha, beta and gamma,
/// batch normalization epsilon 1e-5 and the average factor 0.99. An int8 z or bias gets 4 bytes an element, as the
/// residual-add instances read them as float (MIOpen sizes them by their descriptors).
struct Buffers {
    args: OperatorArgs,
    input: u64,
    output: u64,
    _owned: Vec<Scratch>,
}

impl Buffers {
    fn new(h: &mut Handle, p: &Plan) -> R<Self> {
        let mut owned = Vec::new();
        let mut alloc = |bytes: usize| -> R<u64> {
            let s = h.scratch(bytes)?;
            h.zero(s.ptr, bytes.max(1))?;
            let ptr = s.ptr;
            owned.push(s);
            Ok(ptr)
        };
        // `DeriveBNTensorDescriptor`: C (by H and W per activation), float for half and bfloat16 data.
        let bn = |x: &TensorDesc, mode: u32| {
            let n = if mode == miopenBNPerActivation { x.lens[1..].iter().product() } else { x.lens[1] };
            let elem =
                if matches!(x.dtype, miopenHalf | miopenBFloat16) { 4 } else { crate::tensor::type_size(x.dtype) };
            n * elem
        };
        let d_bytes = |t: &TensorDesc| if t.dtype == miopenInt8 { t.elements() * 4 } else { t.bytes() };
        let mut args = OperatorArgs::default();
        let mut x = p.input.clone();
        for i in 0..p.ops.len() {
            let op = p.op(i);
            let a = match op {
                FusionOp::ConvForward { w, .. } => OpArgs::Conv { alpha: 1.0, w: alloc(w.bytes())? },
                FusionOp::BiasForward { bias } => OpArgs::Bias { b: alloc(d_bytes(bias))? },
                FusionOp::ActivForward { mode } => {
                    OpArgs::Activ { a: Activation { mode: *mode, alpha: 0.5, beta: 0.5, gamma: 0.5 } }
                }
                FusionOp::ActivBackward { mode } => {
                    let a = Activation { mode: *mode, alpha: 0.5, beta: 0.5, gamma: 0.5 };
                    OpArgs::ActivBwd { a, y: alloc(x.bytes())? }
                }
                FusionOp::ScaleAdd { z } => OpArgs::ScaleAdd { alpha: 1.0, z: alloc(d_bytes(z))? },
                FusionOp::BnInference { param, .. } => OpArgs::BnInference {
                    scale: alloc(param.bytes())?,
                    bias: alloc(param.bytes())?,
                    mean: alloc(param.bytes())?,
                    var: alloc(param.bytes())?,
                    eps: 1e-5,
                },
                FusionOp::BnForward { mode, .. } => {
                    let n = bn(&x, *mode);
                    OpArgs::BnForward {
                        rmean: alloc(n)?,
                        rvar: alloc(n)?,
                        smean: alloc(n)?,
                        sinv: alloc(n)?,
                        scale: alloc(n)?,
                        bias: alloc(n)?,
                        factor: 0.99,
                        eps: 1e-5,
                    }
                }
                FusionOp::BnBackward { mode } => {
                    let n = bn(&x, *mode);
                    OpArgs::BnBackward {
                        x: alloc(x.bytes())?,
                        scale: alloc(n)?,
                        bias: alloc(n)?,
                        dscale: alloc(n)?,
                        dbias: alloc(n)?,
                        smean: alloc(n)?,
                        sinv: alloc(n)?,
                    }
                }
            };
            args.0.insert(i, a);
            x = op.output(&x)?;
        }
        let input = alloc(p.input.bytes())?;
        let output = alloc(p.output.bytes())?;
        Ok(Self { args, input, output, _owned: owned })
    }
}

/// Normal Find of a plan (`FindFusion`, through the user's "fusion" find-db): the record when every solver in it
/// is prepared on the handle, else each applicable solver timed in MIOpen's finder order (non-convolution, direct,
/// implicit GEMM, Winograd), the record stored unless a solver needing workspace was left out (the timing buffers
/// have none; `MIOPEN_FIND_CONV_INSUFFICIENT_WORKSPACE_ALLOW_FINDDB_UPDATE` stores it anyway). The solutions in the
/// record's order or the finders'.
fn find(h: &mut Handle, p: &mut Plan, config: &str) -> R<Vec<u64>> {
    let db = user_db(h)?;
    if let Some(db) = &db
        && let Some(r) = db.find(config)
        && !r.is_empty()
        && r.entries().all(|(name, _)| h.invokers.solvers.contains(&(config.to_owned(), name.to_owned())))
    {
        return Ok(r.entries().filter_map(|(name, _)| solvers::by_name(name).map(|e| e.id)).collect());
    }
    // `applicable` keeps `GetAllFusionSolvers`' order, which is the finders'.
    let order = p.applicable()?;
    let mut optimal = true;
    let mut found: Vec<(u64, f32)> = Vec::new();
    // `EvaluateInvokers` times nothing when `MIOPEN_DEVICE_ARCH` names a device.
    if crate::env::string("MIOPEN_DEVICE_ARCH").unwrap_or_default().is_empty() {
        let bufs = Buffers::new(h, p)?;
        let (input, output) = (p.input.clone(), p.output.clone());
        for id in order {
            if p.solver_workspace(id) > 0 {
                optimal &= crate::env::enabled("MIOPEN_FIND_CONV_INSUFFICIENT_WORKSPACE_ALLOW_FINDDB_UPDATE");
                continue;
            }
            p.solver = Some(id);
            let run = |h: &mut Handle| execute(h, p, &input, bufs.input, &output, bufs.output, &bufs.args, 0, 0);
            run(h)?;
            let time = h.measure(run)?;
            h.invokers.solvers.insert((config.to_owned(), finddb::solver_name(id)));
            found.push((id, time));
        }
    }
    if let Some(db) = db
        && optimal
        && !found.is_empty()
    {
        let mut r = Record::new(config);
        for &(id, time) in &found {
            r.set(&finddb::solver_name(id), FindDbData { time, workspace: 0, algorithm: algorithm(id) }.serialize());
        }
        db.store(&r);
    }
    Ok(found.into_iter().map(|(id, _)| id).collect())
}

/// `FusionPlanDescriptor::Compile` (`miopenCompileFusionPlan`, and the plan `miopenConvolutionBiasActivationForward`
/// makes): the solver found before for the plan's configuration on this handle; else in fast and hybrid fusion find
/// modes the fusion find-db's fastest entry, or with no entry (in fast mode only) the immediate fallback's choice
/// (`miopenStatusUnsupportedOp` when no solver applies); else normal Find, whose first solution compiles. A find-db
/// entry naming a solver that does not take the plan is `miopenStatusUnsupportedOp` (zlocm has no kernel for it).
pub fn compile(h: &mut Handle, p: &mut Plan) -> R {
    let applicable = p.applicable()?;
    let config = network_config(p)?;
    if let Some(&s) = h.invokers.fusion.get(&config) {
        p.solver = Some(s);
        return Ok(());
    }
    let enforced = (2..=5).contains(&finddb::env_enforce());
    let mode = find_mode();
    let (fast, hybrid) = (mode == 2 && !enforced, matches!(mode, 3 | 5 | 6 | 7) && !enforced);
    let mut sol = None;
    if fast || hybrid {
        let mut sols = db_solutions(h, &config)?;
        let fallback = sols.is_empty();
        if fallback {
            p.compile()?;
        }
        if !(hybrid && fallback) {
            sol = if fallback {
                p.solver
            } else {
                sols.sort_by(|a, b| finddb::time_cmp(a.0, b.0));
                Some(sols[0].1)
            };
        }
    }
    let chosen = match sol {
        Some(id) => {
            if !applicable.contains(&id) {
                return Err(miopenStatusUnsupportedOp);
            }
            h.invokers.solvers.insert((config.clone(), finddb::solver_name(id)));
            id
        }
        None => *find(h, p, &config)?.first().ok_or(miopenStatusUnsupportedOp)?,
    };
    p.solver = Some(chosen);
    h.invokers.fusion.insert(config, chosen);
    Ok(())
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-dnn/fusion_db.rs"]
mod tests;
