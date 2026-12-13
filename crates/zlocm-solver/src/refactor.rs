//! hipsolverRf as AMD's `hipsolver_refactor.cpp` has it, on rocSOLVER's `csrrf` routines: the handle holds its own
//! rocBLAS handle (on the null stream) and `rocsolver_rfinfo`, one device buffer for A, L, U, the bundled factors and
//! the permutations (made again whenever the sizes change) and a host buffer for the extracted factors. The setters
//! and the batched functions are `HIPSOLVER_STATUS_NOT_SUPPORTED` and the getters give the defaults, as AMD's are
//! and do; copies are synchronous (`hipMemcpy`).
#![allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]

use crate::roc::{H, Hs, call, check, check_roc, log_begin, log_end, status};
use std::ffi::{c_int, c_void};
use std::ptr::null_mut;
use zlocm_rocsolver_sys::rocblas_status_::rocblas_status_success;
use zlocm_solver_sys::hipsolverStatus_t::*;
use zlocm_solver_sys::*;

type I = c_int;
const SI: usize = size_of::<I>();
const SD: usize = size_of::<f64>();

/// `((size - 1) / 128 + 1) * 128` in `size_t`, as AMD's computes it (0 stays 0 through the wrap).
fn align(size: usize) -> usize {
    (size.wrapping_sub(1) / 128).wrapping_add(1).wrapping_mul(128)
}

/// `hipsolverRfHandle`.
struct Rf {
    fast_mode: u32,
    matrix_format: u32,
    diag_format: u32,
    numeric_boost: u32,
    fact_alg: u32,
    solve_alg: u32,
    handle: H,
    rfinfo: *mut c_void,
    n: I,
    nnz_a: I,
    nnz_l: I,
    nnz_u: I,
    nnz_lu: I,
    effective_zero: f64,
    boost_val: f64,
    d_ptr_a: *mut I,
    d_ind_a: *mut I,
    d_val_a: *mut f64,
    d_ptr_l: *mut I,
    d_ind_l: *mut I,
    d_val_l: *mut f64,
    d_ptr_u: *mut I,
    d_ind_u: *mut I,
    d_val_u: *mut f64,
    d_ptr_lu: *mut I,
    d_ind_lu: *mut I,
    d_val_lu: *mut f64,
    h_ptr_l: *mut I,
    h_ind_l: *mut I,
    h_val_l: *mut f64,
    h_ptr_u: *mut I,
    h_ind_u: *mut I,
    h_val_u: *mut f64,
    h_ptr_lu: *mut I,
    h_ind_lu: *mut I,
    h_val_lu: *mut f64,
    d_p: *mut I,
    d_q: *mut I,
    d_buffer: *mut u8,
    h_buffer: *mut u8,
}

impl Rf {
    fn new() -> Self {
        Self {
            fast_mode: hipsolverRfResetValuesFastMode_t::HIPSOLVERRF_RESET_VALUES_FAST_MODE_OFF,
            matrix_format: hipsolverRfMatrixFormat_t::HIPSOLVERRF_MATRIX_FORMAT_CSR,
            diag_format: hipsolverRfUnitDiagonal_t::HIPSOLVERRF_UNIT_DIAGONAL_STORED_L,
            numeric_boost: hipsolverRfNumericBoostReport_t::HIPSOLVERRF_NUMERIC_BOOST_NOT_USED,
            fact_alg: hipsolverRfFactorization_t::HIPSOLVERRF_FACTORIZATION_ALG0,
            solve_alg: hipsolverRfTriangularSolve_t::HIPSOLVERRF_TRIANGULAR_SOLVE_ALG1,
            handle: null_mut(),
            rfinfo: null_mut(),
            n: 0,
            nnz_a: 0,
            nnz_l: 0,
            nnz_u: 0,
            nnz_lu: 0,
            effective_zero: 0.0,
            boost_val: 0.0,
            d_ptr_a: null_mut(),
            d_ind_a: null_mut(),
            d_val_a: null_mut(),
            d_ptr_l: null_mut(),
            d_ind_l: null_mut(),
            d_val_l: null_mut(),
            d_ptr_u: null_mut(),
            d_ind_u: null_mut(),
            d_val_u: null_mut(),
            d_ptr_lu: null_mut(),
            d_ind_lu: null_mut(),
            d_val_lu: null_mut(),
            h_ptr_l: null_mut(),
            h_ind_l: null_mut(),
            h_val_l: null_mut(),
            h_ptr_u: null_mut(),
            h_ind_u: null_mut(),
            h_val_u: null_mut(),
            h_ptr_lu: null_mut(),
            h_ind_lu: null_mut(),
            h_val_lu: null_mut(),
            d_p: null_mut(),
            d_q: null_mut(),
            d_buffer: null_mut(),
            h_buffer: null_mut(),
        }
    }

