//! The non-grouped composable-kernel instances MIOpen's CK solvers search on gfx950, from CK's instance lists
//! (`projects/composablekernel/library/src/tensor_operation_instance/gpu/`), and each device operation's
//! `IsSupportedArgument` over them (the grouped ones: `conv::ck_grouped`). The DL instances the backward-data factory
//! also adds take gfx906, gfx103x, gfx11 and gfx12 only (`device_convnd_bwd_data_nwc_kxc_nwk_dl.hpp:1396`). What the
//! instance each CK solver selects without tuning computes ([`plan`]), and zlocm's port of it (`kernels/conv_ck.cu`,
//! [`run`]): CK's GEMM of the convolution, each output element summed in the instance's blockwise XDL order.

use super::algo::{Buffers, Dir, Problem};
use super::ck_grouped::{AlphaBeta, Ck, Plan, Store};
use super::view::View;
use crate::entry::R;
use crate::handle::Handle;
use crate::kernels::{self, linear};
use crate::tensor::TensorDesc;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_kernels::Kernels;

/// The device operation of an instance.
#[derive(Clone, Copy, PartialEq)]
enum CkOp {
    /// `DeviceConv2dFwdXdl_Input_N_Hi_Wi_C_Weight_K_Y_X_C_Output_N_Ho_Wo_K` (`gridwise_gemm_xdlops_v2r3`).
    FwdV2r3,
    /// `DeviceConv2dFwdXdl_C_Shuffle_Input_N_Hi_Wi_C_Weight_K_Y_X_C_Output_N_Ho_Wo_K`.
    FwdCShuffle,
    /// `DeviceConv2dBwdDataXdl_Input_N_Hi_Wi_C_Weight_K_Y_X_C_Output_N_Ho_Wo_K` and
    /// `DeviceConvNdBwdDataNwcKxcNwk_Xdl` (one GEMM per filter phase).
    BwdV2r3,
}

/// The convolution specialization of an instance.
#[derive(Clone, Copy, PartialEq)]
enum CkSpec {
    Default,
    F1x1P0,
    F1x1S1P0,
    /// `ConvFwdOddC`: the GEMM's K padded to the block's.
    OddC,
}

/// An instance's tile: the GEMM block (`m` x `n`, `k0` x `k1` deep) and the scalars per vector of A's and B's loads
/// and C's store.
struct CkInst {
    op: CkOp,
    ty: u32,
    spec: CkSpec,
    m: usize,
    n: usize,
    k0: usize,
    k1: usize,
    /// The MFMA tile (MPerXDL = NPerXDL).
    xdl: usize,
    a_vec: usize,
    b_vec: usize,
    c_vec: usize,
}

