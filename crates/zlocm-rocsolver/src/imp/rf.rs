//! Sparse refactorization (csrrf_*), as rocSOLVER 3.32 does it (`refact/rocrefact_csrrf_*.hpp`): bundling and
//! splitting LU factors, the analysis recorded in the rfinfo, the LU and Cholesky refactorizations on the analysed
//! pattern T (P A Q' or Q' A Q copied onto T, then rocSPARSE's incomplete factorization csrilu0 / csric0, which is the
//! complete one on T's pattern) and the solve (B permuted, rocSPARSE's triangular solves csrsv for one right-hand side
//! and csrsm for several, permuted back). rocSPARSE's routines are this crate's kernels (`kernels/rf.cu`), which
//! compute every value by rocSPARSE's sequence of roundings on gfx950 and schedule rows as rocSPARSE does: in the
//! level order of the analysis, each waiting for the rows it depends on.
//!
//! Workspace: each routine requests exactly what rocSOLVER's `*_getMemorySize` requests, rocSPARSE's and rocPRIM's
//! buffer sizes for gfx950 included (the formulas below), and its kernels work within it.
//!
//! Streams: rocSOLVER's own kernels run on the rocBLAS handle's stream of the call; rocSPARSE's work runs on the stream
//! of the rocSPARSE handle the rfinfo holds, which `rocsolver_create_rfinfo` sets to the rocBLAS handle's stream at
//! that time and no routine changes (`rocsolver_rfinfo.cpp:242-245`; no `rocsparse_set_stream` in `refact/`). The two
//! are not synchronized with each other, as in rocSOLVER.
//!
//! rocSOLVER has no batched csrrf routines: the batch is always one problem.

use super::aux::RfInfo;
use super::common::*;
use crate::Ctx;
use crate::run::{RF, capturing_stream};
use std::sync::OnceLock;
use zlocm_cuda::{CUDA_SUCCESS, CUcontext, CUstream, driver};
use zlocm_kernels::Shape;
use zlocm_rocsolver_sys::rocsolver_rfinfo_mode_::*;
use zlocm_rocsolver_sys::{rocblas_handle, rocsolver_rfinfo};

// ---------------------------------------------------------------------------------------------------------------
// Workspace sizes: rocSOLVER's requests, with rocSPARSE 7.2.4's and rocPRIM's buffer sizes on gfx950.

/// `((bytes - 1) / 256 + 1) * 256`, rocSPARSE's rounding of buffer parts (0 for 0: the unsigned arithmetic wraps).
fn c256(bytes: usize) -> usize {
    bytes.div_ceil(256) * 256
}

/// Whether rocPRIM uses an atomic ordered block id on gfx950 (`rocprim/device/detail/ordered_block_id.hpp:221-300`):
/// `ROCPRIM_USE_ATOMIC_BLOCK_ID` parsed as `std::stoi` does (0 never, 2 always, 1 or unparsable the default "hotfix",
/// which on gfx942 and gfx950 means yes; any other number no), read once per process.
fn atomic_block_id() -> bool {
    static V: OnceLock<bool> = OnceLock::new();
    *V.get_or_init(|| {
        let option = std::env::var("ROCPRIM_USE_ATOMIC_BLOCK_ID").ok().map_or(1, |s| stoi(&s).unwrap_or(1));
        matches!(option, 1 | 2)
    })
}

/// `std::stoi`: leading white space, an optional sign, decimal digits; `None` where it throws.
fn stoi(s: &str) -> Option<i32> {
    let t = s.trim_start_matches([' ', '\t', '\n', '\x0b', '\x0c', '\r']);
    let (neg, t) = match t.as_bytes().first() {
        Some(b'-') => (true, &t[1..]),
        Some(b'+') => (false, &t[1..]),
        _ => (false, t),
    };
    let digits = t.bytes().take_while(u8::is_ascii_digit).count();
    let v: i64 = t[..digits].parse().ok()?;
    i32::try_from(if neg { -v } else { v }).ok()
}

