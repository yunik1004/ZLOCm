//! MIOpen 7.2.4's convolution Find and immediate mode over its databases (`ocl/convolutionocl.cpp`
//! `FindConvolution`, `GetSolutions`, `GetSolutionCount`; `find_db.hpp` `TryLoad`): problem keys as
//! `conv::ProblemDescription` serializes them, find modes and `MIOPEN_FIND_ENFORCE`, the user find-db read and
//! written, the system find-db read, and the perf-db records `DB_CLEAN` removes. Values stored are gfx950's solvers
//! (`conv::gfx950`) with the times measured on their executors (`conv::solve`) and their workspaces. A handle remembers the solvers it has prepared per network configuration (MIOpen's invoker
//! cache), which decides whether a find-db record is used by Find.

use super::algo::{Buffers, Dir, Problem};
use crate::db::{self, FindDbData, Record, TextDb};
use crate::entry::R;
use crate::handle::Handle;
use crate::solvers;
use crate::tensor::TensorDesc;
use zlocm_dnn_sys::miopenConvAlgorithm_t::*;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_dnn_sys::miopenTensorLayout_t::*;
use zlocm_dnn_sys::*;

/// A result of Find: the solver's registry id (0 for a name MIOpen does not know), its time and workspace.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    pub solver: u64,
    pub time: f32,
    pub workspace: usize,
}

/// `GetDataTypeName`.
fn type_name(t: u32) -> String {
    match t {
        miopenFloat => "FP32".into(),
        miopenHalf => "FP16".into(),
        miopenInt8 => "INT8".into(),
        miopenInt32 => "INT32".into(),
        miopenBFloat16 => "BF16".into(),
        miopenDouble => "FP64".into(),
        miopenFloat8_fnuz => "FP8".into(),
        miopenBFloat8_fnuz => "BF8".into(),
        miopenInt64 => "INT64".into(),
        t => format!("Unknown({t})"),
    }
}

/// `TensorDescriptor::LayoutEnumToStr`.
fn layout_name(l: u32) -> &'static str {
    match l {
        miopenTensorNCHW => "NCHW",
        miopenTensorNHWC => "NHWC",
        miopenTensorNCHWc4 | miopenTensorNCHWc8 => "NCHWc",
        miopenTensorCHWN => "CHWN",
        miopenTensorCHWNc4 | miopenTensorCHWNc8 => "CHWNc",
        miopenTensorNCDHW => "NCDHW",
        _ => "NDHWC",
    }
}

fn chwnc(t: &TensorDesc) -> bool {
    matches!(t.layout, Some(miopenTensorCHWNc4 | miopenTensorCHWNc8))
}

/// `GetStorageLayout4D5D`.
fn storage(t: &TensorDesc) -> &'static str {
    match (t.lens.len(), chwnc(t)) {
        (4, true) => "CHWN",
        (4, false) => "NCHW",
        _ => "NCDHW",
    }
}

/// `GetLayout_str`: the layout set, else the storage letters by decreasing stride (then length).
fn layout_str(t: &TensorDesc) -> String {
    if let Some(l) = t.layout {
        return layout_name(l).into();
    }
    if !matches!(t.lens.len(), 4 | 5) {
        return "UNKNOWN".into();
    }
    let mut p: Vec<usize> = (0..t.lens.len()).collect();
    p.sort_by(|&a, &b| (t.strides[b], t.lens[b]).cmp(&(t.strides[a], t.lens[a])));
    let base = storage(t).as_bytes();
    let mut s: String = p.iter().map(|&i| base[i] as char).collect();
    if t.vector > 1 {
        s.push('c');
    }
    s
}

/// `IsPossibleLayout4D5D`: `layout`'s strides non-increasing (lengths of 1 skipped unless `strict`).
fn possible(t: &TensorDesc, layout: &str, strict: bool) -> bool {
    let nd = t.lens.len();
    if !matches!(nd, 4 | 5) {
        return false;
    }
    let vect = t.vector > 1;
    if layout.ends_with('c') != vect || layout.len() != nd + usize::from(vect) {
        return false;
    }
    let st = storage(t);
    let mut s = Vec::new();
    for ch in layout[..nd].chars() {
        let Some(pos) = st.find(ch) else { return false };
        if strict || t.lens[pos] != 1 {
            s.push(t.strides[pos]);
        }
    }
    s.windows(2).all(|w| w[0] >= w[1])
}