    /// `malloc_device`: the device buffer for these sizes, made again only when they change.
    fn malloc_device(&mut self, n: I, nnz_a: I, nnz_l: I, nnz_u: I) -> Hs {
        if n < 0 || nnz_a < 0 || nnz_l < 0 || nnz_u < 0 {
            return HIPSOLVER_STATUS_INVALID_VALUE;
        }
        if (self.n, self.nnz_a, self.nnz_l, self.nnz_u) != (n, nnz_a, nnz_l, nnz_u) {
            let nnz_lu = nnz_l.wrapping_sub(n).wrapping_add(nnz_u);
            self.free_host();
            if !self.d_buffer.is_null() {
                if !crate::roc::free(self.d_buffer.cast()) {
                    return HIPSOLVER_STATUS_INTERNAL_ERROR;
                }
                self.d_buffer = null_mut();
            }
            let count = |k: I| k as isize as usize;
            let ptr = SI.wrapping_mul(count(n.wrapping_add(1)));
            // AMD's leaves A's three pieces unaligned, so that the doubles after them sit at any multiple of 4, which
            // AMD's GPUs access and NVIDIA's fault on; they are aligned as the others.
            let size_ptr_a = align(ptr);
            let size_ind_a = align(SI.wrapping_mul(count(nnz_a)));
            let size_val_a = align(SD.wrapping_mul(count(nnz_a)));
            let size_ptr_l = align(ptr);
            let size_ind_l = align(SI.wrapping_mul(count(nnz_l)));
            let size_val_l = align(SD.wrapping_mul(count(nnz_l)));
            let size_ptr_u = align(ptr);
            let size_ind_u = align(SI.wrapping_mul(count(nnz_u)));
            let size_val_u = align(SD.wrapping_mul(count(nnz_u)));
            let size_ptr_lu = align(ptr);
            let size_ind_lu = align(SI.wrapping_mul(count(nnz_lu)));
            let size_val_lu = align(SD.wrapping_mul(count(nnz_lu)));
            let size_p = align(SI.wrapping_mul(count(n)));
            let size_q = size_p;
            let sizes = [
                size_ptr_a,
                size_ind_a,
                size_val_a,
                size_ptr_l,
                size_ind_l,
                size_val_l,
                size_ptr_u,
                size_ind_u,
                size_val_u,
                size_ptr_lu,
                size_ind_lu,
                size_val_lu,
                size_p,
                size_q,
            ];
            let total = sizes.iter().fold(0usize, |a, &b| a.wrapping_add(b));
            let Some(buf) = crate::roc::malloc(total) else { return HIPSOLVER_STATUS_ALLOC_FAILED };
            self.d_buffer = buf.cast();
            let mut at = self.d_buffer;
            let mut next = |size: usize| {
                let p = at;
                at = at.wrapping_add(size);
                p
            };
            self.d_ptr_a = next(size_ptr_a).cast();
            self.d_ptr_l = next(size_ptr_l).cast();
            self.d_ptr_u = next(size_ptr_u).cast();
            self.d_ptr_lu = next(size_ptr_lu).cast();
            self.d_ind_a = next(size_ind_a).cast();
            self.d_ind_l = next(size_ind_l).cast();
            self.d_ind_u = next(size_ind_u).cast();
            self.d_ind_lu = next(size_ind_lu).cast();
            self.d_p = next(size_p).cast();
            self.d_q = next(size_q).cast();
            self.d_val_a = next(size_val_a).cast();
            self.d_val_l = next(size_val_l).cast();
            self.d_val_u = next(size_val_u).cast();
            self.d_val_lu = next(size_val_lu).cast();
            self.n = n;
            self.nnz_a = nnz_a;
            self.nnz_l = nnz_l;
            self.nnz_u = nnz_u;
            self.nnz_lu = nnz_lu;
        }
        HIPSOLVER_STATUS_SUCCESS
    }

