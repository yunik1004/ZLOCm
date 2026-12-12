//! The generic API's sparse conversions and checks: `rocsparse_sparse_to_sparse` (any of COO, COO AoS, CSR, CSC,
//! ELL and BSR to any, through CSR when rocSPARSE asks for its permissive mode), `rocsparse_extract` (a triangle of a
//! CSR or CSC matrix) and `rocsparse_check_spmat`. Structures are computed on the host from the matrix's slots
//! (`generic::Slots`); values move on the device (`gather`).

use crate::core::*;
use crate::descr::*;
use crate::generic::{BUFFER, View, decode, dsize, isize_of, slots_of, upload_idx};
use crate::kernels;
use std::ffi::c_void;
use zlocm_kernels::args;
use zlocm_rocsparse_sys::rocsparse_format_::*;
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    create_sparse_to_sparse_descr => [rocsparse_create_sparse_to_sparse_descr],
    destroy_sparse_to_sparse_descr => [rocsparse_destroy_sparse_to_sparse_descr],
    sparse_to_sparse_permissive => [rocsparse_sparse_to_sparse_permissive],
    sparse_to_sparse_buffer_size => [rocsparse_sparse_to_sparse_buffer_size],
    sparse_to_sparse => [rocsparse_sparse_to_sparse],
    create_extract_descr => [rocsparse_create_extract_descr],
    destroy_extract_descr => [rocsparse_destroy_extract_descr],
    extract_buffer_size => [rocsparse_extract_buffer_size],
    extract_nnz => [rocsparse_extract_nnz],
    extract => [rocsparse_extract],
    check_spmat => [rocsparse_check_spmat],
);

/// dst[i] = src[perm[i]] for values of data type `dt` (zero where perm[i] < 0).
fn gather(h: &Handle, src: *const c_void, perm: &[i64], dst: *mut c_void, dt: rocsparse_datatype) -> Result {
    if perm.is_empty() || dst.is_null() {
        return Ok(());
    }
    let es = dsize(dt)? as i64;
    let p = DevMem::from_slice(h.stream, perm)?;
    let (n, pp) = (perm.len() as i64, p.as_ptr::<i64>());
    // SAFETY: perm indexes src's values; dst holds perm.len() values.
    unsafe { h.launch(&kernels::generic, "gather", n as u64, &args![n, src, pp, dst, es]) }
}

/// A stored value's (row, column, slot).
type Entry = (i64, i64, i64);

/// The entries of a matrix: (row, column, slot) of each stored value, in slot order.
fn entries(h: &Handle, m: &SpMat) -> Result<(View, Vec<Entry>)> {
    let (v, s) = slots_of(h, m, 0)?;
    let (r, c) = s.host(h)?;
    let e = (0..s.n as usize).filter(|&k| r[k] >= 0).map(|k| (r[k], c[k], k as i64)).collect();
    Ok((v, e))
}

/// Offsets of `lines` lines holding the (sorted by line) `keys`, plus `base`.
fn offsets(keys: impl Iterator<Item = i64>, lines: i64, base: i64) -> Vec<i64> {
    let mut o = vec![0i64; lines.max(0) as usize + 1];
    for k in keys {
        o[k as usize + 1] += 1;
    }
    for i in 0..lines.max(0) as usize {
        o[i + 1] += o[i];
    }
    o.iter().map(|x| x + base).collect()
}

/// The largest number of entries in a row.
fn max_row(e: &[(i64, i64, i64)], rows: i64) -> i64 {
    let mut c = vec![0i64; rows.max(0) as usize];
    for &(r, _, _) in e {
        c[r as usize] += 1;
    }
    c.into_iter().max().unwrap_or(0)
}

