// MIOpen 7.2.4's batch normalization kernels as gfx950 runs them, operation for operation: the OpenCL kernels of
// projects/miopen/src/kernels (MIOpenBatchNormFwdTrainSpatial.cl, MIOpenBatchNormBwdSpatial.cl,
// MIOpenBatchNormFwdTrainPerAct.cl, MIOpenBatchNormBwdPerAct.cl, MIOpenBatchNormFwdInfer{Spatial,PerAct}.cl) and the
// HIP one (MIOpenBatchNormFwdTrainSpatialHIP.cpp, variant 1), and the fusion plans' MIOpenBatchNormActiv*.cl, their
// MIO_BN_* defines passed as `BnCfg`. Each float operation is the one AMD's compiler emits (checked against ROCm
// 7.2.4's clang for gfx950): `mad` and an a * b + c written in one OpenCL expression are a fused multiply-add (the left
// product fused), no other contraction. OpenCL's built-ins are amd_math.h's (crates/zlocm-kernels/cu: float
// division, rsqrt of float and double, and the fused activations' exp, log, tanh and pow, as ROCm 7.2.4's ocml and
// LLVM compute them), their gfx950 instructions (v_rcp_f32, v_rsq_f32, v_rsq_f64, v_exp_f32, v_log_f32) taken as
// zlocm's translator takes them (crates/zlocm-ptx/src/trans.rs), where AMD documents them to 1 ulp only. Reductions
// are MIOpen's: gcn_reduce2 (reduction_functions.h:168) sums each wave of 64 lanes by DPP, which is the binary tree
// over the lanes in order, then adds the waves' sums in order from 0; lds_reduce2_2d (reduction_functions.h:65) is a
// halving tree. Indices are MIOpen's unsigned 32-bit ones over packed NCHW or NHWC memory, as the OpenCL kernels
// address it.
#include "amd_math.h"
#include "common.cuh"

#define ADD(a, b) __fadd_rn(a, b)
#define SUB(a, b) __fsub_rn(a, b)
#define MUL(a, b) __fmul_rn(a, b)
#define FMA(a, b, c) __fmaf_rn(a, b, c)

// The MIO_BN_* defines of one kernel build (forward_spatial.cpp:305-343, backward_spatial.cpp:303-332).
struct BnCfg {
    unsigned n, c, hw, nhw, chw, nchw;
    unsigned grp0, grp1, grp2;     // MIO_BN_GRP0..2: the main kernels' local size
    unsigned fgrp0, fgrp1, fgrp2;  // MIO_BN_GRP*_FINAL
    unsigned ngrps, ngrps2, nelem; // MIO_BN_NGRPS, MIO_BN_NGRPS2, MIO_BN_N_ELEMENTS
    unsigned ldsgcn;               // MIO_BN_LDSGCN_SIZE
    int nhwc, vx, vy, stash;       // MIO_LAYOUT_NHWC, VEC_SIZE_X, VEC_SIZE_Y, MIO_BN_STASH_METHOD
    int gcn;                       // variant 2 reduces by gcn_reduce2 (else lds_reduce2_2d)
    int act;                       // MIOPEN_NRN_OP_ID: 0, 3 (RELU), 7 (CLIPPEDRELU) or 10 (CLAMP)
    float alpha, beta, inhw;
    double eps, factor;
    const float* previous_mean;
    const float* previous_var;
};

// --- element conversions (batchnorm_functions.h:82-94, bfloat16_dev.hpp) -------------------------------------------

template <class T> struct Bits { typedef unsigned short type; };
template <> struct Bits<float> { typedef unsigned type; };

template <class T> __device__ __forceinline__ float ld(const T* p, unsigned i);
template <> __device__ __forceinline__ float ld<float>(const float* p, unsigned i) { return p[i]; }
template <> __device__ __forceinline__ float ld<__half>(const __half* p, unsigned i) { return __half2float(p[i]); }
template <> __device__ __forceinline__ float ld<__nv_bfloat16>(const __nv_bfloat16* p, unsigned i) {
    return __uint_as_float((unsigned)__bfloat16_as_ushort(p[i]) << 16);
}

// MIOpen's float_to_bfloat16: round to nearest even by adding 0x7FFF plus the kept low bit; a NaN keeps its high
// half with the low mantissa bit set when the dropped half was not 0.
__device__ __forceinline__ unsigned short mio_bf16(float f) {
    unsigned u = __float_as_uint(f);
    if ((~u & 0x7f800000u) == 0) {
        if ((u & 0xffffu) != 0) u |= 0x10000u;
    } else {
        u += 0x7fffu + ((u >> 16) & 1u);
    }
    return (unsigned short)(u >> 16);
}

template <class T> __device__ __forceinline__ void st(T* p, unsigned i, float v);
template <> __device__ __forceinline__ void st<float>(float* p, unsigned i, float v) { p[i] = v; }
template <> __device__ __forceinline__ void st<__half>(__half* p, unsigned i, float v) { p[i] = __float2half_rn(v); }
template <> __device__ __forceinline__ void st<__nv_bfloat16>(__nv_bfloat16* p, unsigned i, float v) {
    p[i] = __ushort_as_bfloat16(mio_bf16(v));
}

// --- AMD's operations ------------------------------------------------------------------------------------------------

// --- activations (bnorm_spatial_activation_functions.h, .hpp) --------------------------------------------------------

// ACTIVATION_OP of the OpenCL kernels; `hip` takes the HIP kernel's clipped ReLU, min(alpha, max(v, 0)).
__device__ __forceinline__ float act_fwd(const BnCfg& k, float v, bool hip = false) {
    switch (k.act) {
    case 3: return fmaxf(0.f, v);
    case 7: return hip ? fminf(k.alpha, fmaxf(v, 0.f)) : fmaxf(0.f, fminf(k.alpha, v));
    case 10: return fmaxf(k.alpha, fminf(k.beta, v));
    default: return v;
    }
}

// ACTIVATION_OP_BWD: dy where the normalized output scale * xhat + bias (one fused multiply-add) lies in the
// activation's linear part, else 0.
__device__ __forceinline__ float act_bwd(const BnCfg& k, float dy, float xhat, float scale, float bias) {
    if (k.act == 0) return dy;
    float t = FMA(scale, xhat, bias);
    switch (k.act) {
    case 3: return t > 0.f ? dy : 0.f;
    case 7: return (t > 0.f && t <= k.alpha) ? dy : 0.f;
    default: return (t > k.alpha && t <= k.beta) ? dy : 0.f;
    }
}

// --- reductions ------------------------------------------------------------------------------------------------------

// gcn_reduce2 over the block's `nthreads` (a multiple of 64) threads of flat index `lid`: each wave's binary tree
// (the DPP steps row_shr 1, 2, 4, 8 and row_bcast 15, 31 leave it in lane 63), then the `ldsgcn` wave sums added in
// order from 0 and scaled. `sx` and `sy` hold `nthreads` floats.
__device__ void gcn_reduce2(float& x, float& y, float scale, unsigned lid, unsigned ldsgcn, float* sx, float* sy) {
    __syncthreads();
    sx[lid] = x;
    sy[lid] = y;
    __syncthreads();
    for (unsigned s = 1; s < 64; s <<= 1) {
        if ((lid & (2 * s - 1)) == 0) {
            sx[lid] = ADD(sx[lid], sx[lid + s]);
            sy[lid] = ADD(sy[lid], sy[lid + s]);
        }
        __syncthreads();
    }
    float rx = 0.f, ry = 0.f;
    for (unsigned i = 0; i < ldsgcn; ++i) {
        rx = ADD(rx, sx[i * 64]);
        ry = ADD(ry, sy[i * 64]);
    }
    __syncthreads();
    x = MUL(rx, scale);
    y = MUL(ry, scale);
}

// lds_reduce2_2d for `vx` components: x[j] and y[j] of column `xlid`, row `ylid` (of `size` rows), halved row by row
// (`ylid < red` adds row ylid + red), the result row 0's, scaled. `lcl` holds 2 * xstride * size * vx floats.
__device__ void lds_reduce2_2d(float* x, float* y, int vx, float scale, float* lcl, unsigned xstride, unsigned xlid,
                               unsigned ylid, unsigned size) {
    __syncthreads();
    unsigned o1 = 2 * (xlid + ylid * xstride);
    for (int j = 0; j < vx; ++j) {
        lcl[(o1 + 0) * vx + j] = x[j];
        lcl[(o1 + 1) * vx + j] = y[j];
    }
    __syncthreads();
    for (unsigned red = size >> 1; red > 0; red >>= 1) {
        if (ylid < red) {
            unsigned o2 = o1 + red * xstride * 2;
            for (int j = 0; j < vx; ++j) {
                x[j] = ADD(x[j], lcl[(o2 + 0) * vx + j]);
                y[j] = ADD(y[j], lcl[(o2 + 1) * vx + j]);
                lcl[(o1 + 0) * vx + j] = x[j];
                lcl[(o1 + 1) * vx + j] = y[j];
            }
        }
        __syncthreads();
    }
    for (int j = 0; j < vx; ++j) {
        x[j] = MUL(lcl[(xlid * 2 + 0) * vx + j], scale);
        y[j] = MUL(lcl[(xlid * 2 + 1) * vx + j], scale);
    }
    __syncthreads();
}

// --- statistics stashes (batchnorm_functions.h:548-626) --------------------------------------------------------------

// running_stash: the running mean and the unbiased running variance of channel `ch` updated by `factor`.
__device__ void running_stash(float* rmean, float* rvar, const BnCfg& k, float mean, float var, unsigned ch,
                              unsigned nhw) {
    const float f = (float)k.factor;
    float rm = (k.previous_mean ? k.previous_mean : rmean)[ch];
    rmean[ch] = FMA(mean, f, FMA(-f, rm, rm));
    float nf = (float)nhw;
    float adjust = nhw == 1 ? var : MUL(var, __fdiv_rn(nf, SUB(nf, 1.f)));
    rvar[ch] = FMA(SUB(1.f, f), (k.previous_var ? k.previous_var : rvar)[ch], MUL(f, adjust));
}

