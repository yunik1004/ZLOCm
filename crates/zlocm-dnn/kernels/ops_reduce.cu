// MIOpen 7.2.4's tensor reduction (projects/miopen/src/reducetensor.cpp over the legacy composable kernel's
// gridwise_generic_2d_reduction_{direct_threadwise,direct_warpwise,blockwise,multiblock}.hpp and
// reduction_functions_{threadwise,warpwise,blockwise}.hpp) in its order and types: A seen as (invariant, to-reduce)
// with both groups of dimensions merged in order, elements converted to the compute type C (float, half, double,
// int8 or int32),
// out-of-range elements the operation's identity as the source type, a thread's sequential fold, a 64-lane
// wavefront's or a 256-thread block's tree, the multiblock partials stored in the source type, then
// `C = dst(alpha * pos(acc)) + beta * C` in the destination type with the product fused. 8- and 32-bit integers
// compute as the kernels' C++ does: wrapping, with integer limits as identities.
#include <cuda_fp16.h>
#include <float.h>
#include <stdint.h>

// Data type codes.
#define RT_F32 0
#define RT_F16 1
#define RT_F64 2
#define RT_I8 3
#define RT_I32 4

// miopenReduceTensorOp_t.
#define R_ADD 0
#define R_MUL 1
#define R_MIN 2
#define R_MAX 3
#define R_AMAX 4
#define R_AVG 5
#define R_NORM1 6
#define R_NORM2 7

// The methods (reducetensor.cpp:45-51): a thread, a 64-lane wavefront or a block per output, or a group of blocks
// per output whose partials a second call reduces.
#define M_THREAD 1
#define M_WARP 2
#define M_BLOCK 3
#define M_MULTI 4

struct Red {
    int64_t lens[6];     // invariant dimensions, then to-reduce dimensions
    int64_t strides[6];  // A's strides of the same
    int64_t ostrides[6]; // C's strides of the invariant dimensions
    int ninv, nred;
    int64_t inv, len; // invariant length; to-reduce length of this call's source
    int src, dst;     // type codes of A (and the partials) and C
    int op, nan, idx; // operation, NaN propagation, indices wanted
    int first, last;  // the call reads A (pre-operation) / writes C (post-operation, alpha, beta)
    int from_ws;      // the source is the partials, packed (inv, len), with their indices
    int orig;         // the original to-reduce length (the average's divider)
    int method;
    int groups;    // blocks per output of the multiblock call
    int64_t rspb;  // elements per block of the multiblock call
    float alpha, beta;
};

__device__ __forceinline__ float to_f(float v) { return v; }
__device__ __forceinline__ float to_f(__half v) { return __half2float(v); }
__device__ __forceinline__ float to_f(double v) { return (float)v; }
__device__ __forceinline__ float to_f(int8_t v) { return (float)v; }
__device__ __forceinline__ float to_f(int32_t v) { return (float)v; }
__device__ __forceinline__ __half to_h(float v) { return __float2half_rn(v); }
__device__ __forceinline__ __half to_h(__half v) { return v; }
__device__ __forceinline__ __half to_h(double v) { return __double2half(v); }
// An integer through float (exact below 2^24, beyond half's range above).
__device__ __forceinline__ __half to_h(int8_t v) { return __float2half_rn((float)v); }
__device__ __forceinline__ __half to_h(int32_t v) { return __float2half_rn((float)v); }
__device__ __forceinline__ double to_d(float v) { return v; }
__device__ __forceinline__ double to_d(__half v) { return (double)__half2float(v); }
__device__ __forceinline__ double to_d(double v) { return v; }
__device__ __forceinline__ double to_d(int8_t v) { return v; }
__device__ __forceinline__ double to_d(int32_t v) { return v; }
// Floating point to integers as gfx950 converts (v_cvt_i32_f32, v_cvt_i32_f64: toward zero, saturating, NaN 0;
// v_cvt_i16_f16 from half), narrower integers keeping the low bits.
__device__ __forceinline__ int32_t to_i32(float v) { return (int32_t)v; }
__device__ __forceinline__ int32_t to_i32(double v) { return (int32_t)v; }
__device__ __forceinline__ int32_t to_i32(__half v) { return (int32_t)__half2float(v); }
__device__ __forceinline__ int32_t to_i32(int8_t v) { return v; }
__device__ __forceinline__ int32_t to_i32(int32_t v) { return v; }
__device__ __forceinline__ int8_t to_i8(float v) { return (int8_t)(int32_t)v; }
__device__ __forceinline__ int8_t to_i8(double v) { return (int8_t)(int32_t)v; }
__device__ __forceinline__ int8_t to_i8(__half v) {
    return (int8_t)(int16_t)max(-32768, min(32767, (int32_t)__half2float(v)));
}
__device__ __forceinline__ int8_t to_i8(int8_t v) { return v; }
__device__ __forceinline__ int8_t to_i8(int32_t v) { return (int8_t)v; }

