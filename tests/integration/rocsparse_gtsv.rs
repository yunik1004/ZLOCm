//! zlocm's rocSPARSE tridiagonal and pentadiagonal solvers: bit for bit rocSPARSE's arithmetic (CPU emulations in
//! common/prec.rs) and close to Thomas or dense solves on the CPU.
#![allow(clippy::macro_metavars_in_unsafe)] // `ok!` wraps the call it checks

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/prec.rs"]
mod prec;
#[path = "common/sparse.rs"]
mod sparse;

use prec::{gpsv_interleaved_rocsparse, gtsv_interleaved_rocsparse, same};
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

/// Solves the tridiagonal system (diagonals `ds`) by the Thomas algorithm, for the diagonally dominant ones.
fn thomas<T: V>(ds: &[Vec<T>], m: usize, b: &[T]) -> Vec<T> {
    let (mut c, mut x) = (vec![T::zero(); m], b[..m].to_vec());
    c[0] = ds[2][0].div(ds[1][0]);
    x[0] = x[0].div(ds[1][0]);
    for i in 1..m {
        let k = ds[1][i].sub(c[i - 1].mul(ds[0][i]));
        c[i] = ds[2][i].div(k);
        x[i] = x[i].sub(x[i - 1].mul(ds[0][i])).div(k);
    }
    for i in (0..m - 1).rev() {
        x[i] = x[i].sub(c[i].mul(x[i + 1]));
    }
    x
}

/// A tridiagonal system's diagonals: diagonally dominant, or (`weak`) with small diagonal entries, so that gtsv
/// pivots in 2 x 2 blocks.
fn tri<T: V>(r: &mut Rng, m: usize, weak: bool) -> Vec<Vec<T>> {
    let mut ds = band::<T>(r, m, 1);
    if weak {
        ds[1] = ds[1].iter().map(|v| v.mul(T::new(0.02, 0.0))).collect();
    }
    ds
}

/// The reference solution of system `ds` and right-hand side `b`: Thomas for dominant systems, dense with pivots
/// for small weak ones; None for large weak ones.
fn reference<T: V>(ds: &[Vec<T>], m: usize, b: &[T], weak: bool) -> Option<Vec<T>> {
    match weak {
        false => Some(thomas(ds, m, b)),
        true if m <= 300 => Some(banded_solve(ds, m, b)),
        true => None,
    }
}

/// gtsv (`pivot`) or gtsv_no_pivot of `n` right-hand sides of m rows: bit for bit rocSPARSE's arithmetic in the
/// columns `check` lists (all when empty; each column's arithmetic is its own), close to the solution, its buffer
/// the size rocSPARSE's.
fn gtsv_case<T: V>(h: rocsparse_handle, r: &mut Rng, pivot: bool, m: usize, n: usize, weak: bool, check: &[usize]) {
    let ds = tri::<T>(r, m, weak);
    let ldb = m + 2;
    let b: Vec<T> = r.values(ldb * n);
    let what = format!("gtsv m {m} n {n} pivot {pivot} weak {weak}");
    let (dl, d, du, db) = (dev(&ds[0]), dev(&ds[1]), dev(&ds[2]), dev(&b));
    let (mi, ni, l) = (m as i32, n as i32, ldb as i32);
    let mut size = usize::MAX;
    let sz = size_of::<T>();
    if pivot {
        ok!(typed!(T, gtsv_buffer_size(h, mi, ni, dl, d, du, db, l, &mut size)));
        assert_eq!(size, prec::gtsv_buffer_bytes(m, n, sz), "{what}: buffer size");
    } else {
        ok!(typed!(T, gtsv_no_pivot_buffer_size(h, mi, ni, dl, d, du, db, l, &mut size)));
        assert_eq!(size, prec::np_buffer_bytes(m, n, sz, false), "{what}: buffer size");
    }
    let buf = if size > 0 { dev(&vec![0u8; size]) as *mut c_void } else { null_mut() };
    if pivot {
        ok!(typed!(T, gtsv(h, mi, ni, dl, d, du, db, l, buf)));
    } else {
        ok!(typed!(T, gtsv_no_pivot(h, mi, ni, dl, d, du, db, l, buf)));
    }
    let got = get(db, ldb * n);
    let all: Vec<usize> = (0..n).collect();
    for &j in if check.is_empty() { &all } else { check } {
        let (col, (dl, d, du)) = (&b[j * ldb..(j + 1) * ldb], (&ds[0], &ds[1], &ds[2]));
        let amd = match (pivot, T::C) {
            (true, 's' | 'c') => prec::gtsv_rocsparse::<f32, T>(m, 1, dl, d, du, col, ldb),
            (true, _) => prec::gtsv_rocsparse::<f64, T>(m, 1, dl, d, du, col, ldb),
            (false, 's' | 'c') => prec::gtsv_no_pivot_rocsparse::<f32, T>(m, 1, dl, d, du, col, ldb),
            (false, _) => prec::gtsv_no_pivot_rocsparse::<f64, T>(m, 1, dl, d, du, col, ldb),
        };
        same(&got[j * ldb..(j + 1) * ldb], &amd, &format!("{what} column {j}"));
    }
    // The reference for a few columns (the first and the last).
    for j in [0, n - 1] {
        if let Some(x) = reference(&ds, m, &b[j * ldb..j * ldb + m], weak) {
            close(&got[j * ldb..j * ldb + m], &x, &format!("{what} column {j}"));
        }
        assert_eq!(&got[j * ldb + m..(j + 1) * ldb], &b[j * ldb + m..(j + 1) * ldb], "{what}: rows past m");
    }
    free(&[dl.cast(), d.cast(), du.cast(), buf]);
}

