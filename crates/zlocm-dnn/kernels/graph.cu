// The operations of MIOpen backend graphs as zlocm runs them one by one when cuDNN has no engine for a graph:
// pointwise, reduction, matrix multiplication, random numbers and reshaping copies. Each tensor is an `Arg` of
// runtime data type (MIOpen's `miopenDataType_t`, AMD's FNUZ 8-bit floats included); arithmetic is in the
// instance's compute type C, float (`_f`) or double (`_d`).
#include "common.cuh"

// A tensor of an operation: its shape, its memory and its MIOpen data type.
struct Arg {
    Tensor t;
    void* p;
    int32_t dtype;
    int32_t pad;
};

enum { DT_HALF = 0, DT_FLOAT = 1, DT_INT32 = 2, DT_INT8 = 3, DT_BF16 = 5, DT_DOUBLE = 6, DT_F8 = 7, DT_BF8 = 8, DT_INT64 = 9 };

// An FNUZ 8-bit float (no infinities, no negative zero, 0x80 is NaN) of `mbits` mantissa bits and exponent bias
// `bias`, as a float.
__device__ float fnuz_to_f(uint8_t v, int mbits, int bias) {
    if (v == 0x80) return __int_as_float(0x7fc00000);
    int e = (v >> mbits) & ((1 << (7 - mbits)) - 1);
    int m = v & ((1 << mbits) - 1);
    float r = e == 0 ? ldexpf((float)m, 1 - bias - mbits) : ldexpf((float)(m | (1 << mbits)), e - bias - mbits);
    return (v & 0x80) ? -r : r;
}

// `x` as an FNUZ 8-bit float, rounded to nearest even, saturated to the largest finite value.
__device__ uint8_t f_to_fnuz(float x, int mbits, int bias) {
    if (isnan(x)) return 0x80;
    uint8_t s = signbit(x) ? 0x80 : 0;
    float a = fabsf(x);
    float maxv = ldexpf((float)((2 << mbits) - 1), (1 << (7 - mbits)) - 1 - bias - mbits);
    if (a >= maxv) return s | 0x7f;
    int e;
    frexpf(a, &e);
    int be = e - 1 + bias;
    float q = be < 1 ? ldexpf(1.f, 1 - bias - mbits) : ldexpf(1.f, e - 1 - mbits);
    float r = rintf(a / q) * q;
    if (r == 0.f) return 0;
    if (r >= maxv) return s | 0x7f;
    frexpf(r, &e);
    be = e - 1 + bias;
    uint8_t bits;
    if (be < 1) {
        bits = (uint8_t)(r / ldexpf(1.f, 1 - bias - mbits));
    } else {
        int m = (int)(r / ldexpf(1.f, e - 1 - mbits)) - (1 << mbits);
        bits = (uint8_t)((be << mbits) | m);
    }
    return s | bits;
}

template <class C> __device__ C load(const Arg& a, int64_t off) {
    switch (a.dtype) {
    case DT_HALF: return (C)__half2float(((const __half*)a.p)[off]);
    case DT_FLOAT: return (C)((const float*)a.p)[off];
    case DT_INT32: return (C)((const int32_t*)a.p)[off];
    case DT_INT8: return (C)((const int8_t*)a.p)[off];
    case DT_BF16: return (C)__bfloat162float(((const __nv_bfloat16*)a.p)[off]);
    case DT_DOUBLE: return (C)((const double*)a.p)[off];
    case DT_F8: return (C)fnuz_to_f(((const uint8_t*)a.p)[off], 3, 8);
    case DT_BF8: return (C)fnuz_to_f(((const uint8_t*)a.p)[off], 2, 16);
    case DT_INT64: return (C)((const int64_t*)a.p)[off];
    }
    return (C)0;
}

template <class C> __device__ void store(const Arg& a, int64_t off, C v) {
    switch (a.dtype) {
    case DT_HALF: ((__half*)a.p)[off] = __float2half((float)v); break;
    case DT_FLOAT: ((float*)a.p)[off] = (float)v; break;
    case DT_INT32: ((int32_t*)a.p)[off] = (int32_t)llrint((double)v); break;
    case DT_INT8: ((int8_t*)a.p)[off] = (int8_t)max(-128ll, min(127ll, llrint((double)v))); break;
    case DT_BF16: ((__nv_bfloat16*)a.p)[off] = __float2bfloat16((float)v); break;
    case DT_DOUBLE: ((double*)a.p)[off] = (double)v; break;
    case DT_F8: ((uint8_t*)a.p)[off] = f_to_fnuz((float)v, 3, 8); break;
    case DT_BF8: ((uint8_t*)a.p)[off] = f_to_fnuz((float)v, 2, 16); break;
    case DT_INT64: ((int64_t*)a.p)[off] = llrint((double)v); break;
    }
}

