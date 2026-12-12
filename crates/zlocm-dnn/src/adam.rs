//! MIOpen's fused Adam optimizers, as `kernels/new_adam.cu`: Adam and AdamW (amsgrad, maximize) and Hugging Face
//! Transformers' AdamW, in place or into separate outputs. Mixed precision applies when a gradient scale or a
//! found-inf flag is given: the gradient may then be of another type than the parameters (half or float), is
//! divided by the scale, and a set flag turns the step into a copy of the inputs. A device step counter, when given,
//! supplies the step (its value plus one) and is advanced unless the flag is set. Tensors are contiguous;
//! parameters are float, half or double.

use crate::entry::{R, Status, check};
use crate::handle::Handle;
use crate::kernels::launch;
use crate::newop::{applicable, opt, req, run};
use crate::tensor::TensorDesc;
use std::ffi::c_void;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::*;
use zlocm_kernels::{Kernels, Shape, args};

/// `kernels/new_adam.cu`.
static ADAM: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/new_adam.fatbin")));

/// `struct AdamArgs` of `kernels/new_adam.cu`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Step {
    param_in: u64,
    param_out: u64,
    param_out_fp16: u64,
    grad: u64,
    m_in: u64,
    m_out: u64,
    v_in: u64,
    v_out: u64,
    vmax_in: u64,
    vmax_out: u64,
    grad_scale: u64,
    found_inf: u64,
    step_in: u64,
    n: i64,
    scale_kind: i32,
    step: u32,
    lr: f32,
    beta1: f32,
    beta2: f32,
    weight_decay: f32,
    eps: f32,
    step_size: f32,
    amsgrad: i32,
    maximize: i32,
    adamw: i32,
    transformers: i32,
    correct_bias: i32,
}

/// A tensor of an optimizer step: its descriptor (null for none) and memory.
type T = (miopenTensorDescriptor_t, *const c_void);

/// The tensors and settings of one optimizer step.
struct Problem {
    param: (T, T),
    param_fp16: T,
    grad: T,
    m: (T, T),
    v: (T, T),
    vmax: (T, T),
    step_tensor: (T, T),
    grad_scale: T,
    found_inf: T,
    step: u32,
    lr: f32,
    beta1: f32,
    beta2: f32,
    weight_decay: f32,
    eps: f32,
    step_size: f32,
    amsgrad: bool,
    maximize: bool,
    adamw: bool,
    transformers: bool,
    correct_bias: bool,
}

/// A required contiguous tensor of `n` elements of type `dtype` (any `n` and type when `None`).
fn tensor(t: T, n: Option<usize>, dtype: Option<u32>, what: &str) -> R<&'static TensorDesc> {
    let d = req(t.0)?;
    check(!t.1.is_null(), what)?;
    if let Some(n) = n {
        check(d.elements() == n, what)?;
    }
    if let Some(dt) = dtype {
        check(d.dtype == dt, what)?;
    }
    applicable(d.is_contiguous(), "non-contiguous tensor")?;
    Ok(d)
}

