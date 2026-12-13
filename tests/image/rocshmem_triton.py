"""Check PyTorch's rocSHMEM allocator and Triton puts with one or two local PEs."""

from datetime import timedelta
from os import environ
from pathlib import Path
from tempfile import TemporaryDirectory

import torch
import torch.distributed as dist
import torch.distributed._symmetric_memory as symm
import triton
import triton.language as tl
from torch.distributed._symmetric_memory._rocshmem_triton import (
    RocshmemLibFinder,
    my_pe,
    n_pes,
    put,
    requires_rocshmem,
)


@requires_rocshmem
@triton.jit
def peer(output):
    tl.store(output, my_pe())
    tl.store(output + 1, n_pes())


@requires_rocshmem
@triton.jit
def transfer(output, source, size: tl.constexpr):
    put(output, source, size, n_pes() - 1 - my_pe())


def main():
    pe = int(environ.get("RANK", "0"))
    pes = int(environ.get("WORLD_SIZE", "1"))
    device = torch.device("cuda", int(environ.get("LOCAL_RANK", "0")) % torch.cuda.device_count())
    torch.cuda.set_device(device)
    arch = torch.cuda.get_device_properties(device).gcnArchName.split(":")[0]
    bitcode = Path(RocshmemLibFinder.find_device_library())
    assert bitcode.name == f"librocshmem_device_{arch}.bc"
    assert symm.is_nvshmem_available()
    symm.set_backend("NVSHMEM")

    with TemporaryDirectory() as directory:
        store = f"file://{directory}/group" if pes == 1 else "env://"
        dist.init_process_group(
            "gloo", init_method=store, rank=pe, world_size=pes, timeout=timedelta(seconds=60)
        )
        try:
            size = 243
            source = symm.empty(size, dtype=torch.int32, device=device)
            output = symm.empty(size, dtype=torch.int32, device=device)
            symm.rendezvous(source, dist.group.WORLD)
            symm.rendezvous(output, dist.group.WORLD)
            peer_pe = pes - 1 - pe
            values = [pe * 100000 + i * 73 + 38 for i in range(size)]
            expected = [peer_pe * 100000 + i * 73 + 38 for i in range(size)]
            source.copy_(torch.tensor(values, dtype=torch.int32))
            output.fill_(-1)

            rank_and_size = torch.empty(2, device=device, dtype=torch.int32)
            peer[(1,)](rank_and_size, num_warps=4)
            assert rank_and_size.cpu().tolist() == [pe, pes]
            dist.barrier()

            transfer[(1,)](output, source, size, num_warps=4)
            torch.cuda.synchronize()
            dist.barrier()
            assert output.cpu().tolist() == expected
            print(f"rocSHMEM Triton: rank {pe} of {pes} verified {size} words from {peer_pe}")
        finally:
            dist.destroy_process_group()


if __name__ == "__main__":
    main()
