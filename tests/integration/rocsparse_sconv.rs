#![allow(clippy::macro_metavars_in_unsafe)] // ok! wraps the call it checks
//! zlocm's rocSPARSE generic conversions (`rocsparse_sparse_to_sparse`), extraction and matrix checks against the
//! arrays rocSPARSE 7.2.4's kernels produce, computed on the CPU: the orderings its conversions keep (a COO matrix's
//! entries copied as they are, a stable sort by column for CSC), the index and value types it converts, the blocks
//! and padding of the BSR and ELL formats, and its statuses.

#[path = "common/amdemu.rs"]
mod amdemu;
#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/sparse.rs"]
mod sparse;

use sparse::*;
use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_cuda::{CUDA_SUCCESS, driver};
use zlocm_rocsparse_sys::rocsparse_datatype_::*;
use zlocm_rocsparse_sys::rocsparse_indextype_::*;
use zlocm_rocsparse_sys::rocsparse_sparse_to_sparse_stage_::*;

const I32: u32 = rocsparse_indextype_i32;
const I64: u32 = rocsparse_indextype_i64;
const F32: u32 = rocsparse_datatype_f32_r;
const F64: u32 = rocsparse_datatype_f64_r;

/// Index values as device memory of type `it`.
fn didx(it: u32, v: &[i64]) -> *mut c_void {
    if it == I64 { dev(v).cast() } else { dev(&v.iter().map(|&x| x as i32).collect::<Vec<_>>()).cast() }
}

/// `n` values of device memory `p`, once the context's work is done (kept).
fn peek<T: Copy + Default>(p: *mut c_void, n: usize) -> Vec<T> {
    let d = driver().unwrap();
    let mut out = vec![T::default(); n];
    unsafe {
        assert_eq!((d.cuCtxSynchronize)(), CUDA_SUCCESS);
        assert_eq!((d.cuMemcpy)(out.as_mut_ptr() as u64, p as u64, size_of_val(out.as_slice())), CUDA_SUCCESS);
    }
    out
}

/// `n` indices of type `it` at `p`.
fn gidx(it: u32, p: *mut c_void, n: usize) -> Vec<i64> {
    if it == I64 { peek::<i64>(p, n) } else { peek::<i32>(p, n).into_iter().map(i64::from).collect() }
}

/// Zeroed device memory of `bytes` bytes (at least 8).
fn zeros(bytes: usize) -> *mut c_void {
    dev(&vec![0u8; bytes.max(8)]).cast()
}

/// Runs both stages of a conversion; the statuses of the first failing call.
fn convert(h: rocsparse_handle, src: rocsparse_spmat_descr, dst: rocsparse_spmat_descr, permissive: bool) -> u32 {
    let mut sd = null_mut();
    ok!(rocsparse_create_sparse_to_sparse_descr(&mut sd, src, dst, 0));
    if permissive {
        ok!(rocsparse_sparse_to_sparse_permissive(sd));
    }
    for stage in [rocsparse_sparse_to_sparse_stage_analysis, rocsparse_sparse_to_sparse_stage_compute] {
        let mut size = 0;
        let s = unsafe { rocsparse_sparse_to_sparse_buffer_size(h, sd, src, dst, stage, &mut size) };
        if s != 0 {
            return s;
        }
        let s = unsafe { rocsparse_sparse_to_sparse(h, sd, src, dst, stage, size, zeros(size)) };
        if s != 0 {
            return s;
        }
    }
    ok!(rocsparse_destroy_sparse_to_sparse_descr(sd));
    0
}

/// A CSR descriptor over device copies of the arrays.
fn csr(
    m: i64,
    n: i64,
    ptr: &[i64],
    ind: &[i64],
    val: &[f64],
    (pt, it): (u32, u32),
    base: u32,
) -> rocsparse_spmat_descr {
    let mut d = null_mut();
    let nnz = ind.len() as i64;
    ok!(rocsparse_create_csr_descr(
        &mut d,
        m,
        n,
        nnz,
        didx(pt, ptr),
        didx(it, ind),
        dev(val).cast(),
        pt,
        it,
        base,
        F64
    ));
    d
}

