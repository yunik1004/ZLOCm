//! `cargo xtask gen rocblas [CUBLAS_API_H]`: the rocBLAS functions that forward to cuBLAS.
//!
//! Reads rocBLAS's declarations (crates/zlocm-rocblas-sys/src/rocblas.rs, from `cargo xtask bindgen`) and cuBLAS's
//! header (cublas_api.h of the CUDA toolkit), pairs each rocBLAS function with the cuBLAS one of its name
//! (`rocblas_sgemm`: `cublasSgemm_v2` or `cublasSgemm`; `rocblas_saxpy_strided_batched_64`:
//! `cublasSaxpyStridedBatched_64`; names compared without case, so `rocblas_hshgemv_batched` is
//! `cublasHSHgemvBatched`) whose parameters are the same types in the same order, enums aside (converted by
//! zlocm-rocblas's convert.rs), and writes crates/zlocm-rocblas/src/forward.rs, for the functions zlocm-rocblas does
//! not implement by hand (the other files of its src/):
//!   forward!      the pairs;
//!   batched!      the batched functions cuBLAS lacks (`rocblas_saxpy_batched`, `rocblas_saxpy_strided_batched`,
//!                 maybe `_64`) whose unbatched function pairs: one cuBLAS call per batch;
//!   batched_own!  those whose unbatched function zlocm-rocblas implements by hand: a call of it per batch (in
//!                 both, operands given as arrays of pointers carry their layout, `layouts`, to be gathered on the
//!                 device);
//!   narrow!       the `_64` functions cuBLAS lacks whose 32-bit function is implemented (`rocblas_srotg_64`): their
//!                 64-bit integers narrowed, `rocblas_status_invalid_size` when one does not fit.
//! It prints the functions neither generated nor written by hand.

use crate::util::{OrdMap, die, exports, file_name, files, re, read, root, write};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// A parameter type: its base (None when unknown) and pointer depth.
pub type Ty = (Option<&'static str>, usize);

/// The cuBLAS functions of `header` (cublas_api.h): name -> parameter types, by `base` (the C base type's canonical
/// name), in the header's order.
pub fn cublas_decls(header: &str, base: impl Fn(&str) -> Option<&'static str>) -> OrdMap<String, Vec<Ty>> {
    let flat = re(r"\s+").replace_all(header, " ");
    let mut cu = OrdMap::default();
    for m in re(r"cublasStatus_t CUBLASWINAPI (cublas\w+) ?\(([^)]*)\);").captures_iter(&flat) {
        cu.insert(m[1].to_string(), m[2].split(',').map(|p| cu_type(p.trim(), &base)).collect());
    }
    cu
}

fn cu_type(p: &str, base: &impl Fn(&str) -> Option<&'static str>) -> Ty {
    let p = re(r"\bconst\b").replace_all(p, "");
    let depth = p.matches('*').count() + p.matches('[').count();
    let p = re(r"\[[^\]]*\]").replace_all(&p, "").replace('*', " ");
    let words: Vec<&str> = p.split_whitespace().collect();
    // The last word is the parameter's name.
    (base(&words[..words.len().saturating_sub(1)].join(" ")), depth)
}

/// The base type and pointer depth of the Rust type `t`.
pub fn rust_type(t: &str, base: impl Fn(&str) -> Option<&'static str>) -> Ty {
    let strip = re(r"^\*(const|mut)\s+");
    let (mut t, mut depth) = (t.trim().to_string(), 0);
    while t.starts_with('*') {
        t = strip.replace(&t, "").into_owned();
        depth += 1;
    }
    (base(&t), depth)
}

/// The functions an invocation of a macro in `by_hand` makes: the names `name` matches before a line's first `=`
/// (after it, what they are made of).
pub fn made_by_macros(by_hand: &str, name: &str) -> BTreeSet<String> {
    let name = re(name);
    let mut made = BTreeSet::new();
    for block in re(r"(?sm)^\w+! \{\n(.*?)^\}").captures_iter(by_hand) {
        for line in block[1].lines() {
            let head = line.split('=').next().unwrap_or("");
            made.extend(name.find_iter(head).map(|m| m.as_str().to_string()));
        }
    }
    made
}

fn roc_base(t: &str) -> Option<&'static str> {
    Some(match t {
        "rocblas_int" | "i32" => "int",
        "i64" | "rocblas_stride" => "i64",
        "f32" => "f32",
        "f64" => "f64",
        "rocblas_float_complex" => "c32",
        "rocblas_double_complex" => "c64",
        "rocblas_half" => "half",
        "rocblas_bfloat16" => "bf16",
        "::std::os::raw::c_void" => "void",
        "rocblas_operation" => "op",
        "rocblas_fill" => "fill",
        "rocblas_diagonal" => "diag",
        "rocblas_side" => "side",
        "rocblas_datatype" => "dtype",
        _ => return None,
    })
}

