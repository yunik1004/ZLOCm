// rocSOLVER 3.32's stedcx kernels (rocauxiliary_stedcx.hpp: case1, split (rocauxiliary_stebz.hpp's
// run_stebz_splitting with its iamax, sturm_count and increasing_order), divide, solve (run_steqr on each
// sub-block), the merges of dc_merge.cuh, synthesis, sort), statement for statement, with rocSOLVER's launch shapes
// (src/imp/stedcx.rs launches them in rocsolver_stedcx_template's order), plus local_gemm's copies of the real and
// imaginary parts of a complex C. The batch is the grid's z dimension (y for split and synthesis, x for case1 and
// divide), as in rocSOLVER.
//
// Work layout per problem (rocSOLVER's): splits 5 n + 2 integers (split: the split blocks' starts [0, IS..., n] and
// their count at n + 1, then ninter (2 n) and tmpIS; divide and merges: ns, ps, idd, pers after the starts;
// synthesis: ninter and idd), work 4 n + 2 reals (bounds (2), pivmin, Esqr (n - 1), Dcpy (n), inter (2 n)), the
// steqr work 2 n reals, tempvect n^2 reals (the tridiagonal's eigenvectors), tmpz 2 n reals and tempgemm 2 n^2 reals
// (as dc_merge.cuh's).
//
// Derived from rocSOLVER (https://github.com/ROCm/rocm-libraries, projects/rocsolver), Copyright (c) 2019-2025
// Advanced Micro Devices, Inc., BSD license: redistributions of source code must retain this notice; the software is
// provided "as is", without warranties of any kind.
#include "dc_merge.cuh"

#pragma nv_diag_suppress 550

#define STEDCX_BDIM 512
#define STEBZ_SPLIT_THDS 256
#define BS1 256

// The ssfmin rocsolver_stedcx_template passes to the split kernel: sqrt(safemin) / eps^2.
template <class S> __device__ __forceinline__ S roc_ssfmin() {
    S eps, ssfmin, ssfmax;
    roc::roc_consts(eps, ssfmin, ssfmax);
    return ssfmin;
}

// stedcx_case1_kernel: grid (batch), one thread.
template <class S> __device__ void stedcx_case1(int range, S vlow, S vup, Buf DA, Buf nev, Buf WA) {
    int bid = blockIdx.x;
    S *D = ptr<S>(DA, bid);
    S *W = ptr<S>(WA, bid);
    S d = D[0];
    if (range == 1 && (d <= vlow || d > vup)) {
        iptr(nev, bid).set(0, 0);
    } else {
        iptr(nev, bid).set(0, 1);
        W[0] = d;
    }
}

// increasing_order (rocauxiliary_stebz.hpp).
template <class T> __device__ void increasing_order(const int nn, T *X, int *Y) {
    int s1, s2, bv;
    T v, vv;
    for (int i = 1; i < nn; i++) {
        s1 = i - 1;
        s2 = s1;
        v = X[s1];
        for (int j = i; j < nn; j++) {
            vv = X[j];
            if (vv < v) {
                s2 = j;
                v = vv;
            }
        }
        if (s2 != s1) {
            X[s2] = X[s1];
            X[s1] = v;
            if (Y) {
                bv = Y[s2];
                Y[s2] = Y[s1];
                Y[s1] = bv;
            }
        }
    }
}

// sturm_count (rocauxiliary_stebz.hpp): the eigenvalues in (-inf, c].
template <class T> __device__ int sturm_count(const int n, T *D, T *E, T pmin, T c) {
    int ev;
    T t;
    ev = 0;
    t = D[0] - c;
    if (t <= pmin) {
        ev++;
        t = fmin(t, -pmin);
    }
    for (int i = 1; i < n; ++i) {
        t = D[i] - c - E[i - 1] / t;
        if (t <= pmin) {
            ev++;
            t = fmin(t, -pmin);
        }
    }
    return ev;
}

