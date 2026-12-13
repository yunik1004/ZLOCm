//! hipblaslt_ext's C++ classes, exported under their Itanium (libstdc++) names and run on the C functions in
//! `hipblaslt`.
//!
//! The value classes (`GemmPreference`, `GemmProblemType`, `GemmEpilogue`, `GemmTuning`, `GemmInputs`) are one
//! pointer each, to their implementation: here a Rust box. `GemmInstance` (and `Gemm`, `GroupedGemm`, which add no
//! members) is laid out as the header declares it; callers inline its destructor, which destroys
//! `m_problem_types` (kept empty here) and releases `m_data`, a `std::shared_ptr<void>` whose control block is made
//! here with libstdc++'s layout, so that releasing it frees the instance's state. Vectors and strings handed back
//! are libstdc++'s, allocated with the process's `operator new`.
#![allow(non_snake_case, clippy::missing_safety_doc, clippy::too_many_arguments)]

use crate::convert::{ok, refused_compute};
use crate::hipblaslt::*;
use std::ffi::{c_int, c_void};
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use zlocm_blas_sys::hipDataType::*;
use zlocm_blas_sys::hipblasComputeType_t::*;
use zlocm_blas_sys::hipblasLtMatmulDescAttributes_t::*;
use zlocm_blas_sys::hipblasLtMatrixLayoutAttribute_t::*;
use zlocm_blas_sys::hipblasOperation_t::*;
use zlocm_blas_sys::hipblasStatus_t::*;
use zlocm_blas_sys::{
    hipblasLtEpilogue_t, hipblasLtHandle_t, hipblasLtMatmulAlgo_t, hipblasLtMatmulDesc_t,
    hipblasLtMatmulHeuristicResult_t, hipblasLtMatmulPreferenceAttributes_t, hipblasLtMatrixLayout_t,
};

type Status = u32;
type Stream = *mut c_void;

// ---------------------------------------------------------------------------------------------------------------
// libstdc++ objects

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(p: *mut c_void);
}

/// The process's `operator new` and `operator delete`; `malloc` and `free` (what libstdc++'s call) without C++.
struct Cxx {
    new: unsafe extern "C" fn(usize) -> *mut c_void,
    delete: unsafe extern "C" fn(*mut c_void),
}

fn cxx() -> &'static Cxx {
    static CXX: OnceLock<Cxx> = OnceLock::new();
    CXX.get_or_init(|| {
        let this = libloading::os::unix::Library::this();
        // SAFETY: the C++ runtime's allocation functions, with these signatures; the process keeps them loaded.
        let found = unsafe {
            match (this.get(b"_Znwm\0"), this.get(b"_ZdlPv\0")) {
                (Ok(new), Ok(delete)) => Some(Cxx { new: *new, delete: *delete }),
                _ => None,
            }
        };
        found.unwrap_or(Cxx { new: malloc, delete: free })
    })
}

/// `std::vector<T>`.
#[repr(C)]
pub struct Vector<T> {
    begin: *mut T,
    end: *mut T,
    cap: *mut T,
}

impl<T: Copy> Vector<T> {
    pub(crate) const EMPTY: Self = Self { begin: null_mut(), end: null_mut(), cap: null_mut() };

    /// The elements.
    ///
    /// # Safety
    /// `self` is a live vector.
    pub(crate) unsafe fn items<'a>(&self) -> &'a [T] {
        if self.begin.is_null() {
            return &[];
        }
        // SAFETY: a vector's elements lie between `begin` and `end`.
        unsafe { std::slice::from_raw_parts(self.begin, self.end.offset_from(self.begin) as usize) }
    }

    /// Replaces the elements (trivially copied and destroyed) with `items`.
    ///
    /// # Safety
    /// `self` is a live vector, or uninitialized memory for one when `fresh`.
    pub(crate) unsafe fn assign(this: *mut Self, items: &[T], fresh: bool) {
        // SAFETY: as the caller promises.
        let v = unsafe { &mut *this };
        if fresh {
            *v = Self::EMPTY;
        }
        let room = if v.begin.is_null() { 0 } else { unsafe { v.cap.offset_from(v.begin) as usize } };
        if room < items.len() {
            if !v.begin.is_null() {
                // SAFETY: the vector's storage, from `operator new`.
                unsafe { (cxx().delete)(v.begin.cast()) };
            }
            // SAFETY: `operator new` throws rather than return null; the storage holds `items.len()` elements.
            v.begin = unsafe { (cxx().new)(std::mem::size_of_val(items)) }.cast();
            v.cap = unsafe { v.begin.add(items.len()) };
        }
        if !items.is_empty() {
            // SAFETY: the storage holds at least `items.len()` elements.
            unsafe { std::ptr::copy_nonoverlapping(items.as_ptr(), v.begin, items.len()) };
        }
        v.end = if v.begin.is_null() { v.begin } else { unsafe { v.begin.add(items.len()) } };
    }
}

impl<T> Vector<T> {
    /// Frees the storage, leaving the vector empty.
    ///
    /// # Safety
    /// `self` is a live vector whose storage is from `operator new`.
    pub(crate) unsafe fn free(&mut self) {
        if !self.begin.is_null() {
            // SAFETY: as the caller promises.
            unsafe { (cxx().delete)(self.begin.cast()) };
        }
        self.begin = null_mut();
        self.end = null_mut();
        self.cap = null_mut();
    }
}

/// `std::string` (the C++11 ABI's).
#[repr(C)]
pub struct CxxString {
    p: *mut u8,
    len: usize,
    buf: [u8; 16],
}

impl CxxString {
    /// The text of the string at `this`, which is destroyed.
    ///
    /// # Safety
    /// A live string, where it was constructed, whose storage, when not its own buffer, is from `operator new`.
    pub(crate) unsafe fn take(this: *mut CxxString) -> String {
        // SAFETY: as the caller promises; a short string's text is in its own buffer, where it was constructed.
        unsafe {
            let (p, len) = ((*this).p, (*this).len);
            let text = String::from_utf8_lossy(std::slice::from_raw_parts(p, len)).into_owned();
            if p != (&raw mut (*this).buf).cast::<u8>() {
                (cxx().delete)(p.cast());
            }
            text
        }
    }
}

/// Constructs the string `s` at `out` (uninitialized), as a function returning a `std::string` does.
///
/// # Safety
/// `out` is writable memory for a string.
unsafe fn string(out: *mut CxxString, s: &str) -> *mut CxxString {
    let n = s.len();
    // SAFETY: `out` is the caller's memory for a string; short strings live in its buffer, long ones in storage
    // from `operator new`, whose capacity takes the buffer's place.
    unsafe {
        let p: *mut u8 = if n < 16 {
            (&raw mut (*out).buf).cast()
        } else {
            let p = (cxx().new)(n + 1).cast();
            (&raw mut (*out).buf).cast::<usize>().write(n);
            p
        };
        std::ptr::copy_nonoverlapping(s.as_ptr(), p, n);
        p.add(n).write(0);
        (&raw mut (*out).p).write(p);
        (&raw mut (*out).len).write(n);
    }
    out
}

// ---------------------------------------------------------------------------------------------------------------
// The value classes

#[derive(Clone, Copy, Default)]
pub struct Preference {
    max_workspace: usize,
    streamk_tile_scheduling: u32,
}

#[derive(Clone, Copy)]
pub struct ProblemType {
    op_a: u32,
    op_b: u32,
    ty: [u32; 4],
    compute: u32,
    order_a: u32,
    order_b: u32,
}

impl Default for ProblemType {
    fn default() -> Self {
        Self {
            op_a: HIPBLAS_OP_N,
            op_b: HIPBLAS_OP_N,
            ty: [HIP_R_32F; 4],
            compute: HIPBLAS_COMPUTE_32F,
            order_a: 0,
            order_b: 0,
        }
    }
}

/// A data type not set.
const UNSET: u32 = u32::MAX;

#[derive(Clone, Copy)]
pub struct Epilogue {
    mode: u32,
    bias_type: u32,
    aux_type: u32,
    aux_ld: c_int,
    aux_stride: c_int,
    scaling_a: u32,
    scaling_b: u32,
    act0: f32,
    act1: f32,
}

