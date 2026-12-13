// rocSOLVER 3.32's sterf, steqr and stedc kernels (rocauxiliary_sterf.hpp, rocauxiliary_steqr.hpp,
// rocauxiliary_stedc.hpp, the secular equation solvers seq_eval / seq_solve / seq_solve_ext of
// lapack_device_functions.hpp), statement for statement, with rocSOLVER's launch shapes (the callers in src/imp/eig.rs
// launch them in rocsolver_stedc_template's order). Batches are rocSOLVER's: blockIdx.y (or the thread, for the
// one-thread-per-problem kernels) picks the problem.
//
// Derived from rocSOLVER (https://github.com/ROCm/rocm-libraries, projects/rocsolver), Copyright (c) 2018-2025
// Advanced Micro Devices, Inc., and LAPACK 3.7.0 (Univ. of Tennessee, Univ. of California Berkeley, Univ. of
// Colorado Denver and NAG Ltd.), BSD licenses: redistributions of source code must retain this notice; the software
// is provided "as is", without warranties of any kind.
#include "secular.cuh"

#pragma nv_diag_suppress 550

using namespace roc;

#define STEDC_BDIM 512
#define STEDC_SOLVE_BDIM 4
#define L_F_BCAND_BIT 0
#define L_F_TCAND_BIT 1

// info[j] += v (rocSOLVER's 32-bit info; 64-bit arrays when wide).
__device__ __forceinline__ void info_add(const Buf &info, i64 j, int v) {
    if (!info.p || v == 0) return;
    Ints x = iptr(info, j);
    if (x.wide)
        atomicAdd((unsigned long long *)x.p, (unsigned long long)(long long)v);
    else
        atomicAdd((int *)x.p, v);
}

// ---------------------------------------------------------------------------------------------------------------
// sterf and steqr

// sterf_kernel: one thread per problem (grid: batch). info is set.
template <class S> __device__ void sterf_k(int n, Buf Db, Buf Eb, Buf info, int batch) {
    int bid = blockIdx.x * blockDim.x + threadIdx.x;
    if (bid >= batch) return;
    S eps, ssfmin, ssfmax;
    roc_consts(eps, ssfmin, ssfmax);
    int inf = 0;
    run_sterf<S>(n, ptr<S>(Db, bid), ptr<S>(Eb, bid), inf, 30 * n, eps, ssfmin, ssfmax);
    if (info.p) iptr(info, bid).set(0, inf);
}

// steqr_kernel: grid (1, batch), block of `warpSize` threads. C := C Q. work: 2 n reals per problem. info is set.
template <class T, class S> __device__ void steqr_k(int n, Buf Db, Buf Eb, Buf Cb, int ldc, Buf info, S *WW) {
    int bid = blockIdx.y;
    __shared__ int inf;
    if (threadIdx.x == 0) inf = 0;
    __syncthreads();
    S eps, ssfmin, ssfmax;
    roc_consts(eps, ssfmin, ssfmax);
    run_steqr<T, S>(threadIdx.x, blockDim.x, n, ptr<S>(Db, bid), ptr<S>(Eb, bid), ptr<T>(Cb, bid), ldc, &inf,
                    WW + (i64)bid * 2 * n, 30 * n, eps, ssfmin, ssfmax);
    __syncthreads();
    if (threadIdx.x == 0 && info.p) iptr(info, bid).set(0, inf);
}

// init_ident of C (n x n): grid (n, batch).
template <class T> __device__ void ident_k(int n, Buf Cb, int ldc) {
    T *C = ptr<T>(Cb, blockIdx.y);
    int j = blockIdx.x;
    for (int i = threadIdx.x; i < n; i += blockDim.x) C[i + (i64)j * ldc] = i == j ? mk<T>(1) : mk<T>(0);
}

// ---------------------------------------------------------------------------------------------------------------
// stedc's work layouts (rocauxiliary_stedc.hpp)

__device__ __forceinline__ int splits_size(int n) { return 13 * n; }
__device__ __forceinline__ int tmpz_size(int n) { return 10 * n; }
__device__ __forceinline__ i64 tempgemm_size(int n) { return 2 * (i64)n * n; }

#define SPLITS(nm, i) (splits + (i) * n)
#define TMPZ(i) (tmpz + (i) * n)

// The pieces of the splits map: msz, mps, bsz, bps, em, nsz, nps, ndd, mask, dcount, map, cand.
#define DECL_SPLITS                                                                                                  \
    int *splits = splitsA + (i64)bid * splits_size(n);                                                               \
    int *msz = splits + 0 * n, *mps = splits + 1 * n, *bsz = splits + 2 * n, *bps = splits + 3 * n;                 \
    int *em = splits + 4 * n, *nsz = splits + 5 * n, *nps = splits + 6 * n, *ndd = splits + 7 * n;                  \
    int *mask = splits + 8 * n, *dcount = splits + 9 * n, *map = splits + 10 * n, *cand = splits + 11 * n;           \
    (void)msz, (void)mps, (void)bsz, (void)bps, (void)em, (void)nsz, (void)nps, (void)ndd, (void)mask, (void)dcount, \
        (void)map, (void)cand;
