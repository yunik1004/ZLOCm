"""torch on rocSOLVER (zlocm's librocsolver on cuSOLVER and cuBLAS), each result checked against the CPU's:
torch.linalg.eigh and eigvalsh on batched float32 and float64 inputs, which torch sends to
rocsolver_{s,d}syevd_strided_batched (checked through rocSOLVER's own trace log), and single and complex ones.
usage: cargo zlocm-run IMAGE python /zlocm/tests/image/torch_rocsolver.py; exits 1 on a mismatch. With zlocm's rocBLAS
and rocSOLVER mounted, torch loads with immediate binding (no RTLD_LAZY): rocSOLVER needs only rocBLAS's C API."""
import ctypes
import os
import sys
import tempfile
import torch

d = torch.device("cuda")
fails = []

# rocSOLVER's trace layer, to see which functions torch calls
trace = os.path.join(tempfile.mkdtemp(), "rocsolver-trace.log")
os.environ["ROCSOLVER_LAYER"] = "1"
os.environ["ROCSOLVER_LOG_TRACE_PATH"] = trace
solver = ctypes.CDLL("librocsolver.so.0")
assert solver.rocsolver_log_begin() == 0


def check(name, ok, detail):
    print(f"{'ok  ' if ok else 'FAIL'} {name}: {detail}", flush=True)
    if not ok:
        fails.append(name)


torch.manual_seed(0)
tols = {torch.float32: 2e-4, torch.float64: 1e-11, torch.complex64: 2e-4, torch.complex128: 1e-11}
for dt, tol in tols.items():
    t = str(dt).split(".")[1]
    for shape in [(8, 5, 5), (6, 33, 33), (4, 64, 64), (40, 40), (2, 3, 7, 7)]:
        x = torch.randn(*shape, dtype=dt)
        a = x + x.mH
        for uplo in ["L", "U"]:
            w, v = torch.linalg.eigh(a.to(d), UPLO=uplo)
            wc = torch.linalg.eigvalsh(a.to(torch.complex128 if dt.is_complex else torch.float64))
            scale = max(1.0, wc.abs().max().item())
            err = (w.cpu().double() - wc.double()).abs().max().item() / scale
            check(f"{t} eigh {shape} {uplo} eigenvalues", err <= tol, f"{err:.2e}")
            vc = v.cpu().to(torch.complex128 if dt.is_complex else torch.float64)
            ac = a.to(vc.dtype)
            res = (ac @ vc - vc * w.cpu().to(vc.dtype).unsqueeze(-2)).abs().max().item() / scale
            orth = (vc.mH @ vc - torch.eye(shape[-1], dtype=vc.dtype)).abs().max().item()
            check(f"{t} eigh {shape} {uplo} vectors", res <= tol * 10 and orth <= tol * 10, f"{res:.2e} {orth:.2e}")
            w2 = torch.linalg.eigvalsh(a.to(d), UPLO=uplo)
            err = (w2.cpu().double() - wc.double()).abs().max().item() / scale
            check(f"{t} eigvalsh {shape} {uplo}", err <= tol, f"{err:.2e}")
torch.cuda.synchronize()

assert solver.rocsolver_log_end() == 0
called = set(open(trace).read().split())
for f in ["rocsolver_ssyevd_strided_batched", "rocsolver_dsyevd_strided_batched"]:
    check(f"torch called {f}", f in called, "in the trace" if f in called else f"trace has {sorted(called)}")

print(f"{len(fails)} failures" if fails else "all ok")
sys.exit(1 if fails else 0)
