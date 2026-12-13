//! SpMV of CSR and CSC matrices: rocSPARSE 7.2.4's csrmv (level2/rocsparse_csrmv_impl.cpp and
//! rocsparse_csrmv_template_{rowsplit,adaptive,lrb,nnzsplit}.cpp) and cscmv (rocsparse_cscmv_impl.cpp, csrmv of
//! the transposed CSR matrix the CSC arrays are), with their analyses, launch shapes and checks, on the kernels of
//! `cu/spmv.cu`.
//!
//! Analyses run when rocSPARSE's do (the preprocess or analysis stage) and allocate what rocSPARSE's keep; the
//! adaptive and LRB analyses copy to the host and wait for the stream as rocSPARSE's do. Products allocate nothing
//! and never wait.

use crate::core::*;
use crate::descr::*;
use crate::generic::{Sc, dsize};
use crate::kernels;
use crate::rsp;
use crate::spmv::{Kept, Mv, spmv_precision};
use std::ffi::c_void;
use std::rc::Rc;
use zlocm_kernels::{Shape, args};
use zlocm_rocsparse_sys::rocsparse_format_::*;
use zlocm_rocsparse_sys::rocsparse_indextype_::*;
use zlocm_rocsparse_sys::rocsparse_matrix_type_::*;
use zlocm_rocsparse_sys::rocsparse_operation_::*;
use zlocm_rocsparse_sys::rocsparse_spmv_alg_::*;
use zlocm_rocsparse_sys::*;

/// `rocsparse::csrmv_alg`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Alg {
    Rowsplit,
    Adaptive,
    Lrb,
    Nnzsplit,
}

/// rocsparse::spmv_alg2csrmv_alg.
fn alg_of(alg: rocsparse_spmv_alg) -> Result<Alg> {
    Ok(match alg {
        rocsparse_spmv_alg_csr_rowsplit => Alg::Rowsplit,
        rocsparse_spmv_alg_default | rocsparse_spmv_alg_csr_adaptive => Alg::Adaptive,
        rocsparse_spmv_alg_csr_lrb => Alg::Lrb,
        rocsparse_spmv_alg_csr_nnzsplit => Alg::Nnzsplit,
        _ => return Err(INVALID_VALUE),
    })
}

/// The CSR matrix csrmv multiplies by (`Csr` of `cu/spmv.cu`): a CSR matrix's arrays, or a CSC matrix's, which are
/// those of its transpose in CSR.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Csr {
    ptr: *const c_void,
    ind: *const c_void,
    val: *const c_void,
    it: i32,
    jt: i32,
    at: i32,
    pad: i32,
    base: i64,
}

/// x and y (`Vec` of `cu/spmv.cu`).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Vec2 {
    x: *const c_void,
    y: *mut c_void,
    xt: i64,
}

/// One csrmv: rocsparse::csrmv_template's arguments.
struct Op<'a> {
    mv: &'a Mv<'a>,
    trans: rocsparse_operation,
    m: i64,
    n: i64,
    nnz: i64,
    force_conj: bool,
    a: Csr,
}

impl<'a> Op<'a> {
    /// The csrmv `mv` is: of its CSR matrix, or of the transpose of its CSC matrix (cscmv_template: `op(A) x` with
    /// A in CSC is `op'(A^T) x` with the operation none for transposes, the conjugation forced for the conjugate
    /// transpose, and transpose for none). Checks the index types csrmv has.
    fn of(mv: &'a Mv<'a>) -> Result<Self> {
        let a = mv.a;
        let csc = a.format == rocsparse_format_csc;
        let (ptr, ind, it, jt) =
            if csc { (a.col, a.row, a.col_type, a.row_type) } else { (a.row, a.col, a.row_type, a.col_type) };
        ensure!(
            matches!(
                (it, jt),
                (rocsparse_indextype_i32, rocsparse_indextype_i32)
                    | (rocsparse_indextype_i64, rocsparse_indextype_i32)
                    | (rocsparse_indextype_i64, rocsparse_indextype_i64)
            ),
            INVALID_VALUE
        );
        let (trans, force_conj, m, n) = if !csc {
            (mv.op, false, a.rows, a.cols)
        } else {
            let t = match mv.op {
                rocsparse_operation_none => rocsparse_operation_transpose,
                rocsparse_operation_transpose | rocsparse_operation_conjugate_transpose => rocsparse_operation_none,
                _ => return Err(INVALID_VALUE),
            };
            (t, mv.op == rocsparse_operation_conjugate_transpose, a.cols, a.rows)
        };
        let csr = Csr {
            ptr,
            ind,
            val: a.val,
            it: it as i32,
            jt: jt as i32,
            at: a.data_type as i32,
            pad: 0,
            base: a.base as i64,
        };
        Ok(Op { mv, trans, m, n, nnz: a.nnz, force_conj, a: csr })
    }

