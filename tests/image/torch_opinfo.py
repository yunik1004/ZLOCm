"""torch's operators under zlocm, as PyTorch's own test_compare_cpu checks them: every OpInfo of torch's op_db that
runs on the GPU, on its reference inputs, compared with the CPU (atol and rtol 1e-3, wider for 16-bit floats), in
float32 with the gradients of differentiable ones too, and in float16, bfloat16, int64 and bool where it supports
them. Random and uninitialised results are left out, and so is what op_db's own decorators skip or expect to fail
for test_compare_cpu on CUDA; their tolerance overrides apply. A result unlike the CPU's passes when it is as good:
floats (and gradients) within the tolerance, or within twice the CPU's own error of the exact float64 answer and
four units in the last place, element by element, or as accurate as the CPU over the tensor; cumsum in 16 bits
within the error of adding in that type (as PyTorch's GPU scans do); indices that pick equal values (sort, topk,
kthvalue may take either of a tie); and any of several modes. An op this PyTorch has no GPU kernel for (it refuses
it, as on AMD's GPUs) is skipped.

usage: torch_opinfo.py [--from N] [--only NAME...] [--log FILE] [--samples K]
Each result is a line of the log (JSON): op, dtype, what (forward or backward), status (ok, fail, error, skip) and
detail. A GPU error that poisons the process (an illegal address) ends it with the op that caused it named, so a
rerun can resume past it (--from). Exits 1 when anything failed."""

import argparse
import json
import sys
import traceback

import torch
from torch.testing._internal.common_device_type import toleranceOverride
from torch.testing._internal.common_methods_invocations import op_db
from torch.testing._internal.opinfo.core import DecorateInfo

p = argparse.ArgumentParser()
p.add_argument("--from", dest="start", type=int, default=0)
p.add_argument("--only", nargs="*")
p.add_argument("--log", default="/dev/stdout")
p.add_argument("--samples", type=int, default=6)
args = p.parse_args()

# Results that are random, or memory never written.
RANDOM = ("rand", "normal", "bernoulli", "dropout", "multinomial", "uniform", "exponential", "cauchy", "geometric",
          "log_normal", "empty", "poisson", "rrelu", "randint", "randn", "random")
DTYPES = (torch.float32, torch.float16, torch.bfloat16, torch.int64, torch.bool)
log = open(args.log, "a", buffering=1)
failed = 0


def record(op, dtype, what, status, detail=""):
    global failed
    failed += status in ("fail", "error")
    log.write(json.dumps({"op": op.full_name if hasattr(op, "full_name") else op.name, "variant": op.variant_test_name,
                          "dtype": str(dtype).removeprefix("torch."), "what": what, "status": status,
                          "detail": detail[:400]}) + "\n")


def decorators(op, dtype):
    """Whether op_db skips or expects a failure of test_compare_cpu for CUDA in `dtype`, and its tolerance."""
    tol = None
    for d in list(op.decorators) + list(op.skips):
        if not isinstance(d, DecorateInfo) or not d.is_active("TestCommon", "test_compare_cpu", "cuda", dtype, {}):
            continue
        for f in d.decorators:
            if isinstance(f, toleranceOverride):
                tol = f.d.get(dtype, tol)
            else:
                return "skip", None
    return None, tol


def leaf(device):
    """A sample's tensors as new leaves on `device` (op_db's samples are not always leaves autograd reaches).

    Samples are made on CUDA; a tensor one of them holds on the CPU (tensor_split's indices) stays there.
    """

    def to(x):
        if isinstance(x, torch.Tensor):
            where = "cpu" if x.device.type == "cpu" else device
            return x.detach().to(where).requires_grad_(x.requires_grad)
        return x

    return to


def tensors(x):
    if isinstance(x, torch.Tensor):
        return [x]
    if isinstance(x, (list, tuple)):
        return [t for y in x for t in tensors(y)]
    if isinstance(x, dict):
        return [t for y in x.values() for t in tensors(y)]
    return []


