//! zlocm's rocSPARSE tridiagonal and pentadiagonal solvers against dense solves on the CPU. Each test returns early,
//! passing, when there is no CUDA device or no cuSPARSE.
#![allow(clippy::macro_metavars_in_unsafe)] // `ok!` wraps the call it checks

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/sparse.rs"]
mod sparse;

use sparse::*;
use std::ffi::c_void;
use std::ptr::null_mut;

/// Solves the banded m x m system with diagonals `diags` (offsets -k..=k, diag[o][i] the entry (i, i + o)) by
/// Gaussian elimination with partial pivoting on the dense matrix.
fn banded_solve<T: V>(diags: &[Vec<T>], m: usize, b: &[T]) -> Vec<T> {
    let k = diags.len() / 2;
    let mut a = vec![T::zero(); m * m];
    for (o, dg) in diags.iter().enumerate() {
        for i in 0..m {
            let j = i as i64 + o as i64 - k as i64;
            if (0..m as i64).contains(&j) {
                a[i * m + j as usize] = dg[i];
            }
        }
    }
    let mut x = b.to_vec();
    for c in 0..m {
        let p = (c..m).max_by(|&r, &s| a[r * m + c].abs().total_cmp(&a[s * m + c].abs())).unwrap();
        for j in 0..m {
            a.swap(c * m + j, p * m + j);
        }
        x.swap(c, p);
        for r in c + 1..m {
            let f = a[r * m + c].div(a[c * m + c]);
            for j in c..m {
                a[r * m + j] = a[r * m + j].sub(f.mul(a[c * m + j]));
            }
            x[r] = x[r].sub(f.mul(x[c]));
        }
    }
    for c in (0..m).rev() {
        let mut s = x[c];
        for j in c + 1..m {
            s = s.sub(a[c * m + j].mul(x[j]));
        }
        x[c] = s.div(a[c * m + c]);
    }
    x
}

/// Diagonals of a diagonally dominant band (2k + 1 of them), entries outside the matrix zero as rocSPARSE asks.
fn band<T: V>(r: &mut Rng, m: usize, k: usize) -> Vec<Vec<T>> {
    (0..=2 * k)
        .map(|o| {
            (0..m)
                .map(|i| {
                    let j = i as i64 + o as i64 - k as i64;
                    if !(0..m as i64).contains(&j) {
                        T::zero()
                    } else if o == k {
                        T::new(6.0 + r.next(), 0.0)
                    } else {
                        r.value()
                    }
                })
                .collect()
        })
        .collect()
}

fn free(ps: &[*mut c_void]) {
    for &p in ps {
        get(p as *mut u8, 0);
    }
}

fn gtsv<T: V>() {
    let Some(h) = setup() else { return };
    let mut r = Rng::new(71);
    for (m, n) in [(2, 3), (3, 1), (17, 4), (300, 2)] {
        let ds = band::<T>(&mut r, m, 1);
        let ldb = m + 2;
        let b: Vec<T> = r.values(ldb * n);
        let mut want = b.clone();
        for j in 0..n {
            let x = banded_solve(&ds, m, &b[j * ldb..j * ldb + m]);
            want[j * ldb..j * ldb + m].copy_from_slice(&x);
        }
        for pivot in [true, false] {
            let (dl, d, du, db) = (dev(&ds[0]), dev(&ds[1]), dev(&ds[2]), dev(&b));
            let (mi, ni, l) = (m as i32, n as i32, ldb as i32);
            let mut size = 0usize;
            if pivot {
                ok!(typed!(T, gtsv_buffer_size(h, mi, ni, dl, d, du, db, l, &mut size)));
            } else {
                ok!(typed!(T, gtsv_no_pivot_buffer_size(h, mi, ni, dl, d, du, db, l, &mut size)));
            }
            let buf = dev(&vec![0u8; size]) as *mut c_void;
            if pivot {
                ok!(typed!(T, gtsv(h, mi, ni, dl, d, du, db, l, buf)));
            } else {
                ok!(typed!(T, gtsv_no_pivot(h, mi, ni, dl, d, du, db, l, buf)));
            }
            close(&get(db, ldb * n), &want, &format!("gtsv m {m} n {n} pivot {pivot}"));
            free(&[dl.cast(), d.cast(), du.cast(), buf]);
        }
    }
}

#[test]
fn gtsv_matches_the_cpu() {
    each_type!(gtsv);
}