// The pieces of tmpz: z, evs, cc, ss, tolsD, tolsZ, md, cd, cz, r1p.
#define DECL_TMPZ                                                                                                    \
    S *tmpz = tmpzA + (i64)bid * tmpz_size(n);                                                                       \
    S *z = tmpz + 0 * n, *evs = tmpz + 1 * n, *cc = tmpz + 2 * n, *ss = tmpz + 3 * n, *tolsD = tmpz + 4 * n;        \
    S *tolsZ = tmpz + 5 * n, *md = tmpz + 6 * n, *cd = tmpz + 7 * n, *cz = tmpz + 8 * n, *r1p = tmpz + 9 * n;       \
    (void)z, (void)evs, (void)cc, (void)ss, (void)tolsD, (void)tolsZ, (void)md, (void)cd, (void)cz, (void)r1p;
#define DECL_TEMPGEMM                                                                                                \
    S *tempgemm = tempgemmA + (i64)bid * tempgemm_size(n);                                                           \
    S *vecs = tempgemm, *etmpd = tempgemm + (i64)n * n;                                                              \
    (void)vecs, (void)etmpd;

// ---------------------------------------------------------------------------------------------------------------
// stedc's kernels

// stedc_divide_kernel: a thread per problem (grid: ceil(batch / 512) x 512).
template <class S> __device__ void stedc_divide(int levs, int blks, int n, Buf Db, Buf Eb, int batch, int *splitsA) {
    int bid = blockIdx.x * blockDim.x + threadIdx.x;
    if (bid < batch) {
        S *D = ptr<S>(Db, bid), *E = ptr<S>(Eb, bid);
        DECL_SPLITS
        msz[0] = n;
        for (int i = 0; i < levs; ++i) {
            for (int j = (1 << i); j > 0; --j) {
                int t = msz[j - 1];
                msz[j * 2 - 1] = t / 2 + (t & 1);
                msz[j * 2 - 2] = t / 2;
            }
        }
        int p2 = 0;
        mps[0] = p2;
        for (int i = 1; i < blks; ++i) {
            p2 += msz[i - 1];
            mps[i] = p2;
            S p = E[p2 - 1];
            D[p2] -= p;
            D[p2 - 1] -= p;
        }
    }
}

// stedc_solve_kernel: grid (blks, batch), 64 threads: steqr (unordered) on each sub-block of V.
template <class S>
__device__ void stedc_solve(int levs, int n, Buf Db, Buf Eb, Buf Vb, int ldv, Buf info, S *WA, int *splitsA) {
    int bid = blockIdx.y, sid = blockIdx.x;
    S *C = ptr<S>(Vb, bid), *D = ptr<S>(Db, bid), *E = ptr<S>(Eb, bid);
    DECL_SPLITS
    S *W = WA + (i64)bid * 2 * n;
    S eps, ssfmin, ssfmax;
    roc_consts(eps, ssfmin, ssfmax);
    __shared__ int inf;
    if (threadIdx.x == 0) inf = 0;
    __syncthreads();
    int sz = msz[sid];
    int p2 = mps[sid];
    run_steqr<S, S>(threadIdx.x, blockDim.x, sz, D + p2, E + p2, C + p2 + (i64)p2 * ldv, ldv, &inf, W + p2 * 2,
                    30 * sz, eps, ssfmin, ssfmax, false);
    __syncthreads();
    if (threadIdx.x == 0) info_add(info, bid, inf);
}

// stedc_update_splits: grid (1, batch), 512 threads.
__device__ void stedc_update_splits(int levs, int k, int n, int *splitsA) {
    int bid = blockIdx.y;
    DECL_SPLITS
    int n_blocks = 1 << levs;
    int n_merges = 1 << (levs - k - 1);
    if (k == 0) {
        for (int i = threadIdx.x; i < n_blocks; i += blockDim.x) {
            int sz = msz[i];
            int p1 = mps[i];
            for (int j = 0; j < sz; j++) em[p1 + j] = i;
        }
    }
    for (int i = threadIdx.x; i < n_merges * 2; i += blockDim.x) {
        bsz[i] = msz[i];
        bps[i] = mps[i];
    }
    __syncthreads();
    for (int i = threadIdx.x; i < n_merges; i += blockDim.x) {
        int sz1 = bsz[i * 2 + 0];
        int sz2 = bsz[i * 2 + 1];
        int p1 = bps[i * 2];
        msz[i] = sz1 + sz2;
        mps[i] = p1;
    }
    __syncthreads();
    for (int i = threadIdx.x; i < n; i += blockDim.x) {
        int m = em[i] / 2;
        nsz[i] = msz[m];
        nps[i] = mps[m];
        map[i] = 0;
        dcount[i] = 0;
    }
    __syncthreads();
    for (int i = threadIdx.x; i < n; i += blockDim.x) em[i] /= 2;
}
extern "C" __global__ void __launch_bounds__(STEDC_BDIM) stedc_update_splits_k(int levs, int k, int n, int *splits) {
    stedc_update_splits(levs, k, n, splits);
}

