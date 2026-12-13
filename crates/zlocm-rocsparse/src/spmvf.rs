//! SpMV of COO, COO AoS, ELL, BSR and sliced ELL matrices (`spmv`'s formats other than CSR and CSC): rocSPARSE
//! 7.2.4's coomv (level2/rocsparse_coomv_impl.cpp), coomv_aos (rocsparse_coomv_aos_impl.cpp), ellmv
//! (rocsparse_ellmv_impl.cpp), bsrmv (rocsparse_bsrmv_impl.cpp, rocsparse_bsrxmv_spzl_*.cpp) and sellmv
//! (rocsparse_sellmv_impl.cpp) with their analyses, their checks, launch heuristics and kernels (`cu/spmvf.cu`).
//!
//! BSR with blocks of 1 and sliced ELL with slices of 1 row run rocSPARSE's csrmv (`crate::csrmv`: rowsplit,
//! adaptive after a BSR analysis).

use crate::core::*;
use crate::descr::*;
use crate::generic::*;
use crate::kernels;
use crate::rsp;
use crate::spmv::{Kept, Mv, spmv_precision};
use std::ffi::c_void;
use zlocm_kernels::{Shape, args};
use zlocm_rocsparse_sys::rocsparse_datatype_::*;
use zlocm_rocsparse_sys::rocsparse_format_::*;
use zlocm_rocsparse_sys::rocsparse_operation_::*;
use zlocm_rocsparse_sys::rocsparse_spmv_alg_::*;
use zlocm_rocsparse_sys::*;

/// The arguments of `cu/spmvf.cu`'s kernels (its `P`).
#[repr(C)]
#[derive(Clone, Copy)]
struct P {
    val: *const c_void,
    row: *const c_void,
    col: *const c_void,
    x: *const c_void,
    y: *mut c_void,
    red_row: *mut c_void,
    red_val: *mut c_void,
    m: i64,
    n: i64,
    nnz: i64,
    it: i64,
    jt: i64,
    adt: i64,
    xdt: i64,
    base: i64,
    trans: i64,
    dir: i64,
    dim: i64,
    aux: i64,
    alpha: Sc,
    beta: Sc,
}

impl P {
    fn of(mv: &Mv) -> P {
        let a = mv.a;
        P {
            val: a.val,
            row: if a.format == rocsparse_format_coo_aos { a.ind } else { a.row },
            col: a.col,
            x: mv.x.values,
            y: mv.y.values,
            red_row: std::ptr::null_mut(),
            red_val: std::ptr::null_mut(),
            m: a.rows,
            n: a.cols,
            nnz: a.nnz,
            it: a.row_type as i64,
            jt: a.col_type as i64,
            adt: a.data_type as i64,
            xdt: mv.x.data_type as i64,
            base: a.base as i64,
            trans: mv.op as i64,
            dir: a.block_dir as i64,
            dim: 0,
            aux: 0,
            alpha: mv.alpha,
            beta: mv.beta,
        }
    }
}

/// Launches `name`'s instantiation for the compute type with `shape` and arguments `p`, then `extra`.
fn launch(mv: &Mv, name: &str, shape: Shape, p: &P, extra: &[i64]) -> Result {
    let name = rsp::kernel(name, mv.compute)?;
    let mut a: Vec<*const c_void> = vec![(p as *const P).cast()];
    a.extend(extra.iter().map(|e| (e as *const i64).cast::<c_void>()));
    // SAFETY: `p` holds the matrix's and vectors' device pointers and sizes, as the kernel reads them.
    unsafe { mv.h.launch_shape(&kernels::spmvf, &name, shape, &a) }
}

fn grid(blocks: i64, block: u32) -> Shape {
    Shape { grid: (blocks.clamp(1, u32::MAX as i64) as u32, 1, 1), block: (block, 1, 1), shared: 0 }
}

/// Whether a scalar is `want` in the compute type `t`: `Some` in host pointer mode only (rocSPARSE's quick
/// returns read host scalars).
fn host_is(mv: &Mv, s: &Sc, want: f64) -> Result<Option<bool>> {
    if mv.h.device_scalars() {
        return Ok(None);
    }
    let [re, im] = s.host(mv.h)?;
    Ok(Some(match mv.compute {
        rocsparse_datatype_f32_r => re as f32 == want as f32,
        rocsparse_datatype_f32_c => re as f32 == want as f32 && im as f32 == 0.0,
        rocsparse_datatype_f64_c => re == want && im == 0.0,
        rocsparse_datatype_i32_r => re as i32 == want as i32,
        _ => re == want,
    }))
}

