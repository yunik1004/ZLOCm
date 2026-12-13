//! What AMD's hipSOLVER is built on: rocBLAS's handles and device memory protocol and rocSOLVER's routines, resolved
//! from the process (the library already loaded by its soname or the name torch's bundled copy has, else any
//! definition in the global scope, else the soname loaded), as AMD's libhipsolver links them. Only their public C
//! APIs are used, so AMD's libraries or zlocm's serve. Also the conversions of `hipsolver_conversions.cpp`, the
//! workspace helpers of hipSOLVER's `utility.hpp` and rocBLAS's `rocblas_device_malloc` class.
#![allow(non_upper_case_globals)]

use std::ffi::{c_int, c_void};
use std::sync::OnceLock;
use zlocm_rocsolver_sys::*;
use zlocm_solver_sys::hipsolverStatus_t::*;
use zlocm_solver_sys::{hipDoubleComplex, hipFloatComplex};

/// A rocBLAS handle.
pub type H = *mut c_void;

/// A `rocblas_status`.
pub type St = u32;

/// A `hipsolverStatus_t`.
pub type Hs = u32;

const RTLD_LAZY: c_int = 1;
const RTLD_NOLOAD: c_int = 4;
const RTLD_GLOBAL: c_int = 0x100;

/// A library of the process, found as the module comment says; `probe` is a function it defines.
fn load(sonames: &[&str], probe: &str) -> Result<libloading::os::unix::Library, String> {
    use libloading::os::unix::Library;
    let has = |lib: &Library| {
        // SAFETY: only the address is taken.
        unsafe { lib.get::<*const c_void>(probe.as_bytes()) }.is_ok()
    };
    for name in sonames {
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
    unsafe { Library::open(Some(sonames[0]), RTLD_LAZY | RTLD_GLOBAL) }.map_err(|e| format!("{}: {e}", sonames[0]))
}

/// Which library a symbol is resolved in.
#[derive(Clone, Copy)]
pub enum Lib {
    Rocblas,
    Rocsolver,
    Rocsparse,
}

fn library(which: Lib) -> Option<&'static libloading::os::unix::Library> {
    type Loaded = OnceLock<Result<libloading::os::unix::Library, String>>;
    static ROCBLAS: Loaded = OnceLock::new();
    static ROCSOLVER: Loaded = OnceLock::new();
    static ROCSPARSE: Loaded = OnceLock::new();
    let (cell, sonames, probe): (&Loaded, &[&str], &str) = match which {
        Lib::Rocblas => (&ROCBLAS, &["librocblas.so.5", "librocblas.so"], "rocblas_create_handle"),
        Lib::Rocsolver => (&ROCSOLVER, &["librocsolver.so.0", "librocsolver.so"], "rocsolver_create_rfinfo"),
        Lib::Rocsparse => (&ROCSPARSE, &["librocsparse.so.1", "librocsparse.so"], "rocsparse_create_handle"),
    };
    match cell.get_or_init(|| load(sonames, probe)) {
        Ok(lib) => Some(lib),
        Err(e) => {
            zlocm_entry::warn_once(&format!("hipSOLVER: {e}"));
            None
        }
    }
}

/// The address of `name` in `which`, 0 when it is missing.
pub fn resolve(which: Lib, name: &str) -> usize {
    let Some(lib) = library(which) else { return 0 };
    // SAFETY: only the address is taken.
    match unsafe { lib.get::<*const c_void>(name.as_bytes()) } {
        Ok(p) => *p as usize,
        Err(e) => {
            zlocm_entry::warn_once(&format!("hipSOLVER: {name}: {e}"));
            0
        }
    }
}

/// What a missing function answers: `rocblas_status_internal_error`, or false.
pub trait Missing {
    fn missing() -> Self;
}

impl Missing for u32 {
    fn missing() -> Self {
        rocblas_status_::rocblas_status_internal_error
    }
}

impl Missing for bool {
    fn missing() -> Self {
        false
    }
}

