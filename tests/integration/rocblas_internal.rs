//! rocBLAS's internal C++ templates (`rocblas_internal_*`, csrc/internal.cpp), called by their mangled names as
//! rocSOLVER calls them, against the CPU: GEMM (strided and pointer-array batches, offsets, host and device scalars),
//! trsm and trmm (every side, fill, operation and diagonal, through the recursion), symm, syr2k, herk and her2k
//! (one triangle written, the other untouched), gemv, ger, trsv, axpy, scal, dot and iamax (results on the host and
//! the device, rocBLAS's workspace sizes), trtri, rotg in host pointer mode, the numerics check, trsm's workspace
//! sizes (rocBLAS's formula) and the handle's data pointer. Each test returns early, passing, without a CUDA device.
#![allow(clippy::too_many_arguments, improper_ctypes)]

#[path = "common/cuda.rs"]
mod cuda;

use cuda::{context, download, free, upload};
use std::ffi::c_void;
use zlocm_rocblas_sys::*;

type H = rocblas_handle;
type S = i64;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
struct C64 {
    re: f64,
    im: f64,
}

unsafe extern "C" {
    #[link_name = "_Z33rocblas_internal_herk_ex_templateI19rocblas_complex_numIdEdS0_IfES1_E15rocblas_status_P15_rocblas_handle13rocblas_fill_18rocblas_operation_iiPKT0_PKT1_17rocblas_datatype_lilSA_PT2_SE_lilSE_i"]
    fn herk_ex_z(
        h: H,
        uplo: u32,
        trans: u32,
        n: i32,
        k: i32,
        alpha: *const f64,
        a: u64,
        a_type: u32,
        a_offset: S,
        lda: i32,
        a_stride: S,
        beta: *const f64,
        c: u64,
        c_type: u32,
        c_offset: S,
        ldc: i32,
        c_stride: S,
        compute_type: u32,
        batch: i32,
    ) -> u32;
    #[link_name = "_Z33rocblas_internal_herk_ex_templateI19rocblas_complex_numIdEdS0_IfES2_E15rocblas_status_P15_rocblas_handle13rocblas_fill_18rocblas_operation_iiPKT0_PKT1_17rocblas_datatype_lilSA_PT2_SE_lilSE_i"]
    fn herk_ex_c(
        h: H,
        uplo: u32,
        trans: u32,
        n: i32,
        k: i32,
        alpha: *const f64,
        a: u64,
        a_type: u32,
        a_offset: S,
        lda: i32,
        a_stride: S,
        beta: *const f64,
        c: u64,
        c_type: u32,
        c_offset: S,
        ldc: i32,
        c_stride: S,
        compute_type: u32,
        batch: i32,
    ) -> u32;
    #[link_name = "_Z30rocblas_internal_gemm_templateIdE15rocblas_status_P15_rocblas_handle18rocblas_operation_S3_iiiPKT_S6_lilS6_lilS6_PS4_lili"]
    fn gemm(
        h: H,
        ta: u32,
        tb: u32,
        m: i32,
        n: i32,
        k: i32,
        alpha: *const f64,
        a: u64,
        oa: S,
        lda: i32,
        sa: S,
        b: u64,
        ob: S,
        ldb: i32,
        sb: S,
        beta: *const f64,
        c: u64,
        oc: S,
        ldc: i32,
        sc: S,
        batch: i32,
    ) -> u32;
    #[link_name = "_Z38rocblas_internal_gemm_batched_templateIdE15rocblas_status_P15_rocblas_handle18rocblas_operation_S3_iiiPKT_PKS6_lilS8_lilS6_PKPS4_lili"]
    fn gemm_batched(
        h: H,
        ta: u32,
        tb: u32,
        m: i32,
        n: i32,
        k: i32,
        alpha: *const f64,
        a: u64,
        oa: S,
        lda: i32,
        sa: S,
        b: u64,
        ob: S,
        ldb: i32,
        sb: S,
        beta: *const f64,
        c: u64,
        oc: S,
        ldc: i32,
        sc: S,
        batch: i32,
    ) -> u32;
    #[link_name = "_Z30rocblas_internal_trsm_templateIdE15rocblas_status_P15_rocblas_handle13rocblas_side_13rocblas_fill_18rocblas_operation_17rocblas_diagonal_iiPKT_S9_lilPS7_lilibPvSB_SB_SB_S9_ill"]
    fn trsm(
        h: H,
        side: u32,
        uplo: u32,
        trans: u32,
        diag: u32,
        m: i32,
        n: i32,
        alpha: *const f64,
        a: u64,
        oa: S,
        lda: i32,
        sa: S,
        b: u64,
        ob: S,
        ldb: i32,
        sb: S,
        batch: i32,
        optimal: bool,
        w1: *mut c_void,
        w2: *mut c_void,
        w3: *mut c_void,
        w4: *mut c_void,
        inva: *const f64,
        inva_size: i32,
        oi: S,
        si: S,
    ) -> u32;
    #[link_name = "_Z30rocblas_internal_trmm_templateIdE15rocblas_status_P15_rocblas_handle13rocblas_side_13rocblas_fill_18rocblas_operation_17rocblas_diagonal_iiPKT_lS9_lilS9_lilPS7_lili"]
    fn trmm(
        h: H,
        side: u32,
        uplo: u32,
        trans: u32,
        diag: u32,
        m: i32,
        n: i32,
        alpha: *const f64,
        salpha: S,
        a: u64,
        oa: S,
        lda: i32,
        sa: S,
        b: u64,
        ob: S,
        ldb: i32,
        sb: S,
        c: u64,
        oc: S,
        ldc: i32,
        sc: S,
        batch: i32,
    ) -> u32;
    #[link_name = "_Z30rocblas_internal_symm_templateIdE15rocblas_status_P15_rocblas_handle13rocblas_side_13rocblas_fill_iiPKT_S7_lilS7_lilS7_PS5_lili"]
    fn symm(
        h: H,
        side: u32,
        uplo: u32,
        m: i32,
        n: i32,
        alpha: *const f64,
        a: u64,
        oa: S,
        lda: i32,
        sa: S,
        b: u64,
        ob: S,
        ldb: i32,
        sb: S,
        beta: *const f64,
        c: u64,
        oc: S,
        ldc: i32,
        sc: S,
        batch: i32,
    ) -> u32;
    #[link_name = "_Z31rocblas_internal_syr2k_templateIdE15rocblas_status_P15_rocblas_handle13rocblas_fill_18rocblas_operation_iiPKT_S7_lilS7_lilS7_PS5_lili"]
    fn syr2k(
        h: H,
        uplo: u32,
        trans: u32,
        n: i32,
        k: i32,
        alpha: *const f64,
        a: u64,
        oa: S,
        lda: i32,
        sa: S,
        b: u64,
        ob: S,
        ldb: i32,
        sb: S,
        beta: *const f64,
        c: u64,
        oc: S,
        ldc: i32,
        sc: S,
        batch: i32,
    ) -> u32;
    #[link_name = "_Z30rocblas_internal_herk_templateI19rocblas_complex_numIdEE15rocblas_status_P15_rocblas_handle13rocblas_fill_18rocblas_operation_iiPKN19rocblas_real_t_implIT_vE4typeEPKS8_lilSC_PS8_lili"]
    fn herk(
        h: H,
        uplo: u32,
        trans: u32,
        n: i32,
        k: i32,
        alpha: *const f64,
        a: u64,
        oa: S,
        lda: i32,
        sa: S,
        beta: *const f64,
        c: u64,
        oc: S,
        ldc: i32,
        sc: S,
        batch: i32,
    ) -> u32;
    #[link_name = "_Z31rocblas_internal_her2k_templateI19rocblas_complex_numIdEE15rocblas_status_P15_rocblas_handle13rocblas_fill_18rocblas_operation_iiPKT_S9_lilS9_lilPKN19rocblas_real_t_implIS7_vE4typeEPS7_lili"]
    fn her2k(
        h: H,
        uplo: u32,
        trans: u32,
        n: i32,
        k: i32,
        alpha: *const C64,
        a: u64,
        oa: S,
        lda: i32,
        sa: S,
        b: u64,
        ob: S,
        ldb: i32,
        sb: S,
        beta: *const f64,
        c: u64,
        oc: S,
        ldc: i32,
        sc: S,
        batch: i32,
    ) -> u32;
    #[link_name = "_Z30rocblas_internal_gemv_templateIdE15rocblas_status_P15_rocblas_handle18rocblas_operation_iiPKT_lS6_lilS6_lilS6_lPS4_liliS7_"]
    fn gemv(
        h: H,
        trans: u32,
        m: i32,
        n: i32,
        alpha: *const f64,
        salpha: S,
        a: u64,
        oa: S,
        lda: i32,
        sa: S,
        x: u64,
        ox: S,
        incx: i32,
        sx: S,
        beta: *const f64,
        sbeta: S,
        y: u64,
        oy: S,
        incy: i32,
        sy: S,
        batch: i32,
        w: *mut f64,
    ) -> u32;
    #[link_name = "_Z29rocblas_internal_ger_templateIdE15rocblas_status_P15_rocblas_handleiiPKT_lS5_lilS5_lilPS3_lili"]
    fn ger(
        h: H,
        m: i32,
        n: i32,
        alpha: *const f64,
        salpha: S,
        x: u64,
        ox: S,
        incx: i32,
        sx: S,
        y: u64,
        oy: S,
        incy: i32,
        sy: S,
        a: u64,
        oa: S,
        lda: i32,
        sa: S,
        batch: i32,
    ) -> u32;
    #[link_name = "_Z30rocblas_internal_trsv_templateIdE15rocblas_status_P15_rocblas_handle13rocblas_fill_18rocblas_operation_17rocblas_diagonal_iPKT_lilPS6_liliPi"]
    fn trsv(
        h: H,
        uplo: u32,
        trans: u32,
        diag: u32,
        n: i32,
        a: u64,
        oa: S,
        lda: i32,
        sa: S,
        x: u64,
        ox: S,
        incx: i32,
        sx: S,
        batch: i32,
        w: *mut i32,
    ) -> u32;
    #[link_name = "_Z30rocblas_internal_axpy_templateIdE15rocblas_status_P15_rocblas_handleiPKT_lS5_lilPS3_lili"]
    fn axpy(
        h: H,
        n: i32,
        alpha: *const f64,
        salpha: S,
        x: u64,
        ox: S,
        incx: i32,
        sx: S,
        y: u64,
        oy: S,
        incy: i32,
        sy: S,
        batch: i32,
    ) -> u32;
    #[link_name = "_Z30rocblas_internal_scal_templateI19rocblas_complex_numIdEdE15rocblas_status_P15_rocblas_handleiPKT0_lPT_lili"]
    fn zdscal(h: H, n: i32, alpha: *const f64, salpha: S, x: u64, ox: S, incx: i32, sx: S, batch: i32) -> u32;
    #[link_name = "_Z29rocblas_internal_dot_templateIddE15rocblas_status_P15_rocblas_handleiPKT_lilS5_liliPS3_PT0_"]
    fn dot(
        h: H,
        n: i32,
        x: u64,
        ox: S,
        incx: i32,
        sx: S,
        y: u64,
        oy: S,
        incy: i32,
        sy: S,
        batch: i32,
        results: *mut f64,
        w: u64,
    ) -> u32;
    #[link_name = "_Z31rocblas_internal_iamax_templateIddE15rocblas_status_P15_rocblas_handleiPKT_liliPiP21rocblas_index_value_tIT0_E"]
    fn iamax(h: H, n: i32, x: u64, ox: S, incx: i32, sx: S, batch: i32, result: *mut i32, w: u64) -> u32;
    #[link_name = "_Z31rocblas_internal_trtri_templateIdE15rocblas_status_P15_rocblas_handle13rocblas_fill_17rocblas_diagonal_iPKT_lillPS5_lilliiS8_"]
    fn trtri(
        h: H,
        uplo: u32,
        diag: u32,
        n: i32,
        a: u64,
        oa: S,
        lda: i32,
        sa: S,
        ssa: S,
        inv: u64,
        oi: S,
        ldi: i32,
        si: S,
        ssi: S,
        batch: i32,
        sub: i32,
        w: *mut f64,
    ) -> u32;
    #[link_name = "_Z30rocblas_internal_rotg_launcherIiPdS0_E15rocblas_status_P15_rocblas_handleT0_llS4_llT1_llS4_llT_"]
    fn rotg(
        h: H,
        a: *mut f64,
        oa: S,
        sa: S,
        b: *mut f64,
        ob: S,
        sb: S,
        c: *mut f64,
        oc: S,
        sc: S,
        s: *mut f64,
        os: S,
        ss: S,
        batch: i32,
    ) -> u32;
    #[link_name = "_Z47rocblas_internal_check_numerics_vector_templateIPKdE15rocblas_status_PKcP15_rocblas_handlelT_llllib"]
    fn numerics_vector(
        name: *const u8,
        h: H,
        n: i64,
        x: u64,
        ox: S,
        incx: i64,
        sx: S,
        batch: i64,
        mode: i32,
        input: bool,
    ) -> u32;
    #[link_name = "_Z36rocblas_internal_trsm_workspace_sizeIdE15rocblas_status_13rocblas_side_18rocblas_operation_iiiiPmS3_S3_S3_S3_"]
    fn trsm_workspace_size(
        side: u32,
        trans: u32,
        m: i32,
        n: i32,
        batch: i32,
        inva_size: i32,
        w1: *mut usize,
        w2: *mut usize,
        w3: *mut usize,
        w4: *mut usize,
        w5: *mut usize,
    ) -> u32;
}