template <class C> struct Cv;
template <> struct Cv<float> {
    template <class X> __device__ static float of(X v) { return to_f(v); }
};
template <> struct Cv<__half> {
    template <class X> __device__ static __half of(X v) { return to_h(v); }
};
template <> struct Cv<double> {
    template <class X> __device__ static double of(X v) { return to_d(v); }
};
template <> struct Cv<int8_t> {
    template <class X> __device__ static int8_t of(X v) { return to_i8(v); }
};
template <> struct Cv<int32_t> {
    template <class X> __device__ static int32_t of(X v) { return to_i32(v); }
};
template <class C, class X> __device__ __forceinline__ C cv(X v) { return Cv<C>::of(v); }

__device__ __forceinline__ float c_add(float a, float b) { return __fadd_rn(a, b); }
__device__ __forceinline__ double c_add(double a, double b) { return __dadd_rn(a, b); }
__device__ __forceinline__ __half c_add(__half a, __half b) { return __hadd_rn(a, b); }
__device__ __forceinline__ int8_t c_add(int8_t a, int8_t b) { return (int8_t)(a + b); }
__device__ __forceinline__ int32_t c_add(int32_t a, int32_t b) { return (int32_t)((uint32_t)a + (uint32_t)b); }
__device__ __forceinline__ int8_t c_mul(int8_t a, int8_t b) { return (int8_t)(a * b); }
__device__ __forceinline__ int32_t c_mul(int32_t a, int32_t b) { return (int32_t)((uint32_t)a * (uint32_t)b); }
__device__ __forceinline__ float c_mul(float a, float b) { return __fmul_rn(a, b); }
__device__ __forceinline__ double c_mul(double a, double b) { return __dmul_rn(a, b); }
__device__ __forceinline__ __half c_mul(__half a, __half b) { return __hmul_rn(a, b); }
__device__ __forceinline__ float c_fma(float a, float b, float c) { return fmaf(a, b, c); }
__device__ __forceinline__ double c_fma(double a, double b, double c) { return fma(a, b, c); }
__device__ __forceinline__ __half c_fma(__half a, __half b, __half c) { return __hfma(a, b, c); }
__device__ __forceinline__ int8_t c_fma(int8_t a, int8_t b, int8_t c) { return c_add(c_mul(a, b), c); }
__device__ __forceinline__ int32_t c_fma(int32_t a, int32_t b, int32_t c) { return c_add(c_mul(a, b), c); }
__device__ __forceinline__ bool c_lt(int8_t a, int8_t b) { return a < b; }
__device__ __forceinline__ bool c_lt(int32_t a, int32_t b) { return a < b; }
__device__ __forceinline__ bool c_nan(int8_t) { return false; }
__device__ __forceinline__ bool c_nan(int32_t) { return false; }
__device__ __forceinline__ int8_t c_abs(int8_t a) { return (int8_t)abs((int)a); }
__device__ __forceinline__ int32_t c_abs(int32_t a) { return a < 0 ? (int32_t)(0u - (uint32_t)a) : a; }
// sqrtf of the integer, the float result converted back.
__device__ __forceinline__ int8_t c_sqrt(int8_t a) { return to_i8(sqrtf((float)a)); }
__device__ __forceinline__ int32_t c_sqrt(int32_t a) { return to_i32(sqrtf((float)a)); }
__device__ __forceinline__ bool c_lt(float a, float b) { return a < b; }
__device__ __forceinline__ bool c_lt(double a, double b) { return a < b; }
__device__ __forceinline__ bool c_lt(__half a, __half b) { return __hlt(a, b); }
__device__ __forceinline__ bool c_nan(float a) { return isnan(a); }
__device__ __forceinline__ bool c_nan(double a) { return isnan(a); }
__device__ __forceinline__ bool c_nan(__half a) { return __hisnan(a); }
__device__ __forceinline__ float c_abs(float a) { return fabsf(a); }
__device__ __forceinline__ double c_abs(double a) { return fabs(a); }
__device__ __forceinline__ __half c_abs(__half a) { return __habs(a); }
// unary_sqrt: sqrtf (a double goes through float), hsqrt.
__device__ __forceinline__ float c_sqrt(float a) { return sqrtf(a); }
__device__ __forceinline__ double c_sqrt(double a) { return (double)sqrtf((float)a); }
__device__ __forceinline__ __half c_sqrt(__half a) { return __float2half_rn(sqrtf(__half2float(a))); }

