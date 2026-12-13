//! zlocm's rocSPARSE compression, coloring, matrix checks and BSR padding against the CPU. Each test fails when there is no CUDA device or no cuSPARSE.
#![allow(clippy::macro_metavars_in_unsafe)] // ok! wraps the call it checks

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/sparse.rs"]
mod sparse;

use sparse::*;
use std::ptr::{null, null_mut};

/// `typed!` for functions taking the value `$v` of type `T` by value: `$v` is rebound to each arm's own type.
macro_rules! typedv {
    ($T:ty, $v:ident, $base:ident($($a:expr),* $(,)?)) => {
        paste::paste! {
            unsafe {
                match <$T as V>::C {
                    's' => {
                        let $v: f32 = std::mem::transmute_copy(&$v);
                        [<rocsparse_s $base>]($($a as _),*)
                    }
                    'd' => {
                        let $v: f64 = std::mem::transmute_copy(&$v);
                        [<rocsparse_d $base>]($($a as _),*)
                    }
                    'c' => {
                        let $v: rocsparse_float_complex = std::mem::transmute_copy(&$v);
                        [<rocsparse_c $base>]($($a as _),*)
                    }
                    _ => {
                        let $v: rocsparse_double_complex = std::mem::transmute_copy(&$v);
                        [<rocsparse_z $base>]($($a as _),*)
                    }
                }
            }
        }
    };
}

fn pointer_mode(h: rocsparse_handle, device: bool) {
    ok!(rocsparse_set_pointer_mode(h, device as u32));
}

fn sorted(d: rocsparse_mat_descr, yes: bool) {
    ok!(rocsparse_set_mat_storage_mode(d, (!yes) as u32));
}

/// A matrix whose values are mostly small: some kept and some dropped by the tolerance 0.5.
fn compressible<T: V>(m: usize, n: usize, seed: u64) -> Csr<T> {
    Csr::random(m, n, 0.4, false, seed)
}

fn compress<T: V>() {
    let Some(h) = setup() else { return };
    let a = compressible::<T>(37, 29, 3);
    // The imaginary part of the tolerance is ignored.
    let tol = T::new(0.5, 7.0);
    for base in [0, 1] {
        pointer_mode(h, base == 1);
        let d = descr(base as u32);
        let (p, i) = a.based(base);
        let (dv, dp, di) = (dev(&a.val), dev(&p), dev(&i));
        let per_row = dev(&vec![0i32; a.m]);
        let dn = dev(&[0i32]);
        let mut nnz_c = 0i32;
        let nnz_c_ptr = if base == 1 { dn } else { &mut nnz_c as *mut i32 };
        ok!(typedv!(T, tol, nnz_compress(h, a.m as i32, d, dv, dp, per_row, nnz_c_ptr, tol)));
        if base == 1 {
            nnz_c = get(dn, 1)[0];
        }
        let keep = |k: usize| a.val[k].abs() > 0.5;
        let want_rows: Vec<i32> =
            (0..a.m).map(|r| (a.ptr[r] as usize..a.ptr[r + 1] as usize).filter(|&k| keep(k)).count() as i32).collect();
        let per_row_host = get(per_row, a.m);
        assert_eq!(per_row_host, want_rows, "nnz_per_row");
        assert_eq!(nnz_c, want_rows.iter().sum::<i32>(), "nnz_C");
        let per_row = dev(&per_row_host);

        let n = nnz_c as usize;
        let (cv, cp, ci) = (dev(&vec![T::zero(); n]), dev(&vec![0i32; a.m + 1]), dev(&vec![0i32; n]));
        let nnz_a = a.nnz() as i32;
        ok!(typedv!(
            T,
            tol,
            csr2csr_compress(h, a.m as i32, a.n as i32, d, dv, dp, di, nnz_a, per_row, cv, cp, ci, tol)
        ));
        let (mut wp, mut wi, mut wv) = (vec![base], vec![], vec![]);
        for r in 0..a.m {
            for k in a.ptr[r] as usize..a.ptr[r + 1] as usize {
                if keep(k) {
                    wi.push(a.ind[k] + base);
                    wv.push(a.val[k]);
                }
            }
            wp.push(wi.len() as i32 + base);
        }
        assert_eq!(get(cp, a.m + 1), wp, "row_ptr_C");
        assert_eq!(get(ci, n), wi, "col_ind_C");
        assert_eq!(get(cv, n), wv, "val_C");
        for p in [dv as *mut u8, dp.cast(), di.cast(), per_row.cast()] {
            get(p, 0);
        }
    }
    pointer_mode(h, false);
    let d = descr(0);
    // Quick return: m = 0 sets nnz_C to 0.
    let mut nnz_c = 5i32;
    ok!(typedv!(T, tol, nnz_compress(h, 0, d, null::<T>(), null::<i32>(), null_mut::<i32>(), &mut nnz_c, tol)));
    assert_eq!(nnz_c, 0);
    // A negative tolerance, unsorted storage, a null descriptor.
    let neg = T::new(-1.0, 0.0);
    let dp = dev(&[0i32, 0]);
    let s = typedv!(T, neg, nnz_compress(h, 1, d, null::<T>(), dp, dp, &mut nnz_c, neg));
    assert_eq!(s, rocsparse_status_invalid_value);
    sorted(d, false);
    let s = typedv!(T, tol, nnz_compress(h, 1, d, null::<T>(), dp, dp, &mut nnz_c, tol));
    assert_eq!(s, rocsparse_status_requires_sorted_storage);
    let s = typedv!(T, tol, nnz_compress(h, 1, null_mut::<u8>(), null::<T>(), dp, dp, &mut nnz_c, tol));
    assert_eq!(s, rocsparse_status_invalid_pointer);
    let s =
        typedv!(T, tol, csr2csr_compress(h, -1, 1, descr(0), null::<T>(), dp, dp, 0, dp, null_mut::<T>(), dp, dp, tol));
    assert_eq!(s, rocsparse_status_invalid_size);
    get(dp, 0);
}