fn cu_base(t: &str) -> Option<&'static str> {
    Some(match t {
        "int" => "int",
        "int64_t" | "long long int" | "long long" => "i64",
        "float" => "f32",
        "double" => "f64",
        "cuComplex" => "c32",
        "cuDoubleComplex" => "c64",
        "__half" => "half",
        "__nv_bfloat16" => "bf16",
        "void" => "void",
        "cublasOperation_t" => "op",
        "cublasFillMode_t" => "fill",
        "cublasDiagType_t" => "diag",
        "cublasSideMode_t" => "side",
        "cudaDataType" | "cudaDataType_t" => "dtype",
        _ => return None,
    })
}

/// The convert.rs function of an enum's canonical type.
fn convert(base: Option<&str>) -> Option<&'static str> {
    Some(match base? {
        "op" => "operation",
        "fill" => "fill",
        "diag" => "diagonal",
        "side" => "side",
        "dtype" => "datatype",
        _ => return None,
    })
}

fn roc_type(t: &str) -> Ty {
    rust_type(t, roc_base)
}

type Params = Vec<(String, String)>;

fn handle_of(params: &Params) -> bool {
    params.first().is_some_and(|p| p.1 == "rocblas_handle")
}

struct Gen {
    roc: BTreeMap<String, Params>,
    pairs: HashMap<String, String>,
    handwritten: BTreeSet<String>,
}

impl Gen {
    /// cuBLAS names `name` may pair with, lower case.
    fn candidates(name: &str) -> Vec<String> {
        let m = re(r"^rocblas_(\w+?)(_strided_batched|_batched)?(_64)?$").captures(name).expect("a rocBLAS name");
        let batch = m.get(2).map_or(String::new(), |g| g.as_str().replace('_', ""));
        let stem = format!("cublas{}{batch}", &m[1]);
        if m.get(3).is_some() {
            vec![format!("{stem}_v2_64"), format!("{stem}_64")]
        } else {
            vec![format!("{stem}_v2"), stem]
        }
    }

    /// The narrow! entry of `name`, a `_64` function whose 32-bit twin is implemented and takes the same arguments,
    /// each 64-bit integer there 32-bit.
    fn narrow(&self, name: &str, params: &Params) -> Option<String> {
        let twin = name.strip_suffix("_64")?;
        let theirs = self.roc.get(twin)?;
        if !self.pairs.contains_key(twin) && !self.handwritten.contains(twin) {
            return None;
        }
        if theirs.len() != params.len() || !handle_of(params) {
            return None;
        }
        let mut narrowed = Vec::new();
        for ((n, t), (_, u)) in params[1..].iter().zip(&theirs[1..]) {
            let ((a, ad), (b, bd)) = (roc_type(t), roc_type(u));
            if a.is_none() || b.is_none() {
                return None;
            }
            if (a, ad) == (Some("i64"), 0) && (b, bd) == (Some("int"), 0) {
                narrowed.push(n.as_str());
            } else if (a, ad) != (b, bd) {
                return None;
            }
        }
        let sig = sig(params);
        let args: Vec<&str> = params[1..].iter().map(|(n, _)| n.as_str()).collect();
        Some(format!("    {name}({sig}) [{}] => {twin}({});", narrowed.join(", "), args.join(", ")))
    }

