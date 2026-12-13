//! MIOpen 7.2.4's convolution solvers on gfx950 (xdlops, wave64, the composable-kernel instances, the HIP backend's
//! defaults): each solver's `IsApplicable`, `IsDynamic`, `GetWorkspaceSize` and `GetWti`, evaluated in the registry's
//! order (`src/solver.cpp`), and the immediate-mode fallback's ranking of them (`GetSolutionsFallback`,
//! `src/ocl/convolutionocl.cpp:896-1013`): TunaNet's prediction where its model loads and takes the problem, else
//! the WTI. The solvers that apply on gfx950 and are evaluated: `fft` (34), the assembly Winograd `ConvBinWinoRxS<3,2>`
//! (37), `<2,3>` (53) and `ConvBinWinogradRxSf2x3g1` (84), the naive direct ones (85-87), the GEMM ones (88-102),
//! the assembly GTC NHWC implicit GEMMs (107, 108, 110) and the composable-kernel implicit GEMMs (128, 129, 137,
//! 138, 140, 141, 155, 156). The others never apply there: the OpenCL direct and backward-weights, assembly 1x1, 3x3,
//! 5x10 and 7x7, `ConvBinWinograd3x3U`, `ConvBinWinogradRxS` and the multipass and bidirectional Winograd ones take
//! gfx8, gfx90x or gfx11/12 only (WinoRage gfx942 only), as do the static-CK HIP and older assembly implicit GEMMs;
//! the MLIR ones fail `IsMlirSupportedHardware`.

use super::algo::{Dir, Problem};
use super::tunanet;
use super::view::{Layout, View};
use crate::solvers;
use zlocm_dnn_sys::miopenConvAlgorithm_t::*;
use zlocm_dnn_sys::miopenDataType_t::*;

/// An applicable solver: its registry id, workspace and WTI (`wti_approximate_worst`, -2, where it has none,
/// `src/include/miopen/solver.hpp:136-144`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Applicable {
    pub id: u64,
    pub workspace: usize,
    pub wti: f32,
    /// `IsDynamic`.
    pub dynamic: bool,
}

/// `MIOPEN_DEBUG_*` switches: false when the variable is set to a false value (`env::disabled`).
fn disabled(name: &'static str) -> bool {
    crate::env::disabled(name)
}

/// `MIOPEN_DEBUG_*` switches that are off unless set to a true value (`env::enabled`).
fn enabled(name: &'static str) -> bool {
    crate::env::enabled(name)
}

/// The algorithm class of solver `id`.
pub fn algorithm(id: u64) -> u32 {
    solvers::by_id(id).and_then(|e| e.algo).unwrap_or(miopenConvolutionAlgoDirect)
}

// ----- GEMM (src/solver/conv/gemm.cpp, gemm_bwd.cpp, gemm_wrw.cpp, gemm_common.cpp) -----

/// `gemm::MaxMemAllocSz` (`gemm_common.cpp:52-66`): the WORKAROUND_MLOPEN_ISSUE_1430 limit, doubled for float in the
/// "rest" solvers unless `MIOPEN_WORKAROUND_ISSUE_2789` is disabled; gfx950's largest allocation is above it.
fn max_alloc(v: &View, double_fp32: bool) -> usize {
    let limit = 7_287_183_769usize;
    if v.fp32() && double_fp32 && !disabled("MIOPEN_WORKAROUND_ISSUE_2789") { 2 * limit } else { limit }
}

/// `gemm::SlowdownFactor` (`gemm_common.cpp:84-96`).
fn slowdown(n: usize, oper: f64, multiple: f64) -> f64 {
    match n {
        0 => 1.0,
        1 => oper,
        _ => oper * multiple,
    }
}

/// The base checks of the GEMM solvers of `dir` (`GemmFwdBase::IsApplicable`, `gemm.cpp:48-108`, and the backward
/// ones, `gemm_bwd.cpp:48-105`, `gemm_wrw.cpp:44-100`): default layout; int8 forward with float or int32 output; no
/// 8-bit floating or cast tensors.
fn gemm_base(v: &View, dir: Dir) -> bool {
    if v.dir != dir || !v.nchw() {
        return false;
    }
    if dir == Dir::Fwd && v.tx == miopenInt8 && !matches!(v.ty, miopenFloat | miopenInt32) {
        return false;
    }
    if dir != Dir::Fwd && [v.tx, v.tw, v.ty].contains(&miopenInt8) {
        return false;
    }
    // `IsFP8Supported` (`gemm_v2.cpp:271-278`) needs rocBLAS's gemm_ex3, built only below rocBLAS 5 (`:55-62`);
    // MIOpen 7.2.4 ships rocBLAS 5.2.0, so no GEMM solver takes 8-bit floating or cast tensors.
    let fp8 = |t: u32| matches!(t, miopenFloat8_fnuz | miopenBFloat8_fnuz);
    !(v.cast || [v.tx, v.tw, v.ty].into_iter().any(fp8))
}

fn is_1x1(v: &View, stride: usize) -> bool {
    v.f == [1; 3] && v.pad == [0; 3] && v.stride.iter().skip(3 - v.spatial).all(|&s| s == stride)
}

/// `GemmFwdBase::GetWti` (`gemm.cpp:110-183`).
fn gemm_fwd_wti(v: &View) -> f32 {
    let int8 = v.tw == miopenInt8;
    let cast = int8 && v.ty != miopenInt32;
    let (mut nt, mut nt2, mut batched, mut runs, mut mn2nm, mut im2col) = (0, 0, 1, 1, 0, 0);
    if v.is2d() && is_1x1(v, 2) {
        nt = 1;
        nt2 = 1;
        mn2nm = int8 as usize;
        batched = v.groups;
    } else if is_1x1(v, 1) {
        if int8 {
            mn2nm = v.n;
        } else {
            batched = v.groups;
        }
        runs = v.n;
    } else {
        im2col = v.n;
        mn2nm = if int8 { v.n } else { 0 };
        batched = v.groups;
        runs = v.n;
    }
    let w = slowdown(nt, 0.7, 0.9)
        * slowdown(nt2, 0.7, 0.9)
        * slowdown(runs, 0.9, 0.9)
        * slowdown(batched, 1.0, 0.95)
        * slowdown(mn2nm, 0.7, 0.9)
        * slowdown(cast as usize, 0.95, 0.9)
        * slowdown(im2col, 0.4, 0.8);
    w as f32
}