/// The blocks of `t`'s block dimension the entries fall in, per block row: sorted, distinct block columns.
fn block_cols(e: &[(i64, i64, i64)], mb: i64, bd: i64) -> Vec<Vec<i64>> {
    let mut b = vec![Vec::new(); mb.max(0) as usize];
    for &(r, c, _) in e {
        b[(r / bd) as usize].push(c / bd);
    }
    for l in &mut b {
        l.sort_unstable();
        l.dedup();
    }
    b
}

// --- sparse_to_sparse ---

/// `rocsparse_sparse_to_sparse_descr`.
pub struct S2S {
    permissive: bool,
}

unsafe fn create_sparse_to_sparse_descr(
    descr: *mut rocsparse_sparse_to_sparse_descr,
    source: rocsparse_const_spmat_descr,
    target: rocsparse_spmat_descr,
    alg: rocsparse_sparse_to_sparse_alg,
) -> Result {
    ptr!(descr);
    // SAFETY: descriptors, the API's contract.
    let s = unsafe { SpMat::get(source) }?;
    // SAFETY: as above.
    unsafe { SpMat::get(target) }?;
    ensure!(alg == 0, INVALID_VALUE);
    if s.batch_count > 1 {
        ensure!(s.offsets_batch_stride == 0 && s.columns_values_batch_stride == 0, NOT_IMPLEMENTED);
    }
    // SAFETY: checked above.
    unsafe { descr.write(boxed(S2S { permissive: false })) };
    Ok(())
}

unsafe fn destroy_sparse_to_sparse_descr(descr: rocsparse_sparse_to_sparse_descr) -> Result {
    // SAFETY: made by `create_sparse_to_sparse_descr`, the API's contract.
    unsafe { unbox::<S2S, _>(descr) };
    Ok(())
}

unsafe fn sparse_to_sparse_permissive(descr: rocsparse_sparse_to_sparse_descr) -> Result {
    // SAFETY: the API's contract.
    let d = unsafe { obj::<S2S, _>(descr, INVALID_POINTER) }?;
    d.permissive = true;
    Ok(())
}

/// Whether rocSPARSE converts `s` to `t` without an intermediate CSR matrix.
fn direct(s: rocsparse_format, t: rocsparse_format) -> bool {
    s == t
        || matches!(
            (s, t),
            (rocsparse_format_coo, rocsparse_format_coo_aos | rocsparse_format_csr)
                | (rocsparse_format_coo_aos, rocsparse_format_coo | rocsparse_format_csr)
                | (
                    rocsparse_format_csr,
                    rocsparse_format_coo
                        | rocsparse_format_coo_aos
                        | rocsparse_format_csc
                        | rocsparse_format_ell
                        | rocsparse_format_bsr
                )
                | (rocsparse_format_csc | rocsparse_format_ell | rocsparse_format_bsr, rocsparse_format_csr)
        )
}

/// The checks of a conversion, and whether it is allowed.
fn s2s_route(d: &S2S, s: &SpMat, t: &SpMat) -> Result {
    let (a, b) = (&s.descr, &t.descr);
    ensure!(a.mtype == b.mtype && a.fill == b.fill && a.diag == b.diag && a.storage == b.storage, TYPE_MISMATCH);
    ensure!(s.base == t.base, TYPE_MISMATCH);
    let usable = |f| f <= rocsparse_format_bsr && f != rocsparse_format_bell;
    ensure!(usable(s.format) && usable(t.format), NOT_IMPLEMENTED);
    ensure!(direct(s.format, t.format) || d.permissive, NOT_IMPLEMENTED);
    if s.format == rocsparse_format_bsr && t.format == rocsparse_format_bsr {
        let (m, n, bd) = (s.rows * s.block_dim, s.cols * s.block_dim, t.block_dim.max(1));
        ensure!(t.rows == (m + bd - 1) / bd && t.cols == (n + bd - 1) / bd, INVALID_SIZE);
    }
    Ok(())
}

