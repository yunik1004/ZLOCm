//! zlocm's own matrix product (`kernels/gemm.cu`), for what hipBLASLt computes and cuBLASLt cannot: the `_EXT`
//! epilogues, the activation arguments, the compute input types of A and B, outer-vector and MX (VEC32_UE8M0)
//! scales of A and B, the per-row alpha vector (hipblaslt_ext's, and hipBLASLt's for any pointer mode but host),
//! gradient epilogues cuBLASLt has no kernel for, 64-bit float and 8-bit integer products, and grouped products whose
//! arguments are in device memory.
//!
//! What a matmul descriptor holds that cuBLASLt's cannot is kept beside it (`Ext`, by the descriptor's address):
//! such a descriptor's products run here, with hipBLASLt's own algorithm (`OWN_INDEX`); the others run on cuBLASLt.
//! The checks hipBLASLt makes of a product's epilogue arguments (`rocblaslt_epilogue_valid_args`) are `check`'s,
//! made whichever runs it.

use crate::nv as lt;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::Mutex;
use zlocm_blas_sys::hipDataType::*;
use zlocm_blas_sys::hipblasLtEpilogue_t::*;
use zlocm_blas_sys::hipblasLtMatmulMatrixScale_t::*;
use zlocm_blas_sys::hipblasStatus_t::*;
use zlocm_blas_sys::*;
use zlocm_kernels::{Kernels, Shape, args};

static KERNELS: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/gemm.fatbin")));

/// Loads the kernels into the current context: at handle creation, as the real library's code objects are loaded
/// with it, so that no product waits for the module load (an implicit device wait hipBLASLt does not have).
pub fn ready() {
    let _ = KERNELS.ready("reduce_sums");
}

/// The index of the algorithm that is this kernel: above every cuBLASLt configuration's (`algo::Config::index`).
pub const OWN_INDEX: i32 = i32::MAX;

/// The kernel's `Problem`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Problem {
    pub m: i64,
    pub n: i64,
    pub k: i64,
    pub batch: i64,
    pub a: *const c_void,
    pub b: *const c_void,
    pub c: *const c_void,
    pub d: *mut c_void,
    pub e: *mut c_void,
    /// Leading dimensions of A, B, C, D and E.
    pub ld: [i64; 5],
    /// Batch strides of A, B, C, D and E.
    pub stride: [i64; 5],
    pub alpha: f64,
    pub beta: f64,
    pub scale_a: *const f32,
    pub scale_b: *const f32,
    pub scale_c: *const f32,
    pub scale_d: *const f32,
    pub scale_e: *const f32,
    pub alpha_vec: *const f32,
    pub bias: *mut c_void,
    pub act0: f32,
    pub act1: f32,
    pub act: i32,
    pub bias_type: i32,
}

/// The kernel's `Kind`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Kind {
    /// Data types of A, B, C, D and E.
    pub ty: [i32; 5],
    /// Compute input types of A and B, -1 for none.
    pub input: [i32; 2],
    /// 1: transposed.
    pub op: [i32; 2],
    pub bias: i32,
    pub aux: i32,
    /// Scales of A and B: 0 scalar, 1 outer vector (M, N elements), 2 UE8M0 per 32 elements along K.
    pub scale: [i32; 2],
    /// The type of alpha and beta (hipBLASLt's: the compute type's).
    pub scale_type: i32,
    /// The value is act'(E) times the product.
    pub grad: i32,
    pub amax_d: *mut f32,
    /// The bias gradient: 0 none, 1 of A (row sums), 2 of B (column sums), 3 of D (row sums).
    pub bgrad: i32,
}

/// TensileLite's activations (`ActivationType`).
pub mod act {
    pub const NONE: i32 = 0;
    pub const GELU: i32 = 3;
    pub const RELU: i32 = 5;
    pub const SIGMOID: i32 = 6;
    pub const DGELU: i32 = 8;
    pub const SILU: i32 = 10;
    pub const CLAMP: i32 = 12;
}

/// The data types the kernel reads (fp4 and fp6 packed, as MX data) and those it writes.
pub fn read_type(t: u32) -> bool {
    write_type(t) || matches!(t, HIP_R_4F_E2M1 | HIP_R_6F_E2M3 | HIP_R_6F_E3M2)
}

