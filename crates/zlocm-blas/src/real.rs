//! ROCm 7.2.4's own libhipblaslt beside zlocm's: every algorithm hipBLASLt answers with (heuristics, `getAllAlgos`,
//! `getAlgosFromIndex`, the supported and tuned checks, workspace sizes, solution and kernel names) is AMD's
//! TensileLite's, from AMD's host code over its gfx950 libraries, so solution indices are gfx950's exactly; zlocm
//! runs the products (`hipblaslt.rs`) on cuBLASLt or its own kernel, unless `ZLOCM_TENSILE=1` asks for ROCm's own
//! (`exact`): then the real library runs them, on Tensile's kernels, which zlocm's HIP translates.
//!
//! Every hipBLASLt object zlocm makes has a shadow in the real library, made and set with the same calls (the
//! caller's values, as hipBLASLt takes them) once zlocm's own call succeeded: handles (made on first use),
//! descriptors, layouts and preferences. The real library is ROCm's package's (zlocm-cli's `HIPBLASLT`), renamed
//! `libhipblaslt.rocm` so that it is not taken for zlocm's: `ZLOCM_HIPBLASLT` (a path), else beside zlocm's build in
//! `rocm/`, else /zlocm/rocm; opened with `RTLD_DEEPBIND`, so that its calls to hipBLASLt's functions stay its own.
//! ROCm 7.2.4 has no gfx1250 library: there (`ZLOCM_ARCH=gfx1250`) zlocm's own answers stand (`algo.rs`).
//! Without the library, the answers that are AMD's fail (`HIPBLAS_STATUS_NOT_INITIALIZED`), saying so once.

use crate::ext::{CxxString, Vector};
use libloading::os::unix::Symbol;
use std::collections::HashMap;
use std::ffi::{c_int, c_void};
use std::sync::{Mutex, OnceLock};
use zlocm_blas_sys::hipblasStatus_t::*;
use zlocm_blas_sys::{hipblasLtMatmulAlgo_t, hipblasLtMatmulHeuristicResult_t};

type H = *mut c_void;
type S = u32;
type Results = Vector<hipblasLtMatmulHeuristicResult_t>;

/// The functions of the real library zlocm calls: hipBLASLt's C functions and hipblaslt_ext's C++ ones (by their
/// Itanium names; a `std::string` result is written to the first argument).
#[allow(clippy::type_complexity)]
pub struct Lib {
    create: unsafe extern "C" fn(*mut H) -> S,
    destroy: unsafe extern "C" fn(H) -> S,
    desc_create: unsafe extern "C" fn(*mut H, u32, u32) -> S,
    desc_destroy: unsafe extern "C" fn(H) -> S,
    desc_set: unsafe extern "C" fn(H, u32, *const c_void, usize) -> S,
    layout_create: unsafe extern "C" fn(*mut H, u32, u64, u64, i64) -> S,
    layout_destroy: unsafe extern "C" fn(H) -> S,
    layout_set: unsafe extern "C" fn(H, u32, *const c_void, usize) -> S,
    pref_create: unsafe extern "C" fn(*mut H) -> S,
    pref_destroy: unsafe extern "C" fn(H) -> S,
    pref_set: unsafe extern "C" fn(H, u32, *const c_void, usize) -> S,
    heuristic: unsafe extern "C" fn(H, H, H, H, H, H, H, c_int, *mut hipblasLtMatmulHeuristicResult_t, *mut c_int) -> S,
    matmul: unsafe extern "C" fn(
        H,
        H,
        *const c_void,
        *const c_void,
        H,
        *const c_void,
        H,
        *const c_void,
        *const c_void,
        H,
        *mut c_void,
        H,
        *const hipblasLtMatmulAlgo_t,
        *mut c_void,
        usize,
        H,
    ) -> S,
    all_algos: unsafe extern "C" fn(H, u32, u32, u32, u32, u32, u32, u32, u32, *mut Results) -> S,
    algos_from_index: unsafe extern "C" fn(H, *mut Vector<c_int>, *mut Results) -> S,
    is_supported: unsafe extern "C" fn(
        H,
        H,
        *const c_void,
        H,
        H,
        *const c_void,
        H,
        H,
        *mut hipblasLtMatmulAlgo_t,
        *mut usize,
    ) -> S,
    is_tuned: unsafe extern "C" fn(H, H, H, H, H, H) -> c_int,
    copy_matmul: unsafe extern "C" fn(H, H) -> S,
    solution_name: unsafe extern "C" fn(*mut CxxString, H, *mut hipblasLtMatmulAlgo_t) -> *mut CxxString,
    kernel_name: unsafe extern "C" fn(*mut CxxString, H, *mut hipblasLtMatmulAlgo_t) -> *mut CxxString,
    gemm_new: unsafe extern "C" fn(
        *mut Instance,
        H,
        H,
        *const c_void,
        *const c_void,
        H,
        *const c_void,
        H,
        *const c_void,
        *const c_void,
        H,
        *mut c_void,
        H,
    ),
    grouped_new: unsafe extern "C" fn(
        *mut Instance,
        H,
        *mut Vector<H>,
        *mut Vector<*mut c_void>,
        *mut Vector<*mut c_void>,
        *mut Vector<H>,
        *mut Vector<*mut c_void>,
        *mut Vector<H>,
        *mut Vector<*mut c_void>,
        *mut Vector<*mut c_void>,
        *mut Vector<H>,
        *mut Vector<*mut c_void>,
        *mut Vector<H>,
    ),
    inst_heuristic: unsafe extern "C" fn(*mut Instance, c_int, *const H, *mut Results) -> S,
    inst_supported: unsafe extern "C" fn(*mut Instance, *mut hipblasLtMatmulAlgo_t, *mut usize) -> S,
    inst_supported_tuned: unsafe extern "C" fn(*mut Instance, *mut hipblasLtMatmulAlgo_t, *mut H, *mut usize) -> S,
    inst_init: unsafe extern "C" fn(*mut Instance, *const hipblasLtMatmulAlgo_t, *mut c_void, bool, H) -> S,
    inst_init_tuned:
        unsafe extern "C" fn(*mut Instance, *const hipblasLtMatmulAlgo_t, *mut H, *mut c_void, bool, H) -> S,
    inst_run: unsafe extern "C" fn(*mut Instance, H, H, H) -> S,
    grouped_run: unsafe extern "C" fn(*mut Instance, *mut c_void, H) -> S,
    pref_new: unsafe extern "C" fn(*mut H),
    pref_drop: unsafe extern "C" fn(*mut H),
    pref_workspace: unsafe extern "C" fn(*mut H, usize),
    tuning_new: unsafe extern "C" fn(*mut H),
    tuning_drop: unsafe extern "C" fn(*mut H),
    tuning_split: unsafe extern "C" fn(*mut H, u16),
    tuning_wgm: unsafe extern "C" fn(*mut H, i16),
}

