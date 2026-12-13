//! What the modules of MIOpen's classic operations (activation, batch normalization, pooling, LRN, softmax, tensor
//! operations, reductions, dropout, CTC) share: their kernels (`kernels/ops_*.cu`), the scaling factors MIOpen passes
//! as pointers to floats, and cuDNN descriptors of MIOpen tensors.

use crate::cudnn;
use crate::entry::R;
use crate::tensor::TensorDesc;
use std::ffi::c_void;
use zlocm_kernels::Kernels;

/// `kernels/ops_activ.cu`.
pub static ACTIV: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/ops_activ.fatbin")));
/// `kernels/ops_tensor.cu`.
pub static TENSOR: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/ops_tensor.fatbin")));
/// `kernels/ops_optensor.cu`.
pub static OPTENSOR: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/ops_optensor.fatbin")));
/// `kernels/ops_reduce.cu`.
pub static REDUCE: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/ops_reduce.fatbin")));
/// `kernels/ops_softmax.cu`.
pub static SOFTMAX: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/ops_softmax.fatbin")));
/// `kernels/ops_pool.cu`.
pub static POOL: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/ops_pool.fatbin")));
/// `kernels/ops_lrn.cu`.
pub static LRN: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/ops_lrn.fatbin")));
/// `kernels/ops_dropout.cu`.
pub static DROPOUT: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/ops_dropout.fatbin")));
/// `kernels/ops_ctc.cu`.
pub static CTC: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/ops_ctc.fatbin")));

/// The float a MIOpen scaling factor points at, or `default` for a null pointer.
pub fn factor(p: *const c_void, default: f32) -> f32 {
    // SAFETY: a non-null scaling factor points at a float (MIOpen reads them as floats).
    unsafe { p.cast::<f32>().as_ref() }.copied().unwrap_or(default)
}

/// A cuDNN descriptor of `t` with at least 4 dimensions.
pub fn desc(t: &TensorDesc) -> R<cudnn::Tensor> {
    cudnn::Tensor::new(t, 4, None)
}

/// `p` as a device address.
pub fn addr<T>(p: *const T) -> u64 {
    p as u64
}

/// `kernels/ops_bn.cu`.
pub static BN: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/ops_bn.fatbin")));
