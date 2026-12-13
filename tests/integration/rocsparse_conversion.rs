//! zlocm's rocSPARSE format conversions, sorts and permutations against the CPU. Each test fails
//! when there is no CUDA device or no cuSPARSE.
#![allow(clippy::macro_metavars_in_unsafe)] // ok! wraps the call it checks

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/sparse.rs"]
mod sparse;

use sparse::*;
use std::ptr::{null, null_mut};

const ROW: u32 = rocsparse_direction_::rocsparse_direction_row;
const COL: u32 = rocsparse_direction_::rocsparse_direction_column;
const NUMERIC: u32 = rocsparse_action_::rocsparse_action_numeric;
const SYMBOLIC: u32 = rocsparse_action_::rocsparse_action_symbolic;

/// A matrix's entries as (row, column, value) triplets in row order.
fn triplets<T: V>(a: &Csr<T>) -> Vec<(i32, i32, T)> {
    (0..a.m)
        .flat_map(|i| (a.ptr[i]..a.ptr[i + 1]).map(move |k| (i as i32, a.ind[k as usize], a.val[k as usize])))
        .collect()
}

/// The CSC arrays (column pointers, row indices, values) of `a`, rows ascending within each column.
fn csc<T: V>(a: &Csr<T>) -> (Vec<i32>, Vec<i32>, Vec<T>) {
    let mut t = triplets(a);
    t.sort_by_key(|&(i, j, _)| (j, i));
    let mut ptr = vec![0i32; a.n + 1];
    for &(_, j, _) in &t {
        ptr[j as usize + 1] += 1;
    }
    for j in 0..a.n {
        ptr[j + 1] += ptr[j];
    }
    (ptr, t.iter().map(|x| x.0).collect(), t.iter().map(|x| x.2).collect())
}

/// `a` column-major with leading dimension `ld`, the padding rows holding `pad`.
fn colmajor<T: V>(a: &Csr<T>, ld: usize, pad: T) -> Vec<T> {
    let d = a.dense();
    let mut c = vec![pad; ld * a.n];
    for i in 0..a.m {
        for j in 0..a.n {
            c[i + j * ld] = d[i * a.n + j];
        }
    }
    c
}

fn add(v: &[i32], b: i32) -> Vec<i32> {
    v.iter().map(|x| x + b).collect()
}

/// A general BSR form of `a` (`rbd` x `cbd` blocks, `dir` their layout): row pointers, block columns, values.
fn gebsr<T: V>(a: &Csr<T>, rbd: usize, cbd: usize, dir: u32) -> (Vec<i32>, Vec<i32>, Vec<T>) {
    let (mb, d) = (a.m.div_ceil(rbd), a.dense());
    let (mut ptr, mut ind, mut val) = (vec![0i32], vec![], vec![]);
    for bi in 0..mb {
        let mut cols: Vec<usize> = (bi * rbd..((bi + 1) * rbd).min(a.m))
            .flat_map(|i| (a.ptr[i]..a.ptr[i + 1]).map(|k| a.ind[k as usize] as usize / cbd))
            .collect();
        cols.sort();
        cols.dedup();
        for bj in cols {
            ind.push(bj as i32);
            for x in 0..rbd * cbd {
                let (r, c) = if dir == ROW { (x / cbd, x % cbd) } else { (x % rbd, x / rbd) };
                let (i, j) = (bi * rbd + r, bj * cbd + c);
                val.push(if i < a.m && j < a.n { d[i * a.n + j] } else { T::zero() });
            }
        }
        ptr.push(ind.len() as i32);
    }
    (ptr, ind, val)
}

/// The dense row-major matrix (`mb * rbd` x `nb * cbd`) of a general BSR matrix.
#[allow(clippy::too_many_arguments)]
fn gebsr_dense<T: V>(
    ptr: &[i32],
    ind: &[i32],
    val: &[T],
    nb: usize,
    rbd: usize,
    cbd: usize,
    dir: u32,
    base: i32,
) -> Vec<T> {
    let mb = ptr.len() - 1;
    let n = nb * cbd;
    let mut d = vec![T::zero(); mb * rbd * n];
    for bi in 0..mb {
        for b in (ptr[bi] - base) as usize..(ptr[bi + 1] - base) as usize {
            let bj = (ind[b] - base) as usize;
            for x in 0..rbd * cbd {
                let (r, c) = if dir == ROW { (x / cbd, x % cbd) } else { (x % rbd, x / rbd) };
                d[(bi * rbd + r) * n + bj * cbd + c] = val[b * rbd * cbd + x];
            }
        }
    }
    d
}

/// `a` padded with zero rows and columns to `m` x `n`, row-major.
fn padded<T: V>(a: &Csr<T>, m: usize, n: usize) -> Vec<T> {
    let d = a.dense();
    let mut p = vec![T::zero(); m * n];
    for i in 0..a.m {
        p[i * n..i * n + a.n].copy_from_slice(&d[i * a.n..(i + 1) * a.n]);
    }
    p
}