fn gtsv<T: V>() {
    let Some(h) = setup() else { return };
    let mut r = Rng::new(71);
    // Blocks of 2 rows on 1, 2 (m 1000), 3 -> 4 (m 1100) and 512 spike blocks, of 4 rows past 262144 rows;
    // right-hand sides by 8, 4, 2 and 1 columns.
    let cases = [(2, 3), (3, 1), (17, 4), (300, 2), (511, 6), (1000, 8), (1100, 5), (262_144, 1), (262_145, 2)];
    for (i, (m, n)) in cases.into_iter().enumerate() {
        gtsv_case::<T>(h, &mut r, true, m, n, false, &[]);
        if m <= 1100 || i == cases.len() - 1 {
            gtsv_case::<T>(h, &mut r, true, m, n, true, &[]);
        }
    }
}

#[test]
fn gtsv_matches_rocsparse() {
    each_type!(gtsv);
}

fn gtsv_no_pivot<T: V>() {
    let Some(h) = setup() else { return };
    let mut r = Rng::new(76);
    // Shared memory (pcr up to 64 rows, crpcr for 128, 256 and 512, pcr in a power-of-2 block otherwise), staged
    // (cr or pcr on 512-row subsystems), then Thomas on the subsystems past 65536 rows.
    let small = [2, 3, 4, 5, 7, 8, 9, 16, 31, 32, 64, 65, 100, 128, 200, 256, 300, 511, 512];
    let staged = [513, 1000, 1024, 2048, 3000, 65_535, 65_536, 65_537, 131_072];
    for (k, m) in small.into_iter().chain(staged).enumerate() {
        gtsv_case::<T>(h, &mut r, false, m, 1 + k % 3, false, &[]);
    }
}

#[test]
fn gtsv_no_pivot_matches_rocsparse() {
    each_type!(gtsv_no_pivot);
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
    let mut size = 0usize;
    ok!(rocsparse_dgtsv_buffer_size(h, m as i32, 1, dl, d, du, db, m as i32, &mut size));
    let buf = dev(&vec![0u8; size]) as *mut c_void;
    ok!(rocsparse_dgtsv(h, m as i32, 1, dl, d, du, db, m as i32, buf));
    close(&get(db, m), &want, "gtsv with a zero pivot");
    free(&[dl.cast(), d.cast(), du.cast(), buf]);
}

/// A strided batch of `count` systems of m rows, `stride` apart: bit for bit rocSPARSE's arithmetic for the
/// systems `check` lists (all when empty), close to the solution, its buffer the size rocSPARSE's.
fn strided_case<T: V>(h: rocsparse_handle, r: &mut Rng, m: usize, count: usize, stride: usize, check: &[usize]) {
    let systems: Vec<Vec<Vec<T>>> = (0..count).map(|_| tri(r, m, false)).collect();
    let pack = |o: usize| {
        let mut v = vec![T::zero(); stride * count];
        for k in 0..count {
            v[k * stride..k * stride + m].copy_from_slice(&systems[k][o]);
        }
        v
    };
    let x: Vec<T> = r.values(stride * count);
    let (pl, pd, pu) = (pack(0), pack(1), pack(2));
    let (dl, d, du, dx) = (dev(&pl), dev(&pd), dev(&pu), dev(&x));
    let (mi, c, st) = (m as i32, count as i32, stride as i32);
    let what = format!("gtsv_no_pivot_strided_batch m {m} count {count} stride {stride}");
    let mut size = usize::MAX;
    ok!(typed!(T, gtsv_no_pivot_strided_batch_buffer_size(h, mi, dl, d, du, dx, c, st, &mut size)));
    assert_eq!(size, prec::np_buffer_bytes(m, count, size_of::<T>(), true), "{what}: buffer size");
    let buf = if size > 0 { dev(&vec![0u8; size]) as *mut c_void } else { null_mut() };
    ok!(typed!(T, gtsv_no_pivot_strided_batch(h, mi, dl, d, du, dx, c, st, buf)));
    let got = get(dx, stride * count);
    let all: Vec<usize> = (0..count).collect();
    for &k in if check.is_empty() { &all } else { check } {
        let at = k * stride;
        let one = |v: &[T]| v[at..at + stride].to_vec();
        let amd = match T::C {
            's' | 'c' => {
                prec::gtsv_strided_rocsparse::<f32, T>(m, 1, stride, &one(&pl), &one(&pd), &one(&pu), &one(&x))
            }
            _ => prec::gtsv_strided_rocsparse::<f64, T>(m, 1, stride, &one(&pl), &one(&pd), &one(&pu), &one(&x)),
        };
        let what = format!("{what} system {k}");
        same(&got[at..at + stride], &amd, &what);
        close(&got[at..at + m], &thomas(&systems[k], m, &x[at..]), &what);
    }
    free(&[dl.cast(), d.cast(), du.cast(), buf]);
}