/// MIOpen's view of a problem (`conv::ProblemDescription`): `in` is x forward and y backward, `out` the other, the
/// layouts after `HeuristicUpdateLayouts`; 1-dimensional problems as the 2-dimensional ones zlocm runs.
struct Desc<'a> {
    p: &'a Problem,
    input: TensorDesc,
    weights: TensorDesc,
    output: TensorDesc,
    layouts: [String; 3],
}

fn as_2d(t: &TensorDesc) -> TensorDesc {
    let mut t = t.clone();
    if t.lens.len() == 3 {
        t.lens.push(1);
        t.strides.push(1);
    }
    t
}

impl<'a> Desc<'a> {
    fn new(p: &'a Problem) -> Self {
        let (i, o) = if p.dir == Dir::Fwd { (&p.x, &p.y) } else { (&p.y, &p.x) };
        let (input, weights, output) = (as_2d(i), as_2d(&p.w), as_2d(o));
        let mut layouts = [layout_str(&input), layout_str(&weights), layout_str(&output)];
        let ts = [&input, &weights, &output];
        const SUPPORTED: [&str; 5] = ["NCHW", "NHWC", "CHWN", "NCDHW", "NDHWC"];
        let keep = layouts[0] == layouts[1]
            && layouts[0] == layouts[2]
            && SUPPORTED.contains(&layouts[0].as_str())
            && ts.iter().zip(&layouts).all(|(t, l)| possible(t, l, true));
        if !keep {
            'modes: for strict in [true, false] {
                for l in SUPPORTED {
                    if ts.iter().all(|t| possible(t, l, strict)) {
                        layouts = [l.into(), l.into(), l.into()];
                        break 'modes;
                    }
                }
            }
        }
        Self { p, input, weights, output, layouts }
    }

    fn spatial(&self) -> usize {
        self.input.lens.len() - 2
    }

    /// Depth, height and width of the lengths `l` (N, C, then spatial); depth 1 in 2 dimensions.
    fn dhw(&self, l: &[usize]) -> [usize; 3] {
        if self.spatial() == 3 { [l[2], l[3], l[4]] } else { [1, l[2], l[3]] }
    }

    /// Pads, strides or dilations as depth, height, width (depth 0 in 2 dimensions); a 1-dimensional value gets the
    /// width `extra` of the 2-dimensional problem zlocm runs.
    fn conv3(v: &[i32], extra: i64) -> [i64; 3] {
        let v: Vec<i64> = v.iter().map(|&x| i64::from(x)).collect();
        match v[..] {
            [d, h, w] => [d, h, w],
            [h, w] => [0, h, w],
            [h] => [0, h, extra],
            _ => [0, 0, 0],
        }
    }

    fn pads(&self) -> [i64; 3] {
        Self::conv3(&self.p.conv.pads, 0)
    }

    fn strides(&self) -> [i64; 3] {
        Self::conv3(&self.p.conv.strides, 1)
    }

    fn dilations(&self) -> [i64; 3] {
        Self::conv3(&self.p.conv.dilations, 1)
    }

    /// `PrintDHW`: depth only in 3 dimensions.
    fn print<T: std::fmt::Display>(&self, sep: char, v: [T; 3]) -> String {
        let [d, h, w] = v;
        if self.spatial() > 2 { format!("{d}{sep}{h}{sep}{w}") } else { format!("{h}{sep}{w}") }
    }

    fn layouts(&self, sep: char) -> String {
        let [i, w, o] = &self.layouts;
        let default = (i == "NCHW" && w == "NCHW" && o == "NCHW") || (i == "NCDHW" && w == "NCDHW" && o == "NCDHW");
        if default { i.clone() } else { format!("{i}{sep}{w}{sep}{o}") }
    }

    /// `EncodeDataTypesForKey`.
    fn types(&self) -> String {
        let (i, w, o) = (self.input.dtype, self.weights.dtype, self.output.dtype);
        if i == w && i == o { type_name(i) } else { type_name(i) + &type_name(w) + &type_name(o) }
    }

    fn dir(&self) -> &'static str {
        match self.p.dir {
            Dir::Fwd => "F",
            Dir::BwdData => "B",
            Dir::BwdFilter => "W",
        }
    }

    fn casts(&self, prefix: &str) -> String {
        let mut s = String::new();
        for (tag, t) in [("ci", &self.input), ("cw", &self.weights), ("co", &self.output)] {
            if let Some(c) = t.cast {
                s += &format!("{prefix}{tag}{}", type_name(c));
            }
        }
        s
    }

    fn groups(&self) -> i32 {
        self.p.conv.groups.max(1)
    }

    /// `Serialize`: the find-db key, e.g. `64-56-56-1x1-64-56-56-16-0x0-1x1-1x1-0-NCHW-FP32-F`.
    fn find_key(&self) -> String {
        let (i, w, o) = (&self.input.lens, &self.weights.lens, &self.output.lens);
        let mut s = format!(
            "{}-{}-{}-{}-{}-{}-{}-{}-{}-0-{}-{}-{}",
            i[1],
            self.print('-', self.dhw(i)),
            self.print('x', self.dhw(w)),
            o[1],
            self.print('-', self.dhw(o)),
            i[0],
            self.print('x', self.pads()),
            self.print('x', self.strides()),
            self.print('x', self.dilations()),
            self.layouts('-'),
            self.types(),
            self.dir()
        );
        if self.groups() != 1 {
            s += &format!("_g{}", self.groups());
        }
        s + &self.casts("_")
    }

    /// `MakeNetworkConfig`: the invoker cache's key.
    fn network_config(&self) -> String {
        let (i, w, o) = (&self.input.lens, &self.weights.lens, &self.output.lens);
        let mut s = format!(
            "{}x{}x{}x{}x{}x{}x{}x{}",
            i[1],
            self.print('x', self.dhw(i)),
            self.print('x', self.dhw(w)),
            o[1],
            self.print('x', self.dhw(o)),
            i[0],
            self.layouts('x'),
            self.types()
        );
        let casts = self.casts("");
        if !casts.is_empty() {
            s += &format!("x{casts}");
        }
        format!(
            "{s}x{}x{}x{}x{}x{}xDefault",
            self.print('x', self.pads()),
            self.print('x', self.strides()),
            self.print('x', self.dilations()),
            self.groups(),
            self.dir()
        )
    }

    /// The perf-db key: `VisitAll`'s values joined by `x`.
    fn perf_key(&self) -> String {
        let (i, w, o) = (&self.input.lens, &self.weights.lens, &self.output.lens);
        let ([id, ih, iw], [wd, wh, ww]) = (self.dhw(i), self.dhw(w));
        let ([pd, ph, pw], [sd, sh, sw], [dd, dh, dw]) = (self.pads(), self.strides(), self.dilations());
        format!(
            "{}x{}x{ih}x{iw}x{id}x{wh}x{ww}x{wd}x{}x{}x{ph}x{pw}x{pd}x{sh}x{sw}x{sd}x{dh}x{dw}x{dd}x0x{}x{}x{}x{}",
            self.spatial(),
            i[1],
            o[1],
            i[0],
            self.groups(),
            self.layouts[0],
            self.types(),
            self.dir()
        )
    }
}

