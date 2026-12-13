// Before the composable_kernel headers of an instance (dnn_conv_ck_amd.rs; zlocm_ck_end.hpp after them). hipRTC
// compiles CK as hipcc does: `__HIPCC_RTC__` (which hipRTC defines for hiprtc_runtime.h) undefined, so that CK
// takes its usual paths, and the rest of hip_runtime.h from hip/hip_runtime.h here.
//
// Two code objects are made of an instance. Without `ZLOCM_CK_SETUP`: CK's kernels, as CK's library compiles them,
// each one the device operation's invoker can launch. With it: `zlocm_ck_setup` (zlocm_ck_run.hpp), which runs the
// operation's host code (`MakeArgument`, `Invoker::Run`) on the device, recording the launches it makes; there the
// kernels are device functions, so that the host code can name them, and the record names a launch's kernel by
// its address (one function of the same name in the kernels' object).
#undef __HIPCC_RTC__
#include <hip/hip_runtime.h>
// The headers that declare one function separately for the host and the device, as they declare them.
#include "ck/ck.hpp"
#include "ck/utility/get_id.hpp"
#pragma clang force_cuda_host_device begin
#include "ck/utility/data_type.hpp"
#pragma clang force_cuda_host_device end
#include "ck/utility/f8_utils.hpp"
#include "ck/utility/type_convert.hpp"
#include "ck/utility/math_v2.hpp"
#include "ck/utility/magic_division.hpp"
#include "ck/tensor_operation/gpu/element/unary_element_wise_operation.hpp"
// The cache flushing of CK's timed runs, which launches a kernel from host code (and so cannot be parsed where
// kernels are device functions).
#pragma clang force_cuda_host_device begin
#include "ck/host_utility/flush_cache.hpp"
#pragma clang force_cuda_host_device end
#ifdef ZLOCM_CK_SETUP
#pragma push_macro("__global__")
#pragma push_macro("__launch_bounds__")
#undef __global__
#undef __launch_bounds__
#define __global__ __device__
#define __launch_bounds__(...)
#endif
// The rest, the device operations' host code among it, usable on both sides.
#pragma clang force_cuda_host_device begin
