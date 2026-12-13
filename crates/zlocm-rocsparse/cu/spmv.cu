// rocSPARSE 7.2.4's csrmv kernels (CSR and CSC SpMV, csrmv.rs), reproduced operation by operation on rsp.cuh:
// rowsplit (csrmvn_general, csrmvt_general: level2/csrmv_device.h, rocsparse_csrmv_template_rowsplit.cpp),
// adaptive (csrmvn_adaptive and its symmetric forms: csrmv_device.h, csrmv_symm_device.h,
// rocsparse_csrmv_template_adaptive.cpp), LRB (csrmvn_lrb_*: csrmv_device.h, rocsparse_csrmv_template_lrb.cpp)
// and nnzsplit (csrmv_device_nnzsplit.h, rocsparse_csrmv_template_nnzsplit.cpp), with scale_array
// (common/rocsparse_common.cpp). Values of A and x are read as the compute type T; y has type T (every SpMV
// precision of rocSPARSE's tables has Y = T).
#include "rsp.cuh"

// A CSR matrix: offsets ptr (index type it, `I`), indices ind (index type jt, `J`), values val (data type at),
// index base.
struct Csr {
    const void* ptr;
    const void* ind;
    const void* val;
    int32_t it, jt, at, pad;
    int64_t base;
    __device__ __forceinline__ int64_t p(int64_t r) const { return ldi(ptr, it, r); }
    __device__ __forceinline__ int64_t c(int64_t k) const { return ldi(ind, jt, k); }
    template <class T> __device__ __forceinline__ T v(int64_t k, bool conj) const {
        T a = ldv<T>(val, at, k);
        return conj ? ::conj(a) : a;
    }
};

// x (data type xt) and y (the compute type).
struct Vec {
    const void* x;
    void* y;
    int64_t xt;
    template <class T> __device__ __forceinline__ T xv(int64_t k) const { return ldv<T>(x, (int)xt, k); }
    template <class T> __device__ __forceinline__ T* yp() const { return (T*)y; }
};

__device__ __forceinline__ void sti(void* p, int t, int64_t k, int64_t v) {
    if (t == RSP_I64) ((int64_t*)p)[k] = v;
    else ((int32_t*)p)[k] = (int32_t)v;
}

// ---- scale_array: y = beta y (scale_kernel<256>: nothing when beta is 1, zeros when it is 0) ----

#define SCALE_P(T) int64_t len, Sc beta, void* y
template <class T> __device__ void scale_y(SCALE_P(T)) {
    const T be = beta.get<T>();
    if (is1(be)) return;
    const int64_t gid = (int64_t)blockIdx.x * 256 + threadIdx.x;
    if (gid >= len) return;
    T* yp = (T*)y;
    yp[gid] = is0(be) ? tz<T>() : amd::mul(yp[gid], be);
}
INST_V(scale_y, SCALE_P, (len, beta, y))

#define EXTRA_P(T) int64_t len, const T* gamma, const T* z, T* y
template <class T> __device__ void spmv_add_extra(EXTRA_P(T)) {
    const int64_t start = (int64_t)blockIdx.x * blockDim.x + threadIdx.x;
    const int64_t step = (int64_t)blockDim.x * gridDim.x;
    for (int64_t i = start; i < len; i += step) {
        y[i] = amd::fma(*gamma, z[i], y[i]);
    }
}
INST_V(spmv_add_extra, EXTRA_P, (len, gamma, z, y))

// partial_scale_y_device: beta scales y outside [first_row, last_row).
#define PSCALE_P(T) int64_t m, int64_t first_row, int64_t last_row, Sc beta, void* y
template <class T> __device__ void partial_scale_y(PSCALE_P(T)) {
    const T be = beta.get<T>();
    if (is1(be)) return;
    const int64_t gid = (int64_t)blockIdx.x * 256 + threadIdx.x;
    if (gid >= first_row + (m - last_row)) return;
    T* yp = (T*)y;
    const int64_t r = gid < first_row ? gid : last_row + (gid - first_row);
    yp[r] = is0(be) ? tz<T>() : amd::mul(yp[r], be);
}
INST_V(partial_scale_y, PSCALE_P, (m, first_row, last_row, beta, y))

// ---- rowsplit ----

// csrmvn_general_device<256, W>: one group of W lanes per row; lane W - 1 writes.
#define GEN_P(T) int32_t W, int32_t conj, int64_t m, Sc alpha, Csr A, Vec v, Sc beta
template <class T> __device__ void csrmvn_general(GEN_P(T)) {
    const T al = alpha.get<T>(), be = beta.get<T>();
    if (is0(al) && is1(be)) return;
    const int lid = threadIdx.x & (W - 1);
    const int64_t gid = (int64_t)blockIdx.x * 256 + threadIdx.x;
    const int64_t nwf = (int64_t)gridDim.x * (256 / W);
    T* y = v.yp<T>();
    for (int64_t row = gid / W; row < m; row += nwf) {
        const int64_t start = A.p(row) - A.base, end = A.p(row + 1) - A.base;
        T sum = tz<T>();
        for (int64_t j = start + lid; j < end; j += W)
            sum = amd::fma(amd::mul(al, A.v<T>(j, conj)), v.xv<T>(A.c(j) - A.base), sum);
        sum = wf_sum(sum, W);
        if (lid == W - 1) y[row] = is0(be) ? sum : amd::fma(be, y[row], sum);
    }
}
INST_V(csrmvn_general, GEN_P, (W, conj, m, alpha, A, v, beta))

