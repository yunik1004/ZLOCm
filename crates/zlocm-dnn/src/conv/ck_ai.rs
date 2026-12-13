//! The instance MIOpen's grouped CK solvers run without tuning (`HeuristicInit`): KernelTuningNet for the
//! 2-dimensional ones (`ai::tuning::ModelSetParams`, `ai_heuristics.cpp`, with each solver's `ModelApplyToken`;
//! gfx950 takes gfx942's models), candidate selection for the 3-dimensional ones
//! (`ai::tuning::candidate_selection`, `ai_candidate_selection.cpp`, `ai_conv_3d_kernel_tuning_utils.cpp`, the
//! device's own models), the 3-dimensional forward solver's index override and fixed choices, and otherwise the
//! first valid instance. The models are MIOpen's files in the system database directory.

use super::algo::Dir;
use super::ck_grouped::{self as g, AlphaBeta, Ck};
use super::tunanet::{Network, Tensor, parse_json};
use crate::entry::R;
use crate::env;
use crate::msgpack::{MALFORMED, Value};
use std::collections::{BinaryHeap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use zlocm_dnn_sys::miopenDataType_t::*;

/// A selected instance: its index in [`super::ck_table::INSTS`] (the factory's first of the chosen type string,
/// `FindConvPtrByID`) and split-K.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub inst: u16,
    pub kb: usize,
}

fn read_json(path: &Path) -> R<Value> {
    let text = std::fs::read_to_string(path).map_err(|_| zlocm_dnn_sys::miopenStatus_t::miopenStatusInternalError)?;
    parse_json(&text)
}

/// A loaded model.
type Loaded = Arc<dyn std::any::Any + Send + Sync>;

/// A file's parsed contents, loaded once per process (`None` when it does not load).
fn cached<T: Send + Sync + 'static>(path: PathBuf, load: impl FnOnce(&Path) -> R<T>) -> Option<Arc<T>> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, Option<Loaded>>>> = OnceLock::new();
    let mut m = CACHE.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    let e = m.entry(path.clone()).or_insert_with(|| load(&path).ok().map(|t| Arc::new(t) as Loaded));
    e.clone().and_then(|a| a.downcast::<T>().ok())
}

fn strings(v: &Value) -> R<HashMap<String, String>> {
    let Value::Map(m) = v else { return Err(MALFORMED) };
    m.iter().map(|(k, v)| Ok((k.string()?.to_owned(), v.string()?.to_owned()))).collect()
}

// ----- KernelTuningNet (2 dimensions) -----

/// A KernelTuningNet model (`ai::tuning::Model`, `Metadata`).
pub struct Ktn {
    encoder: Network,
    decoder: Network,
    predict_type: u64,
    num_params: HashMap<String, usize>,
    decodings: HashMap<String, String>,
}

impl Ktn {
    pub fn load(dir: &Path, arch: &str, solver: &str) -> R<Self> {
        let file = |what: &str| dir.join(format!("{arch}_{solver}_{what}.ktn.model"));
        let meta = read_json(&file("metadata"))?;
        let Value::Map(np) = meta.at("num_tuning_params")? else { return Err(MALFORMED) };
        Ok(Ktn {
            encoder: Network::parse(&read_json(&file("encoder"))?)?,
            decoder: Network::parse(&read_json(&file("decoder"))?)?,
            predict_type: meta.at("predict_type")?.as_()?,
            num_params: np.iter().map(|(k, v)| Ok((k.string()?.to_owned(), v.as_()?))).collect::<R<_>>()?,
            decodings: strings(meta.at("decodings")?.at("tunings")?)?,
        })
    }

