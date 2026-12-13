// What composable_kernel's headers take from hip_runtime.h when hipRTC compiles them (dnn_conv_ck_amd.rs):
// hiprtc_runtime.h, which hipRTC includes first, gives the device side; this gives the C++ library and the HIP
// host API. Host code is only parsed: the device operations' host code runs on the device (zlocm_ck.hpp), so the
// HIP calls it makes are recorded there instead (`hipMemsetAsync`, and the launches of kernel_launch.hpp).
#pragma once

// The C library as the host declares it (libstdc++'s math.h and stdlib.h would bring in <cmath> and <cstdlib>).
#include <assert.h>
#include <stdio.h>
#include <string.h>
#define _GLIBCXX_INCLUDE_NEXT_C_HEADERS
#include <math.h>
#include <stdlib.h>
#undef _GLIBCXX_INCLUDE_NEXT_C_HEADERS
#include <float.h>
#include <limits.h>
#include <stdint.h>
#include <time.h>

// libstdc++ as the host declares it (its constexpr functions usable on both sides), with a device side for what
// those functions call: the assertion hook, the throwing helpers (which trap), allocation (device malloc; the
// allocator, bits/c++allocator.h here).
#include <bits/c++config.h>
#include <bits/functexcept.h>
namespace std {
__device__ inline void __glibcxx_assert_fail() {}
__device__ inline void __throw_bad_alloc() { __builtin_trap(); }
__device__ inline void __throw_bad_array_new_length() { __builtin_trap(); }
__device__ inline void __throw_logic_error(const char*) { __builtin_trap(); }
__device__ inline void __throw_invalid_argument(const char*) { __builtin_trap(); }
__device__ inline void __throw_length_error(const char*) { __builtin_trap(); }
__device__ inline void __throw_out_of_range(const char*) { __builtin_trap(); }
__device__ inline void __throw_out_of_range_fmt(const char*, ...) { __builtin_trap(); }
__device__ inline void __throw_runtime_error(const char*) { __builtin_trap(); }
__device__ inline void __throw_bad_function_call() { __builtin_trap(); }
} // namespace std
#include <new>
__device__ inline void* operator new(std::size_t n) { return malloc(n); }
__device__ inline void* operator new[](std::size_t n) { return malloc(n); }
__device__ inline void* operator new(std::size_t, void* p) noexcept { return p; }
__device__ inline void* operator new[](std::size_t, void* p) noexcept { return p; }
__device__ inline void operator delete(void*, void*) noexcept {}
__device__ inline void operator delete[](void*, void*) noexcept {}
__device__ inline void operator delete(void* p) noexcept { free(p); }
__device__ inline void operator delete[](void* p) noexcept { free(p); }
__device__ inline void operator delete(void* p, std::size_t) noexcept { free(p); }
__device__ inline void operator delete[](void* p, std::size_t) noexcept { free(p); }
#include <algorithm>
#include <array>
#include <cassert>
#include <cfloat>
#include <climits>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <functional>
#include <iostream>
#include <iterator>
#include <limits>
#include <map>
#include <memory>
#include <new>
#include <numeric>
#include <optional>
#include <queue>
#include <regex>
#include <set>
#include <sstream>
#include <stdexcept>
#include <string>
#include <string_view>
#include <tuple>
#include <type_traits>
#include <unordered_map>
#include <utility>
#include <variant>
#include <vector>

// The standard streams CK's host code prints to, as streams that drop what they are given (CK's logging is off),
// usable on both sides.
namespace zlocm_ck {
struct null_stream
{
    template <class T>
    __host__ __device__ const null_stream& operator<<(const T&) const
    {
        return *this;
    }
};
} // namespace zlocm_ck
namespace std {
inline constexpr __device__ zlocm_ck::null_stream zlocm_cout, zlocm_cerr, zlocm_clog;
inline constexpr __device__ int zlocm_endl = 0;
} // namespace std
#define cout zlocm_cout
#define cerr zlocm_cerr
#define clog zlocm_clog
#define endl zlocm_endl