// csrmvt_general_device<256, W>: y[col] += (alpha x[row]) A[row, col], atomically (the diagonal skipped for a
// symmetric matrix).
#define GENT_P(T) int32_t W, int32_t skip_diag, int32_t conj, int64_t m, Sc alpha, Csr A, Vec v
template <class T> __device__ void csrmvt_general(GENT_P(T)) {
    const T al = alpha.get<T>();
    if (is0(al)) return;
    const int lid = threadIdx.x & (W - 1);
    const int64_t gid = (int64_t)blockIdx.x * 256 + threadIdx.x;
    const int64_t inc = (int64_t)gridDim.x * (256 / W);
    T* y = v.yp<T>();
    for (int64_t row = gid / W; row < m; row += inc) {
        const int64_t b = A.p(row) - A.base, e = A.p(row + 1) - A.base;
        const T row_val = amd::mul(al, v.xv<T>(row));
        for (int64_t j = b + lid; j < e; j += W) {
            const int64_t col = A.c(j) - A.base;
            if (skip_diag && col == row) continue;
            atomic_add(&y[col], amd::mul(row_val, A.v<T>(j, conj)));
        }
    }
}
INST_V(csrmvt_general, GENT_P, (W, skip_diag, conj, m, alpha, A, v))

// ---- adaptive ----

#define AD_BLOCK 1024
#define AD_MULT 3
#define AD_WG 256

// rocsparse::blockreduce_sum<N> over data[0..N) by the block's first N threads (all threads take part in the
// barriers).
template <class T, int N> __device__ __forceinline__ void block_sum(int i, T* data) {
#pragma unroll
    for (int h = 512; h >= 1; h >>= 1) {
        if (N > h) {
            if (i < h && i + h < N) data[i] = amd::add(data[i], data[i + h]);
            __syncthreads();
        }
    }
}

// csrmvn_adaptive_device<1024, 3, 1, 256>: CSR-Stream for blocks of several rows, CSR-Vector for one row, and
// CSR-VectorL (several workgroups adding into y atomically, the first scaling y by beta) for a long row.
#define AD_P(T)                                                                                                    \
    int32_t conj, int64_t nnz, const void* row_blocks, uint32_t* wg_flags, const void* wg_ids, Sc alpha, Csr A,    \
        Vec v, Sc beta
template <class T> __device__ void csrmvn_adaptive(AD_P(T)) {
    const T al = alpha.get<T>(), be = beta.get<T>();
    if (is0(al) && is1(be)) return;
    __shared__ T partialSums[AD_BLOCK];
    T* y = v.yp<T>();
    const int lid = threadIdx.x;
    const int64_t gid = blockIdx.x;
    const int64_t row = ldi(row_blocks, A.it, gid), stop_row = ldi(row_blocks, A.it, gid + 1);
    const int64_t num_rows = stop_row - row;
    const int64_t wg = ldi(wg_ids, A.jt, gid);
    const int64_t row_offset = A.p(row);
    T temp_sum = tz<T>();
    if (num_rows > 1) {
        const int64_t nred = wg;
        const int64_t col = row_offset + lid - A.base;
        if (col + AD_BLOCK - AD_WG < nnz) {
            for (int i = 0; i < AD_BLOCK; i += AD_WG)
                partialSums[lid + i] =
                    amd::mul(amd::mul(al, A.v<T>(col + i, conj)), v.xv<T>(A.c(col + i) - A.base));
        } else {
            const int64_t last = A.p(stop_row) - A.base;
            for (int64_t i = 0; col + i < last; i += AD_WG)
                partialSums[lid + i] =
                    amd::mul(amd::mul(al, A.v<T>(col + i, conj)), v.xv<T>(A.c(col + i) - A.base));
        }
        __syncthreads();
        if (nred > 1) {
            const int64_t local_row = row + (lid >> (31 - __clz((int)nred)));
            const int64_t tib = lid & (nred - 1);
            if (local_row < stop_row) {
                const int64_t first = A.p(local_row) - row_offset, lastv = A.p(local_row + 1) - row_offset;
                for (int64_t k = first + tib; k < lastv; k += nred) temp_sum = amd::add(temp_sum, partialSums[k]);
            }
            __syncthreads();
            partialSums[lid] = temp_sum;
            for (int i = AD_WG >> 1; i > 0; i >>= 1) {
                __syncthreads();
                // sum2_reduce
                if (nred > i) {
                    temp_sum = amd::add(temp_sum, partialSums[lid + i]);
                    __syncthreads();
                    partialSums[lid] = temp_sum;
                }
            }
            if (tib == 0 && local_row < stop_row) {
                if (!is0(be)) temp_sum = amd::fma(be, y[local_row], temp_sum);
                y[local_row] = temp_sum;
            }
        } else {
            for (int64_t local_row = row + lid; local_row < stop_row; local_row += AD_WG) {
                const int64_t first = A.p(local_row) - row_offset, lastv = A.p(local_row + 1) - row_offset;
                temp_sum = tz<T>();
                for (int64_t k = first; k < lastv; ++k) temp_sum = amd::add(temp_sum, partialSums[k]);
                if (!is0(be)) temp_sum = amd::fma(be, y[local_row], temp_sum);
                y[local_row] = temp_sum;
            }
        }
    } else if (num_rows >= 1 && wg == 0) {
        for (int64_t r = row; r < stop_row; ++r) {
            temp_sum = tz<T>();
            const int64_t s = A.p(r) - A.base, e = A.p(r + 1) - A.base;
            for (int64_t j = s + lid; j < e; j += AD_WG)
                temp_sum = amd::fma(amd::mul(al, A.v<T>(j, conj)), v.xv<T>(A.c(j) - A.base), temp_sum);
            partialSums[lid] = temp_sum;
            __syncthreads();
            block_sum<T, AD_WG>(lid, partialSums);
            if (lid == 0) {
                temp_sum = partialSums[0];
                if (!is0(be)) temp_sum = amd::fma(be, y[r], temp_sum);
                y[r] = temp_sum;
            }
        }
    } else {
        const int64_t first_wg_in_row = gid - ldi(wg_ids, A.jt, gid);
        const uint32_t compare_value = ((volatile uint32_t*)wg_flags)[gid];
        if (gid == first_wg_in_row && lid == 0) {
            const T out_val = y[row];
            temp_sum = amd::mul(amd::sub(be, tone<T>()), out_val);
            __threadfence();
            atomicXor(&wg_flags[first_wg_in_row], 1u);
        }
        const int64_t vs = wg * AD_MULT * AD_BLOCK + row_offset - A.base;
        const int64_t ve = min(A.p(row + 1) - A.base, vs + (int64_t)(AD_MULT * AD_BLOCK));
        for (int64_t j = vs + lid; j < ve; j += AD_WG)
            temp_sum = amd::fma(amd::mul(al, A.v<T>(j, conj)), v.xv<T>(A.c(j) - A.base), temp_sum);
        partialSums[lid] = temp_sum;
        __syncthreads();
        block_sum<T, AD_WG>(lid, partialSums);
        if (lid == 0) {
            if (gid != first_wg_in_row) {
                while (atomicMax(&wg_flags[first_wg_in_row], 0u) == compare_value) {
                }
                wg_flags[gid] ^= 1u;
            }
            atomic_add(y + row, partialSums[0]);
        }
    }
}
INST_V(csrmvn_adaptive, AD_P, (conj, nnz, row_blocks, wg_flags, wg_ids, alpha, A, v, beta))

