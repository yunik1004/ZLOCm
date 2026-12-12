// Sparse level 2 kernels (level2.rs, hyb.rs): products of sparse matrices and dense vectors rocSPARSE computes
// itself where cuSPARSE has no counterpart with its semantics.
#include "common.cuh"

// y = beta * y, y = 0 when beta is 0 (y is not read then).
#define SCALE_P(T) int64_t n, Scal<T> beta, T* y
template <class T> __device__ void scale(SCALE_P(T)) {
    T b = beta.get();
    GRID_LOOP(i, n) y[i] = b == zero<T>() ? zero<T>() : b * y[i];
}
INST_T(scale, SCALE_P, (n, beta, y))

__device__ __forceinline__ float shfl_down(float v, int d) { return __shfl_down_sync(0xffffffff, v, d); }
__device__ __forceinline__ double shfl_down(double v, int d) { return __shfl_down_sync(0xffffffff, v, d); }
template <class R> __device__ __forceinline__ cplx<R> shfl_down(cplx<R> v, int d) {
    return {shfl_down(v.x, d), shfl_down(v.y, d)};
}

// CSR, not transposed: one warp per row, y[row] = alpha * sum(op(val) * x[col]) + beta * y[row].
#define CSRMVN_P(T) \
    bool conj_a, int64_t m, Scal<T> alpha, const int32_t* ptr, const int32_t* ind, const T* val, const T* x, \
        Scal<T> beta, T* y, uint32_t base
template <class T> __device__ void csrmvn(CSRMVN_P(T)) {
    T a = alpha.get(), b = beta.get();
    int lane = threadIdx.x & 31;
    for (int64_t row = tid() / 32; row < m; row += nthreads() / 32) {
        T sum = zero<T>();
        for (int64_t j = ptr[row] - base + lane; j < ptr[row + 1] - base; j += 32)
            sum += cj(val[j], conj_a) * x[ind[j] - base];
        for (int d = 16; d > 0; d /= 2) sum += shfl_down(sum, d);
        if (lane == 0) y[row] = b == zero<T>() ? a * sum : b * y[row] + a * sum;
    }
}
INST_T(csrmvn, CSRMVN_P, (conj_a, m, alpha, ptr, ind, val, x, beta, y, base))

// CSR, transposed: y[col] += alpha * op(val) * x[row] for each entry (the diagonal skipped when `skip_diag`).
#define CSRMVT_P(T) \
    bool skip_diag, bool conj_a, int64_t m, Scal<T> alpha, const int32_t* ptr, const int32_t* ind, const T* val, \
        const T* x, T* y, uint32_t base
template <class T> __device__ void csrmvt(CSRMVT_P(T)) {
    T a = alpha.get();
    GRID_LOOP(row, m) {
        T rv = a * x[row];
        for (int64_t j = ptr[row] - base; j < ptr[row + 1] - base; j++) {
            int64_t col = ind[j] - base;
            if (skip_diag && col == row) continue;
            atomic_add(&y[col], rv * cj(val[j], conj_a));
        }
    }
}
INST_T(csrmvt, CSRMVT_P, (skip_diag, conj_a, m, alpha, ptr, ind, val, x, y, base))

// COO: y[row] += alpha * val * x[col] (transposed: y[col] += alpha * op(val) * x[row]), y scaled before.
#define COOMV_P(T) \
    bool trans, bool conj_a, int64_t nnz, Scal<T> alpha, const int32_t* row_ind, const int32_t* col_ind, \
        const T* val, const T* x, T* y, uint32_t base
template <class T> __device__ void coomv(COOMV_P(T)) {
    T a = alpha.get();
    GRID_LOOP(k, nnz) {
        int64_t r = row_ind[k] - base, c = col_ind[k] - base;
        if (trans)
            atomic_add(&y[c], a * cj(val[k], conj_a) * x[r]);
        else
            atomic_add(&y[r], a * val[k] * x[c]);
    }
}
INST_T(coomv, COOMV_P, (trans, conj_a, nnz, alpha, row_ind, col_ind, val, x, y, base))

// ELL (column-major slots, a column out of range ends the row), not transposed.
#define ELLMVN_P(T) \
    int64_t m, int64_t n, int64_t width, Scal<T> alpha, const int32_t* col_ind, const T* val, const T* x, \
        Scal<T> beta, T* y, uint32_t base
