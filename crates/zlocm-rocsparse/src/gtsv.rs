//! Tridiagonal and pentadiagonal solvers on rocSPARSE 7.2.4's algorithms (cu/gtsv.cu, cu/prec.cu), their work
//! arrays in the caller's buffer laid out and sized as rocSPARSE's. gtsv runs the padded LBM/spike solver
//! (rocsparse_gtsv.cpp); gtsv_no_pivot and gtsv_no_pivot_strided_batch cyclic reductions, parallel cyclic reductions
//! and Thomas solves by size (rocsparse_gtsv_no_pivot.cpp, rocsparse_gtsv_no_pivot_strided_batch.cpp);
//! gtsv_interleaved_batch and gpsv_interleaved_batch rocSPARSE's kernels (Thomas, LU and QR; Householder QR for real
//! values and Givens QR for complex ones) in place on the strided arrays.
#![allow(clippy::too_many_arguments)] // the C API's signatures and what they pass on

use crate::core::*;
use crate::descr::*;
use crate::kernels;
use std::ffi::c_void;
use zlocm_kernels::{Shape, args};
use zlocm_rocsparse_sys::*;

zlocm_hip_macros::rocsparse_entry_points!(
    gtsv_buffer_size => [rocsparse_sgtsv_buffer_size, rocsparse_dgtsv_buffer_size, rocsparse_cgtsv_buffer_size,
        rocsparse_zgtsv_buffer_size],
    gtsv => [rocsparse_sgtsv, rocsparse_dgtsv, rocsparse_cgtsv, rocsparse_zgtsv],
    gtsv_no_pivot_buffer_size => [rocsparse_sgtsv_no_pivot_buffer_size, rocsparse_dgtsv_no_pivot_buffer_size,
        rocsparse_cgtsv_no_pivot_buffer_size, rocsparse_zgtsv_no_pivot_buffer_size],
    gtsv_no_pivot => [rocsparse_sgtsv_no_pivot, rocsparse_dgtsv_no_pivot, rocsparse_cgtsv_no_pivot,
        rocsparse_zgtsv_no_pivot],
    strided_buffer_size => [rocsparse_sgtsv_no_pivot_strided_batch_buffer_size,
        rocsparse_dgtsv_no_pivot_strided_batch_buffer_size, rocsparse_cgtsv_no_pivot_strided_batch_buffer_size,
        rocsparse_zgtsv_no_pivot_strided_batch_buffer_size],
    strided => [rocsparse_sgtsv_no_pivot_strided_batch, rocsparse_dgtsv_no_pivot_strided_batch,
        rocsparse_cgtsv_no_pivot_strided_batch, rocsparse_zgtsv_no_pivot_strided_batch],
    interleaved_buffer_size => [rocsparse_sgtsv_interleaved_batch_buffer_size,
        rocsparse_dgtsv_interleaved_batch_buffer_size, rocsparse_cgtsv_interleaved_batch_buffer_size,
        rocsparse_zgtsv_interleaved_batch_buffer_size],
    interleaved => [rocsparse_sgtsv_interleaved_batch, rocsparse_dgtsv_interleaved_batch,
        rocsparse_cgtsv_interleaved_batch, rocsparse_zgtsv_interleaved_batch],
    gpsv_buffer_size => [rocsparse_sgpsv_interleaved_batch_buffer_size,
        rocsparse_dgpsv_interleaved_batch_buffer_size, rocsparse_cgpsv_interleaved_batch_buffer_size,
        rocsparse_zgpsv_interleaved_batch_buffer_size],
    gpsv => [rocsparse_sgpsv_interleaved_batch, rocsparse_dgpsv_interleaved_batch,
        rocsparse_cgpsv_interleaved_batch, rocsparse_zgpsv_interleaved_batch],
);

/// `ROCSPARSE_CHECKARG_POINTER(ith, buffer_size)`, then the size written.
fn put_size(ith: i32, buffer_size: *mut usize, bytes: impl FnOnce() -> usize) -> Result {
    checkarg_pointer!(ith, buffer_size);
    // SAFETY: a host pointer, the API's contract.
    unsafe { buffer_size.write(bytes()) };
    Ok(())
}

/// Which gtsv function checks its arguments: they differ in the ldb checks and the last argument's.
#[derive(Clone, Copy, PartialEq)]
enum GtsvCheck {
    /// `gtsv_buffer_size_template`: ldb's size first, its condition unparenthesized.
    PivotSize,
    /// `gtsv_template`, `gtsv_no_pivot_buffer_size_template` and `gtsv_no_pivot_template`.
    Other,
}

