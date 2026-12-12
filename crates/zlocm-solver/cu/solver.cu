// zlocm-solver's kernels: what hipSOLVER's functions need around cuSOLVER's. Each is instantiated for the element
// types f32, f64, c32 and c64 under the name `NAME_TYPE`.
#include <cstdint>

struct c32 {
    float x, y;
};
struct c64 {
    double x, y;
};

__device__ inline float conj_of(float v) { return v; }
__device__ inline double conj_of(double v) { return v; }
__device__ inline c32 conj_of(c32 v) { return {v.x, -v.y}; }
__device__ inline c64 conj_of(c64 v) { return {v.x, -v.y}; }

__device__ inline bool is_zero(float v) { return v == 0.0f; }
__device__ inline bool is_zero(double v) { return v == 0.0; }
__device__ inline bool is_zero(c32 v) { return v.x == 0.0f && v.y == 0.0f; }
__device__ inline bool is_zero(c64 v) { return v.x == 0.0 && v.y == 0.0; }

// Copies the rows x cols column-major matrix of each batch (grid z) from src to dst: as it is (mode 0), transposed
// (1) or conjugate-transposed (2), the transposes writing dst(j, i) = src(i, j).
template <typename T>
__device__ void move(const T* src, int64_t lds, int64_t strides, T* dst, int64_t ldd, int64_t strided, int rows,
                     int cols, int mode) {
    int64_t i = blockIdx.x * (int64_t)blockDim.x + threadIdx.x;
    int64_t j = blockIdx.y * (int64_t)blockDim.y + threadIdx.y;
    if (i >= rows || j >= cols) return;
    src += blockIdx.z * strides;
    dst += blockIdx.z * strided;
    T v = src[i + j * lds];
    if (mode == 0)
        dst[i + j * ldd] = v;
    else
        dst[j + i * ldd] = mode == 2 ? conj_of(v) : v;
}

// info = the first (1-based) zero of the n diagonal elements of the column-major a, 0 when none is.
template <typename T>
__device__ void zero_diagonal(const T* a, int64_t lda, int n, int* info) {
    if (blockIdx.x != 0 || threadIdx.x != 0) return;
    int found = 0;
    for (int i = 0; i < n && !found; i++)
        if (is_zero(a[i + i * lda])) found = i + 1;
    *info = found;
}

#define INSTANTIATE(T)                                                                                            \
    extern "C" __global__ void move_##T(const T* src, int64_t lds, int64_t strides, T* dst, int64_t ldd,            \
                                        int64_t strided, int rows, int cols, int mode) {                          \
        move(src, lds, strides, dst, ldd, strided, rows, cols, mode);                                             \
    }                                                                                                             \
    extern "C" __global__ void zero_diagonal_##T(const T* a, int64_t lda, int n, int* info) {                     \
        zero_diagonal(a, lda, n, info);                                                                           \
    }

typedef float f32;
typedef double f64;
INSTANTIATE(f32)
INSTANTIATE(f64)
INSTANTIATE(c32)
INSTANTIATE(c64)