// The value of a one-element integer tensor (a seed or offset), its bits kept for 32- and 64-bit integers.
__device__ uint64_t load_u64(const Arg& a) {
    if (a.dtype == DT_INT64) return *(const uint64_t*)a.p;
    if (a.dtype == DT_INT32) return (uint64_t)(int64_t)*(const int32_t*)a.p;
    return (uint64_t)(int64_t)load<double>(a, 0);
}

// Parameters of a pointwise operation; `mode` is MIOpen's `miopenPointwiseMode_t`.
struct PwParams {
    double lower, upper, slope, elu_alpha, softplus_beta, swish_beta, alpha1, alpha2;
    int32_t mode;
    int32_t pad;
};

template <class C> __device__ C sigmoid(C v) { return (C)1 / ((C)1 + exp(-v)); }

template <class C> __device__ C gelu_tanh_inner(C v) {
    return (C)0.7978845608028654 * (v + (C)0.044715 * v * v * v);
}

template <class C> __device__ C pw_op(const PwParams& p, C x, C b, C t) {
    const C pi = (C)3.141592653589793;
    switch (p.mode) {
    case 0: return x + b;                                   // ADD
    case 1: return x + b * b;                               // ADD_SQUARE
    case 2: return x / b;                                   // DIV
    case 3: return x > b ? x : b;                           // MAX
    case 4: return x < b ? x : b;                           // MIN
    case 5: return fmod(x, b);                              // MOD
    case 6: return x * b;                                   // MUL
    case 7: return pow(x, b);                               // POW
    case 8: return x - b;                                   // SUB
    case 9: return fabs(x);                                 // ABS
    case 10: return ceil(x);                                // CEIL
    case 11: return cos(x);                                 // COS
    case 12: return exp(x);                                 // EXP
    case 13: return floor(x);                               // FLOOR
    case 14: return log(x);                                 // LOG
    case 15: return -x;                                     // NEG
    case 16: return (C)1 / sqrt(x);                         // RSQRT
    case 17: return sin(x);                                 // SIN
    case 18: return sqrt(x);                                // SQRT
    case 19: return tan(x);                                 // TAN
    case 20: return erf(x);                                 // ERF
    case 21: return x;                                      // IDENTITY
    case 22: {                                              // RELU_FWD
        C lo = (C)p.lower, hi = (C)p.upper;
        C v = x > lo ? x : lo + (C)p.slope * (x - lo);
        return v < hi ? v : hi;
    }
    case 23: return tanh(x);                                // TANH_FWD
    case 24: return sigmoid(x);                             // SIGMOID_FWD
    case 25: return x > 0 ? x : (C)p.elu_alpha * (exp(x) - (C)1);  // ELU_FWD
    case 26: return (C)0.5 * x * ((C)1 + erf(x / sqrt((C)2)));     // GELU_FWD
    case 27: {                                              // SOFTPLUS_FWD
        C beta = (C)p.softplus_beta;
        return log1p(exp(beta * x)) / beta;
    }
    case 28: return x * sigmoid((C)p.swish_beta * x);       // SWISH_FWD
    case 29: return (C)0.5 * x * ((C)1 + tanh(gelu_tanh_inner(x)));  // GELU_APPROX_TANH_FWD
    // Backward: x is the forward input, b the incoming gradient.
    case 30: {                                              // RELU_BWD
        C lo = (C)p.lower, hi = (C)p.upper;
        return x > lo ? (x < hi ? b : (C)0) : (C)p.slope * b;
    }
    case 31: { C th = tanh(x); return b * ((C)1 - th * th); }        // TANH_BWD
    case 32: { C s = sigmoid(x); return b * s * ((C)1 - s); }        // SIGMOID_BWD
    case 33: return x > 0 ? b : b * (C)p.elu_alpha * exp(x);        // ELU_BWD
    case 34: {                                                       // GELU_BWD
        C cdf = (C)0.5 * ((C)1 + erf(x / sqrt((C)2)));
        C pdf = exp((C)-0.5 * x * x) / sqrt((C)2 * pi);
        return b * (cdf + x * pdf);
    }
    case 35: return b * sigmoid((C)p.softplus_beta * x);            // SOFTPLUS_BWD
    case 36: {                                                       // SWISH_BWD
        C beta = (C)p.swish_beta;
        C s = sigmoid(beta * x);
        return b * (s + beta * x * s * ((C)1 - s));
    }
    case 37: {                                                       // GELU_APPROX_TANH_BWD
        C u = gelu_tanh_inner(x);
        C th = tanh(u);
        C du = (C)0.7978845608028654 * ((C)1 + (C)3 * (C)0.044715 * x * x);
        return b * ((C)0.5 * ((C)1 + th) + (C)0.5 * x * ((C)1 - th * th) * du);
    }
    case 38: return x == b ? (C)1 : (C)0;                   // CMP_EQ
    case 39: return x != b ? (C)1 : (C)0;                   // CMP_NEQ
    case 40: return x > b ? (C)1 : (C)0;                    // CMP_GT
    case 41: return x >= b ? (C)1 : (C)0;                   // CMP_GE
    case 42: return x < b ? (C)1 : (C)0;                    // CMP_LT
    case 43: return x <= b ? (C)1 : (C)0;                   // CMP_LE
    case 44: return (x != 0 && b != 0) ? (C)1 : (C)0;       // LOGICAL_AND
    case 45: return (x != 0 || b != 0) ? (C)1 : (C)0;       // LOGICAL_OR
    case 46: return x == 0 ? (C)1 : (C)0;                   // LOGICAL_NOT
    case 48: return t != 0 ? x : b;                         // BINARY_SELECT
    case 49: return (C)1 / x;                               // RECIPROCAL
    }
    return (C)0;
}