def close(got, want, atol, rtol):
    got, want = [t.cpu() for t in tensors(got)], tensors(want)
    if len(got) != len(want):
        raise AssertionError(f"{len(got)} outputs, not {len(want)}")
    for g, w in zip(got, want):
        torch.testing.assert_close(g, w, atol=atol, rtol=rtol, equal_nan=True, check_device=False,
                                   check_dtype=False, check_stride=False, check_layout=False)


def exact(op, c):
    """The op's result on the CPU in float64 (complex128), when it takes that: the exact answer low-precision results
    are measured against."""
    def wide(x):
        if isinstance(x, torch.Tensor) and x.is_floating_point():
            return x.detach().double()
        if isinstance(x, torch.Tensor) and x.is_complex():
            return x.detach().cdouble()
        return x

    w = c.transform(wide)
    return w.output_process_fn_grad(op(w.input, *w.args, **w.kwargs))


def exact_grads(op, c, seeds):
    """The gradients `seeds` give on the CPU in float64: the exact ones gradients are measured against."""
    def wide(x):
        if isinstance(x, torch.Tensor) and x.is_floating_point():
            return x.detach().double().requires_grad_(x.requires_grad)
        return x

    w = c.transform(wide)
    out = w.output_process_fn_grad(op(w.input, *w.args, **w.kwargs))
    outs = [t for t in tensors(out) if t.requires_grad and t.is_floating_point()]
    ins = [t for t in tensors((w.input, w.args, w.kwargs)) if t.requires_grad]
    return torch.autograd.grad(outs, ins, [x.double() for x in seeds], allow_unused=True)


def tied(inp, g, w):
    """Whether index results `g` and `w` pick the same values of `inp` along some dimension: sort, topk, kthvalue
    and mode may take either of equal elements."""
    if g.dtype != torch.int64 or not isinstance(inp, torch.Tensor) or g.shape != w.shape:
        return False
    for d in range(max(inp.ndim, 1)):
        gi, wi = (g.unsqueeze(d), w.unsqueeze(d)) if g.ndim == inp.ndim - 1 else (g, w)
        try:
            a, b = torch.take_along_dim(inp, gi, d), torch.take_along_dim(inp, wi, d)
        except Exception:  # noqa: BLE001
            continue
        same = a == b
        if a.is_floating_point():
            same |= a.isnan() & b.isnan()
        if bool(same.all()):
            return True
    return False


def scan_bound(op, c):
    """For cumsum in 16-bit floats, which PyTorch's GPU kernels add in the tensor's type (`std::plus` of it, in an
    order of their own), the error summing in that type can have: n eps times the running sum of magnitudes."""
    if op.name not in ("cumsum", "masked.cumsum") or c.input.dtype not in (torch.float16, torch.bfloat16):
        return None
    d = c.args[0] if c.args else c.kwargs["dim"]
    x = c.input.detach().double()
    if c.kwargs.get("mask") is not None:
        x = torch.where(c.kwargs["mask"], x, torch.zeros((), dtype=x.dtype))
    n = x.shape[d] if x.ndim else 1
    return x, n * torch.finfo(c.input.dtype).eps * x.abs().cumsum(d) if x.ndim else x.abs()


def any_mode(c, got):
    """Whether `got` of torch.mode is a mode, with its index: PyTorch leaves which of several unsaid."""
    values, idx = (t.detach().cpu() for t in got)
    if c.input.ndim == 0:
        return torch.equal(values, c.input.detach())
    d = c.args[0] if c.args else c.kwargs.get("dim", -1)
    d = d % c.input.ndim
    keep = c.args[1] if len(c.args) > 1 else c.kwargs.get("keepdim", False)
    v, i = (values.squeeze(d), idx.squeeze(d)) if keep else (values, idx)
    xs = c.input.detach().movedim(d, -1)
    best = (xs.unsqueeze(-1) == xs.unsqueeze(-2)).sum(-1).amax(-1)
    count = (xs == v.unsqueeze(-1)).sum(-1)
    return torch.equal(count, best) and torch.equal(xs.gather(-1, i.unsqueeze(-1)).squeeze(-1), v)


