//! zlocm's rocSPARSE SpMV of CSR and CSC matrices (`rocsparse_spmv`, `rocsparse_v2_spmv`) against CPU emulations
//! of rocSPARSE 7.2.4's csrmv: each algorithm (rowsplit, adaptive, LRB, nnzsplit) emulated kernel by kernel, lane by
//! lane, with gfx950's launch shapes (64-lane wavefronts, 256 compute units), so results match bit for bit. Where
//! rocSPARSE adds into y atomically the order of the additions is the hardware's: a result must then equal the sum
//! of its contributions in some order (all orders tried for up to 8), and data whose sums are exact (multiples of
//! 1/8) makes every order agree where a value gets more contributions.

#![allow(clippy::macro_metavars_in_unsafe)] // ok! wraps the call it checks
#![allow(non_upper_case_globals)] // rocSPARSE's enum constants in patterns

#[path = "common/amdemu.rs"]
mod amdemu;
#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/sparse.rs"]
mod sparse;

use amdemu::{Am, Cx, Rng, block_sum, dt, enc, load, wf_sum};
use sparse::*;
use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_cuda::{CUDA_SUCCESS, driver};
use zlocm_rocsparse_sys::rocsparse_matrix_type_::*;
use zlocm_rocsparse_sys::rocsparse_operation_::*;
use zlocm_rocsparse_sys::rocsparse_spmv_alg_::*;

/// Held shared by every test, exclusively by the capture test: work of another thread synchronizing the context
/// would invalidate its capture.
static GPU: std::sync::RwLock<()> = std::sync::RwLock::new(());

/// The tests' handle, with the GPU held shared.
fn handle() -> Option<(rocsparse_handle, std::sync::RwLockReadGuard<'static, ()>)> {
    let g = GPU.read().unwrap_or_else(|e| e.into_inner());
    Some((setup()?, g))
}

unsafe extern "C" {
    fn rocsparse_spmv_set_extra(
        handle: rocsparse_handle,
        descr: rocsparse_spmv_descr,
        count: i64,
        gamma: rocsparse_const_dnvec_descr,
        vectors: *const rocsparse_const_dnvec_descr,
        error: *mut rocsparse_error,
    ) -> rocsparse_status;
    fn rocsparse_spmv_clear_extra(
        handle: rocsparse_handle,
        descr: rocsparse_spmv_descr,
        error: *mut rocsparse_error,
    ) -> rocsparse_status;
    fn rocsparse_dnvec_set_strided_batch(vector: rocsparse_dnvec_descr, count: i32, stride: i64) -> rocsparse_status;
    fn rocsparse_dnvec_get_strided_batch(
        vector: rocsparse_const_dnvec_descr,
        count: *mut i32,
        stride: *mut i64,
    ) -> rocsparse_status;
}

#[test]
fn rocm714_spmv_applies_and_clears_extra_vectors() {
    use rocsparse_spmv_input_::*;
    use rocsparse_v2_spmv_stage_::*;
    let Some((h, _gpu)) = handle() else { return };
    let offsets = cuda::upload(&[0i32, 1, 2]);
    let indices = cuda::upload(&[0i32, 1]);
    let values = cuda::upload(&[2.0f32, 3.0]);
    let x = cuda::upload(&[4.0f32, 5.0]);
    let y = cuda::upload(&[6.0f32, 8.0]);
    let y_clear = cuda::upload(&[6.0f32, 8.0]);
    let gamma = cuda::upload(&[2.0f32, -0.5]);
    let first = cuda::upload(&[1.0f32, 2.0]);
    let second = cuda::upload(&[4.0f32, 6.0]);
    let vector = |data| {
        let mut vector = null_mut();
        ok!(rocsparse_create_dnvec_descr(&mut vector, 2, data as _, dt::F32));
        vector
    };
    let (vx, vy, vg, v1, v2) = (vector(x), vector(y), vector(gamma), vector(first), vector(second));
    let mut mat = null_mut();
    ok!(rocsparse_create_csr_descr(&mut mat, 2, 2, 2, offsets as _, indices as _, values as _, I32, I32, 0, dt::F32));
    let mut operation = null_mut();
    ok!(rocsparse_create_spmv_descr(&mut operation));
    for (key, value) in [
        (rocsparse_spmv_input_alg, ROWSPLIT),
        (rocsparse_spmv_input_operation, NONE),
        (rocsparse_spmv_input_scalar_datatype, dt::F32),
        (rocsparse_spmv_input_compute_datatype, dt::F32),
    ] {
        ok!(rocsparse_spmv_set_input(h, operation, key, (&raw const value).cast(), 4, null_mut()));
    }
    let (mut batch, mut stride) = (0, -1);
    ok!(rocsparse_dnvec_get_strided_batch(vx, &mut batch, &mut stride));
    assert_eq!((batch, stride), (1, 0));
    ok!(rocsparse_dnvec_set_strided_batch(vx, 2, 2));
    ok!(rocsparse_dnvec_get_strided_batch(vx, &mut batch, &mut stride));
    assert_eq!((batch, stride), (2, 2));
    let (alpha, beta) = (1.0f32, 0.5f32);
    let run = |stage| unsafe {
        rocsparse_v2_spmv(
            h,
            operation,
            (&raw const alpha).cast(),
            mat,
            vx,
            (&raw const beta).cast(),
            vy,
            stage,
            0,
            null_mut(),
            null_mut(),
        )
    };
    assert_eq!(run(rocsparse_v2_spmv_stage_analysis), rocsparse_status_not_implemented);
    ok!(rocsparse_dnvec_set_strided_batch(vx, 1, 0));
    ok!(rocsparse_spmv_set_extra(h, operation, 2, vg, [v1.cast_const(), v2.cast_const()].as_ptr(), null_mut()));
    let d = driver().unwrap();
    assert_eq!(unsafe { (d.cuMemsetD8_v2)(gamma, 0, 2 * size_of::<f32>()) }, CUDA_SUCCESS);
    ok!(run(rocsparse_v2_spmv_stage_analysis));
    ok!(run(rocsparse_v2_spmv_stage_compute));
    assert_eq!(cuda::download::<f32>(y, 2), [11.0, 20.0]);
    ok!(rocsparse_spmv_clear_extra(h, operation, null_mut()));
    ok!(rocsparse_dnvec_set_values(vy, y_clear as _));
    ok!(run(rocsparse_v2_spmv_stage_compute));
    assert_eq!(cuda::download::<f32>(y_clear, 2), [11.0, 19.0]);
    for view in [vx, vy, vg, v1, v2] {
        ok!(rocsparse_destroy_dnvec_descr(view));
    }
    ok!(rocsparse_destroy_spmv_descr(operation));
    ok!(rocsparse_destroy_spmat_descr(mat));
    ok!(rocsparse_destroy_handle(h));
    for data in [offsets, indices, values, x, gamma, first, second] {
        cuda::free(data);
    }
}

/// gfx950's compute units, which rocSPARSE's launch heuristics read.
const CUS: i64 = 256;

const BSR1: u8 = 2;
const SELL1: u8 = 3;
const I32: u32 = 2;
const I64: u32 = 3;
const NONE: u32 = rocsparse_operation_none;
const TRANS: u32 = rocsparse_operation_transpose;
const CONJ: u32 = rocsparse_operation_conjugate_transpose;
const ROWSPLIT: u32 = rocsparse_spmv_alg_csr_rowsplit;
const ADAPTIVE: u32 = rocsparse_spmv_alg_csr_adaptive;
const LRB: u32 = rocsparse_spmv_alg_csr_lrb;
const NNZSPLIT: u32 = rocsparse_spmv_alg_csr_nnzsplit;

