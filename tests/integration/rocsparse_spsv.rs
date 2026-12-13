//! zlocm's rocSPARSE generic triangular solves (spsv, spsm, sptrsv, sptrsm and their descriptors) bit for bit
//! against a CPU emulation of rocSPARSE 7.2.4's arithmetic (`prec`), spitsv against dense solves, over CSR and COO
//! matrices with 32- and 64-bit indices (CSC and ELL, and CSR with 32-bit offsets and 64-bit indices, refused as
//! rocSPARSE does). Each test fails when there is no CUDA device.
#![allow(clippy::macro_metavars_in_unsafe)] // `ok!` wraps the call it checks
#![allow(non_upper_case_globals)] // rocSPARSE's format constants in patterns

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/prec.rs"]
mod prec;
#[path = "common/sparse.rs"]
mod sparse;

use prec::*;
use sparse::*;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use zlocm_rocsparse_sys::rocsparse_format_::*;
use zlocm_rocsparse_sys::rocsparse_indextype_::*;

fn dtype<T: V>() -> rocsparse_datatype {
    use rocsparse_datatype_::*;
    match T::C {
        's' => rocsparse_datatype_f32_r,
        'd' => rocsparse_datatype_f64_r,
        'c' => rocsparse_datatype_f32_c,
        _ => rocsparse_datatype_f64_c,
    }
}

/// rocSPARSE's csrsv on the CPU (`prec::csrsv_rocsparse`) in T's precision.
fn csrsv_amd<T: V>(a: &Csr<T>, upper: bool, unit: bool, op: u32, alpha: T, x: &[T]) -> Vec<T> {
    match T::C {
        's' | 'c' => csrsv_rocsparse::<f32, T>(a, upper, unit, op, alpha, x, 1).0,
        _ => csrsv_rocsparse::<f64, T>(a, upper, unit, op, alpha, x, 1).0,
    }
}

/// rocSPARSE's spsm on the CPU: op(B) (unconjugated) brought into a row-major m x nrhs matrix as spsm brings it,
/// then csrsm in row order (`prec::csrsm_rocsparse` with B read row by row), as a row-major matrix.
#[allow(clippy::too_many_arguments)] // the solve's and B's parameters
fn spsm_amd<T: V>(
    a: &Csr<T>,
    upper: bool,
    unit: bool,
    ta: u32,
    tb: u32,
    alpha: T,
    b: &[T],
    b_rows: usize,
    b_cols: usize,
    ld: usize,
    row: bool,
) -> Vec<T> {
    let x = op_dense(b, b_rows, b_cols, ld, row, if tb == OP_N { OP_N } else { OP_T });
    let nrhs = x.len() / a.m;
    let tb = if tb == OP_N { OP_T } else { tb };
    match T::C {
        's' | 'c' => csrsm_rocsparse::<f32, T>(a, upper, unit, ta, tb, nrhs, alpha, &x, nrhs).0,
        _ => csrsm_rocsparse::<f64, T>(a, upper, unit, ta, tb, nrhs, alpha, &x, nrhs).0,
    }
}

fn ops<T: V>() -> Vec<u32> {
    if T::COMPLEX { vec![OP_N, OP_T, OP_C] } else { vec![OP_N, OP_T] }
}

/// Device memory of a matrix descriptor, freed with it.
struct Mat {
    d: rocsparse_spmat_descr,
    mem: Vec<*mut c_void>,
}

impl Drop for Mat {
    fn drop(&mut self) {
        unsafe { rocsparse_destroy_spmat_descr(self.d) };
        for &p in &self.mem {
            get(p as *mut u8, 0);
        }
    }
}

fn idx(v: &[i32], wide: bool) -> *mut c_void {
    if wide { dev(&v.iter().map(|&i| i as i64).collect::<Vec<_>>()) as *mut c_void } else { dev(v) as *mut c_void }
}

/// `a` as a generic matrix of `format` with 64-bit indices for `wide`, base, fill mode and diagonal type.
fn mat<T: V>(a: &Csr<T>, format: u32, wide: bool, base: u32, upper: bool, unit: bool) -> Mat {
    mat_with(a, format, (wide, wide), base, upper, unit)
}

