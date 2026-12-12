#![allow(clippy::macro_metavars_in_unsafe)] // ok! wraps the call it checks
//! zlocm's rocSPARSE level 1 functions against the CPU. Each test returns early, passing, when there is no CUDA
//! device or no cuSPARSE.

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/sparse.rs"]
mod sparse;

use sparse::*;

fn axpyi<T: V>() {
    let Some(h) = setup() else { return };
    let mut r = Rng::new(1);
    let n = 100;
    let ind: Vec<i32> = (0..n as i32).step_by(3).collect();
    let (xv, y): (Vec<T>, Vec<T>) = (r.values(ind.len()), r.values(n));
    let alpha: T = r.value();
    for base in [0, 1] {
        let bind: Vec<i32> = ind.iter().map(|i| i + base).collect();
        let (dx, di, dy) = (dev(&xv), dev(&bind), dev(&y));
        ok!(typed!(T, axpyi(h, ind.len() as i32, &alpha as *const T, dx, di, dy, base as u32)));
        let mut want = y.clone();
        for (k, &i) in ind.iter().enumerate() {
            want[i as usize] = want[i as usize].add(alpha.mul(xv[k]));
        }
        close(&get(dy, n), &want, "axpyi");
        get(dx, 0);
        get(di, 0);
    }
}

#[test]
fn axpyi_matches_the_cpu() {
    each_type!(axpyi);
}

/// A sparse vector of `nnz` entries at distinct indices of an `n`-vector, and the indices.
fn sparse_vec<T: V>(r: &mut Rng, n: usize, step: usize) -> (Vec<T>, Vec<i32>) {
    let ind: Vec<i32> = (0..n as i32).step_by(step).collect();
    (r.values(ind.len()), ind)
}

fn based(ind: &[i32], base: i32) -> Vec<i32> {
    ind.iter().map(|i| i + base).collect()
}

fn dots<T: V>() {
    let Some(h) = setup() else { return };
    let mut r = Rng::new(2);
    let n = 1000;
    let (xv, ind) = sparse_vec::<T>(&mut r, n, 3);
    let y: Vec<T> = r.values(n);
    for (base, device) in [(0, false), (1, true)] {
        ok!(rocsparse_set_pointer_mode(h, device as u32));
        let (dx, di, dy) = (dev(&xv), dev(&based(&ind, base)), dev(&y));
        for conj in [false, true] {
            if conj && !T::COMPLEX {
                continue;
            }
            let mut want = T::zero();
            for (k, &i) in ind.iter().enumerate() {
                let x = if conj { xv[k].conj() } else { xv[k] };
                want = want.add(x.mul(y[i as usize]));
            }
            let got = if device {
                let dr = dev(&[T::zero()]);
                if conj {
                    ok!(dotci::<T>(h, ind.len() as i32, dx, di, dy, dr, base as u32));
                } else {
                    ok!(typed!(T, doti(h, ind.len() as i32, dx, di, dy, dr, base as u32)));
                }
                get(dr, 1)[0]
            } else {
                let mut res = T::zero();
                let rp = &mut res as *mut T;
                if conj {
                    ok!(dotci::<T>(h, ind.len() as i32, dx, di, dy, rp, base as u32));
                } else {
                    ok!(typed!(T, doti(h, ind.len() as i32, dx, di, dy, rp, base as u32)));
                }
                res
            };
            close(&[got], &[want], "doti");
        }
        get(dx, 0);
        get(di, 0);
        get(dy, 0);
    }
    ok!(rocsparse_set_pointer_mode(h, 0));
    // nnz 0 sets the result to zero; a negative size and a null pointer are refused.
    let mut res = T::one();
    ok!(typed!(T, doti(h, 0, null::<T>(), null::<i32>(), null::<T>(), &mut res as *mut T, 0)));
    assert_eq!(res, T::zero());
    let s = typed!(T, doti(h, -1, null::<T>(), null::<i32>(), null::<T>(), &mut res as *mut T, 0));
    assert_eq!(s, rocsparse_status_::rocsparse_status_invalid_size);
    let s = typed!(T, doti(h, 1, null::<T>(), null::<i32>(), null::<T>(), &mut res as *mut T, 0));
    assert_eq!(s, rocsparse_status_::rocsparse_status_invalid_pointer);
    let s = typed!(T, doti(h, 1, null::<T>(), null::<i32>(), null::<T>(), &mut res as *mut T, 2));
    assert_eq!(s, rocsparse_status_::rocsparse_status_invalid_value);
}