/// The offsets of lines holding `keys` (sorted), plus `base`.
fn offsets(keys: &[i64], lines: i64, base: i64) -> Vec<i64> {
    let mut o = vec![0; lines as usize + 1];
    for &k in keys {
        o[k as usize + 1] += 1;
    }
    for i in 0..lines as usize {
        o[i + 1] += o[i];
    }
    o.into_iter().map(|x| x + base).collect()
}

#[test]
fn coo_to_csr_keeps_the_order_of_the_entries() {
    let Some(h) = setup() else { return };
    // Rows sorted, columns not: rocSPARSE's coo2csr only computes offsets and copies the rest as it is.
    let (rows, cols) = (vec![0i64, 0, 0, 2, 2], vec![3i64, 1, 2, 0, 2]);
    let vals = [1.0f64, 2.0, 3.0, 4.0, 5.0];
    for (base, (rt, pt)) in [(0u32, (I32, I64)), (1, (I64, I32))] {
        let b = base as i64;
        let (r, c): (Vec<i64>, Vec<i64>) = (rows.iter().map(|x| x + b).collect(), cols.iter().map(|x| x + b).collect());
        let mut coo = null_mut();
        ok!(rocsparse_create_coo_descr(
            &mut coo,
            3,
            4,
            5,
            didx(rt, &r),
            didx(rt, &c),
            dev(&vals).cast(),
            rt,
            base,
            F64
        ));
        let (tp, ti, tv) = (zeros(8 * 4), zeros(8 * 5), zeros(8 * 5));
        let mut dst = null_mut();
        ok!(rocsparse_create_csr_descr(&mut dst, 3, 4, 0, tp, ti, tv, pt, rt, base, F64));
        assert_eq!(convert(h, coo, dst, false), 0);
        assert_eq!(gidx(pt, tp, 4), vec![b, 3 + b, 3 + b, 5 + b]);
        assert_eq!(gidx(rt, ti, 5), c);
        assert_eq!(peek::<f64>(tv, 5), vals);
        // To COO AoS and back: interleaved pairs, in order.
        let (ai, av) = (zeros(16 * 5), zeros(8 * 5));
        let mut aos = null_mut();
        ok!(rocsparse_create_coo_aos_descr(&mut aos, 3, 4, 0, ai, av, rt, base, F64));
        assert_eq!(convert(h, coo, aos, false), 0);
        let pairs: Vec<i64> = r.iter().zip(&c).flat_map(|(&x, &y)| [x, y]).collect();
        assert_eq!(gidx(rt, ai, 10), pairs);
        let (br, bc, bv) = (zeros(8 * 5), zeros(8 * 5), zeros(8 * 5));
        let mut back = null_mut();
        ok!(rocsparse_create_coo_descr(&mut back, 3, 4, 0, br, bc, bv, I64, base, F64));
        assert_eq!(convert(h, aos, back, false), 0);
        assert_eq!((gidx(I64, br, 5), gidx(I64, bc, 5)), (r.clone(), c.clone()));
        assert_eq!(peek::<f64>(bv, 5), vals);
    }
    ok!(rocsparse_destroy_handle(h));
}