const N: u32 = rocblas_operation_::rocblas_operation_none;
const T: u32 = rocblas_operation_::rocblas_operation_transpose;
const UP: u32 = rocblas_fill_::rocblas_fill_upper;
const LO: u32 = rocblas_fill_::rocblas_fill_lower;
const LEFT: u32 = rocblas_side_::rocblas_side_left;
const RIGHT: u32 = rocblas_side_::rocblas_side_right;
const NONUNIT: u32 = rocblas_diagonal_::rocblas_diagonal_non_unit;
const UNIT: u32 = rocblas_diagonal_::rocblas_diagonal_unit;

/// Values in [-1, 1) from `seed`.
fn data(n: usize, seed: u64) -> Vec<f64> {
    let mut s = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    (0..n)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 11) as f64 / (1u64 << 52) as f64 - 1.0
        })
        .collect()
}

fn handle(device_mode: bool) -> H {
    let mut h = std::ptr::null_mut();
    assert_eq!(unsafe { zlocm_rocblas::rocblas_create_handle(&mut h) }, 0);
    if device_mode {
        assert_eq!(unsafe { zlocm_rocblas::rocblas_set_pointer_mode(h, 1) }, 0);
    }
    h
}

fn destroy(h: H) {
    assert_eq!(unsafe { zlocm_rocblas::rocblas_destroy_handle(h) }, 0);
}

