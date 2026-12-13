//! What rocBLAS checks of every BLAS call: null pointers (`pointers`), and with `ROCBLAS_CHECK_NUMERICS` or
//! `rocblas_set_check_numerics_mode` the NaN, zero, Inf and denormal values of its vectors and matrices
//! (`numerics`), as each `rocblas_<function>_impl` calls its `rocblas_<family>_check_numerics`: the operands
//! [`plan`] lists for the function's family (with rocBLAS's sizes, matrix types and fills), the inputs before the
//! call and the outputs after it, only once rocBLAS's own quick returns have not ended the call; a line on rocBLAS's
//! error stream per operand checked in the info mode (or in the warn mode, for one with a NaN, an Inf or a
//! denormal) and `rocblas_status_check_numerics_fail` for those in the fail mode.

use crate::aux::device_memory;
use crate::entry::{Scalar, Value};
use crate::generic::{self, Op, ty};
use crate::handle::{Handle, cu_ok, driver};
use std::ffi::c_void;
use zlocm_rocblas_sys::rocblas_handle;
use zlocm_rocblas_sys::rocblas_status;
use zlocm_rocblas_sys::rocblas_status_::*;

fn int(args: &[(&str, Value)], name: &str) -> Option<i64> {
    args.iter().find(|(n, _)| *n == name).and_then(|(_, v)| match *v {
        Value::Int(i) => Some(i),
        Value::Uint(u) => i64::try_from(u).ok(),
        _ => None,
    })
}

/// `rocblas_status_invalid_pointer` if a pointer argument is null while every size the call has (`m`, `n`, `k`,
/// `batch_count`) is positive.
pub fn pointers(args: &[(&str, Value)]) -> Result<(), rocblas_status> {
    let empty = ["m", "n", "k", "batch_count"].iter().any(|s| int(args, s).is_some_and(|v| v <= 0));
    if !empty && args.iter().any(|(_, v)| matches!(v, Value::Ptr(p, _) if p.is_null())) {
        return Err(rocblas_status_invalid_pointer);
    }
    Ok(())
}

/// The families of rocBLAS's BLAS functions that check their numerics: a function's name is `rocblas_`, a
/// precision prefix of up to three letters (none for the `_ex` functions), the family, then `_batched` or
/// `_strided_batched`, `_ex` and `_64` as it has them.
const FAMILIES: &[&str] = &[
    "asum", "axpy", "copy", "dot", "dotc", "dotu", "nrm2", "amax", "amin", "rot", "rotg", "rotm", "rotmg", "scal",
    "swap", "gbmv", "gemv", "ger", "geru", "gerc", "hbmv", "hemv", "her", "her2", "hpmv", "hpr", "hpr2", "sbmv",
    "spmv", "spr", "spr2", "symv", "syr", "syr2", "tbmv", "tbsv", "tpmv", "tpsv", "trmv", "trsv", "dgmm", "geam",
    "gemm", "hemm", "symm", "herk", "herkx", "her2k", "syrk", "syrkx", "syr2k", "trmm", "trsm", "trtri", "gemmt",
];

/// How a function is called: its family, whether `_ex`, `_batched` (arrays of pointers), `_strided_batched`, `_64`.
#[derive(Clone, Copy, Debug)]
pub struct Form {
    pub family: &'static str,
    ex: bool,
    batched: bool,
    strided: bool,
    wide: bool,
}

/// The family and form of the rocBLAS function `name`, if it is one that checks numerics.
pub fn form(name: &str) -> Option<Form> {
    let rest = name.strip_prefix("rocblas_")?;
    let (rest, wide) = rest.strip_suffix("_64").map_or((rest, false), |r| (r, true));
    let (rest, ex) = rest.strip_suffix("_ex").map_or((rest, false), |r| (r, true));
    let (rest, batched, strided) = if let Some(r) = rest.strip_suffix("_strided_batched") {
        (r, false, true)
    } else if let Some(r) = rest.strip_suffix("_batched") {
        (r, true, false)
    } else {
        (rest, false, false)
    };
    let family = (if ex { 0..=0 } else { 1..=3 })
        .filter_map(|p| rest.get(p..))
        .find_map(|f| FAMILIES.iter().copied().find(|&x| x == f))?;
    Some(Form { family, ex, batched, strided, wide })
}

