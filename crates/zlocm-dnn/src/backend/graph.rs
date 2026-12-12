//! What finalized backend descriptors hold: tensors, operations, and operation graphs with their engines; and the
//! execution plans of an engine. A graph's engines are those cuDNN's heuristics offer for its cuDNN counterpart,
//! then zlocm's own (`interp`), which runs the operations one by one, when it can run each of them. A graph of one of
//! MIOpen's attention patterns has zlocm's engine only, which runs its MHA problem (`mha`).

use super::cudnn::{self as cb, CudnnGraph, CudnnPlan};
use super::interp::{self, Layout};
use super::mha::{self, Attention};
use crate::conv::algo::Dir;
use crate::entry::{BAD_PARM, R};
use crate::handle::handle;
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::rc::Rc;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenHandle_t;
use zlocm_dnn_sys::miopenPointwiseMode_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;

/// A float or double attribute value, kept in the type it was set with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fp {
    F32(f32),
    F64(f64),
}

impl Fp {
    pub fn value(self) -> f64 {
        match self {
            Self::F32(v) => f64::from(v),
            Self::F64(v) => v,
        }
    }
}

/// A finalized tensor descriptor.
#[derive(Clone, Debug, PartialEq)]
pub struct Tensor {
    pub id: i64,
    pub dtype: u32,
    pub dims: Vec<i64>,
    pub strides: Vec<i64>,
    pub virt: bool,
}

impl Tensor {
    pub fn elements(&self) -> usize {
        self.dims.iter().product::<i64>() as usize
    }

    /// Elements from the first to one past the last.
    pub fn space(&self) -> usize {
        self.dims.iter().zip(&self.strides).map(|(d, s)| (d - 1) * s).sum::<i64>() as usize + 1
    }
}

/// A finalized convolution descriptor.
#[derive(Clone, Debug)]
pub struct Conv {
    pub comp: u32,
    pub mode: u32,
    pub spatial: i64,
    pub dilations: Vec<i64>,
    pub strides: Vec<i64>,
    pub pre: Vec<i64>,
    pub post: Vec<i64>,
}

/// A finalized pointwise descriptor.
#[derive(Clone, Debug)]
pub struct Pointwise {
    pub mode: u32,
    pub prec: u32,
    pub nan: u32,
    pub relu_lower: Fp,
    pub relu_upper: Fp,
    pub relu_slope: Fp,
    pub elu_alpha: Fp,
    pub softplus_beta: Fp,
    pub swish_beta: Fp,
    pub axis: i64,
}

/// A finalized random number descriptor.
#[derive(Clone, Debug)]
pub struct Rng {
    pub dist: u32,
    pub mean: f64,
    pub stdev: f64,
    pub min: f64,
    pub max: f64,
    pub prob: f64,
}

/// The seed of a random number operation: a value, or a one-element tensor.
#[derive(Clone, Debug)]
pub enum Seed {
    Value(i64),
    Tensor(Rc<Tensor>),
}

