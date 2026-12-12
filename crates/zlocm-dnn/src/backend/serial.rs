//! Execution plans as bytes (`MIOPEN_ATTR_EXECUTION_PLAN_JSON_REPRESENTATION`). As MIOpen's, the bytes are the
//! MessagePack form of a JSON object of three members: `header` (`magic_number`, `version`), `engine_cfg` and
//! `intermediate_ids`. zlocm writes its own magic number: its engines are cuDNN's and its own, not MIOpen's
//! executors. It reads both: MIOpen's plans by `crate::miopen_ser`, whose executors run without a graph, and
//! zlocm's, whose `engine_cfg` is
//! `{"engine": {"kind": "cudnn" | "zlocm", "global_index": i}, "knobs": [], "descriptors": [..], "ops": [..]}`:
//! the graph as the descriptors that make it, each `[type, [[attribute, attribute type, [values]], ..]]` with
//! descriptors given by their position in the list (earlier ones only), and `ops` the positions of the graph's
//! operations. Reading the bytes makes those descriptors again through the attribute and finalize rules of
//! `desc`, so data that does not describe a valid graph is refused as a program's descriptors would be.

use super::desc::{self, Desc, Set};
use super::graph::{Engine, Fp, Graph, Op, Plan, Seed, Tensor};
use crate::conv::algo::Dir;
use crate::entry::R;
use crate::miopen_ser::{self, Executor};
use crate::msgpack::{MALFORMED, Reader, Value};
use crate::object;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::rc::Rc;
use zlocm_dnn_sys::miopenBackendAttributeName_t::*;
use zlocm_dnn_sys::miopenBackendAttributeType_t::*;
use zlocm_dnn_sys::miopenBackendDescriptorType_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;

/// The header zlocm's plans carry ("zlocmPLN"), and their format's version.
const MAGIC: u64 = 0x7a6c_6f63_6d50_4c4e;
const VERSION: u64 = 1;

/// An attribute value of a descriptor to make: an integer (also an enumeration value or a boolean), a float, or
/// the position of an earlier descriptor.
enum V {
    I(i64),
    F(f64),
    B(bool),
    D(usize),
}

/// A descriptor to make: its type and attributes in the order they are set.
struct Rec {
    ty: u32,
    attrs: Vec<(u32, u32, Vec<V>)>,
}

impl Rec {
    fn new(ty: u32) -> Self {
        Self { ty, attrs: Vec::new() }
    }

    fn set(&mut self, name: u32, ty: u32, v: Vec<V>) -> &mut Self {
        self.attrs.push((name, ty, v));
        self
    }

    fn int(&mut self, name: u32, ty: u32, v: i64) -> &mut Self {
        self.set(name, ty, vec![V::I(v)])
    }

    fn ints(&mut self, name: u32, v: &[i64]) -> &mut Self {
        self.set(name, MIOPEN_TYPE_INT64, v.iter().map(|&x| V::I(x)).collect())
    }

    fn desc(&mut self, name: u32, d: usize) -> &mut Self {
        self.set(name, MIOPEN_TYPE_BACKEND_DESCRIPTOR, vec![V::D(d)])
    }

    fn fp(&mut self, name: u32, v: Fp) -> &mut Self {
        match v {
            Fp::F32(x) => self.set(name, MIOPEN_TYPE_FLOAT, vec![V::F(x.into())]),
            Fp::F64(x) => self.set(name, MIOPEN_TYPE_DOUBLE, vec![V::F(x)]),
        }
    }

    fn value(&self) -> Value {
        let attrs = self
            .attrs
            .iter()
            .map(|(name, ty, v)| {
                let v = v
                    .iter()
                    .map(|x| match *x {
                        V::I(i) => Value::Int(i.into()),
                        V::F(f) => Value::Float(f),
                        V::B(b) => Value::Bool(b),
                        V::D(d) => Value::Int(d as i128),
                    })
                    .collect();
                Value::Array(vec![Value::Int((*name).into()), Value::Int((*ty).into()), Value::Array(v)])
            })
            .collect();
        Value::Array(vec![Value::Int(self.ty.into()), Value::Array(attrs)])
    }
}

