#![allow(clippy::macro_metavars_in_unsafe)] // ok! wraps the call it checks
//! zlocm's rocSPARSE level 3 functions against the CPU. Each test returns early, passing, when there is no CUDA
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

/// A random dense B for `op(B)` of `inner` x `n` (stored `inner` x `n`, or `n` x `inner` when transposed) with
/// leading dimension 2 above its rows, and `op(B)` column-major with leading dimension `inner`.
fn dense_b<T: V>(r: &mut Rng, trans: u32, inner: usize, n: usize) -> (Vec<T>, usize, Vec<T>) {
    let (rows, cols) = if trans == 0 { (inner, n) } else { (n, inner) };
    let ldb = rows + 2;
    let b: Vec<T> = r.values(ldb * cols);
    let mut opb = vec![T::zero(); inner * n];
    for j in 0..n {
        for p in 0..inner {
            let v = if trans == 0 { b[j * ldb + p] } else { b[p * ldb + j] };
            opb[j * inner + p] = if trans == 2 { v.conj() } else { v };
        }
    }
    (b, ldb, opb)
}

fn csrmms<T: V>() {
    let Some(h) = setup() else { return };
    let mut r = Rng::new(21);
    let (m, k, n) = (19, 23, 7);
    let a = Csr::<T>::random(m, k, 0.25, false, 22);
    for base in [0u32, 1] {
        let d = descr(base);
        let (p, i) = a.based(base as i32);
        let (dp, di, dv) = (dev(&p), dev(&i), dev(&a.val));
        for ta in [0u32, 1, 2] {
            for tb in [0u32, 1, 2] {
                let (opa, rows, inner) = op(&a.dense(), m, k, ta);
                let (b, ldb, opb) = dense_b::<T>(&mut r, tb, inner, n);
                let ldc = rows + 1;
                let c: Vec<T> = r.values(ldc * n);
                let (alpha, beta): (T, T) = (r.value(), if tb == 1 { T::zero() } else { r.value() });
                let want = mm(&opa, rows, inner, alpha, &opb, inner, n, beta, &c, ldc);
                let (db, dc) = (dev(&b), dev(&c));
                let device = base == 1 && ta == 0 && tb == 0;
                ok!(rocsparse_set_pointer_mode(h, device as u32));
                let (da, dbt) = (dev(&[alpha]), dev(&[beta]));
                let (pa, pb) =
                    if device { (da as *const T, dbt as *const T) } else { (&alpha as *const T, &beta as *const T) };
                let (oa, ob): (u32, u32) = (111 + ta, 111 + tb);
                ok!(typed!(
                    T,
                    csrmm(
                        h,
                        oa,
                        ob,
                        m as i32,
                        n as i32,
                        k as i32,
                        a.nnz() as i32,
                        pa,
                        d,
                        dv,
                        dp,
                        di,
                        db,
                        ldb as i32,
                        pb,
                        dc,
                        ldc as i32
                    )
                ));
                ok!(rocsparse_set_pointer_mode(h, 0));
                close(&get(dc, ldc * n), &want, &format!("csrmm trans {ta}{tb} base {base}"));
                get(db, 0);
                get(da, 0);
                get(dbt, 0);
            }
        }
        get(dp, 0);
        get(di, 0);
        get(dv, 0);
        ok!(rocsparse_destroy_mat_descr(d));
    }
    // m == 0 scales C (k x n, A transposed) by beta; a small ldc is an invalid size; symmetric matrices are not implemented.
    let d = descr(0);
    let (alpha, beta) = (T::one(), T::new(3.0, 0.0));
    let (pa, pb) = (&alpha as *const T, &beta as *const T);
    let dc = dev(&[T::one(); 6]);
    ok!(typed!(
        T,
        csrmm(h, 112, 111, 0, 3, 2, 0, pa, d, null::<T>(), null::<i32>(), null::<i32>(), null::<T>(), 1, pb, dc, 2)
    ));
    close(&get(dc, 6), &[beta; 6], "csrmm quick return");
    let (p, i) = a.based(0);
    let (dp, di, dv, dc) = (dev(&p), dev(&i), dev(&a.val), dev(&vec![T::zero(); m * n]));
    let db = dev(&vec![T::zero(); k * n]);
    let s = typed!(
        T,
        csrmm(
            h,
            111,
            111,
            m as i32,
            n as i32,
            k as i32,
            a.nnz() as i32,
            pa,
            d,
            dv,
            dp,
            di,
            db,
            k as i32,
            pb,
            dc,
            (m - 1) as i32
        )
    );
    assert_eq!(s, rocsparse_status_invalid_size);
    ok!(rocsparse_set_mat_type(d, 1));
    let s = typed!(
        T,
        csrmm(
            h,
            111,
            111,
            m as i32,
            n as i32,
            k as i32,
            a.nnz() as i32,
            pa,
            d,
            dv,
            dp,
            di,
            db,
            k as i32,
            pb,
            dc,
            m as i32
        )
    );
    assert_eq!(s, rocsparse_status_not_implemented);
    for q in [dp, di] {
        get(q, 0);
    }
    get(dv, 0);
    get(dc, 0);
    get(db, 0);
    ok!(rocsparse_destroy_mat_descr(d));
}

