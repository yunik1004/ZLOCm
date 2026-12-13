//! rocBLAS as MIOpen 7.2.4 calls it: the process's librocblas.so.5 (zlocm's rocBLAS, or AMD's), its functions
//! resolved at first use as libMIOpen's dynamic link to librocblas resolves them, and MIOpen's GEMM entry points on it
//! (`gemm_v2.cpp` `CallGemm` and `CallGemmStridedBatched`, `GemmDescriptor`, `MIOPEN_GEMM_ENFORCE_BACKEND`), which
//! the RNNs, the convolution GEMM solvers and `miopen::CallGemm*` use; attention's batched GEMM
//! (`solver/mha/mha_common.hpp` `gemm`). Each MIOpen handle has one rocBLAS handle (MIOpen's `rhandle`), made with the
//! MIOpen handle and set to its stream (`Handle::CreateRocblasHandle`, `SetStream`); rocBLAS's own workspace is left
//! as rocBLAS manages it, as MIOpen leaves it.
//!
//! The library is the one already loaded by its soname, else any definition in the global scope (a test binary's
//! zlocm-rocblas), else the soname loaded.

use crate::entry::R;
use crate::handle::Handle;
use std::ffi::{c_int, c_void};
use std::sync::OnceLock;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_rocblas_sys::rocblas_datatype_::*;
use zlocm_rocblas_sys::{rocblas_datatype, rocblas_handle, rocblas_operation_, rocblas_status};

const RTLD_LAZY: c_int = 1;
const RTLD_NOLOAD: c_int = 4;
const RTLD_GLOBAL: c_int = 0x100;

/// The sonames rocBLAS is found by: its own, and that of torch's bundled copy.
const SONAMES: [&str; 2] = ["librocblas.so.5", "librocblas.so"];

/// `rocblas_gemm_flags_fp16_alt_impl`.
const FLAGS_FP16_ALT_IMPL: u32 = 4;

type GemmEx = unsafe extern "C" fn(
    rocblas_handle,
    c_int,
    c_int,
    c_int,
    c_int,
    c_int,
    *const c_void,
    *const c_void,
    rocblas_datatype,
    c_int,
    *const c_void,
    rocblas_datatype,
    c_int,
    *const c_void,
    *const c_void,
    rocblas_datatype,
    c_int,
    *mut c_void,
    rocblas_datatype,
    c_int,
    rocblas_datatype,
    c_int,
    i32,
    u32,
) -> rocblas_status;

type GemmStridedBatchedEx = unsafe extern "C" fn(
    rocblas_handle,
    c_int,
    c_int,
    c_int,
    c_int,
    c_int,
    *const c_void,
    *const c_void,
    rocblas_datatype,
    c_int,
    i64,
    *const c_void,
    rocblas_datatype,
    c_int,
    i64,
    *const c_void,
    *const c_void,
    rocblas_datatype,
    c_int,
    i64,
    *mut c_void,
    rocblas_datatype,
    c_int,
    i64,
    c_int,
    rocblas_datatype,
    c_int,
    i32,
    u32,
) -> rocblas_status;

/// The rocBLAS functions MIOpen calls (`rocblas.h`).
pub struct Fns {
    pub create_handle: unsafe extern "C" fn(*mut rocblas_handle) -> rocblas_status,
    pub destroy_handle: unsafe extern "C" fn(rocblas_handle) -> rocblas_status,
    pub set_stream: unsafe extern "C" fn(rocblas_handle, *mut c_void) -> rocblas_status,
    pub get_atomics_mode: unsafe extern "C" fn(rocblas_handle, *mut c_int) -> rocblas_status,
    pub set_atomics_mode: unsafe extern "C" fn(rocblas_handle, c_int) -> rocblas_status,
    pub gemm_ex: GemmEx,
    pub gemm_strided_batched_ex: GemmStridedBatchedEx,
    /// `rocblas_sgemv` (MIOpen's RNN bias reduction, `MIOPEN_RNNWRW_REDUCTION` 3).
    pub sgemv: Sgemv,
}

type Sgemv = unsafe extern "C" fn(
    rocblas_handle,
    c_int,
    c_int,
    c_int,
    *const f32,
    *const f32,
    c_int,
    *const f32,
    c_int,
    *const f32,
    *mut f32,
    c_int,
) -> rocblas_status;