/// `GemmBwdBase::GetWti` (`gemm_bwd.cpp:107-155`).
fn gemm_bwd_wti(v: &View) -> f32 {
    let (set, nt, nt2, batched, runs, col2im) = if v.is2d() && is_1x1(v, 2) {
        (1, 1, 1, v.groups, 1, 0)
    } else if is_1x1(v, 1) {
        (0, 0, 0, v.n, 1, 0)
    } else {
        (0, 0, 0, v.groups, v.n, v.n)
    };
    let w = slowdown(set, 0.95, 0.99)
        * slowdown(nt, 0.7, 0.9)
        * slowdown(nt2, 0.7, 0.9)
        * slowdown(runs, 0.9, 0.9)
        * slowdown(batched, 1.0, 0.95)
        * slowdown(col2im, 0.4, 0.8);
    w as f32
}

/// `GemmWrwBase::GetWti` (`gemm_wrw.cpp:102-145`).
fn gemm_wrw_wti(v: &View) -> f32 {
    let (im2col, batched, seq) = if !is_1x1(v, 1) { (v.n, v.groups, 1) } else { (0, 1, v.groups) };
    let w = 0.7
        * slowdown(v.n, 0.9, 0.9)
        * slowdown(batched, 1.0, 0.95)
        * slowdown(seq, 1.0, 0.9)
        * slowdown(im2col, 0.4, 0.8);
    w as f32
}

/// The workspace GEMM solver `id` takes for `v` (its `GetWorkspaceSize`), 0 when it does not apply.
pub fn gemm_workspace(id: u64, v: &View) -> usize {
    gemm(id, v).map_or(0, |(ws, _)| ws)
}

/// The GEMM solvers (registry ids 88-102): `Some((workspace, wti))` when applicable.
fn gemm(id: u64, v: &View) -> Option<(usize, f32)> {
    let es = v.esize();
    let fwd_rest_ws = || {
        let ws = v.cg() * v.f_sp() * v.out_sp() * crate::tensor::type_size(v.tw) * v.groups;
        let ws = if v.tw == miopenInt8 { 2 * ws } else { ws };
        if ws > max_alloc(v, true) { 0 } else { ws }
    };
    let fwd_0_1 = |v: &View| gemm_base(v, Dir::Fwd) && is_1x1(v, 1) && v.tw != miopenInt8;
    let fwd_0_1_int8_ws = || {
        let ws = v.cg() * v.out_sp() * crate::tensor::type_size(v.tw) * v.groups;
        if ws > max_alloc(v, false) { 0 } else { ws }
    };
    let fwd_0_1_int8 = |v: &View| {
        gemm_base(v, Dir::Fwd)
            && is_1x1(v, 1)
            && !v.cast
            && v.tw == miopenInt8
            && v.groups == 1
            && fwd_0_1_int8_ws() > 0
    };
    let fwd_0_2_ws = || {
        // int8: the GEMM's output after the doubled input, at a whole output element (MIOpen's rounds down, see
        // `gemm.rs`).
        let xt = v.n * v.c * if v.tx == miopenInt8 { 2 } else { 1 } * v.out_sp() * es;
        let xt = if v.tx == miopenInt8 { xt.next_multiple_of(crate::tensor::type_size(v.ty)) } else { xt };
        let ws = xt + v.n * v.k * v.out_sp() * crate::tensor::type_size(v.ty);
        if ws > max_alloc(v, false) { 0 } else { ws }
    };
    let fwd_0_2 = |v: &View| gemm_base(v, Dir::Fwd) && v.is2d() && is_1x1(v, 2) && fwd_0_2_ws() > 0;
    let bwd_s2_ws = || {
        let ws = v.n * v.c * v.out_sp() * es + v.n * v.k * v.out_sp() * es;
        if ws > max_alloc(v, false) { 0 } else { ws }
    };
    let bwd_s2 = |v: &View| gemm_base(v, Dir::BwdData) && v.is2d() && is_1x1(v, 2) && bwd_s2_ws() > 0;
    let bwd_s1 = |v: &View| gemm_base(v, Dir::BwdData) && is_1x1(v, 1);
    let rest_ws = || {
        let ws = v.cg() * v.f_sp() * v.out_sp() * es * v.groups;
        if ws > max_alloc(v, true) { 0 } else { ws }
    };
    let wrw_ws = || {
        let ws = es * v.cg() * v.out_sp() * v.f_sp() * v.groups;
        if ws > max_alloc(v, false) { 0 } else { ws }
    };
    let wrw_1x1 = |v: &View| gemm_base(v, Dir::BwdFilter) && is_1x1(v, 1);
    match id {
        88 => fwd_0_1(v).then(|| (0, gemm_fwd_wti(v))),
        89 => fwd_0_1_int8(v).then(|| (fwd_0_1_int8_ws(), gemm_fwd_wti(v))),
        90 => fwd_0_2(v).then(|| (fwd_0_2_ws(), gemm_fwd_wti(v))),
        91 => (gemm_base(v, Dir::Fwd) && !fwd_0_1(v) && !fwd_0_1_int8(v) && !fwd_0_2(v) && fwd_rest_ws() > 0)
            .then(|| (fwd_rest_ws(), gemm_fwd_wti(v))),
        95 => bwd_s2(v).then(|| (bwd_s2_ws(), gemm_bwd_wti(v))),
        96 => bwd_s1(v).then(|| (0, gemm_bwd_wti(v))),
        97 => (gemm_base(v, Dir::BwdData) && !bwd_s2(v) && !bwd_s1(v) && rest_ws() > 0)
            .then(|| (rest_ws(), gemm_bwd_wti(v))),
        101 => wrw_1x1(v).then(|| (0, gemm_wrw_wti(v))),
        102 => (gemm_base(v, Dir::BwdFilter) && !wrw_1x1(v) && wrw_ws() > 0).then(|| (wrw_ws(), gemm_wrw_wti(v))),
        _ => None,
    }
}

