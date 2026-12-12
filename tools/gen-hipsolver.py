#!/usr/bin/env python3
"""zlocm-solver's generated code: the NVIDIA functions it calls, and the hipSOLVER functions that only forward.

Reads cuSOLVER's, cuBLAS's and cuSPARSE's headers (cusolverDn.h, cusolverSp.h, cusolverRf.h, cublas_api.h,
cusparse.h of the CUDA toolkit) and hipSOLVER's declarations (crates/zlocm-solver-sys/src/solver.rs, from
tools/bindgen.sh), and writes:

  crates/zlocm-solver/src/nvidia.rs   the NVIDIA functions zlocm-solver calls, with their C signatures, in the tables
                                      `Cusolver`, `Cublas` and `Cusparse`, resolved from the libraries on first use;
                                      and the trait `Lapack`, which the four element types implement: one method per
                                      family of cuSOLVER / cuBLAS functions whose S, D, C and Z members take the same
                                      arguments with the element type (`Self`) or its real type (`Self::Real`)
                                      substituted (`cusolverDnSsyevd` .. `cusolverDnZheevd`: `Lapack::syevd`);
  crates/zlocm-solver/src/forward.rs  every typed hipSOLVER function not written by hand: those of the regular API
                                      (`hipsolverSgetrf`, `hipsolverCheevd_bufferSize`) call zlocm-solver's generic
                                      implementation of their operation (`dense::getrf::<f32>`,
                                      `dense::syevd_bufferSize::<hipFloatComplex>`), and the hipsolverDn functions
                                      call the regular function of their name (as hipSOLVER does), passing no
                                      workspace where the Dn function takes none, or the generic implementation
                                      when there is no regular function; and the hipsolverRf functions cuSOLVER's
                                      of the same arguments (hipSOLVER's enums of the refactorization API have
                                      cuSOLVER's values);
  tests/integration/common/solver_api.rs
                                      the per-type dense functions for zlocm-solver's generic tests: one signature per
                                      family (regular and `Dn_`, complex `he` / `un` under the real `sy` / `or`
                                      names) and each type's functions, for the `api!` macro of
                                      tests/integration/solver.rs.

usage: tools/gen-hipsolver.py [CUDA_INCLUDE]
"""
import pathlib, re, subprocess, sys

root = pathlib.Path(__file__).resolve().parent.parent
inc = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "/usr/local/cuda/include")
crate = root / "crates/zlocm-solver/src"
bindings = (root / "crates/zlocm-solver-sys/src/solver.rs").read_text()


def declarations(header, ret, api):
    """name -> parameter list of the functions `header` declares returning `ret` with the calling convention `api`."""
    s = (inc / header).read_text()
    s = re.sub(r"/\*.*?\*/", "", s, flags=re.S)
    s = re.sub(r"//[^\n]*", "", s)
    s = re.sub(r"\s+", " ", s)
    out = {}
    for m in re.finditer(ret + r" " + api + r" ?(\w+) ?\(([^)]*)\);", s):
        params = [p.strip() for p in m.group(2).split(",")]
        out[m.group(1)] = [] if params == ["void"] else params
    return out


cusolver = {}
for h in ["cusolverDn.h", "cusolverSp.h", "cusolverRf.h"]:
    cusolver.update(declarations(h, "cusolverStatus_t", "CUSOLVERAPI"))
cublas = declarations("cublas_api.h", "cublasStatus_t", "CUBLASWINAPI")
cusparse = declarations("cusparse.h", "cusparseStatus_t", "CUSPARSEAPI")

HANDLES = {"cusolverDnHandle_t", "cusolverSpHandle_t", "cusolverRfHandle_t", "cublasHandle_t", "gesvdjInfo_t",
           "syevjInfo_t", "cusolverDnParams_t", "cusparseMatDescr_t", "cudaStream_t", "cusparseHandle_t"}
BASE = {"int": "c_int", "int64_t": "i64", "long long int": "i64", "long long": "i64", "size_t": "usize",
        "float": "f32", "double": "f64", "cuComplex": "hipFloatComplex", "cuDoubleComplex": "hipDoubleComplex",
        "void": "c_void", "signed char": "c_char", "char": "c_char"}


