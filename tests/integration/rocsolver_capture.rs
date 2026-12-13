//! zlocm's rocSOLVER under stream capture: the routines rocSOLVER runs on the device alone (here also the large
//! problems NVIDIA's cuSOLVER takes, batches of device pointers among them) are captured into a graph whose replay
//! gives the CPU's results, the capture staying valid; the ones rocSOLVER waits for the device in (gesvd, bdsqr,
//! the hybrid mode's host iterations) return its status for that, internal_error. The tests fail
//! without a CUDA device.
#![allow(clippy::needless_range_loop, clippy::type_complexity)]

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/rocblas_mock.rs"]
mod rocblas;
#[path = "common/rocsolver.rs"]
mod rocsolver;

use rocsolver::*;
use std::ptr::null_mut;
use zlocm_cuda::{CUDA_SUCCESS, driver};

type H = Handle;
type R = *mut f64;

const INTERNAL_ERROR: u32 = 6;
/// CU_STREAM_CAPTURE_MODE_THREAD_LOCAL: other threads' calls stay legal.
const THREAD_LOCAL: u32 = 1;

#[test]
fn device_only_routines_capture_into_a_graph() {
    let (_g, h) = setup!();
    let d = driver().unwrap();
    let mut s = null_mut();
    assert_eq!(unsafe { (d.cuStreamCreate)(&mut s, 1) }, CUDA_SUCCESS);
    assert_eq!(unsafe { rocblas::rocblas_set_stream(h, s) }, 0);
    let mut rng = Rng(70);
    let (n, nrhs, batch) = (40usize, 3usize, 2usize);
    let ni = n as i32;

    // getrf_batched + getrs_batched (pointer arrays), potrf + potrs strided, geqrf_batched, syevd_batched,
    // syevdx strided (rocSOLVER's device steps under capture), gesdd strided
    let lu_a: Vec<M> = (0..batch).map(|_| M::random::<f64>(n, n, &mut rng)).collect();
    let lu_b: Vec<M> = (0..batch).map(|_| M::random::<f64>(n, nrhs, &mut rng)).collect();
    let (la, lb) = (dev_mats::<f64>(&lu_a, n), dev_mats::<f64>(&lu_b, n));
    let ipiv = dev_ints::<i32>(n, batch, 0);
    let lu_info = dev_info::<i32>(batch);
    let spd: Vec<M> = (0..batch).map(|_| M::hpd::<f64>(n, &mut rng)).collect();
    let pa = dev_mats::<f64>(&spd, n);
    let pb = dev_mats::<f64>(&lu_b, n);
    let po_info = dev_info::<i32>(batch);
    let qr_a: Vec<M> = (0..batch).map(|_| M::random::<f64>(n + 4, n, &mut rng)).collect();
    let qa = dev_mats::<f64>(&qr_a, n + 4);
    let tau = Dev::<f64>::zeros(n, batch);
    let herm: Vec<M> = (0..batch).map(|_| M::hermitian::<f64>(n, &mut rng)).collect();
    let ea = dev_mats::<f64>(&herm, n);
    let (ed, ee) = (Dev::<f64>::zeros(n, batch), Dev::<f64>::zeros(n, batch));
    let e_info = dev_info::<i32>(batch);
    let xa = dev_mats::<f64>(&herm, n);
    let (xw, xz) = (Dev::<f64>::zeros(n, batch), Dev::<f64>::zeros(n * n, batch));
    let (x_nev, x_info) = (dev_info::<i32>(batch), dev_info::<i32>(batch));
    let (il, iu) = (3usize, 12usize);
    let sv_a: Vec<M> = (0..batch).map(|_| M::random::<f64>(n, n - 4, &mut rng)).collect();
    let sa = dev_mats::<f64>(&sv_a, n);
    let k = n - 4;
    let (ss, su, sv) = (Dev::<f64>::zeros(k, batch), Dev::<f64>::zeros(n * k, batch), Dev::<f64>::zeros(k * k, batch));
    let s_info = dev_info::<i32>(batch);
    // the routines rocSOLVER waits for the device in
    let g_a = dev_mats::<f64>(&sv_a[..1], n);
    let (g_s, g_e) = (Dev::<f64>::zeros(k, 1), Dev::<f64>::zeros(k, 1));
    let g_info = dev_info::<i32>(1);
    let (bd_d, bd_e) = (dev_reals::<f64>(&[vec![1.0, 2.0, 3.0]], 3), dev_reals::<f64>(&[vec![0.5, 0.5]], 3));
    let bd_info = dev_info::<i32>(1);
    let (st_d, st_e) = (dev_reals::<f64>(&[vec![1.0, 2.0, 3.0]], 3), dev_reals::<f64>(&[vec![0.5, 0.5]], 3));
    let st_info = dev_info::<i32>(1);
    // this thread's cuSOLVER handle, made outside the capture (making it would invalidate one)
    let warm = dev_mats::<f64>(&spd[..1], n);
    let warm_info = dev_info::<i32>(1);
    assert_eq!(
        rs!("rocsolver_dpotrf", (H, u32, i32, R, i32, *mut i32); h, 122, ni, warm.ptr(), ni, warm_info.ptr()),
        0
    );
    sync();

    assert_eq!(unsafe { (d.cuStreamBeginCapture_v2)(s, THREAD_LOCAL) }, CUDA_SUCCESS);
    let bi = batch as i32;
    let mut statuses = vec![];
    statuses.push(rs!("rocsolver_dgetrf_batched", (H, i32, i32, *const R, i32, *mut i32, i64, *mut i32, i32);
        h, ni, ni, la.array(), ni, ipiv.ptr(), ipiv.stride, lu_info.ptr(), bi));
    statuses
        .push(rs!("rocsolver_dgetrs_batched", (H, u32, i32, i32, *const R, i32, *const i32, i64, *const R, i32, i32);
        h, 111, ni, nrhs as i32, la.array(), ni, ipiv.ptr(), ipiv.stride, lb.array(), ni, bi));
    statuses.push(rs!("rocsolver_dpotrf_strided_batched", (H, u32, i32, R, i32, i64, *mut i32, i32);
        h, 122, ni, pa.ptr(), ni, pa.stride, po_info.ptr(), bi));
    statuses.push(rs!("rocsolver_dpotrs_strided_batched", (H, u32, i32, i32, R, i32, i64, R, i32, i64, i32);
        h, 122, ni, nrhs as i32, pa.ptr(), ni, pa.stride, pb.ptr(), ni, pb.stride, bi));
    statuses.push(rs!("rocsolver_dgeqrf_batched", (H, i32, i32, *const R, i32, R, i64, i32);
        h, ni + 4, ni, qa.array(), ni + 4, tau.ptr(), tau.stride, bi));
    statuses.push(rs!("rocsolver_dsyevd_batched", (H, u32, u32, i32, *const R, i32, R, i64, R, i64, *mut i32, i32);
        h, 211, 122, ni, ea.array(), ni, ed.ptr(), ed.stride, ee.ptr(), ee.stride, e_info.ptr(), bi));
    statuses.push(rs!("rocsolver_dsyevdx_strided_batched",
        (H, u32, u32, u32, i32, R, i32, i64, f64, f64, i32, i32, *mut i32, R, i64, R, i32, i64, *mut i32, i32);
        h, 211, 233, 121, ni, xa.ptr(), ni, xa.stride, 0.0, 0.0, il as i32, iu as i32, x_nev.ptr(), xw.ptr(), xw.stride,
        xz.ptr(), ni, xz.stride, x_info.ptr(), bi));
    statuses.push(rs!("rocsolver_dgesdd_strided_batched",
        (H, u32, u32, i32, i32, R, i32, i64, R, i64, R, i32, i64, R, i32, i64, *mut i32, i32);
        h, 192, 192, ni, k as i32, sa.ptr(), ni, sa.stride, ss.ptr(), ss.stride, su.ptr(), ni, su.stride, sv.ptr(),
        k as i32, sv.stride, s_info.ptr(), bi));
    let waits = [
        rs!("rocsolver_dgesvd", (H, u32, u32, i32, i32, R, i32, R, R, i32, R, i32, R, u32, *mut i32);
            h, 194, 194, ni, k as i32, g_a.ptr(), ni, g_s.ptr(), null_mut(), 1, null_mut(), 1, g_e.ptr(), 0, g_info.ptr()),
        rs!("rocsolver_dbdsqr", (H, u32, i32, i32, i32, i32, R, R, R, i32, R, i32, R, i32, *mut i32);
            h, 121, 3, 0, 0, 0, bd_d.ptr(), bd_e.ptr(), null_mut(), 1, null_mut(), 1, null_mut(), 1, bd_info.ptr()),
        {
            assert_eq!(rs!("rocsolver_set_alg_mode", (H, u32, u32); h, 403, 292), 0);
            let st = rs!("rocsolver_dsterf", (H, i32, R, R, *mut i32); h, 3, st_d.ptr(), st_e.ptr(), st_info.ptr());
            assert_eq!(rs!("rocsolver_set_alg_mode", (H, u32, u32); h, 403, 291), 0);
            st
        },
    ];
    let mut graph = null_mut();
    assert_eq!(unsafe { (d.cuStreamEndCapture)(s, &mut graph) }, CUDA_SUCCESS, "the capture stays valid");
    assert_eq!(statuses, vec![0; statuses.len()], "getrf, getrs, potrf, potrs, geqrf, syevd, syevdx, gesdd");
    assert_eq!(waits, [INTERNAL_ERROR; 3], "gesvd, bdsqr, hybrid sterf: rocSOLVER's status under capture");

    // nothing ran yet; the graph's replay computes
    let mut exec = null_mut();
    unsafe {
        assert_eq!((d.cuGraphInstantiateWithFlags)(&mut exec, graph, 0), CUDA_SUCCESS);
        assert_eq!((d.cuGraphLaunch)(exec, s), CUDA_SUCCESS);
        assert_eq!((d.cuStreamSynchronize)(s), CUDA_SUCCESS);
    }
    let tl = tol::<f64>(n) * 100.0;
    for j in 0..batch {
        assert_eq!(get_ints(&lu_info, j, 1)[0], 0);
        let want = solve(&lu_a[j], &lu_b[j]);
        close(&get_mat::<f64>(&lb, j, n, nrhs, n), &want, tl * want.norm().max(1.0), "getrf + getrs");
        assert_eq!(get_ints(&po_info, j, 1)[0], 0);
        let want = solve(&spd[j], &lu_b[j]);
        close(&get_mat::<f64>(&pb, j, n, nrhs, n), &want, tl * want.norm().max(1.0), "potrf + potrs");
        let r = get_mat::<f64>(&qa, j, n + 4, n, n + 4).rows(0, n).tri(true, false);
        let ata = qr_a[j].h().mul(&qr_a[j]);
        close(&r.h().mul(&r), &ata, tl * ata.norm(), "geqrf: R^T R = A^T A");
        assert_eq!(get_ints(&e_info, j, 1)[0], 0);
        let w = get_reals::<f64>(&ed, j, n);
        close_v(&w, &eigvals(&herm[j]), tl, "syevd");
        eigpairs::<f64>(&herm[j], &get_mat::<f64>(&ea, j, n, n, n), &w, "syevd vectors");
        assert_eq!((get_ints(&x_nev, j, 1)[0], get_ints(&x_info, j, 1)[0]), ((iu - il + 1) as i64, 0));
        let w = get_reals::<f64>(&xw, j, iu - il + 1);
        close_v(&w, &eigvals(&herm[j])[il - 1..iu], tl, "syevdx");
        eigpairs::<f64>(&herm[j], &get_mat::<f64>(&xz, j, n, iu - il + 1, n), &w, "syevdx vectors");
        assert_eq!(get_ints(&s_info, j, 1)[0], 0);
        let s = get_reals::<f64>(&ss, j, k);
        close_v(&s, &svals(&sv_a[j]), tl * sv_a[j].norm(), "gesdd");
        let (u, vh) = (get_mat::<f64>(&su, j, n, k, n), get_mat::<f64>(&sv, j, k, k, k));
        close(&u.mul(&M::diag(&s)).mul(&vh), &sv_a[j], tl * sv_a[j].norm(), "gesdd: U S V^T");
    }
    unsafe {
        assert_eq!((d.cuGraphExecDestroy)(exec), CUDA_SUCCESS);
        assert_eq!((d.cuGraphDestroy)(graph), CUDA_SUCCESS);
        assert_eq!(rocblas::rocblas_set_stream(h, null_mut()), 0);
        assert_eq!((d.cuStreamDestroy_v2)(s), CUDA_SUCCESS);
    }
}