#[test]
fn compression_matches_the_cpu() {
    each_type!(compress);
}

/// A symmetric pattern: `a` plus its transpose's entries (values 1).
fn symmetric<T: V>(n: usize, density: f64, seed: u64) -> Csr<T> {
    let a = Csr::<T>::random(n, n, density, true, seed);
    let mut on = vec![false; n * n];
    for r in 0..n {
        for &c in &a.ind[a.ptr[r] as usize..a.ptr[r + 1] as usize] {
            let c = c as usize;
            on[r * n + c] = true;
            on[c * n + r] = true;
        }
    }
    let (mut ptr, mut ind, mut val) = (vec![0], vec![], vec![]);
    for r in 0..n {
        for c in 0..n {
            if on[r * n + c] {
                ind.push(c as i32);
                val.push(T::one());
            }
        }
        ptr.push(ind.len() as i32);
    }
    Csr { m: n, n, ptr, ind, val }
}

/// rocSPARSE's csrcolor on the CPU: Jones-Plassmann-Luby rounds (two colors a round, murmur3 hashes of the rows),
/// until no more than `m - m * fraction` rows are uncolored (computed in `T`'s real type), then the uncolored rows
/// numbered from the color count in row order. Returns the colors and their count.
fn jpl_reference<T: V>(a: &Csr<T>, fraction: f64) -> (Vec<i32>, i32) {
    let hash = |mut h: u32| {
        h ^= h >> 16;
        h = h.wrapping_mul(0x85ebca6b);
        h ^= h >> 13;
        h = h.wrapping_mul(0xc2b2ae35);
        h ^ (h >> 16)
    };
    let m = a.m;
    let max_uncolored = if T::EPS > 1e-6 {
        (m as f32 - m as f32 * fraction as f32) as i32
    } else {
        (m as f64 - m as f64 * fraction) as i32
    };
    let mut colors = vec![-1i32; m];
    let (mut uncolored, mut color) = (m as i32, -2);
    while uncolored > max_uncolored {
        color += 2;
        let before = colors.clone();
        for r in 0..m {
            if before[r] != -1 {
                continue;
            }
            let (mut mx, mut mn, rh) = (true, true, hash(r as u32));
            for &c in &a.ind[a.ptr[r] as usize..a.ptr[r + 1] as usize] {
                let c = c as usize;
                if c == r || before[c] != -1 {
                    continue;
                }
                let ch = hash(c as u32);
                mx &= rh > ch;
                mn &= rh < ch;
            }
            if mx {
                colors[r] = color;
            } else if mn {
                colors[r] = color + 1;
            }
        }
        uncolored = colors.iter().filter(|&&c| c == -1).count() as i32;
    }
    let mut n = colors.iter().copied().max().unwrap_or(-1) + 1;
    for c in colors.iter_mut().filter(|c| **c == -1) {
        *c = n;
        n += 1;
    }
    (colors, n)
}

