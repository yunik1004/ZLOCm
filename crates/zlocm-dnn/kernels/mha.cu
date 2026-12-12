// MIOpen's multi-head attention (its naive solvers MhaForward and MhaBackward, kernels of MIOpenSoftmaxAttn.cpp):
// batched GEMMs into float, the attention softmax with MIOpen's dropout, the backward attention step, row dot
// products and scaled copies with an absolute-maximum output. Element types by code: 0 float, 1 fp8 (E4M3 FNUZ),
// 2 bf8 (E5M2 FNUZ). Dropout reproduces MIOpen's random numbers: rocRAND's XORWOW seeded with splitmix64(seed + n)
// for MIOpen's thread number n and skipped ahead `offset` draws; each row's element j takes draw j / THREADS of
// thread row * THREADS + j % THREADS, THREADS being MIOpen's block size for the row length.
#include "common.cuh"

namespace {

// --- FNUZ 8-bit floats (MIOpen's hip_f8 with negative-zero-NaN and clipping) ----------------------------------------

// The float of an 8-bit float with `wm` mantissa bits and `we` exponent bits, FNUZ (bias 2^(we-1), 0x80 NaN).
template <int wm, int we> __device__ __forceinline__ float f8_to_float(uint8_t x) {
    if (x == 0) return 0.f;
    if (x == 0x80) return __int_as_float(0x7F800001);
    uint32_t sign = x >> 7;
    uint32_t mantissa = x & ((1 << wm) - 1);
    int exponent = (x & 0x7F) >> wm;
    const int exp_low_cutoff = (1 << 7) - (1 << (we - 1)) + 1 - 1;
    if (exponent == 0) {
        int sh = 1 + __clz(mantissa) - (32 - wm);
        mantissa <<= sh;
        exponent += 1 - sh;
        mantissa &= (1 << wm) - 1;
    }
    exponent += exp_low_cutoff - 1;
    mantissa <<= 23 - wm;
    if (exponent <= 0) {
        mantissa |= 1 << 23;
        mantissa >>= 1 - exponent;
        exponent = 0;
    }
    return __int_as_float((sign << 31) | (exponent << 23) | mantissa);
}

// The 8-bit float nearest `f` (ties to even), saturating at the largest finite value; NaN and infinities to 0x80.
template <int wm, int we> __device__ __forceinline__ uint8_t float_to_f8(float f) {
    const int mfmt = 23;
    uint32_t x = __float_as_uint(f);
    uint32_t head = x & 0xFF800000;
    uint32_t mantissa = x & 0x7FFFFF;
    int exponent = (head >> 23) & 0xFF;
    uint32_t sign = head >> 31;
    const int bias = 127;
    if ((x & 0x7F800000) == 0x7F800000) return 0x80;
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
        mantissa += 1 << mfmt;
    }
    bool midpoint;
    if (exponent_diff <= wm)
        midpoint = (mantissa & ((1u << (mfmt - wm + exponent_diff)) - 1)) == (1u << (mfmt - wm + exponent_diff - 1));
    else
        midpoint = false;
    if (exponent_diff > 0)
        mantissa = exponent_diff < 32 ? mantissa >> exponent_diff : 0;
    else if (exponent_diff == -1)
        mantissa <<= 1;
    bool implicit_one = mantissa & (1 << mfmt);
    f8_exponent = (act_exponent + exponent_diff) + f8_bias - (implicit_one ? 0 : 1);
    uint32_t drop_mask = (1 << (mfmt - wm)) - 1;
    bool odd = mantissa & (1 << (mfmt - wm));
    mantissa += (midpoint ? (odd ? mantissa : mantissa - 1) : mantissa) & drop_mask;
    if (f8_exponent == 0) {
        if ((1 << mfmt) & mantissa) f8_exponent = 1;
    } else if ((1 << (mfmt + 1)) & mantissa) {
        mantissa >>= 1;
        f8_exponent++;
    }
    mantissa >>= (mfmt - wm);
    const int max_exp = (1 << we) - 1;
    if (f8_exponent > max_exp) {
        mantissa = (1 << wm) - 1;
        f8_exponent = max_exp;
    }
    if (f8_exponent == 0 && mantissa == 0) return 0;
    mantissa &= (1 << wm) - 1;
    return (sign << 7) | (f8_exponent << wm) | mantissa;
}

