//! zlocm's rocSPARSE COO, COO AoS, ELL, BSR and sliced ELL SpMV against CPU emulations of rocSPARSE 7.2.4's kernels, bit for bit.
//!
//! Every precision of SpMV (compute, A, x; y of the compute type), index type, index base, pointer mode, operation
//! and algorithm the formats accept, through `rocsparse_spmv` and `rocsparse_v2_spmv` (sliced ELL only the
//! latter), on matrices whose shapes reach every kernel rocSPARSE's launch heuristics pick on gfx950 (64-lane
//! wavefronts, 256 compute units). The paths rocSPARSE computes with atomic additions (COO's atomic algorithm and
//! COO AoS's default, every transposed product) add in an order no emulation can know: they are checked on small
//! integers, whose sums are exact in any order, so bit for bit too. The others run on random fractions.
#![allow(clippy::macro_metavars_in_unsafe)] // `ok!` wraps the call it checks

#[path = "common/amdemu.rs"]
mod amdemu;
#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/sparse.rs"]
mod sparse;

use amdemu::{Am, C32, C64, Rng, dec, dt, enc, load, wf_sum};
use sparse::*;
use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_cuda::{CUDA_SUCCESS, driver};

const OP_N: u32 = rocsparse_operation_::rocsparse_operation_none;
const OP_T: u32 = rocsparse_operation_::rocsparse_operation_transpose;
const OP_C: u32 = rocsparse_operation_::rocsparse_operation_conjugate_transpose;
const I32: u32 = rocsparse_indextype_::rocsparse_indextype_i32;
const I64: u32 = rocsparse_indextype_::rocsparse_indextype_i64;
const ALG_DEFAULT: u32 = rocsparse_spmv_alg_::rocsparse_spmv_alg_default;
const ALG_COO: u32 = rocsparse_spmv_alg_::rocsparse_spmv_alg_coo;
const ALG_ATOMIC: u32 = rocsparse_spmv_alg_::rocsparse_spmv_alg_coo_atomic;
const ALG_ELL: u32 = rocsparse_spmv_alg_::rocsparse_spmv_alg_ell;
const ALG_BSR: u32 = rocsparse_spmv_alg_::rocsparse_spmv_alg_bsr;
const ALG_SELL: u32 = rocsparse_spmv_alg_::rocsparse_spmv_alg_sell;
const GENERAL: u32 = rocsparse_matrix_type_::rocsparse_matrix_type_general;
const SORTED: u32 = rocsparse_storage_mode_::rocsparse_storage_mode_sorted;
const DIR_ROW: u32 = rocsparse_direction_::rocsparse_direction_row;
const DIR_COL: u32 = rocsparse_direction_::rocsparse_direction_column;

/// rocSPARSE's SpMV precisions (compute, A, x); y is of the compute type.
const PRECS: [[u32; 3]; 12] = [
    [dt::C32, dt::C32, dt::C32],
    [dt::C32, dt::F32, dt::C32],
    [dt::C64, dt::C32, dt::C64],
    [dt::C64, dt::C64, dt::C64],
    [dt::C64, dt::F64, dt::C64],
    [dt::F32, dt::BF16, dt::BF16],
    [dt::F32, dt::F16, dt::F16],
    [dt::F32, dt::F32, dt::F32],
    [dt::F32, dt::I8, dt::I8],
    [dt::F64, dt::F32, dt::F64],
    [dt::F64, dt::F64, dt::F64],
    [dt::I32, dt::I8, dt::I8],
];

/// The (row or offset, column) index types of BSR and sliced ELL.
const PAIRS: [(u32, u32); 3] = [(I32, I32), (I64, I32), (I64, I64)];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Fmt {
    Coo,
    Aos,
    Ell,
    Sell,
    Bsr,
}

/// A matrix as stored: indices with the base added (ELL and sliced ELL padding -1), values exact in A's type.
#[derive(Clone, Debug)]
struct Mat {
    fmt: Fmt,
    /// Rows and columns (BSR: block rows and columns).
    m: i64,
    n: i64,
    /// The descriptor's nnz (BSR: blocks; sliced ELL: entries without padding).
    nnz: i64,
    /// ELL width, slice size, block dimension.
    dim: i64,
    colval: i64,
    dir: u32,
    base: i64,
    /// COO row indices, COO AoS pairs, slice offsets, BSR row offsets.
    row: Vec<i64>,
    /// COO, ELL, sliced ELL and BSR column indices.
    col: Vec<i64>,
    val: Vec<[f64; 2]>,
}

/// The shape of a test matrix: m x n (blocks for BSR), up to `per` entries (blocks) a row (exactly `per` when
/// `fixed`), the slice size or block dimension `dim`, and rows of `long` entries every 97th row.
#[derive(Clone, Copy, Debug)]
struct Shape {
    m: i64,
    n: i64,
    per: i64,
    fixed: bool,
    dim: i64,
    dir: u32,
    long: i64,
}

fn shape(m: i64, n: i64, per: i64) -> Shape {
    Shape { m, n, per, fixed: false, dim: 0, dir: DIR_ROW, long: 0 }
}

fn is_complex(t: u32) -> bool {
    matches!(t, dt::C32 | dt::C64)
}

/// A value of data type `t`, exact in it: a random fraction, or a small integer when `exact`.
fn value(r: &mut Rng, t: u32, exact: bool) -> [f64; 2] {
    let v = if exact {
        let re = r.below(9) as f64 - 4.0;
        let im = if is_complex(t) { r.below(9) as f64 - 4.0 } else { 0.0 };
        [re, im]
    } else {
        r.value(t)
    };
    dec(t, &enc(t, &[v]))[0]
}

fn values(r: &mut Rng, t: u32, n: usize, exact: bool) -> Vec<[f64; 2]> {
    (0..n).map(|_| value(r, t, exact)).collect()
}

/// The sorted distinct columns of every row.
fn pattern(r: &mut Rng, s: &Shape) -> Vec<Vec<i64>> {
    (0..s.m)
        .map(|i| {
            let k = if s.long > 0 && i % 97 == 5 {
                s.long
            } else if s.fixed {
                s.per
            } else {
                r.below(s.per as u64 + 1) as i64
            };
            let mut c: Vec<i64> = if k >= s.n {
                (0..s.n).collect()
            } else if s.fixed {
                // Exactly k distinct columns.
                let mut all: Vec<i64> = (0..s.n).collect();
                for j in 0..k as usize {
                    let p = j + r.below((s.n as usize - j) as u64) as usize;
                    all.swap(j, p);
                }
                all.truncate(k as usize);
                all
            } else {
                (0..k).map(|_| r.below(s.n as u64) as i64).collect()
            };
            c.sort();
            c.dedup();
            c
        })
        .collect()
}

