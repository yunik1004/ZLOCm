// rocSOLVER 3.32's stedcj kernels (rocauxiliary_stedcj.hpp: split, divide, the sub-blocks by Jacobi, the merges
// with the internal product, the sort; lib_device_helpers.hpp's shell_sort and permute_swap), statement for
// statement, with rocSOLVER's launch shapes (src/imp/stedcj.rs launches them in rocsolver_stedcj_template's order).
// The batch is the grid's z dimension (x for split and divide), as in rocSOLVER.
//
// The merge kernels and the sort's helpers are dc_merge.cuh's (stedcx shares them). One change leaves every result
// as rocSOLVER computes it: the solve kernel's shared memory holds its arrays at offsets from the largest sub-block
// rather than from n (the same arrays, in less memory).
//
// Derived from rocSOLVER (https://github.com/ROCm/rocm-libraries, projects/rocsolver), Copyright (c) 2019-2025
// Advanced Micro Devices, Inc., BSD license: redistributions of source code must retain this notice; the software is
// provided "as is", without warranties of any kind.
#include "jacobi_rocsolver.cuh"
#include "dc_merge.cuh"

#pragma nv_diag_suppress 550

#define STEDCJ_BDIM 512
#define MAXSWEEPS 20

// de2tridiag
template <class S> __device__ inline void de2tridiag(const int numt, const int id, const int n, S *D, S *E, S *C,
                                                      const int ldc) {
    for (int k = id; k < n * n; k += numt) {
        int i = k % n;
        int j = k / n;
        S val;
        bool offd = (i == j + 1);
        if (offd || i == j - 1)
            val = offd ? E[j] : E[i];
        else
            val = (i == j) ? D[i] : 0;
        C[i + j * ldc] = val;
    }
}

// stedcj_split: grid (batch), one thread.
template <class S> __device__ void stedcj_split(int n, Buf DD, Buf EE, int *splitsA) {
    int bid = blockIdx.x;
    const S eps = roc::roc_eps<S>();
    S *D = ptr<S>(DD, bid);
    S *E = ptr<S>(EE, bid);
    int *splits = splitsA + (i64)bid * (5 * n + 2);
    int k = 0;
    S tol;
    int bs;
    int nb = 1;
    splits[0] = 0;
    while (k < n) {
        bs = 1;
        for (int j = k; j < n - 1; ++j) {
            tol = eps * sqrt(fabs(D[j])) * sqrt(fabs(D[j + 1]));
            if (fabs(E[j]) < tol) {
                splits[nb] = j + 1;
                nb++;
                break;
            }
            bs++;
        }
        k += bs;
    }
    splits[nb] = n;
    splits[n + 1] = nb;
}

// stedcj_divide_kernel: grid (batch), STEDCJ_BDIM threads.
template <class S> __device__ void stedcj_divide(int n, Buf DD, Buf EE, int *splitsA) {
    int bid = blockIdx.x;
    int sid = threadIdx.x;
    S *D = ptr<S>(DD, bid);
    S *E = ptr<S>(EE, bid);
    int *splits = splitsA + (i64)bid * (5 * n + 2);
    int *nsA = splits + n + 2;
    int *psA = nsA + n;
    int nb = splits[n + 1];
    int bs, p1, p2, blks, levs;
    S p;
    int *ns, *ps;
    for (int kb = sid; kb < nb; kb += STEDCJ_BDIM) {
        p1 = splits[kb];
        p2 = splits[kb + 1];
        bs = p2 - p1;
        ns = nsA + p1;
        ps = psA + p1;
        levs = dc_num_levels(bs);
        blks = 1 << levs;
        ns[0] = bs;
        int t, t2;
        for (int i = 0; i < levs; ++i) {
            for (int j = (1 << i); j > 0; --j) {
                t = ns[j - 1];
                t2 = t / 2;
                ns[j * 2 - 1] = (2 * t2 < t) ? t2 + 1 : t2;
                ns[j * 2 - 2] = t2;
            }
        }
        p2 = p1;
        ps[0] = p2;
        for (int i = 1; i < blks; ++i) {
            p2 += ns[i - 1];
            ps[i] = p2;
            p = E[p2 - 1];
            D[p2] -= p;
            D[p2 - 1] -= p;
        }
    }
}

