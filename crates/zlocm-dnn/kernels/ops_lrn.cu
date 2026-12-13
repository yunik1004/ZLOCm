// MIOpen 7.2.4's local response normalization (projects/miopen/src/kernels/MIOpenLRNFwd.cl, MIOpenLRNBwd.cl) over
// packed N, C, H, W tensors, in its kernels' order and the data's precision (prec.cuh): the forward's running sums of
// squares (MIOpenLRNAcrossChannels4's sliding window over the channels, MIOpenLRNWithinChannel_PS's partial sums
// over a thread's tile of 1 or 2 by 1 or 2 outputs), `scale = K + sum * alpha / area` fused, `y = x * exp(-beta *
// log(scale))`, the scale saved in the workspace in the data's type; the backward reading that scale back.
#include "amd_math.h"
#include "prec.cuh"

// OpenCL's float division as AMD's compiler lowers it for its 2.5-ulp `fpmath` (amd_math.h's `divf`), and half's
// (`hdiv`).
__device__ __forceinline__ float ocl_div(float a, float b) { return zlocm_amd::divf(a, b); }
__device__ __forceinline__ __half ocl_div(__half a, __half b) { return zlocm_amd::hdiv(a, b); }

// n: the window; pre = (n - 1) / 2 elements before the centre, pad = n - pre - 1 after.
struct Lrn {
    int n;
    int pre;
    int pad;
};

template <class P> __device__ __forceinline__ P pow_neg(P scale, P beta) { return p_exp(-beta * p_log(scale)); }

// MIOpenLRNAcrossChannels4: one pixel's channels, the sum of the window's squares carried from channel to channel
// (the entering square added, then the leaving one subtracted).
template <class T>
__device__ void lrn_across_fwd_impl(const T* x, T* y, T* scale, int N, int C, int HW, Lrn l,
                                    typename Param<typename Prec<T>::type>::type aoa_,
                                    typename Param<typename Prec<T>::type>::type beta_,
                                    typename Param<typename Prec<T>::type>::type k_) {
    typedef typename Prec<T>::type P;
    const P aoa = param<P>(aoa_), beta = param<P>(beta_), K = param<P>(k_);
    GRID_LOOP(t, (int64_t)N * HW) {
        const int64_t b = t / HW, pix = t % HW;
        const T* xb = x + b * C * HW + pix;
        auto sq = [&](int c) -> P {
            if (c < 0 || c >= C) return p_of<P>(0.f);
            P v = to_p(xb[(int64_t)c * HW]);
            return v * v;
        };
        P acc = p_of<P>(0.f);
        for (int ci = 0; ci < C + l.pad; ++ci) {
            if (ci < l.n || ci < C) acc = acc + sq(ci < C ? ci : -1);
            if (ci >= l.n) acc = acc - sq(ci - l.n);
            const int co = ci - l.pad;
            if (co < 0 || co >= C) continue;
            const P s = p_fma(acc, aoa, K);
            const int64_t o = b * C * HW + (int64_t)co * HW + pix;
            y[o] = from_p<T>(to_p(xb[(int64_t)co * HW]) * pow_neg(s, beta));
            if (scale) scale[o] = from_p<T>(s);
        }
    }
}
ZLOCM_INSTANCE_T(lrn_across_fwd, f32, float,
                 (const T* x, T* y, T* scale, int N, int C, int HW, Lrn l, Param<Prec<T>::type>::type aoa,
                  Param<Prec<T>::type>::type beta, Param<Prec<T>::type>::type k),
                 (x, y, scale, N, C, HW, l, aoa, beta, k))
ZLOCM_INSTANCE_T(lrn_across_fwd, f16, __half,
                 (const T* x, T* y, T* scale, int N, int C, int HW, Lrn l, Param<Prec<T>::type>::type aoa,
                  Param<Prec<T>::type>::type beta, Param<Prec<T>::type>::type k),
                 (x, y, scale, N, C, HW, l, aoa, beta, k))