/// The instances of `DeviceConvFwd<2, NHWC, KYXC, NHWK>` (`conv2d_fwd/*_instance.cpp`) and
/// `DeviceConvBwdData<2, NHWC, KYXC, NHWK>` (`conv2d_bwd_data/*_xdl_*_instance.cpp`) in the order
/// `DeviceOperationInstanceFactory::GetInstances` adds them (`convolution_forward.hpp`,
/// `convolution_backward_data.hpp`; half forward: the v2r3 lists, then the C-shuffle ones), each distinct instance
/// once, at its first place.
#[rustfmt::skip]
static LEGACY: &[CkInst] = &[
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::Default, m: 256, n: 128, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::Default, m: 128, n: 256, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::Default, m: 128, n: 128, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::Default, m: 128, n: 64, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::Default, m: 64, n: 128, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::Default, m: 64, n: 64, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::Default, m: 128, n: 32, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::Default, m: 32, n: 128, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::Default, m: 64, n: 32, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::Default, m: 32, n: 64, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1P0, m: 256, n: 128, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1P0, m: 128, n: 256, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1P0, m: 128, n: 128, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1P0, m: 128, n: 64, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1P0, m: 64, n: 128, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1P0, m: 64, n: 64, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1P0, m: 128, n: 32, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1P0, m: 32, n: 128, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1P0, m: 64, n: 32, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1P0, m: 32, n: 64, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1S1P0, m: 256, n: 128, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1S1P0, m: 128, n: 256, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1S1P0, m: 128, n: 128, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1S1P0, m: 128, n: 64, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1S1P0, m: 64, n: 128, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1S1P0, m: 64, n: 64, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1S1P0, m: 128, n: 32, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1S1P0, m: 32, n: 128, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1S1P0, m: 64, n: 32, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1S1P0, m: 32, n: 64, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::Default, m: 256, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::Default, m: 128, n: 256, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::Default, m: 128, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::Default, m: 128, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::Default, m: 64, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::Default, m: 64, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::Default, m: 128, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::Default, m: 32, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::Default, m: 64, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::Default, m: 32, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1P0, m: 256, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1P0, m: 128, n: 256, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1P0, m: 128, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1P0, m: 128, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1P0, m: 64, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1P0, m: 64, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1P0, m: 128, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1P0, m: 32, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1P0, m: 64, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1P0, m: 32, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 256, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 128, n: 256, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 128, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 128, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 64, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 64, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 128, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 32, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 64, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 32, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::Default, m: 256, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::Default, m: 128, n: 256, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::Default, m: 128, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::Default, m: 128, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::Default, m: 64, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::Default, m: 64, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::Default, m: 128, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::Default, m: 32, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::Default, m: 64, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::Default, m: 32, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::F1x1P0, m: 256, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::F1x1P0, m: 128, n: 256, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::F1x1P0, m: 128, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::F1x1P0, m: 128, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::F1x1P0, m: 64, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::F1x1P0, m: 64, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::F1x1P0, m: 128, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::F1x1P0, m: 32, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::F1x1P0, m: 64, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::F1x1P0, m: 32, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 256, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 128, n: 256, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 128, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 128, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 64, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 64, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 128, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 32, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 64, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 32, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::OddC, m: 256, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 1, b_vec: 1, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::OddC, m: 128, n: 256, k0: 4, k1: 8, xdl: 32, a_vec: 1, b_vec: 1, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::OddC, m: 128, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 1, b_vec: 1, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::OddC, m: 128, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 1, b_vec: 1, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::OddC, m: 64, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 1, b_vec: 1, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::OddC, m: 64, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 1, b_vec: 1, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::OddC, m: 128, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 1, b_vec: 1, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::OddC, m: 32, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 1, b_vec: 1, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::OddC, m: 64, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 1, b_vec: 1, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::OddC, m: 32, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 1, b_vec: 1, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::OddC, m: 128, n: 64, k0: 4, k1: 4, xdl: 32, a_vec: 1, b_vec: 1, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::OddC, m: 128, n: 64, k0: 2, k1: 4, xdl: 32, a_vec: 1, b_vec: 1, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::OddC, m: 256, n: 64, k0: 2, k1: 4, xdl: 32, a_vec: 1, b_vec: 1, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::OddC, m: 64, n: 64, k0: 2, k1: 4, xdl: 32, a_vec: 1, b_vec: 1, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::Default, m: 128, n: 128, k0: 4, k1: 16, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::F1x1P0, m: 128, n: 128, k0: 4, k1: 16, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 128, n: 128, k0: 4, k1: 16, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 8 },
    CkInst { op: CkOp::FwdCShuffle, ty: miopenHalf, spec: CkSpec::OddC, m: 128, n: 128, k0: 4, k1: 16, xdl: 32, a_vec: 1, b_vec: 1, c_vec: 8 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::Default, m: 256, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::Default, m: 128, n: 256, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::Default, m: 128, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::Default, m: 128, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::Default, m: 64, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::Default, m: 64, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::Default, m: 128, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::Default, m: 32, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::Default, m: 64, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::Default, m: 32, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1P0, m: 256, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1P0, m: 128, n: 256, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1P0, m: 128, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1P0, m: 128, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1P0, m: 64, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1P0, m: 64, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1P0, m: 128, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1P0, m: 32, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1P0, m: 64, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1P0, m: 32, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1S1P0, m: 256, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1S1P0, m: 128, n: 256, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1S1P0, m: 128, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1S1P0, m: 128, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1S1P0, m: 64, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1S1P0, m: 64, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1S1P0, m: 128, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1S1P0, m: 32, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1S1P0, m: 64, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1S1P0, m: 32, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 8, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::Default, m: 256, n: 128, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::Default, m: 128, n: 256, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::Default, m: 128, n: 128, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::Default, m: 128, n: 64, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::Default, m: 64, n: 128, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::Default, m: 64, n: 64, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::Default, m: 128, n: 32, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::Default, m: 32, n: 128, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::Default, m: 64, n: 32, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::Default, m: 32, n: 64, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1P0, m: 256, n: 128, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1P0, m: 128, n: 256, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1P0, m: 128, n: 128, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1P0, m: 128, n: 64, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1P0, m: 64, n: 128, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1P0, m: 64, n: 64, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1P0, m: 128, n: 32, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1P0, m: 32, n: 128, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1P0, m: 64, n: 32, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1P0, m: 32, n: 64, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1S1P0, m: 256, n: 128, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1S1P0, m: 128, n: 256, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1S1P0, m: 128, n: 128, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1S1P0, m: 128, n: 64, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1S1P0, m: 64, n: 128, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1S1P0, m: 64, n: 64, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1S1P0, m: 128, n: 32, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1S1P0, m: 32, n: 128, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1S1P0, m: 64, n: 32, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::FwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1S1P0, m: 32, n: 64, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 16, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenFloat, spec: CkSpec::Default, m: 256, n: 128, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenFloat, spec: CkSpec::Default, m: 128, n: 256, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenFloat, spec: CkSpec::Default, m: 128, n: 128, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenFloat, spec: CkSpec::Default, m: 128, n: 128, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenFloat, spec: CkSpec::Default, m: 128, n: 64, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenFloat, spec: CkSpec::Default, m: 64, n: 128, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenFloat, spec: CkSpec::Default, m: 64, n: 64, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenFloat, spec: CkSpec::Default, m: 128, n: 64, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 1, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenFloat, spec: CkSpec::Default, m: 64, n: 128, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenFloat, spec: CkSpec::Default, m: 128, n: 32, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 1, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenFloat, spec: CkSpec::Default, m: 32, n: 128, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenFloat, spec: CkSpec::Default, m: 64, n: 32, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenFloat, spec: CkSpec::Default, m: 32, n: 64, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1S1P0, m: 256, n: 128, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1S1P0, m: 128, n: 256, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1S1P0, m: 128, n: 128, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1S1P0, m: 128, n: 128, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1S1P0, m: 128, n: 64, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1S1P0, m: 64, n: 128, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1S1P0, m: 64, n: 64, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1S1P0, m: 128, n: 64, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 1, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1S1P0, m: 64, n: 128, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1S1P0, m: 128, n: 32, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 1, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1S1P0, m: 32, n: 128, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1S1P0, m: 64, n: 32, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenFloat, spec: CkSpec::F1x1S1P0, m: 32, n: 64, k0: 4, k1: 4, xdl: 32, a_vec: 4, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenHalf, spec: CkSpec::Default, m: 256, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenHalf, spec: CkSpec::Default, m: 128, n: 256, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenHalf, spec: CkSpec::Default, m: 128, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenHalf, spec: CkSpec::Default, m: 128, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenHalf, spec: CkSpec::Default, m: 64, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenHalf, spec: CkSpec::Default, m: 32, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenHalf, spec: CkSpec::Default, m: 64, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenHalf, spec: CkSpec::Default, m: 128, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 1, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenHalf, spec: CkSpec::Default, m: 128, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenHalf, spec: CkSpec::Default, m: 64, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenHalf, spec: CkSpec::Default, m: 128, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 1, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenHalf, spec: CkSpec::Default, m: 64, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenHalf, spec: CkSpec::Default, m: 32, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 256, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 128, n: 256, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 128, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 128, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 128, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 64, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 64, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 128, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 1, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 64, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 128, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 1, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 32, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 64, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenHalf, spec: CkSpec::F1x1S1P0, m: 32, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenBFloat16, spec: CkSpec::Default, m: 256, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenBFloat16, spec: CkSpec::Default, m: 128, n: 256, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenBFloat16, spec: CkSpec::Default, m: 128, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenBFloat16, spec: CkSpec::Default, m: 128, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenBFloat16, spec: CkSpec::Default, m: 128, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenBFloat16, spec: CkSpec::Default, m: 64, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenBFloat16, spec: CkSpec::Default, m: 64, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenBFloat16, spec: CkSpec::Default, m: 128, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 1, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenBFloat16, spec: CkSpec::Default, m: 64, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenBFloat16, spec: CkSpec::Default, m: 128, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 1, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenBFloat16, spec: CkSpec::Default, m: 32, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenBFloat16, spec: CkSpec::Default, m: 64, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenBFloat16, spec: CkSpec::Default, m: 32, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1S1P0, m: 256, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1S1P0, m: 128, n: 256, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1S1P0, m: 128, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1S1P0, m: 128, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1S1P0, m: 128, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1S1P0, m: 64, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1S1P0, m: 64, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1S1P0, m: 128, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 1, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1S1P0, m: 64, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1S1P0, m: 128, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 1, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1S1P0, m: 32, n: 128, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1S1P0, m: 64, n: 32, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenBFloat16, spec: CkSpec::F1x1S1P0, m: 32, n: 64, k0: 4, k1: 8, xdl: 32, a_vec: 8, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenInt8, spec: CkSpec::Default, m: 128, n: 256, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenInt8, spec: CkSpec::Default, m: 128, n: 128, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenInt8, spec: CkSpec::Default, m: 256, n: 128, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenInt8, spec: CkSpec::Default, m: 128, n: 64, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenInt8, spec: CkSpec::Default, m: 64, n: 128, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenInt8, spec: CkSpec::Default, m: 64, n: 64, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenInt8, spec: CkSpec::Default, m: 128, n: 64, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 1, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenInt8, spec: CkSpec::Default, m: 64, n: 128, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenInt8, spec: CkSpec::Default, m: 128, n: 32, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 1, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenInt8, spec: CkSpec::Default, m: 32, n: 128, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenInt8, spec: CkSpec::Default, m: 64, n: 32, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenInt8, spec: CkSpec::Default, m: 32, n: 64, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1S1P0, m: 256, n: 128, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1S1P0, m: 128, n: 256, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1S1P0, m: 128, n: 128, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1S1P0, m: 128, n: 64, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1S1P0, m: 64, n: 128, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1S1P0, m: 64, n: 64, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1S1P0, m: 128, n: 64, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 1, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1S1P0, m: 64, n: 128, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1S1P0, m: 128, n: 32, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 1, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1S1P0, m: 32, n: 128, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 4, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1S1P0, m: 64, n: 32, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 2, c_vec: 1 },
    CkInst { op: CkOp::BwdV2r3, ty: miopenInt8, spec: CkSpec::F1x1S1P0, m: 32, n: 64, k0: 4, k1: 16, xdl: 32, a_vec: 16, b_vec: 4, c_vec: 1 },
];

