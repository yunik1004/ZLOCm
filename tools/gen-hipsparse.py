#!/usr/bin/env python3
"""The hipSPARSE functions that forward to cuSPARSE, generated.

Reads hipSPARSE's declarations (crates/zlocm-sparse-sys/src/sparse.rs) and cuSPARSE's
(crates/zlocm-rocsparse-sys/src/cusparse.rs), both from tools/bindgen.sh, pairs each hipSPARSE function with the cuSPARSE function of its name whose parameters are the same
types in the same order (hipSPARSE's types named as cuSPARSE's: `hipsparseHandle_t` is `cusparseHandle_t`,
`hipComplex` is `cuComplex`, `hipStream_t` is `cudaStream_t`, `hipDataType` is `cudaDataType`), and checks that the
enums the two share have the same values, but for those converted by zlocm-sparse's convert.rs (CONVERTED). It
writes crates/zlocm-sparse/src/forward.rs, one `forward!` line for each pair zlocm-sparse does not implement by hand
(every exported name its other modules mention: their functions, and the names their macros define), naming the sparse-matrix descriptors each function takes
(which a COO array-of-structures descriptor is refreshed for), and the list of implemented functions in
crates/zlocm-sparse/src/lib.rs: the generated ones and those implemented by hand. A cuSPARSE function counts only if
libcusparse exports it: cusparse.h still declares some that the library no longer has.

usage: tools/gen-hipsparse.py [-v] [LIBCUSPARSE]
"""
import pathlib, re, subprocess, sys

root = pathlib.Path(__file__).resolve().parent.parent
sys_dir = root / "crates/zlocm-sparse-sys/src"
crate = root / "crates/zlocm-sparse"
hip_rs = (sys_dir / "sparse.rs").read_text()
cu_rs = (sys_dir.parent.parent / "zlocm-rocsparse-sys" / "src" / "cusparse.rs").read_text()
exports = {l.strip() for l in (crate / "exports-hipsparse.txt").read_text().splitlines() if l and not l.startswith("#")}
by_hand = set()
for f in (crate / "src").glob("*.rs"):
    if f.name not in ("forward.rs", "lib.rs"):
        by_hand |= set(re.findall(r"\b(hipsparse\w+)\b", f.read_text())) & exports

# Enums converted by convert.rs (the function named), whose values differ between the libraries.
CONVERTED = {"hipsparseCsr2CscAlg_t": "csr2csc_alg"}


def params(text):
    """(name, type) of a comma-separated parameter list."""
    out, depth, cur = [], 0, ""
    for ch in text + ",":
        if ch == "," and depth == 0:
            if cur.strip():
                n, t = cur.split(":", 1)
                out.append((n.strip(), " ".join(t.split())))
            cur = ""
            continue
        depth += ch in "(<[" and 1 or 0
        depth -= ch in ")>]" and 1 or 0
        cur += ch
    return out


def balanced(s, i):
    """The text between s[i] == '(' and its closing parenthesis, and the index after it."""
    depth = 0
    for j in range(i, len(s)):
        depth += s[j] == "("
        depth -= s[j] == ")"
        if depth == 0:
            return s[i + 1 : j], j + 1
    raise ValueError("unbalanced")


def functions(rs, pattern):
    out = {}
    for m in re.finditer(pattern, rs):
        body, end = balanced(rs, m.end() - 1)
        ret = re.match(r"\s*->\s*([^;,]+?)\s*[;,]", rs[end:])
        out[m.group(1)] = (params(body), ret.group(1).strip() if ret else "()")
    return out


hip = functions(hip_rs, r"pub fn (hipsparse\w+)\(")
cu = functions(cu_rs, r"pub (cusparse\w+):\s*(?:Result<\s*)?unsafe extern \"C\" fn\(")
library = next((a for a in sys.argv[1:] if a != "-v"), "/usr/local/cuda/lib64/libcusparse.so.12")
defined = set(re.findall(r" T (cusparse\w+)", subprocess.run(["nm", "-D", "--defined-only", library], check=True,
                                                              capture_output=True, text=True).stdout))
cu = {k: v for k, v in cu.items() if k in defined}


