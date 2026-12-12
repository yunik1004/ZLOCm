//! MIOpen backend graphs as cuDNN backend descriptors: the operation graph (its tensors and operations, attribute by
//! attribute, names and values translated by `names`), the engines cuDNN's heuristics offer for it, execution
//! plans and their execution.

use super::graph::{Conv, Graph, Op, Seed, Tensor};
use super::names::{self, to_cudnn};
use crate::conv::algo::Dir;
use crate::cudnn::{self, CudnnStatus, call, cudnn_fns};
use crate::entry::R;
use std::collections::BTreeMap;
use std::ffi::c_void;
use zlocm_dnn_sys::miopenBackendAttributeName_t::*;
use zlocm_dnn_sys::miopenBackendAttributeType_t::*;
use zlocm_dnn_sys::miopenBackendDescriptorType_t::*;
use zlocm_dnn_sys::miopenBackendHeurMode_t::*;
use zlocm_dnn_sys::miopenDataType_t::miopenDouble;
use zlocm_dnn_sys::miopenPointwiseMode_t::*;
use zlocm_dnn_sys::miopenRngDistribution_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;

cudnn_fns! {
    pub struct BackendFns {
        fn cudnnBackendCreateDescriptor(ty: u32, d: *mut cudnn::Desc) -> CudnnStatus;
        fn cudnnBackendDestroyDescriptor(d: cudnn::Desc) -> CudnnStatus;
        fn cudnnBackendFinalize(d: cudnn::Desc) -> CudnnStatus;
        fn cudnnBackendSetAttribute(d: cudnn::Desc, name: u32, ty: u32, n: i64, p: *const c_void) -> CudnnStatus;
        fn cudnnBackendGetAttribute(d: cudnn::Desc, name: u32, ty: u32, req: i64, n: *mut i64, p: *mut c_void)
            -> CudnnStatus;
        fn cudnnBackendExecute(h: cudnn::Handle, plan: cudnn::Desc, pack: cudnn::Desc) -> CudnnStatus;
    }
}

/// A cuDNN backend descriptor, destroyed on drop.
pub struct Bd(pub cudnn::Desc);

impl Bd {
    /// A new descriptor of the cuDNN counterpart of MIOpen's descriptor type `ty`.
    pub fn new(ty: u32) -> R<Self> {
        let f = BackendFns::get()?;
        let mut d = std::ptr::null_mut();
        call!(f.cudnnBackendCreateDescriptor(to_cudnn(names::DESCRIPTOR_TYPES, ty)?, &mut d))?;
        Ok(Self(d))
    }

    /// Sets the cuDNN counterpart of MIOpen's attribute `name` to `v`, of the counterpart of MIOpen's type `ty`.
    pub fn set<T>(&self, name: u32, ty: u32, v: &[T]) -> R {
        let f = BackendFns::get()?;
        let (name, ty) = (to_cudnn(names::ATTRIBUTE_NAMES, name)?, to_cudnn(names::ATTRIBUTE_TYPES, ty)?);
        call!(f.cudnnBackendSetAttribute(self.0, name, ty, v.len() as i64, v.as_ptr().cast()))
    }

    /// Sets a descriptor-valued attribute to `ds`.
    pub fn set_descs(&self, name: u32, ds: &[&Bd]) -> R {
        let v: Vec<cudnn::Desc> = ds.iter().map(|d| d.0).collect();
        self.set(name, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &v)
    }

    pub fn finalize(&self) -> R {
        let f = BackendFns::get()?;
        call!(f.cudnnBackendFinalize(self.0))
    }

    /// The one 64-bit integer of attribute `name`.
    pub fn get_i64(&self, name: u32) -> R<i64> {
        let f = BackendFns::get()?;
        let (name, ty) =
            (to_cudnn(names::ATTRIBUTE_NAMES, name)?, to_cudnn(names::ATTRIBUTE_TYPES, MIOPEN_TYPE_INT64)?);
        let (mut v, mut n) = (0i64, 0i64);
        call!(f.cudnnBackendGetAttribute(self.0, name, ty, 1, &mut n, (&raw mut v).cast()))?;
        Ok(v)
    }
}

impl Drop for Bd {
    fn drop(&mut self) {
        if let Ok(f) = BackendFns::get() {
            // SAFETY: a descriptor this value owns.
            unsafe { (f.cudnnBackendDestroyDescriptor)(self.0) };
        }
    }
}

/// A finalized cuDNN operation graph and the descriptors it was made of.
pub struct CudnnGraph {
    pub graph: Bd,
    _parts: Vec<Bd>,
}

