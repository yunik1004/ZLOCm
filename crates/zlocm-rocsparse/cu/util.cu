// Kernels of compression, pruning, coloring, matrix checks and BSR padding (util.rs, prune.rs, color.rs).
#include "common.cuh"

__device__ __forceinline__ bool is_inf(float a) { return isinf(a); }
__device__ __forceinline__ bool is_inf(double a) { return isinf(a); }
template <class R> __device__ __forceinline__ bool is_inf(cplx<R> a) { return isinf(a.x) || isinf(a.y); }
__device__ __forceinline__ bool is_nan(float a) { return isnan(a); }
__device__ __forceinline__ bool is_nan(double a) { return isnan(a); }
template <class R> __device__ __forceinline__ bool is_nan(cplx<R> a) { return isnan(a.x) || isnan(a.y); }

// In-place inclusive scan of n values, by one block of 1024 threads.
extern "C" __global__ void scan_i32(int64_t n, int32_t* a) {
    __shared__ int32_t s[1024];
    __shared__ int32_t carry;
    if (threadIdx.x == 0) carry = 0;
    __syncthreads();
    for (int64_t base = 0; base < n; base += 1024) {
        int64_t i = base + threadIdx.x;
        s[threadIdx.x] = i < n ? a[i] : 0;
        __syncthreads();
        for (int off = 1; off < 1024; off *= 2) {
            int32_t v = threadIdx.x >= off ? s[threadIdx.x - off] : 0;
            __syncthreads();
            s[threadIdx.x] += v;
            __syncthreads();
        }
        if (i < n) a[i] = s[threadIdx.x] + carry;
        __syncthreads();
        if (threadIdx.x == 0) carry += s[1023];
        __syncthreads();
    }
}

// out = sum of a[0..n), by one block.
extern "C" __global__ void sum_i32(int64_t n, const int32_t* a, int32_t* out) {
    __shared__ int32_t s[1024];
    int32_t v = 0;
    for (int64_t i = threadIdx.x; i < n; i += 1024) v += a[i];
    s[threadIdx.x] = v;
    __syncthreads();
    for (int off = 512; off > 0; off /= 2) {
        if (threadIdx.x < off) s[threadIdx.x] += s[threadIdx.x + off];
        __syncthreads();
    }
    if (threadIdx.x == 0) *out = s[0];
}

// *out = row_ptr[m] - row_ptr[0].
extern "C" __global__ void nnz_total(int64_t m, const int32_t* row_ptr, int32_t* out) {
    if (tid() == 0) *out = row_ptr[m] - row_ptr[0];
}

// Fills n values with v.
extern "C" __global__ void fill_i32(int64_t n, int32_t v, int32_t* a) {
    GRID_LOOP(i, n) a[i] = v;
}

// counts[i]: the entries of row i of A whose magnitude exceeds the real part of tol.
#define NNZC_P(T) int64_t m, int32_t base, const T* val, const int32_t* ptr, int32_t* counts, Scal<T> tol
template <class T> __device__ void nnz_compress(NNZC_P(T)) {
    typename num<T>::real t = real(tol.get());
    GRID_LOOP(i, m) {
        int32_t c = 0;
        for (int32_t k = ptr[i] - base; k < ptr[i + 1] - base; k++) c += absval(val[k]) > t;
        counts[i] = c;
    }
}
INST_T(nnz_compress, NNZC_P, (m, base, val, ptr, counts, tol))

// C's entries: A's whose magnitude exceeds the real part of tol, in order.
#define COMPRESS_P(T)                                                                                       \
    int64_t m, int32_t base_a, const T *val_a, const int32_t *ptr_a, const int32_t *ind_a, int32_t base_c, \
        T *val_c, const int32_t *ptr_c, int32_t *ind_c, Scal<T> tol
