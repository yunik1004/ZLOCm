// rocSPARSE 7.2.4's kernels of SpMM (spmm.rs), reproduced operation by operation on rsp.cuh: csrmm (row split,
// merge path, nnz split; cscmm and bsrmm of blocks of 1 run them), coomm (atomic, segmented, segmented atomic),
// bsrmm (small, large_ext, general) and bellmm, and the scaling of C (scale_2d_array).
//
// The kernels are templates over the compute type T (C's type, which rocsparse_spmm makes equal to it); index
// types, A's and B's data types and the kernels' template parameters that shape loops (wavefront sizes, loop
// counts) are arguments. Every operation on values is an amd:: one, so the compiler contracts nothing. Lanes
// that exchange values within groups of up to 32 lanes use warp shuffles; groups of 64 lanes (AMD's wavefront)
// exchange them through shared memory. Where rocSPARSE's code relies on the lanes of a wavefront running in step
// (shared memory a group writes and reads back without a barrier), the group synchronizes explicitly.
#include "rsp.cuh"

// The block's place in the grid along y and z: AMD's grid takes up to 2^32 - 1 blocks in each dimension, CUDA's
// 65535 in y and z, so spmm.rs launches a larger grid in parts, each kernel receiving the part's offsets `o` (BY, BZ:
// the blockIdx.y and z of rocSPARSE's launch).
struct Off {
    int64_t y, z;
};
#define BY (blockIdx.y + o.y)
#define BZ (blockIdx.z + o.z)
#define WITH_O(...) (__VA_ARGS__, o)

// The kernels, T for each compute type: INST_V (rsp.cuh's) with the grid offsets; INST_B for blocks of up to 1024
// threads (their launch bounds).
#undef INST_V1
#define INST_V1(name, t, T, PARAMS, ARGS) \
    extern "C" __global__ void name##_##t(PARAMS(T), Off o) { name<T> WITH_O ARGS; }
#define INST_B1(name, t, T, PARAMS, ARGS) \
    extern "C" __global__ void __launch_bounds__(1024) name##_##t(PARAMS(T), Off o) { name<T> WITH_O ARGS; }
#define INST_B(name, PARAMS, ARGS)            \
    INST_B1(name, s, float, PARAMS, ARGS)     \
    INST_B1(name, d, double, PARAMS, ARGS)    \
    INST_B1(name, c, cf, PARAMS, ARGS)        \
    INST_B1(name, z, cd, PARAMS, ARGS)        \
    INST_B1(name, i, int32_t, PARAMS, ARGS)

// What every kernel reads: rocsparse_spmm's arguments as the format's routine receives them (spmm.rs `Mm`).
struct Mm {
    int64_t m, n, k, nnz;
    // CSR/BSR: row offsets (it), column indices (jt); CSC: column offsets, row indices; COO: row and column
    // indices (both it); BELL: block column indices (it).
    const void* ptr;
    const void* ind;
    const void* val;
    int64_t it, jt, at, base;
    // A's batch strides: of the offsets (sa) and of the indices and values (sv); COO: sv for all three.
    int64_t sa, sv;
    const void* b;
    int64_t bt, ldb, sb;
    void* c;
    int64_t ldc, sc, colc;
    int64_t ca, cb;
    Sc alpha, beta;
    // BSR/BELL: block dimension, blocks stored by rows, BELL's ell_cols; trans_B and order_B (BELL).
    int64_t bd, dirrow, ell, tb, ob_col;
    // The caller's buffer.
    void* buf;
};

// rocsparse::conj_val: the conjugate when c (rsp.cuh's conj, which covers int32_t).
template <class T> __device__ __forceinline__ T cjv(T a, int64_t c) { return c ? conj(a) : a; }
template <class T> __device__ __forceinline__ T ldA(const Mm& p, int64_t k) { return ldv<T>(p.val, (int)p.at, k); }
template <class T> __device__ __forceinline__ T ldB(const Mm& p, int64_t k) { return ldv<T>(p.b, (int)p.bt, k); }
__device__ __forceinline__ int64_t ldP(const Mm& p, int64_t k) { return ldi(p.ptr, (int)p.it, k); }
__device__ __forceinline__ int64_t ldJ(const Mm& p, int64_t k) { return ldi(p.ind, (int)p.jt, k); }
// Entry (r, c) of C (batch offset excluded).
__device__ __forceinline__ int64_t cix(const Mm& p, int64_t r, int64_t c) {
    return p.colc ? r + c * p.ldc : r * p.ldc + c;
}
// C[i] = alpha * sum, or fma(beta, C[i], alpha * sum) (the epilogue of the non-atomic kernels).
template <class T> __device__ __forceinline__ void put(T* c, int64_t i, T alpha, T beta, T sum) {
    c[i] = is0(beta) ? amd::mul(alpha, sum) : amd::fma(beta, c[i], amd::mul(alpha, sum));
}
// An index of type it stored at entry k.
__device__ __forceinline__ void sti(void* p, int64_t it, int64_t k, int64_t v) {
    if (it == RSP_I64)
        ((int64_t*)p)[k] = v;
    else
        ((int32_t*)p)[k] = (int32_t)v;
}
// The barrier of this thread's group of W lanes (W a power of two up to 64), what AMD's lockstep gives.
__device__ __forceinline__ void gsync(int W) {
    if (W == 64)
        wf_bar();
    else
        __syncwarp(group_mask(W));
}
// rocsparse::wfreduce_partial_sum<W, S>: lanes congruent modulo S summed over the W lanes of the group (DPP
// row_shr S.. then row_bcast; an xor butterfly, additions being commutative). W at most 32.
template <class T> __device__ __forceinline__ T part_sum(T v, int W, int S) {
    const unsigned mask = group_mask(W);
    for (int o = S; o < W; o <<= 1) v = amd::add(v, shfl_xor(mask, v, o));
    return v;
}
template <class T> __device__ __forceinline__ bool skip(T alpha, T beta) { return is0(alpha) && is1(beta); }

// ---- scale_2d_array (rocsparse_common.cpp, scale_2d_kernel<256>): C = beta C over m x n, batch BY ----
template <class T>
__device__ void scale2d(int64_t m, int64_t n, int64_t ld, int64_t stride, Sc s, T* c, int64_t colc, Off o) {
    const T v = s.get<T>();
    if (is1(v)) return;
    const int64_t gid = (int64_t)blockIdx.x * 256 + threadIdx.x, batch = BY;
    if (gid >= m * n) return;
    const int64_t wid = colc ? gid / m : gid / n, lid = colc ? gid % m : gid % n;
    T& x = c[lid + ld * wid + stride * batch];
    x = is0(v) ? tz<T>() : amd::mul(x, v);
}
#define P_SCALE(T) int64_t m, int64_t n, int64_t ld, int64_t stride, Sc s, T* c, int64_t colc
INST_V(scale2d, P_SCALE, (m, n, ld, stride, s, c, colc))

// ---- csrmm row split (csrmm_device_row_split.h) ----

