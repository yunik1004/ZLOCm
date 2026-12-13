//! zlocm's rocSOLVER on zlocm's rocBLAS handles (zlocm-rocblas linked in, in place of the tests' stand-in): handles
//! and streams, the device memory protocol (size query, then borrowed workspace), and drivers on both the kernel and
//! the cuSOLVER paths, against CPU references. The tests fail without a CUDA device.

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/rocblas_zlocm.rs"]
mod rocblas;
#[path = "common/rocsolver.rs"]
mod rocsolver;

use rocsolver::*;
use std::ffi::c_void;
use std::ptr::null_mut;

type H = Handle;

unsafe extern "C" {
    fn rocsolver_sgemm_strided_batched(
        h: H,
        op_a: u32,
        op_b: u32,
        m: i32,
        n: i32,
        k: i32,
        alpha: *const f32,
        a: *mut f32,
        inc_a: i32,
        ld_a: i32,
        stride_a: i64,
        b: *mut f32,
        inc_b: i32,
        ld_b: i32,
        stride_b: i64,
        beta: *const f32,
        c: *mut f32,
        inc_c: i32,
        ld_c: i32,
        stride_c: i64,
        batch: i32,
    ) -> u32;
}

#[test]
fn gemm_row_and_batch_strides_use_device_scalars() {
    let (_g, h) = setup!();
    let n = 300;
    let a = Dev::packed(&[1.0, -9.0, 2.0, -9.0, 3.0, -9.0, 4.0, -9.0], 4, 2);
    let right: Vec<f32> = (1..=2 * n).map(|v| v as f32).collect();
    let b = Dev::packed(&right, n, 2);
    let c = Dev::packed(&[1.0, -9.0, 1.0, -9.0].repeat(2 * n), 4 * n, 2);
    let scalars = Dev::packed(&[2.0, 1.0], 2, 1);
    use zlocm_rocblas_sys::rocblas_pointer_mode_::rocblas_pointer_mode_device;
    unsafe {
        assert_eq!(zlocm_rocblas::rocblas_set_pointer_mode(h.cast(), rocblas_pointer_mode_device), 0);
        assert_eq!(
            rocsolver_sgemm_strided_batched(
                h,
                111,
                111,
                2,
                n as i32,
                1,
                scalars.ptr(),
                a.ptr(),
                2,
                4,
                4,
                b.ptr(),
                1,
                1,
                n as i64,
                scalars.ptr().add(1),
                c.ptr(),
                2,
                4,
                (4 * n) as i64,
                2,
            ),
            0,
        );
    }
    for batch in 0..2 {
        let want: Vec<f32> = right[batch * n..][..n]
            .iter()
            .flat_map(|&v| {
                let first = (2 * batch + 1) as f32;
                [2.0 * first * v + 1.0, -9.0, 2.0 * (first + 1.0) * v + 1.0, -9.0]
            })
            .collect();
        assert_eq!(c.get(batch), want);
    }
}

#[test]
fn handles_streams_and_copies_are_zlocm_rocblas() {
    let (_g, h) = setup!();
    let mut s: *mut c_void = std::ptr::dangling_mut::<c_void>();
    assert_eq!(rs!("rocsolver_get_stream", (H, *mut *mut c_void); h, &mut s), 0);
    assert!(s.is_null());
    let x = [1.0f32, 2.0, 3.0];
    let d = Dev::<f32>::zeros(3, 1);
    assert_eq!(
        rs!("rocsolver_set_vector", (i32, i32, *const c_void, i32, *mut c_void, i32); 3, 4, x.as_ptr().cast(), 1, d.ptr().cast(), 1),
        0
    );
    assert_eq!(d.get(0), x.to_vec());
    // an invalid handle is rocBLAS's to report
    let mut s2 = null_mut();
    assert_ne!(rs!("rocsolver_get_stream", (H, *mut *mut c_void); null_mut(), &mut s2), 0);
}

#[test]
fn the_size_query_and_borrowed_workspace_follow_rocblas_protocol() {
    let (_g, h) = setup!();
    let mut rng = Rng(70);
    for n in [8usize, 48] {
        let m0 = M::random::<f64>(n, n, &mut rng);
        let a = dev_mats::<f64>(std::slice::from_ref(&m0), n);
        let ipiv = dev_ints::<i32>(n, 1, 0);
        let info = dev_info::<i32>(1);
        let getrf = || rs!("rocsolver_dgetrf", (H, i32, i32, *mut f64, i32, *mut i32, *mut i32); h, n as i32, n as i32, a.ptr(), n as i32, ipiv.ptr(), info.ptr());
        size_query(h, true);
        let st = getrf();
        let size = size_query(h, false);
        // size_increased with the size learnt, or size_unchanged (no workspace needed)
        assert!((st == 9 && size > 0) || (st == 10 && size == 0), "query status {st}, size {size}");
        same::<f64>(&get_mat::<f64>(&a, 0, n, n, n), &m0, "the query computes nothing");
        assert_eq!(getrf(), 0);
        let mut want = m0.clone();
        let (wp, wi) = getf2(&mut want, true);
        close(&get_mat::<f64>(&a, 0, n, n, n), &want, tol::<f64>(n), "getrf on zlocm's rocBLAS");
        assert_eq!(get_ints(&ipiv, 0, n), wp);
        assert_eq!(get_ints(&info, 0, 1)[0], wi);
    }
}

