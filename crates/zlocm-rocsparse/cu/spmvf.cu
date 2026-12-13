// rocSPARSE 7.2.4's SpMV kernels of the COO, COO AoS, ELL, sliced ELL and BSR formats (level2/coomv_device.h,
// rocsparse_coomv_impl.cpp, rocsparse_coomv_aos_impl.cpp, ellmv_device.h, sellmv_device.h,
// rocsparse_bsrxmv_spzl_*.cpp) and the scale_array of rocsparse_common.cpp, operation by operation, one CUDA thread
// per AMD lane (rsp.cuh). Each takes its arguments as one `P`; index arrays are read in their index type (ldi),
// values converted to the compute type T as rocSPARSE converts them (ldv); y is of type T (every SpMV precision).
#include "rsp.cuh"

#define OP_NONE 111
#define OP_CONJ 113
#define DIR_ROW 0

// The arguments (spmvf.rs's `P`).
struct P {
    const void* val; // values
    const void* row; // COO row indices, COO AoS index pairs, BSR row offsets, sliced ELL slice offsets
    const void* col; // COO, ELL, BSR and sliced ELL column indices
    const void* x;
    void* y;
    void* red_row; // coomvn_segmented_loops's row_block_red (int64_t) and val_block_red (T)
    void* red_val;
    int64_t m, n, nnz;
    int64_t it, jt;   // index types of `row` and `col`
    int64_t adt, xdt; // data types of the values and x
    int64_t base, trans, dir;
    int64_t dim; // ELL width, BSR block dimension, sliced ELL slice size
    int64_t aux; // coomv's loops; bsrxmvn's wavefront size; the sliced ELL threads per row
    Sc alpha, beta;
};

template <class T> __device__ __forceinline__ T aval(const P& p, int64_t k) { return ldv<T>(p.val, (int)p.adt, k); }
// conj(a) when c (common.cuh's cj, declared before int32_t's conj).
template <class T> __device__ __forceinline__ T cjg(T a, bool c) { return c ? conj(a) : a; }
template <class T> __device__ __forceinline__ T xval(const P& p, int64_t k) { return ldv<T>(p.x, (int)p.xdt, k); }

// ---- scale_array: y[i] = beta == 0 ? 0 : y[i] * beta, unless beta == 1 (scale_kernel<256>) ----
template <class T> __device__ void scale(P p) {
    const T beta = p.beta.get<T>();
    if (is1(beta)) return;
    const int64_t g = (int64_t)blockIdx.x * 256 + threadIdx.x;
    if (g >= p.m) return;
    T* y = (T*)p.y;
    y[g] = is0(beta) ? tz<T>() : amd::mul(y[g], beta);
}
#define PP(T) P p
INST_V(scale, PP, (p))

// ---- coomv (row-major segmented and atomic loops, transposed atomics) ----

// Entry idx of the COO (aos: interleaved) matrix: its row (-1 past nnz) and A(idx) * x(col).
template <class T> __device__ __forceinline__ void coo_entry(const P& p, bool aos, int64_t idx, int64_t& row, T& val) {
    if (idx < p.nnz) {
        int64_t col;
        if (aos) {
            row = ldi(p.row, (int)p.it, 2 * idx) - p.base;
            col = ldi(p.row, (int)p.it, 2 * idx + 1) - p.base;
        } else {
            row = ldi(p.row, (int)p.it, idx) - p.base;
            col = ldi(p.col, (int)p.it, idx) - p.base;
        }
        val = amd::mul(aval<T>(p, idx), xval<T>(p, col));
    } else {
        row = -1;
        val = tz<T>();
    }
}

// The segmented inclusive scan of a block of 256 (coomvn_segmented_loops_device and coomvn_atomic_loops_device).
template <class T> __device__ __forceinline__ T coo_scan(int64_t* srow, T* sval, int tid, int64_t row, T val) {
    for (int j = 1; j < 256; j <<= 1) {
        if (tid >= j && row == srow[tid - j]) val = amd::add(val, sval[tid - j]);
        __syncthreads();
        sval[tid] = val;
        __syncthreads();
    }
    return val;
}

