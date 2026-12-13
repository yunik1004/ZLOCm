//! The strided-batched BLAS functions cuBLAS has only one batch at a time (`batched!` in blas.rs): every batch in
//! one launch of zlocm's generic kernels (`generic`), as rocBLAS's strided-batched kernels run, for the level-1
//! functions (axpy, scal, copy, swap, dot, nrm2, asum, iamax, iamin, rot), ger, symv, hemv, syr, her, syr2, her2,
//! trsv, trmv, the banded and packed functions (gbmv, sbmv, hbmv, tbmv, tbsv, spmv, hpmv, tpmv, tpsv, spr, spr2, hpr,
//! hpr2), symm, hemm, syrk, herk, syr2k, her2k, syrkx, herkx, gemmt, trsm, trmm, dgmm and geam, and rotg, rotmg and
//! rotm in device pointer mode (rocBLAS computes the first two on the host in host pointer mode, and refuses the
//! third). [`plan`] reads the call's arguments (by rocBLAS's parameter names) and takes the calls whose arguments are
//! all valid and whose sizes are positive; the others (argument errors and quick returns) keep the per-batch calls,
//! whose statuses are cuBLAS's checks'.

use crate::entry::Value;
use crate::generic::{self, Band, Op, Reduce, Sc, Shape, ty};
use crate::handle::Handle;
use crate::memory::Malloc;
use std::ffi::c_void;
use zlocm_rocblas_sys::rocblas_status;
use zlocm_rocblas_sys::rocblas_status_::*;

/// The work of one strided-batched call.
enum Job {
    Axpy {
        n: i64,
        alpha: Sc,
        x: Op,
        y: Op,
    },
    Scal {
        n: i64,
        alpha: Sc,
        x: Op,
    },
    Copy {
        n: i64,
        x: Op,
        y: Op,
        swap: bool,
    },
    Rot {
        n: i64,
        x: Op,
        y: Op,
        c: Sc,
        s: Sc,
    },
    Reduce {
        what: Reduce,
        n: i64,
        x: Op,
        y: Op,
        result: Op,
    },
    Amax {
        min: bool,
        wide: bool,
        n: i64,
        x: Op,
        result: Op,
    },
    Ger {
        conj: bool,
        m: i64,
        n: i64,
        alpha: Sc,
        x: Op,
        y: Op,
        a: Op,
    },
    Symv {
        herm: bool,
        upper: bool,
        n: i64,
        alpha: Sc,
        a: Op,
        x: Op,
        beta: Sc,
        y: Op,
    },
    Syr2 {
        herm: bool,
        upper: bool,
        n: i64,
        alpha: Sc,
        x: Op,
        y: Option<Op>,
        a: Op,
    },
    Trsv {
        upper: bool,
        trans: i32,
        unit: bool,
        n: i64,
        a: Op,
        x: Op,
    },
    Trmv {
        upper: bool,
        trans: i32,
        unit: bool,
        n: i64,
        a: Op,
        x: Op,
    },
    /// C (its `fill` triangle, or all) = alpha op(A) op(B) + beta C; `second`: the second product of syr2k / her2k.
    Shaped {
        ta: i32,
        tb: i32,
        mnk: (i64, i64, i64),
        alpha: Sc,
        a: (Op, Shape),
        b: (Op, Shape),
        beta: Sc,
        c: Op,
        fill: i32,
        herm: i32,
        second: Option<(Sc, i32)>,
    },
    Trsm {
        left: bool,
        upper: bool,
        trans: i32,
        unit: bool,
        m: i64,
        n: i64,
        alpha: Sc,
        a: Op,
        b: Op,
    },
    Trmm {
        left: bool,
        upper: bool,
        trans: i32,
        unit: bool,
        m: i64,
        n: i64,
        alpha: Sc,
        a: Op,
        b: Op,
        c: Op,
    },
    /// y = alpha op(M) x + beta y, M banded or packed.
    Bmv {
        band: Band,
        trans: i32,
        m: i64,
        n: i64,
        alpha: Sc,
        a: Op,
        x: Op,
        beta: Sc,
        y: Op,
    },
    /// x = op(M) x (tbmv, tpmv) or op(M)^-1 x (tbsv, tpsv: `solve`).
    Btmv {
        solve: bool,
        band: Band,
        trans: i32,
        n: i64,
        a: Op,
        x: Op,
    },
    PackedR2 {
        herm: bool,
        upper: bool,
        n: i64,
        alpha: Sc,
        x: Op,
        y: Option<Op>,
        a: Op,
    },
    Dgmm {
        left: bool,
        m: i64,
        n: i64,
        a: Op,
        x: Op,
        c: Op,
    },
    Geam {
        ta: i32,
        tb: i32,
        m: i64,
        n: i64,
        alpha: Sc,
        a: Op,
        beta: Sc,
        b: Op,
        c: Op,
        inplace: i32,
    },
    Rotg {
        a: Op,
        b: Op,
        c: Op,
        s: Op,
    },
    Rotmg {
        d1: Op,
        d2: Op,
        x1: Op,
        y1: Op,
        param: Op,
    },
    Rotm {
        n: i64,
        x: Op,
        y: Op,
        param: Op,
    },
}