// ----- Direct naive (src/solver/conv/conv_direct_naive_conv_*.cpp) -----

/// `ConvDirectNaiveConv{Fwd,Bwd,Wrw}::IsApplicable` on gfx950 (`conv_direct_naive_conv_fwd.cpp:40-84`,
/// `_bwd.cpp:40-83`, `_wrw.cpp:40-84`): HIP kernels on (`MIOPEN_DEBUG_HIP_KERNELS`, `IsHipKernelsEnabled`, which
/// `AlwaysEnableConvDirectNaive` does not override); default or channels-last layout; float, half or bfloat16
/// throughout, int8 data and filter with int8, int32 or float output (forward only, `IsInt8`), or any tensor 8-bit
/// floating (`IsFp8`, `IsBfp8`); lengths within int; with a cast type anywhere, FNUZ cast types on both tensors the
/// direction tests (forward x and w, backward data dx and w, backward weights x and dy). WTI 0.01.
fn naive(id: u64, v: &View, p: &Problem) -> Option<(usize, f32)> {
    let dir = match id {
        85 => Dir::Fwd,
        86 => Dir::BwdData,
        _ => Dir::BwdFilter,
    };
    if v.dir != dir
        || !super::algo::naive_enabled(dir)
        || disabled("MIOPEN_DEBUG_HIP_KERNELS")
        || !(v.nchw() || v.nhwc())
    {
        return None;
    }
    let any = |t: u32| [v.tx, v.tw, v.ty].contains(&t);
    let int8 = v.tx == miopenInt8 && v.tw == miopenInt8 && matches!(v.ty, miopenInt32 | miopenInt8 | miopenFloat);
    let types = v.all(miopenFloat)
        || v.all(miopenHalf)
        || v.all(miopenBFloat16)
        || (dir == Dir::Fwd && int8)
        || any(miopenFloat8_fnuz)
        || any(miopenBFloat8_fnuz);
    let fits_int = [&p.x, &p.w, &p.y].iter().all(|t| t.lens.iter().all(|&l| l <= i32::MAX as usize));
    if !types || !fits_int {
        return None;
    }
    if v.cast {
        let fnuz = |c: Option<u32>| matches!(c, Some(miopenFloat8_fnuz | miopenBFloat8_fnuz));
        let ok = match dir {
            Dir::Fwd => fnuz(p.x.cast) && fnuz(p.w.cast),
            Dir::BwdData => fnuz(p.x.cast) && fnuz(p.w.cast),
            Dir::BwdFilter => fnuz(p.x.cast) && fnuz(p.y.cast),
        };
        if !ok {
            return None;
        }
    }
    Some((0, 0.01))
}

// ----- Composable kernel (src/solver/conv/conv_hip_implicit_gemm_*xdlops.cpp) -----

/// `MultiBufferWorkspaceTraits::GetSize` (`src/buffer_info.cpp:151-170`): each buffer padded to 256 bytes.
fn multi_buffer(sizes: &[usize]) -> usize {
    sizes.iter().map(|s| (s + 255) & !255).sum()
}

/// `GetCKAlphaBetaWorkspace` for alpha 1 and beta 0 (`implicitgemm_ck_util.hpp:771-783`, through
/// `miopenConvolutionABBackwardWeightsGetWorkSpaceSize`): float weights for half and bfloat16 problems with odd
/// channels or outputs per group.
fn ck_alpha_beta(v: &View) -> usize {
    let odd = |x: usize| !x.is_multiple_of(2);
    if matches!(v.tx, miopenHalf | miopenBFloat16) && (odd(v.cg()) || odd(v.kg())) {
        v.k * v.cg() * v.f_sp() * 4
    } else {
        0
    }
}

/// `GetWorkspaceSizeLayoutTransformConv` (`implicitgemm_ck_util.hpp:798-826`): NHWC needs none but backward
/// weights' (CK's split-K workspace, `GetCKSplitkMaxWorkspaceSize`, else the alpha-beta workspace; the grouped
/// backward-data instances have none for NHWGC); NCHW the three tensors transposed, packed, and that.
fn ck_layout_ws(v: &View) -> usize {
    let wrw = if v.dir == Dir::BwdFilter {
        let ck = super::ck_grouped::max_workspace(&super::ck_grouped::Ck::of(v), super::ck_grouped::AlphaBeta::Default);
        Some(if ck > 0 { ck } else { ck_alpha_beta(v) })
    } else {
        None
    };
    if v.nhwc() {
        return wrw.unwrap_or(0);
    }
    let es = v.esize();
    let mut sizes = vec![v.n * v.c * v.in_sp() * es, v.k * v.cg() * v.f_sp() * es, v.n * v.k * v.out_sp() * es];
    sizes.extend(wrw);
    multi_buffer(&sizes)
}