fn close(got: &[f64], want: &[f64], tol: f64, what: &str) {
    assert_eq!(got.len(), want.len(), "{what}");
    let scale = want.iter().fold(1f64, |m, v| m.max(v.abs()));
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert!((g - w).abs() <= tol * scale, "{what}: element {i}: {g} != {w}");
    }
}

/// op(M)(i, j) of a column-major matrix with leading dimension ld.
fn at(m: &[f64], ld: usize, op: u32, i: usize, j: usize) -> f64 {
    if op == N { m[i + j * ld] } else { m[j + i * ld] }
}

/// A scalar the call reads: the host value, or in device mode a device copy (freed by the caller).
fn scalar(device_mode: bool, v: &f64) -> (*const f64, Option<u64>) {
    if device_mode {
        let p = upload(std::slice::from_ref(v));
        (p as *const f64, Some(p))
    } else {
        (v, None)
    }
}

#[test]
fn gemm_strided_and_batched() {
    if !context() {
        return;
    }
    for device_mode in [false, true] {
        let h = handle(device_mode);
        for (ta, tb) in [(N, N), (T, N), (N, T), (T, T)] {
            let (m, n, k, batch) = (37usize, 29usize, 45usize, 3usize);
            let (lda, ldb, ldc) = (50usize, 52usize, 41usize);
            let (sa, sb, sc) = (lda * 50 + 3, ldb * 50 + 5, ldc * n + 7);
            let (oa, ob, oc) = (2usize, 1usize, 3usize);
            let a = data(oa + sa * batch, 1);
            let b = data(ob + sb * batch, 2);
            let c0 = data(oc + sc * batch, 3);
            let (alpha, beta) = (0.75, -0.5);
            let mut want = c0.clone();
            for bi in 0..batch {
                for j in 0..n {
                    for i in 0..m {
                        let s: f64 = (0..k)
                            .map(|l| at(&a[oa + bi * sa..], lda, ta, i, l) * at(&b[ob + bi * sb..], ldb, tb, l, j))
                            .sum();
                        let ci = oc + bi * sc + i + j * ldc;
                        want[ci] = alpha * s + beta * c0[ci];
                    }
                }
            }
            let (pa, pb, pc) = (upload(&a), upload(&b), upload(&c0));
            let (al, fa) = scalar(device_mode, &alpha);
            let (be, fb) = scalar(device_mode, &beta);
            let st = unsafe {
                gemm(
                    h,
                    ta,
                    tb,
                    m as i32,
                    n as i32,
                    k as i32,
                    al,
                    pa,
                    oa as S,
                    lda as i32,
                    sa as S,
                    pb,
                    ob as S,
                    ldb as i32,
                    sb as S,
                    be,
                    pc,
                    oc as S,
                    ldc as i32,
                    sc as S,
                    batch as i32,
                )
            };
            assert_eq!(st, 0);
            close(&download(pc, c0.len()), &want, 1e-12, &format!("gemm {ta} {tb} device {device_mode}"));
            // The same through arrays of pointers (each batch's at the strided one).
            let pc = upload(&c0);
            let arr = |p: u64, s: usize| upload(&(0..batch).map(|i| p + (i * s * 8) as u64).collect::<Vec<u64>>());
            let (aa, ab, ac) = (arr(pa, sa), arr(pb, sb), arr(pc, sc));
            let st = unsafe {
                gemm_batched(
                    h,
                    ta,
                    tb,
                    m as i32,
                    n as i32,
                    k as i32,
                    al,
                    aa,
                    oa as S,
                    lda as i32,
                    0,
                    ab,
                    ob as S,
                    ldb as i32,
                    0,
                    be,
                    ac,
                    oc as S,
                    ldc as i32,
                    0,
                    batch as i32,
                )
            };
            assert_eq!(st, 0);
            close(&download(pc, c0.len()), &want, 1e-12, &format!("gemm_batched {ta} {tb}"));
            for p in [pa, pb, aa, ab, ac].into_iter().chain(fa).chain(fb) {
                free(p);
            }
        }
        destroy(h);
    }
}

