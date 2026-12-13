"""torch.linalg on hipSOLVER (zlocm's libhipsolver, AMD's on zlocm's rocSOLVER), each result checked against the
CPU's or by what it must satisfy, for float32, float64, complex64 and complex128, single and batched (a batch of 40 too): LU (lu_factor,
lu_solve, solve, inv), Cholesky (cholesky, cholesky_solve, cholesky_inverse), QR (qr, geqrf, householder_product,
ormqr), SVD (svd and its drivers, svdvals), eigh / eigvalsh and ldl_factor, small and larger matrices.
usage: cargo zlocm-run IMAGE python /zlocm/tests/image/torch_linalg.py; exits 1 on a mismatch.
ZLOCM_LOG=trace shows the hipsolverDn calls."""
import sys
import torch
torch.backends.cuda.preferred_linalg_library("cusolver")  # hipSOLVER, not MAGMA, wherever torch can choose
d = torch.device("cuda")
fails = []
def check(name, got, want, tol):
    err = (got.cpu() - want).abs().max().item() / max(1.0, want.abs().max().item())
    ok = err <= tol
    print(f"{'ok  ' if ok else 'FAIL'} {name}: {err:.2e}", flush=True)
    if not ok:
        fails.append(name)

torch.manual_seed(0)
for dt in [torch.float32, torch.float64, torch.complex64, torch.complex128]:
    tol = 1e-3 if dt in (torch.float32, torch.complex64) else 1e-9
    t = str(dt).split(".")[1]
    for batch in [(), (3,), (40,)]:
        b = "x".join(map(str, batch)) or "1"
        n = 6 if batch != (40,) else 5
        a = torch.randn(*batch, n, n, dtype=dt)
        spd = a @ a.mH + n * torch.eye(n, dtype=dt)
        rhs = torch.randn(*batch, n, 2, dtype=dt)
        ag, spdg, rhsg = a.to(d), spd.to(d), rhs.to(d)
        # lu / lu_solve / solve / inv
        LU, piv = torch.linalg.lu_factor(ag)
        P, L, U = torch.lu_unpack(LU, piv)
        check(f"{t} {b} lu", P @ L @ U, a, tol)
        check(f"{t} {b} lu_solve", a @ torch.linalg.lu_solve(LU, piv, rhsg).cpu(), rhs, tol * 10)
        check(f"{t} {b} solve", a @ torch.linalg.solve(ag, rhsg).cpu(), rhs, tol * 10)
        check(f"{t} {b} inv", torch.linalg.inv(ag), torch.linalg.inv(a), tol * 10)
        # cholesky / cholesky_solve / cholesky_inverse
        for upper in [False, True]:
            C = torch.linalg.cholesky(spdg, upper=upper)
            check(f"{t} {b} cholesky upper {upper}", C, torch.linalg.cholesky(spd, upper=upper), tol)
            x = torch.cholesky_solve(rhsg, C, upper=upper).cpu()
            check(f"{t} {b} cholesky_solve upper {upper}", spd @ x, rhs, tol * 10)
        got = torch.cholesky_inverse(torch.linalg.cholesky(spdg))
        check(f"{t} {b} cholesky_inverse", got, torch.linalg.inv(spd), tol * 10)
        # qr / householder_product / ormqr
        for m_, n_ in [(n + 2, n), (n, n + 2)]:
            x = torch.randn(*batch, m_, n_, dtype=dt)
            for mode in ["reduced", "complete"]:
                Q, R = torch.linalg.qr(x.to(d), mode=mode)
                check(f"{t} {b} qr {m_}x{n_} {mode}", Q @ R, x, tol)
            geq, tau = torch.geqrf(x.to(d))
            if m_ >= n_:
                want = torch.linalg.householder_product(*torch.geqrf(x))
                check(f"{t} {b} householder_product {m_}x{n_}", torch.linalg.householder_product(geq, tau), want, tol * 10)
            cm = torch.randn(*batch, m_, 3, dtype=dt)
            for transpose in [False, True]:
                got = torch.ormqr(geq, tau, cm.to(d), left=True, transpose=transpose)
                want = torch.ormqr(*torch.geqrf(x), cm, left=True, transpose=transpose)
                check(f"{t} {b} ormqr {m_}x{n_} transpose {transpose}", got, want, tol * 10)
        # svd
        for m_, n_ in [(n + 2, n), (n, n + 3)]:
            x = torch.randn(*batch, m_, n_, dtype=dt)
            for full in [False, True]:
                U, S, Vh = torch.linalg.svd(x.to(d), full_matrices=full)
                k = min(m_, n_)
                product = (U[..., :, :k] * S[..., None, :].to(dt)) @ Vh[..., :k, :]
                check(f"{t} {b} svd {m_}x{n_} full {full}", product, x, tol * 10)
                check(f"{t} {b} svd S {m_}x{n_}", S, torch.linalg.svdvals(x), tol)
            check(f"{t} {b} svdvals {m_}x{n_}", torch.linalg.svdvals(x.to(d)), torch.linalg.svdvals(x), tol)
        # eigh / eigvalsh
        h = (a + a.mH) / 2
        for uplo in ["L", "U"]:
            w, v = torch.linalg.eigh(h.to(d), UPLO=uplo)
            check(f"{t} {b} eigh {uplo}", (v * w[..., None, :].to(dt)) @ v.mH, h, tol * 10)
            check(f"{t} {b} eigvalsh {uplo}", torch.linalg.eigvalsh(h.to(d), UPLO=uplo), torch.linalg.eigvalsh(h), tol)
        # ldl_factor / ldl_solve
        sym = (a + a.mT) / 2
        LD, pivots = torch.linalg.ldl_factor(sym.to(d))
        LD0, pivots0 = torch.linalg.ldl_factor(sym)
        check(f"{t} {b} ldl_factor", LD, LD0, tol * 10)
        check(f"{t} {b} ldl_factor pivots", pivots, pivots0, 0)