/// rocSPARSE's SpMV precisions (compute, A, x; y is the compute type).
const PRECISIONS: &[[u32; 3]] = &[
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

/// A compressed matrix: CSR (`outer` rows of `inner` columns) or CSC (`outer` columns of `inner` rows).
#[derive(Clone)]
struct Comp {
    outer: i64,
    inner: i64,
    /// Offsets and indices from 0.
    ptr: Vec<i64>,
    ind: Vec<i64>,
}

impl Comp {
    /// Lines of the lengths `lens` (at most `inner`), with distinct sorted random indices.
    fn new(rng: &mut Rng, inner: i64, lens: &[i64]) -> Self {
        let mut ptr = vec![0];
        let mut ind = Vec::new();
        for &l in lens {
            let l = l.min(inner);
            let mut picked: Vec<i64> = if l * 2 > inner {
                let mut all: Vec<i64> = (0..inner).collect();
                for i in 0..l as usize {
                    let j = i + rng.below((inner as usize - i) as u64) as usize;
                    all.swap(i, j);
                }
                all.truncate(l as usize);
                all
            } else {
                let mut s = std::collections::BTreeSet::new();
                while (s.len() as i64) < l {
                    s.insert(rng.below(inner as u64) as i64);
                }
                s.into_iter().collect()
            };
            picked.sort();
            ind.extend(picked);
            ptr.push(ind.len() as i64);
        }
        Comp { outer: lens.len() as i64, inner, ptr, ind }
    }

    /// A symmetric pattern of `n` lines: each (i, j) and (j, i), the diagonal sometimes.
    fn symmetric(rng: &mut Rng, n: i64, per: i64) -> Self {
        let mut lines = vec![std::collections::BTreeSet::new(); n as usize];
        for i in 0..n {
            if rng.below(2) == 0 {
                lines[i as usize].insert(i);
            }
            for _ in 0..rng.below(per as u64 + 1) {
                let j = rng.below(n as u64) as i64;
                lines[i as usize].insert(j);
                lines[j as usize].insert(i);
            }
        }
        let mut ptr = vec![0];
        let mut ind = Vec::new();
        for l in lines {
            ind.extend(l);
            ptr.push(ind.len() as i64);
        }
        Comp { outer: n, inner: n, ptr, ind }
    }

    fn nnz(&self) -> i64 {
        self.ind.len() as i64
    }
}

/// Values of data type `t`: random (rounded to the type) or exact (multiples of 1/8 in [-2, 2), small integers for
/// integer types), encoded.
fn values(rng: &mut Rng, t: u32, n: usize, exact: bool) -> Vec<u8> {
    let v: Vec<[f64; 2]> = (0..n)
        .map(|_| {
            if !exact {
                return rng.value(t);
            }
            let mut e = || (rng.below(32) as f64 - 16.0) / 8.0;
            match t {
                dt::I8 | dt::I32 => [(e() * 2.0).round(), 0.0],
                dt::C32 | dt::C64 => [e(), e()],
                _ => [e(), 0.0],
            }
        })
        .collect();
    enc(t, &v)
}

/// One SpMV: its matrix, vectors, scalars and settings.
#[derive(Clone)]
struct Case {
    t: u32,
    at: u32,
    xt: u32,
    it: u32,
    jt: u32,
    base: i64,
    csc: bool,
    /// The CSR arrays as a BSR matrix of 1 by 1 blocks (`BSR1`) or a sliced ELL matrix of 1-row slices (`SELL1`),
    /// which rocSPARSE multiplies by with csrmv; 0 for CSR or CSC.
    alt: u8,
    /// The matrix's rows and columns.
    rows: i64,
    cols: i64,
    a: Comp,
    val: Vec<u8>,
    x: Vec<u8>,
    y: Vec<u8>,
    alpha: [f64; 2],
    beta: [f64; 2],
    op: u32,
    mtype: u32,
    alg: u32,
}

impl Case {
    /// A case of precision `p` over pattern `a` (a CSR matrix unless `csc`), with random or exact values.
    #[allow(clippy::too_many_arguments)]
    fn new(rng: &mut Rng, p: [u32; 3], a: Comp, csc: bool, op: u32, alg: u32, exact: bool) -> Self {
        let [t, at, xt] = p;
        let (rows, cols) = if csc { (a.inner, a.outer) } else { (a.outer, a.inner) };
        let (xl, yl) = if op == NONE { (cols, rows) } else { (rows, cols) };
        let val = values(rng, at, a.nnz() as usize, exact);
        let x = values(rng, xt, xl as usize, exact);
        let y = values(rng, t, yl as usize, exact);
        let (alpha, beta) = if exact { ([1.5, 0.0], [-0.5, 0.0]) } else { ([0.75, 0.0], [-0.625, 0.0]) };
        let (alpha, beta) = if matches!(t, dt::C32 | dt::C64) {
            (if exact { [1.5, -0.5] } else { [0.75, -0.3] }, if exact { [-0.5, 0.25] } else { [-0.625, 0.2] })
        } else if t == dt::I32 {
            ([3.0, 0.0], [-2.0, 0.0])
        } else {
            (alpha, beta)
        };
        Case {
            t,
            at,
            xt,
            it: I32,
            jt: I32,
            base: 0,
            csc,
            alt: 0,
            rows,
            cols,
            a,
            val,
            x,
            y,
            alpha,
            beta,
            op,
            mtype: rocsparse_matrix_type_general,
            alg,
        }
    }

    fn ylen(&self) -> usize {
        (if self.op == NONE { self.rows } else { self.cols }) as usize
    }
}

fn idx_bytes(v: &[i64], it: u32) -> Vec<u8> {
    if it == I64 {
        v.iter().flat_map(|x| x.to_ne_bytes()).collect()
    } else {
        v.iter().flat_map(|x| (*x as i32).to_ne_bytes()).collect()
    }
}

/// How the case is run on the device.
#[derive(Clone, Copy, PartialEq)]
enum Api {
    /// `rocsparse_spmv`, its preprocess stage first unless `false`.
    V1(bool),
    /// `rocsparse_v2_spmv`, analysis then compute.
    V2,
}

/// The device's y and status.
struct Out {
    status: rocsparse_status,
    y: Vec<u8>,
}

fn scalar_bytes(t: u32, v: [f64; 2]) -> Vec<u8> {
    enc(t, &[v])
}

/// Runs `c` on the device (scalars on the device when `dev_scalars`); computes `times` times (y from the last).
fn run(h: rocsparse_handle, c: &Case, api: Api, dev_scalars: bool, times: usize) -> Out {
    let ptr: Vec<i64> = c.a.ptr.iter().map(|p| p + c.base).collect();
    let ind: Vec<i64> = c.a.ind.iter().map(|p| p + c.base).collect();
    let dptr = cuda::upload(&idx_bytes(&ptr, c.it));
    let dind = cuda::upload(&idx_bytes(&ind, c.jt));
    let dval = cuda::upload(&c.val);
    let dx = cuda::upload(&c.x);
    let dy = cuda::upload(&c.y);
    let (sa, sb) = (scalar_bytes(c.t, c.alpha), scalar_bytes(c.t, c.beta));
    let (da, db) = (cuda::upload(&sa), cuda::upload(&sb));
    let (pa, pb): (*const c_void, *const c_void) =
        if dev_scalars { (da as _, db as _) } else { (sa.as_ptr().cast(), sb.as_ptr().cast()) };
    let mut mat = null_mut();
    let base = c.base as u32;
    if c.alt == BSR1 {
        let dir = rocsparse_direction_::rocsparse_direction_row;
        let (p, i, v) = (dptr as _, dind as _, dval as _);
        ok!(rocsparse_create_bsr_descr(&mut mat, c.rows, c.cols, c.a.nnz(), dir, 1, p, i, v, c.it, c.jt, base, c.at));
    } else if c.alt == SELL1 {
        let (p, i, v) = (dptr as _, dind as _, dval as _);
        let n = c.a.nnz();
        ok!(rocsparse_create_sell_descr(&mut mat, c.rows, c.cols, n, 1, n, p, i, v, c.it, c.jt, base, c.at));
    } else if c.csc {
        ok!(rocsparse_create_csc_descr(
            &mut mat,
            c.rows,
            c.cols,
            c.a.nnz(),
            dptr as _,
            dind as _,
            dval as _,
            c.it,
            c.jt,
            base,
            c.at
        ));
    } else {
        ok!(rocsparse_create_csr_descr(
            &mut mat,
            c.rows,
            c.cols,
            c.a.nnz(),
            dptr as _,
            dind as _,
            dval as _,
            c.it,
            c.jt,
            base,
            c.at
        ));
    }
    let mt = c.mtype;
    ok!(rocsparse_spmat_set_attribute(
        mat,
        rocsparse_spmat_attribute_::rocsparse_spmat_matrix_type,
        (&mt as *const u32).cast(),
        4
    ));
    let (xl, yl) = (if c.op == NONE { c.cols } else { c.rows }, c.ylen() as i64);
    let (mut vx, mut vy) = (null_mut(), null_mut());
    ok!(rocsparse_create_dnvec_descr(&mut vx, xl, dx as _, c.xt));
    ok!(rocsparse_create_dnvec_descr(&mut vy, yl, dy as _, c.t));
    let mode = if dev_scalars {
        rocsparse_pointer_mode_::rocsparse_pointer_mode_device
    } else {
        rocsparse_pointer_mode_::rocsparse_pointer_mode_host
    };
    ok!(rocsparse_set_pointer_mode(h, mode));
    let mut status;
    match api {
        Api::V1(pre) => {
            use rocsparse_spmv_stage_::*;
            let mut size = 1usize;
            let sp: *mut usize = &mut size;
            let s = |stage| unsafe { rocsparse_spmv(h, c.op, pa, mat, vx, pb, vy, c.t, c.alg, stage, sp, null_mut()) };
            status = s(rocsparse_spmv_stage_buffer_size);
            assert!(status != 0 || size == 0);
            if status == 0 && pre {
                status = s(rocsparse_spmv_stage_preprocess);
            }
            for _ in 0..times {
                if status == 0 {
                    status = s(rocsparse_spmv_stage_compute);
                }
            }
        }
        Api::V2 => {
            use rocsparse_spmv_input_::*;
            use rocsparse_v2_spmv_stage_::*;
            let mut d = null_mut();
            ok!(rocsparse_create_spmv_descr(&mut d));
            let set = |input, v: u32| {
                ok!(rocsparse_spmv_set_input(h, d, input, (&v as *const u32).cast(), 4, null_mut()));
            };
            set(rocsparse_spmv_input_alg, c.alg);
            set(rocsparse_spmv_input_operation, c.op);
            set(rocsparse_spmv_input_scalar_datatype, c.t);
            set(rocsparse_spmv_input_compute_datatype, c.t);
            let s = |stage| unsafe { rocsparse_v2_spmv(h, d, pa, mat, vx, pb, vy, stage, 0, null_mut(), null_mut()) };
            status = s(rocsparse_v2_spmv_stage_analysis);
            for _ in 0..times {
                if status == 0 {
                    status = s(rocsparse_v2_spmv_stage_compute);
                }
            }
            ok!(rocsparse_destroy_spmv_descr(d));
        }
    }
    ok!(rocsparse_set_pointer_mode(h, rocsparse_pointer_mode_::rocsparse_pointer_mode_host));
    let y: Vec<u8> = cuda::download(dy, c.y.len());
    ok!(rocsparse_destroy_dnvec_descr(vx));
    ok!(rocsparse_destroy_dnvec_descr(vy));
    ok!(rocsparse_destroy_spmat_descr(mat));
    for p in [dptr, dind, dval, dx, da, db] {
        cuda::free(p);
    }
    Out { status, y }
}

// ---- the emulation ----

/// The value rocSPARSE leaves in an entry of y: one written, or one its kernels add into atomically (`init` plus
/// `adds` in an order of the hardware's).
#[derive(Clone, Debug)]
enum E<T> {
    V(T),
    A(T, Vec<T>),
}

impl<T: Am> E<T> {
    fn get(&self) -> T {
        match self {
            E::V(v) => *v,
            E::A(..) => panic!("a value read after an atomic addition"),
        }
    }
    fn add(&mut self, c: T) {
        match self {
            E::V(v) => *self = E::A(*v, vec![c]),
            E::A(_, adds) => adds.push(c),
        }
    }
}

/// All sums of `init` and `adds` in every order.
fn sums<T: Am>(init: T, adds: &[T]) -> Vec<T> {
    if adds.is_empty() {
        return vec![init];
    }
    let mut out = Vec::new();
    for i in 0..adds.len() {
        let mut rest = adds.to_vec();
        let a = rest.remove(i);
        out.extend(sums(init.add(a), &rest));
    }
    out
}

/// Asserts `got` is what rocSPARSE leaves (`want`): bit for bit where it writes a value, and where it adds
/// atomically a sum of the contributions in some order (zeros of either sign alike: the order decides it).
fn check<T: Am>(got: &[T], want: &[E<T>], what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: length");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        match w {
            E::V(w) => assert!(g.same(*w), "{what}: y[{i}] = {g:?}, rocSPARSE's {w:?}"),
            E::A(init, adds) => {
                let natural = adds.iter().fold(*init, |s, a| s.add(*a));
                if g.c2() == natural.c2() {
                    continue;
                }
                assert!(adds.len() <= 8, "{what}: y[{i}] = {g:?}, rocSPARSE's {natural:?} ({} additions)", adds.len());
                let all = sums(*init, adds);
                let gc = g.c2();
                for (part, gp) in gc.iter().enumerate() {
                    assert!(
                        all.iter().any(|s| s.c2()[part] == *gp),
                        "{what}: y[{i}] = {g:?}, no order of rocSPARSE's additions gives it ({init:?} + {adds:?})"
                    );
                }
            }
        }
    }
}

