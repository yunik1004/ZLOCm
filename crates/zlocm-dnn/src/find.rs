//! MIOpen's find 2.0 API: problems (an operator, a direction and tensor descriptors by argument id), fused problems,
//! find options, solutions (found, run, saved and loaded) and solver ids.
//!
//! Solutions of convolutions are cuDNN's algorithms and zlocm's direct kernels, benchmarked by Find; solutions of
//! the other operators run the operator's MIOpen call; a fused problem runs as a fusion plan (`crate::fusion`).

use crate::conv::api::{Op as ConvOp, buffers as conv_buffers, problem as conv_problem};
use crate::conv::{ConvDesc, conv};
use crate::entry::{BAD_PARM, R, Status, check, deref, status};
use crate::handle::{Handle, Scratch, handle};
use crate::object::{self, Kind};
use crate::ops_find::{self, Operator};
use crate::solvers;
use crate::stdhash::Order;
use crate::tensor::{TensorDesc, tensor};
use std::collections::{BTreeMap, HashMap};
use std::ffi::{c_char, c_int, c_uint, c_void};
use zlocm_dnn_sys::miopenProblemDirection_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_dnn_sys::miopenTensorArgumentId_t::*;
use zlocm_dnn_sys::*;

/// One operator's problem.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub op: Operator,
    pub dir: u32,
    pub tensors: Tensors,
}

/// A problem's tensor descriptors by argument id, iterated in the order of MIOpen's
/// `std::unordered_map<miopenTensorArgumentId_t, TensorDescriptor>` filled in the same order, which its JSON keeps.
#[derive(Clone, Debug, Default)]
pub struct Tensors {
    order: Order<u32>,
    map: BTreeMap<u32, TensorDesc>,
}

impl PartialEq for Tensors {
    fn eq(&self, other: &Self) -> bool {
        self.map == other.map
    }
}

impl Tensors {
    pub fn get(&self, id: &u32) -> Option<&TensorDesc> {
        self.map.get(id)
    }

    pub fn contains_key(&self, id: &u32) -> bool {
        self.map.contains_key(id)
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// Adds descriptor `d` for argument `id` unless it has one (`try_emplace`); whether it was added.
    pub fn insert(&mut self, id: u32, d: TensorDesc) -> bool {
        if !self.order.insert(id, u64::from(id)) {
            return false;
        }
        self.map.insert(id, d);
        true
    }

    /// The descriptors in the map's iteration order.
    pub fn iter(&self) -> impl Iterator<Item = (u32, &TensorDesc)> {
        self.order.iter().map(|&id| (id, &self.map[&id]))
    }
}

/// A problem made with `miopenCreate*Problem`, or problems fused into one with `miopenFuseProblems`.
#[derive(Clone, Debug, PartialEq)]
pub enum Container {
    Single(Problem),
    Fused(Vec<Problem>),
}

impl Kind for Container {
    const TAG: u64 = 0x7a6c_6f63_6d70_7262;
}

/// `miopenFindOptions_t`.
#[derive(Clone, Debug)]
pub struct FindOptions {
    pub tuning: bool,
    pub order: u32,
    pub workspace_limit: usize,
    pub workspace: Option<(u64, usize)>,
    pub tensors: HashMap<u32, u64>,
    /// `miopenSetFindOptionAttachBinaries`: MIOpen attaches its solutions' code objects; zlocm's solutions have none
    /// (cuDNN's algorithms and the direct kernels are no AMD code objects), so they save the same either way.
    pub attach_binaries: bool,
}

impl Default for FindOptions {
    fn default() -> Self {
        Self {
            tuning: false,
            order: miopenFindResultsOrder_t::miopenFindResultsOrderByTime,
            workspace_limit: usize::MAX,
            workspace: None,
            tensors: HashMap::new(),
            attach_binaries: false,
        }
    }
}

impl Kind for FindOptions {
    const TAG: u64 = 0x7a6c_6f63_6d66_6f70;
}

/// A solution: the problem it solves, the solver (an id of MIOpen 7.2.4's registry, `crate::solvers`; 0, MIOpen's
/// invalid id, for a loaded solution of a solver MIOpen 7.2.4 does not name), its measured time and workspace, and
/// what a solution MIOpen saved carried beyond them: its tuning (`perf_cfg`, saved again) and its kernels.
#[derive(Clone, Debug, PartialEq)]
pub struct Solution {
    pub problem: Container,
    pub solver: u64,
    pub time: f32,
    pub workspace: usize,
    pub perf_cfg: Option<String>,
    /// AMD kernels and their code objects (`crate::miopen_ser::Kernel`), kept as loaded; zlocm's own solutions
    /// have none.
    pub kernels: Vec<crate::miopen_ser::Kernel>,
}

impl Solution {
    pub fn new(problem: Container, solver: u64, time: f32, workspace: usize) -> Self {
        Self { problem, solver, time, workspace, perf_cfg: None, kernels: Vec::new() }
    }
}

impl Kind for Solution {
    const TAG: u64 = 0x7a6c_6f63_6d73_6f6c;
}

pub use crate::solvers::ids as solver;

impl Problem {
    pub fn new(op: Operator, dir: u32) -> Self {
        Self { op, dir, tensors: Tensors::default() }
    }