/// The descriptors that make `g`, and the positions of its operations among them.
fn records(g: &Graph) -> (Vec<Rec>, Vec<usize>) {
    let mut recs = Vec::new();
    let mut at = BTreeMap::new();
    for t in g.tensors.values() {
        let mut r = Rec::new(MIOPEN_BACKEND_TENSOR_DESCRIPTOR);
        r.int(MIOPEN_ATTR_TENSOR_UNIQUE_ID, MIOPEN_TYPE_INT64, t.id)
            .int(MIOPEN_ATTR_TENSOR_DATA_TYPE, MIOPEN_TYPE_DATA_TYPE, t.dtype.into())
            .ints(MIOPEN_ATTR_TENSOR_DIMENSIONS, &t.dims)
            .ints(MIOPEN_ATTR_TENSOR_STRIDES, &t.strides)
            .set(MIOPEN_ATTR_TENSOR_IS_VIRTUAL, MIOPEN_TYPE_BOOLEAN, vec![V::B(t.virt)]);
        at.insert(t.id, recs.len());
        recs.push(r);
    }
    let t = |x: &Rc<Tensor>| at[&x.id];
    let mut ops = Vec::new();
    for op in &g.ops {
        let mut r;
        match &**op {
            Op::Conv { dir, conv, x, w, y, alpha, beta } => {
                let mut c = Rec::new(MIOPEN_BACKEND_CONVOLUTION_DESCRIPTOR);
                c.int(MIOPEN_ATTR_CONVOLUTION_COMP_TYPE, MIOPEN_TYPE_DATA_TYPE, conv.comp.into())
                    .int(MIOPEN_ATTR_CONVOLUTION_CONV_MODE, MIOPEN_TYPE_CONVOLUTION_MODE, conv.mode.into())
                    .int(MIOPEN_ATTR_CONVOLUTION_SPATIAL_DIMS, MIOPEN_TYPE_INT64, conv.spatial)
                    .ints(MIOPEN_ATTR_CONVOLUTION_DILATIONS, &conv.dilations)
                    .ints(MIOPEN_ATTR_CONVOLUTION_FILTER_STRIDES, &conv.strides)
                    .ints(MIOPEN_ATTR_CONVOLUTION_PRE_PADDINGS, &conv.pre)
                    .ints(MIOPEN_ATTR_CONVOLUTION_POST_PADDINGS, &conv.post);
                recs.push(c);
                let (ty, [n_conv, n_x, n_w, n_y, n_alpha, n_beta]) = conv_names(*dir);
                r = Rec::new(ty);
                r.desc(n_conv, recs.len() - 1)
                    .desc(n_x, t(x))
                    .desc(n_w, t(w))
                    .desc(n_y, t(y))
                    .fp(n_alpha, Fp::F64(*alpha))
                    .fp(n_beta, Fp::F64(*beta));
            }
            Op::Pointwise { pw, x, b, t: tt, y, dx, dy, alpha1, alpha2, alpha2_set } => {
                let mut p = Rec::new(MIOPEN_BACKEND_POINTWISE_DESCRIPTOR);
                p.int(MIOPEN_ATTR_POINTWISE_MODE, MIOPEN_TYPE_POINTWISE_MODE, pw.mode.into())
                    .int(MIOPEN_ATTR_POINTWISE_MATH_PREC, MIOPEN_TYPE_DATA_TYPE, pw.prec.into())
                    .int(MIOPEN_ATTR_POINTWISE_NAN_PROPAGATION, MIOPEN_TYPE_NAN_PROPOGATION, pw.nan.into())
                    .fp(MIOPEN_ATTR_POINTWISE_RELU_LOWER_CLIP, pw.relu_lower)
                    .fp(MIOPEN_ATTR_POINTWISE_RELU_UPPER_CLIP, pw.relu_upper)
                    .fp(MIOPEN_ATTR_POINTWISE_RELU_LOWER_CLIP_SLOPE, pw.relu_slope)
                    .fp(MIOPEN_ATTR_POINTWISE_ELU_ALPHA, pw.elu_alpha)
                    .fp(MIOPEN_ATTR_POINTWISE_SOFTPLUS_BETA, pw.softplus_beta)
                    .fp(MIOPEN_ATTR_POINTWISE_SWISH_BETA, pw.swish_beta)
                    .int(MIOPEN_ATTR_POINTWISE_AXIS, MIOPEN_TYPE_INT64, pw.axis);
                recs.push(p);
                r = Rec::new(MIOPEN_BACKEND_OPERATION_POINTWISE_DESCRIPTOR);
                r.desc(MIOPEN_ATTR_OPERATION_POINTWISE_PW_DESCRIPTOR, recs.len() - 1);
                let named = [
                    (MIOPEN_ATTR_OPERATION_POINTWISE_XDESC, x),
                    (MIOPEN_ATTR_OPERATION_POINTWISE_BDESC, b),
                    (MIOPEN_ATTR_OPERATION_POINTWISE_YDESC, y),
                    (MIOPEN_ATTR_OPERATION_POINTWISE_TDESC, tt),
                    (MIOPEN_ATTR_OPERATION_POINTWISE_DXDESC, dx),
                    (MIOPEN_ATTR_OPERATION_POINTWISE_DYDESC, dy),
                ];
                for (name, x) in named {
                    if let Some(x) = x {
                        r.desc(name, t(x));
                    }
                }
                r.fp(MIOPEN_ATTR_OPERATION_POINTWISE_ALPHA1, Fp::F32(alpha1.value() as f32));
                if *alpha2_set {
                    r.fp(MIOPEN_ATTR_OPERATION_POINTWISE_ALPHA2, Fp::F32(alpha2.value() as f32));
                }
            }
            Op::Matmul { comp, a, b, c, transposed_b: _, batch, overrides } => {
                let mut m = Rec::new(MIOPEN_BACKEND_MATMUL_DESCRIPTOR);
                m.int(MIOPEN_ATTR_MATMUL_COMP_TYPE, MIOPEN_TYPE_DATA_TYPE, (*comp).into());
                recs.push(m);
                r = Rec::new(MIOPEN_BACKEND_OPERATION_MATMUL_DESCRIPTOR);
                r.desc(MIOPEN_ATTR_OPERATION_MATMUL_ADESC, t(a))
                    .desc(MIOPEN_ATTR_OPERATION_MATMUL_BDESC, t(b))
                    .desc(MIOPEN_ATTR_OPERATION_MATMUL_CDESC, t(c))
                    .desc(MIOPEN_ATTR_OPERATION_MATMUL_DESC, recs.len() - 1)
                    .int(MIOPEN_ATTR_OPERATION_MATMUL_IRREGULARLY_STRIDED_BATCH_COUNT, MIOPEN_TYPE_INT64, *batch);
                let names = [
                    MIOPEN_ATTR_OPERATION_MATMUL_GEMM_M_OVERRIDE_DESC,
                    MIOPEN_ATTR_OPERATION_MATMUL_GEMM_N_OVERRIDE_DESC,
                    MIOPEN_ATTR_OPERATION_MATMUL_GEMM_K_OVERRIDE_DESC,
                ];
                for (name, o) in names.into_iter().zip(overrides) {
                    if let Some(o) = o {
                        r.desc(name, t(o));
                    }
                }
            }
            Op::Reduction { op, comp, x, y } => {
                let mut d = Rec::new(MIOPEN_BACKEND_REDUCTION_DESCRIPTOR);
                d.int(MIOPEN_ATTR_REDUCTION_OPERATOR, MIOPEN_TYPE_REDUCTION_OPERATOR_TYPE, (*op).into()).int(
                    MIOPEN_ATTR_REDUCTION_COMP_TYPE,
                    MIOPEN_TYPE_DATA_TYPE,
                    (*comp).into(),
                );
                recs.push(d);
                r = Rec::new(MIOPEN_BACKEND_OPERATION_REDUCTION_DESCRIPTOR);
                r.desc(MIOPEN_ATTR_OPERATION_REDUCTION_DESC, recs.len() - 1)
                    .desc(MIOPEN_ATTR_OPERATION_REDUCTION_XDESC, t(x))
                    .desc(MIOPEN_ATTR_OPERATION_REDUCTION_YDESC, t(y));
            }
            Op::Rng { rng, y, seed, offset } => {
                let mut d = Rec::new(MIOPEN_BACKEND_RNG_DESCRIPTOR);
                d.int(MIOPEN_ATTR_RNG_DISTRIBUTION, MIOPEN_TYPE_RNG_DISTRIBUTION, rng.dist.into())
                    .fp(MIOPEN_ATTR_RNG_NORMAL_DIST_MEAN, Fp::F64(rng.mean))
                    .fp(MIOPEN_ATTR_RNG_UNIFORM_DIST_MINIMUM, Fp::F64(rng.min))
                    .fp(MIOPEN_ATTR_RNG_UNIFORM_DIST_MAXIMUM, Fp::F64(rng.max));
                // Those two are refused out of range, as their defaults are: given only when set.
                if rng.stdev > 0.0 {
                    d.fp(MIOPEN_ATTR_RNG_NORMAL_DIST_STANDARD_DEVIATION, Fp::F64(rng.stdev));
                }
                if (0.0..=1.0).contains(&rng.prob) {
                    d.fp(MIOPEN_ATTR_RNG_BERNOULLI_DIST_PROBABILITY, Fp::F64(rng.prob));
                }
                recs.push(d);
                r = Rec::new(MIOPEN_BACKEND_OPERATION_RNG_DESCRIPTOR);
                r.desc(MIOPEN_ATTR_OPERATION_RNG_DESC, recs.len() - 1)
                    .desc(MIOPEN_ATTR_OPERATION_RNG_YDESC, t(y))
                    .desc(MIOPEN_ATTR_OPERATION_RNG_OFFSET_DESC, t(offset));
                match seed {
                    Seed::Value(v) => r.int(MIOPEN_ATTR_OPERATION_RNG_SEED, MIOPEN_TYPE_INT64, *v),
                    Seed::Tensor(s) => r.desc(MIOPEN_ATTR_OPERATION_RNG_SEED, t(s)),
                };
            }
            Op::Reshape { x, y, transpose: _ } => {
                r = Rec::new(MIOPEN_BACKEND_OPERATION_RESHAPE_DESCRIPTOR);
                r.desc(MIOPEN_ATTR_OPERATION_RESHAPE_XDESC, t(x)).desc(MIOPEN_ATTR_OPERATION_RESHAPE_YDESC, t(y));
            }
        }
        ops.push(recs.len());
        recs.push(r);
    }
    (recs, ops)
}