    /// `malloc_host`: the host buffer for the extracted factors, made once per device buffer.
    fn malloc_host(&mut self) -> Hs {
        if self.h_buffer.is_null() {
            let count = |k: I| k as isize as usize;
            let ptr = align(SI.wrapping_mul(count(self.n.wrapping_add(1))));
            let size_ind_l = align(SI.wrapping_mul(count(self.nnz_l)));
            let size_val_l = align(SD.wrapping_mul(count(self.nnz_l)));
            let size_ind_u = align(SI.wrapping_mul(count(self.nnz_u)));
            let size_val_u = align(SD.wrapping_mul(count(self.nnz_u)));
            let size_ind_lu = align(SI.wrapping_mul(count(self.nnz_lu)));
            let size_val_lu = align(SD.wrapping_mul(count(self.nnz_lu)));
            let total = [ptr, size_ind_l, size_val_l, ptr, size_ind_u, size_val_u, ptr, size_ind_lu, size_val_lu]
                .iter()
                .fold(0usize, |a, &b| a.wrapping_add(b));
            // SAFETY: C's malloc, freed with C's free.
            self.h_buffer = unsafe { libc_malloc(total) }.cast();
            if self.h_buffer.is_null() {
                return HIPSOLVER_STATUS_ALLOC_FAILED;
            }
            let mut at = self.h_buffer;
            let mut next = |size: usize| {
                let p = at;
                at = at.wrapping_add(size);
                p
            };
            self.h_ptr_l = next(ptr).cast();
            self.h_ptr_u = next(ptr).cast();
            self.h_ptr_lu = next(ptr).cast();
            self.h_ind_l = next(size_ind_l).cast();
            self.h_ind_u = next(size_ind_u).cast();
            self.h_ind_lu = next(size_ind_lu).cast();
            self.h_val_l = next(size_val_l).cast();
            self.h_val_u = next(size_val_u).cast();
            self.h_val_lu = next(size_val_lu).cast();
        }
        HIPSOLVER_STATUS_SUCCESS
    }

    fn free_host(&mut self) {
        if !self.h_buffer.is_null() {
            // SAFETY: from `libc_malloc`.
            unsafe { libc_free(self.h_buffer.cast()) };
            self.h_buffer = null_mut();
        }
    }

    /// `free_all`.
    fn free_all(&mut self) {
        self.free_host();
        if !self.d_buffer.is_null() {
            crate::roc::free(self.d_buffer.cast());
            self.d_buffer = null_mut();
        }
    }

    /// The handle behind an `hipsolverRfHandle_t`.
    ///
    /// # Safety
    /// `handle` is null or one `hipsolverRfCreate` made and not destroyed.
    unsafe fn get<'a>(handle: hipsolverRfHandle_t) -> Option<&'a mut Rf> {
        // SAFETY: the caller's.
        unsafe { handle.cast::<Rf>().as_mut() }
    }
}

unsafe extern "C" {
    #[link_name = "malloc"]
    fn libc_malloc(size: usize) -> *mut c_void;
    #[link_name = "free"]
    fn libc_free(p: *mut c_void);
}

/// `CHECK_HIP_ERROR(hipMemcpy(...))`: `HIPSOLVER_STATUS_INTERNAL_ERROR` from the enclosing function when the copy of
/// `count` elements of `$t` fails.
macro_rules! copy {
    ($dst:expr, $src:expr, $count:expr, $t:ty) => {
        if !crate::roc::memcpy(
            $dst.cast(),
            $src.cast_const().cast(),
            size_of::<$t>().wrapping_mul(($count) as isize as usize),
        ) {
            return HIPSOLVER_STATUS_INTERNAL_ERROR;
        }
    };
}

pub unsafe fn hipsolverRfCreate(handle: *mut hipsolverRfHandle_t) -> Hs {
    if handle.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    let mut rf = Box::new(Rf::new());
    let s = call!(Rocblas: "rocblas_create_handle"(&mut rf.handle as *mut H) as (*mut H));
    if s != rocblas_status_success {
        return status(s);
    }
    let s = call!(Rocsolver: "rocsolver_create_rfinfo"(&mut rf.rfinfo as *mut *mut c_void, rf.handle)
        as (*mut *mut c_void, H));
    if s != rocblas_status_success {
        call!(Rocblas: "rocblas_destroy_handle"(rf.handle) as (H));
        return status(s);
    }
    // SAFETY: the caller's pointer.
    unsafe { *handle = Box::into_raw(rf).cast() };
    log_begin();
    HIPSOLVER_STATUS_SUCCESS
}