// MIOpenLRNWithinChannel_PS: a thread's tile of NV x NH outputs at (ty * NV, tx * NH), its sums of squares built as
// the kernel builds them (row sums left to right, rows top to bottom, the neighbouring outputs' sums from the first's
// by adding the entering and subtracting the leaving squares).
template <class T>
__device__ void lrn_within_fwd_impl(const T* x, T* y, T* scale, int NC, int H, int W, int NV, int NH, Lrn l,
                                    typename Param<typename Prec<T>::type>::type aoa_,
                                    typename Param<typename Prec<T>::type>::type beta_,
                                    typename Param<typename Prec<T>::type>::type k_) {
    typedef typename Prec<T>::type P;
    const P aoa = param<P>(aoa_), beta = param<P>(beta_), Kc = param<P>(k_);
    const int TH = (H + NV - 1) / NV, TW = (W + NH - 1) / NH;
    const int K = l.n;
    GRID_LOOP(t, (int64_t)NC * TH * TW) {
        const int64_t plane = t / ((int64_t)TH * TW);
        const int top_y = (int)((t / TW) % TH) * NV, top_x = (int)(t % TW) * NH;
        const T* xp = x + plane * H * W;
        auto v = [&](int jj, int ii) -> P {
            int r = top_y - l.pre + jj, c = top_x - l.pre + ii;
            if (r < 0 || r >= H || c < 0 || c >= W) return p_of<P>(0.f);
            P b = to_p(xp[r * W + c]);
            return b * b;
        };
        const P zero = p_of<P>(0.f);
        P accum[2][2] = {{zero, zero}, {zero, zero}};
        P psx[1] = {zero};
        P psxy[1][2] = {{zero, zero}};
        int jj = 0;
        if (NV > 1) {
            int ii = 0;
            for (; ii < NH - 1; ++ii) {
                P a = v(jj, ii);
                psx[ii] = a;
                psxy[jj][0] = psxy[jj][0] + a;
            }
            for (; ii < K; ++ii) psxy[jj][0] = psxy[jj][0] + v(jj, ii);
            for (; ii < K + NH - 1; ++ii) psxy[jj][ii - K + 1] = psxy[jj][ii - K] + (v(jj, ii) - psx[ii - K]);
            for (int i = 0; i < NH; ++i) accum[0][i] = accum[0][i] + psxy[jj][i];
            jj = 1;
        }
        for (; jj < K; ++jj) {
            P mov = zero;
            int ii = 0;
            for (; ii < NH - 1; ++ii) {
                P a = v(jj, ii);
                psx[ii] = a;
                mov = mov + a;
            }
            for (; ii < K; ++ii) mov = mov + v(jj, ii);
            accum[0][0] = accum[0][0] + mov;
            for (; ii < K + NH - 1; ++ii) {
                mov = mov + (v(jj, ii) - (NH > 1 ? psx[ii - K] : zero));
                accum[0][ii - K + 1] = accum[0][ii - K + 1] + mov;
            }
        }
        for (; jj < K + NV - 1; ++jj) {
            const int r = jj - K + 1;
            int ii = 0;
            for (; ii < NH - 1; ++ii) {
                P a = v(jj, ii);
                psx[ii] = a;
                accum[r][0] = accum[r][0] + a;
            }
            for (; ii < K; ++ii) accum[r][0] = accum[r][0] + v(jj, ii);
            const int ii1 = ii;
            for (; ii < K + NH - 1; ++ii) {
                accum[r][ii - K + 1] = accum[r][ii - K] + v(jj, ii);
                if (NH > 1) accum[r][ii - K + 1] = accum[r][ii - K + 1] - psx[ii - K];
            }
            for (ii = ii1; ii < K + NH - 1; ++ii) {
                accum[r][ii - K + 1] = accum[r][ii - K + 1] + accum[r - 1][ii - K + 1];
                if (NV > 1) accum[r][ii - K + 1] = accum[r][ii - K + 1] - psxy[jj - K][ii - K + 1];
            }
            if (NV > 1) accum[r][0] = accum[r][0] - psxy[jj - K][0];
            accum[r][0] = accum[r][0] + accum[r - 1][0];
        }
        for (int k = 0; k < NV && top_y + k < H; ++k)
            for (int q = 0; q < NH && top_x + q < W; ++q) {
                const P s = p_fma(accum[k][q], aoa, Kc);
                const int64_t o = plane * H * W + (int64_t)(top_y + k) * W + top_x + q;
                y[o] = from_p<T>(to_p(xp[(top_y + k) * W + top_x + q]) * pow_neg(s, beta));
                if (scale) scale[o] = from_p<T>(s);
            }
    }
}
ZLOCM_INSTANCE_T(lrn_within_fwd, f32, float,
                 (const T* x, T* y, T* scale, int NC, int H, int W, int NV, int NH, Lrn l,
                  Param<Prec<T>::type>::type aoa, Param<Prec<T>::type>::type beta, Param<Prec<T>::type>::type k),
                 (x, y, scale, NC, H, W, NV, NH, l, aoa, beta, k))
ZLOCM_INSTANCE_T(lrn_within_fwd, f16, __half,
                 (const T* x, T* y, T* scale, int NC, int H, int W, int NV, int NH, Lrn l,
                  Param<Prec<T>::type>::type aoa, Param<Prec<T>::type>::type beta, Param<Prec<T>::type>::type k),
                 (x, y, scale, NC, H, W, NV, NH, l, aoa, beta, k))