// y = op(alpha1 * x, alpha2 * b, t), the inputs' shapes broadcast to y's (stride 0 where broadcast).
template <class C> __device__ void pointwise_impl(Arg y, Arg x, Arg b, Arg t, PwParams p) {
    GRID_LOOP(i, y.t.numel()) {
        C xv = (C)p.alpha1 * load<C>(x, x.t.offset(i));
        C bv = b.p ? (C)p.alpha2 * load<C>(b, b.t.offset(i)) : (C)0;
        C tv = t.p ? load<C>(t, t.t.offset(i)) : (C)0;
        store<C>(y, y.t.offset(i), pw_op<C>(p, xv, bv, tv));
    }
}

// y[i] = reduction over the elements of x that i's position stands for: `xb` gives x's offset of each y element
// (y's lengths, x's strides, 0 where reduced or broadcast), `xr` the reduced dimensions (their lengths, x's strides).
// `op` is MIOpen's `miopenReduceTensorOp_t`.
template <class C> __device__ void reduce_impl(Arg y, Arg x, Tensor xb, Tensor xr, int op) {
    int64_t n = xr.numel();
    GRID_LOOP(i, y.t.numel()) {
        int64_t base = xb.offset(i);
        C acc;
        switch (op) {
        case 1: acc = (C)1; break;
        case 2: acc = (C)INFINITY; break;
        case 3: acc = (C)-INFINITY; break;
        default: acc = (C)0;
        }
        for (int64_t r = 0; r < n; ++r) {
            C v = load<C>(x, base + xr.offset(r));
            switch (op) {
            case 0: case 5: acc += v; break;
            case 1: acc *= v; break;
            case 2: acc = v < acc ? v : acc; break;
            case 3: acc = v > acc ? v : acc; break;
            case 4: acc = fabs(v) > acc ? fabs(v) : acc; break;
            case 6: acc += fabs(v); break;
            case 7: acc += v * v; break;
            }
        }
        if (op == 5) acc /= (C)n;
        if (op == 7) acc = sqrt(acc);
        store<C>(y, y.t.offset(i), acc);
    }
}

// c[batch, m, n] = sum over k of a[batch, m, k] * b[batch, k, n]: `batch` holds the batch lengths with c's strides,
// `ab` and `bb` the same lengths with a's and b's (0 where broadcast); the matrices' row and column strides follow.
template <class C>
__device__ void matmul_impl(Arg c, Arg a, Arg b, Tensor batch, Tensor ab, Tensor bb, int64_t m_len, int64_t n_len,
                            int64_t k_len, int64_t a_m, int64_t a_k, int64_t b_k, int64_t b_n, int64_t c_m,
                            int64_t c_n) {
    int64_t total = batch.numel() * m_len * n_len;
    GRID_LOOP(i, total) {
        int64_t n = i % n_len;
        int64_t m = (i / n_len) % m_len;
        int64_t bi = i / (n_len * m_len);
        int64_t ao = ab.offset(bi) + m * a_m, bo = bb.offset(bi) + n * b_n;
        C acc = 0;
        for (int64_t k = 0; k < k_len; ++k) acc += load<C>(a, ao + k * a_k) * load<C>(b, bo + k * b_k);
        store<C>(c, batch.offset(bi) + m * c_m + n * c_n, acc);
    }
}

