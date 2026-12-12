#!/usr/bin/env python3
"""The rocBLAS functions that forward to cuBLAS, generated.

Reads rocBLAS's declarations (crates/zlocm-rocblas-sys/src/rocblas.rs, from tools/bindgen.sh) and cuBLAS's header
(cublas_api.h of the CUDA toolkit), pairs each rocBLAS function with the cuBLAS one of its name (`rocblas_sgemm`:
`cublasSgemm_v2` or `cublasSgemm`; `rocblas_saxpy_strided_batched_64`: `cublasSaxpyStridedBatched_64`; names compared
without case, so `rocblas_hshgemv_batched` is `cublasHSHgemvBatched`) whose parameters are the same types in the same
order, enums aside (converted by zlocm-rocblas's convert.rs), and writes crates/zlocm-rocblas/src/forward.rs, for
the functions zlocm-rocblas does not implement by hand (the other files of its src/):
  forward!      the pairs;
  batched!      the batched functions cuBLAS lacks (`rocblas_saxpy_batched`, `rocblas_saxpy_strided_batched`, maybe
                `_64`) whose unbatched function pairs: one cuBLAS call per batch;
  batched_own!  those whose unbatched function zlocm-rocblas implements by hand: a call of it per batch;
  narrow!       the `_64` functions cuBLAS lacks whose 32-bit function is implemented (`rocblas_srotg_64`): their
                64-bit integers narrowed, `rocblas_status_invalid_size` when one does not fit.
It prints the functions neither generated nor written by hand.

usage: tools/gen-rocblas.py [CUBLAS_API_H]
"""
import pathlib, re, sys

root = pathlib.Path(__file__).resolve().parent.parent
header = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "/usr/local/cuda/include/cublas_api.h").read_text()
bindings = (root / "crates/zlocm-rocblas-sys/src/rocblas.rs").read_text()
src = root / "crates/zlocm-rocblas/src"
by_hand = "".join(p.read_text() for p in sorted(src.glob("*.rs")) if p.name != "forward.rs")
exports = {l.strip() for l in (root / "crates/zlocm-rocblas/exports-rocblas.txt").read_text().splitlines()
           if l.strip() and not l.startswith("#")}

# Canonical parameter types: (base, pointer depth). Enums carry the convert.rs function that maps them.
ENUMS = {"op": "operation", "fill": "fill", "diag": "diagonal", "side": "side", "dtype": "datatype"}
ROC_BASE = {
    "rocblas_int": "int", "i32": "int", "i64": "i64", "rocblas_stride": "i64", "f32": "f32", "f64": "f64",
    "rocblas_float_complex": "c32", "rocblas_double_complex": "c64", "rocblas_half": "half",
    "rocblas_bfloat16": "bf16", "::std::os::raw::c_void": "void", "rocblas_operation": "op",
    "rocblas_fill": "fill", "rocblas_diagonal": "diag", "rocblas_side": "side", "rocblas_datatype": "dtype",
}
CU_BASE = {
    "int": "int", "int64_t": "i64", "long long int": "i64", "long long": "i64", "float": "f32", "double": "f64",
    "cuComplex": "c32", "cuDoubleComplex": "c64", "__half": "half", "__nv_bfloat16": "bf16", "void": "void", "cublasOperation_t": "op",
    "cublasFillMode_t": "fill", "cublasDiagType_t": "diag", "cublasSideMode_t": "side", "cudaDataType": "dtype",
    "cudaDataType_t": "dtype",
}


def roc_type(t):
    t = t.strip()
    depth = 0
    while t.startswith("*"):
        t = re.sub(r"^\*(const|mut)\s+", "", t)
        depth += 1
    return (ROC_BASE.get(t), depth)


def cu_type(p):
    p = re.sub(r"\bconst\b", "", p)
    depth = p.count("*") + p.count("[")
    p = re.sub(r"\[[^\]]*\]", "", p).replace("*", " ")
    words = p.split()
    return (CU_BASE.get(" ".join(words[:-1])), depth)  # the last word is the parameter's name


roc = {}
for m in re.finditer(r"pub fn (rocblas_\w+)\(\s*(.*?)\)\s*->\s*rocblas_status;", bindings, re.S):
    params = [p.strip() for p in m.group(2).split(",") if p.strip()]
    if any(p == "..." for p in params):
        continue
    roc[m.group(1)] = [(p.split(":", 1)[0].strip(), p.split(":", 1)[1].strip()) for p in params]

