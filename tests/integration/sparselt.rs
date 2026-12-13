//! zlocm's hipSPARSELt on this machine's cuSPARSELt: the library queries, matrix, matmul and algorithm descriptors
//! with their attributes, pruning (tile and strip) and its check, compression, and structured-sparse matmuls with
//! every activation, bias, alpha vector scaling, configurations, search and batches, against products and activations
//! (rocSPARSELt's definitions) computed on the CPU. Each test that needs the GPU fails when there
//! is no CUDA device or no cuSPARSELt.

#[path = "common/require.rs"]
mod require;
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
            require::missing(&format!("cuSPARSELt (status {s})"), require::NVIDIA_LIBS);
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
    F32,
    /// OCP's 8-bit floats (gfx950's).
    E4m3,
    E5m2,
}

use Ty::*;

/// The value of the OCP 8-bit float `b` with `m` mantissa bits and exponent bias `bias` (NaNs and infinities never
/// occur in the tests).
fn from_fp8(b: u8, m: u32, bias: i32) -> f64 {
    let (e, f) = ((b & 0x7f) as i32 >> m, (b as u32 & ((1 << m) - 1)) as f64 / (1u32 << m) as f64);
    let v = if e == 0 { f * 2f64.powi(1 - bias) } else { (1.0 + f) * 2f64.powi(e - bias) };
    if b & 0x80 != 0 { -v } else { v }
}

impl Ty {
    fn hip(self) -> u32 {
        match self {
            F16 => HIP_R_16F,
            Bf16 => HIP_R_16BF,
            I8 => HIP_R_8I,
            F32 => HIP_R_32F,
            E4m3 => HIP_R_8F_E4M3,
            E5m2 => HIP_R_8F_E5M2,
        }
    }

    /// The value of the 8-bit float `b` of this type.
    fn fp8(self, b: u8) -> f64 {
        if self == E4m3 { from_fp8(b, 3, 7) } else { from_fp8(b, 2, 15) }
    }

    fn size(self) -> usize {
        match self {
            I8 | E4m3 | E5m2 => 1,
            F16 | Bf16 => 2,
            F32 => 4,
        }
    }

    fn int(self) -> bool {
        self == I8
    }

    /// `v` in this type's bytes; every value is exact in it.
    fn encode(self, v: &[f64]) -> Vec<u8> {
        v.iter()
            .flat_map(|&x| match self {
                F16 => half(x as f32).to_le_bytes().to_vec(),
                Bf16 => bf16(x as f32).to_le_bytes().to_vec(),
                I8 => vec![x as i8 as u8],
                F32 => (x as f32).to_le_bytes().to_vec(),
                E4m3 | E5m2 => vec![(0..=255u8).find(|&b| self.fp8(b) == x).expect("exact in 8 bits")],
            })
            .collect()
    }

    fn decode(self, b: &[u8]) -> Vec<f64> {
        b.chunks(self.size())
            .map(|c| match self {
                F16 => from_f16(u16::from_le_bytes([c[0], c[1]])) as f64,
                Bf16 => from_bf16(u16::from_le_bytes([c[0], c[1]])) as f64,
                I8 => c[0] as i8 as f64,
                F32 => f32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f64,
                E4m3 | E5m2 => self.fp8(c[0]),
            })
            .collect()
    }

    /// What D of this type holds for the exact result `x`: integers rounded to nearest even and saturated.
    fn store(self, x: f64) -> f64 {
        match self {
            I8 => x.round_ties_even().clamp(-128.0, 127.0),
            _ => x,
        }
    }