template <class T> __device__ void compress(COMPRESS_P(T)) {
    typename num<T>::real t = real(tol.get());
    GRID_LOOP(i, m) {
        int32_t o = ptr_c[i] - base_c;
        for (int32_t k = ptr_a[i] - base_a; k < ptr_a[i + 1] - base_a; k++) {
            T v = val_a[k];
            if (absval(v) > t) {
                val_c[o] = v;
                ind_c[o] = ind_a[k] - base_a + base_c;
                o++;
            }
        }
    }
}
INST_T(compress, COMPRESS_P, (m, base_a, val_a, ptr_a, ind_a, base_c, val_c, ptr_c, ind_c, tol))

// counts[i]: the entries of row i of the column-major A whose magnitude exceeds the real part of the threshold.
#define DNNZ_P(T) int64_t m, int64_t n, const T *a, int64_t lda, Scal<T> thr, int32_t *counts
template <class T> __device__ void prune_dense_nnz(DNNZ_P(T)) {
    typename num<T>::real t = real(thr.get());
    GRID_LOOP(i, m) {
        int32_t c = 0;
        for (int64_t j = 0; j < n; j++) c += absval(a[i + j * lda]) > t;
        counts[i] = c;
    }
}
INST_T(prune_dense_nnz, DNNZ_P, (m, n, a, lda, thr, counts))

#define DPRUNE_P(T) \
    int32_t base, int64_t m, int64_t n, const T *a, int64_t lda, Scal<T> thr, T *val, const int32_t *ptr, int32_t *ind
template <class T> __device__ void prune_dense(DPRUNE_P(T)) {
    typename num<T>::real t = real(thr.get());
    GRID_LOOP(i, m) {
        int32_t o = ptr[i] - base;
        for (int64_t j = 0; j < n; j++) {
            T v = a[i + j * lda];
            if (absval(v) > t) {
                val[o] = v;
                ind[o] = (int32_t)j + base;
                o++;
            }
        }
    }
}
INST_T(prune_dense, DPRUNE_P, (base, m, n, a, lda, thr, val, ptr, ind))

// One round of Jones-Plassmann-Luby coloring as rocSPARSE's csrcolor_kernel_jpl: an uncolored row whose hash is the
// largest among its uncolored (or this round's) neighbours takes `color`, the smallest `color + 1`.
__device__ __forceinline__ uint32_t murmur3_32(uint32_t h) {
    h ^= h >> 16;
    h *= 0x85ebca6b;
    h ^= h >> 13;
    h *= 0xc2b2ae35;
    h ^= h >> 16;
    return h;
}

extern "C" __global__ void color_jpl(int32_t m, int32_t color, const int32_t* ptr, const int32_t* ind, int32_t base,
                                     int32_t* colors) {
    int32_t row = blockIdx.x * blockDim.x + threadIdx.x;
    if (row >= m || colors[row] != -1) return;
    bool mn = true, mx = true;
    uint32_t rh = murmur3_32(row);
    for (int32_t j = ptr[row] - base; j < ptr[row + 1] - base; ++j) {
        int32_t col = ind[j] - base;
        if (row == col) continue;
        int32_t c = colors[col];
        if (c != -1 && c != color && c != color + 1) continue;
        uint32_t ch = murmur3_32(col);
        if (rh <= ch) mx = false;
        if (rh >= ch) mn = false;
    }
    if (mx)
        colors[row] = color;
    else if (mn)
        colors[row] = color + 1;
}

// *out += the uncolored rows (out zeroed before).
extern "C" __global__ void count_uncolored(int32_t m, const int32_t* colors, int32_t* out) {
    int32_t c = 0;
    GRID_LOOP(i, m) c += colors[i] == -1;
    if (c) atomicAdd(out, c);
}

// rocSPARSE's data statuses.
enum { ST_INF = 1, ST_NAN = 2, ST_OFFSET = 3, ST_INDEX = 4, ST_DUPLICATE = 5, ST_SORTING = 6, ST_FILL = 7 };

