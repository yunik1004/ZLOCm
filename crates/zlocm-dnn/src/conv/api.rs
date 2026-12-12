//! MIOpen's convolution operations over `algo`.

use super::algo::{self, Buffers, Dir, Perf, Problem};
use super::desc::{ConvDesc, conv};
use crate::entry::{BAD_PARM, R, Status, check, deref, status};
use crate::handle::{Handle, handle};
use crate::tensor::{TensorDesc, tensor};
use std::collections::HashMap;
use std::ffi::{c_int, c_void};
use std::sync::Mutex;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::*;

/// What a MIOpen call names: forward (`y` from `x`), backward data (`dx` from `dy`) or backward weights.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Op {
    Forward,
    BackwardData,
    BackwardWeights,
}

/// The cuDNN problem of a MIOpen call on `a`, `w`, `b`: forward (x, w, y), backward data (dy, w, dx) or backward
/// weights (dy, x, dw, passed as a = dy, b = x, w = dw), with the pointers in cuDNN's roles (x, w, y).
pub(crate) fn problem(op: Op, c: &ConvDesc, a: &TensorDesc, w: &TensorDesc, b: &TensorDesc) -> R<Problem> {
    check(c.spatial() + 2 == w.lens.len(), "filter dimensions do not match the convolution")?;
    let t = c.transposed();
    let (dir, x, y) = match (op, t) {
        (Op::Forward, false) => (Dir::Fwd, a, b),
        (Op::Forward, true) => (Dir::BwdData, b, a),
        (Op::BackwardData, false) => (Dir::BwdData, b, a),
        (Op::BackwardData, true) => (Dir::Fwd, a, b),
        (Op::BackwardWeights, false) => (Dir::BwdFilter, b, a),
        (Op::BackwardWeights, true) => (Dir::BwdFilter, a, b),
    };
    check(x.lens.len() == w.lens.len() && y.lens.len() == w.lens.len(), "tensor dimensions differ")?;
    check(x.lens[0] == y.lens[0], "batch sizes differ")?;
    Ok(Problem { dir, x: x.clone(), w: w.clone(), y: y.clone(), conv: c.clone() })
}

/// Pointers `pa`, `pw`, `pb` of a MIOpen call as cuDNN's x, w, y.
pub(crate) fn buffers(op: Op, transposed: bool, pa: u64, pw: u64, pb: u64, ws: *mut c_void, ws_size: usize) -> Buffers {
    let (x, y) = match (op, transposed) {
        (Op::Forward, false) | (Op::BackwardData, true) | (Op::BackwardWeights, true) => (pa, pb),
        _ => (pb, pa),
    };
    Buffers { x, w: pw, y, ws: ws as u64, ws_size: if ws.is_null() { 0 } else { ws_size } }
}

/// The scaling factor at `p` for data of type `t`: double for double data (as torch passes it), float else.
pub fn scale(p: *const c_void, t: u32, default: f64) -> f64 {
    if p.is_null() {
        return default;
    }
    // SAFETY: a scaling factor of the data's precision (the API's contract).
    unsafe { if t == miopenDouble { *p.cast::<f64>() } else { f64::from(*p.cast::<f32>()) } }
}

/// The cuDNN algorithm Find chose for each MIOpen algorithm class of a problem, by problem key.
static FOUND: Mutex<Option<HashMap<(String, u32), u32>>> = Mutex::new(None);

fn found_key(p: &Problem) -> String {
    format!(
        "{:?}|{:?}|{:?}|{:?}|{:?}",
        p.dir,
        (&p.x.lens, &p.x.strides),
        (&p.w.lens, &p.w.strides),
        (&p.y.lens, &p.y.strides),
        p.conv
    )
}

fn workspace_size(
    op: Op,
    h: miopenHandle_t,
    c: miopenConvolutionDescriptor_t,
    a: miopenTensorDescriptor_t,
    w: miopenTensorDescriptor_t,
    b: miopenTensorDescriptor_t,
    size: Option<&mut usize>,
) -> Status {
    status((|| {
        let size = deref(size)?;
        let p = problem(op, conv(c)?, tensor(a)?, tensor(w)?, tensor(b)?)?;
        *size = p.max_workspace(handle(h)?);
        Ok(())
    })())
}

