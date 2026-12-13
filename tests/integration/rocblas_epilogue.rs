//! rocBLAS's half GEMMs with Tensile's epilogue, bit for bit against the CPU: products of small integers (sums exact
//! in single precision), then alpha and beta applied as Tensile's gfx950 kernels do (half compute: the sum rounded
//! to half, times alpha in half, plus beta C in half; single compute: alpha times the sum in single, beta C fused
//! into it, rounded to half). Half compute sums in half, as gfx950's HB kernels (`v_pk_fma_f16`, one fused
//! multiply-add per k in k order): fractional inputs whose sums round show it. hgemm and gemm_ex (strided-batched, separate D, host and device scalars, a product
//! larger than the sums' workspace). Each test returns early, passing, without a CUDA device or cuBLAS.
#![allow(clippy::too_many_arguments)]

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/num.rs"]
mod num;

use cuda::{context, download, free, upload};
use num::{from_f16, half};
use std::ffi::c_void;
use zlocm_cuda::{CUDA_SUCCESS, driver};
use zlocm_rocblas_sys::rocblas_datatype_::*;

/// `x` rounded to the nearest half (ties to even), as bits.
fn rn16(x: f64) -> u16 {
    if x == 0.0 || x.is_nan() {
        return half(x as f32);
    }
    let a = x.abs();
    if a >= 65520.0 {
        return half(x.signum() as f32 * f32::INFINITY);
    }
    let e = a.log2().floor() as i32;
    let quantum = 2f64.powi(e.max(-14) - 10);
    let r = (a / quantum).round_ties_even() * quantum;
    if r < 2f64.powi(-14) {
        // Subnormal (or zero): the count of 2^-24.
        return u16::from(x < 0.0) << 15 | (r * 2f64.powi(24)) as u16;
    }
    half((r * x.signum()) as f32)
}

fn h(v: u16) -> f64 {
    f64::from(from_f16(v))
}

/// Small integers as halves.
fn ints(n: usize, seed: u64) -> Vec<u16> {
    let mut s = seed | 1;
    (0..n)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            half((s % 7) as f32 - 3.0)
        })
        .collect()
}

/// Halves in [-4, 4) on a grid of 1/256.
fn grid(n: usize, seed: u64) -> Vec<u16> {
    ints(n, seed).iter().zip(ints(n, seed + 7)).map(|(&a, b)| half((h(a) + h(b) / 4.0) as f32 / 1.5)).collect()
}

fn handle(device: bool) -> zlocm_rocblas_sys::rocblas_handle {
    let mut hd = std::ptr::null_mut();
    assert_eq!(unsafe { zlocm_rocblas::rocblas_create_handle(&mut hd) }, 0);
    assert_eq!(unsafe { zlocm_rocblas::rocblas_set_pointer_mode(hd, u32::from(device)) }, 0);
    hd
}

/// Where the product runs: the handle's memory lent (cuBLAS's sums), a caller's workspace too small for the sums, or
/// a stream capture before the handle's memory is allocated (both on zlocm's tensor-core kernel).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Lent,
    SmallWorkspace,
    Captured,
}

/// A problem: sizes, batches, A transposed, bfloat16 inputs (single compute only), scalars; `fine` takes A and B
/// from a grid of 1/256 (sums that round in half) instead of small integers.
#[derive(Clone, Copy, Debug)]
struct Case {
    fine: bool,
    hpa: bool,
    bf: bool,
    ta: bool,
    m: usize,
    n: usize,
    k: usize,
    batch: usize,
    alpha: f32,
    beta: f32,
}

/// The value of 16-bit `v` (half, or bfloat16 when `bf`).
fn val(v: u16, bf: bool) -> f64 {
    if bf { f64::from(num::from_bf16(v)) } else { h(v) }
}

/// The expected D of one batch: column-major A (m x k, or k x m transposed), B (k x n), C (m x n).
fn expect(t: &Case, alpha: u16, a: &[u16], b: &[u16], beta: u16, c: &[u16]) -> Vec<u16> {
    let (m, k) = (t.m, t.k);
    let (al, be) = (h(alpha), h(beta));
    (0..m * t.n)
        .map(|i| {
            let (r, col) = (i % m, i / m);
            let x = |p: usize| val(if t.ta { a[p + r * k] } else { a[r + p * m] }, t.bf);
            let y = |p: usize| val(b[p + col * k], t.bf);
            if !t.hpa {
                // Half sums: each product added in k order and rounded once (the product of halves and its sum
                // with a half are exact in double).
                let acc = (0..k).fold(0u16, |s, p| rn16(h(s) + x(p) * y(p)));
                let x = rn16(al * h(acc));
                return if be != 0.0 { rn16(h(x) + h(rn16(be * h(c[i])))) } else { x };
            }
            let acc = (0..k).fold(0.0, |s, p| s + x(p) * y(p));
            let x = f64::from((al as f32) * (acc as f32));
            let y = if be != 0.0 { f64::from((be * val(c[i], t.bf) + x) as f32) } else { x };
            if t.bf { num::bf16(y as f32) } else { rn16(y) }
        })
        .collect()
}

