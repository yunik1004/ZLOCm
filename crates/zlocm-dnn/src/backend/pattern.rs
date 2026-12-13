//! A finalized graph's engines, as MIOpen 7.2.4's `findEngines` (`projects/miopen/src/graphapi/find_engine.cpp:1038`)
//! finds them: the graph is tested against MIOpen's three patterns in turn (attention forward, attention backward,
//! convolution + bias + residual add + ReLU forward), and the first it matches gives its engines; a graph matching
//! none has none. A match is MIOpen's `isIsomorphic` (`opgraph.cpp:280-313`): the same number of operations and of
//! edges, the same operation names, the same in- and out-degrees and the same paths of names from the graph's source
//! to its sink. The attention patterns' engines are the find 2.0 solutions of their MHA problem (`mha`), each run by
//! MIOpen's `GraphExecutorFind20`; the convolution pattern's one engine is MIOpen's
//! `ConvBiasResAddActivForwardExecutor`.

use super::graph::{Fp, Graph, Op, Tensor};
use super::mha;
use super::serial;
use crate::conv::algo::Dir;
use crate::entry::{BAD_PARM, R};
use crate::find::{Container, Problem};
use crate::handle::handle;
use crate::miopen_ser::{self, Executor};
use crate::msgpack::Value;
use crate::ops_find::{self, Operator};
use crate::tensor::TensorDesc;
use std::collections::HashMap;
use std::rc::Rc;
use zlocm_dnn_sys::miopenPointwiseMode_t::*;
use zlocm_dnn_sys::miopenProblemDirection_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;

/// What an operation is to MIOpen's matching, its `signName`: kind and mode.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Sign {
    Conv(Dir),
    Matmul,
    Pw(u32),
    Red(u32),
    Rng,
    Reshape,
    /// `INTERNAL::SRC` and `INTERNAL::SINK`.
    Source,
    Sink,
}

impl Sign {
    /// A key distinct for each sign, to sort them by.
    fn key(self) -> (u8, u32) {
        match self {
            Self::Conv(d) => (0, d as u32),
            Self::Matmul => (1, 0),
            Self::Pw(m) => (2, m),
            Self::Red(m) => (3, m),
            Self::Rng => (4, 0),
            Self::Reshape => (5, 0),
            Self::Source => (6, 0),
            Self::Sink => (7, 0),
        }
    }
}

impl Ord for Sign {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        self.key().cmp(&o.key())
    }
}

impl PartialOrd for Sign {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}

/// A pattern's operation (a line of MIOpen's `PatternGraphGenerator`): its sign, input names, output name, and
/// whether its two inputs bind in either order (where MIOpen's walk tells them apart by the tensor it arrived by)
/// rather than as written (where it takes an operand by position).
pub type Node = (Sign, &'static [&'static str], &'static str, bool);

pub fn sign(op: &Op) -> Sign {
    match op {
        Op::Conv { dir, .. } => Sign::Conv(*dir),
        Op::Pointwise { pw, .. } => Sign::Pw(pw.mode),
        Op::Matmul { .. } => Sign::Matmul,
        Op::Reduction { op, .. } => Sign::Red(*op),
        Op::Rng { .. } => Sign::Rng,
        Op::Reshape { .. } => Sign::Reshape,
    }
}

/// A graph as MIOpen's `OpGraphBuilder::build` connects it (`opgraph.cpp:35-102`): a tensor written by one operation
/// and read by others is an edge to each reader, one no operation writes an edge from the source to each reader, one
/// nobody reads an edge from its writer to the sink. Nodes are the operations, then the source, then the sink.
struct Shape {
    signs: Vec<Sign>,
    /// Each node's edges out: the node they go to and the tensor (graph id, or pattern position).
    out: Vec<Vec<(usize, i64)>>,
    ins: Vec<usize>,
}

impl Shape {
    /// `ops` as (sign, inputs, outputs).
    fn new(ops: &[(Sign, Vec<i64>, Vec<i64>)]) -> Self {
        let n = ops.len();
        let (src, sink) = (n, n + 1);
        let mut signs: Vec<Sign> = ops.iter().map(|o| o.0).collect();
        signs.extend([Sign::Source, Sign::Sink]);
        // Tensors in the order first met: readers, writer.
        let mut order = Vec::new();
        let mut edges: HashMap<i64, (Option<usize>, Vec<usize>)> = HashMap::new();
        for (i, (_, inputs, outputs)) in ops.iter().enumerate() {
            for &t in inputs {
                edges
                    .entry(t)
                    .or_insert_with(|| {
                        order.push(t);
                        (None, Vec::new())
                    })
                    .1
                    .push(i);
            }
            for &t in outputs {
                edges
                    .entry(t)
                    .or_insert_with(|| {
                        order.push(t);
                        (None, Vec::new())
                    })
                    .0 = Some(i);
            }
        }
        let mut out = vec![Vec::new(); n + 2];
        let mut ins = vec![0; n + 2];
        for t in order {
            let (writer, readers) = &edges[&t];
            match (writer, readers.is_empty()) {
                (Some(w), false) => readers.iter().for_each(|&r| out[*w].push((r, t))),
                (None, _) => readers.iter().for_each(|&r| out[src].push((r, t))),
                (Some(w), true) => out[*w].push((sink, t)),
            }
        }
        for o in &out {
            for &(d, _) in o {
                ins[d] += 1;
            }
        }
        Self { signs, out, ins }
    }