pub fn write_type(t: u32) -> bool {
    matches!(t, HIP_R_32F | HIP_R_64F | HIP_R_16F | HIP_R_16BF | HIP_R_8F_E4M3 | HIP_R_8F_E5M2 | HIP_R_8I | HIP_R_32I)
}

/// An epilogue as hipBLASLt computes it (rocblaslt's `is_act_enabled`, `is_bias_enabled`, `is_e_enabled`,
/// `is_grad_enabled`, TensileLite's activation of each).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Epilogue {
    pub act: i32,
    pub bias: bool,
    /// E is written (read by a gradient).
    pub e: bool,
    pub grad: bool,
    /// As `Kind::bgrad`.
    pub bgrad: i32,
}

/// hipBLASLt's epilogue `mode`; None for a value it does not have.
pub fn epilogue(mode: u32) -> Option<Epilogue> {
    let e = |act, bias, e| Epilogue { act, bias, e, grad: false, bgrad: 0 };
    Some(match mode {
        HIPBLASLT_EPILOGUE_DEFAULT => e(act::NONE, false, false),
        HIPBLASLT_EPILOGUE_RELU => e(act::RELU, false, false),
        HIPBLASLT_EPILOGUE_BIAS => e(act::NONE, true, false),
        HIPBLASLT_EPILOGUE_RELU_BIAS => e(act::RELU, true, false),
        HIPBLASLT_EPILOGUE_GELU => e(act::GELU, false, false),
        HIPBLASLT_EPILOGUE_GELU_BIAS => e(act::GELU, true, false),
        HIPBLASLT_EPILOGUE_RELU_AUX => e(act::RELU, false, true),
        HIPBLASLT_EPILOGUE_RELU_AUX_BIAS => e(act::RELU, true, true),
        HIPBLASLT_EPILOGUE_GELU_AUX => e(act::GELU, false, true),
        HIPBLASLT_EPILOGUE_GELU_AUX_BIAS => e(act::GELU, true, true),
        HIPBLASLT_EPILOGUE_DGELU => Epilogue { act: act::DGELU, bias: false, e: true, grad: true, bgrad: 0 },
        HIPBLASLT_EPILOGUE_DGELU_BGRAD => Epilogue { act: act::DGELU, bias: true, e: true, grad: true, bgrad: 3 },
        HIPBLASLT_EPILOGUE_BGRADA => Epilogue { act: act::NONE, bias: true, e: false, grad: true, bgrad: 1 },
        HIPBLASLT_EPILOGUE_BGRADB => Epilogue { act: act::NONE, bias: true, e: false, grad: true, bgrad: 2 },
        HIPBLASLT_EPILOGUE_SWISH_EXT => e(act::SILU, false, false),
        HIPBLASLT_EPILOGUE_SWISH_BIAS_EXT => e(act::SILU, true, false),
        HIPBLASLT_EPILOGUE_CLAMP_EXT => e(act::CLAMP, false, false),
        HIPBLASLT_EPILOGUE_CLAMP_BIAS_EXT => e(act::CLAMP, true, false),
        HIPBLASLT_EPILOGUE_CLAMP_AUX_EXT => e(act::CLAMP, false, true),
        HIPBLASLT_EPILOGUE_CLAMP_AUX_BIAS_EXT => e(act::CLAMP, true, true),
        // rocBLASLt's `is_e_enabled` has the sigmoid epilogues: they write E.
        HIPBLASLT_EPILOGUE_SIGMOID_EXT => e(act::SIGMOID, false, true),
        HIPBLASLT_EPILOGUE_SIGMOID_BIAS_EXT => e(act::SIGMOID, true, true),
        _ => return None,
    })
}

