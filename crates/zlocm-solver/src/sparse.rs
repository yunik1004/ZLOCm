//! hipsolverSp as AMD's `hipsolver_sparse.cpp` has it in its shipped build, which loads rocSPARSE and CHOLMOD at
//! run time: `hipsolverSpCreate` is `HIPSOLVER_STATUS_NOT_SUPPORTED` unless librocsparse.so.1 and one of
//! libcholmod.so.5, .4, .3 or libcholmod.so load with every function hipSOLVER takes from them. csrlsvchol orders
//! and analyses A with CHOLMOD on the host and factors and solves it with rocSOLVER's `csrrf` Cholesky routines;
//! csrlsvcholHost is CHOLMOD's alone; csrlsvqr makes A dense with rocSPARSE (on its handle's own stream, the null
//! stream) and solves it with rocSOLVER's gels.
//!
//! The descriptor is a `hipsparseMatDescr_t`, which AMD's hipSPARSE makes as a rocSPARSE descriptor and AMD's
//! hipSOLVER reads as one. zlocm's hipSPARSE makes a cuSPARSE descriptor, so where a hipSPARSE is loaded the
//! descriptor is read with its getters and csr2dense is given a rocSPARSE descriptor of the same type and index base;
//! with none it is read as a rocSPARSE descriptor, as AMD's.
//!
//! CHOLMOD's `cholmod_common` is laid out as AMD's hipSOLVER declares it (`dlopen/cholmod.hpp`); it is kept in a
//! larger zeroed block, so a CHOLMOD whose structure is longer writes into the block.
#![allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]

use crate::roc::*;
use std::collections::BTreeSet;
use std::ffi::{c_int, c_void};
use std::ptr::null_mut;
use std::sync::OnceLock;
use zlocm_rocsolver_sys::rocblas_operation_::rocblas_operation_none;
use zlocm_rocsolver_sys::rocblas_status_::rocblas_status_success;
use zlocm_solver_sys::hipsolverStatus_t::*;
use zlocm_solver_sys::*;

type I = c_int;

const CHOLMOD_PATTERN: c_int = 0;
const CHOLMOD_REAL: c_int = 1;
const CHOLMOD_NATURAL: c_int = 0;
const CHOLMOD_AMD: c_int = 2;
const CHOLMOD_METIS: c_int = 3;
const CHOLMOD_A: c_int = 0;
const CHOLMOD_NOT_POSDEF: c_int = 1;
const ROCSOLVER_RFINFO_MODE_CHOLESKY: u32 = 272;

/// `struct _cholmod_method` of AMD's declaration.
#[repr(C)]
struct Method {
    lnz: f64,
    fl: f64,
    prune_dense: f64,
    prune_dense2: f64,
    nd_oksep: f64,
    other_1: [f64; 4],
    nd_small: usize,
    other_2: [usize; 4],
    aggressive: c_int,
    order_for_lu: c_int,
    nd_compress: c_int,
    nd_camd: c_int,
    nd_components: c_int,
    ordering: c_int,
    other_3: [usize; 4],
}

/// The head of `cholmod_common` of AMD's declaration, to its `status`.
#[repr(C)]
struct Common {
    dbound: f64,
    grow0: f64,
    grow1: f64,
    grow2: usize,
    maxrank: usize,
    supernodal_switch: f64,
    supernodal: c_int,
    final_asis: c_int,
    final_super: c_int,
    final_ll: c_int,
    final_pack: c_int,
    final_monotonic: c_int,
    final_resymbol: c_int,
    zrelax: [f64; 3],
    nrelax: [usize; 3],
    prefer_zomplex: c_int,
    prefer_upper: c_int,
    quick_return_if_not_posdef: c_int,
    prefer_binary: c_int,
    print: c_int,
    precise: c_int,
    try_catch: c_int,
    error_handler: usize,
    nmethods: c_int,
    current: c_int,
    selected: c_int,
    method: [Method; 10],
    postorder: c_int,
    default_nesdis: c_int,
    metis_memory: f64,
    metis_dswitch: f64,
    metis_nswitch: usize,
    nrow: usize,
    mark: i64,
    iworksize: usize,
    xworksize: usize,
    flag: *mut c_void,
    head: *mut c_void,
    xwork: *mut c_void,
    iwork: *mut c_void,
    itype: c_int,
    dtype: c_int,
    no_workspace_reallocate: c_int,
    status: c_int,
}

/// `cholmod_sparse`.
#[repr(C)]
struct CSparse {
    nrow: usize,
    ncol: usize,
    nzmax: usize,
    p: *mut c_void,
    i: *mut c_void,
    nz: *mut c_void,
    x: *mut c_void,
}

/// `cholmod_dense`.
#[repr(C)]
struct CDense {
    nrow: usize,
    ncol: usize,
    nzmax: usize,
    d: usize,
    x: *mut c_void,
}