    /// How far D of this type may be from the exact result `want`.
    fn tolerance(self, want: f64) -> f64 {
        match self {
            I8 => 0.0,
            F16 => 2e-3 * want.abs().max(1.0),
            Bf16 => 1e-2 * want.abs().max(1.0),
            F32 | E4m3 | E5m2 => 1e-5 * want.abs().max(1.0),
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

    /// The activation as rocSPARSELt's epilogue computes it, in its compute type, 32-bit float for every type pair
    /// (`setActivationComputeType(Tensile_Tc)`, library/src/hcc_detail/rocsparselt/src/tensile_host.cpp:343-344):
    /// leaky ReLU's product and ReLU's comparisons and clamp in floats; the transcendental ones exactly.
    fn apply_f32(self, x: f32) -> f64 {
        match self {
            Act::None => x as f64,
            Act::Relu { upper, threshold } => (if x > threshold { x.min(upper) } else { 0f32.min(upper) }) as f64,
            Act::Abs => x.abs() as f64,
            Act::Leaky(alpha) => (if x > 0.0 { x } else { x * alpha }) as f64,
            _ => self.apply(x as f64),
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
    /// B the structured matrix (else A).
    sparse_b: bool,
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
    /// The selection's last configuration set before the plan (else the default, 0).
    last_config: bool,
    search: bool,
    prune: u32,
    /// The descriptor-based functions (`Prune2`, `PruneCheck2`, `CompressedSize2`, `Compress2`).
    v2: bool,
    stream: bool,
    /// The matmul on two streams (implies `stream`).
    two_streams: bool,
    /// A bias type other than hipSPARSELt's default.
    bias_type: Option<Ty>,
    /// C's values times this.
    c_scale: f64,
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
            sparse_b: false,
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
            last_config: false,
            search: false,
            prune: HIPSPARSELT_PRUNE_SPMMA_STRIP,
            v2: false,
            stream: false,
            two_streams: false,
            bias_type: None,
            c_scale: 1.0,
        }
    }

    fn op(t: bool) -> u32 {
        if t { HIPSPARSE_OPERATION_TRANSPOSE } else { HIPSPARSE_OPERATION_NON_TRANSPOSE }
    }

    /// The bias type: `bias_type`, else the one hipSPARSELt gives the matmul (A's for 16-bit floats, f32
    /// otherwise).
    fn bias_ty(&self) -> Ty {
        self.bias_type.unwrap_or(if matches!(self.ab, F16 | Bf16) { self.ab } else { F32 })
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

/// Checks that `pruned` is `orig` with half of each group of 4 along K of the structured operand (`outer` rows or
/// columns of `len` elements a batch, element (i, p) at `at(i, p)`) zeroed: the two largest magnitudes kept by strip
/// pruning; two per row and column of each 4x4 tile by tile pruning.
fn check_pruned(c: &Case, len: usize, outer: usize, at: &dyn Fn(usize, usize) -> usize, orig: &[f64], pruned: &[f64]) {
    let opa = |v: &[f64], b: usize, i: usize, p: usize| v[b * len + at(i, p)];
    for b in 0..c.batches {
        for i in 0..outer {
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
            for i0 in (0..outer).step_by(4) {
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

    // Element (i, p) of op(A) and (j, p) of op(B)'s transpose.
    let at_a = |i: usize, p: usize| if c.trans_a { sa.at(p, i) } else { sa.at(i, p) };
    let at_b = |j: usize, p: usize| if c.trans_b { sb.at(j, p) } else { sb.at(p, j) };
    let (ss, sd, outer) = if c.sparse_b { (sb, sa, n) } else { (sa, sb, m) };
    let at_s = |i: usize, p: usize| if c.sparse_b { at_b(i, p) } else { at_a(i, p) };
    // The structured operand: each group of 4 along K holds the magnitudes 1..4 in some order, with random signs.
    let mut sv = vec![0.0; nb * ss.len()];
    let rnd = xorshift(nb * outer * k, 7);
    for b in 0..nb {
        for i in 0..outer {
            for g in 0..k / 4 {
                let r = rnd[(b * outer + i) * (k / 4) + g];
                let mut mag = [1.0, 2.0, 3.0, 4.0];
                for q in (1..4).rev() {
                    mag.swap(q, (r >> (4 * q)) as usize % (q + 1));
                }
                for (q, &v) in mag.iter().enumerate() {
                    let s = if r >> (16 + q) & 1 == 1 { -v } else { v };
                    sv[b * ss.len() + at_s(i, 4 * g + q)] = if int { s } else { s / 4.0 };
                }
            }
        }
    }
    let scale = if int { 1.0 } else { 0.5 };
    let dv: Vec<f64> = xorshift(nb * sd.len(), 11).iter().map(|&r| ((r % 5) as f64 - 2.0) * scale).collect();
    let dv: Vec<f64> = if int { dv.iter().map(|x| x.clamp(-1.0, 1.0)).collect() } else { dv };
    let cscale = if int { 1.0 } else { 0.25 };
    let cv: Vec<f64> =
        xorshift(nb * sc.len(), 13).iter().map(|&r| ((r % 9) as f64 - 4.0) * cscale * c.c_scale).collect();
    let bias: Vec<f64> = xorshift(nb * m, 17).iter().map(|&r| ((r % 7) as f64 - 3.0) * cscale).collect();
    let alpha_vec: Vec<f32> = xorshift(m, 19).iter().map(|&r| [0.5, 1.0, 1.5, 2.0][r as usize % 4]).collect();

    let (ds, dp, dd_) = (upload_as(c.ab, &sv), upload_as(c.ab, &vec![0.0; sv.len()]), upload_as(c.ab, &dv));
    let (dc, dd) = (upload_as(c.cd, &cv), upload_as(c.cd, &vec![0.0; nb * sc.len()]));
    let dbias = upload_as(c.bias_ty(), &bias);
    let dalpha = upload(&alpha_vec);
    let valid = upload(&[-1 as c_int]);

    let (mut stream, mut stream2) = (null_mut(), null_mut());
    if c.stream || c.two_streams {
        assert_eq!(unsafe { (d.cuStreamCreate)(&mut stream, 0) }, CUDA_SUCCESS);
    }
    if c.two_streams {
        assert_eq!(unsafe { (d.cuStreamCreate)(&mut stream2, 0) }, CUDA_SUCCESS);
    }
    let hs = stream as hipStream_t;

    let (mut ma, mut mb) = if c.sparse_b {
        (dense(h, sa, c.ab), structured(h, sb, c.ab))
    } else {
        (structured(h, sa, c.ab), dense(h, sb, c.ab))
    };
    let (mut mc, mut md) = (dense(h, sc, c.cd), dense(h, sc, c.cd));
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
    let max_config = get_alg::<c_int>(h, &sel, HIPSPARSELT_MATMUL_ALG_CONFIG_MAX_ID);
    if c.last_config {
        set_alg(h, &mut sel, HIPSPARSELT_MATMUL_ALG_CONFIG_ID, max_config - 1);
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
    let (pa, pp) = (ds as *const c_void, dp as *mut c_void);
    let vp = valid as *mut c_int;
    let (ms, is_a, ops) = if c.sparse_b { (&mb, 0, opb) } else { (&ma, 1, opa) };
    let check = |p: u64| -> c_int {
        if c.v2 {
            ok!(hipsparseLtSpMMAPruneCheck2(&h.0, &ms.0, is_a, ops, p as *const c_void, vp, hs));
        } else {
            ok!(hipsparseLtSpMMAPruneCheck(&h.0, &desc.0, p as *const c_void, vp, hs));
        }
        let v = fetch(valid, 4);
        c_int::from_le_bytes([v[0], v[1], v[2], v[3]])
    };
    assert_ne!(check(ds), 0, "the dense matrix is not 2:4 sparse");
    if c.v2 {
        ok!(hipsparseLtSpMMAPrune2(&h.0, &ms.0, is_a, ops, pa, pp, c.prune, hs));
    } else {
        ok!(hipsparseLtSpMMAPrune(&h.0, &desc.0, pa, pp, c.prune, hs));
    }
    assert_eq!(check(dp), 0, "the pruned matrix is 2:4 sparse");
    let pruned = c.ab.decode(&fetch(dp, sv.len() * c.ab.size()));
    check_pruned(c, ss.len(), outer, &at_s, &sv, &pruned);

    let (mut size, mut buf_size) = (0usize, usize::MAX);
    if c.v2 {
        ok!(hipsparseLtSpMMACompressedSize2(&h.0, &ms.0, &mut size, &mut buf_size));
    } else {
        ok!(hipsparseLtSpMMACompressedSize(&h.0, &plan.0, &mut size, &mut buf_size));
    }
    let (dcomp, dbuf) = (upload(&vec![0u8; size]), upload(&vec![0u8; buf_size.max(1)]));
    let (pcomp, pbuf) = (dcomp as *mut c_void, dbuf as *mut c_void);
    if c.v2 {
        ok!(hipsparseLtSpMMACompress2(&h.0, &ms.0, is_a, ops, pp, pcomp, pbuf, hs));
    } else {
        ok!(hipsparseLtSpMMACompress(&h.0, &plan.0, pp, pcomp, pbuf, hs));
    }
    // rocSPARSELt's compressed matrix, of rocSPARSELt's size and no compression buffer.
    let (st, sparse_a) = if c.sparse_b { (c.trans_b, false) } else { (c.trans_a, true) };
    let want = rocsparselt_compress(&c.ab.encode(&pruned), ss, nb, c.ab, sparse_a, st);
    assert_eq!((size, buf_size), (want.len(), 0), "compressed size");
    assert_eq!(fetch(dcomp, size), want, "rocSPARSELt's compressed matrix");

    // Multiply.
    let alpha = if c.alpha_vector { dalpha as *const c_void } else { (&raw const c.alpha).cast() };
    let beta = (&raw const c.beta).cast::<c_void>();
    let mut streams = [hs, stream2 as hipStream_t];
    let (sp, ns) = match (c.stream, c.two_streams) {
        (_, true) => (streams.as_mut_ptr(), 2),
        (true, false) => (streams.as_mut_ptr(), 1),
        _ => (null_mut(), 0),
    };
    let (pc, pd, pws) = (dc as *const c_void, dd as *mut c_void, ws as *mut c_void);
    let (pa, pb) = if c.sparse_b { (dd_ as *const c_void, pcomp.cast_const()) } else { (pcomp.cast_const(), dd_ as _) };
    if c.search {
        ok!(hipsparseLtMatmulSearch(&h.0, &mut plan.0, alpha, pa, pb, beta, pc, pd, pws, sp, ns));
        let best = get_alg::<c_int>(h, &sel, HIPSPARSELT_MATMUL_ALG_CONFIG_ID);
        assert!((0..max_config).contains(&best), "searched configuration {best} of {max_config}");
    } else {
        ok!(hipsparseLtMatmul(&h.0, &plan.0, alpha, pa, pb, beta, pc, pd, pws, sp, ns));
    }
    // The first stream alone: hipSPARSELt's D is complete once it is.
    if c.stream || c.two_streams {
        assert_eq!(unsafe { (d.cuStreamSynchronize)(stream) }, CUDA_SUCCESS);
    }
    let got = c.cd.decode(&fetch(dd, nb * sc.len() * c.cd.size()));

    // The CPU's D.
    let (a, bv) = if c.sparse_b { (&dv, &pruned) } else { (&pruned, &dv) };
    let mut want = vec![0.0; got.len()];
    for b in 0..nb {
        for i in 0..m {
            for j in 0..n {
                let acc: f64 = (0..k)
                    .map(|p| {
                        let x = a[b * sa.len() + at_a(i, p)];
                        let y = bv[b * sb.len() + at_b(j, p)];
                        x * y
                    })
                    .sum();
                // The epilogue in 32-bit floats, rocSPARSELt's alpha and beta type (tensile_host.cpp:311-312): the
                // product scaled, beta C added, then the bias, each rounded to a float.
                let alpha = if c.alpha_vector { alpha_vec[i] } else { c.alpha };
                let at = b * sc.len() + sc.at(i, j);
                let mut v = alpha * acc as f32 + c.beta * cv[at] as f32;
                if c.bias {
                    v += bias[b * m + i] as f32;
                }
                want[at] = c.cd.store(c.act.apply_f32(v));
            }
        }
    }

    ok!(hipsparseLtMatmulPlanDestroy(&plan.0));
    for mat in [&ma, &mb, &mc, &md] {
        ok!(hipsparseLtMatDescriptorDestroy(&mat.0));
    }
    for s in [stream, stream2] {
        if !s.is_null() {
            assert_eq!(unsafe { (d.cuStreamSynchronize)(s) }, CUDA_SUCCESS);
            assert_eq!(unsafe { (d.cuStreamDestroy_v2)(s) }, CUDA_SUCCESS);
        }
    }
    for p in [ds, dp, dd_, dc, dd, dbias, dalpha, valid, ws, dcomp, dbuf] {
        free(p);
    }
    (got, want)
}

/// rocSPARSELt's compressed matrix (values of every batch, then metadata) of the dense structured matrix `dense`
/// (`nb` batches of shape `s`, `ty` elements), as operand A (`sparse_a`) or B under `trans`: a translation of
/// `initSparseMatrixLayout`, `get_compress_matrix_size` and `compress_kernel` (projects/hipsparselt/library/src/
/// hcc_detail/rocsparselt/src/include/rocsparselt_spmm_utils.hpp and src/spmm/rocsparselt_compress.cpp, ROCm 7.2.4).
fn rocsparselt_compress(dense: &[u8], s: Shape, nb: usize, ty: Ty, sparse_a: bool, trans: bool) -> Vec<u8> {
    let (rows, cols, ld) = (s.rows, s.cols, s.ld());
    let row = s.row_major;
    let (m, k) = match (sparse_a, trans) {
        (true, false) | (false, true) => (rows, cols),
        _ => (cols, rows),
    };
    let c_k = k / 2;
    let (mut c_ld, mut c_n) = if sparse_a { (m, c_k) } else { (c_k, m) };
    if trans != row {
        std::mem::swap(&mut c_ld, &mut c_n);
    }
    let (mut s0, mut s1, mut cs0, mut cs1) = match (sparse_a, trans) {
        (true, false) => (1, ld, 1, c_ld),
        (true, true) => (ld, 1, c_ld, 1),
        (false, false) => (ld, 1, c_ld, 1),
        (false, true) => (1, ld, 1, c_ld),
    };
    if row {
        std::mem::swap(&mut s0, &mut s1);
        std::mem::swap(&mut cs0, &mut cs1);
    }
    let (es, per) = (ty.size(), c_ld * c_n);
    let values = nb * per * es;
    let mut out = vec![0u8; values + nb * per / 4];
    let elem = |i: usize| &dense[i * es..(i + 1) * es];
    let nonzero = |e: &[u8]| match ty {
        I8 => e[0] != 0,
        E4m3 | E5m2 => e[0] & 0x7f != 0,
        _ => u16::from_le_bytes([e[0], e[1]]) & 0x7fff != 0,
    };
    for b in 0..nb {
        for i in 0..m {
            for g in 0..k / 8 {
                let mut vals = [None::<usize>; 4];
                let mut md = 0xEEu8;
                for t in 0..2 {
                    let mut m_idx = 0;
                    for q in 0..4 {
                        let at = b * s.len() + i * s0 + (g * 8 + t * 4 + q) * s1;
                        if nonzero(elem(at)) {
                            if m_idx == 0 && q == 3 {
                                m_idx += 1;
                            }
                            let midx = m_idx + t * 2;
                            vals[midx] = Some(at);
                            md = (md & !(3 << (2 * midx))) | ((q as u8) << (2 * midx));
                            m_idx += 1;
                            if m_idx > 1 {
                                break;
                            }
                        }
                    }
                }
                for (q, v) in vals.iter().enumerate() {
                    let at = (b * per + i * cs0 + (g * 4 + q) * cs1) * es;
                    if let Some(src) = v {
                        out[at..at + es].copy_from_slice(elem(*src));
                    }
                }
                out[values + b * per / 4 + i * (c_k / 4) + g] = md;
            }
        }
    }
    out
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
    assert_eq!(s, HIPSPARSE_STATUS_NOT_SUPPORTED);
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
    // hipSPARSELt takes any bias type here (and finds no kernel later for one rocSPARSELt's lack); wrong sizes and
    // unknown attributes are invalid.
    set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_BIAS_TYPE, HIP_R_32F);
    set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_BIAS_TYPE, HIP_R_16BF);
    let mut refused = Sel::default();
    let s = unsafe { hipsparseLtMatmulAlgSelectionInit(&h.0, &mut refused.0, &desc.0, HIPSPARSELT_MATMUL_ALG_DEFAULT) };
    assert_eq!(s, HIPSPARSE_STATUS_NOT_SUPPORTED, "a bfloat16 bias for half D");
    set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_BIAS_TYPE, HIP_R_16F);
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
    // rocSPARSELt has no split-K: its three attributes (and any past them) are NOT_SUPPORTED, set or read, once the
    // pointers pass; a read into less than an int is INVALID_VALUE first.
    let two = 2 as c_int;
    for attr in [HIPSPARSELT_MATMUL_SPLIT_K, HIPSPARSELT_MATMUL_SPLIT_K_MODE, HIPSPARSELT_MATMUL_SPLIT_K_BUFFERS, 6] {
        let set = unsafe { hipsparseLtMatmulAlgSetAttribute(&h.0, &mut sel.0, attr, (&raw const two).cast(), 4) };
        assert_eq!(set, HIPSPARSE_STATUS_NOT_SUPPORTED, "set {attr}");
        let mut v = 0 as c_int;
        let get = unsafe { hipsparseLtMatmulAlgGetAttribute(&h.0, &sel.0, attr, (&raw mut v).cast(), 4) };
        assert_eq!(get, HIPSPARSE_STATUS_NOT_SUPPORTED, "get {attr}");
    }
    let mut v = 0u16;
    let k = HIPSPARSELT_MATMUL_SPLIT_K;
    assert_eq!(
        unsafe { hipsparseLtMatmulAlgGetAttribute(&h.0, &sel.0, k, (&raw mut v).cast(), 2) },
        HIPSPARSE_STATUS_INVALID_VALUE
    );
    assert_eq!(
        unsafe { hipsparseLtMatmulAlgSetAttribute(&h.0, &mut sel.0, k, std::ptr::null(), 4) },
        HIPSPARSE_STATUS_INVALID_VALUE
    );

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
    // Sigmoid and tanh, which rocSPARSELt's kernels have for 8-bit integer output too.
    set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_ACTIVATION_RELU, 1 as c_int);
    for a in [HIPSPARSELT_MATMUL_ACTIVATION_SIGMOID, HIPSPARSELT_MATMUL_ACTIVATION_TANH] {
        set_desc(&h, &mut desc, a, 1 as c_int);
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
fn i8_matmuls_match_the_cpu() {
    let Some(h) = setup() else { return };
    let acts = [Act::None, Act::Relu { upper: 20.0, threshold: 2.0 }, Act::Abs, Act::Leaky(0.5)];
    for act in acts {
        let c = Case { trans_a: true, beta: 1.0, act, bias: true, ..Case::new(I8, I8, HIPSPARSELT_COMPUTE_32I) };
        check(&h, &c);
    }
    // GELU (cuSPARSELt's, 8-bit integer output only), and sigmoid and tanh (zlocm's).
    let c = Case { trans_a: true, beta: 1.0, ..Case::new(I8, I8, HIPSPARSELT_COMPUTE_32I) };
    for act in [Act::Gelu(1.0), Act::Gelu(0.5), Act::Sigmoid, Act::Tanh(0.5, 3.0)] {
        check(&h, &Case { act, ..c.clone() });
    }
    // 8-bit integers to 16-bit floats (rocSPARSELt's I8_H_S and I8_B_S).
    for cd in [F16, Bf16] {
        check(&h, &Case { cd, ..c.clone() });
    }
    // An activation replacing another, cuSPARSELt's or zlocm's.
    let relu = Act::Relu { upper: f32::INFINITY, threshold: 0.0 };
    for (before, act) in [(Act::Gelu(1.0), Act::Abs), (relu, Act::Leaky(0.5)), (Act::Abs, relu), (relu, Act::Gelu(1.0))]
    {
        check(&h, &Case { before, act, ..c.clone() });
    }
    destroy(h);
}

/// 8-bit integer matmuls in every layout rocSPARSELt has (cuSPARSELt's only A transposed, B not, in column-major
/// order: zlocm's kernels run the others), to each D type, either operand structured.
#[test]
fn i8_matmuls_in_every_layout_match_the_cpu() {
    let Some(h) = setup() else { return };
    for row_major in [false, true] {
        for sparse_b in [false, true] {
            for (trans_a, trans_b) in [(false, false), (false, true), (true, false), (true, true)] {
                for cd in [I8, F16, Bf16] {
                    let c =
                        Case { trans_a, trans_b, row_major, sparse_b, ..Case::new(I8, cd, HIPSPARSELT_COMPUTE_32I) };
                    check(&h, &c);
                }
            }
        }
    }
    // The epilogue, search and batches on zlocm's kernels.
    let c = Case { beta: 1.0, ..Case::new(I8, I8, HIPSPARSELT_COMPUTE_32I) };
    for act in [Act::Relu { upper: 20.0, threshold: 2.0 }, Act::Leaky(0.5), Act::Gelu(0.5), Act::Sigmoid] {
        check(&h, &Case { act, bias: true, alpha_vector: true, ..c.clone() });
    }
    check(&h, &Case { search: true, last_config: true, v2: true, stream: true, ..c.clone() });
    check(&h, &Case { batches: 3, bias: true, prune: HIPSPARSELT_PRUNE_SPMMA_TILE, ..c.clone() });
    check(&h, &Case { cd: Bf16, bias: true, bias_type: Some(Bf16), act: Act::Abs, ..c.clone() });
    // Sizes cuSPARSELt's descriptors refuse (16 rows of 8-bit integers), batched.
    for sparse_b in [false, true] {
        check(&h, &Case { m: 16, n: 16, k: 32, batches: 2, sparse_b, ..c.clone() });
    }
    destroy(h);
}

/// OCP 8-bit float matmuls (gfx950's E4M3 and E5M2, to f32), which run on zlocm's kernels when the GPU lacks them:
/// every layout, either operand structured, with the epilogue, search and batches.
#[test]
fn fp8_matmuls_match_the_cpu() {
    let Some(h) = setup() else { return };
    for ab in [E4m3, E5m2] {
        for row_major in [false, true] {
            for sparse_b in [false, true] {
                for (trans_a, trans_b) in [(false, false), (false, true), (true, false), (true, true)] {
                    let c =
                        Case { trans_a, trans_b, row_major, sparse_b, ..Case::new(ab, F32, HIPSPARSELT_COMPUTE_32F) };
                    check(&h, &c);
                }
            }
        }
        let c = Case::new(ab, F32, HIPSPARSELT_COMPUTE_32F);
        for act in activations() {
            check(&h, &Case { act, bias: true, ..c.clone() });
        }
        check(
            &h,
            &Case { search: true, last_config: true, alpha_vector: true, v2: true, two_streams: true, ..c.clone() },
        );
        check(&h, &Case { batches: 2, bias: true, prune: HIPSPARSELT_PRUNE_SPMMA_TILE, sparse_b: true, ..c });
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
fn search_configurations_and_alpha_vector_scaling() {
    let Some(h) = setup() else { return };
    let c = Case::new(F16, F16, HIPSPARSELT_COMPUTE_32F);
    // Abs, sigmoid and the int8 activations run on zlocm's own product (and its own search), the rest on cuSPARSELt.
    check(&h, &Case { search: true, act: Act::Abs, ..c.clone() });
    check(&h, &Case { search: true, stream: true, act: Act::Sigmoid, ..c.clone() });
    check(&h, &Case { search: true, act: Act::Relu { upper: f32::INFINITY, threshold: 0.0 }, ..c.clone() });
    let i8 = Case { trans_a: true, k: 128, ..Case::new(I8, I8, HIPSPARSELT_COMPUTE_32I) };
    check(&h, &Case { search: true, act: Act::Leaky(0.25), ..i8.clone() });
    // A configuration set on the selection, followed by the plan, own product or not.
    for act in [Act::None, Act::Abs] {
        check(&h, &Case { last_config: true, act, k: 128, ..c.clone() });
        check(&h, &Case { last_config: true, act, ..i8.clone() });
    }
    // cuSPARSELt drops beta C under alpha vector scaling, so these have beta 0.
    check(&h, &Case { alpha_vector: true, beta: 0.0, ..c.clone() });
    check(&h, &Case { alpha_vector: true, beta: 0.0, bias: true, act: Act::Leaky(0.25), ..c.clone() });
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

#[test]
fn activation_precedes_the_conversion_to_d() {
    let Some(h) = setup() else { return };
    // 8-bit integer D: leaky ReLU of the 32-bit float result, then saturation (-300 gives -30, not -13).
    let c = Case { trans_a: true, alpha: 40.0, beta: 0.0, ..Case::new(I8, I8, HIPSPARSELT_COMPUTE_32I) };
    let leaky = Case { act: Act::Leaky(0.1), ..c.clone() };
    check(&h, &leaky);
    assert!(run(&h, &leaky).1.iter().any(|&w| w < -13.0), "results below -130 before the activation");
    // Leaky ReLU 0.1 with beta 0.5 C: results of -5 make -0.5 in floats (0.1f times -5), which rounds to even, 0,
    // where the exact -0.50000000745 would round to -1.
    let half_c = Case { act: Act::Leaky(0.1), alpha: 1.0, beta: 0.5, ..c.clone() };
    check(&h, &half_c);
    check(&h, &Case { act: Act::Leaky(0.1), beta: 0.5, ..c.clone() });
    assert_eq!((I8.store(Act::Leaky(0.1).apply_f32(-5.0)), I8.store(Act::Leaky(0.1).apply(-5.0))), (0.0, -1.0));
    check(&h, &Case { act: Act::Leaky(0.25), alpha: 10.0, beta: 1.0, bias: true, ..c.clone() });
    check(&h, &Case { act: Act::Relu { upper: 100.0, threshold: 0.0 }, bias: true, bias_type: Some(F32), ..c });
    // 16-bit float D, rounded once: values whose activation a second rounding would move.
    for (ab, tol) in [(F16, 1.0 / 2048.0), (Bf16, 1.0 / 256.0)] {
        for act in [Act::Leaky(0.3), Act::Tanh(0.37, 1.7), Act::Sigmoid] {
            let c = Case { act, alpha: 1.37, bias: true, ..Case::new(ab, ab, HIPSPARSELT_COMPUTE_32F) };
            let (got, want) = run(&h, &c);
            for (i, (&g, &w)) in got.iter().zip(&want).enumerate() {
                assert!((g - w).abs() <= tol * w.abs().max(1.0), "D[{i}] = {g}, want {w}: {c:?}");
            }
        }
    }
    destroy(h);
}

#[test]
fn compression_lays_out_rocsparselts_matrices() {
    let Some(h) = setup() else { return };
    // Every element nonzero but those pruned: each group of 4 keeps 2 at varying places, some a single one.
    for ty in [F16, Bf16, I8] {
        for row_major in [false, true] {
            for (sparse_a, trans) in [(true, false), (true, true), (false, false), (false, true)] {
                let s = Shape::new(32, 64, row_major);
                // The structured dimension (k): A's columns, B's rows, swapped by the operation.
                let k_is_cols = sparse_a != trans;
                let r = xorshift(64 * 64, 31);
                let v: Vec<f64> = (0..s.len())
                    .map(|e| {
                        let (i, j) = if row_major { (e / s.cols, e % s.cols) } else { (e % s.rows, e / s.rows) };
                        let (line, p) = if k_is_cols { (i, j) } else { (j, i) };
                        let keep = match (r[line * 64 + p / 4] % 6, p % 4) {
                            (0, q) => q < 2,
                            (1, q) => q >= 2,
                            (2, q) => q == 0 || q == 3,
                            (3, q) => q == 1 || q == 2,
                            (4, q) => q == 3,
                            (_, q) => q == 1,
                        };
                        if keep { 1.0 + ((r[e] >> 8) % 7) as f64 } else { 0.0 }
                    })
                    .collect();
                let bytes = ty.encode(&v);
                let mat = structured(&h, s, ty);
                let (mut size, mut buf) = (0, usize::MAX);
                ok!(hipsparseLtSpMMACompressedSize2(&h.0, &mat.0, &mut size, &mut buf));
                let want = rocsparselt_compress(&bytes, s, 1, ty, sparse_a, trans);
                assert_eq!((size, buf), (want.len(), 0));
                let (dd, dc) = (upload(&bytes), upload(&vec![0u8; size]));
                let op = if trans { HIPSPARSE_OPERATION_TRANSPOSE } else { HIPSPARSE_OPERATION_NON_TRANSPOSE };
                let (pd, pc) = (dd as *const c_void, dc as *mut c_void);
                ok!(hipsparseLtSpMMACompress2(&h.0, &mat.0, sparse_a as c_int, op, pd, pc, null_mut(), null_mut()));
                assert_eq!(fetch(dc, size), want, "{ty:?} row-major {row_major} sparse A {sparse_a} trans {trans}");
                ok!(hipsparseLtMatDescriptorDestroy(&mat.0));
                free(dd);
                free(dc);
            }
        }
    }
    // The conjugate transpose, a dense matrix and f32 (which rocSPARSELt does not compress).
    let (s, nt) = (Shape::new(32, 64, false), HIPSPARSE_OPERATION_NON_TRANSPOSE);
    let (mat, dense_mat, f32_mat) = (structured(&h, s, F16), dense(&h, s, F16), structured(&h, s, F32));
    let buf = upload(&vec![0u8; s.len() * 4]);
    let (p, q) = (buf as *const c_void, buf as *mut c_void);
    let c = HIPSPARSE_OPERATION_CONJUGATE_TRANSPOSE;
    let st = unsafe { hipsparseLtSpMMACompress2(&h.0, &mat.0, 1, c, p, q, null_mut(), null_mut()) };
    assert_eq!(st, HIPSPARSE_STATUS_INVALID_VALUE);
    let st = unsafe { hipsparseLtSpMMACompress2(&h.0, &dense_mat.0, 1, nt, p, q, null_mut(), null_mut()) };
    assert_eq!(st, HIPSPARSE_STATUS_NOT_SUPPORTED);
    let (mut size, mut bsize) = (0, 0);
    let st = unsafe { hipsparseLtSpMMACompressedSize2(&h.0, &dense_mat.0, &mut size, &mut bsize) };
    assert_eq!(st, HIPSPARSE_STATUS_NOT_SUPPORTED);
    ok!(hipsparseLtSpMMACompressedSize2(&h.0, &f32_mat.0, &mut size, &mut bsize));
    assert_eq!(size, s.len() / 2 * 4 + s.len() / 8);
    let st = unsafe { hipsparseLtSpMMACompress2(&h.0, &f32_mat.0, 1, nt, p, q, null_mut(), null_mut()) };
    assert_eq!(st, HIPSPARSE_STATUS_NOT_SUPPORTED);
    for m in [&mat, &dense_mat, &f32_mat] {
        ok!(hipsparseLtMatDescriptorDestroy(&m.0));
    }
    free(buf);
    destroy(h);
}

#[test]
fn configurations_are_rocsparselts() {
    let Some(h) = setup() else { return };
    let (n, t) = (HIPSPARSE_OPERATION_NON_TRANSPOSE, HIPSPARSE_OPERATION_TRANSPOSE);
    // rocSPARSELt's CONFIG_MAX_ID on gfx950, whatever the sizes (tests/image/hipsparselt_configs.cpp has the real
    // library's): (A and B, C and D, computation, structured B, row-major, op A, op B, configurations).
    for (ab, cd, compute, sparse_b, row, op_a, op_b, want) in [
        (F16, F16, HIPSPARSELT_COMPUTE_32F, false, false, n, n, 10),
        (F16, F16, HIPSPARSELT_COMPUTE_32F, false, false, n, t, 8),
        (F16, F16, HIPSPARSELT_COMPUTE_32F, false, false, t, n, 9),
        (Bf16, Bf16, HIPSPARSELT_COMPUTE_32F, true, true, n, t, 9),
        (F16, F16, HIPSPARSELT_COMPUTE_32F, true, true, t, n, 8),
        (I8, I8, HIPSPARSELT_COMPUTE_32I, false, false, t, n, 10),
        (I8, I8, HIPSPARSELT_COMPUTE_32I, false, false, n, n, 9),
        (I8, I8, HIPSPARSELT_COMPUTE_32I, false, false, t, t, 10),
        (I8, F16, HIPSPARSELT_COMPUTE_32I, false, false, t, n, 10),
        (I8, F16, HIPSPARSELT_COMPUTE_32I, true, false, n, t, 8),
        (I8, Bf16, HIPSPARSELT_COMPUTE_32I, false, false, t, n, 10),
        (E4m3, F32, HIPSPARSELT_COMPUTE_32F, false, false, n, n, 10),
        (E5m2, F32, HIPSPARSELT_COMPUTE_32F, true, false, t, t, 8),
    ] {
        let (sa, sb) = (
            if op_a == t { Shape::new(64, 32, row) } else { Shape::new(32, 64, row) },
            if op_b == t { Shape::new(32, 64, row) } else { Shape::new(64, 32, row) },
        );
        let (ma, mb) = if sparse_b {
            (dense(&h, sa, ab), structured(&h, sb, ab))
        } else {
            (structured(&h, sa, ab), dense(&h, sb, ab))
        };
        let mc = dense(&h, Shape::new(32, 32, row), cd);
        let what =
            format!("{ab:?} -> {cd:?}, structured {}, row-major {row}, {op_a}{op_b}", if sparse_b { 'B' } else { 'A' });
        let mut desc = Desc::default();
        let st = unsafe {
            hipsparseLtMatmulDescriptorInit(&h.0, &mut desc.0, op_a, op_b, &ma.0, &mb.0, &mc.0, &mc.0, compute)
        };
        assert_eq!(st, HIPSPARSE_STATUS_SUCCESS, "{what}");
        let mut sel = Sel::default();
        ok!(hipsparseLtMatmulAlgSelectionInit(&h.0, &mut sel.0, &desc.0, HIPSPARSELT_MATMUL_ALG_DEFAULT));
        assert_eq!(get_alg::<c_int>(&h, &sel, HIPSPARSELT_MATMUL_ALG_CONFIG_MAX_ID), want, "{what}");
        assert_eq!(get_alg::<c_int>(&h, &sel, HIPSPARSELT_MATMUL_ALG_CONFIG_ID), 0, "{what}");
        // Ids below the maximum (a negative one taken as it is), exactly an int; the maximum only read.
        let set = |sel: &mut Sel, attr: u32, v: c_int, size: usize| unsafe {
            hipsparseLtMatmulAlgSetAttribute(&h.0, &mut sel.0, attr, (&raw const v).cast(), size)
        };
        let id = HIPSPARSELT_MATMUL_ALG_CONFIG_ID;
        assert_eq!(set(&mut sel, id, want, 4), HIPSPARSE_STATUS_INVALID_VALUE, "{what}");
        assert_eq!(set(&mut sel, id, want - 1, 8), HIPSPARSE_STATUS_INVALID_VALUE, "{what}");
        assert_eq!(set(&mut sel, HIPSPARSELT_MATMUL_ALG_CONFIG_MAX_ID, 3, 4), HIPSPARSE_STATUS_INVALID_VALUE);
        assert_eq!(set(&mut sel, id, -1, 4), HIPSPARSE_STATUS_SUCCESS, "{what}");
        assert_eq!(get_alg::<c_int>(&h, &sel, id), -1, "{what}");
        assert_eq!(set(&mut sel, id, want - 1, 4), HIPSPARSE_STATUS_SUCCESS, "{what}");
        assert_eq!(get_alg::<c_int>(&h, &sel, id), want - 1, "{what}");
        let mut small = 0u16;
        let get = unsafe { hipsparseLtMatmulAlgGetAttribute(&h.0, &sel.0, id, (&raw mut small).cast(), 2) };
        assert_eq!(get, HIPSPARSE_STATUS_INVALID_VALUE, "{what}");
        for m in [&ma, &mb, &mc] {
            ok!(hipsparseLtMatDescriptorDestroy(&m.0));
        }
    }
    destroy(h);
}

#[test]
fn types_and_computations_rocsparselt_lacks_are_not_supported() {
    let Some(h) = setup() else { return };
    // rocSPARSELt's matrices hold f32, f16, bf16, int8 or OCP 8-bit floats (validateMatrixArgs): not int32.
    let mut m = Mat::default();
    let st = unsafe { hipsparseLtDenseDescriptorInit(&h.0, &mut m.0, 32, 32, 32, 16, HIP_R_32I, HIPSPARSE_ORDER_COL) };
    assert_eq!(st, HIPSPARSE_STATUS_NOT_SUPPORTED);
    // Sizes below or not multiples of 8 (16 for 8-bit types) are not supported, a short leading dimension invalid.
    for (ty, rows, ld, want) in [
        (HIP_R_16F, 8, 8, HIPSPARSE_STATUS_SUCCESS),
        (HIP_R_16F, 12, 12, HIPSPARSE_STATUS_NOT_SUPPORTED),
        (HIP_R_8I, 8, 8, HIPSPARSE_STATUS_NOT_SUPPORTED),
        (HIP_R_8I, 16, 8, HIPSPARSE_STATUS_INVALID_VALUE),
    ] {
        let st = unsafe { hipsparseLtDenseDescriptorInit(&h.0, &mut m.0, rows, 32, ld, 16, ty, HIPSPARSE_ORDER_COL) };
        assert_eq!(st, want, "{ty} {rows} rows, ld {ld}");
        if st == HIPSPARSE_STATUS_SUCCESS {
            ok!(hipsparseLtMatDescriptorDestroy(&m.0));
        }
    }
    // Its matmuls are those of valid_matmul_datatypes, in f32 for floats and int32 for int8; 16F, TF32 and
    // TF32_FAST computations are not supported (HIPComputetypeToRocSparseLtComputetype).
    let (sa, sb, sc) = (Shape::new(32, 64, false), Shape::new(64, 32, false), Shape::new(32, 32, false));
    let nt = HIPSPARSE_OPERATION_NON_TRANSPOSE;
    for (ab, cd, compute, want) in [
        (F16, F16, HIPSPARSELT_COMPUTE_32F, HIPSPARSE_STATUS_SUCCESS),
        (F16, F16, HIPSPARSELT_COMPUTE_16F, HIPSPARSE_STATUS_NOT_SUPPORTED),
        (F32, F32, HIPSPARSELT_COMPUTE_32F, HIPSPARSE_STATUS_NOT_SUPPORTED),
        (F32, F32, HIPSPARSELT_COMPUTE_TF32, HIPSPARSE_STATUS_NOT_SUPPORTED),
        (F32, F32, HIPSPARSELT_COMPUTE_TF32_FAST, HIPSPARSE_STATUS_NOT_SUPPORTED),
        (I8, I8, HIPSPARSELT_COMPUTE_32F, HIPSPARSE_STATUS_NOT_SUPPORTED),
        (I8, F16, HIPSPARSELT_COMPUTE_32I, HIPSPARSE_STATUS_SUCCESS),
        (I8, Bf16, HIPSPARSELT_COMPUTE_32I, HIPSPARSE_STATUS_SUCCESS),
        (Bf16, F16, HIPSPARSELT_COMPUTE_32F, HIPSPARSE_STATUS_NOT_SUPPORTED),
    ] {
        // cuSPARSELt multiplies 8-bit integers with A transposed (column-major) only.
        let (sa, opa) = if ab == I8 { (Shape::new(64, 32, false), HIPSPARSE_OPERATION_TRANSPOSE) } else { (sa, nt) };
        let ma = structured(&h, sa, ab);
        let (mb, mc) = (dense(&h, sb, ab), dense(&h, sc, cd));
        let mut desc = Desc::default();
        let st =
            unsafe { hipsparseLtMatmulDescriptorInit(&h.0, &mut desc.0, opa, nt, &ma.0, &mb.0, &mc.0, &mc.0, compute) };
        assert_eq!(st, want, "{ab:?} -> {cd:?} in {compute}");
        for mat in [&ma, &mb, &mc] {
            ok!(hipsparseLtMatDescriptorDestroy(&mat.0));
        }
    }
    destroy(h);
}

#[test]
fn bias_types_other_than_the_default() {
    let Some(h) = setup() else { return };
    // f32 bias for 16-bit float D, which rocSPARSELt's kernels take; zlocm adds it in its own epilogue.
    for ab in [F16, Bf16] {
        for act in [Act::None, Act::Relu { upper: 2.5, threshold: 0.5 }, Act::Leaky(0.25), Act::Tanh(0.5, 2.0)] {
            let c = Case { act, bias: true, bias_type: Some(F32), ..Case::new(ab, ab, HIPSPARSELT_COMPUTE_32F) };
            check(&h, &c);
        }
    }
    let c = Case { batches: 2, bias: true, bias_type: Some(F32), ..Case::new(F16, F16, HIPSPARSELT_COMPUTE_32F) };
    check(&h, &Case { alpha_vector: true, beta: 0.0, ..c.clone() });
    check(&h, &Case { row_major: true, trans_a: true, stream: true, ..c });
    // A bias type rocSPARSELt's kernels lack: no algorithm, as rocSPARSELt finds no kernel.
    for (ab, cd, compute, bias) in [
        (F16, F16, HIPSPARSELT_COMPUTE_32F, Bf16),
        (Bf16, Bf16, HIPSPARSELT_COMPUTE_32F, F16),
        (I8, I8, HIPSPARSELT_COMPUTE_32I, F16),
    ] {
        let (sa, sb, sc) = (Shape::new(64, 32, false), Shape::new(64, 32, false), Shape::new(32, 32, false));
        let ma = structured(&h, sa, ab);
        let (mb, mc) = (dense(&h, sb, ab), dense(&h, sc, cd));
        let (t, nt) = (HIPSPARSE_OPERATION_TRANSPOSE, HIPSPARSE_OPERATION_NON_TRANSPOSE);
        let mut desc = Desc::default();
        ok!(hipsparseLtMatmulDescriptorInit(&h.0, &mut desc.0, t, nt, &ma.0, &mb.0, &mc.0, &mc.0, compute));
        let dbias = upload(&[0u32; 32]);
        set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_BIAS_TYPE, bias.hip());
        let mut sel = Sel::default();
        // Without a bias pointer the type is unused.
        ok!(hipsparseLtMatmulAlgSelectionInit(&h.0, &mut sel.0, &desc.0, HIPSPARSELT_MATMUL_ALG_DEFAULT));
        set_desc(&h, &mut desc, HIPSPARSELT_MATMUL_BIAS_POINTER, dbias as *mut c_void);
        let s = unsafe { hipsparseLtMatmulAlgSelectionInit(&h.0, &mut sel.0, &desc.0, HIPSPARSELT_MATMUL_ALG_DEFAULT) };
        assert_eq!(s, HIPSPARSE_STATUS_NOT_SUPPORTED, "{bias:?} bias for {ab:?} -> {cd:?}");
        for mat in [&ma, &mb, &mc] {
            ok!(hipsparseLtMatDescriptorDestroy(&mat.0));
        }
        free(dbias);
    }
    destroy(h);
}

#[test]
fn matmul_on_two_streams() {
    let Some(h) = setup() else { return };
    // The activation follows the work on every stream; D is complete once the first stream is.
    let f16 = Case { two_streams: true, ..Case::new(F16, F16, HIPSPARSELT_COMPUTE_32F) };
    check(&h, &f16);
    check(&h, &Case { act: Act::Leaky(0.25), bias: true, ..f16.clone() });
    check(&h, &Case { act: Act::Abs, last_config: true, k: 128, ..f16 });
    let i8 = Case { two_streams: true, trans_a: true, beta: 1.0, ..Case::new(I8, I8, HIPSPARSELT_COMPUTE_32I) };
    check(&h, &Case { act: Act::Tanh(0.5, 3.0), ..i8.clone() });
    check(&h, &Case { act: Act::Leaky(0.5), bias: true, ..i8 });
    destroy(h);
}

#[test]
fn fnuz_matrices_are_not_supported() {
    let Some(h) = setup() else { return };
    let col = HIPSPARSE_ORDER_COL;
    for t in [HIP_R_8F_E4M3_FNUZ, HIP_R_8F_E5M2_FNUZ] {
        // rocSPARSELt checks the sizes (8-element multiples for these types), then has no kernel for the type.
        for (rows, cols, ld, want) in [
            (32, 32, 32, HIPSPARSE_STATUS_NOT_SUPPORTED),
            (12, 32, 12, HIPSPARSE_STATUS_NOT_SUPPORTED),
            (32, 32, 16, HIPSPARSE_STATUS_INVALID_VALUE),
            (0, 32, 32, HIPSPARSE_STATUS_INVALID_VALUE),
        ] {
            let mut m = Mat::default();
            let s = unsafe { hipsparseLtDenseDescriptorInit(&h.0, &mut m.0, rows, cols, ld, 16, t, col) };
            assert_eq!(s, want, "dense {t} {rows}x{cols} ld {ld}");
            let s = unsafe {
                hipsparseLtStructuredDescriptorInit(
                    &h.0,
                    &mut m.0,
                    rows,
                    cols,
                    ld,
                    16,
                    t,
                    col,
                    HIPSPARSELT_SPARSITY_50_PERCENT,
                )
            };
            assert_eq!(s, want, "structured {t} {rows}x{cols} ld {ld}");
        }
    }
    destroy(h);
}

/// Set in the child process `hipsparselt_abort_raises_sigabrt` starts.
const ABORT_CHILD: &str = "ZLOCM_TEST_SPARSELT_ABORT";

#[test]
fn hipsparselt_abort_raises_sigabrt() {
    if std::env::var_os(ABORT_CHILD).is_some() {
        unsafe { hipsparselt_abort() };
    }
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "hipsparselt_abort_raises_sigabrt", "--test-threads=1", "--nocapture"])
        .env(ABORT_CHILD, "1")
        .output()
        .unwrap();
    assert_eq!(out.status.signal(), Some(6), "the child ended with {:?}", out.status);
}

unsafe extern "C" {
    /// hipSPARSELt's abort, which flushes its logs and C's streams first (csrc/hipsparselt_ostream.cpp).
    fn hipsparselt_abort() -> !;
    /// `const char* hipsparselt_activation_type_to_string(hipsparselt_activation_type)` (an `enum class` of int).
    #[link_name = "_Z37hipsparselt_activation_type_to_string27hipsparselt_activation_type"]
    fn activation_type_to_string(t: c_int) -> *const c_char;
}

#[test]
fn activation_types_have_rocsparselts_names() {
    let names = ["none", "abs", "clippedrelu", "gelu", "leakyrelu", "relu", "sigmoid", "tanh", "all", "exp"];
    let name = |t| unsafe { CStr::from_ptr(activation_type_to_string(t)) }.to_str().unwrap();
    for (t, want) in names.iter().enumerate() {
        assert_eq!(name(t as c_int), *want);
    }
    assert_eq!(name(10), "invalid");
    assert_eq!(name(-1), "invalid");
}
