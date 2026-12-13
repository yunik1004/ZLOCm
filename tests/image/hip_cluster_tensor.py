"""Verify masked tensor loads, independent stores, and per-workgroup completion."""

import ctypes as ct
import sys

from hip_cluster import (
    Attribute, LaunchConfig, call, copy_from_device, device_buffer, launch_and_wait, load_kernels, pointer, uint,
)


def run(path):
    module, (kernel,) = load_kernels(path, b"cluster_tensor")

    groups, words_per_group = 4, 10
    source_host = (uint * 16)(*(1000 + i for i in range(16)))
    output_host = (uint * (groups * words_per_group))()
    source, output = device_buffer(source_host), device_buffer(output_host)
    copy_types = [pointer, pointer, ct.c_size_t, ct.c_int]
    call("hipMemcpy", copy_types, source, ct.cast(source_host, pointer), ct.sizeof(source_host), 1)

    mask, requesters, lds_offset = uint(), uint(), uint()
    args = (pointer * 5)(*(ct.addressof(value) for value in [source, output, mask, requesters, lds_offset]))
    attr = Attribute(id=4)
    attr.value.cluster[:] = [2, 1, 1]
    cfg = LaunchConfig(grid=(groups, 1, 1), attributes=ct.pointer(attr), num_attrs=1)
    unchanged = [0xA5A5A5A5] * 8
    received = source_host[:4] + source_host[8:12]
    for threads, offset in [(32, 0), (640, 0), (640, 32768)]:
        cfg.block[:] = [threads, 1, 1]
        cfg.shared = (offset + 64) * ct.sizeof(uint)
        lds_offset.value = offset
        for selected, issuing, receivers in [(3, 3, 3), (3, 1, 1), (0, 3, 3), (2, 1, 0)]:
            mask.value, requesters.value = selected, issuing
            call("hipMemset", [pointer, ct.c_int, ct.c_size_t], output, 0, ct.sizeof(output_host))
            launch_and_wait(cfg, kernel, args)
            copy_from_device(output_host, output)
            expect = []
            for group in range(groups):
                bit = 1 << (group % 2)
                expect.extend(received if bit & receivers else unchanged)
                expect.extend([4 if bit & issuing else 5, 5])
            assert list(output_host) == expect, (threads, offset, selected, issuing, list(output_host), expect)

    for allocation in [source, output]:
        call("hipFree", [pointer], allocation)
    call("hipModuleUnload", [pointer], module)
    print("gfx1250 tensor DMA: masked loads, unmasked stores and completion in all three LDS layouts")


if __name__ == "__main__":
    run(sys.argv[1])
