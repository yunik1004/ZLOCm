//! zlocm's hipSPARSELt on this machine's cuSPARSELt: the library queries, matrix, matmul and algorithm descriptors
//! with their attributes, pruning (tile and strip) and its check, compression, and structured-sparse matmuls with
//! every activation, bias, alpha vector scaling, split-K, search and batches, against products and activations
//! (rocSPARSELt's definitions) computed on the CPU. Each test that needs the GPU returns early, passing, when there
//! is no CUDA device or no cuSPARSELt.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::os::unix::process::ExitStatusExt;
use std::ptr::{null, null_mut};
use zlocm_cuda::{CUDA_SUCCESS, driver};
use zlocm_sparse_sys::hipDataType::*;
use zlocm_sparse_sys::hipsparseLtComputetype_t::*;
use zlocm_sparse_sys::hipsparseLtMatDescAttribute_t::*;
use zlocm_sparse_sys::hipsparseLtMatmulAlg_t::*;
use zlocm_sparse_sys::hipsparseLtMatmulAlgAttribute_t::*;
use zlocm_sparse_sys::hipsparseLtMatmulDescAttribute_t::*;
use zlocm_sparse_sys::hipsparseLtPruneAlg_t::*;
use zlocm_sparse_sys::hipsparseLtSparsity_t::*;
use zlocm_sparse_sys::hipsparseLtSplitKMode_t::*;
use zlocm_sparse_sys::hipsparseOperation_t::*;
use zlocm_sparse_sys::hipsparseOrder_t::*;
use zlocm_sparse_sys::hipsparseStatus_t::*;
use zlocm_sparse_sys::{
    hipStream_t, hipsparseLtHandle_t, hipsparseLtMatDescriptor_t, hipsparseLtMatmulAlgSelection_t,
    hipsparseLtMatmulDescriptor_t, hipsparseLtMatmulPlan_t,
};
use zlocm_sparselt::hipsparselt::*;

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/num.rs"]
mod num;

use cuda::*;
use num::*;

macro_rules! ok {
    ($e:expr) => {
        assert_eq!(unsafe { $e }, HIPSPARSE_STATUS_SUCCESS, "{}", stringify!($e))
    };
}

/// A hipSPARSELt structure (11024 bytes) at the 16-byte alignment cuSPARSELt's own structures have.
#[repr(C, align(16))]
#[derive(Default)]
struct Al<T>(T);

type Handle = Box<Al<hipsparseLtHandle_t>>;
type Mat = Box<Al<hipsparseLtMatDescriptor_t>>;
type Desc = Box<Al<hipsparseLtMatmulDescriptor_t>>;
type Sel = Box<Al<hipsparseLtMatmulAlgSelection_t>>;
type Plan = Box<Al<hipsparseLtMatmulPlan_t>>;

/// A hipSPARSELt handle with the device's primary context current, or `None` (and the reason printed) without a
/// device or cuSPARSELt.
fn setup() -> Option<Handle> {
    if !context() {
        return None;
    }
    let mut h = Handle::default();
    match unsafe { hipsparseLtInit(&mut h.0) } {
        HIPSPARSE_STATUS_SUCCESS => Some(h),
        s => {
            eprintln!("no cuSPARSELt (status {s}): skipped");
            None
        }
    }
}

fn destroy(h: Handle) {
    ok!(hipsparseLtDestroy(&h.0));
}

/// `n` bytes of the device memory `p` once the context's work is done; `p` stays allocated.
fn fetch(p: u64, n: usize) -> Vec<u8> {
    let d = driver().unwrap();
    let mut out = vec![0u8; n];
    unsafe {
        assert_eq!((d.cuCtxSynchronize)(), CUDA_SUCCESS);
        assert_eq!((d.cuMemcpy)(out.as_mut_ptr() as u64, p, n), CUDA_SUCCESS);
    }
    out
}

/// Sets the matrix descriptor attribute `attr` to `v`.
fn set_mat<T>(h: &Handle, m: &mut Mat, attr: u32, v: T) {
    ok!(hipsparseLtMatDescSetAttribute(&h.0, &mut m.0, attr, (&raw const v).cast(), size_of::<T>()));
}

fn get_mat<T: Default>(h: &Handle, m: &Mat, attr: u32) -> T {
    let mut v = T::default();
    ok!(hipsparseLtMatDescGetAttribute(&h.0, &m.0, attr, (&raw mut v).cast(), size_of::<T>()));
    v
}

fn set_desc_status<T>(h: &Handle, d: &mut Desc, attr: u32, v: T) -> u32 {
    unsafe { hipsparseLtMatmulDescSetAttribute(&h.0, &mut d.0, attr, (&raw const v).cast(), size_of::<T>()) }
}

/// Sets the matmul descriptor attribute `attr` to `v` and reads it back.
fn set_desc<T: Default + PartialEq + std::fmt::Debug + Copy>(h: &Handle, d: &mut Desc, attr: u32, v: T) {
    assert_eq!(set_desc_status(h, d, attr, v), HIPSPARSE_STATUS_SUCCESS, "set matmul attribute {attr}");
    assert_eq!(get_desc::<T>(h, d, attr), v, "matmul attribute {attr}");
}

fn get_desc<T: Default>(h: &Handle, d: &Desc, attr: u32) -> T {
    let mut v = T::default();
    ok!(hipsparseLtMatmulDescGetAttribute(&h.0, &d.0, attr, (&raw mut v).cast(), size_of::<T>()));
    v
}

fn set_alg<T>(h: &Handle, s: &mut Sel, attr: u32, v: T) {
    ok!(hipsparseLtMatmulAlgSetAttribute(&h.0, &mut s.0, attr, (&raw const v).cast(), size_of::<T>()));
}

fn get_alg<T: Default>(h: &Handle, s: &Sel, attr: u32) -> T {
    let mut v = T::default();
    ok!(hipsparseLtMatmulAlgGetAttribute(&h.0, &s.0, attr, (&raw mut v).cast(), size_of::<T>()));
    v
}

/// The element types of the tests.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Ty {
    F16,
    Bf16,
    I8,
    I32,
    F32,
}

use Ty::*;

impl Ty {
    fn hip(self) -> u32 {
        match self {
            F16 => HIP_R_16F,
            Bf16 => HIP_R_16BF,
            I8 => HIP_R_8I,
            I32 => HIP_R_32I,
            F32 => HIP_R_32F,
        }
    }

    fn size(self) -> usize {
        match self {
            I8 => 1,
            F16 | Bf16 => 2,
            I32 | F32 => 4,
        }
    }

    fn int(self) -> bool {
        matches!(self, I8 | I32)
    }