/// The checks of rocSPARSE's gtsv and gtsv_no_pivot templates up to the arrays, in their order
/// (rocsparse_gtsv.cpp, rocsparse_gtsv_no_pivot.cpp).
#[allow(non_snake_case)] // rocSPARSE's argument names, which the checks log
unsafe fn gtsv_check<T>(
    which: GtsvCheck,
    handle: rocsparse_handle,
    m: i32,
    n: i32,
    dl: *const T,
    d: *const T,
    du: *const T,
    B: *const T,
    ldb: i32,
) -> Result<&'static mut Handle> {
    checkarg_handle!(0, handle);
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    checkarg_size!(1, m);
    checkarg!(1, m, "(m <= 1)", m <= 1, INVALID_SIZE);
    checkarg_size!(2, n);
    if which == GtsvCheck::PivotSize {
        checkarg_size!(7, ldb);
        checkarg!(7, ldb, "ldb < rocsparse::max(static_cast<rocsparse_int>(1), m)", ldb < m.max(1), INVALID_SIZE);
    } else {
        let failed = ldb < m.max(1);
        checkarg!(7, ldb, "(ldb < rocsparse::max(static_cast<rocsparse_int>(1), m))", failed, INVALID_SIZE);
    }
    checkarg_array!(3, n, dl);
    checkarg_array!(4, n, d);
    checkarg_array!(5, n, du);
    checkarg_array!(6, n, B);
    Ok(h)
}

// --- gtsv: rocSPARSE's padded spike solver ---

/// The block size of rocSPARSE's gtsv kernels.
const BS: i64 = 256;

/// gtsv's shape (rocsparse_gtsv.cpp): the rows of each block (`block_dim`, doubling from 2 until at most 512
/// blocks of 256 threads are needed), the rows padded to a multiple of block_dim * 256, and the blocks of the spike
/// kernels, a power of 2.
fn spike_dims(m: i64) -> (i64, i64, i64) {
    let mut bd = 2;
    let pad = |bd: i64| ((m - 1) / (bd * BS) + 1) * (bd * BS);
    let mut m_pad = pad(bd);
    let mut grid = (m_pad / bd - 1) / BS + 1;
    while grid > 512 {
        bd *= 2;
        m_pad = pad(bd);
        grid = (m_pad / bd - 1) / BS + 1;
    }
    (bd, m_pad, (grid as u64).next_power_of_two() as i64)
}

/// The parts of gtsv's buffer: the padded diagonals, right-hand sides, spikes (w, v and their copies w2, v2), the
/// multipliers, the scratch arrays of the grid level, the pivots.
struct SpikeParts<T> {
    dl: *mut T,
    d: *mut T,
    du: *mut T,
    rhs: *mut T,
    w: *mut T,
    v: *mut T,
    w2: *mut T,
    v2: *mut T,
    mt: *mut T,
    rhs_scratch: *mut T,
    w_scratch: *mut T,
    v_scratch: *mut T,
    pivot: *mut i32,
}

fn spike_parts<T>(ws: &mut Ws, m_pad: i64, grid: i64, n: i64) -> SpikeParts<T> {
    let (mp, g, n) = (m_pad as usize, grid as usize, n as usize);
    SpikeParts {
        dl: ws.take(mp),
        d: ws.take(mp),
        du: ws.take(mp),
        rhs: ws.take(mp * n),
        w: ws.take(mp),
        v: ws.take(mp),
        w2: ws.take(mp),
        v2: ws.take(mp),
        mt: ws.take(mp),
        rhs_scratch: ws.take(2 * g * n),
        w_scratch: ws.take(2 * g),
        v_scratch: ws.take(2 * g),
        pivot: ws.take(mp),
    }
}

unsafe fn gtsv_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    dl: *const T,
    d: *const T,
    du: *const T,
    b: *const T,
    ldb: rocsparse_int,
    buffer_size: *mut usize,
) -> Result {
    crate::entry::routine("gtsv_buffer_size_template", || {
        // SAFETY: the API's contract.
        unsafe { gtsv_check(GtsvCheck::PivotSize, handle, m, n, dl, d, du, b, ldb) }?;
        put_size(8, buffer_size, || {
            let mut ws = Ws::sizing();
            if n > 0 {
                let (_, m_pad, grid) = spike_dims(m as i64);
                spike_parts::<T>(&mut ws, m_pad, grid, n as i64);
            }
            ws.used()
        })
    })
}

