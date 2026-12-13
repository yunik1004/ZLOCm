// See hip_runtime.h.
#ifndef ZLOCM_RAND_HOST_HIP_RUNTIME_API_H_
#define ZLOCM_RAND_HOST_HIP_RUNTIME_API_H_

#if defined(__CUDACC__) || defined(__HIP_DEVICE_COMPILE__)
    #error "zlocm-rand's host sources are compiled by the host compiler only"
#endif

#ifndef __HIP_PLATFORM_NVIDIA__
    #define __HIP_PLATFORM_NVIDIA__ 1
#endif
#ifndef __HIP_PLATFORM_NVCC__
    #define __HIP_PLATFORM_NVCC__ 1
#endif

#include <cuda_fp16.h>
#include <vector_types.h>

#include <stddef.h>
#include <stdint.h>
#include <string.h>

// The device-side qualifiers of rocRAND's device kernel declarations, which are never instantiated here.
#undef __global__
#define __global__
#undef __launch_bounds__
#define __launch_bounds__(...)
#undef __shared__
#define __shared__
// The device builtins of rocRAND's device-only code, which host code never calls; a use fails the link.
extern const dim3 threadIdx;
extern const dim3 blockIdx;
extern const dim3 blockDim;
extern const dim3 gridDim;
void              __syncthreads();
template<class T>
T __shfl(T var, int src_lane, int width);
template<class T>
T __shfl_up(T var, unsigned int delta, int width);
template<class T>
T __shfl_down(T var, unsigned int delta, int width);

typedef void*         hipStream_t;
typedef int           hipError_t;
typedef void (*hipHostFn_t)(void* user_data);
struct hipDeviceProp_t
{
    char gcnArchName[256];
};

#define hipSuccess 0
#define hipErrorInvalidValue 1
#define hipErrorInvalidHandle 400
#define hipErrorUnknown 999
#define hipStreamNonBlocking 0x01
#define hipStreamPerThread ((hipStream_t)2)

enum hipMemcpyKind
{
    hipMemcpyHostToHost     = 0,
    hipMemcpyHostToDevice   = 1,
    hipMemcpyDeviceToHost   = 2,
    hipMemcpyDeviceToDevice = 3,
    hipMemcpyDefault        = 4,
};

extern "C" {
// Defined by zlocm-rand (src/host.rs).
hipError_t zlocm_rand_launch_host_func(hipStream_t stream, hipHostFn_t fn, void* user_data);
hipError_t zlocm_rand_device_synchronize(void);
hipError_t zlocm_rand_stream_get_flags(hipStream_t stream, unsigned int* flags);
}

inline hipError_t hipLaunchHostFunc(hipStream_t stream, hipHostFn_t fn, void* user_data)
{
    return zlocm_rand_launch_host_func(stream, fn, user_data);
}

inline hipError_t hipDeviceSynchronize()
{
    return zlocm_rand_device_synchronize();
}

inline hipError_t hipStreamGetFlags(hipStream_t stream, unsigned int* flags)
{
    return zlocm_rand_stream_get_flags(stream, flags);
}

// Host memory to host memory: what `rocrand_make_state_mtgp32` copies for a host generator.
inline hipError_t hipMemcpy(void* dst, const void* src, size_t size, hipMemcpyKind)
{
    memcpy(dst, src, size);
    return hipSuccess;
}

inline const char* hipGetErrorName(hipError_t)
{
    return "hipError";
}

// Declared for rocRAND's device-side and generator-class code, which zlocm-rand's host sources do not instantiate;
// a use fails the link.
hipError_t hipMalloc(void** ptr, size_t size);
template<class T>
hipError_t hipMalloc(T** ptr, size_t size)
{
    return hipMalloc(reinterpret_cast<void**>(ptr), size);
}
hipError_t hipFree(void* ptr);
hipError_t hipHostMalloc(void** ptr, size_t size, unsigned int flags = 0);
template<class T>
hipError_t hipHostMalloc(T** ptr, size_t size, unsigned int flags = 0)
{
    return hipHostMalloc(reinterpret_cast<void**>(ptr), size, flags);
}
hipError_t hipHostFree(void* ptr);
hipError_t hipMemcpyAsync(void* dst, const void* src, size_t size, hipMemcpyKind kind, hipStream_t stream);
hipError_t hipGetDevice(int* device);
int        hipGetStreamDeviceId(hipStream_t stream);
hipError_t hipGetDeviceProperties(hipDeviceProp_t* props, int device);
hipError_t hipGetLastError();

#endif // ZLOCM_RAND_HOST_HIP_RUNTIME_API_H_