#[test]
fn csr_to_csc_sorts_stably_by_column() {
    let Some(h) = setup() else { return };
    let mut rng = Rng::new(17);
    for (q, (m, n, per_row)) in [(3i64, 4i64, 3usize), (300, 200, 9), (40, 3000, 30)].into_iter().enumerate() {
        let (pt, it) = [(I32, I32), (I64, I32), (I64, I64)][q];
        let base = (q % 2) as i64;
        // Unsorted rows with repeated columns: the transpose keeps the entries of a column in CSR order.
        let mut ptr = vec![base];
        let (mut ind, mut val) = (Vec::new(), Vec::new());
        for _ in 0..m {
            let k = rng.below(per_row + 1);
            for _ in 0..k {
                ind.push(rng.below(n as usize) as i64 + base);
                val.push(val.len() as f64);
            }
            ptr.push(ind.len() as i64 + base);
        }
        let nnz = ind.len();
        let mut order: Vec<usize> = (0..nnz).collect();
        order.sort_by_key(|&k| ind[k]);
        let row_of: Vec<i64> =
            (0..m as usize).flat_map(|r| std::iter::repeat_n(r as i64, (ptr[r + 1] - ptr[r]) as usize)).collect();
        let want_ptr = offsets(&order.iter().map(|&k| ind[k] - base).collect::<Vec<_>>(), n, base);
        let want_ind: Vec<i64> = order.iter().map(|&k| row_of[k] + base).collect();
        let want_val: Vec<f64> = order.iter().map(|&k| val[k]).collect();
        let src = csr(m, n, &ptr, &ind, &val, (pt, it), base as u32);
        let (cp, ri, cv) = (zeros(8 * (n as usize + 1)), zeros(8 * nnz), zeros(8 * nnz));
        let mut dst = null_mut();
        ok!(rocsparse_create_csc_descr(&mut dst, m, n, 0, cp, ri, cv, pt, it, base as u32, F64));
        assert_eq!(convert(h, src, dst, false), 0);
        assert_eq!(gidx(pt, cp, n as usize + 1), want_ptr, "offsets {m}x{n}");
        assert_eq!(gidx(it, ri, nnz), want_ind, "rows {m}x{n}");
        assert_eq!(peek::<f64>(cv, nnz), want_val, "values {m}x{n}");
        // And back: CSC to CSR is the same transpose.
        let (rp, ci, rv) = (zeros(8 * (m as usize + 1)), zeros(8 * nnz), zeros(8 * nnz));
        let mut again = null_mut();
        ok!(rocsparse_create_csr_descr(&mut again, m, n, 0, rp, ci, rv, pt, it, base as u32, F64));
        assert_eq!(convert(h, dst, again, false), 0);
        let mut back: Vec<usize> = (0..nnz).collect();
        back.sort_by_key(|&k| want_ind[k]);
        assert_eq!(gidx(pt, rp, m as usize + 1), ptr);
        assert_eq!(gidx(it, ci, nnz), back.iter().map(|&k| order_col(&want_ptr, k) + base).collect::<Vec<_>>());
        assert_eq!(peek::<f64>(rv, nnz), back.iter().map(|&k| want_val[k]).collect::<Vec<_>>());
    }
    ok!(rocsparse_destroy_handle(h));
}

/// The line holding entry `k` of offsets `ptr`.
fn order_col(ptr: &[i64], k: usize) -> i64 {
    let k = k as i64 + ptr[0];
    (ptr.partition_point(|&p| p <= k) - 1) as i64
}

