// What every kernel file of zlocm-rocsparse shares: value types (rocSPARSE's complex types, laid out as
// rocsparse_float_complex and rocsparse_double_complex), their arithmetic, scalars passed by host value or device
// pointer, and the macros that instantiate a kernel template under C names the Rust side launches.
#pragma once
#include <stdint.h>

template <class R> struct cplx {
    R x, y;
};
typedef cplx<float> cf;
typedef cplx<double> cd;

template <class R> __device__ __forceinline__ cplx<R> operator+(cplx<R> a, cplx<R> b) { return {a.x + b.x, a.y + b.y}; }
template <class R> __device__ __forceinline__ cplx<R> operator-(cplx<R> a, cplx<R> b) { return {a.x - b.x, a.y - b.y}; }
template <class R> __device__ __forceinline__ cplx<R> operator-(cplx<R> a) { return {-a.x, -a.y}; }
template <class R> __device__ __forceinline__ cplx<R> operator*(cplx<R> a, cplx<R> b) {
    return {a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x};
}
template <class R> __device__ __forceinline__ cplx<R> operator/(cplx<R> a, cplx<R> b) {
    // Smith's algorithm, as std::complex division without overflow for large parts.
    if (fabs(b.x) >= fabs(b.y)) {
        R r = b.y / b.x, d = b.x + b.y * r;
        return {(a.x + a.y * r) / d, (a.y - a.x * r) / d};
    }
    R r = b.x / b.y, d = b.x * r + b.y;
    return {(a.x * r + a.y) / d, (a.y * r - a.x) / d};
}
template <class R> __device__ __forceinline__ cplx<R>& operator+=(cplx<R>& a, cplx<R> b) { return a = a + b; }
template <class R> __device__ __forceinline__ cplx<R>& operator-=(cplx<R>& a, cplx<R> b) { return a = a - b; }
template <class R> __device__ __forceinline__ cplx<R>& operator*=(cplx<R>& a, cplx<R> b) { return a = a * b; }
template <class R> __device__ __forceinline__ bool operator==(cplx<R> a, cplx<R> b) { return a.x == b.x && a.y == b.y; }
template <class R> __device__ __forceinline__ bool operator!=(cplx<R> a, cplx<R> b) { return !(a == b); }

// Real and complex alike.
template <class T> struct num;
template <> struct num<float> {
    typedef float real;
    static __device__ __forceinline__ float make(float r) { return r; }
};
template <> struct num<double> {
    typedef double real;
    static __device__ __forceinline__ double make(double r) { return r; }
};
template <> struct num<cf> {
    typedef float real;
    static __device__ __forceinline__ cf make(float r) { return {r, 0}; }
};
template <> struct num<cd> {
    typedef double real;
    static __device__ __forceinline__ cd make(double r) { return {r, 0}; }
};

template <class T> __device__ __forceinline__ T zero() { return num<T>::make(0); }
template <class T> __device__ __forceinline__ T one() { return num<T>::make(1); }
__device__ __forceinline__ float conj(float a) { return a; }
__device__ __forceinline__ double conj(double a) { return a; }
template <class R> __device__ __forceinline__ cplx<R> conj(cplx<R> a) { return {a.x, -a.y}; }
__device__ __forceinline__ float real(float a) { return a; }
__device__ __forceinline__ double real(double a) { return a; }
template <class R> __device__ __forceinline__ R real(cplx<R> a) { return a.x; }
__device__ __forceinline__ float imag(float) { return 0; }
__device__ __forceinline__ double imag(double) { return 0; }
template <class R> __device__ __forceinline__ R imag(cplx<R> a) { return a.y; }
__device__ __forceinline__ float absval(float a) { return fabsf(a); }
__device__ __forceinline__ double absval(double a) { return fabs(a); }
__device__ __forceinline__ float absval(cf a) { return hypotf(a.x, a.y); }
__device__ __forceinline__ double absval(cd a) { return hypot(a.x, a.y); }
// x * conj(y) when conjugating, else x * y.
template <class T> __device__ __forceinline__ T cj(T a, bool c) { return c ? conj(a) : a; }

