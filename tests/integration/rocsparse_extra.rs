#![allow(clippy::macro_metavars_in_unsafe)] // ok! wraps the call it checks
//! zlocm's rocSPARSE sums and products of sparse matrices (csrgeam, csrgemm and their BSR forms) against dense
//! products on the CPU. Each test fails when there is no CUDA device or no cuSPARSE.

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/sparse.rs"]
mod sparse;

use sparse::*;
use std::ptr::{null, null_mut};

/// A device CSR (or BSR, `bd` > 1) matrix with `base`: offsets, indices, values.
struct DevMat<T> {
    ptr: *mut i32,
    ind: *mut i32,
    val: *mut T,
    nnz: i32,
    descr: rocsparse_mat_descr,
}

impl<T: V> DevMat<T> {
    fn new(a: &Csr<T>, base: i32, bd: usize, r: &mut Rng) -> (Self, Vec<T>) {
        let (p, i) = a.based(base);
        let vals: Vec<T> = if bd == 1 { a.val.clone() } else { r.values(a.nnz() * bd * bd) };
        let m = Self { ptr: dev(&p), ind: dev(&i), val: dev(&vals), nnz: a.nnz() as i32, descr: descr(base as u32) };
        (m, vals)
    }
}

/// The dense row-major matrix of a BSR matrix (blocks row-major unless `dircol`); `bd` 1 is CSR.
fn dense_bsr<T: V>(a: &Csr<T>, vals: &[T], bd: usize, dircol: bool) -> Vec<T> {
    let (m, n) = (a.m * bd, a.n * bd);
    let mut d = vec![T::zero(); m * n];
    for bi in 0..a.m {
        for k in a.ptr[bi] as usize..a.ptr[bi + 1] as usize {
            let bj = a.ind[k] as usize;
            for r in 0..bd {
                for c in 0..bd {
                    let at = if dircol { c * bd + r } else { r * bd + c };
                    d[(bi * bd + r) * n + bj * bd + c] = vals[k * bd * bd + at];
                }
            }
        }
    }
    d
}

/// The dense row-major matrix of a device CSR/BSR result with `base`.
#[allow(clippy::too_many_arguments)]
fn dense_result<T: V>(m: usize, n: usize, p: &[i32], i: &[i32], v: &[T], base: i32, bd: usize, dircol: bool) -> Vec<T> {
    let c = Csr::<T> {
        m,
        n,
        ptr: p.iter().map(|x| x - base).collect(),
        ind: i.iter().map(|x| x - base).collect(),
        val: vec![],
    };
    // Sorted, distinct columns in each row.
    for r in 0..m {
        let row = &c.ind[c.ptr[r] as usize..c.ptr[r + 1] as usize];
        assert!(row.windows(2).all(|w| w[0] < w[1]), "row {r} of C is not sorted: {row:?}");
    }
    dense_bsr(&c, v, bd, dircol)
}

fn matmul<T: V>(a: &[T], b: &[T], m: usize, k: usize, n: usize) -> Vec<T> {
    let mut c = vec![T::zero(); m * n];
    for i in 0..m {
        for t in 0..k {
            for j in 0..n {
                c[i * n + j] = c[i * n + j].add(a[i * k + t].mul(b[t * n + j]));
            }
        }
    }
    c
}

fn axpby<T: V>(alpha: Option<T>, x: &[T], beta: Option<T>, y: &[T]) -> Vec<T> {
    x.iter()
        .zip(y)
        .map(|(&x, &y)| {
            let a = alpha.map_or(T::zero(), |a| a.mul(x));
            let b = beta.map_or(T::zero(), |b| b.mul(y));
            a.add(b)
        })
        .collect()
}

