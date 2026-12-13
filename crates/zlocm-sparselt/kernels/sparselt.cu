// hipSPARSELt's epilogue where cuSPARSELt's cannot reproduce rocSPARSELt's: the activations cuSPARSELt lacks (abs,
// leaky ReLU, sigmoid, tanh) and the bias types it does not take. rocSPARSELt's kernels compute
// act(alpha acc + beta C + bias) in 32-bit floats and convert once to D's type; `finish_*` does the same from the
// product cuSPARSELt computed into a wider buffer (int32 for 8-bit integers; for 16-bit floats, which cuSPARSELt
// does not multiply into 32-bit floats, two 16-bit floats whose sum is the product), and `inplace_f32` applies an
// activation to D where D's type is that of the computation (32-bit floats). The activations are Tensile's
// (hipBLASLt's tensilelite/Tensile/Activation.py). `compress_*` and `decompress_*` make rocSPARSELt's compressed
// matrices and dense ones of them. `gemm_*` multiplies A and B (the structured one made dense) into a 32-bit product
// (int32 for 8-bit integers, f32 otherwise, as rocSPARSELt's kernels accumulate) for the matmuls cuSPARSELt does not
// run, which `finish_*` then completes.
#include <cuda_bf16.h>
#include <cuda_fp16.h>
#include <cuda_fp8.h>
#include <stdint.h>

// The activations, numbered as hipsparseLtMatmulDescAttribute_t numbers their switches.
enum { RELU = 0, GELU = 3, ABS = 9, LEAKYRELU = 10, SIGMOID = 12, TANH = 13 };

template <typename T> __device__ T activate(T x, int kind, T a, T b) {
    switch (kind) {
    case RELU: return x > a ? (x < b ? x : b) : (b < T(0) ? b : T(0));  // a: threshold, b: upper bound
    case GELU: {
        const T k0 = T(0.7978845608028654), k1 = T(0.044715);
        return T(0.5) * x * (T(1) + tanh(k0 * x * (T(1) + k1 * x * x))) * a;  // a: scaling
    }
    case ABS: return x < T(0) ? -x : x;
    case LEAKYRELU: return x >= T(0) ? x : x * a;
    case SIGMOID: return T(1) / (T(1) + exp(-x));
    case TANH: return tanh(x * a) * b;
    default: return x;
    }
}

__device__ float load(const float* p) { return *p; }
__device__ float load(const __half* p) { return __half2float(*p); }
__device__ float load(const __nv_bfloat16* p) { return __bfloat162float(*p); }
__device__ float load(const int8_t* p) { return *p; }
__device__ float load(const int32_t* p) { return (float)*p; }

__device__ void store(float* p, float v) { *p = v; }
__device__ void store(__half* p, float v) { *p = __float2half_rn(v); }
__device__ void store(__nv_bfloat16* p, float v) { *p = __float2bfloat16_rn(v); }
__device__ void store(int8_t* p, float v) { *p = (int8_t)fminf(fmaxf(rintf(v), -128.f), 127.f); }

// Batches of rows x cols, column-major if `col_major`, leading dimension `ld`, `stride` apart.
struct Layout {
    int64_t rows, cols, ld, stride;
    int col_major;
};

__device__ int64_t offset(const Layout& l, int64_t batch, int64_t r, int64_t c) {
    return batch * l.stride + (l.col_major ? c * l.ld + r : r * l.ld + c);
}

// The element `i` of D's batches: its batch, row and column.
__device__ bool element(const Layout& d, uint64_t total, int64_t* batch, int64_t* r, int64_t* c) {
    uint64_t i = (uint64_t)blockIdx.x * blockDim.x + threadIdx.x;
    if (i >= total) return false;
    uint64_t per = (uint64_t)d.rows * d.cols;
    int64_t e = i % per;
    *batch = i / per;
    *r = d.col_major ? e % d.rows : e / d.cols;
    *c = d.col_major ? e / d.rows : e % d.cols;
    return true;
}

// The finishing epilogue's arguments. A scalar is read from `*_dev` (a vector of D's rows when `*_vector`) when that
// is not null, else it is `*_host`.
struct Finish {
    uint64_t total;
    Layout d, c, acc;
    const void* hi;  // the product: int32, or the 16-bit float nearest it
    const void* lo;  // the 16-bit float nearest the rest of the product, or null for int32
    const void* cmat;
    void* dmat;
    const float* alpha_dev;
    float alpha_host;
    int alpha_vector;
    const float* beta_dev;
    float beta_host;
    int beta_vector;
    const void* bias;  // null: none
    int bias_type;     // 0 f32, 1 f16, 2 bf16
    int64_t bias_stride;
    int kind;
    float a, b;
};

