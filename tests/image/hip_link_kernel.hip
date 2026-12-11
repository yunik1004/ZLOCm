// The kernel half of tests/image/hip_link.cpp's link: it calls `affine` of hip_link_device.hip.
#include <hip/hip_runtime.h>
__device__ float affine(float x);
extern "C" __global__ void scale(float* a, int n) {
  int i = blockIdx.x * blockDim.x + threadIdx.x;
  if (i < n) a[i] = affine(a[i]);
}