// stedc_mergePrepare_DeflateZero_kernel: grid (n_merges, batch), 512 threads.
template <class S>
__device__ void stedc_deflate_zero(int k, int n, Buf Db, Buf Eb, Buf Vb, int ldc, S *tmpzA, int *splitsA, S eps) {
    int bid = blockIdx.y, sid = blockIdx.x;
    S *C = ptr<S>(Vb, bid), *D = ptr<S>(Db, bid), *E = ptr<S>(Eb, bid);
    DECL_SPLITS
    DECL_TMPZ
    int sz1 = bsz[sid * 2 + 0];
    int sz2 = bsz[sid * 2 + 1];
    int p1 = bps[sid * 2 + 0];
    int p2 = bps[sid * 2 + 1];

    S p = 2 * E[p2 - 1];
    for (int i = threadIdx.x; i < sz1 + sz2; i += blockDim.x) r1p[p1 + i] = p;

    S maxd = 0;
    S maxz = 0;
    for (int i = threadIdx.x; i < sz1; i += blockDim.x) {
        S val = C[p2 - 1 + (i64)(p1 + i) * ldc] / sqrt(2.0);
        z[p1 + i] = val;
        maxz = fmax(maxz, rabs(val));
    }
    for (int i = threadIdx.x; i < sz2; i += blockDim.x) {
        S val = C[p2 - 0 + (i64)(p2 + i) * ldc] / sqrt(2.0);
        z[p2 + i] = val;
        maxz = fmax(maxz, rabs(val));
    }

    int sz = sz1 + sz2;
    for (int i = threadIdx.x; i < sz; i += blockDim.x) maxd = fmax(maxd, rabs(D[p1 + i]));

    __shared__ S lmaxz[STEDC_BDIM];
    __shared__ S lmaxd[STEDC_BDIM];
    lmaxd[threadIdx.x] = maxd;
    lmaxz[threadIdx.x] = maxz;
    __syncthreads();
    int dim2 = blockDim.x / 2;
    while (dim2 > 0) {
        if (threadIdx.x < dim2) {
            S vald = lmaxd[threadIdx.x + dim2];
            S valz = lmaxz[threadIdx.x + dim2];
            maxd = fmax(maxd, vald);
            maxz = fmax(maxz, valz);
            lmaxd[threadIdx.x] = maxd;
            lmaxz[threadIdx.x] = maxz;
        }
        dim2 /= 2;
        __syncthreads();
    }
    maxd = lmaxd[0];
    maxz = lmaxz[0];

    S tolD = 8 * eps * fmax(maxd, maxz);
    S tolZ = 8 * eps * fmax(maxd, maxz);
    for (int i = threadIdx.x; i < sz; i += blockDim.x) {
        tolsD[p1 + i] = tolD;
        tolsZ[p1 + i] = tolZ;
    }
    for (int i = threadIdx.x; i < sz; i += blockDim.x) {
        S g = z[p1 + i];
        mask[p1 + i] = (rabs(p * g) <= tolZ) ? 0 : 1;
    }
}

// stedc_mergePrepare_SortD_kernel: grid (n, batch), 512 threads.
template <class S> __device__ void stedc_sort_d(int k, int n, Buf Db, S *tmpzA, int *splitsA) {
    int bid = blockIdx.y, gid = blockIdx.x;
    S *D = ptr<S>(Db, bid);
    DECL_SPLITS
    DECL_TMPZ
    S d = D[gid];
    int sz = nsz[gid];
    int p1 = nps[gid];
    int def = mask[gid];
    int dd = 0;

    constexpr int regs = 8;
    const int chunk_width = regs * blockDim.x;
    const int n_chunks = (sz - 1) / chunk_width + 1;
    S bval[regs];
    int maskval[regs];
    int nan = 0, lt = 0, eq = 0;
    for (int chunk = 0; chunk < n_chunks; chunk++) {
        for (int i = 0; i < regs; i++) {
            int x = chunk * chunk_width + i * blockDim.x + threadIdx.x;
            if (x < sz) {
                bval[i] = D[p1 + x];
                maskval[i] = mask[p1 + x];
            }
        }
        for (int i = 0; i < regs; i++) {
            int x = chunk * chunk_width + i * blockDim.x + threadIdx.x;
            if (x < sz) {
                nan += isnan(bval[i]);
                dd += maskval[i] > 0;
                lt += (def < maskval[i]) || (def == maskval[i] && bval[i] < d);
                eq += (def == maskval[i]) && (bval[i] == d && (p1 + x) < gid);
            }
        }
    }
    int pos = lt + eq;
    __shared__ int lpos[STEDC_BDIM];
    __shared__ int ldd[STEDC_BDIM];
    lpos[threadIdx.x] = pos;
    ldd[threadIdx.x] = dd;
    for (int r = blockDim.x / 2; r > 0; r /= 2) {
        __syncthreads();
        if (threadIdx.x < r) {
            pos += lpos[threadIdx.x + r];
            dd += ldd[threadIdx.x + r];
            lpos[threadIdx.x] = pos;
            ldd[threadIdx.x] = dd;
        }
    }
    if (threadIdx.x == 0) {
        ndd[pos + p1] = dd;
        map[pos + p1] = gid;
        md[pos + p1] = d;
    }
    __syncthreads();
    if (nan) md[gid] = NAN;
}