/// Whether the conversion copies arrays as they are (ELL to ELL, BSR to the same blocks).
fn copies(s: &SpMat, t: &SpMat) -> bool {
    s.format == t.format
        && (s.format == rocsparse_format_ell
            || (s.format == rocsparse_format_bsr
                && s.block_dim == t.block_dim
                && (s.block_dim == 1 || s.block_dir == t.block_dir)))
}

unsafe fn sparse_to_sparse_buffer_size(
    handle: rocsparse_handle,
    descr: rocsparse_sparse_to_sparse_descr,
    source: rocsparse_const_spmat_descr,
    target: rocsparse_spmat_descr,
    stage: rocsparse_sparse_to_sparse_stage,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    // SAFETY: as above.
    let d = unsafe { obj::<S2S, _>(descr, INVALID_POINTER) }?;
    // SAFETY: as above.
    let s = unsafe { SpMat::get(source) }?;
    // SAFETY: as above.
    let t = unsafe { SpMat::get(target) }?;
    ensure!(stage <= 1, INVALID_VALUE);
    ptr!(buffer_size);
    ensure!(s.batch_count == 1 && t.batch_count == 1, NOT_IMPLEMENTED);
    s2s_route(d, s, t)?;
    // SAFETY: checked above.
    unsafe { buffer_size.write(BUFFER) };
    Ok(())
}