fn csr2csc<T: V>() {
    let Some(h) = setup() else { return };
    let a = Csr::<T>::random(13, 17, 0.3, false, 2);
    let (cptr, crow, cval) = csc(&a);
    let nnz = a.nnz();
    for base in [0, 1] {
        let (ptr, ind) = a.based(base);
        let mut size = 0usize;
        ok!(rocsparse_csr2csc_buffer_size(h, 13, 17, nnz as i32, dev(&ptr), dev(&ind), NUMERIC, &mut size));
        let buf = dev(&vec![0u8; size.max(1)]);
        for action in [NUMERIC, SYMBOLIC] {
            let (dp, di, dv) = (dev(&ptr), dev(&ind), dev(&a.val));
            let (op, oi, ov) = (dev(&[0i32; 18]), dev(&vec![0i32; nnz]), dev(&vec![T::zero(); nnz]));
            ok!(typed!(T, csr2csc(h, 13, 17, nnz as i32, dv, dp, di, ov, oi, op, action, base as u32, buf)));
            assert_eq!(get(op, 18), add(&cptr, base), "csr2csc col_ptr");
            assert_eq!(get(oi, nnz), add(&crow, base), "csr2csc row_ind");
            let v = get(ov, nnz);
            if action == NUMERIC {
                close(&v, &cval, "csr2csc val");
            }
            for p in [dp as *mut u8, di as _, dv as _] {
                get(p, 0);
            }
        }
        get(buf, 0);
        // No entries: the column pointers hold the base.
        let op = dev(&[7i32; 18]);
        ok!(typed!(
            T,
            csr2csc(
                h,
                13,
                17,
                0,
                null::<T>(),
                dev(&[base; 14]),
                null::<i32>(),
                null_mut::<T>(),
                null_mut::<i32>(),
                op,
                NUMERIC,
                base as u32,
                null_mut::<u8>()
            )
        ));
        assert_eq!(get(op, 18), vec![base; 18]);
    }
}

#[test]
fn csr2csc_matches_the_cpu() {
    each_type!(csr2csc);
}

#[test]
fn coo_and_csr_row_indices() {
    let Some(h) = setup() else { return };
    let a = Csr::<f64>::random(20, 9, 0.3, false, 3);
    let rows: Vec<i32> = triplets(&a).iter().map(|t| t.0).collect();
    let nnz = a.nnz() as i32;
    for base in [0, 1] {
        let (ptr, _) = a.based(base);
        let coo = dev(&vec![0i32; nnz as usize]);
        ok!(rocsparse_csr2coo(h, dev(&ptr), nnz, 20, coo, base as u32));
        assert_eq!(get(coo, nnz as usize), add(&rows, base));
        let p = dev(&[0i32; 21]);
        ok!(rocsparse_coo2csr(h, dev(&add(&rows, base)), nnz, 20, p, base as u32));
        assert_eq!(get(p, 21), ptr);
    }
    assert_eq!(unsafe { rocsparse_coo2csr(h, null(), nnz, 20, null_mut(), 0) }, rocsparse_status_invalid_pointer);
    assert_eq!(unsafe { rocsparse_csr2coo(h, null(), 1, -1, null_mut(), 0) }, rocsparse_status_invalid_size);
    assert_eq!(unsafe { rocsparse_coo2csr(h, null(), 0, 0, null_mut(), 2) }, rocsparse_status_invalid_value);
    assert_eq!(unsafe { rocsparse_csr2coo(null_mut(), null(), 0, 0, null_mut(), 0) }, rocsparse_status_invalid_handle);
}

fn to_dense<T: V>() {
    let Some(h) = setup() else { return };
    let (m, n, ld) = (11usize, 7usize, 14usize);
    let a = Csr::<T>::random(m, n, 0.35, false, 4);
    let pad = T::new(9.0, 9.0);
    let want = colmajor(&a, ld, pad);
    let (cptr, crow, cval) = csc(&a);
    let t = triplets(&a);
    let nnz = a.nnz();
    for base in [0, 1] {
        let d = descr(base as u32);
        let (ptr, ind) = a.based(base);
        let out = dev(&vec![pad; ld * n]);
        ok!(typed!(T, csr2dense(h, m, n, d, dev(&a.val), dev(&ptr), dev(&ind), out, ld)));
        close(&get(out, ld * n), &want, "csr2dense");
        let out = dev(&vec![pad; ld * n]);
        ok!(typed!(T, csc2dense(h, m, n, d, dev(&cval), dev(&add(&cptr, base)), dev(&add(&crow, base)), out, ld)));
        close(&get(out, ld * n), &want, "csc2dense");
        // COO in reverse order.
        let (mut r, mut c, mut v): (Vec<i32>, Vec<i32>, Vec<T>) = (vec![], vec![], vec![]);
        for &(i, j, x) in t.iter().rev() {
            r.push(i + base);
            c.push(j + base);
            v.push(x);
        }
        let out = dev(&vec![pad; ld * n]);
        ok!(typed!(T, coo2dense(h, m, n, nnz, d, dev(&v), dev(&r), dev(&c), out, ld)));
        close(&get(out, ld * n), &want, "coo2dense");
        unsafe { rocsparse_destroy_mat_descr(d) };
    }
    // ld < m, a non-general matrix, unsorted storage.
    let d = descr(0);
    let short = m - 1;
    let s = typed!(T, csr2dense(h, m, n, d, null::<T>(), null::<i32>(), null::<i32>(), null_mut::<T>(), short));
    assert_eq!(s, rocsparse_status_invalid_size);
    ok!(rocsparse_set_mat_type(d, rocsparse_matrix_type_::rocsparse_matrix_type_symmetric));
    let s = typed!(T, csc2dense(h, m, n, d, null::<T>(), null::<i32>(), null::<i32>(), null_mut::<T>(), m));
    assert_eq!(s, rocsparse_status_not_implemented);
    ok!(rocsparse_set_mat_type(d, rocsparse_matrix_type_::rocsparse_matrix_type_general));
    ok!(rocsparse_set_mat_storage_mode(d, rocsparse_storage_mode_::rocsparse_storage_mode_unsorted));
    let s = typed!(T, csr2dense(h, m, n, d, null::<T>(), null::<i32>(), null::<i32>(), null_mut::<T>(), m));
    assert_eq!(s, rocsparse_status_requires_sorted_storage);
    // Quick return: nothing to read.
    ok!(typed!(T, csr2dense(h, 0, n, d, null::<T>(), null::<i32>(), null::<i32>(), null_mut::<T>(), 0)));
    unsafe { rocsparse_destroy_mat_descr(d) };
}

