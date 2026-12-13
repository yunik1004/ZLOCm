//! zlocm's rocSPARSE compute calls under CUDA stream capture in thread-local mode (the tests run in parallel, and
//! global mode would forbid the other tests' allocations): each call after its analysis or buffer-size step is
//! captured (which fails on a synchronization or a cudaMalloc), the graph checked to hold no memory allocation or
//! free (stream-ordered allocations), then replayed on fresh inputs and compared with the CPU. Each test returns
//! early, passing, when there is no CUDA device or no cuSPARSE.
#![allow(clippy::macro_metavars_in_unsafe)] // `ok!` wraps the call it checks

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/prec.rs"]
mod prec;
#[path = "common/sparse.rs"]
mod sparse;

use prec::*;
use sparse::*;
use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_cuda::{CUDA_SUCCESS, driver};

const REUSE: u32 = rocsparse_analysis_policy_::rocsparse_analysis_policy_reuse;
const AUTO: u32 = rocsparse_solve_policy_::rocsparse_solve_policy_auto;
const F64: u32 = rocsparse_datatype_::rocsparse_datatype_f64_r;
/// `CU_GRAPH_NODE_TYPE_MEM_ALLOC`, `CU_GRAPH_NODE_TYPE_MEM_FREE` and `CU_GRAPH_NODE_TYPE_HOST`.
const MEM_ALLOC: i32 = 10;
const MEM_FREE: i32 = 11;
const HOST_NODE: i32 = 3;

/// A stream the handle works on, for capture.
fn stream(h: rocsparse_handle) -> *mut c_void {
    let d = driver().unwrap();
    let mut s = null_mut();
    assert_eq!(unsafe { (d.cuStreamCreate)(&mut s, 1) }, CUDA_SUCCESS);
    ok!(rocsparse_set_stream(h, s as hipStream_t));
    s.cast()
}

/// A graph of what `f` does on stream `s`, captured in thread-local mode: `f`'s calls must neither synchronize nor
/// allocate outside the stream (capture fails otherwise), and the graph holds no allocation, free or host node.
/// Returns the executable graph.
fn capture(s: *mut c_void, what: &str, f: impl FnOnce()) -> *mut c_void {
    let d = driver().unwrap();
    let s = s.cast();
    assert_eq!(unsafe { (d.cuStreamBeginCapture_v2)(s, 1) }, CUDA_SUCCESS);
    f();
    let mut g = null_mut();
    assert_eq!(unsafe { (d.cuStreamEndCapture)(s, &mut g) }, CUDA_SUCCESS, "{what}: capture");
    let mut n = 0usize;
    assert_eq!(unsafe { (d.cuGraphGetNodes)(g, null_mut(), &mut n) }, CUDA_SUCCESS);
    let mut nodes = vec![null_mut(); n];
    assert_eq!(unsafe { (d.cuGraphGetNodes)(g, nodes.as_mut_ptr(), &mut n) }, CUDA_SUCCESS);
    assert!(n > 0, "{what}: an empty graph");
    for &node in &nodes {
        let mut t = 0;
        assert_eq!(unsafe { (d.cuGraphNodeGetType)(node, &mut t) }, CUDA_SUCCESS);
        assert!(![MEM_ALLOC, MEM_FREE, HOST_NODE].contains(&t), "{what}: a node of type {t}");
    }
    let mut e = null_mut();
    assert_eq!(unsafe { (d.cuGraphInstantiateWithFlags)(&mut e, g, 0) }, CUDA_SUCCESS);
    assert_eq!(unsafe { (d.cuGraphDestroy)(g) }, CUDA_SUCCESS);
    e.cast()
}

/// Runs the executable graph `e` on `s` and waits for it.
fn replay(e: *mut c_void, s: *mut c_void) {
    let d = driver().unwrap();
    unsafe {
        assert_eq!((d.cuGraphLaunch)(e.cast(), s.cast()), CUDA_SUCCESS);
        assert_eq!((d.cuStreamSynchronize)(s.cast()), CUDA_SUCCESS);
    }
}

fn finish(h: rocsparse_handle, e: *mut c_void, s: *mut c_void) {
    let d = driver().unwrap();
    unsafe {
        if !e.is_null() {
            assert_eq!((d.cuGraphExecDestroy)(e.cast()), CUDA_SUCCESS);
        }
        ok!(rocsparse_set_stream(h, null_mut()));
        assert_eq!((d.cuStreamDestroy_v2)(s.cast()), CUDA_SUCCESS);
        ok!(rocsparse_destroy_handle(h));
    }
}

