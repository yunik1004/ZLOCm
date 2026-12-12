"""torch's MIOpen paths on zlocm-dnn (cuDNN) against the CPU: convolutions (1-, 2- and 3-dimensional, grouped,
dilated, strided, transposed, forward and backward, in both of torch's find and immediate modes), batch
normalization (training, evaluation, backward), recurrent layers (LSTM, GRU, RNN; one and two directions, several
layers, backward), and CTC loss. Run under tools/run.sh with ZLOCM_NVIDIA_LIBS naming cuDNN; with ZLOCM_LOG=trace
the miopen calls show in the log."""
import torch
import torch.nn.functional as F

assert torch.backends.cudnn.is_available(), "MIOpen not available to torch"
torch.manual_seed(0)
failures = []


def check(name, got, want, tol=1e-3):
    got, want = got.detach().float().cpu(), want.detach().float().cpu()
    err = (got - want).abs().max().item() if got.numel() else 0.0
    scale = max(want.abs().max().item(), 1.0) if want.numel() else 1.0
    ok = got.shape == want.shape and err <= tol * scale
    print(f"{'ok  ' if ok else 'FAIL'} {name}: max err {err:.2e}")
    if not ok:
        failures.append(name)


def grads(module_or_fn, inputs, params=()):
    """Output and gradients (inputs, then params) of sum(out * fixed weights)."""
    out = module_or_fn(*inputs)
    out = out[0] if isinstance(out, tuple) else out
    w = torch.linspace(-1, 1, out.numel(), device=out.device).reshape(out.shape)
    g = torch.autograd.grad((out * w).sum(), list(inputs) + list(params))
    return out, g


def compare(name, make, inputs, tol=1e-3):
    """Runs `make()` (a module or function) on the CPU and the GPU and compares output and gradients."""
    cpu = make()
    gpu = make()
    if isinstance(cpu, torch.nn.Module):
        gpu.load_state_dict(cpu.state_dict())
        gpu = gpu.cuda()
        pc, pg = list(cpu.parameters()), list(gpu.parameters())
    else:
        pc = pg = []
    ic = [t.clone().requires_grad_(t.is_floating_point()) for t in inputs]
    ig = [t.clone().cuda().requires_grad_(t.is_floating_point()) for t in inputs]
    oc, gc = grads(cpu, ic, pc)
    og, gg = grads(gpu, ig, pg)
    check(name, og, oc, tol)
    for i, (a, b) in enumerate(zip(gg, gc)):
        check(f"{name} grad {i}", a, b, tol)


# MIOpen's immediate mode (solutions), then Find with and without benchmarking.
for m, immediate, bench in (("immediate", True, False), ("find", False, False), ("benchmark", False, True)):
    torch.backends.miopen.immediate = immediate
    torch.backends.cudnn.benchmark = bench
    compare(f"conv1d {m}", lambda: torch.nn.Conv1d(4, 6, 3, padding=1, stride=2), [torch.randn(2, 4, 17)])
    compare(f"conv2d {m}", lambda: torch.nn.Conv2d(3, 8, 3, padding=1), [torch.randn(2, 3, 12, 10)])
    compare(f"conv2d groups dilation {m}", lambda: torch.nn.Conv2d(6, 9, 3, padding=2, dilation=2, groups=3),
            [torch.randn(2, 6, 11, 9)])
    compare(f"conv2d depthwise {m}", lambda: torch.nn.Conv2d(8, 8, 5, padding=2, groups=8), [torch.randn(1, 8, 9, 9)])
    compare(f"conv3d {m}", lambda: torch.nn.Conv3d(2, 4, 3, padding=1, stride=(1, 2, 2)), [torch.randn(2, 2, 5, 6, 7)])
    compare(f"conv_transpose2d {m}",
            lambda: torch.nn.ConvTranspose2d(4, 3, 3, stride=2, padding=1, output_padding=1), [torch.randn(2, 4, 5, 6)])
    compare(f"conv_transpose1d groups {m}", lambda: torch.nn.ConvTranspose1d(4, 6, 4, stride=2, groups=2),
            [torch.randn(2, 4, 9)])
    compare(f"conv_transpose3d {m}", lambda: torch.nn.ConvTranspose3d(2, 3, 3, stride=2), [torch.randn(1, 2, 3, 4, 3)])
