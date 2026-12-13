"""The image's own rocSOLVER over zlocm's rocBLAS: rocSOLVER's factorizations, solvers and eigen/singular value
decompositions call rocBLAS's internal C++ templates (rocblas_internal_gemm_template, _trsm_, _gemv_, _ger_, _iamax_,
_dot_, _scal_, _syrk_, _herk_, _trmm_, _trtri_ and the rest, and their batched forms), which zlocm's librocblas exports
under rocBLAS's mangled names. Each result is checked against numpy's on the CPU.
usage: ZLOCM_KEEP=librocsolver.so.0 cargo zlocm-run IMAGE python /zlocm/tests/image/rocsolver_on_rocblas.py; exits
1 on a mismatch."""
import ctypes
import sys

import numpy as np
import torch

c_int, c_void = ctypes.c_int, ctypes.c_void_p
blas = ctypes.CDLL("librocblas.so.5")
solver = ctypes.CDLL("librocsolver.so.0")
handle = c_void()
assert blas.rocblas_create_handle(ctypes.byref(handle)) == 0
d = torch.device("cuda")
fails = []
rng = np.random.default_rng(0)

UPPER, LOWER = 121, 122
NON_UNIT = 131
EVECT_ORIGINAL = 211
SVECT_ALL = 191
OUT_OF_PLACE = 221
LETTER = {np.float32: "s", np.float64: "d", np.complex64: "c", np.complex128: "z"}
TOL = {np.float32: 2e-3, np.float64: 1e-9, np.complex64: 2e-3, np.complex128: 1e-9}


def check(name, err, tol):
    ok = bool(np.isfinite(err)) and err <= tol
    print(f"{'ok  ' if ok else 'FAIL'} {name}: error {err:.3g} (tolerance {tol:.1g})", flush=True)
    if not ok:
        fails.append(name)


def random(shape, t):
    a = rng.standard_normal(shape)
    if np.issubdtype(t, np.complexfloating):
        a = a + 1j * rng.standard_normal(shape)
    return a.astype(t)


def dev(a):
    """A column-major copy of `a` (its last two axes a matrix) on the device."""
    return torch.from_numpy(np.ascontiguousarray(np.swapaxes(a, -1, -2))).to(d)


def host(t):
    return np.swapaxes(t.cpu().numpy(), -1, -2)


def ptr(t):
    return c_void(t.data_ptr())


def call(name, *args):
    status = getattr(solver, name)(handle, *args)
    torch.cuda.synchronize()
    if status != 0:
        print(f"FAIL {name}: status {status}", flush=True)
        fails.append(name)
    return status


def rel(x, ref):
    return np.abs(x - ref).max() / max(1.0, np.abs(ref).max())