/// Whether `spec` takes the problem (the device operations' `IsSupportedArgument`).
fn spec_ok(spec: CkSpec, v: &View) -> bool {
    let f1 = v.f[1] == 1 && v.f[2] == 1 && v.pad[1] == 0 && v.pad[2] == 0;
    match spec {
        CkSpec::Default | CkSpec::OddC => true,
        CkSpec::F1x1P0 => f1,
        CkSpec::F1x1S1P0 => f1 && v.stride[1] == 1 && v.stride[2] == 1,
    }
}

/// `IsSupportedArgument` of a forward instance: the vector widths divide C (loads) and K (stores), and the GEMM
/// (M = N·Ho·Wo padded to the block, N = K, K = Y·X·C in K1 vectors) passes `CheckValidity`: K a multiple of the
/// block's N, the K0 extent of the block's (`device_conv2d_fwd_xdl_nhwc_kyxc_nhwk.hpp:536-596`,
/// `gridwise_gemm_xdlops_v2r3.hpp:356-389`; the C-shuffle operation's alike).
fn fwd_ok(i: &CkInst, v: &View) -> bool {
    let (c, k) = (v.c, v.k);
    let gemm_k0 = v.f[1] * v.f[2] * c / i.k1;
    spec_ok(i.spec, v)
        && c.is_multiple_of(i.a_vec)
        && c.is_multiple_of(i.b_vec)
        && k.is_multiple_of(i.c_vec)
        && k.is_multiple_of(i.n)
        && (i.spec == CkSpec::OddC || gemm_k0.is_multiple_of(i.k0))
}