#[test]
fn sparse_to_dense_matches_the_cpu() {
    each_type!(to_dense);
}

fn from_dense<T: V>() {
    let Some(h) = setup() else { return };
    let (m, n, ld) = (9usize, 12usize, 10usize);
    let a = Csr::<T>::random(m, n, 0.3, false, 5);
    let dense = colmajor(&a, ld, T::new(5.0, 5.0));
    let (cptr, crow, cval) = csc(&a);
    let t = triplets(&a);
    let nnz = a.nnz();
    let row_counts: Vec<i32> = (0..m).map(|i| a.ptr[i + 1] - a.ptr[i]).collect();
    let col_counts: Vec<i32> = (0..n).map(|j| cptr[j + 1] - cptr[j]).collect();
    for base in [0, 1] {
        let d = descr(base as u32);
        let da = dev(&dense);
        // nnz: counts per row and column and the total.
        for (dir, want) in [(ROW, &row_counts), (COL, &col_counts)] {
            let counts = dev(&vec![0i32; want.len()]);
            let mut total = 0i32;
            ok!(typed!(T, nnz(h, dir, m, n, d, da, ld, counts, &mut total as *mut i32)));
            assert_eq!(&get(counts, want.len()), want, "nnz counts");
            assert_eq!(total, nnz as i32, "nnz total");
        }
        let (ptr, ind) = a.based(base);
        let (op, oi, ov) = (dev(&vec![0i32; m + 1]), dev(&vec![0i32; nnz]), dev(&vec![T::zero(); nnz]));
        ok!(typed!(T, dense2csr(h, m, n, d, da, ld, dev(&row_counts), ov, op, oi)));
        assert_eq!(get(op, m + 1), ptr, "dense2csr ptr");
        assert_eq!(get(oi, nnz), ind, "dense2csr ind");
        close(&get(ov, nnz), &a.val, "dense2csr val");
        let (op, oi, ov) = (dev(&vec![0i32; n + 1]), dev(&vec![0i32; nnz]), dev(&vec![T::zero(); nnz]));
        ok!(typed!(T, dense2csc(h, m, n, d, da, ld, dev(&col_counts), ov, op, oi)));
        assert_eq!(get(op, n + 1), add(&cptr, base), "dense2csc ptr");
        assert_eq!(get(oi, nnz), add(&crow, base), "dense2csc ind");
        close(&get(ov, nnz), &cval, "dense2csc val");
        let (or, oc, ov) = (dev(&vec![0i32; nnz]), dev(&vec![0i32; nnz]), dev(&vec![T::zero(); nnz]));
        ok!(typed!(T, dense2coo(h, m, n, d, da, ld, dev(&row_counts), ov, or, oc)));
        assert_eq!(get(or, nnz), t.iter().map(|x| x.0 + base).collect::<Vec<_>>(), "dense2coo rows");
        assert_eq!(get(oc, nnz), t.iter().map(|x| x.1 + base).collect::<Vec<_>>(), "dense2coo columns");
        close(&get(ov, nnz), &a.val, "dense2coo val");
        // Quick return: the pointers hold the base.
        let op = dev(&[7i32; 4]);
        ok!(typed!(T, dense2csr(h, 3, 0, d, null::<T>(), 3, null::<i32>(), null_mut::<T>(), op, null_mut::<i32>())));
        assert_eq!(get(op, 4), vec![base; 4]);
        get(da, 0);
        unsafe { rocsparse_destroy_mat_descr(d) };
    }
    let d = descr(0);
    let mut total = 5i32;
    ok!(typed!(T, nnz(h, ROW, 0, n, d, null::<T>(), 1, null_mut::<i32>(), &mut total as *mut i32)));
    assert_eq!(total, 0);
    let s = typed!(T, nnz(h, 7, m, n, d, null::<T>(), ld, null_mut::<i32>(), &mut total as *mut i32));
    assert_eq!(s, rocsparse_status_invalid_value);
    let s = typed!(
        T,
        dense2csc(h, m, n, d, null::<T>(), ld, null::<i32>(), null_mut::<T>(), null_mut::<i32>(), null_mut::<i32>())
    );
    assert_eq!(s, rocsparse_status_invalid_pointer);
    unsafe { rocsparse_destroy_mat_descr(d) };
}

