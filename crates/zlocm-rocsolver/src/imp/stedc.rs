//! rocSOLVER's tridiagonal eigensolvers on the device, launched as rocSOLVER launches them (`kernels/stedc.cu`):
//! sterf (one thread per problem), steqr (one block per problem), and stedc's divide and conquer
//! (rocsolver_stedc_template: steqr on 2^levs sub-blocks, then per level the deflation, the secular equations, the
//! vector updates and their product, and the final sort).

use super::common::*;
use super::l3::{self, Ex};
use crate::run::{Run, STEDC, Sizes};

/// rocSOLVER's STEDC_MIN_DC_SIZE: below it stedc runs steqr.
pub const STEDC_MIN_DC_SIZE: i64 = 16;

/// The most problems one launch covers in the grid's y dimension.
const YMAX: i64 = 65535;

/// stedc_num_levels: the number of times the matrix is halved (2^levels sub-blocks).
fn num_levels(n: i64) -> i64 {
    if n <= 16 { 0 } else { (n as f64).log2().ceil() as i64 - 4 }
}

/// The problems j0.. of `b` (elements of `elem` bytes).
fn skip<T>(b: Buf<T>, j0: i64, elem: usize) -> Buf<T> {
    if b.p.is_null() || j0 == 0 {
        return b;
    }
    let step = if b.arr != 0 { 8 } else { b.stride * elem as i64 };
    b.moved((b.p as i64 + j0 * step) as *mut std::ffi::c_void, b.stride, b.off)
}

/// The ints of problems j0...
fn iskip(b: Ints, j0: i64) -> Ints {
    let e = b.elem();
    skip(b, j0, e)
}

/// `f(j0, count)` over the batch in pieces the grid's y dimension holds.
fn pieces(batch: i64, mut f: impl FnMut(i64, i64) -> Result<(), Status>) -> Result<(), Status> {
    let mut j0 = 0;
    while j0 < batch {
        let nb = (batch - j0).min(YMAX);
        f(j0, nb)?;
        j0 += nb;
    }
    Ok(())
}

fn g(n: i64) -> u32 {
    n.max(0) as u32
}

/// Sets C to the identity (n x n) in each problem.
pub fn ident<T: Elem>(run: &Run, n: i64, c: Buf<T>, ldc: i64, batch: i64) -> Result<(), Status> {
    let name = format!("ident_k_{}", T::P);
    pieces(batch, |j0, nb| {
        let c = skip(c, j0, size_of::<T>());
        let (n32, ldc32) = (n as i32, ldc as i32);
        run.launch_dims(&STEDC, &name, (g(n), g(nb), 1), (256, 1, 1), &args![n32, c, ldc32])
    })
}

/// rocSOLVER's sterf kernel: eigenvalues ascending into D, info set (one thread per problem).
pub fn sterf<T: Elem>(run: &Run, n: i64, d: Buf<Re<T>>, e: Buf<Re<T>>, info: Ints, batch: i64) -> Result<(), Status> {
    let name = format!("sterf_k_{}", <Re<T> as Elem>::P);
    let (n32, b32) = (n as i32, batch as i32);
    run.launch_dims(&STEDC, &name, (g(batch), 1, 1), (1, 1, 1), &args![n32, d, e, info, b32])
}

/// The workspace of [`steqr`]: 2 n reals per problem.
pub fn steqr_size<T: Elem>(sz: &mut Sizes, n: i64, batch: i64) {
    sz.work::<Re<T>>(2 * n, batch);
}

/// rocSOLVER's steqr kernel: C := C Q (C set to the identity first when `ident`), eigenvalues ascending, info set.
pub fn steqr<T: Elem>(
    run: &mut Run,
    set_ident: bool,
    n: i64,
    d: Buf<Re<T>>,
    e: Buf<Re<T>>,
    c: Buf<T>,
    ldc: i64,
    info: Ints,
    batch: i64,
) -> Result<(), Status> {
    let w = run.work::<Re<T>>(2 * n, batch).p as u64;
    if set_ident {
        ident(run, n, c, ldc, batch)?;
    }
    let name = format!("steqr_k_{}", T::P);
    pieces(batch, |j0, nb| {
        let rs = size_of::<Re<T>>();
        let (d, e, c, info) = (skip(d, j0, rs), skip(e, j0, rs), skip(c, j0, size_of::<T>()), iskip(info, j0));
        let w = w + (j0 * 2 * n) as u64 * rs as u64;
        let (n32, ldc32) = (n as i32, ldc as i32);
        run.launch_dims(&STEDC, &name, (1, g(nb), 1), (64, 1, 1), &args![n32, d, e, c, ldc32, info, w])
    })
}