fn strided<T: V>() {
    let Some(h) = setup() else { return };
    let mut r = Rng::new(73);
    for (k, m) in [2, 3, 5, 8, 64, 100, 128, 256, 300, 512, 513, 1024, 3000, 4096].into_iter().enumerate() {
        strided_case::<T>(h, &mut r, m, 1 + k % 4, m + k % 3, &[]);
    }
}

#[test]
fn gtsv_no_pivot_strided_batch_matches_rocsparse() {
    each_type!(strided);
}

#[test]
fn grids_past_65535_rows_of_blocks() {
    // rocSPARSE's grids of n (or count) rows of blocks; CUDA's run in parts of 65535.
    let Some(h) = setup() else { return };
    let mut r = Rng::new(77);
    gtsv_case::<f64>(h, &mut r, true, 5, 65_545, false, &[0, 65_534, 65_535, 65_544]);
    gtsv_case::<f32>(h, &mut r, false, 600, 65_537, false, &[0, 65_535, 65_536]);
    strided_case::<f32>(h, &mut r, 520, 65_540, 520, &[0, 65_534, 65_535, 65_539]);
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
    let cases =
        [(0, 2, 4, 4), (1, 2, 3, 5), (2, 2, 3, 3), (1, 30, 6, 6), (2, 30, 5, 9), (3, 64, 33, 40), (0, 17, 130, 131)];
    for (alg, m, count, stride) in cases {
        let mut systems: Vec<Vec<Vec<T>>> = (0..count).map(|_| band(&mut r, m, 1)).collect();
        // Small diagonals in every other system, for LU's row swaps.
        for s in systems.iter_mut().skip(1).step_by(2) {
            s[1] = s[1].iter().map(|v| v.mul(T::new(0.05, 0.0))).collect();
        }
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
        let amd = {
            let o = |k| interleave(&systems, k, m, stride);
            match T::C {
                's' | 'c' => gtsv_interleaved_rocsparse::<f32, T>(alg, m, count, stride, &o(0), &o(1), &o(2), &x),
                _ => gtsv_interleaved_rocsparse::<f64, T>(alg, m, count, stride, &o(0), &o(1), &o(2), &x),
            }
        };
        let (mi, c, st) = (m as i32, count as i32, stride as i32);
        let mut size = 0usize;
        ok!(typed!(T, gtsv_interleaved_batch_buffer_size(h, alg, mi, dl, d, du, dx, c, st, &mut size)));
        let buf = dev(&vec![0u8; size]) as *mut c_void;
        ok!(typed!(T, gtsv_interleaved_batch(h, alg, mi, dl, d, du, dx, c, st, buf)));
        let mut got = get(dx, stride * m);
        let what = format!("gtsv_interleaved_batch alg {alg} m {m} stride {stride}");
        same(&got, &amd, &what);
        // Columns past the systems are not the solver's.
        for i in 0..m {
            for k in count..stride {
                (got[i * stride + k], want[i * stride + k]) = (T::zero(), T::zero());
            }
        }
        close(&got, &want, &what);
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
    for (m, count, stride) in [(3, 2, 2), (4, 3, 3), (5, 2, 4), (25, 6, 8), (40, 140, 141)] {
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
        let amd = {
            let o: Vec<Vec<T>> = (0..5).map(|k| interleave(&systems, k, m, stride)).collect();
            let a = [&o[0][..], &o[1], &o[2], &o[3], &o[4]];
            match T::C {
                's' | 'c' => gpsv_interleaved_rocsparse::<f32, T>(m, count, stride, a, &x),
                _ => gpsv_interleaved_rocsparse::<f64, T>(m, count, stride, a, &x),
            }
        };
        let (mi, c, st) = (m as i32, count as i32, stride as i32);
        let mut size = 0usize;
        ok!(typed!(
            T,
            gpsv_interleaved_batch_buffer_size(h, 0, mi, ds[0], ds[1], ds[2], ds[3], ds[4], dx, c, st, &mut size)
        ));
        let buf = dev(&vec![0u8; size]) as *mut c_void;
        ok!(typed!(T, gpsv_interleaved_batch(h, 0, mi, ds[0], ds[1], ds[2], ds[3], ds[4], dx, c, st, buf)));
        let mut got = get(dx, stride * m);
        let what = format!("gpsv_interleaved_batch m {m} stride {stride}");
        same(&got, &amd, &what);
        for i in 0..m {
            for k in count..stride {
                (got[i * stride + k], want[i * stride + k]) = (T::zero(), T::zero());
            }
        }
        close(&got, &want, &what);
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