    /// `v` in this type's bytes; every value is exact in it.
    fn encode(self, v: &[f64]) -> Vec<u8> {
        v.iter()
            .flat_map(|&x| match self {
                F16 => half(x as f32).to_le_bytes().to_vec(),
                Bf16 => bf16(x as f32).to_le_bytes().to_vec(),
                I8 => vec![x as i8 as u8],
                I32 => (x as i32).to_le_bytes().to_vec(),
                F32 => (x as f32).to_le_bytes().to_vec(),
            })
            .collect()
    }

    fn decode(self, b: &[u8]) -> Vec<f64> {
        b.chunks(self.size())
            .map(|c| match self {
                F16 => from_f16(u16::from_le_bytes([c[0], c[1]])) as f64,
                Bf16 => from_bf16(u16::from_le_bytes([c[0], c[1]])) as f64,
                I8 => c[0] as i8 as f64,
                I32 => i32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f64,
                F32 => f32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f64,
            })
            .collect()
    }

    /// What D of this type holds for the exact result `x`: integers rounded to nearest even and saturated.
    fn store(self, x: f64) -> f64 {
        match self {
            I8 => x.round_ties_even().clamp(-128.0, 127.0),
            I32 => x.round_ties_even(),
            _ => x,
        }
    }

    /// How far D of this type may be from the exact result `want`.
    fn tolerance(self, want: f64) -> f64 {
        match self {
            I8 | I32 => 0.0,
            F16 => 2e-3 * want.abs().max(1.0),
            Bf16 => 1e-2 * want.abs().max(1.0),
            F32 => 1e-5 * want.abs().max(1.0),
        }
    }
}

/// A matmul's activation with its parameters.
#[derive(Clone, Copy, Debug)]
enum Act {
    None,
    Relu { upper: f32, threshold: f32 },
    Gelu(f32),
    Abs,
    Leaky(f32),
    Sigmoid,
    Tanh(f32, f32),
}

impl Act {
    /// rocSPARSELt's definition (`clients/include/spmm/testing_spmm.hpp`), on the exact value `x`.
    fn apply(self, x: f64) -> f64 {
        match self {
            Act::None => x,
            Act::Relu { upper, threshold } => {
                if x > threshold as f64 {
                    x.min(upper as f64)
                } else {
                    0f64.min(upper as f64)
                }
            }
            Act::Gelu(scale) => {
                let (k0, k1) = (0.7978845608028654, 0.044715);
                0.5 * x * (1.0 + (k0 * x * (1.0 + k1 * x * x)).tanh()) * scale as f64
            }
            Act::Abs => x.abs(),
            Act::Leaky(alpha) => {
                if x > 0.0 {
                    x
                } else {
                    x * alpha as f64
                }
            }
            Act::Sigmoid => 1.0 / (1.0 + (-x).exp()),
            Act::Tanh(a, b) => (x * a as f64).tanh() * b as f64,
        }
    }

    /// Whether the result is a transcendental function cuSPARSELt or zlocm may round differently from the CPU.
    fn smooth(self) -> bool {
        matches!(self, Act::Gelu(_) | Act::Sigmoid | Act::Tanh(..))
    }

    /// Sets the activation on `d` as hipSPARSELt's clients do, reading each attribute back.
    fn set(self, h: &Handle, d: &mut Desc) {
        let on = 1 as c_int;
        match self {
            Act::None => {}
            Act::Relu { upper, threshold } => {
                set_desc(h, d, HIPSPARSELT_MATMUL_ACTIVATION_RELU_UPPERBOUND, upper);
                set_desc(h, d, HIPSPARSELT_MATMUL_ACTIVATION_RELU_THRESHOLD, threshold);
                set_desc(h, d, HIPSPARSELT_MATMUL_ACTIVATION_RELU, on);
            }
            Act::Gelu(scale) => {
                set_desc(h, d, HIPSPARSELT_MATMUL_ACTIVATION_GELU, on);
                if scale != 1.0 {
                    set_desc(h, d, HIPSPARSELT_MATMUL_ACTIVATION_GELU_SCALING, scale);
                }
            }
            Act::Abs => set_desc(h, d, HIPSPARSELT_MATMUL_ACTIVATION_ABS, on),
            Act::Leaky(alpha) => {
                set_desc(h, d, HIPSPARSELT_MATMUL_ACTIVATION_LEAKYRELU, on);
                set_desc(h, d, HIPSPARSELT_MATMUL_ACTIVATION_LEAKYRELU_ALPHA, alpha);
            }
            Act::Sigmoid => set_desc(h, d, HIPSPARSELT_MATMUL_ACTIVATION_SIGMOID, on),
            Act::Tanh(a, b) => {
                set_desc(h, d, HIPSPARSELT_MATMUL_ACTIVATION_TANH, on);
                set_desc(h, d, HIPSPARSELT_MATMUL_ACTIVATION_TANH_ALPHA, a);
                set_desc(h, d, HIPSPARSELT_MATMUL_ACTIVATION_TANH_BETA, b);
            }
        }
    }
}

/// A dense matrix's shape: `rows` x `cols`, packed in `row_major` or column-major order.
#[derive(Clone, Copy)]
struct Shape {
    rows: usize,
    cols: usize,
    row_major: bool,
}

impl Shape {
    fn new(rows: usize, cols: usize, row_major: bool) -> Self {
        Shape { rows, cols, row_major }
    }

    fn ld(self) -> usize {
        if self.row_major { self.cols } else { self.rows }
    }

    fn at(self, r: usize, c: usize) -> usize {
        if self.row_major { r * self.cols + c } else { c * self.rows + r }
    }

    fn len(self) -> usize {
        self.rows * self.cols
    }

    fn order(self) -> u32 {
        if self.row_major { HIPSPARSE_ORDER_ROW } else { HIPSPARSE_ORDER_COL }
    }
}

/// One structured-sparse matmul `D = act(alpha op(A) op(B) + beta C + bias)` and how to run it.
#[derive(Clone, Debug)]
struct Case {
    ab: Ty,
    cd: Ty,
    compute: u32,
    trans_a: bool,
    trans_b: bool,
    row_major: bool,
    m: usize,
    n: usize,
    k: usize,
    batches: usize,
    alpha: f32,
    beta: f32,
    act: Act,
    /// An activation set before `act`, which replaces it.
    before: Act,
    bias: bool,
    alpha_vector: bool,
    /// Split-K: the number of splits, hipSPARSELt's mode, the number of buffers.
    split_k: Option<(c_int, u32, c_int)>,
    search: bool,
    prune: u32,
    /// The descriptor-based functions (`Prune2`, `PruneCheck2`, `CompressedSize2`, `Compress2`).
    v2: bool,
    stream: bool,
}

