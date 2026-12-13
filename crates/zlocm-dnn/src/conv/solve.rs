//! MIOpen's convolution search, workspace query and solver runs over gfx950's solvers (`gfx950`): which solvers a
//! Find evaluates and in which find mode (`FindConvolution`, `src/ocl/convolutionocl.cpp:423-541`; `FindCore`,
//! `src/conv/solver_finders.cpp:336-405`), the workspace `GetWorkSpaceSize` reports (`src/convolution.cpp:404-469`),
//! and what each solver runs on: zlocm's ports of MIOpen's kernels (the naive direct and the GEMM solvers), else a
//! cuDNN algorithm of the solver's class that fits the workspace, else the naive direct kernels.

use super::algo::{Buffers, DIRECT, Dir, Problem};
use super::algo::{class_disabled, find_allows};
use super::ck_grouped::AlphaBeta;
use super::finddb::Found;
use super::gemm;
use super::gfx950::{self, Applicable, algorithm};
use crate::entry::R;
use crate::handle::Handle;
use zlocm_dnn_sys::miopenConvAlgorithm_t::*;
use zlocm_dnn_sys::miopenDataType_t::*;

/// The descriptor's find mode (`FindMode::Values`): 1 normal, 2 fast, 3 hybrid, 5 dynamic hybrid, 6 and 7 trust
/// verify.
fn is_fast(mode: i32) -> bool {
    mode == 2
}

fn is_hybrid(mode: i32) -> bool {
    matches!(mode, 3 | 5 | 6 | 7)
}

fn is_dynamic_hybrid(mode: i32) -> bool {
    matches!(mode, 5..=7)
}

/// The solvers a normal Find evaluates: applicable, their class enabled (a finder runs Winograd alone when
/// `IsWinograd3x3SupportedAndFast`), dynamic ones only when `dynamic_only`.
fn find_candidates(p: &Problem, dynamic_only: bool, cus: usize) -> Vec<Applicable> {
    let wino_only = p.dir != Dir::BwdFilter && gfx950::winograd_only(p, cus);
    gfx950::applicable(p, cus)
        .into_iter()
        .filter(|a| !dynamic_only || a.dynamic)
        .filter(|a| {
            let c = algorithm(a.id);
            !class_disabled(c)
                && (!wino_only || c == miopenConvolutionAlgoWinograd)
                && !(c == miopenConvolutionAlgoFFT && p.dir == Dir::BwdFilter)
        })
        .collect()
}

/// The immediate-mode answer a fast or hybrid Find takes instead of searching: the fallback's best solver in the
/// fast mode (or with `MIOPEN_DEBUG_FORCE_IMMED_MODE_FALLBACK`), none in the hybrid modes, whose fallback always
/// leads to a normal Find without a find-db record.
fn immediate_choice(p: &Problem, ws: Option<usize>, cus: usize) -> Option<gfx950::Ranked> {
    let mode = p.conv.find_mode;
    if !(is_fast(mode) || is_hybrid(mode)) {
        return None;
    }
    let (v, _) = gfx950::fallback(p, 1, ws, cus);
    let first = v.first().copied()?;
    (is_fast(mode) || gfx950::force_immediate()).then_some(first)
}

/// `ConvolutionDescriptor::GetWorkSpaceSize`: the fast mode's immediate solver's workspace; otherwise the most any
/// solver a normal Find would evaluate takes (dynamic ones in the dynamic hybrid mode, the Winograd ones alone when
/// the 3x3 Winograd shader is fast). `MIOPEN_FIND_ENFORCE` enforcing something makes the mode normal
/// (`FindMode::IsEnabled`).
pub fn workspace(p: &Problem, cus: usize) -> usize {
    let mode = if (2..=5).contains(&super::finddb::env_enforce()) { 1 } else { p.conv.find_mode };
    if (is_fast(mode) || (is_hybrid(mode) && !matches!(mode, 6 | 7)))
        && let Some(r) = immediate_choice(p, None, cus)
    {
        return r.workspace;
    }
    let dynamic_only = is_hybrid(mode) && !matches!(mode, 6 | 7) && is_dynamic_hybrid(mode);
    find_candidates(p, dynamic_only, cus).iter().map(|a| a.workspace).max().unwrap_or(0)
}