/// A triangular matrix of order k (its other triangle garbage), well conditioned.
fn triangle(k: usize, ld: usize, seed: u64) -> Vec<f64> {
    let mut a = data(ld * k, seed);
    for i in 0..k {
        a[i + i * ld] = 2.0 + a[i + i * ld].abs();
    }
    a.iter_mut().for_each(|v| *v *= 0.5);
    a
}

/// op(A)(i, j) of the triangle of A (uplo, diag) as BLAS reads it.
fn tri_at(a: &[f64], ld: usize, uplo: u32, trans: u32, diag: u32, i: usize, j: usize) -> f64 {
    let (r, c) = if trans == N { (i, j) } else { (j, i) };
    if r == c {
        return if diag == UNIT { 1.0 } else { a[r + c * ld] };
    }
    if (uplo == UP) == (r < c) { a[r + c * ld] } else { 0.0 }
}

#[test]
fn trsm_and_trmm() {
    if !context() {
        return;
    }
    let h = handle(false);
    for (m, n) in [(5usize, 7usize), (70, 45), (33, 130)] {
        for side in [LEFT, RIGHT] {
            for uplo in [UP, LO] {
                for trans in [N, T] {
                    for diag in [NONUNIT, UNIT] {
                        let k = if side == LEFT { m } else { n };
                        let (lda, ldb) = (k + 3, m + 2);
                        let a = triangle(k, lda, 11);
                        let b = data(ldb * n, 12);
                        let alpha = 1.5;
                        // op(A) as a dense matrix.
                        let opa: Vec<f64> =
                            (0..k * k).map(|x| tri_at(&a, lda, uplo, trans, diag, x % k, x / k)).collect();
                        // trmm: C = alpha op(A) B (left) or alpha B op(A), into a separate C.
                        let mut want = vec![0.0; ldb * n];
                        for j in 0..n {
                            for i in 0..m {
                                let s: f64 = if side == LEFT {
                                    (0..k).map(|l| opa[i + l * k] * b[l + j * ldb]).sum()
                                } else {
                                    (0..k).map(|l| b[i + l * ldb] * opa[l + j * k]).sum()
                                };
                                want[i + j * ldb] = alpha * s;
                            }
                        }
                        let (pa, pb, pc) = (upload(&a), upload(&b), upload(&vec![0.0; ldb * n]));
                        let st = unsafe {
                            trmm(
                                h, side, uplo, trans, diag, m as i32, n as i32, &alpha, 0, pa, 0, lda as i32, 0, pb, 0,
                                ldb as i32, 0, pc, 0, ldb as i32, 0, 1,
                            )
                        };
                        assert_eq!(st, 0);
                        let what = format!("trmm m {m} n {n} side {side} uplo {uplo} trans {trans} diag {diag}");
                        let c = download(pc, ldb * n);
                        let rows: Vec<f64> = (0..ldb * n).filter(|x| x % ldb < m).map(|x| c[x]).collect();
                        let wrows: Vec<f64> = (0..ldb * n).filter(|x| x % ldb < m).map(|x| want[x]).collect();
                        close(&rows, &wrows, 1e-12, &what);
                        // trsm: B = alpha op(A)^-1 B (left) or alpha B op(A)^-1, checked by multiplying back.
                        let st = unsafe {
                            trsm(
                                h,
                                side,
                                uplo,
                                trans,
                                diag,
                                m as i32,
                                n as i32,
                                &alpha,
                                pa,
                                0,
                                lda as i32,
                                0,
                                pb,
                                0,
                                ldb as i32,
                                0,
                                1,
                                true,
                                std::ptr::null_mut(),
                                std::ptr::null_mut(),
                                std::ptr::null_mut(),
                                std::ptr::null_mut(),
                                std::ptr::null(),
                                0,
                                0,
                                0,
                            )
                        };
                        assert_eq!(st, 0);
                        let x: Vec<f64> = download(pb, ldb * n);
                        let mut back = vec![0.0; m * n];
                        let mut rhs = vec![0.0; m * n];
                        for j in 0..n {
                            for i in 0..m {
                                back[i + j * m] = if side == LEFT {
                                    (0..k).map(|l| opa[i + l * k] * x[l + j * ldb]).sum()
                                } else {
                                    (0..k).map(|l| x[i + l * ldb] * opa[l + j * k]).sum()
                                };
                                rhs[i + j * m] = alpha * b[i + j * ldb];
                            }
                        }
                        close(&back, &rhs, 1e-10, &format!("trsm {what}"));
                        free(pa);
                    }
                }
            }
        }
    }
    destroy(h);
}

