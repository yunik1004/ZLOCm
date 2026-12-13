//! csritilu0: rocSPARSE 7.2.4's iterative incomplete LU factorization (Chow and Patel's fixed-point sweeps,
//! library/src/precond/itilu0/) on zlocm's kernels, each algorithm with rocSPARSE's own update scheme:
//! - default and async_inplace: L and U in the caller's array on A's pattern, each entry updated in place from the
//!   values at hand (rocsparse_csritilu0_async_inplace.cpp);
//! - async_split: the same on L, D and U split apart in the buffer (rocsparse_csritilu0x_async.cpp);
//! - sync_split: Jacobi sweeps between two copies of L, D and U (rocsparse_csritilu0x_sync.cpp);
//! - sync_split_fusion: up to 32 Jacobi sweeps per launch, each block of 1024 rows on its own
//!   (rocsparse_csritilu0x_sync_fusion.cpp).
//!
//! The buffer, of rocSPARSE's size, holds a header, the pattern's parts, rocSPARSE's convergence info (the matrix,
//! correction and residual norms, the options, the iterations allowed and made) with the histories, and the split
//! algorithms' values. Norms are max norms relative to max |A|.
#![allow(clippy::too_many_arguments)] // the C API's signatures and what they pass on

use crate::core::*;
use crate::descr::*;
use crate::kernels;
use crate::pivot::*;
use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_kernels::{Shape, args};
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    itilu0_buffer_size => [rocsparse_csritilu0_buffer_size],
    preprocess => [rocsparse_csritilu0_preprocess],
    compute => [rocsparse_scsritilu0_compute, rocsparse_dcsritilu0_compute, rocsparse_ccsritilu0_compute,
        rocsparse_zcsritilu0_compute],
    compute_ex => [rocsparse_scsritilu0_compute_ex, rocsparse_dcsritilu0_compute_ex,
        rocsparse_ccsritilu0_compute_ex, rocsparse_zcsritilu0_compute_ex],
    history => [rocsparse_scsritilu0_history, rocsparse_dcsritilu0_history, rocsparse_ccsritilu0_history,
        rocsparse_zcsritilu0_history],
);

const VERBOSE: i32 = 1;
const STOPPING: i32 = 2;
const NRM_CORR: i32 = 4;
const NRM_RESID: i32 = 8;
const HISTORY: i32 = 16;
const COO: i32 = 32;

/// The header's mark of a preprocessed buffer.
const MAGIC: u32 = 0x304c_5449;
/// The bytes the header takes.
const HEADER: usize = 112;
/// sizeof(buffer_layout_inplace_t) and sizeof(buffer_layout_contiguous_t), the headers of rocSPARSE's buffers.
const INPLACE_LAYOUT: usize = 112;
const SPLIT_LAYOUT: usize = 176;
/// The threads of a block of the sweeps, and the rows a block serves.
const BLOCK: u32 = 1024;
/// The sweeps of one launch of sync_split_fusion with norms (s_local_niter, sync_fusion.cpp:837).
const FUSED_SWEEPS: i32 = 32;

#[derive(Clone, Copy, PartialEq)]
enum Alg {
    InPlace,
    AsyncSplit,
    SyncSplit,
    Fusion,
}

fn alg_of(alg: rocsparse_itilu0_alg) -> Result<Alg> {
    use rocsparse_itilu0_alg_::*;
    Ok(match alg {
        rocsparse_itilu0_alg_default | rocsparse_itilu0_alg_async_inplace => Alg::InPlace,
        rocsparse_itilu0_alg_async_split => Alg::AsyncSplit,
        rocsparse_itilu0_alg_sync_split => Alg::SyncSplit,
        rocsparse_itilu0_alg_sync_split_fusion => Alg::Fusion,
        _ => return Err(INVALID_VALUE),
    })
}

/// The bytes of a value and of a norm for `datatype`; `None` for the valid types csritilu0 does not implement.
fn sizes(datatype: rocsparse_datatype) -> Result<Option<(usize, usize)>> {
    use rocsparse_datatype_::*;
    Ok(match datatype {
        rocsparse_datatype_f32_r => Some((4, 4)),
        rocsparse_datatype_f64_r => Some((8, 8)),
        rocsparse_datatype_f32_c => Some((8, 4)),
        rocsparse_datatype_f64_c => Some((16, 8)),
        rocsparse_datatype_f16_r
        | rocsparse_datatype_bf16_r
        | rocsparse_datatype_i8_r
        | rocsparse_datatype_u8_r
        | rocsparse_datatype_i32_r
        | rocsparse_datatype_u32_r => None,
        _ => return Err(INVALID_VALUE),
    })
}

fn align8(n: usize) -> usize {
    n.div_ceil(8) * 8
}

/// The bytes of rocSPARSE's itilu0x_info_t for norms of `rs` bytes: three norms and four integers, rounded up to a
/// norm (csritilu0x_driver.hpp:111-114).
fn info_size(rs: usize) -> usize {
    (rs * 3 + 16 - 1) / rs * rs + rs
}

/// The bytes of the correction and residual histories after the info: `nsweeps` norms each, for a norm the options
/// compute with the history option (itilu0x_convergence_info_t::size, csritilu0x_driver.hpp:124-152).
fn logs(options: i32, nsweeps: i32, rs: usize) -> (usize, usize) {
    let n = if options & HISTORY != 0 { nsweeps.max(0) as usize * rs } else { 0 };
    (if options & NRM_CORR != 0 { n } else { 0 }, if options & NRM_RESID != 0 { n } else { 0 })
}

/// rocSPARSE's WFSIZE: the lanes serving a row, by the mean entries per row (kernel_calculate_dispatch,
/// async_inplace.cpp:276-327), a wavefront of 64 past 64.
fn group(m: i32, nnz: i32) -> i32 {
    match (nnz / m).max(1) {
        1..=2 => 1,
        3..=4 => 2,
        5..=8 => 4,
        9..=16 => 8,
        17..=32 => 16,
        33..=64 => 32,
        _ => 64,
    }
}

