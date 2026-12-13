// Sparse refactorization (rocSOLVER 3.32's csrrf_*), real types: CSR matrices with 0-based column indices and
// 32-bit integers. The kernels follow rocSOLVER's (refact/rocrefact_csrrf_*.hpp) and, for the incomplete
// factorizations and triangular solves rocSOLVER calls rocSPARSE for, rocSPARSE's (precond/csrilu0_device.h,
// csric0_device.h, level2/csrsv_device.h, level3/csrsm_device.h), operation for operation: each value is computed
// by the same sequence of roundings, so the results are rocSOLVER's bit for bit. The factorizations and solves run
// one wavefront (here a warp) or block per row over the whole grid, rows taken in the level order of the analysis,
// each waiting for the rows it depends on through a "done" flag, as rocSPARSE's do.
#include "common.cuh"

#define WF 64 // rocSPARSE's wavefront size on gfx950, whose reductions the 32-thread warps reproduce

// rocSOLVER's rf_search: the position of key in the sorted ind[istart..iend), or -1.
__device__ __forceinline__ int rf_search(const int *ind, int istart, int iend, int key) {
    const int small_size = 8;
    while (iend - istart > small_size) {
        int imid = istart + (iend - istart) / 2;
        int curr = ind[imid];
        if (curr == key) return imid;
        else if (curr > key) iend = imid;
        else istart = imid + 1;
    }
    for (int imid = istart; imid < iend; imid++)
        if (ind[imid] == key) return imid;
    return -1;
}

// A value another warp writes, read past the incoherent L1 cache.
template <class T> __device__ __forceinline__ T ld(const T *p) { return __ldcg(p); }

// Waits until row c's flag is set, then sees its writes.
__device__ __forceinline__ void wait_done(const int *done, int c) {
    while (*(volatile const int *)(done + c) == 0) __nanosleep(32);
    __threadfence();
}

// Publishes this row's writes, then its flag.
__device__ __forceinline__ void set_done(int *done, int r) {
    __threadfence();
    *(volatile int *)(done + r) = 1;
}

// The sum of 64 lanes' values (this thread's lanes t and t + 32) as rocSPARSE's DPP wfreduce_sum<64> forms it in
// lane 63: pairwise, (lanes 32..63) + (lanes 0..31), each half a binary tree of neighbours.
template <class T> __device__ __forceinline__ T wf_sum(T lo, T hi) {
    for (int o = 1; o < 32; o <<= 1) {
        lo += __shfl_xor_sync(0xffffffffu, lo, o);
        hi += __shfl_xor_sync(0xffffffffu, hi, o);
    }
    return hi + lo;
}

// rocSOLVER's reset_info on integers: x[i] = val + i incr.
extern "C" __global__ void rf_reset(int *x, int n, int val, int incr) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    if (i < n) x[i] = val + i * incr;
}

// x[i] = 1 (splitlu's unit diagonal of an empty T).
template <class T> __device__ void rf_ones(T *x, int n) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    if (i < n) x[i] = (T)1;
}

// rf_sumLU_kernel's first pass: LUp[i] = (Lp[i] - i) + Up[i].
extern "C" __global__ void rf_sumlu_ptr(int n, const int *Lp, const int *Up, int *LUp) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    if (i <= n) LUp[i] = (Lp[i] - i) + Up[i];
}

// rf_sumLU_kernel's second pass: row i of L but its last entry (the unit diagonal), then row i of U at the end.
template <class T>
__device__ void rf_sumlu(int n, const int *Lp, const int *Li, const T *Lx, const int *Up, const int *Ui, const T *Ux,
                         const int *LUp, int *LUi, T *LUx) {
    int irow = blockIdx.x * blockDim.x + threadIdx.x;
    if (irow >= n) return;
    int istart = Lp[irow], iend = Lp[irow + 1];
    for (int i = istart; i < iend - 1; i++) {
        int j = LUp[irow] + (i - istart);
        LUi[j] = Li[i];
        LUx[j] = Lx[i];
    }
    istart = Up[irow], iend = Up[irow + 1];
    for (int i = istart; i < iend; i++) {
        int j = LUp[irow + 1] - (iend - i);
        LUi[j] = Ui[i];
        LUx[j] = Ux[i];
    }
}