/// A launch of `bs` threads per block on `x` blocks with `shared` bytes of shared memory.
fn shape(x: i64, bs: i64, shared: usize) -> Shape {
    Shape { grid: (x as u32, 1, 1), block: (bs as u32, 1, 1), shared: shared as u32 }
}

/// Launches gtsv.cu's `name` on `rows` rows of `shape`'s blocks, in parts of at most 65535 rows (CUDA's limit,
/// which AMD's grids do not have), `args` followed by each part's first row (the kernels' `y0`).
///
/// # Safety
/// As `Handle::launch_shape`'s, for every row.
unsafe fn launch_y(h: &Handle, name: &str, shape: Shape, rows: i64, args: &[*const c_void]) -> Result {
    let mut y0 = 0i64;
    while y0 < rows {
        let part = (rows - y0).min(65535);
        let mut all = args.to_vec();
        all.push((&raw const y0).cast());
        let shape = Shape { grid: (shape.grid.0, part as u32, 1), ..shape };
        // SAFETY: the caller's.
        unsafe { h.launch_shape(&kernels::gtsv, name, shape, &all) }?;
        y0 += part;
    }
    Ok(())
}

unsafe fn gtsv<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    dl: *const T,
    d: *const T,
    du: *const T,
    b: *mut T,
    ldb: rocsparse_int,
    temp_buffer: *mut c_void,
) -> Result {
    use crate::entry::{routine, traced};
    routine("gtsv_template", || {
        // SAFETY: the API's contract.
        let h = unsafe { gtsv_check(GtsvCheck::Other, handle, m, n, dl, d, du, b, ldb) }?;
        checkarg_array!(8, n, temp_buffer);
        if n == 0 {
            return Ok(());
        }
        let (bd, m_pad, grid) = spike_dims(m as i64);
        if bd > 256 {
            return traced(Err(NOT_IMPLEMENTED));
        }
        // SAFETY: the checked arguments.
        traced(routine("gtsv_spike_solver_template", || unsafe {
            spike_solve(h, m, n, dl, d, du, b, ldb, temp_buffer, (bd, m_pad, grid))
        }))
    })
}

/// `gtsv_spike_solver_template`: the padded spike solve of block_dim `bd`.
///
/// # Safety
/// The diagonals hold m values, B n columns of ldb, the buffer the size rocSPARSE's gives.
unsafe fn spike_solve<T: Scalar>(
    h: &Handle,
    m: rocsparse_int,
    n: rocsparse_int,
    dl: *const T,
    d: *const T,
    du: *const T,
    b: *mut T,
    ldb: rocsparse_int,
    temp_buffer: *mut c_void,
    (bd, m_pad, grid): (i64, i64, i64),
) -> Result {
    let p = spike_parts::<T>(&mut Ws::new(temp_buffer), m_pad, grid, n as i64);
    let (m, n, ld) = (m as i64, n as i64, ldb as i64);
    let sz = size_of::<T>();
    let name = |k: &str| format!("gtsv_{k}_{}", T::T);
    let pads = shape((m_pad - 1) / BS + 1, BS, BS as usize * sz);
    let (zero, one) = (T::from_f64(0.0), T::from_f64(1.0));
    // SAFETY: the diagonals hold m values, B n columns of ldb, the buffer the parts rocSPARSE's size gives.
    unsafe {
        for (src, dst, pad) in [(dl, p.dl, zero), (d, p.d, one), (du, p.du, zero)] {
            launch_y(h, &name("pad"), pads, 1, &args![m, m_pad, m_pad, bd, src, dst, pad])?;
        }
        launch_y(h, &name("pad"), pads, n, &args![m, m_pad, ld, bd, b, p.rhs, zero])?;
        memset(h.stream, p.w.cast(), 0, m_pad as usize * sz)?;
        memset(h.stream, p.v.cast(), 0, m_pad as usize * sz)?;
        let blocks = shape(grid, BS, 0);
        let args = args![m_pad, bd, p.dl, p.d, p.du, p.w, p.v, p.mt, p.pivot];
        h.launch_shape(&kernels::gtsv, &name("wv"), blocks, &args)?;
        let c = [8, 4, 2].into_iter().find(|c| n % c == 0).unwrap_or(1);
        let args = args![m_pad, bd, c, p.dl, p.d, p.du, p.rhs, p.mt, p.pivot];
        launch_y(h, &name("rhs"), blocks, n / c, &args)?;
        copy(h.stream, p.w2.cast(), p.w.cast(), m_pad as usize * sz)?;
        copy(h.stream, p.v2.cast(), p.v.cast(), m_pad as usize * sz)?;
        let spike = shape(grid, BS, 6 * BS as usize * sz);
        let args = args![m_pad, bd, p.rhs, p.w, p.v, p.w2, p.v2, p.rhs_scratch, p.w_scratch, p.v_scratch];
        launch_y(h, &name("spike"), spike, n, &args)?;
        if grid >= 2 {
            let args = args![p.rhs_scratch, p.w_scratch, p.v_scratch];
            launch_y(h, &name("grid"), shape(1, grid, 6 * grid as usize * sz), n, &args)?;
        }
        let prop = shape(grid, BS, (6 * BS as usize + 2) * sz);
        launch_y(h, &name("prop"), prop, n, &args![m_pad, bd, p.rhs, p.w2, p.v2, p.rhs_scratch])?;
        launch_y(h, &name("bsub"), blocks, n, &args![m_pad, bd, p.rhs, p.w2, p.v2])?;
        launch_y(h, &name("back"), shape((m_pad - 1) / BS + 1, BS, 0), n, &args![m, m_pad, ld, bd, p.rhs, b])
    }
}