    /// The descriptor of tensor `id`, or `miopenStatusInvalidValue` (MIOpen's "problem is missing" error).
    pub fn tensor(&self, id: u32) -> R<&TensorDesc> {
        self.tensors.get(&id).ok_or(miopenStatusInvalidValue)
    }

    /// The argument the operator reads in its direction (what a fused problem's previous output feeds).
    pub fn input_id(&self) -> u32 {
        let fwd = self.dir == miopenProblemDirectionForward;
        match &self.op {
            Operator::Conv(_) => {
                if fwd {
                    miopenTensorConvolutionX
                } else {
                    miopenTensorConvolutionY
                }
            }
            Operator::Bias => {
                if fwd {
                    miopenTensorBiasX
                } else {
                    miopenTensorBiasY
                }
            }
            Operator::Batchnorm { .. } => {
                if self.dir == miopenProblemDirectionBackward {
                    miopenTensorBatchnormDY
                } else {
                    miopenTensorBatchnormX
                }
            }
            op => ops_find::input_id(op, self.dir),
        }
    }

    /// The argument the operator writes in its direction.
    pub fn output_id(&self) -> u32 {
        let fwd = self.dir == miopenProblemDirectionForward;
        match &self.op {
            Operator::Conv(_) => {
                if fwd {
                    miopenTensorConvolutionY
                } else {
                    miopenTensorConvolutionX
                }
            }
            Operator::Bias => {
                if fwd {
                    miopenTensorBiasY
                } else {
                    miopenTensorBiasX
                }
            }
            Operator::Batchnorm { .. } => {
                if self.dir == miopenProblemDirectionBackward {
                    miopenTensorBatchnormDX
                } else {
                    miopenTensorBatchnormY
                }
            }
            op => ops_find::output_id(op, self.dir),
        }
    }