#[test]
fn dense_to_sparse_matches_the_cpu() {
    each_type!(from_dense);
}

fn bsr<T: V>() {
    let Some(h) = setup() else { return };
    let (m, n, bd) = (10usize, 11usize, 3usize);
    let a = Csr::<T>::random(m, n, 0.25, false, 6);
    let (mb, nb) = (m.div_ceil(bd), n.div_ceil(bd));
    for dir in [ROW, COL] {
        let (bptr, bind, bval) = gebsr(&a, bd, bd, dir);
        let nnzb = bind.len();
        for (cb, bb) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
            let (cd, bdsc) = (descr(cb as u32), descr(bb as u32));
            let (ptr, ind) = a.based(cb);
            let (dp, di, dv) = (dev(&ptr), dev(&ind), dev(&a.val));
            let (op, mut total) = (dev(&vec![0i32; mb + 1]), 0i32);
            ok!(rocsparse_csr2bsr_nnz(h, dir, m as i32, n as i32, cd, dp, di, bd as i32, bdsc, op, &mut total));
            assert_eq!(total as usize, nnzb, "csr2bsr_nnz");
            let (oi, ov) = (dev(&vec![0i32; nnzb]), dev(&vec![T::zero(); nnzb * bd * bd]));
            ok!(typed!(T, csr2bsr(h, dir, m, n, cd, dv, dp, di, bd, bdsc, ov, op, oi)));
            let (gp, gi, gv) = (get(op, mb + 1), get(oi, nnzb), get(ov, nnzb * bd * bd));
            assert_eq!(gp, add(&bptr, bb), "csr2bsr ptr");
            assert_eq!(gi, add(&bind, bb), "csr2bsr ind");
            close(&gv, &bval, "csr2bsr val");
            // Back to CSR: every entry of every block.
            let nnz = nnzb * bd * bd;
            let (bp, bi, bv) = (dev(&gp), dev(&gi), dev(&gv));
            let (rp, ri, rv) = (dev(&vec![0i32; mb * bd + 1]), dev(&vec![0i32; nnz]), dev(&vec![T::zero(); nnz]));
            ok!(typed!(T, bsr2csr(h, dir, mb, nb, bdsc, bv, bp, bi, bd, cd, rv, rp, ri)));
            let (rp, ri, rv) = (get(rp, mb * bd + 1), get(ri, nnz), get(rv, nnz));
            let back = Csr { m: mb * bd, n: nb * bd, ptr: add(&rp, -cb), ind: add(&ri, -cb), val: rv };
            close(&back.dense(), &padded(&a, mb * bd, nb * bd), "bsr2csr");
            for p in [dp as *mut u8, di as _, dv as _, bp as _, bi as _, bv as _] {
                get(p, 0);
            }
            unsafe {
                rocsparse_destroy_mat_descr(cd);
                rocsparse_destroy_mat_descr(bdsc);
            }
        }
    }
    let d = descr(0);
    let s = typed!(
        T,
        bsr2csr(
            h,
            ROW,
            1,
            1,
            d,
            null::<T>(),
            dev(&[0i32, 1]),
            null::<i32>(),
            300,
            d,
            null_mut::<T>(),
            dev(&[0i32; 301]),
            null_mut::<i32>()
        )
    );
    assert_eq!(s, rocsparse_status_invalid_pointer, "bsr2csr null values come before the block size limit");
    let s = typed!(
        T,
        bsr2csr(
            h,
            ROW,
            1,
            1,
            d,
            null::<T>(),
            null::<i32>(),
            null::<i32>(),
            0,
            d,
            null_mut::<T>(),
            null_mut::<i32>(),
            null_mut::<i32>()
        )
    );
    assert_eq!(s, rocsparse_status_invalid_size);
    let mut total = 3i32;
    let p = dev(&[9i32; 3]);
    ok!(rocsparse_csr2bsr_nnz(h, ROW, 0, 4, d, null(), null(), 2, d, p, &mut total));
    assert_eq!((total, get(p, 1)), (0, vec![0]));
    unsafe { rocsparse_destroy_mat_descr(d) };
}

#[test]
fn bsr_conversions_match_the_cpu() {
    each_type!(bsr);
}

