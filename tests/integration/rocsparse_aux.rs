//! zlocm's rocSPARSE auxiliary functions: the handle, matrix descriptors, infos, HYB matrices, the generic API's
//! descriptors with their getters and setters, statuses, errors and the debug switches. The descriptor tests need no
//! device; those on a handle return early, passing, without a CUDA device or cuSPARSE.
#![allow(clippy::macro_metavars_in_unsafe)] // `ok!` wraps the call it checks

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/sparse.rs"]
mod sparse;

use sparse::*;
use std::ffi::{CStr, c_void};
use std::ptr::{null, null_mut};
use zlocm_rocsparse_sys::rocsparse_datatype_::*;
use zlocm_rocsparse_sys::rocsparse_direction_::*;
use zlocm_rocsparse_sys::rocsparse_format_::*;
use zlocm_rocsparse_sys::rocsparse_indextype_::*;
use zlocm_rocsparse_sys::rocsparse_order_::*;

/// Fake device addresses: the descriptors only keep them.
fn p(n: usize) -> *mut c_void {
    (0x1000 * n) as *mut c_void
}

#[test]
fn handle_stream_pointer_mode_and_version() {
    let Some(h) = setup() else { return };
    let mut s = null_mut();
    ok!(rocsparse_get_stream(h, &mut s));
    assert!(s.is_null());
    ok!(rocsparse_set_stream(h, 0x1234 as hipStream_t));
    ok!(rocsparse_get_stream(h, &mut s));
    assert_eq!(s as usize, 0x1234);
    ok!(rocsparse_set_stream(h, null_mut()));
    let mut mode = 7;
    ok!(rocsparse_get_pointer_mode(h, &mut mode));
    assert_eq!(mode, 0);
    ok!(rocsparse_set_pointer_mode(h, 1));
    ok!(rocsparse_get_pointer_mode(h, &mut mode));
    assert_eq!(mode, 1);
    assert_eq!(unsafe { rocsparse_set_pointer_mode(h, 2) }, rocsparse_status_invalid_value);
    let mut v = 0;
    ok!(rocsparse_get_version(h, &mut v));
    assert_eq!(v, 400200);
    let mut rev = [0 as std::ffi::c_char; 64];
    ok!(rocsparse_get_git_rev(h, rev.as_mut_ptr()));
    assert_eq!(unsafe { CStr::from_ptr(rev.as_ptr()) }.to_str().unwrap(), "dabb6df2b9");
    assert_eq!(unsafe { rocsparse_get_version(null_mut(), &mut v) }, rocsparse_status_invalid_handle);
    assert_eq!(unsafe { rocsparse_get_version(h, null_mut()) }, rocsparse_status_invalid_pointer);
    ok!(rocsparse_destroy_handle(h));
    assert_eq!(unsafe { rocsparse_create_handle(null_mut()) }, rocsparse_status_invalid_pointer);
}