/// [`mat`] with 64-bit row and column indices (CSR: offsets and indices; CSC: indices and offsets) for `wide`.
fn mat_with<T: V>(a: &Csr<T>, format: u32, wide: (bool, bool), base: u32, upper: bool, unit: bool) -> Mat {
    let ty = |w| if w { rocsparse_indextype_i64 } else { rocsparse_indextype_i32 };
    let (rt, ct) = (ty(wide.0), ty(wide.1));
    let (it, wide) = (ct, wide.1);
    let (n, nnz) = (a.m as i64, a.nnz() as i64);
    let mut d = null_mut();
    let mem = match format {
        rocsparse_format_csr => {
            let (p, i) = a.based(base as i32);
            let mem = vec![idx(&p, rt == rocsparse_indextype_i64), idx(&i, wide), dev(&a.val) as *mut c_void];
            ok!(rocsparse_create_csr_descr(&mut d, n, n, nnz, mem[0], mem[1], mem[2], rt, ct, base, dtype::<T>()));
            mem
        }
        rocsparse_format_ell => {
            // Entry p of row i at p * m + i, rows padded with column -1.
            let w = (0..a.m).map(|r| (a.ptr[r + 1] - a.ptr[r]) as usize).max().unwrap_or(0);
            let (mut ci, mut cv) = (vec![-1i32; a.m * w], vec![T::zero(); a.m * w]);
            for r in 0..a.m {
                for (p, k) in (a.ptr[r] as usize..a.ptr[r + 1] as usize).enumerate() {
                    (ci[p * a.m + r], cv[p * a.m + r]) = (a.ind[k] + base as i32, a.val[k]);
                }
            }
            let mem = vec![idx(&ci, wide), dev(&cv) as *mut c_void];
            ok!(rocsparse_create_ell_descr(&mut d, n, n, mem[0], mem[1], w as i64, it, base, dtype::<T>()));
            mem
        }
        rocsparse_format_csc => {
            // The CSC arrays of A are the CSR arrays of its transpose, stored zeros kept.
            let mut at = Csr { m: a.m, n: a.m, ptr: vec![0; a.m + 1], ind: vec![], val: vec![] };
            for j in 0..a.m {
                for r in 0..a.m {
                    if let Some(k) = (a.ptr[r] as usize..a.ptr[r + 1] as usize).find(|&k| a.ind[k] == j as i32) {
                        at.ind.push(r as i32);
                        at.val.push(a.val[k]);
                    }
                }
                at.ptr[j + 1] = at.ind.len() as i32;
            }
            let (p, i) = at.based(base as i32);
            let mem = vec![idx(&p, wide), idx(&i, rt == rocsparse_indextype_i64), dev(&at.val) as *mut c_void];
            ok!(rocsparse_create_csc_descr(&mut d, n, n, nnz, mem[0], mem[1], mem[2], ct, rt, base, dtype::<T>()));
            mem
        }
        _ => {
            let rows: Vec<i32> =
                (0..a.m).flat_map(|r| (a.ptr[r]..a.ptr[r + 1]).map(move |_| r as i32 + base as i32)).collect();
            let (_, i) = a.based(base as i32);
            let mem = vec![idx(&rows, wide), idx(&i, wide), dev(&a.val) as *mut c_void];
            ok!(rocsparse_create_coo_descr(&mut d, n, n, nnz, mem[0], mem[1], mem[2], it, base, dtype::<T>()));
            mem
        }
    };
    let (fill, diag) = (upper as u32, unit as u32);
    let sz = size_of::<u32>();
    ok!(rocsparse_spmat_set_attribute(
        d,
        rocsparse_spmat_attribute_::rocsparse_spmat_fill_mode,
        &fill as *const u32 as _,
        sz
    ));
    ok!(rocsparse_spmat_set_attribute(
        d,
        rocsparse_spmat_attribute_::rocsparse_spmat_diag_type,
        &diag as *const u32 as _,
        sz
    ));
    Mat { d, mem }
}

fn vec_descr<T: V>(p: *mut T, n: usize) -> rocsparse_dnvec_descr {
    let mut d = null_mut();
    ok!(rocsparse_create_dnvec_descr(&mut d, n as i64, p as *mut c_void, dtype::<T>()));
    d
}

fn mat_descr<T: V>(p: *mut T, rows: usize, cols: usize, ld: usize, row_major: bool) -> rocsparse_dnmat_descr {
    let mut d = null_mut();
    let order =
        if row_major { rocsparse_order_::rocsparse_order_row } else { rocsparse_order_::rocsparse_order_column };
    ok!(rocsparse_create_dnmat_descr(
        &mut d,
        rows as i64,
        cols as i64,
        ld as i64,
        p as *mut c_void,
        dtype::<T>(),
        order
    ));
    d
}

const SPSV_BUF: u32 = rocsparse_spsv_stage_::rocsparse_spsv_stage_buffer_size;
const SPSV_PRE: u32 = rocsparse_spsv_stage_::rocsparse_spsv_stage_preprocess;
const SPSV_RUN: u32 = rocsparse_spsv_stage_::rocsparse_spsv_stage_compute;