torch.backends.cudnn.benchmark = False
torch.backends.miopen.immediate = False

# Half precision convolution (forward, against float on the CPU).
c = torch.nn.Conv2d(8, 16, 3, padding=1)
x = torch.randn(2, 8, 10, 10)
want = c(x)
check("conv2d half", c.half().cuda()(x.half().cuda()), want, 3e-2)

# Batch normalization: training (running statistics too), evaluation, backward.
for dims, bn in ((2, torch.nn.BatchNorm1d), (4, torch.nn.BatchNorm2d), (5, torch.nn.BatchNorm3d)):
    shape = {2: (8, 5), 4: (4, 5, 6, 7), 5: (2, 5, 3, 4, 5)}[dims]
    x = torch.randn(*shape)
    cpu, gpu = bn(5), bn(5).cuda()
    with torch.no_grad():
        cpu.weight.uniform_(0.5, 1.5), cpu.bias.uniform_(-0.5, 0.5)
    gpu.load_state_dict(cpu.state_dict())
    xc, xg = x.clone().requires_grad_(), x.clone().cuda().requires_grad_()
    oc, gc = grads(cpu, [xc], cpu.parameters())
    og, gg = grads(gpu, [xg], gpu.parameters())
    check(f"{bn.__name__} train", og, oc)
    for i, (a, b) in enumerate(zip(gg, gc)):
        check(f"{bn.__name__} train grad {i}", a, b)
    check(f"{bn.__name__} running mean", gpu.running_mean, cpu.running_mean)
    check(f"{bn.__name__} running var", gpu.running_var, cpu.running_var)
    cpu.eval(), gpu.eval()
    check(f"{bn.__name__} eval", gpu(x.cuda()), cpu(x))

# Recurrent layers.
for kind in (torch.nn.LSTM, torch.nn.GRU, torch.nn.RNN):
    for bidir in (False, True):
        for layers in (1, 2):
            name = f"{kind.__name__} layers={layers} bidirectional={bidir}"
            compare(name, lambda: kind(6, 5, num_layers=layers, bidirectional=bidir), [torch.randn(7, 3, 6)])
compare("LSTM batch_first no bias", lambda: torch.nn.LSTM(4, 3, batch_first=True, bias=False), [torch.randn(2, 5, 4)])
lstm = torch.nn.LSTM(4, 3, num_layers=2)
seq = torch.nn.utils.rnn.pack_padded_sequence(torch.randn(6, 3, 4), [6, 4, 2])
out_c, _ = lstm(seq)
out_g, _ = lstm.cuda()(seq.to("cuda"))
check("LSTM packed", out_g.data, out_c.data)

# CTC loss: torch takes MIOpen's for float log-probabilities on the GPU, concatenated int32 targets on the CPU,
# all input lengths T and blank 0.
T, N, C = 20, 3, 6
tl = [5, 3, 4]
logp = torch.randn(T, N, C).log_softmax(2)
targets = torch.randint(1, C, (sum(tl),), dtype=torch.int32)
il = [T] * N
assert torch._use_miopen_ctc_loss(logp.cuda(), targets, il, tl, 0)
lc, lg = logp.clone().requires_grad_(), logp.clone().cuda().requires_grad_()
want = F.ctc_loss(lc, targets, il, tl, reduction="sum")
got = F.ctc_loss(lg, targets, il, tl, reduction="sum")
check("ctc loss", got, want)
check("ctc grad", torch.autograd.grad(got, lg)[0], torch.autograd.grad(want, lc)[0])

print("failures:", failures)
assert not failures
print("torch_miopen ok")
