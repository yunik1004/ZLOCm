//! zlocm's rocSPARSE SDDMM against CPU emulations of rocSPARSE 7.2.4's kernels, bit for bit: the default algorithm
//! for every format (CSR, CSC, COO, COO AOS, ELL), precision, operation and order of A and B, index type, base and
//! pointer mode, its dot products split as rocSPARSE splits them for each k; the dense algorithm on values whose
//! products and sums are exact (its GEMM is the process's rocBLAS's `rocblas_gemm_ex`, here zlocm's linked in, whose
//! order of operations is not AMD's); the statuses and buffer sizes of rocsparse_sddmm*.cpp; and both algorithms in a
//! captured stream.

#![allow(non_upper_case_globals)] // rocSPARSE's format constants in patterns
#![allow(clippy::macro_metavars_in_unsafe)] // `ok!` wraps the call it checks

#[path = "common/amdemu.rs"]
mod amdemu;
#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/sparse.rs"]
mod sparse;

use amdemu::{Am, C32, C64, F16, Rng, dec, enc, load, store, wf_sum};
use cuda::*;
use sparse::*;
use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_cuda::{CUDA_SUCCESS, driver};
use zlocm_rocsparse_sys::rocsparse_format_::*;

/// Function addresses, shareable in a static.
#[allow(dead_code)] // kept, never read
struct Keep([*const (); 5]);
// SAFETY: the addresses are only kept, never called through here.
unsafe impl Sync for Keep {}

/// zlocm's rocBLAS's functions rocSPARSE resolves from the process, kept in the binary (exported with -rdynamic).
#[used]
static KEEP: Keep = Keep([
    zlocm_rocblas::rocblas_create_handle as *const (),
    zlocm_rocblas::rocblas_destroy_handle as *const (),
    zlocm_rocblas::rocblas_set_stream as *const (),
    zlocm_rocblas::rocblas_set_pointer_mode as *const (),
    zlocm_rocblas::rocblas_gemm_ex as *const (),
]);

const T_F16: u32 = amdemu::dt::F16;
const T_BF16: u32 = amdemu::dt::BF16;
const T_F32: u32 = amdemu::dt::F32;
const T_F64: u32 = amdemu::dt::F64;
const T_C32: u32 = amdemu::dt::C32;
const T_C64: u32 = amdemu::dt::C64;
const I32: u32 = rocsparse_indextype_::rocsparse_indextype_i32;
const I64: u32 = rocsparse_indextype_::rocsparse_indextype_i64;
const NONE: u32 = rocsparse_operation_::rocsparse_operation_none;
const TRANS: u32 = rocsparse_operation_::rocsparse_operation_transpose;
const COL: u32 = rocsparse_order_::rocsparse_order_column;
const ROW: u32 = rocsparse_order_::rocsparse_order_row;
const DEFAULT: u32 = rocsparse_sddmm_alg_::rocsparse_sddmm_alg_default;
const DENSE: u32 = rocsparse_sddmm_alg_::rocsparse_sddmm_alg_dense;
const FORMATS: [u32; 5] =
    [rocsparse_format_csr, rocsparse_format_csc, rocsparse_format_coo, rocsparse_format_coo_aos, rocsparse_format_ell];

/// rocSPARSE's SDDMM precisions: (compute, A and B, C).
const TYPES: [(u32, u32, u32); 9] = [
    (T_F16, T_F16, T_F16),
    (T_C32, T_C32, T_C32),
    (T_F32, T_BF16, T_BF16),
    (T_F32, T_BF16, T_F32),
    (T_F32, T_F16, T_F16),
    (T_F32, T_F16, T_F32),
    (T_F32, T_F32, T_F32),
    (T_C64, T_C64, T_C64),
    (T_F64, T_F64, T_F64),
];

/// One SDDMM: C (m x n) of format `fmt` with the index types (offsets or rows, indices) `it` and base `base`; op(A)
/// m x k and op(B) k x n, column-major when `oa` (`ob`) is COL; scalars on the device when `device`.
#[derive(Clone, Copy, Debug)]
struct Case {
    fmt: u32,
    types: (u32, u32, u32),
    ta: u32,
    tb: u32,
    oa: u32,
    ob: u32,
    k: i64,
    it: (u32, u32),
    base: i64,
    device: bool,
    alg: u32,
}

/// The tests of this file one at a time: a capture of a stream forbids other threads' synchronizations.
static GPU: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// A handle, the other tests of the file waiting.
fn handle() -> Option<(rocsparse_handle, std::sync::MutexGuard<'static, ()>)> {
    let guard = GPU.lock().unwrap_or_else(|e| e.into_inner());
    setup().map(|h| (h, guard))
}

const M: i64 = 37;
const N: i64 = 41;

/// C's pattern: row 5 and column 3 full (longer than a 32-lane wavefront's sequences), row 7 empty, a quarter of the
/// rest; in row-major order.
fn pattern(r: &mut Rng) -> Vec<(i64, i64)> {
    let mut e = Vec::new();
    for i in 0..M {
        for j in 0..N {
            if i != 7 && (i == 5 || j == 3 || r.below(4) == 0) {
                e.push((i, j));
            }
        }
    }
    e
}

