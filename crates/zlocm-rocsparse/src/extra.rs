//! Exports rocSPARSE's header does not declare, written by hand under their names: the argument descriptor of
//! `rocsparse_argdescr.cpp` (where rocSPARSE's argument checks record the last failed check) and
//! `rocsparse_create_csr_descr_SWDEV_453599`, hipSPARSE's CSR constructor that accepts null arrays when `nnz` is 0.

use crate::core::*;
use crate::entry::call;
use std::ffi::{c_char, c_int, c_void};
use std::sync::Mutex;
use zlocm_rocsparse_sys::*;

/// `rocsparse::argdescr_st`. rocSPARSE keeps one for thread id 0 (its `get_tid` is 0); argument checks record the
/// refusal into it when debugging arguments (`record_arg`).
#[repr(C)]
struct ArgDescr {
    tid: i64,
    pid: i64,
    function_line: c_int,
    arg_index: c_int,
    status: rocsparse_status,
    function_name: [c_char; 128],
    function_filename: [c_char; 128],
    arg_name: [c_char; 128],
    msg: [c_char; 256],
}

/// The descriptor's address, as an integer (one at a time, as rocSPARSE's map keyed by thread id 0 holds).
static ARG: Mutex<usize> = Mutex::new(0);

/// Copies `s` into `dst` as `strncpy` does, cut to the field.
fn put(dst: &mut [c_char], s: &str) {
    dst.fill(0);
    for (d, b) in dst.iter_mut().zip(s.bytes().take_while(|&b| b != 0)) {
        *d = b as c_char;
    }
}

/// `argdescr_st::define` on the descriptor `rocsparse_argdescr_create` made, if there is one.
pub fn record_arg(function: &str, file: &str, line: u32, arg: &str, index: c_int, status: rocsparse_status, msg: &str) {
    let a = ARG.lock().unwrap_or_else(|e| e.into_inner());
    if *a == 0 {
        return;
    }
    // SAFETY: the live descriptor, guarded by the lock.
    let d = unsafe { &mut *(*a as *mut ArgDescr) };
    (d.function_line, d.arg_index, d.status) = (line as c_int, index, status);
    put(&mut d.function_filename, file);
    put(&mut d.function_name, function);
    put(&mut d.arg_name, arg);
    put(&mut d.msg, msg);
}

/// `rocsparse_argdescr_create`: the descriptor, made when there is none.
///
/// # Safety
/// `argdescr` is valid for a write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rocsparse_argdescr_create(argdescr: *mut *mut c_void) -> rocsparse_status {
    call("rocsparse_argdescr_create", || {
        let mut a = ARG.lock().unwrap_or_else(|e| e.into_inner());
        if *a == 0 {
            let d = ArgDescr {
                tid: 0,
                pid: 0,
                function_line: 0,
                arg_index: 0,
                status: SUCCESS,
                function_name: [0; 128],
                function_filename: [0; 128],
                arg_name: [0; 128],
                msg: [0; 256],
            };
            *a = Box::into_raw(Box::new(d)) as usize;
        }
        // SAFETY: the caller's.
        unsafe { argdescr.write(*a as *mut c_void) };
        SUCCESS
    })
}

/// `rocsparse_argdescr_free`: frees the descriptor `argdescr` if it is the current one.
///
/// # Safety
/// `argdescr` is null or came from `rocsparse_argdescr_create`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rocsparse_argdescr_free(argdescr: *mut c_void) -> rocsparse_status {
    call("rocsparse_argdescr_free", || {
        let mut a = ARG.lock().unwrap_or_else(|e| e.into_inner());
        if !argdescr.is_null() && argdescr as usize == *a {
            // SAFETY: the box `rocsparse_argdescr_create` made.
            drop(unsafe { Box::from_raw(argdescr as *mut ArgDescr) });
            *a = 0;
        }
        SUCCESS
    })
}

/// One field of a descriptor written to `res`: `INVALID_POINTER` when either is null.
unsafe fn get<T>(argdescr: *const c_void, res: *mut T, f: impl FnOnce(&ArgDescr) -> T) -> rocsparse_status {
    if argdescr.is_null() || res.is_null() {
        return INVALID_POINTER;
    }
    // SAFETY: a descriptor and an output, the caller's.
    unsafe { res.write(f(&*(argdescr as *const ArgDescr))) };
    SUCCESS
}

macro_rules! getters {
    ($($name:ident: $t:ty = |$d:ident| $e:expr;)*) => {
        $(
            #[doc = concat!("`", stringify!($name), "`.")]
            ///
            /// # Safety
            /// `argdescr` is null or a descriptor; `res` is null or valid for a write.
            #[unsafe(no_mangle)]
            pub unsafe extern "C" fn $name(argdescr: *const c_void, res: *mut $t) -> rocsparse_status {
                // SAFETY: the caller's.
                call(stringify!($name), || unsafe { get(argdescr, res, |$d| $e) })
            }
        )*
    };
}

getters! {
    rocsparse_argdescr_get_msg: *const c_char = |d| d.msg.as_ptr();
    rocsparse_argdescr_get_status: rocsparse_status = |d| d.status;
    rocsparse_argdescr_get_pid: i64 = |d| d.pid;
    rocsparse_argdescr_get_tid: i64 = |d| d.tid;
    rocsparse_argdescr_get_index: c_int = |d| d.arg_index;
    rocsparse_argdescr_get_name: *const c_char = |d| d.arg_name.as_ptr();
    rocsparse_argdescr_get_function_line: c_int = |d| d.function_line;
    rocsparse_argdescr_get_function_name: *const c_char = |d| d.function_name.as_ptr();
}

/// `rocsparse_create_csr_descr_SWDEV_453599`: `rocsparse_create_csr_descr` whose row offsets may be null when `nnz`
/// is 0 (as cuSPARSE allows, for hipSPARSE).
///
/// # Safety
/// As `rocsparse_create_csr_descr`.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn rocsparse_create_csr_descr_SWDEV_453599(
    descr: *mut rocsparse_spmat_descr,
    rows: i64,
    cols: i64,
    nnz: i64,
    csr_row_ptr: *mut c_void,
    csr_col_ind: *mut c_void,
    csr_val: *mut c_void,
    row_ptr_type: rocsparse_indextype,
    col_ind_type: rocsparse_indextype,
    idx_base: rocsparse_index_base,
    data_type: rocsparse_datatype,
) -> rocsparse_status {
    call("rocsparse_create_csr_descr_SWDEV_453599", || {
        // SAFETY: the caller's.
        let descr = unsafe { descr.as_mut() };
        crate::gdescr::compressed(
            descr,
            false,
            nnz,
            rows,
            cols,
            nnz,
            csr_row_ptr,
            csr_col_ind,
            csr_val,
            row_ptr_type,
            col_ind_type,
            idx_base,
            data_type,
            false,
        )
        .err()
        .unwrap_or(SUCCESS)
    })
}
