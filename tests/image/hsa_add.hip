// The kernel tests/image/hsa_dispatch.c runs through an AQL queue: c[i] = a[i] + b[i] * scale.
#include <hip/hip_runtime.h>

extern "C" __global__ void add(int* c, const int* a, const int* b, int scale, int n) {
  int i = blockIdx.x * blockDim.x + threadIdx.x;
  if (i < n) c[i] = a[i] + b[i] * scale;
}