// binSearch of csrmv_symm_device.h.
__device__ __forceinline__ int64_t bin_search(const Csr& A, int64_t row, int64_t stop_row, int64_t n) {
    int64_t l = row, r = stop_row - 1;
    while (l < r) {
        if (l == r - 1) break;
        const int64_t mid = (l + r) / 2;
        if (n >= A.p(mid) - A.base) l = mid;
        else r = mid;
    }
    return (n >= A.p(r) - A.base) ? r : l;
}

__device__ __forceinline__ int lower_pow2(int num) {
    num--;
    num |= num >> 1;
    num |= num >> 2;
    num |= num >> 4;
    num |= num >> 8;
    num |= num >> 16;
    num++;
    num >>= 1;
    return num;
}

// The tree of csrmvn_symm(_large)_adaptive_device's reduction: partial_sums[lid] += (p[lid + s] + p[lid + 2 s]) +
// p[lid + 3 s] for s = 256, 64, 16, 4, 1.
template <class T> __device__ __forceinline__ void symm_reduce(int lid, T* p) {
    for (int s = 256; s >= 1; s >>= 2) {
        if (lid < s) p[lid] = amd::add(p[lid], amd::add(amd::add(p[lid + s], p[lid + 2 * s]), p[lid + 3 * s]));
        __syncthreads();
    }
}

// The rows of a block one at a time, each reduced over the workgroup and added to y atomically, then the
// transposed (strictly off-diagonal) entries added atomically: the short-block branch of
// csrmvn_symm_adaptive_device and all of csrmvn_symm_large_adaptive_device.
template <class T>
__device__ __forceinline__ void symm_rows(int lid, int conj, int64_t row, int64_t stop_row, T al, const Csr& A,
                                          const Vec& v, T* partial_sums) {
    T* y = v.yp<T>();
    for (int64_t my_row = row; my_row < stop_row; ++my_row) {
        const int64_t s = A.p(my_row) - A.base, e = A.p(my_row + 1) - A.base;
        T my_sum = tz<T>();
        for (int64_t j = s + lid; j < e; j += AD_WG)
            my_sum = amd::fma(A.v<T>(j, conj), v.xv<T>(A.c(j) - A.base), my_sum);
        partial_sums[lid] = my_sum;
        __syncthreads();
        symm_reduce(lid, partial_sums);
        if (lid == 0) atomic_add(&y[my_row], amd::mul(al, partial_sums[0]));
    }
    const int64_t vs = A.p(row) - A.base, ve = A.p(stop_row) - A.base;
    for (int64_t j = vs + lid; j < ve; j += AD_WG) {
        const int64_t my_row = bin_search(A, row, stop_row, j);
        const int64_t my_col = A.c(j) - A.base;
        if (my_col != my_row)
            atomic_add(&y[my_col], amd::mul(amd::mul(al, A.v<T>(j, conj)), v.xv<T>(my_row)));
    }
}