cu = {}
flat = re.sub(r"\s+", " ", header)
for m in re.finditer(r"cublasStatus_t CUBLASWINAPI (cublas\w+) ?\(([^)]*)\);", flat):
    cu[m.group(1)] = [cu_type(p.strip()) for p in m.group(2).split(",")]
cu_lower = {}
for name in cu:
    cu_lower.setdefault(name.lower(), name)

# Functions written by hand: `pub unsafe fn rocblas_x`, and the rocBLAS functions a macro invocation of the
# hand-written code names before a line's `=` or `=>` (after it, what they are made of).
invoked = re.findall(r"^\w+! \{\n(.*?)^\}", by_hand, re.S | re.M)
made = {n for block in invoked for line in block.splitlines()
        for n in re.findall(r"\brocblas_\w+", re.split(r"=>|=", line)[0])}
# And the variadic ones, in C (csrc/).
in_c = {n for p in sorted((src.parent / "csrc").glob("*.c")) for n in re.findall(r"^\w+ (rocblas_\w+)\(", p.read_text(), re.M)}
handwritten = (set(re.findall(r'pub (?:unsafe )?(?:extern "C" )?fn (rocblas_\w+)', by_hand)) | made | in_c) & exports


def handle_of(params):
    return bool(params) and params[0][1] == "rocblas_handle"


def candidates(name):
    """cuBLAS names `name` may pair with, lower case."""
    m = re.fullmatch(r"rocblas_(\w+?)(_strided_batched|_batched)?(_64)?", name)
    base, batch, wide = m.group(1), (m.group(2) or "").replace("_", ""), m.group(3) or ""
    stem = "cublas" + base + batch
    if wide:
        return [stem + "_v2_64", stem + "_64"]
    return [stem + "_v2", stem]


def pair(name, params):
    """The cuBLAS function `name` forwards to, if one takes the same arguments."""
    ours = [roc_type(t) for _, t in params[1:]]
    for c in candidates(name):
        real = cu_lower.get(c)
        if real is None:
            continue
        theirs = cu[real][1:]
        if len(ours) == len(theirs) and all(a[0] is not None and a == b for a, b in zip(ours, theirs)):
            return real
    return None


pairs = {n: pair(n, p) for n, p in roc.items() if handle_of(p)}
forwards, batches, own, names = [], [], [], []
for name, params in sorted(roc.items()):
    if name in handwritten or name not in exports or not pairs.get(name):
        continue
    args = ", ".join(f"{n}: {t} = {ENUMS.get(roc_type(t)[0], 'same')}" for n, t in params[1:])
    forwards.append(f"    {name} => {pairs[name]}({args});")
    names.append(name)


def narrow(name, params):
    """The narrow! entry of `name`, a `_64` function whose 32-bit twin is implemented and takes the same arguments,
    each 64-bit integer there 32-bit."""
    twin = name[:-3]
    if not name.endswith("_64") or twin not in roc or (pairs.get(twin) is None and twin not in handwritten):
        return None
    theirs = roc[twin]
    if len(theirs) != len(params) or not handle_of(params):
        return None
    narrowed = []
    for (n, t), (_, u) in zip(params[1:], theirs[1:]):
        (a, ad), (b, bd) = roc_type(t), roc_type(u)
        if a is None or b is None:
            return None
        if (a, ad) == ("i64", 0) and (b, bd) == ("int", 0):
            narrowed.append(n)
        elif (a, ad) != (b, bd):
            return None
    sig = ", ".join(f"{n}: {t}" for n, t in params[1:])
    args = ", ".join(n for n, _ in params[1:])
    return f"    {name}({sig}) [{', '.join(narrowed)}] => {twin}({args});"


narrows = []
for name, params in sorted(roc.items()):
    if name in handwritten or name not in exports or pairs.get(name):
        continue
    entry = narrow(name, params)
    if entry:
        narrows.append(entry)
        names.append(name)
        handwritten.add(name)  # an unbatched function of zlocm's own for batched_own!


