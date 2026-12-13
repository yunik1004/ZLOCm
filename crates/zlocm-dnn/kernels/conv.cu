// MIOpen's direct naive convolutions (ConvDirectNaiveConv{Fwd,Bwd,Wrw}): a port of the non-packed kernels of
// naive_conv.cpp (src/kernels/gpu_reference_kernel), with the arithmetic and addressing of MIOpen 7.2.4's.
//
// Sums: float, half and bfloat16 in double, int8 in int32 (wrapping), each term one product added in the loops'
// order: forward NCHW channels, then depth, height and width taps; forward NHWC the taps, then channels innermost;
// backward data the same with the output channels of the group; backward weights batch, then output depth, height
// and width. The result is written as applyalphaBetaUpdate does: converted (half and bfloat16 through float,
// bfloat16 rounded to nearest even, int8 the low byte) when alpha is 1 and beta 0, else alpha * sum + old * beta in
// the sum's type with alpha and beta converted to it first, the first product fused into the add as AMD's compiler
// contracts it.
//
// Addressing: each tensor's own stride per dimension, the group's that of C times C per group (K for y and the
// filter). MIOpen's invokers pass the stride left of C divided by the group count as the group's (`SplitStrideCtoGC`)
// and the arrays sorted ascending (`MakeStrideArray`), which misreads tensors that are not packed; zlocm reads them as
// their strides say (docs/ARCHITECTURE.md). One thread per element written; the 2-dimensional kernels are the
// 3-dimensional ones with depth 1 (a depth stride of 0).
#include "common.cuh"

struct NaiveParams {
    // Per-dimension strides in elements: x and y (n, g, c or k, d, h, w), the filter (g, k, c, z, y, x).
    uint64_t xs[6];
    uint64_t ws[6];
    uint64_t ys[6];
    int32_t n, g, cg, kg;
    int32_t di, hi, wi, od, oh, ow, fz, fy, fx;
    int32_t sz, sy, sx, dz, dy, dx, pz, py, px;
    // The NHWC / NDHWC kernels' loop order; a 3-dimensional problem (the thread mapping of NDHWC).
    int32_t nhwc, three;
};

// naive_conv.cpp's cast_to and convert_fp32_to_bf16 (MIOPEN_USE_RNE_BFLOAT16 1).
__device__ __forceinline__ uint16_t bf16_rne(float f) {
    uint32_t u = __float_as_uint(f);
    if ((~u & 0x7f800000u) == 0) {
        if ((u & 0xffffu) != 0) u |= 0x10000u;
    } else {
        u += 0x7fffu + ((u >> 16) & 1u);
    }
    return (uint16_t)(u >> 16);
}

template <class A, class T> __device__ __forceinline__ A acc_of(T v) { return (A)v; }
template <> __device__ __forceinline__ double acc_of<double, __half>(__half v) { return (double)__half2float(v); }
template <> __device__ __forceinline__ double acc_of<double, __nv_bfloat16>(__nv_bfloat16 v) {
    return (double)__bfloat162float(v);
}
template <> __device__ __forceinline__ int32_t acc_of<int32_t, double>(double v) { return (int32_t)v; }
template <> __device__ __forceinline__ int32_t acc_of<int32_t, float>(float v) { return (int32_t)v; }

template <class T, class A> __device__ __forceinline__ T out_of(A v) { return (T)v; }
template <> __device__ __forceinline__ __half out_of<__half, double>(double v) { return __float2half((float)v); }
template <> __device__ __forceinline__ __nv_bfloat16 out_of<__nv_bfloat16, double>(double v) {
    return __ushort_as_bfloat16(bf16_rne((float)v));
}
template <> __device__ __forceinline__ int8_t out_of<int8_t, int32_t>(int32_t v) { return (int8_t)(v & 0xff); }