#[test]
fn csrmm_matches_the_cpu() {
    each_type!(csrmms);
}

fn bsrmms<T: V>() {
    let Some(h) = setup() else { return };
    let mut r = Rng::new(23);
    let n = 5;
    // (row block dim, column block dim, base, direction); square blocks also go through bsrmm.
    for (rbd, cbd, base, dir) in [(3usize, 3usize, 0u32, 0u32), (2, 2, 1, 1), (1, 1, 0, 0), (2, 3, 1, 0), (3, 2, 0, 1)]
    {
        let (mb, kb) = (6, 5);
        let a = Bsr::<T>::random(mb, kb, rbd, cbd, 0.35, 24 + rbd as u64);
        let (m, k) = (mb * rbd, kb * cbd);
        let dense = a.dense(dir);
        let d = descr(base);
        let (p, i) = a.based(base as i32);
        let (dp, di, dv) = (dev(&p), dev(&i), dev(&a.val));
        for tb in [0u32, 1] {
            let ob: u32 = 111 + tb;
            let (b, ldb, opb) = dense_b::<T>(&mut r, tb, k, n);
            let ldc = m + 3;
            let c: Vec<T> = r.values(ldc * n);
            for (alpha, beta) in [(r.value::<T>(), r.value::<T>()), (r.value(), T::zero())] {
                let want = mm(&dense, m, k, alpha, &opb, k, n, beta, &c, ldc);
                let (db, dc) = (dev(&b), dev(&c));
                let (pa, pb) = (&alpha as *const T, &beta as *const T);
                let nnzb = a.nnzb() as i32;
                if rbd == cbd {
                    ok!(typed!(
                        T,
                        bsrmm(
                            h, dir, 111, ob, mb as i32, n as i32, kb as i32, nnzb, pa, d, dv, dp, di, rbd as i32, db,
                            ldb as i32, pb, dc, ldc as i32
                        )
                    ));
                    close(&get(dc, ldc * n), &want, &format!("bsrmm {rbd} dir {dir} trans {tb}"));
                }
                let dc = dev(&c);
                ok!(typed!(
                    T,
                    gebsrmm(
                        h, dir, 111, ob, mb as i32, n as i32, kb as i32, nnzb, pa, d, dv, dp, di, rbd as i32,
                        cbd as i32, db, ldb as i32, pb, dc, ldc as i32
                    )
                ));
                close(&get(dc, ldc * n), &want, &format!("gebsrmm {rbd}x{cbd} dir {dir} trans {tb}"));
                get(db, 0);
            }
        }
        // A transposed A and a conjugated B are not implemented.
        let (alpha, beta) = (T::one(), T::one());
        let (pa, pb) = (&alpha as *const T, &beta as *const T);
        let s = typed!(
            T,
            bsrmm(
                h,
                dir,
                112,
                111,
                mb as i32,
                n as i32,
                kb as i32,
                a.nnzb() as i32,
                pa,
                d,
                dv,
                dp,
                di,
                rbd as i32,
                null::<T>(),
                1,
                pb,
                null_mut::<T>(),
                1
            )
        );
        assert_eq!(s, rocsparse_status_not_implemented);
        let s = typed!(
            T,
            gebsrmm(
                h,
                dir,
                111,
                113,
                mb as i32,
                n as i32,
                kb as i32,
                a.nnzb() as i32,
                pa,
                d,
                dv,
                dp,
                di,
                rbd as i32,
                cbd as i32,
                null::<T>(),
                1,
                pb,
                null_mut::<T>(),
                1
            )
        );
        assert_eq!(s, rocsparse_status_not_implemented);
        get(dp, 0);
        get(di, 0);
        get(dv, 0);
        ok!(rocsparse_destroy_mat_descr(d));
    }
}