/// The header at the start of a preprocessed buffer: offsets in bytes from the buffer's start, every array of
/// 32-bit integers 0-based. In place: `lptr` each row's first entry of a column >= the row, `uptr`, `ind`, `perm`
/// the strictly upper part by columns (offsets, rows, positions in A), `coo_row` each entry's row. Split: `lptr`
/// L's row offsets, `uptr` U's column offsets, `ind` L's columns then U's rows, `perm` the positions in A of L's,
/// U's and D's values, `x` those values.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
struct Header {
    magic: u32,
    split: u32,
    m: i32,
    nnz: i32,
    lnnz: i32,
    unnz: i32,
    /// Whether `coo_row` holds the entries' rows.
    coo: i32,
    _pad: i32,
    lptr: u64,
    uptr: u64,
    ind: u64,
    perm: u64,
    coo_row: u64,
    x: u64,
    /// The convergence info and what follows it, to the end of the buffer.
    info: u64,
    info_size: u64,
}

const _: () = assert!(size_of::<Header>() <= HEADER);

impl Header {
    /// The in-place layout, as buffer_layout_inplace_t::init orders it (async_inplace.cpp:871-895).
    fn inplace(m: i32, nnz: i32, unnz: i32, coo: bool) -> Self {
        let (m_, nnz_, unnz_) = (m as usize, nnz as usize, unnz as usize);
        let coo_row = HEADER;
        let lptr = coo_row + if coo { align8(4 * nnz_) } else { 0 };
        let uptr = lptr + align8(4 * m_);
        let ind = uptr + align8(4 * (m_ + 1));
        let perm = ind + align8(4 * unnz_);
        let info = perm + align8(4 * unnz_);
        Self {
            magic: MAGIC,
            m,
            nnz,
            lnnz: nnz - m - unnz,
            unnz,
            coo: coo as i32,
            lptr: lptr as u64,
            uptr: uptr as u64,
            ind: ind as u64,
            perm: perm as u64,
            coo_row: coo_row as u64,
            info: info as u64,
            ..Default::default()
        }
    }

    /// The split layout for values of `ds` bytes.
    fn split(m: i32, nnz: i32, ds: usize) -> Self {
        let (m_, nnz_) = (m as usize, nnz as usize);
        let lptr = HEADER;
        let uptr = lptr + 4 * (m_ + 1);
        let ind = uptr + 4 * (m_ + 1);
        let perm = ind + 4 * nnz_;
        let x = perm + 4 * nnz_;
        let info = align8(x + ds * nnz_);
        Self {
            magic: MAGIC,
            split: 1,
            m,
            nnz,
            lptr: lptr as u64,
            uptr: uptr as u64,
            ind: ind as u64,
            perm: perm as u64,
            x: x as u64,
            info: info as u64,
            ..Default::default()
        }
    }
}

/// `b` advanced by `offset` bytes.
fn at<P>(b: *mut u8, offset: u64) -> *mut P {
    b.wrapping_add(offset as usize).cast()
}

/// The header of a preprocessed buffer; `INVALID_VALUE` when the buffer holds none.
fn header(h: &Handle, buffer: *mut c_void, buffer_size: usize) -> Result<Header> {
    ensure!(buffer_size >= HEADER, INVALID_SIZE);
    let hd = download1(h.stream, buffer.cast::<Header>().cast_const())?;
    ensure!(hd.magic == MAGIC && hd.info.saturating_add(hd.info_size) <= buffer_size as u64, INVALID_VALUE);
    Ok(hd)
}

/// rocSPARSE's convergence info (itilu0x_info_t) at `p`, norms of type `R`, the histories after it.
struct Info<R> {
    p: *mut u8,
    nsweeps: i32,
    options: i32,
    _r: std::marker::PhantomData<R>,
}

impl<R> Info<R> {
    fn new(p: *mut u8, options: i32, nsweeps: i32) -> Self {
        Self { p, nsweeps, options, _r: std::marker::PhantomData }
    }
    fn matrix(&self) -> *mut R {
        self.p.cast()
    }
    fn corr(&self) -> *mut R {
        self.matrix().wrapping_add(1)
    }
    fn resid(&self) -> *mut R {
        self.matrix().wrapping_add(2)
    }
    /// options, nmaxiter, local_iter, iter.
    fn ints(&self) -> *mut i32 {
        self.p.wrapping_add(3 * size_of::<R>()).cast()
    }
    fn local_iter(&self) -> *mut i32 {
        self.ints().wrapping_add(2)
    }
    fn iter(&self) -> *mut i32 {
        self.ints().wrapping_add(3)
    }
    /// The correction and residual histories.
    fn log_corr(&self) -> *mut R {
        self.p.wrapping_add(info_size(size_of::<R>())).cast()
    }
    fn log_resid(&self) -> *mut R {
        let (corr, _) = logs(self.options, self.nsweeps, size_of::<R>());
        self.log_corr().cast::<u8>().wrapping_add(corr).cast()
    }
    /// The bytes of the info and its histories.
    fn size(&self) -> usize {
        let (c, r) = logs(self.options, self.nsweeps, size_of::<R>());
        info_size(size_of::<R>()) + c + r
    }
    /// Records the options and the iterations allowed (itilu0x_convergence_info_t::init).
    fn init(&self, h: &Handle) -> Result {
        upload(h.stream, self.ints(), &[self.options, self.nsweeps])
    }
}

/// The norms' real type, in which rocSPARSE's stopping rules evaluate.
trait Norm:
    Scalar + PartialOrd + std::ops::Sub<Output = Self> + std::ops::Mul<Output = Self> + std::ops::Div<Output = Self>
{
    /// tol_increment of the stagnation rule.
    const INCREMENT: Self;
    const TEN: Self;
    fn magnitude(self) -> Self;
    fn infinite(self) -> bool;
    fn nan(self) -> bool;
}

impl Norm for f32 {
    const INCREMENT: f32 = 1.0e-5;
    const TEN: f32 = 10.0;
    fn magnitude(self) -> Self {
        self.abs()
    }
    fn infinite(self) -> bool {
        self.is_infinite()
    }
    fn nan(self) -> bool {
        self.is_nan()
    }
}