// SAFETY: hipBLASLt's functions may be called from any thread.
unsafe impl Send for Lib {}
// SAFETY: as above.
unsafe impl Sync for Lib {}

/// Room for a `GemmInstance` of the real library (80 bytes as its header lays it out).
#[repr(C, align(16))]
pub struct Instance([u8; 128]);

/// The real library, loaded once; `None` without one (said once).
pub fn lib() -> Option<&'static Lib> {
    static LIB: OnceLock<Option<Lib>> = OnceLock::new();
    LIB.get_or_init(|| {
        let missing = |why: String| {
            zlocm_entry::warn_once(&format!(
                "zlocm-blas: ROCm 7.2.4's libhipblaslt is missing ({why}; zlocm's build puts it in \
                 target/zlocm/rocm, and ZLOCM_HIPBLASLT names it): hipBLASLt's algorithms, which are AMD's, are \
                 not available"
            ));
        };
        let Some(path) = zlocm_entry::rocm_path("ZLOCM_HIPBLASLT", "libhipblaslt.rocm") else {
            missing("no libhipblaslt.rocm".into());
            return None;
        };
        let deps = ["libamdhip64.so.7", "libamd_comgr.so.3", "libroctx64.so.4", "librocroller.so.1"];
        let lib = match zlocm_entry::open_rocm(&path, &deps) {
            Ok(l) => l,
            Err(e) => {
                missing(e);
                return None;
            }
        };
        macro_rules! f {
            ($name:literal) => {{
                // SAFETY: the real library's function of that name, with the signature its header declares.
                let s: Symbol<_> = match unsafe { lib.get(concat!($name, "\0").as_bytes()) } {
                    Ok(s) => s,
                    Err(e) => {
                        missing(e.to_string());
                        return None;
                    }
                };
                *s
            }};
        }
        Some(Lib {
            create: f!("hipblasLtCreate"),
            destroy: f!("hipblasLtDestroy"),
            desc_create: f!("hipblasLtMatmulDescCreate"),
            desc_destroy: f!("hipblasLtMatmulDescDestroy"),
            desc_set: f!("hipblasLtMatmulDescSetAttribute"),
            layout_create: f!("hipblasLtMatrixLayoutCreate"),
            layout_destroy: f!("hipblasLtMatrixLayoutDestroy"),
            layout_set: f!("hipblasLtMatrixLayoutSetAttribute"),
            pref_create: f!("hipblasLtMatmulPreferenceCreate"),
            pref_destroy: f!("hipblasLtMatmulPreferenceDestroy"),
            pref_set: f!("hipblasLtMatmulPreferenceSetAttribute"),
            heuristic: f!("hipblasLtMatmulAlgoGetHeuristic"),
            matmul: f!("hipblasLtMatmul"),
            all_algos: f!(
                "_ZN13hipblaslt_ext11getAllAlgosEPvNS_8GemmTypeE18hipblasOperation_tS2_11hipDataTypeS3_S3_S3_20hipblasComputeType_tRSt6vectorI33_hipblasLtMatmulHeuristicResult_tSaIS6_EE"
            ),
            algos_from_index: f!(
                "_ZN13hipblaslt_ext17getAlgosFromIndexEPvRSt6vectorIiSaIiEERS1_I33_hipblasLtMatmulHeuristicResult_tSaIS5_EE"
            ),
            is_supported: f!(
                "_ZN13hipblaslt_ext21matmulIsAlgoSupportedEPvP27hipblasLtMatmulDescOpaque_tPKvP29hipblasLtMatrixLayoutOpaque_tS6_S4_S6_S6_R22_hipblasLtMatmulAlgo_tRm"
            ),
            is_tuned: f!(
                "_ZN13hipblaslt_ext13matmulIsTunedEPvP27hipblasLtMatmulDescOpaque_tP29hipblasLtMatrixLayoutOpaque_tS4_S4_S4_"
            ),
            copy_matmul: f!("_ZN13hipblaslt_ext10copyMatmulEP27hipblasLtMatmulDescOpaque_tS1_"),
            solution_name: f!("_ZN13hipblaslt_ext23getSolutionNameFromAlgoB5cxx11EPvR22_hipblasLtMatmulAlgo_t"),
            kernel_name: f!("_ZN13hipblaslt_ext21getKernelNameFromAlgoB5cxx11EPvR22_hipblasLtMatmulAlgo_t"),
            gemm_new: f!(
                "_ZN13hipblaslt_ext4GemmC1EPvP27hipblasLtMatmulDescOpaque_tPKvS5_P29hipblasLtMatrixLayoutOpaque_tS5_S7_S5_S5_S7_S1_S7_"
            ),
            grouped_new: f!(
                "_ZN13hipblaslt_ext11GroupedGemmC1EPvRSt6vectorIP27hipblasLtMatmulDescOpaque_tSaIS4_EERS2_IS1_SaIS1_EESA_RS2_IP29hipblasLtMatrixLayoutOpaque_tSaISC_EESA_SF_SA_SA_SF_SA_SF_"
            ),
            inst_heuristic: f!(
                "_ZN13hipblaslt_ext12GemmInstance16algoGetHeuristicEiRKNS_14GemmPreferenceERSt6vectorI33_hipblasLtMatmulHeuristicResult_tSaIS5_EE"
            ),
            inst_supported: f!("_ZN13hipblaslt_ext12GemmInstance15isAlgoSupportedER22_hipblasLtMatmulAlgo_tRm"),
            inst_supported_tuned: f!(
                "_ZN13hipblaslt_ext12GemmInstance15isAlgoSupportedER22_hipblasLtMatmulAlgo_tRNS_10GemmTuningERm"
            ),
            inst_init: f!("_ZN13hipblaslt_ext12GemmInstance10initializeERK22_hipblasLtMatmulAlgo_tPvbP12ihipStream_t"),
            inst_init_tuned: f!(
                "_ZN13hipblaslt_ext12GemmInstance10initializeERK22_hipblasLtMatmulAlgo_tRNS_10GemmTuningEPvbP12ihipStream_t"
            ),
            inst_run: f!("_ZN13hipblaslt_ext12GemmInstance3runEP12ihipStream_tP11ihipEvent_tS4_"),
            grouped_run: f!("_ZN13hipblaslt_ext11GroupedGemm3runEPvP12ihipStream_t"),
            pref_new: f!("_ZN13hipblaslt_ext14GemmPreferenceC1Ev"),
            pref_drop: f!("_ZN13hipblaslt_ext14GemmPreferenceD1Ev"),
            pref_workspace: f!("_ZN13hipblaslt_ext14GemmPreference20setMaxWorkspaceBytesEm"),
            tuning_new: f!("_ZN13hipblaslt_ext10GemmTuningC1Ev"),
            tuning_drop: f!("_ZN13hipblaslt_ext10GemmTuningD1Ev"),
            tuning_split: f!("_ZN13hipblaslt_ext10GemmTuning9setSplitKEt"),
            tuning_wgm: f!("_ZN13hipblaslt_ext10GemmTuning6setWgmEs"),
        })
    })
    .as_ref()
}

