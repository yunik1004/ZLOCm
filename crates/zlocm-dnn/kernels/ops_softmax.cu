// MIOpen 7.2.4's softmax kernels (projects/miopen/src/kernels/MIOpenSoftmax.cl, MIOpenSoftmaxAttn.cpp) in their
// order of operations and precision (prec.cuh).
#include "amd_math.h"
#include "prec.cuh"

// MIOpenSoftmax.cl's two types: half (MIOPEN_USE_FP16) and float (MIOPEN_USE_FP32).
#define SM_INSTANTIATE(NAME, PARAMS, ARGS)                                                                            \
    ZLOCM_INSTANCE_T(NAME, f32, float, PARAMS, ARGS)                                                                  \
    ZLOCM_INSTANCE_T(NAME, f16, __half, PARAMS, ARGS)

// OpenCL's float division as AMD's compiler lowers it for its 2.5-ulp `fpmath` (amd_math.h's `divf`), and half's
// (`hdiv`).
__device__ __forceinline__ float ocl_div(float a, float b) { return zlocm_amd::divf(a, b); }
__device__ __forceinline__ __half ocl_div(__half a, __half b) { return zlocm_amd::hdiv(a, b); }

template <class P> __device__ __forceinline__ P neg_cutoff();
template <> __device__ __forceinline__ float neg_cutoff<float>() { return -1e20f; }
template <> __device__ __forceinline__ __half neg_cutoff<__half>() { return __float2half_rn(-1e4f); }
template <class P> __device__ __forceinline__ P max_val();
template <> __device__ __forceinline__ float max_val<float>() { return 3.402823466e+38f; }
template <> __device__ __forceinline__ __half max_val<__half>() { return __float2half_rn(65504.f); }

// MIOpenSoftmax.cl's LogAddExp.
template <class P> __device__ __forceinline__ P log_add_exp(P x, P y) {
    P a = p_fmax(x, y);
    if (a <= neg_cutoff<P>()) return neg_cutoff<P>();
    P b = p_fmin(x, y);
    if (b <= neg_cutoff<P>()) return a;
    P c = b - a;
    return c <= neg_cutoff<P>() ? a : a + p_log(p_exp(c) + p_of<P>(1.f));
}

// Where element `i` of row (n, s) lies: the packed formula of a packed tensor, else its four strides, the element's
// index split by the mode as the kernel splits it (W's stride taken from the descriptor, where MIOpen takes it as 1).
struct SmAddr {
    long long packed, nstr, cstr, hstr, wstr;
};
struct SmShape {
    int vs, grid, spatial, h, w, instance;
};
__device__ __forceinline__ long sm_at(const SmAddr& t, const SmShape& sh, int n, int s, int i) {
    if (t.packed) return ((long)n * sh.vs + i) * sh.spatial + s;
    if (sh.instance) {
        int hw = sh.w * sh.h;
        return n * t.nstr + (i / hw) * t.cstr + ((i % hw) / sh.w) * t.hstr + ((i % hw) % sh.w) * t.wstr;
    }
    return n * t.nstr + i * t.cstr + (s / sh.w) * t.hstr + (s % sh.w) * t.wstr;
}

