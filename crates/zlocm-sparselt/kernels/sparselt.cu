// The activations hipSPARSELt applies to a matmul's output that cuSPARSELt does not: abs, leaky ReLU, sigmoid and
// tanh, applied in place to D after cuSPARSELt computed it, with rocSPARSELt's definitions.
#include <cuda_bf16.h>
#include <cuda_fp16.h>
#include <stdint.h>

// The activations, numbered as hipsparseLtMatmulDescAttribute_t numbers their switches.
enum { ABS = 9, LEAKYRELU = 10, SIGMOID = 12, TANH = 13 };

__device__ float activate(float x, int kind, float a, float b) {
    switch (kind) {
    case ABS: return fabsf(x);
    case LEAKYRELU: return x > 0.f ? x : x * a;
    case SIGMOID: return 1.f / (1.f + expf(-x));
    case TANH: return tanhf(x * a) * b;
    default: return x;
    }
}

__device__ float load(const float* p) { return *p; }
__device__ float load(const __half* p) { return __half2float(*p); }
__device__ float load(const __nv_bfloat16* p) { return __bfloat162float(*p); }
__device__ float load(const int8_t* p) { return *p; }
__device__ float load(const int32_t* p) { return (float)*p; }

__device__ void store(float* p, float v) { *p = v; }
__device__ void store(__half* p, float v) { *p = __float2half(v); }
__device__ void store(__nv_bfloat16* p, float v) { *p = __float2bfloat16(v); }
__device__ void store(int8_t* p, float v) { *p = (int8_t)fminf(fmaxf(rintf(v), -128.f), 127.f); }
__device__ void store(int32_t* p, float v) {
    *p = (int32_t)fminf(fmaxf(rintf(v), -2147483648.f), 2147483520.f);
}

// D (batches of rows x cols, column-major if `col_major`, leading dimension `ld`, `stride` apart) in place.
template <typename T>
__device__ void epilogue(uint64_t total, int64_t rows, int64_t cols, int64_t ld, int col_major, int64_t stride,
                         T* d, int kind, float a, float b) {
    uint64_t i = (uint64_t)blockIdx.x * blockDim.x + threadIdx.x;
    if (i >= total) return;
    uint64_t per = (uint64_t)rows * cols;
    int64_t batch = i / per, e = i % per;
    int64_t r = col_major ? e % rows : e / cols, c = col_major ? e / rows : e % cols;
    T* p = d + batch * stride + (col_major ? c * ld + r : r * ld + c);
    store(p, activate(load(p), kind, a, b));
}

#define EPILOGUE(T, s)                                                                                          \
    extern "C" __global__ void epilogue_##s(uint64_t total, int64_t rows, int64_t cols, int64_t ld, int col_major, \
                                            int64_t stride, T* d, int kind, float a, float b) {                \
        epilogue(total, rows, cols, ld, col_major, stride, d, kind, a, b);                                     \
    }

EPILOGUE(float, f32)
EPILOGUE(__half, f16)
EPILOGUE(__nv_bfloat16, bf16)
EPILOGUE(int8_t, i8)
EPILOGUE(int32_t, i32)