__device__ float scalar(const float* dev, float host, int vector, int64_t r) {
    return dev ? dev[vector ? r : 0] : host;
}

template <typename T, typename Acc> __device__ void finish(const Finish& f) {
    int64_t batch, r, c;
    if (!element(f.d, f.total, &batch, &r, &c)) return;
    int64_t at = offset(f.acc, batch, r, c);
    float acc = load((const Acc*)f.hi + at);
    if (f.lo) acc += load((const Acc*)f.lo + at);
    float v = scalar(f.alpha_dev, f.alpha_host, f.alpha_vector, r) * acc;
    float beta = scalar(f.beta_dev, f.beta_host, f.beta_vector, r);
    if (beta != 0.f) v += beta * load((const T*)f.cmat + offset(f.c, batch, r, c));
    if (f.bias) {
        int64_t i = batch * f.bias_stride + r;
        v += f.bias_type == 1   ? __half2float(((const __half*)f.bias)[i])
             : f.bias_type == 2 ? __bfloat162float(((const __nv_bfloat16*)f.bias)[i])
                                : ((const float*)f.bias)[i];
    }
    store((T*)f.dmat + offset(f.d, batch, r, c), activate(v, f.kind, f.a, f.b));
}

extern "C" __global__ void finish_i8(Finish f) { finish<int8_t, int32_t>(f); }
extern "C" __global__ void finish_f16(Finish f) { finish<__half, __half>(f); }
extern "C" __global__ void finish_bf16(Finish f) { finish<__nv_bfloat16, __nv_bfloat16>(f); }
extern "C" __global__ void finish_i32_f16(Finish f) { finish<__half, int32_t>(f); }
extern "C" __global__ void finish_i32_bf16(Finish f) { finish<__nv_bfloat16, int32_t>(f); }
extern "C" __global__ void finish_f32_f16(Finish f) { finish<__half, float>(f); }
extern "C" __global__ void finish_f32_bf16(Finish f) { finish<__nv_bfloat16, float>(f); }
extern "C" __global__ void finish_f32_f32(Finish f) { finish<float, float>(f); }

// A x B of one batch per grid z, in 16 x 16 tiles: A m x k and B k x n after their operations (`ta`, `tb`: stored
// transposed), the product into `out` laid out as `acc`. A batch stride of 0 repeats a matrix.
struct Gemm {
    int64_t m, n, k;
    Layout a, b, acc;
    int ta, tb;
    const void* pa;
    const void* pb;
    void* out;
};

__device__ int32_t widen(int8_t v, int32_t*) { return v; }
__device__ float widen(__half v, float*) { return __half2float(v); }
__device__ float widen(__nv_bfloat16 v, float*) { return __bfloat162float(v); }
__device__ float widen(__nv_fp8_e4m3 v, float*) { return float(v); }
__device__ float widen(__nv_fp8_e5m2 v, float*) { return float(v); }

template <typename T, typename Acc> __device__ void gemm(const Gemm& g) {
    __shared__ Acc sa[16][17], sb[16][17];
    const int tx = threadIdx.x, ty = threadIdx.y;
    const int64_t batch = blockIdx.z, i0 = (int64_t)blockIdx.x * 16, j0 = (int64_t)blockIdx.y * 16;
    const T* a = (const T*)g.pa;
    const T* b = (const T*)g.pb;
    Acc acc = 0;
    for (int64_t l0 = 0; l0 < g.k; l0 += 16) {
        int64_t ai = i0 + tx, al = l0 + ty, bl = l0 + tx, bj = j0 + ty;
        sa[tx][ty] = ai < g.m && al < g.k ? widen(a[g.ta ? offset(g.a, batch, al, ai) : offset(g.a, batch, ai, al)],
                                                  (Acc*)0)
                                          : Acc(0);
        sb[tx][ty] = bl < g.k && bj < g.n ? widen(b[g.tb ? offset(g.b, batch, bj, bl) : offset(g.b, batch, bl, bj)],
                                                  (Acc*)0)
                                          : Acc(0);
        __syncthreads();
#pragma unroll
        for (int q = 0; q < 16; ++q) acc += sa[tx][q] * sb[q][ty];
        __syncthreads();
    }
    if (i0 + tx < g.m && j0 + ty < g.n) ((Acc*)g.out)[offset(g.acc, batch, i0 + tx, j0 + ty)] = acc;
}

