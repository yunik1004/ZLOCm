//! The analyses of triangular matrices rocSPARSE 7.2.4's triangular solves and factorizations share
//! (`rocsparse::trm_info_t`, made by `trm_analysis` of level2/rocsparse_csrsv_analysis_impl.cpp): each row's
//! diagonal position, the longest row, the rows ordered by level (the row map the sync-free solves run in), and for
//! transposed solves the transposed structure; kept in the `rocsparse_mat_info` per family (csrsv, csrsm, csrilu0,
//! csric0, bsrsv, bsrsm, bsrilu0, bsric0) under the operation and fill mode they were made for, where the reuse
//! policy finds and shares them as rocSPARSE's `trm_data_t` slots do. Each family has its zero pivot (`Pivot`).

use crate::core::*;
use crate::descr::*;
use crate::entry::{routine, traced};
use crate::kernels;
use crate::pivot::Pivot;
use std::ffi::c_void;
use std::rc::Rc;
use zlocm_kernels::{Shape, args};
use zlocm_rocsparse_sys::*;

/// An index type of a matrix's offsets or indices.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Idx {
    I32,
    I64,
}

impl Idx {
    /// The suffix of the kernels over it.
    pub fn name(self) -> &'static str {
        match self {
            Idx::I32 => "i32",
            Idx::I64 => "i64",
        }
    }

    pub fn size(self) -> usize {
        match self {
            Idx::I32 => 4,
            Idx::I64 => 8,
        }
    }

    /// rocSPARSE's index type as `Idx` (`NOT_IMPLEMENTED` for 16-bit ones).
    pub fn of(t: rocsparse_indextype) -> Result<Idx> {
        match t {
            rocsparse_indextype_::rocsparse_indextype_i32 => Ok(Idx::I32),
            rocsparse_indextype_::rocsparse_indextype_i64 => Ok(Idx::I64),
            _ => Err(NOT_IMPLEMENTED),
        }
    }
}

/// The structure of a CSR matrix (or of a BSR matrix's blocks) on the device: `m` rows, `nnz` entries, offsets of
/// type `i` and indices of type `j` with index base `base`.
#[derive(Clone, Copy, Debug)]
pub struct Pattern {
    pub m: i64,
    pub nnz: i64,
    pub ptr: *const c_void,
    pub ind: *const c_void,
    pub i: Idx,
    pub j: Idx,
    pub base: i64,
}

impl Pattern {
    /// The kernel suffix of its index types (`i32_i64`).
    pub fn ij(&self) -> String {
        format!("{}_{}", self.i.name(), self.j.name())
    }
}

/// The structure of the transposed matrix: `perm[p]` the entry at position `p` of the transpose, its offsets and
/// indices (with the matrix's base).
pub struct Transposed {
    pub perm: DevMem,
    pub ptr: DevMem,
    pub ind: DevMem,
}

/// An analysis (`rocsparse::trm_info_t`).
pub struct Trm {
    /// The longest row.
    pub max_nnz: i64,
    /// The rows in the order the solves run them (type `j`).
    pub row_map: DevMem,
    /// The position of each row's diagonal entry, -1 when missing (type `i`).
    pub diag_ind: DevMem,
    pub transposed: Option<Transposed>,
}

impl Trm {
    /// The structure the solves of this analysis run on: `a`'s, or the transposed one.
    pub fn pattern(&self, a: &Pattern) -> Pattern {
        match &self.transposed {
            Some(t) => Pattern { ptr: t.ptr.as_ptr(), ind: t.ind.as_ptr(), ..*a },
            None => *a,
        }
    }
}

/// The slot of an analysis for operation `op` and fill mode `fill` (rocSPARSE's `trm_data_t::storage_index`).
pub fn slot(op: rocsparse_operation, fill: rocsparse_fill_mode) -> usize {
    ((op != rocsparse_operation_::rocsparse_operation_none) as usize) * 2 + fill as usize
}

/// The key of family `fam`'s analysis in slot `k`.
fn key(fam: &str, k: usize) -> String {
    format!("{fam}:trm:{k}")
}

/// The key of family `fam`'s zero pivot.
pub fn pivot_key(fam: &str) -> String {
    format!("{fam}:pivot")
}

/// Family `fam`'s analysis for `op` and `fill`, if it has one.
pub fn get(info: &MatInfo, fam: &str, op: rocsparse_operation, fill: rocsparse_fill_mode) -> Option<Rc<Trm>> {
    info.slot::<Trm>(&key(fam, slot(op, fill)))
}