// splitlu's counts: Lp[i + 1] = the entries of row i left of the diagonal + 1, Up[i + 1] = the others.
extern "C" __global__ void rf_split_count(int n, const int *Mp, const int *Mi, int *Lp, int *Up) {
    int irow = blockIdx.x * blockDim.x + threadIdx.x;
    if (irow >= n) return;
    int u = 0, l = 0;
    for (int k = Mp[irow]; k < Mp[irow + 1]; k++) {
        if (irow <= Mi[k]) u++;
        else l++;
    }
    Lp[irow + 1] = l + 1;
    Up[irow + 1] = u;
}

// splitlu's prefix sums, in place: Lp[0] = Up[0] = 0 and Lp[1..n], Up[1..n] summed (one block).
extern "C" __global__ void rf_split_scan(int n, int *Lp, int *Up) {
    __shared__ int carry[2];
    __shared__ int part[2][1024];
    if (threadIdx.x == 0) carry[0] = carry[1] = 0, Lp[0] = 0, Up[0] = 0;
    __syncthreads();
    for (int base = 1; base <= n; base += blockDim.x) {
        int i = base + threadIdx.x;
        part[0][threadIdx.x] = i <= n ? Lp[i] : 0;
        part[1][threadIdx.x] = i <= n ? Up[i] : 0;
        __syncthreads();
        for (int o = 1; o < (int)blockDim.x; o <<= 1) {
            int a = threadIdx.x >= (unsigned)o ? part[0][threadIdx.x - o] : 0;
            int b = threadIdx.x >= (unsigned)o ? part[1][threadIdx.x - o] : 0;
            __syncthreads();
            part[0][threadIdx.x] += a;
            part[1][threadIdx.x] += b;
            __syncthreads();
        }
        if (i <= n) Lp[i] = part[0][threadIdx.x] + carry[0], Up[i] = part[1][threadIdx.x] + carry[1];
        __syncthreads();
        if (threadIdx.x == blockDim.x - 1) carry[0] += part[0][threadIdx.x], carry[1] += part[1][threadIdx.x];
        __syncthreads();
    }
}

// splitlu's copy. small (rocSOLVER's single-block rf_splitLU_kernel, n <= 64): each entry by its column, at its
// offset from the row's start (lower) or from the start of the row's last nnzU entries (upper), the unit diagonal
// set afterwards by rf_split_diag; otherwise (rf_splitLU_copy_kernel): the row's first nz - nnzU entries to L, the
// rest to U, then the unit diagonal.
template <class T>
__device__ void rf_split_copy(int small, int n, const int *Mp, const int *Mi, const T *Mx, const int *Lp, int *Li,
                              T *Lx, const int *Up, int *Ui, T *Ux) {
    int irow = blockIdx.x * blockDim.x + threadIdx.x;
    if (irow >= n) return;
    int kstart = Mp[irow], kend = Mp[irow + 1];
    int nzU = Up[irow + 1] - Up[irow];
    int ubegin = kend - nzU;
    if (small) {
        for (int k = kstart; k < kend; k++) {
            int icol = Mi[k];
            if (irow <= icol) {
                int ip = Up[irow] + (k - ubegin);
                Ui[ip] = icol;
                Ux[ip] = Mx[k];
            } else {
                int ip = Lp[irow] + (k - kstart);
                Li[ip] = icol;
                Lx[ip] = Mx[k];
            }
        }
    } else {
        for (int k = kstart; k < ubegin; k++) {
            int ip = Lp[irow] + (k - kstart);
            Li[ip] = Mi[k];
            Lx[ip] = Mx[k];
        }
        int ip = Lp[irow + 1] - 1;
        Li[ip] = irow;
        Lx[ip] = (T)1;
        for (int k = ubegin; k < kend; k++) {
            int ip = Up[irow] + (k - ubegin);
            Ui[ip] = Mi[k];
            Ux[ip] = Mx[k];
        }
    }
}

