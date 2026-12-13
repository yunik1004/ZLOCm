//! What finalized backend descriptors hold: tensors, operations, and operation graphs with their engines (MIOpen's
//! executors, `pattern`); and the execution plans of an engine.

use super::pattern::{self, GraphEngine};
use crate::conv::algo::Dir;
use crate::entry::{BAD_PARM, R};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::c_void;
use std::rc::Rc;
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
    Value,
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
    },
    /// `c = a b`.
    Matmul {
        a: Rc<Tensor>,
        b: Rc<Tensor>,
        c: Rc<Tensor>,
    },
    Reduction {
        op: u32,
        x: Rc<Tensor>,
        y: Rc<Tensor>,
    },
    Rng {
        y: Rc<Tensor>,
        seed: Seed,
        offset: Rc<Tensor>,
    },
    Reshape {
        x: Rc<Tensor>,
        y: Rc<Tensor>,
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
                Seed::Value => vec![offset],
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

/// A finalized operation graph: its operations as given, its tensors by id, and its engines (`pattern`).
pub struct Graph {
    pub handle: miopenHandle_t,
    pub ops: Vec<Rc<Op>>,
    pub tensors: BTreeMap<i64, Rc<Tensor>>,
    pub engines: Vec<Rc<GraphEngine>>,
}

impl Graph {
    /// The graph of `ops` on the handle `h` (MIOpen's `OpGraphBuilder::build`, `opgraph.cpp:35-102`): no output
    /// written twice; its engines found (`OpGraph::initEngines`), the statuses of finding them failing.
    pub fn new(h: miopenHandle_t, ops: Vec<Rc<Op>>) -> R<Self> {
        if ops.is_empty() {
            return Err(BAD_PARM);
        }
        let mut written = BTreeSet::new();
        let mut tensors = BTreeMap::new();
        for op in &ops {
            for t in op.outputs() {
                if !written.insert(t.id) {
                    // MIOpen: "Output tensor with two source op nodes".
                    return Err(miopenStatusInternalError);
                }
            }
            for t in op.inputs().into_iter().chain(op.outputs()) {
                tensors.entry(t.id).or_insert_with(|| t.clone());
            }
        }
        let mut g = Self { handle: h, ops, tensors, engines: Vec::new() };
        g.engines = pattern::engines(&g)?.into_iter().map(Rc::new).collect();
        Ok(g)
    }
}

/// A finalized execution plan: an engine's executor, the JSON MIOpen writes it as, and the engine's global index
/// and SM count.
pub struct Plan {
    pub engine: Rc<GraphEngine>,
    pub index: i64,
    pub sm: i32,
}

impl Plan {
    /// The workspace the plan needs (`getWorkspaceSize`): its find 2.0 solution's, none for the fused convolution.
    pub fn workspace(&self) -> usize {
        self.engine.exec.workspace()
    }

    /// Runs the plan on the handle `h` with the tensors `ids` at `ptrs` and the workspace `ws`.
    pub fn execute(&self, h: miopenHandle_t, ids: &[i64], ptrs: &[*mut c_void], ws: *mut c_void) -> R {
        self.engine.exec.execute(h, ids, ptrs, ws)
    }
}