/// The descriptors of a graph being built: each tensor once, by unique id.
struct Builder {
    tensors: BTreeMap<i64, Bd>,
    parts: Vec<Bd>,
}

impl Builder {
    fn tensor(&mut self, t: &Tensor) -> R<cudnn::Desc> {
        if let Some(d) = self.tensors.get(&t.id) {
            return Ok(d.0);
        }
        let d = Bd::new(MIOPEN_BACKEND_TENSOR_DESCRIPTOR)?;
        d.set(MIOPEN_ATTR_TENSOR_DATA_TYPE, MIOPEN_TYPE_DATA_TYPE, &[cudnn::data_type(t.dtype)?])?;
        d.set(MIOPEN_ATTR_TENSOR_DIMENSIONS, MIOPEN_TYPE_INT64, &t.dims)?;
        d.set(MIOPEN_ATTR_TENSOR_STRIDES, MIOPEN_TYPE_INT64, &t.strides)?;
        d.set(MIOPEN_ATTR_TENSOR_UNIQUE_ID, MIOPEN_TYPE_INT64, &[t.id])?;
        d.set(MIOPEN_ATTR_TENSOR_BYTE_ALIGNMENT, MIOPEN_TYPE_INT64, &[ALIGNMENT])?;
        d.set(MIOPEN_ATTR_TENSOR_IS_VIRTUAL, MIOPEN_TYPE_BOOLEAN, &[t.virt])?;
        d.finalize()?;
        let p = d.0;
        self.tensors.insert(t.id, d);
        Ok(p)
    }

    /// Sets the tensor attribute `name` of `d` to `t`.
    fn set_tensor(&mut self, d: &Bd, name: u32, t: &Tensor) -> R {
        let p = self.tensor(t)?;
        d.set(name, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[p])
    }

    fn part(&mut self, d: Bd) -> R<cudnn::Desc> {
        d.finalize()?;
        let p = d.0;
        self.parts.push(d);
        Ok(p)
    }

    fn conv(&mut self, c: &Conv) -> R<cudnn::Desc> {
        let d = Bd::new(MIOPEN_BACKEND_CONVOLUTION_DESCRIPTOR)?;
        d.set(MIOPEN_ATTR_CONVOLUTION_COMP_TYPE, MIOPEN_TYPE_DATA_TYPE, &[cudnn::data_type(c.comp)?])?;
        d.set(
            MIOPEN_ATTR_CONVOLUTION_CONV_MODE,
            MIOPEN_TYPE_CONVOLUTION_MODE,
            &[to_cudnn(names::CONVOLUTION_MODES, c.mode)?],
        )?;
        d.set(MIOPEN_ATTR_CONVOLUTION_SPATIAL_DIMS, MIOPEN_TYPE_INT64, &[c.spatial])?;
        d.set(MIOPEN_ATTR_CONVOLUTION_DILATIONS, MIOPEN_TYPE_INT64, &c.dilations)?;
        d.set(MIOPEN_ATTR_CONVOLUTION_FILTER_STRIDES, MIOPEN_TYPE_INT64, &c.strides)?;
        d.set(MIOPEN_ATTR_CONVOLUTION_PRE_PADDINGS, MIOPEN_TYPE_INT64, &c.pre)?;
        d.set(MIOPEN_ATTR_CONVOLUTION_POST_PADDINGS, MIOPEN_TYPE_INT64, &c.post)?;
        self.part(d)
    }