/// `IsSupportedArgument` of a backward-data instance (`device_conv2d_bwd_data_xdl_nhwc_kyxc_nhwk.hpp`): K a
/// multiple of A's vector, C of B's and C's, and each filter phase's GEMM (M = N·HTildeSlice·WTildeSlice,
/// N = C, K0 = YDotSlice·XDotSlice·K/K1, unpadded) multiples of the block's.
fn bwd_ok(i: &CkInst, v: &View) -> bool {
    if !(spec_ok(i.spec, v)
        && v.k.is_multiple_of(i.a_vec)
        && v.c.is_multiple_of(i.b_vec)
        && v.c.is_multiple_of(i.c_vec)
        && v.c.is_multiple_of(i.n))
    {
        return false;
    }
    let k0 = v.k / i.k1;
    let axis = |a: usize| {
        let (s, d, f, p) = (v.stride[a], v.dil[a], v.f[a], v.pad[a]);
        let g = gcd(s, d);
        let tilde = s / g;
        let full = v.o[a] + (d * (f - 1)).div_ceil(s);
        let begin = p.saturating_sub(d * (tilde - 1)) / s;
        let end = full.min((p + v.i[a] - 1).div_ceil(s) + 1);
        (tilde, end.saturating_sub(begin), f)
    };
    let ((yt, hs, y), (xt, ws, x)) = (axis(1), axis(2));
    for iy in 0..yt {
        for ix in 0..xt {
            let (yd, xd) = (y.saturating_sub(iy).div_ceil(yt), x.saturating_sub(ix).div_ceil(xt));
            if yd * xd == 0 {
                continue;
            }
            if !(v.n * hs * ws).is_multiple_of(i.m) || !(yd * xd * k0).is_multiple_of(i.k0) {
                return false;
            }
        }
    }
    true
}

fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// The instance the non-grouped forward (128) or backward-data (129) solver runs without tuning: the first of the
/// problem's type that supports it (`PerformanceConfigHipImplicitGemm{Fwd,BwdData}Xdlops::HeuristicInit` takes
/// `valid_kernels[0]`, `FillValidKernelsIDs` keeping the factory's order).
fn legacy_first(v: &View) -> Option<&'static CkInst> {
    LEGACY.iter().filter(|i| i.ty == v.tx).find(|i| match (v.dir, i.op) {
        (Dir::Fwd, CkOp::FwdV2r3 | CkOp::FwdCShuffle) => fwd_ok(i, v),
        (Dir::BwdData, CkOp::BwdV2r3) => bwd_ok(i, v),
        _ => false,
    })
}

/// `IsCKApplicable` for the non-grouped forward (128) and backward-data (129) solvers: some instance of the
/// problem's type takes it.
pub fn legacy_applicable(v: &View) -> bool {
    legacy_first(v).is_some()
}

/// The order an instance's GEMM sums each output element in (`kernels/conv_ck.cu`): K per block, the MFMA operand
/// depth per lane (`KPack`), the values one MFMA takes per lane group (`k_per_blk`) and its lane groups
/// (`num_input_blks`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CkOrder {
    pub kpb: usize,
    pub kpack: usize,
    pub mk: usize,
    pub mg: usize,
}

/// The order of a blockwise XDL GEMM of K per block `kpb` on `xdl` x `xdl` MFMAs of type `ty` whose operands pack
/// `pack` values a lane (`XdlopsGemm`, `xdlops_gemm.hpp`, gfx950's `MfmaSelector`): float `v_mfma_f32_32x32x2f32` /
/// `16x16x4f32`, one value per lane group; half and bfloat16 the double-rate `32x32x16` / `16x16x32` forms
/// (8 values), single-rate (4) when the pack is 4 or less; int8 `32x32x32` / `16x16x64` (16), single-rate (8) when
/// the pack is 8 or less; 2 lane groups at 32 x 32, 4 at 16 x 16. `KPack` is the larger of the pack and the
/// MFMA's values per lane group.
pub fn xdl_order(ty: u32, xdl: usize, kpb: usize, pack: usize) -> CkOrder {
    let mk = match ty {
        miopenHalf | miopenBFloat16 if pack <= 4 => 4,
        miopenHalf | miopenBFloat16 => 8,
        miopenInt8 if pack <= 8 => 8,
        miopenInt8 => 16,
        _ => 1,
    };
    CkOrder { kpb, kpack: pack.max(mk), mk, mg: if xdl == 32 { 2 } else { 4 } }
}