/// rocsparse::csrmv_alg after the algorithm mapping.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Alg {
    Rowsplit,
    Adaptive,
    Lrb,
    Nnzsplit,
}

fn alg_of(a: u32) -> Alg {
    match a {
        ROWSPLIT => Alg::Rowsplit,
        LRB => Alg::Lrb,
        NNZSPLIT => Alg::Nnzsplit,
        _ => Alg::Adaptive,
    }
}

/// The csrmv the case is, and its emulation.
struct Em<T> {
    m: i64,
    n: i64,
    trans: u32,
    ptr: Vec<i64>,
    ind: Vec<i64>,
    a: Vec<T>,
    x: Vec<T>,
    alpha: T,
    beta: T,
    mtype: u32,
    y: Vec<E<T>>,
}

impl<T: Am> Em<T> {
    fn new(c: &Case) -> Self {
        // cscmv_template: a CSC matrix is the CSR matrix of its transpose.
        let (trans, force_conj) =
            if !c.csc { (c.op, false) } else { (if c.op == NONE { TRANS } else { NONE }, c.op == CONJ) };
        let conj = trans == CONJ || force_conj;
        let a: Vec<T> = load::<T>(c.at, &c.val).into_iter().map(|v| v.conj_if(conj)).collect();
        let x = load::<T>(c.xt, &c.x);
        let y = load::<T>(c.t, &c.y).into_iter().map(E::V).collect();
        Em {
            m: c.a.outer,
            n: c.a.inner,
            trans,
            ptr: c.a.ptr.clone(),
            ind: c.a.ind.clone(),
            a,
            x,
            alpha: T::of(c.alpha),
            beta: T::of(c.beta),
            mtype: c.mtype,
            y,
        }
    }

    fn nnz(&self) -> i64 {
        self.ind.len() as i64
    }

    fn sym(&self) -> bool {
        self.mtype == rocsparse_matrix_type_symmetric
    }

    /// alpha * A(j) * x(column of j), as `alpha * conj_val(val) * x[col]`.
    fn prod(&self, j: i64) -> T {
        self.alpha.mul(self.a[j as usize]).mul(self.x[self.ind[j as usize] as usize])
    }

    /// `fma(alpha * conj_val(val), x[col], sum)`.
    fn fma(&self, j: i64, sum: T) -> T {
        self.alpha.mul(self.a[j as usize]).fma(self.x[self.ind[j as usize] as usize], sum)
    }

    /// `beta != 0 ? fma(beta, y, sum) : sum` written to y[r].
    fn out(&mut self, r: i64, sum: T) {
        let v = if self.beta.is_zero() { sum } else { self.beta.fma(self.y[r as usize].get(), sum) };
        self.y[r as usize] = E::V(v);
    }

    /// scale_array.
    fn scale(&mut self, len: i64) {
        if self.beta.same(T::one()) {
            return;
        }
        for k in 0..len as usize {
            let v = self.y[k].get();
            self.y[k] = E::V(if self.beta.is_zero() { T::zero() } else { v.mul(self.beta) });
        }
    }

    /// csrmv_template with the analysis rocSPARSE would keep (`analysed`) and its `fallback_algorithm`; `None` when
    /// rocSPARSE returns an error.
    fn run(mut self, alg: Alg, analysed: bool, fallback: bool) -> Option<Vec<E<T>>> {
        let ysize = if self.trans == NONE { self.m } else { self.n };
        if self.m == 0 || self.n == 0 || self.nnz() == 0 {
            self.scale(ysize);
            return Some(self.y);
        }
        if self.alpha.is_zero() && self.beta.same(T::one()) {
            return Some(self.y);
        }
        let mut alg = alg;
        let info = analysed && alg != Alg::Rowsplit;
        if fallback
            && ((alg != Alg::Rowsplit && !info)
                || (!matches!(alg, Alg::Rowsplit | Alg::Nnzsplit) && self.trans != NONE)
                || (alg == Alg::Lrb && self.sym()))
        {
            alg = Alg::Rowsplit;
        }
        match alg {
            Alg::Rowsplit => self.rowsplit()?,
            Alg::Adaptive => self.adaptive()?,
            Alg::Lrb => self.lrb()?,
            Alg::Nnzsplit => self.nnzsplit(),
        }
        Some(self.y)
    }

    // -- rowsplit --

