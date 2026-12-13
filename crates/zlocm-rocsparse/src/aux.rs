//! Auxiliary functions: matrix descriptors, matrix infos, HYB matrices and color infos.

use crate::core::*;
use crate::descr::*;
use crate::pivot::Pivot;
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    create_mat_descr => [rocsparse_create_mat_descr],
    copy_mat_descr => [rocsparse_copy_mat_descr],
    destroy_mat_descr => [rocsparse_destroy_mat_descr],
    set_mat_index_base => [rocsparse_set_mat_index_base],
    get_mat_index_base => [rocsparse_get_mat_index_base],
    set_mat_type => [rocsparse_set_mat_type],
    get_mat_type => [rocsparse_get_mat_type],
    set_mat_fill_mode => [rocsparse_set_mat_fill_mode],
    get_mat_fill_mode => [rocsparse_get_mat_fill_mode],
    set_mat_diag_type => [rocsparse_set_mat_diag_type],
    get_mat_diag_type => [rocsparse_get_mat_diag_type],
    set_mat_storage_mode => [rocsparse_set_mat_storage_mode],
    get_mat_storage_mode => [rocsparse_get_mat_storage_mode],
    create_hyb_mat => [rocsparse_create_hyb_mat],
    copy_hyb_mat => [rocsparse_copy_hyb_mat],
    destroy_hyb_mat => [rocsparse_destroy_hyb_mat],
    create_mat_info => [rocsparse_create_mat_info],
    copy_mat_info => [rocsparse_copy_mat_info],
    destroy_mat_info => [rocsparse_destroy_mat_info],
    create_color_info => [rocsparse_create_color_info],
    copy_color_info => [rocsparse_copy_color_info],
    destroy_color_info => [rocsparse_destroy_color_info],
);

fn create_mat_descr(descr: Option<&mut rocsparse_mat_descr>) -> Result {
    *descr.ok_or(INVALID_POINTER)? = boxed(MatDescr::default());
    Ok(())
}

unsafe fn copy_mat_descr(dest: rocsparse_mat_descr, src: rocsparse_mat_descr) -> Result {
    ptr!(dest, src);
    ensure!(dest != src, INVALID_POINTER);
    // SAFETY: descriptors, the API's contract.
    unsafe { *(dest as *mut MatDescr) = *MatDescr::get(src)? };
    Ok(())
}

unsafe fn destroy_mat_descr(descr: rocsparse_mat_descr) -> Result {
    // SAFETY: made by `create_mat_descr`, the API's contract.
    unsafe { unbox::<MatDescr, _>(descr) };
    Ok(())
}

/// The descriptor `d` points at, for a setter.
unsafe fn descr_mut<'a>(d: rocsparse_mat_descr) -> Result<&'a mut MatDescr> {
    // SAFETY: the caller's.
    unsafe { obj(d, INVALID_POINTER) }
}

unsafe fn set_mat_index_base(descr: rocsparse_mat_descr, base: rocsparse_index_base) -> Result {
    // SAFETY: the API's contract.
    let d = unsafe { descr_mut(descr) }?;
    ensure!(base <= rocsparse_index_base_::rocsparse_index_base_one, INVALID_VALUE);
    d.base = base;
    Ok(())
}

/// A getter's answer: the field of the descriptor, or `default` when it is null (as rocSPARSE answers).
unsafe fn field(descr: rocsparse_mat_descr, f: impl Fn(&MatDescr) -> u32, default: u32) -> u32 {
    // SAFETY: the caller's.
    unsafe { MatDescr::get(descr) }.map_or(default, f)
}

unsafe fn get_mat_index_base(descr: rocsparse_mat_descr) -> rocsparse_index_base {
    // SAFETY: the API's contract.
    unsafe { field(descr, |d| d.base, rocsparse_index_base_::rocsparse_index_base_zero) }
}

unsafe fn set_mat_type(descr: rocsparse_mat_descr, mtype: rocsparse_matrix_type) -> Result {
    // SAFETY: the API's contract.
    let d = unsafe { descr_mut(descr) }?;
    ensure!(mtype <= rocsparse_matrix_type_::rocsparse_matrix_type_triangular, INVALID_VALUE);
    d.mtype = mtype;
    Ok(())
}