    fn h(&self) -> &Handle {
        self.mv.h
    }

    fn mtype(&self) -> rocsparse_matrix_type {
        self.mv.a.descr.mtype
    }

    fn conj(&self) -> i32 {
        (self.trans == rocsparse_operation_conjugate_transpose || self.force_conj) as i32
    }

    fn v(&self) -> Vec2 {
        Vec2 { x: self.mv.x.values, y: self.mv.y.values, xt: self.mv.x.data_type as i64 }
    }

    fn kernel(&self, name: &str) -> Result<String> {
        rsp::kernel(name, self.mv.compute)
    }

    /// A launch of `name` (instantiated for the compute type when `typed`) on `grid` blocks of `block` threads.
    fn launch(&self, name: &str, typed: bool, grid: u64, block: u32, shared: u32, args: &[*const c_void]) -> Result {
        let name = if typed { self.kernel(name)? } else { name.to_string() };
        let grid = u32::try_from(grid).map_err(|_| INTERNAL_ERROR)?;
        if grid == 0 {
            return Ok(());
        }
        let shape = Shape { grid: (grid, 1, 1), block: (block, 1, 1), shared };
        // SAFETY: `args` are the kernel's parameters, built by the callers from the matrix's and vectors' arrays.
        unsafe { self.h().launch_shape(&kernels::spmv, &name, shape, args) }
    }

    /// rocsparse::scale_array: y[0..len) = beta y (set to zero when beta is; nothing when it is one and on the
    /// host).
    fn scale(&self, len: i64, beta: Sc) -> Result {
        if len <= 0 {
            return Ok(());
        }
        if !self.h().device_scalars() && host_is(self.h(), &beta, self.mv.compute, 1.0)? {
            return Ok(());
        }
        let y = self.mv.y.values;
        self.launch("scale_y", true, (len as u64 - 1) / 256 + 1, 256, 0, &args![len, beta, y])
    }
}

/// Whether host scalar `s`, converted to compute type `t`, equals `v`.
fn host_is(h: &Handle, s: &Sc, t: rocsparse_datatype, v: f64) -> Result<bool> {
    use zlocm_rocsparse_sys::rocsparse_datatype_::*;
    let [re, im] = s.host(h)?;
    Ok(match t {
        rocsparse_datatype_f32_r => re as f32 == v as f32,
        rocsparse_datatype_f32_c => re as f32 == v as f32 && im as f32 == 0.0,
        rocsparse_datatype_f64_c => re == v && im == 0.0,
        rocsparse_datatype_i32_r => re as i32 == v as i32,
        _ => re == v,
    })
}

/// rocSPARSE's `_rocsparse_csrmv_info`: what an analysis of a matrix found, and what it was of.
struct Info {
    trans: rocsparse_operation,
    m: i64,
    n: i64,
    nnz: i64,
    /// The matrix descriptor (rocSPARSE compares the `rocsparse_mat_descr` of the matrix); none for nnzsplit,
    /// whose analysis does not record it.
    descr: Option<*const SpMat>,
    ptr: *const c_void,
    ind: *const c_void,
    kind: Kind,
}

enum Kind {
    /// `adaptive`: the row blocks of ComputeRowBlocks (none for a transposed product, which it does not analyse).
    Adaptive {
        blocks: Option<Blocks>,
        max_rows: i64,
    },
    Lrb(Box<Lrb>),
    Nnzsplit {
        ids: DevMem,
    },
}

struct Blocks {
    size: u64,
    first_row: i64,
    last_row: i64,
    row_blocks: DevMem,
    wg_flags: DevMem,
    wg_ids: DevMem,
}