fn spsv<T: V>() {
    let Some(h) = setup() else { return };
    let n = 40;
    let a = Csr::<T>::random(n, n, 0.1, true, 81);
    let mut r = Rng::new(82);
    let x: Vec<T> = r.values(n);
    let alpha: T = r.value();
    let cases = [
        (rocsparse_format_csr, (false, false)),
        (rocsparse_format_csr, (true, false)),
        (rocsparse_format_csr, (true, true)),
        (rocsparse_format_coo, (false, false)),
        (rocsparse_format_coo, (true, true)),
        (rocsparse_format_csr, (false, true)),
        (rocsparse_format_csc, (false, false)),
        (rocsparse_format_csc, (true, false)),
        (rocsparse_format_csc, (true, true)),
        (rocsparse_format_ell, (false, false)),
        (rocsparse_format_ell, (true, true)),
    ];
    for (format, wide) in cases {
        for base in [0u32, 1] {
            for trans in ops::<T>() {
                // rocSPARSE solves no CSC or ELL matrix (rocsparse_spsv.cpp:282-289 of ROCm 7.2.4), nor a CSR one with
                // 32-bit offsets and 64-bit indices (rocsparse_csrsv_buffer_size.cpp:56-82: an invalid precision
                // configuration).
                if format == rocsparse_format_csc || format == rocsparse_format_ell || wide == (false, true) {
                    let m = mat_with(&a, format, wide, base, false, false);
                    let (dx, dy) = (dev(&x), dev(&vec![T::zero(); n]));
                    let (vx, vy) = (vec_descr(dx, n), vec_descr(dy, n));
                    let al = &alpha as *const T as *const c_void;
                    let mut size = 0usize;
                    let s = unsafe {
                        rocsparse_spsv(h, trans, al, m.d, vx, vy, dtype::<T>(), 0, SPSV_BUF, &mut size, null_mut())
                    };
                    let want = if format == rocsparse_format_csr {
                        rocsparse_status_invalid_value
                    } else {
                        rocsparse_status_not_implemented
                    };
                    assert_eq!(s, want, "spsv format {format} trans {trans}");
                    unsafe { (rocsparse_destroy_dnvec_descr(vx), rocsparse_destroy_dnvec_descr(vy)) };
                    get(dx, 0);
                    get(dy, 0);
                    continue;
                }
                for (upper, unit) in [(false, false), (true, true)] {
                    let m = mat_with(&a, format, wide, base, upper, unit);
                    let (dx, dy) = (dev(&x), dev(&vec![T::zero(); n]));
                    let (vx, vy) = (vec_descr(dx, n), vec_descr(dy, n));
                    let dt = dtype::<T>();
                    let al = &alpha as *const T as *const c_void;
                    let mut size = 0usize;
                    ok!(rocsparse_spsv(h, trans, al, m.d, vx, vy, dt, 0, SPSV_BUF, &mut size, null_mut()));
                    let buf = dev(&vec![0u8; size]) as *mut c_void;
                    ok!(rocsparse_spsv(h, trans, al, m.d, vx, vy, dt, 0, SPSV_PRE, null_mut(), buf));
                    ok!(rocsparse_spsv(h, trans, al, m.d, vx, vy, dt, 0, SPSV_RUN, null_mut(), buf));
                    let want = csrsv_amd(&a, upper, unit, trans, alpha, &x);
                    let what = format!("spsv format {format} wide {wide:?} base {base} trans {trans} upper {upper}");
                    same(&get(dy, n), &want, &what);
                    unsafe { (rocsparse_destroy_dnvec_descr(vx), rocsparse_destroy_dnvec_descr(vy)) };
                    get(dx, 0);
                    get(buf as *mut u8, 0);
                }
            }
        }
    }
    // Device pointer mode.
    let m = mat(&a, rocsparse_format_csr, true, 0, false, false);
    let (dx, dy, da) = (dev(&x), dev(&vec![T::zero(); n]), dev(&[alpha]));
    let (vx, vy) = (vec_descr(dx, n), vec_descr(dy, n));
    let mut size = 0usize;
    ok!(rocsparse_spsv(h, OP_N, da as _, m.d, vx, vy, dtype::<T>(), 0, SPSV_BUF, &mut size, null_mut()));
    let buf = dev(&vec![0u8; size]) as *mut c_void;
    pointer_mode(h, DEVICE);
    ok!(rocsparse_spsv(h, OP_N, da as _, m.d, vx, vy, dtype::<T>(), 0, SPSV_PRE, null_mut(), buf));
    ok!(rocsparse_spsv(h, OP_N, da as _, m.d, vx, vy, dtype::<T>(), 0, SPSV_RUN, null_mut(), buf));
    pointer_mode(h, HOST);
    same(&get(dy, n), &csrsv_amd(&a, false, false, OP_N, alpha, &x), "spsv device mode");
    unsafe { (rocsparse_destroy_dnvec_descr(vx), rocsparse_destroy_dnvec_descr(vy)) };
    for p in [dx as *mut u8, da as _, buf as _] {
        get(p, 0);
    }
}

#[test]
fn spsv_matches_the_cpu() {
    each_type!(spsv);
}

/// op(X) as a dense row-major m x nrhs matrix, X stored rows x cols in its order with `ld`.
fn op_dense<T: V>(x: &[T], rows: usize, cols: usize, ld: usize, row_major: bool, op: u32) -> Vec<T> {
    let at = |i: usize, j: usize| if row_major { x[i * ld + j] } else { x[j * ld + i] };
    let (m, n) = if op == OP_N { (rows, cols) } else { (cols, rows) };
    let mut out = vec![T::zero(); m * n];
    for i in 0..m {
        for j in 0..n {
            out[i * n + j] = match op {
                OP_N => at(i, j),
                OP_T => at(j, i),
                _ => at(j, i).conj(),
            };
        }
    }
    out
}

