// MIOpen's composable-kernel implicit-GEMM solvers (src/solver/conv/conv_hip_implicit_gemm_*xdlops.cpp) as the
// instance each selects runs them: the convolution as CK's GEMM (forward: M = image pixels, N = output channels,
// K = filter taps by channel, channel fastest; backward data: one GEMM per filter phase, K = the phase's taps by
// output channel, output channel fastest; backward weights: M = output channels, N = filter taps by channel, K =
// image pixels, width fastest), each output element summed in the instance's order, its K batches combined and the
// result stored as the instance stores it.
//
// The order (`ck_k`): CK's blockwise XDL GEMM walks the K blocks of `kpb` in turn (every pipeline version and
// scheduler alike); in a block the wave's MFMA lane groups (`mg` of them) hold consecutive runs of kpb / mg, and
// each MFMA, `kpack` deep a lane, takes `mk` values from each lane group in turn. An MFMA's products add onto the
// accumulator in its k order (lane group 0's values, then group 1's, ...) with fused multiply-adds, as zlocm-ptx's
// translation of v_mfma_f32_* computes it. K past the GEMM's (the padded GEMM) and padding taps multiply zeros, in
// their place in the order. Integer GEMMs accumulate exactly in 32 bits, in any order.
//
// Split-K: K batch b of `kb` covers [b * chunk, b * chunk + len) of the GEMM's K (len = chunk but for the last
// batch, `last`), padded to whole blocks, each summed from zero. On AMD the batches meet through atomic adds in the
// order the work-groups arrive, which varies from run to run once there are three or more; this port adds them in
// batch order, one of the orders AMD can produce.
#include "common.cuh"
#include <type_traits>

struct CkParams {
    int64_t n, groups, cg, kg;
    int64_t i[3], o[3], f[3];
    int32_t pad[3], stride[3], dil[3];
    // Element strides: x [n, c, d, h, w], w [k, c of the group, z, y, x], y [n, k, d, h, w].
    int64_t xs[5], ws[5], ys[5];
    // K per block, the MFMA operand depth per lane (KPack), values per lane group per MFMA (k_per_blk), lane groups
    // (num_input_blks).
    int32_t kpb, kpack, mk, mg;
    // K batches, each batch's K but the last's, the last's.
    int64_t kb, chunk, last;
    // 0: the sum converted once; 1: each batch's sum converted and added in the data type onto zero; 2: the batches
    // added in float onto zero, then converted.
    int32_t store;
    // 0: none; 1: scale by alpha; 2: alpha * result + beta * the output's previous value (CK's Scale and Bilinear);
    // the fusion solvers' operations (forward): 3: the bias added and the sum clamped to [lo, hi] (`AddClamp`);
    // 4: clamped (`Clamp`); 5: RELU of alpha * result + beta * z + the bias (`ScaleAddScaleAddRelu`).
    int32_t epi;
    // The forward bfloat16 scale and clamp apply to the float sum (`DoElementwiseBeforeCShuffle`).
    int32_t early;
    float alpha, beta;
    // The D tensors: z (laid out as y; none when 0) and the bias (one value per output channel), of the data type
    // (int8: float).
    uint64_t z, bias;
    float lo, hi;
};

// The GEMM k of the `t`-th product an output element accumulates.
__device__ __forceinline__ int64_t ck_k(int64_t t, const CkParams& p) {
    const int64_t kb = t / p.kpb, r = t % p.kpb;
    const int64_t per_step = (int64_t)p.kpack * p.mg, per_mfma = (int64_t)p.mg * p.mk;
    const int64_t step = r / per_step, s = r % per_step;
    const int64_t j = s / per_mfma, lane_group = (s % per_mfma) / p.mk, e = s % p.mk;
    return kb * p.kpb + lane_group * (p.kpb / p.mg) + step * p.kpack + j * p.mk + e;
}

template <class T> struct IsInt8 { static const bool value = false; };
template <> struct IsInt8<int8_t> { static const bool value = true; };

// float to int8 as HIP's static_cast compiles on AMD: v_cvt_i32_f32 (truncating, saturating, NaN to 0), low byte.
__device__ __forceinline__ int8_t ck_f2i8(float v) { return (int8_t)(__float2int_rz(v) & 0xff); }