#[test]
fn matrix_descriptors() {
    let d = descr(0);
    unsafe {
        assert_eq!(rocsparse_get_mat_index_base(d), 0);
        assert_eq!(rocsparse_get_mat_type(d), 0);
        assert_eq!(rocsparse_get_mat_fill_mode(d), 0);
        assert_eq!(rocsparse_get_mat_diag_type(d), 0);
        assert_eq!(rocsparse_get_mat_storage_mode(d), 0);
        ok!(rocsparse_set_mat_index_base(d, 1));
        ok!(rocsparse_set_mat_type(d, 3));
        ok!(rocsparse_set_mat_fill_mode(d, 1));
        ok!(rocsparse_set_mat_diag_type(d, 1));
        ok!(rocsparse_set_mat_storage_mode(d, 1));
        assert_eq!(rocsparse_set_mat_index_base(d, 2), rocsparse_status_invalid_value);
        assert_eq!(rocsparse_set_mat_type(d, 4), rocsparse_status_invalid_value);
        assert_eq!(rocsparse_set_mat_fill_mode(null_mut(), 0), rocsparse_status_invalid_pointer);
        let e = descr(0);
        ok!(rocsparse_copy_mat_descr(e, d));
        assert_eq!(
            (
                rocsparse_get_mat_index_base(e),
                rocsparse_get_mat_type(e),
                rocsparse_get_mat_fill_mode(e),
                rocsparse_get_mat_diag_type(e),
                rocsparse_get_mat_storage_mode(e)
            ),
            (1, 3, 1, 1, 1)
        );
        assert_eq!(rocsparse_copy_mat_descr(e, e), rocsparse_status_invalid_pointer);
        // A null descriptor reads as the defaults.
        assert_eq!(rocsparse_get_mat_index_base(null_mut()), 0);
        ok!(rocsparse_destroy_mat_descr(d));
        ok!(rocsparse_destroy_mat_descr(e));
        let (mut i, mut j, mut c, mut k, mut hy) = (null_mut(), null_mut(), null_mut(), null_mut(), null_mut());
        ok!(rocsparse_create_mat_info(&mut i));
        ok!(rocsparse_create_mat_info(&mut j));
        ok!(rocsparse_copy_mat_info(j, i));
        assert_eq!(rocsparse_copy_mat_info(i, i), rocsparse_status_invalid_pointer);
        ok!(rocsparse_destroy_mat_info(i));
        ok!(rocsparse_destroy_mat_info(j));
        ok!(rocsparse_create_color_info(&mut c));
        ok!(rocsparse_create_color_info(&mut k));
        ok!(rocsparse_copy_color_info(k, c));
        ok!(rocsparse_destroy_color_info(c));
        ok!(rocsparse_destroy_color_info(k));
        ok!(rocsparse_create_hyb_mat(&mut hy));
        let mut hz = null_mut();
        ok!(rocsparse_create_hyb_mat(&mut hz));
        ok!(rocsparse_copy_hyb_mat(hz, hy));
        ok!(rocsparse_destroy_hyb_mat(hy));
        ok!(rocsparse_destroy_hyb_mat(hz));
        assert_eq!(rocsparse_create_mat_descr(null_mut()), rocsparse_status_invalid_pointer);
    }
}

#[test]
fn sparse_vectors() {
    unsafe {
        let mut v = null_mut();
        ok!(rocsparse_create_spvec_descr(
            &mut v,
            10,
            3,
            p(1),
            p(2),
            rocsparse_indextype_i64,
            1,
            rocsparse_datatype_f64_r
        ));
        let (mut size, mut nnz, mut idx, mut val, mut it, mut base, mut dt) = (0, 0, null_mut(), null_mut(), 0, 0, 0);
        ok!(rocsparse_spvec_get(v, &mut size, &mut nnz, &mut idx, &mut val, &mut it, &mut base, &mut dt));
        assert_eq!((size, nnz, idx, val, it, base, dt), (10, 3, p(1), p(2), 3, 1, rocsparse_datatype_f64_r));
        ok!(rocsparse_spvec_set_values(v, p(5)));
        let mut cv = null();
        ok!(rocsparse_const_spvec_get_values(v, &mut cv));
        assert_eq!(cv, p(5) as *const c_void);
        ok!(rocsparse_spvec_get_values(v, &mut val));
        assert_eq!(val, p(5));
        ok!(rocsparse_spvec_get_index_base(v, &mut base));
        assert_eq!(base, 1);
        ok!(rocsparse_destroy_spvec_descr(v));
        let mut c = null();
        ok!(rocsparse_create_const_spvec_descr(&mut c, 4, 0, null(), null(), 2, 0, rocsparse_datatype_f32_c));
        let (mut ci, mut cvv) = (null(), null());
        ok!(rocsparse_const_spvec_get(c, &mut size, &mut nnz, &mut ci, &mut cvv, &mut it, &mut base, &mut dt));
        assert_eq!((size, nnz, it, dt), (4, 0, 2, rocsparse_datatype_f32_c));
        ok!(rocsparse_destroy_spvec_descr(c));
        let mut w = null_mut();
        assert_eq!(rocsparse_create_spvec_descr(&mut w, 2, 3, p(1), p(2), 2, 0, 151), rocsparse_status_invalid_size);
        assert_eq!(
            rocsparse_create_spvec_descr(&mut w, 4, 3, null_mut(), p(2), 2, 0, 151),
            rocsparse_status_invalid_pointer
        );
        assert_eq!(rocsparse_create_spvec_descr(&mut w, 4, 3, p(1), p(2), 9, 0, 151), rocsparse_status_invalid_value);
        assert_eq!(rocsparse_create_spvec_descr(&mut w, 4, 3, p(1), p(2), 2, 0, 153), rocsparse_status_invalid_value);
    }
}

