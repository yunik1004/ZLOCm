// The sparse triangular solves as rocSPARSE 7.2.4 computes them (solve.rs, sptrsv.rs): the analysis of a triangle
// (level2/rocsparse_csrsv_analysis_impl.cpp `trm_analysis`, csrsv_device.h `csrsv_analysis_*_kernel`) and the
// sync-free solves over its row map (csrsv_device.h, level3/csrsm_device.h, level2/bsrsv_device.h,
// level3/bsrsm_device_large.h), each value computed with AMD's operations in AMD's order (amd.cuh). A wavefront of
// 64 lanes is one warp, lane l being thread l % 32's lane l / 32 where the arithmetic depends on lanes. Rows wait on
// the rows they read through `done` flags, in row-map order, which lists every row after those it depends on, so
// blocks wait only on blocks of lower index.
//
// Kernels over the offset type I and the index type J of a matrix are named NAME_<i>_<j> (i32 or i64), those also
// over the value type T NAME_<t>_<i>_<j>.
#include "common.cuh"
#include "amd.cuh"

// --- what the kernels share ---

__device__ __forceinline__ float ld_cg(const float* p) { return __ldcg(p); }
__device__ __forceinline__ double ld_cg(const double* p) { return __ldcg(p); }
template <class R> __device__ __forceinline__ cplx<R> ld_cg(const cplx<R>* p) { return {__ldcg(&p->x), __ldcg(&p->y)}; }

// The value of flag `i` once it is not zero, the reads after it ordered after the write it waited for.
__device__ __forceinline__ int32_t wait_flag(const int32_t* done, int64_t i) {
    int32_t v;
    while ((v = ((volatile const int32_t*)done)[i]) == 0) {
    }
    __threadfence();
    return v;
}

// Sets flag `i` to `v` once this thread's writes are visible.
__device__ __forceinline__ void set_flag(int32_t* done, int64_t i, int32_t v) {
    __threadfence();
    ((volatile int32_t*)done)[i] = v;
}


// Lane `src`'s value of a warp's v.
__device__ __forceinline__ float shfl(float v, int src) { return __shfl_sync(0xffffffffu, v, src); }
__device__ __forceinline__ double shfl(double v, int src) { return __shfl_sync(0xffffffffu, v, src); }
template <class R> __device__ __forceinline__ cplx<R> shfl(cplx<R> v, int src) {
    return {__shfl_sync(0xffffffffu, v.x, src), __shfl_sync(0xffffffffu, v.y, src)};
}

// --- analysis ---

// The level of each row of a triangle (`csrsv_analysis_lower_kernel` and `_upper_kernel`), one warp per row: rows
// of the lower triangle (`upper` 0) in increasing order, of the upper one in decreasing order; done[row] becomes
// one more than the largest level of the rows it reads (1 for none), diag_ind[row] the position of its diagonal
// entry (-1 when missing), max_nnz the longest row, and the first row missing its diagonal (non-unit) the zero
// pivot. `done` starts zeroed.
#define TRM_LEVELS_P(I, J)                                                                                     \
    int64_t m, const I* ptr, const J* ind, int64_t base, int32_t unit, int32_t upper, I* diag_ind, int32_t* done, \
        I* max_nnz, J* zero_pivot
template <class I, class J> __device__ void trm_levels(TRM_LEVELS_P(I, J)) {
    int64_t w = tid() >> 5;
    int32_t lane = threadIdx.x & 31;
    if (w >= m) return;
    int64_t row = upper ? m - 1 - w : w;
    int64_t rb = (int64_t)ptr[row] - base, re = (int64_t)ptr[row + 1] - base;
    int32_t level = 0;
    int64_t d = -1;
    for (int64_t j = rb + lane; j < re; j += 32) {
        int64_t c = (int64_t)ind[j] - base;
        if (c == row) d = j;
        if (upper ? c > row : c < row) level = max(level, wait_flag(done, c));
    }
    for (int o = 16; o > 0; o >>= 1) {
        level = max(level, __shfl_xor_sync(0xffffffffu, level, o));
        d = max(d, (int64_t)__shfl_xor_sync(0xffffffffu, (long long)d, o));
    }
    if (lane == 0) {
        diag_ind[row] = (I)d;
        atomic_max_idx(max_nnz, re - rb);
        if (d == -1 && !unit) atomic_min_idx(zero_pivot, row + base);
        set_flag(done, row, level + 1);
    }
}
INST_IJ(trm_levels, TRM_LEVELS_P, (m, ptr, ind, base, unit, upper, diag_ind, done, max_nnz, zero_pivot))

