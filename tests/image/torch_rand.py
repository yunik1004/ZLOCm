"""torch's random numbers with zlocm's hipRAND loaded: torch links libhiprand (its own copy, which zlocm-run
replaces with zlocm's) without calling it, and draws from hipRAND's device-side Philox in its own kernels. Checks
that torch's random functions give their distributions, that a seed repeats them, and that the libhiprand torch
loaded generates into torch's memory through every kind of hipRAND output.
usage: cargo zlocm-run IMAGE python /zlocm/tests/image/torch_rand.py; exits 1 on a failure."""
import ctypes
import math
import os
import sys
import torch

bad = []


def check(name, ok, detail=''):
    print(f'{name:40s} {"ok" if ok else "FAIL"} {detail}', flush=True)
    if not ok:
        bad.append(name)


n = 1 << 20
torch.manual_seed(1)
x = torch.rand(n, device='cuda', dtype=torch.float64)
check('rand', abs(x.mean().item() - 0.5) < 5e-3 and abs(x.var().item() - 1 / 12) < 1e-3, f'{x.mean().item():.4f}')
y = torch.randn(n + 1, device='cuda')
check('randn', abs(y.mean().item()) < 1e-2 and abs(y.std().item() - 1) < 1e-2, f'{y.std().item():.4f}')
z = torch.randint(0, 10, (n,), device='cuda')
check('randint', z.min().item() == 0 and z.max().item() == 9 and abs(z.float().mean().item() - 4.5) < 2e-2)
d = torch.nn.functional.dropout(torch.ones(n, device='cuda'), 0.25)
check('dropout', abs((d == 0).float().mean().item() - 0.25) < 5e-3)
torch.manual_seed(1)
check('manual_seed repeats', torch.equal(torch.rand(n, device='cuda', dtype=torch.float64), x))

lib = None
for path in (os.path.join(os.path.dirname(torch.__file__), 'lib', 'libhiprand.so'), 'libhiprand.so.1'):
    if os.path.exists(path) or '/' not in path:
        lib = ctypes.CDLL(path)
        break
version = ctypes.c_int()
check('hiprandGetVersion', lib.hiprandGetVersion(ctypes.byref(version)) == 0, str(version.value))
g = ctypes.c_void_p()
check('hiprandCreateGenerator', lib.hiprandCreateGenerator(ctypes.byref(g), 405) == 0)  # Philox4x32-10
lib.hiprandSetPseudoRandomGeneratorSeed(g, ctypes.c_ulonglong(7))
stream = torch.cuda.current_stream().cuda_stream
check('hiprandSetStream', lib.hiprandSetStream(g, ctypes.c_void_p(stream)) == 0)
m = 100001
cases = [
    ('Uniform', torch.float32, (), 0.5, 1 / 12),
    ('UniformDouble', torch.float64, (), 0.5, 1 / 12),
    ('Normal', torch.float32, (ctypes.c_float(2.0), ctypes.c_float(3.0)), 2.0, 9.0),
    ('NormalDouble', torch.float64, (ctypes.c_double(2.0), ctypes.c_double(3.0)), 2.0, 9.0),
    ('LogNormal', torch.float32, (ctypes.c_float(0.0), ctypes.c_float(0.5)), math.exp(0.125),
     (math.exp(0.25) - 1) * math.exp(0.25)),
    ('Poisson', torch.int32, (ctypes.c_double(6.5),), 6.5, 6.5),
    ('Char', torch.uint8, (), 127.5, 256 ** 2 / 12),
    ('Short', torch.int16, (), None, None),
    ('UniformHalf', torch.float16, (), 0.5, 1 / 12),
]
for name, dtype, args, mean, var in cases:
    t = torch.empty(m, device='cuda', dtype=dtype)
    f = getattr(lib, 'hiprandGenerate' + name)
    status = f(g, ctypes.c_void_p(t.data_ptr()), ctypes.c_size_t(m), *args)
    v = t.double()
    if mean is None:
        ok = status == 0 and v.unique().numel() > 1000
    else:
        ok = status == 0 and abs(v.mean().item() - mean) < 6 * math.sqrt(var / m) and abs(v.var().item() - var) < 0.05 * var
    check('hiprandGenerate' + name, ok, f'status {status} mean {v.mean().item():.4f}')
check('hiprandDestroyGenerator', lib.hiprandDestroyGenerator(g) == 0)

print('failed:', bad if bad else 'none')
sys.exit(1 if bad else 0)
