//! Backend descriptors as MIOpen 3.5.1 keeps them (`src/graphapi/*.cpp`): each type's attributes, which types and
//! element counts setting and getting them takes, what finalizing requires, and the statuses of each refusal.
//! Descriptors that name others keep their pointers, as MIOpen does; finalizing takes the values of the named
//! descriptors (`graph`).

use super::graph::{Arity, Conv, Fp, Graph, Op, Plan, Pointwise, Rng, Seed, Tensor, pointwise_arity};
use super::serial::{self, Restored};
use crate::conv::algo::Dir;
use crate::entry::{BAD_PARM, R, Status, check};
use crate::miopen_ser::Executor;
use crate::object::{self, Kind};
use std::cell::{Ref, RefCell};
use std::ffi::c_void;
use std::rc::Rc;
use zlocm_dnn_sys::miopenBackendAttributeName_t::*;
use zlocm_dnn_sys::miopenBackendAttributeType_t::*;
use zlocm_dnn_sys::miopenBackendDescriptorType_t::*;
use zlocm_dnn_sys::miopenRngDistribution_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_dnn_sys::{miopenBackendDescriptor_t, miopenHandle_t};

pub type D = miopenBackendDescriptor_t;

/// The status MIOpen returns when a descriptor of the wrong type is given (its failed `dynamic_cast`).
const WRONG: Status = miopenStatusUnknownError;

/// A backend descriptor: whether it lives in the program's memory (`miopenBackendInitialize`), and its state,
/// borrowed per call (a descriptor given as its own attribute is refused).
pub struct Desc {
    pub placed: bool,
    pub state: RefCell<State>,
}

impl Kind for Desc {
    const TAG: u64 = 0x7a6c_6f63_6d62_6b64;
}

pub struct State {
    pub finalized: bool,
    pub body: Body,
}

pub enum Body {
    Tensor(TensorB),
    Conv(ConvB),
    ConvOp(ConvOpB),
    Pointwise(PointwiseB),
    PointwiseOp(PointwiseOpB),
    Matmul(MatmulB),
    MatmulOp(MatmulOpB),
    Reduction(ReductionB),
    ReductionOp(ReductionOpB),
    Rng(RngB),
    RngOp(RngOpB),
    Reshape(ReshapeB),
    Graph(GraphB),
    Engine(EngineB),
    EngineCfg(EngineCfgB),
    Heur(HeurB),
    Plan(PlanB),
    Pack(PackB),
}

impl Desc {
    /// A new descriptor of type `ty`; `miopenStatusUnsupportedOp` for the types MIOpen does not make.
    pub fn new(ty: u32, placed: bool) -> R<Self> {
        let n = std::ptr::null_mut();
        let body = match ty {
            MIOPEN_BACKEND_TENSOR_DESCRIPTOR => Body::Tensor(TensorB::default()),
            MIOPEN_BACKEND_CONVOLUTION_DESCRIPTOR => Body::Conv(ConvB::default()),
            MIOPEN_BACKEND_OPERATION_CONVOLUTION_FORWARD_DESCRIPTOR => Body::ConvOp(ConvOpB::new(Dir::Fwd)),
            MIOPEN_BACKEND_OPERATION_CONVOLUTION_BACKWARD_DATA_DESCRIPTOR => Body::ConvOp(ConvOpB::new(Dir::BwdData)),
            MIOPEN_BACKEND_OPERATION_CONVOLUTION_BACKWARD_FILTER_DESCRIPTOR => {
                Body::ConvOp(ConvOpB::new(Dir::BwdFilter))
            }
            MIOPEN_BACKEND_POINTWISE_DESCRIPTOR => Body::Pointwise(PointwiseB::default()),
            MIOPEN_BACKEND_OPERATION_POINTWISE_DESCRIPTOR => Body::PointwiseOp(PointwiseOpB {
                pw: n,
                tensors: [n; 6],
                alpha1: Fp::F32(1.0),
                alpha2: Fp::F32(1.0),
                alpha2_set: false,
                done: None,
            }),
            MIOPEN_BACKEND_MATMUL_DESCRIPTOR => Body::Matmul(MatmulB::default()),
            MIOPEN_BACKEND_OPERATION_MATMUL_DESCRIPTOR => {
                Body::MatmulOp(MatmulOpB { a: n, b: n, c: n, mm: n, overrides: [n; 3], batch: 1, done: None })
            }
            MIOPEN_BACKEND_REDUCTION_DESCRIPTOR => Body::Reduction(ReductionB::default()),
            MIOPEN_BACKEND_OPERATION_REDUCTION_DESCRIPTOR => {
                Body::ReductionOp(ReductionOpB { red: n, x: n, y: n, done: None })
            }
            MIOPEN_BACKEND_RNG_DESCRIPTOR => Body::Rng(RngB::default()),
            MIOPEN_BACKEND_OPERATION_RNG_DESCRIPTOR => {
                Body::RngOp(RngOpB { rng: n, y: n, seed: SeedB::Value(0), offset: n, done: None })
            }
            MIOPEN_BACKEND_OPERATION_RESHAPE_DESCRIPTOR => Body::Reshape(ReshapeB { x: n, y: n, done: None }),
            MIOPEN_BACKEND_OPERATIONGRAPH_DESCRIPTOR => {
                Body::Graph(GraphB { handle: n.cast(), ops: Vec::new(), done: None })
            }
            MIOPEN_BACKEND_ENGINE_DESCRIPTOR => Body::Engine(EngineB { graph: n, index: None, sm: 0, done: None }),
            MIOPEN_BACKEND_ENGINECFG_DESCRIPTOR => {
                Body::EngineCfg(EngineCfgB { engine: n, owns_engine: false, done: None })
            }
            MIOPEN_BACKEND_ENGINEHEUR_DESCRIPTOR => {
                Body::Heur(HeurB { mode: None, graph: n, sm: 0, results: Vec::new() })
            }
            MIOPEN_BACKEND_EXECUTION_PLAN_DESCRIPTOR => Body::Plan(PlanB {
                handle: n.cast(),
                cfg: n,
                intermediates: Vec::new(),
                restored: None,
                done: None,
                miopen: None,
            }),
            MIOPEN_BACKEND_VARIANT_PACK_DESCRIPTOR => Body::Pack(PackB::default()),
            _ => return Err(miopenStatusUnsupportedOp),
        };
        Ok(Self { placed, state: RefCell::new(State { finalized: false, body }) })
    }
}

/// The descriptor `p` points at, its state borrowed: `miopenStatusBadParm` for null, not a descriptor, or one
/// being changed by this call.
pub fn state<'a>(p: D) -> R<Ref<'a, State>> {
    object::get::<Desc, _>(p)?.state.try_borrow().map_err(|_| BAD_PARM)
}

/// The finalized descriptor `p` points at (`miopenStatusBadParm` when not finalized).
fn finalized<'a>(p: D) -> R<Ref<'a, State>> {
    let s = state(p)?;
    if !s.finalized {
        return Err(BAD_PARM);
    }
    Ok(s)
}

/// The tensor of the finalized tensor descriptor `p`.
fn tensor(p: D) -> R<Rc<Tensor>> {
    match &finalized(p)?.body {
        Body::Tensor(t) => t.done.clone().ok_or(BAD_PARM),
        _ => Err(WRONG),
    }
}

/// The tensor of `p` when set (not null).
fn tensor_opt(p: D) -> R<Option<Rc<Tensor>>> {
    if p.is_null() { Ok(None) } else { tensor(p).map(Some) }
}

/// The arguments of `miopenBackendSetAttribute`: the elements' type, their count and where they are (not null).
pub struct Set {
    pub ty: u32,
    pub n: i64,
    pub p: *mut c_void,
}

impl Set {
    fn is(&self, ty: u32, count_ok: bool) -> R {
        check(self.ty == ty && count_ok, "backend attribute of the wrong type or element count")
    }

    /// Element `i`, `i` below the count.
    fn read<T: Copy>(&self, i: usize) -> T {
        // SAFETY: the API's contract: the array holds `n` elements of the attribute type, which the callers
        // checked `T` is, and `i < n`.
        unsafe { self.p.cast::<T>().add(i).read_unaligned() }
    }

    /// The one element of type `ty`.
    fn one<T: Copy>(&self, ty: u32) -> R<T> {
        self.is(ty, self.n == 1)?;
        Ok(self.read(0))
    }