// counts[done[i]] += 1 for each of the m rows (counts of m + 1 zeroed values).
extern "C" __global__ void level_counts(int64_t m, const int32_t* done, int64_t* counts) {
    GRID_LOOP(i, m) atomicAdd((unsigned long long*)&counts[done[i]], 1ull);
}

// The rows sorted by level, rows of one level in increasing order (rocSPARSE's stable radix sort of the levels),
// into map: `cursor` holds the offsets of the levels and is consumed. One warp.
#define ROW_MAP_P(J) int64_t m, const int32_t* done, int64_t* cursor, J* map
template <class J> __device__ void row_map(ROW_MAP_P(J)) {
    int32_t lane = threadIdx.x & 31;
    if (threadIdx.x >= 32) return;
    for (int64_t start = 0; start < m; start += 32) {
        int64_t i = start + lane;
        int32_t key = i < m ? done[i] : -1;
        uint32_t same = __match_any_sync(0xffffffffu, key);
        uint32_t below = same & ((1u << lane) - 1);
        if (i < m) map[cursor[key] + __popc(below)] = (J)i;
        __syncwarp();
        if (i < m && below == 0) cursor[key] += __popc(same);
        __syncwarp();
    }
}
INST_I(row_map, ROW_MAP_P, (m, done, cursor, map))

// counts[c] += 1 for the column c of each of the nnz entries (counts zeroed).
#define COL_COUNTS_P(J) int64_t nnz, const J* ind, int64_t base, int64_t* counts
template <class J> __device__ void col_counts(COL_COUNTS_P(J)) {
    GRID_LOOP(k, nnz) atomicAdd((unsigned long long*)&counts[(int64_t)ind[k] - base], 1ull);
}
INST_I(col_counts, COL_COUNTS_P, (nnz, ind, base, counts))

// The entries of each column of a CSR matrix, by row: perm[p] the entry and tind[p] its row (plus base), at the
// positions `cursor` (the offsets of the columns, consumed) gives; `trans_sort` then orders each column.
#define TRANS_PLACE_P(I, J) int64_t m, const I* ptr, const J* ind, int64_t base, int64_t* cursor, I* perm, J* tind
template <class I, class J> __device__ void trans_place(TRANS_PLACE_P(I, J)) {
    GRID_LOOP(row, m) {
        for (int64_t k = (int64_t)ptr[row] - base; k < (int64_t)ptr[row + 1] - base; k++) {
            int64_t p = (int64_t)atomicAdd((unsigned long long*)&cursor[(int64_t)ind[k] - base], 1ull);
            perm[p] = (I)k;
            tind[p] = (J)(row + base);
        }
    }
}
INST_IJ(trans_place, TRANS_PLACE_P, (m, ptr, ind, base, cursor, perm, tind))

// Orders the entries of each of the m columns (offs[c]..offs[c + 1]) by entry, which orders them by row.
#define TRANS_SORT_P(I, J) int64_t m, const int64_t* offs, I* perm, J* tind
template <class I, class J> __device__ void trans_sort(TRANS_SORT_P(I, J)) {
    GRID_LOOP(c, m) {
        int64_t b = offs[c], e = offs[c + 1];
        for (int64_t p = b + 1; p < e; p++) {
            I k = perm[p];
            J r = tind[p];
            int64_t q = p - 1;
            while (q >= b && perm[q] > k) {
                perm[q + 1] = perm[q];
                tind[q + 1] = tind[q];
                q--;
            }
            perm[q + 1] = k;
            tind[q + 1] = r;
        }
    }
}
INST_IJ(trans_sort, TRANS_SORT_P, (m, offs, perm, tind))