// coomvn_segmented_loops<256> (aux = 0) or coomvn_atomic_loops<256, LOOPS> (aux = LOOPS) of the COO or COO AoS
// matrix; `loops` is nloops (segmented) or LOOPS.
template <class T> __device__ void coo_loops(P p, int64_t aos, int64_t atomic, int64_t loops) {
    const T alpha = p.alpha.get<T>();
    if (is0(alpha)) return;
    __shared__ int64_t srow[256];
    __shared__ T sval[256];
    T* y = (T*)p.y;
    const int tid = threadIdx.x;
    int64_t idx = (int64_t)blockIdx.x * loops * 256 + tid;
    int64_t row;
    T val;
    coo_entry<T>(p, aos, idx, row, val);
    srow[tid] = row;
    sval[tid] = val;
    __syncthreads();
    val = coo_scan<T>(srow, sval, tid, row, val);
    if (tid < 255 && row != srow[tid + 1] && row >= 0) {
        if (atomic) atomic_add(&y[row], amd::mul(alpha, val));
        else y[row] = amd::fma(alpha, val, y[row]);
    }
    for (int64_t i = 0; i < loops - 1; i++) {
        idx += 256;
        coo_entry<T>(p, aos, idx, row, val);
        if (tid == 0) {
            const int64_t prevrow = srow[255];
            if (row == prevrow) {
                val = amd::add(val, sval[255]);
            } else if (prevrow >= 0) {
                if (atomic) atomic_add(&y[prevrow], amd::mul(alpha, sval[255]));
                else y[prevrow] = amd::fma(alpha, sval[255], y[prevrow]);
            }
        }
        __syncthreads();
        srow[tid] = row;
        sval[tid] = val;
        __syncthreads();
        val = coo_scan<T>(srow, sval, tid, row, val);
        if (tid < 255 && row != srow[tid + 1] && row >= 0) {
            if (atomic) atomic_add(&y[row], amd::mul(alpha, val));
            else y[row] = amd::fma(alpha, val, y[row]);
        }
    }
    if (tid == 255) {
        if (atomic) {
            if (row >= 0) atomic_add(&y[row], amd::mul(alpha, val));
        } else {
            ((int64_t*)p.red_row)[blockIdx.x] = row;
            ((T*)p.red_val)[blockIdx.x] = amd::mul(alpha, val);
        }
    }
}
#define PCOO(T) P p, int64_t aos, int64_t atomic, int64_t loops
INST_V(coo_loops, PCOO, (p, aos, atomic, loops))

// coomvn_segmented_loops_reduce<256> over the `aux` blocks' carries, one block.
template <class T> __device__ void coo_reduce(P p) {
    const T alpha = p.alpha.get<T>();
    if (is0(alpha)) return;
    __shared__ int64_t srow[256];
    __shared__ T sval[256];
    T* y = (T*)p.y;
    const int tid = threadIdx.x;
    const int64_t nblocks = p.aux;
    for (int64_t i = 0; i < nblocks; i += 256) {
        srow[tid] = (tid + i < nblocks) ? ((const int64_t*)p.red_row)[tid + i] : -1;
        sval[tid] = (tid + i < nblocks) ? ((const T*)p.red_val)[tid + i] : tz<T>();
        __syncthreads();
        // segmented_blockreduce<256>
        for (int j = 1; j < 256; j <<= 1) {
            T v = tz<T>();
            if (tid >= j && srow[tid] == srow[tid - j]) v = sval[tid - j];
            __syncthreads();
            sval[tid] = amd::add(sval[tid], v);
            __syncthreads();
        }
        const int64_t row = srow[tid];
        const int64_t rowp1 = (tid < 255) ? srow[tid + 1] : -1;
        if (row != rowp1 && row >= 0) y[row] = amd::add(y[row], sval[tid]);
        __syncthreads();
    }
}
INST_V(coo_reduce, PP, (p))