/// MIOpen's Find: cuDNN's benchmark when the search is exhaustive or the find mode is normal or trust-verify, its
/// heuristics otherwise (MIOpen's fast and hybrid modes do not run kernels either); one result per algorithm class,
/// best first.
#[allow(clippy::too_many_arguments)]
fn find(
    op: Op,
    h: miopenHandle_t,
    c: miopenConvolutionDescriptor_t,
    a: miopenTensorDescriptor_t,
    pa: u64,
    w: miopenTensorDescriptor_t,
    pw: u64,
    b: miopenTensorDescriptor_t,
    pb: u64,
    request: c_int,
    returned: Option<&mut c_int>,
    results: *mut miopenConvAlgoPerf_t,
    ws: *mut c_void,
    ws_size: usize,
    exhaustive: bool,
) -> Status {
    status((|| {
        let returned = deref(returned)?;
        check(request >= 1 && !results.is_null(), "no room for results")?;
        let cd = conv(c)?;
        let p = problem(op, cd, tensor(a)?, tensor(w)?, tensor(b)?)?;
        let hd = handle(h)?;
        let bufs = buffers(op, cd.transposed(), pa, pw, pb, ws, ws_size);
        let benchmark = exhaustive || matches!(cd.find_mode, 1 | 6 | 7) || handle(h)?.searching();
        let perf: Vec<Perf> = hd.timed(|hd| {
            let mut v = if benchmark { p.find(hd, bufs)? } else { p.heuristics(hd) };
            v.retain(|q| p.workspace(hd, q.algo).is_ok_and(|s| s <= bufs.ws_size));
            Ok(v)
        })?;
        let mut out: Vec<(u32, u32, f32, usize)> = Vec::new();
        for q in &perf {
            let class = algo::class(p.dir, q.algo);
            if !out.iter().any(|o| o.0 == class) {
                let mem = p.workspace(hd, q.algo)?;
                out.push((class, q.algo, if q.time > 0.0 { q.time } else { 0.0 }, mem));
            }
        }
        if out.is_empty() {
            out.push((algo::class(p.dir, algo::DIRECT), algo::DIRECT, 0.0, 0));
        }
        out.truncate(request as usize);
        let key = found_key(&p);
        let mut found = FOUND.lock().unwrap_or_else(|e| e.into_inner());
        let found = found.get_or_insert_default();
        // SAFETY: `results` has room for `request` entries (the API's contract).
        let results = unsafe { std::slice::from_raw_parts_mut(results, out.len()) };
        for (r, &(class, a, time, mem)) in results.iter_mut().zip(&out) {
            found.insert((key.clone(), class), a);
            *r = miopenConvAlgoPerf_t::default();
            // The three algorithm enums share their values; the union is written through its forward member.
            r.__bindgen_anon_1.fwd_algo = class;
            r.time = time;
            r.memory = mem;
        }
        *returned = out.len() as c_int;
        Ok(())
    })())
}

/// Runs a MIOpen operation with algorithm class `class`: the algorithm Find chose for it, else cuDNN's best one of
/// the class that fits the workspace, else any that fits, else the direct kernels.
#[allow(clippy::too_many_arguments)]
fn run(
    op: Op,
    h: miopenHandle_t,
    alpha: *const c_void,
    c: miopenConvolutionDescriptor_t,
    a: miopenTensorDescriptor_t,
    pa: u64,
    w: miopenTensorDescriptor_t,
    pw: u64,
    b: miopenTensorDescriptor_t,
    pb: u64,
    class: u32,
    beta: *const c_void,
    ws: *mut c_void,
    ws_size: usize,
) -> Status {
    status((|| {
        let cd = conv(c)?;
        let p = problem(op, cd, tensor(a)?, tensor(w)?, tensor(b)?)?;
        check(pa != 0 && pw != 0 && pb != 0, "null tensor")?;
        let t = p.x.dtype;
        let (al, be) = (scale(alpha, t, 1.0), scale(beta, t, 0.0));
        let bufs = buffers(op, cd.transposed(), pa, pw, pb, ws, ws_size);
        let hd = handle(h)?;
        let chosen = FOUND
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_or_insert_default()
            .get(&(found_key(&p), class))
            .copied();
        hd.timed(|hd| {
            let mut algos = p.candidates(hd, Some(class), bufs.ws_size);
            if let Some(a) = chosen
                && p.workspace(hd, a).is_ok_and(|s| s <= bufs.ws_size)
            {
                algos.insert(0, a);
            }
            p.run(hd, &algos, bufs, al, be)
        })
    })())
}

