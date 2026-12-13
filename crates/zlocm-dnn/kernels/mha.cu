// MIOpen's multi-head attention (its naive solvers MhaForward and MhaBackward, kernels of MIOpenSoftmaxAttn.cpp):
// batched GEMMs into float, the attention softmax with MIOpen's dropout, the backward attention step, row dot
// products and scaled copies with an absolute-maximum output, all in float (MIOpen 7.2.4's solvers take no other
// type on its rocBLAS-5 build). Dropout reproduces MIOpen's random numbers: rocRAND's XORWOW seeded with splitmix64(seed + n)
// for MIOpen's thread number n and skipped ahead `offset` draws; each row's element j takes draw j / THREADS of
// thread row * THREADS + j % THREADS, THREADS being MIOpen's block size for the row length.
//
// The arithmetic is MIOpen's as hiprtc compiles it for gfx950 (-O3, fast contraction): expf is AMD's
// (zlocm_amd::expf), divisions are correctly rounded, and each product feeding an addition is fused where MIOpen's
// is; every operation is written out with its rounding and the file builds with -fmad=false. Reductions are
// MIOpen's over 64-lane wavefronts (block_reduce).
#include "amd_math.h"
#include "common.cuh"

namespace {

// --- rocRAND XORWOW as MIOpen uses it ------------------------------------------------------------------------------

struct Xorwow {
    uint32_t d;
    uint32_t x[5];

    __device__ __forceinline__ uint32_t next() {
        const uint32_t t = x[0] ^ (x[0] >> 2);
        x[0] = x[1];
        x[1] = x[2];
        x[2] = x[3];
        x[3] = x[4];
        x[4] = (x[4] ^ (x[4] << 4)) ^ (t ^ (t << 1));
        d += 362437;
        return d + x[4];
    }

    // rocrand_init(seed, 0, offset): the state's linear part advanced `offset` steps through the matrices of 2^i
    // steps (`mha_jump_pow`, which `mha_rng_powers` fills), the Weyl counter by `offset` increments.
    __device__ __forceinline__ void init(uint64_t seed, uint64_t offset);

