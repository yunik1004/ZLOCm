#![allow(clippy::macro_metavars_in_unsafe)] // ok! wraps the call it checks
//! zlocm's rocSPARSE level 2 functions against the CPU. Each test returns early, passing, when there is no CUDA
//! device or no cuSPARSE.

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/l23.rs"]
mod l23;
#[path = "common/sparse.rs"]
mod sparse;

use l23::*;
use sparse::*;
use std::ptr::{null, null_mut};

const GENERAL: u32 = 0;
const SYMMETRIC: u32 = 1;
const HERMITIAN: u32 = 2;
const TRIANGULAR: u32 = 3;

/// Scalars of a test: alpha and beta, beta 0 in a second round.
fn scalars<T: V>(r: &mut Rng) -> [(T, T); 2] {
    let (a, b) = (r.value(), r.value());
    [(a, b), (a, T::zero())]
}

fn csrmvs<T: V>() {
    let Some(h) = setup() else { return };
    let mut r = Rng::new(11);
    let mut info = null_mut();
    ok!(rocsparse_create_mat_info(&mut info));
    for (mtype, m, n) in [(GENERAL, 37, 29), (TRIANGULAR, 33, 33), (SYMMETRIC, 41, 41)] {
        let a = Csr::<T>::random(m, n, 0.2, true, 3 + mtype as u64);
        let a = if mtype == GENERAL { a } else { a.triangle(false) };
        let mut dense = a.dense();
        if mtype == SYMMETRIC {
            for i in 0..m {
                for k in a.ptr[i] as usize..a.ptr[i + 1] as usize {
                    let j = a.ind[k] as usize;
                    if j != i {
                        dense[j * n + i] = dense[j * n + i].add(a.val[k]);
                    }
                }
            }
        }
        for base in [0u32, 1] {
            let d = typed_descr(base, mtype, 0);
            let (p, i) = a.based(base as i32);
            let (dp, di, dv) = (dev(&p), dev(&i), dev(&a.val));
            for trans in [0u32, 1, 2] {
                let op: u32 = 111 + trans;
                ok!(typed!(T, csrmv_analysis(h, op, m as i32, n as i32, a.nnz() as i32, d, dv, dp, di, info)));
                let (xs, ys) = if trans == 0 { (n, m) } else { (m, n) };
                for (alpha, beta) in scalars::<T>(&mut r) {
                    let (x, y): (Vec<T>, Vec<T>) = (r.values(xs), r.values(ys));
                    let (dx, dy) = (dev(&x), dev(&y));
                    let device = base == 1 && trans == 0;
                    ok!(rocsparse_set_pointer_mode(h, device as u32));
                    let (da, db) = (dev(&[alpha]), dev(&[beta]));
                    let (pa, pb) =
                        if device { (da as *const T, db as *const T) } else { (&alpha as *const T, &beta as *const T) };
                    ok!(typed!(
                        T,
                        csrmv(h, op, m as i32, n as i32, a.nnz() as i32, pa, d, dv, dp, di, info, dx, pb, dy)
                    ));
                    ok!(rocsparse_set_pointer_mode(h, 0));
                    let want = mv(&dense, m, n, trans, alpha, &x, beta, &y);
                    close(&get(dy, ys), &want, &format!("csrmv type {mtype} trans {trans} base {base}"));
                    get(dx, 0);
                    get(da, 0);
                    get(db, 0);
                }
                ok!(rocsparse_csrmv_clear(h, info));
            }
            get(dp, 0);
            get(di, 0);
            get(dv, 0);
            ok!(rocsparse_destroy_mat_descr(d));
        }
    }
    ok!(rocsparse_destroy_mat_info(info));
    // m == 0 scales y (of n values, transposed) by beta.
    let d = descr(0);
    let (alpha, beta) = (T::one(), T::new(2.0, 0.0));
    let dy = dev(&[T::one(); 3]);
    let (pa, pb) = (&alpha as *const T, &beta as *const T);
    ok!(typed!(
        T,
        csrmv(h, 112, 0, 3, 0, pa, d, null::<T>(), null::<i32>(), null::<i32>(), null_mut::<u8>(), null::<T>(), pb, dy)
    ));
    close(&get(dy, 3), &[beta; 3], "csrmv quick return");
    // Hermitian matrices are not implemented, unsorted storage is refused, a null descriptor is an invalid pointer.
    let s = |d| {
        typed!(
            T,
            csrmv(
                h,
                111,
                2,
                2,
                1,
                pa,
                d,
                null::<T>(),
                null::<i32>(),
                null::<i32>(),
                null_mut::<u8>(),
                null::<T>(),
                pb,
                null_mut::<T>()
            )
        )
    };
    let hd = typed_descr(0, HERMITIAN, 0);
    assert_eq!(s(hd), rocsparse_status_not_implemented);
    ok!(rocsparse_set_mat_type(hd, GENERAL));
    ok!(rocsparse_set_mat_storage_mode(hd, 1));
    assert_eq!(s(hd), rocsparse_status_requires_sorted_storage);
    assert_eq!(s(null_mut()), rocsparse_status_invalid_pointer);
    ok!(rocsparse_destroy_mat_descr(hd));
    ok!(rocsparse_destroy_mat_descr(d));
}