fn color<T: V>() {
    let Some(h) = setup() else { return };
    let a = symmetric::<T>(300, 0.02, 5);
    for (base, fraction) in [(0, 1.0), (1, 0.6), (0, 0.25)] {
        let d = descr(base as u32);
        let (p, i) = a.based(base);
        let (dv, dp, di) = (dev(&a.val), dev(&p), dev(&i));
        let (dc, dr) = (dev(&vec![0i32; a.m]), dev(&vec![0i32; a.m]));
        let frac = <T as V>::new(fraction, 0.0).re();
        let (f32_, f64_) = (frac as f32, frac);
        let fp: *const u8 = if T::EPS > 1e-6 { (&f32_ as *const f32).cast() } else { (&f64_ as *const f64).cast() };
        let mut ncolors = 0i32;
        let mut info = null_mut();
        ok!(rocsparse_create_mat_info(&mut info));
        ok!(typed!(T, csrcolor(h, a.m as i32, a.nnz() as i32, d, dv, dp, di, fp, &mut ncolors, dc, dr, info)));
        let colors = get(dc, a.m);
        let order = get(dr, a.m);
        assert!(ncolors > 0);
        assert_eq!((colors.clone(), ncolors), jpl_reference(&a, fraction), "rocSPARSE's colors, fraction {fraction}");
        assert!(colors.iter().all(|&c| c >= 0 && c < ncolors), "colors within [0, ncolors)");
        assert_eq!(colors.iter().max().copied(), Some(ncolors - 1), "ncolors is the largest color + 1");
        for r in 0..a.m {
            for &c in &a.ind[a.ptr[r] as usize..a.ptr[r + 1] as usize] {
                let c = c as usize;
                assert!(c == r || colors[r] != colors[c], "rows {r} and {c} are neighbours of color {}", colors[r]);
            }
        }
        let mut want: Vec<i32> = (0..a.m as i32).collect();
        want.sort_by_key(|&r| colors[r as usize]);
        assert_eq!(order, want, "reordering: the rows by color, stably");
        ok!(rocsparse_destroy_mat_info(info));
        for p in [dv as *mut u8, dp.cast(), di.cast()] {
            get(p, 0);
        }
    }
    // Quick return, a null reordering, a non-general matrix.
    let d = descr(0);
    let mut ncolors = -7;
    let fraction = 1.0f64;
    let fp = &fraction as *const f64;
    ok!(typed!(
        T,
        csrcolor(
            h,
            0,
            0,
            d,
            null::<T>(),
            null::<i32>(),
            null::<i32>(),
            fp,
            &mut ncolors,
            null_mut::<i32>(),
            null_mut::<i32>(),
            null_mut::<u8>()
        )
    ));
    assert_eq!(ncolors, -7);
    let a = symmetric::<T>(10, 0.3, 1);
    let (dv, dp, di, dc) = (dev(&a.val), dev(&a.ptr), dev(&a.ind), dev(&vec![0i32; a.m]));
    let mut info = null_mut();
    ok!(rocsparse_create_mat_info(&mut info));
    let (f32_, f64_) = (1.0f32, 1.0f64);
    let fp: *const u8 = if T::EPS > 1e-6 { (&f32_ as *const f32).cast() } else { (&f64_ as *const f64).cast() };
    ok!(typed!(
        T,
        csrcolor(h, a.m as i32, a.nnz() as i32, d, dv, dp, di, fp, &mut ncolors, dc, null_mut::<i32>(), info)
    ));
    assert!(ncolors >= 2);
    ok!(rocsparse_set_mat_type(d, rocsparse_matrix_type_::rocsparse_matrix_type_symmetric));
    let s = typed!(
        T,
        csrcolor(h, a.m as i32, a.nnz() as i32, d, dv, dp, di, fp, &mut ncolors, dc, null_mut::<i32>(), info)
    );
    assert_eq!(s, rocsparse_status_not_implemented);
    let s = typed!(
        T,
        csrcolor(
            h,
            a.m as i32,
            a.nnz() as i32,
            descr(0),
            dv,
            dp,
            di,
            fp,
            &mut ncolors,
            dc,
            null_mut::<i32>(),
            null_mut::<u8>()
        )
    );
    assert_eq!(s, rocsparse_status_invalid_pointer);
    ok!(rocsparse_destroy_mat_info(info));
}

#[test]
fn coloring_is_valid() {
    each_type!(color);
}

const GENERAL: u32 = 0;
const SYMMETRIC: u32 = 1;
const LOWER: u32 = 0;
const UPPER: u32 = 1;
const SORTED: u32 = 0;
const UNSORTED: u32 = 1;