struct Lrb {
    /// `nRowsBins`: the rows of each bin, on the host.
    counts: [i64; 32],
    _scratch: DevMem,
    rows_bins: DevMem,
    /// The first row of each bin in `rows_bins`.
    n_rows_bins: DevMem,
    size: u32,
    wg_flags: Option<DevMem>,
}

/// The analysis of `mv`'s matrix (its preprocess or analysis stage): rocsparse::csrmv_analysis_template, or
/// cscmv_analysis_template for a CSC matrix.
pub fn analysis(mv: &Mv) -> Result<Kept> {
    analyse(&Op::of(mv)?, alg_of(mv.alg)?)
}

/// csrmv_analysis_template of `op` with `alg`.
fn analyse(op: &Op, alg: Alg) -> Result<Kept> {
    if op.m == 0 || op.n == 0 || op.nnz == 0 {
        return Ok(None);
    }
    let kind = match alg {
        Alg::Rowsplit => return Ok(None),
        Alg::Adaptive => adaptive_analysis(op)?,
        Alg::Lrb => Kind::Lrb(Box::new(lrb_analysis(op)?)),
        Alg::Nnzsplit => nnzsplit_analysis(op)?,
    };
    let descr = (alg != Alg::Nnzsplit).then_some(op.mv.a as *const SpMat);
    let info = Info { trans: op.trans, m: op.m, n: op.n, nnz: op.nnz, descr, ptr: op.a.ptr, ind: op.a.ind, kind };
    Ok(Some(Rc::new(info)))
}

/// y = alpha op(A) x + beta y: rocsparse::csrmv_template (through cscmv_template for a CSC matrix).
pub fn compute(mv: &Mv, kept: &Kept) -> Result {
    spmv_precision(mv)?;
    template(&Op::of(mv)?, alg_of(mv.alg)?, info_of(kept), mv.fallback)
}

fn info_of(kept: &Kept) -> Option<&Info> {
    kept.as_ref().and_then(|k| k.downcast_ref::<Info>())
}

/// bsrmv_analysis_template of a BSR matrix of 1 by 1 blocks (csrmv's adaptive analysis of its block rows; none
/// for unsorted storage).
pub fn bsr_analysis(mv: &Mv) -> Result<Kept> {
    if mv.a.descr.storage != rocsparse_storage_mode_::rocsparse_storage_mode_sorted {
        return Ok(None);
    }
    analyse(&Op::of(mv)?, Alg::Adaptive)
}

/// bsrmv_template's product of 1 by 1 blocks once past its quick returns: csrmv's adaptive kernels after an
/// analysis (bsrmv_adaptive_template_dispatch), rowsplit without one.
pub fn bsr_compute(mv: &Mv, kept: &Kept) -> Result {
    let op = Op::of(mv)?;
    let sorted = mv.a.descr.storage == rocsparse_storage_mode_::rocsparse_storage_mode_sorted;
    match info_of(kept) {
        Some(info) if op.trans == rocsparse_operation_none && sorted => checked(&op, Alg::Adaptive, Some(info)),
        _ => rowsplit(&op),
    }
}

/// sellmv_template with slices of one row: csrmv_template of the slice offsets as row offsets, rowsplit.
pub fn sell_rowsplit(mv: &Mv) -> Result {
    template(&Op::of(mv)?, Alg::Rowsplit, None, false)
}

/// csrmv_template of `op` with `alg`, the analysis `info` and rocSPARSE's `fallback_algorithm`.
fn template(op: &Op, mut alg: Alg, info: Option<&Info>, fallback: bool) -> Result {
    let mv = op.mv;
    let ysize = if op.trans == rocsparse_operation_none { op.m } else { op.n };
    if op.m == 0 || op.n == 0 || op.nnz == 0 {
        return op.scale(ysize, mv.beta);
    }
    let h = mv.h;
    if !h.device_scalars() && host_is(h, &mv.alpha, mv.compute, 0.0)? && host_is(h, &mv.beta, mv.compute, 1.0)? {
        return Ok(());
    }
    // fallback_algorithm: rowsplit without an analysis, for a transposed product (but nnzsplit's), and for LRB of a
    // symmetric matrix.
    if fallback
        && ((alg != Alg::Rowsplit && info.is_none())
            || (!matches!(alg, Alg::Rowsplit | Alg::Nnzsplit) && op.trans != rocsparse_operation_none)
            || (alg == Alg::Lrb && op.mtype() == rocsparse_matrix_type_symmetric))
    {
        alg = Alg::Rowsplit;
    }
    match alg {
        Alg::Rowsplit => rowsplit(op),
        Alg::Adaptive | Alg::Lrb => checked(op, alg, info),
        Alg::Nnzsplit => match info.map(|i| &i.kind) {
            Some(Kind::Nnzsplit { ids }) => nnzsplit(op, ids),
            _ => Err(INVALID_VALUE),
        },
    }
}

