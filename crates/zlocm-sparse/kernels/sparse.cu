// zlocm-sparse's kernels: what hipSPARSE has and cuSPARSE 12 does not (sparse level 1, dense and HYB conversions,
// sparse sums, zero pivots, gemmi), and the helpers of the functions built on cuSPARSE (scans, COO array-of-structures
// indices). Each template is instantiated for float (s), double (d), float2 (c) and double2 (z), as `NAME_s` ...
// A scalar comes as a device pointer, used when not null (device pointer mode), and a value (host pointer mode).
#include <cuComplex.h>
#include <climits>
#include <stdint.h>

namespace {

__device__ inline float mul(float a, float b) { return a * b; }
__device__ inline double mul(double a, double b) { return a * b; }
__device__ inline float2 mul(float2 a, float2 b) { return cuCmulf(a, b); }
__device__ inline double2 mul(double2 a, double2 b) { return cuCmul(a, b); }
__device__ inline float add(float a, float b) { return a + b; }
__device__ inline double add(double a, double b) { return a + b; }
__device__ inline float2 add(float2 a, float2 b) { return cuCaddf(a, b); }
__device__ inline double2 add(double2 a, double2 b) { return cuCadd(a, b); }
__device__ inline float conj(float a) { return a; }
__device__ inline double conj(double a) { return a; }
__device__ inline float2 conj(float2 a) { return cuConjf(a); }
__device__ inline double2 conj(double2 a) { return cuConj(a); }
template <class T> __device__ inline T zero() { return T{}; }
__device__ inline bool is_zero(float a) { return a == 0.0f; }
__device__ inline bool is_zero(double a) { return a == 0.0; }
__device__ inline bool is_zero(float2 a) { return a.x == 0.0f && a.y == 0.0f; }
__device__ inline bool is_zero(double2 a) { return a.x == 0.0 && a.y == 0.0; }

template <class T> __device__ inline T scalar(const T *dev, T host) { return dev ? *dev : host; }

__device__ inline unsigned long long gid() { return blockIdx.x * (unsigned long long)blockDim.x + threadIdx.x; }

// y[ind[i] - base] += alpha * x[i]
template <class T>
__device__ void axpyi(int nnz, const T *alpha_d, T alpha_h, const T *x, const int *ind, T *y, int base) {
    unsigned long long i = gid();
    if (i >= (unsigned long long)nnz) return;
    T a = scalar(alpha_d, alpha_h);
    int j = ind[i] - base;
    y[j] = add(y[j], mul(a, x[i]));
}

// x[i] = y[ind[i] - base], and y[ind[i] - base] = 0 when zero is set.
template <class T> __device__ void gthr(int nnz, T *y, T *x, const int *ind, int base, int zero_y) {
    unsigned long long i = gid();
    if (i >= (unsigned long long)nnz) return;
    int j = ind[i] - base;
    x[i] = y[j];
    if (zero_y) y[j] = zero<T>();
}

// y[ind[i] - base] = x[i]
template <class T> __device__ void sctr(int nnz, const T *x, const int *ind, T *y, int base) {
    unsigned long long i = gid();
    if (i >= (unsigned long long)nnz) return;
    y[ind[i] - base] = x[i];
}

// Givens rotation of the sparse x and the dense y.
template <class T>
__device__ void roti(int nnz, T *x, const int *ind, T *y, const T *c_d, T c_h, const T *s_d, T s_h, int base) {
    unsigned long long i = gid();
    if (i >= (unsigned long long)nnz) return;
    T c = scalar(c_d, c_h), s = scalar(s_d, s_h);
    int j = ind[i] - base;
    T xi = x[i], yj = y[j];
    x[i] = c * xi + s * yj;
    y[j] = c * yj - s * xi;
}

// *result = sum of (conj) x[i] * y[ind[i] - base]: one block of 256 threads.
template <class T> __device__ void doti(int nnz, const T *x, const int *ind, const T *y, int base, int cj, T *result) {
    __shared__ T part[256];
    T acc = zero<T>();
    for (int i = threadIdx.x; i < nnz; i += blockDim.x) {
        T xi = cj ? conj(x[i]) : x[i];
        acc = add(acc, mul(xi, y[ind[i] - base]));
    }
    part[threadIdx.x] = acc;
    __syncthreads();
    for (int s = blockDim.x / 2; s > 0; s /= 2) {
        if (threadIdx.x < s) part[threadIdx.x] = add(part[threadIdx.x], part[threadIdx.x + s]);
        __syncthreads();
    }
    if (threadIdx.x == 0) *result = part[0];
}

// Column-major m x n A = 0.
template <class T> __device__ void zero_dense(int m, int n, T *A, long long ld) {
    unsigned long long t = gid();
    if (t >= (unsigned long long)m * n) return;
    long long i = t % m, j = t / m;
    A[i + j * ld] = zero<T>();
}

// The compressed lines (rows of CSR, columns of CSC) into the zeroed column-major A: line l's entry with index k goes
// to A[l + k * ld] (rows, csr) or A[k + l * ld] (columns, csc).
template <class T>
__device__ void compressed2dense(int lines, const T *val, const int *ptr, const int *ind, int base, T *A, long long ld,
                                 int csc) {
    unsigned long long l = gid();
    if (l >= (unsigned long long)lines) return;
    for (int p = ptr[l] - base; p < ptr[l + 1] - base; p++) {
        long long k = ind[p] - base;
        if (csc)
            A[k + (long long)l * ld] = val[p];
        else
            A[(long long)l + k * ld] = val[p];
    }
}

// The nonzeros of each line (row of csr, column of csc) of the column-major m x n A, in order, at the line's offset
// ptr[l] - base.
template <class T>
__device__ void dense2compressed(int m, int n, const T *A, long long ld, const int *ptr, int base, T *val, int *ind,
                                 int csc) {
    unsigned long long l = gid();
    int lines = csc ? n : m, len = csc ? m : n;
    if (l >= (unsigned long long)lines) return;
    int p = ptr[l] - base;
    for (int k = 0; k < len; k++) {
        T a = csc ? A[k + (long long)l * ld] : A[(long long)l + k * ld];
        if (!is_zero(a)) {
            val[p] = a;
            ind[p] = k + base;
            p++;
        }
    }
}

// C = alpha * A * B + beta * C, dense column-major A (m x k), CSC B (k x n, zero-based), dense C (m x n).
template <class T>
__device__ void gemmi(int m, int n, const T *alpha_d, T alpha_h, const T *A, long long lda, const T *val,
                      const int *colptr, const int *rowind, const T *beta_d, T beta_h, T *C, long long ldc) {
    unsigned long long t = gid();
    if (t >= (unsigned long long)m * n) return;
    long long i = t % m, j = t / m;
    T alpha = scalar(alpha_d, alpha_h), beta = scalar(beta_d, beta_h);
    T acc = zero<T>();
    for (int p = colptr[j]; p < colptr[j + 1]; p++) acc = add(acc, mul(A[i + (long long)rowind[p] * lda], val[p]));
    T c = is_zero(beta) ? zero<T>() : mul(beta, C[i + j * ldc]);
    C[i + j * ldc] = add(c, mul(alpha, acc));
}

// The first row of the CSR matrix whose diagonal is missing or zero, in the matrix's index base, kept as the minimum
// of *pivot (which starts at INT_MAX). Not run for a unit diagonal, which has no pivots.
template <class T>
__device__ void zero_pivot(int m, const int *rowptr, const int *colind, const T *val, int base, int *pivot) {
    unsigned long long i = gid();
    if (i >= (unsigned long long)m) return;
    bool found = false;
    for (int p = rowptr[i] - base; p < rowptr[i + 1] - base; p++) {
        if (colind[p] - base == (int)i) {
            found = !is_zero(val[p]);
            break;
        }
    }
    if (!found) atomicMin(pivot, (int)i + base);
}

// HYB from CSR: each row's first `width` entries to the ELL part (column-major m x width, padded with column -1),
// the rest to the COO part at the row's offset coo_ptr[i] (zero-based, every index zero-based).
template <class T>
__device__ void csr2hyb(int m, int width, const T *val, const int *rowptr, const int *colind, int base, T *ell_val,
                        int *ell_col, const int *coo_ptr, T *coo_val, int *coo_row, int *coo_col) {
    unsigned long long i = gid();
    if (i >= (unsigned long long)m) return;
    int start = rowptr[i] - base, end = rowptr[i + 1] - base, q = coo_ptr[i];
    for (int k = 0; k < width; k++) {
        long long e = (long long)k * m + i;
        if (start + k < end) {
            ell_val[e] = val[start + k];
            ell_col[e] = colind[start + k] - base;
        } else {
            ell_val[e] = zero<T>();
            ell_col[e] = -1;
        }
    }
    for (int p = start + width; p < end; p++, q++) {
        coo_val[q] = val[p];
        coo_row[q] = (int)i;
        coo_col[q] = colind[p] - base;
    }
}

// Each HYB row's entry count, to rowptr's place i + 1.
__device__ void hyb_count_rows(int m, int width, const int *ell_col, const int *coo_ptr, int *count) {
    unsigned long long i = gid();
    if (i >= (unsigned long long)m) return;
    int c = coo_ptr[i + 1] - coo_ptr[i];
    for (int k = 0; k < width; k++) c += ell_col[(long long)k * m + i] >= 0;
    count[i] = c;
}

// HYB to CSR: each row's ELL entries then its COO entries, at rowptr[i] - base.
template <class T>
__device__ void hyb2csr(int m, int width, const T *ell_val, const int *ell_col, const int *coo_ptr, const T *coo_val,
                        const int *coo_col, int base, const int *rowptr, T *val, int *colind) {
    unsigned long long i = gid();
    if (i >= (unsigned long long)m) return;
    int p = rowptr[i] - base;
    for (int k = 0; k < width; k++) {
        long long e = (long long)k * m + i;
        if (ell_col[e] >= 0) {
            val[p] = ell_val[e];
            colind[p++] = ell_col[e] + base;
        }
    }
    for (int q = coo_ptr[i]; q < coo_ptr[i + 1]; q++) {
        val[p] = coo_val[q];
        colind[p++] = coo_col[q] + base;
    }
}

// y = alpha * A * x + beta * y for HYB A.
template <class T>
__device__ void hybmv(int m, int width, const T *alpha_d, T alpha_h, const T *ell_val, const int *ell_col,
                      const int *coo_ptr, const T *coo_val, const int *coo_col, const T *x, const T *beta_d, T beta_h,
                      T *y) {
    unsigned long long i = gid();
    if (i >= (unsigned long long)m) return;
    T alpha = scalar(alpha_d, alpha_h), beta = scalar(beta_d, beta_h);
    T acc = zero<T>();
    for (int k = 0; k < width; k++) {
        long long e = (long long)k * m + i;
        if (ell_col[e] >= 0) acc = add(acc, mul(ell_val[e], x[ell_col[e]]));
    }
    for (int q = coo_ptr[i]; q < coo_ptr[i + 1]; q++) acc = add(acc, mul(coo_val[q], x[coo_col[q]]));
    T c = is_zero(beta) ? zero<T>() : mul(beta, y[i]);
    y[i] = add(c, mul(alpha, acc));
}

// The number of distinct columns of row i of A + B (sorted rows), to count[i].
__device__ void geam_count_rows(int m, const int *rpa, const int *cia, int ba, const int *rpb, const int *cib, int bb,
                           int *count) {
    unsigned long long i = gid();
    if (i >= (unsigned long long)m) return;
    int p = rpa[i] - ba, pe = rpa[i + 1] - ba, q = rpb[i] - bb, qe = rpb[i + 1] - bb, c = 0;
    while (p < pe || q < qe) {
        int a = p < pe ? cia[p] - ba : INT_MAX, b = q < qe ? cib[q] - bb : INT_MAX;
        if (a <= b) p++;
        if (b <= a) q++;
        c++;
    }
    count[i] = c;
}

// C = alpha * A + beta * B on C's pattern from geam_count: the sorted merge of each row. A null value array (with
// structure only) is skipped.
template <class T>
__device__ void geam(int m, const T *alpha_d, T alpha_h, const T *va, const int *rpa, const int *cia, int ba,
                     const T *beta_d, T beta_h, const T *vb, const int *rpb, const int *cib, int bb, T *vc,
                     const int *rpc, int *cic, int bc) {
    unsigned long long i = gid();
    if (i >= (unsigned long long)m) return;
    T alpha = scalar(alpha_d, alpha_h), beta = scalar(beta_d, beta_h);
    int p = rpa[i] - ba, pe = rpa[i + 1] - ba, q = rpb[i] - bb, qe = rpb[i + 1] - bb, r = rpc[i] - bc;
    while (p < pe || q < qe) {
        int a = p < pe ? cia[p] - ba : INT_MAX, b = q < qe ? cib[q] - bb : INT_MAX;
        T v = zero<T>();
        int col = a < b ? a : b;
        if (a == col) {
            if (vc) v = add(v, mul(alpha, va[p]));
            p++;
        }
        if (b == col) {
            if (vc) v = add(v, mul(beta, vb[q]));
            q++;
        }
        if (vc) vc[r] = v;
        cic[r++] = col + bc;
    }
}

template <class T> __device__ void fill(unsigned long long n, T *x, T v) {
    unsigned long long i = gid();
    if (i < n) x[i] = v;
}

} // namespace