unsafe fn sparse_to_sparse(
    handle: rocsparse_handle,
    descr: rocsparse_sparse_to_sparse_descr,
    source: rocsparse_const_spmat_descr,
    target: rocsparse_spmat_descr,
    stage: rocsparse_sparse_to_sparse_stage,
    buffer_size: usize,
    buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    // SAFETY: as above.
    let d = unsafe { obj::<S2S, _>(descr, INVALID_POINTER) }?;
    // SAFETY: as above.
    let s = unsafe { SpMat::get(source) }?;
    // SAFETY: as above.
    let t = unsafe { SpMat::get(target) }?;
    ensure!(stage <= 1, INVALID_VALUE);
    ensure!(!(buffer_size > 0 && buffer.is_null()), INVALID_POINTER);
    ensure!(s.batch_count == 1 && t.batch_count == 1, NOT_IMPLEMENTED);
    s2s_route(d, s, t)?;
    if !s.val.is_null() && !t.val.is_null() {
        ensure!(s.data_type == t.data_type, NOT_IMPLEMENTED);
    }
    let analysis = stage == rocsparse_sparse_to_sparse_stage_::rocsparse_sparse_to_sparse_stage_analysis;
    if copies(s, t) {
        if analysis {
            (t.nnz, t.ell_width) = (s.nnz, s.ell_width);
            return Ok(());
        }
        let v = View::of(s, 0);
        let n = v.slots() as usize;
        if s.format == rocsparse_format_bsr {
            copy(h.stream, t.row, s.row, isize_of(s.row_type) * (s.rows + 1) as usize)?;
        }
        copy(h.stream, t.col, s.col, isize_of(s.col_type) * n / (v.bd * v.bd) as usize)?;
        if !t.val.is_null() {
            copy(h.stream, t.val, s.val, dsize(s.data_type)? * n)?;
        }
        return Ok(());
    }
    let (_, mut e) = entries(h, s)?;
    let (m, n) = View::of(s, 0).dims();
    let base = t.base as i64;
    match t.format {
        rocsparse_format_ell => {
            e.sort_by_key(|x| x.0);
            let w = max_row(&e, m);
            if analysis {
                (t.ell_width, t.nnz) = (w, w * m);
                return Ok(());
            }
            let w = t.ell_width;
            let mut ind = vec![-1i64; (w * m) as usize];
            let mut perm = vec![-1i64; (w * m) as usize];
            let mut fill = vec![0i64; m as usize];
            for &(r, c, k) in &e {
                let j = fill[r as usize];
                fill[r as usize] += 1;
                if j < w {
                    ind[(j * m + r) as usize] = c + base;
                    perm[(j * m + r) as usize] = k;
                }
            }
            upload_idx(h, t.col, t.col_type, &ind)?;
            gather(h, s.val, &perm, t.val, s.data_type)
        }
        rocsparse_format_bsr => {
            let bd = t.block_dim.max(1);
            let blocks = block_cols(&e, t.rows, bd);
            let nnzb: i64 = blocks.iter().map(|b| b.len() as i64).sum();
            if analysis {
                t.nnz = nnzb;
                return Ok(());
            }
            let mut offs = vec![base];
            for b in &blocks {
                offs.push(offs.last().unwrap() + b.len() as i64);
            }
            let cols: Vec<i64> = blocks.iter().flatten().map(|c| c + base).collect();
            let dircol = t.block_dir == rocsparse_direction_::rocsparse_direction_column;
            let mut perm = vec![-1i64; (nnzb * bd * bd) as usize];
            for &(r, c, k) in &e {
                let br = (r / bd) as usize;
                let q = blocks[br].binary_search(&(c / bd)).unwrap() as i64 + offs[br] - base;
                let (rr, cc) = (r % bd, c % bd);
                perm[(q * bd * bd + if dircol { cc * bd + rr } else { rr * bd + cc }) as usize] = k;
            }
            upload_idx(h, t.row, t.row_type, &offs)?;
            upload_idx(h, t.col, t.col_type, &cols)?;
            gather(h, s.val, &perm, t.val, s.data_type)
        }
        f => {
            if f == rocsparse_format_csc {
                e.sort_by_key(|x| x.1);
            } else {
                e.sort_by_key(|x| x.0);
            }
            if analysis {
                t.nnz = e.len() as i64;
                return Ok(());
            }
            let rows: Vec<i64> = e.iter().map(|x| x.0 + base).collect();
            let cols: Vec<i64> = e.iter().map(|x| x.1 + base).collect();
            match f {
                rocsparse_format_csr => {
                    upload_idx(h, t.row, t.row_type, &offsets(e.iter().map(|x| x.0), m, base))?;
                    upload_idx(h, t.col, t.col_type, &cols)?;
                }
                rocsparse_format_csc => {
                    upload_idx(h, t.col, t.col_type, &offsets(e.iter().map(|x| x.1), n, base))?;
                    upload_idx(h, t.row, t.row_type, &rows)?;
                }
                rocsparse_format_coo => {
                    upload_idx(h, t.row, t.row_type, &rows)?;
                    upload_idx(h, t.col, t.col_type, &cols)?;
                }
                _ => {
                    let aos: Vec<i64> = rows.iter().zip(&cols).flat_map(|(&r, &c)| [r, c]).collect();
                    upload_idx(h, t.ind, t.row_type, &aos)?;
                }
            }
            gather(h, s.val, &e.iter().map(|x| x.2).collect::<Vec<_>>(), t.val, s.data_type)
        }
    }
}

// --- extract ---

/// `rocsparse_extract_descr`: the direction of the matrices (CSC by columns) and the analysis's result.
pub struct Extract {
    by_col: bool,
    nnz: i64,
}

unsafe fn create_extract_descr(
    descr: *mut rocsparse_extract_descr,
    source: rocsparse_const_spmat_descr,
    target: rocsparse_spmat_descr,
    alg: rocsparse_extract_alg,
) -> Result {
    ptr!(descr);
    // SAFETY: descriptors, the API's contract.
    let s = unsafe { SpMat::get(source) }?;
    // SAFETY: as above.
    let t = unsafe { SpMat::get(target) }?;
    ensure!(alg == 0, INVALID_VALUE);
    ensure!(s.format == t.format, INTERNAL_ERROR);
    ensure!(matches!(s.format, rocsparse_format_csr | rocsparse_format_csc), NOT_IMPLEMENTED);
    ensure!(s.descr.storage == t.descr.storage, INTERNAL_ERROR);
    // SAFETY: checked above.
    unsafe { descr.write(boxed(Extract { by_col: s.format == rocsparse_format_csc, nnz: 0 })) };
    Ok(())
}