fn gebsr_conversions<T: V>() {
    let Some(h) = setup() else { return };
    let (m, n, rbd, cbd) = (9usize, 13usize, 2usize, 3usize);
    let a = Csr::<T>::random(m, n, 0.25, false, 7);
    let (mb, nb) = (m.div_ceil(rbd), n.div_ceil(cbd));
    let bs = rbd * cbd;
    for dir in [ROW, COL] {
        let (bptr, bind, bval) = gebsr(&a, rbd, cbd, dir);
        let nnzb = bind.len();
        for (cb, bb) in [(0, 1), (1, 0), (1, 1)] {
            let (cd, bdsc) = (descr(cb as u32), descr(bb as u32));
            let (ptr, ind) = a.based(cb);
            let (dp, di, dv) = (dev(&ptr), dev(&ind), dev(&a.val));
            let mut size = 0usize;
            ok!(typed!(T, csr2gebsr_buffer_size(h, dir, m, n, cd, dv, dp, di, rbd, cbd, &mut size as *mut usize)));
            let buf = dev(&vec![0u8; size]);
            let (op, mut total) = (dev(&vec![0i32; mb + 1]), 0i32);
            ok!(rocsparse_csr2gebsr_nnz(
                h,
                dir,
                m as i32,
                n as i32,
                cd,
                dp,
                di,
                bdsc,
                op,
                rbd as i32,
                cbd as i32,
                &mut total,
                buf.cast()
            ));
            assert_eq!(total as usize, nnzb, "csr2gebsr_nnz");
            let (oi, ov) = (dev(&vec![0i32; nnzb]), dev(&vec![T::zero(); nnzb * bs]));
            ok!(typed!(T, csr2gebsr(h, dir, m, n, cd, dv, dp, di, bdsc, ov, op, oi, rbd, cbd, buf)));
            let (gp, gi, gv) = (get(op, mb + 1), get(oi, nnzb), get(ov, nnzb * bs));
            assert_eq!(gp, add(&bptr, bb), "csr2gebsr ptr");
            assert_eq!(gi, add(&bind, bb), "csr2gebsr ind");
            close(&gv, &bval, "csr2gebsr val");
            let (bp, bi, bv) = (dev(&gp), dev(&gi), dev(&gv));

            // gebsr2csr
            let nnz = nnzb * bs;
            let (rp, ri, rv) = (dev(&vec![0i32; mb * rbd + 1]), dev(&vec![0i32; nnz]), dev(&vec![T::zero(); nnz]));
            ok!(typed!(T, gebsr2csr(h, dir, mb, nb, bdsc, bv, bp, bi, rbd, cbd, cd, rv, rp, ri)));
            let (rp, ri, rv) = (get(rp, mb * rbd + 1), get(ri, nnz), get(rv, nnz));
            let back = Csr { m: mb * rbd, n: nb * cbd, ptr: add(&rp, -cb), ind: add(&ri, -cb), val: rv };
            close(&back.dense(), &padded(&a, mb * rbd, nb * cbd), "gebsr2csr");

            // gebsr2gebsc: whole blocks move, each kept as it is.
            let mut size = 0usize;
            ok!(typed!(T, gebsr2gebsc_buffer_size(h, mb, nb, nnzb, bv, bp, bi, rbd, cbd, &mut size as *mut usize)));
            let tbuf = dev(&vec![0u8; size.max(1)]);
            for action in [NUMERIC, SYMBOLIC] {
                let (cp, cr, cv) = (dev(&vec![0i32; nb + 1]), dev(&vec![0i32; nnzb]), dev(&vec![T::zero(); nnzb * bs]));
                ok!(typed!(T, gebsr2gebsc(h, mb, nb, nnzb, bv, bp, bi, rbd, cbd, cv, cr, cp, action, bb, tbuf)));
                let mut order: Vec<usize> = (0..nnzb).collect();
                let brow: Vec<usize> = (0..mb).flat_map(|i| (bptr[i]..bptr[i + 1]).map(move |_| i)).collect();
                order.sort_by_key(|&k| (bind[k], brow[k]));
                let mut want_ptr = vec![0i32; nb + 1];
                for &k in &order {
                    want_ptr[bind[k] as usize + 1] += 1;
                }
                for j in 0..nb {
                    want_ptr[j + 1] += want_ptr[j];
                }
                assert_eq!(get(cp, nb + 1), add(&want_ptr, bb), "gebsr2gebsc ptr");
                let want_rows: Vec<i32> = order.iter().map(|&k| brow[k] as i32 + bb).collect();
                assert_eq!(get(cr, nnzb), want_rows, "gebsr2gebsc rows");
                let v = get(cv, nnzb * bs);
                if action == NUMERIC {
                    let want: Vec<T> = order.iter().flat_map(|&k| bval[k * bs..(k + 1) * bs].to_vec()).collect();
                    close(&v, &want, "gebsr2gebsc val");
                }
            }
            get(tbuf, 0);

            // gebsr2gebsr to 3 x 2 blocks.
            let (rc, cc) = (3usize, 2usize);
            let (mbc, nbc) = ((mb * rbd).div_ceil(rc), (nb * cbd).div_ceil(cc));
            let mut size = 0usize;
            ok!(typed!(
                T,
                gebsr2gebsr_buffer_size(
                    h,
                    dir,
                    mb,
                    nb,
                    nnzb,
                    bdsc,
                    bv,
                    bp,
                    bi,
                    rbd,
                    cbd,
                    rc,
                    cc,
                    &mut size as *mut usize
                )
            ));
            let gbuf = dev(&vec![0u8; size]);
            let (pc, mut totc) = (dev(&vec![0i32; mbc + 1]), 0i32);
            ok!(rocsparse_gebsr2gebsr_nnz(
                h,
                dir,
                mb as i32,
                nb as i32,
                nnzb as i32,
                bdsc,
                bp,
                bi,
                rbd as i32,
                cbd as i32,
                cd,
                pc,
                rc as i32,
                cc as i32,
                &mut totc,
                gbuf.cast()
            ));
            let nnzc = totc as usize;
            let (ic, vc) = (dev(&vec![0i32; nnzc]), dev(&vec![T::zero(); nnzc * rc * cc]));
            ok!(typed!(T, gebsr2gebsr(h, dir, mb, nb, nnzb, bdsc, bv, bp, bi, rbd, cbd, cd, vc, pc, ic, rc, cc, gbuf)));
            let got = gebsr_dense(&get(pc, mbc + 1), &get(ic, nnzc), &get(vc, nnzc * rc * cc), nbc, rc, cc, dir, cb);
            close(&got, &padded(&a, mbc * rc, nbc * cc), "gebsr2gebsr");
            get(gbuf, 0);

            for p in [dp as *mut u8, di as _, dv as _, bp as _, bi as _, bv as _, buf as _] {
                get(p, 0);
            }
            unsafe {
                rocsparse_destroy_mat_descr(cd);
                rocsparse_destroy_mat_descr(bdsc);
            }
        }
    }
    // Quick return of gebsr2gebsc without entries; zero block sizes.
    let p = dev(&[7i32; 4]);
    ok!(typed!(
        T,
        gebsr2gebsc(
            h,
            2,
            3,
            0,
            null::<T>(),
            dev(&[1i32, 1, 1]),
            null::<i32>(),
            2,
            2,
            null_mut::<T>(),
            null_mut::<i32>(),
            p,
            NUMERIC,
            1,
            null_mut::<u8>()
        )
    ));
    assert_eq!(get(p, 4), vec![1; 4]);
    let mut size = 0usize;
    let s = typed!(
        T,
        gebsr2gebsc_buffer_size(h, 1, 1, 0, null::<T>(), dev(&[0i32, 0]), null::<i32>(), 0, 2, &mut size as *mut usize)
    );
    assert_eq!(s, rocsparse_status_invalid_size);
}