    fn op(&mut self, op: &Op) -> R<cudnn::Desc> {
        match op {
            Op::Conv { dir, conv, x, w, y, alpha, beta } => {
                let c = self.conv(conv)?;
                let (ty, names) = match dir {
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
                };
                let d = Bd::new(ty)?;
                d.set(names[0], MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[c])?;
                self.set_tensor(&d, names[1], x)?;
                self.set_tensor(&d, names[2], w)?;
                self.set_tensor(&d, names[3], y)?;
                if conv.comp == miopenDouble {
                    d.set(names[4], MIOPEN_TYPE_DOUBLE, &[*alpha])?;
                    d.set(names[5], MIOPEN_TYPE_DOUBLE, &[*beta])?;
                } else {
                    d.set(names[4], MIOPEN_TYPE_FLOAT, &[*alpha as f32])?;
                    d.set(names[5], MIOPEN_TYPE_FLOAT, &[*beta as f32])?;
                }
                self.part(d)
            }
            Op::Pointwise { pw, x, b, t, y, dx, dy, alpha1, alpha2, alpha2_set } => {
                let p = Bd::new(MIOPEN_BACKEND_POINTWISE_DESCRIPTOR)?;
                p.set(
                    MIOPEN_ATTR_POINTWISE_MODE,
                    MIOPEN_TYPE_POINTWISE_MODE,
                    &[to_cudnn(names::POINTWISE_MODES, pw.mode)?],
                )?;
                p.set(MIOPEN_ATTR_POINTWISE_MATH_PREC, MIOPEN_TYPE_DATA_TYPE, &[cudnn::data_type(pw.prec)?])?;
                let fp = |name: u32, v: f64| -> R {
                    if pw.prec == miopenDouble {
                        p.set(name, MIOPEN_TYPE_DOUBLE, &[v])
                    } else {
                        p.set(name, MIOPEN_TYPE_FLOAT, &[v as f32])
                    }
                };
                match pw.mode {
                    MIOPEN_POINTWISE_RELU_FWD | MIOPEN_POINTWISE_RELU_BWD => {
                        fp(MIOPEN_ATTR_POINTWISE_RELU_LOWER_CLIP, pw.relu_lower.value())?;
                        fp(MIOPEN_ATTR_POINTWISE_RELU_UPPER_CLIP, pw.relu_upper.value())?;
                        fp(MIOPEN_ATTR_POINTWISE_RELU_LOWER_CLIP_SLOPE, pw.relu_slope.value())?;
                    }
                    MIOPEN_POINTWISE_ELU_FWD | MIOPEN_POINTWISE_ELU_BWD => {
                        fp(MIOPEN_ATTR_POINTWISE_ELU_ALPHA, pw.elu_alpha.value())?
                    }
                    MIOPEN_POINTWISE_SOFTPLUS_FWD | MIOPEN_POINTWISE_SOFTPLUS_BWD => {
                        fp(MIOPEN_ATTR_POINTWISE_SOFTPLUS_BETA, pw.softplus_beta.value())?
                    }
                    MIOPEN_POINTWISE_SWISH_FWD | MIOPEN_POINTWISE_SWISH_BWD => {
                        fp(MIOPEN_ATTR_POINTWISE_SWISH_BETA, pw.swish_beta.value())?
                    }
                    _ => {}
                }
                let p = self.part(p)?;
                let d = Bd::new(MIOPEN_BACKEND_OPERATION_POINTWISE_DESCRIPTOR)?;
                d.set(MIOPEN_ATTR_OPERATION_POINTWISE_PW_DESCRIPTOR, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[p])?;
                for (name, t) in [
                    (MIOPEN_ATTR_OPERATION_POINTWISE_XDESC, x),
                    (MIOPEN_ATTR_OPERATION_POINTWISE_BDESC, b),
                    (MIOPEN_ATTR_OPERATION_POINTWISE_TDESC, t),
                    (MIOPEN_ATTR_OPERATION_POINTWISE_YDESC, y),
                    (MIOPEN_ATTR_OPERATION_POINTWISE_DXDESC, dx),
                    (MIOPEN_ATTR_OPERATION_POINTWISE_DYDESC, dy),
                ] {
                    if let Some(t) = t {
                        self.set_tensor(&d, name, t)?;
                    }
                }
                if alpha1.value() != 1.0 {
                    d.set(MIOPEN_ATTR_OPERATION_POINTWISE_ALPHA1, MIOPEN_TYPE_FLOAT, &[alpha1.value() as f32])?;
                }
                if *alpha2_set && alpha2.value() != 1.0 {
                    d.set(MIOPEN_ATTR_OPERATION_POINTWISE_ALPHA2, MIOPEN_TYPE_FLOAT, &[alpha2.value() as f32])?;
                }
                self.part(d)
            }
            Op::Matmul { comp, a, b, c, transposed_b, batch, overrides } => {
                // cuDNN takes B as [.., K, N] only, and the irregular batch count is gone from cuDNN 9.
                if *transposed_b || *batch != 1 {
                    return Err(miopenStatusUnsupportedOp);
                }
                let m = Bd::new(MIOPEN_BACKEND_MATMUL_DESCRIPTOR)?;
                m.set(MIOPEN_ATTR_MATMUL_COMP_TYPE, MIOPEN_TYPE_DATA_TYPE, &[cudnn::data_type(*comp)?])?;
                let m = self.part(m)?;
                let d = Bd::new(MIOPEN_BACKEND_OPERATION_MATMUL_DESCRIPTOR)?;
                d.set(MIOPEN_ATTR_OPERATION_MATMUL_DESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[m])?;
                self.set_tensor(&d, MIOPEN_ATTR_OPERATION_MATMUL_ADESC, a)?;
                self.set_tensor(&d, MIOPEN_ATTR_OPERATION_MATMUL_BDESC, b)?;
                self.set_tensor(&d, MIOPEN_ATTR_OPERATION_MATMUL_CDESC, c)?;
                for (name, t) in [
                    MIOPEN_ATTR_OPERATION_MATMUL_GEMM_M_OVERRIDE_DESC,
                    MIOPEN_ATTR_OPERATION_MATMUL_GEMM_N_OVERRIDE_DESC,
                    MIOPEN_ATTR_OPERATION_MATMUL_GEMM_K_OVERRIDE_DESC,
                ]
                .into_iter()
                .zip(overrides)
                {
                    if let Some(t) = t {
                        self.set_tensor(&d, name, t)?;
                    }
                }
                self.part(d)
            }
            Op::Reduction { op, comp, x, y } => {
                let r = Bd::new(MIOPEN_BACKEND_REDUCTION_DESCRIPTOR)?;
                r.set(
                    MIOPEN_ATTR_REDUCTION_OPERATOR,
                    MIOPEN_TYPE_REDUCTION_OPERATOR_TYPE,
                    &[to_cudnn(names::REDUCE_OPS, *op)?],
                )?;
                r.set(MIOPEN_ATTR_REDUCTION_COMP_TYPE, MIOPEN_TYPE_DATA_TYPE, &[cudnn::data_type(*comp)?])?;
                let r = self.part(r)?;
                let d = Bd::new(MIOPEN_BACKEND_OPERATION_REDUCTION_DESCRIPTOR)?;
                d.set(MIOPEN_ATTR_OPERATION_REDUCTION_DESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[r])?;
                self.set_tensor(&d, MIOPEN_ATTR_OPERATION_REDUCTION_XDESC, x)?;
                self.set_tensor(&d, MIOPEN_ATTR_OPERATION_REDUCTION_YDESC, y)?;
                self.part(d)
            }
            Op::Rng { rng, y, seed, offset } => {
                let r = Bd::new(MIOPEN_BACKEND_RNG_DESCRIPTOR)?;
                r.set(
                    MIOPEN_ATTR_RNG_DISTRIBUTION,
                    MIOPEN_TYPE_RNG_DISTRIBUTION,
                    &[to_cudnn(names::RNG_DISTRIBUTIONS, rng.dist)?],
                )?;
                match rng.dist {
                    MIOPEN_RNG_DISTRIBUTION_BERNOULLI => {
                        r.set(MIOPEN_ATTR_RNG_BERNOULLI_DIST_PROBABILITY, MIOPEN_TYPE_DOUBLE, &[rng.prob])?
                    }
                    MIOPEN_RNG_DISTRIBUTION_UNIFORM => {
                        r.set(MIOPEN_ATTR_RNG_UNIFORM_DIST_MINIMUM, MIOPEN_TYPE_DOUBLE, &[rng.min])?;
                        r.set(MIOPEN_ATTR_RNG_UNIFORM_DIST_MAXIMUM, MIOPEN_TYPE_DOUBLE, &[rng.max])?;
                    }
                    _ => {
                        r.set(MIOPEN_ATTR_RNG_NORMAL_DIST_MEAN, MIOPEN_TYPE_DOUBLE, &[rng.mean])?;
                        r.set(MIOPEN_ATTR_RNG_NORMAL_DIST_STANDARD_DEVIATION, MIOPEN_TYPE_DOUBLE, &[rng.stdev])?;
                    }
                }
                let r = self.part(r)?;
                let d = Bd::new(MIOPEN_BACKEND_OPERATION_RNG_DESCRIPTOR)?;
                d.set(MIOPEN_ATTR_OPERATION_RNG_DESC, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &[r])?;
                self.set_tensor(&d, MIOPEN_ATTR_OPERATION_RNG_YDESC, y)?;
                match seed {
                    Seed::Value(v) => d.set(MIOPEN_ATTR_OPERATION_RNG_SEED, MIOPEN_TYPE_INT64, &[*v])?,
                    Seed::Tensor(t) => self.set_tensor(&d, MIOPEN_ATTR_OPERATION_RNG_SEED, t)?,
                }
                self.set_tensor(&d, MIOPEN_ATTR_OPERATION_RNG_OFFSET_DESC, offset)?;
                self.part(d)
            }
            Op::Reshape { x, y, .. } => {
                let d = Bd::new(MIOPEN_BACKEND_OPERATION_RESHAPE_DESCRIPTOR)?;
                self.set_tensor(&d, MIOPEN_ATTR_OPERATION_RESHAPE_XDESC, x)?;
                self.set_tensor(&d, MIOPEN_ATTR_OPERATION_RESHAPE_YDESC, y)?;
                self.part(d)
            }
        }
    }
}