// coomvt_kernel<1024> / coomvt_aos_kernel<1024>: y[col] += alpha * op(A) * x[row], atomically.
template <class T> __device__ void coo_t(P p, int64_t aos) {
    const T alpha = p.alpha.get<T>();
    if (is0(alpha)) return;
    const int64_t gid = (int64_t)blockIdx.x * blockDim.x + threadIdx.x;
    if (gid >= p.nnz) return;
    int64_t row, col;
    if (aos) {
        row = ldi(p.row, (int)p.it, 2 * gid) - p.base;
        col = ldi(p.row, (int)p.it, 2 * gid + 1) - p.base;
    } else {
        row = ldi(p.row, (int)p.it, gid) - p.base;
        col = ldi(p.col, (int)p.it, gid) - p.base;
    }
    const T val = cjg(aval<T>(p, gid), p.trans == OP_CONJ);
    atomic_add(&((T*)p.y)[col], amd::mul(amd::mul(alpha, val), xval<T>(p, row)));
}
#define PAOS(T) P p, int64_t aos
INST_V(coo_t, PAOS, (p, aos))

// COO analysis (coomv_analysis_template, atomic algorithm): the stored entries of every row, then their maximum
// (csr_max_nnz_per_row of the row offsets coo2csr makes).
extern "C" __global__ void coo_count(P p, int32_t* count) {
    const int64_t i = (int64_t)blockIdx.x * blockDim.x + threadIdx.x;
    if (i >= p.nnz) return;
    const int64_t row = ldi(p.row, (int)p.it, i) - p.base;
    if (row >= 0 && row < p.m) atomicAdd(&count[row], 1);
}
extern "C" __global__ void coo_max(int64_t m, const int32_t* count, int32_t* max) {
    const int64_t i = (int64_t)blockIdx.x * blockDim.x + threadIdx.x;
    if (i < m) atomicMax(max, count[i]);
}

// ---- ellmv ----

// ellmvn_kernel<512>.
template <class T> __device__ void ell_n(P p) {
    const T alpha = p.alpha.get<T>(), beta = p.beta.get<T>();
    if (is0(alpha) && is1(beta)) return;
    const int64_t ai = (int64_t)blockIdx.x * 512 + threadIdx.x;
    if (ai >= p.m) return;
    T sum = tz<T>();
    for (int64_t q = 0; q < p.dim; ++q) {
        const int64_t idx = q * p.m + ai;
        const int64_t col = ldi(p.col, (int)p.it, idx) - p.base;
        if (col >= 0 && col < p.n) sum = amd::fma(aval<T>(p, idx), xval<T>(p, col), sum);
        else break;
    }
    T* y = (T*)p.y;
    if (!is0(beta)) y[ai] = amd::fma(beta, y[ai], amd::mul(alpha, sum));
    else y[ai] = amd::mul(alpha, sum);
}
INST_V(ell_n, PP, (p))

// ellmvt_kernel<1024>.
template <class T> __device__ void ell_t(P p) {
    const T alpha = p.alpha.get<T>();
    if (is0(alpha)) return;
    const int64_t ai = (int64_t)blockIdx.x * 1024 + threadIdx.x;
    if (ai >= p.m) return;
    const T row_val = amd::mul(alpha, xval<T>(p, ai));
    for (int64_t q = 0; q < p.dim; ++q) {
        const int64_t idx = q * p.m + ai;
        const int64_t col = ldi(p.col, (int)p.it, idx) - p.base;
        if (col >= 0 && col < p.n) {
            const T val = cjg(aval<T>(p, idx), p.trans == OP_CONJ);
            atomic_add(&((T*)p.y)[col], amd::mul(row_val, val));
        } else {
            break;
        }
    }
}
INST_V(ell_t, PP, (p))

// ---- sellmv ----

extern __shared__ __align__(16) unsigned char sell_smem[];