// out[i] = base + sum of in[0..i) for i in 0..=n, by one block of 1024 threads; *total, when not null, the sum.
extern "C" __global__ void exclusive_scan(int n, const int *in, int *out, int base, int *total) {
    __shared__ int part[1024];
    __shared__ int carry;
    if (threadIdx.x == 0) carry = base;
    __syncthreads();
    for (int start = 0; start < n; start += 1024) {
        int i = start + threadIdx.x;
        int v = i < n ? in[i] : 0;
        part[threadIdx.x] = v;
        __syncthreads();
        for (int s = 1; s < 1024; s *= 2) {
            int t = threadIdx.x >= s ? part[threadIdx.x - s] : 0;
            __syncthreads();
            part[threadIdx.x] += t;
            __syncthreads();
        }
        if (i < n) out[i] = carry + part[threadIdx.x] - v;
        __syncthreads();
        if (threadIdx.x == 1023) carry += part[1023];
        __syncthreads();
    }
    if (threadIdx.x == 0) {
        out[n] = carry;
        if (total) *total = carry - base;
    }
}

// The entry count of each row of CSR (ptr[i + 1] - ptr[i]) beyond `width`, to count[i].
extern "C" __global__ void row_excess(int m, const int *ptr, int width, int *count) {
    unsigned long long i = gid();
    if (i < (unsigned long long)m) count[i] = max(ptr[i + 1] - ptr[i] - width, 0);
}