#[test]
fn sparse_matrices_of_each_format() {
    unsafe {
        let (mut rows, mut cols, mut nnz) = (0i64, 0i64, 0i64);
        let (mut a, mut b, mut c) = (null_mut(), null_mut(), null_mut());
        let (mut t1, mut t2, mut base, mut dt) = (0, 0, 0, 0);
        let mut format = 99;

        let mut m = null_mut();
        ok!(rocsparse_create_csr_descr(&mut m, 5, 6, 7, p(1), p(2), p(3), 3, 2, 1, rocsparse_datatype_f32_r));
        ok!(rocsparse_csr_get(
            m, &mut rows, &mut cols, &mut nnz, &mut a, &mut b, &mut c, &mut t1, &mut t2, &mut base, &mut dt
        ));
        assert_eq!((rows, cols, nnz, a, b, c, t1, t2, base, dt), (5, 6, 7, p(1), p(2), p(3), 3, 2, 1, 151));
        ok!(rocsparse_spmat_get_format(m, &mut format));
        assert_eq!(format, rocsparse_format_csr);
        ok!(rocsparse_csr_set_pointers(m, p(4), p(5), p(6)));
        ok!(rocsparse_spmat_get_values(m, &mut c));
        assert_eq!(c, p(6));
        ok!(rocsparse_spmat_set_values(m, p(7)));
        let mut cv = null();
        ok!(rocsparse_const_spmat_get_values(m, &mut cv));
        assert_eq!(cv, p(7) as *const c_void);
        ok!(rocsparse_spmat_get_size(m, &mut rows, &mut cols, &mut nnz));
        assert_eq!((rows, cols, nnz), (5, 6, 7));
        ok!(rocsparse_spmat_set_nnz(m, 9));
        ok!(rocsparse_spmat_get_nnz(m, &mut nnz));
        assert_eq!(nnz, 9);
        ok!(rocsparse_spmat_get_index_base(m, &mut base));
        assert_eq!(base, 1);
        let mut bc = 0;
        ok!(rocsparse_spmat_get_strided_batch(m, &mut bc));
        assert_eq!(bc, 1);
        ok!(rocsparse_csr_set_strided_batch(m, 3, 6, 9));
        ok!(rocsparse_spmat_get_strided_batch(m, &mut bc));
        assert_eq!(bc, 3);
        ok!(rocsparse_spmat_set_strided_batch(m, 2));
        assert_eq!(rocsparse_spmat_set_strided_batch(m, 0), rocsparse_status_invalid_value);
        assert_eq!(rocsparse_csr_set_strided_batch(m, 1, -1, 0), rocsparse_status_invalid_value);
        let (mut fill, one) = (0u32, 1u32);
        ok!(rocsparse_spmat_set_attribute(m, 0, &one as *const u32 as *const c_void, 4));
        ok!(rocsparse_spmat_get_attribute(m, 0, &mut fill as *mut u32 as *mut c_void, 4));
        assert_eq!(fill, 1);
        assert_eq!(
            rocsparse_spmat_get_attribute(m, 0, &mut fill as *mut u32 as *mut c_void, 8),
            rocsparse_status_invalid_size
        );
        assert_eq!(
            rocsparse_spmat_get_attribute(m, 4, &mut fill as *mut u32 as *mut c_void, 4),
            rocsparse_status_invalid_value
        );
        let (mut cp, mut ci, mut cvv) = (null(), null(), null());
        ok!(rocsparse_const_csr_get(
            m, &mut rows, &mut cols, &mut nnz, &mut cp, &mut ci, &mut cvv, &mut t1, &mut t2, &mut base, &mut dt
        ));
        assert_eq!((cp, ci, cvv), (p(4) as *const c_void, p(5) as *const c_void, p(7) as *const c_void));
        // A getter of another format refuses.
        assert_eq!(
            rocsparse_coo_get(m, &mut rows, &mut cols, &mut nnz, &mut a, &mut b, &mut c, &mut t1, &mut base, &mut dt),
            rocsparse_status_invalid_value
        );
        ok!(rocsparse_destroy_spmat_descr(m));
        assert_eq!(
            rocsparse_create_csr_descr(&mut m, 2, 2, 5, p(1), p(2), p(3), 2, 2, 0, 151),
            rocsparse_status_invalid_size
        );
        assert_eq!(
            rocsparse_create_csr_descr(&mut m, 2, 2, 1, null_mut(), p(2), p(3), 2, 2, 0, 151),
            rocsparse_status_invalid_pointer
        );

        let mut cm = null();
        ok!(rocsparse_create_const_csc_descr(&mut cm, 5, 6, 7, p(1), p(2), p(3), 2, 3, 0, rocsparse_datatype_f64_c));
        ok!(rocsparse_const_csc_get(
            cm, &mut rows, &mut cols, &mut nnz, &mut cp, &mut ci, &mut cvv, &mut t1, &mut t2, &mut base, &mut dt
        ));
        assert_eq!(
            (rows, cols, nnz, cp, ci, t1, t2, dt),
            (5, 6, 7, p(1) as *const c_void, p(2) as *const c_void, 2, 3, 155)
        );
        ok!(rocsparse_spmat_get_format(cm, &mut format));
        assert_eq!(format, rocsparse_format_csc);
        ok!(rocsparse_destroy_spmat_descr(cm));

        ok!(rocsparse_create_csc_descr(&mut m, 5, 6, 7, p(1), p(2), p(3), 2, 2, 0, 151));
        ok!(rocsparse_csc_set_pointers(m, p(8), p(9), p(10)));
        ok!(rocsparse_csc_get(
            m, &mut rows, &mut cols, &mut nnz, &mut a, &mut b, &mut c, &mut t1, &mut t2, &mut base, &mut dt
        ));
        assert_eq!((a, b, c), (p(8), p(9), p(10)));
        ok!(rocsparse_csc_set_strided_batch(m, 2, 7, 7));
        ok!(rocsparse_destroy_spmat_descr(m));

        ok!(rocsparse_create_coo_descr(&mut m, 5, 6, 7, p(1), p(2), p(3), 2, 0, 152));
        ok!(rocsparse_coo_get(m, &mut rows, &mut cols, &mut nnz, &mut a, &mut b, &mut c, &mut t1, &mut base, &mut dt));
        assert_eq!((rows, cols, nnz, a, b, c, t1, dt), (5, 6, 7, p(1), p(2), p(3), 2, 152));
        ok!(rocsparse_coo_set_pointers(m, p(4), p(5), p(6)));
        ok!(rocsparse_const_coo_get(
            m, &mut rows, &mut cols, &mut nnz, &mut cp, &mut ci, &mut cvv, &mut t1, &mut base, &mut dt
        ));
        assert_eq!((cp, ci, cvv), (p(4) as *const c_void, p(5) as *const c_void, p(6) as *const c_void));
        ok!(rocsparse_coo_set_strided_batch(m, 2, 7));
        ok!(rocsparse_destroy_spmat_descr(m));
        ok!(rocsparse_create_const_coo_descr(&mut cm, 5, 6, 7, p(1), p(2), p(3), 2, 0, 152));
        ok!(rocsparse_destroy_spmat_descr(cm));

        ok!(rocsparse_create_coo_aos_descr(&mut m, 5, 6, 7, p(1), p(3), 3, 1, 151));
        ok!(rocsparse_coo_aos_get(m, &mut rows, &mut cols, &mut nnz, &mut a, &mut c, &mut t1, &mut base, &mut dt));
        assert_eq!((rows, nnz, a, c, t1, base), (5, 7, p(1), p(3), 3, 1));
        ok!(rocsparse_coo_aos_set_pointers(m, p(2), p(4)));
        ok!(rocsparse_const_coo_aos_get(
            m, &mut rows, &mut cols, &mut nnz, &mut ci, &mut cvv, &mut t1, &mut base, &mut dt
        ));
        assert_eq!((ci, cvv), (p(2) as *const c_void, p(4) as *const c_void));
        ok!(rocsparse_destroy_spmat_descr(m));

        let mut w = 0;
        ok!(rocsparse_create_ell_descr(&mut m, 5, 6, p(1), p(2), 3, 2, 0, 151));
        ok!(rocsparse_ell_get(m, &mut rows, &mut cols, &mut a, &mut c, &mut w, &mut t1, &mut base, &mut dt));
        assert_eq!((rows, cols, a, c, w), (5, 6, p(1), p(2), 3));
        ok!(rocsparse_spmat_get_nnz(m, &mut nnz));
        assert_eq!(nnz, 15);
        assert_eq!(rocsparse_spmat_set_nnz(m, 3), rocsparse_status_invalid_value);
        ok!(rocsparse_ell_set_pointers(m, p(3), p(4)));
        ok!(rocsparse_const_ell_get(m, &mut rows, &mut cols, &mut ci, &mut cvv, &mut w, &mut t1, &mut base, &mut dt));
        assert_eq!((ci, cvv), (p(3) as *const c_void, p(4) as *const c_void));
        ok!(rocsparse_destroy_spmat_descr(m));
        assert_eq!(rocsparse_create_ell_descr(&mut m, 5, 2, p(1), p(2), 3, 2, 0, 151), rocsparse_status_invalid_size);

        let (mut dir, mut dim, mut ec) = (0, 0, 0);
        ok!(rocsparse_create_bell_descr(&mut m, 6, 6, rocsparse_direction_column, 2, 4, p(1), p(2), 2, 0, 151));
        ok!(rocsparse_bell_get(
            m, &mut rows, &mut cols, &mut dir, &mut dim, &mut ec, &mut a, &mut c, &mut t1, &mut base, &mut dt
        ));
        assert_eq!((rows, cols, dir, dim, ec, a, c), (6, 6, 1, 2, 4, p(1), p(2)));
        ok!(rocsparse_const_bell_get(
            m, &mut rows, &mut cols, &mut dir, &mut dim, &mut ec, &mut ci, &mut cvv, &mut t1, &mut base, &mut dt
        ));
        ok!(rocsparse_destroy_spmat_descr(m));
        ok!(rocsparse_create_const_bell_descr(&mut cm, 6, 6, 0, 2, 4, p(1), p(2), 2, 0, 151));
        ok!(rocsparse_destroy_spmat_descr(cm));
        assert_eq!(
            rocsparse_create_bell_descr(&mut m, 6, 6, 0, 0, 4, p(1), p(2), 2, 0, 151),
            rocsparse_status_invalid_size
        );

        let (mut ss, mut cs) = (0, 0);
        ok!(rocsparse_create_sell_descr(&mut m, 6, 6, 8, 2, 12, p(1), p(2), p(3), 2, 3, 0, 151));
        ok!(rocsparse_sell_get(
            m, &mut rows, &mut cols, &mut nnz, &mut ss, &mut cs, &mut a, &mut b, &mut c, &mut t1, &mut t2, &mut base,
            &mut dt
        ));
        assert_eq!((rows, nnz, ss, cs, a, b, c, t1, t2), (6, 8, 2, 12, p(1), p(2), p(3), 2, 3));
        ok!(rocsparse_const_sell_get(
            m, &mut rows, &mut cols, &mut nnz, &mut ss, &mut cs, &mut cp, &mut ci, &mut cvv, &mut t1, &mut t2,
            &mut base, &mut dt
        ));
        ok!(rocsparse_destroy_spmat_descr(m));
        ok!(rocsparse_create_const_sell_descr(&mut cm, 6, 6, 8, 2, 12, p(1), p(2), p(3), 2, 2, 0, 151));
        ok!(rocsparse_destroy_spmat_descr(cm));

        ok!(rocsparse_create_bsr_descr(&mut m, 3, 4, 5, rocsparse_direction_row, 2, p(1), p(2), p(3), 3, 2, 1, 154));
        ok!(rocsparse_bsr_get(
            m, &mut rows, &mut cols, &mut nnz, &mut dir, &mut dim, &mut a, &mut b, &mut c, &mut t1, &mut t2, &mut base,
            &mut dt
        ));
        assert_eq!(
            (rows, cols, nnz, dir, dim, a, b, c, t1, t2, base, dt),
            (3, 4, 5, 0, 2, p(1), p(2), p(3), 3, 2, 1, 154)
        );
        ok!(rocsparse_bsr_set_pointers(m, p(4), p(5), p(6)));
        ok!(rocsparse_const_bsr_get(
            m, &mut rows, &mut cols, &mut nnz, &mut dir, &mut dim, &mut cp, &mut ci, &mut cvv, &mut t1, &mut t2,
            &mut base, &mut dt
        ));
        assert_eq!((cp, ci, cvv), (p(4) as *const c_void, p(5) as *const c_void, p(6) as *const c_void));
        ok!(rocsparse_destroy_spmat_descr(m));
    }
}