/// Index values as index type `it`.
fn idx(it: u32, v: &[i64]) -> Vec<u8> {
    v.iter()
        .flat_map(|&x| if it == I64 { x.to_le_bytes().to_vec() } else { (x as i32).to_le_bytes().to_vec() })
        .collect()
}

/// C's arrays for a format: the entry (row, column) of each value slot in storage order (ELL padding `None`), and
/// the index arrays (offsets or rows, indices; one interleaved array for AOS).
struct Stored {
    slots: Vec<Option<(i64, i64)>>,
    a: Vec<u8>,
    b: Vec<u8>,
    width: i64,
}

fn stored(fmt: u32, e: &[(i64, i64)], it: (u32, u32), base: i64) -> Stored {
    let offsets = |outer: i64, key: &dyn Fn(&(i64, i64)) -> i64| {
        let mut p = vec![base; outer as usize + 1];
        for x in e {
            p[key(x) as usize + 1] += 1;
        }
        for q in 0..outer as usize {
            p[q + 1] += p[q] - base;
        }
        p
    };
    match fmt {
        rocsparse_format_csr => Stored {
            slots: e.iter().map(|&x| Some(x)).collect(),
            a: idx(it.0, &offsets(M, &|x| x.0)),
            b: idx(it.1, &e.iter().map(|x| x.1 + base).collect::<Vec<_>>()),
            width: 0,
        },
        rocsparse_format_csc => {
            let mut s = e.to_vec();
            s.sort_by_key(|x| (x.1, x.0));
            Stored {
                a: idx(it.0, &offsets(N, &|x| x.1)),
                b: idx(it.1, &s.iter().map(|x| x.0 + base).collect::<Vec<_>>()),
                slots: s.into_iter().map(Some).collect(),
                width: 0,
            }
        }
        rocsparse_format_coo => Stored {
            slots: e.iter().map(|&x| Some(x)).collect(),
            a: idx(it.0, &e.iter().map(|x| x.0 + base).collect::<Vec<_>>()),
            b: idx(it.0, &e.iter().map(|x| x.1 + base).collect::<Vec<_>>()),
            width: 0,
        },
        rocsparse_format_coo_aos => Stored {
            slots: e.iter().map(|&x| Some(x)).collect(),
            a: idx(it.0, &e.iter().flat_map(|x| [x.0 + base, x.1 + base]).collect::<Vec<_>>()),
            b: Vec::new(),
            width: 0,
        },
        _ => {
            let mut rows = vec![Vec::new(); M as usize];
            for &(i, j) in e {
                rows[i as usize].push(j);
            }
            let w = rows.iter().map(Vec::len).max().unwrap() as i64;
            let mut slots = vec![None; (M * w) as usize];
            let mut cols = vec![-1i64; (M * w) as usize];
            for (i, r) in rows.iter().enumerate() {
                for (q, &j) in r.iter().enumerate() {
                    slots[q * M as usize + i] = Some((i as i64, j));
                    cols[q * M as usize + i] = j + base;
                }
            }
            Stored { slots, a: idx(it.0, &cols), b: Vec::new(), width: w }
        }
    }
}

/// Device memory of bytes, at least one byte.
fn dev_bytes(b: &[u8]) -> *mut c_void {
    upload(b) as *mut c_void
}

/// The sparse descriptor of C over device arrays (index arrays `ia`, `ib`; values `v`).
fn spmat(c: &Case, s: &Stored, nnz: i64, ia: *mut c_void, ib: *mut c_void, v: *mut c_void) -> rocsparse_spmat_descr {
    let mut d = null_mut();
    let (vt, base) = (c.types.2, c.base as u32);
    match c.fmt {
        rocsparse_format_csr => ok!(rocsparse_create_csr_descr(&mut d, M, N, nnz, ia, ib, v, c.it.0, c.it.1, base, vt)),
        rocsparse_format_csc => ok!(rocsparse_create_csc_descr(&mut d, M, N, nnz, ia, ib, v, c.it.0, c.it.1, base, vt)),
        rocsparse_format_coo => ok!(rocsparse_create_coo_descr(&mut d, M, N, nnz, ia, ib, v, c.it.0, base, vt)),
        rocsparse_format_coo_aos => ok!(rocsparse_create_coo_aos_descr(&mut d, M, N, nnz, ia, v, c.it.0, base, vt)),
        _ => ok!(rocsparse_create_ell_descr(&mut d, M, N, ia, v, s.width, c.it.0, base, vt)),
    }
    d
}

/// A dense matrix of `rows` x `cols` in `order` with leading dimension two past the least, its device values.
fn dnmat(rows: i64, cols: i64, order: u32, t: u32, data: &[u8]) -> (rocsparse_dnmat_descr, *mut c_void) {
    let ld = if order == COL { rows } else { cols } + 2;
    let p = dev_bytes(data);
    let mut d = null_mut();
    ok!(rocsparse_create_dnmat_descr(&mut d, rows, cols, ld, p, t, order));
    (d, p)
}

/// The rows, columns and leading dimension of a stored operand whose op() is r x c.
fn dims(op: u32, order: u32, r: i64, c: i64) -> (i64, i64, i64) {
    let (rows, cols) = if op == NONE { (r, c) } else { (c, r) };
    (rows, cols, if order == COL { rows } else { cols } + 2)
}