/// A strided-batched call taken by zlocm's generic kernels: its work, type, batch count and workspace.
pub struct Plan {
    job: Job,
    ex: i32,
    batch: i64,
    work: Option<Malloc>,
}

/// The call's arguments by rocBLAS's parameter names (compared lowercased, without underscores: `stride_A` is
/// `stridea`).
struct Args<'a>(&'a [(&'a str, Value)]);

impl Args<'_> {
    fn get(&self, name: &str) -> Option<Value> {
        let norm = |s: &str| s.chars().filter(|&c| c != '_').map(|c| c.to_ascii_lowercase()).collect::<String>();
        let want = norm(name);
        self.0.iter().find(|(n, _)| norm(n) == want).map(|(_, v)| *v)
    }
    fn int(&self, name: &str) -> Option<i64> {
        match self.get(name)? {
            Value::Int(i) => Some(i),
            Value::Uint(u) => i64::try_from(u).ok(),
            _ => None,
        }
    }
    fn ptr(&self, name: &str) -> Option<*const c_void> {
        match self.get(name)? {
            Value::Ptr(p, _) if !p.is_null() => Some(p),
            _ => None,
        }
    }
    /// The vector `x` (increment `incx`, stride `stridex`) of type `t`.
    fn vector(&self, x: &str, t: i32) -> Option<Op> {
        let p = self.ptr(x)?;
        Some(Op::strided(p, 0, self.int(&format!("inc{x}"))?, self.int(&format!("stride{x}"))?, t))
    }
    /// The matrix `a` (leading dimension `lda`, stride `stridea`) of type `t`, if `lda` is at least `rows` (and 1).
    fn matrix(&self, a: &str, t: i32, rows: i64) -> Option<Op> {
        let a = a.to_ascii_lowercase();
        let ld = self.int(&format!("ld{a}"))?;
        if ld < rows.max(1) {
            return None;
        }
        Some(Op::strided(self.ptr(&a)?, 0, ld, self.int(&format!("stride{a}"))?, t))
    }
    /// The packed matrix `A` or `AP` (stride `stride_A`) of type `t`.
    fn packed(&self, t: i32) -> Option<Op> {
        let p = self.ptr("A").or_else(|| self.ptr("AP"))?;
        Some(Op::strided(p, 0, 1, self.int("stride_A")?, t))
    }
    /// The scalar operand `v` (stride `stride_v`) of type `t`, on the device.
    fn device_scalar(&self, v: &str, t: i32) -> Option<Op> {
        Some(Op::strided(self.ptr(v)?, 0, 1, self.int(&format!("stride_{v}"))?, t))
    }
    /// The operation `transA` (or `trans`).
    fn trans(&self) -> Option<i32> {
        op(self.int("transA").or_else(|| self.int("trans"))?)
    }
}

/// Upper (rocBLAS's or cuBLAS's value of a fill).
fn upper(v: i64) -> Option<bool> {
    match v {
        1 | 121 => Some(true),
        0 | 122 => Some(false),
        _ => None,
    }
}

/// The operation as the kernels take it: 0 none, 1 transpose, 2 conjugate transpose.
fn op(v: i64) -> Option<i32> {
    match v {
        0 | 111 => Some(0),
        1 | 112 => Some(1),
        2 | 113 => Some(2),
        _ => None,
    }
}

/// Unit (rocBLAS's or cuBLAS's value of a diagonal).
fn unit(v: i64) -> Option<bool> {
    match v {
        1 | 132 => Some(true),
        0 | 131 => Some(false),
        _ => None,
    }
}

/// Left (rocBLAS's or cuBLAS's value of a side).
fn left(v: i64) -> Option<bool> {
    match v {
        0 | 141 => Some(true),
        1 | 142 => Some(false),
        _ => None,
    }
}

fn real(t: i32) -> i32 {
    match t {
        ty::C => ty::S,
        ty::Z => ty::D,
        t => t,
    }
}

fn letter(c: u8) -> Option<i32> {
    Some(match c {
        b's' => ty::S,
        b'd' => ty::D,
        b'c' => ty::C,
        b'z' => ty::Z,
        _ => return None,
    })
}

/// The family of a strided-batched function and its types: (family, x's type, the scalars' type).
fn family(name: &str) -> Option<(&str, i32, i32)> {
    let base = name.strip_prefix("rocblas_")?;
    let base = base.strip_suffix("_64").unwrap_or(base).strip_suffix("_strided_batched")?;
    Some(match base {
        "scasum" => ("asum", ty::C, ty::S),
        "dzasum" => ("asum", ty::Z, ty::D),
        "scnrm2" => ("nrm2", ty::C, ty::S),
        "dznrm2" => ("nrm2", ty::Z, ty::D),
        "csscal" => ("scal", ty::C, ty::S),
        "zdscal" => ("scal", ty::Z, ty::D),
        "csrot" => ("rot", ty::C, ty::S),
        "zdrot" => ("rot", ty::Z, ty::D),
        _ if base.starts_with('i') => {
            let t = letter(*base.as_bytes().get(1)?)?;
            (&base[2..], t, t)
        }
        _ => {
            let t = letter(*base.as_bytes().first()?)?;
            (&base[1..], t, t)
        }
    })
}

/// The generic kernels' plan for the strided-batched call `name` with `args`, its workspace borrowed from the
/// handle; `None` for a call they do not take (see the module's documentation), which runs as before.
///
/// # Safety
/// The arguments are the caller's, as rocBLAS's function takes them (host scalars readable in host pointer mode).
pub unsafe fn plan(h: &mut Handle, name: &str, args: &[(&str, Value)]) -> Option<Plan> {
    let a = Args(args);
    let (fam, t, st) = family(name)?;
    let batch = a.int("batch_count")?;
    if batch < 1 {
        return None;
    }
    let is64 = name.ends_with("_64");
    let device = h.pointer_mode != 0;
    // SAFETY: the caller's scalars, of their types.
    let scalar = |p: &str, t: i32| -> Option<Sc> {
        let stride = if p == "alpha" && matches!(fam, "axpy" | "scal") { h.batch_alpha_stride } else { 0 };
        Some(unsafe { Sc::of(h, a.ptr(p)?, stride, t) })
    };
    let positive =
        |names: &[&str]| -> Option<()> { names.iter().all(|n| a.int(n).is_some_and(|v| v > 0)).then_some(()) };
    let mut work = 0usize;
    let job = match fam {
        "axpy" => {
            positive(&["n"])?;
            Job::Axpy { n: a.int("n")?, alpha: scalar("alpha", st)?, x: a.vector("x", t)?, y: a.vector("y", t)? }
        }
        "scal" => {
            positive(&["n", "incx"])?;
            Job::Scal { n: a.int("n")?, alpha: scalar("alpha", st)?, x: a.vector("x", t)? }
        }
        "copy" | "swap" => {
            positive(&["n"])?;
            Job::Copy { n: a.int("n")?, x: a.vector("x", t)?, y: a.vector("y", t)?, swap: fam == "swap" }
        }
        "rot" => {
            positive(&["n"])?;
            // crot, zrot: a real c and a complex s.
            let (ct, stt) = if (fam, t) == ("rot", st) && generic::complex(t) { (real(t), t) } else { (st, st) };
            Job::Rot {
                n: a.int("n")?,
                x: a.vector("x", t)?,
                y: a.vector("y", t)?,
                c: scalar("c", ct)?,
                s: scalar("s", stt)?,
            }
        }
        "dot" | "dotu" | "dotc" | "nrm2" | "asum" => {
            let n = a.int("n")?;
            positive(&["n"])?;
            let (what, y, rt) = match fam {
                "nrm2" | "asum" => {
                    positive(&["incx"])?;
                    let what = if fam == "nrm2" { Reduce::Nrm2 } else { Reduce::Asum };
                    (what, a.vector("x", t)?, real(t))
                }
                _ => (Reduce::Dot(fam == "dotc"), a.vector("y", t)?, t),
            };
            let result = a.ptr("result").or_else(|| a.ptr("results"))?;
            work = generic::reduction_workspace(n, t, batch);
            Job::Reduce { what, n, x: a.vector("x", t)?, y, result: Op::strided(result, 0, 1, 0, rt) }
        }
        "amax" | "amin" => {
            let n = a.int("n")?;
            positive(&["n", "incx"])?;
            work = generic::amax_workspace(n, t, is64, batch);
            let rt = if is64 { ty::I64 } else { ty::I32 };
            Job::Amax {
                min: fam == "amin",
                wide: is64,
                n,
                x: a.vector("x", t)?,
                result: Op::strided(a.ptr("result")?, 0, 1, 0, rt),
            }
        }
        "ger" | "geru" | "gerc" => {
            positive(&["m", "n"])?;
            let (m, n) = (a.int("m")?, a.int("n")?);
            if a.int("incx")? == 0 || a.int("incy")? == 0 {
                return None;
            }
            let (x, y, mat) = (a.vector("x", t)?, a.vector("y", t)?, a.matrix("A", t, m)?);
            Job::Ger { conj: fam == "gerc", m, n, alpha: scalar("alpha", st)?, x, y, a: mat }
        }
        "symv" | "hemv" => {
            positive(&["n"])?;
            let n = a.int("n")?;
            if a.int("incx")? == 0 || a.int("incy")? == 0 {
                return None;
            }
            Job::Symv {
                herm: fam == "hemv",
                upper: upper(a.int("uplo")?)?,
                n,
                alpha: scalar("alpha", st)?,
                a: a.matrix("A", t, n)?,
                x: a.vector("x", t)?,
                beta: scalar("beta", st)?,
                y: a.vector("y", t)?,
            }
        }
        "syr" | "her" | "syr2" | "her2" => {
            positive(&["n"])?;
            let n = a.int("n")?;
            let two = fam.ends_with('2');
            if a.int("incx")? == 0 || two && a.int("incy")? == 0 {
                return None;
            }
            let at = if fam == "her" { real(t) } else { st };
            Job::Syr2 {
                herm: fam.starts_with('h'),
                upper: upper(a.int("uplo")?)?,
                n,
                alpha: scalar("alpha", at)?,
                x: a.vector("x", t)?,
                y: if two { Some(a.vector("y", t)?) } else { None },
                a: a.matrix("A", t, n)?,
            }
        }
        "trsv" | "trmv" => {
            positive(&["n"])?;
            let n = a.int("n")?;
            if a.int("incx")? == 0 {
                return None;
            }
            let (up, trans, un) = (upper(a.int("uplo")?)?, op(a.int("transA")?)?, unit(a.int("diag")?)?);
            let (mat, x) = (a.matrix("A", t, n)?, a.vector("x", t)?);
            if fam == "trsv" {
                Job::Trsv { upper: up, trans, unit: un, n, a: mat, x }
            } else {
                work = (n * batch * generic::esize(t)) as usize;
                Job::Trmv { upper: up, trans, unit: un, n, a: mat, x }
            }
        }
        "symm" | "hemm" => {
            positive(&["m", "n"])?;
            let (m, n) = (a.int("m")?, a.int("n")?);
            let (l, up) = (left(a.int("side")?)?, upper(a.int("uplo")?)?);
            let sym = Shape { mode: if fam == "hemm" { 2 } else { 1 }, upper: i32::from(up), unit: 0, pad: 0 };
            let (mat, b, c) = (a.matrix("A", t, if l { m } else { n })?, a.matrix("B", t, m)?, a.matrix("C", t, m)?);
            let (alpha, beta) = (scalar("alpha", st)?, scalar("beta", st)?);
            let (first, second, k) =
                if l { ((mat, sym), (b, Shape::GENERAL), m) } else { ((b, Shape::GENERAL), (mat, sym), n) };
            Job::Shaped {
                ta: 0,
                tb: 0,
                mnk: (m, n, k),
                alpha,
                a: first,
                b: second,
                beta,
                c,
                fill: 0,
                herm: 0,
                second: None,
            }
        }
        "syrk" | "herk" | "syr2k" | "her2k" | "syrkx" | "herkx" => {
            positive(&["n", "k"])?;
            let (n, k) = (a.int("n")?, a.int("k")?);
            let herm = fam.starts_with('h');
            let trans = op(a.int("transA").or_else(|| a.int("trans"))?)?;
            // syrk takes no conjugate transpose of complex matrices, herk no transpose (rocBLAS's checks).
            if generic::complex(t) && trans == if herm { 1 } else { 2 } {
                return None;
            }
            let trans = if herm && trans != 0 { 2 } else { trans.min(1) };
            let rows = if trans == 0 { n } else { k };
            let mat = a.matrix("A", t, rows)?;
            let b = if fam.ends_with('k') && !fam.ends_with("2k") { mat } else { a.matrix("B", t, rows)? };
            let (at, bt) = match fam {
                "herk" => (real(t), real(t)),
                "her2k" | "herkx" => (t, real(t)),
                _ => (st, st),
            };
            let (alpha, beta) = (scalar("alpha", at)?, scalar("beta", bt)?);
            let tb = if trans == 0 { if herm { 2 } else { 1 } } else { 0 };
            let fill = if upper(a.int("uplo")?)? { 1 } else { 2 };
            let second = fam.ends_with("2k").then(|| (Sc::value(1.0, ty::D), if herm { 3 } else { 0 }));
            Job::Shaped {
                ta: trans,
                tb,
                mnk: (n, n, k),
                alpha,
                a: (mat, Shape::GENERAL),
                b: (b, Shape::GENERAL),
                beta,
                c: a.matrix("C", t, n)?,
                fill,
                herm: i32::from(herm),
                second,
            }
        }
        "trsm" | "trmm" => {
            positive(&["m", "n"])?;
            let (m, n) = (a.int("m")?, a.int("n")?);
            let (l, up) = (left(a.int("side")?)?, upper(a.int("uplo")?)?);
            let (trans, un) = (op(a.int("transA")?)?, unit(a.int("diag")?)?);
            let mat = a.matrix("A", t, if l { m } else { n })?;
            let alpha = scalar("alpha", st)?;
            if fam == "trsm" {
                Job::Trsm { left: l, upper: up, trans, unit: un, m, n, alpha, a: mat, b: a.matrix("B", t, m)? }
            } else {
                let (b, c) = (a.matrix("B", t, m)?, a.matrix("C", t, m)?);
                Job::Trmm { left: l, upper: up, trans, unit: un, m, n, alpha, a: mat, b, c }
            }
        }
        "gbmv" | "sbmv" | "hbmv" | "spmv" | "hpmv" => {
            let (n, packed, general) = (a.int("n")?, fam.ends_with("pmv"), fam == "gbmv");
            let m = if general { a.int("m")? } else { n };
            if m <= 0 || n <= 0 || a.int("incx")? == 0 || a.int("incy")? == 0 {
                return None;
            }
            let (band, trans, mat) = if general {
                let (kl, ku) = (a.int("kl")?, a.int("ku")?);
                if kl < 0 || ku < 0 {
                    return None;
                }
                (Band::general(kl, ku), a.trans()?, a.matrix("A", t, kl + ku + 1)?)
            } else {
                let up = upper(a.int("uplo")?)?;
                let herm = fam.starts_with('h');
                if packed {
                    (Band::symmetric(true, up, herm, 0), 0, a.packed(t)?)
                } else {
                    let k = a.int("k")?;
                    if k < 0 {
                        return None;
                    }
                    (Band::symmetric(false, up, herm, k), 0, a.matrix("A", t, k + 1)?)
                }
            };
            let (alpha, beta) = (scalar("alpha", st)?, scalar("beta", st)?);
            Job::Bmv { band, trans, m, n, alpha, a: mat, x: a.vector("x", t)?, beta, y: a.vector("y", t)? }
        }
        "tbmv" | "tpmv" | "tbsv" | "tpsv" => {
            positive(&["n"])?;
            let n = a.int("n")?;
            if a.int("incx")? == 0 {
                return None;
            }
            let (up, trans, un) = (upper(a.int("uplo")?)?, a.trans()?, unit(a.int("diag")?)?);
            let (band, mat) = if fam.starts_with("tp") {
                (Band::triangular(true, up, un, 0), a.packed(t)?)
            } else {
                let k = a.int("k")?;
                if k < 0 {
                    return None;
                }
                (Band::triangular(false, up, un, k), a.matrix("A", t, k + 1)?)
            };
            let solve = fam.ends_with("sv");
            if !solve {
                work = (n * batch * generic::esize(t)) as usize;
            }
            Job::Btmv { solve, band, trans, n, a: mat, x: a.vector("x", t)? }
        }
        "spr" | "spr2" | "hpr" | "hpr2" => {
            positive(&["n"])?;
            let two = fam.ends_with('2');
            if a.int("incx")? == 0 || two && a.int("incy")? == 0 {
                return None;
            }
            Job::PackedR2 {
                herm: fam.starts_with('h'),
                upper: upper(a.int("uplo")?)?,
                n: a.int("n")?,
                alpha: scalar("alpha", if fam == "hpr" { real(t) } else { st })?,
                x: a.vector("x", t)?,
                y: if two { Some(a.vector("y", t)?) } else { None },
                a: a.packed(t)?,
            }
        }
        "dgmm" => {
            positive(&["m", "n"])?;
            let (m, n) = (a.int("m")?, a.int("n")?);
            let l = left(a.int("side")?)?;
            Job::Dgmm { left: l, m, n, a: a.matrix("A", t, m)?, x: a.vector("x", t)?, c: a.matrix("C", t, m)? }
        }
        "geam" => {
            positive(&["m", "n"])?;
            let (m, n) = (a.int("m")?, a.int("n")?);
            let (ta, tb) = (op(a.int("transA")?)?, op(a.int("transB")?)?);
            let rows = |t: i32| if t == 0 { m } else { n };
            let (ma, mb, c) = (a.matrix("A", t, rows(ta))?, a.matrix("B", t, rows(tb))?, a.matrix("C", t, m)?);
            // rocBLAS's in-place forms (C is A or B: of C's leading dimension, not transposed; else invalid), C is A
            // first.
            if (c.p == ma.p && (ma.ld != c.ld || ta != 0)) || (c.p == mb.p && (mb.ld != c.ld || tb != 0)) {
                return None;
            }
            let inplace = if c.p == ma.p {
                1
            } else if c.p == mb.p {
                2
            } else {
                0
            };
            let (alpha, beta) = (scalar("alpha", st)?, scalar("beta", st)?);
            Job::Geam { ta, tb, m, n, alpha, a: ma, beta, b: mb, c, inplace }
        }
        "gemmt" => {
            positive(&["n", "k"])?;
            let (n, k) = (a.int("n")?, a.int("k")?);
            let (ta, tb) = (op(a.int("transA")?)?, op(a.int("transB")?)?);
            let ma = a.matrix("A", t, if ta == 0 { n } else { k })?;
            let mb = a.matrix("B", t, if tb == 0 { k } else { n })?;
            let fill = if upper(a.int("uplo")?)? { 1 } else { 2 };
            // own.rs's gemmt: the triangle alone, in one pass of the GEMM kernel.
            Job::Shaped {
                ta,
                tb,
                mnk: (n, n, k),
                alpha: scalar("alpha", st)?,
                a: (ma, Shape::GENERAL),
                b: (mb, Shape::GENERAL),
                beta: scalar("beta", st)?,
                c: a.matrix("C", t, n)?,
                fill,
                herm: 0,
                second: None,
            }
        }
        // Device pointer mode only: rocBLAS computes host scalars on the host, batch by batch.
        "rotg" if device => Job::Rotg {
            a: a.device_scalar("a", t)?,
            b: a.device_scalar("b", t)?,
            c: a.device_scalar("c", real(t))?,
            s: a.device_scalar("s", t)?,
        },
        "rotmg" if device => Job::Rotmg {
            d1: a.device_scalar("d1", t)?,
            d2: a.device_scalar("d2", t)?,
            x1: a.device_scalar("x1", t)?,
            y1: a.device_scalar("y1", t)?,
            param: a.device_scalar("param", t)?,
        },
        // Host pointer mode is refused before (`rotm_batched` in blas.rs), as rocBLAS refuses it.
        "rotm" if device => {
            positive(&["n"])?;
            if a.int("incx")? == 0 || a.int("incy")? == 0 {
                return None;
            }
            Job::Rotm {
                n: a.int("n")?,
                x: a.vector("x", t)?,
                y: a.vector("y", t)?,
                param: a.device_scalar("param", t)?,
            }
        }
        _ => return None,
    };
    let work = if work > 0 {
        let m = h.malloc(&[work]);
        if !m.success {
            return None;
        }
        Some(m)
    } else {
        None
    };
    Some(Plan { job, ex: t, batch, work })
}

impl Plan {
    /// Runs the call on the handle's stream (host results: the stream waited for, as rocBLAS's).
    ///
    /// # Safety
    /// The plan's operands are the caller's.
    pub unsafe fn run(&self, h: &Handle) -> rocblas_status {
        let (ex, batch) = (self.ex, self.batch);
        let w = self.work.as_ref().map_or(0, |m| m.pointers[0]);
        let host = h.pointer_mode == 0;
        match self.job {
            Job::Axpy { n, alpha, x, y } => generic::axpy(h, ex, n, alpha, x, y, batch),
            Job::Scal { n, alpha, x } => generic::scal(h, ex, n, alpha, x, batch),
            Job::Copy { n, x, y, swap } => generic::copy(h, n, x, y, swap, batch),
            Job::Rot { n, x, y, c, s } => generic::rot(h, ex, n, x, y, c, s, batch),
            // SAFETY: the workspace holds the partials; the caller's results.
            Job::Reduce { what, n, x, y, result } => unsafe {
                generic::reduce(h, ex, what, n, x, y, batch, result, host, w)
            },
            // SAFETY: as above.
            Job::Amax { min, wide, n, x, result } => unsafe {
                generic::amax(h, min, wide, n, x, batch, result, host, w)
            },
            Job::Ger { conj, m, n, alpha, x, y, a } => generic::ger(h, ex, conj, m, n, alpha, x, y, a, batch),
            Job::Symv { herm, upper, n, alpha, a, x, beta, y } => {
                generic::symv(h, ex, herm, upper, n, alpha, a, x, beta, y, batch)
            }
            Job::Syr2 { herm, upper, n, alpha, x, y, a } => generic::syr2(h, ex, herm, upper, n, alpha, x, y, a, batch),
            Job::Trsv { upper, trans, unit, n, a, x } => generic::trsv(h, ex, upper, trans, unit, n, a, x, batch),
            Job::Trmv { upper, trans, unit, n, a, x } => generic::trmv(h, ex, upper, trans, unit, n, a, x, w, n, batch),
            Job::Shaped { ta, tb, mnk: (m, n, k), alpha, a, b, beta, c, fill, herm, second } => {
                let s =
                    generic::gemm_kernel(h, ex, ta, tb, m, n, k, alpha, a.0, a.1, b.0, b.1, beta, c, fill, herm, batch);
                match second {
                    Some((one, flags)) if s == rocblas_status_success => generic::gemm_kernel(
                        h, ex, ta, tb, m, n, k, alpha, b.0, b.1, a.0, a.1, one, c, fill, flags, batch,
                    ),
                    _ => s,
                }
            }
            Job::Trsm { left, upper, trans, unit, m, n, alpha, a, b } => {
                generic::trsm(h, ex, left, upper, trans, unit, m, n, alpha, a, b, batch)
            }
            Job::Trmm { left, upper, trans, unit, m, n, alpha, a, b, c } => {
                generic::trmm(h, ex, left, upper, trans, unit, m, n, alpha, a, b, c, batch)
            }
            Job::Bmv { band, trans, m, n, alpha, a, x, beta, y } => {
                generic::bmv(h, ex, band, trans, m, n, alpha, a, x, beta, y, batch)
            }
            Job::Btmv { solve: true, band, trans, n, a, x } => generic::bsv(h, ex, band, trans, n, a, x, batch),
            Job::Btmv { solve: false, band, trans, n, a, x } => generic::btmv(h, ex, band, trans, n, a, x, w, batch),
            Job::PackedR2 { herm, upper, n, alpha, x, y, a } => {
                generic::packed_r2(h, ex, herm, upper, n, alpha, x, y, a, batch)
            }
            Job::Dgmm { left, m, n, a, x, c } => generic::dgmm(h, ex, left, m, n, a, x, c, batch),
            Job::Geam { ta, tb, m, n, alpha, a, beta, b, c, inplace } => {
                generic::geam(h, ex, ta, tb, m, n, alpha, a, beta, b, c, inplace, batch)
            }
            Job::Rotg { a, b, c, s } => generic::rotg(h, a, b, c, s, batch),
            Job::Rotmg { d1, d2, x1, y1, param } => generic::rotmg(h, d1, d2, x1, y1, param, batch),
            Job::Rotm { n, x, y, param } => generic::rotm(h, n, x, y, param, [0.0; 5], batch),
        }
    }
}
