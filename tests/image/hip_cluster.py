"""Launch the compiled tests/data/kernels/cluster.ll fixture on gfx1250."""

import ctypes as ct
import os
import sys


class AttributeValue(ct.Union):
    _fields_ = [("cluster", ct.c_uint32 * 3), ("alignment", ct.c_uint64), ("pad", ct.c_byte * 64)]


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


def run(path):
    hip = ct.CDLL("libamdhip64.so.7")
    pointer, uint = ct.c_void_p, ct.c_uint32
    pointers = ct.POINTER(pointer)

    def call(name, types, *args, expect=0):
        api = getattr(hip, name)
        api.argtypes = types
        api.restype = ct.c_uint32
        result = api(*args)
        assert result == expect, (name, result, expect)

    call("hipSetDevice", [ct.c_int], 0)
    module = pointer()
    call("hipModuleLoad", [pointers, ct.c_char_p], ct.byref(module), os.fsencode(path))
    kernel = pointer()
    call("hipModuleGetFunction", [pointers, pointer, ct.c_char_p], ct.byref(kernel), module, b"cluster_exchange")
    threads = 4 * 64
    data = (uint * threads)()
    size = ct.sizeof(data)
    output, seen = pointer(), pointer()
    for value in [output, seen]:
        call("hipMalloc", [pointers, ct.c_size_t], ct.byref(value), size)
        call("hipMemset", [pointer, ct.c_int, ct.c_size_t], value, -1, size)
    args = (pointer * 2)(ct.addressof(output), ct.addressof(seen))
    attr = Attribute(id=4)
    attr.value.cluster[:] = [2, 1, 1]
    cfg = LaunchConfig(grid=(3, 1, 1), block=(64, 1, 1), attributes=ct.pointer(attr), num_attrs=1)
    arg_types = [ct.POINTER(LaunchConfig), pointer, pointers, pointers]
    call("hipDrvLaunchKernelEx", arg_types, ct.byref(cfg), kernel, args, None, expect=1054)
    cfg.grid[0] = 4
    call("hipDrvLaunchKernelEx", arg_types, ct.byref(cfg), kernel, args, None)
    call("hipDeviceSynchronize", [])
    for value, xor_mask in [(output, 1), (seen, 65)]:
        call("hipMemcpy", [pointer, pointer, ct.c_size_t, ct.c_int], ct.cast(data, pointer), value, size, 2)
        assert list(data) == [i ^ xor_mask for i in range(threads)], (xor_mask, list(data)[:16])
        call("hipFree", [pointer], value)
    call("hipModuleUnload", [pointer], module)
    print(f"gfx1250 cluster: two clusters, four logical workgroups and {threads} exchanged words verified")


if __name__ == "__main__":
    run(sys.argv[1])