impl Norm for f64 {
    const INCREMENT: f64 = 1.0e-15;
    const TEN: f64 = 10.0;
    fn magnitude(self) -> Self {
        self.abs()
    }
    fn infinite(self) -> bool {
        self.is_infinite()
    }
    fn nan(self) -> bool {
        self.is_nan()
    }
}

/// rocSPARSE's verbose report of an iteration (option 1), written to standard output as its `std::cout` lines: the
/// column names, then the iteration's values, each right-aligned in 16 characters (`std::setw(16)`), the norms as
/// `std::ostream` writes them.
fn report(names: &[&str], values: &[String]) {
    use std::io::Write;
    let line = |v: &mut dyn Iterator<Item = String>| v.map(|x| format!("{x:>16}")).collect::<String>();
    let text = format!("{}\n{}\n", line(&mut names.iter().map(|n| n.to_string())), line(&mut values.iter().cloned()));
    let mut out = std::io::stdout().lock();
    // A report that cannot be written is dropped, as a failed `std::cout` write is.
    let _ = out.write_all(text.as_bytes()).and_then(|()| out.flush());
}

/// A norm as `std::ostream` writes it.
fn g<R: Norm>(v: R) -> String {
    fmt_g(v.re())
}

/// The rate rocSPARSE reports, |v - prev| / v in the norms' type, computed at run time (0 / 0 is the processor's
/// NaN, as in rocSPARSE's build).
fn rate<R: Norm>(v: R, prev: R) -> String {
    g(std::hint::black_box((v - prev).magnitude()) / std::hint::black_box(v))
}

/// What a stopping check decides.
#[derive(PartialEq)]
enum Stop {
    Go,
    Converged,
    ZeroPivot,
}

/// The rules of a stopping check.
struct Rules {
    /// A norm that is not a number is a zero pivot too (else only an infinite one).
    nan: bool,
    /// The first iteration that may converge by `tol`.
    from: i32,
    /// The in-place stagnation rule: |v - prev| < increment v and v < 1e-5 (else <= and v <= 10 tol).
    inplace: bool,
}

/// rocSPARSE's stopping check of iteration `iter` with norm `v` after `prev`: a zero pivot when `v` is infinite (or
/// not a number), converged when `v <= tol`, or when it stagnates after four iterations.
fn check<R: Norm>(v: R, prev: R, tol: R, iter: i32, rules: &Rules) -> Stop {
    if v.infinite() || (rules.nan && v.nan()) {
        return Stop::ZeroPivot;
    }
    if v <= tol && iter >= rules.from {
        return Stop::Converged;
    }
    let d = (v - prev).magnitude();
    let stagnates = if rules.inplace {
        d < R::INCREMENT * v && v.re() < 1.0e-5
    } else {
        d <= R::INCREMENT * v && v <= tol * R::TEN
    };
    if iter > 3 && stagnates { Stop::Converged } else { Stop::Go }
}

/// Launches `name` of cu/prec.cu over `blocks` blocks of BLOCK threads.
///
/// # Safety
/// `args` are the kernel's parameters.
unsafe fn launch_blocks(h: &Handle, name: &str, blocks: i64, args: &[*const c_void]) -> Result {
    let shape = Shape::linear(blocks.max(1) as u64 * u64::from(BLOCK), BLOCK);
    // SAFETY: the caller's.
    unsafe { h.launch_shape(&kernels::prec, name, shape, args) }
}

/// Blocks of BLOCK threads for `n` items.
fn blocks(n: i64) -> i64 {
    (n - 1) / i64::from(BLOCK) + 1
}

/// `nrm` = max(`nrm`, max |x| (with y: |x - y|) / nrm0) over `n` values (nrm0 null: not divided).
fn nrm<T: Scalar>(h: &Handle, n: i64, x: *const T, y: *const T, nrm: *mut T::Real, nrm0: *const T::Real) -> Result {
    let name = format!("itl_nrm_{}", T::T);
    // SAFETY: x and y (unless null) hold n values; nrm and nrm0 (unless null) one.
    unsafe { launch_blocks(h, &name, blocks(n), &args![n, x, y, nrm, nrm0]) }
}

/// `nrm` = max |val| over `n` values, rocSPARSE's nrminf.
fn matrix_norm<T: Scalar>(h: &Handle, n: i64, val: *const T, p: *mut T::Real) -> Result {
    memset(h.stream, p.cast(), 0, size_of::<T::Real>())?;
    nrm::<T>(h, n, val, std::ptr::null(), p, std::ptr::null())
}

/// Runs itl_count over the pattern: [entries right of the diagonal, diagonal entries, rows without one].
fn count(
    h: &Handle,
    m: i32,
    ptr: *const i32,
    ind: *const i32,
    base: i32,
    lout: *mut i32,
    split: bool,
    ucnt: *mut i32,
) -> Result<[i32; 3]> {
    let c = h.scratch.as_ptr::<i32>();
    upload(h.stream, c, &[0i32; 3])?;
    let (n, s) = (m as i64, split as i32);
    // SAFETY: the pattern holds what m says; lout (unless null) m values, ucnt (unless null) m + 1, c three.
    unsafe { h.launch(&kernels::prec, "itl_count", n as u64, &args![n, ptr, ind, base, lout, s, ucnt, c]) }?;
    let v = download(h.stream, c.cast_const(), 3)?;
    Ok([v[0], v[1], v[2]])
}

/// `v[0..n)` to its exclusive prefix sums, `v[n]` the total.
fn scan(h: &Handle, n: i64, v: *mut i32) -> Result {
    // SAFETY: v holds n + 1 values.
    unsafe { h.launch_shape(&kernels::prec, "itl_scan", Shape::linear(1024, 1024), &args![n, v]) }
}

