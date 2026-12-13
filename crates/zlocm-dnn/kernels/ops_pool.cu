// MIOpen 7.2.4's pooling (projects/miopen/src/kernels/MIOpenPooling.cpp, MIOpenPoolingND.cpp,
// MIOpenPoolingForwardNaive.cpp, MIOpenPoolingBwd.cpp, MIOpenPoolingBwdND.cpp) over 2 or 3 spatial dimensions (a
// 2-dimensional one has depth 1), tensors N, C, D, H, W, in its kernels' order and precision: maxima compared in the
// data's type, the first strictly greater kept; averages summed in float (half's FLOAT_ACCUM, float's own) and
// scaled by the window's reciprocal; max pooling's backward adds in the data's type. The workspace holds one index
// per output element in the order of its lengths, as MIOpenPoolingForwardNaive.cpp and the solvers that transpose to
// NCDHW first store them. MIOpen's tiled kernels on strided NCHW/NCDHW tensors store at y's own offset and read at
// dy's (MIOpenPooling.cpp:240-251, MIOpenPoolingND.cpp:206-214), past the y.elements() indices the workspace holds
// where y has gaps and at other places where dy's strides differ from y's (ARCHITECTURE.md, deliberate deviations).
#include "amd_math.h"
#include "prec.cuh"

struct Pool {
    int k[3];
    int pad[3];
    int stride[3];
};

__device__ __forceinline__ void store_index(void* ws, int width, int64_t i, int64_t v) {
    switch (width) {
    case 1: ((uint8_t*)ws)[i] = (uint8_t)v; break;
    case 2: ((uint16_t*)ws)[i] = (uint16_t)v; break;
    case 4: ((uint32_t*)ws)[i] = (uint32_t)v; break;
    default: ((uint64_t*)ws)[i] = (uint64_t)v; break;
    }
}

__device__ __forceinline__ uint64_t load_index(const void* ws, int width, int64_t i) {
    switch (width) {
    case 1: return ((const uint8_t*)ws)[i];
    case 2: return ((const uint16_t*)ws)[i];
    case 4: return ((const uint32_t*)ws)[i];
    default: return ((const uint64_t*)ws)[i];
    }
}

// -MAX_VAL of MIOpen's float_types.h: the type's largest finite value, negated.
template <class P> __device__ __forceinline__ P lowest();
template <> __device__ __forceinline__ float lowest<float>() { return -3.402823466e+38f; }
template <> __device__ __forceinline__ __half lowest<__half>() { return __float2half_rn(-65504.f); }

// The reciprocal of a window's element count: approxRcp's `__builtin_amdgcn_rcpf` (v_rcp_f32,
// pooling_functions.h:46-63) for the excluding average, `1 / count` (HIP's correctly rounded division) for the
// including one.
__device__ __forceinline__ float inv_count(int mode, int count, int full) {
    return mode == 1 ? zlocm_amd::v_rcp_f32((float)(count == 0 ? 1 : count)) : 1.0f / (float)full;
}

// v_max of the data's type (fmaxf / __builtin_fmaxf16 in pooling_functions.h:44-46): the larger, -0 below +0, the
// other operand when one is NaN (`best` never is).
// Equal values are the same bits or two zeros, of which the result is +0 if either is.
__device__ __forceinline__ float amd_max(float best, float v) {
    return v > best ? v : v == best ? __uint_as_float(__float_as_uint(best) & __float_as_uint(v)) : best;
}
__device__ __forceinline__ __half amd_max(__half best, __half v) {
    return v > best ? v
                    : v == best ? __ushort_as_half(__half_as_ushort(best) & __half_as_ushort(v)) : best;
}

// Flags of the forward kernel: the naive one (MIOpenPoolingForwardNaive.cpp).
#define POOL_NAIVE 1