/// csrmv_adaptive_template_dispatch and csrmv_lrb_template_dispatch: their checks of the analysis, then its
/// kernels.
fn checked(op: &Op, alg: Alg, info: Option<&Info>) -> Result {
    let info = info.ok_or(INVALID_POINTER)?;
    ensure!(info.trans == op.trans, INVALID_VALUE);
    ensure!(op.trans == rocsparse_operation_none, NOT_IMPLEMENTED);
    ensure!(info.m == op.m && info.n == op.n && info.nnz == op.nnz, INVALID_SIZE);
    ensure!(info.descr == Some(op.mv.a as *const SpMat), INVALID_VALUE);
    ensure!(info.ptr == op.a.ptr && info.ind == op.a.ind, INVALID_POINTER);
    match (&info.kind, alg) {
        (Kind::Adaptive { blocks: Some(b), max_rows }, Alg::Adaptive) => adaptive(op, b, *max_rows),
        (Kind::Lrb(l), Alg::Lrb) => lrb(op, l),
        // An analysis of another algorithm (rocSPARSE would read the arrays it did not make).
        _ => Err(INVALID_VALUE),
    }
}

// ---- rowsplit ----

/// rocsparse::csrmv_rowsplit_template_dispatch.
fn rowsplit(op: &Op) -> Result {
    let mt = op.mtype();
    ensure!(mt != rocsparse_matrix_type_hermitian, NOT_IMPLEMENTED);
    let d = rsp::dev();
    let wave = d.wavefront_size;
    let (m, mv) = (op.m, op.mv);
    let nnz_per_row = op.nnz / m;
    let sym = mt == rocsparse_matrix_type_symmetric;
    let (a, v, conj, al, be) = (op.a, op.v(), op.conj(), mv.alpha, mv.beta);
    if op.trans == rocsparse_operation_none || sym {
        let mut wf: i64 = match nnz_per_row {
            ..4 => 2,
            4..8 => 4,
            8..16 => 8,
            16..32 => 16,
            _ if nnz_per_row < 64 || wave == 32 => 32,
            _ => 64,
        };
        let nprocs = 2 * d.multi_processor_count;
        let minblocks = (nprocs * d.max_threads_per_block - 1) / 256 + 1;
        let mut nblocks = ((m - 1) / (256 / wf) + 1).min(i32::MAX as i64);
        if nblocks < minblocks {
            let tpr = 256 * minblocks / m;
            wf = match tpr {
                64.. => 64,
                32..64 => 32,
                16..32 => 16,
                8..16 => 8,
                4..8 => 4,
                _ => 2,
            };
            wf = wf.min(wave);
        }
        nblocks = ((m - 1) / (256 / wf) + 1).min(i32::MAX as i64);
        if wave == 32 && nblocks > 20 * minblocks {
            nblocks = ((nblocks - 1) / wf + 1).max(minblocks);
        }
        let w = wf as i32;
        op.launch("csrmvn_general", true, nblocks as u64, 256, 0, &args![w, conj, m, al, a, v, be])?;
    }
    if op.trans != rocsparse_operation_none || sym {
        if !sym {
            op.scale(op.n, be)?;
        }
        let skip = sym as i32;
        let blocks = ((m - 1) / 256 + 1).min(1024);
        let w: i32 = match nnz_per_row {
            ..4 => 4,
            4..8 => 8,
            8..16 => 16,
            _ if nnz_per_row < 32 || wave == 32 => 32,
            _ => 64,
        };
        op.launch("csrmvt_general", true, blocks as u64, 256, 0, &args![w, skip, conj, m, al, a, v])?;
    }
    Ok(())
}