// running_stash_pa: as running_stash with N's correction factor in double.
__device__ void running_stash_pa(float* rmean, float* rvar, const BnCfg& k, float mean, float var, unsigned i,
                                 unsigned n) {
    const float f = (float)k.factor;
    float rm = (k.previous_mean ? k.previous_mean : rmean)[i];
    rmean[i] = FMA(mean, f, FMA(-f, rm, rm));
    double nd = (double)(float)n;
    float adjust = n == 1 ? var : (float)__dmul_rn((double)var, __ddiv_rn(nd, __dsub_rn(nd, 1.0)));
    rvar[i] = FMA(SUB(1.f, f), (k.previous_var ? k.previous_var : rvar)[i], MUL(f, adjust));
}

// --- variant 2's stash in y or dx (batchnorm_functions.h:452-545) ----------------------------------------------------

// getStashIndex, in units of _FLOAT_C (vx elements of T).
template <class T>
__device__ unsigned stash_index(const BnCfg& k, unsigned vindex, unsigned zgo, unsigned ygo, unsigned ystride,
                                unsigned xgrp_sz, unsigned xgrp_id, unsigned xlid, unsigned xstride) {
    const unsigned plane = k.c / k.vx * k.hw;
    const unsigned nstride = k.stash == 0 ? ystride : plane;
    if (sizeof(T) == 4) return zgo * plane + vindex * nstride + ygo * ystride + (xgrp_sz * xgrp_id + xlid) * xstride;
    if (k.nhwc) {
        if (k.c % 2 == 0)
            return zgo * plane + (vindex * 2 + xlid % 2) * nstride + ygo * ystride +
                   (xgrp_sz * xgrp_id + xlid / 2 * 2) * xstride;
        return zgo * plane + (vindex * 2) * nstride + ygo * ystride + (xgrp_sz * xgrp_id + xlid) * xstride;
    }
    return zgo * plane + ((vindex * 2) * nstride + ygo * ystride + (xgrp_sz * xgrp_id + xlid) * xstride + 1) / 2 * 2;
}

// storeToStash / loadFromStash of vx floats at `idx` (in _FLOAT_C units) of a T buffer, byte for byte: method 0 and 1
// store the floats whole, method 2 (16-bit T only) their first half at idx and second at idx + NSTRIDE.
template <class T> __device__ void stash_store(const BnCfg& k, T* buf, unsigned idx, const float* v) {
    if (sizeof(T) == 4) {
        unsigned* b = (unsigned*)buf;
        for (int j = 0; j < k.vx; ++j) b[idx * k.vx + j] = __float_as_uint(v[j]);
        return;
    }
    unsigned short* b = (unsigned short*)buf;
    unsigned short w[16];
    for (int j = 0; j < k.vx; ++j) {
        w[2 * j] = (unsigned short)(__float_as_uint(v[j]) & 0xffff);
        w[2 * j + 1] = (unsigned short)(__float_as_uint(v[j]) >> 16);
    }
    if (k.stash != 2) {
        for (int j = 0; j < 2 * k.vx; ++j) b[idx * k.vx + j] = w[j];
    } else {
        unsigned second = idx + k.c / k.vx * k.hw;
        for (int j = 0; j < k.vx; ++j) {
            b[idx * k.vx + j] = w[j];
            b[second * k.vx + j] = w[k.vx + j];
        }
    }
}

template <class T> __device__ void stash_load(const BnCfg& k, const T* buf, unsigned idx, float* v) {
    if (sizeof(T) == 4) {
        const unsigned* b = (const unsigned*)buf;
        for (int j = 0; j < k.vx; ++j) v[j] = __uint_as_float(b[idx * k.vx + j]);
        return;
    }
    const unsigned short* b = (const unsigned short*)buf;
    unsigned short w[16];
    if (k.stash != 2) {
        for (int j = 0; j < 2 * k.vx; ++j) w[j] = b[idx * k.vx + j];
    } else {
        unsigned second = idx + k.c / k.vx * k.hw;
        for (int j = 0; j < k.vx; ++j) {
            w[j] = b[idx * k.vx + j];
            w[k.vx + j] = b[second * k.vx + j];
        }
    }
    for (int j = 0; j < k.vx; ++j) v[j] = __uint_as_float((unsigned)w[2 * j] | ((unsigned)w[2 * j + 1] << 16));
}

// The stash slot `vindex` of the work-group at (zgo, ygo) (the kernels' zgrp_sz * zgrp_id * MIO_BN_N_ELEMENTS and
// ygrp_sz * ygrp_id * VEC_SIZE_Y) for column `xlid` of x group `xgrp_id` of `xgrp_sz` columns.
template <class T>
__device__ unsigned slot(const BnCfg& k, unsigned vindex, unsigned zgo, unsigned ygo, unsigned xgrp_sz,
                         unsigned xgrp_id, unsigned xlid) {
    const unsigned xstride = k.nhwc ? 1 : k.hw, ystride = k.nhwc ? k.c : 1;
    return stash_index<T>(k, vindex, zgo, ygo, ystride / k.vx, xgrp_sz, xgrp_id, xlid, xstride);
}

// Variant 2's 3-D thread: local and global ids, the group's, and whether it has a channel (xgid * VEC_SIZE_X < C).
struct V2 {
    unsigned xlid, ylid, zlid, xgid, ygid, zgid;
    bool col;
    __device__ V2(const BnCfg& k) {
        xlid = threadIdx.x;
        ylid = threadIdx.y;
        zlid = threadIdx.z;
        xgid = blockIdx.x * blockDim.x + xlid;
        ygid = blockIdx.y * blockDim.y + ylid;
        zgid = blockIdx.z * blockDim.z + zlid;
        col = xgid * k.vx < k.c;
    }
    // The element index of member `nn` (MIO_BN_N_ELEMENTS loop) of this thread's vector, and whether it has one.
    __device__ bool has(const BnCfg& k) const { return col && ygid * k.vy < k.hw && zgid < k.n; }
    __device__ unsigned index(const BnCfg& k, unsigned nn) const {
        const unsigned xstride = k.nhwc ? 1 : k.hw, ystride = k.nhwc ? k.c : 1;
        return zgid * k.nelem * k.chw + ygid * ystride * k.vy + xgid * xstride * k.vx + nn * k.chw;
    }
};

// The two sums of a variant 2 kernel reduced over the group's y and z threads: gcn_reduce2 (one column) or
// lds_reduce2_2d. `red` is the dynamic shared memory: 2 * threads * vx floats.
__device__ void v2_reduce(const BnCfg& k, const V2& t, float* x, float* y, float scale, float* red) {
    const unsigned threads = blockDim.x * blockDim.y * blockDim.z;
    if (k.gcn) {
        gcn_reduce2(x[0], y[0], scale, t.ylid + t.zlid * blockDim.y, k.ldsgcn, red, red + threads);
    } else {
        lds_reduce2_2d(x, y, k.vx, scale, red, blockDim.x, t.xlid, t.ylid + t.zlid * blockDim.y,
                       blockDim.y * blockDim.z);
    }
}

// The vx * vy elements of a thread's vector at `i`; sums accumulate per component (vx channels) or in order (vy
// positions of one channel).
template <class T> __device__ void vload(const BnCfg& k, const T* p, unsigned i, float* v) {
    for (int j = 0; j < k.vx * k.vy; ++j) v[j] = ld(p, i + j);
}

extern __shared__ float bn_dyn[];

// Defines `extern "C"` kernels NAME_f32, NAME_f16 and NAME_bf16 of NAME_impl<T>.
#define BN3(NAME, PARAMS, ARGS)                                                                                       \
    ZLOCM_INSTANCE_T(NAME, f32, float, PARAMS, ARGS)                                                                  \
    ZLOCM_INSTANCE_T(NAME, f16, __half, PARAMS, ARGS)                                                                 \
    ZLOCM_INSTANCE_T(NAME, bf16, __nv_bfloat16, PARAMS, ARGS)

// Variant 0's segment of a channel (MIOpenBatchNormFwdTrainSpatial.cl:55-62): `seg` threads take hw-long runs of
// `segihw` images, `nloopm` full rounds and a tail.
struct Seg {
    unsigned seg, nloopm, segihw, snhw;
    __device__ Seg(const BnCfg& k) {
        unsigned t1 = k.grp0 / k.hw, t2 = t1 == 0 ? 1 : t1, tmp = k.hw * t2;
        seg = tmp > k.nhw ? k.nhw : tmp;
        unsigned nloop = (k.nhw + seg - 1) / seg;
        segihw = seg / k.hw;
        nloopm = nloop - 1;
        snhw = nloopm * segihw;
    }
};

// ===== forward training, spatial =====================================================================================

// Variant 0 (MIOpenBatchNormFwdTrainSpatial.cl:64-195): one work-group per channel, each thread a strip of hw.
template <class T>
__device__ void bn_fwd0_impl(BnCfg k, const T* in, T* out, const float* scale, const float* bias, float* rmean,
                             float* rvar, float* smean, float* sinv) {
    const unsigned lid = threadIdx.x, grpid = blockIdx.x;
    const Seg g(k);
    const unsigned chwid = grpid * k.hw + lid % k.hw, lidihw = lid / k.hw;
    float mean = 0.f, var = 0.f;
    if (lid < g.seg) {
        for (unsigned n = 0; n < g.nloopm; ++n) {
            float t = ld(in, (n * g.segihw + lidihw) * k.chw + chwid);
            mean = ADD(mean, t);
            var = FMA(t, t, var);
        }
        unsigned index = (g.snhw + lidihw) * k.chw + chwid;
        float t = index < k.nchw ? ld(in, index) : 0.f;
        mean = ADD(mean, t);
        var = FMA(t, t, var);
    }
    gcn_reduce2(mean, var, k.inhw, lid, k.ldsgcn, bn_dyn, bn_dyn + blockDim.x);
    var = FMA(-mean, mean, var);
    if (var < 0.f) var = 0.f;
    const float inv = zlocm_amd::rsqrtf(ADD(var, (float)k.eps)), s = scale[grpid], b = bias[grpid];
    if (lid < g.seg) {
        for (unsigned n = 0; n <= g.nloopm; ++n) {
            unsigned index = ((n < g.nloopm ? n * g.segihw : g.snhw) + lidihw) * k.chw + chwid;
            if (n == g.nloopm && index >= k.nchw) break;
            float inhat = MUL(SUB(ld(in, index), mean), inv);
            st(out, index, act_fwd(k, FMA(s, inhat, b)));
        }
    }
    if (lid == 0) {
        if (rmean) running_stash(rmean, rvar, k, mean, var, grpid, k.nhw);
        if (smean) {
            smean[grpid] = mean;
            sinv[grpid] = inv;
        }
    }
}
BN3(bn_fwd0,
    (BnCfg k, const T* in, T* out, const float* scale, const float* bias, float* rmean, float* rvar, float* smean,
     float* sinv),
    (k, in, out, scale, bias, rmean, rvar, smean, sinv))