/// A convolution operation's descriptor type and attributes: convolution, x, w, y, alpha, beta (`x`, `w`, `y` in
/// cuDNN's roles, as `Op::Conv`).
fn conv_names(dir: Dir) -> (u32, [u32; 6]) {
    match dir {
        Dir::Fwd => (
            MIOPEN_BACKEND_OPERATION_CONVOLUTION_FORWARD_DESCRIPTOR,
            [
                MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_CONV_DESC,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_X,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_W,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_Y,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_ALPHA,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_FORWARD_BETA,
            ],
        ),
        Dir::BwdData => (
            MIOPEN_BACKEND_OPERATION_CONVOLUTION_BACKWARD_DATA_DESCRIPTOR,
            [
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_DATA_CONV_DESC,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_DATA_DX,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_DATA_W,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_DATA_DY,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_DATA_ALPHA,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_DATA_BETA,
            ],
        ),
        Dir::BwdFilter => (
            MIOPEN_BACKEND_OPERATION_CONVOLUTION_BACKWARD_FILTER_DESCRIPTOR,
            [
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_FILTER_CONV_DESC,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_FILTER_X,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_FILTER_DW,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_FILTER_DY,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_FILTER_ALPHA,
                MIOPEN_ATTR_OPERATION_CONVOLUTION_BWD_FILTER_BETA,
            ],
        ),
    }
}