def rust_type(param, subst=None):
    """The Rust type of the C parameter declaration `param` (its last word is its name); `subst` maps base types."""
    arrays = len(re.findall(r"\[\s*\]", param))
    words = re.sub(r"\[\s*\]", "", param).replace("*", " * ").split()
    words = words[:-1] + ["*"] * arrays  # the name dropped; `T x[]` is `T *x`
    base_const = False
    stars = []  # const flag of each pointer, innermost first
    base = []
    for w in words:
        if w == "*":
            stars.append(False)
        elif w == "const":
            if stars:
                stars[-1] = True
            else:
                base_const = True
        else:
            base.append(w)
    b = " ".join(base)
    if subst and b in subst:
        t = subst[b]
    elif b in HANDLES:
        t = "Handle"
    elif b in BASE:
        t = BASE[b]
    elif b.endswith("_t") or b in ("cudaDataType", "libraryPropertyType"):
        t = "u32"  # an enum
    else:
        raise SystemExit(f"gen-hipsolver: unknown C type {b!r} in {param!r}")
    for i in range(len(stars)):
        pointee_const = base_const if i == 0 else stars[i - 1]
        t = ("*const " if pointee_const else "*mut ") + t
    return t


def name_of(param):
    n = re.sub(r"\[\s*\]", "", param).replace("*", " ").split()[-1]
    return "r#type" if n == "type" else n


# Families of typed functions: (Lapack method, the S / D / C / Z names).
SOLVER_OPS = ["potrf", "potrf_bufferSize", "potrs", "potrfBatched", "potrsBatched", "potri", "potri_bufferSize",
              "getrf", "getrf_bufferSize", "getrs", "geqrf", "geqrf_bufferSize", "orgqr", "orgqr_bufferSize",
              "ormqr", "ormqr_bufferSize", "orgbr", "orgbr_bufferSize", "orgtr", "orgtr_bufferSize", "ormtr",
              "ormtr_bufferSize", "gebrd", "gebrd_bufferSize", "sytrd", "sytrd_bufferSize", "sytrf",
              "sytrf_bufferSize", "gesvd", "gesvd_bufferSize", "gesvdj", "gesvdj_bufferSize", "gesvdjBatched",
              "gesvdjBatched_bufferSize", "gesvdaStridedBatched", "gesvdaStridedBatched_bufferSize", "syevd",
              "syevd_bufferSize", "syevdx", "syevdx_bufferSize", "syevj", "syevj_bufferSize", "syevjBatched",
              "syevjBatched_bufferSize", "sygvd", "sygvd_bufferSize", "sygvdx", "sygvdx_bufferSize", "sygvj",
              "sygvj_bufferSize"]
BLAS_OPS = {"trsm": "trsm_v2", "trsmBatched": "trsmBatched"}


def complex_op(op):
    """The complex functions' name of operation `op` (syevd: heevd, orgqr: ungqr)."""
    for real, cplx in (("sy", "he"), ("org", "ung"), ("orm", "unm")):
        if op.startswith(real) and op not in ("sytrf", "sytrf_bufferSize"):
            return cplx + op[len(real):]
    return op


families = []  # (method, {letter: c name}, table)
for op in SOLVER_OPS:
    names = {l: f"cusolverDn{l}{op if l in 'SD' else complex_op(op)}" for l in "SDCZ"}
    families.append((op, names, "cusolver"))
for op, suffix in BLAS_OPS.items():
    families.append((op, {l: f"cublas{l}{suffix}" for l in "SDCZ"}, "cublas"))

TYPES = {"S": ("f32", "f32"), "D": ("f64", "f64"), "C": ("hipFloatComplex", "f32"), "Z": ("hipDoubleComplex", "f64")}

# The trait's methods: the generic parameter types, checked against each member.
methods = []
for method, names, table in families:
    decls = {l: (cusolver if table == "cusolver" else cublas)[n] for l, n in names.items()}
    generic = []
    for i, (ps, pc) in enumerate(zip(decls["S"], decls["C"])):
        tc = rust_type(pc, {"cuComplex": "Self", "float": "Self::Real"})
        generic.append((name_of(ps), tc))
    for l, ps in decls.items():
        elem, real = TYPES[l]
        want = [t.replace("Self::Real", real).replace("Self", elem) for _, t in generic]
        got = [rust_type(p) for p in ps]
        if want != got:
            raise SystemExit(f"gen-hipsolver: {names[l]} does not match the family {method}: {got} vs {want}")
    methods.append((method, names, table, generic))