#[test]
fn rocm714_herk_ex_internal_writes_strided_triangles() {
    use rocblas_datatype_::{rocblas_datatype_f32_c, rocblas_datatype_f64_c};
    use rocblas_operation_::rocblas_operation_conjugate_transpose;

    type HerkEx = unsafe extern "C" fn(
        H,
        u32,
        u32,
        i32,
        i32,
        *const f64,
        u64,
        u32,
        S,
        i32,
        S,
        *const f64,
        u64,
        u32,
        S,
        i32,
        S,
        u32,
        i32,
    ) -> u32;

    if !context() {
        return;
    }
    // The native template takes host alpha and beta after the public dispatch stages them.
    let h = handle(true);
    let mut input = [[f32::NAN; 2]; 13];
    input[1] = [1.0, 2.0];
    input[3] = [3.0, 4.0];
    input[7] = [2.0, -1.0];
    input[9] = [-1.0, 2.0];
    let a = upload(&input);
    let initial = [[10.0f64, 20.0]; 16];
    let mut expected = initial;
    expected[2] = [15.0, 0.0];
    expected[3] = [-3.0, 4.0];
    expected[6] = [15.0, 0.0];
    expected[9] = [15.0, 0.0];
    expected[10] = [27.0, 14.0];
    expected[13] = [55.0, 0.0];
    let (alpha, beta) = (2.0, 0.5);
    let run = |op: HerkEx, c, c_type| {
        let status = unsafe {
            op(
                h,
                LO,
                rocblas_operation_conjugate_transpose,
                2,
                1,
                &alpha,
                a,
                rocblas_datatype_f32_c,
                1,
                2,
                6,
                &beta,
                c,
                c_type,
                9,
                3,
                -7,
                rocblas_datatype_f64_c,
                2,
            )
        };
        assert_eq!(status, 0);
    };
    let c = upload(&initial);
    run(herk_ex_z, c, rocblas_datatype_f64_c);
    assert_eq!(download::<[f64; 2]>(c, initial.len()), expected);
    let c = upload(&initial.map(|pair| pair.map(|x| x as f32)));
    run(herk_ex_c, c, rocblas_datatype_f32_c);
    assert_eq!(download::<[f32; 2]>(c, initial.len()), expected.map(|pair| pair.map(|x| x as f32)));
    free(a);
    destroy(h);
}