/// What the instance solver `id` selects computes on the problem, with alpha-beta case `ab` (the 3-dimensional
/// grouped solvers' factory); `None` when no instance of it supports the problem or zlocm does not run it.
///
/// - 128, 129: the first supported instance (`legacy_first`, `valid_kernels[0]`); `KPack` is K1
///   (`gridwise_gemm_xdlops_v2r3.hpp:601-615`, and `gridwise_gemm_xdlops_v3r1.hpp:478-494` for the C-shuffle forward).
///   Without the odd-C specialization the GEMM's K must fill whole blocks.
/// - Grouped (137, 138 forward; 155, 141 backward data; 156, 140 backward weights): the instance and split-K
///   `HeuristicInit` selects ([`super::ck_ai::choose`]), as [`super::ck_grouped::plan`] gives its sums.
pub fn plan(id: u64, v: &View, ab: AlphaBeta) -> Option<Plan> {
    if !(v.tx == v.tw && v.tw == v.ty)
        || v.cast
        || !matches!(v.tx, miopenFloat | miopenHalf | miopenBFloat16 | miopenInt8)
    {
        return None;
    }
    match id {
        128 | 129 if ab == AlphaBeta::Default => {
            let i = legacy_first(v)?;
            let kpb = i.k0 * i.k1;
            let gemm_k = match v.dir {
                Dir::Fwd => v.f_sp() * v.c,
                _ => v.k,
            };
            (i.spec == CkSpec::OddC || v.dir != Dir::Fwd || gemm_k.is_multiple_of(kpb)).then(|| Plan {
                order: xdl_order(v.tx, i.xdl, kpb, i.k1),
                kb: 1,
                chunk: 0,
                last: 0,
                store: Store::Set,
            })
        }
        137 | 138 | 140 | 141 | 155 | 156 => {
            let c = super::ck_ai::choose(id, v, ab)?;
            Some(super::ck_grouped::plan(&Ck::of(v), super::ck_grouped::inst(c.inst), c.kb))
        }
        _ => None,
    }
}

/// `struct CkParams` of `kernels/conv_ck.cu`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct CkParams {
    n: i64,
    groups: i64,
    cg: i64,
    kg: i64,
    i: [i64; 3],
    o: [i64; 3],
    f: [i64; 3],
    pad: [i32; 3],
    stride: [i32; 3],
    dil: [i32; 3],
    xs: [i64; 5],
    ws: [i64; 5],
    ys: [i64; 5],
    kpb: i32,
    kpack: i32,
    mk: i32,
    mg: i32,
    kb: i64,
    chunk: i64,
    last: i64,
    store: i32,
    epi: i32,
    early: i32,
    alpha: f32,
    beta: f32,
    z: u64,
    bias: u64,
    lo: f32,
    hi: f32,
}

/// A fusion solver's output operation on the forward convolution's sum (CK's `AddClamp`, `Clamp` and
/// `ScaleAddScaleAddRelu`), with its D tensors' buffers (`z` 0 for none).
#[derive(Clone, Copy, Debug)]
pub enum Fused {
    /// The bias added, then clamped to `[lo, hi]`.
    BiasClamp { bias: u64, lo: f32, hi: f32 },
    /// Clamped to `[lo, hi]`.
    Clamp { lo: f32, hi: f32 },
    /// RELU of `alpha1 * result + alpha2 * z + bias`.
    ScaleAddRelu { alpha1: f32, alpha2: f32, z: u64, bias: u64 },
}

pub(crate) static CK: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/conv_ck.fatbin")));

/// A tensor's element strides as `[n, c, d, h, w]`, the spatial ones right-aligned and absent ones 0 (their
/// lengths are 1).
fn strides5(t: &TensorDesc) -> [i64; 5] {
    let mut out = [0i64; 5];
    let sp = t.strides.len().saturating_sub(2).min(3);
    out[0] = t.strides[0] as i64;
    out[1] = t.strides[1] as i64;
    for d in 0..sp {
        out[5 - sp + d] = t.strides[2 + d] as i64;
    }
    out
}