/// When rocBLAS checks an operand: before the call (input), after it (output) or both.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum When {
    In,
    Out,
    Both,
}

/// An operand as `rocblas_internal_check_numerics_{vector,matrix}_template` gets it.
#[derive(Clone, Copy, Debug)]
enum Shape {
    /// `n` elements `inc` apart.
    Vector(i64, i64),
    /// A general matrix of `rows` x `cols` stored elements (op(A) of its transpose already turned back), `ld`.
    General(i64, i64, i64),
    /// The upper (true) or lower triangle of an n x n symmetric, Hermitian or triangular matrix, `ld`.
    Triangle(bool, i64, i64),
    /// A scalar of rotg or rotmg: read on the host in host pointer mode (`rocblas_rotg_check_numerics_template`).
    Scalar,
}

/// An operand checked: the argument holding it, its shape, when, and whether its batches are all checked (hpr2
/// checks the first only).
#[derive(Clone, Copy, Debug)]
struct Operand {
    arg: &'static str,
    shape: Shape,
    when: When,
    all_batches: bool,
}

fn op(arg: &'static str, shape: Shape, when: When) -> Operand {
    Operand { arg, shape, when, all_batches: true }
}

/// A function's arguments, by name.
struct Args<'a> {
    args: &'a [(&'a str, Value)],
    host: bool,
}

impl Args<'_> {
    fn int(&self, name: &str) -> Option<i64> {
        int(self.args, name)
    }

    fn ptr(&self, name: &str) -> Option<(*const c_void, Scalar)> {
        self.args.iter().find(|(n, _)| *n == name).and_then(|(_, v)| match *v {
            Value::Ptr(p, kind) => Some((p, kind)),
            _ => None,
        })
    }

    /// The value of the first argument whose name starts with `prefix` (`trans`, `transA`, ...).
    fn starting(&self, prefix: &str) -> Option<i64> {
        self.args.iter().find(|(n, _)| n.starts_with(prefix)).and_then(|&(n, _)| self.int(n))
    }

    /// Whether the operation argument `name` (or the first `trans*` one) transposes.
    fn trans(&self, name: &str) -> bool {
        self.int(name).or_else(|| self.starting("trans")).is_some_and(|t| t != 111)
    }

    fn upper(&self) -> bool {
        self.int("uplo") == Some(121)
    }

    fn left(&self) -> bool {
        self.int("side") == Some(141)
    }

    /// The host value of the scalar `name` (real, imaginary) in host pointer mode: of its pointer's type, or of the
    /// datatype argument `of` (`alpha_type`, `compute_type`, ...); `None` in device pointer mode or when null.
    fn scalar(&self, name: &str, of: &[&str]) -> Option<(f64, f64)> {
        if !self.host {
            return None;
        }
        let (p, kind) = self.ptr(name)?;
        if p.is_null() {
            return None;
        }
        let t = of.iter().find_map(|a| self.int(a)).and_then(datatype).or_else(|| element_type(kind))?;
        // SAFETY: a host scalar of its type, as rocBLAS reads it in host pointer mode.
        Some(unsafe { host_value(p, t) })
    }

    fn is(&self, name: &str, of: &[&str], value: f64) -> bool {
        self.scalar(name, of) == Some((value, 0.0))
    }

    /// The stride argument of operand `arg` (`stride_x`, `stridex`, `stride_A`, `strideA`, `stride_a`; `AP`'s is
    /// `stride_A`'s), if the function has one.
    fn stride(&self, arg: &str) -> Option<i64> {
        let norm = |s: &str| s.to_ascii_lowercase().replace('_', "");
        let want = norm(&format!("stride{}", arg.strip_suffix('P').unwrap_or(arg)));
        let alt = norm(&format!("stride{arg}"));
        self.args.iter().find(|(n, _)| norm(n) == want || norm(n) == alt).and_then(|&(n, _)| self.int(n))
    }
}