/// The status a check reports, `rocsparse_status` success asserted.
fn status_of(run: impl FnOnce(*mut rocsparse_data_status, *mut u8) -> rocsparse_status, buffer: usize) -> u32 {
    let tmp = dev(&vec![0u8; buffer.max(1)]);
    let mut st = 99u32;
    let s = run(&mut st, tmp);
    assert_eq!(s, rocsparse_status_success);
    get(tmp, 0);
    st
}

/// A CSR or CSC matrix (`csc` for the latter, its arrays those of the transpose) as given, its check's status.
#[allow(clippy::too_many_arguments)]
fn check_compressed<T: V>(
    h: rocsparse_handle,
    csc: bool,
    m: i32,
    ptr: &[i32],
    ind: &[i32],
    val: &[T],
    base: u32,
    mtype: u32,
    uplo: u32,
    storage: u32,
) -> u32 {
    let n = m;
    let nnz = ind.len() as i32;
    let (dp, di, dv) = (dev(ptr), dev(ind), dev(val));
    let mut size = 0usize;
    if csc {
        ok!(typed!(T, check_matrix_csc_buffer_size(h, m, n, nnz, dv, dp, di, base, mtype, uplo, storage, &mut size)));
    } else {
        ok!(typed!(T, check_matrix_csr_buffer_size(h, m, n, nnz, dv, dp, di, base, mtype, uplo, storage, &mut size)));
    }
    let st = status_of(
        |st, tmp| {
            if csc {
                typed!(T, check_matrix_csc(h, m, n, nnz, dv, dp, di, base, mtype, uplo, storage, st, tmp))
            } else {
                typed!(T, check_matrix_csr(h, m, n, nnz, dv, dp, di, base, mtype, uplo, storage, st, tmp))
            }
        },
        size,
    );
    for p in [dp as *mut u8, di.cast(), dv.cast()] {
        get(p, 0);
    }
    st
}