// --- gtsv_no_pivot and gtsv_no_pivot_strided_batch ---

/// The systems of a gtsv_no_pivot (one matrix, `count` right-hand sides at `xs`: `ds` 0) or of a strided batch
/// (`count` systems, each with its diagonals and right-hand side at `ds` = `xs` = the batch stride).
struct NoPivot<T> {
    m: i64,
    dl: *const T,
    d: *const T,
    du: *const T,
    x: *mut T,
    count: i64,
    ds: i64,
    xs: i64,
}

/// The parts of a staged solve's buffer: a, b, c and the right-hand sides, twice (rocSPARSE's da0 .. drhs1);
/// `diag` and `rhs` values each.
fn np_parts<T>(ws: &mut Ws, diag: usize, rhs: usize) -> [*mut T; 8] {
    let [a0, a1, b0, b1, c0, c1] = [(); 6].map(|_| ws.take::<T>(diag));
    let [r0, r1] = [(); 2].map(|_| ws.take::<T>(rhs));
    [a0, a1, b0, b1, c0, c1, r0, r1]
}

/// floor(log2(m)), as rocSPARSE's `static_cast<rocsparse_int>(rocsparse::log2(m))`.
fn ilog2(m: i64) -> i64 {
    63 - m.leading_zeros() as i64
}

/// Systems of 512 rows or fewer, solved in shared memory, one per block: parallel cyclic reduction for 64 rows or
/// fewer and for sizes not a power of 2 (in a block of the next power of 2, 4 at least), cyclic reduction down to
/// 64 rows then parallel cyclic reduction for 128, 256 and 512.
unsafe fn np_small<T: Scalar>(h: &Handle, s: &NoPivot<T>) -> Result {
    let sz = size_of::<T>();
    let args = args![s.m, s.dl, s.d, s.du, s.ds, s.x, s.xs];
    let pow2 = s.m & (s.m - 1) == 0;
    // SAFETY: the systems hold what `s` says.
    unsafe {
        if pow2 && s.m >= 128 {
            let bs = s.m / 2;
            let shape = shape(s.count, bs, (5 * s.m as usize + 5 * 64) * sz);
            h.launch_shape(&kernels::gtsv, &format!("np_crpcr_{}", T::T), shape, &args)
        } else {
            let bs = (s.m as u64).next_power_of_two().max(if pow2 { 2 } else { 4 }) as i64;
            let shape = shape(s.count, bs, 5 * (bs as usize + 1) * sz);
            h.launch_shape(&kernels::gtsv, &format!("np_pcr_{}", T::T), shape, &args)
        }
    }
}