#[test]
fn csr_to_bsr_and_ell_lay_out_blocks_and_padding() {
    let Some(h) = setup() else { return };
    // 5 x 5, block dimension 2: the last block row and column are partial.
    let ptr = vec![0i64, 2, 3, 5, 5, 7];
    let ind = vec![4i64, 0, 1, 3, 2, 0, 4];
    let val: Vec<f64> = (1..=7).map(f64::from).collect();
    let at =
        |r: usize, c: usize| (r < 5).then(|| (ptr[r] as usize..ptr[r + 1] as usize).find(|&e| ind[e] as usize == c));
    let dense = |r: usize, c: usize| at(r, c).flatten().map_or(0.0, |e| val[e]);
    for (q, dir) in [0u32, 1].into_iter().enumerate() {
        let idx = [(I32, I32), (I64, I64)][q];
        let src = csr(5, 5, &ptr, &ind, &val, idx, 0);
        let (bp, bi, bv) = (zeros(8 * 4), zeros(8 * 9), zeros(8 * 36));
        let mut bsr = null_mut();
        ok!(rocsparse_create_bsr_descr(&mut bsr, 3, 3, 0, dir, 2, bp, bi, bv, idx.0, idx.1, 0, F64));
        assert_eq!(convert(h, src, bsr, false), 0);
        // Block rows {0, 1}: block columns 0, 2; {2, 3}: 1; {4}: 0, 2.
        let (bptr, bind) = (gidx(idx.0, bp, 4), gidx(idx.1, bi, 5));
        assert_eq!((bptr.clone(), bind.clone()), (vec![0, 2, 3, 5], vec![0, 2, 1, 0, 2]));
        let mut want = vec![0.0; 20];
        for br in 0..3usize {
            for b in bptr[br] as usize..bptr[br + 1] as usize {
                for (rr, cc) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                    let v = dense(2 * br + rr, 2 * bind[b] as usize + cc);
                    want[4 * b + if dir == 1 { cc * 2 + rr } else { rr * 2 + cc }] = v;
                }
            }
        }
        assert_eq!(peek::<f64>(bv, 20), want, "bsr direction {dir}");
        // Back to CSR: every value of the blocks, explicit zeros included, rows of blocks in order.
        let (cp, ci, cv) = (zeros(8 * 7), zeros(8 * 20), zeros(8 * 20));
        let mut back = null_mut();
        ok!(rocsparse_create_csr_descr(&mut back, 6, 6, 0, cp, ci, cv, idx.0, idx.1, 0, F64));
        assert_eq!(convert(h, bsr, back, false), 0);
        assert_eq!(gidx(idx.0, cp, 7), vec![0, 4, 8, 10, 12, 16, 20]);
        let (cols, got) = (gidx(idx.1, ci, 20), peek::<f64>(cv, 20));
        let mut k = 0;
        for r in 0..6usize {
            for &bc in &bind[bptr[r / 2] as usize..bptr[r / 2 + 1] as usize] {
                for c in 0..2 {
                    let col = 2 * bc as usize + c;
                    assert_eq!((cols[k], got[k]), (col as i64, dense(r, col)), "bsr to csr ({r}, {col})");
                    k += 1;
                }
            }
        }
    }
    // ELL: rows padded with column -1 and value 0, then back to CSR without the padding (one-based).
    let (p1, i1): (Vec<i64>, Vec<i64>) = (ptr.iter().map(|x| x + 1).collect(), ind.iter().map(|x| x + 1).collect());
    let src = csr(5, 5, &p1, &i1, &val, (I32, I32), 1);
    let (ei, ev) = (zeros(4 * 10), zeros(8 * 10));
    let mut ell = null_mut();
    ok!(rocsparse_create_ell_descr(&mut ell, 5, 5, ei, ev, 0, I32, 1, F64));
    assert_eq!(convert(h, src, ell, false), 0);
    assert_eq!(gidx(I32, ei, 10), vec![5, 2, 4, -1, 1, 1, -1, 3, -1, 5]);
    assert_eq!(peek::<f64>(ev, 10), vec![1.0, 3.0, 4.0, 0.0, 6.0, 2.0, 0.0, 5.0, 0.0, 7.0]);
    let (cp, ci, cv) = (zeros(4 * 6), zeros(4 * 7), zeros(8 * 7));
    let mut back = null_mut();
    ok!(rocsparse_create_csr_descr(&mut back, 5, 5, 0, cp, ci, cv, I32, I32, 1, F64));
    assert_eq!(convert(h, ell, back, false), 0);
    assert_eq!(gidx(I32, cp, 6), p1);
    assert_eq!(gidx(I32, ci, 7), vec![5, 1, 2, 4, 3, 1, 5]);
    assert_eq!(peek::<f64>(cv, 7), val);
    ok!(rocsparse_destroy_handle(h));
}