/// `cholmod_factor`.
#[repr(C)]
struct CFactor {
    n: usize,
    minor: usize,
    perm: *mut c_void,
}

type Cm = *mut Common;

/// The CHOLMOD functions AMD's hipSOLVER loads.
struct Cholmod {
    start: unsafe extern "C" fn(Cm) -> c_int,
    finish: unsafe extern "C" fn(Cm) -> c_int,
    allocate_sparse: unsafe extern "C" fn(usize, usize, usize, c_int, c_int, c_int, c_int, Cm) -> *mut CSparse,
    free_sparse: unsafe extern "C" fn(*mut *mut CSparse, Cm) -> c_int,
    allocate_dense: unsafe extern "C" fn(usize, usize, usize, c_int, Cm) -> *mut CDense,
    free_dense: unsafe extern "C" fn(*mut *mut CDense, Cm) -> c_int,
    free_factor: unsafe extern "C" fn(*mut *mut CFactor, Cm) -> c_int,
    drop: unsafe extern "C" fn(f64, *mut CSparse, Cm) -> c_int,
    analyze: unsafe extern "C" fn(*mut CSparse, Cm) -> *mut CFactor,
    #[allow(clippy::type_complexity)]
    analyze_ordering: unsafe extern "C" fn(
        *mut CSparse,
        c_int,
        *mut I,
        *mut I,
        usize,
        *mut I,
        *mut I,
        *mut I,
        *mut I,
        *mut I,
        Cm,
    ) -> c_int,
    factorize: unsafe extern "C" fn(*mut CSparse, *mut CFactor, Cm) -> c_int,
    solve: unsafe extern "C" fn(c_int, *mut CFactor, *mut CDense, Cm) -> *mut CDense,
}

/// `try_load_cholmod`: CHOLMOD, loaded once, `RTLD_NOW | RTLD_LOCAL`.
fn cholmod() -> Option<&'static Cholmod> {
    static C: OnceLock<Option<Cholmod>> = OnceLock::new();
    C.get_or_init(|| {
        use libloading::os::unix::{Library, RTLD_LOCAL, RTLD_NOW};
        let lib = ["libcholmod.so.5", "libcholmod.so.4", "libcholmod.so.3", "libcholmod.so"]
            .iter()
            // SAFETY: loading CHOLMOD runs its initializers, as AMD's dlopen does.
            .find_map(|name| unsafe { Library::open(Some(name), RTLD_NOW | RTLD_LOCAL) }.ok())?;
        macro_rules! f {
            ($name:literal) => {
                // SAFETY: CHOLMOD's function of the type AMD's hipSOLVER declares.
                unsafe { *lib.get($name.as_bytes()).ok()? }
            };
        }
        let c = Cholmod {
            start: f!("cholmod_start"),
            finish: f!("cholmod_finish"),
            allocate_sparse: f!("cholmod_allocate_sparse"),
            free_sparse: f!("cholmod_free_sparse"),
            allocate_dense: f!("cholmod_allocate_dense"),
            free_dense: f!("cholmod_free_dense"),
            free_factor: f!("cholmod_free_factor"),
            drop: f!("cholmod_drop"),
            analyze: f!("cholmod_analyze"),
            analyze_ordering: f!("cholmod_analyze_ordering"),
            factorize: f!("cholmod_factorize"),
            solve: f!("cholmod_solve"),
        };
        // CHOLMOD stays loaded, as AMD's handle is never closed.
        std::mem::forget(lib);
        Some(c)
    })
    .as_ref()
}

/// `try_load_rocsparse`: rocSPARSE with every function AMD's hipSOLVER takes from it.
fn rocsparse_loaded() -> bool {
    static R: OnceLock<bool> = OnceLock::new();
    *R.get_or_init(|| {
        [
            "rocsparse_create_handle",
            "rocsparse_destroy_handle",
            "rocsparse_create_mat_descr",
            "rocsparse_destroy_mat_descr",
            "rocsparse_get_mat_type",
            "rocsparse_get_mat_index_base",
            "rocsparse_scsr2dense",
            "rocsparse_dcsr2dense",
            "rocsparse_ccsr2dense",
            "rocsparse_zcsr2dense",
        ]
        .iter()
        .all(|name| resolve(Lib::Rocsparse, name) != 0)
    })
}