fn spsm<T: V>() {
    let Some(h) = setup() else { return };
    let m = 30;
    let a = Csr::<T>::random(m, m, 0.12, true, 83);
    let mut r = Rng::new(84);
    let alpha: T = r.value();
    let formats = [
        (rocsparse_format_csr, false),
        (rocsparse_format_csr, true),
        (rocsparse_format_coo, false),
        (rocsparse_format_coo, true),
    ];
    for (format, wide) in formats {
        for ta in ops::<T>() {
            // All four of spsm's cases (op(B) stored row by row or not, C row-major or not), conjugated B, one column.
            let tc = if T::COMPLEX { OP_C } else { OP_T };
            let cases = [
                (OP_N, false, false, 4),
                (OP_T, false, true, 4),
                (OP_N, true, true, 4),
                (OP_T, false, false, 3),
                (OP_N, false, true, 5),
                (tc, true, false, 4),
                (tc, false, true, 1),
                (OP_N, true, false, 1),
            ];
            for (tb, b_row, c_row, nrhs) in cases {
                let (upper, unit) = (wide, false);
                let am = mat(&a, format, wide, wide as u32, upper, unit);
                let (br, bc) = if tb == OP_N { (m, nrhs) } else { (nrhs, m) };
                let bld = if b_row { bc + 1 } else { br + 2 };
                let b: Vec<T> = r.values(bld * if b_row { br } else { bc });
                let cld = if c_row { nrhs + 3 } else { m + 1 };
                let clen = cld * if c_row { m } else { nrhs };
                let (db, dc) = (dev(&b), dev(&vec![T::zero(); clen]));
                let (mb, mc) = (mat_descr(db, br, bc, bld, b_row), mat_descr(dc, m, nrhs, cld, c_row));
                let al = &alpha as *const T as *const c_void;
                let dt = dtype::<T>();
                use rocsparse_spsm_stage_::*;
                let mut size = 0usize;
                ok!(rocsparse_spsm(
                    h,
                    ta,
                    tb,
                    al,
                    am.d,
                    mb,
                    mc,
                    dt,
                    0,
                    rocsparse_spsm_stage_buffer_size,
                    &mut size,
                    null_mut()
                ));
                let buf = dev(&vec![0u8; size]) as *mut c_void;
                ok!(rocsparse_spsm(
                    h,
                    ta,
                    tb,
                    al,
                    am.d,
                    mb,
                    mc,
                    dt,
                    0,
                    rocsparse_spsm_stage_preprocess,
                    null_mut(),
                    buf
                ));
                ok!(rocsparse_spsm(h, ta, tb, al, am.d, mb, mc, dt, 0, rocsparse_spsm_stage_compute, null_mut(), buf));
                let want = spsm_amd(&a, upper, unit, ta, tb, alpha, &b, br, bc, bld, b_row);
                let got = op_dense(&get(dc, clen), m, nrhs, cld, c_row, OP_N);
                let what = format!("spsm format {format} wide {wide} ta {ta} tb {tb} b_row {b_row} c_row {c_row}");
                same(&got, &want, &what);
                unsafe { (rocsparse_destroy_dnmat_descr(mb), rocsparse_destroy_dnmat_descr(mc)) };
                get(db, 0);
                get(buf as *mut u8, 0);
            }
        }
    }
    // rocSPARSE solves no CSC or ELL matrix for dense right-hand sides (rocsparse_spsm.cpp:244-251 of ROCm 7.2.4).
    let nrhs = 4;
    for format in [rocsparse_format_csc, rocsparse_format_ell] {
        let am = mat(&a, format, false, 0, false, false);
        let (db, dc) = (dev(&vec![T::zero(); m * nrhs]), dev(&vec![T::zero(); m * nrhs]));
        let (mb, mc) = (mat_descr(db, m, nrhs, m, false), mat_descr(dc, m, nrhs, m, false));
        let al = &alpha as *const T as *const c_void;
        let stage = rocsparse_spsm_stage_::rocsparse_spsm_stage_buffer_size;
        let s = unsafe { rocsparse_spsm(h, OP_N, OP_N, al, am.d, mb, mc, dtype::<T>(), 0, stage, &mut 0, null_mut()) };
        assert_eq!(s, rocsparse_status_not_implemented, "spsm format {format}");
        unsafe { (rocsparse_destroy_dnmat_descr(mb), rocsparse_destroy_dnmat_descr(mc)) };
        get(db, 0);
        get(dc, 0);
    }
}

#[test]
fn spsm_matches_the_cpu() {
    each_type!(spsm);
}