/// Runs `plan` on `p`, each output element written: `out = alpha * result + beta * out` as CK's Scale (beta 0) and
/// Bilinear operations compute it when not alpha 1 and beta 0. The forward bfloat16 Scale scales the float sum
/// (`DoElementwiseBeforeCShuffle`: no D tensors, a bfloat16 output and an operation other than PassThrough); the
/// other cases apply the operation to the sum converted to the data type.
pub fn run(h: &Handle, p: &Problem, b: Buffers, plan: Plan, alpha: f64, beta: f64) -> R {
    let v = View::of(p);
    let epi = match AlphaBeta::of(alpha, beta) {
        Some(AlphaBeta::Default) => 0,
        Some(AlphaBeta::Scale) => 1,
        Some(AlphaBeta::Bilinear) => 2,
        _ => return Err(zlocm_dnn_sys::miopenStatus_t::miopenStatusInvalidValue),
    };
    let cp = CkParams {
        epi,
        early: (p.dir == Dir::Fwd && v.tx == miopenBFloat16 && epi == 1) as i32,
        alpha: alpha as f32,
        beta: beta as f32,
        ..params(&v, p, &plan)
    };
    launch(h, p, b, cp)
}

/// Runs `plan` on the forward problem `p` with the fusion operation `f` as its output operation. The bfloat16
/// clamp applies to the float sum (`DoElementwiseBeforeCShuffle`, no D tensors); the others apply to the sum
/// converted to the data type.
pub fn run_fused(h: &Handle, p: &Problem, b: Buffers, plan: Plan, f: Fused) -> R {
    let v = View::of(p);
    let base = params(&v, p, &plan);
    let cp = match f {
        Fused::BiasClamp { bias, lo, hi } => CkParams { epi: 3, bias, lo, hi, ..base },
        Fused::Clamp { lo, hi } => CkParams { epi: 4, early: (v.ty == miopenBFloat16) as i32, lo, hi, ..base },
        Fused::ScaleAddRelu { alpha1, alpha2, z, bias } => {
            CkParams { epi: 5, alpha: alpha1, beta: alpha2, z, bias, ..base }
        }
    };
    launch(h, p, b, cp)
}

/// The problem's shape and the plan's order, without an output operation.
fn params(v: &View, p: &Problem, plan: &Plan) -> CkParams {
    let l = |a: [usize; 3]| a.map(|x| x as i64);
    let s = |a: [usize; 3]| a.map(|x| x as i32);
    CkParams {
        n: v.n as i64,
        groups: v.groups as i64,
        cg: v.cg() as i64,
        kg: v.kg() as i64,
        i: l(v.i),
        o: l(v.o),
        f: l(v.f),
        pad: s(v.pad),
        stride: s(v.stride),
        dil: s(v.dil),
        xs: strides5(&p.x),
        ws: strides5(&p.w),
        ys: strides5(&p.y),
        kpb: plan.order.kpb as i32,
        kpack: plan.order.kpack as i32,
        mk: plan.order.mk as i32,
        mg: plan.order.mg as i32,
        kb: plan.kb as i64,
        chunk: plan.chunk as i64,
        last: plan.last as i64,
        store: match plan.store {
            Store::Set => 0,
            Store::AtomicOnZero => 1,
            Store::FloatWorkspace => 2,
        },
        ..CkParams::default()
    }
}

fn launch(h: &Handle, p: &Problem, b: Buffers, cp: CkParams) -> R {
    let v = View::of(p);
    let t = match p.x.dtype {
        miopenInt8 => "_i8",
        d => kernels::suffix(d)?,
    };
    let (name, count) = match p.dir {
        Dir::Fwd => ("ck_fwd", v.n * v.k * v.out_sp()),
        Dir::BwdData => ("ck_bwd", v.n * v.c * v.in_sp()),
        Dir::BwdFilter => ("ck_wrw", v.k * v.cg() * v.f_sp()),
    };
    // The kernels take x, w and y in that order whichever they write.
    let args = zlocm_kernels::args![b.x, b.w, b.y, cp];
    // SAFETY: the buffers are the problem's tensors, addressed by their descriptors' strides.
    unsafe { kernels::launch(&CK, h, &format!("{name}{t}"), linear(count as u64), &args) }
}