/// rocPRIM's temporary storage for `radix_sort_pairs<int, int>` (double buffers, default config) of `len` items
/// sorted on bits [0, end_bit), on gfx950 (`rocprim/device/device_radix_sort.hpp:552-685`):
/// - up to one block of 256 x 4 items (`radix_sort_block_sort_config_base<int, int>`): `align_size(1)` = 256;
/// - up to `merge_sort_limit` (2^20) items: the merge sort's partition array of unsigned ints
///   (`device_merge_sort.hpp:405-434`), used past the odd-even size limit (2^17 + 70000) with 128 x 8 items per
///   merge-path block (no gfx950 tuning for int keys: `merge_sort_block_merge_config_base`), at least 4 bytes
///   (`detail/temp_storage.hpp:282`);
/// - else onesweep (gfx950's int/int tuning, `detail/config/device_radix_sort_onesweep.hpp:6207-6220`: sort blocks of
///   1024 x 16, 8 bits a place): digit offsets of 64-bit offsets for every place and one place's, 32-bit lookback
///   states, the ordered block id (`device_radix_sort.hpp:383-433`).
fn radix_sort_pairs_bytes(len: usize, end_bit: u32) -> usize {
    if len <= 256 * 4 {
        return 256;
    }
    if len <= 1 << 20 {
        let partitions = if len > (1 << 17) + 70000 { len.div_ceil(128 * 8) + 1 } else { 0 };
        return (4 * partitions).max(4);
    }
    let places = (end_bit as usize).div_ceil(8);
    let per_batch = len.min(1 << 30);
    let lookback = 256 * per_batch.div_ceil(1024 * 16);
    let mut size = 0usize;
    let mut part = |bytes: usize, align: usize| {
        if bytes > 0 {
            size = size.next_multiple_of(align) + bytes;
        }
    };
    part(8 * 256 * places, 8);
    part(8 * 256, 8);
    part(4 * lookback, 4);
    if atomic_block_id() {
        part(4, 4);
    }
    size.max(4)
}

/// rocPRIM's temporary storage for `inclusive_scan` of `n` ints with `plus` on gfx950 (`device_scan.hpp:60-125`): no
/// gfx950 tuning, so `default_scan_config_base<int>`'s 256 x 16 items a block; the lookback scan state (an 8-byte
/// value-and-flag per block after a wavefront of 64 padding entries, `detail/lookback_scan_state.hpp:272-283`) and the
/// ordered block id.
fn inclusive_scan_bytes(n: usize) -> usize {
    let mut size = 8 * (64 + n.div_ceil(256 * 16));
    if atomic_block_id() {
        size = size.next_multiple_of(4) + 4;
    }
    size.max(4)
}

/// rocSPARSE's `clz`: the bits of m (`include/rocsparse_utility.hpp:52-60`).
fn clz(m: usize) -> u32 {
    usize::BITS - m.leading_zeros()
}

/// rocSPARSE's csrsv buffer size for order m > 0 (`level2/rocsparse_csrsv_buffer_size_impl.cpp:99-131`): 256, three
/// arrays of m ints, the radix sort of m, and for a transposed solve at least the transpose's sort of nnz with its
/// index and value arrays. csrilu0's and csric0's buffer sizes are the non-transposed one
/// (`precond/rocsparse_csrilu0_buffer_size.cpp:30-42`, `precond/rocsparse_csric0.cpp:515-540`).
fn csrsv_bytes(elem: usize, trans: bool, m: usize, nnz: usize) -> usize {
    let bits = clz(m);
    let size = 256 + 3 * c256(4 * m) + radix_sort_pairs_bytes(m, bits);
    if !trans {
        return size;
    }
    size.max(radix_sort_pairs_bytes(nnz, bits) + c256(4 * nnz) + c256(elem.max(4) * nnz))
}

/// rocSPARSE's csrsm buffer size (column-major B, not transposed) for m > 0, nrhs > 0
/// (`level3/rocsparse_csrsm_buffer_size_impl.cpp:212-290`): csrsv's plus a column for one right-hand side; else 256,
/// the done flags of every run of `blockdim` columns, two arrays of m ints, the radix sort of m, B's transpose and,
/// transposed, the transpose's sort with its arrays.
fn csrsm_bytes(elem: usize, trans: bool, m: usize, nrhs: usize, nnz: usize) -> usize {
    if nrhs == 1 {
        return csrsv_bytes(elem, trans, m, nnz) + c256(elem * m);
    }
    let bits = clz(m);
    let narrays = (nrhs - 1) / csrsm_shape(nrhs as i64).0 as usize + 1;
    let mut size =
        256 + c256(4 * m * narrays) + 2 * c256(4 * m) + radix_sort_pairs_bytes(m, bits) + c256(elem * m * nrhs);
    if trans {
        size += radix_sort_pairs_bytes(nnz, bits) + c256(4 * nnz) + c256(elem.max(4) * nnz);
    }
    size
}

/// Whether rocSPARSE's buffer size functions accept T's arrays (`ROCSPARSE_CHECKARG_ARRAY`: row pointers for m > 0,
/// indices and values for nnz > 0). rocSOLVER ignores their status, so a refused call leaves its size at 0.
fn t_ok(ptr: &Ints, ind: &Ints, nnz: i64, val: bool) -> bool {
    has(ptr) && (nnz == 0 || (has(ind) && val))
}

/// rocsolver_csrrf_analysis_getMemorySize (`rocrefact_csrrf_analysis.hpp:73-151`) for n > 0: the incomplete
/// factorization's buffer and, with right-hand sides, both triangular solves' (csrsm refuses a null B).
fn analysis_bytes(elem: usize, chol: bool, n: usize, nrhs: usize, nnz: usize, t: bool, b: bool) -> usize {
    let fact = if t { csrsv_bytes(elem, false, n, nnz) } else { 0 };
    if nrhs == 0 || !t || !b {
        return fact;
    }
    fact.max(csrsm_bytes(elem, chol, n, nrhs, nnz)).max(csrsm_bytes(elem, false, n, nrhs, nnz))
}

