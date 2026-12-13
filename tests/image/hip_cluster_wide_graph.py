"""Exercise independent cooperative cluster scratch in explicit and nested HIP graphs."""

import ctypes as ct
import sys

from hip_cluster import KernelNodeParams, call, load_kernels, pointer, pointers, uint
from hip_cluster_explicit_graph import add, check_cluster, instantiate, make_graph, params_pointer, set_cluster


def stream(mask=None):
    result = pointer()
    if mask is None:
        call("hipStreamCreateWithFlags", [pointers, uint], ct.byref(result), 1)
    else:
        call("hipExtStreamCreateWithCUMask", [pointers, uint, ct.POINTER(uint)], ct.byref(result), 1, ct.byref(mask))
    return result


class Exchange:
    def __init__(self, words=1024):
        self.data = (uint * words)()
        self.size = ct.sizeof(self.data)
        self.output, self.seen = pointer(), pointer()
        for out in self.output, self.seen:
            call("hipMalloc", [pointers, ct.c_size_t], ct.byref(out), self.size)

    def params(self, function, groups, early, offset, width=64):
        values = [self.output, self.seen, uint(width), uint(early), uint(offset)]
        arguments = (pointer * 5)(*(ct.addressof(value) for value in values))
        params = KernelNodeParams(block=(width, 1, 1), function=function, grid=(groups, 1, 1),
                                  args=ct.cast(arguments, pointer), shared=(offset + width) * 4)
        return params, (arguments, values)

    def run(self, executable, on):
        for out in self.output, self.seen:
            call("hipMemsetAsync", [pointer, ct.c_int, ct.c_size_t, pointer], out, -1, self.size, on)
        call("hipGraphLaunch", [pointer, pointer], executable, on)

    def check(self, on, groups, early, width=64, suffix=False):
        call("hipStreamSynchronize", [pointer], on)
        size = groups * width
        for out, want in [(self.output, [i ^ 1 for i in range(size)]),
                          (self.seen, [0xffffffff if g & early else (g ^ 1) * width + (i ^ 1)
                                       for g in range(groups) for i in range(width)])]:
            call("hipMemcpy", [pointer, pointer, ct.c_size_t, ct.c_int], ct.cast(self.data, pointer), out, self.size, 2)
            assert list(self.data[:size]) == want
            rest = self.data[size:]
            if suffix and out is self.seen:
                assert rest[-1] == 0xfefefefe
                rest = rest[:-1]
            assert all(item == 0xffffffff for item in rest)

    def close(self):
        for out in self.output, self.seen:
            call("hipFree", [pointer], out)


def edit(executable, node, params, expect=0):
    call("hipGraphExecKernelNodeSetParams", [pointer, pointer, params_pointer], executable, node, ct.byref(params),
         expect=expect)


def update(executable, graph):
    error, result = pointer(), uint()
    call("hipGraphExecUpdate", [pointer, pointer, pointers, ct.POINTER(uint)],
         executable, graph, ct.byref(error), ct.byref(result))
    assert result.value == 0


def child(parent, graph):
    node = pointer()
    call("hipGraphAddChildGraphNode", [pointers, pointer, pointers, ct.c_size_t, pointer],
         ct.byref(node), parent, None, 0, graph)
    return node


def capture(executable, on, exchange):
    graph = pointer()
    call("hipStreamBeginCapture", [pointer, ct.c_int], on, 0)
    exchange.run(executable, on)
    tail = pointer(exchange.seen.value + exchange.size - 4)
    call("hipMemsetAsync", [pointer, ct.c_int, ct.c_size_t, pointer], tail, -2, 4, on)
    call("hipStreamEndCapture", [pointer, pointers], on, ct.byref(graph))
    return graph


class MemsetNodeParams(ct.Structure):
    _fields_ = [("dst", pointer), ("element_size", uint), ("height", ct.c_size_t), ("pitch", ct.c_size_t),
                ("value", uint), ("width", ct.c_size_t)]