/// Larger systems: parallel cyclic reduction steps until the subsystems have 512 rows or fewer, then cyclic
/// reduction (a power of 2 rows), parallel cyclic reduction, or (`thomas`, gtsv_no_pivot past 65536 rows) the
/// Thomas algorithm on each. `strided`: the batch's arrays, else one matrix and its right-hand sides.
unsafe fn np_staged<T: Scalar>(h: &Handle, s: &NoPivot<T>, strided: bool, thomas: bool, temp: *mut c_void) -> Result {
    let (m, count) = (s.m, s.count);
    let diag = if strided { m * count } else { m } as usize;
    let [a0, a1, b0, b1, c0, c1, r0, r1] = np_parts::<T>(&mut Ws::new(temp), diag, (m * count) as usize);
    let sz = size_of::<T>();
    if strided {
        for p in [a0, a1, b0, b1, c0, c1, r0, r1] {
            memset(h.stream, p.cast(), 0, bytes_of::<T>(diag))?;
        }
    }
    let pow2 = m & (m - 1) == 0;
    let iter = ilog2(m) - 9 + if pow2 { 0 } else { 1 };
    let ds1 = if strided { m } else { 0 };
    let name = |k: &str| format!("np_{k}_{}", T::T);
    let mut stride = 1i64;
    // SAFETY: the systems hold what `s` says, the buffer the parts rocSPARSE's size gives.
    unsafe {
        for i in 0..iter {
            let (ia, ib, ic, ir, ds0, xs0) = if i == 0 {
                (s.dl, s.d, s.du, s.x.cast_const(), s.ds, s.xs)
            } else if i & 1 == 0 {
                (a0.cast_const(), b0.cast_const(), c0.cast_const(), r0.cast_const(), ds1, m)
            } else {
                (a1.cast_const(), b1.cast_const(), c1.cast_const(), r1.cast_const(), ds1, m)
            };
            let (oa, ob, oc, or) = if i & 1 == 0 { (a1, b1, c1, r1) } else { (a0, b0, c0, r0) };
            let args = args![stride, m, ia, ib, ic, ir, ds0, xs0, oa, ob, oc, or, ds1, m];
            launch_y(h, &name("stage1"), shape((m - 1) / BS + 1, BS, 0), count, &args)?;
            stride *= 2;
        }
        let odd = iter & 1 != 0;
        let (a, b, c, r) = if odd { (a1, b1, c1, r1) } else { (a0, b0, c0, r0) };
        let sub = 1i64 << iter;
        if thomas {
            let (c2, r2) = if odd { (c0, r0) } else { (c1, r1) };
            let args = args![sub, m, a, b, c, r, c2, r2, s.x, s.xs];
            launch_y(h, &name("thomas"), shape((sub - 1) / BS + 1, BS, 0), count, &args)
        } else if pow2 {
            let args = args![m, a, b, c, r, ds1, s.x, s.xs];
            launch_y(h, &name("cr2"), shape(sub, BS, 5 * 2 * BS as usize * sz), count, &args)
        } else {
            let args = args![m, a, b, c, r, ds1, s.x, s.xs];
            launch_y(h, &name("pcr2"), shape(sub, 512, 5 * 512 * sz), count, &args)
        }
    }
}

unsafe fn gtsv_no_pivot_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    dl: *const T,
    d: *const T,
    du: *const T,
    b: *const T,
    ldb: rocsparse_int,
    buffer_size: *mut usize,
) -> Result {
    crate::entry::routine("gtsv_no_pivot_buffer_size_template", || {
        // SAFETY: the API's contract.
        unsafe { gtsv_check(GtsvCheck::Other, handle, m, n, dl, d, du, b, ldb) }?;
        put_size(8, buffer_size, || {
            let mut ws = Ws::sizing();
            if n > 0 && m > 512 {
                np_parts::<T>(&mut ws, m as usize, m as usize * n as usize);
            }
            ws.used()
        })
    })
}

unsafe fn gtsv_no_pivot<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    n: rocsparse_int,
    dl: *const T,
    d: *const T,
    du: *const T,
    b: *mut T,
    ldb: rocsparse_int,
    temp_buffer: *mut c_void,
) -> Result {
    use crate::entry::{routine, traced};
    routine("gtsv_no_pivot_template", || {
        // SAFETY: the API's contract.
        let h = unsafe { gtsv_check(GtsvCheck::Other, handle, m, n, dl, d, du, b, ldb) }?;
        let failed = m > 512 && temp_buffer.is_null();
        checkarg!(8, temp_buffer, "(m > 512 && temp_buffer == nullptr)", failed, INVALID_POINTER);
        if n == 0 {
            return Ok(());
        }
        let s = NoPivot { m: m as i64, dl, d, du, x: b, count: n as i64, ds: 0, xs: ldb as i64 };
        // SAFETY (each): the matrix holds m rows, B n columns of ldb, the buffer rocSPARSE's size.
        traced(match m {
            ..=512 => routine("gtsv_no_pivot_small_template", || unsafe { np_small(h, &s) }),
            513..=65536 => {
                routine("gtsv_no_pivot_medium_template", || unsafe { np_staged(h, &s, false, false, temp_buffer) })
            }
            _ => routine("gtsv_no_pivot_large_template", || unsafe { np_staged(h, &s, false, true, temp_buffer) }),
        })
    })
}

// --- strided batches: system k's element i at k * batch_stride + i ---