/// Whether AMD's library has solutions for the architecture zlocm presents: gfx950's (ROCm 7.2.4 has none for
/// gfx1250).
pub fn amd_arch() -> bool {
    std::env::var("ZLOCM_ARCH").map_or(true, |a| a.is_empty() || a == "gfx950")
}

/// Where AMD's answers apply: the real library, when the architecture has AMD's solutions; `Err` with the status
/// to return when the library is missing; `Ok(None)` for an architecture without AMD's solutions.
pub fn amd() -> Result<Option<&'static Lib>, u32> {
    if !amd_arch() {
        return Ok(None);
    }
    lib().map(Some).ok_or(HIPBLAS_STATUS_NOT_INITIALIZED)
}

/// Whether products run on ROCm's own library (`ZLOCM_TENSILE=1`, an architecture with AMD's solutions).
pub fn exact() -> Option<&'static Lib> {
    if zlocm_entry::tensile() && amd_arch() { lib() } else { None }
}

// ---------------------------------------------------------------------------------------------------------------
// Shadows

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    Handle,
    Desc,
    Layout,
    Pref,
}

/// zlocm's object (kind, address) to the real library's.
static SHADOWS: Mutex<Option<HashMap<(Kind, usize), usize>>> = Mutex::new(None);

fn with_shadows<R>(f: impl FnOnce(&mut HashMap<(Kind, usize), usize>) -> R) -> R {
    let mut g = SHADOWS.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(HashMap::new))
}