// Element `i` of `p`, of type code `t`, as float.
__device__ __forceinline__ float load(const void* p, int t, int64_t i) {
    switch (t) {
    case 1: return f8_to_float<3, 4>(static_cast<const uint8_t*>(p)[i]);
    case 2: return f8_to_float<2, 5>(static_cast<const uint8_t*>(p)[i]);
    default: return static_cast<const float*>(p)[i];
    }
}

// Stores `v` as element `i` of `p`, of type code `t`.
__device__ __forceinline__ void store(void* p, int t, int64_t i, float v) {
    switch (t) {
    case 1: static_cast<uint8_t*>(p)[i] = float_to_f8<3, 4>(v); break;
    case 2: static_cast<uint8_t*>(p)[i] = float_to_f8<2, 5>(v); break;
    default: static_cast<float*>(p)[i] = v;
    }
}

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

    // rocrand_init(seed, 0, offset) with `jump` the matrix of `offset` steps of the state's linear part.
    __device__ __forceinline__ void init(uint64_t seed, uint64_t offset, const uint32_t* jump) {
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
        if (offset != 0) {
            uint32_t r[5] = {0, 0, 0, 0, 0};
            for (int b = 0; b < 160; ++b)
                if (x[b / 32] & (1u << (b % 32)))
                    for (int k = 0; k < 5; ++k) r[k] ^= jump[b * 5 + k];
            for (int k = 0; k < 5; ++k) x[k] = r[k];
            d += static_cast<uint32_t>(offset) * 362437;
        }
    }

    // MIOpen's prng::xorwow_uniform: (0, 1].
    __device__ __forceinline__ float uniform() { return 2.3283064e-10f + static_cast<float>(next()) * 2.3283064e-10f; }
};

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

// --- block reductions ----------------------------------------------------------------------------------------------

template <bool MAX> __device__ __forceinline__ float combine(float a, float b) { return MAX ? fmaxf(a, b) : a + b; }

// `v` reduced over the block (at most 1024 threads); every thread gets the result.
template <bool MAX> __device__ float block_reduce(float v) {
    __shared__ float tmp[32];
    for (int o = 16; o > 0; o >>= 1) v = combine<MAX>(v, __shfl_xor_sync(0xffffffffu, v, o));
    const int warp = threadIdx.x / 32, lane = threadIdx.x % 32, warps = (blockDim.x + 31) / 32;
    __syncthreads();
    if (lane == 0) tmp[warp] = v;
    __syncthreads();
    v = lane < warps ? tmp[lane] : (MAX ? -3.402823466e38f : 0.f);
    for (int o = 16; o > 0; o >>= 1) v = combine<MAX>(v, __shfl_xor_sync(0xffffffffu, v, o));
    return v;
}

// Atomic maximum of a non-negative float (ordered as its bits).
__device__ __forceinline__ void atomic_max_nonneg(float* p, float v) {
    atomicMax(reinterpret_cast<int*>(p), __float_as_int(v));
}

__device__ __forceinline__ float opt(const float* p) { return p ? *p : 1.f; }

} // namespace

// The matrix of `*offset` XORWOW steps (160 rows of 5 words) into `out`; one block of 160 threads.
extern "C" __global__ void mha_rng_jump(const uint64_t* offset, uint32_t* out) {
    __shared__ uint32_t pw[160 * 5];
    __shared__ uint32_t acc[160 * 5];
    const int b = threadIdx.x;
    const uint64_t n = offset ? *offset : 0;
    uint32_t v[5] = {0, 0, 0, 0, 0};
    v[b / 32] = 1u << (b % 32);
    for (int k = 0; k < 5; ++k) acc[b * 5 + k] = v[k];
    step(v);
    for (int k = 0; k < 5; ++k) pw[b * 5 + k] = v[k];
    __syncthreads();
    for (int bit = 0; bit < 64 && (n >> bit) != 0; ++bit) {
        uint32_t r[5], s[5];
        if ((n >> bit) & 1) apply(pw, &acc[b * 5], r);
        apply(pw, &pw[b * 5], s);
        __syncthreads();
        if ((n >> bit) & 1)
            for (int k = 0; k < 5; ++k) acc[b * 5 + k] = r[k];
        for (int k = 0; k < 5; ++k) pw[b * 5 + k] = s[k];
        __syncthreads();
    }
    for (int k = 0; k < 5; ++k) out[b * 5 + k] = acc[b * 5 + k];
}