    /// `ModelSetParams`: the 17 x 17 features encoded into the context; then each parameter in turn, the decoder's
    /// tokens by decreasing score (ties to the higher token, `std::priority_queue`) until `validator` takes one's
    /// value at that position (false at the first value "-1"); the first accepted value names the parameter count
    /// (`predict_type` 1, an unknown name 0), else the direction does.
    pub fn set_params(&self, dir: Dir, features: &[f32], validator: &mut dyn FnMut(usize, &str) -> bool) -> R<bool> {
        let mut context = self.encoder.predict_all(&[Tensor { v: features.to_vec(), width: 17 }])?;
        let dir = match dir {
            Dir::Fwd => "fwd",
            Dir::BwdData => "bwd",
            Dir::BwdFilter => "wrw",
        };
        let (mut input, mut count, mut i) = (0.0f32, 1usize, 0usize);
        while i < count {
            if i == 0 && self.predict_type == 0 {
                count = self.num_params.get(dir).copied().unwrap_or(0);
            }
            let mut inputs = vec![Tensor { v: vec![input], width: 1 }];
            inputs.extend(context.iter().cloned());
            let out = self.decoder.predict_all(&inputs)?;
            let mut pq: BinaryHeap<(Score, usize)> =
                out.first().ok_or(MALFORMED)?.v.iter().enumerate().map(|(j, &s)| (Score(s), j)).collect();
            let mut token = -1i64;
            while let Some((_, t)) = pq.pop() {
                let value = self.decodings.get(&t.to_string()).map_or("", |s| s.as_str());
                if value == "-1" {
                    return Ok(false);
                }
                if validator(i, value) {
                    token = t as i64;
                    if i == 0 && self.predict_type != 0 {
                        count = self.num_params.get(value).copied().unwrap_or(0);
                    }
                    break;
                }
            }
            input = token as f32;
            context = out[1..].to_vec();
            i += 1;
        }
        Ok(true)
    }
}

/// A score ordered as `std::pair<float, int>`'s first member.
#[derive(Clone, Copy, PartialEq)]
struct Score(f32);

impl Eq for Score {}

impl PartialOrd for Score {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}

impl Ord for Score {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        self.0.partial_cmp(&o.0).unwrap_or(std::cmp::Ordering::Equal)
    }
}

/// `GetKernelAsTokens` of the 2-dimensional solvers: the type string between its first '<' and first '>', split at
/// commas, whitespace removed.
fn tokens_2d(id: &str) -> Vec<String> {
    let (a, b) = (id.find('<').map_or(0, |a| a + 1), id.find('>').unwrap_or(id.len()));
    id.get(a..b.max(a)).unwrap_or("").split(',').map(|t| t.chars().filter(|c| !c.is_whitespace()).collect()).collect()
}

/// The solvers' `heuristic_indexes` and `heuristic_kernels`.
#[derive(Default)]
struct Narrowing {
    idx: Vec<usize>,
    tokens: HashMap<usize, Vec<String>>,
}

impl Narrowing {
    /// `InitHeuristicKernelIDs(type)`: appends the valid kernels whose type string contains `ty`.
    fn init(&mut self, valid: &[&str], ty: &str) {
        for (i, id) in valid.iter().enumerate() {
            if id.contains(ty) {
                self.idx.push(i);
                self.tokens.insert(i, tokens_2d(id));
            }
        }
    }

    /// Keeps the kernels whose token `at` is `value`, if any is (`std::remove_if`, erased only then); a token past
    /// a kernel's last (undefined in MIOpen) does not match.
    fn keep(&mut self, at: usize, value: &str) -> bool {
        let tokens = &self.tokens;
        let kept: Vec<usize> = self
            .idx
            .iter()
            .copied()
            .filter(|i| tokens.get(i).and_then(|t| t.get(at)).is_some_and(|t| t == value))
            .collect();
        if kept.is_empty() {
            return false;
        }
        self.idx = kept;
        true
    }
}

/// The 2-dimensional solvers' features (`GetFeatures`, 17 x 17, the diagonal): x's channels, height and width, y's,
/// the filter, pads, strides, dilations, batch, precision (bfloat16 1, half 2, float 3) and groups.
fn features_2d(v: &super::view::View) -> Vec<f32> {
    let prec = match v.tx {
        miopenFloat => 3.0,
        miopenBFloat16 => 1.0,
        _ => 2.0,
    };
    let d = [
        v.c as f32,
        v.i[1] as f32,
        v.i[2] as f32,
        v.k as f32,
        v.o[1] as f32,
        v.o[2] as f32,
        v.f[1] as f32,
        v.f[2] as f32,
        v.pad[1] as f32,
        v.pad[2] as f32,
        v.stride[1] as f32,
        v.stride[2] as f32,
        v.dil[1] as f32,
        v.dil[2] as f32,
        v.n as f32,
        prec,
        v.groups as f32,
    ];
    let mut f = vec![0.0; 17 * 17];
    for (i, x) in d.into_iter().enumerate() {
        f[i * 17 + i] = x;
    }
    f
}