#[test]
fn csrmv_matches_the_cpu() {
    each_type!(csrmvs);
}

fn coo_ell<T: V>() {
    let Some(h) = setup() else { return };
    let mut r = Rng::new(12);
    let (m, n) = (31, 26);
    let a = Csr::<T>::random(m, n, 0.25, false, 5);
    let dense = a.dense();
    let rows: Vec<i32> =
        (0..m).flat_map(|i| std::iter::repeat_n(i as i32, (a.ptr[i + 1] - a.ptr[i]) as usize)).collect();
    let width = (0..m).map(|i| (a.ptr[i + 1] - a.ptr[i]) as usize).max().unwrap();
    for base in [0u32, 1] {
        let d = descr(base);
        let b = base as i32;
        let (_, ci) = a.based(b);
        let ri: Vec<i32> = rows.iter().map(|v| v + b).collect();
        let (mut ecol, mut eval) = (vec![-1i32; m * width], vec![T::zero(); m * width]);
        for i in 0..m {
            for (p, k) in (a.ptr[i] as usize..a.ptr[i + 1] as usize).enumerate() {
                ecol[p * m + i] = a.ind[k] + b;
                eval[p * m + i] = a.val[k];
            }
        }
        let (dr, dc, dv, de, dw) = (dev(&ri), dev(&ci), dev(&a.val), dev(&ecol), dev(&eval));
        for trans in [0u32, 1, 2] {
            let op: u32 = 111 + trans;
            let (xs, ys) = if trans == 0 { (n, m) } else { (m, n) };
            for (alpha, beta) in scalars::<T>(&mut r) {
                let (x, y): (Vec<T>, Vec<T>) = (r.values(xs), r.values(ys));
                let want = mv(&dense, m, n, trans, alpha, &x, beta, &y);
                let (pa, pb) = (&alpha as *const T, &beta as *const T);
                let (dx, dy) = (dev(&x), dev(&y));
                ok!(typed!(T, coomv(h, op, m as i32, n as i32, a.nnz() as i32, pa, d, dv, dr, dc, dx, pb, dy)));
                close(&get(dy, ys), &want, &format!("coomv trans {trans} base {base}"));
                let dy = dev(&y);
                ok!(typed!(T, ellmv(h, op, m as i32, n as i32, pa, d, dw, de, width as i32, dx, pb, dy)));
                close(&get(dy, ys), &want, &format!("ellmv trans {trans} base {base}"));
                get(dx, 0);
            }
        }
        for p in [dr, dc, de] {
            get(p, 0);
        }
        get(dv, 0);
        get(dw, 0);
        ok!(rocsparse_destroy_mat_descr(d));
    }
    // Only general matrices; ellmv's width must be 0 for an empty matrix.
    let (alpha, beta) = (T::one(), T::one());
    let (pa, pb) = (&alpha as *const T, &beta as *const T);
    let d = typed_descr(0, SYMMETRIC, 0);
    let s = typed!(
        T,
        coomv(h, 111, 2, 2, 1, pa, d, null::<T>(), null::<i32>(), null::<i32>(), null::<T>(), pb, null_mut::<T>())
    );
    assert_eq!(s, rocsparse_status_not_implemented);
    ok!(rocsparse_set_mat_type(d, GENERAL));
    let s = typed!(T, ellmv(h, 111, 0, 2, pa, d, null::<T>(), null::<i32>(), 1, null::<T>(), pb, null_mut::<T>()));
    assert_eq!(s, rocsparse_status_invalid_size);
    ok!(rocsparse_destroy_mat_descr(d));
}

#[test]
fn coomv_and_ellmv_match_the_cpu() {
    each_type!(coo_ell);
}