// `value += a * b`: one fused multiply-add (exact products for the types MIOpen has kernels for); integers wrap.
__device__ __forceinline__ double mac(double acc, double a, double b) { return __fma_rn(a, b, acc); }
__device__ __forceinline__ int32_t mac(int32_t acc, int32_t a, int32_t b) {
    return (int32_t)((uint32_t)acc + (uint32_t)a * (uint32_t)b);
}
// `alpha * value + old * beta`, contracted as fma(alpha, value, old * beta).
__device__ __forceinline__ double combine(double alpha, double v, double old, double beta) {
    return __fma_rn(alpha, v, __dmul_rn(old, beta));
}
__device__ __forceinline__ int32_t combine(int32_t alpha, int32_t v, int32_t old, int32_t beta) {
    return (int32_t)((uint32_t)alpha * (uint32_t)v + (uint32_t)old * (uint32_t)beta);
}

// applyalphaBetaUpdate.
template <class TO, class A> __device__ __forceinline__ void update(TO* o, A v, double alpha, double beta) {
    if (alpha == 1.0 && beta == 0.0) {
        *o = out_of<TO, A>(v);
        return;
    }
    *o = out_of<TO, A>(combine(acc_of<A, double>(alpha), v, acc_of<A, TO>(*o), acc_of<A, double>(beta)));
}

// The thread of MIOpen's launch that computes an element (`threadIdx.x + blockIdx.x * blockDim.x`, blocks of 256):
// naive_conv.cpp's block and thread mapping of the element's layout and dimensions (fp8_naive_conv.cpp's NCHW
// kernels map as naive_conv.cpp's). Only the stochastic rounding of 8-bit floating conversions reads it.
__device__ __forceinline__ uint32_t launch_thread(int64_t bid, int64_t tid) {
    return (uint32_t)(bid * 256 + tid % 256);
}

// The loops of naive_conv_fwd_{nchw,ncdhw,nhwc,ndhwc}: y = conv(x, w). `lx(i, t)` and `lw(i, t)` read element i of x
// and w as the sum's type (t: the launch thread), `up(i, v)` writes the sum of y's element i.
template <class A, class LX, class LW, class UP> __device__ void fwd_loops(const NaiveParams& p, LX lx, LW lw, UP up) {
    const int64_t total = (int64_t)p.n * p.g * p.kg * p.od * p.oh * p.ow;
    GRID_LOOP(i, total) {
        int64_t t = i;
        const int iwo = (int)(t % p.ow);
        t /= p.ow;
        const int iho = (int)(t % p.oh);
        t /= p.oh;
        const int ido = (int)(t % p.od);
        t /= p.od;
        const int ik = (int)(t % p.kg);
        t /= p.kg;
        const int ig = (int)(t % p.g);
        const int in = (int)(t / p.g);
        uint32_t thread;
        if (!p.nhwc)
            thread = launch_thread(((int64_t)ig * p.n + in) * p.kg + ik, ((int64_t)ido * p.oh + iho) * p.ow + iwo);
        else if (!p.three)
            thread = launch_thread((int64_t)in * p.oh + iho, (int64_t)iwo * p.g * p.kg + (int64_t)ig * p.kg + ik);
        else
            thread = launch_thread(((int64_t)ig * p.n + in) * p.od + ido, ((int64_t)iho * p.ow + iwo) * p.kg + ik);
        const size_t x0 = (size_t)in * p.xs[0] + (size_t)ig * p.xs[1];
        const size_t w0 = (size_t)ig * p.ws[0] + (size_t)ik * p.ws[1];
        A value = 0;
        auto tap = [&](int ic, int iz, int iy, int ix) {
            const int cur_d = p.sz * ido - p.pz + p.dz * iz;
            const int cur_h = p.sy * iho - p.py + p.dy * iy;
            const int cur_w = p.sx * iwo - p.px + p.dx * ix;
            if (cur_d < 0 || cur_d >= p.di || cur_h < 0 || cur_h >= p.hi || cur_w < 0 || cur_w >= p.wi) return;
            const size_t i_idx = x0 + (size_t)ic * p.xs[2] + (size_t)cur_d * p.xs[3] + (size_t)cur_h * p.xs[4] +
                                 (size_t)cur_w * p.xs[5];
            const size_t f_idx =
                w0 + (size_t)ic * p.ws[2] + (size_t)iz * p.ws[3] + (size_t)iy * p.ws[4] + (size_t)ix * p.ws[5];
            value = mac(value, lx(i_idx, thread), lw(f_idx, thread));
        };
        if (p.nhwc) {
            for (int iz = 0; iz < p.fz; iz++)
                for (int iy = 0; iy < p.fy; iy++)
                    for (int ix = 0; ix < p.fx; ix++)
                        for (int ic = 0; ic < p.cg; ic++) tap(ic, iz, iy, ix);
        } else {
            for (int ic = 0; ic < p.cg; ic++)
                for (int iz = 0; iz < p.fz; iz++)
                    for (int iy = 0; iy < p.fy; iy++)
                        for (int ix = 0; ix < p.fx; ix++) tap(ic, iz, iy, ix);
        }
        const size_t o_idx = (size_t)in * p.ys[0] + (size_t)ig * p.ys[1] + (size_t)ik * p.ys[2] +
                             (size_t)ido * p.ys[3] + (size_t)iho * p.ys[4] + (size_t)iwo * p.ys[5];
        up(o_idx, value);
    }
}