template <class C> __device__ __forceinline__ C c_lowest();
template <class C> __device__ __forceinline__ C c_max();
template <> __device__ __forceinline__ float c_lowest<float>() { return -FLT_MAX; }
template <> __device__ __forceinline__ float c_max<float>() { return FLT_MAX; }
template <> __device__ __forceinline__ double c_lowest<double>() { return -DBL_MAX; }
template <> __device__ __forceinline__ double c_max<double>() { return DBL_MAX; }
template <> __device__ __forceinline__ __half c_lowest<__half>() { return __ushort_as_half(0xFBFF); }
template <> __device__ __forceinline__ __half c_max<__half>() { return __ushort_as_half(0x7BFF); }
template <> __device__ __forceinline__ int8_t c_lowest<int8_t>() { return -128; }
template <> __device__ __forceinline__ int8_t c_max<int8_t>() { return 127; }
template <> __device__ __forceinline__ int32_t c_lowest<int32_t>() { return INT32_MIN; }
template <> __device__ __forceinline__ int32_t c_max<int32_t>() { return INT32_MAX; }

// GetReductionZeroVal of the operation's binary operator.
template <class C> __device__ C zero_of(int op) {
    switch (op) {
    case R_MUL: return cv<C>(1.0f);
    case R_MIN: return c_max<C>();
    case R_MAX: return c_lowest<C>();
    default: return cv<C>(0.0f);
    }
}

// binop_with_nan_check: a NaN replaces the accumulator when propagated; Max and AMax take a strictly greater value,
// Min a strictly smaller one, with its index.
template <class C> __device__ __forceinline__ void binop(const Red& r, C& acc, C v) {
    if (r.nan && c_nan(v)) {
        acc = v;
        return;
    }
    switch (r.op) {
    case R_MUL: acc = c_mul(acc, v); break;
    case R_MIN:
        if (c_lt(v, acc)) acc = v;
        break;
    case R_MAX:
    case R_AMAX:
        if (c_lt(acc, v)) acc = v;
        break;
    default: acc = c_add(acc, v);
    }
}

template <class C> __device__ __forceinline__ void binop_i(const Red& r, C& acc, C v, int& ai, int vi) {
    if (r.nan && c_nan(v)) {
        acc = v;
        ai = vi;
        return;
    }
    bool changed = r.op == R_MIN ? c_lt(v, acc) : c_lt(acc, v);
    if (changed) {
        acc = v;
        ai = vi;
    }
}

