//! rocSOLVER's stedcj on the device, launched as rocsolver_stedcj_template launches it (`kernels/stedcj.cu`): the
//! split into independent blocks, their division into sub-blocks, the sub-blocks by Jacobi (run_syevj), the merges
//! level by level (deflation, secular equations, vectors by the internal product, update), C times the vectors
//! (local_gemm) and the sort.

use super::common::*;
use super::l3::Ex;
use crate::run::{STEDCJ, Sizes};
use zlocm_kernels::{Kernels, Shape};

/// rocSOLVER's STEDCJ_BDIM: the threads of the main kernels.
const BDIM: u32 = 512;
/// rocSOLVER's STEDC_NUM_SPLIT_BLKS: the split blocks a launch takes in parallel.
const SPLIT_BLKS: u32 = 8;
/// The most problems one launch covers in the grid's z dimension.
const ZMAX: i64 = 65535;

/// stedcj_num_levels.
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

/// An even bound on the sub-blocks' sizes of any split block of at most n rows: the shared memory of the solve
/// kernel holds this many integers, then this many reals.
fn max_sub_block(n: i64) -> i64 {
    let m = (1..=n).map(|bs| (bs - 1) / (1 << num_levels(bs)) + 1).max().unwrap_or(1);
    m + m % 2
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

/// The workspace of [`stedcj`] (rocsolver_stedcj_getMemorySize): the solver's (n^2 + 2 reals), tempvect (n^2),
/// tempgemm (2 n^2), tmpz (2 n) per problem, and splits (5 n + 2 integers).
pub fn stedcj_size<T: Elem>(sz: &mut Sizes, n: i64, batch: i64) {
    if n <= 1 {
        return;
    }
    sz.work::<Re<T>>(n * n + 2, batch).work::<Re<T>>(n * n, batch).work::<Re<T>>(2 * n * n, batch);
    sz.work::<Re<T>>(2 * n, batch).work::<i32>(5 * n + 2, batch);
    Ex::size(sz, batch.min(ZMAX), 0);
}

/// rocsolver_stedcj_template for n > 1 after the info reset (`kind` 1: C := C Q, 2: C := Q, 0: no vectors, C left
/// alone). info gets the last sub-block's Jacobi info.
pub fn stedcj<T: Elem>(
    run: &mut Run,
    kind: i32,
    n: i64,
    d: Buf<Re<T>>,
    e: Buf<Re<T>>,
    c: Buf<T>,
    ldc: i64,
    info: Ints,
    batch: i64,
) -> Result<(), Status> {
    let rs = size_of::<Re<T>>() as u64;
    let w0 = run.work::<Re<T>>(n * n + 2, batch).p as u64;
    let tempvect = run.work::<Re<T>>(n * n, batch).p as u64;
    let tempgemm = run.work::<Re<T>>(2 * n * n, batch).p as u64;
    let tmpz = run.work::<Re<T>>(2 * n, batch).p as u64;
    let splits = run.work::<i32>(5 * n + 2, batch).p as u64;
    if kind == 2 {
        super::stedc::ident(run, n, c, ldc, batch)?;
    }
    let ex = &mut Ex::new(run, batch.min(ZMAX), 0);
    let maxlevs = num_levels(n);
    let maxblks = 1i64 << maxlevs;
    let p = <Re<T> as Elem>::P;
    let tp = T::P;
    let kn = |s: &str| format!("{s}_{p}");
    let (n32, ldt32, ldc32) = (n as i32, n as i32, ldc as i32);
    let shoff = max_sub_block(n);
    let shoff32 = shoff as i32;
    let solve_shared = (shoff as u64 * (4 + rs)) as u32;
    let mut j0 = 0;
    while j0 < batch {
        let nb = (batch - j0).min(ZMAX);
        let gz = g(nb);
        let (d, e) = (skip(d, j0, rs as usize), skip(e, j0, rs as usize));
        let info = skip(info, j0, info.elem());
        let w = w0 + (j0 * (n * n + 2)) as u64 * rs;
        let tv = tempvect + (j0 * n * n) as u64 * rs;
        let tg = tempgemm + (j0 * 2 * n * n) as u64 * rs;
        let tz = tmpz + (j0 * 2 * n) as u64 * rs;
        let sp = splits + (j0 * (5 * n + 2)) as u64 * 4;
        let v: Buf<Re<T>> = Buf::new(tv as *mut _, n * n);
        let launch = |run: &Run, k: &Kernels, name: &str, grid, block, shared, args: &[*const std::ffi::c_void]| {
            run.launch_shape(k, name, "", Shape { grid, block, shared }, args)
        };
        super::stedc::ident(ex.run, n, v, n, nb)?;
        launch(ex.run, &STEDCJ, &kn("stedcj_split"), (gz, 1, 1), (1, 1, 1), 0, &args![n32, d, e, sp])?;
        // 1. divide
        launch(ex.run, &STEDCJ, &kn("stedcj_divide"), (gz, 1, 1), (BDIM, 1, 1), 0, &args![n32, d, e, sp])?;
        // 2. solve the sub-blocks
        launch(
            ex.run,
            &STEDCJ,
            &kn("stedcj_solve"),
            (g(maxblks), SPLIT_BLKS, gz),
            (BDIM, 1, 1),
            solve_shared,
            &args![n32, d, e, v, ldt32, info, w, sp, shoff32],
        )?;
        // 3. merge, level by level
        let shared1 = 2 * BDIM * rs as u32;
        let shared3 = BDIM * rs as u32;
        let numgrps3 = g(((n - 1) / maxblks + 1) * maxblks);
        for k in 0..maxlevs {
            let k32 = k as i32;
            let numgrps2 = g(1 << (maxlevs - 1 - k));
            let grid2 = (numgrps2, SPLIT_BLKS, gz);
            let grid3 = (numgrps3, SPLIT_BLKS, gz);
            let blk = (BDIM, 1, 1);
            launch(
                ex.run,
                &STEDCJ,
                &kn("stedcj_prepare"),
                grid2,
                blk,
                shared1,
                &args![k32, n32, d, e, v, ldt32, tz, tg, sp],
            )?;
            launch(ex.run, &STEDCJ, &kn("stedcj_values"), grid2, blk, 0, &args![k32, n32, d, e, tz, tg, sp])?;
            launch(
                ex.run,
                &STEDCJ,
                &kn("stedcj_vectors"),
                grid3,
                blk,
                shared3,
                &args![k32, n32, v, ldt32, tz, tg, sp],
            )?;
            launch(
                ex.run,
                &STEDCJ,
                &kn("stedcj_update"),
                grid3,
                blk,
                shared3,
                &args![k32, n32, d, v, ldt32, tz, tg, sp],
            )?;
        }
        // 4. C := C V (local_gemm: the product into tempgemm, copied back), then the sort
        let c = if kind == 0 { Buf::null() } else { skip(c, j0, size_of::<T>()) };
        if kind != 0 {
            ex.batch = nb;
            let work = w0 + (j0 * n * n) as u64 * rs;
            super::stedc::local_gemm::<T>(ex, n, c, ldc, v, n, tg, work)?;
        }
        launch(
            ex.run,
            &STEDCJ,
            &format!("stedcj_sort_{tp}"),
            (1, 1, gz),
            (256, 1, 1),
            0,
            &args![n32, d, c, ldc32, sp],
        )?;
        j0 += nb;
    }
    Ok(())
}