/// What a matmul descriptor holds that cuBLASLt's cannot.
#[derive(Clone, Copy)]
pub struct Ext {
    /// An `_EXT` epilogue (cuBLASLt's descriptor holds the default one meanwhile).
    pub epilogue: Option<u32>,
    /// `COMPUTE_INPUT_TYPE_A_EXT`, `_B_EXT`: `HIPBLASLT_DATATYPE_INVALID` (not set) or a type.
    pub input: [u32; 2],
    /// `EPILOGUE_ACT_ARG0_EXT`, `ARG1_EXT`.
    pub act: [f32; 2],
    /// hipblaslt_ext's scale alpha vector (M floats, device memory).
    pub alpha_vec: usize,
    /// `POINTER_MODE` as set (cuBLASLt's holds it when it is host or ALPHA_DEVICE_VECTOR_BETA_HOST, which mean the
    /// same there; hipBLASLt takes alpha as an alpha vector and beta from the host for any mode but host).
    pub pointer_mode: u32,
    /// Whether A's and B's scale format was set (a scale mode or pointer): rocBLASLt's `ScalingFormat::None` else.
    pub scale_set: [bool; 2],
}

/// hipBLASLt's "no type".
pub const INVALID_TYPE: u32 = 255;

impl Default for Ext {
    fn default() -> Self {
        Self {
            epilogue: None,
            input: [INVALID_TYPE; 2],
            act: [0.0; 2],
            alpha_vec: 0,
            pointer_mode: 0,
            scale_set: [false; 2],
        }
    }
}

impl Ext {
    /// Whether the product needs the kernel, with A's and B's scale modes.
    pub fn needs_own(&self, modes: [u32; 2]) -> bool {
        self.epilogue.is_some()
            || self.input != [INVALID_TYPE; 2]
            || self.alpha_vec != 0
            || !matches!(self.pointer_mode, 0 | 4)
            || modes.iter().any(|&m| m != HIPBLASLT_MATMUL_MATRIX_SCALE_SCALAR_32F)
    }
}

static EXT: Mutex<Option<HashMap<usize, Ext>>> = Mutex::new(None);

/// The extra state of a descriptor (the default for none).
pub fn ext(desc: hipblasLtMatmulDesc_t) -> Ext {
    let map = EXT.lock().unwrap_or_else(|e| e.into_inner());
    map.as_ref().and_then(|m| m.get(&(desc as usize)).copied()).unwrap_or_default()
}

/// Changes the extra state of a descriptor.
pub fn update(desc: hipblasLtMatmulDesc_t, f: impl FnOnce(&mut Ext)) {
    let mut map = EXT.lock().unwrap_or_else(|e| e.into_inner());
    f(map.get_or_insert_with(HashMap::new).entry(desc as usize).or_default());
}

/// Forgets a descriptor's extra state (created or destroyed).
pub fn forget(desc: hipblasLtMatmulDesc_t) {
    let mut map = EXT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(m) = map.as_mut() {
        m.remove(&(desc as usize));
    }
}

fn status(r: zlocm_cuda::CUresult) -> u32 {
    match r {
        2 => HIPBLAS_STATUS_ALLOC_FAILED,
        3 | 4 | 201 => HIPBLAS_STATUS_NOT_INITIALIZED,
        _ => HIPBLAS_STATUS_EXECUTION_FAILED,
    }
}

/// The tiles of `gemm_one` and `gemm_grouped`, and of the tensor-core kernels.
const TILE: i64 = 64;
const MMA_TILE: i64 = 128;
const FAST_TILE: (i64, i64) = (128, 256);

/// The 16-bit type the tensor-core kernels multiply a product in (R_16F or R_16BF), if they can: A and B (rounded
/// to their compute input types) are 16-bit or 8-bit floats, all exact in that type, without MX scales.
fn mma_type(kind: &Kind) -> Option<u32> {
    let eff = |t: i32, c: i32| if c >= 0 { c as u32 } else { t as u32 };
    let types = [eff(kind.ty[0], kind.input[0]), eff(kind.ty[1], kind.input[1])];
    if kind.scale.contains(&2)
        || !types.iter().all(|&t| matches!(t, HIP_R_16F | HIP_R_16BF | HIP_R_8F_E4M3 | HIP_R_8F_E5M2))
    {
        return None;
    }
    // The data as read must be exact in the type too: an f16 rounded to bf16 is, a bf16 rounded to f16 is not.
    let all = [kind.ty[0] as u32, kind.ty[1] as u32, types[0], types[1]];
    let half = all.contains(&HIP_R_16F);
    let bf = all.contains(&HIP_R_16BF);
    match (half, bf) {
        (true, true) => None,
        (_, true) => Some(HIP_R_16BF),
        _ => Some(HIP_R_16F),
    }
}