/// The bytes of `plan` with the intermediate ids `intermediates`.
pub fn encode(plan: &Plan, intermediates: &[i64]) -> Vec<u8> {
    let (recs, ops) = records(&plan.graph);
    let engine = match plan.engine {
        Engine::Cudnn(i) => Value::map(vec![("kind", Value::str("cudnn")), ("global_index", Value::Int(i.into()))]),
        Engine::Zlocm => Value::map(vec![("kind", Value::str("zlocm")), ("global_index", Value::Int(0))]),
    };
    let cfg = Value::map(vec![
        ("engine", engine),
        ("knobs", Value::Array(Vec::new())),
        ("descriptors", Value::Array(recs.iter().map(Rec::value).collect())),
        ("ops", Value::Array(ops.into_iter().map(|i| Value::Int(i as i128)).collect())),
    ]);
    let header = Value::map(vec![("magic_number", Value::Int(MAGIC.into())), ("version", Value::Int(VERSION.into()))]);
    let plan = Value::map(vec![
        ("header", header),
        ("engine_cfg", cfg),
        ("intermediate_ids", Value::Array(intermediates.iter().map(|&i| Value::Int(i.into())).collect())),
    ]);
    let mut out = Vec::new();
    plan.write(&mut out);
    out
}

/// A plan read from bytes: zlocm's, its graph's operations and engine, or MIOpen's, its executor and the bytes.
pub enum Restored {
    Graph { ops: Vec<Rc<Op>>, engine: Engine },
    Miopen(Rc<Executor>, Vec<u8>),
}