/// Overwrites device memory with `data`.
fn put<T: Copy>(p: *mut T, data: &[T]) {
    let d = driver().unwrap();
    assert_eq!(unsafe { (d.cuMemcpy)(p as u64, data.as_ptr() as u64, size_of_val(data)) }, CUDA_SUCCESS);
}

/// `n` values of device memory `p`, kept.
fn peek<T: Copy + Default>(p: *mut T, n: usize) -> Vec<T> {
    let d = driver().unwrap();
    let mut out = vec![T::default(); n];
    assert_eq!(unsafe { (d.cuMemcpy)(out.as_mut_ptr() as u64, p as u64, size_of_val(out.as_slice())) }, CUDA_SUCCESS);
    out
}

/// op(A) x for a dense row-major m x n A.
fn matvec(a: &[f64], m: usize, n: usize, trans: bool, x: &[f64]) -> Vec<f64> {
    let (rows, cols) = if trans { (n, m) } else { (m, n) };
    (0..rows).map(|i| (0..cols).map(|j| if trans { a[j * n + i] } else { a[i * n + j] } * x[j]).sum()).collect()
}

fn axpby(alpha: f64, x: &[f64], beta: f64, y: &[f64]) -> Vec<f64> {
    x.iter().zip(y).map(|(x, y)| alpha * x + beta * y).collect()
}

#[test]
fn csrmv_captures() {
    let Some(h) = setup() else { return };
    let s = stream(h);
    let (m, n) = (70, 50);
    let a = Csr::<f64>::random(m, n, 0.1, false, 71);
    let dense = a.dense();
    let mut r = Rng::new(72);
    let (x, xt, y0): (Vec<f64>, Vec<f64>, Vec<f64>) = (r.values(n), r.values(m), r.values(m.max(n)));
    let (dv, dp, di) = (dev(&a.val), dev(&a.ptr), dev(&a.ind));
    let (dx, dxt, dy) = (dev(&x), dev(&xt), dev(&y0));
    let d = descr(0);
    let (alpha, beta) = (1.5, -0.5);
    let (mi, ni, nnz) = (m as i32, n as i32, a.nnz() as i32);
    let none = rocsparse_operation_::rocsparse_operation_none;
    let tr = rocsparse_operation_::rocsparse_operation_transpose;
    // Without analysis (zlocm's kernels), then with (cuSPARSE's SpMV with the buffer of the analysis).
    for analysed in [false, true] {
        for trans in [none, tr] {
            let info = info();
            if analysed {
                ok!(rocsparse_dcsrmv_analysis(h, trans, mi, ni, nnz, d, dv, dp, di, info));
            }
            let (src, len) = if trans == none { (dx, m) } else { (dxt, n) };
            let e = capture(s, "csrmv", || {
                ok!(rocsparse_dcsrmv(h, trans, mi, ni, nnz, &alpha, d, dv, dp, di, info, src, &beta, dy));
            });
            put(dy, &y0);
            replay(e, s);
            let ax = matvec(&dense, m, n, trans == tr, if trans == none { &x } else { &xt });
            let want = axpby(alpha, &ax, beta, &y0[..len]);
            close(&peek(dy, len), &want, &format!("csrmv analysed {analysed} trans {trans}"));
            unsafe { (d_exec_destroy(e), rocsparse_destroy_mat_info(info)) };
        }
    }
    finish(h, null_mut(), s);
}

/// Destroys an executable graph.
fn d_exec_destroy(e: *mut c_void) {
    assert_eq!(unsafe { (driver().unwrap().cuGraphExecDestroy)(e.cast()) }, CUDA_SUCCESS);
}

