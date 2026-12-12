// What rocRAND's device headers (cu/rocrand/) take from HIP, on CUDA: nvcc's runtime declarations and half type, and
// the platform macros HIP defines on NVIDIA (`__HIP_DEVICE_COMPILE__` in nvcc's device passes), which select the
// headers' non-AMD paths.
#ifndef ZLOCM_RAND_HIP_RUNTIME_H_
#define ZLOCM_RAND_HIP_RUNTIME_H_

#include <cuda_fp16.h>
#include <cuda_runtime.h>
#include <stdint.h>
#include <stdio.h>

#ifndef __HIP_PLATFORM_NVIDIA__
    #define __HIP_PLATFORM_NVIDIA__ 1
#endif
#ifndef __HIP_PLATFORM_NVCC__
    #define __HIP_PLATFORM_NVCC__ 1
#endif
#if defined(__CUDA_ARCH__) && !defined(__HIP_DEVICE_COMPILE__)
    #define __HIP_DEVICE_COMPILE__ 1
#endif

// The runtime API of rocRAND's host-only functions (rocrand.h's declarations, `rocrand_make_state_mtgp32`), which
// are compiled but never called.
typedef cudaStream_t hipStream_t;
typedef cudaError_t  hipError_t;
#define hipSuccess cudaSuccess
#define hipMemcpy cudaMemcpy
#define hipMemcpyDefault cudaMemcpyDefault
#define hipMemcpyHostToDevice cudaMemcpyHostToDevice

// HIP's warp shuffles within groups of `width` lanes, which rocRAND's MT19937 octo engine takes with every lane of
// the warp active.
#define __shfl(var, src_lane, width) __shfl_sync(0xffffffffu, (var), (src_lane), (width))
#define __shfl_up(var, delta, width) __shfl_up_sync(0xffffffffu, (var), (delta), (width))
#define __shfl_down(var, delta, width) __shfl_down_sync(0xffffffffu, (var), (delta), (width))

// CUDA 13 deprecates the 32-byte vector types without an alignment suffix, which rocRAND's Threefry4x64 uses.
#pragma nv_diag_suppress 1444

#endif // ZLOCM_RAND_HIP_RUNTIME_H_