#[test]
fn symm_syr2k_herk_her2k() {
    if !context() {
        return;
    }
    let h = handle(false);
    let (n, k, ld) = (45usize, 30usize, 50usize);
    let (alpha, beta) = (0.5, 2.0);
    // symm left: C = alpha A B + beta C, A symmetric from its upper triangle.
    let a = data(ld * n, 21);
    let b = data(ld * n, 22);
    let c0 = data(ld * n, 23);
    let sym = |i: usize, j: usize| if i <= j { a[i + j * ld] } else { a[j + i * ld] };
    let mut want = c0.clone();
    for j in 0..n {
        for i in 0..n {
            want[i + j * ld] = alpha * (0..n).map(|l| sym(i, l) * b[l + j * ld]).sum::<f64>() + beta * c0[i + j * ld];
        }
    }
    let (pa, pb, pc) = (upload(&a), upload(&b), upload(&c0));
    let st = unsafe {
        symm(
            h, LEFT, UP, n as i32, n as i32, &alpha, pa, 0, ld as i32, 0, pb, 0, ld as i32, 0, &beta, pc, 0, ld as i32,
            0, 1,
        )
    };
    assert_eq!(st, 0);
    close(&download(pc, ld * n), &want, 1e-12, "symm");
    // syr2k lower, trans N: C = alpha (A B^T + B A^T) + beta C on the lower triangle; the upper one untouched.
    let pc = upload(&c0);
    let st = unsafe {
        syr2k(
            h, LO, N, n as i32, k as i32, &alpha, pa, 0, ld as i32, 0, pb, 0, ld as i32, 0, &beta, pc, 0, ld as i32, 0,
            1,
        )
    };
    assert_eq!(st, 0);
    let mut want = c0.clone();
    for j in 0..n {
        for i in j..n {
            let s: f64 = (0..k).map(|l| a[i + l * ld] * b[j + l * ld] + b[i + l * ld] * a[j + l * ld]).sum();
            want[i + j * ld] = alpha * s + beta * c0[i + j * ld];
        }
    }
    close(&download(pc, ld * n), &want, 1e-12, "syr2k");
    free(pa);
    free(pb);
    // herk and her2k of complex A (n x k, trans N), upper.
    let z = |v: &[f64]| v.chunks(2).map(|p| C64 { re: p[0], im: p[1] }).collect::<Vec<C64>>();
    let za = z(&data(2 * ld * k, 31));
    let zb = z(&data(2 * ld * k, 32));
    let zc = z(&data(2 * ld * n, 33));
    let mul = |x: C64, y: C64| C64 { re: x.re * y.re - x.im * y.im, im: x.re * y.im + x.im * y.re };
    let conj = |x: C64| C64 { re: x.re, im: -x.im };
    let add = |x: C64, y: C64| C64 { re: x.re + y.re, im: x.im + y.im };
    let flat = |v: &[C64]| v.iter().flat_map(|c| [c.re, c.im]).collect::<Vec<f64>>();
    let (pa, pb, pc) = (upload(&za), upload(&zb), upload(&zc));
    let st = unsafe { herk(h, UP, N, n as i32, k as i32, &alpha, pa, 0, ld as i32, 0, &beta, pc, 0, ld as i32, 0, 1) };
    assert_eq!(st, 0);
    let mut want = zc.clone();
    for j in 0..n {
        for i in 0..=j {
            let mut s = C64::default();
            for l in 0..k {
                s = add(s, mul(za[i + l * ld], conj(za[j + l * ld])));
            }
            let mut v = add(
                C64 { re: alpha * s.re, im: alpha * s.im },
                C64 { re: beta * zc[i + j * ld].re, im: beta * zc[i + j * ld].im },
            );
            if i == j {
                v.im = 0.0;
            }
            want[i + j * ld] = v;
        }
    }
    close(&flat(&download::<C64>(pc, ld * n)), &flat(&want), 1e-12, "herk");
    let pc = upload(&zc);
    let zalpha = C64 { re: 0.5, im: -0.25 };
    let st = unsafe {
        her2k(
            h, UP, N, n as i32, k as i32, &zalpha, pa, 0, ld as i32, 0, pb, 0, ld as i32, 0, &beta, pc, 0, ld as i32,
            0, 1,
        )
    };
    assert_eq!(st, 0);
    let mut want = zc.clone();
    for j in 0..n {
        for i in 0..=j {
            let mut s = C64::default();
            for l in 0..k {
                s = add(s, mul(zalpha, mul(za[i + l * ld], conj(zb[j + l * ld]))));
                s = add(s, mul(conj(zalpha), mul(zb[i + l * ld], conj(za[j + l * ld]))));
            }
            let mut v = add(s, C64 { re: beta * zc[i + j * ld].re, im: beta * zc[i + j * ld].im });
            if i == j {
                v.im = 0.0;
            }
            want[i + j * ld] = v;
        }
    }
    close(&flat(&download::<C64>(pc, ld * n)), &flat(&want), 1e-12, "her2k");
    free(pa);
    free(pb);
    destroy(h);
}