fn spitsv<T: V>() {
    let Some(h) = setup() else { return };
    let n = 25;
    let a = Csr::<T>::random(n, n, 0.1, true, 85);
    let mut r = Rng::new(86);
    let x: Vec<T> = r.values(n);
    let alpha: T = r.value();
    for (trans, wide) in [(OP_N, (false, false)), (OP_T, (false, false)), (OP_N, (true, false)), (OP_T, (true, true))] {
        let m = mat_with(&a, rocsparse_format_csr, wide, 1, true, false);
        let (dx, dy) = (dev(&x), dev(&vec![T::zero(); n]));
        let (vx, vy) = (vec_descr(dx, n), vec_descr(dy, n));
        let (al, dt) = (&alpha as *const T as *const c_void, dtype::<T>());
        use rocsparse_spitsv_stage_::*;
        let mut iters = 3 * n as i32;
        let (t64, t32) = (<T as V>::EPS / 100.0, (<T as V>::EPS / 100.0) as f32);
        let tol = if matches!(T::C, 's' | 'c') { &t32 as *const f32 as *const c_void } else { &t64 as *const f64 as _ };
        let mut size = 0usize;
        let sb = rocsparse_spitsv_stage_buffer_size;
        ok!(rocsparse_spitsv(h, &mut iters, tol, null_mut(), trans, al, m.d, vx, vy, dt, 0, sb, &mut size, null_mut()));
        let buf = dev(&vec![0u8; size]) as *mut c_void;
        let sp = rocsparse_spitsv_stage_preprocess;
        ok!(rocsparse_spitsv(h, &mut iters, tol, null_mut(), trans, al, m.d, vx, vy, dt, 0, sp, null_mut(), buf));
        let sc = rocsparse_spitsv_stage_compute;
        ok!(rocsparse_spitsv(h, &mut iters, tol, null_mut(), trans, al, m.d, vx, vy, dt, 0, sc, null_mut(), buf));
        assert!(iters < 3 * n as i32);
        let want = tri_solve(&op_tri(&a.dense(), n, true, false, trans), n, &scale(alpha, &x));
        close(&get(dy, n), &want, &format!("spitsv trans {trans} wide {wide:?}"));
        unsafe { (rocsparse_destroy_dnvec_descr(vx), rocsparse_destroy_dnvec_descr(vy)) };
        get(dx, 0);
        get(buf as *mut u8, 0);
    }
    // Other formats, and 32-bit offsets with 64-bit indices, are not implemented.
    for (format, wide) in [(rocsparse_format_coo, (false, false)), (rocsparse_format_csr, (false, true))] {
        let m = mat_with(&a, format, wide, 0, true, false);
        let (dx, dy) = (dev(&x), dev(&vec![T::zero(); n]));
        let (vx, vy) = (vec_descr(dx, n), vec_descr(dy, n));
        let mut size = 0usize;
        let s = unsafe {
            rocsparse_spitsv(
                h,
                &mut 1,
                null(),
                null_mut(),
                OP_N,
                &alpha as *const T as *const c_void,
                m.d,
                vx,
                vy,
                dtype::<T>(),
                0,
                1,
                &mut size,
                null_mut(),
            )
        };
        assert_eq!(s, rocsparse_status_not_implemented, "spitsv format {format} wide {wide:?}");
        unsafe { (rocsparse_destroy_dnvec_descr(vx), rocsparse_destroy_dnvec_descr(vy)) };
        get(dx, 0);
        get(dy, 0);
    }
}

#[test]
fn spitsv_matches_the_cpu() {
    each_type!(spitsv);
}

/// Sets a sptrsv input from a value.
fn sv_in<D>(h: rocsparse_handle, d: rocsparse_sptrsv_descr, input: u32, v: &D) -> rocsparse_status {
    unsafe { rocsparse_sptrsv_set_input(h, d, input, v as *const D as *const c_void, size_of::<D>(), null_mut()) }
}

fn sm_in<D>(h: rocsparse_handle, d: rocsparse_sptrsm_descr, input: u32, v: &D) -> rocsparse_status {
    unsafe { rocsparse_sptrsm_set_input(h, d, input, v as *const D as *const c_void, size_of::<D>(), null_mut()) }
}