/// Entry (r, c) of op(X), X stored in `order` with leading dimension `ld`.
fn at(op: u32, order: u32, ld: i64, r: i64, c: i64) -> usize {
    let (r, c) = if op == NONE { (r, c) } else { (c, r) };
    (if order == COL { c * ld + r } else { r * ld + c }) as usize
}

/// The threads of one dot product rocSPARSE takes for k (rocsparse_sddmm_*.cpp).
fn threads(k: i64) -> usize {
    if k > 4 {
        8
    } else if k > 2 {
        4
    } else if k > 1 {
        2
    } else {
        1
    }
}

/// rocsparse::wfreduce_sum<nt>; a _Float16 summed as float and rounded back.
fn reduce<T: Am>(p: &[T]) -> T {
    if T::DT == T_F16 {
        let f: Vec<f32> = p.iter().map(|x| x.c2()[0] as f32).collect();
        return T::of([wf_sum(&f) as f64, 0.0]);
    }
    wf_sum(p)
}

/// The dot product of the kernels: lane l of nt sums fma(x(k), y(k), sum) over k = l, l + nt, ..; then reduce.
fn dot<T: Am>(k: i64, nt: usize, x: impl Fn(i64) -> T, y: impl Fn(i64) -> T) -> T {
    let parts: Vec<T> = (0..nt).map(|l| (l as i64..k).step_by(nt).fold(T::zero(), |s, q| x(q).fma(y(q), s))).collect();
    reduce(&parts)
}

/// Host bytes of a scalar of the compute type, or device memory holding them.
struct Scalar {
    host: Vec<u8>,
    dev: *mut c_void,
}

impl Scalar {
    fn new(t: u32, v: [f64; 2], device: bool) -> Self {
        let host = enc(t, &[v]);
        let dev = if device { dev_bytes(&host) } else { null_mut() };
        Scalar { host, dev }
    }
    fn ptr(&self) -> *const c_void {
        if self.dev.is_null() { self.host.as_ptr().cast() } else { self.dev }
    }
}

impl Drop for Scalar {
    fn drop(&mut self) {
        if !self.dev.is_null() {
            free(self.dev as u64);
        }
    }
}

/// The emulated values of C after the default algorithm, in storage order.
fn emulate<T: Am>(c: &Case, s: &Stored, a: &[u8], b: &[u8], v: &[u8], alpha: [f64; 2], beta: [f64; 2]) -> Vec<u8> {
    let (_, at_, vt) = c.types;
    let (alpha, beta) = (T::of(alpha), T::of(beta));
    let vals: Vec<T> = load(vt, v);
    if alpha.is_zero() && beta.same(T::one()) {
        return v.to_vec();
    }
    let (av, bv): (Vec<T>, Vec<T>) = (load(at_, a), load(at_, b));
    let (_, _, lda) = dims(c.ta, c.oa, M, c.k);
    let (_, _, ldb) = dims(c.tb, c.ob, c.k, N);
    let opa = |i: i64, q: i64| av[at(c.ta, c.oa, lda, i, q)];
    let opb = |q: i64, j: i64| bv[at(c.tb, c.ob, ldb, q, j)];
    let nt = threads(c.k);
    let complex = vt == T_C32 || vt == T_C64;
    let ell_fma = (c.types.0 == T_F32 && vt == T_BF16) || c.types.0 == T_F64 || c.types.0 == T_F16;
    let mut out = Vec::new();
    for (e, slot) in s.slots.iter().enumerate() {
        let v = vals[e];
        let Some((i, j)) = *slot else {
            out.extend(store(vt, &[v]));
            continue;
        };
        let sum = if c.fmt == rocsparse_format_csc {
            dot(c.k, nt, |q| opb(q, j), |q| opa(i, q))
        } else {
            dot(c.k, nt, |q| opa(i, q), |q| opb(q, j))
        };
        let r = if c.fmt != rocsparse_format_ell {
            beta.fma(v, alpha.mul(sum))
        } else if !complex && ell_fma {
            alpha.fma(sum, beta.mul(v))
        } else {
            beta.mul(v).add(alpha.mul(sum))
        };
        out.extend(store(vt, &[r]));
    }
    out
}

/// The exact values of C after either algorithm (alpha op(A) op(B) + beta C at C's entries, every product and sum
/// exact), in storage order.
fn exact(c: &Case, s: &Stored, a: &[u8], b: &[u8], v: &[u8], alpha: [f64; 2], beta: [f64; 2]) -> Vec<[f64; 2]> {
    let (_, at_, vt) = c.types;
    let (av, bv, vals) = (dec(at_, a), dec(at_, b), dec(vt, v));
    let (_, _, lda) = dims(c.ta, c.oa, M, c.k);
    let (_, _, ldb) = dims(c.tb, c.ob, c.k, N);
    let mul = |x: [f64; 2], y: [f64; 2]| [x[0] * y[0] - x[1] * y[1], x[0] * y[1] + x[1] * y[0]];
    s.slots
        .iter()
        .enumerate()
        .map(|(e, slot)| match *slot {
            None => vals[e],
            Some((i, j)) => {
                let mut sum = [0.0, 0.0];
                for q in 0..c.k {
                    let p = mul(av[at(c.ta, c.oa, lda, i, q)], bv[at(c.tb, c.ob, ldb, q, j)]);
                    sum = [sum[0] + p[0], sum[1] + p[1]];
                }
                let (x, y) = (mul(alpha, sum), mul(beta, vals[e]));
                [x[0] + y[0], x[1] + y[1]]
            }
        })
        .collect()
}