/// The element type (`generic::ty`) of a pointer to `kind`.
fn element_type(kind: Scalar) -> Option<i32> {
    Some(match kind {
        Scalar::Half => ty::H,
        Scalar::Bf16 => ty::B,
        Scalar::F32 => ty::S,
        Scalar::F64 => ty::D,
        Scalar::C32 => ty::C,
        Scalar::C64 => ty::Z,
        _ => return None,
    })
}

/// The element type (`generic::ty`) of a `rocblas_datatype` with floating-point elements.
fn datatype(t: i64) -> Option<i32> {
    Some(match t {
        150 => ty::H,
        151 => ty::S,
        152 => ty::D,
        154 => ty::C,
        155 => ty::Z,
        168 => ty::B,
        _ => return None,
    })
}

/// The value (real, imaginary) of the element of type `t` at `p`.
///
/// # Safety
/// `p` points at an element of type `t` on the host.
unsafe fn host_value(p: *const c_void, t: i32) -> (f64, f64) {
    // SAFETY: the caller's.
    unsafe {
        match t {
            ty::H => (f64::from(crate::log::half(*p.cast::<u16>(), false)), 0.0),
            ty::B => (f64::from(crate::log::half(*p.cast::<u16>(), true)), 0.0),
            ty::S => (f64::from(*p.cast::<f32>()), 0.0),
            ty::C => (f64::from(*p.cast::<f32>()), f64::from(*p.cast::<f32>().add(1))),
            ty::Z => (*p.cast::<f64>(), *p.cast::<f64>().add(1)),
            _ => (*p.cast::<f64>(), 0.0),
        }
    }
}

/// The flags (NaN, zero, Inf, denormal) of the element of type `t` at `p` on the host, as `rocblas_isnan`,
/// `rocblas_iszero`, `rocblas_isinf` and `rocblas_isdenorm` classify it (a complex one by its parts, zero when both
/// are).
///
/// # Safety
/// `p` points at an element of type `t` on the host.
unsafe fn host_flags(p: *const c_void, t: i32) -> [u32; 4] {
    fn parts32(v: &[f32]) -> [bool; 4] {
        let any = |f: fn(&f32) -> bool| v.iter().any(f);
        [any(|x| x.is_nan()), v.iter().all(|&x| x == 0.0), any(|x| x.is_infinite()), any(|x| x.is_subnormal())]
    }
    fn parts64(v: &[f64]) -> [bool; 4] {
        let any = |f: fn(&f64) -> bool| v.iter().any(f);
        [any(|x| x.is_nan()), v.iter().all(|&x| x == 0.0), any(|x| x.is_infinite()), any(|x| x.is_subnormal())]
    }
    // SAFETY: the caller's.
    let f = unsafe {
        match t {
            ty::S => parts32(std::slice::from_raw_parts(p.cast::<f32>(), 1)),
            ty::C => parts32(std::slice::from_raw_parts(p.cast::<f32>(), 2)),
            ty::D => parts64(std::slice::from_raw_parts(p.cast::<f64>(), 1)),
            ty::Z => parts64(std::slice::from_raw_parts(p.cast::<f64>(), 2)),
            _ => [false; 4],
        }
    };
    f.map(u32::from)
}

