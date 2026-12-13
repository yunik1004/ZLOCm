// hipBLASLt's matrix products where cuBLASLt cannot compute what hipBLASLt does: the `_EXT` epilogues (Swish, clamp,
// sigmoid, with bias and aux), the activation arguments, the compute input types of A and B, outer-vector and MX
// (32-element UE8M0 blocks along K) scales of A and B, the per-row alpha vector, the gradient epilogues (DGELU, bias
// gradients), products cuBLASLt has no algorithm for on the GPU, and grouped products whose arguments are in device
// memory (`GroupedGemm::run(deviceUserArgs)`), read here on the device as TensileLite's kernels read them.
//
// D = act(alpha * alphaVec[i] * scaleA * scaleB * sum_k A[i,k] B[k,j] + beta * scaleC * C[i,j] + bias[i]) * scaleD,
// accumulated in 32-bit floats (doubles for doubles, 32-bit integers for 8-bit integers); E (aux) is the value before
// the activation, times scaleE; amaxD the largest |act| before scaleD. With a gradient epilogue the value is
// act'(E[i,j]) * (alpha A B + beta C). The epilogue is hipBLASLt's (clients/common/include/testing_matmul.hpp
// `epilogue_func`), the activations TensileLite's (`ActivationType`, tensilelite/include/Tensile/Activation.hpp,
// numbered as there), the MX scale layout hipBLASLt's (clients/common/src/mxDataGen.cpp: A's scale of row m and
// block k/32 at (k/32) M + m, B's of column n at (k/32) N + n).
//
// Products of 16-bit floats (and 8-bit floats, exact in 16-bit ones) run on tensor cores (mma.sync m16n8k16):
// `gemm_fast_*` for aligned 16-bit data, `gemm_mma_*` (128 x 128 tiles through registers) for the rest; the others
// on `gemm_one`.
#include <cuda_bf16.h>
#include <cuda_fp16.h>
#include <cuda_fp8.h>
#include <stdint.h>

// hipDataType values.
enum {
    R_32F = 0, R_64F = 1, R_16F = 2, R_8I = 3, R_32I = 10, R_16BF = 14, R_8F_E4M3 = 28, R_8F_E5M2 = 29,
    R_6F_E2M3 = 31, R_6F_E3M2 = 32, R_4F_E2M1 = 33
};

// TensileLite's ActivationType.
enum { NONE = 0, ABS = 1, CLIPPEDRELU = 2, GELU = 3, LEAKYRELU = 4, RELU = 5, SIGMOID = 6, TANH = 7, DGELU = 8,
       GELUSCALING = 9, SILU = 10, SWISH = 11, CLAMP = 12 };

template <typename T> __device__ T gelu(T x) {
    const T k0 = T(0.7978845608028654), k1 = T(0.044715);
    return T(0.5) * (x * (T(1) + tanh(k0 * (x * (T(1) + k1 * (x * x))))));
}

// hipBLASLt's `_dgelu`.
template <typename T> __device__ T dgelu(T x) {
    const T k0 = T(0.0535161), k1 = T(0.398942), k2 = T(0.0356774), k3 = T(0.797885);
    T pow3 = x * x * x, x1 = k0 * pow3 + k1 * x, xx = k2 * pow3 + k3 * x;
    T x2 = T(4) / ((exp(-xx) + exp(xx)) * (exp(-xx) + exp(xx)));
    return T(0.5) * tanh(xx) + x1 * x2 + T(0.5);
}

template <typename T> __device__ T activate(T x, int kind, T a, T b) {
    switch (kind) {
    case ABS: return x < T(0) ? -x : x;
    case CLIPPEDRELU: return x > a ? (x < b ? x : b) : T(0);
    case GELU: return gelu(x);
    case LEAKYRELU: return x >= T(0) ? x : x * a;
    case RELU: return x > T(0) ? x : T(0);
    case SIGMOID: return T(1) / (T(1) + exp(-x));
    case TANH: return a * tanh(b * x);
    case DGELU: return dgelu(x);
    case GELUSCALING: return gelu(x) * a;
    case SILU: return x / (T(1) + exp(-x));
    case SWISH: return x / (T(1) + exp(-a * x));
    case CLAMP: return x < a ? a : (x > b ? b : x);
    default: return x;
    }
}

// A float of `width` bits (sign, `ebits` exponent, the rest mantissa, bias 2^(ebits-1) - 1, no infinities).
__device__ float minifloat(uint32_t v, int width, int ebits) {
    int mbits = width - 1 - ebits, bias = (1 << (ebits - 1)) - 1;
    uint32_t s = v >> (width - 1), e = (v >> mbits) & ((1 << ebits) - 1), m = v & ((1 << mbits) - 1);
    float mag = e == 0 ? ldexpf((float)m, 1 - bias - mbits) : ldexpf((float)((1 << mbits) | m), (int)e - bias - mbits);
    return s ? -mag : mag;
}