// A backward data tap's output position along one dimension: valid when non-negative, a multiple of the stride and
// within the output (the division truncating, as C's).
__device__ __forceinline__ bool bwd_pos(int cur, int s, int len, int* q) {
    bool valid = !(cur < 0 || cur % s);
    cur /= s;
    *q = cur;
    return valid && cur < len;
}

// The loops of naive_conv_bwd_{nchw,ncdhw,nhwc,ndhwc}: dx = conv_backward_data(dy, w); `ly` and `lw` read dy and w,
// `up` writes dx.
template <class A, class LY, class LW, class UP> __device__ void bwd_loops(const NaiveParams& p, LY ly, LW lw, UP up) {
    const int64_t total = (int64_t)p.n * p.g * p.cg * p.di * p.hi * p.wi;
    GRID_LOOP(i, total) {
        int64_t t = i;
        const int iwi = (int)(t % p.wi);
        t /= p.wi;
        const int ihi = (int)(t % p.hi);
        t /= p.hi;
        const int idi = (int)(t % p.di);
        t /= p.di;
        const int ic = (int)(t % p.cg);
        t /= p.cg;
        const int ig = (int)(t % p.g);
        const int in = (int)(t / p.g);
        uint32_t thread;
        if (!p.nhwc)
            thread = launch_thread(((int64_t)ig * p.n + in) * p.cg + ic, ((int64_t)idi * p.hi + ihi) * p.wi + iwi);
        else if (!p.three)
            thread = launch_thread((int64_t)in * p.hi + ihi, (int64_t)iwi * p.g * p.cg + (int64_t)ig * p.cg + ic);
        else
            thread = launch_thread(((int64_t)ig * p.n + in) * p.di + idi, ((int64_t)ihi * p.wi + iwi) * p.cg + ic);
        const size_t y0 = (size_t)in * p.ys[0] + (size_t)ig * p.ys[1];
        const size_t w0 = (size_t)ig * p.ws[0] + (size_t)ic * p.ws[2];
        A value = 0;
        auto tap = [&](int ik, int iz, int iy, int ix) {
            int cur_do, cur_ho, cur_wo;
            const bool vd = bwd_pos(idi + p.pz - p.dz * iz, p.sz, p.od, &cur_do);
            const bool vh = bwd_pos(ihi + p.py - p.dy * iy, p.sy, p.oh, &cur_ho);
            const bool vw = bwd_pos(iwi + p.px - p.dx * ix, p.sx, p.ow, &cur_wo);
            if (!(vd && vh && vw)) return;
            const size_t o_idx = y0 + (size_t)ik * p.ys[2] + (size_t)cur_do * p.ys[3] + (size_t)cur_ho * p.ys[4] +
                                 (size_t)cur_wo * p.ys[5];
            const size_t f_idx =
                w0 + (size_t)ik * p.ws[1] + (size_t)iz * p.ws[3] + (size_t)iy * p.ws[4] + (size_t)ix * p.ws[5];
            value = mac(value, ly(o_idx, thread), lw(f_idx, thread));
        };
        if (p.nhwc) {
            for (int iz = 0; iz < p.fz; iz++)
                for (int iy = 0; iy < p.fy; iy++)
                    for (int ix = 0; ix < p.fx; ix++)
                        for (int ik = 0; ik < p.kg; ik++) tap(ik, iz, iy, ix);
        } else {
            for (int ik = 0; ik < p.kg; ik++)
                for (int iz = 0; iz < p.fz; iz++)
                    for (int iy = 0; iy < p.fy; iy++)
                        for (int ix = 0; ix < p.fx; ix++) tap(ik, iz, iy, ix);
        }
        const size_t i_idx = (size_t)in * p.xs[0] + (size_t)ig * p.xs[1] + (size_t)ic * p.xs[2] +
                             (size_t)idi * p.xs[3] + (size_t)ihi * p.xs[4] + (size_t)iwi * p.xs[5];
        up(i_idx, value);
    }
}