/// The columns of U by rows (uptr from itl_count's counts): offsets, rows and positions in A, each column in
/// increasing row; with `l` = (lptr, lind, lperm, dperm) also L by rows and D's positions; with `coo` each entry's
/// row.
fn fill_parts(
    h: &Handle,
    m: i32,
    ptr: *const i32,
    ind: *const i32,
    base: i32,
    l: [*mut i32; 4],
    (uptr, uind, uperm): (*mut i32, *mut i32, *mut i32),
    coo: *mut i32,
) -> Result {
    let n = m as i64;
    scan(h, n, uptr)?;
    if !l[0].is_null() {
        scan(h, n, l[0])?;
    }
    let [lptr, lind, lperm, dperm] = l;
    let a = args![n, ptr, ind, base, lptr, lind, lperm, dperm, uptr, uind, uperm, coo];
    // SAFETY: the arrays hold what the counts say.
    unsafe { h.launch(&kernels::prec, "itl_fill", n as u64, &a) }?;
    // SAFETY: uptr holds m + 1 values, uind and uperm what it says.
    unsafe { h.launch_shape(&kernels::prec, "itl_shift", Shape::linear(1024, 1024), &args![n, uptr]) }?;
    // SAFETY: as above.
    unsafe { h.launch(&kernels::prec, "itl_sort", n as u64, &args![n, uptr, uind, uperm]) }
}

unsafe fn itilu0_buffer_size(
    handle: rocsparse_handle,
    alg: rocsparse_itilu0_alg,
    options: rocsparse_int,
    nmaxiter: rocsparse_int,
    m: rocsparse_int,
    nnz: rocsparse_int,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    base: rocsparse_index_base,
    datatype: rocsparse_datatype,
    buffer_size: *mut usize,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    let alg = alg_of(alg)?;
    ensure!(options >= 0, INVALID_VALUE);
    ensure!(nmaxiter >= 0, INVALID_VALUE);
    size!(m, nnz);
    arr!(m, ptr);
    arr!(nnz, ind);
    ensure!(base <= 1, INVALID_VALUE);
    let sz = sizes(datatype)?;
    ptr!(buffer_size);
    let size = if m == 0 {
        0
    } else {
        ensure!(nnz != 0, ZERO_PIVOT);
        let (m_, nnz_) = (m as usize, nnz as usize);
        if alg == Alg::InPlace {
            // async_inplace.cpp:1289-1341: the layout's arrays (U's size counted on the device), then the info.
            let [unnz, ..] = count(h, m, ptr, ind, base as i32, null_mut(), false, null_mut())?;
            let (_, rs) = sz.ok_or(NOT_IMPLEMENTED)?;
            let (lc, lr) = logs(options, nmaxiter, rs);
            let coo = if options & COO != 0 { align8(4 * nnz_) } else { 0 };
            INPLACE_LAYOUT
                + align8(4 * m_)
                + align8(4 * (m_ + 1))
                + 2 * align8(4 * unnz as usize)
                + coo
                + info_size(rs)
                + lc
                + lr
        } else {
            // sync_split.cpp:98-173: the layout, the values, L's and U's offsets and indices, the permutation, then
            // the larger of the splitting's scratch and the info (with sync_split and sync_split_fusion a second
            // copy of the values).
            let (ds, rs) = sz.ok_or(NOT_IMPLEMENTED)?;
            let (lc, lr) = logs(options, nmaxiter, rs);
            let next = if alg == Alg::AsyncSplit { 0 } else { ds * nnz_ };
            SPLIT_LAYOUT
                + ds * nnz_
                + 8
                + 8 * (m_ + 1)
                + 8 * nnz_
                + (4 * (m_ + 1) + 4 * nnz_).max(info_size(rs) + lc + lr + next)
        }
    };
    // SAFETY: a host pointer, the API's contract.
    unsafe { buffer_size.write(size) };
    Ok(())
}

/// Splits the pattern into the buffer: a zero pivot when the diagonal entries are not one per row (the in-place
/// count of async_inplace.cpp:1384, nnz != m + lnnz + unnz of sync_split.cpp:255).
unsafe fn preprocess(
    handle: rocsparse_handle,
    alg: rocsparse_itilu0_alg,
    options: rocsparse_int,
    nmaxiter: rocsparse_int,
    m: rocsparse_int,
    nnz: rocsparse_int,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    base: rocsparse_index_base,
    datatype: rocsparse_datatype,
    buffer_size: usize,
    buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    let alg = alg_of(alg)?;
    ensure!(options >= 0, INVALID_VALUE);
    ensure!(nmaxiter >= 0, INVALID_VALUE);
    size!(m, nnz);
    arr!(m, ptr);
    arr!(nnz, ind);
    ensure!(base <= 1, INVALID_VALUE);
    let sz = sizes(datatype)?;
    arr!(buffer_size, buffer);
    if m == 0 {
        return Ok(());
    }
    ensure!(nnz != 0, ZERO_PIVOT);
    let (b, base) = (buffer.cast::<u8>(), base as i32);
    let mut hd = if alg == Alg::InPlace {
        let [unnz, ndiag, missing] = count(h, m, ptr, ind, base, null_mut(), false, null_mut())?;
        ensure!(ndiag == m && missing == 0, ZERO_PIVOT);
        let hd = Header::inplace(m, nnz, unnz, options & COO != 0);
        ensure!(buffer_size as u64 >= hd.info, INVALID_SIZE);
        let uptr = at::<i32>(b, hd.uptr);
        memset(h.stream, uptr.cast(), 0, 4 * (m as usize + 1))?;
        count(h, m, ptr, ind, base, at(b, hd.lptr), false, uptr)?;
        let coo = if hd.coo != 0 { at(b, hd.coo_row) } else { null_mut() };
        let none = [null_mut(); 4];
        fill_parts(h, m, ptr, ind, base, none, (uptr, at(b, hd.ind), at(b, hd.perm)), coo)?;
        hd
    } else {
        let mut hd = Header::split(m, nnz, sz.map_or(0, |s| s.0));
        ensure!(buffer_size as u64 >= hd.info, INVALID_SIZE);
        let (lptr, uptr) = (at::<i32>(b, hd.lptr), at::<i32>(b, hd.uptr));
        memset(h.stream, uptr.cast(), 0, 4 * (m as usize + 1))?;
        let [unnz, ndiag, missing] = count(h, m, ptr, ind, base, lptr, true, uptr)?;
        ensure!(ndiag == m && missing == 0, ZERO_PIVOT);
        (hd.lnnz, hd.unnz) = (nnz - m - unnz, unnz);
        let (ind_, perm) = (at::<i32>(b, hd.ind), at::<i32>(b, hd.perm));
        let (l, u) = (hd.lnnz as usize, unnz as usize);
        let lparts = [lptr, ind_, perm, perm.wrapping_add(l + u)];
        fill_parts(h, m, ptr, ind, base, lparts, (uptr, ind_.wrapping_add(l), perm.wrapping_add(l)), null_mut())?;
        hd
    };
    hd.info_size = buffer_size as u64 - hd.info;
    upload(h.stream, buffer.cast::<Header>(), &[hd])
}