#[test]
fn conversions_convert_index_and_value_types() {
    let Some(h) = setup() else { return };
    let (r, c) = (vec![0i64, 1, 2], vec![2i64, 0, 1]);
    let vals = [1.5f32, -2.25, 3.0];
    let mut src = null_mut();
    ok!(rocsparse_create_coo_descr(&mut src, 3, 3, 3, didx(I64, &r), didx(I64, &c), dev(&vals).cast(), I64, 0, F32));
    // COO to COO: 64-bit indices to 32-bit ones, single to double precision.
    let (tr, tc, tv) = (zeros(12), zeros(12), zeros(24));
    let mut dst = null_mut();
    ok!(rocsparse_create_coo_descr(&mut dst, 3, 3, 3, tr, tc, tv, I32, 0, F64));
    assert_eq!(convert(h, src, dst, false), 0);
    assert_eq!((gidx(I32, tr, 3), gidx(I32, tc, 3)), (r.clone(), c.clone()));
    assert_eq!(peek::<f64>(tv, 3), vec![1.5, -2.25, 3.0]);
    // An index a 32-bit target cannot hold is a type mismatch.
    let mut big = null_mut();
    let far = vec![0i64, 1, 1 << 40];
    ok!(rocsparse_create_coo_descr(&mut big, 3, 3, 3, didx(I64, &r), didx(I64, &far), dev(&vals).cast(), I64, 0, F32));
    assert_eq!(convert(h, big, dst, false), rocsparse_status_type_mismatch);
    ok!(rocsparse_destroy_handle(h));
}

#[test]
fn conversions_convert_every_pair_of_value_types() {
    use amdemu::{dec, dsize, dt, enc};
    let Some(h) = setup() else { return };
    let types = [dt::I8, dt::U8, dt::I32, dt::U32, dt::F16, dt::BF16, dt::F32, dt::F64, dt::C32, dt::C64];
    let complex = |t| t == dt::C32 || t == dt::C64;
    // Values of single precision (bfloat16s rounded once), which the integer, half and bfloat16 types round,
    // saturate (1e10, 2^32, 70000 in a half) or truncate.
    let base = [
        [1.5, -2.0],
        [-2.75, 0.5],
        [300.5, 1.0],
        [70000.125, -3.25],
        [-1e10, 2.0],
        [0.0, 0.0],
        [-0.5, 7.0],
        [4294967296.0, 1.0],
    ];
    let n = base.len();
    let idx: Vec<i64> = (0..n as i64).collect();
    for s in types {
        let sbytes = enc(s, &base);
        let mut src = null_mut();
        let (sr, sc) = (didx(I32, &idx), didx(I32, &idx));
        ok!(rocsparse_create_coo_descr(&mut src, 8, 8, 8, sr, sc, dev(&sbytes).cast(), I32, 0, s));
        for t in types {
            let fill = vec![0x5au8; n * dsize(t)];
            let (tr, tc, tv) = (zeros(4 * n), zeros(4 * n), dev(&fill));
            let mut dst = null_mut();
            ok!(rocsparse_create_coo_descr(&mut dst, 8, 8, 8, tr, tc, tv.cast(), I32, 0, t));
            let status = convert(h, src, dst, false);
            if complex(s) && !complex(t) {
                // No conversion: refused before anything is written.
                assert_eq!(status, rocsparse_status_not_implemented, "{s} to {t}");
                assert_eq!(peek::<u8>(tv.cast(), fill.len()), fill, "{s} to {t}");
                assert_eq!(gidx(I32, tr, n), vec![0; n], "{s} to {t}");
            } else {
                // Each value rounded to the nearest of the target type (integers truncated and saturated).
                assert_eq!(status, 0, "{s} to {t}");
                assert_eq!(peek::<u8>(tv.cast(), fill.len()), enc(t, &dec(s, &sbytes)), "{s} to {t}");
                assert_eq!(gidx(I32, tr, n), idx, "{s} to {t}");
            }
            ok!(rocsparse_destroy_spmat_descr(dst));
        }
        ok!(rocsparse_destroy_spmat_descr(src));
    }
    // Through the direct conversions too: COO to CSR, f16 to c64.
    let sbytes = enc(dt::F16, &base);
    let mut src = null_mut();
    ok!(rocsparse_create_coo_descr(
        &mut src,
        8,
        8,
        8,
        didx(I32, &idx),
        didx(I32, &idx),
        dev(&sbytes).cast(),
        I32,
        0,
        dt::F16
    ));
    let (tp, ti, tv) = (zeros(4 * (n + 1)), zeros(4 * n), zeros(16 * n));
    let mut dst = null_mut();
    ok!(rocsparse_create_csr_descr(&mut dst, 8, 8, 8, tp, ti, tv, I32, I32, 0, dt::C64));
    assert_eq!(convert(h, src, dst, false), 0);
    assert_eq!(peek::<u8>(tv, 16 * n), enc(dt::C64, &dec(dt::F16, &sbytes)));
    ok!(rocsparse_destroy_handle(h));
}