// mode: 0 max, 1 average excluding padding, 2 average including padding. The tiled kernels (MIOpenPooling.cpp,
// MIOpenPoolingND.cpp) take the maximum by `>` when they save indices and by fmax otherwise, and the excluding
// average's reciprocal by v_rcp_f32; the naive one (MIOpenPoolingForwardNaive.cpp:166-243) always by `>`, and the
// reciprocal by `1.f / pool_size` of an unsigned window size.
template <class T>
__device__ void pool_fwd_impl(Tensor x, const T* xp, Tensor y, T* yp, Pool p, int mode, void* ws, int width,
                              int image, int flags) {
    typedef typename Prec<T>::type P;
    const int64_t D = x.lens[2], H = x.lens[3], W = x.lens[4];
    const int64_t OD = y.lens[2], OH = y.lens[3], OW = y.lens[4];
    GRID_LOOP(i, y.numel()) {
        int64_t ow = i % OW, oh = (i / OW) % OH, od = (i / (OW * OH)) % OD;
        int64_t c = (i / (OW * OH * OD)) % y.lens[1], n = i / (OW * OH * OD * y.lens[1]);
        int64_t d1 = od * p.stride[0] - p.pad[0], h1 = oh * p.stride[1] - p.pad[1], w1 = ow * p.stride[2] - p.pad[2];
        int64_t de = min(d1 + p.k[0], D), he = min(h1 + p.k[1], H), we = min(w1 + p.k[2], W);
        int64_t ds = max(d1, (int64_t)0), hs = max(h1, (int64_t)0), wsx = max(w1, (int64_t)0);
        const T* base = xp + n * x.strides[0] + c * x.strides[1];
        T* o = yp + y.offset(i);
        if (mode == 0) {
            P best = lowest<P>();
            int64_t idx = 0;
            for (int64_t d = ds; d < de; ++d)
                for (int64_t h = hs; h < he; ++h)
                    for (int64_t w = wsx; w < we; ++w) {
                        P v = to_p(base[d * x.strides[2] + h * x.strides[3] + w * x.strides[4]]);
                        if (!ws && !(flags & POOL_NAIVE)) {
                            best = amd_max(best, v);
                        } else if (v > best) {
                            best = v;
                            idx = image ? (d * H + h) * W + w : ((d - d1) * p.k[1] + (h - h1)) * p.k[2] + (w - w1);
                        }
                    }
            *o = from_p<T>(best);
            if (ws) store_index(ws, width, i, idx);
        } else {
            float acc = 0.f;
            for (int64_t d = ds; d < de; ++d)
                for (int64_t h = hs; h < he; ++h)
                    for (int64_t w = wsx; w < we; ++w)
                        acc = acc + to_f(base[d * x.strides[2] + h * x.strides[3] + w * x.strides[4]]);
            float inv;
            if (flags & POOL_NAIVE) {
                uint32_t n = (uint32_t)(de - ds) * (uint32_t)(he - hs) * (uint32_t)(we - wsx);
                if (mode == 2) n = (uint32_t)(p.k[0] * p.k[1] * p.k[2]);
                inv = 1.0f / (float)(n == 0 ? 1u : n);
            } else {
                inv = inv_count(mode, (int)((de - ds) * (he - hs) * (we - wsx)), p.k[0] * p.k[1] * p.k[2]);
            }
            *o = from_f<T>(acc * inv);
        }
    }
}
ZLOCM_INSTANCE_T(pool_fwd, f32, float,
                 (Tensor x, const T* xp, Tensor y, T* yp, Pool p, int mode, void* ws, int width, int image,
                  int flags),
                 (x, xp, y, yp, p, mode, ws, width, image, flags))
ZLOCM_INSTANCE_T(pool_fwd, f16, __half,
                 (Tensor x, const T* xp, Tensor y, T* yp, Pool p, int mode, void* ws, int width, int image,
                  int flags),
                 (x, xp, y, yp, p, mode, ws, width, image, flags))