/// stedc of one tridiagonal of order 1100 multiplies each level's merge blocks by rocsolver_gemm per block: strided
/// where 1100 divides by the level's block count, else on the device pointer arrays of the two block sizes, which
/// a kernel writes on the stream. Captured, the call stays valid and the replay gives the uncaptured run's bits.
#[test]
fn stedc_per_block_products_capture_into_a_graph() {
    let (_g, h) = setup!();
    let d = driver().unwrap();
    let mut s = null_mut();
    assert_eq!(unsafe { (d.cuStreamCreate)(&mut s, 1) }, CUDA_SUCCESS);
    assert_eq!(unsafe { rocblas::rocblas_set_stream(h, s) }, 0);
    let n = 1100usize;
    let mut rng = Rng(71);
    let d0: Vec<f64> = (0..n).map(|_| rng.f() * 2.0).collect();
    let e0: Vec<f64> = (0..n - 1).map(|_| 0.3 + 0.7 * rng.f().abs()).collect();
    let stedc = |dd: &Dev<f64>, de: &Dev<f64>, c: &Dev<f64>, info: &Dev<i32>| {
        rs!("rocsolver_dstedc", (H, u32, i32, R, R, R, i32, *mut i32);
            h, 212, n as i32, dd.ptr(), de.ptr(), c.ptr(), n as i32, info.ptr())
    };
    // the uncaptured run (also sizing the handle's workspace outside the capture)
    let (rd, re) = (dev_reals::<f64>(std::slice::from_ref(&d0), n), dev_reals::<f64>(std::slice::from_ref(&e0), n));
    let rc = Dev::<f64>::zeros(n * n, 1);
    let rinfo = dev_info::<i32>(1);
    assert_eq!(stedc(&rd, &re, &rc, &rinfo), 0);
    unsafe { assert_eq!((d.cuStreamSynchronize)(s), CUDA_SUCCESS) };

    let (cd, ce) = (dev_reals::<f64>(std::slice::from_ref(&d0), n), dev_reals::<f64>(std::slice::from_ref(&e0), n));
    let cc = Dev::<f64>::zeros(n * n, 1);
    let cinfo = dev_info::<i32>(1);
    assert_eq!(unsafe { (d.cuStreamBeginCapture_v2)(s, THREAD_LOCAL) }, CUDA_SUCCESS);
    let st = stedc(&cd, &ce, &cc, &cinfo);
    let mut graph = null_mut();
    assert_eq!(unsafe { (d.cuStreamEndCapture)(s, &mut graph) }, CUDA_SUCCESS, "the capture stays valid");
    assert_eq!(st, 0);
    let mut exec = null_mut();
    unsafe {
        assert_eq!((d.cuGraphInstantiateWithFlags)(&mut exec, graph, 0), CUDA_SUCCESS);
        assert_eq!((d.cuGraphLaunch)(exec, s), CUDA_SUCCESS);
        assert_eq!((d.cuStreamSynchronize)(s), CUDA_SUCCESS);
    }
    assert_eq!((get_ints(&rinfo, 0, 1)[0], get_ints(&cinfo, 0, 1)[0]), (0, 0));
    let (w, v) = (cd.get(0), cc.get(0));
    assert_eq!(w, rd.get(0), "the replay's eigenvalues are the uncaptured run's");
    assert_eq!(v, rc.get(0), "the replay's vectors are the uncaptured run's");
    // T v = w v for every column, ascending eigenvalues, and orthonormal columns (sampled)
    let tl = tol::<f64>(n) * 10.0;
    for j in 0..n {
        let col = &v[j * n..(j + 1) * n];
        let mut r = 0.0f64;
        for i in 0..n {
            let mut tv = d0[i] * col[i];
            if i > 0 {
                tv += e0[i - 1] * col[i - 1];
            }
            if i + 1 < n {
                tv += e0[i] * col[i + 1];
            }
            r = r.max((tv - w[j] * col[i]).abs());
        }
        assert!(r <= tl * 3.0, "column {j}: residual {r:e}");
        assert!(j == 0 || w[j - 1] <= w[j], "ascending");
    }
    for j in (0..n).step_by(97) {
        for k in 0..n {
            let dot: f64 = (0..n).map(|i| v[j * n + i] * v[k * n + i]).sum();
            let want = if j == k { 1.0 } else { 0.0 };
            assert!((dot - want).abs() <= tl, "columns {j} and {k}: {dot:e}");
        }
    }
    unsafe {
        assert_eq!((d.cuGraphExecDestroy)(exec), CUDA_SUCCESS);
        assert_eq!((d.cuGraphDestroy)(graph), CUDA_SUCCESS);
        assert_eq!(rocblas::rocblas_set_stream(h, null_mut()), 0);
        assert_eq!((d.cuStreamDestroy_v2)(s), CUDA_SUCCESS);
    }
}