// sellmvn_kernel<8>: blocks (slice size, 8), a slice per block.
template <class T> __device__ void sell_n(P p) {
    const T alpha = p.alpha.get<T>(), beta = p.beta.get<T>();
    if (is0(alpha) && is1(beta)) return;
    const int64_t S = p.dim, TPR = 8;
    T* shared = (T*)sell_smem;
    const uint32_t tidx = threadIdx.x, tidy = threadIdx.y;
    const int64_t idx = S * tidy + tidx;
    const int64_t sliceid = (int64_t)gridDim.x * blockIdx.y + blockIdx.x;
    const int64_t row = S * sliceid + tidx;
    const int64_t start = row < p.m ? ldi(p.row, (int)p.it, sliceid) - p.base : 0;
    const int64_t end = row < p.m ? ldi(p.row, (int)p.it, sliceid + 1) - p.base : 0;
    T sum = tz<T>();
    for (int64_t j = start + idx; j < end; j += S * TPR) {
        const int64_t col = ldi(p.col, (int)p.jt, j) - p.base;
        if (col >= 0) sum = amd::fma(aval<T>(p, j), xval<T>(p, col), sum);
    }
    shared[idx] = sum;
    __syncthreads();
    // Levels 4, 2, 1; rocSPARSE's barrier sits in the branch (waves above the level skip it and exit).
    for (int level = 4; level > 0; level /= 2) {
        if (tidy < level && tidy + level < TPR) shared[idx] = amd::add(shared[idx], shared[idx + S * level]);
        __syncthreads();
    }
    if (row < p.m && tidy == 0) {
        T* y = (T*)p.y;
        if (is0(beta)) y[row] = amd::mul(alpha, shared[tidx]);
        else y[row] = amd::fma(beta, y[row], amd::mul(alpha, shared[tidx]));
    }
}
INST_V(sell_n, PP, (p))

// sellmvn_large_slice_kernel<256>: a slice per block of 256.
template <class T> __device__ void sell_nl(P p) {
    const T alpha = p.alpha.get<T>(), beta = p.beta.get<T>();
    if (is0(alpha) && is1(beta)) return;
    const int64_t S = p.dim;
    const int64_t sliceid = blockIdx.x;
    const int64_t iter = (S - 1) / 256 + 1;
    T* y = (T*)p.y;
    for (int64_t q = 0; q < iter; q++) {
        const int64_t local_row = 256 * q + threadIdx.x;
        const int64_t row = S * sliceid + local_row;
        const bool in = row < p.m && local_row < S;
        const int64_t start = in ? ldi(p.row, (int)p.it, sliceid) - p.base : 0;
        const int64_t end = in ? ldi(p.row, (int)p.it, sliceid + 1) - p.base : 0;
        T sum = tz<T>();
        for (int64_t j = start + local_row; j < end; j += S) {
            const int64_t col = ldi(p.col, (int)p.jt, j) - p.base;
            if (col >= 0) sum = amd::fma(aval<T>(p, j), xval<T>(p, col), sum);
        }
        if (in) {
            if (is0(beta)) y[row] = amd::mul(alpha, sum);
            else y[row] = amd::fma(beta, y[row], amd::mul(alpha, sum));
        }
    }
}
INST_V(sell_nl, PP, (p))

