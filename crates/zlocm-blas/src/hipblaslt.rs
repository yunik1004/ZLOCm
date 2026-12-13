//! The implemented hipBLASLt functions, on cuBLASLt. Handles, descriptors, layouts and preferences are cuBLASLt's
//! own pointers, passed through; streams and device pointers are CUDA's already (libamdhip64 passes them through).
//! A data type, compute type or attribute hipBLASLt does not know is `HIPBLAS_STATUS_INVALID_VALUE`, as hipBLASLt
//! answers; one it knows that cuBLASLt has no counterpart of (`_EXT` attributes and epilogues, FNUZ types, AMD's
//! orders) is `HIPBLAS_STATUS_NOT_SUPPORTED`.
#![allow(non_snake_case, clippy::missing_safety_doc, clippy::too_many_arguments)]

use crate::algo;
use crate::convert::{self, Value};
use crate::nv::{self as lt, Lt};
use crate::own;
use crate::perf;
use crate::real;
use std::ffi::{c_char, c_int, c_void};
use std::ptr::null;
use zlocm_blas_sys::hipblasStatus_t::*;
use zlocm_blas_sys::*;

pub use crate::ops::{hipblasltExtAMax, hipblasltExtLayerNorm, hipblasltExtSoftmax};

/// cuBLASLt, or the status to return without it.
fn cublaslt() -> Result<&'static Lt, u32> {
    lt::lt().map_err(|e| {
        eprintln!("zlocm: {e}");
        HIPBLAS_STATUS_NOT_INITIALIZED
    })
}

macro_rules! lt_call {
    ($f:ident($($a:expr),* $(,)?)) => {
        match cublaslt() {
            // SAFETY: the arguments are the caller's, converted to cuBLASLt's types; cuBLASLt checks them as
            // hipBLASLt would.
            Ok(lt) => convert::status(unsafe { (lt.$f)($($a),*) }),
            Err(s) => s,
        }
    };
}

/// hipBLASLt's version number for its header version (`major * 100000 + minor * 100 + patch`).
const VERSION: c_int =
    (HIPBLASLT_VERSION_MAJOR * 100_000 + HIPBLASLT_VERSION_MINOR * 100 + HIPBLASLT_VERSION_PATCH) as c_int;