impl Case {
    fn new(ab: Ty, cd: Ty, compute: u32) -> Self {
        Case {
            ab,
            cd,
            compute,
            trans_a: false,
            trans_b: false,
            row_major: false,
            m: 32,
            n: 32,
            k: 64,
            batches: 1,
            alpha: 1.0,
            beta: 0.5,
            act: Act::None,
            before: Act::None,
            bias: false,
            alpha_vector: false,
            split_k: None,
            search: false,
            prune: HIPSPARSELT_PRUNE_SPMMA_STRIP,
            v2: false,
            stream: false,
        }
    }

    fn op(t: bool) -> u32 {
        if t { HIPSPARSE_OPERATION_TRANSPOSE } else { HIPSPARSE_OPERATION_NON_TRANSPOSE }
    }

    /// The bias type hipSPARSELt gives the matmul: A's for 16-bit floats, f32 otherwise.
    fn bias_ty(&self) -> Ty {
        if matches!(self.ab, F16 | Bf16) { self.ab } else { F32 }
    }
}

fn dense(h: &Handle, s: Shape, ty: Ty) -> Mat {
    let mut m = Mat::default();
    ok!(hipsparseLtDenseDescriptorInit(
        &h.0,
        &mut m.0,
        s.rows as i64,
        s.cols as i64,
        s.ld() as i64,
        16,
        ty.hip(),
        s.order()
    ));
    m
}

fn structured(h: &Handle, s: Shape, ty: Ty) -> Mat {
    let mut m = Mat::default();
    ok!(hipsparseLtStructuredDescriptorInit(
        &h.0,
        &mut m.0,
        s.rows as i64,
        s.cols as i64,
        s.ld() as i64,
        16,
        ty.hip(),
        s.order(),
        HIPSPARSELT_SPARSITY_50_PERCENT
    ));
    m
}

/// Checks that `pruned` is `orig` with half of each group of 4 along K of op(A) zeroed: the two largest magnitudes
/// kept by strip pruning; two per row and column of each 4x4 tile by tile pruning.
fn check_pruned(c: &Case, a: Shape, orig: &[f64], pruned: &[f64]) {
    let opa =
        |v: &[f64], b: usize, i: usize, p: usize| v[b * a.len() + if c.trans_a { a.at(p, i) } else { a.at(i, p) }];
    for b in 0..c.batches {
        for i in 0..c.m {
            for g in 0..c.k / 4 {
                let o: Vec<f64> = (0..4).map(|q| opa(orig, b, i, 4 * g + q)).collect();
                let p: Vec<f64> = (0..4).map(|q| opa(pruned, b, i, 4 * g + q)).collect();
                for q in 0..4 {
                    assert!(p[q] == 0.0 || p[q] == o[q], "pruned A keeps A's values");
                }
                assert_eq!(p.iter().filter(|&&x| x != 0.0).count(), 2, "row {i} group {g}: {o:?} -> {p:?}");
                if c.prune == HIPSPARSELT_PRUNE_SPMMA_STRIP {
                    let mut kept: Vec<f64> = p.iter().filter(|&&x| x != 0.0).map(|x| x.abs()).collect();
                    let mut big: Vec<f64> = o.iter().map(|x| x.abs()).collect();
                    big.sort_by(|x, y| y.total_cmp(x));
                    kept.sort_by(|x, y| y.total_cmp(x));
                    assert_eq!(kept, big[..2], "strip pruning keeps the two largest of {o:?}");
                }
            }
        }
        if c.prune == HIPSPARSELT_PRUNE_SPMMA_TILE {
            for i0 in (0..c.m).step_by(4) {
                for g in 0..c.k / 4 {
                    for q in 0..4 {
                        let col = (0..4).filter(|&r| opa(pruned, b, i0 + r, 4 * g + q) != 0.0).count();
                        assert_eq!(col, 2, "tile pruning keeps two per tile column");
                    }
                }
            }
        }
    }
}

/// Device memory holding `v` as `ty` (at least one element's storage).
fn upload_as(ty: Ty, v: &[f64]) -> u64 {
    upload(&ty.encode(v))
}

