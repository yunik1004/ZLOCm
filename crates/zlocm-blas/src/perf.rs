//! hipBLASLt's benchmark-client performance values (`hipblasltGet*Granularity`, `hipblasltGetCUs`, ...): with
//! `HIPBLASLT_BENCH_PERF` or `HIPBLASLT_BENCH_PERF_ALL` set, each `hipblasLtMatmul` records TensileLite's
//! granularities and static performance model of its problem (`ContractionSolution::computeGranularities` and
//! `staticPerformanceModel`, as hipBLASLt's `runContractionProblem` does), for the macro tile and split-K of the
//! cuBLASLt algorithm that runs it and the compute units the process's HIP reports. Zero until then, as hipBLASLt's.

use crate::hipblaslt::{hipblasLtMatmulDescGetAttribute, hipblasLtMatrixLayoutGetAttribute};
use crate::nv::{self as lt};
use std::ffi::c_int;
use std::sync::Mutex;
use zlocm_blas_sys::hipblasLtMatmulDescAttributes_t::HIPBLASLT_MATMUL_DESC_TRANSA;
use zlocm_blas_sys::hipblasLtMatrixLayoutAttribute_t::*;
use zlocm_blas_sys::hipblasOperation_t::HIPBLAS_OP_N;
use zlocm_blas_sys::hipblasStatus_t::HIPBLAS_STATUS_SUCCESS;
use zlocm_blas_sys::{hipblasLtHandle_t, hipblasLtMatmulAlgo_t, hipblasLtMatmulDesc_t, hipblasLtMatrixLayout_t};

/// The values the getters return.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Perf {
    pub total_granularity: f64,
    pub tiles_per_cu: f64,
    pub tile0_granularity: f64,
    pub tile1_granularity: f64,
    pub cu_granularity: f64,
    pub wave_granularity: f64,
    pub cus: c_int,
    pub mem_write_bytes_d: usize,
    pub mem_read_bytes: usize,
}

/// The last problem's values (hipBLASLt's `hipblasltClientPerformanceArgs`).
pub static PERF: Mutex<Perf> = Mutex::new(Perf {
    total_granularity: 0.0,
    tiles_per_cu: 0.0,
    tile0_granularity: 0.0,
    tile1_granularity: 0.0,
    cu_granularity: 0.0,
    wave_granularity: 0.0,
    cus: 0,
    mem_write_bytes_d: 0,
    mem_read_bytes: 0,
});

/// The recorded values.
pub fn perf() -> Perf {
    *PERF.lock().unwrap_or_else(|e| e.into_inner())
}

/// A problem: D is `m x n` (times `batch`), the sum runs over `k`; the bytes of an element of A, B, C and D.
#[derive(Clone, Copy, Debug)]
pub struct Problem {
    pub m: f64,
    pub n: f64,
    pub k: f64,
    pub batch: f64,
    pub bytes: [f64; 4],
}

/// TensileLite's `computeGranularity`: the share of the last of `x` units that is used.
fn granularity(x: f64) -> f64 {
    x / x.ceil()
}

/// gfx950's wavefront size and SIMDs per compute unit (TensileLite's `AMDGPU::wavefrontSize`, `simdPerCu`), and the
/// workgroup of hipBLASLt's matrix-instruction kernels (TensileLite's default `WorkGroup: [16, 16, 1]`): cuBLASLt
/// does not say how many threads its kernel's blocks have.
const WAVEFRONT: f64 = 64.0;
const SIMDS_PER_CU: f64 = 4.0;
const WORKGROUP: f64 = 256.0;