/// The KernelTuningNet model of `solver` for `device` in `dir` (`GetModel`: gfx950 takes gfx942's).
fn model_2d(dir: &Path, device: &str, solver: &str) -> Option<Arc<Ktn>> {
    let arch = if device == "gfx950" { "gfx942" } else { device };
    cached(dir.join(format!("{arch}_{solver}_metadata.ktn.model")), |_| Ktn::load(dir, arch, solver))
}

/// `RunParameterPredictionModel` of the 2-dimensional forward (137), backward-data (155) and backward-weights
/// (156) solvers on gfx942 and gfx950, over the valid kernels `valid`: the index into `valid` and split-K.
pub fn ktn_2d(model: &Ktn, v: &super::view::View, p: &Ck, valid: &[u16]) -> Option<(usize, usize)> {
    let ids: Vec<&str> = valid.iter().map(|&i| g::inst(i).id).collect();
    let mut nw = Narrowing::default();
    let features = features_2d(v);
    match p.dir {
        Dir::Fwd => {
            let ok = model
                .set_params(p.dir, &features, &mut |idx, value| {
                    if idx == 0 {
                        nw.init(&ids, value);
                        return !nw.idx.is_empty();
                    }
                    nw.keep(idx - 1, value)
                })
                .ok()?;
            (ok && !nw.idx.is_empty()).then(|| (nw.idx[0], 1))
        }
        Dir::BwdData => {
            nw.init(&ids, "DeviceGroupedConvBwdDataMultipleD_Xdl_CShuffle_v1");
            let ok = model
                .set_params(p.dir, &features, &mut |idx, value| {
                    let at = match idx {
                        0..=2 => idx,
                        3..=4 => idx + 2,
                        5..=8 => idx + 4,
                        _ => return true,
                    };
                    nw.keep(at, value)
                })
                .ok()?;
            (ok && !nw.idx.is_empty()).then(|| (nw.idx[0], 1))
        }
        Dir::BwdFilter => {
            let mut chosen = None;
            let ok = model
                .set_params(p.dir, &features, &mut |idx, value| {
                    if idx == 0 {
                        nw.init(&ids, value);
                        return !ids.is_empty();
                    }
                    let mut at = idx - 1;
                    if at >= 12 {
                        at += 2;
                    }
                    let first = nw.idx.first().copied();
                    let fifteen = first.and_then(|f| nw.tokens.get(&f)).is_some_and(|t| t.len() == 15);
                    if (at == 15 && fifteen) || at == 18 {
                        let Some(first) = first else { return false };
                        if !value.chars().all(|c| c.is_ascii_digit()) {
                            return false;
                        }
                        // `IsCKArgsSupported`: `std::stoi` of the split-K, the factory's first instance of the type
                        // string, `IsSupportedBySplitK`.
                        let Ok(kb) = value.parse::<i32>() else { return false };
                        let ok = kb > 0
                            && g::by_id(p, AlphaBeta::Default, ids[first])
                                .is_some_and(|i| p.supports(g::inst(i), kb as usize));
                        if ok {
                            chosen = Some((first, kb as usize));
                        } else {
                            chosen = None;
                        }
                        return ok;
                    }
                    nw.keep(at, value)
                })
                .ok()?;
            // The kernel id is set only at the split-K step; without one it stays empty and names no instance.
            if ok { Some(chosen.unwrap_or((usize::MAX, 0))) } else { None }
        }
    }
}

// ----- Candidate selection (3 dimensions) -----

/// A candidate-selection model (`CandidateSelectionModel`, `CandidateSelectionMetadata`).
pub struct Cs {
    input: Network,
    config: Network,
    input_params: Vec<String>,
    output_params: Vec<String>,
    const_inputs: Vec<String>,
    const_outputs: Vec<String>,
    encodings: HashMap<String, Vec<(String, i64)>>,
    missing: f32,
    mapping: HashMap<String, Vec<(usize, String)>>,
    split_ks: Vec<usize>,
}

