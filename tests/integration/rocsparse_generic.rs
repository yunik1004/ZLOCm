#![allow(clippy::macro_metavars_in_unsafe)] // ok! wraps the call it checks
#![allow(non_upper_case_globals)] // the C API's enum constants, matched by name
#![allow(clippy::too_many_arguments)] // the test cases' parameters are the API's
//! zlocm's rocSPARSE generic API (SpMV, SpMM, SDDMM, SpGEMM, SpGEAM, dense and sparse conversions, extraction and
//! checks) against dense computations on the CPU, over every sparse format, index type, value type and the mixed
//! precisions rocSPARSE allows. Values are small integers (exact in every data type), held as (re, im) pairs.

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/sparse.rs"]
mod sparse;

use sparse::*;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use zlocm_rocsparse_sys::rocsparse_datatype_::*;
use zlocm_rocsparse_sys::rocsparse_indextype_::*;
use zlocm_rocsparse_sys::rocsparse_operation_::*;
use zlocm_rocsparse_sys::rocsparse_order_::*;

type C2 = [f64; 2];

const I32: u32 = rocsparse_indextype_i32;
const I64: u32 = rocsparse_indextype_i64;
const TYPES: [u32; 4] =
    [rocsparse_datatype_f32_r, rocsparse_datatype_f64_r, rocsparse_datatype_f32_c, rocsparse_datatype_f64_c];
const IDX: [(u32, u32); 3] = [(I32, I32), (I64, I32), (I64, I64)];

fn complex(dt: u32) -> bool {
    dt == rocsparse_datatype_f32_c || dt == rocsparse_datatype_f64_c
}

fn dsz(dt: u32) -> usize {
    match dt {
        rocsparse_datatype_f16_r | rocsparse_datatype_bf16_r => 2,
        rocsparse_datatype_f32_r | rocsparse_datatype_i32_r => 4,
        rocsparse_datatype_f64_r | rocsparse_datatype_f32_c => 8,
        rocsparse_datatype_f64_c => 16,
        _ => 1,
    }
}

fn f16_bits(x: f32) -> u16 {
    if x == 0.0 {
        return 0;
    }
    let b = x.to_bits();
    let (s, e, m) = ((b >> 16) & 0x8000, ((b >> 23) & 0xff) as i32 - 127 + 15, b & 0x7f_ffff);
    assert!(e > 0 && e < 31, "{x} is not a normal half");
    (s | ((e as u32) << 10) | (m >> 13)) as u16
}

fn f16_value(h: u16) -> f64 {
    let (s, e, m) = (h >> 15, ((h >> 10) & 0x1f) as i32, (h & 0x3ff) as f64);
    let v = if e == 0 { m * 2f64.powi(-24) } else { (1.0 + m / 1024.0) * 2f64.powi(e - 15) };
    if s == 1 { -v } else { v }
}

/// Values as bytes of data type `dt`.
fn enc(dt: u32, v: &[C2]) -> Vec<u8> {
    let mut out = Vec::new();
    for &[re, im] in v {
        match dt {
            rocsparse_datatype_f16_r => out.extend(f16_bits(re as f32).to_le_bytes()),
            rocsparse_datatype_bf16_r => out.extend(((re as f32).to_bits() >> 16).to_le_bytes()[..2].iter()),
            rocsparse_datatype_f32_r => out.extend((re as f32).to_le_bytes()),
            rocsparse_datatype_f64_r => out.extend(re.to_le_bytes()),
            rocsparse_datatype_f32_c => {
                out.extend((re as f32).to_le_bytes());
                out.extend((im as f32).to_le_bytes());
            }
            rocsparse_datatype_f64_c => {
                out.extend(re.to_le_bytes());
                out.extend(im.to_le_bytes());
            }
            rocsparse_datatype_i8_r => out.push(re as i8 as u8),
            rocsparse_datatype_i32_r => out.extend((re as i32).to_le_bytes()),
            _ => unreachable!(),
        }
    }
    out
}

fn dec(dt: u32, b: &[u8]) -> Vec<C2> {
    b.chunks_exact(dsz(dt))
        .map(|c| {
            let f = |i: usize| f32::from_le_bytes(c[i..i + 4].try_into().unwrap()) as f64;
            let d = |i: usize| f64::from_le_bytes(c[i..i + 8].try_into().unwrap());
            match dt {
                rocsparse_datatype_f16_r => [f16_value(u16::from_le_bytes([c[0], c[1]])), 0.0],
                rocsparse_datatype_bf16_r => {
                    [f32::from_bits((u16::from_le_bytes([c[0], c[1]]) as u32) << 16) as f64, 0.0]
                }
                rocsparse_datatype_f32_r => [f(0), 0.0],
                rocsparse_datatype_f64_r => [d(0), 0.0],
                rocsparse_datatype_f32_c => [f(0), f(4)],
                rocsparse_datatype_f64_c => [d(0), d(8)],
                rocsparse_datatype_i8_r => [c[0] as i8 as f64, 0.0],
                rocsparse_datatype_i32_r => [i32::from_le_bytes(c[..4].try_into().unwrap()) as f64, 0.0],
                _ => unreachable!(),
            }
        })
        .collect()
}

/// Device memory holding `bytes` (one byte at least).
fn devb(bytes: &[u8]) -> *mut c_void {
    if bytes.is_empty() { dev(&[0u8]).cast() } else { dev(bytes).cast() }
}

fn dvals(dt: u32, v: &[C2]) -> *mut c_void {
    devb(&enc(dt, v))
}

fn gvals(dt: u32, p: *mut c_void, n: usize) -> Vec<C2> {
    dec(dt, &get(p.cast::<u8>(), n * dsz(dt)))
}

fn idx_bytes(it: u32, v: &[i64]) -> Vec<u8> {
    if it == I64 {
        v.iter().flat_map(|x| x.to_le_bytes()).collect()
    } else {
        v.iter().flat_map(|&x| (x as i32).to_le_bytes()).collect()
    }
}

fn didx(it: u32, v: &[i64]) -> *mut c_void {
    devb(&idx_bytes(it, v))
}

fn gidx(it: u32, p: *mut c_void, n: usize) -> Vec<i64> {
    if it == I64 { get(p.cast::<i64>(), n) } else { get(p.cast::<i32>(), n).into_iter().map(i64::from).collect() }
}

/// Zeroed device memory of `bytes`.
fn zeros(bytes: usize) -> *mut c_void {
    devb(&vec![0u8; bytes.max(1)])
}

fn mul(a: C2, b: C2) -> C2 {
    [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
}

fn add(a: C2, b: C2) -> C2 {
    [a[0] + b[0], a[1] + b[1]]
}

fn conj(a: C2) -> C2 {
    [a[0], -a[1]]
}

fn close2(got: &[C2], want: &[C2], tol: f64, what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: length");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        let scale = 1.0 + w[0].abs() + w[1].abs();
        assert!(
            (g[0] - w[0]).abs() <= tol * scale && (g[1] - w[1]).abs() <= tol * scale,
            "{what}[{i}]: got {g:?}, want {w:?}"
        );
    }
}

fn tol(dt: u32) -> f64 {
    match dt {
        rocsparse_datatype_f16_r | rocsparse_datatype_bf16_r => 1e-2,
        rocsparse_datatype_f32_r | rocsparse_datatype_f32_c => 1e-5,
        _ => 1e-12,
    }
}

/// A small integer value (complex when `cx`), not zero.
fn val(r: &mut Rng, cx: bool) -> C2 {
    let mut v = || {
        let x = (r.below(7) as f64) - 3.0;
        if x == 0.0 { 1.0 } else { x }
    };
    let re = v();
    [re, if cx { v() } else { 0.0 }]
}

/// A sparse matrix on the CPU: m x n, entries sorted by row then column.
#[derive(Clone)]
struct Ent {
    m: i64,
    n: i64,
    e: Vec<(i64, i64, C2)>,
}

impl Ent {
    fn random(m: i64, n: i64, density: f64, cx: bool, seed: u64) -> Ent {
        let mut r = Rng::new(seed);
        let mut e = Vec::new();
        for i in 0..m {
            for j in 0..n {
                if (r.next() + 1.0) / 2.0 < density {
                    e.push((i, j, val(&mut r, cx)));
                }
            }
        }
        Ent { m, n, e }
    }

    fn dense(&self) -> Vec<C2> {
        let mut d = vec![[0.0; 2]; (self.m * self.n) as usize];
        for &(i, j, v) in &self.e {
            d[(i * self.n + j) as usize] = add(d[(i * self.n + j) as usize], v);
        }
        d
    }

    fn row_counts(&self) -> Vec<i64> {
        let mut c = vec![0; self.m as usize];
        for e in &self.e {
            c[e.0 as usize] += 1;
        }
        c
    }
}

