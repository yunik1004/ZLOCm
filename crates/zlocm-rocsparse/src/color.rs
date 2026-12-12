//! Coloring of a CSR matrix's adjacency graph (`csrcolor`): rocSPARSE's Jones-Plassmann-Luby rounds on the device
//! (`color_jpl` of `cu/util.cu`, two colors a round, the same hash), until the requested fraction of rows has a
//! color; the rest of the work (the color count, the uncolored rows' own colors, the reordering) on the host.

use crate::core::*;
use crate::descr::*;
use crate::kernels;
use crate::util::{SORTED, arr};
use zlocm_kernels::args;
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    csrcolor => [rocsparse_scsrcolor, rocsparse_dcsrcolor, rocsparse_ccsrcolor, rocsparse_zcsrcolor],
);

/// `coloring[i]`: the color of row `i`, no two rows that are neighbours (`j` a column of row `i`, the pattern
/// symmetric) sharing one, colors numbered from 0; `ncolors` (host) their count. Rows the JPL rounds leave
/// uncolored, once `fraction_to_color` (host) of the rows have a color, get a color each, in row order.
/// `reordering`, when given: the rows sorted by color, stably.
#[allow(clippy::too_many_arguments)]
unsafe fn csrcolor<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    nnz: rocsparse_int,
    descr: rocsparse_mat_descr,
    val: *const T,
    row_ptr: *const rocsparse_int,
    col_ind: *const rocsparse_int,
    fraction_to_color: *const T::Real,
    ncolors: *mut rocsparse_int,
    coloring: *mut rocsparse_int,
    reordering: *mut rocsparse_int,
    info: rocsparse_mat_info,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    size!(m, nnz);
    if m == 0 || nnz == 0 {
        return Ok(());
    }
    // SAFETY: the API's contract.
    let d = unsafe { MatDescr::get(descr) }?;
    ensure!(d.mtype == rocsparse_matrix_type_::rocsparse_matrix_type_general, NOT_IMPLEMENTED);
    ensure!(d.storage == SORTED, REQUIRES_SORTED_STORAGE);
    arr!(nnz, val; m, row_ptr; nnz, col_ind);
    ptr!(fraction_to_color, ncolors);
    arr!(m, coloring);
    ptr!(info);
    // SAFETY: host pointers, the API's contract.
    let fraction = unsafe { *fraction_to_color }.re();
    let max_uncolored = (m as f64 - m as f64 * fraction) as i32;
    let base = d.base as i32;
    memset(h.stream, coloring.cast(), 0xff, m as usize * 4)?;
    let count = DevMem::new(h.stream, 4)?;
    let count: *mut i32 = count.as_ptr();
    let mut uncolored = m;
    let mut color = -2i32;
    while uncolored > max_uncolored {
        color += 2;
        let a = args![m, color, row_ptr, col_ind, base, coloring];
        // SAFETY: the CSR arrays of m rows and m colors, the API's contract.
        unsafe { h.launch(&kernels::util, "color_jpl", m as u64, &a) }?;
        memset(h.stream, count.cast(), 0, 4)?;
        // SAFETY: m colors and one count.
        unsafe { h.launch(&kernels::util, "count_uncolored", m as u64, &args![m, coloring, count]) }?;
        uncolored = download1(h.stream, count)?;
    }
    let mut colors = download(h.stream, coloring, m as usize)?;
    let mut n = colors.iter().copied().max().unwrap_or(-1) + 1;
    if uncolored > 0 {
        for c in colors.iter_mut().filter(|c| **c == -1) {
            *c = n;
            n += 1;
        }
        upload(h.stream, coloring, &colors)?;
    }
    // SAFETY: a host pointer, the API's contract.
    unsafe { ncolors.write(n) };
    if !reordering.is_null() {
        let mut order: Vec<i32> = (0..m).collect();
        order.sort_by_key(|&i| colors[i as usize]);
        upload(h.stream, reordering, &order)?;
    }
    Ok(())
}
