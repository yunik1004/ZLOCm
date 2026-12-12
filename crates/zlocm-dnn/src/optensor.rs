//! MIOpen's tensor operations: `C = op(alpha1 * A, alpha2 * B) + beta * C` with B broadcast over A (add, multiply,
//! minimum, maximum), filling, scaling and `y = alpha * x + beta * y`. Floating-point tensors run on cuDNN's
//! counterparts; integer ones (and MIOpen's int8 channel-padding copy) on the kernels of `ops_tensor.cu`.

use crate::cudnn::{self, CudnnStatus, Desc, call, cudnn_fns};
use crate::entry::{R, Status, check, status};
use crate::handle::{Handle, handle};
use crate::kernels::{TensorInfo, launch, linear};
use crate::ops::{TENSOR, addr, desc, factor, scale};
use crate::tensor::{TensorDesc, tensor};
use std::ffi::c_void;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::*;

cudnn_fns! {
    pub struct Fns {
        fn cudnnCreateOpTensorDescriptor(d: *mut Desc) -> CudnnStatus;
        fn cudnnSetOpTensorDescriptor(d: Desc, op: u32, comp: u32, nan: u32) -> CudnnStatus;
        fn cudnnDestroyOpTensorDescriptor(d: Desc) -> CudnnStatus;
        fn cudnnOpTensor(h: cudnn::Handle, d: Desc, alpha1: *const c_void, ad: Desc, a: *const c_void,
            alpha2: *const c_void, bd: Desc, b: *const c_void, beta: *const c_void, cd: Desc, c: *mut c_void)
            -> CudnnStatus;
        fn cudnnSetTensor(h: cudnn::Handle, yd: Desc, y: *mut c_void, value: *const c_void) -> CudnnStatus;
        fn cudnnScaleTensor(h: cudnn::Handle, yd: Desc, y: *mut c_void, alpha: *const c_void) -> CudnnStatus;
        fn cudnnTransformTensor(h: cudnn::Handle, alpha: *const c_void, xd: Desc, x: *const c_void,
            beta: *const c_void, yd: Desc, y: *mut c_void) -> CudnnStatus;
    }
}

fn is_float(t: u32) -> bool {
    matches!(t, miopenFloat | miopenHalf | miopenBFloat16 | miopenDouble)
}

fn int_suffix(t: u32) -> R<&'static str> {
    match t {
        miopenInt8 => Ok("_i8"),
        miopenInt32 => Ok("_i32"),
        miopenInt64 => Ok("_i64"),
        _ => Err(zlocm_dnn_sys::miopenStatus_t::miopenStatusBadParm),
    }
}

/// The integer of type `t` at `p`.
///
/// # Safety
/// `p` points at a value of the MIOpen integer type `t`.
unsafe fn read_int(p: *const c_void, t: u32) -> i64 {
    // SAFETY: the caller's.
    unsafe {
        match t {
            miopenInt8 => i64::from(*p.cast::<i8>()),
            miopenInt32 => i64::from(*p.cast::<i32>()),
            _ => *p.cast::<i64>(),
        }
    }
}

/// `C = op(alpha1 * A, alpha2 * B) + beta * C`, B's lengths each 1 or A's.
#[allow(clippy::too_many_arguments)]
pub fn op_tensor(
    h: &mut Handle,
    op: u32,
    alpha1: f32,
    a: &TensorDesc,
    ap: u64,
    alpha2: f32,
    b: &TensorDesc,
    bp: u64,
    beta: f32,
    c: &TensorDesc,
    cp: u64,
) -> R {
    check(op <= 3, "tensor op")?;
    check(a.lens.len() == b.lens.len() && a.lens == c.lens, "tensor op: shapes")?;
    check(b.lens.iter().zip(&a.lens).all(|(&bl, &al)| bl == 1 || bl == al), "tensor op: B does not broadcast")?;
    let f = Fns::get()?;
    let comp = if a.dtype == miopenDouble { cudnn::dt::DOUBLE } else { cudnn::dt::FLOAT };
    let mut d = std::ptr::null_mut();
    call!(f.cudnnCreateOpTensorDescriptor(&mut d))?;
    let r = (|| {
        call!(f.cudnnSetOpTensorDescriptor(d, op, comp, 0))?;
        let (ad, bd, cd) = (desc(a)?, desc(b)?, desc(c)?);
        let (a1, a2, be) = (scale(alpha1, a.dtype), scale(alpha2, a.dtype), scale(beta, a.dtype));
        let ch = h.cudnn()?;
        call!(f.cudnnOpTensor(
            ch,
            d,
            a1.ptr(),
            ad.0,
            ap as *const c_void,
            a2.ptr(),
            bd.0,
            bp as *const c_void,
            be.ptr(),
            cd.0,
            cp as *mut c_void
        ))
    })();
    // SAFETY: the descriptor made above.
    unsafe { (f.cudnnDestroyOpTensorDescriptor)(d) };
    r
}

