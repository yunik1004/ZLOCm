// What zlocm-rocsolver's kernels share: the four element types (float, double and their complex pairs, laid out
// as rocBLAS's), batches of matrices and vectors as rocSOLVER passes them (`Buf`: strided or an array of pointers,
// integers of 32 or 64 bits), block reductions, and the instantiation of each kernel for every type.
//
// Every kernel solves one problem per thread block of NT threads and walks the batch with its grid (blockIdx.x,
// gridDim.x apart). Device routines named `b_*` are block-wide: every thread of the block calls them.
#pragma once
#include <stdint.h>

typedef long long i64;

#define NT 256

template <class R> struct cpx {
    R x, y;
};
typedef cpx<float> cf;
typedef cpx<double> cd;

template <class T> struct tr;
template <> struct tr<float> {
    typedef float R;
    static constexpr bool cx = false;
};
template <> struct tr<double> {
    typedef double R;
    static constexpr bool cx = false;
};
template <> struct tr<cf> {
    typedef float R;
    static constexpr bool cx = true;
};
template <> struct tr<cd> {
    typedef double R;
    static constexpr bool cx = true;
};

template <class R> __device__ __forceinline__ cpx<R> operator+(cpx<R> a, cpx<R> b) { return {a.x + b.x, a.y + b.y}; }
template <class R> __device__ __forceinline__ cpx<R> operator-(cpx<R> a, cpx<R> b) { return {a.x - b.x, a.y - b.y}; }
template <class R> __device__ __forceinline__ cpx<R> operator-(cpx<R> a) { return {-a.x, -a.y}; }
template <class R> __device__ __forceinline__ cpx<R> operator*(cpx<R> a, cpx<R> b) {
    return {a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x};
}
template <class R> __device__ __forceinline__ cpx<R> operator*(cpx<R> a, R b) { return {a.x * b, a.y * b}; }
template <class R> __device__ __forceinline__ cpx<R> operator*(R b, cpx<R> a) { return {a.x * b, a.y * b}; }
template <class R> __device__ __forceinline__ cpx<R> operator/(cpx<R> a, R b) { return {a.x / b, a.y / b}; }
template <class R> __device__ __forceinline__ cpx<R> operator/(cpx<R> a, cpx<R> b) {
    // Smith's algorithm.
    if (fabs(b.x) >= fabs(b.y)) {
        R r = b.y / b.x, d = b.x + r * b.y;
        return {(a.x + a.y * r) / d, (a.y - a.x * r) / d};
    }
    R r = b.x / b.y, d = b.y + r * b.x;
    return {(a.x * r + a.y) / d, (a.y * r - a.x) / d};
}
template <class R> __device__ __forceinline__ cpx<R> &operator+=(cpx<R> &a, cpx<R> b) { return a = a + b; }
template <class R> __device__ __forceinline__ cpx<R> &operator-=(cpx<R> &a, cpx<R> b) { return a = a - b; }
template <class R> __device__ __forceinline__ cpx<R> &operator*=(cpx<R> &a, cpx<R> b) { return a = a * b; }
template <class R> __device__ __forceinline__ cpx<R> &operator*=(cpx<R> &a, R b) { return a = a * b; }
template <class R> __device__ __forceinline__ cpx<R> &operator/=(cpx<R> &a, cpx<R> b) { return a = a / b; }
template <class R> __device__ __forceinline__ cpx<R> &operator/=(cpx<R> &a, R b) { return a = a / b; }
template <class R> __device__ __forceinline__ bool operator==(cpx<R> a, cpx<R> b) { return a.x == b.x && a.y == b.y; }
template <class R> __device__ __forceinline__ bool operator!=(cpx<R> a, cpx<R> b) { return !(a == b); }

__device__ __forceinline__ float re(float a) { return a; }
__device__ __forceinline__ double re(double a) { return a; }
template <class R> __device__ __forceinline__ R re(cpx<R> a) { return a.x; }
__device__ __forceinline__ float im(float) { return 0; }
__device__ __forceinline__ double im(double) { return 0; }
template <class R> __device__ __forceinline__ R im(cpx<R> a) { return a.y; }
__device__ __forceinline__ float conj(float a) { return a; }
__device__ __forceinline__ double conj(double a) { return a; }
template <class R> __device__ __forceinline__ cpx<R> conj(cpx<R> a) { return {a.x, -a.y}; }
__device__ __forceinline__ float aabs(float a) { return fabsf(a); }
__device__ __forceinline__ double aabs(double a) { return fabs(a); }
template <class R> __device__ __forceinline__ R aabs(cpx<R> a) { return hypot(a.x, a.y); }
// |re| + |im|, the magnitude LAPACK's and rocBLAS's iamax compare.
template <class T> __device__ __forceinline__ typename tr<T>::R abs1(T a) { return fabs(re(a)) + fabs(im(a)); }
template <class T> __device__ __forceinline__ typename tr<T>::R norm2(T a) { return re(a) * re(a) + im(a) * im(a); }

// The value re + i im of type T (im dropped for real types).
template <class T> __device__ __forceinline__ T mk(typename tr<T>::R r, typename tr<T>::R i = 0);
template <> __device__ __forceinline__ float mk<float>(float r, float) { return r; }
template <> __device__ __forceinline__ double mk<double>(double r, double) { return r; }
template <> __device__ __forceinline__ cf mk<cf>(float r, float i) { return {r, i}; }
template <> __device__ __forceinline__ cd mk<cd>(double r, double i) { return {r, i}; }