// The CSR offsets (type I) of a COO matrix sorted by row (row indices of type J): ptr[i] = base + the entries of
// the rows before i, for i in 0..=m (rocSPARSE's sorted_coo2csr_info).
#define COO_PTR_P(I, J) int64_t m, int64_t nnz, const J* row, int64_t base, I* ptr
template <class I, class J> __device__ void coo_ptr(COO_PTR_P(I, J)) {
    GRID_LOOP(i, m + 1) {
        int64_t lo = 0, hi = nnz;
        while (lo < hi) {
            int64_t mid = (lo + hi) / 2;
            if ((int64_t)row[mid] - base < i) lo = mid + 1; else hi = mid;
        }
        ptr[i] = (I)(lo + base);
    }
}
INST_IJ(coo_ptr, COO_PTR_P, (m, nnz, row, base, ptr))

// --- CSR solves ---

// out[i] = val[perm[i]], conjugated for `conjugate` (rocSPARSE's gthr, then conjugate).
#define GATHER_P(T, I) int64_t n, const T* val, const I* perm, T* out, int32_t conjugate
template <class T, class I> __device__ void gather_vals(GATHER_P(T, I)) {
    GRID_LOOP(i, n) out[i] = cj(val[perm[i]], conjugate);
}
INST_TI(gather_vals, GATHER_P, (n, val, perm, out, conjugate))

// csrsv (csrsv_device): one wavefront per row of the row map. Lane 0 starts from alpha * x[row], each lane l takes
// the entries l, l + 64, ... of the row's triangle part, sum = fma(-a, y[col], sum) once row col is done; the lanes'
// sums are reduced as AMD's wavefront reduces them, then multiplied by 1 / a_diag (non-unit). A zero diagonal value
// is a zero pivot and taken as 1. A row missing its diagonal (non-unit) keeps its sum undivided.
#define CSRSV_P(T, I, J)                                                                                         \
    int64_t m, Scal<T> alpha, const I* ptr, const J* ind, const T* val, const T* x, int64_t x_inc, T* y,       \
        int32_t* done, const J* map, J* zero_pivot, int64_t base, int32_t upper, int32_t unit
template <class T, class I, class J> __device__ void csrsv_amd(CSRSV_P(T, I, J)) {
    int64_t idx = tid() >> 5;
    int32_t lane = threadIdx.x & 31;
    if (idx >= m) return;
    int64_t row = map[idx];
    int64_t rb = (int64_t)ptr[row] - base, re = (int64_t)ptr[row + 1] - base;
    T sum[2] = {zero<T>(), zero<T>()};
    if (lane == 0) sum[0] = amd::mul(alpha.get(), x[x_inc * row]);
    T diag = one<T>();
    int32_t has_diag = 0;
    for (int h = 0; h < 2; h++) {
        for (int64_t j = rb + lane + 32 * h; j < re; j += 64) {
            int64_t c = (int64_t)ind[j] - base;
            T v = val[j];
            if (v == zero<T>() && c == row && !unit) {
                atomic_min_idx(zero_pivot, row + base);
                v = one<T>();
            }
            if (upper) {
                if (c < row) continue;
                if (c == row) {
                    if (!unit) {
                        diag = amd::div(one<T>(), v);
                        has_diag = 1;
                    }
                    continue;
                }
            } else {
                if (c > row) break;
                if (c == row) {
                    if (!unit) {
                        diag = amd::div(one<T>(), v);
                        has_diag = 1;
                    }
                    break;
                }
            }
            wait_flag(done, c);
            sum[h] = amd::fma(neg(v), ld_cg(y + c), sum[h]);
        }
    }
    T s = amd::wf64_sum(sum[0], sum[1]);
    uint32_t who = __ballot_sync(0xffffffffu, has_diag);
    if (who) s = amd::mul(s, shfl(diag, __ffs(who) - 1));
    if (lane == 31) {
        y[row] = s;
        set_flag(done, row, 1);
    }
}
INST_TIJ(csrsv_amd, CSRSV_P, (m, alpha, ptr, ind, val, x, x_inc, y, done, map, zero_pivot, base, upper, unit))