#[test]
fn csrsv_solve_captures() {
    let Some(h) = setup() else { return };
    let s = stream(h);
    let n = 60;
    let a = Csr::<f64>::random(n, n, 0.1, true, 73);
    let x: Vec<f64> = Rng::new(74).values(n);
    let (dv, dp, di, dx, dy) = (dev(&a.val), dev(&a.ptr), dev(&a.ind), dev(&x), dev(&vec![0.0; n]));
    let (d, info) = (tri_descr(0, false, false), info());
    let (ni, nnz) = (n as i32, a.nnz() as i32);
    let none = rocsparse_operation_::rocsparse_operation_none;
    let mut size = 0;
    ok!(rocsparse_dcsrsv_buffer_size(h, none, ni, nnz, d, dv, dp, di, info, &mut size));
    let buf = dev(&vec![0u8; size]) as *mut c_void;
    ok!(rocsparse_dcsrsv_analysis(h, none, ni, nnz, d, dv, dp, di, info, REUSE, AUTO, buf));
    let alpha = 2.0;
    let e = capture(s, "csrsv_solve", || {
        ok!(rocsparse_dcsrsv_solve(h, none, ni, nnz, &alpha, d, dv, dp, di, info, dx, dy, AUTO, buf));
    });
    replay(e, s);
    let want = tri_solve(&op_tri(&a.dense(), n, false, false, OP_N), n, &scale(alpha, &x));
    close(&peek(dy, n), &want, "csrsv_solve");
    finish(h, e, s);
}

#[test]
fn spmv_and_spmm_capture() {
    let Some(h) = setup() else { return };
    let s = stream(h);
    let (m, k, n) = (40, 30, 5);
    let a = Csr::<f64>::random(m, k, 0.15, false, 75);
    let dense = a.dense();
    let mut r = Rng::new(76);
    let (b, c0): (Vec<f64>, Vec<f64>) = (r.values(k * n), r.values(m * n));
    let (dv, dp, di, db, dc) = (dev(&a.val), dev(&a.ptr), dev(&a.ind), dev(&b), dev(&c0));
    let mut ma = null_mut();
    let (i32t, base) =
        (rocsparse_indextype_::rocsparse_indextype_i32, rocsparse_index_base_::rocsparse_index_base_zero);
    let (mi, ki, nnz) = (m as i64, k as i64, a.nnz() as i64);
    ok!(rocsparse_create_csr_descr(&mut ma, mi, ki, nnz, dp.cast(), di.cast(), dv.cast(), i32t, i32t, base, F64));
    let col = rocsparse_order_::rocsparse_order_column;
    let (mut mb, mut mc) = (null_mut(), null_mut());
    ok!(rocsparse_create_dnmat_descr(&mut mb, ki, n as i64, ki, db.cast(), F64, col));
    ok!(rocsparse_create_dnmat_descr(&mut mc, mi, n as i64, mi, dc.cast(), F64, col));
    let none = rocsparse_operation_::rocsparse_operation_none;
    let (alpha, beta) = (2.0f64, 0.5f64);
    let (pa, pb) = ((&alpha as *const f64).cast(), (&beta as *const f64).cast());
    use rocsparse_spmm_stage_::*;
    let mut size = 0usize;
    ok!(rocsparse_spmm(
        h,
        none,
        none,
        pa,
        ma,
        mb,
        pb,
        mc,
        F64,
        0,
        rocsparse_spmm_stage_buffer_size,
        &mut size,
        null_mut()
    ));
    let buf = dev(&vec![0u8; size]) as *mut c_void;
    ok!(rocsparse_spmm(h, none, none, pa, ma, mb, pb, mc, F64, 0, rocsparse_spmm_stage_preprocess, &mut size, buf));
    let e = capture(s, "spmm", || {
        ok!(rocsparse_spmm(h, none, none, pa, ma, mb, pb, mc, F64, 0, rocsparse_spmm_stage_compute, &mut size, buf));
    });
    let other = stream(h);
    let d = driver().unwrap();
    for (scale, active) in [(1.0, s), (-2.0, other), (0.5, s)] {
        ok!(rocsparse_set_stream(h, active.cast()));
        let seed: Vec<f64> = c0.iter().map(|v| scale * v).collect();
        assert_eq!(
            unsafe {
                (d.cuMemcpyHtoDAsync_v2)(dc as u64, seed.as_ptr().cast(), size_of_val(seed.as_slice()), active.cast())
            },
            CUDA_SUCCESS
        );
        replay(e, active);
        let mut want = vec![0.0; m * n];
        for j in 0..n {
            let col = matvec(&dense, m, k, false, &b[j * k..(j + 1) * k]);
            for i in 0..m {
                want[j * m + i] = alpha * col[i] + beta * seed[j * m + i];
            }
        }
        close(&peek(dc, m * n), &want, "spmm");
    }
    assert_eq!(unsafe { (d.cuStreamDestroy_v2)(other.cast()) }, CUDA_SUCCESS);
    d_exec_destroy(e);
    // SpMV on the first column.
    let (mut vx, mut vy) = (null_mut(), null_mut());
    ok!(rocsparse_create_dnvec_descr(&mut vx, ki, db.cast(), F64));
    ok!(rocsparse_create_dnvec_descr(&mut vy, mi, dc.cast(), F64));
    use rocsparse_spmv_stage_::*;
    ok!(rocsparse_spmv(h, none, pa, ma, vx, pb, vy, F64, 0, rocsparse_spmv_stage_buffer_size, &mut size, null_mut()));
    let buf2 = dev(&vec![0u8; size]) as *mut c_void;
    ok!(rocsparse_spmv(h, none, pa, ma, vx, pb, vy, F64, 0, rocsparse_spmv_stage_preprocess, &mut size, buf2));
    let e = capture(s, "spmv", || {
        ok!(rocsparse_spmv(h, none, pa, ma, vx, pb, vy, F64, 0, rocsparse_spmv_stage_compute, &mut size, buf2));
    });
    put(dc, &c0);
    replay(e, s);
    let want = axpby(alpha, &matvec(&dense, m, k, false, &b[..k]), beta, &c0[..m]);
    close(&peek(dc, m), &want, "spmv");
    unsafe {
        rocsparse_destroy_dnvec_descr(vx);
        rocsparse_destroy_dnvec_descr(vy);
        rocsparse_destroy_dnmat_descr(mb);
        rocsparse_destroy_dnmat_descr(mc);
        rocsparse_destroy_spmat_descr(ma);
    }
    finish(h, e, s);
}