fn bsrs<T: V>() {
    let Some(h) = setup() else { return };
    let mut r = Rng::new(13);
    let mut info = null_mut();
    ok!(rocsparse_create_mat_info(&mut info));
    for (bd, base, dir) in [(3usize, 0u32, 0u32), (2, 1, 1), (1, 1, 0)] {
        let (mb, nb) = (9, 7);
        let a = Bsr::<T>::random(mb, nb, bd, bd, 0.3, 7 + bd as u64);
        let dense = a.dense(dir);
        let (m, n) = (mb * bd, nb * bd);
        let d = descr(base);
        let (p, i) = a.based(base as i32);
        let (dp, di, dv) = (dev(&p), dev(&i), dev(&a.val));
        let nnzb = a.nnzb() as i32;
        ok!(typed!(T, bsrmv_analysis(h, dir, 111, mb as i32, nb as i32, nnzb, d, dv, dp, di, bd as i32, info)));
        for (alpha, beta) in scalars::<T>(&mut r) {
            let (x, y): (Vec<T>, Vec<T>) = (r.values(n), r.values(m));
            let (dx, dy) = (dev(&x), dev(&y));
            let (pa, pb) = (&alpha as *const T, &beta as *const T);
            ok!(typed!(
                T,
                bsrmv(h, dir, 111, mb as i32, nb as i32, nnzb, pa, d, dv, dp, di, bd as i32, info, dx, pb, dy)
            ));
            close(&get(dy, m), &mv(&dense, m, n, 0, alpha, &x, beta, &y), &format!("bsrmv bd {bd} dir {dir}"));
            if bd > 1 {
                // bsrxmv over every other block row, each ending one block early where it has two or more.
                let mask: Vec<i32> = (0..mb as i32).step_by(2).map(|v| v + base as i32).collect();
                let end: Vec<i32> =
                    (0..mb).map(|k| if p[k + 1] - p[k] > 1 { p[k + 1] - 1 } else { p[k + 1] }).collect();
                let mut trimmed = a.dense(dir);
                for bi in 0..mb {
                    if end[bi] != p[bi + 1] {
                        let bj = a.ind[(p[bi + 1] - 1 - base as i32) as usize] as usize;
                        for ii in 0..bd {
                            for jj in 0..bd {
                                trimmed[(bi * bd + ii) * n + bj * bd + jj] = T::zero();
                            }
                        }
                    }
                }
                let full = mv(&trimmed, m, n, 0, alpha, &x, beta, &y);
                let mut want = y.clone();
                for &bi in &mask {
                    let bi = (bi - base as i32) as usize;
                    want[bi * bd..(bi + 1) * bd].copy_from_slice(&full[bi * bd..(bi + 1) * bd]);
                }
                let (dm, de, dy) = (dev(&mask), dev(&end), dev(&y));
                ok!(typed!(
                    T,
                    bsrxmv(
                        h,
                        dir,
                        111,
                        mask.len() as i32,
                        mb as i32,
                        nb as i32,
                        nnzb,
                        pa,
                        d,
                        dv,
                        dm,
                        dp,
                        de,
                        di,
                        bd as i32,
                        dx,
                        pb,
                        dy
                    )
                ));
                close(&get(dy, m), &want, &format!("bsrxmv bd {bd} dir {dir}"));
                get(dm, 0);
                get(de, 0);
            }
            get(dx, 0);
        }
        ok!(rocsparse_bsrmv_clear(h, info));
        // Transposes are not implemented.
        let (alpha, beta) = (T::one(), T::one());
        let s = typed!(
            T,
            bsrmv(
                h,
                dir,
                112,
                mb as i32,
                nb as i32,
                nnzb,
                &alpha as *const T,
                d,
                dv,
                dp,
                di,
                bd as i32,
                info,
                null::<T>(),
                &beta as *const T,
                null_mut::<T>()
            )
        );
        assert_eq!(s, rocsparse_status_not_implemented);
        get(dp, 0);
        get(di, 0);
        get(dv, 0);
        ok!(rocsparse_destroy_mat_descr(d));
    }
    ok!(rocsparse_destroy_mat_info(info));
}

#[test]
fn bsrmv_and_bsrxmv_match_the_cpu() {
    each_type!(bsrs);
}