/// Normal Find's search (`FindCore`, `solver_finders.cpp:336-405`) with the buffers `b`: every candidate solver
/// (dynamic ones only in the dynamic hybrid and trust-verify modes) whose workspace fits and that
/// `MIOPEN_DEBUG_FIND_ONLY_SOLVER` leaves, run and timed (`EvaluateInvokers` takes the mean of up to 8 runs; zlocm
/// times one run after a warm-up). Solvers whose executors fail are left out. With whether a solver was left out for
/// want of workspace (`IsEnoughWorkspace` in `EvaluateInvokers`).
pub fn find_core(p: &Problem, h: &mut Handle, b: Buffers) -> R<(Vec<Found>, bool)> {
    let ws = if b.ws == 0 { 0 } else { b.ws_size };
    let mut found: Vec<Found> = Vec::new();
    let mut short = false;
    let cus = crate::newop::compute_units(h)?;
    for a in find_candidates(p, is_dynamic_hybrid(p.conv.find_mode), cus) {
        if !find_allows(a.id)? {
            continue;
        }
        if a.workspace > ws {
            short = true;
            continue;
        }
        // A solver whose invoker cannot be prepared fails the whole Find (`PrepareInvoker` is outside
        // `EvaluateInvokers`' try, `solver_finders.cpp:261-265`): the naive ones where `GetSolution` throws. They
        // are the only direct solvers on gfx950, whose class Find evaluates first.
        prepare(p, a.id)?;
        if run(p, h, a.id, b, 1.0, 0.0).is_err() {
            continue;
        }
        let Ok(time) = h.measure(|h| run(p, h, a.id, b, 1.0, 0.0)) else { continue };
        found.push(Found { solver: a.id, time: time.max(f32::MIN_POSITIVE), workspace: a.workspace });
    }
    Ok((found, short))
}

/// cuDNN's algorithms a solver of class `class` runs on, preferred first.
fn cudnn_algos(dir: Dir, class: u32) -> &'static [u32] {
    match (dir, class) {
        (Dir::Fwd, miopenConvolutionAlgoWinograd) => &[6, 7, 1, 0],
        (Dir::Fwd, miopenConvolutionAlgoFFT) => &[4, 5, 1, 0],
        (Dir::Fwd, miopenConvolutionAlgoGEMM) => &[2, 1, 0],
        (Dir::Fwd, _) => &[1, 0],
        (Dir::BwdData, miopenConvolutionAlgoWinograd) => &[4, 5, 1, 0],
        (Dir::BwdData, miopenConvolutionAlgoFFT) => &[2, 3, 1, 0],
        (Dir::BwdData, _) => &[1, 0],
        (Dir::BwdFilter, miopenConvolutionAlgoWinograd) => &[5, 1, 0, 3],
        (Dir::BwdFilter, miopenConvolutionAlgoDirect) => &[0, 1, 3],
        (Dir::BwdFilter, _) => &[1, 0, 3],
    }
}

/// What the composable-kernel instance solver `id` selects computes, for a CK solver zlocm runs on its port
/// (`conv::ck`, `kernels/conv_ck.cu`), with alpha-beta case `ab`.
fn ck_plan(p: &Problem, id: u64, ab: AlphaBeta) -> Option<super::ck_grouped::Plan> {
    if !matches!(id, 128 | 129 | 137 | 138 | 140 | 141 | 155 | 156) {
        return None;
    }
    super::ck::plan(id, &super::view::View::of(p), ab)
}

/// What preparing solver `id`'s invoker does before it runs (`PrepareInvoker`, `convolutionocl.cpp:195-213`): the
/// naive solvers fail where MIOpen's `GetSolution` throws (`Problem::naive_kernel`: tensors of mixed layouts or
/// types no naive kernel takes); zlocm's other executors need nothing.
pub fn prepare(p: &Problem, id: u64) -> R {
    if matches!(id, 85..=87) {
        p.naive_kernel(false)?;
    }
    Ok(())
}