// csrmmnn_row_split_shared_device<256, 8>: grid (m / 32, n / 8, batches).
template <class T> __device__ void rs_nn_shared(Mm p, Off o) {
    const T alpha = p.alpha.get<T>(), beta = p.beta.get<T>();
    if (skip(alpha, beta)) return;
    const int tid = threadIdx.x, W = 8;
    const int64_t gid = (int64_t)blockIdx.x * 256 + tid;
    const int lid = gid & (W - 1), wid = tid / W;
    const int64_t row = gid / W, col = lid + (int64_t)BY * W, batch = BZ;
    if (row >= p.m) return;
    const int64_t colB = col * p.ldb;
    __shared__ int64_t scol[256 / 8][8];
    __shared__ T sval[256 / 8][8];
    const int64_t rs = ldP(p, row + p.sa * batch) - p.base, re = ldP(p, row + 1 + p.sa * batch) - p.base;
    T sum = tz<T>();
    for (int64_t j = rs; j < re; j += W) {
        const int64_t k = j + lid;
        gsync(W);
        if (k < re) {
            scol[wid][lid] = ldJ(p, k + p.sv * batch) - p.base;
            sval[wid][lid] = cjv(ldA<T>(p, k + p.sv * batch), p.ca);
        } else {
            scol[wid][lid] = 0;
            sval[wid][lid] = tz<T>();
        }
        gsync(W);
        if (col < p.n)
            for (int i = 0; i < W; ++i)
                sum = amd::fma(sval[wid][i], cjv(ldB<T>(p, scol[wid][i] + colB + p.sb * batch), p.cb), sum);
    }
    if (col < p.n) put((T*)p.c + p.sc * batch, cix(p, row, col), alpha, beta, sum);
}
#define P_MM(T) Mm p
INST_V(rs_nn_shared, P_MM, (p))

// csrmmnn_row_split_device<256, 8, L>: columns offset + L BY .. + L - 1; grid (m / 32, cols / L, batches).
template <class T> __device__ void rs_nn(Mm p, int64_t offset, int L, Off o) {
    const T alpha = p.alpha.get<T>(), beta = p.beta.get<T>();
    if (skip(alpha, beta)) return;
    const int tid = threadIdx.x, W = 8;
    const int64_t gid = (int64_t)blockIdx.x * 256 + tid;
    const int lid = gid & (W - 1);
    const int64_t row = gid / W, colB = offset + (int64_t)L * BY, batch = BZ;
    if (row >= p.m) return;
    const int64_t rs = ldP(p, row + p.sa * batch) - p.base, re = ldP(p, row + 1 + p.sa * batch) - p.base;
    T sum[8];
    for (int q = 0; q < 8; ++q) sum[q] = tz<T>();
    for (int64_t j = rs + lid; j < re; j += W) {
        const int64_t col = ldJ(p, j + p.sv * batch) - p.base;
        const T val = cjv(ldA<T>(p, j + p.sv * batch), p.ca);
        for (int q = 0; q < L; q++)
            sum[q] = amd::fma(val, cjv(ldB<T>(p, col + (colB + q) * p.ldb + p.sb * batch), p.cb), sum[q]);
    }
    for (int q = 0; q < L; q++) sum[q] = wf_sum(sum[q], W);
    if (lid == W - 1) {
        T* c = (T*)p.c + p.sc * batch;
        for (int q = 0; q < L; q++) put(c, cix(p, row, colB + q), alpha, beta, sum[q]);
    }
}
#define P_RSNN(T) Mm p, int64_t offset, int L
INST_V(rs_nn, P_RSNN, (p, offset, L))

// csrmmnt_row_split_subwfsize_x_loop_columns_device<256, 16, 8, L> (E = 0) and
// csrmmnt_row_split_subwfsize_x_loop_plus_swfs_columns_device<256, 16, 8, L, E's bits 4, 2, 1 in that order>:
// columns cs .. ce in steps of 8 L + E; grid (m / 16, batches).
template <class T> __device__ void rs_nt(Mm p, int64_t cs, int64_t ce, int L, int E, Off o) {
    const T alpha = p.alpha.get<T>(), beta = p.beta.get<T>();
    if (skip(alpha, beta)) return;
    const int W = 16, S = 8;
    const int tid = threadIdx.x;
    const int64_t gid = (int64_t)blockIdx.x * 256 + tid;
    const int64_t row = gid / W, batch = BY;
    const int lid = tid & (W - 1), slid = lid & (S - 1);
    if (row >= p.m) return;
    const unsigned mask = group_mask(W);
    int nx = 0, xs[3];
    for (int s = 4; s >= 1; s >>= 1)
        if (E & s) xs[nx++] = s;
    const int64_t rs = ldP(p, row + p.sa * batch) - p.base, re = ldP(p, row + 1 + p.sa * batch) - p.base;
    T* c = (T*)p.c + p.sc * batch;
    for (int64_t l = cs; l < ce; l += S * L + E) {
        const int64_t col = l + slid;
        int64_t colx[3];
        int64_t next = l + S * L;
        for (int q = 0; q < nx; ++q) {
            colx[q] = next + (lid & (xs[q] - 1));
            next += xs[q];
        }
        T sum[8], sumx[3];
        for (int q = 0; q < 8; ++q) sum[q] = tz<T>();
        for (int q = 0; q < 3; ++q) sumx[q] = tz<T>();
        for (int64_t j = rs; j < re; j += W) {
            const int64_t k = j + lid;
            const int64_t cc = k < re ? ldJ(p, k + p.sv * batch) - p.base : 0;
            const T v = k < re ? cjv(ldA<T>(p, k + p.sv * batch), p.ca) : tz<T>();
            for (int i = 0; i < S; ++i) {
                const int64_t sc = p.ldb * shfl(mask, cc, i, S);
                const T sv = shfl(mask, v, i, S);
                for (int q = 0; q < L; q++)
                    sum[q] = amd::fma(sv, cjv(ldB<T>(p, col + q * S + sc + p.sb * batch), p.cb), sum[q]);
            }
            for (int q = 0; q < nx; ++q)
                for (int i = 0; i < xs[q]; ++i) {
                    const int64_t sc = shfl(mask, cc, i, xs[q]);
                    const T sv = shfl(mask, v, i, xs[q]);
                    sumx[q] = amd::fma(sv, cjv(ldB<T>(p, colx[q] + p.ldb * sc + p.sb * batch), p.cb), sumx[q]);
                }
        }
        for (int q = 0; q < L; q++) sum[q] = part_sum(sum[q], W, S);
        for (int q = 0; q < nx; q++) sumx[q] = part_sum(sumx[q], W, xs[q]);
        if (lid >= W - S)
            for (int q = 0; q < L; q++) put(c, cix(p, row, col + q * S), alpha, beta, sum[q]);
        for (int q = 0; q < nx; q++)
            if (lid >= W - xs[q]) put(c, cix(p, row, colx[q]), alpha, beta, sumx[q]);
    }
}
#define P_RSNT(T) Mm p, int64_t cs, int64_t ce, int L, int E
INST_V(rs_nt, P_RSNT, (p, cs, ce, L, E))