/// A precision of the typed functions: its rocSOLVER letter, index and real type.
pub trait Prec: Copy + 'static {
    const LETTER: char;
    const INDEX: usize;
    /// Whether the real type is `float` (hipSOLVER's `is_float` of the Jacobi parameters).
    const FLOAT: bool;
    type Real: Copy;
    /// `x` as the real type, as C converts a `double` argument.
    fn real(x: f64) -> Self::Real;
}

macro_rules! prec {
    ($($t:ty, $letter:literal, $index:literal, $real:ty, $float:literal;)*) => {$(
        impl Prec for $t {
            const LETTER: char = $letter;
            const INDEX: usize = $index;
            const FLOAT: bool = $float;
            type Real = $real;
            fn real(x: f64) -> $real {
                x as $real
            }
        }
    )*};
}

prec! {
    f32, 's', 0, f32, true;
    f64, 'd', 1, f64, false;
    hipFloatComplex, 'c', 2, f32, true;
    hipDoubleComplex, 'z', 3, f64, false;
}

/// The address of rocSOLVER's `rocsolver_<p><base>` for `T`, cached in `cell`: the complex names of `or*` and
/// `sy*` routines are `un*` and `he*` (but `sytrf`'s).
pub fn typed<T: Prec>(cell: &[OnceLock<usize>; 4], base: &str) -> usize {
    *cell[T::INDEX].get_or_init(|| {
        let complex = T::INDEX >= 2;
        let base = match base {
            _ if complex && base.starts_with("or") => format!("un{}", &base[2..]),
            _ if complex && base.starts_with("sy") && !base.starts_with("sytrf") => format!("he{}", &base[2..]),
            _ => base.to_string(),
        };
        resolve(Lib::Rocsolver, &format!("rocsolver_{}{base}", T::LETTER))
    })
}

/// Calls a rocBLAS, rocSOLVER or rocSPARSE function resolved once: `call!(Lib: "name"(args) as (types) -> ret)`,
/// or the typed rocSOLVER function of `T`, `call!(T: "getrf"(args) as (types))`. A missing function answers
/// `Missing::missing()`. The caller passes arguments of the declared types.
macro_rules! call {
    (Rocblas : $name:literal ($($a:expr),* $(,)?) as ($($ty:ty),* $(,)?) -> $ret:ty) => {{
        static F: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        let p = *F.get_or_init(|| $crate::roc::resolve($crate::roc::Lib::Rocblas, $name));
        if p == 0 {
            <$ret as $crate::roc::Missing>::missing()
        } else {
            // SAFETY: the function the library declares with these types (the caller's arguments, which may be
            // unsafe expressions themselves).
            #[allow(unused_unsafe)]
            let r = unsafe {
                let f: unsafe extern "C" fn($($ty),*) -> $ret = std::mem::transmute_copy(&p);
                f($($a),*)
            };
            r
        }
    }};
    (Rocblas : $name:literal ($($a:expr),* $(,)?) as ($($ty:ty),* $(,)?)) => {
        call!(Rocblas: $name($($a),*) as ($($ty),*) -> u32)
    };
    (Rocsolver : $name:literal ($($a:expr),* $(,)?) as ($($ty:ty),* $(,)?) -> $ret:ty) => {{
        static F: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        let p = *F.get_or_init(|| $crate::roc::resolve($crate::roc::Lib::Rocsolver, $name));
        if p == 0 {
            <$ret as $crate::roc::Missing>::missing()
        } else {
            // SAFETY: the function the library declares with these types (the caller's arguments, which may be
            // unsafe expressions themselves).
            #[allow(unused_unsafe)]
            let r = unsafe {
                let f: unsafe extern "C" fn($($ty),*) -> $ret = std::mem::transmute_copy(&p);
                f($($a),*)
            };
            r
        }
    }};
    (Rocsolver : $name:literal ($($a:expr),* $(,)?) as ($($ty:ty),* $(,)?)) => {
        call!(Rocsolver: $name($($a),*) as ($($ty),*) -> u32)
    };
    (Rocsparse : $name:literal ($($a:expr),* $(,)?) as ($($ty:ty),* $(,)?) -> $ret:ty) => {{
        static F: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        let p = *F.get_or_init(|| $crate::roc::resolve($crate::roc::Lib::Rocsparse, $name));
        if p == 0 {
            <$ret as $crate::roc::Missing>::missing()
        } else {
            // SAFETY: the function the library declares with these types (the caller's arguments, which may be
            // unsafe expressions themselves).
            #[allow(unused_unsafe)]
            let r = unsafe {
                let f: unsafe extern "C" fn($($ty),*) -> $ret = std::mem::transmute_copy(&p);
                f($($a),*)
            };
            r
        }
    }};
    (Rocsparse : $name:literal ($($a:expr),* $(,)?) as ($($ty:ty),* $(,)?)) => {
        call!(Rocsparse: $name($($a),*) as ($($ty),*) -> u32)
    };
    ($t:ty : $base:literal ($($a:expr),* $(,)?) as ($($ty:ty),* $(,)?)) => {{
        static F: [std::sync::OnceLock<usize>; 4] = [const { std::sync::OnceLock::new() }; 4];
        let p = $crate::roc::typed::<$t>(&F, $base);
        if p == 0 {
            <u32 as $crate::roc::Missing>::missing()
        } else {
            // SAFETY: the function rocSOLVER declares with these types (the caller's arguments, which may be
            // unsafe expressions themselves).
            #[allow(unused_unsafe)]
            let r = unsafe {
                let f: unsafe extern "C" fn($($ty),*) -> u32 = std::mem::transmute_copy(&p);
                f($($a),*)
            };
            r
        }
    }};
}
pub(crate) use call;