// Variant 1 (MIOpenBatchNormFwdTrainSpatialHIP.cpp:53-337): one work-group per channel striding over N * HW, NCHW
// planes of 4096 or more read four elements at a time; the output written MIO_MAX_READ elements per thread.
template <class T>
__device__ void bn_fwd1_impl(BnCfg k, const T* in, T* out, const float* scale, const float* bias, float* rmean,
                             float* rvar, float* smean, float* sinv) {
    const unsigned lid = threadIdx.x, grpid = blockIdx.x, g0 = k.grp0;
    const unsigned max_read = k.nhwc ? 1 : (k.hw >= 4096 ? 3 : 2);
    const unsigned grprd = k.nhwc ? g0 : g0 * 4;
    const unsigned rem4 = k.nhw - k.nhw / grprd * grprd, less4 = k.nhw - rem4;
    const unsigned rem = k.nhw - k.nhw / g0 * g0, less = k.nhw - rem;
    const unsigned chunk = max_read * g0, remout = k.nhw - k.nhw / chunk * chunk, lessout = k.nhw - remout;
    const unsigned chwid = grpid * k.hw;
    auto at = [&](unsigned l) {
        unsigned nidx = l / k.hw, hwidx = l - nidx * k.hw;
        return k.nhwc ? nidx * k.chw + hwidx * k.c + grpid : nidx * k.chw + chwid + hwidx;
    };
    float mean = 0.f, var = 0.f;
    if (!k.nhwc && k.hw >= 4096) {
        auto acc4 = [&](unsigned index) {
            float v[4];
            for (int j = 0; j < 4; ++j) v[j] = ld(in, index + j);
            for (int j = 0; j < 4; ++j) mean = ADD(mean, v[j]);
            for (int j = 0; j < 4; ++j) var = FMA(v[j], v[j], var);
        };
        for (unsigned kk = 0; kk < less4; kk += grprd)
            if (kk + (lid << 2) < less4) acc4(at(kk + (lid << 2)));
        if (rem4 > 0) {
            unsigned index = at((lid << 2) + less4);
            if (index < k.nchw - 3) acc4(index);
        }
    } else {
        for (unsigned kk = 0; kk < less; kk += g0) {
            if (kk + lid < less) {
                float x = ld(in, at(kk + lid));
                mean = ADD(mean, x);
                var = FMA(x, x, var);
            }
        }
        if (rem > 0 && lid < rem) {
            unsigned index = at(lid + less);
            float x = index < k.nchw ? ld(in, index) : 0.f;
            mean = ADD(mean, x);
            var = FMA(x, x, var);
        }
    }
    gcn_reduce2(mean, var, k.inhw, lid, k.ldsgcn, bn_dyn, bn_dyn + blockDim.x);
    var = FMA(-mean, mean, var);
    if (var < 0.f) var = 0.f;
    const float inv = zlocm_amd::rsqrtf(ADD(var, (float)k.eps)), s = scale[grpid], b = bias[grpid];
    if (k.nhwc || rem == 0) {
        const unsigned limit = k.nhwc ? k.nhw : less;
        for (unsigned kk = 0; kk < limit; kk += g0) {
            if (kk + lid < limit) {
                unsigned index = at(kk + lid);
                st(out, index, act_fwd(k, FMA(s, MUL(SUB(ld(in, index), mean), inv), b), true));
            }
        }
    } else {
        for (unsigned kk = 0; kk < lessout; kk += chunk) {
            if (kk + max_read * lid < lessout) {
                for (unsigned j = 0; j < max_read; ++j) {
                    unsigned index = at(kk + max_read * lid + j);
                    st(out, index, act_fwd(k, FMA(s, MUL(SUB(ld(in, index), mean), inv), b), true));
                }
            }
        }
        if (remout > 0) {
            for (unsigned j = 0; j < max_read; ++j) {
                unsigned index = at(max_read * lid + lessout + j);
                if (index < k.nchw) st(out, index, act_fwd(k, FMA(s, MUL(SUB(ld(in, index), mean), inv), b), true));
            }
        }
    }
    if (lid == 0) {
        if (rmean) running_stash(rmean, rvar, k, mean, var, grpid, k.nhw);
        if (smean) {
            smean[grpid] = mean;
            sinv[grpid] = inv;
        }
    }
}
BN3(bn_fwd1,
    (BnCfg k, const T* in, T* out, const float* scale, const float* bias, float* rmean, float* rvar, float* smean,
     float* sinv),
    (k, in, out, scale, bias, rmean, rvar, smean, sinv))

// Variant 3 (MIOpenBatchNormFwdTrainSpatial.cl:772-883): one work-group per channel, a thread per position of the
// plane looping over N.
template <class T>
__device__ void bn_fwd3_impl(BnCfg k, const T* in, T* out, const float* scale, const float* bias, float* rmean,
                             float* rvar, float* smean, float* sinv) {
    const unsigned lid = threadIdx.x, grpid = blockIdx.x, cidx = grpid * k.hw;
    float mean = 0.f, var = 0.f;
    if (lid < k.hw) {
        for (unsigned n = 0; n < k.n; ++n) {
            float x = ld(in, n * k.chw + cidx + lid);
            mean = ADD(mean, x);
            var = FMA(x, x, var);
        }
    }
    gcn_reduce2(mean, var, k.inhw, lid, k.ldsgcn, bn_dyn, bn_dyn + blockDim.x);
    var = FMA(-mean, mean, var);
    if (var < 0.f) var = 0.f;
    const float inv = zlocm_amd::rsqrtf(ADD(var, (float)k.eps)), s = scale[grpid], b = bias[grpid];
    if (lid < k.hw) {
        for (unsigned n = 0; n < k.n; ++n) {
            unsigned index = n * k.chw + cidx + lid;
            st(out, index, act_fwd(k, FMA(s, MUL(SUB(ld(in, index), mean), inv), b)));
        }
    }
    if (lid == 0) {
        if (rmean) running_stash(rmean, rvar, k, mean, var, grpid, k.nhw);
        if (smean) {
            smean[grpid] = mean;
            sinv[grpid] = inv;
        }
    }
}
BN3(bn_fwd3,
    (BnCfg k, const T* in, T* out, const float* scale, const float* bias, float* rmean, float* rvar, float* smean,
     float* sinv),
    (k, in, out, scale, bias, rmean, rvar, smean, sinv))

// ===== variant 2: several work-groups per channel, statistics stashed in y (forward) or dx (backward) ================

// MIOpenBatchNorm{FwdTrain,Bwd}SpatialMeanVariance (MIOpenBatchNormFwdTrainSpatial.cl:686-767,
// MIOpenBatchNormBwdSpatial.cl:794-876): the group's sum and sum of squares into stash slots 0 and 1.
template <class T> __device__ void bn_mv_impl(BnCfg k, const T* in, T* buf) {
    const V2 t(k);
    float mean[8] = {}, var[8] = {};
    if (t.has(k)) {
        for (unsigned nn = 0; nn < k.nelem; ++nn) {
            float v[8];
            vload(k, in, t.index(k, nn), v);
            if (k.vx > 1) {
                for (int j = 0; j < k.vx; ++j) {
                    mean[j] = ADD(mean[j], v[j]);
                    var[j] = FMA(v[j], v[j], var[j]);
                }
            } else {
                for (int j = 0; j < k.vy; ++j) mean[0] = ADD(mean[0], v[j]);
                for (int j = 0; j < k.vy; ++j) var[0] = FMA(v[j], v[j], var[0]);
            }
        }
    }
    v2_reduce(k, t, mean, var, 1.f, bn_dyn);
    if (t.ylid == 0 && t.zlid == 0 && t.col) {
        unsigned zgo = blockDim.z * blockIdx.z * k.nelem, ygo = blockDim.y * blockIdx.y * k.vy;
        stash_store(k, buf, slot<T>(k, 0, zgo, ygo, blockDim.x, blockIdx.x, t.xlid), mean);
        stash_store(k, buf, slot<T>(k, 1, zgo, ygo, blockDim.x, blockIdx.x, t.xlid), var);
    }
}
BN3(bn_mv, (BnCfg k, const T* in, T* buf), (k, in, buf))

// MIOpenBatchNorm{FwdTrain,Bwd}SpatialFinalMeanVariance (MIOpenBatchNormFwdTrainSpatial.cl:556-683,
// MIOpenBatchNormBwdSpatial.cl:700-791): every group's sums added, the mean and 1 / sqrt(variance + eps) stored back
// in every group's slots 0 and 1; forward training updates the running and saved statistics.
template <class T>
__device__ void bn_final_mv_impl(BnCfg k, T* buf, float* rmean, float* rvar, float* smean, float* sinv) {
    const V2 t(k);
    float mean[8] = {}, var[8] = {}, inv[8];
    if (t.col) {
        for (unsigned zo = t.zlid; zo < k.ngrps2; zo += blockDim.z) {
            for (unsigned yo = t.ylid; yo < k.ngrps; yo += blockDim.y) {
                float m[8], v[8];
                stash_load(k, buf, slot<T>(k, 0, k.grp2 * zo * k.nelem, k.grp1 * yo * k.vy, blockDim.x, blockIdx.x,
                                           t.xlid), m);
                stash_load(k, buf, slot<T>(k, 1, k.grp2 * zo * k.nelem, k.grp1 * yo * k.vy, blockDim.x, blockIdx.x,
                                           t.xlid), v);
                for (int j = 0; j < k.vx; ++j) {
                    mean[j] = ADD(mean[j], m[j]);
                    var[j] = ADD(var[j], v[j]);
                }
            }
        }
    }
    v2_reduce(k, t, mean, var, k.inhw, bn_dyn);
    for (int j = 0; j < k.vx; ++j) {
        var[j] = fmaxf(FMA(-mean[j], mean[j], var[j]), 0.f);
        inv[j] = zlocm_amd::rsqrtf(ADD(var[j], (float)k.eps));
    }
    if (!t.col) return;
    for (unsigned zo = t.zlid; zo < k.ngrps2; zo += blockDim.z) {
        for (unsigned yo = t.ylid; yo < k.ngrps; yo += blockDim.y) {
            stash_store(k, buf, slot<T>(k, 0, k.grp2 * zo * k.nelem, k.grp1 * yo * k.vy, blockDim.x, blockIdx.x, t.xlid),
                        mean);
            stash_store(k, buf, slot<T>(k, 1, k.grp2 * zo * k.nelem, k.grp1 * yo * k.vy, blockDim.x, blockIdx.x, t.xlid),
                        inv);
        }
    }
    if (t.ygid == (k.gcn ? 64u : 0u) && t.zgid == 0) {
        for (int j = 0; j < k.vx; ++j) {
            unsigned ch = t.xgid * k.vx + j;
            if (rmean) running_stash(rmean, rvar, k, mean[j], var[j], ch, k.nhw);
            if (smean) {
                smean[ch] = mean[j];
                sinv[ch] = inv[j];
            }
        }
    }
}
BN3(bn_final_mv, (BnCfg k, T* buf, float* rmean, float* rvar, float* smean, float* sinv),
    (k, buf, rmean, rvar, smean, sinv))

