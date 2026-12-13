//! MIOpen's tensor operations: `C = op(alpha1 * A, alpha2 * B) + beta * C` with B broadcast over A (add, multiply,
//! minimum, maximum), filling, scaling and `y = alpha * x + beta * y`. The tensor operation and the transform run
//! MIOpen 7.2.4's kernels' arithmetic (`ops_optensor.cu` for floating-point tensors, `ops_tensor.cu` for integers),
//! filling copies the value's bits, and floating-point scaling, one rounded product, runs on cuDNN's.

use crate::cudnn::{self, CudnnStatus, Desc, call, cudnn_fns};
use crate::entry::{R, Status, check, status};
use crate::handle::{Handle, handle};
use crate::kernels::{TensorInfo, launch, linear, suffix};
use crate::numerics::Param;
use crate::ops::{OPTENSOR, TENSOR, addr, desc, factor};
use crate::tensor::{TensorDesc, tensor};
use std::ffi::c_void;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::*;
use zlocm_kernels::Shape;

cudnn_fns! {
    pub struct Fns {
        fn cudnnScaleTensor(h: cudnn::Handle, yd: Desc, y: *mut c_void, alpha: *const c_void) -> CudnnStatus;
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
    // MIOpen 7.2.4's checks (projects/miopen/include/miopen/tensorOp/problem_description.hpp:59-90).
    unknown(a.lens.iter().product::<usize>() == c.lens.iter().product::<usize>(), "tensor op: A and C differ")?;
    unknown(b.dtype == c.dtype, "tensor op: B and C types differ")?;
    unknown(c.lens.len() <= 5, "tensor op: more than 5 dimensions")?;
    unknown(b.lens.len() == c.lens.len(), "tensor op: B and C ranks differ")?;
    unknown(b.lens.iter().zip(&c.lens).all(|(&bl, &cl)| bl == 1 || bl == cl), "tensor op: B does not broadcast")?;
    check(a.lens == c.lens, "tensor op: A's lengths differ from C's")?;
    if !is_float(c.dtype) {
        return op_tensor_int(h, op, alpha1, a, ap, alpha2, b, bp, beta, c, cp);
    }
    op_tensor_float(h, op, alpha1, a, ap, alpha2, b, bp, beta, c, cp)
}

/// The kernel MIOpen 7.2.4 picks for a floating-point `op_tensor` (its solvers in the order of
/// projects/miopen/src/tensor.cpp:2147-2157, each's `IsApplicable` in projects/miopen/src/solver/tensorOp), as the
/// form of its expression `ops_optensor.cu` computes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kernel {
    /// Op1dTensorGeneric, Op2dTensorGeneric, Op3dTensorGeneric: HIP, walking C (`op_tensor_generic`).
    Generic,
    /// OpTensorFwdBias, OpTensorLeadingOnes, Op4dTensorGeneric, Op5dTensorGeneric: OpenCL, the innermost stride 1.
    OpenCl,
    /// Op4dTensorLite: HIP, packed tensors as one dimension.
    Lite4d,
    /// Op2dTensorLite: OpenCL, the innermost stride 1.
    Lite2d,
}

fn pick(a: &TensorDesc, b: &TensorDesc, c: &TensorDesc) -> Kernel {
    let (bl, cl) = (&b.lens, &c.lens);
    match cl.len() {
        4 => {
            // OpTensorFwdBias.cpp:45-66: B of (1, C, 1, 1) or one element.
            let bias = b.elements() == 1 || (bl[0] == 1 && bl[1] != 1 && bl[2] == 1 && bl[3] == 1);
            // Op4dTensorLite.cpp:45-72.
            let lite = a.is_packed() && b.is_packed() && c.is_packed() && b.elements() == c.elements();
            if !bias && lite { Kernel::Lite4d } else { Kernel::OpenCl }
        }
        // Op5dTensorGeneric.cpp.
        5 => Kernel::OpenCl,
        3 => {
            // Op2dTensorLite.cpp:45-75 (Op2dTensorSquash only serves MIOpen's own non-standard squash).
            let rd = if cl[2] % 4 == 0 {
                4
            } else if cl[2] % 2 == 0 {
                2
            } else {
                1
            };
            let groups = (cl[2] / rd).max(1).div_ceil(256);
            let lite = cl[0] == 1 && bl[0] == 1 && a.lens[0] == 1 && (bl[1] == cl[1] || bl[1] == 1) && bl[2] == cl[2];
            if lite && groups <= 4096 { Kernel::Lite2d } else { Kernel::Generic }
        }
        _ => Kernel::Generic,
    }
}