// iamax<MAX_THDS> (lapack_device_functions.hpp, the form with indices) on real data: sval[0] gets the largest
// |A[i]| and sidx[0] its first 1-based index (each thread starts from its first element, a NaN included). The tree
// is rocSOLVER's; its last steps, which run in one wavefront on AMD's GPUs, each end with a barrier here.
template <int MAX_THDS, class S>
__device__ void iamax(const int tid, const int n, S *A, const int incA, S *sval, int *sidx) {
    S val1, val2;
    int idx1, idx2;
    val1 = 0;
    idx1 = INT_MAX;
    for (int i = tid; i < n; i += MAX_THDS) {
        val2 = fabs(A[i * incA]);
        idx2 = i + 1;
        if (val1 < val2 || idx1 == INT_MAX) {
            val1 = val2;
            idx1 = idx2;
        }
    }
    sval[tid] = val1;
    sidx[tid] = idx1;
    __syncthreads();
    if (n <= 1) return;
    for (int i = MAX_THDS / 2; i > 0; i /= 2) {
        if (tid < i) {
            val2 = sval[tid + i];
            idx2 = sidx[tid + i];
            if ((val1 < val2) || (val1 == val2 && idx1 > idx2)) {
                sval[tid] = val1 = val2;
                sidx[tid] = idx1 = idx2;
            }
        }
        __syncthreads();
    }
}

// run_stebz_splitting<DIM> (rocauxiliary_stebz.hpp) with compact = true: IS = [0, split starts..., n] and the
// number of split blocks at IS[n + 1].
template <int DIM, class T>
__device__ void run_stebz_splitting(const int tid, const int range, const int n, const T vlow, const T vup,
                                    const int ilow, const int iup, T *D, T *E, T *W, int *IS, int *tmpIS, T *pivmin,
                                    T *Esqr, T *bounds, T *inter, int *ninter, T *sval, int *sidx, T eps, T sfmin) {
    const bool compact = true;
    int nn = (n - 1) / DIM;
    if (tid < n - 1 - nn * DIM) nn++;
    sidx[tid] = nn;
    __syncthreads();
    int offset = 0;
    for (int i = 0; i < tid; ++i) offset += sidx[i];
    T tmp, tmp2, vl, vu;
    int j, nu, nl;
    int tmpns = 0;
    tmpIS += offset;
    for (int i = 0; i < nn; ++i) {
        j = i + offset;
        tmp = E[j];
        tmp2 = tmp * tmp;
        if (fabs(D[j] * D[j + 1]) * eps * eps + sfmin > tmp2) {
            tmpIS[tmpns] = j;
            tmpns++;
            Esqr[j] = 0;
            W[j] = 0;
        } else {
            Esqr[j] = tmp2;
            W[j] = tmp;
        }
    }
    // (rocSOLVER rewrites sidx here without a barrier after the offsets' reads; this one keeps them ordered)
    __syncthreads();
    sidx[tid] = tmpns;
    __syncthreads();
    offset = compact ? 1 : 0;
    for (int i = 0; i < tid; ++i) offset += sidx[i];
    for (int i = 0; i < tmpns; ++i) IS[i + offset] = tmpIS[i] + 1;
    if (tid == DIM - 1) {
        offset += tmpns;
        IS[offset] = n;
        IS[0] = 0;
        IS[n + 1] = offset;
    }
    __syncthreads();
    iamax<DIM>(tid, n - 1, Esqr, 1, sval, sidx);
    __syncthreads();
    T pmin = fmax(sval[0] * sfmin, sfmin);
    vl = vlow;
    vu = vup;
    if (range == 2) {
        if (tid == 0) {
            tmp = D[0];
            tmp2 = fabs(W[0]);
            vl = tmp - tmp2;
            vu = tmp + tmp2;
            nl = sturm_count(n, D, Esqr, pmin, vl);
            nu = sturm_count(n, D, Esqr, pmin, vu);
            inter[0] = vl;
            ninter[0] = nl;
            inter[1] = vu;
            ninter[1] = nu;
        }
        for (int i = tid + 1; i < n - 1; i += DIM) {
            tmp = D[i];
            tmp2 = fabs(W[i]) + fabs(W[i - 1]);
            vl = tmp - tmp2;
            vu = tmp + tmp2;
            nl = sturm_count(n, D, Esqr, pmin, vl);
            nu = sturm_count(n, D, Esqr, pmin, vu);
            inter[2 * i] = vl;
            ninter[2 * i] = nl;
            inter[2 * i + 1] = vu;
            ninter[2 * i + 1] = nu;
        }
        if (tid == DIM - 1) {
            tmp = D[n - 1];
            tmp2 = fabs(W[n - 2]);
            vl = tmp - tmp2;
            vu = tmp + tmp2;
            nl = sturm_count(n, D, Esqr, pmin, vl);
            nu = sturm_count(n, D, Esqr, pmin, vu);
            inter[2 * n - 2] = vl;
            ninter[2 * n - 2] = nl;
            inter[2 * n - 1] = vu;
            ninter[2 * n - 1] = nu;
        }
        __syncthreads();
        if (tid == 0) {
            increasing_order(2 * n, inter, ninter);
            vl = inter[0];
            vu = inter[2 * n - 1];
            tmp = fmax(fabs(vl), fabs(vu));
            inter[0] = vl - tmp * eps * n - pmin;
            inter[2 * n - 1] = vu + tmp * eps * n + pmin;
            j = 0;
            for (int i = 1; i < 2 * n; ++i) {
                if (ninter[i] < ilow)
                    j++;
                else
                    break;
            }
            vl = inter[j];
            j = 0;
            for (int i = 1; i < 2 * n; ++i) {
                j++;
                if (ninter[i] >= iup) break;
            }
            vu = inter[j];
        }
    }
    if (tid == 0) {
        *pivmin = pmin;
        if (range == 0) {
            bounds[0] = 0;
            bounds[1] = 0;
        } else {
            bounds[0] = vl;
            bounds[1] = vu;
        }
    }
}

