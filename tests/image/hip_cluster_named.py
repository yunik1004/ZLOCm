"""Check split named barriers owned separately by each clustered workgroup."""

import ctypes as ct
import sys

from hip_cluster import (
    Attribute, LaunchConfig, call, copy_from_device, device_buffer, launch_and_wait, load_kernels, pointer, uint,
)


def run(path):
    module, (kernel, leave) = load_kernels(path, b"cluster_named", b"cluster_named_leave")
    groups, threads = 4, 64
    result = (uint * (groups * threads))()
    state = (uint * (6 * groups * threads))()
    raw, first = device_buffer(state), device_buffer(result)
    offset = uint()
    args = (pointer * 3)(*(ct.addressof(value) for value in [raw, first, offset]))
    attr = Attribute(id=4)
    attr.value.cluster[:] = [2, 1, 1]
    cfg = LaunchConfig(grid=(groups, 1, 1), block=(threads, 1, 1), attributes=ct.pointer(attr), num_attrs=1)

    def read(buffer):
        copy_from_device(result, buffer)
        return list(result)

    for placement in (0, 32768):
        offset.value = placement
        cfg.shared = (placement + threads) * ct.sizeof(uint)
        for allocation in [raw, first]:
            call("hipMemset", [pointer, ct.c_int, ct.c_size_t], allocation, -1, ct.sizeof(result))
        launch_and_wait(cfg, kernel, args)
        assert read(raw) == [i ^ 32 for i in range(groups * threads)]
        first_lanes = read(first)
        for group in range(groups):
            wave0, wave1 = first_lanes[group * threads], first_lanes[group * threads + 32]
            assert sorted([wave0, wave1]) == [0, 1], (group, wave0, wave1)
            assert first_lanes[group * threads:(group + 1) * threads] == [wave0] * 32 + [wave1] * 32

    for workgroup, lds_bytes in [(32, 0), (64, 0), (64, 132 * 1024)]:
        cfg.block[:] = [workgroup, 1, 1]
        cfg.shared = lds_bytes
        count = groups * workgroup
        width, plane = uint(workgroup), uint(count)
        leave_args = (pointer * 3)(*(ct.addressof(value) for value in [raw, width, plane]))
        call("hipMemset", [pointer, ct.c_int, ct.c_size_t], raw, -1, ct.sizeof(state))
        launch_and_wait(cfg, leave, leave_args)
        copy_from_device(state, raw, 6 * count * ct.sizeof(uint))
        expected = [0, 0xFFFFFFFF, 0, 1, 0, 0]
        if workgroup == 64:
            active = 1 << 24 | 1  # Four named barriers and a valid workgroup.
            expected = [active | 0x10020, 0xFFFFFFFF, active | 0x10, 1, active, 0]
        for part, value in enumerate(expected):
            actual = list(state[part * count:(part + 1) * count])
            target = [value] * count
            if part == 1 and workgroup == 64:
                target = ([value] * 32 + [0] * 32) * groups
            assert actual == target, (workgroup, lds_bytes, part, actual[:64], target[:64])

    for allocation in [raw, first]:
        call("hipFree", [pointer], allocation)
    call("hipModuleUnload", [pointer], module)
    print("gfx1250 split named barriers: split arrival, calls, leave completion and exact state snapshots verified")


if __name__ == "__main__":
    run(sys.argv[1])
