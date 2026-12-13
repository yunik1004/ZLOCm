// What the kernels reproducing rocSPARSE 7.2.4's generic products share (spmv.cu, spmvf.cu, spmm.cu, sddmm.cu): the
// compute types T of its kernels (float, double, rocsparse_float_complex, rocsparse_double_complex, int32_t, and
// _Float16 for SDDMM), values of any data type read as T the way its kernels convert them, results stored back,
// scalars, its arithmetic operation by operation (amd.cuh), and the wavefront operations of a 64-lane gfx950
// wavefront on 32-lane warps.
//
// The wavefront model: one CUDA thread is one AMD lane, and the 64 lanes of AMD wavefront w of a block are threads
// 64 w .. 64 w + 63 (two warps). Lane-to-lane operations within 32 lanes are warp shuffles; those spanning 64
// lanes go through shared memory, the two warps meeting at named barrier 1 + w (`wf_bar`), so a block that uses
// them has at most 960 threads.
#pragma once
#include "amd.cuh"
#include <cuda_fp16.h>
#include <type_traits>

// rocsparse_indextype and rocsparse_datatype values.
#define RSP_I64 3
#define RSP_F16 150
#define RSP_F32 151
#define RSP_F64 152
#define RSP_C32 154
#define RSP_C64 155
#define RSP_I8 160
#define RSP_U8 161
#define RSP_I32 162
#define RSP_U32 163
#define RSP_BF16 168

typedef __half hf;

namespace amd {
// Integer arithmetic (int32_t compute type): wrapping, rocsparse::fma<int32_t> is p * q + r.
__device__ __forceinline__ int32_t add(int32_t a, int32_t b) { return (int32_t)((uint32_t)a + (uint32_t)b); }
__device__ __forceinline__ int32_t sub(int32_t a, int32_t b) { return (int32_t)((uint32_t)a - (uint32_t)b); }
__device__ __forceinline__ int32_t mul(int32_t a, int32_t b) { return (int32_t)((uint32_t)a * (uint32_t)b); }
__device__ __forceinline__ int32_t fma(int32_t a, int32_t b, int32_t c) { return add(mul(a, b), c); }
// _Float16 arithmetic: each operation rounded to half precision (gfx950's v_add_f16, v_mul_f16, v_fma_f16).
__device__ __forceinline__ hf add(hf a, hf b) { return __hadd_rn(a, b); }
__device__ __forceinline__ hf sub(hf a, hf b) { return __hsub_rn(a, b); }
__device__ __forceinline__ hf mul(hf a, hf b) { return __hmul_rn(a, b); }
__device__ __forceinline__ hf fma(hf a, hf b, hf c) { return __hfma(a, b, c); }
} // namespace amd

__device__ __forceinline__ int32_t conj(int32_t a) { return a; }
__device__ __forceinline__ hf conj(hf a) { return a; }

// T's zero and one, and comparisons as rocSPARSE's kernels make them (`alpha != static_cast<T>(0)`).
template <class T> struct rsp;
template <> struct rsp<float> {
    static __device__ __forceinline__ float of(double re, double) { return (float)re; }
    static __device__ __forceinline__ bool is(float a, double re) { return a == (float)re; }
};
template <> struct rsp<double> {
    static __device__ __forceinline__ double of(double re, double) { return re; }
    static __device__ __forceinline__ bool is(double a, double re) { return a == re; }
};
template <> struct rsp<cf> {
    static __device__ __forceinline__ cf of(double re, double im) { return {(float)re, (float)im}; }
    static __device__ __forceinline__ bool is(cf a, double re) { return a.x == (float)re && a.y == 0.0f; }
};
template <> struct rsp<cd> {
    static __device__ __forceinline__ cd of(double re, double im) { return {re, im}; }
    static __device__ __forceinline__ bool is(cd a, double re) { return a.x == re && a.y == 0.0; }
};
template <> struct rsp<int32_t> {
    static __device__ __forceinline__ int32_t of(double re, double) { return (int32_t)re; }
    static __device__ __forceinline__ bool is(int32_t a, double re) { return a == (int32_t)re; }
};
template <> struct rsp<hf> {
    static __device__ __forceinline__ hf of(double re, double) { return __double2half(re); }
    static __device__ __forceinline__ bool is(hf a, double re) { return __half2float(a) == (float)re; }
};
template <class T> __device__ __forceinline__ T tz() { return rsp<T>::of(0, 0); }
template <class T> __device__ __forceinline__ T tone() { return rsp<T>::of(1, 0); }
// a == 0 and a == 1 in T.
template <class T> __device__ __forceinline__ bool is0(T a) { return rsp<T>::is(a, 0); }
template <class T> __device__ __forceinline__ bool is1(T a) { return rsp<T>::is(a, 1); }

