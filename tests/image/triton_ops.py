"""Triton kernels the AMD backend compiles at run time for gfx950 (`hipModuleLoadData`), run under zlocm and
checked against torch: elementwise, reductions, scans, matmul (`tl.dot`, MFMA) in each dtype and fp8, block pointers
and autotuning, microscaled matmul (`tl.dot_scaled`: gfx950's scaled MFMA), atomics, softmax, layer norm, flash
attention, and the launch options (warps, stages)."""

import sys

import torch
import triton
import triton.language as tl
from triton.language.extra import libdevice

failed = []


def check(name, got, want, atol=1e-2, rtol=1e-2):
    ok = torch.allclose(got.float().cpu(), want.float().cpu(), atol=atol, rtol=rtol)
    print(name, "ok" if ok else "FAILED")
    if not ok:
        err = (got.float().cpu() - want.float().cpu()).abs().max().item()
        print("  max error", err)
        failed.append(name)


@triton.jit
def unary(x, o, n, B: tl.constexpr):
    i = tl.program_id(0) * B + tl.arange(0, B)
    m = i < n
    v = tl.load(x + i, mask=m).to(tl.float32)
    r = tl.exp(v) * tl.sin(v) + tl.sqrt(tl.abs(v)) - tl.log(tl.abs(v) + 1.0) + tl.sigmoid(v)
    r = tl.where(v > 0, r, libdevice.tanh(v) + libdevice.erf(v))
    tl.store(o + i, r.to(o.dtype.element_ty), mask=m)


@triton.jit
def row_sum(x, o, cols, B: tl.constexpr):
    r = tl.program_id(0)
    c = tl.arange(0, B)
    v = tl.load(x + r * cols + c, mask=c < cols, other=0.0)
    tl.store(o + r, tl.sum(v, axis=0))
    tl.store(o + tl.num_programs(0) + r, tl.max(v, axis=0))


@triton.jit
def scan(x, o, B: tl.constexpr):
    c = tl.arange(0, B)
    tl.store(o + c, tl.cumsum(tl.load(x + c), axis=0))


@triton.jit
def matmul(a, b, c, M, N, K, sam, sak, sbk, sbn, scm, scn, BM: tl.constexpr, BN: tl.constexpr, BK: tl.constexpr):
    pm, pn = tl.program_id(0), tl.program_id(1)
    rm = pm * BM + tl.arange(0, BM)
    rn = pn * BN + tl.arange(0, BN)
    rk = tl.arange(0, BK)
    acc = tl.zeros((BM, BN), dtype=tl.float32)
    for k in range(0, tl.cdiv(K, BK)):
        kk = k * BK + rk
        x = tl.load(a + rm[:, None] * sam + kk[None, :] * sak, mask=(rm[:, None] < M) & (kk[None, :] < K), other=0.0)
        y = tl.load(b + kk[:, None] * sbk + rn[None, :] * sbn, mask=(kk[:, None] < K) & (rn[None, :] < N), other=0.0)
        acc += tl.dot(x, y)
    tl.store(c + rm[:, None] * scm + rn[None, :] * scn, acc.to(c.dtype.element_ty),
             mask=(rm[:, None] < M) & (rn[None, :] < N))


@triton.jit
def histogram(x, o, n, B: tl.constexpr):
    i = tl.program_id(0) * B + tl.arange(0, B)
    m = i < n
    tl.atomic_add(o + tl.load(x + i, mask=m, other=0), 1, mask=m)


@triton.jit
def softmax(x, o, cols, B: tl.constexpr):
    r = tl.program_id(0)
    c = tl.arange(0, B)
    v = tl.load(x + r * cols + c, mask=c < cols, other=-float("inf")).to(tl.float32)
    e = tl.exp(v - tl.max(v, axis=0))
    tl.store(o + r * cols + c, (e / tl.sum(e, axis=0)).to(o.dtype.element_ty), mask=c < cols)


@triton.jit
def layer_norm(x, w, b, o, cols, eps, B: tl.constexpr):
    r = tl.program_id(0)
    c = tl.arange(0, B)
    m = c < cols
    v = tl.load(x + r * cols + c, mask=m, other=0.0).to(tl.float32)
    mean = tl.sum(v, axis=0) / cols
    d = tl.where(m, v - mean, 0.0)
    inv = 1.0 / tl.sqrt(tl.sum(d * d, axis=0) / cols + eps)
    y = d * inv * tl.load(w + c, mask=m) + tl.load(b + c, mask=m)
    tl.store(o + r * cols + c, y.to(o.dtype.element_ty), mask=m)