/// TensileLite's model of `p` on `cus` compute units with macro tile `mt0 x mt1` and split-K `gsu` (local split-U
/// 1; `ContractionSolution::computeGranularities`). hipBLASLt's kernels read C (`UseBeta`).
pub fn model(p: &Problem, (mt0, mt1): (f64, f64), gsu: f64, cus: f64) -> Perf {
    let (tiles0, tiles1) = (p.m / mt0, p.n / mt1);
    let tiles_per_cu = p.batch * tiles0.ceil() * tiles1.ceil() / (cus / gsu);
    // The waves of the tiles a CU runs at once against its SIMDs, at most 1.
    let wave = ((tiles_per_cu + 1.0).floor() * WORKGROUP / WAVEFRONT / SIMDS_PER_CU).min(1.0);
    let (tile0, tile1, cu) = (granularity(tiles0), granularity(tiles1), granularity(tiles_per_cu));
    let [a, b, c, d] = p.bytes;
    let mnb = p.batch * p.m * p.n;
    // With split-K, D is cleared or updated atomically (three accesses each: read, modify, write).
    let (beta_reads, d_writes) = if gsu == 1.0 { (1.0, 1.0) } else { (0.0, 3.0) };
    let read = mnb * p.k / mt1 * a + mnb * p.k / mt0 * b + mnb * beta_reads * c;
    Perf {
        total_granularity: tile0 * tile1 * cu * wave,
        tiles_per_cu,
        tile0_granularity: tile0,
        tile1_granularity: tile1,
        cu_granularity: cu,
        wave_granularity: wave,
        cus: cus as c_int,
        mem_write_bytes_d: (mnb * d_writes * d) as usize,
        mem_read_bytes: read as usize,
    }
}

/// Whether hipBLASLt's benchmark client asks for the values.
pub fn enabled() -> bool {
    ["HIPBLASLT_BENCH_PERF", "HIPBLASLT_BENCH_PERF_ALL"].iter().any(|v| std::env::var_os(v).is_some())
}