// The `width`-bit element `i` of packed data, little-endian bits.
__device__ uint32_t packed(const void* p, int64_t i, int width) {
    int64_t bit = i * width;
    const uint8_t* b = (const uint8_t*)p + bit / 8;
    uint32_t w = b[0] | (width + (bit % 8) > 8 ? (uint32_t)b[1] << 8 : 0u);
    return (w >> (bit % 8)) & ((1u << width) - 1);
}

template <typename T> __device__ T load(const void* p, int64_t i, int t) {
    switch (t) {
    case R_64F: return (T)((const double*)p)[i];
    case R_16F: return (T)__half2float(((const __half*)p)[i]);
    case R_16BF: return (T)__bfloat162float(((const __nv_bfloat16*)p)[i]);
    case R_8F_E4M3: return (T) float(((const __nv_fp8_e4m3*)p)[i]);
    case R_8F_E5M2: return (T) float(((const __nv_fp8_e5m2*)p)[i]);
    case R_4F_E2M1: return (T)minifloat(packed(p, i, 4), 4, 2);
    case R_6F_E2M3: return (T)minifloat(packed(p, i, 6), 6, 2);
    case R_6F_E3M2: return (T)minifloat(packed(p, i, 6), 6, 3);
    case R_8I: return (T)((const int8_t*)p)[i];
    case R_32I: return (T)((const int32_t*)p)[i];
    default: return (T)((const float*)p)[i];
    }
}

// Stores with saturation to the type's finite range, as hipBLASLt's `saturate_cast_to_type`.
template <typename T> __device__ void store(void* p, int64_t i, int t, T v) {
    switch (t) {
    case R_64F: ((double*)p)[i] = (double)v; break;
    case R_16F: ((__half*)p)[i] = __float2half_rn((float)v); break;
    case R_16BF: ((__nv_bfloat16*)p)[i] = __float2bfloat16_rn((float)v); break;
    case R_8F_E4M3: ((__nv_fp8_e4m3*)p)[i] = __nv_fp8_e4m3((float)v); break;
    case R_8F_E5M2: ((__nv_fp8_e5m2*)p)[i] = __nv_fp8_e5m2((float)v); break;
    case R_8I: ((int8_t*)p)[i] = (int8_t)fmin(fmax(rint((double)v), -128.0), 127.0); break;
    case R_32I: ((int32_t*)p)[i] = (int32_t)fmin(fmax(rint((double)v), -2147483648.0), 2147483647.0); break;
    default: ((float*)p)[i] = (float)v;
    }
}

// A value rounded to a compute input type (-1: none).
__device__ float round_to(float v, int t) {
    switch (t) {
    case R_16F: return __half2float(__float2half_rn(v));
    case R_16BF: return __bfloat162float(__float2bfloat16_rn(v));
    case R_8F_E4M3: return float(__nv_fp8_e4m3(v));
    case R_8F_E5M2: return float(__nv_fp8_e5m2(v));
    default: return v;
    }
}

// One product: sizes, data, leading dimensions and batch strides (A, B, C, D, E), scalars and epilogue inputs.
struct Problem {
    int64_t m, n, k, batch;
    const void *a, *b, *c;
    void *d, *e;
    int64_t lda, ldb, ldc, ldd, lde;
    int64_t sa, sb, sc, sd, se;
    double alpha, beta;
    const float *scale_a, *scale_b, *scale_c, *scale_d, *scale_e;
    const float* alpha_vec;
    void* bias;  // read, or written by a bias gradient
    float act0, act1;
    int act, bias_type;
};

// What every product of a launch shares.
struct Kind {
    int ta, tb, tc, td, te;  // data types of A, B, C, D, E
    int ca, cb;              // compute input types of A and B, -1 for none
    int op_a, op_b;          // 1: transposed
    int bias, aux;           // add the bias; write E
    int scale_a, scale_b;    // 0: scalar, 1: outer vector (M, N elements), 2: UE8M0 per 32 elements along K
    int scale_type;          // the type of alpha and beta
    int grad;                // the value is act'(E) times the product (E read, not written)
    float* amax_d;
    int bgrad;               // the bias gradient (run after, by reduce_sums): 0 none, 1 of A, 2 of B, 3 of D
};

// hipBLASLt's UserArguments (hipblaslt-ext.hpp), packed.
struct __attribute__((packed)) UserArguments {
    uint32_t m, n, batch, k;
    void *d, *c, *a, *b;
    uint32_t strideD1, strideD2, strideC1, strideC2, strideA1, strideA2, strideB1, strideB2;
    int8_t alpha[16], beta[16];
    void *scaleA, *scaleB, *scaleC, *scaleD, *scaleAlphaVec, *bias;
    int biasType;
    uint32_t reserved;
    void* e;
    uint32_t strideE1, strideE2;
    float act0, act1;
    int activationType;
};