/// rocBLAS's functions, found as the module comment says; `miopenStatusNotInitialized` without rocBLAS.
pub fn fns() -> R<&'static Fns> {
    use libloading::os::unix::Library;
    static FNS: OnceLock<Result<Fns, String>> = OnceLock::new();
    let r = FNS.get_or_init(|| {
        let has = |lib: &Library| {
            // SAFETY: only the address is taken.
            unsafe { lib.get::<*const c_void>(b"rocblas_create_handle") }.is_ok()
        };
        let lib = (|| {
            for name in SONAMES {
                // SAFETY: the library is loaded already; this takes a reference to it.
                if let Ok(lib) = unsafe { Library::open(Some(name), RTLD_LAZY | RTLD_NOLOAD) }
                    && has(&lib)
                {
                    return Ok(lib);
                }
            }
            let this = Library::this();
            if has(&this) {
                return Ok(this);
            }
            // SAFETY: loading the library runs its initializers, which is what using it means.
            unsafe { Library::open(Some(SONAMES[0]), RTLD_LAZY | RTLD_GLOBAL) }
                .map_err(|e| format!("{}: {e}", SONAMES[0]))
        })()?;
        macro_rules! sym {
            ($n:literal) => {
                // SAFETY: rocBLAS's function of the field's type (`rocblas.h`).
                *unsafe { lib.get(concat!($n, "\0").as_bytes()) }.map_err(|e| format!("{}: {e}", $n))?
            };
        }
        let f = Fns {
            create_handle: sym!("rocblas_create_handle"),
            destroy_handle: sym!("rocblas_destroy_handle"),
            set_stream: sym!("rocblas_set_stream"),
            get_atomics_mode: sym!("rocblas_get_atomics_mode"),
            set_atomics_mode: sym!("rocblas_set_atomics_mode"),
            gemm_ex: sym!("rocblas_gemm_ex"),
            gemm_strided_batched_ex: sym!("rocblas_gemm_strided_batched_ex"),
            sgemv: sym!("rocblas_sgemv"),
        };
        std::mem::forget(lib);
        Ok(f)
    });
    match r {
        Ok(f) => Ok(f),
        Err(e) => {
            zlocm_entry::warn_once(&format!("MIOpen: rocBLAS: {e}"));
            Err(miopenStatusNotInitialized)
        }
    }
}

/// `Handle::CreateRocblasHandle`: a rocBLAS handle on `stream`.
pub fn create_handle(stream: *mut c_void) -> R<rocblas_handle> {
    let f = fns()?;
    let mut h = std::ptr::null_mut();
    // SAFETY: writes one handle; then that handle and the caller's stream.
    unsafe {
        if (f.create_handle)(&mut h) != 0 {
            return Err(miopenStatusInternalError);
        }
        (f.set_stream)(h, stream);
    }
    Ok(h)
}

/// `GemmBackend_t`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    None = 0,
    Rocblas = 1,
    HipblasLt = 2,
}

impl Backend {
    /// The backend of the C++ enum's value (`nogemmbackend` 0, `rocblas` 1, `hipblaslt` 2).
    pub fn of(v: u32) -> Option<Backend> {
        match v {
            0 => Some(Backend::None),
            1 => Some(Backend::Rocblas),
            2 => Some(Backend::HipblasLt),
            _ => None,
        }
    }
}

/// Which of MIOpen's GEMM entry points: `CallGemm`, `CallGemmStridedBatched` or `CallGemmStridedBatchedSequential`
/// (one `rocblas_gemm_ex` per batch, `gemm_v2.cpp:1247-1535`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    Single,
    StridedBatched,
    Sequential,
}

/// `miopen::GemmDescriptor` (`gemm_v2.hpp`), the C++ struct's layout (it is passed by value to `miopen::CallGemm*`).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct GemmDescriptor {
    pub is_col_major: bool,
    pub trans_a: bool,
    pub trans_b: bool,
    pub m: c_int,
    pub n: c_int,
    pub k: c_int,
    pub lda: c_int,
    pub ldb: c_int,
    pub ldc: c_int,
    pub batch_count: c_int,
    pub stride_a: i64,
    pub stride_b: i64,
    pub stride_c: i64,
    pub alpha: f32,
    pub beta: f32,
    pub data_type: u32,
    pub deterministic: bool,
    pub gfx90a_alt_impl: bool,
    pub a_cast_type: u32,
    pub b_cast_type: u32,
    pub conv_attributes: [i32; 4],
}

const _: () = assert!(size_of::<GemmDescriptor>() == 96 && std::mem::offset_of!(GemmDescriptor, alpha) == 56);