/// Random values of data type t: in [-1, 1) (rounded to t), or small integers when `exact`.
fn values(r: &mut Rng, t: u32, n: usize, exact: bool) -> Vec<u8> {
    let complex = t == T_C32 || t == T_C64;
    let v: Vec<[f64; 2]> = (0..n)
        .map(|_| {
            if exact {
                let mut g = || r.below(5) as f64 - 2.0;
                [g(), if complex { g() } else { 0.0 }]
            } else {
                r.value(t)
            }
        })
        .collect();
    enc(t, &v)
}

/// Runs one SDDMM and checks C: bit for bit against the emulation for the default algorithm, value for value
/// against the exact result for the dense one (whose inputs are small integers). `alpha` and `beta` default to
/// random scalars.
fn run<T: Am>(h: rocsparse_handle, c: &Case, seed: u64, scalars: Option<([f64; 2], [f64; 2])>) {
    let mut r = Rng::new(seed);
    let (ct, at_, vt) = c.types;
    let dense = c.alg == DENSE;
    let e = pattern(&mut r);
    let s = stored(c.fmt, &e, c.it, c.base);
    let (ar, ac, lda) = dims(c.ta, c.oa, M, c.k);
    let (br, bc, ldb) = dims(c.tb, c.ob, c.k, N);
    let a = values(&mut r, at_, (lda * if c.oa == COL { ac } else { ar }) as usize, dense);
    let b = values(&mut r, at_, (ldb * if c.ob == COL { bc } else { br }) as usize, dense);
    let v = values(&mut r, vt, s.slots.len(), dense);
    let (alpha, beta) = scalars.unwrap_or_else(|| {
        let g = |r: &mut Rng| {
            if dense {
                [r.below(5) as f64 - 2.0, if ct == T_C32 || ct == T_C64 { r.below(3) as f64 - 1.0 } else { 0.0 }]
            } else {
                dec(ct, &enc(ct, &[r.value(ct)]))[0]
            }
        };
        (g(&mut r), g(&mut r))
    });
    let (da, pa) = dnmat(ar, ac, c.oa, at_, &a);
    let (db, pb) = dnmat(br, bc, c.ob, at_, &b);
    let (ia, ib, pv) = (dev_bytes(&s.a), dev_bytes(&s.b), dev_bytes(&v));
    let dc = spmat(c, &s, e.len() as i64, ia, ib, pv);
    let (sa, sb) = (Scalar::new(ct, alpha, c.device), Scalar::new(ct, beta, c.device));
    let mode = rocsparse_pointer_mode_::rocsparse_pointer_mode_device;
    if c.device {
        ok!(rocsparse_set_pointer_mode(h, mode));
    }
    let mut size = 0usize;
    ok!(rocsparse_sddmm_buffer_size(h, c.ta, c.tb, sa.ptr(), da, db, sb.ptr(), dc, ct, c.alg, &mut size));
    let want_size = if dense { (dsize(vt) * (M * N) as usize).div_ceil(256) * 256 } else { 0 };
    assert_eq!(size, want_size, "{c:?}: buffer size");
    let buf = if size > 0 { upload(&vec![0xa5u8; size]) as *mut c_void } else { null_mut() };
    ok!(rocsparse_sddmm_preprocess(h, c.ta, c.tb, sa.ptr(), da, db, sb.ptr(), dc, ct, c.alg, buf));
    ok!(rocsparse_sddmm(h, c.ta, c.tb, sa.ptr(), da, db, sb.ptr(), dc, ct, c.alg, buf));
    ok!(rocsparse_set_pointer_mode(h, rocsparse_pointer_mode_::rocsparse_pointer_mode_host));
    let got: Vec<u8> = download(pv as u64, v.len());
    if dense {
        let want = exact(c, &s, &a, &b, &v, alpha, beta);
        assert_eq!(dec(vt, &got), want, "{c:?}");
    } else {
        let want = emulate::<T>(c, &s, &a, &b, &v, alpha, beta);
        if got != want {
            let (g, w) = (dec(vt, &got), dec(vt, &want));
            let i = (0..g.len()).find(|&i| got[i * dsize(vt)..][..dsize(vt)] != want[i * dsize(vt)..][..dsize(vt)]);
            let i = i.unwrap();
            panic!("{c:?}: slot {i} {:?}: got {:?}, want {:?}", s.slots[i], g[i], w[i]);
        }
    }
    if !buf.is_null() {
        free(buf as u64);
    }
    for p in [pa, pb, ia, ib] {
        free(p as u64);
    }
    ok!(rocsparse_destroy_spmat_descr(dc));
    ok!(rocsparse_destroy_dnmat_descr(da));
    ok!(rocsparse_destroy_dnmat_descr(db));
}

fn dsize(t: u32) -> usize {
    amdemu::dsize(t)
}

/// Runs `run` with the compute type's T.
fn dispatch(h: rocsparse_handle, c: &Case, seed: u64, scalars: Option<([f64; 2], [f64; 2])>) {
    match c.types.0 {
        T_F16 => run::<F16>(h, c, seed, scalars),
        T_F32 => run::<f32>(h, c, seed, scalars),
        T_F64 => run::<f64>(h, c, seed, scalars),
        T_C32 => run::<C32>(h, c, seed, scalars),
        _ => run::<C64>(h, c, seed, scalars),
    }
}