fn build(fmt: Fmt, s: &Shape, r: &mut Rng, adt: u32, exact: bool, base: i64) -> Mat {
    let pat = pattern(r, s);
    let mut mat = Mat {
        fmt,
        m: s.m,
        n: s.n,
        nnz: 0,
        dim: s.dim,
        colval: 0,
        dir: s.dir,
        base,
        row: vec![],
        col: vec![],
        val: vec![],
    };
    let nnz: usize = pat.iter().map(|c| c.len()).sum();
    match fmt {
        Fmt::Coo | Fmt::Aos => {
            for (i, cols) in pat.iter().enumerate() {
                for &c in cols {
                    if fmt == Fmt::Coo {
                        mat.row.push(i as i64 + base);
                        mat.col.push(c + base);
                    } else {
                        mat.row.extend([i as i64 + base, c + base]);
                    }
                    mat.val.push(value(r, adt, exact));
                }
            }
            mat.nnz = nnz as i64;
        }
        Fmt::Ell => {
            let w = pat.iter().map(|c| c.len()).max().unwrap_or(0);
            let m = s.m as usize;
            mat.col = vec![-1; m * w];
            mat.val = vec![[0.0, 0.0]; m * w];
            for (i, cols) in pat.iter().enumerate() {
                for (p, &c) in cols.iter().enumerate() {
                    mat.col[p * m + i] = c + base;
                    mat.val[p * m + i] = value(r, adt, exact);
                }
            }
            mat.dim = w as i64;
            mat.nnz = (m * w) as i64;
        }
        Fmt::Sell => {
            let sz = s.dim as usize;
            let nslices = (s.m as usize).div_ceil(sz);
            mat.row.push(base);
            for sl in 0..nslices {
                let rows = &pat[sl * sz..((sl + 1) * sz).min(pat.len())];
                let w = rows.iter().map(|c| c.len()).max().unwrap_or(0);
                let start = mat.col.len();
                mat.col.extend(std::iter::repeat_n(-1, w * sz));
                mat.val.extend(std::iter::repeat_n([0.0, 0.0], w * sz));
                for (ri, cols) in rows.iter().enumerate() {
                    for (p, &c) in cols.iter().enumerate() {
                        mat.col[start + p * sz + ri] = c + base;
                        mat.val[start + p * sz + ri] = value(r, adt, exact);
                    }
                }
                mat.row.push(mat.col.len() as i64 + base);
            }
            mat.nnz = nnz as i64;
            mat.colval = mat.col.len() as i64;
        }
        Fmt::Bsr => {
            let d2 = (s.dim * s.dim) as usize;
            mat.row.push(base);
            for cols in &pat {
                for &c in cols {
                    mat.col.push(c + base);
                    for _ in 0..d2 {
                        mat.val.push(value(r, adt, exact));
                    }
                }
                mat.row.push(mat.col.len() as i64 + base);
            }
            mat.nnz = mat.col.len() as i64;
        }
    }
    mat
}

/// The lengths of x and y for `op`.
fn lens(mat: &Mat, op: u32) -> (usize, usize) {
    let d = if mat.fmt == Fmt::Bsr { mat.dim } else { 1 };
    let (m, n) = ((mat.m * d) as usize, (mat.n * d) as usize);
    if op == OP_N { (n, m) } else { (m, n) }
}

/// Whether rocSPARSE adds with atomics.
fn atomic(fmt: Fmt, op: u32, alg: u32) -> bool {
    match fmt {
        Fmt::Coo => op != OP_N || alg == ALG_ATOMIC,
        Fmt::Aos => op != OP_N || alg != ALG_COO,
        Fmt::Ell | Fmt::Sell => op != OP_N,
        Fmt::Bsr => false,
    }
}

/// One SpMV.
struct Run<'a> {
    mat: &'a Mat,
    it: u32,
    jt: u32,
    adt: u32,
    xdt: u32,
    t: u32,
    op: u32,
    alg: u32,
    device: bool,
    v2: bool,
    mtype: u32,
    storage: u32,
    alpha: [f64; 2],
    beta: [f64; 2],
    x: Vec<[f64; 2]>,
    y: Vec<[f64; 2]>,
}

fn idx_bytes(v: &[i64], t: u32) -> Vec<u8> {
    if t == I64 {
        v.iter().flat_map(|i| i.to_le_bytes()).collect()
    } else {
        v.iter().flat_map(|&i| (i as i32).to_le_bytes()).collect()
    }
}

fn stream(h: rocsparse_handle) -> *mut c_void {
    let d = driver().unwrap();
    let mut s = null_mut();
    assert_eq!(unsafe { (d.cuStreamCreate)(&mut s, 1) }, CUDA_SUCCESS);
    ok!(rocsparse_set_stream(h, s as hipStream_t));
    s.cast()
}

/// Captures `f`'s work on stream `s`, checks the graph holds no allocation, free or host node, and runs it.
fn capture(s: *mut c_void, f: impl FnOnce() -> u32) -> u32 {
    let d = driver().unwrap();
    let s = s.cast();
    assert_eq!(unsafe { (d.cuStreamBeginCapture_v2)(s, 1) }, CUDA_SUCCESS);
    let status = f();
    let mut g = null_mut();
    assert_eq!(unsafe { (d.cuStreamEndCapture)(s, &mut g) }, CUDA_SUCCESS, "capture");
    if status != 0 {
        return status;
    }
    let mut n = 0usize;
    assert_eq!(unsafe { (d.cuGraphGetNodes)(g, null_mut(), &mut n) }, CUDA_SUCCESS);
    let mut nodes = vec![null_mut(); n];
    assert_eq!(unsafe { (d.cuGraphGetNodes)(g, nodes.as_mut_ptr(), &mut n) }, CUDA_SUCCESS);
    assert!(n > 0, "an empty graph");
    for &node in &nodes {
        let mut t = 0;
        assert_eq!(unsafe { (d.cuGraphNodeGetType)(node, &mut t) }, CUDA_SUCCESS);
        // 10 and 11: allocations and frees; 3: host functions.
        assert!(![10, 11, 3].contains(&t), "a node of type {t}");
    }
    let mut e = null_mut();
    unsafe {
        assert_eq!((d.cuGraphInstantiateWithFlags)(&mut e, g, 0), CUDA_SUCCESS);
        assert_eq!((d.cuGraphLaunch)(e, s), CUDA_SUCCESS);
        assert_eq!((d.cuStreamSynchronize)(s), CUDA_SUCCESS);
        assert_eq!((d.cuGraphExecDestroy)(e), CUDA_SUCCESS);
        assert_eq!((d.cuGraphDestroy)(g), CUDA_SUCCESS);
    }
    0
}