unsafe fn compute<T: Scalar>(
    handle: rocsparse_handle,
    alg: rocsparse_itilu0_alg,
    options: rocsparse_int,
    nmaxiter: *mut rocsparse_int,
    tol: T::Real,
    m: rocsparse_int,
    nnz: rocsparse_int,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    val: *const T,
    ilu0: *mut T,
    base: rocsparse_index_base,
    buffer_size: usize,
    buffer: *mut c_void,
) -> Result
where
    T::Real: Norm,
{
    // SAFETY: the API's contract.
    unsafe {
        compute_ex(handle, alg, options, nmaxiter, 0, tol, m, nnz, ptr, ind, val, ilu0, base, buffer_size, buffer)
    }
}

/// What every algorithm's iterations use.
struct Run<'a, T: Scalar> {
    h: &'a Handle,
    hd: Header,
    b: *mut u8,
    options: i32,
    nfreeiter: i32,
    tol: T::Real,
    m: i64,
    nnz: i64,
    ptr: *const i32,
    ind: *const i32,
    val: *const T,
    base: i32,
    wf: i32,
}

/// Iterates from the factors `ilu0` holds (L strictly lower with a unit diagonal, U upper, on A's pattern), each
/// algorithm as rocSPARSE does; with the stopping criterion `*nmaxiter` becomes the iterations made once converged
/// or at a zero pivot.
unsafe fn compute_ex<T: Scalar>(
    handle: rocsparse_handle,
    alg: rocsparse_itilu0_alg,
    options: rocsparse_int,
    nmaxiter: *mut rocsparse_int,
    nfreeiter: rocsparse_int,
    tol: T::Real,
    m: rocsparse_int,
    nnz: rocsparse_int,
    ptr: *const rocsparse_int,
    ind: *const rocsparse_int,
    val: *const T,
    ilu0: *mut T,
    base: rocsparse_index_base,
    buffer_size: usize,
    buffer: *mut c_void,
) -> Result
where
    T::Real: Norm,
{
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    let alg = alg_of(alg)?;
    ensure!(options >= 0, INVALID_VALUE);
    ptr!(nmaxiter);
    size!(nfreeiter);
    // A tolerance that is not a number passes, as rocSPARSE checks tol < 0.
    ensure!(tol.partial_cmp(&T::Real::default()) != Some(std::cmp::Ordering::Less), INVALID_VALUE);
    size!(m, nnz);
    arr!(m, ptr);
    arr!(nnz, ind, val, ilu0);
    ensure!(base <= 1, INVALID_VALUE);
    arr!(buffer_size, buffer);
    if m == 0 || nnz == 0 {
        // SAFETY: a host pointer, the API's contract.
        unsafe { nmaxiter.write(0) };
        return if m == 0 { Ok(()) } else { Err(ZERO_PIVOT) };
    }
    let hd = header(h, buffer, buffer_size)?;
    ensure!(hd.m == m && hd.nnz == nnz && (hd.split != 0) == (alg != Alg::InPlace), INVALID_VALUE);
    let r = Run::<T> {
        h,
        hd,
        b: buffer.cast(),
        options,
        nfreeiter,
        tol,
        m: m as i64,
        nnz: nnz as i64,
        ptr,
        ind,
        val,
        base: base as i32,
        wf: group(m, nnz),
    };
    // SAFETY: a host pointer, the API's contract.
    let mut iters = unsafe { *nmaxiter };
    let result = if alg == Alg::InPlace { r.inplace(&mut iters, ilu0) } else { r.split(alg, &mut iters, ilu0) };
    // SAFETY: as above.
    unsafe { nmaxiter.write(iters) };
    result
}

