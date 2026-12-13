"""Repeat a PyTorch workload and check live allocations after each completed iteration."""

import argparse
import json
import math
import os
from pathlib import Path
import time

import torch


def resources():
    rss = int(Path("/proc/self/statm").read_text().split()[1]) * os.sysconf("SC_PAGESIZE")
    return {
        "rss_bytes": rss,
        "open_fds": len(list(Path("/proc/self/fd").iterdir())),
        "threads": len(list(Path("/proc/self/task").iterdir())),
        "gpu_live_bytes": torch.cuda.memory_allocated(),
        "gpu_reserved_bytes": torch.cuda.memory_reserved(),
        "gpu_free_bytes": torch.cuda.mem_get_info()[0],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--iterations", type=int, default=200)
    parser.add_argument("--seconds", type=float, default=0, help="continue the workload for at least this long")
    parser.add_argument("--warmup", type=int, default=20)
    parser.add_argument("--sample-every", type=int, default=20)
    args = parser.parse_args()
    if min(args.iterations, args.warmup, args.sample_every) <= 0:
        parser.error("counts must be positive")
    if not math.isfinite(args.seconds) or args.seconds < 0:
        parser.error("duration must be finite and nonnegative")

    torch.manual_seed(0)
    cpu = torch.nn.Sequential(torch.nn.Linear(128, 256), torch.nn.GELU(), torch.nn.Linear(256, 64)).eval()
    gpu = torch.nn.Sequential(torch.nn.Linear(128, 256), torch.nn.GELU(), torch.nn.Linear(256, 64)).eval()
    gpu.load_state_dict(cpu.state_dict())
    gpu.cuda()
    sizes = (17, 32, 63)
    inputs = [torch.randn(n, 128) for n in sizes]
    with torch.inference_mode():
        expected = [cpu(data) for data in inputs]

        def step(iteration, check):
            index = iteration % len(inputs)
            actual = gpu(inputs[index].cuda()).softmax(-1)
            if check:
                torch.testing.assert_close(actual.cpu(), expected[index].softmax(-1), atol=1e-5, rtol=1e-4)

        for iteration in range(args.warmup):
            step(iteration, True)
        torch.cuda.synchronize()
        before = resources()
        print(json.dumps(dict(iteration=0, **before)), flush=True)
        start = time.monotonic()
        iteration = 0
        while True:
            iteration += 1
            final = iteration >= args.iterations and time.monotonic() - start >= args.seconds
            sample = final or iteration % args.sample_every < len(inputs)
            step(iteration, sample)
            if sample:
                torch.cuda.synchronize()
                after = resources()
                assert after["gpu_live_bytes"] == before["gpu_live_bytes"], (before, after)
                print(json.dumps(dict(iteration=iteration, elapsed_s=time.monotonic() - start, **after)), flush=True)
            if final:
                break


if __name__ == "__main__":
    main()