/// rocSPARSE's quick return in host pointer mode: alpha == 0 and beta == 1.
fn nothing_to_do(mv: &Mv) -> Result<bool> {
    Ok(host_is(mv, &mv.alpha, 0.0)? == Some(true) && host_is(mv, &mv.beta, 1.0)? == Some(true))
}

/// rocsparse::scale_array(handle, size, beta, y): nothing for a host beta of 1, else y *= beta (0 for a beta of 0).
fn scale(mv: &Mv, size: i64) -> Result {
    if size <= 0 || host_is(mv, &mv.beta, 1.0)? == Some(true) {
        return Ok(());
    }
    let p = P { m: size, ..P::of(mv) };
    launch(mv, "scale", grid((size - 1) / 256 + 1, 256), &p, &[])
}

/// The index types of (row or offset, column) arrays rocSPARSE's tables have: (32, 32), (64, 32) and (64, 64).
fn index_pair(a: &SpMat) -> Result {
    use rocsparse_indextype_::*;
    ensure!(!(a.row_type == rocsparse_indextype_i32 && a.col_type == rocsparse_indextype_i64), INVALID_VALUE);
    Ok(())
}

fn general(a: &SpMat) -> Result {
    ensure!(a.descr.mtype == rocsparse_matrix_type_::rocsparse_matrix_type_general, NOT_IMPLEMENTED);
    Ok(())
}

fn sorted(a: &SpMat) -> Result {
    ensure!(a.descr.storage == rocsparse_storage_mode_::rocsparse_storage_mode_sorted, REQUIRES_SORTED_STORAGE);
    Ok(())
}

/// The analysis of `mv`'s matrix (its preprocess or analysis stage): coomv_analysis (the most entries of a row,
/// for the atomic algorithm), bsrmv_analysis (nothing but for blocks of 1, csrmv's).
pub fn analysis(mv: &Mv) -> Result<Kept> {
    let a = mv.a;
    if a.format == rocsparse_format_coo && mv.alg == rocsparse_spmv_alg_coo_atomic {
        coo_analysis(mv)?;
    }
    if a.format == rocsparse_format_bsr && a.block_dim == 1 {
        index_pair(a)?;
        return crate::csrmv::bsr_analysis(mv);
    }
    Ok(None)
}

/// coomv_analysis_template, atomic algorithm: `descr->max_nnz_per_row` of a general matrix multiplied
/// untransposed (coo2csr and csr_max_nnz_per_row in rocSPARSE, in memory of its own, waiting for the result).
fn coo_analysis(mv: &Mv) -> Result {
    let a = mv.a;
    general(a)?;
    if a.rows == 0 || a.cols == 0 || a.nnz == 0 || mv.op != rocsparse_operation_none {
        return Ok(());
    }
    let h = mv.h;
    let mem = DevMem::zeroed(h.stream, 4 * (a.rows as usize + 1))?;
    let count: *mut i32 = mem.as_ptr();
    // SAFETY: one past the counts.
    let max = unsafe { count.add(a.rows as usize) };
    let p = P::of(mv);
    // SAFETY: `p` holds the matrix's row indices and sizes; `count` m + 1 entries.
    unsafe {
        h.launch(&kernels::spmvf, "coo_count", a.nnz as u64, &args![p, count])?;
        h.launch(&kernels::spmvf, "coo_max", a.rows as u64, &args![a.rows, count, max])?;
    }
    let most = download1(h.stream, max)?;
    a.max_nnz_per_row.set(most as i64);
    Ok(())
}

/// y = alpha op(A) x + beta y.
pub fn compute(mv: &Mv, kept: &Kept) -> Result {
    spmv_precision(mv)?;
    match mv.a.format {
        rocsparse_format_coo => coomv(mv, false),
        rocsparse_format_coo_aos => coomv(mv, true),
        rocsparse_format_ell => ellmv(mv),
        rocsparse_format_sell => sellmv(mv),
        rocsparse_format_bsr => bsrmv(mv, kept),
        _ => Err(NOT_IMPLEMENTED),
    }
}

