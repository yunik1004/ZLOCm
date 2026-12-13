"""Exercise fixed and launch-selected gfx1250 clusters in explicit HIP graphs."""

import ctypes as ct
import sys

from hip_cluster import AttributeValue, KernelNodeParams, call, load_kernels, pointer, pointers, uint


cluster_dimension = 4
unit = (1, 1, 1)
pair = (2, 1, 1)
quad = (4, 1, 1)
params_pointer = ct.POINTER(KernelNodeParams)
attr_types = [pointer, uint, ct.POINTER(AttributeValue)]


class Packed(ct.Structure):
    _fields_ = [("output", pointer), ("seen", pointer), ("peer", uint), ("width", uint), ("height", uint)]


def set_cluster(node, shape, expect=0):
    attr = AttributeValue()
    attr.cluster[:] = shape
    call("hipGraphKernelNodeSetAttribute", attr_types, node, cluster_dimension, ct.byref(attr), expect=expect)


def check_cluster(node, shape):
    attr = AttributeValue()
    call("hipGraphKernelNodeGetAttribute", attr_types, node, cluster_dimension, ct.byref(attr))
    assert tuple(attr.cluster) == shape


def add(graph, params):
    node = pointer()
    call("hipGraphAddKernelNode", [pointers, pointer, pointers, ct.c_size_t, params_pointer],
         ct.byref(node), graph, None, 0, ct.byref(params))
    return node


def make_graph():
    graph = pointer()
    call("hipGraphCreate", [pointers, uint], ct.byref(graph), 0)
    return graph


def instantiate(graph):
    executable = pointer()
    call("hipGraphInstantiateWithFlags", [pointers, pointer, ct.c_ulonglong], ct.byref(executable), graph, 0)
    return executable


class Exchange:
    def __init__(self):
        self.data = (uint * 256)()
        self.output, self.seen = pointer(), pointer()
        for dev in [self.output, self.seen]:
            call("hipMalloc", [pointers, ct.c_size_t], ct.byref(dev), ct.sizeof(self.data))

    def params(self, function, groups, peer):
        values = [self.output, self.seen, uint(peer * 64), uint(groups), uint(1)]
        args = (pointer * len(values))(*(ct.addressof(v) for v in values))
        params = KernelNodeParams(block=(64, 1, 1), function=function, grid=(groups, 1, 1),
                                  args=ct.cast(args, pointer))
        return params, args, values

    def check(self, executable, groups, peer):
        size = ct.sizeof(self.data)
        for dev in [self.output, self.seen]:
            call("hipMemset", [pointer, ct.c_int, ct.c_size_t], dev, -1, size)
        call("hipGraphLaunch", [pointer, pointer], executable, None)
        call("hipDeviceSynchronize", [])
        for dev, xor_mask in [(self.output, 1), (self.seen, peer * 64 | 1)]:
            call("hipMemcpy", [pointer, pointer, ct.c_size_t, ct.c_int], ct.cast(self.data, pointer), dev, size, 2)
            count = groups * 64
            assert list(self.data[:count]) == [i ^ xor_mask for i in range(count)]
            assert all(v == 0xffffffff for v in self.data[count:])

    def close(self):
        for dev in [self.output, self.seen]:
            call("hipFree", [pointer], dev)


def fixed(path, exchange):
    module, (kernel,) = load_kernels(path, b"cluster_exchange")
    graph = make_graph()
    params, args, values = exchange.params(kernel, 4, 1)
    node = add(graph, params)
    # The fixed shape applies even though the requested graph attribute starts at one workgroup.
    check_cluster(node, unit)
    executable = instantiate(graph)
    exchange.check(executable, 4, 1)
    call("hipGraphExecDestroy", [pointer], executable)
    set_cluster(node, quad)
    check_cluster(node, quad)
    call("hipModuleUnload", [pointer], module)
    executable = instantiate(graph)
    call("hipGraphDestroy", [pointer], graph)
    exchange.check(executable, 4, 1)
    call("hipGraphExecDestroy", [pointer], executable)