/// The solutions of a problem, best first: cuDNN's algorithms (heuristic order), then zlocm's direct kernels.
pub(crate) fn solutions(p: &Problem, h: &mut Handle) -> Vec<miopenConvSolution_t> {
    let mut v: Vec<miopenConvSolution_t> = p
        .heuristics(h)
        .iter()
        .filter_map(|q| {
            Some(miopenConvSolution_t {
                time: if q.time > 0.0 { q.time } else { -1.0 },
                workspace_size: p.workspace(h, q.algo).ok()?,
                solution_id: algo::solution_id(p.dir, q.algo),
                algorithm: algo::class(p.dir, q.algo),
            })
        })
        .collect();
    v.push(miopenConvSolution_t {
        time: -1.0,
        workspace_size: 0,
        solution_id: algo::solution_id(p.dir, algo::DIRECT),
        algorithm: algo::class(p.dir, algo::DIRECT),
    });
    v
}

fn solution_count(
    op: Op,
    h: miopenHandle_t,
    c: miopenConvolutionDescriptor_t,
    a: miopenTensorDescriptor_t,
    w: miopenTensorDescriptor_t,
    b: miopenTensorDescriptor_t,
    count: Option<&mut usize>,
) -> Status {
    status((|| {
        let count = deref(count)?;
        let p = problem(op, conv(c)?, tensor(a)?, tensor(w)?, tensor(b)?)?;
        *count = solutions(&p, handle(h)?).len();
        Ok(())
    })())
}

#[allow(clippy::too_many_arguments)]
fn get_solutions(
    op: Op,
    h: miopenHandle_t,
    c: miopenConvolutionDescriptor_t,
    a: miopenTensorDescriptor_t,
    w: miopenTensorDescriptor_t,
    b: miopenTensorDescriptor_t,
    max: usize,
    count: *mut usize,
    out: *mut miopenConvSolution_t,
) -> Status {
    status((|| {
        let p = problem(op, conv(c)?, tensor(a)?, tensor(w)?, tensor(b)?)?;
        let mut v = solutions(&p, handle(h)?);
        v.truncate(max);
        // SAFETY: each output is null or valid, `out` with room for `max` solutions (the API's contract).
        unsafe {
            if let Some(n) = count.as_mut() {
                *n = v.len();
            }
            if !out.is_null() {
                std::slice::from_raw_parts_mut(out, v.len()).copy_from_slice(&v);
            }
        }
        Ok(())
    })())
}

/// The cuDNN algorithm of a solution id for a problem; `miopenStatusBadParm` for an id of another direction.
pub(crate) fn solution_algo(p: &Problem, id: u64) -> R<u32> {
    match algo::decode_solution(id) {
        Some((d, a)) if d == p.dir => Ok(a),
        _ => Err(BAD_PARM),
    }
}

#[allow(clippy::too_many_arguments)]
fn solution_workspace(
    op: Op,
    h: miopenHandle_t,
    c: miopenConvolutionDescriptor_t,
    a: miopenTensorDescriptor_t,
    w: miopenTensorDescriptor_t,
    b: miopenTensorDescriptor_t,
    id: u64,
    size: Option<&mut usize>,
) -> Status {
    status((|| {
        let size = deref(size)?;
        let p = problem(op, conv(c)?, tensor(a)?, tensor(w)?, tensor(b)?)?;
        let algo = solution_algo(&p, id)?;
        *size = p.workspace(handle(h)?, algo)?;
        Ok(())
    })())
}