__device__ __forceinline__ float bf16_value(uint16_t b) { return __uint_as_float((uint32_t)b << 16); }

// Entry k of an array of data type dt as T, converted as rocSPARSE's kernels convert their operands (implicit and
// static_cast conversions: exact widening, double to float rounded to nearest, a real number as a complex one).
template <class T> __device__ __forceinline__ T ldv(const void* p, int dt, int64_t k) {
    if constexpr (std::is_same<T, float>::value) {
        switch (dt) {
        case RSP_F16: return __half2float(((const hf*)p)[k]);
        case RSP_BF16: return bf16_value(((const uint16_t*)p)[k]);
        case RSP_F64: return (float)((const double*)p)[k];
        case RSP_I8: return (float)((const int8_t*)p)[k];
        case RSP_I32: return (float)((const int32_t*)p)[k];
        default: return ((const float*)p)[k];
        }
    } else if constexpr (std::is_same<T, double>::value) {
        switch (dt) {
        case RSP_F32: return (double)((const float*)p)[k];
        case RSP_F16: return (double)__half2float(((const hf*)p)[k]);
        case RSP_BF16: return (double)bf16_value(((const uint16_t*)p)[k]);
        case RSP_I8: return (double)((const int8_t*)p)[k];
        case RSP_I32: return (double)((const int32_t*)p)[k];
        default: return ((const double*)p)[k];
        }
    } else if constexpr (std::is_same<T, cf>::value) {
        switch (dt) {
        case RSP_F32: return {((const float*)p)[k], 0.0f};
        case RSP_F64: return {(float)((const double*)p)[k], 0.0f};
        case RSP_C64: { cd v = ((const cd*)p)[k]; return {(float)v.x, (float)v.y}; }
        default: return ((const cf*)p)[k];
        }
    } else if constexpr (std::is_same<T, cd>::value) {
        switch (dt) {
        case RSP_F32: return {(double)((const float*)p)[k], 0.0};
        case RSP_F64: return {((const double*)p)[k], 0.0};
        case RSP_C32: { cf v = ((const cf*)p)[k]; return {(double)v.x, (double)v.y}; }
        default: return ((const cd*)p)[k];
        }
    } else if constexpr (std::is_same<T, int32_t>::value) {
        switch (dt) {
        case RSP_I8: return (int32_t)((const int8_t*)p)[k];
        case RSP_U8: return (int32_t)((const uint8_t*)p)[k];
        default: return ((const int32_t*)p)[k];
        }
    } else {
        switch (dt) {
        case RSP_F32: return __float2half_rn(((const float*)p)[k]);
        default: return ((const hf*)p)[k];
        }
    }
}

// rocsparse_bfloat16's operator=(float): the upper 16 bits (truncation).
__device__ __forceinline__ uint16_t bf16_assign(float f) { return (uint16_t)(__float_as_uint(f) >> 16); }
// rocsparse_bfloat16(float), the constructor static_cast uses: rounded to nearest even, NaN kept a NaN.
__device__ __forceinline__ uint16_t bf16_cast(float f) {
    uint32_t u = __float_as_uint(f);
    if (~u & 0x7f800000u) u += 0x7fffu + ((u >> 16) & 1u);
    else if (u & 0xffffu) u |= 0x10000u;
    return (uint16_t)(u >> 16);
}

// Stores v at entry k of an array of data type dt as the assignment `y[k] = v` of rocSPARSE's kernels does (a
// bfloat16 truncated by its operator=(float), a half rounded to nearest even).
template <class T> __device__ __forceinline__ void stv(void* p, int dt, int64_t k, T v) {
    if constexpr (std::is_same<T, float>::value) {
        switch (dt) {
        case RSP_F16: ((hf*)p)[k] = __float2half_rn(v); break;
        case RSP_BF16: ((uint16_t*)p)[k] = bf16_assign(v); break;
        default: ((float*)p)[k] = v;
        }
    } else if constexpr (std::is_same<T, hf>::value) {
        switch (dt) {
        case RSP_F32: ((float*)p)[k] = __half2float(v); break;
        default: ((hf*)p)[k] = v;
        }
    } else {
        ((T*)p)[k] = v;
    }
}

// The same store as `y[k] = static_cast<Y>(v)` (a bfloat16 rounded to nearest even).
template <class T> __device__ __forceinline__ void stv_cast(void* p, int dt, int64_t k, T v) {
    if constexpr (std::is_same<T, float>::value) {
        if (dt == RSP_BF16) {
            ((uint16_t*)p)[k] = bf16_cast(v);
            return;
        }
    }
    stv<T>(p, dt, k, v);
}

