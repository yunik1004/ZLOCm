// The function half of tests/image/hip_link.cpp's link.
#include <hip/hip_runtime.h>
__device__ float affine(float x) { return 3.0f * x + 1.0f; }