// csrmmnt_row_split_shared_remainder_device<256, W, W> (W 8 or 16): columns cs .. ce - 1; grid (m / (256 / W),
// batches).
template <class T> __device__ void rs_nt_rem(Mm p, int64_t cs, int64_t ce, int W, Off o) {
    const T alpha = p.alpha.get<T>(), beta = p.beta.get<T>();
    if (skip(alpha, beta)) return;
    const int tid = threadIdx.x;
    const int64_t gid = (int64_t)blockIdx.x * 256 + tid;
    const int64_t row = gid / W, batch = BY;
    const int lid = tid & (W - 1), wid = tid / W;
    if (row >= p.m) return;
    __shared__ int64_t scol[256];
    __shared__ T sval[256];
    const int64_t rs = ldP(p, row + p.sa * batch) - p.base, re = ldP(p, row + 1 + p.sa * batch) - p.base;
    const int64_t col = cs + lid;
    T sum = tz<T>();
    for (int64_t j = rs; j < re; j += W) {
        const int64_t k = j + lid;
        gsync(W);
        if (k < re) {
            scol[wid * W + lid] = p.ldb * (ldJ(p, k + p.sv * batch) - p.base) + p.sb * batch;
            sval[wid * W + lid] = cjv(ldA<T>(p, k + p.sv * batch), p.ca);
        } else {
            scol[wid * W + lid] = 0;
            sval[wid * W + lid] = tz<T>();
        }
        gsync(W);
        if (col < ce)
            for (int i = 0; i < W; ++i)
                sum = amd::fma(sval[wid * W + i], cjv(ldB<T>(p, col + scol[wid * W + i]), p.cb), sum);
    }
    if (col < ce) put((T*)p.c + p.sc * batch, cix(p, row, col), alpha, beta, sum);
}
#define P_RSREM(T) Mm p, int64_t cs, int64_t ce, int W
INST_V(rs_nt_rem, P_RSREM, (p, cs, ce, W))

// csrmmtn_row_split_device<256, 4> (B by columns) and csrmmtt_row_split_device<256, 4> (B by rows): C += alpha
// op(A)^T B by atomic additions; grid (m / 64, n / 4, batches).
template <class T> __device__ void rs_t(Mm p, int bt, Off o) {
    const T alpha = p.alpha.get<T>(), beta = p.beta.get<T>();
    if (skip(alpha, beta)) return;
    const int tid = threadIdx.x, W = 4;
    const int64_t gid = (int64_t)blockIdx.x * 256 + tid;
    const int lid = gid & (W - 1), wid = tid / W;
    const int64_t row = gid / W, batch = BZ, by = (int64_t)BY * W;
    if (row >= p.m) return;
    const int64_t cid = lid + by;
    __shared__ T sB[256 / 4][4];
    sB[wid][lid] = cid < p.n ? cjv(ldB<T>(p, (bt ? p.ldb * row + cid : row + cid * p.ldb) + p.sb * batch), p.cb)
                             : tz<T>();
    gsync(W);
    const int64_t rs = ldP(p, row + p.sa * batch) - p.base, re = ldP(p, row + 1 + p.sa * batch) - p.base;
    T* c = (T*)p.c + p.sc * batch;
    for (int64_t j = rs + lid; j < re; j += W) {
        const int64_t col = ldJ(p, j + p.sv * batch) - p.base;
        const T val = amd::mul(alpha, cjv(ldA<T>(p, j + p.sv * batch), p.ca));
        for (int64_t i = 0; i < W && i + by < p.n; ++i) atomic_add(&c[cix(p, col, i + by)], amd::mul(val, sB[wid][i]));
    }
}
#define P_RST(T) Mm p, int bt
INST_V(rs_t, P_RST, (p, bt))

// ---- csrmm merge path (csrmm_device_merge.h) ----

// csrmmnn_merge_compute_coords<1, 256>: the merge path coordinates of block bid's diagonals (rocprim's
// merge_path_search of row_ptr + 1 against the nonzero numbers), as uint32 pairs in the buffer: coord0 then
// coord1 (spmm.rs places them).
extern "C" __global__ void merge_coords(Mm p, uint32_t* c0, uint32_t* c1, int64_t nblocks) {
    const int64_t bid = (int64_t)blockIdx.x * blockDim.x + threadIdx.x;
    if (bid >= nblocks) return;
    const int64_t M = p.m, nnz = p.nnz;
    for (int e = 0; e < 2; ++e) {
        const int64_t diag = e == 0 ? bid * 256 : min(M + nnz, (bid + 1) * 256);
        int64_t begin = diag < nnz ? 0 : diag - nnz, end = min(diag, M);
        while (begin < end) {
            const int64_t a = (begin + end) / 2, b = diag - 1 - a;
            const int64_t ia = ldP(p, a + 1), ib = p.base + b;
            if (!(ib < ia))
                begin = a + 1;
            else
                end = a;
        }
        uint32_t* out = e == 0 ? c0 : c1;
        out[2 * bid] = (uint32_t)min(begin, M);
        out[2 * bid + 1] = (uint32_t)(diag - begin);
    }
}

// csrmmnn_merge_path_device<256, W, 256> (nt = 0) and csrmmnt_merge_path_main_device / _remainder_device (nt = 1):
// the groups of W lanes of blocks of bs threads each take one merge block; lane lid computes columns
// off + lid, off + lid + W, .. below lim.
template <class T>
__device__ void merge(Mm p, const uint32_t* c0, const uint32_t* c1, int nt, int W, int bs, int64_t off, int64_t lim,
                      Off o) {
    const T alpha = p.alpha.get<T>(), beta = p.beta.get<T>();
    if (!(!is0(alpha) || !is1(beta))) return;
    const int tid = threadIdx.x, lid = tid & (W - 1), wid = tid / W;
    const int64_t bid = (int64_t)(bs / W) * blockIdx.x + wid;
    const int64_t nblocks = (p.m + p.nnz - 1) / 256 + 1;
    if (bid >= nblocks) return;
    T* c = (T*)p.c;
    auto bix = [&](int64_t col, int64_t colB) { return nt ? p.ldb * col + colB : col + p.ldb * colB; };
    // The sum of row segment [s, e) for column colB.
    auto seg = [&](int64_t s, int64_t e, int64_t colB) {
        T sum = tz<T>();
        for (int64_t j = s; j < e; j++) {
            const T val = cjv(ldA<T>(p, j), p.ca);
            const int64_t col = ldJ(p, j) - p.base;
            sum = amd::fma(val, cjv(ldB<T>(p, bix(col, colB)), p.cb), sum);
        }
        return sum;
    };
    int64_t start_row = c0[2 * bid];
    const int64_t sy = c0[2 * bid + 1], end_row = c1[2 * bid], ey = c1[2 * bid + 1];
    const int64_t ptr_start_row = ldP(p, start_row) - p.base, ptr_end_row = ldP(p, end_row) - p.base;
    const int64_t start_nz = sy == ptr_start_row ? 0 : sy, end_nz = ey == ptr_end_row ? 0 : ey;
    if (start_nz != 0) {
        if (start_row == end_row && end_nz != 0) {
            for (int64_t l = off; l < lim; l += W) {
                const int64_t colB = l + lid;
                if (colB < lim) atomic_add(&c[cix(p, start_row, colB)], amd::mul(alpha, seg(start_nz, end_nz, colB)));
            }
            return;
        }
        for (int64_t l = off; l < lim; l += W) {
            const int64_t colB = l + lid;
            if (colB < lim) {
                const int64_t e = ldP(p, start_row + 1) - p.base;
                atomic_add(&c[cix(p, start_row, colB)], amd::mul(alpha, seg(start_nz, e, colB)));
            }
        }
        start_row += 1;
    }
    for (int64_t i = start_row; i < end_row; i++) {
        const int64_t rb = ldP(p, i) - p.base, re = ldP(p, i + 1) - p.base;
        for (int64_t l = off; l < lim; l += W) {
            const int64_t colB = l + lid;
            if (colB < lim) {
                T& x = c[cix(p, i, colB)];
                x = amd::fma(alpha, seg(rb, re, colB), x);
            }
        }
    }
    if (end_nz != 0)
        for (int64_t l = off; l < lim; l += W) {
            const int64_t colB = l + lid;
            if (colB < lim) atomic_add(&c[cix(p, end_row, colB)], amd::mul(alpha, seg(ptr_end_row, end_nz, colB)));
        }
}
#define P_MERGE(T) Mm p, const uint32_t *c0, const uint32_t *c1, int nt, int W, int bs, int64_t off, int64_t lim
INST_V(merge, P_MERGE, (p, c0, c1, nt, W, bs, off, lim))

