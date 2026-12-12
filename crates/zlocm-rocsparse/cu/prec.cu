// Kernels of the triangular solves, preconditioners and tridiagonal solvers (solve.rs, precond.rs, gtsv.rs,
// itilu0.rs) for what cuSPARSE does not do: pivot positions as rocSPARSE reports them, csritsv's Jacobi
// iterations, csritilu0's fixed-point iterations, strided copies, 2 x 2 systems, and the 32-bit CSR forms of the
// generic API's matrices (sptrsv.rs).
#include "common.cuh"

// Pivot checks of `diag_scan` and `bsr_diag_scan` (`mode` bits).
#define PIV_STRUCTURAL 1 // a missing diagonal entry is a zero pivot
#define PIV_ZERO 2       // a zero diagonal value is a zero pivot
#define PIV_NEAR 4       // |diagonal| <= tol is a singular pivot
#define PIV_CHOLESKY 8   // a real diagonal <= tol (or not a number) is a singular pivot

template <class T> __device__ __forceinline__ void check_pivot(T v, int32_t pos, uint32_t mode, double tol, int32_t* piv) {
    if ((mode & PIV_ZERO) && v == zero<T>()) atomicMin(&piv[0], pos);
    if ((mode & PIV_NEAR) && (double)absval(v) <= tol) atomicMin(&piv[1], pos);
    if (mode & PIV_CHOLESKY) {
        double re = (double)real(v);
        if (imag(v) == 0 && !(re > tol)) atomicMin(&piv[1], pos);
    }
}

// The diagonal of each row of a CSR matrix: piv[0] (zero pivot) and piv[1] (singular pivot) become the smallest
// row (plus base) failing a check of `mode`.
#define DIAG_SCAN_P(T) \
    int64_t m, const int32_t* ptr, const int32_t* ind, const T* val, int32_t base, uint32_t mode, double tol, int32_t* piv
template <class T> __device__ void diag_scan(DIAG_SCAN_P(T)) {
    GRID_LOOP(i, m) {
        int32_t found = -1;
        for (int32_t k = ptr[i] - base; k < ptr[i + 1] - base; k++)
            if (ind[k] - base == i) {
                found = k;
                break;
            }
        int32_t pos = (int32_t)i + base;
        if (found < 0) {
            if (mode & PIV_STRUCTURAL) atomicMin(&piv[0], pos);
            continue;
        }
        if (val) check_pivot(val[found], pos, mode, tol, piv);
    }
}
INST_T(diag_scan, DIAG_SCAN_P, (m, ptr, ind, val, base, mode, tol, piv))

// The same over the diagonal blocks of a BSR matrix, each diagonal value of a block checked; positions are block
// rows.
#define BSR_DIAG_SCAN_P(T)                                                                                   \
    int64_t mb, int32_t bs, const int32_t* ptr, const int32_t* ind, const T* val, int32_t base, uint32_t mode, \
        double tol, int32_t* piv
template <class T> __device__ void bsr_diag_scan(BSR_DIAG_SCAN_P(T)) {
    GRID_LOOP(i, mb) {
        int32_t found = -1;
        for (int32_t k = ptr[i] - base; k < ptr[i + 1] - base; k++)
            if (ind[k] - base == i) {
                found = k;
                break;
            }
        int32_t pos = (int32_t)i + base;
        if (found < 0) {
            if (mode & PIV_STRUCTURAL) atomicMin(&piv[0], pos);
            continue;
        }
        if (val)
            for (int32_t d = 0; d < bs; d++) check_pivot(val[(int64_t)found * bs * bs + (int64_t)d * bs + d], pos, mode, tol, piv);
    }
}
INST_T(bsr_diag_scan, BSR_DIAG_SCAN_P, (mb, bs, ptr, ind, val, base, mode, tol, piv))

// y = alpha * x.
#define SCALE_COPY_P(T) int64_t n, Scal<T> alpha, const T* x, T* y
template <class T> __device__ void scale_copy(SCALE_COPY_P(T)) {
    T a = alpha.get();
    GRID_LOOP(i, n) y[i] = a * x[i];
}
INST_T(scale_copy, SCALE_COPY_P, (n, alpha, x, y))

// The columns 0..cols of rows 0..rows of a row-major array with leading dimension lds, to one with ldd.
#define STRIDED_COPY_P(T) int64_t rows, int64_t cols, const T* src, int64_t lds, T* dst, int64_t ldd
template <class T> __device__ void strided_copy(STRIDED_COPY_P(T)) {
    GRID_LOOP(k, rows * cols) {
        int64_t i = k / cols, j = k % cols;
        dst[i * ldd + j] = src[i * lds + j];
    }
}
INST_T(strided_copy, STRIDED_COPY_P, (rows, cols, src, lds, dst, ldd))

// --- csritsv: Jacobi iterations on a triangle ---