unsafe fn destroy_extract_descr(descr: rocsparse_extract_descr) -> Result {
    // SAFETY: made by `create_extract_descr`, the API's contract.
    unsafe { unbox::<Extract, _>(descr) };
    Ok(())
}

unsafe fn extract_buffer_size(
    handle: rocsparse_handle,
    descr: rocsparse_extract_descr,
    source: rocsparse_const_spmat_descr,
    target: rocsparse_spmat_descr,
    stage: rocsparse_extract_stage,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    // SAFETY: as above.
    unsafe { obj::<Extract, _>(descr, INVALID_POINTER) }?;
    // SAFETY: as above.
    let s = unsafe { SpMat::get(source) }?;
    // SAFETY: as above.
    let t = unsafe { SpMat::get(target) }?;
    ensure!(stage <= 1, INVALID_VALUE);
    ptr!(buffer_size);
    ensure!(s.batch_count == 1 && t.batch_count == 1, NOT_IMPLEMENTED);
    // SAFETY: checked above.
    unsafe { buffer_size.write(BUFFER) };
    Ok(())
}

unsafe fn extract_nnz(handle: rocsparse_handle, descr: rocsparse_extract_descr, nnz: *mut i64) -> Result {
    // SAFETY: the API's contract.
    unsafe { Handle::get(handle) }?;
    // SAFETY: as above.
    let d = unsafe { obj::<Extract, _>(descr, INVALID_POINTER) }?;
    ptr!(nnz);
    // SAFETY: a host pointer, checked above.
    unsafe { nnz.write(d.nnz) };
    Ok(())
}

unsafe fn extract(
    handle: rocsparse_handle,
    descr: rocsparse_extract_descr,
    source: rocsparse_const_spmat_descr,
    target: rocsparse_spmat_descr,
    stage: rocsparse_extract_stage,
    buffer_size: usize,
    buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    // SAFETY: as above.
    let d = unsafe { obj::<Extract, _>(descr, INVALID_POINTER) }?;
    // SAFETY: as above.
    let s = unsafe { SpMat::get(source) }?;
    // SAFETY: as above.
    let t = unsafe { SpMat::get(target) }?;
    ensure!(stage <= 1, INVALID_VALUE);
    ensure!(!(buffer_size > 0 && buffer.is_null()), INVALID_POINTER);
    ensure!(s.batch_count == 1 && t.batch_count == 1, NOT_IMPLEMENTED);
    ensure!(matches!(s.format, rocsparse_format_csr | rocsparse_format_csc), NOT_IMPLEMENTED);
    let (sp, si, spt, sit, lines) = if d.by_col {
        (s.col, s.row, s.col_type, s.row_type, s.cols)
    } else {
        (s.row, s.col, s.row_type, s.col_type, s.rows)
    };
    let (tp, ti, tpt, tit) =
        if d.by_col { (t.col, t.row, t.col_type, t.row_type) } else { (t.row, t.col, t.row_type, t.col_type) };
    let ptrs = download_idx(h, sp, spt, lines + 1)?;
    let (sb, tb) = (s.base as i64, t.base as i64);
    let total = if lines >= 0 { ptrs[lines as usize] - sb } else { 0 };
    let ind = download_idx(h, si, sit, total)?;
    let lower = t.descr.fill == rocsparse_fill_mode_::rocsparse_fill_mode_lower;
    let unit = t.descr.diag == rocsparse_diag_type_::rocsparse_diag_type_unit;
    // Row direction: keep (i, j) below the diagonal for lower; columns swap the roles.
    let before = lower != d.by_col;
    let keep = |i: i64, j: i64| {
        if before {
            if unit { i > j } else { i >= j }
        } else if unit {
            i < j
        } else {
            i <= j
        }
    };
    let mut offs = vec![tb];
    let (mut idx, mut perm) = (Vec::new(), Vec::new());
    for l in 0..lines.max(0) {
        for k in ptrs[l as usize] - sb..ptrs[l as usize + 1] - sb {
            let j = ind[k as usize] - sb;
            if keep(l, j) {
                idx.push(j + tb);
                perm.push(k);
            }
        }
        offs.push(idx.len() as i64 + tb);
    }
    if stage == rocsparse_extract_stage_::rocsparse_extract_stage_analysis {
        upload_idx(h, tp, tpt, &offs)?;
        d.nnz = idx.len() as i64;
        return Ok(());
    }
    upload_idx(h, ti, tit, &idx)?;
    gather(h, s.val, &perm, t.val, s.data_type)
}

