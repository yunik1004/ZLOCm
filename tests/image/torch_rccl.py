"""zlocm's RCCL (on NCCL) under torch.distributed, one rank on device 0: every collective of one rank is a copy.
Needs NCCL (the nvidia-nccl-cu13 wheel in the environment, or ZLOCM_NCCL)."""
import os

import torch
import torch.distributed as dist

os.environ.setdefault("MASTER_ADDR", "127.0.0.1")
os.environ.setdefault("MASTER_PORT", "29517")
dist.init_process_group("nccl", rank=0, world_size=1, device_id=torch.device("cuda:0"))
n = 1 << 20
for dtype in (torch.float32, torch.bfloat16, torch.int32):
    want = torch.arange(n, device="cuda").to(dtype)
    x = want.clone()
    dist.all_reduce(x)
    assert torch.equal(x, want), ("all_reduce", dtype)
    dist.broadcast(x, src=0)
    assert torch.equal(x, want), ("broadcast", dtype)
    out = torch.empty_like(x)
    dist.all_gather_into_tensor(out, x)
    assert torch.equal(out, want), ("all_gather", dtype)
    out.zero_()
    dist.reduce_scatter_tensor(out, x, op=dist.ReduceOp.MAX)
    assert torch.equal(out, want), ("reduce_scatter", dtype)
    out.zero_()
    dist.all_to_all_single(out, x)
    assert torch.equal(out, want), ("all_to_all", dtype)
    part = torch.empty(n // 2, device="cuda", dtype=dtype)
    dist.all_to_all_single(part, x[: n // 2], output_split_sizes=[n // 2], input_split_sizes=[n // 2])
    assert torch.equal(part, want[: n // 2]), ("all_to_all_v", dtype)
    stream = torch.cuda.Stream()
    with torch.cuda.stream(stream):
        small = want[:257].clone()
        work = dist.all_reduce(small, op=dist.ReduceOp.MAX, async_op=True)
        work.wait()
    stream.synchronize()
    assert torch.equal(small, want[:257]), ("async all_reduce", dtype)
    print(dtype, "ok", flush=True)
dist.barrier()
dist.destroy_process_group()
print("rccl one rank ok")