// stedc_mergePrepare_SetCandFlags_kernel: grid (ceil(n / 512), batch), 512 threads.
template <class S> __device__ void stedc_cand_flags(int k, int n, S *tmpzA, int *splitsA) {
    int bid = blockIdx.y;
    DECL_SPLITS
    DECL_TMPZ
    int i = threadIdx.x + blockDim.x * blockIdx.x;
    if (i < n) {
        int next = (i + 1) < n ? (i + 1) : i;
        int prev = (i > 0) ? (i - 1) : 0;
        S tol = tolsD[i];
        S d = md[i];
        S dn = md[next];
        S dp = md[prev];
        int dd = ndd[i];
        int p1 = nps[i];
        int pn = nps[next];
        int pp = nps[prev];
        int bcandidate = (i - p1 < dd - 1) && p1 == pn && rabs(d - dn) <= tol && i != (n - 1);
        int tcandidate = (i - p1 < dd) && p1 == pp && rabs(d - dp) <= tol && i > 0;
        cand[i] = (bcandidate << L_F_BCAND_BIT) + (tcandidate << L_F_TCAND_BIT);
    }
}

// stedc_mergePrepare_DeflateCount_kernel: grid (ceil(n / 512), batch), 512 threads.
template <class S> __device__ void stedc_deflate_count(int k, int n, S *tmpzA, int *splitsA) {
    int bid = blockIdx.y;
    DECL_SPLITS
    DECL_TMPZ
    constexpr int max_len = 4096;
    __shared__ S ldsD[max_len];
    __shared__ int lcand[max_len];
    constexpr int F_BCAND = 1 << L_F_BCAND_BIT;
    constexpr int F_TCAND = 1 << L_F_TCAND_BIT;

    int start = blockDim.x * blockIdx.x;
    int base = start + threadIdx.x;
    int prev = (base > 0) ? (base - 1) : 0;
    int candp = (prev < n) ? cand[prev] : 0;
    int candb = (base < n) ? cand[base] : 0;
    S bval = (base < n) ? md[base] : 0;
    S tol = (base < n) ? tolsD[base] : 0;

    for (int i = threadIdx.x; i < max_len; i += blockDim.x) {
        int x = start + i;
        ldsD[i] = (x < n) ? md[x] : 0;
        lcand[i] = (x < n) ? cand[x] : 0;
    }
    __syncthreads();

    if ((candb & F_BCAND) && (base == 0 || !(candp & F_BCAND))) {
        int top = base + 2;
        int candt = lcand[top - start];
        while (top < n && (candt & F_TCAND)) {
            S tval = (top - start) < max_len ? ldsD[top - start] : md[top];
            if ((tval - bval) > tol) {
                dcount[base] = top - base - 1;
                base = top;
                bval = tval;
            }
            top++;
            candt = (top - start) < max_len ? lcand[top - start] : cand[top];
        }
        dcount[base] = top - base - 1;
    }
}

// stedc_mergePrepare_DeflateApply_kernel: grid (ceil(n / 512), batch), 512 threads.
template <class S> __device__ void stedc_deflate_apply(int k, int n, S *tmpzA, int *splitsA) {
    int bid = blockIdx.y;
    DECL_SPLITS
    DECL_TMPZ
    constexpr int max_len = 4096;
    __shared__ S lz[max_len];
    __shared__ int lmap[max_len];

    int start = blockDim.x * blockIdx.x;
    int base = start + threadIdx.x;
    int cnt = (base < n) ? dcount[base] : 0;

    for (int i = threadIdx.x; i < max_len; i += blockDim.x) {
        int x = start + i;
        lmap[i] = (x < n) ? map[x] : 0;
        lz[i] = (x < n) ? z[map[x]] : 0;
    }
    __syncthreads();

    if (cnt) {
        S baseval = lz[threadIdx.x];
        for (int j = 0; j < cnt; j++) {
            int top = base + j + 1;
            int idx = (top - start) < max_len ? lmap[top - start] : map[top];
            S g = (top - start) < max_len ? lz[top - start] : z[idx];
            S f = baseval;
            S c, s, rr;
            lartg(f, g, c, s, rr);
            baseval = rr;
            mask[idx] = 0;
            z[idx] = 0;
            cc[idx] = c;
            ss[idx] = s;
        }
        z[lmap[threadIdx.x]] = baseval;
    }
}

// stedc_mergeRotate_kernel: grid (n, batch), 512 threads.
template <class S> __device__ void stedc_rotate(int k, int n, Buf Vb, int ldc, S *tmpzA, int *splitsA) {
    int bid = blockIdx.y;
    S *C = ptr<S>(Vb, bid);
    DECL_SPLITS
    DECL_TMPZ
    constexpr int regs = 16;
    const int chunk_width = regs * blockDim.x;
    const int n_chunks = (n - 1) / chunk_width + 1;
    S bval[regs];
    S tval[regs];
    int dgs = blockIdx.x;
    int dcnt = dcount[dgs];
    if (dcnt) {
        int base = map[dgs];
        S *Cbase = C + (i64)base * ldc;
        for (int chunk = 0; chunk < n_chunks; chunk++) {
            for (int i = 0; i < regs; i++) {
                int x = chunk * chunk_width + i * blockDim.x + threadIdx.x;
                if (x < n) bval[i] = Cbase[x];
            }
            for (int dn = 0; dn < dcnt; dn++) {
                int top = map[dgs + dn + 1];
                S c = cc[top];
                S s = ss[top];
                S *Ctop = C + (i64)top * ldc;
                for (int i = 0; i < regs; i++) {
                    int x = chunk * chunk_width + i * blockDim.x + threadIdx.x;
                    if (x < n) tval[i] = Ctop[x];
                }
                for (int i = 0; i < regs; i++) {
                    S valf = bval[i];
                    S valg = tval[i];
                    bval[i] = valf * c - valg * s;
                    tval[i] = valf * s + valg * c;
                }
                for (int i = 0; i < regs; i++) {
                    int x = chunk * chunk_width + i * blockDim.x + threadIdx.x;
                    if (x < n) Ctop[x] = tval[i];
                }
                __syncthreads();
            }
            for (int i = 0; i < regs; i++) {
                int x = chunk * chunk_width + i * blockDim.x + threadIdx.x;
                if (x < n) Cbase[x] = bval[i];
            }
        }
    }
}

