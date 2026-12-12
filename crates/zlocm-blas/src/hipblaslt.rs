//! The implemented hipBLASLt functions, on cuBLASLt. Handles, descriptors, layouts and preferences are cuBLASLt's
//! own pointers, passed through; streams and device pointers are CUDA's already (libamdhip64 passes them through).
//! A data type, compute type or attribute hipBLASLt does not know is `HIPBLAS_STATUS_INVALID_VALUE`, as hipBLASLt
//! answers; one it knows that cuBLASLt has no counterpart of (`_EXT` attributes and epilogues, FNUZ types, AMD's
//! orders) is `HIPBLAS_STATUS_NOT_SUPPORTED`.
#![allow(non_snake_case, clippy::missing_safety_doc, clippy::too_many_arguments)]

use crate::convert::{self, Value};
use crate::nv::{self as lt, Lt};
use crate::perf;
use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_void};
use std::sync::Mutex;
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

pub unsafe fn hipblasLtGetVersion(_handle: hipblasLtHandle_t, version: Option<&mut c_int>) -> hipblasStatus_t::Type {
    let Some(version) = version else { return HIPBLAS_STATUS_INVALID_VALUE };
    // SAFETY: the caller's pointer to an int.
    *version = VERSION;
    HIPBLAS_STATUS_SUCCESS
}

pub unsafe fn hipblasLtGetGitRevision(_handle: hipblasLtHandle_t, rev: *mut c_char) -> hipblasStatus_t::Type {
    if rev.is_null() {
        return HIPBLAS_STATUS_INVALID_VALUE;
    }
    let text = c"zlocm";
    // SAFETY: the caller's buffer, which hipBLASLt fills with a revision of this length at most.
    unsafe { std::ptr::copy_nonoverlapping(text.as_ptr(), rev, text.count_bytes() + 1) };
    HIPBLAS_STATUS_SUCCESS
}

pub unsafe fn hipblasLtCreate(handle: *mut hipblasLtHandle_t) -> hipblasStatus_t::Type {
    lt_call!(cublasLtCreate(handle.cast()))
}

pub unsafe fn hipblasLtDestroy(handle: hipblasLtHandle_t) -> hipblasStatus_t::Type {
    lt_call!(cublasLtDestroy(handle))
}

pub unsafe fn hipblasLtMatrixLayoutCreate(
    layout: *mut hipblasLtMatrixLayout_t,
    ty: hipDataType::Type,
    rows: u64,
    cols: u64,
    ld: i64,
) -> hipblasStatus_t::Type {
    let Some(ty) = convert::data_type(ty) else { return convert::refused_data_type(ty) };
    lt_call!(cublasLtMatrixLayoutCreate(layout.cast(), ty, rows, cols, ld))
}