// The unit diagonal entries of L (the last of each row).
template <class T> __device__ void rf_split_diag(int n, const int *Lp, int *Li, T *Lx) {
    int irow = blockIdx.x * blockDim.x + threadIdx.x;
    if (irow >= n) return;
    int j = Lp[irow + 1] - 1;
    Li[j] = irow;
    Lx[j] = (T)1;
}

// rocSOLVER's rf_ipvec_kernel: inv_pivQ[pivQ[i]] = i.
extern "C" __global__ void rf_ipvec(int n, const int *pivQ, int *inv_pivQ) {
    int tid = blockIdx.x * blockDim.x + threadIdx.x;
    if (tid < n) inv_pivQ[pivQ[tid]] = tid;
}

// rocSOLVER's rf_add_PAQ_kernel (alpha 1): T += P A Q on T's pattern. Blocks of 32 x 32 threads.
template <class T>
__device__ void rf_add_paq(int n, const int *pivP, const int *inv_pivQ, const int *Ap, const int *Ai, const T *Ax,
                           const int *LUp, const int *LUi, T *LUx) {
    int tix = blockIdx.x * blockDim.x + threadIdx.x;
    if (tix >= n) return;
    int irow = tix;
    int istart = LUp[irow], iend = LUp[irow + 1];
    int irow_old = pivP ? pivP[irow] : irow;
    for (int i_old = Ap[irow_old] + threadIdx.y; i_old < Ap[irow_old + 1]; i_old += blockDim.y) {
        int icol_old = Ai[i_old];
        int icol = inv_pivQ ? inv_pivQ[icol_old] : icol_old;
        int i = rf_search(LUi, istart, iend, icol);
        if (i != -1) LUx[i] = fma((T)1, Ax[i_old], LUx[i]);
    }
}

// rocSOLVER's rf_add_QAQ_kernel (alpha 1): T += Q' A Q from A's lower triangle, the upper part of Q' A Q as the
// transpose of its lower part. Blocks of 32 x 32 threads.
template <class T>
__device__ void rf_add_qaq(int n, const int *pivQ, const int *inv_pivQ, const int *Ap, const int *Ai, const T *Ax,
                           const int *LUp, const int *LUi, T *LUx) {
    int tix = blockIdx.x * blockDim.x + threadIdx.x;
    if (tix >= n) return;
    int irow = tix;
    int irow_old = pivQ ? pivQ[irow] : irow;
    for (int i_old = Ap[irow_old] + threadIdx.y; i_old < Ap[irow_old + 1]; i_old += blockDim.y) {
        int icol_old = Ai[i_old];
        int icol = inv_pivQ ? inv_pivQ[icol_old] : icol_old;
        if (irow_old < icol_old) break;
        int istart, iend;
        if (irow < icol) {
            istart = LUp[icol], iend = LUp[icol + 1];
            icol = irow;
        } else {
            istart = LUp[irow], iend = LUp[irow + 1];
        }
        int i = rf_search(LUi, istart, iend, icol);
        if (i != -1) LUx[i] = fma((T)1, Ax[i_old], LUx[i]);
    }
}