/// rocsolver_csrrf_refactlu/refactchol_getMemorySize (`rocrefact_csrrf_refactlu.hpp:123-144`,
/// `rocrefact_csrrf_refactchol.hpp:153-174`) for n > 0: the incomplete factorization's buffer, at least n ints.
fn refact_bytes(elem: usize, n: usize, nnz: usize, t: bool) -> usize {
    let fact = if t { csrsv_bytes(elem, false, n, nnz) } else { 0 };
    fact.max(4 * n)
}

/// rocsolver_csrrf_solve_getMemorySize (`rocrefact_csrrf_solve.hpp:226-299`) for n, nrhs > 0: the triangular solves'
/// buffer and the permutation's n x nrhs values.
fn solve_bytes(elem: usize, chol: bool, n: usize, nrhs: usize, nnz: usize, t: bool, b: bool) -> (usize, usize) {
    let work =
        if t && b { csrsm_bytes(elem, chol, n, nrhs, nnz).max(csrsm_bytes(elem, false, n, nrhs, nnz)) } else { 0 };
    (work, elem * n * nrhs)
}

/// rocBLAS's rounding of each size of a request (`rocblas_device_malloc` / `rocblas_set_optimal_device_memory_size`).
fn r64(bytes: usize) -> usize {
    bytes.div_ceil(64) * 64
}

// ---------------------------------------------------------------------------------------------------------------

/// Launches `name` (with T's precision suffix unless `p` is empty) on `grid` blocks of `block` threads.
fn go(
    run: &Run,
    name: &str,
    p: &str,
    grid: u64,
    block: (u32, u32),
    args: &[*const std::ffi::c_void],
) -> Result<(), Status> {
    if grid == 0 {
        return Ok(());
    }
    let full = if p.is_empty() { name.to_string() } else { format!("{name}_{p}") };
    let shape = Shape { grid: (grid.min(u32::MAX as u64) as u32, 1, 1), block: (block.0, block.1, 1), shared: 0 };
    // SAFETY: the kernels' parameter lists are the callers' `args!`.
    unsafe { RF.launch(&full, shape, run.stream, args) }.map_err(|e| {
        zlocm_entry::warn_once(&format!("launching {full} failed: CUDA error {e}"));
        rocblas_status_internal_error
    })
}

/// Points the call's work at `stream`: the rfinfo's for rocSPARSE's part, the handle's for rocSOLVER's.
fn on(run: &mut Run, stream: CUstream) {
    run.stream = stream;
    run.capturing = capturing_stream(stream);
}

/// Blocks of `bs` threads covering `n` threads.
fn blocks(n: i64, bs: i64) -> u64 {
    (n.max(0) as u64).div_ceil(bs as u64)
}

/// The device address of a single problem's array.
fn a<T>(b: &Buf<T>) -> u64 {
    if b.is_null() { 0 } else { b.addr(0, if b.wide != 0 { 8 } else { size_of::<T>() }) }
}

/// rocSOLVER's reset_info on device integers: x[i] = val + i incr.
fn reset(run: &Run, x: u64, n: i64, val: i32, incr: i32) -> Result<(), Status> {
    let n32 = n as i32;
    go(run, "rf_reset", "", blocks(n, 256), (256, 1), &args![x, n32, val, incr])
}

pub fn csrrf_sumlu<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    n: i64,
    nnz_l: i64,
    ptr_l: Ints,
    ind_l: Ints,
    val_l: Buf<T>,
    nnz_u: i64,
    ptr_u: Ints,
    ind_u: Ints,
    val_u: Buf<T>,
    ptr_t: Ints,
    ind_t: Ints,
    val_t: Buf<T>,
    _batch: i64,
) -> Status {
    crate::ck!(
        handle,
        true,
        n >= 0 && nnz_l >= n && nnz_u >= 0,
        has(&ptr_l)
            && has(&ptr_u)
            && has(&ptr_t)
            && (nnz_l == 0 || (has(&ind_l) && has(&val_l)))
            && (nnz_u == 0 || (has(&ind_u) && has(&val_u)))
            && (!(nnz_l > n || nnz_u > 0) || (has(&ind_t) && has(&val_t)))
    );
    // no workspace: a size query returns size_unchanged (`rocrefact_csrrf_sumlu.cpp:65-67`)
    if query(handle) {
        return rocblas_status_size_unchanged;
    }
    let run = crate::start!(handle, 0);
    if n == 0 {
        return rocblas_status_success;
    }
    // a zero matrix: only T's row pointers, zero
    if nnz_l == n && nnz_u == 0 {
        return st(reset(&run, a(&ptr_t), n + 1, 0, 0));
    }
    let (pl, il, vl, pu, iu, vu, pt, it, vt) =
        (a(&ptr_l), a(&ind_l), a(&val_l), a(&ptr_u), a(&ind_u), a(&val_u), a(&ptr_t), a(&ind_t), a(&val_t));
    let n32 = n as i32;
    st((|| {
        go(&run, "rf_sumlu_ptr", "", blocks(n + 1, 256), (256, 1), &args![n32, pl, pu, pt])?;
        go(&run, "rf_sumlu", T::P, blocks(n, 256), (256, 1), &args![n32, pl, il, vl, pu, iu, vu, pt, it, vt])
    })())
}

