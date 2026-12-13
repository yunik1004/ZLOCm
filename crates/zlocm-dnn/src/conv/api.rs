//! MIOpen's convolution operations over `algo`.

use super::algo::{self, Buffers, Dir, Problem};
use super::desc::{ConvDesc, conv};
use super::{finddb, gfx950, solve};
use crate::entry::{BAD_PARM, R, Status, check, deref, status};
use crate::handle::handle;
use crate::solvers;
use crate::tensor::{TensorDesc, tensor};
use std::ffi::{c_int, c_void};
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenTensorLayout_t::*;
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

/// MIOpen's `ConvolutionDescriptor::ValidateTensors` (`convolutionocl.cpp:698-772`), run by the legacy and immediate
/// calls before anything else: null buffers, an input of fewer than 3 dimensions or tensors of different ranks
/// `miopenStatusBadParm`; x and y of different types unless x is int8, BadParm; with more than one group, the
/// stride left of C (N's for NCHW and NCDHW, W's for NHWC and NDHWC, as MIOpen keeps its strides in NCHW order) of x
/// and of y not a multiple of the group count, BadParm, and a layout other than those `miopenStatusInternalError`.
/// `a`, `w`, `b` in the call's argument order: x is `a` forward and `b` backward, y the other.
fn validate_tensors(op: Op, c: &ConvDesc, a: (&TensorDesc, u64), w: (&TensorDesc, u64), b: (&TensorDesc, u64)) -> R {
    let bad = |line, msg| Err(crate::errors::throw(miopenStatus_t::miopenStatusBadParm, OCL, line, msg));
    let ((x, px), (y, py)) = if op == Op::Forward { (a, b) } else { (b, a) };
    if px == 0 || w.1 == 0 || py == 0 {
        return bad(734, "One of the convolution tensors is null");
    }
    if x.lens.len() < 3 {
        return bad(740, "input tensor's number of dimensions is wrong");
    }
    if x.lens.len() != y.lens.len() || x.lens.len() != w.0.lens.len() {
        return bad(747, "number of dimensions mismatch between input, output and weights tensors");
    }
    if x.dtype != y.dtype && x.dtype != miopenInt8 {
        return bad(754, "input/output tensor data types do not match");
    }
    if c.groups > 1 {
        let g = c.groups as usize;
        for (t, line, what) in [(x, 763, "input"), (y, 769, "output")] {
            let at = match t.layout_enum() {
                Some(l) if l == miopenTensorNCHW || l == miopenTensorNCDHW => 0,
                Some(l) if l == miopenTensorNHWC || l == miopenTensorNDHWC => t.strides.len() - 1,
                _ => {
                    let msg = "Layout not supported for grouped convolution";
                    return Err(crate::errors::throw(miopenStatus_t::miopenStatusInternalError, OCL, 720, msg));
                }
            };
            if !t.strides[at].is_multiple_of(g) {
                return bad(
                    line,
                    &format!("Invalid {what} tensor strides. Channel stride must be a multiple of group count"),
                );
            }
        }
    }
    Ok(())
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

/// MIOpen's `src/ocl/convolutionocl.cpp`, where its convolution calls throw.
const OCL: &str = "ocl/convolutionocl.cpp";

/// The tensors MIOpen's numerics checks of a convolution call read (`crate::check_numerics::conv`), as the operation it
/// runs (a transposed forward one is MIOpen's backward data, and back): forward x, w then y; backward data dy, w then
/// dx; backward weights dy, x then dw. With whether the output is also an input when beta is not 0 (all but forward).
type Checked<'a> = [(&'a TensorDesc, u64, &'static str); 3];
fn numerics_tensors<'a>(
    op: Op,
    transposed: bool,
    a: (&'a TensorDesc, u64),
    w: (&'a TensorDesc, u64),
    b: (&'a TensorDesc, u64),
) -> (Checked<'a>, bool) {
    match (op, transposed) {
        (Op::Forward, false) | (Op::BackwardData, true) => ([(a.0, a.1, "x"), (w.0, w.1, "w"), (b.0, b.1, "y")], false),
        (Op::Forward, true) | (Op::BackwardData, false) => {
            ([(a.0, a.1, "dy"), (w.0, w.1, "w"), (b.0, b.1, "dx")], true)
        }
        (Op::BackwardWeights, _) => ([(a.0, a.1, "dy"), (b.0, b.1, "x"), (w.0, w.1, "dw")], true),
    }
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
        let cus = crate::newop::compute_units(handle(h)?)?;
        *size = solve::workspace(&p, cus);
        Ok(())
    })())
}