fn sptrsv<T: V>() {
    use rocsparse_sptrsv_input_::*;
    let Some(h) = setup() else { return };
    let n = 30;
    let a = Csr::<T>::random(n, n, 0.1, true, 87);
    let mut r = Rng::new(88);
    let x: Vec<T> = r.values(n);
    let alpha: T = r.value();
    let cases = [
        (rocsparse_format_csr, false, OP_N, 0u32),
        (rocsparse_format_csr, false, OP_T, 1),
        (rocsparse_format_csr, true, OP_T, 0),
        (rocsparse_format_coo, true, OP_N, 1),
        (rocsparse_format_coo, false, OP_C, 0),
    ];
    for (format, wide, trans, policy) in cases {
        let m = mat(&a, format, wide, 0, false, false);
        let (dx, dy) = (dev(&x), dev(&vec![T::zero(); n]));
        let (vx, vy) = (vec_descr(dx, n), vec_descr(dy, n));
        let mut d = null_mut();
        ok!(rocsparse_create_sptrsv_descr(&mut d));
        let dt = dtype::<T>();
        assert_eq!(sv_in(h, d, rocsparse_sptrsv_input_alg, &0u32), 0);
        assert_eq!(sv_in(h, d, rocsparse_sptrsv_input_operation, &trans), 0);
        assert_eq!(sv_in(h, d, rocsparse_sptrsv_input_analysis_policy, &policy), 0);
        assert_eq!(sv_in(h, d, rocsparse_sptrsv_input_compute_datatype, &dt), 0);
        assert_eq!(sv_in(h, d, rocsparse_sptrsv_input_scalar_datatype, &dt), 0);
        let mut size = 0usize;
        ok!(rocsparse_sptrsv_buffer_size(h, d, m.d, vx, vy, 0, &mut size, null_mut()));
        let buf = dev(&vec![0u8; size]) as *mut c_void;
        // Compute before analysis is refused.
        let s = unsafe { rocsparse_sptrsv(h, d, m.d, vx, vy, 1, size, buf, null_mut()) };
        assert_eq!(s, rocsparse_status_invalid_value);
        ok!(rocsparse_sptrsv(h, d, m.d, vx, vy, 0, size, buf, null_mut()));
        let s = unsafe { rocsparse_sptrsv(h, d, m.d, vx, vy, 0, size, buf, null_mut()) };
        assert_eq!(s, rocsparse_status_invalid_value, "analysis twice");
        assert_eq!(sv_in(h, d, rocsparse_sptrsv_input_operation, &trans), rocsparse_status_invalid_value);
        let ap = &alpha as *const T as *const c_void;
        let s = unsafe {
            rocsparse_sptrsv_set_input(
                h,
                d,
                rocsparse_sptrsv_input_scalar_alpha,
                ap,
                size_of::<*const c_void>(),
                null_mut(),
            )
        };
        assert_eq!(s, 0);
        ok!(rocsparse_sptrsv(h, d, m.d, vx, vy, 1, size, buf, null_mut()));
        let want = csrsv_amd(&a, false, false, trans, alpha, &x);
        same(&get(dy, n), &want, &format!("sptrsv format {format} wide {wide} trans {trans}"));
        let mut pos = 7i64;
        let s = unsafe { rocsparse_sptrsv_get_output(h, d, 0, &mut pos as *mut i64 as *mut c_void, 8, null_mut()) };
        assert_eq!((s, pos), (rocsparse_status_success, -1));
        ok!(rocsparse_destroy_sptrsv_descr(d));
        unsafe { (rocsparse_destroy_dnvec_descr(vx), rocsparse_destroy_dnvec_descr(vy)) };
        get(dx, 0);
        get(buf as *mut u8, 0);
    }
}

#[test]
fn sptrsv_matches_the_cpu() {
    each_type!(sptrsv);
}

#[test]
fn sptrsv_reports_zero_pivots() {
    use rocsparse_sptrsv_input_::*;
    let Some(h) = setup() else { return };
    let n = 10;
    let mut a = Csr::<f64>::random(n, n, 0.2, true, 89);
    let k = (a.ptr[4] as usize..a.ptr[5] as usize).find(|&k| a.ind[k] == 4).unwrap();
    a.val[k] = 0.0;
    for format in [rocsparse_format_csr, rocsparse_format_coo] {
        let m = mat(&a, format, format == rocsparse_format_coo, 1, false, false);
        let (dx, dy) = (dev(&vec![1.0f64; n]), dev(&vec![0.0f64; n]));
        let (vx, vy) = (vec_descr(dx, n), vec_descr(dy, n));
        let mut d = null_mut();
        ok!(rocsparse_create_sptrsv_descr(&mut d));
        let dt = rocsparse_datatype_::rocsparse_datatype_f64_r;
        for (i, v) in [
            (rocsparse_sptrsv_input_alg, 0),
            (rocsparse_sptrsv_input_operation, OP_N),
            (rocsparse_sptrsv_input_analysis_policy, 1),
        ] {
            assert_eq!(sv_in(h, d, i, &v), 0);
        }
        assert_eq!(sv_in(h, d, rocsparse_sptrsv_input_compute_datatype, &dt), 0);
        assert_eq!(sv_in(h, d, rocsparse_sptrsv_input_scalar_datatype, &dt), 0);
        let one = 1.0f64;
        let ap = &one as *const f64 as *const c_void;
        assert_eq!(
            unsafe { rocsparse_sptrsv_set_input(h, d, rocsparse_sptrsv_input_scalar_alpha, ap, 8, null_mut()) },
            0
        );
        let mut size = 0usize;
        ok!(rocsparse_sptrsv_buffer_size(h, d, m.d, vx, vy, 0, &mut size, null_mut()));
        let buf = dev(&vec![0u8; size]) as *mut c_void;
        ok!(rocsparse_sptrsv(h, d, m.d, vx, vy, 0, size, buf, null_mut()));
        ok!(rocsparse_sptrsv(h, d, m.d, vx, vy, 1, size, buf, null_mut()));
        pointer_mode(h, DEVICE);
        let p = dev(&[0i64]);
        let s = unsafe { rocsparse_sptrsv_get_output(h, d, 0, p as *mut c_void, 8, null_mut()) };
        pointer_mode(h, HOST);
        assert_eq!((s, get(p, 1)[0]), (rocsparse_status_zero_pivot, 5), "format {format}");
        let s = unsafe { rocsparse_sptrsv_get_output(h, d, 0, p as *mut c_void, 4, null_mut()) };
        assert_eq!(s, rocsparse_status_invalid_size);
        ok!(rocsparse_destroy_sptrsv_descr(d));
        unsafe { (rocsparse_destroy_dnvec_descr(vx), rocsparse_destroy_dnvec_descr(vy)) };
        for q in [dx as *mut u8, dy as _, buf as _] {
            get(q, 0);
        }
    }
}