// csrmvn_symm_adaptive_device<1024, 256> (y scaled by beta beforehand); its dynamic shared memory holds max_rows
// (rounded up to a power of two of at least 64) values.
#define SYM_P(T) int32_t conj, int64_t nnz, int64_t max_rows, const void* row_blocks, Sc alpha, Csr A, Vec v, Sc beta
template <class T> __device__ void csrmvn_symm_adaptive(SYM_P(T)) {
    const T al = alpha.get<T>(), be = beta.get<T>();
    if (is0(al) && is1(be)) return;
    __shared__ T partial_sums[AD_BLOCK];
    extern __shared__ __align__(16) char cols_in_rows[];
    T* scols = (T*)cols_in_rows;
    T* y = v.yp<T>();
    const int64_t gid = blockIdx.x;
    const int lid = threadIdx.x;
    for (int i = 0; i < AD_BLOCK; i += AD_WG) partial_sums[lid + i] = tz<T>();
    __syncthreads();
    const int64_t row = ldi(row_blocks, A.it, gid), stop_row = ldi(row_blocks, A.it, gid + 1);
    if (stop_row - row > 2) {
        const int possible = (int)(blockDim.x / (stop_row - row));
        const int nred = lower_pow2(possible);
        int64_t local_row = row + lid;
        const int64_t col = A.p(row) + lid - A.base;
        const int64_t last = A.p(stop_row) - A.base;
        const bool full = col + AD_BLOCK - AD_WG < nnz;
        const int64_t max_to_load = A.p(stop_row) - A.p(row);
        if (full) {
            for (int i = 0; i < AD_BLOCK; i += AD_WG) partial_sums[lid + i] = amd::mul(al, A.v<T>(col + i, conj));
        } else {
            for (int64_t i = 0; lid + i < max_to_load; i += AD_WG)
                partial_sums[lid + i] = amd::mul(al, A.v<T>(col + i, conj));
        }
        for (int64_t l = lid; l < max_rows; l += AD_WG) scols[l] = tz<T>();
        __syncthreads();
        const int64_t stop_cols_idx = (stop_row < max_rows) ? 0 : (stop_row - max_rows);
        auto entry = [&](int64_t i) {
            const int64_t my_row = bin_search(A, row, stop_row, col + i);
            const int64_t my_col = A.c(col + i) - A.base;
            if (my_col != my_row && col + i < last) {
                const T t = amd::mul(partial_sums[lid + i], v.xv<T>(my_row));
                if (my_col >= stop_cols_idx && my_col < stop_row) atomic_add(&scols[my_col - stop_cols_idx], t);
                else atomic_add(&y[my_col], t);
            }
            partial_sums[lid + i] = amd::mul(partial_sums[lid + i], v.xv<T>(my_col));
        };
        if (full) {
            for (int i = 0; i < AD_BLOCK; i += AD_WG) entry(i);
        } else {
            for (int64_t i = 0; lid + i < max_to_load; i += AD_WG) entry(i);
        }
        __syncthreads();
        const int64_t end_cols_idx = (stop_row < max_rows) ? stop_row : max_rows;
        for (int64_t l = lid; l < end_cols_idx - (stop_row - row); l += AD_WG)
            atomic_add(&y[stop_cols_idx + l], scols[l]);
        __syncthreads();
        if (nred > 1) {
            T temp = tz<T>();
            const int st = lid / nred;
            const int tib = lid & (nred - 1);
            if (st < stop_row - row) {
                const int64_t first = A.p(row + st) - A.p(row), lastv = A.p(row + st + 1) - A.p(row);
                const int64_t work = (lastv - first) / nred;
                for (int64_t i = 0; i < work; i++) temp = amd::add(temp, partial_sums[first + i * nred + tib]);
                const int64_t cur = first + nred * work;
                if (tib < lastv - cur) temp = amd::add(temp, partial_sums[cur + tib]);
            }
            __syncthreads();
            partial_sums[lid] = temp;
            __syncthreads();
            temp = tz<T>();
            if (lid < stop_row - row) {
                for (int i = 0; i < nred; i++) temp = amd::add(temp, partial_sums[lid * nred + i]);
                temp = amd::add(temp, scols[lid + (end_cols_idx - (stop_row - row))]);
                atomic_add(&y[row + lid], temp);
            }
        } else {
            while (local_row < stop_row) {
                const int64_t first = A.p(local_row) - A.p(row), lastv = A.p(local_row + 1) - A.p(row);
                T temp = tz<T>();
                for (int64_t k = first; k < lastv; k++) temp = amd::add(temp, partial_sums[k]);
                temp = amd::add(temp, scols[end_cols_idx - stop_row + local_row]);
                atomic_add(&y[local_row], temp);
                local_row += blockDim.x;
            }
        }
    } else {
        symm_rows(lid, conj, row, stop_row, al, A, v, partial_sums);
    }
}
INST_V(csrmvn_symm_adaptive, SYM_P, (conj, nnz, max_rows, row_blocks, alpha, A, v, beta))

#define SYML_P(T) int32_t conj, int64_t nnz, const void* row_blocks, Sc alpha, Csr A, Vec v, Sc beta
template <class T> __device__ void csrmvn_symm_large_adaptive(SYML_P(T)) {
    const T al = alpha.get<T>(), be = beta.get<T>();
    if (is0(al) && is1(be)) return;
    __shared__ T partial_sums[AD_BLOCK];
    const int lid = threadIdx.x;
    for (int i = 0; i < AD_BLOCK; i += AD_WG) partial_sums[lid + i] = tz<T>();
    __syncthreads();
    const int64_t row = ldi(row_blocks, A.it, blockIdx.x), stop_row = ldi(row_blocks, A.it, blockIdx.x + 1);
    symm_rows(lid, conj, row, stop_row, al, A, v, partial_sums);
}
INST_V(csrmvn_symm_large_adaptive, SYML_P, (conj, nnz, row_blocks, alpha, A, v, beta))

// ---- LRB ----

// The bin of a row of `len` entries: ceil(log2(len)), in single precision for 32-bit offsets
// (rocsparse::log2(int32_t) is log2f) and double for 64-bit ones; 0 for an empty row.
__device__ __forceinline__ uint32_t lrb_bin(int64_t len, int32_t it) {
    if (len == 0) return 0u;
    return it == RSP_I64 ? (uint32_t)ceil(log2((double)len)) : (uint32_t)ceilf(log2f((float)len));
}

