// Helpers of the extra and generic kernels (extra.cu, generic.cu): sparse sources by row, instantiation over
// offset and index types, sorting within a thread.
#pragma once
#include "common.cuh"

// A CSR-like matrix by rows: offsets p (absent when null), indices i, values v, index base.
template <class I, class J> struct Src {
    const I* p;
    const J* i;
    const void* v;
    int64_t base;
    __device__ __forceinline__ bool on() const { return p != nullptr; }
    __device__ __forceinline__ int64_t begin(int64_t r) const { return (int64_t)p[r] - base; }
    __device__ __forceinline__ int64_t end(int64_t r) const { return (int64_t)p[r + 1] - base; }
    __device__ __forceinline__ int64_t col(int64_t k) const { return (int64_t)i[k] - base; }
    template <class T> __device__ __forceinline__ T val(int64_t k) const { return ((const T*)v)[k]; }
};

// INST_IJ(name, PARAMS, ARGS): name_ii, name_li, name_ll over the offset type I and the index type J (i: int32,
// l: int64).
#define INST_IJ1(name, s, I, J, PARAMS, ARGS) \
    extern "C" __global__ void name##_##s(PARAMS(I, J)) { name<I, J> ARGS; }
#define INST_IJ(name, PARAMS, ARGS)                         \
    INST_IJ1(name, ii, int32_t, int32_t, PARAMS, ARGS)      \
    INST_IJ1(name, li, int64_t, int32_t, PARAMS, ARGS)      \
    INST_IJ1(name, ll, int64_t, int64_t, PARAMS, ARGS)

// INST_TIJ(name, PARAMS, ARGS): name_s_ii .. name_z_ll over the value type too.
#define INST_TIJ1(name, t, T, s, I, J, PARAMS, ARGS) \
    extern "C" __global__ void name##_##t##_##s(PARAMS(T, I, J)) { name<T, I, J> ARGS; }
#define INST_TIJ_T(name, t, T, PARAMS, ARGS)                       \
    INST_TIJ1(name, t, T, ii, int32_t, int32_t, PARAMS, ARGS)      \
    INST_TIJ1(name, t, T, li, int64_t, int32_t, PARAMS, ARGS)      \
    INST_TIJ1(name, t, T, ll, int64_t, int64_t, PARAMS, ARGS)
#define INST_TIJ(name, PARAMS, ARGS)              \
    INST_TIJ_T(name, s, float, PARAMS, ARGS)      \
    INST_TIJ_T(name, d, double, PARAMS, ARGS)     \
    INST_TIJ_T(name, c, cf, PARAMS, ARGS)         \
    INST_TIJ_T(name, z, cd, PARAMS, ARGS)

// Sorts a[0..n) ascending (heap sort: no extra memory, n log n).
template <class K> __device__ void heap_sort(K* a, int64_t n) {
    auto sift = [&](int64_t root, int64_t end) {
        while (2 * root + 1 < end) {
            int64_t child = 2 * root + 1;
            if (child + 1 < end && a[child] < a[child + 1]) child++;
            if (a[root] < a[child]) {
                K t = a[root];
                a[root] = a[child];
                a[child] = t;
                root = child;
            } else {
                return;
            }
        }
    };
    for (int64_t s = n / 2 - 1; s >= 0; s--) sift(s, n);
    for (int64_t e = n - 1; e > 0; e--) {
        K t = a[0];
        a[0] = a[e];
        a[e] = t;
        sift(0, e);
    }
}

// The position of c in the sorted a[lo..hi), or -1.
template <class J> __device__ __forceinline__ int64_t find(const J* a, int64_t lo, int64_t hi, int64_t c, int64_t base) {
    while (lo < hi) {
        int64_t mid = (lo + hi) / 2;
        int64_t v = (int64_t)a[mid] - base;
        if (v == c) return mid;
        if (v < c) lo = mid + 1; else hi = mid;
    }
    return -1;
}
