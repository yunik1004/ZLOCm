//! zlocm's rocSPARSE pruning (CSR and dense to CSR, by threshold and by percentage) against the CPU. Each test
//! returns early, passing, when there is no CUDA device or no cuSPARSE.
#![allow(clippy::macro_metavars_in_unsafe)] // ok! wraps the call it checks

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/sparse.rs"]
mod sparse;

use sparse::*;
use std::ptr::{null, null_mut};

/// `typed!` for the functions that exist for `s` and `d` only; `$v`, when given, is a `T` passed by value.
macro_rules! sd {
    ($T:ty, $base:ident($($a:expr),* $(,)?)) => {
        paste::paste! {
            unsafe {
                match <$T as V>::C {
                    's' => [<rocsparse_s $base>]($($a as _),*),
                    _ => [<rocsparse_d $base>]($($a as _),*),
                }
            }
        }
    };
    ($T:ty, $v:ident, $base:ident($($a:expr),* $(,)?)) => {
        paste::paste! {
            unsafe {
                match <$T as V>::C {
                    's' => {
                        let $v: f32 = std::mem::transmute_copy(&$v);
                        [<rocsparse_s $base>]($($a as _),*)
                    }
                    _ => {
                        let $v: f64 = std::mem::transmute_copy(&$v);
                        [<rocsparse_d $base>]($($a as _),*)
                    }
                }
            }
        }
    };
}

/// The CSR matrix (0-based rows, `base` added after) of the entries of the row-major `m`×`n` `a` above `t`.
fn kept<T: V>(m: usize, n: usize, a: &[T], t: f64, base: i32) -> (Vec<i32>, Vec<i32>, Vec<T>) {
    let (mut ptr, mut ind, mut val) = (vec![base], vec![], vec![]);
    for i in 0..m {
        for j in 0..n {
            let v = a[i * n + j];
            if v.abs() > t {
                ind.push(j as i32 + base);
                val.push(v);
            }
        }
        ptr.push(ind.len() as i32 + base);
    }
    (ptr, ind, val)
}

/// rocSPARSE's percentage threshold: the magnitude at rank `ceil(len * pct / 100) - 1`, computed in `T`.
fn percentile<T: V>(vals: &[T], pct: f64) -> f64 {
    let len = vals.len() as i64;
    let rank = if T::C == 's' {
        (len as f32 * (pct as f32 / 100.0)).ceil() as i64
    } else {
        (len as f64 * (pct / 100.0)).ceil() as i64
    };
    let mut mags: Vec<f64> = vals.iter().map(|v| v.abs()).collect();
    mags.sort_by(f64::total_cmp);
    mags[(rank - 1).clamp(0, len - 1) as usize]
}

fn pointer_mode(h: rocsparse_handle, device: bool) {
    ok!(rocsparse_set_pointer_mode(h, device as u32));
}

/// Runs the nnz step, then the compute step, of a pruning to CSR with C's base `base_c`; returns C. `nnz` and
/// `compute` get C's device row offsets (and the entry count pointer, by pointer mode), then its arrays.
fn prune_with<T: V>(
    h: rocsparse_handle,
    m: usize,
    device: bool,
    nnz: impl FnOnce(*mut i32, *mut i32) -> rocsparse_status,
    compute: impl FnOnce(*mut T, *mut i32, *mut i32) -> rocsparse_status,
) -> (Vec<i32>, Vec<i32>, Vec<T>) {
    pointer_mode(h, device);
    let cp = dev(&vec![0i32; m + 1]);
    let dn = dev(&[0i32]);
    let mut host_nnz = -1i32;
    let nnz_ptr = if device { dn } else { &mut host_nnz as *mut i32 };
    assert_eq!(nnz(cp, nnz_ptr), rocsparse_status_::rocsparse_status_success, "nnz step");
    let total = if device { get(dn, 1)[0] } else { host_nnz } as usize;
    // At least one element: the test helpers cannot upload an empty array.
    let (cv, ci) = (dev(&vec![T::zero(); total.max(1)]), dev(&vec![0i32; total.max(1)]));
    assert_eq!(compute(cv, cp, ci), rocsparse_status_::rocsparse_status_success, "compute step");
    pointer_mode(h, false);
    let ptr = get(cp, m + 1);
    assert_eq!((ptr[m] - ptr[0]) as usize, total, "nnz_total");
    (ptr, get(ci, total), get(cv, total))
}

