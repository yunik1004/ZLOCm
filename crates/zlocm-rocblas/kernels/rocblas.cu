// zlocm-rocblas's kernels: what rocBLAS computes and cuBLAS does not (or not for every type rocBLAS takes): the
// mixed-precision level-1 `_ex` functions and their half / bfloat16 forms (haxpy, hdot, bfdot), geam_ex's min-plus
// and plus-min products, the complex symmetric packed rank-1 update (cspr, zspr), int8 GEMMs of shapes cuBLAS
// refuses, syrk_ex's mixed-precision rank-k update, triangle copies and identities (gemmt, trtri), and the
// numerics checks of ROCBLAS_CHECK_NUMERICS. Scalars come as a device pointer, or (when it is null) by value in a 16-byte Scalar.
// Vectors with a negative increment start at their last element, as BLAS's.

#include <cuda_bf16.h>
#include <cuda_fp16.h>
#include <stdint.h>

typedef __half h;
typedef __nv_bfloat16 b;
typedef float s;
typedef double d;
struct c {
    float x, y;
};
struct __align__(16) z {
    double x, y;
};

struct Scalar {
    unsigned long long lo, hi;
};

// ---- arithmetic in each execution type ----
__device__ inline c operator+(c a, c b2) { return {a.x + b2.x, a.y + b2.y}; }
__device__ inline c operator-(c a, c b2) { return {a.x - b2.x, a.y - b2.y}; }
__device__ inline c operator*(c a, c b2) { return {a.x * b2.x - a.y * b2.y, a.x * b2.y + a.y * b2.x}; }
__device__ inline z operator+(z a, z b2) { return {a.x + b2.x, a.y + b2.y}; }
__device__ inline z operator-(z a, z b2) { return {a.x - b2.x, a.y - b2.y}; }
__device__ inline z operator*(z a, z b2) { return {a.x * b2.x - a.y * b2.y, a.x * b2.y + a.y * b2.x}; }
__device__ inline float conj(float a) { return a; }
__device__ inline double conj(double a) { return a; }
__device__ inline h conj(h a) { return a; }
__device__ inline c conj(c a) { return {a.x, -a.y}; }
__device__ inline z conj(z a) { return {a.x, -a.y}; }
__device__ inline float abs2(float a) { return a * a; }
__device__ inline double abs2(double a) { return a * a; }

// ---- conversions: cvt<To>(from) ----
template <typename To> __device__ inline To cvt(h v);
template <typename To> __device__ inline To cvt(b v);
template <typename To> __device__ inline To cvt(float v);
template <typename To> __device__ inline To cvt(double v);
template <typename To> __device__ inline To cvt(c v);
template <typename To> __device__ inline To cvt(z v);

template <> __device__ inline h cvt<h>(h v) { return v; }
template <> __device__ inline float cvt<float>(h v) { return __half2float(v); }
template <> __device__ inline double cvt<double>(h v) { return __half2float(v); }
template <> __device__ inline float cvt<float>(b v) { return __bfloat162float(v); }
template <> __device__ inline double cvt<double>(b v) { return __bfloat162float(v); }
template <> __device__ inline h cvt<h>(float v) { return __float2half(v); }
template <> __device__ inline b cvt<b>(float v) { return __float2bfloat16(v); }
template <> __device__ inline float cvt<float>(float v) { return v; }
template <> __device__ inline double cvt<double>(float v) { return v; }
template <> __device__ inline c cvt<c>(float v) { return {v, 0.f}; }
template <> __device__ inline z cvt<z>(float v) { return {v, 0.}; }
template <> __device__ inline float cvt<float>(double v) { return (float)v; }
template <> __device__ inline double cvt<double>(double v) { return v; }
template <> __device__ inline z cvt<z>(double v) { return {v, 0.}; }
template <> __device__ inline c cvt<c>(c v) { return v; }
template <> __device__ inline z cvt<z>(z v) { return v; }