// The inverse of the diagonal of each row (conjugated for conj); 1 and a zero pivot where it is missing or zero.
#define ITSV_INVDIAG_P(T) \
    int64_t m, const int32_t* ptr, const int32_t* ind, const T* val, int32_t base, int32_t conjugate, T* inv, int32_t* piv
template <class T> __device__ void itsv_invdiag(ITSV_INVDIAG_P(T)) {
    GRID_LOOP(i, m) {
        int32_t found = -1;
        for (int32_t k = ptr[i] - base; k < ptr[i + 1] - base; k++)
            if (ind[k] - base == i) {
                found = k;
                break;
            }
        T v = found >= 0 ? cj(val[found], conjugate) : zero<T>();
        if (v == zero<T>()) {
            atomicMin(piv, (int32_t)i + base);
            inv[i] = one<T>();
        } else {
            inv[i] = one<T>() / v;
        }
    }
}
INST_T(itsv_invdiag, ITSV_INVDIAG_P, (m, ptr, ind, val, base, conjugate, inv, piv))

// Whether column j of row i is in the triangle (the diagonal when `diag`).
__device__ __forceinline__ bool in_triangle(int64_t i, int64_t j, int32_t upper, int32_t diag) {
    return upper ? (j > i || (diag && j == i)) : (j < i || (diag && j == i));
}

// r = alpha * x - T y for the triangle T (rows of the matrix: no transpose).
#define ITSV_RESID_P(T)                                                                                          \
    int64_t m, const int32_t* ptr, const int32_t* ind, const T* val, int32_t base, int32_t upper, int32_t diag, \
        Scal<T> alpha, const T* x, const T* y, T* r
template <class T> __device__ void itsv_resid(ITSV_RESID_P(T)) {
    T a = alpha.get();
    GRID_LOOP(i, m) {
        T s = zero<T>();
        for (int32_t k = ptr[i] - base; k < ptr[i + 1] - base; k++) {
            int64_t j = ind[k] - base;
            if (in_triangle(i, j, upper, diag)) s += val[k] * y[j];
        }
        r[i] = a * x[i] - s;
    }
}
INST_T(itsv_resid, ITSV_RESID_P, (m, ptr, ind, val, base, upper, diag, alpha, x, y, r))

// r -= op(T) y for a transposed triangle, r holding alpha * x: each entry scattered.
#define ITSV_RESID_T_P(T)                                                                                        \
    int64_t m, const int32_t* ptr, const int32_t* ind, const T* val, int32_t base, int32_t upper, int32_t diag, \
        int32_t conjugate, const T* y, T* r
template <class T> __device__ void itsv_resid_t(ITSV_RESID_T_P(T)) {
    GRID_LOOP(i, m) {
        T yi = y[i];
        for (int32_t k = ptr[i] - base; k < ptr[i + 1] - base; k++) {
            int64_t j = ind[k] - base;
            if (in_triangle(i, j, upper, diag)) atomic_add(&r[j], -(cj(val[k], conjugate) * yi));
        }
    }
}
INST_T(itsv_resid_t, ITSV_RESID_T_P, (m, ptr, ind, val, base, upper, diag, conjugate, y, r))

// atomicMax of a non-negative double (its bits order as unsigned integers).
__device__ __forceinline__ void atomic_max_pos(double* p, double v) {
    atomicMax((unsigned long long*)p, (unsigned long long)__double_as_longlong(v));
}

// nrm = max |r| (with y: max |r - y|), and y += inv * r (non-unit) or y = r (unit, inv null).
#define ITSV_UPDATE_P(T) int64_t m, const T* r, T* y, const T* inv, int32_t diff, int32_t update, double* nrm
template <class T> __device__ void itsv_update(ITSV_UPDATE_P(T)) {
    GRID_LOOP(i, m) {
        T ri = r[i];
        double e = diff ? (double)absval(ri - y[i]) : (double)absval(ri);
        if (nrm) atomic_max_pos(nrm, e);
        if (update) y[i] = inv ? y[i] + inv[i] * ri : ri;
    }
}
INST_T(itsv_update, ITSV_UPDATE_P, (m, r, y, inv, diff, update, nrm))

// --- gtsv for m = 2: each system solved directly ---

// Column j of B (leading dimension ldb) solved with the 2 x 2 tridiagonal matrix [d0 du0; dl1 d1].
#define GTSV2_P(T) int64_t n, const T* dl, const T* d, const T* du, T* B, int64_t ldb
template <class T> __device__ void gtsv_m2(GTSV2_P(T)) {
    GRID_LOOP(j, n) {
        T* b = B + j * ldb;
        T det = d[0] * d[1] - du[0] * dl[1];
        T x0 = (b[0] * d[1] - du[0] * b[1]) / det;
        T x1 = (d[0] * b[1] - dl[1] * b[0]) / det;
        b[0] = x0;
        b[1] = x1;
    }
}
INST_T(gtsv_m2, GTSV2_P, (n, dl, d, du, B, ldb))