// csrmvn_preprocess_device_32_bins_3phase_phase1<256> (256 blocks).
extern "C" __global__ void lrb_phase1(int64_t m, const void* ptr, int32_t it, void* scratch, void* nbins,
                                      int32_t jt) {
    for (int64_t i = (int64_t)blockIdx.x * 256 + threadIdx.x; i < m; i += 256 * (int64_t)gridDim.x) {
        const uint32_t b = lrb_bin(ldi(ptr, it, i + 1) - ldi(ptr, it, i), it);
        const int64_t slot = jt == RSP_I64 ? (int64_t)atomicAdd((unsigned long long*)nbins + b, 1ull)
                                           : (int64_t)atomicAdd((int32_t*)nbins + b, 1);
        sti(scratch, jt, i, slot);
    }
}

// phase2: an exclusive scan of the 32 bin counts, by one thread.
extern "C" __global__ void lrb_phase2(void* nbins, int32_t jt) {
    int64_t acc = 0;
    for (int i = 0; i < 32; i++) {
        const int64_t t = ldi(nbins, jt, i);
        sti(nbins, jt, i, acc);
        acc += t;
    }
}

// phase3: each row at its bin's offset plus its place in the bin.
extern "C" __global__ void lrb_phase3(int64_t m, const void* ptr, int32_t it, const void* scratch,
                                      const void* nbins, void* bins, int32_t jt) {
    for (int64_t i = (int64_t)blockIdx.x * 256 + threadIdx.x; i < m; i += 256 * (int64_t)gridDim.x) {
        const uint32_t b = lrb_bin(ldi(ptr, it, i + 1) - ldi(ptr, it, i), it);
        sti(bins, jt, ldi(nbins, jt, b) + ldi(scratch, jt, i), i);
    }
}

#define LRB_P(T)                                                                                                   \
    int32_t conj, int64_t nnz, const void* rows_bins, const void* n_rows_bins, uint32_t bin_id, Sc alpha, Csr A,   \
        Vec v, Sc beta

// The stores of csrmvn_lrb_short_rows(_2)_device: entry (base_idx + lid) of the LDS holds alpha A x of its row's
// entry, 0 past the row's end.
template <class T>
__device__ __forceinline__ void lrb_short_load(T* sums, uint32_t lds_elems, uint32_t wg_row_start, uint32_t wg_row_end,
                                               int64_t bin_start, uint32_t bin_id, int conj, T al, const Csr& A,
                                               const Vec& v, const void* rows_bins) {
    const uint32_t lid = threadIdx.x;
    for (uint32_t base_idx = 0; base_idx < lds_elems; base_idx += 256) {
        const uint32_t row_idx = wg_row_start + ((base_idx + lid) >> bin_id);
        if (row_idx < wg_row_end) {
            const int64_t row_id = ldi(rows_bins, A.jt, row_idx + bin_start);
            const int64_t rs = A.p(row_id) - A.base, re = A.p(row_id + 1) - A.base;
            const uint32_t k = lid & ((1u << bin_id) - 1);
            sums[base_idx + lid] =
                k < re - rs ? amd::mul(amd::mul(al, A.v<T>(rs + k, conj)), v.xv<T>(A.c(rs + k) - A.base)) : tz<T>();
        }
    }
}

// The row sums of the LDS (acc += each of the row's 2^bin_id entries) and y.
template <class T>
__device__ __forceinline__ void lrb_short_row(const T* sums, uint32_t off, int64_t row_id, uint32_t bin_id, T be,
                                              T* y) {
    T acc = tz<T>();
    for (uint32_t idx = 0; idx < (1u << bin_id); idx++) acc = amd::add(acc, sums[(off << bin_id) + idx]);
    if (!is0(be)) acc = amd::fma(be, y[row_id], acc);
    y[row_id] = acc;
}

// csrmvn_lrb_short_rows_device<256>: (256 << bin_id) values of dynamic shared memory.
template <class T> __device__ void lrb_short(LRB_P(T)) {
    const T al = alpha.get<T>(), be = beta.get<T>();
    if (is0(al) && is1(be)) return;
    extern __shared__ __align__(16) char smem[];
    T* sums = (T*)smem;
    const int64_t bin_start = ldi(n_rows_bins, A.jt, bin_id);
    const int64_t bin_rows = ldi(n_rows_bins, A.jt, bin_id + 1) - bin_start;
    const uint32_t wg_row_start = blockIdx.x * 256;
    const uint32_t wg_row_end = min(wg_row_start + 256, (uint32_t)bin_rows);
    lrb_short_load(sums, 256u << bin_id, wg_row_start, wg_row_end, bin_start, bin_id, conj, al, A, v, rows_bins);
    __syncthreads();
    if (threadIdx.x < wg_row_end - wg_row_start)
        lrb_short_row(sums, threadIdx.x, ldi(rows_bins, A.jt, bin_start + wg_row_start + threadIdx.x), bin_id, be,
                      v.yp<T>());
}
INST_V(lrb_short, LRB_P, (conj, nnz, rows_bins, n_rows_bins, bin_id, alpha, A, v, beta))