// Each input element gathers, over the outputs whose windows cover it in the order of their indices, the gradients
// its saved index names (max) or each gradient times its window's reciprocal (average: fused into the sum by
// MIOpenPoolingBwd.cpp, `fused`, not by MIOpenPoolingBwdND.cpp). Indices are read as the forward wrote them.
template <class T>
__device__ void pool_bwd_impl(Tensor dy, const T* dyp, Tensor dx, T* dxp, Pool p, int mode, const void* ws, int width,
                              int image, int fused) {
    typedef typename Prec<T>::type P;
    const int64_t D = dx.lens[2], H = dx.lens[3], W = dx.lens[4];
    const int64_t OD = dy.lens[2], OH = dy.lens[3], OW = dy.lens[4];
    GRID_LOOP(i, dx.numel()) {
        int64_t w = i % W, h = (i / W) % H, d = (i / (W * H)) % D;
        int64_t c = (i / (W * H * D)) % dx.lens[1], n = i / (W * H * D * dx.lens[1]);
        // Outputs o with o * stride - pad <= pos < o * stride - pad + k.
        int64_t lo[3], hi[3];
        int64_t pos[3] = {d, h, w}, outs[3] = {OD, OH, OW};
        for (int a = 0; a < 3; ++a) {
            int64_t q = pos[a] + p.pad[a];
            lo[a] = q < p.k[a] ? 0 : (q - p.k[a]) / p.stride[a] + 1;
            hi[a] = min(q / p.stride[a] + 1, outs[a]);
        }
        P sum = p_of<P>(0.f);
        float acc = 0.f;
        for (int64_t od = lo[0]; od < hi[0]; ++od)
            for (int64_t oh = lo[1]; oh < hi[1]; ++oh)
                for (int64_t ow = lo[2]; ow < hi[2]; ++ow) {
                    int64_t oi = ((((n * dy.lens[1]) + c) * OD + od) * OH + oh) * OW + ow;
                    const int64_t go = n * dy.strides[0] + c * dy.strides[1] + od * dy.strides[2] +
                                       oh * dy.strides[3] + ow * dy.strides[4];
                    const T g = dyp[go];
                    int64_t d1 = od * p.stride[0] - p.pad[0], h1 = oh * p.stride[1] - p.pad[1];
                    int64_t w1 = ow * p.stride[2] - p.pad[2];
                    if (mode == 0) {
                        uint64_t want = image ? (uint64_t)((d * H + h) * W + w)
                                              : (uint64_t)(((d - d1) * p.k[1] + (h - h1)) * p.k[2] + (w - w1));
                        if (load_index(ws, width, oi) == want) sum = sum + to_p(g);
                    } else {
                        int64_t de = min(d1 + p.k[0], D), he = min(h1 + p.k[1], H), we = min(w1 + p.k[2], W);
                        int count = (int)((de - max(d1, (int64_t)0)) * (he - max(h1, (int64_t)0)) *
                                          (we - max(w1, (int64_t)0)));
                        float inv = inv_count(mode, count, p.k[0] * p.k[1] * p.k[2]);
                        acc = fused ? fmaf(to_f(g), inv, acc) : acc + __fmul_rn(to_f(g), inv);
                    }
                }
        dxp[dx.offset(i)] = mode == 0 ? from_p<T>(sum) : from_f<T>(acc);
    }
}
ZLOCM_INSTANCE_T(pool_bwd, f32, float,
                 (Tensor dy, const T* dyp, Tensor dx, T* dxp, Pool p, int mode, const void* ws, int width, int image,
                  int fused),
                 (dy, dyp, dx, dxp, p, mode, ws, width, image, fused))
ZLOCM_INSTANCE_T(pool_bwd, f16, __half,
                 (Tensor dy, const T* dyp, Tensor dx, T* dxp, Pool p, int mode, const void* ws, int width, int image,
                  int fused),
                 (dy, dyp, dx, dxp, p, mode, ws, width, image, fused))
