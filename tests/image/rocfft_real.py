"""zlocm's librocfft beside ROCm 7.2.4's own (ZLOCM_ROCFFT, which zlocm-run mounts; required): every plan's work buffer
size is ROCm's; half precision at any length, planar data and strides cuFFT cannot address run ROCm's own kernels, so their
results equal ROCm's bit for bit (ROCm's library called directly in the same process) and match a CPU DFT; load and
store callbacks run fused in ROCm's kernels and match the CPU; the plan logging layer writes what ROCm's does.
usage: cargo zlocm-run IMAGE python /zlocm/tests/image/rocfft_real.py; exits 1 on a mismatch."""
import ctypes as C
import os
import subprocess
import sys
import numpy as np

# ROCm 7.2.4's librocfft is part of zlocm (its build fetches the package, zlocm-run mounts it): required, and the
# package's file.
import hashlib
path = os.environ.get("ZLOCM_ROCFFT", "")
if not os.path.isfile(path):
    sys.exit(f"ROCm's librocfft is missing (ZLOCM_ROCFFT={path!r}): zlocm-run mounts it at /zlocm/rocm")
digest = hashlib.sha256(open(path, "rb").read()).hexdigest()
if digest != "192c839a9a1b6b964f77691aae4d56ad9a067bf5576e84f4a6594488c4520121":
    sys.exit(f"{path} is not ROCm 7.2.4's librocfft.so.0.1.70204 (SHA-256 {digest})")
hip = C.CDLL("libamdhip64.so.7")
ours = C.CDLL("librocfft.so.0")
real = C.CDLL(os.environ["ZLOCM_ROCFFT"], mode=os.RTLD_LOCAL | os.RTLD_DEEPBIND | os.RTLD_NOW)
bad = []
HALF, SINGLE, DOUBLE = 2, 0, 1
CI, CP, R, HI = 0, 1, 2, 3
dtypes = {HALF: np.float16, SINGLE: np.float32, DOUBLE: np.float64}


def ok(r, what):
    if r != 0:
        raise RuntimeError(f"{what}: status {r}")


def report(name, good, detail=""):
    print(f'{name:60s} {"ok" if good else "MISMATCH"} {detail}', flush=True)
    if not good:
        bad.append(name)


def dev(nbytes):
    p = C.c_void_p()
    ok(hip.hipMalloc(C.byref(p), C.c_size_t(max(nbytes, 8))), "hipMalloc")
    return p


def put(a):
    p = dev(a.nbytes)
    ok(hip.hipMemcpy(p, a.ctypes.data_as(C.c_void_p), C.c_size_t(a.nbytes), 1), "h2d")
    return p


def get(p, like):
    out = np.empty_like(like)
    ok(hip.hipMemcpy(out.ctypes.data_as(C.c_void_p), p, C.c_size_t(out.nbytes), 2), "d2h")
    return out


def plan(lib, placement, kind, prec, lengths, batch, layout=None, scale=1.0):
    desc = C.c_void_p()
    ok(lib.rocfft_plan_description_create(C.byref(desc)), "description")
    if layout:
        ia, oa, ist, idist, ost, odist = layout
        arr = lambda v: (C.c_size_t * len(v))(*v)
        ok(lib.rocfft_plan_description_set_data_layout(desc, ia, oa, None, None, C.c_size_t(len(ist)), arr(ist),
                                                       C.c_size_t(idist), C.c_size_t(len(ost)), arr(ost),
                                                       C.c_size_t(odist)), "layout")
    ok(lib.rocfft_plan_description_set_scale_factor(desc, C.c_double(scale)), "scale")
    p = C.c_void_p()
    lens = (C.c_size_t * len(lengths))(*lengths)
    ok(lib.rocfft_plan_create(C.byref(p), placement, kind, prec, C.c_size_t(len(lengths)), lens, C.c_size_t(batch),
                              desc), "plan")
    ok(lib.rocfft_plan_description_destroy(desc), "description destroy")
    size = C.c_size_t()
    ok(lib.rocfft_plan_get_work_buffer_size(p, C.byref(size)), "work size")
    return p, size.value


def execute(lib, p, ins, outs, info=None):
    ib = (C.c_void_p * len(ins))(*[x.value for x in ins])
    ob = (C.c_void_p * len(outs))(*[x.value for x in outs])
    ok(lib.rocfft_execute(p, ib, ob, info), "execute")
    ok(hip.hipDeviceSynchronize(), "sync")


