# Runtime compilation through hipRTC (zlocm's libhiprtc over the image's comgr): torch's jiterator and
# torch.cuda._compile_kernel compile HIP source at run time and launch it; results against the CPU. With
# ZLOCM_ROCFFT_RTC=1, in a container where hipFFT and rocFFT are the image's own (zlocm-run with ZLOCM_KEEP naming
# them), torch.fft's kernels are compiled by rocFFT through hipRTC, its kernel caches turned off.
import os
import sys

if os.environ.get("ZLOCM_ROCFFT_RTC") == "1":
    os.environ["ROCFFT_RTC_SYS_CACHE_PATH"] = "/nonexistent"
    os.environ["ROCFFT_RTC_CACHE_PATH"] = "/tmp/zlocm_rocfft_rtc.db"
    if os.path.exists(os.environ["ROCFFT_RTC_CACHE_PATH"]):
        os.remove(os.environ["ROCFFT_RTC_CACHE_PATH"])

import torch

failed = 0


def check(name, got, want, tol):
    global failed
    err = (got.cpu().to(want.dtype) - want).abs().max().item()
    ok = err <= tol
    failed += not ok
    print(f"{name}: max error {err:.3g} {'ok' if ok else 'FAILED'}")


torch.manual_seed(0)
a = torch.rand(1000, device="cuda")
b = torch.rand(1000, device="cuda")
a64, b64 = a.double().cpu(), b.double().cpu()

fn = torch.cuda.jiterator._create_jit_fn("template <typename T> T my_fused(T x, T y) { return -x * y + x - y; }")
check("jiterator", fn(a, b), -a64 * b64 + a64 - b64, 1e-6)

k = torch.cuda._compile_kernel(
    """
extern "C" __global__ void add_k(const float* x, const float* y, float* out, int n) {
  int i = blockIdx.x * blockDim.x + threadIdx.x;
  if (i < n) out[i] = x[i] + 2.0f * y[i];
}""",
    "add_k",
)
out = torch.empty_like(a)
k(grid=(4, 1, 1), block=(256, 1, 1), args=[a, b, out, a.numel()])
check("_compile_kernel", out, a64 + 2 * b64, 1e-6)

if os.environ.get("ZLOCM_ROCFFT_RTC") == "1":
    x = torch.randn(4, 300, dtype=torch.complex64, device="cuda")
    check("torch.fft (rocFFT's kernels by hipRTC)", torch.fft.fft(x), torch.fft.fft(x.cpu().to(torch.complex128)), 1e-3)

print("torch hipRTC: " + ("ok" if not failed else f"{failed} FAILED"))
sys.exit(1 if failed else 0)