/// The composable-kernel solvers (gfx950 is on `is_ck_whitelist`, `ck_utility_common.hpp:42-46`). None takes cast
/// tensors: MIOpen's 138, 140 and 156 do (their `IsApplicable` lacks the `IsTensorsCasted` check the others have) and
/// ignore the cast types (`CKArgs` reads lengths and strides only), computing in the tensors' own type; zlocm leaves
/// those problems to the naive solvers, which convert (docs/ARCHITECTURE.md). Whether a CK
/// instance supports the problem (`IsCKApplicable`, alpha 1 and beta 0 as Find poses it): the non-grouped forward
/// and backward-data instances (`conv::ck`) and the grouped lists (`conv::ck_grouped`) evaluated.
fn ck(id: u64, v: &View, p: &Problem) -> Option<(usize, f32)> {
    let det = p.conv.deterministic == 1;
    let mixed = !(v.tx == v.tw && v.tw == v.ty);
    let fits_int = [&p.x, &p.w, &p.y].iter().all(|t| t.lens.iter().all(|&l| l <= i32::MAX as usize));
    let base = |dir: Dir, sp: usize, env: Option<&'static str>| {
        v.dir == dir
            && !env.is_some_and(disabled)
            && !mixed
            && fits_int
            && v.spatial == sp
            && (v.nhwc() || (v.nchw() && v.packed))
    };
    let types = |bf16: bool| matches!(v.tx, miopenHalf | miopenFloat | miopenInt8) || (bf16 && v.tx == miopenBFloat16);
    // The grouped backward data and weights instances of int8 are WMMA kernels only (`library/src/
    // tensor_operation_instance/gpu/grouped_conv{2,3}d_bwd_{data,weight}/wmma`), none of which runs on gfx950.
    let float = |bf16: bool| types(bf16) && v.tx != miopenInt8;
    // `IsIndexRangeLargeEnough` (`implicitgemm_static_ck_util.hpp:44-51`).
    let range = [&p.x, &p.w, &p.y].iter().all(|t| t.elements() * crate::tensor::type_size(t.dtype) < 1 << 31);
    let grouped =
        || !super::ck_grouped::valid(&super::ck_grouped::Ck::of(v), super::ck_grouped::AlphaBeta::Default).is_empty();
    let ok = match id {
        128 => {
            base(Dir::Fwd, 2, Some("MIOPEN_DEBUG_CONV_IMPLICIT_GEMM_HIP_FWD_XDLOPS"))
                && !det
                && v.packed
                && v.nhwc()
                && range
                && !v.cast
                && v.groups == 1
                && types(true)
                && super::ck::legacy_applicable(v)
        }
        129 => {
            base(Dir::BwdData, 2, Some("MIOPEN_DEBUG_CONV_IMPLICIT_GEMM_HIP_BWD_XDLOPS"))
                && !det
                && v.packed
                && v.nhwc()
                && range
                && !v.cast
                && v.groups == 1
                && matches!(v.tx, miopenHalf | miopenFloat | miopenBFloat16)
                && super::ck::legacy_applicable(v)
        }
        137 => {
            base(Dir::Fwd, 2, Some("MIOPEN_DEBUG_GROUP_CONV_IMPLICIT_GEMM_HIP_FWD_XDLOPS"))
                && !det
                && v.packed
                && !v.cast
                && types(true)
                && grouped()
        }
        155 => {
            !enabled("MIOPEN_DEBUG_CONV_IMPLICIT_GEMM_HIP_GROUP_BWD_XDLOPS")
                && base(Dir::BwdData, 2, None)
                && !det
                && !v.cast
                && float(true)
                && grouped()
        }
        156 => {
            base(Dir::BwdFilter, 2, Some("MIOPEN_DEBUG_GROUP_CONV_IMPLICIT_GEMM_HIP_WRW_XDLOPS"))
                && !det
                && !v.cast
                && float(true)
                && grouped()
        }
        138 => {
            base(Dir::Fwd, 3, Some("MIOPEN_DEBUG_3D_CONV_IMPLICIT_GEMM_HIP_FWD_XDLOPS"))
                && !det
                && !v.cast
                && types(true)
                && grouped()
        }
        141 => {
            base(Dir::BwdData, 3, Some("MIOPEN_DEBUG_3D_CONV_IMPLICIT_GEMM_HIP_BWD_XDLOPS"))
                && !v.cast
                && float(true)
                && grouped()
        }
        140 => {
            base(Dir::BwdFilter, 3, Some("MIOPEN_DEBUG_3D_CONV_IMPLICIT_GEMM_HIP_WRW_XDLOPS"))
                && !det
                && !v.cast
                && float(true)
                && grouped()
        }
        _ => false,
    };
    if !ok {
        return None;
    }
    let ws = if matches!(id, 128 | 129) { 0 } else { ck_layout_ws(v) };
    // ConvHipImplicitGemm3DGroupFwdXdlops::GetWti (`conv_hip_implicit_gemm_3d_grouped_fwd_xdlops.cpp:765-790`).
    let wti = if id == 138 && matches!(v.tx, miopenHalf | miopenBFloat16) && v.f != [1; 3] {
        if v.c < 8 && v.n < 4 { 0.00002 } else { 1.0 }
    } else {
        0.02
    };
    Some((ws, wti))
}

// ----- Assembly Winograd RxS (src/solver/conv/conv_winoRxS.cpp) -----

/// MIOpen's view of a problem for the Winograd shaders: `conv::ProblemDescription`'s `in` is x forward and y
/// backward, `out` the other (`problem_description.hpp:113-124`).
struct InOut {
    in_c: usize,
    in_hw: [usize; 2],
    out_c: usize,
    out_hw: [usize; 2],
}

fn in_out(v: &View) -> InOut {
    let (x, y) = ([v.i[1], v.i[2]], [v.o[1], v.o[2]]);
    if v.dir == Dir::Fwd {
        InOut { in_c: v.c, in_hw: x, out_c: v.k, out_hw: y }
    } else {
        InOut { in_c: v.k, in_hw: y, out_c: v.c, out_hw: x }
    }
}

/// `IsShaderConstraintsMetV30` (`conv_winoRxS.cpp:260-289`; V21 serves gfx900 and gfx906 only).
#[allow(clippy::too_many_arguments)]
fn wino_v30(
    v: &View,
    r: usize,
    s: usize,
    c: usize,
    k: usize,
    h: usize,
    w: usize,
    oh: usize,
    ow: usize,
    n: usize,
) -> bool {
    let b16 = 1usize << 16;
    [n, c, h, w, k, s, r, oh, ow, v.pad[2], v.pad[1]].iter().all(|&x| x < b16)
        && h * w < 1 << 29
        && k * r * s < 1 << 28
        && (c + 1) * h * w < 1 << 30
        && (c + 1) * r * s < 1 << 22
        && (k + 1) * oh * ow < 1 << 30
}