#[test]
fn gtsv_pivots_where_no_pivot_cannot() {
    // A zero first diagonal entry: only the pivoting solver can.
    let Some(h) = setup() else { return };
    let m = 8;
    let mut r = Rng::new(72);
    let mut ds = band::<f64>(&mut r, m, 1);
    ds[1][0] = 0.0;
    let b: Vec<f64> = r.values(m);
    let want = banded_solve(&ds, m, &b);
    let (dl, d, du, db) = (dev(&ds[0]), dev(&ds[1]), dev(&ds[2]), dev(&b));
    let buf = dev(&[0u8; 256]) as *mut c_void;
    ok!(rocsparse_dgtsv(h, m as i32, 1, dl, d, du, db, m as i32, buf));
    close(&get(db, m), &want, "gtsv with a zero pivot");
    free(&[dl.cast(), d.cast(), du.cast(), buf]);
}

fn strided<T: V>() {
    let Some(h) = setup() else { return };
    let mut r = Rng::new(73);
    for (m, count) in [(2, 5), (40, 7)] {
        let stride = m + 3;
        let systems: Vec<Vec<Vec<T>>> = (0..count).map(|_| band(&mut r, m, 1)).collect();
        let x: Vec<T> = r.values(stride * count);
        let pack = |o: usize| {
            let mut v = vec![T::zero(); stride * count];
            for (k, s) in systems.iter().enumerate() {
                v[k * stride..k * stride + m].copy_from_slice(&s[o]);
            }
            v
        };
        let (dl, d, du, dx) = (dev(&pack(0)), dev(&pack(1)), dev(&pack(2)), dev(&x));
        let mut want = x.clone();
        for (k, s) in systems.iter().enumerate() {
            let y = banded_solve(s, m, &x[k * stride..k * stride + m]);
            want[k * stride..k * stride + m].copy_from_slice(&y);
        }
        let (mi, c, st) = (m as i32, count as i32, stride as i32);
        let mut size = 0usize;
        ok!(typed!(T, gtsv_no_pivot_strided_batch_buffer_size(h, mi, dl, d, du, dx, c, st, &mut size)));
        let buf = dev(&vec![0u8; size]) as *mut c_void;
        ok!(typed!(T, gtsv_no_pivot_strided_batch(h, mi, dl, d, du, dx, c, st, buf)));
        close(&get(dx, stride * count), &want, &format!("gtsv_no_pivot_strided_batch m {m}"));
        free(&[dl.cast(), d.cast(), du.cast(), buf]);
    }
}

#[test]
fn gtsv_no_pivot_strided_batch_matches_the_cpu() {
    each_type!(strided);
}

/// Interleaved systems: element i of system k at i * stride + k.
fn interleave<T: V>(systems: &[Vec<Vec<T>>], o: usize, m: usize, stride: usize) -> Vec<T> {
    let mut v = vec![T::zero(); stride * m];
    for (k, s) in systems.iter().enumerate() {
        for i in 0..m {
            v[i * stride + k] = s[o][i];
        }
    }
    v
}

fn interleaved<T: V>() {
    let Some(h) = setup() else { return };
    let mut r = Rng::new(74);
    for (alg, m, count, stride) in [(0, 2, 4, 4), (1, 30, 6, 6), (2, 30, 5, 9), (3, 64, 33, 40)] {
        let systems: Vec<Vec<Vec<T>>> = (0..count).map(|_| band(&mut r, m, 1)).collect();
        let x: Vec<T> = r.values(stride * m);
        let mut want = x.clone();
        for (k, s) in systems.iter().enumerate() {
            let b: Vec<T> = (0..m).map(|i| x[i * stride + k]).collect();
            for (i, y) in banded_solve(s, m, &b).into_iter().enumerate() {
                want[i * stride + k] = y;
            }
        }
        let (dl, d, du) = (
            dev(&interleave(&systems, 0, m, stride)),
            dev(&interleave(&systems, 1, m, stride)),
            dev(&interleave(&systems, 2, m, stride)),
        );
        let dx = dev(&x);
        let (mi, c, st) = (m as i32, count as i32, stride as i32);
        let mut size = 0usize;
        ok!(typed!(T, gtsv_interleaved_batch_buffer_size(h, alg, mi, dl, d, du, dx, c, st, &mut size)));
        let buf = dev(&vec![0u8; size]) as *mut c_void;
        ok!(typed!(T, gtsv_interleaved_batch(h, alg, mi, dl, d, du, dx, c, st, buf)));
        let mut got = get(dx, stride * m);
        // Columns past the systems are not the solver's.
        for i in 0..m {
            for k in count..stride {
                (got[i * stride + k], want[i * stride + k]) = (T::zero(), T::zero());
            }
        }
        close(&got, &want, &format!("gtsv_interleaved_batch alg {alg} m {m} stride {stride}"));
        free(&[dl.cast(), d.cast(), du.cast(), buf]);
    }
}