def dynamic(path, exchange):
    module, (kernel,) = load_kernels(path, b"cluster_exchange")
    graph = make_graph()
    params, args, values = exchange.params(kernel, 4, 1)
    node = add(graph, params)
    # Reconfiguration must use the arguments already copied into the graph.
    values[2].value = 0
    args[3] = 0
    check_cluster(node, unit)
    set_cluster(node, pair)
    set_cluster(node, (0, 1, 1), expect=9)
    set_cluster(node, (3, 1, 1), expect=9)
    check_cluster(node, pair)
    back = KernelNodeParams()
    call("hipGraphKernelNodeGetParams", [pointer, params_pointer], node, ct.byref(back))
    assert tuple(back.grid) == (4, 1, 1) and tuple(back.block) == (64, 1, 1)
    back_args = ct.cast(back.args, pointers)
    assert uint.from_address(back_args[2]).value == 64
    assert uint.from_address(back_args[3]).value == 4

    clone, cloned = pointer(), pointer()
    call("hipGraphClone", [pointers, pointer], ct.byref(clone), graph)
    call("hipGraphNodeFindInClone", [pointers, pointer, pointer], ct.byref(cloned), node, clone)
    check_cluster(cloned, pair)
    executable = instantiate(clone)
    exchange.check(executable, 4, 1)
    call("hipGraphExecDestroy", [pointer], executable)

    other = make_graph()
    packed = Packed(exchange.output, exchange.seen, 64, 4, 1)
    size = ct.c_size_t(ct.sizeof(packed))
    fields = (pointer * 5)(1, ct.addressof(packed), 2, ct.addressof(size), 3)
    params = KernelNodeParams(block=(64, 1, 1), function=kernel, grid=(4, 1, 1), extra=ct.cast(fields, pointer))
    other_node = add(other, params)
    packed.peer = 0
    fields[1] = 0
    call("hipGraphKernelNodeCopyAttributes", [pointer, pointer], node, other_node)
    check_cluster(other_node, pair)
    call("hipGraphKernelNodeGetParams", [pointer, params_pointer], other_node, ct.byref(back))
    assert back.args is None
    returned = ct.cast(back.extra, pointers)
    assert [returned[i] for i in [0, 2, 4]] == [1, 2, 3]
    assert ct.c_size_t.from_address(returned[3]).value == size.value
    assert Packed.from_address(returned[1]).peer == 64
    executable = instantiate(other)
    exchange.check(executable, 4, 1)
    call("hipGraphExecDestroy", [pointer], executable)

    # The executable retains the attribute at instantiation, even if the source graph later changes.
    executable = instantiate(graph)
    set_cluster(node, quad)
    params, args, values = exchange.params(kernel, 2, 1)
    call("hipGraphKernelNodeSetParams", [pointer, params_pointer], node, ct.byref(params), expect=9)
    call("hipGraphExecKernelNodeSetParams", [pointer, pointer, params_pointer],
         executable, node, ct.byref(params))
    exchange.check(executable, 2, 1)
    check_cluster(node, quad)
    check_cluster(cloned, pair)

    params, args, values = exchange.params(kernel, 4, 2)
    call("hipGraphKernelNodeSetParams", [pointer, params_pointer], node, ct.byref(params))
    check_cluster(node, quad)
    err_node, result = pointer(), uint()
    call("hipGraphExecUpdate", [pointer, pointer, pointers, ct.POINTER(uint)],
         executable, graph, ct.byref(err_node), ct.byref(result))
    assert result.value == 0
    exchange.check(executable, 4, 2)
    invalid, invalid_args, invalid_values = exchange.params(kernel, 2, 1)
    call("hipGraphExecKernelNodeSetParams", [pointer, pointer, params_pointer],
         executable, node, ct.byref(invalid), expect=9)

    # A whole-executable update from a different graph still uses the original node handle for direct edits.
    call("hipGraphExecUpdate", [pointer, pointer, pointers, ct.POINTER(uint)],
         executable, other, ct.byref(err_node), ct.byref(result))
    assert result.value == 0
    call("hipGraphExecKernelNodeSetParams", [pointer, pointer, params_pointer],
         executable, node, ct.byref(invalid))
    exchange.check(executable, 2, 1)
    call("hipGraphExecUpdate", [pointer, pointer, pointers, ct.POINTER(uint)],
         executable, graph, ct.byref(err_node), ct.byref(result))
    assert result.value == 0

    # A grid that is not divisible by the stored cluster shape leaves the existing node intact.
    params.grid[0] = 3
    call("hipGraphKernelNodeSetParams", [pointer, params_pointer], node, ct.byref(params), expect=9)
    check_cluster(node, quad)
    call("hipModuleUnload", [pointer], module)
    set_cluster(cloned, quad)
    check_cluster(cloned, quad)
    for g in [clone, other, graph]:
        call("hipGraphDestroy", [pointer], g)
    exchange.check(executable, 4, 2)
    call("hipGraphExecDestroy", [pointer], executable)


if __name__ == "__main__":
    call("hipSetDevice", [ct.c_int], 0)
    exchange = Exchange()
    fixed(sys.argv[1], exchange)
    dynamic(sys.argv[2], exchange)
    exchange.close()
    print("gfx1250 explicit graph clusters: fixed metadata, dynamic attributes, clone, copy and updates verified")