fn names(v: &Value) -> R<Vec<String>> {
    v.array()?.iter().map(|s| Ok(s.string()?.to_owned())).collect()
}

fn keys(v: Option<&Value>) -> R<Vec<String>> {
    match v {
        Some(Value::Map(m)) => m.iter().map(|(k, _)| Ok(k.string()?.to_owned())).collect(),
        _ => Ok(Vec::new()),
    }
}

impl Cs {
    pub fn load(dir: &Path, arch: &str, solver: &str) -> R<Self> {
        let file = |what: &str| dir.join(format!("{arch}_{solver}_{what}.tn.model"));
        let meta = read_json(&file("metadata"))?;
        let consts = meta.at("constants")?;
        let mut encodings = HashMap::new();
        if let Value::Map(m) = meta.at("encodings")?.at("outputs")? {
            for (k, v) in m {
                let Value::Map(vm) = v else { return Err(MALFORMED) };
                // `std::map` order: by key.
                let mut e: Vec<(String, i64)> =
                    vm.iter().map(|(a, b)| Ok((a.string()?.to_owned(), b.as_()?))).collect::<R<_>>()?;
                e.sort();
                encodings.insert(k.string()?.to_owned(), e);
            }
        }
        let mut mapping = HashMap::new();
        if let Value::Map(m) = meta.at("kernel_str_mapping")? {
            for (k, v) in m {
                let Value::Map(vm) = v else { return Err(MALFORMED) };
                let mut e = Vec::new();
                for (a, b) in vm {
                    e.push((a.string()?.parse::<usize>().map_err(|_| MALFORMED)?, b.string()?.to_owned()));
                }
                mapping.insert(k.string()?.to_owned(), e);
            }
        }
        let split_ks = match meta.member("split_k_values") {
            Some(v) => v.array()?.iter().map(|x| x.as_()).collect::<R<_>>()?,
            None => vec![1],
        };
        Ok(Cs {
            input: Network::parse(&read_json(&file("input_encoder"))?)?,
            config: Network::parse(&read_json(&file("kernel_config_encoder"))?)?,
            input_params: names(meta.at("input_params")?)?,
            output_params: names(meta.at("output_params")?)?,
            const_inputs: keys(consts.member("inputs"))?,
            const_outputs: keys(consts.member("outputs"))?,
            encodings,
            missing: meta.at("missing_value_token")?.float()? as f32,
            mapping,
            split_ks,
        })
    }

    /// `EncodeKernelParams` of one candidate's tokens: `None` for a candidate a mapped token index falls past
    /// (skipped), `Err` when the kernel has no mapping or a value without an encoding is not a number (thrown).
    fn encode(&self, cand: &[String]) -> R<Option<Vec<f32>>> {
        let map = self.mapping.get(cand.first().ok_or(MALFORMED)?).ok_or(MALFORMED)?;
        let mut values: HashMap<&str, &str> = HashMap::new();
        for (idx, name) in map {
            match cand.get(*idx) {
                Some(v) => values.insert(name, v),
                None => return Ok(None),
            };
        }
        let strip = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
        let mut out = Vec::new();
        for name in &self.output_params {
            if self.const_outputs.contains(name) {
                continue;
            }
            let value = match values.get(name.as_str()) {
                None => self.missing,
                Some(&"nan") => self.missing,
                Some(v) => match self.encodings.get(name) {
                    None => v.parse::<f32>().map_err(|_| MALFORMED)?,
                    Some(e) => match e.iter().find(|(k, _)| k == v) {
                        Some((_, x)) => *x as f32,
                        None => e.iter().find(|(k, _)| strip(k) == strip(v)).map_or(self.missing, |(_, x)| *x as f32),
                    },
                },
            };
            out.push(value);
        }
        Ok(Some(out))
    }