def explained(op, c, got, want, atol, rtol):
    """Whether results unlike the CPU's are as good: floats as close to the exact ones (`closer`) or PyTorch's GPU
    scans in 16 bits (`scanned`), indices of equal values (`tied`), any of several modes (`any_mode`)."""
    if op.name == "mode":
        return any_mode(c, got)
    scan = scan_bound(op, c)
    if scan is not None:
        g, e = tensors(got)[0].detach().cpu().double(), exact(op, c)
        return bool(((g - e).abs() <= atol + rtol * e.abs() + scan[1]).all())
    ref, inp = exact(op, c), c.input
    for g, w, e in zip(tensors(got), tensors(want), tensors(ref)):
        g = g.detach().cpu()
        if g.is_floating_point() or g.is_complex():
            if not closer([g], [w], [e], atol, rtol):
                return False
        elif not (torch.equal(g, w.to(g.dtype)) or tied(inp.detach(), g, w)):
            return False
    return True


def closer(got, want, ref, atol, rtol):
    """Whether the GPU's results are as close to the exact ones as the CPU's: within the tolerance, or within twice
    the CPU's own error and four units in the last place of the GPU's type, element by element, or with the worst
    relative error over the tensor within twice the CPU's worst."""
    for g, w, e in zip(tensors(got), tensors(want), tensors(ref)):
        g, w, e = g.detach().cpu(), w.detach(), e.detach()
        if not (g.is_floating_point() or g.is_complex()):
            continue
        ulp = torch.finfo(g.dtype).eps if g.is_floating_point() else torch.finfo(g.real.dtype).eps
        g, w, e = g.to(e.dtype), w.to(e.dtype), e
        if g.shape != e.shape:
            return False
        nan = g.isnan() & e.isnan()
        same = (g == e) | nan
        err, cpu = (g - e).abs(), (w - e).abs()
        ok = same | (err <= atol + rtol * e.abs()) | (err <= 2 * cpu.nan_to_num(nan=float("inf")) + 4 * ulp * e.abs())
        if bool(ok.all()):
            continue
        # Or as accurate as the CPU over the tensor: the worst relative error within twice the CPU's worst.
        sized = e.isfinite() & (e != 0) & ~same
        if not bool((g[sized].isfinite()).all()):
            return False
        worst = lambda x: float((x[sized] / e[sized].abs()).max()) if bool(sized.any()) else 0.0  # noqa: E731
        if not worst(err) <= 2 * worst(cpu) + 4 * ulp or not bool((ok | sized).all()):
            return False
    return True


def sync():
    """Raises when the GPU failed: an error that poisons the process ends it."""
    try:
        torch.cuda.synchronize()
    except Exception as e:  # noqa: BLE001
        msg = str(e)
        if "illegal" in msg or "unspecified launch failure" in msg or "misaligned" in msg:
            raise SystemExit(f"GPU error: {msg}")
        raise