#[test]
fn level2() {
    if !context() {
        return;
    }
    let h = handle(false);
    let (m, n, lda, batch) = (300usize, 70usize, 310usize, 2usize);
    let sa = lda * n;
    let a = data(sa * batch, 41);
    let x = data(2 * m * batch, 42);
    let y0 = data(3 * m * batch, 43);
    let (alpha, beta) = (1.25, -0.5);
    for trans in [N, T] {
        let (len_x, len_y) = if trans == N { (n, m) } else { (m, n) };
        // x with increment 2, y with increment -3 (starting at its last element).
        let mut want = y0.clone();
        for b in 0..batch {
            for i in 0..len_y {
                let s: f64 = (0..len_x).map(|l| at(&a[b * sa..], lda, trans, i, l) * x[b * 2 * m + 2 * l]).sum();
                let yi = b * 3 * m + 3 * (len_y - 1 - i);
                want[yi] = alpha * s + beta * y0[yi];
            }
        }
        let (pa, px, py) = (upload(&a), upload(&x), upload(&y0));
        let st = unsafe {
            gemv(
                h,
                trans,
                m as i32,
                n as i32,
                &alpha,
                0,
                pa,
                0,
                lda as i32,
                sa as S,
                px,
                0,
                2,
                2 * m as S,
                &beta,
                0,
                py,
                0,
                -3,
                3 * m as S,
                batch as i32,
                std::ptr::null_mut(),
            )
        };
        assert_eq!(st, 0);
        close(&download(py, y0.len()), &want, 1e-12, &format!("gemv {trans}"));
        free(pa);
        free(px);
    }
    // ger: A += alpha x y^T.
    let (pa, px, py) = (upload(&a), upload(&x), upload(&y0));
    let st = unsafe {
        ger(
            h,
            m as i32,
            n as i32,
            &alpha,
            0,
            px,
            0,
            2,
            2 * m as S,
            py,
            0,
            3,
            3 * m as S,
            pa,
            0,
            lda as i32,
            sa as S,
            batch as i32,
        )
    };
    assert_eq!(st, 0);
    let mut want = a.clone();
    for b in 0..batch {
        for j in 0..n {
            for i in 0..m {
                want[b * sa + i + j * lda] += alpha * x[b * 2 * m + 2 * i] * y0[b * 3 * m + 3 * j];
            }
        }
    }
    close(&download(pa, a.len()), &want, 1e-12, "ger");
    free(px);
    free(py);
    // trsv: op(A) x = b, solved in place.
    for (uplo, trans) in [(UP, N), (LO, T), (LO, N), (UP, T)] {
        let k = 90usize;
        let a = triangle(k, k, 44);
        let b = data(k, 45);
        let (pa, pb) = (upload(&a), upload(&b));
        let st = unsafe {
            trsv(h, uplo, trans, NONUNIT, k as i32, pa, 0, k as i32, 0, pb, 0, 1, 0, 1, std::ptr::null_mut())
        };
        assert_eq!(st, 0);
        let xs: Vec<f64> = download(pb, k);
        let back: Vec<f64> =
            (0..k).map(|i| (0..k).map(|l| tri_at(&a, k, uplo, trans, NONUNIT, i, l) * xs[l]).sum()).collect();
        close(&back, &b, 1e-10, &format!("trsv {uplo} {trans}"));
        free(pa);
    }
    destroy(h);
}

#[test]
fn level1() {
    if !context() {
        return;
    }
    for device_mode in [false, true] {
        let h = handle(device_mode);
        let (n, batch) = (5000usize, 3usize);
        let x = data(n * batch, 51);
        let y = data(n * batch, 52);
        // axpy, with a per-batch device alpha in device mode.
        let alphas = [0.5, -1.5, 2.0];
        let (px, py) = (upload(&x), upload(&y));
        let pal = upload(&alphas);
        let (al, sal) = if device_mode { (pal as *const f64, 1) } else { (&alphas[0] as *const f64, 0) };
        let st = unsafe { axpy(h, n as i32, al, sal, px, 0, 1, n as S, py, 0, 1, n as S, batch as i32) };
        assert_eq!(st, 0);
        let want: Vec<f64> =
            (0..n * batch).map(|i| y[i] + if device_mode { alphas[i / n] } else { alphas[0] } * x[i]).collect();
        close(&download(py, y.len()), &want, 1e-14, "axpy");
        free(pal);
        // dot into rocBLAS's workspace: sizeof(T) * (blocks + 1) * batch, blocks = (n - 1) / 512 + 1.
        let py = upload(&y);
        let ws = upload(&vec![0f64; ((n - 1) / 512 + 2) * batch]);
        let want: Vec<f64> = (0..batch).map(|b| (0..n).map(|i| x[b * n + i] * y[b * n + i]).sum()).collect();
        let got = if device_mode {
            let pr = upload(&[0f64; 3]);
            assert_eq!(unsafe { dot(h, n as i32, px, 0, 1, n as S, py, 0, 1, n as S, 3, pr as *mut f64, ws) }, 0);
            download(pr, 3)
        } else {
            let mut r = [0f64; 3];
            assert_eq!(unsafe { dot(h, n as i32, px, 0, 1, n as S, py, 0, 1, n as S, 3, r.as_mut_ptr(), ws) }, 0);
            r.to_vec()
        };
        close(&got, &want, 1e-12, "dot");
        free(ws);
        // iamax into rocBLAS's workspace: rocblas_index_value_t<double> (16 bytes) * (blocks + 1) * batch, blocks =
        // (n - 1) / 1024 + 1.
        let ws = upload(&vec![0u8; 16 * ((n - 1) / 1024 + 2) * batch]);
        let want: Vec<i32> = (0..batch)
            .map(|b| {
                let s = &x[b * n..(b + 1) * n];
                let mut best = 0;
                for i in 1..n {
                    if s[i].abs() > s[best].abs() {
                        best = i;
                    }
                }
                best as i32 + 1
            })
            .collect();
        let got = if device_mode {
            let pr = upload(&[0i32; 3]);
            assert_eq!(unsafe { iamax(h, n as i32, px, 0, 1, n as S, 3, pr as *mut i32, ws) }, 0);
            download(pr, 3)
        } else {
            let mut r = [0i32; 3];
            assert_eq!(unsafe { iamax(h, n as i32, px, 0, 1, n as S, 3, r.as_mut_ptr(), ws) }, 0);
            r.to_vec()
        };
        assert_eq!(got, want, "iamax");
        free(ws);
        free(px);
        free(py);
        // zdscal: complex x scaled by a real alpha.
        let pz = upload(&x);
        let a = 0.25;
        let (al, fa) = scalar(device_mode, &a);
        assert_eq!(unsafe { zdscal(h, (n / 2) as i32, al, 0, pz, 0, 1, 0, 1) }, 0);
        let want: Vec<f64> = x.iter().enumerate().map(|(i, v)| if i < n { v * a } else { *v }).collect();
        close(&download(pz, x.len()), &want, 0.0, "zdscal");
        fa.into_iter().for_each(free);
        destroy(h);
    }
}