fn sptrsm<T: V>() {
    use rocsparse_sptrsm_input_::*;
    let Some(h) = setup() else { return };
    let (m, nrhs) = (24, 3);
    let a = Csr::<T>::random(m, m, 0.15, true, 90);
    let mut r = Rng::new(91);
    let alpha: T = r.value();
    let cases = [
        (rocsparse_format_csr, false, OP_N, OP_N),
        (rocsparse_format_csr, false, OP_T, OP_T),
        (rocsparse_format_csr, true, OP_N, OP_T),
        (rocsparse_format_coo, true, OP_T, OP_T),
    ];
    for (format, wide, ta, tx) in cases {
        let am = mat(&a, format, wide, 0, true, true);
        let (xr, xc) = if tx == OP_N { (m, nrhs) } else { (nrhs, m) };
        let x: Vec<T> = r.values(xr * xc);
        let (dx, dy) = (dev(&x), dev(&vec![T::zero(); m * nrhs]));
        let (mx, my) = (mat_descr(dx, xr, xc, xr, false), mat_descr(dy, m, nrhs, m, false));
        let mut d = null_mut();
        ok!(rocsparse_create_sptrsm_descr(&mut d));
        let dt = dtype::<T>();
        for (i, v) in [
            (rocsparse_sptrsm_input_alg, 0u32),
            (rocsparse_sptrsm_input_operation_A, ta),
            (rocsparse_sptrsm_input_operation_X, tx),
            (rocsparse_sptrsm_input_analysis_policy, 0),
            (rocsparse_sptrsm_input_compute_datatype, dt),
            (rocsparse_sptrsm_input_scalar_datatype, dt),
        ] {
            assert_eq!(sm_in(h, d, i, &v), 0);
        }
        let ap = &alpha as *const T as *const c_void;
        assert_eq!(
            unsafe { rocsparse_sptrsm_set_input(h, d, rocsparse_sptrsm_input_scalar_alpha, ap, 8, null_mut()) },
            0
        );
        let mut size = 0usize;
        ok!(rocsparse_sptrsm_buffer_size(h, d, am.d, mx, my, 0, &mut size, null_mut()));
        let buf = dev(&vec![0u8; size]) as *mut c_void;
        ok!(rocsparse_sptrsm(h, d, am.d, mx, my, 0, size, buf, null_mut()));
        ok!(rocsparse_sptrsm(h, d, am.d, mx, my, 1, size, buf, null_mut()));
        let want = spsm_amd(&a, true, true, ta, tx, alpha, &x, xr, xc, xr, false);
        let got = op_dense(&get(dy, m * nrhs), m, nrhs, m, false, OP_N);
        same(&got, &want, &format!("sptrsm format {format} wide {wide} ta {ta} tx {tx}"));
        let mut pos = 7i64;
        let s = unsafe { rocsparse_sptrsm_get_output(h, d, 0, &mut pos as *mut i64 as *mut c_void, 8, null_mut()) };
        assert_eq!((s, pos), (rocsparse_status_success, -1));
        ok!(rocsparse_destroy_sptrsm_descr(d));
        unsafe { (rocsparse_destroy_dnmat_descr(mx), rocsparse_destroy_dnmat_descr(my)) };
        get(dx, 0);
        get(buf as *mut u8, 0);
    }
}

#[test]
fn sptrsm_matches_the_cpu() {
    each_type!(sptrsm);
}