    /// The elements of type `ty`, at least `min` of them.
    fn list<T: Copy>(&self, ty: u32, min: i64) -> R<Vec<T>> {
        self.is(ty, self.n >= min)?;
        Ok((0..self.n as usize).map(|i| self.read(i)).collect())
    }

    /// The one boolean.
    fn boolean(&self) -> R<bool> {
        Ok(self.one::<u8>(MIOPEN_TYPE_BOOLEAN)? != 0)
    }

    /// The one float or double, kept as given.
    fn fp(&self) -> R<Fp> {
        match (self.ty, self.n) {
            (MIOPEN_TYPE_FLOAT, 1) => Ok(Fp::F32(self.read(0))),
            (MIOPEN_TYPE_DOUBLE, 1) => Ok(Fp::F64(self.read(0))),
            _ => Err(BAD_PARM),
        }
    }

    /// The first of one or more floats or doubles (a convolution's alpha and beta).
    fn scale(&self) -> R<f64> {
        match self.ty {
            MIOPEN_TYPE_DOUBLE if self.n > 0 => Ok(self.read(0)),
            MIOPEN_TYPE_FLOAT if self.n > 0 => Ok(f64::from(self.read::<f32>(0))),
            _ => Err(BAD_PARM),
        }
    }

    /// The one descriptor, not null.
    fn desc(&self) -> R<D> {
        let d: D = self.one(MIOPEN_TYPE_BACKEND_DESCRIPTOR)?;
        check(!d.is_null(), "null backend descriptor")?;
        Ok(d)
    }

    /// The one finalized tensor descriptor and its tensor.
    fn tensor(&self) -> R<(D, Rc<Tensor>)> {
        let d = self.desc()?;
        Ok((d, tensor(d)?))
    }
}

/// The arguments of `miopenBackendGetAttribute`: the elements' type, how many fit, where their count goes and
/// where they go (neither null).
pub struct Get {
    pub ty: u32,
    pub req: i64,
    pub count: *mut i64,
    pub p: *mut c_void,
}

impl Get {
    /// Writes the count `n` and the first `req` of `v`.
    fn put<T: Copy>(&self, v: &[T]) {
        let n = v.len().min(self.req.max(0) as usize);
        // SAFETY: the API's contract: `count` points at an int64 and `p` at room for `req` elements of the
        // attribute type, which the callers checked `T` is.
        unsafe {
            self.count.write_unaligned(v.len() as i64);
            for (i, x) in v[..n].iter().enumerate() {
                self.p.cast::<T>().add(i).write_unaligned(*x);
            }
        }
    }

    /// One element of type `ty`, asked for alone.
    fn one<T: Copy>(&self, ty: u32, v: T) -> R {
        check(self.ty == ty && self.req == 1, "backend attribute of the wrong type or element count")?;
        self.put(&[v]);
        Ok(())
    }

    /// One element of type `ty`, room for one or more.
    fn first<T: Copy>(&self, ty: u32, v: T) -> R {
        check(self.ty == ty && self.req > 0, "backend attribute of the wrong type or element count")?;
        self.put(&[v]);
        Ok(())
    }

    /// The elements `v` of type `ty`, room for at least `min`.
    fn list<T: Copy>(&self, ty: u32, v: &[T], min: i64) -> R {
        check(self.ty == ty && self.req >= min, "backend attribute of the wrong type or element count")?;
        self.put(v);
        Ok(())
    }

    /// A float or double asked for in the type it was set with (another type is MIOpen's failed `std::get`).
    fn fp(&self, v: Fp) -> R {
        match (self.ty, v) {
            (MIOPEN_TYPE_FLOAT, Fp::F32(x)) if self.req == 1 => self.one(MIOPEN_TYPE_FLOAT, x),
            (MIOPEN_TYPE_DOUBLE, Fp::F64(x)) if self.req == 1 => self.one(MIOPEN_TYPE_DOUBLE, x),
            (MIOPEN_TYPE_FLOAT | MIOPEN_TYPE_DOUBLE, _) if self.req == 1 => Err(miopenStatusUnknownError),
            _ => Err(BAD_PARM),
        }
    }

    fn desc(&self, d: D) -> R {
        self.one(MIOPEN_TYPE_BACKEND_DESCRIPTOR, d)
    }

    fn none(&self) {
        // SAFETY: as `put`.
        unsafe { self.count.write_unaligned(0) };
    }
}

#[derive(Default)]
pub struct TensorB {
    id: Option<i64>,
    dtype: Option<u32>,
    dims: Option<Vec<i64>>,
    strides: Option<Vec<i64>>,
    virt: bool,
    done: Option<Rc<Tensor>>,
}

#[derive(Default)]
pub struct ConvB {
    comp: Option<u32>,
    mode: Option<u32>,
    spatial: Option<i64>,
    dilations: Option<Vec<i64>>,
    strides: Option<Vec<i64>>,
    pre: Option<Vec<i64>>,
    post: Option<Vec<i64>>,
    done: Option<Rc<Conv>>,
}

/// A convolution operation; `x`, `w`, `y` in cuDNN's roles (X or DX, W or DW, Y or DY).
pub struct ConvOpB {
    dir: Dir,
    conv: D,
    x: D,
    w: D,
    y: D,
    alpha: Option<f64>,
    beta: Option<f64>,
    done: Option<Rc<Op>>,
}

impl ConvOpB {
    fn new(dir: Dir) -> Self {
        let n = std::ptr::null_mut();
        Self { dir, conv: n, x: n, w: n, y: n, alpha: None, beta: None, done: None }
    }

    /// The attribute names of the direction: alpha, beta, convolution, x, w, y.
    fn names(&self) -> [u32; 6] {
        match self.dir {
            Dir::Fwd => [
                MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_ALPHA,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_BETA,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_CONV_DESC,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_X,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_W,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_Y,
            ],
            Dir::BwdData => [
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_DATA_ALPHA,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_DATA_BETA,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_DATA_CONV_DESC,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_DATA_DX,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_DATA_W,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_DATA_DY,
            ],
            Dir::BwdFilter => [
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_FILTER_ALPHA,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_FILTER_BETA,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_FILTER_CONV_DESC,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_FILTER_X,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_FILTER_DW,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_FILTER_DY,
            ],
        }
    }
}

pub struct PointwiseB {
    mode: Option<u32>,
    prec: Option<u32>,
    nan: u32,
    relu_lower: Fp,
    relu_upper: Fp,
    relu_slope: Fp,
    elu_alpha: Fp,
    softplus_beta: Fp,
    swish_beta: Fp,
    axis: i64,
    done: Option<Rc<Pointwise>>,
}

impl Default for PointwiseB {
    /// MIOpen's defaults (`Pointwise`).
    fn default() -> Self {
        Self {
            mode: None,
            prec: None,
            nan: 0,
            relu_lower: Fp::F32(0.0),
            relu_upper: Fp::F32(f32::MAX),
            relu_slope: Fp::F32(0.0),
            elu_alpha: Fp::F32(1.0),
            softplus_beta: Fp::F32(1.0),
            swish_beta: Fp::F32(1.0),
            axis: -1,
            done: None,
        }
    }
}

/// The tensor attributes of a pointwise operation, in this order.
const PW_TENSORS: [u32; 6] = [
    MIOPEN_ATTR_OPERATION_POINTWISE_XDESC,
    MIOPEN_ATTR_OPERATION_POINTWISE_BDESC,
    MIOPEN_ATTR_OPERATION_POINTWISE_YDESC,
    MIOPEN_ATTR_OPERATION_POINTWISE_TDESC,
    MIOPEN_ATTR_OPERATION_POINTWISE_DXDESC,
    MIOPEN_ATTR_OPERATION_POINTWISE_DYDESC,
];

pub struct PointwiseOpB {
    pw: D,
    /// X, B, Y, T, DX, DY.
    tensors: [D; 6],
    alpha1: Fp,
    alpha2: Fp,
    alpha2_set: bool,
    done: Option<Rc<Op>>,
}

#[derive(Default)]
pub struct MatmulB {
    comp: Option<u32>,
}

/// The tensor overrides of a matrix multiplication, in this order.
const MM_OVERRIDES: [u32; 3] = [
    MIOPEN_ATTR_OPERATION_MATMUL_GEMM_M_OVERRIDE_DESC,
    MIOPEN_ATTR_OPERATION_MATMUL_GEMM_N_OVERRIDE_DESC,
    MIOPEN_ATTR_OPERATION_MATMUL_GEMM_K_OVERRIDE_DESC,
];

