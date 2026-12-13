//! Coloring of a CSR matrix's adjacency graph (`csrcolor`): rocSPARSE's Jones-Plassmann-Luby rounds on the device
//! (`color_jpl` of `cu/util.cu`, two colors a round, the same hash), until the requested fraction of rows has a
//! color, the uncolored count read after each round as rocSPARSE reads it; then the color count, the uncolored rows'
//! own colors (numbered in row order by a scan) and the reordering (a stable radix sort by color), on the device.

use crate::core::*;
use crate::descr::*;
use crate::kernels;
use crate::sort::{Sort, bits_of};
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
    // The count of uncolored rows and the largest color, in device memory as rocSPARSE's workspace.
    let work = DevMem::new(h.stream, 8)?;
    let count: *mut i32 = work.as_ptr();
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
    // The colors' count: the largest color plus one, read as rocSPARSE reads it.
    memset(h.stream, count.wrapping_add(1).cast(), 0xff, 4)?;
    // SAFETY: m colors and the two values.
    unsafe { h.launch(&kernels::util, "max_color", m as u64, &args![m, coloring, count]) }?;
    let mut n = download1(h.stream, count.wrapping_add(1))? + 1;
    let one = zlocm_kernels::Shape { grid: (1, 1, 1), block: (1024, 1, 1), shared: 0 };
    if uncolored > 0 {
        // The uncolored rows numbered in row order by a scan of their flags.
        let flags = DevMem::new(h.stream, 4 * (m as usize + 1))?;
        let f: *mut i32 = flags.as_ptr();
        let i32t = rocsparse_indextype_::rocsparse_indextype_i32 as i64;
        // SAFETY: m colors and m + 1 flags.
        unsafe {
            h.launch(&kernels::util, "uncolored_flags", m as u64, &args![m, coloring, f])?;
            h.launch_shape(&kernels::sconv, "scan_idx", one, &args![m as i64 + 1, f, i32t])?;
            h.launch(&kernels::util, "assign_uncolored", m as u64, &args![m, n, f, coloring])?;
        }
        n += uncolored;
    }
    // SAFETY: a host pointer, the API's contract.
    unsafe { ncolors.write(n) };
    if !reordering.is_null() {
        // The rows sorted by color, stably (rocSPARSE's radix sort of the colors with the identity).
        let mut ws = Ws::sizing();
        Sort::take(m as i64, &mut ws);
        let mem = DevMem::new(h.stream, ws.size())?;
        let sort = Sort::take(m as i64, &mut Ws::new(mem.as_ptr()));
        // SAFETY: m colors; the sort's parts m pairs.
        unsafe { h.launch(&kernels::util, "color_keys", m as u64, &args![m, coloring, sort.keys()]) }?;
        sort.iota(h, &kernels::util)?;
        let (_, perm) = sort.run(h, &kernels::util, bits_of(n.max(1) as u64))?;
        // SAFETY: m sorted values; the reordering m rows, the API's contract.
        unsafe { h.launch(&kernels::util, "perm_out", m as u64, &args![m, perm, reordering]) }?;
    }
    Ok(())
}