    /// `ModelSelectBestCandidate`: candidates (each with each split-K `is_valid` takes when `split_k`), encoded,
    /// scored by the dot product of their encoding with the problem's, sorted by decreasing score (`std::sort`);
    /// the best candidate's (index, split-K). A skipped candidate shifts the later encodings against their
    /// (index, split-K) pairs, as MIOpen pairs them.
    pub fn select(
        &self,
        features: &HashMap<&str, f32>,
        cands: &[Vec<String>],
        split_k: bool,
        is_valid: &mut dyn FnMut(usize, usize) -> bool,
    ) -> R<Option<(usize, usize)>> {
        let mut expanded = Vec::new();
        let mut pairs = Vec::new();
        for (i, c) in cands.iter().enumerate() {
            if split_k {
                for &kb in &self.split_ks {
                    if is_valid(i, kb) {
                        let mut c = c.clone();
                        c.push(kb.to_string());
                        expanded.push(c);
                        pairs.push((i, kb));
                    }
                }
            } else {
                expanded.push(c.clone());
                pairs.push((i, 1));
            }
        }
        let mut encoded = Vec::new();
        for c in &expanded {
            if let Some(e) = self.encode(c)? {
                encoded.push(e);
            }
        }
        if encoded.is_empty() {
            return Ok(None);
        }
        let x: Vec<f32> = self
            .input_params
            .iter()
            .filter(|n| !self.const_inputs.contains(n))
            .map(|n| features.get(n.as_str()).copied().ok_or(MALFORMED))
            .collect::<R<_>>()?;
        let xe = self.input.predict(&x)?;
        let mut scored = Vec::new();
        for (i, e) in encoded.iter().enumerate() {
            let ce = self.config.predict(e)?;
            if ce.len() != xe.len() {
                return Err(MALFORMED);
            }
            let s = ce.iter().zip(&xe).fold(0.0f32, |acc, (a, b)| acc + a * b);
            scored.push((i, s));
        }
        stl_sort(&mut scored, &|a: &(usize, f32), b: &(usize, f32)| a.1 > b.1);
        Ok(scored.iter().find_map(|&(i, _)| pairs.get(i).copied()))
    }
}

/// `GetKernelAsTokens` of the 3-dimensional solvers: the name before '<', then the parameters up to the next '>',
/// split at commas, whitespace removed, empty tokens dropped.
fn tokens_3d(id: &str) -> Vec<String> {
    let strip = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    let Some(lt) = id.find('<') else { return vec![strip(id)].into_iter().filter(|s| !s.is_empty()).collect() };
    let mut out: Vec<String> = Vec::new();
    let prefix = strip(&id[..lt]);
    if !prefix.is_empty() {
        out.push(prefix);
    }
    if let Some(gt) = id[lt..].find('>').map(|x| x + lt)
        && gt > lt + 1
    {
        out.extend(id[lt + 1..gt].split(',').map(strip).filter(|s| !s.is_empty()));
    }
    out
}

/// libstdc++'s `std::sort` (introsort: median-of-three partitions to 16 elements, heapsort past twice the
/// logarithm's depth, then insertion sort), which orders equal elements as it happens to.
pub fn stl_sort<T: Copy>(v: &mut [T], less: &dyn Fn(&T, &T) -> bool) {
    let n = v.len();
    if n < 2 {
        return;
    }
    introsort(v, 0, n, 2 * (usize::BITS - 1 - n.leading_zeros()) as usize, less);
    if n > 16 {
        insertion(v, 0, 16, less);
        for i in 16..n {
            linear_insert(v, i, less);
        }
    } else {
        insertion(v, 0, n, less);
    }
}

fn introsort<T: Copy>(v: &mut [T], first: usize, mut last: usize, mut depth: usize, less: &dyn Fn(&T, &T) -> bool) {
    while last - first > 16 {
        if depth == 0 {
            heap_sort(&mut v[first..last], less);
            return;
        }
        depth -= 1;
        let mid = first + (last - first) / 2;
        let (a, b, c) = (first + 1, mid, last - 1);
        let m = if less(&v[a], &v[b]) {
            if less(&v[b], &v[c]) {
                b
            } else if less(&v[a], &v[c]) {
                c
            } else {
                a
            }
        } else if less(&v[a], &v[c]) {
            a
        } else if less(&v[b], &v[c]) {
            c
        } else {
            b
        };
        v.swap(first, m);
        let (mut lo, mut hi) = (first + 1, last);
        let cut = loop {
            while less(&v[lo], &v[first]) {
                lo += 1;
            }
            hi -= 1;
            while less(&v[first], &v[hi]) {
                hi -= 1;
            }
            if lo >= hi {
                break lo;
            }
            v.swap(lo, hi);
            lo += 1;
        };
        introsort(v, cut, last, depth, less);
        last = cut;
    }
}