/// The plan of the bytes `b` (one MessagePack value, then nothing or the terminating zero `Get` writes) and its
/// intermediate ids: zlocm's, or MIOpen 7.2.4's own (`crate::miopen_ser`). Statuses as MIOpen's:
/// `miopenStatusUnknownError` for what is not MessagePack or lacks a member, `miopenStatusInvalidValue` without a
/// header or with another magic number, `miopenStatusVersionMismatch` for another version, and the statuses of
/// setting and finalizing descriptors for a graph that is not valid.
pub fn decode(b: &[u8]) -> R<(Restored, Vec<i64>)> {
    let mut r = Reader { b, at: 0 };
    let v = r.value(0)?;
    let rest = &b[r.at..];
    if !matches!(rest, [] | [0]) {
        return Err(MALFORMED);
    }
    let header = v.member("header").ok_or(miopenStatusInvalidValue)?;
    let (magic, version) = (header.at("magic_number")?.int()?, header.at("version")?.int()?);
    let miopen = magic == miopen_ser::PLAN_MAGIC.into();
    if !miopen && magic != MAGIC.into() {
        return Err(miopenStatusInvalidValue);
    }
    if version != if miopen { miopen_ser::PLAN_VERSION } else { VERSION }.into() {
        return Err(miopenStatusVersionMismatch);
    }
    let cfg = v.at("engine_cfg")?;
    let intermediates = v.at("intermediate_ids")?.array()?.iter().map(Value::as_::<i64>).collect::<R<_>>()?;
    if miopen {
        let exec = miopen_ser::engine(cfg)?;
        return Ok((Restored::Miopen(Rc::new(exec), b[..r.at].to_vec()), intermediates));
    }
    let e = cfg.at("engine")?;
    let engine = match e.at("kind")? {
        Value::Str(k) if k == "cudnn" => Engine::Cudnn(e.at("global_index")?.as_()?),
        Value::Str(k) if k == "zlocm" => Engine::Zlocm,
        _ => return Err(MALFORMED),
    };
    cfg.at("knobs")?.array()?;
    let made = Made(RefCell::new(Vec::new()));
    for rec in cfg.at("descriptors")?.array()? {
        made.make(rec)?;
    }
    let ops = cfg
        .at("ops")?
        .array()?
        .iter()
        .map(|i| {
            let d = *made.0.borrow().get(i.as_::<usize>()?).ok_or(MALFORMED)?;
            desc::op_of(&desc::state(d)?.body).ok_or(miopenStatusBadParm)
        })
        .collect::<R<_>>()?;
    Ok((Restored::Graph { ops, engine }, intermediates))
}

/// The descriptor types a plan's graph is made of.
const GRAPH_TYPES: [u32; 14] = [
    MIOPEN_BACKEND_TENSOR_DESCRIPTOR,
    MIOPEN_BACKEND_CONVOLUTION_DESCRIPTOR,
    MIOPEN_BACKEND_OPERATION_CONVOLUTION_FORWARD_DESCRIPTOR,
    MIOPEN_BACKEND_OPERATION_CONVOLUTION_BACKWARD_DATA_DESCRIPTOR,
    MIOPEN_BACKEND_OPERATION_CONVOLUTION_BACKWARD_FILTER_DESCRIPTOR,
    MIOPEN_BACKEND_POINTWISE_DESCRIPTOR,
    MIOPEN_BACKEND_OPERATION_POINTWISE_DESCRIPTOR,
    MIOPEN_BACKEND_MATMUL_DESCRIPTOR,
    MIOPEN_BACKEND_OPERATION_MATMUL_DESCRIPTOR,
    MIOPEN_BACKEND_REDUCTION_DESCRIPTOR,
    MIOPEN_BACKEND_OPERATION_REDUCTION_DESCRIPTOR,
    MIOPEN_BACKEND_RNG_DESCRIPTOR,
    MIOPEN_BACKEND_OPERATION_RNG_DESCRIPTOR,
    MIOPEN_BACKEND_OPERATION_RESHAPE_DESCRIPTOR,
];

