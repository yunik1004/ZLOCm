//! MIOpen 7.2.4's AI immediate-mode fallback for convolutions (TunaNet, `conv/heuristics/ai_heuristics.cpp:49-720`):
//! a Keras network, saved by frugally-deep, that ranks MIOpen's solvers for a 2-dimensional problem. The model and
//! its metadata are MIOpen's own files in the system database directory (`<arch>.tn.model`,
//! `<arch>_metadata.tn.model`); a gfx950 device uses gfx942's (`GetModel`: "until we have a gfx950 model"), any
//! other device but gfx942 and gfx90a gfx908's. Features, their normalization, the problems each model takes and the
//! ranking (scores in decreasing order, names MIOpen does not know dropped) are MIOpen's.

use super::algo::Dir;
use crate::entry::R;
use crate::msgpack::{MALFORMED, Value};
use crate::solvers;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use zlocm_dnn_sys::miopenDataType_t::*;

/// A JSON text as a value (objects as maps with string keys, numbers as integers when written without a fraction or
/// exponent).
pub fn parse_json(text: &str) -> R<Value> {
    let mut p = Json { b: text.as_bytes(), i: 0 };
    let v = p.value(0)?;
    p.ws();
    if p.i == p.b.len() { Ok(v) } else { Err(MALFORMED) }
}

struct Json<'a> {
    b: &'a [u8],
    i: usize,
}