// ---- csrmm nnz split (csrmm_device_nnz_split.h) ----

// dichotomic_search (rocsparse_dichotomic_search.hpp) over row offsets.
__device__ __forceinline__ int64_t dichotomic(const Mm& p, int64_t left, int64_t right, int64_t val, int64_t max_val) {
    if (val < max_val) {
        while (left < right) {
            const int64_t mid = (left + right) / 2;
            if (ldP(p, mid + 1) <= val)
                left = mid + 1;
            else
                right = mid;
        }
        return left;
    }
    return 0;
}

// csrmmnn_nnz_split_compute_row_limits<256, 256>: the first row of each block of 256 nonzeros (index type jt).
extern "C" __global__ void nnz_limits(Mm p, void* limits, int64_t nblocks) {
    const int64_t gid = threadIdx.x + 256 * (int64_t)blockIdx.x;
    if (gid >= nblocks) return;
    const int64_t s0 = 256 * gid;
    int64_t left = 0, right = p.m, mid = (left + right) / 2;
    while ((ldP(p, left) - p.base) < s0 && left < mid && right > mid) {
        if ((ldP(p, mid) - p.base) <= s0)
            left = mid;
        else
            right = mid;
        mid = (left + right) / 2;
    }
    sti(limits, p.jt, gid, left);
    if (gid == nblocks - 1) sti(limits, p.jt, gid + 1, p.m);
}

// The row of the nonzero this thread takes (BLOCKSIZE 256 nonzeros per block), or `none` past the last.
__device__ __forceinline__ int64_t nnz_row(const Mm& p, const void* limits, int64_t none) {
    const int64_t g = 256 * (int64_t)blockIdx.x + threadIdx.x;
    if (g >= p.nnz) return none;
    return dichotomic(p, ldi(limits, (int)p.jt, blockIdx.x), ldi(limits, (int)p.jt, blockIdx.x + 1), g + p.base,
                      p.nnz + p.base);
}

// csrmmnn_nnz_split_main_device<256, W> (rem = 0: columns 0 .. ncol - 1 in steps of W) and
// csrmmnn_nnz_split_remainder_device<256, W> (rem = 1: columns ncol .. ncol + W - 1 below n): block segmented
// sums of 256 nonzeros, each row's tail in the block to the buffer (rbr, vbr). Grid nblocks.
template <class T>
__device__ void nnz_nn(Mm p, const void* limits, void* rbr, T* vbr, int64_t ncol, int W, int rem, Off o) {
    const T alpha = p.alpha.get<T>(), beta = p.beta.get<T>();
    if (skip(alpha, beta)) return;
    const int tid = threadIdx.x, bid = blockIdx.x, lid = tid & (W - 1), wid = tid / W;
    __shared__ int64_t srow[256];
    __shared__ T sval[256 * 8];
    const int64_t g = 256 * (int64_t)bid + tid;
    int64_t row_ind = -1, col_ind = 0;
    T val = tz<T>();
    if (g < p.nnz) {
        row_ind = nnz_row(p, limits, -1);
        col_ind = ldJ(p, g) - p.base;
        val = amd::mul(alpha, cjv(ldA<T>(p, g), p.ca));
    }
    T* c = (T*)p.c;
    const unsigned mask = 0xffffffffu;
    if (!rem) {
        srow[tid] = row_ind;
        __syncthreads();
    }
    const int64_t lo = rem ? ncol : 0, hi = rem ? ncol + 1 : ncol;
    for (int64_t colB = lo; colB < hi; colB += rem ? 1 : W) {
        T valB[8];
        for (int i = 0; i < W; ++i) {
            const T v = shfl(mask, val, i, W);
            const int64_t cc = shfl(mask, col_ind, i, W);
            valB[i] = (!rem || colB + lid < p.n) ? amd::mul(v, cjv(ldB<T>(p, cc + p.ldb * (colB + lid)), p.cb)) : tz<T>();
        }
        if (rem) {
            __syncthreads();
            srow[tid] = row_ind;
        }
        for (int i = 0; i < W; ++i) sval[256 * lid + W * wid + i] = valB[i];
        __syncthreads();
        for (int i = 0; i < W; ++i) valB[i] = sval[256 * i + tid];
        for (int j = 1; j < 256; j <<= 1) {
            if (tid >= j && row_ind == srow[tid - j])
                for (int i = 0; i < W; ++i) valB[i] = amd::add(valB[i], sval[256 * i + tid - j]);
            __syncthreads();
            for (int i = 0; i < W; ++i) sval[256 * i + tid] = valB[i];
            __syncthreads();
        }
        if (tid < 255 && row_ind != srow[tid + 1] && row_ind >= 0)
            for (int i = 0; i < W; ++i)
                if (!rem || colB + i < p.n) {
                    T& x = c[cix(p, row_ind, colB + i)];
                    x = amd::add(x, valB[i]);
                }
        if (tid == 255) {
            if (rem) sti(rbr, p.jt, bid, row_ind);
            for (int i = 0; i < W; ++i)
                if (!rem || colB + i < p.n) vbr[(int64_t)gridDim.x * (colB + i) + bid] = valB[i];
        }
    }
    if (!rem && tid == 255) sti(rbr, p.jt, bid, row_ind);
}
#define P_NNZNN(T) Mm p, const void *limits, void *rbr, T *vbr, int64_t ncol, int W, int rem
INST_V(nnz_nn, P_NNZNN, (p, limits, rbr, vbr, ncol, W, rem))