/// MIOpen's Find (`finddb::find` over gfx950's solvers, `conv::solve`): one result per algorithm class, best first,
/// each registered on the handle as the invoker of its class, as `EvaluateInvokers` registers the best of each
/// finder. An exhaustive search only tunes MIOpen's tunable solvers, of which zlocm has none.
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
    _exhaustive: bool,
) -> Status {
    status((|| {
        let returned = deref(returned)?;
        check(request >= 1 && !results.is_null(), "no room for results")?;
        check(pa != 0 && pw != 0 && pb != 0, "Buffers cannot be NULL")?;
        let cd = conv(c)?;
        let p = problem(op, cd, tensor(a)?, tensor(w)?, tensor(b)?)?;
        let hd = handle(h)?;
        let bufs = buffers(op, cd.transposed(), pa, pw, pb, ws, ws_size);
        let mut out = hd.timed(|hd| finddb::find(hd, &p, bufs))?;
        algo::compile_only()?;
        if out.is_empty() {
            let line = match p.dir {
                Dir::Fwd => 610,
                Dir::BwdData => 1151,
                Dir::BwdFilter => 1358,
            };
            let msg = "No suitable algorithm was found to execute the required convolution";
            return Err(crate::errors::throw(miopenStatus_t::miopenStatusUnknownError, OCL, line, msg));
        }
        out.truncate(request as usize);
        let key = finddb::network_config(&p);
        // SAFETY: `results` has room for `request` entries (the API's contract).
        let results = unsafe { std::slice::from_raw_parts_mut(results, out.len()) };
        for (r, f) in results.iter_mut().zip(&out) {
            let class = gfx950::algorithm(f.solver);
            hd.invokers.found.insert((key.clone(), class), f.solver);
            *r = miopenConvAlgoPerf_t::default();
            // The three algorithm enums share their values; the union is written through its forward member.
            r.__bindgen_anon_1.fwd_algo = class;
            r.time = f.time;
            r.memory = f.workspace;
        }
        *returned = out.len() as c_int;
        Ok(())
    })())
}

/// Runs a MIOpen operation with algorithm class `class` as `ConvolutionDescriptor::ConvolutionForward` (and the
/// backward ones) do (`convolutionocl.cpp:791-835`): `ValidateTensors` (`validate_tensors`); 2-dimensional problems take alpha 1 and
/// beta 0 only (`ValidateAlphaBeta`, NotImplemented); then the invoker a Find on this handle registered for the
/// problem and the class runs, alone, and without one the call fails ("No invoker was registered", UnknownError).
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
        validate_tensors(op, cd, (tensor(a)?, pa), (tensor(w)?, pw), (tensor(b)?, pb))?;
        let p = problem(op, cd, tensor(a)?, tensor(w)?, tensor(b)?)?;
        let t = p.y.dtype;
        let (al, be) = (scale(alpha, t, 1.0), scale(beta, t, 0.0));
        if cd.spatial() == 2 && !(al == 1.0 && be == 0.0) {
            return Err(miopenStatus_t::miopenStatusNotImplemented);
        }
        let bufs = buffers(op, cd.transposed(), pa, pw, pb, ws, ws_size);
        let hd = handle(h)?;
        let Some(&id) = hd.invokers.found.get(&(finddb::network_config(&p), class)) else {
            let (line, what) = match p.dir {
                Dir::Fwd => (835, "forward"),
                Dir::BwdData => (1229, "backward"),
                Dir::BwdFilter => (1433, "weights"),
            };
            let msg = format!("No invoker was registered for convolution {what}. Was find executed?");
            return Err(crate::errors::throw(miopenStatus_t::miopenStatusUnknownError, OCL, line, &msg));
        };
        let tensors = numerics_tensors(op, cd.transposed(), (tensor(a)?, pa), (tensor(w)?, pw), (tensor(b)?, pb));
        crate::check_numerics::conv(hd, tensors.0, tensors.1 && be != 0.0, |hd| {
            hd.timed(|hd| solve::run(&p, hd, id, bufs, al, be))
        })
    })())
}