/// `op_tensor` of floating-point tensors as MIOpen 7.2.4's tensor kernels compute it (`kernels/ops_optensor.cu`):
/// the kernel its solvers pick, A read as B's and C's type (MIOpen checks only theirs), the factors read as floats
/// and converted to that type (`visit_float`'s `as_float`, half rounded toward zero), bfloat16 a build failure of
/// the kernels (`MIOPEN_TYPE` `bfloat16` names no type in them: `miopenStatusUnknownError`).
#[allow(clippy::too_many_arguments)]
fn op_tensor_float(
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
    unknown(c.dtype != miopenBFloat16, "tensor op: bfloat16 kernels do not build")?;
    let t = c.dtype;
    let (p1, p2, pb) = (Param::of(alpha1.into(), t), Param::of(alpha2.into(), t), Param::of(beta.into(), t));
    // `!float_equal(beta, 0)` of the converted factor (float_equal.hpp:41-51).
    let use_beta = i32::from(match pb {
        Param::F(v) => v != 0.0,
        Param::H(v) => v & 0x7fff != 0,
        Param::D(v) => v != 0.0,
    });
    let op = op as i32;
    let n = c.lens.len();
    // B's strides at C's indices, a broadcast dimension's 0.
    let bcast = |strides: &[usize]| -> Vec<usize> {
        b.lens.iter().zip(strides).map(|(&l, &s)| if l == 1 { 0 } else { s }).collect()
    };
    let unit_last = |s: &[usize]| -> Vec<usize> {
        let mut s = s.to_vec();
        if let Some(l) = s.last_mut() {
            *l = 1;
        }
        s
    };
    let kernel = pick(a, b, c);
    let (ai, bi, ci, form) = match kernel {
        Kernel::Generic => {
            let (ai, bi, ci) = (
                TensorInfo::new(&c.lens, &a.strides)?,
                TensorInfo::new(&c.lens, &bcast(&b.strides))?,
                TensorInfo::of(c)?,
            );
            let name = format!("op_tensor_generic{}", suffix(t)?);
            // Op1dTensorGeneric.cpp:83-86, Op2dTensorGeneric.cpp:87-91, Op3dTensorGeneric.cpp:84-89.
            let local: usize = if n == 1 { 256 } else { 32 };
            let groups = (c.elements() / local).clamp(1, 4096);
            let shape = Shape { grid: (groups as u32, 1, 1), block: (local as u32, 1, 1), shared: 0 };
            let args = [
                (&op as *const i32).cast(),
                (&ai as *const TensorInfo).cast(),
                (&ap as *const u64).cast(),
                (&bi as *const TensorInfo).cast(),
                (&bp as *const u64).cast(),
                (&ci as *const TensorInfo).cast(),
                (&cp as *const u64).cast(),
                p1.arg(),
                p2.arg(),
                pb.arg(),
                (&use_beta as *const i32).cast(),
            ];
            // SAFETY: the tensors' device memory; the kernel's parameters.
            return unsafe { launch(&OPTENSOR, h, &name, shape, &args) };
        }
        Kernel::Lite4d => {
            let packed = vec![1usize];
            let len = vec![c.elements()];
            (TensorInfo::new(&len, &packed)?, TensorInfo::new(&len, &packed)?, TensorInfo::new(&len, &packed)?, 3i32)
        }
        Kernel::OpenCl | Kernel::Lite2d => (
            TensorInfo::new(&c.lens, &unit_last(&a.strides))?,
            TensorInfo::new(&c.lens, &bcast(&unit_last(&b.strides)))?,
            TensorInfo::new(&c.lens, &unit_last(&c.strides))?,
            if kernel == Kernel::OpenCl { 2 } else { 4 },
        ),
    };
    let name = format!("op_tensor_elem{}", suffix(t)?);
    let args = [
        (&form as *const i32).cast(),
        (&op as *const i32).cast(),
        (&ai as *const TensorInfo).cast(),
        (&ap as *const u64).cast(),
        (&bi as *const TensorInfo).cast(),
        (&bp as *const u64).cast(),
        (&ci as *const TensorInfo).cast(),
        (&cp as *const u64).cast(),
        p1.arg(),
        p2.arg(),
        pb.arg(),
        (&use_beta as *const i32).cast(),
    ];
    // SAFETY: the tensors' device memory; the kernel's parameters.
    unsafe { launch(&OPTENSOR, h, &name, linear(ci.numel()), &args) }
}