template <typename T> __device__ inline T load_scalar(const T* dev, Scalar host) {
    return dev ? *dev : *reinterpret_cast<const T*>(&host);
}

__device__ inline int64_t start(int64_t n, int64_t inc) { return inc < 0 ? (1 - n) * inc : 0; }

#define GRID_LOOP(i, n) for (int64_t i = blockIdx.x * (int64_t)blockDim.x + threadIdx.x; i < (n); i += (int64_t)blockDim.x * gridDim.x)

// ---- axpy_ex: y = alpha x + y ----
template <typename Ta, typename Tx, typename Ty, typename Te>
__device__ void axpy(int64_t n, const Ta* alpha_d, Scalar alpha_h, const Tx* x, int64_t incx, Ty* y, int64_t incy) {
    Te a = cvt<Te>(load_scalar(alpha_d, alpha_h));
    int64_t x0 = start(n, incx), y0 = start(n, incy);
    GRID_LOOP(i, n) {
        Ty& yi = y[y0 + i * incy];
        yi = cvt<Ty>(a * cvt<Te>(x[x0 + i * incx]) + cvt<Te>(yi));
    }
}
#define AXPY(Ta, Tx, Ty, Te)                                                                                        \
    extern "C" __global__ void axpy_##Ta##_##Tx##_##Ty##_##Te(int64_t n, const Ta* ad, Scalar ah, const Tx* x,      \
                                                              int64_t incx, Ty* y, int64_t incy) {                  \
        axpy<Ta, Tx, Ty, Te>(n, ad, ah, x, incx, y, incy);                                                          \
    }
// (alpha, x, y, execution) as rocBLAS's axpy_ex takes them, h for f16, b for bf16, s, d, c, z.
AXPY(h, h, h, s)
AXPY(s, h, h, s)
AXPY(b, b, b, s)
AXPY(s, b, b, s)
AXPY(h, h, h, h)
AXPY(s, s, s, s)
AXPY(d, d, d, d)
AXPY(c, c, c, c)
AXPY(z, z, z, z)

// ---- scal_ex: x = alpha x ----
template <typename Ta, typename Tx, typename Te>
__device__ void scal(int64_t n, const Ta* alpha_d, Scalar alpha_h, Tx* x, int64_t incx) {
    Te a = cvt<Te>(load_scalar(alpha_d, alpha_h));
    GRID_LOOP(i, n) {
        Tx& xi = x[i * incx];
        xi = cvt<Tx>(a * cvt<Te>(xi));
    }
}
#define SCAL(Ta, Tx, Te)                                                                                            \
    extern "C" __global__ void scal_##Ta##_##Tx##_##Te(int64_t n, const Ta* ad, Scalar ah, Tx* x, int64_t incx) {  \
        scal<Ta, Tx, Te>(n, ad, ah, x, incx);                                                                       \
    }
SCAL(h, h, s)
SCAL(s, h, s)
SCAL(h, h, h)
SCAL(b, b, s)
SCAL(s, b, s)
SCAL(s, s, s)
SCAL(d, d, d)
SCAL(c, c, c)
SCAL(z, z, z)
SCAL(s, c, c)
SCAL(d, z, z)

// ---- rot_ex: x = c x + s y, y = c y - conj(s) x ----
template <typename Tx, typename Tcs, typename Te>
__device__ void rot(int64_t n, Tx* x, int64_t incx, Tx* y, int64_t incy, const Tcs* c_d, Scalar c_h, const Tcs* s_d,
                    Scalar s_h) {
    Te cc = cvt<Te>(load_scalar(c_d, c_h)), ss = cvt<Te>(load_scalar(s_d, s_h));
    int64_t x0 = start(n, incx), y0 = start(n, incy);
    GRID_LOOP(i, n) {
        Tx& xi = x[x0 + i * incx];
        Tx& yi = y[y0 + i * incy];
        Te tx = cvt<Te>(xi), ty = cvt<Te>(yi);
        xi = cvt<Tx>(cc * tx + ss * ty);
        yi = cvt<Tx>(cc * ty - conj(ss) * tx);
    }
}
#define ROT(Tx, Tcs, Te)                                                                                            \
    extern "C" __global__ void rot_##Tx##_##Tcs##_##Te(int64_t n, Tx* x, int64_t incx, Tx* y, int64_t incy,        \
                                                       const Tcs* cd, Scalar ch, const Tcs* sd, Scalar sh) {        \
        rot<Tx, Tcs, Te>(n, x, incx, y, incy, cd, ch, sd, sh);                                                      \
    }