fn shadow(kind: Kind, ours: *mut c_void) -> Option<H> {
    with_shadows(|m| m.get(&(kind, ours as usize)).map(|&p| p as H))
}

fn insert(kind: Kind, ours: *mut c_void, real: H) {
    with_shadows(|m| m.insert((kind, ours as usize), real as usize));
}

fn remove(kind: Kind, ours: *mut c_void) -> Option<H> {
    with_shadows(|m| m.remove(&(kind, ours as usize)).map(|p| p as H))
}

/// The real handle beside zlocm's `h`, made on first use.
pub fn handle(l: &Lib, h: *mut c_void) -> Result<H, u32> {
    // Under the lock: threads sharing a handle share its real one.
    let mut g = SHADOWS.lock().unwrap_or_else(|e| e.into_inner());
    let m = g.get_or_insert_with(HashMap::new);
    if let Some(&r) = m.get(&(Kind::Handle, h as usize)) {
        return Ok(r as H);
    }
    let mut r = std::ptr::null_mut();
    // SAFETY: the real library's handle creation.
    match unsafe { (l.create)(&mut r) } {
        HIPBLAS_STATUS_SUCCESS => {
            m.insert((Kind::Handle, h as usize), r as usize);
            Ok(r)
        }
        s => Err(s),
    }
}

/// cuBLASLt's handles that zlocm's `hipblasLtCreate` gave out, by address, and how many times: cuBLASLt gives the
/// same handle to every creation in a context (counting them), so one real handle stands beside it until the last
/// `hipblasLtDestroy`.
static HANDLES: Mutex<Option<HashMap<usize, usize>>> = Mutex::new(None);

/// Counts a creation of zlocm's handle `h`.
pub fn handle_created(h: *mut c_void) {
    let mut g = HANDLES.lock().unwrap_or_else(|e| e.into_inner());
    *g.get_or_insert_with(HashMap::new).entry(h as usize).or_default() += 1;
}

/// Destroys the real handle beside zlocm's `h`, if one was made, when `h` is destroyed as many times as it was
/// created.
pub fn handle_destroyed(h: *mut c_void) {
    {
        let mut g = HANDLES.lock().unwrap_or_else(|e| e.into_inner());
        let counts = g.get_or_insert_with(HashMap::new);
        if let Some(n) = counts.get_mut(&(h as usize)) {
            *n -= 1;
            if *n > 0 {
                return;
            }
            counts.remove(&(h as usize));
        }
    }
    if let (Some(l), Some(r)) = (lib(), remove(Kind::Handle, h)) {
        // SAFETY: the real handle made for `h`.
        unsafe { (l.destroy)(r) };
    }
}

/// The real descriptor, layout or preference beside zlocm's, or the status to return without one.
fn real(kind: Kind, ours: *mut c_void) -> Result<H, u32> {
    shadow(kind, ours).ok_or(HIPBLAS_STATUS_INVALID_VALUE)
}

pub fn desc(d: *mut c_void) -> Result<H, u32> {
    real(Kind::Desc, d)
}