/// Returns the `hipsolverStatus_t` of `$e` from the enclosing function unless it is `HIPSOLVER_STATUS_SUCCESS`
/// (`CHECK_HIPSOLVER_ERROR`).
macro_rules! check {
    ($e:expr) => {{
        let s: u32 = $e;
        if s != zlocm_solver_sys::hipsolverStatus_t::HIPSOLVER_STATUS_SUCCESS {
            return s;
        }
    }};
}
pub(crate) use check;

/// Returns the `rocblas_status` `$e` converted from the enclosing function unless it is success
/// (`CHECK_ROCBLAS_ERROR`).
macro_rules! check_roc {
    ($e:expr) => {{
        let s: u32 = $e;
        if s != zlocm_rocsolver_sys::rocblas_status_::rocblas_status_success {
            return $crate::roc::status(s);
        }
    }};
}
pub(crate) use check_roc;

/// The `Ok` value of a conversion, or returns its status (hipSOLVER's conversions throw it).
macro_rules! cv {
    ($e:expr) => {
        match $e {
            Ok(v) => v,
            Err(s) => return s,
        }
    };
}
pub(crate) use cv;

/// `rocblas2hip_status`.
pub fn status(s: St) -> Hs {
    use rocblas_status_::*;
    match s {
        rocblas_status_size_unchanged | rocblas_status_size_increased | rocblas_status_success => {
            HIPSOLVER_STATUS_SUCCESS
        }
        rocblas_status_invalid_handle => HIPSOLVER_STATUS_NOT_INITIALIZED,
        rocblas_status_not_implemented => HIPSOLVER_STATUS_NOT_SUPPORTED,
        rocblas_status_invalid_pointer | rocblas_status_invalid_size | rocblas_status_invalid_value => {
            HIPSOLVER_STATUS_INVALID_VALUE
        }
        rocblas_status_memory_error => HIPSOLVER_STATUS_ALLOC_FAILED,
        rocblas_status_internal_error => HIPSOLVER_STATUS_INTERNAL_ERROR,
        _ => HIPSOLVER_STATUS_UNKNOWN,
    }
}