// csrsm (csrsm_device): a block per row of the row map and run of blockDim.x right-hand sides, B row-major
// (leading dimension ldb, solved in place); the run's rows wait on flags done[r + run * m]. Each value starts from
// alpha * B (conjugated B for `conj_b`), then sum = fma(-a, X[col], sum) over the row's triangle part in order,
// then times 1 / a_diag (non-unit). A zero diagonal value is a zero pivot and taken as 1.
#define CSRSM_P(T, I, J)                                                                                      \
    int32_t conj_b, int64_t m, int64_t nrhs, Scal<T> alpha, const I* ptr, const J* ind, const T* val, T* B, \
        int64_t ldb, int32_t* done, const J* map, J* zero_pivot, int64_t base, int32_t upper, int32_t unit
template <class T, class I, class J> __device__ void csrsm_amd(CSRSM_P(T, I, J)) {
    int64_t idx = blockIdx.x % m, run = blockIdx.x / m;
    int64_t row = map[idx];
    int64_t rb = (int64_t)ptr[row] - base, re = (int64_t)ptr[row + 1] - base;
    int64_t col = run * blockDim.x + threadIdx.x;
    int64_t id = run * m;
    int64_t at = row * ldb + col;
    T sum = zero<T>();
    if (col < nrhs) sum = amd::mul(alpha.get(), cj(B[at], conj_b));
    T diag = one<T>();
    for (int64_t j = rb; j < re; ++j) {
        int64_t c = (int64_t)ind[j] - base;
        T v = val[j];
        if (v == zero<T>() && c == row && !unit) {
            if (threadIdx.x == 0) atomic_min_idx(zero_pivot, row + base);
            v = one<T>();
        }
        if (upper) {
            if (c < row) continue;
            if (c == row) {
                if (!unit) diag = amd::div(one<T>(), v);
                continue;
            }
        } else {
            if (c > row) break;
            if (c == row) {
                if (!unit) diag = amd::div(one<T>(), v);
                break;
            }
        }
        if (threadIdx.x == 0) wait_flag(done, c + id);
        __syncthreads();
        __threadfence();
        sum = col < nrhs ? amd::fma(neg(v), ld_cg(B + c * ldb + col), sum) : zero<T>();
    }
    if (!unit) sum = amd::mul(sum, diag);
    if (col < nrhs) B[at] = sum;
    __threadfence();
    __syncthreads();
    if (threadIdx.x == 0) set_flag(done, row + id, 1);
}
INST_TIJ(csrsm_amd, CSRSM_P, (conj_b, m, nrhs, alpha, ptr, ind, val, B, ldb, done, map, zero_pivot, base, upper, unit))

// B (row-major, rows x cols, leading dimension ldb) = alpha * A^T for A column-major (leading dimension lda)
// (rocSPARSE's dense_transpose); with `back` A row-major and B column-major, no alpha (dense_transpose_back).
#define DTRANS_P(T) int64_t rows, int64_t cols, Scal<T> alpha, const T* A, int64_t lda, T* B, int64_t ldb, int32_t back
template <class T> __device__ void dense_trans(DTRANS_P(T)) {
    GRID_LOOP(k, rows * cols) {
        int64_t i = k % rows, j = k / rows;
        if (back)
            B[i + ldb * j] = A[j + lda * i];
        else
            B[j + ldb * i] = amd::mul(alpha.get(), A[i + lda * j]);
    }
}
INST_T(dense_trans, DTRANS_P, (rows, cols, alpha, A, lda, B, ldb, back))

// B[i * ldb] = y[i] over m values (csrsm_solve_copy_y_to_B).
#define COPY_Y_P(T) int64_t m, T* B, int64_t ldb, const T* y
template <class T> __device__ void copy_y_to_b(COPY_Y_P(T)) {
    GRID_LOOP(i, m) B[i * ldb] = y[i];
}
INST_T(copy_y_to_b, COPY_Y_P, (m, B, ldb, y))