extern "C" __global__ void gemm_i8(Gemm g) { gemm<int8_t, int32_t>(g); }
extern "C" __global__ void gemm_f16(Gemm g) { gemm<__half, float>(g); }
extern "C" __global__ void gemm_bf16(Gemm g) { gemm<__nv_bfloat16, float>(g); }
extern "C" __global__ void gemm_e4m3(Gemm g) { gemm<__nv_fp8_e4m3, float>(g); }
extern "C" __global__ void gemm_e5m2(Gemm g) { gemm<__nv_fp8_e5m2, float>(g); }

// rocSPARSELt's pruning and its check (`prune_strip_kernel`, `prune_tile_kernel` and `prune_check_kernel` of
// projects/hipsparselt/library/src/hcc_detail/rocsparselt/src/spmm/rocsparselt_prune.cpp, ROCm 7.2.4) over the m x n
// operand whose element (b, i, j) is at b bs + i s0 + j s1, groups of 4 along n; reads at or past `sizes` are 0.
struct Prune {
    int64_t m, n, s0, s1, bs, sizes, batches;
    const void* in;
    void* out;
};

__device__ float value(int8_t v) { return v; }
__device__ float value(__half v) { return __half2float(v); }
__device__ float value(__nv_bfloat16 v) { return __bfloat162float(v); }
__device__ float value(__nv_fp8_e4m3 v) { return float(v); }
__device__ float value(__nv_fp8_e5m2 v) { return float(v); }

template <typename T> __device__ T zero() {
    T z;
    memset(&z, 0, sizeof z);
    return z;
}

// The group of 4 of thread `t`: its batch, row and first column.
__device__ bool prune_group(const Prune& p, int64_t* b, int64_t* i, int64_t* j) {
    uint64_t t = (uint64_t)blockIdx.x * blockDim.x + threadIdx.x;
    int64_t groups = (p.n + 3) / 4;
    if (t >= (uint64_t)(p.batches * p.m * groups)) return false;
    *j = t % groups * 4;
    *i = t / groups % p.m;
    *b = t / groups / p.m;
    return true;
}

// Keeps the pair of each group with the largest |a| + |b| (in floats; the first such pair in the order (0,1), (0,2),
// (0,3), (1,2), (1,3), (2,3)), zeroing the other two.
template <typename T> __device__ void prune_strip(const Prune& p) {
    int64_t b, i, j;
    if (!prune_group(p, &b, &i, &j)) return;
    const T* in = (const T*)p.in;
    T* out = (T*)p.out;
    int64_t base = b * p.bs + i * p.s0 + j * p.s1;
    T v[4];
    for (int k = 0; k < 4; ++k) {
        int64_t pos = base + k * p.s1;
        v[k] = pos >= p.sizes ? zero<T>() : in[pos];
    }
    float best = -1.0f;
    int pa = 0, pb = 0;
    for (int x = 0; x < 4; ++x)
        for (int y = x + 1; y < 4; ++y) {
            float norm = fabsf(value(v[x])) + fabsf(value(v[y]));
            if (norm > best) best = norm, pa = x, pb = y;
        }
    for (int k = 0; k < 4; ++k) {
        int64_t pos = base + k * p.s1;
        if (pos < p.sizes) out[pos] = k != pa && k != pb ? zero<T>() : v[k];
    }
}