pub struct MatmulOpB {
    a: D,
    b: D,
    c: D,
    mm: D,
    overrides: [D; 3],
    batch: i64,
    done: Option<Rc<Op>>,
}

#[derive(Default)]
pub struct ReductionB {
    op: Option<u32>,
    comp: Option<u32>,
}

pub struct ReductionOpB {
    red: D,
    x: D,
    y: D,
    done: Option<Rc<Op>>,
}

pub struct RngB {
    rng: Rng,
    done: Option<Rc<Rng>>,
}

impl Default for RngB {
    /// MIOpen's defaults (`Rng`).
    fn default() -> Self {
        let rng =
            Rng { dist: MIOPEN_RNG_DISTRIBUTION_BERNOULLI, mean: -1.0, stdev: -1.0, min: -1.0, max: -1.0, prob: -1.0 };
        Self { rng, done: None }
    }
}

pub enum SeedB {
    Value(i64),
    Tensor(D),
}

pub struct RngOpB {
    rng: D,
    y: D,
    seed: SeedB,
    offset: D,
    done: Option<Rc<Op>>,
}

pub struct ReshapeB {
    x: D,
    y: D,
    done: Option<Rc<Op>>,
}

pub struct GraphB {
    handle: miopenHandle_t,
    ops: Vec<D>,
    pub done: Option<Rc<Graph>>,
}

/// A finalized engine: an engine of a graph.
#[derive(Clone)]
pub struct EngineRec {
    pub graph: Rc<Graph>,
    pub index: usize,
    sm: i32,
}

pub struct EngineB {
    graph: D,
    index: Option<i64>,
    sm: i32,
    done: Option<EngineRec>,
}

/// An engine configuration; the ones heuristics make own their engine descriptor.
pub struct EngineCfgB {
    engine: D,
    owns_engine: bool,
    done: Option<EngineRec>,
}

impl Drop for EngineCfgB {
    fn drop(&mut self) {
        if self.owns_engine {
            let _ = object::destroy::<Desc, _>(self.engine);
        }
    }
}

/// Engine heuristics; the results are configurations it owns, one per engine of the graph.
pub struct HeurB {
    mode: Option<u32>,
    graph: D,
    sm: i32,
    results: Vec<D>,
}

impl Drop for HeurB {
    fn drop(&mut self) {
        for &r in &self.results {
            let _ = object::destroy::<Desc, _>(r);
        }
    }
}

/// An execution plan: of a handle and an engine configuration, or of a serialized plan (`restored`; the one
/// given last of the two is the one finalizing uses).
pub struct PlanB {
    handle: miopenHandle_t,
    cfg: D,
    intermediates: Vec<i64>,
    restored: Option<Restored>,
    pub done: Option<Rc<Plan>>,
    /// A finalized plan MIOpen serialized: its executor and bytes.
    miopen: Option<(Rc<Executor>, Vec<u8>)>,
}

#[derive(Default)]
pub struct PackB {
    pub ids: Option<Vec<i64>>,
    pub ptrs: Option<Vec<*mut c_void>>,
    pub ws: Option<*mut c_void>,
}

fn no_repeats<T: PartialEq>(v: &[T]) -> bool {
    v.iter().enumerate().all(|(i, x)| !v[..i].contains(x))
}

/// The finalized graph descriptor `p` and its graph.
fn graph_of(p: D) -> R<Rc<Graph>> {
    match &finalized(p)?.body {
        Body::Graph(g) => g.done.clone().ok_or(BAD_PARM),
        _ => Err(WRONG),
    }
}

/// A new finalized descriptor this library owns, its pointer.
fn owned(body: Body) -> R<D> {
    let mut p = std::ptr::null_mut();
    object::create(Some(&mut p), Desc { placed: false, state: RefCell::new(State { finalized: true, body }) })?;
    Ok(p)
}