template <class R> __device__ __forceinline__ R eps();
template <> __device__ __forceinline__ float eps<float>() { return 5.9604645e-08f; }   // 2^-24, LAPACK's slamch('E')
template <> __device__ __forceinline__ double eps<double>() { return 1.1102230246251565e-16; }
template <class R> __device__ __forceinline__ R sfmin();
template <> __device__ __forceinline__ float sfmin<float>() { return 1.17549435e-38f; }
template <> __device__ __forceinline__ double sfmin<double>() { return 2.2250738585072014e-308; }
template <class R> __device__ __forceinline__ R huge_val();
template <> __device__ __forceinline__ float huge_val<float>() { return 3.4028235e38f; }
template <> __device__ __forceinline__ double huge_val<double>() { return 1.7976931348623157e308; }

template <class T> __device__ __forceinline__ void swapv(T &a, T &b) {
    T t = a;
    a = b;
    b = t;
}

// A batch of arrays as rocSOLVER passes it: the array of problem j starts `off` elements after `p + j * stride`
// (strided) or after `((T**)p)[j]` (`arr`: an array of pointers). Integer arrays have 64-bit elements when `wide`.
struct Buf {
    void *p;
    i64 stride;
    i64 off;
    int arr;
    int wide;
};

template <class T> __device__ __forceinline__ T *ptr(const Buf &b, i64 j) {
    if (!b.p) return nullptr;
    T *base = b.arr ? ((T *const *)b.p)[j] : (T *)b.p + j * b.stride;
    return base + b.off;
}

// An integer array of a batch: 32- or 64-bit elements.
struct Ints {
    void *p;
    int wide;
    __device__ __forceinline__ i64 get(i64 i) const { return wide ? ((const i64 *)p)[i] : ((const int *)p)[i]; }
    __device__ __forceinline__ void set(i64 i, i64 v) const {
        if (wide)
            ((i64 *)p)[i] = v;
        else
            ((int *)p)[i] = (int)v;
    }
    __device__ __forceinline__ bool null() const { return p == nullptr; }
};

__device__ __forceinline__ Ints iptr(const Buf &b, i64 j) {
    if (!b.p) return {nullptr, b.wide};
    if (b.arr) return {(char *)((void *const *)b.p)[j] + b.off * (b.wide ? 8 : 4), b.wide};
    return {(char *)b.p + (j * b.stride + b.off) * (b.wide ? 8 : 4), b.wide};
}

#define BATCH for (i64 bj = blockIdx.x; bj < batch; bj += gridDim.x)
#define TID ((int)threadIdx.x)

// Sums v over the block; every thread gets the sum.
template <class T> __device__ T b_sum(T v) {
    __shared__ alignas(16) char raw[NT * sizeof(T)];
    T *s = (T *)raw;
    __syncthreads();
    s[TID] = v;
    __syncthreads();
    for (int h = NT / 2; h > 0; h >>= 1) {
        if (TID < h) s[TID] += s[TID + h];
        __syncthreads();
    }
    T r = s[0];
    __syncthreads();
    return r;
}

// The largest of v over the block.
template <class R> __device__ R b_max(R v) {
    __shared__ R s[NT];
    __syncthreads();
    s[TID] = v;
    __syncthreads();
    for (int h = NT / 2; h > 0; h >>= 1) {
        if (TID < h) s[TID] = s[TID] > s[TID + h] ? s[TID] : s[TID + h];
        __syncthreads();
    }
    R r = s[0];
    __syncthreads();
    return r;
}

// The index of the first largest v over the block (each thread gives its candidate v, i; i < 0 for none).
template <class R> __device__ i64 b_argmax(R v, i64 i) {
    __shared__ R s[NT];
    __shared__ i64 k[NT];
    __syncthreads();
    s[TID] = v;
    k[TID] = i;
    __syncthreads();
    for (int h = NT / 2; h > 0; h >>= 1) {
        if (TID < h) {
            R a = s[TID], b = s[TID + h];
            i64 ia = k[TID], ib = k[TID + h];
            if (ia < 0 || (ib >= 0 && (b > a || (b == a && ib < ia)) ) || (ib >= 0 && a != a)) {
                s[TID] = b;
                k[TID] = ib;
            }
        }
        __syncthreads();
    }
    i64 r = k[0];
    __syncthreads();
    return r;
}

// A value thread 0 computed, given to every thread.
template <class T> __device__ T b_bcast(T v) {
    __shared__ alignas(16) char raw[sizeof(T)];
    __syncthreads();
    if (TID == 0) *(T *)raw = v;
    __syncthreads();
    T r = *(T *)raw;
    __syncthreads();
    return r;
}

// Instantiates the kernel template NAME for each type as the C function NAME_s, NAME_d, NAME_c and NAME_z (ARGS:
// its parameter list, which names no element type: arrays are `Buf`s, real scalars `double`s; CALL: the arguments).
#define INST1(NAME, P, TT, ARGS, CALL)                                                                              \
    extern "C" __global__ void __launch_bounds__(NT) NAME##_##P ARGS { NAME<TT> CALL; }
#define INST(NAME, ARGS, CALL)                                                                                       \
    INST1(NAME, s, float, ARGS, CALL)                                                                                \
    INST1(NAME, d, double, ARGS, CALL)                                                                               \
    INST1(NAME, c, cf, ARGS, CALL)                                                                                   \
    INST1(NAME, z, cd, ARGS, CALL)
#define INST_REAL(NAME, ARGS, CALL)                                                                                  \
    INST1(NAME, s, float, ARGS, CALL)                                                                                \
    INST1(NAME, d, double, ARGS, CALL)