/// Small integers (exact in either 16-bit type) as `bf` says.
fn ints16(n: usize, seed: u64, bf: bool) -> Vec<u16> {
    ints(n, seed).into_iter().map(|v| if bf { num::bf16(from_f16(v)) } else { v }).collect()
}

/// One case at a time: a capture fails against another thread's synchronous copies and context synchronizations.
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn case(device: bool, mode: Mode, t: Case) {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let Case { hpa, bf, ta, m, n, k, batch, .. } = t;
    let hd = handle(device);
    let d = driver().unwrap();
    let small = upload(&[0u8; 256]);
    if mode == Mode::SmallWorkspace {
        assert_eq!(unsafe { zlocm_rocblas::rocblas_set_workspace(hd, small as *mut c_void, 256) }, 0);
    }
    let mut stream = std::ptr::null_mut();
    if mode == Mode::Captured {
        assert_eq!(unsafe { (d.cuStreamCreate)(&mut stream, 1) }, CUDA_SUCCESS);
        assert_eq!(unsafe { zlocm_rocblas::rocblas_set_stream(hd, stream.cast()) }, 0);
    }
    // Alpha and beta exact in half (they are given in half for half compute, in single for single compute).
    let (alpha, beta) = (rn16(f64::from(t.alpha)), rn16(f64::from(t.beta)));
    let (a, b) = if t.fine {
        (grid(m * k * batch, 1), grid(k * n * batch, 2))
    } else {
        (ints16(m * k * batch, 1, bf), ints16(k * n * batch, 2, bf))
    };
    let c: Vec<u16> = grid(m * n * batch, 3).into_iter().map(|v| if bf { num::bf16(from_f16(v)) } else { v }).collect();
    let (pa, pb, pc, pd) = (upload(&a), upload(&b), upload(&c), upload(&vec![0u16; m * n * batch]));
    let host: Vec<u8> = if hpa {
        [from_f16(alpha).to_ne_bytes(), from_f16(beta).to_ne_bytes()].concat()
    } else {
        [alpha.to_ne_bytes(), beta.to_ne_bytes()].concat()
    };
    let w = if hpa { 4 } else { 2 };
    let dev = upload(&host);
    let (pal, pbe): (*const c_void, *const c_void) =
        if device { (dev as _, (dev + w) as _) } else { (host.as_ptr().cast(), host[w as usize..].as_ptr().cast()) };
    let t16 = if bf { rocblas_datatype_bf16_r } else { rocblas_datatype_f16_r };
    let compute = if hpa { rocblas_datatype_f32_r } else { t16 };
    let (mi, ni, ki) = (m as i32, n as i32, k as i32);
    let lda = if ta { ki } else { mi };
    let (sa, sb, sc) = ((m * k) as i64, (k * n) as i64, (m * n) as i64);
    let opa = if ta { 112 } else { 111 };
    let run = || unsafe {
        zlocm_rocblas::rocblas_gemm_strided_batched_ex(
            hd,
            opa,
            111,
            mi,
            ni,
            ki,
            pal,
            pa as _,
            t16,
            lda,
            sa,
            pb as _,
            t16,
            ki,
            sb,
            pbe,
            pc as _,
            t16,
            mi,
            sc,
            pd as _,
            t16,
            mi,
            sc,
            batch as i32,
            compute,
            0,
            0,
            0,
        )
    };
    if mode == Mode::Captured {
        unsafe {
            assert_eq!((d.cuStreamBeginCapture_v2)(stream, 2), CUDA_SUCCESS);
            let s = run();
            let mut g = std::ptr::null_mut();
            assert_eq!((d.cuStreamEndCapture)(stream, &mut g), CUDA_SUCCESS);
            assert_eq!(s, 0);
            let mut e = std::ptr::null_mut();
            assert_eq!((d.cuGraphInstantiateWithFlags)(&mut e, g, 0), CUDA_SUCCESS);
            assert_eq!((d.cuGraphLaunch)(e, stream), CUDA_SUCCESS);
            assert_eq!((d.cuStreamSynchronize)(stream), CUDA_SUCCESS);
            assert_eq!((d.cuGraphExecDestroy)(e), CUDA_SUCCESS);
            assert_eq!((d.cuGraphDestroy)(g), CUDA_SUCCESS);
        }
    } else {
        assert_eq!(run(), 0);
    }
    assert_eq!(unsafe { (d.cuCtxSynchronize)() }, CUDA_SUCCESS);
    let got: Vec<u16> = download(pd, m * n * batch);
    for bi in 0..batch {
        let r = |v: &[u16], len: usize| v[bi * len..(bi + 1) * len].to_vec();
        let want = expect(&t, alpha, &r(&a, m * k), &r(&b, k * n), beta, &r(&c, m * n));
        let g = &got[bi * m * n..(bi + 1) * m * n];
        if let Some(i) = (0..m * n).find(|&i| g[i] != want[i]) {
            panic!("{t:?} {mode:?} device {device} batch {bi}: element {i}: {:#x} != {:#x}", g[i], want[i]);
        }
    }
    if !hpa && batch == 1 && !ta && mode != Mode::Captured {
        // hgemm in place: the same result.
        let pc2 = upload(&c);
        let s = unsafe {
            zlocm_rocblas::rocblas_hgemm(
                hd,
                111,
                111,
                mi,
                ni,
                ki,
                pal.cast(),
                pa as _,
                mi,
                pb as _,
                ki,
                pbe.cast(),
                pc2 as _,
                mi,
            )
        };
        assert_eq!(s, 0);
        assert_eq!(download::<u16>(pc2, m * n), got[..m * n].to_vec(), "hgemm {mode:?} device {device}");
    }
    // download freed D.
    for p in [pa, pb, pc, dev] {
        free(p);
    }
    assert_eq!(unsafe { zlocm_rocblas::rocblas_destroy_handle(hd) }, 0);
    // The caller's workspace outlives the handle using it.
    free(small);
    if mode == Mode::Captured {
        assert_eq!(unsafe { (d.cuStreamDestroy_v2)(stream) }, CUDA_SUCCESS);
    }
}

