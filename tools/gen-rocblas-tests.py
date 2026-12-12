#!/usr/bin/env python3
"""The rocBLAS function tests, generated: one test per exported BLAS function of zlocm-rocblas.

Reads rocBLAS's declarations (crates/zlocm-rocblas-sys/src/rocblas.rs) and the export list, names each BLAS
function's family (`rocblas_cgemv_strided_batched_64`: gemv, strided batched, `_64`) and writes
tests/integration/rocblas_blas.rs: per function, a test running its family's problem (tests/integration/common/
rocblas_families.rs) through the harness (common/rocblas.rs), its arguments taken from the problem by parameter name
(sizes, enumerations, `_ex` types, operands as pointers, arrays of pointers or strided). It prints the exported
functions it leaves to the hand-written tests (tests/integration/rocblas.rs).

usage: tools/gen-rocblas-tests.py
"""
import pathlib, re

root = pathlib.Path(__file__).resolve().parent.parent
bindings = (root / "crates/zlocm-rocblas-sys/src/rocblas.rs").read_text()
exports = sorted(l.strip() for l in (root / "crates/zlocm-rocblas/exports-rocblas.txt").read_text().splitlines()
                 if l.strip() and not l.startswith("#"))

decls = {}
for m in re.finditer(r"pub fn (rocblas_\w+)\((.*?)\)\s*(?:->\s*([^;]+))?;", bindings, re.S):
    params = []
    for p in m.group(2).split(","):
        p = " ".join(p.split())
        if ":" in p:
            n, t = p.split(":", 1)
            params.append((n.strip(), t.strip().replace("::std::os::raw::", "")))
    decls[m.group(1)] = params

FAMILIES = ["axpy", "copy", "swap", "scal", "dotu", "dotc", "dot", "nrm2", "asum", "amax", "amin", "rotmg", "rotm",
            "rotg", "rot", "gemv", "gbmv", "hemv", "symv", "hbmv", "sbmv", "hpmv", "spmv", "geru", "gerc", "ger",
            "her2", "her", "syr2", "syr", "hpr2", "hpr", "spr2", "spr", "trmv", "trsv", "tbmv", "tbsv", "tpmv",
            "tpsv", "gemmt", "gemm", "geam", "dgmm", "symm", "hemm", "syrkx", "syrk", "herkx", "herk", "syr2k",
            "her2k", "trmm", "trsm", "trtri"]
PREFIXES = {"s", "d", "c", "z", "h", "cs", "zd", "sc", "dz", "is", "id", "ic", "iz", "hsh", "hss", "tst", "tss", "bf"}
ALIASES = {"dotu": "dot", "amax": "iamax", "amin": "iamin"}
EX = {"axpy", "dot", "dotc", "nrm2", "rot", "scal", "gemm", "geam", "syrk", "trsm"}
ENUMS = {"rocblas_operation", "rocblas_fill", "rocblas_diagonal", "rocblas_side", "rocblas_gemm_algo",
         "rocblas_geam_ex_operation"}
INTS = {"rocblas_int", "i64", "i32", "u32"}


def family(name):
    """(family, variant, wide) of `name`, or None."""
    base = name[len("rocblas_"):]
    wide = base.endswith("_64")
    if wide:
        base = base[:-3]
    m = re.fullmatch(r"(\w+?)(_strided_batched|_batched)?(_ex)?", base)
    core, batch, ex = m.group(1), m.group(2), m.group(3)
    variant = {"_strided_batched": "Strided", "_batched": "Batched", None: "Plain"}[batch]
    if ex:
        return (core + "_ex", variant, wide) if core in EX else None
    for f in sorted(FAMILIES, key=len, reverse=True):
        if core.endswith(f) and core[: -len(f)] in PREFIXES:
            return (ALIASES.get(f, f), variant, wide)
    return None


def depth(t):
    d = 0
    while t.startswith("*"):
        t = re.sub(r"^\*(const|mut)\s+", "", t)
        d += 1
    return t, d


PACKED = {"spmv", "hpmv", "tpmv", "tpsv", "spr", "spr2", "hpr", "hpr2"}


def argument(fam, variant, n, t):
    ln = n.lower()
    if ln == "results":
        ln = "result"
    # Packed matrices are AP in some declarations, A in others.
    if fam in PACKED:
        ln = re.sub(r"^(stride_?)?a$", r"\1ap", ln)
    if t in ENUMS:
        return f'p.e("{ln}")'
    if t == "rocblas_stride":
        if ln == "stride_inva" and fam == "trsm_ex":
            return "0"
        return f'p.stride("{re.sub(r"^stride_?", "", ln)}")'
    if t == "rocblas_datatype":
        key = ln[: -len("_type")]
        key = {"execution": "exec", "compute": "exec", "results": "result"}.get(key, key)
        return f'p.dtype("{key}")'
    if t in INTS:
        return f'p.int("{ln}")'
    base, d = depth(t)
    if base == "c_void":
        if ln == "inva":
            return "p.null()"
        arrays = {"gemm_ex": "abcd", "trsm_ex": "ab"}.get(fam, "xy")
        if variant == "Batched" and len(ln) == 1 and ln in arrays:
            return f'p.varray("{ln}")'
        return f'p.vptr("{ln}")'
    rust = {"rocblas_int": "i32"}.get(base, base)
    if d == 1:
        return f'p.ptr::<{rust}>("{ln}")'
    if d == 2:
        return f'p.array::<{rust}>("{ln}").cast()'
    raise ValueError(f"{n}: {t}")


tests, left = [], []
for name in exports:
    params = decls.get(name)
    fam = family(name) if params and params[0][1] == "rocblas_handle" else None
    if not fam:
        left.append(name)
        continue
    f, variant, wide = fam
    args = ", ".join(["p.h"] + [argument(f, variant, n, t) for n, t in params[1:]])
    tests.append(f"#[test]\nfn {name[len('rocblas_'):]}() {{\n"
                 f"    run(\"{f}\", Variant::{variant}, {str(wide).lower()}, |p| unsafe {{ zlocm_rocblas::{name}({args}) }});\n}}\n")

out = root / "tests/integration/rocblas_blas.rs"
out.write_text(
    "// Generated by tools/gen-rocblas-tests.py from rocBLAS's declarations and zlocm-rocblas's export list. Do not edit.\n"
    "//! Every BLAS function of zlocm's rocBLAS on this machine's cuBLAS against the CPU: each runs its family's problem\n"
    "//! (common/rocblas_families.rs) through the harness (common/rocblas.rs). Each test returns early, passing, when\n"
    "//! there is no CUDA device or no cuBLAS.\n"
    "#![allow(clippy::unnecessary_cast)]\n\n"
    "#[path = \"common/rocblas.rs\"]\nmod harness;\n#[path = \"common/rocblas_families.rs\"]\nmod families;\n\n"
    "use harness::{Variant, run};\nuse zlocm_rocblas_sys::*;\n\n" + "\n".join(tests))
print(f"{len(tests)} tests; left to the hand-written tests:")
for n in left:
    print(" ", n)