    fn rowsplit(&mut self) -> Option<()> {
        if self.mtype == rocsparse_matrix_type_hermitian {
            return None;
        }
        let m = self.m;
        let npr = self.nnz() / m;
        let sym = self.sym();
        if self.trans == NONE || sym {
            let mut wf: i64 = match npr {
                ..4 => 2,
                4..8 => 4,
                8..16 => 8,
                16..32 => 16,
                32..64 => 32,
                _ => 64,
            };
            let minblocks = (2 * CUS * 1024 - 1) / 256 + 1;
            let nblocks = ((m - 1) / (256 / wf) + 1).min(i32::MAX as i64);
            if nblocks < minblocks {
                wf = match 256 * minblocks / m {
                    64.. => 64,
                    32..64 => 32,
                    16..32 => 16,
                    8..16 => 8,
                    4..8 => 4,
                    _ => 2,
                };
            }
            for r in 0..m {
                let mut lanes = vec![T::zero(); wf as usize];
                for j in self.ptr[r as usize]..self.ptr[r as usize + 1] {
                    let l = ((j - self.ptr[r as usize]) % wf) as usize;
                    lanes[l] = self.fma(j, lanes[l]);
                }
                let s = wf_sum(&lanes);
                let v = if self.beta.is_zero() { s } else { self.beta.fma(self.y[r as usize].get(), s) };
                self.y[r as usize] = E::V(v);
            }
        }
        if self.trans != NONE || sym {
            if !sym {
                self.scale(self.n);
            }
            if !self.alpha.is_zero() {
                for r in 0..m {
                    let rv = self.alpha.mul(self.x[r as usize]);
                    for j in self.ptr[r as usize]..self.ptr[r as usize + 1] {
                        let col = self.ind[j as usize];
                        if sym && col == r {
                            continue;
                        }
                        self.y[col as usize].add(rv.mul(self.a[j as usize]));
                    }
                }
            }
        }
        Some(())
    }

    // -- adaptive --

    fn adaptive(&mut self) -> Option<()> {
        if self.trans != NONE {
            return None;
        }
        let (rb, wg, first_row, last_row) = row_blocks(&self.ptr, self.m);
        let m = self.m;
        match self.mtype {
            rocsparse_matrix_type_general | rocsparse_matrix_type_triangular => {
                let y0: Vec<T> = self.y.iter().map(|e| e.get()).collect();
                for gid in 0..rb.len() - 1 {
                    self.adaptive_block(gid, &rb, &wg, &y0);
                }
                for r in (0..first_row).chain(last_row..m) {
                    let v = self.y[r as usize].get();
                    self.y[r as usize] = E::V(if self.beta.is_zero() {
                        T::zero()
                    } else if self.beta.same(T::one()) {
                        v
                    } else {
                        v.mul(self.beta)
                    });
                }
                Some(())
            }
            rocsparse_matrix_type_symmetric => {
                // Atomic throughout: the exact sums of the cases.
                self.scale(m);
                self.exact_symmetric();
                Some(())
            }
            _ => None,
        }
    }

    fn adaptive_block(&mut self, gid: usize, rb: &[i64], wg: &[i64], y0: &[T]) {
        let (row, stop) = (rb[gid], rb[gid + 1]);
        let num_rows = stop - row;
        let w = wg[gid];
        let off = self.ptr[row as usize];
        if num_rows > 1 {
            let ps: Vec<T> = (off..self.ptr[stop as usize]).map(|j| self.prod(j)).collect();
            if w > 1 {
                let nred = w;
                let groups = 256 / nred;
                for g in 0..groups {
                    let lr = row + g;
                    if lr >= stop {
                        break;
                    }
                    let (f, l) = (self.ptr[lr as usize] - off, self.ptr[lr as usize + 1] - off);
                    let mut t = vec![T::zero(); nred as usize];
                    for (tib, tv) in t.iter_mut().enumerate() {
                        let mut k = f + tib as i64;
                        while k < l {
                            *tv = tv.add(ps[k as usize]);
                            k += nred;
                        }
                    }
                    let mut i = 128;
                    while i > 0 {
                        if nred > i {
                            for lane in 0..i as usize {
                                t[lane] = t[lane].add(t[lane + i as usize]);
                            }
                        }
                        i >>= 1;
                    }
                    self.out(lr, t[0]);
                }
            } else {
                for lr in row..stop {
                    let (f, l) = (self.ptr[lr as usize] - off, self.ptr[lr as usize + 1] - off);
                    let s = (f..l).fold(T::zero(), |s, k| s.add(ps[k as usize]));
                    self.out(lr, s);
                }
            }
        } else if num_rows >= 1 && w == 0 {
            for r in row..stop {
                let mut lanes = [T::zero(); 256];
                for j in self.ptr[r as usize]..self.ptr[r as usize + 1] {
                    let l = ((j - self.ptr[r as usize]) % 256) as usize;
                    lanes[l] = self.fma(j, lanes[l]);
                }
                let s = block_sum(&mut lanes);
                self.out(r, s);
            }
        } else {
            let first = gid as i64 - wg[gid];
            let mut lanes = [T::zero(); 256];
            if gid as i64 == first {
                lanes[0] = self.beta.sub(T::one()).mul(y0[row as usize]);
            }
            let vs = w * 3072 + off;
            let ve = self.ptr[row as usize + 1].min(vs + 3072);
            for j in vs..ve {
                let l = ((j - vs) % 256) as usize;
                lanes[l] = self.fma(j, lanes[l]);
            }
            let s = block_sum(&mut lanes);
            self.y[row as usize].add(s);
        }
    }

    /// y += alpha A x for a symmetric matrix stored whole (as csrmvn_symm_*_adaptive_device and csrmvt with
    /// skip_diag compute it, in an order that does not matter for exact data).
    fn exact_symmetric(&mut self) {
        let mut acc: Vec<T> = self.y.iter().map(|e| e.get()).collect();
        for r in 0..self.m {
            for j in self.ptr[r as usize]..self.ptr[r as usize + 1] {
                let c = self.ind[j as usize];
                acc[r as usize] = acc[r as usize].add(self.prod(j));
                if c != r {
                    let t = self.alpha.mul(self.a[j as usize]).mul(self.x[r as usize]);
                    acc[c as usize] = acc[c as usize].add(t);
                }
            }
        }
        self.y = acc.into_iter().map(|v| E::A(v, vec![])).collect();
    }

    // -- LRB --

    fn lrb(&mut self) -> Option<()> {
        if self.trans != NONE || !matches!(self.mtype, rocsparse_matrix_type_general | rocsparse_matrix_type_triangular)
        {
            return None;
        }
        let y0: Vec<T> = self.y.iter().map(|e| e.get()).collect();
        for r in 0..self.m {
            let (s, e) = (self.ptr[r as usize], self.ptr[r as usize + 1]);
            let len = e - s;
            let bin = if len == 0 { 0 } else { 64 - ((len - 1) as u64).leading_zeros() as i64 };
            if bin < 5 {
                let mut acc = T::zero();
                for k in 0..1i64 << bin {
                    acc = acc.add(if k < len { self.prod(s + k) } else { T::zero() });
                }
                self.out(r, acc);
            } else if bin <= 8 {
                let mut lanes = [T::zero(); 64];
                for j in s..e {
                    lanes[((j - s) % 64) as usize] = self.fma(j, lanes[((j - s) % 64) as usize]);
                }
                self.out(r, wf_sum(&lanes));
            } else if bin < 11 {
                let mut lanes = [T::zero(); 256];
                for j in s..e {
                    lanes[((j - s) % 256) as usize] = self.fma(j, lanes[((j - s) % 256) as usize]);
                }
                self.out(r, block_sum(&mut lanes));
            } else {
                let wgs = ((1i64 << bin) - 1) / 768 + 1;
                for w in 0..wgs {
                    let mut lanes = [T::zero(); 256];
                    if w == 0 {
                        lanes[0] = self.beta.sub(T::one()).mul(y0[r as usize]);
                    }
                    let vs = w * 768 + s;
                    let ve = e.min(vs + 768);
                    for j in vs..ve {
                        lanes[((j - vs) % 256) as usize] = self.fma(j, lanes[((j - vs) % 256) as usize]);
                    }
                    self.y[r as usize].add(block_sum(&mut lanes));
                }
            }
        }
        Some(())
    }

    // -- nnzsplit --

    /// The row of entry `offset + local` within [left, right) (dichotomic_search), 0 past the entries.
    fn nnz_row(&self, mut left: i64, mut right: i64, val: i64) -> i64 {
        if val < self.nnz() {
            while left < right {
                let mid = (left + right) / 2;
                if self.ptr[mid as usize + 1] <= val {
                    left = mid + 1;
                } else {
                    right = mid;
                }
            }
            return left;
        }
        0
    }

    fn add_check(&mut self, k: i64, v: T) {
        if !v.is_zero() {
            self.y[k as usize].add(v);
        }
    }