// B[i * ldb] = conj(B[i * ldb]) over m values: csrsm's one conjugate-transposed right-hand side, conjugated before
// the solve reads it (rocSPARSE 7.2.4 reads it unconjugated).
#define CONJ_B_P(T) int64_t m, T* B, int64_t ldb
template <class T> __device__ void conj_b(CONJ_B_P(T)) {
    GRID_LOOP(i, m) B[i * ldb] = cj(B[i * ldb], true);
}
INST_T(conj_b, CONJ_B_P, (m, B, ldb))

// --- BSR solves (32-bit indices) ---

#define BSR_IND(j, bi, bj, dir) \
    ((dir) == 0 ? (int64_t)bs * bs * (j) + (int64_t)(bi) * bs + (bj) : (int64_t)bs * bs * (j) + (bi) + (int64_t)(bj) * bs)

// The blocks of a BSR matrix gathered by perm and each transposed (rocSPARSE's bsr_gather).
#define BSR_GATHER_P(T) int64_t nnzb, int32_t dir, const int32_t* perm, const T* val, T* out, int32_t bs
template <class T> __device__ void bsr_gather(BSR_GATHER_P(T)) {
    GRID_LOOP(k, nnzb * bs * bs) {
        int64_t j = k / ((int64_t)bs * bs);
        int32_t r = (int32_t)(k % ((int64_t)bs * bs));
        int32_t bi = r / bs, bj = r % bs;
        out[BSR_IND(j, bi, bj, dir)] = val[BSR_IND(perm[j], bj, bi, dir)];
    }
}
INST_T(bsr_gather, BSR_GATHER_P, (nnzb, dir, perm, val, out, bs))

// bsrsv for blocks of up to 32 (bsrsv_*_shared_device with BSRDIM 8, 16 or 32), one warp per block row of the row
// map, lane l < bs the l-th value: sum = alpha * x, then for each block of the row's triangle part (in row order for
// the lower triangle, reverse order for the upper), sum = fma(-a_{l,k}, y_k, sum) for k < bsrdim (zero padded);
// then the diagonal block, row by row (lower: down, upper: up): the value v_i of row i is divided by its diagonal
// value (unless zero, a zero pivot), and the rows after it take sum = fma(-v_i, a_{l,i}, sum).
#define BSRSV_SHARED_P(T)                                                                                       \
    int64_t mb, Scal<T> alpha, const int32_t* ptr, const int32_t* ind, const T* val, int32_t bs, const T* x, \
        T* y, int32_t* done, const int32_t* map, int32_t* zero_pivot, int64_t base, int32_t unit, int32_t dir,  \
        int32_t upper, int32_t bsrdim
template <class T> __device__ void bsrsv_shared(BSRSV_SHARED_P(T)) {
    int64_t idx = tid() >> 5;
    int32_t lid = threadIdx.x & 31;
    if (idx >= mb) return;
    int64_t row = map[idx];
    int64_t rb = (int64_t)ptr[row] - base, re = (int64_t)ptr[row + 1] - base;
    T sum = amd::mul(alpha.get(), lid < bs ? x[row * bs + lid] : zero<T>());
    int64_t col = mb;
    int64_t j = upper ? re - 1 : rb;
    for (; upper ? j >= rb : j < re; j += upper ? -1 : 1) {
        col = (int64_t)ind[j] - base;
        if (upper ? col <= row : col >= row) break;
        wait_flag(done, col);
        T upd = lid < bs ? ld_cg(y + col * bs + lid) : zero<T>();
        for (int32_t l = 0; l < bsrdim; ++l) {
            T ul = shfl(upd, l);
            T a = lid < bs && l < bs ? val[BSR_IND(j, lid, l, dir)] : zero<T>();
            if (lid < bs) sum = amd::fma(neg(a), ul, sum);
        }
    }
    int32_t pivot = 0;
    if (col == row) {
        for (int32_t s = 0; s < bs; ++s) {
            int32_t bi = upper ? bs - 1 - s : s;
            T d = unit ? one<T>() : val[BSR_IND(j, bi, bi, dir)];
            T v = shfl(sum, bi);
            if (d == zero<T>())
                pivot = 1;
            else
                v = amd::div(v, d);
            if (lid < bs) {
                if (upper ? bi > lid : bi < lid)
                    sum = amd::fma(neg(v), val[BSR_IND(j, lid, bi, dir)], sum);
                else if (lid == bi)
                    sum = v;
            }
        }
    }
    if (lid < bs) y[row * bs + lid] = sum;
    // Every lane's value visible before the row is flagged done.
    __threadfence();
    __syncwarp();
    if (lid == 0) {
        set_flag(done, row, 1);
        if (pivot) atomicMin(zero_pivot, (int32_t)(row + base));
    }
}
INST_T(bsrsv_shared, BSRSV_SHARED_P, (mb, alpha, ptr, ind, val, bs, x, y, done, map, zero_pivot, base, unit, dir, upper, bsrdim))