    /// The batched! entry of `name` (`rocblas_x_batched`, `rocblas_x_strided_batched`, maybe `_64`): (own, entry).
    fn batched(&self, name: &str, params: &Params) -> Option<(bool, String)> {
        let m = re(r"^(rocblas_\w+?)_(strided_)?batched(_ex)?(_64)?$").captures(name)?;
        if !handle_of(params) {
            return None;
        }
        let strided = m.get(2).is_some();
        let base = format!("{}{}{}", &m[1], m.get(3).map_or("", |g| g.as_str()), m.get(4).map_or("", |g| g.as_str()));
        let unbatched = self.roc.get(&base)?.get(1..).unwrap_or(&[]);
        if !self.pairs.contains_key(&base) && !self.handwritten.contains(&base) {
            return None;
        }
        let qs: Vec<&(String, String)> = params[1..].iter().filter(|q| q.0 != "batch_count").collect();
        if qs.len() + 2 != params.len() {
            return None;
        }
        let types: HashMap<&str, &str> = qs.iter().map(|(n, t)| (n.as_str(), t.as_str())).collect();
        // Untyped operands are offset by the size of their type, the parameter after them (`x, x_type`).
        let offset = |p: &str, elements: &str| -> Option<String> {
            if roc_type(types[p]).0 != Some("void") {
                return Some(format!("{p}.offset({elements})"));
            }
            let tname = [
                format!("{p}_type"),
                format!("{}_type", p.to_lowercase()),
                format!("{}_type", p.trim_end_matches('s')),
            ]
            .into_iter()
            .find(|t| types.contains_key(t.as_str()))?;
            Some(format!("{p}.byte_offset({elements} * elem_size({tname}))"))
        };
        // Each operand: its name, its expression per batch, whether a stride may follow it.
        let mut exprs: Vec<(String, String, bool)> = Vec::new();
        let (mut arrays, mut convs, mut j): (Vec<&str>, Vec<String>, usize) = (Vec::new(), Vec::new(), 0);
        for (n, t) in &qs {
            if t == "rocblas_stride" {
                // The stride of the last pointer operand before it (`x, incx, stridex`).
                let k = (0..exprs.len()).rev().find(|&k| exprs[k].2)?;
                let pn = exprs[k].0.clone();
                exprs[k] = (pn.clone(), offset(&pn, &format!("batch * {n} as isize"))?, false);
                continue;
            }
            let (_, ut) = unbatched.get(j)?;
            j += 1;
            let ((qb, qd), (ub, ud)) = (roc_type(t), roc_type(ut));
            if qb != ub || qb.is_none() {
                return None;
            }
            if qd == ud + 1 || (!strided && qb == Some("void") && qd == 1 && (n == "x" || n == "y")) {
                // An array of pointers (the untyped x and y of `_batched_ex` functions are too).
                arrays.push(n);
                exprs.push((n.clone(), format!("{n}[batch as usize]"), false));
            } else if qd == ud && qd > 0 && (n == "result" || n == "results") {
                // Reductions' results, one per batch.
                exprs.push((n.clone(), offset(n, "batch")?, false));
            } else if qd == ud {
                if let Some(c) = convert(qb) {
                    convs.push(format!("{n} = {c}"));
                }
                // A pointer here may be strided by the next parameter.
                exprs.push((n.clone(), n.clone(), qd > 0));
            } else {
                return None;
            }
        }
        if j != unbatched.len() {
            return None;
        }
        let sig = sig(params);
        let args: Vec<&str> = exprs.iter().map(|e| e.1.as_str()).collect();
        let mut head = "batch_count".to_string();
        let arrays = if arrays.is_empty() {
            String::new()
        } else {
            let core = &m[1]["rocblas_".len()..];
            let fam = layout_family(core).unwrap_or_else(|| die(&format!("gen rocblas: no layout of {name}")));
            if HOST_MODE.contains(&fam) {
                head += " host";
            }
            let names: Vec<&str> = qs.iter().map(|(n, _)| n.as_str()).collect();
            let entries: Vec<String> = arrays.iter().map(|n| operand(name, fam, n, types[n], &names)).collect();
            entries.join(",\n            ")
        };
        let args = args.join(", ");
        let Some(target) = self.pairs.get(&base) else {
            // On zlocm's own unbatched function, which converts its arguments.
            return Some((true, format!("    {name}({sig}) {head} [{arrays}]\n        => {base} |batch| ({args});")));
        };
        let ctys: Vec<&str> = unbatched.iter().map(|(_, t)| t.as_str()).collect();
        Some((
            false,
            format!(
                "    {name}({sig}) {head} [{arrays}; {}]\n        => {target}({}) |batch| ({args});",
                convs.join(", "),
                ctys.join(", ")
            ),
        ))
    }
}