def capture_boundaries(kernel, exchange, on):
    source = make_graph()
    params, arguments = exchange.params(kernel, 4, 1, 0)
    dependency = add(source, params)
    set_cluster(dependency, (2, 1, 1))
    memset, empty = pointer(), pointer()
    fill = MemsetNodeParams(exchange.seen, 4, 1, 4, 0, 1)
    call("hipGraphAddMemsetNode", [pointers, pointer, pointers, ct.c_size_t, ct.POINTER(MemsetNodeParams)],
         ct.byref(memset), source, ct.byref(dependency), 1, ct.byref(fill))
    call("hipGraphAddEmptyNode", [pointers, pointer, pointers, ct.c_size_t],
         ct.byref(empty), source, ct.byref(memset), 1)
    executable = instantiate(source)
    call("hipGraphNodeSetEnabled", [pointer, pointer, uint], executable, memset, 0)
    snapshot = capture(executable, on, exchange)
    replay = instantiate(snapshot)
    call("hipGraphLaunch", [pointer, pointer], replay, on)
    exchange.check(on, 4, 1, suffix=True)
    for handle in executable, replay:
        call("hipGraphExecDestroy", [pointer], handle)
    for graph in source, snapshot:
        call("hipGraphDestroy", [pointer], graph)

    # Native CUDA alloc/free nodes prevent cloning the executable's source into a child capture graph.
    memory, uncloneable, unused_capture = ct.c_uint64(), pointer(), pointer()
    cuda = ct.CDLL("libcuda.so.1")
    cuda.cuMemAllocAsync.argtypes = [ct.POINTER(ct.c_uint64), ct.c_size_t, pointer]
    cuda.cuMemFreeAsync.argtypes = [ct.c_uint64, pointer]
    call("hipStreamBeginCapture", [pointer, ct.c_int], on, 0)
    assert cuda.cuMemAllocAsync(ct.byref(memory), 32, on) == 0
    assert cuda.cuMemFreeAsync(memory, on) == 0
    call("hipStreamEndCapture", [pointer, pointers], on, ct.byref(uncloneable))
    set_cluster(add(uncloneable, params), (2, 1, 1))
    executable = instantiate(uncloneable)
    call("hipStreamBeginCapture", [pointer, ct.c_int], on, 0)
    call("hipGraphLaunch", [pointer, pointer], executable, on, expect=801)
    call("hipStreamEndCapture", [pointer, pointers], on, ct.byref(unused_capture))
    call("hipGraphExecDestroy", [pointer], executable)
    for graph in uncloneable, unused_capture:
        call("hipGraphDestroy", [pointer], graph)


