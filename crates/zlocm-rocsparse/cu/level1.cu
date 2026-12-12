// Sparse level 1 kernels (level1.rs).
#include "common.cuh"

#define AXPYI_P(T) int64_t nnz, Scal<T> alpha, const T* x_val, const int32_t* x_ind, T* y, uint32_t base
template <class T> __device__ void axpyi(AXPYI_P(T)) {
    T a = alpha.get();
    GRID_LOOP(i, nnz) y[x_ind[i] - base] += a * x_val[i];
}
INST_T(axpyi, AXPYI_P, (nnz, alpha, x_val, x_ind, y, base))

// result = sum of x_val[i] * y[x_ind[i] - base] (conj(x_val[i]) when `conj_x`): one block of 256 threads.
// Indices of type I (32- or 64-bit).
#define DOTI_P(T, I) int64_t nnz, const T* x_val, const I* x_ind, const T* y, T* result, uint32_t base, bool conj_x
template <class T, class I> __device__ void doti(DOTI_P(T, I)) {
    __shared__ T part[256];
    T sum = zero<T>();
    for (int64_t i = threadIdx.x; i < nnz; i += blockDim.x) sum += cj(x_val[i], conj_x) * y[x_ind[i] - base];
    part[threadIdx.x] = sum;
    __syncthreads();
    for (int s = blockDim.x / 2; s > 0; s /= 2) {
        if ((int)threadIdx.x < s) part[threadIdx.x] += part[threadIdx.x + s];
        __syncthreads();
    }
    if (threadIdx.x == 0) *result = part[0];
}
INST_TI(doti, DOTI_P, (nnz, x_val, x_ind, y, result, base, conj_x))

// x_val[i] = y[x_ind[i] - base], and y there zeroed when `zero_y`.
#define GTHR_P(T) int64_t nnz, T* y, T* x_val, const int32_t* x_ind, uint32_t base, bool zero_y
template <class T> __device__ void gthr(GTHR_P(T)) {
    GRID_LOOP(i, nnz) {
        int64_t j = x_ind[i] - base;
        x_val[i] = y[j];
        if (zero_y) y[j] = zero<T>();
    }
}
INST_T(gthr, GTHR_P, (nnz, y, x_val, x_ind, base, zero_y))

// Givens rotation of the sparse x and the dense y at x's indices.
#define ROTI_P(T) int64_t nnz, T* x_val, const int32_t* x_ind, T* y, Scal<T> c, Scal<T> s, uint32_t base
template <class T> __device__ void roti(ROTI_P(T)) {
    T cv = c.get(), sv = s.get();
    GRID_LOOP(i, nnz) {
        int64_t j = x_ind[i] - base;
        T xr = x_val[i], yr = y[j];
        x_val[i] = cv * xr + sv * yr;
        y[j] = cv * yr - sv * xr;
    }
}
INST_T(roti, ROTI_P, (nnz, x_val, x_ind, y, c, s, base))

// y[x_ind[i] - base] = x_val[i]; name_i for rocsparse_int values.
#define SCTR_P(T) int64_t nnz, const T* x_val, const int32_t* x_ind, T* y, uint32_t base
template <class T> __device__ void sctr(SCTR_P(T)) {
    GRID_LOOP(i, nnz) y[x_ind[i] - base] = x_val[i];
}
INST_T(sctr, SCTR_P, (nnz, x_val, x_ind, y, base))
INST1(sctr, i, int32_t, SCTR_P, (nnz, x_val, x_ind, y, base))