// bsrsv for blocks of more than 32 (bsrsv_*_general_device), each value's operations in rocSPARSE's order by one
// thread (lane 0 of a warp) per block row: y = alpha * x; for each block of the triangle part, sum = fma(a_{i,k}, y_k, sum) over k,
// y_i -= sum; then the diagonal block row by row: y_i /= a_ii (unless zero, a zero pivot), and the rows after it
// take y_k -= y_i * a_{k,i}.
#define BSRSV_GENERAL_P(T)                                                                                      \
    int64_t mb, Scal<T> alpha, const int32_t* ptr, const int32_t* ind, const T* val, int32_t bs, const T* x, \
        T* y, int32_t* done, const int32_t* map, int32_t* zero_pivot, int64_t base, int32_t unit, int32_t dir,  \
        int32_t upper
template <class T> __device__ void bsrsv_general(BSRSV_GENERAL_P(T)) {
    int64_t idx = tid() >> 5;
    if ((threadIdx.x & 31) != 0 || idx >= mb) return;
    int64_t row = map[idx];
    int64_t rb = (int64_t)ptr[row] - base, re = (int64_t)ptr[row + 1] - base;
    T a = alpha.get();
    T* yr = y + row * bs;
    for (int32_t bi = 0; bi < bs; ++bi) yr[bi] = amd::mul(a, x[row * bs + bi]);
    int64_t col = mb;
    int64_t j = upper ? re - 1 : rb;
    for (; upper ? j >= rb : j < re; j += upper ? -1 : 1) {
        col = (int64_t)ind[j] - base;
        if (upper ? col <= row : col >= row) break;
        wait_flag(done, col);
        for (int32_t bi = 0; bi < bs; ++bi) {
            T s = zero<T>();
            for (int32_t bj = 0; bj < bs; ++bj) s = amd::fma(val[BSR_IND(j, bi, bj, dir)], ld_cg(y + col * bs + bj), s);
            yr[bi] = amd::sub(yr[bi], s);
        }
    }
    int32_t pivot = 0;
    if (col == row) {
        for (int32_t s = 0; s < bs; ++s) {
            int32_t bi = upper ? bs - 1 - s : s;
            T d = unit ? one<T>() : val[(int64_t)bs * bs * j + bi + (int64_t)bi * bs];
            T v = yr[bi];
            if (d == zero<T>())
                pivot = 1;
            else
                yr[bi] = v = amd::div(v, d);
            for (int32_t bj = upper ? 0 : bi + 1; upper ? bj < bi : bj < bs; ++bj)
                yr[bj] = sub_mul(yr[bj], v, val[BSR_IND(j, bj, bi, dir)]);
        }
    }
    set_flag(done, row, 1);
    if (pivot) atomicMin(zero_pivot, (int32_t)(row + base));
}
INST_T(bsrsv_general, BSRSV_GENERAL_P, (mb, alpha, ptr, ind, val, bs, x, y, done, map, zero_pivot, base, unit, dir, upper))