// stedcj_solve_kernel: grid (maxblks, STEDC_NUM_SPLIT_BLKS, batch), STEDCJ_BDIM threads; dynamic shared memory
// `shoff` ints then `shoff` reals (shoff: an even bound on the sub-blocks' sizes). info is set by each sub-block.
template <class S>
__device__ void stedcj_solve(int n, Buf DD, Buf EE, Buf CC, int ldc, Buf iinfo, S *WA, int *splitsA, int shoff) {
    int bid = blockIdx.z;
    int sid = blockIdx.y;
    int tid = blockIdx.x;
    int tidb = threadIdx.x;
    S eps, ssfmin, ssfmax;
    roc::roc_consts(eps, ssfmin, ssfmax);
    S *C = ptr<S>(CC, bid);
    S *D = ptr<S>(DD, bid);
    S *E = ptr<S>(EE, bid);
    int *splits = splitsA + (i64)bid * (5 * n + 2);
    int *nsA = splits + n + 2;
    int *psA = nsA + n;
    S *W = WA + (i64)bid * (2 + (i64)n * n);
    int *sj2 = reinterpret_cast<int *>(dc_smem);
    S *sj1 = reinterpret_cast<S *>(sj2 + shoff);
    __shared__ int sinfo;
    int nb = splits[n + 1];
    int bs, sbs, p1, p2, blks, levs;
    int *ns, *ps;
    for (int kb = sid; kb < nb; kb += STEDC_NUM_SPLIT_BLKS) {
        p1 = splits[kb];
        p2 = splits[kb + 1];
        bs = p2 - p1;
        ns = nsA + p1;
        ps = psA + p1;
        levs = dc_num_levels(bs);
        blks = 1 << levs;
        if (tid < blks) {
            sbs = ns[tid];
            p2 = ps[tid];
            de2tridiag(STEDCJ_BDIM, tidb, sbs, D + p2, E + p2, C + p2 + p2 * ldc, ldc);
            S *W_Acpy = W;
            S *W_residual = W_Acpy + n * n;
            int *W_n_sweeps = reinterpret_cast<int *>(W_residual + 1);
            int even_n = sbs + sbs % 2;
            int half_n = even_n / 2;
            S *cosines_res = sj1;
            S *sines_diag = cosines_res + half_n;
            int *top = sj2;
            int *bottom = top + half_n;
            int ddx, ddy;
            syevj_get_dims(sbs, STEDCJ_BDIM, &ddx, &ddy);
            int tix = tidb % ddx;
            int tiy = tidb / ddx;
            __syncthreads();
            run_syevj<S, S>(ddx, ddy, tix, tiy, rocblas_esort_none, rocblas_evect_original, rocblas_fill_upper, sbs,
                            C + p2 + p2 * ldc, ldc, 0, eps, W_residual, MAXSWEEPS, W_n_sweeps, D + p2, &sinfo,
                            W_Acpy + p2 + p2 * n, cosines_res, sines_diag, top, bottom);
            __syncthreads();
            if (tidb == 0 && iinfo.p) iptr(iinfo, bid).set(0, sinfo);
        }
    }
}

// stedcj_sort: grid (1, 1, batch), BS1 threads; C may be null (eigenvalues only). map: n ints per problem.
template <class T, class S> __device__ void stedcj_sort(int n, Buf DD, Buf CC, int ldc, int *work) {
    int bid = blockIdx.z;
    int *const map = work + (i64)bid * n;
    T *C = CC.p ? ptr<T>(CC, bid) : nullptr;
    S *D = ptr<S>(DD, bid);
    __syncthreads();
    shell_sort_ascending(n, D, map);
    __syncthreads();
    permute_swap(n, C, ldc, map, n);
    __syncthreads();
}

// ---------------------------------------------------------------------------------------------------------------
// Instantiations: NAME_s / NAME_d over the real type S; NAME_s/d/c/z for an element type T.

#define DCJ_REAL(NAME, ARGS, CALL)                                                                                   \
    extern "C" __global__ void __launch_bounds__(STEDCJ_BDIM) NAME##_s ARGS {                                        \
        typedef float S;                                                                                             \
        NAME<float> CALL;                                                                                            \
    }                                                                                                                \
    extern "C" __global__ void __launch_bounds__(STEDCJ_BDIM) NAME##_d ARGS {                                        \
        typedef double S;                                                                                            \
        NAME<double> CALL;                                                                                           \
    }

#define DCJ_REALN(KNAME, NAME, ARGS, CALL)                                                                          \
    extern "C" __global__ void __launch_bounds__(STEDCJ_BDIM) KNAME##_s ARGS {                                       \
        typedef float S;                                                                                             \
        NAME<float> CALL;                                                                                            \
    }                                                                                                                \
    extern "C" __global__ void __launch_bounds__(STEDCJ_BDIM) KNAME##_d ARGS {                                       \
        typedef double S;                                                                                            \
        NAME<double> CALL;                                                                                           \
    }

DCJ_REAL(stedcj_split, (int n, Buf D, Buf E, int *splits), (n, D, E, splits))
DCJ_REAL(stedcj_divide, (int n, Buf D, Buf E, int *splits), (n, D, E, splits))
DCJ_REAL(stedcj_solve, (int n, Buf D, Buf E, Buf C, int ldc, Buf info, void *W, int *splits, int shoff),
         (n, D, E, C, ldc, info, (S *)W, splits, shoff))
DCJ_REALN(stedcj_prepare, dc_prepare,
          (int k, int n, Buf D, Buf E, Buf C, int ldc, void *tmpz, void *vecs, int *splits),
          (k, n, D, E, C, ldc, (S *)tmpz, (S *)vecs, splits))
DCJ_REALN(stedcj_values, dc_values, (int k, int n, Buf D, Buf E, void *tmpz, void *vecs, int *splits),
          (k, n, D, E, (S *)tmpz, (S *)vecs, splits))
DCJ_REALN(stedcj_vectors, dc_vectors, (int k, int n, Buf C, int ldc, void *tmpz, void *vecs, int *splits),
          (k, n, C, ldc, (S *)tmpz, (S *)vecs, splits))
DCJ_REALN(stedcj_update, dc_update,
          (int k, int n, Buf D, Buf C, int ldc, void *tmpz, void *vecs, int *splits),
          (k, n, D, C, ldc, (S *)tmpz, (S *)vecs, splits))

#define DCJ_SORT(P, TT, SS)                                                                                          \
    extern "C" __global__ void __launch_bounds__(BS1) stedcj_sort_##P(int n, Buf D, Buf C, int ldc, int *work) {     \
        stedcj_sort<TT, SS>(n, D, C, ldc, work);                                                                     \
    }
DCJ_SORT(s, float, float)
DCJ_SORT(d, double, double)
DCJ_SORT(c, cf, float)
DCJ_SORT(z, cd, double)