impl State {
    /// `miopenBackendSetAttribute`.
    pub fn set(&mut self, name: u32, a: &Set) -> R {
        if self.finalized {
            return Err(miopenStatusNotInitialized);
        }
        match &mut self.body {
            Body::Tensor(t) => match name {
                MIOPEN_ATTR_TENSOR_UNIQUE_ID => t.id = Some(a.one(MIOPEN_TYPE_INT64)?),
                MIOPEN_ATTR_TENSOR_DATA_TYPE => t.dtype = Some(a.one(MIOPEN_TYPE_DATA_TYPE)?),
                MIOPEN_ATTR_TENSOR_DIMENSIONS | MIOPEN_ATTR_TENSOR_STRIDES => {
                    let v: Vec<i64> = a.list(MIOPEN_TYPE_INT64, 1)?;
                    check(v.iter().all(|&x| x > 0), "tensor dimensions and strides must be positive")?;
                    if name == MIOPEN_ATTR_TENSOR_DIMENSIONS { t.dims = Some(v) } else { t.strides = Some(v) }
                }
                MIOPEN_ATTR_TENSOR_IS_VIRTUAL => t.virt = a.boolean()?,
                MIOPEN_ATTR_TENSOR_BYTE_ALIGNMENT
                | MIOPEN_ATTR_TENSOR_VECTOR_COUNT
                | MIOPEN_ATTR_TENSOR_VECTORIZED_DIMENSION
                | MIOPEN_ATTR_TENSOR_RAGGED_OFFSET_DESC => return Err(miopenStatusNotImplemented),
                _ => return Err(BAD_PARM),
            },
            Body::Conv(c) => match name {
                MIOPEN_ATTR_CONVOLUTION_COMP_TYPE => c.comp = Some(a.one(MIOPEN_TYPE_DATA_TYPE)?),
                MIOPEN_ATTR_CONVOLUTION_CONV_MODE => c.mode = Some(a.one(MIOPEN_TYPE_CONVOLUTION_MODE)?),
                MIOPEN_ATTR_CONVOLUTION_SPATIAL_DIMS => c.spatial = Some(a.one(MIOPEN_TYPE_INT64)?),
                MIOPEN_ATTR_CONVOLUTION_DILATIONS => c.dilations = Some(a.list(MIOPEN_TYPE_INT64, 1)?),
                MIOPEN_ATTR_CONVOLUTION_FILTER_STRIDES => c.strides = Some(a.list(MIOPEN_TYPE_INT64, 1)?),
                MIOPEN_ATTR_CONVOLUTION_PRE_PADDINGS => c.pre = Some(a.list(MIOPEN_TYPE_INT64, 1)?),
                MIOPEN_ATTR_CONVOLUTION_POST_PADDINGS => c.post = Some(a.list(MIOPEN_TYPE_INT64, 1)?),
                _ => return Err(BAD_PARM),
            },
            Body::ConvOp(c) => {
                let names = c.names();
                let slot = names.iter().position(|&n| n == name).ok_or(BAD_PARM)?;
                match slot {
                    0 => c.alpha = Some(a.scale()?),
                    1 => c.beta = Some(a.scale()?),
                    _ => {
                        let d = a.desc()?;
                        let want_conv = slot == 2;
                        match (&state(d)?.body, want_conv) {
                            (Body::Conv(_), true) | (Body::Tensor(_), false) => {}
                            _ => return Err(WRONG),
                        }
                        *[&mut c.conv, &mut c.x, &mut c.w, &mut c.y][slot - 2] = d;
                    }
                }
            }
            Body::Pointwise(p) => match name {
                MIOPEN_ATTR_POINTWISE_MODE => p.mode = Some(a.one(MIOPEN_TYPE_POINTWISE_MODE)?),
                MIOPEN_ATTR_POINTWISE_MATH_PREC => p.prec = Some(a.one(MIOPEN_TYPE_DATA_TYPE)?),
                MIOPEN_ATTR_POINTWISE_NAN_PROPAGATION => p.nan = a.one(MIOPEN_TYPE_NAN_PROPOGATION)?,
                MIOPEN_ATTR_POINTWISE_RELU_LOWER_CLIP => p.relu_lower = a.fp()?,
                MIOPEN_ATTR_POINTWISE_RELU_UPPER_CLIP => p.relu_upper = a.fp()?,
                MIOPEN_ATTR_POINTWISE_RELU_LOWER_CLIP_SLOPE => p.relu_slope = a.fp()?,
                MIOPEN_ATTR_POINTWISE_ELU_ALPHA => p.elu_alpha = a.fp()?,
                MIOPEN_ATTR_POINTWISE_SOFTPLUS_BETA => p.softplus_beta = a.fp()?,
                MIOPEN_ATTR_POINTWISE_SWISH_BETA => p.swish_beta = a.fp()?,
                MIOPEN_ATTR_POINTWISE_AXIS => p.axis = a.one(MIOPEN_TYPE_INT64)?,
                _ => return Err(BAD_PARM),
            },
            Body::PointwiseOp(p) => match name {
                MIOPEN_ATTR_OPERATION_POINTWISE_PW_DESCRIPTOR => {
                    let d = a.desc()?;
                    let Body::Pointwise(_) = &finalized(d)?.body else { return Err(WRONG) };
                    p.pw = d;
                }
                MIOPEN_ATTR_OPERATION_POINTWISE_ALPHA1 => p.alpha1 = Fp::F32(a.one(MIOPEN_TYPE_FLOAT)?),
                MIOPEN_ATTR_OPERATION_POINTWISE_ALPHA2 => {
                    p.alpha2 = Fp::F32(a.one(MIOPEN_TYPE_FLOAT)?);
                    p.alpha2_set = true;
                }
                _ => {
                    let slot = PW_TENSORS.iter().position(|&n| n == name).ok_or(BAD_PARM)?;
                    p.tensors[slot] = a.tensor()?.0;
                }
            },
            Body::Matmul(m) => match name {
                MIOPEN_ATTR_MATMUL_COMP_TYPE => m.comp = Some(a.one(MIOPEN_TYPE_DATA_TYPE)?),
                _ => return Err(BAD_PARM),
            },
            Body::MatmulOp(m) => match name {
                MIOPEN_ATTR_OPERATION_MATMUL_ADESC
                | MIOPEN_ATTR_OPERATION_MATMUL_BDESC
                | MIOPEN_ATTR_OPERATION_MATMUL_CDESC => {
                    let (d, t) = a.tensor()?;
                    check(t.dims.len() >= 2, "a matrix needs two dimensions")?;
                    match name {
                        MIOPEN_ATTR_OPERATION_MATMUL_ADESC => m.a = d,
                        MIOPEN_ATTR_OPERATION_MATMUL_BDESC => m.b = d,
                        _ => m.c = d,
                    }
                }
                MIOPEN_ATTR_OPERATION_MATMUL_DESC => {
                    let d = a.desc()?;
                    let Body::Matmul(_) = &finalized(d)?.body else { return Err(WRONG) };
                    m.mm = d;
                }
                MIOPEN_ATTR_OPERATION_MATMUL_IRREGULARLY_STRIDED_BATCH_COUNT => m.batch = a.one(MIOPEN_TYPE_INT64)?,
                _ => {
                    let slot = MM_OVERRIDES.iter().position(|&n| n == name).ok_or(BAD_PARM)?;
                    m.overrides[slot] = a.tensor()?.0;
                }
            },
            Body::Reduction(r) => match name {
                MIOPEN_ATTR_REDUCTION_OPERATOR => r.op = Some(a.one(MIOPEN_TYPE_REDUCTION_OPERATOR_TYPE)?),
                MIOPEN_ATTR_REDUCTION_COMP_TYPE => r.comp = Some(a.one(MIOPEN_TYPE_DATA_TYPE)?),
                _ => return Err(BAD_PARM),
            },
            Body::ReductionOp(r) => match name {
                MIOPEN_ATTR_OPERATION_REDUCTION_DESC => {
                    let d = a.desc()?;
                    let Body::Reduction(_) = &finalized(d)?.body else { return Err(WRONG) };
                    r.red = d;
                }
                MIOPEN_ATTR_OPERATION_REDUCTION_XDESC => r.x = a.tensor()?.0,
                MIOPEN_ATTR_OPERATION_REDUCTION_YDESC => r.y = a.tensor()?.0,
                _ => return Err(BAD_PARM),
            },
            Body::Rng(r) => {
                let r = &mut r.rng;
                match name {
                    MIOPEN_ATTR_RNG_DISTRIBUTION => r.dist = a.one(MIOPEN_TYPE_RNG_DISTRIBUTION)?,
                    MIOPEN_ATTR_RNG_NORMAL_DIST_MEAN => r.mean = a.one(MIOPEN_TYPE_DOUBLE)?,
                    MIOPEN_ATTR_RNG_NORMAL_DIST_STANDARD_DEVIATION => {
                        let v: f64 = a.one(MIOPEN_TYPE_DOUBLE)?;
                        check(v > 0.0, "standard deviation must be positive")?;
                        r.stdev = v;
                    }
                    MIOPEN_ATTR_RNG_UNIFORM_DIST_MINIMUM => r.min = a.one(MIOPEN_TYPE_DOUBLE)?,
                    MIOPEN_ATTR_RNG_UNIFORM_DIST_MAXIMUM => r.max = a.one(MIOPEN_TYPE_DOUBLE)?,
                    MIOPEN_ATTR_RNG_BERNOULLI_DIST_PROBABILITY => {
                        let v: f64 = a.one(MIOPEN_TYPE_DOUBLE)?;
                        check((0.0..=1.0).contains(&v), "probability must be in [0, 1]")?;
                        r.prob = v;
                    }
                    _ => return Err(BAD_PARM),
                }
            }
            Body::RngOp(r) => {
                // A one-element tensor of unit strides, as a seed or offset must be.
                let scalar = |a: &Set| -> R<D> {
                    let (d, t) = a.tensor()?;
                    check(t.dims.iter().chain(&t.strides).all(|&v| v == 1), "seed and offset are one element")?;
                    Ok(d)
                };
                match name {
                    MIOPEN_ATTR_OPERATION_RNG_DESC => {
                        let d = a.desc()?;
                        let Body::Rng(_) = &finalized(d)?.body else { return Err(WRONG) };
                        r.rng = d;
                    }
                    MIOPEN_ATTR_OPERATION_RNG_YDESC => r.y = a.tensor()?.0,
                    MIOPEN_ATTR_OPERATION_RNG_SEED => {
                        r.seed = if a.ty == MIOPEN_TYPE_INT64 && a.n == 1 {
                            SeedB::Value(a.one(MIOPEN_TYPE_INT64)?)
                        } else {
                            SeedB::Tensor(scalar(a)?)
                        }
                    }
                    MIOPEN_ATTR_OPERATION_RNG_OFFSET_DESC => r.offset = scalar(a)?,
                    _ => return Err(BAD_PARM),
                }
            }
            Body::Reshape(r) => match name {
                MIOPEN_ATTR_OPERATION_RESHAPE_XDESC => r.x = a.tensor()?.0,
                MIOPEN_ATTR_OPERATION_RESHAPE_YDESC => r.y = a.tensor()?.0,
                _ => return Err(BAD_PARM),
            },
            Body::Graph(g) => match name {
                MIOPEN_ATTR_OPERATIONGRAPH_HANDLE => {
                    let h: miopenHandle_t = a.one(MIOPEN_TYPE_HANDLE)?;
                    check(!h.is_null(), "null handle")?;
                    g.handle = h;
                }
                MIOPEN_ATTR_OPERATIONGRAPH_OPS => {
                    let ops: Vec<D> = a.list(MIOPEN_TYPE_BACKEND_DESCRIPTOR, 1)?;
                    for &op in &ops {
                        check(op_of(&finalized(op)?.body).is_some(), "not an operation descriptor")?;
                    }
                    check(no_repeats(&ops), "an operation given twice")?;
                    g.ops = ops;
                }
                _ => return Err(BAD_PARM),
            },
            Body::Engine(e) => match name {
                MIOPEN_ATTR_ENGINE_OPERATION_GRAPH => {
                    let d = a.desc()?;
                    graph_of(d)?;
                    e.graph = d;
                }
                MIOPEN_ATTR_ENGINE_GLOBAL_INDEX => {
                    let i: i64 = a.one(MIOPEN_TYPE_INT64)?;
                    if i < 0 {
                        return Err(miopenStatusInternalError);
                    }
                    e.index = Some(i);
                }
                MIOPEN_ATTR_ENGINE_SM_COUNT_TARGET => {
                    let n: i32 = a.one(MIOPEN_TYPE_INT32)?;
                    if n <= 0 {
                        return Err(miopenStatusInternalError);
                    }
                    e.sm = n;
                }
                _ => return Err(BAD_PARM),
            },
            Body::EngineCfg(c) => match name {
                MIOPEN_ATTR_ENGINECFG_ENGINE => {
                    let d = a.desc()?;
                    let Body::Engine(_) = &finalized(d)?.body else { return Err(WRONG) };
                    c.engine = d;
                }
                // Knobs are accepted and ignored: MIOpen tunes nothing.
                MIOPEN_ATTR_ENGINECFG_KNOB_CHOICES => {
                    check(a.ty == MIOPEN_TYPE_BACKEND_DESCRIPTOR && a.n >= 0, "knob choices are descriptors")?
                }
                _ => return Err(BAD_PARM),
            },
            Body::Heur(hr) => match name {
                MIOPEN_ATTR_ENGINEHEUR_MODE => hr.mode = Some(a.one(MIOPEN_TYPE_HEUR_MODE)?),
                MIOPEN_ATTR_ENGINEHEUR_OPERATION_GRAPH => {
                    let d = a.desc()?;
                    graph_of(d)?;
                    hr.graph = d;
                }
                MIOPEN_ATTR_ENGINEHEUR_SM_COUNT_TARGET => hr.sm = a.one(MIOPEN_TYPE_INT32)?,
                _ => return Err(BAD_PARM),
            },
            Body::Plan(p) => match name {
                MIOPEN_ATTR_EXECUTION_PLAN_HANDLE => {
                    let h: miopenHandle_t = a.one(MIOPEN_TYPE_HANDLE)?;
                    check(!h.is_null(), "null handle")?;
                    p.handle = h;
                }
                MIOPEN_ATTR_EXECUTION_PLAN_ENGINE_CONFIG => {
                    let d = a.desc()?;
                    let Body::EngineCfg(_) = &finalized(d)?.body else { return Err(WRONG) };
                    p.cfg = d;
                    p.restored = None;
                }
                MIOPEN_ATTR_EXECUTION_PLAN_RUN_ONLY_INTERMEDIATE_UIDS => {
                    p.intermediates = a.list(MIOPEN_TYPE_INT64, 0)?
                }
                // Read now, as MIOpen does (`serial`); its intermediate ids replace those set.
                MIOPEN_ATTR_EXECUTION_PLAN_JSON_REPRESENTATION => {
                    let bytes: Vec<u8> = a.list(MIOPEN_TYPE_CHAR, 1)?;
                    let (r, intermediates) = serial::decode(&bytes)?;
                    p.intermediates = intermediates;
                    p.restored = Some(r);
                }
                _ => return Err(BAD_PARM),
            },
            Body::Pack(p) => match name {
                MIOPEN_ATTR_VARIANT_PACK_UNIQUE_IDS => {
                    let ids: Vec<i64> = a.list(MIOPEN_TYPE_INT64, 0)?;
                    check(no_repeats(&ids), "a tensor id given twice")?;
                    p.ids = Some(ids);
                }
                MIOPEN_ATTR_VARIANT_PACK_DATA_POINTERS => {
                    let ptrs: Vec<*mut c_void> = a.list(MIOPEN_TYPE_VOID_PTR, 0)?;
                    check(ptrs.iter().all(|p| !p.is_null()) && no_repeats(&ptrs), "null or repeated pointer")?;
                    p.ptrs = Some(ptrs);
                }
                MIOPEN_ATTR_VARIANT_PACK_INTERMEDIATES => return Err(miopenStatusNotImplemented),
                MIOPEN_ATTR_VARIANT_PACK_WORKSPACE => p.ws = Some(a.one(MIOPEN_TYPE_VOID_PTR)?),
                _ => return Err(BAD_PARM),
            },
        }
        Ok(())
    }