/// Every format, precision, operation and order of A and B, with k (and so the threads per dot product), the index
/// types, the base and the pointer mode cycling through theirs.
fn every_case(alg: u32, f: impl Fn(&Case, u64)) {
    let ks = [1, 2, 3, 4, 5, 13];
    let mut n = 0u64;
    for fmt in FORMATS {
        let its: &[(u32, u32)] = if matches!(fmt, rocsparse_format_csr | rocsparse_format_csc) {
            &[(I32, I32), (I64, I32), (I64, I64)]
        } else {
            &[(I32, I32), (I64, I64)]
        };
        for types in TYPES {
            for q in 0..16 {
                let (ta, tb) = ([NONE, TRANS][q & 1], [NONE, TRANS][q >> 1 & 1]);
                let (oa, ob) = ([COL, ROW][q >> 2 & 1], [COL, ROW][q >> 3 & 1]);
                let (k, it) = (ks[(n as usize) % ks.len()], its[(n as usize / 2) % its.len()]);
                let c = Case { fmt, types, ta, tb, oa, ob, k, it, base: (n % 2) as i64, device: n % 3 == 1, alg };
                f(&c, 1000 + n);
                n += 1;
            }
        }
    }
}

#[test]
fn default_algorithm_matches_the_emulation() {
    let Some((h, _gpu)) = handle() else { return };
    every_case(DEFAULT, |c, seed| dispatch(h, c, seed, None));
    ok!(rocsparse_destroy_handle(h));
}

#[test]
fn dense_algorithm_is_the_product_sampled() {
    let Some((h, _gpu)) = handle() else { return };
    every_case(DENSE, |c, seed| dispatch(h, c, seed, None));
    ok!(rocsparse_destroy_handle(h));
}

/// alpha 0 and beta 1 leave C as it is (rocSPARSE's quick return on the host, its kernels' on the device), and
/// alpha 0 with another beta scales C alone.
#[test]
fn alpha_zero_beta_one_leaves_c() {
    let Some((h, _gpu)) = handle() else { return };
    for (n, fmt) in FORMATS.into_iter().enumerate() {
        for device in [false, true] {
            for (types, beta) in
                [((T_F32, T_F32, T_F32), 1.0), ((T_C64, T_C64, T_C64), 1.0), ((T_F16, T_F16, T_F16), 0.5)]
            {
                let c = Case {
                    fmt,
                    types,
                    ta: NONE,
                    tb: TRANS,
                    oa: COL,
                    ob: ROW,
                    k: 6,
                    it: (I32, I32),
                    base: 0,
                    device,
                    alg: DEFAULT,
                };
                dispatch(h, &c, 77 + n as u64, Some(([0.0, 0.0], [beta, 0.0])));
            }
        }
    }
    ok!(rocsparse_destroy_handle(h));
}

/// A small CSR C of `t` (2 x 2, the diagonal) and A, B as 2 x 2 matrices, for the status checks.
struct Small {
    c: rocsparse_spmat_descr,
    a: rocsparse_dnmat_descr,
    mem: Vec<*mut c_void>,
}

impl Small {
    fn new(fmt: u32, types: (u32, u32, u32), it: (u32, u32), nnz: i64) -> Self {
        let (_, at_, vt) = types;
        let ptr = dev_bytes(&idx(it.0, &[0, 1, nnz]));
        let ind = dev_bytes(&idx(it.1, &[0, 1, 0, 1]));
        let val = dev_bytes(&[0u8; 64]);
        let data = dev_bytes(&[0u8; 64]);
        let mut c = null_mut();
        match fmt {
            rocsparse_format_bsr => {
                ok!(rocsparse_create_bsr_descr(&mut c, 1, 1, nnz.min(1), 0, 2, ptr, ind, val, it.0, it.1, 0, vt))
            }
            rocsparse_format_coo => ok!(rocsparse_create_coo_descr(&mut c, 2, 2, nnz, ind, ind, val, it.0, 0, vt)),
            _ => ok!(rocsparse_create_csr_descr(&mut c, 2, 2, nnz, ptr, ind, val, it.0, it.1, 0, vt)),
        }
        let mut a = null_mut();
        ok!(rocsparse_create_dnmat_descr(&mut a, 2, 2, 2, data, at_, COL));
        Small { c, a, mem: vec![ptr, ind, val, data] }
    }

    /// The statuses of buffer_size, preprocess and compute (buffer `buf`), scalars of `ct`.
    fn statuses(&self, h: rocsparse_handle, ops: (u32, u32), ct: u32, alg: u32, buf: *mut c_void) -> [u32; 3] {
        let one = [0u8; 16];
        let p = one.as_ptr().cast::<c_void>();
        let mut size = 0usize;
        let (ta, tb, a, c) = (ops.0, ops.1, self.a, self.c);
        unsafe {
            [
                rocsparse_sddmm_buffer_size(h, ta, tb, p, a, a, p, c, ct, alg, &mut size),
                rocsparse_sddmm_preprocess(h, ta, tb, p, a, a, p, c, ct, alg, buf),
                rocsparse_sddmm(h, ta, tb, p, a, a, p, c, ct, alg, buf),
            ]
        }
    }
}