/// Runs `r` on the device (the compute stage captured in a graph when `cap`): y's bytes, or the first status
/// that is not a success.
fn gpu(h: rocsparse_handle, r: &Run, cap: bool) -> Result<Vec<u8>, u32> {
    let m = r.mat;
    let ct = if matches!(m.fmt, Fmt::Sell | Fmt::Bsr) { r.jt } else { r.it };
    let drow = cuda::upload(&idx_bytes(&m.row, r.it));
    let dcol = cuda::upload(&idx_bytes(&m.col, ct));
    let dval = cuda::upload(&enc(r.adt, &m.val));
    let dx = cuda::upload(&enc(r.xdt, &r.x));
    let dy = cuda::upload(&enc(r.t, &r.y));
    let (drow_, dcol_, dval_) = (drow as *mut c_void, dcol as *mut c_void, dval as *mut c_void);
    let base = m.base as u32;
    let mut a = null_mut();
    let st = unsafe {
        match m.fmt {
            Fmt::Coo => rocsparse_create_coo_descr(&mut a, m.m, m.n, m.nnz, drow_, dcol_, dval_, r.it, base, r.adt),
            Fmt::Aos => rocsparse_create_coo_aos_descr(&mut a, m.m, m.n, m.nnz, drow_, dval_, r.it, base, r.adt),
            Fmt::Ell => rocsparse_create_ell_descr(&mut a, m.m, m.n, dcol_, dval_, m.dim, r.it, base, r.adt),
            Fmt::Sell => rocsparse_create_sell_descr(
                &mut a, m.m, m.n, m.nnz, m.dim, m.colval, drow_, dcol_, dval_, r.it, r.jt, base, r.adt,
            ),
            Fmt::Bsr => rocsparse_create_bsr_descr(
                &mut a, m.m, m.n, m.nnz, m.dir, m.dim, drow_, dcol_, dval_, r.it, r.jt, base, r.adt,
            ),
        }
    };
    let free_all = || {
        for p in [drow, dcol, dval, dx] {
            cuda::free(p);
        }
    };
    if st != 0 {
        free_all();
        cuda::free(dy);
        return Err(st);
    }
    {
        use rocsparse_spmat_attribute_::*;
        ok!(rocsparse_spmat_set_attribute(a, rocsparse_spmat_matrix_type, (&r.mtype as *const u32).cast(), 4));
        ok!(rocsparse_spmat_set_attribute(a, rocsparse_spmat_storage_mode, (&r.storage as *const u32).cast(), 4));
    }
    let (xl, yl) = (r.x.len() as i64, r.y.len() as i64);
    let (mut vx, mut vy) = (null_mut(), null_mut());
    ok!(rocsparse_create_dnvec_descr(&mut vx, xl, dx as *mut c_void, r.xdt));
    ok!(rocsparse_create_dnvec_descr(&mut vy, yl, dy as *mut c_void, r.t));
    let (ab, bb) = (enc(r.t, &[r.alpha]), enc(r.t, &[r.beta]));
    let (da, db) = if r.device { (cuda::upload(&ab), cuda::upload(&bb)) } else { (0, 0) };
    let (pa, pb): (*const c_void, *const c_void) =
        if r.device { (da as *const c_void, db as *const c_void) } else { (ab.as_ptr().cast(), bb.as_ptr().cast()) };
    let mode = if r.device { rocsparse_pointer_mode_::rocsparse_pointer_mode_device } else { 0 };
    ok!(rocsparse_set_pointer_mode(h, mode));
    let s = if cap {
        // Wait for pageable input uploads on the default stream before using the buffers on a nonblocking stream.
        let d = driver().unwrap();
        assert_eq!(unsafe { (d.cuStreamSynchronize)(null_mut()) }, CUDA_SUCCESS);
        stream(h)
    } else {
        null_mut()
    };
    let mut status = 0;
    unsafe {
        if r.v2 {
            use rocsparse_spmv_input_::*;
            use rocsparse_v2_spmv_stage_::*;
            let mut d = null_mut();
            ok!(rocsparse_create_spmv_descr(&mut d));
            let set = |input: u32, v: u32| {
                ok!(rocsparse_spmv_set_input(h, d, input, (&v as *const u32).cast(), 4, null_mut()));
            };
            set(rocsparse_spmv_input_alg, r.alg);
            set(rocsparse_spmv_input_operation, r.op);
            set(rocsparse_spmv_input_scalar_datatype, r.t);
            set(rocsparse_spmv_input_compute_datatype, r.t);
            let mut size = 0;
            ok!(rocsparse_v2_spmv_buffer_size(
                h,
                d,
                a,
                vx,
                vy,
                rocsparse_v2_spmv_stage_analysis,
                &mut size,
                null_mut()
            ));
            assert_eq!(size, 0);
            status =
                rocsparse_v2_spmv(h, d, pa, a, vx, pb, vy, rocsparse_v2_spmv_stage_analysis, 0, null_mut(), null_mut());
            if status == 0 {
                let go = || {
                    rocsparse_v2_spmv(
                        h,
                        d,
                        pa,
                        a,
                        vx,
                        pb,
                        vy,
                        rocsparse_v2_spmv_stage_compute,
                        0,
                        null_mut(),
                        null_mut(),
                    )
                };
                status = if cap { capture(s, go) } else { go() };
            }
            ok!(rocsparse_destroy_spmv_descr(d));
        } else {
            use rocsparse_spmv_stage_::*;
            let mut size = 0;
            for stage in
                [rocsparse_spmv_stage_buffer_size, rocsparse_spmv_stage_preprocess, rocsparse_spmv_stage_compute]
            {
                let mut go = || rocsparse_spmv(h, r.op, pa, a, vx, pb, vy, r.t, r.alg, stage, &mut size, null_mut());
                status = if cap && stage == rocsparse_spmv_stage_compute { capture(s, go) } else { go() };
                if status != 0 {
                    break;
                }
            }
        }
    }
    ok!(rocsparse_set_pointer_mode(h, 0));
    if cap {
        let d = driver().unwrap();
        ok!(rocsparse_set_stream(h, null_mut()));
        assert_eq!(unsafe { (d.cuStreamDestroy_v2)(s.cast()) }, CUDA_SUCCESS);
    }
    ok!(rocsparse_destroy_dnvec_descr(vx));
    ok!(rocsparse_destroy_dnvec_descr(vy));
    ok!(rocsparse_destroy_spmat_descr(a));
    let y = cuda::download::<u8>(dy, r.y.len() * amdemu::dsize(r.t));
    free_all();
    if r.device {
        cuda::free(da);
        cuda::free(db);
    }
    if status != 0 { Err(status) } else { Ok(y) }
}