ROT(b, b, s)
ROT(h, h, s)
ROT(s, s, s)
ROT(d, d, d)
ROT(c, c, c)
ROT(c, s, c)
ROT(z, z, z)
ROT(z, d, z)

// ---- reductions: one block of 1024 threads ----
template <typename T> __device__ inline T zero();
template <> __device__ inline h zero<h>() { return __float2half(0.f); }
template <> __device__ inline float zero<float>() { return 0.f; }
template <> __device__ inline double zero<double>() { return 0.; }
template <> __device__ inline c zero<c>() { return {0.f, 0.f}; }
template <> __device__ inline z zero<z>() { return {0., 0.}; }

template <typename Te> __device__ Te block_sum(Te v) {
    __shared__ unsigned char raw[1024 * sizeof(Te)];
    Te* buf = reinterpret_cast<Te*>(raw);
    buf[threadIdx.x] = v;
    __syncthreads();
    for (unsigned w = blockDim.x / 2; w > 0; w /= 2) {
        if (threadIdx.x < w) buf[threadIdx.x] = buf[threadIdx.x] + buf[threadIdx.x + w];
        __syncthreads();
    }
    return buf[0];
}

// dot_ex / dotc_ex: result = sum x_i y_i (x conjugated with conj_x).
template <typename Tx, typename Tr, typename Te>
__device__ void dot(int64_t n, const Tx* x, int64_t incx, const Tx* y, int64_t incy, Tr* result, int conj_x) {
    Te acc = zero<Te>();
    int64_t x0 = start(n, incx), y0 = start(n, incy);
    for (int64_t i = threadIdx.x; i < n; i += blockDim.x) {
        Te xi = cvt<Te>(x[x0 + i * incx]);
        if (conj_x) xi = conj(xi);
        acc = acc + xi * cvt<Te>(y[y0 + i * incy]);
    }
    Te sum = block_sum(acc);
    if (threadIdx.x == 0) *result = cvt<Tr>(sum);
}
#define DOT(Tx, Tr, Te)                                                                                             \
    extern "C" __global__ void dot_##Tx##_##Tr##_##Te(int64_t n, const Tx* x, int64_t incx, const Tx* y,           \
                                                      int64_t incy, Tr* result, int conj_x) {                       \
        dot<Tx, Tr, Te>(n, x, incx, y, incy, result, conj_x);                                                       \
    }
DOT(h, h, h)
DOT(b, b, s)
DOT(h, h, s)
DOT(s, s, s)
DOT(d, d, d)
DOT(c, c, c)
DOT(z, z, z)
DOT(s, d, d)

// nrm2_ex: result = sqrt(sum |x_i|^2), squares summed in the execution type.
template <typename Te> __device__ inline Te sq(h v) { return cvt<Te>(v) * cvt<Te>(v); }
template <typename Te> __device__ inline Te sq(b v) { return cvt<Te>(v) * cvt<Te>(v); }
template <typename Te> __device__ inline Te sq(float v) { return cvt<Te>(v) * cvt<Te>(v); }
template <typename Te> __device__ inline Te sq(double v) { return cvt<Te>(v) * cvt<Te>(v); }
template <typename Te> __device__ inline Te sq(c v) { return cvt<Te>(v.x) * cvt<Te>(v.x) + cvt<Te>(v.y) * cvt<Te>(v.y); }
template <typename Te> __device__ inline Te sq(z v) { return cvt<Te>(v.x) * cvt<Te>(v.x) + cvt<Te>(v.y) * cvt<Te>(v.y); }