impl GemmDescriptor {
    /// MIOpen's 17-argument constructor: `a_cast_type` and `b_cast_type` the data type, no FP16 alternate
    /// implementation, default convolution attributes.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        is_col_major: bool,
        (trans_a, trans_b): (bool, bool),
        (m, n, k): (usize, usize, usize),
        (lda, ldb, ldc): (usize, usize, usize),
        batch_count: usize,
        (stride_a, stride_b, stride_c): (usize, usize, usize),
        (alpha, beta): (f32, f32),
        data_type: u32,
        deterministic: bool,
    ) -> Self {
        let i = |v: usize| v as c_int;
        GemmDescriptor {
            is_col_major,
            trans_a,
            trans_b,
            m: i(m),
            n: i(n),
            k: i(k),
            lda: i(lda),
            ldb: i(ldb),
            ldc: i(ldc),
            batch_count: i(batch_count),
            stride_a: stride_a as i64,
            stride_b: stride_b as i64,
            stride_c: stride_c as i64,
            alpha,
            beta,
            data_type,
            deterministic,
            gfx90a_alt_impl: false,
            a_cast_type: data_type,
            b_cast_type: data_type,
            conv_attributes: [-1, zlocm_dnn_sys::miopenF8RoundingMode_t::miopenF8RoundingModeStochastic as i32, 0, 0],
        }
    }
}

/// A failed `CallGemm*`: the status MIOpen's call returns or throws, and the exception's message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GemmError {
    pub status: u32,
    pub msg: &'static str,
}

impl From<GemmError> for u32 {
    fn from(e: GemmError) -> u32 {
        e.status
    }
}

fn err(status: u32, msg: &'static str) -> GemmError {
    GemmError { status, msg }
}

/// `enforce_gemm_backend`: `MIOPEN_GEMM_ENFORCE_BACKEND` 1 rocBLAS, 3 none, 5 hipBLASLt, else `preferred`.
fn enforce_backend(preferred: Backend) -> Backend {
    match crate::env::num("MIOPEN_GEMM_ENFORCE_BACKEND") {
        Some(1) => Backend::Rocblas,
        Some(3) => Backend::None,
        Some(5) => Backend::HipblasLt,
        _ => preferred,
    }
}

/// The element types and compute type of a descriptor's data type, and whether alpha and beta are integers
/// (`CallGemm`'s switch, `gemm_v2.cpp:734-930`); the half one carries `FlagsForRocblasFp32Fp16Call`.
fn types(g: &GemmDescriptor) -> Result<(rocblas_datatype, rocblas_datatype, usize, usize, bool, u32), GemmError> {
    let fp8 = |t: u32| matches!(t, miopenFloat8_fnuz | miopenBFloat8_fnuz);
    let alt = if g.gfx90a_alt_impl { FLAGS_FP16_ALT_IMPL } else { 0 };
    Ok(match g.data_type {
        miopenInt8 => (rocblas_datatype_i8_r, rocblas_datatype_i32_r, 1, 4, true, 0),
        miopenHalf if fp8(g.a_cast_type) || fp8(g.b_cast_type) => {
            return Err(err(miopenStatusInternalError, "8-bit floating types are only supported on gfx942"));
        }
        miopenHalf => (rocblas_datatype_f16_r, rocblas_datatype_f16_r, 2, 2, false, alt),
        miopenBFloat16 => (rocblas_datatype_bf16_r, rocblas_datatype_bf16_r, 2, 2, false, 0),
        miopenFloat => (rocblas_datatype_f32_r, rocblas_datatype_f32_r, 4, 4, false, 0),
        miopenFloat8_fnuz | miopenBFloat8_fnuz => {
            return Err(err(miopenStatusInternalError, "8-bit floating types are only supported on gfx942"));
        }
        miopenDouble => return Err(err(miopenStatusInternalError, "miopenDouble data type not supported by rocBLAS.")),
        miopenInt64 => return Err(err(miopenStatusInternalError, "miopenInt64 is not currently supported.")),
        // miopenInt32 calls nothing and then fails the status check.
        _ => return Err(err(miopenStatusInternalError, "rocBlas error encountered")),
    })
}