/// The find-db key of a problem.
pub fn find_key(p: &Problem) -> String {
    Desc::new(p).find_key()
}

/// The network configuration of a problem.
pub fn network_config(p: &Problem) -> String {
    Desc::new(p).network_config()
}

/// `ConvolutionAlgoToDirectionalString`.
pub fn algo_name(class: u32, dir: Dir) -> String {
    let d = match dir {
        Dir::Fwd => "Fwd",
        Dir::BwdData => "BwdData",
        Dir::BwdFilter => "BwdWeights",
    };
    let a = match class {
        miopenConvolutionAlgoGEMM => "GEMM",
        miopenConvolutionAlgoDirect => "Direct",
        miopenConvolutionAlgoFFT => "FFT",
        miopenConvolutionAlgoWinograd => "Winograd",
        _ => "ImplicitGEMM",
    };
    format!("miopenConvolution{d}Algo{a}")
}

/// `StringToConvolution*Algo`: the class of a directional algorithm name of `dir`.
fn algo_class(name: &str, dir: Dir) -> Option<u32> {
    let classes = [
        miopenConvolutionAlgoGEMM,
        miopenConvolutionAlgoDirect,
        miopenConvolutionAlgoFFT,
        miopenConvolutionAlgoWinograd,
        miopenConvolutionAlgoImplicitGEMM,
    ];
    classes
        .into_iter()
        .find(|&c| algo_name(c, dir) == name && !(dir == Dir::BwdFilter && c == miopenConvolutionAlgoFFT))
}