/// The conversions of `hipsolver_conversions.cpp`: rocBLAS's value, or the status hipSOLVER throws.
pub mod conv {
    use super::Hs;
    use zlocm_rocsolver_sys::*;
    use zlocm_solver_sys::hipsolverStatus_t::*;
    use zlocm_solver_sys::*;

    pub fn operation(op: u32) -> Result<u32, Hs> {
        use hipblasOperation_t::*;
        use rocblas_operation_::*;
        match op {
            HIPBLAS_OP_N => Ok(rocblas_operation_none),
            HIPBLAS_OP_T => Ok(rocblas_operation_transpose),
            HIPBLAS_OP_C => Ok(rocblas_operation_conjugate_transpose),
            _ => Err(HIPSOLVER_STATUS_INVALID_ENUM),
        }
    }

    pub fn fill(fill: u32) -> Result<u32, Hs> {
        use hipblasFillMode_t::*;
        use rocblas_fill_::*;
        match fill {
            HIPBLAS_FILL_MODE_UPPER => Ok(rocblas_fill_upper),
            HIPBLAS_FILL_MODE_LOWER => Ok(rocblas_fill_lower),
            _ => Err(HIPSOLVER_STATUS_INVALID_ENUM),
        }
    }

    pub fn side(side: u32) -> Result<u32, Hs> {
        use hipblasSideMode_t::*;
        use rocblas_side_::*;
        match side {
            HIPBLAS_SIDE_LEFT => Ok(rocblas_side_left),
            HIPBLAS_SIDE_RIGHT => Ok(rocblas_side_right),
            _ => Err(HIPSOLVER_STATUS_INVALID_ENUM),
        }
    }

    pub fn evect(eig: u32) -> Result<u32, Hs> {
        use hipsolverEigMode_t::*;
        use rocblas_evect_::*;
        match eig {
            HIPSOLVER_EIG_MODE_NOVECTOR => Ok(rocblas_evect_none),
            HIPSOLVER_EIG_MODE_VECTOR => Ok(rocblas_evect_original),
            _ => Err(HIPSOLVER_STATUS_INVALID_ENUM),
        }
    }

    pub fn eform(eig: u32) -> Result<u32, Hs> {
        use hipsolverEigType_t::*;
        use rocblas_eform_::*;
        match eig {
            HIPSOLVER_EIG_TYPE_1 => Ok(rocblas_eform_ax),
            HIPSOLVER_EIG_TYPE_2 => Ok(rocblas_eform_abx),
            HIPSOLVER_EIG_TYPE_3 => Ok(rocblas_eform_bax),
            _ => Err(HIPSOLVER_STATUS_INVALID_ENUM),
        }
    }

    pub fn erange(range: u32) -> Result<u32, Hs> {
        use hipsolverEigRange_t::*;
        use rocblas_erange_::*;
        match range {
            HIPSOLVER_EIG_RANGE_ALL => Ok(rocblas_erange_all),
            HIPSOLVER_EIG_RANGE_V => Ok(rocblas_erange_value),
            HIPSOLVER_EIG_RANGE_I => Ok(rocblas_erange_index),
            _ => Err(HIPSOLVER_STATUS_INVALID_ENUM),
        }
    }

    pub fn side2storev(side: u32) -> Result<u32, Hs> {
        use hipblasSideMode_t::*;
        use rocblas_storev_::*;
        match side {
            HIPBLAS_SIDE_LEFT => Ok(rocblas_column_wise),
            HIPBLAS_SIDE_RIGHT => Ok(rocblas_row_wise),
            _ => Err(HIPSOLVER_STATUS_INVALID_ENUM),
        }
    }

    pub fn evect2svect(eig: u32, econ: i32) -> Result<u32, Hs> {
        use hipsolverEigMode_t::*;
        use rocblas_svect_::*;
        match eig {
            HIPSOLVER_EIG_MODE_NOVECTOR => Ok(rocblas_svect_none),
            HIPSOLVER_EIG_MODE_VECTOR if econ != 0 => Ok(rocblas_svect_singular),
            HIPSOLVER_EIG_MODE_VECTOR => Ok(rocblas_svect_all),
            _ => Err(HIPSOLVER_STATUS_INVALID_ENUM),
        }
    }