// The loops of naive_conv_wrw_{nchw,ncdhw,nhwc,ndhwc}: dw = conv_backward_weights(x, dy); `lx` and `ly` read x and
// dy, `up` writes dw.
template <class A, class LX, class LY, class UP> __device__ void wrw_loops(const NaiveParams& p, LX lx, LY ly, UP up) {
    const int64_t total = (int64_t)p.g * p.kg * p.cg * p.fz * p.fy * p.fx;
    GRID_LOOP(i, total) {
        int64_t t = i;
        const int ix = (int)(t % p.fx);
        t /= p.fx;
        const int iy = (int)(t % p.fy);
        t /= p.fy;
        const int iz = (int)(t % p.fz);
        t /= p.fz;
        const int ic = (int)(t % p.cg);
        t /= p.cg;
        const int ik = (int)(t % p.kg);
        const int ig = (int)(t / p.kg);
        const int64_t tid = p.nhwc ? (((int64_t)iz * p.fy + iy) * p.fx + ix) * p.cg + ic
                                   : (((int64_t)ic * p.fz + iz) * p.fy + iy) * p.fx + ix;
        const uint32_t thread = launch_thread((int64_t)ig * p.kg + ik, tid);
        const size_t x0 = (size_t)ig * p.xs[1] + (size_t)ic * p.xs[2];
        const size_t y0 = (size_t)ig * p.ys[1] + (size_t)ik * p.ys[2];
        A value = 0;
        for (int in = 0; in < p.n; in++)
            for (int ido = 0; ido < p.od; ido++) {
                const int cur_d = p.sz * ido - p.pz + p.dz * iz;
                const bool vd = !(cur_d < 0 || cur_d >= p.di);
                for (int iho = 0; iho < p.oh; iho++) {
                    const int cur_h = p.sy * iho - p.py + p.dy * iy;
                    const bool vh = !(cur_h < 0 || cur_h >= p.hi);
                    for (int iwo = 0; iwo < p.ow; iwo++) {
                        const int cur_w = p.sx * iwo - p.px + p.dx * ix;
                        const bool vw = !(cur_w < 0 || cur_w >= p.wi);
                        if (!(vd && vh && vw)) continue;
                        const size_t i_idx = x0 + (size_t)in * p.xs[0] + (size_t)cur_d * p.xs[3] +
                                             (size_t)cur_h * p.xs[4] + (size_t)cur_w * p.xs[5];
                        const size_t o_idx = y0 + (size_t)in * p.ys[0] + (size_t)ido * p.ys[3] +
                                             (size_t)iho * p.ys[4] + (size_t)iwo * p.ys[5];
                        value = mac(value, lx(i_idx, thread), ly(o_idx, thread));
                    }
                }
            }
        const size_t f_idx = (size_t)ig * p.ws[0] + (size_t)ik * p.ws[1] + (size_t)ic * p.ws[2] +
                             (size_t)iz * p.ws[3] + (size_t)iy * p.ws[4] + (size_t)ix * p.ws[5];
        up(f_idx, value);
    }
}