def run_both(name, placement, kind, prec, lengths, batch, inputs, out_shapes, layout=None, scale=1.0, check=None):
    """The transform on both libraries; equal work sizes and bit-equal outputs, then `check` against the CPU."""
    results = []
    for lib in (ours, real):
        p, size = plan(lib, placement, kind, prec, lengths, batch, layout, scale)
        ins = [put(a) for a in inputs]
        outs = [put(np.zeros(s, dtypes[prec])) for s in out_shapes] if placement == 1 else ins
        execute(lib, p, ins, outs)
        results.append((size, [get(o, np.zeros(s, dtypes[prec])) for o, s in zip(outs, out_shapes)]))
        ok(lib.rocfft_plan_destroy(p), "destroy")
        for x in set(x.value for x in ins + outs):
            hip.hipFree(C.c_void_p(x))
    (s_ours, o_ours), (s_real, o_real) = results
    report(f"{name}: work size", s_ours == s_real, f"{s_ours} {s_real}")
    same = all(np.array_equal(a.view(np.uint8), b.view(np.uint8)) for a, b in zip(o_ours, o_real))
    report(f"{name}: ROCm's result bit for bit", same)
    if check:
        err = check(o_ours)
        report(f"{name}: CPU", err < {HALF: 2e-2, SINGLE: 1e-5, DOUBLE: 1e-12}[prec], f"{err:.2e}")


if sys.argv[1:2] == ["plan-log"]:
    # The child of the plan logging check below: plans made between setup and cleanup by one library.
    lib = ours if sys.argv[2] == "ours" else real
    ok(lib.rocfft_setup(), "setup")
    for prec, n in [(HALF, 1000), (SINGLE, 100000), (DOUBLE, 64)]:
        p, _ = plan(lib, 1, 0, prec, [n], 2)
        lib.rocfft_plan_destroy(p)
    lib.rocfft_cleanup()
    sys.exit(0)

rng = np.random.default_rng(0)


def cplx(shape):
    return rng.standard_normal(shape) + 1j * rng.standard_normal(shape)


def interleaved(x, prec):
    a = np.empty(x.shape + (2,), dtypes[prec])
    a[..., 0], a[..., 1] = x.real, x.imag
    return a


def back(a):
    return a[..., 0].astype(np.float64) + 1j * a[..., 1].astype(np.float64)


def relerr(got, want):
    return np.abs(got - want).max() / max(np.abs(want).max(), 1e-30)


# Half precision, any length: ROCm's own kernels in half arithmetic.
for n in [15, 100, 1024, 1000, 100000]:
    x = interleaved(cplx((3, n)), HALF)
    want = np.fft.fft(back(x), axis=1)
    run_both(f"half C2C {n}", 1, 0, HALF, [n], 3, [x], [x.shape], check=lambda o: relerr(back(o[0]), want))
x = interleaved(cplx((2, 6, 10)), HALF)
want = np.fft.ifftn(back(x), axes=(1, 2)) * 60
run_both("half C2C 2D 10x6 inverse", 1, 1, HALF, [10, 6], 2, [x], [x.shape], check=lambda o: relerr(back(o[0]), want))
xr = rng.standard_normal((2, 30)).astype(np.float16)
want = np.fft.rfft(xr.astype(np.float64), axis=1)
run_both("half R2C 30", 1, 2, HALF, [30], 2, [xr], [(2, 16, 2)], layout=(R, HI, [1], 30, [1], 16),
         check=lambda o: relerr(back(o[0]), want))
# Planar data and strides cuFFT cannot address: ROCm's kernels on the user's layout, without gather passes.
x = cplx((4, 64))
re, im = x.real.astype(np.float32), x.imag.astype(np.float32)
want = np.fft.fft(x, axis=1)
run_both("single planar C2C 64", 1, 0, SINGLE, [64], 4, [re, im], [(4, 64, 2)],
         layout=(CP, CI, [1], 64, [1], 64), check=lambda o: relerr(back(o[0]), want))