#[test]
fn trtri_rotg_numerics_workspace_data() {
    if !context() {
        return;
    }
    let h = handle(false);
    // trtri: A^-1 of an upper triangle; A invA = I on the triangle.
    for n in [20usize, 100] {
        let a = triangle(n, n, 61);
        let (pa, pi) = (upload(&a), upload(&vec![0f64; n * n]));
        let st = unsafe {
            trtri(h, UP, NONUNIT, n as i32, pa, 0, n as i32, 0, 0, pi, 0, n as i32, 0, 0, 1, 1, std::ptr::null_mut())
        };
        assert_eq!(st, 0);
        let inv: Vec<f64> = download(pi, n * n);
        let mut prod = vec![0.0; n * n];
        let mut eye = vec![0.0; n * n];
        for j in 0..n {
            eye[j + j * n] = 1.0;
            for i in 0..=j {
                prod[i + j * n] = (i..=j).map(|l| a[i + l * n] * inv[l + j * n]).sum();
            }
        }
        close(&prod, &eye, 1e-12, "trtri");
        free(pa);
    }
    // rotg in host pointer mode: computed on the host, as rocBLAS's rocblas_rotg_calc.
    let (mut a, mut b, mut c, mut s) = (3.0, 4.0, 0.0, 0.0);
    assert_eq!(unsafe { rotg(h, &mut a, 0, 0, &mut b, 0, 0, &mut c, 0, 0, &mut s, 0, 0, 1) }, 0);
    close(&[a, b, c, s], &[5.0, 1.0 / 0.6, 0.6, 0.8], 1e-15, "rotg");
    // The numerics check: a NaN fails in the fail mode, a finite vector passes.
    let px = upload(&[1.0, f64::NAN, 2.0]);
    let fail = rocblas_check_numerics_mode_::rocblas_check_numerics_mode_fail as i32;
    let st = unsafe { numerics_vector(c"test".as_ptr().cast(), h, 3, px, 0, 1, 0, 1, fail, true) };
    assert_eq!(st, rocblas_status_::rocblas_status_check_numerics_fail);
    let st = unsafe { numerics_vector(c"test".as_ptr().cast(), h, 1, px, 0, 1, 0, 1, fail, true) };
    assert_eq!(st, 0);
    free(px);
    // trsm's workspace: rocBLAS's sizes (rocblas_trsm_kernels.hpp). n 1 on the left: trsv's batch_count ints.
    let mut w = [0usize; 5];
    let size = |side, m, n, w: &mut [usize; 5]| unsafe {
        let [a, b, c, d, e] = w;
        trsm_workspace_size(side, N, m, n, 1, 0, a, b, c, d, e)
    };
    assert_eq!((size(LEFT, 1000, 1, &mut w), w), (0, [4, 0, 0, 0, 0]));
    // Small problems take no memory (rocblas_status_continue).
    assert_eq!((size(LEFT, 20, 100, &mut w), w), (rocblas_status_::rocblas_status_continue, [0; 5]));
    // k 1000 (not a multiple of 128): invA BLOCK k elements; x m n elements (larger than trtri's
    // (k / BLOCK) (BLOCK / 2)^2 elements).
    if size(LEFT, 1000, 100, &mut w) == 0 {
        assert_eq!(w, [1000 * 100 * 8, 0, 128 * 1000 * 8, 0, 1000 * 100 * 8]);
    } else {
        assert_eq!(w, [0; 5], "the substitution method takes no memory");
    }
    destroy(h);
}