/// The modes of each pointwise arity (MIOpen's `OperationPointwiseBuilder::build`).
pub fn pointwise_arity(mode: u32) -> Option<Arity> {
    Some(match mode {
        MIOPEN_POINTWISE_ADD
        | MIOPEN_POINTWISE_ADD_SQUARE
        | MIOPEN_POINTWISE_DIV
        | MIOPEN_POINTWISE_MAX
        | MIOPEN_POINTWISE_MIN
        | MIOPEN_POINTWISE_MOD
        | MIOPEN_POINTWISE_MUL
        | MIOPEN_POINTWISE_POW
        | MIOPEN_POINTWISE_SUB
        | MIOPEN_POINTWISE_CMP_EQ
        | MIOPEN_POINTWISE_CMP_NEQ
        | MIOPEN_POINTWISE_CMP_GT
        | MIOPEN_POINTWISE_CMP_GE
        | MIOPEN_POINTWISE_CMP_LT
        | MIOPEN_POINTWISE_CMP_LE
        | MIOPEN_POINTWISE_LOGICAL_AND
        | MIOPEN_POINTWISE_LOGICAL_OR => Arity::Binary,
        MIOPEN_POINTWISE_ABS
        | MIOPEN_POINTWISE_CEIL
        | MIOPEN_POINTWISE_COS
        | MIOPEN_POINTWISE_EXP
        | MIOPEN_POINTWISE_FLOOR
        | MIOPEN_POINTWISE_LOG
        | MIOPEN_POINTWISE_NEG
        | MIOPEN_POINTWISE_RSQRT
        | MIOPEN_POINTWISE_SIN
        | MIOPEN_POINTWISE_SQRT
        | MIOPEN_POINTWISE_TAN
        | MIOPEN_POINTWISE_IDENTITY
        | MIOPEN_POINTWISE_RELU_FWD
        | MIOPEN_POINTWISE_TANH_FWD
        | MIOPEN_POINTWISE_SIGMOID_FWD
        | MIOPEN_POINTWISE_ELU_FWD
        | MIOPEN_POINTWISE_GELU_FWD
        | MIOPEN_POINTWISE_SOFTPLUS_FWD
        | MIOPEN_POINTWISE_SWISH_FWD
        | MIOPEN_POINTWISE_GELU_APPROX_TANH_FWD
        | MIOPEN_POINTWISE_LOGICAL_NOT
        | MIOPEN_POINTWISE_RECIPROCAL => Arity::Unary,
        MIOPEN_POINTWISE_BINARY_SELECT => Arity::Ternary,
        MIOPEN_POINTWISE_RELU_BWD
        | MIOPEN_POINTWISE_TANH_BWD
        | MIOPEN_POINTWISE_SIGMOID_BWD
        | MIOPEN_POINTWISE_ELU_BWD
        | MIOPEN_POINTWISE_GELU_BWD
        | MIOPEN_POINTWISE_SOFTPLUS_BWD
        | MIOPEN_POINTWISE_SWISH_BWD
        | MIOPEN_POINTWISE_GELU_APPROX_TANH_BWD => Arity::Backward,
        _ => return None,
    })
}

/// The tensors a pointwise mode takes: x, b -> y; x -> y; x, b, t -> y; y, dy -> dx.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arity {
    Binary,
    Unary,
    Ternary,
    Backward,
}

/// A finalized operation.
#[derive(Clone, Debug)]
pub enum Op {
    /// A convolution in cuDNN's roles: `x` is X (DX backward data), `w` W (DW backward filter), `y` Y (DY).
    Conv {
        dir: Dir,
        conv: Rc<Conv>,
        x: Rc<Tensor>,
        w: Rc<Tensor>,
        y: Rc<Tensor>,
        alpha: f64,
        beta: f64,
    },
    Pointwise {
        pw: Rc<Pointwise>,
        x: Option<Rc<Tensor>>,
        b: Option<Rc<Tensor>>,
        t: Option<Rc<Tensor>>,
        y: Option<Rc<Tensor>>,
        dx: Option<Rc<Tensor>>,
        dy: Option<Rc<Tensor>>,
        alpha1: Fp,
        alpha2: Fp,
        alpha2_set: bool,
    },
    /// `c = a b` over the last two dimensions; `transposed_b` when B is given as [.., N, K].
    Matmul {
        comp: u32,
        a: Rc<Tensor>,
        b: Rc<Tensor>,
        c: Rc<Tensor>,
        transposed_b: bool,
        batch: i64,
        overrides: [Option<Rc<Tensor>>; 3],
    },
    Reduction {
        op: u32,
        comp: u32,
        x: Rc<Tensor>,
        y: Rc<Tensor>,
    },
    Rng {
        rng: Rc<Rng>,
        y: Rc<Tensor>,
        seed: Seed,
        offset: Rc<Tensor>,
    },
    /// `transpose` when y is x with its last two dimensions swapped (MIOpen's `OpKind::TRANSPOSE`).
    Reshape {
        x: Rc<Tensor>,
        y: Rc<Tensor>,
        transpose: bool,
    },
}

impl Op {
    /// The tensors the operation reads (MIOpen's `getInTensors`).
    pub fn inputs(&self) -> Vec<&Rc<Tensor>> {
        match self {
            Self::Conv { dir: Dir::Fwd, x, w, .. } => vec![x, w],
            Self::Conv { dir: Dir::BwdData, w, y, .. } => vec![w, y],
            Self::Conv { dir: Dir::BwdFilter, x, y, .. } => vec![x, y],
            Self::Pointwise { x, b, t, y, dy, pw, .. } => match pointwise_arity(pw.mode) {
                Some(Arity::Backward) => [y, dy].into_iter().flatten().collect(),
                _ => [x, b, t].into_iter().flatten().collect(),
            },
            Self::Matmul { a, b, .. } => vec![a, b],
            Self::Reduction { x, .. } | Self::Reshape { x, .. } => vec![x],
            Self::Rng { seed, offset, .. } => match seed {
                Seed::Tensor(s) => vec![s, offset],
                Seed::Value(_) => vec![offset],
            },
        }
    }

