"""aiter's gfx950 kernels under zlocm, against the CPU in float64: its hand-written assembly (.co) for MoE top-k
softmax, the bf16 GEMM (f32 out: bf16 out adds split-K partials in bf16), the MXFP4 GEMM (one of whose kernels
has more LDS than a CUDA block, so in global memory) and paged attention (rows past the query heads read 0 by
buffer range checks), and its HIP skinny FP8 GEMM, whose MFMAs read lanes past the end of K (MFMA ignores
exec). Prints one line a case; exits 1 when any is wrong."""

import sys

import torch

import aiter
from aiter import dtypes
from aiter.ops.shuffle import shuffle_weight
from aiter.utility import fp4_utils

torch.manual_seed(0)
failed = 0


def report(name, ok, detail):
    global failed
    failed += not ok
    print(f"{'ok  ' if ok else 'FAIL'} {name}: {detail}", flush=True)


def topk_softmax(tokens, experts, k):
    g = torch.randn(tokens, experts, dtype=torch.float32, device="cuda")
    w = torch.empty(tokens, k, dtype=torch.float32, device="cuda")
    ids = torch.empty(tokens, k, dtype=torch.int32, device="cuda")
    aiter.topk_softmax_asm(w, ids, torch.empty_like(ids), g, True)
    p = g.cpu().double().softmax(-1)
    picked = p.gather(1, ids.cpu().long())
    best = p.topk(k, -1).values
    # The k largest (as a set: ties may pick either), renormalized.
    same = torch.allclose(picked.sort(-1).values, best.sort(-1).values, atol=1e-6)
    err = (w.cpu().double() - picked / picked.sum(-1, keepdim=True)).abs().max().item()
    report(f"topk_softmax_asm {tokens}x{experts} top {k}", same and err < 1e-5, f"weights max err {err:.1e}")


def gemm_a16w16(m, n, k):
    x = torch.randn(m, k, dtype=torch.bfloat16, device="cuda")
    w = torch.randn(n, k, dtype=torch.bfloat16, device="cuda")
    out = torch.empty(m, n, dtype=torch.float32, device="cuda")
    aiter.gemm_a16w16_asm(x, w, out, None, None, None, False)
    ref = x.cpu().double() @ w.cpu().double().T
    err = ((out.cpu().double() - ref).abs() / (1 + ref.abs())).max().item()
    report(f"gemm_a16w16_asm {m}x{n}x{k}", err < 1e-4, f"max err {err:.1e}")


def gemm_a4w4(m, n, k):
    quant = aiter.get_triton_quant(aiter.QuantType.per_1x32)
    x = torch.randn(m, k, dtype=torch.bfloat16, device="cuda")
    w = torch.randn(n, k, dtype=torch.bfloat16, device="cuda")
    _, xs = quant(x, shuffle=False)
    _, ws = quant(w, shuffle=False)
    xq, xss = quant(x, shuffle=True)
    wq, wss = quant(w, shuffle=True)
    out = aiter.gemm_a4w4(xq, shuffle_weight(wq, layout=(16, 16)), xss, wss, bpreshuffle=True)

    def value(q, s, rows):
        scale = fp4_utils.e8m0_to_f32(s.view(torch.uint8)[:rows].repeat_interleave(32, dim=1))
        return (fp4_utils.mxfp4_to_f32(q) * scale).cpu().double()

    ref = value(xq, xs, m) @ value(wq, ws, n).T
    err = ((out[:m, :n].cpu().double() - ref).abs() / (1 + ref.abs())).max().item()
    report(f"gemm_a4w4 (f4gemm asm) {m}x{n}x{k}", err < 1e-2, f"max err {err:.1e}")


def skinny_fp8(n, m, k):
    x = torch.randn(n, k, dtype=torch.bfloat16, device="cuda")
    w = torch.randn(m, k, dtype=torch.bfloat16, device="cuda")
    xq, xs = aiter.per_tensor_quant(x, quant_dtype=dtypes.fp8)
    wq, wscale = aiter.per_tensor_quant(w, quant_dtype=dtypes.fp8)
    out = torch.empty(n, m, dtype=torch.bfloat16, device="cuda")
    aiter.wvSplitKQ(wq, xq, out, wscale, xs, 80)
    ref = (xq.cpu().double() * xs.item()) @ (wq.cpu().double() * wscale.item()).T
    err = ((out.cpu().double() - ref).abs() / (1 + ref.abs())).max().item()
    report(f"wvSplitKQ (skinny fp8) {n}x{m}x{k}", err < 1e-2, f"max err {err:.1e}")


def paged_attention(seqs, ctx, heads, kv_heads, d=128, bs=16):
    per_seq = (ctx + bs - 1) // bs
    blocks = per_seq * seqs
    q = torch.empty(seqs, heads, d, dtype=torch.bfloat16, device="cuda").uniform_(-1, 1)
    k = torch.empty(blocks, kv_heads, d // 8, bs, 8, dtype=torch.bfloat16, device="cuda").uniform_(-1, 1)
    v = torch.empty(blocks, kv_heads, d, bs, dtype=torch.bfloat16, device="cuda").uniform_(-1, 1)
    table = torch.randint(0, blocks, (seqs, per_seq), dtype=torch.int32, device="cuda")
    lens = torch.full((seqs,), ctx, dtype=torch.int32, device="cuda")
    # V as the kernel reads it: [blocks, kv heads, block / 8, d, 8].
    vs = v.view(blocks, kv_heads, d, bs // 8, 8).permute(0, 1, 3, 2, 4).contiguous()
    out = aiter.pa_fwd_asm(q, k, vs, table, lens, table.stride(0), high_precision=0).cpu().double()
    kc = k.cpu().double().permute(0, 1, 3, 2, 4).reshape(blocks, kv_heads, bs, d)
    vc = v.cpu().double().permute(0, 1, 3, 2)
    err = 0.0
    for s in range(seqs):
        ks = torch.cat([kc[b] for b in table[s].tolist()], 1)[:, :ctx]
        vv = torch.cat([vc[b] for b in table[s].tolist()], 1)[:, :ctx]
        for h in range(heads):
            g = h // (heads // kv_heads)
            p = (q[s, h].cpu().double() @ ks[g].T / d**0.5).softmax(-1)
            err = max(err, (out[s, h] - p @ vv[g]).abs().max().item())
    report(f"pa_fwd_asm {seqs} seqs x {ctx} tokens, {heads}:{kv_heads} heads", err < 1e-2, f"max err {err:.1e}")


topk_softmax(64, 128, 8)
topk_softmax(33, 256, 6)
gemm_a16w16(32, 256, 512)
gemm_a16w16(64, 256, 5120)
gemm_a4w4(32, 256, 512)
gemm_a4w4(256, 512, 1024)
# One wave's K in whole steps of 2048 (wvSplitKQ_hf_ reuses a lane's last chunk past K otherwise, on MI355X too),
# M not a multiple of the tile (the general kernel), and the small kernel.
skinny_fp8(2, 57, 1952)
skinny_fp8(1, 33, 4096)
skinny_fp8(1, 64, 1024)
# Fewer query heads per KV head than the kernel's 8: the rest read past Q through raw buffers of stride 4, whose
# range check is by offset.
paged_attention(32, 26, 4, 1)
paged_attention(4, 300, 16, 2)
sys.exit(1 if failed else 0)