pub fn layouts(l: [*mut c_void; 4]) -> Result<[H; 4], u32> {
    Ok([real(Kind::Layout, l[0])?, real(Kind::Layout, l[1])?, real(Kind::Layout, l[2])?, real(Kind::Layout, l[3])?])
}

pub fn pref(p: *mut c_void) -> Result<H, u32> {
    real(Kind::Pref, p)
}

/// Makes the real descriptor beside zlocm's new `d`.
pub fn desc_created(d: *mut c_void, compute: u32, scale: u32) {
    let Some(l) = lib() else { return };
    let mut r = std::ptr::null_mut();
    // SAFETY: the real library's; the values are those zlocm's accepted.
    if unsafe { (l.desc_create)(&mut r, compute, scale) } == HIPBLAS_STATUS_SUCCESS {
        insert(Kind::Desc, d, r);
    }
}

pub fn desc_destroyed(d: *mut c_void) {
    if let (Some(l), Some(r)) = (lib(), remove(Kind::Desc, d)) {
        // SAFETY: the real descriptor made for `d`.
        unsafe { (l.desc_destroy)(r) };
    }
}

/// Sets the attribute on the real descriptor beside `d` as on `d` (the caller's hipBLASLt value).
///
/// # Safety
/// `buf` holds `size` bytes.
pub unsafe fn desc_set(d: *mut c_void, attr: u32, buf: *const c_void, size: usize) {
    if let (Some(l), Some(r)) = (lib(), shadow(Kind::Desc, d)) {
        // SAFETY: the caller's value.
        unsafe { (l.desc_set)(r, attr, buf, size) };
    }
}

/// `hipblaslt_ext::copyMatmul` between the real descriptors beside `src` and `dst`.
pub fn desc_copied(src: *mut c_void, dst: *mut c_void) {
    if let (Some(l), Some(s), Some(d)) = (lib(), shadow(Kind::Desc, src), shadow(Kind::Desc, dst)) {
        // SAFETY: two real descriptors.
        unsafe { (l.copy_matmul)(s, d) };
    }
}

pub fn layout_created(lay: *mut c_void, ty: u32, rows: u64, cols: u64, ld: i64) {
    let Some(l) = lib() else { return };
    let mut r = std::ptr::null_mut();
    // SAFETY: the real library's; the values are those zlocm's accepted.
    if unsafe { (l.layout_create)(&mut r, ty, rows, cols, ld) } == HIPBLAS_STATUS_SUCCESS {
        insert(Kind::Layout, lay, r);
    }
}

pub fn layout_destroyed(lay: *mut c_void) {
    if let (Some(l), Some(r)) = (lib(), remove(Kind::Layout, lay)) {
        // SAFETY: the real layout made for `lay`.
        unsafe { (l.layout_destroy)(r) };
    }
}

/// # Safety
/// `buf` holds `size` bytes.
pub unsafe fn layout_set(lay: *mut c_void, attr: u32, buf: *const c_void, size: usize) {
    if let (Some(l), Some(r)) = (lib(), shadow(Kind::Layout, lay)) {
        // SAFETY: the caller's value.
        unsafe { (l.layout_set)(r, attr, buf, size) };
    }
}

pub fn pref_created(p: *mut c_void) {
    let Some(l) = lib() else { return };
    let mut r = std::ptr::null_mut();
    // SAFETY: the real library's.
    if unsafe { (l.pref_create)(&mut r) } == HIPBLAS_STATUS_SUCCESS {
        insert(Kind::Pref, p, r);
    }
}

pub fn pref_destroyed(p: *mut c_void) {
    if let (Some(l), Some(r)) = (lib(), remove(Kind::Pref, p)) {
        // SAFETY: the real preference made for `p`.
        unsafe { (l.pref_destroy)(r) };
    }
}

/// # Safety
/// `buf` holds `size` bytes.
pub unsafe fn pref_set(p: *mut c_void, attr: u32, buf: *const c_void, size: usize) {
    if let (Some(l), Some(r)) = (lib(), shadow(Kind::Pref, p)) {
        // SAFETY: the caller's value.
        unsafe { (l.pref_set)(r, attr, buf, size) };
    }
}

// ---------------------------------------------------------------------------------------------------------------
// AMD's answers

/// Whether an algorithm has a negative index, which names no solution. hipBLASLt 7.2.4 crashes on one (a null
/// solution dereferenced in `isSolutionSupported`, which `matmulIsAlgoSupported`, `hipblasLtMatmul` and the
/// instances' checks reach): zlocm answers `HIPBLAS_STATUS_INVALID_VALUE` instead, as for any index with no solution.
pub fn no_solution(algo: &hipblasLtMatmulAlgo_t) -> bool {
    i32::from_le_bytes([algo.data[0], algo.data[1], algo.data[2], algo.data[3]]) < 0
}