/// hipSPARSE's descriptor getters, if a hipSPARSE is loaded (see the module comment).
#[allow(clippy::type_complexity)]
fn hipsparse() -> Option<&'static (unsafe extern "C" fn(*mut c_void) -> u32, unsafe extern "C" fn(*mut c_void) -> u32)>
{
    type Getters = (unsafe extern "C" fn(*mut c_void) -> u32, unsafe extern "C" fn(*mut c_void) -> u32);
    static G: OnceLock<Option<Getters>> = OnceLock::new();
    G.get_or_init(|| {
        use libloading::os::unix::{Library, RTLD_LAZY};
        const RTLD_NOLOAD: c_int = 4;
        let getters = |lib: &Library| -> Option<Getters> {
            // SAFETY: hipSPARSE's getters of these types.
            unsafe { Some((*lib.get(b"hipsparseGetMatType").ok()?, *lib.get(b"hipsparseGetMatIndexBase").ok()?)) }
        };
        for name in ["libhipsparse.so.4", "libhipsparse.so"] {
            // SAFETY: only a library already loaded is taken.
            if let Ok(lib) = unsafe { Library::open(Some(name), RTLD_LAZY | RTLD_NOLOAD) }
                && let Some(g) = getters(&lib)
            {
                std::mem::forget(lib);
                return Some(g);
            }
        }
        getters(&Library::this())
    })
    .as_ref()
}

/// The matrix type and index base of `descr`.
fn descr_type_base(descr: *mut c_void) -> (u32, u32) {
    match hipsparse() {
        // SAFETY: a hipSPARSE descriptor, the API's contract.
        Some((ty, base)) => unsafe { (ty(descr), base(descr)) },
        None => (
            call!(Rocsparse: "rocsparse_get_mat_type"(descr) as (*mut c_void) -> u32),
            call!(Rocsparse: "rocsparse_get_mat_index_base"(descr) as (*mut c_void) -> u32),
        ),
    }
}

/// `((size - 1) / 128 + 1) * 128` in `size_t`.
fn align(size: usize) -> usize {
    (size.wrapping_sub(1) / 128).wrapping_add(1).wrapping_mul(128)
}

/// `hipsolverSpHandle`.
struct Sp {
    handle: H,
    sphandle: *mut c_void,
    rfinfo: *mut c_void,
    /// `cholmod_common`, in a block larger than AMD's declaration of it.
    c_handle: Box<[u64; 8192]>,
    h_n: I,
    d_n: I,
    d_nnz_a: I,
    d_nnz_t: I,
    d_ptr_a: *mut I,
    d_ind_a: *mut I,
    d_ptr_t: *mut I,
    h_ptr_t: *mut I,
    d_ind_t: *mut I,
    d_val_t: *mut f64,
    d_q: *mut I,
    h_parent: *mut I,
    h_work1: *mut I,
    h_work2: *mut I,
    h_work3: *mut I,
    d_buffer: *mut u8,
    h_buffer: Vec<u8>,
}

impl Sp {
    fn common(&mut self) -> Cm {
        self.c_handle.as_mut_ptr().cast()
    }

    /// `malloc_device`: made again when any size grows past the last one kept (AMD's keeps no `nnzA`, so a nonzero
    /// `nnzA` always makes it again).
    fn malloc_device(&mut self, n: I, nnz_a: I, nnz_t: I) -> Hs {
        if n < 0 || nnz_a < 0 || nnz_t < 0 {
            return HIPSOLVER_STATUS_INVALID_VALUE;
        }
        if self.d_n < n || self.d_nnz_a < nnz_a || self.d_nnz_t < nnz_t {
            if !self.d_buffer.is_null() {
                if !free(self.d_buffer.cast()) {
                    return HIPSOLVER_STATUS_INTERNAL_ERROR;
                }
                self.d_buffer = null_mut();
            }
            let si = size_of::<I>();
            let size_ptr_a = align(si * (n as usize + 1));
            let size_ind_a = align(si * nnz_a as usize);
            let size_ptr_t = align(si * (n as usize + 1));
            let size_ind_t = align(si * nnz_t as usize);
            let size_val_t = align(size_of::<f64>() * nnz_t as usize);
            let size_q = align(si * n as usize);
            let total = [size_ptr_a, size_ind_a, size_ptr_t, size_ind_t, size_val_t, size_q]
                .iter()
                .fold(0usize, |a, &b| a.wrapping_add(b));
            let Some(buf) = malloc(total) else { return HIPSOLVER_STATUS_ALLOC_FAILED };
            self.d_buffer = buf.cast();
            let mut at = self.d_buffer;
            let mut next = |size: usize| {
                let p = at;
                at = at.wrapping_add(size);
                p
            };
            self.d_ptr_a = next(size_ptr_a).cast();
            self.d_ptr_t = next(size_ptr_t).cast();
            self.d_ind_a = next(size_ind_a).cast();
            self.d_ind_t = next(size_ind_t).cast();
            self.d_q = next(size_q).cast();
            self.d_val_t = next(size_val_t).cast();
            self.d_n = n;
            self.d_nnz_t = nnz_t;
        }
        HIPSOLVER_STATUS_SUCCESS
    }