fn check_csr_csc<T: V>() {
    let Some(h) = setup() else { return };
    use rocsparse_data_status_::*;
    // Complex types: the infinity in the imaginary part.
    let inf = if T::COMPLEX { T::new(0.0, f64::INFINITY) } else { T::new(f64::INFINITY, 0.0) };
    let nan = T::new(f64::NAN, 0.0);
    for base in [0u32, 1] {
        for csc in [false, true] {
            let b = base as i32;
            let p = |v: &[i32]| v.iter().map(|x| x + b).collect::<Vec<_>>();
            // The lower triangle of a 3x3 matrix by rows: (0,0) (1,0) (1,1) (2,1) (2,2); by columns it is upper.
            let (ptr, ind) = (p(&[0, 1, 3, 5]), p(&[0, 0, 1, 1, 2]));
            let val: Vec<T> = (1..=5).map(|x| T::new(x as f64, 0.0)).collect();
            let fill = if csc { UPPER } else { LOWER };
            let run = |ptr: &[i32], ind: &[i32], val: &[T], mtype, uplo, storage| {
                check_compressed(h, csc, 3, ptr, ind, val, base, mtype, uplo, storage)
            };
            assert_eq!(run(&ptr, &ind, &val, GENERAL, LOWER, SORTED), rocsparse_data_status_success);
            assert_eq!(run(&ptr, &ind, &val, SYMMETRIC, fill, SORTED), rocsparse_data_status_success);
            assert_eq!(run(&ptr, &ind, &val, SYMMETRIC, UPPER - fill, SORTED), rocsparse_data_status_invalid_fill);
            let mut v = val.clone();
            v[3] = inf;
            assert_eq!(run(&ptr, &ind, &v, GENERAL, LOWER, SORTED), rocsparse_data_status_inf);
            v[3] = nan;
            assert_eq!(run(&ptr, &ind, &v, GENERAL, LOWER, SORTED), rocsparse_data_status_nan);
            assert_eq!(
                run(&p(&[0, 3, 1, 5]), &ind, &val, GENERAL, LOWER, SORTED),
                rocsparse_data_status_invalid_offset_ptr
            );
            assert_eq!(
                run(&ptr, &p(&[0, 0, 1, 1, 3]), &val, GENERAL, LOWER, SORTED),
                rocsparse_data_status_invalid_index
            );
            assert_eq!(
                run(&ptr, &p(&[0, 0, 1, 1, -1]), &val, GENERAL, LOWER, SORTED),
                rocsparse_data_status_invalid_index
            );
            assert_eq!(
                run(&ptr, &p(&[0, 1, 1, 1, 2]), &val, GENERAL, LOWER, SORTED),
                rocsparse_data_status_duplicate_entry
            );
            assert_eq!(
                run(&ptr, &p(&[0, 1, 0, 1, 2]), &val, GENERAL, LOWER, SORTED),
                rocsparse_data_status_invalid_sorting
            );
            assert_eq!(run(&ptr, &p(&[0, 1, 0, 1, 2]), &val, GENERAL, LOWER, UNSORTED), rocsparse_data_status_success);
            // Unsorted rows: a duplicate that is not adjacent is still one.
            let (ptr3, ind3) = (p(&[0, 3]), p(&[0, 2, 0]));
            let s = check_compressed(h, csc, 1, &ptr3, &ind3, &val[..3], base, GENERAL, LOWER, UNSORTED);
            assert_eq!(s, rocsparse_data_status_invalid_index, "1x1: column 2 out of range");
            let s = check_compressed(h, csc, 3, &p(&[0, 3, 3, 3]), &ind3, &val[..3], base, GENERAL, LOWER, UNSORTED);
            assert_eq!(s, rocsparse_data_status_duplicate_entry);
        }
    }
    // Argument errors and quick returns.
    let mut st = 9u32;
    let tmp = dev(&[0u8; 256]);
    let dp = dev(&[0i32, 1]);
    let s = typed!(
        T,
        check_matrix_csr(
            h,
            1,
            1,
            2,
            dev(&[T::one(); 2]),
            dp,
            dev(&[0i32, 0]),
            0u32,
            GENERAL,
            LOWER,
            SORTED,
            &mut st,
            tmp
        )
    );
    assert_eq!(s, rocsparse_status_invalid_value, "nnz does not match the offsets");
    let s = typed!(
        T,
        check_matrix_csr(h, 2, 3, 0, null::<T>(), dp, null::<i32>(), 0u32, SYMMETRIC, LOWER, SORTED, &mut st, tmp)
    );
    assert_eq!(s, rocsparse_status_invalid_size, "a symmetric matrix that is not square");
    let s = typed!(
        T,
        check_matrix_csr(h, 1, 1, 0, null::<T>(), dp, null::<i32>(), 2u32, GENERAL, LOWER, SORTED, &mut st, tmp)
    );
    assert_eq!(s, rocsparse_status_invalid_value, "index base 2");
    let s = typed!(
        T,
        check_matrix_csr(
            h,
            0,
            0,
            1,
            null::<T>(),
            null::<i32>(),
            null::<i32>(),
            0u32,
            GENERAL,
            LOWER,
            SORTED,
            &mut st,
            tmp
        )
    );
    assert_eq!(s, rocsparse_status_invalid_pointer);
    ok!(typed!(
        T,
        check_matrix_csr(
            h,
            0,
            0,
            0,
            null::<T>(),
            null::<i32>(),
            null::<i32>(),
            0u32,
            GENERAL,
            LOWER,
            SORTED,
            &mut st,
            tmp
        )
    ));
    assert_eq!(st, rocsparse_data_status_success);
    st = 9;
    ok!(typed!(
        T,
        check_matrix_csc(
            h,
            4,
            0,
            0,
            null::<T>(),
            null::<i32>(),
            null::<i32>(),
            0u32,
            GENERAL,
            LOWER,
            SORTED,
            &mut st,
            tmp
        )
    ));
    assert_eq!(st, rocsparse_data_status_success);
    let s = typed!(
        T,
        check_matrix_csr(
            h,
            1,
            1,
            0,
            null::<T>(),
            dp,
            null::<i32>(),
            0u32,
            GENERAL,
            LOWER,
            SORTED,
            &mut st,
            null_mut::<u8>()
        )
    );
    assert_eq!(s, rocsparse_status_invalid_pointer, "a null buffer");
    get(tmp, 0);
}

#[test]
fn csr_and_csc_checks_report_each_fault() {
    each_type!(check_csr_csc);
}

