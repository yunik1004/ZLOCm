"""Launch the compiled tests/data/kernels/cluster.ll fixture on gfx1250."""

import ctypes as ct
import os
import sys


class AttributeValue(ct.Union):
    _fields_ = [
        ("cluster", ct.c_uint32 * 3), ("cooperative", ct.c_int), ("alignment", ct.c_uint64), ("pad", ct.c_byte * 64)
    ]


class Attribute(ct.Structure):
    _fields_ = [("id", ct.c_uint32), ("value", AttributeValue)]


class LaunchConfig(ct.Structure):
    _fields_ = [
        ("grid", ct.c_uint32 * 3),
        ("block", ct.c_uint32 * 3),
        ("shared", ct.c_uint32),
        ("stream", ct.c_void_p),
        ("attributes", ct.POINTER(Attribute)),
        ("num_attrs", ct.c_uint32),
    ]


class KernelNodeParams(ct.Structure):
    _fields_ = [
        ("block", ct.c_uint32 * 3),
        ("extra", ct.c_void_p),
        ("function", ct.c_void_p),
        ("grid", ct.c_uint32 * 3),
        ("args", ct.c_void_p),
        ("shared", ct.c_uint32),
    ]


HIP = ct.CDLL("libamdhip64.so.7")
pointer, uint = ct.c_void_p, ct.c_uint32
pointers = ct.POINTER(pointer)
launch_types = [ct.POINTER(LaunchConfig), pointer, pointers, pointers]


def call(name, types, *args, expect=0):
    api = getattr(HIP, name)
    api.argtypes = types
    api.restype = ct.c_uint32
    result = api(*args)
    assert result == expect, (name, result, expect)


def load_kernels(path, *names):
    call("hipSetDevice", [ct.c_int], 0)
    module = pointer()
    call("hipModuleLoad", [pointers, ct.c_char_p], ct.byref(module), os.fsencode(path))
    kernels = []
    for name in names:
        kernel = pointer()
        call("hipModuleGetFunction", [pointers, pointer, ct.c_char_p], ct.byref(kernel), module, name)
        kernels.append(kernel)
    return module, kernels


def device_buffer(storage):
    device = pointer()
    call("hipMalloc", [pointers, ct.c_size_t], ct.byref(device), ct.sizeof(storage))
    return device


def copy_from_device(storage, device, size=None):
    if size is None:
        size = ct.sizeof(storage)
    call("hipMemcpy", [pointer, pointer, ct.c_size_t, ct.c_int], ct.cast(storage, pointer), device, size, 2)


def launch_and_wait(config, kernel, args):
    call("hipDrvLaunchKernelEx", launch_types, ct.byref(config), kernel, args, None)
    call("hipDeviceSynchronize", [])