/// The registry name of solver `id` (`solver::Id::ToString`).
pub fn solver_name(id: u64) -> String {
    solvers::by_id(id).map_or_else(|| format!("INVALID_SOLVER_ID_{id}"), |e| e.name.into())
}

/// The algorithm class of solver `id`; `miopenStatusInternalError` for an id MIOpen does not know (`Id::GetAlgo`).
fn class_of(id: u64) -> R<u32> {
    solvers::by_id(id).and_then(|e| e.algo).ok_or(miopenStatusInternalError)
}

/// MIOpen's `FindEnforce` from `MIOPEN_FIND_ENFORCE` (a name or a number from 1 to 5; 1, none, by default).
pub fn env_enforce() -> u32 {
    let s = crate::env::string("MIOPEN_FIND_ENFORCE").unwrap_or_default().to_ascii_uppercase();
    match s.as_str() {
        "" | "NONE" => 1,
        "DB_UPDATE" => 2,
        "SEARCH" => 3,
        "SEARCH_DB_UPDATE" => 4,
        "DB_CLEAN" => 5,
        _ => match crate::env::strtoull(&s) {
            n @ 1..=5 => n as u32,
            _ => 1,
        },
    }
}

/// The device zlocm's HIP reports: its `gcnArchName` and compute units (`ZLOCM_ARCH`'s profile, else gfx950 with
/// the GPU's multiprocessors).
fn device(h: &mut Handle) -> R<(&'static str, usize)> {
    let arch = std::env::var("ZLOCM_ARCH").ok().filter(|a| !a.is_empty());
    let profile = zlocm_isa::profile(arch.as_deref().unwrap_or("gfx950"))
        .or_else(|| zlocm_isa::profile("gfx950"))
        .ok_or(miopenStatusInternalError)?;
    let cus = match arch {
        Some(_) => profile.device.compute_units.unwrap_or(256) as usize,
        None => {
            let dev = h.device()?;
            let d = crate::handle::drv()?;
            let mut v = 0;
            // SAFETY: writes one attribute value (CU_DEVICE_ATTRIBUTE_MULTIPROCESSOR_COUNT = 16).
            crate::handle::cu(unsafe { (d.cuDeviceGetAttribute)(&mut v, 16, dev) })?;
            v.max(0) as usize
        }
    };
    Ok((profile.device.gcn_arch_name, cus))
}

/// The database basename of the handle's device.
pub fn basename(h: &mut Handle) -> R<String> {
    let (arch, cus) = device(h)?;
    Ok(db::basename(arch, cus))
}

/// The user find-db, unless `MIOPEN_DEBUG_DISABLE_FIND_DB` is on.
fn user_db(h: &mut Handle) -> R<Option<TextDb>> {
    if crate::env::enabled("MIOPEN_DEBUG_DISABLE_FIND_DB") {
        return Ok(None);
    }
    Ok(Some(TextDb::open(db::user_find_db(&basename(h)?, ""))))
}

/// The find-db record of the problem (`FindDbRecord`): the user's, else the system's unless `user_only`.
fn record(h: &mut Handle, p: &Problem, user_only: bool) -> R<Option<Record>> {
    let Some(user) = user_db(h)? else { return Ok(None) };
    let key = find_key(p);
    if let Some(r) = user.find(&key) {
        return Ok(Some(r));
    }
    if user_only {
        return Ok(None);
    }
    Ok(db::system_find_db(&basename(h)?, "").and_then(|f| TextDb::open_read(f).find(&key)))
}

/// Whether solver `id` takes the problem (`IsApplicable` on gfx950, `conv::gfx950`).
fn applicable(p: &Problem, id: u64, cus: usize) -> bool {
    solvers::is_conv_solver(p.dir, id) && super::gfx950::applicable_one(p, id, cus).is_some()
}