// rocSPARSELt's 90 patterns of a 4 x 4 tile with two of each row and column: for each column y, the two rows kept.
__constant__ uint8_t patterns[90 * 8] = {
    0, 2, 0, 2, 1, 3, 1, 3, 0, 2, 0, 3, 1, 3, 1, 2, 0, 2, 0, 3, 1, 2, 1, 3, 0, 2, 0, 1, 1, 3,
    2, 3, 0, 2, 0, 1, 2, 3, 1, 3, 0, 2, 1, 3, 0, 2, 1, 3, 0, 2, 1, 3, 0, 3, 1, 2, 0, 2, 1, 3,
    0, 1, 2, 3, 0, 2, 1, 3, 1, 3, 0, 2, 0, 2, 1, 3, 1, 2, 0, 3, 0, 2, 1, 3, 2, 3, 0, 1, 0, 2,
    1, 2, 0, 3, 1, 3, 0, 2, 1, 2, 1, 3, 0, 3, 0, 2, 2, 3, 0, 1, 1, 3, 0, 2, 2, 3, 1, 3, 0, 1,
    0, 3, 0, 2, 1, 3, 1, 2, 0, 3, 0, 2, 1, 2, 1, 3, 0, 3, 0, 3, 1, 2, 1, 2, 0, 3, 0, 1, 1, 2,
    2, 3, 0, 3, 0, 1, 2, 3, 1, 2, 0, 3, 1, 3, 0, 2, 1, 2, 0, 3, 1, 3, 1, 2, 0, 2, 0, 3, 1, 2,
    0, 2, 1, 3, 0, 3, 1, 2, 0, 3, 1, 2, 0, 3, 1, 2, 0, 1, 2, 3, 0, 3, 1, 2, 1, 3, 0, 2, 0, 3,
    1, 2, 1, 2, 0, 3, 0, 3, 1, 2, 2, 3, 0, 1, 0, 3, 2, 3, 0, 1, 1, 2, 0, 3, 2, 3, 1, 2, 0, 1,
    0, 1, 0, 2, 1, 3, 2, 3, 0, 1, 0, 2, 2, 3, 1, 3, 0, 1, 0, 3, 1, 2, 2, 3, 0, 1, 0, 3, 2, 3,
    1, 2, 0, 1, 0, 1, 2, 3, 2, 3, 0, 1, 1, 3, 0, 2, 2, 3, 0, 1, 1, 3, 2, 3, 0, 2, 0, 1, 1, 2,
    0, 3, 2, 3, 0, 1, 1, 2, 2, 3, 0, 3, 0, 1, 2, 3, 0, 2, 1, 3, 0, 1, 2, 3, 0, 3, 1, 2, 0, 1,
    2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 1, 3, 0, 2, 0, 1, 2, 3, 1, 2, 0, 3, 0, 1, 2, 3, 2, 3, 0, 1,
    1, 3, 0, 2, 0, 2, 1, 3, 1, 3, 0, 2, 0, 3, 1, 2, 1, 3, 0, 2, 0, 1, 2, 3, 1, 3, 0, 2, 1, 3,
    0, 2, 1, 3, 0, 2, 1, 2, 0, 3, 1, 3, 0, 2, 2, 3, 0, 1, 1, 3, 0, 3, 0, 2, 1, 2, 1, 3, 0, 3,
    1, 2, 0, 2, 1, 3, 0, 1, 0, 2, 2, 3, 1, 3, 0, 1, 2, 3, 0, 2, 1, 3, 1, 3, 0, 2, 0, 2, 1, 3,
    1, 2, 0, 2, 0, 3, 1, 3, 1, 2, 0, 3, 0, 2, 1, 3, 2, 3, 0, 2, 0, 1, 1, 3, 2, 3, 0, 1, 0, 2,
    1, 2, 0, 2, 0, 3, 1, 3, 1, 2, 0, 2, 1, 3, 0, 3, 1, 2, 0, 3, 0, 2, 1, 3, 1, 2, 0, 3, 0, 3,
    1, 2, 1, 2, 0, 3, 0, 1, 2, 3, 1, 2, 0, 3, 1, 3, 0, 2, 1, 2, 0, 3, 1, 2, 0, 3, 1, 2, 0, 3,
    2, 3, 0, 1, 1, 2, 0, 1, 0, 3, 2, 3, 1, 2, 0, 1, 2, 3, 0, 3, 1, 2, 1, 3, 0, 2, 0, 3, 1, 2,
    1, 3, 0, 3, 0, 2, 1, 2, 1, 2, 0, 3, 0, 3, 1, 2, 2, 3, 0, 3, 0, 1, 1, 2, 2, 3, 0, 1, 0, 3,
    2, 3, 0, 2, 0, 1, 1, 3, 2, 3, 0, 2, 1, 3, 0, 1, 2, 3, 0, 3, 0, 1, 1, 2, 2, 3, 0, 3, 1, 2,
    0, 1, 2, 3, 0, 1, 0, 2, 1, 3, 2, 3, 0, 1, 0, 3, 1, 2, 2, 3, 0, 1, 0, 1, 2, 3, 2, 3, 0, 1,
    1, 3, 0, 2, 2, 3, 0, 1, 1, 2, 0, 3, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 1, 3, 0, 2, 0, 1, 2, 3,
    1, 3, 0, 1, 0, 2, 2, 3, 1, 2, 0, 3, 0, 1, 2, 3, 1, 2, 0, 1, 0, 3, 2, 3, 2, 3, 0, 1, 0, 1,
};