    pub fn deterministic(mode: u32) -> Result<u32, Hs> {
        use hipsolverDeterministicMode_t::*;
        use rocblas_atomics_mode_::*;
        match mode {
            HIPSOLVER_DETERMINISTIC_RESULTS => Ok(rocblas_atomics_not_allowed),
            HIPSOLVER_ALLOW_NON_DETERMINISTIC_RESULTS => Ok(rocblas_atomics_allowed),
            _ => Err(HIPSOLVER_STATUS_INVALID_ENUM),
        }
    }

    pub fn deterministic_back(mode: u32) -> Result<u32, Hs> {
        use hipsolverDeterministicMode_t::*;
        use rocblas_atomics_mode_::*;
        match mode {
            rocblas_atomics_not_allowed => Ok(HIPSOLVER_DETERMINISTIC_RESULTS),
            rocblas_atomics_allowed => Ok(HIPSOLVER_ALLOW_NON_DETERMINISTIC_RESULTS),
            _ => Err(HIPSOLVER_STATUS_INVALID_ENUM),
        }
    }

    /// `char2rocblas_svect`: upper-case letters only.
    pub fn svect(c: i8) -> Result<u32, Hs> {
        use rocblas_svect_::*;
        match c as u8 {
            b'N' => Ok(rocblas_svect_none),
            b'A' => Ok(rocblas_svect_all),
            b'S' => Ok(rocblas_svect_singular),
            b'O' => Ok(rocblas_svect_overwrite),
            _ => Err(HIPSOLVER_STATUS_INVALID_VALUE),
        }
    }
}

/// `std::getenv("HIPSOLVER_BUFFERSIZE_RETURN_BYTES") != nullptr`, read at each call as hipSOLVER reads it.
pub fn bytes_env() -> bool {
    std::env::var_os("HIPSOLVER_BUFFERSIZE_RETURN_BYTES").is_some()
}

/// The bytes of a workspace of `lwork` (an `int`) elements of `T`, or `lwork` bytes with
/// `HIPSOLVER_BUFFERSIZE_RETURN_BYTES` (C's conversion of `int` to `size_t`).
pub fn ws_bytes<T>(lwork: i32) -> usize {
    if bytes_env() { lwork as usize } else { size_of::<T>().wrapping_mul(lwork as usize) }
}

pub fn start_query(h: H) -> St {
    call!(Rocblas: "rocblas_start_device_memory_size_query"(h) as (H))
}

pub fn stop_query(h: H, size: &mut usize) -> St {
    call!(Rocblas: "rocblas_stop_device_memory_size_query"(h, size as *mut usize) as (H, *mut usize))
}

/// A rocBLAS device memory size query on a handle, ended on every return path: by [`Query::stop`], which gives the
/// size, or when dropped (a refused argument returns out of the query).
pub struct Query(H);

impl Query {
    pub fn start(h: H) -> Self {
        start_query(h);
        Self(h)
    }

    /// Ends the query: the size it asked for.
    pub fn stop(self) -> usize {
        let mut sz = 0;
        stop_query(self.0, &mut sz);
        std::mem::forget(self);
        sz
    }
}

impl Drop for Query {
    fn drop(&mut self) {
        stop_query(self.0, &mut 0);
    }
}

pub fn set_workspace(h: H, p: *mut c_void, size: usize) -> St {
    call!(Rocblas: "rocblas_set_workspace"(h, p, size) as (H, *mut c_void, usize))
}

pub fn is_managing(h: H) -> bool {
    call!(Rocblas: "rocblas_is_managing_device_memory"(h) as (H) -> bool)
}

pub fn get_stream(h: H, stream: &mut zlocm_cuda::CUstream) -> St {
    call!(Rocblas: "rocblas_get_stream"(h, stream as *mut _) as (H, *mut zlocm_cuda::CUstream))
}