/// The operands rocBLAS checks of a call of the family `f.family` with `a`, in its order, or `None` where it checks
/// nothing: its quick returns (no work, and in host pointer mode the scalars that leave the result as it is), and
/// arguments it refuses before checking (negative sizes, leading dimensions below the rows, null operands,
/// enumerations out of range), which the call itself then reports.
fn plan(f: Form, a: &Args) -> Option<Vec<Operand>> {
    use Shape::*;
    use When::*;
    for (name, v) in a.args {
        let Value::Uint(v) = *v else { continue };
        let ok = match *name {
            n if n.starts_with("trans") => (111..=113).contains(&v),
            "uplo" => (121..=122).contains(&v),
            "side" => (141..=142).contains(&v),
            "diag" => (131..=132).contains(&v),
            _ => true,
        };
        if !ok {
            return None;
        }
    }
    let (m, n, k) = (a.int("m").unwrap_or(1), a.int("n").unwrap_or(1), a.int("k").unwrap_or(0));
    if m < 0 || n < 0 || k < 0 || a.int("batch_count").unwrap_or(1) <= 0 {
        return None;
    }
    let ld = |s: &str| a.int(s).unwrap_or(0);
    let v = |x: &'static str, len: i64, when| op(x, Vector(len, ld(&format!("inc{x}"))), when);
    let both_x = |when_y| vec![v("x", n, Both), v("y", n, when_y)];
    // Host scalars that leave the result as it is (`rocblas_<family>_arg_check`'s quick returns).
    let alpha0 = || a.is("alpha", &[], 0.0);
    let ab = || alpha0() && a.is("beta", &[], 1.0);
    let rank_k = || {
        let calc = k > 0 && a.scalar("alpha", &["execution_type"]) != Some((0.0, 0.0));
        a.host && !calc && a.is("beta", &["execution_type"], 1.0)
    };
    let (ta, tb) = (a.trans("transA"), a.trans("transB"));
    let general = |x: &'static str, trans: bool, rows: i64, cols: i64, ldx: &str, when| {
        let (r, c) = if trans { (cols, rows) } else { (rows, cols) };
        op(x, General(r, c, ld(ldx)), when)
    };
    let ops = match f.family {
        "axpy" => {
            if n <= 0 || a.is("alpha", &["alpha_type"], 0.0) {
                return None;
            }
            vec![v("x", n, In), v("y", n, Both)]
        }
        "copy" | "dot" | "dotc" | "dotu" | "swap" | "rot" => {
            if n <= 0 {
                return None;
            }
            both_x(Both)
        }
        "rotm" => {
            let (param, kind) = a.ptr("param")?;
            if n <= 0 || param.is_null() {
                return None;
            }
            // `rocblas_rotm_quick_return_param`: a flag of -2 shared by every batch, in host pointer mode.
            if a.host && !f.batched && a.int("stride_param").unwrap_or(0) == 0 {
                // SAFETY: param on the host, of its type.
                let flag = unsafe { host_value(param, element_type(kind).unwrap_or(ty::D)) };
                if flag.0 == -2.0 {
                    return None;
                }
            }
            both_x(Both)
        }
        "scal" => {
            if n <= 0 || ld("incx") <= 0 || a.is("alpha", &["alpha_type"], 1.0) {
                return None;
            }
            vec![v("x", n, Both)]
        }
        "asum" | "nrm2" | "amax" | "amin" => {
            if n <= 0 || ld("incx") <= 0 {
                return None;
            }
            vec![v("x", n, In)]
        }
        "rotg" => ["a", "b", "c", "s"].map(|x| op(x, Scalar, Both)).to_vec(),
        "rotmg" => ["d1", "d2", "x1", "y1"].map(|x| op(x, Scalar, Both)).to_vec(),
        "gemv" | "gbmv" => {
            if m == 0 || n == 0 || ab() {
                return None;
            }
            let t = a.trans("trans");
            let (nx, ny) = if t { (m, n) } else { (n, m) };
            if f.family == "gbmv" {
                vec![v("x", nx, In), v("y", ny, Out)]
            } else {
                vec![general("A", false, m, n, "lda", In), v("x", nx, In), v("y", ny, Both)]
            }
        }
        "ger" | "geru" | "gerc" => {
            if m == 0 || n == 0 || alpha0() {
                return None;
            }
            vec![general("A", false, m, n, "lda", Both), v("x", m, In), v("y", n, In)]
        }
        "hbmv" | "sbmv" | "hpmv" | "spmv" => {
            if n == 0 || ab() {
                return None;
            }
            both_x(Both)
        }
        "hemv" | "symv" => {
            if n == 0 || ab() {
                return None;
            }
            let when = if f.family == "hemv" { In } else { Both };
            vec![op("A", Triangle(a.upper(), n, ld("lda")), when), v("x", n, when), v("y", n, Both)]
        }
        "her" | "syr" | "her2" | "syr2" => {
            if n == 0 || alpha0() {
                return None;
            }
            let mut ops = vec![op("A", Triangle(a.upper(), n, ld("lda")), Both), v("x", n, In)];
            if f.family.ends_with('2') {
                ops.push(v("y", n, In));
            }
            ops
        }
        "hpr" | "spr" => {
            if n == 0 || alpha0() {
                return None;
            }
            vec![v("x", n, Both)]
        }
        "hpr2" | "spr2" => {
            if n == 0 || alpha0() {
                return None;
            }
            let mut ops = both_x(Both);
            if f.family == "hpr2" {
                // rocBLAS passes hpr2's check a batch count of 1.
                ops.iter_mut().for_each(|o| o.all_batches = false);
            }
            ops
        }
        "tbmv" | "tbsv" | "tpmv" | "tpsv" => {
            if n == 0 {
                return None;
            }
            vec![v("x", n, Both)]
        }
        "trmv" | "trsv" => {
            if n == 0 {
                return None;
            }
            vec![op("A", Triangle(a.upper(), n, ld("lda")), In), v("x", n, Both)]
        }
        "dgmm" => {
            if m == 0 || n == 0 {
                return None;
            }
            let x = v("x", if a.left() { m } else { n }, In);
            vec![general("A", false, m, n, "lda", In), x, general("C", false, m, n, "ldc", Both)]
        }
        "geam" if f.ex => {
            if m == 0 || n == 0 {
                return None;
            }
            vec![
                general("A", ta, m, k, "lda", Both),
                general("B", tb, k, n, "ldb", Both),
                general("C", false, m, n, "ldc", Both),
                general("D", false, m, n, "ldd", Both),
            ]
        }
        "geam" => {
            let (pa, pb, pc) = (a.ptr("A")?.0, a.ptr("B")?.0, a.ptr("C")?.0);
            let (lda, ldb, ldc) = (ld("lda"), ld("ldb"), ld("ldc"));
            if pc == pa && (lda != ldc || ta) || pc == pb && (ldb != ldc || tb) || m == 0 || n == 0 {
                return None;
            }
            vec![
                general("A", ta, m, n, "lda", In),
                general("B", tb, m, n, "ldb", In),
                general("C", false, m, n, "ldc", Out),
            ]
        }
        "gemm" if f.ex => {
            // Not for int8 inputs (`check_numerics_supported`).
            if m == 0 || n == 0 || a.int("a_type").and_then(datatype).is_none() {
                return None;
            }
            vec![
                general("a", ta, m, k, "lda", In),
                general("b", tb, k, n, "ldb", In),
                general("c", false, m, n, "ldc", In),
                general("d", false, m, n, "ldd", Out),
            ]
        }
        "gemm" => {
            if m == 0 || n == 0 || a.is("beta", &[], 1.0) && (k == 0 || alpha0()) {
                return None;
            }
            vec![
                general("A", ta, m, k, "lda", In),
                general("B", tb, k, n, "ldb", In),
                general("C", false, m, n, "ldc", Both),
            ]
        }
        "gemmt" => {
            if n == 0 || rank_k() {
                return None;
            }
            let c = op("C", Triangle(a.upper(), n, ld("ldc")), Both);
            vec![general("A", ta, n, k, "lda", In), general("B", tb, k, n, "ldb", In), c]
        }
        "hemm" | "symm" => {
            if m == 0 || n == 0 || ab() {
                return None;
            }
            let order = if a.left() { m } else { n };
            let c = general("C", false, m, n, "ldc", Both);
            vec![op("A", Triangle(a.upper(), order, ld("lda")), In), general("B", false, m, n, "ldb", In), c]
        }
        "herk" | "syrk" | "her2k" | "syr2k" | "herkx" | "syrkx" => {
            // syrk_ex's batched forms check nothing.
            if n == 0 || rank_k() || f.ex && f.batched {
                return None;
            }
            let t = a.trans("trans");
            let mut ops = vec![general("A", t, n, k, "lda", In)];
            if !matches!(f.family, "herk" | "syrk") {
                ops.push(general("B", t, n, k, "ldb", In));
            }
            ops.push(op("C", Triangle(a.upper(), n, ld("ldc")), Both));
            ops
        }
        "trmm" | "trsm" => {
            if m == 0 || n == 0 || a.is("alpha", &["compute_type"], 0.0) {
                return None;
            }
            let order = if a.left() { m } else { n };
            let tri = op("A", Triangle(a.upper(), order, ld("lda")), In);
            if f.family == "trsm" {
                vec![tri, general("B", false, m, n, "ldb", Both)]
            } else {
                vec![tri, general("B", false, m, n, "ldb", In), general("C", false, m, n, "ldc", Out)]
            }
        }
        "trtri" => {
            if n == 0 {
                return None;
            }
            vec![op("A", Triangle(a.upper(), n, ld("lda")), In), op("invA", Triangle(a.upper(), n, ld("ldinvA")), Out)]
        }
        _ => return None,
    };
    // Arguments rocBLAS refuses before checking: the call reports them.
    for o in &ops {
        let (p, _) = a.ptr(o.arg)?;
        let refused = match o.shape {
            General(rows, cols, ld) => rows < 0 || cols < 0 || ld < rows.max(1),
            Triangle(_, order, ld) => ld < order.max(1),
            Vector(..) | Scalar => false,
        };
        if p.is_null() || refused {
            return None;
        }
    }
    Some(ops)
}

