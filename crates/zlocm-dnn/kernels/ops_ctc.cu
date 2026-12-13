// MIOpen 7.2.4's CTC loss kernel (`MIOpenCTCLoss.cl`, `CTCLossGPU`): one block of `blockDim.x` threads per batch
// element at a time (elements `blockIdx.x, blockIdx.x + gridDim.x, ...`), the forward variables (alpha) in the
// workspace, the backward ones (beta) in two rows the steps alternate between, the loss -log(p(l|x)) and the
// gradient with respect to the network's activations (softmax applied: exp(log-prob) minus the occupancy) or to the
// log-probabilities given (minus the occupancy over the probability). In log space, cut off at -1e20 (minus infinity
// in half). Float accumulates the gradient by an atomic log-add-exp per (step, label position), as MIOpen's
// `OPT_ATOMIC_LOGADDEXP`; half by two threads in turn, blanks and labels, as MIOpen's other path. Half rounds each
// operation's result to half, as MIOpen's half arithmetic does. Labels, the extended label sequence and beta live in
// the workspace (MIOpen's global-memory variant; its local-memory variant computes the same).
//
// Where MIOpen's kernel goes wrong this one does not (docs/ARCHITECTURE.md, MIOpen): an empty label sequence's
// forward and backward variables start at its one position, and its loss is that position's alone; a sequence of no
// input steps has loss 0; the gradient is 0 at the steps past a sequence's input length; the float path's atomic
// accumulation addresses the gradient with the gradient's strides.
//
// The math is OpenCL's as MIOpen builds it for gfx950 (amd_math.h): float `exp` and `log` are zlocm_amd::expf and
// logf, half's zlocm_amd::hexp and hlog; `g -= p * 2` is the fma OpenCL's contraction makes of it; every other
// operation is rounded on its own.
#include "amd_math.h"
#include "common.cuh"

template <class T> struct Num;
template <> struct Num<float> {
    static __device__ __forceinline__ float r(float v) { return v; }
    static __device__ __forceinline__ float exp(float v) { return zlocm_amd::expf(v); }
    static __device__ __forceinline__ float log(float v) { return zlocm_amd::logf(v); }
    static __device__ __forceinline__ float ld(const float* p) { return *p; }
    static __device__ __forceinline__ void st(float* p, float v) { *p = v; }
};
template <> struct Num<__half> {
    static __device__ __forceinline__ float r(float v) { return __half2float(__float2half(v)); }
    // `v` is a half's value.
    static __device__ __forceinline__ float exp(float v) { return __half2float(zlocm_amd::hexp(__float2half(v))); }
    static __device__ __forceinline__ float log(float v) { return __half2float(zlocm_amd::hlog(__float2half(v))); }
    static __device__ __forceinline__ float ld(const __half* p) { return __half2float(*p); }
    static __device__ __forceinline__ void st(__half* p, float v) { *p = __float2half(v); }
};

// `NEGATIVE_CUTOFF_VAL`: (_FLOAT)(-1e20).
template <class T> __device__ __forceinline__ float neg_cutoff() { return Num<T>::r(-1e20f); }

// `LogAddExp`, each operation rounded to T.
template <class T> __device__ __forceinline__ float log_add_exp(float x, float y) {
    using N = Num<T>;
    const float neg = neg_cutoff<T>();
    float a = fmaxf(x, y), b = fminf(x, y);
    float c = N::r(__fsub_rn(b, a));
    if (c <= neg) return fmaxf(a, neg);
    return fmaxf(N::r(__fadd_rn(a, N::log(N::r(__fadd_rn(N::exp(c), 1.f))))), neg);
}

// `AtomicLogAddExp` (float).
__device__ __forceinline__ void atomic_log_add_exp(float* addr, float operand) {
    const float neg = -1e20f;
    unsigned int* p = reinterpret_cast<unsigned int*>(addr);
    unsigned int cur = __float_as_uint(*(volatile float*)addr), prev;
    do {
        prev = cur;
        float pv = __uint_as_float(prev);
        float a = fmaxf(pv, operand), b = fminf(pv, operand), c = __fsub_rn(b, a);
        float nv = c <= neg ? fmaxf(a, neg)
                            : fmaxf(__fadd_rn(a, zlocm_amd::logf(__fadd_rn(zlocm_amd::expf(c), 1.f))), neg);
        cur = atomicCAS(p, prev, __float_as_uint(nv));
    } while (cur != prev);
}