// C[z] (m x n, float, leading dimension ldc) = alpha * op(A[z]) * op(B[z]) for `batch` matrices, row-major; op(A)
// is m x k (A[i * lda + p], or A[p * lda + i] transposed), op(B) k x n (B[p * ldb + j], or B[j * ldb + p]).
// Blocks of 16 x 16 threads, a 16 x 16 tile of C each.
extern "C" __global__ void mha_gemm(const void* A, int ta, const void* B, int tb, float* C, int m, int n, int k,
                                    int lda, int ldb, int ldc, long long sa, long long sb, long long sc, int trans_a,
                                    int trans_b, float alpha, long long batch) {
    __shared__ float as[16][17];
    __shared__ float bs[16][17];
    const int tx = threadIdx.x, ty = threadIdx.y;
    const int i = blockIdx.y * 16 + ty, j = blockIdx.x * 16 + tx;
    for (long long z = blockIdx.z; z < batch; z += gridDim.z) {
        const long long a0 = z * sa, b0 = z * sb;
        float sum = 0.f;
        for (int p0 = 0; p0 < k; p0 += 16) {
            // as[ty][tx] = op(A)[blockIdx.y * 16 + ty][p0 + tx]; bs[ty][tx] = op(B)[p0 + ty][blockIdx.x * 16 + tx].
            {
                const int r = blockIdx.y * 16 + ty, p = p0 + tx;
                float v = 0.f;
                if (r < m && p < k)
                    v = load(A, ta, a0 + (trans_a ? (long long)p * lda + r : (long long)r * lda + p));
                as[ty][tx] = v;
            }
            {
                const int p = p0 + ty, c = blockIdx.x * 16 + tx;
                float v = 0.f;
                if (p < k && c < n)
                    v = load(B, tb, b0 + (trans_b ? (long long)c * ldb + p : (long long)p * ldb + c));
                bs[ty][tx] = v;
            }
            __syncthreads();
#pragma unroll
            for (int q = 0; q < 16; ++q) sum += as[ty][q] * bs[q][tx];
            __syncthreads();
        }
        if (i < m && j < n) C[z * sc + (long long)i * ldc + j] = alpha * sum;
    }
}