/// The names rocBLAS gives the checks of `name` (input, output): its own, but the `_ex` functions' strided forms
/// with a zero stride as the unstrided one, dotc_ex's as dot_ex's, rot_ex's and geam_ex's without `_64`, geam_ex's
/// batched input check as geam_ex's, and trsm_ex's as the trsm of its compute type.
fn names(name: &str, f: Form, a: &Args) -> (String, String) {
    let mut s = name.to_string();
    if f.ex {
        if matches!(f.family, "rot" | "geam") {
            s = s.trim_end_matches("_64").to_string();
        }
        if f.family == "dotc" {
            s = s.replacen("dotc", "dot", 1);
        }
        let first = ["stride_a", "stride_A", "stride_x", "stridex"].iter().find_map(|x| a.int(x));
        if f.strided && first == Some(0) {
            s = s.replacen("_strided_batched", "", 1);
        }
        if f.family == "trsm" {
            let p = match a.int("compute_type") {
                Some(152) => "d",
                Some(154) => "c",
                Some(155) => "z",
                _ => "s",
            };
            let form = if f.batched {
                "_batched"
            } else if f.strided {
                "_strided_batched"
            } else {
                ""
            };
            s = format!("rocblas_{p}trsm{form}{}", if f.wide { "_64" } else { "" });
        }
        if f.family == "geam" && f.batched {
            return ("rocblas_geam_ex".into(), s);
        }
    }
    (s.clone(), s)
}