    /// `malloc_host`.
    fn malloc_host(&mut self, n: I) -> Hs {
        if n < 0 {
            return HIPSOLVER_STATUS_INVALID_VALUE;
        }
        if self.h_n < n {
            let si = size_of::<I>();
            let size_ptr_t = align(si * (n as usize + 1));
            let size_n = align(si * n as usize);
            let mut buf = Vec::new();
            if buf.try_reserve_exact(size_ptr_t + 4 * size_n).is_err() {
                return HIPSOLVER_STATUS_ALLOC_FAILED;
            }
            buf.resize(size_ptr_t + 4 * size_n, 0);
            self.h_buffer = buf;
            let base = self.h_buffer.as_mut_ptr();
            self.h_ptr_t = base.cast();
            self.h_parent = base.wrapping_add(size_ptr_t).cast();
            self.h_work1 = base.wrapping_add(size_ptr_t + size_n).cast();
            self.h_work2 = base.wrapping_add(size_ptr_t + 2 * size_n).cast();
            self.h_work3 = base.wrapping_add(size_ptr_t + 3 * size_n).cast();
            self.h_n = n;
        }
        HIPSOLVER_STATUS_SUCCESS
    }

    /// # Safety
    /// `handle` is null or one `hipsolverSpCreate` made and not destroyed.
    unsafe fn get<'a>(handle: hipsolverSpHandle_t) -> Option<&'a mut Sp> {
        // SAFETY: the caller's.
        unsafe { handle.cast::<Sp>().as_mut() }
    }
}

/// `prep_input` of the indices: base one made base zero, in place.
///
/// # Safety
/// `ptr` holds `n + 1` and `ind` `nnz` values.
unsafe fn rebase(base_one: bool, n: I, nnz: I, ptr: *mut I, ind: *mut I) -> usize {
    // SAFETY: the caller's.
    unsafe {
        if base_one {
            for i in 0..=n as usize {
                *ptr.add(i) -= 1;
            }
        }
        let count = nnz.min(*ptr.add(n as usize)).max(0) as usize;
        if base_one {
            for i in 0..count {
                *ind.add(i) -= 1;
            }
        }
        count
    }
}

/// `gen_sparsity_pattern`: the pattern of T from A's, the elimination tree (`parent`) and the ordering (`new2old`).
///
/// # Safety
/// The arrays hold `n` values (`ap` and `tp` `n + 1`), `ai` the indices `ap` addresses.
unsafe fn gen_sparsity_pattern(
    n: I,
    ap: *const I,
    ai: *const I,
    new2old: *const I,
    old2new: *mut I,
    parent: *const I,
    mark: *mut I,
    tp: *mut I,
    ti: &mut Vec<I>,
) {
    // SAFETY: the caller's.
    unsafe {
        *tp = 0;
        ti.clear();
        for i in 0..n {
            *old2new.add(*new2old.add(i as usize) as usize) = i;
            *mark.add(i as usize) = -1;
        }
        let mut graph = BTreeSet::new();
        for i in 0..n {
            let iold = *new2old.add(i as usize) as usize;
            *mark.add(i as usize) = i;
            for k in *ap.add(iold)..*ap.add(iold + 1) {
                let jold = *ai.add(k as usize) as usize;
                let mut j = *old2new.add(jold);
                if j < i {
                    while 0 <= j && j < n && *mark.add(j as usize) != i {
                        *mark.add(j as usize) = i;
                        graph.insert(j);
                        j = *parent.add(j as usize);
                    }
                }
            }
            graph.insert(i);
            ti.extend(graph.iter());
            *tp.add(i as usize + 1) = ti.len() as I;
            graph.clear();
        }
    }
}