#[test]
fn general_bsr_conversions_match_the_cpu() {
    each_type!(gebsr_conversions);
}

fn ell<T: V>() {
    let Some(h) = setup() else { return };
    let (m, n) = (15usize, 10usize);
    let a = Csr::<T>::random(m, n, 0.3, false, 8);
    let width = (0..m).map(|i| a.ptr[i + 1] - a.ptr[i]).max().unwrap() as usize;
    let nnz = a.nnz();
    for (cb, eb) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        let (cd, ed) = (descr(cb as u32), descr(eb as u32));
        let (ptr, ind) = a.based(cb);
        let (dp, di, dv) = (dev(&ptr), dev(&ind), dev(&a.val));
        let mut w = 0i32;
        ok!(rocsparse_csr2ell_width(h, m as i32, cd, dp, ed, &mut w));
        assert_eq!(w as usize, width, "csr2ell_width");
        let (ei, ev) = (dev(&vec![0i32; m * width]), dev(&vec![T::one(); m * width]));
        ok!(typed!(T, csr2ell(h, m, cd, dv, dp, di, ed, width, ev, ei)));
        let (gi, gv) = (get(ei, m * width), get(ev, m * width));
        let (mut wi, mut wv) = (vec![-1i32; m * width], vec![T::zero(); m * width]);
        for i in 0..m {
            for (p, k) in (a.ptr[i]..a.ptr[i + 1]).enumerate() {
                wi[p * m + i] = a.ind[k as usize] + eb;
                wv[p * m + i] = a.val[k as usize];
            }
        }
        assert_eq!(gi, wi, "csr2ell col_ind");
        close(&gv, &wv, "csr2ell val");
        // And back.
        let (ei, ev) = (dev(&gi), dev(&gv));
        let (rp, mut total) = (dev(&vec![0i32; m + 1]), 0i32);
        ok!(rocsparse_ell2csr_nnz(h, m as i32, n as i32, ed, width as i32, ei, cd, rp, &mut total));
        assert_eq!(total as usize, nnz, "ell2csr_nnz");
        let (ri, rv) = (dev(&vec![0i32; nnz]), dev(&vec![T::zero(); nnz]));
        ok!(typed!(T, ell2csr(h, m, n, ed, width, ev, ei, cd, rv, rp, ri)));
        assert_eq!(get(rp, m + 1), ptr, "ell2csr ptr");
        assert_eq!(get(ri, nnz), ind, "ell2csr ind");
        close(&get(rv, nnz), &a.val, "ell2csr val");
        for p in [dp as *mut u8, di as _, dv as _, ei as _, ev as _] {
            get(p, 0);
        }
        unsafe {
            rocsparse_destroy_mat_descr(cd);
            rocsparse_destroy_mat_descr(ed);
        }
    }
}