fn null<T>() -> *mut T {
    std::ptr::null_mut()
}

#[test]
fn doti_and_dotci_match_the_cpu() {
    each_type!(dots);
}

fn gathers<T: V>() {
    let Some(h) = setup() else { return };
    let mut r = Rng::new(3);
    let n = 500;
    let (_, ind) = sparse_vec::<T>(&mut r, n, 4);
    let y: Vec<T> = r.values(n);
    for base in [0, 1] {
        for zero in [false, true] {
            let (dx, di, dy) = (dev(&vec![T::zero(); ind.len()]), dev(&based(&ind, base)), dev(&y));
            if zero {
                ok!(typed!(T, gthrz(h, ind.len() as i32, dy, dx, di, base as u32)));
            } else {
                ok!(typed!(T, gthr(h, ind.len() as i32, dy, dx, di, base as u32)));
            }
            let want: Vec<T> = ind.iter().map(|&i| y[i as usize]).collect();
            close(&get(dx, ind.len()), &want, "gthr x");
            let mut wy = y.clone();
            if zero {
                for &i in &ind {
                    wy[i as usize] = T::zero();
                }
            }
            close(&get(dy, n), &wy, "gthrz y");
            get(di, 0);
        }
    }
}

#[test]
fn gthr_and_gthrz_match_the_cpu() {
    each_type!(gathers);
}

fn scatters<T: V>() {
    let Some(h) = setup() else { return };
    let mut r = Rng::new(4);
    let n = 500;
    let (xv, ind) = sparse_vec::<T>(&mut r, n, 5);
    let y: Vec<T> = r.values(n);
    for base in [0, 1] {
        let (dx, di, dy) = (dev(&xv), dev(&based(&ind, base)), dev(&y));
        ok!(typed!(T, sctr(h, ind.len() as i32, dx, di, dy, base as u32)));
        let mut want = y.clone();
        for (k, &i) in ind.iter().enumerate() {
            want[i as usize] = xv[k];
        }
        close(&get(dy, n), &want, "sctr");
        get(dx, 0);
        get(di, 0);
    }
}

#[test]
fn sctr_and_isctr_match_the_cpu() {
    each_type!(scatters);
    let Some(h) = setup() else { return };
    let (xv, ind) = (vec![7i32, 8, 9], vec![1i32, 3, 5]);
    let (dx, di, dy) = (dev(&xv), dev(&ind), dev(&[0i32; 6]));
    ok!(rocsparse_isctr(h, 3, dx, di, dy, 1));
    assert_eq!(get(dy, 6), vec![7, 0, 8, 0, 9, 0]);
    get(dx, 0);
    get(di, 0);
}