    /// The tensors the operation writes (MIOpen's `getOutTensors`).
    pub fn outputs(&self) -> Vec<&Rc<Tensor>> {
        match self {
            Self::Conv { dir: Dir::Fwd, y, .. } => vec![y],
            Self::Conv { dir: Dir::BwdData, x, .. } => vec![x],
            Self::Conv { dir: Dir::BwdFilter, w, .. } => vec![w],
            Self::Pointwise { y, dx, pw, .. } => match pointwise_arity(pw.mode) {
                Some(Arity::Backward) => dx.iter().collect(),
                _ => y.iter().collect(),
            },
            Self::Matmul { c, .. } => vec![c],
            Self::Reduction { y, .. } | Self::Rng { y, .. } | Self::Reshape { y, .. } => vec![y],
        }
    }
}

/// An engine of a graph: one of cuDNN's, by its global index, or zlocm's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    Cudnn(i64),
    Zlocm,
}

/// A finalized operation graph: its operations in an order that runs producers first, its tensors by id, and its
/// engines.
pub struct Graph {
    pub handle: miopenHandle_t,
    pub ops: Vec<Rc<Op>>,
    pub tensors: BTreeMap<i64, Rc<Tensor>>,
    pub engines: Vec<Engine>,
    cudnn: Option<CudnnGraph>,
    /// The attention problem the graph is, when it is one of MIOpen's attention patterns (`mha`).
    attention: Option<Attention>,
}

impl Graph {
    /// The graph of `ops` on the handle `h` (MIOpen's `OpGraphBuilder::build`): no output written twice, no cycle;
    /// its engines found.
    pub fn new(h: miopenHandle_t, ops: Vec<Rc<Op>>) -> R<Self> {
        if ops.is_empty() {
            return Err(BAD_PARM);
        }
        let mut producer = BTreeMap::new();
        let mut tensors = BTreeMap::new();
        for (i, op) in ops.iter().enumerate() {
            for t in op.outputs() {
                if producer.insert(t.id, i).is_some() {
                    // MIOpen: "Output tensor with two source op nodes".
                    return Err(miopenStatusInternalError);
                }
            }
            for t in op.inputs().into_iter().chain(op.outputs()) {
                tensors.entry(t.id).or_insert_with(|| t.clone());
            }
        }
        // Kahn's order, ties in the program's order.
        let deps: Vec<Vec<usize>> =
            ops.iter().map(|op| op.inputs().iter().filter_map(|t| producer.get(&t.id).copied()).collect()).collect();
        let mut done = vec![false; ops.len()];
        let mut order = Vec::with_capacity(ops.len());
        while order.len() < ops.len() {
            let next = (0..ops.len()).find(|&i| !done[i] && deps[i].iter().all(|&d| done[d] && d != i));
            let Some(i) = next else { return Err(BAD_PARM) };
            done[i] = true;
            order.push(ops[i].clone());
        }
        let mut g = Self { handle: h, ops: order, tensors, engines: Vec::new(), cudnn: None, attention: None };
        g.find_engines();
        Ok(g)
    }

    fn find_engines(&mut self) {
        // MIOpen's attention patterns have the engines of their MHA problem only: zlocm's, which runs it.
        self.attention = mha::recognize(self);
        if self.attention.is_some() {
            self.engines.push(Engine::Zlocm);
            return;
        }
        let built = handle(self.handle).and_then(|h| h.cudnn()).and_then(|ch| cb::build(ch, self));
        match built {
            Ok(c) => {
                let full = self
                    .tensors
                    .values()
                    .all(|t| matches!(t.dtype, miopenFloat | miopenDouble | miopenInt32 | miopenInt64));
                self.engines.extend(cb::engines(&c, full).into_iter().map(Engine::Cudnn));
                self.cudnn = Some(c);
            }
            Err(e) => {
                if zlocm_entry::tracing() {
                    eprintln!("zlocm: MIOpen: backend graph: no cuDNN graph (status {e})");
                }
            }
        }
        if interp::supports(self) {
            self.engines.push(Engine::Zlocm);
        }
    }