// X = alpha * B for rows x n values, both row-major (bsrsm_copy_scale).
#define COPY_SCALE_P(T) int64_t rows, int64_t n, Scal<T> alpha, const T* B, int64_t ldb, T* X, int64_t ldx
template <class T> __device__ void copy_scale(COPY_SCALE_P(T)) {
    GRID_LOOP(k, rows * n) {
        int64_t r = k / n, i = k % n;
        X[r * ldx + i] = amd::mul(alpha.get(), B[r * ldb + i]);
    }
}
INST_T(copy_scale, COPY_SCALE_P, (rows, n, alpha, B, ldb, X, ldx))

// bsrsm (bsrsm_*_large_kernel): a block per block row of the row map and run of 16 right-hand sides, X row-major
// (leading dimension ldx, holding alpha * B), one thread per right-hand side doing each value's operations in
// rocSPARSE's order: for each block of the triangle part, sum = fma(a_{i,k}, X_k, sum) over k, X_i -= sum; then
// the diagonal block row by row: X_i /= a_ii (unless zero, a zero pivot), and the rows after it take
// X_k -= X_i * a_{k,i}. The run's rows wait on flags done[r + run * mb]; `reverse` takes the row map backwards.
#define BSRSM_P(T)                                                                                               \
    int64_t mb, int64_t nrhs, const int32_t* ptr, const int32_t* ind, const T* val, int32_t bs, T* X, int64_t ldx, \
        int32_t* done, const int32_t* map, int32_t reverse, int32_t* zero_pivot, int64_t base, int32_t unit,       \
        int32_t dir, int32_t upper
template <class T> __device__ void bsrsm_amd(BSRSM_P(T)) {
    int64_t idx = blockIdx.x % mb, run = blockIdx.x / mb;
    if (reverse) idx = mb - 1 - idx;
    int64_t row = map[idx], id = run * mb;
    int64_t rb = (int64_t)ptr[row] - base, re = (int64_t)ptr[row + 1] - base;
    int64_t cx = run * 16 + threadIdx.x;
    bool live = cx < nrhs;
    int64_t col = mb;
    int64_t j = upper ? re - 1 : rb;
    for (; upper ? j >= rb : j < re; j += upper ? -1 : 1) {
        col = (int64_t)ind[j] - base;
        if (upper ? col <= row : col >= row) break;
        if (threadIdx.x == 0) wait_flag(done, col + id);
        __syncthreads();
        __threadfence();
        if (live)
            for (int32_t bi = 0; bi < bs; ++bi) {
                T s = zero<T>();
                for (int32_t bj = 0; bj < bs; ++bj)
                    s = amd::fma(val[BSR_IND(j, bi, bj, dir)], ld_cg(X + (bs * col + bj) * ldx + cx), s);
                T* xp = X + (bs * row + bi) * ldx + cx;
                *xp = amd::sub(*xp, s);
            }
    }
    int32_t pivot = 0;
    if (row == col && live) {
        for (int32_t s = 0; s < bs; ++s) {
            int32_t bi = upper ? bs - 1 - s : s;
            T d = unit ? one<T>() : val[BSR_IND(j, bi, bi, dir)];
            T* xi = X + (bs * row + bi) * ldx + cx;
            T v = *xi;
            if (d == zero<T>())
                pivot = 1;
            else
                *xi = v = amd::div(v, d);
            for (int32_t bj = upper ? 0 : bi + 1; upper ? bj < bi : bj < bs; ++bj) {
                T* xk = X + (bs * row + bj) * ldx + cx;
                *xk = sub_mul(*xk, v, val[BSR_IND(j, bj, bi, dir)]);
            }
        }
    }
    pivot = __syncthreads_or(pivot);
    __threadfence();
    if (threadIdx.x == 0) {
        set_flag(done, row + id, 1);
        if (pivot) atomicMin(zero_pivot, (int32_t)(row + base));
    }
}
INST_T(bsrsm_amd, BSRSM_P, (mb, nrhs, ptr, ind, val, bs, X, ldx, done, map, reverse, zero_pivot, base, unit, dir, upper))