def run(path, dynamic=False):
    module, (kernel,) = load_kernels(path, b"cluster_exchange")
    threads = 4 * 64
    data = (uint * threads)()
    size = ct.sizeof(data)
    output, seen = pointer(), pointer()
    for value in [output, seen]:
        call("hipMalloc", [pointers, ct.c_size_t], ct.byref(value), size)
        call("hipMemset", [pointer, ct.c_int, ct.c_size_t], value, -1, size)
    peer_mask, width, height = uint(64), uint(4), uint(1)
    args = (pointer * 5)(*(ct.addressof(value) for value in [output, seen, peer_mask, width, height]))
    attr = Attribute(id=4)
    cfg = LaunchConfig(grid=(4, 1, 1), block=(64, 1, 1), attributes=ct.pointer(attr), num_attrs=1)
    arg_types = launch_types

    attr.value.cluster[:] = [0, 1, 1]
    call("hipDrvLaunchKernelEx", arg_types, ct.byref(cfg), kernel, args, None, expect=9)
    attr.value.cluster[:] = [2, 1, 1]
    cfg.grid[0] = 3
    call("hipDrvLaunchKernelEx", arg_types, ct.byref(cfg), kernel, args, None, expect=1054)
    cfg.grid[0] = 4

    if not dynamic:
        attr.value.cluster[:] = [4, 1, 1]
        call("hipDrvLaunchKernelEx", arg_types, ct.byref(cfg), kernel, args, None, expect=1054)

    def check_words(shape):
        for value, xor_mask in [(output, 1), (seen, peer_mask.value | 1)]:
            call("hipMemcpy", [pointer, pointer, ct.c_size_t, ct.c_int], ct.cast(data, pointer), value, size, 2)
            assert list(data) == [i ^ xor_mask for i in range(threads)], (shape, xor_mask, list(data)[:16])

    def clear():
        for value in [output, seen]:
            call("hipMemset", [pointer, ct.c_int, ct.c_size_t], value, -1, size)

    def launch(shape, grid, peer, direct=False):
        attr.value.cluster[:] = shape
        cfg.grid[:] = grid
        width.value, height.value = grid[:2]
        peer_mask.value = peer * 64
        clear()
        if direct:
            call("hipLaunchKernelExC", arg_types[:-1], ct.byref(cfg), kernel, args)
        else:
            call("hipDrvLaunchKernelEx", arg_types, ct.byref(cfg), kernel, args, None)
        call("hipDeviceSynchronize", [])
        check_words(shape)

    launch((2, 1, 1), (4, 1, 1), 1)
    if dynamic:
        launch((4, 1, 1), (4, 1, 1), 2, direct=True)
        launch((2, 2, 1), (2, 2, 1), 2)
        launch((2, 1, 2), (2, 1, 2), 2)
        launch((2, 1, 1), (4, 1, 1), 1)
    else:
        # The driver defers checking shape, and both APIs ignore it after an enabled cooperative attribute.
        attrs = (Attribute * 2)(Attribute(id=4), Attribute(id=2))
        attrs[0].value.cluster[:] = [0, 1, 1]
        attrs[1].value.cooperative = 1
        cfg.attributes, cfg.num_attrs = attrs, len(attrs)
        call("hipLaunchKernelExC", arg_types[:-1], ct.byref(cfg), kernel, args, expect=9)
        clear()
        call("hipDrvLaunchKernelEx", arg_types, ct.byref(cfg), kernel, args, None)
        call("hipDeviceSynchronize", [])
        check_words((2, 1, 1))

        attrs[0], attrs[1] = Attribute(id=2), Attribute(id=4)
        attrs[0].value.cooperative = 1
        stream, graph, executable = pointer(), pointer(), pointer()
        clear()
        call("hipStreamCreateWithFlags", [pointers, uint], ct.byref(stream), 1)
        cfg.stream = stream
        call("hipStreamBeginCapture", [pointer, ct.c_int], stream, 0)
        call("hipLaunchKernelExC", arg_types[:-1], ct.byref(cfg), kernel, args)
        call("hipStreamEndCapture", [pointer, pointers], stream, ct.byref(graph))
        call("hipGraphInstantiateWithFlags", [pointers, pointer, ct.c_ulonglong], ct.byref(executable), graph, 0)
        call("hipGraphLaunch", [pointer, pointer], executable, stream)
        call("hipStreamSynchronize", [pointer], stream)
        check_words((2, 1, 1))
        call("hipGraphExecDestroy", [pointer], executable)
        call("hipGraphDestroy", [pointer], graph)
        call("hipStreamDestroy", [pointer], stream)

    for value in [output, seen]:
        call("hipFree", [pointer], value)
    call("hipModuleUnload", [pointer], module)
    geometry = "launch-selected (2x1x1, 4x1x1, 2x2x1, 2x1x2, 2x1x1)" if dynamic else "fixed (2x1x1)"
    print(f"gfx1250 cluster: {geometry}, {threads} exchanged words per launch verified")