def batched(name, params):
    """The batched! entry of `name` (`rocblas_x_batched`, `rocblas_x_strided_batched`, maybe `_64`)."""
    m = re.fullmatch(r"(rocblas_\w+?)_(strided_)?batched(_ex)?(_64)?", name)
    if not m or not handle_of(params):
        return None
    base = m.group(1) + (m.group(3) or "") + (m.group(4) or "")
    if base not in roc or (pairs.get(base) is None and base not in handwritten):
        return None
    unbatched = roc[base][1:]
    qs = [q for q in params[1:] if q[0] != "batch_count"]
    if len(qs) + 2 != len(params):
        return None
    types = dict(qs)
    names_ = {n for n, _ in qs}

    def offset(p, elements):
        # Untyped operands are offset by the size of their type, the parameter after them (`x, x_type`).
        if roc_type(types[p])[0] != "void":
            return f"{p}.offset({elements})"
        tname = next((t for t in (f"{p}_type", f"{p.lower()}_type", f"{p.rstrip('s')}_type") if t in names_), None)
        if tname is None:
            raise LookupError(p)
        return f"{p}.byte_offset({elements} * elem_size({tname}))"

    exprs, arrays, convs, j = [], [], [], 0
    for n, t in qs:
        if t == "rocblas_stride":
            # The stride of the last pointer operand before it (`x, incx, stridex`).
            k = next((k for k in range(len(exprs) - 1, -1, -1) if exprs[k][2]), None)
            if k is None:
                return None
            pn = exprs[k][0]
            exprs[k] = (pn, offset(pn, f"batch * {n} as isize"), False)
            continue
        if j >= len(unbatched):
            return None
        un, ut = unbatched[j]
        j += 1
        (qb, qd), (ub, ud) = roc_type(t), roc_type(ut)
        if qb != ub or qb is None:
            return None
        if qd == ud + 1 or (not m.group(2) and qb == "void" and qd == 1 and n in ("x", "y")):
            # An array of pointers (the untyped x and y of `_batched_ex` functions are too).
            arrays.append(n)
            exprs.append((n, f"{n}[batch as usize]", False))
        elif qd == ud and qd > 0 and n in ("result", "results"):
            # Reductions' results, one per batch.
            exprs.append((n, offset(n, "batch"), False))
        elif qd == ud:
            if qb in ENUMS:
                convs.append(f"{n} = {ENUMS[qb]}")
            # A pointer here may be strided by the next parameter.
            exprs.append((n, n, qd > 0))
        else:
            return None
    if j != len(unbatched):
        return None
    sig = ", ".join(f"{n}: {t}" for n, t in params[1:])
    args = ", ".join(e for _, e, _ in exprs)
    if pairs.get(base) is None:
        # On zlocm's own unbatched function, which converts its arguments.
        return ("own", f"    {name}({sig}) batch_count [{', '.join(arrays)}]\n        => {base} |batch| ({args});")
    ctys = ", ".join(t for _, t in unbatched)
    return ("cu", f"    {name}({sig}) batch_count [{', '.join(arrays)}; {', '.join(convs)}]\n"
            f"        => {pairs[base]}({ctys}) |batch| ({args});")


for name, params in sorted(roc.items()):
    if name in handwritten or name in names or name not in exports or pairs.get(name):
        continue
    try:
        entry = batched(name, params)
    except LookupError:
        entry = None
    if entry:
        (batches if entry[0] == "cu" else own).append(entry[1])
        names.append(name)

out = src / "forward.rs"
out.write_text(
    "// Generated by tools/gen-rocblas.py from rocBLAS's declarations and cuBLAS's cublas_api.h. Do not edit.\n"
    "// rocBLAS functions on the cuBLAS functions of the same arguments (forward!), and batched ones on cuBLAS's\n"
    "// unbatched function (batched!) or zlocm-rocblas's own (batched_own!), a call per batch.\n\n"
    "forward! {\n" + "\n".join(forwards) + "\n}\n\n"
    "batched! {\n" + "\n".join(batches) + "\n}\n\n"
    "batched_own! {\n" + "\n".join(own) + "\n}\n\n"
    "narrow! {\n" + "\n".join(narrows) + "\n}\n"
)
left = sorted(exports - set(names) - handwritten)
print(f"{len(forwards)} forwarded, {len(batches)} batched on cuBLAS, {len(own)} batched on zlocm's, "
      f"{len(narrows)} narrowed, {len(handwritten) - len(narrows)} by hand, {len(left)} left")
for n in left:
    print("  " + n)