impl Lib {
    /// `hipblasLtMatmulAlgoGetHeuristic` of the real library on the shadows of zlocm's objects.
    ///
    /// # Safety
    /// zlocm's live objects; `results` holds `requested` results.
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn heuristic(
        &self,
        h: *mut c_void,
        d: *mut c_void,
        l: [*mut c_void; 4],
        p: *mut c_void,
        requested: c_int,
        results: *mut hipblasLtMatmulHeuristicResult_t,
        returned: *mut c_int,
    ) -> u32 {
        let (h, d, [a, b, c, dd], p) = match (handle(self, h), desc(d), layouts(l), pref(p)) {
            (Ok(h), Ok(d), Ok(l), Ok(p)) => (h, d, l, p),
            (Err(s), ..) | (_, Err(s), ..) | (_, _, Err(s), _) | (.., Err(s)) => return s,
        };
        // SAFETY: real objects; the caller's results.
        unsafe { (self.heuristic)(h, d, a, b, c, dd, p, requested, results, returned) }
    }

    /// `hipblaslt_ext::matmulIsAlgoSupported`: the workspace `algo` needs, or the status saying it cannot run.
    ///
    /// # Safety
    /// zlocm's live objects.
    pub unsafe fn supported(
        &self,
        h: *mut c_void,
        d: *mut c_void,
        l: [*mut c_void; 4],
        algo: &hipblasLtMatmulAlgo_t,
    ) -> Result<usize, u32> {
        if no_solution(algo) {
            return Err(HIPBLAS_STATUS_INVALID_VALUE);
        }
        let (h, d, [a, b, c, dd]) = (handle(self, h)?, desc(d)?, layouts(l)?);
        let (mut algo, mut size) = (*algo, 0usize);
        let (one, zero) = (1f64, 0f64);
        // SAFETY: real objects; alpha and beta are only read for their presence.
        let s = unsafe {
            (self.is_supported)(
                h,
                d,
                (&raw const one).cast(),
                a,
                b,
                (&raw const zero).cast(),
                c,
                dd,
                &mut algo,
                &mut size,
            )
        };
        if s == HIPBLAS_STATUS_SUCCESS { Ok(size) } else { Err(s) }
    }

    /// `hipblaslt_ext::matmulIsTuned`.
    ///
    /// # Safety
    /// zlocm's live objects.
    pub unsafe fn tuned(&self, h: *mut c_void, d: *mut c_void, l: [*mut c_void; 4]) -> c_int {
        let (Ok(h), Ok(d), Ok([a, b, c, dd])) = (handle(self, h), desc(d), layouts(l)) else { return -1 };
        // SAFETY: real objects.
        unsafe { (self.is_tuned)(h, d, a, b, c, dd) }
    }

    /// `hipblaslt_ext::getAllAlgos`.
    #[allow(clippy::too_many_arguments)]
    pub fn all(&self, h: *mut c_void, gemm_type: u32, ops: [u32; 2], types: [u32; 4], compute: u32) -> (u32, Vec<Res>) {
        let h = match handle(self, h) {
            Ok(h) => h,
            Err(s) => return (s, Vec::new()),
        };
        let mut out = Results::EMPTY;
        let [a, b, c, d] = types;
        // SAFETY: a real handle; the vector is filled by the real library with the process's allocator.
        let s = unsafe { (self.all_algos)(h, gemm_type, ops[0], ops[1], a, b, c, d, compute, &mut out) };
        (s, take(out))
    }

    /// `hipblaslt_ext::getAlgosFromIndex`.
    pub fn from_index(&self, h: *mut c_void, indices: &[c_int]) -> (u32, Vec<Res>) {
        let h = match handle(self, h) {
            Ok(h) => h,
            Err(s) => return (s, Vec::new()),
        };
        let mut idx = Vector::EMPTY;
        // SAFETY: a vector this makes and frees.
        unsafe { Vector::assign(&mut idx, indices, true) };
        let mut out = Results::EMPTY;
        // SAFETY: a real handle and two vectors.
        let s = unsafe { (self.algos_from_index)(h, &mut idx, &mut out) };
        take(idx);
        (s, take(out))
    }

    /// The real library's solution or kernel name of an algorithm.
    pub fn name(&self, h: *mut c_void, algo: &hipblasLtMatmulAlgo_t, kernel: bool) -> String {
        let Ok(h) = handle(self, h) else { return String::new() };
        let mut a = *algo;
        let mut out = std::mem::MaybeUninit::<CxxString>::uninit();
        let f = if kernel { self.kernel_name } else { self.solution_name };
        // SAFETY: the real library constructs the string at `out`.
        unsafe { f(out.as_mut_ptr(), h, &mut a) };
        // SAFETY: as above.
        unsafe { CxxString::take(out.as_mut_ptr()) }
    }