/// How a vector operand `x` or `y` lies in a batch's memory.
const ROT: [(&str, &str); 2] = [("x", "vector($n, $incx; incx)"), ("y", "vector($n, $incy; incy)")];
/// The rows and columns of an operand transposed by `$T`, the family's transpose parameter.
const TRANS: [&str; 2] = ["if nt($T) { $n } else { $k }", "if nt($T) { $k } else { $n }"];
const SIDE: &str = "if left($side) { $m } else { $n }";
/// Families whose arrays hold host pointers in host pointer mode (their scalars), read there on the host (rotm's
/// batched forms have no host pointer mode in rocBLAS).
const HOST_MODE: [&str; 2] = ["rotg", "rotmg"];
const LAYOUT_PREFIXES: [&str; 15] = ["", "s", "d", "c", "z", "h", "cs", "zd", "sc", "dz", "is", "id", "ic", "iz", "bf"];

/// How each operand of a batched family lies in a batch's memory (rocBLAS's sizes, read with `$name` as an i64 and
/// `$T` the family's transpose parameter): vector(length, increment; its parameter), matrix(rows, columns, leading
/// dimension; its parameter), packed(order;) for packed triangles and scalars(count;). The batched functions read the
/// arrays of pointers on the device, gathering each operand into a strided workspace and scattering the written
/// ones back. None for a family without layouts.
fn layouts(fam: &str) -> Option<Vec<(&'static str, String)>> {
    let own = |v: &[(&'static str, &str)]| v.iter().map(|(n, s)| (*n, s.to_string())).collect::<Vec<_>>();
    let with_rot = |v: &[(&'static str, &str)]| [own(v), own(&ROT)].concat();
    let trans = |a: usize, b: usize, ld: &str| format!("matrix({}, {}, ${ld}; {ld})", TRANS[a], TRANS[b]);
    Some(match fam {
        "axpy" | "copy" | "swap" | "scal" | "dot" | "dotu" | "dotc" | "nrm2" | "asum" | "amax" | "amin" | "rot" => {
            own(&ROT)
        }
        "rotm" => [own(&ROT), own(&[("param", "scalars(5;)")])].concat(),
        "rotg" => own(&[("a", "scalars(1;)"), ("b", "scalars(1;)"), ("c", "scalars(1;)"), ("s", "scalars(1;)")]),
        "rotmg" => own(&[
            ("d1", "scalars(1;)"),
            ("d2", "scalars(1;)"),
            ("x1", "scalars(1;)"),
            ("y1", "scalars(1;)"),
            ("param", "scalars(5;)"),
        ]),
        "gbmv" => own(&[
            ("A", "matrix($kl + $ku + 1, $n, $lda; lda)"),
            ("x", "vector(if nt($trans) { $n } else { $m }, $incx; incx)"),
            ("y", "vector(if nt($trans) { $m } else { $n }, $incy; incy)"),
        ]),
        "hemv" | "symv" | "her" | "syr" | "her2" | "syr2" | "trmv" | "trsv" => {
            with_rot(&[("A", "matrix($n, $n, $lda; lda)")])
        }
        "hbmv" | "sbmv" | "tbmv" | "tbsv" => with_rot(&[("A", "matrix($k + 1, $n, $lda; lda)")]),
        "hpmv" | "spmv" | "hpr" | "spr" | "hpr2" | "spr2" | "tpmv" | "tpsv" => {
            with_rot(&[("A", "packed($n;)"), ("AP", "packed($n;)")])
        }
        "ger" | "geru" | "gerc" => own(&[
            ("x", "vector($m, $incx; incx)"),
            ("y", "vector($n, $incy; incy)"),
            ("A", "matrix($m, $n, $lda; lda)"),
        ]),
        "gemmt" => vec![
            ("A", trans(0, 1, "lda").replace("$T", "$transA")),
            ("B", trans(1, 0, "ldb").replace("$T", "$transB")),
            ("C", "matrix($n, $n, $ldc; ldc)".into()),
        ],
        "geam" => own(&[
            ("A", "matrix(if nt($transA) { $m } else { $n }, if nt($transA) { $n } else { $m }, $lda; lda)"),
            ("B", "matrix(if nt($transB) { $m } else { $n }, if nt($transB) { $n } else { $m }, $ldb; ldb)"),
            ("C", "matrix($m, $n, $ldc; ldc)"),
        ]),
        "dgmm" => vec![
            ("A", "matrix($m, $n, $lda; lda)".into()),
            ("x", format!("vector({SIDE}, $incx; incx)")),
            ("C", "matrix($m, $n, $ldc; ldc)".into()),
        ],
        "symm" | "hemm" | "trmm" => vec![
            ("A", format!("matrix({SIDE}, {SIDE}, $lda; lda)")),
            ("B", "matrix($m, $n, $ldb; ldb)".into()),
            ("C", "matrix($m, $n, $ldc; ldc)".into()),
        ],
        "syrk" | "herk" | "syrkx" | "herkx" | "syr2k" | "her2k" => {
            vec![("A", trans(0, 1, "lda")), ("B", trans(0, 1, "ldb")), ("C", "matrix($n, $n, $ldc; ldc)".into())]
        }
        "trtri" => own(&[("A", "matrix($n, $n, $lda; lda)"), ("invA", "matrix($n, $n, $ldinvA; ldinvA)")]),
        _ => return None,
    })
}

/// The family of `layouts` of `core` (`cher2k`: her2k), or None.
fn layout_family(core: &str) -> Option<&'static str> {
    const FAMILIES: [&str; 52] = [
        "axpy", "copy", "swap", "scal", "dot", "dotu", "dotc", "nrm2", "asum", "amax", "amin", "rot", "rotm", "rotg",
        "rotmg", "gbmv", "hemv", "symv", "hbmv", "sbmv", "hpmv", "spmv", "hpr", "spr", "hpr2", "spr2", "tpmv", "tpsv",
        "ger", "geru", "gerc", "her", "syr", "her2", "syr2", "trmv", "trsv", "tbmv", "tbsv", "gemmt", "geam", "dgmm",
        "symm", "hemm", "trmm", "syrk", "herk", "syrkx", "herkx", "syr2k", "her2k", "trtri",
    ];
    let mut families = FAMILIES.to_vec();
    families.sort_by_key(|f| std::cmp::Reverse(f.len()));
    families
        .into_iter()
        .find(|f| core.strip_suffix(f).is_some_and(|prefix| LAYOUT_PREFIXES.contains(&prefix)) && layouts(f).is_some())
}

/// The batched! array entry of operand `n` (an array of pointers of type `t`) of family `fam`; `names`: the
/// function's parameters.
fn operand(function: &str, fam: &str, n: &str, t: &str, names: &[&str]) -> String {
    let bad = |what: &str| -> ! { die(&format!("gen rocblas: {function}: {n}: {what}")) };
    let layouts = layouts(fam).unwrap_or_else(|| bad("no layouts"));
    let spec = layouts.iter().find(|(o, _)| *o == n).map(|(_, s)| s.clone()).unwrap_or_else(|| bad("no layout"));
    let trans = ["trans", "transA"].into_iter().find(|p| names.contains(p)).unwrap_or("trans");
    let mut spec = spec.replace("$T", &format!("${trans}"));
    let mut idents: Vec<String> = re(r"\$(\w+)").captures_iter(&spec).map(|m| m[1].to_string()).collect();
    idents.sort();
    idents.dedup();
    idents.sort_by_key(|i| std::cmp::Reverse(i.len()));
    for ident in idents {
        if !names.contains(&ident.as_str()) {
            bad(&ident);
        }
        spec = spec.replace(&format!("${ident}"), &format!("{ident} as i64"));
    }
    let ld = re(r";\s*(\w*)\)").captures(&spec).map(|m| m[1].to_string()).unwrap_or_default();
    if !ld.is_empty() && !names.contains(&ld.as_str()) {
        bad(&ld);
    }
    let base = roc_type(t).0;
    let size = if base == Some("void") {
        let lower = n.to_lowercase();
        let tname = [format!("{n}_type"), format!("{lower}_type"), format!("{}_type", n.trim_end_matches('s'))]
            .into_iter()
            .find(|x| names.contains(&x.as_str()))
            .unwrap_or_else(|| bad("no type"));
        format!("elem_size({tname})")
    } else {
        match base {
            Some("f32" | "int") => "4",
            Some("f64" | "c32") => "8",
            Some("c64") => "16",
            Some("half" | "bf16") => "2",
            _ => bad(t),
        }
        .to_string()
    };
    let write = if base == Some("void") {
        t.starts_with("*mut")
    } else {
        t.split_once("*const").map_or(t, |(_, rest)| rest).contains("*mut")
    };
    format!("{n}: {} {spec} {{{size}}}", if write { "write" } else { "read" })
}

fn sig(params: &Params) -> String {
    params[1..].iter().map(|(n, t)| format!("{n}: {t}")).collect::<Vec<_>>().join(", ")
}

pub fn run(args: &[&str]) {
    let root = root();
    let header = read(args.first().copied().unwrap_or("/usr/local/cuda/include/cublas_api.h"));
    let bindings = read(root.join("crates/zlocm-rocblas-sys/src/rocblas.rs"));
    let src = root.join("crates/zlocm-rocblas/src");
    let by_hand: String = files(&src, ".rs").iter().filter(|p| file_name(p) != "forward.rs").map(read).collect();
    let exports: BTreeSet<String> =
        exports(root.join("crates/zlocm-rocblas/exports-rocblas.txt")).into_iter().collect();

    let mut roc: BTreeMap<String, Params> = BTreeMap::new();
    for m in re(r"(?s)pub fn (rocblas_\w+)\(\s*(.*?)\)\s*->\s*rocblas_status;").captures_iter(&bindings) {
        let params: Vec<&str> = m[2].split(',').map(str::trim).filter(|p| !p.is_empty()).collect();
        if params.contains(&"...") {
            continue;
        }
        let params = params
            .iter()
            .map(|p| {
                let (n, t) = p.split_once(':').unwrap_or((p, ""));
                (n.trim().to_string(), t.trim().to_string())
            })
            .collect();
        roc.insert(m[1].to_string(), params);
    }

    let cu = cublas_decls(&header, cu_base);
    let mut cu_lower: HashMap<String, String> = HashMap::new();
    for name in cu.keys() {
        cu_lower.entry(name.to_lowercase()).or_insert_with(|| name.clone());
    }

    // Functions written by hand: `pub unsafe fn rocblas_x`, those a macro invocation of the hand-written code makes,
    // and the variadic ones, in C (csrc/).
    let made = made_by_macros(&by_hand, r"\brocblas_\w+");
    let c_fn = re(r"(?m)^\w+ (rocblas_\w+)\(");
    let in_c: BTreeSet<String> = files(&src.parent().unwrap().join("csrc"), ".c")
        .iter()
        .flat_map(|p| c_fn.captures_iter(&read(p)).map(|m| m[1].to_string()).collect::<Vec<_>>())
        .collect();
    let mut handwritten: BTreeSet<String> = re(r#"pub (?:unsafe )?(?:extern "C" )?fn (rocblas_\w+)"#)
        .captures_iter(&by_hand)
        .map(|m| m[1].to_string())
        .chain(made)
        .chain(in_c)
        .filter(|n| exports.contains(n))
        .collect();

    // The cuBLAS function each rocBLAS function with a handle forwards to, if one takes the same arguments.
    let mut pairs = HashMap::new();
    for (name, params) in &roc {
        if !handle_of(params) {
            continue;
        }
        let ours: Vec<Ty> = params[1..].iter().map(|(_, t)| roc_type(t)).collect();
        for c in Gen::candidates(name) {
            let Some(real) = cu_lower.get(&c) else { continue };
            let theirs = &cu.get(real).unwrap()[1..];
            if ours.len() == theirs.len() && ours.iter().zip(theirs).all(|(a, b)| a.0.is_some() && a == b) {
                pairs.insert(name.clone(), real.clone());
                break;
            }
        }
    }

    let (mut forwards, mut batches, mut own, mut names) = (Vec::new(), Vec::new(), Vec::new(), Vec::<String>::new());
    for (name, params) in &roc {
        if handwritten.contains(name) || !exports.contains(name) {
            continue;
        }
        let Some(target) = pairs.get(name) else { continue };
        let args: Vec<String> = params[1..]
            .iter()
            .map(|(n, t)| format!("{n}: {t} = {}", convert(roc_type(t).0).unwrap_or("same")))
            .collect();
        forwards.push(format!("    {name} => {target}({});", args.join(", ")));
        names.push(name.clone());
    }

    let mut g = Gen { roc, pairs, handwritten: BTreeSet::new() };
    std::mem::swap(&mut g.handwritten, &mut handwritten);
    let mut narrows = Vec::new();
    let roc_names: Vec<String> = g.roc.keys().cloned().collect();
    for name in &roc_names {
        if g.handwritten.contains(name) || !exports.contains(name) || g.pairs.contains_key(name) {
            continue;
        }
        if let Some(entry) = g.narrow(name, &g.roc[name]) {
            narrows.push(entry);
            names.push(name.clone());
            g.handwritten.insert(name.clone()); // an unbatched function of zlocm's own for batched_own!
        }
    }

    for name in &roc_names {
        if g.handwritten.contains(name) || names.contains(name) || !exports.contains(name) || g.pairs.contains_key(name)
        {
            continue;
        }
        if let Some((is_own, entry)) = g.batched(name, &g.roc[name]) {
            if is_own {
                own.push(entry)
            } else {
                batches.push(entry)
            }
            names.push(name.clone());
        }
    }

    write(
        src.join("forward.rs"),
        &format!(
            "// Generated by `cargo xtask gen rocblas` from rocBLAS's declarations and cuBLAS's cublas_api.h. Do not edit.\n\
             // rocBLAS functions on the cuBLAS functions of the same arguments (forward!), and batched ones on cuBLAS's\n\
             // unbatched function (batched!) or zlocm-rocblas's own (batched_own!), a call per batch.\n\n\
             forward! {{\n{}\n}}\n\nbatched! {{\n{}\n}}\n\nbatched_own! {{\n{}\n}}\n\nnarrow! {{\n{}\n}}\n",
            forwards.join("\n"),
            batches.join("\n"),
            own.join("\n"),
            narrows.join("\n")
        ),
    );
    let generated: BTreeSet<&String> = names.iter().collect();
    let left: Vec<&String> = exports.iter().filter(|n| !generated.contains(n) && !g.handwritten.contains(*n)).collect();
    println!(
        "{} forwarded, {} batched on cuBLAS, {} batched on zlocm's, {} narrowed, {} by hand, {} left",
        forwards.len(),
        batches.len(),
        own.len(),
        narrows.len(),
        g.handwritten.len() - narrows.len(),
        left.len()
    );
    for n in left {
        println!("  {n}");
    }
}
