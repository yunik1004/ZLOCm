"""torch operations on zlocm's translated kernels, hipBLASLt (matmuls) and hipBLAS (float64 and complex
products, linear algebra), each compared with the same operation on the CPU. Convolutions run MIOpen's kernels
(its hand-written Winograd ones among them, and rocBLAS's Tensile GEMMs), attention AOTriton's.
usage: cargo zlocm-run IMAGE python /zlocm/tests/image/torch_ops.py [NAME...]; exits 1 on a mismatch."""
import sys
import torch
def cmp(name, g, c, rtol=1e-4):
    g = g.cpu()
    ok = torch.allclose(g.to(c.dtype), c, rtol=rtol, atol=rtol / 10, equal_nan=True) if c.is_floating_point() or c.is_complex() else torch.equal(g, c)
    print(f'{name:12s} {"ok" if ok else "MISMATCH"}', flush=True)
    return ok
torch.manual_seed(0)
a = torch.randn(1000, 37); g = a.cuda()
i = torch.randint(0, 1000, (500,))
x = torch.randn(1000); gx = x.cuda()
m = torch.randn(37, 21); gm = m.cuda()
bias = torch.randn(21); gbias = bias.cuda()
b3 = torch.randn(4, 50, 37); gb3 = b3.cuda()
d = a[:40].double(); gd = d.cuda(); dm = m.double(); gdm = dm.cuda()
z = torch.randn(10, 8, dtype=torch.complex64); w = torch.randn(8, 6, dtype=torch.complex64)
tri = torch.randn(4, 6, 6).tril() + 6 * torch.eye(6); rhs = torch.randn(4, 6, 3)
img = torch.randn(8, 16, 32, 32); flt = torch.randn(32, 16, 3, 3)
qkv = torch.randn(4, 8, 128, 64)
F = torch.nn.functional
sq = a[:16, :16]
# bf16 attention, against the CPU's bf16 attention: both round alike, so they agree to bf16's precision.
sdpa_bf16 = lambda d: F.scaled_dot_product_attention(*[qkv.to(d).bfloat16()] * 3).float()
tests = {
 'sort': lambda: (g.sort(1).values, a.sort(1).values),
 'argmax': lambda: (g.argmax(1), a.argmax(1)),
 'topk': lambda: (g.topk(5, 1).values, a.topk(5, 1).values),
 'topk 1d': lambda: (gx.topk(5).values, x.topk(5).values),
 'index': lambda: (g[i.cuda()], a[i]),
 'layernorm': lambda: (torch.nn.functional.layer_norm(g, (37,)), torch.nn.functional.layer_norm(a, (37,))),
 'softmax': lambda: (g.softmax(1), a.softmax(1)),
 'unique': lambda: (torch.unique(i.cuda()), torch.unique(i)),
 'sort 1d': lambda: (gx.sort().values, x.sort().values),
 'sort 100k': lambda: (torch.arange(100000, 0, -1, device='cuda').sort().values, torch.arange(1, 100001)),
 'randperm': lambda: (torch.randperm(5000, device='cuda').sort().values, torch.arange(5000)),
 'cumsum': lambda: (gx.cumsum(0), x.cumsum(0)),
 # Mixed dtypes: kernels calling torch's dtype-casting functions, compiled apart and linked (nvPTXCompiler).
 'hypot mixed': lambda: (torch.hypot(gx, gx.bfloat16()), torch.hypot(x, x.bfloat16())),
 'bf16 add': lambda: ((g.bfloat16() + g).float(), (a.bfloat16() + a).float()),
 'index_add': lambda: (torch.zeros(10, device='cuda').index_add_(0, i[:50].cuda() % 10, g[:50, 0]), torch.zeros(10).index_add_(0, i[:50] % 10, a[:50, 0])),
 'scatter_add': lambda: (torch.zeros(10, device='cuda').scatter_add_(0, i.cuda() % 10, gx[:500]), torch.zeros(10).scatter_add_(0, i % 10, x[:500])),
 'embedding': lambda: (torch.nn.functional.embedding(i.cuda() % 37, g[:37]), torch.nn.functional.embedding(i % 37, a[:37])),
 'pow/log': lambda: ((g.abs() + 1).log().pow(1.5), (a.abs() + 1).log().pow(1.5)),
 'f16 math': lambda: ((g.half() * 2 + 1).float(), (a.half() * 2 + 1).float()),
 'nonzero': lambda: ((g > 1).nonzero(), (a > 1).nonzero()),
 'mask_sel': lambda: (g[g > 0], a[a > 0]),
 'max dim': lambda: (g.max(1).values, a.max(1).values),
 'norm': lambda: (g.norm(dim=1), a.norm(dim=1)),
 'std': lambda: (g.std(1), a.std(1)),
 'cat': lambda: (torch.cat([g, g], 1), torch.cat([a, a], 1)),
 'mm': lambda: (g @ gm, a @ m),
 'mm t': lambda: (gm.t() @ g.t(), m.t() @ a.t()),
 'mm strides': lambda: (g[::17, ::2] @ gm[::2, ::3], a[::17, ::2] @ m[::2, ::3]),
 'addmm': lambda: (torch.addmm(gbias, g, gm), torch.addmm(bias, a, m)),
 'linear': lambda: (torch.nn.functional.linear(g, gm.t(), gbias), torch.nn.functional.linear(a, m.t(), bias)),
 'bmm': lambda: (torch.bmm(gb3, gm.expand(4, 37, 21)), torch.bmm(b3, m.expand(4, 37, 21))),
 # Products of bf16 / f16 inputs accumulated in float: compared at the inputs' precision.
 'bf16 mm': lambda: ((g.bfloat16() @ gm.bfloat16()).float(), (a.bfloat16().float() @ m.bfloat16().float()), 1e-2),
 'f16 mm': lambda: ((g.half() @ gm.half()).float(), (a.half().float() @ m.half().float()), 2e-3),
 'f64 mm': lambda: (gd @ gdm, d @ dm),
 'f64 bmm': lambda: (torch.bmm(gd.view(4, 10, 37), gdm.expand(4, 37, 21)), torch.bmm(d.view(4, 10, 37), dm.expand(4, 37, 21))),
 'c64 mm': lambda: (z.cuda() @ w.cuda(), z @ w),
 'mv': lambda: (g @ gm[:, 0], a @ m[:, 0]),
 'dot': lambda: (gx.dot(gx), x.dot(x)),
 'tri solve': lambda: (torch.linalg.solve_triangular(tri.cuda(), rhs.cuda(), upper=False), torch.linalg.solve_triangular(tri, rhs, upper=False)),
 'solve': lambda: (torch.linalg.solve(tri.mT.cuda() + tri.cuda(), rhs.cuda()), torch.linalg.solve(tri.mT + tri, rhs)),
 'conv2d': lambda: (F.conv2d(img.cuda(), flt.cuda(), padding=1), F.conv2d(img, flt, padding=1), 1e-3),
 'conv1d': lambda: (F.conv1d(img[:, :, 0].cuda(), flt[:, :, 0].cuda()), F.conv1d(img[:, :, 0], flt[:, :, 0]), 1e-3),
 'conv_t2d': lambda: (F.conv_transpose2d(img.cuda(), flt.transpose(0, 1).cuda()), F.conv_transpose2d(img, flt.transpose(0, 1)), 1e-3),
 'sdpa': lambda: (F.scaled_dot_product_attention(*[qkv.cuda()] * 3), F.scaled_dot_product_attention(*[qkv] * 3), 1e-3),
 'sdpa causal': lambda: (F.scaled_dot_product_attention(*[qkv.cuda()] * 3, is_causal=True), F.scaled_dot_product_attention(*[qkv] * 3, is_causal=True), 1e-3),
 'sdpa bf16': lambda: (sdpa_bf16('cuda'), sdpa_bf16('cpu'), 3e-2),
 'svd': lambda: (torch.linalg.svdvals(sq.cuda()), torch.linalg.svdvals(sq), 1e-3),
 'eigh': lambda: (torch.linalg.eigvalsh(sq.cuda() @ sq.t().cuda()), torch.linalg.eigvalsh(sq @ sq.t()), 1e-3),
 'qr': lambda: (torch.linalg.qr(sq.cuda())[1].abs(), torch.linalg.qr(sq)[1].abs(), 1e-3),
 'cholesky': lambda: (torch.linalg.cholesky(sq.cuda() @ sq.t().cuda() + torch.eye(16, device='cuda')), torch.linalg.cholesky(sq @ sq.t() + torch.eye(16)), 1e-3),
 'inv': lambda: (torch.linalg.inv(sq.cuda() + 10 * torch.eye(16, device='cuda')), torch.linalg.inv(sq + 10 * torch.eye(16)), 1e-3),
 'interpolate': lambda: (F.interpolate(img.cuda(), scale_factor=2, mode='bilinear'), F.interpolate(img, scale_factor=2, mode='bilinear')),
}
sel = sys.argv[1:] or list(tests)
failed = 0
for k in sel:
    try:
        failed += not cmp(k, *tests[k]())
    except Exception as e:
        print(f'{k:12s} ERROR {str(e).splitlines()[0][:150]}', flush=True)
        failed += 1
        break  # a failed kernel may leave the device unusable
sys.exit(1 if failed else 0)