/// `rocblas_set_optimal_device_memory_size(handle, sizes...)`.
pub fn set_optimal(h: H, sizes: &[usize]) -> St {
    static F: OnceLock<usize> = OnceLock::new();
    let p = *F.get_or_init(|| resolve(Lib::Rocblas, "rocblas_set_optimal_device_memory_size_impl"));
    if p == 0 {
        return u32::missing();
    }
    // SAFETY: rocBLAS's variadic `(handle, count, sizes...)`.
    unsafe {
        let f: unsafe extern "C" fn(H, usize, ...) -> St = std::mem::transmute_copy(&p);
        match *sizes {
            [a] => f(h, 1, a),
            [a, b] => f(h, 2, a, b),
            [a, b, c] => f(h, 3, a, b, c),
            _ => unreachable!("hipSOLVER sets one to three sizes"),
        }
    }
}

/// `hipsolverManageWorkspace`: a workspace of rocBLAS's own unless rocBLAS manages the handle's memory already.
pub fn manage_workspace(h: H, _size: usize) -> St {
    if !is_managing(h) {
        return set_workspace(h, std::ptr::null_mut(), 0);
    }
    rocblas_status_::rocblas_status_success
}

/// `hipsolverZeroInfo`: `count` infos zeroed on the handle's stream.
pub fn zero_info(h: H, info: *mut c_int, count: c_int) -> St {
    use rocblas_status_::*;
    if h.is_null() {
        return rocblas_status_invalid_handle;
    }
    if info.is_null() {
        return rocblas_status_invalid_pointer;
    }
    let mut stream = std::ptr::null_mut();
    get_stream(h, &mut stream);
    let bytes = size_of::<c_int>().wrapping_mul(count as usize);
    let Ok(d) = zlocm_cuda::driver() else { return rocblas_status_internal_error };
    // SAFETY: the caller's device pointer, on the handle's stream (hipMemsetAsync).
    if unsafe { (d.cuMemsetD8Async)(info as u64, 0, bytes, stream) } == zlocm_cuda::CUDA_SUCCESS {
        rocblas_status_success
    } else {
        rocblas_status_internal_error
    }
}

/// Whether rocSOLVER's logging is asked for (`ROCSOLVER_LAYER` or `ROCSOLVER_LEVELS` set to a valid value), as
/// hipSOLVER checks before `rocsolver_log_begin` and `rocsolver_log_end`.
pub fn logging() -> bool {
    // strtol(s, 0, 0) with errno unset: the leading number in C's syntax (decimal, 0x hex, 0 octal).
    fn strtol(s: &str) -> Option<i64> {
        let t = s.trim_start();
        let (neg, t) = match t.as_bytes().first() {
            Some(b'-') => (true, &t[1..]),
            Some(b'+') => (false, &t[1..]),
            _ => (false, t),
        };
        let (radix, digits) = if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
            (16, h)
        } else if t.starts_with('0') {
            (8, t)
        } else {
            (10, t)
        };
        let end = digits.find(|c: char| !c.is_digit(radix)).unwrap_or(digits.len());
        let v = if end == 0 { 0 } else { i64::from_str_radix(&digits[..end], radix).ok()? };
        Some(if neg { -v } else { v })
    }
    let layer = std::env::var("ROCSOLVER_LAYER")
        .ok()
        .and_then(|s| strtol(&s))
        .is_some_and(|v| (0..=u32::MAX as i64).contains(&v));
    let levels = std::env::var("ROCSOLVER_LEVELS")
        .ok()
        .and_then(|s| strtol(&s))
        .is_some_and(|v| (1..=i32::MAX as i64).contains(&v));
    layer || levels
}

pub fn log_begin() {
    if logging() {
        call!(Rocsolver: "rocsolver_log_begin"() as ());
    }
}

pub fn log_end() {
    if logging() {
        call!(Rocsolver: "rocsolver_log_end"() as ());
    }
}