/// Whether MIOpen 7.2.4's `OpTensor` (projects/miopen/src/tensor.cpp:2147-2156) picks a solver whose kernel is
/// OpenCL (`MIOpenTensorKernels.cl`: OpTensorFwdBias, OpTensorLeadingOnes, Op2dTensorLite, Op4dTensorGeneric,
/// Op5dTensorGeneric) over one whose kernel is HIP (`MIOpenTensorKernelsHip.cpp`: Op4dTensorLite,
/// Op1d/2d/3dTensorGeneric; Op2dTensorSquash takes no problem of the API, which passes no non-standard squash).
/// The first applicable solver runs, in that container's order: rank 4 is OpTensorFwdBias for B of one element or
/// of the shape (1, C, 1, 1), else Op4dTensorLite for A, B and C packed and B as large as C, else OpenCL; rank 3
/// is Op2dTensorLite for A, B and C of batch 1, B's channels C's or 1, B's width C's, at most 4096 groups of 256
/// threads over C's width in reads of 4, 2 or 1; rank 5 is OpenCL (solver/tensorOp/*.cpp, `IsApplicable`).
fn opencl_solver(a: &TensorDesc, b: &TensorDesc, c: &TensorDesc) -> bool {
    let (bl, cl) = (&b.lens, &c.lens);
    match a.lens.len() {
        4 => {
            let fwd_bias = b.elements() == 1 || (bl[0] == 1 && bl[1] != 1 && bl[2] == 1 && bl[3] == 1);
            let lite = a.is_packed() && b.is_packed() && c.is_packed() && b.elements() == c.elements();
            fwd_bias || !lite
        }
        3 => {
            let rd = if cl[2].is_multiple_of(4) {
                4
            } else if cl[2].is_multiple_of(2) {
                2
            } else {
                1
            };
            let groups = (cl[2] / rd).max(1).div_ceil(256);
            groups <= 4096
                && cl[0] == 1
                && bl[0] == 1
                && a.lens[0] == 1
                && (bl[1] == cl[1] || bl[1] == 1)
                && bl[2] == cl[2]
        }
        5 => true,
        _ => false,
    }
}

/// A float factor converted to an integer type as MIOpen's host does (`visit_float`'s `static_cast`,
/// projects/miopen/src/include/miopen/visit_float.hpp:36-44, compiled for x86-64): truncated toward zero by
/// `cvttss2si` into an int32, out of its range or NaN giving `i32::MIN`, an int8 keeping that int32's low 8 bits.
fn host_int(v: f32, t: u32) -> i64 {
    let i = if v.is_nan() || !(-2147483648.0..2147483648.0).contains(&v) { i32::MIN } else { v as i32 };
    match t {
        miopenInt8 => i64::from(i as i8),
        _ => i64::from(i),
    }
}

/// `op_tensor` of integer tensors as MIOpen's HIP tensor kernels
/// (projects/miopen/src/kernels/MIOpenTensorKernelsHip.cpp, `Op1dTensorGeneric` to `Op4dTensorLite`): the factors
/// converted to the tensors' type (`host_int`), the products, the operation and `beta * C` (with beta nonzero)
/// in int, the result stored truncated to the type. int32 runs the same on the OpenCL kernels; int8 does not build
/// there (`MIOPEN_TYPE` is `int8_t`, which OpenCL C lacks: "Code object build failed", `miopenStatusUnknownError`),
/// so int8 problems that MIOpen gives an OpenCL solver are refused so (`opencl_solver`), as is int64.
#[allow(clippy::too_many_arguments)]
fn op_tensor_int(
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
    unknown(a.dtype == c.dtype, "tensor op: A and C types differ")?;
    unknown(c.dtype != miopenInt8 || !opencl_solver(a, b, c), "tensor op: int8 on an OpenCL kernel does not build")?;
    // `MIOPEN_TYPE` int64 (GetDataType's "int64") names no type: no kernel builds.
    unknown(c.dtype != miopenInt64, "tensor op: int64 does not build")?;
    let to = |v: f32| host_int(v, c.dtype);
    let (a1, a2, be) = (to(alpha1), to(alpha2), to(beta));
    // B's elements at C's indices: a broadcast dimension's stride 0.
    let bstrides: Vec<usize> = b.lens.iter().zip(&b.strides).map(|(&l, &s)| if l == 1 { 0 } else { s }).collect();
    let (ai, bi, ci) = (TensorInfo::of(a)?, TensorInfo::new(&c.lens, &bstrides)?, TensorInfo::of(c)?);
    let name = format!("op_tensor_int{}", int_suffix(c.dtype)?);
    let op = op as i32;
    // SAFETY: the tensors' device memory.
    unsafe {
        launch(&TENSOR, h, &name, linear(ci.numel()), &zlocm_kernels::args![op, ai, ap, bi, bp, ci, cp, a1, a2, be])
    }
}