/// The element type of operand `arg`: its datatype argument (`a_type`, `x_type`), trsm_ex's compute type, or its
/// pointer's.
fn operand_type(a: &Args, f: Form, arg: &str) -> Option<i32> {
    let typed = format!("{}_type", arg.to_ascii_lowercase());
    let t = a.args.iter().find(|(n, _)| n.eq_ignore_ascii_case(&typed)).and_then(|&(n, _)| a.int(n));
    match t {
        Some(t) => datatype(t),
        None if f.ex && f.family == "trsm" => a.int("compute_type").and_then(datatype),
        None => element_type(a.ptr(arg)?.1),
    }
}

/// The flags of operand `o` of a call with `a` (`None` where nothing is checked: an empty operand, as the templates'
/// quick returns, or a capture of the stream).
fn operand_flags(h: &Handle, f: Form, a: &Args, o: &Operand) -> Result<Option<[u32; 4]>, rocblas_status> {
    let Some((p, _)) = a.ptr(o.arg) else { return Ok(None) };
    let Some(t) = operand_type(a, f, o.arg) else { return Ok(None) };
    let batch = if o.all_batches { a.int("batch_count").unwrap_or(1) } else { 1 };
    let stride = a.stride(o.arg).unwrap_or(0);
    let (rows, cols, fill, ld) = match o.shape {
        Shape::Vector(n, inc) if n > 0 => (1, n, 0, inc.abs()),
        Shape::Vector(..) => return Ok(None),
        Shape::General(rows, cols, ld) => (rows, cols, 0, ld),
        Shape::Triangle(upper, order, ld) => (order, order, if upper { 1 } else { 2 }, ld),
        Shape::Scalar if a.host => {
            let mut all = [0u32; 4];
            for b in 0..batch {
                let e = if f.batched {
                    // SAFETY: the caller's host array of `batch_count` host pointers.
                    unsafe { *p.cast::<*const c_void>().add(b as usize) }
                } else {
                    p.wrapping_byte_offset((b * stride * generic::esize(t)) as isize)
                };
                // SAFETY: a host scalar of its type.
                for (x, y) in all.iter_mut().zip(unsafe { host_flags(e, t) }) {
                    *x |= y;
                }
            }
            return Ok(Some(all));
        }
        Shape::Scalar => (1, 1, 0, 1),
    };
    if f.batched && !device_memory(p as u64) {
        // Arrays of pointers on the host: each batch's operand on its own, flagged together.
        let mut all = [0u32; 4];
        for b in 0..batch as usize {
            // SAFETY: the caller's host array of `batch_count` pointers.
            let e = unsafe { *p.cast::<*const c_void>().add(b) };
            let Some(flags) = abnormal(h, rows, cols, fill, Op::strided(e, 0, ld, 0, t), 1)? else {
                return Ok(None);
            };
            all.iter_mut().zip(flags).for_each(|(x, y)| *x |= y);
        }
        return Ok(Some(all));
    }
    let m = if f.batched { Op::array(p, 0, ld, t) } else { Op::strided(p, 0, ld, stride, t) };
    abnormal(h, rows, cols, fill, m, batch)
}