/// cuBLASLt's macro tiles (`cublasLtMatmulTile_t`, rows x columns of D), from 1 (0 is undefined).
const TILES: &str = "\
8x8 8x16 16x8 8x32 16x16 32x8 8x64 16x32 32x16 64x8 32x32 32x64 64x32 32x128 64x64 128x32 64x128 128x64 64x256 \
    128x128 256x64 64x512 128x256 256x128 512x64 64x96 96x64 96x128 128x160 160x128 192x128 128x192 128x96 32x256 \
    256x32 8x128 8x192 8x256 8x320 8x384 8x448 8x512 8x576 8x640 8x704 8x768 16x64 16x128 16x192 16x256 16x320 \
    16x384 16x448 16x512 16x576 16x640 16x704 16x768 24x64 24x128 24x192 24x256 24x320 24x384 24x448 24x512 24x576 \
    24x640 24x704 24x768 32x192 32x320 32x384 32x448 32x512 32x576 32x640 32x704 32x768 40x64 40x128 40x192 40x256 \
    40x320 40x384 40x448 40x512 40x576 40x640 40x704 40x768 48x64 48x128 48x192 48x256 48x320 48x384 48x448 48x512 \
    48x576 48x640 48x704 48x768 56x64 56x128 56x192 56x256 56x320 56x384 56x448 56x512 56x576 56x640 56x704 56x768 \
    64x192 64x320 64x384 64x448 64x576 64x640 64x704 64x768 72x64 72x128 72x192 72x256 72x320 72x384 72x448 72x512 \
    72x576 72x640 80x64 80x128 80x192 80x256 80x320 80x384 80x448 80x512 80x576 88x64 88x128 88x192 88x256 88x320 \
    88x384 88x448 88x512 96x192 96x256 96x320 96x384 96x448 96x512 104x64 104x128 104x192 104x256 104x320 104x384 \
    104x448 112x64 112x128 112x192 112x256 112x320 112x384 120x64 120x128 120x192 120x256 120x320 120x384 128x320 \
    128x384 136x64 136x128 136x192 136x256 136x320 144x64 144x128 144x192 144x256 144x320 152x64 152x128 152x192 \
    152x256 152x320 160x64 160x192 160x256 168x64 168x128 168x192 168x256 176x64 176x128 176x192 176x256 184x64 \
    184x128 184x192 184x256 192x64 192x192 192x256 200x64 200x128 200x192 208x64 208x128 208x192 216x64 216x128 \
    216x192 224x64 224x128 224x192 232x64 232x128 232x192 240x64 240x128 240x192 248x64 248x128 248x192 256x192 \
    264x64 264x128 272x64 272x128 280x64 280x128 288x64 288x128 296x64 296x128 304x64 304x128 312x64 312x128 320x64 \
    320x128 328x64 328x128 336x64 336x128 344x64 344x128 352x64 352x128 360x64 360x128 368x64 368x128 376x64 \
    376x128 384x64 384x128 392x64 400x64 408x64 416x64 424x64 432x64 440x64 448x64 456x64 464x64 472x64 480x64 \
    488x64 496x64 504x64 520x64 528x64 536x64 544x64 552x64 560x64 568x64 576x64 584x64 592x64 600x64 608x64 616x64 \
    624x64 632x64 640x64 648x64 656x64 664x64 672x64 680x64 688x64 696x64 704x64 712x64 720x64 728x64 736x64 744x64 \
    752x64 760x64 768x64 64x16 64x24 64x40 64x48 64x56 64x72 64x80 64x88 64x104 64x112 64x120 64x136 64x144 64x152 \
    64x160 64x168 64x176 64x184 64x200 64x208 64x216 64x224 64x232 64x240 64x248 64x264 64x272 64x280 64x288 64x296 \
    64x304 64x312 64x328 64x336 64x344 64x352 64x360 64x368 64x376 64x392 64x400 64x408 64x416 64x424 64x432 64x440 \
    64x456 64x464 64x472 64x480 64x488 64x496 64x504 64x520 64x528 64x536 64x544 64x552 64x560 64x568 64x584 64x592 \
    64x600 64x608 64x616 64x624 64x632 64x648 64x656 64x664 64x672 64x680 64x688 64x696 64x712 64x720 64x728 64x736 \
    64x744 64x752 64x760 128x8 128x16 128x24 128x40 128x48 128x56 128x72 128x80 128x88 128x104 128x112 128x120 \
    128x136 128x144 128x152 128x168 128x176 128x184 128x200 128x208 128x216 128x224 128x232 128x240 128x248 128x264 \
    128x272 128x280 128x288 128x296 128x304 128x312 128x328 128x336 128x344 128x352 128x360 128x368 128x376 128x392 \
    128x400 128x408 128x416 128x424 128x432 128x440 128x448 128x456 128x464 128x472 128x480 128x488 128x496 128x504 \
    128x512 192x8 192x16 192x24 192x32 192x40 192x48 192x56 192x72 192x80 192x88 192x96 192x104 192x112 192x120 \
    192x136 192x144 192x152 192x160 192x168 192x176 192x184 192x200 192x208 192x216 192x224 192x232 192x240 192x248 \
    192x264 192x272 192x280 192x288 192x296 192x304 192x312 192x320 192x328 192x336 256x8 256x16 256x24 256x40 \
    256x48 256x56 256x72 256x80 256x88 256x96 256x104 256x112 256x120 256x136 256x144 256x152 256x160 256x168 \
    256x176 256x184 256x200 256x208 256x216 256x224 256x232 256x240 256x248 256x256 320x8 320x16 320x24 320x32 \
    320x40 320x48 320x56 320x72 320x80 320x88 320x96 320x104 320x112 320x120 320x136 320x144 320x152 320x160 \
    320x168 320x176 320x184 320x192 320x200 384x8 384x16 384x24 384x32 384x40 384x48 384x56 384x72 384x80 384x88 \
    384x96 384x104 384x112 384x120 384x136 384x144 384x152 384x160 384x168 448x8 448x16 448x24 448x32 448x40 448x48 \
    448x56 448x72 448x80 448x88 448x96 448x104 448x112 448x120 448x128 448x136 448x144 512x8 512x16 512x24 512x32 \
    512x40 512x48 512x56 512x72 512x80 512x88 512x96 512x104 512x112 512x120 512x128 576x8 576x16 576x24 576x32 \
    576x40 576x48 576x56 576x72 576x80 576x88 576x96 576x104 576x112 640x8 640x16 640x24 640x32 640x40 640x48 \
    640x56 640x72 640x80 640x88 640x96 704x8 704x16 704x24 704x32 704x40 704x48 704x56 704x72 704x80 704x88 768x8 \
    768x16 768x24 768x32 768x40 768x48 768x56 768x72 768x80 256x512 256x1024 512x512 512x1024";

/// The macro tile of cuBLASLt's tile id `id`.
pub fn tile(id: u32) -> Option<(f64, f64)> {
    let (r, c) = TILES.split(' ').nth(id.checked_sub(1)? as usize)?.split_once('x')?;
    Some((r.parse().ok()?, c.parse().ok()?))
}