/// The workspace of [`stedc`] with vectors (`kind` 1: C := C Q, 2: C := Q), divide and conquer from
/// [`STEDC_MIN_DC_SIZE`] on: work 2 n, tempvect n^2 (kind 1), tempgemm 2 n^2 and tmpz 10 n reals, splits 13 n
/// integers per problem.
pub fn stedc_size<T: Elem>(sz: &mut Sizes, kind: i32, n: i64, batch: i64) {
    if kind == 0 || n <= 1 {
        return;
    }
    if n < STEDC_MIN_DC_SIZE {
        steqr_size::<T>(sz, n, batch);
        return;
    }
    sz.work::<Re<T>>(2 * n, batch);
    if kind == 1 {
        sz.work::<Re<T>>(n * n, batch);
    }
    sz.work::<Re<T>>(2 * n * n, batch).work::<Re<T>>(10 * n, batch).work::<i32>(13 * n, batch);
    let merges = 1i64 << (num_levels(n) - 1).max(0);
    Ex::size(sz, ex_batch(n, batch), 0);
    sz.add(3 * 8 * merges as usize);
}

/// The largest batch an [`Ex`] of stedc's serves: a piece of the batch, or a level's merges.
pub fn ex_batch(n: i64, batch: i64) -> i64 {
    batch.min(YMAX).max(1i64 << (num_levels(n) - 1).max(0))
}

/// A piece of [`local_gemm`]'s copies: C from problem j0 on, the buffers' byte offset of j0, the piece's size.
type Piece<'a, T> = dyn Fn(&Run, Buf<T>, u64, u32) -> Result<(), Status> + 'a;

/// local_gemm: C := C V for the `ex.batch` problems (C n x n of T, V real), through the real buffers `temp` and
/// `work` (n x n, ld n, n^2 per problem): rocsolver_gemm temp = C V (complex C: its real, then its imaginary part,
/// each copied to `work` first), then temp copied into C (copy_mat). The copies run in pieces of at most 65535
/// problems (the grid's y limit); the gemms take the whole batch.
pub fn local_gemm<T: Elem>(
    ex: &mut Ex,
    n: i64,
    c: Buf<T>,
    ldc: i64,
    v: Buf<Re<T>>,
    ldv: i64,
    temp: u64,
    work: u64,
) -> Result<(), Status> {
    let (one, zero) = (<Re<T> as Elem>::mk(1.0, 0.0), <Re<T> as Elem>::mk(0.0, 0.0));
    let (n32, ldc32, batch) = (n as i32, ldc as i32, ex.batch);
    let per = (n * n) as u64 * size_of::<Re<T>>() as u64;
    let tb: Buf<Re<T>> = Buf::new(temp as *mut _, n * n);
    let pieces = |run: &Run, f: &Piece<T>| {
        let mut j0 = 0;
        while j0 < batch {
            let nb = (batch - j0).min(YMAX);
            f(run, skip(c, j0, size_of::<T>()), j0 as u64 * per, nb as u32)?;
            j0 += nb;
        }
        Ok(())
    };
    if !T::COMPLEX {
        l3::rgemm(ex, b'N', b'N', n, n, n, one, c.cast(), ldc, v, ldv, zero, tb, n)?;
        let (no, nosplits) = (0i32, 0u64);
        let name = format!("stedc_copy_c_{}", T::P);
        return pieces(ex.run, &|run, c, off, nb| {
            let t: Buf<Re<T>> = Buf::new((temp + off) as *mut _, n * n);
            run.launch_dims(&STEDC, &name, (g(n), nb, 1), (512, 1, 1), &args![n32, t, n32, c, ldc32, nosplits, no])
        });
    }
    let wb: Buf<Re<T>> = Buf::new(work as *mut _, n * n);
    let name = format!("stedc_part_{}", T::P);
    for imag in [0i32, 1] {
        let name = &name;
        let part = |buf: u64, to_c: i32| {
            move |run: &Run, c: Buf<T>, off: u64, nb: u32| {
                let b = buf + off;
                run.launch_dims(&STEDC, name, (g(n), nb, 1), (256, 1, 1), &args![n32, c, ldc32, b, imag, to_c])
            }
        };
        pieces(ex.run, &part(work, 0))?;
        l3::rgemm(ex, b'N', b'N', n, n, n, one, wb, n, v, ldv, zero, tb, n)?;
        pieces(ex.run, &part(temp, 1))?;
    }
    Ok(())
}