/// Checks the operands of `ops` rocBLAS checks as inputs (or outputs) and reports each, the first failure ending
/// the check.
fn check(h: &Handle, f: Form, a: &Args, ops: &[Operand], name: &str, input: bool) -> rocblas_status {
    for o in ops {
        let checked = if input { o.when != When::Out } else { o.when != When::In };
        if !checked {
            continue;
        }
        let flags = match operand_flags(h, f, a, o) {
            Ok(Some(flags)) => flags,
            Ok(None) => continue,
            Err(s) => {
                if s == rocblas_status_memory_error {
                    eprintln!(
                        "rocBLAS internal error: No workspace memory available to allocate the struct d_abnormal in \
                         rocblas_check_numerics"
                    );
                }
                return s;
            }
        };
        let s = report(h, name, flags, input);
        if s != rocblas_status_success {
            return s;
        }
    }
    rocblas_status_success
}

/// Runs the call `f` of the function `name` with `args` (its handle and arguments by name), checking the numerics
/// of its operands before and after as the handle's mode asks and rocBLAS does (see the module): nothing in a
/// size query, a capture of the stream or where rocBLAS returns before checking, no output check after a failed
/// call.
pub fn numerics(name: &str, form: Form, args: &[(&str, Value)], f: impl FnOnce() -> rocblas_status) -> rocblas_status {
    let Some(&(_, Value::Ptr(handle, _))) = args.iter().find(|(n, _)| *n == "handle") else { return f() };
    let handle = handle.cast_mut() as rocblas_handle;
    // SAFETY: the caller's handle, read before the call and released.
    let host = match unsafe { Handle::peek(handle) } {
        Ok(h) if h.check_numerics != 0 && !h.query => h.pointer_mode == 0,
        _ => return f(),
    };
    let a = Args { args, host };
    let Some(ops) = plan(form, &a) else { return f() };
    let (input, output) = names(name, form, &a);
    let run = |is_input: bool, name: &str| {
        // SAFETY: the caller's handle, in its context.
        unsafe {
            Handle::with(handle, |h| {
                if h.capturing() != Ok(false) {
                    return rocblas_status_success;
                }
                check(h, form, &a, &ops, name, is_input)
            })
        }
    };
    let s = run(true, &input);
    if s != rocblas_status_success {
        return s;
    }
    let s = f();
    if s != rocblas_status_success {
        return s;
    }
    run(false, &output)
}