fn compile_solution(
    op: Op,
    h: miopenHandle_t,
    c: miopenConvolutionDescriptor_t,
    a: miopenTensorDescriptor_t,
    w: miopenTensorDescriptor_t,
    b: miopenTensorDescriptor_t,
    id: u64,
) -> Status {
    status((|| {
        let p = problem(op, conv(c)?, tensor(a)?, tensor(w)?, tensor(b)?)?;
        let algo = solution_algo(&p, id)?;
        // Nothing to compile: cuDNN's kernels and zlocm's are built; the workspace query checks applicability.
        p.workspace(handle(h)?, algo).map(drop)
    })())
}

#[allow(clippy::too_many_arguments)]
fn immediate(
    op: Op,
    h: miopenHandle_t,
    c: miopenConvolutionDescriptor_t,
    a: miopenTensorDescriptor_t,
    pa: u64,
    w: miopenTensorDescriptor_t,
    pw: u64,
    b: miopenTensorDescriptor_t,
    pb: u64,
    ws: *mut c_void,
    ws_size: usize,
    id: u64,
) -> Status {
    status((|| {
        let cd = conv(c)?;
        let p = problem(op, cd, tensor(a)?, tensor(w)?, tensor(b)?)?;
        check(pa != 0 && pw != 0 && pb != 0, "null tensor")?;
        let algo = solution_algo(&p, id)?;
        let bufs = buffers(op, cd.transposed(), pa, pw, pb, ws, ws_size);
        let hd = handle(h)?;
        check(p.workspace(hd, algo)? <= bufs.ws_size, "workspace too small for the solution")?;
        hd.timed(|hd| p.run_one(hd, algo, bufs, 1.0, 0.0))
    })())
}

pub unsafe fn miopenConvolutionForwardGetWorkSpaceSize(
    h: miopenHandle_t,
    w: miopenTensorDescriptor_t,
    x: miopenTensorDescriptor_t,
    c: miopenConvolutionDescriptor_t,
    y: miopenTensorDescriptor_t,
    size: Option<&mut usize>,
) -> Status {
    workspace_size(Op::Forward, h, c, x, w, y, size)
}

pub unsafe fn miopenConvolutionBackwardDataGetWorkSpaceSize(
    h: miopenHandle_t,
    dy: miopenTensorDescriptor_t,
    w: miopenTensorDescriptor_t,
    c: miopenConvolutionDescriptor_t,
    dx: miopenTensorDescriptor_t,
    size: Option<&mut usize>,
) -> Status {
    workspace_size(Op::BackwardData, h, c, dy, w, dx, size)
}

