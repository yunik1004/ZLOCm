"""Check same-entry subroutines with fused, cooperative and global LDS clusters."""

import ctypes as ct
import sys

from hip_cluster import (
    Attribute, LaunchConfig, call, copy_from_device, device_buffer, launch_and_wait, load_kernels, pointer, uint,
)


def run(path):
    module, (kernel,) = load_kernels(path, b"cluster_local_call")
    groups = 4
    data = (uint * (groups * 640))()
    output = device_buffer(data)
    threads, lds_offset = uint(), uint()
    args = (pointer * 3)(*(ct.addressof(value) for value in [output, threads, lds_offset]))
    attr = Attribute(id=4)
    attr.value.cluster[:] = [2, 1, 1]
    cfg = LaunchConfig(grid=(groups, 1, 1), attributes=ct.pointer(attr), num_attrs=1)

    for workgroup, offset in [(64, 0), (640, 0), (640, 32768)]:
        threads.value, lds_offset.value = workgroup, offset
        cfg.block[:] = [workgroup, 1, 1]
        cfg.shared = (offset + workgroup) * ct.sizeof(uint)
        call("hipMemset", [pointer, ct.c_int, ct.c_size_t], output, -1, ct.sizeof(data))
        launch_and_wait(cfg, kernel, args)
        words = groups * workgroup
        copy_from_device(data, output, words * ct.sizeof(uint))
        expected = [
            2 * (group * workgroup + (lane ^ 1) + group % 2)
            for group in range(groups)
            for lane in range(workgroup)
        ]
        assert data[:words] == expected, (workgroup, offset, data[:16], expected[:16])

    call("hipFree", [pointer], output)
    call("hipModuleUnload", [pointer], module)
    print("gfx1250 cluster local calls: both return addresses and per-workgroup LDS and cluster state verified")


if __name__ == "__main__":
    run(sys.argv[1])