__device__ double scalar(const void* bytes, int t) {
    switch (t) {
    case R_64F: { double v; memcpy(&v, bytes, 8); return v; }
    case R_16F: { __half v; memcpy(&v, bytes, 2); return __half2float(v); }
    case R_32I: { int32_t v; memcpy(&v, bytes, 4); return v; }
    default: { float v; memcpy(&v, bytes, 4); return v; }
    }
}

__device__ Problem from_user(const UserArguments* u, const Kind& kind) {
    Problem p;
    p.m = u->m; p.n = u->n; p.k = u->k; p.batch = u->batch;
    p.a = u->a; p.b = u->b; p.c = u->c; p.d = u->d; p.e = u->e;
    p.ldd = u->strideD1; p.sd = u->strideD2; p.ldc = u->strideC1; p.sc = u->strideC2;
    p.lda = u->strideA1; p.sa = u->strideA2; p.ldb = u->strideB1; p.sb = u->strideB2;
    p.lde = u->strideE1; p.se = u->strideE2;
    int8_t alpha[16], beta[16];
    memcpy(alpha, u->alpha, 16);
    memcpy(beta, u->beta, 16);
    p.alpha = scalar(alpha, kind.scale_type);
    p.beta = scalar(beta, kind.scale_type);
    p.scale_a = (const float*)u->scaleA; p.scale_b = (const float*)u->scaleB;
    p.scale_c = (const float*)u->scaleC; p.scale_d = (const float*)u->scaleD; p.scale_e = nullptr;
    p.alpha_vec = (const float*)u->scaleAlphaVec;
    p.bias = u->bias; p.bias_type = u->biasType;
    p.act0 = u->act0; p.act1 = u->act1; p.act = u->activationType;
    return p;
}

// Atomic maximum of non-negative floats, whose bits order as integers do.
__device__ void max_abs(float* p, float v) { atomicMax((int*)p, __float_as_int(fabsf(v))); }

// A UE8M0 scale: 2^(e - 127).
__device__ float ue8m0(const float* scales, int64_t i) { return ldexpf(1.f, (int)((const uint8_t*)scales)[i] - 127); }

// A UE8M0 scale of row (column) r and block kq / 32 of an R x K matrix (of batch q): stored as the data are, the
// blocks along K contiguous when K is (mxDataGen.cpp's layout, which hipBLASLt's MX kernels read).
__device__ float mx_scale(const float* scales, int64_t q, int64_t r, int64_t kq, int64_t rows, int64_t k, bool kcont) {
    int64_t blocks = (k + 31) / 32;
    return ue8m0(scales, q * rows * blocks + (kcont ? r * blocks + kq / 32 : (kq / 32) * rows + r));
}

// A of row i, column kq, of batch q, scaled per block when the scale mode says so, as type T.
template <typename T> __device__ T load_a(const Problem& p, const Kind& kind, int64_t q, int64_t i, int64_t kq) {
    T v = load<T>(p.a, q * p.sa + (kind.op_a ? kq + i * p.lda : i + kq * p.lda), kind.ta);
    if (kind.scale_a == 2 && p.scale_a) v *= (T)mx_scale(p.scale_a, q, i, kq, p.m, p.k, kind.op_a);
    return v;
}

template <typename T> __device__ T load_b(const Problem& p, const Kind& kind, int64_t q, int64_t kq, int64_t j) {
    T v = load<T>(p.b, q * p.sb + (kind.op_b ? j + kq * p.ldb : kq + j * p.ldb), kind.tb);
    if (kind.scale_b == 2 && p.scale_b) v *= (T)mx_scale(p.scale_b, q, j, kq, p.n, p.k, !kind.op_b);
    return v;
}

// The epilogue of element (i, j) of batch q, from the product `acc`; T is the epilogue's arithmetic.
template <typename T> __device__ void finish(const Problem& p, const Kind& kind, int64_t q, int64_t i, int64_t j, T acc) {
    T alpha = (T)p.alpha, beta = (T)p.beta;
    T scale = alpha;
    if (p.alpha_vec) scale *= (T)p.alpha_vec[i];
    if (p.scale_a && kind.scale_a != 2) scale *= (T)(kind.scale_a == 1 ? p.scale_a[i] : *p.scale_a);
    if (p.scale_b && kind.scale_b != 2) scale *= (T)(kind.scale_b == 1 ? p.scale_b[j] : *p.scale_b);
    T x = scale * acc;
    if (beta != T(0)) x += beta * (p.scale_c ? (T)*p.scale_c : T(1)) * load<T>(p.c, q * p.sc + i + j * p.ldc, kind.tc);
    T y;
    if (kind.grad) {
        y = activate(load<T>(p.e, q * p.se + i + j * p.lde, kind.te), p.act, (T)p.act0, (T)p.act1) * x;
    } else {
        if (kind.bias && p.bias) x += load<T>(p.bias, i, p.bias_type);
        if (kind.aux && p.e) store(p.e, q * p.se + i + j * p.lde, kind.te, x * (p.scale_e ? (T)*p.scale_e : T(1)));
        y = activate(x, p.act, (T)p.act0, (T)p.act1);
    }
    if (kind.amax_d) max_abs(kind.amax_d, (float)y);
    store(p.d, q * p.sd + i + j * p.ldd, kind.td, y * (p.scale_d ? (T)*p.scale_d : T(1)));
}