#[test]
fn conversions_through_csr_and_their_statuses() {
    let Some(h) = setup() else { return };
    let ptr = vec![0i64, 2, 3, 4];
    let (ind, val) = (vec![0i64, 2, 1, 0], vec![1.0f64, 2.0, 3.0, 4.0]);
    let src = csr(3, 3, &ptr, &ind, &val, (I32, I32), 0);
    // CSC to COO goes through CSR, only in permissive mode.
    let (cp, ri, cv) = (zeros(16), zeros(16), zeros(32));
    let mut csc = null_mut();
    ok!(rocsparse_create_csc_descr(&mut csc, 3, 3, 0, cp, ri, cv, I32, I32, 0, F64));
    assert_eq!(convert(h, src, csc, false), 0);
    let (tr, tc, tv) = (zeros(16), zeros(16), zeros(32));
    let mut coo = null_mut();
    ok!(rocsparse_create_coo_descr(&mut coo, 3, 3, 0, tr, tc, tv, I32, 0, F64));
    assert_eq!(convert(h, csc, coo, false), rocsparse_status_not_implemented);
    assert_eq!(convert(h, csc, coo, true), 0);
    assert_eq!((gidx(I32, tr, 4), gidx(I32, tc, 4)), (vec![0, 0, 1, 2], ind.clone()));
    assert_eq!(peek::<f64>(tv, 4), val);
    // A triangular source: the intermediate CSR matrix is general, and rocSPARSE's check of the descriptors fails.
    let tri = rocsparse_matrix_type_::rocsparse_matrix_type_triangular;
    let attr = rocsparse_spmat_attribute_::rocsparse_spmat_matrix_type;
    ok!(rocsparse_spmat_set_attribute(csc, attr, (&tri as *const u32).cast(), 4));
    ok!(rocsparse_spmat_set_attribute(coo, attr, (&tri as *const u32).cast(), 4));
    assert_eq!(convert(h, csc, coo, true), rocsparse_status_type_mismatch);
    // CSR to CSC with offsets and indices of other types than the source's.
    let mut wide = null_mut();
    ok!(rocsparse_create_csc_descr(&mut wide, 3, 3, 0, cp, ri, cv, I64, I32, 0, F64));
    assert_eq!(convert(h, src, wide, false), rocsparse_status_not_implemented);
    // Batches are refused.
    ok!(rocsparse_csr_set_strided_batch(src, 2, 0, 0));
    assert_eq!(convert(h, src, csc, false), rocsparse_status_invalid_size);
    ok!(rocsparse_destroy_handle(h));
}