impl Drop for Small {
    fn drop(&mut self) {
        ok!(rocsparse_destroy_spmat_descr(self.c));
        ok!(rocsparse_destroy_dnmat_descr(self.a));
        for &p in &self.mem {
            free(p as u64);
        }
    }
}

#[test]
fn statuses_are_rocsparses() {
    use rocsparse_status_::*;
    let Some((h, _gpu)) = handle() else { return };
    let f32s = (T_F32, T_F32, T_F32);
    let csr = rocsparse_format_csr;
    let buf = dev_bytes(&[0u8; 256]);
    let s = Small::new(csr, f32s, (I32, I32), 2);
    assert_eq!(s.statuses(h, (NONE, NONE), T_F32, DEFAULT, null_mut()), [rocsparse_status_success; 3]);
    let ni = rocsparse_status_not_implemented;
    assert_eq!(
        s.statuses(h, (rocsparse_operation_::rocsparse_operation_conjugate_transpose, NONE), T_F32, 0, buf),
        [ni; 3]
    );
    let iv = rocsparse_status_invalid_value;
    assert_eq!(s.statuses(h, (NONE, 7), T_F32, DEFAULT, buf), [iv; 3], "an invalid operation");
    assert_eq!(s.statuses(h, (NONE, NONE), T_F32, 9, buf), [iv; 3], "an invalid algorithm");
    assert_eq!(s.statuses(h, (NONE, NONE), T_F64, DEFAULT, buf), [iv; 3], "no such precision");
    // The dense algorithm needs its buffer.
    let ip = rocsparse_status_invalid_pointer;
    assert_eq!(
        s.statuses(h, (NONE, NONE), T_F32, DENSE, null_mut()),
        [rocsparse_status_success, rocsparse_status_success, ip]
    );
    // Null arguments.
    let (one, a, c) = (1.0f32, s.a, s.c);
    let p = (&one as *const f32).cast::<c_void>();
    let mut size = 0usize;
    let st = unsafe { rocsparse_sddmm_buffer_size(h, NONE, NONE, p, a, a, p, c, T_F32, DEFAULT, null_mut()) };
    assert_eq!(st, ip);
    let st = unsafe { rocsparse_sddmm(h, NONE, NONE, null_mut(), a, a, p, c, T_F32, DEFAULT, buf) };
    assert_eq!(st, ip);
    let st = unsafe { rocsparse_sddmm(h, NONE, NONE, p, a, a, p, null_mut(), T_F32, DEFAULT, buf) };
    assert_eq!(st, ip);
    let st = unsafe { rocsparse_sddmm_buffer_size(null_mut(), NONE, NONE, p, a, a, p, c, T_F32, DEFAULT, &mut size) };
    assert_eq!(st, rocsparse_status_invalid_handle);
    drop(s);
    // Index types outside rocSPARSE's (I, J) pairs.
    let s = Small::new(csr, f32s, (I32, I64), 2);
    assert_eq!(s.statuses(h, (NONE, NONE), T_F32, DEFAULT, buf), [iv; 3]);
    drop(s);
    // An empty C: preprocess and compute return before the precision is looked up; the buffer size does not.
    let s = Small::new(csr, f32s, (I32, I32), 0);
    let ok = rocsparse_status_success;
    assert_eq!(s.statuses(h, (NONE, NONE), T_F64, DENSE, null_mut()), [iv, ok, ok]);
    drop(s);
    // BSR: not implemented, after the precision.
    let s = Small::new(rocsparse_format_bsr, f32s, (I32, I32), 1);
    assert_eq!(s.statuses(h, (NONE, NONE), T_F32, DEFAULT, buf), [ni; 3]);
    assert_eq!(s.statuses(h, (NONE, NONE), T_F64, DEFAULT, buf), [iv; 3]);
    drop(s);
    // The dense algorithm's conversion: CSR in sorted storage of a general matrix; COO of any type.
    let s = Small::new(csr, f32s, (I32, I32), 2);
    let attr = rocsparse_spmat_attribute_::rocsparse_spmat_storage_mode;
    let unsorted = rocsparse_storage_mode_::rocsparse_storage_mode_unsorted;
    ok!(rocsparse_spmat_set_attribute(s.c, attr, (&unsorted as *const u32).cast(), 4));
    assert_eq!(s.statuses(h, (NONE, NONE), T_F32, DENSE, buf)[2], rocsparse_status_requires_sorted_storage);
    assert_eq!(s.statuses(h, (NONE, NONE), T_F32, DEFAULT, buf)[2], ok);
    drop(s);
    let symmetric = rocsparse_matrix_type_::rocsparse_matrix_type_symmetric;
    let attr = rocsparse_spmat_attribute_::rocsparse_spmat_matrix_type;
    for (fmt, want) in [(csr, ni), (rocsparse_format_coo, ok)] {
        let s = Small::new(fmt, f32s, (I32, I32), 2);
        ok!(rocsparse_spmat_set_attribute(s.c, attr, (&symmetric as *const u32).cast(), 4));
        assert_eq!(s.statuses(h, (NONE, NONE), T_F32, DENSE, buf)[2], want, "format {fmt}");
    }
    free(buf as u64);
    ok!(rocsparse_destroy_handle(h));
}