    /// `miopenBackendFinalize`.
    pub fn finalize(&mut self) -> R {
        if self.finalized {
            return Err(match self.body {
                Body::ConvOp(_) | Body::MatmulOp(_) => BAD_PARM,
                _ => miopenStatusNotInitialized,
            });
        }
        match &mut self.body {
            Body::Tensor(t) => {
                let (Some(id), Some(dtype), Some(dims), Some(strides)) = (t.id, t.dtype, &t.dims, &t.strides) else {
                    return Err(BAD_PARM);
                };
                check(dims.len() == strides.len(), "dimensions and strides differ in number")?;
                t.done =
                    Some(Rc::new(Tensor { id, dtype, dims: dims.clone(), strides: strides.clone(), virt: t.virt }));
            }
            Body::Conv(c) => {
                let (Some(comp), Some(mode), Some(spatial), Some(dil), Some(st), Some(pre), Some(post)) =
                    (c.comp, c.mode, c.spatial, &c.dilations, &c.strides, &c.pre, &c.post)
                else {
                    return Err(BAD_PARM);
                };
                let n = spatial as usize;
                check(
                    spatial >= 1
                        && [dil, st, pre, post].iter().all(|v| v.len() == n)
                        && dil.iter().chain(st).all(|&v| v > 0)
                        && pre.iter().chain(post).all(|&v| v >= 0),
                    "invalid convolution",
                )?;
                c.done = Some(Rc::new(Conv {
                    comp,
                    mode,
                    spatial,
                    dilations: dil.clone(),
                    strides: st.clone(),
                    pre: pre.clone(),
                    post: post.clone(),
                }));
            }
            Body::ConvOp(c) => {
                let conv = match &finalized(c.conv)?.body {
                    Body::Conv(cv) => cv.done.clone().ok_or(BAD_PARM)?,
                    _ => return Err(WRONG),
                };
                let (x, y, w) = (tensor(c.x)?, tensor(c.y)?, tensor(c.w)?);
                let (Some(alpha), Some(beta)) = (c.alpha, c.beta) else { return Err(miopenStatusNotInitialized) };
                c.done = Some(Rc::new(Op::Conv { dir: c.dir, conv, x, w, y, alpha, beta }));
            }
            Body::Pointwise(p) => {
                let (Some(mode), Some(prec)) = (p.mode, p.prec) else { return Err(BAD_PARM) };
                p.done = Some(Rc::new(Pointwise {
                    mode,
                    prec,
                    nan: p.nan,
                    relu_lower: p.relu_lower,
                    relu_upper: p.relu_upper,
                    relu_slope: p.relu_slope,
                    elu_alpha: p.elu_alpha,
                    softplus_beta: p.softplus_beta,
                    swish_beta: p.swish_beta,
                    axis: p.axis,
                }));
            }
            Body::PointwiseOp(p) => {
                check(!p.pw.is_null(), "no pointwise descriptor")?;
                let pw = match &state(p.pw)?.body {
                    Body::Pointwise(b) => b.done.clone().ok_or(BAD_PARM)?,
                    _ => return Err(WRONG),
                };
                let [x, b, y, t, dx, dy] = [0, 1, 2, 3, 4, 5].map(|i| tensor_opt(p.tensors[i]));
                let (x, b, y, t, dx, dy) = (x?, b?, y?, t?, dx?, dy?);
                let dims = |t: &Option<Rc<Tensor>>| t.as_ref().map(|t| t.dims.clone());
                let ok = match pointwise_arity(pw.mode).ok_or(miopenStatusNotImplemented)? {
                    Arity::Binary => {
                        t.is_none()
                            && dx.is_none()
                            && dy.is_none()
                            && matches!((dims(&x), dims(&b), dims(&y)), (Some(x), Some(b), Some(y)) if broadcasts(&x, &b, &y))
                    }
                    Arity::Unary => {
                        b.is_none()
                            && t.is_none()
                            && dx.is_none()
                            && dy.is_none()
                            && !p.alpha2_set
                            && x.is_some()
                            && y.is_some()
                            && dims(&x) == dims(&y)
                    }
                    Arity::Ternary => {
                        dx.is_none()
                            && dy.is_none()
                            && [&b, &t, &y].iter().all(|o| o.is_some())
                            && x.is_some()
                            && [&b, &t, &y].iter().all(|o| dims(o) == dims(&x))
                    }
                    Arity::Backward => {
                        x.is_none()
                            && b.is_none()
                            && t.is_none()
                            && matches!((dims(&y), dims(&dy), dims(&dx)), (Some(y), Some(dy), Some(dx)) if broadcasts(&y, &dy, &dx))
                    }
                };
                check(ok, "pointwise operation tensors do not fit its mode")?;
                p.done = Some(Rc::new(Op::Pointwise {
                    pw,
                    x,
                    b,
                    t,
                    y,
                    dx,
                    dy,
                    alpha1: p.alpha1,
                    alpha2: p.alpha2,
                    alpha2_set: p.alpha2_set,
                }));
            }
            Body::Matmul(m) => {
                m.comp.ok_or(BAD_PARM)?;
            }
            Body::MatmulOp(m) => {
                check(![m.a, m.b, m.c, m.mm].iter().any(|p| p.is_null()), "matmul operation incomplete")?;
                let comp = match &state(m.mm)?.body {
                    Body::Matmul(mm) => mm.comp.ok_or(BAD_PARM)?,
                    _ => return Err(WRONG),
                };
                let (a, b, c) = (tensor(m.a)?, tensor(m.b)?, tensor(m.c)?);
                let transposed_b = matmul_shape(&a.dims, &b.dims, &c.dims)?;
                let [o0, o1, o2] = m.overrides.map(tensor_opt);
                m.done = Some(Rc::new(Op::Matmul {
                    comp,
                    a,
                    b,
                    c,
                    transposed_b,
                    batch: m.batch,
                    overrides: [o0?, o1?, o2?],
                }));
            }
            Body::Reduction(r) => {
                check(r.op.is_some() && r.comp.is_some(), "reduction incomplete")?;
            }
            Body::ReductionOp(r) => {
                check(![r.red, r.x, r.y].iter().any(|p| p.is_null()), "reduction operation incomplete")?;
                let (op, comp) = match &state(r.red)?.body {
                    Body::Reduction(b) => (b.op.ok_or(BAD_PARM)?, b.comp.ok_or(BAD_PARM)?),
                    _ => return Err(WRONG),
                };
                let (x, y) = (tensor(r.x)?, tensor(r.y)?);
                check(
                    x.dims.len() == y.dims.len()
                        && x.dims.iter().zip(&y.dims).all(|(&i, &o)| o == 1 || o == i || o % i == 0),
                    "reduction output does not fit its input",
                )?;
                r.done = Some(Rc::new(Op::Reduction { op, comp, x, y }));
            }
            Body::Rng(r) => {
                let g = &r.rng;
                let ok = match g.dist {
                    MIOPEN_RNG_DISTRIBUTION_NORMAL => g.stdev > 0.0,
                    MIOPEN_RNG_DISTRIBUTION_UNIFORM => g.min <= g.max,
                    MIOPEN_RNG_DISTRIBUTION_BERNOULLI => (0.0..=1.0).contains(&g.prob),
                    _ => false,
                };
                check(ok, "random distribution parameters")?;
                r.done = Some(Rc::new(g.clone()));
            }
            Body::RngOp(r) => {
                check(![r.rng, r.y, r.offset].iter().any(|p| p.is_null()), "random operation incomplete")?;
                let rng = match &state(r.rng)?.body {
                    Body::Rng(b) => b.done.clone().ok_or(BAD_PARM)?,
                    _ => return Err(WRONG),
                };
                let seed = match r.seed {
                    SeedB::Value(v) => Seed::Value(v),
                    SeedB::Tensor(d) => Seed::Tensor(tensor(d)?),
                };
                r.done = Some(Rc::new(Op::Rng { rng, y: tensor(r.y)?, seed, offset: tensor(r.offset)? }));
            }
            Body::Reshape(r) => {
                check(!r.x.is_null() && !r.y.is_null(), "reshape incomplete")?;
                let (x, y) = (tensor(r.x)?, tensor(r.y)?);
                let n = x.dims.len();
                let transpose = y.dims.len() == n
                    && n >= 2
                    && x.dims[n - 1] == y.dims[n - 2]
                    && x.strides[n - 1] == y.strides[n - 2]
                    && x.dims[n - 2] == y.dims[n - 1]
                    && x.strides[n - 2] == y.strides[n - 1]
                    && x.dims[..n - 2] == y.dims[..n - 2]
                    && x.strides[..n - 2] == y.strides[..n - 2];
                r.done = Some(Rc::new(Op::Reshape { x, y, transpose }));
            }
            Body::Graph(g) => {
                check(!g.handle.is_null(), "operation graph without a handle")?;
                let ops = g.ops.iter().map(|&d| op_of(&state(d)?.body).ok_or(BAD_PARM)).collect::<R<Vec<_>>>()?;
                g.done = Some(Rc::new(Graph::new(g.handle, ops)?));
            }
            Body::Engine(e) => {
                if e.graph.is_null() {
                    return Err(miopenStatusNotInitialized);
                }
                let graph = graph_of(e.graph)?;
                let index = e.index.unwrap_or(0);
                if index as usize >= graph.engines.len() {
                    return Err(BAD_PARM);
                }
                if e.index.is_none() {
                    // MIOpen: "must set graph, index and executor attributes".
                    return Err(miopenStatusInternalError);
                }
                e.done = Some(EngineRec { graph, index: index as usize, sm: e.sm });
            }
            Body::EngineCfg(c) => {
                check(!c.engine.is_null(), "engine configuration without an engine")?;
                c.done = match &state(c.engine)?.body {
                    Body::Engine(e) => e.done.clone(),
                    _ => return Err(WRONG),
                };
            }
            Body::Heur(hr) => {
                check(!hr.graph.is_null() && hr.mode.is_some(), "heuristics incomplete")?;
                let graph = graph_of(hr.graph)?;
                for index in 0..graph.engines.len() {
                    let rec = EngineRec { graph: graph.clone(), index, sm: hr.sm };
                    let e = owned(Body::Engine(EngineB {
                        graph: hr.graph,
                        index: Some(index as i64),
                        sm: hr.sm,
                        done: Some(rec.clone()),
                    }))?;
                    let c = owned(Body::EngineCfg(EngineCfgB { engine: e, owns_engine: true, done: Some(rec) }));
                    match c {
                        Ok(c) => hr.results.push(c),
                        Err(s) => {
                            let _ = object::destroy::<Desc, _>(e);
                            return Err(s);
                        }
                    }
                }
            }
            Body::Plan(p) if p.restored.is_some() => match p.restored.as_ref().ok_or(BAD_PARM)? {
                // MIOpen's executors need no handle until they run, as in MIOpen.
                Restored::Miopen(e, bytes) => p.miopen = Some((e.clone(), bytes.clone())),
                // zlocm's graph is built on a handle, which MIOpen's plans need only when they run.
                Restored::Graph { ops, engine } => {
                    check(!p.handle.is_null(), "a serialized execution plan needs a handle")?;
                    let graph = Rc::new(Graph::new(p.handle, ops.clone())?);
                    p.done = Some(Rc::new(Plan::with_engine(p.handle, graph, *engine)?));
                }
            },
            Body::Plan(p) => {
                check(!p.handle.is_null() && !p.cfg.is_null(), "execution plan incomplete")?;
                let rec = match &state(p.cfg)?.body {
                    Body::EngineCfg(c) => c.done.clone().ok_or(BAD_PARM)?,
                    _ => return Err(WRONG),
                };
                p.done = Some(Rc::new(Plan::new(p.handle, rec.graph, rec.index)?));
            }
            Body::Pack(p) => {
                let (Some(ids), Some(ptrs), Some(ws)) = (&p.ids, &p.ptrs, p.ws) else { return Err(BAD_PARM) };
                check(ids.len() == ptrs.len() && !ptrs.contains(&ws), "variant pack ids, pointers and workspace")?;
            }
        }
        self.finalized = true;
        Ok(())
    }