const fn c(hpa: bool, bf: bool, ta: bool, m: usize, n: usize, k: usize, batch: usize, alpha: f32, beta: f32) -> Case {
    Case { fine: false, hpa, bf, ta, m, n, k, batch, alpha, beta }
}

/// Partial tiles, K over several slices, transposed A, beta 0, bfloat16.
const CASES: [Case; 6] = [
    c(false, false, false, 37, 29, 50, 3, 0.3, -0.7),
    c(false, false, true, 33, 17, 9, 1, 1.25, 0.0),
    c(true, false, false, 37, 29, 50, 3, 0.3, -0.7),
    c(true, false, true, 64, 40, 16, 1, -2.5, 0.0),
    c(true, true, false, 130, 70, 100, 2, 0.75, 0.5),
    c(true, true, true, 20, 260, 33, 1, -1.5, 2.0),
];

#[test]
fn epilogue_on_lent_memory() {
    if !context() {
        return;
    }
    for device in [false, true] {
        for t in CASES {
            case(device, Mode::Lent, t);
        }
    }
}

#[test]
fn epilogue_in_registers_with_a_small_workspace() {
    if !context() {
        return;
    }
    for device in [false, true] {
        for t in CASES {
            case(device, Mode::SmallWorkspace, t);
        }
    }
}

#[test]
fn epilogue_in_registers_in_a_capture() {
    if !context() {
        return;
    }
    for t in CASES {
        case(true, Mode::Captured, t);
    }
}

#[test]
fn sums_larger_than_the_workspace() {
    if !context() {
        return;
    }
    // 3000 x 3000 single sums (36 MB): column panels; two of 2100 x 2100 (17.6 MB each): a batch at a time.
    case(false, Mode::Lent, c(true, false, false, 3000, 3000, 6, 1, 0.5, 0.25));
    case(true, Mode::Lent, c(false, false, false, 2100, 2100, 6, 2, 0.75, -1.0));
}

/// Half compute sums in half, in k order, as gfx950's HB kernels: bit for bit against the CPU's sequential half
/// sums, and not the single-precision sum rounded once, on fractional inputs (partial tiles, k over several slices,
/// both transposes of A, a batch, and hgemm in place).
#[test]
fn half_compute_sums_in_half_in_k_order() {
    if !context() {
        return;
    }
    for t in [
        Case { fine: true, ..c(false, false, false, 70, 45, 300, 2, 0.75, -0.5) },
        Case { fine: true, ..c(false, false, true, 33, 66, 129, 1, 1.0, 0.0) },
    ] {
        for device in [false, true] {
            case(device, Mode::Lent, t);
        }
    }
    // The inputs are such that half sums differ from one rounding of the exact sum.
    let (m, k) = (70, 300);
    let (a, b) = (grid(m * k, 1), grid(k, 2));
    let differ = (0..m).filter(|&r| {
        let x = |p: usize| h(a[r + p * m]) * h(b[p]);
        (0..k).fold(0u16, |s, p| rn16(h(s) + x(p))) != rn16((0..k).map(x).sum())
    });
    assert!(differ.count() > m / 2);
}