# Larger matrices: getrs, gesvdj, syevd beyond the small-matrix paths.
torch.manual_seed(1)
for dt in [torch.float32, torch.float64, torch.complex64, torch.complex128]:
    tol = 1e-3 if dt in (torch.float32, torch.complex64) else 1e-9
    t = str(dt).split(".")[1]
    for batch in [(), (2,)]:
        b = "x".join(map(str, batch)) or "1"
        n = 70
        a = torch.randn(*batch, n, n, dtype=dt)
        rhs = torch.randn(*batch, n, 3, dtype=dt)
        LU, piv = torch.linalg.lu_factor(a.to(d))
        check(f"{t} {b} lu_solve {n}", a @ torch.linalg.lu_solve(LU, piv, rhs.to(d)).cpu(), rhs, tol * 100)
        for adj in [True]:
            x = torch.linalg.lu_solve(LU, piv, rhs.to(d), adjoint=True).cpu()
            check(f"{t} {b} lu_solve adjoint {n}", a.mH @ x, rhs, tol * 100)
        for m_, n_ in [(n + 5, n), (n, n + 7), (40, 20)]:
            x = torch.randn(*batch, m_, n_, dtype=dt)
            for driver in [None, "gesvd", "gesvdj", "gesvda"]:
                try:
                    U, S, Vh = torch.linalg.svd(x.to(d), full_matrices=False, driver=driver)
                except RuntimeError as e:  # a driver this torch does not offer
                    print("skip", driver, str(e).splitlines()[0])
                    continue
                k = min(m_, n_)
                check(f"{t} {b} svd {driver} {m_}x{n_}", S, torch.linalg.svdvals(x), tol * 10)
                if driver != "gesvda" or m_ >= n_:
                    check(f"{t} {b} svd {driver} {m_}x{n_} product", (U * S[..., None, :].to(dt)) @ Vh, x, tol * 100)
        for n2 in [20, 40]:
            h = torch.randn(*batch, n2, n2, dtype=dt); h = (h + h.mH) / 2
            w, v = torch.linalg.eigh(h.to(d))
            check(f"{t} {b} eigh {n2}", (v * w[..., None, :].to(dt)) @ v.mH, h, tol * 100)
            check(f"{t} {b} eigvalsh {n2}", torch.linalg.eigvalsh(h.to(d)), torch.linalg.eigvalsh(h), tol * 10)
print("failed:", fails or "none")
sys.exit(1 if fails else 0)