// stedc_mergeValues_SortDZ_kernel: grid (n, batch), 512 threads.
template <class S> __device__ void stedc_sort_dz(int k, int n, Buf Db, S *tmpzA, int *splitsA) {
    int bid = blockIdx.y, gid = blockIdx.x;
    S *D = ptr<S>(Db, bid);
    DECL_SPLITS
    DECL_TMPZ
    S sig = (r1p[gid] < 0) ? -1 : 1;
    S d_ = D[gid];
    S sd_ = sig * d_;
    S z_ = z[gid];
    int sz = nsz[gid];
    int p1 = nps[gid];
    int def = mask[gid];

    constexpr int regs = 8;
    const int chunk_width = regs * blockDim.x;
    const int n_chunks = (sz - 1) / chunk_width + 1;
    S bval[regs];
    int maskval[regs];
    int nan = 0, lt = 0, eq = 0;
    int dd = 0;
    for (int chunk = 0; chunk < n_chunks; chunk++) {
        for (int i = 0; i < regs; i++) {
            int x = chunk * chunk_width + i * blockDim.x + threadIdx.x;
            if (x < sz) {
                bval[i] = sig * D[p1 + x];
                maskval[i] = mask[p1 + x];
            }
        }
        for (int i = 0; i < regs; i++) {
            int x = chunk * chunk_width + i * blockDim.x + threadIdx.x;
            if (x < sz) {
                nan += isnan(bval[i]);
                dd += maskval[i] > 0;
                lt += (def < maskval[i]) || (def == maskval[i] && bval[i] < sd_);
                eq += (def == maskval[i]) && (bval[i] == sd_ && (p1 + x) < gid);
            }
        }
    }
    int pos = lt + eq;
    __shared__ int lpos[STEDC_BDIM];
    __shared__ int ldd[STEDC_BDIM];
    lpos[threadIdx.x] = pos;
    ldd[threadIdx.x] = dd;
    __syncthreads();
    int dim2 = blockDim.x / 2;
    while (dim2 > 0) {
        if (threadIdx.x < dim2) {
            pos += lpos[threadIdx.x + dim2];
            dd += ldd[threadIdx.x + dim2];
            lpos[threadIdx.x] = pos;
            ldd[threadIdx.x] = dd;
        }
        dim2 /= 2;
        __syncthreads();
    }
    if (threadIdx.x == 0) {
        ndd[pos + p1] = dd;
        map[pos + p1] = gid;
        cd[pos + p1] = sd_;
        cz[pos + p1] = z_;
        evs[pos + p1] = d_;
    }
    __syncthreads();
    if (nan) cd[gid] = NAN;
}

// stedc_mergeValues_copyD_kernel: grid (n, batch), 512 threads.
template <class S> __device__ void stedc_copy_d(int k, int n, Buf Db, S *tmpzA, S *tempgemmA, int *splitsA) {
    int bid = blockIdx.y, eid = blockIdx.x;
    S *D = ptr<S>(Db, bid);
    DECL_SPLITS
    DECL_TMPZ
    DECL_TEMPGEMM
    int dd = ndd[eid];
    int p1 = nps[eid];
    int x = threadIdx.x + blockDim.x * blockIdx.x;
    if (x < n) D[x] = evs[x];
    for (int i = threadIdx.x; i < dd; i += blockDim.x) etmpd[(i64)eid * n + i] = cd[p1 + i];
}

// stedc_mergeValues_Solve_kernel: grid (ceil(n / 4), batch), 4 threads.
template <class S> __device__ void stedc_values_solve(int k, int n, S *tmpzA, S *tempgemmA, int *splitsA, S eps) {
    int bid = blockIdx.y;
    DECL_SPLITS
    DECL_TMPZ
    DECL_TEMPGEMM
    int i = threadIdx.x + blockDim.x * blockIdx.x;
    if (i < n) {
        S p = r1p[i];
        int p1 = nps[i];
        int dd = ndd[i];
        if ((i - p1) < dd) {
            int c = i - p1;
            if (c == dd - 1)
                seq_solve_ext(dd, etmpd + (i64)i * n, cz + p1, rabs(p), evs + i, eps);
            else
                seq_solve(dd, etmpd + (i64)i * n, cz + p1, rabs(p), c, evs + i, eps);
            if (p < 0) evs[i] *= -1;
        }
    }
}