    /// `hipblasLtMatmul` of the real library on the shadows (exact mode).
    ///
    /// # Safety
    /// zlocm's live objects and the caller's data.
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn matmul(
        &self,
        h: *mut c_void,
        d: *mut c_void,
        l: [*mut c_void; 4],
        alpha: *const c_void,
        beta: *const c_void,
        data: [*const c_void; 4],
        algo: *const hipblasLtMatmulAlgo_t,
        workspace: *mut c_void,
        workspace_size: usize,
        stream: *mut c_void,
    ) -> u32 {
        // SAFETY: the caller's algorithm, if any.
        if unsafe { algo.as_ref() }.is_some_and(no_solution) {
            return HIPBLAS_STATUS_INVALID_VALUE;
        }
        let (h, d, [la, lb, lc, ld]) = match (handle(self, h), desc(d), layouts(l)) {
            (Ok(h), Ok(d), Ok(l)) => (h, d, l),
            (Err(s), ..) | (_, Err(s), _) | (.., Err(s)) => return s,
        };
        let [a, b, c, dd] = data;
        // SAFETY: real objects; the caller's data and stream (CUDA's, as zlocm's HIP passes it).
        unsafe {
            (self.matmul)(
                h,
                d,
                alpha,
                a,
                la,
                b,
                lb,
                beta,
                c,
                lc,
                dd.cast_mut(),
                ld,
                algo,
                workspace,
                workspace_size,
                stream,
            )
        }
    }
}

/// A heuristic result.
pub type Res = hipblasLtMatmulHeuristicResult_t;

/// A vector's elements, its storage freed.
fn take<T: Copy>(mut v: Vector<T>) -> Vec<T> {
    // SAFETY: a live vector, freed once.
    unsafe {
        let items = v.items().to_vec();
        Vector::free(&mut v);
        items
    }
}

/// One problem of an instance: zlocm's descriptor, layouts, scalars and data.
#[derive(Clone, Copy)]
pub struct Problem {
    pub desc: *mut c_void,
    pub layouts: [*mut c_void; 4],
    pub alpha: *const c_void,
    pub beta: *const c_void,
    pub data: [*const c_void; 4],
}

/// A `GemmTuning` of the real library, dropped with this.
pub struct Tuning<'a> {
    l: &'a Lib,
    p: H,
}

impl<'a> Tuning<'a> {
    pub fn new(l: &'a Lib, split_k: u16, wgm: i16) -> Self {
        let mut p = std::ptr::null_mut();
        // SAFETY: constructing a tuning object (one pointer) and setting it.
        unsafe {
            (l.tuning_new)(&mut p);
            (l.tuning_split)(&mut p, split_k);
            (l.tuning_wgm)(&mut p, wgm);
        }
        Self { l, p }
    }
}

impl Drop for Tuning<'_> {
    fn drop(&mut self) {
        // SAFETY: the object `new` constructed.
        unsafe { (self.l.tuning_drop)(&mut self.p) };
    }
}

/// A `Gemm` or `GroupedGemm` of the real library over the shadows of zlocm's problems, destroyed on drop.
pub struct RealInstance<'a> {
    l: &'a Lib,
    inst: Box<Instance>,
}