// stedcx_split_kernel: grid (1, batch), STEBZ_SPLIT_THDS threads. W serves as the split off-diagonal's copy.
template <class S>
__device__ void stedcx_split(int range, int n, S vl, S vu, int il, int iu, Buf DD, Buf EE, Buf WW, int *splitsA,
                             S *workA, S eps, S ssfmin) {
    const int tid = threadIdx.x;
    const int bid = blockIdx.y;
    const int bdim = blockDim.x;
    S *D = ptr<S>(DD, bid);
    S *E = ptr<S>(EE, bid);
    int *splits = splitsA + (i64)bid * (5 * n + 2);
    int *ninter = splits + n + 2;
    int *tmpIS = ninter + 2 * n;
    S *W = ptr<S>(WW, bid);
    S *bounds = workA + (i64)bid * (4 * n + 2);
    S *pivmin = bounds + 2;
    S *Esqr = pivmin + 1;
    S *Dcpy = Esqr + n - 1;
    S *inter = Dcpy + n;
    if (range == 2) {
        for (int i = tid; i < n; i += bdim) Dcpy[i] = D[i];
    }
    __shared__ S sval[STEBZ_SPLIT_THDS];
    __shared__ int sidx[STEBZ_SPLIT_THDS];
    run_stebz_splitting<STEBZ_SPLIT_THDS>(tid, range, n, vl, vu, il, iu, D, E, W, splits, tmpIS, pivmin, Esqr,
                                          bounds, inter, ninter, sval, sidx, eps, ssfmin);
}

// stedcx_divide_kernel: grid (batch), STEDCX_BDIM threads.
template <class S> __device__ void stedcx_divide(int n, Buf DD, Buf EE, int *splitsA) {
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
    for (int kb = sid; kb < nb; kb += STEDCX_BDIM) {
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

// stedcx_solve_kernel: grid (maxblks, STEDC_NUM_SPLIT_BLKS, batch), one thread: unordered steqr on each sub-block
// of C (tempvect); the steqr infos are added to info.
template <class S>
__device__ void stedcx_solve(int n, Buf DD, Buf EE, S *CC, int ldc, Buf iinfo, S *WA, int *splitsA) {
    int bid = blockIdx.z;
    int sid = blockIdx.y;
    int tid = blockIdx.x;
    int tidb = threadIdx.x;
    int tidb_inc = blockDim.x;
    S eps, ssfmin, ssfmax;
    roc::roc_consts(eps, ssfmin, ssfmax);
    S *C = CC + (i64)bid * n * n;
    S *D = ptr<S>(DD, bid);
    S *E = ptr<S>(EE, bid);
    int *splits = splitsA + (i64)bid * (5 * n + 2);
    int *nsA = splits + n + 2;
    int *psA = nsA + n;
    S *W = WA + (i64)bid * (2 * n);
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
            if (tidb == 0) sinfo = 0;
            __syncthreads();
            roc::run_steqr<S, S>(tidb, tidb_inc, sbs, D + p2, E + p2, C + p2 + p2 * ldc, ldc, &sinfo, W + p2 * 2,
                                 30 * bs, eps, ssfmin, ssfmax, false);
            __syncthreads();
            if (tidb == 0 && sinfo != 0) {
                Ints x = iptr(iinfo, bid);
                if (x.wide)
                    atomicAdd((unsigned long long *)x.p, (unsigned long long)(long long)sinfo);
                else
                    atomicAdd((int *)x.p, sinfo);
            }
        }
    }
}