// ---- emulations ----

fn is_one<T: Am>(v: T) -> bool {
    v.c2() == [1.0, 0.0]
}

/// scale_array.
fn scale<T: Am>(y: &mut [T], beta: T) {
    if is_one(beta) {
        return;
    }
    for v in y {
        *v = if beta.is_zero() { T::zero() } else { v.mul(beta) };
    }
}

/// y = beta != 0 ? fma(beta, y, alpha * sum) : alpha * sum.
fn out<T: Am>(y: &mut T, alpha: T, beta: T, sum: T) {
    *y = if !beta.is_zero() { beta.fma(*y, alpha.mul(sum)) } else { alpha.mul(sum) };
}

/// The stored entries (row, column, value), 0-based, without padding.
fn entries<T: Am>(m: &Mat, av: &[T]) -> Vec<(usize, usize, T)> {
    let b = m.base;
    let mut e = vec![];
    match m.fmt {
        Fmt::Coo => {
            for k in 0..m.nnz as usize {
                e.push(((m.row[k] - b) as usize, (m.col[k] - b) as usize, av[k]));
            }
        }
        Fmt::Aos => {
            for k in 0..m.nnz as usize {
                e.push(((m.row[2 * k] - b) as usize, (m.row[2 * k + 1] - b) as usize, av[k]));
            }
        }
        Fmt::Ell => {
            for i in 0..m.m as usize {
                for p in 0..m.dim as usize {
                    let c = m.col[p * m.m as usize + i] - b;
                    if c < 0 || c >= m.n {
                        break;
                    }
                    e.push((i, c as usize, av[p * m.m as usize + i]));
                }
            }
        }
        Fmt::Sell => {
            let s = m.dim as usize;
            for sl in 0..m.row.len() - 1 {
                let (st, en) = ((m.row[sl] - b) as usize, (m.row[sl + 1] - b) as usize);
                for j in st..en {
                    let (i, c) = (sl * s + (j - st) % s, m.col[j] - b);
                    if c >= 0 && i < m.m as usize {
                        e.push((i, c as usize, av[j]));
                    }
                }
            }
        }
        Fmt::Bsr => unreachable!(),
    }
    e
}

/// What atomic additions of exact values make in any order.
fn emu_atomic<T: Am>(e: &[(usize, usize, T)], op: u32, x: &[T], alpha: T, beta: T, y: &mut [T]) {
    if alpha.is_zero() && is_one(beta) {
        return;
    }
    scale(y, beta);
    if alpha.is_zero() {
        return;
    }
    for &(i, c, a) in e {
        if op == OP_N {
            y[i] = y[i].add(alpha.mul(a.mul(x[c])));
        } else {
            y[c] = y[c].add(alpha.mul(a.conj_if(op == OP_C)).mul(x[i]));
        }
    }
}

/// The segmented scan of a block of 256.
fn seg_scan<T: Am>(row: &[i64], val: &mut [T]) {
    let mut j = 1;
    while j < 256 {
        let prev = val.to_vec();
        for t in j..256 {
            if row[t] == row[t - j] {
                val[t] = prev[t].add(prev[t - j]);
            }
        }
        j <<= 1;
    }
}

/// coomvn_segmented_loops<256> and coomvn_segmented_loops_reduce<256> (scale_array first).
fn emu_coo_seg<T: Am>(e: &[(usize, usize, T)], x: &[T], alpha: T, beta: T, y: &mut [T]) {
    if alpha.is_zero() && is_one(beta) {
        return;
    }
    scale(y, beta);
    if alpha.is_zero() {
        return;
    }
    let nnz = e.len() as i64;
    let maxblocks = (2 * 256 * 1024 - 1) / 256 + 1;
    let nblocks = ((nnz - 1) / 256 + 1).min(maxblocks);
    let nloops = (nnz - 1) / (256 * nblocks) + 1;
    let entry = |idx: i64| -> (i64, T) {
        if idx < nnz {
            let (i, c, a) = e[idx as usize];
            (i as i64, a.mul(x[c]))
        } else {
            (-1, T::zero())
        }
    };
    let mut red = vec![];
    for b in 0..nblocks {
        let mut srow = vec![-1i64; 256];
        let mut sval = vec![T::zero(); 256];
        for l in 0..nloops {
            let idx0 = b * nloops * 256 + l * 256;
            let mut row = vec![0i64; 256];
            let mut val = vec![T::zero(); 256];
            for t in 0..256 {
                (row[t], val[t]) = entry(idx0 + t as i64);
            }
            if l > 0 {
                let prev = srow[255];
                if row[0] == prev {
                    val[0] = val[0].add(sval[255]);
                } else if prev >= 0 {
                    y[prev as usize] = alpha.fma(sval[255], y[prev as usize]);
                }
            }
            seg_scan(&row, &mut val);
            for t in 0..255 {
                if row[t] != row[t + 1] && row[t] >= 0 {
                    y[row[t] as usize] = alpha.fma(val[t], y[row[t] as usize]);
                }
            }
            srow = row;
            sval = val;
        }
        red.push((srow[255], alpha.mul(sval[255])));
    }
    for chunk in red.chunks(256) {
        let mut rows = vec![-1i64; 256];
        let mut vals = vec![T::zero(); 256];
        for (t, &(r, v)) in chunk.iter().enumerate() {
            (rows[t], vals[t]) = (r, v);
        }
        let mut j = 1;
        while j < 256 {
            let prev = vals.clone();
            for t in 0..256 {
                let v = if t >= j && rows[t] == rows[t - j] { prev[t - j] } else { T::zero() };
                vals[t] = prev[t].add(v);
            }
            j <<= 1;
        }
        for t in 0..256 {
            let next = if t < 255 { rows[t + 1] } else { -1 };
            if rows[t] != next && rows[t] >= 0 {
                y[rows[t] as usize] = y[rows[t] as usize].add(vals[t]);
            }
        }
    }
}

/// ellmvn_kernel.
fn emu_ell<T: Am>(m: &Mat, av: &[T], x: &[T], alpha: T, beta: T, y: &mut [T]) {
    if alpha.is_zero() && is_one(beta) {
        return;
    }
    let rows = m.m as usize;
    for (i, yi) in y.iter_mut().enumerate() {
        let mut sum = T::zero();
        for p in 0..m.dim as usize {
            let c = m.col[p * rows + i] - m.base;
            if c < 0 || c >= m.n {
                break;
            }
            sum = av[p * rows + i].fma(x[c as usize], sum);
        }
        out(yi, alpha, beta, sum);
    }
}