fn check_coo_ell<T: V>() {
    let Some(h) = setup() else { return };
    use rocsparse_data_status_::*;
    let (nan, inf) = (T::new(f64::NAN, 0.0), T::new(f64::INFINITY, 0.0));
    for base in [0u32, 1] {
        let b = base as i32;
        let p = |v: &[i32]| v.iter().map(|x| x + b).collect::<Vec<_>>();
        let coo = |rows: &[i32], cols: &[i32], val: &[T], mtype, uplo, storage| {
            let (dr, dc, dv) = (dev(&p(rows)), dev(&p(cols)), dev(val));
            let nnz = rows.len() as i32;
            let mut size = 0usize;
            ok!(typed!(
                T,
                check_matrix_coo_buffer_size(h, 3, 3, nnz, dv, dr, dc, base, mtype, uplo, storage, &mut size)
            ));
            let st = status_of(
                |st, tmp| typed!(T, check_matrix_coo(h, 3, 3, nnz, dv, dr, dc, base, mtype, uplo, storage, st, tmp)),
                size,
            );
            for q in [dr as *mut u8, dc.cast(), dv.cast()] {
                get(q, 0);
            }
            st
        };
        let (rows, cols) = ([0, 1, 1, 2], [0, 0, 1, 2]);
        let val: Vec<T> = (1..=4).map(|x| T::new(x as f64, 1.0)).collect();
        assert_eq!(coo(&rows, &cols, &val, GENERAL, LOWER, SORTED), rocsparse_data_status_success);
        assert_eq!(coo(&rows, &cols, &val, SYMMETRIC, LOWER, SORTED), rocsparse_data_status_success);
        assert_eq!(coo(&rows, &cols, &val, SYMMETRIC, UPPER, SORTED), rocsparse_data_status_invalid_fill);
        assert_eq!(coo(&[0, 1, 1, 3], &cols, &val, GENERAL, LOWER, SORTED), rocsparse_data_status_invalid_index);
        assert_eq!(coo(&rows, &[0, 1, 0, 2], &val, GENERAL, LOWER, SORTED), rocsparse_data_status_invalid_sorting);
        assert_eq!(coo(&rows, &[0, 1, 0, 2], &val, GENERAL, LOWER, UNSORTED), rocsparse_data_status_success);
        let mut v = val.clone();
        v[2] = inf;
        assert_eq!(coo(&rows, &cols, &v, GENERAL, LOWER, SORTED), rocsparse_data_status_inf);
        v[2] = nan;
        assert_eq!(coo(&rows, &cols, &v, GENERAL, LOWER, SORTED), rocsparse_data_status_nan);

        // ELL of width 2, column-major: row 0 (0), row 1 (0, 1), row 2 (2); -1 pads.
        let ell = |cols: &[i32], val: &[T], storage| {
            let cols: Vec<i32> = cols.iter().map(|&c| if c < 0 { -1 } else { c + b }).collect();
            let (dc, dv) = (dev(&cols), dev(val));
            let mut size = 0usize;
            ok!(typed!(T, check_matrix_ell_buffer_size(h, 3, 3, 2, dv, dc, base, GENERAL, LOWER, storage, &mut size)));
            let st = status_of(
                |st, tmp| typed!(T, check_matrix_ell(h, 3, 3, 2, dv, dc, base, GENERAL, LOWER, storage, st, tmp)),
                size,
            );
            get(dc, 0);
            get(dv, 0);
            st
        };
        let cols = [0, 0, 2, -1, 1, -1];
        let val: Vec<T> = (1..=6).map(|x| T::new(x as f64, 0.0)).collect();
        assert_eq!(ell(&cols, &val, SORTED), rocsparse_data_status_success);
        assert_eq!(ell(&[0, 1, 2, -1, 0, -1], &val, SORTED), rocsparse_data_status_invalid_sorting);
        assert_eq!(ell(&[0, 1, 2, -1, 0, -1], &val, UNSORTED), rocsparse_data_status_success);
        assert_eq!(ell(&[0, 0, 3, -1, 1, -1], &val, SORTED), rocsparse_data_status_invalid_index);
        let mut v = val.clone();
        v[3] = nan; // padding: not looked at
        assert_eq!(ell(&cols, &v, SORTED), rocsparse_data_status_success);
        v[4] = inf;
        assert_eq!(ell(&cols, &v, SORTED), rocsparse_data_status_inf);
        v[4] = nan;
        assert_eq!(ell(&cols, &v, SORTED), rocsparse_data_status_nan);
    }
    // ELL is general only; an empty COO needs no buffer.
    let mut size = 1usize;
    let s = typed!(
        T,
        check_matrix_ell_buffer_size(h, 1, 1, 0, null::<T>(), null::<i32>(), 0u32, SYMMETRIC, LOWER, SORTED, &mut size)
    );
    assert_eq!(s, rocsparse_status_invalid_value);
    ok!(typed!(
        T,
        check_matrix_coo_buffer_size(
            h,
            3,
            3,
            0,
            null::<T>(),
            null::<i32>(),
            null::<i32>(),
            0u32,
            GENERAL,
            LOWER,
            SORTED,
            &mut size
        )
    ));
    assert_eq!(size, 0);
    let mut st = 9u32;
    ok!(typed!(
        T,
        check_matrix_coo(
            h,
            3,
            3,
            0,
            null::<T>(),
            null::<i32>(),
            null::<i32>(),
            0u32,
            GENERAL,
            LOWER,
            SORTED,
            &mut st,
            null_mut::<u8>()
        )
    ));
    assert_eq!(st, rocsparse_data_status_success);
}