/// `GetSolutions<FindDb>`: the record's solutions of valid solvers and known algorithms, by time, applicable and
/// (with a workspace given, in Find) fitting it, at most `max`.
fn db_solutions(
    h: &mut Handle,
    p: &Problem,
    user_only: bool,
    max: usize,
    ws: Option<usize>,
) -> R<Vec<miopenConvSolution_t>> {
    let Some(r) = record(h, p, user_only)? else { return Ok(Vec::new()) };
    let cus = crate::newop::compute_units(h)?;
    let mut v: Vec<miopenConvSolution_t> = Vec::new();
    for (name, values) in r.entries() {
        let Some(d) = FindDbData::parse(values) else { continue };
        let Some(algorithm) = algo_class(&d.algorithm, p.dir) else { continue };
        let Some(e) = solvers::by_name(name) else { continue };
        v.push(miopenConvSolution_t { time: d.time, workspace_size: d.workspace, solution_id: e.id, algorithm });
    }
    v.sort_by(|a, b| a.time.total_cmp(&b.time));
    let mut out = Vec::new();
    for s in v {
        if !applicable(p, s.solution_id, cus) || ws.is_some_and(|w| s.workspace_size > w) {
            continue;
        }
        out.push(s);
        if out.len() >= max {
            break;
        }
    }
    Ok(out)
}

/// The fallback path `GetSolutions` took (`FallbackPath`): none (the find-db answered, or the fallback is off),
/// TunaNet's or the solvers' estimates (WTI).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fallback {
    None,
    Ai,
    Wti,
}

/// `SolutionTimeComparator`: positive times by size, before negative estimates, which order by magnitude.
pub fn time_cmp(a: f32, b: f32) -> std::cmp::Ordering {
    use std::cmp::Ordering::*;
    match (a < 0.0, b < 0.0) {
        (true, true) => b.total_cmp(&a),
        (false, true) => Less,
        (true, false) => Greater,
        (false, false) => a.total_cmp(&b),
    }
}

/// `ConvolutionDescriptor::GetSolutionsFallback` on gfx950 (`conv::gfx950::fallback`: `MIOPEN_DEBUG_CONV_IMMED_FALLBACK`,
/// TunaNet unless `MIOPEN_DEBUG_ENABLE_AI_IMMED_MODE_FALLBACK` is off, else the solvers' WTI), with the path taken.
fn fallback(p: &Problem, max: usize, ws: Option<usize>, cus: usize) -> (Vec<miopenConvSolution_t>, Fallback) {
    let (v, path) = super::gfx950::fallback(p, max, ws, cus);
    let path = match path {
        _ if v.is_empty() => Fallback::None,
        super::gfx950::Path::Ai => Fallback::Ai,
        super::gfx950::Path::Wti => Fallback::Wti,
    };
    let v = v
        .iter()
        .map(|r| miopenConvSolution_t {
            time: r.time,
            workspace_size: r.workspace,
            solution_id: r.id,
            algorithm: r.algo,
        })
        .collect();
    (v, path)
}

/// `ConvolutionDescriptor::GetSolutions`: the find-db's, else the fallback's, with the fallback path taken.
pub fn get_solutions(
    h: &mut Handle,
    p: &Problem,
    max: usize,
    ws: Option<usize>,
) -> R<(Vec<miopenConvSolution_t>, Fallback)> {
    let v = db_solutions(h, p, false, max, ws)?;
    if !v.is_empty() {
        return Ok((v, Fallback::None));
    }
    Ok(fallback(p, max, ws, crate::newop::compute_units(h)?))
}

/// `GetSolutionCount`: the entries of the problem's find-db record, else the fallback's solutions
/// (`miopenStatusNotImplemented` when there are none).
pub fn solution_count(h: &mut Handle, p: &Problem) -> R<usize> {
    if let Some(r) = record(h, p, false)?
        && !r.is_empty()
    {
        return Ok(r.entries().count());
    }
    match super::api::solutions(p, crate::newop::compute_units(h)?).len() {
        0 => Err(miopenStatusNotImplemented),
        n => Ok(n),
    }
}

/// Registers solver `id` as prepared for the problem on the handle (`RegisterInvoker`).
pub fn prepared(h: &mut Handle, p: &Problem, id: u64) {
    h.invokers.solvers.insert((network_config(p), solver_name(id)));
}

/// `ShrinkToFind10Results`: by time, the first of each algorithm class.
fn shrink(v: Vec<Found>) -> R<Vec<Found>> {
    let mut v = v;
    v.sort_by(|a, b| a.time.total_cmp(&b.time));
    let mut out: Vec<Found> = Vec::new();
    let mut classes = Vec::new();
    for f in v {
        let c = class_of(f.solver)?;
        if !classes.contains(&c) {
            classes.push(c);
            out.push(f);
        }
    }
    Ok(out)
}