// The same for a batch of systems: element i of system b at b * sb + i * si (diagonals and right-hand side alike).
#define GTSV2_BATCH_P(T) int64_t count, const T* dl, const T* d, const T* du, T* x, int64_t sb, int64_t si
template <class T> __device__ void gtsv_m2_batch(GTSV2_BATCH_P(T)) {
    GRID_LOOP(b, count) {
        int64_t o0 = b * sb, o1 = b * sb + si;
        T det = d[o0] * d[o1] - du[o0] * dl[o1];
        T x0 = (x[o0] * d[o1] - du[o0] * x[o1]) / det;
        T x1 = (d[o0] * x[o1] - dl[o1] * x[o0]) / det;
        x[o0] = x0;
        x[o1] = x1;
    }
}
INST_T(gtsv_m2_batch, GTSV2_BATCH_P, (count, dl, d, du, x, sb, si))

// --- csritilu0: fixed-point iterations of an incomplete LU factorization (Chow and Patel) ---

// One sweep: each entry (i, j) of the pattern becomes, from the previous iterate `old` (L unit lower, U upper, one
// array of the pattern's shape), l_ij = (a_ij - sum_{k<j} l_ik u_kj) / u_jj for j < i, u_ij = a_ij - sum_{k<i}
// l_ik u_kj for j >= i. `diag` holds the index of each row's diagonal entry. nrm gets max |new - old|.
#define ITILU0_SWEEP_P(T)                                                                                          \
    int64_t m, const int32_t* ptr, const int32_t* ind, const T* a, const int32_t* diag, int32_t base, const T* old, \
        T* out, double* nrm
template <class T> __device__ void itilu0_sweep(ITILU0_SWEEP_P(T)) {
    GRID_LOOP(i, m) {
        int32_t b = ptr[i] - base, e = ptr[i + 1] - base;
        for (int32_t k = b; k < e; k++) {
            int64_t j = ind[k] - base;
            int64_t lim = j < i ? j : i; // the sum runs over columns c < min(i, j)
            T s = zero<T>();
            // Merge row i (entries l_ic, c < lim) with column j of U (entries u_cj of rows c < lim).
            for (int32_t p = b; p < e; p++) {
                int64_t c = ind[p] - base;
                if (c >= lim) break;
                // u_cj: entry j of row c, if present.
                int32_t q0 = ptr[c] - base, q1 = ptr[c + 1] - base;
                while (q0 < q1) {
                    int32_t h = (q0 + q1) / 2;
                    if (ind[h] - base < j) q0 = h + 1; else q1 = h;
                }
                if (q0 < ptr[c + 1] - base && ind[q0] - base == j) s += old[p] * old[q0];
            }
            T v = a[k] - s;
            if (j < i) {
                T u = old[diag[j]];
                v = u == zero<T>() ? v : v / u;
            }
            out[k] = v;
            if (nrm) atomic_max_pos(nrm, (double)absval(v - old[k]));
        }
    }
}
INST_T(itilu0_sweep, ITILU0_SWEEP_P, (m, ptr, ind, a, diag, base, old, out, nrm))

// The index of each row's diagonal entry (-1 when missing; a zero pivot row + base in piv).
#define FIND_DIAG_P(T) int64_t m, const int32_t* ptr, const int32_t* ind, int32_t base, int32_t* diag, int32_t* piv
template <class T> __device__ void find_diag(FIND_DIAG_P(T)) {
    GRID_LOOP(i, m) {
        int32_t found = -1;
        for (int32_t k = ptr[i] - base; k < ptr[i + 1] - base; k++)
            if (ind[k] - base == i) {
                found = k;
                break;
            }
        diag[i] = found;
        if (found < 0) atomicMin(piv, (int32_t)i + base);
    }
}
INST1(find_diag, i, int32_t, FIND_DIAG_P, (m, ptr, ind, base, diag, piv))

// max |a_ij - (LU)_ij| over the pattern, for the residual norm of csritilu0's options.
#define ITILU0_RESID_P(T) \
    int64_t m, const int32_t* ptr, const int32_t* ind, const T* a, int32_t base, const T* lu, double* nrm