#[test]
fn coo_and_ell_checks_report_each_fault() {
    each_type!(check_coo_ell);
}

fn check_blocks<T: V>() {
    let Some(h) = setup() else { return };
    use rocsparse_data_status_::*;
    let nan = T::new(f64::NAN, 0.0);
    let inf = T::new(f64::NEG_INFINITY, 0.0);
    for (base, bsc) in [(0u32, false), (1, true), (0, true), (1, false)] {
        let b = base as i32;
        let p = |v: &[i32]| v.iter().map(|x| x + b).collect::<Vec<_>>();
        // 2x2 blocks of 2x3 values (square blocks when symmetric): block rows 0: (0), 1: (0, 1).
        let run = |ptr: &[i32], ind: &[i32], val: &[T], mtype, uplo, storage, dim: (i32, i32)| {
            let (dp, di, dv) = (dev(&p(ptr)), dev(&p(ind)), dev(val));
            let nnzb = ind.len() as i32;
            let mut size = 0usize;
            let dir = base; // both directions
            if bsc {
                ok!(typed!(
                    T,
                    check_matrix_gebsc_buffer_size(
                        h, dir, 2, 2, nnzb, dim.0, dim.1, dv, dp, di, base, mtype, uplo, storage, &mut size
                    )
                ));
            } else {
                ok!(typed!(
                    T,
                    check_matrix_gebsr_buffer_size(
                        h, dir, 2, 2, nnzb, dim.0, dim.1, dv, dp, di, base, mtype, uplo, storage, &mut size
                    )
                ));
            }
            let st = status_of(
                |st, tmp| {
                    if bsc {
                        typed!(
                            T,
                            check_matrix_gebsc(
                                h, dir, 2, 2, nnzb, dim.0, dim.1, dv, dp, di, base, mtype, uplo, storage, st, tmp
                            )
                        )
                    } else {
                        typed!(
                            T,
                            check_matrix_gebsr(
                                h, dir, 2, 2, nnzb, dim.0, dim.1, dv, dp, di, base, mtype, uplo, storage, st, tmp
                            )
                        )
                    }
                },
                size,
            );
            for q in [dp as *mut u8, di.cast(), dv.cast()] {
                get(q, 0);
            }
            st
        };
        let (ptr, ind) = ([0, 1, 3], [0, 0, 1]);
        let val: Vec<T> = (0..18).map(|x| T::new(x as f64, 0.0)).collect();
        let fill = if bsc { UPPER } else { LOWER };
        assert_eq!(run(&ptr, &ind, &val, GENERAL, LOWER, SORTED, (2, 3)), rocsparse_data_status_success);
        assert_eq!(run(&ptr, &ind, &val[..12], SYMMETRIC, fill, SORTED, (2, 2)), rocsparse_data_status_success);
        assert_eq!(
            run(&ptr, &ind, &val[..12], SYMMETRIC, UPPER - fill, SORTED, (2, 2)),
            rocsparse_data_status_invalid_fill
        );
        assert_eq!(
            run(&[0, 4, 3], &ind, &val, GENERAL, LOWER, SORTED, (2, 3)),
            rocsparse_data_status_invalid_offset_ptr
        );
        assert_eq!(run(&ptr, &[0, 0, 2], &val, GENERAL, LOWER, SORTED, (2, 3)), rocsparse_data_status_invalid_index);
        assert_eq!(run(&ptr, &[0, 1, 1], &val, GENERAL, LOWER, SORTED, (2, 3)), rocsparse_data_status_duplicate_entry);
        assert_eq!(run(&ptr, &[0, 1, 0], &val, GENERAL, LOWER, SORTED, (2, 3)), rocsparse_data_status_invalid_sorting);
        assert_eq!(run(&ptr, &[0, 1, 0], &val, GENERAL, LOWER, UNSORTED, (2, 3)), rocsparse_data_status_success);
        let mut v = val.clone();
        v[17] = inf;
        assert_eq!(run(&ptr, &ind, &v, GENERAL, LOWER, SORTED, (2, 3)), rocsparse_data_status_inf);
        v[17] = nan;
        assert_eq!(run(&ptr, &ind, &v, GENERAL, LOWER, SORTED, (2, 3)), rocsparse_data_status_nan);
    }
    let mut size = 0usize;
    let s = typed!(
        T,
        check_matrix_gebsr_buffer_size(
            h,
            0u32,
            1,
            1,
            0,
            0,
            1,
            null::<T>(),
            null::<i32>(),
            null::<i32>(),
            0u32,
            GENERAL,
            LOWER,
            SORTED,
            &mut size
        )
    );
    assert_eq!(s, rocsparse_status_invalid_size, "row_block_dim 0");
    let s = typed!(
        T,
        check_matrix_gebsr_buffer_size(
            h,
            0u32,
            1,
            1,
            0,
            2,
            3,
            null::<T>(),
            null::<i32>(),
            null::<i32>(),
            0u32,
            SYMMETRIC,
            LOWER,
            SORTED,
            &mut size
        )
    );
    assert_eq!(s, rocsparse_status_invalid_pointer, "the row offsets");
    let dp = dev(&[0i32, 0]);
    let s = typed!(
        T,
        check_matrix_gebsr_buffer_size(
            h,
            0u32,
            1,
            1,
            0,
            2,
            3,
            null::<T>(),
            dp,
            null::<i32>(),
            0u32,
            SYMMETRIC,
            LOWER,
            SORTED,
            &mut size
        )
    );
    assert_eq!(s, rocsparse_status_invalid_size, "non-square blocks of a symmetric matrix");
    let s = typed!(
        T,
        check_matrix_gebsr_buffer_size(
            h,
            2u32,
            1,
            1,
            0,
            2,
            3,
            null::<T>(),
            dp,
            null::<i32>(),
            0u32,
            GENERAL,
            LOWER,
            SORTED,
            &mut size
        )
    );
    assert_eq!(s, rocsparse_status_invalid_value, "direction 2");
    get(dp, 0);
}