// MIOpenBatchNormFwdTrainSpatialNorm (MIOpenBatchNormFwdTrainSpatial.cl:459-552): y from the stashed statistics.
template <class T> __device__ void bn_norm_impl(BnCfg k, const T* in, T* out, const float* scale, const float* bias) {
    const V2 t(k);
    float* lsc = bn_dyn;
    float* lbi = lsc + blockDim.x * k.vx;
    float* lme = lbi + blockDim.x * k.vx;
    float* liv = lme + blockDim.x * k.vx;
    if (t.ylid == 0 && t.zlid == 0 && t.col) {
        unsigned zgo = blockDim.z * blockIdx.z * k.nelem, ygo = blockDim.y * blockIdx.y * k.vy;
        for (int j = 0; j < k.vx; ++j) {
            lsc[t.xlid * k.vx + j] = scale[t.xgid * k.vx + j];
            lbi[t.xlid * k.vx + j] = bias[t.xgid * k.vx + j];
        }
        stash_load(k, out, slot<T>(k, 0, zgo, ygo, blockDim.x, blockIdx.x, t.xlid), lme + t.xlid * k.vx);
        stash_load(k, out, slot<T>(k, 1, zgo, ygo, blockDim.x, blockIdx.x, t.xlid), liv + t.xlid * k.vx);
    }
    __syncthreads();
    if (!t.has(k)) return;
    for (unsigned nn = 0; nn < k.nelem; ++nn) {
        unsigned index = t.index(k, nn);
        for (int j = 0; j < k.vx * k.vy; ++j) {
            unsigned c = t.xlid * k.vx + (k.vx > 1 ? j : 0);
            float v = MUL(SUB(ld(in, index + j), lme[c]), liv[c]);
            st(out, index + j, act_fwd(k, FMA(lsc[c], v, lbi[c])));
        }
    }
}
BN3(bn_norm, (BnCfg k, const T* in, T* out, const float* scale, const float* bias), (k, in, out, scale, bias))

// MIOpenBatchNormBwdSpatialDScaleDBias (MIOpenBatchNormBwdSpatial.cl:881-1030): the group's sums of dy and
// xhat * dy (dy through the activation's derivative) into stash slots 2 and 3 (0 and 1 with saved statistics).
template <class T>
__device__ void bn_dsdb_impl(BnCfg k, const T* x, const T* dy, T* buf, const float* scale, const float* bias,
                             const float* smean, const float* sinv) {
    const V2 t(k);
    float* lme = bn_dyn;
    float* liv = lme + blockDim.x * k.vx;
    float* lsc = liv + blockDim.x * k.vx;
    float* lbi = lsc + blockDim.x * k.vx;
    float* red = lbi + blockDim.x * k.vx;
    if (t.ylid == 0 && t.zlid == 0 && t.col) {
        unsigned zgo = blockDim.z * blockIdx.z * k.nelem, ygo = blockDim.y * blockIdx.y * k.vy;
        for (int j = 0; j < k.vx; ++j) {
            if (smean) {
                lme[t.xlid * k.vx + j] = smean[t.xgid * k.vx + j];
                liv[t.xlid * k.vx + j] = sinv[t.xgid * k.vx + j];
            }
            lsc[t.xlid * k.vx + j] = k.act ? scale[t.xgid * k.vx + j] : 0.f;
            lbi[t.xlid * k.vx + j] = k.act ? bias[t.xgid * k.vx + j] : 0.f;
        }
        if (!smean) {
            stash_load(k, buf, slot<T>(k, 0, zgo, ygo, blockDim.x, blockIdx.x, t.xlid), lme + t.xlid * k.vx);
            stash_load(k, buf, slot<T>(k, 1, zgo, ygo, blockDim.x, blockIdx.x, t.xlid), liv + t.xlid * k.vx);
        }
    }
    __syncthreads();
    float ds[8] = {}, db[8] = {};
    if (t.has(k)) {
        for (unsigned nn = 0; nn < k.nelem; ++nn) {
            unsigned index = t.index(k, nn);
            float d[8], xh[8];
            for (int j = 0; j < k.vx * k.vy; ++j) {
                unsigned c = t.xlid * k.vx + (k.vx > 1 ? j : 0);
                xh[j] = MUL(SUB(ld(x, index + j), lme[c]), liv[c]);
                d[j] = act_bwd(k, ld(dy, index + j), xh[j], lsc[c], lbi[c]);
            }
            if (k.vx > 1) {
                for (int j = 0; j < k.vx; ++j) {
                    db[j] = ADD(db[j], d[j]);
                    ds[j] = FMA(xh[j], d[j], ds[j]);
                }
            } else {
                for (int j = 0; j < k.vy; ++j) db[0] = ADD(db[0], d[j]);
                for (int j = 0; j < k.vy; ++j) ds[0] = FMA(xh[j], d[j], ds[0]);
            }
        }
    }
    v2_reduce(k, t, ds, db, 1.f, red);
    if (t.ylid == 0 && t.zlid == 0 && t.col) {
        unsigned zgo = blockDim.z * blockIdx.z * k.nelem, ygo = blockDim.y * blockIdx.y * k.vy, s = smean ? 0 : 2;
        stash_store(k, buf, slot<T>(k, s, zgo, ygo, blockDim.x, blockIdx.x, t.xlid), ds);
        stash_store(k, buf, slot<T>(k, s + 1, zgo, ygo, blockDim.x, blockIdx.x, t.xlid), db);
    }
}
BN3(bn_dsdb,
    (BnCfg k, const T* x, const T* dy, T* buf, const float* scale, const float* bias, const float* smean,
     const float* sinv),
    (k, x, dy, buf, scale, bias, smean, sinv))

// MIOpenBatchNormBwdSpatialFinalDScaleDBias (MIOpenBatchNormBwdSpatial.cl:1034-1104): every group's sums added into
// the scale and bias gradients.
template <class T> __device__ void bn_final_dsdb_impl(BnCfg k, const T* buf, float* dscale, float* dbias, int saved) {
    const V2 t(k);
    const unsigned s = saved ? 0 : 2;
    float ds[8] = {}, db[8] = {};
    if (t.col) {
        for (unsigned zo = t.zlid; zo < k.ngrps2; zo += blockDim.z) {
            for (unsigned yo = t.ylid; yo < k.ngrps; yo += blockDim.y) {
                float a[8], b[8];
                stash_load(k, buf, slot<T>(k, s, k.grp2 * zo * k.nelem, k.grp1 * yo * k.vy, blockDim.x, blockIdx.x,
                                           t.xlid), a);
                stash_load(k, buf, slot<T>(k, s + 1, k.grp2 * zo * k.nelem, k.grp1 * yo * k.vy, blockDim.x,
                                           blockIdx.x, t.xlid), b);
                for (int j = 0; j < k.vx; ++j) {
                    ds[j] = ADD(ds[j], a[j]);
                    db[j] = ADD(db[j], b[j]);
                }
            }
        }
    }
    v2_reduce(k, t, ds, db, 1.f, bn_dyn);
    if (t.ylid == 0 && t.zlid == 0 && t.col) {
        for (int j = 0; j < k.vx; ++j) {
            dscale[t.xgid * k.vx + j] = ds[j];
            dbias[t.xgid * k.vx + j] = db[j];
        }
    }
}
BN3(bn_final_dsdb, (BnCfg k, const T* buf, float* dscale, float* dbias, int saved), (k, buf, dscale, dbias, saved))

// MIOpenBatchNormBwdSpatialDX (MIOpenBatchNormBwdSpatial.cl:1107-1224): dx from the gradients of scale and bias.
template <class T>
__device__ void bn_dx_impl(BnCfg k, const T* x, const T* dy, T* dx, const float* scale, const float* bias,
                           const float* dscale, const float* dbias, const float* smean, const float* sinv) {
    const V2 t(k);
    const unsigned w = blockDim.x * k.vx;
    float *lme = bn_dyn, *liv = lme + w, *lsc = liv + w, *lbi = lsc + w, *lds = lbi + w, *ldb = lds + w;
    if (t.ylid == 0 && t.zlid == 0 && t.col) {
        unsigned zgo = blockDim.z * blockIdx.z * k.nelem, ygo = blockDim.y * blockIdx.y * k.vy;
        if (smean) {
            for (int j = 0; j < k.vx; ++j) {
                lme[t.xlid * k.vx + j] = smean[t.xgid * k.vx + j];
                liv[t.xlid * k.vx + j] = sinv[t.xgid * k.vx + j];
            }
        } else {
            stash_load(k, dx, slot<T>(k, 0, zgo, ygo, blockDim.x, blockIdx.x, t.xlid), lme + t.xlid * k.vx);
            stash_load(k, dx, slot<T>(k, 1, zgo, ygo, blockDim.x, blockIdx.x, t.xlid), liv + t.xlid * k.vx);
        }
        for (int j = 0; j < k.vx; ++j) {
            lsc[t.xlid * k.vx + j] = scale[t.xgid * k.vx + j];
            lbi[t.xlid * k.vx + j] = k.act ? bias[t.xgid * k.vx + j] : 0.f;
            lds[t.xlid * k.vx + j] = dscale[t.xgid * k.vx + j];
            ldb[t.xlid * k.vx + j] = dbias[t.xgid * k.vx + j];
        }
    }
    __syncthreads();
    if (!t.has(k)) return;
    const float nhw = (float)k.nhw;
    for (unsigned nn = 0; nn < k.nelem; ++nn) {
        unsigned index = t.index(k, nn);
        for (int j = 0; j < k.vx * k.vy; ++j) {
            unsigned c = t.xlid * k.vx + (k.vx > 1 ? j : 0);
            float xhat = MUL(SUB(ld(x, index + j), lme[c]), liv[c]);
            float d = act_bwd(k, ld(dy, index + j), xhat, lsc[c], lbi[c]);
            float t1 = FMA(nhw, d, -ldb[c]);
            float t2 = MUL(-xhat, lds[c]);
            float t3 = MUL(MUL(lsc[c], liv[c]), k.inhw);
            st(dx, index + j, MUL(t3, ADD(t2, t1)));
        }
    }
}
BN3(bn_dx,
    (BnCfg k, const T* x, const T* dy, T* dx, const float* scale, const float* bias, const float* dscale,
     const float* dbias, const float* smean, const float* sinv),
    (k, x, dy, dx, scale, bias, dscale, dbias, smean, sinv))