    /// Registers the output's descriptor from the input's: a convolution's forward output, else the input's shape.
    fn calculate_output(&mut self) -> R {
        let Some(input) = self.tensors.get(&self.input_id()).cloned() else { return Ok(()) };
        let out = match &self.op {
            Operator::Conv(c) => c.output(&input, self.tensor(miopenTensorConvolutionW)?)?,
            _ => input,
        };
        self.tensors.insert(self.output_id(), out);
        Ok(())
    }
}

/// Fills in a fused chain's descriptors: each problem without an input takes the previous one's output, and each
/// with an input and no output gets its output calculated (MIOpen's `PropagateDescriptors`).
fn propagate(problems: &mut [Problem]) -> R {
    for i in 0..problems.len() {
        let (before, rest) = problems.split_at_mut(i);
        let cur = &mut rest[0];
        let (inp, out) = (cur.input_id(), cur.output_id());
        if let Some(prev) = before.last()
            && !cur.tensors.contains_key(&inp)
            && let Some(o) = prev.tensors.get(&prev.output_id())
        {
            cur.tensors.insert(inp, o.clone());
        }
        if cur.tensors.contains_key(&inp) && !cur.tensors.contains_key(&out) {
            cur.calculate_output()?;
        }
    }
    Ok(())
}

pub fn container<'a>(p: miopenProblem_t) -> R<&'a Container> {
    object::get::<Container, _>(p)
}

fn container_mut<'a>(p: miopenProblem_t) -> R<&'a mut Container> {
    object::get_mut::<Container, _>(p)
}

pub fn make_problem(out: Option<&mut miopenProblem_t>, op: Operator, dir: u32) -> Status {
    status(object::create(out, Container::Single(Problem::new(op, dir))))
}

pub fn miopenCreateConvProblem(
    out: Option<&mut miopenProblem_t>,
    c: miopenConvolutionDescriptor_t,
    dir: miopenProblemDirection_t::Type,
) -> Status {
    match conv(c) {
        Ok(c) => make_problem(out, Operator::Conv(c.clone()), dir),
        Err(e) => e,
    }
}

pub fn miopenCreateBiasProblem(out: Option<&mut miopenProblem_t>, dir: miopenProblemDirection_t::Type) -> Status {
    make_problem(out, Operator::Bias, dir)
}

pub fn miopenCreateBatchnormProblem(
    out: Option<&mut miopenProblem_t>,
    mode: miopenBatchNormMode_t::Type,
    running: bool,
    dir: miopenProblemDirection_t::Type,
) -> Status {
    make_problem(out, Operator::Batchnorm { mode, running }, dir)
}

pub fn miopenFuseProblems(p1: miopenProblem_t, p2: miopenProblem_t) -> Status {
    status((|| {
        let second = match container(p2)? {
            Container::Single(p) => vec![p.clone()],
            Container::Fused(v) => v.clone(),
        };
        let first = container_mut(p1)?;
        let mut v = match first {
            Container::Single(p) => vec![p.clone()],
            Container::Fused(v) => std::mem::take(v),
        };
        v.extend(second);
        propagate(&mut v)?;
        *first = Container::Fused(v);
        Ok(())
    })())
}

pub fn miopenDestroyProblem(p: miopenProblem_t) -> Status {
    status(object::destroy::<Container, _>(p))
}

pub fn miopenSetProblemTensorDescriptor(
    p: miopenProblem_t,
    id: miopenTensorArgumentId_t::Type,
    d: miopenTensorDescriptor_t,
) -> Status {
    status((|| {
        let d = tensor(d)?.clone();
        match container_mut(p)? {
            Container::Single(p) => {
                check(!p.tensors.contains_key(&id), "tensor descriptor set twice")?;
                p.tensors.insert(id, d);
                Ok(())
            }
            Container::Fused(_) => Err(BAD_PARM),
        }
    })())
}

fn options_mut<'a>(o: miopenFindOptions_t) -> R<&'a mut FindOptions> {
    object::get_mut::<FindOptions, _>(o)
}

pub fn miopenCreateFindOptions(out: Option<&mut miopenFindOptions_t>) -> Status {
    status(object::create(out, FindOptions::default()))
}

pub fn miopenDestroyFindOptions(o: miopenFindOptions_t) -> Status {
    status(object::destroy::<FindOptions, _>(o))
}

pub fn miopenSetFindOptionTuning(o: miopenFindOptions_t, value: c_int) -> Status {
    status(options_mut(o).map(|o| o.tuning = value != 0))
}

pub fn miopenSetFindOptionResultsOrder(o: miopenFindOptions_t, value: miopenFindResultsOrder_t::Type) -> Status {
    status(options_mut(o).map(|o| o.order = value))
}

pub fn miopenSetFindOptionWorkspaceLimit(o: miopenFindOptions_t, value: usize) -> Status {
    status(options_mut(o).map(|o| o.workspace_limit = value))
}

pub fn miopenSetFindOptionPreallocatedWorkspace(o: miopenFindOptions_t, buffer: *mut c_void, size: usize) -> Status {
    status(options_mut(o).map(|o| o.workspace = Some((buffer as u64, size))))
}

pub fn miopenSetFindOptionPreallocatedTensor(
    o: miopenFindOptions_t,
    id: miopenTensorArgumentId_t::Type,
    buffer: *mut c_void,
) -> Status {
    status(options_mut(o).map(|o| {
        // MIOpen keeps the first buffer given for an id.
        o.tensors.entry(id).or_insert(buffer as u64);
    }))
}

pub fn miopenSetFindOptionAttachBinaries(o: miopenFindOptions_t, attach: c_uint) -> Status {
    status(options_mut(o).map(|o| o.attach_binaries = attach == 1))
}

/// Buffers for Find: the preallocated ones, else device memory of each descriptor's size (zeroed), held by
/// `owned`; scalar arguments get 8 zeroed bytes.
pub struct FindBuffers {
    pub ptrs: HashMap<u32, u64>,
    _owned: Vec<Scratch>,
}

impl FindBuffers {
    pub fn new(h: &Handle, o: &FindOptions, tensors: &[(u32, &TensorDesc)]) -> R<Self> {
        let (mut ptrs, mut owned) = (HashMap::new(), Vec::new());
        for &(id, d) in tensors {
            if ptrs.contains_key(&id) {
                continue;
            }
            let p = match o.tensors.get(&id) {
                Some(&p) => p,
                None => {
                    let bytes =
                        if id & miopenTensorArgumentIsScalar == miopenTensorArgumentIsScalar { 8 } else { d.bytes() };
                    let s = h.scratch(bytes)?;
                    h.zero(s.ptr, bytes)?;
                    let p = s.ptr;
                    owned.push(s);
                    p
                }
            };
            ptrs.insert(id, p);
        }
        Ok(Self { ptrs, _owned: owned })
    }

