"""Generates kernels/conv_fft.cuh from MIOpen 7.2.4's MIOpenConvFFT.cl: python3 conv_fft.py MIOpenConvFFT.cl conv_fft.cuh"""
import re, sys
src = open(sys.argv[1]).read()
out_path = sys.argv[2]
s = src
# 14x14 FwdPassWE zeroes a row of LDS words and, with no barrier between, fills words of it that other lanes zeroed:
# MIOpen relies on a wavefront's lanes running each store in program order. A barrier keeps that order where lanes
# run apart (threads on the CPU, warps on the GPU).
wave = "    ldsf[(me / 32) * 180 * 2 + met] = (*R0).x;\n\n    if(met < 25)"
assert s.count(wave) == 1
s = s.replace(wave, wave.replace("\n\n", "\n    barrier(CLK_LOCAL_MEM_FENCE); // wavefront store order\n\n"))
# 7x7 backward FwdPassWE reads the 16 filters of a work-group from one base, filter j at j filters on, which holds
# only when the group's 16 filters (K x C transposed: K fastest) stay in one C, K a multiple of 16; otherwise the
# reads pass the end of a filter row into others and past w. Each filter's place is taken from its own index (the
# same addresses when K is a multiple of 16), a deliberate deviation (ARCHITECTURE.md).
bwd = [
    ("        (*R4).x = bufIn[inOffset + (me * 25 * CFF_NFILTER + 24)];",
     "        (*R4).x = bufIn[weight_offset(batch * 16 + me) + 24];"),
    ("    (*R0).x = bufIn[inOffset + (((me / 24) + 0) * 25 * CFF_NFILTER + met)];\n"
     "    (*R1).x = bufIn[inOffset + (((me / 24) + 8) * 25 * CFF_NFILTER + met)];",
     "    (*R0).x = bufIn[weight_offset(batch * 16 + me / 24) + met];\n"
     "    (*R1).x = bufIn[weight_offset(batch * 16 + me / 24 + 8) + met];"),
    ("#ifdef CFF_BACKWARD\n    inOffset =\n        ((batch * 16) % CFF_CHANNELS) * 25 * CFF_NFILTER + ((batch * 16) / CFF_CHANNELS) * 25;",
     "#ifdef CFF_BACKWARD\n    // Filter t of the transposed filters is w[t % K][t / K].\n"
     "    const auto weight_offset = [=](uint t) {\n"
     "        return (t % CFF_CHANNELS * CFF_NFILTER + t / CFF_CHANNELS) * 25;\n"
     "    };"),
]
for a, b in bwd:
    assert s.count(a) == 1, a
    s = s.replace(a, b)
# Barriers in `if(cond) { ... }` at a kernel's top level, directly or in the passes it calls: AMD's s_barrier counts
# wavefronts, so lanes outside `cond` take part in them with their wave; CUDA's barrier counts threads, so those
# lanes pass the same number of barriers in an added `else`.
counts = {}
def block_end(t, start):
    d = 0; i = start
    while True:
        if t[i] == "{": d += 1
        elif t[i] == "}":
            d -= 1
            if d == 0: return i
        i += 1
out = []; pos = 0
for m in re.finditer(r"^(void (\w+)\(|    if\(.*\)\n    \{\n)", s, re.M):
    if m.group(2):
        start = s.index("{", m.end())
        counts[m.group(2)] = s[start:block_end(s, start)].count("barrier(")
        continue
    end = s.index("\n    }\n", m.end())
    body = s[m.end():end]
    n = body.count("barrier(") + sum(c for f, c in counts.items() if re.search(r"\b%s\(" % f, body))
    if n:
        assert not s[end + 7:].lstrip().startswith("else")
        out.append(s[pos:end + 7]); pos = end + 7
        out.append("    else\n    {\n        cff_barriers(%d);\n    }\n" % n)
out.append(s[pos:]); s = "".join(out)
# Transpose variants: both compiled, the MOD16 one renamed.
for X, name in [("IN", "transpose_in"), ("WT", "transpose_we"), ("OT", "transpose_out")]:
    tag = "#if defined(CFF_TRANSP_%s_MOD16)" % X
    i = s.index(tag)
    # find matching #else / #endif at depth 0
    depth = 0; pos = i + len(tag); els = end = None
    for m in re.finditer(r"^#(if|ifdef|ifndef|else|elif|endif)\b.*$", s[pos:], re.M):
        d = m.group(1)
        if d in ("if", "ifdef", "ifndef"): depth += 1
        elif d == "endif":
            if depth == 0: end = pos + m.start(); end_len = len(m.group(0)); break
            depth -= 1
        elif d == "else" and depth == 0: els = pos + m.start(); els_len = len(m.group(0))
    first = s[i + len(tag):els]
    first = first.replace("MIOpenConvFFT_%s(" % name, "MIOpenConvFFT_%s_mod16(" % name, 1)
    second = s[els + els_len:end]
    s = s[:i] + first + second + s[end + end_len:]