/// rocBLAS's `rocblas_device_malloc`: device memory borrowed from a handle until dropped.
pub struct DeviceMalloc(*mut c_void);

impl DeviceMalloc {
    /// Nothing borrowed (`rocblas_device_malloc mem(handle)`).
    pub fn none() -> Self {
        Self(std::ptr::null_mut())
    }

    /// `sizes` borrowed from `h`: `Err` where rocBLAS's constructor throws `std::bad_alloc` (any failure but
    /// `rocblas_status_memory_error`, which [`DeviceMalloc::ok`] reports).
    pub fn new(h: H, sizes: &[usize]) -> Result<Self, ()> {
        use rocblas_status_::*;
        static F: OnceLock<usize> = OnceLock::new();
        let p = *F.get_or_init(|| resolve(Lib::Rocblas, "rocblas_device_malloc_alloc"));
        if p == 0 {
            return Err(());
        }
        let mut dm = std::ptr::null_mut();
        // SAFETY: rocBLAS's variadic `(handle, &dm, count, sizes...)`.
        let s = unsafe {
            let f: unsafe extern "C" fn(H, *mut *mut c_void, usize, ...) -> St = std::mem::transmute_copy(&p);
            match *sizes {
                [a] => f(h, &mut dm, 1, a),
                [a, b] => f(h, &mut dm, 2, a, b),
                _ => unreachable!("hipSOLVER borrows one or two pieces"),
            }
        };
        if s != rocblas_status_success && s != rocblas_status_memory_error {
            return Err(());
        }
        Ok(Self(dm))
    }

    /// Whether the memory was borrowed (`operator bool`).
    pub fn ok(&self) -> bool {
        call!(Rocblas: "rocblas_device_malloc_success"(self.0) as (*mut c_void) -> bool)
    }

    /// The `i`th piece (`operator[]`), null if there is none.
    pub fn get(&self, i: usize) -> *mut c_void {
        let mut res = std::ptr::null_mut();
        if self.0.is_null()
            || call!(Rocblas: "rocblas_device_malloc_get"(self.0, i, &mut res as *mut *mut c_void)
                as (*mut c_void, usize, *mut *mut c_void))
                != rocblas_status_::rocblas_status_success
        {
            res = std::ptr::null_mut();
        }
        res
    }
}

impl Drop for DeviceMalloc {
    fn drop(&mut self) {
        if !self.0.is_null() {
            call!(Rocblas: "rocblas_device_malloc_free"(self.0) as (*mut c_void));
        }
    }
}

/// A synchronous copy of `bytes` bytes between any two addresses (`hipMemcpy`): whether it succeeded.
pub fn memcpy(dst: *mut c_void, src: *const c_void, bytes: usize) -> bool {
    let Ok(d) = zlocm_cuda::driver() else { return false };
    // SAFETY: the caller's addresses; CUDA's unified addressing tells host from device.
    unsafe { (d.cuMemcpy)(dst as u64, src as u64, bytes) == zlocm_cuda::CUDA_SUCCESS }
}

/// Device memory of `bytes` bytes (`hipMalloc`: null for none), `None` when it cannot be had.
pub fn malloc(bytes: usize) -> Option<*mut c_void> {
    if bytes == 0 {
        return Some(std::ptr::null_mut());
    }
    let d = zlocm_cuda::driver().ok()?;
    let mut p = 0;
    // SAFETY: the driver writes the allocation.
    (unsafe { (d.cuMemAlloc_v2)(&mut p, bytes) } == zlocm_cuda::CUDA_SUCCESS).then_some(p as *mut c_void)
}

/// Frees what [`malloc`] gave (`hipFree`): whether it succeeded.
pub fn free(p: *mut c_void) -> bool {
    if p.is_null() {
        return true;
    }
    let Ok(d) = zlocm_cuda::driver() else { return false };
    // SAFETY: an allocation of `malloc`.
    unsafe { (d.cuMemFree_v2)(p as u64) == zlocm_cuda::CUDA_SUCCESS }
}