fn rotis<T: V>() {
    let Some(h) = setup() else { return };
    let mut r = Rng::new(5);
    let n = 300;
    let (xv, ind) = sparse_vec::<T>(&mut r, n, 2);
    let y: Vec<T> = r.values(n);
    let (c, s): (T, T) = (r.value(), r.value());
    for (base, device) in [(0, false), (1, true)] {
        ok!(rocsparse_set_pointer_mode(h, device as u32));
        let (dx, di, dy) = (dev(&xv), dev(&based(&ind, base)), dev(&y));
        let (dc, ds) = (dev(&[c]), dev(&[s]));
        let (pc, ps) = if device { (dc as *const T, ds as *const T) } else { (&c as *const T, &s as *const T) };
        let nnz = ind.len() as i32;
        if T::C == 's' {
            ok!(rocsparse_sroti(h, nnz, dx as _, di, dy as _, pc as _, ps as _, base as u32));
        } else {
            ok!(rocsparse_droti(h, nnz, dx as _, di, dy as _, pc as _, ps as _, base as u32));
        }
        let (mut wx, mut wy) = (xv.clone(), y.clone());
        for (k, &i) in ind.iter().enumerate() {
            let (xr, yr) = (xv[k], y[i as usize]);
            wx[k] = c.mul(xr).add(s.mul(yr));
            wy[i as usize] = c.mul(yr).sub(s.mul(xr));
        }
        close(&get(dx, ind.len()), &wx, "roti x");
        close(&get(dy, n), &wy, "roti y");
        get(di, 0);
        get(dc, 0);
        get(ds, 0);
    }
    ok!(rocsparse_set_pointer_mode(h, 0));
}

#[test]
fn roti_matches_the_cpu() {
    fn real<T: V>() {
        rotis::<T>()
    }
    real::<f32>();
    real::<f64>();
}

/// `rocsparse_[cz]dotci` for complex `T`.
unsafe fn dotci<T: V>(h: rocsparse_handle, n: i32, x: *mut T, i: *mut i32, y: *mut T, r: *mut T, b: u32) -> u32 {
    unsafe {
        if T::C == 'c' {
            rocsparse_cdotci(h, n, x as _, i, y as _, r as _, b)
        } else {
            rocsparse_zdotci(h, n, x as _, i, y as _, r as _, b)
        }
    }
}

/// rocSPARSE's data type of `T`.
fn dtype<T: V>() -> u32 {
    match T::C {
        's' => 151,
        'd' => 152,
        'c' => 154,
        _ => 155,
    }
}

/// A sparse vector descriptor (32-bit indices) and a dense one over device memory.
fn descrs<T: V>(
    n: usize,
    xv: *mut T,
    xi: *mut i32,
    nnz: usize,
    y: *mut T,
    base: u32,
) -> (rocsparse_spvec_descr, rocsparse_dnvec_descr) {
    let (mut x, mut yd) = (std::ptr::null_mut(), std::ptr::null_mut());
    ok!(rocsparse_create_spvec_descr(&mut x, n as i64, nnz as i64, xi.cast(), xv.cast(), 2, base, dtype::<T>()));
    ok!(rocsparse_create_dnvec_descr(&mut yd, n as i64, y.cast(), dtype::<T>()));
    (x, yd)
}

fn destroy(x: rocsparse_spvec_descr, y: rocsparse_dnvec_descr) {
    ok!(rocsparse_destroy_spvec_descr(x));
    ok!(rocsparse_destroy_dnvec_descr(y));
}