#[test]
fn dense_vectors_and_matrices() {
    unsafe {
        let mut v = null_mut();
        ok!(rocsparse_create_dnvec_descr(&mut v, 9, p(1), rocsparse_datatype_f64_r));
        let (mut size, mut vals, mut dt) = (0, null_mut(), 0);
        ok!(rocsparse_dnvec_get(v, &mut size, &mut vals, &mut dt));
        assert_eq!((size, vals, dt), (9, p(1), 152));
        ok!(rocsparse_dnvec_set_values(v, p(2)));
        ok!(rocsparse_dnvec_get_values(v, &mut vals));
        assert_eq!(vals, p(2));
        let mut cv = null();
        ok!(rocsparse_const_dnvec_get_values(v, &mut cv));
        ok!(rocsparse_const_dnvec_get(v, &mut size, &mut cv, &mut dt));
        assert_eq!(cv, p(2) as *const c_void);
        ok!(rocsparse_destroy_dnvec_descr(v));
        let mut c = null();
        ok!(rocsparse_create_const_dnvec_descr(&mut c, 0, null(), 151));
        ok!(rocsparse_destroy_dnvec_descr(c));
        assert_eq!(rocsparse_create_dnvec_descr(&mut v, 3, null_mut(), 151), rocsparse_status_invalid_pointer);

        let mut m = null_mut();
        ok!(rocsparse_create_dnmat_descr(&mut m, 4, 3, 5, p(1), 151, rocsparse_order_column));
        let (mut r, mut cc, mut ld, mut order) = (0, 0, 0, 0);
        ok!(rocsparse_dnmat_get(m, &mut r, &mut cc, &mut ld, &mut vals, &mut dt, &mut order));
        assert_eq!((r, cc, ld, vals, dt, order), (4, 3, 5, p(1), 151, 1));
        ok!(rocsparse_dnmat_set_values(m, p(3)));
        ok!(rocsparse_dnmat_get_values(m, &mut vals));
        assert_eq!(vals, p(3));
        ok!(rocsparse_const_dnmat_get_values(m, &mut cv));
        ok!(rocsparse_const_dnmat_get(m, &mut r, &mut cc, &mut ld, &mut cv, &mut dt, &mut order));
        let (mut bc, mut bs) = (0, 0);
        ok!(rocsparse_dnmat_get_strided_batch(m, &mut bc, &mut bs));
        assert_eq!((bc, bs), (1, 0));
        ok!(rocsparse_dnmat_set_strided_batch(m, 3, 20));
        ok!(rocsparse_dnmat_get_strided_batch(m, &mut bc, &mut bs));
        assert_eq!((bc, bs), (3, 20));
        assert_eq!(rocsparse_dnmat_set_strided_batch(m, 0, 20), rocsparse_status_invalid_value);
        ok!(rocsparse_destroy_dnmat_descr(m));
        let mut cm = null();
        ok!(rocsparse_create_const_dnmat_descr(&mut cm, 4, 3, 3, p(1), 151, rocsparse_order_row));
        ok!(rocsparse_destroy_dnmat_descr(cm));
        assert_eq!(
            rocsparse_create_dnmat_descr(&mut m, 4, 3, 3, p(1), 151, rocsparse_order_column),
            rocsparse_status_invalid_size
        );
        assert_eq!(
            rocsparse_create_dnmat_descr(&mut m, 4, 3, 2, p(1), 151, rocsparse_order_row),
            rocsparse_status_invalid_size
        );
    }
}