__device__ __forceinline__ uint32_t mulhilo(uint32_t a, uint32_t b, uint32_t* hi) {
    uint64_t p = (uint64_t)a * b;
    *hi = (uint32_t)(p >> 32);
    return (uint32_t)p;
}

// Philox4x32-10 of the counter (c0..c3) under the key (k0, k1).
__device__ uint4 philox(uint32_t c0, uint32_t c1, uint32_t c2, uint32_t c3, uint32_t k0, uint32_t k1) {
    for (int r = 0; r < 10; ++r) {
        uint32_t hi0, hi1;
        uint32_t lo0 = mulhilo(0xD2511F53u, c0, &hi0);
        uint32_t lo1 = mulhilo(0xCD9E8D57u, c2, &hi1);
        uint32_t n0 = hi1 ^ c1 ^ k0, n1 = lo1, n2 = hi0 ^ c3 ^ k1, n3 = lo0;
        c0 = n0; c1 = n1; c2 = n2; c3 = n3;
        k0 += 0x9E3779B9u;
        k1 += 0xBB67AE85u;
    }
    return make_uint4(c0, c1, c2, c3);
}

// y's elements, in row-major order, drawn from `dist` (MIOpen's `miopenRngDistribution_t`: Bernoulli of
// probability p0 for 1, uniform on [p0, p1), normal of mean p0 and deviation p1) by Philox under the seed (the
// tensor `seed` when it has memory, else `seed_value`) at the counter (element, offset).
template <class C> __device__ void rng_impl(Arg y, Arg seed, int64_t seed_value, Arg offset, int dist, double p0, double p1) {
    uint64_t key = seed.p ? load_u64(seed) : (uint64_t)seed_value;
    uint64_t off = load_u64(offset);
    GRID_LOOP(i, y.t.numel()) {
        uint4 r = philox((uint32_t)i, (uint32_t)((uint64_t)i >> 32), (uint32_t)off, (uint32_t)(off >> 32),
                         (uint32_t)key, (uint32_t)(key >> 32));
        double u1 = ((double)r.x + 1.0) * 2.3283064365386963e-10;  // (0, 1]
        double u2 = ((double)r.y + 0.5) * 2.3283064365386963e-10;
        double v;
        if (dist == 0) v = u1 <= p0 ? 1.0 : 0.0;
        else if (dist == 1) v = p0 + (u1 - 2.3283064365386963e-10) * (p1 - p0);
        else v = p0 + p1 * sqrt(-2.0 * log(u1)) * cos(6.283185307179586 * u2);
        store<C>(y, y.t.offset(i), (C)v);
    }
}

// y[i] = x[i], each indexed in row-major order of its own lengths.
template <class C> __device__ void copy_impl(Arg y, Arg x) {
    GRID_LOOP(i, y.t.numel()) store<C>(y, y.t.offset(i), load<C>(x, x.t.offset(i)));
}

#define GRAPH_INSTANCES(NAME, PARAMS, ARGS)                                                                            \
    extern "C" __global__ void NAME##_f PARAMS { NAME##_impl<float> ARGS; }                                           \
    extern "C" __global__ void NAME##_d PARAMS { NAME##_impl<double> ARGS; }

GRAPH_INSTANCES(pointwise, (Arg y, Arg x, Arg b, Arg t, PwParams p), (y, x, b, t, p))
GRAPH_INSTANCES(reduce, (Arg y, Arg x, Tensor xb, Tensor xr, int op), (y, x, xb, xr, op))
GRAPH_INSTANCES(matmul,
                (Arg c, Arg a, Arg b, Tensor batch, Tensor ab, Tensor bb, int64_t m_len, int64_t n_len, int64_t k_len,
                 int64_t a_m, int64_t a_k, int64_t b_k, int64_t b_n, int64_t c_m, int64_t c_n),
                (c, a, b, batch, ab, bb, m_len, n_len, k_len, a_m, a_k, b_k, b_n, c_m, c_n))
GRAPH_INSTANCES(rng, (Arg y, Arg seed, int64_t seed_value, Arg offset, int dist, double p0, double p1),
                (y, seed, seed_value, offset, dist, p0, p1))
GRAPH_INSTANCES(copy, (Arg y, Arg x), (y, x))