// ===== backward, spatial ============================================================================================

// The mean and 1 / sqrt(variance + eps) of the backward kernels without saved statistics, the latter in double
// (rsqrt(variance + epsilon) with a double epsilon).
__device__ __forceinline__ float bwd_inv(float& mean, float var, const BnCfg& k, unsigned lid) {
    gcn_reduce2(mean, var, k.inhw, lid, k.ldsgcn, bn_dyn, bn_dyn + blockDim.x);
    var = FMA(-mean, mean, var);
    if (var < 0.f) var = 0.f;
    return __double2float_rn(zlocm_amd::rsqrt(__dadd_rn((double)var, k.eps)));
}

// dx of one element: (scale * inv * inhw) * (-xhat * ds + (NHW * dy - db)).
__device__ __forceinline__ float bwd_dx(const BnCfg& k, float d, float xhat, float s, float inv, float ds, float db) {
    float t1 = FMA((float)k.nhw, d, -db);
    float t2 = MUL(-xhat, ds);
    float t3 = MUL(MUL(s, inv), k.inhw);
    return MUL(t3, ADD(t2, t1));
}

// Variant 0 (MIOpenBatchNormBwdSpatial.cl:64-258).
template <class T>
__device__ void bn_bwd0_impl(BnCfg k, const T* x, const T* dy, T* dx, const float* scale, const float* bias,
                             float* dscale, float* dbias, const float* smean, const float* sinv) {
    const unsigned lid = threadIdx.x, grpid = blockIdx.x;
    const Seg g(k);
    const unsigned chwid = grpid * k.hw + lid % k.hw, lidihw = lid / k.hw;
    float mean, inv;
    if (smean) {
        mean = smean[grpid];
        inv = sinv[grpid];
    } else {
        float m = 0.f, v = 0.f;
        if (lid < g.seg) {
            for (unsigned n = 0; n <= g.nloopm; ++n) {
                unsigned index = ((n < g.nloopm ? n * g.segihw : g.snhw) + lidihw) * k.chw + chwid;
                float t = (n < g.nloopm || index < k.nchw) ? ld(x, index) : 0.f;
                m = ADD(m, t);
                v = FMA(t, t, v);
            }
        }
        inv = bwd_inv(m, v, k, lid);
        mean = m;
    }
    const float s = scale[grpid], b = k.act ? bias[grpid] : 0.f;
    // The element of round n: its index, x-hat and dy through the activation (0 past the tensor).
    auto elem = [&](unsigned n, unsigned& index, float& xhat, float& d) {
        index = ((n < g.nloopm ? n * g.segihw : g.snhw) + lidihw) * k.chw + chwid;
        bool in = n < g.nloopm || index < k.nchw;
        float dv = in ? ld(dy, index) : 0.f;
        if (smean)
            xhat = in ? MUL(SUB(ld(x, index), mean), inv) : 0.f;
        else
            xhat = MUL(SUB(in ? ld(x, index) : 0.f, mean), inv);
        d = act_bwd(k, dv, xhat, s, b);
    };
    float ds = 0.f, db = 0.f;
    if (lid < g.seg) {
        for (unsigned n = 0; n <= g.nloopm; ++n) {
            unsigned index;
            float xhat, d;
            elem(n, index, xhat, d);
            db = ADD(db, d);
            ds = FMA(xhat, d, ds);
        }
    }
    gcn_reduce2(ds, db, 1.f, lid, k.ldsgcn, bn_dyn, bn_dyn + blockDim.x);
    if (lid < g.seg) {
        for (unsigned n = 0; n <= g.nloopm; ++n) {
            unsigned index;
            float xhat, d;
            elem(n, index, xhat, d);
            if (n == g.nloopm && index >= k.nchw) break;
            st(dx, index, bwd_dx(k, d, xhat, s, inv, ds, db));
        }
    }
    if (lid == 0) {
        dbias[grpid] = db;
        dscale[grpid] = ds;
    }
}
BN3(bn_bwd0,
    (BnCfg k, const T* x, const T* dy, T* dx, const float* scale, const float* bias, float* dscale, float* dbias,
     const float* smean, const float* sinv),
    (k, x, dy, dx, scale, bias, dscale, dbias, smean, sinv))

// Variant 1 (MIOpenBatchNormBwdSpatial.cl:282-692): one work-group per channel striding over N * HW; NCHW reads
// four elements at a time for the gradients' sums (and for the statistics where the plane holds 4096 or more, the
// tail then read at lid + less4, as MIOpen does), MIO_MAX_READ per thread for dx.
template <class T>
__device__ void bn_bwd1_impl(BnCfg k, const T* x, const T* dy, T* dx, const float* scale, const float* bias,
                             float* dscale, float* dbias, const float* smean, const float* sinv) {
    const unsigned lid = threadIdx.x, grpid = blockIdx.x, g0 = k.grp0;
    const unsigned max_read = k.nhwc ? 1 : 2, grprd = k.nhwc ? g0 : g0 * 4;
    const unsigned rem4 = k.nhw - k.nhw / grprd * grprd, less4 = k.nhw - rem4;
    const unsigned rem = k.nhw - k.nhw / g0 * g0, less = k.nhw - rem;
    const unsigned chunk = max_read * g0, remout = k.nhw - k.nhw / chunk * chunk, lessout = k.nhw - remout;
    const unsigned chwid = grpid * k.hw;
    auto at = [&](unsigned l) {
        unsigned nidx = l / k.hw, hwidx = l - nidx * k.hw;
        return k.nhwc ? nidx * k.chw + hwidx * k.c + grpid : nidx * k.chw + chwid + hwidx;
    };
    float mean, inv;
    if (smean) {
        mean = smean[grpid];
        inv = sinv[grpid];
    } else {
        float m = 0.f, v = 0.f;
        if (!k.nhwc && k.hw >= 4096) {
            auto acc4 = [&](unsigned index) {
                float e[4];
                for (int j = 0; j < 4; ++j) e[j] = ld(x, index + j);
                for (int j = 0; j < 4; ++j) m = ADD(m, e[j]);
                for (int j = 0; j < 4; ++j) v = FMA(e[j], e[j], v);
            };
            for (unsigned kk = lid << 2; kk < less4; kk += grprd) acc4(at(kk));
            if (rem4 > 0 && lid < rem4) {
                unsigned index = at(lid + less4);
                if (index < k.nchw - 3) acc4(index);
            }
        } else {
            for (unsigned kk = lid; kk < less; kk += g0) {
                float e = ld(x, at(kk));
                m = ADD(m, e);
                v = FMA(e, e, v);
            }
            if (rem > 0 && lid < rem) {
                unsigned index = at(lid + less);
                float e = index < k.nchw ? ld(x, index) : 0.f;
                m = ADD(m, e);
                v = FMA(e, e, v);
            }
        }
        inv = bwd_inv(m, v, k, lid);
        mean = m;
    }
    const float s = scale[grpid], b = k.act ? bias[grpid] : 0.f;
    float ds = 0.f, db = 0.f;
    auto acc = [&](unsigned index, int w) {
        float xh[4], d[4];
        for (int j = 0; j < w; ++j) {
            xh[j] = MUL(SUB(ld(x, index + j), mean), inv);
            d[j] = act_bwd(k, ld(dy, index + j), xh[j], s, b);
        }
        for (int j = 0; j < w; ++j) db = ADD(db, d[j]);
        for (int j = 0; j < w; ++j) ds = FMA(xh[j], d[j], ds);
    };
    const unsigned shift = k.nhwc ? 0 : 2;
    for (unsigned kk = lid << shift; kk < less4; kk += grprd) acc(at(kk), k.nhwc ? 1 : 4);
    if (rem4 > 0) {
        unsigned index = at((lid << shift) + less4);
        if (k.nhwc ? index < k.nchw : index < k.nchw - 3) acc(index, k.nhwc ? 1 : 4);
    }
    gcn_reduce2(ds, db, 1.f, lid, k.ldsgcn, bn_dyn, bn_dyn + blockDim.x);
    auto out = [&](unsigned index) {
        float xhat = MUL(SUB(ld(x, index), mean), inv);
        float d = act_bwd(k, ld(dy, index), xhat, s, b);
        st(dx, index, bwd_dx(k, d, xhat, s, inv, ds, db));
    };
    for (unsigned kk = max_read * lid; kk < lessout; kk += chunk)
        for (unsigned j = 0; j < max_read; ++j) out(at(kk + j));
    if (remout > 0) {
        for (unsigned j = 0; j < max_read; ++j) {
            unsigned index = at(max_read * lid + lessout + j);
            if (index < k.nchw) out(index);
        }
    }
    if (lid == 0) {
        dbias[grpid] = db;
        dscale[grpid] = ds;
    }
}
BN3(bn_bwd1,
    (BnCfg k, const T* x, const T* dy, T* dx, const float* scale, const float* bias, float* dscale, float* dbias,
     const float* smean, const float* sinv),
    (k, x, dy, dx, scale, bias, dscale, dbias, smean, sinv))

