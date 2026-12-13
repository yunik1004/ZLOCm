//! rocSOLVER's stedcx on the device, launched as rocsolver_stedcx_template launches it (`kernels/stedcx.cu`): the
//! split into independent blocks with the search range of the partial decomposition (stebz's splitting), their
//! division into sub-blocks, the sub-blocks by steqr, the merges level by level (deflation, secular equations,
//! vectors by the internal product, update), the synthesis of the eigenpairs in range, C times the vectors
//! (local_gemm: rocsolver_gemm, as [`l3::rgemm`], and its copies) and the sort.

use super::common::*;
use super::l3::Ex;
use super::stedc::ident;
use crate::log::Ch;
use crate::run::{STEDCX, Sizes};
use zlocm_kernels::Shape;

/// rocSOLVER's SYEVDX_MIN_DC_SIZE: syevdx and sygvdx with vectors run stedcx from this order on.
pub const SYEVDX_MIN_DC_SIZE: i64 = 16;
/// rocSOLVER's STEDCX_BDIM: the threads of the main kernels.
const BDIM: u32 = 512;
/// rocSOLVER's STEBZ_SPLIT_THDS: the threads of the split kernel.
const SPLIT_THDS: u32 = 256;
/// rocSOLVER's STEDC_NUM_SPLIT_BLKS: the split blocks a launch takes in parallel.
const SPLIT_BLKS: u32 = 8;
/// The most problems one launch covers in the grid's y or z dimension.
const ZMAX: i64 = 65535;

/// stedcx_num_levels.
fn num_levels(n: i64) -> i64 {
    match n {
        ..=2 => 0,
        3..=4 => 1,
        5..=32 => 2,
        33..=232 => 4,
        233..=295 => 5,
        296..=1946 => 7,
        _ => 8,
    }
}

fn g(n: i64) -> u32 {
    n.max(0) as u32
}

/// The problems j0.. of `b` (elements of `elem` bytes).
fn skip<T>(b: Buf<T>, j0: i64, elem: usize) -> Buf<T> {
    if b.p.is_null() || j0 == 0 {
        return b;
    }
    let step = if b.arr != 0 { 8 } else { b.stride * elem as i64 };
    b.moved((b.p as i64 + j0 * step) as *mut std::ffi::c_void, b.stride, b.off)
}

/// Reals of stedcx's work_stack per problem: the split's 4 n + 2, or local_gemm's n^2 for complex C.
fn stack<T: Elem>(n: i64) -> i64 {
    if T::COMPLEX { (4 * n + 2).max(n * n) } else { 4 * n + 2 }
}

/// The workspace of [`stedcx`] besides its `Ex` (rocsolver_stedcx_getMemorySize): per problem the work stack
/// ([`stack`]), steqr's 2 n, tempvect n^2, tempgemm 2 n^2 and tmpz 3 n reals, and splits 5 n + 2 integers; none for
/// n <= 1.
pub fn stedcx_size<T: Elem>(sz: &mut Sizes, n: i64, batch: i64) {
    if n <= 1 {
        return;
    }
    sz.work::<Re<T>>(stack::<T>(n), batch).work::<Re<T>>(2 * n, batch).work::<Re<T>>(n * n, batch);
    sz.work::<Re<T>>(2 * n * n, batch).work::<Re<T>>(3 * n, batch).work::<i32>(5 * n + 2, batch);
}

