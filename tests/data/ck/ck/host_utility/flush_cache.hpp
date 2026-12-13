// composable_kernel's cache flushing for timed runs (ck/host_utility/flush_cache.hpp) for its host code run on the
// device: composable_kernel's, but for the launch after a preprocessing step, recorded (hip/hip_runtime.h) rather
// than made, as kernel_launch.hpp's launches are, and the instruction cache flush (a kernel launch) doing nothing
// in the device operations' code (to zlocm_ck_end.hpp).
#pragma once
#include "ck/host_utility/kernel_launch.hpp"

#define launch_and_time_kernel_with_preprocess zlocm_ck_launch_and_time_kernel_with_preprocess
#include_next "ck/host_utility/flush_cache.hpp"
#undef launch_and_time_kernel_with_preprocess

namespace ck {
namespace utility {
template <bool TimePreprocess,
          typename GemmArgs,
          typename... Args,
          typename F,
          typename PreProcessFunc>
__host__ __device__ float launch_and_time_kernel_with_preprocess(const StreamConfig&,
                                                                 PreProcessFunc preprocess,
                                                                 F kernel,
                                                                 dim3 grid,
                                                                 dim3 block,
                                                                 std::size_t lds,
                                                                 GemmArgs& gemm_args,
                                                                 Args... args)
{
    preprocess();
    zlocm_ck::launch(kernel, grid, block, lds, gemm_args, args...);
    return 0;
}
} // namespace utility
} // namespace ck

namespace ck {
namespace utility {
__host__ __device__ inline void zlocm_ck_flush_icache() {}
} // namespace utility
} // namespace ck
#define flush_icache zlocm_ck_flush_icache