/// Removes the perf-db entries of the solvers `found` for the problem when the enforcement (the handle's tuning
/// policy, else `MIOPEN_FIND_ENFORCE`) is `DB_CLEAN` (`FindSolutionImpl`, `find_solution.hpp:87-91`). zlocm's solvers
/// have no tuning, so nothing else of the perf-db changes.
fn clean_perf_db(h: &mut Handle, p: &Problem, found: &[Found]) -> R {
    let policy = h.tuning_policy;
    let e = if policy != miopenTuningPolicy_t::miopenTuningPolicyNone { policy } else { env_enforce() };
    if e != miopenTuningPolicy_t::miopenTuningPolicyDbClean {
        return Ok(());
    }
    let db = TextDb::open(db::user_perf_db(&basename(h)?));
    let key = Desc::new(p).perf_key();
    for f in found {
        db.remove(&key, &solver_name(f.solver));
    }
    Ok(())
}

/// Normal Find (`FindCore`): gfx950's solvers run and timed (`solve::find_core`; nothing is evaluated when
/// `MIOPEN_DEVICE_ARCH` is set, as `EvaluateInvokers`); the best solver of each algorithm class becomes prepared.
/// Whether the results may be stored: not when a solver was left out for want of workspace, unless
/// `MIOPEN_FIND_CONV_INSUFFICIENT_WORKSPACE_ALLOW_FINDDB_UPDATE` is on (`solver_finders.cpp:236-255`).
fn find_core(h: &mut Handle, p: &Problem, b: Buffers) -> R<(Vec<Found>, bool)> {
    if !crate::env::string("MIOPEN_DEVICE_ARCH").unwrap_or_default().is_empty() {
        return Ok((Vec::new(), true));
    }
    let (out, short) = super::solve::find_core(p, h, b)?;
    let optimal = !short || crate::env::enabled("MIOPEN_FIND_CONV_INSUFFICIENT_WORKSPACE_ALLOW_FINDDB_UPDATE");
    clean_perf_db(h, p, &out)?;
    let mut best: Vec<(u32, Found)> = Vec::new();
    for f in &out {
        let c = class_of(f.solver)?;
        match best.iter_mut().find(|(k, _)| *k == c) {
            Some((_, g)) if f.time < g.time => *g = *f,
            Some(_) => {}
            None => best.push((c, *f)),
        }
    }
    for (_, f) in best {
        prepared(h, p, f.solver);
    }
    Ok((out, optimal))
}

/// `UserFindDbRecord::TryLoad`: the user find-db's record when every solver in it is prepared on the handle, else
/// the results of `regenerate`, stored as the problem's record when they may be.
fn try_load(
    h: &mut Handle,
    p: &Problem,
    regenerate: impl FnOnce(&mut Handle) -> R<(Vec<Found>, bool)>,
) -> R<Vec<Found>> {
    let config = network_config(p);
    let db = user_db(h)?;
    let key = find_key(p);
    if let Some(db) = &db
        && let Some(r) = db.find(&key)
        && !r.is_empty()
        && r.entries().all(|(name, _)| h.invokers.solvers.contains(&(config.clone(), name.to_owned())))
    {
        let found = r
            .entries()
            .filter_map(|(name, values)| {
                let d = FindDbData::parse(values)?;
                let solver = solvers::by_name(name).map_or(0, |e| e.id);
                Some(Found { solver, time: d.time, workspace: d.workspace })
            })
            .collect();
        return Ok(found);
    }
    let (found, optimal) = regenerate(h)?;
    if let Some(db) = db
        && optimal
    {
        let mut r = Record::new(&key);
        for f in &found {
            let algorithm = algo_name(class_of(f.solver)?, p.dir);
            r.set(&solver_name(f.solver), FindDbData { time: f.time, workspace: f.workspace, algorithm }.serialize());
        }
        db.store(&r);
    }
    Ok(found)
}

