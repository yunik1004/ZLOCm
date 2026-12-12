#!/usr/bin/env python3
"""The hipBLAS functions that forward to cuBLAS, generated.

Reads hipBLAS's declarations (crates/zlocm-blas-sys/src/blas.rs, from tools/bindgen.sh) and cuBLAS's header
(cublas_api.h of the CUDA toolkit), pairs each hipBLAS function with the cuBLAS one of its name (`hipblasSaxpy`:
`cublasSaxpy_v2` or `cublasSaxpy`; `hipblasSaxpy_64`: `cublasSaxpy_v2_64`, `cublasSaxpy_64`, or the 32-bit ones
when it has no 64-bit argument) whose parameters are the same types in the same order, enums aside (converted by
zlocm-blas's convert.rs), and writes crates/zlocm-blas/src/forward.rs, for the functions zlocm-blas does not
implement by hand (hipblas.rs, more.rs):
  forward!  the pairs;
  plain!    the pairs of functions without a handle (host / device copies);
  batched!  the batched functions cuBLAS lacks (`hipblasSaxpyBatched`, `hipblasSaxpyStridedBatched`) whose unbatched
            function pairs: one cuBLAS call per batch;
  batched_own!  those whose unbatched function zlocm-blas implements by hand: a call of it per batch.
It adds the names it wrote, and those implemented by hand, to the list of implemented hipBLAS functions in
crates/zlocm-blas/src/lib.rs.

usage: tools/gen-hipblas.py [CUBLAS_API_H]
"""
import pathlib, re, sys

root = pathlib.Path(__file__).resolve().parent.parent
header = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "/usr/local/cuda/include/cublas_api.h").read_text()
bindings = (root / "crates/zlocm-blas-sys/src/blas.rs").read_text()
by_hand = (root / "crates/zlocm-blas/src/hipblas.rs").read_text() + (root / "crates/zlocm-blas/src/more.rs").read_text()

# Canonical parameter types: (base, pointer depth). Enums carry the convert.rs function that maps them.
ENUMS = {"op": "operation", "fill": "fill_mode", "diag": "diag_type", "side": "side_mode", "dtype": "data_type",
         "compute": "compute_type", "algo": "gemm_algo"}
HIP_BASE = {
    "::std::os::raw::c_int": "int", "i32": "int", "i64": "i64", "hipblasStride": "i64",
    "::std::os::raw::c_longlong": "i64", "f32": "f32", "f64": "f64", "hipblasComplex": "c32", "hipComplex": "c32",
    "hipblasDoubleComplex": "c64", "hipDoubleComplex": "c64", "hipblasHalf": "half", "hipblasBfloat16": "bf16",
    "::std::os::raw::c_void": "void",
    "hipblasOperation_t::Type": "op", "hipblasFillMode_t::Type": "fill", "hipblasDiagType_t::Type": "diag",
    "hipblasSideMode_t::Type": "side", "hipDataType::Type": "dtype", "hipblasComputeType_t::Type": "compute",
    "hipblasGemmAlgo_t::Type": "algo", "hipblasAtomicsMode_t::Type": "atomics", "usize": "size",
    "hipStream_t": "stream",
}
CU_BASE = {
    "int": "int", "int64_t": "i64", "long long int": "i64", "long long": "i64", "float": "f32", "double": "f64",
    "cuComplex": "c32", "cuDoubleComplex": "c64", "__half": "half", "void": "void", "cublasOperation_t": "op",
    "cublasFillMode_t": "fill", "cublasDiagType_t": "diag", "cublasSideMode_t": "side", "cudaDataType": "dtype",
    "cudaDataType_t": "dtype", "cublasComputeType_t": "compute", "cublasGemmAlgo_t": "algo",
    "cublasAtomicsMode_t": "atomics", "size_t": "size", "cudaStream_t": "stream",
}


def hip_type(t):
    t = t.strip()
    depth = 0
    while t.startswith("*"):
        t = re.sub(r"^\*(const|mut)\s+", "", t)
        depth += 1
    return (HIP_BASE.get(t), depth)


def cu_type(p):
    p = re.sub(r"\bconst\b", "", p)
    depth = p.count("*") + p.count("[")
    p = re.sub(r"\[[^\]]*\]", "", p).replace("*", " ")
    words = p.split()
    base = " ".join(words[:-1])  # the last word is the parameter's name
    return (CU_BASE.get(base), depth)


hip = {}
for m in re.finditer(r"pub fn (hipblas\w+)\(\s*(.*?)\)\s*->\s*hipblasStatus_t::Type;", bindings, re.S):
    params = [p.strip() for p in m.group(2).split(",\n") if p.strip()]
    params = [p.rstrip(",") for p in params]
    hip[m.group(1)] = [(p.split(":", 1)[0].strip(), p.split(":", 1)[1].strip()) for p in params]

cu = {}
flat = re.sub(r"\s+", " ", header)
for m in re.finditer(r"cublasStatus_t CUBLASWINAPI (cublas\w+) ?\(([^)]*)\);", flat):
    params = [p.strip() for p in m.group(2).split(",")]
    cu[m.group(1)] = [cu_type(p) for p in params]

# Functions written out, and those a macro of the hand-written code makes: the hipBLAS functions an invocation
# names before a line's `=` (after it, what they are made of).
invoked = re.findall(r"^\w+! \{\n(.*?)^\}", by_hand, re.S | re.M)
made = {n for block in invoked for line in block.splitlines() for n in re.findall(r"\bhipblas\w+", line.split("=")[0])}
handwritten = set(re.findall(r"pub unsafe fn (hipblas\w+)", by_hand)) | (made & set(hip))

