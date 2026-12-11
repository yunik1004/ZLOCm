// Kernels for zlocm's translation tests: compiled for each supported architecture by tests/data/build.sh.
#include <hip/hip_runtime.h>

extern "C" __global__ void add_one(float* out, const float* in, int n) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    if (i < n) out[i] = in[i] + 1.0f;
}

extern "C" __global__ void saxpy(float a, const float* x, float* y, int n) {
    for (int i = blockIdx.x * blockDim.x + threadIdx.x; i < n; i += blockDim.x * gridDim.x) y[i] = a * x[i] + y[i];
}

extern "C" __global__ void index_2d(int* out, int width) {
    int x = blockIdx.x * blockDim.x + threadIdx.x, y = blockIdx.y * blockDim.y + threadIdx.y;
    out[y * width + x] = x * 1000 + y;
}

extern "C" __global__ void clamp_diverge(int* data, int n) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    if (i >= n) return;
    int v = data[i];
    if (v < 0) v = -v * 2;
    else if (v > 100) v = 100;
    else v += 7;
    data[i] = v;
}

extern "C" __global__ void trap_when(const int* flag) {
    if (*flag == 7) __builtin_trap();
}
