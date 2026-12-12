//! MIOpen's fusion plans, `miopenConvolutionBiasActivationForward`, and fused find 2.0 problems.
//!
//! A plan is a chain of operators run one after another on the handle's stream, each writing the next one's input
//! (a scratch tensor between two operators, the caller's output after the last): convolution forward (cuDNN or the
//! direct kernels), bias, activation, batch normalization inference and training. A plan of backward operators
//! (batch normalization backward, activation backward) runs in reverse order, as the gradient flows; batch
//! normalization backward followed by activation backward runs as MIOpen's fused kernel does, the activation's
//! input recomputed from the normalization.
//!
//! MIOpen compiles only the chains its fused kernels implement and returns `miopenStatusUnsupportedOp` for the
//! others; zlocm runs any chain whose tensors match.

use crate::activation::{Activation, activation, activation_backward, activation_forward};
use crate::batchnorm::{
    BnBackward, BnForward, bn_backward, bn_backward_activation, bn_forward_training, bn_inference, param_lens,
};
use crate::conv::algo::{self, add_tensor};
use crate::conv::api::{Op as ConvOp, buffers as conv_buffers, problem as conv_problem};
use crate::conv::{ConvDesc, conv};
use crate::entry::{BAD_PARM, R, Status, check, deref, status};
use crate::find::{Container, FindBuffers, FindOptions, Problem, RunArgs, Solution, arg, solver};
use crate::handle::{Handle, Scratch, handle};
use crate::kernels::copy_scaled;
use crate::object::{self, Kind};
use crate::ops_find::Operator;
use crate::tensor::{TensorDesc, packed_strides, tensor};
use std::collections::HashMap;
use std::ffi::{c_int, c_void};
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenProblemDirection_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_dnn_sys::miopenTensorArgumentId_t::*;
use zlocm_dnn_sys::*;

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
    fn backward(&self) -> bool {
        matches!(self, FusionOp::ActivBackward { .. } | FusionOp::BnBackward { .. })
    }

    /// The operator's output descriptor for input `input`.
    fn output(&self, input: &TensorDesc) -> R<TensorDesc> {
        match self {
            FusionOp::ConvForward { conv, w } => conv.output(input, w),
            FusionOp::ScaleAdd { z } => Ok(z.clone()),
            _ => Ok(input.clone()),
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
/// the last, whether compiled, and the convolution algorithm class chosen with `miopenFusionPlanConvolutionSetAlgo`.
pub struct Plan {
    pub input: TensorDesc,
    pub output: TensorDesc,
    pub ops: Vec<*mut OpDesc>,
    pub compiled: bool,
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

impl Plan {
    pub fn new(input: TensorDesc) -> Self {
        Self { output: input.clone(), input, ops: Vec::new(), compiled: false, algo: None }
    }

    fn op(&self, i: usize) -> &FusionOp {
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
        self.compiled = false;
        Ok(p)
    }

    /// The operators' input descriptors, in plan order.
    fn inputs(&self) -> R<Vec<TensorDesc>> {
        let mut v = Vec::with_capacity(self.ops.len());
        let mut cur = self.input.clone();
        for i in 0..self.ops.len() {
            v.push(cur.clone());
            cur = self.op(i).output(&cur)?;
        }
        Ok(v)
    }

    /// The workspace the plan's convolutions want: cuDNN's for its best algorithms (of the chosen class).
    pub fn workspace(&self, h: &mut Handle) -> R<usize> {
        let mut ws = 0;
        for (i, input) in self.inputs()?.iter().enumerate() {
            if let FusionOp::ConvForward { conv, w } = self.op(i) {
                let y = conv.output(input, w)?;
                let p = conv_problem(ConvOp::Forward, conv, input, w, &y)?;
                ws = ws.max(p.max_workspace(h));
            }
        }
        Ok(ws)
    }

    /// Checks the chain: operators present, their tensors matching, the data types supported.
    pub fn compile(&mut self) -> R {
        if self.ops.is_empty() {
            return Err(miopenStatusUnsupportedOp);
        }
        let backward = self.op(0).backward();
        for i in 0..self.ops.len() {
            if self.op(i).backward() != backward {
                return Err(miopenStatusUnsupportedOp);
            }
        }
        let inputs = self.inputs()?;
        for (i, input) in inputs.iter().enumerate() {
            match self.op(i) {
                FusionOp::ConvForward { w, .. } => {
                    check(w.dtype == input.dtype, "fusion: filter and input types differ")?;
                }
                FusionOp::BiasForward { bias } => {
                    check(bias.elements() == input.lens[1], "fusion: bias is not one per channel")?;
                }
                FusionOp::ScaleAdd { z } => check(z.lens == input.lens, "fusion: z differs from the output")?,
                FusionOp::BnInference { param, mode } => {
                    let want: usize = param_lens(input, *mode).iter().product();
                    check(param.elements() == want, "fusion: batch norm parameters")?;
                }
                _ => {}
            }
        }
        self.compiled = true;
        Ok(())
    }
}

/// The layout of the boxes `object::create` makes (tag, then the value), to read a plan's operators.
#[repr(C)]
struct ObjView {
    _tag: u64,
    value: OpDesc,
}

/// Arguments of one operator (`miopenSetOpArgs*`).
#[derive(Clone, Copy, Debug)]
pub enum OpArgs {
    Conv { alpha: f32, beta: f32, w: u64 },
    Activ { a: Activation },
    ActivBwd { a: Activation, y: u64, x: u64 },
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

/// A packed descriptor of `t`'s lengths and type.
fn packed(t: &TensorDesc) -> TensorDesc {
    TensorDesc { strides: packed_strides(&t.lens, 1), layout: None, vector: 1, cast: None, ..t.clone() }
}

/// The parameter descriptor batch normalization derives for `x` (float, or double for double data).
fn bn_param(x: &TensorDesc, mode: u32) -> TensorDesc {
    let lens = param_lens(x, mode);
    let dtype = if x.dtype == miopenDouble { miopenDouble } else { miopenFloat };
    TensorDesc { dtype, strides: packed_strides(&lens, 1), lens, layout: None, vector: 1, cast: None }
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
    check(p.compiled, "fusion: the plan is not compiled")?;
    check(ip != 0 && op != 0, "fusion: null input or output")?;
    let n = p.ops.len();
    let inputs = p.inputs()?;
    let get = |i: usize| args.0.get(&i).copied().ok_or(BAD_PARM);
    if p.op(0).backward() {
        return backward(h, p, &inputs, ip, op, &get);
    }
    // Forward: operator i reads `cur` and writes `out` (scratch between operators).
    let mut cur = (input.clone(), ip);
    let mut _hold: Option<Scratch> = None;
    for i in 0..n {
        let od = p.op(i).output(&cur.0)?;
        let (out_desc, out_ptr, scratch) = if i + 1 == n {
            (output.clone(), op, None)
        } else {
            let d = packed(&od);
            let s = h.scratch(d.bytes())?;
            let ptr = s.ptr;
            (d, ptr, Some(s))
        };
        let (x, xp) = (&cur.0, cur.1);
        match (p.op(i), get(i)?) {
            (FusionOp::ConvForward { conv, w }, OpArgs::Conv { alpha, beta, w: wp }) => {
                check(wp != 0, "fusion: null filter")?;
                let pr = conv_problem(ConvOp::Forward, conv, x, w, &out_desc)?;
                let b = conv_buffers(ConvOp::Forward, false, xp, wp, out_ptr, ws as *mut c_void, wss);
                let mut algos = pr.candidates(h, p.algo, b.ws_size);
                if p.algo.is_some() {
                    algos.retain(|&a| Some(algo::class(pr.dir, a)) == p.algo || a == algo::DIRECT);
                }
                pr.run(h, &algos, b, f64::from(alpha), f64::from(beta))?;
            }
            (FusionOp::BiasForward { bias }, OpArgs::Bias { b }) => {
                check(b != 0, "fusion: null bias")?;
                if out_ptr != xp {
                    copy_scaled(h, x, xp, &out_desc, out_ptr, 1.0, 0.0)?;
                }
                let mut lens = vec![1; out_desc.lens.len()];
                lens[1] = out_desc.lens[1];
                let bd = TensorDesc {
                    dtype: bias.dtype,
                    strides: packed_strides(&lens, 1),
                    lens,
                    layout: None,
                    vector: 1,
                    cast: None,
                };
                add_tensor(h, 1.0, &bd, b, 1.0, &out_desc, out_ptr)?;
            }
            (FusionOp::ScaleAdd { z }, OpArgs::ScaleAdd { alpha, z: zp }) => {
                if out_ptr != xp {
                    copy_scaled(h, x, xp, &out_desc, out_ptr, 1.0, 0.0)?;
                }
                if zp != 0 {
                    copy_scaled(h, z, zp, &out_desc, out_ptr, alpha, 1.0)?;
                }
            }
            (FusionOp::ActivForward { mode }, OpArgs::Activ { a }) => {
                let a = Activation { mode: *mode, ..a };
                activation_forward(h, &a, 1.0, x, xp, 0.0, &out_desc, out_ptr)?;
            }
            (FusionOp::BnInference { mode, param }, OpArgs::BnInference { scale, bias, mean, var, eps }) => {
                let b = BnForward { mode: *mode, x, xp, y: &out_desc, yp: out_ptr, param, scale, bias, eps };
                bn_inference(h, &b, mean, var)?;
            }
            (
                FusionOp::BnForward { mode, running },
                OpArgs::BnForward { rmean, rvar, smean, sinv, scale, bias, factor, eps },
            ) => {
                check(!running || (rmean != 0 && rvar != 0), "fusion: running statistics requested but null")?;
                let param = bn_param(x, *mode);
                let b = BnForward { mode: *mode, x, xp, y: &out_desc, yp: out_ptr, param: &param, scale, bias, eps };
                bn_forward_training(h, &b, factor, rmean, rvar, smean, sinv)?;
            }
            _ => return Err(BAD_PARM),
        }
        cur = (out_desc, out_ptr);
        _hold = scratch;
    }
    Ok(())
}

/// A backward plan: its input is the gradient of the last operator's output, its output the gradient of the first
/// operator's input.
fn backward(h: &mut Handle, p: &Plan, inputs: &[TensorDesc], ip: u64, op: u64, get: &dyn Fn(usize) -> R<OpArgs>) -> R {
    let n = p.ops.len();
    // Batch normalization backward then activation backward: MIOpen's fused kernel.
    if n == 2
        && let (FusionOp::BnBackward { mode }, FusionOp::ActivBackward { mode: am }) = (p.op(0), p.op(1))
        && let (OpArgs::BnBackward { x, scale, bias, dscale, dbias, smean, sinv }, OpArgs::ActivBwd { a, .. }) =
            (get(0)?, get(1)?)
    {
        let xd = &inputs[0];
        let param = bn_param(xd, *mode);
        let b = BnBackward {
            mode: *mode,
            x: xd,
            xp: x,
            dy: &p.output,
            dyp: ip,
            dx: &p.input,
            dxp: op,
            param: &param,
            scale,
            dscale,
            dbias,
            eps: 0.0,
            saved_mean: smean,
            saved_inv_var: sinv,
            alpha_data: 1.0,
            beta_data: 0.0,
            alpha_param: 1.0,
            beta_param: 0.0,
        };
        return bn_backward_activation(h, &b, bias, &Activation { mode: *am, ..a });
    }
    let mut cur = (p.output.clone(), ip);
    let mut _hold: Option<Scratch> = None;
    for i in (0..n).rev() {
        let d = &inputs[i];
        let (out_desc, out_ptr, scratch) = if i == 0 {
            (p.input.clone(), op, None)
        } else {
            let d = packed(d);
            let s = h.scratch(d.bytes())?;
            let ptr = s.ptr;
            (d, ptr, Some(s))
        };
        match (p.op(i), get(i)?) {
            (FusionOp::ActivBackward { mode }, OpArgs::ActivBwd { a, y, x }) => {
                let a = Activation { mode: *mode, ..a };
                check(y != 0 || x != 0, "fusion: activation backward without y or x")?;
                activation_backward(h, &a, 1.0, d, y, &cur.0, cur.1, d, x, 0.0, &out_desc, out_ptr)?;
            }
            (FusionOp::BnBackward { mode }, OpArgs::BnBackward { x, scale, dscale, dbias, smean, sinv, .. }) => {
                let param = bn_param(d, *mode);
                let b = BnBackward {
                    mode: *mode,
                    x: d,
                    xp: x,
                    dy: &cur.0,
                    dyp: cur.1,
                    dx: &out_desc,
                    dxp: out_ptr,
                    param: &param,
                    scale,
                    dscale,
                    dbias,
                    eps: 0.0,
                    saved_mean: smean,
                    saved_inv_var: sinv,
                    alpha_data: 1.0,
                    beta_data: 0.0,
                    alpha_param: 1.0,
                    beta_param: 0.0,
                };
                bn_backward(h, &b)?;
            }
            _ => return Err(BAD_PARM),
        }
        cur = (out_desc, out_ptr);
        _hold = scratch;
    }
    Ok(())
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
        handle(h)?;
        plan(p)?.compile()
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
    beta: *const c_void,
    w: *const c_void,
) -> Status {
    set_args(a, d, |op| {
        matches!(op, FusionOp::ConvForward { .. }).then(|| OpArgs::Conv {
            alpha: factor(alpha, 1.0),
            beta: factor(beta, 0.0),
            w: w as u64,
        })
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
            Some(OpArgs::ActivBwd { a: Activation { mode: *mode, alpha: aa, beta: ab, gamma: ag }, y: y as u64, x: 0 })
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

/// `y = activation(alpha1 * conv(x, w) + alpha2 * z + bias)` (z skipped when null), as a plan of convolution, z,
/// bias and activation with the activation descriptor's parameters. MIOpen accepts only ReLU; zlocm any mode.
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
        let z = if !z.is_null() && !zd.is_null() { Some((factor(alpha2, 1.0), tensor(zd)?, z as u64)) } else { None };
        let wss = if ws.is_null() { 0 } else { wss };
        conv_bias_activation(
            hd,
            &ConvBiasActivation {
                alpha1: factor(alpha1, 1.0),
                x: (tensor(xd)?, x as u64),
                w: (tensor(wd)?, w as u64),
                conv: conv(cd)?,
                algo: Some(algo),
                z,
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
    /// `alpha2`, z's descriptor and buffer.
    pub z: Option<(f32, &'a TensorDesc, u64)>,
    pub bias: (&'a TensorDesc, u64),
    pub act: Activation,
    pub y: (&'a TensorDesc, u64),
}

/// Runs `y = activation(alpha1 * conv(x, w) + alpha2 * z + bias)` as a fusion plan of convolution, z, bias and
/// activation, with the workspace `ws` of `wss` bytes.
pub fn conv_bias_activation(hd: &mut Handle, a: &ConvBiasActivation, ws: u64, wss: usize) -> R {
    let mut p = Plan::new(a.x.0.clone());
    p.algo = a.algo;
    let mut args = OperatorArgs::default();
    let i = p.ops.len();
    p.add(FusionOp::ConvForward { conv: a.conv.clone(), w: a.w.0.clone() })?;
    args.0.insert(i, OpArgs::Conv { alpha: a.alpha1, beta: 0.0, w: a.w.1 });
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
    p.compile()?;
    hd.timed(|hd| execute(hd, &p, a.x.0, a.x.1, a.y.0, a.y.1, &args, ws, wss))
}

/// The plan and arguments of a fused find 2.0 problem (or of a single activation, bias or batch normalization
/// problem, a chain of one), with the buffers `buf` gives for each argument id, and the input and output buffers.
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
                    OpArgs::Conv { alpha: 1.0, beta: 0.0, w: get(miopenTensorConvolutionW)? },
                )
            }
            (Operator::Activation(a), miopenProblemDirectionForward) => {
                (FusionOp::ActivForward { mode: a.mode }, OpArgs::Activ { a: *a })
            }
            (Operator::Activation(a), miopenProblemDirectionBackward) => (
                FusionOp::ActivBackward { mode: a.mode },
                OpArgs::ActivBwd { a: *a, y: get(miopenTensorActivationY)?, x: get(miopenTensorActivationX)? },
            ),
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
    p.compile()?;
    let ip = buf(first.input_id(), &input)?;
    let op = buf(last.output_id(), last.tensor(last.output_id())?)?;
    Ok((p, args, ip, op))
}

/// The tensors of a fused problem, with ids, each once.
fn all_tensors(v: &[Problem]) -> Vec<(u32, &TensorDesc)> {
    let mut out: Vec<(u32, &TensorDesc)> = Vec::new();
    for p in v {
        for (&id, d) in &p.tensors {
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

pub fn find_fused(h: &mut Handle, v: &[Problem], o: &FindOptions, max: usize) -> R<Vec<Solution>> {
    let tensors = all_tensors(v);
    let bufs = FindBuffers::new(h, o, &tensors)?;
    // Scalars are host doubles: the preallocated ones, else small placeholders (Find only times the plan).
    let (p, args, ip, op) =
        fused_plan(v, &|id, _| Ok(bufs.get(id)), &|id| Ok(o.tensors.get(&id).map_or(1e-5, |&p| read_scalar(p))))?;
    let workspace = p.workspace(h)?.min(o.workspace_limit);
    let ws = if workspace > 0 { Some(h.scratch(workspace)?) } else { None };
    let wsp = ws.as_ref().map_or(0, |s| s.ptr);
    let time = h.measure(|h| execute(h, &p, &p.input, ip, &p.output.clone(), op, &args, wsp, workspace))?;
    let s = Solution { problem: Container::Fused(v.to_vec()), solver: solver::FUSION, time, workspace };
    Ok(if max == 0 { vec![] } else { vec![s] })
}

pub fn run_fused(h: &mut Handle, v: &[Problem], a: &RunArgs, ws: u64, wss: usize) -> R {
    let (p, args, ip, op) = fused_plan(
        v,
        &|id, _| {
            let pr = v.iter().find(|p| p.tensors.contains_key(&id)).ok_or(miopenStatusInvalidValue)?;
            arg(a, pr, id).map(|(_, p)| p)
        },
        &|id| Ok(read_scalar(a.get(&id).ok_or(miopenStatusInvalidValue)?.ptr)),
    )?;
    let output = p.output.clone();
    h.timed(|h| execute(h, &p, &p.input, ip, &output, op, &args, ws, wss))
}