    /// The non-virtual tensors, which a variant pack gives memory for.
    pub fn io(&self) -> impl Iterator<Item = &Rc<Tensor>> {
        self.tensors.values().filter(|t| !t.virt)
    }
}

/// A finalized execution plan: an engine of a graph, ready to run.
pub struct Plan {
    pub graph: Rc<Graph>,
    pub engine: Engine,
    pub workspace: usize,
    kind: PlanKind,
}

enum PlanKind {
    Cudnn(CudnnPlan),
    Zlocm(Layout),
    Attention,
}

impl Plan {
    /// The plan of engine `index` of `graph` on the handle `h`.
    pub fn new(h: miopenHandle_t, graph: Rc<Graph>, index: usize) -> R<Self> {
        let engine = *graph.engines.get(index).ok_or(BAD_PARM)?;
        Self::with_engine(h, graph, engine)
    }

    /// The plan of `engine` for `graph` on the handle `h`: one of cuDNN's engines for the graph's cuDNN counterpart
    /// (also one its heuristics do not list, which cuDNN may refuse), or zlocm's when it is among the graph's.
    pub fn with_engine(h: miopenHandle_t, graph: Rc<Graph>, engine: Engine) -> R<Self> {
        let hd = handle(h)?;
        let kind = match engine {
            Engine::Cudnn(i) => {
                let c = graph.cudnn.as_ref().ok_or(miopenStatusUnsupportedOp)?;
                PlanKind::Cudnn(cb::plan(hd.cudnn()?, c, i)?)
            }
            Engine::Zlocm if graph.attention.is_some() => PlanKind::Attention,
            Engine::Zlocm if graph.engines.contains(&Engine::Zlocm) => PlanKind::Zlocm(interp::layout(hd, &graph)?),
            Engine::Zlocm => return Err(BAD_PARM),
        };
        let workspace = match &kind {
            PlanKind::Cudnn(p) => p.workspace,
            PlanKind::Zlocm(l) => l.total,
            PlanKind::Attention => graph.attention.as_ref().map_or(0, |a| a.workspace),
        };
        Ok(Self { graph, engine, workspace, kind })
    }

    /// Runs the plan on the handle `h` with the tensors `ids` at `ptrs` and the workspace `ws` (allocated when null
    /// and the plan needs one).
    pub fn execute(&self, h: miopenHandle_t, ids: &[i64], ptrs: &[*mut c_void], ws: *mut c_void) -> R {
        let hd = handle(h)?;
        let mut mem = BTreeMap::new();
        for (&id, &p) in ids.iter().zip(ptrs) {
            mem.insert(id, p);
        }
        // Every tensor the program provides memory for must be given.
        let io: Vec<(i64, *mut c_void)> =
            self.graph.io().map(|t| mem.get(&t.id).map(|&p| (t.id, p)).ok_or(BAD_PARM)).collect::<R<_>>()?;
        let scratch;
        let ws = if ws.is_null() && self.workspace > 0 {
            scratch = hd.scratch(self.workspace)?;
            scratch.ptr as *mut c_void
        } else {
            ws
        };
        hd.timed(|hd| match &self.kind {
            PlanKind::Cudnn(p) => {
                if io.iter().any(|&(_, p)| p as i64 % cb::ALIGNMENT != 0) || ws as i64 % cb::ALIGNMENT != 0 {
                    if zlocm_entry::tracing() {
                        eprintln!("zlocm: MIOpen: backend execute: a pointer is not {}-byte aligned", cb::ALIGNMENT);
                    }
                    return Err(BAD_PARM);
                }
                let (ids, ptrs): (Vec<i64>, Vec<*mut c_void>) = io.iter().copied().unzip();
                cb::execute(hd.cudnn()?, p, &ids, &ptrs, ws)
            }
            PlanKind::Zlocm(l) => {
                let io: BTreeMap<i64, u64> = io.iter().map(|&(id, p)| (id, p as u64)).collect();
                interp::run(hd, &self.graph, l, &io, ws as u64)
            }
            PlanKind::Attention => {
                let a = self.graph.attention.as_ref().ok_or(miopenStatusInternalError)?;
                let io: BTreeMap<i64, u64> = io.iter().map(|&(id, p)| (id, p as u64)).collect();
                a.run(hd, &io, ws, self.workspace)
            }
        })
    }
}