def enums(rs):
    out = {}
    for m in re.finditer(r"pub mod (\w+) \{(.*?)\n\}", rs, re.S):
        out[m.group(1)] = dict(re.findall(r"pub const (\w+): Type = (-?[\d_]+);", m.group(2)))
    return out


def cu_name(t):
    """A type as cuSPARSE names it; `*const` as `*mut`, the same to the ABI (cuSPARSE's const is not always
    hipSPARSE's)."""
    t = t.replace("::std::os::raw::", "").replace("*const ", "*mut ")
    t = re.sub(r"\bhipsparse", "cusparse", t)
    t = re.sub(r"\bhipComplex\b", "cuComplex", t)
    t = re.sub(r"\bhipDoubleComplex\b", "cuDoubleComplex", t)
    t = re.sub(r"\bhipStream_t\b", "cudaStream_t", t)
    t = re.sub(r"\bhipDataType::Type\b", "cudaDataType", t)
    t = re.sub(r"\bhipLibraryPropertyType::Type\b", "libraryPropertyType", t)
    return t


# Enums of the same name must have the same values, but for those converted.
hip_enums, cu_enums = enums(hip_rs), enums(cu_rs)
same_enums = set()
for name, values in hip_enums.items():
    cn = cu_name(name)
    if cn not in cu_enums or name in CONVERTED:
        continue
    cv = cu_enums[cn]
    bad = [k for k, v in values.items() if cv.get(cu_name(k.replace("HIPSPARSE", "CUSPARSE").replace("HIP_", "CUDA_"))) not in (None, v)]
    if not bad:
        same_enums.add(name)
    else:
        print(f"{name}: values differ ({', '.join(bad)}); not forwarded", file=sys.stderr)


def compatible(hp, cp):
    if len(hp) != len(cp):
        return False
    for (_, ht), (_, ct) in zip(hp, cp):
        m = re.search(r"\b(hipsparse\w+_t)::Type", ht)
        if m and m.group(1) in CONVERTED:
            if cu_name(ht) != cu_name(ct):
                return False
            continue
        if m and m.group(1) not in same_enums:
            return False
        if cu_name(ht) != cu_name(ct):
            return False
    return True


forwards, names, unmatched = [], [], []
for name, (hp, ret) in sorted(hip.items()):
    if name not in exports or name in by_hand:
        continue
    cn = "cu" + name[3:]
    if cn not in cu or not compatible(hp, cu[cn][0]) or cu_name(ret) != cu_name(cu[cn][1]):
        unmatched.append(name)
        continue
    sig = ", ".join(f"{n}: {t}" for n, t in hp)
    convs = ", ".join(f"{n} = {CONVERTED[m.group(1)]}" for n, t in hp
                      if (m := re.search(r"\b(hipsparse\w+_t)::Type", t)) and m.group(1) in CONVERTED)
    mats = ", ".join(n for n, t in hp if re.fullmatch(r"hipsparse(Const)?SpMatDescr_t", t))
    mats = f"{hp[0][0]}; {mats}" if mats and hp[0][1] == "hipsparseHandle_t" else ""
    forwards.append(f"    {name}({sig})\n        => {cn} [{convs}] [{mats}];")
    names.append(name)

out = crate / "src/forward.rs"
out.write_text(
    "// Generated by tools/gen-hipsparse.py from hipSPARSE's and cuSPARSE's declarations. Do not edit.\n"
    "// hipSPARSE functions on the cuSPARSE functions of the same arguments.\n\n"
    "forward! {\n" + "\n".join(forwards) + "\n}\n"
)
lib = crate / "src/lib.rs"
text = lib.read_text()
m = re.search(r"sparse_entry_points!\(\s*hipsparse,[^\[]*\[(.*?)\]", text, re.S)
listed = sorted(set(names) | (by_hand & exports))
lib.write_text(text[: m.start(1)] + "\n" + "".join(f"        {n},\n" for n in listed) + "    " + text[m.end(1):])
missing = sorted(exports - set(listed))
print(f"{len(names)} functions generated, {len(by_hand & exports)} by hand, {len(missing)} not implemented")
if "-v" in sys.argv:
    print(" ".join(missing))