    fn nodes(&self) -> usize {
        self.signs.len() - 2
    }

    /// `numEdges`: the operations' edges out, less those to the sink.
    fn edges(&self) -> usize {
        self.out[..self.nodes()].iter().map(Vec::len).sum::<usize>() - self.ins[self.nodes() + 1]
    }

    /// `getAllPaths`: every path of signs from the source to the sink; `None` past `limit` paths or on a cycle
    /// (where MIOpen's walk does not end).
    fn paths(&self, limit: usize) -> Option<Vec<Vec<Sign>>> {
        let n = self.nodes();
        let mut done = Vec::new();
        let mut todo = std::collections::VecDeque::from([vec![n]]);
        while let Some(path) = todo.pop_front() {
            let last = *path.last()?;
            if self.out[last].is_empty() {
                done.push(path.iter().map(|&i| self.signs[i]).collect());
                if done.len() > limit {
                    return None;
                }
                continue;
            }
            for &(d, _) in &self.out[last] {
                if path.contains(&d) || todo.len() > limit.saturating_mul(4) {
                    return None;
                }
                let mut p = path.clone();
                p.push(d);
                todo.push_back(p);
            }
        }
        done.sort();
        Some(done)
    }

    /// The first node `node`'s edges lead to whose sign is `s` (`findOutNeighByName`).
    fn out_neighbor(&self, node: usize, s: Sign) -> Option<usize> {
        self.out[node].iter().map(|&(d, _)| d).find(|&d| self.signs[d] == s)
    }
}

fn graph_shape(g: &Graph) -> Shape {
    let ops: Vec<(Sign, Vec<i64>, Vec<i64>)> = g
        .ops
        .iter()
        .map(|op| {
            let ids = |v: Vec<&Rc<Tensor>>| v.iter().map(|t| t.id).collect();
            (sign(op), ids(op.inputs()), ids(op.outputs()))
        })
        .collect();
    Shape::new(&ops)
}

fn pattern_shape(p: &[Node]) -> Shape {
    let mut names: Vec<&str> = Vec::new();
    let mut id = |n: &'static str| -> i64 {
        if let Some(i) = names.iter().position(|&x| x == n) {
            return i as i64;
        }
        names.push(n);
        names.len() as i64 - 1
    };
    let ops: Vec<(Sign, Vec<i64>, Vec<i64>)> =
        p.iter().map(|&(s, ins, out, _)| (s, ins.iter().map(|&n| id(n)).collect(), vec![id(out)])).collect();
    Shape::new(&ops)
}

/// MIOpen's `isIsomorphic(graph, pattern)`.
pub fn isomorphic(g: &Graph, p: &[Node]) -> bool {
    let (a, b) = (graph_shape(g), pattern_shape(p));
    if a.nodes() != b.nodes() || a.edges() != b.edges() {
        return false;
    }
    let sorted = |s: &Shape| {
        let mut v = s.signs[..s.nodes()].to_vec();
        v.sort();
        v
    };
    if sorted(&a) != sorted(&b) {
        return false;
    }
    let degrees = |s: &Shape| {
        let mut v: Vec<(usize, usize)> = (0..s.nodes()).map(|i| (s.ins[i], s.out[i].len())).collect();
        v.sort();
        v
    };
    if degrees(&a) != degrees(&b) {
        return false;
    }
    let Some(want) = b.paths(usize::MAX) else { return false };
    a.paths(want.len()) == Some(want)
}