// csrmvn_lrb_short_rows_2_device<256, 1024>.
template <class T> __device__ void lrb_short2(LRB_P(T)) {
    const T al = alpha.get<T>(), be = beta.get<T>();
    if (is0(al) && is1(be)) return;
    __shared__ T sums[1024];
    const int64_t bin_start = ldi(n_rows_bins, A.jt, bin_id);
    const int64_t bin_rows = ldi(n_rows_bins, A.jt, bin_id + 1) - bin_start;
    const uint32_t rows_per_wg = 1024u >> bin_id;
    const uint32_t wg_row_start = blockIdx.x * rows_per_wg;
    const uint32_t wg_row_end = min(wg_row_start + rows_per_wg, (uint32_t)bin_rows);
    lrb_short_load(sums, 1024, wg_row_start, wg_row_end, bin_start, bin_id, conj, al, A, v, rows_bins);
    __syncthreads();
    for (uint32_t rb = 0; rb < rows_per_wg; rb += 256) {
        const uint32_t r = rb + threadIdx.x;
        if (r < wg_row_end - wg_row_start)
            lrb_short_row(sums, r, ldi(rows_bins, A.jt, bin_start + wg_row_start + r), bin_id, be, v.yp<T>());
    }
}
INST_V(lrb_short2, LRB_P, (conj, nnz, rows_bins, n_rows_bins, bin_id, alpha, A, v, beta))

// csrmvn_lrb_medium_rows_warp_reduce_device<256, W>: a wavefront per row.
#define LRBW_P(T)                                                                                                  \
    int32_t W, int32_t conj, int64_t nnz, int64_t count, const void* rows_bins, const void* n_rows_bins, uint32_t bin_id,     \
        Sc alpha, Csr A, Vec v, Sc beta
template <class T> __device__ void lrb_medium_warp(LRBW_P(T)) {
    const T al = alpha.get<T>(), be = beta.get<T>();
    if (is0(al) && is1(be)) return;
    const int lid = threadIdx.x & (W - 1), wid = threadIdx.x / W;
    const int64_t gid = (256 / W) * (int64_t)blockIdx.x + wid;
    if (gid >= count) return;
    const int64_t row = ldi(rows_bins, A.jt, ldi(n_rows_bins, A.jt, bin_id) + gid);
    T sum = tz<T>();
    const int64_t s = A.p(row) - A.base, e = A.p(row + 1) - A.base;
    for (int64_t j = s + lid; j < e; j += W)
        sum = amd::fma(amd::mul(al, A.v<T>(j, conj)), v.xv<T>(A.c(j) - A.base), sum);
    sum = wf_sum(sum, W);
    if (lid == W - 1) {
        T* y = v.yp<T>();
        if (!is0(be)) sum = amd::fma(be, y[row], sum);
        y[row] = sum;
    }
}
INST_V(lrb_medium_warp, LRBW_P, (W, conj, nnz, count, rows_bins, n_rows_bins, bin_id, alpha, A, v, beta))

// csrmvn_lrb_medium_rows_device<256>: a workgroup per row.
template <class T> __device__ void lrb_medium(LRB_P(T)) {
    const T al = alpha.get<T>(), be = beta.get<T>();
    if (is0(al) && is1(be)) return;
    __shared__ T sums[256];
    const int lid = threadIdx.x;
    const int64_t row = ldi(rows_bins, A.jt, ldi(n_rows_bins, A.jt, bin_id) + blockIdx.x);
    T sum = tz<T>();
    const int64_t s = A.p(row) - A.base, e = A.p(row + 1) - A.base;
    for (int64_t j = s + lid; j < e; j += 256)
        sum = amd::fma(amd::mul(al, A.v<T>(j, conj)), v.xv<T>(A.c(j) - A.base), sum);
    sums[lid] = sum;
    __syncthreads();
    block_sum<T, 256>(lid, sums);
    if (lid == 0) {
        T* y = v.yp<T>();
        sum = sums[0];
        if (!is0(be)) sum = amd::fma(be, y[row], sum);
        y[row] = sum;
    }
}
INST_V(lrb_medium, LRB_P, (conj, nnz, rows_bins, n_rows_bins, bin_id, alpha, A, v, beta))

// csrmvn_lrb_long_rows_device<256, 3>: workgroups of 768 entries of a row each, added into y atomically, the
// first scaling y by beta.
#define LRBL_P(T)                                                                                                  \
    int32_t conj, int64_t nnz, uint32_t* wg_flags, const void* rows_bins, const void* n_rows_bins, uint32_t bin_id, \
        Sc alpha, Csr A, Vec v, Sc beta
template <class T> __device__ void lrb_long(LRBL_P(T)) {
    const T al = alpha.get<T>(), be = beta.get<T>();
    if (is0(al) && is1(be)) return;
    __shared__ T sums[256];
    const int lid = threadIdx.x;
    const int64_t gid = blockIdx.x;
    T* y = v.yp<T>();
    const int64_t bin_start = ldi(n_rows_bins, A.jt, bin_id);
    const uint32_t wgs_per_row = ((1u << bin_id) - 1) / (AD_MULT * 256) + 1;
    const int64_t row_idx = gid / wgs_per_row, wg = gid % wgs_per_row;
    const int64_t row = ldi(rows_bins, A.jt, bin_start + row_idx);
    const int64_t vs = wg * AD_MULT * 256 + A.p(row) - A.base;
    const int64_t ve = min(A.p(row + 1) - A.base, vs + (int64_t)(AD_MULT * 256));
    T sum = tz<T>();
    const int64_t first_wg_in_row = gid - wg;
    const uint32_t compare_value = ((volatile uint32_t*)wg_flags)[gid];
    if (gid == first_wg_in_row && lid == 0) {
        const T out_val = y[row];
        sum = amd::mul(amd::sub(be, tone<T>()), out_val);
        __threadfence();
        atomicXor(&wg_flags[first_wg_in_row], 1u);
    }
    for (int64_t j = vs + lid; j < ve; j += 256)
        sum = amd::fma(amd::mul(al, A.v<T>(j, conj)), v.xv<T>(A.c(j) - A.base), sum);
    sums[lid] = sum;
    __syncthreads();
    block_sum<T, 256>(lid, sums);
    if (lid == 0) {
        if (gid != first_wg_in_row) {
            while (atomicMax(&wg_flags[first_wg_in_row], 0u) == compare_value) {
            }
            wg_flags[gid] ^= 1u;
        }
        atomic_add(y + row, sums[0]);
    }
}
INST_V(lrb_long, LRBL_P, (conj, nnz, wg_flags, rows_bins, n_rows_bins, bin_id, alpha, A, v, beta))

