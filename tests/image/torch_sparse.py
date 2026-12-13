"""torch.sparse on zlocm's hipSPARSE against the same operations on dense CPU tensors: CSR, COO and BSR
products with dense matrices and vectors, batched COO products, addmm, hspmm, sparse-sparse products and sums,
triangular solves (CSR and BSR), sampled_addmm and layout conversions, in fp32, fp64, complex64 and complex128.
Also checks rocSPARSE 7.2.4's refusal of CSR products with fp32 computation and fp16 or bf16 output.
Prints one line per check and exits 1 if any fails."""

import sys
import warnings

import torch

warnings.filterwarnings("ignore")
dev = "cuda"
torch.manual_seed(0)
results = []


def check(name, got, want, tol):
    try:
        g = got()
        if g.layout != torch.strided:
            g = g.to_dense()
        err = (g.cpu() - want).abs().max().item()
        results.append((name, err <= tol, f"max error {err:.3g}"))
    except Exception as e:  # a failing call is a failed check
        results.append((name, False, repr(e)[:300]))


def sparse(m, n, dt, p=0.5):
    a = torch.randn(m, n, dtype=dt)
    a[torch.rand(m, n) < p] = 0
    return a


for dt in [torch.float32, torch.float64, torch.complex64, torch.complex128]:
    tol = 1e-4 if dt in (torch.float32, torch.complex64) else 1e-10
    a, b, x = sparse(7, 6, dt), torch.randn(6, 5, dtype=dt), torch.randn(6, dtype=dt)
    ad, bd, xd = a.to(dev), b.to(dev), x.to(dev)
    check(f"{dt} csr @ dense", lambda: ad.to_sparse_csr() @ bd, a @ b, tol)
    check(f"{dt} csr @ vector", lambda: ad.to_sparse_csr() @ xd, a @ x, tol)
    check(f"{dt} coo @ dense", lambda: torch.sparse.mm(ad.to_sparse(), bd), a @ b, tol)
    c = torch.ones(7, 5, dtype=dt)
    check(f"{dt} addmm", lambda: torch.addmm(c.to(dev), ad.to_sparse_csr(), bd, beta=0.5, alpha=2), 0.5 * c + 2 * (a @ b), tol)
    a2 = sparse(6, 6, dt)
    check(f"{dt} csr @ csr", lambda: ad.to_sparse_csr() @ a2.to(dev).to_sparse_csr(), a @ a2, tol)
    check(f"{dt} coo @ coo", lambda: torch.sparse.mm(ad.to_sparse(), a2.to(dev).to_sparse()), a @ a2, tol)
    a3 = sparse(7, 6, dt)
    check(f"{dt} csr + csr", lambda: ad.to_sparse_csr() + a3.to(dev).to_sparse_csr(), a + a3, tol)
    check(f"{dt} csr + 3 csr", lambda: torch.add(ad.to_sparse_csr(), a3.to(dev).to_sparse_csr(), alpha=3), a + 3 * a3, tol)
    # BSR with 2 x 2 blocks, two of them zero.
    ab = torch.randn(8, 6, dtype=dt)
    ab[0:2, 2:4] = 0
    ab[4:6, 0:2] = 0
    bb = torch.randn(6, 3, dtype=dt)
    check(f"{dt} bsr @ dense", lambda: ab.to(dev).to_sparse_bsr((2, 2)) @ bb.to(dev), ab @ bb, tol)
    check(f"{dt} bsr @ vector", lambda: ab.to(dev).to_sparse_bsr((2, 2)) @ bb[:, 0].to(dev), ab @ bb[:, 0], tol)
    # Triangular solves: lower and upper, unit diagonal or not, transposed or not; one and three right-hand sides.
    n = 6
    low = torch.tril(sparse(n, n, dt)) + 3 * torch.eye(n, dtype=dt)
    rhs = torch.randn(n, 3, dtype=dt)
    for upper in (False, True):
        t = low.T.contiguous() if upper else low
        for unit in (False, True):
            for trans in (False, True):
                tm = t.clone()
                if unit:
                    tm.fill_diagonal_(1)
                m = tm.T if trans else tm
                want = torch.linalg.solve_triangular(m, rhs, upper=upper != trans, unitriangular=unit)
                for layout, conv in (("csr", lambda u: u.to_sparse_csr()), ("bsr", lambda u: u.to_sparse_bsr((2, 2)))):
                    check(
                        f"{dt} {layout} triangular_solve upper={upper} unit={unit} transpose={trans}",
                        lambda: torch.triangular_solve(
                            rhs.to(dev), conv(t.to(dev)), upper=upper, transpose=trans, unitriangular=unit
                        ).solution,
                        want,
                        tol * 10,
                    )
        for layout, conv in (("csr", lambda u: u.to_sparse_csr()), ("bsr", lambda u: u.to_sparse_bsr((2, 2)))):
            check(
                f"{dt} {layout} triangular_solve vector upper={upper}",
                lambda: torch.triangular_solve(rhs[:, :1].to(dev), conv(t.to(dev)), upper=upper).solution,
                torch.linalg.solve_triangular(t, rhs[:, :1], upper=upper),
                tol * 10,
            )
    mask_src, p, q = sparse(5, 4, dt), torch.randn(5, 3, dtype=dt), torch.randn(3, 4, dtype=dt)
    want = (0.5 * mask_src + 2 * (p @ q)) * (mask_src != 0)
    check(
        f"{dt} sampled_addmm",
        lambda: torch.sparse.sampled_addmm(mask_src.to(dev).to_sparse_csr(), p.to(dev), q.to(dev), beta=0.5, alpha=2),
        want,
        tol,
    )
    check(f"{dt} dense -> csr -> dense", lambda: ad.to_sparse_csr().to_dense(), a, 0)
    check(f"{dt} csr -> coo", lambda: ad.to_sparse_csr().to_sparse_coo(), a, 0)
    check(f"{dt} coo -> csr", lambda: ad.to_sparse().to_sparse_csr(), a, 0)
    check(f"{dt} csr -> csc", lambda: ad.to_sparse_csr().to_sparse_csc(), a, 0)
    idx, val = torch.tensor([[1, 0, 1], [2, 1, 2]]), torch.ones(3, dtype=dt)
    check(f"{dt} coo coalesce", lambda: torch.sparse_coo_tensor(idx, val, (3, 3)).to(dev).coalesce(),
          torch.sparse_coo_tensor(idx, val, (3, 3)).to_dense(), 0)