template <typename Tx, typename Tr, typename Te>
__device__ void nrm2(int64_t n, const Tx* x, int64_t incx, Tr* result) {
    Te acc = zero<Te>();
    if (incx > 0)
        for (int64_t i = threadIdx.x; i < n; i += blockDim.x) acc = acc + sq<Te>(x[i * incx]);
    Te sum = block_sum(acc);
    if (threadIdx.x == 0) *result = cvt<Tr>(sqrt(sum));
}
#define NRM2(Tx, Tr, Te)                                                                                            \
    extern "C" __global__ void nrm2_##Tx##_##Tr##_##Te(int64_t n, const Tx* x, int64_t incx, Tr* result) {         \
        nrm2<Tx, Tr, Te>(n, x, incx, result);                                                                       \
    }
NRM2(h, h, s)
NRM2(b, b, s)
NRM2(s, s, s)
NRM2(d, d, d)
NRM2(c, s, s)
NRM2(z, d, d)

// ---- geam_ex: D = min-plus or plus-min product of op(A) (m x k) and op(B) (k x n), with beta C ----
template <typename T>
__device__ void geam_ex(int op, int ta, int tb, int64_t m, int64_t n, int64_t k, const T* alpha_d, Scalar alpha_h,
                        const T* A, int64_t lda, const T* B, int64_t ldb, const T* beta_d, Scalar beta_h, const T* C,
                        int64_t ldc, T* D, int64_t ldd) {
    T alpha = load_scalar(alpha_d, alpha_h), beta = load_scalar(beta_d, beta_h);
    GRID_LOOP(idx, m * n) {
        int64_t i = idx % m, j = idx / m;
        T acc = beta * C[i + j * ldc];
        for (int64_t p = 0; p < k; p++) {
            T a = A[ta ? p + i * lda : i + p * lda];
            T bb = B[tb ? j + p * ldb : p + j * ldb];
            if (op == 0) {
                T v = alpha * (a + bb);
                acc = v < acc ? v : acc;
            } else {
                T x = alpha * a, y = alpha * bb;
                acc = acc + (x < y ? x : y);
            }
        }
        D[i + j * ldd] = acc;
    }
}
#define GEAM_EX(T)                                                                                                  \
    extern "C" __global__ void geam_ex_##T(int op, int ta, int tb, int64_t m, int64_t n, int64_t k, const T* ad,    \
                                           Scalar ah, const T* A, int64_t lda, const T* B, int64_t ldb,             \
                                           const T* bd, Scalar bh, const T* C, int64_t ldc, T* D, int64_t ldd) {    \
        geam_ex<T>(op, ta, tb, m, n, k, ad, ah, A, lda, B, ldb, bd, bh, C, ldc, D, ldd);                            \
    }
GEAM_EX(h)
GEAM_EX(s)
GEAM_EX(d)

// ---- spr for complex: A += alpha x x^T, A symmetric and packed ----
template <typename T>
__device__ void spr(int upper, int64_t n, const T* alpha_d, Scalar alpha_h, const T* x, int64_t incx, T* AP) {
    T alpha = load_scalar(alpha_d, alpha_h);
    int64_t x0 = start(n, incx);
    GRID_LOOP(idx, n * n) {
        int64_t i = idx % n, j = idx / n;
        if (upper ? i <= j : i >= j) {
            int64_t p = upper ? i + j * (j + 1) / 2 : i + (2 * n - j - 1) * j / 2;
            AP[p] = AP[p] + alpha * x[x0 + i * incx] * x[x0 + j * incx];
        }
    }
}
extern "C" __global__ void spr_c(int upper, int64_t n, const c* ad, Scalar ah, const c* x, int64_t incx, c* AP) {
    spr<c>(upper, n, ad, ah, x, incx, AP);
}
extern "C" __global__ void spr_z(int upper, int64_t n, const z* ad, Scalar ah, const z* x, int64_t incx, z* AP) {
    spr<z>(upper, n, ad, ah, x, incx, AP);
}