/// csrgemm (bd 1) or bsrgemm: buffer size, nnz, then the product, against the CPU; `split` runs symbolic and
/// numeric instead of the one call (CSR only).
fn gemm_case<T: V>(bd: usize, dircol: bool, use_alpha: bool, use_beta: bool, split: bool, device: bool, seed: u64) {
    let Some(h) = setup() else { return };
    let mut r = Rng::new(seed);
    let (m, k, n) = (13, 9, 11);
    let (a, b, d) = (
        Csr::<T>::random(m, k, 0.3, false, seed),
        Csr::random(k, n, 0.3, false, seed + 1),
        Csr::random(m, n, 0.2, false, seed + 2),
    );
    let (bases, cbase) = ([1, 0, 1], (seed % 2) as i32);
    let (da, va) = DevMat::new(&a, bases[0], bd, &mut r);
    let (db, vb) = DevMat::new(&b, bases[1], bd, &mut r);
    let (dd, vd) = DevMat::new(&d, bases[2], bd, &mut r);
    let (alpha, beta): (T, T) = (r.value(), r.value());
    let mut info = null_mut();
    ok!(rocsparse_create_mat_info(&mut info));
    let dc = descr(cbase as u32);
    let dir = dircol as u32;
    let (pa, pb): (*const T, *const T) = if device {
        ok!(rocsparse_set_pointer_mode(h, rocsparse_pointer_mode_::rocsparse_pointer_mode_device));
        (if use_alpha { dev(&[alpha]) } else { null_mut() }, if use_beta { dev(&[beta]) } else { null_mut() })
    } else {
        (if use_alpha { &alpha } else { null() }, if use_beta { &beta } else { null() })
    };
    let none = rocsparse_operation_::rocsparse_operation_none;
    let mut size = 0usize;
    let (mi, ni, ki, bdi) = (m as i32, n as i32, k as i32, bd as i32);
    if bd == 1 {
        ok!(typed!(
            T,
            csrgemm_buffer_size(
                h, none, none, mi, ni, ki, pa, da.descr, da.nnz, da.ptr, da.ind, db.descr, db.nnz, db.ptr, db.ind, pb,
                dd.descr, dd.nnz, dd.ptr, dd.ind, info, &mut size
            )
        ));
    } else {
        ok!(typed!(
            T,
            bsrgemm_buffer_size(
                h, dir, none, none, mi, ni, ki, bdi, pa, da.descr, da.nnz, da.ptr, da.ind, db.descr, db.nnz, db.ptr,
                db.ind, pb, dd.descr, dd.nnz, dd.ptr, dd.ind, info, &mut size
            )
        ));
    }
    let buf = dev(&vec![0u8; size.max(1)]);
    let pc = dev(&vec![0i32; m + 1]);
    let nnz_dev = dev(&[0i32]);
    let mut nnz = 0i32;
    let nnz_ptr: *mut i32 = if device { nnz_dev } else { &mut nnz };
    if bd == 1 {
        ok!(rocsparse_csrgemm_nnz(
            h,
            none,
            none,
            mi,
            ni,
            ki,
            da.descr,
            da.nnz,
            da.ptr,
            da.ind,
            db.descr,
            db.nnz,
            db.ptr,
            db.ind,
            dd.descr,
            dd.nnz,
            dd.ptr,
            dd.ind,
            dc,
            pc,
            nnz_ptr,
            info,
            buf.cast()
        ));
    } else {
        ok!(rocsparse_bsrgemm_nnzb(
            h,
            dir,
            none,
            none,
            mi,
            ni,
            ki,
            bdi,
            da.descr,
            da.nnz,
            da.ptr,
            da.ind,
            db.descr,
            db.nnz,
            db.ptr,
            db.ind,
            dd.descr,
            dd.nnz,
            dd.ptr,
            dd.ind,
            dc,
            pc,
            nnz_ptr,
            info,
            buf.cast()
        ));
    }
    if device {
        nnz = get(nnz_dev, 1)[0];
    }
    let ci = dev(&vec![0i32; nnz.max(1) as usize]);
    let cv = dev(&vec![T::zero(); (nnz as usize * bd * bd).max(1)]);
    if bd == 1 && split {
        ok!(rocsparse_csrgemm_symbolic(
            h,
            none,
            none,
            mi,
            ni,
            ki,
            da.descr,
            da.nnz,
            da.ptr,
            da.ind,
            db.descr,
            db.nnz,
            db.ptr,
            db.ind,
            dd.descr,
            dd.nnz,
            dd.ptr,
            dd.ind,
            dc,
            nnz,
            pc,
            ci,
            info,
            buf.cast()
        ));
        ok!(typed!(
            T,
            csrgemm_numeric(
                h,
                none,
                none,
                mi,
                ni,
                ki,
                pa,
                da.descr,
                da.nnz,
                da.val,
                da.ptr,
                da.ind,
                db.descr,
                db.nnz,
                db.val,
                db.ptr,
                db.ind,
                pb,
                dd.descr,
                dd.nnz,
                dd.val,
                dd.ptr,
                dd.ind,
                dc,
                nnz,
                cv,
                pc,
                ci,
                info,
                buf.cast()
            )
        ));
    } else if bd == 1 {
        ok!(typed!(
            T,
            csrgemm(
                h,
                none,
                none,
                mi,
                ni,
                ki,
                pa,
                da.descr,
                da.nnz,
                da.val,
                da.ptr,
                da.ind,
                db.descr,
                db.nnz,
                db.val,
                db.ptr,
                db.ind,
                pb,
                dd.descr,
                dd.nnz,
                dd.val,
                dd.ptr,
                dd.ind,
                dc,
                cv,
                pc,
                ci,
                info,
                buf.cast()
            )
        ));
    } else {
        ok!(typed!(
            T,
            bsrgemm(
                h,
                dir,
                none,
                none,
                mi,
                ni,
                ki,
                bdi,
                pa,
                da.descr,
                da.nnz,
                da.val,
                da.ptr,
                da.ind,
                db.descr,
                db.nnz,
                db.val,
                db.ptr,
                db.ind,
                pb,
                dd.descr,
                dd.nnz,
                dd.val,
                dd.ptr,
                dd.ind,
                dc,
                cv,
                pc,
                ci,
                info,
                buf.cast()
            )
        ));
    }
    let (p, i, v) = (get(pc, m + 1), get(ci, nnz as usize), get(cv, nnz as usize * bd * bd));
    assert_eq!(p[m] - p[0], nnz);
    let got = dense_result(m, n, &p, &i, &v, cbase, bd, dircol);
    let ab = matmul(&dense_bsr(&a, &va, bd, dircol), &dense_bsr(&b, &vb, bd, dircol), m * bd, k * bd, n * bd);
    let want = axpby(use_alpha.then_some(alpha), &ab, use_beta.then_some(beta), &dense_bsr(&d, &vd, bd, dircol));
    close(&got, &want, "gemm");
    ok!(rocsparse_destroy_mat_info(info));
    ok!(rocsparse_set_pointer_mode(h, rocsparse_pointer_mode_::rocsparse_pointer_mode_host));
    ok!(rocsparse_destroy_handle(h));
}