fn gebsrs<T: V>() {
    let Some(h) = setup() else { return };
    let mut r = Rng::new(14);
    for (rbd, cbd, base, dir) in [(2usize, 3usize, 0u32, 0u32), (3, 2, 1, 1), (1, 1, 0, 1)] {
        let (mb, nb) = (8, 6);
        let a = Bsr::<T>::random(mb, nb, rbd, cbd, 0.3, 9);
        let dense = a.dense(dir);
        let (m, n) = (mb * rbd, nb * cbd);
        let d = descr(base);
        let (p, i) = a.based(base as i32);
        let (dp, di, dv) = (dev(&p), dev(&i), dev(&a.val));
        for (alpha, beta) in scalars::<T>(&mut r) {
            let (x, y): (Vec<T>, Vec<T>) = (r.values(n), r.values(m));
            let (dx, dy) = (dev(&x), dev(&y));
            let device = base == 1;
            ok!(rocsparse_set_pointer_mode(h, device as u32));
            let (da, db) = (dev(&[alpha]), dev(&[beta]));
            let (pa, pb) =
                if device { (da as *const T, db as *const T) } else { (&alpha as *const T, &beta as *const T) };
            ok!(typed!(
                T,
                gebsrmv(
                    h,
                    dir,
                    111,
                    mb as i32,
                    nb as i32,
                    a.nnzb() as i32,
                    pa,
                    d,
                    dv,
                    dp,
                    di,
                    rbd as i32,
                    cbd as i32,
                    dx,
                    pb,
                    dy
                )
            ));
            ok!(rocsparse_set_pointer_mode(h, 0));
            close(&get(dy, m), &mv(&dense, m, n, 0, alpha, &x, beta, &y), &format!("gebsrmv {rbd}x{cbd} dir {dir}"));
            get(dx, 0);
            get(da, 0);
            get(db, 0);
        }
        get(dp, 0);
        get(di, 0);
        get(dv, 0);
        ok!(rocsparse_destroy_mat_descr(d));
    }
}

#[test]
fn gebsrmv_matches_the_cpu() {
    each_type!(gebsrs);
}

fn gemvis<T: V>() {
    let Some(h) = setup() else { return };
    let mut r = Rng::new(15);
    let (m, n, lda) = (23usize, 40usize, 25usize);
    let a: Vec<T> = r.values(m * n);
    let ind: Vec<i32> = (0..n as i32).step_by(3).collect();
    let xv: Vec<T> = r.values(ind.len());
    let mut x = vec![T::zero(); n];
    for (k, &i) in ind.iter().enumerate() {
        x[i as usize] = xv[k];
    }
    let mut size = 0usize;
    ok!(typed!(T, gemvi_buffer_size(h, 111, m as i32, n as i32, ind.len() as i32, &mut size)));
    let buf = dev(&vec![0u8; size]);
    let da = dev(&col_major(&a, m, n, lda));
    for base in [0u32, 1] {
        for (alpha, beta) in scalars::<T>(&mut r) {
            let y: Vec<T> = r.values(m);
            let (dxv, dxi, dy) = (dev(&xv), dev(&ind.iter().map(|i| i + base as i32).collect::<Vec<_>>()), dev(&y));
            let (pa, pb) = (&alpha as *const T, &beta as *const T);
            ok!(typed!(
                T,
                gemvi(h, 111, m as i32, n as i32, pa, da, lda as i32, ind.len() as i32, dxv, dxi, pb, dy, base, buf)
            ));
            close(&get(dy, m), &mv(&a, m, n, 0, alpha, &x, beta, &y), &format!("gemvi base {base}"));
            get(dxv, 0);
            get(dxi, 0);
        }
    }
    // Transposes are not implemented; nnz may not exceed n.
    let s = typed!(T, gemvi_buffer_size(h, 112, 2, 2, 1, &mut size));
    assert_eq!(s, rocsparse_status_not_implemented);
    let s = typed!(T, gemvi_buffer_size(h, 111, 2, 2, 3, &mut size));
    assert_eq!(s, rocsparse_status_invalid_size);
    get(da, 0);
    get(buf, 0);
}

#[test]
fn gemvi_matches_the_cpu() {
    each_type!(gemvis);
}