/// Runs `c` through hipSPARSELt and returns D and the CPU's D.
fn run(h: &Handle, c: &Case) -> (Vec<f64>, Vec<f64>) {
    let d = driver().unwrap();
    let (m, n, k, nb) = (c.m, c.n, c.k, c.batches);
    let sa = if c.trans_a { Shape::new(k, m, c.row_major) } else { Shape::new(m, k, c.row_major) };
    let sb = if c.trans_b { Shape::new(n, k, c.row_major) } else { Shape::new(k, n, c.row_major) };
    let sc = Shape::new(m, n, c.row_major);
    let int = c.ab.int();

    // op(A): each group of 4 along K holds the magnitudes 1..4 in some order, with random signs.
    let mut a = vec![0.0; nb * sa.len()];
    let rnd = xorshift(nb * m * k, 7);
    for b in 0..nb {
        for i in 0..m {
            for g in 0..k / 4 {
                let r = rnd[(b * m + i) * (k / 4) + g];
                let mut mag = [1.0, 2.0, 3.0, 4.0];
                for q in (1..4).rev() {
                    mag.swap(q, (r >> (4 * q)) as usize % (q + 1));
                }
                for (q, &v) in mag.iter().enumerate() {
                    let s = if r >> (16 + q) & 1 == 1 { -v } else { v };
                    let p = 4 * g + q;
                    let at = if c.trans_a { sa.at(p, i) } else { sa.at(i, p) };
                    a[b * sa.len() + at] = if int { s } else { s / 4.0 };
                }
            }
        }
    }
    let scale = if int { 1.0 } else { 0.5 };
    let bv: Vec<f64> = xorshift(nb * sb.len(), 11).iter().map(|&r| ((r % 5) as f64 - 2.0) * scale).collect();
    let bv: Vec<f64> = if int { bv.iter().map(|x| x.clamp(-1.0, 1.0)).collect() } else { bv };
    let cscale = if int { 1.0 } else { 0.25 };
    let cv: Vec<f64> = xorshift(nb * sc.len(), 13).iter().map(|&r| ((r % 9) as f64 - 4.0) * cscale).collect();
    let bias: Vec<f64> = xorshift(nb * m, 17).iter().map(|&r| ((r % 7) as f64 - 3.0) * cscale).collect();
    let alpha_vec: Vec<f32> = xorshift(m, 19).iter().map(|&r| [0.5, 1.0, 1.5, 2.0][r as usize % 4]).collect();

    let (da, dp, db) = (upload_as(c.ab, &a), upload_as(c.ab, &vec![0.0; a.len()]), upload_as(c.ab, &bv));
    let (dc, dd) = (upload_as(c.cd, &cv), upload_as(c.cd, &vec![0.0; nb * sc.len()]));
    let dbias = upload_as(c.bias_ty(), &bias);
    let dalpha = upload(&alpha_vec);
    let valid = upload(&[-1 as c_int]);

    let mut stream = null_mut();
    if c.stream {
        assert_eq!(unsafe { (d.cuStreamCreate)(&mut stream, 0) }, CUDA_SUCCESS);
    }
    let hs = stream as hipStream_t;

    let mut ma = structured(h, sa, c.ab);
    let (mut mb, mut mc, mut md) = (dense(h, sb, c.ab), dense(h, sc, c.cd), dense(h, sc, c.cd));
    if nb > 1 {
        for (mat, len) in [(&mut ma, sa.len()), (&mut mb, sb.len()), (&mut mc, sc.len()), (&mut md, sc.len())] {
            set_mat(h, mat, HIPSPARSELT_MAT_NUM_BATCHES, nb as c_int);
            set_mat(h, mat, HIPSPARSELT_MAT_BATCH_STRIDE, len as i64);
            assert_eq!(get_mat::<c_int>(h, mat, HIPSPARSELT_MAT_NUM_BATCHES), nb as c_int);
            assert_eq!(get_mat::<i64>(h, mat, HIPSPARSELT_MAT_BATCH_STRIDE), len as i64);
        }
    }
    let (opa, opb) = (Case::op(c.trans_a), Case::op(c.trans_b));
    let mut desc = Desc::default();
    ok!(hipsparseLtMatmulDescriptorInit(&h.0, &mut desc.0, opa, opb, &ma.0, &mb.0, &mc.0, &md.0, c.compute));
    c.before.set(h, &mut desc);
    c.act.set(h, &mut desc);
    if c.bias {
        set_desc(h, &mut desc, HIPSPARSELT_MATMUL_BIAS_POINTER, dbias as *mut c_void);
        set_desc(h, &mut desc, HIPSPARSELT_MATMUL_BIAS_STRIDE, if nb > 1 { m as i64 } else { 0 });
        set_desc(h, &mut desc, HIPSPARSELT_MATMUL_BIAS_TYPE, c.bias_ty().hip());
    }
    if c.alpha_vector {
        set_desc(h, &mut desc, HIPSPARSELT_MATMUL_ALPHA_VECTOR_SCALING, 1 as c_int);
    }
    // cuSPARSELt keeps the sparse matrix's pointer but fails reading it back (INTERNAL_ERROR).
    let sparse = dp as *mut c_void;
    assert_eq!(set_desc_status(h, &mut desc, HIPSPARSELT_MATMUL_SPARSE_MAT_POINTER, sparse), HIPSPARSE_STATUS_SUCCESS);

    let mut sel = Sel::default();
    ok!(hipsparseLtMatmulAlgSelectionInit(&h.0, &mut sel.0, &desc.0, HIPSPARSELT_MATMUL_ALG_DEFAULT));
    if let Some((splits, mode, buffers)) = c.split_k {
        set_alg(h, &mut sel, HIPSPARSELT_MATMUL_SPLIT_K, splits);
        set_alg(h, &mut sel, HIPSPARSELT_MATMUL_SPLIT_K_MODE, mode);
        set_alg(h, &mut sel, HIPSPARSELT_MATMUL_SPLIT_K_BUFFERS, buffers);
        assert_eq!(get_alg::<c_int>(h, &sel, HIPSPARSELT_MATMUL_SPLIT_K), splits);
        assert_eq!(get_alg::<u32>(h, &sel, HIPSPARSELT_MATMUL_SPLIT_K_MODE), mode);
        assert_eq!(get_alg::<c_int>(h, &sel, HIPSPARSELT_MATMUL_SPLIT_K_BUFFERS), buffers);
    }
    if c.search {
        set_alg(h, &mut sel, HIPSPARSELT_MATMUL_SEARCH_ITERATIONS, 2 as c_int);
    }
    let mut plan = Plan::default();
    ok!(hipsparseLtMatmulPlanInit(&h.0, &mut plan.0, &desc.0, &sel.0));
    let mut ws_size = usize::MAX;
    ok!(hipsparseLtMatmulGetWorkspace(&h.0, &plan.0, &mut ws_size));
    assert!(ws_size < 1 << 30, "workspace size {ws_size}");
    let ws = upload(&vec![0u8; ws_size.max(1)]);

    // Prune, check, compress.
    let (pa, pp) = (da as *const c_void, dp as *mut c_void);
    let vp = valid as *mut c_int;
    let check = |p: u64| -> c_int {
        if c.v2 {
            ok!(hipsparseLtSpMMAPruneCheck2(&h.0, &ma.0, 1, opa, p as *const c_void, vp, hs));
        } else {
            ok!(hipsparseLtSpMMAPruneCheck(&h.0, &desc.0, p as *const c_void, vp, hs));
        }
        let v = fetch(valid, 4);
        c_int::from_le_bytes([v[0], v[1], v[2], v[3]])
    };
    assert_ne!(check(da), 0, "the dense A is not 2:4 sparse");
    if c.v2 {
        ok!(hipsparseLtSpMMAPrune2(&h.0, &ma.0, 1, opa, pa, pp, c.prune, hs));
    } else {
        ok!(hipsparseLtSpMMAPrune(&h.0, &desc.0, pa, pp, c.prune, hs));
    }
    assert_eq!(check(dp), 0, "the pruned A is 2:4 sparse");
    let pruned = c.ab.decode(&fetch(dp, a.len() * c.ab.size()));
    check_pruned(c, sa, &a, &pruned);

    let (mut size, mut buf_size) = (0usize, usize::MAX);
    if c.v2 {
        ok!(hipsparseLtSpMMACompressedSize2(&h.0, &ma.0, &mut size, &mut buf_size));
    } else {
        ok!(hipsparseLtSpMMACompressedSize(&h.0, &plan.0, &mut size, &mut buf_size));
    }
    assert!(size >= a.len() * c.ab.size() / 2, "compressed size {size} of {} bytes", a.len() * c.ab.size());
    let (dcomp, dbuf) = (upload(&vec![0u8; size]), upload(&vec![0u8; buf_size.max(1)]));
    let (pcomp, pbuf) = (dcomp as *mut c_void, dbuf as *mut c_void);
    if c.v2 {
        ok!(hipsparseLtSpMMACompress2(&h.0, &ma.0, 1, opa, pp, pcomp, pbuf, hs));
    } else {
        ok!(hipsparseLtSpMMACompress(&h.0, &plan.0, pp, pcomp, pbuf, hs));
    }

    // Multiply.
    let alpha = if c.alpha_vector { dalpha as *const c_void } else { (&raw const c.alpha).cast() };
    let beta = (&raw const c.beta).cast::<c_void>();
    let mut streams = [hs];
    let (sp, ns) = if c.stream { (streams.as_mut_ptr(), 1) } else { (null_mut(), 0) };
    let (pb, pc, pd, pws) = (db as *const c_void, dc as *const c_void, dd as *mut c_void, ws as *mut c_void);
    if c.search {
        ok!(hipsparseLtMatmulSearch(&h.0, &mut plan.0, alpha, pcomp, pb, beta, pc, pd, pws, sp, ns));
        assert!(get_alg::<c_int>(h, &sel, HIPSPARSELT_MATMUL_ALG_CONFIG_ID) >= 0);
    } else {
        ok!(hipsparseLtMatmul(&h.0, &plan.0, alpha, pcomp, pb, beta, pc, pd, pws, sp, ns));
    }
    if c.stream {
        assert_eq!(unsafe { (d.cuStreamSynchronize)(stream) }, CUDA_SUCCESS);
    }
    let got = c.cd.decode(&fetch(dd, nb * sc.len() * c.cd.size()));

    // The CPU's D.
    let mut want = vec![0.0; got.len()];
    for b in 0..nb {
        for i in 0..m {
            for j in 0..n {
                let acc: f64 = (0..k)
                    .map(|p| {
                        let x = pruned[b * sa.len() + if c.trans_a { sa.at(p, i) } else { sa.at(i, p) }];
                        let y = bv[b * sb.len() + if c.trans_b { sb.at(j, p) } else { sb.at(p, j) }];
                        x * y
                    })
                    .sum();
                let alpha = if c.alpha_vector { alpha_vec[i] as f64 } else { c.alpha as f64 };
                let at = b * sc.len() + sc.at(i, j);
                let mut v = alpha * acc + c.beta as f64 * cv[at];
                if c.bias {
                    v += bias[b * m + i];
                }
                want[at] = c.cd.store(c.act.apply(v));
            }
        }
    }

    ok!(hipsparseLtMatmulPlanDestroy(&plan.0));
    for mat in [&ma, &mb, &mc, &md] {
        ok!(hipsparseLtMatDescriptorDestroy(&mat.0));
    }
    if c.stream {
        assert_eq!(unsafe { (d.cuStreamDestroy_v2)(stream) }, CUDA_SUCCESS);
    }
    for p in [da, dp, db, dc, dd, dbias, dalpha, valid, ws, dcomp, dbuf] {
        free(p);
    }
    (got, want)
}