// Variant 3 (MIOpenBatchNormBwdSpatial.cl:1232-1426): one work-group per channel, a thread per position of the plane.
template <class T>
__device__ void bn_bwd3_impl(BnCfg k, const T* x, const T* dy, T* dx, const float* scale, const float* bias,
                             float* dscale, float* dbias, const float* smean, const float* sinv) {
    const unsigned lid = threadIdx.x, grpid = blockIdx.x, cidx = grpid * k.hw;
    float mean, inv;
    if (smean) {
        mean = smean[grpid];
        inv = sinv[grpid];
    } else {
        float m = 0.f, v = 0.f;
        if (lid < k.hw) {
            for (unsigned n = 0; n < k.n; ++n) {
                float e = ld(x, n * k.chw + cidx + lid);
                m = ADD(m, e);
                v = FMA(e, e, v);
            }
        }
        inv = bwd_inv(m, v, k, lid);
        mean = m;
    }
    const float s = scale[grpid], b = k.act ? bias[grpid] : 0.f;
    float ds = 0.f, db = 0.f;
    if (lid < k.hw) {
        for (unsigned n = 0; n < k.n; ++n) {
            unsigned index = n * k.chw + cidx + lid;
            float xhat = MUL(SUB(ld(x, index), mean), inv);
            float d = act_bwd(k, ld(dy, index), xhat, s, b);
            db = ADD(db, d);
            ds = FMA(xhat, d, ds);
        }
    }
    gcn_reduce2(ds, db, 1.f, lid, k.ldsgcn, bn_dyn, bn_dyn + blockDim.x);
    if (lid < k.hw) {
        for (unsigned n = 0; n < k.n; ++n) {
            unsigned index = n * k.chw + cidx + lid;
            float xhat = MUL(SUB(ld(x, index), mean), inv);
            float d = act_bwd(k, ld(dy, index), xhat, s, b);
            st(dx, index, bwd_dx(k, d, xhat, s, inv, ds, db));
        }
    }
    if (lid == 0) {
        dbias[grpid] = db;
        dscale[grpid] = ds;
    }
}
BN3(bn_bwd3,
    (BnCfg k, const T* x, const T* dy, T* dx, const float* scale, const float* bias, float* dscale, float* dbias,
     const float* smean, const float* sinv),
    (k, x, dy, dx, scale, bias, dscale, dbias, smean, sinv))

// ===== per activation ================================================================================================

// MIOpenBatchNormFwdTrainPerActivation (MIOpenBatchNormFwdTrainPerAct.cl): a thread per feature, the mean, then the
// squared deviations, both scaled by 1 / N; the variance's 1 / sqrt in double.
template <class T>
__device__ void bn_fwd_pa_impl(BnCfg k, const T* in, T* out, const float* scale, const float* bias, float* rmean,
                               float* rvar, float* smean, float* sinv) {
    const unsigned adj = blockIdx.y * k.hw + blockIdx.x * blockDim.x + threadIdx.x;
    if (blockIdx.x * blockDim.x + threadIdx.x >= k.hw) return;
    const float invn = __frcp_rn((float)k.n);
    float mean = 0.f, var = 0.f;
    for (unsigned n = 0; n < k.n; ++n) mean = ADD(mean, ld(in, k.chw * n + adj));
    mean = MUL(mean, invn);
    for (unsigned n = 0; n < k.n; ++n) {
        float d = SUB(ld(in, k.chw * n + adj), mean);
        var = FMA(d, d, var);
    }
    var = MUL(var, invn);
    const float inv = __double2float_rn(zlocm_amd::rsqrt(__dadd_rn((double)var, k.eps)));
    const float s = scale[adj], b = bias[adj];
    if (rmean) running_stash_pa(rmean, rvar, k, mean, var, adj, k.n);
    if (smean) {
        smean[adj] = mean;
        sinv[adj] = inv;
    }
    for (unsigned n = 0; n < k.n; ++n) {
        unsigned index = k.chw * n + adj;
        st(out, index, FMA(s, MUL(SUB(ld(in, index), mean), inv), b));
    }
}
BN3(bn_fwd_pa,
    (BnCfg k, const T* in, T* out, const float* scale, const float* bias, float* rmean, float* rvar, float* smean,
     float* sinv),
    (k, in, out, scale, bias, rmean, rvar, smean, sinv))

// MIOpenBatchNormBwdPerActivation[Saved] (MIOpenBatchNormBwdPerAct.cl): a thread per feature; OpenCL's divisions by
// N.
template <class T>
__device__ void bn_bwd_pa_impl(BnCfg k, const T* x, const T* dy, T* dx, const float* scale, float* dscale,
                               float* dbias, const float* smean, const float* sinv) {
    const unsigned adj = blockIdx.y * k.hw + blockIdx.x * blockDim.x + threadIdx.x;
    if (blockIdx.x * blockDim.x + threadIdx.x >= k.hw) return;
    const float nf = (float)k.n;
    float mean, inv;
    if (smean) {
        mean = smean[adj];
        inv = sinv[adj];
    } else {
        mean = 0.f;
        for (unsigned n = 0; n < k.n; ++n) mean = ADD(mean, ld(x, k.chw * n + adj));
        mean = zlocm_amd::divf(mean, nf);
        float var = 0.f;
        for (unsigned n = 0; n < k.n; ++n) {
            float d = SUB(ld(x, k.chw * n + adj), mean);
            var = FMA(d, d, var);
        }
        var = zlocm_amd::divf(var, nf);
        inv = __double2float_rn(zlocm_amd::rsqrt(__dadd_rn((double)var, k.eps)));
    }
    const float s = scale[adj];
    float pdb = 0.f, pds = 0.f, dxhat = 0.f, dxhathat = 0.f;
    for (unsigned n = 0; n < k.n; ++n) {
        unsigned index = k.chw * n + adj;
        float xhat = MUL(SUB(ld(x, index), mean), inv), d = ld(dy, index);
        pdb = ADD(pdb, d);
        pds = FMA(xhat, d, pds);
        float t1 = MUL(s, d);
        dxhat = ADD(dxhat, t1);
        dxhathat = FMA(t1, xhat, dxhathat);
    }
    for (unsigned n = 0; n < k.n; ++n) {
        unsigned index = k.chw * n + adj;
        float xhat = MUL(SUB(ld(x, index), mean), inv);
        float t1 = FMA(xhat, dxhathat, dxhat);
        float t2 = FMA(nf, MUL(ld(dy, index), s), -t1);
        float t3 = zlocm_amd::divf(inv, nf);
        st(dx, index, MUL(t3, t2));
    }
    dbias[adj] = pdb;
    dscale[adj] = pds;
}
BN3(bn_bwd_pa,
    (BnCfg k, const T* x, const T* dy, T* dx, const float* scale, float* dscale, float* dbias, const float* smean,
     const float* sinv),
    (k, x, dy, dx, scale, dscale, dbias, smean, sinv))

// ===== inference =====================================================================================================

// MIOpenBatchNormFwdInfer{Spatial,PerActivation}Est: y = scale * (x - mean) * rsqrt(|var + eps|) + bias per element,
// the parameters per channel (`spatial`) or per feature; cStride and hwStride address NCHW or NHWC.
template <class T>
__device__ void bn_infer_impl(BnCfg k, const T* in, T* out, const float* mean, const float* var, const float* scale,
                              const float* bias, int spatial, int inverse) {
    const unsigned cs = k.nhwc ? 1 : k.hw, hs = k.nhwc ? k.c : 1;
    GRID_LOOP(i, (int64_t)k.c * k.hw) {
        unsigned c = (unsigned)(i / k.hw), p = (unsigned)(i % k.hw);
        unsigned adj = c * cs + p * hs, f = spatial ? c : adj;
        float inv = inverse ? var[f] : zlocm_amd::rsqrtf(fabsf(ADD(var[f], (float)k.eps)));
        for (unsigned n = 0; n < k.n; ++n) {
            unsigned index = n * k.chw + adj;
            float v = FMA(scale[f], MUL(SUB(ld(in, index), mean[f]), inv), bias[f]);
            st(out, index, spatial ? act_fwd(k, v) : v);
        }
    }
}
BN3(bn_infer,
    (BnCfg k, const T* in, T* out, const float* mean, const float* var, const float* scale, const float* bias,
     int spatial, int inverse),
    (k, in, out, mean, var, scale, bias, spatial, inverse))


// ===== the fusion plans' kernels =====================================================================================

// MIOpen's fused batch normalization and activation kernels (MIOpenBatchNormActivInfer.cl,
// MIOpenBatchNormActivFwdTrain{Spatial,PerAct}.cl, MIOpenBatchNormActivBwd{Spatial,PerAct}.cl), built for float
// (MIOPEN_USE_FP32), for half data with float arithmetic (MIOPEN_USE_FP16 with MIOPEN_USE_FPMIX: _FLOAT half,
// _FLOAT_PREC float) and for bfloat16 data with float arithmetic (MIOPEN_USE_BFPMIX, batchnorm_functions.h:63-86: the
// configuration MIOpen's documentation promises for these plans and its fused solvers never select). Packed NCHW
// memory, as the kernels index it. The transcendentals (exp, log, tanh, pow) are OpenCL's float built-ins as
// amd_math.h ports them.

// MIOPEN_NRN_OP_ID and the activation's parameters as the kernel takes them, each a _FLOAT (half under FPMIX,
// bfloat16 under BFPMIX) widened to float: alpha, beta, gamma, diff_scale (beta * gamma, backward), and EPSILON
// (activation_functions.h, batchnorm_functions.h: 1e-6 as a _FLOAT, as a float under BFPMIX).
struct FAct {
    int mode;
    float alpha, beta, gamma, ds, eps;
};

// ActivationFunction (activation_functions.h:23-268) on the normalized value. CLAMP is ActivationFunction_Clamp
// (activation_functions.h:200-211), max(alpha, min(beta, x)): MIOpen's dispatch calls an undefined
// ActivationFunction_ClampU in its place (activation_functions.h:266) and never builds.
__device__ __forceinline__ float fact_fwd(const FAct& a, float x) {
    switch (a.mode) {
    case 1: return zlocm_amd::divf(1.f, ADD(1.f, zlocm_amd::expf(-x)));
    case 2: return MUL(a.beta, zlocm_amd::tanhf(MUL(a.alpha, x)));
    case 3: return MUL(x, x > 0.f ? 1.f : 0.f);
    case 4:
        return x > 0.f ? ADD(x, zlocm_amd::logf(ADD(1.f, zlocm_amd::expf(-x))))
                       : zlocm_amd::logf(ADD(1.f, zlocm_amd::expf(x)));
    case 5: return fabsf(x);
    case 6: {
        float arg = FMA(x, a.beta, a.alpha);
        return arg <= a.eps ? 0.f : zlocm_amd::powf(arg, a.gamma);
    }
    case 7: return fminf(a.alpha, fmaxf(x, 0.f));
    case 8: return MUL(x, x > 0.f ? 1.f : a.alpha);
    case 9: return x > 0.f ? x : MUL(a.alpha, SUB(zlocm_amd::expf(x), 1.f));
    case 10: return fmaxf(a.alpha, fminf(a.beta, x));
    default: return x;
    }
}