#[test]
fn statuses_errors_and_debug_switches() {
    unsafe {
        let name = |s| CStr::from_ptr(rocsparse_get_status_name(s)).to_str().unwrap();
        let text = |s| CStr::from_ptr(rocsparse_get_status_description(s)).to_str().unwrap();
        assert_eq!(name(rocsparse_status_success), "rocsparse_status_success");
        assert_eq!(name(rocsparse_status_requires_sorted_storage), "rocsparse_status_requires_sorted_storage");
        assert_eq!(name(99), "Unrecognized status code");
        assert_eq!(text(rocsparse_status_not_implemented), "function is not implemented");
        assert_eq!(text(rocsparse_status_zero_pivot), "encountered zero pivot");
        assert!(rocsparse_error_get_message(null_mut()).is_null());
        ok!(rocsparse_destroy_error(null_mut()));

        // Each switch, then the ones that turn on others.
        type Pair = (unsafe extern "C" fn(), unsafe extern "C" fn(), unsafe extern "C" fn() -> i32);
        let pairs: [Pair; 6] = [
            (
                rocsparse_enable_debug_kernel_launch,
                rocsparse_disable_debug_kernel_launch,
                rocsparse_state_debug_kernel_launch,
            ),
            (
                rocsparse_enable_debug_arguments_verbose,
                rocsparse_disable_debug_arguments_verbose,
                rocsparse_state_debug_arguments_verbose,
            ),
            (
                rocsparse_enable_debug_force_host_assert,
                rocsparse_disable_debug_force_host_assert,
                rocsparse_state_debug_force_host_assert,
            ),
            (rocsparse_enable_debug_verbose, rocsparse_disable_debug_verbose, rocsparse_state_debug_verbose),
            (rocsparse_enable_debug_arguments, rocsparse_disable_debug_arguments, rocsparse_state_debug_arguments),
            (rocsparse_enable_roctx, rocsparse_disable_roctx, rocsparse_state_roctx),
        ];
        for (on, off, state) in pairs {
            on();
            assert_eq!(state(), 1);
            off();
            assert_eq!(state(), 0);
        }
        rocsparse_enable_debug();
        assert_eq!(
            (rocsparse_state_debug(), rocsparse_state_debug_verbose(), rocsparse_state_debug_arguments()),
            (1, 1, 1)
        );
        assert_eq!(rocsparse_state_debug_arguments_verbose(), 1);
        rocsparse_enable_debug_warnings();
        rocsparse_disable_debug();
        assert_eq!(
            (rocsparse_state_debug(), rocsparse_state_debug_verbose(), rocsparse_state_debug_arguments()),
            (0, 0, 0)
        );
        rocsparse_disable_debug_warnings();
    }
}