impl<T: Scalar> Run<'_, T>
where
    T::Real: Norm,
{
    /// The convergence info for `nsweeps` iterations, `extra` bytes after it; `INVALID_SIZE` when the buffer lacks
    /// the room.
    fn info(&self, nsweeps: i32, extra: usize) -> Result<Info<T::Real>> {
        let info = Info::new(at(self.b, self.hd.info), self.options, nsweeps);
        ensure!((info.size() + extra) as u64 <= self.hd.info_size, INVALID_SIZE);
        Ok(info)
    }

    /// Records the iterations made: `iters` when converged, else the iterations allowed.
    fn finish(&self, info: &Info<T::Real>, converged: bool, iters: i32) -> Result {
        upload(self.h.stream, info.iter(), &[if converged { iters } else { info.nsweeps }])
    }

    /// Appends the norm at `p` to the history at `log`, entry `iter`.
    fn log(&self, log: *mut T::Real, iter: i32, p: *const T::Real) -> Result {
        if self.options & HISTORY == 0 {
            return Ok(());
        }
        copy(self.h.stream, log.wrapping_add(iter as usize).cast(), p.cast(), size_of::<T::Real>())
    }

    /// async_inplace (csritilu0_driver_t<async_inplace>::compute, async_inplace.cpp:1540-1643): without the
    /// residual option nmaxiter (1 + nfreeiter) sweeps and nothing recorded; with it, per iteration nfreeiter
    /// sweeps and one that measures the residual, the stopping rules of compute_iter::run (:552-758).
    fn inplace(&self, iters: &mut i32, lu: *mut T) -> Result {
        let (h, hd, t) = (self.h, &self.hd, T::T);
        let name = format!("itl_inplace_{t}");
        let coo = if hd.coo != 0 && self.options & COO != 0 { at::<i32>(self.b, hd.coo_row) } else { null_mut() };
        let grid = if coo.is_null() { blocks(self.m) } else { (self.nnz - 1) / (i64::from(BLOCK) * 64) + 1 };
        let (lend, uptr, uind, uperm) = (
            at::<i32>(self.b, hd.lptr),
            at::<i32>(self.b, hd.uptr),
            at::<i32>(self.b, hd.ind),
            at::<i32>(self.b, hd.perm),
        );
        let (n, nz, ptr, ind, val, base, wf) = (self.m, self.nnz, self.ptr, self.ind, self.val, self.base, self.wf);
        let sweep = |nrm: *mut T::Real, nrm0: *const T::Real| -> Result {
            let a = args![n, nz, ptr, ind, val, base, lend, uptr, uind, uperm, coo, wf, lu, nrm, nrm0];
            // SAFETY: the pattern holds what m and nnz say, the parts what the header says; nrm and nrm0 null or
            // in the buffer.
            unsafe { launch_blocks(h, &name, grid, &a) }
        };
        if self.options & NRM_RESID == 0 {
            let sweeps = i64::from(*iters) * (1 + i64::from(self.nfreeiter));
            for _ in 0..sweeps {
                sweep(null_mut(), std::ptr::null())?;
            }
            return Ok(());
        }
        let info = self.info(*iters, 0)?;
        info.init(h)?;
        matrix_norm(h, nz, val, info.matrix())?;
        let rules = Rules { nan: false, from: 0, inplace: true };
        let (stopping, nrm0) = (self.options & STOPPING != 0, info.matrix().cast_const());
        let verbose = self.options & VERBOSE != 0;
        let mut prev = T::Real::default();
        let mut converged = false;
        for iter in 0..info.nsweeps {
            for _ in 0..self.nfreeiter {
                sweep(null_mut(), std::ptr::null())?;
            }
            memset(h.stream, info.resid().cast(), 0, size_of::<T::Real>())?;
            sweep(info.resid(), nrm0)?;
            self.log(info.log_resid(), iter, info.resid())?;
            if !stopping && !verbose {
                continue;
            }
            let v = download1(h.stream, info.resid().cast_const())?;
            if verbose {
                report(&["iter", "residual", "rate"], &[iter.to_string(), g(v), rate(v, prev)]);
            }
            if stopping {
                match check(v, prev, self.tol, iter, &rules) {
                    Stop::ZeroPivot => {
                        *iters = iter + 1;
                        self.finish(&info, true, *iters)?;
                        return Err(ZERO_PIVOT);
                    }
                    Stop::Converged => {
                        *iters = iter + 1;
                        converged = true;
                        break;
                    }
                    Stop::Go => {}
                }
            }
            prev = v;
        }
        self.finish(&info, converged, *iters)
    }

    /// The split algorithms (csritilu0_driver_t<sync_split>::compute, sync_split.cpp:386-484): the values gathered
    /// from `lu` into L, U and D, iterated, and scattered back unless the iterations fail.
    fn split(&self, alg: Alg, iters: &mut i32, lu: *mut T) -> Result {
        let (h, hd, t) = (self.h, &self.hd, T::T);
        let ds = size_of::<T>();
        ensure!(hd.x + (self.nnz as u64) * ds as u64 <= hd.info, INVALID_VALUE);
        let (x, perm) = (at::<T>(self.b, hd.x), at::<i32>(self.b, hd.perm));
        let (nz, name) = (self.nnz, format!("itl_permute_{t}"));
        let (gather, scatter) = (0i32, 1i32);
        // SAFETY: perm holds nnz positions in lu; x nnz values.
        unsafe { h.launch(&kernels::prec, &name, nz as u64, &args![nz, perm, lu, x, gather]) }?;
        match alg {
            Alg::AsyncSplit => self.async_split(iters, x)?,
            Alg::SyncSplit => self.sync_split(iters, x)?,
            _ => self.fused(iters, x)?,
        }
        // SAFETY: as above.
        unsafe { h.launch(&kernels::prec, &name, nz as u64, &args![nz, perm, x, lu, scatter]) }
    }

    /// The pattern and parts of the split kernels' parameters, as their ITL_SPLIT_P.
    fn split_args(&self) -> (i64, *const i32, *const i32, *const T, i32, [*const i32; 4], i32, i32, i32) {
        let (b, hd) = (self.b, &self.hd);
        let (ind, l) = (at::<i32>(b, hd.ind).cast_const(), hd.lnnz as usize);
        let parts = [at::<i32>(b, hd.lptr).cast_const(), ind, at::<i32>(b, hd.uptr).cast_const(), ind.wrapping_add(l)];
        (self.m, self.ptr, self.ind, self.val, self.base, parts, hd.lnnz, hd.unnz, self.wf)
    }

    /// async_split (csritilu0x_driver_t<async_split>::compute, async.cpp:596-840): per iteration nfreeiter in-place
    /// sweeps and one that measures the residual (with its option) before each update.
    fn async_split(&self, iters: &mut i32, x: *mut T) -> Result {
        let h = self.h;
        let resid = self.options & NRM_RESID != 0;
        let info = self.info(*iters, 0)?;
        info.init(h)?;
        if resid {
            matrix_norm(h, self.nnz, self.val, info.matrix())?;
        }
        let name = format!("itl_async_{}", T::T);
        let (m, ptr, ind, a, base, [lptr, lind, uptr, uind], lnnz, unnz, wf) = self.split_args();
        let nrm0 = info.matrix().cast_const();
        let sweep = |nrm: *mut T::Real| -> Result {
            let args = args![m, ptr, ind, a, base, lptr, lind, uptr, uind, lnnz, unnz, wf, x, nrm, nrm0];
            // SAFETY: the parts as the header says, x their values; nrm null or in the buffer.
            unsafe { launch_blocks(h, &name, blocks(m), &args) }
        };
        let rules = Rules { nan: false, from: 0, inplace: false };
        let (stopping, verbose) = (self.options & STOPPING != 0, self.options & VERBOSE != 0);
        let mut prev = T::Real::default();
        let mut converged = false;
        for iter in 0..info.nsweeps {
            for _ in 0..self.nfreeiter {
                sweep(null_mut())?;
            }
            let mut v = T::Real::default();
            if resid {
                memset(h.stream, info.resid().cast(), 0, size_of::<T::Real>())?;
                sweep(info.resid())?;
                self.log(info.log_resid(), iter, info.resid())?;
                if stopping || verbose {
                    v = download1(h.stream, info.resid().cast_const())?;
                }
            } else {
                sweep(null_mut())?;
            }
            if verbose {
                if resid {
                    report(&["iter", "residual", "rate"], &[iter.to_string(), g(v), rate(v, prev)]);
                } else {
                    report(&["iter"], &[iter.to_string()]);
                }
            }
            if stopping {
                match check(v, prev, self.tol, iter, &rules) {
                    Stop::ZeroPivot => {
                        *iters = iter + 1;
                        self.finish(&info, true, *iters)?;
                        return Err(ZERO_PIVOT);
                    }
                    Stop::Converged => {
                        *iters = iter + 1;
                        converged = true;
                        break;
                    }
                    Stop::Go => {}
                }
            }
            if resid {
                prev = v;
            }
        }
        self.finish(&info, converged, *iters)
    }

    /// The norm the stopping rules of the synchronous algorithms take: the larger of the residual and the
    /// correction, else the one computed.
    /// Returns it with the norms it comes from: (indicator, correction, residual).
    fn indicator(&self, info: &Info<T::Real>) -> Result<(T::Real, T::Real, T::Real)> {
        let (corr, resid) = (self.options & NRM_CORR != 0, self.options & NRM_RESID != 0);
        let s = self.h.stream;
        let c = if corr { download1(s, info.corr().cast_const())? } else { T::Real::default() };
        let r = if resid { download1(s, info.resid().cast_const())? } else { T::Real::default() };
        let v = if corr && resid {
            if r < c { c } else { r }
        } else if corr {
            c
        } else {
            r
        };
        Ok((v, c, r))
    }

    /// The verbose report of a synchronous iteration (sync.cpp:973-1000, sync_fusion.cpp:1096-1126): the
    /// launch's own sweeps first for the fused algorithm, the norms computed, the indicator and its rate.
    fn report_sync(&self, liter: Option<i32>, iter: i32, (v, c, r): (T::Real, T::Real, T::Real), prev: T::Real) {
        let (corr, resid) = (self.options & NRM_CORR != 0, self.options & NRM_RESID != 0);
        let (mut names, mut values) = (Vec::new(), Vec::new());
        if let Some(l) = liter {
            names.push("liter");
            values.push(l.to_string());
        }
        names.push("iter");
        values.push(iter.to_string());
        if corr {
            names.push("corr");
            values.push(g(c));
        }
        if resid {
            names.push("residual");
            values.push(g(r));
        }
        names.extend(["val", "rate"]);
        values.extend([g(v), rate(v, prev)]);
        report(&names, &values);
    }

    /// sync_split (csritilu0x_driver_t<sync_split>::compute, sync.cpp:688-1051): Jacobi sweeps between x and a
    /// second copy, the two exchanged after each sweep; per iteration nfreeiter sweeps, the residual of the
    /// current values (with its option), one more sweep and its correction (with its option). The values scattered
    /// back are those in x: after an odd number of sweeps the last but one, as rocSPARSE exchanges only its own
    /// pointers.
    fn sync_split(&self, iters: &mut i32, x: *mut T) -> Result {
        let h = self.h;
        let (corr, resid) = (self.options & NRM_CORR != 0, self.options & NRM_RESID != 0);
        let info = self.info(*iters, self.nnz as usize * size_of::<T>())?;
        info.init(h)?;
        if corr || resid {
            matrix_norm(h, self.nnz, self.val, info.matrix())?;
        }
        let next = info.p.wrapping_add(info.size()).cast::<T>();
        let (sweep_name, resid_name) = (format!("itl_sweep_{}", T::T), format!("itl_resid_{}", T::T));
        let (m, ptr, ind, a, base, [lptr, lind, uptr, uind], lnnz, unnz, wf) = self.split_args();
        let nrm0 = info.matrix().cast_const();
        let sweep = |x0: *const T, x1: *mut T| -> Result {
            let args = args![m, ptr, ind, a, base, lptr, lind, uptr, uind, lnnz, unnz, wf, x0, x1];
            // SAFETY: the parts as the header says, x0 and x1 their values.
            unsafe { launch_blocks(h, &sweep_name, blocks(m), &args) }
        };
        let rules = Rules { nan: true, from: 0, inplace: false };
        let (stopping, verbose) = (self.options & STOPPING != 0, self.options & VERBOSE != 0);
        let (mut cur, mut nxt) = (x, next);
        let mut prev = T::Real::default();
        let mut converged = false;
        for iter in 0..info.nsweeps {
            for _ in 0..self.nfreeiter {
                sweep(cur, nxt)?;
                (cur, nxt) = (nxt, cur);
            }
            if resid {
                let p = info.resid();
                memset(h.stream, p.cast(), 0, size_of::<T::Real>())?;
                let args = args![m, ptr, ind, a, base, lptr, lind, uptr, uind, lnnz, unnz, wf, cur, p, nrm0];
                // SAFETY: as the sweep; p in the buffer.
                unsafe { launch_blocks(h, &resid_name, blocks(m), &args) }?;
                self.log(info.log_resid(), iter, p)?;
            }
            sweep(cur, nxt)?;
            if corr {
                let p = info.corr();
                memset(h.stream, p.cast(), 0, size_of::<T::Real>())?;
                nrm::<T>(h, self.nnz, cur, nxt, p, nrm0)?;
                self.log(info.log_corr(), iter, p)?;
            }
            (cur, nxt) = (nxt, cur);
            if !stopping && !verbose {
                continue;
            }
            let norms = self.indicator(&info)?;
            let v = norms.0;
            if verbose {
                self.report_sync(None, iter, norms, prev);
            }
            if stopping {
                match check(v, prev, self.tol, iter, &rules) {
                    Stop::ZeroPivot => {
                        *iters = iter + 1;
                        self.finish(&info, true, *iters)?;
                        return Err(ZERO_PIVOT);
                    }
                    Stop::Converged => {
                        *iters = iter + 1;
                        converged = true;
                        break;
                    }
                    Stop::Go => {}
                }
            }
            prev = v;
        }
        self.finish(&info, converged, *iters)
    }

    /// sync_split_fusion (csritilu0x_driver_t<sync_split_fusion>::compute, sync_fusion.cpp:790-1177): x and a copy;
    /// per iteration nfreeiter launches of one sweep, then (with the stopping criterion or a norm) one launch of up
    /// to 32 sweeps per block measuring both norms, converged by `tol` from the second iteration on.
    fn fused(&self, iters: &mut i32, x: *mut T) -> Result {
        let h = self.h;
        let (corr, resid) = (self.options & NRM_CORR != 0, self.options & NRM_RESID != 0);
        let (stopping, verbose) = (self.options & STOPPING != 0, self.options & VERBOSE != 0);
        let info = self.info(*iters, self.nnz as usize * size_of::<T>())?;
        info.init(h)?;
        if corr || resid {
            matrix_norm(h, self.nnz, self.val, info.matrix())?;
        }
        let next = info.p.wrapping_add(info.size()).cast::<T>();
        copy(h.stream, next.cast(), x.cast_const().cast(), self.nnz as usize * size_of::<T>())?;
        let name = format!("itl_fused_{}", T::T);
        let (m, ptr, ind, a, base, [lptr, lind, uptr, uind], lnnz, unnz, wf) = self.split_args();
        let (tol, local, pc, pr, nrm0) = (self.tol, info.local_iter(), info.corr(), info.resid(), info.matrix());
        let launch = |niter: i32, stop: i32, want_corr: i32, want_resid: i32| -> Result {
            let args = args![
                m, ptr, ind, a, base, lptr, lind, uptr, uind, lnnz, unnz, wf, x, next, niter, stop, want_corr,
                want_resid, tol, local, pc, pr, nrm0
            ];
            // SAFETY: the parts as the header says, x and next their values; the norms in the buffer.
            unsafe { launch_blocks(h, &name, blocks(m), &args) }
        };
        let rules = Rules { nan: true, from: 1, inplace: false };
        let mut prev = T::Real::default();
        let mut converged = false;
        for iter in 0..info.nsweeps {
            for _ in 0..self.nfreeiter {
                launch(1, 0, 0, 0)?;
            }
            if !stopping && !corr && !resid {
                launch(1, 0, 0, 0)?;
                continue;
            }
            for (on, p) in [(corr, pc), (resid, pr)] {
                if on {
                    memset(h.stream, p.cast(), 0, size_of::<T::Real>())?;
                }
            }
            memset(h.stream, local.cast(), 0, 4)?;
            launch(FUSED_SWEEPS, stopping as i32, corr as i32, resid as i32)?;
            if corr {
                self.log(info.log_corr(), iter, pc)?;
            }
            if resid {
                self.log(info.log_resid(), iter, pr)?;
            }
            if !stopping && !verbose {
                continue;
            }
            let liter = download1(h.stream, local.cast_const())?;
            let norms = self.indicator(&info)?;
            let v = norms.0;
            if verbose {
                self.report_sync(Some(liter), iter, norms, prev);
            }
            if stopping {
                match check(v, prev, self.tol, iter, &rules) {
                    Stop::ZeroPivot => {
                        *iters = iter + 1;
                        self.finish(&info, true, *iters)?;
                        return Err(ZERO_PIVOT);
                    }
                    Stop::Converged => {
                        *iters = iter + 1;
                        converged = true;
                        break;
                    }
                    Stop::Go => {}
                }
            }
            prev = v;
        }
        self.finish(&info, converged, *iters)
    }
}