#[test]
fn generic_argument_checks() {
    use rocsparse_sptrsv_input_::*;
    let Some(h) = setup() else { return };
    let a = Csr::<f64>::random(4, 4, 0.5, true, 92);
    let m = mat(&a, rocsparse_format_csr, false, 0, false, false);
    let (dx, dy) = (dev(&[1.0f64; 4]), dev(&[0.0f64; 4]));
    let (vx, vy) = (vec_descr(dx, 4), vec_descr(dy, 4));
    let dt = rocsparse_datatype_::rocsparse_datatype_f64_r;
    let one = 1.0f64;
    let al = &one as *const f64 as *const c_void;
    let s = unsafe { rocsparse_spsv(h, OP_N, al, m.d, vx, vy, dt, 0, SPSV_BUF, null_mut(), null_mut()) };
    assert_eq!(s, rocsparse_status_invalid_pointer);
    let s = unsafe { rocsparse_spsv(h, OP_N, al, m.d, vx, vy, dt, 0, 9, null_mut(), null_mut()) };
    assert_eq!(s, rocsparse_status_invalid_value);
    let s = unsafe { rocsparse_spsv(h, OP_N, al, m.d, vx, vy, dt, 0, SPSV_PRE, null_mut(), null_mut()) };
    assert_eq!(s, rocsparse_status_invalid_pointer);
    let s = unsafe { rocsparse_spsv(null_mut(), OP_N, al, m.d, vx, vy, dt, 0, SPSV_BUF, &mut 0, null_mut()) };
    assert_eq!(s, rocsparse_status_invalid_handle);
    let f32t = rocsparse_datatype_::rocsparse_datatype_f32_r;
    let buf = dev(&[0u8; 256]) as *mut c_void;
    let s = unsafe { rocsparse_spsv(h, OP_N, al, m.d, vx, vy, f32t, 0, SPSV_RUN, null_mut(), buf) };
    assert_eq!(s, rocsparse_status_not_implemented, "mixed types");
    let mut d = null_mut();
    ok!(rocsparse_create_sptrsv_descr(&mut d));
    // rocSPARSE takes any operation as input (rocsparse_sptrsv.cpp:186-205 of ROCm 7.2.4), csrsv refusing an
    // invalid one.
    assert_eq!(sv_in(h, d, rocsparse_sptrsv_input_operation, &5u32), 0);
    let s = unsafe { rocsparse_sptrsv_buffer_size(h, d, m.d, vx, vy, 0, &mut 0, null_mut()) };
    assert_eq!(s, rocsparse_status_invalid_value);
    assert_eq!(sv_in(h, d, rocsparse_sptrsv_input_operation, &0u8), rocsparse_status_invalid_size);
    let s = unsafe { rocsparse_sptrsv_set_input(h, d, rocsparse_sptrsv_input_alg, null(), 4, null_mut()) };
    assert_eq!(s, rocsparse_status_invalid_pointer);
    let s = unsafe { rocsparse_create_sptrsv_descr(null_mut()) };
    assert_eq!(s, rocsparse_status_invalid_pointer);
    ok!(rocsparse_destroy_sptrsv_descr(d));
    ok!(rocsparse_destroy_sptrsv_descr(null_mut()));
    unsafe { (rocsparse_destroy_dnvec_descr(vx), rocsparse_destroy_dnvec_descr(vy)) };
    for q in [dx as *mut u8, dy as _, buf as _] {
        get(q, 0);
    }
}

#[test]
fn sptrsv_converts_host_scalars() {
    // rocSPARSE converts a host alpha of another scalar type to the compute type; complex to real is refused.
    use rocsparse_datatype_::*;
    use rocsparse_sptrsv_input_::*;
    let Some(h) = setup() else { return };
    let n = 9;
    let a = Csr::<f64>::random(n, n, 0.3, true, 93);
    let x: Vec<f64> = Rng::new(94).values(n);
    for (scalar, ok) in [(rocsparse_datatype_f32_r, true), (rocsparse_datatype_f32_c, false)] {
        let m = mat(&a, rocsparse_format_csr, false, 0, false, false);
        let (dx, dy) = (dev(&x), dev(&vec![0.0f64; n]));
        let (vx, vy) = (vec_descr(dx, n), vec_descr(dy, n));
        let mut d = null_mut();
        ok!(rocsparse_create_sptrsv_descr(&mut d));
        let dt = rocsparse_datatype_f64_r;
        assert_eq!(sv_in(h, d, rocsparse_sptrsv_input_alg, &0u32), 0);
        assert_eq!(sv_in(h, d, rocsparse_sptrsv_input_operation, &OP_N), 0);
        assert_eq!(sv_in(h, d, rocsparse_sptrsv_input_analysis_policy, &0u32), 0);
        assert_eq!(sv_in(h, d, rocsparse_sptrsv_input_compute_datatype, &dt), 0);
        assert_eq!(sv_in(h, d, rocsparse_sptrsv_input_scalar_datatype, &scalar), 0);
        let mut size = 0usize;
        ok!(rocsparse_sptrsv_buffer_size(h, d, m.d, vx, vy, 0, &mut size, null_mut()));
        let buf = dev(&vec![0u8; size]) as *mut c_void;
        ok!(rocsparse_sptrsv(h, d, m.d, vx, vy, 0, size, buf, null_mut()));
        let alpha = [0.75f32, 0.0];
        let ap = alpha.as_ptr() as *const c_void;
        let s = unsafe {
            rocsparse_sptrsv_set_input(
                h,
                d,
                rocsparse_sptrsv_input_scalar_alpha,
                ap,
                size_of::<*const c_void>(),
                null_mut(),
            )
        };
        assert_eq!(s, 0);
        let s = unsafe { rocsparse_sptrsv(h, d, m.d, vx, vy, 1, size, buf, null_mut()) };
        if ok {
            assert_eq!(s, 0);
            same(&get(dy, n), &csrsv_amd(&a, false, false, OP_N, 0.75, &x), "sptrsv with an f32 alpha");
        } else {
            assert_eq!(s, rocsparse_status_invalid_value, "complex alpha, real compute");
        }
        ok!(rocsparse_destroy_sptrsv_descr(d));
        unsafe { (rocsparse_destroy_dnvec_descr(vx), rocsparse_destroy_dnvec_descr(vy)) };
        get(dx, 0);
        get(buf as *mut u8, 0);
    }
}