/// The compute units of the current device as the process's HIP reports them (`hipDeviceAttributeMultiprocessorCount`),
/// None without a HIP loaded.
pub(crate) fn compute_units() -> Option<c_int> {
    // HIP as loaded already, whatever the scope it was loaded in (Python modules load theirs locally).
    let flags = libc_flags::RTLD_NOLOAD | libc_flags::RTLD_LAZY;
    // SAFETY: only finds a library already loaded; its initializers have run.
    let hip = unsafe { libloading::os::unix::Library::open(Some("libamdhip64.so.7"), flags) }.ok()?;
    // SAFETY: HIP's functions of these names and types (hip_runtime_api.h).
    unsafe {
        let get_device = hip.get::<unsafe extern "C" fn(*mut c_int) -> c_int>(b"hipGetDevice\0").ok()?;
        let attribute =
            hip.get::<unsafe extern "C" fn(*mut c_int, c_int, c_int) -> c_int>(b"hipDeviceGetAttribute\0").ok()?;
        let (mut device, mut cus) = (0, 0);
        const MULTIPROCESSOR_COUNT: c_int = 63;
        (get_device(&mut device) == 0 && attribute(&mut cus, MULTIPROCESSOR_COUNT, device) == 0 && cus > 0)
            .then_some(cus)
    }
}

/// `dlopen` flags (glibc's values).
mod libc_flags {
    pub const RTLD_LAZY: i32 = 1;
    pub const RTLD_NOLOAD: i32 = 4;
}

/// A layout attribute of 8 bytes at most, as a u64 (hipBLASLt's value).
fn layout_value(l: hipblasLtMatrixLayout_t, attr: u32, size: usize) -> Option<u64> {
    let (mut v, mut written) = (0u64, 0);
    // SAFETY: a live layout; the attribute fits in the 8 bytes given.
    let s = unsafe { hipblasLtMatrixLayoutGetAttribute(l, attr, (&raw mut v).cast(), size, &mut written) };
    (s == HIPBLAS_STATUS_SUCCESS).then_some(v)
}

/// The problem the descriptor and layouts describe.
fn problem(desc: hipblasLtMatmulDesc_t, [a, b, c, d]: [hipblasLtMatrixLayout_t; 4]) -> Option<Problem> {
    let (mut trans_a, mut written) = (0u32, 0);
    // SAFETY: a live descriptor; the operation is 4 bytes.
    let s = unsafe {
        hipblasLtMatmulDescGetAttribute(desc, HIPBLASLT_MATMUL_DESC_TRANSA, (&raw mut trans_a).cast(), 4, &mut written)
    };
    if s != HIPBLAS_STATUS_SUCCESS {
        return None;
    }
    let dims = |l| {
        Some((layout_value(l, HIPBLASLT_MATRIX_LAYOUT_ROWS, 8)?, layout_value(l, HIPBLASLT_MATRIX_LAYOUT_COLS, 8)?))
    };
    let bytes = |l| Some(elem_size(layout_value(l, HIPBLASLT_MATRIX_LAYOUT_TYPE, 4)? as u32) as f64);
    let ((m, n), (a_rows, a_cols)) = (dims(d)?, dims(a)?);
    let batch = layout_value(d, HIPBLASLT_MATRIX_LAYOUT_BATCH_COUNT, 4)?.max(1);
    let k = if trans_a == HIPBLAS_OP_N { a_cols } else { a_rows };
    let bytes = [bytes(a)?, bytes(b)?, bytes(c)?, bytes(d)?];
    Some(Problem { m: m as f64, n: n as f64, k: k as f64, batch: batch as f64, bytes })
}

/// An algorithm configuration attribute (4 bytes).
fn algo_config(lt: &lt::Lt, algo: &lt::Algo, attr: u32) -> Option<u32> {
    let (mut v, mut written) = (0u32, 0);
    // SAFETY: a cuBLASLt algorithm; the attribute is 4 bytes.
    let s = unsafe { (lt.cublasLtMatmulAlgoConfigGetAttribute)(algo, attr, (&raw mut v).cast(), 4, &mut written) };
    (s == 0).then_some(v)
}