/// sellmvn_kernel<8> (slices up to 128 rows) and sellmvn_large_slice_kernel<256>.
fn emu_sell<T: Am>(m: &Mat, av: &[T], x: &[T], alpha: T, beta: T, y: &mut [T]) {
    if alpha.is_zero() && is_one(beta) {
        return;
    }
    let (s, b, rows) = (m.dim as usize, m.base, m.m as usize);
    let sum_from = |st: usize, en: usize, first: usize, step: usize| {
        let mut sum = T::zero();
        let mut j = st + first;
        while j < en {
            let c = m.col[j] - b;
            if c >= 0 {
                sum = av[j].fma(x[c as usize], sum);
            }
            j += step;
        }
        sum
    };
    for sl in 0..m.row.len() - 1 {
        let (st, en) = ((m.row[sl] - b) as usize, (m.row[sl + 1] - b) as usize);
        if s <= 128 {
            let mut sh = vec![T::zero(); 8 * s];
            for ty in 0..8 {
                for tx in 0..s {
                    if sl * s + tx < rows {
                        sh[s * ty + tx] = sum_from(st, en, s * ty + tx, 8 * s);
                    }
                }
            }
            for level in [4, 2, 1] {
                for ty in 0..level {
                    for tx in 0..s {
                        sh[s * ty + tx] = sh[s * ty + tx].add(sh[s * (ty + level) + tx]);
                    }
                }
            }
            for tx in 0..s {
                if sl * s + tx < rows {
                    out(&mut y[sl * s + tx], alpha, beta, sh[tx]);
                }
            }
        } else {
            for lr in 0..s {
                if sl * s + lr < rows {
                    let sum = sum_from(st, en, lr, s);
                    out(&mut y[sl * s + lr], alpha, beta, sum);
                }
            }
        }
    }
}

/// bsrxmvn's kernels as bsrmv_template_dispatch picks them for 64-lane wavefronts.
fn emu_bsr<T: Am>(m: &Mat, av: &[T], x: &[T], alpha: T, beta: T, y: &mut [T], floats: bool) {
    if alpha.is_zero() && is_one(beta) {
        return;
    }
    let (d, b) = (m.dim as usize, m.base);
    let d2 = d * d;
    let ptr: Vec<usize> = m.row.iter().map(|&v| (v - b) as usize).collect();
    let col: Vec<usize> = m.col.iter().map(|&v| (v - b) as usize).collect();
    let row_dir = m.dir == DIR_ROW;
    // Entry (r, c) of block j.
    let at = |j: usize, r: usize, c: usize| av[d2 * j + if row_dir { r * d + c } else { r + c * d }];
    for row in 0..m.m as usize {
        let (begin, end) = (ptr[row], ptr[row + 1]);
        match d {
            2..=4 => {
                let bpr = m.nnz / m.m;
                let wf = [8, 16, 32, 64].iter().take_while(|&&b| bpr >= b).count();
                let wf = 4 << wf;
                for r in 0..d {
                    let lanes: Vec<T> = (0..wf)
                        .map(|l| {
                            let mut s = T::zero();
                            for j in (begin + l..end).step_by(wf) {
                                for c in 0..d {
                                    s = at(j, r, c).fma(x[col[j] * d + c], s);
                                }
                            }
                            s
                        })
                        .collect();
                    out(&mut y[row * d + r], alpha, beta, wf_sum(&lanes));
                }
            }
            5 | 8 if floats => {
                for li in 0..d {
                    let fk: Vec<T> = (0..d)
                        .map(|lj| {
                            let mut f = T::zero();
                            for j in begin..end {
                                f = at(j, li, lj).fma(x[lj + col[j] * d], f);
                            }
                            f
                        })
                        .collect();
                    let mut f1 = fk[0];
                    for v in &fk[1..] {
                        f1 = f1.add(*v);
                    }
                    let g = row * d + li;
                    y[g] = beta.fma(y[g], alpha.mul(f1));
                }
            }
            5 | 8 | 16 | 17..=32 => {
                let bs = match d {
                    5 => 50,
                    8 => 128,
                    16 => 256,
                    _ => d2,
                };
                let nb = bs / d2;
                let mut s: Vec<T> = (0..bs)
                    .map(|t| {
                        let idx = if row_dir { t % d } else { (t / d) % d };
                        let mut sum = T::zero();
                        for j in (begin..end).step_by(nb) {
                            let k = j + t / d2;
                            if k < end {
                                sum = av[k * d2 + t % d2].fma(x[col[k] * d + idx], sum);
                            }
                        }
                        sum
                    })
                    .collect();
                let mut step = |cond: &dyn Fn(usize) -> bool, off: usize| {
                    for t in 0..bs {
                        if cond(t) {
                            s[t] = s[t].add(s[t + off]);
                        }
                    }
                };
                let lid = |t: usize| t % d;
                let col_final = !row_dir;
                match (d, col_final) {
                    (5, true) => {
                        step(&|t| t < 10, 40);
                        step(&|t| t < 20, 20);
                        step(&|t| t < 10, 10);
                    }
                    (5, false) => {
                        step(&|t| t < 25, 25);
                        step(&|t| lid(t) < 1, 4);
                        step(&|t| lid(t) < 2, 2);
                    }
                    (8, true) => {
                        step(&|t| t < 64, 64);
                        step(&|t| t < 32, 32);
                        step(&|t| t < 16, 16);
                    }
                    (8, false) => {
                        step(&|t| t < 64, 64);
                        step(&|t| lid(t) < 4, 4);
                        step(&|t| lid(t) < 2, 2);
                    }
                    (16, true) => {
                        step(&|t| t < 128, 128);
                        step(&|t| t < 64, 64);
                        step(&|t| t < 32, 32);
                    }
                    (16, false) => {
                        step(&|t| lid(t) < 8, 8);
                        step(&|t| lid(t) < 4, 4);
                        step(&|t| lid(t) < 2, 2);
                    }
                    (_, true) => {
                        step(&|t| t < d2 - d * 16, d * 16);
                        step(&|t| t < d * 8, d * 8);
                        step(&|t| t < d * 4, d * 4);
                        step(&|t| t < d * 2, d * 2);
                    }
                    (_, false) => {
                        step(&|t| lid(t) + 16 < d, 16);
                        step(&|t| lid(t) < 8, 8);
                        step(&|t| lid(t) < 4, 4);
                        step(&|t| lid(t) < 2, 2);
                    }
                }
                for t in 0..d {
                    let sum = if col_final { s[t].add(s[t + d]) } else { s[t * d].add(s[t * d + 1]) };
                    out(&mut y[row * d + t], alpha, beta, sum);
                }
            }
            _ => {
                let wf = if d <= 8 {
                    8
                } else if d <= 16 {
                    16
                } else {
                    32
                };
                for bi in 0..d {
                    let lanes: Vec<T> = (0..wf)
                        .map(|l| {
                            let mut s = T::zero();
                            for j in begin..end {
                                for bj in (l..d).step_by(wf) {
                                    s = at(j, bi, bj).fma(x[d * col[j] + bj], s);
                                }
                            }
                            s
                        })
                        .collect();
                    out(&mut y[row * d + bi], alpha, beta, wf_sum(&lanes));
                }
            }
        }
    }
}