/// `CallGemm`, `CallGemmStridedBatched` and `CallGemmStridedBatchedSequential` (`gemm_v2.cpp:689-1535`, as `call`
/// says) on the handle's rocBLAS handle: a row-major descriptor turned column-major (A and B swapped, with their
/// offsets, casts, transposes, `m` and `n`, leading dimensions, and strides in the batched calls), the backend enforced, atomics off for a deterministic
/// descriptor (restored after a successful call), `rocblas_gemm_ex` or `rocblas_gemm_strided_batched_ex` with the
/// descriptor's types (int8 into int32 with integer alpha and beta), float compute (int32 for int8), the standard
/// algorithm, solution index 0 and MIOpen's flags; the call timed when the handle profiles. `a`, `b` and `c` are
/// device addresses, the offsets in elements.
pub fn call_gemm(
    h: &mut Handle,
    g: GemmDescriptor,
    a: (u64, usize),
    b: (u64, usize),
    c: (u64, usize),
    backend: Backend,
    call: Call,
) -> Result<(), GemmError> {
    let mut r = Ok(());
    // A failed timing leaves the call's own result.
    let _ = h.timed(|h| {
        r = gemm(h, g, a, b, c, backend, call);
        Ok(())
    });
    r
}

/// `call_gemm` without the profiling: what the RNNs and the convolution solvers call, whose whole call the handle
/// times.
pub fn gemm(
    h: &Handle,
    mut g: GemmDescriptor,
    (mut a, mut a_off): (u64, usize),
    (mut b, mut b_off): (u64, usize),
    (c, c_off): (u64, usize),
    backend: Backend,
    call: Call,
) -> Result<(), GemmError> {
    let backend = enforce_backend(backend);
    if !g.is_col_major {
        g.is_col_major = true;
        std::mem::swap(&mut a, &mut b);
        std::mem::swap(&mut a_off, &mut b_off);
        std::mem::swap(&mut g.a_cast_type, &mut g.b_cast_type);
        std::mem::swap(&mut g.trans_a, &mut g.trans_b);
        std::mem::swap(&mut g.m, &mut g.n);
        std::mem::swap(&mut g.lda, &mut g.ldb);
        if call != Call::Single {
            std::mem::swap(&mut g.stride_a, &mut g.stride_b);
        }
    }
    match backend {
        Backend::None => return Err(err(miopenStatusNotImplemented, "no GEMM backend")),
        Backend::HipblasLt => {
            let skip_batches = call == Call::Single;
            let lt = h.hipblaslt();
            return crate::hipblaslt::gemm(lt, h.stream.cast(), &g, (a, a_off), (b, b_off), (c, c_off), skip_batches);
        }
        Backend::Rocblas => {}
    }
    let f = fns().map_err(|s| err(s, "rocBLAS not found"))?;
    let rb = h.rocblas().map_err(|s| err(s, "rocBLAS handle"))?;
    let (ab, cd, size, out_size, ints, flags) = types(&g)?;
    let (fa, fb) = (g.alpha, g.beta);
    let (ia, ib) = (g.alpha as c_int, g.beta as c_int);
    let (alpha, beta): (*const c_void, *const c_void) = if ints {
        ((&raw const ia).cast(), (&raw const ib).cast())
    } else {
        ((&raw const fa).cast(), (&raw const fb).cast())
    };
    let compute = if g.data_type == miopenInt8 { rocblas_datatype_i32_r } else { rocblas_datatype_f32_r };
    let op = |t: bool| {
        if t { rocblas_operation_::rocblas_operation_transpose } else { rocblas_operation_::rocblas_operation_none }
    };
    let (ta, tb) = (op(g.trans_a) as c_int, op(g.trans_b) as c_int);
    let pa = (a + (a_off * size) as u64) as *const c_void;
    let pb = (b + (b_off * size) as u64) as *const c_void;
    let pc = (c + (c_off * out_size) as u64) as *mut c_void;
    let mut mode = 1;
    if g.deterministic {
        // SAFETY: the handle's rocBLAS handle; 1 is rocblas_atomics_allowed, 0 not allowed (`DisableRocblasAtomics`).
        unsafe {
            (f.get_atomics_mode)(rb, &mut mode);
            if mode == 1 {
                (f.set_atomics_mode)(rb, 0);
            }
        }
    }
    let single = |pa: *const c_void, pb: *const c_void, pc: *mut c_void| {
        // SAFETY: the device buffers and leading dimensions of the descriptor, as rocBLAS takes them.
        unsafe {
            (f.gemm_ex)(
                rb, ta, tb, g.m, g.n, g.k, alpha, pa, ab, g.lda, pb, ab, g.ldb, beta, pc, cd, g.ldc, pc, cd, g.ldc,
                compute, 0, 0, flags,
            )
        }
    };
    let st = match call {
        Call::Single => single(pa, pb, pc),
        // The status of the last batch's call, as MIOpen's loop keeps it.
        Call::Sequential => (0..g.batch_count.max(0) as i64).fold(0, |_, i| {
            let at = |p: u64, stride: i64, size: usize| p + (i * stride) as u64 * size as u64;
            let pa = at(pa as u64, g.stride_a, size) as *const c_void;
            let pb = at(pb as u64, g.stride_b, size) as *const c_void;
            single(pa, pb, at(pc as u64, g.stride_c, out_size) as *mut c_void)
        }),
        // SAFETY: as above, with the batches at the strides.
        Call::StridedBatched => unsafe {
            (f.gemm_strided_batched_ex)(
                rb,
                ta,
                tb,
                g.m,
                g.n,
                g.k,
                alpha,
                pa,
                ab,
                g.lda,
                g.stride_a,
                pb,
                ab,
                g.ldb,
                g.stride_b,
                beta,
                pc,
                cd,
                g.ldc,
                g.stride_c,
                pc,
                cd,
                g.ldc,
                g.stride_c,
                g.batch_count,
                compute,
                0,
                0,
                flags,
            )
        },
    };
    if st != 0 {
        return Err(err(miopenStatusInternalError, "rocBlas error encountered"));
    }
    if g.deterministic {
        // SAFETY: the handle's rocBLAS handle (`SetRocblasAtomics`).
        unsafe { (f.set_atomics_mode)(rb, mode) };
    }
    Ok(())
}