/// Fails with `miopenStatusUnknownError` unless `c`: a `MIOPEN_THROW` without a status.
fn unknown(c: bool, what: &str) -> R {
    check(c, what).map_err(|_| zlocm_dnn_sys::miopenStatus_t::miopenStatusUnknownError)
}

/// `float_equal` (float_equal.hpp:41-51): both finite and `y` within one step of `x`.
fn float_equal(x: f32, y: f32) -> bool {
    x.is_finite() && y.is_finite() && x.next_down() <= y && x.next_up() >= y
}

/// `y = alpha * x + beta * y` as MIOpen 7.2.4's `TransformTensor` (projects/miopen/src/tensor.cpp:1796-1990): int8
/// tensors of 3 or more dimensions take its channel-padding copy, the others need the same lengths and type and are
/// flattened consistently, to at most 5 dimensions, for `SubTensorOpWithTransform<n>d`. That kernel names a type
/// for half and float only (MIOpenSubTensorOpWithTransformKernel.cl:46-70): bfloat16, double and int32, which the
/// host accepts, fail to build (`miopenStatusUnknownError`). Whether alpha is 1 and beta 0 is read from `alpha` and
/// `beta` as floats, the kernel's factors as the data type (`visit_float`'s `*as_float(alpha)`).
///
/// # Safety
/// `alpha` and `beta` point at 4 readable bytes each.
pub unsafe fn transform(
    h: &mut Handle,
    alpha: *const c_void,
    x: &TensorDesc,
    xp: u64,
    beta: *const c_void,
    y: &TensorDesc,
    yp: u64,
) -> R {
    // tensor.cpp:1819-1830.
    unknown(x.lens.len() == y.lens.len(), "transform: ranks differ")?;
    unknown(x.lens.first() == y.lens.first(), "transform: batch sizes differ")?;
    // SAFETY: the caller's.
    let (af, bf) = unsafe { (alpha.cast::<f32>().read_unaligned(), beta.cast::<f32>().read_unaligned()) };
    let (one, zero) = (float_equal(af, 1.0), float_equal(bf, 0.0));
    if x.dtype == miopenInt8 && y.dtype == miopenInt8 && x.lens.len() >= 3 {
        return int8_channel_copy(h, one && zero, x, xp, y, yp);
    }
    // tensor.cpp:1890-1939.
    unknown(x.lens == y.lens, "transform: lengths differ")?;
    let supported = |t| matches!(t, miopenHalf | miopenFloat | miopenInt32 | miopenBFloat16 | miopenDouble);
    unknown(supported(x.dtype) && supported(y.dtype), "transform: unsupported data type")?;
    unknown(x.dtype == y.dtype, "transform: data types differ")?;
    let flat = TensorDesc::consistent_flattened(&[x, y])?;
    let (x, y) = (&flat[0], &flat[1]);
    unknown(y.lens.len() <= 5, "transform: no kernel past 5 flattened dimensions")?;
    unknown(matches!(y.dtype, miopenHalf | miopenFloat), "transform: no kernel builds for the data type")?;
    // SAFETY: the caller's.
    let (pa, pb) = unsafe {
        if y.dtype == miopenHalf {
            (Param::H(alpha.cast::<u16>().read_unaligned()), Param::H(beta.cast::<u16>().read_unaligned()))
        } else {
            (Param::F(af), Param::F(bf))
        }
    };
    let form: i32 = match (one, zero) {
        (true, true) => 0,
        (_, true) => 1,
        (true, _) => 2,
        _ => 3,
    };
    let (xi, yi) = (TensorInfo::of(x)?, TensorInfo::of(y)?);
    let name = format!("transform_float{}", suffix(y.dtype)?);
    let args = [
        (&form as *const i32).cast(),
        (&xi as *const TensorInfo).cast(),
        (&xp as *const u64).cast(),
        (&yi as *const TensorInfo).cast(),
        (&yp as *const u64).cast(),
        pa.arg(),
        pb.arg(),
    ];
    // SAFETY: the tensors' device memory; the kernel's parameters.
    unsafe { launch(&OPTENSOR, h, &name, linear(yi.numel()), &args) }
}