// stedcx_synthesis_kernel: grid (1, batch), STEDCX_BDIM threads. The eigenvalues in range into W (nev of them),
// their vectors moved to V's first columns.
template <class S>
__device__ void stedcx_synthesis(int range, int n, int il, int iu, Buf DD, Buf nevA, Buf WW, S *VV, int ldv,
                                 int *splitsA, S *workA) {
    const int tid = threadIdx.x;
    const int bid = blockIdx.y;
    const int bdim = blockDim.x;
    S *D = ptr<S>(DD, bid);
    S *W = ptr<S>(WW, bid);
    S *V = VV + (i64)bid * n * n;
    Ints nev = iptr(nevA, bid);
    int *splits = splitsA + (i64)bid * (5 * n + 2);
    int *ninter = splits + n + 2;
    int *idd = ninter + 2 * n;
    S *bounds = workA + (i64)bid * (4 * n + 2);
    S *pmin = bounds + 2;
    S *Esqr = pmin + 1;
    S *Dcpy = Esqr + n - 1;
    S *inter = Dcpy + n;
    S tmp, tmp2;
    int nn = 0, nnt = 0, ntmp = 0;
    bool index = (range == 2);
    bool all = (range == 0);
    S low, up;
    if (all) {
        if (tid == 0) nev.set(0, n);
        for (int k = tid; k < n; k += bdim) W[k] = D[k];
        return;
    }
    if (tid == 0) {
        low = bounds[0];
        up = bounds[1];
        if (!index) {
            for (int k = 0; k < n; ++k) {
                tmp = D[k];
                idd[k] = 0;
                if (tmp >= low && tmp <= up) {
                    idd[k] = 1;
                    W[nn] = tmp;
                    nn++;
                }
            }
        } else {
            for (int k = 0; k < n; ++k) {
                tmp = D[k];
                idd[k] = 0;
                if (tmp >= low && tmp <= up) {
                    idd[k] = 1;
                    inter[nnt] = tmp;
                    inter[nnt + n] = tmp;
                    ninter[nnt] = k;
                    nnt++;
                }
            }
            increasing_order(nnt, inter + n, (int *)nullptr);
            for (int i = 0; i < nnt; ++i) {
                tmp = inter[i];
                for (int j = 0; j < nnt; ++j) {
                    tmp2 = inter[n + j];
                    if (tmp == tmp2) {
                        tmp2 = (j == nnt - 1) ? (up - tmp2) / 2 : (inter[n + j + 1] - tmp2) / 2;
                        tmp2 += tmp;
                        ntmp = sturm_count(n, Dcpy, Esqr, *pmin, tmp2);
                        if (ntmp >= il && ntmp <= iu) {
                            W[nn] = tmp;
                            nn++;
                        } else
                            idd[ninter[i]] = 0;
                        break;
                    }
                }
            }
        }
        nev.set(0, nn);
    }
    __syncthreads();
    nn = 0;
    for (int j = 0; j < n; ++j) {
        if (idd[j] == 1) {
            if (j != nn) {
                for (int i = tid; i < n; i += bdim) V[i + nn * ldv] = V[i + j * ldv];
            }
            nn++;
        }
        __syncthreads();
    }
}

// stedcx_sort: grid (1, 1, batch), BS1 threads: the nev eigenvalues ascending (shell sort), C's columns alike.
// map: n ints per problem.
template <class T, class S> __device__ void stedcx_sort(int n, Buf DD, Buf CC, int ldc, int *work, Buf nevA) {
    int bid = blockIdx.z;
    int *const map = work + (i64)bid * n;
    T *C = ptr<T>(CC, bid);
    S *D = ptr<S>(DD, bid);
    int nn = (int)iptr(nevA, bid).get(0);
    __syncthreads();
    shell_sort_ascending(nn, D, map);
    __syncthreads();
    permute_swap(n, C, ldc, map, nn);
    __syncthreads();
}

// ---------------------------------------------------------------------------------------------------------------
// Instantiations: NAME_s / NAME_d over the real type S; NAME_s/d/c/z for an element type T.

#define REAL2(NAME, BOUNDS, ARGS, CALL)                                                                              \
    extern "C" __global__ void __launch_bounds__(BOUNDS) NAME##_s ARGS {                                             \
        typedef float S;                                                                                             \
        NAME<float> CALL;                                                                                            \
    }                                                                                                                \
    extern "C" __global__ void __launch_bounds__(BOUNDS) NAME##_d ARGS {                                             \
        typedef double S;                                                                                            \
        NAME<double> CALL;                                                                                           \
    }
