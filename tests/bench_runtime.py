#!/usr/bin/env python3
"""Time equivalent CUDA and ZLOCm host calls on one GPU in separate processes."""

import argparse
import ctypes as ct
import json
import os
from pathlib import Path
import statistics
import subprocess
import sys
import time

PTX = b"""
.version 7.0
.target sm_80
.address_size 64
.visible .entry add_one(.param .u64 out, .param .u64 input, .param .u32 n) {
    .reg .pred %end;
    .reg .b32 %gid, %base, %lane;
    .reg .b64 %o, %x, %off;
    .reg .f32 %value;
    mov.u32 %gid, %ctaid.x;
    mov.u32 %base, %ntid.x;
    mov.u32 %lane, %tid.x;
    mad.lo.u32 %gid, %gid, %base, %lane;
    ld.param.u32 %base, [n];
    setp.ge.u32 %end, %gid, %base;
    @%end ret;
    mul.wide.u32 %off, %gid, 4;
    ld.param.u64 %o, [out];
    ld.param.u64 %x, [input];
    add.u64 %o, %o, %off;
    add.u64 %x, %x, %off;
    ld.global.f32 %value, [%x];
    add.f32 %value, %value, 0f3F800000;
    st.global.f32 [%o], %value;
    ret;
}
"""

P, I, U, S = ct.c_void_p, ct.c_int, ct.c_uint, ct.c_size_t


def api(library, name, *types):
    function = getattr(library, name)
    function.argtypes = types
    function.restype = I

    def call(*args):
        status = function(*args)
        if status:
            raise RuntimeError(f"{name} returned {status}")

    return call


def run_backend(args):
    hip = args.backend == "zlocm"
    runtime = ct.CDLL(str(args.library_dir / "libamdhip64.so.7") if hip else "libcuda.so.1", mode=ct.RTLD_GLOBAL)

    def bind(hip_name, cuda_name, *types):
        return api(runtime, hip_name if hip else cuda_name, *types)

    bind("hipInit", "cuInit", U)(0)
    context = P()
    if hip:
        api(runtime, "hipSetDevice", I)(0)
    else:
        api(runtime, "cuDevicePrimaryCtxRetain", P, I)(ct.byref(context), 0)
        api(runtime, "cuCtxSetCurrent", P)(context)
    get_device = bind("hipGetDevice", "cuCtxGetDevice", P)
    device = I()
    stream, module, kernel, source, output, handle = (P() for _ in range(6))
    bind("hipStreamCreateWithFlags", "cuStreamCreate", P, U)(ct.byref(stream), 1)
    sync = bind("hipStreamSynchronize", "cuStreamSynchronize", P)
    allocate = bind("hipMalloc", "cuMemAlloc_v2", P, S)
    free = bind("hipFree", "cuMemFree_v2", P)
    n = I(4096)
    host_x = (ct.c_float * n.value)(*([8] * n.value))
    host_y = (ct.c_float * n.value)()
    size = ct.sizeof(host_x)
    allocate(ct.byref(source), size)
    allocate(ct.byref(output), size)
    if hip:
        copy = api(runtime, "hipMemcpy", P, P, S, I)
        copy(source, host_x, size, 1)

        def download():
            copy(host_y, output, size, 2)
    else:
        api(runtime, "cuMemcpyHtoD_v2", P, P, S)(source, host_x, size)
        copy = api(runtime, "cuMemcpyDtoH_v2", P, P, S)

        def download():
            copy(host_y, output, size)

    code = (Path(__file__).parent / "data/gfx950/basic.co").read_bytes() if hip else PTX
    code = ct.create_string_buffer(code)
    bind("hipModuleLoadData", "cuModuleLoadData", P, P)(ct.byref(module), code)
    bind("hipModuleGetFunction", "cuModuleGetFunction", P, P, ct.c_char_p)(ct.byref(kernel), module, b"add_one")
    launch = bind("hipModuleLaunchKernel", "cuLaunchKernel", P, U, U, U, U, U, U, U, P, P, P)
    params = (P * 3)(*[ct.addressof(arg) for arg in (output, source, n)])

    def submit():
        launch(kernel, n.value // 128, 1, 1, 128, 1, 1, 0, stream, params, None)

    if hip:
        blas = ct.CDLL(str(args.library_dir / "libhipblas.so.3"))
        create, set_stream, axpy, destroy = ("hipblasCreate", "hipblasSetStream", "hipblasSaxpy", "hipblasDestroy")
    else:
        blas = ct.CDLL(os.environ.get("ZLOCM_CUBLAS", "/usr/local/cuda/lib64/libcublas.so.13"))
        create, set_stream, axpy, destroy = ("cublasCreate_v2", "cublasSetStream_v2", "cublasSaxpy_v2", "cublasDestroy_v2")
    api(blas, create, P)(ct.byref(handle))
    api(blas, set_stream, P, P)(handle, stream)
    saxpy = api(blas, axpy, P, I, P, P, I, P, I)
    alpha = ct.c_float(0.125)

    def submit_blas():
        saxpy(handle, n.value, ct.byref(alpha), source, 1, output, 1)

    submit()
    submit_blas()
    sync(stream)
    download()
    assert all(value == 10.0 for value in host_y), "kernel or BLAS result mismatch"

    def measure(call):
        samples = []
        for _ in range(args.rounds):
            sync(stream)
            start = time.perf_counter_ns()
            for _ in range(args.iterations):
                call()
            samples.append((time.perf_counter_ns() - start) / args.iterations)
            sync(stream)
        return round(statistics.median(samples))

    results = {
        "device_query_ns": measure(lambda: get_device(ct.byref(device))),
        "launch_submission_ns": measure(submit),
        "idle_stream_sync_ns": measure(lambda: sync(stream)),
        "saxpy_submission_ns": measure(submit_blas),
    }
    api(blas, destroy, P)(handle)
    bind("hipModuleUnload", "cuModuleUnload", P)(module)
    free(output)
    free(source)
    bind("hipStreamDestroy", "cuStreamDestroy_v2", P)(stream)
    if not hip:
        api(runtime, "cuDevicePrimaryCtxRelease_v2", I)(0)
    print(json.dumps(results))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library-dir", type=Path, default=Path("target/zlocm"), help="built ZLOCm libraries")
    parser.add_argument("--iterations", type=int, default=4000)
    parser.add_argument("--rounds", type=int, default=5)
    parser.add_argument("--backend", choices=("cuda", "zlocm"), help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.iterations <= 0 or args.rounds <= 0:
        parser.error("iterations and rounds must be positive")
    if args.backend:
        run_backend(args)
        return
    args.library_dir = args.library_dir.resolve()
    env = os.environ.copy()
    env.pop("ZLOCM_ARCH", None)
    env["LD_LIBRARY_PATH"] = ":".join(filter(None, [str(args.library_dir), env.get("LD_LIBRARY_PATH")]))
    cmd = [sys.executable, __file__, "--library-dir", str(args.library_dir), "--iterations", str(args.iterations), "--rounds", str(args.rounds)]
    results = {
        backend: json.loads(subprocess.check_output([*cmd, "--backend", backend], env=env, text=True))
        for backend in ("cuda", "zlocm")
    }
    print(json.dumps({"host_call_median": results, "iterations": args.iterations, "rounds": args.rounds}, indent=2))


if __name__ == "__main__":
    main()
