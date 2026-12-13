"""Verify the optional Kineto sidecar through PyTorch's public profiler."""

import argparse
import ctypes
import json
from pathlib import Path
import tempfile


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--early-hip", action="store_true")
    parser.add_argument("--no-warmup", action="store_true")
    args = parser.parse_args()
    if args.early_hip:
        hip = ctypes.CDLL("libamdhip64.so.7")
        hip.hipInit.argtypes = [ctypes.c_uint]
        hip.hipInit.restype = ctypes.c_uint
        assert hip.hipInit(0) == 0

    import torch
    from torch.profiler import ProfilerActivity, profile

    if not args.no_warmup:
        src = torch.ones(128, device="cuda")
        torch.cuda.synchronize()
    with profile(activities=[ProfilerActivity.CPU, ProfilerActivity.CUDA]) as prof:
        if args.no_warmup:
            src = torch.ones(128, device="cuda")
        dst = (src + 2).cpu()
        torch.cuda.synchronize()
    assert dst.tolist() == [3.0] * 128
    with tempfile.TemporaryDirectory(prefix="zlocm-kineto-") as folder:
        path = Path(folder) / "trace.json"
        prof.export_chrome_trace(str(path))
        events = json.loads(path.read_text())["traceEvents"]
    for kind in ("cpu_op", "cuda_runtime", "kernel", "gpu_memcpy"):
        matching = [e for e in events if e.get("cat") == kind and e.get("dur", 0) > 0]
        assert matching, f"no {kind} events"
        print(f"{kind}: {len(matching)}")
    kernel = next(e for e in events if e.get("cat") == "kernel" and "add" in e["name"])
    assert all(i > 0 for i in kernel["args"]["block"])
    copy = next(e for e in events if e.get("cat") == "gpu_memcpy" and e["name"] == "Memcpy DtoH")
    assert copy["args"]["bytes"] == 128 * src.element_size()
    gpu_events = sum(e.device_type == torch.autograd.DeviceType.CUDA for e in prof.events())
    assert gpu_events >= 2
    print(f"PyTorch reports {gpu_events} CUDA device events")


if __name__ == "__main__":
    main()