    /// `miopenBackendGetAttribute`.
    pub fn get(&self, name: u32, g: &Get) -> R {
        if !self.finalized {
            return Err(miopenStatusNotInitialized);
        }
        match &self.body {
            Body::Tensor(t) => {
                let v = t.done.as_ref().ok_or(miopenStatusInternalError)?;
                match name {
                    MIOPEN_ATTR_TENSOR_UNIQUE_ID => g.one(MIOPEN_TYPE_INT64, v.id),
                    MIOPEN_ATTR_TENSOR_DATA_TYPE => g.one(MIOPEN_TYPE_DATA_TYPE, v.dtype),
                    MIOPEN_ATTR_TENSOR_DIMENSIONS => g.list(MIOPEN_TYPE_INT64, &v.dims, 0),
                    MIOPEN_ATTR_TENSOR_STRIDES => g.list(MIOPEN_TYPE_INT64, &v.strides, 0),
                    MIOPEN_ATTR_TENSOR_IS_VIRTUAL => g.one(MIOPEN_TYPE_BOOLEAN, u8::from(v.virt)),
                    MIOPEN_ATTR_TENSOR_BYTE_ALIGNMENT
                    | MIOPEN_ATTR_TENSOR_VECTOR_COUNT
                    | MIOPEN_ATTR_TENSOR_VECTORIZED_DIMENSION
                    | MIOPEN_ATTR_TENSOR_RAGGED_OFFSET_DESC => Err(miopenStatusNotImplemented),
                    _ => Err(BAD_PARM),
                }
            }
            Body::Conv(c) => {
                let v = c.done.as_ref().ok_or(miopenStatusInternalError)?;
                match name {
                    MIOPEN_ATTR_CONVOLUTION_COMP_TYPE => g.one(MIOPEN_TYPE_DATA_TYPE, v.comp),
                    MIOPEN_ATTR_CONVOLUTION_CONV_MODE => g.one(MIOPEN_TYPE_CONVOLUTION_MODE, v.mode),
                    MIOPEN_ATTR_CONVOLUTION_SPATIAL_DIMS => g.one(MIOPEN_TYPE_INT64, v.spatial),
                    MIOPEN_ATTR_CONVOLUTION_DILATIONS => g.list(MIOPEN_TYPE_INT64, &v.dilations, 1),
                    MIOPEN_ATTR_CONVOLUTION_FILTER_STRIDES => g.list(MIOPEN_TYPE_INT64, &v.strides, 1),
                    MIOPEN_ATTR_CONVOLUTION_PRE_PADDINGS => g.list(MIOPEN_TYPE_INT64, &v.pre, 1),
                    MIOPEN_ATTR_CONVOLUTION_POST_PADDINGS => g.list(MIOPEN_TYPE_INT64, &v.post, 1),
                    _ => Err(BAD_PARM),
                }
            }
            Body::ConvOp(c) => {
                let slot = c.names().iter().position(|&n| n == name).ok_or(BAD_PARM)?;
                match slot {
                    0 | 1 => {
                        let v = if slot == 0 { c.alpha } else { c.beta }.unwrap_or(0.0);
                        match g.ty {
                            MIOPEN_TYPE_DOUBLE => g.first(MIOPEN_TYPE_DOUBLE, v),
                            _ => g.first(MIOPEN_TYPE_FLOAT, v as f32),
                        }
                    }
                    _ => g.first(MIOPEN_TYPE_BACKEND_DESCRIPTOR, [c.conv, c.x, c.w, c.y][slot - 2]),
                }
            }
            Body::Pointwise(p) => {
                let v = p.done.as_ref().ok_or(miopenStatusInternalError)?;
                match name {
                    MIOPEN_ATTR_POINTWISE_MODE => g.one(MIOPEN_TYPE_POINTWISE_MODE, v.mode),
                    MIOPEN_ATTR_POINTWISE_MATH_PREC => g.one(MIOPEN_TYPE_DATA_TYPE, v.prec),
                    MIOPEN_ATTR_POINTWISE_NAN_PROPAGATION => g.one(MIOPEN_TYPE_NAN_PROPOGATION, v.nan),
                    MIOPEN_ATTR_POINTWISE_RELU_LOWER_CLIP => g.fp(v.relu_lower),
                    MIOPEN_ATTR_POINTWISE_RELU_UPPER_CLIP => g.fp(v.relu_upper),
                    MIOPEN_ATTR_POINTWISE_RELU_LOWER_CLIP_SLOPE => g.fp(v.relu_slope),
                    MIOPEN_ATTR_POINTWISE_ELU_ALPHA => g.fp(v.elu_alpha),
                    MIOPEN_ATTR_POINTWISE_SOFTPLUS_BETA => g.fp(v.softplus_beta),
                    MIOPEN_ATTR_POINTWISE_SWISH_BETA => g.fp(v.swish_beta),
                    MIOPEN_ATTR_POINTWISE_AXIS => g.one(MIOPEN_TYPE_INT64, v.axis),
                    _ => Err(BAD_PARM),
                }
            }
            Body::PointwiseOp(p) => match name {
                MIOPEN_ATTR_OPERATION_POINTWISE_PW_DESCRIPTOR => g.desc(p.pw),
                MIOPEN_ATTR_OPERATION_POINTWISE_ALPHA1 => g.fp(p.alpha1).map_err(|_| BAD_PARM),
                MIOPEN_ATTR_OPERATION_POINTWISE_ALPHA2 => g.fp(p.alpha2).map_err(|_| BAD_PARM),
                _ => g.desc(p.tensors[PW_TENSORS.iter().position(|&n| n == name).ok_or(BAD_PARM)?]),
            },
            Body::Matmul(m) => match name {
                MIOPEN_ATTR_MATMUL_COMP_TYPE => g.one(MIOPEN_TYPE_DATA_TYPE, m.comp.unwrap_or_default()),
                _ => Err(BAD_PARM),
            },
            Body::MatmulOp(m) => match name {
                MIOPEN_ATTR_OPERATION_MATMUL_ADESC => g.desc(m.a),
                MIOPEN_ATTR_OPERATION_MATMUL_BDESC => g.desc(m.b),
                MIOPEN_ATTR_OPERATION_MATMUL_CDESC => g.desc(m.c),
                MIOPEN_ATTR_OPERATION_MATMUL_DESC => g.desc(m.mm),
                MIOPEN_ATTR_OPERATION_MATMUL_IRREGULARLY_STRIDED_BATCH_COUNT => g.one(MIOPEN_TYPE_INT64, m.batch),
                _ => g.desc(m.overrides[MM_OVERRIDES.iter().position(|&n| n == name).ok_or(BAD_PARM)?]),
            },
            Body::Reduction(r) => match name {
                MIOPEN_ATTR_REDUCTION_OPERATOR => g.one(MIOPEN_TYPE_REDUCTION_OPERATOR_TYPE, r.op.unwrap_or_default()),
                MIOPEN_ATTR_REDUCTION_COMP_TYPE => g.one(MIOPEN_TYPE_DATA_TYPE, r.comp.unwrap_or_default()),
                _ => Err(BAD_PARM),
            },
            Body::ReductionOp(r) => match name {
                MIOPEN_ATTR_OPERATION_REDUCTION_DESC => g.desc(r.red),
                MIOPEN_ATTR_OPERATION_REDUCTION_XDESC => g.desc(r.x),
                MIOPEN_ATTR_OPERATION_REDUCTION_YDESC => g.desc(r.y),
                _ => Err(BAD_PARM),
            },
            Body::Rng(r) => {
                let r = &r.rng;
                let v = match name {
                    MIOPEN_ATTR_RNG_DISTRIBUTION => return g.one(MIOPEN_TYPE_RNG_DISTRIBUTION, r.dist),
                    MIOPEN_ATTR_RNG_NORMAL_DIST_MEAN => r.mean,
                    MIOPEN_ATTR_RNG_NORMAL_DIST_STANDARD_DEVIATION => r.stdev,
                    MIOPEN_ATTR_RNG_UNIFORM_DIST_MINIMUM => r.min,
                    MIOPEN_ATTR_RNG_UNIFORM_DIST_MAXIMUM => r.max,
                    MIOPEN_ATTR_RNG_BERNOULLI_DIST_PROBABILITY => r.prob,
                    _ => return Err(BAD_PARM),
                };
                g.one(MIOPEN_TYPE_DOUBLE, v)
            }
            Body::RngOp(r) => match name {
                MIOPEN_ATTR_OPERATION_RNG_DESC => g.desc(r.rng),
                MIOPEN_ATTR_OPERATION_RNG_YDESC => g.desc(r.y),
                MIOPEN_ATTR_OPERATION_RNG_OFFSET_DESC => g.desc(r.offset),
                MIOPEN_ATTR_OPERATION_RNG_SEED => match (g.ty, g.req, &r.seed) {
                    (MIOPEN_TYPE_INT64, 1, SeedB::Value(v)) => g.one(MIOPEN_TYPE_INT64, *v),
                    (MIOPEN_TYPE_INT64, 1, SeedB::Tensor(_)) => Err(miopenStatusUnknownError),
                    (_, _, SeedB::Tensor(d)) => g.desc(*d),
                    _ => Err(BAD_PARM),
                },
                _ => Err(BAD_PARM),
            },
            Body::Reshape(r) => match name {
                MIOPEN_ATTR_OPERATION_RESHAPE_XDESC => g.desc(r.x),
                MIOPEN_ATTR_OPERATION_RESHAPE_YDESC => g.desc(r.y),
                _ => Err(BAD_PARM),
            },
            Body::Graph(gr) => match name {
                MIOPEN_ATTR_OPERATIONGRAPH_HANDLE => g.one(MIOPEN_TYPE_HANDLE, gr.handle),
                MIOPEN_ATTR_OPERATIONGRAPH_OPS => g.list(MIOPEN_TYPE_BACKEND_DESCRIPTOR, &gr.ops, 0),
                MIOPEN_ATTR_OPERATIONGRAPH_ENGINE_GLOBAL_COUNT => {
                    let n = gr.done.as_ref().map_or(0, |d| d.engines.len());
                    g.one(MIOPEN_TYPE_INT64, n as i64)
                }
                _ => Err(BAD_PARM),
            },
            Body::Engine(e) => {
                let v = e.done.as_ref().ok_or(miopenStatusInternalError)?;
                match name {
                    MIOPEN_ATTR_ENGINE_OPERATION_GRAPH => g.desc(e.graph),
                    MIOPEN_ATTR_ENGINE_GLOBAL_INDEX => g.one(MIOPEN_TYPE_INT64, v.index as i64),
                    MIOPEN_ATTR_ENGINE_SM_COUNT_TARGET => g.one(MIOPEN_TYPE_INT32, v.sm),
                    MIOPEN_ATTR_ENGINE_BEHAVIOR_NOTE
                    | MIOPEN_ATTR_ENGINE_KNOB_INFO
                    | MIOPEN_ATTR_ENGINE_LAYOUT_INFO
                    | MIOPEN_ATTR_ENGINE_NUMERICAL_NOTE => {
                        g.none();
                        Ok(())
                    }
                    _ => Err(BAD_PARM),
                }
            }
            Body::EngineCfg(c) => match name {
                MIOPEN_ATTR_ENGINECFG_ENGINE => g.desc(c.engine),
                MIOPEN_ATTR_ENGINECFG_KNOB_CHOICES => {
                    check(g.ty == MIOPEN_TYPE_BACKEND_DESCRIPTOR || g.req >= 0, "knob choices")?;
                    g.none();
                    Ok(())
                }
                MIOPEN_ATTR_ENGINECFG_INTERMEDIATE_INFO => Err(miopenStatusUnsupportedOp),
                _ => Err(BAD_PARM),
            },
            Body::Heur(hr) => match name {
                MIOPEN_ATTR_ENGINEHEUR_MODE => g.one(MIOPEN_TYPE_HEUR_MODE, hr.mode.unwrap_or_default()),
                MIOPEN_ATTR_ENGINEHEUR_OPERATION_GRAPH => g.desc(hr.graph),
                MIOPEN_ATTR_ENGINEHEUR_RESULTS => g.list(MIOPEN_TYPE_BACKEND_DESCRIPTOR, &hr.results, 0),
                MIOPEN_ATTR_ENGINEHEUR_SM_COUNT_TARGET => g.one(MIOPEN_TYPE_INT32, hr.sm),
                _ => Err(BAD_PARM),
            },
            Body::Plan(p) => match name {
                MIOPEN_ATTR_EXECUTION_PLAN_HANDLE => g.one(MIOPEN_TYPE_HANDLE, p.handle),
                MIOPEN_ATTR_EXECUTION_PLAN_ENGINE_CONFIG => g.desc(p.cfg),
                MIOPEN_ATTR_EXECUTION_PLAN_WORKSPACE_SIZE => {
                    let ws = match (&p.done, &p.miopen) {
                        (Some(d), _) => d.workspace,
                        (None, Some((e, _))) => e.workspace(),
                        (None, None) => 0,
                    };
                    g.one(MIOPEN_TYPE_INT64, ws as i64)
                }
                MIOPEN_ATTR_EXECUTION_PLAN_RUN_ONLY_INTERMEDIATE_UIDS => g.list(MIOPEN_TYPE_INT64, &p.intermediates, 0),
                // The bytes and a terminating zero, counted, as MIOpen's; a plan MIOpen wrote, its own bytes.
                MIOPEN_ATTR_EXECUTION_PLAN_JSON_REPRESENTATION => {
                    check(g.ty == MIOPEN_TYPE_CHAR && g.req > 0, "JSON representation")?;
                    let mut bytes = match (&p.done, &p.miopen) {
                        (Some(plan), _) => serial::encode(plan, &p.intermediates),
                        (None, Some((_, b))) => b.clone(),
                        (None, None) => return Err(miopenStatusInternalError),
                    };
                    bytes.push(0);
                    g.list(MIOPEN_TYPE_CHAR, &bytes, 1)
                }
                _ => Err(BAD_PARM),
            },
            Body::Pack(p) => match name {
                MIOPEN_ATTR_VARIANT_PACK_UNIQUE_IDS => {
                    g.list(MIOPEN_TYPE_INT64, p.ids.as_deref().unwrap_or_default(), 0)
                }
                MIOPEN_ATTR_VARIANT_PACK_DATA_POINTERS => {
                    g.list(MIOPEN_TYPE_VOID_PTR, p.ptrs.as_deref().unwrap_or_default(), 0)
                }
                MIOPEN_ATTR_VARIANT_PACK_INTERMEDIATES => Err(miopenStatusNotImplemented),
                MIOPEN_ATTR_VARIANT_PACK_WORKSPACE => g.one(MIOPEN_TYPE_VOID_PTR, p.ws.unwrap_or(std::ptr::null_mut())),
                _ => Err(BAD_PARM),
            },
        }
    }
}