pub unsafe fn hipblasLtMatrixLayoutDestroy(layout: hipblasLtMatrixLayout_t) -> hipblasStatus_t::Type {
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

pub unsafe fn hipblasLtMatrixLayoutSetAttribute(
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

pub unsafe fn hipblasLtMatmulDescCreate(
    desc: *mut hipblasLtMatmulDesc_t,
    compute: hipblasComputeType_t::Type,
    scale: hipDataType::Type,
) -> hipblasStatus_t::Type {
    let Some(scale) = convert::data_type(scale) else { return convert::refused_data_type(scale) };
    let Some(compute) = convert::compute_type(compute) else {
        return convert::refused_compute(compute);
    };
    lt_call!(cublasLtMatmulDescCreate(desc.cast(), compute, scale))
}

/// The status of a matmul descriptor attribute cuBLASLt has no counterpart of.
fn unmapped_desc_attribute(attr: u32) -> u32 {
    use zlocm_blas_sys::hipblasLtMatmulDescAttributes_t::*;
    if (HIPBLASLT_MATMUL_DESC_COMPUTE_INPUT_TYPE_A_EXT..=HIPBLASLT_MATMUL_DESC_EPILOGUE_ACT_ARG1_EXT).contains(&attr) {
        HIPBLAS_STATUS_NOT_SUPPORTED
    } else {
        HIPBLAS_STATUS_INVALID_VALUE
    }
}

pub unsafe fn hipblasLtMatmulDescDestroy(desc: hipblasLtMatmulDesc_t) -> hipblasStatus_t::Type {
    lt_call!(cublasLtMatmulDescDestroy(desc.cast()))
}

pub unsafe fn hipblasLtMatmulDescSetAttribute(
    desc: hipblasLtMatmulDesc_t,
    attr: hipblasLtMatmulDescAttributes_t::Type,
    buf: *const c_void,
    size: usize,
) -> hipblasStatus_t::Type {
    let Some((a, value)) = convert::desc_attribute(attr) else { return unmapped_desc_attribute(attr) };
    let set = |p, n| lt_call!(cublasLtMatmulDescSetAttribute(desc.cast(), a, p, n));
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
    let Some((a, value)) = convert::desc_attribute(attr) else { return unmapped_desc_attribute(attr) };
    let get = || lt_call!(cublasLtMatmulDescGetAttribute(desc.cast(), a, buf, size, written));
    // SAFETY: the caller's buffer of `size` bytes.
    unsafe { get_attribute(value, buf, size, get) }
}

pub unsafe fn hipblasLtMatmulPreferenceCreate(pref: *mut hipblasLtMatmulPreference_t) -> hipblasStatus_t::Type {
    lt_call!(cublasLtMatmulPreferenceCreate(pref.cast()))
}

pub unsafe fn hipblasLtMatmulPreferenceDestroy(pref: hipblasLtMatmulPreference_t) -> hipblasStatus_t::Type {
    lt_call!(cublasLtMatmulPreferenceDestroy(pref.cast()))
}

// Preference attributes (search mode, maximum workspace) have the same values in both.
pub unsafe fn hipblasLtMatmulPreferenceSetAttribute(
    pref: hipblasLtMatmulPreference_t,
    attr: hipblasLtMatmulPreferenceAttributes_t::Type,
    buf: *const c_void,
    size: usize,
) -> hipblasStatus_t::Type {
    lt_call!(cublasLtMatmulPreferenceSetAttribute(pref.cast(), attr, buf, size))
}

pub unsafe fn hipblasLtMatmulPreferenceGetAttribute(
    pref: hipblasLtMatmulPreference_t,
    attr: hipblasLtMatmulPreferenceAttributes_t::Type,
    buf: *mut c_void,
    size: usize,
    written: *mut usize,
) -> hipblasStatus_t::Type {
    lt_call!(cublasLtMatmulPreferenceGetAttribute(pref.cast(), attr, buf, size, written))
}

/// The cuBLASLt algorithms heuristics returned, each once: a hipBLASLt algorithm (16 bytes and a workspace size)
/// cannot hold cuBLASLt's 64 bytes, so it holds an index here.
static ALGOS: Mutex<Option<Algos>> = Mutex::new(None);

/// The algorithms by index with the largest workspace heuristics gave each, and the index of each.
type Algos = (Vec<(lt::Algo, usize)>, HashMap<lt::Algo, u32>);

/// Marks a hipBLASLt algorithm that holds an index into `ALGOS`.
const ALGO_TAG: [u8; 4] = *b"zlcm";

/// The hipBLASLt algorithm standing for `a`.
fn algo_to_hip(a: &lt::Algo, workspace: usize) -> hipblasLtMatmulAlgo_t {
    let mut algos = ALGOS.lock().unwrap_or_else(|e| e.into_inner());
    let (list, index) = algos.get_or_insert_with(Default::default);
    let k = *index.entry(*a).or_insert_with(|| {
        list.push((*a, 0));
        list.len() as u32 - 1
    });
    let seen = &mut list[k as usize].1;
    *seen = (*seen).max(workspace);
    algo_at(k, workspace)
}

/// The hipBLASLt algorithm for index `k` of `ALGOS`.
fn algo_at(k: u32, workspace: usize) -> hipblasLtMatmulAlgo_t {
    let mut data = [0u8; 16];
    data[..4].copy_from_slice(&ALGO_TAG);
    data[4..8].copy_from_slice(&k.to_le_bytes());
    hipblasLtMatmulAlgo_t { data, max_workspace_bytes: workspace }
}

/// The cuBLASLt algorithm a hipBLASLt one stands for, if it is one of `algo_to_hip`'s.
pub(crate) fn algo_from_hip(a: &hipblasLtMatmulAlgo_t) -> Option<lt::Algo> {
    if a.data[..4] != ALGO_TAG {
        return None;
    }
    let k = u32::from_le_bytes(a.data[4..8].try_into().ok()?);
    let algos = ALGOS.lock().unwrap_or_else(|e| e.into_inner());
    algos.as_ref()?.0.get(k as usize).map(|&(a, _)| a)
}

/// The index of a hipBLASLt algorithm `algo_to_hip` made.
pub(crate) fn algo_index(a: &hipblasLtMatmulAlgo_t) -> Option<u32> {
    algo_from_hip(a)?;
    a.data[4..8].try_into().ok().map(u32::from_le_bytes)
}

/// The hipBLASLt algorithm of an index `algo_index` gave, with the largest workspace heuristics gave it.
pub(crate) fn algo_of_index(k: u32) -> Option<hipblasLtMatmulAlgo_t> {
    let algos = ALGOS.lock().unwrap_or_else(|e| e.into_inner());
    let &(_, workspace) = algos.as_ref()?.0.get(k as usize)?;
    Some(algo_at(k, workspace))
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
    let Some(a) = algo_from_hip(algo) else { return Err(HIPBLAS_STATUS_INVALID_VALUE) };
    let mut r = lt::HeuristicResult::default();
    let [la, lb, lc, ld] = layouts;
    match lt_call!(cublasLtMatmulAlgoCheck(handle, desc.cast(), la.cast(), lb.cast(), lc.cast(), ld.cast(), &a, &mut r))
    {
        HIPBLAS_STATUS_SUCCESS => Ok(r.workspace_size),
        s => Err(s),
    }
}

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
    if results.is_null() || returned.is_null() || requested < 1 {
        return HIPBLAS_STATUS_INVALID_VALUE;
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
    if s != HIPBLAS_STATUS_SUCCESS {
        return s;
    }
    // SAFETY: cuBLASLt wrote the count.
    let n = unsafe { *returned }.clamp(0, requested) as usize;
    for (k, r) in found[..n].iter().enumerate() {
        let out = hipblasLtMatmulHeuristicResult_t {
            algo: algo_to_hip(&r.algo, r.workspace_size),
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
    // No algorithm: cuBLASLt picks one, as hipBLASLt does.
    // SAFETY: the caller's algorithm, if any.
    let algo = match unsafe { algo.as_ref() } {
        None => None,
        Some(h) => match algo_from_hip(h) {
            Some(a) => Some(a),
            None => return HIPBLAS_STATUS_INVALID_VALUE,
        },
    };
    crate::perf::record(handle, desc, [a_layout, b_layout, c_layout, d_layout], algo, workspace_size);
    let algo_ptr = algo.as_ref().map_or(std::ptr::null(), std::ptr::from_ref);
    lt_call!(cublasLtMatmul(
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
    ))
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

// Exported by hipBLASLt without a declaration in its headers.
#[unsafe(export_name = "hipblaslt_abort")]
extern "C" fn hipblaslt_abort() {
    std::process::abort()
}