    fn nnzsplit(&mut self) {
        let (m, nnz) = (self.m, self.nnz());
        let npt = if nnz / (2 * CUS * 256 * 4) < 10 { 1 } else { panic!("cases have NNZ_PER_THREAD 1") };
        let per = 256 * npt;
        let blocks = (nnz + per - 1) / per;
        // csrmv_determine_block_starts.
        let mut ids = vec![0i64; blocks as usize + 1];
        for id in 0..=m {
            let a = self.ptr[id as usize];
            let b = self.ptr[(id + 1).min(m) as usize];
            let (mut ab, bb) = ((a + per - 1) / per, (b - 1) / per);
            if a != b {
                while ab <= bb {
                    ids[ab as usize] = id;
                    ab += 1;
                }
            }
            if id == m {
                ids[((b + per - 1) / per) as usize] = id - 1;
            }
        }
        let ysize = if self.trans == NONE { m } else { self.n };
        let sym = self.sym();
        if self.trans == NONE || sym {
            self.scale(ysize);
            if !self.alpha.is_zero() {
                for b in 0..blocks {
                    self.nnzsplit_block(b, &ids);
                }
            }
        }
        if self.trans != NONE || sym {
            if !sym {
                self.scale(ysize);
            }
            if !self.alpha.is_zero() {
                for b in 0..blocks {
                    self.nnzsplit_t_block(b, &ids, sym);
                }
            }
        }
    }

    fn nnzsplit_block(&mut self, b: i64, ids: &[i64]) {
        let nnz = self.nnz();
        let (bs, bn) = (ids[b as usize], ids[b as usize + 1] - ids[b as usize] + 1);
        let value = |s: &Self, idx: i64| {
            if idx < nnz { s.a[idx as usize].mul(s.x[s.ind[idx as usize] as usize]) } else { T::zero() }
        };
        if bn == 1 {
            let mut lanes = [T::zero(); 256];
            for (t, l) in lanes.iter_mut().enumerate() {
                *l = T::zero().add(value(self, b * 256 + t as i64));
            }
            let s = block_sum(&mut lanes);
            self.add_check(bs, self.alpha.mul(s));
            return;
        }
        for wid in 0..4 {
            let off = b * 256 + wid * 64;
            let rows: Vec<i64> = (0..64).map(|l| self.nnz_row(bs, bs + bn, off + l)).collect();
            let mut v: Vec<T> = (0..64).map(|l| value(self, off + l)).collect();
            let mut j = 1;
            while j < 64 {
                let old = v.clone();
                for l in j..64 {
                    if rows[l] == rows[l - j] {
                        v[l] = v[l].add(old[l - j]);
                    }
                }
                j <<= 1;
            }
            for l in 0..64 {
                let last = l == 63 || rows[l] != rows[l + 1];
                if last && rows[l] >= 0 {
                    self.add_check(rows[l], self.alpha.mul(v[l]));
                }
            }
        }
    }

    fn nnzsplit_t_block(&mut self, b: i64, ids: &[i64], skip_diag: bool) {
        let nnz = self.nnz();
        let (bs, bn) = (ids[b as usize], ids[b as usize + 1] - ids[b as usize] + 1);
        if bn == 1 {
            let mul = self.alpha.mul(self.x[bs as usize]);
            if mul.is_zero() {
                return;
            }
            for t in 0..256 {
                let k = b * 256 + t;
                if k < nnz {
                    let col = self.ind[k as usize];
                    if skip_diag && col == bs {
                        continue;
                    }
                    self.add_check(col, self.a[k as usize].mul(mul));
                }
            }
            return;
        }
        for t in 0..256 {
            let k = b * 256 + t;
            let v = if k < nnz { self.a[k as usize] } else { T::zero() };
            let row = self.nnz_row(bs, bs + bn, k);
            let v = v.mul(self.alpha.mul(self.x[row as usize]));
            let col = if k < nnz { self.ind[k as usize] } else { 0 };
            if skip_diag && col == row {
                continue;
            }
            self.add_check(col, v);
        }
    }
}

/// numThreadsForReduction.
fn threads_for_reduction(rows: i64) -> i64 {
    (256u64 >> (32 - ((rows - 1) as u32).leading_zeros())) as i64
}

/// ComputeRowBlocks (rocsparse_csrmv_template_adaptive.cpp): the row blocks, their workgroup ids and the first and
/// last rows of the product.
fn row_blocks(ptr: &[i64], n_rows: i64) -> (Vec<i64>, Vec<i64>, i64, i64) {
    let mut rb = vec![0i64];
    let mut wg = vec![0i64];
    let (mut first_nz, mut last_nz) = (n_rows - 1, 0i64);
    let (mut sum, mut last_i, mut consecutive) = (0i64, 0i64, 0i64);
    let mut i = 1;
    // `*(wgIds - 1) |= v`, with wgIds one past the last row block written.
    fn or_last(wg: &mut [i64], v: i64) {
        let k = wg.len() - 1;
        wg[k] |= v;
    }
    while i <= n_rows {
        let len = ptr[i as usize] - ptr[i as usize - 1];
        sum += len;
        if len > 0 {
            first_nz = first_nz.min(i - 1);
            last_nz = last_nz.max(i - 1);
        }
        if len > 128 {
            consecutive += 1;
        } else if consecutive > 0 {
            consecutive = if len < 32 { -1 } else { consecutive + 1 };
        }
        if consecutive == 1 {
            if i - last_i > 1 {
                if (i - 1) - last_i > 1 {
                    or_last(&mut wg, threads_for_reduction((i - 1) - last_i));
                }
                rb.push(i - 1);
                wg.push(0);
                last_i = i - 1;
                sum = len;
            }
        } else if consecutive == -1 {
            if (i - 1) - last_i > 1 {
                or_last(&mut wg, threads_for_reduction((i - 1) - last_i));
            }
            rb.push(i - 1);
            wg.push(0);
            last_i = i - 1;
            sum = len;
            consecutive = 0;
        }
        if i - last_i == 1 && sum > 1024 {
            let req = ((len as f64) / 3072.0).ceil() as i64;
            for w in 1..req {
                rb.push(i - 1);
                wg.push(w);
            }
            rb.push(i);
            wg.push(0);
            last_i = i;
            sum = 0;
            consecutive = 0;
        } else if i - last_i > 1 && sum > 1024 {
            i -= 1;
            if i - last_i > 1 {
                or_last(&mut wg, threads_for_reduction(i - last_i));
            }
            rb.push(i);
            wg.push(0);
            last_i = i;
            sum = 0;
            consecutive = 0;
        } else if sum == 1024 {
            if i - last_i > 1 {
                or_last(&mut wg, threads_for_reduction(i - last_i));
            }
            rb.push(i);
            wg.push(0);
            last_i = i;
            sum = 0;
            consecutive = 0;
        }
        i += 1;
    }
    if *rb.last().unwrap() != n_rows {
        if n_rows - last_i > 1 {
            or_last(&mut wg, threads_for_reduction(i - last_i));
        }
        rb.push(n_rows);
    }
    // wg holds one entry past the row blocks' (the next one's); the kernels read only the first rb.len().
    wg.truncate(rb.len());
    let size = rb.len();
    let (mut first_row, mut last_row) = (0, n_rows);
    if rb[1] - rb[0] > 1 && first_nz > 32 * 256 {
        first_row = (first_nz - 2).max(0);
    }
    if rb[size - 1] - rb[size - 2] > 1 && n_rows - last_nz > 32 * 256 {
        last_row = n_rows.min(last_nz + 3);
    }
    rb[0] = first_row;
    rb[size - 1] = last_row;
    (rb, wg, first_row, last_row)
}

/// Runs `c` on the device and compares with the emulation (statuses too: rocSPARSE's errors where the emulation
/// has none).
fn compare(h: rocsparse_handle, c: &Case, api: Api, dev_scalars: bool, what: &str) {
    let out = run(h, c, api, dev_scalars, 1);
    let (analysed, fallback) = match api {
        Api::V1(pre) => (pre, true),
        Api::V2 => (true, false),
    };
    macro_rules! go {
        ($t:ty) => {{
            let want = match c.alt {
                // bsrmv_template: untransposed only; csrmv's adaptive kernels after an analysis, rowsplit before.
                BSR1 if c.op != NONE => None,
                BSR1 => Em::<$t>::new(c).run(Alg::Adaptive, analysed, true),
                // sellmv_template: general matrices only; csrmv_template's rowsplit without fallback.
                SELL1 if c.mtype != rocsparse_matrix_type_general => None,
                SELL1 => Em::<$t>::new(c).run(Alg::Rowsplit, false, false),
                _ => Em::<$t>::new(c).run(alg_of(c.alg), analysed, fallback),
            };
            match want {
                None => assert_ne!(out.status, 0, "{what}: rocSPARSE fails"),
                Some(w) => {
                    assert_eq!(out.status, 0, "{what}: status");
                    check(&load::<$t>(c.t, &out.y), &w, what);
                }
            }
        }};
    }
    match c.t {
        dt::F32 => go!(f32),
        dt::F64 => go!(f64),
        dt::C32 => go!(Cx<f32>),
        dt::C64 => go!(Cx<f64>),
        dt::I32 => go!(i32),
        _ => unreachable!(),
    }
}