// stedc_mergeValues_Rescale_kernel: grid (n, batch), 512 threads.
template <class S> __device__ void stedc_rescale(int k, int n, Buf Db, S *tmpzA, S *tempgemmA, int *splitsA) {
    int bid = blockIdx.y, eid = blockIdx.x;
    S *D = ptr<S>(Db, bid);
    DECL_SPLITS
    DECL_TMPZ
    DECL_TEMPGEMM
    int p1 = nps[eid];
    int dd = ndd[eid];
    S *zz = cz;
    int i = eid - p1;
    if (i < dd) {
        S valf = 1;
        for (int j = threadIdx.x; j < dd; j += blockDim.x) {
            S valg = etmpd[(i64)(p1 + j) * n + i];
            valf *= ((p1 + i) == (p1 + j)) ? valg : valg / (D[p1 + i] - D[p1 + j]);
        }
        __shared__ S lds[STEDC_BDIM];
        int dim2 = blockDim.x / 2;
        lds[threadIdx.x] = valf;
        __syncthreads();
        while (dim2 > 0) {
            if (threadIdx.x < dim2) {
                valf *= lds[threadIdx.x + dim2];
                lds[threadIdx.x] = valf;
            }
            dim2 /= 2;
            __syncthreads();
        }
        if (threadIdx.x == 0) {
            valf = sqrt(rabs(valf));
            zz[eid] = zz[eid] < 0 ? -valf : valf;
        }
    }
}

// stedc_mergeVectors_kernel<USEGEMM = true>: grid (n, batch), 512 threads.
template <class S> __device__ void stedc_vectors(int k, int n, S *tmpzA, S *tempgemmA, int *splitsA) {
    int bid = blockIdx.y, eid = blockIdx.x;
    int tidb = threadIdx.x, dim = blockDim.x;
    DECL_SPLITS
    DECL_TMPZ
    DECL_TEMPGEMM
    S *zz = cz;
    int p1 = nps[eid];
    int sz = nsz[eid];
    int dd = ndd[eid];
    __syncthreads();
    __shared__ S inrms[STEDC_BDIM];
    S nrm = 0;
    S *putvec = vecs;
    if (eid - p1 < dd) {
        nrm = 0;
        for (int i = tidb; i < dd; i += dim) {
            S valf = zz[p1 + i] / etmpd[i + (i64)eid * n];
            nrm += valf * valf;
            putvec[i + (i64)eid * n] = valf;
        }
        inrms[tidb] = nrm;
        for (int r = dim / 2; r > 0; r /= 2) {
            __syncthreads();
            if (tidb < r) {
                nrm += inrms[tidb + r];
                inrms[tidb] = nrm;
            }
        }
        __syncthreads();
        nrm = sqrt(inrms[0]);
    }
    for (int i = tidb; i < p1 + sz; i += dim) {
        if (i >= p1 && (eid - p1) < dd && (i - p1) < dd)
            etmpd[i + (i64)eid * n] = vecs[i - p1 + (i64)eid * n] / nrm;
        else
            etmpd[i + (i64)eid * n] = 0;
    }
}

// stedc_mergeUpdate_kernel: grid (n, batch), 512 threads.
template <class S> __device__ void stedc_update(int k, int n, Buf Db, Buf Vb, int ldc, S *tmpzA, S *tempgemmA,
                                                int *splitsA) {
    int bid = blockIdx.y, eid = blockIdx.x;
    S *C = ptr<S>(Vb, bid), *D = ptr<S>(Db, bid);
    DECL_SPLITS
    DECL_TMPZ
    DECL_TEMPGEMM
    int p1 = nps[eid];
    int sz = nsz[eid];
    int dd = ndd[eid];
    if (eid - p1 < dd) {
        if (threadIdx.x == 0) D[eid] = evs[eid];
        for (int i = p1 + threadIdx.x; i < p1 + sz; i += blockDim.x) C[i + (i64)eid * ldc] = vecs[i + (i64)eid * n];
    }
}

// stedc_copyC between C (or V) and a buffer: grid (n, batch), 512 threads. Column `gid` of In to column `gid` of
// Out (reshuffle: Out's column gid is In's column map[gid]).
template <class T>
__device__ void stedc_copy_c(int n, Buf Inb, int ldin, Buf Outb, int ldout, int *splitsA, bool reshuffle) {
    int bid = blockIdx.y, gid = blockIdx.x;
    int src_col = gid;
    if (reshuffle) {
        DECL_SPLITS
        src_col = map[gid];
    }
    const T *src = ptr<T>(Inb, bid) + (i64)ldin * src_col;
    T *dst = ptr<T>(Outb, bid) + (i64)ldout * gid;
    for (int x = threadIdx.x; x < n; x += blockDim.x) dst[x] = src[x];
}

// stedc_sort: eigenvalues of Din ascending into Dout, the columns of Cin moved alike into Cout. grid (n, batch),
// 512 threads.
template <class T, class S> __device__ void stedc_sort(int n, Buf Dinb, Buf Doutb, Buf Cinb, int ldcin, Buf Coutb,
                                                       int ldcout) {
    int bid = blockIdx.y, gid = blockIdx.x;
    const S *Din = ptr<S>(Dinb, bid);
    S *Dout = ptr<S>(Doutb, bid);
    S d = Din[gid];
    int nan = 0, lt = 0, eq = 0;
    // rocSOLVER's chunked loop visits x = threadIdx.x + i * blockDim.x: the counts do not depend on the order
    for (int x = threadIdx.x; x < n; x += blockDim.x) {
        S b = Din[x];
        nan += isnan(b);
        lt += (b < d);
        eq += (b == d && x < gid);
    }
    int pos = lt + eq;
    __shared__ int lpos[STEDC_BDIM];
    lpos[threadIdx.x] = pos;
    for (int r = blockDim.x / 2; r > 0; r /= 2) {
        __syncthreads();
        if (threadIdx.x < r) {
            pos += lpos[threadIdx.x + r];
            lpos[threadIdx.x] = pos;
        }
    }
    __syncthreads();
    pos = lpos[0];
    if (threadIdx.x == 0) Dout[pos] = d;
    if (nan) Dout[gid] = NAN;
    const T *src = ptr<T>(Cinb, bid) + (i64)ldcin * gid;
    T *dst = ptr<T>(Coutb, bid) + (i64)ldcout * pos;
    for (int x = threadIdx.x; x < n; x += blockDim.x) dst[x] = src[x];
}