/// The algorithm cuBLASLt picks for the problem with `workspace` bytes, as `cublasLtMatmul` without one does.
fn best(
    lt: &lt::Lt,
    handle: hipblasLtHandle_t,
    desc: hipblasLtMatmulDesc_t,
    [a, b, c, d]: [hipblasLtMatrixLayout_t; 4],
    workspace: usize,
) -> Option<lt::Algo> {
    let mut pref = std::ptr::null_mut();
    // SAFETY: cuBLASLt creates the preference, which is destroyed below.
    if unsafe { (lt.cublasLtMatmulPreferenceCreate)(&mut pref) } != 0 {
        return None;
    }
    let mut found = lt::HeuristicResult::default();
    let mut n = 0;
    // SAFETY: the preference's workspace limit (8 bytes), then a query of one algorithm for the caller's live
    // descriptor and layouts.
    let ok = unsafe {
        const MAX_WORKSPACE_BYTES: u32 = 1;
        (lt.cublasLtMatmulPreferenceSetAttribute)(pref, MAX_WORKSPACE_BYTES, (&raw const workspace).cast(), 8) == 0
            && (lt.cublasLtMatmulAlgoGetHeuristic)(
                handle,
                desc.cast(),
                a.cast(),
                b.cast(),
                c.cast(),
                d.cast(),
                pref,
                1,
                &mut found,
                &mut n,
            ) == 0
    };
    // SAFETY: the preference made above.
    unsafe { (lt.cublasLtMatmulPreferenceDestroy)(pref) };
    (ok && n > 0).then_some(found.algo)
}

/// The values of a matmul about to run `algo` (cuBLASLt's pick with `workspace` bytes when None) on `cus` compute
/// units, if the problem and the algorithm's tile are known.
pub fn measure(
    handle: hipblasLtHandle_t,
    desc: hipblasLtMatmulDesc_t,
    layouts: [hipblasLtMatrixLayout_t; 4],
    algo: Option<&hipblasLtMatmulAlgo_t>,
    workspace: usize,
    cus: c_int,
) -> Option<Perf> {
    let algo = match algo {
        Some(a) => Some(crate::hipblaslt::lt_algo(handle, desc, layouts, a).ok()?),
        None => None,
    };
    measure_lt(handle, desc, layouts, algo, workspace, cus)
}

/// `measure` of a cuBLASLt algorithm.
fn measure_lt(
    handle: hipblasLtHandle_t,
    desc: hipblasLtMatmulDesc_t,
    layouts: [hipblasLtMatrixLayout_t; 4],
    algo: Option<lt::Algo>,
    workspace: usize,
    cus: c_int,
) -> Option<Perf> {
    let lt = lt::lt().ok()?;
    let p = problem(desc, layouts)?;
    let algo = algo.or_else(|| best(lt, handle, desc, layouts, workspace))?;
    const TILE_ID: u32 = 1;
    const SPLITK_NUM: u32 = 2;
    let mt = tile(algo_config(lt, &algo, TILE_ID)?)?;
    let gsu = algo_config(lt, &algo, SPLITK_NUM).unwrap_or(1).max(1);
    Some(model(&p, mt, f64::from(gsu), f64::from(cus)))
}

/// Records `measure`'s values on the compute units HIP reports, if the benchmark client asks for them.
pub fn record(
    handle: hipblasLtHandle_t,
    desc: hipblasLtMatmulDesc_t,
    layouts: [hipblasLtMatrixLayout_t; 4],
    algo: Option<lt::Algo>,
    workspace: usize,
) {
    if !enabled() {
        return;
    }
    if let Some(m) = compute_units().and_then(|cus| measure_lt(handle, desc, layouts, algo, workspace, cus)) {
        *PERF.lock().unwrap_or_else(|e| e.into_inner()) = m;
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-blas/perf.rs"]
mod tests;

/// Bytes of an element of type `t` (0 for the sub-byte types).
fn elem_size(t: u32) -> isize {
    use zlocm_blas_sys::hipDataType::*;
    match t {
        HIP_R_8I | HIP_R_8U | HIP_R_8F_E4M3 | HIP_R_8F_E5M2 | HIP_R_8F_UE8M0 | HIP_R_8F_E4M3_FNUZ
        | HIP_R_8F_E5M2_FNUZ => 1,
        HIP_R_16F | HIP_R_16BF | HIP_R_16I | HIP_R_16U | HIP_C_8I | HIP_C_8U => 2,
        HIP_R_32F | HIP_R_32I | HIP_R_32U | HIP_C_16F | HIP_C_16BF | HIP_C_16I | HIP_C_16U => 4,
        HIP_R_64F | HIP_R_64I | HIP_R_64U | HIP_C_32F | HIP_C_32I | HIP_C_32U => 8,
        HIP_C_64F | HIP_C_64I | HIP_C_64U => 16,
        _ => 0,
    }
}
