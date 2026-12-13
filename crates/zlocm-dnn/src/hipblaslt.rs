//! hipBLASLt as MIOpen 7.2.4 calls it: ROCm 7.2.4's libMIOpen is built with `MIOPEN_USE_HIPBLASLT` (it links
//! libhipblaslt.so.1), so `MIOPEN_GEMM_ENFORCE_BACKEND=5` and `GemmBackend_t::hipblaslt` run `gemm_v2.cpp`'s
//! `call_miopen_hipblasLt_gemm` on the process's libhipblaslt (zlocm's, or AMD's), its functions resolved at first
//! use as rocBLAS's are (`rocblas.rs`). Each MIOpen handle and each of its pool streams has one hipBLASLt handle
//! (`Handle::CreateHipblasLtHandle`); the matmul runs on the handle's current stream.

use crate::entry::R;
use crate::rocblas::{GemmDescriptor, GemmError};
use std::ffi::{c_int, c_void};
use std::sync::OnceLock;
use zlocm_blas_sys::hipDataType::*;
use zlocm_blas_sys::hipblasComputeType_t::HIPBLAS_COMPUTE_32F;
use zlocm_blas_sys::hipblasLtEpilogue_t::HIPBLASLT_EPILOGUE_DEFAULT;
use zlocm_blas_sys::hipblasLtMatmulDescAttributes_t::*;
use zlocm_blas_sys::hipblasLtMatmulPreferenceAttributes_t::HIPBLASLT_MATMUL_PREF_MAX_WORKSPACE_BYTES;
use zlocm_blas_sys::hipblasLtMatrixLayoutAttribute_t::*;
use zlocm_blas_sys::hipblasOperation_t::{HIPBLAS_OP_N, HIPBLAS_OP_T};
use zlocm_blas_sys::{
    hipDataType, hipblasLtHandle_t, hipblasLtMatmulAlgo_t, hipblasLtMatmulDesc_t, hipblasLtMatmulHeuristicResult_t,
    hipblasLtMatmulPreference_t, hipblasLtMatrixLayout_t, hipblasStatus_t,
};
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;

const RTLD_LAZY: c_int = 1;
const RTLD_NOLOAD: c_int = 4;
const RTLD_GLOBAL: c_int = 0x100;

/// The sonames hipBLASLt is found by: its own, and that of torch's bundled copy.
const SONAMES: [&str; 2] = ["libhipblaslt.so.1", "libhipblaslt.so"];

type S = hipblasStatus_t::Type;

/// The hipBLASLt functions MIOpen calls (`hipblaslt.h`).
pub struct Fns {
    pub create: unsafe extern "C" fn(*mut hipblasLtHandle_t) -> S,
    pub destroy: unsafe extern "C" fn(hipblasLtHandle_t) -> S,
    layout_create: unsafe extern "C" fn(*mut hipblasLtMatrixLayout_t, hipDataType::Type, u64, u64, i64) -> S,
    layout_destroy: unsafe extern "C" fn(hipblasLtMatrixLayout_t) -> S,
    layout_set: unsafe extern "C" fn(hipblasLtMatrixLayout_t, u32, *const c_void, usize) -> S,
    desc_create: unsafe extern "C" fn(*mut hipblasLtMatmulDesc_t, u32, hipDataType::Type) -> S,
    desc_destroy: unsafe extern "C" fn(hipblasLtMatmulDesc_t) -> S,
    desc_set: unsafe extern "C" fn(hipblasLtMatmulDesc_t, u32, *const c_void, usize) -> S,
    pref_create: unsafe extern "C" fn(*mut hipblasLtMatmulPreference_t) -> S,
    pref_destroy: unsafe extern "C" fn(hipblasLtMatmulPreference_t) -> S,
    pref_set: unsafe extern "C" fn(hipblasLtMatmulPreference_t, u32, *const c_void, usize) -> S,
    #[allow(clippy::type_complexity)]
    heuristic: unsafe extern "C" fn(
        hipblasLtHandle_t,
        hipblasLtMatmulDesc_t,
        hipblasLtMatrixLayout_t,
        hipblasLtMatrixLayout_t,
        hipblasLtMatrixLayout_t,
        hipblasLtMatrixLayout_t,
        hipblasLtMatmulPreference_t,
        c_int,
        *mut hipblasLtMatmulHeuristicResult_t,
        *mut c_int,
    ) -> S,
    #[allow(clippy::type_complexity)]
    matmul: unsafe extern "C" fn(
        hipblasLtHandle_t,
        hipblasLtMatmulDesc_t,
        *const c_void,
        *const c_void,
        hipblasLtMatrixLayout_t,
        *const c_void,
        hipblasLtMatrixLayout_t,
        *const c_void,
        *const c_void,
        hipblasLtMatrixLayout_t,
        *mut c_void,
        hipblasLtMatrixLayout_t,
        *const hipblasLtMatmulAlgo_t,
        *mut c_void,
        usize,
        *mut c_void,
    ) -> S,
}