/// MIOpen's int8 transform (projects/miopen/src/tensor.cpp:1833-1882): with no more x channels than y's, y's
/// channels a multiple of 4 and fewer than x's plus 4 (`y_c - 4` wrapping as `size_t`), y zeroed first; else x's
/// channels a multiple of 4; then each batch's packed elements of the smaller tensor copied as they are, alpha 1
/// and beta 0 only (`copy`; `miopenStatusNotImplemented` otherwise, after the zeroing, as MIOpen).
fn int8_channel_copy(h: &mut Handle, copy: bool, x: &TensorDesc, xp: u64, y: &TensorDesc, yp: u64) -> R {
    let (xc, yc) = (x.lens[1], y.lens[1]);
    if xc <= yc {
        unknown(xc > yc.wrapping_sub(4) && yc.is_multiple_of(4), "transform: invalid y channels")?;
        // SAFETY: an int8 zero for an int8 tensor.
        unsafe { set_tensor(h, y, yp, (&0i8 as *const i8).cast())? };
    } else {
        unknown(xc.is_multiple_of(4), "transform: invalid x channels")?;
    }
    if !copy {
        // tensor.cpp:1878.
        return Err(zlocm_dnn_sys::miopenStatus_t::miopenStatusNotImplemented);
    }
    let xb: usize = x.lens[1..].iter().product();
    let yb: usize = y.lens[1..].iter().product();
    for n in 0..x.lens[0] {
        h.copy(yp + (n * yb) as u64, xp + (n * xb) as u64, xb.min(yb))?;
    }
    Ok(())
}

/// Whether MIOpenSubTensorOpWithScalarKernel.cl builds for `t` (GetDataTypeKBP, datatype.hpp:135-180): its `_FLOAT`
/// (float_types.h, the kernel's int8 and int32) names half, float, bfloat16, the 8-bit floats, int8 and int32;
/// double names none (the build fails) and int64 no build parameters (`MIOPEN_THROW`), both
/// `miopenStatusUnknownError`.
fn scalar_kernel_builds(t: u32) -> R {
    unknown(!matches!(t, miopenDouble | miopenInt64), "set/scale: no kernel builds for the data type")
}

/// Sets every element of `y` to the value of `y`'s type at `value`, over `y` flattened as MIOpen's `SetTensor`
/// (`projects/miopen/src/tensor.cpp:1052-1063`), so a tensor of any number of dimensions that flatten to few.
///
/// # Safety
/// `value` points at a value of `y`'s data type.
pub unsafe fn set_tensor(h: &mut Handle, y: &TensorDesc, yp: u64, value: *const c_void) -> R {
    let y = &y.flattened()?;
    scalar_kernel_builds(y.dtype)?;
    // `t = a` of the type's bits: 8-bit floats as int8 (`visit_float`), half and bfloat16 as 16 bits.
    // SAFETY: the caller's: a value of `y`'s type.
    let (name, v) = unsafe {
        match y.dtype {
            miopenInt8 | miopenFloat8_fnuz | miopenBFloat8_fnuz => ("set_int_i8", i64::from(*value.cast::<i8>())),
            miopenHalf | miopenBFloat16 => ("set_int_i16", i64::from(*value.cast::<i16>())),
            _ => ("set_int_i32", i64::from(*value.cast::<i32>())),
        }
    };
    let yi = TensorInfo::of(y)?;
    // SAFETY: the tensor's device memory.
    unsafe { launch(&TENSOR, h, name, linear(yi.numel()), &zlocm_kernels::args![yi, yp, v]) }
}

/// Multiplies every element of `y` by the value of `y`'s type at `alpha`, over `y` flattened as MIOpen's
/// `ScaleTensor` (`projects/miopen/src/tensor.cpp:1207-1218`).
///
/// # Safety
/// `alpha` points at a value of `y`'s data type.
pub unsafe fn scale_tensor(h: &mut Handle, y: &TensorDesc, yp: u64, alpha: *const c_void) -> R {
    let y = &y.flattened()?;
    // tensor.cpp:1234-1240.
    check(matches!(y.dtype, miopenHalf | miopenFloat | miopenInt32 | miopenDouble), "ScaleTensor: unsupported type")?;
    scalar_kernel_builds(y.dtype)?;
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
        // SAFETY: non-null factors MIOpen reads as floats.
        h.timed(|h| unsafe { transform(h, alpha, xd, addr(x), beta, yd, addr(y)) })
    })())
}