/// Binds the pattern's tensor names to the graph's tensors, one to one, each pattern line to an operation of the
/// same sign reading and writing the bound tensors (in either order for a line that allows it); the names' tensor
/// ids and each line's operation.
pub fn bind(g: &Graph, pattern: &[Node]) -> Option<(HashMap<&'static str, i64>, Vec<usize>)> {
    let mut ops = Vec::with_capacity(g.ops.len());
    for op in &g.ops {
        let out = op.outputs();
        if out.len() != 1 {
            return None;
        }
        ops.push((sign(op), op.inputs().iter().map(|t| t.id).collect::<Vec<_>>(), out[0].id));
    }
    if ops.len() != pattern.len() {
        return None;
    }
    let mut used = vec![None; pattern.len()];
    let mut budget = 1 << 20;
    let b = place(pattern, 0, &ops, &mut used, &Binding::default(), &mut budget)?;
    Some((b.by_name, used.into_iter().map(|u| u.unwrap_or_default()).collect()))
}

/// Name and tensor bindings, one to one.
#[derive(Clone, Default)]
struct Binding {
    by_name: HashMap<&'static str, i64>,
    by_id: HashMap<i64, &'static str>,
}

impl Binding {
    fn bind(&mut self, name: &'static str, id: i64) -> bool {
        match (self.by_name.get(name), self.by_id.get(&id)) {
            (Some(&i), Some(&n)) => i == id && n == name,
            (None, None) => {
                self.by_name.insert(name, id);
                self.by_id.insert(id, name);
                true
            }
            _ => false,
        }
    }
}

/// Assigns the pattern's lines from `at` on to the unused operations of `ops`, depth first.
fn place(
    pattern: &[Node],
    at: usize,
    ops: &[(Sign, Vec<i64>, i64)],
    used: &mut [Option<usize>],
    b: &Binding,
    budget: &mut u32,
) -> Option<Binding> {
    let Some(&(sg, names, out, free)) = pattern.get(at) else { return Some(b.clone()) };
    for (i, (s, inputs, output)) in ops.iter().enumerate() {
        if *s != sg || inputs.len() != names.len() || used.contains(&Some(i)) {
            continue;
        }
        let mut orders = vec![inputs.clone()];
        if free && inputs.len() == 2 {
            orders.push(vec![inputs[1], inputs[0]]);
        }
        for order in orders {
            *budget = budget.checked_sub(1)?;
            let mut next = b.clone();
            if !(names.iter().zip(&order).all(|(n, &id)| next.bind(n, id)) && next.bind(out, *output)) {
                continue;
            }
            used[at] = Some(i);
            if let Some(done) = place(pattern, at + 1, ops, used, &next, budget) {
                return Some(done);
            }
            used[at] = None;
        }
    }
    None
}

const ADD: Sign = Sign::Pw(MIOPEN_POINTWISE_ADD);

/// `ConvBiasResAddActive_Fwd_Pattern::getPatternGraph` (`find_engine.cpp:76-87`).
const CONV_BIAS_RES_ADD_ACTIV: &[Node] = &[
    (Sign::Conv(Dir::Fwd), &["X", "W"], "T_C_0", false),
    (ADD, &["T_C_0", "Z"], "T_A_0", false),
    (ADD, &["T_A_0", "BIAS"], "T_A_1", false),
    (Sign::Pw(MIOPEN_POINTWISE_RELU_FWD), &["T_A_1"], "Y", false),
];

/// An engine of a graph: MIOpen's executor and the JSON MIOpen serializes it as (`getJson`), or the error
/// serializing it gives.
pub struct GraphEngine {
    pub json: R<Value>,
    pub exec: Rc<Executor>,
}

impl GraphEngine {
    /// The engine of the executor JSON `json`, made as MIOpen's `from_json` reads it.
    pub fn of(json: Value) -> R<Self> {
        Self::read(&json.clone(), Ok(json))
    }

    /// The engine of the executor JSON `executor` as read, serialized as `json`.
    pub fn read(executor: &Value, json: R<Value>) -> R<Self> {
        let engine = Value::map(vec![
            ("executor", executor.clone()),
            ("global_index", Value::Int(0)),
            ("sm_count", Value::Int(0)),
        ]);
        Ok(Self { exec: Rc::new(miopen_ser::engine(&engine)?), json })
    }
}

/// The engines of `g` (`findEngines`).
pub fn engines(g: &Graph) -> R<Vec<GraphEngine>> {
    if let Some(backward) = mha::which(g) {
        return attention_engines(g, backward);
    }
    if isomorphic(g, CONV_BIAS_RES_ADD_ACTIV) {
        return conv_bias_res_add_activ(g);
    }
    Ok(Vec::new())
}