#[test]
fn spgemm_compute_captures() {
    let Some(h) = setup() else { return };
    let s = stream(h);
    let (m, k, n) = (30, 20, 25);
    let (a, b) = (Csr::<f64>::random(m, k, 0.15, false, 77), Csr::<f64>::random(k, n, 0.15, false, 78));
    let (av, ap, ai) = (dev(&a.val), dev(&a.ptr), dev(&a.ind));
    let (bv, bp, bi) = (dev(&b.val), dev(&b.ptr), dev(&b.ind));
    let (i32t, base) =
        (rocsparse_indextype_::rocsparse_indextype_i32, rocsparse_index_base_::rocsparse_index_base_zero);
    let mk = |r: usize, c: usize, nnz: usize, p: *mut i32, i: *mut i32, v: *mut f64| {
        let mut d = null_mut();
        ok!(rocsparse_create_csr_descr(
            &mut d,
            r as i64,
            c as i64,
            nnz as i64,
            p.cast(),
            i.cast(),
            v.cast(),
            i32t,
            i32t,
            base,
            F64
        ));
        d
    };
    let (ma, mb) = (mk(m, k, a.nnz(), ap, ai, av), mk(k, n, b.nnz(), bp, bi, bv));
    let cp = dev(&vec![0i32; m + 1]);
    let mc = mk(m, n, 0, cp, null_mut(), null_mut());
    // D: an empty matrix, beta 0.
    let dp0 = dev(&vec![0i32; m + 1]);
    let md = mk(m, n, 0, dp0, null_mut(), null_mut());
    let beta = 0.0f64;
    let pb: *const c_void = (&beta as *const f64).cast();
    let none = rocsparse_operation_::rocsparse_operation_none;
    let alpha = 1.25f64;
    let pa = (&alpha as *const f64).cast();
    use rocsparse_spgemm_stage_::*;
    let mut size = 0usize;
    ok!(rocsparse_spgemm(
        h,
        none,
        none,
        pa,
        ma,
        mb,
        pb,
        md,
        mc,
        F64,
        0,
        rocsparse_spgemm_stage_buffer_size,
        &mut size,
        null_mut()
    ));
    let buf = dev(&vec![0u8; size]) as *mut c_void;
    ok!(rocsparse_spgemm(h, none, none, pa, ma, mb, pb, md, mc, F64, 0, rocsparse_spgemm_stage_nnz, &mut size, buf));
    let (mut r, mut c, mut nnz) = (0, 0, 0);
    ok!(rocsparse_spmat_get_size(mc, &mut r, &mut c, &mut nnz));
    let (ci, cv) = (dev(&vec![0i32; nnz as usize]), dev(&vec![0.0f64; nnz as usize]));
    ok!(rocsparse_csr_set_pointers(mc, cp.cast(), ci.cast(), cv.cast()));
    let e = capture(s, "spgemm", || {
        ok!(rocsparse_spgemm(
            h,
            none,
            none,
            pa,
            ma,
            mb,
            pb,
            md,
            mc,
            F64,
            0,
            rocsparse_spgemm_stage_compute,
            &mut size,
            buf
        ));
    });
    put(ci, &vec![0i32; nnz as usize]);
    put(cv, &vec![0.0f64; nnz as usize]);
    replay(e, s);
    let (p, i, v) = (peek(cp, m + 1), peek(ci, nnz as usize), peek(cv, nnz as usize));
    let mut got = vec![0.0; m * n];
    for row in 0..m {
        for q in p[row] as usize..p[row + 1] as usize {
            got[row * n + i[q] as usize] += v[q];
        }
    }
    let (ad, bd) = (a.dense(), b.dense());
    let mut want = vec![0.0; m * n];
    for row in 0..m {
        for j in 0..n {
            want[row * n + j] = alpha * (0..k).map(|q| ad[row * k + q] * bd[q * n + j]).sum::<f64>();
        }
    }
    close(&got, &want, "spgemm");
    unsafe {
        rocsparse_destroy_spmat_descr(ma);
        rocsparse_destroy_spmat_descr(mb);
        rocsparse_destroy_spmat_descr(mc);
        rocsparse_destroy_spmat_descr(md);
    }
    finish(h, e, s);
}