#[test]
fn drivers_run_on_zlocm_rocblas_handles() {
    let (_g, h) = setup!();
    fn one<T: S>(h: H) {
        // syevd, strided batched and contiguous (torch's call), small (kernels) and large (cuSOLVER)
        for n in [6usize, 40] {
            let batch = 4;
            let mut rng = Rng(71 + n as u64);
            let ms: Vec<M> = (0..batch).map(|_| M::hermitian::<T>(n, &mut rng)).collect();
            let mut data = vec![];
            for m in &ms {
                for j in 0..n {
                    for i in 0..n {
                        data.push(T::from(m[(i, j)]));
                    }
                }
            }
            let a = Dev::packed(&data, n * n, batch);
            let d = Dev::<T::R>::packed(&vec![T::R::default(); n * batch], n, batch);
            let e = Dev::<T::R>::packed(&vec![T::R::default(); n * batch], n, batch);
            let info = dev_info::<i32>(batch);
            let name = format!("rocsolver_{}{}_strided_batched", T::P, if T::COMPLEX { "heevd" } else { "syevd" });
            let st = rs!(name, (H, u32, u32, i32, *mut T, i32, i64, *mut T::R, i64, *mut T::R, i64, *mut i32, i32);
                h, 211, 122, n as i32, a.ptr(), n as i32, (n * n) as i64, d.ptr(), n as i64, e.ptr(), n as i64, info.ptr(), batch as i32);
            assert_eq!(st, 0, "{name}");
            for (b, m0) in ms.iter().enumerate() {
                assert_eq!(get_ints(&info, b, 1)[0], 0);
                let w = get_reals::<T>(&d, b, n);
                close_v(&w, &eigvals(m0), tol::<T>(n) * 4.0, &name);
                eigpairs::<T>(m0, &get_mat::<T>(&a, b, n, n, n), &w, &name);
            }
        }
        // gesvd and a QR least squares solve
        let mut rng = Rng(72);
        let (m, n) = (30usize, 20usize);
        let m0 = M::random::<T>(m, n, &mut rng);
        let a = dev_mats::<T>(std::slice::from_ref(&m0), m);
        let s = Dev::<T::R>::zeros(n, 1);
        let u = Dev::<T>::zeros(m * n, 1);
        let v = Dev::<T>::zeros(n * n, 1);
        let e = Dev::<T::R>::zeros(n, 1);
        let info = dev_info::<i32>(1);
        let st = rs!(format!("rocsolver_{}gesvd", T::P), (H, u32, u32, i32, i32, *mut T, i32, *mut T::R, *mut T, i32, *mut T, i32, *mut T::R, u32, *mut i32);
            h, 192, 192, m as i32, n as i32, a.ptr(), m as i32, s.ptr(), u.ptr(), m as i32, v.ptr(), n as i32, e.ptr(), 201, info.ptr());
        assert_eq!(st, 0);
        assert_eq!(get_ints(&info, 0, 1)[0], 0);
        let sv = get_reals::<T>(&s, 0, n);
        let us = get_mat::<T>(&u, 0, m, n, m).mul(&M::diag(&sv));
        close(&us.mul(&get_mat::<T>(&v, 0, n, n, n)), &m0, tol::<T>(m) * 4.0, "gesvd on zlocm's rocBLAS");
        let a = dev_mats::<T>(std::slice::from_ref(&m0), m);
        let b0 = M::random::<T>(m, 1, &mut rng);
        let b = dev_mats::<T>(std::slice::from_ref(&b0), m);
        let st = rs!(format!("rocsolver_{}gels", T::P), (H, u32, i32, i32, i32, *mut T, i32, *mut T, i32, *mut i32);
            h, 111, m as i32, n as i32, 1, a.ptr(), m as i32, b.ptr(), m as i32, info.ptr());
        assert_eq!(st, 0);
        let want = solve(&m0.h().mul(&m0), &m0.h().mul(&b0));
        close(&get_mat::<T>(&b, 0, n, 1, m), &want, tol::<T>(m) * 20.0, "gels on zlocm's rocBLAS");
    }
    each_type!(one, h);
}