/// `MHA_Fwd_F8_Pattern::getEngines` and `MHA_Bwd_F8_Pattern::getEngines` (`find_engine.cpp:418-470, 973-1035`): the
/// MHA problem's find 2.0 solutions (at most 10), MIOpen's statuses failing on the way `miopenStatusInternalError`.
fn attention_engines(g: &Graph, backward: bool) -> R<Vec<GraphEngine>> {
    let (desc, args) = mha::attention(g, backward)?;
    let dir = if backward { miopenProblemDirectionBackward } else { miopenProblemDirectionForward };
    let mut p = Problem::new(Operator::Mha(desc), dir);
    for (id, &arg) in &args {
        let t = &g.tensors[id];
        let d = tensor_desc(t).map_err(|_| miopenStatusInternalError)?;
        p.tensors.insert(arg, d);
    }
    handle(g.handle)?;
    let found = ops_find::find(&p, 10).map_err(|_| miopenStatusInternalError)?;
    found
        .iter()
        .map(|s| {
            check_single(&s.problem)?;
            GraphEngine::of(serial::find20_json(s, &args)?)
        })
        .collect()
}

fn check_single(c: &Container) -> R {
    match c {
        Container::Single(_) => Ok(()),
        Container::Fused(_) => Err(miopenStatusInternalError),
    }
}

pub fn tensor_desc(t: &Tensor) -> R<TensorDesc> {
    TensorDesc::make(
        t.dtype,
        None,
        t.dims.iter().map(|&d| d as usize).collect(),
        Some(t.strides.iter().map(|&s| s as usize).collect()),
    )
}

/// A pointwise addition's tensor that is not virtual and its alpha, and the virtual one's alpha
/// (`OperationPointwiseWithOneVirtualInput`, `find_engine.cpp:51-73`): x is the virtual one when it is virtual.
fn split_add(op: &Op) -> Option<(Rc<Tensor>, f32, f32)> {
    let Op::Pointwise { x: Some(x), b: Some(b), alpha1, alpha2, .. } = op else { return None };
    let f = |a: &Fp| a.value() as f32;
    Some(if x.virt { (b.clone(), f(alpha2), f(alpha1)) } else { (x.clone(), f(alpha1), f(alpha2)) })
}

/// `isBiasNode`: the addition's concrete tensor has at most one dimension longer than 1.
fn is_bias(op: &Op) -> bool {
    split_add(op).is_some_and(|(t, _, _)| t.dims.iter().filter(|&&d| d > 1).count() <= 1)
}

/// `ConvBiasResAddActive_Fwd_Pattern::matches` and `getEngines` (`find_engine.cpp:115-187`): MIOpen's walk from the
/// convolution to the activation; no engine unless one addition adds a bias.
fn conv_bias_res_add_activ(g: &Graph) -> R<Vec<GraphEngine>> {
    let s = graph_shape(g);
    let src = s.nodes();
    let walk = || -> Option<[usize; 4]> {
        let conv = s.out_neighbor(src, Sign::Conv(Dir::Fwd))?;
        let add1 = s.out_neighbor(conv, ADD)?;
        let add2 = s.out_neighbor(add1, ADD)?;
        let activ = s.out_neighbor(add2, Sign::Pw(MIOPEN_POINTWISE_RELU_FWD))?;
        Some([conv, add1, add2, activ])
    };
    let Some([conv, add1, add2, activ]) = walk() else { return Err(miopenStatusInternalError) };
    let (add1, add2) = (&*g.ops[add1], &*g.ops[add2]);
    if !(is_bias(add1) || is_bias(add2)) {
        return Ok(Vec::new());
    }
    let Op::Conv { conv: c, x, w, alpha, .. } = &*g.ops[conv] else { return Err(miopenStatusInternalError) };
    let (in_c, wei_c) = (x.dims.get(1).copied().unwrap_or(0), w.dims.get(1).copied().unwrap_or(0));
    if wei_c == 0 || in_c % wei_c != 0 {
        return Err(BAD_PARM);
    }
    let (add, bias) = if is_bias(add1) { (add2, add1) } else { (add1, add2) };
    let (z, alpha2, virtual_alpha) = split_add(add).ok_or(miopenStatusInternalError)?;
    let (bias, _, _) = split_add(bias).ok_or(miopenStatusInternalError)?;
    let Op::Pointwise { y: Some(y), alpha1: act, .. } = &*g.ops[activ] else { return Err(miopenStatusInternalError) };
    let alpha1 = (alpha * f64::from(virtual_alpha)) as f32;
    let json = serial::conv_executor_json(&serial::ConvExecutor {
        x: x.clone(),
        w: w.clone(),
        conv: c.clone(),
        groups: (in_c / wei_c) as i32,
        z,
        bias,
        y: y.clone(),
        alpha1,
        alpha2,
        activation_alpha: act.value() as f32,
    })?;
    Ok(vec![GraphEngine::of(json)?])
}