// Keeps the pattern of each 4 x 4 tile (rows i.. along m, columns j.. along n) with the largest sum of magnitudes, as
// rocSPARSELt's kernel picks it: 32 threads each take the best of patterns t, t + 32, t + 64 (clamped to the last),
// then a tree reduction keeps the lower thread's on ties.
template <typename T> __device__ void prune_tile(const Prune& p) {
    uint64_t t = (uint64_t)blockIdx.x * blockDim.x + threadIdx.x;
    int64_t tm = (p.m + 3) / 4, tn = (p.n + 3) / 4;
    if (t >= (uint64_t)(p.batches * tm * tn)) return;
    int64_t j = t % tn * 4, i = t / tn % tm * 4, b = t / tn / tm;
    const T* in = (const T*)p.in;
    T* out = (T*)p.out;
    T v[16];
    float a[16];
    for (int y = 0; y < 4; ++y)
        for (int x = 0; x < 4; ++x) {
            bool inside = i + x < p.m && j + y < p.n;
            v[x + 4 * y] = inside ? in[b * p.bs + (i + x) * p.s0 + (j + y) * p.s1] : zero<T>();
            a[x + 4 * y] = fabsf(value(v[x + 4 * y]));
        }
    float res[32];
    int idx[32];
    for (int s = 0; s < 32; ++s) {
        int off = min(s, 89);
        float best = -1.0f;
        int bi = 0;
        for (int k = 0; k < 3; ++k) {
            const uint8_t* q = patterns + off * 8;
            float norm = a[q[0]] + a[q[1]] + a[4 + q[2]] + a[4 + q[3]] + a[8 + q[4]] + a[8 + q[5]] + a[12 + q[6]] +
                         a[12 + q[7]];
            if (best < norm) best = norm, bi = off * 8;
            off = min(off + 32, 89);
        }
        res[s] = best, idx[s] = bi;
    }
    for (int h = 16; h > 0; h >>= 1)
        for (int s = 0; s < h; ++s)
            if (res[s] < res[s + h]) res[s] = res[s + h], idx[s] = idx[s + h];
    for (int y = 0; y < 4; ++y)
        for (int x = 0; x < 4; ++x)
            if (i + x < p.m && j + y < p.n) {
                bool keep = patterns[idx[0] + 2 * y] == x || patterns[idx[0] + 2 * y + 1] == x;
                out[b * p.bs + (i + x) * p.s0 + (j + y) * p.s1] = keep ? v[x + 4 * y] : zero<T>();
            }
}

// Sets `*valid` (cleared before) to 1 when a group holds more than two nonzeros.
template <typename T> __device__ void prune_check(const Prune& p) {
    int64_t b, i, j;
    if (!prune_group(p, &b, &i, &j)) return;
    const T* in = (const T*)p.in;
    int nz = 0;
    for (int k = 0; k < 4; ++k) {
        int64_t pos = b * p.bs + i * p.s0 + (j + k) * p.s1;
        if (pos < p.sizes && value(in[pos]) != 0.0f) ++nz;
    }
    if (nz > 2) *(int*)p.out = 1;
}

extern "C" __global__ void clear_valid(int* valid) { *valid = 0; }

#define PRUNE(suffix, T)                                                                                               \
    extern "C" __global__ void prune_strip_##suffix(Prune p) { prune_strip<T>(p); }                                    \
    extern "C" __global__ void prune_tile_##suffix(Prune p) { prune_tile<T>(p); }                                      \
    extern "C" __global__ void prune_check_##suffix(Prune p) { prune_check<T>(p); }
PRUNE(i8, int8_t)
PRUNE(f16, __half)
PRUNE(bf16, __nv_bfloat16)
PRUNE(e4m3, __nv_fp8_e4m3)
PRUNE(e5m2, __nv_fp8_e5m2)

// D's activation in place, for D of the computation's type.
extern "C" __global__ void inplace_f32(uint64_t total, Layout d, float* p, int kind, float a, float b) {
    int64_t batch, r, c;
    if (!element(d, total, &batch, &r, &c)) return;
    float* e = p + offset(d, batch, r, c);
    *e = activate(*e, kind, a, b);
}