// local_gemm's copy_mat<T, S, part> of complex C: the real (`imag` 0) or imaginary parts of C to the real buffer W
// (n x n, ld n, n^2 per problem; `to_c` 0), or W's values into those parts of C (`to_c` 1). grid (n, batch).
template <class T, class S> __device__ void stedc_part(int n, Buf Cb, int ldc, S *WA, int imag, int to_c) {
    int bid = blockIdx.y, j = blockIdx.x;
    S *C = (S *)ptr<T>(Cb, bid);
    S *W = WA + (i64)bid * n * n;
    for (int i = threadIdx.x; i < n; i += blockDim.x) {
        S *c = C + 2 * (i + (i64)j * ldc) + imag;
        if (to_c)
            *c = W[i + (i64)j * n];
        else
            W[i + (i64)j * n] = *c;
    }
}

// A real n x n matrix V (in C's memory when evect is tridiagonal: leading dimension 2 ldc for complex C) into
// complex C: real parts V, imaginary parts zero (copy_mat to a buffer, set_zero, copy_mat from it). grid (n, batch).
template <class T, class S> __device__ void stedc_real_to_c(int n, Buf Cb, int ldc, S *WA) {
    int bid = blockIdx.y, j = blockIdx.x;
    T *C = ptr<T>(Cb, bid);
    S *W = WA + (i64)bid * n * n;
    const S *V = (const S *)C;
    for (int i = threadIdx.x; i < n; i += blockDim.x) W[i + (i64)j * n] = V[i + (i64)j * 2 * ldc];
}
template <class T, class S> __device__ void stedc_real_from(int n, Buf Cb, int ldc, S *WA) {
    int bid = blockIdx.y, j = blockIdx.x;
    T *C = ptr<T>(Cb, bid);
    const S *W = WA + (i64)bid * n * n;
    for (int i = threadIdx.x; i < n; i += blockDim.x) C[i + (i64)j * ldc] = mk<T>(W[i + (i64)j * n], 0);
}

// ---------------------------------------------------------------------------------------------------------------
// Instantiations: NAME_s / NAME_d over the real type S; NAME_s/d/c/z for an element type T.

// stedc_merge_ptrs: one thread. The device pointers of a level's 2^lvl merge blocks for the two batched gemms of
// uniform size (rocSOLVER computes them on the host and copies them with hipMemcpyAsync). Block b's size and offset
// follow rocSOLVER's halving table: from n, each bit of b (most significant first) takes the lower half t / 2 (0)
// or the upper (t + 1) / 2 (1). The blocks of size n >> lvl come first (nb0 of them, out[0, 3 nb0)), then the others;
// each class is [V blocks | etmpd blocks | vecs blocks], V at ld ldv, etmpd and vecs at ld n, rs bytes per element.
extern "C" __global__ void stedc_merge_ptrs(long long n, int lvl, unsigned long long v0, long long ldv,
                                            unsigned long long e0, unsigned long long c0, int rs, int nb0,
                                            unsigned long long *out) {
    if (threadIdx.x != 0 || blockIdx.x != 0)
        return;
    long long nm = 1ll << lvl, ns0 = n >> lvl;
    long long nb[2] = {nb0, nm - nb0}, at[2] = {0, 0};
    unsigned long long *base[2] = {out, out + 3 * nb0};
    for (long long b = 0; b < nm; b++) {
        long long t = n, ps = 0;
        for (int i = lvl - 1; i >= 0; i--) {
            if ((b >> i) & 1) {
                ps += t / 2;
                t = t / 2 + (t & 1);
            } else
                t = t / 2;
        }
        int cl = t != ns0;
        long long j = at[cl]++;
        base[cl][j] = v0 + (unsigned long long)(ps + ps * ldv) * rs;
        base[cl][j + nb[cl]] = e0 + (unsigned long long)(ps + ps * n) * rs;
        base[cl][j + 2 * nb[cl]] = c0 + (unsigned long long)(ps + ps * n) * rs;
    }
}

#define REAL2(NAME, BOUNDS, ARGS, CALL)                                                                              \
    extern "C" __global__ void __launch_bounds__(BOUNDS) NAME##_s ARGS {                                             \
        typedef float S;                                                                                             \
        NAME<float> CALL;                                                                                            \
    }                                                                                                                \
    extern "C" __global__ void __launch_bounds__(BOUNDS) NAME##_d ARGS {                                             \
        typedef double S;                                                                                            \
        NAME<double> CALL;                                                                                           \
    }
#define ELEM1(NAME, P, TT, SS, BOUNDS, ARGS, CALL)                                                                \
    extern "C" __global__ void __launch_bounds__(BOUNDS) NAME##_##P ARGS {                                           \
        typedef TT T;                                                                                                \
        typedef SS S;                                                                                                \
        NAME<T, S> CALL;                                                                                             \
    }