// sellmvt_kernel<8> (blocks (slice size, 8)) and sellmvt_large_slice_kernel<256> (large): atomics.
template <class T> __device__ void sell_t(P p, int64_t large) {
    const T alpha = p.alpha.get<T>();
    if (is0(alpha)) return;
    const int64_t S = p.dim;
    T* y = (T*)p.y;
    const bool cc = p.trans == OP_CONJ;
    if (!large) {
        const int64_t idx = S * threadIdx.y + threadIdx.x;
        const int64_t sliceid = (int64_t)gridDim.x * blockIdx.y + blockIdx.x;
        const int64_t row = S * sliceid + threadIdx.x;
        const int64_t start = row < p.m ? ldi(p.row, (int)p.it, sliceid) - p.base : 0;
        const int64_t end = row < p.m ? ldi(p.row, (int)p.it, sliceid + 1) - p.base : 0;
        // rocSPARSE reads x[row] for rows past m too (unused there); not read here.
        const T row_val = row < p.m ? amd::mul(alpha, xval<T>(p, row)) : tz<T>();
        for (int64_t j = start + idx; j < end; j += S * 8) {
            const int64_t col = ldi(p.col, (int)p.jt, j) - p.base;
            if (col >= 0) atomic_add(&y[col], amd::mul(cjg(aval<T>(p, j), cc), row_val));
        }
        return;
    }
    const int64_t sliceid = blockIdx.x;
    const int64_t iter = (S - 1) / 256 + 1;
    for (int64_t q = 0; q < iter; q++) {
        const int64_t local_row = 256 * q + threadIdx.x;
        const int64_t row = S * sliceid + local_row;
        const bool in = row < p.m && local_row < S;
        const int64_t start = in ? ldi(p.row, (int)p.it, sliceid) - p.base : 0;
        const int64_t end = in ? ldi(p.row, (int)p.it, sliceid + 1) - p.base : 0;
        const T row_val = in ? amd::mul(alpha, xval<T>(p, row)) : tz<T>();
        for (int64_t j = start + local_row; j < end; j += S) {
            const int64_t col = ldi(p.col, (int)p.jt, j) - p.base;
            if (col >= 0) atomic_add(&y[col], amd::mul(cjg(aval<T>(p, j), cc), row_val));
        }
    }
}
#define PLARGE(T) P p, int64_t large
INST_V(sell_t, PLARGE, (p, large))

// ---- bsrmv (bsrxmvn without mask or end pointers) ----

// y[row * D + i] = beta != 0 ? fma(beta, y, alpha * sum) : alpha * sum.
template <class T> __device__ __forceinline__ void bsr_out(const P& p, int64_t k, T alpha, T beta, T sum) {
    T* y = (T*)p.y;
    if (!is0(beta)) y[k] = amd::fma(beta, y[k], amd::mul(alpha, sum));
    else y[k] = amd::mul(alpha, sum);
}

// bsrxmvn_2x2, 3x3 and 4x4 <BLOCKSIZE, WFSIZE = aux>: a block row per WFSIZE lanes, each lane a block at a time.
template <class T, int D> __device__ void bsr_small(const P& p) {
    const T alpha = p.alpha.get<T>(), beta = p.beta.get<T>();
    if (is0(alpha) && is1(beta)) return;
    const int WF = (int)p.aux;
    const int64_t lid = threadIdx.x & (WF - 1), wid = threadIdx.x / WF;
    const int64_t row = (int64_t)blockIdx.x * (blockDim.x / WF) + wid;
    if (row >= p.m) return;
    const int64_t begin = ldi(p.row, (int)p.it, row) - p.base, end = ldi(p.row, (int)p.it, row + 1) - p.base;
    T sum[D];
    for (int r = 0; r < D; r++) sum[r] = tz<T>();
    for (int64_t j = begin + lid; j < end; j += WF) {
        const int64_t col = (ldi(p.col, (int)p.jt, j) - p.base) * D;
        const int64_t b = (int64_t)D * D * j;
        // Each sum adds its row's D products in column order, in either storage direction.
        if (p.dir == DIR_ROW) {
            for (int r = 0; r < D; r++)
                for (int c = 0; c < D; c++) sum[r] = amd::fma(aval<T>(p, b + r * D + c), xval<T>(p, col + c), sum[r]);
        } else {
            for (int c = 0; c < D; c++)
                for (int r = 0; r < D; r++) sum[r] = amd::fma(aval<T>(p, b + c * D + r), xval<T>(p, col + c), sum[r]);
        }
    }
    for (int r = 0; r < D; r++) sum[r] = wf_sum(sum[r], WF);
    if (lid == WF - 1)
        for (int r = 0; r < D; r++) bsr_out<T>(p, row * D + r, alpha, beta, sum[r]);
}
template <class T> __device__ void bsr_2(P p) { bsr_small<T, 2>(p); }
template <class T> __device__ void bsr_3(P p) { bsr_small<T, 3>(p); }
template <class T> __device__ void bsr_4(P p) { bsr_small<T, 4>(p); }
INST_V(bsr_2, PP, (p))
INST_V(bsr_3, PP, (p))
INST_V(bsr_4, PP, (p))