/// `y = alpha * x + beta * y` over tensors of the same lengths and type.
pub fn transform(h: &mut Handle, alpha: f32, x: &TensorDesc, xp: u64, beta: f32, y: &TensorDesc, yp: u64) -> R {
    check(x.dtype == y.dtype, "transform: data types differ")?;
    if x.dtype == miopenInt8 && y.lens.len() >= 3 && x.lens != y.lens {
        return int8_channel_copy(h, alpha, x, xp, beta, y, yp);
    }
    check(x.lens == y.lens, "transform: lengths differ")?;
    if is_float(x.dtype) {
        let f = Fns::get()?;
        let (xd, yd) = (desc(x)?, desc(y)?);
        let (al, be) = (scale(alpha, x.dtype), scale(beta, x.dtype));
        let ch = h.cudnn()?;
        return call!(f.cudnnTransformTensor(ch, al.ptr(), xd.0, xp as _, be.ptr(), yd.0, yp as _));
    }
    let (xi, yi) = (TensorInfo::of(x)?, TensorInfo::of(y)?);
    let name = format!("transform_int{}", int_suffix(x.dtype)?);
    // SAFETY: the tensors' device memory.
    unsafe { launch(&TENSOR, h, &name, linear(yi.numel()), &zlocm_kernels::args![xi, xp, yi, yp, alpha, beta]) }
}

/// MIOpen's int8 transform between tensors whose channels differ: each batch's packed elements of the smaller
/// tensor copied as they are (alpha 1 and beta 0 only, as MIOpen).
fn int8_channel_copy(h: &Handle, alpha: f32, x: &TensorDesc, xp: u64, beta: f32, y: &TensorDesc, yp: u64) -> R {
    check(x.lens.len() == y.lens.len() && x.lens[0] == y.lens[0], "transform: batch sizes differ")?;
    if x.lens[1] <= y.lens[1] {
        check(x.lens[1] > y.lens[1] - 4 && y.lens[1].is_multiple_of(4), "transform: invalid y channels")?;
    } else {
        check(x.lens[1].is_multiple_of(4), "transform: invalid x channels")?;
    }
    if alpha != 1.0 || beta != 0.0 {
        return Err(zlocm_dnn_sys::miopenStatus_t::miopenStatusNotImplemented);
    }
    let xb: usize = x.lens[1..].iter().product();
    let yb: usize = y.lens[1..].iter().product();
    for n in 0..x.lens[0] {
        h.copy(yp + (n * yb) as u64, xp + (n * xb) as u64, xb.min(yb))?;
    }
    Ok(())
}

/// Sets every element of `y` to the value of `y`'s type at `value`.
///
/// # Safety
/// `value` points at a value of `y`'s data type.
pub unsafe fn set_tensor(h: &mut Handle, y: &TensorDesc, yp: u64, value: *const c_void) -> R {
    if is_float(y.dtype) {
        let f = Fns::get()?;
        let yd = desc(y)?;
        let ch = h.cudnn()?;
        return call!(f.cudnnSetTensor(ch, yd.0, yp as _, value));
    }
    // SAFETY: the caller's.
    let v = unsafe { read_int(value, y.dtype) };
    let yi = TensorInfo::of(y)?;
    let name = format!("set_int{}", int_suffix(y.dtype)?);
    // SAFETY: the tensor's device memory.
    unsafe { launch(&TENSOR, h, &name, linear(yi.numel()), &zlocm_kernels::args![yi, yp, v]) }
}