/// The solutions of a problem without a find-db record, best first, as `GetSolutionsFallback` gives them
/// (TunaNet's ranking, else the WTI's; `gfx950::fallback`).
pub(crate) fn solutions(p: &Problem, cus: usize) -> Vec<miopenConvSolution_t> {
    let max = solvers::REGISTRY.iter().filter(|e| e.primitive == solvers::CONVOLUTION).count();
    gfx950::fallback(p, max, None, cus)
        .0
        .iter()
        .map(|r| miopenConvSolution_t {
            time: r.time,
            workspace_size: r.workspace,
            solution_id: r.id,
            algorithm: r.algo,
        })
        .collect()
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
        *count = finddb::solution_count(handle(h)?, &p)?;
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
        let (v, _) = finddb::get_solutions(handle(h)?, &p, max, None)?;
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

/// Solver `id` applied to the problem: `miopenStatusBadParm` for an id that is no convolution solver of the problem's
/// direction or one not applicable to the problem (`GetForwardSolutionWorkspaceSize` and the like,
/// `convolutionocl.cpp:1034-1056`).
pub(crate) fn solution_solver(p: &Problem, id: u64, cus: usize) -> R<gfx950::Applicable> {
    check(solvers::is_conv_solver(p.dir, id), "not a convolution solver of the direction")?;
    gfx950::applicable_one(p, id, cus).ok_or(BAD_PARM)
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
        let cus = crate::newop::compute_units(handle(h)?)?;
        *size = solution_solver(&p, id, cus)?.workspace;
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
        let hd = handle(h)?;
        // Nothing to compile: cuDNN's kernels and zlocm's are built. MIOpen prepares the invoker without checking
        // applicability (`CompileSolution`, `convolutionocl.cpp:226-235`).
        check(solvers::is_conv_solver(p.dir, id), "not a convolution solver of the direction")?;
        solve::prepare(&p, id)?;
        finddb::prepared(hd, &p, id);
        Ok(())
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
        validate_tensors(op, cd, (tensor(a)?, pa), (tensor(w)?, pw), (tensor(b)?, pb))?;
        let p = problem(op, cd, tensor(a)?, tensor(w)?, tensor(b)?)?;
        let bufs = buffers(op, cd.transposed(), pa, pw, pb, ws, ws_size);
        let hd = handle(h)?;
        // MIOpen runs the solver's invoker without checking applicability (`LoadOrPrepareInvoker`,
        // `convolutionocl.cpp:213-224`): a solver that does not apply fails where its executors do.
        check(solvers::is_conv_solver(p.dir, id), "not a convolution solver of the direction")?;
        let cus = crate::newop::compute_units(hd)?;
        let need = gfx950::applicable_one(&p, id, cus).map_or(0, |s| s.workspace);
        check(need <= bufs.ws_size, "workspace too small for the solution")?;
        solve::prepare(&p, id)?;
        finddb::prepared(hd, &p, id);
        let tensors = numerics_tensors(op, cd.transposed(), (tensor(a)?, pa), (tensor(w)?, pw), (tensor(b)?, pb));
        crate::check_numerics::conv(hd, tensors.0, false, |hd| hd.timed(|hd| solve::run(&p, hd, id, bufs, 1.0, 0.0)))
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