/// rocSPARSE's result for `r`.
fn emulate<T: Am>(r: &Run) -> Vec<T> {
    let m = r.mat;
    let (alpha, beta) = (T::of(r.alpha), T::of(r.beta));
    let x: Vec<T> = r.x.iter().map(|v| T::of(*v)).collect();
    let mut y: Vec<T> = r.y.iter().map(|v| T::of(*v)).collect();
    let av: Vec<T> = m.val.iter().map(|v| T::of(*v)).collect();
    // The quick return of an empty matrix: y scaled by beta.
    let width = match m.fmt {
        Fmt::Ell => m.dim,
        _ => m.nnz,
    };
    if m.m == 0 || m.n == 0 || width == 0 {
        scale(&mut y, beta);
        return y;
    }
    // sellmv_template's quick return for a host alpha of 0: y scaled by beta.
    if m.fmt == Fmt::Sell && !r.device && alpha.is_zero() {
        scale(&mut y, beta);
        return y;
    }
    if m.fmt == Fmt::Bsr {
        let floats = r.t == dt::F32 && r.adt == dt::F32 && r.xdt == dt::F32;
        emu_bsr(m, &av, &x, alpha, beta, &mut y, floats);
    } else if atomic(m.fmt, r.op, r.alg) {
        emu_atomic(&entries(m, &av), r.op, &x, alpha, beta, &mut y);
    } else {
        match m.fmt {
            Fmt::Coo | Fmt::Aos => emu_coo_seg(&entries(m, &av), &x, alpha, beta, &mut y),
            Fmt::Ell => emu_ell(m, &av, &x, alpha, beta, &mut y),
            _ => emu_sell(m, &av, &x, alpha, beta, &mut y),
        }
    }
    y
}

fn compare<T: Am>(r: &Run, got: &[u8]) -> Result<(), String> {
    let want = emulate::<T>(r);
    let got: Vec<T> = load(r.t, got);
    for (i, (g, w)) in got.iter().zip(&want).enumerate() {
        if !g.same(*w) {
            return Err(format!("y[{i}] = {g:?}, rocSPARSE's {w:?}"));
        }
    }
    Ok(())
}

fn check(h: rocsparse_handle, r: &Run, cap: bool) -> Result<(), String> {
    let got = gpu(h, r, cap).map_err(|s| format!("status {s}"))?;
    match r.t {
        dt::F32 => compare::<f32>(r, &got),
        dt::F64 => compare::<f64>(r, &got),
        dt::C32 => compare::<C32>(r, &got),
        dt::C64 => compare::<C64>(r, &got),
        _ => compare::<i32>(r, &got),
    }
}

/// A test case: the matrix of `fmt` and `s` and its vectors drawn from `seed`, alpha and beta among random values,
/// 0 and 1 by `seed`.
#[derive(Clone, Copy, Debug)]
struct Case {
    fmt: Fmt,
    s: Shape,
    op: u32,
    alg: u32,
    prec: [u32; 3],
    it: u32,
    jt: u32,
    base: i64,
    device: bool,
    v2: bool,
    seed: u64,
}

fn make<'a>(c: &Case, mat: &'a Mat, r: &mut Rng) -> Run<'a> {
    let exact = atomic(c.fmt, c.op, c.alg);
    let (xl, yl) = lens(mat, c.op);
    let t = c.prec[0];
    let x = values(r, c.prec[2], xl, exact);
    let y = values(r, t, yl, exact);
    let (a, b) = (value(r, t, exact), value(r, t, exact));
    let (alpha, beta) = match c.seed % 5 {
        0 => (a, b),
        1 => (a, [0.0, 0.0]),
        2 => ([0.0, 0.0], b),
        3 => ([0.0, 0.0], [1.0, 0.0]),
        _ => (a, [1.0, 0.0]),
    };
    Run {
        mat,
        it: c.it,
        jt: c.jt,
        adt: c.prec[1],
        xdt: c.prec[2],
        t,
        op: c.op,
        alg: c.alg,
        device: c.device,
        v2: c.v2,
        mtype: GENERAL,
        storage: SORTED,
        alpha,
        beta,
        x,
        y,
    }
}

fn run_case(h: rocsparse_handle, c: &Case, cap: bool) {
    let mut r = Rng::new(c.seed);
    let mat = build(c.fmt, &c.s, &mut r, c.prec[1], atomic(c.fmt, c.op, c.alg), c.base);
    let run = make(c, &mat, &mut r);
    if let Err(e) = check(h, &run, cap) {
        panic!("{c:?}: {e}");
    }
}

/// Every precision, index type (pair), base, pointer mode, operation and algorithm of `fmt` on `s`, version 1 and
/// 2 alternately (sliced ELL version 2 only).
fn sweep(h: rocsparse_handle, fmt: Fmt, shapes: &[Shape], ops: &[u32], algs: &[u32], pairs: &[(u32, u32)]) -> usize {
    let mut k = 0u64;
    for s in shapes {
        for prec in PRECS {
            for &(it, jt) in pairs {
                for base in [0, 1] {
                    for device in [false, true] {
                        for &op in ops {
                            for &alg in algs {
                                k += 1;
                                let v2 = fmt == Fmt::Sell || k.is_multiple_of(2);
                                let c = Case { fmt, s: *s, op, alg, prec, it, jt, base, device, v2, seed: k };
                                run_case(h, &c, false);
                            }
                        }
                    }
                }
            }
        }
    }
    k as usize
}

/// Stream capture forbids the other tests' context synchronizations meanwhile: they share this lock, the capture
/// test holds it alone.
static GPU: std::sync::RwLock<()> = std::sync::RwLock::new(());

fn shared() -> std::sync::RwLockReadGuard<'static, ()> {
    GPU.read().unwrap_or_else(|e| e.into_inner())
}

const SINGLE: [(u32, u32); 2] = [(I32, I32), (I64, I64)];