/// hipBLASLt's functions: the library already loaded by its soname, else any definition in the global scope (a test
/// binary's), else the soname loaded; `miopenStatusNotInitialized` without hipBLASLt (reported once).
pub fn fns() -> R<&'static Fns> {
    use libloading::os::unix::Library;
    static FNS: OnceLock<Result<Fns, String>> = OnceLock::new();
    let r = FNS.get_or_init(|| {
        let has = |lib: &Library| {
            // SAFETY: only the address is taken.
            unsafe { lib.get::<*const c_void>(b"hipblasLtCreate") }.is_ok()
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
                // SAFETY: hipBLASLt's function of the field's type (`hipblaslt.h`).
                *unsafe { lib.get(concat!($n, "\0").as_bytes()) }.map_err(|e| format!("{}: {e}", $n))?
            };
        }
        let f = Fns {
            create: sym!("hipblasLtCreate"),
            destroy: sym!("hipblasLtDestroy"),
            layout_create: sym!("hipblasLtMatrixLayoutCreate"),
            layout_destroy: sym!("hipblasLtMatrixLayoutDestroy"),
            layout_set: sym!("hipblasLtMatrixLayoutSetAttribute"),
            desc_create: sym!("hipblasLtMatmulDescCreate"),
            desc_destroy: sym!("hipblasLtMatmulDescDestroy"),
            desc_set: sym!("hipblasLtMatmulDescSetAttribute"),
            pref_create: sym!("hipblasLtMatmulPreferenceCreate"),
            pref_destroy: sym!("hipblasLtMatmulPreferenceDestroy"),
            pref_set: sym!("hipblasLtMatmulPreferenceSetAttribute"),
            heuristic: sym!("hipblasLtMatmulAlgoGetHeuristic"),
            matmul: sym!("hipblasLtMatmul"),
        };
        std::mem::forget(lib);
        Ok(f)
    });
    match r {
        Ok(f) => Ok(f),
        Err(e) => {
            zlocm_entry::warn_once(&format!("MIOpen: hipBLASLt: {e}"));
            Err(miopenStatusNotInitialized)
        }
    }
}

/// `Handle::CreateHipblasLtHandle`: a hipBLASLt handle; `miopenStatusUnknownError` ("failed creating hipBLASLt
/// handle") when `hipblasLtCreate` fails.
pub fn create_handle() -> R<hipblasLtHandle_t> {
    let f = fns()?;
    let mut h = std::ptr::null_mut();
    // SAFETY: writes one handle.
    if unsafe { (f.create)(&mut h) } != 0 {
        return Err(crate::errors::throw(
            miopenStatusUnknownError,
            "hip/handlehip.cpp",
            952,
            "failed creating hipBLASLt handle",
        ));
    }
    Ok(h)
}

/// `HipBLASLtMemoryHandles`: the layouts, matmul descriptor and preference of one call, destroyed with it.
struct Objects<'a> {
    f: &'a Fns,
    mats: [hipblasLtMatrixLayout_t; 4],
    matmul: hipblasLtMatmulDesc_t,
    pref: hipblasLtMatmulPreference_t,
}

impl Drop for Objects<'_> {
    fn drop(&mut self) {
        // SAFETY: the objects this call made (hipBLASLt ignores null ones, as MIOpen's destructor relies on).
        unsafe {
            for m in self.mats {
                (self.f.layout_destroy)(m);
            }
            (self.f.desc_destroy)(self.matmul);
            (self.f.pref_destroy)(self.pref);
        }
    }
}

/// `check_hipblas_status`: prints "error msg" and throws `miopenStatusInternalError`.
fn check(s: S) -> Result<(), GemmError> {
    if s == 0 {
        return Ok(());
    }
    println!("error msg");
    Err(GemmError { status: miopenStatusInternalError, msg: "hipBlasLt error encountered" })
}