/// The executors of solver `id`: `None` for zlocm's port of its kernels, else cuDNN's algorithms of its class that
/// cuDNN offers for the problem and that fit `ws` bytes, then the naive direct kernels.
pub fn executors(p: &Problem, h: &mut Handle, id: u64, ws: usize) -> Option<Vec<u32>> {
    if matches!(id, 85..=87) {
        return Some(vec![DIRECT]);
    }
    let cus = crate::newop::compute_units(h).unwrap_or(0);
    if id == 34 && gfx950::applicable_one(p, id, cus).is_some() {
        return None;
    }
    if matches!(id, 37 | 53 | 84 | 107 | 108 | 110)
        && super::asm::available()
        && gfx950::applicable_one(p, id, cus).is_some()
        && (id < 107 || super::gtc::plan(&super::view::View::of(p), cus).is_some())
    {
        return None;
    }
    let ported = matches!(p.x.dtype, miopenFloat | miopenHalf | miopenBFloat16 | miopenDouble | miopenInt8)
        && p.x.dtype == p.w.dtype
        && p.w.dtype == p.y.dtype
        && p.x.cast.is_none()
        && p.w.cast.is_none()
        && p.y.cast.is_none();
    // The int8 forward GEMM solvers' problems: int8 input and filter, float or int32 output (`GemmFwdBase`); the
    // other GEMM solvers take the ported types but int8.
    let int8 = p.x.dtype == miopenInt8
        && p.w.dtype == miopenInt8
        && matches!(p.y.dtype, miopenFloat | miopenInt32)
        && p.x.cast.is_none()
        && p.w.cast.is_none()
        && p.y.cast.is_none();
    let gemm_types = ported && p.x.dtype != miopenInt8;
    let gemm_ported = match id {
        88 | 95..=97 | 101 | 102 => gemm_types,
        89 => int8,
        90 | 91 => gemm_types || int8,
        _ => false,
    };
    if gemm_ported && gfx950::applicable_one(p, id, cus).is_some() {
        return None;
    }
    if ck_plan(p, id, AlphaBeta::Default).is_some() && ported && gfx950::applicable_one(p, id, cus).is_some() {
        return None;
    }
    let offered: Vec<u32> = p.heuristics(h).iter().map(|q| q.algo).collect();
    let mut v: Vec<u32> = cudnn_algos(p.dir, algorithm(id))
        .iter()
        .copied()
        .filter(|a| offered.contains(a) && p.workspace(h, *a).is_ok_and(|s| s <= ws))
        .collect();
    v.push(DIRECT);
    Some(v)
}

/// Runs solver `id` on `b`: `out = alpha * result + beta * out`. zlocm's ports take alpha 1 and beta 0, and the
/// 3-dimensional grouped CK solvers' port the other cases CK's Scale and Bilinear instances support (the instance
/// `HeuristicInit` selects from that case's list); other factors run on its cuDNN executors.
pub fn run(p: &Problem, h: &mut Handle, id: u64, b: Buffers, alpha: f64, beta: f64) -> R {
    let ws = if b.ws == 0 { 0 } else { b.ws_size };
    let default = alpha == 1.0 && beta == 0.0;
    prepare(p, id)?;
    match executors(p, h, id, ws) {
        None if default && id == 34 => {
            let ws = gfx950::applicable_one(p, id, crate::newop::compute_units(h)?).map_or(0, |a| a.workspace);
            super::fft::run(h, p, b, ws)
        }
        None if default && matches!(id, 37 | 53 | 84) => {
            let l = super::wino::launch(id, &super::view::View::of(p), crate::newop::compute_units(h)?);
            super::asm::launch(h, &super::wino::bind(l, p, &b))
        }
        None if default && matches!(id, 107 | 108 | 110) => {
            let plan = super::gtc::plan(&super::view::View::of(p), crate::newop::compute_units(h)?);
            super::gtc::run(h, p, &b, plan.ok_or(zlocm_dnn_sys::miopenStatus_t::miopenStatusInternalError)?)
        }
        None if default => match ck_plan(p, id, AlphaBeta::Default) {
            Some(plan) => super::ck::run(h, p, b, plan, alpha, beta),
            None => gemm::run(h, id, p, b),
        },
        None => {
            let ab = if matches!(id, 138 | 140 | 141) { AlphaBeta::of(alpha, beta) } else { None };
            if let Some(plan) = ab.and_then(|ab| ck_plan(p, id, ab)) {
                return super::ck::run(h, p, b, plan, alpha, beta);
            }
            let mut v: Vec<u32> = cudnn_algos(p.dir, algorithm(id)).to_vec();
            v.push(DIRECT);
            p.run(h, &v, b, alpha, beta)
        }
        Some(v) => p.run(h, &v, b, alpha, beta),
    }
}