def candidates(name):
    rest = name[len("hipblas"):]
    if rest.endswith("_64"):
        return [f"cublas{rest[:-3]}_v2_64", f"cublas{rest}", f"cublas{rest[:-3]}_v2", f"cublas{rest[:-3]}"]
    return [f"cublas{rest}_v2", f"cublas{rest}"]


def pair(name, params, handle):
    """The cuBLAS function `name` forwards to, if one takes the same arguments."""
    ours = [hip_type(t) for _, t in params[1 if handle else 0:]]
    for c in candidates(name):
        theirs = cu.get(c)
        if theirs is None:
            continue
        theirs = theirs[1:] if handle else theirs
        if len(ours) == len(theirs) and all(a[0] is not None and a == b for a, b in zip(ours, theirs)):
            return c
    return None


def handle_of(params):
    return bool(params) and params[0][1] == "hipblasHandle_t"


pairs = {n: pair(n, p, handle_of(p)) for n, p in hip.items()}
forwards, plains, batches, own, names = [], [], [], [], []
for name, params in sorted(hip.items()):
    target = pairs[name]
    if name in handwritten or target is None:
        continue
    if handle_of(params):
        args = ", ".join(f"{n}: {t} = {ENUMS.get(hip_type(t)[0], 'same')}" for n, t in params[1:])
        forwards.append(f"    {name} => {target}({args});")
    else:
        plains.append(f"    {name} => {target}({', '.join(f'{n}: {t}' for n, t in params)});")
    names.append(name)


def batched(name, params):
    """The batched! entry of `name` (`hipblasXBatched`, `hipblasXStridedBatched`, maybe `_64`)."""
    m = re.fullmatch(r"(hipblas\w+?)(Strided)?Batched(Ex)?(_64)?", name)
    if not m or not handle_of(params):
        return None
    base = m.group(1) + (m.group(3) or "") + (m.group(4) or "")
    if base not in hip or (pairs.get(base) is None and base not in handwritten):
        return None
    unbatched = hip[base][1:]
    qs = [q for q in params[1:] if q[0] != "batchCount"]
    if len(qs) + 2 != len(params):
        return None
    count = "batchCount"
    types = dict(qs)
    names_ = {n for n, _ in qs}

    def offset(p, elements):
        # Untyped operands are offset by the size of their type, the parameter after them (`x, xType`).
        if hip_type(types[p])[0] != "void":
            return f"{p}.offset({elements})"
        if f"{p}Type" not in names_:
            raise LookupError(p)
        return f"{p}.byte_offset({elements} * elem_size({p}Type))"

    exprs, arrays, convs, j = [], [], [], 0
    for k, (n, t) in enumerate(qs):
        if t == "hipblasStride" and n.lower().startswith("stride"):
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
        (qb, qd), (ub, ud) = hip_type(t), hip_type(ut)
        if qb != ub or qb is None:
            return None
        if qd == ud + 1:
            arrays.append(n)
            exprs.append((n, f"{n}[batch as usize]", False))
        elif qd == ud and qd > 0 and (n in ("result", "deviceInfo") or n == "info" and "getrf" in base):
            # Per batch: reductions' results, getrf's and gels's device info.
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
    ctys = ", ".join(t for _, t in unbatched)
    args = ", ".join(e for _, e, _ in exprs)
    if pairs.get(base) is None:
        # On zlocm's own unbatched function, which converts its arguments.
        return ("hip", f"    {name}({sig}) [{count}; {', '.join(arrays)}]\n        => {base} |batch| ({args});")
    return ("cu", f"    {name}({sig}) [{count}; {', '.join(arrays)}; {', '.join(convs)}]\n"
            f"        => {pairs[base]}({ctys}) |batch| ({args});")


for name, params in sorted(hip.items()):
    if name in handwritten or pairs[name] is not None:
        continue
    try:
        entry = batched(name, params)
    except LookupError:
        entry = None
    if entry:
        (batches if entry[0] == "cu" else own).append(entry[1])
        names.append(name)

out = root / "crates/zlocm-blas/src/forward.rs"
out.write_text(
    "// Generated by tools/gen-hipblas.py from hipBLAS's declarations and cuBLAS's cublas_api.h. Do not edit.\n"
    "// hipBLAS functions on the cuBLAS functions of the same arguments (forward!, plain!), and batched ones on\n"
    "// cuBLAS's unbatched function (batched!) or zlocm-blas's own (batched_own!), a call per batch.\n\n"
    "forward! {\n" + "\n".join(forwards) + "\n}\n\nplain! {\n" + "\n".join(plains) + "\n}\n\n"
    "batched! {\n" + "\n".join(batches) + "\n}\n\nbatched_own! {\n" + "\n".join(own) + "\n}\n"
)
lib = root / "crates/zlocm-blas/src/lib.rs"
text = lib.read_text()
m = re.search(r"blas_entry_points!\(\s*hipblas,\s*\[(.*?)\]", text, re.S)
listed = sorted({x.strip() for x in m.group(1).split(",") if x.strip()} | set(names) | (handwritten & set(hip)))
lib.write_text(text[: m.start(1)] + "\n" + "".join(f"        {n},\n" for n in listed) + "    " + text[m.end(1):])
print(f"{len(names)} functions generated")