#[test]
fn csric0_and_csrilu0_capture() {
    let Some(h) = setup() else { return };
    let s = stream(h);
    let n = 50;
    let mut dense = hpd::<f64>(n, 0.1, 79);
    for i in (0..n).step_by(4) {
        dense[i * n + i] = -dense[i * n + i];
    }
    let a = csr_of(&dense, n, |i, j| dense[i * n + j] != 0.0);
    let (dv, dp, di) = (dev(&a.val), dev(&a.ptr), dev(&a.ind));
    let (ni, nnz) = (n as i32, a.nnz() as i32);
    for ic in [true, false] {
        let (d, info) = (descr(0), info());
        let mut size = 0;
        if ic {
            ok!(rocsparse_dcsric0_buffer_size(h, ni, nnz, d, dv, dp, di, info, &mut size));
        } else {
            ok!(rocsparse_dcsrilu0_buffer_size(h, ni, nnz, d, dv, dp, di, info, &mut size));
        }
        let buf = dev(&vec![0u8; size]) as *mut c_void;
        if ic {
            ok!(rocsparse_dcsric0_analysis(h, ni, nnz, d, dv, dp, di, info, REUSE, AUTO, buf));
        } else {
            ok!(rocsparse_dcsrilu0_analysis(h, ni, nnz, d, dv, dp, di, info, REUSE, AUTO, buf));
        }
        let e = capture(s, "factorization", || {
            if ic {
                ok!(rocsparse_dcsric0(h, ni, nnz, d, dv, dp, di, info, AUTO, buf));
            } else {
                ok!(rocsparse_dcsrilu0(h, ni, nnz, d, dv, dp, di, info, AUTO, buf));
            }
        });
        put(dv, &a.val);
        replay(e, s);
        let want = if ic { ic0_rocsparse::<f64, f64>(&a, 0.0).0 } else { ilu0_rocsparse::<f64, f64>(&a, 0.0, None).0 };
        same(&peek(dv, a.nnz()), &want, if ic { "csric0" } else { "csrilu0" });
        put(dv, &a.val);
        d_exec_destroy(e);
        done(d, info);
    }
    finish(h, null_mut(), s);
}