// The epilogue on a float sum `acc` (`ab` the old output, read for Bilinear): CK's element-wise operations on the
// C-shuffle value (the sum in the data type), in the data type's arithmetic as CK writes them (half: half products,
// `alpha * x0 + beta * x1` contracted to one fused multiply-add as clang contracts it).
template <class T> __device__ __forceinline__ T ck_epilogue(float acc, T old, const CkParams& p) {
    if (p.epi == 0) return from_f<T>(acc);
    if (p.early) return from_f<T>(p.alpha * acc);
    const T x = from_f<T>(acc);
    if (p.epi == 1) {
        if constexpr (std::is_same<T, __half>::value) return __hmul(__float2half(p.alpha), x);
        else return from_f<T>(p.alpha * to_f(x));
    }
    if constexpr (std::is_same<T, __half>::value)
        return __hfma(__float2half(p.alpha), x, __hmul(__float2half(p.beta), old));
    return from_f<T>(fmaf(p.alpha, to_f(x), p.beta * to_f(old)));
}

// The fusion operations on the sum `acc` and the C-shuffle value `x` (the sum in the data type), `z` and `bias` the
// D tensors' values: half's `AddClamp` adds and compares in half (the bounds rounded to half), the others in float.
// `c * alpha1 + alpha2 * d0 + d1` contracts its first product into a fused multiply-add as clang contracts it.
template <class T> __device__ __forceinline__ T ck_fused(float acc, T x, float z, float bias, const CkParams& p) {
    auto clamp = [&](float a) { return a > p.lo ? (a < p.hi ? a : p.hi) : p.lo; };
    if (p.epi == 3) {
        if constexpr (std::is_same<T, __half>::value) {
            const __half lo = __float2half(p.lo), hi = __float2half(p.hi), a = __hadd(x, __float2half(bias));
            return __hgt(a, lo) ? (__hlt(a, hi) ? a : hi) : lo;
        } else {
            return from_f<T>(clamp(to_f(x) + bias));
        }
    }
    if (p.epi == 4) return from_f<T>(clamp(p.early ? acc : to_f(x)));
    const float r = fmaf(to_f(x), p.alpha, p.beta * z) + bias;
    return from_f<T>(r > 0.0f ? r : 0.0f);
}

// The backward-weights multiple-D epilogue on the float workspace value `s`.
template <class T> __device__ __forceinline__ T ck_workspace_epilogue(float s, T old, const CkParams& p) {
    if (p.epi == 0) return from_f<T>(s);
    if (p.epi == 1) return from_f<T>(s * p.alpha);
    return from_f<T>(fmaf(p.alpha, s, p.beta * to_f(old)));
}

// One output element: `gk` the GEMM's K for it, `ab(q, a, b)` the operands of k `q`, `old` the output's value.
template <class T, class F>
__device__ T ck_element(int64_t gk, const CkParams& p, F ab, T old, float z = 0.0f, float bias = 0.0f) {
    if constexpr (IsInt8<T>::value) {
        int32_t s = 0;
        for (int64_t q = 0; q < gk; ++q) {
            float a, b;
            ab(q, a, b);
            s += (int32_t)a * (int32_t)b;
        }
        const int8_t x = (int8_t)(s & 0xff);
        if (p.epi == 0) return x;
        if (p.epi == 5) {
            const float r = fmaf((float)x, p.alpha, p.beta * z) + bias;
            return ck_f2i8(r > 0.0f ? r : 0.0f);
        }
        if (p.epi == 1) return ck_f2i8(p.alpha * (float)x);
        return ck_f2i8(fmaf(p.alpha, (float)x, p.beta * (float)old));
    } else {
        T sum_t = from_f<T>(0.0f);
        float sum_f = 0.0f, acc = 0.0f;
        for (int64_t b = 0; b < p.kb; ++b) {
            const int64_t start = p.kb == 1 ? 0 : b * p.chunk;
            const int64_t len = p.kb == 1 ? gk : (b + 1 < p.kb ? p.chunk : p.last);
            const int64_t kpad = (len + p.kpb - 1) / p.kpb * p.kpb;
            acc = 0.0f;
            for (int64_t t = 0; t < kpad; ++t) {
                const int64_t loc = ck_k(t, p), q = start + loc;
                float x = 0.0f, y = 0.0f;
                if (loc < len && q < gk) ab(q, x, y);
                acc = fmaf(x, y, acc);
            }
            if (p.store == 1) sum_t = from_f<T>(to_f(sum_t) + to_f(from_f<T>(acc)));
            if (p.store == 2) sum_f = sum_f + acc;
        }
        if (p.store == 1) return sum_t;
        if (p.store == 2) return ck_workspace_epilogue<T>(sum_f, old, p);
        if (p.epi >= 3) return ck_fused<T>(acc, from_f<T>(acc), z, bias, p);
        return ck_epilogue<T>(acc, old, p);
    }
}