/// The dynamic shared memory of the fast path's kernels (`gemm_fast_*`): four stages of 32 columns of A's 128 rows
/// and B's 256 in halves, allowed to the function at each launch.
const FAST_SHARED: u32 = 4 * (128 + 256) * 32 * 2;

fn fast_shared(name: &str) -> Result<u32, u32> {
    const MAX_DYNAMIC_SHARED_SIZE_BYTES: i32 = 8;
    let f = KERNELS.function(name).map_err(status)?;
    let d = zlocm_cuda::driver().map_err(|_| HIPBLAS_STATUS_NOT_INITIALIZED)?;
    // SAFETY: a function of the loaded module; the attribute is idempotent.
    match unsafe { (d.cuFuncSetAttribute)(f, MAX_DYNAMIC_SHARED_SIZE_BYTES, FAST_SHARED as i32) } {
        0 => Ok(FAST_SHARED),
        r => Err(status(r)),
    }
}

/// Whether the tensor-core kernels' fast path takes the product (`mma_type` taking it): A and B of the 16-bit type
/// itself, not rounded to another, 16-byte aligned with leading dimensions, batch strides and contiguous dimensions multiples of 8.
fn fast(p: &Problem, kind: &Kind) -> bool {
    let native = |t: i32, c: i32| matches!(t as u32, HIP_R_16F | HIP_R_16BF) && (c < 0 || c == t);
    let contiguous = [if kind.op[0] != 0 { p.k } else { p.m }, if kind.op[1] != 0 { p.n } else { p.k }];
    native(kind.ty[0], kind.input[0])
        && native(kind.ty[1], kind.input[1])
        && kind.ty[0] == kind.ty[1]
        && [p.a as i64, p.b as i64].iter().all(|&a| a % 16 == 0)
        && [p.ld[0], p.ld[1], p.stride[0], p.stride[1], contiguous[0], contiguous[1]].iter().all(|&v| v % 8 == 0)
}

/// Runs one product on `stream`, then its bias gradient if it has one.
///
/// # Safety
/// The problem's pointers are device memory of its sizes and types (or null where it allows).
pub unsafe fn run_one(p: &Problem, kind: &Kind, stream: *mut c_void) -> Result<(), u32> {
    if p.m == 0 || p.n == 0 || p.batch == 0 {
        return Ok(());
    }
    // The kernel and its tile (rows, columns of D).
    let (name, (tm, tn)) = match (mma_type(kind), fast(p, kind)) {
        (Some(HIP_R_16BF), true) => ("gemm_fast_bf", FAST_TILE),
        (Some(_), true) => ("gemm_fast_h", FAST_TILE),
        (Some(HIP_R_16BF), false) => ("gemm_mma_bf", (MMA_TILE, MMA_TILE)),
        (Some(_), false) => ("gemm_mma_h", (MMA_TILE, MMA_TILE)),
        (None, _) => ("gemm_one", (TILE, TILE)),
    };
    let grid = (((p.n + tn - 1) / tn) as u32, ((p.m + tm - 1) / tm) as u32, p.batch.min(65535) as u32);
    if (p.m + tm - 1) / tm > 65535 || p.n > i64::from(u32::MAX) {
        return Err(HIPBLAS_STATUS_INVALID_VALUE);
    }
    let shared = if name.starts_with("gemm_fast") { fast_shared(name)? } else { 0 };
    let shape = Shape { grid, block: (256, 1, 1), shared };
    let (p, kind) = (*p, *kind);
    // SAFETY: the kernel's parameters, in order and of its types; the data are the caller's.
    unsafe { KERNELS.launch(name, shape, stream.cast(), &args![p, kind]) }.map_err(status)?;
    if kind.bgrad == 0 || p.bias.is_null() {
        return Ok(());
    }
    // The sums hipBLASLt's gradient epilogues write to the bias: A's rows, B's columns (over K), or D's rows (over N,
    // as written), of all batches.
    let (src, ty, rows, cols, ld, stride, transposed) = match kind.bgrad {
        1 => (p.a, kind.ty[0], p.m, p.k, p.ld[0], p.stride[0], kind.op[0]),
        2 => (p.b, kind.ty[1], p.n, p.k, p.ld[1], p.stride[1], 1 - kind.op[1]),
        _ => (p.d.cast_const(), kind.ty[3], p.m, p.n, p.ld[3], p.stride[3], 0),
    };
    let blocks = ((rows + 255) / 256) as u32;
    let shape = Shape { grid: (blocks, 1, 1), block: (256, 1, 1), shared: 0 };
    let (batch, out, out_type) = (p.batch, p.bias, p.bias_type);
    // SAFETY: as above; the bias holds `rows` elements of its type.
    unsafe {
        KERNELS.launch(
            "reduce_sums",
            shape,
            stream.cast(),
            &args![src, ty, rows, cols, ld, stride, transposed, batch, out, out_type],
        )
    }
    .map_err(status)
}