__device__ __forceinline__ void atomic_add(float* p, float v) { atomicAdd(p, v); }
__device__ __forceinline__ void atomic_add(double* p, double v) { atomicAdd(p, v); }
template <class R> __device__ __forceinline__ void atomic_add(cplx<R>* p, cplx<R> v) {
    atomicAdd(&p->x, v.x);
    atomicAdd(&p->y, v.y);
}

// A scalar argument: read through p when it is not null (device pointer mode), else v.
template <class T> struct Scal {
    const T* p;
    T v;
    __device__ __forceinline__ T get() const { return p ? *p : v; }
};

// The global index of this thread and the number of threads of the grid, for grid-stride loops.
__device__ __forceinline__ int64_t tid() { return (int64_t)blockIdx.x * blockDim.x + threadIdx.x; }
__device__ __forceinline__ int64_t nthreads() { return (int64_t)gridDim.x * blockDim.x; }
#define GRID_LOOP(i, n) for (int64_t i = tid(); i < (int64_t)(n); i += nthreads())

// INST_T(name, PARAMS, ARGS): `extern "C" __global__ void name_s(PARAMS(float))` .. `name_z(PARAMS(cd))`, each
// calling `name<T> ARGS`, the template being a __device__ function.
#define INST1(name, t, T, PARAMS, ARGS) \
    extern "C" __global__ void name##_##t(PARAMS(T)) { name<T> ARGS; }
#define INST_T(name, PARAMS, ARGS)                \
    INST1(name, s, float, PARAMS, ARGS)           \
    INST1(name, d, double, PARAMS, ARGS)          \
    INST1(name, c, cf, PARAMS, ARGS)              \
    INST1(name, z, cd, PARAMS, ARGS)

// INST_TI(name, PARAMS, ARGS): the same over the value type and an index type I: name_s_i32 .. name_z_i64.
#define INST2(name, t, T, i, I, PARAMS, ARGS) \
    extern "C" __global__ void name##_##t##_##i(PARAMS(T, I)) { name<T, I> ARGS; }
#define INST_TI(name, PARAMS, ARGS)                         \
    INST2(name, s, float, i32, int32_t, PARAMS, ARGS)       \
    INST2(name, d, double, i32, int32_t, PARAMS, ARGS)      \
    INST2(name, c, cf, i32, int32_t, PARAMS, ARGS)          \
    INST2(name, z, cd, i32, int32_t, PARAMS, ARGS)          \
    INST2(name, s, float, i64, int64_t, PARAMS, ARGS)       \
    INST2(name, d, double, i64, int64_t, PARAMS, ARGS)      \
    INST2(name, c, cf, i64, int64_t, PARAMS, ARGS)          \
    INST2(name, z, cd, i64, int64_t, PARAMS, ARGS)

// INST_I(name, PARAMS, ARGS): over an index type only: name_i32, name_i64.
#define INST_I1(name, i, I, PARAMS, ARGS) \
    extern "C" __global__ void name##_##i(PARAMS(I)) { name<I> ARGS; }
#define INST_I(name, PARAMS, ARGS)                 \
    INST_I1(name, i32, int32_t, PARAMS, ARGS)      \
    INST_I1(name, i64, int64_t, PARAMS, ARGS)

// Kernels over (I, J): name_i32_i32, name_i64_i32, name_i64_i64, name_i32_i64.
#define INST_IJ1(name, i, I, j, J, PARAMS, ARGS) \
    extern "C" __global__ void name##_##i##_##j(PARAMS(I, J)) { name<I, J> ARGS; }