    pub fn get(&self, id: u32) -> u64 {
        self.ptrs.get(&id).copied().unwrap_or(0)
    }
}

/// The workspace for Find: the preallocated one, else `wanted` bytes capped by the limit.
fn find_workspace(h: &Handle, o: &FindOptions, wanted: usize) -> R<(Option<Scratch>, u64, usize)> {
    if let Some((p, n)) = o.workspace {
        return Ok((None, p, n));
    }
    let n = wanted.min(o.workspace_limit);
    if n == 0 {
        return Ok((None, 0, 0));
    }
    let s = h.scratch(n)?;
    let p = s.ptr;
    Ok((Some(s), p, n))
}

/// The convolution operation of a problem's direction, and its tensors in that operation's argument order
/// (`a`, `w`, `b` of `conv::api::problem`).
fn conv_roles(dir: u32) -> R<(ConvOp, [u32; 3])> {
    let (x, w, y) = (miopenTensorConvolutionX, miopenTensorConvolutionW, miopenTensorConvolutionY);
    match dir {
        miopenProblemDirectionForward => Ok((ConvOp::Forward, [x, w, y])),
        miopenProblemDirectionBackward => Ok((ConvOp::BackwardData, [y, w, x])),
        miopenProblemDirectionBackwardWeights => Ok((ConvOp::BackwardWeights, [y, w, x])),
        _ => Err(BAD_PARM),
    }
}

/// Checks the filter's channels against the input's and the group count (MIOpen's `ValidateGroupCount`).
fn validate_groups(c: &ConvDesc, x: &TensorDesc, w: &TensorDesc) -> R {
    let (cx, cw) = (*x.lens.get(1).ok_or(BAD_PARM)?, *w.lens.get(1).ok_or(BAD_PARM)?);
    let g = c.groups.max(1) as usize;
    let k = w.lens[0];
    let ok = if c.transposed() { cx == w.lens[0] && k.is_multiple_of(g) } else { cx == cw * g && k.is_multiple_of(g) };
    check(ok, "invalid filter channel number or group count")
}

fn find_conv(h: &mut Handle, p: &Problem, c: &ConvDesc, o: &FindOptions, max: usize) -> R<Vec<Solution>> {
    if p.tensors.len() != 3 {
        return Err(miopenStatusInvalidValue);
    }
    let (op, ids) = conv_roles(p.dir)?;
    let (x, w) = (p.tensor(miopenTensorConvolutionX)?, p.tensor(miopenTensorConvolutionW)?);
    let y = p.tensor(miopenTensorConvolutionY)?;
    validate_groups(c, x, w)?;
    let descs = [p.tensor(ids[0])?, p.tensor(ids[1])?, p.tensor(ids[2])?];
    let cp = conv_problem(op, c, descs[0], descs[1], descs[2])?;
    let bufs = FindBuffers::new(
        h,
        o,
        &[(miopenTensorConvolutionX, x), (miopenTensorConvolutionW, w), (miopenTensorConvolutionY, y)],
    )?;
    let want = crate::conv::solve::workspace(&cp, crate::newop::compute_units(h)?);
    let (_ws, wsp, wss) = find_workspace(h, o, want)?;
    let b =
        conv_buffers(op, c.transposed(), bufs.get(ids[0]), bufs.get(ids[1]), bufs.get(ids[2]), wsp as *mut c_void, wss);
    let found = crate::conv::finddb::find(h, &cp, b)?;
    let problem = Container::Single(p.clone());
    let mut out: Vec<Solution> =
        found.into_iter().map(|f| Solution::new(problem.clone(), f.solver, f.time, f.workspace)).collect();
    out.truncate(max);
    sort(o, &mut out);
    Ok(out)
}

fn sort(o: &FindOptions, v: &mut [Solution]) {
    if o.order == miopenFindResultsOrder_t::miopenFindResultsOrderByWorkspaceSize {
        v.sort_by_key(|s| s.workspace);
    } else {
        v.sort_by(|a, b| a.time.total_cmp(&b.time));
    }
}

pub fn miopenFindSolutions(
    h: miopenHandle_t,
    p: miopenProblem_t,
    o: miopenFindOptions_t,
    solutions: *mut miopenSolution_t,
    count: *mut usize,
    max: usize,
) -> Status {
    status((|| {
        let hd = handle(h)?;
        let opts = if o.is_null() { FindOptions::default() } else { object::get::<FindOptions, _>(o)?.clone() };
        let mut opts = opts;
        opts.tuning |= hd.searching();
        let found = match container(p)? {
            Container::Single(pr) => match &pr.op {
                Operator::Conv(c) => find_conv(hd, pr, c, &opts, max)?,
                _ => ops_find::find(pr, max)?,
            },
            Container::Fused(v) => crate::fusion::find_fused(hd, v, &opts, max)?,
        };
        check(!solutions.is_null() || found.is_empty(), "no room for solutions")?;
        for (i, s) in found.iter().enumerate() {
            // SAFETY: `solutions` has room for `max` entries (the API's contract); `found` has at most `max`.
            object::create(Some(unsafe { &mut *solutions.add(i) }), s.clone())?;
        }
        // SAFETY: null or valid (the API's contract).
        if let Some(n) = unsafe { count.as_mut() } {
            *n = found.len();
        }
        Ok(())
    })())
}

/// A RunSolution argument: its buffer and descriptor (the argument's own, else the problem's).
#[derive(Clone)]
pub struct RunArg {
    pub desc: Option<TensorDesc>,
    pub ptr: u64,
}

/// The arguments of `miopenRunSolution`, by id.
pub type RunArgs = HashMap<u32, RunArg>;

/// Argument `id`'s buffer and descriptor (the problem's when the argument has none), or
/// `miopenStatusInvalidValue` when missing.
pub fn arg(args: &RunArgs, p: &Problem, id: u32) -> R<(TensorDesc, u64)> {
    let a = args.get(&id).ok_or(miopenStatusInvalidValue)?;
    let d = match &a.desc {
        Some(d) => d.clone(),
        None => p.tensor(id)?.clone(),
    };
    Ok((d, a.ptr))
}

fn run_conv(h: &mut Handle, s: &Solution, p: &Problem, c: &ConvDesc, args: &RunArgs, ws: u64, wss: usize) -> R {
    let (op, ids) = conv_roles(p.dir)?;
    let (x, xp) = arg(args, p, miopenTensorConvolutionX)?;
    let (w, wp) = arg(args, p, miopenTensorConvolutionW)?;
    let (y, yp) = arg(args, p, miopenTensorConvolutionY)?;
    validate_groups(c, &x, &w)?;
    let get = |id| {
        if id == miopenTensorConvolutionX {
            (&x, xp)
        } else if id == miopenTensorConvolutionW {
            (&w, wp)
        } else {
            (&y, yp)
        }
    };
    let (a, w_, b) = (get(ids[0]), get(ids[1]), get(ids[2]));
    let cp = conv_problem(op, c, a.0, w_.0, b.0)?;
    let bufs = conv_buffers(op, c.transposed(), a.1, w_.1, b.1, ws as *mut c_void, wss);
    // The solver's executors (`conv::solve`); a solver MIOpen 7.2.4 does not name (0) runs as a direct one.
    if s.solver != 0 && !solvers::is_conv_solver(cp.dir, s.solver) {
        return Err(BAD_PARM);
    }
    // `Solution::RunImpl`'s numerics checks (`solution.cpp:185-210`): the problem's inputs, then its output.
    let checked = [(miopenProblemDirectionBackward, &x, xp), (miopenProblemDirectionBackwardWeights, &w, wp)];
    let checked = checked.into_iter().chain([(miopenProblemDirectionForward, &y, yp)]);
    let numerics = crate::check_numerics::enabled();
    if numerics {
        for (_, t, ptr) in checked.clone().filter(|c| c.0 != p.dir) {
            crate::check_numerics::check(h, t, ptr, true)?;
        }
    }
    h.timed(|h| crate::conv::solve::run(&cp, h, s.solver, bufs, 1.0, 0.0))?;
    if numerics {
        for (_, t, ptr) in checked.filter(|c| c.0 == p.dir) {
            crate::check_numerics::check(h, t, ptr, false)?;
        }
    }
    Ok(())
}

pub fn miopenRunSolution(
    h: miopenHandle_t,
    s: miopenSolution_t,
    n: usize,
    tensors: *const miopenTensorArgument_t,
    ws: *mut c_void,
    ws_size: usize,
) -> Status {
    status((|| {
        let hd = handle(h)?;
        let s = solution(s)?;
        check(n == 0 || !tensors.is_null(), "null tensor arguments")?;
        let mut args = RunArgs::new();
        // SAFETY: `n` arguments at `tensors` (the API's contract).
        for t in unsafe { std::slice::from_raw_parts(tensors, n) } {
            // SAFETY: a descriptor pointer is null or points at a descriptor (the API's contract).
            let desc = match unsafe { t.descriptor.as_ref() } {
                Some(&d) => Some(tensor(d)?.clone()),
                None => None,
            };
            args.entry(t.id).or_insert(RunArg { desc, ptr: t.buffer as u64 });
        }
        let wss = if ws.is_null() { 0 } else { ws_size };
        run_solution(hd, s, &args, ws as u64, wss)
    })())
}

/// Runs the solution `s` with the arguments `args` and the workspace `ws` of `wss` bytes (`miopenRunSolution`).
pub fn run_solution(hd: &mut Handle, s: &Solution, args: &RunArgs, ws: u64, wss: usize) -> R {
    check(wss >= s.workspace, "workspace smaller than the solution needs")?;
    match &s.problem {
        Container::Single(p) => match &p.op {
            Operator::Conv(c) => run_conv(hd, s, p, c, args, ws, wss),
            _ => ops_find::run(hd, p, s.solver, args, ws, wss),
        },
        Container::Fused(v) => crate::fusion::run_fused(hd, v, s.solver, args, ws, wss),
    }
}

pub fn solution<'a>(s: miopenSolution_t) -> R<&'a Solution> {
    object::get::<Solution, _>(s)
}

pub fn miopenDestroySolution(s: miopenSolution_t) -> Status {
    status(object::destroy::<Solution, _>(s))
}

pub fn miopenGetSolutionWorkspaceSize(s: miopenSolution_t, size: Option<&mut usize>) -> Status {
    status((|| {
        *deref(size)? = solution(s)?.workspace;
        Ok(())
    })())
}

pub fn miopenGetSolutionTime(s: miopenSolution_t, time: Option<&mut f32>) -> Status {
    status((|| {
        *deref(time)? = solution(s)?.time;
        Ok(())
    })())
}

pub fn miopenGetSolutionSolverId(s: miopenSolution_t, id: Option<&mut u64>) -> Status {
    status((|| {
        *deref(id)? = solution(s)?.solver;
        Ok(())
    })())
}

/// The convolution algorithm of a convolution solver of MIOpen's registry; `miopenStatusInvalidValue` for any other
/// id (as MIOpen 7.2.4, `projects/miopen/src/api/find2_0_commons.cpp:521-533`).
pub fn miopenGetSolverIdConvAlgorithm(id: u64, out: Option<&mut miopenConvAlgorithm_t::Type>) -> Status {
    status((|| {
        let out = deref(out)?;
        let e = solvers::by_id(id).filter(|e| e.primitive == solvers::CONVOLUTION);
        *out = e.and_then(|e| e.algo).ok_or(miopenStatusInvalidValue)?;
        Ok(())
    })())
}

/// `miopenGetSolutionSize`: the size of the bytes `miopenSaveSolution` writes.
pub fn miopenGetSolutionSize(s: miopenSolution_t, size: Option<&mut usize>) -> Status {
    status((|| {
        check(size.is_some(), "null size")?;
        let n = save(solution(s)?)?.len();
        *deref(size)? = n;
        Ok(())
    })())
}

/// `miopenSaveSolution`: MIOpen's own bytes (`crate::miopen_ser::save_solution`).
pub fn miopenSaveSolution(s: miopenSolution_t, data: *mut c_char) -> Status {
    status((|| {
        check(!data.is_null(), "null data")?;
        let bytes = save(solution(s)?)?;
        // SAFETY: `data` has room for `miopenGetSolutionSize` bytes (the API's contract).
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), data.cast(), bytes.len()) };
        Ok(())
    })())
}

pub fn miopenLoadSolution(out: Option<&mut miopenSolution_t>, data: *const c_char, size: usize) -> Status {
    status((|| {
        check(!data.is_null(), "null data")?;
        // SAFETY: `size` bytes at `data` (the API's contract).
        let bytes = unsafe { std::slice::from_raw_parts(data.cast::<u8>(), size) };
        object::create(out, load(bytes)?)
    })())
}

/// The solution of the bytes `miopenSaveSolution` wrote (MIOpen's, `crate::miopen_ser::load_solution`).
pub fn load(bytes: &[u8]) -> R<Solution> {
    crate::miopen_ser::load_solution(bytes)
}

/// The bytes `miopenSaveSolution` writes.
pub fn save(s: &Solution) -> R<Vec<u8>> {
    crate::miopen_ser::save_solution(s)
}