// csrmmnn_general_block_reduce<1024>: column blockIdx.x of the blocks' tails added to C, nblocks at a time 1024;
// the lanes past nblocks keep what they last held, as the lanes that left rocSPARSE's loop do. With alpha 0 and
// beta 1 it returns as nnz_nn does, which wrote no tails (rocSPARSE 7.2.4 adds the buffer's unwritten tails to C).
template <class T> __device__ void nnz_reduce(Mm p, const void* rbr, const T* vbr, int64_t nblocks, Off o) {
    if (skip(p.alpha.get<T>(), p.beta.get<T>())) return;
    const int tid = threadIdx.x;
    __shared__ int64_t srow[1024];
    __shared__ T sval[1024];
    srow[tid] = -1;
    sval[tid] = tz<T>();
    __syncthreads();
    const int64_t col = blockIdx.x;
    T* c = (T*)p.c;
    for (int64_t base = 0; base < nblocks; base += 1024) {
        const int64_t i = base + tid;
        const bool on = i < nblocks;
        if (on) {
            srow[tid] = ldi(rbr, (int)p.jt, i);
            sval[tid] = vbr[i + nblocks * col];
        }
        __syncthreads();
        for (int j = 1; j < 1024; j <<= 1) {
            T v = tz<T>();
            if (on && tid >= j && srow[tid] == srow[tid - j]) v = sval[tid - j];
            __syncthreads();
            if (on) sval[tid] = amd::add(sval[tid], v);
            __syncthreads();
        }
        if (on) {
            const int64_t row = srow[tid], rowp1 = tid < 1023 ? srow[tid + 1] : -1;
            if (row != rowp1 && row >= 0) {
                T& x = c[cix(p, row, col)];
                x = amd::add(x, sval[tid]);
            }
        }
        __syncthreads();
    }
}
#define P_NNZRED(T) Mm p, const void *rbr, const T *vbr, int64_t nblocks
INST_B(nnz_reduce, P_NNZRED, (p, rbr, vbr, nblocks))

// The rows, columns and values of the 256 nonzeros of this block staged in shared memory, so that a group of up
// to 64 lanes reads its lanes' as AMD's __shfl does. COO (coo = 1) takes row and column from its index arrays
// (batch offset bo), with `none` rows past the last; CSR searches rows from the limits.
template <class T> struct Stage {
    int64_t row[256], col[256];
    T val[256];
};

// csrmmnt_nnz_split_main_device<256, W, L> (rem = 0) and csrmmnt_nnz_split_remainder_device<256, W> (rem = 1);
// coommnn_atomic_main_device<256, W, L, TRANSB> and coommnn_atomic_remainder_device<256, W, TRANSB> (coo = 1).
// Grid nnz / 256 (and batches for COO in BY).
template <class T>
__device__ void seg_atomic(Mm p, const void* limits, int64_t off, int64_t ncol, int W, int L, int rem, int coo, int transb,
                           Off o) {
    // CSR's kernels run whatever alpha is (csrmm/nnz_split/kernel_definitions.h); COO's skip alpha 0.
    const T alpha = p.alpha.get<T>();
    if (coo && is0(alpha)) return;
    const int tid = threadIdx.x, lid = tid & (W - 1), wid = tid / W, gb = tid & ~(W - 1);
    const int64_t batch = coo ? BY : 0;
    const int64_t g = 256 * (int64_t)blockIdx.x + tid;
    __shared__ Stage<T> st;
    // Rows past the last: 0 (CSR, COO main), -1 (COO remainder).
    const int64_t none = coo && rem ? -1 : 0;
    int64_t row = none, col = 0;
    T val = tz<T>();
    if (g < p.nnz) {
        const int64_t ga = g + p.sv * batch;
        if (coo) {
            row = ldP(p, ga) - p.base;
            col = ldi(p.ind, (int)p.it, ga) - p.base;
            val = rem ? amd::mul(alpha, ldA<T>(p, ga)) : ldA<T>(p, ga);
        } else {
            row = nnz_row(p, limits, 0);
            col = ldJ(p, g) - p.base;
            val = cjv(ldA<T>(p, g), p.ca);
        }
    }
    st.row[tid] = row;
    st.col[tid] = col;
    st.val[tid] = val;
    __syncthreads();
    T* c = (T*)p.c + p.sc * batch;
    const int64_t sb = p.sb * batch;
    auto bix = [&](int64_t cc, int64_t colB) { return (coo && !transb) ? colB * p.ldb + cc : cc * p.ldb + colB; };
    // CSR and COO's main kernel scale the sums by alpha as they add them; COO's remainder scaled the values.
    auto out = [&](T s) { return (coo && rem) ? s : amd::mul(alpha, s); };
    if (!rem) {
        for (int64_t l = 0; l < ncol; l += (int64_t)W * L) {
            const int64_t colB = l + lid;
            T sum[8];
            for (int q = 0; q < 8; ++q) sum[q] = tz<T>();
            int64_t cur = st.row[gb];
            for (int i = 0; i < W; ++i) {
                const T v = st.val[gb + i];
                const int64_t cc = st.col[gb + i], r = st.row[gb + i];
                if (r != cur) {
                    for (int q = 0; q < L; q++) atomic_add(&c[cix(p, cur, colB + q * W)], out(sum[q]));
                    for (int q = 0; q < L; q++) sum[q] = tz<T>();
                    cur = r;
                }
                for (int q = 0; q < L; q++)
                    sum[q] = amd::fma(v, cjv(ldB<T>(p, bix(cc, colB + q * W) + sb), p.cb), sum[q]);
            }
            for (int q = 0; q < L; q++) atomic_add(&c[cix(p, cur, colB + q * W)], out(sum[q]));
        }
        return;
    }
    __shared__ int64_t shr[256];
    __shared__ T shv[256];
    const int nw = 256 / W;
    for (int64_t l = off; l < p.n; l += W) {
        const int64_t colB = l + lid;
        T sum = tz<T>();
        int64_t cur = st.row[gb];
        for (int i = 0; i < W; ++i) {
            const T v = st.val[gb + i];
            const int64_t cc = st.col[gb + i], r = st.row[gb + i];
            if (r != cur) {
                if (colB < p.n) atomic_add(&c[cix(p, cur, colB)], out(sum));
                sum = tz<T>();
                cur = r;
            }
            if (colB < p.n) sum = amd::fma(v, cjv(ldB<T>(p, bix(cc, colB) + sb), p.cb), sum);
        }
        __syncthreads();
        shr[nw * lid + wid] = cur;
        shv[nw * lid + wid] = sum;
        __syncthreads();
        cur = shr[tid];
        sum = shv[tid];
        const int slid = tid & (nw - 1), swid = tid / nw;
        for (int j = 1; j < nw; j <<= 1) {
            // rocSPARSE compares with shr[slid - j] (column 0's): the rows are the same in every column.
            if (slid >= j && cur == shr[slid - j]) sum = amd::add(sum, shv[nw * swid + slid - j]);
            __syncthreads();
            shv[nw * swid + slid] = sum;
            __syncthreads();
        }
        if (slid < nw - 1) {
            if (cur != shr[slid + 1] && cur >= 0 && l + swid < p.n) atomic_add(&c[cix(p, cur, l + swid)], out(sum));
        } else if (cur >= 0 && l + swid < p.n) {
            atomic_add(&c[cix(p, cur, l + swid)], out(sum));
        }
    }
}
#define P_SEGAT(T) Mm p, const void *limits, int64_t off, int64_t ncol, int W, int L, int rem, int coo, int transb
INST_V(seg_atomic, P_SEGAT, (p, limits, off, ncol, W, L, rem, coo, transb))

// ---- coomm (coomm_device_atomic.h, coomm_device_segmented.h, coomm_device_segmented_atomic.h) ----