/// The byte alignment the cuDNN tensors promise; execution checks the program's pointers keep it.
pub const ALIGNMENT: i64 = 16;

/// The cuDNN operation graph of `g` on the cuDNN handle `h`.
pub fn build(h: cudnn::Handle, g: &Graph) -> R<CudnnGraph> {
    let mut b = Builder { tensors: BTreeMap::new(), parts: Vec::new() };
    let ops = g.ops.iter().map(|op| b.op(op)).collect::<R<Vec<_>>>()?;
    let d = Bd::new(MIOPEN_BACKEND_OPERATIONGRAPH_DESCRIPTOR)?;
    d.set(MIOPEN_ATTR_OPERATIONGRAPH_HANDLE, MIOPEN_TYPE_HANDLE, &[h])?;
    d.set(MIOPEN_ATTR_OPERATIONGRAPH_OPS, MIOPEN_TYPE_BACKEND_DESCRIPTOR, &ops)?;
    d.finalize()?;
    let mut parts = b.parts;
    parts.extend(b.tensors.into_values());
    Ok(CudnnGraph { graph: d, _parts: parts })
}

/// An engine of `g` of global index `index`, finalized: cuDNN's check that the engine supports the graph.
fn engine(g: &CudnnGraph, index: i64) -> R<Bd> {
    let e = Bd::new(MIOPEN_BACKEND_ENGINE_DESCRIPTOR)?;
    e.set_descs(MIOPEN_ATTR_ENGINE_OPERATION_GRAPH, &[&g.graph])?;
    e.set(MIOPEN_ATTR_ENGINE_GLOBAL_INDEX, MIOPEN_TYPE_INT64, &[index])?;
    e.finalize()?;
    Ok(e)
}

