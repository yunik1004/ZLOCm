//! Sparse products and sums by rows on the kernels of `cu/extra.cu`: C = alpha * A * B + s1 * D1 + s2 * D2 over
//! CSR or BSR matrices, each term optional. The structure of C (its row offsets, then its sorted columns) comes
//! first; the values are then accumulated over that structure. The legacy `csrgemm`, `csrgeam`, `bsrgemm` and
//! `bsrgeam` and the generic `spgemm` and `spgeam` run on these.

use crate::core::*;
use crate::descr::Handle;
use crate::kernels;
use std::ffi::c_void;
use zlocm_kernels::args;

/// A matrix by rows for the kernels (`Src` of `cu/gen.cuh`): offsets (absent when null), indices, values, base.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Src {
    pub p: *const c_void,
    pub i: *const c_void,
    pub v: *const c_void,
    pub base: i64,
}

impl Src {
    /// No matrix.
    pub const NONE: Src = Src { p: std::ptr::null(), i: std::ptr::null(), v: std::ptr::null(), base: 0 };

    pub fn new<P, I, V>(p: *const P, i: *const I, v: *const V, base: u32) -> Self {
        Self { p: p.cast(), i: i.cast(), v: v.cast(), base: base as i64 }
    }
}

/// The offset and index types of the matrices: i32 and i32, i64 and i32, or i64 and i64.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ix {
    II,
    LI,
    LL,
}

impl Ix {
    /// The kernels' suffix.
    pub fn tag(self) -> &'static str {
        match self {
            Ix::II => "ii",
            Ix::LI => "li",
            Ix::LL => "ll",
        }
    }

    /// The pair of rocSPARSE index types (offsets, indices), `NOT_IMPLEMENTED` for others.
    pub fn of(row: u32, col: u32) -> Result<Self> {
        use zlocm_rocsparse_sys::rocsparse_indextype_::*;
        match (row, col) {
            (rocsparse_indextype_i32, rocsparse_indextype_i32) => Ok(Ix::II),
            (rocsparse_indextype_i64, rocsparse_indextype_i32) => Ok(Ix::LI),
            (rocsparse_indextype_i64, rocsparse_indextype_i64) => Ok(Ix::LL),
            (rocsparse_indextype_i32 | rocsparse_indextype_i64, _) => Err(NOT_IMPLEMENTED),
            _ => Err(INVALID_VALUE),
        }
    }

    /// Whether offsets are 64-bit.
    pub fn wide_offsets(self) -> bool {
        self != Ix::II
    }
}

/// The four terms of a product.
#[derive(Clone, Copy, Debug)]
pub struct Terms {
    pub a: Src,
    pub b: Src,
    pub d1: Src,
    pub d2: Src,
}

/// The gathering workspace: each row's offset into it, and the workspace.
fn workspace(h: &Handle, ix: Ix, m: i64, t: &Terms) -> Result<(DevMem, DevMem)> {
    let bound = DevMem::new(h.stream, 8 * m as usize)?;
    let bp = bound.as_ptr::<i64>();
    let Terms { a, b, d1, d2 } = *t;
    // SAFETY: the matrices hold the rows they are described with, the callers' contract.
    unsafe { h.launch(&kernels::extra, &format!("prod_bound_{}", ix.tag()), m as u64, &args![m, a, b, d1, d2, bp]) }?;
    let bounds = download(h.stream, bp, m as usize)?;
    let mut offs = Vec::with_capacity(m as usize);
    let mut total = 0i64;
    for b in bounds {
        offs.push(total);
        total += b;
    }
    Ok((DevMem::from_slice(h.stream, &offs)?, DevMem::new(h.stream, 8 * total.max(1) as usize)?))
}

/// The number of distinct columns of each of C's `m` rows.
pub fn row_counts(h: &Handle, ix: Ix, m: i64, t: &Terms) -> Result<Vec<i64>> {
    if m == 0 {
        return Ok(vec![]);
    }
    let (woff, w) = workspace(h, ix, m, t)?;
    let cnt = DevMem::new(h.stream, 8 * m as usize)?;
    let (wo, wp, cp) = (woff.as_ptr::<i64>(), w.as_ptr::<i64>(), cnt.as_ptr::<i64>());
    let (ci, cbase, cptr) = (std::ptr::null_mut::<c_void>(), 0i64, std::ptr::null::<c_void>());
    let Terms { a, b, d1, d2 } = *t;
    // SAFETY: as `workspace`; the workspace holds every row's gathered columns.
    unsafe {
        h.launch(
            &kernels::extra,
            &format!("prod_sym_{}", ix.tag()),
            m as u64,
            &args![m, a, b, d1, d2, wo, wp, cp, cptr, ci, cbase],
        )
    }?;
    download(h.stream, cp, m as usize)
}