pub unsafe fn hipsolverSpCreate(handle: *mut hipsolverSpHandle_t) -> Hs {
    if !rocsparse_loaded() {
        return HIPSOLVER_STATUS_NOT_SUPPORTED;
    }
    let Some(cm) = cholmod() else { return HIPSOLVER_STATUS_NOT_SUPPORTED };
    if handle.is_null() {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    }
    let mut sp = Box::new(Sp {
        handle: null_mut(),
        sphandle: null_mut(),
        rfinfo: null_mut(),
        c_handle: Box::new([0; 8192]),
        h_n: 0,
        d_n: 0,
        d_nnz_a: 0,
        d_nnz_t: 0,
        d_ptr_a: null_mut(),
        d_ind_a: null_mut(),
        d_ptr_t: null_mut(),
        h_ptr_t: null_mut(),
        d_ind_t: null_mut(),
        d_val_t: null_mut(),
        d_q: null_mut(),
        h_parent: null_mut(),
        h_work1: null_mut(),
        h_work2: null_mut(),
        h_work3: null_mut(),
        d_buffer: null_mut(),
        h_buffer: Vec::new(),
    });
    let s = call!(Rocblas: "rocblas_create_handle"(&mut sp.handle as *mut H) as (*mut H));
    if s != rocblas_status_success {
        return status(s);
    }
    if call!(Rocsparse: "rocsparse_create_handle"(&mut sp.sphandle as *mut *mut c_void) as (*mut *mut c_void)) != 0 {
        call!(Rocblas: "rocblas_destroy_handle"(sp.handle) as (H));
        return HIPSOLVER_STATUS_ALLOC_FAILED;
    }
    let s = call!(Rocsolver: "rocsolver_create_rfinfo"(&mut sp.rfinfo as *mut *mut c_void, sp.handle)
        as (*mut *mut c_void, H));
    if s != rocblas_status_success {
        call!(Rocblas: "rocblas_destroy_handle"(sp.handle) as (H));
        call!(Rocsparse: "rocsparse_destroy_handle"(sp.sphandle) as (*mut c_void));
        return status(s);
    }
    // SAFETY: CHOLMOD initializes the common block.
    if unsafe { (cm.start)(sp.common()) } != 1 {
        call!(Rocblas: "rocblas_destroy_handle"(sp.handle) as (H));
        call!(Rocsparse: "rocsparse_destroy_handle"(sp.sphandle) as (*mut c_void));
        call!(Rocsolver: "rocsolver_destroy_rfinfo"(sp.rfinfo) as (*mut c_void));
        return HIPSOLVER_STATUS_INTERNAL_ERROR;
    }
    // SAFETY: the caller's pointer.
    unsafe { *handle = Box::into_raw(sp).cast() };
    log_begin();
    HIPSOLVER_STATUS_SUCCESS
}

pub unsafe fn hipsolverSpDestroy(handle: hipsolverSpHandle_t) -> Hs {
    if handle.is_null() {
        return HIPSOLVER_STATUS_NOT_INITIALIZED;
    }
    // SAFETY: made by hipsolverSpCreate, the API's contract.
    let mut sp = unsafe { Box::from_raw(handle.cast::<Sp>()) };
    sp.h_buffer = Vec::new();
    free(sp.d_buffer.cast());
    call!(Rocblas: "rocblas_destroy_handle"(sp.handle) as (H));
    call!(Rocsparse: "rocsparse_destroy_handle"(sp.sphandle) as (*mut c_void));
    call!(Rocsolver: "rocsolver_destroy_rfinfo"(sp.rfinfo) as (*mut c_void));
    if let Some(cm) = cholmod() {
        // SAFETY: the block cholmod_start initialized.
        unsafe { (cm.finish)(sp.common()) };
    }
    drop(sp);
    log_end();
    HIPSOLVER_STATUS_SUCCESS
}

/// The stream of the rocBLAS handle; rocSPARSE's stays the null stream, as AMD's.
pub unsafe fn hipsolverSpSetStream(handle: hipsolverSpHandle_t, streamId: hipStream_t) -> Hs {
    // SAFETY: the API's contract.
    let Some(sp) = (unsafe { Sp::get(handle) }) else { return HIPSOLVER_STATUS_NOT_INITIALIZED };
    status(call!(Rocblas: "rocblas_set_stream"(sp.handle, streamId.cast::<c_void>()) as (H, *mut c_void)))
}

/// The argument checks all the csrlsv functions share, and the descriptor's index base (whether it is one).
fn checks(n: I, nnz: I, descr: *mut c_void, ptrs: [*const c_void; 6], reorder: Option<I>) -> Result<bool, Hs> {
    if n < 0 || nnz < 0 {
        return Err(HIPSOLVER_STATUS_INVALID_VALUE);
    }
    if descr.is_null() || ptrs.iter().any(|p| p.is_null()) {
        return Err(HIPSOLVER_STATUS_INVALID_VALUE);
    }
    if let Some(reorder) = reorder
        && !(0..=3).contains(&reorder)
    {
        return Err(HIPSOLVER_STATUS_INVALID_VALUE);
    }
    let (ty, base) = descr_type_base(descr);
    if ty != 0 || base > 1 {
        return Err(HIPSOLVER_STATUS_MATRIX_TYPE_NOT_SUPPORTED);
    }
    Ok(base == 1)
}

/// Sets CHOLMOD up for an LL' factorization of one ordering, as `reorder` picks it.
fn set_ordering(c: &mut Common, reorder: I) -> c_int {
    c.nmethods = 1;
    c.postorder = 0;
    c.final_ll = 1;
    let ordering = match reorder {
        1 | 2 => CHOLMOD_AMD,
        3 => CHOLMOD_METIS,
        _ => CHOLMOD_NATURAL,
    };
    c.method[0].ordering = ordering;
    ordering
}

/// `CHECK_HIP_ERROR(hipMemcpy(dst, src, bytes))`.
macro_rules! copy {
    ($dst:expr, $src:expr, $bytes:expr) => {
        if !memcpy($dst.cast(), $src.cast(), $bytes) {
            return HIPSOLVER_STATUS_INTERNAL_ERROR;
        }
    };
}

