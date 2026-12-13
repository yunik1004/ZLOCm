// zlocm-rocblas's kernels: what rocBLAS computes and cuBLAS does not (or not for every type rocBLAS takes): the
// mixed-precision level-1 `_ex` functions but the reductions (those are blas.cu's) and haxpy, geam_ex's min-plus
// and plus-min products, the complex symmetric packed rank-1 update (cspr, zspr), syrk_ex's mixed-precision rank-k
// update, triangle copies and identities (gemmt, trtri), gemm_ex's batched copies of C to D, hgemm's scalars. Scalars come as a device pointer, or (when it is null) by value in a 16-byte Scalar.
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
template <> __device__ inline z cvt<z>(c v) { return {v.x, v.y}; }
template <> __device__ inline c cvt<c>(z v) { return {(float)v.x, (float)v.y}; }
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

// ---- geam_ex: D = min-plus or plus-min product of op(A) (m x k) and op(B) (k x n), with beta C ----
// As rocBLAS's geam_ex_source.hpp: the terms are alpha a and alpha b (0, A and B unread, when alpha is 0), beta C
// is 0 when beta is 0 (C unread); min-plus is fmin(beta C, fmin over p of the sums), starting from the type's
// largest value (half's infinity), plus-min beta C + the sum of the fmins: fmin ignores a NaN operand. With k = 0,
// or a host alpha of 0 for plus-min, D = beta C; with a host alpha of 0 for min-plus, D = min(beta C, 0) (a NaN kept).
__device__ inline float geam_min(float a, float b) { return fminf(a, b); }
__device__ inline double geam_min(double a, double b) { return fmin(a, b); }
__device__ inline h geam_min(h a, h b) { return __float2half(fminf(__half2float(a), __half2float(b))); }
template <typename T> __device__ inline T geam_max();
template <> __device__ inline float geam_max<float>() { return 3.402823466e+38f; }
template <> __device__ inline double geam_max<double>() { return 1.7976931348623158e+308; }
template <> __device__ inline h geam_max<h>() { return __ushort_as_half(0x7c00); }