// naive_conv.cpp's kernels: every element read as the sum's type, applyalphaBetaUpdate.
template <class TI, class TO, class A>
__device__ void naive_fwd(const TI* x, const TI* w, TO* y, const NaiveParams& p, double alpha, double beta) {
    fwd_loops<A>(
        p, [&](size_t i, uint32_t) { return acc_of<A, TI>(x[i]); }, [&](size_t i, uint32_t) { return acc_of<A, TI>(w[i]); },
        [&](size_t i, A v) { update(y + i, v, alpha, beta); });
}
template <class T, class A>
__device__ void naive_bwd(T* x, const T* w, const T* y, const NaiveParams& p, double alpha, double beta) {
    bwd_loops<A>(
        p, [&](size_t i, uint32_t) { return acc_of<A, T>(y[i]); }, [&](size_t i, uint32_t) { return acc_of<A, T>(w[i]); },
        [&](size_t i, A v) { update(x + i, v, alpha, beta); });
}
template <class T, class A>
__device__ void naive_wrw(const T* x, T* w, const T* y, const NaiveParams& p, double alpha, double beta) {
    wrw_loops<A>(
        p, [&](size_t i, uint32_t) { return acc_of<A, T>(x[i]); }, [&](size_t i, uint32_t) { return acc_of<A, T>(y[i]); },
        [&](size_t i, A v) { update(w + i, v, alpha, beta); });
}

// The kernels naive_conv.cpp defines (DEFINE_2D/3D_NAIVE_CONV_KERNEL): float, half and bfloat16 ("ushort") in every
// direction, double sums; and, outside MIOpen's list, double (zlocm's fallback for other solvers, which MIOpen's
// naive solvers never take).
#define CONV_TYPES(SUFFIX, T)                                                                                        \
    extern "C" __global__ void conv_fwd_##SUFFIX(const T* x, const T* w, T* y, NaiveParams p, double alpha,          \
                                                 double beta) {                                                      \
        naive_fwd<T, T, double>(x, w, y, p, alpha, beta);                                                            \
    }                                                                                                                \
    extern "C" __global__ void conv_bwd_data_##SUFFIX(T* x, const T* w, const T* y, NaiveParams p, double alpha,     \
                                                      double beta) {                                                 \
        naive_bwd<T, double>(x, w, y, p, alpha, beta);                                                               \
    }                                                                                                                \
    extern "C" __global__ void conv_bwd_weights_##SUFFIX(const T* x, T* w, const T* y, NaiveParams p, double alpha,  \
                                                         double beta) {                                              \
        naive_wrw<T, double>(x, w, y, p, alpha, beta);                                                               \
    }

CONV_TYPES(f32, float)
CONV_TYPES(f16, __half)
CONV_TYPES(bf16, __nv_bfloat16)
CONV_TYPES(f64, double)

// int8 forward convolutions: int8 data and filter, int32 sums, int8 (the low byte), int32 or
// float output.
extern "C" __global__ void conv_fwd_i8_i8(const int8_t* x, const int8_t* w, int8_t* y, NaiveParams p, double alpha,
                                          double beta) {
    naive_fwd<int8_t, int8_t, int32_t>(x, w, y, p, alpha, beta);
}
extern "C" __global__ void conv_fwd_i8_i32(const int8_t* x, const int8_t* w, int32_t* y, NaiveParams p,
                                           double alpha, double beta) {
    naive_fwd<int8_t, int32_t, int32_t>(x, w, y, p, alpha, beta);
}
extern "C" __global__ void conv_fwd_i8_f32(const int8_t* x, const int8_t* w, float* y, NaiveParams p, double alpha,
                                           double beta) {
    naive_fwd<int8_t, float, int32_t>(x, w, y, p, alpha, beta);
}