/// Every batch of C is computed (CSR, CSC and COO, both algorithms), each from its own A and B or from the one
/// batch of an operand that has one, at the descriptors' batch strides; each batch's indices are stored apart.
/// rocSPARSE 7.2.4 computes the first batch only.
#[test]
fn batches_are_computed() {
    let Some((h, _gpu)) = handle() else { return };
    let t = T_F64;
    let nb = 3i64;
    let mut q = 0;
    for fmt in [rocsparse_format_csr, rocsparse_format_csc, rocsparse_format_coo] {
        for alg in [DEFAULT, DENSE] {
            for (ba, bb) in [(1, nb), (nb, 1), (nb, nb)] {
                q += 1;
                let mut r = Rng::new(900 + q);
                let e = pattern(&mut r);
                let nnz = e.len() as i64;
                let c = Case {
                    fmt,
                    types: (t, t, t),
                    ta: NONE,
                    tb: if q % 2 == 0 { TRANS } else { NONE },
                    oa: COL,
                    ob: ROW,
                    k: 6,
                    it: (I32, I32),
                    base: (q % 2) as i64,
                    device: false,
                    alg,
                };
                let s = stored(fmt, &e, c.it, c.base);
                // Strides in elements: past each batch's own entries, so that no batch reads another's.
                let pad = |v: &[u8], n: usize| [v, &vec![0xEEu8; n - v.len()][..]].concat();
                let (so, sv) = (s.a.len() / 4 + 3, nnz as usize + 5);
                let sa = if fmt == rocsparse_format_coo { sv } else { so };
                let ia: Vec<u8> = (0..nb).flat_map(|_| pad(&s.a, 4 * sa)).collect();
                let ib: Vec<u8> = (0..nb).flat_map(|_| pad(&s.b, 4 * sv)).collect();
                let vq: Vec<Vec<u8>> = (0..nb).map(|_| values(&mut r, t, nnz as usize, true)).collect();
                let v: Vec<u8> = vq.iter().flat_map(|x| pad(x, 8 * sv)).collect();
                let (ar, ac, _) = dims(c.ta, c.oa, M, c.k);
                let (br, bc, _) = dims(c.tb, c.ob, c.k, N);
                let (alen, blen) = (((ar + 2) * ac) as usize, (br * (bc + 2)) as usize);
                let (sta, stb) = (alen + 7, blen + 3);
                let aq: Vec<Vec<u8>> = (0..ba).map(|_| values(&mut r, t, alen, true)).collect();
                let bq: Vec<Vec<u8>> = (0..bb).map(|_| values(&mut r, t, blen, true)).collect();
                let all = |x: &[Vec<u8>], st: usize| x.iter().flat_map(|y| pad(y, 8 * st)).collect::<Vec<u8>>();
                let (da, pa) = dnmat(ar, ac, c.oa, t, &all(&aq, sta));
                let (db, pb) = dnmat(br, bc, c.ob, t, &all(&bq, stb));
                ok!(rocsparse_dnmat_set_strided_batch(da, ba as i32, if ba == 1 { 0 } else { sta as i64 }));
                ok!(rocsparse_dnmat_set_strided_batch(db, bb as i32, if bb == 1 { 0 } else { stb as i64 }));
                let (pia, pib, pv) = (dev_bytes(&ia), dev_bytes(&ib), dev_bytes(&v));
                let dc = spmat(&c, &s, nnz, pia, pib, pv);
                let (sa, sv) = (sa as i64, sv as i64);
                match fmt {
                    rocsparse_format_csr => ok!(rocsparse_csr_set_strided_batch(dc, nb as i32, sa, sv)),
                    rocsparse_format_csc => ok!(rocsparse_csc_set_strided_batch(dc, nb as i32, sa, sv)),
                    _ => ok!(rocsparse_coo_set_strided_batch(dc, nb as i32, sv)),
                }
                let (alpha, beta) = (2.0f64, -1.0f64);
                let (pal, pbe) = ((&alpha as *const f64).cast::<c_void>(), (&beta as *const f64).cast::<c_void>());
                let mut size = 0usize;
                ok!(rocsparse_sddmm_buffer_size(h, c.ta, c.tb, pal, da, db, pbe, dc, t, alg, &mut size));
                let buf = dev_bytes(&vec![0u8; size.max(1)]);
                ok!(rocsparse_sddmm_preprocess(h, c.ta, c.tb, pal, da, db, pbe, dc, t, alg, buf));
                ok!(rocsparse_sddmm(h, c.ta, c.tb, pal, da, db, pbe, dc, t, alg, buf));
                let got = dec(t, &download::<u8>(pv as u64, v.len()));
                for b in 0..nb as usize {
                    let (a1, b1) = (&aq[if ba == 1 { 0 } else { b }], &bq[if bb == 1 { 0 } else { b }]);
                    let want = exact(&c, &s, a1, b1, &vq[b], [alpha, 0.0], [beta, 0.0]);
                    let at = b * sv as usize;
                    assert_eq!(got[at..at + nnz as usize], want[..], "format {fmt} alg {alg} batches {ba} {bb}: {b}");
                }
                ok!(rocsparse_destroy_spmat_descr(dc));
                ok!(rocsparse_destroy_dnmat_descr(da));
                ok!(rocsparse_destroy_dnmat_descr(db));
                for p in [pa, pb, pia, pib, buf] {
                    free(p as u64);
                }
            }
        }
    }
    // Batch counts of A or B other than 1 and C's.
    let s = Small::new(rocsparse_format_csr, (T_F32, T_F32, T_F32), (I32, I32), 2);
    ok!(rocsparse_spmat_set_strided_batch(s.c, 2));
    ok!(rocsparse_dnmat_set_strided_batch(s.a, 3, 4));
    let st = s.statuses(h, (NONE, NONE), T_F32, DEFAULT, null_mut());
    let ok = rocsparse_status_::rocsparse_status_success;
    assert_eq!(st, [ok, ok, rocsparse_status_::rocsparse_status_invalid_value]);
    drop(s);
    ok!(rocsparse_destroy_handle(h));
}