// *width = the longest row of CSR (atomicMax; starts at 0).
extern "C" __global__ void max_row(int m, const int *ptr, int *width) {
    unsigned long long i = gid();
    if (i < (unsigned long long)m) atomicMax(width, ptr[i + 1] - ptr[i]);
}

extern "C" __global__ void hyb_count(int m, int width, const int *ell_col, const int *coo_ptr, int *count) {
    hyb_count_rows(m, width, ell_col, coo_ptr, count);
}

extern "C" __global__ void geam_count(int m, const int *rpa, const int *cia, int ba, const int *rpb, const int *cib,
                                      int bb, int *count) {
    geam_count_rows(m, rpa, cia, ba, rpb, cib, bb, count);
}

// COO array-of-structures indices (row, column pairs) to and from two arrays, of 32- (wide = 0) or 64-bit indices.
extern "C" __global__ void aos_split(unsigned long long nnz, const void *ind, void *rows, void *cols, int wide) {
    unsigned long long i = gid();
    if (i >= nnz) return;
    if (wide) {
        ((int64_t *)rows)[i] = ((const int64_t *)ind)[2 * i];
        ((int64_t *)cols)[i] = ((const int64_t *)ind)[2 * i + 1];
    } else {
        ((int32_t *)rows)[i] = ((const int32_t *)ind)[2 * i];
        ((int32_t *)cols)[i] = ((const int32_t *)ind)[2 * i + 1];
    }
}