// rocSPARSE's csrilu0 (no boost) on T in place: one warp per row, rows in the analysis's order, each row's entry
// left of the diagonal divided by the pivot of its column's row, then that row's part right of its pivot subtracted
// (fma) from the matching entries; a zero pivot ends the row's updates. diag: each row's diagonal entry or -1.
template <class T>
__device__ void rf_ilu0(int m, const int *ptr, const int *ind, T *val, const int *diag, int *done, const int *map) {
    int lid = threadIdx.x & 31;
    int idx = (blockIdx.x * blockDim.x + threadIdx.x) / 32;
    if (idx >= m) return;
    int row = map[idx];
    int row_diag = diag[row];
    int row_end = ptr[row + 1];
    for (int j = ptr[row]; j < row_diag; ++j) {
        int local_col = ind[j];
        T local_val = ld(val + j);
        int local_end = ptr[local_col + 1];
        int local_diag = diag[local_col];
        if (local_diag == -1) local_diag = local_end - 1;
        wait_done(done, local_col);
        T diag_val = ld(val + local_diag);
        if (diag_val == (T)0) break;
        local_val = local_val / diag_val;
        if (lid == 0) val[j] = local_val;
        int l = j + 1;
        for (int k = local_diag + 1 + lid; k < local_end; k += 32) {
            int r = row_end - 1;
            int mm = (r + l) >> 1;
            int col_j = ind[mm];
            int col_k = ind[k];
            while (l < r) {
                if (col_j < col_k) l = mm + 1;
                else r = mm;
                mm = (r + l) >> 1;
                col_j = ind[mm];
            }
            if (col_j == col_k) val[l] = fma(-local_val, ld(val + k), ld(val + l));
        }
        __syncwarp();
    }
    __syncwarp();
    if (lid == 0) set_done(done, row);
}

// rocSPARSE's csric0 on T's lower triangle in place: one warp per row (as 64 lanes), rows in the analysis's order;
// each entry left of the diagonal less the lanes' fma sums of the products with its column's row, reduced as
// rocSPARSE's wavefront, times the reciprocal pivot; the diagonal sqrt(|d - sum|) with sum the fma sum of squares.
template <class T>
__device__ void rf_ic0(int m, const int *ptr, const int *ind, T *val, const int *diag, int *done, const int *map) {
    int lid = threadIdx.x & 31;
    int idx = (blockIdx.x * blockDim.x + threadIdx.x) / 32;
    if (idx >= m) return;
    int row = map[idx];
    int row_diag = diag[row];
    int row_begin = ptr[row], row_end = ptr[row + 1];
    T sum = 0;
    for (int j = row_begin; j < row_diag; ++j) {
        int local_col = ind[j];
        T local_val = ld(val + j);
        int local_begin = ptr[local_col];
        int local_diag = diag[local_col];
        if (local_diag == -1) local_diag = row_diag - 1;
        wait_done(done, local_col);
        T diag_val = ld(val + local_diag);
        if (diag_val == (T)0) break;
        diag_val = (T)1 / diag_val;
        T part[2] = {0, 0};
        for (int h = 0; h < 2; h++) {
            int l = row_begin;
            for (int k = local_begin + lid + 32 * h; k < local_diag; k += WF) {
                int r = row_end - 1;
                int mm = (r + l) >> 1;
                int col_j = ind[mm];
                int col_k = ind[k];
                while (l < r) {
                    if (col_j < col_k) l = mm + 1;
                    else r = mm;
                    mm = (r + l) >> 1;
                    col_j = ind[mm];
                }
                if (col_j == col_k) part[h] = fma(ld(val + k), ld(val + mm), part[h]);
            }
        }
        T local_sum = wf_sum(part[0], part[1]);
        local_val = (local_val - local_sum) * diag_val;
        sum = fma(local_val, local_val, sum);
        __syncwarp();
        if (lid == 0) val[j] = local_val;
        __syncwarp();
    }
    if (lid == 0 && row_diag >= 0) {
        T d = ld(val + row_diag) - sum;
        val[row_diag] = sqrt(fabs(d));
    }
    __syncwarp();
    if (lid == 0) set_done(done, row);
}

// rocSOLVER's rf_gather_kernel and rf_scatter_kernel, first half: temp[i] = src[P[i]] (gather) or temp[P[i]] =
// src[i] (scatter) for valid P[i].
template <class T> __device__ void rf_permute(int scatter, int n, int nrhs, const int *P, const T *src, i64 lds, T *temp) {
    i64 e = (i64)blockIdx.x * blockDim.x + threadIdx.x;
    if (e >= (i64)n * nrhs) return;
    int i = (int)(e % n), j = (int)(e / n);
    int ip = P[i];
    if (0 <= ip && ip < n) {
        if (scatter) temp[ip + (i64)j * n] = src[i + j * lds];
        else temp[i + (i64)j * n] = src[ip + j * lds];
    }
}