/// The descriptors made while reading a plan, destroyed with it (the operations keep what they need).
struct Made(RefCell<Vec<desc::D>>);

impl Drop for Made {
    fn drop(&mut self) {
        for &d in self.0.get_mut().iter() {
            let _ = object::destroy::<Desc, _>(d);
        }
    }
}

impl Made {
    /// Makes the descriptor `rec` describes, sets its attributes and finalizes it.
    fn make(&self, rec: &Value) -> R {
        let [ty, attrs] = rec.array()? else { return Err(MALFORMED) };
        let ty: u32 = ty.as_()?;
        if !GRAPH_TYPES.contains(&ty) {
            return Err(MALFORMED);
        }
        let mut d = std::ptr::null_mut();
        object::create(Some(&mut d), Desc::new(ty, false)?)?;
        self.0.borrow_mut().push(d);
        let desc = object::get::<Desc, _>(d)?;
        for a in attrs.array()? {
            let [name, aty, vals] = a.array()? else { return Err(MALFORMED) };
            let (name, aty): (u32, u32) = (name.as_()?, aty.as_()?);
            let vals = vals.array()?;
            let mut bytes = Vec::new();
            for v in vals {
                self.element(aty, v, &mut bytes)?;
            }
            // Room for one element of any type, so that the pointer is valid when there are none.
            bytes.resize(bytes.len().max(8), 0);
            let mut words = vec![0u64; bytes.len().div_ceil(8)];
            // SAFETY: `words` holds at least `bytes.len()` bytes; u64 has no invalid bit patterns.
            unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), words.as_mut_ptr().cast::<u8>(), bytes.len()) };
            let set = Set { ty: aty, n: vals.len() as i64, p: words.as_mut_ptr().cast::<c_void>() };
            desc.state.borrow_mut().set(name, &set)?;
        }
        desc.state.borrow_mut().finalize()
    }

    /// Appends the element `v` of the attribute type `ty` as the API takes it.
    fn element(&self, ty: u32, v: &Value, out: &mut Vec<u8>) -> R {
        match ty {
            MIOPEN_TYPE_INT64 => out.extend(v.as_::<i64>()?.to_ne_bytes()),
            MIOPEN_TYPE_INT32 => out.extend(v.as_::<i32>()?.to_ne_bytes()),
            MIOPEN_TYPE_DATA_TYPE
            | MIOPEN_TYPE_CONVOLUTION_MODE
            | MIOPEN_TYPE_POINTWISE_MODE
            | MIOPEN_TYPE_NAN_PROPOGATION
            | MIOPEN_TYPE_REDUCTION_OPERATOR_TYPE
            | MIOPEN_TYPE_RNG_DISTRIBUTION => out.extend(v.as_::<u32>()?.to_ne_bytes()),
            MIOPEN_TYPE_BOOLEAN => match v {
                Value::Bool(b) => out.push(u8::from(*b)),
                _ => return Err(MALFORMED),
            },
            MIOPEN_TYPE_FLOAT | MIOPEN_TYPE_DOUBLE => {
                let Value::Float(f) = v else { return Err(MALFORMED) };
                if ty == MIOPEN_TYPE_FLOAT {
                    out.extend((*f as f32).to_ne_bytes());
                } else {
                    out.extend(f.to_ne_bytes());
                }
            }
            MIOPEN_TYPE_BACKEND_DESCRIPTOR => {
                // An earlier descriptor: the one being made is the last.
                let made = self.0.borrow();
                let d = *made[..made.len() - 1].get(v.as_::<usize>()?).ok_or(MALFORMED)?;
                out.extend((d as usize).to_ne_bytes());
            }
            _ => return Err(MALFORMED),
        }
        Ok(())
    }
}