    // MIOpen's prng::xorwow_uniform: (0, 1], 2^-32 + v 2^-32 fused (miopen_rocrand.hpp:68).
    __device__ __forceinline__ float uniform() {
        return __fmaf_rn(static_cast<float>(next()), 2.3283064e-10f, 2.3283064e-10f);
    }
};

// The XORWOW linear step to the power 2^i, i < 64 (160 rows of 5 words each: the images of the unit vectors).
__device__ uint32_t mha_jump_pow[64 * 160 * 5];

// MIOpen's prng::hash (splitmix64's finalizer).
__device__ __forceinline__ uint64_t hash(uint64_t x) {
    x = (x ^ (x >> 30)) * 0xbf58476d1ce4e5b9ull;
    x = (x ^ (x >> 27)) * 0x94d049bb133111ebull;
    return x ^ (x >> 31);
}

// One XORWOW step's linear part applied to the 160-bit vector `v`.
__device__ __forceinline__ void step(uint32_t* v) {
    const uint32_t t = v[0] ^ (v[0] >> 2);
    v[0] = v[1];
    v[1] = v[2];
    v[2] = v[3];
    v[3] = v[4];
    v[4] = (v[4] ^ (v[4] << 4)) ^ (t ^ (t << 1));
}

// `m` (rows: images of the unit vectors) applied to `v`, into `out`.
__device__ __forceinline__ void apply(const uint32_t* m, const uint32_t* v, uint32_t* out) {
    uint32_t r[5] = {0, 0, 0, 0, 0};
    for (int b = 0; b < 160; ++b)
        if (v[b / 32] & (1u << (b % 32)))
            for (int k = 0; k < 5; ++k) r[k] ^= m[b * 5 + k];
    for (int k = 0; k < 5; ++k) out[k] = r[k];
}

__device__ __forceinline__ void Xorwow::init(uint64_t seed, uint64_t offset) {
    x[0] = 123456789U;
    x[1] = 362436069U;
    x[2] = 521288629U;
    x[3] = 88675123U;
    x[4] = 5783321U;
    d = 6615241U;
    const uint32_t s0 = static_cast<uint32_t>(seed) ^ 0x2c7f967fU;
    const uint32_t s1 = static_cast<uint32_t>(seed >> 32) ^ 0xa03697cbU;
    const uint32_t t0 = 1228688033U * s0;
    const uint32_t t1 = 2073658381U * s1;
    x[0] += t0;
    x[1] ^= t0;
    x[2] += t1;
    x[3] ^= t1;
    x[4] += t0;
    d += t1 + t0;
    for (int i = 0; i < 64 && (offset >> i) != 0; ++i)
        if ((offset >> i) & 1) apply(&mha_jump_pow[i * 800], x, x);
    d += static_cast<uint32_t>(offset) * 362437;
}

// --- block reductions ----------------------------------------------------------------------------------------------

template <bool MAX> __device__ __forceinline__ float combine(float a, float b) {
    return MAX ? fmaxf(a, b) : __fadd_rn(a, b);
}

// MIOpen's reductionBlock<THREADS / 64> (MIOpenSoftmaxAttn.cpp:80-168) of `v` over the block (a multiple of 64
// threads, at most 1024): each 64-lane wavefront's butterfly, `op(partner, own)` with the lane xor 1, 2, 4, 8, 16
// (ds_swizzle) and 32 (ds_bpermute), then reductionFullWarp<NumWarps> of the wavefronts' results in order (xor 1,
// 2, ...); every thread gets the result. With one wavefront it is reductionFullWarp<64>.
template <bool MAX> __device__ float block_reduce(float v) {
    __shared__ float lanes[1024];
    __shared__ float waves[16];
    const uint32_t lid = threadIdx.x, waves_n = blockDim.x / 64;
    for (uint32_t x = 1; x < 64; x <<= 1) {
        __syncthreads();
        lanes[lid] = v;
        __syncthreads();
        v = combine<MAX>(lanes[lid ^ x], v);
    }
    __syncthreads();
    if (lid % 64 == 0) waves[lid / 64] = v;
    __syncthreads();
    float w[16];
    for (uint32_t i = 0; i < waves_n; ++i) w[i] = waves[i];
    for (uint32_t x = 1; x < waves_n; x <<= 1)
        for (uint32_t i = 0; i < waves_n; i += 2 * x) w[i] = combine<MAX>(w[i + x], w[i]);
    return w[0];
}

// Atomic maximum of a non-negative float (ordered as its bits).
__device__ __forceinline__ void atomic_max_nonneg(float* p, float v) {
    atomicMax(reinterpret_cast<int*>(p), __float_as_int(v));
}

__device__ __forceinline__ float opt(const float* p) { return p ? *p : 1.f; }

} // namespace

// `mha_jump_pow`: the XORWOW linear step squared 63 times; one block of 160 threads, a row each.
extern "C" __global__ void mha_rng_powers() {
    __shared__ uint32_t pw[160 * 5];
    const int b = threadIdx.x;
    uint32_t v[5] = {0, 0, 0, 0, 0};
    v[b / 32] = 1u << (b % 32);
    step(v);
    for (int k = 0; k < 5; ++k) pw[b * 5 + k] = v[k];
    __syncthreads();
    for (int i = 0; i < 64; ++i) {
        for (int k = 0; k < 5; ++k) mha_jump_pow[i * 800 + b * 5 + k] = pw[b * 5 + k];
        uint32_t s[5];
        apply(pw, &pw[b * 5], s);
        __syncthreads();
        for (int k = 0; k < 5; ++k) pw[b * 5 + k] = s[k];
        __syncthreads();
    }
}