#[unsafe(no_mangle)]
extern "C" fn hipblasLtSetSmCountTarget(handle: hipblasLtHandle_t, target: i32) -> u32 {
    crate::entry::call("hipblasLtSetSmCountTarget", || {
        if handle.is_null() {
            return HIPBLAS_STATUS_NOT_INITIALIZED;
        }
        match target {
            i32::MIN..=-1 => HIPBLAS_STATUS_INVALID_VALUE,
            0 => HIPBLAS_STATUS_SUCCESS,
            // cuBLASLt only has a per-operation descriptor target, and some products use ZLOCm's own kernels.
            _ => HIPBLAS_STATUS_NOT_SUPPORTED,
        }
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn hipblasLtGetSmCountTarget(handle: hipblasLtHandle_t, target: *mut i32) -> u32 {
    crate::entry::call("hipblasLtGetSmCountTarget", || {
        if handle.is_null() {
            return HIPBLAS_STATUS_NOT_INITIALIZED;
        }
        let Some(target) = (unsafe { target.as_mut() }) else { return HIPBLAS_STATUS_INVALID_VALUE };
        *target = 0;
        HIPBLAS_STATUS_SUCCESS
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn hipblasLtCheckNumericsDrain(handle: hipblasLtHandle_t, first_nan: *mut u32) -> u32 {
    crate::entry::call("hipblasLtCheckNumericsDrain", || {
        if handle.is_null() {
            return HIPBLAS_STATUS_NOT_INITIALIZED;
        }
        // cuBLASLt does not maintain hipBLASLt's persistent post-GEMM NaN flag.
        if std::env::var_os("HIPBLASLT_CHECK_NUMERICS").is_some_and(|v| !v.is_empty() && v != "0") {
            return HIPBLAS_STATUS_NOT_SUPPORTED;
        }
        if let Some(first_nan) = unsafe { first_nan.as_mut() } {
            *first_nan = 0;
        }
        HIPBLAS_STATUS_SUCCESS
    })
}

pub unsafe fn hipblasLtGetVersion(handle: hipblasLtHandle_t, version: Option<&mut c_int>) -> hipblasStatus_t::Type {
    if handle.is_null() {
        return HIPBLAS_STATUS_NOT_INITIALIZED;
    }
    let Some(version) = version else { return HIPBLAS_STATUS_INVALID_VALUE };
    // SAFETY: the caller's pointer to an int.
    *version = VERSION;
    HIPBLAS_STATUS_SUCCESS
}

/// The revision ROCm 7.2.4's hipBLASLt was built from (`HIPBLASLT_VERSION_TWEAK`), which tuning files name.
const GIT_REVISION: &std::ffi::CStr = c"dabb6df2b9";

pub unsafe fn hipblasLtGetGitRevision(handle: hipblasLtHandle_t, rev: *mut c_char) -> hipblasStatus_t::Type {
    if handle.is_null() {
        return HIPBLAS_STATUS_NOT_INITIALIZED;
    }
    if rev.is_null() {
        return HIPBLAS_STATUS_INVALID_VALUE;
    }
    let text = GIT_REVISION;
    // SAFETY: the caller's buffer, which hipBLASLt fills with a revision of this length at most.
    unsafe { std::ptr::copy_nonoverlapping(text.as_ptr(), rev, text.count_bytes() + 1) };
    HIPBLAS_STATUS_SUCCESS
}

pub unsafe fn hipblasLtCreate(handle: *mut hipblasLtHandle_t) -> hipblasStatus_t::Type {
    let s = lt_call!(cublasLtCreate(handle.cast()));
    if s == HIPBLAS_STATUS_SUCCESS {
        own::ready();
        // SAFETY: written by cuBLASLt.
        real::handle_created(unsafe { *handle });
    }
    s
}

unsafe fn hipblasLtDestroy_lt(handle: hipblasLtHandle_t) -> hipblasStatus_t::Type {
    lt_call!(cublasLtDestroy(handle))
}

unsafe fn hipblasLtMatrixLayoutCreate_lt(
    layout: *mut hipblasLtMatrixLayout_t,
    ty: hipDataType::Type,
    rows: u64,
    cols: u64,
    ld: i64,
) -> hipblasStatus_t::Type {
    let Some(ty) = convert::data_type(ty) else { return convert::refused_data_type(ty) };
    lt_call!(cublasLtMatrixLayoutCreate(layout.cast(), ty, rows, cols, ld))
}

unsafe fn hipblasLtMatrixLayoutDestroy_lt(layout: hipblasLtMatrixLayout_t) -> hipblasStatus_t::Type {
    lt_call!(cublasLtMatrixLayoutDestroy(layout.cast()))
}

/// A converted 4-byte attribute value, or the status to return.
///
/// # Safety
/// `buf` points to `size` readable bytes.
unsafe fn value_to_lt(value: Value, buf: *const c_void, size: usize) -> Result<Option<u32>, u32> {
    if value == Value::Same {
        return Ok(None);
    }
    if buf.is_null() || size != 4 {
        return Err(HIPBLAS_STATUS_INVALID_VALUE);
    }
    // SAFETY: four readable bytes, as checked.
    let v = unsafe { buf.cast::<u32>().read_unaligned() };
    value.lt_value(v).map(Some).ok_or_else(|| value.refused(v))
}

/// Converts back the 4-byte value a get wrote to `buf`.
///
/// # Safety
/// `buf` points to `size` writable bytes.
unsafe fn value_from_lt(value: Value, buf: *mut c_void, size: usize) -> u32 {
    if value == Value::Same || buf.is_null() || size < 4 {
        return HIPBLAS_STATUS_SUCCESS;
    }
    // SAFETY: four writable bytes, as checked.
    let v = unsafe { buf.cast::<u32>().read_unaligned() };
    match value.hip_value(v) {
        // SAFETY: as above.
        Some(v) => unsafe { buf.cast::<u32>().write_unaligned(v) },
        None => return HIPBLAS_STATUS_UNKNOWN,
    }
    HIPBLAS_STATUS_SUCCESS
}

/// Sets an attribute whose hipBLASLt value is the `size` bytes at `buf`, through `set` (of the cuBLASLt value's
/// address and size).
///
/// # Safety
/// `buf` holds `size` bytes.
unsafe fn set_attribute(
    value: Value,
    buf: *const c_void,
    size: usize,
    set: impl FnOnce(*const c_void, usize) -> hipblasStatus_t::Type,
) -> hipblasStatus_t::Type {
    // SAFETY: the caller's.
    match unsafe { value_to_lt(value, buf, size) } {
        Ok(Some(v)) => set((&raw const v).cast(), 4),
        Ok(None) => set(buf, size),
        Err(s) => s,
    }
}

/// Reads an attribute through `get` (which fills the `size` bytes at `buf` with the cuBLASLt value), and makes it
/// the hipBLASLt value.
///
/// # Safety
/// `buf` holds `size` bytes.
unsafe fn get_attribute(
    value: Value,
    buf: *mut c_void,
    size: usize,
    get: impl FnOnce() -> hipblasStatus_t::Type,
) -> hipblasStatus_t::Type {
    match get() {
        // SAFETY: the caller's buffer, which cuBLASLt filled.
        HIPBLAS_STATUS_SUCCESS => unsafe { value_from_lt(value, buf, size) },
        s => s,
    }
}

unsafe fn hipblasLtMatrixLayoutSetAttribute_lt(
    layout: hipblasLtMatrixLayout_t,
    attr: hipblasLtMatrixLayoutAttribute_t::Type,
    buf: *const c_void,
    size: usize,
) -> hipblasStatus_t::Type {
    let Some((a, value)) = convert::layout_attribute(attr) else { return HIPBLAS_STATUS_INVALID_VALUE };
    let set = |p, n| lt_call!(cublasLtMatrixLayoutSetAttribute(layout.cast(), a, p, n));
    // SAFETY: the caller's buffer of `size` bytes.
    unsafe { set_attribute(value, buf, size, set) }
}

pub unsafe fn hipblasLtMatrixLayoutGetAttribute(
    layout: hipblasLtMatrixLayout_t,
    attr: hipblasLtMatrixLayoutAttribute_t::Type,
    buf: *mut c_void,
    size: usize,
    written: *mut usize,
) -> hipblasStatus_t::Type {
    let Some((a, value)) = convert::layout_attribute(attr) else { return HIPBLAS_STATUS_INVALID_VALUE };
    let get = || lt_call!(cublasLtMatrixLayoutGetAttribute(layout.cast(), a, buf, size, written));
    // SAFETY: the caller's buffer of `size` bytes.
    unsafe { get_attribute(value, buf, size, get) }
}

unsafe fn hipblasLtMatmulDescCreate_lt(
    desc: *mut hipblasLtMatmulDesc_t,
    compute: hipblasComputeType_t::Type,
    scale: hipDataType::Type,
) -> hipblasStatus_t::Type {
    // rocBLASLt's `rocblaslt_matmul_desc_create`: alpha and beta are 32-bit or 64-bit floats or 32-bit integers.
    if desc.is_null() || !matches!(scale, hipDataType::HIP_R_32F | hipDataType::HIP_R_64F | hipDataType::HIP_R_32I) {
        return HIPBLAS_STATUS_INVALID_VALUE;
    }
    let Some(scale) = convert::data_type(scale) else { return convert::refused_data_type(scale) };
    let Some(compute) = convert::compute_type(compute) else {
        return convert::refused_compute(compute);
    };
    let s = lt_call!(cublasLtMatmulDescCreate(desc.cast(), compute, scale));
    if s == HIPBLAS_STATUS_SUCCESS {
        // SAFETY: cuBLASLt wrote the new descriptor.
        own::forget(unsafe { *desc });
    }
    s
}

/// A descriptor attribute hipBLASLt has and cuBLASLt lacks (`COMPUTE_INPUT_TYPE_A_EXT` to `EPILOGUE_ACT_ARG1_EXT`):
/// its 4-byte value, kept beside the descriptor (`own::Ext`).
fn ext_attribute(attr: u32) -> bool {
    use zlocm_blas_sys::hipblasLtMatmulDescAttributes_t::*;
    (HIPBLASLT_MATMUL_DESC_COMPUTE_INPUT_TYPE_A_EXT..=HIPBLASLT_MATMUL_DESC_EPILOGUE_ACT_ARG1_EXT).contains(&attr)
}

/// Whether an epilogue is one of hipBLASLt's `_EXT` ones, which cuBLASLt lacks.
fn ext_epilogue(e: u32) -> bool {
    convert::Value::Epilogue.lt_value(e).is_none()
        && convert::Value::Epilogue.refused(e) == HIPBLAS_STATUS_NOT_SUPPORTED
}

unsafe fn hipblasLtMatmulDescDestroy_lt(desc: hipblasLtMatmulDesc_t) -> hipblasStatus_t::Type {
    own::forget(desc);
    lt_call!(cublasLtMatmulDescDestroy(desc.cast()))
}

unsafe fn hipblasLtMatmulDescSetAttribute_lt(
    desc: hipblasLtMatmulDesc_t,
    attr: hipblasLtMatmulDescAttributes_t::Type,
    buf: *const c_void,
    size: usize,
) -> hipblasStatus_t::Type {
    use zlocm_blas_sys::hipblasLtMatmulDescAttributes_t::*;
    if desc.is_null() || buf.is_null() {
        return HIPBLAS_STATUS_INVALID_VALUE;
    }
    if ext_attribute(attr) {
        if size != 4 {
            return HIPBLAS_STATUS_INVALID_VALUE;
        }
        // SAFETY: the caller's 4 bytes.
        let v = unsafe { buf.cast::<u32>().read_unaligned() };
        own::update(desc, |x| match attr {
            HIPBLASLT_MATMUL_DESC_COMPUTE_INPUT_TYPE_A_EXT => x.input[0] = v,
            HIPBLASLT_MATMUL_DESC_COMPUTE_INPUT_TYPE_B_EXT => x.input[1] = v,
            HIPBLASLT_MATMUL_DESC_EPILOGUE_ACT_ARG0_EXT => x.act[0] = f32::from_bits(v),
            _ => x.act[1] = f32::from_bits(v),
        });
        return HIPBLAS_STATUS_SUCCESS;
    }
    let Some((a, value)) = convert::desc_attribute(attr) else { return HIPBLAS_STATUS_INVALID_VALUE };
    let set = |p, n| lt_call!(cublasLtMatmulDescSetAttribute(desc.cast(), a, p, n));
    match attr {
        // rocBLASLt keeps any pointer mode; any but host makes alpha a device vector (`own::Ext::pointer_mode`).
        HIPBLASLT_MATMUL_DESC_POINTER_MODE => {
            if size < 4 {
                return HIPBLAS_STATUS_INVALID_VALUE;
            }
            // SAFETY: the caller's 4 bytes.
            let v = unsafe { buf.cast::<u32>().read_unaligned() };
            let lt_mode: u32 = if v == 4 { 4 } else { 0 };
            let s = set((&raw const lt_mode).cast(), 4);
            if s == HIPBLAS_STATUS_SUCCESS {
                own::update(desc, |x| x.pointer_mode = v);
            }
            return s;
        }
        // rocBLASLt's scale modes: scalar, outer vector and VEC32_UE8M0 (MX); the others are invalid values.
        HIPBLASLT_MATMUL_DESC_A_SCALE_MODE | HIPBLASLT_MATMUL_DESC_B_SCALE_MODE => {
            use zlocm_blas_sys::hipblasLtMatmulMatrixScale_t::*;
            if size < 4 {
                return HIPBLAS_STATUS_INVALID_VALUE;
            }
            // SAFETY: the caller's 4 bytes.
            let v = unsafe { buf.cast::<u32>().read_unaligned() };
            let known = [
                HIPBLASLT_MATMUL_MATRIX_SCALE_SCALAR_32F,
                HIPBLASLT_MATMUL_MATRIX_SCALE_OUTER_VEC_32F,
                HIPBLASLT_MATMUL_MATRIX_SCALE_VEC32_UE8M0,
            ];
            if !known.contains(&v) {
                return HIPBLAS_STATUS_INVALID_VALUE;
            }
            let s = set((&raw const v).cast(), 4);
            if s == HIPBLAS_STATUS_SUCCESS {
                own::update(desc, |x| x.scale_set[usize::from(attr == HIPBLASLT_MATMUL_DESC_B_SCALE_MODE)] = true);
            }
            return s;
        }
        HIPBLASLT_MATMUL_DESC_A_SCALE_POINTER | HIPBLASLT_MATMUL_DESC_B_SCALE_POINTER => {
            own::update(desc, |x| x.scale_set[usize::from(attr == HIPBLASLT_MATMUL_DESC_B_SCALE_POINTER)] = true);
        }
        _ => {}
    }
    if attr == HIPBLASLT_MATMUL_DESC_EPILOGUE && size == 4 {
        // SAFETY: the caller's 4 bytes.
        let e = unsafe { buf.cast::<u32>().read_unaligned() };
        if ext_epilogue(e) {
            // cuBLASLt's descriptor keeps the default epilogue; the kernel computes this one (`own`).
            let default = hipblasLtEpilogue_t::HIPBLASLT_EPILOGUE_DEFAULT;
            let s = set((&raw const default).cast(), 4);
            if s == HIPBLAS_STATUS_SUCCESS {
                own::update(desc, |x| x.epilogue = Some(e));
            }
            return s;
        }
        own::update(desc, |x| x.epilogue = None);
    }
    // SAFETY: the caller's buffer of `size` bytes.
    unsafe { set_attribute(value, buf, size, set) }
}

pub unsafe fn hipblasLtMatmulDescGetAttribute(
    desc: hipblasLtMatmulDesc_t,
    attr: hipblasLtMatmulDescAttributes_t::Type,
    buf: *mut c_void,
    size: usize,
    written: *mut usize,
) -> hipblasStatus_t::Type {
    use zlocm_blas_sys::hipblasLtMatmulDescAttributes_t::*;
    if desc.is_null() {
        return HIPBLAS_STATUS_INVALID_VALUE;
    }
    let x = own::ext(desc);
    let kept = match attr {
        HIPBLASLT_MATMUL_DESC_COMPUTE_INPUT_TYPE_A_EXT => Some(x.input[0]),
        HIPBLASLT_MATMUL_DESC_COMPUTE_INPUT_TYPE_B_EXT => Some(x.input[1]),
        HIPBLASLT_MATMUL_DESC_EPILOGUE_ACT_ARG0_EXT => Some(x.act[0].to_bits()),
        HIPBLASLT_MATMUL_DESC_EPILOGUE_ACT_ARG1_EXT => Some(x.act[1].to_bits()),
        HIPBLASLT_MATMUL_DESC_EPILOGUE => x.epilogue,
        HIPBLASLT_MATMUL_DESC_POINTER_MODE => Some(x.pointer_mode),
        _ => None,
    };
    if let Some(v) = kept {
        // SAFETY: the caller's size pointer, if any, and buffer of `size` bytes.
        unsafe {
            if size == 0 && !written.is_null() {
                *written = 4;
                return HIPBLAS_STATUS_SUCCESS;
            }
            if size < 4 || buf.is_null() {
                return HIPBLAS_STATUS_INVALID_VALUE;
            }
            buf.cast::<u32>().write_unaligned(v);
            if !written.is_null() {
                *written = 4;
            }
        }
        return HIPBLAS_STATUS_SUCCESS;
    }
    let Some((a, value)) = convert::desc_attribute(attr) else { return HIPBLAS_STATUS_INVALID_VALUE };
    let get = || lt_call!(cublasLtMatmulDescGetAttribute(desc.cast(), a, buf, size, written));
    // SAFETY: the caller's buffer of `size` bytes.
    unsafe { get_attribute(value, buf, size, get) }
}

unsafe fn hipblasLtMatmulPreferenceCreate_lt(pref: *mut hipblasLtMatmulPreference_t) -> hipblasStatus_t::Type {
    lt_call!(cublasLtMatmulPreferenceCreate(pref.cast()))
}

unsafe fn hipblasLtMatmulPreferenceDestroy_lt(pref: hipblasLtMatmulPreference_t) -> hipblasStatus_t::Type {
    SEARCH_MODES.lock().unwrap_or_else(|e| e.into_inner()).retain(|&(p, _)| p != pref as usize);
    lt_call!(cublasLtMatmulPreferenceDestroy(pref.cast()))
}

/// The search modes set on preferences, by address: hipBLASLt keeps any value (rocBLASLt's preference stores it),
/// cuBLASLt's preference only its own.
static SEARCH_MODES: std::sync::Mutex<Vec<(usize, u32)>> = std::sync::Mutex::new(Vec::new());

// rocBLASLt's `rocblaslt_matmul_preference_set_attribute`: null data or preference, or a size of 0, is an invalid
// value; the search mode is read as 4 bytes and the workspace limit as 8 whatever the size; another attribute is an
// invalid value.
unsafe fn hipblasLtMatmulPreferenceSetAttribute_lt(
    pref: hipblasLtMatmulPreference_t,
    attr: hipblasLtMatmulPreferenceAttributes_t::Type,
    buf: *const c_void,
    size: usize,
) -> hipblasStatus_t::Type {
    use hipblasLtMatmulPreferenceAttributes_t::*;
    if pref.is_null() || buf.is_null() || size == 0 {
        return HIPBLAS_STATUS_INVALID_VALUE;
    }
    match attr {
        HIPBLASLT_MATMUL_PREF_SEARCH_MODE => {
            // SAFETY: the caller's 4 bytes, as rocBLASLt reads them.
            let v = unsafe { buf.cast::<u32>().read_unaligned() };
            let mut modes = SEARCH_MODES.lock().unwrap_or_else(|e| e.into_inner());
            modes.retain(|&(p, _)| p != pref as usize);
            modes.push((pref as usize, v));
            // cuBLASLt's own modes reach its preference; it searches as hipBLASLt's best fit otherwise.
            let _ = lt_call!(cublasLtMatmulPreferenceSetAttribute(pref.cast(), attr, (&raw const v).cast(), 4));
            HIPBLAS_STATUS_SUCCESS
        }
        HIPBLASLT_MATMUL_PREF_MAX_WORKSPACE_BYTES => {
            // SAFETY: the caller's 8 bytes, as rocBLASLt reads them.
            let v = unsafe { buf.cast::<u64>().read_unaligned() };
            lt_call!(cublasLtMatmulPreferenceSetAttribute(pref.cast(), attr, (&raw const v).cast(), 8))
        }
        _ => HIPBLAS_STATUS_INVALID_VALUE,
    }
}

// rocBLASLt's `rocblaslt_matmul_preference_get_attribute`: the same checks; the value (4 or 8 bytes) and its size are
// written.
pub unsafe fn hipblasLtMatmulPreferenceGetAttribute(
    pref: hipblasLtMatmulPreference_t,
    attr: hipblasLtMatmulPreferenceAttributes_t::Type,
    buf: *mut c_void,
    size: usize,
    written: *mut usize,
) -> hipblasStatus_t::Type {
    use hipblasLtMatmulPreferenceAttributes_t::*;
    if pref.is_null() || buf.is_null() || size == 0 {
        return HIPBLAS_STATUS_INVALID_VALUE;
    }
    let n = match attr {
        HIPBLASLT_MATMUL_PREF_SEARCH_MODE => {
            let modes = SEARCH_MODES.lock().unwrap_or_else(|e| e.into_inner());
            let v = modes.iter().find(|m| m.0 == pref as usize).map_or(0, |m| m.1);
            // SAFETY: the caller's buffer, which rocBLASLt fills with 4 bytes.
            unsafe { buf.cast::<u32>().write_unaligned(v) };
            4
        }
        HIPBLASLT_MATMUL_PREF_MAX_WORKSPACE_BYTES => {
            let mut v = 0u64;
            let mut n = 0;
            let s = lt_call!(cublasLtMatmulPreferenceGetAttribute(pref.cast(), attr, (&raw mut v).cast(), 8, &mut n));
            if s != HIPBLAS_STATUS_SUCCESS {
                return s;
            }
            // SAFETY: as above, 8 bytes.
            unsafe { buf.cast::<u64>().write_unaligned(v) };
            8
        }
        _ => return HIPBLAS_STATUS_INVALID_VALUE,
    };
    if !written.is_null() {
        // SAFETY: the caller's size.
        unsafe { *written = n };
    }
    HIPBLAS_STATUS_SUCCESS
}

/// The cuBLASLt types of a problem (`algo::Types`): the descriptor's compute and scale types, the layouts' types.
fn problem_types(
    lt: &lt::Lt,
    desc: hipblasLtMatmulDesc_t,
    layouts: [hipblasLtMatrixLayout_t; 4],
) -> Option<algo::Types> {
    let mut t = [0u32; 6];
    let mut n = 0;
    for (k, v) in t.iter_mut().enumerate() {
        let p = (v as *mut u32).cast();
        // SAFETY: live descriptors (the caller's); the attributes are 4 bytes: the descriptor's compute (0) and scale
        // (1) types, a layout's type (0).
        let s = unsafe {
            match k {
                0 | 1 => (lt.cublasLtMatmulDescGetAttribute)(desc.cast(), k as u32, p, 4, &mut n),
                _ => (lt.cublasLtMatrixLayoutGetAttribute)(layouts[k - 2].cast(), 0, p, 4, &mut n),
            }
        };
        if s != 0 {
            return None;
        }
    }
    Some(t)
}

/// The cuBLASLt algorithm a hipBLASLt one is for the problem of the descriptor and layouts: `INVALID_VALUE` when it
/// is none (a negative index, or a configuration cuBLASLt does not have for the problem's types). The handle,
/// descriptor and layouts are live hipBLASLt (cuBLASLt) objects, as every caller's are.
pub(crate) fn lt_algo(
    handle: hipblasLtHandle_t,
    desc: hipblasLtMatmulDesc_t,
    layouts: [hipblasLtMatrixLayout_t; 4],
    a: &hipblasLtMatmulAlgo_t,
) -> Result<lt::Algo, u32> {
    let lt = cublaslt()?;
    let config = algo::Config::of_hip(a).ok_or(HIPBLAS_STATUS_INVALID_VALUE)?;
    let types = problem_types(lt, desc, layouts).ok_or(HIPBLAS_STATUS_INVALID_VALUE)?;
    config.to_lt(lt, handle.cast(), types).ok_or(HIPBLAS_STATUS_INVALID_VALUE)
}

/// The hipBLASLt algorithm of a cuBLASLt one, if its configuration has an index (`algo::Config::index`).
fn algo_to_hip(lt: &lt::Lt, a: &lt::Algo, workspace: usize) -> Option<hipblasLtMatmulAlgo_t> {
    algo::Config::of(lt, a).to_hip(workspace)
}

/// zlocm's kernel as a hipBLASLt algorithm (`own::OWN_INDEX`).
pub(crate) fn own_algo() -> hipblasLtMatmulAlgo_t {
    let mut data = [0u8; 16];
    data[..4].copy_from_slice(&own::OWN_INDEX.to_le_bytes());
    hipblasLtMatmulAlgo_t { data, max_workspace_bytes: 0 }
}

/// The index of a hipBLASLt algorithm, -1 for a negative one (hipBLASLt's `getIndexFromAlgo`).
pub(crate) fn algo_index(a: &hipblasLtMatmulAlgo_t) -> c_int {
    c_int::from_le_bytes([a.data[0], a.data[1], a.data[2], a.data[3]]).max(-1)
}

/// The workspace `algo` needs for the problem the descriptors describe, or the status saying it cannot run it.
///
/// # Safety
/// The handle, descriptor and layouts are live hipBLASLt (cuBLASLt) objects.
pub(crate) unsafe fn algo_check(
    handle: hipblasLtHandle_t,
    desc: hipblasLtMatmulDesc_t,
    layouts: [hipblasLtMatrixLayout_t; 4],
    algo: &hipblasLtMatmulAlgo_t,
) -> Result<usize, u32> {
    // zlocm's kernel runs every product it can describe, without workspace; cuBLASLt's configurations run none that
    // needs it.
    if algo_index(algo) == own::OWN_INDEX {
        // SAFETY: the caller's live descriptors; nothing is read through the null data.
        return unsafe { own::describe(desc, layouts, null(), null(), [null(); 4]) }.map(|_| 0);
    }
    if own::needs_own(desc) {
        return Err(HIPBLAS_STATUS_NOT_SUPPORTED);
    }
    let a = lt_algo(handle, desc, layouts, algo)?;
    let mut r = lt::HeuristicResult::default();
    let [la, lb, lc, ld] = layouts;
    match lt_call!(cublasLtMatmulAlgoCheck(handle, desc.cast(), la.cast(), lb.cast(), lc.cast(), ld.cast(), &a, &mut r))
    {
        HIPBLAS_STATUS_SUCCESS => Ok(r.workspace_size),
        s => Err(s),
    }
}

unsafe fn hipblasLtMatmulAlgoGetHeuristic_lt(
    handle: hipblasLtHandle_t,
    desc: hipblasLtMatmulDesc_t,
    a: hipblasLtMatrixLayout_t,
    b: hipblasLtMatrixLayout_t,
    c: hipblasLtMatrixLayout_t,
    d: hipblasLtMatrixLayout_t,
    pref: hipblasLtMatmulPreference_t,
    requested: c_int,
    results: *mut hipblasLtMatmulHeuristicResult_t,
    returned: *mut c_int,
) -> hipblasStatus_t::Type {
    if results.is_null() || returned.is_null() || requested < 1 {
        return HIPBLAS_STATUS_INVALID_VALUE;
    }
    // One algorithm, zlocm's kernel, when it can run the product (writing the result); else the status saying why.
    let own_result = || {
        // SAFETY: the caller's live descriptors; nothing is read through the null data.
        unsafe { own::describe(desc, [a, b, c, d], null(), null(), [null(); 4]) }?;
        // SAFETY: the caller's array of at least one result, and count.
        unsafe {
            results.write(hipblasLtMatmulHeuristicResult_t {
                algo: own_algo(),
                workspaceSize: 0,
                state: HIPBLAS_STATUS_SUCCESS,
                wavesCount: 1.0,
                reserved: [0; 4],
            });
            *returned = 1;
        }
        Ok::<(), u32>(())
    };
    if own::needs_own(desc) {
        return own_result().err().unwrap_or(HIPBLAS_STATUS_SUCCESS);
    }
    let mut found = vec![lt::HeuristicResult::default(); requested as usize];
    let s = lt_call!(cublasLtMatmulAlgoGetHeuristic(
        handle,
        desc.cast(),
        a.cast(),
        b.cast(),
        c.cast(),
        d.cast(),
        pref.cast(),
        requested,
        found.as_mut_ptr(),
        returned,
    ));
    // A product cuBLASLt has no algorithm for on this GPU (FP8 before sm_89, say), which hipBLASLt computes: zlocm's
    // kernel.
    // SAFETY: cuBLASLt wrote the count when it succeeded.
    if s == HIPBLAS_STATUS_NOT_SUPPORTED || (s == HIPBLAS_STATUS_SUCCESS && unsafe { *returned } == 0) {
        return own_result().map_or(s, |()| HIPBLAS_STATUS_SUCCESS);
    }
    if s != HIPBLAS_STATUS_SUCCESS {
        return s;
    }
    // SAFETY: cuBLASLt wrote the count.
    let n = unsafe { *returned }.clamp(0, requested) as usize;
    let Ok(lt) = cublaslt() else { return HIPBLAS_STATUS_NOT_INITIALIZED };
    // Every algorithm cuBLASLt 13 returns has an index; one a later cuBLASLt's fields would not fit is left out.
    let kept: Vec<_> =
        found[..n].iter().filter_map(|r| Some((r, algo_to_hip(lt, &r.algo, r.workspace_size)?))).collect();
    // SAFETY: the caller's count.
    unsafe { *returned = kept.len() as c_int };
    for (k, (r, algo)) in kept.into_iter().enumerate() {
        let out = hipblasLtMatmulHeuristicResult_t {
            algo,
            workspaceSize: r.workspace_size,
            state: convert::status(r.state),
            wavesCount: r.waves_count,
            reserved: [0; 4],
        };
        // SAFETY: the caller's array of `requested` results; `k < n <= requested`.
        unsafe { results.add(k).write(out) };
    }
    HIPBLAS_STATUS_SUCCESS
}

unsafe fn hipblasLtMatmul_lt(
    handle: hipblasLtHandle_t,
    desc: hipblasLtMatmulDesc_t,
    alpha: *const c_void,
    a: *const c_void,
    a_layout: hipblasLtMatrixLayout_t,
    b: *const c_void,
    b_layout: hipblasLtMatrixLayout_t,
    beta: *const c_void,
    c: *const c_void,
    c_layout: hipblasLtMatrixLayout_t,
    d: *mut c_void,
    d_layout: hipblasLtMatrixLayout_t,
    algo: *const hipblasLtMatmulAlgo_t,
    workspace: *mut c_void,
    workspace_size: usize,
    stream: hipStream_t,
) -> hipblasStatus_t::Type {
    let layouts = [a_layout, b_layout, c_layout, d_layout];
    // rocBLASLt's checks of the epilogue's arguments, whichever library runs the product.
    if let Ok(lt) = cublaslt()
        && let Some(l) = own::layout(lt, d_layout)
        && let Err(s) = own::check(desc, l.rows, l.cols)
    {
        return s;
    }
    // SAFETY: the caller's algorithm, if any.
    let own_algo = unsafe { algo.as_ref() }.map(algo_index) == Some(own::OWN_INDEX);
    if own_algo || (algo.is_null() && own::needs_own(desc)) {
        // SAFETY: the caller's descriptors, scalars and data.
        let (p, kind) = match unsafe { own::describe(desc, layouts, alpha, beta, [a, b, c, d.cast_const()]) } {
            Ok(v) => v,
            Err(s) => return s,
        };
        // SAFETY: as above.
        return match unsafe { own::run_one(&p, &kind, stream.cast()) } {
            Ok(()) => HIPBLAS_STATUS_SUCCESS,
            Err(s) => s,
        };
    }
    if own::needs_own(desc) {
        return HIPBLAS_STATUS_NOT_SUPPORTED;
    }
    // No algorithm: cuBLASLt picks one, as hipBLASLt does.
    // SAFETY: the caller's algorithm, if any.
    let algo = match unsafe { algo.as_ref() } {
        None => None,
        Some(h) => match lt_algo(handle, desc, [a_layout, b_layout, c_layout, d_layout], h) {
            Ok(a) => Some(a),
            Err(s) => return s,
        },
    };
    crate::perf::record(handle, desc, [a_layout, b_layout, c_layout, d_layout], algo, workspace_size);
    let algo_ptr = algo.as_ref().map_or(std::ptr::null(), std::ptr::from_ref);
    let s = lt_call!(cublasLtMatmul(
        handle,
        desc.cast(),
        alpha,
        a,
        a_layout.cast(),
        b,
        b_layout.cast(),
        beta,
        c,
        c_layout.cast(),
        d,
        d_layout.cast(),
        algo_ptr,
        workspace,
        workspace_size,
        stream.cast(),
    ));
    // Without an algorithm, a product cuBLASLt has none for on this GPU runs on zlocm's kernel (cuBLASLt refused it
    // before launching anything).
    if s == HIPBLAS_STATUS_NOT_SUPPORTED && algo.is_none() {
        // SAFETY: the caller's descriptors, scalars and data.
        if let Ok((p, kind)) = unsafe { own::describe(desc, layouts, alpha, beta, [a, b, c, d.cast_const()]) } {
            // SAFETY: as above.
            return unsafe { own::run_one(&p, &kind, stream.cast()) }.err().unwrap_or(HIPBLAS_STATUS_SUCCESS);
        }
    }
    s
}

pub unsafe fn hipblasLtMatrixTransformDescCreate(
    desc: *mut hipblasLtMatrixTransformDesc_t,
    scale: hipDataType::Type,
) -> hipblasStatus_t::Type {
    let Some(scale) = convert::data_type(scale) else { return convert::refused_data_type(scale) };
    lt_call!(cublasLtMatrixTransformDescCreate(desc.cast(), scale))
}

pub unsafe fn hipblasLtMatrixTransformDescDestroy(desc: hipblasLtMatrixTransformDesc_t) -> hipblasStatus_t::Type {
    lt_call!(cublasLtMatrixTransformDescDestroy(desc.cast()))
}

pub unsafe fn hipblasLtMatrixTransformDescSetAttribute(
    desc: hipblasLtMatrixTransformDesc_t,
    attr: hipblasLtMatrixTransformDescAttributes_t::Type,
    buf: *const c_void,
    size: usize,
) -> hipblasStatus_t::Type {
    let Some((a, value)) = convert::transform_attribute(attr) else { return HIPBLAS_STATUS_INVALID_VALUE };
    let set = |p, n| lt_call!(cublasLtMatrixTransformDescSetAttribute(desc.cast(), a, p, n));
    // SAFETY: the caller's buffer of `size` bytes.
    unsafe { set_attribute(value, buf, size, set) }
}

pub unsafe fn hipblasLtMatrixTransformDescGetAttribute(
    desc: hipblasLtMatrixTransformDesc_t,
    attr: hipblasLtMatrixTransformDescAttributes_t::Type,
    buf: *mut c_void,
    size: usize,
    written: *mut usize,
) -> hipblasStatus_t::Type {
    let Some((a, value)) = convert::transform_attribute(attr) else { return HIPBLAS_STATUS_INVALID_VALUE };
    let get = || lt_call!(cublasLtMatrixTransformDescGetAttribute(desc.cast(), a, buf, size, written));
    // SAFETY: the caller's buffer of `size` bytes.
    unsafe { get_attribute(value, buf, size, get) }
}

pub unsafe fn hipblasLtMatrixTransform(
    handle: hipblasLtHandle_t,
    desc: hipblasLtMatrixTransformDesc_t,
    alpha: *const c_void,
    a: *const c_void,
    a_layout: hipblasLtMatrixLayout_t,
    beta: *const c_void,
    b: *const c_void,
    b_layout: hipblasLtMatrixLayout_t,
    c: *mut c_void,
    c_layout: hipblasLtMatrixLayout_t,
    stream: hipStream_t,
) -> hipblasStatus_t::Type {
    lt_call!(cublasLtMatrixTransform(
        handle,
        desc.cast(),
        alpha,
        a,
        a_layout.cast(),
        beta,
        b,
        b_layout.cast(),
        c,
        c_layout.cast(),
        stream.cast(),
    ))
}

/// The architecture zlocm presents (`ZLOCM_ARCH`, gfx950 by default), in storage from `malloc`.
pub unsafe fn hipblasLtGetArchName(name: *mut *mut c_char) -> hipblasStatus_t::Type {
    if name.is_null() {
        return HIPBLAS_STATUS_INVALID_VALUE;
    }
    let arch = std::env::var("ZLOCM_ARCH").ok().filter(|a| !a.is_empty()).unwrap_or_else(|| "gfx950".into());
    unsafe extern "C" {
        fn malloc(size: usize) -> *mut c_void;
    }
    // SAFETY: storage for the name and its terminator, written whole.
    unsafe {
        let p = malloc(arch.len() + 1).cast::<c_char>();
        if p.is_null() {
            return HIPBLAS_STATUS_ALLOC_FAILED;
        }
        std::ptr::copy_nonoverlapping(arch.as_ptr().cast(), p, arch.len());
        p.add(arch.len()).write(0);
        name.write(p);
    }
    HIPBLAS_STATUS_SUCCESS
}

// hipBLASLt's benchmark client settings, which tune how its client times its own kernels: zlocm has none to time
// and ignores them. Its measurements are `perf`'s.
pub fn hipblasltSetFlushValue(_flush: bool) {}

pub fn hipblasltSetRotatingBufferSizeValue(_size: c_int) {}

pub fn hipblasltSetColdIterationsValue(_n: c_int) {}

pub fn hipblasltSetHotIterationsValue(_n: c_int) {}

pub fn hipblasltGetTotalGranularityValue() -> f64 {
    perf::perf().total_granularity
}

pub fn hipblasltGetTilesPerCuValue() -> f64 {
    perf::perf().tiles_per_cu
}

pub fn hipblasltGetTile0Granularity() -> f64 {
    perf::perf().tile0_granularity
}

pub fn hipblasltGetTile1Granularity() -> f64 {
    perf::perf().tile1_granularity
}

pub fn hipblasltGetCuGranularity() -> f64 {
    perf::perf().cu_granularity
}

pub fn hipblasltGetWaveGranularity() -> f64 {
    perf::perf().wave_granularity
}

pub fn hipblasltGetCUs() -> c_int {
    perf::perf().cus
}

pub fn hipblasltGetMemReadBytes() -> usize {
    perf::perf().mem_read_bytes
}

pub fn hipblasltGetMemWriteBytesD() -> usize {
    perf::perf().mem_write_bytes_d
}

// ---------------------------------------------------------------------------------------------------------------
// ROCm's own library beside cuBLASLt (`real`): each object zlocm makes has its shadow there, made and set with the
// caller's values once cuBLASLt took them; the algorithms are AMD's.

pub unsafe fn hipblasLtDestroy(handle: hipblasLtHandle_t) -> hipblasStatus_t::Type {
    real::handle_destroyed(handle);
    // SAFETY: the caller's handle.
    unsafe { hipblasLtDestroy_lt(handle) }
}

pub unsafe fn hipblasLtMatrixLayoutCreate(
    layout: *mut hipblasLtMatrixLayout_t,
    ty: hipDataType::Type,
    rows: u64,
    cols: u64,
    ld: i64,
) -> hipblasStatus_t::Type {
    // SAFETY: the caller's arguments.
    let s = unsafe { hipblasLtMatrixLayoutCreate_lt(layout, ty, rows, cols, ld) };
    if s == HIPBLAS_STATUS_SUCCESS {
        // SAFETY: cuBLASLt wrote the new layout.
        real::layout_created(unsafe { *layout }.cast(), ty, rows, cols, ld);
    }
    s
}

pub unsafe fn hipblasLtMatrixLayoutDestroy(layout: hipblasLtMatrixLayout_t) -> hipblasStatus_t::Type {
    real::layout_destroyed(layout.cast());
    // SAFETY: the caller's layout.
    unsafe { hipblasLtMatrixLayoutDestroy_lt(layout) }
}

pub unsafe fn hipblasLtMatrixLayoutSetAttribute(
    layout: hipblasLtMatrixLayout_t,
    attr: hipblasLtMatrixLayoutAttribute_t::Type,
    buf: *const c_void,
    size: usize,
) -> hipblasStatus_t::Type {
    // SAFETY: the caller's arguments.
    let s = unsafe { hipblasLtMatrixLayoutSetAttribute_lt(layout, attr, buf, size) };
    if s == HIPBLAS_STATUS_SUCCESS {
        // SAFETY: the caller's buffer of `size` bytes.
        unsafe { real::layout_set(layout.cast(), attr, buf, size) };
    }
    s
}

pub unsafe fn hipblasLtMatmulDescCreate(
    desc: *mut hipblasLtMatmulDesc_t,
    compute: hipblasComputeType_t::Type,
    scale: hipDataType::Type,
) -> hipblasStatus_t::Type {
    // SAFETY: the caller's arguments.
    let s = unsafe { hipblasLtMatmulDescCreate_lt(desc, compute, scale) };
    if s == HIPBLAS_STATUS_SUCCESS {
        // SAFETY: cuBLASLt wrote the new descriptor.
        real::desc_created(unsafe { *desc }.cast(), compute, scale);
    }
    s
}

pub unsafe fn hipblasLtMatmulDescDestroy(desc: hipblasLtMatmulDesc_t) -> hipblasStatus_t::Type {
    real::desc_destroyed(desc.cast());
    // SAFETY: the caller's descriptor.
    unsafe { hipblasLtMatmulDescDestroy_lt(desc) }
}

pub unsafe fn hipblasLtMatmulDescSetAttribute(
    desc: hipblasLtMatmulDesc_t,
    attr: hipblasLtMatmulDescAttributes_t::Type,
    buf: *const c_void,
    size: usize,
) -> hipblasStatus_t::Type {
    // SAFETY: the caller's arguments.
    let s = unsafe { hipblasLtMatmulDescSetAttribute_lt(desc, attr, buf, size) };
    if s == HIPBLAS_STATUS_SUCCESS {
        // SAFETY: the caller's buffer of `size` bytes.
        unsafe { real::desc_set(desc.cast(), attr, buf, size) };
    }
    s
}

pub unsafe fn hipblasLtMatmulPreferenceCreate(pref: *mut hipblasLtMatmulPreference_t) -> hipblasStatus_t::Type {
    // SAFETY: the caller's pointer.
    let s = unsafe { hipblasLtMatmulPreferenceCreate_lt(pref) };
    if s == HIPBLAS_STATUS_SUCCESS {
        // SAFETY: cuBLASLt wrote the new preference.
        real::pref_created(unsafe { *pref }.cast());
    }
    s
}

pub unsafe fn hipblasLtMatmulPreferenceDestroy(pref: hipblasLtMatmulPreference_t) -> hipblasStatus_t::Type {
    real::pref_destroyed(pref.cast());
    // SAFETY: the caller's preference.
    unsafe { hipblasLtMatmulPreferenceDestroy_lt(pref) }
}

pub unsafe fn hipblasLtMatmulPreferenceSetAttribute(
    pref: hipblasLtMatmulPreference_t,
    attr: hipblasLtMatmulPreferenceAttributes_t::Type,
    buf: *const c_void,
    size: usize,
) -> hipblasStatus_t::Type {
    // SAFETY: the caller's arguments.
    let s = unsafe { hipblasLtMatmulPreferenceSetAttribute_lt(pref, attr, buf, size) };
    if s == HIPBLAS_STATUS_SUCCESS {
        // SAFETY: the caller's buffer of `size` bytes.
        unsafe { real::pref_set(pref.cast(), attr, buf, size) };
    }
    s
}

/// hipBLASLt's heuristic: AMD's (`real`), on gfx950; zlocm's own over cuBLASLt's (`algo`) where ROCm has no library.
pub unsafe fn hipblasLtMatmulAlgoGetHeuristic(
    handle: hipblasLtHandle_t,
    desc: hipblasLtMatmulDesc_t,
    a: hipblasLtMatrixLayout_t,
    b: hipblasLtMatrixLayout_t,
    c: hipblasLtMatrixLayout_t,
    d: hipblasLtMatrixLayout_t,
    pref: hipblasLtMatmulPreference_t,
    requested: c_int,
    results: *mut hipblasLtMatmulHeuristicResult_t,
    returned: *mut c_int,
) -> hipblasStatus_t::Type {
    match real::amd() {
        Err(s) => s,
        // SAFETY: the caller's objects and results.
        Ok(Some(l)) => unsafe {
            l.heuristic(handle, desc.cast(), [a, b, c, d].map(|x| x.cast()), pref.cast(), requested, results, returned)
        },
        // SAFETY: as above.
        Ok(None) => unsafe {
            hipblasLtMatmulAlgoGetHeuristic_lt(handle, desc, a, b, c, d, pref, requested, results, returned)
        },
    }
}

/// hipBLASLt's product. With `ZLOCM_TENSILE=1`, ROCm's own library runs it with the algorithm given (else its
/// heuristic's), on Tensile's kernels. Otherwise an AMD algorithm, valid for the problem (`real`), names the
/// solution and cuBLASLt (or zlocm's kernel, for what cuBLASLt cannot do) computes it; zlocm's kernel's index
/// (`own::OWN_INDEX`) asks for that kernel.
pub unsafe fn hipblasLtMatmul(
    handle: hipblasLtHandle_t,
    desc: hipblasLtMatmulDesc_t,
    alpha: *const c_void,
    a: *const c_void,
    a_layout: hipblasLtMatrixLayout_t,
    b: *const c_void,
    b_layout: hipblasLtMatrixLayout_t,
    beta: *const c_void,
    c: *const c_void,
    c_layout: hipblasLtMatrixLayout_t,
    d: *mut c_void,
    d_layout: hipblasLtMatrixLayout_t,
    algo: *const hipblasLtMatmulAlgo_t,
    workspace: *mut c_void,
    workspace_size: usize,
    stream: hipStream_t,
) -> hipblasStatus_t::Type {
    let layouts = [a_layout, b_layout, c_layout, d_layout];
    // SAFETY: the caller's algorithm, if any.
    let given = unsafe { algo.as_ref() };
    let own_index = given.map(algo_index) == Some(own::OWN_INDEX);
    if let Some(l) = real::exact()
        && !own_index
    {
        // SAFETY: the caller's objects, scalars, data and workspace.
        return unsafe {
            l.matmul(
                handle,
                desc.cast(),
                layouts.map(|x| x.cast()),
                alpha,
                beta,
                [a, b, c, d.cast_const()],
                algo,
                workspace,
                workspace_size,
                stream.cast(),
            )
        };
    }
    let mut algo = algo;
    if let Some(g) = given
        && !own_index
    {
        match real::amd() {
            Err(s) => return s,
            Ok(Some(l)) => {
                // AMD's algorithm, as hipBLASLt checks it: one its library has for the problem, whose workspace fits.
                // SAFETY: the caller's objects.
                match unsafe { l.supported(handle, desc.cast(), layouts.map(|x| x.cast()), g) } {
                    Ok(need) if need <= workspace_size => {}
                    Ok(_) => return HIPBLAS_STATUS_INVALID_VALUE,
                    Err(s) => return s,
                }
                // cuBLASLt picks its own algorithm for the product.
                algo = null();
            }
            Ok(None) => {}
        }
    }
    // SAFETY: the caller's arguments.
    unsafe {
        hipblasLtMatmul_lt(
            handle,
            desc,
            alpha,
            a,
            a_layout,
            b,
            b_layout,
            beta,
            c,
            c_layout,
            d,
            d_layout,
            algo,
            workspace,
            workspace_size,
            stream,
        )
    }
}