/// `VerifiedFDBSolution` (`convolutionocl.cpp:355-421`), trust-verify modes without a user record: through the user
/// find-db, the solutions `sols` (the system find-db's, or TunaNet's when `model`) are run and timed, the first alone
/// (by the system find-db) or each, the last first (by TunaNet); the entry is good when the first's time is within
/// `MIOPEN_VERIFY_TOLERANCE_PCT` (15%) of the recorded time, or (by TunaNet) faster than the second's. A good entry
/// stores the best 4 solutions `GetSolutions` gives; a bad one runs normal Find.
fn verified(h: &mut Handle, p: &Problem, b: Buffers, sols: &[miopenConvSolution_t], model: bool) -> R<Vec<Found>> {
    try_load(h, p, |h| {
        let order: Vec<&miopenConvSolution_t> =
            if model { sols.iter().rev().collect() } else { sols.iter().take(1).collect() };
        let mut eval: Vec<(u64, f32)> = Vec::new();
        let ws = if b.ws == 0 { 0 } else { b.ws_size };
        for s in order {
            prepared(h, p, s.solution_id);
            let Some(a) = super::gfx950::applicable_one(p, s.solution_id, crate::newop::compute_units(h)?) else {
                continue;
            };
            if a.workspace > ws {
                continue;
            }
            let run = |h: &mut Handle| super::solve::run(p, h, s.solution_id, b, 1.0, 0.0);
            if run(h).is_err() {
                continue;
            }
            eval.push((s.solution_id, h.measure(run)?));
        }
        if model {
            eval.reverse();
        }
        let tolerance = 1.0 + crate::env::num("MIOPEN_VERIFY_TOLERANCE_PCT").unwrap_or(15) as f32 / 100.0;
        let good = match (model, eval.as_slice()) {
            (true, [a, b, ..]) => a.0 == sols[0].solution_id && a.1 < b.1,
            (false, [a, ..]) => a.0 == sols[0].solution_id && a.1 / sols[0].time < tolerance,
            _ => false,
        };
        if good {
            let (copy, _) = get_solutions(h, p, 4, Some(b.ws_size))?;
            let found = copy
                .into_iter()
                .map(|s| Found { solver: s.solution_id, time: s.time, workspace: s.workspace_size })
                .collect();
            Ok((found, true))
        } else {
            find_core(h, p, b)
        }
    })
}

/// MIOpen's `FindConvolution` (`convolutionocl.cpp:423-541`) for problem `p` on buffers `b`. In fast and hybrid find
/// modes (unless `MIOPEN_FIND_ENFORCE` enforces something) `GetSolutions` (trust-verify modes: the user find-db's
/// first, else two) gives the solution, unless a hybrid mode would take it from a fallback (TunaNet's is taken in
/// trust-verify modes, any with `MIOPEN_DEBUG_FORCE_IMMED_MODE_FALLBACK`); trust-verify modes verify a solution that
/// is not the user's. Otherwise normal Find through the user find-db. One result per algorithm class, by time.
pub fn find(h: &mut Handle, p: &Problem, b: Buffers) -> R<Vec<Found>> {
    let enforced = (2..=5).contains(&env_enforce());
    let mode = p.conv.find_mode;
    let fast = mode == 2 && !enforced;
    let hybrid = matches!(mode, 3 | 5 | 6 | 7) && !enforced;
    let trust = matches!(mode, 6 | 7) && !enforced;
    let mut sol = None;
    let (mut sols, mut path, mut user_sols) = (Vec::new(), Fallback::None, false);
    if fast || hybrid {
        (sols, path) = if trust {
            let u = db_solutions(h, p, true, 1, Some(b.ws_size))?;
            user_sols = !u.is_empty();
            if user_sols { (u, Fallback::None) } else { get_solutions(h, p, 2, Some(b.ws_size))? }
        } else {
            get_solutions(h, p, 1, Some(b.ws_size))?
        };
        let taken = !(hybrid && path != Fallback::None)
            || (trust && path == Fallback::Ai)
            || crate::env::enabled("MIOPEN_DEBUG_FORCE_IMMED_MODE_FALLBACK");
        if !sols.is_empty() && taken {
            sol = Some(sols[0]);
        }
    }
    let found = match sol {
        Some(s) => {
            let mut results = Vec::new();
            if trust && !user_sols {
                results = verified(h, p, b, &sols, path == Fallback::Ai)?;
            }
            if results.is_empty() {
                prepared(h, p, s.solution_id);
                results = vec![Found { solver: s.solution_id, time: s.time, workspace: s.workspace_size }];
            }
            results
        }
        None => try_load(h, p, |h| find_core(h, p, b))?,
    };
    shrink(found)
}
