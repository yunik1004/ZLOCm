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

/// The parts of a product's buffer: C's offsets, each row's count, and a cursor for each of A's entries.
struct Work {
    offs: *mut i64,
    cnt: *mut i64,
    cur: *mut i64,
}

impl Work {
    fn of(ws: &mut Ws, m: i64, a_nnz: i64) -> Self {
        let offs = ws.take::<i64>(m as usize + 1);
        let cnt = ws.take::<i64>(m.max(1) as usize);
        let cur = ws.take::<i64>(a_nnz.max(1) as usize);
        Self { offs, cnt, cur }
    }
}

/// The bytes of a product's buffer for C's `m` rows and A's `a_nnz` entries (0 without a product), from the
/// dimensions alone.
pub fn buffer_bytes(m: i64, a_nnz: i64) -> usize {
    let mut ws = Ws::sizing();
    Work::of(&mut ws, m.max(0), a_nnz.max(0));
    ws.size()
}

/// Runs `prod_sym` over C's rows: counts into the work's counts when `ci` is null, else C's columns.
#[allow(clippy::too_many_arguments)]
fn sym(h: &Handle, ix: Ix, m: i64, t: &Terms, wk: &Work, cp: *const c_void, ci: *mut c_void, cbase: u32) -> Result {
    let (cur, cnt, cbase) = (wk.cur, wk.cnt, cbase as i64);
    let Terms { a, b, d1, d2 } = *t;
    // SAFETY: the matrices hold their rows; the work's parts the sizes `buffer_bytes` laid out; C's offsets and
    // columns hold its structure.
    unsafe {
        h.launch(
            &kernels::extra,
            &format!("prod_sym_{}", ix.tag()),
            m as u64,
            &args![m, a, b, d1, d2, cur, cnt, cp, ci, cbase],
        )
    }
}

/// C's row offsets (from 0) computed into `offs` (`m + 1` values, device memory) from its rows' distinct columns, in
/// the buffer `temp` (of `buffer_bytes`); returns C's number of entries, waited for.
pub fn offsets(h: &Handle, ix: Ix, m: i64, t: &Terms, temp: *mut c_void, offs: *mut i64) -> Result<i64> {
    if m == 0 {
        memset(h.stream, offs.cast(), 0, 8)?;
        return Ok(0);
    }
    ptr!(temp);
    let wk = Work::of(&mut Ws::new(temp), m, 0);
    sym(h, ix, m, t, &wk, std::ptr::null(), std::ptr::null_mut(), 0)?;
    scan_offsets(h, &kernels::extra, m, wk.cnt, offs)?;
    download1(h.stream, offs.wrapping_add(m as usize))
}

/// C's row offsets (with `base`) written to `cp` (offsets of `ix`'s type) from its rows' distinct columns, in the
/// buffer `temp` (of `buffer_bytes`); returns C's number of entries, waited for.
pub fn write_offsets(
    h: &Handle,
    ix: Ix,
    m: i64,
    t: &Terms,
    temp: *mut c_void,
    cp: *mut c_void,
    base: u32,
) -> Result<i64> {
    let offs = if m == 0 { h.scratch.as_ptr() } else { Work::of(&mut Ws::new(temp), m, 0).offs };
    let total = offsets(h, ix, m, t, temp, offs)?;
    if !ix.wide_offsets() {
        ensure!(total + (base as i64) <= i32::MAX as i64, INVALID_SIZE);
    }
    store_offsets(h, &kernels::extra, m + 1, offs, base as i64, cp, ix.wide_offsets())?;
    Ok(total)
}

/// The 32-bit row offsets (with `base`) of the sum of D1 and D2 (no product) written to `cp` without a buffer, and
/// C's number of entries to `nnz_c`: left on the device in device pointer mode, else waited for.
pub fn sum_offsets(h: &Handle, m: i64, t: &Terms, cp: *mut i32, base: u32, nnz_c: *mut i32) -> Result {
    let Terms { a, b, d1, d2 } = *t;
    let cbase = base as i64;
    let shape = zlocm_kernels::Shape { grid: (1, 1, 1), block: (1024, 1, 1), shared: 0 };
    // SAFETY: the matrices hold their rows; cp holds m + 1 offsets, the callers' contract.
    unsafe { h.launch_shape(&kernels::extra, "geam_rowptr_ii", shape, &args![m, a, b, d1, d2, cp, cbase]) }?;
    let last = cp.wrapping_add(m as usize);
    if h.device_scalars() {
        let one = zlocm_kernels::Shape { grid: (1, 1, 1), block: (1, 1, 1), shared: 0 };
        // SAFETY: `last` is C's last offset; `nnz_c` device memory in device pointer mode, the API's contract.
        unsafe { h.launch_shape(&kernels::extra, "count_out", one, &args![last, cbase, nnz_c]) }
    } else {
        let n = download1(h.stream, last)? as i64 - cbase;
        // SAFETY: a host pointer in host pointer mode, the API's contract.
        unsafe { nnz_c.write(n as i32) };
        Ok(())
    }
}

/// Writes C's sorted columns (with `cbase`) at its offsets `cp`, in the buffer `temp` (of `buffer_bytes`; none is
/// needed without a product). It runs on the device only.
#[allow(clippy::too_many_arguments)]
pub fn write_cols(
    h: &Handle,
    ix: Ix,
    m: i64,
    t: &Terms,
    temp: *mut c_void,
    cp: *const c_void,
    ci: *mut c_void,
    cbase: u32,
) -> Result {
    if m == 0 {
        return Ok(());
    }
    let wk = if t.a.p.is_null() && temp.is_null() {
        // A sum: no cursors.
        Work { offs: std::ptr::null_mut(), cnt: std::ptr::null_mut(), cur: std::ptr::null_mut() }
    } else {
        ptr!(temp);
        Work::of(&mut Ws::new(temp), m, 0)
    };
    sym(h, ix, m, t, &wk, cp, ci, cbase)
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
