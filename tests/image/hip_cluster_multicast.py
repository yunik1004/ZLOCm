"""Check receiving and non-receiving gfx1250 workgroups with three LDS layouts."""

import ctypes as ct
import sys

from hip_cluster import (
    Attribute, LaunchConfig, call, copy_from_device, device_buffer, launch_and_wait, load_kernels, pointer, uint,
)


def run(path):
    module, (lds_load, register_load) = load_kernels(path, b"cluster_multicast", b"cluster_multicast_registers")

    tile_bytes, groups = 1024, 4
    source_bytes = bytes((i * 17 + 3) & 255 for i in range(tile_bytes))
    source_host = (ct.c_uint8 * tile_bytes).from_buffer_copy(source_bytes)
    output_host = (ct.c_uint8 * (groups * tile_bytes))()
    source, output = device_buffer(source_host), device_buffer(output_host)
    copy_types = [pointer, pointer, ct.c_size_t, ct.c_int]
    call("hipMemcpy", copy_types, source, ct.cast(source_host, pointer), ct.sizeof(source_host), 1)

    unchanged = bytes([0xA5]) * tile_bytes
    lds_received, register_received = bytearray(source_bytes), bytearray(source_bytes)
    for offset in range(0, tile_bytes, 32):
        lds_received[offset + 1:offset + 4] = unchanged[:3]
        register_received[offset + 4:offset + 8] = unchanged[:4]
    mask, requesters, lds_offset = uint(), uint(), uint()
    args = (pointer * 5)(*(ct.addressof(value) for value in [source, output, mask, requesters, lds_offset]))
    attr = Attribute(id=4)
    attr.value.cluster[:] = [2, 1, 1]
    cfg = LaunchConfig(grid=(groups, 1, 1), attributes=ct.pointer(attr), num_attrs=1)

    for threads, offset in [(32, 0), (640, 0), (640, 128 * 1024)]:
        cfg.block[:] = [threads, 1, 1]
        cfg.shared = offset + tile_bytes
        lds_offset.value = offset
        # Both request, one requests under early timeout, zero mask, and a requester outside the mask.
        for selected, issuing, receivers in [(3, 3, 3), (0x10003, 1, 1), (0, 3, 3), (0x10002, 1, 0)]:
            mask.value, requesters.value = selected, issuing
            for kernel, received in [(lds_load, lds_received), (register_load, register_received)]:
                call("hipMemset", [pointer, ct.c_int, ct.c_size_t], output, 0, ct.sizeof(output_host))
                launch_and_wait(cfg, kernel, args)
                copy_from_device(output_host, output)
                expected = b"".join(received if receivers & (1 << (g % 2)) else unchanged for g in range(groups))
                assert bytes(output_host) == expected, (threads, offset, selected, issuing, kernel)

    cfg = LaunchConfig(grid=(groups, 1, 1), block=(32, 1, 1))
    mask.value, requesters.value = 0x10002, 1
    launch_and_wait(cfg, register_load, args)
    copy_from_device(output_host, output)
    assert bytes(output_host) == (bytes(register_received) + unchanged) * (groups // 2)

    for allocation in [source, output]:
        call("hipFree", [pointer], allocation)
    call("hipModuleUnload", [pointer], module)
    print("gfx1250 multicast loads verified for LDS and VGPRs, including unclustered VGPR loads")


if __name__ == "__main__":
    run(sys.argv[1])