/// `IsApplicableBase<Winodata, Winofilter>` (`conv_winoRxS.cpp:657-758`) on gfx950: 2-dimensional, packed, float or
/// half throughout, no cast; stride 1 or 2 alike in height and width, no dilation, NCHW; not a tiny tensor (in
/// height and width at most 6, batch and in channels at most 4, `WORKAROUND_ISSUE_2492_TINY_TENSOR`, unless
/// `MIOPEN_DEBUG_WORKAROUND_ISSUE_2492` is off); backward weights with stride 1; the V30 shader's limits, with
/// backward data's padding `filter - pad - 1` in [0, 2^16). The granularity-loss check is compiled out
/// (`WORKAROUND_ISSUE_2492_GRANULARITY_LOSS 0`).
fn wino_base(v: &View, p: &Problem) -> bool {
    let fits_int = [&p.x, &p.w, &p.y].iter().all(|t| t.lens.iter().all(|&l| l <= i32::MAX as usize));
    let io = in_out(v);
    let (sh, sw) = (v.stride[1], v.stride[2]);
    let ok = v.is2d()
        && v.packed
        && fits_int
        && (v.all(miopenFloat) || v.all(miopenHalf))
        && !v.cast
        && matches!(sw, 1 | 2)
        && sw == sh
        && v.dil[1] == 1
        && v.dil[2] == 1
        && v.nchw();
    if !ok {
        return false;
    }
    if !disabled("MIOPEN_DEBUG_WORKAROUND_ISSUE_2492")
        && io.in_hw[0] <= 6
        && io.in_hw[1] <= 6
        && v.n <= 4
        && io.in_c <= 4
    {
        return false;
    }
    let (cg_in, cg_out) = (io.in_c / v.groups, io.out_c / v.groups);
    let (fy, fx) = (v.f[1], v.f[2]);
    match v.dir {
        Dir::BwdFilter => {
            sw != 2 && wino_v30(v, io.in_hw[0], io.in_hw[1], v.n, cg_in, io.out_hw[0], io.out_hw[1], fy, fx, cg_out)
        }
        dir => {
            if dir == Dir::BwdData {
                let bp = |f: usize, pad: usize| (0..1i64 << 16).contains(&(f as i64 - pad as i64 - 1));
                if !(bp(fx, v.pad[2]) && bp(fy, v.pad[1])) {
                    return false;
                }
            }
            let [h, w] = io.in_hw;
            let [oh, ow] = io.out_hw;
            wino_v30(v, fy, fx, cg_in, cg_out, h, w, oh, ow, v.n)
        }
    }
}

/// `ShaderModel(problem, 2, 3).ComputeWti()` through `GetWtiBase<2, 3>` (`conv_winoRxS.cpp:440-654`), over
/// `UnifiedDescriptionConv2d` (`problem_description.hpp:233-300`) and the device's `cus` compute units
/// (`GetMaxHardwareComputeUnits`, `newop::compute_units` on gfx9): -2 out of the model's
/// scope (groups, strides or dilations other than 1) or when it predicts at most 0.1 million cycles. The function
/// takes the problems `ConvBinWinogradRxSf2x3g1` applies to (one group).
fn wino_f2x3_wti(v: &View, cus: usize) -> f32 {
    let io = in_out(v);
    let wrw = v.dir == Dir::BwdFilter;
    // (R, S, C, K, N, out_h, out_w, output strides U and V, input strides, filter strides)
    let (r, s, c, k, n, oh, ow) = if wrw {
        (io.in_hw[0], io.in_hw[1], v.n, io.in_c / v.groups, io.out_c / v.groups, v.f[1], v.f[2])
    } else {
        (v.f[1], v.f[2], io.in_c / v.groups, io.out_c / v.groups, v.n, io.out_hw[0], io.out_hw[1])
    };
    let fwd = v.dir == Dir::Fwd;
    let (u, vv) = if wrw {
        (v.dil[1], v.dil[2])
    } else if fwd {
        (v.stride[1], v.stride[2])
    } else {
        (1, 1)
    };
    let (ish, isw) = if wrw || fwd { (1, 1) } else { (v.stride[1], v.stride[2]) };
    let (fsh, fsw) = if wrw { (v.stride[1], v.stride[2]) } else { (v.dil[1], v.dil[2]) };
    let dc_macs = (c * n * k) as f64 / 1e6 * ((s * ow).div_ceil(isw) * (r * oh).div_ceil(ish)) as f64;
    if v.groups != 1 || [u, vv, ish, isw, fsh, fsw].iter().any(|&x| x != 1) {
        return -2.0;
    }
    let fp16 = v.all(miopenHalf);
    let (tr, tow) = (3usize, 2usize);
    let round_up = |x: usize, m: usize| x.div_ceil(m) * m;
    // In scope every stride is 1: single mode when S fits a filter tile, no doubled strides.
    let single = s <= tr;
    let s_factor = if single { tr } else { 2 * tr };
    let c_factor = if fp16 { 2 } else { 1 };
    let (rg, sg, cg) = (round_up(r, tr), round_up(s, s_factor), round_up(c, c_factor));
    let kg = k.div_ceil(32);
    let (owg, ohg) = (round_up(ow, tow), round_up(oh, tow));
    let tiles = (n * (ohg / tow) * (owg / tow)).div_ceil(32);
    let works_per_cu = (kg * tiles).div_ceil(cus.max(1));
    let (s_loops, r_loops, c_loops) = (sg / s_factor, rg / tr, cg / c_factor);
    // F(2,3) cost tables, stride 1 (`:584-600`).
    let (cst, fe, ph, be) = if fp16 { (28561, 872, 327, 1852) } else { (23652, 648, 308, 2039) };
    let fe_calls = works_per_cu * s_loops * r_loops;
    let phases = fe_calls * c_loops * if single { 1 } else { 2 };
    let cycles = (cst + fe * fe_calls + ph * phases + be * works_per_cu) as f64 / 1e6;
    if cycles <= 0.1 {
        return -2.0;
    }
    let ideal = dc_macs / (cus.max(1) * 64 * if fp16 { 2 } else { 1 }) as f64;
    (ideal / cycles) as f32
}