/// `call_miopen_hipblasLt_gemm` with the column-major descriptor `g` (`CallGemm*` turned a row-major one) on the
/// handle's hipBLASLt handle and `stream`: A, B, C and D layouts of the data type (k x m or m x k, n x k or k x n,
/// m x n, leading dimensions as given), batch count and strides on all four unless `skip_batches` (`CallGemm`) or
/// one batch, 32-bit float compute and scale, the transposes, the default epilogue, no workspace, hipBLASLt's first
/// heuristic solution, alpha and beta as floats. Int8, int32, double and int64 throw, as do the 8-bit floats off
/// gfx942.
pub fn gemm(
    lt: hipblasLtHandle_t,
    stream: *mut c_void,
    g: &GemmDescriptor,
    (a, a_off): (u64, usize),
    (b, b_off): (u64, usize),
    (c, c_off): (u64, usize),
    skip_batches: bool,
) -> Result<(), GemmError> {
    let fail = |msg| Err(GemmError { status: miopenStatusInternalError, msg });
    let (t, size) = match g.data_type {
        miopenInt8 => return fail("miopenInt8 is not supported for hipBLASLt"),
        miopenInt32 => return fail("miopenInt32 is not supported for hipBLASLt"),
        miopenHalf => (HIP_R_16F, 2),
        miopenBFloat16 => (HIP_R_16BF, 2),
        miopenFloat => (HIP_R_32F, 4),
        miopenFloat8_fnuz => return fail("miopenFloat8_fnuz is only supported for hipBlasLt on gfx942"),
        miopenBFloat8_fnuz => return fail("miopenBFloat8_fnuz is only supported for hipBlasLt on gfx942"),
        miopenDouble => return fail("miopenDouble is not supported for hipBlasLt"),
        _ => return fail("miopenInt64 is not supported for hipBlasLt"),
    };
    let f = crate::hipblaslt::fns().map_err(|s| GemmError { status: s, msg: "hipBLASLt not found" })?;
    if lt.is_null() {
        return Err(GemmError { status: miopenStatusNotInitialized, msg: "hipBLASLt handle" });
    }
    let null = std::ptr::null_mut();
    let mut o = Objects { f, mats: [null; 4], matmul: std::ptr::null_mut(), pref: std::ptr::null_mut() };
    let (m, n, k) = (g.m as u64, g.n as u64, g.k as u64);
    let (ra, ca) = if g.trans_a { (k, m) } else { (m, k) };
    let (rb, cb) = if g.trans_b { (n, k) } else { (k, n) };
    let dims = [(ra, ca, g.lda), (rb, cb, g.ldb), (m, n, g.ldc), (m, n, g.ldc)];
    // SAFETY: hipBLASLt's object calls on objects this call owns, with attribute values of their documented sizes.
    unsafe {
        for (i, (r, cc, ld)) in dims.into_iter().enumerate() {
            check((f.layout_create)(&mut o.mats[i], t, r, cc, i64::from(ld)))?;
        }
        if g.batch_count > 1 && !skip_batches {
            let strides = [g.stride_a, g.stride_b, g.stride_c, g.stride_c];
            for (i, stride) in strides.iter().enumerate() {
                let count = (&raw const g.batch_count).cast();
                check((f.layout_set)(o.mats[i], HIPBLASLT_MATRIX_LAYOUT_BATCH_COUNT, count, 4))?;
                let s = (stride as *const i64).cast();
                check((f.layout_set)(o.mats[i], HIPBLASLT_MATRIX_LAYOUT_STRIDED_BATCH_OFFSET, s, 8))?;
            }
        }
        check((f.desc_create)(&mut o.matmul, HIPBLAS_COMPUTE_32F, HIP_R_32F))?;
        let op = |t: bool| if t { HIPBLAS_OP_T } else { HIPBLAS_OP_N } as i32;
        let (op_a, op_b) = (op(g.trans_a), op(g.trans_b));
        check((f.desc_set)(o.matmul, HIPBLASLT_MATMUL_DESC_TRANSA, (&raw const op_a).cast(), 4))?;
        check((f.desc_set)(o.matmul, HIPBLASLT_MATMUL_DESC_TRANSB, (&raw const op_b).cast(), 4))?;
        let epilogue = HIPBLASLT_EPILOGUE_DEFAULT as i32;
        check((f.desc_set)(o.matmul, HIPBLASLT_MATMUL_DESC_EPILOGUE, (&raw const epilogue).cast(), 4))?;
        let max_workspace = 0usize;
        check((f.pref_create)(&mut o.pref))?;
        let mw = (&raw const max_workspace).cast();
        check((f.pref_set)(o.pref, HIPBLASLT_MATMUL_PREF_MAX_WORKSPACE_BYTES, mw, 8))?;
        let mut result: hipblasLtMatmulHeuristicResult_t = Default::default();
        let mut returned = 0;
        let [ma, mb, mc, md] = o.mats;
        check((f.heuristic)(lt, o.matmul, ma, mb, mc, md, o.pref, 1, &mut result, &mut returned))?;
        if returned == 0 {
            return fail("no solution found for hipBLASLt hipBLASLtHandles.matmul");
        }
        let (alpha, beta) = (g.alpha, g.beta);
        let pa = (a + (a_off * size) as u64) as *const c_void;
        let pb = (b + (b_off * size) as u64) as *const c_void;
        let pc = (c + (c_off * size) as u64) as *mut c_void;
        check((f.matmul)(
            lt,
            o.matmul,
            (&raw const alpha).cast(),
            pa,
            ma,
            pb,
            mb,
            (&raw const beta).cast(),
            pc,
            mc,
            pc,
            md,
            &result.algo,
            std::ptr::null_mut(),
            max_workspace,
            stream,
        ))
    }
}