/// rocSOLVER's SPLITLU_SWITCH_SIZE: up to this order splitlu runs its single-block kernel.
const SPLITLU_SWITCH_SIZE: i64 = 64;

pub fn csrrf_splitlu<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    n: i64,
    nnz_t: i64,
    ptr_t: Ints,
    ind_t: Ints,
    val_t: Buf<T>,
    ptr_l: Ints,
    ind_l: Ints,
    val_l: Buf<T>,
    ptr_u: Ints,
    ind_u: Ints,
    val_u: Buf<T>,
    _batch: i64,
) -> Status {
    crate::ck!(
        handle,
        true,
        n >= 0 && nnz_t >= 0,
        has(&ptr_t)
            && has(&ptr_l)
            && has(&ptr_u)
            && (nnz_t == 0 || (has(&ind_t) && has(&val_t) && has(&ind_u) && has(&val_u)))
            && ((n == 0 && nnz_t == 0) || (has(&ind_l) && has(&val_l)))
    );
    // rocsolver_csrrf_splitlu_getMemorySize (`rocrefact_csrrf_splitlu.hpp:436-462`): rocPRIM's inclusive scan of n
    // ints and the counts of L's and U's rows (the scan here is a kernel's own, needing none of it)
    let bytes = if n == 0 || nnz_t == 0 { 0 } else { inclusive_scan_bytes(n as usize) + 8 * n as usize };
    let run = crate::start!(handle, bytes);
    if n == 0 {
        return rocblas_status_success;
    }
    let (pt, it, vt, pl, il, vl, pu, iu, vu) =
        (a(&ptr_t), a(&ind_t), a(&val_t), a(&ptr_l), a(&ind_l), a(&val_l), a(&ptr_u), a(&ind_u), a(&val_u));
    let n32 = n as i32;
    st((|| {
        if nnz_t == 0 {
            // a zero matrix: U empty, L the identity
            reset(&run, pu, n + 1, 0, 0)?;
            reset(&run, pl, n + 1, 0, 1)?;
            reset(&run, il, n, 0, 1)?;
            return go(&run, "rf_ones", T::P, blocks(n, 256), (256, 1), &args![vl, n32]);
        }
        let small = (n <= SPLITLU_SWITCH_SIZE) as i32;
        go(&run, "rf_split_count", "", blocks(n, 256), (256, 1), &args![n32, pt, it, pl, pu])?;
        go(&run, "rf_split_scan", "", 1, (1024, 1), &args![n32, pl, pu])?;
        let b = blocks(n, 256);
        go(&run, "rf_split_copy", T::P, b, (256, 1), &args![small, n32, pt, it, vt, pl, il, vl, pu, iu, vu])?;
        if small != 0 {
            go(&run, "rf_split_diag", T::P, b, (256, 1), &args![n32, pl, il, vl])?;
        }
        Ok(())
    })())
}

/// The analysis of T's pattern in device memory of the rfinfo, as rocSPARSE's analyses record it: each row's
/// diagonal position (-1 without one), the rows in level order for T's lower triangle (the factorizations and the
/// solve with L) and for its upper one (the solve with U), and T's transpose (row pointers, column indices and the
/// position in T of each entry) with its upper triangle's level order (the solve with L').
pub struct Analysis {
    mem: u64,
    ctx: CUcontext,
    /// The order and number of entries analysed.
    pub n: i64,
    pub nnz: i64,
    pub diag: u64,
    pub map_l: u64,
    pub map_u: u64,
    pub tptr: u64,
    pub tind: u64,
    pub tperm: u64,
    pub map_t: u64,
}

impl Drop for Analysis {
    fn drop(&mut self) {
        let Ok(d) = driver() else { return };
        // SAFETY: the context the memory was allocated in; the allocation of `analyse`, freed once (cuMemFree waits
        // for the device's work that may use it).
        unsafe {
            if (d.cuCtxPushCurrent_v2)(self.ctx) == CUDA_SUCCESS {
                (d.cuMemFree_v2)(self.mem);
                let mut prev = std::ptr::null_mut();
                (d.cuCtxPopCurrent_v2)(&mut prev);
            }
        }
    }
}