// alg: 0 fast, 1 accurate, 2 log. G threads per row (256: CSR-vector, else CSR-stream's BATCH_SIZE), 256 / G rows
// per block of 256; each thread over the row's elements lid, lid + G, ..., then a halving tree over the G threads.
template <class T>
__device__ void softmax_fwd_impl(const T* x, T* y, SmShape sh, SmAddr xa, SmAddr ya, int G, int alg, int use_alpha,
                                 int use_beta, float alpha, float beta) {
    typedef typename Prec<T>::type P;
    __shared__ P l[256];
    const int lid = threadIdx.x, bl = lid % G, rows = 256 / G;
    for (long base = (long)blockIdx.x * rows; base < sh.grid; base += (long)gridDim.x * rows) {
        const long row = base + lid / G;
        const bool live = row < sh.grid;
        const int n = live ? (int)(row / sh.spatial) : 0, s = live ? (int)(row % sh.spatial) : 0;
        P mx = p_of<P>(0.f);
        if (alg != 0) {
            P t = -max_val<P>();
            if (live)
                for (int i = bl; i < sh.vs; i += G) t = p_fmax(to_p(x[sm_at(xa, sh, n, s, i)]), t);
            l[lid] = t;
            __syncthreads();
            for (int k = G >> 1; k > 0; k >>= 1) {
                if (bl < k) l[lid] = p_fmax(l[lid], l[lid + k]);
                __syncthreads();
            }
            mx = l[lid - bl];
            __syncthreads();
        }
        P t = alg == 2 ? neg_cutoff<P>() : p_of<P>(0.f);
        if (live)
            for (int i = bl; i < sh.vs; i += G) {
                P v = to_p(x[sm_at(xa, sh, n, s, i)]);
                if (alg == 2) t = log_add_exp(v - mx, t);
                else t = t + p_exp(alg == 0 ? v : v - mx);
            }
        l[lid] = t;
        __syncthreads();
        for (int k = G >> 1; k > 0; k >>= 1) {
            if (bl < k) l[lid] = alg == 2 ? log_add_exp(l[lid], l[lid + k]) : l[lid] + l[lid + k];
            __syncthreads();
        }
        const P sum = l[lid - bl];
        __syncthreads();
        if (!live) continue;
        for (int i = bl; i < sh.vs; i += G) {
            P v = to_p(x[sm_at(xa, sh, n, s, i)]);
            if (alg != 0) v = v - mx;
            if (alg != 2) v = p_exp(v);
            v = alg == 2 ? v - sum : ocl_div(v, sum);
            T* o = y + sm_at(ya, sh, n, s, i);
            if (use_alpha) v = v * p_of<P>(alpha);
            if (use_beta) v = p_fma(to_p(*o), p_of<P>(beta), v);
            *o = from_p<T>(v);
        }
    }
}
SM_INSTANTIATE(softmax_fwd,
            (const T* x, T* y, SmShape sh, SmAddr xa, SmAddr ya, int G, int alg, int use_alpha, int use_beta,
             float alpha, float beta),
            (x, y, sh, xa, ya, G, alg, use_alpha, use_beta, alpha, beta))