/// Runs `c` and compares D with the CPU's.
fn check(h: &Handle, c: &Case) {
    let (got, want) = run(h, c);
    let mut bad = 0;
    for (i, (&g, &w)) in got.iter().zip(&want).enumerate() {
        let tol = c.cd.tolerance(w) + if c.cd.int() && c.act.smooth() { 1.0 } else { 0.0 };
        if (g - w).abs() > tol {
            if bad < 5 {
                eprintln!("D[{i}] = {g}, want {w}");
            }
            bad += 1;
        }
    }
    assert_eq!(bad, 0, "{bad} of {} elements differ: {c:?}", got.len());
}

/// The activations of 16-bit float matmuls (cuSPARSELt's GELU is only for 8-bit integers), each with parameters
/// other than their defaults where it has them.
fn activations() -> [Act; 7] {
    [
        Act::None,
        Act::Relu { upper: f32::INFINITY, threshold: 0.0 },
        Act::Relu { upper: 2.5, threshold: 0.5 },
        Act::Abs,
        Act::Leaky(0.25),
        Act::Sigmoid,
        Act::Tanh(0.5, 2.0),
    ]
}

#[test]
fn library_queries() {
    hipsparseLtInitialize();
    let (mut v, mut p) = (0, -1);
    let Some(h) = setup() else {
        // The queries that need no handle still answer.
        ok!(hipsparseLtGetProperty(0, &mut p));
        assert_eq!(p, 0);
        return;
    };
    ok!(hipsparseLtGetVersion(&h.0, &mut v));
    assert_eq!(v, 206);
    for (prop, want) in [(0, 0), (1, 2), (2, 6)] {
        ok!(hipsparseLtGetProperty(prop, &mut p));
        assert_eq!(p, want, "property {prop}");
    }
    assert_eq!(unsafe { hipsparseLtGetProperty(3, &mut p) }, HIPSPARSE_STATUS_INVALID_VALUE);
    assert_eq!(unsafe { hipsparseLtGetProperty(0, null_mut()) }, HIPSPARSE_STATUS_INVALID_VALUE);
    assert_eq!(unsafe { hipsparseLtGetVersion(null(), &mut v) }, HIPSPARSE_STATUS_INVALID_VALUE);
    assert_eq!(unsafe { hipsparseLtGetVersion(&h.0, null_mut()) }, HIPSPARSE_STATUS_INVALID_VALUE);

    let mut rev = [0x55 as c_char; 128];
    ok!(hipsparseLtGetGitRevision(h.0, rev.as_mut_ptr()));
    let rev = unsafe { CStr::from_ptr(rev.as_ptr()) }.to_str().unwrap();
    assert!(!rev.is_empty() && rev.chars().all(|c| c.is_ascii_hexdigit()), "revision {rev:?}");
    assert_eq!(unsafe { hipsparseLtGetGitRevision(h.0, null_mut()) }, HIPSPARSE_STATUS_INVALID_VALUE);

    unsafe extern "C" {
        fn free(p: *mut c_void);
    }
    let mut name: *mut c_char = null_mut();
    ok!(hipsparseLtGetArchName(&mut name));
    assert!(!name.is_null());
    let arch = unsafe { CStr::from_ptr(name) }.to_str().unwrap().to_owned();
    unsafe { free(name.cast()) };
    let want = std::env::var("ZLOCM_ARCH").ok().filter(|a| !a.is_empty()).unwrap_or_else(|| "gfx950".into());
    assert_eq!(arch, want);
    assert_eq!(unsafe { hipsparseLtGetArchName(null_mut()) }, HIPSPARSE_STATUS_INVALID_VALUE);

    // A second handle beside the first.
    let mut h2 = Handle::default();
    ok!(hipsparseLtInit(&mut h2.0));
    destroy(h2);
    destroy(h);
}

#[test]
fn matrix_descriptors_and_batches() {
    let Some(h) = setup() else { return };
    for ty in [F16, Bf16, I8, F32] {
        for row_major in [false, true] {
            let s = Shape::new(32, 64, row_major);
            for mut mat in [dense(&h, s, ty), structured(&h, s, ty)] {
                assert_eq!(get_mat::<c_int>(&h, &mat, HIPSPARSELT_MAT_NUM_BATCHES), 1);
                set_mat(&h, &mut mat, HIPSPARSELT_MAT_NUM_BATCHES, 3 as c_int);
                set_mat(&h, &mut mat, HIPSPARSELT_MAT_BATCH_STRIDE, 4096i64);
                assert_eq!(get_mat::<c_int>(&h, &mat, HIPSPARSELT_MAT_NUM_BATCHES), 3);
                assert_eq!(get_mat::<i64>(&h, &mat, HIPSPARSELT_MAT_BATCH_STRIDE), 4096);
                ok!(hipsparseLtMatDescriptorDestroy(&mat.0));
            }
        }
    }
    // AMD's FNUZ 8-bit floats have no NVIDIA counterpart.
    let mut mat = Mat::default();
    for ty in [HIP_R_8F_E4M3_FNUZ, HIP_R_8F_E5M2_FNUZ] {
        let s = unsafe { hipsparseLtDenseDescriptorInit(&h.0, &mut mat.0, 32, 32, 32, 16, ty, HIPSPARSE_ORDER_COL) };
        assert_eq!(s, HIPSPARSE_STATUS_NOT_SUPPORTED);
    }
    destroy(h);
}