/// The triangular solves rocSPARSE has analysed in the rfinfo's mat infos: its per-(operation, fill mode) slots
/// (`include/rocsparse_trm_data_t.hpp:56-59`) of infoL and infoU that rocSOLVER's csrsm analyses fill.
pub mod slot {
    /// infoL, no operation, lower: the solve with L (both modes).
    pub const L: u8 = 1;
    /// infoU, no operation, upper: the solve with U (LU mode).
    pub const U: u8 = 2;
    /// infoU, transposed, lower: the solve with L' (Cholesky mode).
    pub const LT: u8 = 4;
}

/// Rows in increasing level (each row one level past the deepest it depends on: the columns left of its diagonal,
/// or right of it when `upper`), rows of a level in increasing order (rocSPARSE's stable sort by depth).
fn level_order(n: usize, ptr: &[i32], ind: &[i32], upper: bool) -> Vec<i32> {
    let mut level = vec![0u32; n];
    let rows: Box<dyn Iterator<Item = usize>> = if upper { Box::new((0..n).rev()) } else { Box::new(0..n) };
    for r in rows {
        let mut l = 0;
        let (b, e) = (ptr[r].max(0) as usize, (ptr[r + 1].max(0) as usize).min(ind.len()));
        for &c in &ind[b.min(e)..e] {
            if c >= 0 && (c as usize) < n && ((upper && c as usize > r) || (!upper && (c as usize) < r)) {
                l = l.max(level[c as usize] + 1);
            }
        }
        level[r] = l;
    }
    let mut map: Vec<i32> = (0..n as i32).collect();
    map.sort_by_key(|&r| level[r as usize]);
    map
}

/// The analysis of the pattern (ptr, ind) of order n, in device memory written on the run's stream.
fn analyse(run: &Run, n: usize, ptr: &[i32], ind: &[i32]) -> Result<Analysis, Status> {
    let row = |r: usize| ptr[r].max(0) as usize..(ptr[r + 1].max(0) as usize).min(ind.len());
    let diag: Vec<i32> = (0..n).map(|r| row(r).find(|&k| ind[k] == r as i32).map_or(-1, |k| k as i32)).collect();
    let mut tptr = vec![0i32; n + 1];
    for r in 0..n {
        for k in row(r) {
            if ind[k] >= 0 && (ind[k] as usize) < n {
                tptr[ind[k] as usize + 1] += 1;
            }
        }
    }
    for c in 0..n {
        tptr[c + 1] += tptr[c];
    }
    let tnnz = tptr[n] as usize;
    let (mut tind, mut tperm) = (vec![0i32; tnnz], vec![0i32; tnnz]);
    let mut next = tptr.clone();
    for r in 0..n {
        for k in row(r) {
            if ind[k] >= 0 && (ind[k] as usize) < n {
                let c = ind[k] as usize;
                tind[next[c] as usize] = r as i32;
                tperm[next[c] as usize] = k as i32;
                next[c] += 1;
            }
        }
    }
    let parts = [
        diag,
        level_order(n, ptr, ind, false),
        level_order(n, ptr, ind, true),
        level_order(n, &tptr, &tind, true),
        tptr,
        tind,
        tperm,
    ];
    let mut offs = Vec::with_capacity(parts.len());
    let mut data = Vec::new();
    for p in &parts {
        offs.push(4 * data.len() as u64);
        data.extend_from_slice(p);
    }
    let d = driver().map_err(|_| rocblas_status_internal_error)?;
    let mut ctx = std::ptr::null_mut();
    let mut mem = 0;
    let bytes = data.len() * 4;
    // SAFETY: writes the current context and the allocation.
    unsafe {
        (d.cuCtxGetCurrent)(&mut ctx);
        if (d.cuMemAlloc_v2)(&mut mem, bytes.max(4)) != CUDA_SUCCESS {
            return Err(rocblas_status_memory_error);
        }
    }
    let an = Analysis {
        mem,
        ctx,
        n: n as i64,
        nnz: ind.len() as i64,
        diag: mem + offs[0],
        map_l: mem + offs[1],
        map_u: mem + offs[2],
        map_t: mem + offs[3],
        tptr: mem + offs[4],
        tind: mem + offs[5],
        tperm: mem + offs[6],
    };
    run.write(mem, data.as_ptr().cast(), bytes)?;
    Ok(an)
}

/// The rfinfo behind the handle (checked by the caller to be valid or null).
fn info<'a>(rfinfo: rocsolver_rfinfo) -> Option<&'a mut RfInfo> {
    // SAFETY: an info of rocsolver_create_rfinfo, or null.
    unsafe { rfinfo.cast::<RfInfo>().as_mut() }
}

/// What rocSOLVER's size query does with a null rfinfo for n > 0, where its `*_getMemorySize` reads the rfinfo's
/// mode and rocSPARSE handle (a fault there): the status of its pointer check outside a query.
const NULL_RFINFO_QUERY: Status = rocblas_status_invalid_pointer;