#[test]
fn coo() {
    let _gpu = shared();
    let Some(h) = setup() else { return };
    // About 600 entries: three blocks of the segmented algorithm, carries between them.
    let n = sweep(h, Fmt::Coo, &[shape(61, 47, 20)], &[OP_N, OP_T, OP_C], &[ALG_DEFAULT, ALG_COO, ALG_ATOMIC], &SINGLE);
    eprintln!("coo: {n} cases");
    ok!(rocsparse_destroy_handle(h));
}

#[test]
fn coo_aos() {
    let _gpu = shared();
    let Some(h) = setup() else { return };
    let n = sweep(h, Fmt::Aos, &[shape(61, 47, 20)], &[OP_N, OP_T, OP_C], &[ALG_DEFAULT, ALG_COO, ALG_ATOMIC], &SINGLE);
    eprintln!("coo aos: {n} cases");
    ok!(rocsparse_destroy_handle(h));
}

#[test]
fn ell() {
    let _gpu = shared();
    let Some(h) = setup() else { return };
    // 1100 rows: three blocks of ellmvn_kernel<512>, two of ellmvt_kernel<1024>.
    let n = sweep(h, Fmt::Ell, &[shape(1100, 300, 9)], &[OP_N, OP_T, OP_C], &[ALG_DEFAULT, ALG_ELL], &SINGLE);
    eprintln!("ell: {n} cases");
    ok!(rocsparse_destroy_handle(h));
}

#[test]
fn sell() {
    let _gpu = shared();
    let Some(h) = setup() else { return };
    // Slices of 5 and 64 rows (sellmvn_kernel<8>, a grid of sqrt(slices) x ..), and 200 (the large slice kernels).
    let shapes = [
        Shape { dim: 5, ..shape(203, 71, 30) },
        Shape { dim: 64, ..shape(300, 71, 12) },
        Shape { dim: 200, ..shape(450, 71, 9) },
    ];
    let n = sweep(h, Fmt::Sell, &shapes, &[OP_N, OP_T, OP_C], &[ALG_DEFAULT, ALG_SELL], &PAIRS);
    eprintln!("sell: {n} cases");
    ok!(rocsparse_destroy_handle(h));
}

#[test]
fn bsr() {
    let _gpu = shared();
    let Some(h) = setup() else { return };
    // Every precision, index pair, base and pointer mode on blocks of 3 (bsrxmvn_3x3) and 5 (sbsrxmvn_5x5 for
    // floats, bsrxmvn_5x5 otherwise), both storage directions.
    let mut shapes = vec![];
    for dim in [3, 5] {
        for dir in [DIR_ROW, DIR_COL] {
            shapes.push(Shape { dim, dir, ..shape(9, 7, 4) });
        }
    }
    let n = sweep(h, Fmt::Bsr, &shapes, &[OP_N], &[ALG_DEFAULT, ALG_BSR], &PAIRS);
    eprintln!("bsr: {n} cases");
    ok!(rocsparse_destroy_handle(h));
}

#[test]
fn bsr_block_dims() {
    let _gpu = shared();
    let Some(h) = setup() else { return };
    // Every kernel by block dimension (2, 3, 4; sbsrxmvn and bsrxmvn 5x5 and 8x8; 16x16; 17_32; general with
    // wavefronts of 8, 16 and 32 lanes), each precision, the index pair, base and pointer mode rotating.
    let mut k = 0u64;
    for dim in [2, 3, 4, 5, 6, 7, 8, 9, 15, 16, 17, 24, 31, 32, 33, 40] {
        for dir in [DIR_ROW, DIR_COL] {
            for prec in PRECS {
                k += 1;
                let (it, jt) = PAIRS[k as usize % 3];
                let s = Shape { dim, dir, ..shape(5, 6, 3) };
                let c = Case {
                    fmt: Fmt::Bsr,
                    s,
                    op: OP_N,
                    alg: ALG_BSR,
                    prec,
                    it,
                    jt,
                    base: (k / 3 % 2) as i64,
                    device: k / 6 % 2 == 1,
                    v2: k.is_multiple_of(2),
                    seed: k,
                };
                run_case(h, &c, false);
            }
        }
    }
    eprintln!("bsr block dims: {k} cases");
    ok!(rocsparse_destroy_handle(h));
}

#[test]
fn bsr_wavefront_sizes() {
    let _gpu = shared();
    let Some(h) = setup() else { return };
    // bsrxmvn_2x2, 3x3 and 4x4 with 4, 8, 16, 32 and 64 lanes a block row (blocks per row below 8, 16, 32, 64
    // and above), over several blocks of rows.
    let mut k = 0u64;
    for dim in [2, 3, 4] {
        for per in [3, 9, 20, 40, 70] {
            for dir in [DIR_ROW, DIR_COL] {
                for prec in [PRECS[3], PRECS[6], PRECS[8], PRECS[10], PRECS[11]] {
                    k += 1;
                    let s = Shape { dim, dir, fixed: true, ..shape(70, 90, per) };
                    let c = Case {
                        fmt: Fmt::Bsr,
                        s,
                        op: OP_N,
                        alg: ALG_DEFAULT,
                        prec,
                        it: PAIRS[k as usize % 3].0,
                        jt: PAIRS[k as usize % 3].1,
                        base: (k % 2) as i64,
                        device: k / 2 % 2 == 1,
                        v2: k / 4 % 2 == 1,
                        seed: k * 7 + 1,
                    };
                    run_case(h, &c, false);
                }
            }
        }
    }
    eprintln!("bsr wavefront sizes: {k} cases");
    ok!(rocsparse_destroy_handle(h));
}

#[test]
fn coo_large() {
    let _gpu = shared();
    let Some(h) = setup() else { return };
    // About 1.3 million entries: 2048 blocks of the segmented algorithm looping 3 times, 8 chunks of the reduction;
    // rows of 3000 entries for the atomic algorithm's two loops (its analysis sees more than 2560 a row).
    let s = Shape { long: 3000, ..shape(60000, 60000, 40) };
    let mut k = 0;
    for prec in [PRECS[10], PRECS[0]] {
        for (op, alg, fmt) in [
            (OP_N, ALG_DEFAULT, Fmt::Coo),
            (OP_N, ALG_ATOMIC, Fmt::Coo),
            (OP_T, ALG_DEFAULT, Fmt::Coo),
            (OP_N, ALG_COO, Fmt::Aos),
        ] {
            k += 1;
            let c = Case {
                fmt,
                s,
                op,
                alg,
                prec,
                it: if k % 2 == 0 { I64 } else { I32 },
                jt: I32,
                base: k % 2,
                device: k % 3 == 0,
                v2: alg == ALG_ATOMIC && k % 2 == 0,
                seed: 1000 + k as u64,
            };
            run_case(h, &c, false);
        }
    }
    ok!(rocsparse_destroy_handle(h));
}