def run_cooperative(path):
    module, (split, indices, static_large) = load_kernels(
        path, b"cluster_split", b"cluster_indices", b"cluster_static_large"
    )
    group_size, early_exit, lds_offset = uint(640), uint(), uint()
    count = group_size.value * 16
    data = (uint * count)()
    size = ct.sizeof(data)
    output, seen = pointer(), pointer()
    for value in [output, seen]:
        call("hipMalloc", [pointers, ct.c_size_t], ct.byref(value), size)
    args = (pointer * 5)(*(ct.addressof(value) for value in [output, seen, group_size, early_exit, lds_offset]))
    index_args = (pointer * 2)(ct.addressof(output), ct.addressof(group_size))
    attr = Attribute(id=4)
    attr.value.cluster[:] = [2, 1, 1]
    cfg = LaunchConfig(grid=(4, 1, 1), block=(640, 1, 1), attributes=ct.pointer(attr), num_attrs=1)

    def read(buffer, n):
        call("hipMemcpy", [pointer, pointer, ct.c_size_t, ct.c_int], ct.cast(data, pointer), buffer, n * 4, 2)
        return list(data[:n])

    cfg.grid[0] = 4096
    call("hipDrvLaunchKernelEx", launch_types, ct.byref(cfg), indices, index_args, None, expect=720)
    cfg.grid[0] = 4
    cfg.shared = 320 * 1024 + 1
    call("hipDrvLaunchKernelEx", launch_types, ct.byref(cfg), indices, index_args, None, expect=1)
    # Full LDS allocation per block is allowed even when the cluster's aggregate exceeds one block's capacity.
    cfg.shared = 56 * 1024
    call("hipDrvLaunchKernelEx", launch_types, ct.byref(cfg), indices, index_args, None)
    call("hipDeviceSynchronize", [])
    assert read(output, 4 * group_size.value) == list(range(4 * group_size.value))
    cfg.shared = 0
    call("hipDrvLaunchKernelEx", launch_types, ct.byref(cfg), static_large, index_args, None)
    call("hipDeviceSynchronize", [])
    assert read(output, 4 * group_size.value) == [i ^ 1 for i in range(4 * group_size.value)]

    largest_offset = 320 * 1024 // 4 - group_size.value
    cases = [(4, 2, 0, 0), (4, 2, 1, 0), (4, 2, 1, 32768), (16, 16, 1, largest_offset)]
    def configure(groups, shape, early, offset):
        cfg.grid[0] = groups
        attr.value.cluster[0] = shape
        early_exit.value = early
        lds_offset.value = offset
        cfg.shared = (offset + group_size.value) * 4

    def check_exchange(groups, shape, early):
        words = groups * group_size.value
        assert read(output, words) == [i ^ 1 for i in range(words)]
        expected = [
            0xffffffff if group & early else (group ^ 1) * group_size.value + (lane ^ 1)
            for group in range(groups)
            for lane in range(group_size.value)
        ]
        test = read(seen, words)
        assert test == expected, (groups, shape, early, test[:16], expected[:16])

    def launch_split():
        for value in [output, seen]:
            call("hipMemsetAsync", [pointer, ct.c_int, ct.c_size_t, pointer], value, -1, size, cfg.stream)
        call("hipDrvLaunchKernelEx", launch_types, ct.byref(cfg), split, args, None)

    for groups, shape, early, offset in cases:
        configure(groups, shape, early, offset)
        launch_split()
        call("hipDeviceSynchronize", [])
        check_exchange(groups, shape, early)

    masked = pointer()
    mask = uint(0x0f)
    call("hipExtStreamCreateWithCUMask", [pointers, uint, ct.POINTER(uint)], ct.byref(masked), 1, ct.byref(mask))
    cfg.stream = masked
    group_size.value = cfg.block[0] = 32
    configure(256, 2, 0, 32768)
    call("hipDrvLaunchKernelEx", launch_types, ct.byref(cfg), split, args, None, expect=720)
    configure(4, 2, 0, 32768)
    launch_split()
    call("hipStreamSynchronize", [pointer], masked)
    check_exchange(4, 2, 0)
    call("hipStreamDestroy", [pointer], masked)

    stream, graph, clone = pointer(), pointer(), pointer()
    call("hipStreamCreateWithFlags", [pointers, uint], ct.byref(stream), 1)
    cfg.stream = stream
    group_size.value = cfg.block[0] = 640
    groups, shape, early, offset = cases[-1]
    configure(groups, shape, early, offset)
    call("hipStreamBeginCapture", [pointer, ct.c_int], stream, 0)
    launch_split()
    call("hipStreamEndCapture", [pointer, pointers], stream, ct.byref(graph))
    num_nodes = ct.c_size_t()
    node_types = [pointer, pointers, ct.POINTER(ct.c_size_t)]
    call("hipGraphGetNodes", node_types, graph, None, ct.byref(num_nodes))
    nodes = (pointer * num_nodes.value)()
    call("hipGraphGetNodes", node_types, graph, nodes, ct.byref(num_nodes))
    nodes_by_type = {}
    for node in nodes:
        kind = uint()
        call("hipGraphNodeGetType", [pointer, ct.POINTER(uint)], node, ct.byref(kind))
        nodes_by_type.setdefault(kind.value, []).append(node)
    assert set(nodes_by_type) == {0, 2}
    assert len(nodes_by_type[2]) == 2
    kernel_node, = nodes_by_type[0]
    params = KernelNodeParams()
    call("hipGraphKernelNodeGetParams", [pointer, ct.POINTER(KernelNodeParams)], kernel_node, ct.byref(params))
    assert params.function == split.value
    assert list(params.grid) == list(cfg.grid)
    assert list(params.block) == list(cfg.block)
    assert params.shared == cfg.shared
    call("hipGraphClone", [pointers, pointer], ct.byref(clone), graph)
    first, second = pointer(), pointer()
    for source, executable in [(graph, first), (clone, second)]:
        call("hipGraphInstantiateWithFlags", [pointers, pointer, ct.c_ulonglong], ct.byref(executable), source, 0)
        call("hipGraphDestroy", [pointer], source)
    call("hipModuleUnload", [pointer], module)
    for executable in [first, second, first]:
        call("hipMemsetAsync", [pointer, ct.c_int, ct.c_size_t, pointer], output, 0, size, stream)
        call("hipGraphLaunch", [pointer, pointer], executable, stream)
        call("hipStreamSynchronize", [pointer], stream)
        check_exchange(groups, shape, early)
    for executable in [first, second]:
        call("hipGraphExecDestroy", [pointer], executable)
    call("hipStreamDestroy", [pointer], stream)
    for value in [output, seen]:
        call("hipFree", [pointer], value)
    print("gfx1250 cooperative clusters: split barriers, early exits, full LDS, CU masks, and three graph replays verified")


if __name__ == "__main__":
    run(sys.argv[1])
    if len(sys.argv) > 2:
        run(sys.argv[2], dynamic=True)
    if len(sys.argv) > 3:
        run_cooperative(sys.argv[3])