#[test]
fn gtsv_interleaved_batch_matches_the_cpu() {
    each_type!(interleaved);
}

fn gpsv<T: V>() {
    let Some(h) = setup() else { return };
    let mut r = Rng::new(75);
    for (m, count, stride) in [(3, 2, 2), (25, 6, 8)] {
        let systems: Vec<Vec<Vec<T>>> = (0..count).map(|_| band(&mut r, m, 2)).collect();
        let x: Vec<T> = r.values(stride * m);
        let mut want = x.clone();
        for (k, s) in systems.iter().enumerate() {
            let b: Vec<T> = (0..m).map(|i| x[i * stride + k]).collect();
            for (i, y) in banded_solve(s, m, &b).into_iter().enumerate() {
                want[i * stride + k] = y;
            }
        }
        let ds: Vec<*mut T> = (0..5).map(|o| dev(&interleave(&systems, o, m, stride))).collect();
        let dx = dev(&x);
        let (mi, c, st) = (m as i32, count as i32, stride as i32);
        let mut size = 0usize;
        ok!(typed!(
            T,
            gpsv_interleaved_batch_buffer_size(h, 0, mi, ds[0], ds[1], ds[2], ds[3], ds[4], dx, c, st, &mut size)
        ));
        let buf = dev(&vec![0u8; size]) as *mut c_void;
        ok!(typed!(T, gpsv_interleaved_batch(h, 0, mi, ds[0], ds[1], ds[2], ds[3], ds[4], dx, c, st, buf)));
        let mut got = get(dx, stride * m);
        for i in 0..m {
            for k in count..stride {
                (got[i * stride + k], want[i * stride + k]) = (T::zero(), T::zero());
            }
        }
        close(&got, &want, &format!("gpsv_interleaved_batch m {m} stride {stride}"));
        for p in ds {
            get(p, 0);
        }
        free(&[buf]);
    }
}

#[test]
fn gpsv_interleaved_batch_matches_the_cpu() {
    each_type!(gpsv);
}

#[test]
fn argument_checks() {
    let Some(h) = setup() else { return };
    let p = 0x1000 as *mut f64;
    let mut size = 0usize;
    let s = unsafe { rocsparse_dgtsv_buffer_size(h, 1, 1, p, p, p, p, 1, &mut size) };
    assert_eq!(s, rocsparse_status_invalid_size, "m = 1");
    let s = unsafe { rocsparse_dgtsv_buffer_size(h, 4, 1, p, p, p, p, 3, &mut size) };
    assert_eq!(s, rocsparse_status_invalid_size, "ldb < m");
    let s = unsafe { rocsparse_dgtsv_no_pivot_buffer_size(h, 4, 1, p, p, p, p, 4, null_mut()) };
    assert_eq!(s, rocsparse_status_invalid_pointer);
    let s = unsafe { rocsparse_dgtsv(h, 4, 1, p, p, p, p, 4, null_mut()) };
    assert_eq!(s, rocsparse_status_invalid_pointer);
    ok!(rocsparse_dgtsv(h, 4, 0, p, p, p, p, 4, null_mut()));
    let s = unsafe { rocsparse_dgtsv_no_pivot_strided_batch_buffer_size(h, 4, p, p, p, p, 2, 3, &mut size) };
    assert_eq!(s, rocsparse_status_invalid_size, "stride < m");
    let s = unsafe { rocsparse_dgtsv_interleaved_batch_buffer_size(h, 0, 4, p, p, p, p, 3, 2, &mut size) };
    assert_eq!(s, rocsparse_status_invalid_size, "stride < count");
    let s = unsafe { rocsparse_dgtsv_interleaved_batch_buffer_size(h, 7, 4, p, p, p, p, 3, 3, &mut size) };
    assert_eq!(s, rocsparse_status_invalid_value);
    let s = unsafe { rocsparse_dgpsv_interleaved_batch_buffer_size(h, 0, 2, p, p, p, p, p, p, 3, 3, &mut size) };
    assert_eq!(s, rocsparse_status_invalid_size, "m < 3");
    let s =
        unsafe { rocsparse_dgpsv_interleaved_batch_buffer_size(null_mut(), 0, 4, p, p, p, p, p, p, 3, 3, &mut size) };
    assert_eq!(s, rocsparse_status_invalid_handle);
}