// Forward: y[n, k, o] is the GEMM over K = (z, y, x, c of k's group).
template <class T> __device__ void ck_fwd_impl(const T* x, const T* w, T* y, CkParams p) {
    const int64_t osp = p.o[0] * p.o[1] * p.o[2], kk = p.groups * p.kg;
    const int64_t gk = p.f[0] * p.f[1] * p.f[2] * p.cg;
    GRID_LOOP(idx, p.n * kk * osp) {
        const int64_t pix = idx % osp, k = (idx / osp) % kk, n = idx / osp / kk;
        const int64_t o[3] = {pix / (p.o[1] * p.o[2]), (pix / p.o[2]) % p.o[1], pix % p.o[2]};
        const int64_t g = k / p.kg;
        auto ab = [&](int64_t q, float& a, float& b) {
            const int64_t c = q % p.cg, r = q / p.cg;
            const int64_t f[3] = {r / (p.f[1] * p.f[2]), (r / p.f[2]) % p.f[1], r % p.f[2]};
            b = to_f(w[k * p.ws[0] + c * p.ws[1] + f[0] * p.ws[2] + f[1] * p.ws[3] + f[2] * p.ws[4]]);
            int64_t off = n * p.xs[0] + (g * p.cg + c) * p.xs[1];
            bool in = true;
            for (int d = 0; d < 3; ++d) {
                const int64_t at = o[d] * p.stride[d] - p.pad[d] + f[d] * p.dil[d];
                in = in && at >= 0 && at < p.i[d];
                off += at * p.xs[2 + d];
            }
            a = in ? to_f(x[off]) : 0.0f;
        };
        const int64_t yo = n * p.ys[0] + k * p.ys[1] + o[0] * p.ys[2] + o[1] * p.ys[3] + o[2] * p.ys[4];
        using D = typename std::conditional<IsInt8<T>::value, float, T>::type;
        const float z = p.z ? to_f(reinterpret_cast<const D*>(p.z)[yo]) : 0.0f;
        const float bias = p.bias ? to_f(reinterpret_cast<const D*>(p.bias)[k]) : 0.0f;
        y[yo] = ck_element<T>(gk, p, ab, y[yo], z, bias);
    }
}

__device__ __forceinline__ int64_t ck_gcd(int64_t a, int64_t b) {
    while (b != 0) {
        const int64_t r = a % b;
        a = b;
        b = r;
    }
    return a;
}