/// coomv_template and coomv_aos_template: the segmented algorithm (COO's default) or the atomic one (COO AoS's
/// default), a transposed product by atomics in both.
fn coomv(mv: &Mv, aos: bool) -> Result {
    let a = mv.a;
    if aos {
        general(a)?;
    }
    let trans = mv.op != rocsparse_operation_none;
    let ysize = if trans { a.cols } else { a.rows };
    if a.rows == 0 || a.cols == 0 || a.nnz == 0 {
        return scale(mv, ysize);
    }
    if nothing_to_do(mv)? {
        return Ok(());
    }
    let segmented = if aos { mv.alg == rocsparse_spmv_alg_coo } else { mv.alg != rocsparse_spmv_alg_coo_atomic };
    scale(mv, ysize)?;
    let mut p = P::of(mv);
    let nnz = a.nnz;
    let aos_ = aos as i64;
    if trans {
        return launch(mv, "coo_t", grid((nnz - 1) / 1024 + 1, 1024), &p, &[aos_]);
    }
    if !segmented {
        // coomvn_atomic_loops<256, 1>, or <256, 2> after an analysis found rows of more than 2560 entries.
        let loops = if !aos && a.max_nnz_per_row.get() > 10 * 256 { 2 } else { 1 };
        return launch(mv, "coo_loops", grid((nnz - 1) / (256 * loops) + 1, 256), &p, &[aos_, 1, loops]);
    }
    // coomvn_segmented_loops<256> on at most 2 blocks per CU's worth of threads, each carrying its last row to
    // coomvn_segmented_loops_reduce<256> through the handle's buffer.
    let d = rsp::dev();
    let maxblocks = (2 * d.multi_processor_count * d.max_threads_per_block - 1) / 256 + 1;
    let nblocks = maxblocks.min((nnz - 1) / 256 + 1);
    let nloops = (nnz - 1) / (256 * nblocks) + 1;
    let rows_bytes = ((8 * nblocks - 1) / 256 + 1) * 256;
    ensure!(256 + rows_bytes as usize + 16 * nblocks as usize <= SCRATCH, INTERNAL_ERROR);
    let buf: *mut u8 = mv.h.scratch.as_ptr();
    // SAFETY: within the handle's buffer, checked above.
    unsafe {
        p.red_row = buf.add(256).cast();
        p.red_val = buf.add(256 + rows_bytes as usize).cast();
    }
    p.aux = nblocks;
    launch(mv, "coo_loops", grid(nblocks, 256), &p, &[aos_, 0, nloops])?;
    launch(mv, "coo_reduce", grid(1, 256), &p, &[])
}

/// ellmv_template: a row per thread, or atomics for a transposed product.
fn ellmv(mv: &Mv) -> Result {
    let a = mv.a;
    general(a)?;
    sorted(a)?;
    let (m, n, w) = (a.rows, a.cols, a.ell_width);
    ensure!(!((m == 0 || n == 0) && w != 0), INVALID_SIZE);
    let trans = mv.op != rocsparse_operation_none;
    if m == 0 || n == 0 || w == 0 {
        return scale(mv, if trans { n } else { m });
    }
    if nothing_to_do(mv)? {
        return Ok(());
    }
    let p = P { it: a.col_type as i64, dim: w, ..P::of(mv) };
    if !trans {
        return launch(mv, "ell_n", grid((m - 1) / 512 + 1, 512), &p, &[]);
    }
    scale(mv, n)?;
    launch(mv, "ell_t", grid((m - 1) / 1024 + 1, 1024), &p, &[])
}