/// `n` indices of type `it` at `p`, as i64.
fn download_idx(h: &Handle, p: *const c_void, it: rocsparse_indextype, n: i64) -> Result<Vec<i64>> {
    if n <= 0 {
        return Ok(Vec::new());
    }
    ptr!(p);
    Ok(if isize_of(it) == 8 {
        download(h.stream, p.cast::<i64>(), n as usize)?
    } else {
        download(h.stream, p.cast::<i32>(), n as usize)?.into_iter().map(i64::from).collect()
    })
}

// --- check_spmat ---

/// The first problem in `m`'s data, as rocSPARSE's matrix checks name them.
fn data_status(h: &Handle, m: &SpMat) -> Result<rocsparse_data_status> {
    use rocsparse_data_status_::*;
    let v = View::of(m, 0);
    let base = m.base as i64;
    let vals = {
        let n = v.slots();
        let bytes =
            if n > 0 { download(h.stream, m.val.cast::<u8>(), n as usize * dsize(m.data_type)?)? } else { vec![] };
        decode(&bytes, m.data_type)
    };
    let bad = |k: usize| -> Option<rocsparse_data_status> {
        let [re, im] = vals[k];
        if re.is_infinite() || im.is_infinite() {
            return Some(rocsparse_data_status_inf);
        }
        if re.is_nan() || im.is_nan() {
            return Some(rocsparse_data_status_nan);
        }
        None
    };
    let general = m.descr.mtype == rocsparse_matrix_type_::rocsparse_matrix_type_general;
    let lower = m.descr.fill == rocsparse_fill_mode_::rocsparse_fill_mode_lower;
    let sorted = m.descr.storage == rocsparse_storage_mode_::rocsparse_storage_mode_sorted;
    let fill_bad = |r: i64, c: i64| !general && if lower { r < c } else { r > c };
    match m.format {
        rocsparse_format_csr | rocsparse_format_csc | rocsparse_format_bsr => {
            let by_col = m.format == rocsparse_format_csc;
            let (pp, ip, pt, it, lines, minor) = if by_col {
                (m.col, m.row, m.col_type, m.row_type, m.cols, m.rows)
            } else {
                (m.row, m.col, m.row_type, m.col_type, m.rows, m.cols)
            };
            let ptrs = download_idx(h, pp, pt, lines + 1)?;
            let ind = download_idx(h, ip, it, m.nnz)?;
            let bb = if m.format == rocsparse_format_bsr { v.bd * v.bd } else { 1 };
            let p0 = ptrs.first().copied().unwrap_or(0);
            for l in 0..lines.max(0) as usize {
                let (s, e) = (ptrs[l] - p0, ptrs[l + 1] - p0);
                if s < 0 || e < s || e > m.nnz {
                    return Ok(rocsparse_data_status_invalid_offset_ptr);
                }
                let mut line: Vec<i64> = ind[s as usize..e as usize].iter().map(|x| x - base).collect();
                for (q, k) in (s..e).enumerate() {
                    let j = line[q];
                    if j < 0 || j >= minor {
                        return Ok(rocsparse_data_status_invalid_index);
                    }
                    if line[..q].contains(&j) {
                        return Ok(rocsparse_data_status_duplicate_entry);
                    }
                    for x in 0..bb {
                        if let Some(st) = bad((k * bb + x) as usize) {
                            return Ok(st);
                        }
                    }
                    let (r, c) = if by_col { (j, l as i64) } else { (l as i64, j) };
                    if fill_bad(r, c) {
                        return Ok(rocsparse_data_status_invalid_fill);
                    }
                    if sorted && q > 0 && j <= line[q - 1] {
                        return Ok(rocsparse_data_status_invalid_sorting);
                    }
                }
                line.clear();
            }
        }
        rocsparse_format_coo => {
            let rows = download_idx(h, m.row, m.row_type, m.nnz)?;
            let cols = download_idx(h, m.col, m.col_type, m.nnz)?;
            for k in 0..m.nnz as usize {
                let (r, c) = (rows[k] - base, cols[k] - base);
                if r < 0 || r >= m.rows || c < 0 || c >= m.cols {
                    return Ok(rocsparse_data_status_invalid_index);
                }
                if let Some(st) = bad(k) {
                    return Ok(st);
                }
                if fill_bad(r, c) {
                    return Ok(rocsparse_data_status_invalid_fill);
                }
                if sorted && k + 1 < m.nnz as usize {
                    let (nr, nc) = (rows[k + 1] - base, cols[k + 1] - base);
                    if nr < r || (nr == r && c > nc && nc >= 0 && nc < m.cols) {
                        return Ok(rocsparse_data_status_invalid_sorting);
                    }
                }
            }
        }
        _ => {
            let w = m.ell_width;
            let ind = download_idx(h, m.col, m.col_type, w * m.rows)?;
            for i in 0..m.rows {
                let mut prev = -1;
                for j in 0..w {
                    let k = (j * m.rows + i) as usize;
                    if ind[k] == -1 {
                        continue;
                    }
                    let c = ind[k] - base;
                    if c < 0 || c >= m.cols {
                        return Ok(rocsparse_data_status_invalid_index);
                    }
                    if let Some(st) = bad(k) {
                        return Ok(st);
                    }
                    if fill_bad(i, c) {
                        return Ok(rocsparse_data_status_invalid_fill);
                    }
                    if sorted && prev >= c {
                        return Ok(rocsparse_data_status_invalid_sorting);
                    }
                    prev = c;
                }
            }
        }
    }
    Ok(rocsparse_data_status_success)
}