/// Row lengths of every kind the algorithms tell apart: empty, short, medium, of one or several workgroups.
fn mixed_lens(rng: &mut Rng, m: usize, max: i64) -> Vec<i64> {
    (0..m)
        .map(|i| match i % 17 {
            0 => 0,
            1..=9 => rng.below(8) as i64,
            10..=13 => rng.below(64) as i64,
            14 | 15 => rng.below(300) as i64,
            _ => rng.below(max as u64) as i64,
        })
        .collect()
}

#[test]
fn rowsplit_every_precision_index_and_base() {
    let Some((h, _gpu)) = handle() else { return };
    let mut rng = Rng::new(1);
    for (k, &p) in PRECISIONS.iter().enumerate() {
        let lens = mixed_lens(&mut rng, 300, 700);
        let a = Comp::new(&mut rng, 260, &lens);
        let mut c = Case::new(&mut rng, p, a, false, NONE, ROWSPLIT, false);
        (c.it, c.jt) = [(I32, I32), (I64, I32), (I64, I64)][k % 3];
        c.base = (k % 2) as i64;
        compare(h, &c, Api::V1(true), false, &format!("rowsplit {p:?}"));
        // Triangular matrices take the same path; beta 0 writes the sums.
        c.mtype = rocsparse_matrix_type_triangular;
        c.beta = [0.0, 0.0];
        compare(h, &c, Api::V2, k % 2 == 1, &format!("rowsplit {p:?} beta 0"));
    }
    // Many short rows: the narrower lanes per row of the launch heuristic (16, 4 and 2 lanes).
    for (m, max) in [(20_000usize, 12i64), (70_000, 6), (300_000, 3)] {
        let lens: Vec<i64> = (0..m).map(|_| rng.below(max as u64) as i64).collect();
        let a = Comp::new(&mut rng, 500, &lens);
        let c = Case::new(&mut rng, [dt::F64, dt::F64, dt::F64], a, false, NONE, ROWSPLIT, false);
        compare(h, &c, Api::V1(false), false, &format!("rowsplit {m} rows"));
    }
}

#[test]
fn rowsplit_transposed_and_symmetric() {
    let Some((h, _gpu)) = handle() else { return };
    let mut rng = Rng::new(2);
    for (k, &p) in PRECISIONS.iter().enumerate() {
        for op in [TRANS, CONJ] {
            let lens = mixed_lens(&mut rng, 200, 400);
            let a = Comp::new(&mut rng, 150, &lens);
            let c = Case::new(&mut rng, p, a, false, op, [ROWSPLIT, ADAPTIVE][k % 2], true);
            compare(h, &c, Api::V1(true), false, &format!("transposed {p:?} op {op}"));
        }
        let a = Comp::symmetric(&mut rng, 180, 6);
        let mut c = Case::new(&mut rng, p, a, false, [NONE, TRANS][k % 2], ROWSPLIT, true);
        c.mtype = rocsparse_matrix_type_symmetric;
        compare(h, &c, Api::V1(true), false, &format!("symmetric {p:?}"));
    }
    // Hermitian: not implemented.
    let a = Comp::symmetric(&mut rng, 50, 3);
    let mut c = Case::new(&mut rng, [dt::C64, dt::C64, dt::C64], a, false, NONE, ROWSPLIT, true);
    c.mtype = rocsparse_matrix_type_hermitian;
    let out = run(h, &c, Api::V1(true), false, 1);
    assert_eq!(out.status, rocsparse_status_not_implemented);
}

/// Rows for the adaptive algorithm's every branch: blocks of short rows (reduced by groups of lanes or a lane per
/// row), single rows, rows of several workgroups, runs of long rows, and leading and trailing empty rows.
fn adaptive_lens(rng: &mut Rng, lead: usize, trail: usize, long: i64) -> Vec<i64> {
    let mut v = vec![0; lead];
    for i in 0..1500 {
        v.push(match i % 50 {
            0 => 1000 + rng.below(400) as i64,
            1 => 129 + rng.below(100) as i64,
            2 => 150 + rng.below(100) as i64,
            3 => 40 + rng.below(40) as i64,
            4 if i % 200 == 4 => long,
            5..=30 => rng.below(4) as i64,
            _ => rng.below(30) as i64,
        });
    }
    v.extend(vec![0; trail]);
    v
}

#[test]
fn adaptive_every_precision() {
    let Some((h, _gpu)) = handle() else { return };
    let mut rng = Rng::new(3);
    for (k, &p) in PRECISIONS.iter().enumerate() {
        let lens = adaptive_lens(&mut rng, 0, 0, 7000);
        let a = Comp::new(&mut rng, 8000, &lens);
        let mut c = Case::new(&mut rng, p, a, false, NONE, [ADAPTIVE, rocsparse_spmv_alg_default][k % 2], false);
        (c.it, c.jt) = [(I32, I32), (I64, I32), (I64, I64)][k % 3];
        c.base = (k % 2) as i64;
        compare(h, &c, Api::V1(true), false, &format!("adaptive {p:?}"));
        compare(h, &c, Api::V2, true, &format!("adaptive v2 {p:?}"));
    }
}

#[test]
fn adaptive_partial_scaling_and_symmetric() {
    let Some((h, _gpu)) = handle() else { return };
    let mut rng = Rng::new(4);
    // More than 32 * 256 empty rows before and after: the kernel covers the rows between, partial_scale_y the rest.
    for p in [[dt::F32, dt::F32, dt::F32], [dt::C64, dt::C64, dt::C64]] {
        let lens = adaptive_lens(&mut rng, 9000, 9500, 3500);
        let a = Comp::new(&mut rng, 3000, &lens);
        let c = Case::new(&mut rng, p, a, false, NONE, ADAPTIVE, false);
        compare(h, &c, Api::V1(true), false, "adaptive partial scaling");
    }
    for (k, &p) in PRECISIONS.iter().enumerate() {
        // Symmetric: small blocks of rows, then a block of over 2048 rows (the large kernel).
        let mut a = Comp::symmetric(&mut rng, 300, 5);
        if k % 3 == 0 {
            let lens: Vec<i64> = (0..2600).map(|i| if i % 1000 == 999 { 1 } else { 0 }).collect();
            let b = Comp::new(&mut rng, 2600, &lens);
            // Diagonal entries keep the pattern symmetric.
            let ind: Vec<i64> = (0..2600).filter(|i| i % 1000 == 999).collect();
            a = Comp { outer: 2600, inner: 2600, ptr: b.ptr, ind };
        }
        let mut c = Case::new(&mut rng, p, a, false, NONE, ADAPTIVE, true);
        c.mtype = rocsparse_matrix_type_symmetric;
        compare(h, &c, Api::V1(true), false, &format!("adaptive symmetric {p:?}"));
        compare(h, &c, Api::V2, false, &format!("adaptive symmetric v2 {p:?}"));
    }
}

/// Rows of every LRB bin up to `max` entries.
fn lrb_lens(rng: &mut Rng, max: i64) -> Vec<i64> {
    let mut v = Vec::new();
    let mut len = 0;
    while len <= max {
        for _ in 0..3 {
            v.push(len);
        }
        len = if len < 2 { len + 1 } else { len + 1 + rng.below(len as u64) as i64 };
    }
    for _ in 0..600 {
        v.push(rng.below(5) as i64);
    }
    v
}

