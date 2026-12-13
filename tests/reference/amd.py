#!/usr/bin/env python3
"""Capture a HIP code object's inputs and outputs, then compare runs by byte."""

import argparse
import ctypes as C
from contextlib import ExitStack
import hashlib
import json
from pathlib import Path
import sys


HIP_H2D = 1
HIP_D2H = 2


def positive(text):
    value = int(text, 0)
    if not 0 < value <= 0xFFFFFFFF:
        raise argparse.ArgumentTypeError("expected a positive unsigned 32-bit integer")
    return value


def argument(text):
    kind, _, value = text.partition(":")
    try:
        if kind == "in":
            payload = bytes.fromhex(value)
            if not payload:
                raise ValueError("an input buffer cannot be empty")
            return {"in": payload.hex()}
        if kind == "out":
            return {"out": positive(value)}
        if kind == "u32":
            value = int(value, 0)
            if 0 <= value <= 0xFFFFFFFF:
                return {"u32": value}
    except ValueError as error:
        raise argparse.ArgumentTypeError(str(error)) from error
    raise argparse.ArgumentTypeError("expected in:HEX, out:BYTES or u32:VALUE")


def architecture(elf):
    if len(elf) < 64 or elf[:6] != b"\x7fELF\x02\x01" or int.from_bytes(elf[18:20], "little") != 224:
        raise ValueError("expected a single little-endian AMDGPU code object")
    machine = elf[48]
    arch = {0x4F: "gfx950", 0x49: "gfx1250"}.get(machine)
    if arch is None:
        raise ValueError(f"unsupported AMDGPU ELF machine {machine:#04x}")
    return arch


class Hip:
    def __init__(self, library):
        self.library = C.CDLL(library)
        p = C.c_void_p
        pp = C.POINTER(p)
        u = C.c_uint32
        i = C.c_int
        size = C.c_size_t
        signatures = {
            "hipInit": [u],
            "hipSetDevice": [i],
            "hipDeviceGetName": [C.c_char_p, i, i],
            "hipRuntimeGetVersion": [C.POINTER(i)],
            "hipModuleLoad": [pp, C.c_char_p],
            "hipModuleGetFunction": [pp, p, C.c_char_p],
            "hipModuleLaunchKernel": [p, u, u, u, u, u, u, u, p, pp, pp],
            "hipModuleUnload": [p],
            "hipDeviceSynchronize": [],
            "hipMalloc": [pp, size],
            "hipFree": [p],
            "hipMemcpy": [p, p, size, i],
            "hipMemset": [p, i, size],
        }
        for name, types in signatures.items():
            getattr(self.library, name).argtypes = types
        self.library.hipGetErrorName.argtypes = [i]
        self.library.hipGetErrorName.restype = C.c_char_p

    def call(self, name, *args):
        error = getattr(self.library, name)(*args)
        if error:
            detail = self.library.hipGetErrorName(error)
            raise RuntimeError(f"{name}: {detail.decode() if detail else error}")

    def allocate(self, cleanup, size):
        ptr = C.c_void_p()
        self.call("hipMalloc", C.byref(ptr), size)
        cleanup.callback(self.call, "hipFree", ptr)
        return ptr


def capture(args):
    elf = args.object.read_bytes()
    case = {
        "architecture": architecture(elf),
        "object_sha256": hashlib.sha256(elf).hexdigest(),
        "kernel": args.kernel,
        "grid": args.grid,
        "block": args.block,
        "shared_bytes": args.shared,
        "arguments": args.arguments,
    }
    hip = Hip(args.library)
    hip.call("hipInit", 0)
    hip.call("hipSetDevice", args.device)
    name, version = C.create_string_buffer(256), C.c_int()
    hip.call("hipDeviceGetName", name, len(name), args.device)
    hip.call("hipRuntimeGetVersion", C.byref(version))
    with ExitStack() as cleanup:
        module, function = C.c_void_p(), C.c_void_p()
        hip.call("hipModuleLoad", C.byref(module), bytes(args.object))
        cleanup.callback(hip.call, "hipModuleUnload", module)
        hip.call("hipModuleGetFunction", C.byref(function), module, args.kernel.encode())
        values = []
        outputs = []
        for arg in args.arguments:
            if "u32" in arg:
                values.append(C.c_uint32(arg["u32"]))
            elif "in" in arg:
                data = bytes.fromhex(arg["in"])
                ptr = hip.allocate(cleanup, len(data))
                hip.call("hipMemcpy", ptr, data, len(data), HIP_H2D)
                values.append(ptr)
            else:
                size = arg["out"]
                ptr = hip.allocate(cleanup, size)
                hip.call("hipMemset", ptr, 0, size)
                values.append(ptr)
                outputs.append((ptr, C.create_string_buffer(size)))
        params = (C.c_void_p * len(values))(*(C.addressof(value) for value in values))
        hip.call("hipModuleLaunchKernel", function, args.grid, 1, 1, args.block, 1, 1, args.shared, None, params, None)
        hip.call("hipDeviceSynchronize")
        for ptr, host in outputs:
            hip.call("hipMemcpy", host, ptr, len(host), HIP_D2H)
        return {
            "schema": 1,
            "case": case,
            "device": name.value.decode(errors="replace"),
            "hip_version": version.value,
            "outputs": [host.raw.hex() for _, host in outputs],
        }


def difference(expected, actual):
    if expected["schema"] != 1 or actual["schema"] != 1:
        return "unsupported capture schema"
    for key in sorted(expected["case"].keys() | actual["case"].keys()):
        if expected["case"].get(key) != actual["case"].get(key):
            return f"capture cases differ in {key}"
    left, right = expected["outputs"], actual["outputs"]
    if len(left) != len(right):
        return f"output count: {len(left)} expected, {len(right)} found"
    for output, (a, b) in enumerate(zip(left, right)):
        a, b = bytes.fromhex(a), bytes.fromhex(b)
        if len(a) != len(b):
            return f"output {output}: {len(a)} expected bytes, {len(b)} found"
        for offset, (x, y) in enumerate(zip(a, b)):
            if x != y:
                return f"output {output} byte {offset:#x}: expected {x:#04x}, got {y:#04x}"
    return None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_subparsers(dest="command", required=True)
    record = modes.add_parser("record")
    record.add_argument("--library", default="libamdhip64.so.7")
    record.add_argument("--device", default=0, type=int)
    record.add_argument("--grid", default=1, type=positive)
    record.add_argument("--block", required=True, type=positive)
    record.add_argument("--shared", default=0, type=positive)
    record.add_argument("object", type=Path)
    record.add_argument("kernel")
    record.add_argument("arguments", nargs="+", type=argument)
    compare = modes.add_parser("compare")
    compare.add_argument("expected", type=Path)
    compare.add_argument("actual", type=Path)
    args = parser.parse_args()
    try:
        if args.command == "record":
            if not any("out" in arg for arg in args.arguments):
                parser.error("at least one out:BYTES buffer is required")
            print(json.dumps(capture(args), sort_keys=True, indent=2))
        else:
            expected = json.loads(args.expected.read_text())
            actual = json.loads(args.actual.read_text())
            error = difference(expected, actual)
            if error:
                sys.exit(f"{expected['case']['kernel']}: {error}")
            print(f"{expected['case']['kernel']}: outputs match")
    except (KeyError, TypeError, ValueError, RuntimeError, OSError) as error:
        sys.exit(str(error))


if __name__ == "__main__":
    main()