// ---- nnzsplit ----

// csrmv_determine_block_starts<256, NPT, false>: startingIds[b] = the last row starting in or spanning nnz block b.
extern "C" __global__ void nnzsplit_starts(int64_t m, const void* ptr, int32_t it, int64_t base, void* ids,
                                           int32_t jt, int64_t npt) {
    const int64_t per_block = npt * 256;
    const int64_t id = (int64_t)blockIdx.x * blockDim.x + threadIdx.x;
    if (id > m) return;
    const int64_t a = ldi(ptr, it, id) - base;
    const int64_t b = ldi(ptr, it, min(id + 1, m)) - base;
    int64_t a_block = (a + per_block - 1) / per_block;
    const int64_t b_block = (b - 1) / per_block;
    if (a != b)
        for (; a_block <= b_block; ++a_block) sti(ids, jt, a_block, id);
    if (id == m) sti(ids, jt, (b + per_block - 1) / per_block, id - 1);
}

// rocsparse::dichotomic_search through csrmv_nnzsplit_get_row_index.
__device__ __forceinline__ int64_t nnz_row(int64_t left, int64_t right, int64_t offset, int64_t local, int64_t nnz,
                                           const Csr& A) {
    const int64_t val = offset + local + A.base, max_val = nnz + A.base;
    if (val < max_val) {
        while (left < right) {
            const int64_t mid = (left + right) / 2;
            if (A.p(mid + 1) <= val) left = mid + 1;
            else right = mid;
        }
        return left;
    }
    return 0;
}

// The barrier of a wavefront of W lanes (32 or 64).
__device__ __forceinline__ void wbar(int W) {
    if (W == 32) __syncwarp();
    else wf_bar();
}

// Lane-to-lane operations of a wavefront of W lanes (32 or 64) through `buf` (a value per thread of the block).
template <class V> __device__ __forceinline__ V wf_up(V v, int d, V* buf, int W) {
    buf[threadIdx.x] = v;
    wbar(W);
    const V r = (threadIdx.x & (W - 1)) >= (unsigned)d ? buf[threadIdx.x - d] : v;
    wbar(W);
    return r;
}
template <class V> __device__ __forceinline__ V wf_down(V v, int d, V* buf, int W) {
    buf[threadIdx.x] = v;
    wbar(W);
    const V r = (threadIdx.x & (W - 1)) + d < (unsigned)W ? buf[threadIdx.x + d] : v;
    wbar(W);
    return r;
}
__device__ __forceinline__ bool wf_any(bool p, int* buf, int W) {
    const int w = __any_sync(0xffffffffu, p);
    if (W == 32) return w;
    if ((threadIdx.x & 31) == 0) buf[threadIdx.x >> 5] = w;
    wbar(W);
    const bool r = buf[(threadIdx.x >> 5) & ~1] | buf[((threadIdx.x >> 5) & ~1) + 1];
    wbar(W);
    return r;
}

// rocsparse::wfsegmented_reduce<W>: an inclusive scan of the lanes of each run of equal rows (val += the value
// j lanes to the left when that lane has the same row, for j = 1, 2, .., W / 2).
template <class T> __device__ __forceinline__ T wf_segmented(int64_t row, T val, int64_t* rbuf, T* vbuf, int W) {
    const unsigned lid = threadIdx.x & (W - 1);
    for (int j = 1; j < W; j <<= 1) {
        const int64_t left_row = wf_up(row, j, rbuf, W);
        const T left_val = wf_up(val, j, vbuf, W);
        if (row == left_row && lid >= (unsigned)j) val = amd::add(val, left_val);
    }
    return val;
}

// rocsparse::atomic_add_check: no addition of zero.
template <class T> __device__ __forceinline__ void add_check(T* p, T v) {
    if (!is0(v)) atomic_add(p, v);
}