/// The flags (NaN, zero, Inf, denormal) of the rows x cols matrix `m` over `batch` batches (all of it: `fill` 0, its
/// upper triangle: 1, its lower: 2), as `rocblas_internal_check_numerics_{vector,matrix}_template` finds them: in
/// four words of the handle's (allocated by the first check), zeroed and read back on its stream, waited for once;
/// `None` in a capture of the stream, where rocBLAS checks nothing.
pub fn abnormal(
    h: &Handle,
    rows: i64,
    cols: i64,
    fill: i32,
    m: Op,
    batch: i64,
) -> Result<Option<[u32; 4]>, rocblas_status> {
    if h.capturing() != Ok(false) {
        return Ok(None);
    }
    let mut out = [0u32; 4];
    if rows <= 0 || cols <= 0 || batch <= 0 || m.p == 0 {
        return Ok(Some(out));
    }
    let d = driver()?;
    let mut dev = h.numerics_flags.get();
    if dev == 0 {
        // SAFETY: writes the allocation's address.
        cu_ok(unsafe { (d.cuMemAlloc_v2)(&mut dev, 16) }).map_err(|_| rocblas_status_memory_error)?;
        h.numerics_flags.set(dev);
    }
    // SAFETY: the handle's 16 bytes, zeroed, flagged and read back in order on its stream, which is waited for.
    unsafe {
        cu_ok((d.cuMemsetD32Async)(dev, 0, 4, h.stream))?;
        crate::handle::ok(generic::numerics(h, rows, cols, fill, m, dev, batch))?;
        cu_ok((d.cuMemcpyDtoHAsync_v2)(out.as_mut_ptr().cast(), dev, 16, h.stream))?;
        cu_ok((d.cuStreamSynchronize)(h.stream))?;
    }
    Ok(Some(out))
}

/// Reports an operand's flags as the handle's mode asks (`rocblas_check_numerics_abnormal_struct`): a line on
/// rocBLAS's error stream in the info mode (or the warn mode, abnormal), and `rocblas_status_check_numerics_fail` for
/// abnormal ones in the fail mode.
fn report(h: &Handle, function: &str, flags: [u32; 4], input: bool) -> rocblas_status {
    unsafe extern "C" {
        /// csrc/internal.cpp's rocblas_check_numerics_abnormal_struct.
        fn zlocm_rocblas_numerics_report(
            name: *const std::ffi::c_char,
            mode: i32,
            input: bool,
            flags: *const u32,
        ) -> rocblas_status;
    }
    let name = std::ffi::CString::new(function).unwrap_or_default();
    // SAFETY: a C string and four flags.
    unsafe { zlocm_rocblas_numerics_report(name.as_ptr(), h.check_numerics as i32, input, flags.as_ptr()) }
}