// ---- fp8_naive_conv.cpp: 8-bit floating tensors and tensors with a cast type ----
//
// Each element a direction reads (forward x and w, backward data dy and w, backward weights x and dy) is converted to
// its tensor's cast type with hip_float8.hpp's conversions (MIOPEN_FP8_IEEE_EXPONENT_BIAS 0, MIOPEN_FP8_CLIPPING 1),
// rounded as the convolution descriptor asks (stochastic: fp8_naive_conv.cpp's draft_rng of the element, the launch
// thread and the seed); the products summed in double in naive_conv.cpp's order for the layout; the sum written
// converted to the written tensor's type (`static_cast<TO>(double)`) through applyalphaBetaUpdate. Where MIOpen
// 7.2.4 errs this computes what its kernels mean to (docs/ARCHITECTURE.md lists the deviations): any layout,
// dimension count and strides the solver takes; a tensor without a cast type read as it is (MIOpen converts it to
// float8); the filter's own bits for its random bits (MIOpen's forward kernel reads the input at the filter's index);
// an 8-bit element's own byte (MIOpen reads 4 bytes from it); a conversion between the two 8-bit kinds by value
// (hip_f8's converting constructor keeps the bits); bfloat16 through float (MIOpen declares no definition); alpha and
// beta.

// miopenDataType_t values.
enum : int32_t { T_HALF = 0, T_FLOAT = 1, T_INT32 = 2, T_INT8 = 3, T_BF16 = 5, T_DOUBLE = 6, T_FP8 = 7, T_BF8 = 8 };

// hip_f8_impl.hpp cast_to_f8<wm, we, T, negative_zero_nan = true, clip = true>: `x` holds the bits of a float
// (mfmt 23) or half (mfmt 10).
template <int wm, int we> __device__ uint8_t cast_to_f8(uint32_t x, int mfmt, bool stoch, uint32_t rng) {
    uint32_t head, mantissa, sign;
    int exponent, bias;
    if (mfmt == 23) {
        head = x & 0xFF800000u;
        mantissa = x & 0x7FFFFFu;
        exponent = (head >> 23) & 0xFF;
        sign = head >> 31;
        bias = 127;
        if ((x & 0x7F800000u) == 0x7F800000u) return 0x80;
    } else {
        head = x & 0xFC00u;
        mantissa = x & 0x3FFu;
        exponent = (head >> 10) & 0x1F;
        sign = head >> 15;
        bias = 15;
        if ((x & 0x7C00u) == 0x7C00u) return 0x80;
    }
    if (x == 0) return 0;
    const int f8_bias = (1 << (we - 1)) - 1 + 1;
    const int f8_denormal_act_exponent = 1 - f8_bias;
    int act_exponent, f8_exponent, exponent_diff;
    if (exponent == 0) {
        act_exponent = exponent - bias + 1;
        exponent_diff = f8_denormal_act_exponent - act_exponent;
    } else {
        act_exponent = exponent - bias;
        exponent_diff = act_exponent <= f8_denormal_act_exponent ? f8_denormal_act_exponent - act_exponent : 0;
        mantissa += 1u << mfmt;
    }
    bool midpoint = exponent_diff <= wm && (mantissa & ((1u << (mfmt - wm + exponent_diff)) - 1)) ==
                                               (1u << (mfmt - wm + exponent_diff - 1));
    if (exponent_diff > 0)
        mantissa >>= exponent_diff;
    else if (exponent_diff == -1)
        mantissa <<= -exponent_diff;
    bool implicit_one = mantissa & (1u << mfmt);
    f8_exponent = (act_exponent + exponent_diff) + f8_bias - (implicit_one ? 0 : 1);
    uint32_t drop_mask = (1u << (mfmt - wm)) - 1;
    bool odd = mantissa & (1u << (mfmt - wm));
    mantissa += (stoch ? rng : (midpoint ? (odd ? mantissa : mantissa - 1) : mantissa)) & drop_mask;
    if (f8_exponent == 0) {
        if ((1u << mfmt) & mantissa) f8_exponent = 1;
    } else if ((1u << (mfmt + 1)) & mantissa) {
        mantissa >>= 1;
        f8_exponent++;
    }
    mantissa >>= (mfmt - wm);
    const int max_exp = (1 << we) - 1;
    if (f8_exponent > max_exp) {
        mantissa = (1u << wm) - 1;
        f8_exponent = max_exp;
    }
    if (f8_exponent == 0 && mantissa == 0) return 0;
    mantissa &= (1u << wm) - 1;
    return (uint8_t)((sign << 7) | ((uint32_t)f8_exponent << wm) | mantissa);
}

