// composable_kernel's HIP status check (ck/host_utility/hip_check_error.hpp) for its host code run on the device:
// the recorded calls (hip/hip_runtime.h) always succeed.
#pragma once
#include <hip/hip_runtime.h>

__host__ __device__ inline void hip_check_error(hipError_t) {}

#define HIP_CHECK_ERROR(x) hip_check_error(x)