// coommtn_atomic_device<256, TRANSB>: grid (nnz / 256, n, batches).
template <class T> __device__ void coo_tn(Mm p, int transb, Off o) {
    const T alpha = p.alpha.get<T>();
    if (is0(alpha)) return;
    const int64_t gid = (int64_t)blockIdx.x * 256 + threadIdx.x, y = BY, batch = BZ;
    if (gid >= p.nnz) return;
    const int64_t ga = gid + p.sv * batch;
    const int64_t row = ldP(p, ga) - p.base, col = ldi(p.ind, (int)p.it, ga) - p.base;
    const T val = cjv(ldA<T>(p, ga), p.ca);
    const T bval = cjv(ldB<T>(p, (transb ? p.ldb * row + y : y * p.ldb + row) + p.sb * batch), p.cb);
    T* c = (T*)p.c + p.sc * batch;
    atomic_add(&c[cix(p, col, y)], amd::mul(alpha, amd::mul(val, bval)));
}
#define P_COOTN(T) Mm p, int transb
INST_V(coo_tn, P_COOTN, (p, transb))

// coommnn_segmented_main_device<256, W, 4, TRANSB> (rem = 0: columns W BY ..) and
// coommnn_segmented_remainder_device (rem = 1: columns colB0 .. below n): four chunks of 256 nonzeros per block,
// each block's last row to the buffer. Grid (nblocks, columns / W, batches).
template <class T>
__device__ void coo_seg(Mm p, void* rbr, T* vbr, int64_t colB0, int W, int rem, int transb, Off o) {
    const T alpha = p.alpha.get<T>();
    if (is0(alpha)) return;
    const int tid = threadIdx.x, bid = blockIdx.x, lid = tid & (W - 1), wid = tid / W;
    const int64_t batch = BZ, nblk = gridDim.x;
    __shared__ int64_t srow[256];
    __shared__ T sprev[8];
    __shared__ T sval[256 * 8];
    const int64_t colB = rem ? colB0 : (int64_t)W * BY;
    const int64_t offset = (int64_t)bid * 4 * 256;
    const unsigned mask = 0xffffffffu;
    T* c = (T*)p.c + p.sc * batch;
    auto ok = [&](int64_t cc) { return !rem || cc < p.n; };
    int64_t row_ind = -1;
    T valB[8];
    for (int64_t idx = offset + tid; idx < offset + 4 * 256; idx += 256) {
        const int64_t ga = idx + p.sv * batch;
        const int64_t row = idx < p.nnz ? ldP(p, ga) - p.base : -1;
        const int64_t col = idx < p.nnz ? ldi(p.ind, (int)p.it, ga) - p.base : 0;
        const T val = idx < p.nnz ? amd::mul(alpha, cjv(ldA<T>(p, ga), p.ca)) : tz<T>();
        row_ind = row;
        for (int i = 0; i < W; ++i) {
            const T v = shfl(mask, val, i, W);
            const int64_t cc = shfl(mask, col, i, W);
            const int64_t bi = transb ? p.ldb * cc + (colB + lid) : cc + p.ldb * (colB + lid);
            valB[i] = ok(colB + lid) ? amd::mul(v, cjv(ldB<T>(p, bi + p.sb * batch), p.cb)) : tz<T>();
        }
        __syncthreads();
        for (int i = 0; i < W; ++i) sval[256 * lid + W * wid + i] = valB[i];
        __syncthreads();
        for (int i = 0; i < W; ++i) valB[i] = sval[256 * i + tid];
        if (idx > offset && tid == 0) {
            const int64_t prevrow = srow[255];
            if (row_ind == prevrow) {
                for (int i = 0; i < W; ++i) valB[i] = amd::add(valB[i], sprev[i]);
            } else if (prevrow >= 0) {
                for (int i = 0; i < W; ++i)
                    if (ok(colB + i)) {
                        T& x = c[cix(p, prevrow, colB + i)];
                        x = amd::add(x, sprev[i]);
                    }
            }
        }
        __syncthreads();
        srow[tid] = row_ind;
        for (int i = 0; i < W; ++i) sval[256 * i + tid] = valB[i];
        __syncthreads();
        for (int j = 1; j < 256; j <<= 1) {
            if (tid >= j && row_ind == srow[tid - j])
                for (int i = 0; i < W; ++i) valB[i] = amd::add(valB[i], sval[256 * i + tid - j]);
            __syncthreads();
            for (int i = 0; i < W; ++i) sval[256 * i + tid] = valB[i];
            __syncthreads();
        }
        sprev[lid] = sval[256 * lid + 255];
        __syncthreads();
        if (tid < 255 && row_ind != srow[tid + 1] && row_ind >= 0)
            for (int i = 0; i < W; ++i)
                if (ok(colB + i)) {
                    T& x = c[cix(p, row_ind, colB + i)];
                    x = amd::add(x, valB[i]);
                }
    }
    if (tid == 255) {
        sti(rbr, p.it, bid + nblk * batch, row_ind);
        for (int i = 0; i < W; ++i)
            if (ok(colB + i)) vbr[nblk * (colB + i) + bid + nblk * p.n * batch] = valB[i];
    }
}
#define P_COOSEG(T) Mm p, void *rbr, T *vbr, int64_t colB0, int W, int rem, int transb
INST_V(coo_seg, P_COOSEG, (p, rbr, vbr, colB0, W, rem, transb))

// coommnn_general_block_reduce<1024>: grid (n, 1, batches).
template <class T> __device__ void coo_reduce(Mm p, const void* rbr, const T* vbr, int64_t nblocks, Off o) {
    const int tid = threadIdx.x;
    const int64_t batch = BZ, col = blockIdx.x;
    __shared__ int64_t srow[1024];
    __shared__ T sval[1024];
    T* c = (T*)p.c + p.sc * batch;
    for (int64_t i = 0; i < nblocks; i += 1024) {
        const bool on = tid + i < nblocks;
        srow[tid] = on ? ldi(rbr, (int)p.it, tid + i + nblocks * batch) : -1;
        sval[tid] = on ? vbr[tid + i + nblocks * col + nblocks * p.n * batch] : tz<T>();
        __syncthreads();
        for (int j = 1; j < 1024; j <<= 1) {
            const T v = (tid >= j && srow[tid] == srow[tid - j]) ? sval[tid - j] : tz<T>();
            __syncthreads();
            sval[tid] = amd::add(sval[tid], v);
            __syncthreads();
        }
        const int64_t row = srow[tid], rowp1 = tid < 1023 ? srow[tid + 1] : -1;
        if (row != rowp1 && row >= 0) {
            T& x = c[cix(p, row, col)];
            x = amd::add(x, sval[tid]);
        }
        __syncthreads();
    }
}
#define P_COORED(T) Mm p, const void *rbr, const T *vbr, int64_t nblocks
INST_B(coo_reduce, P_COORED, (p, rbr, vbr, nblocks))