// bsrxmvn_5x5_kernel<50>, bsrxmvn_8x8_kernel<128>, bsrxmvn_16x16_kernel<256> and bsrxmvn_17_32_kernel<D> (D * D
// threads): a block row per block, a lane per entry of NBLOCKS = blockDim / D^2 blocks at a time, then the
// reduction of each variant in shared memory (its wavefront-synchronous steps separated by barriers here).
template <class T> __device__ void bsr_sq(P p) {
    const T alpha = p.alpha.get<T>(), beta = p.beta.get<T>();
    if (is0(alpha) && is1(beta)) return;
    __shared__ T s[1024];
    const int64_t D = p.dim, SQ = D * D;
    const int tid = threadIdx.x;
    const int64_t nblocks = blockDim.x / SQ;
    const int64_t lid = tid % D;
    const bool col_dir = p.dir != DIR_ROW;
    const int64_t idx = col_dir ? (tid / D) % D : lid;
    const int64_t row = blockIdx.x;
    const int64_t begin = ldi(p.row, (int)p.it, row) - p.base, end = ldi(p.row, (int)p.it, row + 1) - p.base;
    T sum = tz<T>();
    for (int64_t j = begin; j < end; j += nblocks) {
        const int64_t k = j + tid / SQ;
        if (k < end) {
            const int64_t col = (ldi(p.col, (int)p.jt, k) - p.base) * D;
            sum = amd::fma(aval<T>(p, k * SQ + tid % SQ), xval<T>(p, col + idx), sum);
        }
    }
    s[tid] = sum;
    __syncthreads();
#define STEP(cond, off)                                     \
    {                                                       \
        if (cond) s[tid] = amd::add(s[tid], s[tid + (off)]); \
        __syncthreads();                                    \
    }
    if (D == 5) {
        if (col_dir) {
            STEP(tid < 50 - 5 * 8, 5 * 8) STEP(tid < 5 * 4, 5 * 4) STEP(tid < 5 * 2, 5 * 2)
            if (tid < 5) sum = amd::add(s[tid], s[tid + 5]);
        } else {
            STEP(tid < 25, 25) STEP(lid < 1, 4) STEP(lid < 2, 2)
            if (tid < 5) sum = amd::add(s[tid * 5], s[tid * 5 + 1]);
        }
    } else if (D == 8) {
        if (col_dir) {
            STEP(tid < 64, 64) STEP(tid < 32, 32) STEP(tid < 16, 16)
            if (tid < 8) sum = amd::add(s[tid], s[tid + 8]);
        } else {
            STEP(tid < 64, 64) STEP(lid < 4, 4) STEP(lid < 2, 2)
            if (tid < 8) sum = amd::add(s[tid * 8], s[tid * 8 + 1]);
        }
    } else if (D == 16) {
        if (col_dir) {
            STEP(tid < 128, 128) STEP(tid < 64, 64) STEP(tid < 32, 32)
            if (tid < 16) sum = amd::add(s[tid], s[tid + 16]);
        } else {
            STEP(lid < 8, 8) STEP(lid < 4, 4) STEP(lid < 2, 2)
            if (tid < 16) sum = amd::add(s[tid * 16], s[tid * 16 + 1]);
        }
    } else {
        if (col_dir) {
            STEP(tid < SQ - D * 16, D * 16) STEP(tid < D * 8, D * 8) STEP(tid < D * 4, D * 4) STEP(tid < D * 2, D * 2)
            if (tid < D) sum = amd::add(s[tid], s[tid + D]);
        } else {
            STEP(lid < D - 16, 16) STEP(lid < 8, 8) STEP(lid < 4, 4) STEP(lid < 2, 2)
            if (tid < D) sum = amd::add(s[tid * D], s[tid * D + 1]);
        }
    }
#undef STEP
    if (tid < D) bsr_out<T>(p, row * D + tid, alpha, beta, sum);
}
INST_V(bsr_sq, PP, (p))