/// The Winograd RxS solvers: `ConvBinWinoRxS<3,2>` (37), `<2,3>` (53, which leaves one-group forward and backward
/// data to 84, `WORKAROUND_ISSUE_1681 0`) with no WTI, and `ConvBinWinogradRxSf2x3g1` (84, one group) with the
/// shader model's. No workspace.
fn wino(id: u64, v: &View, p: &Problem, cus: usize) -> Option<(usize, f32)> {
    let ok = match id {
        37 => !disabled("MIOPEN_DEBUG_AMD_WINOGRAD_RXS_F3X2") && wino_base(v, p),
        53 => {
            !disabled("MIOPEN_DEBUG_AMD_WINOGRAD_RXS_F2X3")
                && !(v.groups == 1 && v.dir != Dir::BwdFilter)
                && wino_base(v, p)
        }
        _ => !disabled("MIOPEN_DEBUG_AMD_WINOGRAD_RXS_F2X3_G1") && wino_base(v, p) && v.groups == 1,
    };
    ok.then(|| (0, if id == 84 { wino_f2x3_wti(v, cus) } else { -2.0 }))
}

// ----- FFT (src/solver/conv/fft.cpp) -----

/// `fft::IsApplicable` and `GetWorkspaceSize` (`fft.cpp:113-203`): float NCHW forward or backward data, 2-dimensional,
/// one group, no dilation, batch and outputs 1 to 512, `C * N`, `C * K` and `K * N` multiples of 16, x of 28x28,
/// 27x27, 14x14 or 7x7, a 5x5 filter with pad 2 and stride 1. The workspace holds the transformed tiles
/// (`FFTConvParams::TileSize`, `convolution_fft.hpp:33-53`). Not dynamic; no WTI.
fn fft(v: &View, p: &Problem) -> Option<(usize, f32)> {
    let fits_int = [&p.x, &p.w, &p.y].iter().all(|t| t.lens.iter().all(|&l| l <= i32::MAX as usize));
    let (n, c, k) = (v.n, v.c, v.k);
    let [_, hi, wi] = v.i;
    let ok = v.dir != Dir::BwdFilter
        && v.all(miopenFloat)
        && v.nchw()
        && fits_int
        && v.is2d()
        && v.groups == 1
        && v.dil[1] == 1
        && v.dil[2] == 1
        && (1..=512).contains(&n)
        && (1..=512).contains(&k)
        && (c * n).is_multiple_of(16)
        && (c * k).is_multiple_of(16)
        && (k * n).is_multiple_of(16)
        && hi == wi
        && matches!(hi, 28 | 27 | 14 | 7)
        && v.f[1] == 5
        && v.f[2] == 5
        && v.pad[1] == 2
        && v.pad[2] == 2
        && v.stride[1] == 1
        && v.stride[2] == 1;
    if !ok {
        return None;
    }
    let tile = match hi {
        7 => 12 * (1 + 12 / 2),
        14 => 18 * (1 + 18 / 2),
        _ => 32 * (1 + 32 / 2),
    };
    let temp = if v.dir == Dir::Fwd {
        ((c * n + 64) + (k * c + 64)).max(n * k + 64)
    } else {
        ((n * k + 64) + (k * c + 64)).max(c * n + 64)
    };
    Some((4 * 2 * 2 * tile * temp, -2.0))
}

// ----- Assembly GTC implicit GEMMs (src/solver/conv/conv_asm_implicit_gemm_gtc_{fwd,bwd,wrw}_nhwc.cpp) -----

/// `igemm_split_batch_size` (`src/include/miopen/conv/asm_implicit_gemm.hpp:239-292`): how many parts the batch is
/// split into so that each part's images stay under 4 GiB; 0 when one image does not.
pub(super) fn split_batch(v: &View) -> usize {
    let es = v.esize();
    let image = (v.c * v.i[1] * v.i[2] * es).max(v.k * v.o[1] * v.o[2] * es);
    const MAX: usize = 0xffff_ffff;
    if image >= MAX {
        return 0;
    }
    let n = v.n;
    let mut max_n = MAX / image;
    if max_n > n {
        max_n = n % max_n;
    } else if max_n < n {
        let mut m = n / max_n;
        let sqrt_n = (n as f64).sqrt() as usize;
        while !n.is_multiple_of(max_n) {
            if n.is_multiple_of(m) {
                max_n = n / m;
            } else {
                m += 1;
                if m > sqrt_n {
                    max_n = 1;
                }
            }
        }
    }
    n / max_n
}