impl Json<'_> {
    fn ws(&mut self) {
        while self.i < self.b.len() && self.b[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }

    fn eat(&mut self, c: u8) -> bool {
        self.ws();
        let ok = self.b.get(self.i) == Some(&c);
        if ok {
            self.i += 1;
        }
        ok
    }

    fn lit(&mut self, s: &str, v: Value) -> R<Value> {
        if self.b[self.i..].starts_with(s.as_bytes()) {
            self.i += s.len();
            Ok(v)
        } else {
            Err(MALFORMED)
        }
    }

    fn string(&mut self) -> R<String> {
        if !self.eat(b'"') {
            return Err(MALFORMED);
        }
        let mut out = Vec::new();
        loop {
            let c = *self.b.get(self.i).ok_or(MALFORMED)?;
            self.i += 1;
            match c {
                b'"' => break,
                b'\\' => {
                    let e = *self.b.get(self.i).ok_or(MALFORMED)?;
                    self.i += 1;
                    match e {
                        b'n' => out.push(b'\n'),
                        b't' => out.push(b'\t'),
                        b'r' => out.push(b'\r'),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'u' => {
                            let h = std::str::from_utf8(self.b.get(self.i..self.i + 4).ok_or(MALFORMED)?)
                                .map_err(|_| MALFORMED)?;
                            let ch = u32::from_str_radix(h, 16).map_err(|_| MALFORMED)?;
                            self.i += 4;
                            let ch = char::from_u32(ch).unwrap_or('\u{fffd}');
                            out.extend_from_slice(ch.to_string().as_bytes());
                        }
                        c => out.push(c),
                    }
                }
                c => out.push(c),
            }
        }
        String::from_utf8(out).map_err(|_| MALFORMED)
    }

    fn value(&mut self, depth: usize) -> R<Value> {
        if depth > 64 {
            return Err(MALFORMED);
        }
        self.ws();
        match *self.b.get(self.i).ok_or(MALFORMED)? {
            b'{' => {
                self.i += 1;
                let mut m = Vec::new();
                if !self.eat(b'}') {
                    loop {
                        let k = self.string()?;
                        if !self.eat(b':') {
                            return Err(MALFORMED);
                        }
                        m.push((Value::Str(k), self.value(depth + 1)?));
                        if self.eat(b'}') {
                            break;
                        }
                        if !self.eat(b',') {
                            return Err(MALFORMED);
                        }
                    }
                }
                Ok(Value::Map(m))
            }
            b'[' => {
                self.i += 1;
                let mut v = Vec::new();
                if !self.eat(b']') {
                    loop {
                        v.push(self.value(depth + 1)?);
                        if self.eat(b']') {
                            break;
                        }
                        if !self.eat(b',') {
                            return Err(MALFORMED);
                        }
                    }
                }
                Ok(Value::Array(v))
            }
            b'"' => Ok(Value::Str(self.string()?)),
            b't' => self.lit("true", Value::Bool(true)),
            b'f' => self.lit("false", Value::Bool(false)),
            b'n' => self.lit("null", Value::Nil),
            _ => {
                let start = self.i;
                while self.i < self.b.len() && matches!(self.b[self.i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9')
                {
                    self.i += 1;
                }
                let s = std::str::from_utf8(&self.b[start..self.i]).map_err(|_| MALFORMED)?;
                if let Ok(v) = s.parse::<i128>() {
                    Ok(Value::Int(v))
                } else {
                    s.parse::<f64>().map(Value::Float).map_err(|_| MALFORMED)
                }
            }
        }
    }
}

/// frugally-deep's floats: base64 strings of little-endian `float`s, concatenated.
fn floats(v: &Value) -> R<Vec<f32>> {
    let mut out = Vec::new();
    for s in v.array()? {
        let b = crate::miopen_ser::base64(s.string()?).ok_or(MALFORMED)?;
        let (chunks, rest) = b.as_chunks::<4>();
        if !rest.is_empty() {
            return Err(MALFORMED);
        }
        out.extend(chunks.iter().map(|&c| f32::from_le_bytes(c)));
    }
    Ok(out)
}

/// A layer of the network.
enum Layer {
    Input {
        width: usize,
    },
    /// `y = x W + b` on each row of the input (W row-major, inputs by units), with its activation.
    Dense {
        w: Vec<f32>,
        b: Vec<f32>,
        units: usize,
        relu: bool,
    },
    ReLU,
    Add,
    /// Rows of a table (`input_dim` by `dim`) picked by the input's values, each truncated to an index.
    Embedding {
        w: Vec<f32>,
        dim: usize,
    },
    /// Keras' LSTM (gates input, forget, cell, output; sigmoid and tanh): over the input's rows from the initial
    /// state its second and third inputs give (zeros without), its outputs the last hidden state or every one
    /// (`return_sequences`), then the final hidden and cell states (`return_state`).
    Lstm {
        w: Vec<f32>,
        u: Vec<f32>,
        b: Vec<f32>,
        units: usize,
        sequences: bool,
    },
}

/// A tensor: rows of `width` values (a vector is one row).
#[derive(Clone, Debug, PartialEq)]
pub struct Tensor {
    pub v: Vec<f32>,
    pub width: usize,
}

fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

/// A Keras functional network (frugally-deep's format) of dense, ReLU, sum, embedding and LSTM layers, the layers
/// TunaNet's and KernelTuningNet's models use.
pub struct Network {
    /// Layers in evaluation order, with the (layer, output) pairs they read.
    layers: Vec<(Layer, Vec<(usize, usize)>)>,
    inputs: Vec<usize>,
    outputs: Vec<(usize, usize)>,
}

impl Network {
    /// A frugally-deep model (`fdeep::load_model`).
    pub fn parse(model: &Value) -> R<Self> {
        let cfg = model.at("architecture")?.at("config")?;
        let params = model.at("trainable_params")?;
        let mut names: HashMap<String, usize> = HashMap::new();
        let mut layers = Vec::new();
        let flag = |c: &Value, k: &str| c.member(k).is_some_and(|u| u == &Value::Bool(true));
        for l in cfg.at("layers")?.array()? {
            let name = l.at("name")?.string()?.to_owned();
            let c = l.at("config")?;
            let mut inputs = Vec::new();
            for node in l.at("inbound_nodes")?.array()? {
                for i in node.array()? {
                    let a = i.array()?;
                    let from = a.first().ok_or(MALFORMED)?.string()?;
                    let out: usize = a.get(2).map_or(Ok(0), |o| o.as_())?;
                    inputs.push((*names.get(from).ok_or(MALFORMED)?, out));
                }
            }
            let layer = match l.at("class_name")?.string()? {
                "InputLayer" => {
                    let shape = c.member("batch_input_shape").or(c.member("batch_shape")).ok_or(MALFORMED)?;
                    Layer::Input { width: shape.array()?.last().ok_or(MALFORMED)?.as_()? }
                }
                "Dense" => {
                    let p = params.at(&name)?;
                    let activation = c.at("activation")?.string()?;
                    if !matches!(activation, "linear" | "relu") {
                        return Err(MALFORMED);
                    }
                    let units: usize = c.at("units")?.as_()?;
                    let b = if c.member("use_bias").is_some_and(|u| u == &Value::Bool(false)) {
                        vec![0.0; units]
                    } else {
                        floats(p.at("bias")?)?
                    };
                    Layer::Dense { w: floats(p.at("weights")?)?, b, units, relu: activation == "relu" }
                }
                "ReLU" => {
                    let plain = c.member("max_value").is_none_or(|v| v == &Value::Nil)
                        && c.member("negative_slope").is_none_or(|v| v.float().is_ok_and(|s| s == 0.0))
                        && c.member("threshold").is_none_or(|v| v.float().is_ok_and(|s| s == 0.0));
                    if !plain {
                        return Err(MALFORMED);
                    }
                    Layer::ReLU
                }
                "Add" => Layer::Add,
                "Embedding" => {
                    Layer::Embedding { w: floats(params.at(&name)?.at("weights")?)?, dim: c.at("output_dim")?.as_()? }
                }
                "LSTM" => {
                    let plain = c.at("activation")?.string()? == "tanh"
                        && c.at("recurrent_activation")?.string()? == "sigmoid"
                        && !flag(c, "go_backwards")
                        && !flag(c, "stateful")
                        && !flag(c, "time_major")
                        && flag(c, "use_bias");
                    if !plain {
                        return Err(MALFORMED);
                    }
                    let p = params.at(&name)?;
                    Layer::Lstm {
                        w: floats(p.at("weights")?)?,
                        u: floats(p.at("recurrent_weights")?)?,
                        b: floats(p.at("bias")?)?,
                        units: c.at("units")?.as_()?,
                        sequences: flag(c, "return_sequences"),
                    }
                }
                _ => return Err(MALFORMED),
            };
            names.insert(name, layers.len());
            layers.push((layer, inputs));
        }
        let refs = |key: &str| -> R<Vec<(usize, usize)>> {
            cfg.at(key)?
                .array()?
                .iter()
                .map(|o| {
                    let a = o.array()?;
                    let l = *names.get(a.first().ok_or(MALFORMED)?.string()?).ok_or(MALFORMED)?;
                    Ok((l, a.get(2).map_or(Ok(0), |x| x.as_())?))
                })
                .collect()
        };
        let inputs = refs("input_layers")?.into_iter().map(|r| r.0).collect();
        Ok(Self { layers, inputs, outputs: refs("output_layers")? })
    }

    /// The network's single output for its single input `x` (`model.predict`).
    pub fn predict(&self, x: &[f32]) -> R<Vec<f32>> {
        let width = match self.inputs.first().map(|&i| &self.layers[i].0) {
            Some(Layer::Input { width }) => *width,
            _ => return Err(MALFORMED),
        };
        let out = self.predict_all(&[Tensor { v: x.to_vec(), width }])?;
        out.into_iter().next().map(|t| t.v).ok_or(MALFORMED)
    }

    /// The network's outputs for its inputs.
    pub fn predict_all(&self, xs: &[Tensor]) -> R<Vec<Tensor>> {
        let mut vals: Vec<Vec<Tensor>> = Vec::with_capacity(self.layers.len());
        for (li, (layer, inputs)) in self.layers.iter().enumerate() {
            let input = |k: usize| -> R<&Tensor> {
                let &(l, o) = inputs.get(k).ok_or(MALFORMED)?;
                vals.get(l).and_then(|v: &Vec<Tensor>| v.get(o)).ok_or(MALFORMED)
            };
            let v = match layer {
                Layer::Input { width } => {
                    let at = self.inputs.iter().position(|&i| i == li).ok_or(MALFORMED)?;
                    let x = xs.get(at).ok_or(MALFORMED)?;
                    if x.width != *width || x.v.len() % width != 0 {
                        return Err(MALFORMED);
                    }
                    vec![x.clone()]
                }
                Layer::Dense { w, b, units, relu } => {
                    let x = input(0)?;
                    if w.len() != x.width * units || b.len() != *units {
                        return Err(MALFORMED);
                    }
                    let mut y = Vec::with_capacity(x.v.len() / x.width * units);
                    for row in x.v.chunks(x.width) {
                        let mut r = b.clone();
                        for (i, &xi) in row.iter().enumerate() {
                            for (j, rj) in r.iter_mut().enumerate() {
                                *rj += xi * w[i * units + j];
                            }
                        }
                        if *relu {
                            r.iter_mut().for_each(|v| *v = v.max(0.0));
                        }
                        y.extend(r);
                    }
                    vec![Tensor { v: y, width: *units }]
                }
                Layer::ReLU => {
                    let x = input(0)?;
                    vec![Tensor { v: x.v.iter().map(|v| v.max(0.0)).collect(), width: x.width }]
                }
                Layer::Add => {
                    let mut y = input(0)?.clone();
                    for k in 1..inputs.len() {
                        for (a, b) in y.v.iter_mut().zip(&input(k)?.v) {
                            *a += b;
                        }
                    }
                    vec![y]
                }
                Layer::Embedding { w, dim } => {
                    let x = input(0)?;
                    let mut y = Vec::with_capacity(x.v.len() * dim);
                    for &i in &x.v {
                        let i = i as usize;
                        y.extend_from_slice(w.get(i * dim..(i + 1) * dim).ok_or(MALFORMED)?);
                    }
                    vec![Tensor { v: y, width: *dim }]
                }
                Layer::Lstm { w, u, b, units, sequences } => {
                    let x = input(0)?;
                    let n = *units;
                    if w.len() != x.width * 4 * n || u.len() != n * 4 * n || b.len() != 4 * n {
                        return Err(MALFORMED);
                    }
                    let mut h = if inputs.len() > 1 { input(1)?.v.clone() } else { vec![0.0; n] };
                    let mut c = if inputs.len() > 2 { input(2)?.v.clone() } else { vec![0.0; n] };
                    if h.len() != n || c.len() != n {
                        return Err(MALFORMED);
                    }
                    let mut seq = Vec::new();
                    for row in x.v.chunks(x.width) {
                        let mut z = b.clone();
                        for (i, &xi) in row.iter().enumerate() {
                            for (j, zj) in z.iter_mut().enumerate() {
                                *zj += xi * w[i * 4 * n + j];
                            }
                        }
                        for (i, &hi) in h.iter().enumerate() {
                            for (j, zj) in z.iter_mut().enumerate() {
                                *zj += hi * u[i * 4 * n + j];
                            }
                        }
                        for j in 0..n {
                            let (ig, fg, cg, og) =
                                (sigmoid(z[j]), sigmoid(z[n + j]), z[2 * n + j].tanh(), sigmoid(z[3 * n + j]));
                            c[j] = fg * c[j] + ig * cg;
                            h[j] = og * c[j].tanh();
                        }
                        if *sequences {
                            seq.extend_from_slice(&h);
                        }
                    }
                    let first = if *sequences { seq } else { h.clone() };
                    vec![Tensor { v: first, width: n }, Tensor { v: h, width: n }, Tensor { v: c, width: n }]
                }
            };
            vals.push(v);
        }
        self.outputs.iter().map(|&(l, o)| vals.get(l).and_then(|v| v.get(o)).cloned().ok_or(MALFORMED)).collect()
    }
}

/// The two TunaNet feature sets: gfx908's (with depth, overall statistics) and gfx942's (2-D, test statistics).
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Gfx908,
    Gfx942,
}

/// A loaded model with its metadata (`immed_mode::Model`, `Metadata`).
pub struct Model {
    kind: Kind,
    net: Network,
    mean: Vec<f32>,
    std: Vec<f32>,
    directions: HashMap<String, f32>,
    precisions: HashMap<String, f32>,
    layouts: HashMap<String, f32>,
    /// Solver names by output index.
    solvers: HashMap<usize, String>,
    offset: usize,
}

fn encodings(v: &Value) -> R<HashMap<String, f32>> {
    let Value::Map(m) = v else { return Err(MALFORMED) };
    m.iter().map(|(k, v)| Ok((k.string()?.to_owned(), v.float()? as f32))).collect()
}

impl Model {
    /// The model of `arch` from the files in `dir`.
    pub fn load(dir: &Path, arch: &str) -> R<Self> {
        let read = |f: String| -> R<Value> {
            let text = std::fs::read_to_string(dir.join(f))
                .map_err(|_| zlocm_dnn_sys::miopenStatus_t::miopenStatusInternalError)?;
            parse_json(&text)
        };
        let meta = read(format!("{arch}_metadata.tn.model"))?;
        let net = Network::parse(&read(format!("{arch}.tn.model"))?)?;
        let kind = if arch == "gfx942" { Kind::Gfx942 } else { Kind::Gfx908 };
        let features: Vec<&str> =
            meta.at("conv_params_used_as_features")?.array()?.iter().map(|f| f.string()).collect::<R<_>>()?;
        let stats = meta.at("stats")?.at(if kind == Kind::Gfx942 { "test" } else { "overall" })?.at("features")?;
        let look = |which: &str| -> R<Vec<f32>> {
            let m = stats.at(which)?;
            features.iter().map(|f| Ok(m.at(f)?.float()? as f32)).collect()
        };
        let enc = meta.at("encodings")?;
        let solvers = encodings(enc.at("solver")?)?.into_iter().map(|(k, v)| (v as usize, k)).collect();
        let (outputs, n): (usize, usize) = (meta.at("num_outputs")?.as_()?, meta.at("num_solvers")?.as_()?);
        Ok(Self {
            kind,
            net,
            mean: look("mean")?,
            std: look("std")?,
            directions: encodings(enc.at("Direction")?)?,
            precisions: encodings(enc.at("Precision")?)?,
            layouts: encodings(enc.at("Layout")?)?,
            solvers,
            offset: outputs.checked_sub(n).ok_or(MALFORMED)?,
        })
    }

    /// The solver names the model may predict.
    pub fn solver_names(&self) -> impl Iterator<Item = &str> {
        self.solvers.values().map(String::as_str)
    }

    /// `IsProblemSupported`, but for its last check (that one of the solvers it may predict applies), left to the
    /// caller.
    pub fn takes(&self, f: &Features) -> bool {
        let dtype = matches!(f.dtype, miopenFloat | miopenHalf | miopenBFloat16);
        match self.kind {
            Kind::Gfx942 => {
                f.spatial == 2
                    && matches!(f.layout.as_str(), "NCHW" | "NHWC")
                    && f.stride == [f.stride[0]; 2]
                    && f.dil == [f.dil[0]; 2]
                    && dtype
            }
            Kind::Gfx908 => {
                f.spatial == 2
                    && f.groups == 1
                    && matches!(f.layout.as_str(), "NCHW" | "NCDHW")
                    && f.fil[0] == f.fil[1]
                    && f.pad[0] == f.pad[1]
                    && f.stride[0] == f.stride[1]
                    && f.dil == [1, 1]
                    && dtype
            }
        }
    }

    /// `ToFeatures`, normalized.
    fn features(&self, f: &Features) -> R<Vec<f32>> {
        let precision = match f.dtype {
            miopenBFloat16 => "BF16",
            miopenHalf => "FP16",
            _ => "FP32",
        };
        let enc = |m: &HashMap<String, f32>, k: &str| m.get(k).copied().ok_or(MALFORMED);
        let (layout, precision, dir) =
            (enc(&self.layouts, &f.layout)?, enc(&self.precisions, precision)?, enc(&self.directions, f.dir)?);
        let u = |v: usize| v as f32;
        let i = |v: i64| v as f32;
        let mut x = match self.kind {
            Kind::Gfx942 => vec![
                u(f.c),
                u(f.ihw[0]),
                u(f.ihw[1]),
                u(f.k),
                u(f.ohw[0]),
                u(f.ohw[1]),
                u(f.fil[0]),
                u(f.fil[1]),
                i(f.pad[0]),
                i(f.pad[1]),
                i(f.stride[0]),
                i(f.stride[1]),
                i(f.dil[0]),
                i(f.dil[1]),
                u(f.n),
                layout,
                precision,
                dir,
                u(f.groups),
            ],
            Kind::Gfx908 => vec![
                u(f.c),
                1.0,
                u(f.ihw[0]),
                u(f.ihw[1]),
                1.0,
                u(f.fil[0]),
                u(f.fil[1]),
                u(f.k),
                1.0,
                u(f.ohw[0]),
                u(f.ohw[1]),
                u(f.n),
                1.0,
                i(f.pad[0]),
                i(f.pad[1]),
                1.0,
                i(f.stride[0]),
                i(f.stride[1]),
                i(f.dil[0]),
                i(f.dil[1]),
                layout,
                precision,
                dir,
                u(f.groups),
            ],
        };
        if x.len() != self.mean.len() {
            return Err(MALFORMED);
        }
        for (k, v) in x.iter_mut().enumerate() {
            *v = (*v - self.mean[k]) / self.std[k];
        }
        Ok(x)
    }

    /// `Forward` then `ProcessPredictions`: the registry ids of the solvers by decreasing score.
    pub fn rank(&self, f: &Features) -> R<Vec<u64>> {
        let out = self.net.predict(&self.features(f)?)?;
        let mut scores: Vec<(usize, f32)> =
            out.get(self.offset..).ok_or(MALFORMED)?.iter().copied().enumerate().collect();
        scores.sort_by(|a, b| b.1.total_cmp(&a.1));
        Ok(scores
            .into_iter()
            .filter_map(|(i, _)| self.solvers.get(&i).and_then(|n| solvers::by_name(n)).map(|e| e.id))
            .collect())
    }
}

/// A problem as TunaNet sees it (`conv::ProblemDescription`): x's channels and size, y's, the filter, pads, strides,
/// dilations, batch, MIOpen's layout of the input, data type, direction letter and groups.
pub struct Features {
    pub spatial: usize,
    pub c: usize,
    pub ihw: [usize; 2],
    pub k: usize,
    pub ohw: [usize; 2],
    pub fil: [usize; 2],
    pub pad: [i64; 2],
    pub stride: [i64; 2],
    pub dil: [i64; 2],
    pub n: usize,
    pub layout: String,
    pub dtype: u32,
    pub dir: &'static str,
    pub groups: usize,
}

/// The model MIOpen uses for device `device` (`GetModel`), loaded once per process from `dir`; `None` when its files
/// do not load (MIOpen's `Unable to load AI model file`, caught, which leaves the fallback to WTI).
pub fn model(dir: &Path, device: &str) -> Option<Arc<Model>> {
    static MODELS: OnceLock<Mutex<HashMap<String, Option<Arc<Model>>>>> = OnceLock::new();
    let arch = match device {
        "gfx950" | "gfx942" => "gfx942",
        "gfx90a" => "gfx90a",
        _ => "gfx908",
    };
    let key = format!("{}|{arch}", dir.display());
    let mut m = MODELS.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    m.entry(key)
        .or_insert_with(|| if arch == "gfx90a" { None } else { Model::load(dir, arch).ok().map(Arc::new) })
        .clone()
}

/// The model of the device zlocm's HIP reports (`ZLOCM_ARCH`'s profile, else gfx950; `MIOPEN_DEVICE_ARCH` and
/// `MIOPEN_DEBUG_ENFORCE_DEVICE` apply, as `Handle::GetDeviceName`), from the system database directory.
pub fn device_model() -> Option<Arc<Model>> {
    model(crate::db::system_db_path(), &device_name()?)
}

/// The device name MIOpen's heuristics see (`Handle::GetDeviceName`): `ZLOCM_ARCH`'s profile, else gfx950's,
/// as `MIOPEN_DEVICE_ARCH` and `MIOPEN_DEBUG_ENFORCE_DEVICE` leave it.
pub fn device_name() -> Option<String> {
    let arch = std::env::var("ZLOCM_ARCH").ok().filter(|a| !a.is_empty());
    let profile = zlocm_isa::profile(arch.as_deref().unwrap_or("gfx950")).or_else(|| zlocm_isa::profile("gfx950"))?;
    Some(crate::db::device_name(profile.device.gcn_arch_name).1)
}

/// The direction letter of `dir`.
pub fn dir_letter(dir: Dir) -> &'static str {
    match dir {
        Dir::Fwd => "F",
        Dir::BwdData => "B",
        Dir::BwdFilter => "W",
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/zlocm-dnn/conv/tunanet.rs"]
mod tests;