template <class C> __device__ __forceinline__ C load_as(int t, const void* p, int64_t o) {
    switch (t) {
    case RT_F16: return cv<C>(((const __half*)p)[o]);
    case RT_F64: return cv<C>(((const double*)p)[o]);
    case RT_I8: return cv<C>(((const int8_t*)p)[o]);
    case RT_I32: return cv<C>(((const int32_t*)p)[o]);
    default: return cv<C>(((const float*)p)[o]);
    }
}

// `v` through type `t` and back: an out-of-range element (the identity as the source type).
template <class C> __device__ __forceinline__ C through(int t, C v) {
    switch (t) {
    case RT_F16: return cv<C>(cv<__half>(v));
    case RT_F64: return cv<C>(cv<double>(v));
    case RT_I8: return cv<C>(cv<int8_t>(v));
    case RT_I32: return cv<C>(cv<int32_t>(v));
    default: return cv<C>(cv<float>(v));
    }
}

template <class C> __device__ __forceinline__ void store_as(int t, void* p, int64_t o, C v) {
    switch (t) {
    case RT_F16: ((__half*)p)[o] = cv<__half>(v); break;
    case RT_F64: ((double*)p)[o] = cv<double>(v); break;
    case RT_I8: ((int8_t*)p)[o] = cv<int8_t>(v); break;
    case RT_I32: ((int32_t*)p)[o] = cv<int32_t>(v); break;
    default: ((float*)p)[o] = cv<float>(v);
    }
}

// Element (i, k) of the call's source, converted to C, the pre-operation of the first call applied (absolute value
// for NORM1 and AMAX, the square for NORM2).
template <class C> __device__ C value(const Red& r, const void* src, int64_t i, int64_t k, C pad, bool pre = true) {
    C v;
    if (i >= r.inv || k >= r.len) {
        v = pad;
    } else if (r.from_ws) {
        v = load_as<C>(r.src, src, i * r.len + k);
    } else {
        int64_t o = 0;
        for (int d = r.ninv - 1; d >= 0; --d) {
            o += (i % r.lens[d]) * r.strides[d];
            i /= r.lens[d];
        }
        for (int d = r.ninv + r.nred - 1; d >= r.ninv; --d) {
            o += (k % r.lens[d]) * r.strides[d];
            k /= r.lens[d];
        }
        v = load_as<C>(r.src, src, o);
    }
    if (!r.first || !pre) return v;
    switch (r.op) {
    case R_NORM1:
    case R_AMAX: return c_abs(v);
    case R_NORM2: return c_mul(v, v);
    default: return v;
    }
}

__device__ __forceinline__ int index_of(const Red& r, const int* src_idx, int64_t i, int64_t k) {
    if (!r.from_ws) return (int)k;
    return (i < r.inv && k < r.len) ? src_idx[i * r.len + k] : 0;
}

// A thread's fold of element (i, k) into `acc`. The first call's square fuses into the sum where the elements stay
// in registers (the thread-wise kernel, -ffp-contract=fast): `acc = fma(e, e, acc)`, NaN propagation choosing the
// rounded square when it is NaN (binop_with_nan_check's select of the two, gfx950's v_fmac_f32 / v_fma_f16 /
// v_fmac_f64 then v_cndmask).
template <class C>
__device__ __forceinline__ void fold(const Red& r, const void* src, const int* src_idx, int64_t i, int64_t k, C pad,
                                     C& acc, int& ai) {
    if (r.idx) {
        binop_i(r, acc, value(r, src, i, k, pad), ai, index_of(r, src_idx, i, k));
    } else if (r.first && r.op == R_NORM2) {
        const C e = value(r, src, i, k, pad, false);
        const C x = c_mul(e, e);
        acc = r.nan && c_nan(x) ? x : c_fma(e, e, acc);
    } else {
        binop(r, acc, value(r, src, i, k, pad));
    }
}