fn csr2csr<T: V>() {
    let Some(h) = setup() else { return };
    let a = Csr::<T>::random(41, 33, 0.3, false, 11);
    let dense = a.dense();
    for (base_a, base_c, device) in [(0, 1, false), (1, 0, true), (1, 1, false)] {
        let (da, dc) = (descr(base_a as u32), descr(base_c as u32));
        let (p, i) = a.based(base_a);
        let (av, ap, ai) = (dev(&a.val), dev(&p), dev(&i));
        let (m, n, nnz_a) = (a.m as i32, a.n as i32, a.nnz() as i32);

        // By threshold, given on the host or the device.
        let t = T::new(0.4, 0.0);
        let dt = dev(&[t]);
        let tp: *const T = if device { dt } else { &t };
        let mut size = 0usize;
        ok!(sd!(
            T,
            prune_csr2csr_buffer_size(
                h,
                m,
                n,
                nnz_a,
                da,
                av,
                ap,
                ai,
                tp,
                dc,
                null::<T>(),
                ap,
                null::<i32>(),
                &mut size
            )
        ));
        let buf = dev(&vec![0u8; size.max(1)]);
        let got = prune_with::<T>(
            h,
            a.m,
            device,
            |cp, nz| sd!(T, prune_csr2csr_nnz(h, m, n, nnz_a, da, av, ap, ai, tp, dc, cp, nz, buf)),
            |cv, cp, ci| sd!(T, prune_csr2csr(h, m, n, nnz_a, da, av, ap, ai, tp, dc, cv, cp, ci, buf)),
        );
        assert_eq!(got, kept(a.m, a.n, &dense, t.re(), base_c), "prune_csr2csr");

        // By percentage.
        for pct in [0.0, 37.5, 100.0] {
            let pt = T::new(pct, 0.0);
            let mut info = null_mut();
            ok!(rocsparse_create_mat_info(&mut info));
            ok!(sd!(
                T,
                pt,
                prune_csr2csr_by_percentage_buffer_size(
                    h,
                    m,
                    n,
                    nnz_a,
                    da,
                    av,
                    ap,
                    ai,
                    pt,
                    dc,
                    null::<T>(),
                    ap,
                    null::<i32>(),
                    info,
                    &mut size
                )
            ));
            let buf = dev(&vec![0u8; size]);
            let got = prune_with::<T>(
                h,
                a.m,
                device,
                |cp, nz| {
                    sd!(
                        T,
                        pt,
                        prune_csr2csr_nnz_by_percentage(h, m, n, nnz_a, da, av, ap, ai, pt, dc, cp, nz, info, buf)
                    )
                },
                |cv, cp, ci| {
                    sd!(
                        T,
                        pt,
                        prune_csr2csr_by_percentage(h, m, n, nnz_a, da, av, ap, ai, pt, dc, cv, cp, ci, info, buf)
                    )
                },
            );
            let t = percentile(&a.val, pct);
            assert_eq!(got, kept(a.m, a.n, &dense, t, base_c), "prune_csr2csr_by_percentage {pct}");
            ok!(rocsparse_destroy_mat_info(info));
            get(buf, 0);
        }
        for q in [av as *mut u8, ap.cast(), ai.cast(), dt.cast(), buf.cast()] {
            get(q, 0);
        }
    }

    // Quick return: no entries in A leaves C empty in C's base.
    let (da, dc) = (descr(0), descr(1));
    let cp = dev(&[7i32; 4]);
    let mut nz = -1;
    let t = T::new(0.1, 0.0);
    let ap = dev(&[0i32; 4]);
    ok!(sd!(
        T,
        prune_csr2csr_nnz(
            h,
            3,
            3,
            0,
            da,
            null::<T>(),
            ap,
            null::<i32>(),
            &t as *const T,
            dc,
            cp,
            &mut nz,
            null_mut::<u8>()
        )
    ));
    assert_eq!((get(cp, 4), nz), (vec![1; 4], 0));
    // Argument errors.
    let pt = T::new(101.0, 0.0);
    let mut info = null_mut();
    ok!(rocsparse_create_mat_info(&mut info));
    let mut size = 0usize;
    let s = sd!(
        T,
        pt,
        prune_csr2csr_by_percentage_buffer_size(
            h,
            3,
            3,
            0,
            da,
            null::<T>(),
            ap,
            null::<i32>(),
            pt,
            dc,
            null::<T>(),
            ap,
            null::<i32>(),
            info,
            &mut size
        )
    );
    assert_eq!(s, rocsparse_status_invalid_value, "percentage 101");
    let s = sd!(
        T,
        prune_csr2csr_nnz(
            h,
            3,
            3,
            1,
            da,
            null::<T>(),
            ap,
            null::<i32>(),
            &t as *const T,
            dc,
            ap,
            &mut nz,
            null_mut::<u8>()
        )
    );
    assert_eq!(s, rocsparse_status_invalid_pointer, "null values");
    ok!(rocsparse_set_mat_storage_mode(dc, rocsparse_storage_mode_::rocsparse_storage_mode_unsorted));
    let s = sd!(
        T,
        prune_csr2csr_buffer_size(
            h,
            3,
            3,
            0,
            da,
            null::<T>(),
            ap,
            null::<i32>(),
            &t as *const T,
            dc,
            null::<T>(),
            ap,
            null::<i32>(),
            &mut size
        )
    );
    assert_eq!(s, rocsparse_status_requires_sorted_storage);
    ok!(rocsparse_destroy_mat_info(info));
    get(ap, 0);
}

#[test]
fn prune_csr2csr_matches_the_cpu() {
    csr2csr::<f32>();
    csr2csr::<f64>();
}