impl Default for Epilogue {
    fn default() -> Self {
        Self {
            mode: hipblasLtEpilogue_t::HIPBLASLT_EPILOGUE_DEFAULT,
            bias_type: UNSET,
            aux_type: UNSET,
            aux_ld: 0,
            aux_stride: 0,
            scaling_a: 0,
            scaling_b: 0,
            act0: 0.0,
            act1: 0.0,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Tuning {
    split_k: u16,
    wgm: i16,
}

#[derive(Clone, Copy)]
pub struct Inputs {
    a: *const c_void,
    b: *const c_void,
    c: *const c_void,
    d: *const c_void,
    alpha: *const c_void,
    beta: *const c_void,
    bias: *const c_void,
    scale_a: *const c_void,
    scale_b: *const c_void,
    scale_c: *const c_void,
    scale_d: *const c_void,
    scale_aux: *const c_void,
    scale_alpha_vec: *const c_void,
    aux: *const c_void,
    amax_d: *const c_void,
}

impl Default for Inputs {
    fn default() -> Self {
        Self {
            a: null(),
            b: null(),
            c: null(),
            d: null(),
            alpha: null(),
            beta: null(),
            bias: null(),
            scale_a: null(),
            scale_b: null(),
            scale_c: null(),
            scale_d: null(),
            scale_aux: null(),
            scale_alpha_vec: null(),
            aux: null(),
            amax_d: null(),
        }
    }
}

/// The value class's object: a pointer to its implementation.
type Pimpl<T> = *mut *mut T;

/// A new implementation.
fn boxed<T>(v: T) -> *mut T {
    Box::into_raw(Box::new(v))
}

/// Frees an implementation, if any.
///
/// # Safety
/// `p` is null or from `boxed`, and not used again.
unsafe fn unbox<T>(p: *mut T) {
    if !p.is_null() {
        // SAFETY: as the caller promises.
        drop(unsafe { Box::from_raw(p) });
    }
}

/// The implementation of a value class's object.
///
/// # Safety
/// `this` is a live object, not moved from.
unsafe fn imp<'a, T>(this: *const *mut T) -> &'a mut T {
    // SAFETY: as the caller promises.
    unsafe { &mut **this }
}

/// Exports one function under a complete-object (`C1`) and base-object (`C2`) constructor name.
macro_rules! ctor {
    ($prefix:expr, $suffix:expr, fn($($a:ident: $t:ty),*) $body:block) => {
        const _: () = {
            unsafe fn body($($a: $t),*) $body
            #[unsafe(export_name = concat!($prefix, "C1", $suffix))]
            unsafe extern "C" fn c1($($a: $t),*) {
                unsafe { body($($a),*) }
            }
            #[unsafe(export_name = concat!($prefix, "C2", $suffix))]
            unsafe extern "C" fn c2($($a: $t),*) {
                unsafe { body($($a),*) }
            }
        };
    };
}

/// A value class's constructors, destructors and assignments (`$name` is its mangled name, as in `10GemmInputs`).
macro_rules! value_class {
    ($T:ty, $name:literal) => {
        ctor!(concat!("_ZN13hipblaslt_ext", $name), "Ev", fn(this: Pimpl<$T>) {
            unsafe { this.write(boxed(<$T>::default())) }
        });
        ctor!(concat!("_ZN13hipblaslt_ext", $name), "ERKS0_", fn(this: Pimpl<$T>, other: Pimpl<$T>) {
            unsafe { this.write(if (*other).is_null() { null_mut() } else { boxed(*imp(other)) }) }
        });
        ctor!(concat!("_ZN13hipblaslt_ext", $name), "EOS0_", fn(this: Pimpl<$T>, other: Pimpl<$T>) {
            unsafe { this.write(other.replace(null_mut())) }
        });
        const _: () = {
            unsafe fn destroy(this: Pimpl<$T>) {
                unsafe { unbox(this.replace(null_mut())) }
            }
            #[unsafe(export_name = concat!("_ZN13hipblaslt_ext", $name, "D1Ev"))]
            unsafe extern "C" fn d1(this: Pimpl<$T>) {
                unsafe { destroy(this) }
            }
            #[unsafe(export_name = concat!("_ZN13hipblaslt_ext", $name, "D2Ev"))]
            unsafe extern "C" fn d2(this: Pimpl<$T>) {
                unsafe { destroy(this) }
            }
            #[unsafe(export_name = concat!("_ZN13hipblaslt_ext", $name, "aSERKS0_"))]
            unsafe extern "C" fn copy(this: Pimpl<$T>, other: Pimpl<$T>) -> Pimpl<$T> {
                if this != other {
                    unsafe {
                        let v = if (*other).is_null() { null_mut() } else { boxed(*imp(other)) };
                        unbox(this.replace(v));
                    }
                }
                this
            }
            #[unsafe(export_name = concat!("_ZN13hipblaslt_ext", $name, "aSEOS0_"))]
            unsafe extern "C" fn take(this: Pimpl<$T>, other: Pimpl<$T>) -> Pimpl<$T> {
                if this != other {
                    unsafe { unbox(this.replace(other.replace(null_mut()))) }
                }
                this
            }
        };
    };
}

/// Field setters and getters: `("setter", "getter") => field: type`.
macro_rules! accessors {
    ($T:ty, $(($set:expr, $get:expr) => $field:ident: $ty:ty),* $(,)?) => {
        $(const _: () = {
            #[unsafe(export_name = $set)]
            unsafe extern "C" fn set(this: Pimpl<$T>, v: $ty) {
                unsafe { imp(this).$field = v }
            }
            #[unsafe(export_name = $get)]
            unsafe extern "C" fn get(this: Pimpl<$T>) -> $ty {
                unsafe { imp(this).$field }
            }
        };)*
    };
}

/// `GemmInputs`' pointer setters and getters (`$n` the mangled member name without its `set` or `get`).
macro_rules! inputs {
    ($($len:literal $n:literal => $field:ident),* $(,)?) => {
        accessors!(Inputs, $(
            (
                concat!("_ZN13hipblaslt_ext10GemmInputs", $len, "set", $n, "EPKv"),
                concat!("_ZNK13hipblaslt_ext10GemmInputs", $len, "get", $n, "Ev")
            ) => $field: *const c_void
        ),*);
    };
}

value_class!(Preference, "14GemmPreference");
value_class!(ProblemType, "15GemmProblemType");
value_class!(Epilogue, "12GemmEpilogue");
value_class!(Tuning, "10GemmTuning");
value_class!(Inputs, "10GemmInputs");

accessors!(Preference,
    (
        "_ZN13hipblaslt_ext14GemmPreference20setMaxWorkspaceBytesEm",
        "_ZNK13hipblaslt_ext14GemmPreference20getMaxWorkspaceBytesEv"
    ) => max_workspace: usize,
);

#[unsafe(export_name = "_ZN13hipblaslt_ext14GemmPreference28setStreamKTileSchedulingModeE36hipblasLtStreamKTileSchedulingMode_t")]
unsafe extern "C" fn set_streamk_tile_scheduling(this: Pimpl<Preference>, mode: u32) {
    unsafe { imp(this).streamk_tile_scheduling = if mode <= 2 { mode } else { 0 } };
}

#[unsafe(export_name = "_ZNK13hipblaslt_ext14GemmPreference28getStreamKTileSchedulingModeEv")]
unsafe extern "C" fn get_streamk_tile_scheduling(this: Pimpl<Preference>) -> u32 {
    unsafe { imp(this).streamk_tile_scheduling }
}

accessors!(Tuning,
    ("_ZN13hipblaslt_ext10GemmTuning9setSplitKEt", "_ZNK13hipblaslt_ext10GemmTuning9getSplitKEv") => split_k: u16,
    ("_ZN13hipblaslt_ext10GemmTuning6setWgmEs", "_ZNK13hipblaslt_ext10GemmTuning6getWgmEv") => wgm: i16,
);

accessors!(ProblemType,
    (
        "_ZN13hipblaslt_ext15GemmProblemType6setOpAE18hipblasOperation_t",
        "_ZNK13hipblaslt_ext15GemmProblemType6getOpAEv"
    ) => op_a: u32,
    (
        "_ZN13hipblaslt_ext15GemmProblemType6setOpBE18hipblasOperation_t",
        "_ZNK13hipblaslt_ext15GemmProblemType6getOpBEv"
    ) => op_b: u32,
    (
        "_ZN13hipblaslt_ext15GemmProblemType14setTypeComputeE20hipblasComputeType_t",
        "_ZNK13hipblaslt_ext15GemmProblemType14getTypeComputeEv"
    ) => compute: u32,
    (
        "_ZN13hipblaslt_ext15GemmProblemType9setOrderAE16hipblasLtOrder_t",
        "_ZNK13hipblaslt_ext15GemmProblemType9getOrderAEv"
    ) => order_a: u32,
    (
        "_ZN13hipblaslt_ext15GemmProblemType9setOrderBE16hipblasLtOrder_t",
        "_ZNK13hipblaslt_ext15GemmProblemType9getOrderBEv"
    ) => order_b: u32,
);

/// `GemmProblemType`'s data type setters and getters.
macro_rules! problem_types {
    ($($n:literal => $k:literal),*) => {
        $(const _: () = {
            #[unsafe(export_name = concat!("_ZN13hipblaslt_ext15GemmProblemType8setType", $n, "E11hipDataType"))]
            unsafe extern "C" fn set(this: Pimpl<ProblemType>, v: u32) {
                unsafe { imp(this).ty[$k] = v }
            }
            #[unsafe(export_name = concat!("_ZNK13hipblaslt_ext15GemmProblemType8getType", $n, "Ev"))]
            unsafe extern "C" fn get(this: Pimpl<ProblemType>) -> u32 {
                unsafe { imp(this).ty[$k] }
            }
        };)*
    };
}

problem_types!("A" => 0, "B" => 1, "C" => 2, "D" => 3);

ctor!(
    "_ZN13hipblaslt_ext15GemmProblemType",
    "E18hipblasOperation_tS1_11hipDataTypeS2_S2_S2_20hipblasComputeType_t",
    fn(this: Pimpl<ProblemType>, op_a: u32, op_b: u32, a: u32, b: u32, c: u32, d: u32, compute: u32) {
        unsafe { this.write(boxed(problem_type(op_a, op_b, a, b, c, d, compute))) }
    }
);

accessors!(Epilogue,
    (
        "_ZN13hipblaslt_ext12GemmEpilogue7setModeE19hipblasLtEpilogue_t",
        "_ZNK13hipblaslt_ext12GemmEpilogue7getModeEv"
    ) => mode: u32,
    (
        "_ZN13hipblaslt_ext12GemmEpilogue15setBiasDataTypeE11hipDataType",
        "_ZNK13hipblaslt_ext12GemmEpilogue15getBiasDataTypeEv"
    ) => bias_type: u32,
    (
        "_ZN13hipblaslt_ext12GemmEpilogue14setAuxDataTypeE11hipDataType",
        "_ZNK13hipblaslt_ext12GemmEpilogue14getAuxDataTypeEv"
    ) => aux_type: u32,
    (
        "_ZN13hipblaslt_ext12GemmEpilogue22setAuxLeadingDimensionEi",
        "_ZNK13hipblaslt_ext12GemmEpilogue22getAuxLeadingDimensionEv"
    ) => aux_ld: c_int,
    (
        "_ZN13hipblaslt_ext12GemmEpilogue17setAuxBatchStrideEi",
        "_ZNK13hipblaslt_ext12GemmEpilogue17getAuxBatchStrideEv"
    ) => aux_stride: c_int,
    (
        "_ZN13hipblaslt_ext12GemmEpilogue15setScalingATypeE28hipblasLtMatmulMatrixScale_t",
        "_ZNK13hipblaslt_ext12GemmEpilogue15getScalingATypeEv"
    ) => scaling_a: u32,
    (
        "_ZN13hipblaslt_ext12GemmEpilogue15setScalingBTypeE28hipblasLtMatmulMatrixScale_t",
        "_ZNK13hipblaslt_ext12GemmEpilogue15getScalingBTypeEv"
    ) => scaling_b: u32,
    ("_ZN13hipblaslt_ext12GemmEpilogue7setAct0Ef", "_ZN13hipblaslt_ext12GemmEpilogue7getAct0Ev") => act0: f32,
    ("_ZN13hipblaslt_ext12GemmEpilogue7setAct1Ef", "_ZN13hipblaslt_ext12GemmEpilogue7getAct1Ev") => act1: f32,
);

inputs!(
    "4" "A" => a, "4" "B" => b, "4" "C" => c, "4" "D" => d,
    "8" "Alpha" => alpha, "7" "Beta" => beta, "7" "Bias" => bias,
    "9" "ScaleA" => scale_a, "9" "ScaleB" => scale_b, "9" "ScaleC" => scale_c, "9" "ScaleD" => scale_d,
    "11" "ScaleAux" => scale_aux, "16" "ScaleAlphaVec" => scale_alpha_vec, "6" "Aux" => aux, "8" "AmaxD" => amax_d,
);

// ---------------------------------------------------------------------------------------------------------------
// Problems, as hipBLASLt descriptors

/// A problem's sizes: leading dimensions and batch strides of A, B, C and D.
#[derive(Clone, Copy)]
struct Sizes {
    m: i64,
    n: i64,
    k: i64,
    batch: i64,
    ld: [i64; 4],
    stride: [i64; 4],
}

impl Sizes {
    /// The sizes of packed matrices.
    fn packed(t: &ProblemType, m: i64, n: i64, k: i64, batch: i64) -> Self {
        let shapes = t.shapes(m, n, k);
        Self { m, n, k, batch, ld: shapes.map(|(rows, _)| rows), stride: shapes.map(|(rows, cols)| rows * cols) }
    }
}

impl ProblemType {
    /// The rows and columns of A, B, C and D, as stored, for an `m x n x k` problem.
    fn shapes(&self, m: i64, n: i64, k: i64) -> [(i64, i64); 4] {
        let a = if self.op_a == HIPBLAS_OP_N { (m, k) } else { (k, m) };
        let b = if self.op_b == HIPBLAS_OP_N { (k, n) } else { (n, k) };
        [a, b, (m, n), (m, n)]
    }
}

/// A problem given by hipBLASLt descriptors the caller keeps.
#[derive(Clone, Copy)]
struct Raw {
    desc: hipblasLtMatmulDesc_t,
    alpha: *const c_void,
    beta: *const c_void,
    data: [*const c_void; 4],
    layouts: [hipblasLtMatrixLayout_t; 4],
}

#[derive(Clone, Copy)]
enum Problem {
    Ext { sizes: Sizes, ty: ProblemType, epilogue: Epilogue, inputs: Inputs },
    Raw(Raw),
}

/// The type of alpha and beta for a compute type cuBLASLt has (`convert::compute_type`).
fn scale_type(compute: u32) -> Option<(u32, usize)> {
    Some(match compute {
        HIPBLAS_COMPUTE_16F | HIPBLAS_COMPUTE_16F_PEDANTIC => (HIP_R_16F, 2),
        HIPBLAS_COMPUTE_64F | HIPBLAS_COMPUTE_64F_PEDANTIC => (HIP_R_64F, 8),
        HIPBLAS_COMPUTE_32I | HIPBLAS_COMPUTE_32I_PEDANTIC => (HIP_R_32I, 4),
        HIPBLAS_COMPUTE_32F..=HIPBLAS_COMPUTE_32F_FAST_TF32 => (HIP_R_32F, 4),
        _ => return None,
    })
}

/// One, in a scale type.
fn one(ty: u32) -> [u8; 16] {
    let mut v = [0u8; 16];
    match ty {
        HIP_R_16F => v[..2].copy_from_slice(&0x3c00u16.to_le_bytes()),
        HIP_R_64F => v[..8].copy_from_slice(&1f64.to_le_bytes()),
        HIP_R_32I => v[..4].copy_from_slice(&1i32.to_le_bytes()),
        _ => v[..4].copy_from_slice(&1f32.to_le_bytes()),
    }
    v
}

/// A scale value: the `size` bytes at `p` (host memory), or `default`.
///
/// # Safety
/// `p` is null or points to `size` readable bytes.
unsafe fn scale(p: *const c_void, size: usize, default: [u8; 16]) -> [u8; 16] {
    if p.is_null() {
        return default;
    }
    let mut v = [0u8; 16];
    // SAFETY: as the caller promises.
    unsafe { std::ptr::copy_nonoverlapping(p.cast::<u8>(), v.as_mut_ptr(), size.min(16)) };
    v
}

/// The hipBLASLt descriptors of a problem, destroyed on drop.
struct Built {
    desc: hipblasLtMatmulDesc_t,
    layouts: [hipblasLtMatrixLayout_t; 4],
    alpha: [u8; 16],
    beta: [u8; 16],
}

impl Drop for Built {
    fn drop(&mut self) {
        // SAFETY: descriptors this made, or null.
        {
            if !self.desc.is_null() {
                unsafe { hipblasLtMatmulDescDestroy(self.desc) };
            }
            for l in self.layouts {
                if !l.is_null() {
                    unsafe { hipblasLtMatrixLayoutDestroy(l) };
                }
            }
        }
    }
}

/// Sets a descriptor attribute to `v`.
unsafe fn set_desc<T>(desc: hipblasLtMatmulDesc_t, attr: u32, v: T) -> Result<(), Status> {
    // SAFETY: a live descriptor; `v` is the attribute's value.
    ok(unsafe { hipblasLtMatmulDescSetAttribute(desc, attr, (&raw const v).cast(), size_of::<T>()) })
}

/// Sets a layout attribute to `v`.
unsafe fn set_layout<T>(layout: hipblasLtMatrixLayout_t, attr: u32, v: T) -> Result<(), Status> {
    // SAFETY: a live layout; `v` is the attribute's value.
    ok(unsafe { hipblasLtMatrixLayoutSetAttribute(layout, attr, (&raw const v).cast(), size_of::<T>()) })
}

/// The descriptors of an extension problem.
unsafe fn build(s: &Sizes, t: &ProblemType, e: &Epilogue, i: &Inputs) -> Result<Built, Status> {
    let Some((scale_ty, scale_size)) = scale_type(t.compute) else { return Err(refused_compute(t.compute)) };
    // Scalar and outer-vector scales of A and B (hipBLASLt's `setScalingAType` takes no other).
    use zlocm_blas_sys::hipblasLtMatmulMatrixScale_t::*;
    let modes = [e.scaling_a, e.scaling_b];
    if modes
        .iter()
        .any(|&m| m != HIPBLASLT_MATMUL_MATRIX_SCALE_SCALAR_32F && m != HIPBLASLT_MATMUL_MATRIX_SCALE_OUTER_VEC_32F)
    {
        return Err(HIPBLAS_STATUS_INVALID_VALUE);
    }
    let mut b = Built {
        desc: null_mut(),
        layouts: [null_mut(); 4],
        // SAFETY: host scalars of the scale type, or none.
        alpha: unsafe { scale(i.alpha, scale_size, one(scale_ty)) },
        beta: unsafe { scale(i.beta, scale_size, [0; 16]) },
    };
    let orders = [t.order_a, t.order_b, 0, 0];
    for (k, ((rows, cols), order)) in t.shapes(s.m, s.n, s.k).into_iter().zip(orders).enumerate() {
        // SAFETY: creating a layout; the attributes have their documented types.
        unsafe {
            ok(hipblasLtMatrixLayoutCreate(&mut b.layouts[k], t.ty[k], rows as u64, cols as u64, s.ld[k]))?;
            set_layout(b.layouts[k], HIPBLASLT_MATRIX_LAYOUT_BATCH_COUNT, s.batch as i32)?;
            set_layout(b.layouts[k], HIPBLASLT_MATRIX_LAYOUT_STRIDED_BATCH_OFFSET, s.stride[k])?;
            if order != 0 {
                set_layout(b.layouts[k], HIPBLASLT_MATRIX_LAYOUT_ORDER, order)?;
            }
        }
    }
    // SAFETY: creating a descriptor; the attributes have their documented types.
    unsafe {
        ok(hipblasLtMatmulDescCreate(&mut b.desc, t.compute, scale_ty))?;
        set_desc(b.desc, HIPBLASLT_MATMUL_DESC_TRANSA, t.op_a)?;
        set_desc(b.desc, HIPBLASLT_MATMUL_DESC_TRANSB, t.op_b)?;
        if e.mode != hipblasLtEpilogue_t::HIPBLASLT_EPILOGUE_DEFAULT {
            set_desc(b.desc, HIPBLASLT_MATMUL_DESC_EPILOGUE, e.mode)?;
        }
        // The activation's arguments and the scale modes, as hipBLASLt passes them to its kernels; the alpha vector
        // beside the descriptor (zlocm's kernel reads it).
        set_desc(b.desc, HIPBLASLT_MATMUL_DESC_EPILOGUE_ACT_ARG0_EXT, e.act0)?;
        set_desc(b.desc, HIPBLASLT_MATMUL_DESC_EPILOGUE_ACT_ARG1_EXT, e.act1)?;
        if e.scaling_a != 0 {
            set_desc(b.desc, HIPBLASLT_MATMUL_DESC_A_SCALE_MODE, e.scaling_a)?;
        }
        if e.scaling_b != 0 {
            set_desc(b.desc, HIPBLASLT_MATMUL_DESC_B_SCALE_MODE, e.scaling_b)?;
        }
        if !i.scale_alpha_vec.is_null() {
            crate::own::update(b.desc, |x| x.alpha_vec = i.scale_alpha_vec as usize);
        }
        if e.bias_type != UNSET {
            set_desc(b.desc, HIPBLASLT_MATMUL_DESC_BIAS_DATA_TYPE, e.bias_type)?;
        }
        if e.aux_type != UNSET {
            set_desc(b.desc, HIPBLASLT_MATMUL_DESC_EPILOGUE_AUX_DATA_TYPE, e.aux_type)?;
        }
        let pointers = [
            (i.bias, HIPBLASLT_MATMUL_DESC_BIAS_POINTER),
            (i.scale_a, HIPBLASLT_MATMUL_DESC_A_SCALE_POINTER),
            (i.scale_b, HIPBLASLT_MATMUL_DESC_B_SCALE_POINTER),
            (i.scale_c, HIPBLASLT_MATMUL_DESC_C_SCALE_POINTER),
            (i.scale_d, HIPBLASLT_MATMUL_DESC_D_SCALE_POINTER),
            (i.scale_aux, HIPBLASLT_MATMUL_DESC_EPILOGUE_AUX_SCALE_POINTER),
            (i.amax_d, HIPBLASLT_MATMUL_DESC_AMAX_D_POINTER),
            (i.aux, HIPBLASLT_MATMUL_DESC_EPILOGUE_AUX_POINTER),
        ];
        for (p, attr) in pointers {
            if !p.is_null() {
                set_desc(b.desc, attr, p)?;
            }
        }
        if !i.aux.is_null() {
            let ld = if e.aux_ld > 0 { e.aux_ld as i64 } else { s.m };
            let stride = if e.aux_stride > 0 { e.aux_stride as i64 } else { ld * s.n };
            set_desc(b.desc, HIPBLASLT_MATMUL_DESC_EPILOGUE_AUX_LD, ld)?;
            set_desc(b.desc, HIPBLASLT_MATMUL_DESC_EPILOGUE_AUX_BATCH_STRIDE, stride)?;
        }
    }
    Ok(b)
}

/// A problem as `hipblasLtMatmul` takes it: the caller's descriptors, or descriptors built from values (and
/// destroyed with it).
struct Described {
    desc: hipblasLtMatmulDesc_t,
    layouts: [hipblasLtMatrixLayout_t; 4],
    alpha: *const c_void,
    beta: *const c_void,
    /// A, B, C and D.
    data: [*const c_void; 4],
    /// The descriptors and scalars built, boxed so that `alpha` and `beta` stay valid as this moves.
    _built: Option<Box<Built>>,
}

/// A problem's descriptors, scalars and data.
unsafe fn described(p: &Problem) -> Result<Described, Status> {
    match p {
        Problem::Raw(r) => {
            Ok(Described { desc: r.desc, layouts: r.layouts, alpha: r.alpha, beta: r.beta, data: r.data, _built: None })
        }
        Problem::Ext { sizes, ty, epilogue, inputs: i } => {
            // SAFETY: building descriptors from values.
            let b = Box::new(unsafe { build(sizes, ty, epilogue, i) }?);
            // Without C, D is read with beta.
            let c = if i.c.is_null() { i.d } else { i.c };
            Ok(Described {
                desc: b.desc,
                layouts: b.layouts,
                alpha: b.alpha.as_ptr().cast(),
                beta: b.beta.as_ptr().cast(),
                data: [i.a, i.b, c, i.d],
                _built: Some(b),
            })
        }
    }
}

/// Runs a problem.
unsafe fn matmul(
    handle: hipblasLtHandle_t,
    p: &Described,
    algo: Option<&hipblasLtMatmulAlgo_t>,
    workspace: *mut c_void,
    workspace_size: usize,
    stream: Stream,
) -> Status {
    let algo = algo.map_or(null(), std::ptr::from_ref);
    let workspace_size = if workspace.is_null() { 0 } else { workspace_size };
    // SAFETY: descriptors from values or the caller's.
    let &Described { desc, layouts: l, alpha, beta, data: [a, b, c, d], .. } = p;
    // SAFETY: the caller's data, described by the descriptors.
    unsafe {
        hipblasLtMatmul(
            handle,
            desc,
            alpha,
            a,
            l[0],
            b,
            l[1],
            beta,
            c,
            l[2],
            d.cast_mut(),
            l[3],
            algo,
            workspace,
            workspace_size,
            stream.cast(),
        )
    }
}

/// Up to `requested` algorithms for a problem within `max_workspace` bytes of workspace.
unsafe fn heuristics(
    handle: hipblasLtHandle_t,
    p: &Described,
    requested: c_int,
    max_workspace: usize,
) -> Result<Vec<hipblasLtMatmulHeuristicResult_t>, Status> {
    // SAFETY: descriptors from values or the caller's.
    let &Described { desc, layouts: [la, lb, lc, ld], .. } = p;
    let mut pref = null_mut();
    // SAFETY: a preference this makes and destroys.
    unsafe {
        ok(hipblasLtMatmulPreferenceCreate(&mut pref))?;
        let w = max_workspace as u64;
        let attr = hipblasLtMatmulPreferenceAttributes_t::HIPBLASLT_MATMUL_PREF_MAX_WORKSPACE_BYTES;
        let s = hipblasLtMatmulPreferenceSetAttribute(pref, attr, (&raw const w).cast(), 8);
        let mut out = vec![std::mem::zeroed::<hipblasLtMatmulHeuristicResult_t>(); requested.max(1) as usize];
        let mut n = 0;
        let s = if s == HIPBLAS_STATUS_SUCCESS {
            hipblasLtMatmulAlgoGetHeuristic(
                handle,
                desc,
                la,
                lb,
                lc,
                ld,
                pref,
                out.len() as c_int,
                out.as_mut_ptr(),
                &mut n,
            )
        } else {
            s
        };
        hipblasLtMatmulPreferenceDestroy(pref);
        ok(s)?;
        out.truncate(n.max(0) as usize);
        Ok(out)
    }
}

/// The workspace `algo` needs for every problem, or the status saying it cannot run one.
unsafe fn workspace_for(
    handle: hipblasLtHandle_t,
    problems: &[Described],
    algo: &hipblasLtMatmulAlgo_t,
) -> Result<usize, Status> {
    let mut need = 0;
    for d in problems {
        need = need.max(unsafe { algo_check(handle, d.desc, d.layouts, algo) }?);
    }
    Ok(need)
}

// ---------------------------------------------------------------------------------------------------------------
// GemmInstance, Gemm, GroupedGemm

/// What an instance holds besides the header's members.
struct State {
    ty: ProblemType,
    problems: Vec<Problem>,
    /// The problems' descriptors, built when the problems are set.
    described: Vec<Described>,
    algo: Option<hipblasLtMatmulAlgo_t>,
    /// The tuning `initialize` was given (split-K, workgroup mapping), for AMD's library.
    tuning: Option<(u16, i16)>,
    workspace: *mut c_void,
    workspace_size: usize,
}

/// The instance's problems as AMD's library takes them (`real`).
fn amd_problems(s: &State) -> Vec<crate::real::Problem> {
    s.described
        .iter()
        .map(|d| crate::real::Problem {
            desc: d.desc.cast(),
            layouts: d.layouts.map(|l| l.cast()),
            alpha: d.alpha,
            beta: d.beta,
            data: d.data,
        })
        .collect()
}

/// AMD's `Gemm` or `GroupedGemm` of the instance's problems, built from their shadows.
///
/// # Safety
/// A live instance.
unsafe fn amd_instance(l: &crate::real::Lib, this: *mut Instance) -> Result<crate::real::RealInstance<'_>, Status> {
    // SAFETY: as the caller promises.
    unsafe {
        let problems = amd_problems(state(this));
        crate::real::RealInstance::new(l, (*this).handle, &problems, (*this).gemm_type == GROUPED_GEMM)
    }
}

/// `GemmInstance`'s layout.
#[repr(C)]
pub struct Instance {
    vptr: *const c_void,
    gemm_type: u32,
    gemm_count: usize,
    problem_types: Vector<*mut ProblemType>,
    handle: hipblasLtHandle_t,
    data: *mut State,
    ctrl: *mut Ctrl,
    workspace_bytes: usize,
}

const _: () = assert!(size_of::<Instance>() == 80);

const GEMM: u32 = 1;
const GROUPED_GEMM: u32 = 2;

/// A virtual table: offset to top, type information (none: callers neither cast nor ask), then the functions.
#[repr(C)]
struct VTable<const N: usize> {
    top: isize,
    info: usize,
    functions: [usize; N],
}

/// `GemmInstance`'s: its complete and deleting destructors.
static INSTANCE_VTABLE: OnceLock<VTable<2>> = OnceLock::new();

fn instance_vptr() -> *const c_void {
    let t = INSTANCE_VTABLE.get_or_init(|| VTable {
        top: 0,
        info: 0,
        functions: [instance_d2 as unsafe extern "C" fn(_) as usize, instance_d0 as unsafe extern "C" fn(_) as usize],
    });
    (&raw const t.functions).cast()
}

/// A `std::shared_ptr` control block (`_Sp_counted_base`) owning a `State`.
#[repr(C)]
pub struct Ctrl {
    vptr: *const c_void,
    uses: i32,
    weak: i32,
    state: *mut State,
}

/// The control block's: destructors, `_M_dispose`, `_M_destroy`, `_M_get_deleter`.
static CTRL_VTABLE: OnceLock<VTable<5>> = OnceLock::new();

fn ctrl_vptr() -> *const c_void {
    unsafe extern "C" fn nothing(_: *mut Ctrl) {}
    unsafe extern "C" fn dispose(c: *mut Ctrl) {
        // SAFETY: a live control block; its state is freed once.
        unsafe { unbox((*c).state.cast::<State>()) };
        unsafe { (*c).state = null_mut() };
    }
    unsafe extern "C" fn destroy(c: *mut Ctrl) {
        // SAFETY: a control block from `boxed`, no longer used.
        unsafe { unbox(c) }
    }
    unsafe extern "C" fn deleter(_: *mut Ctrl, _: *const c_void) -> *mut c_void {
        null_mut()
    }
    let t = CTRL_VTABLE.get_or_init(|| VTable {
        top: 0,
        info: 0,
        functions: [
            nothing as unsafe extern "C" fn(_) as usize,
            destroy as unsafe extern "C" fn(_) as usize,
            dispose as unsafe extern "C" fn(_) as usize,
            destroy as unsafe extern "C" fn(_) as usize,
            deleter as unsafe extern "C" fn(_, _) -> _ as usize,
        ],
    });
    (&raw const t.functions).cast()
}

/// Constructs an instance at `this`.
unsafe fn instance_new(this: *mut Instance, handle: hipblasLtHandle_t, gemm_type: u32, ty: ProblemType) {
    let state = boxed(State {
        ty,
        problems: Vec::new(),
        described: Vec::new(),
        algo: None,
        tuning: None,
        workspace: null_mut(),
        workspace_size: 0,
    });
    let ctrl = boxed(Ctrl { vptr: ctrl_vptr(), uses: 1, weak: 1, state });
    let inst = Instance {
        vptr: instance_vptr(),
        gemm_type,
        gemm_count: 0,
        problem_types: Vector::EMPTY,
        handle,
        data: state,
        ctrl,
        workspace_bytes: 0,
    };
    // SAFETY: the caller's memory for an instance.
    unsafe { this.write(inst) };
}

/// Releases an instance's state, as `std::shared_ptr`'s destructor does.
unsafe fn instance_release(this: *mut Instance) {
    // SAFETY: a live instance; its control block is this module's.
    unsafe {
        let c = (*this).ctrl;
        (*this).ctrl = null_mut();
        (*this).data = null_mut();
        if c.is_null() {
            return;
        }
        (*c).uses -= 1;
        if (*c).uses == 0 {
            let f: unsafe extern "C" fn(*mut Ctrl) = std::mem::transmute((*(*c).vptr.cast::<[usize; 4]>())[2]);
            f(c);
            (*c).weak -= 1;
            if (*c).weak == 0 {
                let f: unsafe extern "C" fn(*mut Ctrl) = std::mem::transmute((*(*c).vptr.cast::<[usize; 4]>())[3]);
                f(c);
            }
        }
    }
}

#[unsafe(export_name = "_ZN13hipblaslt_ext12GemmInstanceD2Ev")]
unsafe extern "C" fn instance_d2(this: *mut Instance) {
    // SAFETY: a live instance; its problem types vector is always empty.
    unsafe { instance_release(this) }
}

#[unsafe(export_name = "_ZN13hipblaslt_ext12GemmInstanceD0Ev")]
unsafe extern "C" fn instance_d0(this: *mut Instance) {
    // SAFETY: a live instance allocated by `operator new`.
    unsafe {
        instance_d2(this);
        (cxx().delete)(this.cast());
    }
}

/// Moves `other` into `this` (uninitialized), leaving `other` empty.
unsafe fn instance_move(this: *mut Instance, other: *mut Instance) {
    // SAFETY: a live instance and memory for one.
    unsafe {
        this.write(other.read());
        (*other).data = null_mut();
        (*other).ctrl = null_mut();
        (*other).gemm_count = 0;
    }
}

unsafe fn instance_assign(this: *mut Instance, other: *mut Instance) -> *mut Instance {
    if this != other {
        // SAFETY: two live instances.
        unsafe {
            instance_release(this);
            instance_move(this, other);
        }
    }
    this
}

/// Defines the move constructors and assignments of the instance classes.
macro_rules! instance_moves {
    ($($name:literal),*) => {
        $(
            ctor!(concat!("_ZN13hipblaslt_ext", $name), "EOS0_", fn(this: *mut Instance, other: *mut Instance) {
                unsafe { instance_move(this, other) }
            });
            const _: () = {
                #[unsafe(export_name = concat!("_ZN13hipblaslt_ext", $name, "aSEOS0_"))]
                unsafe extern "C" fn assign(this: *mut Instance, other: *mut Instance) -> *mut Instance {
                    unsafe { instance_assign(this, other) }
                }
            };
        )*
    };
}

instance_moves!("12GemmInstance", "4Gemm", "11GroupedGemm");

/// An instance's state.
///
/// # Safety
/// `this` is a live instance, not moved from.
unsafe fn state<'a>(this: *mut Instance) -> &'a mut State {
    // SAFETY: as the caller promises.
    unsafe { &mut *(*this).data }
}

/// Exports a function returning a status, run as an entry point.
macro_rules! export {
    ($name:literal fn $f:ident($($a:ident: $t:ty),* $(,)?) -> $r:ty $body:block) => {
        #[unsafe(export_name = $name)]
        pub unsafe extern "C" fn $f($($a: $t),*) -> $r {
            crate::entry::call::<$r>(concat!("hipblaslt_ext::", stringify!($f)), || {
                #[allow(unused_unsafe)]
                unsafe { $body }
            })
        }
    };
}

ctor!("_ZN13hipblaslt_ext12GemmInstance", "EPvNS_8GemmTypeE", fn(this: *mut Instance, handle: hipblasLtHandle_t, ty: u32) {
    unsafe { instance_new(this, handle, ty, ProblemType::default()) }
});

/// The problem type of a constructor's arguments.
fn problem_type(op_a: u32, op_b: u32, a: u32, b: u32, c: u32, d: u32, compute: u32) -> ProblemType {
    ProblemType { op_a, op_b, ty: [a, b, c, d], compute, ..Default::default() }
}

/// `Gemm`'s and `GroupedGemm`'s constructors from a problem type's values.
macro_rules! typed_ctors {
    ($($name:literal => $gemm_type:expr),*) => {$(
        ctor!(
            concat!("_ZN13hipblaslt_ext", $name),
            "EPv18hipblasOperation_tS2_11hipDataTypeS3_S3_S3_20hipblasComputeType_t",
            fn(
                this: *mut Instance,
                h: hipblasLtHandle_t,
                op_a: u32,
                op_b: u32,
                a: u32,
                b: u32,
                c: u32,
                d: u32,
                compute: u32
            ) {
                unsafe { instance_new(this, h, $gemm_type, problem_type(op_a, op_b, a, b, c, d, compute)) }
            }
        );
    )*};
}

typed_ctors!("4Gemm" => GEMM, "11GroupedGemm" => GROUPED_GEMM);

/// Sets an instance's problems.
unsafe fn set_problems(this: *mut Instance, problems: Vec<Problem>) -> Status {
    // SAFETY: a live instance; descriptors built from values or the caller's.
    unsafe {
        let s = state(this);
        s.described.clear();
        let mut status = HIPBLAS_STATUS_SUCCESS;
        for p in &problems {
            match described(p) {
                Ok(d) => s.described.push(d),
                Err(e) => {
                    status = e;
                    break;
                }
            }
        }
        if status != HIPBLAS_STATUS_SUCCESS {
            s.described.clear();
        }
        (*this).gemm_count = problems.len();
        s.problems = problems;
        status
    }
}

/// A problem given by descriptors.
fn raw(
    desc: hipblasLtMatmulDesc_t,
    alpha: *const c_void,
    a: *const c_void,
    la: hipblasLtMatrixLayout_t,
    b: *const c_void,
    lb: hipblasLtMatrixLayout_t,
    beta: *const c_void,
    c: *const c_void,
    lc: hipblasLtMatrixLayout_t,
    d: *const c_void,
    ld: hipblasLtMatrixLayout_t,
) -> Problem {
    Problem::Raw(Raw { desc, alpha, beta, data: [a, b, c, d], layouts: [la, lb, lc, ld] })
}

ctor!(
    "_ZN13hipblaslt_ext4Gemm",
    "EPvP27hipblasLtMatmulDescOpaque_tPKvS5_P29hipblasLtMatrixLayoutOpaque_tS5_S7_S5_S5_S7_S1_S7_",
    fn(
        this: *mut Instance,
        h: hipblasLtHandle_t,
        desc: hipblasLtMatmulDesc_t,
        alpha: *const c_void,
        a: *const c_void,
        la: hipblasLtMatrixLayout_t,
        b: *const c_void,
        lb: hipblasLtMatrixLayout_t,
        beta: *const c_void,
        c: *const c_void,
        lc: hipblasLtMatrixLayout_t,
        d: *mut c_void,
        ld: hipblasLtMatrixLayout_t
    ) {
        unsafe {
            instance_new(this, h, GEMM, ProblemType::default());
            set_problems(this, vec![raw(desc, alpha, a, la, b, lb, beta, c, lc, d, ld)]);
        }
    }
);

export! { "_ZN13hipblaslt_ext4Gemm10setProblemEP27hipblasLtMatmulDescOpaque_tPKvS4_P29hipblasLtMatrixLayoutOpaque_tS4_S6_S4_S4_S6_PvS6_"
fn gemm_set_raw(
    this: *mut Instance,
    desc: hipblasLtMatmulDesc_t,
    alpha: *const c_void,
    a: *const c_void,
    la: hipblasLtMatrixLayout_t,
    b: *const c_void,
    lb: hipblasLtMatrixLayout_t,
    beta: *const c_void,
    c: *const c_void,
    lc: hipblasLtMatrixLayout_t,
    d: *mut c_void,
    ld: hipblasLtMatrixLayout_t,
) -> Status {
    set_problems(this, vec![raw(desc, alpha, a, la, b, lb, beta, c, lc, d, ld)])
}}

export! { "_ZN13hipblaslt_ext4Gemm10setProblemEllllRNS_12GemmEpilogueERNS_10GemmInputsE"
fn gemm_set(this: *mut Instance, m: i64, n: i64, k: i64, batch: i64, e: Pimpl<Epilogue>, i: Pimpl<Inputs>) -> Status {
    let ty = state(this).ty;
    let sizes = Sizes::packed(&ty, m, n, k, batch);
    set_problems(this, vec![Problem::Ext { sizes, ty, epilogue: *imp(e), inputs: *imp(i) }])
}}

export! { "_ZN13hipblaslt_ext4Gemm10setProblemEllllllllllllRNS_12GemmEpilogueERNS_10GemmInputsERNS_15GemmProblemTypeE"
fn gemm_set_strided(
    this: *mut Instance,
    m: i64,
    n: i64,
    k: i64,
    batch: i64,
    lda: i64,
    ldb: i64,
    ldc: i64,
    ldd: i64,
    sa: i64,
    sb: i64,
    sc: i64,
    sd: i64,
    e: Pimpl<Epilogue>,
    i: Pimpl<Inputs>,
    t: Pimpl<ProblemType>,
) -> Status {
    let sizes = Sizes { m, n, k, batch, ld: [lda, ldb, ldc, ldd], stride: [sa, sb, sc, sd] };
    let ty = *imp(t);
    state(this).ty = ty;
    set_problems(this, vec![Problem::Ext { sizes, ty, epilogue: *imp(e), inputs: *imp(i) }])
}}

/// The problem type an instance's first problem has, or its own.
unsafe fn first_type(this: *mut Instance) -> ProblemType {
    // SAFETY: a live instance.
    let s = unsafe { state(this) };
    match s.problems.first() {
        Some(Problem::Ext { ty, .. }) => *ty,
        _ => s.ty,
    }
}

#[unsafe(export_name = "_ZN13hipblaslt_ext4Gemm15getProblemTypesEv")]
unsafe extern "C" fn gemm_types(out: Pimpl<ProblemType>, this: *mut Instance) -> Pimpl<ProblemType> {
    // SAFETY: memory for the returned object and a live instance.
    unsafe { out.write(boxed(first_type(this))) };
    out
}

#[unsafe(export_name = "_ZN13hipblaslt_ext11GroupedGemm15getProblemTypesEv")]
unsafe extern "C" fn grouped_types(
    out: *mut Vector<*mut ProblemType>,
    this: *mut Instance,
) -> *mut Vector<*mut ProblemType> {
    // SAFETY: a live instance; memory for the returned vector, whose elements are value objects (pointers).
    unsafe {
        let s = state(this);
        let types: Vec<_> = s
            .problems
            .iter()
            .map(|p| {
                boxed(match p {
                    Problem::Ext { ty, .. } => *ty,
                    Problem::Raw(_) => s.ty,
                })
            })
            .collect();
        Vector::assign(out, &types, true);
    }
    out
}

/// The elements of vectors that must have `n` each.
unsafe fn same_length<'a, T: Copy>(n: usize, v: *const Vector<T>) -> Result<&'a [T], Status> {
    // SAFETY: the caller's vector.
    let items = unsafe { (*v).items() };
    if items.len() == n { Ok(items) } else { Err(HIPBLAS_STATUS_INVALID_VALUE) }
}

/// Grouped extension problems; `ld` and `stride`, if given, are the 8 vectors of leading dimensions and strides.
unsafe fn grouped(
    this: *mut Instance,
    sizes: [*const Vector<i64>; 4],
    strides: Option<[*const Vector<i64>; 8]>,
    e: *const Vector<*mut Epilogue>,
    i: *const Vector<*mut Inputs>,
    t: Option<Pimpl<ProblemType>>,
) -> Result<Vec<Problem>, Status> {
    // SAFETY: the caller's vectors of value objects and a live instance.
    unsafe {
        let n = (*sizes[0]).items().len();
        let [m, nn, k, b] = [
            same_length(n, sizes[0])?,
            same_length(n, sizes[1])?,
            same_length(n, sizes[2])?,
            same_length(n, sizes[3])?,
        ];
        let (e, i) = (same_length(n, e)?, same_length(n, i)?);
        let st = match strides {
            Some(v) => {
                let mut out = [&[][..]; 8];
                for (o, v) in out.iter_mut().zip(v) {
                    *o = same_length(n, v)?;
                }
                Some(out)
            }
            None => None,
        };
        let ty = match t {
            Some(t) => *imp(t),
            None => state(this).ty,
        };
        Ok((0..n)
            .map(|x| {
                let sizes = match st {
                    Some(s) => Sizes {
                        m: m[x],
                        n: nn[x],
                        k: k[x],
                        batch: b[x],
                        ld: [s[0][x], s[1][x], s[2][x], s[3][x]],
                        stride: [s[4][x], s[5][x], s[6][x], s[7][x]],
                    },
                    None => Sizes::packed(&ty, m[x], nn[x], k[x], b[x]),
                };
                Problem::Ext { sizes, ty, epilogue: *e[x], inputs: *i[x] }
            })
            .collect())
    }
}

type Longs = *const Vector<i64>;

export! { "_ZN13hipblaslt_ext11GroupedGemm10setProblemERSt6vectorIlSaIlEES4_S4_S4_RS1_INS_12GemmEpilogueESaIS5_EERS1_INS_10GemmInputsESaIS9_EE"
fn grouped_set(
    this: *mut Instance,
    m: Longs,
    n: Longs,
    k: Longs,
    b: Longs,
    e: *const Vector<*mut Epilogue>,
    i: *const Vector<*mut Inputs>,
) -> Status {
    set_problems(this, or_return!(grouped(this, [m, n, k, b], None, e, i, None)))
}}

export! { "_ZN13hipblaslt_ext11GroupedGemm10setProblemERSt6vectorIlSaIlEES4_S4_S4_S4_S4_S4_S4_S4_S4_S4_S4_RS1_INS_12GemmEpilogueESaIS5_EERS1_INS_10GemmInputsESaIS9_EERNS_15GemmProblemTypeE"
fn grouped_set_strided(
    this: *mut Instance,
    m: Longs,
    n: Longs,
    k: Longs,
    b: Longs,
    lda: Longs,
    ldb: Longs,
    ldc: Longs,
    ldd: Longs,
    sa: Longs,
    sb: Longs,
    sc: Longs,
    sd: Longs,
    e: *const Vector<*mut Epilogue>,
    i: *const Vector<*mut Inputs>,
    t: Pimpl<ProblemType>,
) -> Status {
    let p = or_return!(grouped(this, [m, n, k, b], Some([lda, ldb, ldc, ldd, sa, sb, sc, sd]), e, i, Some(t)));
    state(this).ty = *imp(t);
    set_problems(this, p)
}}

type Descs = *const Vector<hipblasLtMatmulDesc_t>;
type Ptrs = *const Vector<*mut c_void>;
type Layouts = *const Vector<hipblasLtMatrixLayout_t>;

/// Grouped problems given by descriptors.
unsafe fn grouped_raw(
    desc: Descs,
    alpha: Ptrs,
    a: Ptrs,
    la: Layouts,
    b: Ptrs,
    lb: Layouts,
    beta: Ptrs,
    c: Ptrs,
    lc: Layouts,
    d: Ptrs,
    ld: Layouts,
) -> Result<Vec<Problem>, Status> {
    // SAFETY: the caller's vectors.
    unsafe {
        let n = (*desc).items().len();
        let desc = same_length(n, desc)?;
        let [alpha, a, b, beta, c, d] = [
            same_length(n, alpha)?,
            same_length(n, a)?,
            same_length(n, b)?,
            same_length(n, beta)?,
            same_length(n, c)?,
            same_length(n, d)?,
        ];
        let [la, lb, lc, ld] = [same_length(n, la)?, same_length(n, lb)?, same_length(n, lc)?, same_length(n, ld)?];
        Ok((0..n)
            .map(|x| raw(desc[x], alpha[x], a[x], la[x], b[x], lb[x], beta[x], c[x], lc[x], d[x], ld[x]))
            .collect())
    }
}

export! { "_ZN13hipblaslt_ext11GroupedGemm10setProblemERSt6vectorIP27hipblasLtMatmulDescOpaque_tSaIS3_EERS1_IPvSaIS7_EESA_RS1_IP29hipblasLtMatrixLayoutOpaque_tSaISC_EESA_SF_SA_SA_SF_SA_SF_"
fn grouped_set_raw(
    this: *mut Instance,
    desc: Descs,
    alpha: Ptrs,
    a: Ptrs,
    la: Layouts,
    b: Ptrs,
    lb: Layouts,
    beta: Ptrs,
    c: Ptrs,
    lc: Layouts,
    d: Ptrs,
    ld: Layouts,
) -> Status {
    set_problems(this, or_return!(grouped_raw(desc, alpha, a, la, b, lb, beta, c, lc, d, ld)))
}}

ctor!(
    "_ZN13hipblaslt_ext11GroupedGemm",
    "EPvRSt6vectorIP27hipblasLtMatmulDescOpaque_tSaIS4_EERS2_IS1_SaIS1_EESA_RS2_IP29hipblasLtMatrixLayoutOpaque_tSaISC_EESA_SF_SA_SA_SF_SA_SF_",
    fn(
        this: *mut Instance,
        h: hipblasLtHandle_t,
        desc: Descs,
        alpha: Ptrs,
        a: Ptrs,
        la: Layouts,
        b: Ptrs,
        lb: Layouts,
        beta: Ptrs,
        c: Ptrs,
        lc: Layouts,
        d: Ptrs,
        ld: Layouts
    ) {
        unsafe {
            instance_new(this, h, GROUPED_GEMM, ProblemType::default());
            if let Ok(p) = grouped_raw(desc, alpha, a, la, b, lb, beta, c, lc, d, ld) {
                set_problems(this, p);
            }
        }
    }
);

export! { "_ZN13hipblaslt_ext12GemmInstance16algoGetHeuristicEiRKNS_14GemmPreferenceERSt6vectorI33_hipblasLtMatmulHeuristicResult_tSaIS5_EE"
fn instance_heuristic(
    this: *mut Instance,
    requested: c_int,
    pref: Pimpl<Preference>,
    out: *mut Vector<hipblasLtMatmulHeuristicResult_t>,
) -> Status {
    let s = state(this);
    let Some(p) = s.described.first() else { return HIPBLAS_STATUS_INVALID_VALUE };
    if imp(pref).streamk_tile_scheduling != 0 {
        return HIPBLAS_STATUS_NOT_SUPPORTED;
    }
    // AMD's instance's heuristic, on gfx950.
    match crate::real::amd() {
        Err(e) => return e,
        Ok(Some(l)) => {
            let mut inst = or_return!(amd_instance(l, this));
            let (st, found) = inst.heuristic(requested, imp(pref).max_workspace);
            Vector::assign(out, &found, false);
            return st;
        }
        Ok(None) => {}
    }
    match heuristics((*this).handle, p, requested, imp(pref).max_workspace) {
        Ok(mut found) => {
            // The algorithms that run every problem of a group, as hipBLASLt's grouped solutions do.
            if s.described.len() > 1 {
                found.retain(|r| workspace_for((*this).handle, &s.described, &r.algo).is_ok());
            }
            Vector::assign(out, &found, false);
            if found.is_empty() { HIPBLAS_STATUS_NOT_SUPPORTED } else { HIPBLAS_STATUS_SUCCESS }
        }
        Err(s) => s,
    }
}}

/// The workspace `algo` (with a tuning, if any) needs for the instance's problems: AMD's library's answer on
/// gfx950, else cuBLASLt's for the configuration.
///
/// # Safety
/// A live instance.
unsafe fn workspace_of(
    this: *mut Instance,
    algo: &hipblasLtMatmulAlgo_t,
    tuning: Option<(u16, i16)>,
) -> Result<usize, Status> {
    // SAFETY: as the caller promises.
    unsafe {
        match crate::real::amd()? {
            Some(l) => {
                let mut inst = amd_instance(l, this)?;
                let mut t = tuning.map(|(k, w)| crate::real::Tuning::new(l, k, w));
                inst.supported(algo, t.as_mut())
            }
            None => {
                let algo = match tuning {
                    Some(t) => tuned(algo, t),
                    None => *algo,
                };
                workspace_for((*this).handle, &state(this).described, &algo)
            }
        }
    }
}

/// Writes the workspace `algo` needs for the instance's problems to `size`.
unsafe fn supported(
    this: *mut Instance,
    algo: *const hipblasLtMatmulAlgo_t,
    tuning: Option<(u16, i16)>,
    size: *mut usize,
) -> Status {
    // SAFETY: a live instance; the caller's algorithm and size.
    unsafe {
        match workspace_of(this, &*algo, tuning) {
            Ok(n) => {
                size.write(n);
                HIPBLAS_STATUS_SUCCESS
            }
            Err(s) => s,
        }
    }
}

export! { "_ZN13hipblaslt_ext12GemmInstance15isAlgoSupportedER22_hipblasLtMatmulAlgo_tRm"
fn instance_supported(this: *mut Instance, algo: *mut hipblasLtMatmulAlgo_t, size: *mut usize) -> Status {
    supported(this, algo, None, size)
}}

/// zlocm's configuration `algo` (`algo.rs`, where ROCm has no library) with a tuning's split-K count and workgroup mapping as cuBLASLt's split-K count (reduced in the compute
/// type in the workspace, as hipBLASLt's global split-U is, unless the algorithm names a reduction) and CTA swizzling
/// (on for a mapping of more than one workgroup); 0 keeps the algorithm's own, as in hipBLASLt.
///
fn tuned(algo: &hipblasLtMatmulAlgo_t, (split_k, wgm): (u16, i16)) -> hipblasLtMatmulAlgo_t {
    let mut a = *algo;
    let t = Tuning { split_k, wgm };
    if t.split_k != 0 {
        a.data[4..6].copy_from_slice(&t.split_k.to_le_bytes());
        if t.split_k > 1 && a.data[6] == 0 {
            a.data[6] = 2; // CUBLASLT_REDUCTION_SCHEME_COMPUTE_TYPE
        }
    }
    if t.wgm != 0 {
        a.data[7] = u8::from(t.wgm.unsigned_abs() > 1);
    }
    a
}

export! { "_ZN13hipblaslt_ext12GemmInstance15isAlgoSupportedER22_hipblasLtMatmulAlgo_tRNS_10GemmTuningERm"
fn instance_supported_tuned(
    this: *mut Instance,
    algo: *mut hipblasLtMatmulAlgo_t,
    tuning: Pimpl<Tuning>,
    size: *mut usize,
) -> Status {
    let t = &**tuning;
    supported(this, algo, Some((t.split_k, t.wgm)), size)
}}

/// Chooses the algorithm (an AMD solution on gfx950, checked by AMD's library), tuning and workspace the instance
/// runs with.
unsafe fn initialize(
    this: *mut Instance,
    algo: *const hipblasLtMatmulAlgo_t,
    tuning: Option<(u16, i16)>,
    workspace: *mut c_void,
) -> Status {
    // SAFETY: a live instance and the caller's algorithm.
    unsafe {
        let algo = *algo;
        match workspace_of(this, &algo, tuning) {
            Ok(n) => {
                let s = state(this);
                s.algo = Some(algo);
                s.tuning = tuning;
                s.workspace = workspace;
                s.workspace_size = n;
                HIPBLAS_STATUS_SUCCESS
            }
            Err(e) => e,
        }
    }
}

export! { "_ZN13hipblaslt_ext12GemmInstance10initializeERK22_hipblasLtMatmulAlgo_tPvbP12ihipStream_t"
fn instance_initialize(
    this: *mut Instance,
    algo: *const hipblasLtMatmulAlgo_t,
    workspace: *mut c_void,
    _user_args: bool,
    _stream: Stream,
) -> Status {
    initialize(this, algo, None, workspace)
}}

export! { "_ZN13hipblaslt_ext12GemmInstance10initializeERK22_hipblasLtMatmulAlgo_tRNS_10GemmTuningEPvbP12ihipStream_t"
fn instance_initialize_tuned(
    this: *mut Instance,
    algo: *const hipblasLtMatmulAlgo_t,
    tuning: Pimpl<Tuning>,
    workspace: *mut c_void,
    _user_args: bool,
    _stream: Stream,
) -> Status {
    let t = &**tuning;
    initialize(this, algo, Some((t.split_k, t.wgm)), workspace)
}}

/// Runs the instance's problems with its algorithm and workspace.
unsafe fn run_all(this: *mut Instance, stream: Stream) -> Status {
    // SAFETY: a live instance; the problems' data are the caller's.
    unsafe {
        let s = state(this);
        // AMD's solution names the product; cuBLASLt (or zlocm's kernel) picks how to compute it. Where ROCm has no
        // library, the algorithm is zlocm's cuBLASLt configuration.
        let algo = match crate::real::amd() {
            Ok(None) => s.algo.map(|a| match s.tuning {
                Some(t) => tuned(&a, t),
                None => a,
            }),
            _ => None,
        };
        for p in &s.described {
            or_return!(ok(matmul((*this).handle, p, algo.as_ref(), s.workspace, s.workspace_size, stream)));
        }
    }
    HIPBLAS_STATUS_SUCCESS
}

/// Runs the instance on AMD's library and Tensile's kernels (`ZLOCM_TENSILE=1`): its `Gemm` or `GroupedGemm`
/// initialized with the instance's algorithm and tuning, then run (with the device arguments of a grouped run).
///
/// # Safety
/// A live, initialized instance; the problems' data, workspace and arguments are the caller's.
unsafe fn exact_run(
    l: &crate::real::Lib,
    this: *mut Instance,
    device_args: Option<*mut c_void>,
    stream: Stream,
    events: [*mut c_void; 2],
) -> Status {
    // SAFETY: as the caller promises.
    unsafe {
        let s = state(this);
        let Some(algo) = s.algo else { return HIPBLAS_STATUS_INVALID_VALUE };
        let mut inst = or_return!(amd_instance(l, this));
        let mut t = s.tuning.map(|(k, w)| crate::real::Tuning::new(l, k, w));
        inst.run(&algo, t.as_mut(), s.workspace, device_args, stream.cast(), events)
    }
}

/// Records `event` on `stream`, if there is one.
unsafe fn record(event: *mut c_void, stream: Stream) -> Result<(), Status> {
    if event.is_null() {
        return Ok(());
    }
    let d = crate::hipblas::driver().ok_or(HIPBLAS_STATUS_NOT_INITIALIZED)?;
    // SAFETY: the caller's event and stream (CUDA's, as libamdhip64 passes them).
    match unsafe { (d.cuEventRecord)(event, stream) } {
        0 => Ok(()),
        _ => Err(HIPBLAS_STATUS_EXECUTION_FAILED),
    }
}

export! { "_ZN13hipblaslt_ext12GemmInstance3runEP12ihipStream_tP11ihipEvent_tS4_"
fn instance_run(this: *mut Instance, stream: Stream, start: *mut c_void, stop: *mut c_void) -> Status {
    let s = state(this);
    if s.described.len() != s.problems.len() {
        return HIPBLAS_STATUS_INVALID_VALUE;
    }
    if let Some(l) = crate::real::exact() {
        return exact_run(l, this, None, stream, [start, stop]);
    }
    or_return!(record(start, stream));
    or_return!(ok(run_all(this, stream)));
    or_return!(record(stop, stream));
    HIPBLAS_STATUS_SUCCESS
}}

/// hipBLASLt's `UserArguments`: one grouped problem's sizes and data, as kernels read them.
#[repr(C, packed)]
#[derive(Clone, Copy)]
struct UserArguments {
    m: u32,
    n: u32,
    batch: u32,
    k: u32,
    d: *mut c_void,
    c: *mut c_void,
    a: *mut c_void,
    b: *mut c_void,
    stride: [u32; 8],
    alpha: [u8; 16],
    beta: [u8; 16],
    scale: [*mut c_void; 4],
    scale_alpha_vec: *mut c_void,
    bias: *mut c_void,
    bias_type: c_int,
    reserved: u32,
    e: *mut c_void,
    stride_e: [u32; 2],
    act: [f32; 2],
    activation: c_int,
}

const _: () = assert!(size_of::<UserArguments>() == 196);

// Each problem's arguments as the group's kernel reads them (TensileLite's `DeviceUserArguments<float>`): sizes, data,
// leading dimensions and strides, alpha and beta, scales, bias, aux, the activation of the epilogue and its arguments.
export! { "_ZN13hipblaslt_ext11GroupedGemm37getDefaultValueForDeviceUserArgumentsEPv"
fn grouped_defaults(this: *mut Instance, out: *mut c_void) -> Status {
    let s = state(this);
    if s.described.is_empty() {
        return HIPBLAS_STATUS_INVALID_VALUE;
    }
    let out = out.cast::<UserArguments>();
    for (x, d) in s.described.iter().enumerate() {
        let (p, kind) = or_return!(crate::own::describe(d.desc, d.layouts, d.alpha, d.beta, d.data));
        let size = match kind.scale_type as u32 {
            HIP_R_16F => 2,
            HIP_R_64F => 8,
            _ => 4,
        };
        let args = UserArguments {
            m: p.m as u32,
            n: p.n as u32,
            batch: p.batch as u32,
            k: p.k as u32,
            d: p.d,
            c: p.c.cast_mut(),
            a: p.a.cast_mut(),
            b: p.b.cast_mut(),
            stride: [p.ld[3], p.stride[3], p.ld[2], p.stride[2], p.ld[0], p.stride[0], p.ld[1], p.stride[1]]
                .map(|v| v as u32),
            alpha: scale(d.alpha, size, [0; 16]),
            beta: scale(d.beta, size, [0; 16]),
            scale: [p.scale_a, p.scale_b, p.scale_c, p.scale_d].map(|v| v.cast_mut().cast()),
            scale_alpha_vec: p.alpha_vec.cast_mut().cast(),
            bias: p.bias,
            bias_type: p.bias_type,
            reserved: 0,
            e: p.e,
            stride_e: [p.ld[4] as u32, p.stride[4] as u32],
            act: [p.act0, p.act1],
            activation: p.act,
        };
        out.add(x).write_unaligned(args);
    }
    HIPBLAS_STATUS_SUCCESS
}}

// The group in one launch of zlocm's kernel, which reads the arguments where they are, in device memory, when the
// stream reaches it (no copy to the host, no synchronization); the types, operations and epilogue are the problems'
// as set (a group shares them), the sizes and pointers the arguments'.
export! { "_ZN13hipblaslt_ext11GroupedGemm3runEPvP12ihipStream_t"
fn grouped_run(this: *mut Instance, device_args: *mut c_void, stream: Stream) -> Status {
    if let Some(l) = crate::real::exact() {
        return exact_run(l, this, Some(device_args), stream, [null_mut(); 2]);
    }
    let s = state(this);
    let Some(first) = s.described.first() else { return HIPBLAS_STATUS_INVALID_VALUE };
    let (_, mut kind) = or_return!(crate::own::describe(first.desc, first.layouts, null(), null(), [null(); 4]));
    kind.amax_d = null_mut();
    let mut tiles = 0;
    for d in &s.described {
        let (p, _) = or_return!(crate::own::describe(d.desc, d.layouts, null(), null(), [null(); 4]));
        tiles += crate::own::tiles(p.m, p.n, p.batch);
    }
    match crate::own::run_grouped(device_args, s.described.len() as i32, tiles, &kind, stream.cast()) {
        Ok(()) => HIPBLAS_STATUS_SUCCESS,
        Err(e) => e,
    }
}}

#[unsafe(export_name = "_ZN13hipblaslt_ext12GemmInstance11getGemmTypeEv")]
unsafe extern "C" fn instance_type(this: *mut Instance) -> u32 {
    // SAFETY: a live instance.
    unsafe { (*this).gemm_type }
}

#[unsafe(export_name = "_ZN13hipblaslt_ext12GemmInstance12getGemmCountEv")]
unsafe extern "C" fn instance_count(this: *mut Instance) -> usize {
    // SAFETY: a live instance.
    unsafe { (*this).gemm_count }
}

#[unsafe(export_name = "_ZN13hipblaslt_ext12GemmInstance20setMaxWorkspaceBytesEm")]
unsafe extern "C" fn instance_set_workspace(this: *mut Instance, n: usize) {
    // SAFETY: a live instance.
    unsafe { (*this).workspace_bytes = n }
}

#[unsafe(export_name = "_ZNK13hipblaslt_ext12GemmInstance20getMaxWorkspaceBytesEv")]
unsafe extern "C" fn instance_workspace(this: *mut Instance) -> usize {
    // SAFETY: a live instance.
    unsafe { (*this).workspace_bytes }
}

/// The name of an algorithm's solution or kernel: AMD's library's on gfx950 ("" without the library); else, for
/// zlocm's cuBLASLt configurations, its static fields (which its index stands for), with the runtime fields too for
/// the kernel. "" for a negative index, as in hipBLASLt.
fn algo_name(h: hipblasLtHandle_t, a: Option<&hipblasLtMatmulAlgo_t>, kernel: bool) -> String {
    if a.is_none_or(|a| algo_index(a) < 0) {
        return String::new();
    }
    match crate::real::amd() {
        Err(_) => return String::new(),
        Ok(Some(l)) => return a.map_or_else(String::new, |a| l.name(h, a, kernel)),
        Ok(None) => {}
    }
    let Some(c) = a.and_then(crate::algo::Config::of_hip) else { return String::new() };
    let mut name =
        format!("cublasLt_algo{}_tile{}_stages{}_inner{}_cluster{}", c.id, c.tile, c.stages, c.inner, c.cluster);
    if kernel {
        name += &format!("_splitk{}_reduction{}_swizzle{}_custom{}", c.splitk, c.reduction, c.swizzle, c.custom);
    }
    name
}

#[unsafe(export_name = "_ZN13hipblaslt_ext12GemmInstance15getSolutionNameB5cxx11Ev")]
unsafe extern "C" fn instance_solution(out: *mut CxxString, this: *mut Instance) -> *mut CxxString {
    // SAFETY: a live instance; memory for the returned string.
    unsafe { string(out, &algo_name((*this).handle, state(this).algo.as_ref(), false)) }
}

#[unsafe(export_name = "_ZN13hipblaslt_ext12GemmInstance13getKernelNameB5cxx11Ev")]
unsafe extern "C" fn instance_kernel(out: *mut CxxString, this: *mut Instance) -> *mut CxxString {
    // SAFETY: a live instance; memory for the returned string.
    unsafe { string(out, &algo_name((*this).handle, state(this).algo.as_ref(), true)) }
}

#[unsafe(export_name = "_ZN13hipblaslt_ext23getSolutionNameFromAlgoB5cxx11EPvR22_hipblasLtMatmulAlgo_t")]
unsafe extern "C" fn solution_of(
    out: *mut CxxString,
    h: hipblasLtHandle_t,
    a: *mut hipblasLtMatmulAlgo_t,
) -> *mut CxxString {
    // SAFETY: the caller's algorithm; memory for the returned string.
    unsafe { string(out, &algo_name(h, a.as_ref(), false)) }
}

#[unsafe(export_name = "_ZN13hipblaslt_ext21getKernelNameFromAlgoB5cxx11EPvR22_hipblasLtMatmulAlgo_t")]
unsafe extern "C" fn kernel_of(
    out: *mut CxxString,
    h: hipblasLtHandle_t,
    a: *mut hipblasLtMatmulAlgo_t,
) -> *mut CxxString {
    // SAFETY: the caller's algorithm; memory for the returned string.
    unsafe { string(out, &algo_name(h, a.as_ref(), true)) }
}

#[unsafe(export_name = "_ZN13hipblaslt_ext15gemmType2StringB5cxx11ENS_8GemmTypeE")]
unsafe extern "C" fn gemm_type_name(out: *mut CxxString, ty: u32) -> *mut CxxString {
    let name = match ty {
        GEMM => "HIPBLASLT_GEMM",
        GROUPED_GEMM => "HIPBLASLT_GROUPED_GEMM",
        _ => "",
    };
    // SAFETY: memory for the returned string.
    unsafe { string(out, name) }
}

// ---------------------------------------------------------------------------------------------------------------
// Algorithms

// Every solution of AMD's gfx950 library for the gemm type, operations and types (AMD's library's answer). Where ROCm
// has no library: every configuration cuBLASLt has for the types (`algo::all`), the gemm type and operations not
// narrowing the list, the algorithms being checked against each problem (`matmulIsAlgoSupported`); the workspace
// allowed is hipBLASLt's for an index (`SIZE_MAX`), the size needed 0 until checked.
export! { "_ZN13hipblaslt_ext11getAllAlgosEPvNS_8GemmTypeE18hipblasOperation_tS2_11hipDataTypeS3_S3_S3_20hipblasComputeType_tRSt6vectorI33_hipblasLtMatmulHeuristicResult_tSaIS6_EE"
fn all_algos(
    h: hipblasLtHandle_t,
    gemm_type: u32,
    op_a: u32,
    op_b: u32,
    a: u32,
    b: u32,
    c: u32,
    d: u32,
    compute: u32,
    out: *mut Vector<hipblasLtMatmulHeuristicResult_t>,
) -> Status {
    match crate::real::amd() {
        Err(e) => return e,
        Ok(Some(l)) => {
            let (st, found) = l.all(h, gemm_type, [op_a, op_b], [a, b, c, d], compute);
            Vector::assign(out, &found, false);
            return st;
        }
        Ok(None) => {}
    }
    let Ok(lt) = crate::nv::lt() else { return HIPBLAS_STATUS_NOT_INITIALIZED };
    let types = [a, b, c, d].map(crate::convert::data_type);
    let (Some(compute), [Some(a), Some(b), Some(c), Some(d)]) = (crate::convert::compute_type(compute), types) else {
        Vector::assign(out, &[], false);
        return HIPBLAS_STATUS_INVALID_VALUE;
    };
    let found: Vec<_> = crate::algo::all(lt, h.cast(), [compute, crate::algo::scale_of(compute), a, b, c, d])
        .iter()
        .filter_map(|config| config.to_hip(usize::MAX))
        .map(|algo| hipblasLtMatmulHeuristicResult_t {
            algo,
            workspaceSize: 0,
            state: HIPBLAS_STATUS_SUCCESS,
            wavesCount: 0.0,
            reserved: [0; 4],
        })
        .collect();
    Vector::assign(out, &found, false);
    HIPBLAS_STATUS_SUCCESS
}}

#[unsafe(export_name = "_ZN13hipblaslt_ext16getIndexFromAlgoER22_hipblasLtMatmulAlgo_t")]
unsafe extern "C" fn index_of(algo: *mut hipblasLtMatmulAlgo_t) -> c_int {
    // SAFETY: the caller's algorithm.
    unsafe { algo_index(&*algo) }
}

export! { "_ZN13hipblaslt_ext17getAlgosFromIndexEPvRSt6vectorIiSaIiEERS1_I33_hipblasLtMatmulHeuristicResult_tSaIS5_EE"
fn algos_of(
    h: hipblasLtHandle_t,
    index: *const Vector<c_int>,
    out: *mut Vector<hipblasLtMatmulHeuristicResult_t>,
) -> Status {
    match crate::real::amd() {
        Err(e) => return e,
        Ok(Some(l)) => {
            let (st, found) = l.from_index(h, (*index).items());
            Vector::assign(out, &found, false);
            return st;
        }
        Ok(None) => {}
    }
    // hipBLASLt's: each index's algorithm with the workspace allowed `SIZE_MAX` and needed 0; an index with no
    // solution (a negative one here) is left out and makes the status INVALID_VALUE.
    let items = (*index).items();
    let found: Vec<_> = items
        .iter()
        .filter_map(|&k| crate::algo::Config::of_index(k)?.to_hip(usize::MAX))
        .map(|algo| hipblasLtMatmulHeuristicResult_t {
            algo,
            workspaceSize: 0,
            state: HIPBLAS_STATUS_SUCCESS,
            wavesCount: 0.0,
            reserved: [0; 4],
        })
        .collect();
    Vector::assign(out, &found, false);
    if found.len() < items.len() { HIPBLAS_STATUS_INVALID_VALUE } else { HIPBLAS_STATUS_SUCCESS }
}}

unsafe fn matmul_workspace(
    h: hipblasLtHandle_t,
    desc: hipblasLtMatmulDesc_t,
    layouts: [hipblasLtMatrixLayout_t; 4],
    algo: &hipblasLtMatmulAlgo_t,
) -> Result<usize, Status> {
    match crate::real::amd()? {
        Some(l) => unsafe { l.supported(h, desc.cast(), layouts.map(|x| x.cast()), algo) },
        None => unsafe { algo_check(h, desc, layouts, algo) },
    }
}

export! { "_ZN13hipblaslt_ext21matmulIsAlgoSupportedEPvP27hipblasLtMatmulDescOpaque_tPKvP29hipblasLtMatrixLayoutOpaque_tS6_S4_S6_S6_R22_hipblasLtMatmulAlgo_tRm"
fn matmul_supported(
    h: hipblasLtHandle_t,
    desc: hipblasLtMatmulDesc_t,
    _alpha: *const c_void,
    la: hipblasLtMatrixLayout_t,
    lb: hipblasLtMatrixLayout_t,
    _beta: *const c_void,
    lc: hipblasLtMatrixLayout_t,
    ld: hipblasLtMatrixLayout_t,
    algo: *mut hipblasLtMatmulAlgo_t,
    size: *mut usize,
) -> Status {
    match matmul_workspace(h, desc, [la, lb, lc, ld], &*algo) {
        Ok(n) => {
            size.write(n);
            HIPBLAS_STATUS_SUCCESS
        }
        Err(s) => s,
    }
}}

export! { "_ZN13hipblaslt_ext19isSolutionSupportedEP33_hipblasLtMatmulHeuristicResult_tPvP27hipblasLtMatmulDescOpaque_tPKvP29hipblasLtMatrixLayoutOpaque_tS8_S6_S8_S8_PmPi"
fn is_solution_supported(
    result: *mut hipblasLtMatmulHeuristicResult_t,
    h: hipblasLtHandle_t,
    desc: hipblasLtMatmulDesc_t,
    _alpha: *const c_void,
    la: hipblasLtMatrixLayout_t,
    lb: hipblasLtMatrixLayout_t,
    _beta: *const c_void,
    lc: hipblasLtMatrixLayout_t,
    ld: hipblasLtMatrixLayout_t,
    size: *mut usize,
    count: *mut c_int,
) -> Status {
    let layouts = [la, lb, lc, ld];
    if h.is_null() || desc.is_null() || layouts.iter().any(|l| l.is_null()) {
        return HIPBLAS_STATUS_INVALID_VALUE;
    }
    let Some(result) = result.as_mut() else { return HIPBLAS_STATUS_INVALID_VALUE };
    for layout in layouts {
        let mut order = 0u32;
        let status = hipblasLtMatrixLayoutGetAttribute(
            layout, HIPBLASLT_MATRIX_LAYOUT_ORDER, (&raw mut order).cast(), size_of::<u32>(), null_mut(),
        );
        if status != HIPBLAS_STATUS_SUCCESS {
            return status;
        }
        if order == zlocm_blas_sys::hipblasLtOrder_t::HIPBLASLT_ORDER_ROW {
            return HIPBLAS_STATUS_NOT_SUPPORTED;
        }
    }
    // rocBLAS uses a zero index to request no explicit solution.
    if algo_index(&result.algo) == 0 {
        return HIPBLAS_STATUS_SUCCESS;
    }
    let Some(count) = count.as_mut() else { return HIPBLAS_STATUS_INVALID_VALUE };
    let status = match matmul_workspace(h, desc, layouts, &result.algo) {
        Ok(workspace) => {
            result.workspaceSize = workspace;
            *count = count.saturating_add(1);
            HIPBLAS_STATUS_SUCCESS
        }
        Err(status) => status,
    };
    if let Some(size) = size.as_mut() {
        *size = result.workspaceSize;
    }
    status
}}

// Whether the problem has a solution tuned for exactly its sizes: -1 for a null argument, else AMD's gfx950 library's
// answer; 0 where ROCm has no library.
export! { "_ZN13hipblaslt_ext13matmulIsTunedEPvP27hipblasLtMatmulDescOpaque_tP29hipblasLtMatrixLayoutOpaque_tS4_S4_S4_"
fn matmul_is_tuned(
    h: hipblasLtHandle_t,
    desc: hipblasLtMatmulDesc_t,
    la: hipblasLtMatrixLayout_t,
    lb: hipblasLtMatrixLayout_t,
    lc: hipblasLtMatrixLayout_t,
    ld: hipblasLtMatrixLayout_t,
) -> c_int {
    if h.is_null() || desc.is_null() || [la, lb, lc, ld].iter().any(|l| l.is_null()) {
        return -1;
    }
    match crate::real::amd() {
        Err(_) => 0,
        Ok(Some(l)) => l.tuned(h, desc.cast(), [la, lb, lc, ld].map(|x| x.cast())),
        Ok(None) => 0,
    }
}}

// `GemmProblemType::GemmProblemTypeImpl` is `ProblemType`.
ctor!("_ZN13hipblaslt_ext15GemmProblemType", "ERKNS0_19GemmProblemTypeImplE", fn(this: Pimpl<ProblemType>, t: *const ProblemType) {
    unsafe { this.write(boxed(*t)) }
});

#[unsafe(export_name = "_ZN13hipblaslt_ext15GemmProblemTypeaSERKNS0_19GemmProblemTypeImplE")]
unsafe extern "C" fn problem_type_assign(this: Pimpl<ProblemType>, t: *const ProblemType) -> Pimpl<ProblemType> {
    // SAFETY: a live object and the caller's implementation.
    unsafe { unbox(this.replace(boxed(*t))) };
    this
}

export! { "_ZN13hipblaslt_ext10copyMatmulEP27hipblasLtMatmulDescOpaque_tS1_"
fn copy_matmul(src: hipblasLtMatmulDesc_t, dst: hipblasLtMatmulDesc_t) -> Status {
    // Every attribute both libraries have (`convert::desc_attribute`) that this cuBLASLt reads back, as `src` holds
    // it (8 bytes at most, as every one is).
    for attr in (0..=HIPBLASLT_MATMUL_DESC_MAX).filter(|a| crate::convert::desc_attribute(*a).is_some()) {
        // cuBLASLt reads back an attribute into a buffer of exactly its size, which a query with none gives.
        let (mut buf, mut n) = ([0u8; 8], 0usize);
        if hipblasLtMatmulDescGetAttribute(src, attr, buf.as_mut_ptr().cast(), 0, &mut n) != HIPBLAS_STATUS_SUCCESS
            || n > 8
            || hipblasLtMatmulDescGetAttribute(src, attr, buf.as_mut_ptr().cast(), n, &mut n) != HIPBLAS_STATUS_SUCCESS
        {
            continue;
        }
        or_return!(ok(hipblasLtMatmulDescSetAttribute(dst, attr, buf.as_ptr().cast(), n)));
    }
    // And what is kept beside the descriptor (the `_EXT` attributes and epilogue, the alpha vector).
    let x = crate::own::ext(src);
    crate::own::update(dst, |d| *d = x);
    crate::real::desc_copied(src.cast(), dst.cast());
    HIPBLAS_STATUS_SUCCESS
}}