/// csrlsvchol (S and D): CHOLMOD's ordering and analysis, then rocSOLVER's `csrrf` Cholesky factorization and solve,
/// on all of A's pattern whatever the tolerance (AMD's `cholmod_drop`s a positive one from CHOLMOD's pattern copy,
/// which loses its lower triangle and with it T's pattern, and a 1-based A's pattern given to rocSOLVER).
pub unsafe fn csrlsvchol<T: Prec>(
    handle: hipsolverSpHandle_t,
    n: I,
    nnzA: I,
    descrA: hipsparseMatDescr_t,
    csrVal: *const T,
    csrRowPtr: *const I,
    csrColInd: *const I,
    b: *const T,
    _tolerance: T::Real,
    reorder: I,
    x: *mut T,
    singularity: *mut I,
) -> Hs
where
    T::Real: Into<f64>,
{
    // SAFETY: the API's contract.
    let Some(sp) = (unsafe { Sp::get(handle) }) else { return HIPSOLVER_STATUS_NOT_INITIALIZED };
    let ptrs = [
        csrRowPtr.cast(),
        csrColInd.cast(),
        csrVal.cast(),
        b.cast(),
        x.cast_const().cast(),
        singularity.cast_const().cast(),
    ];
    let base_one = cv!(checks(n, nnzA, descrA, ptrs, Some(reorder)));
    let Some(cm) = cholmod() else { return HIPSOLVER_STATUS_INTERNAL_ERROR };
    // SAFETY: the caller's pointer.
    unsafe { *singularity = -1 };
    let common = sp.common();
    // SAFETY: the block cholmod_start initialized.
    let ordering = set_ordering(unsafe { &mut *common }, reorder);
    let si = size_of::<I>();
    let nu = n as usize;
    // SAFETY: CHOLMOD's functions on its own objects, the caller's arrays of the sizes given.
    unsafe {
        let mut c_a = (cm.allocate_sparse)(nu, nu, nnzA as usize, 1, 1, 1, CHOLMOD_PATTERN, common);
        copy!((*c_a).p, csrRowPtr, si * (nu + 1));
        copy!((*c_a).i, csrColInd, si * nnzA as usize);
        rebase(base_one, n, nnzA, (*c_a).p.cast(), (*c_a).i.cast());
        // no `cholmod_drop` of a positive tolerance, as AMD's has here: of a symmetric pattern it drops only the
        // lower triangle, which CHOLMOD's analysis ignores but the pattern of T and rocSOLVER's A take
        let mut c_l = (cm.analyze)(c_a, common);
        check!(sp.malloc_host(n));
        (cm.analyze_ordering)(
            c_a,
            ordering,
            (*c_l).perm.cast(),
            null_mut(),
            0,
            sp.h_parent,
            sp.h_work1,
            null_mut(),
            sp.h_work2,
            sp.h_work3,
            common,
        );
        let mut ind_t = Vec::new();
        gen_sparsity_pattern(
            n,
            (*c_a).p.cast(),
            (*c_a).i.cast(),
            (*c_l).perm.cast(),
            sp.h_work1,
            sp.h_parent,
            sp.h_work2,
            sp.h_ptr_t,
            &mut ind_t,
        );
        let nnz_t = ind_t.len() as I;
        let (d_ptr_a, d_ind_a): (*mut I, *mut I);
        if !base_one {
            check!(sp.malloc_device(n, 0, nnz_t));
            d_ptr_a = csrRowPtr.cast_mut();
            d_ind_a = csrColInd.cast_mut();
        } else {
            check!(sp.malloc_device(n, nnzA, nnz_t));
            d_ptr_a = sp.d_ptr_a;
            d_ind_a = sp.d_ind_a;
            copy!(sp.d_ptr_a, (*c_a).p, si * (nu + 1));
            copy!(sp.d_ind_a, (*c_a).i, si * nnzA as usize);
        }
        copy!(sp.d_ptr_t, sp.h_ptr_t, si * (nu + 1));
        copy!(sp.d_ind_t, ind_t.as_ptr(), si * ind_t.len());
        copy!(sp.d_q, (*c_l).perm, si * nu);
        copy!(x, b, size_of::<T>() * nu);
        let val_t: *mut T = sp.d_val_t.cast();
        check_roc!(call!(Rocsolver: "rocsolver_set_rfinfo_mode"(
                sp.rfinfo, ROCSOLVER_RFINFO_MODE_CHOLESKY,
            ) as (*mut c_void, u32)));
        check_roc!(call!(T: "csrrf_analysis"(
            sp.handle, n, 1, nnzA, d_ptr_a, d_ind_a, csrVal.cast_mut(), nnz_t, sp.d_ptr_t, sp.d_ind_t, val_t,
            null_mut::<I>(), sp.d_q, x, n, sp.rfinfo,
        )
        as (
            H, I, I, I, *mut I, *mut I, *mut T, I, *mut I, *mut I, *mut T, *mut I, *mut I, *mut T, I, *mut c_void,
        )));
        check_roc!(call!(T: "csrrf_refactchol"(
                sp.handle, n, nnzA, d_ptr_a, d_ind_a, csrVal.cast_mut(), nnz_t, sp.d_ptr_t, sp.d_ind_t, val_t, sp.d_q,
                sp.rfinfo,
            )
            as (H, I, I, *mut I, *mut I, *mut T, I, *mut I, *mut I, *mut T, *mut I, *mut c_void)));
        check_roc!(call!(T: "csrrf_solve"(
                sp.handle, n, 1, nnz_t, sp.d_ptr_t, sp.d_ind_t, val_t, null_mut::<I>(), sp.d_q, x, n, sp.rfinfo,
            )
            as (H, I, I, I, *mut I, *mut I, *mut T, *mut I, *mut I, *mut T, I, *mut c_void)));
        (cm.free_sparse)(&mut c_a, common);
        (cm.free_factor)(&mut c_l, common);
    }
    HIPSOLVER_STATUS_SUCCESS
}