// ---- int8 GEMM: C = alpha op(A) op(B) + beta C, i8 inputs, i32 output and scalars; A, B, C batch-strided or
// arrays of pointers (when the array is not null) ----
extern "C" __global__ void gemm_i8(int ta, int tb, int64_t m, int64_t n, int64_t k, const int32_t* alpha_d,
                                   Scalar alpha_h, const int8_t* A, const int8_t* const* As, int64_t lda,
                                   int64_t sa, const int8_t* B, const int8_t* const* Bs, int64_t ldb, int64_t sb,
                                   const int32_t* beta_d, Scalar beta_h, int32_t* C, int32_t* const* Cs, int64_t ldc,
                                   int64_t sc) {
    int32_t alpha = load_scalar(alpha_d, alpha_h), beta = load_scalar(beta_d, beta_h);
    int64_t batch = blockIdx.y;
    const int8_t* a = As ? As[batch] : A + batch * sa;
    const int8_t* bm = Bs ? Bs[batch] : B + batch * sb;
    int32_t* cm = Cs ? Cs[batch] : C + batch * sc;
    GRID_LOOP(idx, m * n) {
        int64_t i = idx % m, j = idx / m;
        int32_t acc = 0;
        for (int64_t p = 0; p < k; p++)
            acc += int32_t(a[ta ? p + i * lda : i + p * lda]) * int32_t(bm[tb ? j + p * ldb : p + j * ldb]);
        int32_t* out = &cm[i + j * ldc];
        *out = alpha * acc + (beta ? beta * *out : 0);
    }
}

// ---- syrk_ex: the uplo triangle of C = alpha op(A) op(A)^T + beta C, op(A) n x k, summed in Te ----
template <typename Ta, typename Tc, typename Te>
__device__ void syrk_ex(int upper, int trans, int64_t n, int64_t k, const Te* alpha_d, Scalar alpha_h, const Ta* A,
                        int64_t lda, const Te* beta_d, Scalar beta_h, Tc* C, int64_t ldc) {
    Te alpha = load_scalar(alpha_d, alpha_h), beta = load_scalar(beta_d, beta_h);
    GRID_LOOP(idx, n * n) {
        int64_t i = idx % n, j = idx / n;
        if (upper ? i > j : i < j) continue;
        Te acc = 0;
        for (int64_t p = 0; p < k; p++) {
            Te ai = cvt<Te>(trans ? A[p + i * lda] : A[i + p * lda]);
            Te aj = cvt<Te>(trans ? A[p + j * lda] : A[j + p * lda]);
            acc = acc + ai * aj;
        }
        Te r = alpha * acc;
        if (beta != Te(0)) r = r + beta * cvt<Te>(C[i + j * ldc]);
        C[i + j * ldc] = cvt<Tc>(r);
    }
}
#define SYRK_EX(Ta, Tc, Te)                                                                                         \
    extern "C" __global__ void syrk_ex_##Ta##_##Tc##_##Te(int upper, int trans, int64_t n, int64_t k, const Te* ad, \
                                                          Scalar ah, const Ta* A, int64_t lda, const Te* bd,        \
                                                          Scalar bh, Tc* C, int64_t ldc) {                          \
        syrk_ex<Ta, Tc, Te>(upper, trans, n, k, ad, ah, A, lda, bd, bh, C, ldc);                                    \
    }
SYRK_EX(b, b, s)
SYRK_EX(b, s, s)
SYRK_EX(h, h, s)
SYRK_EX(h, s, s)
SYRK_EX(s, s, d)
SYRK_EX(s, d, d)