// Their second half: src = temp.
template <class T> __device__ void rf_copyback(int n, int nrhs, T *src, i64 lds, const T *temp) {
    i64 e = (i64)blockIdx.x * blockDim.x + threadIdx.x;
    if (e >= (i64)n * nrhs) return;
    int i = (int)(e % n), j = (int)(e / n);
    src[i + j * lds] = temp[i + (i64)j * n];
}

// The k-th entry of the (possibly transposed) matrix: val[perm[k]] when perm is given.
template <class T> __device__ __forceinline__ T entry(const T *val, const int *perm, int k) {
    return perm ? ld(val + perm[k]) : ld(val + k);
}

// rocSPARSE's csrsv_device (alpha 1, one right-hand side, in place): one warp per row (as 64 lanes), rows in the
// analysis's order; lane 0 starts from b, each lane subtracts (fma) its entries' products with the solved values,
// stopping (lower) at the diagonal or skipping (upper) what is left of it, the lanes' sums reduced as rocSPARSE's
// wavefront, then times the reciprocal diagonal (non-unit; a zero diagonal counts as 1).
template <class T>
__device__ void rf_csrsv(int m, const int *ptr, const int *ind, const T *val, const int *perm, T *x, int *done,
                         const int *map, int upper, int unit) {
    int lid = threadIdx.x & 31;
    int idx = (blockIdx.x * blockDim.x + threadIdx.x) / 32;
    if (idx >= m) return;
    int row = map[idx];
    int row_begin = ptr[row], row_end = ptr[row + 1];
    T part[2] = {lid == 0 ? x[row] : (T)0, (T)0};
    T diagonal = 1;
    int found = 0;
    for (int h = 0; h < 2; h++) {
        for (int j = row_begin + lid + 32 * h; j < row_end; j += WF) {
            int local_col = ind[j];
            T local_val = entry(val, perm, j);
            if (local_val == (T)0 && local_col == row && !unit) local_val = 1;
            if (upper) {
                if (local_col < row) continue;
                if (local_col == row) {
                    if (!unit) diagonal = (T)1 / local_val, found = 1;
                    continue;
                }
            } else {
                if (local_col > row) break;
                if (local_col == row) {
                    if (!unit) diagonal = (T)1 / local_val, found = 1;
                    break;
                }
            }
            wait_done(done, local_col);
            part[h] = fma(-local_val, ld(x + local_col), part[h]);
        }
    }
    T local_sum = wf_sum(part[0], part[1]);
    if (!unit) {
        // the lane that met the diagonal holds its reciprocal
        unsigned has = __ballot_sync(0xffffffffu, found);
        T d = has ? __shfl_sync(0xffffffffu, diagonal, __ffs(has) - 1) : (T)1;
        local_sum = local_sum * d;
    }
    if (lid == 0) {
        x[row] = local_sum;
        set_done(done, row);
    }
}

// rocSPARSE's csrsm_device (alpha 1, in place on B's columns): one block per row (in the analysis's order) and
// chunk of blockDim.x columns, a thread per column; each column's value b, less (fma, in the row's order) its
// entries' products with the solved values, times the reciprocal diagonal (non-unit; a zero diagonal counts as 1).
template <class T>
__device__ void rf_csrsm(int m, int nrhs, const int *ptr, const int *ind, const T *val, const int *perm, T *B, i64 ldb,
                         int *done, const int *map, int upper, int unit) {
    int idx = blockIdx.x % m;
    int row = map[idx];
    int row_begin = ptr[row], row_end = ptr[row + 1];
    int col_B = (blockIdx.x / m) * blockDim.x + threadIdx.x;
    int id = (blockIdx.x / m) * m;
    i64 idx_B = row + (i64)col_B * ldb;
    T local_sum = col_B < nrhs ? B[idx_B] : (T)0;
    T diagonal = 1;
    for (int j = row_begin; j < row_end; ++j) {
        int local_col = ind[j];
        T local_val = entry(val, perm, j);
        if (local_val == (T)0 && local_col == row && !unit) local_val = 1;
        if (upper) {
            if (local_col < row) continue;
            if (local_col == row) {
                if (!unit) diagonal = (T)1 / local_val;
                continue;
            }
        } else {
            if (local_col > row) break;
            if (local_col == row) {
                if (!unit) diagonal = (T)1 / local_val;
                break;
            }
        }
        if (threadIdx.x == 0) wait_done(done, local_col + id);
        __syncthreads();
        local_sum = col_B < nrhs ? fma(-local_val, ld(B + local_col + (i64)col_B * ldb), local_sum) : (T)0;
    }
    if (!unit) local_sum = local_sum * diagonal;
    if (col_B < nrhs) B[idx_B] = local_sum;
    __threadfence();
    __syncthreads();
    if (threadIdx.x == 0) set_done(done, row + id);
}