unsafe fn strided_check<T>(
    handle: rocsparse_handle,
    m: i32,
    dl: *const T,
    d: *const T,
    du: *const T,
    x: *const T,
    batch_count: i32,
    batch_stride: i32,
) -> Result<&'static mut Handle> {
    checkarg_handle!(0, handle);
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    checkarg_size!(1, m);
    checkarg!(1, m, "(m <= 1)", m <= 1, INVALID_SIZE);
    checkarg!(7, batch_stride, "(batch_stride < m)", batch_stride < m, INVALID_SIZE);
    checkarg_size!(6, batch_count);
    checkarg_array!(2, batch_count, dl);
    checkarg_array!(3, batch_count, d);
    checkarg_array!(4, batch_count, du);
    checkarg_array!(5, batch_count, x);
    Ok(h)
}

unsafe fn strided_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    dl: *const T,
    d: *const T,
    du: *const T,
    x: *const T,
    count: rocsparse_int,
    stride: rocsparse_int,
    buffer_size: *mut usize,
) -> Result {
    crate::entry::routine("gtsv_no_pivot_strided_batch_buffer_size_template", || {
        // SAFETY: the API's contract.
        unsafe { strided_check(handle, m, dl, d, du, x, count, stride) }?;
        put_size(8, buffer_size, || {
            let mut ws = Ws::sizing();
            if count > 0 && m > 512 {
                let n = m as usize * count as usize;
                np_parts::<T>(&mut ws, n, n);
            }
            ws.used()
        })
    })
}

unsafe fn strided<T: Scalar>(
    handle: rocsparse_handle,
    m: rocsparse_int,
    dl: *const T,
    d: *const T,
    du: *const T,
    x: *mut T,
    count: rocsparse_int,
    stride: rocsparse_int,
    temp_buffer: *mut c_void,
) -> Result {
    use crate::entry::{routine, traced};
    routine("gtsv_no_pivot_strided_batch_template", || {
        // SAFETY: the API's contract.
        let h = unsafe { strided_check(handle, m, dl, d, du, x, count, stride) }?;
        let failed = m > 512 && temp_buffer.is_null();
        checkarg!(8, temp_buffer, "(m > 512 && temp_buffer == nullptr)", failed, INVALID_POINTER);
        if count == 0 {
            return Ok(());
        }
        let st = stride as i64;
        let s = NoPivot { m: m as i64, dl, d, du, x, count: count as i64, ds: st, xs: st };
        // SAFETY (each): the batch holds `count` systems of `stride`, the buffer rocSPARSE's size.
        traced(if m <= 512 {
            routine("gtsv_no_pivot_strided_batch_small_template", || unsafe { np_small(h, &s) })
        } else {
            routine("gtsv_no_pivot_strided_batch_large_template", || unsafe {
                np_staged(h, &s, true, false, temp_buffer)
            })
        })
    })
}

// --- interleaved batches: system k's element i at i * batch_stride + k ---

/// The checks `gtsv_interleaved_batch_buffer_size_template` and `gtsv_interleaved_batch_template` share, in their
/// order (rocsparse_gtsv_interleaved_batch.cpp).
unsafe fn interleaved_check<T>(
    handle: rocsparse_handle,
    alg: rocsparse_gtsv_interleaved_alg,
    m: i32,
    dl: *const T,
    d: *const T,
    du: *const T,
    x: *const T,
    batch_count: i32,
    batch_stride: i32,
) -> Result<&'static mut Handle> {
    checkarg_handle!(0, handle);
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    checkarg_enum!(1, alg, alg > rocsparse_gtsv_interleaved_alg_::rocsparse_gtsv_interleaved_alg_qr);
    checkarg_size!(2, m);
    checkarg!(2, m, "(m <= 1)", m <= 1, INVALID_SIZE);
    checkarg_size!(7, batch_count);
    checkarg!(8, batch_stride, "(batch_stride < batch_count)", batch_stride < batch_count, INVALID_SIZE);
    checkarg_array!(3, batch_count, dl);
    checkarg_array!(4, batch_count, d);
    checkarg_array!(5, batch_count, du);
    checkarg_array!(6, batch_count, x);
    Ok(h)
}