#[test]
fn lrb_every_bin() {
    let Some((h, _gpu)) = handle() else { return };
    let mut rng = Rng::new(5);
    for (k, &p) in PRECISIONS.iter().enumerate() {
        let lens = lrb_lens(&mut rng, 4096);
        let a = Comp::new(&mut rng, 5000, &lens);
        let mut c = Case::new(&mut rng, p, a, false, NONE, LRB, false);
        (c.it, c.jt) = [(I32, I32), (I64, I32), (I64, I64)][k % 3];
        c.base = (k % 2) as i64;
        compare(h, &c, Api::V1(true), k % 2 == 0, &format!("lrb {p:?}"));
    }
    // Long rows of many workgroups, exact data.
    let lens = lrb_lens(&mut rng, 20_000);
    let a = Comp::new(&mut rng, 20_000, &lens);
    let c = Case::new(&mut rng, [dt::F64, dt::F64, dt::F64], a, false, NONE, LRB, true);
    compare(h, &c, Api::V2, false, "lrb long rows");
    // Symmetric and transposed: rowsplit for rocsparse_spmv, not implemented for rocsparse_v2_spmv.
    let a = Comp::symmetric(&mut rng, 100, 4);
    let mut c = Case::new(&mut rng, [dt::F32, dt::F32, dt::F32], a, false, NONE, LRB, true);
    c.mtype = rocsparse_matrix_type_symmetric;
    compare(h, &c, Api::V1(true), false, "lrb symmetric");
    assert_eq!(run(h, &c, Api::V2, false, 1).status, rocsparse_status_not_implemented);
    c.mtype = rocsparse_matrix_type_general;
    c.op = TRANS;
    compare(h, &c, Api::V1(true), false, "lrb transposed");
    assert_eq!(run(h, &c, Api::V2, false, 1).status, rocsparse_status_not_implemented);
}

#[test]
fn nnzsplit_every_precision() {
    let Some((h, _gpu)) = handle() else { return };
    let mut rng = Rng::new(6);
    for (k, &p) in PRECISIONS.iter().enumerate() {
        // Short rows, and rows over whole blocks of 256 entries.
        let mut lens: Vec<i64> = (0..400).map(|_| rng.below(40) as i64).collect();
        lens[100] = 520;
        lens[300] = 260;
        let a = Comp::new(&mut rng, 800, &lens);
        let mut c = Case::new(&mut rng, p, a, false, NONE, NNZSPLIT, false);
        (c.it, c.jt) = [(I32, I32), (I64, I32), (I64, I64)][k % 3];
        c.base = (k % 2) as i64;
        compare(h, &c, Api::V1(true), false, &format!("nnzsplit {p:?}"));
        compare(h, &c, Api::V2, true, &format!("nnzsplit v2 {p:?}"));
        // Transposed and symmetric, exact data.
        let a = Comp::new(&mut rng, 300, &lens);
        let c = Case::new(&mut rng, p, a, false, [TRANS, CONJ][k % 2], NNZSPLIT, true);
        compare(h, &c, Api::V2, false, &format!("nnzsplit transposed {p:?}"));
        let a = Comp::symmetric(&mut rng, 200, 5);
        let mut c = Case::new(&mut rng, p, a, false, NONE, NNZSPLIT, true);
        c.mtype = rocsparse_matrix_type_symmetric;
        compare(h, &c, Api::V1(true), false, &format!("nnzsplit symmetric {p:?}"));
    }
}

#[test]
fn csc_every_operation_and_algorithm() {
    let Some((h, _gpu)) = handle() else { return };
    let mut rng = Rng::new(7);
    for (k, &p) in PRECISIONS.iter().enumerate() {
        for alg in [ROWSPLIT, ADAPTIVE, LRB, NNZSPLIT] {
            for op in [NONE, TRANS, CONJ] {
                let lens = mixed_lens(&mut rng, 150, 300);
                let a = Comp::new(&mut rng, 170, &lens);
                // The product with op none is the transposed csrmv: atomic, exact data.
                let mut c = Case::new(&mut rng, p, a, true, op, alg, op == NONE || alg == NNZSPLIT);
                (c.it, c.jt) = [(I32, I32), (I64, I32), (I64, I64)][k % 3];
                c.base = ((k + op as usize) % 2) as i64;
                compare(h, &c, Api::V1(true), false, &format!("csc {p:?} alg {alg} op {op}"));
                compare(h, &c, Api::V2, false, &format!("csc v2 {p:?} alg {alg} op {op}"));
            }
        }
    }
}

#[test]
fn analysis_kept_reused_and_dropped() {
    let Some((h, _gpu)) = handle() else { return };
    let mut rng = Rng::new(8);
    let p = [dt::F64, dt::F64, dt::F64];
    for alg in [ADAPTIVE, LRB, NNZSPLIT] {
        // Without a preprocess stage rocsparse_spmv falls back to rowsplit.
        let lens = mixed_lens(&mut rng, 300, 500);
        let a = Comp::new(&mut rng, 400, &lens);
        let c = Case::new(&mut rng, p, a, false, NONE, alg, false);
        compare(h, &c, Api::V1(false), false, &format!("alg {alg} without analysis"));
        // The v2 compute stage needs the analysis stage first.
        let out = {
            use rocsparse_v2_spmv_stage_::*;
            let mut d = null_mut();
            ok!(rocsparse_create_spmv_descr(&mut d));
            let (mut mat, mut vx, mut vy) = (null_mut(), null_mut(), null_mut());
            let dptr = cuda::upload(&idx_bytes(&c.a.ptr, I32));
            let dind = cuda::upload(&idx_bytes(&c.a.ind, I32));
            let dval = cuda::upload(&c.val);
            let dx = cuda::upload(&c.x);
            let dy = cuda::upload(&c.y);
            ok!(rocsparse_create_csr_descr(
                &mut mat,
                c.rows,
                c.cols,
                c.a.nnz(),
                dptr as _,
                dind as _,
                dval as _,
                I32,
                I32,
                0,
                c.t
            ));
            ok!(rocsparse_create_dnvec_descr(&mut vx, c.cols, dx as _, c.t));
            ok!(rocsparse_create_dnvec_descr(&mut vy, c.rows, dy as _, c.t));
            for (input, v) in [(0u32, alg), (1, NONE), (2, c.t), (3, c.t)] {
                ok!(rocsparse_spmv_set_input(h, d, input, (&v as *const u32).cast(), 4, null_mut()));
            }
            let (al, be) = (1.0f64, 0.0f64);
            let (pa, pb) = ((&al as *const f64).cast(), (&be as *const f64).cast());
            let s = |stage| unsafe { rocsparse_v2_spmv(h, d, pa, mat, vx, pb, vy, stage, 0, null_mut(), null_mut()) };
            let early = s(rocsparse_v2_spmv_stage_compute);
            ok!(s(rocsparse_v2_spmv_stage_analysis));
            let twice = s(rocsparse_v2_spmv_stage_analysis);
            ok!(s(rocsparse_v2_spmv_stage_compute));
            ok!(rocsparse_destroy_spmv_descr(d));
            ok!(rocsparse_destroy_dnvec_descr(vx));
            ok!(rocsparse_destroy_dnvec_descr(vy));
            ok!(rocsparse_destroy_spmat_descr(mat));
            for p in [dptr, dind, dval, dx, dy] {
                cuda::free(p);
            }
            (early, twice)
        };
        assert_eq!(out, (rocsparse_status_invalid_value, rocsparse_status_invalid_value), "alg {alg}");
        // Computing again reuses the analysis: the same results each time.
        let twice = run(h, &c, Api::V1(true), false, 1);
        assert_eq!(twice.status, 0);
    }
    // rocsparse_csr_set_pointers drops `analysed` but rocSPARSE keeps the matrix's analysis: the adaptive product
    // then finds the analysis of other arrays (INVALID_POINTER) until the preprocess stage runs again.
    let lens = mixed_lens(&mut rng, 100, 100);
    let a = Comp::new(&mut rng, 100, &lens);
    let c = Case::new(&mut rng, p, a, false, NONE, ADAPTIVE, false);
    let ptr = cuda::upload(&idx_bytes(&c.a.ptr, I32));
    let ptr2 = cuda::upload(&idx_bytes(&c.a.ptr, I32));
    let ind = cuda::upload(&idx_bytes(&c.a.ind, I32));
    let val = cuda::upload(&c.val);
    let (dx, dy) = (cuda::upload(&c.x), cuda::upload(&c.y));
    let (mut mat, mut vx, mut vy) = (null_mut(), null_mut(), null_mut());
    ok!(rocsparse_create_csr_descr(
        &mut mat,
        c.rows,
        c.cols,
        c.a.nnz(),
        ptr as _,
        ind as _,
        val as _,
        I32,
        I32,
        0,
        c.t
    ));
    ok!(rocsparse_create_dnvec_descr(&mut vx, c.cols, dx as _, c.t));
    ok!(rocsparse_create_dnvec_descr(&mut vy, c.rows, dy as _, c.t));
    let (al, be) = (1.0f64, 0.0f64);
    let (pa, pb): (*const c_void, *const c_void) = ((&al as *const f64).cast(), (&be as *const f64).cast());
    use rocsparse_spmv_stage_::*;
    let mut size = 0usize;
    let sp: *mut usize = &mut size;
    let s = |stage| unsafe { rocsparse_spmv(h, NONE, pa, mat, vx, pb, vy, c.t, ADAPTIVE, stage, sp, null_mut()) };
    ok!(s(rocsparse_spmv_stage_preprocess));
    ok!(s(rocsparse_spmv_stage_compute));
    ok!(rocsparse_csr_set_pointers(mat, ptr2 as _, ind as _, val as _));
    assert_eq!(s(rocsparse_spmv_stage_compute), rocsparse_status_invalid_pointer);
    ok!(s(rocsparse_spmv_stage_preprocess));
    ok!(s(rocsparse_spmv_stage_compute));
    ok!(rocsparse_destroy_dnvec_descr(vx));
    ok!(rocsparse_destroy_dnvec_descr(vy));
    ok!(rocsparse_destroy_spmat_descr(mat));
    for p in [ptr, ptr2, ind, val, dx, dy] {
        cuda::free(p);
    }
}