fn adam(h: &Handle, p: Problem) -> R {
    let param = tensor(p.param.0, None, None, "param")?;
    let (n, dtype) = (param.elements(), param.dtype);
    check(dtype != miopenBFloat16, "bfloat16 parameters are not supported")?;
    tensor(p.param.1, Some(n), Some(dtype), "param out")?;
    let amp = !p.grad_scale.0.is_null() || !p.found_inf.0.is_null();
    let grad = tensor(p.grad, Some(n), None, "grad")?;
    check(grad.dtype != miopenBFloat16, "bfloat16 gradients are not supported")?;
    check(grad.dtype == dtype || amp, "grad type differs from the parameters'")?;
    for t in [p.m.0, p.m.1, p.v.0, p.v.1] {
        tensor(t, Some(n), Some(dtype), "moment")?;
    }
    if p.amsgrad {
        tensor(p.vmax.0, Some(n), Some(dtype), "max_exp_avg_sq")?;
        tensor(p.vmax.1, Some(n), Some(dtype), "max_exp_avg_sq out")?;
    }
    let fp16 = if p.param_fp16.1.is_null() {
        0
    } else {
        tensor(p.param_fp16, Some(n), Some(miopenHalf), "param out fp16")?;
        p.param_fp16.1 as u64
    };
    let (scale, scale_kind) = match opt(p.grad_scale.0)? {
        Some(d) if !p.grad_scale.1.is_null() => {
            let kind = match d.dtype {
                miopenInt32 => 0,
                miopenFloat => 1,
                miopenHalf => 2,
                _ => return Err(crate::entry::BAD_PARM),
            };
            (p.grad_scale.1 as u64, kind)
        }
        _ => (0, 0),
    };
    let found_inf = if opt(p.found_inf.0)?.is_some() { p.found_inf.1 as u64 } else { 0 };
    let step_desc = opt(p.step_tensor.0.0)?;
    let step_in = match step_desc {
        Some(d) if !p.step_tensor.0.1.is_null() => {
            check(d.dtype == miopenInt32, "step type")?;
            p.step_tensor.0.1 as u64
        }
        _ => 0,
    };
    let name = match (dtype, grad.dtype) {
        (miopenFloat, miopenFloat) => "adam_f32_f32",
        (miopenFloat, miopenHalf) => "adam_f32_f16",
        (miopenHalf, miopenHalf) => "adam_f16_f16",
        (miopenHalf, miopenFloat) => "adam_f16_f32",
        (miopenDouble, miopenDouble) => "adam_f64_f64",
        _ => return Err(miopenStatus_t::miopenStatusUnsupportedOp),
    };
    let a = Step {
        param_in: p.param.0.1 as u64,
        param_out: p.param.1.1 as u64,
        param_out_fp16: fp16,
        grad: p.grad.1 as u64,
        m_in: p.m.0.1 as u64,
        m_out: p.m.1.1 as u64,
        v_in: p.v.0.1 as u64,
        v_out: p.v.1.1 as u64,
        vmax_in: if p.amsgrad { p.vmax.0.1 as u64 } else { 0 },
        vmax_out: if p.amsgrad { p.vmax.1.1 as u64 } else { 0 },
        grad_scale: scale,
        found_inf,
        step_in,
        n: n as i64,
        scale_kind,
        step: p.step,
        lr: p.lr,
        beta1: p.beta1,
        beta2: p.beta2,
        weight_decay: p.weight_decay,
        eps: p.eps,
        step_size: p.step_size,
        amsgrad: p.amsgrad.into(),
        maximize: p.maximize.into(),
        adamw: p.adamw.into(),
        transformers: p.transformers.into(),
        correct_bias: p.correct_bias.into(),
    };
    // SAFETY: the tensors were checked to have `n` elements, contiguous, of the kernel's types; the flag, scale and
    // step are single device values of the types read.
    unsafe {
        if n > 0 {
            launch(&ADAM, h, name, crate::kernels::linear(n as u64), &args![a])?;
        }
        if step_in != 0 {
            let out = if p.step_tensor.1.1.is_null() { step_in } else { p.step_tensor.1.1 as u64 };
            let one = Shape { grid: (1, 1, 1), block: (1, 1, 1), shared: 0 };
            launch(&ADAM, h, "adam_step", one, &args![found_inf, step_in, out])?;
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenFusedAdam(
    h: miopenHandle_t,
    param_desc: miopenTensorDescriptor_t,
    param: *mut c_void,
    grad_desc: miopenTensorDescriptor_t,
    grad: *const c_void,
    m_desc: miopenTensorDescriptor_t,
    m: *mut c_void,
    v_desc: miopenTensorDescriptor_t,
    v: *mut c_void,
    vmax_desc: miopenTensorDescriptor_t,
    vmax: *mut c_void,
    step_desc: miopenTensorDescriptor_t,
    step_p: *mut c_void,
    state_step: u32,
    lr: f32,
    beta1: f32,
    beta2: f32,
    weight_decay: f32,
    eps: f32,
    amsgrad: bool,
    maximize: bool,
    adamw: bool,
    scale_desc: miopenTensorDescriptor_t,
    scale: *const c_void,
    inf_desc: miopenTensorDescriptor_t,
    inf: *const c_void,
) -> Status {
    let null = (std::ptr::null_mut(), std::ptr::null());
    run(h, |h| {
        adam(
            h,
            Problem {
                param: ((param_desc, param.cast_const()), (param_desc, param.cast_const())),
                param_fp16: null,
                grad: (grad_desc, grad),
                m: ((m_desc, m.cast_const()), (m_desc, m.cast_const())),
                v: ((v_desc, v.cast_const()), (v_desc, v.cast_const())),
                vmax: ((vmax_desc, vmax.cast_const()), (vmax_desc, vmax.cast_const())),
                step_tensor: ((step_desc, step_p.cast_const()), (step_desc, step_p.cast_const())),
                grad_scale: (scale_desc, scale),
                found_inf: (inf_desc, inf),
                step: state_step,
                lr,
                beta1,
                beta2,
                weight_decay,
                eps,
                step_size: -1.0,
                amsgrad,
                maximize,
                adamw,
                transformers: false,
                correct_bias: false,
            },
        )
    })
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenFusedAdamWithOutput(
    h: miopenHandle_t,
    param_in_desc: miopenTensorDescriptor_t,
    param_in: *mut c_void,
    param_out_desc: miopenTensorDescriptor_t,
    param_out: *mut c_void,
    fp16_desc: miopenTensorDescriptor_t,
    fp16: *mut c_void,
    grad_desc: miopenTensorDescriptor_t,
    grad: *const c_void,
    m_in_desc: miopenTensorDescriptor_t,
    m_in: *mut c_void,
    m_out_desc: miopenTensorDescriptor_t,
    m_out: *mut c_void,
    v_in_desc: miopenTensorDescriptor_t,
    v_in: *mut c_void,
    v_out_desc: miopenTensorDescriptor_t,
    v_out: *mut c_void,
    vmax_in_desc: miopenTensorDescriptor_t,
    vmax_in: *mut c_void,
    vmax_out_desc: miopenTensorDescriptor_t,
    vmax_out: *mut c_void,
    step_in_desc: miopenTensorDescriptor_t,
    step_in: *mut c_void,
    step_out_desc: miopenTensorDescriptor_t,
    step_out: *mut c_void,
    state_step: u32,
    lr: f32,
    beta1: f32,
    beta2: f32,
    weight_decay: f32,
    eps: f32,
    amsgrad: bool,
    maximize: bool,
    adamw: bool,
    scale_desc: miopenTensorDescriptor_t,
    scale: *const c_void,
    inf_desc: miopenTensorDescriptor_t,
    inf: *const c_void,
) -> Status {
    run(h, |h| {
        adam(
            h,
            Problem {
                param: ((param_in_desc, param_in.cast_const()), (param_out_desc, param_out.cast_const())),
                param_fp16: (fp16_desc, fp16.cast_const()),
                grad: (grad_desc, grad),
                m: ((m_in_desc, m_in.cast_const()), (m_out_desc, m_out.cast_const())),
                v: ((v_in_desc, v_in.cast_const()), (v_out_desc, v_out.cast_const())),
                vmax: ((vmax_in_desc, vmax_in.cast_const()), (vmax_out_desc, vmax_out.cast_const())),
                step_tensor: ((step_in_desc, step_in.cast_const()), (step_out_desc, step_out.cast_const())),
                grad_scale: (scale_desc, scale),
                found_inf: (inf_desc, inf),
                step: state_step,
                lr,
                beta1,
                beta2,
                weight_decay,
                eps,
                step_size: -1.0,
                amsgrad,
                maximize,
                adamw,
                transformers: false,
                correct_bias: false,
            },
        )
    })
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenTransformersAdamW(
    h: miopenHandle_t,
    param_desc: miopenTensorDescriptor_t,
    param: *mut c_void,
    grad_desc: miopenTensorDescriptor_t,
    grad: *const c_void,
    m_desc: miopenTensorDescriptor_t,
    m: *mut c_void,
    v_desc: miopenTensorDescriptor_t,
    v: *mut c_void,
    step_desc: miopenTensorDescriptor_t,
    step_p: *mut c_void,
    state_step: u32,
    lr: f32,
    beta1: f32,
    beta2: f32,
    weight_decay: f32,
    eps: f32,
    correct_bias: bool,
    scale_desc: miopenTensorDescriptor_t,
    scale: *const c_void,
    inf_desc: miopenTensorDescriptor_t,
    inf: *const c_void,
) -> Status {
    let null = (std::ptr::null_mut(), std::ptr::null());
    run(h, |h| {
        adam(
            h,
            Problem {
                param: ((param_desc, param.cast_const()), (param_desc, param.cast_const())),
                param_fp16: null,
                grad: (grad_desc, grad),
                m: ((m_desc, m.cast_const()), (m_desc, m.cast_const())),
                v: ((v_desc, v.cast_const()), (v_desc, v.cast_const())),
                vmax: (null, null),
                step_tensor: ((step_desc, step_p.cast_const()), (step_desc, step_p.cast_const())),
                grad_scale: (scale_desc, scale),
                found_inf: (inf_desc, inf),
                step: state_step,
                lr,
                beta1,
                beta2,
                weight_decay,
                eps,
                step_size: -1.0,
                amsgrad: false,
                maximize: false,
                adamw: true,
                transformers: true,
                correct_bias,
            },
        )
    })
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenTransformersAdamWWithOutput(
    h: miopenHandle_t,
    param_in_desc: miopenTensorDescriptor_t,
    param_in: *mut c_void,
    param_out_desc: miopenTensorDescriptor_t,
    param_out: *mut c_void,
    fp16_desc: miopenTensorDescriptor_t,
    fp16: *mut c_void,
    grad_desc: miopenTensorDescriptor_t,
    grad: *const c_void,
    m_in_desc: miopenTensorDescriptor_t,
    m_in: *mut c_void,
    m_out_desc: miopenTensorDescriptor_t,
    m_out: *mut c_void,
    v_in_desc: miopenTensorDescriptor_t,
    v_in: *mut c_void,
    v_out_desc: miopenTensorDescriptor_t,
    v_out: *mut c_void,
    step_in_desc: miopenTensorDescriptor_t,
    step_in: *mut c_void,
    step_out_desc: miopenTensorDescriptor_t,
    step_out: *mut c_void,
    state_step: u32,
    lr: f32,
    beta1: f32,
    beta2: f32,
    weight_decay: f32,
    eps: f32,
    step_size: f32,
    correct_bias: bool,
    scale_desc: miopenTensorDescriptor_t,
    scale: *const c_void,
    inf_desc: miopenTensorDescriptor_t,
    inf: *const c_void,
) -> Status {
    let null = (std::ptr::null_mut(), std::ptr::null());
    run(h, |h| {
        adam(
            h,
            Problem {
                param: ((param_in_desc, param_in.cast_const()), (param_out_desc, param_out.cast_const())),
                param_fp16: (fp16_desc, fp16.cast_const()),
                grad: (grad_desc, grad),
                m: ((m_in_desc, m_in.cast_const()), (m_out_desc, m_out.cast_const())),
                v: ((v_in_desc, v_in.cast_const()), (v_out_desc, v_out.cast_const())),
                vmax: (null, null),
                step_tensor: ((step_in_desc, step_in.cast_const()), (step_out_desc, step_out.cast_const())),
                grad_scale: (scale_desc, scale),
                found_inf: (inf_desc, inf),
                step: state_step,
                lr,
                beta1,
                beta2,
                weight_decay,
                eps,
                step_size,
                amsgrad: false,
                maximize: false,
                adamw: true,
                transformers: true,
                correct_bias,
            },
        )
    })
}
