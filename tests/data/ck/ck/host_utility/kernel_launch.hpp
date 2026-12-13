// composable_kernel's kernel launches (ck/host_utility/kernel_launch.hpp) for its host code run on the device:
// each launch, and the preprocessing (a memset) before it, recorded (hip/hip_runtime.h) rather than made.
#pragma once
#include <hip/hip_runtime.h>
#include "ck/ck.hpp"
#include "ck/stream_config.hpp"
#include "ck/host_utility/hip_check_error.hpp"

template <typename... Args, typename F>
__host__ __device__ float
launch_and_time_kernel(const StreamConfig&, F kernel, dim3 grid, dim3 block, std::size_t lds, Args... args)
{
    zlocm_ck::launch(kernel, grid, block, lds, args...);
    return 0;
}

template <typename... Args, typename F, typename PreProcessFunc>
__host__ __device__ float launch_and_time_kernel_with_preprocess(const StreamConfig&,
                                                                 PreProcessFunc preprocess,
                                                                 F kernel,
                                                                 dim3 grid,
                                                                 dim3 block,
                                                                 std::size_t lds,
                                                                 Args... args)
{
    preprocess();
    zlocm_ck::launch(kernel, grid, block, lds, args...);
    return 0;
}