fn insertion<T: Copy>(v: &mut [T], first: usize, last: usize, less: &dyn Fn(&T, &T) -> bool) {
    for i in first + 1..last {
        if less(&v[i], &v[first]) {
            let x = v[i];
            v.copy_within(first..i, first + 1);
            v[first] = x;
        } else {
            linear_insert(v, i, less);
        }
    }
}

fn linear_insert<T: Copy>(v: &mut [T], mut last: usize, less: &dyn Fn(&T, &T) -> bool) {
    let x = v[last];
    while less(&x, &v[last - 1]) {
        v[last] = v[last - 1];
        last -= 1;
    }
    v[last] = x;
}

/// `std::make_heap` then `std::sort_heap` (`__adjust_heap`, `__push_heap`).
fn heap_sort<T: Copy>(v: &mut [T], less: &dyn Fn(&T, &T) -> bool) {
    let len = v.len();
    if len >= 2 {
        let mut parent = (len - 2) / 2;
        loop {
            let x = v[parent];
            adjust_heap(v, parent, len, x, less);
            if parent == 0 {
                break;
            }
            parent -= 1;
        }
    }
    let mut last = len;
    while last > 1 {
        last -= 1;
        let x = v[last];
        v[last] = v[0];
        adjust_heap(v, 0, last, x, less);
    }
}

fn adjust_heap<T: Copy>(v: &mut [T], mut hole: usize, len: usize, x: T, less: &dyn Fn(&T, &T) -> bool) {
    let top = hole;
    let mut second = hole;
    while second < len.saturating_sub(1) / 2 {
        second = 2 * (second + 1);
        if less(&v[second], &v[second - 1]) {
            second -= 1;
        }
        v[hole] = v[second];
        hole = second;
    }
    if len & 1 == 0 && len >= 2 && second == (len - 2) / 2 {
        second = 2 * (second + 1);
        v[hole] = v[second - 1];
        hole = second - 1;
    }
    let mut parent = hole.wrapping_sub(1) / 2;
    while hole > top && less(&v[parent], &x) {
        v[hole] = v[parent];
        hole = parent;
        parent = hole.wrapping_sub(1) / 2;
    }
    v[hole] = x;
}

/// `GetFeatures3D`: x's channels and lengths, y's, the filter, left pads, adjusted strides, dilations, batch, bias
/// (0), each tensor's layout (NCDHW 0, NDHWC 1), the data type's `miopenDataType_t` value, direction and groups.
fn features_3d(v: &super::view::View, p: &Ck) -> HashMap<&'static str, f32> {
    let lay = if v.nhwc() { 1.0 } else { 0.0 };
    let dir = match v.dir {
        Dir::Fwd => 0.0,
        Dir::BwdData => 1.0,
        Dir::BwdFilter => 2.0,
    };
    let f = |x: usize| x as f32;
    HashMap::from([
        ("spatial_dim", 3.0),
        ("in_channels", f(v.c)),
        ("in_d", f(v.i[0])),
        ("in_h", f(v.i[1])),
        ("in_w", f(v.i[2])),
        ("out_channels", f(v.k)),
        ("out_d", f(v.o[0])),
        ("out_h", f(v.o[1])),
        ("out_w", f(v.o[2])),
        ("fil_d", f(v.f[0])),
        ("fil_h", f(v.f[1])),
        ("fil_w", f(v.f[2])),
        ("pad_d", f(v.pad[0])),
        ("pad_h", f(v.pad[1])),
        ("pad_w", f(v.pad[2])),
        ("conv_stride_d", f(p.s[0])),
        ("conv_stride_h", f(p.s[1])),
        ("conv_stride_w", f(p.s[2])),
        ("dilation_d", f(v.dil[0])),
        ("dilation_h", f(v.dil[1])),
        ("dilation_w", f(v.dil[2])),
        ("batchsize", f(v.n)),
        ("bias", 0.0),
        ("in_layout", lay),
        ("fil_layout", lay),
        ("out_layout", lay),
        ("precision", v.tx as f32),
        ("direction", dir),
        ("group_count", f(v.groups)),
    ])
}