struct CtcArgs {
    uint64_t probs;      // log-probabilities: the workspace's softmax output, or the given tensor
    uint64_t ws;         // the workspace (T units for the offsets below)
    uint64_t dim;        // the workspace's ints
    uint64_t losses;
    uint64_t grads;
    uint32_t batch, classes, max_t, max_s;
    uint64_t lb_prime_offset, alpha_offset, beta_offset;
    uint64_t ps0, ps1, gs0, gs1;  // probability (USE_PROBS) and gradient strides of T and N
    int32_t blank;               // BLANK_LB, clamped to the classes
    int32_t softmax;             // SOFTMAX_APPLIED
};

template <class T, bool ATOMIC> __device__ void ctc_impl(const CtcArgs a) {
    using N = Num<T>;
    const float neg = neg_cutoff<T>();
    const T* probs = reinterpret_cast<const T*>(a.probs);
    T* ws = reinterpret_cast<T*>(a.ws);
    int* dim = reinterpret_cast<int*>(a.dim);
    T* grads = reinterpret_cast<T*>(a.grads);
    const uint32_t lid = threadIdx.x, wpg = blockDim.x, B = a.batch, C = a.classes, S = a.max_s;
    const uint32_t blank = (uint32_t)a.blank;
    for (uint32_t bid = blockIdx.x; bid < B; bid += gridDim.x) {
        const uint32_t input_len = dim[bid], label_len = dim[B + bid], label_off = dim[2 * B + bid];
        const uint32_t repeat = dim[3 * B + bid];
        for (uint64_t i = lid; i < (uint64_t)(a.max_t - input_len) * C; i += wpg)
            N::st(grads + (input_len + i / C) * a.gs0 + bid * a.gs1 + i % C, 0.f);
        if (input_len == 0) {
            if (lid == 0) N::st(reinterpret_cast<T*>(a.losses) + bid, 0.f);
            continue;
        }
        int* lp = dim + a.lb_prime_offset + (uint64_t)bid * S;
        for (uint32_t i = lid; i < label_len; i += wpg) lp[2 * i + 1] = dim[4 * B + label_off + i];
        T* alpha = ws + a.alpha_offset + (uint64_t)bid * a.max_t * S;
        for (uint64_t i = lid; i < (uint64_t)a.max_t * S; i += wpg) N::st(alpha + i, neg);
        T* beta0 = ws + a.beta_offset + (uint64_t)bid * 2 * S;
        T* beta1 = beta0 + S;
        for (uint32_t i = lid; i < 2 * S; i += wpg) N::st(beta0 + i, neg);
        __syncthreads();
        const uint32_t L = 2 * label_len + 1, first_last = L > 1 ? 1 : 0;
        auto label = [&](uint32_t i) { return i % 2 == 0 ? blank : (uint32_t)lp[i]; };

        // CTCAlpha.
        {
            const uint32_t aidx0 = label_len + repeat < input_len ? 0 : 1;
            for (uint32_t i = aidx0 + lid; i <= first_last; i += wpg)
                N::st(alpha + i, N::ld(probs + bid * a.ps1 + label(i)));
            __syncthreads();
            for (uint32_t j = 1; j < input_len; j++) {
                for (uint32_t i = lid; i <= L - 1; i += wpg) {
                    uint32_t lb_cur = label(i), lb_pre = i % 2 == 0 || i < 2 ? blank : (uint32_t)lp[i - 2];
                    uint64_t t1s = (uint64_t)(j - 1) * L + i;
                    float a_t1s = N::ld(alpha + t1s);
                    float a_ts = i == 0 ? a_t1s : log_add_exp<T>(a_t1s, N::ld(alpha + t1s - 1));
                    if (i >= 2 && lb_cur != blank && lb_cur != lb_pre)
                        a_ts = log_add_exp<T>(a_ts, N::ld(alpha + t1s - 2));
                    a_ts = N::r(__fadd_rn(a_ts, N::ld(probs + j * a.ps0 + bid * a.ps1 + lb_cur)));
                    N::st(alpha + (uint64_t)j * L + i, fmaxf(a_ts, neg));
                }
                __syncthreads();
            }
            if (lid == 0) {
                uint64_t n = (uint64_t)input_len * L;
                const float before = L > 1 ? N::ld(alpha + n - 2) : neg;
                N::st(reinterpret_cast<T*>(a.losses) + bid, -log_add_exp<T>(N::ld(alpha + n - 1), before));
            }
        }
        for (uint32_t i = lid; i < S; i += wpg) {
            N::st(beta0 + i, neg);
            N::st(beta1 + i, neg);
        }
        __syncthreads();

        // CTCGradient.
        const float prob_lx_log = -N::ld(reinterpret_cast<T*>(a.losses) + bid);
        // The class loop closing each step: the accumulated log-occupancy into the gradient.
        auto finish = [&](uint32_t j) {
            for (uint32_t i = lid; i < C; i += wpg) {
                uint64_t gidx = j * a.gs0 + bid * a.gs1 + i;
                float p = N::ld(probs + j * a.ps0 + bid * a.ps1 + i);
                float g = N::ld(grads + gidx);
                g = N::r(a.softmax ? __fsub_rn(g, p) : __fmaf_rn(-p, 2.f, g));
                g = N::r(__fsub_rn(g, prob_lx_log));
                g = g <= neg ? 0.f : N::exp(g);
                N::st(grads + gidx, a.softmax ? N::r(__fsub_rn(N::exp(p), g)) : -g);
            }
        };
        for (uint32_t j = 0; j < input_len; j++)
            for (uint32_t i = lid; i < C; i += wpg) N::st(grads + j * a.gs0 + bid * a.gs1 + i, neg);
        __syncthreads();
        {
            const uint32_t last = input_len - 1;
            const uint32_t aidx1 = label_len + repeat < input_len ? 0 : 1;
            for (uint32_t k = aidx1 + lid; k <= first_last; k += wpg) {
                uint32_t k1 = L - 1 - k, lb_cur = label(k1);
                float p = N::ld(probs + last * a.ps0 + bid * a.ps1 + lb_cur);
                N::st(beta0 + k1, p);
                float at = N::r(__fadd_rn(N::ld(alpha + (uint64_t)last * L + k1), p));
                N::st(grads + last * a.gs0 + bid * a.gs1 + lb_cur, log_add_exp<T>(neg, at));
            }
            __syncthreads();
            finish(last);
            __syncthreads();
        }
        for (uint32_t j = 1; j < input_len; j++) {
            const uint32_t j1 = input_len - 1 - j;
            T* rd = j % 2 == 0 ? beta1 : beta0;
            T* wr = j % 2 == 0 ? beta0 : beta1;
            for (uint32_t k = lid; k <= L - 1; k += wpg) {
                uint32_t k1 = L - 1 - k, lb_cur = label(k1);
                uint32_t lb_pre = k1 % 2 == 0 || k1 + 3 > L ? blank : (uint32_t)lp[k1 + 2];
                float b = N::ld(rd + k1);
                if (k1 + 2 <= L) b = log_add_exp<T>(b, N::ld(rd + k1 + 1));
                if (k1 + 3 <= L && lb_cur != blank && lb_cur != lb_pre) b = log_add_exp<T>(b, N::ld(rd + k1 + 2));
                b = N::r(__fadd_rn(b, N::ld(probs + j1 * a.ps0 + bid * a.ps1 + lb_cur)));
                b = fmaxf(b, neg);
                N::st(wr + k1, b);
                if constexpr (ATOMIC) {
                    b = __fadd_rn(b, N::ld(alpha + (uint64_t)j1 * L + k1));
                    atomic_log_add_exp(reinterpret_cast<float*>(grads) + j1 * a.gs0 + bid * a.gs1 + lb_cur, b);
                }
            }
            if constexpr (!ATOMIC) {
                __syncthreads();
                if (lid == 0 || lid == 1)
                    for (uint32_t k = 0; k < label_len; k++) {
                        uint32_t klid = 2 * k + lid, lb_cur = lid == 0 ? blank : (uint32_t)lp[klid];
                        uint64_t gidx = j1 * a.gs0 + bid * a.gs1 + lb_cur;
                        float b = N::r(__fadd_rn(N::ld(wr + klid), N::ld(alpha + (uint64_t)j1 * L + klid)));
                        N::st(grads + gidx, log_add_exp<T>(N::ld(grads + gidx), b));
                    }
                if (lid == 0) {
                    uint32_t k = 2 * label_len;
                    uint64_t gidx = j1 * a.gs0 + bid * a.gs1 + blank;
                    float b = N::r(__fadd_rn(N::ld(wr + k), N::ld(alpha + (uint64_t)j1 * L + k)));
                    N::st(grads + gidx, log_add_exp<T>(N::ld(grads + gidx), b));
                }
            }
            __syncthreads();
            finish(j1);
            __syncthreads();
        }
    }
}

extern "C" __global__ void ctc_loss_f32(const CtcArgs a) { ctc_impl<float, true>(a); }
extern "C" __global__ void ctc_loss_f16(const CtcArgs a) { ctc_impl<__half, false>(a); }