// ---- adaptive ----

const BLOCK_SIZE: i64 = 1024;
const BLOCK_MULTIPLIER: i64 = 3;
const ROWS_FOR_VECTOR: i64 = 1;
const WG_SIZE: i64 = 256;

/// numThreadsForReduction: WG_SIZE >> (32 - clz(rows - 1)), the 32-bit count of leading zeros of clang's
/// `__builtin_clz`.
fn threads_for_reduction(rows: i64) -> i64 {
    let lz = ((rows - 1) as u32).leading_zeros() as i64;
    ((WG_SIZE as u64) >> (32 - lz)) as i64
}

/// The row blocks of ComputeRowBlocks: `blocks` and `wg_ids` of `cap` entries when `alloc`, else only their
/// number. Returns (size, first_row, last_row).
fn compute_row_blocks(ptr: &[i64], n_rows: i64, cap: usize, alloc: bool) -> (Vec<i64>, Vec<i64>, usize, i64, i64) {
    let mut rb = vec![0i64; if alloc { cap } else { 0 }];
    let mut wg = vec![0i64; if alloc { cap } else { 0 }];
    let mut first_nz = n_rows - 1;
    let mut last_nz = 0i64;
    let mut total: i64 = 1;
    let (mut r, mut w) = (0usize, 0usize);
    if alloc {
        rb[0] = 0;
        wg[0] = 0;
        r = 1;
        w = 1;
    }
    let mut sum: i64 = 0;
    let mut last_i: i64 = 0;
    let mut consecutive: i64 = 0;
    let mut i: i64 = 1;
    while i <= n_rows {
        let len = ptr[i as usize] - ptr[i as usize - 1];
        sum += len;
        if alloc && len > 0 {
            first_nz = first_nz.min(i - 1);
            last_nz = last_nz.max(i - 1);
        }
        if len > 128 {
            consecutive += 1;
        } else if consecutive > 0 {
            if len < 32 {
                consecutive = -1;
            } else {
                consecutive += 1;
            }
        }
        if consecutive == 1 {
            if i - last_i > 1 {
                if alloc {
                    rb[r] = i - 1;
                    if (i - 1) - last_i > ROWS_FOR_VECTOR {
                        wg[w - 1] |= threads_for_reduction((i - 1) - last_i);
                    }
                    r += 1;
                    w += 1;
                }
                total += 1;
                last_i = i - 1;
                sum = len;
            }
        } else if consecutive == -1 {
            if alloc {
                rb[r] = i - 1;
                if (i - 1) - last_i > ROWS_FOR_VECTOR {
                    wg[w - 1] |= threads_for_reduction((i - 1) - last_i);
                }
                r += 1;
                w += 1;
            }
            total += 1;
            last_i = i - 1;
            sum = len;
            consecutive = 0;
        }
        if i - last_i == 1 && sum > BLOCK_SIZE {
            let req = ((len as f64) / ((BLOCK_MULTIPLIER * BLOCK_SIZE) as f64)).ceil() as i64;
            let req = req.min(i32::MAX as i64);
            if alloc {
                for k in 1..req {
                    rb[r] = i - 1;
                    wg[w] |= k;
                    r += 1;
                    w += 1;
                }
                rb[r] = i;
                r += 1;
                w += 1;
            }
            total += req;
            last_i = i;
            sum = 0;
            consecutive = 0;
        } else if i - last_i > 1 && sum > BLOCK_SIZE {
            i -= 1;
            if alloc {
                rb[r] = i;
                if i - last_i > ROWS_FOR_VECTOR {
                    wg[w - 1] |= threads_for_reduction(i - last_i);
                }
                r += 1;
                w += 1;
            }
            total += 1;
            last_i = i;
            sum = 0;
            consecutive = 0;
        } else if sum == BLOCK_SIZE {
            if alloc {
                rb[r] = i;
                if i - last_i > ROWS_FOR_VECTOR {
                    wg[w - 1] |= threads_for_reduction(i - last_i);
                }
                r += 1;
                w += 1;
            }
            total += 1;
            last_i = i;
            sum = 0;
            consecutive = 0;
        }
        i += 1;
    }
    if alloc && rb[r - 1] != n_rows {
        rb[r] = n_rows;
        if n_rows - last_i > ROWS_FOR_VECTOR {
            // rocSPARSE's `i - last_i`, with i one past the last row.
            wg[w - 1] |= threads_for_reduction(i - last_i);
        }
        r += 1;
    }
    total += 1;
    if !alloc {
        return (rb, wg, total as usize, 0, n_rows);
    }
    let size = r;
    let mut first_row = 0;
    let mut last_row = n_rows;
    if rb[1] - rb[0] > ROWS_FOR_VECTOR && first_nz > 32 * WG_SIZE {
        first_row = (first_nz - (ROWS_FOR_VECTOR + 1)).max(0);
    }
    if rb[size - 1] - rb[size - 2] > ROWS_FOR_VECTOR && n_rows - last_nz > 32 * WG_SIZE {
        last_row = n_rows.min(last_nz + (ROWS_FOR_VECTOR + 1) + 1);
    }
    rb[0] = first_row;
    rb[size - 1] = last_row;
    (rb, wg, size, first_row, last_row)
}