// Index k of an array of index type it (rocsparse_indextype), as a 64-bit integer.
__device__ __forceinline__ int64_t ldi(const void* p, int it, int64_t k) {
    return it == RSP_I64 ? ((const int64_t*)p)[k] : (int64_t)((const int32_t*)p)[k];
}

// A scalar (generic.rs's `Sc`): read through p, of data type dt, on the device, else the host value v (a real or
// complex number of dt decoded to double precision). `get<T>` converts it as rocSPARSE converts scalars to the
// compute type.
struct Sc {
    const void* p;
    int64_t dt;
    double v[2];
    template <class T> __device__ __forceinline__ T get() const {
        return p ? ldv<T>(p, (int)dt, 0) : rsp<T>::of(v[0], v[1]);
    }
};

// Atomic additions as rocsparse::atomic_add does them (a complex number part by part).
__device__ __forceinline__ void atomic_add(int32_t* p, int32_t v) { atomicAdd(p, v); }

// ---- wavefronts ----

// The barrier of this thread's 64-lane wavefront (both of its warps).
__device__ __forceinline__ void wf_bar() {
    asm volatile("bar.sync %0, 64;" ::"r"(1 + (int)(threadIdx.x >> 6)) : "memory");
}

// Warp shuffles of any compute type.
template <class T> __device__ __forceinline__ T shfl_xor(unsigned mask, T v, int o) {
    if constexpr (std::is_same<T, cf>::value || std::is_same<T, cd>::value) {
        return {__shfl_xor_sync(mask, v.x, o), __shfl_xor_sync(mask, v.y, o)};
    } else {
        return __shfl_xor_sync(mask, v, o);
    }
}
template <class T> __device__ __forceinline__ T shfl(unsigned mask, T v, int src, int width) {
    if constexpr (std::is_same<T, cf>::value || std::is_same<T, cd>::value) {
        return {__shfl_sync(mask, v.x, src, width), __shfl_sync(mask, v.y, src, width)};
    } else {
        return __shfl_sync(mask, v, src, width);
    }
}

// The lanes of this thread's group of W lanes (W a power of two up to 32) as a warp mask.
__device__ __forceinline__ unsigned group_mask(int W) {
    if (W >= 32) return 0xffffffffu;
    unsigned lane = threadIdx.x & 31;
    return ((1u << W) - 1) << (lane & ~(unsigned)(W - 1));
}

// rocsparse::wfreduce_sum<W>: the sum of v over the W lanes (W a power of two up to 64) of this thread's group, as
// gfx950's DPP reduction makes it: lane W - 1 ends with the balanced tree of pairwise sums of neighbouring lanes
// (row_shr 1, 2, 4, 8, row_bcast 15, row_bcast 31), which an xor butterfly computes in every lane, additions being
// commutative. All W lanes call it together; W = 64 needs the block's threads below 960.
template <class T> __device__ __forceinline__ T wf_sum(T v, int W) {
    const unsigned mask = group_mask(W);
    const int w = W < 32 ? W : 32;
    for (int o = 1; o < w; o <<= 1) v = amd::add(v, shfl_xor(mask, v, o));
    if (W == 64) {
        __shared__ T part[32];
        const int warp = threadIdx.x >> 5;
        if ((threadIdx.x & 31) == 0) part[warp] = v;
        wf_bar();
        const T other = part[warp ^ 1];
        wf_bar();
        // Lane 63 adds the low half's sum (row_bcast 31) to its own.
        v = (warp & 1) ? amd::add(v, other) : amd::add(other, v);
    }
    return v;
}

// INST_V(name, PARAMS, ARGS): `extern "C" __global__ void name_s(PARAMS(float))` .. name_z (cd) and name_i
// (int32_t), each calling `name<T> ARGS`; INST_VH adds name_h (_Float16).
#define INST_V1(name, t, T, PARAMS, ARGS) \
    extern "C" __global__ void name##_##t(PARAMS(T)) { name<T> ARGS; }
#define INST_V(name, PARAMS, ARGS)                \
    INST_V1(name, s, float, PARAMS, ARGS)         \
    INST_V1(name, d, double, PARAMS, ARGS)        \
    INST_V1(name, c, cf, PARAMS, ARGS)            \
    INST_V1(name, z, cd, PARAMS, ARGS)            \
    INST_V1(name, i, int32_t, PARAMS, ARGS)
#define INST_VH(name, PARAMS, ARGS)  \
    INST_V(name, PARAMS, ARGS)       \
    INST_V1(name, h, hf, PARAMS, ARGS)