@triton.jit
def attention(q, k, v, o, n, scale, D: tl.constexpr, BM: tl.constexpr, BN: tl.constexpr):
    pm, h = tl.program_id(0), tl.program_id(1)
    base = h * n * D
    rm = pm * BM + tl.arange(0, BM)
    rd = tl.arange(0, D)
    qb = tl.load(q + base + rm[:, None] * D + rd[None, :], mask=rm[:, None] < n, other=0.0)
    mi = tl.full((BM,), -float("inf"), tl.float32)
    li = tl.zeros((BM,), tl.float32)
    acc = tl.zeros((BM, D), tl.float32)
    for s in range(0, n, BN):
        rn = s + tl.arange(0, BN)
        kb = tl.load(k + base + rn[None, :] * D + rd[:, None], mask=rn[None, :] < n, other=0.0)
        qk = tl.dot(qb, kb) * scale
        qk = tl.where((rn[None, :] <= rm[:, None]) & (rn[None, :] < n), qk, -float("inf"))
        mn = tl.maximum(mi, tl.max(qk, axis=1))
        p = tl.exp(qk - mn[:, None])
        a = tl.exp(mi - mn)
        li = li * a + tl.sum(p, axis=1)
        vb = tl.load(v + base + rn[:, None] * D + rd[None, :], mask=rn[:, None] < n, other=0.0)
        acc = acc * a[:, None] + tl.dot(p.to(vb.dtype), vb)
        mi = mn
    tl.store(o + base + rm[:, None] * D + rd[None, :], (acc / li[:, None]).to(o.dtype.element_ty),
             mask=rm[:, None] < n)


@triton.autotune(configs=[triton.Config({"BM": 64, "BN": 64, "BK": 64}, num_warps=4, num_stages=2),
                          triton.Config({"BM": 128, "BN": 64, "BK": 64}, num_warps=8, num_stages=2)], key=["M", "N", "K"])
@triton.jit
def block_matmul(a, b, c, M, N, K, BM: tl.constexpr, BN: tl.constexpr, BK: tl.constexpr):
    pm, pn = tl.program_id(0), tl.program_id(1)
    ap = tl.make_block_ptr(a, (M, K), (K, 1), (pm * BM, 0), (BM, BK), (1, 0))
    bp = tl.make_block_ptr(b, (K, N), (N, 1), (0, pn * BN), (BK, BN), (1, 0))
    acc = tl.zeros((BM, BN), tl.float32)
    for k in range(0, K, BK):
        acc += tl.dot(tl.load(ap, boundary_check=(0, 1)), tl.load(bp, boundary_check=(0, 1)))
        ap = tl.advance(ap, (0, BK))
        bp = tl.advance(bp, (BK, 0))
    cp = tl.make_block_ptr(c, (M, N), (N, 1), (pm * BM, pn * BN), (BM, BN), (1, 0))
    tl.store(cp, acc, boundary_check=(0, 1))