/// csrlsvcholHost (S and D): CHOLMOD's factorization and solve, in double precision.
pub unsafe fn csrlsvcholHost<T: Prec>(
    handle: hipsolverSpHandle_t,
    n: I,
    nnzA: I,
    descrA: hipsparseMatDescr_t,
    csrVal: *const T,
    csrRowPtr: *const I,
    csrColInd: *const I,
    b: *const T,
    tolerance: T::Real,
    reorder: I,
    x: *mut T,
    singularity: *mut I,
) -> Hs
where
    T::Real: Into<f64>,
{
    // SAFETY: the API's contract.
    let Some(sp) = (unsafe { Sp::get(handle) }) else { return HIPSOLVER_STATUS_NOT_INITIALIZED };
    let ptrs = [
        csrRowPtr.cast(),
        csrColInd.cast(),
        csrVal.cast(),
        b.cast(),
        x.cast_const().cast(),
        singularity.cast_const().cast(),
    ];
    let base_one = cv!(checks(n, nnzA, descrA, ptrs, Some(reorder)));
    let Some(cm) = cholmod() else { return HIPSOLVER_STATUS_INTERNAL_ERROR };
    // SAFETY: the caller's pointer.
    unsafe { *singularity = -1 };
    let common = sp.common();
    // SAFETY: the block cholmod_start initialized.
    set_ordering(unsafe { &mut *common }, reorder);
    let single = T::INDEX == 0;
    let nu = n as usize;
    // SAFETY: CHOLMOD's functions on its own objects, the caller's host arrays of the sizes given.
    unsafe {
        let mut c_a = (cm.allocate_sparse)(nu, nu, nnzA as usize, 1, 1, 1, CHOLMOD_REAL, common);
        std::ptr::copy_nonoverlapping(csrRowPtr, (*c_a).p.cast(), nu + 1);
        std::ptr::copy_nonoverlapping(csrColInd, (*c_a).i.cast(), nnzA as usize);
        let xa: *mut f64 = (*c_a).x.cast();
        if !single {
            std::ptr::copy_nonoverlapping(csrVal.cast::<f64>(), xa, nnzA as usize);
        }
        let count = rebase(base_one, n, nnzA, (*c_a).p.cast(), (*c_a).i.cast());
        if single {
            for i in 0..count {
                *xa.add(i) = f64::from(*csrVal.cast::<f32>().add(i));
            }
        }
        let tol: f64 = tolerance.into();
        if tol > 0.0 {
            (cm.drop)(tol, c_a, common);
        }
        let mut c_l = (cm.analyze)(c_a, common);
        if (cm.factorize)(c_a, c_l, common) != 1 {
            (cm.free_sparse)(&mut c_a, common);
            (cm.free_factor)(&mut c_l, common);
            return HIPSOLVER_STATUS_INTERNAL_ERROR;
        }
        if (*common).status == CHOLMOD_NOT_POSDEF {
            *singularity = (*c_l).minor as I;
            (cm.free_sparse)(&mut c_a, common);
            (cm.free_factor)(&mut c_l, common);
            return HIPSOLVER_STATUS_SUCCESS;
        }
        let mut c_b = (cm.allocate_dense)(nu, 1, nu, CHOLMOD_REAL, common);
        let xb: *mut f64 = (*c_b).x.cast();
        if single {
            for i in 0..nu {
                *xb.add(i) = f64::from(*b.cast::<f32>().add(i));
            }
        } else {
            std::ptr::copy_nonoverlapping(b.cast::<f64>(), xb, nu);
        }
        let mut c_x = (cm.solve)(CHOLMOD_A, c_l, c_b, common);
        let xx: *const f64 = (*c_x).x.cast();
        if single {
            for i in 0..nu {
                *x.cast::<f32>().add(i) = *xx.add(i) as f32;
            }
        } else {
            std::ptr::copy_nonoverlapping(xx, x.cast::<f64>(), nu);
        }
        (cm.free_sparse)(&mut c_a, common);
        (cm.free_factor)(&mut c_l, common);
        (cm.free_dense)(&mut c_b, common);
        (cm.free_dense)(&mut c_x, common);
    }
    HIPSOLVER_STATUS_SUCCESS
}