// ActivationFunction_Diff (activation_functions.h:271-463): dy through the derivative at the normalized value x,
// y the activation's output the caller passes (not recomputed).
__device__ __forceinline__ float fact_bwd(const FAct& a, float dy, float x, float y) {
    switch (a.mode) {
    case 1: return MUL(MUL(dy, y), SUB(1.f, y));
    case 2:
        return fabsf(a.beta) <= a.eps ? 0.f : MUL(MUL(dy, a.alpha), SUB(a.beta, zlocm_amd::divf(MUL(y, y), a.beta)));
    case 3: return MUL(dy, x > 0.f ? 1.f : 0.f);
    case 4: {
        float e = zlocm_amd::expf(fminf(x, 50.f));
        return zlocm_amd::divf(MUL(dy, e), ADD(e, 1.f));
    }
    case 5: return MUL(dy, x > 0.f ? 1.f : -1.f);
    case 6: {
        float arg = FMA(x, a.beta, a.alpha);
        return arg <= a.eps ? 0.f : zlocm_amd::divf(MUL(a.ds, y), arg);
    }
    case 7: return MUL(dy, (x > 0.f && x <= a.alpha) ? 1.f : 0.f);
    case 8: return MUL(dy, x > 0.f ? 1.f : a.alpha);
    case 9: return MUL(dy, x > 0.f ? 1.f : ADD(y, a.alpha));
    case 10: return MUL(dy, (x > a.alpha && x <= a.beta) ? 1.f : 0.f);
    default: return dy;
    }
}

// Element i of p, 0 past the tensor's nchw elements, where MIOpen's four-wide reads run past its end.
template <class T> __device__ __forceinline__ float ldz(const BnCfg& k, const T* p, unsigned i) {
    return i < k.nchw ? ld(p, i) : 0.f;
}

// The forward kernels' running_stash and saved_stash (batchnorm_functions.h:548-626); `rmean` 0 without
// MIO_RUNNING_RESULT. MIOpen always writes the saved statistics; null pointers are skipped here.
__device__ void fstash(const BnCfg& k, float* rmean, float* rvar, float* smean, float* sinv, float mean, float var,
                       float inv, unsigned ch) {
    if (rmean) running_stash(rmean, rvar, k, mean, var, ch, k.nhw);
    if (smean) smean[ch] = mean;
    if (sinv) sinv[ch] = inv;
}

#define BNF_FWD_PARAMS                                                                                                \
    (BnCfg k, FAct a, const T* in, T* out, const float* bias, const float* scale, float* rmean, float* rvar,           \
     float* smean, float* sinv)
#define BNF_FWD_ARGS (k, a, in, out, bias, scale, rmean, rvar, smean, sinv)
#define BNF_BWD_PARAMS                                                                                                \
    (BnCfg k, FAct a, const T* x, const T* y, const T* dy, T* dx, const float* scale, const float* bias,              \
     float* dscale, float* dbias, const float* smean, const float* sinv)
#define BNF_BWD_ARGS (k, a, x, y, dy, dx, scale, bias, dscale, dbias, smean, sinv)

// MIOpenBatchNormActivInfer{Spatial,PerAct}Est (MIOpenBatchNormActivInfer.cl:52-184): per element,
// scale * ((x - mean) * rsqrt(var + epsilon)) + bias in one multiply-add, the rsqrt of double (a double epsilon),
// then the activation.
template <class T>
__device__ void bnf_infer_impl(BnCfg k, FAct a, const T* in, T* out, const float* bias, const float* scale,
                               const float* mean, const float* var, int spatial) {
    GRID_LOOP(i, k.nchw) {
        unsigned index = (unsigned)i, adj = index % k.chw, f = spatial ? adj / k.hw : adj;
        float inv = __double2float_rn(zlocm_amd::rsqrt(__dadd_rn((double)var[f], k.eps)));
        st(out, index, fact_fwd(a, FMA(scale[f], MUL(SUB(ld(in, index), mean[f]), inv), bias[f])));
    }
}
BN3(bnf_infer,
     (BnCfg k, FAct a, const T* in, T* out, const float* bias, const float* scale, const float* mean,
      const float* var, int spatial),
     (k, a, in, out, bias, scale, mean, var, spatial))

// Variant 0 (MIOpenBatchNormActivFwdTrainSpatial.cl:45-194): as the plain kernel's variant 0, the variance not
// clamped, its rsqrt of float (a float epsilon).
template <class T> __device__ void bnf_fwd0_impl BNF_FWD_PARAMS {
    const unsigned lid = threadIdx.x, grpid = blockIdx.x;
    const Seg g(k);
    const unsigned chwid = grpid * k.hw + lid % k.hw, lidihw = lid / k.hw;
    float mean = 0.f, var = 0.f;
    if (lid < g.seg) {
        for (unsigned n = 0; n < g.nloopm; ++n) {
            float t = ld(in, (n * g.segihw + lidihw) * k.chw + chwid);
            mean = ADD(mean, t);
            var = FMA(t, t, var);
        }
        unsigned index = (g.snhw + lidihw) * k.chw + chwid;
        float t = index < k.nchw ? ld(in, index) : 0.f;
        mean = ADD(mean, t);
        var = FMA(t, t, var);
    }
    gcn_reduce2(mean, var, k.inhw, lid, k.ldsgcn, bn_dyn, bn_dyn + blockDim.x);
    var = FMA(-mean, mean, var);
    const float inv = zlocm_amd::rsqrtf(ADD(var, (float)k.eps)), s = scale[grpid], b = bias[grpid];
    if (lid < g.seg) {
        for (unsigned n = 0; n <= g.nloopm; ++n) {
            unsigned index = ((n < g.nloopm ? n * g.segihw : g.snhw) + lidihw) * k.chw + chwid;
            if (n == g.nloopm && index >= k.nchw) break;
            st(out, index, fact_fwd(a, FMA(s, MUL(SUB(ld(in, index), mean), inv), b)));
        }
    }
    if (lid == 0) fstash(k, rmean, rvar, smean, sinv, mean, var, inv, grpid);
}
BN3(bnf_fwd0, BNF_FWD_PARAMS, BNF_FWD_ARGS)

// Variant 1 (MIOpenBatchNormActivFwdTrainSpatial.cl:196-450): one work-group per channel striding over N * HW,
// planes of 4096 or more read four contiguous elements at a time (across the plane's end where HW is not a multiple
// of 4, as MIOpen's reads do); the variance's rsqrt of double.
template <class T> __device__ void bnf_fwd1_impl BNF_FWD_PARAMS {
    const unsigned lid = threadIdx.x, grpid = blockIdx.x, g0 = k.grp0, chwid = grpid * k.hw;
    auto at = [&](unsigned l) {
        unsigned nidx = l / k.hw;
        return nidx * k.chw + chwid + (l - nidx * k.hw);
    };
    float mean = 0.f, var = 0.f;
    auto acc = [&](float v) {
        mean = ADD(mean, v);
        var = FMA(v, v, var);
    };
    if (k.hw >= 4096) {
        const unsigned grprd = g0 * 4, rem4 = k.nhw - k.nhw / grprd * grprd, less4 = k.nhw - rem4;
        auto acc4 = [&](unsigned index) {
            float v[4];
            for (int j = 0; j < 4; ++j) v[j] = ldz(k, in, index + j);
            for (int j = 0; j < 4; ++j) mean = ADD(mean, v[j]);
            for (int j = 0; j < 4; ++j) var = FMA(v[j], v[j], var);
        };
        for (unsigned kk = lid << 2; kk < less4; kk += grprd) acc4(at(kk));
        if (rem4 > 0) {
            unsigned index = at((lid << 2) + less4);
            if (index < k.nchw) acc4(index);
        }
    } else {
        const unsigned rem = k.nhw - k.nhw / g0 * g0, less = k.nhw - rem;
        for (unsigned kk = lid; kk < less; kk += g0) acc(ld(in, at(kk)));
        if (rem > 0 && lid < rem) acc(ldz(k, in, at(lid + less)));
    }
    gcn_reduce2(mean, var, k.inhw, lid, k.ldsgcn, bn_dyn, bn_dyn + blockDim.x);
    var = FMA(-mean, mean, var);
    const float inv = __double2float_rn(zlocm_amd::rsqrt(__dadd_rn((double)var, k.eps)));
    const float s = scale[grpid], b = bias[grpid];
    for (unsigned l = lid; l < k.nhw; l += g0) {
        unsigned index = at(l);
        st(out, index, fact_fwd(a, FMA(s, MUL(SUB(ld(in, index), mean), inv), b)));
    }
    if (lid == 0) fstash(k, rmean, rvar, smean, sinv, mean, var, inv, grpid);
}
BN3(bnf_fwd1, BNF_FWD_PARAMS, BNF_FWD_ARGS)

// Variant 3 (MIOpenBatchNormActivFwdTrainSpatial.cl:455-635): a thread per position of the plane looping over N;
// the variance's rsqrt of float.
template <class T> __device__ void bnf_fwd3_impl BNF_FWD_PARAMS {
    const unsigned lid = threadIdx.x, grpid = blockIdx.x, cidx = grpid * k.hw;
    float mean = 0.f, var = 0.f;
    if (lid < k.hw) {
        for (unsigned n = 0; n < k.n; ++n) {
            float v = ld(in, n * k.chw + cidx + lid);
            mean = ADD(mean, v);
            var = FMA(v, v, var);
        }
    }
    gcn_reduce2(mean, var, k.inhw, lid, k.ldsgcn, bn_dyn, bn_dyn + blockDim.x);
    var = FMA(-mean, mean, var);
    const float inv = zlocm_amd::rsqrtf(ADD(var, (float)k.eps)), s = scale[grpid], b = bias[grpid];
    if (lid < k.hw) {
        for (unsigned n = 0; n < k.n; ++n) {
            unsigned index = n * k.chw + cidx + lid;
            st(out, index, fact_fwd(a, FMA(s, MUL(SUB(ld(in, index), mean), inv), b)));
        }
    }
    if (lid == 0) fstash(k, rmean, rvar, smean, sinv, mean, var, inv, grpid);
}
BN3(bnf_fwd3, BNF_FWD_PARAMS, BNF_FWD_ARGS)