#[test]
fn ell_conversions_match_the_cpu() {
    each_type!(ell);
}

#[test]
fn ell_width_and_nnz_in_device_pointer_mode_and_quick_returns() {
    let Some(h) = setup() else { return };
    let a = Csr::<f32>::random(30, 8, 0.4, false, 9);
    let width = (0..30).map(|i| a.ptr[i + 1] - a.ptr[i]).max().unwrap();
    let d = descr(0);
    ok!(rocsparse_set_pointer_mode(h, rocsparse_pointer_mode_::rocsparse_pointer_mode_device));
    let w = dev(&[0i32]);
    ok!(rocsparse_csr2ell_width(h, 30, d, dev(&a.ptr), d, w));
    assert_eq!(get(w, 1), vec![width]);
    let t = dev(&[5i32]);
    let p = dev(&[5i32; 4]);
    ok!(rocsparse_ell2csr_nnz(h, 3, 4, d, 0, null(), d, p, t));
    assert_eq!((get(t, 1), get(p, 4)), (vec![0], vec![0; 4]));
    ok!(rocsparse_set_pointer_mode(h, rocsparse_pointer_mode_::rocsparse_pointer_mode_host));
    // Rows end at their first invalid column.
    let ind = dev(&[0i32, 1, -1, 2, 1, 3]); // 3 rows, width 2: row 0 (0, 2), row 1 (1, 1), row 2 (-1, 3)
    let p = dev(&[0i32; 4]);
    let mut total = 0;
    ok!(rocsparse_ell2csr_nnz(h, 3, 3, d, 2, ind, d, p, &mut total));
    assert_eq!((total, get(p, 4)), (4, vec![0, 2, 4, 4]));
    ok!(rocsparse_set_mat_type(d, rocsparse_matrix_type_::rocsparse_matrix_type_triangular));
    let mut w = 0;
    assert_eq!(unsafe { rocsparse_csr2ell_width(h, 1, d, null(), d, &mut w) }, rocsparse_status_not_implemented);
    unsafe { rocsparse_destroy_mat_descr(d) };
}

/// A deterministic shuffle of `0..n`.
fn shuffle(n: usize, seed: u64) -> Vec<usize> {
    let mut r = Rng::new(seed);
    let mut p: Vec<usize> = (0..n).collect();
    for i in (1..n).rev() {
        p.swap(i, r.below(i + 1));
    }
    p
}