/// Runs `count` products whose `UserArguments` are in device memory at `args`, with `tiles` blocks (the tiles of
/// the products as the host knows them; the blocks take more in turn when the device's are larger).
///
/// # Safety
/// `args` holds `count` `UserArguments` whose pointers are device memory of their sizes and the kind's types.
pub unsafe fn run_grouped(
    args: *const c_void,
    count: i32,
    tiles: u64,
    kind: &Kind,
    stream: *mut c_void,
) -> Result<(), u32> {
    if count == 0 {
        return Ok(());
    }
    let shape = Shape { grid: (tiles.clamp(1, 1 << 20) as u32, 1, 1), block: (256, 1, 1), shared: 0 };
    let kind = *kind;
    // SAFETY: as the caller promises.
    unsafe { KERNELS.launch("gemm_grouped", shape, stream.cast(), &args![args, count, kind]) }.map_err(status)
}

/// The tiles of an `m x n` product of `batch`.
pub fn tiles(m: i64, n: i64, batch: i64) -> u64 {
    (((m + TILE - 1) / TILE) * ((n + TILE - 1) / TILE) * batch.max(1)) as u64
}

/// A matmul descriptor attribute (4 or 8 bytes), cuBLASLt's.
pub fn desc_value<T: Copy + Default>(lt: &lt::Lt, desc: hipblasLtMatmulDesc_t, attr: u32) -> Option<T> {
    let (mut v, mut n) = (T::default(), 0usize);
    // SAFETY: a live descriptor; `v` is the attribute's size.
    let s =
        unsafe { (lt.cublasLtMatmulDescGetAttribute)(desc.cast(), attr, (&raw mut v).cast(), size_of::<T>(), &mut n) };
    (s == 0).then_some(v)
}

pub fn layout_value<T: Copy + Default>(lt: &lt::Lt, l: hipblasLtMatrixLayout_t, attr: u32) -> Option<T> {
    let (mut v, mut n) = (T::default(), 0usize);
    // SAFETY: a live layout; `v` is the attribute's size.
    let s =
        unsafe { (lt.cublasLtMatrixLayoutGetAttribute)(l.cast(), attr, (&raw mut v).cast(), size_of::<T>(), &mut n) };
    (s == 0).then_some(v)
}

/// A layout: type, rows, columns, leading dimension, batch, stride, order.
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub ty: u32,
    pub rows: i64,
    pub cols: i64,
    pub ld: i64,
    pub batch: i64,
    pub stride: i64,
    pub order: i32,
}

pub fn layout(lt: &lt::Lt, l: hipblasLtMatrixLayout_t) -> Option<Layout> {
    use lt::layout::*;
    Some(Layout {
        ty: layout_value::<u32>(lt, l, TYPE)?,
        rows: layout_value::<u64>(lt, l, ROWS)? as i64,
        cols: layout_value::<u64>(lt, l, COLS)? as i64,
        ld: layout_value::<i64>(lt, l, LD)?,
        batch: i64::from(layout_value::<i32>(lt, l, BATCH_COUNT)?),
        stride: layout_value::<i64>(lt, l, STRIDED_BATCH_OFFSET)?,
        order: layout_value::<i32>(lt, l, ORDER)?,
    })
}