/// The GTC NHWC solvers on gfx950 (`IsApplicable` and `GetWorkspaceSize`: forward `..._fwd_nhwc.cpp:822-966`,
/// backward data `..._bwd_nhwc.cpp:969-1097`, backward weights `..._wrw_nhwc.cpp:861-1040`): not deterministic, one
/// group (`WORKAROUND_ISSUE_1979`), 2-dimensional, packed, float, half or bfloat16 throughout, no cast, each image
/// under 4 GiB, and the largest tile's launch bound under 2^32 (threads times batch splits; backward weights:
/// times the kernel's occupancy). Forward also wants NCHW or NHWC and not C <= 4
/// with a dilated filter height (`WORKAROUND_ISSUE_2624`). The workspace: NCHW's three tensors transposed to NHWC
/// unless the transpose is trivial (a transposed dimension of 1, `batched_transpose_sol.cpp:412-421`), and the
/// float buffer half and bfloat16 accumulate in atomically. WTI is the default -2.
fn gtc(id: u64, v: &View, p: &Problem) -> Option<(usize, f32)> {
    let (dir, env) = match id {
        107 => (Dir::Fwd, "MIOPEN_DEBUG_CONV_IMPLICIT_GEMM_ASM_FWD_GTC_XDLOPS_NHWC"),
        108 => (Dir::BwdData, "MIOPEN_DEBUG_CONV_IMPLICIT_GEMM_ASM_BWD_GTC_XDLOPS_NHWC"),
        _ => (Dir::BwdFilter, "MIOPEN_DEBUG_CONV_IMPLICIT_GEMM_ASM_WRW_GTC_XDLOPS_NHWC"),
    };
    let fits_int = [&p.x, &p.w, &p.y].iter().all(|t| t.lens.iter().all(|&l| l <= i32::MAX as usize));
    let adj_dil = |d: usize| if v.f[d] > 1 { v.dil[d] } else { 1 };
    let ok = v.dir == dir
        && !disabled(env)
        && p.conv.deterministic != 1
        && v.groups == 1
        && !(dir == Dir::Fwd && v.c <= 4 && adj_dil(1) > 1)
        && (dir != Dir::Fwd || v.nchw() || v.nhwc())
        && v.is2d()
        && v.packed
        && fits_int
        && [miopenFloat, miopenHalf, miopenBFloat16].iter().any(|&t| v.all(t))
        && !v.cast;
    if !ok {
        return None;
    }
    let splits = split_batch(v);
    if splits == 0 {
        return None;
    }
    let (n, c, k, [_, hi, wi], [_, ho, wo]) = (v.n, v.c, v.k, v.i, v.o);
    let fp32 = v.all(miopenFloat);
    // The launch: threads per block, blocks, and the batch splits (backward weights: the kernel's occupancy).
    let (grid, third) = match dir {
        // The largest tiles: 256 threads, M per block 256, N per block 64 (float) or 128 (`:323-338`).
        Dir::Fwd => ((n / splits * ho * wo).div_ceil(256) * k.div_ceil(if fp32 { 64 } else { 128 }), splits),
        // N per block 64 (float) or 256, one GEMM per stride/dilation phase (`multihead`, `:393-475`).
        Dir::BwdData => {
            let (y, x) = (v.f[1], v.f[2]);
            let stride = |d: usize, o: usize, i: usize, f: usize| {
                if o > 1 {
                    return v.stride[d];
                }
                let right = (adj_dil(d) * (f - 1)) as i64 - i as i64 + 1 - v.pad[d] as i64;
                if right >= 0 { 1 } else { v.stride[d] }
            };
            let (sh, sw) = (stride(1, ho, hi, y), stride(2, wo, wi, x));
            let (dh, dw) = (adj_dil(1), adj_dil(2));
            let gcd = |a: usize, b: usize| {
                let (mut a, mut b) = (a, b);
                while b != 0 {
                    (a, b) = (b, a % b);
                }
                a
            };
            let (yt, xt) = (sh / gcd(sh, dh), sw / gcd(sw, dw));
            let (htd, wtd) = (ho + (dh * (y - 1)).div_ceil(sh), wo + (dw * (x - 1)).div_ceil(sw));
            let hl = (v.pad[1] as i64 - (dh * (yt - 1)) as i64).max(0) as usize / sh;
            let wl = (v.pad[2] as i64 - (dw * (xt - 1)) as i64).max(0) as usize / sw;
            let hr = htd.min((v.pad[1] + hi - 1).div_ceil(sh) + 1);
            let wr = wtd.min((v.pad[2] + wi - 1).div_ceil(sw) + 1);
            let gemm_m = n / splits * hr.saturating_sub(hl) * wr.saturating_sub(wl);
            (gemm_m.div_ceil(256) * c.div_ceil(if fp32 { 64 } else { 256 }) * yt * xt, splits)
        }
        // M per block 256, N per block 128 (float) or 256 over C padded to 8 times the filter (`:320-364`); the
        // occupancy `ComputeKernelOccupancy` gives those tiles (`:366-443`): float 2 (LDS 32 KiB of 64, 128
        // accumulators, 84 VGPRs), half and bfloat16 1 (256 accumulators).
        Dir::BwdFilter => {
            let npb = if fp32 { 128 } else { 256 };
            let gemm_n = (c.div_ceil(8) * 8 * v.f[1] * v.f[2]).div_ceil(npb) * npb;
            (k.div_ceil(256) * gemm_n.div_ceil(npb), if fp32 { 2 } else { 1 })
        }
    };
    if 256 * grid * third > 0xffff_ffff {
        return None;
    }
    let mut sizes = [0usize; 4];
    if v.nchw() {
        let es = v.esize();
        let trans = |nb: usize, ch: usize, sp: usize| if ch == 1 || sp == 1 { 0 } else { es * nb * ch * sp };
        sizes[0] = trans(n, c, hi * wi);
        sizes[1] = trans(k, c, v.f[1] * v.f[2]);
        sizes[2] = trans(n, k, ho * wo);
    }
    if !fp32 {
        sizes[3] = 4 * match dir {
            Dir::Fwd => n * k * ho * wo,
            Dir::BwdData => n * c * hi * wi,
            Dir::BwdFilter => k * c * v.f[1] * v.f[2],
        };
    }
    Some((multi_buffer(&sizes), -2.0))
}

/// Solver `id`'s applicability on gfx950 for the problem: its workspace and WTI.
fn evaluate(id: u64, v: &View, p: &Problem, cus: usize) -> Option<(usize, f32)> {
    match id {
        85..=87 => naive(id, v, p),
        88..=102 => gemm(id, v),
        128 | 129 | 137 | 138 | 140 | 141 | 155 | 156 => ck(id, v, p),
        107 | 108 | 110 => gtc(id, v, p),
        37 | 53 | 84 => wino(id, v, p, cus),
        34 => fft(v, p),
        _ => None,
    }
}

/// Whether solver `id` is dynamic (`IsDynamic`, `src/include/miopen/conv/solvers.hpp`).
pub fn dynamic(id: u64) -> bool {
    matches!(id, 37 | 53 | 84 | 85..=102 | 107 | 108 | 110 | 128 | 129 | 137 | 138 | 140 | 141 | 155 | 156)
}

