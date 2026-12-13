"""Check split ordinary workgroup barriers and early wave retirement in a cluster."""

import ctypes as ct
import sys

from hip_cluster import (
    Attribute, LaunchConfig, call, copy_from_device, device_buffer, launch_and_wait, load_kernels, pointer, pointers, uint,
)


def run(path):
    module, (workgroup, single_wave, query, ordinary) = load_kernels(
        path, b"cluster_workgroup_first", b"cluster_single_wave_first", b"cluster_workgroup_query",
        b"cluster_ordinary_split"
    )
    groups = 4
    result = (uint * (96 * groups))()
    output, flags = device_buffer(result), device_buffer(result)
    attr = Attribute(id=4)
    attr.value.cluster[:] = [2, 1, 1]
    cfg = LaunchConfig(grid=(groups, 1, 1), attributes=ct.pointer(attr), num_attrs=1)
    # ISFIRST in bit 31, then one arrival, two members, and a valid workgroup in the next generation.
    waves = [0x80010021] * 32 + [0] * 32 + [99] * 32
    split = [18] * 32 + [17] * 32 + [99] * 32
    cases = [
        (single_wave, 32, 0, [output], [0] * 32),
        (workgroup, 65, 0, [output, flags, uint(65)], waves[:65]),
        (workgroup, 96, 0, [output, flags, uint(96)], waves),
        (workgroup, 96, 132 * 1024, [output, flags, uint(96)], waves),
        (query, 32, 0, [output, uint(32)], [0] * 32),
        (query, 64, 0, [output, uint(64)], [0x21] * 64),
        (ordinary, 65, 0, [output, flags, uint(65)], split[:65]),
        (ordinary, 96, 132 * 1024, [output, flags, uint(96)], split),
    ]
    for kernel, size, lds, values, words in cases:
        args = (pointer * len(values))(*(ct.addressof(value) for value in values))
        cfg.block[:] = [size, 1, 1]
        cfg.shared = lds
        expected = words * groups
        for _ in range(3):
            call("hipMemset", [pointer, ct.c_int, ct.c_size_t], output, -1, ct.sizeof(result))
            call("hipMemset", [pointer, ct.c_int, ct.c_size_t], flags, 0, ct.sizeof(result))
            launch_and_wait(cfg, kernel, args)
            copy_from_device(result, output, len(expected) * ct.sizeof(uint))
            actual = result[:len(expected)]
            assert actual == expected, (size, lds, actual[:size], expected[:size])

    # Cluster launches require every workgroup to contain the full block size.
    count = 3 * 96 + 33
    block_size = uint(96)
    args = (pointer * 3)(ct.addressof(output), ct.addressof(flags), ct.addressof(block_size))
    call("hipExtModuleLaunchKernel",
         [pointer, uint, uint, uint, uint, uint, uint, ct.c_size_t, pointer, pointers, pointers, pointer, pointer, uint],
         workgroup, count, 1, 1, 96, 1, 1, 0, None, args, None, None, None, 0, expect=1054)

    for device in [output, flags]:
        call("hipFree", [pointer], device)
    call("hipModuleUnload", [pointer], module)
    print("gfx1250 workgroup barriers: split arrivals, first-signal SCC, barrier queries and wave retirement verified")


if __name__ == "__main__":
    run(sys.argv[1])