#[test]
fn matmul_descriptor_and_algorithm_attributes() {
    let Some(h) = setup() else { return };
    let (sa, sb, sc) = (Shape::new(32, 64, false), Shape::new(64, 32, false), Shape::new(32, 32, false));
    let ma = structured(&h, sa, F16);
    let (mb, mc) = (dense(&h, sb, F16), dense(&h, sc, F16));
    let nt = HIPSPARSE_OPERATION_NON_TRANSPOSE;

    // A descriptor zlocm never initialized, and a compute type hipSPARSELt lacks.
    let mut desc = Desc::default();
    let blank = Mat::default();
    let s = unsafe {
        hipsparseLtMatmulDescriptorInit(
            &h.0,
            &mut desc.0,
            nt,
            nt,
            &blank.0,
            &mb.0,
            &mc.0,
            &mc.0,
            HIPSPARSELT_COMPUTE_32F,
        )
    };
    assert_eq!(s, HIPSPARSE_STATUS_INVALID_VALUE);
    let s = unsafe { hipsparseLtMatmulDescriptorInit(&h.0, &mut desc.0, nt, nt, &ma.0, &mb.0, &mc.0, &mc.0, 99) };
    assert_eq!(s, HIPSPARSE_STATUS_INVALID_VALUE);
    assert_eq!(
        set_desc_status(&h, &mut desc, HIPSPARSELT_MATMUL_ACTIVATION_RELU, 1 as c_int),
        HIPSPARSE_STATUS_INVALID_VALUE
    );

    ok!(hipsparseLtMatmulDescriptorInit(
        &h.0,
        &mut desc.0,
        nt,
        nt,
        &ma.0,
        &mb.0,
        &mc.0,
        &mc.0,
        HIPSPARSELT_COMPUTE_32F
    ));
    // Defaults.
    for attr in [
        HIPSPARSELT_MATMUL_ACTIVATION_RELU,
        HIPSPARSELT_MATMUL_ACTIVATION_GELU,
        HIPSPARSELT_MATMUL_ACTIVATION_ABS,
        HIPSPARSELT_MATMUL_ACTIVATION_LEAKYRELU,
        HIPSPARSELT_MATMUL_ACTIVATION_SIGMOID,
        HIPSPARSELT_MATMUL_ACTIVATION_TANH,
        HIPSPARSELT_MATMUL_ALPHA_VECTOR_SCALING,
    ] {
        assert_eq!(get_desc::<c_int>(&h, &desc, attr), 0, "attribute {attr}");
    }
    assert_eq!(get_desc::<f32>(&h, &desc, HIPSPARSELT_MATMUL_ACTIVATION_RELU_UPPERBOUND), f32::INFINITY);
    assert_eq!(get_desc::<f32>(&h, &desc, HIPSPARSELT_MATMUL_ACTIVATION_RELU_THRESHOLD), 0.0);
    assert_eq!(get_desc::<u32>(&h, &desc, HIPSPARSELT_MATMUL_BIAS_TYPE), HIP_R_16F);
    assert_eq!(get_desc::<*mut c_void>(&h, &desc, HIPSPARSELT_MATMUL_BIAS_POINTER), null_mut());

    // Each activation switch turns the others off.
    let acts = [
        HIPSPARSELT_MATMUL_ACTIVATION_RELU,
        HIPSPARSELT_MATMUL_ACTIVATION_ABS,
        HIPSPARSELT_MATMUL_ACTIVATION_LEAKYRELU,
        HIPSPARSELT_MATMUL_ACTIVATION_SIGMOID,
        HIPSPARSELT_MATMUL_ACTIVATION_TANH,
    ];
    for &on in &acts {
        set_desc(&h, &mut desc, on, 1 as c_int);
        for &other in &acts {
            assert_eq!(get_desc::<c_int>(&h, &desc, other), c_int::from(other == on), "{other} after {on}");
        }
    }
    set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_ACTIVATION_TANH, 0 as c_int);
    for &a in &acts {
        assert_eq!(get_desc::<c_int>(&h, &desc, a), 0);
    }
    // cuSPARSELt's GELU is only for 8-bit integers: refused, leaving the activation as it was.
    set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_ACTIVATION_ABS, 1 as c_int);
    for (attr, v) in
        [(HIPSPARSELT_MATMUL_ACTIVATION_GELU, 1), (HIPSPARSELT_MATMUL_ACTIVATION_GELU_SCALING, 0.5f32.to_bits())]
    {
        assert_ne!(set_desc_status(&h, &mut desc, attr, v), HIPSPARSE_STATUS_SUCCESS);
        assert_eq!(get_desc::<c_int>(&h, &desc, HIPSPARSELT_MATMUL_ACTIVATION_GELU), 0);
        assert_eq!(get_desc::<c_int>(&h, &desc, HIPSPARSELT_MATMUL_ACTIVATION_ABS), 1);
    }
    set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_ACTIVATION_ABS, 0 as c_int);
    set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_ACTIVATION_RELU_UPPERBOUND, 6.0f32);
    set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_ACTIVATION_RELU_THRESHOLD, 0.25f32);
    set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_ACTIVATION_LEAKYRELU_ALPHA, 0.125f32);
    set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_ACTIVATION_TANH_ALPHA, 0.5f32);
    set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_ACTIVATION_TANH_BETA, 1.5f32);

    let (dbias, dsparse) = (upload(&[0u16; 64]), upload(&[0u16; 32 * 64]));
    set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_BIAS_POINTER, dbias as *mut c_void);
    set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_BIAS_STRIDE, 32i64);
    set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_BIAS_TYPE, HIP_R_16F);
    set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_ALPHA_VECTOR_SCALING, 1 as c_int);
    set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_ALPHA_VECTOR_SCALING, 0 as c_int);
    // cuSPARSELt keeps the sparse matrix's pointer but fails reading it back (INTERNAL_ERROR).
    let sparse = dsparse as *mut c_void;
    assert_eq!(set_desc_status(&h, &mut desc, HIPSPARSELT_MATMUL_SPARSE_MAT_POINTER, sparse), HIPSPARSE_STATUS_SUCCESS);
    // cuSPARSELt's bias has only the default type; wrong sizes and unknown attributes are invalid.
    assert_eq!(set_desc_status(&h, &mut desc, HIPSPARSELT_MATMUL_BIAS_TYPE, HIP_R_32F), HIPSPARSE_STATUS_NOT_SUPPORTED);
    assert_eq!(get_desc::<u32>(&h, &desc, HIPSPARSELT_MATMUL_BIAS_TYPE), HIP_R_16F);
    assert_eq!(set_desc_status(&h, &mut desc, HIPSPARSELT_MATMUL_ACTIVATION_ABS, 1u8), HIPSPARSE_STATUS_INVALID_VALUE);
    assert_eq!(set_desc_status(&h, &mut desc, 99, 1 as c_int), HIPSPARSE_STATUS_INVALID_VALUE);
    let mut small = 0u16;
    let s = unsafe {
        hipsparseLtMatmulDescGetAttribute(
            &h.0,
            &desc.0,
            HIPSPARSELT_MATMUL_ACTIVATION_RELU_UPPERBOUND,
            (&raw mut small).cast(),
            2,
        )
    };
    assert_eq!(s, HIPSPARSE_STATUS_INVALID_VALUE);

    // Algorithm selection.
    let mut sel = Sel::default();
    ok!(hipsparseLtMatmulAlgSelectionInit(&h.0, &mut sel.0, &desc.0, HIPSPARSELT_MATMUL_ALG_DEFAULT));
    let max_id = get_alg::<c_int>(&h, &sel, HIPSPARSELT_MATMUL_ALG_CONFIG_MAX_ID);
    assert!(max_id >= 1, "max config id {max_id}");
    set_alg(&h, &mut sel, HIPSPARSELT_MATMUL_ALG_CONFIG_ID, max_id - 1);
    assert_eq!(get_alg::<c_int>(&h, &sel, HIPSPARSELT_MATMUL_ALG_CONFIG_ID), max_id - 1);
    set_alg(&h, &mut sel, HIPSPARSELT_MATMUL_ALG_CONFIG_ID, 0 as c_int);
    set_alg(&h, &mut sel, HIPSPARSELT_MATMUL_SEARCH_ITERATIONS, 3 as c_int);
    assert_eq!(get_alg::<c_int>(&h, &sel, HIPSPARSELT_MATMUL_SEARCH_ITERATIONS), 3);
    set_alg(&h, &mut sel, HIPSPARSELT_MATMUL_SPLIT_K, 2 as c_int);
    assert_eq!(get_alg::<c_int>(&h, &sel, HIPSPARSELT_MATMUL_SPLIT_K), 2);
    for mode in [HIPSPARSELT_SPLIT_K_MODE_TWO_KERNELS, HIPSPARSELT_SPLIT_K_MODE_ONE_KERNEL] {
        set_alg(&h, &mut sel, HIPSPARSELT_MATMUL_SPLIT_K_MODE, mode);
        assert_eq!(get_alg::<u32>(&h, &sel, HIPSPARSELT_MATMUL_SPLIT_K_MODE), mode);
    }
    let bad = 7u32;
    let s = unsafe {
        hipsparseLtMatmulAlgSetAttribute(&h.0, &mut sel.0, HIPSPARSELT_MATMUL_SPLIT_K_MODE, (&raw const bad).cast(), 4)
    };
    assert_eq!(s, HIPSPARSE_STATUS_INVALID_VALUE);
    set_alg(&h, &mut sel, HIPSPARSELT_MATMUL_SPLIT_K_MODE, HIPSPARSELT_SPLIT_K_MODE_TWO_KERNELS);
    set_alg(&h, &mut sel, HIPSPARSELT_MATMUL_SPLIT_K_BUFFERS, 1 as c_int);
    assert_eq!(get_alg::<c_int>(&h, &sel, HIPSPARSELT_MATMUL_SPLIT_K_BUFFERS), 1);

    // Plans.
    let mut plan = Plan::default();
    ok!(hipsparseLtMatmulPlanInit(&h.0, &mut plan.0, &desc.0, &sel.0));
    let mut ws = usize::MAX;
    ok!(hipsparseLtMatmulGetWorkspace(&h.0, &plan.0, &mut ws));
    assert!(ws < 1 << 30);
    let (mut size, mut buf) = (0, 0);
    ok!(hipsparseLtSpMMACompressedSize(&h.0, &plan.0, &mut size, &mut buf));
    let (mut size2, mut buf2) = (0, 0);
    ok!(hipsparseLtSpMMACompressedSize2(&h.0, &ma.0, &mut size2, &mut buf2));
    assert_eq!((size, buf), (size2, buf2));
    assert!(size >= 32 * 32 * 2, "compressed size {size} holds the kept half");
    ok!(hipsparseLtMatmulPlanDestroy(&plan.0));
    // A plan of a descriptor zlocm never initialized.
    let blank_desc = Desc::default();
    let s = unsafe { hipsparseLtMatmulPlanInit(&h.0, &mut plan.0, &blank_desc.0, &sel.0) };
    assert_eq!(s, HIPSPARSE_STATUS_INVALID_VALUE);

    for mat in [&ma, &mb, &mc] {
        ok!(hipsparseLtMatDescriptorDestroy(&mat.0));
    }
    free(dbias);
    free(dsparse);
    destroy(h);
}