// MIOpen's SoftMaxWarp, SoftMaxBlock and SoftMaxCommon (MIOpenSoftmaxAttn.cpp:196-445): one block of THREADS
// threads per row of `seq` scores (bias [rows, seq] or null). With seq <= THREADS (Warp and Block: a score a thread,
// the others the identity) the row's values are v = in * descale_Q * descale_K, M = their maximum, Z =
// 1 / sum(exp(v - M)), p = exp(v - M) * Z. Past THREADS (Common: each thread's scores folded in order, :395-436) M is
// the maximum of in * descaler, Z = 1 / sum(exp(fma(in, descaler, -M))) and p = exp(fma(in, descaler, -M)) * Z.
// With a bias every path takes v = in * descaler + bias (each operation rounded) in M, Z and p alike. With `causal`
// the scores past the row's own position (j > row % seq) count as -infinity: out of M, 0 in Z and p, each still
// drawing its dropout number. Both reductions are block_reduce's. Amax (zeroed by the caller) gets the maximum p
// before dropout; out = 0 where dropped, else p * scale_S / (1 - dropout).
extern "C" __global__ void mha_softmax(const float* in, float* out, float* M, float* Z, const float* bias,
                                       float* amax, const float* descale_q, const float* descale_k,
                                       const float* scale_s, const uint64_t* seed, const uint64_t* offset,
                                       const float* dropout_p, uint32_t causal, uint32_t seq, uint64_t rows) {
    const uint32_t lid = threadIdx.x, threads = blockDim.x;
    const float lowest = -3.402823466e38f;
    const float descaler = __fmul_rn(opt(descale_q), opt(descale_k));
    const float dropout = (dropout_p && seed && offset) ? *dropout_p : 0.f;
    const float scaler = __fdiv_rn(opt(scale_s), __fsub_rn(1.f, dropout));
    float r_amax = 0.f;
    for (uint64_t row = blockIdx.x; row < rows; row += gridDim.x) {
        Xorwow rng;
        if (dropout > 0.f) {
            const uint32_t idx = static_cast<uint32_t>(row) * threads + lid;
            rng.init(hash(*seed + idx), *offset);
        }
        const float* line = in + row * seq;
        const float* bline = bias ? bias + row * seq : nullptr;
        const uint32_t last = causal ? static_cast<uint32_t>(row % seq) : seq - 1;
        auto value = [&](uint32_t j) {
            const float v = __fmul_rn(line[j], descaler);
            return bline ? __fadd_rn(v, bline[j]) : v;
        };
        float mx, zinv;
        if (seq <= threads) {
            const bool mine = lid < seq, live = lid <= last;
            const float v = live ? value(lid) : lowest;
            mx = block_reduce<true>(v);
            const float e = live ? zlocm_amd::expf(__fsub_rn(v, mx)) : 0.f;
            zinv = __fdiv_rn(1.f, block_reduce<false>(e));
            const float p = __fmul_rn(e, zinv);
            r_amax = fmaxf(r_amax, p);
            if (mine) {
                const bool drop = dropout > 0.f && rng.uniform() < dropout;
                out[row * seq + lid] = drop ? 0.f : __fmul_rn(p, scaler);
            }
        } else {
            auto score = [&](uint32_t j) { return j <= last ? value(j) : lowest; };
            float v = lid < seq ? score(lid) : lowest;
            for (uint32_t j = lid + threads; j < seq; j += threads) v = fmaxf(score(j), v);
            mx = block_reduce<true>(v);
            auto e = [&](uint32_t j) {
                if (j > last) return 0.f;
                return zlocm_amd::expf(bline ? __fsub_rn(value(j), mx) : __fmaf_rn(line[j], descaler, -mx));
            };
            float sum = lid < seq ? e(lid) : 0.f;
            for (uint32_t j = lid + threads; j < seq; j += threads) sum = __fadd_rn(e(j), sum);
            zinv = __fdiv_rn(1.f, block_reduce<false>(sum));
            for (uint32_t j = lid; j < seq; j += threads) {
                const float p = __fmul_rn(e(j), zinv);
                r_amax = fmaxf(r_amax, p);
                const bool drop = dropout > 0.f && rng.uniform() < dropout;
                out[row * seq + j] = drop ? 0.f : __fmul_rn(p, scaler);
            }
        }
        if (lid == 0 && M && Z) {
            M[row] = mx;
            Z[row] = zinv;
        }
    }
    if (amax) {
        r_amax = block_reduce<true>(r_amax);
        if (lid == 0) atomic_max_nonneg(amax, r_amax);
    }
}

// MIOpen's ScaleReduce: out = in * descale_a * descale_b * scale; Amax (zeroed by the
// caller) gets the maximum |in * descale_a * descale_b|.
extern "C" __global__ void mha_scale_reduce(const float* in, float* out, float* amax,
                                            const float* descale_a, const float* descale_b, const float* scale,
                                            uint64_t n) {
    const float descaler = __fmul_rn(*descale_a, *descale_b), scaler = *scale;
    float r_amax = 0.f;
    GRID_LOOP(i, n) {
        const float r = __fmul_rn(in[i], descaler);
        r_amax = fmaxf(r_amax, fabsf(r));
        out[i] = __fmul_rn(r, scaler);
    }
    r_amax = block_reduce<true>(r_amax);
    if (threadIdx.x == 0) atomic_max_nonneg(amax, r_amax);
}