#define INST_IJ(name, PARAMS, ARGS)                                    \
    INST_IJ1(name, i32, int32_t, i32, int32_t, PARAMS, ARGS)           \
    INST_IJ1(name, i64, int64_t, i32, int32_t, PARAMS, ARGS)           \
    INST_IJ1(name, i64, int64_t, i64, int64_t, PARAMS, ARGS)           \
    INST_IJ1(name, i32, int32_t, i64, int64_t, PARAMS, ARGS)
// Kernels over (T, I, J): name_s_i32_i32 .. name_z_i32_i64.
#define INST_TIJ1(name, t, T, PARAMS, ARGS)                                                               \
    extern "C" __global__ void name##_##t##_i32_i32(PARAMS(T, int32_t, int32_t)) { name<T, int32_t, int32_t> ARGS; } \
    extern "C" __global__ void name##_##t##_i64_i32(PARAMS(T, int64_t, int32_t)) { name<T, int64_t, int32_t> ARGS; } \
    extern "C" __global__ void name##_##t##_i64_i64(PARAMS(T, int64_t, int64_t)) { name<T, int64_t, int64_t> ARGS; } \
    extern "C" __global__ void name##_##t##_i32_i64(PARAMS(T, int32_t, int64_t)) { name<T, int32_t, int64_t> ARGS; }
#define INST_TIJ(name, PARAMS, ARGS)          \
    INST_TIJ1(name, s, float, PARAMS, ARGS)   \
    INST_TIJ1(name, d, double, PARAMS, ARGS)  \
    INST_TIJ1(name, c, cf, PARAMS, ARGS)      \
    INST_TIJ1(name, z, cd, PARAMS, ARGS)

// Atomic minimum and maximum of a position of either index type.
__device__ __forceinline__ void atomic_min_idx(int32_t* p, int64_t v) { atomicMin(p, (int32_t)v); }
__device__ __forceinline__ void atomic_min_idx(int64_t* p, int64_t v) { atomicMin((long long*)p, (long long)v); }
__device__ __forceinline__ void atomic_max_idx(int32_t* p, int64_t v) { atomicMax(p, (int32_t)v); }
__device__ __forceinline__ void atomic_max_idx(int64_t* p, int64_t v) { atomicMax((long long*)p, (long long)v); }

// offs[0] = 0 and offs[i + 1] = counts[0] + .. + counts[i]: the offsets of n counts (offs holds n + 1), by one
// block of 1024 threads, so that offsets need no trip through the host. Every file has it.
extern "C" __global__ void scan_offsets_i64(int64_t n, const int64_t* counts, int64_t* offs) {
    __shared__ int64_t s[1024];
    __shared__ int64_t carry;
    if (threadIdx.x == 0) {
        carry = 0;
        offs[0] = 0;
    }
    __syncthreads();
    for (int64_t start = 0; start < n; start += 1024) {
        int64_t i = start + threadIdx.x;
        s[threadIdx.x] = i < n ? counts[i] : 0;
        __syncthreads();
        for (int off = 1; off < 1024; off *= 2) {
            int64_t v = threadIdx.x >= off ? s[threadIdx.x - off] : 0;
            __syncthreads();
            s[threadIdx.x] += v;
            __syncthreads();
        }
        if (i < n) offs[i + 1] = s[threadIdx.x] + carry;
        __syncthreads();
        if (threadIdx.x == 0) carry += s[1023];
        __syncthreads();
    }
}

// dst[i] = offs[i] + base for i < n, dst of 64-bit (wide) or 32-bit integers. Every file has it.
extern "C" __global__ void store_offsets(int64_t n, const int64_t* offs, int64_t base, void* dst, int64_t wide) {
    GRID_LOOP(i, n) {
        if (wide)
            ((int64_t*)dst)[i] = offs[i] + base;
        else
            ((int32_t*)dst)[i] = (int32_t)(offs[i] + base);
    }
}

// A kernel every file has, which loading the module looks up (`kernels::ready`).
extern "C" __global__ void zlocm_ready() {}