/// rocSPARSE's `rocsparse_<p>csr2dense` for `T`.
fn csr2dense<T: Prec>() -> usize {
    static F: [OnceLock<usize>; 4] = [const { OnceLock::new() }; 4];
    *F[T::INDEX].get_or_init(|| resolve(Lib::Rocsparse, &format!("rocsparse_{}csr2dense", T::LETTER)))
}

/// A rocSPARSE descriptor for csr2dense: `descr` itself, or one of its index base where a hipSPARSE made it.
struct RocDescr(*mut c_void, bool);

impl RocDescr {
    fn new(descr: *mut c_void, base_one: bool) -> Self {
        if hipsparse().is_none() {
            return Self(descr, false);
        }
        let mut d = null_mut();
        call!(Rocsparse: "rocsparse_create_mat_descr"(&mut d as *mut *mut c_void) as (*mut *mut c_void));
        call!(Rocsparse: "rocsparse_set_mat_index_base"(d, u32::from(base_one)) as (*mut c_void, u32));
        Self(d, true)
    }
}

impl Drop for RocDescr {
    fn drop(&mut self) {
        if self.1 {
            call!(Rocsparse: "rocsparse_destroy_mat_descr"(self.0) as (*mut c_void));
        }
    }
}

/// csrlsvqr: A made dense (`n * n` device memory and the info allocated per call, as AMD's) and solved by gels;
/// `singularity` is gels's info less one. `reorder` is checked for C and Z only and `tolerance` is unused, as AMD's
/// (whose documentation has both unreferenced).
pub unsafe fn csrlsvqr<T: Prec>(
    handle: hipsolverSpHandle_t,
    n: I,
    nnz: I,
    descrA: hipsparseMatDescr_t,
    csrVal: *const T,
    csrRowPtr: *const I,
    csrColInd: *const I,
    b: *const T,
    _tolerance: f64,
    reorder: I,
    x: *mut T,
    singularity: *mut I,
) -> Hs {
    // SAFETY: the API's contract.
    let Some(sp) = (unsafe { Sp::get(handle) }) else { return HIPSOLVER_STATUS_NOT_INITIALIZED };
    let ptrs = [
        csrRowPtr.cast(),
        csrColInd.cast(),
        csrVal.cast(),
        b.cast(),
        x.cast_const().cast(),
        singularity.cast_const().cast(),
    ];
    let base_one = cv!(checks(n, nnz, descrA, ptrs, (T::INDEX >= 2).then_some(reorder)));
    // SAFETY: the caller's pointer.
    unsafe { *singularity = -1 };
    let nu = n as usize;
    copy!(x, b, size_of::<T>() * nu);
    let Some(dense) = malloc(size_of::<T>() * nu * nu) else { return HIPSOLVER_STATUS_INTERNAL_ERROR };
    let dense: *mut T = dense.cast();
    {
        let d = RocDescr::new(descrA, base_one);
        let f = csr2dense::<T>();
        if f != 0 {
            // SAFETY: rocSPARSE's csr2dense of `T`.
            unsafe {
                let f: unsafe extern "C" fn(
                    *mut c_void,
                    I,
                    I,
                    *mut c_void,
                    *const T,
                    *const I,
                    *const I,
                    *mut T,
                    I,
                ) -> u32 = std::mem::transmute_copy(&f);
                f(sp.sphandle, n, n, d.0, csrVal, csrRowPtr, csrColInd, dense, n);
            }
        }
    }
    let Some(info) = malloc(size_of::<I>()) else { return HIPSOLVER_STATUS_INTERNAL_ERROR };
    let info: *mut I = info.cast();
    let st = call!(T: "gels"(sp.handle, rocblas_operation_none, n, n, 1, dense, n, x, n, info)
        as (H, u32, I, I, I, *mut T, I, *mut T, I, *mut I));
    copy!(singularity, info.cast_const(), size_of::<I>());
    // SAFETY: the caller's pointer.
    unsafe { *singularity -= 1 };
    if !free(dense.cast()) || !free(info.cast()) {
        return HIPSOLVER_STATUS_INTERNAL_ERROR;
    }
    status(st)
}