/// Multiplies every element of `y` by the value of `y`'s type at `alpha`.
///
/// # Safety
/// `alpha` points at a value of `y`'s data type.
pub unsafe fn scale_tensor(h: &mut Handle, y: &TensorDesc, yp: u64, alpha: *const c_void) -> R {
    if is_float(y.dtype) {
        // SAFETY: the caller's: a value of `y`'s type.
        let a = unsafe {
            match y.dtype {
                miopenFloat => f64::from(*alpha.cast::<f32>()),
                miopenDouble => *alpha.cast::<f64>(),
                miopenHalf => f64::from(half_to_f32(*alpha.cast::<u16>())),
                _ => f64::from(f32::from_bits(u32::from(*alpha.cast::<u16>()) << 16)),
            }
        };
        let f = Fns::get()?;
        let yd = desc(y)?;
        let s = cudnn::Scale::new(a, cudnn::data_type(y.dtype)?);
        let ch = h.cudnn()?;
        return call!(f.cudnnScaleTensor(ch, yd.0, yp as _, s.ptr()));
    }
    // SAFETY: the caller's.
    let a = unsafe { read_int(alpha, y.dtype) };
    let yi = TensorInfo::of(y)?;
    let name = format!("scale_int{}", int_suffix(y.dtype)?);
    // SAFETY: the tensor's device memory.
    unsafe { launch(&TENSOR, h, &name, linear(yi.numel()), &zlocm_kernels::args![yi, yp, a]) }
}

/// The value of the IEEE half `b`.
pub fn half_to_f32(b: u16) -> f32 {
    let (sign, exp, man) = ((b >> 15) as u32, ((b >> 10) & 0x1f) as i32, (b & 0x3ff) as u32);
    let v = match exp {
        0 => man as f32 * 2f32.powi(-24),
        31 => {
            if man == 0 {
                f32::INFINITY
            } else {
                f32::NAN
            }
        }
        e => (1.0 + man as f32 / 1024.0) * 2f32.powi(e - 15),
    };
    if sign == 1 { -v } else { v }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenOpTensor(
    h: miopenHandle_t,
    op: miopenTensorOp_t::Type,
    alpha1: *const c_void,
    a_desc: miopenTensorDescriptor_t,
    a: *const c_void,
    alpha2: *const c_void,
    b_desc: miopenTensorDescriptor_t,
    b: *const c_void,
    beta: *const c_void,
    c_desc: miopenTensorDescriptor_t,
    c: *mut c_void,
) -> Status {
    status((|| {
        let (h, ad, bd, cd) = (handle(h)?, tensor(a_desc)?, tensor(b_desc)?, tensor(c_desc)?);
        check(!a.is_null() && !b.is_null() && !c.is_null(), "null data")?;
        check(!alpha1.is_null() && !alpha2.is_null() && !beta.is_null(), "null factor")?;
        let (a1, a2, be) = (factor(alpha1, 1.0), factor(alpha2, 1.0), factor(beta, 0.0));
        h.timed(|h| op_tensor(h, op, a1, ad, addr(a), a2, bd, addr(b), be, cd, addr(c)))
    })())
}

pub unsafe fn miopenSetTensor(
    h: miopenHandle_t,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
    alpha: *const c_void,
) -> Status {
    status((|| {
        let (h, yd) = (handle(h)?, tensor(y_desc)?);
        check(!y.is_null() && !alpha.is_null(), "null argument")?;
        // SAFETY: `alpha` points at a value of the tensor's type (the API's contract).
        h.timed(|h| unsafe { set_tensor(h, yd, addr(y), alpha) })
    })())
}

pub unsafe fn miopenScaleTensor(
    h: miopenHandle_t,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
    alpha: *const c_void,
) -> Status {
    status((|| {
        let (h, yd) = (handle(h)?, tensor(y_desc)?);
        check(!y.is_null() && !alpha.is_null(), "null argument")?;
        check(yd.dtype != miopenInt8, "ScaleTensor: unsupported data type")?;
        // SAFETY: as `miopenSetTensor`.
        h.timed(|h| unsafe { scale_tensor(h, yd, addr(y), alpha) })
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenTransformTensor(
    h: miopenHandle_t,
    alpha: *const c_void,
    x_desc: miopenTensorDescriptor_t,
    x: *const c_void,
    beta: *const c_void,
    y_desc: miopenTensorDescriptor_t,
    y: *mut c_void,
) -> Status {
    status((|| {
        let (h, xd, yd) = (handle(h)?, tensor(x_desc)?, tensor(y_desc)?);
        check(!x.is_null() && !y.is_null() && !alpha.is_null() && !beta.is_null(), "null argument")?;
        check(xd.lens.len() == yd.lens.len(), "transform: dimensions differ")?;
        let (al, be) = (factor(alpha, 1.0), factor(beta, 0.0));
        h.timed(|h| transform(h, al, xd, addr(x), be, yd, addr(y)))
    })())
}