pub fn csrrf_analysis<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    n: i64,
    nrhs: i64,
    nnz_m: i64,
    ptr_m: Ints,
    ind_m: Ints,
    val_m: Buf<T>,
    nnz_t: i64,
    ptr_t: Ints,
    ind_t: Ints,
    val_t: Buf<T>,
    piv_p: Ints,
    piv_q: Ints,
    b: Buf<T>,
    ldb: i64,
    rfinfo: rocsolver_rfinfo,
    _batch: i64,
) -> Status {
    let lu = info(rfinfo).is_none_or(|r| r.mode == rocsolver_rfinfo_mode_lu);
    crate::ck!(
        handle,
        true,
        n >= 0 && nnz_m >= 0 && nnz_t >= 0 && nrhs >= 0 && ldb >= n,
        !rfinfo.is_null()
            && has(&ptr_m)
            && has(&ptr_t)
            && (nnz_m == 0 || (has(&ind_m) && has(&val_m)))
            && (nnz_t == 0 || (has(&ind_t) && has(&val_t)))
            && (n * nrhs == 0 || has(&b))
            && (n == 0 || ((!lu || has(&piv_p)) && has(&piv_q)))
    );
    let bytes = if n == 0 {
        0
    } else {
        let Some(r) = info(rfinfo) else { return NULL_RFINFO_QUERY };
        let t = t_ok(&ptr_t, &ind_t, nnz_t, has(&val_t));
        let chol = r.mode == rocsolver_rfinfo_mode_cholesky;
        analysis_bytes(size_of::<T>(), chol, n as usize, nrhs as usize, nnz_t as usize, t, has(&b))
    };
    let mut run = crate::start!(handle, bytes);
    // n = 0 returns before the analysis, which leaves the rfinfo as it was
    if n == 0 {
        return rocblas_status_success;
    }
    let Some(r) = info(rfinfo) else { return rocblas_status_invalid_pointer };
    let chol = r.mode == rocsolver_rfinfo_mode_cholesky;
    let mut ptr = vec![0i32; n as usize + 1];
    let mut ind = vec![0i32; nnz_t as usize];
    // all of it rocSPARSE's work: csrilu0/csric0_analysis, then with right-hand sides csrsm_analysis of L and of U
    // (L') (`rocrefact_csrrf_analysis.hpp:178-240`)
    on(&mut run, r.stream);
    st((|| {
        // rocSPARSE's analyses read the pattern on the host
        run.read(ptr.as_mut_ptr().cast(), a(&ptr_t), ptr.len() * 4)?;
        run.read(ind.as_mut_ptr().cast(), a(&ind_t), ind.len() * 4)?;
        r.analysis = None;
        r.analysis = Some(analyse(&run, n as usize, &ptr, &ind)?);
        // The factorization's analysis (policy force) is made anew. The solves' (policy reuse,
        // rocsparse_csrsm_analysis_impl.cpp:86-107) only where the mat info has none yet: a slot once analysed stays
        // so, and nrhs = 0 analyses none. A slot made on an earlier pattern solves here on this one's analysis: on
        // an equal pattern it is the same; on another rocSPARSE would solve on the stale one (undefined results).
        if nrhs > 0 {
            r.slots |= slot::L | if chol { slot::LT } else { slot::U };
        }
        r.analysed = true;
        r.analysed_mode = r.mode;
        Ok(())
    })())
}

/// The analysis behind a refactorization or solve of order n with nnz entries: rocSOLVER's state check (analysed, in
/// `mode` when given, and in the current mode), else internal_error. An analysis of another order or size is one
/// rocSPARSE would read past or misread (out-of-bounds or undefined results): rocSOLVER's status for no analysis.
fn analysed(r: &RfInfo, mode: Option<u32>, n: i64, nnz: i64) -> Result<&Analysis, Status> {
    let state = r.analysed && mode.is_none_or(|m| r.analysed_mode == m && r.mode == m) && r.analysed_mode == r.mode;
    r.analysis.as_ref().filter(|an| state && an.n == n && an.nnz == nnz).ok_or(rocblas_status_internal_error)
}