impl<'a> RealInstance<'a> {
    /// The instance of `problems` (one: a `Gemm`; more: a `GroupedGemm`) on zlocm's handle `h`.
    pub fn new(l: &'a Lib, h: *mut c_void, problems: &[Problem], grouped: bool) -> Result<Self, u32> {
        let rh = handle(l, h)?;
        let mut inst = Box::new(Instance([0; 128]));
        let first = problems.first().ok_or(HIPBLAS_STATUS_INVALID_VALUE)?;
        if !grouped {
            let (d, [la, lb, lc, ld]) = (desc(first.desc)?, layouts(first.layouts)?);
            let [a, b, c, dd] = first.data;
            // SAFETY: constructs a `Gemm` at `inst` from real descriptors and the caller's data.
            unsafe {
                (l.gemm_new)(&mut *inst, rh, d, first.alpha, a, la, b, lb, first.beta, c, lc, dd.cast_mut(), ld);
            }
            return Ok(Self { l, inst });
        }
        let mut descs = Vec::new();
        let mut lays: [Vec<H>; 4] = Default::default();
        let (mut alphas, mut betas) = (Vec::new(), Vec::new());
        let mut data: [Vec<*mut c_void>; 4] = Default::default();
        for p in problems {
            descs.push(desc(p.desc)?);
            for (k, r) in layouts(p.layouts)?.into_iter().enumerate() {
                lays[k].push(r);
                data[k].push(p.data[k].cast_mut());
            }
            alphas.push(p.alpha.cast_mut());
            betas.push(p.beta.cast_mut());
        }
        let vec = |items: &[H]| {
            let mut v = Vector::EMPTY;
            // SAFETY: a vector this makes; freed below.
            unsafe { Vector::assign(&mut v, items, true) };
            v
        };
        let (mut vd, mut va, mut vb) = (vec(&descs), vec(&alphas), vec(&betas));
        let mut vl = lays.each_ref().map(|x| vec(x));
        let mut vx = data.each_ref().map(|x| vec(x));
        let [la, lb, lc, ld] = &mut vl;
        let [xa, xb, xc, xd] = &mut vx;
        // SAFETY: constructs a `GroupedGemm` at `inst`; it copies what it keeps of the vectors.
        unsafe { (l.grouped_new)(&mut *inst, rh, &mut vd, &mut va, xa, la, xb, lb, &mut vb, xc, lc, xd, ld) };
        for v in [vd, va, vb].into_iter().chain(vl).chain(vx) {
            take(v);
        }
        Ok(Self { l, inst })
    }

    /// `algoGetHeuristic`: up to `requested` algorithms within `max_workspace` bytes.
    pub fn heuristic(&mut self, requested: c_int, max_workspace: usize) -> (u32, Vec<Res>) {
        let mut pref: H = std::ptr::null_mut();
        let mut out = Results::EMPTY;
        // SAFETY: a real preference constructed and destroyed here; the instance is live.
        let s = unsafe {
            (self.l.pref_new)(&mut pref);
            (self.l.pref_workspace)(&mut pref, max_workspace);
            let s = (self.l.inst_heuristic)(&mut *self.inst, requested, &pref, &mut out);
            (self.l.pref_drop)(&mut pref);
            s
        };
        (s, take(out))
    }

    /// `isAlgoSupported`, with a tuning when given: the workspace needed, or the status.
    pub fn supported(&mut self, algo: &hipblasLtMatmulAlgo_t, tuning: Option<&mut Tuning>) -> Result<usize, u32> {
        if no_solution(algo) {
            return Err(HIPBLAS_STATUS_INVALID_VALUE);
        }
        let (mut a, mut size) = (*algo, 0usize);
        // SAFETY: a live instance; the tuning object is the real library's.
        let s = unsafe {
            match tuning {
                Some(t) => (self.l.inst_supported_tuned)(&mut *self.inst, &mut a, &mut t.p, &mut size),
                None => (self.l.inst_supported)(&mut *self.inst, &mut a, &mut size),
            }
        };
        if s == HIPBLAS_STATUS_SUCCESS { Ok(size) } else { Err(s) }
    }

    /// `initialize`, then `run` on `stream` (`GroupedGemm::run` with the device arguments when given).
    ///
    /// # Safety
    /// The problems' data, the workspace and the device arguments are the caller's.
    pub unsafe fn run(
        &mut self,
        algo: &hipblasLtMatmulAlgo_t,
        tuning: Option<&mut Tuning>,
        workspace: *mut c_void,
        device_args: Option<*mut c_void>,
        stream: *mut c_void,
        events: [*mut c_void; 2],
    ) -> u32 {
        if no_solution(algo) {
            return HIPBLAS_STATUS_INVALID_VALUE;
        }
        let user_args = device_args.is_some();
        // SAFETY: a live instance; the caller's workspace, stream and arguments.
        unsafe {
            let s = match tuning {
                Some(t) => (self.l.inst_init_tuned)(&mut *self.inst, algo, &mut t.p, workspace, user_args, stream),
                None => (self.l.inst_init)(&mut *self.inst, algo, workspace, user_args, stream),
            };
            if s != HIPBLAS_STATUS_SUCCESS {
                return s;
            }
            match device_args {
                Some(args) => (self.l.grouped_run)(&mut *self.inst, args, stream),
                None => (self.l.inst_run)(&mut *self.inst, stream, events[0], events[1]),
            }
        }
    }
}

impl Drop for RealInstance<'_> {
    fn drop(&mut self) {
        // SAFETY: a live instance the real library constructed: its complete destructor is its virtual table's
        // first function.
        unsafe {
            let vptr = *(self.inst.0.as_ptr().cast::<*const unsafe extern "C" fn(*mut Instance)>());
            (*vptr)(&mut *self.inst);
        }
    }
}