# Functions called by name.
CONCRETE_SOLVER = [
    "cusolverDnCreate", "cusolverDnDestroy", "cusolverDnSetStream",
    "cusolverDnSetDeterministicMode", "cusolverDnGetDeterministicMode",
    "cusolverDnCreateGesvdjInfo", "cusolverDnDestroyGesvdjInfo", "cusolverDnXgesvdjSetTolerance",
    "cusolverDnXgesvdjSetMaxSweeps", "cusolverDnXgesvdjSetSortEig", "cusolverDnXgesvdjGetResidual",
    "cusolverDnXgesvdjGetSweeps", "cusolverDnCreateSyevjInfo", "cusolverDnDestroySyevjInfo",
    "cusolverDnXsyevjSetTolerance", "cusolverDnXsyevjSetMaxSweeps", "cusolverDnXsyevjSetSortEig",
    "cusolverDnXsyevjGetResidual", "cusolverDnXsyevjGetSweeps",
    "cusolverDnCreateParams", "cusolverDnDestroyParams", "cusolverDnSetAdvOptions",
    "cusolverDnXgeqrf_bufferSize", "cusolverDnXgeqrf", "cusolverDnXgetrf_bufferSize", "cusolverDnXgetrf",
    "cusolverDnXgetrs", "cusolverDnXpotrf_bufferSize", "cusolverDnXpotrf", "cusolverDnXpotrs",
    "cusolverSpCreate", "cusolverSpDestroy", "cusolverSpSetStream", "cusolverSpScsrlsvchol",
    "cusolverSpDcsrlsvchol", "cusolverSpScsrlsvcholHost", "cusolverSpDcsrlsvcholHost", "cusolverSpScsrlsvqr",
    "cusolverSpDcsrlsvqr", "cusolverSpCcsrlsvqr", "cusolverSpZcsrlsvqr",
] + sorted(n for n in cusolver if n.startswith("cusolverRf") and n != "cusolverRfSetupM" and "Batch" not in n)
CONCRETE_BLAS = ["cublasCreate_v2", "cublasDestroy_v2", "cublasSetStream_v2"]
CONCRETE_SPARSE = ["cusparseCreateMatDescr", "cusparseDestroyMatDescr", "cusparseSetMatType",
                   "cusparseSetMatIndexBase", "cusparseSetMatFillMode", "cusparseSetMatDiagType"]


def table_entries(names, decls):
    lines = []
    for n in names:
        lines.append(wrap(f"    {n}(", [rust_type(p) for p in decls[n]], ");"))
    return lines


def wrap(head, items, tail):
    """`head` + the comma-separated items + `tail`, one item per line when longer than 120 characters."""
    line = head + ", ".join(items) + tail
    if len(line) <= 120:
        return line
    indent = " " * (len(head) - len(head.lstrip()))
    return "\n".join([head] + [f"{indent}    {i}," for i in items] + [indent + tail])


out = ["// Generated by tools/gen-hipsolver.py from the CUDA toolkit's cuSOLVER, cuBLAS and cuSPARSE headers.",
       "// Do not edit.",
       "",
       "table! {",
       "    /// The cuSOLVER functions zlocm-solver calls.",
       '    Cusolver, "libcusolver.so.12";']
fam_solver = [n for m, names, t, _ in methods if t == "cusolver" for n in names.values()]
fam_blas = [n for m, names, t, _ in methods if t == "cublas" for n in names.values()]
out += table_entries(CONCRETE_SOLVER + fam_solver, cusolver)
out += ["}", "", "table! {", "    /// The cuBLAS functions zlocm-solver calls.", '    Cublas, "libcublas.so.13";']
out += table_entries(CONCRETE_BLAS + fam_blas, cublas)
out += ["}", "", "table! {", "    /// The cuSPARSE functions zlocm-solver calls.", '    Cusparse, "libcusparse.so.12";']
out += table_entries(CONCRETE_SPARSE, cusparse)
out += ["}", "",
        "/// The element types (`f32`, `f64`, `hipFloatComplex`, `hipDoubleComplex`): each family of NVIDIA functions",
        "/// as one method. A method returns the NVIDIA status, `NOT_LOADED` when the library is not found.",
        "pub trait Lapack: Element {"]