template <class T> __device__ void ellmvn(ELLMVN_P(T)) {
    T a = alpha.get(), b = beta.get();
    GRID_LOOP(row, m) {
        T sum = zero<T>();
        for (int64_t p = 0; p < width; p++) {
            int64_t idx = p * m + row;
            int64_t col = (int64_t)col_ind[idx] - base;
            if (col < 0 || col >= n) break;
            sum += val[idx] * x[col];
        }
        y[row] = b == zero<T>() ? a * sum : b * y[row] + a * sum;
    }
}
INST_T(ellmvn, ELLMVN_P, (m, n, width, alpha, col_ind, val, x, beta, y, base))

// ELL, transposed: y[col] += alpha * op(val) * x[row], y scaled before.
#define ELLMVT_P(T) \
    bool conj_a, int64_t m, int64_t n, int64_t width, Scal<T> alpha, const int32_t* col_ind, const T* val, \
        const T* x, T* y, uint32_t base
template <class T> __device__ void ellmvt(ELLMVT_P(T)) {
    T a = alpha.get();
    GRID_LOOP(row, m) {
        T rv = a * x[row];
        for (int64_t p = 0; p < width; p++) {
            int64_t idx = p * m + row;
            int64_t col = (int64_t)col_ind[idx] - base;
            if (col < 0 || col >= n) break;
            atomic_add(&y[col], rv * cj(val[idx], conj_a));
        }
    }
}
INST_T(ellmvt, ELLMVT_P, (conj_a, m, n, width, alpha, col_ind, val, x, y, base))

// General BSR (blocks of rbd x cbd, row-major when `col_major` is false): one thread per scalar row.
#define GEBSRMV_P(T) \
    bool col_major, int64_t mb, int64_t rbd, int64_t cbd, Scal<T> alpha, const int32_t* ptr, const int32_t* ind, \
        const T* val, const T* x, Scal<T> beta, T* y, uint32_t base
template <class T> __device__ void gebsrmv(GEBSRMV_P(T)) {
    T a = alpha.get(), b = beta.get();
    GRID_LOOP(r, mb * rbd) {
        int64_t br = r / rbd, i = r % rbd;
        T sum = zero<T>();
        for (int64_t k = ptr[br] - base; k < ptr[br + 1] - base; k++) {
            int64_t bc = ind[k] - base;
            const T* blk = val + k * rbd * cbd;
            for (int64_t j = 0; j < cbd; j++)
                sum += (col_major ? blk[j * rbd + i] : blk[i * cbd + j]) * x[bc * cbd + j];
        }
        y[r] = b == zero<T>() ? a * sum : b * y[r] + a * sum;
    }
}
INST_T(gebsrmv, GEBSRMV_P, (col_major, mb, rbd, cbd, alpha, ptr, ind, val, x, beta, y, base))

// y = beta * y over the block rows `mask` lists (all `rows` block rows when it is null), blocks of `bd` values.
#define BSRX_SCALE_P(T) int64_t rows, int64_t bd, const int32_t* mask, Scal<T> beta, T* y, uint32_t base
template <class T> __device__ void bsrx_scale(BSRX_SCALE_P(T)) {
    T b = beta.get();
    GRID_LOOP(i, rows * bd) {
        int64_t br = mask ? mask[i / bd] - base : i / bd;
        T* p = y + br * bd + i % bd;
        *p = b == zero<T>() ? zero<T>() : b * *p;
    }
}
INST_T(bsrx_scale, BSRX_SCALE_P, (rows, bd, mask, beta, y, base))

// y = alpha * A * x + beta * y, A dense column-major (lda), x sparse (nnz values at 0- or 1-based indices).
#define GEMVI_P(T) \
    int64_t m, Scal<T> alpha, const T* a, int64_t lda, int64_t nnz, const T* x_val, const int32_t* x_ind, \
        Scal<T> beta, T* y, uint32_t base
template <class T> __device__ void gemvi(GEMVI_P(T)) {
    T al = alpha.get(), b = beta.get();
    GRID_LOOP(row, m) {
        T sum = zero<T>();
        for (int64_t k = 0; k < nnz; k++) sum += a[(int64_t)(x_ind[k] - base) * lda + row] * x_val[k];
        y[row] = b == zero<T>() ? al * sum : b * y[row] + al * sum;
    }
}
INST_T(gemvi, GEMVI_P, (m, alpha, a, lda, nnz, x_val, x_ind, beta, y, base))
