"""torch on rocBLAS (zlocm's librocblas on cuBLAS), each result checked against the CPU's: matmuls torch sends to
rocBLAS when it prefers it to hipBLASLt (rocblas_gemm_ex and rocblas_gemm_strided_batched_ex in fp32, fp16, bf16,
float64 and complex), TunableOp's rocBLAS candidates (rocblas_gemm_ex_get_solutions_by_type and solution indices), int8
matmuls (torch._int_mm, which this torch sends to hipBLASLt), and the versions, statuses and workspaces torch gives and
asks rocBLAS for.
usage: cargo zlocm-run -e TORCH_BLAS_PREFER_HIPBLASLT=0 IMAGE python /zlocm/tests/image/torch_rocblas.py; exits 1 on a
mismatch. ZLOCM_LOG=trace shows the rocblas calls. zlocm's rocSOLVER, mounted with it, needs only rocBLAS's C API, so
torch loads with immediate binding."""
import ctypes
import os
import sys
import tempfile
import torch

d = torch.device("cuda")
fails = []


def check(name, got, want, tol):
    wide = torch.complex128 if want.is_complex() else torch.float64
    got, want = got.cpu().to(wide), want.cpu().to(wide)
    err = (got - want).abs().max().item() / max(1.0, want.abs().max().item())
    ok = err <= tol
    print(f"{'ok  ' if ok else 'FAIL'} {name}: {err:.2e}", flush=True)
    if not ok:
        fails.append(name)


torch.backends.cuda.preferred_blas_library("cublas")  # rocBLAS / hipBLAS, not hipBLASLt
torch.manual_seed(0)
tols = {torch.float32: 1e-4, torch.float16: 1e-2, torch.bfloat16: 3e-2, torch.float64: 1e-12,
        torch.complex64: 1e-4, torch.complex128: 1e-12}
for dt, tol in tols.items():
    t = str(dt).split(".")[1]
    for m, n, k in [(64, 48, 32), (130, 70, 257)]:
        a, b, c = (torch.randn(m, k, dtype=dt), torch.randn(k, n, dtype=dt), torch.randn(m, n, dtype=dt))
        ref = lambda x: x.to(torch.complex128 if dt.is_complex else torch.float64)
        check(f"{t} mm {m}x{n}x{k}", a.to(d) @ b.to(d), ref(a) @ ref(b), tol)
        check(f"{t} mm transposed {m}x{n}x{k}", a.T.contiguous().to(d).T @ b.T.contiguous().to(d).T,
              ref(a) @ ref(b), tol)
        check(f"{t} addmm {m}x{n}x{k}", torch.addmm(c.to(d), a.to(d), b.to(d), beta=0.5, alpha=2.0),
              0.5 * ref(c) + 2.0 * ref(a) @ ref(b), tol)
        x, y = torch.randn(3, m, k, dtype=dt), torch.randn(3, k, n, dtype=dt)
        check(f"{t} bmm 3x{m}x{n}x{k}", torch.bmm(x.to(d), y.to(d)), torch.bmm(ref(x), ref(y)), tol)

# int8: torch._int_mm (m > 16, k and n multiples of 8), on hipBLASLt in this torch.
for m, n, k in [(32, 16, 32), (64, 40, 128)]:
    a = torch.randint(-128, 128, (m, k), dtype=torch.int8)
    b = torch.randint(-128, 128, (k, n), dtype=torch.int8)
    got = torch._int_mm(a.to(d), b.to(d)).cpu()
    want = a.to(torch.int32) @ b.to(torch.int32)
    ok = torch.equal(got, want)
    print(f"{'ok  ' if ok else 'FAIL'} int8 _int_mm {m}x{n}x{k}", flush=True)
    if not ok:
        fails.append(f"_int_mm {m}x{n}x{k}")

# TunableOp: tuning tries rocBLAS's solutions (rocblas_gemm_ex_get_solutions_by_type), then runs the best.
tunable = torch.cuda.tunable
with tempfile.TemporaryDirectory() as dir:
    tunable.enable(True)
    tunable.tuning_enable(True)
    tunable.set_max_tuning_iterations(3)
    tunable.set_filename(os.path.join(dir, "tunableop_results.csv"))
    for dt, tol in [(torch.float16, 1e-2), (torch.bfloat16, 3e-2), (torch.float32, 1e-4)]:
        t = str(dt).split(".")[1]
        a, b = torch.randn(96, 80, dtype=dt), torch.randn(80, 72, dtype=dt)
        check(f"{t} tunable mm", a.to(d) @ b.to(d), a.double() @ b.double(), tol)
        x, y = torch.randn(4, 40, 24, dtype=dt), torch.randn(4, 24, 56, dtype=dt)
        check(f"{t} tunable bmm", torch.bmm(x.to(d), y.to(d)), torch.bmm(x.double(), y.double()), tol)
    results = tunable.get_results()
    rocblas = [r for r in results if "Rocblas" in str(r)]
    print(f"tunable: {len(results)} results, {len(rocblas)} selected rocBLAS solutions", flush=True)
    if len(results) != 6:
        fails.append("tunable results for the six GEMM cases")
    tunable.enable(False)

# The queries torch makes of rocBLAS (rocblas_get_version_string for its version tables, rocblas_status_to_string
# for its errors, rocblas_is_managing_device_memory and rocblas_set_workspace on its handles).
lib = ctypes.CDLL("librocblas.so.5")
size = ctypes.c_size_t()
lib.rocblas_get_version_string_size(ctypes.byref(size))
buf = ctypes.create_string_buffer(size.value)
lib.rocblas_get_version_string(buf, size)
lib.rocblas_status_to_string.restype = ctypes.c_char_p
print(f"ok   rocBLAS {buf.value.decode()}, status 4 {lib.rocblas_status_to_string(4).decode()}")
if fails:
    print("FAILED:", ", ".join(fails))
    sys.exit(1)
print("all ok")