fn gemm_all<T: V>() {
    gemm_case::<T>(1, false, true, true, false, false, 1);
    gemm_case::<T>(1, false, true, true, true, false, 2);
    gemm_case::<T>(1, false, true, false, false, true, 3);
    gemm_case::<T>(1, false, false, true, true, false, 4);
    gemm_case::<T>(2, false, true, true, false, false, 5);
    gemm_case::<T>(3, true, true, true, false, true, 6);
    gemm_case::<T>(2, true, true, false, false, false, 7);
}

#[test]
fn csrgemm_and_bsrgemm_match_the_cpu() {
    each_type!(gemm_all);
}

/// csrgeam (bd 1) or bsrgeam.
fn geam_case<T: V>(bd: usize, dircol: bool, device: bool, seed: u64) {
    let Some(h) = setup() else { return };
    let mut r = Rng::new(seed);
    let (m, n) = (12, 10);
    let (a, b) = (Csr::<T>::random(m, n, 0.3, false, seed), Csr::random(m, n, 0.3, false, seed + 1));
    let cbase = (seed % 2) as i32;
    let (da, va) = DevMat::new(&a, 0, bd, &mut r);
    let (db, vb) = DevMat::new(&b, 1, bd, &mut r);
    let (alpha, beta): (T, T) = (r.value(), r.value());
    let dc = descr(cbase as u32);
    let dir = dircol as u32;
    let (pa, pb): (*const T, *const T) = if device {
        ok!(rocsparse_set_pointer_mode(h, rocsparse_pointer_mode_::rocsparse_pointer_mode_device));
        (dev(&[alpha]), dev(&[beta]))
    } else {
        (&alpha, &beta)
    };
    let (mi, ni, bdi) = (m as i32, n as i32, bd as i32);
    let pc = dev(&vec![0i32; m + 1]);
    let nnz_dev = dev(&[0i32]);
    let mut nnz = 0i32;
    let nnz_ptr: *mut i32 = if device { nnz_dev } else { &mut nnz };
    if bd == 1 {
        ok!(rocsparse_csrgeam_nnz(
            h, mi, ni, da.descr, da.nnz, da.ptr, da.ind, db.descr, db.nnz, db.ptr, db.ind, dc, pc, nnz_ptr
        ));
    } else {
        ok!(rocsparse_bsrgeam_nnzb(
            h, dir, mi, ni, bdi, da.descr, da.nnz, da.ptr, da.ind, db.descr, db.nnz, db.ptr, db.ind, dc, pc, nnz_ptr
        ));
    }
    if device {
        nnz = get(nnz_dev, 1)[0];
    }
    let ci = dev(&vec![0i32; nnz.max(1) as usize]);
    let cv = dev(&vec![T::zero(); (nnz as usize * bd * bd).max(1)]);
    if bd == 1 {
        ok!(typed!(
            T,
            csrgeam(
                h, mi, ni, pa, da.descr, da.nnz, da.val, da.ptr, da.ind, pb, db.descr, db.nnz, db.val, db.ptr, db.ind,
                dc, cv, pc, ci
            )
        ));
    } else {
        ok!(typed!(
            T,
            bsrgeam(
                h, dir, mi, ni, bdi, pa, da.descr, da.nnz, da.val, da.ptr, da.ind, pb, db.descr, db.nnz, db.val,
                db.ptr, db.ind, dc, cv, pc, ci
            )
        ));
    }
    let (p, i, v) = (get(pc, m + 1), get(ci, nnz as usize), get(cv, nnz as usize * bd * bd));
    let got = dense_result(m, n, &p, &i, &v, cbase, bd, dircol);
    let want = axpby(Some(alpha), &dense_bsr(&a, &va, bd, dircol), Some(beta), &dense_bsr(&b, &vb, bd, dircol));
    close(&got, &want, "geam");
    ok!(rocsparse_set_pointer_mode(h, rocsparse_pointer_mode_::rocsparse_pointer_mode_host));
    ok!(rocsparse_destroy_handle(h));
}