for method, names, table, generic in methods:
    params = ", ".join(f"{n}: {t}" for n, t in generic)
    out.append(f"    unsafe fn {method}({params}) -> u32;")
out.append("}")
for l, (elem, real) in TYPES.items():
    out += ["", f"impl Lapack for {elem} {{"]
    for method, names, table, generic in methods:
        params = ", ".join(f"{n}: {t.replace('Self::Real', real).replace('Self', elem)}" for n, t in generic)
        args = ", ".join(n for n, _ in generic)
        out.append(f"    unsafe fn {method}({params}) -> u32 {{")
        out.append(f"        // SAFETY: the caller's; the function of the C signature declared.")
        out.append(f"        {table}().map_or(NOT_LOADED, |t| unsafe {{ (t.{names[l]})({args}) }})")
        out.append("    }")
    out.append("}")
(crate / "nvidia.rs").write_text("\n".join(out) + "\n")

# forward.rs
hip = {}
for m in re.finditer(r"pub fn (hipsolver\w+)\(\s*(.*?)\)\s*->\s*([\w:]+);", bindings, re.S):
    params = [p.strip() for p in m.group(2).split(",") if p.strip()]
    hip[m.group(1)] = [(p.split(":", 1)[0].strip(), p.split(":", 1)[1].strip()) for p in params]
exports = [l.strip() for l in (root / "crates/zlocm-solver/exports-hipsolver.txt").read_text().splitlines()
           if l.strip() and not l.startswith("#")]
by_hand = set()
for f in crate.glob("*.rs"):
    if f.name in ("forward.rs", "nvidia.rs"):
        continue
    text = f.read_text()
    by_hand |= set(re.findall(r"pub (?:unsafe )?fn (hipsolver\w+)", text))
    by_hand |= set(re.findall(r"^\s*(hipsolver\w+) =>", text, re.M))  # made by a macro

ELEM = {"S": "f32", "D": "f64", "C": "hipFloatComplex", "Z": "hipDoubleComplex"}


def typed(name):
    """(letter, canonical operation) of a typed regular-API name, or None."""
    m = re.fullmatch(r"hipsolver(?:Dn)?([SDCZ])\1?((?:gels|gesv)(?:_bufferSize)?)", name)
    if m:
        return m.group(1), m.group(2)
    m = re.fullmatch(r"hipsolver(?:Dn)?([SDCZ])([a-z]\w*)", name)
    if not m:
        return None
    op = m.group(2)
    for real, cplx in (("sy", "he"), ("org", "ung"), ("orm", "unm")):
        if m.group(1) in "CZ" and op.startswith(cplx):
            op = real + op[len(cplx):]
    return m.group(1), op


lines = ["// Generated by tools/gen-hipsolver.py from hipSOLVER's declarations. Do not edit.",
         "// The typed hipSOLVER functions on zlocm-solver's generic implementations (`dense`), and the hipsolverDn",
         "// functions on the regular functions of their names; the hipsolverRf functions on cuSOLVER's.",
         "#![allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]",
         "",
         "use crate::dense;",
         "use std::ffi::c_char;",
         "use zlocm_solver_sys::*;",
         ""]