/// The global indices of the engines cuDNN's heuristics (mode A, then the fallback list) offer for `g`, best first,
/// each once, those that support the graph only. With `full_precision` (a graph of 32- and 64-bit types), not those
/// on tensor cores or converting their inputs down (TF32), which compute below the precision MIOpen gives.
pub fn engines(g: &CudnnGraph, full_precision: bool) -> Vec<i64> {
    let mut out = Vec::new();
    for mode in [MIOPEN_HEUR_MODE_A, MIOPEN_HEUR_MODE_FALLBACK] {
        let Ok(found) = heuristics(g, mode) else { continue };
        for i in found {
            if out.contains(&i) {
                continue;
            }
            let Ok(e) = engine(g, i) else { continue };
            let lowered = |n: &u32| {
                *n == names::CUDNN_NUMERICAL_NOTE_TENSOR_CORE || *n == names::CUDNN_NUMERICAL_NOTE_DOWN_CONVERT_INPUTS
            };
            if full_precision && notes(&e).is_ok_and(|n| n.iter().any(lowered)) {
                continue;
            }
            out.push(i);
        }
    }
    out
}

/// The numerical notes of the finalized engine `e` (`cudnnBackendNumericalNote_t` values).
fn notes(e: &Bd) -> R<Vec<u32>> {
    let f = BackendFns::get()?;
    let name = to_cudnn(names::ATTRIBUTE_NAMES, MIOPEN_ATTR_ENGINE_NUMERICAL_NOTE)?;
    let ty = to_cudnn(names::ATTRIBUTE_TYPES, MIOPEN_TYPE_NUMERICAL_NOTE)?;
    let mut v = [0u32; 32];
    let mut n = 0i64;
    call!(f.cudnnBackendGetAttribute(e.0, name, ty, v.len() as i64, &mut n, v.as_mut_ptr().cast()))?;
    Ok(v[..(n.clamp(0, v.len() as i64) as usize)].to_vec())
}