/// Both algorithms in a captured stream: no allocation, free or host node, and the replay computes what the call
/// does.
#[test]
fn both_algorithms_capture() {
    let Some((h, _gpu)) = handle() else { return };
    let d = driver().unwrap();
    for alg in [DEFAULT, DENSE] {
        let t = T_F32;
        let mut r = Rng::new(5 + alg as u64);
        let e = pattern(&mut r);
        let c = Case {
            fmt: rocsparse_format_csr,
            types: (t, t, t),
            ta: NONE,
            tb: NONE,
            oa: COL,
            ob: COL,
            k: 9,
            it: (I32, I32),
            base: 0,
            device: false,
            alg,
        };
        let s = stored(c.fmt, &e, c.it, 0);
        let (a, b) = (values(&mut r, t, ((M + 2) * 9) as usize, true), values(&mut r, t, (11 * N) as usize, true));
        let v = values(&mut r, t, s.slots.len(), true);
        let (da, pa) = dnmat(M, 9, COL, t, &a);
        let (db, pb) = dnmat(9, N, COL, t, &b);
        let (ia, ib, pv) = (dev_bytes(&s.a), dev_bytes(&s.b), dev_bytes(&v));
        let dc = spmat(&c, &s, e.len() as i64, ia, ib, pv);
        let (alpha, beta) = (2.0f32, -1.0f32);
        let (pal, pbe) = ((&alpha as *const f32).cast::<c_void>(), (&beta as *const f32).cast::<c_void>());
        let mut size = 0usize;
        ok!(rocsparse_sddmm_buffer_size(h, NONE, NONE, pal, da, db, pbe, dc, t, alg, &mut size));
        let buf = dev_bytes(&vec![0u8; size.max(1)]);
        let mut st = null_mut();
        assert_eq!(unsafe { (d.cuStreamCreate)(&mut st, 1) }, CUDA_SUCCESS);
        ok!(rocsparse_set_stream(h, st as hipStream_t));
        assert_eq!(unsafe { (d.cuStreamBeginCapture_v2)(st, 1) }, CUDA_SUCCESS);
        let status = unsafe { rocsparse_sddmm(h, NONE, NONE, pal, da, db, pbe, dc, t, alg, buf) };
        let mut g = null_mut();
        assert_eq!(unsafe { (d.cuStreamEndCapture)(st, &mut g) }, CUDA_SUCCESS, "alg {alg}: capture");
        assert_eq!(status, rocsparse_status_::rocsparse_status_success, "alg {alg}");
        let mut n = 0usize;
        assert_eq!(unsafe { (d.cuGraphGetNodes)(g, null_mut(), &mut n) }, CUDA_SUCCESS);
        let mut nodes = vec![null_mut(); n];
        assert_eq!(unsafe { (d.cuGraphGetNodes)(g, nodes.as_mut_ptr(), &mut n) }, CUDA_SUCCESS);
        assert!(n > 0, "alg {alg}: an empty graph");
        for &node in &nodes {
            let mut ty = 0;
            assert_eq!(unsafe { (d.cuGraphNodeGetType)(node, &mut ty) }, CUDA_SUCCESS);
            // CU_GRAPH_NODE_TYPE_HOST, _MEM_ALLOC, _MEM_FREE.
            assert!(![3, 10, 11].contains(&ty), "alg {alg}: a node of type {ty}");
        }
        let mut ex = null_mut();
        assert_eq!(unsafe { (d.cuGraphInstantiateWithFlags)(&mut ex, g, 0) }, CUDA_SUCCESS);
        unsafe {
            assert_eq!((d.cuGraphLaunch)(ex, st), CUDA_SUCCESS);
            assert_eq!((d.cuStreamSynchronize)(st), CUDA_SUCCESS);
            assert_eq!((d.cuGraphExecDestroy)(ex), CUDA_SUCCESS);
            assert_eq!((d.cuGraphDestroy)(g), CUDA_SUCCESS);
        }
        ok!(rocsparse_set_stream(h, null_mut()));
        assert_eq!(unsafe { (d.cuStreamDestroy_v2)(st) }, CUDA_SUCCESS);
        let got = dec(t, &download::<u8>(pv as u64, v.len()));
        let want = exact(&c, &s, &a, &b, &v, [2.0, 0.0], [-1.0, 0.0]);
        assert_eq!(got, want, "alg {alg}");
        ok!(rocsparse_destroy_spmat_descr(dc));
        ok!(rocsparse_destroy_dnmat_descr(da));
        ok!(rocsparse_destroy_dnmat_descr(db));
        for p in [pa, pb, ia, ib, buf] {
            free(p as u64);
        }
    }
    ok!(rocsparse_destroy_handle(h));
}