#define ELEM4(NAME, BOUNDS, ARGS, CALL)                                                                              \
    ELEM1(NAME, s, float, float, BOUNDS, ARGS, CALL)                                                                 \
    ELEM1(NAME, d, double, double, BOUNDS, ARGS, CALL)                                                               \
    ELEM1(NAME, c, cf, float, BOUNDS, ARGS, CALL)                                                                    \
    ELEM1(NAME, z, cd, double, BOUNDS, ARGS, CALL)
#define ELEM4T(NAME, BOUNDS, ARGS, CALL)                                                                             \
    extern "C" __global__ void __launch_bounds__(BOUNDS) NAME##_s ARGS { NAME<float> CALL; }                         \
    extern "C" __global__ void __launch_bounds__(BOUNDS) NAME##_d ARGS { NAME<double> CALL; }                        \
    extern "C" __global__ void __launch_bounds__(BOUNDS) NAME##_c ARGS { NAME<cf> CALL; }                            \
    extern "C" __global__ void __launch_bounds__(BOUNDS) NAME##_z ARGS { NAME<cd> CALL; }

REAL2(sterf_k, 512, (int n, Buf D, Buf E, Buf info, int batch), (n, D, E, info, batch))
ELEM4(steqr_k, 64, (int n, Buf D, Buf E, Buf C, int ldc, Buf info, void *W), (n, D, E, C, ldc, info, (S *)W))
REAL2(stedc_divide, STEDC_BDIM, (int levs, int blks, int n, Buf D, Buf E, int batch, int *splits),
      (levs, blks, n, D, E, batch, splits))
REAL2(stedc_solve, 64, (int levs, int n, Buf D, Buf E, Buf V, int ldv, Buf info, void *W, int *splits),
      (levs, n, D, E, V, ldv, info, (S *)W, splits))
REAL2(stedc_deflate_zero, STEDC_BDIM,
      (int k, int n, Buf D, Buf E, Buf V, int ldv, void *tmpz, int *splits),
      (k, n, D, E, V, ldv, (S *)tmpz, splits, roc_eps<S>()))
REAL2(stedc_sort_d, STEDC_BDIM, (int k, int n, Buf D, void *tmpz, int *splits), (k, n, D, (S *)tmpz, splits))
REAL2(stedc_cand_flags, STEDC_BDIM, (int k, int n, void *tmpz, int *splits), (k, n, (S *)tmpz, splits))
REAL2(stedc_deflate_count, STEDC_BDIM, (int k, int n, void *tmpz, int *splits), (k, n, (S *)tmpz, splits))
REAL2(stedc_deflate_apply, STEDC_BDIM, (int k, int n, void *tmpz, int *splits), (k, n, (S *)tmpz, splits))
REAL2(stedc_rotate, STEDC_BDIM, (int k, int n, Buf V, int ldv, void *tmpz, int *splits),
      (k, n, V, ldv, (S *)tmpz, splits))
REAL2(stedc_sort_dz, STEDC_BDIM, (int k, int n, Buf D, void *tmpz, int *splits), (k, n, D, (S *)tmpz, splits))
REAL2(stedc_copy_d, STEDC_BDIM, (int k, int n, Buf D, void *tmpz, void *tg, int *splits),
      (k, n, D, (S *)tmpz, (S *)tg, splits))
REAL2(stedc_values_solve, STEDC_SOLVE_BDIM, (int k, int n, void *tmpz, void *tg, int *splits),
      (k, n, (S *)tmpz, (S *)tg, splits, roc_eps<S>()))
REAL2(stedc_rescale, STEDC_BDIM, (int k, int n, Buf D, void *tmpz, void *tg, int *splits),
      (k, n, D, (S *)tmpz, (S *)tg, splits))
REAL2(stedc_vectors, STEDC_BDIM, (int k, int n, void *tmpz, void *tg, int *splits),
      (k, n, (S *)tmpz, (S *)tg, splits))
REAL2(stedc_update, STEDC_BDIM, (int k, int n, Buf D, Buf V, int ldv, void *tmpz, void *tg, int *splits),
      (k, n, D, V, ldv, (S *)tmpz, (S *)tg, splits))
ELEM4(stedc_sort, STEDC_BDIM, (int n, Buf Din, Buf Dout, Buf Cin, int ldcin, Buf Cout, int ldcout),
      (n, Din, Dout, Cin, ldcin, Cout, ldcout))
ELEM4(stedc_real_to_c, 256, (int n, Buf C, int ldc, void *W), (n, C, ldc, (S *)W))
ELEM4(stedc_real_from, 256, (int n, Buf C, int ldc, void *W), (n, C, ldc, (S *)W))
ELEM1(stedc_part, c, cf, float, 256, (int n, Buf C, int ldc, void *W, int imag, int to_c),
      (n, C, ldc, (S *)W, imag, to_c))
ELEM1(stedc_part, z, cd, double, 256, (int n, Buf C, int ldc, void *W, int imag, int to_c),
      (n, C, ldc, (S *)W, imag, to_c))
ELEM4T(stedc_copy_c, STEDC_BDIM, (int n, Buf In, int ldin, Buf Out, int ldout, int *splits, int reshuffle),
       (n, In, ldin, Out, ldout, splits, reshuffle != 0))
ELEM4T(ident_k, 256, (int n, Buf C, int ldc), (n, C, ldc))