#[test]
fn sparse_to_sparse_and_extract_capture() {
    let Some(h) = setup() else { return };
    let s = stream(h);
    let (m, n) = (40usize, 30usize);
    let a = Csr::<f64>::random(m, n, 0.2, true, 91);
    let (av, ap, ai) = (dev(&a.val), dev(&a.ptr), dev(&a.ind));
    let (i32t, base) = (rocsparse_indextype_::rocsparse_indextype_i32, 0);
    let mut src = null_mut();
    ok!(rocsparse_create_csr_descr(
        &mut src,
        m as i64,
        n as i64,
        a.nnz() as i64,
        ap.cast(),
        ai.cast(),
        av.cast(),
        i32t,
        i32t,
        base,
        F64
    ));
    // CSR to CSC: the compute stage (a sort by column) after the analysis.
    let (cp, ri, cv) = (dev(&vec![0i32; n + 1]), dev(&vec![0i32; a.nnz()]), dev(&vec![0.0f64; a.nnz()]));
    let mut csc = null_mut();
    ok!(rocsparse_create_csc_descr(
        &mut csc,
        m as i64,
        n as i64,
        0,
        cp.cast(),
        ri.cast(),
        cv.cast(),
        i32t,
        i32t,
        0,
        F64
    ));
    let mut sd = null_mut();
    ok!(rocsparse_create_sparse_to_sparse_descr(&mut sd, src, csc, 0));
    use rocsparse_sparse_to_sparse_stage_::*;
    let mut size = 0;
    ok!(rocsparse_sparse_to_sparse_buffer_size(h, sd, src, csc, rocsparse_sparse_to_sparse_stage_analysis, &mut size));
    ok!(rocsparse_sparse_to_sparse(h, sd, src, csc, rocsparse_sparse_to_sparse_stage_analysis, size, null_mut()));
    ok!(rocsparse_sparse_to_sparse_buffer_size(h, sd, src, csc, rocsparse_sparse_to_sparse_stage_compute, &mut size));
    let buf = dev(&vec![0u8; size]) as *mut c_void;
    let e = capture(s, "csr to csc", || {
        ok!(rocsparse_sparse_to_sparse(h, sd, src, csc, rocsparse_sparse_to_sparse_stage_compute, size, buf));
    });
    replay(e, s);
    let dense = a.dense();
    let (cols, rows, vals) = (peek(cp, n + 1), peek(ri, a.nnz()), peek(cv, a.nnz()));
    for c in 0..n {
        let want: Vec<(i32, f64)> =
            (0..m).filter(|&r| dense[r * n + c] != 0.0).map(|r| (r as i32, dense[r * n + c])).collect();
        let got: Vec<(i32, f64)> = (cols[c] as usize..cols[c + 1] as usize).map(|k| (rows[k], vals[k])).collect();
        assert_eq!(got, want, "column {c}");
    }
    d_exec_destroy(e);
    ok!(rocsparse_destroy_sparse_to_sparse_descr(sd));
    // Extraction of the lower triangle: the compute stage after the analysis.
    let mut low = null_mut();
    let (lp, li, lv) = (dev(&vec![0i32; m + 1]), dev(&vec![0i32; a.nnz()]), dev(&vec![0.0f64; a.nnz()]));
    ok!(rocsparse_create_csr_descr(
        &mut low,
        m as i64,
        n as i64,
        0,
        lp.cast(),
        li.cast(),
        lv.cast(),
        i32t,
        i32t,
        0,
        F64
    ));
    let mut ed = null_mut();
    ok!(rocsparse_create_extract_descr(&mut ed, src, low, 0));
    use rocsparse_extract_stage_::*;
    ok!(rocsparse_extract(h, ed, src, low, rocsparse_extract_stage_analysis, 0, null_mut()));
    let e = capture(s, "extract", || {
        ok!(rocsparse_extract(h, ed, src, low, rocsparse_extract_stage_compute, 0, null_mut()));
    });
    replay(e, s);
    let (lptr, lind, lval) = (peek(lp, m + 1), peek(li, a.nnz()), peek(lv, a.nnz()));
    for r in 0..m {
        let want: Vec<(i32, f64)> =
            (0..=r.min(n - 1)).filter(|&c| dense[r * n + c] != 0.0).map(|c| (c as i32, dense[r * n + c])).collect();
        let got: Vec<(i32, f64)> = (lptr[r] as usize..lptr[r + 1] as usize).map(|k| (lind[k], lval[k])).collect();
        assert_eq!(got, want, "row {r}");
    }
    d_exec_destroy(e);
    ok!(rocsparse_destroy_extract_descr(ed));
    finish(h, null_mut(), s);
}
