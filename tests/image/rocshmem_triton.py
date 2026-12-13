"""Check PyTorch's one-PE rocSHMEM allocator and Triton device operations."""

from datetime import timedelta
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
    put(output, source, size, my_pe())


def main():
    device = torch.device("cuda:0")
    torch.cuda.set_device(device)
    arch = torch.cuda.get_device_properties(device).gcnArchName.split(":")[0]
    bitcode = Path(RocshmemLibFinder.find_device_library())
    assert bitcode.name == f"librocshmem_device_{arch}.bc"
    assert symm.is_nvshmem_available()
    symm.set_backend("NVSHMEM")

    with TemporaryDirectory() as directory:
        dist.init_process_group(
            "gloo", init_method=f"file://{directory}/group", rank=0, world_size=1, timeout=timedelta(seconds=30)
        )
        try:
            size = 243
            source = symm.empty(size, dtype=torch.int32, device=device)
            output = symm.empty(size, dtype=torch.int32, device=device)
            symm.rendezvous(source, dist.group.WORLD)
            symm.rendezvous(output, dist.group.WORLD)
            expected = [i * 73 + 38 for i in range(size)]
            source.copy_(torch.tensor(expected, dtype=torch.int32))
            output.fill_(-1)

            rank_and_size = torch.empty(2, device=device, dtype=torch.int32)
            peer[(1,)](rank_and_size, num_warps=4)
            assert rank_and_size.cpu().tolist() == [0, 1]

            transfer[(1,)](output, source, size, num_warps=4)
            torch.cuda.synchronize()
            assert output.cpu().tolist() == expected
            print(f"rocSHMEM Triton: rank 0 of 1 and {size} copied words verified")
        finally:
            dist.destroy_process_group()


if __name__ == "__main__":
    main()