/// The parts of an interleaved tridiagonal batch's buffer as rocSPARSE lays them out
/// (rocsparse_gtsv_interleaved_batch.cpp): Thomas' dc1 and dx1, LU's u2 and pivots, QR's r2 (the default's), each
/// of m * count values.
fn interleaved_parts<T: Scalar>(ws: &mut Ws, alg: rocsparse_gtsv_interleaved_alg, mc: usize) -> [*mut c_void; 2] {
    use rocsparse_gtsv_interleaved_alg_::*;
    match alg {
        rocsparse_gtsv_interleaved_alg_thomas => [ws.take::<T>(mc).cast(), ws.take::<T>(mc).cast()],
        rocsparse_gtsv_interleaved_alg_lu => [ws.take::<T>(mc).cast(), ws.take::<i32>(mc).cast()],
        _ => [ws.take::<T>(mc).cast(), std::ptr::null_mut()],
    }
}

unsafe fn interleaved_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    alg: rocsparse_gtsv_interleaved_alg,
    m: rocsparse_int,
    dl: *const T,
    d: *const T,
    du: *const T,
    x: *const T,
    batch_count: rocsparse_int,
    batch_stride: rocsparse_int,
    buffer_size: *mut usize,
) -> Result {
    crate::entry::routine("gtsv_interleaved_batch_buffer_size_template", || {
        // SAFETY: the API's contract.
        unsafe { interleaved_check(handle, alg, m, dl, d, du, x, batch_count, batch_stride) }?;
        checkarg_pointer!(9, buffer_size);
        let mut ws = Ws::sizing();
        if batch_count > 0 {
            interleaved_parts::<T>(&mut ws, alg, m as usize * batch_count as usize);
        }
        // SAFETY: a host pointer, the API's contract.
        unsafe { buffer_size.write(ws.used()) };
        Ok(())
    })
}

/// rocSPARSE's interleaved tridiagonal solvers, in place on the strided arrays with the work arrays in the
/// caller's buffer (gtsv_interleaved_batch_device.h), each algorithm in its template.
unsafe fn interleaved<T: Scalar>(
    handle: rocsparse_handle,
    alg: rocsparse_gtsv_interleaved_alg,
    m: rocsparse_int,
    dl: *mut T,
    d: *mut T,
    du: *mut T,
    x: *mut T,
    batch_count: rocsparse_int,
    batch_stride: rocsparse_int,
    temp_buffer: *mut c_void,
) -> Result {
    use crate::entry::{routine, traced};
    use rocsparse_gtsv_interleaved_alg_::*;
    routine("gtsv_interleaved_batch_template", || {
        // SAFETY: the API's contract.
        let h = unsafe { interleaved_check(handle, alg, m, dl, d, du, x, batch_count, batch_stride) }?;
        checkarg_array!(9, batch_count, temp_buffer);
        if batch_count == 0 {
            return Ok(());
        }
        let mc = m as usize * batch_count as usize;
        let [w0, w1] = interleaved_parts::<T>(&mut Ws::new(temp_buffer), alg, mc);
        let (mi, c, st) = (m as i64, batch_count as i64, batch_stride as i64);
        let (w0, n) = (w0.cast::<T>(), c as u64);
        // SAFETY (each launch): the arrays hold `batch_count` systems of `m` rows at `batch_stride`, the buffer the
        // parts rocSPARSE's size gives.
        match alg {
            rocsparse_gtsv_interleaved_alg_thomas => traced(routine("gtsv_interleaved_batch_thomas_template", || {
                let (x1, name) = (w1.cast::<T>(), format!("gtsv_ib_thomas_{}", T::T));
                unsafe { h.launch(&kernels::prec, &name, n, &args![mi, c, st, dl, d, du, w0, x1, x]) }
            })),
            rocsparse_gtsv_interleaved_alg_lu => traced(routine("gtsv_interleaved_batch_lu_template", || {
                let (p, name) = (w1.cast::<i32>(), format!("gtsv_ib_lu_{}", T::T));
                unsafe { h.launch(&kernels::prec, &name, n, &args![mi, c, st, dl, d, du, w0, p, x]) }
            })),
            _ => traced(routine("gtsv_interleaved_batch_qr_template", || {
                let name = format!("gtsv_ib_qr_{}", T::T);
                unsafe { h.launch(&kernels::prec, &name, n, &args![mi, c, st, dl, d, du, w0, x]) }
            })),
        }
    })
}