/// Shares the analysis `t` as family `fam`'s for `op` and `fill` (rocSPARSE's `set_*_info`).
pub fn set(info: &mut MatInfo, fam: &str, op: rocsparse_operation, fill: rocsparse_fill_mode, t: Rc<Trm>) {
    info.slots.insert(key(fam, slot(op, fill)), t);
}

/// The first analysis `info` holds among `(family, op, fill)`, in order (the reuse policy's search).
pub fn find(info: &MatInfo, order: &[(&str, rocsparse_operation, rocsparse_fill_mode)]) -> Option<Rc<Trm>> {
    order.iter().find_map(|&(f, op, fill)| get(info, f, op, fill))
}

/// Removes family `fam`'s analyses and zero pivot (rocSPARSE's `clear_*_info`): analyses other families share stay
/// theirs.
pub fn clear(info: &mut MatInfo, fam: &str) {
    info.clear(&format!("{fam}:trm:"));
    info.clear(&pivot_key(fam));
}

/// Family `fam`'s zero pivot, made (none found, of 64-bit positions for `wide`) when it has none: rocSPARSE makes it
/// at analysis; a family that took another's analysis by reuse gets one here, where rocSPARSE's solve would write
/// through a null position.
pub fn pivot(h: &Handle, info: &mut MatInfo, fam: &str, wide: bool) -> Result<Rc<Pivot>> {
    let key = pivot_key(fam);
    if let Some(p) = info.slot::<Pivot>(&key) {
        return Ok(p);
    }
    let p = Pivot::of(h, info, &key)?;
    p.reset_as(h, wide)?;
    Ok(p)
}

/// The bytes the analysis takes of a caller's buffer for `m` rows (transposed or not): 256, the levels, and the
/// counts and offsets of levels or columns.
pub fn analysis_bytes(m: i64) -> usize {
    let mut ws = Ws::sizing();
    parts(&mut ws, m);
    ws.used()
}

/// The parts of the analysis' buffer: the longest row, the levels, counts and offsets.
fn parts(ws: &mut Ws, m: i64) -> (*mut i64, *mut i32, *mut i64, *mut i64) {
    let m = m.max(0) as usize;
    (ws.take::<u8>(256).cast(), ws.take::<i32>(m), ws.take::<i64>(m + 1), ws.take::<i64>(m + 2))
}

/// Launches `name` of the trsv kernels with `n` threads.
///
/// # Safety
/// `args` are the kernel's parameters.
unsafe fn launch(h: &Handle, name: &str, n: u64, args: &[*const c_void]) -> Result {
    // SAFETY: the caller's.
    unsafe { h.launch(&kernels::trsv, name, n, args) }
}

/// Analyses the triangle `fill` (`upper`) of `a` for solves with the operation `op` (transposed: on the transposed
/// structure, made here, with the other triangle's kernel), as `trm_analysis`: the transposed structure, each row's
/// level and diagonal position (rows missing it a zero pivot in `piv` when `unit` is false), the longest row (read to
/// the host, as rocSPARSE does), and the rows stably sorted by level. `piv` is made anew of `a`'s index type. The
/// work arrays are parts of the caller's buffer `temp` (`analysis_bytes`).
/// The ranges of rocSPARSE's sort of an identity permutation by keys in `trm_analysis`
/// (create_identity_permutation_template, its core, radix_sort_pairs_buffer_size, radix_sort_pairs), the sort
/// itself `sort`, run in the last.
fn identity_and_sort(sort: impl FnOnce() -> Result) -> Result {
    // The template returns its core's status as it is (no RETURN_IF_ROCSPARSE_ERROR).
    let identity = || routine("create_identity_permutation_core", || Ok(()));
    traced(routine("create_identity_permutation_template", identity))?;
    traced(routine("radix_sort_pairs_buffer_size", || Ok(())))?;
    traced(routine("radix_sort_pairs", sort))
}