/// Index values as `it` (`rocsparse_indextype`) stores them.
fn index_bytes(v: &[i64], it: i32) -> Vec<u8> {
    if it == rocsparse_indextype_i64 as i32 {
        v.iter().flat_map(|x| x.to_ne_bytes()).collect()
    } else {
        v.iter().flat_map(|x| (*x as i32).to_ne_bytes()).collect()
    }
}

/// Index values of type `it` from bytes.
fn index_values(b: &[u8], it: i32) -> Vec<i64> {
    if it == rocsparse_indextype_i64 as i32 {
        b.as_chunks::<8>().0.iter().map(|c| i64::from_ne_bytes(*c)).collect()
    } else {
        b.as_chunks::<4>().0.iter().map(|c| i32::from_ne_bytes(*c) as i64).collect()
    }
}

fn index_size(it: i32) -> usize {
    if it == rocsparse_indextype_i64 as i32 { 8 } else { 4 }
}

/// csrmv_analysis_adaptive_template_dispatch: the row blocks of a product without transposition, from the
/// offsets copied to the host.
fn adaptive_analysis(op: &Op) -> Result<Kind> {
    if op.trans != rocsparse_operation_none {
        return Ok(Kind::Adaptive { blocks: None, max_rows: 0 });
    }
    let h = op.h();
    let (m, it, jt) = (op.m, op.a.it, op.a.jt);
    let raw = download(h.stream, op.a.ptr.cast::<u8>(), (m as usize + 1) * index_size(it))?;
    let ptr = index_values(&raw, it);
    let (_, _, cap, _, _) = compute_row_blocks(&ptr, m, 0, false);
    let (rb, wg, size, first_row, last_row) = compute_row_blocks(&ptr, m, cap, true);
    let (rb, wg) = (&rb[..size], &wg[..size]);
    let max_rows = if op.mtype() == rocsparse_matrix_type_symmetric {
        rb.windows(2).map(|p| p[1] - p[0]).fold(0, i64::max)
    } else {
        0
    };
    let row_blocks = DevMem::from_slice(h.stream, &index_bytes(rb, it))?;
    let wg_flags = DevMem::zeroed(h.stream, 4 * size)?;
    let wg_ids = DevMem::from_slice(h.stream, &index_bytes(wg, jt))?;
    sync(h.stream)?;
    let blocks = Blocks { size: size as u64, first_row, last_row, row_blocks, wg_flags, wg_ids };
    Ok(Kind::Adaptive { blocks: Some(blocks), max_rows })
}