#[test]
fn int8_matmul_activations() {
    let Some(h) = setup() else { return };
    let (sa, sb, sc) = (Shape::new(64, 32, false), Shape::new(64, 32, false), Shape::new(32, 32, false));
    let ma = structured(&h, sa, I8);
    let (mb, mc) = (dense(&h, sb, I8), dense(&h, sc, I8));
    let (t, nt) = (HIPSPARSE_OPERATION_TRANSPOSE, HIPSPARSE_OPERATION_NON_TRANSPOSE);
    let mut desc = Desc::default();
    ok!(hipsparseLtMatmulDescriptorInit(&h.0, &mut desc.0, t, nt, &ma.0, &mb.0, &mc.0, &mc.0, HIPSPARSELT_COMPUTE_32I));
    assert_eq!(get_desc::<u32>(&h, &desc, HIPSPARSELT_MATMUL_BIAS_TYPE), HIP_R_32F);
    // GELU and its scaling, which switches it on; ReLU after it switches it off.
    set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_ACTIVATION_GELU, 1 as c_int);
    set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_ACTIVATION_GELU, 0 as c_int);
    set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_ACTIVATION_GELU_SCALING, 0.75f32);
    assert_eq!(get_desc::<c_int>(&h, &desc, HIPSPARSELT_MATMUL_ACTIVATION_GELU), 1);
    set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_ACTIVATION_RELU, 1 as c_int);
    assert_eq!(get_desc::<c_int>(&h, &desc, HIPSPARSELT_MATMUL_ACTIVATION_GELU), 0);
    set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_ACTIVATION_GELU, 1 as c_int);
    set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_ACTIVATION_ABS, 1 as c_int);
    assert_eq!(get_desc::<c_int>(&h, &desc, HIPSPARSELT_MATMUL_ACTIVATION_GELU), 0);
    // zlocm's sigmoid and tanh have no 8-bit integer output; the refusal leaves no activation on.
    set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_ACTIVATION_RELU, 1 as c_int);
    for a in [HIPSPARSELT_MATMUL_ACTIVATION_SIGMOID, HIPSPARSELT_MATMUL_ACTIVATION_TANH] {
        assert_eq!(set_desc_status(&h, &mut desc, a, 1 as c_int), HIPSPARSE_STATUS_NOT_SUPPORTED);
        assert_eq!(get_desc::<c_int>(&h, &desc, a), 0);
        assert_eq!(get_desc::<c_int>(&h, &desc, HIPSPARSELT_MATMUL_ACTIVATION_RELU), 0);
    }
    set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_ACTIVATION_ABS, 1 as c_int);
    set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_ACTIVATION_LEAKYRELU, 1 as c_int);
    for mat in [&ma, &mb, &mc] {
        ok!(hipsparseLtMatDescriptorDestroy(&mat.0));
    }
    destroy(h);
}