#[test]
fn scalars_zero_one_and_empty() {
    let Some((h, _gpu)) = handle() else { return };
    let mut rng = Rng::new(9);
    let p = [dt::C32, dt::C32, dt::C32];
    for alg in [ROWSPLIT, ADAPTIVE, LRB, NNZSPLIT] {
        let lens = mixed_lens(&mut rng, 200, 300);
        let a = Comp::new(&mut rng, 200, &lens);
        let mut c = Case::new(&mut rng, p, a, false, NONE, alg, false);
        for (al, be) in [([0.0, 0.0], [1.0, 0.0]), ([0.0, 0.0], [0.5, 0.5]), ([1.0, 0.0], [0.0, 0.0])] {
            (c.alpha, c.beta) = (al, be);
            compare(h, &c, Api::V1(true), false, &format!("alg {alg} alpha {al:?} beta {be:?}"));
            compare(h, &c, Api::V2, true, &format!("alg {alg} v2 device alpha {al:?} beta {be:?}"));
        }
        // No entries: y = beta y.
        let a = Comp::new(&mut rng, 30, &[0; 40]);
        let c = Case::new(&mut rng, p, a, false, TRANS, alg, false);
        compare(h, &c, Api::V2, false, &format!("alg {alg} empty"));
    }
}

/// `CU_GRAPH_NODE_TYPE_MEM_ALLOC`, `CU_GRAPH_NODE_TYPE_MEM_FREE` and `CU_GRAPH_NODE_TYPE_HOST`.
const BANNED: [i32; 3] = [10, 11, 3];

#[test]
fn compute_captures_without_allocations() {
    let _gpu = GPU.write().unwrap_or_else(|e| e.into_inner());
    let Some(h) = setup() else { return };
    let d = driver().unwrap();
    let mut rng = Rng::new(10);
    let mut st = null_mut();
    assert_eq!(unsafe { (d.cuStreamCreate)(&mut st, 1) }, CUDA_SUCCESS);
    ok!(rocsparse_set_stream(h, st as hipStream_t));
    for alg in [ROWSPLIT, ADAPTIVE, LRB, NNZSPLIT] {
        let lens = adaptive_lens(&mut rng, 0, 0, 5000);
        let a = Comp::new(&mut rng, 6000, &lens);
        let c = Case::new(&mut rng, [dt::F64, dt::F64, dt::F64], a, false, NONE, alg, true);
        let dptr = cuda::upload(&idx_bytes(&c.a.ptr, I32));
        let dind = cuda::upload(&idx_bytes(&c.a.ind, I32));
        let dval = cuda::upload(&c.val);
        let dx = cuda::upload(&c.x);
        let dy = cuda::upload(&c.y);
        let (mut mat, mut vx, mut vy) = (null_mut(), null_mut(), null_mut());
        ok!(rocsparse_create_csr_descr(
            &mut mat,
            c.rows,
            c.cols,
            c.a.nnz(),
            dptr as _,
            dind as _,
            dval as _,
            I32,
            I32,
            0,
            c.t
        ));
        ok!(rocsparse_create_dnvec_descr(&mut vx, c.cols, dx as _, c.t));
        ok!(rocsparse_create_dnvec_descr(&mut vy, c.rows, dy as _, c.t));
        let (al, be) = (c.alpha[0], c.beta[0]);
        let (pa, pb): (*const c_void, *const c_void) = ((&al as *const f64).cast(), (&be as *const f64).cast());
        use rocsparse_spmv_stage_::*;
        let mut size = 0usize;
        let sp: *mut usize = &mut size;
        let s = |stage| unsafe { rocsparse_spmv(h, NONE, pa, mat, vx, pb, vy, c.t, alg, stage, sp, null_mut()) };
        ok!(s(rocsparse_spmv_stage_preprocess));
        assert_eq!(unsafe { (d.cuStreamSynchronize)(st) }, CUDA_SUCCESS);
        assert_eq!(unsafe { (d.cuStreamBeginCapture_v2)(st, 1) }, CUDA_SUCCESS);
        let status = s(rocsparse_spmv_stage_compute);
        let mut g = null_mut();
        assert_eq!(unsafe { (d.cuStreamEndCapture)(st, &mut g) }, CUDA_SUCCESS, "alg {alg}: capture");
        assert_eq!(status, 0, "alg {alg}");
        let mut n = 0usize;
        assert_eq!(unsafe { (d.cuGraphGetNodes)(g, null_mut(), &mut n) }, CUDA_SUCCESS);
        let mut nodes = vec![null_mut(); n];
        assert_eq!(unsafe { (d.cuGraphGetNodes)(g, nodes.as_mut_ptr(), &mut n) }, CUDA_SUCCESS);
        for &node in &nodes {
            let mut t = 0;
            assert_eq!(unsafe { (d.cuGraphNodeGetType)(node, &mut t) }, CUDA_SUCCESS);
            assert!(!BANNED.contains(&t), "alg {alg}: a node of type {t}");
        }
        let mut e = null_mut();
        assert_eq!(unsafe { (d.cuGraphInstantiateWithFlags)(&mut e, g, 0) }, CUDA_SUCCESS);
        assert_eq!(unsafe { (d.cuGraphLaunch)(e, st) }, CUDA_SUCCESS);
        assert_eq!(unsafe { (d.cuStreamSynchronize)(st) }, CUDA_SUCCESS);
        let got = load::<f64>(c.t, &cuda::download::<u8>(dy, c.y.len()));
        let want = Em::<f64>::new(&c).run(alg_of(alg), true, true).unwrap();
        check(&got, &want, &format!("captured alg {alg}"));
        unsafe {
            (d.cuGraphExecDestroy)(e);
            (d.cuGraphDestroy)(g);
        }
        ok!(rocsparse_destroy_dnvec_descr(vx));
        ok!(rocsparse_destroy_dnvec_descr(vy));
        ok!(rocsparse_destroy_spmat_descr(mat));
        for p in [dptr, dind, dval, dx] {
            cuda::free(p);
        }
    }
    ok!(rocsparse_set_stream(h, null_mut()));
    assert_eq!(unsafe { (d.cuStreamDestroy_v2)(st) }, CUDA_SUCCESS);
}

#[test]
fn bsr_of_unit_blocks_and_sell_of_unit_slices_are_csrmv() {
    let Some((h, _gpu)) = handle() else { return };
    let mut rng = Rng::new(11);
    for (k, &p) in PRECISIONS.iter().enumerate() {
        for op in [NONE, TRANS, CONJ] {
            let lens = adaptive_lens(&mut rng, 0, 0, 4000);
            let a = Comp::new(&mut rng, 5000, &lens);
            // Atomic paths (transposed products, rows of several workgroups) on exact data.
            let mut c = Case::new(&mut rng, p, a, false, op, rocsparse_spmv_alg_bsr, true);
            (c.it, c.jt) = [(I32, I32), (I64, I32), (I64, I64)][k % 3];
            c.base = (k % 2) as i64;
            c.alt = BSR1;
            compare(h, &c, Api::V1(k % 2 == 0), false, &format!("bsr {p:?} op {op}"));
            compare(h, &c, Api::V2, true, &format!("bsr v2 {p:?} op {op}"));
            c.alt = SELL1;
            c.alg = rocsparse_spmv_alg_sell;
            compare(h, &c, Api::V2, k % 2 == 1, &format!("sell {p:?} op {op}"));
        }
        let a = Comp::symmetric(&mut rng, 300, 5);
        let mut c = Case::new(&mut rng, p, a, false, NONE, rocsparse_spmv_alg_bsr, true);
        c.mtype = rocsparse_matrix_type_symmetric;
        c.alt = BSR1;
        compare(h, &c, Api::V2, false, &format!("bsr symmetric {p:?}"));
        compare(h, &c, Api::V1(false), false, &format!("bsr symmetric rowsplit {p:?}"));
        c.alt = SELL1;
        c.alg = rocsparse_spmv_alg_sell;
        compare(h, &c, Api::V2, false, &format!("sell symmetric {p:?}"));
    }
}