fn heuristics(g: &CudnnGraph, mode: u32) -> R<Vec<i64>> {
    let f = BackendFns::get()?;
    let h = Bd::new(MIOPEN_BACKEND_ENGINEHEUR_DESCRIPTOR)?;
    h.set_descs(MIOPEN_ATTR_ENGINEHEUR_OPERATION_GRAPH, &[&g.graph])?;
    h.set(MIOPEN_ATTR_ENGINEHEUR_MODE, MIOPEN_TYPE_HEUR_MODE, &[to_cudnn(names::HEUR_MODES, mode)?])?;
    h.finalize()?;
    let results = to_cudnn(names::ATTRIBUTE_NAMES, MIOPEN_ATTR_ENGINEHEUR_RESULTS)?;
    let desc_ty = to_cudnn(names::ATTRIBUTE_TYPES, MIOPEN_TYPE_BACKEND_DESCRIPTOR)?;
    let mut n = 0i64;
    call!(f.cudnnBackendGetAttribute(h.0, results, desc_ty, 0, &mut n, std::ptr::null_mut()))?;
    let cfgs = (0..n).map(|_| Bd::new(MIOPEN_BACKEND_ENGINECFG_DESCRIPTOR)).collect::<R<Vec<_>>>()?;
    let mut ptrs: Vec<cudnn::Desc> = cfgs.iter().map(|c| c.0).collect();
    let mut got = 0i64;
    call!(f.cudnnBackendGetAttribute(h.0, results, desc_ty, n, &mut got, ptrs.as_mut_ptr().cast()))?;
    let engine_attr = to_cudnn(names::ATTRIBUTE_NAMES, MIOPEN_ATTR_ENGINECFG_ENGINE)?;
    let mut out = Vec::new();
    for c in cfgs.iter().take(got.clamp(0, n) as usize) {
        let e = Bd::new(MIOPEN_BACKEND_ENGINE_DESCRIPTOR)?;
        let mut one = 0i64;
        let mut ep = e.0;
        if call!(f.cudnnBackendGetAttribute(c.0, engine_attr, desc_ty, 1, &mut one, (&raw mut ep).cast())).is_ok()
            && let Ok(i) = e.get_i64(MIOPEN_ATTR_ENGINE_GLOBAL_INDEX)
        {
            out.push(i);
        }
    }
    Ok(out)
}

/// A finalized cuDNN execution plan and what it was made of.
pub struct CudnnPlan {
    pub plan: Bd,
    pub workspace: usize,
    _cfg: Bd,
    _engine: Bd,
}

/// The execution plan of engine `index` of `g` on the cuDNN handle `h`.
pub fn plan(h: cudnn::Handle, g: &CudnnGraph, index: i64) -> R<CudnnPlan> {
    let e = engine(g, index)?;
    let cfg = Bd::new(MIOPEN_BACKEND_ENGINECFG_DESCRIPTOR)?;
    cfg.set_descs(MIOPEN_ATTR_ENGINECFG_ENGINE, &[&e])?;
    cfg.finalize()?;
    let p = Bd::new(MIOPEN_BACKEND_EXECUTION_PLAN_DESCRIPTOR)?;
    p.set(MIOPEN_ATTR_EXECUTION_PLAN_HANDLE, MIOPEN_TYPE_HANDLE, &[h])?;
    p.set_descs(MIOPEN_ATTR_EXECUTION_PLAN_ENGINE_CONFIG, &[&cfg])?;
    p.finalize()?;
    let workspace = usize::try_from(p.get_i64(MIOPEN_ATTR_EXECUTION_PLAN_WORKSPACE_SIZE)?).unwrap_or(0);
    Ok(CudnnPlan { plan: p, workspace, _cfg: cfg, _engine: e })
}

/// Runs `plan` on the cuDNN handle `h` with the tensors `ids` at `ptrs` and the workspace `ws`.
pub fn execute(h: cudnn::Handle, plan: &CudnnPlan, ids: &[i64], ptrs: &[*mut c_void], ws: *mut c_void) -> R {
    let f = BackendFns::get()?;
    let vp = Bd::new(zlocm_dnn_sys::miopenBackendDescriptorType_t::MIOPEN_BACKEND_VARIANT_PACK_DESCRIPTOR)?;
    vp.set(MIOPEN_ATTR_VARIANT_PACK_UNIQUE_IDS, MIOPEN_TYPE_INT64, ids)?;
    vp.set(MIOPEN_ATTR_VARIANT_PACK_DATA_POINTERS, MIOPEN_TYPE_VOID_PTR, ptrs)?;
    vp.set(MIOPEN_ATTR_VARIANT_PACK_WORKSPACE, MIOPEN_TYPE_VOID_PTR, &[ws])?;
    vp.finalize()?;
    call!(f.cudnnBackendExecute(h, plan.plan.0, vp.0))
}
