"""Check gfx1250 function calls with per-workgroup LDS and nested split-barrier waits."""

import ctypes as ct
import sys

from hip_cluster import (
    Attribute, LaunchConfig, call, copy_from_device, device_buffer, launch_and_wait, load_kernels, pointer, uint,
)


def run(path):
    module, (read_lds, nested) = load_kernels(path, b"cluster_callable", b"cluster_nested")
    groups = 4
    data = (uint * (groups * 640))()
    output, seen = device_buffer(data), device_buffer(data)

    attr = Attribute(id=4)
    attr.value.cluster[:] = [2, 1, 1]
    cfg = LaunchConfig(grid=(groups, 1, 1), attributes=ct.pointer(attr), num_attrs=1)

    def launch(kernel, values):
        args = (pointer * len(values))(*(ct.addressof(value) for value in values))
        launch_and_wait(cfg, kernel, args)

    def read(device, words):
        copy_from_device(data, device, words * ct.sizeof(uint))
        return data[:words]

    for workgroup, offset in [(64, 0), (640, 0), (640, 32768)]:
        cfg.block[:] = [workgroup, 1, 1]
        cfg.shared = (offset + workgroup) * 4
        call("hipMemset", [pointer, ct.c_int, ct.c_size_t], output, -1, ct.sizeof(data))
        launch(read_lds, [output, uint(workgroup), uint(offset)])
        expect = [group * workgroup + (lane ^ 1) + group % 2 for group in range(groups) for lane in range(workgroup)]
        received = read(output, len(expect))
        assert received == expect, (workgroup, offset, received[:16], expect[:16])

    cfg.block[:] = [64, 1, 1]
    cfg.shared = 0
    count = 64 * groups
    expect = [((lane ^ 64) + offset) ^ 42 for offset in [1000, 20000] for lane in range(count)]
    for _ in range(3):
        for device in [output, seen]:
            call("hipMemset", [pointer, ct.c_int, ct.c_size_t], device, -1, ct.sizeof(data))
        launch(nested, [output, seen, uint(count)])
        received = read(seen, len(expect))
        assert received == expect, [
            (i, received[i], value) for i, value in enumerate(expect) if received[i] != value
        ][:16]

    for device in [output, seen]:
        call("hipFree", [pointer], device)
    call("hipModuleUnload", [pointer], module)
    print("gfx1250 cluster calls: per-workgroup LDS with three backings and two nested wait generations verified")


if __name__ == "__main__":
    run(sys.argv[1])