fn geam_all<T: V>() {
    geam_case::<T>(1, false, false, 1);
    geam_case::<T>(1, false, true, 2);
    geam_case::<T>(2, false, false, 3);
    geam_case::<T>(3, true, true, 4);
}

#[test]
fn csrgeam_and_bsrgeam_match_the_cpu() {
    each_type!(geam_all);
}

#[test]
fn csrgemm_refuses_transposes_and_no_terms() {
    let Some(h) = setup() else { return };
    let a = Csr::<f64>::random(4, 4, 0.5, true, 9);
    let (p, i) = a.based(0);
    let (dp, di) = (dev(&p), dev(&i));
    let d = descr(0);
    let mut info = null_mut();
    ok!(rocsparse_create_mat_info(&mut info));
    let (alpha, mut size) = (1.0f64, 0usize);
    let (none, tr) =
        (rocsparse_operation_::rocsparse_operation_none, rocsparse_operation_::rocsparse_operation_transpose);
    let nnz = a.nnz() as i32;
    let s = unsafe {
        rocsparse_dcsrgemm_buffer_size(
            h,
            tr,
            none,
            4,
            4,
            4,
            &alpha,
            d,
            nnz,
            dp,
            di,
            d,
            nnz,
            dp,
            di,
            null(),
            d,
            0,
            null(),
            null(),
            info,
            &mut size,
        )
    };
    assert_eq!(s, rocsparse_status_::rocsparse_status_not_implemented);
    let s = unsafe {
        rocsparse_dcsrgemm_buffer_size(
            h,
            none,
            none,
            4,
            4,
            4,
            null(),
            d,
            nnz,
            dp,
            di,
            d,
            nnz,
            dp,
            di,
            null(),
            d,
            0,
            null(),
            null(),
            info,
            &mut size,
        )
    };
    assert_eq!(s, rocsparse_status_::rocsparse_status_invalid_pointer);
    // A product with nothing to add or multiply is empty.
    ok!(rocsparse_dcsrgemm_buffer_size(
        h,
        none,
        none,
        4,
        4,
        0,
        &alpha,
        d,
        nnz,
        dp,
        di,
        d,
        nnz,
        dp,
        di,
        null(),
        d,
        0,
        null(),
        null(),
        info,
        &mut size
    ));
    assert_eq!(size, 0);
    let pc = dev(&[7i32; 5]);
    let mut nnz_c = -1;
    ok!(rocsparse_csrgemm_nnz(
        h,
        none,
        none,
        4,
        4,
        0,
        d,
        nnz,
        dp,
        di,
        d,
        nnz,
        dp,
        di,
        d,
        0,
        null(),
        null(),
        d,
        pc,
        &mut nnz_c,
        info,
        null_mut()
    ));
    assert_eq!((nnz_c, get(pc, 5)), (0, vec![0; 5]));
    let mut info2 = null_mut();
    ok!(rocsparse_create_mat_info(&mut info2));
    let s = unsafe {
        rocsparse_csrgemm_nnz(
            h,
            none,
            none,
            4,
            4,
            4,
            d,
            nnz,
            dp,
            di,
            d,
            nnz,
            dp,
            di,
            d,
            0,
            null(),
            null(),
            d,
            null_mut(),
            &mut nnz_c,
            info2,
            null_mut(),
        )
    };
    assert_eq!(s, rocsparse_status_::rocsparse_status_invalid_pointer, "no buffer size asked with this info");
    ok!(rocsparse_destroy_handle(h));
}