// MIOpen's ScaleRowReduceWarp, Block and Common (MIOpenSoftmaxAttn.cpp:496-604): out[row] = sum over d of dO * O
// * scaler, scaler = descale_dO * descale_O * (1 - dropout); a block per row, a thread's first term dO * O * scaler
// rounded twice (0 past d), its later ones (d past THREADS) fused into its sum (:596-598), then block_reduce.
extern "C" __global__ void mha_row_dot(const float* dO, const float* O, float* out,
                                       const float* descale_do, const float* descale_o, const float* dropout_p,
                                       uint32_t d, uint64_t rows) {
    const float scaler = __fmul_rn(__fmul_rn(*descale_do, *descale_o), __fsub_rn(1.f, *dropout_p));
    for (uint64_t row = blockIdx.x; row < rows; row += gridDim.x) {
        auto prod = [&](uint32_t j) { return __fmul_rn(dO[row * d + j], O[row * d + j]); };
        float v = threadIdx.x < d ? __fmul_rn(prod(threadIdx.x), scaler) : 0.f;
        for (uint32_t j = threadIdx.x + blockDim.x; j < d; j += blockDim.x) v = __fmaf_rn(prod(j), scaler, v);
        v = block_reduce<false>(v);
        if (threadIdx.x == 0) out[row] = v;
    }
}

// MIOpen's BwdAttentionWarp, Block and Common (MIOpenSoftmaxAttn.cpp:606-837): per score, P = 0 where dropped,
// else exp(fma(QxK, descale_Q * descale_K, -M)) * Zinv * (1 / (1 - dropout)); QxK := P * scale_S;
// dS = fma(dOxV, descale_dO * descale_V * (1 - dropout), -dOxO) * scale * P (MIOpenSoftmaxAttn.cpp:663-669), stored
// * scale_dS in place of dOxV; Amax (zeroed by the caller) gets the maximum |dS|. Same threads and draws as
// mha_softmax, and P is the forward's: with a bias exp((QxK * descaler + bias) - M) (each operation rounded), with
// `causal` 0 past the row's own position.
extern "C" __global__ void mha_bwd_attention(float* qxk, const float* doxv, float* ds, const float* M,
                                             const float* zinv, const float* doxo, float* amax,
                                             const float* descale_q, const float* descale_k,
                                             const float* descale_do, const float* descale_v, const float* scale_s,
                                             const float* scale_ds, const uint64_t* seed, const uint64_t* offset,
                                             const float* dropout_p, const float* bias, uint32_t causal,
                                             float scale, uint32_t seq, uint64_t rows) {
    const uint32_t lid = threadIdx.x, threads = blockDim.x;
    const float dropout = (dropout_p && seed && offset) ? *dropout_p : 0.f;
    const float keep = __fsub_rn(1.f, dropout), inv_keep = __fdiv_rn(1.f, keep);
    const float descaler_qxk = __fmul_rn(*descale_q, *descale_k);
    const float descaler_doxv = __fmul_rn(__fmul_rn(*descale_do, *descale_v), keep);
    const float scaler_s = *scale_s, scaler_ds = *scale_ds;
    float r_amax = 0.f;
    for (uint64_t row = blockIdx.x; row < rows; row += gridDim.x) {
        Xorwow rng;
        if (dropout > 0.f) {
            const uint32_t idx = static_cast<uint32_t>(row) * threads + lid;
            rng.init(hash(*seed + idx), *offset);
        }
        const float m = M[row], z = zinv[row], dot = doxo[row];
        const uint32_t last = causal ? static_cast<uint32_t>(row % seq) : seq - 1;
        for (uint32_t j = lid; j < seq; j += threads) {
            const uint64_t i = row * seq + j;
            const bool drop = dropout > 0.f && rng.uniform() < dropout;
            const float arg = bias ? __fsub_rn(__fadd_rn(__fmul_rn(qxk[i], descaler_qxk), bias[i]), m)
                                   : __fmaf_rn(qxk[i], descaler_qxk, -m);
            const float e = zlocm_amd::expf(arg);
            const float p = (drop || j > last) ? 0.f : __fmul_rn(__fmul_rn(e, z), inv_keep);
            qxk[i] = __fmul_rn(p, scaler_s);
            const float g = __fmul_rn(__fmul_rn(__fmaf_rn(doxv[i], descaler_doxv, -dot), scale), p);
            ds[i] = __fmul_rn(g, scaler_ds);
            r_amax = fmaxf(r_amax, fabsf(g));
        }
    }
    r_amax = block_reduce<true>(r_amax);
    if (lid == 0) atomic_max_nonneg(amax, r_amax);
}