#define REAL2N(KNAME, NAME, BOUNDS, ARGS, CALL)                                                                     \
    extern "C" __global__ void __launch_bounds__(BOUNDS) KNAME##_s ARGS {                                            \
        typedef float S;                                                                                             \
        NAME<float> CALL;                                                                                            \
    }                                                                                                                \
    extern "C" __global__ void __launch_bounds__(BOUNDS) KNAME##_d ARGS {                                            \
        typedef double S;                                                                                            \
        NAME<double> CALL;                                                                                           \
    }
#define CPLX2(NAME, BOUNDS, ARGS, CALL)                                                                              \
    extern "C" __global__ void __launch_bounds__(BOUNDS) NAME##_c ARGS {                                             \
        typedef float S;                                                                                             \
        NAME<cf, float> CALL;                                                                                        \
    }                                                                                                                \
    extern "C" __global__ void __launch_bounds__(BOUNDS) NAME##_z ARGS {                                             \
        typedef double S;                                                                                            \
        NAME<cd, double> CALL;                                                                                       \
    }
#define ELEM4(NAME, BOUNDS, ARGS, CALL)                                                                              \
    REAL2_T(NAME, BOUNDS, ARGS, CALL)                                                                                \
    CPLX2(NAME, BOUNDS, ARGS, CALL)
#define REAL2_T(NAME, BOUNDS, ARGS, CALL)                                                                            \
    extern "C" __global__ void __launch_bounds__(BOUNDS) NAME##_s ARGS {                                             \
        typedef float S;                                                                                             \
        NAME<float, float> CALL;                                                                                     \
    }                                                                                                                \
    extern "C" __global__ void __launch_bounds__(BOUNDS) NAME##_d ARGS {                                             \
        typedef double S;                                                                                            \
        NAME<double, double> CALL;                                                                                   \
    }

// case1 and split take (vl, vu) of the real type
#define CASE1_SPLIT(P, S)                                                                                            \
    extern "C" __global__ void __launch_bounds__(1) stedcx_case1_##P(int range, S vl, S vu, Buf D, Buf nev, Buf W) { \
        stedcx_case1<S>(range, vl, vu, D, nev, W);                                                                   \
    }                                                                                                                \
    extern "C" __global__ void __launch_bounds__(STEBZ_SPLIT_THDS)                                                   \
        stedcx_split_##P(int range, int n, S vl, S vu, int il, int iu, Buf D, Buf E, Buf W, int *splits, void *work) { \
        stedcx_split<S>(range, n, vl, vu, il, iu, D, E, W, splits, (S *)work, roc::roc_eps<S>(), roc_ssfmin<S>());  \
    }
CASE1_SPLIT(s, float)
CASE1_SPLIT(d, double)
REAL2(stedcx_divide, STEDCX_BDIM, (int n, Buf D, Buf E, int *splits), (n, D, E, splits))
REAL2(stedcx_solve, STEDCX_BDIM, (int n, Buf D, Buf E, void *C, int ldc, Buf info, void *W, int *splits),
      (n, D, E, (S *)C, ldc, info, (S *)W, splits))
REAL2(stedcx_synthesis, STEDCX_BDIM,
      (int range, int n, int il, int iu, Buf D, Buf nev, Buf W, void *V, int ldv, int *splits, void *work),
      (range, n, il, iu, D, nev, W, (S *)V, ldv, splits, (S *)work))
REAL2N(stedcx_prepare, dc_prepare, STEDCX_BDIM,
       (int k, int n, Buf D, Buf E, Buf C, int ldc, void *tmpz, void *vecs, int *splits),
       (k, n, D, E, C, ldc, (S *)tmpz, (S *)vecs, splits))
REAL2N(stedcx_values, dc_values, STEDCX_BDIM, (int k, int n, Buf D, Buf E, void *tmpz, void *vecs, int *splits),
       (k, n, D, E, (S *)tmpz, (S *)vecs, splits))
REAL2N(stedcx_vectors, dc_vectors, STEDCX_BDIM, (int k, int n, Buf C, int ldc, void *tmpz, void *vecs, int *splits),
       (k, n, C, ldc, (S *)tmpz, (S *)vecs, splits))
REAL2N(stedcx_update, dc_update, STEDCX_BDIM,
       (int k, int n, Buf D, Buf C, int ldc, void *tmpz, void *vecs, int *splits),
       (k, n, D, C, ldc, (S *)tmpz, (S *)vecs, splits))
ELEM4(stedcx_sort, BS1, (int n, Buf D, Buf C, int ldc, int *work, Buf nev), (n, D, C, ldc, work, nev))