fn refact<T: Elem>(
    handle: rocblas_handle,
    chol: bool,
    n: i64,
    nnz_a: i64,
    ptr_a: Ints,
    ind_a: Ints,
    val_a: Buf<T>,
    nnz_t: i64,
    ptr_t: Ints,
    ind_t: Ints,
    val_t: Buf<T>,
    piv_p: Ints,
    piv_q: Ints,
    rfinfo: rocsolver_rfinfo,
) -> Status {
    crate::ck!(
        handle,
        true,
        n >= 0 && nnz_a >= 0 && nnz_t >= 0,
        !rfinfo.is_null()
            && has(&ptr_a)
            && has(&ptr_t)
            && (n == 0 || ((chol || has(&piv_p)) && has(&piv_q)))
            && (nnz_a == 0 || (has(&ind_a) && has(&val_a)))
            && (nnz_t == 0 || (has(&ind_t) && has(&val_t)))
    );
    let bytes = if n == 0 {
        0
    } else {
        if rfinfo.is_null() {
            return NULL_RFINFO_QUERY;
        }
        refact_bytes(size_of::<T>(), n as usize, nnz_t as usize, t_ok(&ptr_t, &ind_t, nnz_t, has(&val_t)))
    };
    let mut run = crate::start!(handle, bytes);
    if n == 0 {
        return rocblas_status_success;
    }
    let mode = if chol { rocsolver_rfinfo_mode_cholesky } else { rocsolver_rfinfo_mode_lu };
    let Some(r) = info(rfinfo) else { return rocblas_status_invalid_pointer };
    let an = match analysed(r, Some(mode), n, nnz_t) {
        Ok(an) => an,
        Err(s) => return s,
    };
    // the workspace: inv(Q) in its first n ints, then rocSPARSE's csrilu0/csric0 buffer from its start, the done
    // flags 256 bytes in (`precond/rocsparse_csric0.cpp:215-222`)
    let work = run.take(0);
    let inv = work;
    let (pa, ia, va, pt, it, vt, pp, pq) =
        (a(&ptr_a), a(&ind_a), a(&val_a), a(&ptr_t), a(&ind_t), a(&val_t), a(&piv_p), a(&piv_q));
    let (n32, hs) = (n as i32, run.stream);
    st((|| {
        // rocSOLVER's part on the handle's stream: inv(Q), T = 0, then P A Q (or Q' A Q) on its pattern
        go(&run, "rf_ipvec", "", blocks(n, 256), (256, 1), &args![n32, pq, inv])?;
        run.zero(vt, nnz_t as usize * size_of::<T>())?;
        let b = blocks(n, 32);
        if chol {
            go(&run, "rf_add_qaq", T::P, b, (32, 32), &args![n32, pq, inv, pa, ia, va, pt, it, vt])?;
        } else {
            go(&run, "rf_add_paq", T::P, b, (32, 32), &args![n32, pp, inv, pa, ia, va, pt, it, vt])?;
        }
        // The factorization's flags belong to its stream, including when that stream captures a graph.
        on(&mut run, r.stream);
        let done_bytes = n as usize * 4;
        let done = if r.stream == hs { work + 256 } else { run.scratch(done_bytes)? };
        run.zero(done, done_bytes)?;
        let name = if chol { "rf_ic0" } else { "rf_ilu0" };
        let res = go(&run, name, T::P, blocks(n * 32, 256), (256, 1), &args![n32, pt, it, vt, an.diag, done, an.map_l]);
        on(&mut run, hs);
        res
    })())
}

pub fn csrrf_refactlu<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    n: i64,
    nnz_a: i64,
    ptr_a: Ints,
    ind_a: Ints,
    val_a: Buf<T>,
    nnz_t: i64,
    ptr_t: Ints,
    ind_t: Ints,
    val_t: Buf<T>,
    piv_p: Ints,
    piv_q: Ints,
    rfinfo: rocsolver_rfinfo,
    _batch: i64,
) -> Status {
    refact(handle, false, n, nnz_a, ptr_a, ind_a, val_a, nnz_t, ptr_t, ind_t, val_t, piv_p, piv_q, rfinfo)
}

pub fn csrrf_refactchol<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    n: i64,
    nnz_a: i64,
    ptr_a: Ints,
    ind_a: Ints,
    val_a: Buf<T>,
    nnz_t: i64,
    ptr_t: Ints,
    ind_t: Ints,
    val_t: Buf<T>,
    piv_q: Ints,
    rfinfo: rocsolver_rfinfo,
    _batch: i64,
) -> Status {
    refact(handle, true, n, nnz_a, ptr_a, ind_a, val_a, nnz_t, ptr_t, ind_t, val_t, Ints::null(), piv_q, rfinfo)
}

/// rocSPARSE's csrsm block size for nrhs columns, and the number of column chunks.
fn csrsm_shape(nrhs: i64) -> (i64, i64) {
    let mut blockdim = 512;
    while nrhs <= blockdim && blockdim > 32 {
        blockdim >>= 1;
    }
    blockdim <<= 1;
    (blockdim, (nrhs - 1) / blockdim + 1)
}