// rocSPARSELt's compressed 2:4 matrix (`compress_kernel` of projects/hipsparselt/library/src/hcc_detail/rocsparselt/
// src/spmm/rocsparselt_compress.cpp, ROCm 7.2.4): for each row i of the m x k operand (after its operation) and each
// group of 8 along k, the two values kept of each half (4 elements) at compressed columns k/2, and one metadata byte
// whose 2-bit fields hold the four values' positions in their halves (0xEE where a half keeps fewer). The values of
// all batches come first, then the metadata. An element counts as nonzero when any bit of `mask` is set in it (the
// sign bit is left out of floats: -0 is zero).
struct Compressed {
    int64_t m, k;                // the operand's rows and (dense) columns
    int64_t s0, s1, bs;          // the dense element (b, i, j): b bs + i s0 + j s1
    int64_t cs0, cs1, cbs;       // the compressed value (b, i, j/2): b cbs + i cs0 + (j/2) cs1
    int64_t ms0, mbs;            // the metadata byte (b, i, j/8): b mbs + i ms0 + j/8
    int64_t batches;
    unsigned mask;
};

template <typename U> __device__ bool group(const Compressed& c, int64_t* b, int64_t* i, int64_t* g) {
    uint64_t t = (uint64_t)blockIdx.x * blockDim.x + threadIdx.x;
    int64_t groups = c.k / 8;
    if (t >= (uint64_t)(c.batches * c.m * groups)) return false;
    *g = t % groups;
    *i = (t / groups) % c.m;
    *b = t / (groups * c.m);
    return true;
}

template <typename U> __device__ void compress(Compressed c, const U* in, U* out, unsigned char* meta) {
    int64_t b, i, g;
    if (!group<U>(c, &b, &i, &g)) return;
    U values[4] = {0, 0, 0, 0};
    unsigned char md = 0xEE;
    for (int t = 0; t < 2; t++) {
        int m_idx = 0;
        for (int k = 0; k < 4; k++) {
            U v = in[b * c.bs + i * c.s0 + (g * 8 + t * 4 + k) * c.s1];
            if (v & c.mask) {
                if (m_idx == 0 && k == 3) m_idx++;
                int midx = m_idx + t * 2;
                values[midx] = v;
                int shift = midx << 1;
                md = (md & ~(0x03 << shift)) | ((k & 0x03) << shift);
                m_idx++;
                if (m_idx > 1) break;
            }
        }
    }
    for (int q = 0; q < 4; q++) out[b * c.cbs + i * c.cs0 + (g * 4 + q) * c.cs1] = values[q];
    meta[b * c.mbs + i * c.ms0 + g] = md;
}

// The dense matrix of a compressed one: each group's kept values at their positions, zeros elsewhere.
template <typename U> __device__ void decompress(Compressed c, const U* in, const unsigned char* meta, U* out) {
    int64_t b, i, g;
    if (!group<U>(c, &b, &i, &g)) return;
    unsigned char md = meta[b * c.mbs + i * c.ms0 + g];
    U dense[8] = {0, 0, 0, 0, 0, 0, 0, 0};
    for (int q = 0; q < 4; q++) {
        U v = in[b * c.cbs + i * c.cs0 + (g * 4 + q) * c.cs1];
        int k = (md >> (2 * q)) & 3;
        if (v & c.mask) dense[(q / 2) * 4 + k] = v;
    }
    for (int j = 0; j < 8; j++) out[b * c.bs + i * c.s0 + (g * 8 + j) * c.s1] = dense[j];
}

extern "C" __global__ void compress_u8(Compressed c, const uint8_t* in, uint8_t* out, unsigned char* meta) {
    compress<uint8_t>(c, in, out, meta);
}
extern "C" __global__ void compress_u16(Compressed c, const uint16_t* in, uint16_t* out, unsigned char* meta) {
    compress<uint16_t>(c, in, out, meta);
}
extern "C" __global__ void decompress_u8(Compressed c, const uint8_t* in, const unsigned char* meta, uint8_t* out) {
    decompress<uint8_t>(c, in, meta, out);
}
extern "C" __global__ void decompress_u16(Compressed c, const uint16_t* in, const unsigned char* meta, uint16_t* out) {
    decompress<uint16_t>(c, in, meta, out);
}