// coommnn_segmented_atomic_device<W, 16, COLS, NT>: one wavefront per block; grid (nblocks, columns / COLS,
// batches), columns nstart + COLS BY ...
template <class T> __device__ void coo_segat(Mm p, int64_t nstart, int W, int COLS, int nt, Off o) {
    const T alpha = p.alpha.get<T>();
    if (is0(alpha)) return;
    const int lid = threadIdx.x & (W - 1);
    const int64_t batch = BZ;
    __shared__ int64_t srow[64];
    __shared__ T sval[8][64];
    const int64_t col_offset = nstart + (int64_t)COLS * BY;
    const int64_t offset = (int64_t)blockIdx.x * 16 * W;
    if (offset >= p.nnz) return;
    T* c = (T*)p.c + p.sc * batch;
    int64_t row = -1;
    T val[8];
    for (int64_t idx = offset + lid; idx < offset + 16 * W; idx += W) {
        const int64_t ga = idx + p.sv * batch;
        const int64_t r = idx < p.nnz ? ldP(p, ga) - p.base : -1;
        const int64_t cc = idx < p.nnz ? ldi(p.ind, (int)p.it, ga) - p.base : 0;
        const T v = idx < p.nnz ? amd::mul(alpha, ldA<T>(p, ga)) : tz<T>();
        row = r;
        for (int q = 0; q < COLS; q++) {
            const int64_t bi = nt ? cc * p.ldb + (col_offset + q) : (col_offset + q) * p.ldb + cc;
            val[q] = amd::mul(v, cjv(ldB<T>(p, bi + p.sb * batch), p.cb));
        }
        if (idx > offset && lid == 0) {
            const int64_t prevrow = srow[W - 1];
            if (row == prevrow) {
                for (int q = 0; q < COLS; q++) val[q] = amd::add(val[q], sval[q][W - 1]);
            } else if (prevrow >= 0) {
                for (int q = 0; q < COLS; q++) atomic_add(&c[cix(p, prevrow, col_offset + q)], sval[q][W - 1]);
            }
        }
        __syncthreads();
        for (int q = 0; q < COLS; q++) sval[q][lid] = val[q];
        srow[lid] = row;
        __syncthreads();
        for (int j = 1; j < W; j <<= 1) {
            if (lid >= j && row == srow[lid - j])
                for (int q = 0; q < COLS; q++) val[q] = amd::add(val[q], sval[q][lid - j]);
            __syncthreads();
            for (int q = 0; q < COLS; q++) sval[q][lid] = val[q];
            __syncthreads();
        }
        if (lid < W - 1 && row != srow[lid + 1] && row >= 0)
            for (int q = 0; q < COLS; q++) atomic_add(&c[cix(p, row, col_offset + q)], val[q]);
    }
    if (lid == W - 1 && row >= 0)
        for (int q = 0; q < COLS; q++) atomic_add(&c[cix(p, row, col_offset + q)], val[q]);
}
#define P_COOSEGAT(T) Mm p, int64_t nstart, int W, int COLS, int nt
INST_V(coo_segat, P_COOSEGAT, (p, nstart, W, COLS, nt))

// ---- bsrmm (bsrmm_device_small.h, bsrmm_device_large_ext.h, bsrmm_device_general.h); B and C unbatched ----
// B's values are conjugated when it is conjugate-transposed (p.cb), as csrmm's kernels do; rocSPARSE 7.2.4's BSR
// kernels conjugate nothing (ARCHITECTURE.md, rocSPARSE's deliberate deviations).

// The value at entry q of row local_row of block k of a 2 x 2 BSR matrix (small kernels).
template <class T> __device__ __forceinline__ T bsr2(const Mm& p, int64_t k, int64_t local_row, int q) {
    return ldA<T>(p, p.dirrow ? 4 * k + 2 * local_row + q : 4 * k + 2 * q + local_row);
}

// bsrmmnn_small_blockdim_device<64, 8, 2>: grid (m / 8, n / 8).
template <class T> __device__ void bsr_small_nn(Mm p, Off o) {
    const T alpha = p.alpha.get<T>(), beta = p.beta.get<T>();
    if (skip(alpha, beta)) return;
    const int W = 8, tid = threadIdx.x;
    const int64_t gid = (int64_t)blockIdx.x * blockDim.x + tid;
    const int lid = gid & (W - 1), wid = tid / W;
    const int64_t nwfb = (int64_t)gridDim.x * blockDim.x / (W * 2);
    const int64_t col = lid + (int64_t)BY * W, colB = col * p.ldb;
    const int64_t global_row = gid / W, local_row = global_row % 2;
    __shared__ int64_t scol[64 / 8][8];
    __shared__ T sval[64 / 8][8 * 3];
    T* c = (T*)p.c;
    for (int64_t block_row = gid / (W * 2); block_row < p.m; block_row += nwfb) {
        const int64_t rs = ldP(p, block_row) - p.base, re = ldP(p, block_row + 1) - p.base;
        T sum = tz<T>();
        for (int64_t j = rs; j < re; j += W) {
            const int64_t k = j + lid;
            gsync(W);
            scol[wid][lid] = k < re ? 2 * (ldJ(p, k) - p.base) : 0;
            sval[wid][3 * lid] = k < re ? bsr2<T>(p, k, local_row, 0) : tz<T>();
            sval[wid][3 * lid + 1] = k < re ? bsr2<T>(p, k, local_row, 1) : tz<T>();
            gsync(W);
            if (col < p.n)
                for (int i = 0; i < W; ++i) {
                    sum = amd::fma(sval[wid][3 * i], cjv(ldB<T>(p, scol[wid][i] + colB), p.cb), sum);
                    sum = amd::fma(sval[wid][3 * i + 1], cjv(ldB<T>(p, scol[wid][i] + 1 + colB), p.cb), sum);
                }
        }
        if (col < p.n) put(c, cix(p, global_row, col), alpha, beta, sum);
    }
}
INST_V(bsr_small_nn, P_MM, (p))

// bsrmmnt_small_blockdim_device<64, W, 2>: grid m / (64 / W).
template <class T> __device__ void bsr_small_nt(Mm p, int W, Off o) {
    const T alpha = p.alpha.get<T>(), beta = p.beta.get<T>();
    if (skip(alpha, beta)) return;
    const int tid = threadIdx.x;
    const int64_t gid = (int64_t)blockIdx.x * blockDim.x + tid;
    const int64_t block_row = gid / (W * 2), global_row = gid / W, local_row = global_row % 2;
    const int lid = tid & (W - 1), wid = tid / W;
    if (block_row >= p.m) return;
    __shared__ int64_t scol[64];
    __shared__ T sval[64 * 3];
    const int64_t rs = ldP(p, block_row) - p.base, re = ldP(p, block_row + 1) - p.base;
    T* c = (T*)p.c;
    for (int64_t l = 0; l < p.n; l += W) {
        const int64_t col = l + lid;
        T sum = tz<T>();
        for (int64_t j = rs; j < re; j += W) {
            const int64_t k = j + lid;
            gsync(W);
            scol[wid * W + lid] = k < re ? 2 * (ldJ(p, k) - p.base) : 0;
            sval[wid * W * 3 + 3 * lid] = k < re ? bsr2<T>(p, k, local_row, 0) : tz<T>();
            sval[wid * W * 3 + 3 * lid + 1] = k < re ? bsr2<T>(p, k, local_row, 1) : tz<T>();
            gsync(W);
            if (col < p.n)
                for (int i = 0; i < W; ++i) {
                    T vb = cjv(ldB<T>(p, col + p.ldb * scol[wid * W + i]), p.cb);
                    sum = amd::fma(sval[wid * W * 3 + 3 * i], vb, sum);
                    vb = cjv(ldB<T>(p, col + p.ldb * (1 + scol[wid * W + i])), p.cb);
                    sum = amd::fma(sval[wid * W * 3 + 3 * i + 1], vb, sum);
                }
        }
        if (col < p.n) put(c, cix(p, global_row, col), alpha, beta, sum);
    }
}
#define P_BSRNT(T) Mm p, int W
INST_V(bsr_small_nt, P_BSRNT, (p, W))