// Row offsets relative to the first one that are negative or decrease: invalid offset.
extern "C" __global__ void check_row_ptr(int64_t m, const int32_t* ptr, int32_t* status) {
    GRID_LOOP(i, m) {
        int32_t s = ptr[i] - ptr[0], e = ptr[i + 1] - ptr[0];
        if (s < 0 || e < 0 || e < s) *status = ST_OFFSET;
    }
}

// Whether the fill of a non-general matrix excludes (row, col).
__device__ __forceinline__ bool bad_fill(uint32_t mtype, uint32_t uplo, int64_t row, int64_t col) {
    return mtype != 0 && ((uplo == 0 && row < col) || (uplo == 1 && row > col));
}

// One thread per row, its entries in order as rocSPARSE's check_matrix_csr_row checks them.
#define CCSR_P(T)                                                                                               \
    int64_t m, int64_t n, const T *val, const int32_t *ptr, const int32_t *ind, int32_t base, uint32_t mtype, \
        uint32_t uplo, uint32_t storage, int32_t *status
template <class T> __device__ void check_csr(CCSR_P(T)) {
    GRID_LOOP(row, m) {
        int32_t s = ptr[row] - ptr[0], e = ptr[row + 1] - ptr[0];
        if (s < 0 || e < 0 || e < s) {
            *status = ST_OFFSET;
            continue;
        }
        for (int32_t j = s; j < e; j++) {
            int64_t col = ind[j] - base;
            if (col < 0 || col >= n) {
                *status = ST_INDEX;
                break;
            }
            // Sorted storage compares neighbours, unsorted the whole row (rocSPARSE sorts a copy first).
            bool dup = false;
            if (storage == 0)
                dup = j > s && ind[j - 1] == ind[j];
            else
                for (int32_t k = s; k < j; k++) dup |= ind[k] == ind[j];
            if (dup) {
                *status = ST_DUPLICATE;
                break;
            }
            T v = val[j];
            if (is_inf(v)) {
                *status = ST_INF;
                break;
            }
            if (is_nan(v)) {
                *status = ST_NAN;
                break;
            }
            if (bad_fill(mtype, uplo, row, col)) {
                *status = ST_FILL;
                break;
            }
            if (storage == 0 && j > s) {
                int64_t prev = ind[j - 1] - base;
                if (col <= prev && prev >= 0 && prev < n) {
                    *status = ST_SORTING;
                    break;
                }
            }
        }
    }
}
INST_T(check_csr, CCSR_P, (m, n, val, ptr, ind, base, mtype, uplo, storage, status))

#define CCOO_P(T)                                                                                                \
    int64_t m, int64_t n, int64_t nnz, const T *val, const int32_t *row_ind, const int32_t *col_ind, int32_t base, \
        uint32_t mtype, uint32_t uplo, uint32_t storage, int32_t *status
template <class T> __device__ void check_coo(CCOO_P(T)) {
    GRID_LOOP(k, nnz) {
        int64_t row = row_ind[k] - base, col = col_ind[k] - base;
        if (row < 0 || row >= m || col < 0 || col >= n) {
            *status = ST_INDEX;
            continue;
        }
        T v = val[k];
        if (is_inf(v)) {
            *status = ST_INF;
            continue;
        }
        if (is_nan(v)) {
            *status = ST_NAN;
            continue;
        }
        if (bad_fill(mtype, uplo, row, col)) {
            *status = ST_FILL;
            continue;
        }
        if (storage == 0 && k < nnz - 1 && row_ind[k + 1] - base == row) {
            int64_t next = col_ind[k + 1] - base;
            if (col > next && next >= 0 && next < n) *status = ST_SORTING;
        }
    }
}
INST_T(check_coo, CCOO_P, (m, n, nnz, val, row_ind, col_ind, base, mtype, uplo, storage, status))

#define CELL_P(T)                                                                                  \
    int64_t m, int64_t n, int64_t width, const T *val, const int32_t *ind, int32_t base, uint32_t storage, \
        int32_t *status
