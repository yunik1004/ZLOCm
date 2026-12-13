// Sparse level 3 kernels (level3.rs): products of sparse and dense matrices (column-major) rocSPARSE computes
// itself where cuSPARSE has no counterpart.
#include "common.cuh"

// C = beta * C (C = 0 when beta is 0) for an m x n block of leading dimension ldc.
#define SCALE2D_P(T) int64_t m, int64_t n, Scal<T> beta, T* c, int64_t ldc
template <class T> __device__ void scale2d(SCALE2D_P(T)) {
    T b = beta.get();
    GRID_LOOP(i, m * n) {
        T* p = c + (i / m) * ldc + i % m;
        *p = b == zero<T>() ? zero<T>() : b * *p;
    }
}
INST_T(scale2d, SCALE2D_P, (m, n, beta, c, ldc))

// General BSR times op(B) (B not transposed or transposed): one thread per entry of C (mb * rbd x n).
#define GEBSRMM_P(T) \
    bool col_major, bool trans_b, int64_t mb, int64_t n, int64_t rbd, int64_t cbd, Scal<T> alpha, \
        const int32_t* ptr, const int32_t* ind, const T* val, const T* b, int64_t ldb, Scal<T> beta, T* c, \
        int64_t ldc, uint32_t base
template <class T> __device__ void gebsrmm(GEBSRMM_P(T)) {
    T a = alpha.get(), bt = beta.get();
    int64_t rows = mb * rbd;
    GRID_LOOP(e, rows * n) {
        int64_t r = e % rows, col = e / rows;
        int64_t br = r / rbd, i = r % rbd;
        T sum = zero<T>();
        for (int64_t k = ptr[br] - base; k < ptr[br + 1] - base; k++) {
            int64_t bc = ind[k] - base;
            const T* blk = val + k * rbd * cbd;
            for (int64_t j = 0; j < cbd; j++) {
                int64_t q = bc * cbd + j;
                T bv = trans_b ? b[q * ldb + col] : b[col * ldb + q];
                sum += (col_major ? blk[j * rbd + i] : blk[i * cbd + j]) * bv;
            }
        }
        T* p = c + col * ldc + r;
        *p = bt == zero<T>() ? a * sum : bt * *p + a * sum;
    }
}
INST_T(gebsrmm, GEBSRMM_P, (col_major, trans_b, mb, n, rbd, cbd, alpha, ptr, ind, val, b, ldb, beta, c, ldc, base))

// C (m x n) = alpha * A * B^T + beta * C, A dense m x k, B CSR n x k: one thread per entry of C.
#define GEMMI_P(T) \
    int64_t m, int64_t n, Scal<T> alpha, const T* a, int64_t lda, const int32_t* ptr, const int32_t* ind, \
        const T* val, Scal<T> beta, T* c, int64_t ldc, uint32_t base
template <class T> __device__ void gemmi(GEMMI_P(T)) {
    T al = alpha.get(), bt = beta.get();
    GRID_LOOP(e, m * n) {
        int64_t i = e % m, row = e / m;
        T sum = zero<T>();
        for (int64_t k = ptr[row] - base; k < ptr[row + 1] - base; k++) sum += a[(ind[k] - base) * lda + i] * val[k];
        T* p = c + row * ldc + i;
        *p = bt == zero<T>() ? al * sum : bt * *p + al * sum;
    }
}
INST_T(gemmi, GEMMI_P, (m, n, alpha, a, lda, ptr, ind, val, beta, c, ldc, base))

// op(B)'s entry (q, j) of the column-major B: B not transposed (op_b 0), transposed (1), conjugate transposed (2).
template <class T> __device__ __forceinline__ T op_b_at(int op_b, const T* b, int64_t ldb, int64_t q, int64_t j) {
    return op_b == 0 ? b[j * ldb + q] : cj(b[q * ldb + j], op_b == 2);
}

// CSR A (m x k) times op(B): C = alpha * A * op(B) + beta * C, one thread per entry of C (m x n).
#define CSRMMN_P(T) \
    int64_t m, int64_t n, Scal<T> alpha, const int32_t* ptr, const int32_t* ind, const T* val, int op_b, \
        const T* b, int64_t ldb, Scal<T> beta, T* c, int64_t ldc, uint32_t base
template <class T> __device__ void csrmmn(CSRMMN_P(T)) {
    T a = alpha.get(), bt = beta.get();
    GRID_LOOP(e, m * n) {
        int64_t r = e % m, j = e / m;
        T sum = zero<T>();
        for (int64_t k = ptr[r] - base; k < ptr[r + 1] - base; k++) sum += val[k] * op_b_at(op_b, b, ldb, ind[k] - base, j);
        T* p = c + j * ldc + r;
        *p = bt == zero<T>() ? a * sum : bt * *p + a * sum;
    }
}
INST_T(csrmmn, CSRMMN_P, (m, n, alpha, ptr, ind, val, op_b, b, ldb, beta, c, ldc, base))

// op(A) (A CSR m x k, transposed) times op(B), added to C (k x n, scaled before): C[col, j] += alpha * op(a_rc) *
// op(B)[r, j], one thread per row of A and column of C.
#define CSRMMT_P(T) \
    int64_t m, int64_t n, Scal<T> alpha, const int32_t* ptr, const int32_t* ind, const T* val, int conj_a, \
        int op_b, const T* b, int64_t ldb, T* c, int64_t ldc, uint32_t base
template <class T> __device__ void csrmmt(CSRMMT_P(T)) {
    T a = alpha.get();
    GRID_LOOP(e, m * n) {
        int64_t r = e % m, j = e / m;
        T rv = a * op_b_at(op_b, b, ldb, r, j);
        for (int64_t k = ptr[r] - base; k < ptr[r + 1] - base; k++)
            atomic_add(&c[j * ldc + ind[k] - base], cj(val[k], conj_a != 0) * rv);
    }
}
INST_T(csrmmt, CSRMMT_P, (m, n, alpha, ptr, ind, val, conj_a, op_b, b, ldb, c, ldc, base))
