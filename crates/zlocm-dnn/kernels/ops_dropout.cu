// MIOpen 7.2.4's dropout (`MIOpenDropoutHIP.cpp`): rocRAND's XORWOW states as `rocrand_init(seed, id, 0)` leaves
// them (rocRAND's own device header, vendored by zlocm-rand), one per thread, and `DropoutKernel`'s walk over the
// squashed 5-dimensional tensor: thread `sid` draws from state `sid` (never written back) for the elements
// `gid = sid, sid + threads, ...` of `total_work`, one element at a time, comparing `prng::xorwow_uniform`
// with the rate; the mask (one byte per element, 1 kept) goes to or comes from the reserve space at `gid`.
#include <hip/hip_runtime.h>

#include "rocrand/rocrand_xorwow.h"

#include <stdint.h>

// `prng::uniform_distribution` of MIOpen's `miopen_rocrand.hpp`.
__device__ __forceinline__ float miopen_uniform(rocrand_state_xorwow* s) {
    const float inv = 2.3283064e-10f;
    return inv + static_cast<float>(s->next()) * inv;
}

// `InitKernelStateHIP`.
extern "C" __global__ void dropout_init(rocrand_state_xorwow* state, unsigned long long seed,
                                        unsigned long long states) {
    for (unsigned long long gid = blockIdx.x * blockDim.x + threadIdx.x; gid < states;
         gid += (unsigned long long)blockDim.x * gridDim.x) {
        rocrand_state_xorwow s;
        rocrand_init(seed, gid, 0ULL, &s);
        state[gid] = s;
    }
}

// `dat_blk[i] * static_cast<F>(scale)` in the data type F: half by half; double by the float scale widened; the
// integers by the scale truncated, multiplied as int and narrowed back.
template <class F> struct Ops {
    static __device__ __forceinline__ F scale(F v, float s) { return (F)((int)v * (int)(F)s); }
};
template <> struct Ops<float> {
    static __device__ __forceinline__ float scale(float v, float s) { return v * s; }
};
template <> struct Ops<double> {
    static __device__ __forceinline__ double scale(double v, float s) { return v * (double)s; }
};
template <> struct Ops<__half> {
    static __device__ __forceinline__ __half scale(__half v, float s) { return __hmul(v, __float2half(s)); }
};

// `dropout_kernel` with RD_BLCK 1: `mask_mode` 0 draws the mask (writing it when `rsvsp`), 1 reads it. Offsets are
// in elements (x, y) and bytes (reserve), as MIOpen's.
template <class F>
__device__ void dropout_impl(const rocrand_state_xorwow* state, float dropout, float scale, uint64_t dim1,
                             uint64_t dim2, uint64_t dim3, uint64_t dim4, F* y, uint64_t os0, uint64_t os1,
                             uint64_t os2, uint64_t os3, const F* x, uint64_t is0, uint64_t is1, uint64_t is2,
                             uint64_t is3, uint8_t* rsv, uint64_t total_work, uint64_t in_offset, uint64_t out_offset,
                             uint64_t rsv_offset, int mask_mode, int rsvsp) {
    const uint64_t sid = threadIdx.x + (uint64_t)blockIdx.x * blockDim.x;
    rocrand_state_xorwow s;
    if (!mask_mode) s = state[sid];
    for (uint64_t gid = sid; gid < total_work; gid += (uint64_t)blockDim.x * gridDim.x) {
        const uint64_t i0 = gid / (dim1 * dim2 * dim3 * dim4);
        const uint64_t i1 = (gid / (dim2 * dim3 * dim4)) % dim1;
        const uint64_t i2 = (gid / (dim3 * dim4)) % dim2;
        const uint64_t i3 = (gid / dim4) % dim3;
        const uint64_t i4 = gid % dim4;
        const uint64_t x_idx = i0 * is0 + i1 * is1 + i2 * is2 + i3 * is3 + i4;
        const uint64_t y_idx = i0 * os0 + i1 * os1 + i2 * os2 + i3 * os3 + i4;
        const F dat = x[in_offset + x_idx];
        uint8_t kept;
        if (!mask_mode) {
            kept = miopen_uniform(&s) > dropout;
            if (rsvsp) rsv[rsv_offset + gid] = kept;
        } else {
            kept = rsv[rsv_offset + gid];
        }
        y[out_offset + y_idx] = kept ? Ops<F>::scale(dat, scale) : (F)0.f;
    }
}

#define DROPOUT_INSTANCE(SUFFIX, F)                                                                                   \
    extern "C" __global__ void dropout_##SUFFIX(                                                                      \
        const rocrand_state_xorwow* state, float dropout, float scale, uint64_t dim1, uint64_t dim2, uint64_t dim3,   \
        uint64_t dim4, F* y, uint64_t os0, uint64_t os1, uint64_t os2, uint64_t os3, const F* x, uint64_t is0,        \
        uint64_t is1, uint64_t is2, uint64_t is3, uint8_t* rsv, uint64_t total_work, uint64_t in_offset,              \
        uint64_t out_offset, uint64_t rsv_offset, int mask_mode, int rsvsp) {                                         \
        dropout_impl<F>(state, dropout, scale, dim1, dim2, dim3, dim4, y, os0, os1, os2, os3, x, is0, is1, is2, is3, \
                        rsv, total_work, in_offset, out_offset, rsv_offset, mask_mode, rsvsp);                        \
    }
DROPOUT_INSTANCE(f32, float)
DROPOUT_INSTANCE(f16, __half)
DROPOUT_INSTANCE(f64, double)
DROPOUT_INSTANCE(i8, int8_t)
DROPOUT_INSTANCE(i32, int32_t)