/// The history of the last compute (csritilu0x_driver_t<sync_split>::history, sync.cpp:404-470, and its in-place
/// twin): `*niter` the iterations it recorded, the corrections in `data[0..niter]` and the residuals in
/// `data[niter..2 niter]` (each as its option asked). `INTERNAL_ERROR` when the history option was not given.
unsafe fn history<R: Scalar>(
    handle: rocsparse_handle,
    alg: rocsparse_itilu0_alg,
    niter: *mut rocsparse_int,
    data: *mut R,
    buffer_size: usize,
    buffer: *mut c_void,
) -> Result {
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    alg_of(alg)?;
    ptr!(niter, data);
    arr!(buffer_size, buffer);
    let hd = header(h, buffer, buffer_size)?;
    if hd.info_size == 0 {
        // SAFETY: a host pointer, the API's contract.
        unsafe { niter.write(0) };
        return Ok(());
    }
    let rs = size_of::<R>();
    ensure!(hd.info_size as usize >= info_size(rs), INVALID_SIZE);
    let p = at::<u8>(buffer.cast(), hd.info);
    let ints = download(h.stream, p.wrapping_add(3 * rs).cast::<i32>().cast_const(), 4)?;
    let (options, nsweeps, k) = (ints[0], ints[1], ints[3]);
    // SAFETY: a host pointer, the API's contract.
    unsafe { niter.write(k) };
    ensure!(options & HISTORY != 0, INTERNAL_ERROR);
    let info = Info::<R>::new(p, options, nsweeps);
    ensure!(info.size() as u64 <= hd.info_size, INVALID_SIZE);
    let n = k.clamp(0, nsweeps.max(0)) as usize;
    for (on, log, off) in [(NRM_CORR, info.log_corr(), 0), (NRM_RESID, info.log_resid(), k.max(0) as usize)] {
        if options & on != 0 && n > 0 {
            let v = download(h.stream, log.cast_const(), n)?;
            // SAFETY: a host array of 2 niter values, the API's contract.
            unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), data.add(off), n) };
        }
    }
    Ok(())
}