/// rocsolver_stedc_template with vectors (`kind` 1: C := C Q, 2: C := Q; kind 0 is sterf's, run by the caller).
/// info must be zero; it gets the sub-blocks' unconverged off-diagonal elements.
pub fn stedc<T: Elem>(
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
    if n == 1 {
        return ident(run, 1, c, ldc, batch);
    }
    if n < STEDC_MIN_DC_SIZE {
        return steqr(run, kind == 2, n, d, e, c, ldc, info, batch);
    }
    let rs = size_of::<Re<T>>();
    let w = run.work::<Re<T>>(2 * n, batch).p as u64;
    let tempvect = if kind == 1 { run.work::<Re<T>>(n * n, batch).p as u64 } else { 0 };
    let tempgemm = run.work::<Re<T>>(2 * n * n, batch).p as u64;
    let tmpz = run.work::<Re<T>>(10 * n, batch).p as u64;
    let splits = run.work::<i32>(13 * n, batch).p as u64;
    run.zero(tempgemm, (2 * n * n * batch) as usize * rs)?;
    let merges_max = 1i64 << (num_levels(n) - 1).max(0);
    let warr = run.take(3 * 8 * merges_max as usize);
    let ex = &mut Ex::new(run, ex_batch(n, batch), 0);
    // V: the tridiagonal's eigenvectors, in C itself (as reals) when C := Q
    let k = if T::COMPLEX { 2 } else { 1 };
    let (v, ldv): (Buf<Re<T>>, i64) = if kind == 2 {
        (c.cast::<Re<T>>().moved(c.p, c.stride * k, c.off * k), ldc * k)
    } else {
        (Buf::new(tempvect as *mut _, n * n), n)
    };
    let levs = num_levels(n);
    let blks = 1i64 << levs;
    let (one, zero) = (<Re<T> as Elem>::mk(1.0, 0.0), <Re<T> as Elem>::mk(0.0, 0.0));
    let p = <Re<T> as Elem>::P;
    let kn = |s: &str| format!("{s}_{p}");
    let n32 = n as i32;
    let ldv32 = ldv as i32;
    pieces(batch, |j0, nb| {
        let (d, e, v) = (skip(d, j0, rs), skip(e, j0, rs), skip(v, j0, rs));
        let info = iskip(info, j0);
        let w = w + (j0 * 2 * n) as u64 * rs as u64;
        let tg = tempgemm + (j0 * 2 * n * n) as u64 * rs as u64;
        let tz = tmpz + (j0 * 10 * n) as u64 * rs as u64;
        let sp = splits + (j0 * 13 * n) as u64 * 4;
        let vecs: Buf<Re<T>> = Buf::new(tg as *mut _, 2 * n * n);
        let nb32 = nb as i32;
        let gy = g(nb);
        ident(ex.run, n, v, ldv, nb)?;
        // 1. divide
        let (l32, b32) = (levs as i32, blks as i32);
        let groups = (nb - 1) / 512 + 1;
        ex.run.launch_dims(
            &STEDC,
            &kn("stedc_divide"),
            (g(groups), 1, 1),
            (512, 1, 1),
            &args![l32, b32, n32, d, e, nb32, sp],
        )?;
        // 2. solve the sub-blocks
        ex.run.launch_dims(
            &STEDC,
            &kn("stedc_solve"),
            (g(blks), gy, 1),
            (64, 1, 1),
            &args![l32, n32, d, e, v, ldv32, info, w, sp],
        )?;
        // 3. merge, level by level
        for lev in 0..levs {
            let k32 = lev as i32;
            let n_merges = 1i64 << (levs - lev - 1);
            let gd = g((n - 1) / 512 + 1);
            ex.run.launch_dims(&STEDC, "stedc_update_splits_k", (1, gy, 1), (512, 1, 1), &args![l32, k32, n32, sp])?;
            ex.run.launch_dims(
                &STEDC,
                &kn("stedc_deflate_zero"),
                (g(n_merges), gy, 1),
                (512, 1, 1),
                &args![k32, n32, d, e, v, ldv32, tz, sp],
            )?;
            ex.run.launch_dims(&STEDC, &kn("stedc_sort_d"), (g(n), gy, 1), (512, 1, 1), &args![k32, n32, d, tz, sp])?;
            ex.run.launch_dims(&STEDC, &kn("stedc_cand_flags"), (gd, gy, 1), (512, 1, 1), &args![k32, n32, tz, sp])?;
            ex.run.launch_dims(
                &STEDC,
                &kn("stedc_deflate_count"),
                (gd, gy, 1),
                (512, 1, 1),
                &args![k32, n32, tz, sp],
            )?;
            ex.run.launch_dims(
                &STEDC,
                &kn("stedc_deflate_apply"),
                (gd, gy, 1),
                (512, 1, 1),
                &args![k32, n32, tz, sp],
            )?;
            ex.run.launch_dims(
                &STEDC,
                &kn("stedc_rotate"),
                (g(n), gy, 1),
                (512, 1, 1),
                &args![k32, n32, v, ldv32, tz, sp],
            )?;
            ex.run.launch_dims(
                &STEDC,
                &kn("stedc_sort_dz"),
                (g(n), gy, 1),
                (512, 1, 1),
                &args![k32, n32, d, tz, sp],
            )?;
            ex.run.launch_dims(
                &STEDC,
                &kn("stedc_copy_d"),
                (g(n), gy, 1),
                (512, 1, 1),
                &args![k32, n32, d, tz, tg, sp],
            )?;
            let (no, yes) = (0i32, 1i32);
            ex.run.launch_dims(
                &STEDC,
                &kn("stedc_copy_c"),
                (g(n), gy, 1),
                (512, 1, 1),
                &args![n32, v, ldv32, vecs, n32, sp, no],
            )?;
            ex.run.launch_dims(
                &STEDC,
                &kn("stedc_copy_c"),
                (g(n), gy, 1),
                (512, 1, 1),
                &args![n32, vecs, n32, v, ldv32, sp, yes],
            )?;
            ex.run.launch_dims(
                &STEDC,
                &kn("stedc_values_solve"),
                (g((n - 1) / 4 + 1), gy, 1),
                (4, 1, 1),
                &args![k32, n32, tz, tg, sp],
            )?;
            ex.run.launch_dims(
                &STEDC,
                &kn("stedc_rescale"),
                (g(n), gy, 1),
                (512, 1, 1),
                &args![k32, n32, d, tz, tg, sp],
            )?;
            ex.run.launch_dims(
                &STEDC,
                &kn("stedc_vectors"),
                (g(n), gy, 1),
                (512, 1, 1),
                &args![k32, n32, tz, tg, sp],
            )?;
            // the level's product vecs = V etmpd (rocsolver_gemm, padded: n x n x n, or per merge block for one
            // large problem)
            let etmpd: Buf<Re<T>> = Buf::new((tg + (n * n) as u64 * rs as u64) as *mut _, 2 * n * n);
            if n <= 1024 || batch > 1 {
                ex.batch = nb;
                l3::rgemm(ex, b'N', b'N', n, n, n, one, v, ldv, etmpd, n, zero, vecs, n)?;
            } else {
                ex.run.zero(tg, (n * n) as usize * rs)?;
                // V is tempvect or a strided C (rocSOLVER's V is a plain S*: stedc has no batched form)
                let v0 = v.addr(0, rs);
                let (vecs0, etmpd0) = (tg, tg + (n * n) as u64 * rs as u64);
                if n % n_merges == 0 {
                    let sz = n / n_merges;
                    ex.batch = n_merges;
                    let a: Buf<Re<T>> = Buf::new(v0 as *mut _, sz * ldv + sz);
                    let b: Buf<Re<T>> = Buf::new(etmpd0 as *mut _, sz * n + sz);
                    let c: Buf<Re<T>> = Buf::new(vecs0 as *mut _, sz * n + sz);
                    l3::rgemm(ex, b'N', b'N', sz, sz, sz, one, a, ldv, b, n, zero, c, n)?;
                } else {
                    // the merge blocks' sizes (ns[0] and ns[0] + 1), each size's blocks one batched call
                    let lvl = levs - lev - 1;
                    let mut ns = vec![0i64; n_merges as usize];
                    ns[0] = n;
                    for i in 0..lvl {
                        for j in (1..=(1usize << i)).rev() {
                            let t = ns[j - 1];
                            ns[j * 2 - 1] = t / 2 + (t & 1);
                            ns[j * 2 - 2] = t / 2;
                        }
                    }
                    // the pointer arrays of both sizes, written on the stream (rocSOLVER: host-built, copied with
                    // hipMemcpyAsync)
                    let nb0 = ns.iter().filter(|&&x| x == ns[0]).count();
                    let nbs = [nb0, ns.len() - nb0];
                    let (lvl32, rs32, nb032) = (lvl as i32, rs as i32, nbs[0] as i32);
                    ex.run.launch_dims(
                        &STEDC,
                        "stedc_merge_ptrs",
                        (1, 1, 1),
                        (1, 1, 1),
                        &args![n, lvl32, v0, ldv, etmpd0, vecs0, rs32, nb032, warr],
                    )?;
                    let mut off = warr;
                    for (i, &nbb) in nbs.iter().enumerate() {
                        let nsb = ns[0] + i as i64;
                        if nbb == 0 {
                            continue;
                        }
                        ex.batch = nbb as i64;
                        let arr = |k: usize| Buf::<Re<T>>::array((off + (k * 8 * nbb) as u64) as *mut _);
                        l3::rgemm(ex, b'N', b'N', nsb, nsb, nsb, one, arr(0), ldv, arr(1), n, zero, arr(2), n)?;
                        off += (3 * 8 * nbb) as u64;
                    }
                }
            }
            ex.run.launch_dims(
                &STEDC,
                &kn("stedc_update"),
                (g(n), gy, 1),
                (512, 1, 1),
                &args![k32, n32, d, v, ldv32, tz, tg, sp],
            )?;
        }
        // 4. C := C V, or V's reals into complex C; then the sort
        let c = skip(c, j0, size_of::<T>());
        let ldc32 = ldc as i32;
        let tp = T::P;
        let buf: Buf<T> = Buf::new(tg as *mut _, n * n);
        if kind == 1 {
            ex.batch = nb;
            local_gemm::<T>(ex, n, c, ldc, v, ldv, tg, tg + (nb * n * n) as u64 * rs as u64)?;
        } else if T::COMPLEX {
            ex.run.launch_dims(
                &STEDC,
                &format!("stedc_real_to_c_{tp}"),
                (g(n), gy, 1),
                (256, 1, 1),
                &args![n32, c, ldc32, tg],
            )?;
            ex.run.launch_dims(
                &STEDC,
                &format!("stedc_real_from_{tp}"),
                (g(n), gy, 1),
                (256, 1, 1),
                &args![n32, c, ldc32, tg],
            )?;
        }
        let dsave: Buf<Re<T>> = Buf::new(tz as *mut _, n);
        let no = 0i32;
        ex.run.launch_dims(
            &STEDC,
            &kn("stedc_copy_c"),
            (1, gy, 1),
            (512, 1, 1),
            &args![n32, d, n32, dsave, n32, sp, no],
        )?;
        ex.run.launch_dims(
            &STEDC,
            &format!("stedc_copy_c_{tp}"),
            (g(n), gy, 1),
            (512, 1, 1),
            &args![n32, c, ldc32, buf, n32, sp, no],
        )?;
        ex.run.launch_dims(
            &STEDC,
            &format!("stedc_sort_{tp}"),
            (g(n), gy, 1),
            (512, 1, 1),
            &args![n32, dsave, d, buf, n32, c, ldc32],
        )
    })
}