/// The operation of a finalized operation descriptor's body; `None` for descriptors that are not operations.
pub fn op_of(b: &Body) -> Option<Rc<Op>> {
    match b {
        Body::ConvOp(o) => o.done.clone(),
        Body::PointwiseOp(o) => o.done.clone(),
        Body::MatmulOp(o) => o.done.clone(),
        Body::ReductionOp(o) => o.done.clone(),
        Body::RngOp(o) => o.done.clone(),
        Body::Reshape(o) => o.done.clone(),
        _ => None,
    }
}

/// Whether `a` and `b` give `y` element by element, either broadcasting along dimensions where it has length 1
/// (MIOpen's `checkDimsWithPossibleBroadcasting`).
fn broadcasts(a: &[i64], b: &[i64], y: &[i64]) -> bool {
    a.len() == b.len()
        && a.len() == y.len()
        && a.iter()
            .zip(b)
            .zip(y)
            .all(|((&a, &b), &y)| (a == b && a == y) || (a == 1 && b > 1 && b == y) || (b == 1 && a > 1 && a == y))
}

/// Checks the shapes of `c = a b` (MIOpen's `OperationMatmulBuilder::build`: a [.., M, K], b [.., K, N] or
/// [.., N, K], c [.., M, N], batch dimensions broadcasting); whether b is the transposed one.
fn matmul_shape(a: &[i64], b: &[i64], c: &[i64]) -> R<bool> {
    let (ra, rb, rc) = (a.len(), b.len(), c.len());
    check(rc == ra.max(rb), "matmul ranks")?;
    let (am, an, bn, bk, cm, ck) = (a[ra - 2], a[ra - 1], b[rb - 2], b[rb - 1], c[rc - 2], c[rc - 1]);
    let nt = am == cm && an == bn && bk == ck;
    let tt = am == cm && an == bk && bn == ck;
    check(nt || tt, "matmul matrix shapes")?;
    let fits = |x: i64, y: i64, o: i64| (x == y && y == o) || (x == 1 && o == y) || (y == 1 && o == x);
    let diff = rc - ra.min(rb);
    let longest = if ra > rb { a } else { b };
    for i in 0..diff {
        check(fits(1, longest[i], c[i]), "matmul batch dimensions")?;
    }
    for i in diff..rc - 2 {
        check(fits(a[i], b[i], c[i]), "matmul batch dimensions")?;
    }
    Ok(!nt)
}

/// Runs the finalized plan `plan` on `h` with the finalized variant pack `pack` (`miopenBackendExecute`).
pub fn execute(h: miopenHandle_t, plan: D, pack: D) -> R {
    let (plan, miopen) = match &state(plan)?.body {
        Body::Plan(p) => match (&p.done, &p.miopen) {
            (None, None) => return Err(BAD_PARM),
            (d, m) => (d.clone(), m.as_ref().map(|m| m.0.clone())),
        },
        _ => return Err(BAD_PARM),
    };
    let s = state(pack)?;
    let Body::Pack(p) = &s.body else { return Err(WRONG) };
    check(s.finalized && !h.is_null(), "variant pack not finalized or null handle")?;
    let (Some(ids), Some(ptrs), Some(ws)) = (&p.ids, &p.ptrs, p.ws) else { return Err(BAD_PARM) };
    match (plan, miopen) {
        (Some(plan), _) => plan.execute(h, ids, ptrs, ws),
        (None, Some(e)) => e.execute(h, ids, ptrs, ws),
        (None, None) => Err(BAD_PARM),
    }
}