/// A's and B's scale modes.
pub fn scale_modes(lt: &lt::Lt, desc: hipblasLtMatmulDesc_t) -> [u32; 2] {
    [lt::desc::A_SCALE_MODE, lt::desc::B_SCALE_MODE].map(|a| desc_value::<u32>(lt, desc, a).unwrap_or(0))
}

/// Whether a descriptor's products need the kernel.
pub fn needs_own(desc: hipblasLtMatmulDesc_t) -> bool {
    let Ok(lt) = lt::lt() else { return false };
    ext(desc).needs_own(scale_modes(lt, desc))
}

/// A descriptor's epilogue mode (the `_EXT` one kept beside it, or cuBLASLt's).
pub fn epilogue_mode(lt: &lt::Lt, desc: hipblasLtMatmulDesc_t) -> u32 {
    ext(desc).epilogue.unwrap_or_else(|| desc_value::<u32>(lt, desc, lt::desc::EPILOGUE).unwrap_or(1))
}

/// rocBLASLt's checks of a product's epilogue and scale arguments (`rocblaslt_epilogue_valid_args`) for D of
/// `m x n`: a bias for a bias epilogue, E for an E one, E's leading dimension and batch stride (by default M, and
/// the leading dimension times N: none set is too small), A's and B's scale formats alike.
pub fn check(desc: hipblasLtMatmulDesc_t, m: i64, n: i64) -> Result<(), u32> {
    use lt::desc::*;
    let Ok(lt) = lt::lt() else { return Ok(()) };
    let x = ext(desc);
    let ptr = |attr| desc_value::<usize>(lt, desc, attr).unwrap_or(0);
    let Some(e) = epilogue(epilogue_mode(lt, desc)) else { return Ok(()) };
    if e.bias && ptr(BIAS_POINTER) == 0 {
        return Err(HIPBLAS_STATUS_INVALID_VALUE);
    }
    if e.e {
        if ptr(EPILOGUE_AUX_POINTER) == 0 {
            return Err(HIPBLAS_STATUS_INVALID_VALUE);
        }
        let ld = desc_value::<i64>(lt, desc, EPILOGUE_AUX_LD).unwrap_or(0);
        let stride = desc_value::<i64>(lt, desc, EPILOGUE_AUX_BATCH_STRIDE).unwrap_or(0);
        let (lde, se) = (if ld > 0 { ld } else { m }, if stride > 0 { stride } else { ld * n });
        if lde < m || se < m * n {
            return Err(HIPBLAS_STATUS_INVALID_VALUE);
        }
    }
    let modes = scale_modes(lt, desc);
    let set = [x.scale_set[0] || ptr(A_SCALE_POINTER) != 0, x.scale_set[1] || ptr(B_SCALE_POINTER) != 0];
    if set == [true, true] && modes[0] != modes[1] {
        return Err(HIPBLAS_STATUS_INVALID_VALUE);
    }
    Ok(())
}

/// hipBLASLt's default bias type (`RocblasltContractionProblem`'s constructor) for a compute type (cuBLASLt's
/// value) and types of A, B and D.
pub fn default_bias_type(compute: u32, a: u32, b: u32, d: u32) -> u32 {
    let fp8 = |t| matches!(t, HIP_R_8F_E4M3 | HIP_R_8F_E5M2);
    match compute {
        72 | 73 => HIP_R_32I,
        77 => HIP_R_32F,
        _ if fp8(a) && fp8(b) => match d {
            HIP_R_32F | HIP_R_16BF => HIP_R_16BF,
            _ => HIP_R_16F,
        },
        _ => d,
    }
}

/// The type hipBLASLt reads alpha and beta as: its compute type's (a 16-bit compute type's in 16-bit floats).
pub fn alpha_type(compute: u32) -> Option<u32> {
    match compute {
        64 | 65 => Some(HIP_R_16F),
        68 | 69 | 74 | 75 | 77 => Some(HIP_R_32F),
        70 | 71 => Some(HIP_R_64F),
        72 | 73 => Some(HIP_R_32I),
        _ => None,
    }
}