// csrmv_nnzsplit_device<256, NPT, W, false> (y scaled by beta beforehand): blocks of NPT * 256 entries, each
// wavefront's sums reduced by runs of rows and added to y atomically.
#define NS_P(T) int32_t npt, int32_t W, int32_t conj, int64_t nnz, Sc alpha, Csr A, const void* ids, Vec v
template <class T> __device__ void nnzsplit(NS_P(T)) {
    const T al = alpha.get<T>();
    if (is0(al)) return;
    __shared__ int64_t rbuf[256];
    __shared__ T vbuf[256];
    __shared__ int abuf[8];
    T* y = v.yp<T>();
    const int64_t per_block = (int64_t)npt * 256;
    int64_t start = (int64_t)blockIdx.x * per_block;
    const int64_t b_start = ldi(ids, A.jt, blockIdx.x);
    const int64_t b_num = ldi(ids, A.jt, blockIdx.x + 1) - b_start + 1;
    const uint32_t tid = threadIdx.x, lid = tid & (W - 1), wid = tid / W;
    T values[8];
    {
        int64_t idx = start + wid * npt * W + lid;
        for (int i = 0; i < npt; ++i, idx += W)
            values[i] = idx < nnz ? amd::mul(A.v<T>(idx, conj), v.xv<T>(A.c(idx) - A.base)) : tz<T>();
    }
    if (b_num == 1) {
        T value = tz<T>();
        for (int i = 0; i < npt; ++i) value = amd::add(value, values[i]);
        __shared__ T shared_val[256];
        shared_val[tid] = value;
        __syncthreads();
        block_sum<T, 256>(tid, shared_val);
        if (tid == 0) add_check(&y[b_start], amd::mul(al, shared_val[0]));
        return;
    }
    // get_coalesced_row_indices<256, 64, NPT>.
    int64_t rows[8];
    {
        const int64_t left_init = b_start, right_init = b_start + b_num;
        const int64_t w_offset = start + wid * (W * npt);
        int64_t left = left_init;
        int64_t local_idx = lid;
        rows[npt - 1] = nnz_row(left, right_init, w_offset, local_idx + (npt - 1) * W, nnz, A);
        const int64_t right = rows[npt - 1] != 0 ? rows[npt - 1] : right_init;
        for (int i = 0; i < npt - 1; ++i) {
            rows[i] = nnz_row(left, right, w_offset, local_idx, nnz, A);
            local_idx += W;
            left = rows[i] != 0 ? rows[i] : left_init;
        }
    }
    T sum = tz<T>();
    int64_t prevrow = -1;
    for (int i = 0; i < npt - 1; ++i) {
        const int64_t cur = rows[i];
        const int64_t left_row = wf_up(cur, 1, rbuf, W), right_row = wf_down(cur, 1, rbuf, W);
        const bool pred = left_row != cur || right_row != cur || cur == -1 || (prevrow >= 0 && prevrow != cur);
        if (wf_any(pred, abuf, W)) {
            sum = wf_sum(sum, W);
            if (lid == W - 1 && prevrow >= 0) add_check(&y[prevrow], amd::mul(al, sum));
            sum = wf_segmented(cur, values[i], rbuf, vbuf, W);
            if (lid < W - 1) {
                if (cur != right_row && cur >= 0) add_check(&y[cur], amd::mul(al, sum));
            } else if (cur >= 0) {
                add_check(&y[cur], amd::mul(al, sum));
            }
            sum = tz<T>();
            prevrow = -1;
        } else {
            sum = amd::add(sum, values[i]);
            prevrow = cur;
        }
    }
    const int64_t last = rows[npt - 1];
    const int64_t right_row = wf_down(last, 1, rbuf, W);
    sum = wf_sum(sum, W);
    if (lid == W - 1 && prevrow >= 0) add_check(&y[prevrow], amd::mul(al, sum));
    sum = wf_segmented(last, values[npt - 1], rbuf, vbuf, W);
    if (lid < W - 1) {
        if (last != right_row && last >= 0) add_check(&y[last], amd::mul(al, sum));
    } else if (last >= 0) {
        add_check(&y[last], amd::mul(al, sum));
    }
}
INST_V(nnzsplit, NS_P, (npt, W, conj, nnz, alpha, A, ids, v))

// csrmvt_nnzsplit_device<256, NPT>: y[col] += A[row, col] (alpha x[row]) atomically (the diagonal skipped for a
// symmetric matrix).
#define NST_P(T) int32_t npt, int32_t skip_diag, int32_t conj, int64_t nnz, Sc alpha, Csr A, const void* ids, Vec v
template <class T> __device__ void nnzsplit_t(NST_P(T)) {
    const T al = alpha.get<T>();
    if (is0(al)) return;
    T* y = v.yp<T>();
    const int64_t per_block = (int64_t)npt * 256;
    const int64_t b_start = ldi(ids, A.jt, blockIdx.x);
    const int64_t b_num = ldi(ids, A.jt, blockIdx.x + 1) - b_start + 1;
    if (b_num == 1) {
        const T mul = amd::mul(al, v.xv<T>(b_start));
        if (is0(mul)) return;
        const uint32_t start_offset = (uint32_t)(blockIdx.x * per_block + threadIdx.x);
        for (int i = 0; i < npt; ++i) {
            const uint32_t t = i * 256 + start_offset;
            if (t < nnz) {
                const int64_t col = A.c(t) - A.base;
                if (skip_diag && col == b_start) continue;
                add_check(&y[col], amd::mul(A.v<T>(t, conj), mul));
            }
        }
        return;
    }
    T values[8];
    const uint64_t offset = (uint64_t)blockIdx.x * per_block + threadIdx.x * npt;
    for (int i = 0; i < npt; ++i)
        values[i] = offset < (uint64_t)nnz && offset + i < (uint64_t)nnz ? A.v<T>(offset + i, conj) : tz<T>();
    int64_t rows[8];
    int64_t left = b_start;
    for (int i = 0; i < npt; ++i) {
        rows[i] = nnz_row(left, b_start + b_num, (int64_t)offset, i, nnz, A);
        left = rows[i];
    }
    for (int i = 0; i < npt; ++i) values[i] = amd::mul(values[i], amd::mul(al, v.xv<T>(rows[i])));
    for (int i = 0; i < npt; ++i) {
        const int64_t col = offset < (uint64_t)nnz && offset + i < (uint64_t)nnz ? A.c(offset + i) - A.base : 0;
        if (skip_diag && col == rows[i]) continue;
        add_check(&y[col], values[i]);
    }
}
INST_V(nnzsplit_t, NST_P, (npt, skip_diag, conj, nnz, alpha, A, ids, v))