// MIOpenBatchNormActivFwdTrainPerActivation (MIOpenBatchNormActivFwdTrainPerAct.cl:39-130): a thread per feature,
// the sum and the sum of squares each divided by N (OpenCL's division), the variance mean^2 off by one multiply-add,
// its rsqrt of double.
template <class T> __device__ void bnf_fwd_pa_impl BNF_FWD_PARAMS {
    const unsigned p = blockIdx.x * blockDim.x + threadIdx.x;
    if (p >= k.hw) return;
    const unsigned adj = blockIdx.y * k.hw + p;
    const float nf = (float)k.n;
    float mean = 0.f, var = 0.f;
    for (unsigned n = 0; n < k.n; ++n) {
        float v = ld(in, k.chw * n + adj);
        mean = ADD(mean, v);
        var = FMA(v, v, var);
    }
    mean = zlocm_amd::divf(mean, nf);
    var = zlocm_amd::divf(var, nf);
    var = FMA(-mean, mean, var);
    const float inv = __double2float_rn(zlocm_amd::rsqrt(__dadd_rn((double)var, k.eps)));
    const float s = scale[adj], b = bias[adj];
    if (rmean) running_stash_pa(rmean, rvar, k, mean, var, adj, k.n);
    if (smean) smean[adj] = mean;
    if (sinv) sinv[adj] = inv;
    for (unsigned n = 0; n < k.n; ++n) {
        unsigned index = k.chw * n + adj;
        st(out, index, fact_fwd(a, FMA(s, MUL(SUB(ld(in, index), mean), inv), b)));
    }
}
BN3(bnf_fwd_pa, BNF_FWD_PARAMS, BNF_FWD_ARGS)

// One element of the fused backward: x-hat from the saved statistics, the normalized value
// mad(xhat, scale, bias), and dy taken through the activation's derivative there (with y, the activation's output).
template <class T>
__device__ __forceinline__ void bnf_elem(const FAct& a, const T* x, const T* y, const T* dy, unsigned index,
                                         float mean, float inv, float s, float b, float& xhat, float& d) {
    xhat = MUL(SUB(ld(x, index), mean), inv);
    d = fact_bwd(a, ld(dy, index), FMA(xhat, s, b), ld(y, index));
}

// Variant 0 (MIOpenBatchNormActivBwdSpatial.cl:44-225): variant 0's segments, the saved statistics, ds and db
// summed per thread and by gcn_reduce2, dx = (scale * inv * inhw) * (-xhat * ds + (NHW * dy - db)).
template <class T> __device__ void bnf_bwd0_impl BNF_BWD_PARAMS {
    const unsigned lid = threadIdx.x, grpid = blockIdx.x;
    const Seg g(k);
    const unsigned chwid = grpid * k.hw + lid % k.hw, lidihw = lid / k.hw;
    const float mean = smean[grpid], inv = sinv[grpid], s = scale[grpid], b = bias[grpid];
    auto elem = [&](unsigned n, unsigned& index, float& xhat, float& d) {
        index = ((n < g.nloopm ? n * g.segihw : g.snhw) + lidihw) * k.chw + chwid;
        if (n < g.nloopm || index < k.nchw) {
            bnf_elem(a, x, y, dy, index, mean, inv, s, b, xhat, d);
            return true;
        }
        xhat = d = 0.f;
        return false;
    };
    float ds = 0.f, db = 0.f;
    if (lid < g.seg) {
        for (unsigned n = 0; n <= g.nloopm; ++n) {
            unsigned index;
            float xhat, d;
            elem(n, index, xhat, d);
            db = ADD(db, d);
            ds = FMA(xhat, d, ds);
        }
    }
    gcn_reduce2(ds, db, 1.f, lid, k.ldsgcn, bn_dyn, bn_dyn + blockDim.x);
    if (lid < g.seg) {
        for (unsigned n = 0; n <= g.nloopm; ++n) {
            unsigned index;
            float xhat, d;
            if (elem(n, index, xhat, d)) st(dx, index, bwd_dx(k, d, xhat, s, inv, ds, db));
        }
    }
    if (lid == 0) {
        dbias[grpid] = db;
        dscale[grpid] = ds;
    }
}
BN3(bnf_bwd0, BNF_BWD_PARAMS, BNF_BWD_ARGS)

// Variant 1 (MIOpenBatchNormActivBwdSpatial.cl:227-592): one work-group per channel striding over N * HW four
// contiguous elements at a time (across the plane's end where HW is not a multiple of 4, as MIOpen's reads do).
template <class T> __device__ void bnf_bwd1_impl BNF_BWD_PARAMS {
    const unsigned lid = threadIdx.x, grpid = blockIdx.x, g0 = k.grp0, chwid = grpid * k.hw;
    const unsigned grprd = g0 * 4, rem4 = k.nhw - k.nhw / grprd * grprd, less4 = k.nhw - rem4;
    auto at = [&](unsigned l) {
        unsigned nidx = l / k.hw;
        return nidx * k.chw + chwid + (l - nidx * k.hw);
    };
    const float mean = smean[grpid], inv = sinv[grpid], s = scale[grpid], b = bias[grpid];
    float ds = 0.f, db = 0.f;
    auto acc4 = [&](unsigned index) {
        for (unsigned j = 0; j < 4; ++j) {
            float xhat = MUL(SUB(ldz(k, x, index + j), mean), inv);
            float d = fact_bwd(a, ldz(k, dy, index + j), FMA(xhat, s, b), ldz(k, y, index + j));
            db = ADD(db, d);
            ds = FMA(xhat, d, ds);
        }
    };
    for (unsigned kk = lid << 2; kk < less4; kk += grprd) acc4(at(kk));
    if (rem4 > 0) {
        unsigned index = at((lid << 2) + less4);
        if (index < k.nchw) acc4(index);
    }
    gcn_reduce2(ds, db, 1.f, lid, k.ldsgcn, bn_dyn, bn_dyn + blockDim.x);
    for (unsigned l = lid; l < k.nhw; l += g0) {
        unsigned index = at(l);
        float xhat, d;
        bnf_elem(a, x, y, dy, index, mean, inv, s, b, xhat, d);
        st(dx, index, bwd_dx(k, d, xhat, s, inv, ds, db));
    }
    if (lid == 0) {
        dbias[grpid] = db;
        dscale[grpid] = ds;
    }
}
BN3(bnf_bwd1, BNF_BWD_PARAMS, BNF_BWD_ARGS)

// Variant 3 (MIOpenBatchNormActivBwdSpatial.cl:597-753): a thread per position of the plane looping over N.
template <class T> __device__ void bnf_bwd3_impl BNF_BWD_PARAMS {
    const unsigned lid = threadIdx.x, grpid = blockIdx.x, cidx = grpid * k.hw;
    const float mean = smean[grpid], inv = sinv[grpid], s = scale[grpid], b = bias[grpid];
    float ds = 0.f, db = 0.f;
    if (lid < k.hw) {
        for (unsigned n = 0; n < k.n; ++n) {
            float xhat, d;
            bnf_elem(a, x, y, dy, n * k.chw + cidx + lid, mean, inv, s, b, xhat, d);
            db = ADD(db, d);
            ds = FMA(xhat, d, ds);
        }
    }
    gcn_reduce2(ds, db, 1.f, lid, k.ldsgcn, bn_dyn, bn_dyn + blockDim.x);
    if (lid < k.hw) {
        for (unsigned n = 0; n < k.n; ++n) {
            unsigned index = n * k.chw + cidx + lid;
            float xhat, d;
            bnf_elem(a, x, y, dy, index, mean, inv, s, b, xhat, d);
            st(dx, index, bwd_dx(k, d, xhat, s, inv, ds, db));
        }
    }
    if (lid == 0) {
        dbias[grpid] = db;
        dscale[grpid] = ds;
    }
}
BN3(bnf_bwd3, BNF_BWD_PARAMS, BNF_BWD_ARGS)

// MIOpenBatchNormActivBwdPerActivation (MIOpenBatchNormActivBwdPerAct.cl:47-160): a thread per feature looping over
// N twice, the second pass reading dy through FLOAT2FLOATPREC (MIOpen's FLOAT2FLOAPREC at :141 is undefined and the
// kernel never builds). dx = (inv / N) * mad(N, d * scale, -mad(xhat, dxhathat, dxhat)), the division OpenCL's.
template <class T> __device__ void bnf_bwd_pa_impl BNF_BWD_PARAMS {
    const unsigned p = blockIdx.y * blockDim.y + threadIdx.y;
    if (p >= k.hw) return;
    const unsigned adj = blockIdx.x * k.hw + p;
    const float mean = smean[adj], inv = sinv[adj], s = scale[adj], b = bias[adj];
    const float nf = (float)k.n;
    float ds = 0.f, db = 0.f, dxhat = 0.f, dxhathat = 0.f;
    for (unsigned n = 0; n < k.n; ++n) {
        float xhat, d;
        bnf_elem(a, x, y, dy, k.chw * n + adj, mean, inv, s, b, xhat, d);
        db = ADD(db, d);
        ds = FMA(xhat, d, ds);
        const float t1 = MUL(s, d);
        dxhat = ADD(dxhat, t1);
        dxhathat = FMA(t1, xhat, dxhathat);
    }
    for (unsigned n = 0; n < k.n; ++n) {
        const unsigned index = k.chw * n + adj;
        float xhat, d;
        bnf_elem(a, x, y, dy, index, mean, inv, s, b, xhat, d);
        const float t1 = FMA(xhat, dxhathat, dxhat);
        const float t2 = FMA(nf, MUL(d, s), -t1);
        st(dx, index, MUL(zlocm_amd::divf(inv, nf), t2));
    }
    dbias[adj] = db;
    dscale[adj] = ds;
}
BN3(bnf_bwd_pa, BNF_BWD_PARAMS, BNF_BWD_ARGS)