fn hybs<T: V>() {
    let Some(h) = setup() else { return };
    let mut r = Rng::new(16);
    let (m, n) = (29, 34);
    let a = Csr::<T>::random(m, n, 0.2, false, 17);
    let dense = a.dense();
    let mut buf_size = 0usize;
    // auto, user with width 1 (most entries in COO), max (no COO), user with width 0 (all in COO)
    for (partition, width, base) in [(0u32, 0i32, 0u32), (1, 1, 1), (2, 0, 0), (1, 0, 1)] {
        let d = descr(base);
        let (p, i) = a.based(base as i32);
        let (dp, di, dv) = (dev(&p), dev(&i), dev(&a.val));
        let mut hyb = null_mut();
        ok!(rocsparse_create_hyb_mat(&mut hyb));
        ok!(typed!(T, csr2hyb(h, m as i32, n as i32, d, dv, dp, di, hyb, width, partition)));
        // hybmv against the dense product, each operation
        for trans in [0u32, 1, 2] {
            let op: u32 = 111 + trans;
            let (xs, ys) = if trans == 0 { (n, m) } else { (m, n) };
            for (alpha, beta) in scalars::<T>(&mut r) {
                let (x, y): (Vec<T>, Vec<T>) = (r.values(xs), r.values(ys));
                let (dx, dy) = (dev(&x), dev(&y));
                let device = base == 1 && trans == 1;
                ok!(rocsparse_set_pointer_mode(h, device as u32));
                let (da, db) = (dev(&[alpha]), dev(&[beta]));
                let (pa, pb) =
                    if device { (da as *const T, db as *const T) } else { (&alpha as *const T, &beta as *const T) };
                ok!(typed!(T, hybmv(h, op, pa, d, hyb, dx, pb, dy)));
                ok!(rocsparse_set_pointer_mode(h, 0));
                let want = mv(&dense, m, n, trans, alpha, &x, beta, &y);
                close(&get(dy, ys), &want, &format!("hybmv partition {partition} trans {trans}"));
                get(dx, 0);
                get(da, 0);
                get(db, 0);
            }
        }
        // back to CSR: the same matrix
        ok!(rocsparse_hyb2csr_buffer_size(h, d, hyb, dp, &mut buf_size));
        let buf = dev(&vec![0u8; buf_size.max(1)]);
        let (op, oi, ov) = (dev(&vec![0i32; m + 1]), dev(&vec![0i32; a.nnz()]), dev(&vec![T::zero(); a.nnz()]));
        ok!(typed!(T, hyb2csr(h, d, hyb, ov, op, oi, buf)));
        assert_eq!(get(op, m + 1), p, "hyb2csr offsets, partition {partition}");
        assert_eq!(get(oi, a.nnz()), i, "hyb2csr columns, partition {partition}");
        close(&get(ov, a.nnz()), &a.val, "hyb2csr values");
        // the check finds nothing wrong
        let mut size = 0usize;
        ok!(rocsparse_check_matrix_hyb_buffer_size(h, hyb, base, GENERAL, 0, 0, &mut size));
        let cbuf = dev(&vec![0u8; size]);
        let mut status = 9u32;
        ok!(rocsparse_check_matrix_hyb(h, hyb, base, GENERAL, 0, 0, &mut status, cbuf.cast()));
        assert_eq!(status, rocsparse_data_status_::rocsparse_data_status_success);
        // ... but the other base makes some index invalid
        ok!(rocsparse_check_matrix_hyb(h, hyb, 1 - base, GENERAL, 0, 0, &mut status, cbuf.cast()));
        assert_ne!(status, rocsparse_data_status_::rocsparse_data_status_success);
        get(cbuf, 0);
        get(buf, 0);
        ok!(rocsparse_destroy_hyb_mat(hyb));
        for p in [dp, di] {
            get(p, 0);
        }
        get(dv, 0);
        ok!(rocsparse_destroy_mat_descr(d));
    }
    // A user width beyond twice the mean row length is an invalid value; only general matrices convert.
    let d = descr(0);
    let (p, i) = a.based(0);
    let (dp, di, dv) = (dev(&p), dev(&i), dev(&a.val));
    let mut hyb = null_mut();
    ok!(rocsparse_create_hyb_mat(&mut hyb));
    let s = typed!(T, csr2hyb(h, m as i32, n as i32, d, dv, dp, di, hyb, n as i32, 1));
    assert_eq!(s, rocsparse_status_invalid_value);
    ok!(rocsparse_set_mat_type(d, SYMMETRIC));
    let s = typed!(T, csr2hyb(h, m as i32, n as i32, d, dv, dp, di, hyb, 0, 0));
    assert_eq!(s, rocsparse_status_not_implemented);
    ok!(rocsparse_destroy_hyb_mat(hyb));
    ok!(rocsparse_destroy_mat_descr(d));
    get(dp, 0);
    get(di, 0);
    get(dv, 0);
}

#[test]
fn hyb_conversions_and_hybmv_match_the_cpu() {
    each_type!(hybs);
}