pub unsafe fn miopenConvolutionBackwardWeightsGetWorkSpaceSize(
    h: miopenHandle_t,
    dy: miopenTensorDescriptor_t,
    x: miopenTensorDescriptor_t,
    c: miopenConvolutionDescriptor_t,
    dw: miopenTensorDescriptor_t,
    size: Option<&mut usize>,
) -> Status {
    workspace_size(Op::BackwardWeights, h, c, dy, dw, x, size)
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenFindConvolutionForwardAlgorithm(
    h: miopenHandle_t,
    x: miopenTensorDescriptor_t,
    xp: *const c_void,
    w: miopenTensorDescriptor_t,
    wp: *const c_void,
    c: miopenConvolutionDescriptor_t,
    y: miopenTensorDescriptor_t,
    yp: *mut c_void,
    request: c_int,
    returned: Option<&mut c_int>,
    results: *mut miopenConvAlgoPerf_t,
    ws: *mut c_void,
    ws_size: usize,
    exhaustive: bool,
) -> Status {
    find(
        Op::Forward,
        h,
        c,
        x,
        xp as u64,
        w,
        wp as u64,
        y,
        yp as u64,
        request,
        returned,
        results,
        ws,
        ws_size,
        exhaustive,
    )
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenFindConvolutionBackwardDataAlgorithm(
    h: miopenHandle_t,
    dy: miopenTensorDescriptor_t,
    dyp: *const c_void,
    w: miopenTensorDescriptor_t,
    wp: *const c_void,
    c: miopenConvolutionDescriptor_t,
    dx: miopenTensorDescriptor_t,
    dxp: *mut c_void,
    request: c_int,
    returned: Option<&mut c_int>,
    results: *mut miopenConvAlgoPerf_t,
    ws: *mut c_void,
    ws_size: usize,
    exhaustive: bool,
) -> Status {
    find(
        Op::BackwardData,
        h,
        c,
        dy,
        dyp as u64,
        w,
        wp as u64,
        dx,
        dxp as u64,
        request,
        returned,
        results,
        ws,
        ws_size,
        exhaustive,
    )
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenFindConvolutionBackwardWeightsAlgorithm(
    h: miopenHandle_t,
    dy: miopenTensorDescriptor_t,
    dyp: *const c_void,
    x: miopenTensorDescriptor_t,
    xp: *const c_void,
    c: miopenConvolutionDescriptor_t,
    dw: miopenTensorDescriptor_t,
    dwp: *mut c_void,
    request: c_int,
    returned: Option<&mut c_int>,
    results: *mut miopenConvAlgoPerf_t,
    ws: *mut c_void,
    ws_size: usize,
    exhaustive: bool,
) -> Status {
    find(
        Op::BackwardWeights,
        h,
        c,
        dy,
        dyp as u64,
        dw,
        dwp as u64,
        x,
        xp as u64,
        request,
        returned,
        results,
        ws,
        ws_size,
        exhaustive,
    )
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenConvolutionForward(
    h: miopenHandle_t,
    alpha: *const c_void,
    x: miopenTensorDescriptor_t,
    xp: *const c_void,
    w: miopenTensorDescriptor_t,
    wp: *const c_void,
    c: miopenConvolutionDescriptor_t,
    algo: miopenConvFwdAlgorithm_t::Type,
    beta: *const c_void,
    y: miopenTensorDescriptor_t,
    yp: *mut c_void,
    ws: *mut c_void,
    ws_size: usize,
) -> Status {
    run(Op::Forward, h, alpha, c, x, xp as u64, w, wp as u64, y, yp as u64, algo, beta, ws, ws_size)
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenConvolutionBackwardData(
    h: miopenHandle_t,
    alpha: *const c_void,
    dy: miopenTensorDescriptor_t,
    dyp: *const c_void,
    w: miopenTensorDescriptor_t,
    wp: *const c_void,
    c: miopenConvolutionDescriptor_t,
    algo: miopenConvBwdDataAlgorithm_t::Type,
    beta: *const c_void,
    dx: miopenTensorDescriptor_t,
    dxp: *mut c_void,
    ws: *mut c_void,
    ws_size: usize,
) -> Status {
    // miopenTransposeBwdDataAlgoGEMM (4) is a GEMM.
    let class = if algo == 4 { 0 } else { algo };
    run(Op::BackwardData, h, alpha, c, dy, dyp as u64, w, wp as u64, dx, dxp as u64, class, beta, ws, ws_size)
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenConvolutionBackwardWeights(
    h: miopenHandle_t,
    alpha: *const c_void,
    dy: miopenTensorDescriptor_t,
    dyp: *const c_void,
    x: miopenTensorDescriptor_t,
    xp: *const c_void,
    c: miopenConvolutionDescriptor_t,
    algo: miopenConvBwdWeightsAlgorithm_t::Type,
    beta: *const c_void,
    dw: miopenTensorDescriptor_t,
    dwp: *mut c_void,
    ws: *mut c_void,
    ws_size: usize,
) -> Status {
    run(Op::BackwardWeights, h, alpha, c, dy, dyp as u64, dw, dwp as u64, x, xp as u64, algo, beta, ws, ws_size)
}

pub unsafe fn miopenConvolutionForwardGetSolutionCount(
    h: miopenHandle_t,
    w: miopenTensorDescriptor_t,
    x: miopenTensorDescriptor_t,
    c: miopenConvolutionDescriptor_t,
    y: miopenTensorDescriptor_t,
    count: Option<&mut usize>,
) -> Status {
    solution_count(Op::Forward, h, c, x, w, y, count)
}

pub unsafe fn miopenConvolutionBackwardDataGetSolutionCount(
    h: miopenHandle_t,
    dy: miopenTensorDescriptor_t,
    w: miopenTensorDescriptor_t,
    c: miopenConvolutionDescriptor_t,
    dx: miopenTensorDescriptor_t,
    count: Option<&mut usize>,
) -> Status {
    solution_count(Op::BackwardData, h, c, dy, w, dx, count)
}

pub unsafe fn miopenConvolutionBackwardWeightsGetSolutionCount(
    h: miopenHandle_t,
    dy: miopenTensorDescriptor_t,
    x: miopenTensorDescriptor_t,
    c: miopenConvolutionDescriptor_t,
    dw: miopenTensorDescriptor_t,
    count: Option<&mut usize>,
) -> Status {
    solution_count(Op::BackwardWeights, h, c, dy, dw, x, count)
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenConvolutionForwardGetSolution(
    h: miopenHandle_t,
    w: miopenTensorDescriptor_t,
    x: miopenTensorDescriptor_t,
    c: miopenConvolutionDescriptor_t,
    y: miopenTensorDescriptor_t,
    max: usize,
    count: *mut usize,
    out: *mut miopenConvSolution_t,
) -> Status {
    get_solutions(Op::Forward, h, c, x, w, y, max, count, out)
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenConvolutionBackwardDataGetSolution(
    h: miopenHandle_t,
    dy: miopenTensorDescriptor_t,
    w: miopenTensorDescriptor_t,
    c: miopenConvolutionDescriptor_t,
    dx: miopenTensorDescriptor_t,
    max: usize,
    count: *mut usize,
    out: *mut miopenConvSolution_t,
) -> Status {
    get_solutions(Op::BackwardData, h, c, dy, w, dx, max, count, out)
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenConvolutionBackwardWeightsGetSolution(
    h: miopenHandle_t,
    dy: miopenTensorDescriptor_t,
    x: miopenTensorDescriptor_t,
    c: miopenConvolutionDescriptor_t,
    dw: miopenTensorDescriptor_t,
    max: usize,
    count: *mut usize,
    out: *mut miopenConvSolution_t,
) -> Status {
    get_solutions(Op::BackwardWeights, h, c, dy, dw, x, max, count, out)
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenConvolutionForwardGetSolutionWorkspaceSize(
    h: miopenHandle_t,
    w: miopenTensorDescriptor_t,
    x: miopenTensorDescriptor_t,
    c: miopenConvolutionDescriptor_t,
    y: miopenTensorDescriptor_t,
    id: u64,
    size: Option<&mut usize>,
) -> Status {
    solution_workspace(Op::Forward, h, c, x, w, y, id, size)
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenConvolutionBackwardDataGetSolutionWorkspaceSize(
    h: miopenHandle_t,
    dy: miopenTensorDescriptor_t,
    w: miopenTensorDescriptor_t,
    c: miopenConvolutionDescriptor_t,
    dx: miopenTensorDescriptor_t,
    id: u64,
    size: Option<&mut usize>,
) -> Status {
    solution_workspace(Op::BackwardData, h, c, dy, w, dx, id, size)
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenConvolutionBackwardWeightsGetSolutionWorkspaceSize(
    h: miopenHandle_t,
    dy: miopenTensorDescriptor_t,
    x: miopenTensorDescriptor_t,
    c: miopenConvolutionDescriptor_t,
    dw: miopenTensorDescriptor_t,
    id: u64,
    size: Option<&mut usize>,
) -> Status {
    solution_workspace(Op::BackwardWeights, h, c, dy, dw, x, id, size)
}

pub unsafe fn miopenConvolutionForwardCompileSolution(
    h: miopenHandle_t,
    w: miopenTensorDescriptor_t,
    x: miopenTensorDescriptor_t,
    c: miopenConvolutionDescriptor_t,
    y: miopenTensorDescriptor_t,
    id: u64,
) -> Status {
    compile_solution(Op::Forward, h, c, x, w, y, id)
}

pub unsafe fn miopenConvolutionBackwardDataCompileSolution(
    h: miopenHandle_t,
    dy: miopenTensorDescriptor_t,
    w: miopenTensorDescriptor_t,
    c: miopenConvolutionDescriptor_t,
    dx: miopenTensorDescriptor_t,
    id: u64,
) -> Status {
    compile_solution(Op::BackwardData, h, c, dy, w, dx, id)
}

pub unsafe fn miopenConvolutionBackwardWeightsCompileSolution(
    h: miopenHandle_t,
    dy: miopenTensorDescriptor_t,
    x: miopenTensorDescriptor_t,
    c: miopenConvolutionDescriptor_t,
    dw: miopenTensorDescriptor_t,
    id: u64,
) -> Status {
    compile_solution(Op::BackwardWeights, h, c, dy, dw, x, id)
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenConvolutionForwardImmediate(
    h: miopenHandle_t,
    w: miopenTensorDescriptor_t,
    wp: *const c_void,
    x: miopenTensorDescriptor_t,
    xp: *const c_void,
    c: miopenConvolutionDescriptor_t,
    y: miopenTensorDescriptor_t,
    yp: *mut c_void,
    ws: *mut c_void,
    ws_size: usize,
    id: u64,
) -> Status {
    immediate(Op::Forward, h, c, x, xp as u64, w, wp as u64, y, yp as u64, ws, ws_size, id)
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenConvolutionBackwardDataImmediate(
    h: miopenHandle_t,
    dy: miopenTensorDescriptor_t,
    dyp: *const c_void,
    w: miopenTensorDescriptor_t,
    wp: *const c_void,
    c: miopenConvolutionDescriptor_t,
    dx: miopenTensorDescriptor_t,
    dxp: *mut c_void,
    ws: *mut c_void,
    ws_size: usize,
    id: u64,
) -> Status {
    immediate(Op::BackwardData, h, c, dy, dyp as u64, w, wp as u64, dx, dxp as u64, ws, ws_size, id)
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenConvolutionBackwardWeightsImmediate(
    h: miopenHandle_t,
    dy: miopenTensorDescriptor_t,
    dyp: *const c_void,
    x: miopenTensorDescriptor_t,
    xp: *const c_void,
    c: miopenConvolutionDescriptor_t,
    dw: miopenTensorDescriptor_t,
    dwp: *mut c_void,
    ws: *mut c_void,
    ws_size: usize,
    id: u64,
) -> Status {
    immediate(Op::BackwardWeights, h, c, dy, dyp as u64, dw, dwp as u64, x, xp as u64, ws, ws_size, id)
}

/// `y = (alpha + beta) * y + alpha * b`: MIOpen's OpTensor add with `y` as both operand and result.
pub unsafe fn miopenConvolutionForwardBias(
    h: miopenHandle_t,
    alpha: *const c_void,
    b: miopenTensorDescriptor_t,
    bp: *const c_void,
    beta: *const c_void,
    y: miopenTensorDescriptor_t,
    yp: *mut c_void,
) -> Status {
    status((|| {
        let (bd, yd) = (tensor(b)?, tensor(y)?);
        check(!bp.is_null() && !yp.is_null(), "null tensor")?;
        let (al, be) = (scale(alpha, yd.dtype, 1.0), scale(beta, yd.dtype, 0.0));
        let hd = handle(h)?;
        hd.timed(|hd| algo::add_tensor(hd, al, bd, bp as u64, al + be, yd, yp as u64))
    })())
}

pub unsafe fn miopenConvolutionBackwardBias(
    h: miopenHandle_t,
    alpha: *const c_void,
    dy: miopenTensorDescriptor_t,
    dyp: *const c_void,
    beta: *const c_void,
    db: miopenTensorDescriptor_t,
    dbp: *mut c_void,
) -> Status {
    status((|| {
        let (dyd, dbd) = (tensor(dy)?, tensor(db)?);
        check(!dyp.is_null() && !dbp.is_null(), "null tensor")?;
        let (al, be) = (scale(alpha, dyd.dtype, 1.0), scale(beta, dyd.dtype, 0.0));
        let hd = handle(h)?;
        hd.timed(|hd| algo::backward_bias(hd, al, dyd, dyp as u64, be, dbd, dbp as u64))
    })())
}