# Batched COO (a 3-D sparse tensor) by dense, COO addmm and hspmm.
a3d, b3d = torch.stack([sparse(5, 4, torch.float32), sparse(5, 4, torch.float32)]), torch.randn(2, 4, 3)
check("float32 coo bmm", lambda: torch.bmm(a3d.to(dev).to_sparse(), b3d.to(dev)), a3d @ b3d, 1e-4)
a, b = sparse(6, 5, torch.float32), torch.randn(5, 3)
check("float32 coo addmm", lambda: torch.addmm(torch.ones(6, 3, device=dev), a.to(dev).to_sparse(), b.to(dev)), 1 + a @ b, 1e-4)
check("float32 hspmm", lambda: torch.hspmm(a.to(dev).to_sparse(), b.to(dev)), a @ b, 1e-4)

# PyTorch asks for fp32 computation with C in the input type. rocsparse_spmm.cpp returns
# rocsparse_status_not_implemented when the compute type and C's type differ.
for dt in [torch.float16, torch.bfloat16]:
    a = sparse(16, 16, dt).to(dev).to_sparse_csr()
    b = torch.randn(16, 8, dtype=dt, device=dev)
    name = f"{dt} csr @ dense with fp32 computation"
    try:
        a @ b
    except RuntimeError as e:
        message = str(e)
        refused = "function is not implemented" in message and "hipsparseSpMM_bufferSize" in message
        results.append((name, refused, "rocSPARSE refuses the output type" if refused else message[:300]))
    else:
        results.append((name, False, "expected rocSPARSE to refuse the output type"))

failed = [r for r in results if not r[1]]
for name, ok, info in results:
    print("ok  " if ok else "FAIL", name, info)
print(f"{len(results)} checks, {len(failed)} failed")
sys.exit(1 if failed else 0)