pub unsafe fn hipsolverRfDestroy(handle: hipsolverRfHandle_t) -> Hs {
    if handle.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    // SAFETY: made by hipsolverRfCreate, the API's contract.
    let mut rf = unsafe { Box::from_raw(handle.cast::<Rf>()) };
    rf.free_all();
    call!(Rocsolver: "rocsolver_destroy_rfinfo"(rf.rfinfo) as (*mut c_void));
    call!(Rocblas: "rocblas_destroy_handle"(rf.handle) as (H));
    drop(rf);
    log_end();
    HIPSOLVER_STATUS_SUCCESS
}

/// `rocsolver_dcsrrf_sumlu` of L and U into the bundled factors.
fn sumlu(
    rf: &Rf,
    nnz_l: I,
    ptr_l: *mut I,
    ind_l: *mut I,
    val_l: *mut f64,
    nnz_u: I,
    ptr_u: *mut I,
    ind_u: *mut I,
    val_u: *mut f64,
) -> u32 {
    call!(Rocsolver: "rocsolver_dcsrrf_sumlu"(
        rf.handle, rf.n, nnz_l, ptr_l, ind_l, val_l, nnz_u, ptr_u, ind_u, val_u, rf.d_ptr_lu, rf.d_ind_lu, rf.d_val_lu,
    )
        as (H, I, I, *mut I, *mut I, *mut f64, I, *mut I, *mut I, *mut f64, *mut I, *mut I, *mut f64))
}

/// The argument checks of the setups.
fn setup_checks(ptrs: [*mut c_void; 11]) -> Hs {
    if ptrs.iter().any(|p| p.is_null()) { HIPSOLVER_STATUS_INVALID_VALUE } else { HIPSOLVER_STATUS_SUCCESS }
}

pub unsafe fn hipsolverRfSetupDevice(
    n: I,
    nnzA: I,
    csrRowPtrA: *mut I,
    csrColIndA: *mut I,
    csrValA: *mut f64,
    nnzL: I,
    csrRowPtrL: *mut I,
    csrColIndL: *mut I,
    csrValL: *mut f64,
    nnzU: I,
    csrRowPtrU: *mut I,
    csrColIndU: *mut I,
    csrValU: *mut f64,
    P: *mut I,
    Q: *mut I,
    handle: hipsolverRfHandle_t,
) -> Hs {
    // SAFETY: the API's contract.
    let Some(rf) = (unsafe { Rf::get(handle) }) else { return HIPSOLVER_STATUS_NOT_INITIALIZED };
    check!(setup_checks([
        csrRowPtrA.cast(),
        csrColIndA.cast(),
        csrValA.cast(),
        csrRowPtrL.cast(),
        csrColIndL.cast(),
        csrValL.cast(),
        csrRowPtrU.cast(),
        csrColIndU.cast(),
        csrValU.cast(),
        P.cast(),
        Q.cast(),
    ]));
    check!(rf.malloc_device(n, nnzA, nnzL, nnzU));
    copy!(rf.d_ptr_a, csrRowPtrA, n.wrapping_add(1), I);
    copy!(rf.d_ind_a, csrColIndA, nnzA, I);
    copy!(rf.d_val_a, csrValA, nnzA, f64);
    check_roc!(sumlu(rf, nnzL, csrRowPtrL, csrColIndL, csrValL, nnzU, csrRowPtrU, csrColIndU, csrValU));
    copy!(rf.d_p, P, n, I);
    copy!(rf.d_q, Q, n, I);
    HIPSOLVER_STATUS_SUCCESS
}