/// A host scalar of type `t`.
///
/// # Safety
/// `p` is null or points to a value of the type.
unsafe fn scalar(p: *const c_void, t: u32) -> f64 {
    if p.is_null() {
        return 0.0;
    }
    // SAFETY: as the caller promises.
    unsafe {
        match t {
            HIP_R_16F => f64::from(f16_to_f32(p.cast::<u16>().read_unaligned())),
            HIP_R_64F => p.cast::<f64>().read_unaligned(),
            HIP_R_32I => f64::from(p.cast::<i32>().read_unaligned()),
            _ => f64::from(p.cast::<f32>().read_unaligned()),
        }
    }
}

/// The kernel's problem and kind for a matmul, or the status hipBLASLt gives a problem it cannot run.
///
/// # Safety
/// Live descriptors; `alpha` and `beta` are host scalars of the compute type, or alpha a device vector when the
/// pointer mode is not host (null to validate only).
#[allow(clippy::too_many_arguments)]
pub unsafe fn describe(
    desc: hipblasLtMatmulDesc_t,
    layouts: [hipblasLtMatrixLayout_t; 4],
    alpha: *const c_void,
    beta: *const c_void,
    data: [*const c_void; 4],
) -> Result<(Problem, Kind), u32> {
    use lt::desc::*;
    let lt = lt::lt().map_err(|_| HIPBLAS_STATUS_NOT_INITIALIZED)?;
    let x = ext(desc);
    let get = |attr| desc_value::<u32>(lt, desc, attr).ok_or(HIPBLAS_STATUS_INVALID_VALUE);
    let ptr = |attr| desc_value::<usize>(lt, desc, attr).unwrap_or(0) as *const c_void;
    const COMPUTE: u32 = 0;
    let compute = get(COMPUTE)?;
    let alpha_t = alpha_type(compute).ok_or(HIPBLAS_STATUS_NOT_SUPPORTED)?;
    let ep = epilogue(epilogue_mode(lt, desc)).ok_or(HIPBLAS_STATUS_NOT_SUPPORTED)?;
    let ls = layouts.map(|l| layout(lt, l));
    let [Some(la), Some(lb), Some(lc), Some(ld)] = ls else { return Err(HIPBLAS_STATUS_INVALID_VALUE) };
    if ls.iter().flatten().any(|l| l.order != 0) {
        return Err(HIPBLAS_STATUS_NOT_SUPPORTED);
    }
    let (op_a, op_b) = (get(TRANSA)? != 0, get(TRANSB)? != 0);
    let (m, n) = (ld.rows, ld.cols);
    let k = if op_a { la.rows } else { la.cols };
    let shapes_ok = (if op_b { lb.rows } else { lb.cols }) == n
        && (if op_b { lb.cols } else { lb.rows }) == k
        && (if op_a { la.cols } else { la.rows }) == m
        && lc.rows == m
        && lc.cols == n;
    if !shapes_ok {
        return Err(HIPBLAS_STATUS_INVALID_VALUE);
    }
    // A heuristic query or algorithm check (no data) does not check the epilogue's arguments, which can be set after:
    // rocBLASLt's heuristic gives a missing bias a dummy address.
    if !data[3].is_null() {
        check(desc, m, n)?;
    }
    let types = [la.ty, lb.ty, lc.ty, ld.ty];
    let types_ok = match compute {
        // f64 and int8 as rocBLASLt has them (`rocblaslt_matmul_valid_args`: int8 into int32 or int8).
        70 | 71 => types == [HIP_R_64F; 4],
        72 | 73 => types[..2] == [HIP_R_8I; 2] && matches!(types[2..], [HIP_R_32I, HIP_R_32I] | [HIP_R_8I, HIP_R_8I]),
        _ => {
            types[..2].iter().all(|&t| read_type(t) && !matches!(t, HIP_R_64F | HIP_R_8I | HIP_R_32I))
                && types[2..].iter().all(|&t| write_type(t))
        }
    };
    if !types_ok || x.input.iter().any(|&t| t != INVALID_TYPE && !write_type(t)) {
        return Err(HIPBLAS_STATUS_NOT_SUPPORTED);
    }
    // The compute input types: set, or those of the fast compute types (rounded to 16-bit floats).
    let input = x.input.map(|t| match t {
        INVALID_TYPE if compute == 74 => HIP_R_16F as i32,
        INVALID_TYPE if compute == 75 => HIP_R_16BF as i32,
        INVALID_TYPE => -1,
        t => t as i32,
    });
    // hipBLASLt takes alpha as a vector of M on the device for any pointer mode but host, and beta from the host.
    let (alpha_v, alpha_vec) = match x.pointer_mode {
        0 => (unsafe { scalar(alpha, alpha_t) }, x.alpha_vec as *const f32),
        _ => (1.0, alpha.cast::<f32>()),
    };
    let modes = scale_modes(lt, desc);
    let scale = modes.map(|m| match m {
        HIPBLASLT_MATMUL_MATRIX_SCALE_OUTER_VEC_32F => 1,
        HIPBLASLT_MATMUL_MATRIX_SCALE_VEC32_UE8M0 => 2,
        _ => 0,
    });
    let set = |t: Option<u32>| t.filter(|&t| t != u32::MAX && t != INVALID_TYPE);
    let bias_type = set(desc_value::<u32>(lt, desc, BIAS_DATA_TYPE))
        .unwrap_or_else(|| default_bias_type(compute, la.ty, lb.ty, ld.ty));
    let aux_type = set(desc_value::<u32>(lt, desc, EPILOGUE_AUX_DATA_TYPE)).unwrap_or(ld.ty);
    let ld_e = desc_value::<i64>(lt, desc, EPILOGUE_AUX_LD).unwrap_or(0);
    let lde = if ld_e > 0 { ld_e } else { m };
    let se = desc_value::<i64>(lt, desc, EPILOGUE_AUX_BATCH_STRIDE).filter(|&v| v > 0).unwrap_or(ld_e * n);
    let p = Problem {
        m,
        n,
        k,
        batch: ld.batch.max(1),
        a: data[0],
        b: data[1],
        c: data[2],
        d: data[3].cast_mut(),
        e: if ep.e { ptr(EPILOGUE_AUX_POINTER).cast_mut() } else { std::ptr::null_mut() },
        ld: [la.ld, lb.ld, lc.ld, ld.ld, lde],
        stride: [la.stride, lb.stride, lc.stride, ld.stride, se],
        alpha: alpha_v,
        // SAFETY: the caller's host beta of the compute type.
        beta: unsafe { scalar(beta, alpha_t) },
        scale_a: ptr(A_SCALE_POINTER).cast(),
        scale_b: ptr(B_SCALE_POINTER).cast(),
        scale_c: ptr(C_SCALE_POINTER).cast(),
        scale_d: ptr(D_SCALE_POINTER).cast(),
        scale_e: ptr(EPILOGUE_AUX_SCALE_POINTER).cast(),
        alpha_vec,
        bias: if ep.bias { ptr(BIAS_POINTER).cast_mut() } else { std::ptr::null_mut() },
        act0: x.act[0],
        act1: x.act[1],
        act: ep.act,
        bias_type: bias_type as i32,
    };
    let kind = Kind {
        ty: [la.ty, lb.ty, lc.ty, ld.ty, aux_type].map(|t| t as i32),
        input,
        op: [op_a as i32, op_b as i32],
        bias: (ep.bias && ep.bgrad == 0) as i32,
        aux: (ep.e && !ep.grad) as i32,
        scale,
        scale_type: alpha_t as i32,
        grad: (ep.grad && ep.e) as i32,
        amax_d: ptr(AMAX_D_POINTER).cast_mut().cast(),
        bgrad: ep.bgrad,
    };
    Ok((p, kind))
}

/// A 16-bit float's value.
pub fn f16_to_f32(h: u16) -> f32 {
    let (sign, exp, frac) = (u32::from(h >> 15), u32::from((h >> 10) & 0x1f), u32::from(h & 0x3ff));
    let mag = match exp {
        0 => frac as f32 * 2f32.powi(-24),
        31 => {
            if frac == 0 {
                f32::INFINITY
            } else {
                f32::NAN
            }
        }
        _ => f32::from_bits(((exp + 112) << 23) | (frac << 13)),
    };
    if sign == 1 { -mag } else { mag }
}