#[test]
fn sorts_match_the_cpu() {
    let Some(h) = setup() else { return };
    let (m, n) = (23usize, 19usize);
    let a = Csr::<f64>::random(m, n, 0.3, false, 10);
    let t = triplets(&a);
    let nnz = t.len();
    let sh = shuffle(nnz, 11);
    let (rows, cols): (Vec<i32>, Vec<i32>) = sh.iter().map(|&k| (t[k].0, t[k].1)).unzip();
    let mut size = 0usize;
    ok!(rocsparse_coosort_buffer_size(h, m as i32, n as i32, nnz as i32, dev(&rows), dev(&cols), &mut size));
    let buf = dev(&vec![0u8; size.max(1)]);
    for by_row in [true, false] {
        for with_perm in [true, false] {
            let (dr, dc) = (dev(&rows), dev(&cols));
            let perm = if with_perm { dev(&(0..nnz as i32).collect::<Vec<_>>()) } else { null_mut() };
            if by_row {
                ok!(rocsparse_coosort_by_row(h, m as i32, n as i32, nnz as i32, dr, dc, perm, buf.cast()));
            } else {
                ok!(rocsparse_coosort_by_column(h, m as i32, n as i32, nnz as i32, dr, dc, perm, buf.cast()));
            }
            let mut want: Vec<(i32, i32)> = rows.iter().copied().zip(cols.iter().copied()).collect();
            if by_row {
                want.sort();
            } else {
                want.sort_by_key(|&(i, j)| (j, i));
            }
            let (gr, gc) = (get(dr, nnz), get(dc, nnz));
            assert_eq!(gr, want.iter().map(|x| x.0).collect::<Vec<_>>(), "coosort rows (by row {by_row})");
            assert_eq!(gc, want.iter().map(|x| x.1).collect::<Vec<_>>(), "coosort columns (by row {by_row})");
            if with_perm {
                let p = get(perm, nnz);
                for k in 0..nnz {
                    assert_eq!((rows[p[k] as usize], cols[p[k] as usize]), (gr[k], gc[k]), "coosort perm");
                }
            }
        }
    }
    get(buf, 0);

    // CSR with each row's columns shuffled; CSC likewise.
    let (cptr, crow, _) = csc(&a);
    for (lines, ptr, ind, is_csr) in [(m, a.ptr.clone(), a.ind.clone(), true), (n, cptr, crow, false)] {
        for base in [0, 1] {
            let mut shuffled = ind.clone();
            for l in 0..lines {
                let (s, e) = (ptr[l] as usize, ptr[l + 1] as usize);
                let o = shuffle(e - s, l as u64);
                for (x, &y) in o.iter().enumerate() {
                    shuffled[s + x] = ind[s + y];
                }
            }
            let d = descr(base as u32);
            let (dp, di) = (dev(&add(&ptr, base)), dev(&add(&shuffled, base)));
            let perm = dev(&(0..nnz as i32).collect::<Vec<_>>());
            let mut size = 0usize;
            let (mi, ni) = (m as i32, n as i32);
            if is_csr {
                ok!(rocsparse_csrsort_buffer_size(h, mi, ni, nnz as i32, dp, di, &mut size));
                let buf = dev(&vec![0u8; size.max(1)]);
                ok!(rocsparse_csrsort(h, mi, ni, nnz as i32, d, dp, di, perm, buf.cast()));
                get(buf, 0);
            } else {
                ok!(rocsparse_cscsort_buffer_size(h, mi, ni, nnz as i32, dp, di, &mut size));
                let buf = dev(&vec![0u8; size.max(1)]);
                ok!(rocsparse_cscsort(h, mi, ni, nnz as i32, d, dp, di, perm, buf.cast()));
                get(buf, 0);
            }
            assert_eq!(get(di, nnz), add(&ind, base), "csr/csc sort (csr {is_csr})");
            let p = get(perm, nnz);
            let gathered: Vec<i32> = p.iter().map(|&k| shuffled[k as usize]).collect();
            assert_eq!(gathered, ind, "csr/csc sort perm (csr {is_csr})");
            // Without a permutation.
            let di = dev(&add(&shuffled, base));
            let mut size = 0usize;
            if is_csr {
                ok!(rocsparse_csrsort_buffer_size(h, mi, ni, nnz as i32, dp, di, &mut size));
            } else {
                ok!(rocsparse_cscsort_buffer_size(h, mi, ni, nnz as i32, dp, di, &mut size));
            }
            let buf = dev(&vec![0u8; size]);
            if is_csr {
                ok!(rocsparse_csrsort(h, mi, ni, nnz as i32, d, dp, di, null_mut(), buf.cast()));
            } else {
                ok!(rocsparse_cscsort(h, mi, ni, nnz as i32, d, dp, di, null_mut(), buf.cast()));
            }
            assert_eq!(get(di, nnz), add(&ind, base), "sort without perm (csr {is_csr})");
            get(buf, 0);
            get(dp, 0);
            unsafe { rocsparse_destroy_mat_descr(d) };
        }
    }
    let mut size = 1usize;
    ok!(rocsparse_csrsort_buffer_size(h, 0, 4, 0, null(), null(), &mut size));
    assert_eq!(size, 0);
    let s = unsafe { rocsparse_coosort_by_row(h, 2, 2, 1, dev(&[0i32]), dev(&[0i32]), null_mut(), null_mut()) };
    assert_eq!(s, rocsparse_status_invalid_pointer, "coosort needs its buffer");
    let s = unsafe { rocsparse_cscsort(h, 2, 2, 1, null_mut(), null(), null_mut(), null_mut(), null_mut()) };
    assert_eq!(s, rocsparse_status_invalid_pointer);
}

#[test]
fn permutations() {
    let Some(h) = setup() else { return };
    let n = 1000usize;
    let p = dev(&vec![-1i32; n]);
    ok!(rocsparse_create_identity_permutation(h, n as i32, p));
    assert_eq!(get(p, n), (0..n as i32).collect::<Vec<_>>());
    let p = dev(&vec![-1i32; n]);
    ok!(rocsparse_set_identity_permutation(h, n as i64, p.cast(), rocsparse_indextype_::rocsparse_indextype_i32));
    assert_eq!(get(p, n), (0..n as i32).collect::<Vec<_>>());
    let p = dev(&vec![-1i64; n]);
    ok!(rocsparse_set_identity_permutation(h, n as i64, p.cast(), rocsparse_indextype_::rocsparse_indextype_i64));
    assert_eq!(get(p, n), (0..n as i64).collect::<Vec<_>>());
    let perm: Vec<i32> = shuffle(n, 12).iter().map(|&x| x as i32).collect();
    for base in [0, 1] {
        let q = dev(&vec![0i32; n]);
        ok!(rocsparse_inverse_permutation(h, n as i32, dev(&add(&perm, base)), q, base as u32));
        let mut want = vec![0i32; n];
        for (i, &x) in perm.iter().enumerate() {
            want[x as usize] = i as i32 + base;
        }
        assert_eq!(get(q, n), want, "inverse_permutation base {base}");
    }
    assert_eq!(unsafe { rocsparse_create_identity_permutation(h, -1, null_mut()) }, rocsparse_status_invalid_size);
    assert_eq!(unsafe { rocsparse_create_identity_permutation(h, 3, null_mut()) }, rocsparse_status_invalid_pointer);
    ok!(rocsparse_create_identity_permutation(h, 0, null_mut()));
    assert_eq!(unsafe { rocsparse_inverse_permutation(h, 2, null(), null_mut(), 0) }, rocsparse_status_invalid_pointer);
    let s = unsafe { rocsparse_set_identity_permutation(h, 2, dev(&[0i32; 2]).cast(), 77) };
    assert_eq!(s, rocsparse_status_invalid_value);
}