written = 0
for name in exports:
    if name in by_hand:
        continue
    params = hip[name]
    regular = name.replace("hipsolverDn", "hipsolver", 1) if name.startswith("hipsolverDn") else None
    if regular and regular in hip and regular in exports:
        args, j = [], 0
        for n, t in hip[regular]:
            if j < len(params) and params[j][0] == "work" and n != "work":
                j += 1  # a workspace the regular function does not take (gels's and gesv's sizes)
            mine = params[j] if j < len(params) else None
            if n in ("work", "lwork", "jobu", "jobv") and (mine is None or mine[0] != n):
                # No workspace, a workspace of the size the Dn function's _bufferSize asked for, no vectors.
                sized = n == "lwork" and any(p[0] == "work" for p in params)
                args.append({"work": "std::ptr::null_mut()", "lwork": "dense::SIZED" if sized else "0"}
                            .get(n, "b'N' as c_char"))
                continue
            if mine is None:
                raise SystemExit(f"gen-hipsolver: {name} lacks {n} of {regular}")
            args.append(mine[0] if mine[1] == t else f"{mine[0]} as {t}")
            j += 1
        if j != len(params):
            raise SystemExit(f"gen-hipsolver: {name} has more arguments than {regular}")
        body = f"    unsafe {{ crate::imp::{regular}({', '.join(args)}) }}"
    elif name.startswith("hipsolverRf"):
        cu = "cusolverRf" + name[len("hipsolverRf"):].replace("Get_Algs", "GetAlgs")
        if len(cusolver[cu]) != len(params):
            raise SystemExit(f"gen-hipsolver: {name} and {cu} differ")
        call = f"(t.{cu})({', '.join(n for n, _ in params)})"
        body = f"    crate::nv::cusolver().map_or_else(crate::nv::status, |t| crate::nv::status(unsafe {{ {call} }}))"
    else:
        t = typed(name)
        if not t:
            raise SystemExit(f"gen-hipsolver: {name} is neither written by hand nor typed")
        letter, op = t
        body = f"    unsafe {{ dense::{op}::<{ELEM[letter]}>({', '.join(n for n, _ in params)}) }}"
    used = set(re.findall(r"\w+", body))
    sig = ", ".join(f"{n if n in used else '_' + n}: {t}" for n, t in params)
    head = f"pub unsafe fn {name}({sig}) -> hipsolverStatus_t::Type {{"
    lines += [head, "    // SAFETY: the caller's.", body, "}", ""]
    written += 1
(crate / "forward.rs").write_text("\n".join(lines))
subprocess.run(["rustfmt", "--edition", "2024", "--config", "max_width=120", str(crate / "forward.rs"),
                str(crate / "nvidia.rs")], check=True)

# tests/integration/common/solver_api.rs
families = []
for e in exports:
    m = re.fullmatch(r"hipsolver(Dn)?C(C?)(\w+)", e)
    if m and not m.group(3).startswith("reate"):  # not hipsolver(Dn)Create
        families.append((m.group(1) or "", m.group(2), m.group(3)))


def real_name(op):
    return re.sub(r"^he", "sy", re.sub(r"^un", "or", op))


def family_names(letter):
    return [f"hipsolver{dn}{letter}{letter if dbl else ''}{op if letter in 'CZ' else real_name(op)}"
            for dn, dbl, op in families]


def test_type(t):
    """A hipFloatComplex function's parameter type with the element type `Self` and its real type `Self::Re`."""
    t = t.replace("::std::os::raw::", "").replace("hipFloatComplex", "Self")
    t = re.sub(r"(?<![\w:])f32\b", "Self::Re", t)
    return re.sub(r"\b(hip\w+)", r"sys::\1", t)


def filled(head, items, tail):
    """`head`, the comma-separated items filling lines of 120 characters, `tail`."""
    out, cur = [head], " " * 12
    for i in items:
        if len(cur) + len(i) + 2 > 120:
            out.append(cur.rstrip())
            cur = " " * 12
        cur += i + ", "
    return out + [cur.rstrip(), tail]


api = ["// Generated by tools/gen-hipsolver.py from hipSOLVER's declarations. Do not edit.",
       "// The per-type functions of hipSOLVER's dense API for the generic tests: `T::getrf` is hipsolverSgetrf",
       "// for f32, hipsolverCgetrf for hipFloatComplex (`Dn_` the hipsolverDn ones; complex `he` / `un` functions",
       "// under the real names `sy` / `or`). Included by solver.rs.",
       "",
       "api! {",
       "    sigs {"]
for dn, dbl, op in families:
    key = ("Dn_" if dn else "") + real_name(op)
    types = [test_type(t) for _, t in hip[f"hipsolver{dn}C{'C' if dbl else ''}{op}"]]
    one = f"        {key}: ({', '.join(types)});"
    api += [one] if len(one) <= 120 else filled(f"        {key}: (", types, "        );")
api += ["    }", "    impls {"]
for letter, t in ELEM.items():
    names = family_names(letter)
    missing = [n for n in names if n not in exports]
    if missing:
        raise SystemExit(f"gen-hipsolver: no {missing}")
    api += filled(f"        {t} [", names, "        ];")
api += ["    }", "}", ""]
(root / "tests/integration/common/solver_api.rs").write_text("\n".join(api))

print(f"gen-hipsolver: {len(methods)} families, {written} forwarded functions, {len(families)} test families")