template <class T> __device__ void check_ell(CELL_P(T)) {
    GRID_LOOP(row, m) {
        for (int64_t j = 0; j < width; j++) {
            int64_t k = m * j + row;
            if (ind[k] == -1) break;
            int64_t col = ind[k] - base;
            if (col < 0 || col >= n) {
                *status = ST_INDEX;
                break;
            }
            T v = val[k];
            if (is_inf(v)) {
                *status = ST_INF;
                break;
            }
            if (is_nan(v)) {
                *status = ST_NAN;
                break;
            }
            if (storage == 0 && j > 0 && ind[k - m] - base >= col) {
                *status = ST_SORTING;
                break;
            }
        }
    }
}
INST_T(check_ell, CELL_P, (m, n, width, val, ind, base, storage, status))

#define CBSR_P(T)                                                                                                   \
    uint32_t dir, int64_t mb, int64_t nb, int64_t rbd, int64_t cbd, const T *val, const int32_t *ptr,              \
        const int32_t *ind, int32_t base, uint32_t mtype, uint32_t uplo, uint32_t storage, int32_t *status
template <class T> __device__ void check_gebsr(CBSR_P(T)) {
    GRID_LOOP(row, mb) {
        int32_t s = ptr[row] - ptr[0], e = ptr[row + 1] - ptr[0];
        if (s < 0 || e < 0 || e < s) {
            *status = ST_OFFSET;
            continue;
        }
        for (int32_t j = s; j < e; j++) {
            int64_t col = ind[j] - base;
            if (col < 0 || col >= nb) {
                *status = ST_INDEX;
                break;
            }
            // Sorted storage compares neighbours, unsorted the whole row (rocSPARSE sorts a copy first).
            bool dup = false;
            if (storage == 0)
                dup = j > s && ind[j - 1] == ind[j];
            else
                for (int32_t k = s; k < j; k++) dup |= ind[k] == ind[j];
            if (dup) {
                *status = ST_DUPLICATE;
                break;
            }
            // Every value of the block (the direction only orders the visit).
            int found = 0;
            for (int64_t b = 0; b < rbd * cbd && !found; b++) {
                T v = val[rbd * cbd * j + b];
                if (is_inf(v)) found = ST_INF;
                else if (is_nan(v)) found = ST_NAN;
            }
            if (found) {
                *status = found;
                break;
            }
            if (bad_fill(mtype, uplo, row, col)) {
                *status = ST_FILL;
                break;
            }
            if (storage == 0 && j > s) {
                int64_t prev = ind[j - 1] - base;
                if (col <= prev && prev >= 0 && prev < nb) {
                    *status = ST_SORTING;
                    break;
                }
            }
        }
    }
}
INST_T(check_gebsr, CBSR_P, (dir, mb, nb, rbd, cbd, val, ptr, ind, base, mtype, uplo, storage, status))

// The padding rows m .. mb * block_dim of the last block row's diagonal block (when it has one) get `value` on the
// diagonal; the block is the last of the row when sorted, else the last found.
#define PAD_P(T)                                                                                                  \
    int32_t m, int32_t mb, int32_t block_dim, Scal<T> value, int32_t base, T *val, const int32_t *ptr,         \
        const int32_t *ind, uint32_t sorted
template <class T> __device__ void bsrpad(PAD_P(T)) {
    int32_t s = ptr[mb - 1] - base, e = ptr[mb] - base, block = -1;
    if (sorted) {
        if (e > s && ind[e - 1] - base == mb - 1) block = e - 1;
    } else {
        for (int32_t k = s; k < e; k++)
            if (ind[k] - base == mb - 1) block = k;
    }
    int32_t first = m % block_dim;
    if (block < 0 || first == 0) return;
    GRID_LOOP(i, block_dim) {
        if (i >= first) val[(int64_t)block * block_dim * block_dim + i * block_dim + i] = value.get();
    }
}
INST_T(bsrpad, PAD_P, (m, mb, block_dim, value, base, val, ptr, ind, sorted))