// bsrmm_large_blockdim_device_ext<X, Y, 2> (blocks (X, Y)): grid (mb, n / (2 Y)).
template <class T> __device__ void bsr_large(Mm p, int nn, Off o) {
    const T alpha = p.alpha.get<T>(), beta = p.beta.get<T>();
    if (skip(alpha, beta)) return;
    const int X = blockDim.x, Y = blockDim.y, U = 2;
    const int tidx = threadIdx.x, tidy = threadIdx.y;
    const int64_t bd = p.bd, global_row = tidx + (int64_t)blockIdx.x * bd;
    __shared__ T sB[32 * (32 * 2)];
    __shared__ T sA[32 * 32];
    int64_t cols[2];
    T sum[2];
    for (int l = 0; l < U; ++l) {
        cols[l] = (tidy + Y * l) + (int64_t)BY * (Y * U);
        sum[l] = tz<T>();
    }
    const int64_t block_row = blockIdx.x;
    const int64_t rs = block_row < p.m ? ldP(p, block_row) - p.base : 0;
    const int64_t re = block_row < p.m ? ldP(p, block_row + 1) - p.base : 0;
    const int64_t sq = bd * bd;
    const bool is_tidx = tidx < bd, is_tidy = tidy < bd;
    for (int64_t k = rs; k < re; k++) {
        const int64_t block_col = ldJ(p, k) - p.base;
        if (is_tidx)
            for (int l = 0; l < U; ++l)
                if (cols[l] < p.n)
                    sB[X * (Y * l + tidy) + tidx] = cjv(ldB<T>(p, nn ? bd * block_col + tidx + cols[l] * p.ldb
                                                                 : cols[l] + p.ldb * (bd * block_col + tidx)), p.cb);
        if (is_tidx && is_tidy)
            sA[X * tidx + tidy] = ldA<T>(p, p.dirrow ? sq * k + bd * tidx + tidy : sq * k + bd * tidy + tidx);
        __syncthreads();
        if (is_tidx)
            for (int l = 0; l < U; ++l)
                if (cols[l] < p.n)
                    for (int64_t j = 0; j < bd; j++) sum[l] = amd::fma(sA[X * tidx + j], sB[X * (Y * l + tidy) + j], sum[l]);
        __syncthreads();
    }
    if (block_row < p.m && is_tidx) {
        T* c = (T*)p.c;
        for (int l = 0; l < U; ++l)
            if (cols[l] < p.n) put(c, cix(p, global_row, cols[l]), alpha, beta, sum[l]);
    }
}
#define P_BSRL(T) Mm p, int nn
INST_B(bsr_large, P_BSRL, (p, nn))

// bsrmm_general_blockdim_device<32, 32> (blocks (32, 32)): grid (mb, n / 32).
template <class T> __device__ void bsr_general(Mm p, int nn, Off o) {
    const T alpha = p.alpha.get<T>(), beta = p.beta.get<T>();
    if (skip(alpha, beta)) return;
    const int D = 32;
    const int tidx = threadIdx.x, tidy = threadIdx.y;
    const int64_t bd = p.bd, block_row = blockIdx.x;
    const int64_t rs = block_row < p.m ? ldP(p, block_row) - p.base : 0;
    const int64_t re = block_row < p.m ? ldP(p, block_row + 1) - p.base : 0;
    __shared__ T sB[32 * 32];
    __shared__ T sA[32 * 32];
    const int64_t global_col = tidy + (int64_t)BY * D;
    T* c = (T*)p.c;
    for (int64_t x = 0; x < bd; x += D) {
        const int64_t global_row = tidx + x + (int64_t)blockIdx.x * bd;
        T sum = tz<T>();
        for (int64_t k = rs; k < re; k++) {
            const int64_t block_col = ldJ(p, k) - p.base;
            for (int64_t y = 0; y < bd; y += D) {
                sB[D * tidy + tidx] = (global_col < p.n && tidx + y < bd)
                                          ? cjv(ldB<T>(p, nn ? bd * block_col + (tidx + y) + global_col * p.ldb
                                                         : global_col + p.ldb * (bd * block_col + (tidx + y))), p.cb)
                                          : tz<T>();
                sA[D * tidy + tidx] = (tidx + x < bd && tidy + y < bd)
                                          ? ldA<T>(p, p.dirrow ? bd * bd * k + bd * (tidx + x) + (tidy + y)
                                                               : bd * bd * k + bd * (tidy + y) + (tidx + x))
                                          : tz<T>();
                __syncthreads();
                for (int j = 0; j < D; j++) sum = amd::fma(sA[D * j + tidx], sB[D * tidy + j], sum);
                __syncthreads();
            }
        }
        if (block_row < p.m && global_col < p.n && tidx + x < bd) put(c, cix(p, global_row, global_col), alpha, beta, sum);
    }
}
INST_B(bsr_general, P_BSRL, (p, nn))

// ---- bellmm (bellmm_device_general.h): bellmm_general_blockdim_device<32, 32>, grid (mb, n / 32) ----
template <class T> __device__ void bell(Mm p, Off o) {
    const T alpha = p.alpha.get<T>(), beta = p.beta.get<T>();
    if (is0(alpha) && is1(beta)) return;
    const int D = 32;
    const int64_t tidx = threadIdx.x, tidy = threadIdx.y, block_row = blockIdx.x, bd = p.bd, Mb = p.m;
    const int64_t bell_width = block_row < Mb ? p.ell / bd : 0;
    __shared__ T sB[32 * 32];
    __shared__ T sA[32 * 32];
    const int64_t global_col = tidy + (int64_t)BY * D, colB = global_col * p.ldb;
    const bool bcol = (p.tb == 0 && p.ob_col) || (p.tb != 0 && !p.ob_col);
    T* c = (T*)p.c;
    for (int64_t x = 0; x < bd; x += D) {
        const int64_t global_row = tidx + x + (int64_t)blockIdx.x * bd;
        T sum = tz<T>();
        for (int64_t j = 0; j < bell_width; ++j) {
            const int64_t ell_idx = j * Mb + block_row;
            const int64_t block_col = ldP(p, ell_idx) - p.base;
            for (int64_t y = 0; y < bd; y += D) {
                const bool a_ok = (tidx + x < bd && tidy + y < bd) && block_col >= 0;
                const bool b_ok = (global_col < p.n && tidx + y < bd) && block_col >= 0;
                sB[D * tidy + tidx] = b_ok ? ldB<T>(p, bcol ? bd * block_col + (tidx + y) + colB
                                                            : global_col + p.ldb * (bd * block_col + (tidx + y)))
                                           : tz<T>();
                sA[D * tidy + tidx] = a_ok ? ldA<T>(p, p.dirrow ? bd * bd * ell_idx + bd * (tidx + x) + (tidy + y)
                                                                : bd * bd * ell_idx + bd * (tidy + y) + (tidx + x))
                                           : tz<T>();
                __syncthreads();
                if (block_col >= 0)
                    for (int l = 0; l < D; l++) sum = amd::fma(cjv(sA[D * l + tidx], p.ca), cjv(sB[D * tidy + l], p.cb), sum);
                __syncthreads();
            }
        }
        if (block_row < Mb && global_col < p.n && tidx + x < bd) put(c, cix(p, global_row, global_col), alpha, beta, sum);
    }
}
INST_B(bell, P_MM, (p))