#[test]
fn gebsr_and_gebsc_checks_report_each_fault() {
    each_type!(check_blocks);
}

fn bsrpad<T: V>() {
    let Some(h) = setup() else { return };
    // m = 5 in blocks of 3: block rows 0: (0, 1), 1: (0, 1) or (1, 0) unsorted, or (0) without its diagonal block.
    let value = T::new(9.0, 2.0);
    for (base, storage, ind, padded) in
        [(0, SORTED, [0, 1, 0, 1], Some(3)), (1, UNSORTED, [0, 1, 1, 0], Some(2)), (0, SORTED, [0, 1, 0, 0], None)]
    {
        let d = descr(base);
        sorted(d, storage == SORTED);
        let b = base as i32;
        let ptr = [b, 2 + b, 4 + b];
        let ind: Vec<i32> = ind.iter().map(|x| x + b).collect();
        let val: Vec<T> = (0..36).map(|x| T::new(x as f64, 0.0)).collect();
        let (dv, dp, di) = (dev(&val), dev(&ptr), dev(&ind));
        ok!(typedv!(T, value, bsrpad_value(h, 5, 2, 4, 3, value, d, dv, dp, di)));
        let mut want = val.clone();
        if let Some(block) = padded {
            // Local row 2 (global row 5 is padding) of the diagonal block.
            want[block * 9 + 2 * 3 + 2] = value;
        }
        assert_eq!(get(dv, 36), want);
        get(dp, 0);
        get(di, 0);
    }
    let d = descr(0);
    let (dv, dp, di) = (dev(&[T::zero(); 4]), dev(&[0i32, 1, 2]), dev(&[0i32, 1]));
    // m a multiple of block_dim: nothing to pad.
    ok!(typedv!(T, value, bsrpad_value(h, 2, 2, 2, 1, value, d, dv, dp, di)));
    assert_eq!(get(dv, 4), vec![T::zero(); 4]);
    let dv = dev(&[T::zero(); 4]);
    let s = typedv!(T, value, bsrpad_value(h, 5, 4, 2, 2, value, d, dv, dp, di));
    assert_eq!(s, rocsparse_status_invalid_size, "mb does not match m");
    let s = typedv!(T, value, bsrpad_value(h, 5, 3, 2, 0, value, d, dv, dp, di));
    assert_eq!(s, rocsparse_status_invalid_size, "block_dim 0");
    let s = typedv!(T, value, bsrpad_value(h, 4, 2, 2, 2, value, null_mut::<u8>(), dv, dp, di));
    assert_eq!(s, rocsparse_status_invalid_pointer);
    for p in [dv as *mut u8, dp.cast(), di.cast()] {
        get(p, 0);
    }
}

#[test]
fn bsrpad_value_sets_the_padding_diagonal() {
    each_type!(bsrpad);
}