unsafe extern "C" {
    fn rocsparse_argdescr_create(argdescr: *mut *mut c_void) -> rocsparse_status;
    fn rocsparse_argdescr_free(argdescr: *mut c_void) -> rocsparse_status;
    fn rocsparse_argdescr_get_msg(argdescr: *const c_void, res: *mut *const std::ffi::c_char) -> rocsparse_status;
    fn rocsparse_argdescr_get_status(argdescr: *const c_void, res: *mut rocsparse_status) -> rocsparse_status;
    fn rocsparse_argdescr_get_tid(argdescr: *const c_void, res: *mut i64) -> rocsparse_status;
    fn rocsparse_argdescr_get_pid(argdescr: *const c_void, res: *mut i64) -> rocsparse_status;
    fn rocsparse_argdescr_get_index(argdescr: *const c_void, res: *mut i32) -> rocsparse_status;
    fn rocsparse_argdescr_get_name(argdescr: *const c_void, res: *mut *const std::ffi::c_char) -> rocsparse_status;
    fn rocsparse_argdescr_get_function_line(argdescr: *const c_void, res: *mut i32) -> rocsparse_status;
    fn rocsparse_argdescr_get_function_name(
        argdescr: *const c_void,
        res: *mut *const std::ffi::c_char,
    ) -> rocsparse_status;
    #[allow(clippy::too_many_arguments)]
    fn rocsparse_create_csr_descr_SWDEV_453599(
        descr: *mut rocsparse_spmat_descr,
        rows: i64,
        cols: i64,
        nnz: i64,
        row_ptr: *mut c_void,
        col_ind: *mut c_void,
        val: *mut c_void,
        row_ptr_type: u32,
        col_ind_type: u32,
        idx_base: u32,
        data_type: u32,
    ) -> rocsparse_status;
}