unsafe fn get_mat_type(descr: rocsparse_mat_descr) -> rocsparse_matrix_type {
    // SAFETY: the API's contract.
    unsafe { field(descr, |d| d.mtype, rocsparse_matrix_type_::rocsparse_matrix_type_general) }
}

unsafe fn set_mat_fill_mode(descr: rocsparse_mat_descr, fill: rocsparse_fill_mode) -> Result {
    // SAFETY: the API's contract.
    let d = unsafe { descr_mut(descr) }?;
    ensure!(fill <= rocsparse_fill_mode_::rocsparse_fill_mode_upper, INVALID_VALUE);
    d.fill = fill;
    Ok(())
}

unsafe fn get_mat_fill_mode(descr: rocsparse_mat_descr) -> rocsparse_fill_mode {
    // SAFETY: the API's contract.
    unsafe { field(descr, |d| d.fill, rocsparse_fill_mode_::rocsparse_fill_mode_lower) }
}

unsafe fn set_mat_diag_type(descr: rocsparse_mat_descr, diag: rocsparse_diag_type) -> Result {
    // SAFETY: the API's contract.
    let d = unsafe { descr_mut(descr) }?;
    ensure!(diag <= rocsparse_diag_type_::rocsparse_diag_type_unit, INVALID_VALUE);
    d.diag = diag;
    Ok(())
}

unsafe fn get_mat_diag_type(descr: rocsparse_mat_descr) -> rocsparse_diag_type {
    // SAFETY: the API's contract.
    unsafe { field(descr, |d| d.diag, rocsparse_diag_type_::rocsparse_diag_type_non_unit) }
}

unsafe fn set_mat_storage_mode(descr: rocsparse_mat_descr, storage: rocsparse_storage_mode) -> Result {
    // SAFETY: the API's contract.
    let d = unsafe { descr_mut(descr) }?;
    ensure!(storage <= rocsparse_storage_mode_::rocsparse_storage_mode_unsorted, INVALID_VALUE);
    d.storage = storage;
    Ok(())
}

unsafe fn get_mat_storage_mode(descr: rocsparse_mat_descr) -> rocsparse_storage_mode {
    // SAFETY: the API's contract.
    unsafe { field(descr, |d| d.storage, rocsparse_storage_mode_::rocsparse_storage_mode_sorted) }
}

fn create_hyb_mat(hyb: Option<&mut rocsparse_hyb_mat>) -> Result {
    *hyb.ok_or(INVALID_POINTER)? = boxed(HybMat::default());
    Ok(())
}

/// The size of one value of a rocSPARSE data type.
pub fn data_size(t: rocsparse_datatype) -> usize {
    use rocsparse_datatype_::*;
    match t {
        rocsparse_datatype_f16_r | rocsparse_datatype_bf16_r => 2,
        rocsparse_datatype_f64_r | rocsparse_datatype_f32_c => 8,
        rocsparse_datatype_f64_c => 16,
        rocsparse_datatype_i8_r | rocsparse_datatype_u8_r => 1,
        _ => 4,
    }
}

/// A copy of the device memory `src` holds (`bytes` of it), into `dst`'s when it has some, else into new memory.
fn copy_part(dst: &mut Option<DevMem>, src: &Option<DevMem>, bytes: usize) -> Result {
    let Some(s) = src else { return Ok(()) };
    let stream = std::ptr::null_mut();
    if dst.is_none() {
        *dst = Some(DevMem::new(stream, bytes)?);
    }
    let d = dst.as_ref().expect("allocated");
    copy(stream, d.as_ptr(), s.as_ptr(), bytes)?;
    sync(stream)
}

