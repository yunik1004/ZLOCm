"""torch.compile under zlocm: Inductor's generated Triton kernels (fused pointwise, reductions, softmax), its
backward, and max-autotune's Triton matmul templates, each checked against eager mode."""

import sys

import torch
import torch.nn as nn

failed = []


def check(name, got, want, tol):
    err = (got.float() - want.float()).abs().max().item()
    print(name, "ok" if err <= tol else f"FAILED (max error {err})")
    if err > tol:
        failed.append(name)


torch.manual_seed(0)
m = nn.Sequential(nn.Linear(256, 512), nn.GELU(), nn.LayerNorm(512), nn.Linear(512, 128)).cuda()
x = torch.randn(64, 256, device="cuda", requires_grad=True)
want = m(x)
compiled = torch.compile(m)
check("compiled module", compiled(x), want, 1e-4)
compiled(x).sum().backward()
g = x.grad.clone()
x.grad = None
m(x).sum().backward()
check("compiled backward", g, x.grad, 1e-4)


def f(a, b):
    return torch.softmax(a @ b.t() / 8, -1).sum(0) + torch.sin(a).mean()


a = torch.randn(128, 64, device="cuda", dtype=torch.bfloat16)
b = torch.randn(96, 64, device="cuda", dtype=torch.bfloat16)
check("compiled function bf16", torch.compile(f)(a, b), f(a, b), 3e-2)

dynamic = torch.compile(f, dynamic=True)
for rows in (17, 65):
    view = a[:rows]
    check(f"dynamic bf16 rows={rows}", dynamic(view, b), f(view, b), 3e-2)

autotuned = torch.compile(m, mode="max-autotune-no-cudagraphs")
check("max-autotune", autotuned(x), want, 1e-4)

if failed:
    print("failed:", failed)
    sys.exit(1)
print("torch compile ok")