/// Attention's GEMM (`solver/mha/mha_common.hpp` `gemm`): row-major float `C[z] = alpha * op(A[z]) op(B[z])` (beta
/// 0) as `rocblas_gemm_strided_batched_ex` with B and A swapped, float types and compute, the standard algorithm,
/// solution index 0 and no flags, atomics off while it runs when `deterministic` (MIOpen passes true). 8-bit types
/// take `rocblas_gemm_strided_batched_ex3`, which MIOpen 7.2.4 compiles only for rocBLAS 4: an exception.
#[allow(clippy::too_many_arguments)]
pub fn mha_gemm(
    h: &Handle,
    (trans_a, trans_b): (bool, bool),
    (m, n, k): (usize, usize, usize),
    (lda, ldb, ldc): (usize, usize, usize),
    batch_count: usize,
    (stride_a, stride_b, stride_c): (usize, usize, usize),
    alpha: f32,
    (a_type, a): (u32, u64),
    (b_type, b): (u32, u64),
    c: u64,
    deterministic: bool,
) -> R {
    let f = fns()?;
    let rb = h.rocblas()?;
    let mut mode = 1;
    if deterministic {
        // SAFETY: the handle's rocBLAS handle.
        unsafe {
            (f.get_atomics_mode)(rb, &mut mode);
            if mode == 1 {
                (f.set_atomics_mode)(rb, 0);
            }
        }
    }
    if a_type != miopenFloat || b_type != miopenFloat {
        return Err(miopenStatusInternalError);
    }
    let beta = 0.0f32;
    let op = |t: bool| {
        (if t { rocblas_operation_::rocblas_operation_transpose } else { rocblas_operation_::rocblas_operation_none })
            as c_int
    };
    let i = |v: usize| v as c_int;
    let f32r = rocblas_datatype_f32_r;
    // SAFETY: the batches of the shapes given lie in the buffers (the caller's checked descriptors and workspace).
    unsafe {
        (f.gemm_strided_batched_ex)(
            rb,
            op(trans_b),
            op(trans_a),
            i(n),
            i(m),
            i(k),
            (&raw const alpha).cast(),
            b as *const c_void,
            f32r,
            i(ldb),
            stride_b as i64,
            a as *const c_void,
            f32r,
            i(lda),
            stride_a as i64,
            (&raw const beta).cast(),
            c as *const c_void,
            f32r,
            i(ldc),
            stride_c as i64,
            c as *mut c_void,
            f32r,
            i(ldc),
            stride_c as i64,
            i(batch_count),
            f32r,
            0,
            0,
            0,
        );
    }
    if deterministic {
        // SAFETY: the handle's rocBLAS handle.
        unsafe { (f.set_atomics_mode)(rb, mode) };
    }
    Ok(())
}