pub unsafe fn hipsolverRfSetupHost(
    n: I,
    nnzA: I,
    csrRowPtrA: *mut I,
    csrColIndA: *mut I,
    csrValA: *mut f64,
    nnzL: I,
    csrRowPtrL: *mut I,
    csrColIndL: *mut I,
    csrValL: *mut f64,
    nnzU: I,
    csrRowPtrU: *mut I,
    csrColIndU: *mut I,
    csrValU: *mut f64,
    P: *mut I,
    Q: *mut I,
    handle: hipsolverRfHandle_t,
) -> Hs {
    // SAFETY: the API's contract.
    let Some(rf) = (unsafe { Rf::get(handle) }) else { return HIPSOLVER_STATUS_NOT_INITIALIZED };
    check!(setup_checks([
        csrRowPtrA.cast(),
        csrColIndA.cast(),
        csrValA.cast(),
        csrRowPtrL.cast(),
        csrColIndL.cast(),
        csrValL.cast(),
        csrRowPtrU.cast(),
        csrColIndU.cast(),
        csrValU.cast(),
        P.cast(),
        Q.cast(),
    ]));
    check!(rf.malloc_device(n, nnzA, nnzL, nnzU));
    copy!(rf.d_ptr_a, csrRowPtrA, n.wrapping_add(1), I);
    copy!(rf.d_ind_a, csrColIndA, nnzA, I);
    copy!(rf.d_val_a, csrValA, nnzA, f64);
    copy!(rf.d_ptr_l, csrRowPtrL, n.wrapping_add(1), I);
    copy!(rf.d_ind_l, csrColIndL, nnzL, I);
    copy!(rf.d_val_l, csrValL, nnzL, f64);
    copy!(rf.d_ptr_u, csrRowPtrU, n.wrapping_add(1), I);
    copy!(rf.d_ind_u, csrColIndU, nnzU, I);
    copy!(rf.d_val_u, csrValU, nnzU, f64);
    check_roc!(sumlu(rf, nnzL, rf.d_ptr_l, rf.d_ind_l, rf.d_val_l, nnzU, rf.d_ptr_u, rf.d_ind_u, rf.d_val_u));
    copy!(rf.d_p, P, n, I);
    copy!(rf.d_q, Q, n, I);
    HIPSOLVER_STATUS_SUCCESS
}

pub unsafe fn hipsolverRfAccessBundledFactorsDevice(
    handle: hipsolverRfHandle_t,
    nnzM: *mut I,
    Mp: *mut *mut I,
    Mi: *mut *mut I,
    Mx: *mut *mut f64,
) -> Hs {
    // SAFETY: the API's contract.
    let Some(rf) = (unsafe { Rf::get(handle) }) else { return HIPSOLVER_STATUS_NOT_INITIALIZED };
    if nnzM.is_null() || Mp.is_null() || Mi.is_null() || Mx.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    if rf.d_buffer.is_null() {
        return HIPSOLVER_STATUS_INTERNAL_ERROR;
    }
    // SAFETY: the caller's pointers.
    unsafe {
        *nnzM = rf.nnz_lu;
        *Mp = rf.d_ptr_lu;
        *Mi = rf.d_ind_lu;
        *Mx = rf.d_val_lu;
    }
    HIPSOLVER_STATUS_SUCCESS
}

pub unsafe fn hipsolverRfAnalyze(handle: hipsolverRfHandle_t) -> Hs {
    // SAFETY: the API's contract.
    let Some(rf) = (unsafe { Rf::get(handle) }) else { return HIPSOLVER_STATUS_NOT_INITIALIZED };
    if rf.d_buffer.is_null() {
        return HIPSOLVER_STATUS_INTERNAL_ERROR;
    }
    // A's values stand in for B, with ldb n, as AMD's pass them.
    status(call!(Rocsolver: "rocsolver_dcsrrf_analysis"(
        rf.handle, rf.n, 1, rf.nnz_a, rf.d_ptr_a, rf.d_ind_a, rf.d_val_a, rf.nnz_lu, rf.d_ptr_lu, rf.d_ind_lu,
        rf.d_val_lu, rf.d_p, rf.d_q, rf.d_val_a, rf.n, rf.rfinfo,
    )
    as (
        H, I, I, I, *mut I, *mut I, *mut f64, I, *mut I, *mut I, *mut f64, *mut I, *mut I, *mut f64, I, *mut c_void,
    )))
}