/// The candidate-selection model of `solver` for `device` in `dir`.
fn model_3d(dir: &Path, device: &str, solver: &str) -> Option<Arc<Cs>> {
    cached(dir.join(format!("{device}_{solver}_metadata.tn.model")), |_| Cs::load(dir, device, solver))
}

/// The 3-dimensional solvers' `RunParameterPredictionModel`: the index into `valid` and split-K; `None` when it
/// fails (no model, a candidate it cannot encode, no candidate left).
pub fn cs_3d(model: &Cs, v: &super::view::View, p: &Ck, ab: AlphaBeta, valid: &[u16]) -> Option<(usize, usize)> {
    let ids: Vec<&str> = valid.iter().map(|&i| g::inst(i).id).collect();
    let cands: Vec<Vec<String>> = ids.iter().map(|id| tokens_3d(id)).collect();
    let wrw = p.dir == Dir::BwdFilter;
    let mut is_valid = |i: usize, kb: usize| {
        if !wrw {
            return kb == 0;
        }
        g::by_id(p, ab, ids[i]).is_some_and(|x| p.supports(g::inst(x), kb))
    };
    model.select(&features_3d(v, p), &cands, wrw, &mut is_valid).ok().flatten()
}

// ----- HeuristicInit -----

fn ai_env(id: u64) -> &'static str {
    match id {
        137 => "MIOPEN_DEBUG_GROUP_CONV_IMPLICIT_GEMM_HIP_FWD_XDLOPS_AI_HEUR",
        155 => "MIOPEN_DEBUG_GROUP_CONV_IMPLICIT_GEMM_HIP_BWD_XDLOPS_AI_HEUR",
        156 => "MIOPEN_DEBUG_GROUP_CONV_IMPLICIT_GEMM_HIP_WRW_XDLOPS_AI_HEUR",
        138 => "MIOPEN_DEBUG_3D_CONV_IMPLICIT_GEMM_HIP_FWD_XDLOPS_AI_HEUR",
        141 => "MIOPEN_DEBUG_3D_CONV_IMPLICIT_GEMM_HIP_BWD_XDLOPS_AI_HEUR",
        _ => "MIOPEN_DEBUG_3D_CONV_IMPLICIT_GEMM_HIP_WRW_XDLOPS_AI_HEUR",
    }
}

/// The 3-dimensional forward solver's fixed choices for half and bfloat16 on gfx942 and gfx950 (more than 8 input
/// channels, one group, alpha 1 and beta 0), by output channels below 64 or not.
fn fixed_3d(ty: u32, small: bool) -> &'static str {
    match (ty, small) {
        (miopenBFloat16, true) => concat!(
            "DeviceGroupedConvFwdMultipleABD_Xdl_CShuffle_V3<256, 64, 64, 64, Default, 32, 32, 1, 1, 8, 8, 8, 1, 1, ",
            "BlkGemmPipelineScheduler: Intrawave, BlkGemmPipelineVersion: v3>"
        ),
        (_, false) => concat!(
            "DeviceGroupedConvFwdMultipleABD_Xdl_CShuffle_V3<256, 128, 128, 64, Default, 32, 32, 2, 2, 8, 8, 8, 1, 1, ",
            "BlkGemmPipelineScheduler: Intrawave, BlkGemmPipelineVersion: v3>"
        ),
        (_, true) => concat!(
            "DeviceGroupedConvFwdMultipleABD_Xdl_CShuffle_V3<64, 16, 16, 128, Default, 16, 16, 1, 1, 8, 8, 4, 1, 1, ",
            "BlkGemmPipelineScheduler: Interwave, BlkGemmPipelineVersion: v1>"
        ),
    }
}