/// C = A B + D with B's and D's rows holding their columns out of order (rocSPARSE's hashed rows take them so), and
/// rows of C wider than its other rows by far; C's rows come out sorted, the buffer's size from the dimensions alone.
#[test]
fn csrgemm_takes_unsorted_rows_and_sizes_its_buffer_from_dimensions() {
    let Some(h) = setup() else { return };
    let (m, k, n) = (6usize, 40usize, 300usize);
    let mut r = Rng::new(5);
    // A: row 0 full (a wide row of C), the others sparse; B: random rows, reversed; D: a reversed diagonal band.
    let a = Csr::<f64>::random(m, k, 0.15, false, 21);
    let mut ap = vec![0i32];
    let (mut ai, mut av) = (Vec::new(), Vec::new());
    for row in 0..m {
        for c in 0..k {
            let x = a.dense()[row * k + c];
            if row == 0 || x != 0.0 {
                ai.push(c as i32);
                av.push(if x != 0.0 { x } else { 1.0 });
            }
        }
        ap.push(ai.len() as i32);
    }
    let b = Csr::<f64>::random(k, n, 0.05, false, 22);
    let mut bi = b.ind.clone();
    let mut bv = b.val.clone();
    for row in 0..k {
        let (s, e) = (b.ptr[row] as usize, b.ptr[row + 1] as usize);
        bi[s..e].reverse();
        bv[s..e].reverse();
    }
    let dpos: Vec<i32> = (0..=m as i32).map(|x| 2 * x).collect();
    let di: Vec<i32> = (0..m as i32).flat_map(|x| [x + 1, x]).collect();
    let dv: Vec<f64> = (0..2 * m).map(|_| r.value()).collect();
    let mut want = vec![0.0; m * n];
    for row in 0..m {
        for x in ap[row] as usize..ap[row + 1] as usize {
            let kk = ai[x] as usize;
            for y in b.ptr[kk] as usize..b.ptr[kk + 1] as usize {
                want[row * n + bi[y] as usize] += av[x] * bv[y];
            }
        }
        for x in dpos[row] as usize..dpos[row + 1] as usize {
            want[row * n + di[x] as usize] += dv[x];
        }
    }
    let d = descr(0);
    let mut info = null_mut();
    ok!(rocsparse_create_mat_info(&mut info));
    let none = rocsparse_operation_::rocsparse_operation_none;
    let (alpha, beta) = (1.0f64, 1.0f64);
    let (pa, pai, pav) = (dev(&ap), dev(&ai), dev(&av));
    let (pb, pbi, pbv) = (dev(&b.ptr), dev(&bi), dev(&bv));
    let (pd, pdi, pdv) = (dev(&dpos), dev(&di), dev(&dv));
    let (mi, ni, ki, na, nb, nd) = (m as i32, n as i32, k as i32, ai.len() as i32, bi.len() as i32, di.len() as i32);
    let mut size = 0usize;
    ok!(rocsparse_dcsrgemm_buffer_size(
        h, none, none, mi, ni, ki, &alpha, d, na, pa, pai, d, nb, pb, pbi, &beta, d, nd, pd, pdi, info, &mut size
    ));
    // The same dimensions and counts over other columns ask for the same buffer.
    let mut other = 0usize;
    let zi = dev(&vec![0i32; ai.len()]);
    ok!(rocsparse_dcsrgemm_buffer_size(
        h, none, none, mi, ni, ki, &alpha, d, na, pa, zi, d, nb, pb, pbi, &beta, d, nd, pd, pdi, info, &mut other
    ));
    assert_eq!(size, other);
    ok!(rocsparse_dcsrgemm_buffer_size(
        h, none, none, mi, ni, ki, &alpha, d, na, pa, pai, d, nb, pb, pbi, &beta, d, nd, pd, pdi, info, &mut size
    ));
    let buf = dev(&vec![0u8; size.max(1)]);
    let pc = dev(&vec![0i32; m + 1]);
    let mut nnz = 0i32;
    ok!(rocsparse_csrgemm_nnz(
        h,
        none,
        none,
        mi,
        ni,
        ki,
        d,
        na,
        pa,
        pai,
        d,
        nb,
        pb,
        pbi,
        d,
        nd,
        pd,
        pdi,
        d,
        pc,
        &mut nnz,
        info,
        buf.cast()
    ));
    let (ci, cv) = (dev(&vec![0i32; nnz as usize]), dev(&vec![0.0f64; nnz as usize]));
    ok!(rocsparse_dcsrgemm(
        h,
        none,
        none,
        mi,
        ni,
        ki,
        &alpha,
        d,
        na,
        pav,
        pa,
        pai,
        d,
        nb,
        pbv,
        pb,
        pbi,
        &beta,
        d,
        nd,
        pdv,
        pd,
        pdi,
        d,
        cv,
        pc,
        ci,
        info,
        buf.cast()
    ));
    let (p, i, v) = (get(pc, m + 1), get(ci, nnz as usize), get(cv, nnz as usize));
    let mut got = vec![0.0; m * n];
    for row in 0..m {
        let cols = &i[p[row] as usize..p[row + 1] as usize];
        assert!(cols.windows(2).all(|w| w[0] < w[1]), "row {row} sorted and distinct");
        for (x, &c) in cols.iter().enumerate() {
            got[row * n + c as usize] = v[p[row] as usize + x];
        }
    }
    close(&got, &want, "csrgemm");
    ok!(rocsparse_destroy_mat_info(info));
    ok!(rocsparse_destroy_handle(h));
}