/// csrmv_adaptive_template_dispatch's launches.
fn adaptive(op: &Op, b: &Blocks, max_rows: i64) -> Result {
    let (mv, a, v, conj, nnz, m) = (op.mv, op.a, op.v(), op.conj(), op.nnz, op.m);
    let (al, be) = (mv.alpha, mv.beta);
    let (rbp, flags, ids) = (b.row_blocks.as_ptr::<c_void>(), b.wg_flags.as_ptr::<u32>(), b.wg_ids.as_ptr::<c_void>());
    match op.mtype() {
        rocsparse_matrix_type_general | rocsparse_matrix_type_triangular => {
            let args = args![conj, nnz, rbp, flags, ids, al, a, v, be];
            op.launch("csrmvn_adaptive", true, b.size - 1, 256, 0, &args)?;
            if b.first_row > 0 || b.last_row < m {
                let (fr, lr) = (b.first_row, b.last_row);
                let req = fr + (m - lr);
                let y = mv.y.values;
                op.launch("partial_scale_y", true, ((req - 1) / 256 + 1) as u64, 256, 0, &args![m, fr, lr, be, y])?;
            }
            Ok(())
        }
        rocsparse_matrix_type_symmetric => {
            op.scale(m, be)?;
            let mut lds: i64 = 64;
            while lds < max_rows {
                lds *= 2;
            }
            let t = dsize(mv.compute)? as i64;
            if lds * t <= 2048 * t {
                let args = args![conj, nnz, max_rows, rbp, al, a, v, be];
                op.launch("csrmvn_symm_adaptive", true, b.size - 1, 256, (lds * t) as u32, &args)
            } else {
                let args = args![conj, nnz, rbp, al, a, v, be];
                op.launch("csrmvn_symm_large_adaptive", true, b.size - 1, 256, 0, &args)
            }
        }
        _ => Err(NOT_IMPLEMENTED),
    }
}

// ---- LRB ----

const LR_THRESHOLD: usize = 11;
const VEC_THRESHOLD: usize = 5;

/// The workgroups of a row of bin `j` (of at most 2^j entries) for the long-row kernel.
fn wgs_per_row(j: usize) -> u32 {
    ((1u32 << j) - 1) / (BLOCK_MULTIPLIER as u32 * WG_SIZE as u32) + 1
}

/// csrmv_analysis_lrb_template_dispatch: the rows by bin of length (the three phases), the bins' counts copied to
/// the host.
fn lrb_analysis(op: &Op) -> Result<Lrb> {
    let h = op.h();
    let (m, it, jt) = (op.m, op.a.it, op.a.jt);
    let js = index_size(jt);
    let scratch = DevMem::zeroed(h.stream, js * m as usize)?;
    let rows_bins = DevMem::zeroed(h.stream, js * m as usize)?;
    let n_rows_bins = DevMem::zeroed(h.stream, js * 32)?;
    let ptr = op.a.ptr;
    let (sp, bp, np) = (scratch.as_ptr::<c_void>(), rows_bins.as_ptr::<c_void>(), n_rows_bins.as_ptr::<c_void>());
    op.launch("lrb_phase1", false, 256, 256, 0, &args![m, ptr, it, sp, np, jt])?;
    let raw = download(h.stream, np.cast::<u8>(), js * 32)?;
    let mut counts = [0i64; 32];
    counts.copy_from_slice(&index_values(&raw, jt));
    op.launch("lrb_phase2", false, 1, 1, 0, &args![np, jt])?;
    op.launch("lrb_phase3", false, 256, 256, 0, &args![m, ptr, it, sp, np, bp, jt])?;
    let size = (LR_THRESHOLD..32).map(|j| (counts[j] as u32).wrapping_mul(wgs_per_row(j))).max().unwrap_or(0);
    let wg_flags = if size != 0 { Some(DevMem::new(h.stream, 4 * size as usize)?) } else { None };
    Ok(Lrb { counts, _scratch: scratch, rows_bins, n_rows_bins, size, wg_flags })
}