// MIOpenLRNAcrossChannelsBwd1: the window's sum of dy * y / scale carried over the channels as the forward's,
// `dx = dy * scale^-beta - ratio * x * sum` with the product fused.
template <class T>
__device__ void lrn_across_bwd_impl(const T* y, const T* x, const T* dy, const T* scale, T* dx, int N, int C, int HW,
                                    Lrn l, typename Param<typename Prec<T>::type>::type ratio_,
                                    typename Param<typename Prec<T>::type>::type beta_) {
    typedef typename Prec<T>::type P;
    const P ratio = param<P>(ratio_), beta = param<P>(beta_);
    GRID_LOOP(t, (int64_t)N * HW) {
        const int64_t base = (t / HW) * C * HW + t % HW;
        auto at = [&](const T* p, int c) { return to_p(p[base + (int64_t)c * HW]); };
        auto r = [&](int c) -> P {
            if (c < 0 || c >= C) return p_of<P>(0.f);
            return ocl_div(at(dy, c) * at(y, c), at(scale, c));
        };
        P acc = p_of<P>(0.f);
        for (int ci = 0; ci < C + l.pre; ++ci) {
            if (ci < l.n || ci < C) acc = acc + r(ci);
            if (ci >= l.n) acc = acc - r(ci - l.n);
            const int co = ci - l.pre;
            if (co < 0 || co >= C) continue;
            const P e = pow_neg(at(scale, co), beta);
            dx[base + (int64_t)co * HW] = from_p<T>(p_fma(at(dy, co), e, -(ratio * at(x, co) * acc)));
        }
    }
}
ZLOCM_INSTANCE_T(lrn_across_bwd, f32, float,
                 (const T* y, const T* x, const T* dy, const T* scale, T* dx, int N, int C, int HW, Lrn l,
                  Param<Prec<T>::type>::type ratio, Param<Prec<T>::type>::type beta),
                 (y, x, dy, scale, dx, N, C, HW, l, ratio, beta))
ZLOCM_INSTANCE_T(lrn_across_bwd, f16, __half,
                 (const T* y, const T* x, const T* dy, const T* scale, T* dx, int N, int C, int HW, Lrn l,
                  Param<Prec<T>::type>::type ratio, Param<Prec<T>::type>::type beta),
                 (y, x, dy, scale, dx, N, C, HW, l, ratio, beta))

// MIOpenLRNWithinChannelBwd: each element's window (rows, then columns) of dy * y / scale summed, the factor
// `2 * alpha * beta / area` over the window cut at the bottom and right only (at H + pre, W + pre).
template <class T>
__device__ void lrn_within_bwd_impl(const T* y, const T* x, const T* dy, const T* scale, T* dx, int NC, int H, int W,
                                    Lrn l, typename Param<typename Prec<T>::type>::type alpha_,
                                    typename Param<typename Prec<T>::type>::type beta_) {
    typedef typename Prec<T>::type P;
    const P alpha = param<P>(alpha_), beta = param<P>(beta_);
    GRID_LOOP(t, (int64_t)NC * H * W) {
        const int64_t plane = t / ((int64_t)H * W);
        const int r0 = (int)((t / W) % H), c0 = (int)(t % W);
        const int64_t pb = plane * H * W;
        P acc = p_of<P>(0.f);
        for (int k = 0; k < l.n; ++k)
            for (int q = 0; q < l.n; ++q) {
                int r = r0 - l.pad + k, c = c0 - l.pad + q;
                bool in = r >= 0 && r < H && c >= 0 && c < W;
                int64_t o = pb + (int64_t)r * W + c;
                P g = in ? to_p(dy[o]) : p_of<P>(0.f), yv = in ? to_p(y[o]) : p_of<P>(0.f);
                P s = in ? to_p(scale[o]) : p_of<P>(1.f);
                acc = acc + ocl_div(g * yv, s);
            }
        const int hs = r0 - l.pad, ws = c0 - l.pad;
        const int area = (min(hs + l.n, H + l.pre) - hs) * (min(ws + l.n, W + l.pre) - ws);
        const P adj = ocl_div(p_of<P>(2.f) * alpha * beta, p_of<P>((float)area));
        const P e = pow_neg(to_p(scale[t]), beta);
        dx[t] = from_p<T>(p_fma(e, to_p(dy[t]), -(adj * to_p(x[t]) * acc)));
    }
}
ZLOCM_INSTANCE_T(lrn_within_bwd, f32, float,
                 (const T* y, const T* x, const T* dy, const T* scale, T* dx, int NC, int H, int W, Lrn l,
                  Param<Prec<T>::type>::type alpha, Param<Prec<T>::type>::type beta),
                 (y, x, dy, scale, dx, NC, H, W, l, alpha, beta))
ZLOCM_INSTANCE_T(lrn_within_bwd, f16, __half,
                 (const T* y, const T* x, const T* dy, const T* scale, T* dx, int NC, int H, int W, Lrn l,
                  Param<Prec<T>::type>::type alpha, Param<Prec<T>::type>::type beta),
                 (y, x, dy, scale, dx, NC, H, W, l, alpha, beta))