template <typename T>
__device__ void geam_ex(int op, int ta, int tb, int64_t m, int64_t n, int64_t k, const T* alpha_d, Scalar alpha_h,
                        const T* A, int64_t lda, const T* B, int64_t ldb, const T* beta_d, Scalar beta_h, const T* C,
                        int64_t ldc, T* D, int64_t ldd) {
    T alpha = load_scalar(alpha_d, alpha_h), beta = load_scalar(beta_d, beta_h);
    const T zero = cvt<T>(0.f);
    const bool alpha_zero = !(alpha != zero), beta_zero = !(beta != zero), host_alpha = alpha_d == nullptr;
    GRID_LOOP(idx, m * n) {
        int64_t i = idx % m, j = idx / m;
        T dc = beta_zero ? zero : beta * C[i + j * ldc];
        T out;
        if (k == 0 || (host_alpha && alpha_zero && op == 1)) {
            out = dc;
        } else if (host_alpha && alpha_zero) {
            out = dc > zero ? zero : dc;
        } else if (op == 0) {
            T acc = geam_max<T>();
            for (int64_t p = 0; p < k; p++) {
                T a = alpha_zero ? zero : alpha * A[ta ? p + i * lda : i + p * lda];
                T bb = alpha_zero ? zero : alpha * B[tb ? j + p * ldb : p + j * ldb];
                acc = geam_min(a + bb, acc);
            }
            out = geam_min(dc, acc);
        } else {
            T acc = zero;
            for (int64_t p = 0; p < k; p++) {
                T a = alpha_zero ? zero : alpha * A[ta ? p + i * lda : i + p * lda];
                T bb = alpha_zero ? zero : alpha * B[tb ? j + p * ldb : p + j * ldb];
                acc = acc + geam_min(a, bb);
            }
            out = dc + acc;
        }
        D[i + j * ldd] = out;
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

// HERK_EX accumulates f32 complex inputs in f64 complex with real f64 scalars.
template <typename Tc>
__device__ void herk_ex(int upper, int trans, int64_t n, int64_t k, const d* alpha_d, Scalar alpha_h, const c* A,
                        int64_t offset_a, int64_t lda, int64_t stride_a, const d* beta_d, Scalar beta_h, Tc* C,
                        int64_t offset_c, int64_t ldc, int64_t stride_c, int64_t batches) {
    const d alpha = k != 0 ? load_scalar(alpha_d, alpha_h) : 0;
    const d beta = load_scalar(beta_d, beta_h);
    if (alpha == 0 && beta == 1) return;
    for (int64_t batch = blockIdx.y; batch < batches; batch += gridDim.y) {
        const c* a = alpha != 0 ? A + offset_a + batch * stride_a : nullptr;
        Tc* out = C + offset_c + batch * stride_c;
        GRID_LOOP(idx, n * n) {
            const int64_t i = idx % n, j = idx / n;
            if (upper ? i > j : i < j) continue;
            z result = {0, 0};
            if (alpha != 0) {
                z sum = {0, 0};
                for (int64_t p = 0; p < k; ++p) {
                    if (trans) {
                        sum = sum + conj(cvt<z>(a[p + i * lda])) * cvt<z>(a[p + j * lda]);
                    } else {
                        sum = sum + cvt<z>(a[i + p * lda]) * conj(cvt<z>(a[j + p * lda]));
                    }
                }
                result = {alpha * sum.x, alpha * sum.y};
            }
            if (beta != 0) {
                const z prior = cvt<z>(out[i + j * ldc]);
                result.x += beta * prior.x;
                if (i != j) result.y += beta * prior.y;
            }
            if (i == j) result.y = 0;
            out[i + j * ldc] = cvt<Tc>(result);
        }
    }
}

#define HERK_EX(Tc)                                                                                                 \
    extern "C" __global__ void herk_ex_##Tc(                                                                         \
        int upper, int trans, int64_t n, int64_t k, const d* ad, Scalar ah, const c* A, int64_t offset_a, int64_t lda, \
        int64_t stride_a, const d* bd, Scalar bh, Tc* C, int64_t offset_c, int64_t ldc, int64_t stride_c,              \
        int64_t batches) {                                                                                           \
        herk_ex<Tc>(upper, trans, n, k, ad, ah, A, offset_a, lda, stride_a, bd, bh, C, offset_c, ldc, stride_c, batches); \
    }
HERK_EX(c)
HERK_EX(z)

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


// ---- gemm_ex's C copied to D in the batched form, the matrices read from the arrays of pointers on the device ----
// `rows` rows of `width` bytes at each pitch; a block row per batch.
extern "C" __global__ void copy_batched_2d(const char* const* src, int64_t src_pitch, char* const* dst,
                                           int64_t dst_pitch, int64_t width, int64_t rows, int64_t batch) {
    const int64_t total = width * rows;
    for (int64_t k = blockIdx.y; k < batch; k += gridDim.y) {
        const char* sp = src[k];
        char* dp = dst[k];
        if (sp == dp)
            continue;
        GRID_LOOP(i, total) {
            const int64_t r = i / width, col = i % width;
            dp[r * dst_pitch + col] = sp[r * src_pitch + col];
        }
    }
}

// ---- batched operands between arrays of pointers and strided workspace, the arrays read on the device ----
// Batch k's rows x cols matrix of `bytes`-byte elements at array[k] (leading dimension ld; a vector: rows 1, ld its
// increment's magnitude) to or from rows x cols packed elements at ws + k * stride bytes; null pointers skipped.
template <typename T>
__device__ void gather_one(char* p, int64_t rows, int64_t ld, char* w, int64_t idx, int scatter) {
    const int64_t i = idx % rows, j = idx / rows;
    T* a = (T*)p + (i + j * ld);
    T* b = (T*)w + idx;
    if (scatter) *a = *b;
    else *b = *a;
}
extern "C" __global__ void batch_gather(char* const* array, int64_t batch, int64_t rows, int64_t cols, int64_t ld,
                                        int64_t bytes, char* ws, int64_t stride, int scatter) {
    for (int64_t k = blockIdx.y; k < batch; k += gridDim.y) {
        char* p = array[k];
        if (!p)
            continue;
        char* w = ws + k * stride;
        GRID_LOOP(idx, rows * cols) {
            switch (bytes) {
            case 1: gather_one<uint8_t>(p, rows, ld, w, idx, scatter); break;
            case 2: gather_one<uint16_t>(p, rows, ld, w, idx, scatter); break;
            case 4: gather_one<uint32_t>(p, rows, ld, w, idx, scatter); break;
            case 8: gather_one<uint64_t>(p, rows, ld, w, idx, scatter); break;
            default: // 16 bytes (double complex) as two halves, its alignment the caller's
                gather_one<uint64_t>(p, rows * 2, ld * 2, w, (idx % rows) * 2 + (idx / rows) * rows * 2, scatter);
                gather_one<uint64_t>(p, rows * 2, ld * 2, w, (idx % rows) * 2 + 1 + (idx / rows) * rows * 2, scatter);
                break;
            }
        }
    }
}

// hgemm's alpha and beta as single (its product accumulates in single precision): out[0] = alpha, out[1] = beta.
extern "C" __global__ void half_scalars(const h* alpha, const h* beta, float* out) {
    out[0] = __half2float(*alpha);
    out[1] = __half2float(*beta);
}