#[test]
fn undeclared_exports() {
    unsafe {
        let mut a = null_mut();
        ok!(rocsparse_argdescr_create(&mut a));
        let mut b = null_mut();
        ok!(rocsparse_argdescr_create(&mut b));
        assert_eq!(a, b);
        let (mut msg, mut st, mut tid, mut pid, mut idx, mut line) = (null(), 9, 9, 9, 9, 9);
        ok!(rocsparse_argdescr_get_msg(a, &mut msg));
        assert_eq!(CStr::from_ptr(msg).to_bytes(), b"");
        ok!(rocsparse_argdescr_get_status(a, &mut st));
        ok!(rocsparse_argdescr_get_tid(a, &mut tid));
        ok!(rocsparse_argdescr_get_pid(a, &mut pid));
        ok!(rocsparse_argdescr_get_index(a, &mut idx));
        ok!(rocsparse_argdescr_get_function_line(a, &mut line));
        ok!(rocsparse_argdescr_get_name(a, &mut msg));
        ok!(rocsparse_argdescr_get_function_name(a, &mut msg));
        assert_eq!((st, tid, pid, idx, line), (0, 0, 0, 0, 0));
        assert_eq!(rocsparse_argdescr_get_tid(null(), &mut tid), rocsparse_status_invalid_pointer);
        ok!(rocsparse_argdescr_free(a));

        // hipSPARSE's CSR constructor takes null arrays for an empty matrix; rocSPARSE's own needs the offsets.
        let mut m = null_mut();
        ok!(rocsparse_create_csr_descr_SWDEV_453599(&mut m, 4, 4, 0, null_mut(), null_mut(), null_mut(), 2, 2, 0, 151));
        let mut format = 9;
        ok!(rocsparse_spmat_get_format(m, &mut format));
        assert_eq!(format, rocsparse_format_csr);
        ok!(rocsparse_destroy_spmat_descr(m));
        assert_eq!(
            rocsparse_create_csr_descr(&mut m, 4, 4, 0, null_mut(), null_mut(), null_mut(), 2, 2, 0, 151),
            rocsparse_status_invalid_pointer
        );
        assert_eq!(
            rocsparse_create_csr_descr_SWDEV_453599(&mut m, 4, 4, 1, null_mut(), p(1), p(2), 2, 2, 0, 151),
            rocsparse_status_invalid_pointer
        );
    }
}