pub unsafe fn hipsolverRfExtractBundledFactorsHost(
    handle: hipsolverRfHandle_t,
    h_nnzM: *mut I,
    h_Mp: *mut *mut I,
    h_Mi: *mut *mut I,
    h_Mx: *mut *mut f64,
) -> Hs {
    // SAFETY: the API's contract.
    let Some(rf) = (unsafe { Rf::get(handle) }) else { return HIPSOLVER_STATUS_NOT_INITIALIZED };
    if h_nnzM.is_null() || h_Mp.is_null() || h_Mi.is_null() || h_Mx.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    if rf.d_buffer.is_null() {
        return HIPSOLVER_STATUS_INTERNAL_ERROR;
    }
    check!(rf.malloc_host());
    copy!(rf.h_ptr_lu, rf.d_ptr_lu, rf.n.wrapping_add(1), I);
    copy!(rf.h_ind_lu, rf.d_ind_lu, rf.nnz_lu, I);
    copy!(rf.h_val_lu, rf.d_val_lu, rf.nnz_lu, f64);
    // SAFETY: the caller's pointers.
    unsafe {
        *h_nnzM = rf.nnz_lu;
        *h_Mp = rf.h_ptr_lu;
        *h_Mi = rf.h_ind_lu;
        *h_Mx = rf.h_val_lu;
    }
    HIPSOLVER_STATUS_SUCCESS
}

pub unsafe fn hipsolverRfExtractSplitFactorsHost(
    handle: hipsolverRfHandle_t,
    h_nnzL: *mut I,
    h_Lp: *mut *mut I,
    h_Li: *mut *mut I,
    h_Lx: *mut *mut f64,
    h_nnzU: *mut I,
    h_Up: *mut *mut I,
    h_Ui: *mut *mut I,
    h_Ux: *mut *mut f64,
) -> Hs {
    // SAFETY: the API's contract.
    let Some(rf) = (unsafe { Rf::get(handle) }) else { return HIPSOLVER_STATUS_NOT_INITIALIZED };
    if h_nnzL.is_null() || h_Lp.is_null() || h_Li.is_null() || h_Lx.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    if h_nnzU.is_null() || h_Up.is_null() || h_Ui.is_null() || h_Ux.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    if rf.d_buffer.is_null() {
        return HIPSOLVER_STATUS_INTERNAL_ERROR;
    }
    check!(rf.malloc_host());
    check_roc!(call!(Rocsolver: "rocsolver_dcsrrf_splitlu"(
            rf.handle, rf.n, rf.nnz_lu, rf.d_ptr_lu, rf.d_ind_lu, rf.d_val_lu, rf.d_ptr_l, rf.d_ind_l, rf.d_val_l,
            rf.d_ptr_u, rf.d_ind_u, rf.d_val_u,
        )
        as (H, I, I, *mut I, *mut I, *mut f64, *mut I, *mut I, *mut f64, *mut I, *mut I, *mut f64)));
    copy!(rf.h_ptr_l, rf.d_ptr_l, rf.n.wrapping_add(1), I);
    copy!(rf.h_ind_l, rf.d_ind_l, rf.nnz_l, I);
    copy!(rf.h_val_l, rf.d_val_l, rf.nnz_l, f64);
    copy!(rf.h_ptr_u, rf.d_ptr_u, rf.n.wrapping_add(1), I);
    copy!(rf.h_ind_u, rf.d_ind_u, rf.nnz_u, I);
    copy!(rf.h_val_u, rf.d_val_u, rf.nnz_u, f64);
    // SAFETY: the caller's pointers.
    unsafe {
        *h_nnzL = rf.nnz_l;
        *h_Lp = rf.h_ptr_l;
        *h_Li = rf.h_ind_l;
        *h_Lx = rf.h_val_l;
        *h_nnzU = rf.nnz_u;
        *h_Up = rf.h_ptr_u;
        *h_Ui = rf.h_ind_u;
        *h_Ux = rf.h_val_u;
    }
    HIPSOLVER_STATUS_SUCCESS
}

pub unsafe fn hipsolverRfGet_Algs(handle: hipsolverRfHandle_t, fact_alg: *mut u32, solve_alg: *mut u32) -> Hs {
    // SAFETY: the API's contract.
    let Some(rf) = (unsafe { Rf::get(handle) }) else { return HIPSOLVER_STATUS_NOT_INITIALIZED };
    if fact_alg.is_null() || solve_alg.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    // SAFETY: the caller's pointers.
    unsafe {
        *fact_alg = rf.fact_alg;
        *solve_alg = rf.solve_alg;
    }
    HIPSOLVER_STATUS_SUCCESS
}