/// The solvers of the registry applicable to the problem on gfx950, in the registry's order.
pub fn applicable(p: &Problem, cus: usize) -> Vec<Applicable> {
    let v = View::of(p);
    solvers::REGISTRY
        .iter()
        .filter(|e| e.primitive == solvers::CONVOLUTION)
        .filter_map(|e| {
            let (workspace, wti) = evaluate(e.id, &v, p, cus)?;
            Some(Applicable { id: e.id, workspace, wti, dynamic: dynamic(e.id) })
        })
        .collect()
}

/// Solver `id` if it applies to the problem.
pub fn applicable_one(p: &Problem, id: u64, cus: usize) -> Option<Applicable> {
    let v = View::of(p);
    let (workspace, wti) = evaluate(id, &v, p, cus)?;
    Some(Applicable { id, workspace, wti, dynamic: dynamic(id) })
}

/// The problem as TunaNet reads it (`conv::ProblemDescription`'s figures, `ai_heuristics.cpp:455-476`): x's channels
/// and size, y's, the filter, pads, strides, dilations, batch, the input's layout (`In`: dy in the backward
/// directions) and data type, the direction and the groups.
fn features(p: &Problem, v: &View) -> tunanet::Features {
    let lin = if v.dir == Dir::Fwd { v.lx } else { v.ly };
    let s = |a: [usize; 3]| [a[1] as i64, a[2] as i64];
    tunanet::Features {
        spatial: p.conv.spatial(),
        c: v.c,
        ihw: [v.i[1], v.i[2]],
        k: v.k,
        ohw: [v.o[1], v.o[2]],
        fil: [v.f[1], v.f[2]],
        pad: s(v.pad),
        stride: s(v.stride),
        dil: s(v.dil),
        n: v.n,
        layout: match lin {
            Layout::Default => "NCHW",
            Layout::ChannelsLast => "NHWC",
            Layout::Other => "UNKNOWN",
        }
        .into(),
        dtype: if v.dir == Dir::Fwd { v.tx } else { v.ty },
        dir: tunanet::dir_letter(v.dir),
        groups: v.groups,
    }
}

/// A fallback result: solver, time (ms), workspace and algorithm (`miopenConvSolution_t`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ranked {
    pub id: u64,
    pub time: f32,
    pub workspace: usize,
    pub algo: u32,
}

/// Whether the fallback took TunaNet's prediction (`FallbackPath::AI`) or the WTI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Path {
    Ai,
    Wti,
}

/// `GetSolutionsFallback` (`convolutionocl.cpp:896-1013`) without a find-db record: TunaNet's solvers in its order
/// that are enabled, dynamic, applicable and fit the workspace (`ws`, when the caller has one), timed 10 ms per rank;
/// else every dynamic applicable solver with a known WTI, timed 10 / WTI ms; sorted by time (equal times keep the
/// registry's order), at most `max`. Empty under `MIOPEN_DEBUG_CONV_IMMED_FALLBACK` disabled.
pub fn fallback(p: &Problem, max: usize, ws: Option<usize>, cus: usize) -> (Vec<Ranked>, Path) {
    if disabled("MIOPEN_DEBUG_CONV_IMMED_FALLBACK") {
        return (Vec::new(), Path::Wti);
    }
    let all = applicable(p, cus);
    let fits = |a: &Applicable| ws.is_none_or(|w| a.workspace == 0 || a.workspace <= w);
    let mut out: Vec<Ranked> = Vec::new();
    // `PredictSolver`: the device's model, when it loads and takes the problem (`IsProblemSupported`, the last
    // condition one of its solvers applying), ranks its solvers.
    if !disabled("MIOPEN_DEBUG_ENABLE_AI_IMMED_MODE_FALLBACK")
        && let Some(model) = tunanet::device_model()
    {
        let f = features(p, &View::of(p));
        let any = model.solver_names().any(|n| solvers::by_name(n).is_some_and(|e| all.iter().any(|a| a.id == e.id)));
        for id in if model.takes(&f) && any { model.rank(&f).unwrap_or_default() } else { Vec::new() } {
            let algo = algorithm(id);
            let Some(a) = all.iter().find(|a| a.id == id) else { continue };
            if super::algo::class_disabled(algo) || !a.dynamic || !fits(a) {
                continue;
            }
            let time = 10.0 * (out.len() + 1) as f32;
            out.push(Ranked { id: a.id, time, workspace: a.workspace, algo });
        }
    }
    let path = if out.is_empty() { Path::Wti } else { Path::Ai };
    if out.is_empty() {
        for a in &all {
            let algo = algorithm(a.id);
            if super::algo::class_disabled(algo) || !a.dynamic || !fits(a) || a.wti < 0.0 {
                continue;
            }
            let time = if a.wti <= 0.0 { a.wti } else { 10.0 / a.wti };
            out.push(Ranked { id: a.id, time, workspace: a.workspace, algo });
        }
    }
    out.sort_by(|a, b| a.time.total_cmp(&b.time));
    out.truncate(max);
    (out, path)
}

/// `ConvolutionDescriptor::IsWinograd3x3SupportedAndFast` (`convolution.cpp:385-402`): K at least 16 and even, and
/// `ConvBinWinograd3x3U` applicable; then Find runs the Winograd solvers alone.
pub fn winograd_only(p: &Problem, cus: usize) -> bool {
    !disabled("MIOPEN_DEBUG_CONV_WINOGRAD")
        && p.y.lens[1] >= 16
        && p.y.lens[1].is_multiple_of(2)
        && applicable_one(p, 14, cus).is_some()
}

/// Whether `MIOPEN_DEBUG_CONV_*` leaves only the immediate fallback forced (`MIOPEN_DEBUG_FORCE_IMMED_MODE_FALLBACK`).
pub fn force_immediate() -> bool {
    enabled("MIOPEN_DEBUG_FORCE_IMMED_MODE_FALLBACK")
}