constexpr int TILE = 64, TK = 16;

// The tile (tm, tn) of batch q of a product, by a block of 256 threads, accumulating in Acc (float, double, int)
// and finishing in T.
template <typename Acc, typename T>
__device__ void tile(const Problem& p, const Kind& kind, int64_t q, int64_t tm, int64_t tn) {
    __shared__ Acc sa[TK][TILE + 1], sb[TK][TILE + 1];
    int tx = threadIdx.x % 16, ty = threadIdx.x / 16;
    int64_t row0 = tm * TILE, col0 = tn * TILE;
    Acc acc[4][4] = {};
    for (int64_t k0 = 0; k0 < p.k; k0 += TK) {
        for (int x = threadIdx.x; x < TK * TILE; x += blockDim.x) {
            // Consecutive threads take consecutive elements of the dimension stored contiguously.
            int kk = x / TILE, i = x % TILE;
            int64_t kq = k0 + kk, r = row0 + i, c = col0 + i;
            T va = r < p.m && kq < p.k ? load_a<T>(p, kind, q, r, kq) : T(0);
            T vb = c < p.n && kq < p.k ? load_b<T>(p, kind, q, kq, c) : T(0);
            if (kind.ca >= 0) va = (T)round_to((float)va, kind.ca);
            if (kind.cb >= 0) vb = (T)round_to((float)vb, kind.cb);
            sa[kk][i] = (Acc)va;
            sb[kk][i] = (Acc)vb;
        }
        __syncthreads();
        for (int kk = 0; kk < TK; ++kk)
            for (int u = 0; u < 4; ++u)
                for (int v = 0; v < 4; ++v) acc[u][v] += sa[kk][tx + 16 * u] * sb[kk][ty + 16 * v];
        __syncthreads();
    }
    for (int u = 0; u < 4; ++u)
        for (int v = 0; v < 4; ++v) {
            int64_t i = row0 + tx + 16 * u, j = col0 + ty + 16 * v;
            if (i < p.m && j < p.n) finish<T>(p, kind, q, i, j, (T)acc[u][v]);
        }
}

// Accumulation by the types: doubles for doubles, integers for 8-bit integers, floats otherwise.
__device__ void tile_any(const Problem& p, const Kind& kind, int64_t q, int64_t tm, int64_t tn) {
    if (kind.ta == R_64F) tile<double, double>(p, kind, q, tm, tn);
    else if (kind.ta == R_8I) tile<int, double>(p, kind, q, tm, tn);
    else tile<float, float>(p, kind, q, tm, tn);
}

__device__ int64_t tiles(const Problem& p) { return ((p.m + TILE - 1) / TILE) * ((p.n + TILE - 1) / TILE) * p.batch; }

// One product: grid (tiles of N, tiles of M, batch).
extern "C" __global__ void __launch_bounds__(256) gemm_one(Problem p, Kind kind) {
    for (int64_t q = blockIdx.z; q < p.batch; q += gridDim.z) tile_any(p, kind, q, blockIdx.y, blockIdx.x);
}