// The backward kernel, its dot product in _FLOAT_ACCUM (float for log-softmax of half, else the data's type).
template <class T, class A>
__device__ void softmax_bwd_body(const T* y, const T* dy, T* dx, SmShape sh, SmAddr ya, SmAddr dya, SmAddr dxa,
                                 int G, int log, int use_alpha, int use_beta, float alpha, float beta) {
    typedef typename Prec<T>::type P;
    __shared__ A l[256];
    const int lid = threadIdx.x, bl = lid % G, rows = 256 / G;
    for (long base = (long)blockIdx.x * rows; base < sh.grid; base += (long)gridDim.x * rows) {
        const long row = base + lid / G;
        const bool live = row < sh.grid;
        const int n = live ? (int)(row / sh.spatial) : 0, s = live ? (int)(row % sh.spatial) : 0;
        A dot = (A)p_of<P>(0.f);
        if (live)
            for (int i = bl; i < sh.vs; i += G) {
                P g = to_p(dy[sm_at(dya, sh, n, s, i)]);
                if (log) dot = dot + (A)g;
                else dot = p_fma((A)to_p(y[sm_at(ya, sh, n, s, i)]), (A)g, dot);
            }
        l[lid] = dot;
        __syncthreads();
        for (int k = G >> 1; k > 0; k >>= 1) {
            if (bl < k) l[lid] = l[lid] + l[lid + k];
            __syncthreads();
        }
        dot = l[lid - bl];
        __syncthreads();
        if (!live) continue;
        for (int i = bl; i < sh.vs; i += G) {
            P v = to_p(dy[sm_at(dya, sh, n, s, i)]);
            P yv = to_p(y[sm_at(ya, sh, n, s, i)]);
            T* o = dx + sm_at(dxa, sh, n, s, i);
            // `value -= dot * exp(y)` in A, the product fused; `value *= alpha` and `value += dx * beta` in float
            // for half (alpha and beta are floats), fused.
            if (log) v = (P)(p_fma(-dot, p_exp((A)yv), (A)v));
            else v = (v - (P)dot) * yv;
            if (use_alpha) v = p_of<P>((float)v * alpha);
            if (use_beta) v = p_of<P>(fmaf((float)to_p(*o), beta, (float)v));
            *o = from_p<T>(v);
        }
    }
}
template <class T>
__device__ void softmax_bwd_impl(const T* y, const T* dy, T* dx, SmShape sh, SmAddr ya, SmAddr dya, SmAddr dxa,
                                 int G, int log, int use_alpha, int use_beta, float alpha, float beta) {
    softmax_bwd_body<T, typename Prec<T>::type>(y, dy, dx, sh, ya, dya, dxa, G, log, use_alpha, use_beta, alpha, beta);
}
SM_INSTANTIATE(softmax_bwd,
            (const T* y, const T* dy, T* dx, SmShape sh, SmAddr ya, SmAddr dya, SmAddr dxa, int G, int log,
             int use_alpha, int use_beta, float alpha, float beta),
            (y, dy, dx, sh, ya, dya, dxa, G, log, use_alpha, use_beta, alpha, beta))
extern "C" __global__ void softmax_bwd_log_f16(const __half* y, const __half* dy, __half* dx, SmShape sh, SmAddr ya,
                                               SmAddr dya, SmAddr dxa, int G, int log, int use_alpha, int use_beta,
                                               float alpha, float beta) {
    softmax_bwd_body<__half, float>(y, dy, dx, sh, ya, dya, dxa, G, log, use_alpha, use_beta, alpha, beta);
}

// MIOpenSoftmaxAttn.cpp's SoftMaxWarp / SoftMaxBlock / SoftMaxCommon (float, packed rows of `len`, one block of
// `threads` per row): each thread's elements lid, lid + threads, ... folded as `op(element, accumulated)`, then
// wave64's butterfly over the block, whose sums are those of a pairwise tree; `1 / sum` then a product.
extern "C" __global__ void softmax_attn(const float* x, float* y, unsigned len, unsigned long long rows) {
    __shared__ float l[256];
    const unsigned lid = threadIdx.x, T = blockDim.x;
    for (unsigned long long r = blockIdx.x; r < rows; r += gridDim.x) {
        const float* line = x + r * len;
        float m = lid < len ? line[lid] : -3.402823466e+38f;
        for (unsigned i = lid + T; i < len; i += T) m = fmaxf(line[i], m);
        l[lid] = m;
        __syncthreads();
        for (unsigned k = 1; k < T; k <<= 1) {
            if (lid % (2 * k) == 0) l[lid] = fmaxf(l[lid + k], l[lid]);
            __syncthreads();
        }
        const float mx = l[0];
        __syncthreads();
        float s = lid < len ? zlocm_amd::expf(line[lid] - mx) : 0.f;
        for (unsigned i = lid + T; i < len; i += T) s = zlocm_amd::expf(line[i] - mx) + s;
        l[lid] = s;
        __syncthreads();
        for (unsigned k = 1; k < T; k <<= 1) {
            if (lid % (2 * k) == 0) l[lid] = l[lid + k] + l[lid];
            __syncthreads();
        }
        const float rs = 1.0f / l[0];
        __syncthreads();
        for (unsigned i = lid; i < len; i += T) y[r * len + i] = zlocm_amd::expf(line[i] - mx) * rs;
    }
}