/// The instance solver `id` runs on the problem without tuning (`HeuristicInit`), with alpha-beta case `ab`:
/// `None` when no instance supports it, or when the backward-weights model picks no split-K (MIOpen's kernel id
/// stays empty and names no instance).
pub fn choose(id: u64, v: &super::view::View, ab: AlphaBeta) -> Option<Choice> {
    // The models' picks, by problem and the variables that steer them.
    static PICKS: OnceLock<Mutex<HashMap<String, Option<Choice>>>> = OnceLock::new();
    let key = format!(
        "{id} {ab:?} {v:?} {:?} {:?} {:?}",
        super::tunanet::device_name(),
        env::bool_value(ai_env(id)),
        env::num("MIOPEN_DEBUG_3D_CONV_IMPLICIT_GEMM_HIP_FWD_XDLOPS_IDX_OVERRIDE")
    );
    let picks = PICKS.get_or_init(Default::default);
    if let Some(c) = picks.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return *c;
    }
    let h = Heuristics {
        dir: crate::db::system_db_path(),
        device: &super::tunanet::device_name().unwrap_or_default(),
        ai: !env::disabled(ai_env(id)),
        idx_override: env::num("MIOPEN_DEBUG_3D_CONV_IMPLICIT_GEMM_HIP_FWD_XDLOPS_IDX_OVERRIDE").unwrap_or(0),
    };
    let c = h.choose(id, v, ab);
    picks.lock().unwrap_or_else(|e| e.into_inner()).insert(key, c);
    c
}

/// What `HeuristicInit` reads besides the problem: the model files' directory, the device name, whether the
/// solver's `..._AI_HEUR` variable leaves the models on, and the 3-dimensional forward solver's index override.
pub struct Heuristics<'a> {
    pub dir: &'a Path,
    pub device: &'a str,
    pub ai: bool,
    pub idx_override: u64,
}

impl Heuristics<'_> {
    /// [`choose`] under these settings.
    pub fn choose(&self, id: u64, v: &super::view::View, ab: AlphaBeta) -> Option<Choice> {
        let p = Ck::of(v);
        let valid = g::valid(&p, ab);
        if valid.is_empty() {
            return None;
        }
        let pick = |i: usize, kb: usize| -> Option<Choice> {
            let at = *valid.get(i)?;
            Some(Choice { inst: g::by_id(&p, ab, g::inst(at).id)?, kb })
        };
        let device = self.device;
        let ai_type = matches!(v.tx, miopenFloat | miopenHalf | miopenBFloat16);
        let half = matches!(v.tx, miopenHalf | miopenBFloat16);
        match id {
            137 | 155 | 156 => {
                // `IsModelApplicable`.
                if matches!(device, "gfx90a" | "gfx942" | "gfx950") && ai_type && self.ai {
                    let solver = match id {
                        137 => "ConvHipIgemmGroupFwdXdlops",
                        155 => "ConvHipIgemmGroupBwdXdlops",
                        _ => "ConvHipIgemmGroupWrwXdlops",
                    };
                    if let Some(m) = model_2d(self.dir, device, solver)
                        && let Some((i, kb)) = ktn_2d(&m, v, &p, &valid)
                    {
                        return pick(i, kb);
                    }
                }
                pick(0, 1)
            }
            138 => {
                if self.idx_override != 0 && half && (self.idx_override as usize) < valid.len() {
                    return pick(self.idx_override as usize, 1);
                }
                if half && matches!(device, "gfx942" | "gfx950") && v.c > 8 && v.groups == 1 && ab == AlphaBeta::Default
                {
                    let want = fixed_3d(v.tx, v.k < 64);
                    if let Some(i) = valid.iter().position(|&x| g::inst(x).id == want) {
                        return pick(i, 1);
                    }
                }
                if ai_type
                    && self.ai
                    && let Some(m) = model_3d(self.dir, device, "ConvHipImplicitGemm3DGroupFwdXdlops")
                    && let Some((i, _)) = cs_3d(&m, v, &p, ab, &valid)
                {
                    return pick(i, 1);
                }
                pick(0, 1)
            }
            _ => {
                let solver = if id == 141 {
                    "ConvHipImplicitGemm3DGroupBwdXdlops"
                } else {
                    "ConvHipImplicitGemm3DGroupWrwXdlops"
                };
                if ai_type
                    && self.ai
                    && let Some(m) = model_3d(self.dir, device, solver)
                    && let Some((i, kb)) = cs_3d(&m, v, &p, ab, &valid)
                {
                    return pick(i, kb);
                }
                pick(0, 1)
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/zlocm-dnn/conv/ck_ai.rs"]
mod tests;