// hip_f8_impl.hpp cast_from_f8<wm, we, float, negative_zero_nan = true>.
template <int wm, int we> __device__ float cast_from_f8(uint8_t x) {
    if (x == 0) return 0.0f;
    if (x == 0x80) return __uint_as_float(0x7F800001u);
    uint32_t sign = x >> 7;
    uint32_t mantissa = x & ((1u << wm) - 1);
    int exponent = (x & 0x7F) >> wm;
    const int exp_low_cutoff = (1 << 7) - (1 << (we - 1)) + 1 - 1;
    if (exponent == 0) {
        int sh = 1 + __clz(mantissa) - (32 - wm);
        mantissa <<= sh;
        exponent += 1 - sh;
        mantissa &= (1u << wm) - 1;
    }
    exponent += exp_low_cutoff - 1;
    mantissa <<= 23 - wm;
    if (exponent <= 0) {
        mantissa |= 1u << 23;
        mantissa >>= 1 - exponent;
        exponent = 0;
    }
    return __uint_as_float((sign << 31) | ((uint32_t)exponent << 23) | mantissa);
}

__device__ __forceinline__ uint8_t to_f8(int32_t kind, uint32_t bits, int mfmt, bool stoch, uint32_t rng) {
    return kind == T_BF8 ? cast_to_f8<2, 5>(bits, mfmt, stoch, rng) : cast_to_f8<3, 4>(bits, mfmt, stoch, rng);
}
__device__ __forceinline__ float from_f8(int32_t kind, uint8_t b) {
    return kind == T_BF8 ? cast_from_f8<2, 5>(b) : cast_from_f8<3, 4>(b);
}

// The first 32 bits of element i (8 bytes for double), zero-extended for the narrower types.
__device__ __forceinline__ uint32_t bits_of(const void* p, size_t i, int32_t type) {
    switch (type) {
    case T_FLOAT:
    case T_INT32: return ((const uint32_t*)p)[i];
    case T_DOUBLE: return ((const uint32_t*)p)[2 * i];
    case T_HALF:
    case T_BF16: return ((const uint16_t*)p)[i];
    default: return ((const uint8_t*)p)[i];
    }
}

// Element i as a float, as `static_cast<float>` takes it.
__device__ __forceinline__ float float_of(const void* p, size_t i, int32_t type) {
    switch (type) {
    case T_FLOAT: return ((const float*)p)[i];
    case T_HALF: return __half2float(((const __half*)p)[i]);
    case T_BF16: return __uint_as_float((uint32_t)((const uint16_t*)p)[i] << 16);
    case T_INT32: return (float)((const int32_t*)p)[i];
    case T_INT8: return (float)((const int8_t*)p)[i];
    case T_DOUBLE: return (float)((const double*)p)[i];
    default: return from_f8(type, ((const uint8_t*)p)[i]);
    }
}

// Element i as a double, without conversion to a cast type (the old output of applyalphaBetaUpdate).
__device__ __forceinline__ double double_of(const void* p, size_t i, int32_t type) {
    switch (type) {
    case T_DOUBLE: return ((const double*)p)[i];
    case T_INT32: return (double)((const int32_t*)p)[i];
    default: return (double)float_of(p, i, type);
    }
}

// fp8_naive_conv.cpp draft_rng: the random bits of stochastic rounding, from the element's bits (sizeof(T) == 2:
// 16 bits, else 32, folded), the launch thread and the seed.
__device__ __forceinline__ uint32_t draft_rng(uint32_t bits, int32_t type, uint32_t thread, uint32_t seed) {
    uint32_t drop_bits = bits & 0xFFFFu;
    if (type != T_HALF && type != T_BF16) drop_bits ^= bits >> 16;
    drop_bits = ((drop_bits & 31) << 11) | (drop_bits >> 5);
    drop_bits *= 0x7000149u;
    return drop_bits ^ 0x13371337u ^ (thread * 229791u) ^ seed;
}