fn dense2csr<T: V>() {
    let Some(h) = setup() else { return };
    let (m, n, lda) = (29usize, 23usize, 31usize);
    let mut r = Rng::new(17);
    // Column-major with lda > m; the rows past m are garbage the functions must not look at.
    let colmajor: Vec<T> = r.values(lda * n);
    let rowmajor: Vec<T> = (0..m * n).map(|k| colmajor[(k % n) * lda + k / n]).collect();
    let used: Vec<T> = (0..n).flat_map(|j| colmajor[j * lda..j * lda + m].to_vec()).collect();
    let da = dev(&colmajor);
    let (mi, ni, ldai) = (m as i32, n as i32, lda as i32);
    for (base, device) in [(0, true), (1, false)] {
        let d = descr(base as u32);
        let t = T::new(0.6, 0.0);
        let dt = dev(&[t]);
        let tp: *const T = if device { dt } else { &t };
        let mut size = 0usize;
        ok!(sd!(T, prune_dense2csr_buffer_size(h, mi, ni, da, ldai, tp, d, null::<T>(), dt, null::<i32>(), &mut size)));
        let buf = dev(&vec![0u8; size.max(1)]);
        let got = prune_with::<T>(
            h,
            m,
            device,
            |cp, nz| sd!(T, prune_dense2csr_nnz(h, mi, ni, da, ldai, tp, d, cp, nz, buf)),
            |cv, cp, ci| sd!(T, prune_dense2csr(h, mi, ni, da, ldai, tp, d, cv, cp, ci, buf)),
        );
        assert_eq!(got, kept(m, n, &rowmajor, t.re(), base), "prune_dense2csr");
        for pct in [12.5, 50.0, 99.0] {
            let pt = T::new(pct, 0.0);
            let mut info = null_mut();
            ok!(rocsparse_create_mat_info(&mut info));
            ok!(sd!(
                T,
                pt,
                prune_dense2csr_by_percentage_buffer_size(
                    h,
                    mi,
                    ni,
                    da,
                    ldai,
                    pt,
                    d,
                    null::<T>(),
                    dt,
                    null::<i32>(),
                    info,
                    &mut size
                )
            ));
            let buf = dev(&vec![0u8; size]);
            let got = prune_with::<T>(
                h,
                m,
                device,
                |cp, nz| sd!(T, pt, prune_dense2csr_nnz_by_percentage(h, mi, ni, da, ldai, pt, d, cp, nz, info, buf)),
                |cv, cp, ci| {
                    sd!(T, pt, prune_dense2csr_by_percentage(h, mi, ni, da, ldai, pt, d, cv, cp, ci, info, buf))
                },
            );
            let t = percentile(&used, pct);
            assert_eq!(got, kept(m, n, &rowmajor, t, base), "prune_dense2csr_by_percentage {pct}");
            ok!(rocsparse_destroy_mat_info(info));
            get(buf, 0);
        }
        get(dt, 0);
        get(buf, 0);
    }
    // Quick return and argument errors.
    let d = descr(1);
    let cp = dev(&[5i32; 3]);
    let mut nz = -1;
    let t = T::new(0.5, 0.0);
    ok!(sd!(T, prune_dense2csr_nnz(h, 2, 0, null::<T>(), 2, &t as *const T, d, cp, &mut nz, null_mut::<u8>())));
    assert_eq!((get(cp, 3), nz), (vec![1; 3], 0));
    let mut size = 0usize;
    let s = sd!(
        T,
        prune_dense2csr_buffer_size(h, 4, 2, da, 3, &t as *const T, d, null::<T>(), da, null::<i32>(), &mut size)
    );
    assert_eq!(s, rocsparse_status_invalid_size, "lda < m");
    let s =
        sd!(T, prune_dense2csr_buffer_size(h, 2, 2, da, 3, null::<T>(), d, null::<T>(), da, null::<i32>(), &mut size));
    assert_eq!(s, rocsparse_status_invalid_pointer, "a null threshold");
    let pt = T::new(-1.0, 0.0);
    let mut info = null_mut();
    ok!(rocsparse_create_mat_info(&mut info));
    let s = sd!(
        T,
        pt,
        prune_dense2csr_by_percentage_buffer_size(
            h,
            2,
            2,
            da,
            3,
            pt,
            d,
            null::<T>(),
            da,
            null::<i32>(),
            info,
            &mut size
        )
    );
    assert_eq!(s, rocsparse_status_invalid_value, "a negative percentage");
    let pt = T::new(10.0, 0.0);
    let s = sd!(
        T,
        pt,
        prune_dense2csr_by_percentage_buffer_size(
            h,
            2,
            2,
            da,
            3,
            pt,
            d,
            null::<T>(),
            da,
            null::<i32>(),
            null_mut::<u8>(),
            &mut size
        )
    );
    assert_eq!(s, rocsparse_status_invalid_pointer, "a null info");
    ok!(rocsparse_destroy_mat_info(info));
    get(da, 0);
}

#[test]
fn prune_dense2csr_matches_the_cpu() {
    dense2csr::<f32>();
    dense2csr::<f64>();
}