def main(path):
    module, (kernel, indices) = load_kernels(path, b"cluster_split", b"cluster_indices")
    first, second = Exchange(), Exchange()
    a, b, masked = stream(), stream(), stream(uint(0xff))
    source = make_graph()
    params, source_args = first.params(kernel, 4, 1, 0)
    original = add(source, params)
    set_cluster(original, (2, 1, 1))
    check_cluster(original, (2, 1, 1))
    back = KernelNodeParams()
    call("hipGraphKernelNodeGetParams", [pointer, params_pointer], original, ct.byref(back))
    old_width = ct.cast(back.args, pointers)[2]

    x, y = instantiate(source), instantiate(source)
    assert uint.from_address(old_width).value == 64
    params, edit_args = second.params(kernel, 8, 0, 32768, 96)
    edit(y, original, params)
    for _ in range(3):
        first.run(x, a)
        second.run(y, b)
        first.check(a, 4, 1)
        second.check(b, 8, 0, 96)

    second.run(y, masked)
    second.check(masked, 8, 0, 96)
    second.run(y, b)
    second.check(b, 8, 0, 96)

    # This graph fits the A6000 but cannot run cooperatively on the masked SM partition.
    large, large_graph = Exchange(256 * 32), make_graph()
    large_params, large_args = large.params(kernel, 256, 1, 0, 32)
    set_cluster(add(large_graph, large_params), (2, 1, 1))
    large_exec = instantiate(large_graph)
    large.run(large_exec, a)
    large.check(a, 256, 1, 32)
    call("hipGraphLaunch", [pointer, pointer], large_exec, masked, expect=720)
    call("hipGraphExecDestroy", [pointer], large_exec)
    call("hipGraphDestroy", [pointer], large_graph)
    large.close()

    clone, duplicate = pointer(), pointer()
    call("hipGraphClone", [pointers, pointer], ct.byref(clone), source)
    call("hipGraphNodeFindInClone", [pointers, pointer, pointer], ct.byref(duplicate), original, clone)
    check_cluster(duplicate, (2, 1, 1))
    params, clone_args = second.params(kernel, 8, 0, 32768, 96)
    call("hipGraphKernelNodeSetParams", [pointer, params_pointer], duplicate, ct.byref(params))
    z = instantiate(clone)
    first.run(x, a)
    second.run(z, b)
    first.check(a, 4, 1)
    second.check(b, 8, 0, 96)

    update(y, clone)
    params, edit_args = second.params(kernel, 4, 0, 0)
    edit(y, original, params)
    second.run(y, b)
    second.check(b, 4, 0)

    parent = make_graph()
    embedded = child(parent, source)
    embedded_graph, embedded_kernel = pointer(), pointer()
    count = ct.c_size_t(1)
    call("hipGraphChildGraphNodeGetGraph", [pointer, pointers], embedded, ct.byref(embedded_graph))
    call("hipGraphGetNodes", [pointer, pointers, ct.POINTER(ct.c_size_t)],
         embedded_graph, ct.byref(embedded_kernel), ct.byref(count))
    assert count.value == 1
    check_cluster(embedded_kernel, (2, 1, 1))
    params, nested_args = first.params(kernel, 4, 0, 0)
    call("hipGraphKernelNodeSetParams", [pointer, params_pointer], embedded_kernel, ct.byref(params))
    nested = instantiate(parent)
    first.run(nested, a)
    first.check(a, 4, 0)
    call("hipGraphExecChildGraphNodeSetParams", [pointer, pointer, pointer], nested, embedded, clone)
    second.run(nested, b)
    second.check(b, 8, 0, 96)

    # A direct CUDA executable edit cannot change the node's cooperative attribute.
    width = uint(64)
    narrow_args = (pointer * 2)(ct.addressof(second.output), ct.addressof(width))
    narrow = KernelNodeParams(block=(64, 1, 1), function=indices, grid=(4, 1, 1), args=ct.cast(narrow_args, pointer))
    edit(y, original, narrow, expect=801)

    capture_boundaries(kernel, first, a)
    captured_b = capture(y, b, second)
    edited_module, (edited_kernel,) = load_kernels(path, b"cluster_split")
    params, capture_args = first.params(edited_kernel, 4, 1, 0)
    edit(y, original, params)
    captured_a = capture(y, a, first)
    call("hipModuleUnload", [pointer], edited_module)
    params, edit_args = second.params(kernel, 4, 0, 0)
    edit(y, original, params)

    call("hipModuleUnload", [pointer], module)
    for graph in parent, clone, source:
        call("hipGraphDestroy", [pointer], graph)
    first.run(x, a)
    second.run(y, b)
    # CUDA must retain scratch and translated code after destruction of an in-flight executable handle.
    for executable in x, y, z, nested:
        call("hipGraphExecDestroy", [pointer], executable)
    first.check(a, 4, 1)
    second.check(b, 4, 0)

    # Captured copies take their own scratch and keep their launch snapshots after the inner executable is gone.
    ca, cb = instantiate(captured_a), instantiate(captured_b)
    for graph in captured_a, captured_b:
        call("hipGraphDestroy", [pointer], graph)
    for _ in range(3):
        call("hipGraphLaunch", [pointer, pointer], ca, a)
        call("hipGraphLaunch", [pointer, pointer], cb, b)
        first.check(a, 4, 1, suffix=True)
        second.check(b, 4, 0, suffix=True)
    for executable in ca, cb:
        call("hipGraphExecDestroy", [pointer], executable)
    for on in a, b, masked:
        call("hipStreamDestroy", [pointer], on)
    first.close()
    second.close()


def fixed(path):
    module, (kernel,) = load_kernels(path, b"cluster_split")
    graph, on, exchange = make_graph(), stream(), Exchange()
    params, arguments = exchange.params(kernel, 4, 1, 32768)
    node = add(graph, params)
    check_cluster(node, (1, 1, 1))
    executable = instantiate(graph)
    for _ in range(2):
        exchange.run(executable, on)
        exchange.check(on, 4, 1)
    call("hipGraphExecDestroy", [pointer], executable)
    call("hipGraphDestroy", [pointer], graph)
    call("hipModuleUnload", [pointer], module)
    call("hipStreamDestroy", [pointer], on)
    exchange.close()


if __name__ == "__main__":
    main(sys.argv[1])
    if len(sys.argv) > 2:
        fixed(sys.argv[2])
    print("gfx1250 wide graph clusters: independent scratch, clone, updates and captured executable replays verified")
