//! zlocm-dnn's CUDA kernels (`kernels/*.cu`, compiled by nvcc at build time) and what launching them takes: strided
//! tensors as the kernels' `Tensor` (`kernels/common.cuh`), and the name of a kernel's instance for a data type.

use crate::entry::R;
use crate::handle::Handle;
use crate::tensor::TensorDesc;
use std::ffi::c_void;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_kernels::{Kernels, Shape};

/// `kernels/util.cu`.
pub static UTIL: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/util.fatbin")));

/// Loads every kernel module into the current context, at handle creation (`miopenCreate`), so that no later call
/// loads one (a wait on the device MIOpen's calls do not make, and impossible while a stream is being captured).
/// Modules that fail to load fail when launched.
pub fn ready() {
    use crate::ops::*;
    for k in [
        &UTIL,
        &crate::adam::ADAM,
        &crate::norm::NORM,
        &crate::mha::MHA,
        &crate::loss::LOSS,
        &crate::misc::MISC,
        &crate::conv::algo::CONV,
        &crate::conv::gemm::GEMM,
        &crate::conv::ck::CK,
        &crate::rnn::prim::RNN,
        &ACTIV,
        &TENSOR,
        &OPTENSOR,
        &REDUCE,
        &SOFTMAX,
        &POOL,
        &LRN,
        &DROPOUT,
        &CTC,
        &BN,
    ] {
        let _ = k.ready("zlocm_ready");
    }
    for k in crate::conv::fft::MODULES {
        let _ = k.ready("MIOpenConvFFT_fwd_in");
    }
}

/// The most dimensions a kernel's tensor has.
pub const MAX_DIMS: usize = 8;

/// `struct Tensor` of `kernels/common.cuh`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct TensorInfo {
    pub ndim: i32,
    pub pad: i32,
    pub lens: [i64; MAX_DIMS],
    pub strides: [i64; MAX_DIMS],
}

impl TensorInfo {
    /// `lens` and `strides`; `miopenStatusNotImplemented` past `MAX_DIMS` dimensions.
    pub fn new(lens: &[usize], strides: &[usize]) -> R<Self> {
        if lens.len() > MAX_DIMS || lens.len() != strides.len() {
            return Err(miopenStatusNotImplemented);
        }
        let mut t = Self { ndim: lens.len() as i32, ..Default::default() };
        for (i, (&l, &s)) in lens.iter().zip(strides).enumerate() {
            t.lens[i] = l as i64;
            t.strides[i] = s as i64;
        }
        Ok(t)
    }

    /// The tensor `t` describes.
    pub fn of(t: &TensorDesc) -> R<Self> {
        let (lens, strides) = t.padded(0);
        Self::new(&lens, &strides)
    }

    /// Elements the tensor has.
    pub fn numel(&self) -> u64 {
        self.lens[..self.ndim as usize].iter().product::<i64>() as u64
    }
}

/// The suffix of a kernel's instance for the MIOpen data type `t` (`_f32`, `_f16`, `_bf16`, `_f64`);
/// `miopenStatusUnsupportedOp` for the types the kernels have no instance of.
pub fn suffix(t: u32) -> R<&'static str> {
    Ok(match t {
        miopenFloat => "_f32",
        miopenHalf => "_f16",
        miopenBFloat16 => "_bf16",
        miopenDouble => "_f64",
        _ => return Err(miopenStatusUnsupportedOp),
    })
}

/// A launch shape of `n` threads in blocks of 256, the grid capped where a grid-stride loop covers the rest.
pub fn linear(n: u64) -> Shape {
    Shape::linear(n.min(65535 * 256), 256)
}

/// Launches `name` of `kernels` with `shape` on the handle's stream.
///
/// # Safety
/// `args` are the kernel's parameters in order, each of its type; the memory they refer to is valid for what the
/// kernel does with it.
pub unsafe fn launch(kernels: &Kernels, h: &Handle, name: &str, shape: Shape, args: &[*const c_void]) -> R {
    // SAFETY: the caller's.
    unsafe { kernels.launch(name, shape, h.stream, args) }.map_err(|e| {
        if zlocm_entry::tracing() {
            eprintln!("zlocm: MIOpen: launching {name}: CUDA error {e}");
        }
        miopenStatusInternalError
    })
}

/// `y = alpha * x + beta * y` element by element over two tensors of the same lengths, any strides.
pub fn copy_scaled(h: &Handle, x: &TensorDesc, xp: u64, y: &TensorDesc, yp: u64, alpha: f32, beta: f32) -> R {
    if x.lens != y.lens || x.dtype != y.dtype {
        return Err(miopenStatusBadParm);
    }
    let (xi, yi) = (TensorInfo::of(x)?, TensorInfo::of(y)?);
    let name = format!("copy_scaled{}", suffix(y.dtype)?);
    // SAFETY: `xp` and `yp` are the tensors' device memory.
    unsafe { launch(&UTIL, h, &name, linear(yi.numel()), &zlocm_kernels::args![xi, xp, yi, yp, alpha, beta]) }
}