extern "C" __global__ void aos_join(unsigned long long nnz, void *ind, const void *rows, const void *cols, int wide) {
    unsigned long long i = gid();
    if (i >= nnz) return;
    if (wide) {
        ((int64_t *)ind)[2 * i] = ((const int64_t *)rows)[i];
        ((int64_t *)ind)[2 * i + 1] = ((const int64_t *)cols)[i];
    } else {
        ((int32_t *)ind)[2 * i] = ((const int32_t *)rows)[i];
        ((int32_t *)ind)[2 * i + 1] = ((const int32_t *)cols)[i];
    }
}

#define TYPED(S, T)                                                                                                    \
    extern "C" __global__ void axpyi_##S(int nnz, const T *ad, T ah, const T *x, const int *ind, T *y, int base) {    \
        axpyi(nnz, ad, ah, x, ind, y, base);                                                                           \
    }                                                                                                                  \
    extern "C" __global__ void gthr_##S(int nnz, T *y, T *x, const int *ind, int base, int z) {                       \
        gthr(nnz, y, x, ind, base, z);                                                                                 \
    }                                                                                                                  \
    extern "C" __global__ void sctr_##S(int nnz, const T *x, const int *ind, T *y, int base) {                        \
        sctr(nnz, x, ind, y, base);                                                                                    \
    }                                                                                                                  \
    extern "C" __global__ void doti_##S(int nnz, const T *x, const int *ind, const T *y, int base, int cj, T *r) {    \
        doti(nnz, x, ind, y, base, cj, r);                                                                             \
    }                                                                                                                  \
    extern "C" __global__ void zero_dense_##S(int m, int n, T *A, long long ld) { zero_dense(m, n, A, ld); }          \
    extern "C" __global__ void compressed2dense_##S(int l, const T *v, const int *p, const int *i, int b, T *A,       \
                                                    long long ld, int csc) {                                           \
        compressed2dense(l, v, p, i, b, A, ld, csc);                                                                   \
    }                                                                                                                  \
    extern "C" __global__ void dense2compressed_##S(int m, int n, const T *A, long long ld, const int *p, int b,      \
                                                    T *v, int *i, int csc) {                                           \
        dense2compressed(m, n, A, ld, p, b, v, i, csc);                                                                \
    }                                                                                                                  \
    extern "C" __global__ void gemmi_##S(int m, int n, const T *ad, T ah, const T *A, long long lda, const T *v,      \
                                         const int *cp, const int *ri, const T *bd, T bh, T *C, long long ldc) {       \
        gemmi(m, n, ad, ah, A, lda, v, cp, ri, bd, bh, C, ldc);                                                        \
    }                                                                                                                  \
    extern "C" __global__ void zero_pivot_##S(int m, const int *rp, const int *ci, const T *v, int b, int *piv) {     \
        zero_pivot(m, rp, ci, v, b, piv);                                                                              \
    }                                                                                                                  \
    extern "C" __global__ void csr2hyb_##S(int m, int w, const T *v, const int *rp, const int *ci, int b, T *ev,      \
                                           int *ec, const int *cp, T *cv, int *cr, int *cc) {                          \
        csr2hyb(m, w, v, rp, ci, b, ev, ec, cp, cv, cr, cc);                                                           \
    }                                                                                                                  \
    extern "C" __global__ void hyb2csr_##S(int m, int w, const T *ev, const int *ec, const int *cp, const T *cv,      \
                                           const int *cc, int b, const int *rp, T *v, int *ci) {                       \
        hyb2csr(m, w, ev, ec, cp, cv, cc, b, rp, v, ci);                                                               \
    }                                                                                                                  \
    extern "C" __global__ void hybmv_##S(int m, int w, const T *ad, T ah, const T *ev, const int *ec, const int *cp,  \
                                         const T *cv, const int *cc, const T *x, const T *bd, T bh, T *y) {            \
        hybmv(m, w, ad, ah, ev, ec, cp, cv, cc, x, bd, bh, y);                                                         \
    }                                                                                                                  \
    extern "C" __global__ void geam_##S(int m, const T *ad, T ah, const T *va, const int *rpa, const int *cia,        \
                                        int ba, const T *bd, T bh, const T *vb, const int *rpb, const int *cib,        \
                                        int bb, T *vc, const int *rpc, int *cic, int bc) {                             \
        geam(m, ad, ah, va, rpa, cia, ba, bd, bh, vb, rpb, cib, bb, vc, rpc, cic, bc);                                 \
    }                                                                                                                  \
    extern "C" __global__ void fill_##S(unsigned long long n, T *x, T v) { fill(n, x, v); }

TYPED(s, float)
TYPED(d, double)
TYPED(c, float2)
TYPED(z, double2)

extern "C" __global__ void roti_s(int nnz, float *x, const int *ind, float *y, const float *cd, float ch,
                                  const float *sd, float sh, int base) {
    roti(nnz, x, ind, y, cd, ch, sd, sh, base);
}
extern "C" __global__ void roti_d(int nnz, double *x, const int *ind, double *y, const double *cd, double ch,
                                  const double *sd, double sh, int base) {
    roti(nnz, x, ind, y, cd, ch, sd, sh, base);
}