// Backward data: dx at input position i is the GEMM of its filter phase (the taps f with i + pad - f * dil a
// multiple of the stride, f = phase + dot * stride / gcd(stride, dil)), K = (dot z, dot y, dot x, output channel);
// a position no tap reaches sums nothing.
template <class T> __device__ void ck_bwd_impl(T* dx, const T* w, const T* dy, CkParams p) {
    const int64_t isp = p.i[0] * p.i[1] * p.i[2], cc = p.groups * p.cg;
    GRID_LOOP(idx, p.n * cc * isp) {
        const int64_t pix = idx % isp, c = (idx / isp) % cc, n = idx / isp / cc;
        const int64_t at[3] = {pix / (p.i[1] * p.i[2]), (pix / p.i[2]) % p.i[1], pix % p.i[2]};
        const int64_t g = c / p.cg, cl = c % p.cg;
        int64_t phase[3], tilde[3], dots[3];
        bool covered = true;
        for (int d = 0; d < 3; ++d) {
            tilde[d] = p.stride[d] / ck_gcd(p.stride[d], p.dil[d]);
            phase[d] = -1;
            for (int64_t ph = 0; ph < tilde[d]; ++ph) {
                const int64_t v = at[d] + p.pad[d] - ph * p.dil[d];
                if (((v % p.stride[d]) + p.stride[d]) % p.stride[d] == 0) {
                    phase[d] = ph;
                    break;
                }
            }
            dots[d] = phase[d] >= 0 && phase[d] < p.f[d] ? (p.f[d] - phase[d] + tilde[d] - 1) / tilde[d] : 0;
            covered = covered && dots[d] > 0;
        }
        const int64_t gk = covered ? dots[0] * dots[1] * dots[2] * p.kg : 0;
        auto ab = [&](int64_t q, float& a, float& b) {
            const int64_t ko = g * p.kg + q % p.kg, r = q / p.kg;
            const int64_t dot[3] = {r / (dots[1] * dots[2]), (r / dots[2]) % dots[1], r % dots[2]};
            int64_t woff = ko * p.ws[0] + cl * p.ws[1], yoff = n * p.ys[0] + ko * p.ys[1];
            bool in = true;
            for (int d = 0; d < 3; ++d) {
                const int64_t f = phase[d] + dot[d] * tilde[d];
                const int64_t num = at[d] + p.pad[d] - f * p.dil[d];
                const int64_t o = num / p.stride[d];
                in = in && num >= 0 && o < p.o[d];
                woff += f * p.ws[2 + d];
                yoff += o * p.ys[2 + d];
            }
            b = to_f(w[woff]);
            a = in ? to_f(dy[yoff]) : 0.0f;
        };
        T* out = &dx[n * p.xs[0] + c * p.xs[1] + at[0] * p.xs[2] + at[1] * p.xs[3] + at[2] * p.xs[4]];
        *out = ck_element<T>(gk, p, ab, *out);
    }
}

// Backward weights: dw[k, c, f] = sum over (n, od, oh, ow) of dy * x.
template <class T> __device__ void ck_wrw_impl(const T* x, T* dw, const T* dy, CkParams p) {
    const int64_t osp = p.o[0] * p.o[1] * p.o[2], fsp = p.f[0] * p.f[1] * p.f[2], kk = p.groups * p.kg;
    const int64_t gk = p.n * osp;
    GRID_LOOP(idx, kk * p.cg * fsp) {
        const int64_t r = idx % fsp, cl = (idx / fsp) % p.cg, k = idx / fsp / p.cg;
        const int64_t f[3] = {r / (p.f[1] * p.f[2]), (r / p.f[2]) % p.f[1], r % p.f[2]};
        const int64_t c = (k / p.kg) * p.cg + cl;
        auto ab = [&](int64_t q, float& a, float& b) {
            const int64_t pix = q % osp, n = q / osp;
            const int64_t o[3] = {pix / (p.o[1] * p.o[2]), (pix / p.o[2]) % p.o[1], pix % p.o[2]};
            a = to_f(dy[n * p.ys[0] + k * p.ys[1] + o[0] * p.ys[2] + o[1] * p.ys[3] + o[2] * p.ys[4]]);
            int64_t off = n * p.xs[0] + c * p.xs[1];
            bool in = true;
            for (int d = 0; d < 3; ++d) {
                const int64_t i = o[d] * p.stride[d] - p.pad[d] + f[d] * p.dil[d];
                in = in && i >= 0 && i < p.i[d];
                off += i * p.xs[2 + d];
            }
            b = in ? to_f(x[off]) : 0.0f;
        };
        T* out = &dw[k * p.ws[0] + cl * p.ws[1] + f[0] * p.ws[2] + f[1] * p.ws[3] + f[2] * p.ws[4]];
        *out = ck_element<T>(gk, p, ab, *out);
    }
}

#define CK_INSTANCES(NAME, PARAMS, ARGS)                                                                             \
    ZLOCM_INSTANCE_T(NAME, f32, float, PARAMS, ARGS)                                                                  \
    ZLOCM_INSTANCE_T(NAME, f16, __half, PARAMS, ARGS)                                                                 \
    ZLOCM_INSTANCE_T(NAME, bf16, __nv_bfloat16, PARAMS, ARGS)                                                         \
    ZLOCM_INSTANCE_T(NAME, i8, int8_t, PARAMS, ARGS)

CK_INSTANCES(ck_fwd, (const T* x, const T* w, T* y, CkParams p), (x, w, y, p))
CK_INSTANCES(ck_bwd, (T* dx, const T* w, const T* dy, CkParams p), (dx, w, dy, p))
CK_INSTANCES(ck_wrw, (const T* x, T* dw, const T* dy, CkParams p), (x, dw, dy, p))