pub unsafe fn hipsolverRfGetMatrixFormat(handle: hipsolverRfHandle_t, format: *mut u32, diag: *mut u32) -> Hs {
    // SAFETY: the API's contract.
    let Some(rf) = (unsafe { Rf::get(handle) }) else { return HIPSOLVER_STATUS_NOT_INITIALIZED };
    if format.is_null() || diag.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    // SAFETY: the caller's pointers.
    unsafe {
        *format = rf.matrix_format;
        *diag = rf.diag_format;
    }
    HIPSOLVER_STATUS_SUCCESS
}

pub unsafe fn hipsolverRfGetNumericBoostReport(handle: hipsolverRfHandle_t, report: *mut u32) -> Hs {
    // SAFETY: the API's contract.
    let Some(rf) = (unsafe { Rf::get(handle) }) else { return HIPSOLVER_STATUS_NOT_INITIALIZED };
    if report.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    // SAFETY: the caller's pointer.
    unsafe { *report = rf.numeric_boost };
    HIPSOLVER_STATUS_SUCCESS
}

pub unsafe fn hipsolverRfGetNumericProperties(handle: hipsolverRfHandle_t, zero: *mut f64, boost: *mut f64) -> Hs {
    // SAFETY: the API's contract.
    let Some(rf) = (unsafe { Rf::get(handle) }) else { return HIPSOLVER_STATUS_NOT_INITIALIZED };
    if zero.is_null() || boost.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    // SAFETY: the caller's pointers.
    unsafe {
        *zero = rf.effective_zero;
        *boost = rf.boost_val;
    }
    HIPSOLVER_STATUS_SUCCESS
}

pub unsafe fn hipsolverRfGetResetValuesFastMode(handle: hipsolverRfHandle_t, fastMode: *mut u32) -> Hs {
    // SAFETY: the API's contract.
    let Some(rf) = (unsafe { Rf::get(handle) }) else { return HIPSOLVER_STATUS_NOT_INITIALIZED };
    if fastMode.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    // SAFETY: the caller's pointer.
    unsafe { *fastMode = rf.fast_mode };
    HIPSOLVER_STATUS_SUCCESS
}

pub unsafe fn hipsolverRfRefactor(handle: hipsolverRfHandle_t) -> Hs {
    // SAFETY: the API's contract.
    let Some(rf) = (unsafe { Rf::get(handle) }) else { return HIPSOLVER_STATUS_NOT_INITIALIZED };
    if rf.d_buffer.is_null() {
        return HIPSOLVER_STATUS_INTERNAL_ERROR;
    }
    status(call!(Rocsolver: "rocsolver_dcsrrf_refactlu"(
            rf.handle, rf.n, rf.nnz_a, rf.d_ptr_a, rf.d_ind_a, rf.d_val_a, rf.nnz_lu, rf.d_ptr_lu, rf.d_ind_lu,
            rf.d_val_lu, rf.d_p, rf.d_q, rf.rfinfo,
        )
        as (H, I, I, *mut I, *mut I, *mut f64, I, *mut I, *mut I, *mut f64, *mut I, *mut I, *mut c_void)))
}