/// rocsolver_stedcx_template: info reset, then for n = 1 the single eigenvalue (C(0, 0) = 1 with vectors), else
/// the divide and conquer of the tridiagonal (d, e) with the eigenpairs of `rk`'s range (0 all, 1 [vl, vu] as the
/// synthesis keeps them from stebz's bounds, 2 il..iu): nev, w ascending, and C := C Q's first nev columns (`kind` 2:
/// C set to the identity first; 1: C holds the matrix reduced to tridiagonal form; 0: C is not referenced, where
/// rocSOLVER's still multiplies and sorts it). d and e are overwritten; info gets the sub-blocks' steqr infos.
pub fn stedcx<T: Elem>(
    ex: &mut Ex,
    kind: i32,
    rk: i32,
    n: i64,
    vl: f64,
    vu: f64,
    il: i64,
    iu: i64,
    d: Buf<Re<T>>,
    e: Buf<Re<T>>,
    nev: Ints,
    w: Buf<Re<T>>,
    c: Buf<T>,
    ldc: i64,
    info: Ints,
    batch: i64,
) -> Result<(), Status> {
    let _log = crate::logged!(rocsolver "stedcx", "erange:" => Ch(b"AVI"[rk.clamp(0, 2) as usize]), "n:" => n,
        "vl:" => vl, "vu:" => vu, "il:" => il, "iu:" => iu, "shiftC:" => c.off, "ldc:" => ldc, "bc:" => batch);
    let batch = batch.min(ex.batch);
    set_ints(ex.run, info, 1, 0, batch)?;
    let rs = size_of::<Re<T>>();
    let (vlr, vur) = (<Re<T> as Elem>::mk(vl, 0.0), <Re<T> as Elem>::mk(vu, 0.0));
    let p = <Re<T> as Elem>::P;
    let tp = T::P;
    let kn = |s: &str| format!("{s}_{p}");
    let (n32, rk32, il32, iu32) = (n as i32, rk, il as i32, iu as i32);
    let launch = |run: &Run, name: &str, grid, block, shared, args: &[*const std::ffi::c_void]| {
        run.launch_shape(&STEDCX, name, "", Shape { grid, block, shared }, args)
    };
    let pieces = |f: &mut dyn FnMut(i64, i64) -> Result<(), Status>| -> Result<(), Status> {
        let mut j0 = 0;
        while j0 < batch {
            let nb = (batch - j0).min(ZMAX);
            f(j0, nb)?;
            j0 += nb;
        }
        Ok(())
    };
    if n == 1 {
        if kind != 0 {
            ident(ex.run, 1, c, ldc, batch)?;
        }
        let run = &*ex.run;
        return pieces(&mut |j0, nb| {
            let (d, w, nev) = (skip(d, j0, rs), skip(w, j0, rs), skip(nev, j0, nev.elem()));
            launch(run, &kn("stedcx_case1"), (g(nb), 1, 1), (1, 1, 1), 0, &args![rk32, vlr, vur, d, nev, w])
        });
    }
    if n <= 1 {
        return Ok(());
    }
    let stk = stack::<T>(n);
    let work = ex.run.work::<Re<T>>(stk, batch).p as u64;
    let wsteqr = ex.run.work::<Re<T>>(2 * n, batch).p as u64;
    let tempvect = ex.run.work::<Re<T>>(n * n, batch).p as u64;
    let tempgemm = ex.run.work::<Re<T>>(2 * n * n, batch).p as u64;
    let tmpz = ex.run.work::<Re<T>>(3 * n, batch).p as u64;
    let splits = ex.run.work::<i32>(5 * n + 2, batch).p as u64;
    if kind == 2 {
        ident(ex.run, n, c, ldc, batch)?;
    }
    let tv: Buf<Re<T>> = Buf::new(tempvect as *mut _, n * n);
    ident(ex.run, n, tv, n, batch)?;
    let maxlevs = num_levels(n);
    let maxblks = 1i64 << maxlevs;
    let rs64 = rs as u64;
    {
        let run = &*ex.run;
        pieces(&mut |j0, nb| {
            let gz = g(nb);
            let (d, e, w) = (skip(d, j0, rs), skip(e, j0, rs), skip(w, j0, rs));
            let (nev, info) = (skip(nev, j0, nev.elem()), skip(info, j0, info.elem()));
            let wk = work + (j0 * (4 * n + 2)) as u64 * rs64;
            let wq = wsteqr + (j0 * 2 * n) as u64 * rs64;
            let tvj = tempvect + (j0 * n * n) as u64 * rs64;
            let tg = tempgemm + (j0 * 2 * n * n) as u64 * rs64;
            let tz = tmpz + (j0 * 2 * n) as u64 * rs64;
            let sp = splits + (j0 * (5 * n + 2)) as u64 * 4;
            let v: Buf<Re<T>> = Buf::new(tvj as *mut _, n * n);
            let ldt32 = n as i32;
            launch(
                run,
                &kn("stedcx_split"),
                (1, gz, 1),
                (SPLIT_THDS, 1, 1),
                0,
                &args![rk32, n32, vlr, vur, il32, iu32, d, e, w, sp, wk],
            )?;
            // 1. divide
            launch(run, &kn("stedcx_divide"), (gz, 1, 1), (BDIM, 1, 1), 0, &args![n32, d, e, sp])?;
            // 2. solve the sub-blocks
            launch(
                run,
                &kn("stedcx_solve"),
                (g(maxblks), SPLIT_BLKS, gz),
                (1, 1, 1),
                0,
                &args![n32, d, e, tvj, ldt32, info, wq, sp],
            )?;
            // 3. merge, level by level
            let shared1 = 2 * BDIM * rs as u32;
            let shared3 = BDIM * rs as u32;
            let numgrps3 = g(((n - 1) / maxblks + 1) * maxblks);
            for k in 0..maxlevs {
                let k32 = k as i32;
                let grid2 = (g(1 << (maxlevs - 1 - k)), SPLIT_BLKS, gz);
                let grid3 = (numgrps3, SPLIT_BLKS, gz);
                let blk = (BDIM, 1, 1);
                launch(run, &kn("stedcx_prepare"), grid2, blk, shared1, &args![k32, n32, d, e, v, ldt32, tz, tg, sp])?;
                launch(run, &kn("stedcx_values"), grid2, blk, 0, &args![k32, n32, d, e, tz, tg, sp])?;
                launch(run, &kn("stedcx_vectors"), grid3, blk, shared3, &args![k32, n32, v, ldt32, tz, tg, sp])?;
                launch(run, &kn("stedcx_update"), grid3, blk, shared3, &args![k32, n32, d, v, ldt32, tz, tg, sp])?;
            }
            // 4. the eigenpairs in range
            launch(
                run,
                &kn("stedcx_synthesis"),
                (1, gz, 1),
                (BDIM, 1, 1),
                0,
                &args![rk32, n32, il32, iu32, d, nev, w, tvj, ldt32, sp, wk],
            )
        })?;
    }
    // C := C tempvect (stedc's local_gemm: the product into tempgemm, copied back; a complex C part by part through
    // the work stack)
    let multiply = kind != 0;
    if multiply {
        ex.batch = batch;
        super::stedc::local_gemm::<T>(ex, n, c, ldc, tv, n, tempgemm, work)?;
    }
    // the sort
    let cs = if multiply { c } else { Buf::null() };
    let ldc32 = ldc as i32;
    let run = &*ex.run;
    pieces(&mut |j0, nb| {
        let (w, nev, c) = (skip(w, j0, rs), skip(nev, j0, nev.elem()), skip(cs, j0, size_of::<T>()));
        let sp = splits + (j0 * (5 * n + 2)) as u64 * 4;
        launch(run, &format!("stedcx_sort_{tp}"), (1, 1, g(nb)), (256, 1, 1), 0, &args![n32, w, c, ldc32, sp, nev])
    })
}