pub fn analyse(
    h: &Handle,
    a: &Pattern,
    transposed: bool,
    upper: bool,
    unit: bool,
    piv: &Pivot,
    temp: *mut c_void,
) -> Result<Trm> {
    let (m, nnz, base) = (a.m, a.nnz, a.base);
    let ij = a.ij();
    let mut ws = Ws::new(temp);
    let (max_nnz, done, counts, offs) = parts(&mut ws, m);
    let s = h.stream;
    let transposed = if transposed {
        let perm = DevMem::new(s, a.i.size() * nnz.max(1) as usize)?;
        let tptr = DevMem::new(s, a.i.size() * (m + 1) as usize)?;
        let tind = DevMem::new(s, a.j.size() * nnz.max(1) as usize)?;
        memset(s, counts.cast(), 0, 8 * (m + 1) as usize)?;
        let ind = a.ind;
        // rocSPARSE sorts the column indices with an identity permutation (only when there are entries), then
        // makes the transpose's row offsets (coo2csr), the rows of the entries (csr2coo) and gathers the indices.
        if nnz > 0 {
            identity_and_sort(|| {
                // SAFETY: the matrix holds `nnz` indices; `counts` m + 1 values.
                unsafe { launch(h, &format!("col_counts_{}", a.j.name()), nnz as u64, &args![nnz, ind, base, counts]) }
            })?;
        }
        let tp = tptr.as_ptr();
        let offsets = || {
            scan_offsets(h, &kernels::trsv, m, counts, offs)?;
            store_offsets(h, &kernels::trsv, m + 1, offs, base, tp, a.i == Idx::I64)
        };
        if nnz > 0 {
            traced(routine("coo2csr_template", || traced(routine("coo2csr_core", offsets))))?;
        } else {
            // rocSPARSE's valset of the offsets.
            offsets()?;
        }
        copy(s, counts.cast(), offs.cast(), 8 * (m + 1) as usize)?;
        let (pp, ti) = (perm.as_ptr::<c_void>(), tind.as_ptr::<c_void>());
        let ptr = a.ptr;
        let place = || {
            // SAFETY: the structure holds what `m` says; `counts` (the cursor) m + 1 values, `perm` and `tind` nnz.
            unsafe { launch(h, &format!("trans_place_{ij}"), m as u64, &args![m, ptr, ind, base, counts, pp, ti]) }?;
            // SAFETY: `offs` holds m + 1 offsets.
            unsafe { launch(h, &format!("trans_sort_{ij}"), m as u64, &args![m, offs, pp, ti]) }
        };
        if nnz > 0 {
            traced(routine("csr2coo_template", || traced(routine("csr2coo_core", || Ok(())))))?;
            traced(routine("gthr_template", place))?;
        } else {
            place()?;
        }
        Some(Transposed { perm, ptr: tptr, ind: tind })
    } else {
        None
    };
    let (ptr, ind) = match &transposed {
        Some(t) => (t.ptr.as_ptr::<c_void>().cast_const(), t.ind.as_ptr::<c_void>().cast_const()),
        None => (a.ptr, a.ind),
    };
    memset(s, max_nnz.cast(), 0, 8)?;
    memset(s, done.cast(), 0, 4 * m as usize)?;
    let diag = DevMem::new(s, a.i.size() * m.max(1) as usize)?;
    let row_map = DevMem::new(s, a.j.size() * m.max(1) as usize)?;
    piv.reset_as(h, a.j == Idx::I64)?;
    // The transpose of a triangle is the other triangle.
    let kernel_upper = (upper != transposed.is_some()) as i32;
    let (dg, pv) = (diag.as_ptr::<c_void>(), piv.ptr());
    let args = args![m, ptr, ind, base, unit as i32, kernel_upper, dg, done, max_nnz, pv];
    // SAFETY: the structure holds what `m` says; `diag` and `done` m values, `max_nnz` one, the pivot one.
    unsafe { launch(h, &format!("trm_levels_{ij}"), 32 * m as u64, &args) }?;
    let mx = if a.i == Idx::I64 { download1(s, max_nnz)? } else { download1(s, max_nnz.cast::<i32>())? as i64 };
    // The row map: the rows sorted by level (rocSPARSE: an identity permutation radix-sorted by level).
    let map = row_map.as_ptr::<c_void>();
    identity_and_sort(|| {
        memset(s, counts.cast(), 0, 8 * (m + 1) as usize)?;
        // SAFETY: `done` holds m levels of at most m; `counts` m + 1 values.
        unsafe { launch(h, "level_counts", m as u64, &args![m, done, counts]) }?;
        scan_offsets(h, &kernels::trsv, m + 1, counts, offs)?;
        let shape = Shape { grid: (1, 1, 1), block: (32, 1, 1), shared: 0 };
        // SAFETY: `offs` holds the levels' offsets, `map` m rows.
        unsafe { h.launch_shape(&kernels::trsv, &format!("row_map_{}", a.j.name()), shape, &args![m, done, offs, map]) }
    })?;
    Ok(Trm { max_nnz: mx, row_map, diag_ind: diag, transposed })
}