/// Only A's values are taken: the pattern and permutations stay those of the setup, as AMD's.
pub unsafe fn hipsolverRfResetValues(
    n: I,
    nnzA: I,
    csrRowPtrA: *mut I,
    csrColIndA: *mut I,
    csrValA: *mut f64,
    P: *mut I,
    Q: *mut I,
    handle: hipsolverRfHandle_t,
) -> Hs {
    // SAFETY: the API's contract.
    let Some(rf) = (unsafe { Rf::get(handle) }) else { return HIPSOLVER_STATUS_NOT_INITIALIZED };
    if csrRowPtrA.is_null() || csrColIndA.is_null() || csrValA.is_null() || P.is_null() || Q.is_null() {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    if rf.n != n || rf.nnz_a != nnzA {
        return HIPSOLVER_STATUS_INVALID_VALUE;
    }
    if rf.d_buffer.is_null() {
        return HIPSOLVER_STATUS_INTERNAL_ERROR;
    }
    copy!(rf.d_val_a, csrValA, nnzA, f64);
    HIPSOLVER_STATUS_SUCCESS
}

pub unsafe fn hipsolverRfSetAlgs(_handle: hipsolverRfHandle_t, _fact_alg: u32, _solve_alg: u32) -> Hs {
    HIPSOLVER_STATUS_NOT_SUPPORTED
}

pub unsafe fn hipsolverRfSetMatrixFormat(_handle: hipsolverRfHandle_t, _format: u32, _diag: u32) -> Hs {
    HIPSOLVER_STATUS_NOT_SUPPORTED
}

pub unsafe fn hipsolverRfSetNumericProperties(
    _handle: hipsolverRfHandle_t,
    _effective_zero: f64,
    _boost_val: f64,
) -> Hs {
    HIPSOLVER_STATUS_NOT_SUPPORTED
}

pub unsafe fn hipsolverRfSetResetValuesFastMode(_handle: hipsolverRfHandle_t, _fastMode: u32) -> Hs {
    HIPSOLVER_STATUS_NOT_SUPPORTED
}

/// Solves in place in `XF` with the permutations of the setup; `P`, `Q` and `Temp` are not read, as AMD's.
pub unsafe fn hipsolverRfSolve(
    handle: hipsolverRfHandle_t,
    _P: *mut I,
    _Q: *mut I,
    nrhs: I,
    _Temp: *mut f64,
    _ldt: I,
    XF: *mut f64,
    ldxf: I,
) -> Hs {
    // SAFETY: the API's contract.
    let Some(rf) = (unsafe { Rf::get(handle) }) else { return HIPSOLVER_STATUS_NOT_INITIALIZED };
    if rf.d_buffer.is_null() {
        return HIPSOLVER_STATUS_INTERNAL_ERROR;
    }
    status(call!(Rocsolver: "rocsolver_dcsrrf_solve"(
            rf.handle, rf.n, nrhs, rf.nnz_lu, rf.d_ptr_lu, rf.d_ind_lu, rf.d_val_lu, rf.d_p, rf.d_q, XF, ldxf,
            rf.rfinfo,
        )
        as (H, I, I, I, *mut I, *mut I, *mut f64, *mut I, *mut I, *mut f64, I, *mut c_void)))
}

pub unsafe fn hipsolverRfBatchSetupHost(
    _batchSize: I,
    _n: I,
    _nnzA: I,
    _h_csrRowPtrA: *mut I,
    _h_csrColIndA: *mut I,
    _h_csrValA_array: *mut *mut f64,
    _nnzL: I,
    _h_csrRowPtrL: *mut I,
    _h_csrColIndL: *mut I,
    _h_csrValL: *mut f64,
    _nnzU: I,
    _h_csrRowPtrU: *mut I,
    _h_csrColIndU: *mut I,
    _h_csrValU: *mut f64,
    _h_P: *mut I,
    _h_Q: *mut I,
    _handle: hipsolverRfHandle_t,
) -> Hs {
    HIPSOLVER_STATUS_NOT_SUPPORTED
}

pub unsafe fn hipsolverRfBatchAnalyze(_handle: hipsolverRfHandle_t) -> Hs {
    HIPSOLVER_STATUS_NOT_SUPPORTED
}

pub unsafe fn hipsolverRfBatchRefactor(_handle: hipsolverRfHandle_t) -> Hs {
    HIPSOLVER_STATUS_NOT_SUPPORTED
}

pub unsafe fn hipsolverRfBatchResetValues(
    _batchSize: I,
    _n: I,
    _nnzA: I,
    _csrRowPtrA: *mut I,
    _csrColIndA: *mut I,
    _csrValA_array: *mut *mut f64,
    _P: *mut I,
    _Q: *mut I,
    _handle: hipsolverRfHandle_t,
) -> Hs {
    HIPSOLVER_STATUS_NOT_SUPPORTED
}

pub unsafe fn hipsolverRfBatchSolve(
    _handle: hipsolverRfHandle_t,
    _P: *mut I,
    _Q: *mut I,
    _nrhs: I,
    _Temp: *mut f64,
    _ldt: I,
    _XF_array: *mut *mut f64,
    _ldxf: I,
) -> Hs {
    HIPSOLVER_STATUS_NOT_SUPPORTED
}

pub unsafe fn hipsolverRfBatchZeroPivot(_handle: hipsolverRfHandle_t, _position: *mut I) -> Hs {
    HIPSOLVER_STATUS_NOT_SUPPORTED
}