struct F8Types {
    // Element types of x, w and y; the cast types their elements are read as (-1: none).
    int32_t tx, tw, ty, cx, cw, cy;
    int32_t stoch;
    uint32_t seed;
};

// Element i of a tensor of type `type` converted to its 8-bit cast type `cast` (`cast_type(element, mode, rng)`), as
// a double; as it is when the tensor has no cast type (-1).
__device__ __forceinline__ double load_cast(const void* p, size_t i, int32_t type, int32_t cast, const F8Types& t,
                                            uint32_t thread) {
    if (cast < 0) return double_of(p, i, type);
    const bool stoch = t.stoch != 0;
    const uint32_t rng = stoch ? draft_rng(bits_of(p, i, type), type, thread, t.seed) : 0;
    uint8_t b;
    if (type == cast)
        b = ((const uint8_t*)p)[i];
    else if (type == T_HALF)
        b = to_f8(cast, ((const uint16_t*)p)[i], 10, stoch, rng);
    else
        b = to_f8(cast, __float_as_uint(float_of(p, i, type)), 23, stoch, rng);
    return (double)from_f8(cast, b);
}

// `static_cast<TO>(double)` into element i of a tensor of type `type`.
__device__ __forceinline__ void store(void* p, size_t i, int32_t type, double v) {
    switch (type) {
    case T_FLOAT: ((float*)p)[i] = (float)v; break;
    case T_HALF: ((__half*)p)[i] = __double2half(v); break;
    case T_BF16: ((uint16_t*)p)[i] = bf16_rne((float)v); break;
    case T_DOUBLE: ((double*)p)[i] = v; break;
    case T_INT32: ((int32_t*)p)[i] = (int32_t)v; break;
    case T_INT8: ((int8_t*)p)[i] = (int8_t)((int32_t)v & 0xff); break;
    default: ((uint8_t*)p)[i] = to_f8(type, __float_as_uint((float)v), 23, false, 0); break;
    }
}

// applyalphaBetaUpdate of the double sum into element i of a tensor of type `type`.
__device__ __forceinline__ void update_f8(void* p, size_t i, int32_t type, double v, double alpha, double beta) {
    if (alpha == 1.0 && beta == 0.0)
        store(p, i, type, v);
    else
        store(p, i, type, combine(alpha, v, double_of(p, i, type), beta));
}

extern "C" __global__ void conv_f8_fwd(const void* x, const void* w, void* y, NaiveParams p, double alpha, double beta,
                                       F8Types t) {
    fwd_loops<double>(
        p, [&](size_t i, uint32_t th) { return load_cast(x, i, t.tx, t.cx, t, th); },
        [&](size_t i, uint32_t th) { return load_cast(w, i, t.tw, t.cw, t, th); },
        [&](size_t i, double v) { update_f8(y, i, t.ty, v, alpha, beta); });
}
extern "C" __global__ void conv_f8_bwd_data(void* x, const void* w, const void* y, NaiveParams p, double alpha,
                                            double beta, F8Types t) {
    bwd_loops<double>(
        p, [&](size_t i, uint32_t th) { return load_cast(y, i, t.ty, t.cy, t, th); },
        [&](size_t i, uint32_t th) { return load_cast(w, i, t.tw, t.cw, t, th); },
        [&](size_t i, double v) { update_f8(x, i, t.tx, v, alpha, beta); });
}
extern "C" __global__ void conv_f8_bwd_weights(const void* x, void* w, const void* y, NaiveParams p, double alpha,
                                               double beta, F8Types t) {
    wrw_loops<double>(
        p, [&](size_t i, uint32_t th) { return load_cast(x, i, t.tx, t.cx, t, th); },
        [&](size_t i, uint32_t th) { return load_cast(y, i, t.ty, t.cy, t, th); },
        [&](size_t i, double v) { update_f8(w, i, t.tw, v, alpha, beta); });
}