/// The checks `gpsv_interleaved_batch_buffer_size_template` and `gpsv_interleaved_batch_template` share, in their
/// order (rocsparse_gpsv_interleaved_batch.cpp).
unsafe fn gpsv_check<T>(
    handle: rocsparse_handle,
    alg: rocsparse_gpsv_interleaved_alg,
    m: i32,
    [ds, dl, d, du, dw, x]: [*const T; 6],
    batch_count: i32,
    batch_stride: i32,
) -> Result<&'static mut Handle> {
    checkarg_handle!(0, handle);
    // SAFETY: the API's contract.
    let h = unsafe { Handle::get(handle) }?;
    checkarg_enum!(1, alg, alg > rocsparse_gpsv_interleaved_alg_::rocsparse_gpsv_interleaved_alg_qr);
    checkarg_size!(2, m);
    checkarg!(2, m, "(m < 3)", m < 3, INVALID_SIZE);
    checkarg_array!(3, batch_count, ds);
    checkarg_array!(4, batch_count, dl);
    checkarg_array!(5, batch_count, d);
    checkarg_array!(6, batch_count, du);
    checkarg_array!(7, batch_count, dw);
    checkarg_array!(8, batch_count, x);
    checkarg_size!(9, batch_count);
    checkarg_size!(10, batch_stride);
    checkarg!(10, batch_stride, "(batch_stride < batch_count)", batch_stride < batch_count, INVALID_SIZE);
    Ok(h)
}

/// The parts of a gpsv buffer as rocSPARSE lays them out (rocsparse_gpsv_interleaved_batch.cpp): for real values
/// Householder's t1, t2 and the gathered right-hand side, for complex ones Givens' r3 and r4, each of m * count values.
fn gpsv_parts<T: Scalar>(ws: &mut Ws, mc: usize) -> Vec<*mut T> {
    (0..if T::COMPLEX { 2 } else { 3 }).map(|_| ws.take::<T>(mc)).collect()
}

unsafe fn gpsv_buffer_size<T: Scalar>(
    handle: rocsparse_handle,
    alg: rocsparse_gpsv_interleaved_alg,
    m: rocsparse_int,
    ds: *const T,
    dl: *const T,
    d: *const T,
    du: *const T,
    dw: *const T,
    x: *const T,
    batch_count: rocsparse_int,
    batch_stride: rocsparse_int,
    buffer_size: *mut usize,
) -> Result {
    crate::entry::routine("gpsv_interleaved_batch_buffer_size_template", || {
        // SAFETY: the API's contract.
        unsafe { gpsv_check(handle, alg, m, [ds, dl, d, du, dw, x], batch_count, batch_stride) }?;
        checkarg_pointer!(11, buffer_size);
        let mut ws = Ws::sizing();
        if batch_count > 0 {
            gpsv_parts::<T>(&mut ws, m as usize * batch_count as usize);
        }
        // SAFETY: a host pointer, the API's contract.
        unsafe { buffer_size.write(ws.used()) };
        Ok(())
    })
}

/// Pentadiagonal systems interleaved as gtsv_interleaved_batch's: ds and dw the second sub- and superdiagonals;
/// rocSPARSE's Householder QR for real values and Givens QR for complex ones (gpsv_interleaved_batch_device.h).
unsafe fn gpsv<T: Scalar>(
    handle: rocsparse_handle,
    alg: rocsparse_gpsv_interleaved_alg,
    m: rocsparse_int,
    ds: *mut T,
    dl: *mut T,
    d: *mut T,
    du: *mut T,
    dw: *mut T,
    x: *mut T,
    batch_count: rocsparse_int,
    batch_stride: rocsparse_int,
    temp_buffer: *mut c_void,
) -> Result {
    crate::entry::routine("gpsv_interleaved_batch_template", || {
        let arrays = [ds, dl, d, du, dw, x].map(|p| p.cast_const());
        // SAFETY: the API's contract.
        let h = unsafe { gpsv_check(handle, alg, m, arrays, batch_count, batch_stride) }?;
        checkarg_array!(11, batch_count, temp_buffer);
        if batch_count == 0 {
            return Ok(());
        }
        let w = gpsv_parts::<T>(&mut Ws::new(temp_buffer), m as usize * batch_count as usize);
        let (mi, c, st, n) = (m as i64, batch_count as i64, batch_stride as i64, batch_count as u64);
        // SAFETY: the arrays hold `batch_count` systems of `m` rows at `batch_stride`, the buffer the parts
        // rocSPARSE's size gives.
        unsafe {
            if T::COMPLEX {
                let name = format!("gpsv_gqr_{}", T::T);
                h.launch(&kernels::prec, &name, n, &args![mi, c, st, ds, dl, d, du, dw, w[0], w[1], x])
            } else {
                let name = format!("gpsv_hqr_{}", T::T);
                h.launch(&kernels::prec, &name, n, &args![mi, c, st, ds, dl, d, du, dw, x, w[0], w[1], w[2]])
            }
        }
    })
}