template <class C>
__device__ void reduce_impl(Red r, const void* src, const int* src_idx, void* dst, int* idx_out, void* wsv, int* wsi) {
    __shared__ C buf[512];
    __shared__ int ib[512];
    const int tid = threadIdx.x;
    const C zero = zero_of<C>(r.op);
    const C pad = through<C>(r.src, zero);
    C acc = zero;
    int ai = 0;
    int64_t out = 0;
    bool lead = true;
    if (r.method == M_THREAD) {
        out = (int64_t)blockIdx.x * 256 + tid;
        for (int64_t base = 0; base < r.len; base += 8)
            for (int j = 0; j < 8; ++j) fold(r, src, src_idx, out, base + j, pad, acc, ai);
    } else if (r.method == M_WARP) {
        const int group = tid / 64, lane = tid % 64;
        C* wb = buf + group * 64;
        int* wi = ib + group * 64;
        out = (int64_t)blockIdx.x * 4 + group;
        lead = lane == 0;
        for (int64_t base = 0; base < r.len; base += 128) {
            C l = zero;
            int li = 0;
            if (!r.idx && r.first && r.op == R_NORM2) {
                // A lane's two squares: the identity's sum with the first folded away, the first square fused into
                // its sum with the rounded second, which NaN propagation takes when NaN (v_mul then v_fma / v_fmac).
                const C e0 = value(r, src, out, base + lane * 2, pad, false);
                const C e1 = value(r, src, out, base + lane * 2 + 1, pad, false);
                const C x1 = c_mul(e1, e1);
                l = r.nan && c_nan(x1) ? x1 : c_fma(e0, e0, x1);
            } else {
                for (int j = 0; j < 2; ++j) fold(r, src, src_idx, out, base + lane * 2 + j, pad, l, li);
            }
            wb[lane] = l;
            wi[lane] = li;
            __syncthreads();
            if (!r.idx) {
                for (int s = 32; s > 0; s /= 2) {
                    if (lane < s) {
                        C a = wb[lane];
                        binop(r, a, wb[lane + s]);
                        wb[lane] = a;
                    }
                    __syncthreads();
                }
                if (lane == 0) binop(r, acc, wb[0]);
            } else {
                for (int s = 1; s < 64; s *= 2) {
                    if (lane % (2 * s) == 0) {
                        C a = wb[lane];
                        int x = wi[lane];
                        binop_i(r, a, wb[lane + s], x, wi[lane + s]);
                        wb[lane] = a;
                        wi[lane] = x;
                    }
                    __syncthreads();
                }
                if (lane == 0) binop_i(r, acc, wb[0], ai, wi[0]);
            }
            __syncthreads();
        }
    } else {
        int64_t start = 0, blocks;
        if (r.method == M_BLOCK) {
            out = blockIdx.x;
            blocks = (r.len + 255) / 256;
        } else {
            out = blockIdx.x / r.groups;
            start = (int64_t)(blockIdx.x % r.groups) * r.rspb;
            blocks = (r.rspb + 255) / 256;
        }
        lead = tid == 0;
        for (int64_t rb = 0; rb < blocks; rb += 2) {
            const int64_t base = start + rb * 256;
            for (int j = 2 * tid; j < 2 * tid + 2; ++j) {
                buf[j] = value(r, src, out, base + j, pad);
                ib[j] = (int)(base + j);
                if (r.from_ws) ib[j] = index_of(r, src_idx, out, base + j);
            }
            __syncthreads();
            const int nb = rb < blocks - 2 ? 2 : (int)(blocks - rb);
            if (!r.idx) {
                C l = zero;
                for (int q = 0; q < nb; ++q) binop(r, l, buf[q * 256 + tid]);
                buf[tid] = l;
                __syncthreads();
                for (int s = 128; s > 0; s /= 2) {
                    if (tid < s) {
                        C a = buf[tid];
                        binop(r, a, buf[tid + s]);
                        buf[tid] = a;
                    }
                    __syncthreads();
                }
                if (tid == 0) binop(r, acc, buf[0]);
            } else {
                for (int q = 0; q < nb; ++q)
                    for (int s = 1; s < 256; s *= 2) {
                        if (tid % (2 * s) == 0) {
                            C a = buf[q * 256 + tid];
                            int x = ib[q * 256 + tid];
                            binop_i(r, a, buf[q * 256 + tid + s], x, ib[q * 256 + tid + s]);
                            buf[q * 256 + tid] = a;
                            ib[q * 256 + tid] = x;
                        }
                        __syncthreads();
                    }
                if (tid == 0) {
                    C l = zero;
                    int li = 0;
                    for (int q = 0; q < nb; ++q) binop_i(r, l, buf[q * 256], li, ib[q * 256]);
                    binop_i(r, acc, l, ai, li);
                }
            }
            __syncthreads();
        }
        if (r.method == M_MULTI) {
            if (tid == 0) {
                store_as<C>(r.src, wsv, blockIdx.x, acc);
                if (r.idx) wsi[blockIdx.x] = ai;
            }
            return;
        }
    }
    if (!lead || out >= r.inv) return;
    if (r.op == R_AVG) acc = c_mul(acc, cv<C>(1.0f / (float)r.orig));
    if (r.op == R_NORM2) acc = c_sqrt(acc);
    // alpha as the source type, beta as the destination type, compared with 1 and 0 there.
    bool one;
    C alpha;
    switch (r.src) {
    case RT_F16: {
        __half a = __float2half_rn(r.alpha);
        one = __half2float(a) == 1.0f;
        alpha = cv<C>(a);
        break;
    }
    case RT_F64: one = r.alpha == 1.0f, alpha = cv<C>((double)r.alpha); break;
    case RT_I8: {
        int8_t a = to_i8(r.alpha);
        one = a == 1;
        alpha = cv<C>(a);
        break;
    }
    case RT_I32: {
        int32_t a = to_i32(r.alpha);
        one = a == 1;
        alpha = cv<C>(a);
        break;
    }
    default: one = r.alpha == 1.0f, alpha = cv<C>(r.alpha);
    }
    if (!one) acc = c_mul(acc, alpha);
    int64_t o = 0, i = out;
    for (int d = r.ninv - 1; d >= 0; --d) {
        o += (i % r.lens[d]) * r.ostrides[d];
        i /= r.lens[d];
    }
    switch (r.dst) {
    case RT_F16: {
        __half d = cv<__half>(acc), b = __float2half_rn(r.beta);
        if (__half2float(b) != 0.0f) d = __hfma(((__half*)dst)[o], b, d);
        ((__half*)dst)[o] = d;
        break;
    }
    case RT_I8: {
        int8_t d = cv<int8_t>(acc), b = to_i8(r.beta);
        if (b != 0) d = c_fma(((int8_t*)dst)[o], b, d);
        ((int8_t*)dst)[o] = d;
        break;
    }
    case RT_I32: {
        int32_t d = cv<int32_t>(acc), b = to_i32(r.beta);
        if (b != 0) d = c_fma(((int32_t*)dst)[o], b, d);
        ((int32_t*)dst)[o] = d;
        break;
    }
    case RT_F64: {
        double d = cv<double>(acc), b = r.beta;
        if (b != 0.0) d = fma(((double*)dst)[o], b, d);
        ((double*)dst)[o] = d;
        break;
    }
    default: {
        float d = cv<float>(acc), b = r.beta;
        if (b != 0.0f) d = fmaf(((float*)dst)[o], b, d);
        ((float*)dst)[o] = d;
    }
    }
    if (r.idx) idx_out[o] = ai;
}

#define RED_INSTANCE(SUFFIX, TYPE)                                                                                     \
    extern "C" __global__ void __launch_bounds__(256)                                                                  \
        reduce##SUFFIX(Red r, const void* src, const int* src_idx, void* dst, int* idx_out, void* wsv, int* wsi) {     \
        reduce_impl<TYPE>(r, src, src_idx, dst, idx_out, wsv, wsi);                                                    \
    }
RED_INSTANCE(_f32, float)
RED_INSTANCE(_f16, __half)
RED_INSTANCE(_f64, double)
RED_INSTANCE(_i8, int8_t)
RED_INSTANCE(_i32, int32_t)