pub fn csrrf_solve<T: Elem>(
    _: &Ctx,
    handle: rocblas_handle,
    n: i64,
    nrhs: i64,
    nnz_t: i64,
    ptr_t: Ints,
    ind_t: Ints,
    val_t: Buf<T>,
    piv_p: Ints,
    piv_q: Ints,
    b: Buf<T>,
    ldb: i64,
    rfinfo: rocsolver_rfinfo,
    _batch: i64,
) -> Status {
    let chol = info(rfinfo).is_some_and(|r| r.mode == rocsolver_rfinfo_mode_cholesky);
    crate::ck!(
        handle,
        true,
        n >= 0 && nrhs >= 0 && nnz_t >= 0 && ldb >= n,
        !rfinfo.is_null()
            && has(&ptr_t)
            && (nnz_t == 0 || (has(&ind_t) && has(&val_t)))
            && (n == 0 || ((chol || has(&piv_p)) && has(&piv_q)))
            && (n * nrhs == 0 || has(&b))
    );
    // the solves' buffer and the permutation's values, two sizes of one request
    let (work_bytes, bytes) = if n == 0 || nrhs == 0 {
        (0, 0)
    } else {
        if rfinfo.is_null() {
            return NULL_RFINFO_QUERY;
        }
        let t = t_ok(&ptr_t, &ind_t, nnz_t, has(&val_t));
        let (w, p) = solve_bytes(size_of::<T>(), chol, n as usize, nrhs as usize, nnz_t as usize, t, has(&b));
        (r64(w), r64(w) + r64(p))
    };
    let mut run = crate::start!(handle, bytes);
    if n == 0 || nrhs == 0 {
        return rocblas_status_success;
    }
    let Some(r) = info(rfinfo) else { return rocblas_status_invalid_pointer };
    let an = match analysed(r, None, n, nnz_t) {
        Ok(an) => an,
        Err(s) => return s,
    };
    let work = run.take(0);
    let temp = work + work_bytes as u64;
    // rocSPARSE's done flags in the solves' buffer: 256 bytes in (csrsm), after the column y for one right-hand side
    // (`level3/rocsparse_csrsm_solve_impl.cpp:539-545`, `level2/rocsparse_csrsv_solve_impl.cpp:96-106`)
    let done_offset = if nrhs == 1 { c256(size_of::<T>() * n as usize) as u64 } else { 0 } + 256;
    let chunks = if nrhs > 1 { csrsm_shape(nrhs).1 } else { 1 };
    let (pt, it, vt, pp, pq, pb) = (a(&ptr_t), a(&ind_t), a(&val_t), a(&piv_p), a(&piv_q), a(&b));
    let (n32, nrhs32, hs) = (n as i32, nrhs as i32, run.stream);
    let permute = |run: &Run, scatter: i32, piv: u64| -> Result<(), Status> {
        let g = blocks(n * nrhs, 256);
        go(run, "rf_permute", T::P, g, (256, 1), &args![scatter, n32, nrhs32, piv, pb, ldb, temp])?;
        go(run, "rf_copyback", T::P, g, (256, 1), &args![n32, nrhs32, pb, ldb, temp])
    };
    // one triangular solve in place on B: rocSPARSE's csrsv for one column, csrsm for more. Without its analysis
    // rocSPARSE's csrsv returns invalid_pointer (`level2/rocsparse_csrsv_solve_impl.cpp:109-113`), which rocSOLVER
    // passes on; its csrsm dereferences the missing analysis (a fault), for which the same status is returned.
    let done_bytes = (n * chunks) as usize * 4;
    let tri = |run: &Run, done: u64, sl: u8, ptr: u64, ind: u64, perm: u64, map: u64, upper: i32, unit: i32| {
        run.zero(done, done_bytes)?;
        if r.slots & sl == 0 {
            return Err(rocblas_status_invalid_pointer);
        }
        if nrhs == 1 {
            let g = blocks(n * 32, 256);
            go(run, "rf_csrsv", T::P, g, (256, 1), &args![n32, ptr, ind, vt, perm, pb, done, map, upper, unit])
        } else {
            let (bd, nc) = csrsm_shape(nrhs);
            let ar = args![n32, nrhs32, ptr, ind, vt, perm, pb, ldb, done, map, upper, unit];
            go(run, "rf_csrsm", T::P, (nc * n) as u64, (bd as u32, 1), &ar)
        }
    };
    st((|| {
        // B := P B (Q' B for Cholesky) on the handle's stream (`rocrefact_csrrf_solve.hpp:333-336`)
        permute(&run, 0, if chol { pq } else { pp })?;
        // L Y = B; U X = Y (L' X = Y), rocSPARSE's, on the rfinfo's stream
        on(&mut run, r.stream);
        let done = if r.stream == hs { work + done_offset } else { run.scratch(done_bytes)? };
        let mut res = tri(&run, done, slot::L, pt, it, 0, an.map_l, 0, !chol as i32);
        if res.is_ok() {
            res = if chol {
                tri(&run, done, slot::LT, an.tptr, an.tind, an.tperm, an.map_t, 1, 0)
            } else {
                tri(&run, done, slot::U, pt, it, 0, an.map_u, 1, 0)
            };
        }
        on(&mut run, hs);
        res?;
        // B := Q X on the handle's stream
        permute(&run, 1, pq)
    })())
}