def check(op, dtype):
    skip, tol = decorators(op, dtype)
    if skip:
        return record(op, dtype, "forward", "skip", "op_db skips it")
    atol, rtol = (tol.atol, tol.rtol) if tol else ((1e-2, 1e-2) if dtype in (torch.float16, torch.bfloat16)
                                                    else (1e-3, 1e-3))
    grad = dtype == torch.float32 and op.supports_autograd
    try:
        samples = list(op.reference_inputs("cuda", dtype, requires_grad=grad))[: args.samples]
    except Exception as e:  # noqa: BLE001
        return record(op, dtype, "forward", "skip", f"no samples: {e}")
    for k, s in enumerate(samples):
        s, c = s.transform(leaf("cuda")), s.transform(leaf("cpu"))
        try:
            want = c.output_process_fn_grad(op(c.input, *c.args, **c.kwargs))
        except Exception as e:  # noqa: BLE001
            record(op, dtype, "forward", "skip", f"sample {k}: the CPU fails it: {e}")
            continue
        try:
            got = s.output_process_fn_grad(op(s.input, *s.args, **s.kwargs))
            sync()
            close(got, want, atol, rtol)
        except SystemExit:
            raise
        except AssertionError as e:
            try:
                good = explained(op, c, got, want, atol, rtol)
            except Exception:  # noqa: BLE001
                good = False
            if not good:
                record(op, dtype, "forward", "fail", f"sample {k}: {e}")
                return
        except Exception as e:  # noqa: BLE001
            if isinstance(e, NotImplementedError) or "requires compiling PyTorch with" in str(e):
                # This PyTorch has no such kernel for its GPUs, on AMD's as here.
                record(op, dtype, "forward", "skip", f"sample {k}: PyTorch refuses it: {e}")
            else:
                record(op, dtype, "forward", "error", f"sample {k}: {type(e).__name__}: {e}")
            return
        if not grad:
            continue
        outs = [t for t in tensors(got) if t.requires_grad and t.is_floating_point()]
        cuts = [t for t in tensors(want) if t.requires_grad and t.is_floating_point()]
        ins = [t for t in tensors((s.input, s.args, s.kwargs)) if t.requires_grad]
        cins = [t for t in tensors((c.input, c.args, c.kwargs)) if t.requires_grad]
        if not outs or not ins or len(outs) != len(cuts):
            continue
        try:
            g = torch.Generator().manual_seed(k)
            seeds = [torch.randn(o.shape, generator=g, dtype=o.dtype) for o in cuts]
            want_g = torch.autograd.grad(cuts, cins, seeds, allow_unused=True)
        except Exception:  # noqa: BLE001
            continue
        try:
            got_g = torch.autograd.grad(outs, ins, [x.cuda() for x in seeds], allow_unused=True)
            sync()
            close([x for x in got_g if x is not None], [x for x in want_g if x is not None], atol, rtol)
        except SystemExit:
            raise
        except AssertionError as e:
            try:
                ref = exact_grads(op, c, seeds)
                pairs = [(a, b, r) for a, b, r in zip(got_g, want_g, ref) if a is not None and b is not None]
                good = closer(*zip(*pairs), atol, rtol)
            except Exception:  # noqa: BLE001
                good = False
            if not good:
                record(op, dtype, "backward", "fail", f"sample {k}: {e}")
                return
        except Exception as e:  # noqa: BLE001
            record(op, dtype, "backward", "error", f"sample {k}: {type(e).__name__}: {e}")
            return
    record(op, dtype, "forward", "ok", f"{len(samples)} samples")


ops = [o for o in op_db if not any(r in o.name for r in RANDOM)]
if args.only:
    ops = [o for o in ops if o.name in args.only or f"{o.name}.{o.variant_test_name}" in args.only]
for n, op in enumerate(ops):
    if n < args.start:
        continue
    print(f"[{n}/{len(ops)}] {op.name} {op.variant_test_name}", file=sys.stderr, flush=True)
    for dtype in DTYPES:
        if dtype not in op.supported_dtypes("cuda") or dtype not in op.supported_dtypes("cpu"):
            continue
        torch.manual_seed(0)
        try:
            check(op, dtype)
        except SystemExit as e:
            record(op, dtype, "forward", "error", str(e))
            print(f"stopped at {n}: {op.name}: {e}", file=sys.stderr)
            sys.exit(3)
        except Exception:  # noqa: BLE001
            record(op, dtype, "forward", "error", traceback.format_exc(limit=2))
print(f"{failed} failed", file=sys.stderr)
sys.exit(1 if failed else 0)