/// C's row offsets from its rows' counts, with `base`, written to `cp` (offsets of `ix`'s type); returns C's
/// number of entries.
pub fn write_offsets(h: &Handle, ix: Ix, counts: &[i64], cp: *mut c_void, base: u32) -> Result<i64> {
    let mut offs = Vec::with_capacity(counts.len() + 1);
    let mut total = 0i64;
    offs.push(base as i64);
    for c in counts {
        total += c;
        offs.push(total + base as i64);
    }
    if ix.wide_offsets() {
        upload(h.stream, cp as *mut i64, &offs)?;
    } else {
        ensure!(total + (base as i64) <= i32::MAX as i64, INVALID_SIZE);
        let o: Vec<i32> = offs.iter().map(|&v| v as i32).collect();
        upload(h.stream, cp as *mut i32, &o)?;
    }
    Ok(total)
}

/// Writes C's sorted columns (with `cbase`) at its offsets `cp`.
pub fn write_cols(h: &Handle, ix: Ix, m: i64, t: &Terms, cp: *const c_void, ci: *mut c_void, cbase: u32) -> Result {
    if m == 0 {
        return Ok(());
    }
    let (woff, w) = workspace(h, ix, m, t)?;
    let (wo, wp, cnt) = (woff.as_ptr::<i64>(), w.as_ptr::<i64>(), std::ptr::null_mut::<i64>());
    let cbase = cbase as i64;
    let Terms { a, b, d1, d2 } = *t;
    // SAFETY: as `row_counts`; C's offsets and columns hold its structure.
    unsafe {
        h.launch(
            &kernels::extra,
            &format!("prod_sym_{}", ix.tag()),
            m as u64,
            &args![m, a, b, d1, d2, wo, wp, cnt, cp, ci, cbase],
        )
    }
}

/// C's values (blocks of `bd` x `bd`, column-major in a block when `dircol`) over its structure:
/// alpha * A * B + s1 * D1 + s2 * D2.
#[allow(clippy::too_many_arguments)]
pub fn write_values<T: Scalar>(
    h: &Handle,
    ix: Ix,
    m: i64,
    bd: i64,
    dircol: bool,
    t: &Terms,
    scal: [Scal<T>; 3],
    cp: *const c_void,
    ci: *const c_void,
    cbase: u32,
    c: *mut T,
) -> Result {
    write_stored(h, ix, m, bd, dircol, t, scal, cp, ci, cbase, T::T, c)
}

/// `write_values` for values stored as `S`, the kernel's value type letter `tag` (`s`, `d`, `c`, `z`; `h`: half and
/// `b`: brain float, both held as `u16` and computed in float).
#[allow(clippy::too_many_arguments)]
pub fn write_stored<S: Copy>(
    h: &Handle,
    ix: Ix,
    m: i64,
    bd: i64,
    dircol: bool,
    t: &Terms,
    scal: [Scal<S>; 3],
    cp: *const c_void,
    ci: *const c_void,
    cbase: u32,
    tag: &str,
    c: *mut S,
) -> Result {
    if m == 0 {
        return Ok(());
    }
    let [alpha, s1, s2] = scal;
    let (cbase, dircol) = (cbase as i64, dircol as i32);
    let Terms { a, b, d1, d2 } = *t;
    // SAFETY: as `write_cols`; the values hold the matrices' entries, of the kernel's type.
    unsafe {
        h.launch(
            &kernels::extra,
            &format!("prod_num_{tag}_{}", ix.tag()),
            m as u64,
            &args![m, bd, dircol, a, b, d1, d2, alpha, s1, s2, cp, ci, cbase, c],
        )
    }
}

/// A scalar for a term that is absent.
pub fn none<T: Scalar>() -> Scal<T> {
    Scal::value(T::zero())
}