// sbsrxmvn_5x5_kernel (blocks (32, 8)) and sbsrxmvn_8x8_kernel (blocks (64, 4)) of float matrices and vectors: a
// block row per blockDim.x lanes, a lane per entry; each output row sums its lanes through a shuffle of width
// blockDim.x (shared memory here), then fma(beta, y, alpha * sum) (hipcc's contraction of beta * y + alpha * sum).
extern "C" __global__ void bsr_sf(P p) {
    const float alpha = p.alpha.get<float>(), beta = p.beta.get<float>();
    if (alpha == 0.0f && beta == 1.0f) return;
    __shared__ float sb[256];
    const int64_t D = p.dim, SQ = D * D;
    const int BX = blockDim.x;
    const int64_t local_i = threadIdx.x % D, local_j = threadIdx.x / D;
    const int64_t row = (int64_t)blockIdx.x * blockDim.y + threadIdx.y;
    const bool active = row < p.m && local_j < D;
    const float* val = (const float*)p.val;
    const float* x = (const float*)p.x;
    float* y = (float*)p.y;
    float fk = 0.0f;
    if (active) {
        const int64_t begin = ldi(p.row, (int)p.it, row) - p.base, end = ldi(p.row, (int)p.it, row + 1) - p.base;
        const int64_t o = p.dir == DIR_ROW ? local_j + local_i * D : local_i + local_j * D;
        for (int64_t off = begin; off < end; off++) {
            const int64_t jam0 = ldi(p.col, (int)p.jt, off) - p.base;
            fk = __fmaf_rn(val[SQ * off + o], x[local_j + jam0 * D], fk);
        }
    }
    const int lane = threadIdx.y * BX + threadIdx.x;
    sb[lane] = fk;
    __syncthreads();
    if (active) {
        float f1 = fk;
        for (int64_t s = 1; s < D; ++s) f1 = __fadd_rn(f1, sb[threadIdx.y * BX + local_i + s * D]);
        const int64_t g = local_i + row * D;
        f1 = __fmaf_rn(beta, y[g], __fmul_rn(alpha, f1));
        if (local_j == 0) y[g] = f1;
    }
}

// bsrxmvn_general_kernel<WFSIZE^2, WFSIZE = aux>: a block row per block, a wavefront group of WFSIZE lanes per row
// of a block (rows wid, wid + WFSIZE, ..), its lanes over the columns.
template <class T> __device__ void bsr_gen(P p) {
    const T alpha = p.alpha.get<T>(), beta = p.beta.get<T>();
    if (is0(alpha) && is1(beta)) return;
    const int WF = (int)p.aux;
    const int64_t D = p.dim;
    const int64_t lid = threadIdx.x & (WF - 1), wid = threadIdx.x / WF;
    const int64_t row = blockIdx.x;
    const int64_t begin = ldi(p.row, (int)p.it, row) - p.base, end = ldi(p.row, (int)p.it, row + 1) - p.base;
    for (int64_t bi = wid; bi < D; bi += WF) {
        T sum = tz<T>();
        for (int64_t j = begin; j < end; ++j) {
            const int64_t col = ldi(p.col, (int)p.jt, j) - p.base;
            for (int64_t bj = lid; bj < D; bj += WF) {
                const int64_t e = D * D * j + (p.dir == DIR_ROW ? bi * D + bj : bi + bj * D);
                sum = amd::fma(aval<T>(p, e), xval<T>(p, D * col + bj), sum);
            }
        }
        sum = wf_sum(sum, WF);
        if (lid == WF - 1) bsr_out<T>(p, row * D + bi, alpha, beta, sum);
    }
}
INST_V(bsr_gen, PP, (p))