// ---- triangles and identities of n x n matrices of `bytes`-byte elements ----
template <typename E>
__device__ void copy_tri(int upper, int64_t n, const E* src, int64_t lds, E* dst, int64_t ldd) {
    GRID_LOOP(idx, n * n) {
        int64_t i = idx % n, j = idx / n;
        if (upper ? i <= j : i >= j) dst[i + j * ldd] = src[i + j * lds];
    }
}
extern "C" __global__ void copy_triangle(int upper, int bytes, int64_t n, const void* src, int64_t lds, void* dst,
                                         int64_t ldd) {
    switch (bytes) {
    case 4: copy_tri(upper, n, (const float*)src, lds, (float*)dst, ldd); break;
    case 8: copy_tri(upper, n, (const double*)src, lds, (double*)dst, ldd); break;
    case 16: copy_tri(upper, n, (const z*)src, lds, (z*)dst, ldd); break;
    default: copy_tri(upper, n, (const h*)src, lds, (h*)dst, ldd); break;
    }
}

// The identity in an n x n matrix of type s, d, c or z (kind 0 to 3).
extern "C" __global__ void identity(int kind, int64_t n, void* w, int64_t ldw) {
    GRID_LOOP(idx, n * n) {
        int64_t i = idx % n, j = idx / n;
        double one = i == j ? 1. : 0.;
        switch (kind) {
        case 0: ((float*)w)[i + j * ldw] = (float)one; break;
        case 1: ((double*)w)[i + j * ldw] = one; break;
        case 2: ((c*)w)[i + j * ldw] = {(float)one, 0.f}; break;
        default: ((z*)w)[i + j * ldw] = {one, 0.}; break;
        }
    }
}

// ---- numerics: flags[0..3] |= has NaN, Inf, zero, denormal over a rows x cols matrix (a vector: rows 1,
// ld its increment) ----
__device__ inline void classify(double re, double tiny, unsigned* flags) {
    if (isnan(re)) atomicOr(&flags[0], 1u);
    else if (isinf(re)) atomicOr(&flags[1], 1u);
    else if (re == 0.) atomicOr(&flags[2], 1u);
    else if (fabs(re) < tiny) atomicOr(&flags[3], 1u);
}
template <typename T> __device__ inline void parts(T v, double* re, double* im);
template <> __device__ inline void parts(h v, double* re, double* im) { *re = __half2float(v); *im = 0.; }
template <> __device__ inline void parts(b v, double* re, double* im) { *re = __bfloat162float(v); *im = 0.; }
template <> __device__ inline void parts(float v, double* re, double* im) { *re = v; *im = 0.; }
template <> __device__ inline void parts(double v, double* re, double* im) { *re = v; *im = 0.; }
template <> __device__ inline void parts(c v, double* re, double* im) { *re = v.x; *im = v.y; }
template <> __device__ inline void parts(z v, double* re, double* im) { *re = v.x; *im = v.y; }

template <typename T>
__device__ void numerics(int64_t rows, int64_t cols, const T* p, int64_t ld, int64_t inc, double tiny,
                         unsigned* flags) {
    GRID_LOOP(idx, rows * cols) {
        int64_t i = idx % rows, j = idx / rows;
        double re, im;
        parts(p[i * inc + j * ld], &re, &im);
        classify(re, tiny, flags);
        if (im != 0.) classify(im, tiny, flags);
    }
}
#define NUMERICS(T, TINY)                                                                                           \
    extern "C" __global__ void numerics_##T(int64_t rows, int64_t cols, const T* p, int64_t ld, int64_t inc,       \
                                            unsigned* flags) {                                                      \
        numerics<T>(rows, cols, p, ld, inc, TINY, flags);                                                           \
    }
NUMERICS(h, 6.103515625e-05)
NUMERICS(b, 1.1754943508222875e-38)
NUMERICS(s, 1.1754943508222875e-38)
NUMERICS(d, 2.2250738585072014e-308)
NUMERICS(c, 1.1754943508222875e-38)
NUMERICS(z, 2.2250738585072014e-308)