// MIOpen's SoftMaxWarp/Block/Common: one block of THREADS threads per row of `seq` scores. The row's values are
// in * descale_Q * descale_K - bias (bias [rows, seq] or null), positions past the row's own (j > row % seq)
// excluded under a causal mask; M = their maximum, Z = 1 / sum(exp(v - M)), p = exp(v - M) * Z; Amax (zeroed by
// the caller) gets the maximum p before dropout; out = 0 where dropped, else p * scale_S / (1 - dropout).
extern "C" __global__ void mha_softmax(const float* in, void* out, int out_t, float* M, float* Z, const float* bias,
                                       float* amax, const float* descale_q, const float* descale_k,
                                       const float* scale_s, const uint64_t* seed, const uint64_t* offset,
                                       const float* dropout_p, const uint32_t* jump, uint32_t seq, uint64_t rows,
                                       int causal) {
    const uint32_t lid = threadIdx.x, threads = blockDim.x;
    const float descaler = opt(descale_q) * opt(descale_k);
    const float dropout = (dropout_p && seed && offset) ? *dropout_p : 0.f;
    const float scaler = opt(scale_s) / (1.f - dropout);
    float r_amax = 0.f;
    for (uint64_t row = blockIdx.x; row < rows; row += gridDim.x) {
        Xorwow rng;
        if (dropout > 0.f) {
            const uint32_t idx = static_cast<uint32_t>(row) * threads + lid;
            rng.init(hash(*seed + idx), *offset, jump);
        }
        const float* line = in + row * seq;
        const float* bline = bias ? bias + row * seq : nullptr;
        const uint32_t last = causal ? static_cast<uint32_t>(row % seq) : seq - 1;
        float mx = -3.402823466e38f;
        for (uint32_t j = lid; j <= last; j += threads) {
            float v = line[j] * descaler;
            if (bline) v -= bline[j];
            mx = fmaxf(mx, v);
        }
        mx = block_reduce<true>(mx);
        float sum = 0.f;
        for (uint32_t j = lid; j <= last; j += threads) {
            float v = line[j] * descaler;
            if (bline) v -= bline[j];
            sum += expf(v - mx);
        }
        const float zinv = 1.f / block_reduce<false>(sum);
        for (uint32_t j = lid; j < seq; j += threads) {
            float p = 0.f;
            if (j <= last) {
                float v = line[j] * descaler;
                if (bline) v -= bline[j];
                p = expf(v - mx) * zinv;
            }
            r_amax = fmaxf(r_amax, p);
            const bool drop = dropout > 0.f && rng.uniform() < dropout;
            store(out, out_t, row * seq + j, drop ? 0.f : p * scaler);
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

// MIOpen's ScaleReduce: out = in * descale_a * descale_b * scale (stored as type `out_t`); Amax (zeroed by the
// caller) gets the maximum |in * descale_a * descale_b|.
extern "C" __global__ void mha_scale_reduce(const float* in, void* out, int out_t, float* amax,
                                            const float* descale_a, const float* descale_b, const float* scale,
                                            uint64_t n) {
    const float descaler = *descale_a * *descale_b, scaler = *scale;
    float r_amax = 0.f;
    GRID_LOOP(i, n) {
        const float r = in[i] * descaler;
        r_amax = fmaxf(r_amax, fabsf(r));
        store(out, out_t, i, r * scaler);
    }
    r_amax = block_reduce<true>(r_amax);
    if (threadIdx.x == 0) atomic_max_nonneg(amax, r_amax);
}

// MIOpen's ScaleRowReduce: out[row] = sum over d of dO * O * descale_dO * descale_O * (1 - dropout); a block per row.
extern "C" __global__ void mha_row_dot(const void* dO, int do_t, const void* O, int o_t, float* out,
                                       const float* descale_do, const float* descale_o, const float* dropout_p,
                                       uint32_t d, uint64_t rows) {
    const float scaler = *descale_do * *descale_o * (1.f - *dropout_p);
    for (uint64_t row = blockIdx.x; row < rows; row += gridDim.x) {
        float v = 0.f;
        for (uint32_t j = threadIdx.x; j < d; j += blockDim.x)
            v += load(dO, do_t, row * d + j) * load(O, o_t, row * d + j) * scaler;
        v = block_reduce<false>(v);
        if (threadIdx.x == 0) out[row] = v;
    }
}

// MIOpen's BwdAttention: per score, P = 0 where dropped (or masked), else
// exp(QxK * descale_Q * descale_K - M) * Zinv / (1 - dropout); QxK := P * scale_S;
// dS = (dOxV * descale_dO * descale_V * (1 - dropout) - dOxO) * scale * P, stored * scale_dS as `ds_t` (in place of
// dOxV when float); Amax (zeroed by the caller) gets the maximum |dS|. Same threads and draws as mha_softmax.
extern "C" __global__ void mha_bwd_attention(float* qxk, const float* doxv, void* ds, int ds_t, const float* M,
                                             const float* zinv, const float* doxo, float* amax,
                                             const float* descale_q, const float* descale_k,
                                             const float* descale_do, const float* descale_v, const float* scale_s,
                                             const float* scale_ds, const uint64_t* seed, const uint64_t* offset,
                                             const float* dropout_p, const uint32_t* jump, float scale, uint32_t seq,
                                             uint64_t rows, int causal) {
    const uint32_t lid = threadIdx.x, threads = blockDim.x;
    const float dropout = (dropout_p && seed && offset) ? *dropout_p : 0.f;
    const float keep = 1.f - dropout, inv_keep = 1.f / keep;
    const float descaler_qxk = *descale_q * *descale_k;
    const float descaler_doxv = *descale_do * *descale_v * keep;
    const float scaler_s = *scale_s, scaler_ds = *scale_ds;
    float r_amax = 0.f;
    for (uint64_t row = blockIdx.x; row < rows; row += gridDim.x) {
        Xorwow rng;
        if (dropout > 0.f) {
            const uint32_t idx = static_cast<uint32_t>(row) * threads + lid;
            rng.init(hash(*seed + idx), *offset, jump);
        }
        const float m = M[row], z = zinv[row], dot = doxo[row];
        const uint32_t last = causal ? static_cast<uint32_t>(row % seq) : seq - 1;
        for (uint32_t j = lid; j < seq; j += threads) {
            const uint64_t i = row * seq + j;
            const bool drop = dropout > 0.f && rng.uniform() < dropout;
            const float p = (drop || j > last) ? 0.f : expf(qxk[i] * descaler_qxk - m) * z * inv_keep;
            qxk[i] = p * scaler_s;
            const float g = (doxv[i] * descaler_doxv - dot) * scale * p;
            store(ds, ds_t, i, g * scaler_ds);
            r_amax = fmaxf(r_amax, fabsf(g));
        }
    }
    r_amax = block_reduce<true>(r_amax);
    if (lid == 0) atomic_max_nonneg(amax, r_amax);
}
