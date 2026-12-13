// hipcc: -fno-offload-uniform-block
// Kernels compiled for non-uniform workgroups, which hipExtModuleLaunchKernel may launch with a grid size that is
// not a multiple of the workgroup size. tests/integration/hip_hostcall.rs checks them.
#include <hip/hip_runtime.h>

// blockDim is the size of the work-item's own workgroup (smaller in the last one), so the work-item's place in the
// grid comes from the full workgroup size `lx` x `ly`.
extern "C" __global__ void sizes(unsigned* out, unsigned n, unsigned lx, unsigned ly) {
  unsigned x = threadIdx.x + blockIdx.x * lx, y = threadIdx.y + blockIdx.y * ly;
  unsigned i = y * n + x;
  out[4 * i] = blockDim.x;
  out[4 * i + 1] = blockDim.y;
  out[4 * i + 2] = threadIdx.x + threadIdx.y * blockDim.x;
  out[4 * i + 3] = __lane_id() | (gridDim.x << 8) | (gridDim.y << 16);
}