// The HIP host API CK's headers name.
typedef int hipError_t;
typedef int hipDevice_t;
enum
{
    hipSuccess = 0
};
enum hipMemcpyKind
{
    hipMemcpyHostToHost,
    hipMemcpyHostToDevice,
    hipMemcpyDeviceToHost,
    hipMemcpyDeviceToDevice,
    hipMemcpyDefault
};
enum hipDeviceAttribute_t
{
    hipDeviceAttributeWarpSize = 87
};
typedef struct ihipStream_t* hipStream_t;
typedef struct ihipEvent_t* hipEvent_t;
struct hipDeviceProp_t
{
    char name[256];
    char gcnArchName[256];
    int multiProcessorCount;
    int warpSize;
    size_t sharedMemPerBlock;
    int maxThreadsPerBlock;
};
// On the device they do nothing and succeed, as with an MI355X (gfx950, 256 compute units).
__host__ __device__ inline hipError_t hipGetLastError() { return hipSuccess; }
__host__ __device__ inline const char* hipGetErrorString(hipError_t) { return ""; }
__host__ __device__ inline hipError_t hipMalloc(void** p, size_t) { *p = nullptr; return hipSuccess; }
__host__ __device__ inline hipError_t hipFree(void*) { return hipSuccess; }
__host__ __device__ inline hipError_t hipMemcpy(void*, const void*, size_t, hipMemcpyKind) { return hipSuccess; }
__host__ __device__ inline hipError_t hipMemcpyAsync(void*, const void*, size_t, hipMemcpyKind, hipStream_t = nullptr)
{
    return hipSuccess;
}
__host__ __device__ inline hipError_t hipEventCreate(hipEvent_t* e) { *e = nullptr; return hipSuccess; }
__host__ __device__ inline hipError_t hipEventRecord(hipEvent_t, hipStream_t = nullptr) { return hipSuccess; }
__host__ __device__ inline hipError_t hipEventSynchronize(hipEvent_t) { return hipSuccess; }
__host__ __device__ inline hipError_t hipEventElapsedTime(float* t, hipEvent_t, hipEvent_t) { *t = 0; return hipSuccess; }
__host__ __device__ inline hipError_t hipEventDestroy(hipEvent_t) { return hipSuccess; }
__host__ __device__ inline hipError_t hipDeviceSynchronize() { return hipSuccess; }
__host__ __device__ inline hipError_t hipStreamSynchronize(hipStream_t) { return hipSuccess; }
__host__ __device__ inline hipError_t hipGetDevice(int* d) { *d = 0; return hipSuccess; }
__host__ __device__ inline hipError_t hipGetDeviceProperties(hipDeviceProp_t* p, int)
{
    *p                     = {};
    const char arch[]      = "gfx950";
    for(unsigned i = 0; i < sizeof(arch); ++i)
        p->gcnArchName[i] = arch[i];
    p->multiProcessorCount = 256;
    p->warpSize            = 64;
    p->sharedMemPerBlock   = 160 * 1024;
    p->maxThreadsPerBlock  = 1024;
    return hipSuccess;
}
__host__ __device__ inline hipError_t hipDeviceGetAttribute(int* v, hipDeviceAttribute_t, int)
{
    *v = 64;
    return hipSuccess;
}
__host__ __device__ inline hipError_t hipExtStreamGetCUMask(hipStream_t, uint32_t n, uint32_t* m)
{
    for(uint32_t i = 0; i < n; ++i)
        m[i] = ~0u;
    return hipSuccess;
}
template <class F>
__host__ __device__ hipError_t hipOccupancyMaxActiveBlocksPerMultiprocessor(int* n, F, int, size_t)
{
    *n = 1;
    return hipSuccess;
}
extern "C" hipError_t __hipPushCallConfiguration(dim3, dim3, size_t = 0, hipStream_t = nullptr);
extern "C" hipError_t __hipPopCallConfiguration(dim3*, dim3*, size_t*, hipStream_t*);

// The record of what the host code asks of HIP, written from `log` on as 16-byte-aligned records: a 64-byte head
// (tag, argument bytes, two 64-bit values, seven 32-bit ones) and, for a launch, its kernel arguments laid out as
// the kernel takes them. Tags: 1, a launch (the kernel's address less `anchor`'s, grid, block and LDS bytes); 2, a
// memset (address, bytes, the value); 0 ends it.
namespace zlocm_ck {
static __device__ unsigned char* log;
static __device__ unsigned used;
static __device__ int anchor;

__host__ __device__ inline void put(const void* p, unsigned n, unsigned align)
{
    used = (used + align - 1) / align * align;
    for(unsigned i = 0; i < n; ++i)
        log[used + i] = static_cast<const unsigned char*>(p)[i];
    used += n;
}

template <class T>
__host__ __device__ inline void put(const T& v)
{
    put(&v, sizeof(T), alignof(T));
}

__host__ __device__ inline void head(unsigned tag, unsigned long long a, unsigned long long b, const unsigned (&v)[7])
{
    used = (used + 15) / 16 * 16;
    put(tag);
    put(0u);
    put(a);
    put(b);
    put(v);
    const unsigned pad[3] = {};
    put(pad);
}

template <class... Params, class... Args>
__host__ __device__ inline void launch(void (*kernel)(Params...), dim3 grid, dim3 block, size_t lds, Args... args)
{
    const long long at = reinterpret_cast<long long>(kernel) - reinterpret_cast<long long>(&anchor);
    const unsigned dims[7] = {grid.x, grid.y, grid.z, block.x, block.y, block.z, static_cast<unsigned>(lds)};
    const unsigned start = (used + 15) / 16 * 16;
    head(1, static_cast<unsigned long long>(at), 0, dims);
    const unsigned first = used;
    (put(static_cast<Params>(args)), ...);
    const unsigned size = used - first;
    for(unsigned i = 0; i < 4; ++i)
        log[start + 4 + i] = static_cast<unsigned char>(size >> (8 * i));
}
} // namespace zlocm_ck

__host__ __device__ inline hipError_t hipMemsetAsync(void* p, int v, size_t n, hipStream_t = nullptr)
{
    const unsigned value[7] = {static_cast<unsigned>(v)};
    zlocm_ck::head(2, reinterpret_cast<unsigned long long>(p), n, value);
    return hipSuccess;
}