#[test]
fn f16_matmul_with_each_activation_matches_the_cpu() {
    let Some(h) = setup() else { return };
    for act in activations() {
        check(&h, &Case { act, ..Case::new(F16, F16, HIPSPARSELT_COMPUTE_32F) });
    }
    // With a bias, on a stream, and with A transposed in row-major order.
    for act in [Act::Relu { upper: 3.0, threshold: -1.0 }, Act::Leaky(0.5), Act::Tanh(0.25, 1.5)] {
        let c = Case::new(F16, F16, HIPSPARSELT_COMPUTE_32F);
        check(&h, &Case { act, bias: true, stream: true, ..c.clone() });
        check(&h, &Case { act, trans_a: true, row_major: true, bias: true, ..c });
    }
    destroy(h);
}

#[test]
fn bf16_matmul_with_each_activation_matches_the_cpu() {
    let Some(h) = setup() else { return };
    for act in activations() {
        check(&h, &Case { act, bias: true, ..Case::new(Bf16, Bf16, HIPSPARSELT_COMPUTE_32F) });
    }
    destroy(h);
}

#[test]
fn i8_matmul_to_i32_and_i8_matches_the_cpu() {
    let Some(h) = setup() else { return };
    let acts = [Act::None, Act::Relu { upper: 20.0, threshold: 2.0 }, Act::Abs, Act::Leaky(0.5)];
    for cd in [I32, I8] {
        for act in acts {
            let c = Case { trans_a: true, beta: 1.0, act, bias: true, ..Case::new(I8, cd, HIPSPARSELT_COMPUTE_32I) };
            check(&h, &c);
        }
    }
    // GELU (cuSPARSELt's, 8-bit integer output only), and sigmoid and tanh (zlocm's, 32-bit integer output).
    let c = Case { trans_a: true, beta: 1.0, ..Case::new(I8, I8, HIPSPARSELT_COMPUTE_32I) };
    for act in [Act::Gelu(1.0), Act::Gelu(0.5)] {
        check(&h, &Case { act, ..c.clone() });
    }
    for act in [Act::Sigmoid, Act::Tanh(0.5, 3.0)] {
        check(&h, &Case { act, cd: I32, ..c.clone() });
    }
    // An activation replacing another, cuSPARSELt's or zlocm's.
    let relu = Act::Relu { upper: f32::INFINITY, threshold: 0.0 };
    for (before, act) in [(Act::Gelu(1.0), Act::Abs), (relu, Act::Leaky(0.5)), (Act::Abs, relu), (relu, Act::Gelu(1.0))]
    {
        check(&h, &Case { before, act, ..c.clone() });
    }
    destroy(h);
}

#[test]
fn prune_check_and_compress_in_both_versions() {
    let Some(h) = setup() else { return };
    for prune in [HIPSPARSELT_PRUNE_SPMMA_TILE, HIPSPARSELT_PRUNE_SPMMA_STRIP] {
        for v2 in [false, true] {
            for trans_a in [false, true] {
                let c = Case { prune, v2, trans_a, stream: v2, ..Case::new(F16, F16, HIPSPARSELT_COMPUTE_32F) };
                check(&h, &c);
            }
        }
    }
    destroy(h);
}

#[test]
fn search_split_k_and_alpha_vector_scaling() {
    let Some(h) = setup() else { return };
    let c = Case::new(F16, F16, HIPSPARSELT_COMPUTE_32F);
    check(&h, &Case { search: true, act: Act::Abs, ..c.clone() });
    check(&h, &Case { search: true, stream: true, act: Act::Sigmoid, ..c.clone() });
    // cuSPARSELt drops beta C under alpha vector scaling, so these have beta 0.
    check(&h, &Case { alpha_vector: true, beta: 0.0, ..c.clone() });
    check(&h, &Case { alpha_vector: true, beta: 0.0, bias: true, act: Act::Leaky(0.25), ..c.clone() });
    for mode in [HIPSPARSELT_SPLIT_K_MODE_ONE_KERNEL, HIPSPARSELT_SPLIT_K_MODE_TWO_KERNELS] {
        check(&h, &Case { split_k: Some((2, mode, 1)), k: 128, ..c.clone() });
    }
    destroy(h);
}

#[test]
fn batched_matmul_matches_the_cpu() {
    let Some(h) = setup() else { return };
    let c = Case { batches: 3, bias: true, ..Case::new(F16, F16, HIPSPARSELT_COMPUTE_32F) };
    check(&h, &c);
    // zlocm's own activation covers every batch. (cuSPARSELt's `Compress2` lays out the batches after the first
    // differently from `Compress`, which the matmul reads, so the batches are compressed by `Compress`.)
    check(&h, &Case { act: Act::Tanh(0.5, 2.0), ..c.clone() });
    check(&h, &Case { act: Act::Leaky(0.25), row_major: true, search: true, ..c });
    destroy(h);
}

/// Set in the child process `hipsparselt_abort_raises_sigabrt` starts.
const ABORT_CHILD: &str = "ZLOCM_TEST_SPARSELT_ABORT";

#[test]
fn hipsparselt_abort_raises_sigabrt() {
    if std::env::var_os(ABORT_CHILD).is_some() {
        zlocm_sparselt::hipsparselt_abort();
        return;
    }
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "hipsparselt_abort_raises_sigabrt", "--test-threads=1", "--nocapture"])
        .env(ABORT_CHILD, "1")
        .output()
        .unwrap();
    assert_eq!(out.status.signal(), Some(6), "the child ended with {:?}", out.status);
}