/// sellmv_template: a slice per block, (slice size, 8) threads up to slices of 128 rows, 256 threads beyond;
/// atomics for a transposed product.
fn sellmv(mv: &Mv) -> Result {
    let a = mv.a;
    index_pair(a)?;
    general(a)?;
    sorted(a)?;
    let (m, n, s) = (a.rows, a.cols, a.sell_slice_size);
    let trans = mv.op != rocsparse_operation_none;
    let ysize = if trans { n } else { m };
    if m == 0 || n == 0 || a.nnz == 0 {
        return scale(mv, ysize);
    }
    if host_is(mv, &mv.alpha, 0.0)? == Some(true) {
        return scale(mv, ysize);
    }
    if s == 1 {
        return crate::csrmv::sell_rowsplit(mv);
    }
    let nslices = (m - 1) / s + 1;
    let bx = (nslices as f64).sqrt() as i64;
    let by = (nslices - 1) / bx + 1;
    let p = P { dim: s, ..P::of(mv) };
    let small = Shape { grid: (bx as u32, by as u32, 1), block: (s as u32, 8, 1), shared: 0 };
    if !trans {
        if s <= 128 {
            let bytes = (s * 8) as u32 * dsize(mv.compute)? as u32;
            return launch(mv, "sell_n", Shape { shared: bytes, ..small }, &p, &[]);
        }
        return launch(mv, "sell_nl", grid(nslices, 256), &p, &[]);
    }
    scale(mv, n)?;
    if s <= 128 { launch(mv, "sell_t", small, &p, &[0]) } else { launch(mv, "sell_t", grid(nslices, 256), &p, &[1]) }
}

/// bsrmv_template: bsrxmvn's kernel for the block dimension (64-lane wavefronts), csrmv's for blocks of 1; only
/// untransposed.
fn bsrmv(mv: &Mv, kept: &Kept) -> Result {
    let a = mv.a;
    index_pair(a)?;
    let (mb, nb, nnzb, d) = (a.rows, a.cols, a.nnz, a.block_dim);
    let trans = mv.op != rocsparse_operation_none;
    if mb == 0 || nb == 0 || nnzb == 0 {
        return scale(mv, if trans { d * nb } else { d * mb });
    }
    if nothing_to_do(mv)? {
        return Ok(());
    }
    ensure!(!trans, NOT_IMPLEMENTED);
    if d == 1 {
        return crate::csrmv::bsr_compute(mv, kept);
    }
    let p = P { dim: d, ..P::of(mv) };
    let floats = mv.compute == rocsparse_datatype_f32_r
        && a.data_type == rocsparse_datatype_f32_r
        && mv.x.data_type == rocsparse_datatype_f32_r;
    // 32-lane wavefronts take the general kernel for every block dimension.
    let d = if rsp::dev().wavefront_size == 32 { i64::MAX } else { d };
    match d {
        2..=4 => {
            // bsrxmvn_DxD<BLOCKSIZE, WFSIZE> by the blocks per block row.
            let blocks_per_row = nnzb / mb;
            let wf = if blocks_per_row < 8 {
                4
            } else if blocks_per_row < 16 {
                8
            } else if blocks_per_row < 32 {
                16
            } else if blocks_per_row < 64 {
                32
            } else {
                64
            };
            let bs = if d == 3 { 256 } else { 128 };
            let name = ["bsr_2", "bsr_3", "bsr_4"][d as usize - 2];
            let p = P { aux: wf, ..p };
            launch(mv, name, grid((mb - 1) / (bs / wf) + 1, bs as u32), &p, &[])
        }
        5 | 8 if floats => {
            // sbsrxmvn_5x5 (32 x 8 lanes) and sbsrxmvn_8x8 (64 x 4).
            let (bx, by) = if d == 5 { (32, 8) } else { (64, 4) };
            let shape = Shape { grid: (((mb - 1) / by + 1) as u32, 1, 1), block: (bx, by as u32, 1), shared: 0 };
            let p = P { aux: 0, ..p };
            // SAFETY: as `launch`'s.
            unsafe { mv.h.launch_shape(&kernels::spmvf, "bsr_sf", shape, &args![p]) }
        }
        5 => launch(mv, "bsr_sq", grid(mb, 50), &p, &[]),
        8 => launch(mv, "bsr_sq", grid(mb, 128), &p, &[]),
        16 => launch(mv, "bsr_sq", grid(mb, 256), &p, &[]),
        17..=32 => launch(mv, "bsr_sq", grid(mb, (d * d) as u32), &p, &[]),
        _ => {
            // bsrxmvn_general<WFSIZE^2, WFSIZE>.
            let d = a.block_dim;
            let wf = if d <= 8 {
                8
            } else if d <= 16 {
                16
            } else {
                32
            };
            let p = P { aux: wf, ..p };
            launch(mv, "bsr_gen", grid(mb, (wf * wf) as u32), &p, &[])
        }
    }
}