fn generic<T: V>() {
    let Some(h) = setup() else { return };
    let mut r = Rng::new(6);
    let n = 400;
    let (xv, ind) = sparse_vec::<T>(&mut r, n, 3);
    let nnz = ind.len();
    let y: Vec<T> = r.values(n);
    let (alpha, beta): (T, T) = (r.value(), r.value());
    for base in [0u32, 1] {
        let bi = based(&ind, base as i32);
        // axpby
        let (dx, di, dy) = (dev(&xv), dev(&bi), dev(&y));
        let (x, yd) = descrs::<T>(n, dx, di, nnz, dy, base);
        ok!(rocsparse_axpby(h, (&alpha as *const T).cast(), x, (&beta as *const T).cast(), yd));
        let mut want: Vec<T> = y.iter().map(|v| beta.mul(*v)).collect();
        for (k, &i) in ind.iter().enumerate() {
            want[i as usize] = want[i as usize].add(alpha.mul(xv[k]));
        }
        close(&get(dy, n), &want, "axpby");
        destroy(x, yd);
        // gather, then scatter back into a zeroed vector
        let (dy, dz) = (dev(&y), dev(&vec![T::zero(); n]));
        let (x, yd) = descrs::<T>(n, dx, di, nnz, dy, base);
        ok!(rocsparse_gather(h, yd, x));
        let gathered: Vec<T> = ind.iter().map(|&i| y[i as usize]).collect();
        let (x2, zd) = descrs::<T>(n, dx, di, nnz, dz, base);
        ok!(rocsparse_scatter(h, x2, zd));
        let mut wz = vec![T::zero(); n];
        for &i in &ind {
            wz[i as usize] = y[i as usize];
        }
        close(&get(dz, n), &wz, "scatter");
        // spvv on the gathered x: x . y and conj(x) . y
        for trans in [111u32, 113] {
            let conj = trans == 113 && T::COMPLEX;
            let mut want = T::zero();
            for (k, &i) in ind.iter().enumerate() {
                let xk = if conj { gathered[k].conj() } else { gathered[k] };
                want = want.add(xk.mul(y[i as usize]));
            }
            let (mut size, mut res) = (0usize, T::zero());
            let rp = (&mut res as *mut T).cast();
            ok!(rocsparse_spvv(h, trans, x, yd, rp, dtype::<T>(), &mut size, std::ptr::null_mut()));
            assert!(size >= 4);
            let buf = dev(&vec![0u8; size]);
            ok!(rocsparse_spvv(h, trans, x, yd, rp, dtype::<T>(), &mut size, buf.cast()));
            close(&[res], &[want], "spvv");
            get(buf, 0);
        }
        destroy(x, yd);
        destroy(x2, zd);
        get(dy, 0);
        // rot (device scalars once)
        let (c, s): (T, T) = (r.value(), r.value());
        let (dx2, dy2) = (dev(&xv), dev(&y));
        let (x, yd) = descrs::<T>(n, dx2, di, nnz, dy2, base);
        let device = base == 1;
        ok!(rocsparse_set_pointer_mode(h, device as u32));
        let (dc, ds) = (dev(&[c]), dev(&[s]));
        let (pc, ps) = if device { (dc as *const T, ds as *const T) } else { (&c as *const T, &s as *const T) };
        ok!(rocsparse_rot(h, pc.cast(), ps.cast(), x, yd));
        ok!(rocsparse_set_pointer_mode(h, 0));
        let (mut wx, mut wy) = (xv.clone(), y.clone());
        for (k, &i) in ind.iter().enumerate() {
            let (xr, yr) = (xv[k], y[i as usize]);
            wx[k] = c.mul(xr).add(s.mul(yr));
            wy[i as usize] = c.mul(yr).sub(s.mul(xr));
        }
        close(&get(dx2, nnz), &wx, "rot x");
        close(&get(dy2, n), &wy, "rot y");
        destroy(x, yd);
        get(dc, 0);
        get(ds, 0);
        get(dx, 0);
        get(di, 0);
    }
    // Mismatched value types are not implemented; null descriptors are invalid pointers.
    let (dx, di, dy) = (dev(&xv), dev(&ind), dev(&y));
    let (x, same) = descrs::<T>(n, dx, di, nnz, dy, 0);
    ok!(rocsparse_destroy_dnvec_descr(same));
    let mut other = std::ptr::null_mut();
    let ot = if T::C == 's' { 152 } else { 151 };
    ok!(rocsparse_create_dnvec_descr(&mut other, n as i64, dy.cast(), ot));
    assert_eq!(unsafe { rocsparse_gather(h, other, x) }, rocsparse_status_::rocsparse_status_not_implemented);
    assert_eq!(
        unsafe { rocsparse_scatter(h, x, std::ptr::null_mut()) },
        rocsparse_status_::rocsparse_status_invalid_pointer
    );
    destroy(x, other);
    get(dx, 0);
    get(di, 0);
    get(dy, 0);
}

#[test]
fn generic_level1_matches_the_cpu() {
    each_type!(generic);
}