@triton.jit
def scaled_matmul(a, sa, b, sb, c, M: tl.constexpr, N: tl.constexpr, K: tl.constexpr, FA: tl.constexpr,
                  FB: tl.constexpr, PA: tl.constexpr, PB: tl.constexpr):
    rm, rn, rs = tl.arange(0, M), tl.arange(0, N), tl.arange(0, K // 32)
    x = tl.load(a + rm[:, None] * (K // PA) + tl.arange(0, K // PA)[None, :])
    y = tl.load(b + tl.arange(0, K // PB)[:, None] * N + rn[None, :])
    xs = tl.load(sa + rm[:, None] * (K // 32) + rs[None, :])
    ys = tl.load(sb + rn[:, None] * (K // 32) + rs[None, :])
    tl.store(c + rm[:, None] * N + rn[None, :], tl.dot_scaled(x, xs, FA, y, ys, FB))


torch.manual_seed(0)
dev = "cuda"

for dt in (torch.float32, torch.float16, torch.bfloat16):
    for n in (1, 513, 10007):
        x = torch.randn(n, device=dev).to(dt)
        o = torch.empty_like(x)
        unary[(triton.cdiv(n, 512),)](x, o, n, B=512)
        v = x.float()
        want = torch.exp(v) * torch.sin(v) + v.abs().sqrt() - torch.log(v.abs() + 1) + torch.sigmoid(v)
        want = torch.where(v > 0, want, torch.tanh(v) + torch.erf(v))
        tol = 1e-4 if dt == torch.float32 else 5e-2
        check(f"unary {dt} n={n}", o, want, tol, tol)

x = torch.randn(300, 1000, device=dev)
o = torch.empty(600, device=dev)
row_sum[(300,)](x, o, 1000, B=1024)
check("sum and max", o, torch.cat([x.sum(1), x.amax(1)]), 1e-3, 1e-4)

x = torch.randn(256, device=dev)
o = torch.empty_like(x)
scan[(1,)](x, o, B=256)
check("cumsum", o, x.cumsum(0), 1e-4, 1e-4)

for dt, tol in ((torch.float32, 2e-2), (torch.float16, 1e-2), (torch.bfloat16, 5e-2)):
    for M, N, K, BM, BN, BK, warps, stages in ((256, 192, 320, 64, 64, 32, 4, 2), (129, 67, 100, 32, 32, 16, 2, 1),
                                               (512, 512, 512, 128, 128, 64, 8, 2)):
        a = torch.randn(M, K, device=dev).to(dt)
        b = torch.randn(K, N, device=dev).to(dt)
        c = torch.empty(M, N, device=dev, dtype=dt)
        matmul[(triton.cdiv(M, BM), triton.cdiv(N, BN))](a, b, c, M, N, K, a.stride(0), a.stride(1), b.stride(0),
                                                         b.stride(1), c.stride(0), c.stride(1), BM=BM, BN=BN, BK=BK,
                                                         num_warps=warps, num_stages=stages)
        want = a.float() @ b.float()
        check(f"dot {dt} {M}x{N}x{K} {BM}x{BN}x{BK} w{warps} s{stages}", c, want, tol * K ** 0.5, tol)

a = torch.randn(64, 48, device=dev).t().contiguous().t()
b = torch.randn(48, 80, device=dev)
c = torch.empty(64, 80, device=dev)
matmul[(2, 2)](a, b, c, 64, 80, 48, a.stride(0), a.stride(1), b.stride(0), b.stride(1), c.stride(0), c.stride(1),
               BM=32, BN=64, BK=16)
check("dot transposed A", c, a @ b, 5e-2, 1e-2)

for dt in (torch.float16, torch.float8_e4m3fn, torch.float8_e5m2):
    M, N, K = 384, 256, 512
    a, b = torch.randn(M, K, device=dev).to(dt), torch.randn(K, N, device=dev).to(dt)
    c = torch.empty(M, N, device=dev)
    block_matmul[lambda m: (triton.cdiv(M, m["BM"]), triton.cdiv(N, m["BN"]))](a, b, c, M, N, K)
    want = a.float() @ b.float()
    check(f"block pointer dot, autotuned {dt}", c, want, 1e-2 * want.abs().max().item(), 0)

# E2M1 values by code; MX scales are E8M0, one per 32 elements of k, each block its own.
e2m1 = torch.tensor([0, 0.5, 1, 1.5, 2, 3, 4, 6, -0.0, -0.5, -1, -1.5, -2, -3, -4, -6], device=dev)
for M, N, K in ((64, 64, 128), (16, 16, 256)):
    sa = torch.randint(122, 132, (M, K // 32), device=dev, dtype=torch.uint8)
    sb = torch.randint(122, 132, (N, K // 32), device=dev, dtype=torch.uint8)
    for fmt in ("e4m3", "e5m2", "e2m1"):
        if fmt == "e2m1":
            a = torch.randint(0, 256, (M, K // 2), device=dev, dtype=torch.uint8)
            b = torch.randint(0, 256, (K // 2, N), device=dev, dtype=torch.uint8)
            af = torch.stack([e2m1[(a & 15).long()], e2m1[(a >> 4).long()]], 2).reshape(M, K)
            bf = torch.stack([e2m1[(b & 15).long()], e2m1[(b >> 4).long()]], 1).reshape(K, N)
            pack = 2
        else:
            dt = torch.float8_e4m3fn if fmt == "e4m3" else torch.float8_e5m2
            a, b = torch.randn(M, K, device=dev).to(dt), torch.randn(K, N, device=dev).to(dt)
            af, bf, pack = a.float(), b.float(), 1
        c = torch.empty(M, N, device=dev)
        scaled_matmul[(1,)](a, sa, b, sb, c, M, N, K, fmt, fmt, pack, pack)
        want = (af * torch.pow(2.0, sa.float() - 127).repeat_interleave(32, 1)) @ \
            (bf * torch.pow(2.0, sb.float() - 127).t().repeat_interleave(32, 0))
        check(f"dot_scaled {fmt} {M}x{N}x{K}", c, want, 1e-5 * want.abs().max().item(), 1e-5)

x = torch.randint(0, 64, (100003,), device=dev, dtype=torch.int32)
o = torch.zeros(64, device=dev, dtype=torch.int32)
histogram[(triton.cdiv(x.numel(), 1024),)](x, o, x.numel(), B=1024)
check("atomic histogram", o, torch.bincount(x.long(), minlength=64), 0, 0)

for dt in (torch.float32, torch.float16):
    x = torch.randn(123, 781, device=dev).to(dt)
    o = torch.empty_like(x)
    softmax[(123,)](x, o, 781, B=1024)
    check(f"softmax {dt}", o, torch.softmax(x.float(), 1), 1e-3, 1e-2)

x = torch.randn(64, 1000, device=dev)
w = torch.randn(1000, device=dev)
b = torch.randn(1000, device=dev)
o = torch.empty_like(x)
layer_norm[(64,)](x, w, b, o, 1000, 1e-5, B=1024)
check("layer norm", o, torch.nn.functional.layer_norm(x, (1000,), w, b, 1e-5), 1e-3, 1e-3)

for dt in (torch.float16, torch.bfloat16):
    H, n, D = 4, 300, 64
    q, k, v = (torch.randn(H, n, D, device=dev).to(dt) for _ in range(3))
    o = torch.empty_like(q)
    attention[(triton.cdiv(n, 64), H)](q, k, v, o, n, D ** -0.5, D=D, BM=64, BN=32)
    want = torch.nn.functional.scaled_dot_product_attention(q.float(), k.float(), v.float(), is_causal=True)
    check(f"flash attention {dt}", o, want, 2e-2, 2e-2)

if failed:
    print("failed:", failed)
    sys.exit(1)
print("triton ops ok")