template <class T> __device__ void itilu0_resid(ITILU0_RESID_P(T)) {
    GRID_LOOP(i, m) {
        int32_t b = ptr[i] - base, e = ptr[i + 1] - base;
        for (int32_t k = b; k < e; k++) {
            int64_t j = ind[k] - base;
            int64_t lim = j < i ? j : i;
            T s = zero<T>();
            for (int32_t p = b; p < e; p++) {
                int64_t c = ind[p] - base;
                if (c > lim) break;
                int32_t q0 = ptr[c] - base, q1 = ptr[c + 1] - base;
                while (q0 < q1) {
                    int32_t h = (q0 + q1) / 2;
                    if (ind[h] - base < j) q0 = h + 1; else q1 = h;
                }
                if (q0 < ptr[c + 1] - base && ind[q0] - base == j) {
                    T l = c == i ? one<T>() : lu[p]; // L is unit lower
                    if (c <= j) s += l * lu[q0];
                }
            }
            atomic_max_pos(nrm, (double)absval(a[k] - s));
        }
    }
}
INST_T(itilu0_resid, ITILU0_RESID_P, (m, ptr, ind, a, base, lu, nrm))

// max |v| over n values.
#define NRMINF_P(T) int64_t n, const T* v, double* nrm
template <class T> __device__ void nrminf(NRMINF_P(T)) {
    GRID_LOOP(i, n) atomic_max_pos(nrm, (double)absval(v[i]));
}
INST_T(nrminf, NRMINF_P, (n, v, nrm))

// x = conj(x) over n values.
#define CONJ_P(T) int64_t n, T* x
template <class T> __device__ void conj_inplace(CONJ_P(T)) {
    GRID_LOOP(i, n) x[i] = conj(x[i]);
}
INST_T(conj_inplace, CONJ_P, (n, x))

// dst(i, j) = src(i, j) (conjugated for conj) over rows x cols, element (i, j) of each at i * rs + j * cs.
#define DENSE_COPY_P(T) \
    int64_t rows, int64_t cols, const T* src, int64_t srs, int64_t scs, T* dst, int64_t drs, int64_t dcs, int32_t conjugate
template <class T> __device__ void dense_copy(DENSE_COPY_P(T)) {
    GRID_LOOP(k, rows * cols) {
        int64_t i = k % rows, j = k / rows;
        dst[i * drs + j * dcs] = cj(src[i * srs + j * scs], conjugate);
    }
}
INST_T(dense_copy, DENSE_COPY_P, (rows, cols, src, srs, scs, dst, drs, dcs, conjugate))

// dst[i] = src[i] over n 64-bit indices that fit 32 bits, for the 32-bit solves of the generic API's matrices.
extern "C" __global__ void narrow_idx(int64_t n, const int64_t* src, int32_t* dst) {
    GRID_LOOP(i, n) dst[i] = (int32_t)src[i];
}

// The CSR offsets of a COO matrix sorted by row: ptr[i] = base + the entries of the rows before i, for i in 0..=m.
#define COO_OFFSETS_P(I) int64_t m, int64_t nnz, const I* row, int32_t base, int32_t* ptr
template <class I> __device__ void coo_offsets(COO_OFFSETS_P(I)) {
    GRID_LOOP(i, m + 1) {
        int64_t lo = 0, hi = nnz;
        while (lo < hi) {
            int64_t mid = (lo + hi) / 2;
            if ((int64_t)row[mid] - base < i) lo = mid + 1; else hi = mid;
        }
        ptr[i] = (int32_t)lo + base;
    }
}
INST_I(coo_offsets, COO_OFFSETS_P, (m, nnz, row, base, ptr))

// The entries of each row of an m-row ELL matrix (entry p of row i at p * m + i) with a column in [0, n): what
// rocSPARSE's ELL solve reads, padding (-1) and other columns skipped.
#define ELL_COUNTS_P(I) int64_t m, int64_t n, int64_t width, const I* ind, int32_t base, int32_t* cnt
template <class I> __device__ void ell_counts(ELL_COUNTS_P(I)) {
    GRID_LOOP(i, m) {
        int32_t c = 0;
        for (int64_t p = 0; p < width; p++) {
            int64_t col = (int64_t)ind[p * m + i] - base;
            if (col >= 0 && col < n) c++;
        }
        cnt[i] = c;
    }
}
INST_I(ell_counts, ELL_COUNTS_P, (m, n, width, ind, base, cnt))

// The CSR indices and values of the entries `ell_counts` counts, at the offsets `ptr` (with base).
#define ELL_FILL_P(T, I)                                                                                      \
    int64_t m, int64_t n, int64_t width, const I* eind, const T* eval, int32_t base, const int32_t* ptr, \
        int32_t* ind, T* val
template <class T, class I> __device__ void ell_fill(ELL_FILL_P(T, I)) {
    GRID_LOOP(i, m) {
        int32_t k = ptr[i] - base;
        for (int64_t p = 0; p < width; p++) {
            int64_t col = (int64_t)eind[p * m + i] - base;
            if (col >= 0 && col < n) {
                ind[k] = (int32_t)col + base;
                val[k] = eval[p * m + i];
                k++;
            }
        }
    }
}
INST_TI(ell_fill, ELL_FILL_P, (m, n, width, eind, eval, base, ptr, ind, val))