// `count` products whose arguments are in device memory: the blocks take the tiles of all of them in turn, whatever
// their sizes there.
extern "C" __global__ void __launch_bounds__(256) gemm_grouped(const UserArguments* args, int count, Kind kind) {
    int64_t t = blockIdx.x;
    int64_t base = 0;
    for (int g = 0; g < count; ++g) {
        Problem p = from_user(args + g, kind);
        int64_t n = tiles(p);
        int64_t across = (p.n + TILE - 1) / TILE, per = across * ((p.m + TILE - 1) / TILE);
        for (; t < base + n; t += gridDim.x) {
            int64_t x = t - base;
            tile_any(p, kind, x / per, (x % per) / across, x % across);
        }
        base += n;
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Tensor cores: 128 x 128 tiles of 8 warps (2 x 4, each 64 x 32), K slices of 32 in shared memory as 16-bit floats
// (bf16 when A is bf16), K contiguous; mma.sync.m16n8k16 accumulating in floats.

constexpr int MT = 128, NT = 128, KT = 32, KP = KT + 8;

template <bool BF> struct Elem;
template <> struct Elem<false> {
    using T = __half;
    static __device__ T from(float v) { return __float2half_rn(v); }
};
template <> struct Elem<true> {
    using T = __nv_bfloat16;
    static __device__ T from(float v) { return __float2bfloat16_rn(v); }
};

template <bool BF> __device__ void mma(float* c, const uint32_t* a, const uint32_t* b) {
    if (BF)
        asm volatile("mma.sync.aligned.m16n8k16.row.col.f32.bf16.bf16.f32 {%0,%1,%2,%3}, {%4,%5,%6,%7}, {%8,%9}, "
                     "{%0,%1,%2,%3};"
                     : "+f"(c[0]), "+f"(c[1]), "+f"(c[2]), "+f"(c[3])
                     : "r"(a[0]), "r"(a[1]), "r"(a[2]), "r"(a[3]), "r"(b[0]), "r"(b[1]));
    else
        asm volatile("mma.sync.aligned.m16n8k16.row.col.f32.f16.f16.f32 {%0,%1,%2,%3}, {%4,%5,%6,%7}, {%8,%9}, "
                     "{%0,%1,%2,%3};"
                     : "+f"(c[0]), "+f"(c[1]), "+f"(c[2]), "+f"(c[3])
                     : "r"(a[0]), "r"(a[1]), "r"(a[2]), "r"(a[3]), "r"(b[0]), "r"(b[1]));
}

// The slices of A and B a thread moves: two chunks of 8 elements of each, along the dimension contiguous in
// memory. Chunk c of A's 512 is (row c / 4, k (c % 4) * 8 ..+8) when K is contiguous (transposed A), else
// (rows (c % 16) * 8 ..+8, k c / 16); B's likewise with columns. In-range, 16-byte aligned chunks of the type the
// tensor cores take are read as one vector; the others element by element.
template <bool BF> struct Chunks {
    uint4 a[2], b[2];
};

template <bool BF>
__device__ uint4 chunk(const Problem& p, const Kind& kind, bool is_a, int64_t q, int64_t r, int64_t kk, bool kcont) {
    using E = typename Elem<BF>::T;
    const int native = BF ? R_16BF : R_16F;
    int64_t rows = is_a ? p.m : p.n;
    int t = is_a ? kind.ta : kind.tb, ct = is_a ? kind.ca : kind.cb, mode = is_a ? kind.scale_a : kind.scale_b;
    const char* base = (const char*)(is_a ? p.a : p.b);
    int64_t ld = is_a ? p.lda : p.ldb, stride = is_a ? p.sa : p.sb;
    bool whole = kcont ? (r < rows && kk + 8 <= p.k) : (r + 8 <= rows && kk < p.k);
    if (whole && t == native && mode != 2 && (ct < 0 || ct == t)) {
        const E* e = (const E*)base + q * stride + (kcont ? kk + r * ld : r + kk * ld);
        if (((uintptr_t)e & 15) == 0) return *(const uint4*)e;
    }
    uint4 v;
    E* out = (E*)&v;
    for (int x = 0; x < 8; ++x) {
        int64_t rr = kcont ? r : r + x, kq = kcont ? kk + x : kk;
        float f = 0.f;
        if (rr < rows && kq < p.k) f = is_a ? load_a<float>(p, kind, q, rr, kq) : load_b<float>(p, kind, q, kq, rr);
        if (ct >= 0) f = round_to(f, ct);
        out[x] = Elem<BF>::from(f);
    }
    return v;
}

template <bool BF>
__device__ void fetch(const Problem& p, const Kind& kind, int64_t q, int64_t row0, int64_t col0, int64_t k0,
                      Chunks<BF>& c) {
    for (int s = 0; s < 2; ++s) {
        int x = threadIdx.x + 256 * s;
        bool ka = kind.op_a, kb = !kind.op_b;
        c.a[s] = chunk<BF>(p, kind, true, q, row0 + (ka ? x / 4 : (x % 16) * 8), k0 + (ka ? (x % 4) * 8 : x / 16), ka);
        c.b[s] = chunk<BF>(p, kind, false, q, col0 + (kb ? x / 4 : (x % 16) * 8), k0 + (kb ? (x % 4) * 8 : x / 16), kb);
    }
}

template <bool BF>
__device__ void put(const Kind& kind, typename Elem<BF>::T (*sa)[KP], typename Elem<BF>::T (*sb)[KP],
                    const Chunks<BF>& c) {
    using E = typename Elem<BF>::T;
    for (int s = 0; s < 2; ++s) {
        int x = threadIdx.x + 256 * s;
        bool ka = kind.op_a, kb = !kind.op_b;
        if (ka) {
            *(uint4*)&sa[x / 4][(x % 4) * 8] = c.a[s];
        } else {
            const E* e = (const E*)&c.a[s];
            for (int y = 0; y < 8; ++y) sa[(x % 16) * 8 + y][x / 16] = e[y];
        }
        if (kb) {
            *(uint4*)&sb[x / 4][(x % 4) * 8] = c.b[s];
        } else {
            const E* e = (const E*)&c.b[s];
            for (int y = 0; y < 8; ++y) sb[(x % 16) * 8 + y][x / 16] = e[y];
        }
    }
}

template <bool BF> __device__ void mma_tile(const Problem& p, const Kind& kind, int64_t q, int64_t tm, int64_t tn) {
    using E = typename Elem<BF>::T;
    __shared__ __align__(16) E sa[2][MT][KP];
    __shared__ __align__(16) E sb[2][NT][KP];
    int warp = threadIdx.x / 32, lane = threadIdx.x % 32, g = lane / 4, t = lane % 4;
    int wm = (warp / 4) * 64, wn = (warp % 4) * 32;
    int64_t row0 = tm * MT, col0 = tn * NT;
    float acc[4][4][4] = {};
    Chunks<BF> ch;
    fetch<BF>(p, kind, q, row0, col0, 0, ch);
    put<BF>(kind, sa[0], sb[0], ch);
    __syncthreads();
    int buf = 0;
    for (int64_t k0 = 0; k0 < p.k; k0 += KT) {
        bool more = k0 + KT < p.k;
        if (more) fetch<BF>(p, kind, q, row0, col0, k0 + KT, ch);
        for (int ks = 0; ks < KT; ks += 16) {
            uint32_t af[4][4], bfr[4][2];
            for (int u = 0; u < 4; ++u) {
                int r = wm + 16 * u + g;
                af[u][0] = *(const uint32_t*)&sa[buf][r][ks + 2 * t];
                af[u][1] = *(const uint32_t*)&sa[buf][r + 8][ks + 2 * t];
                af[u][2] = *(const uint32_t*)&sa[buf][r][ks + 2 * t + 8];
                af[u][3] = *(const uint32_t*)&sa[buf][r + 8][ks + 2 * t + 8];
            }
            for (int v = 0; v < 4; ++v) {
                int c = wn + 8 * v + g;
                bfr[v][0] = *(const uint32_t*)&sb[buf][c][ks + 2 * t];
                bfr[v][1] = *(const uint32_t*)&sb[buf][c][ks + 2 * t + 8];
            }
            for (int u = 0; u < 4; ++u)
                for (int v = 0; v < 4; ++v) mma<BF>(acc[u][v], af[u], bfr[v]);
        }
        if (more) {
            put<BF>(kind, sa[buf ^ 1], sb[buf ^ 1], ch);
            __syncthreads();
            buf ^= 1;
        }
    }
    for (int u = 0; u < 4; ++u)
        for (int v = 0; v < 4; ++v)
            for (int h = 0; h < 4; ++h) {
                int64_t i = row0 + wm + 16 * u + g + 8 * (h / 2), j = col0 + wn + 8 * v + 2 * t + h % 2;
                if (i < p.m && j < p.n) finish<float>(p, kind, q, i, j, acc[u][v][h]);
            }
}

// One product on tensor cores: grid (tiles of N, tiles of M, batch); A of 16-bit floats or 8-bit ones.
extern "C" __global__ void __launch_bounds__(256, 1) gemm_mma_h(Problem p, Kind kind) {
    for (int64_t q = blockIdx.z; q < p.batch; q += gridDim.z) mma_tile<false>(p, kind, q, blockIdx.y, blockIdx.x);
}

// The same with A of bf16.
extern "C" __global__ void __launch_bounds__(256, 1) gemm_mma_bf(Problem p, Kind kind) {
    for (int64_t q = blockIdx.z; q < p.batch; q += gridDim.z) mma_tile<true>(p, kind, q, blockIdx.y, blockIdx.x);
}

// ---------------------------------------------------------------------------------------------------------------
// The fast path of the tensor-core kernels: A and B already of the 16-bit type, 16-byte aligned, the contiguous
// dimension of each and the leading dimensions multiples of 8, no MX scales or compute input rounding. Tiles of
// 128 x 256 by 8 warps (2 x 4, 64 x 64 each), K slices of 32 copied to shared memory with cp.async in four stages
// (three in flight while one is multiplied; 96 KiB of dynamic shared memory), read with ldmatrix (transposing
// M- or N-contiguous data); shared rows are XOR-swizzled by 16-byte chunk so that neither the copies nor ldmatrix
// meet bank conflicts.

constexpr int FM = 128, FN = 256, FK = 32, FS = 4;
constexpr int FSTAGE = (FM + FN) * FK;  // halves of A and B per stage

__device__ __forceinline__ uint32_t smem_addr(const void* p) { return (uint32_t)__cvta_generic_to_shared(p); }

__device__ __forceinline__ void cp_async16(void* dst, const void* src, bool in) {
    asm volatile("cp.async.cg.shared.global [%0], [%1], 16, %2;\n" ::"r"(smem_addr(dst)), "l"(src), "r"(in ? 16 : 0));
}
__device__ __forceinline__ void cp_commit() { asm volatile("cp.async.commit_group;\n" ::); }
template <int N> __device__ __forceinline__ void cp_wait() { asm volatile("cp.async.wait_group %0;\n" ::"n"(N)); }

template <bool TRANS> __device__ __forceinline__ void ldmatrix4(uint32_t* r, const void* p) {
    if (TRANS)
        asm volatile("ldmatrix.sync.aligned.m8n8.x4.trans.shared.b16 {%0,%1,%2,%3}, [%4];\n"
                     : "=r"(r[0]), "=r"(r[1]), "=r"(r[2]), "=r"(r[3]) : "r"(smem_addr(p)));
    else
        asm volatile("ldmatrix.sync.aligned.m8n8.x4.shared.b16 {%0,%1,%2,%3}, [%4];\n"
                     : "=r"(r[0]), "=r"(r[1]), "=r"(r[2]), "=r"(r[3]) : "r"(smem_addr(p)));
}

// The half offset of element (row r, k c) of a ROWS x 32 slice stored K-major (4 chunks a row), or of element
// (k r, row c) of it stored MN-major (ROWS / 8 chunks a k).
template <bool KMAJOR, int ROWS> __device__ __forceinline__ int sw(int r, int c) {
    if (KMAJOR) return r * FK + (((c >> 3) ^ ((r >> 1) & 3)) << 3) + (c & 7);
    return r * ROWS + (((c >> 3) ^ (r & 7)) << 3) + (c & 7);
}

// A thread's 16-byte chunks of A's (B's) ROWS x 32 slices: where they go in a stage and come from in slice 0, whether
// their row is in range, and their k in the slice. Chunk x is (row x / 4, k (x % 4) * 8) K-major, (k x / (ROWS / 8),
// row (x % (ROWS / 8)) * 8) MN-major.
template <int N> struct Copies {
    const uint16_t* src[N];
    int dst[N], kk[N];
    bool row_in[N];
    int64_t step;  // halves from a slice to the next
};

template <bool KMAJOR, int ROWS>
__device__ __forceinline__ Copies<ROWS / 64> chunks(const uint16_t* base, int64_t ld, int64_t rows, int64_t row0) {
    Copies<ROWS / 64> c;
    for (int s = 0; s < ROWS / 64; ++s) {
        int x = threadIdx.x + 256 * s;
        int r = KMAJOR ? x / 4 : (x % (ROWS / 8)) * 8, k = KMAJOR ? (x % 4) * 8 : x / (ROWS / 8);
        c.dst[s] = KMAJOR ? sw<true, ROWS>(r, k) : sw<false, ROWS>(k, r);
        c.kk[s] = k;
        c.row_in[s] = row0 + r < rows;
        c.src[s] = base + (KMAJOR ? (row0 + r) * ld + k : k * ld + row0 + r);
    }
    c.step = KMAJOR ? FK : FK * ld;
    return c;
}

template <int N>
__device__ __forceinline__ void fast_load(uint16_t* dst, const Copies<N>& c, const uint16_t* base, int64_t t,
                                          int64_t k) {
    for (int s = 0; s < N; ++s) {
        bool in = c.row_in[s] && t * FK + c.kk[s] < k;
        cp_async16(dst + c.dst[s], in ? c.src[s] + t * c.step : base, in);
    }
}

template <bool BF, bool AK, bool BK>
__device__ void fast_tile(const Problem& p, const Kind& kind, int64_t q, int64_t tm, int64_t tn, uint16_t* smem) {
    int warp = threadIdx.x / 32, lane = threadIdx.x % 32;
    int wm = (warp / 4) * 64, wn = (warp % 4) * 64;
    int64_t row0 = tm * FM, col0 = tn * FN;
    const uint16_t* a = (const uint16_t*)p.a + q * p.sa;
    const uint16_t* b = (const uint16_t*)p.b + q * p.sb;
    const auto ca = chunks<AK, FM>(a, p.lda, p.m, row0);
    const auto cb = chunks<BK, FN>(b, p.ldb, p.n, col0);
    float acc[4][8][4] = {};
    int64_t tiles = (p.k + FK - 1) / FK;
    auto load = [&](int64_t t) {
        if (t < tiles) {
            uint16_t* st = smem + (t % FS) * FSTAGE;
            fast_load(st, ca, a, t, p.k);
            fast_load(st + FM * FK, cb, b, t, p.k);
        }
        cp_commit();
    };
    for (int t = 0; t < FS - 1; ++t) load(t);
    int j = lane / 8, l8 = lane % 8;
    for (int64_t t = 0; t < tiles; ++t) {
        cp_wait<FS - 2>();
        __syncthreads();
        load(t + FS - 1);
        const uint16_t* sa = smem + (t % FS) * FSTAGE;
        const uint16_t* sb = sa + FM * FK;
#pragma unroll
        for (int ks = 0; ks < FK; ks += 16) {
            uint32_t af[4][4], bfr[8][2];
#pragma unroll
            for (int u = 0; u < 4; ++u) {
                int m0 = wm + 16 * u;
                // Matrices: (m 0-7, k 0-7), (m 8-15, k 0-7), (m 0-7, k 8-15), (m 8-15, k 8-15).
                if (AK) ldmatrix4<false>(af[u], sa + sw<true, FM>(m0 + l8 + 8 * (j % 2), ks + 8 * (j / 2)));
                else ldmatrix4<true>(af[u], sa + sw<false, FM>(ks + l8 + 8 * (j / 2), m0 + 8 * (j % 2)));
            }
#pragma unroll
            for (int v = 0; v < 8; v += 2) {
                int n0 = wn + 8 * v;
                uint32_t r[4];
                // Matrices: (n 0-7, k 0-7), (n 0-7, k 8-15), (n 8-15, k 0-7), (n 8-15, k 8-15).
                if (BK) ldmatrix4<false>(r, sb + sw<true, FN>(n0 + l8 + 8 * (j / 2), ks + 8 * (j % 2)));
                else ldmatrix4<true>(r, sb + sw<false, FN>(ks + l8 + 8 * (j % 2), n0 + 8 * (j / 2)));
                bfr[v][0] = r[0], bfr[v][1] = r[1], bfr[v + 1][0] = r[2], bfr[v + 1][1] = r[3];
            }
#pragma unroll
            for (int u = 0; u < 4; ++u)
#pragma unroll
                for (int v = 0; v < 8; ++v) mma<BF>(acc[u][v], af[u], bfr[v]);
        }
    }
    // The epilogue, 16 rows of a warp's 64 x 64 at a time through shared memory (the stages are free): the lanes
    // take consecutive rows, so that the accumulators stay in registers and D is written in runs.
    cp_wait<0>();
    __syncthreads();
    float* ep = (float*)smem + warp * 16 * 64;
    int g = lane / 4, t4 = lane % 4;
#pragma unroll
    for (int u = 0; u < 4; ++u) {
#pragma unroll
        for (int v = 0; v < 8; ++v)
#pragma unroll
            for (int h = 0; h < 4; ++h) ep[(8 * v + 2 * t4 + h % 2) * 16 + g + 8 * (h / 2)] = acc[u][v][h];
        __syncwarp();
        for (int e = lane; e < 16 * 64; e += 32) {
            int64_t i = row0 + wm + 16 * u + e % 16, jj = col0 + wn + e / 16;
            if (i < p.m && jj < p.n) finish<float>(p, kind, q, i, jj, ep[e]);
        }
        __syncwarp();
    }
}

template <bool BF> __device__ void fast_any(const Problem& p, const Kind& kind, uint16_t* smem) {
    for (int64_t q = blockIdx.z; q < p.batch; q += gridDim.z) {
        __syncthreads();
        bool ak = kind.op_a, bk = !kind.op_b;
        if (ak && bk) fast_tile<BF, true, true>(p, kind, q, blockIdx.y, blockIdx.x, smem);
        else if (ak) fast_tile<BF, true, false>(p, kind, q, blockIdx.y, blockIdx.x, smem);
        else if (bk) fast_tile<BF, false, true>(p, kind, q, blockIdx.y, blockIdx.x, smem);
        else fast_tile<BF, false, false>(p, kind, q, blockIdx.y, blockIdx.x, smem);
    }
}

// One product on the fast path: grid (tiles of N by 256, tiles of M by 128, batch); dynamic shared memory the
// stages, FS * FSTAGE halves (`own::FAST_SHARED`).
extern "C" __global__ void __launch_bounds__(256, 1) gemm_fast_h(Problem p, Kind kind) {
    extern __shared__ __align__(128) uint16_t smem[];
    fast_any<false>(p, kind, smem);
}

extern "C" __global__ void __launch_bounds__(256, 1) gemm_fast_bf(Problem p, Kind kind) {
    extern __shared__ __align__(128) uint16_t smem[];
    fast_any<true>(p, kind, smem);
}

// ---------------------------------------------------------------------------------------------------------------
// Bias gradients: out[r] = the sum over c and the batches of a rows x cols matrix's element (r, c), at r + c * ld
// (c + r * ld when transposed) plus the batch's stride, in floats (hipBLASLt's `reduction_func`).
extern "C" __global__ void reduce_sums(const void* src, int type, int64_t rows, int64_t cols, int64_t ld,
                                       int64_t stride, int transposed, int64_t batch, void* out, int out_type) {
    int64_t r = (int64_t)blockIdx.x * blockDim.x + threadIdx.x;
    if (r >= rows) return;
    float s = 0.f;
    for (int64_t q = 0; q < batch; ++q)
        for (int64_t c = 0; c < cols; ++c) s += load<float>(src, q * stride + (transposed ? c + r * ld : r + c * ld), type);
    store<float>(out, r, out_type, s);
}