# (float2)(a, b) -> float2{(float)(a), (float)(b)} with balanced parentheses: OpenCL evaluates each component in its
# own type (double with a double literal) and converts it to float.
def split_top(t):
    parts, depth, cur = [], 0, ""
    for c in t:
        if c in "([{": depth += 1
        elif c in ")]}": depth -= 1
        if c == "," and depth == 0: parts.append(cur); cur = ""
        else: cur += c
    parts.append(cur); return parts
s = s.replace("(fvect2)(", "(float2)(")
out = []; i = 0
while True:
    j = s.find("(float2)(", i)
    if j < 0: out.append(s[i:]); break
    out.append(s[i:j]); k = j + len("(float2)("); depth = 1; m = k
    while depth:
        c = s[m]
        if c == "(": depth += 1
        elif c == ")": depth -= 1
        m += 1
    args = split_top(s[k:m-1])
    if len(args) == 1: args = args * 2
    out.append("float2{" + ", ".join("(float)(" + a.strip() + ")" for a in args) + "}"); i = m
s = "".join(out)
s = re.sub(r"\bfloat2 (\w+) = 0;", r"float2 \1 = float2{0.0f, 0.0f};", s)
s = re.sub(r"^(\s*)rC\[(\d+)\] = 0;", r"\1rC[\2] = float2{0.0f, 0.0f};", s, flags=re.M)
s = re.sub(r"__attribute__\(\(reqd_work_group_size\([^()]*\)\)\)", "", s)
s = re.sub(r"\.s0\b", ".x", s); s = re.sub(r"\.s1\b", ".y", s)
s = re.sub(r"\brestrict\b", "__restrict__", s)
s = re.sub(r"\bstatic __constant\b", "static __constant__", s)
s = re.sub(r"^(\s*)__local (\w+) (\w+)\[", r"\1CFF_SHARED \2 \3[", s, flags=re.M)
s = re.sub(r"\b__local\s+", "", s)
s = re.sub(r"\b__global\s+", "", s)
s = re.sub(r"^void ", "__device__ void ", s, flags=re.M)
# kernels: CFF_KERNEL, a trailing CffParams argument, CFF_INIT first
res = []; i = 0
for m in re.finditer(r"__kernel\s+void\s*\n?\s*(\w+)\s*\(", s):
    pass
pos = 0; parts = []
while True:
    m = re.compile(r"__kernel\s+void\s*(\w+)\s*\(").search(s, pos)
    if not m: parts.append(s[pos:]); break
    parts.append(s[pos:m.start()])
    k = m.end(); depth = 1
    while depth:
        c = s[k]
        if c == "(": depth += 1
        elif c == ")": depth -= 1
        k += 1
    params = s[m.end():k-1]
    brace = s.index("{", k)
    parts.append('CFF_KERNEL void %s(%s, CffParams cffp)%s{\n    CFF_INIT\n' % (m.group(1), params, s[k:brace]))
    pos = brace + 1
s = "".join(parts)
s = s.replace("barrier(CLK_LOCAL_MEM_FENCE)", "cff_barrier()").replace("mem_fence(CLK_LOCAL_MEM_FENCE)", "__threadfence_block()")
assert "__kernel" not in s and "__local" not in s and "barrier(CLK" not in s, "leftover"
header = """// MIOpen 7.2.4's MIOpenConvFFT.cl (projects/miopen/src/kernels, MIT license, Copyright (c) 2017 Advanced Micro
// Devices, Inc.), generated from that file by mechanical substitutions: OpenCL qualifiers and work-item functions
// (`CFF_KERNEL`, `CFF_SHARED`); float2 literals and .s0/.s1; barriers that the lanes a branch leaves out also pass
// (an `else` with `cff_barriers`, as AMD's barrier counts wavefronts) and one where the file relies on a
// wavefront's store order (14x14 `FwdPassWE`); 7x7 backward `FwdPassWE`'s filter reads, each from its own index
// (MIOpen's run past w unless K is a multiple of 16); both variants of each transpose, the MOD16 one
// renamed `_mod16`; a trailing `CffParams` argument carrying CFF_BATCH, CFF_NFILTER, CFF_CHANNELS and CFF_HALFW,
// which MIOpen compiles in. The arithmetic is the file's, rounded as AMD's build of it (`conv_fft_prelude.cuh`).
// Include after `conv_fft_prelude.cuh` and the variant's CFF_IMG_SZ_*, CFF_IMG_H/W, CFF_BACKWARD and
// CFF_CGEMM_CHOICE_* definitions; it compiles for the GPU and, with CFF_HOST, the CPU.
"""
open(out_path, "w").write(header + s)