#define RF_INST(NAME, ARGS, CALL)                                                                                    \
    extern "C" __global__ void NAME##_s ARGS {                                                                       \
        typedef float T;                                                                                             \
        NAME<T> CALL;                                                                                                \
    }                                                                                                                \
    extern "C" __global__ void NAME##_d ARGS {                                                                       \
        typedef double T;                                                                                            \
        NAME<T> CALL;                                                                                                \
    }

RF_INST(rf_ones, (void *x, int n), ((T *)x, n))
RF_INST(rf_sumlu,
        (int n, const int *Lp, const int *Li, const void *Lx, const int *Up, const int *Ui, const void *Ux,
         const int *LUp, int *LUi, void *LUx),
        (n, Lp, Li, (const T *)Lx, Up, Ui, (const T *)Ux, LUp, LUi, (T *)LUx))
RF_INST(rf_split_copy,
        (int small, int n, const int *Mp, const int *Mi, const void *Mx, const int *Lp, int *Li, void *Lx,
         const int *Up, int *Ui, void *Ux),
        (small, n, Mp, Mi, (const T *)Mx, Lp, Li, (T *)Lx, Up, Ui, (T *)Ux))
RF_INST(rf_split_diag, (int n, const int *Lp, int *Li, void *Lx), (n, Lp, Li, (T *)Lx))
RF_INST(rf_add_paq,
        (int n, const int *P, const int *iQ, const int *Ap, const int *Ai, const void *Ax, const int *Tp,
         const int *Ti, void *Tx),
        (n, P, iQ, Ap, Ai, (const T *)Ax, Tp, Ti, (T *)Tx))
RF_INST(rf_add_qaq,
        (int n, const int *Q, const int *iQ, const int *Ap, const int *Ai, const void *Ax, const int *Tp,
         const int *Ti, void *Tx),
        (n, Q, iQ, Ap, Ai, (const T *)Ax, Tp, Ti, (T *)Tx))
RF_INST(rf_ilu0, (int m, const int *ptr, const int *ind, void *val, const int *diag, int *done, const int *map),
        (m, ptr, ind, (T *)val, diag, done, map))
RF_INST(rf_ic0, (int m, const int *ptr, const int *ind, void *val, const int *diag, int *done, const int *map),
        (m, ptr, ind, (T *)val, diag, done, map))
RF_INST(rf_permute, (int scatter, int n, int nrhs, const int *P, const void *src, i64 lds, void *temp),
        (scatter, n, nrhs, P, (const T *)src, lds, (T *)temp))
RF_INST(rf_copyback, (int n, int nrhs, void *src, i64 lds, const void *temp), (n, nrhs, (T *)src, lds, (const T *)temp))
RF_INST(rf_csrsv,
        (int m, const int *ptr, const int *ind, const void *val, const int *perm, void *x, int *done, const int *map,
         int upper, int unit),
        (m, ptr, ind, (const T *)val, perm, (T *)x, done, map, upper, unit))
RF_INST(rf_csrsm,
        (int m, int nrhs, const int *ptr, const int *ind, const void *val, const int *perm, void *B, i64 ldb,
         int *done, const int *map, int upper, int unit),
        (m, nrhs, ptr, ind, (const T *)val, perm, (T *)B, ldb, done, map, upper, unit))