/// csrmv_lrb_template_dispatch's launches, bin by bin.
fn lrb(op: &Op, l: &Lrb) -> Result {
    ensure!(matches!(op.mtype(), rocsparse_matrix_type_general | rocsparse_matrix_type_triangular), NOT_IMPLEMENTED);
    let (mv, a, v, conj, nnz) = (op.mv, op.a, op.v(), op.conj(), op.nnz);
    let (al, be) = (mv.alpha, mv.beta);
    let (bins, nbins) = (l.rows_bins.as_ptr::<c_void>(), l.n_rows_bins.as_ptr::<c_void>());
    let t = dsize(mv.compute)? as u32;
    let wave = rsp::dev().wavefront_size as u32;
    for j in 0..32usize {
        let count = l.counts[j];
        if count == 0 {
            continue;
        }
        let bin = j as u32;
        let args = args![conj, nnz, bins, nbins, bin, al, a, v, be];
        if j < VEC_THRESHOLD {
            let lds = (256u32 << j) * t;
            if lds < 1024 * t {
                let grid = (count as f32 / 256.0).ceil() as u64;
                op.launch("lrb_short", true, grid, 256, lds, &args)?;
            } else {
                let grid = (count as f32 / (1024u32 >> j) as f32).ceil() as u64;
                op.launch("lrb_short2", true, grid, 256, 0, &args)?;
            }
        } else if j < LR_THRESHOLD {
            if (1u32 << j).min(1024) <= 256 {
                let w = wave as i32;
                let grid = (count as u64 - 1) / (256 / wave as u64) + 1;
                let args = args![w, conj, nnz, count, bins, nbins, bin, al, a, v, be];
                op.launch("lrb_medium_warp", true, grid, 256, 0, &args)?;
            } else {
                op.launch("lrb_medium", true, count as u64, 256, 0, &args)?;
            }
        } else {
            let flags = l.wg_flags.as_ref().ok_or(INTERNAL_ERROR)?.as_ptr::<u32>();
            memset(op.h().stream, flags.cast(), 0, 4 * l.size as usize)?;
            let grid = (count as u32).wrapping_mul(wgs_per_row(j));
            let args = args![conj, nnz, flags, bins, nbins, bin, al, a, v, be];
            op.launch("lrb_long", true, grid as u64, 256, 0, &args)?;
        }
    }
    Ok(())
}

// ---- nnzsplit ----

/// LAUNCH_HELPER: the entries per thread of nnzsplit's blocks of 256 threads, by the entries per compute unit.
fn nnz_per_thread(nnz: i64) -> i64 {
    let nprocs = 2 * rsp::dev().multi_processor_count;
    if nnz / (nprocs * 256 * 4) < 10 {
        1
    } else if nnz / (nprocs * 256 * 8) < 10 {
        4
    } else {
        8
    }
}

/// The blocks of nnzsplit.
fn nnz_blocks(nnz: i64) -> u64 {
    let per_block = nnz_per_thread(nnz) * 256;
    ((nnz + per_block - 1) / per_block) as u32 as u64
}

/// csrmv_analysis_nnzsplit_template_dispatch: the last row starting in or spanning each block of entries.
fn nnzsplit_analysis(op: &Op) -> Result<Kind> {
    let h = op.h();
    let (m, n, it, jt, base) = (op.m, op.n, op.a.it, op.a.jt, op.a.base);
    let blocks = nnz_blocks(op.nnz);
    let ids = DevMem::zeroed(h.stream, index_size(jt) * (blocks as usize + 1))?;
    let (ptr, idp, npt) = (op.a.ptr, ids.as_ptr::<c_void>(), nnz_per_thread(op.nnz));
    let grid = ((m + 1).max(n) + 255) / 256;
    op.launch("nnzsplit_starts", false, grid as u64, 256, 0, &args![m, ptr, it, base, idp, jt, npt])?;
    Ok(Kind::Nnzsplit { ids })
}

/// csrmv_nnzsplit_template_dispatch.
fn nnzsplit(op: &Op, ids: &DevMem) -> Result {
    let (mv, a, v, conj, nnz) = (op.mv, op.a, op.v(), op.conj(), op.nnz);
    let (al, be) = (mv.alpha, mv.beta);
    let ysize = if op.trans == rocsparse_operation_none { op.m } else { op.n };
    let sym = op.mtype() == rocsparse_matrix_type_symmetric;
    let npt = nnz_per_thread(nnz) as i32;
    let blocks = nnz_blocks(nnz);
    let idp = ids.as_ptr::<c_void>();
    if op.trans == rocsparse_operation_none || sym {
        op.scale(ysize, be)?;
        let w = rsp::dev().wavefront_size as i32;
        op.launch("nnzsplit", true, blocks, 256, 0, &args![npt, w, conj, nnz, al, a, idp, v])?;
    }
    if op.trans != rocsparse_operation_none || sym {
        if !sym {
            op.scale(ysize, be)?;
        }
        let skip = sym as i32;
        op.launch("nnzsplit_t", true, blocks, 256, 0, &args![npt, skip, conj, nnz, al, a, idp, v])?;
    }
    Ok(())
}