#[test]
fn bsrmm_and_gebsrmm_match_the_cpu() {
    each_type!(bsrmms);
}

fn gemmis<T: V>() {
    let Some(h) = setup() else { return };
    let mut r = Rng::new(25);
    let (m, n, k) = (17, 13, 21);
    let lda = m + 2;
    let a: Vec<T> = r.values(lda * k);
    // B is n x k (CSR); C = alpha * A * B^T + beta * C.
    let b = Csr::<T>::random(n, k, 0.3, false, 26);
    let bd = b.dense();
    let mut bt = vec![T::zero(); k * n];
    for j in 0..n {
        for p in 0..k {
            bt[j * k + p] = bd[j * k + p];
        }
    }
    let mut arow = vec![T::zero(); m * k];
    for i in 0..m {
        for p in 0..k {
            arow[i * k + p] = a[p * lda + i];
        }
    }
    for base in [0u32, 1] {
        let d = descr(base);
        let (p, i) = b.based(base as i32);
        let (dp, di, dv, da) = (dev(&p), dev(&i), dev(&b.val), dev(&a));
        let ldc = m + 1;
        let c: Vec<T> = r.values(ldc * n);
        let (alpha, beta): (T, T) = (r.value(), if base == 1 { T::zero() } else { r.value() });
        let device = base == 1;
        ok!(rocsparse_set_pointer_mode(h, device as u32));
        let (dal, dbe) = (dev(&[alpha]), dev(&[beta]));
        let (pa, pb) =
            if device { (dal as *const T, dbe as *const T) } else { (&alpha as *const T, &beta as *const T) };
        let dc = dev(&c);
        ok!(typed!(
            T,
            gemmi(
                h,
                111,
                112,
                m as i32,
                n as i32,
                k as i32,
                b.nnz() as i32,
                pa,
                da,
                lda as i32,
                d,
                dv,
                dp,
                di,
                pb,
                dc,
                ldc as i32
            )
        ));
        ok!(rocsparse_set_pointer_mode(h, 0));
        close(&get(dc, ldc * n), &mm(&arow, m, k, alpha, &bt, k, n, beta, &c, ldc), &format!("gemmi base {base}"));
        // Only A not transposed and B transposed are implemented.
        let s = typed!(
            T,
            gemmi(
                h,
                111,
                111,
                m as i32,
                n as i32,
                k as i32,
                b.nnz() as i32,
                &alpha as *const T,
                da,
                lda as i32,
                d,
                dv,
                dp,
                di,
                &beta as *const T,
                null_mut::<T>(),
                ldc as i32
            )
        );
        assert_eq!(s, rocsparse_status_not_implemented);
        for q in [dp, di] {
            get(q, 0);
        }
        get(dv, 0);
        get(da, 0);
        get(dal, 0);
        get(dbe, 0);
        ok!(rocsparse_destroy_mat_descr(d));
    }
}

#[test]
fn gemmi_matches_the_cpu() {
    each_type!(gemmis);
}