# Strides of 3 and 16 (fastest first): 16 is no multiple of 3, which cuFFT's layouts need.
xs = interleaved(cplx((2, 4 * 16)), SINGLE)
idx = np.array([[3 * i + 16 * j for i in range(5)] for j in range(4)])
want = np.fft.fft2(back(xs)[:, idx], axes=(1, 2))
run_both("single strides 3,16 C2C 5x4", 1, 0, SINGLE, [5, 4], 2, [xs], [(2, 4, 5, 2)],
         layout=(CI, CI, [3, 16], 64, [1, 5], 20), check=lambda o: relerr(back(o[0]), want))
# A layout cuFFT addresses runs on cuFFT: the work size is ROCm's still.
xs = interleaved(cplx((5, 50 * 3)), SINGLE)
want = np.fft.fft(back(xs)[:, ::3], axis=1)
run_both("single stride 3 C2C 50 (cuFFT)", 1, 0, SINGLE, [50], 5, [xs], [(5, 50, 2)],
         layout=(CI, CI, [3], 150, [1], 50), check=lambda o: relerr(back(o[0]), want))
x = interleaved(cplx((2, 4096)), DOUBLE)
want = np.fft.fft(back(x), axis=1) * 0.5
run_both("double C2C 4096 (cuFFT)", 1, 0, DOUBLE, [4096], 2, [x], [x.shape], scale=0.5,
         check=lambda o: relerr(back(o[0]), want))
# cuFFT's results may differ from ROCm's in the last bits: only the size and the CPU count there.
bad = [b for b in bad if not ("(cuFFT)" in b and "ROCm's result" in b)]

# Callbacks fused in ROCm's kernels (tests/data/kernels/fft_callbacks.hip), through zlocm's library only: ROCm's
# alone does not name the program's functions to zlocm's HIP.
code = open("/zlocm/tests/data/gfx950/fft_callbacks.co", "rb").read()
mod = C.c_void_p()
ok(hip.hipModuleLoadData(C.byref(mod), code), "module")


def fn(name):
    p, sz = C.c_void_p(), C.c_size_t()
    ok(hip.hipModuleGetGlobal(C.byref(p), C.byref(sz), mod, name.encode()), name)
    f = C.c_uint64()
    ok(hip.hipMemcpy(C.byref(f), p, C.c_size_t(8), 2), "pointer")
    return f.value


for prec, tag, n in [(SINGLE, "c32", 16), (SINGLE, "c32", 1000), (HALF, "c16", 15)]:
    batch = 2
    x = interleaved(cplx((batch, n)), prec)
    p, _ = plan(ours, 1, 0, prec, [n], batch)
    i, o, f = put(x), put(np.zeros_like(x)), put(np.array([0.5], np.float32))
    info = C.c_void_p()
    ok(ours.rocfft_execution_info_create(C.byref(info)), "info")
    lf, ld = (C.c_uint64 * 1)(fn("d_load_" + tag)), (C.c_uint64 * 1)(f.value)
    sf, sd = (C.c_uint64 * 1)(fn("d_store_" + tag)), (C.c_uint64 * 1)(f.value)
    ok(ours.rocfft_execution_info_set_load_callback(info, lf, ld, C.c_size_t(0)), "load callback")
    ok(ours.rocfft_execution_info_set_store_callback(info, sf, sd, C.c_size_t(0)), "store callback")
    execute(ours, p, [i], [o], info)
    off = np.arange(batch * n).reshape(batch, n)
    want = np.fft.fft(back(x) * 0.5 + off % 3, axis=1) * 0.5 + off % 2
    err = relerr(back(get(o, x)), want)
    report(f"callbacks {tag} {n}", err < (2e-2 if prec == HALF else 1e-5), f"{err:.2e}")
    ours.rocfft_execution_info_destroy(info)
    ours.rocfft_plan_destroy(p)

# The plan logging layer: what ROCm's library writes for the same plans.
texts = []
for which in ("ours", "real"):
    log = f"/tmp/rocfft_plan_{which}.log"
    env = dict(os.environ, ROCFFT_LAYER="8", ROCFFT_LOG_PLAN_PATH=log)
    subprocess.run([sys.executable, __file__, "plan-log", which], env=env, check=True)
    texts.append(open(log).read())
report("plan log layer", texts[0] == texts[1] and texts[0] != "", f"{len(texts[0])} bytes")

print("FAILED: " + ", ".join(bad) if bad else "all ok")
sys.exit(1 if bad else 0)