fn offsets(counts: &[i64], base: i64) -> Vec<i64> {
    let mut o = vec![base];
    for c in counts {
        o.push(o.last().unwrap() + c);
    }
    o
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Fmt {
    Coo,
    Aos,
    Csr,
    Csc,
    Ell,
    Bell(i64),
    Bsr(i64, bool),
    Sell(i64),
}

/// A descriptor of `a` in `fmt` with offsets of type `ot`, indices of type `jt` (COO, ELL and blocked ELL: `jt`
/// for both), index base `base` and values of `dt`.
fn make(a: &Ent, fmt: Fmt, ot: u32, jt: u32, base: i64, dt: u32) -> rocsparse_spmat_descr {
    let mut d = null_mut();
    let (m, n, b) = (a.m, a.n, base as u32);
    let vals: Vec<C2> = a.e.iter().map(|x| x.2).collect();
    let nnz = a.e.len() as i64;
    match fmt {
        Fmt::Coo => {
            let r: Vec<i64> = a.e.iter().map(|x| x.0 + base).collect();
            let c: Vec<i64> = a.e.iter().map(|x| x.1 + base).collect();
            ok!(rocsparse_create_coo_descr(&mut d, m, n, nnz, didx(jt, &r), didx(jt, &c), dvals(dt, &vals), jt, b, dt));
        }
        Fmt::Aos => {
            let ind: Vec<i64> = a.e.iter().flat_map(|x| [x.0 + base, x.1 + base]).collect();
            ok!(rocsparse_create_coo_aos_descr(&mut d, m, n, nnz, didx(jt, &ind), dvals(dt, &vals), jt, b, dt));
        }
        Fmt::Csr => {
            let p = offsets(&a.row_counts(), base);
            let c: Vec<i64> = a.e.iter().map(|x| x.1 + base).collect();
            ok!(rocsparse_create_csr_descr(
                &mut d,
                m,
                n,
                nnz,
                didx(ot, &p),
                didx(jt, &c),
                dvals(dt, &vals),
                ot,
                jt,
                b,
                dt
            ));
        }
        Fmt::Csc => {
            let mut e = a.e.clone();
            e.sort_by_key(|x| (x.1, x.0));
            let mut cnt = vec![0; n as usize];
            for x in &e {
                cnt[x.1 as usize] += 1;
            }
            let p = offsets(&cnt, base);
            let r: Vec<i64> = e.iter().map(|x| x.0 + base).collect();
            let v: Vec<C2> = e.iter().map(|x| x.2).collect();
            ok!(rocsparse_create_csc_descr(
                &mut d,
                m,
                n,
                nnz,
                didx(ot, &p),
                didx(jt, &r),
                dvals(dt, &v),
                ot,
                jt,
                b,
                dt
            ));
        }
        Fmt::Ell => {
            let w = a.row_counts().into_iter().max().unwrap_or(0);
            let (mut ind, mut v) = (vec![-1i64; (w * m) as usize], vec![[0.0; 2]; (w * m) as usize]);
            let mut fill = vec![0; m as usize];
            for &(i, j, x) in &a.e {
                let k = (fill[i as usize] * m + i) as usize;
                fill[i as usize] += 1;
                (ind[k], v[k]) = (j + base, x);
            }
            ok!(rocsparse_create_ell_descr(&mut d, m, n, didx(jt, &ind), dvals(dt, &v), w, jt, b, dt));
        }
        Fmt::Sell(s) => {
            let counts = a.row_counts();
            let slices = (m + s - 1) / s;
            let mut offs = vec![base];
            for q in 0..slices {
                let w = (q * s..((q + 1) * s).min(m)).map(|i| counts[i as usize]).max().unwrap_or(0);
                offs.push(offs.last().unwrap() + w * s);
            }
            let size = offs.last().unwrap() - base;
            let (mut ind, mut v) = (vec![-1i64; size as usize], vec![[0.0; 2]; size as usize]);
            let mut fill = vec![0; m as usize];
            for &(i, j, x) in &a.e {
                let k = (offs[(i / s) as usize] - base + fill[i as usize] * s + i % s) as usize;
                fill[i as usize] += 1;
                (ind[k], v[k]) = (j + base, x);
            }
            ok!(rocsparse_create_sell_descr(
                &mut d,
                m,
                n,
                nnz,
                s,
                size,
                didx(ot, &offs),
                didx(jt, &ind),
                dvals(dt, &v),
                ot,
                jt,
                b,
                dt
            ));
        }
        Fmt::Bsr(bd, dircol) => {
            let (mb, nb) = (m / bd, n / bd);
            let blocks = blocks_of(a, bd);
            let nnzb: i64 = blocks.iter().map(|x| x.len() as i64).sum();
            let p = offsets(&blocks.iter().map(|x| x.len() as i64).collect::<Vec<_>>(), base);
            let c: Vec<i64> = blocks.iter().flatten().map(|c| c + base).collect();
            let dense = a.dense();
            let mut v = Vec::new();
            for (br, row) in blocks.iter().enumerate() {
                for &bc in row {
                    for e in 0..bd * bd {
                        let (ri, ci) = if dircol { (e % bd, e / bd) } else { (e / bd, e % bd) };
                        v.push(dense[((br as i64 * bd + ri) * n + bc * bd + ci) as usize]);
                    }
                }
            }
            ok!(rocsparse_create_bsr_descr(
                &mut d,
                mb,
                nb,
                nnzb,
                dircol as u32,
                bd,
                didx(ot, &p),
                didx(jt, &c),
                dvals(dt, &v),
                ot,
                jt,
                b,
                dt
            ));
        }
        Fmt::Bell(bd) => {
            let blocks = blocks_of(a, bd);
            let w = blocks.iter().map(|x| x.len() as i64).max().unwrap_or(0);
            let ell_cols = w * bd;
            let mut ind = vec![-1i64; (m / bd * w) as usize];
            let mut v = vec![[0.0; 2]; (m * ell_cols) as usize];
            let dense = a.dense();
            for (br, row) in blocks.iter().enumerate() {
                for (e, &bc) in row.iter().enumerate() {
                    ind[br * w as usize + e] = bc + base;
                    for r in 0..bd {
                        for c in 0..bd {
                            let gr = br as i64 * bd + r;
                            v[(gr * ell_cols + e as i64 * bd + c) as usize] = dense[(gr * n + bc * bd + c) as usize];
                        }
                    }
                }
            }
            ok!(rocsparse_create_bell_descr(&mut d, m, n, 0, bd, ell_cols, didx(jt, &ind), dvals(dt, &v), jt, b, dt));
        }
    }
    d
}

/// The nonzero bd x bd blocks of `a`, per block row.
fn blocks_of(a: &Ent, bd: i64) -> Vec<Vec<i64>> {
    let mut b = vec![Vec::new(); (a.m / bd) as usize];
    for &(i, j, _) in &a.e {
        b[(i / bd) as usize].push(j / bd);
    }
    for r in &mut b {
        r.sort();
        r.dedup();
    }
    b
}

/// A dense matrix descriptor of `v` (row-major m x n values) stored in `order` with leading dimension `ld`.
fn dnmat(m: i64, n: i64, v: &[C2], dt: u32, order: u32) -> (rocsparse_dnmat_descr, *mut c_void, i64) {
    let ld = if order == rocsparse_order_row { n } else { m }.max(1);
    let mut s = vec![[0.0; 2]; (ld * if order == rocsparse_order_row { m } else { n }).max(1) as usize];
    for i in 0..m {
        for j in 0..n {
            let k = if order == rocsparse_order_row { i * ld + j } else { j * ld + i };
            s[k as usize] = v[(i * n + j) as usize];
        }
    }
    let p = dvals(dt, &s);
    let mut d = null_mut();
    ok!(rocsparse_create_dnmat_descr(&mut d, m, n, ld, p, dt, order));
    (d, p, ld)
}

/// Reads back a dense matrix stored as `dnmat` stores it, as row-major values.
fn read_dense(p: *mut c_void, m: i64, n: i64, ld: i64, dt: u32, order: u32) -> Vec<C2> {
    let s = gvals(dt, p, (ld * if order == rocsparse_order_row { m } else { n }).max(1) as usize);
    let mut v = vec![[0.0; 2]; (m * n) as usize];
    for i in 0..m {
        for j in 0..n {
            v[(i * n + j) as usize] = s[(if order == rocsparse_order_row { i * ld + j } else { j * ld + i }) as usize];
        }
    }
    v
}

fn transpose(v: &[C2], m: i64, n: i64, cj: bool) -> Vec<C2> {
    let mut t = vec![[0.0; 2]; v.len()];
    for i in 0..m {
        for j in 0..n {
            let x = v[(i * n + j) as usize];
            t[(j * m + i) as usize] = if cj { conj(x) } else { x };
        }
    }
    t
}

fn matmul(a: &[C2], b: &[C2], m: i64, k: i64, n: i64) -> Vec<C2> {
    let mut c = vec![[0.0; 2]; (m * n) as usize];
    for i in 0..m {
        for t in 0..k {
            let x = a[(i * k + t) as usize];
            for j in 0..n {
                c[(i * n + j) as usize] = add(c[(i * n + j) as usize], mul(x, b[(t * n + j) as usize]));
            }
        }
    }
    c
}

/// op applied to a row-major m x n matrix: (values, rows, cols).
fn op(v: &[C2], m: i64, n: i64, o: u32) -> (Vec<C2>, i64, i64) {
    if o == rocsparse_operation_none {
        (v.to_vec(), m, n)
    } else {
        (transpose(v, m, n, o == rocsparse_operation_conjugate_transpose), n, m)
    }
}

fn axpby(alpha: C2, x: &[C2], beta: C2, y: &[C2]) -> Vec<C2> {
    x.iter().zip(y).map(|(&x, &y)| add(mul(alpha, x), mul(beta, y))).collect()
}

fn scalar(dt: u32, v: C2) -> Vec<u8> {
    enc(dt, &[v])
}

fn device_mode(h: rocsparse_handle, on: bool) {
    let mode = if on {
        rocsparse_pointer_mode_::rocsparse_pointer_mode_device
    } else {
        rocsparse_pointer_mode_::rocsparse_pointer_mode_host
    };
    ok!(rocsparse_set_pointer_mode(h, mode));
}

/// A scalar argument: host bytes, or device memory in device mode.
fn sarg(dt: u32, v: C2, device: bool, keep: &mut Vec<Vec<u8>>) -> *const c_void {
    let b = scalar(dt, v);
    if device {
        return devb(&b);
    }
    keep.push(b);
    keep.last().unwrap().as_ptr().cast()
}

// --- SpMV ---

/// y = alpha op(A) x + beta y with A in `fmt`, through rocsparse_spmv (or v2 when `v2`).
fn spmv_case(
    fmt: Fmt,
    (ot, jt): (u32, u32),
    base: i64,
    trans: u32,
    tc: u32,
    ta: u32,
    tx: u32,
    ty: u32,
    device: bool,
    v2: bool,
    seed: u64,
) {
    let Some(h) = setup() else { return };
    let cx = complex(tc);
    let a = Ent::random(12, 10, 0.3, complex(ta), seed);
    let mut r = Rng::new(seed + 7);
    let (rows, cols) = if trans == rocsparse_operation_none { (a.m, a.n) } else { (a.n, a.m) };
    let x: Vec<C2> = (0..cols).map(|_| val(&mut r, complex(tx))).collect();
    let y: Vec<C2> = (0..rows).map(|_| val(&mut r, complex(ty))).collect();
    let (alpha, beta) = if cx { ([2.0, 1.0], [-1.0, 1.0]) } else { ([2.0, 0.0], [-1.0, 0.0]) };
    let d = make(&a, fmt, ot, jt, base, ta);
    let (px, py) = (dvals(tx, &x), dvals(ty, &y));
    let (mut dx, mut dy) = (null_mut(), null_mut());
    ok!(rocsparse_create_dnvec_descr(&mut dx, cols, px, tx));
    ok!(rocsparse_create_dnvec_descr(&mut dy, rows, py, ty));
    device_mode(h, device);
    let mut keep = Vec::new();
    let (pa, pb) = (sarg(tc, alpha, device, &mut keep), sarg(tc, beta, device, &mut keep));
    let mut size = 0usize;
    if v2 {
        let mut sd = null_mut();
        ok!(rocsparse_create_spmv_descr(&mut sd));
        let alg = 0u32;
        let set = |input: u32, v: &u32| unsafe {
            rocsparse_spmv_set_input(h, sd, input, (v as *const u32).cast(), 4, null_mut())
        };
        use rocsparse_spmv_input_::*;
        assert_eq!(set(rocsparse_spmv_input_alg, &alg), 0);
        assert_eq!(set(rocsparse_spmv_input_operation, &trans), 0);
        assert_eq!(set(rocsparse_spmv_input_scalar_datatype, &tc), 0);
        assert_eq!(set(rocsparse_spmv_input_compute_datatype, &tc), 0);
        use rocsparse_v2_spmv_stage_::*;
        ok!(rocsparse_v2_spmv_buffer_size(h, sd, d, dx, dy, rocsparse_v2_spmv_stage_analysis, &mut size, null_mut()));
        let buf = zeros(size);
        // Compute before analysis is refused.
        let s = unsafe {
            rocsparse_v2_spmv(h, sd, pa, d, dx, pb, dy, rocsparse_v2_spmv_stage_compute, size, buf, null_mut())
        };
        assert_eq!(s, rocsparse_status_::rocsparse_status_invalid_value);
        ok!(rocsparse_v2_spmv(h, sd, pa, d, dx, pb, dy, rocsparse_v2_spmv_stage_analysis, size, buf, null_mut()));
        ok!(rocsparse_v2_spmv(h, sd, pa, d, dx, pb, dy, rocsparse_v2_spmv_stage_compute, size, buf, null_mut()));
        ok!(rocsparse_destroy_spmv_descr(sd));
    } else {
        use rocsparse_spmv_stage_::*;
        ok!(rocsparse_spmv(
            h,
            trans,
            pa,
            d,
            dx,
            pb,
            dy,
            tc,
            0,
            rocsparse_spmv_stage_buffer_size,
            &mut size,
            null_mut()
        ));
        let buf = zeros(size);
        ok!(rocsparse_spmv(h, trans, pa, d, dx, pb, dy, tc, 0, rocsparse_spmv_stage_preprocess, &mut size, buf));
        ok!(rocsparse_spmv(h, trans, pa, d, dx, pb, dy, tc, 0, rocsparse_spmv_stage_compute, &mut size, buf));
    }
    device_mode(h, false);
    let (opa, _, _) = op(&a.dense(), a.m, a.n, trans);
    let want = axpby(alpha, &matmul(&opa, &x, rows, cols, 1), beta, &y);
    close2(&gvals(ty, py, rows as usize), &want, tol(ty).max(tol(tc)), &format!("spmv {fmt:?} {ot} {jt} {trans} {tc}"));
    ok!(rocsparse_destroy_spmat_descr(d));
    ok!(rocsparse_destroy_handle(h));
}

#[test]
fn spmv_matches_the_cpu_for_every_format_type_and_operation() {
    let fmts = [Fmt::Coo, Fmt::Aos, Fmt::Csr, Fmt::Csc, Fmt::Ell, Fmt::Bsr(2, false), Fmt::Bsr(2, true)];
    let ops = [rocsparse_operation_none, rocsparse_operation_transpose, rocsparse_operation_conjugate_transpose];
    let mut seed = 1;
    for fmt in fmts {
        for (q, t) in TYPES.into_iter().enumerate() {
            let idx =
                if matches!(fmt, Fmt::Coo | Fmt::Aos | Fmt::Ell) { (IDX[q % 3].1, IDX[q % 3].1) } else { IDX[q % 3] };
            seed += 1;
            spmv_case(fmt, idx, (q % 2) as i64, ops[q % 3], t, t, t, t, q == 3, false, seed);
        }
    }
}

#[test]
fn spmv_v2_covers_sliced_ell_and_csr() {
    let mut seed = 100;
    for fmt in [Fmt::Sell(4), Fmt::Csr, Fmt::Coo] {
        for (q, t) in TYPES.into_iter().enumerate() {
            seed += 1;
            let idx = if fmt == Fmt::Coo { (I64, I64) } else { IDX[q % 3] };
            let trans = if fmt == Fmt::Sell(4) { rocsparse_operation_none } else { rocsparse_operation_transpose };
            spmv_case(fmt, idx, (q % 2) as i64, trans, t, t, t, t, q == 1, true, seed);
        }
    }
}

#[test]
fn spmv_mixed_precisions() {
    use rocsparse_datatype_::*;
    let f32_ = rocsparse_datatype_f32_r;
    let cases = [
        (f32_, rocsparse_datatype_f16_r, rocsparse_datatype_f16_r, f32_),
        (f32_, rocsparse_datatype_f16_r, rocsparse_datatype_f16_r, rocsparse_datatype_f16_r),
        (f32_, rocsparse_datatype_bf16_r, rocsparse_datatype_bf16_r, rocsparse_datatype_bf16_r),
        (f32_, rocsparse_datatype_i8_r, rocsparse_datatype_i8_r, f32_),
        (rocsparse_datatype_i32_r, rocsparse_datatype_i8_r, rocsparse_datatype_i8_r, rocsparse_datatype_i32_r),
        (rocsparse_datatype_f64_r, f32_, rocsparse_datatype_f64_r, rocsparse_datatype_f64_r),
        (rocsparse_datatype_f32_c, f32_, rocsparse_datatype_f32_c, rocsparse_datatype_f32_c),
    ];
    for (q, (tc, ta, tx, ty)) in cases.into_iter().enumerate() {
        spmv_case(Fmt::Csr, IDX[q % 3], 0, rocsparse_operation_none, tc, ta, tx, ty, false, false, 200 + q as u64);
        spmv_case(Fmt::Ell, (I32, I32), 1, rocsparse_operation_transpose, tc, ta, tx, ty, false, false, 210 + q as u64);
    }
}

#[test]
fn spmv_symmetric_uses_both_triangles() {
    let Some(h) = setup() else { return };
    let t = rocsparse_datatype_f64_r;
    let full = Ent::random(8, 8, 0.4, false, 5);
    let lower = Ent { m: 8, n: 8, e: full.e.iter().copied().filter(|x| x.0 >= x.1).collect() };
    let d = make(&lower, Fmt::Csr, I32, I32, 0, t);
    let ty = rocsparse_spmat_attribute_::rocsparse_spmat_matrix_type;
    let sym = rocsparse_matrix_type_::rocsparse_matrix_type_symmetric;
    ok!(rocsparse_spmat_set_attribute(d, ty, (&sym as *const u32).cast(), 4));
    let x: Vec<C2> = (0..8).map(|i| [i as f64 - 3.0, 0.0]).collect();
    let (px, py) = (dvals(t, &x), dvals(t, &[[0.0; 2]; 8]));
    let (mut dx, mut dy) = (null_mut(), null_mut());
    ok!(rocsparse_create_dnvec_descr(&mut dx, 8, px, t));
    ok!(rocsparse_create_dnvec_descr(&mut dy, 8, py, t));
    let (one, zero) = (1.0f64, 0.0f64);
    let mut size = 1usize;
    let (pa, pb) = ((&one as *const f64).cast(), (&zero as *const f64).cast());
    ok!(rocsparse_spmv(
        h,
        rocsparse_operation_none,
        pa,
        d,
        dx,
        pb,
        dy,
        t,
        0,
        rocsparse_spmv_stage_::rocsparse_spmv_stage_compute,
        &mut size,
        zeros(4)
    ));
    let mut sym_dense = lower.dense();
    for &(i, j, v) in &lower.e {
        if i != j {
            sym_dense[(j * 8 + i) as usize] = v;
        }
    }
    close2(&gvals(t, py, 8), &matmul(&sym_dense, &x, 8, 8, 1), 1e-12, "symmetric spmv");
    ok!(rocsparse_destroy_handle(h));
}

#[test]
fn spmv_statuses() {
    let Some(h) = setup() else { return };
    let t = rocsparse_datatype_f32_r;
    let a = Ent::random(6, 6, 0.4, false, 3);
    let (dsell, dcsr) = (make(&a, Fmt::Sell(2), I32, I32, 0, t), make(&a, Fmt::Csr, I32, I32, 0, t));
    let (mut dx, mut dy) = (null_mut(), null_mut());
    ok!(rocsparse_create_dnvec_descr(&mut dx, 6, zeros(24), t));
    ok!(rocsparse_create_dnvec_descr(&mut dy, 6, zeros(24), t));
    let one = 1.0f32;
    let p = (&one as *const f32).cast::<c_void>();
    let mut size = 0usize;
    use rocsparse_spmv_alg_::*;
    use rocsparse_spmv_stage_::*;
    use rocsparse_status_::*;
    let none = rocsparse_operation_none;
    let call = |d, alpha, ct, alg, size: *mut usize| unsafe {
        rocsparse_spmv(h, none, alpha, d, dx, p, dy, ct, alg, rocsparse_spmv_stage_buffer_size, size, null_mut())
    };
    assert_eq!(call(dsell, p, t, rocsparse_spmv_alg_default, &mut size), rocsparse_status_not_implemented);
    assert_eq!(call(dcsr, p, t, rocsparse_spmv_alg_coo, &mut size), rocsparse_status_invalid_value);
    assert_eq!(call(dcsr, null(), t, rocsparse_spmv_alg_default, &mut size), rocsparse_status_invalid_pointer);
    assert_eq!(call(dcsr, p, t, rocsparse_spmv_alg_default, null_mut()), rocsparse_status_invalid_pointer);
    assert_eq!(call(dcsr, p, 999, rocsparse_spmv_alg_default, &mut size), rocsparse_status_invalid_value);
    let s = unsafe {
        rocsparse_spmv(
            h,
            none,
            p,
            dcsr,
            dx,
            p,
            dy,
            rocsparse_datatype_f64_r,
            0,
            rocsparse_spmv_stage_compute,
            &mut size,
            zeros(4),
        )
    };
    assert_eq!(s, rocsparse_status_invalid_value, "f32 data with f64 compute is no precision rocSPARSE has");
    // An empty matrix scales y by beta.
    let e = Ent { m: 4, n: 4, e: vec![] };
    let de = make(&e, Fmt::Csr, I32, I32, 0, t);
    let py = dvals(t, &[[1.0, 0.0], [2.0, 0.0], [3.0, 0.0], [4.0, 0.0]]);
    let mut dy4 = null_mut();
    ok!(rocsparse_create_dnvec_descr(&mut dy4, 4, py, t));
    let two = 2.0f32;
    let pb = (&two as *const f32).cast::<c_void>();
    ok!(rocsparse_spmv(h, none, p, de, dx, pb, dy4, t, 0, rocsparse_spmv_stage_compute, &mut size, zeros(4)));
    close2(&gvals(t, py, 4), &[[2.0, 0.0], [4.0, 0.0], [6.0, 0.0], [8.0, 0.0]], 0.0, "empty spmv");
    ok!(rocsparse_destroy_handle(h));
}

// --- SpMM ---

fn spmm_case(
    fmt: Fmt,
    idx: (u32, u32),
    base: i64,
    ta: u32,
    tb: u32,
    ob: u32,
    oc: u32,
    t: u32,
    device: bool,
    seed: u64,
) {
    let Some(h) = setup() else { return };
    let cx = complex(t);
    let a = Ent::random(8, 6, 0.4, cx, seed);
    let n = 5;
    let (opa, m, k) = op(&a.dense(), a.m, a.n, ta);
    let mut r = Rng::new(seed + 1);
    let (br, bc) = if tb == rocsparse_operation_none { (k, n) } else { (n, k) };
    let b: Vec<C2> = (0..br * bc).map(|_| val(&mut r, cx)).collect();
    let c: Vec<C2> = (0..m * n).map(|_| val(&mut r, cx)).collect();
    let (alpha, beta) = if cx { ([1.0, -1.0], [2.0, 1.0]) } else { ([3.0, 0.0], [-2.0, 0.0]) };
    let d = make(&a, fmt, idx.0, idx.1, base, t);
    let (db, _, _) = dnmat(br, bc, &b, t, ob);
    let (dc, pc, ldc) = dnmat(m, n, &c, t, oc);
    device_mode(h, device);
    let mut keep = Vec::new();
    let (pa, pbeta) = (sarg(t, alpha, device, &mut keep), sarg(t, beta, device, &mut keep));
    use rocsparse_spmm_stage_::*;
    let mut size = 0usize;
    ok!(rocsparse_spmm(h, ta, tb, pa, d, db, pbeta, dc, t, 0, rocsparse_spmm_stage_buffer_size, &mut size, null_mut()));
    let buf = zeros(size);
    ok!(rocsparse_spmm(h, ta, tb, pa, d, db, pbeta, dc, t, 0, rocsparse_spmm_stage_preprocess, &mut size, buf));
    ok!(rocsparse_spmm(h, ta, tb, pa, d, db, pbeta, dc, t, 0, rocsparse_spmm_stage_compute, &mut size, buf));
    device_mode(h, false);
    let (opb, _, _) = op(&b, br, bc, tb);
    let want = axpby(alpha, &matmul(&opa, &opb, m, k, n), beta, &c);
    close2(&read_dense(pc, m, n, ldc, t, oc), &want, tol(t), &format!("spmm {fmt:?} {ta} {tb} {ob} {oc} {t}"));
    ok!(rocsparse_destroy_handle(h));
}

#[test]
fn spmm_matches_the_cpu() {
    let mut seed = 300;
    let ops = [rocsparse_operation_none, rocsparse_operation_transpose, rocsparse_operation_conjugate_transpose];
    for fmt in [Fmt::Csr, Fmt::Csc, Fmt::Coo, Fmt::Bsr(2, true), Fmt::Bell(2)] {
        for (q, t) in TYPES.into_iter().enumerate() {
            seed += 1;
            let idx = if matches!(fmt, Fmt::Coo | Fmt::Bell(_)) { (IDX[q % 3].1, IDX[q % 3].1) } else { IDX[q % 3] };
            let ta = if matches!(fmt, Fmt::Bsr(..) | Fmt::Bell(_)) { rocsparse_operation_none } else { ops[q % 3] };
            let (ob, oc) = (
                [rocsparse_order_row, rocsparse_order_column][q % 2],
                [rocsparse_order_column, rocsparse_order_row][q / 2 % 2],
            );
            spmm_case(fmt, idx, (q % 2) as i64, ta, ops[(q + 1) % 3], ob, oc, t, q == 2, seed);
        }
    }
    let f32_ = rocsparse_datatype_f32_r;
    spmm_case(Fmt::Csr, (I32, I32), 0, rocsparse_operation_none, rocsparse_operation_none, 0, 1, f32_, false, 390);
}

#[test]
fn spmm_batches_share_a() {
    let Some(h) = setup() else { return };
    let t = rocsparse_datatype_f64_r;
    let a = Ent::random(6, 4, 0.5, false, 11);
    let d = make(&a, Fmt::Csr, I32, I32, 0, t);
    let (n, batches) = (3, 2);
    let mut r = Rng::new(12);
    let b: Vec<C2> = (0..4 * n * batches).map(|_| val(&mut r, false)).collect();
    let pb = dvals(t, &b);
    let pc = zeros(8 * 6 * n as usize * batches as usize);
    let (mut db, mut dc) = (null_mut(), null_mut());
    ok!(rocsparse_create_dnmat_descr(&mut db, 4, n, n, pb, t, rocsparse_order_row));
    ok!(rocsparse_dnmat_set_strided_batch(db, batches as i32, 4 * n));
    ok!(rocsparse_create_dnmat_descr(&mut dc, 6, n, n, pc, t, rocsparse_order_row));
    ok!(rocsparse_dnmat_set_strided_batch(dc, batches as i32, 6 * n));
    let (one, zero) = (1.0f64, 0.0f64);
    let (pa, pz) = ((&one as *const f64).cast(), (&zero as *const f64).cast());
    let none = rocsparse_operation_none;
    let mut size = 0;
    ok!(rocsparse_spmm(
        h,
        none,
        none,
        pa,
        d,
        db,
        pz,
        dc,
        t,
        0,
        rocsparse_spmm_stage_::rocsparse_spmm_stage_compute,
        &mut size,
        zeros(4)
    ));
    let got = gvals(t, pc, (6 * n * batches) as usize);
    for q in 0..batches as usize {
        let want = matmul(&a.dense(), &b[q * 12..(q + 1) * 12], 6, 4, n);
        close2(&got[q * 18..(q + 1) * 18], &want, 1e-12, "batched spmm");
    }
    // Batch counts that do not pair are refused.
    ok!(rocsparse_dnmat_set_strided_batch(dc, 3, 6 * n));
    let s = unsafe {
        rocsparse_spmm(
            h,
            none,
            none,
            pa,
            d,
            db,
            pz,
            dc,
            t,
            0,
            rocsparse_spmm_stage_::rocsparse_spmm_stage_compute,
            &mut size,
            zeros(4),
        )
    };
    assert_eq!(s, rocsparse_status_::rocsparse_status_invalid_value);
    ok!(rocsparse_destroy_handle(h));
}

// --- SDDMM ---

fn sddmm_case(fmt: Fmt, idx: (u32, u32), base: i64, ta: u32, tb: u32, order: u32, t: u32, seed: u64) {
    let Some(h) = setup() else { return };
    let cx = complex(t);
    let c = Ent::random(7, 6, 0.4, cx, seed);
    let k = 4;
    let mut r = Rng::new(seed + 3);
    let (ar, ac) = if ta == rocsparse_operation_none { (7, k) } else { (k, 7) };
    let (br, bc) = if tb == rocsparse_operation_none { (k, 6) } else { (6, k) };
    let a: Vec<C2> = (0..ar * ac).map(|_| val(&mut r, cx)).collect();
    let b: Vec<C2> = (0..br * bc).map(|_| val(&mut r, cx)).collect();
    let (da, _, _) = dnmat(ar, ac, &a, t, order);
    let (db, _, _) = dnmat(br, bc, &b, t, 1 - order);
    let dc = make(&c, fmt, idx.0, idx.1, base, t);
    let (alpha, beta) = ([2.0, 0.0], [-1.0, 0.0]);
    let mut keep = Vec::new();
    let (pa, pb) = (sarg(t, alpha, false, &mut keep), sarg(t, beta, false, &mut keep));
    let mut size = 0usize;
    ok!(rocsparse_sddmm_buffer_size(h, ta, tb, pa, da, db, pb, dc, t, 0, &mut size));
    let buf = zeros(size);
    ok!(rocsparse_sddmm_preprocess(h, ta, tb, pa, da, db, pb, dc, t, 0, buf));
    ok!(rocsparse_sddmm(h, ta, tb, pa, da, db, pb, dc, t, 0, buf));
    let (opa, _, _) = op(&a, ar, ac, ta);
    let (opb, _, _) = op(&b, br, bc, tb);
    let ab = matmul(&opa, &opb, 7, k, 6);
    // The values in C's own order.
    let (mut vals, mut want) = (Vec::new(), Vec::new());
    let mut e = c.e.clone();
    if fmt == Fmt::Csc {
        e.sort_by_key(|x| (x.1, x.0));
    }
    let mut nvals = e.len();
    let p = get_values_ptr(dc, &mut nvals, fmt);
    for &(i, j, v) in &e {
        vals.push(v);
        want.push(add(mul(alpha, ab[(i * 6 + j) as usize]), mul(beta, v)));
    }
    let got = gvals(t, p, nvals);
    let got: Vec<C2> = if fmt == Fmt::Ell { ell_order(&c, &got) } else { got };
    close2(&got, &want, tol(t), &format!("sddmm {fmt:?} {ta} {tb}"));
    ok!(rocsparse_destroy_handle(h));
}

/// The values array of a descriptor (`n`: its length, set for ELL).
fn get_values_ptr(d: rocsparse_spmat_descr, n: &mut usize, fmt: Fmt) -> *mut c_void {
    let mut v = null_mut();
    ok!(rocsparse_spmat_get_values(d, &mut v));
    if fmt == Fmt::Ell {
        let (mut r, mut c, mut nnz) = (0, 0, 0);
        ok!(rocsparse_spmat_get_size(d, &mut r, &mut c, &mut nnz));
        *n = nnz as usize;
    }
    v
}

/// ELL values (column major, padded) in row-major entry order.
fn ell_order(c: &Ent, v: &[C2]) -> Vec<C2> {
    let mut fill = vec![0; c.m as usize];
    c.e.iter()
        .map(|&(i, _, _)| {
            let k = fill[i as usize] * c.m + i;
            fill[i as usize] += 1;
            v[k as usize]
        })
        .collect()
}

#[test]
fn sddmm_matches_the_cpu() {
    let mut seed = 400;
    let ops = [rocsparse_operation_none, rocsparse_operation_transpose];
    for fmt in [Fmt::Csr, Fmt::Csc, Fmt::Coo, Fmt::Aos, Fmt::Ell] {
        for (q, t) in TYPES.into_iter().enumerate() {
            seed += 1;
            let idx =
                if matches!(fmt, Fmt::Coo | Fmt::Aos | Fmt::Ell) { (IDX[q % 3].1, IDX[q % 3].1) } else { IDX[q % 3] };
            sddmm_case(fmt, idx, (q % 2) as i64, ops[q % 2], ops[q / 2 % 2], (q % 2) as u32, t, seed);
        }
    }
    let Some(h) = setup() else { return };
    let t = rocsparse_datatype_f32_r;
    let c = make(&Ent::random(4, 4, 0.5, false, 1), Fmt::Bsr(2, false), I32, I32, 0, t);
    let (da, _, _) = dnmat(8, 2, &[[1.0, 0.0]; 16], t, 0);
    let one = 1.0f32;
    let p = (&one as *const f32).cast::<c_void>();
    let mut size = 0;
    let none = rocsparse_operation_none;
    let s = unsafe { rocsparse_sddmm_buffer_size(h, none, none, p, da, da, p, c, t, 0, &mut size) };
    assert_eq!(s, rocsparse_status_::rocsparse_status_not_implemented);
    let ct = rocsparse_operation_conjugate_transpose;
    let s = unsafe { rocsparse_sddmm_buffer_size(h, ct, none, p, da, da, p, c, t, 0, &mut size) };
    assert_eq!(s, rocsparse_status_::rocsparse_status_not_implemented);
    ok!(rocsparse_destroy_handle(h));
}

// --- dense conversions ---

/// The dense matrix of a CSR, CSC, COO or blocked ELL descriptor's arrays, read back.
fn read_sparse(d: rocsparse_spmat_descr, fmt: Fmt, m: i64, n: i64, ot: u32, jt: u32, dt: u32, base: i64) -> Vec<C2> {
    let mut out = vec![[0.0; 2]; (m * n) as usize];
    match fmt {
        Fmt::Csr | Fmt::Csc => {
            let (mut r, mut c, mut nnz) = (0, 0, 0);
            ok!(rocsparse_spmat_get_size(d, &mut r, &mut c, &mut nnz));
            let (mut p, mut i, mut v) = (null_mut(), null_mut(), null_mut());
            let (mut a, mut b, mut bs, mut t) = (0, 0, 0, 0);
            if fmt == Fmt::Csr {
                ok!(rocsparse_csr_get(
                    d, &mut r, &mut c, &mut nnz, &mut p, &mut i, &mut v, &mut a, &mut b, &mut bs, &mut t
                ));
            } else {
                ok!(rocsparse_csc_get(
                    d, &mut r, &mut c, &mut nnz, &mut p, &mut i, &mut v, &mut a, &mut b, &mut bs, &mut t
                ));
            }
            let lines = if fmt == Fmt::Csr { m } else { n };
            let (p, i, v) = (gidx(ot, p, lines as usize + 1), gidx(jt, i, nnz as usize), gvals(dt, v, nnz as usize));
            for l in 0..lines as usize {
                for k in (p[l] - base) as usize..(p[l + 1] - base) as usize {
                    let (rr, cc) = if fmt == Fmt::Csr { (l as i64, i[k] - base) } else { (i[k] - base, l as i64) };
                    out[(rr * n + cc) as usize] = v[k];
                }
            }
        }
        Fmt::Coo => {
            let (mut r, mut c, mut nnz) = (0, 0, 0);
            let (mut ri, mut ci, mut v) = (null_mut(), null_mut(), null_mut());
            let (mut it, mut bs, mut t) = (0, 0, 0);
            ok!(rocsparse_coo_get(d, &mut r, &mut c, &mut nnz, &mut ri, &mut ci, &mut v, &mut it, &mut bs, &mut t));
            let (ri, ci, v) = (gidx(jt, ri, nnz as usize), gidx(jt, ci, nnz as usize), gvals(dt, v, nnz as usize));
            for k in 0..nnz as usize {
                out[((ri[k] - base) * n + ci[k] - base) as usize] = v[k];
            }
        }
        Fmt::Bell(bd) => {
            let (mut r, mut c, mut dir, mut bdim, mut ec) = (0, 0, 0, 0, 0);
            let (mut ind, mut v, mut it, mut bs, mut t) = (null_mut(), null_mut(), 0, 0, 0);
            ok!(rocsparse_bell_get(
                d, &mut r, &mut c, &mut dir, &mut bdim, &mut ec, &mut ind, &mut v, &mut it, &mut bs, &mut t
            ));
            let w = ec / bd;
            let (ind, v) = (gidx(jt, ind, (m / bd * w) as usize), gvals(dt, v, (m * ec) as usize));
            for row in 0..m {
                for q in 0..ec {
                    let bc = ind[((row / bd) * w + q / bd) as usize] - base;
                    if bc >= 0 {
                        out[(row * n + bc * bd + q % bd) as usize] = v[(row * ec + q) as usize];
                    }
                }
            }
        }
        _ => unreachable!(),
    }
    out
}

#[test]
fn dense_to_sparse_and_back() {
    let mut seed = 500;
    for fmt in [Fmt::Csr, Fmt::Csc, Fmt::Coo, Fmt::Bell(2)] {
        for (q, t) in TYPES.into_iter().chain([rocsparse_datatype_f16_r]).enumerate() {
            seed += 1;
            let Some(h) = setup() else { return };
            let (ot, jt) =
                if matches!(fmt, Fmt::Coo | Fmt::Bell(_)) { (IDX[q % 3].1, IDX[q % 3].1) } else { IDX[q % 3] };
            let base = (q % 2) as i64;
            let a = Ent::random(8, 6, 0.3, complex(t), seed);
            let order = (q % 2) as u32;
            let (da, _, _) = dnmat(8, 6, &a.dense(), t, order);
            // An empty descriptor of the format, filled in by the stages.
            let mut d = null_mut();
            let (m, n, b) = (8, 6, base as u32);
            match fmt {
                Fmt::Csr => {
                    ok!(rocsparse_create_csr_descr(&mut d, m, n, 0, zeros(8 * 9), null_mut(), null_mut(), ot, jt, b, t))
                }
                Fmt::Csc => {
                    ok!(rocsparse_create_csc_descr(&mut d, m, n, 0, zeros(8 * 7), null_mut(), null_mut(), ot, jt, b, t))
                }
                Fmt::Coo => {
                    ok!(rocsparse_create_coo_descr(&mut d, m, n, 0, null_mut(), null_mut(), null_mut(), jt, b, t))
                }
                _ => ok!(rocsparse_create_bell_descr(&mut d, m, n, 0, 2, 0, null_mut(), null_mut(), jt, b, t)),
            }
            let mut size = 0usize;
            ok!(rocsparse_dense_to_sparse(h, da, d, 0, &mut size, null_mut()));
            let buf = zeros(size);
            ok!(rocsparse_dense_to_sparse(h, da, d, 0, null_mut(), buf));
            let nnz = a.e.len() as i64;
            match fmt {
                Fmt::Bell(bd) => {
                    let (mut r, mut c, mut dir, mut bdim, mut ec) = (0, 0, 0, 0, 0);
                    let (mut ind, mut v, mut it, mut bs, mut tt) = (null_mut(), null_mut(), 0, 0, 0);
                    ok!(rocsparse_bell_get(
                        d, &mut r, &mut c, &mut dir, &mut bdim, &mut ec, &mut ind, &mut v, &mut it, &mut bs, &mut tt
                    ));
                    let w = blocks_of(&a, bd).iter().map(|x| x.len() as i64).max().unwrap();
                    assert_eq!(ec, w * bd, "blocked ELL columns");
                    let (ip, vp) = (zeros(8 * (m / bd * w) as usize), zeros(16 * (m * ec) as usize));
                    ok!(rocsparse_destroy_spmat_descr(d));
                    ok!(rocsparse_create_bell_descr(&mut d, m, n, 0, bd, ec, ip, vp, jt, b, t));
                }
                _ => {
                    let (mut r, mut c, mut z) = (0, 0, 0);
                    ok!(rocsparse_spmat_get_size(d, &mut r, &mut c, &mut z));
                    assert_eq!(z, nnz, "{fmt:?} nnz");
                    let (ip, vp, rp) = (zeros(8 * nnz as usize), zeros(16 * nnz as usize), zeros(8 * nnz as usize));
                    match fmt {
                        Fmt::Csr => ok!(rocsparse_csr_set_pointers(d, get_ptr(d, fmt), ip, vp)),
                        Fmt::Csc => ok!(rocsparse_csc_set_pointers(d, get_ptr(d, fmt), ip, vp)),
                        _ => ok!(rocsparse_coo_set_pointers(d, rp, ip, vp)),
                    }
                }
            }
            ok!(rocsparse_dense_to_sparse(h, da, d, 0, &mut size, buf));
            if fmt == Fmt::Coo || fmt == Fmt::Csr || fmt == Fmt::Csc {
                // Back to a dense matrix of the other order.
                let (dd, pd, ld) = dnmat(8, 6, &vec![[9.0, 0.0]; 48], t, 1 - order);
                let mut size2 = 0usize;
                ok!(rocsparse_sparse_to_dense(h, d, dd, 0, &mut size2, null_mut()));
                ok!(rocsparse_sparse_to_dense(h, d, dd, 0, &mut size2, zeros(size2)));
                close2(&read_dense(pd, 8, 6, ld, t, 1 - order), &a.dense(), 0.0, &format!("sparse_to_dense {fmt:?}"));
            }
            close2(
                &read_sparse(d, fmt, m, n, ot, jt, t, base),
                &a.dense(),
                0.0,
                &format!("dense_to_sparse {fmt:?} {t}"),
            );
            ok!(rocsparse_destroy_handle(h));
        }
    }
}

/// The offsets array of a CSR or CSC descriptor.
fn get_ptr(d: rocsparse_spmat_descr, fmt: Fmt) -> *mut c_void {
    let (mut r, mut c, mut nnz) = (0, 0, 0);
    let (mut p, mut i, mut v) = (null_mut(), null_mut(), null_mut());
    let (mut a, mut b, mut bs, mut t) = (0, 0, 0, 0);
    if fmt == Fmt::Csr {
        ok!(rocsparse_csr_get(d, &mut r, &mut c, &mut nnz, &mut p, &mut i, &mut v, &mut a, &mut b, &mut bs, &mut t));
    } else {
        ok!(rocsparse_csc_get(d, &mut r, &mut c, &mut nnz, &mut p, &mut i, &mut v, &mut a, &mut b, &mut bs, &mut t));
    }
    p
}

#[test]
fn dense_conversion_statuses() {
    let Some(h) = setup() else { return };
    let t = rocsparse_datatype_f32_r;
    let (da, _, _) = dnmat(2, 2, &[[1.0, 0.0]; 4], t, 0);
    let d = make(&Ent::random(2, 2, 1.0, false, 1), Fmt::Ell, I32, I32, 0, t);
    let mut size = 0;
    use rocsparse_status_::*;
    assert_eq!(
        unsafe { rocsparse_dense_to_sparse(h, da, d, 0, null_mut(), null_mut()) },
        rocsparse_status_invalid_pointer
    );
    assert_eq!(
        unsafe { rocsparse_dense_to_sparse(h, da, d, 0, &mut size, null_mut()) },
        rocsparse_status_not_implemented
    );
    assert_eq!(
        unsafe { rocsparse_sparse_to_dense(h, d, da, 0, &mut size, zeros(4)) },
        rocsparse_status_not_implemented
    );
    let di8 = make(&Ent::random(2, 2, 1.0, false, 1), Fmt::Csr, I32, I32, 0, rocsparse_datatype_i8_r);
    assert_eq!(
        unsafe { rocsparse_sparse_to_dense(h, di8, da, 0, &mut size, null_mut()) },
        rocsparse_status_invalid_value
    );
    ok!(rocsparse_destroy_handle(h));
}

// --- SpGEMM ---

fn spgemm_case(fmt: Fmt, (ot, jt): (u32, u32), base: i64, t: u32, split: bool, device: bool, seed: u64) {
    let Some(h) = setup() else { return };
    let cx = complex(t);
    let (a, b, dd) = (
        Ent::random(8, 6, 0.3, cx, seed),
        Ent::random(6, 10, 0.3, cx, seed + 1),
        Ent::random(8, 10, 0.2, cx, seed + 2),
    );
    let (da, db, ddd) =
        (make(&a, fmt, ot, jt, base, t), make(&b, fmt, ot, jt, base, t), make(&dd, fmt, ot, jt, base, t));
    let (m, n) = (8, 10);
    let mut dc = null_mut();
    let bd = if let Fmt::Bsr(bd, _) = fmt { bd } else { 1 };
    let cp = zeros(8 * (m / bd + 1) as usize);
    let cbase = 1 - base;
    let dircol = matches!(fmt, Fmt::Bsr(_, true)) as u32;
    if fmt == Fmt::Csr {
        ok!(rocsparse_create_csr_descr(&mut dc, m, n, 0, cp, null_mut(), null_mut(), ot, jt, cbase as u32, t));
    } else {
        ok!(rocsparse_create_bsr_descr(
            &mut dc,
            m / bd,
            n / bd,
            0,
            dircol,
            bd,
            cp,
            null_mut(),
            null_mut(),
            ot,
            jt,
            cbase as u32,
            t
        ));
    }
    let (alpha, beta) = if cx { ([1.0, 2.0], [-1.0, 0.0]) } else { ([2.0, 0.0], [-1.0, 0.0]) };
    device_mode(h, device);
    let mut keep = Vec::new();
    let (pa, pb) = (sarg(t, alpha, device, &mut keep), sarg(t, beta, device, &mut keep));
    use rocsparse_spgemm_stage_::*;
    let none = rocsparse_operation_none;
    let mut size = 0usize;
    ok!(rocsparse_spgemm(
        h,
        none,
        none,
        pa,
        da,
        db,
        pb,
        ddd,
        dc,
        t,
        0,
        rocsparse_spgemm_stage_buffer_size,
        &mut size,
        null_mut()
    ));
    let buf = zeros(size);
    ok!(rocsparse_spgemm(h, none, none, pa, da, db, pb, ddd, dc, t, 0, rocsparse_spgemm_stage_nnz, &mut size, buf));
    let (mut r, mut c, mut nnz) = (0, 0, 0);
    ok!(rocsparse_spmat_get_size(dc, &mut r, &mut c, &mut nnz));
    let (ci, cv) = (zeros(8 * nnz as usize), zeros(16 * (nnz * bd * bd) as usize));
    if fmt == Fmt::Csr {
        ok!(rocsparse_csr_set_pointers(dc, cp, ci, cv));
    } else {
        ok!(rocsparse_bsr_set_pointers(dc, cp, ci, cv));
    }
    if split {
        ok!(rocsparse_spgemm(
            h,
            none,
            none,
            pa,
            da,
            db,
            pb,
            ddd,
            dc,
            t,
            0,
            rocsparse_spgemm_stage_symbolic,
            &mut size,
            buf
        ));
        ok!(rocsparse_spgemm(
            h,
            none,
            none,
            pa,
            da,
            db,
            pb,
            ddd,
            dc,
            t,
            0,
            rocsparse_spgemm_stage_numeric,
            &mut size,
            buf
        ));
    } else {
        ok!(rocsparse_spgemm(
            h,
            none,
            none,
            pa,
            da,
            db,
            pb,
            ddd,
            dc,
            t,
            0,
            rocsparse_spgemm_stage_compute,
            &mut size,
            buf
        ));
    }
    device_mode(h, false);
    let want = axpby(alpha, &matmul(&a.dense(), &b.dense(), m, 6, n), beta, &dd.dense());
    // Read C back.
    let p = gidx(ot, cp, (m / bd + 1) as usize);
    let (i, v) = (gidx(jt, ci, nnz as usize), gvals(t, cv, (nnz * bd * bd) as usize));
    let mut got = vec![[0.0; 2]; (m * n) as usize];
    for br in 0..(m / bd) as usize {
        let row: Vec<i64> = i[(p[br] - cbase) as usize..(p[br + 1] - cbase) as usize].to_vec();
        assert!(row.windows(2).all(|w| w[0] < w[1]), "row {br} of C not sorted");
        for k in (p[br] - cbase) as usize..(p[br + 1] - cbase) as usize {
            let bc = i[k] - cbase;
            for e in 0..bd * bd {
                let (ri, cc) = if dircol == 1 { (e % bd, e / bd) } else { (e / bd, e % bd) };
                got[((br as i64 * bd + ri) * n + bc * bd + cc) as usize] = v[k * (bd * bd) as usize + e as usize];
            }
        }
    }
    close2(&got, &want, tol(t), &format!("spgemm {fmt:?} {ot} {jt} {t}"));
    ok!(rocsparse_destroy_handle(h));
}

#[test]
fn spgemm_matches_the_cpu() {
    let mut seed = 600;
    for (q, t) in TYPES.into_iter().enumerate() {
        seed += 3;
        spgemm_case(Fmt::Csr, IDX[q % 3], (q % 2) as i64, t, false, q == 0, seed);
        spgemm_case(Fmt::Csr, IDX[(q + 1) % 3], ((q + 1) % 2) as i64, t, true, q == 3, seed + 1);
        spgemm_case(Fmt::Bsr(2, q % 2 == 1), IDX[q % 3], 0, t, false, false, seed + 2);
    }
    // Half and brain float, which rocSPARSE's spgemm computes in too.
    for (q, t) in [rocsparse_datatype_f16_r, rocsparse_datatype_bf16_r].into_iter().enumerate() {
        seed += 3;
        spgemm_case(Fmt::Csr, IDX[q], q as i64, t, false, q == 1, seed);
        spgemm_case(Fmt::Csr, IDX[q + 1], 1 - q as i64, t, true, q == 0, seed + 1);
        spgemm_case(Fmt::Bsr(2, q == 0), IDX[2 - q], 0, t, false, false, seed + 2);
    }
}

#[test]
fn spgemm_statuses() {
    let Some(h) = setup() else { return };
    let t = rocsparse_datatype_f64_r;
    let a = Ent::random(4, 4, 0.5, false, 1);
    let (d, coo) = (make(&a, Fmt::Csr, I32, I32, 0, t), make(&a, Fmt::Coo, I32, I32, 0, t));
    let d64 = make(&a, Fmt::Csr, I64, I64, 0, t);
    let one = 1.0f64;
    let p = (&one as *const f64).cast::<c_void>();
    let mut size = 0usize;
    use rocsparse_spgemm_stage_::*;
    use rocsparse_status_::*;
    let (none, tr) = (rocsparse_operation_none, rocsparse_operation_transpose);
    let mut call = |ta, a, b, c, ct, st| unsafe {
        rocsparse_spgemm(h, ta, none, p, a, b, p, d, c, ct, 0, st, &mut size as *mut usize, null_mut())
    };
    assert_eq!(call(tr, d, d, d, t, rocsparse_spgemm_stage_buffer_size), rocsparse_status_not_implemented);
    assert_eq!(call(none, coo, coo, d, t, rocsparse_spgemm_stage_buffer_size), rocsparse_status_not_implemented);
    assert_eq!(call(none, d, d64, d, t, rocsparse_spgemm_stage_buffer_size), rocsparse_status_type_mismatch);
    assert_eq!(
        call(none, d, d, d, rocsparse_datatype_f32_r, rocsparse_spgemm_stage_buffer_size),
        rocsparse_status_not_implemented
    );
    assert_eq!(call(none, d, d, d, t, 9), rocsparse_status_invalid_value);
    // The integer types, which rocSPARSE's spgemm does not compute in either.
    for it in [rocsparse_datatype_i8_r, rocsparse_datatype_i32_r] {
        let di = make(&a, Fmt::Csr, I32, I32, 0, it);
        let one = enc(it, &[[1.0, 0.0]]);
        let p = one.as_ptr().cast::<c_void>();
        let st = rocsparse_spgemm_stage_buffer_size;
        let s = unsafe { rocsparse_spgemm(h, none, none, p, di, di, p, di, di, it, 0, st, &mut size, null_mut()) };
        assert_eq!(s, rocsparse_status_not_implemented, "spgemm of data type {it}");
    }
    ok!(rocsparse_destroy_handle(h));
}

// --- SpGEAM ---

fn spgeam_case((ot, jt): (u32, u32), base: i64, t: u32, split: bool, device: bool, seed: u64) {
    let Some(h) = setup() else { return };
    let cx = complex(t);
    let (a, b) = (Ent::random(9, 7, 0.3, cx, seed), Ent::random(9, 7, 0.3, cx, seed + 1));
    let (da, db) = (make(&a, Fmt::Csr, ot, jt, base, t), make(&b, Fmt::Csr, ot, jt, base, t));
    let (alpha, beta) = if cx { ([1.0, 1.0], [2.0, -1.0]) } else { ([3.0, 0.0], [-2.0, 0.0]) };
    let mut gd = null_mut();
    ok!(rocsparse_create_spgeam_descr(&mut gd));
    use rocsparse_spgeam_input_::*;
    use rocsparse_spgeam_stage_::*;
    let set = |input: u32, v: u32| unsafe {
        rocsparse_spgeam_set_input(h, gd, input, (&v as *const u32).cast(), 4, null_mut())
    };
    assert_eq!(set(rocsparse_spgeam_input_alg, 0), 0);
    assert_eq!(set(rocsparse_spgeam_input_scalar_datatype, t), 0);
    assert_eq!(set(rocsparse_spgeam_input_compute_datatype, t), 0);
    assert_eq!(set(rocsparse_spgeam_input_operation_A, rocsparse_operation_none), 0);
    assert_eq!(set(rocsparse_spgeam_input_operation_B, rocsparse_operation_none), 0);
    device_mode(h, device);
    let mut keep = Vec::new();
    let (pa, pb) = (sarg(t, alpha, device, &mut keep), sarg(t, beta, device, &mut keep));
    ok!(rocsparse_spgeam_set_input(
        h,
        gd,
        rocsparse_spgeam_input_scalar_alpha,
        pa,
        size_of::<*const c_void>(),
        null_mut()
    ));
    ok!(rocsparse_spgeam_set_input(
        h,
        gd,
        rocsparse_spgeam_input_scalar_beta,
        pb,
        size_of::<*const c_void>(),
        null_mut()
    ));
    let cbase = 1 - base;
    let cp = zeros(8 * 10);
    let mut dc = null_mut();
    ok!(rocsparse_create_csr_descr(&mut dc, 9, 7, 0, cp, null_mut(), null_mut(), ot, jt, cbase as u32, t));
    let mut size = 0usize;
    let first = if split { rocsparse_spgeam_stage_symbolic_analysis } else { rocsparse_spgeam_stage_analysis };
    // Without C in the analysis: C's offsets are kept until the compute stage.
    let c_at_analysis = if split { dc } else { null_mut() };
    ok!(rocsparse_spgeam_buffer_size(h, gd, da, db, c_at_analysis, first, &mut size, null_mut()));
    let buf = zeros(size);
    ok!(rocsparse_spgeam(h, gd, da, db, c_at_analysis, first, size, buf, null_mut()));
    let mut nnz = 0i64;
    ok!(rocsparse_spgeam_get_output(
        h,
        gd,
        rocsparse_spgeam_output_::rocsparse_spgeam_output_nnz,
        (&mut nnz as *mut i64).cast(),
        8,
        null_mut()
    ));
    let (ci, cv) = (zeros(8 * nnz as usize), zeros(16 * nnz as usize));
    ok!(rocsparse_csr_set_pointers(dc, cp, ci, cv));
    if split {
        ok!(rocsparse_spgeam(h, gd, da, db, dc, rocsparse_spgeam_stage_symbolic_compute, size, buf, null_mut()));
        ok!(rocsparse_spgeam(h, gd, da, db, dc, rocsparse_spgeam_stage_numeric_analysis, size, buf, null_mut()));
        ok!(rocsparse_spgeam(h, gd, da, db, dc, rocsparse_spgeam_stage_numeric_compute, size, buf, null_mut()));
    } else {
        let s = unsafe {
            rocsparse_spgeam(h, gd, da, db, dc, rocsparse_spgeam_stage_symbolic_compute, size, buf, null_mut())
        };
        assert_eq!(s, rocsparse_status_::rocsparse_status_invalid_value, "symbolic compute after analysis");
        ok!(rocsparse_spgeam(h, gd, da, db, dc, rocsparse_spgeam_stage_compute, size, buf, null_mut()));
    }
    device_mode(h, false);
    let want = axpby(alpha, &a.dense(), beta, &b.dense());
    close2(&read_sparse(dc, Fmt::Csr, 9, 7, ot, jt, t, cbase), &want, tol(t), &format!("spgeam {ot} {jt} {t}"));
    ok!(rocsparse_destroy_spgeam_descr(gd));
    ok!(rocsparse_destroy_handle(h));
}

#[test]
fn spgeam_matches_the_cpu() {
    for (q, t) in TYPES.into_iter().enumerate() {
        spgeam_case(IDX[q % 3], (q % 2) as i64, t, false, q == 1, 700 + q as u64);
        spgeam_case(IDX[(q + 2) % 3], ((q + 1) % 2) as i64, t, true, q == 2, 710 + q as u64);
    }
}

// --- sparse_to_sparse ---

fn s2s_case(from: Fmt, to: Fmt, (ot, jt): (u32, u32), base: i64, t: u32, permissive: bool, seed: u64) {
    let Some(h) = setup() else { return };
    let a = Ent::random(8, 6, 0.35, complex(t), seed);
    let src = make(&a, from, ot, jt, base, t);
    let (m, n, b) = (8i64, 6i64, base as u32);
    let mut dst = null_mut();
    let big = 8 * 16 * 64;
    match to {
        Fmt::Csr => {
            ok!(rocsparse_create_csr_descr(&mut dst, m, n, 0, zeros(8 * 9), zeros(big), zeros(big), ot, jt, b, t))
        }
        Fmt::Csc => {
            ok!(rocsparse_create_csc_descr(&mut dst, m, n, 0, zeros(8 * 7), zeros(big), zeros(big), ot, jt, b, t))
        }
        Fmt::Coo => ok!(rocsparse_create_coo_descr(&mut dst, m, n, 0, zeros(big), zeros(big), zeros(big), jt, b, t)),
        Fmt::Aos => ok!(rocsparse_create_coo_aos_descr(&mut dst, m, n, 0, zeros(big), zeros(big), jt, b, t)),
        Fmt::Ell => ok!(rocsparse_create_ell_descr(&mut dst, m, n, zeros(big), zeros(big), 0, jt, b, t)),
        Fmt::Bsr(bd, dc) => {
            ok!(rocsparse_create_bsr_descr(
                &mut dst,
                m / bd,
                n / bd,
                0,
                dc as u32,
                bd,
                zeros(8 * 9),
                zeros(big),
                zeros(big),
                ot,
                jt,
                b,
                t
            ))
        }
        _ => unreachable!(),
    }
    let mut sd = null_mut();
    ok!(rocsparse_create_sparse_to_sparse_descr(&mut sd, src, dst, 0));
    use rocsparse_sparse_to_sparse_stage_::*;
    let mut size = 0usize;
    if !permissive {
        let s = unsafe {
            rocsparse_sparse_to_sparse_buffer_size(
                h,
                sd,
                src,
                dst,
                rocsparse_sparse_to_sparse_stage_analysis,
                &mut size,
            )
        };
        if s == rocsparse_status_::rocsparse_status_not_implemented {
            ok!(rocsparse_sparse_to_sparse_permissive(sd));
        }
    }
    if permissive {
        ok!(rocsparse_sparse_to_sparse_permissive(sd));
    }
    ok!(rocsparse_sparse_to_sparse_buffer_size(h, sd, src, dst, rocsparse_sparse_to_sparse_stage_analysis, &mut size));
    ok!(rocsparse_sparse_to_sparse(h, sd, src, dst, rocsparse_sparse_to_sparse_stage_analysis, size, zeros(size)));
    ok!(rocsparse_sparse_to_sparse_buffer_size(h, sd, src, dst, rocsparse_sparse_to_sparse_stage_compute, &mut size));
    ok!(rocsparse_sparse_to_sparse(h, sd, src, dst, rocsparse_sparse_to_sparse_stage_compute, size, zeros(size)));
    // Compare through a dense matrix of the target.
    let (dd, pd, ld) = dnmat(m, n, &vec![[0.0; 2]; 48], t, rocsparse_order_row);
    let want = a.dense();
    match to {
        Fmt::Csr | Fmt::Csc | Fmt::Coo => {
            let mut s2 = 0;
            ok!(rocsparse_sparse_to_dense(h, dst, dd, 0, &mut s2, zeros(4)));
            close2(&read_dense(pd, m, n, ld, t, rocsparse_order_row), &want, 0.0, &format!("{from:?} to {to:?}"));
        }
        _ => {
            // Into CSR through a second conversion (direct from ELL, COO AoS and BSR).
            let mut csr = null_mut();
            ok!(rocsparse_create_csr_descr(&mut csr, m, n, 0, zeros(8 * 9), zeros(big), zeros(big), ot, jt, b, t));
            let mut sd2 = null_mut();
            ok!(rocsparse_create_sparse_to_sparse_descr(&mut sd2, dst, csr, 0));
            ok!(rocsparse_sparse_to_sparse(h, sd2, dst, csr, rocsparse_sparse_to_sparse_stage_analysis, 0, null_mut()));
            ok!(rocsparse_sparse_to_sparse(h, sd2, dst, csr, rocsparse_sparse_to_sparse_stage_compute, 0, null_mut()));
            let mut s2 = 0;
            ok!(rocsparse_sparse_to_dense(h, csr, dd, 0, &mut s2, zeros(4)));
            close2(&read_dense(pd, m, n, ld, t, rocsparse_order_row), &want, 0.0, &format!("{from:?} to {to:?}"));
        }
    }
    ok!(rocsparse_destroy_sparse_to_sparse_descr(sd));
    ok!(rocsparse_destroy_handle(h));
}

#[test]
fn sparse_to_sparse_converts_between_formats() {
    let pairs = [
        (Fmt::Csr, Fmt::Csc),
        (Fmt::Csr, Fmt::Ell),
        (Fmt::Csr, Fmt::Bsr(2, false)),
        (Fmt::Bsr(2, true), Fmt::Csr),
        (Fmt::Coo, Fmt::Csr),
        (Fmt::Csr, Fmt::Aos),
        (Fmt::Csc, Fmt::Coo),
        (Fmt::Ell, Fmt::Csc),
        (Fmt::Aos, Fmt::Bsr(2, true)),
        (Fmt::Csr, Fmt::Csr),
        (Fmt::Ell, Fmt::Ell),
    ];
    for (q, (from, to)) in pairs.into_iter().enumerate() {
        let single = matches!(from, Fmt::Coo | Fmt::Aos | Fmt::Ell) || matches!(to, Fmt::Coo | Fmt::Aos | Fmt::Ell);
        let idx = if single { (IDX[q % 3].1, IDX[q % 3].1) } else { IDX[q % 3] };
        s2s_case(from, to, idx, (q % 2) as i64, TYPES[q % 4], false, 800 + q as u64);
    }
}

#[test]
fn sparse_to_sparse_statuses() {
    let Some(h) = setup() else { return };
    let t = rocsparse_datatype_f32_r;
    let a = Ent::random(4, 4, 0.5, false, 2);
    let (csc, coo) = (make(&a, Fmt::Csc, I32, I32, 0, t), make(&a, Fmt::Coo, I32, I32, 0, t));
    let coo1 = make(&a, Fmt::Coo, I32, I32, 1, t);
    let mut sd = null_mut();
    ok!(rocsparse_create_sparse_to_sparse_descr(&mut sd, csc, coo, 0));
    use rocsparse_sparse_to_sparse_stage_::*;
    use rocsparse_status_::*;
    let mut size = 0;
    let st = rocsparse_sparse_to_sparse_stage_analysis;
    assert_eq!(
        unsafe { rocsparse_sparse_to_sparse_buffer_size(h, sd, csc, coo, st, &mut size) },
        rocsparse_status_not_implemented
    );
    ok!(rocsparse_sparse_to_sparse_permissive(sd));
    assert_eq!(
        unsafe { rocsparse_sparse_to_sparse_buffer_size(h, sd, csc, coo1, st, &mut size) },
        rocsparse_status_type_mismatch
    );
    let bell = make(&Ent::random(4, 4, 0.5, false, 2), Fmt::Bell(2), I32, I32, 0, t);
    assert_eq!(
        unsafe { rocsparse_sparse_to_sparse_buffer_size(h, sd, bell, coo, st, &mut size) },
        rocsparse_status_not_implemented
    );
    assert_eq!(
        unsafe { rocsparse_sparse_to_sparse(h, sd, csc, coo, st, 4, null_mut()) },
        rocsparse_status_invalid_pointer
    );
    ok!(rocsparse_destroy_handle(h));
}

// --- extract ---

#[test]
fn extract_takes_a_triangle() {
    let mut seed = 900;
    for (fmt, lower, unit) in
        [(Fmt::Csr, true, false), (Fmt::Csr, false, true), (Fmt::Csc, true, true), (Fmt::Csc, false, false)]
    {
        for (q, t) in TYPES.into_iter().enumerate() {
            seed += 1;
            let Some(h) = setup() else { return };
            let (ot, jt) = IDX[q % 3];
            let (sb, tb) = ((q % 2) as i64, ((q / 2) % 2) as i64);
            let a = Ent::random(7, 7, 0.5, complex(t), seed);
            let src = make(&a, fmt, ot, jt, sb, t);
            let mut dst = null_mut();
            let big = 16 * 64;
            if fmt == Fmt::Csr {
                ok!(rocsparse_create_csr_descr(
                    &mut dst,
                    7,
                    7,
                    0,
                    zeros(8 * 8),
                    zeros(big),
                    zeros(big),
                    ot,
                    jt,
                    tb as u32,
                    t
                ));
            } else {
                ok!(rocsparse_create_csc_descr(
                    &mut dst,
                    7,
                    7,
                    0,
                    zeros(8 * 8),
                    zeros(big),
                    zeros(big),
                    ot,
                    jt,
                    tb as u32,
                    t
                ));
            }
            let set = |attr: u32, v: u32| ok!(rocsparse_spmat_set_attribute(dst, attr, (&v as *const u32).cast(), 4));
            use rocsparse_spmat_attribute_::*;
            set(rocsparse_spmat_fill_mode, if lower { 0 } else { 1 });
            set(rocsparse_spmat_diag_type, unit as u32);
            let mut ed = null_mut();
            ok!(rocsparse_create_extract_descr(&mut ed, src, dst, 0));
            use rocsparse_extract_stage_::*;
            let mut size = 0;
            ok!(rocsparse_extract_buffer_size(h, ed, src, dst, rocsparse_extract_stage_analysis, &mut size));
            ok!(rocsparse_extract(h, ed, src, dst, rocsparse_extract_stage_analysis, size, zeros(size)));
            let mut nnz = 0i64;
            ok!(rocsparse_extract_nnz(h, ed, &mut nnz));
            let keep = |i: i64, j: i64| {
                if lower {
                    if unit { i > j } else { i >= j }
                } else if unit {
                    i < j
                } else {
                    i <= j
                }
            };
            let tri = Ent { m: 7, n: 7, e: a.e.iter().copied().filter(|x| keep(x.0, x.1)).collect() };
            assert_eq!(nnz, tri.e.len() as i64, "extract nnz");
            ok!(rocsparse_extract_buffer_size(h, ed, src, dst, rocsparse_extract_stage_compute, &mut size));
            ok!(rocsparse_extract(h, ed, src, dst, rocsparse_extract_stage_compute, size, zeros(size)));
            // The target's nnz is what the caller sets; read through it.
            let p = get_ptr(dst, fmt);
            let lines = gidx(ot, p, 8);
            assert_eq!(lines[7] - lines[0], nnz);
            let (mut i, mut v) = (null_mut(), null_mut());
            let (mut r, mut c, mut z, mut pp, mut a1, mut a2, mut bs, mut tt) = (0, 0, 0, null_mut(), 0, 0, 0, 0);
            if fmt == Fmt::Csr {
                ok!(rocsparse_csr_get(
                    dst, &mut r, &mut c, &mut z, &mut pp, &mut i, &mut v, &mut a1, &mut a2, &mut bs, &mut tt
                ));
            } else {
                ok!(rocsparse_csc_get(
                    dst, &mut r, &mut c, &mut z, &mut pp, &mut i, &mut v, &mut a1, &mut a2, &mut bs, &mut tt
                ));
            }
            let (ind, vals) = (gidx(jt, i, nnz as usize), gvals(t, v, nnz as usize));
            let mut got = vec![[0.0; 2]; 49];
            for l in 0..7 {
                for k in (lines[l] - tb) as usize..(lines[l + 1] - tb) as usize {
                    let (rr, cc) = if fmt == Fmt::Csr { (l as i64, ind[k] - tb) } else { (ind[k] - tb, l as i64) };
                    got[(rr * 7 + cc) as usize] = vals[k];
                }
            }
            close2(&got, &tri.dense(), 0.0, &format!("extract {fmt:?} lower {lower} unit {unit}"));
            ok!(rocsparse_destroy_extract_descr(ed));
            ok!(rocsparse_destroy_handle(h));
        }
    }
    // Formats other than CSR and CSC, and different formats, are refused.
    let t = rocsparse_datatype_f32_r;
    let a = Ent::random(3, 3, 0.5, false, 1);
    let (coo, csr) = (make(&a, Fmt::Coo, I32, I32, 0, t), make(&a, Fmt::Csr, I32, I32, 0, t));
    let mut ed = null_mut();
    assert_eq!(
        unsafe { rocsparse_create_extract_descr(&mut ed, coo, coo, 0) },
        rocsparse_status_::rocsparse_status_not_implemented
    );
    assert_eq!(
        unsafe { rocsparse_create_extract_descr(&mut ed, csr, coo, 0) },
        rocsparse_status_::rocsparse_status_internal_error
    );
}

// --- check_spmat ---

#[test]
fn check_spmat_finds_problems() {
    let Some(h) = setup() else { return };
    use rocsparse_check_spmat_stage_::*;
    use rocsparse_data_status_::*;
    let check = |d: rocsparse_spmat_descr| -> u32 {
        let mut st = 99u32;
        let mut size = 0;
        ok!(rocsparse_check_spmat(h, d, &mut st, rocsparse_check_spmat_stage_buffer_size, &mut size, null_mut()));
        ok!(rocsparse_check_spmat(h, d, &mut st, rocsparse_check_spmat_stage_compute, &mut size, zeros(size)));
        st
    };
    let t = rocsparse_datatype_f64_r;
    let a = Ent::random(6, 6, 0.4, false, 4);
    for (q, fmt) in [Fmt::Csr, Fmt::Csc, Fmt::Coo, Fmt::Ell, Fmt::Bsr(2, false)].into_iter().enumerate() {
        let idx = if matches!(fmt, Fmt::Coo | Fmt::Ell) { (I64, I64) } else { IDX[q % 3] };
        assert_eq!(check(make(&a, fmt, idx.0, idx.1, (q % 2) as i64, t)), rocsparse_data_status_success, "{fmt:?}");
    }
    // A column out of range, an unsorted row, a NaN, a duplicate.
    let mut bad = a.clone();
    bad.e[0].1 = 9;
    assert_eq!(check(make(&bad, Fmt::Csr, I32, I32, 0, t)), rocsparse_data_status_invalid_index);
    let unsorted = Ent { m: 2, n: 3, e: vec![(0, 2, [1.0, 0.0]), (0, 0, [1.0, 0.0])] };
    assert_eq!(check(make(&unsorted, Fmt::Csr, I32, I32, 0, t)), rocsparse_data_status_invalid_sorting);
    let nan = Ent { m: 2, n: 3, e: vec![(0, 0, [f64::NAN, 0.0])] };
    assert_eq!(check(make(&nan, Fmt::Csr, I32, I32, 0, t)), rocsparse_data_status_nan);
    let dup = Ent { m: 2, n: 3, e: vec![(1, 1, [1.0, 0.0]), (1, 1, [2.0, 0.0])] };
    assert_eq!(check(make(&dup, Fmt::Csr, I32, I32, 0, t)), rocsparse_data_status_duplicate_entry);
    // A lower triangular matrix with an entry above the diagonal.
    let d = make(&Ent { m: 2, n: 2, e: vec![(0, 1, [1.0, 0.0])] }, Fmt::Csr, I32, I32, 0, t);
    let tri = rocsparse_matrix_type_::rocsparse_matrix_type_triangular;
    ok!(rocsparse_spmat_set_attribute(
        d,
        rocsparse_spmat_attribute_::rocsparse_spmat_matrix_type,
        (&tri as *const u32).cast(),
        4
    ));
    assert_eq!(check(d), rocsparse_data_status_invalid_fill);
    let sell = make(&a, Fmt::Sell(2), I32, I32, 0, t);
    let (mut st, mut size) = (0u32, 0usize);
    let s = unsafe {
        rocsparse_check_spmat(h, sell, &mut st, rocsparse_check_spmat_stage_buffer_size, &mut size, null_mut())
    };
    assert_eq!(s, rocsparse_status_::rocsparse_status_not_implemented);
    ok!(rocsparse_destroy_handle(h));
}