unsafe fn copy_hyb_mat(dest: rocsparse_hyb_mat, src: rocsparse_hyb_mat) -> Result {
    ptr!(dest, src);
    ensure!(dest != src, INVALID_POINTER);
    // SAFETY: distinct matrices, the API's contract.
    let (d, s) = unsafe { (HybMat::get(dest)?, HybMat::get(src)?) };
    let created = d.m != 0
        || d.n != 0
        || d.partition != rocsparse_hyb_partition_::rocsparse_hyb_partition_auto
        || d.ell_nnz != 0
        || d.ell_width != 0
        || d.ell_col_ind.is_some()
        || d.ell_val.is_some()
        || d.coo_nnz != 0
        || d.coo_row_ind.is_some()
        || d.coo_col_ind.is_some()
        || d.coo_val.is_some()
        || d.data_type != rocsparse_datatype_::rocsparse_datatype_f32_r;
    if created {
        let same = d.m == s.m
            && d.n == s.n
            && d.partition == s.partition
            && d.ell_width == s.ell_width
            && d.ell_nnz == s.ell_nnz
            && d.coo_nnz == s.coo_nnz
            && d.data_type == s.data_type;
        ensure!(same, INVALID_POINTER);
    }
    let t = data_size(s.data_type);
    let (ell, coo) = (s.ell_nnz as usize, s.coo_nnz as usize);
    copy_part(&mut d.ell_col_ind, &s.ell_col_ind, 4 * ell)?;
    copy_part(&mut d.ell_val, &s.ell_val, t * ell)?;
    copy_part(&mut d.coo_row_ind, &s.coo_row_ind, 4 * coo)?;
    copy_part(&mut d.coo_col_ind, &s.coo_col_ind, 4 * coo)?;
    copy_part(&mut d.coo_val, &s.coo_val, t * coo)?;
    d.m = s.m;
    d.n = s.n;
    d.partition = s.partition;
    d.ell_width = s.ell_width;
    d.ell_nnz = s.ell_nnz;
    d.coo_nnz = s.coo_nnz;
    d.data_type = s.data_type;
    Ok(())
}

unsafe fn destroy_hyb_mat(hyb: rocsparse_hyb_mat) -> Result {
    // SAFETY: made by `create_hyb_mat`, the API's contract.
    unsafe { unbox::<HybMat, _>(hyb) };
    Ok(())
}

fn create_mat_info(info: Option<&mut rocsparse_mat_info>) -> Result {
    *info.ok_or(INVALID_POINTER)? = boxed(MatInfo::default());
    Ok(())
}

/// The destination shares the source's analyses and takes its settings.
unsafe fn copy_mat_info(dest: rocsparse_mat_info, src: rocsparse_mat_info) -> Result {
    ptr!(dest, src);
    ensure!(dest != src, INVALID_POINTER);
    // SAFETY: distinct infos, the API's contract.
    let (d, s) = unsafe { (MatInfo::get(dest)?, MatInfo::get(src)?) };
    *d = s.clone();
    // rocSPARSE duplicates the triangular data on the null stream (rocsparse_auxiliary.cpp:1377-1388 and
    // rocsparse_mat_info.cpp:235-238 of ROCm 7.2.4): each zero pivot is the copy's own, so factorizations and solves
    // through one info leave the other's untouched. The analyses are read only once made, and are shared.
    let null = std::ptr::null_mut();
    let keys: Vec<String> = d.slots.iter().filter(|(_, v)| v.as_ref().is::<Pivot>()).map(|(k, _)| k.clone()).collect();
    for k in keys {
        let from = d.slot::<Pivot>(&k).expect("a pivot");
        let own = from.duplicate(null)?;
        d.set(&k, own);
    }
    sync(null)
}

unsafe fn destroy_mat_info(info: rocsparse_mat_info) -> Result {
    // SAFETY: made by `create_mat_info`, the API's contract.
    unsafe { unbox::<MatInfo, _>(info) };
    Ok(())
}

fn create_color_info(info: Option<&mut rocsparse_color_info>) -> Result {
    *info.ok_or(INVALID_POINTER)? = boxed(ColorInfo::default());
    Ok(())
}

unsafe fn copy_color_info(dest: rocsparse_color_info, src: rocsparse_color_info) -> Result {
    ptr!(dest, src);
    ensure!(dest != src, INVALID_POINTER);
    Ok(())
}

unsafe fn destroy_color_info(info: rocsparse_color_info) -> Result {
    // SAFETY: made by `create_color_info`, the API's contract.
    unsafe { unbox::<ColorInfo, _>(info) };
    Ok(())
}