unsafe fn check_spmat(
    handle: rocsparse_handle,
    mat: rocsparse_const_spmat_descr,
    data_status_out: *mut rocsparse_data_status,
    stage: rocsparse_check_spmat_stage,
    buffer_size: *mut usize,
    temp_buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    // SAFETY: as above.
    let m = unsafe { SpMat::get(mat) }?;
    ptr!(data_status_out);
    ensure!(stage <= 1, INVALID_VALUE);
    ensure!(!(buffer_size.is_null() && temp_buffer.is_null()), INVALID_POINTER);
    ensure!(m.batch_count == 1, NOT_IMPLEMENTED);
    ensure!(
        matches!(
            m.format,
            rocsparse_format_coo
                | rocsparse_format_csr
                | rocsparse_format_csc
                | rocsparse_format_ell
                | rocsparse_format_bsr
        ),
        NOT_IMPLEMENTED
    );
    dsize(m.data_type)?;
    if stage == rocsparse_check_spmat_stage_::rocsparse_check_spmat_stage_buffer_size {
        ptr!(buffer_size);
        // SAFETY: checked above.
        unsafe { buffer_size.write(BUFFER) };
        return Ok(());
    }
    let st = data_status(h, m)?;
    if is_host(data_status_out.cast()) {
        // SAFETY: a host pointer.
        unsafe { data_status_out.write(st) };
        Ok(())
    } else {
        upload(h.stream, data_status_out, &[st])
    }
}