#[test]
fn compute_captures() {
    let _gpu = GPU.write().unwrap_or_else(|e| e.into_inner());
    let Some(h) = setup() else { return };
    // The compute stage of every format and path in a stream capture: no allocation, free or host node, and the
    // replayed graph computes rocSPARSE's result (random alpha and beta: seeds 0 mod 5).
    let f64s = PRECS[10];
    let cases = [
        (Fmt::Coo, shape(3000, 400, 30), OP_N, ALG_DEFAULT),
        (Fmt::Coo, shape(300, 400, 30), OP_N, ALG_ATOMIC),
        (Fmt::Coo, shape(300, 400, 30), OP_T, ALG_DEFAULT),
        (Fmt::Aos, shape(300, 400, 30), OP_N, ALG_DEFAULT),
        (Fmt::Aos, shape(300, 400, 30), OP_N, ALG_COO),
        (Fmt::Ell, shape(300, 400, 9), OP_N, ALG_DEFAULT),
        (Fmt::Ell, shape(300, 400, 9), OP_C, ALG_DEFAULT),
        (Fmt::Sell, Shape { dim: 16, ..shape(300, 400, 9) }, OP_N, ALG_DEFAULT),
        (Fmt::Sell, Shape { dim: 300, ..shape(700, 400, 9) }, OP_T, ALG_DEFAULT),
        (Fmt::Bsr, Shape { dim: 3, ..shape(30, 40, 9) }, OP_N, ALG_DEFAULT),
        (Fmt::Bsr, Shape { dim: 8, ..shape(30, 40, 9) }, OP_N, ALG_DEFAULT),
        (Fmt::Bsr, Shape { dim: 20, ..shape(10, 10, 3) }, OP_N, ALG_DEFAULT),
    ];
    for (k, (fmt, s, op, alg)) in cases.into_iter().enumerate() {
        for v2 in [false, true] {
            if fmt == Fmt::Sell && !v2 {
                continue;
            }
            let prec = if fmt == Fmt::Bsr && k == 10 { PRECS[7] } else { f64s };
            let c =
                Case { fmt, s, op, alg, prec, it: I32, jt: I32, base: 0, device: v2, v2, seed: 1000 + 5 * k as u64 };
            run_case(h, &c, true);
        }
    }
    ok!(rocsparse_destroy_handle(h));
}

/// The status of `c` with the matrix type and storage mode given.
fn status_of(h: rocsparse_handle, c: &Case, mtype: u32, storage: u32) -> u32 {
    let mut r = Rng::new(c.seed);
    let mat = build(c.fmt, &c.s, &mut r, c.prec[1], true, c.base);
    let mut run = make(c, &mat, &mut r);
    (run.mtype, run.storage) = (mtype, storage);
    match gpu(h, &run, false) {
        Ok(_) => 0,
        Err(s) => s,
    }
}

#[test]
fn statuses() {
    let _gpu = shared();
    let Some(h) = setup() else { return };
    use rocsparse_matrix_type_::*;
    let unsorted = rocsparse_storage_mode_::rocsparse_storage_mode_unsorted;
    let base = Case {
        fmt: Fmt::Coo,
        s: shape(20, 20, 5),
        op: OP_N,
        alg: ALG_DEFAULT,
        prec: PRECS[10],
        it: I32,
        jt: I32,
        base: 0,
        device: false,
        v2: false,
        seed: 5,
    };
    for v2 in [false, true] {
        let c = Case { v2, ..base };
        // COO multiplies any matrix type as a general one, but its atomic analysis takes general matrices only.
        for t in [rocsparse_matrix_type_symmetric, rocsparse_matrix_type_triangular] {
            assert_eq!(status_of(h, &c, t, SORTED), 0);
            assert_eq!(status_of(h, &Case { alg: ALG_ATOMIC, ..c }, t, SORTED), rocsparse_status_not_implemented);
        }
        // COO AoS, ELL and sliced ELL only general matrices; ELL and sliced ELL only sorted storage.
        for fmt in [Fmt::Aos, Fmt::Ell, Fmt::Sell] {
            if fmt == Fmt::Sell && !v2 {
                continue;
            }
            let c = Case { fmt, s: Shape { dim: 4, ..c.s }, ..c };
            assert_eq!(status_of(h, &c, rocsparse_matrix_type_symmetric, SORTED), rocsparse_status_not_implemented);
            if fmt != Fmt::Aos {
                assert_eq!(status_of(h, &c, GENERAL, unsorted), rocsparse_status_requires_sorted_storage);
            }
        }
        // BSR: any matrix type, untransposed only.
        let b = Case { fmt: Fmt::Bsr, s: Shape { dim: 3, ..c.s }, ..c };
        assert_eq!(status_of(h, &b, rocsparse_matrix_type_symmetric, SORTED), 0);
        assert_eq!(status_of(h, &Case { op: OP_T, ..b }, GENERAL, SORTED), rocsparse_status_not_implemented);
        // A precision rocSPARSE lacks.
        let p = Case { prec: [dt::F64, dt::F64, dt::F32], ..c };
        assert_eq!(status_of(h, &p, GENERAL, SORTED), rocsparse_status_invalid_value);
    }
    // Sliced ELL through version 1: not implemented.
    let s = Case { fmt: Fmt::Sell, s: Shape { dim: 4, ..base.s }, ..base };
    assert_eq!(status_of(h, &s, GENERAL, SORTED), rocsparse_status_not_implemented);
    // BSR and sliced ELL with 32-bit offsets and 64-bit columns: no such kernels.
    for fmt in [Fmt::Bsr, Fmt::Sell] {
        let c = Case { fmt, s: Shape { dim: 3, ..base.s }, it: I32, jt: I64, v2: true, ..base };
        let st = status_of(h, &c, GENERAL, SORTED);
        assert!(st == rocsparse_status_invalid_value || st == rocsparse_status_invalid_size, "{fmt:?}: {st}");
    }
    // Empty matrices scale y by beta.
    for fmt in [Fmt::Coo, Fmt::Aos, Fmt::Ell, Fmt::Bsr] {
        for op in [OP_N, OP_T] {
            if fmt == Fmt::Bsr && op == OP_T {
                continue;
            }
            let c = Case { fmt, s: Shape { per: 0, dim: 2, ..shape(6, 5, 0) }, op, seed: 1, ..base };
            run_case(h, &c, false);
        }
    }
    ok!(rocsparse_destroy_handle(h));
}
