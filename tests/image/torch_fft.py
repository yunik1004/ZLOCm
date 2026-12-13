"""torch.fft on zlocm's hipFFT (cuFFT), each transform compared with the same one on the CPU: fft, ifft, rfft, irfft,
fft2, fftn, hfft, ihfft, in half, float and double (half on power-of-two sizes only, as torch allows), batched,
strided (non-contiguous inputs and dims other than the last), with each normalization.
usage: cargo zlocm-run IMAGE python /zlocm/tests/image/torch_fft.py; exits 1 on a mismatch."""
import sys
import torch

torch.manual_seed(0)
bad = []


def cmp(name, g, c, tol):
    g = g.cpu()
    if g.dtype != c.dtype:
        g = g.to(c.dtype)
    scale = max(c.abs().max().item(), 1.0)
    err = (g - c).abs().max().item() / scale
    ok = err <= tol
    print(f'{name:48s} {"ok" if ok else "MISMATCH"} {err:.2e}', flush=True)
    if not ok:
        bad.append(name)


TOL = {torch.float16: 2e-2, torch.float32: 1e-5, torch.float64: 1e-12}
COMPLEX = {torch.float16: torch.complex32, torch.float32: torch.complex64, torch.float64: torch.complex128}


def run(name, f, x, dtype):
    # The CPU reference in double (complex128), then compared at the GPU result's precision.
    ref = f(x.to(torch.complex128 if x.is_complex() else torch.float64))
    try:
        g = f(x.cuda())
    except RuntimeError as e:
        # torch itself refuses half-precision FFTs of sizes that are not powers of two.
        if dtype == torch.float16 and 'powers of two' in str(e):
            print(f'{name} {dtype}: refused by torch ({str(e).splitlines()[0]})', flush=True)
            return
        raise
    cmp(f'{name} {dtype}', g, ref, TOL[dtype])


for dtype in (torch.float32, torch.float64, torch.float16):
    half = dtype == torch.float16
    sizes = [(8, 64), (3, 16, 32)] if half else [(5, 60), (3, 12, 20), (2, 6, 10, 14)]
    cdtype = COMPLEX[dtype]
    for shape in sizes:
        r = torch.randn(shape, dtype=torch.float32).to(dtype)
        c = torch.randn(shape, dtype=torch.complex64).to(cdtype)
        n = shape[-1]
        tag = 'x'.join(map(str, shape))
        for norm in (None, 'ortho', 'forward'):
            run(f'fft {tag} {norm}', lambda t: torch.fft.fft(t, norm=norm), c, dtype)
            run(f'ifft {tag} {norm}', lambda t: torch.fft.ifft(t, norm=norm), c, dtype)
        run(f'rfft {tag}', torch.fft.rfft, r, dtype)
        run(f'irfft {tag}', lambda t: torch.fft.irfft(t, n=n), c[..., : n // 2 + 1], dtype)
        run(f'fft2 {tag}', torch.fft.fft2, c, dtype)
        run(f'ifft2 {tag}', torch.fft.ifft2, c, dtype)
        run(f'rfft2 {tag}', torch.fft.rfft2, r, dtype)
        run(f'irfft2 {tag}', lambda t: torch.fft.irfft2(t, s=shape[-2:]), torch.fft.rfft2(r.double()).to(cdtype), dtype)
        run(f'fftn {tag}', torch.fft.fftn, c, dtype)
        run(f'ifftn {tag}', torch.fft.ifftn, c, dtype)
        run(f'rfftn {tag}', torch.fft.rfftn, r, dtype)
        run(f'hfft {tag}', lambda t: torch.fft.hfft(t, n=n), c[..., : n // 2 + 1], dtype)
        run(f'ihfft {tag}', torch.fft.ihfft, r, dtype)
        # Strided: transforms along a dim other than the last, and of a non-contiguous view.
        run(f'fft dim0 {tag}', lambda t: torch.fft.fft(t, dim=0), c, dtype)
        run(f'rfft dim0 {tag}', lambda t: torch.fft.rfft(t, dim=0), r, dtype)
        run(f'fft transposed {tag}', lambda t: torch.fft.fft(t.transpose(-1, -2)), c, dtype)
        run(f'fft step 2 {tag}', lambda t: torch.fft.fft(t[..., ::2]), c, dtype)
        run(f'fftn dims {tag}', lambda t: torch.fft.fftn(t, dim=(0, -1)), c, dtype)
        run(f'irfft step {tag}', lambda t: torch.fft.irfft(t[..., ::2], n=n // 2), c, dtype)
    if not half:
        # Lengths with large prime factors, and padding / trimming.
        c = torch.randn(4, 97, dtype=cdtype)
        run('fft prime 97', torch.fft.fft, c, dtype)
        run('fft n=128 padded', lambda t: torch.fft.fft(t, n=128), c, dtype)
        run('rfft n=50 trimmed', lambda t: torch.fft.rfft(t, n=50), c.real.contiguous(), dtype)
        # Autograd through the plan cache's reuse.
        x = torch.randn(6, 32, dtype=dtype, requires_grad=True)
        gx = x.detach().cuda().requires_grad_()
        torch.fft.rfft(x).abs().sum().backward()
        torch.fft.rfft(gx).abs().sum().backward()
        cmp(f'rfft backward {dtype}', gx.grad, x.grad, TOL[dtype] * 10)

print('mismatches:', bad if bad else 'none')
sys.exit(1 if bad else 0)