#[test]
fn check_spmat_reads_64_bit_indices() {
    let Some(h) = setup() else { return };
    use rocsparse_check_spmat_stage_::*;
    use rocsparse_data_status_::*;
    let check = |d: rocsparse_spmat_descr| -> (u32, u32) {
        let (mut st, mut size) = (99u32, 0usize);
        let s = unsafe {
            rocsparse_check_spmat(h, d, &mut st, rocsparse_check_spmat_stage_buffer_size, &mut size, null_mut())
        };
        if s != 0 {
            return (s, st);
        }
        (
            unsafe {
                rocsparse_check_spmat(h, d, &mut st, rocsparse_check_spmat_stage_compute, &mut size, zeros(size))
            },
            st,
        )
    };
    let ptr = vec![0i64, 2, 3];
    for idx in [(I64, I32), (I64, I64)] {
        assert_eq!(check(csr(2, 3, &ptr, &[0, 2, 1], &[1.0, 2.0, 3.0], idx, 0)), (0, rocsparse_data_status_success));
        assert_eq!(
            check(csr(2, 3, &ptr, &[2, 0, 1], &[1.0, 2.0, 3.0], idx, 0)),
            (0, rocsparse_data_status_invalid_sorting)
        );
        assert_eq!(
            check(csr(2, 3, &ptr, &[0, 5, 1], &[1.0, 2.0, 3.0], idx, 0)),
            (0, rocsparse_data_status_invalid_index)
        );
        assert_eq!(
            check(csr(2, 3, &ptr, &[0, 2, 1], &[1.0, f64::INFINITY, 3.0], idx, 0)),
            (0, rocsparse_data_status_inf)
        );
    }
    // 32-bit offsets with 64-bit indices, and half precision values: rocSPARSE has no check for them.
    assert_eq!(check(csr(2, 3, &ptr, &[0, 2, 1], &[1.0, 2.0, 3.0], (I32, I64), 0)).0, rocsparse_status_not_implemented);
    let mut half = null_mut();
    let hv = dev(&[0u16; 3]);
    ok!(rocsparse_create_csr_descr(
        &mut half,
        2,
        3,
        3,
        didx(I32, &ptr),
        didx(I32, &[0, 2, 1]),
        hv.cast(),
        I32,
        I32,
        0,
        rocsparse_datatype_f16_r
    ));
    assert_eq!(check(half).0, rocsparse_status_not_implemented);
    // COO with 64-bit indices.
    let mut coo = null_mut();
    let (r, c) = (didx(I64, &[0, 1, 1]), didx(I64, &[1, 0, 0]));
    ok!(rocsparse_create_coo_descr(&mut coo, 2, 2, 3, r, c, dev(&[1.0f64, 2.0, 3.0]).cast(), I64, 0, F64));
    assert_eq!(check(coo), (0, rocsparse_data_status_success));
    ok!(rocsparse_destroy_handle(h));
}

#[test]
fn extract_counts_on_the_device() {
    let Some(h) = setup() else { return };
    // A 3 x 3 CSR matrix with 64-bit offsets: its lower triangle, by the device count rocsparse_extract_nnz copies.
    let ptr = vec![1i64, 3, 5, 8];
    let ind = vec![1i64, 3, 1, 2, 1, 2, 3];
    let val: Vec<f64> = (1..=7).map(f64::from).collect();
    let src = csr(3, 3, &ptr, &ind, &val, (I64, I32), 1);
    let (tp, ti, tv) = (zeros(32), zeros(4 * 7), zeros(8 * 7));
    let mut dst = null_mut();
    ok!(rocsparse_create_csr_descr(&mut dst, 3, 3, 0, tp, ti, tv, I64, I32, 0, F64));
    let mut ed = null_mut();
    ok!(rocsparse_create_extract_descr(&mut ed, src, dst, 0));
    use rocsparse_extract_stage_::*;
    let mut size = 0;
    ok!(rocsparse_extract_buffer_size(h, ed, src, dst, rocsparse_extract_stage_analysis, &mut size));
    ok!(rocsparse_extract(h, ed, src, dst, rocsparse_extract_stage_analysis, size, zeros(size)));
    let mut nnz = 0i64;
    ok!(rocsparse_extract_nnz(h, ed, &mut nnz));
    ok!(rocsparse_extract(h, ed, src, dst, rocsparse_extract_stage_compute, 0, null_mut()));
    assert_eq!(nnz, 6);
    assert_eq!(gidx(I64, tp, 4), vec![0, 1, 3, 6]);
    assert_eq!(gidx(I32, ti, 6), vec![0, 0, 1, 0, 1, 2]);
    assert_eq!(peek::<f64>(tv, 6), vec![1.0, 3.0, 4.0, 5.0, 6.0, 7.0]);
    ok!(rocsparse_destroy_extract_descr(ed));
    ok!(rocsparse_destroy_handle(h));
}