for t in (np.float32, np.float64, np.complex64, np.complex128):
    p, tol = LETTER[t], TOL[t]
    for n in (40, 300):
        # getrf, getrs: P L U = A, then A X = B
        a = random((n, n), t) + n * np.eye(n, dtype=t)
        b = random((n, 3), t)
        A, B = dev(a), dev(b)
        ipiv = torch.zeros(n, dtype=torch.int32, device=d)
        info = torch.zeros(1, dtype=torch.int32, device=d)
        call(f"rocsolver_{p}getrf", c_int(n), c_int(n), ptr(A), c_int(n), ptr(ipiv), ptr(info))
        call(f"rocsolver_{p}getrs", c_int(111), c_int(n), c_int(3), ptr(A), c_int(n), ptr(ipiv), ptr(B), c_int(n))
        check(f"{p}getrf+getrs n={n}", rel(host(B), np.linalg.solve(a, b)), tol * n)
        # getri: A^-1 from the factors
        call(f"rocsolver_{p}getri", c_int(n), ptr(A), c_int(n), ptr(ipiv), ptr(info))
        check(f"{p}getri n={n}", rel(host(A), np.linalg.inv(a)), tol * n)
        # potrf: the Cholesky factor of a Hermitian positive definite matrix
        h = random((n, n), t)
        h = h @ h.conj().T + n * np.eye(n, dtype=t)
        for uplo in (UPPER, LOWER):
            H = dev(h)
            call(f"rocsolver_{p}potrf", c_int(uplo), c_int(n), ptr(H), c_int(n), ptr(info))
            ref = np.linalg.cholesky(h)
            got = np.tril(host(H)) if uplo == LOWER else np.triu(host(H)).conj().T
            check(f"{p}potrf uplo={uplo} n={n}", rel(got, ref), tol * 10)
        # geqrf: R of A = Q R (rocSOLVER's diagonal sign is LAPACK's, as numpy's)
        a = random((n + 7, n), t)
        A = dev(a)
        tau = torch.zeros(n, dtype=A.dtype, device=d)
        call(f"rocsolver_{p}geqrf", c_int(n + 7), c_int(n), ptr(A), c_int(n + 7), ptr(tau))
        r = np.linalg.qr(a, mode="r")
        check(f"{p}geqrf n={n}", rel(np.abs(np.triu(host(A)[:n])), np.abs(r)), tol * 10)
        # trtri: the inverse of a triangular matrix
        tri = np.triu(random((n, n), t)) + n * np.eye(n, dtype=t)
        T = dev(tri)
        call(f"rocsolver_{p}trtri", c_int(UPPER), c_int(NON_UNIT), c_int(n), ptr(T), c_int(n), ptr(info))
        check(f"{p}trtri n={n}", rel(np.triu(host(T)), np.linalg.inv(tri)), tol * 10)
        # syevd / heevd: eigenvalues and vectors
        e = random((n, n), t)
        e = e + e.conj().T
        E = dev(e)
        real = torch.float32 if t in (np.float32, np.complex64) else torch.float64
        w = torch.zeros(n, dtype=real, device=d)
        off = torch.zeros(n, dtype=real, device=d)
        ev = "syevd" if p in "sd" else "heevd"
        call(f"rocsolver_{p}{ev}", c_int(EVECT_ORIGINAL), c_int(LOWER), c_int(n), ptr(E), c_int(n), ptr(w), ptr(off),
             ptr(info))
        wv = w.cpu().numpy()
        check(f"{p}{ev} values n={n}", rel(wv, np.linalg.eigvalsh(e)), tol * 10)
        v = host(E)
        check(f"{p}{ev} vectors n={n}", rel(e @ v, v * wv), tol * 10 * n)
        # gesvd: singular values and vectors
        m = n + 5
        g = random((m, n), t)
        G = dev(g)
        s = torch.zeros(n, dtype=real, device=d)
        U = torch.zeros((m, m), dtype=G.dtype, device=d)
        V = torch.zeros((n, n), dtype=G.dtype, device=d)
        sup = torch.zeros(n, dtype=real, device=d)
        call(f"rocsolver_{p}gesvd", c_int(SVECT_ALL), c_int(SVECT_ALL), c_int(m), c_int(n), ptr(G), c_int(m), ptr(s),
             ptr(U), c_int(m), ptr(V), c_int(n), ptr(sup), c_int(OUT_OF_PLACE), ptr(info))
        sv = s.cpu().numpy()
        check(f"{p}gesvd values n={n}", rel(sv, np.linalg.svd(g, compute_uv=False)), tol * 10)
        u, vt = host(U), host(V)
        check(f"{p}gesvd vectors n={n}", rel(u[:, :n] * sv @ vt, g), tol * 10 * n)
    # strided-batched and batched forms (rocBLAS's strided and pointer-array templates)
    n, batch = 64, 5
    a = random((batch, n, n), t) + n * np.eye(n, dtype=t)
    A = dev(a)
    ipiv = torch.zeros((batch, n), dtype=torch.int32, device=d)
    info = torch.zeros(batch, dtype=torch.int32, device=d)
    call(f"rocsolver_{p}getrf_strided_batched", c_int(n), c_int(n), ptr(A), c_int(n), ctypes.c_int64(n * n), ptr(ipiv),
         ctypes.c_int64(n), ptr(info), c_int(batch))
    lu = host(A)
    piv = ipiv.cpu().numpy()
    worst = 0.0
    for k in range(batch):
        l = np.tril(lu[k], -1) + np.eye(n, dtype=t)
        pa = a[k].copy()
        for i in range(n):
            j = piv[k, i] - 1
            pa[[i, j]] = pa[[j, i]]
        worst = max(worst, rel(l @ np.triu(lu[k]), pa))
    check(f"{p}getrf_strided_batched", worst, tol * n)
    h = random((batch, n, n), t)
    h = h @ np.swapaxes(h.conj(), -1, -2) + n * np.eye(n, dtype=t)
    mats = [dev(h[k]) for k in range(batch)]
    ptrs = torch.tensor([m.data_ptr() for m in mats], dtype=torch.int64, device=d)
    call(f"rocsolver_{p}potrf_batched", c_int(LOWER), c_int(n), ptr(ptrs), c_int(n), ptr(info), c_int(batch))
    worst = max(rel(np.tril(host(mats[k])), np.linalg.cholesky(h[k])) for k in range(batch))
    check(f"{p}potrf_batched", worst, tol * 10)

blas.rocblas_destroy_handle(handle)
if fails:
    print(f"{len(fails)} failed: {' '.join(fails)}")
    sys.exit(1)
print("all passed")
