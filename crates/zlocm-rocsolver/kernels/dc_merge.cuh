// rocSOLVER 3.32's merge phase of stedcj and stedcx (rocauxiliary_stedcj.hpp and rocauxiliary_stedcx.hpp hold the
// same mergePrepare, mergeValues, mergeVectors<false> and mergeUpdate kernels and the same num_levels table), and
// lib_device_helpers.hpp's shell_sort (ascending) and permute_swap of their sorts, statement for statement.
//
// One change leaves every result as rocSOLVER computes it: mergePrepare's deflation of repeated values ends each
// step of a round with a barrier all threads reach (rocSOLVER's barrier sits in a loop only the threads with a pair
// enter; the pairs of a round are disjoint, so only the barrier between rounds orders anything).
//
// Work layout per problem (rocSOLVER's): splits 5 n + 2 integers (the split blocks' starts and their count at
// n + 1, then the sub-blocks' sizes ns, starts ps, the deflation mask idd and the permutations pers, n each), tmpz
// 2 n reals (z, evs), vecs 2 n^2 reals (vecs, temps).
//
// Derived from rocSOLVER (https://github.com/ROCm/rocm-libraries, projects/rocsolver), Copyright (c) 2019-2025
// Advanced Micro Devices, Inc., BSD license: redistributions of source code must retain this notice; the software is
// provided "as is", without warranties of any kind.
#pragma once
#include "secular.cuh"

#define STEDC_NUM_SPLIT_BLKS 8

// stedcj_num_levels and stedcx_num_levels: the levels of division of a split block of n rows (2^levels
// sub-blocks).
__host__ __device__ inline int dc_num_levels(const int n) {
    int levels = 0;
    if (n <= 2) return levels;
    if (n <= 4) {
        levels = 1;
    } else if (n <= 32) {
        levels = 2;
    } else if (n <= 232) {
        levels = 4;
    } else {
        if (n <= 1946) {
            if (n <= 1692) {
                if (n <= 295) {
                    levels = 5;
                } else {
                    levels = 7;
                }
            } else {
                levels = 7;
            }
        } else {
            levels = 8;
        }
    }
    return levels;
}

template <class U> __device__ __forceinline__ void dc_swap(U &a, U &b) {
    U t = a;
    a = b;
    b = t;
}

extern __shared__ double dc_smem[];

#define DECL_MERGE                                                                                                   \
    int *splits = splitsA + (i64)bid * (5 * n + 2);                                                                  \
    int *nsA = splits + n + 2;                                                                                       \
    int *psA = nsA + n;                                                                                              \
    int *idd = psA + n;                                                                                              \
    int *pers = idd + n;                                                                                             \
    S *z = tmpzA + (i64)bid * (2 * n);                                                                               \
    S *evs = z + n;                                                                                                  \
    S *vecs = vecsA + (i64)bid * 2 * ((i64)n * n);                                                                   \
    S *temps = vecs + ((i64)n * n);                                                                                 \
    (void)idd, (void)pers, (void)z, (void)evs, (void)temps;

// mergePrepare_kernel: grid (2^(maxlevs - 1 - k), STEDC_NUM_SPLIT_BLKS, batch), BDIM threads,
// 2 BDIM reals of shared memory.
template <class S>
__device__ void dc_prepare(int k, int n, Buf DD, Buf EE, Buf CC, int ldc, S *tmpzA, S *vecsA, int *splitsA) {
    int bid = blockIdx.z;
    int sid = blockIdx.y;
    int mid = blockIdx.x;
    int tidb = threadIdx.x;
    int tid, tx;
    const S eps = roc::roc_eps<S>();
    S *C = ptr<S>(CC, bid);
    S *D = ptr<S>(DD, bid);
    S *E = ptr<S>(EE, bid);
    DECL_MERGE
    S *inrmsd = reinterpret_cast<S *>(dc_smem);
    S *inrmsz = inrmsd + blockDim.x;
    int nb = splits[n + 1];
    int bs, p1, p2, blks, tn, levs;
    S p;
    int *ns, *ps;
    for (int kb = sid; kb < nb; kb += STEDC_NUM_SPLIT_BLKS) {
        __syncthreads();
        p1 = splits[kb];
        p2 = splits[kb + 1];
        bs = p2 - p1;
        ns = nsA + p1;
        ps = psA + p1;
        levs = dc_num_levels(bs);
        blks = levs - 1 - k;
        tn = (blks < 0) ? 0 : 1 << blks;
        if (mid < tn) {
            int iam, sz, bdm, dim, dim2;
            S *ptz;
            int bd = 1 << k;
            bdm = bd << 1;
            dim = blockDim.x / 2;
            iam = tidb / dim;
            tx = tidb % dim;
            tid = mid * bdm + iam * bd;
            p2 = ps[tid];
            // 3a. rank-1 modification components
            sz = ns[tid];
            for (int j = 1; j < bd; ++j) sz += ns[tid + j];
            ptz = (iam == 0) ? C + p2 - 1 + sz : C + p2;
            p = (iam == 0) ? 2 * E[p2 - 1 + sz] : 2 * E[p2 - 1];
            for (int j = tx; j < sz; j += dim) z[p2 + j] = ptz[(p2 + j) * ldc] / sqrt(2.0);
            // 3b. deflation tolerance
            S valf, valg, maxd, maxz;
            maxd = 0;
            maxz = 0;
            for (int i = tx; i < sz; i += dim) {
                valf = fabs(D[p2 + i]);
                valg = fabs(z[p2 + i]);
                maxd = valf > maxd ? valf : maxd;
                maxz = valg > maxz ? valg : maxz;
            }
            inrmsd[tidb] = maxd;
            inrmsz[tidb] = maxz;
            __syncthreads();
            dim2 = dim;
            while (dim2 > 0) {
                if (tidb < dim2) {
                    valf = inrmsd[tidb + dim2];
                    valg = inrmsz[tidb + dim2];
                    maxd = valf > maxd ? valf : maxd;
                    maxz = valg > maxz ? valg : maxz;
                    inrmsd[tidb] = maxd;
                    inrmsz[tidb] = maxz;
                }
                dim2 /= 2;
                __syncthreads();
            }
            maxd = inrmsd[0];
            maxz = inrmsz[0];
            maxd = maxz > maxd ? maxz : maxd;
            S tol = 8 * eps * maxd;
            // 3c. deflation
            int in = tid - iam * bd;
            sz = ns[in];
            for (int i = 1; i < bdm; ++i) sz += ns[in + i];
            in = ps[in];
            S f, g, c, s, rr;
            for (int i = tidb; i < sz; i += blockDim.x) {
                tx = in + i;
                g = z[tx];
                if (fabs(p * g) <= tol)
                    idd[tx] = 0;
                else
                    idd[tx] = 1;
            }
            __syncthreads();
            int sz_even, sz_half, base, top, com;
            sz_even = (sz % 2 == 1) ? sz + 1 : sz;
            sz_half = sz_even / 2;
            for (int r = 0; r < sz_even - 1; ++r) {
                for (int i0 = 0; i0 < sz_half; i0 += blockDim.x) {
                    int i = i0 + tidb;
                    if (i < sz_half) {
                        com = 2 * (i - r);
                        base = (i == 0)                 ? 0
                               : (r < i)                ? com
                               : (r > i - 1 + sz_half) ? 2 * (sz_even - 1) + com
                                                        : 1 - com;
                        com = 2 * (i + r);
                        top = (r < sz_half - i)         ? 1 + com
                              : (r > sz_even - 2 - i) ? 3 - 2 * sz_even + com
                                                        : 2 * (sz_even - 1) - com;
                        if (base > top) {
                            com = base;
                            base = top;
                            top = com;
                        }
                        base += in;
                        top += in;
                        if (idd[base] == 1 && idd[top] == 1 && top < sz + in) {
                            if (fabs(D[base] - D[top]) <= tol) {
                                idd[top] = 0;
                                g = z[top];
                                f = z[base];
                                roc::lartg(f, g, c, s, rr);
                                z[base] = rr;
                                z[top] = 0;
                                for (int ii = 0; ii < n; ++ii) {
                                    valf = C[ii + base * ldc];
                                    valg = C[ii + top * ldc];
                                    C[ii + base * ldc] = valf * c - valg * s;
                                    C[ii + top * ldc] = valf * s + valg * c;
                                }
                            }
                        }
                    }
                    __syncthreads();
                }
            }
            // 3d.1. the secular equation's poles and components
            S *tmpd = temps + in * n;
            S *diag = D + in;
            int *mask = idd + in;
            S *zz = z + in;
            int *per = pers + in;
            int dd = 0;
            for (int i = 0; i < sz; ++i) {
                if (mask[i] == 1) {
                    if (tidb == 0) {
                        per[dd] = i;
                        tmpd[dd] = p < 0 ? -diag[i] : diag[i];
                        if (dd != i) zz[dd] = zz[i];
                    }
                    dd++;
                }
            }
        }
    }
}

// mergeValues_kernel: grid (2^(maxlevs - 1 - k), STEDC_NUM_SPLIT_BLKS, batch), BDIM threads. The
// solvers' info is ignored, as rocSOLVER ignores it.
template <class S> __device__ void dc_values(int k, int n, Buf DD, Buf EE, S *tmpzA, S *vecsA, int *splitsA) {
    int bid = blockIdx.z;
    int sid = blockIdx.y;
    int mid = blockIdx.x;
    int tidb = threadIdx.x;
    int tid;
    S eps, ssfmin, ssfmax;
    roc::roc_consts(eps, ssfmin, ssfmax);
    S *D = ptr<S>(DD, bid);
    S *E = ptr<S>(EE, bid);
    DECL_MERGE
    int nb = splits[n + 1];
    int bs, p1, p2, blks, tn, levs;
    S p;
    int *ns, *ps;
    for (int kb = sid; kb < nb; kb += STEDC_NUM_SPLIT_BLKS) {
        __syncthreads();
        p1 = splits[kb];
        p2 = splits[kb + 1];
        bs = p2 - p1;
        ns = nsA + p1;
        ps = psA + p1;
        levs = dc_num_levels(bs);
        blks = levs - 1 - k;
        tn = (blks < 0) ? 0 : 1 << blks;
        blks = 1 << levs;
        if (mid < tn) {
            int iam, sz, bdm, dim;
            S valf, valg;
            int bd = 1 << k;
            bdm = bd << 1;
            dim = blockDim.x / 2;
            iam = tidb / dim;
            tid = mid * bdm + iam * bd;
            p2 = ps[tid];
            sz = ns[tid];
            for (int j = 1; j < bd; ++j) sz += ns[tid + j];
            p = (iam == 0) ? 2 * E[p2 - 1 + sz] : 2 * E[p2 - 1];
            int in = tid - iam * bd;
            sz = ns[in];
            for (int i = 1; i < bdm; ++i) sz += ns[in + i];
            in = ps[in];
            iam = tidb;
            bdm = blockDim.x;
            S *tmpd = temps + in * n;
            S *ev = evs + in;
            S *diag = D + in;
            int *mask = idd + in;
            S *zz = z + in;
            int *per = pers + in;
            int dd = 0;
            for (int i = 0; i < sz; ++i) {
                if (mask[i] == 1) dd++;
            }
            for (int i = 0; i < dd; i++) {
                for (int j = 2 * iam + i % 2; j < dd - 1; j += 2 * bdm) {
                    if (tmpd[j] > tmpd[j + 1]) {
                        dc_swap(tmpd[j], tmpd[j + 1]);
                        dc_swap(zz[j], zz[j + 1]);
                        dc_swap(per[j], per[j + 1]);
                    }
                }
                __syncthreads();
            }
            for (int i = iam; i < dd; i += bdm) {
                for (int j = i + n; j < i + sz * n; j += n) tmpd[j] = tmpd[i];
            }
            for (int i = iam; i < sz; i += bdm) ev[i] = diag[i];
            __syncthreads();
            // 3e. the secular equations' roots
            for (int j = iam; j < sz; j += bdm) {
                if (mask[j] == 1) {
                    valf = p < 0 ? -ev[j] : ev[j];
                    int count = dd, cc = 0;
                    while (count > 0) {
                        int step = count / 2;
                        int it = cc + step;
                        if (tmpd[it + j * n] < valf) {
                            cc = ++it;
                            count -= step + 1;
                        } else
                            count = step;
                    }
                    if (cc == dd - 1)
                        roc::seq_solve_ext(dd, tmpd + j * n, zz, (p < 0 ? -p : p), ev + j, eps);
                    else
                        roc::seq_solve(dd, tmpd + j * n, zz, (p < 0 ? -p : p), cc, ev + j, eps);
                    if (p < 0) ev[j] *= -1;
                }
            }
            __syncthreads();
            // re-scale z
            for (int i = iam; i < dd; i += bdm) {
                valf = 1;
                for (int j = 0; j < sz; ++j) {
                    if (mask[j] == 1) {
                        valg = tmpd[i + j * n];
                        valf *= (per[i] == j) ? valg : valg / (diag[per[i]] - diag[j]);
                    }
                }
                valf = sqrt(fabs(valf));
                zz[i] = zz[i] < 0 ? -valf : valf;
            }
        }
    }
}

// mergeVectors_kernel<false>: grid (ceil(n / maxblks) maxblks, STEDC_NUM_SPLIT_BLKS, batch), BDIM
// threads, BDIM reals of shared memory; the vectors multiplied by C row by row (the internal product).
template <class S>
__device__ void dc_vectors(int k, int n, Buf CC, int ldc, S *tmpzA, S *vecsA, int *splitsA) {
    int bid = blockIdx.z;
    int sid = blockIdx.y;
    int mid = blockIdx.x;
    int tidb = threadIdx.x;
    int dim = blockDim.x;
    int tid, vidb;
    S *C = ptr<S>(CC, bid);
    DECL_MERGE
    S *inrms = reinterpret_cast<S *>(dc_smem);
    int nb = splits[n + 1];
    int bs, p1, p2, blks, levs, tn;
    int *ns, *ps;
    for (int kb = sid; kb < nb; kb += STEDC_NUM_SPLIT_BLKS) {
        __syncthreads();
        p1 = splits[kb];
        p2 = splits[kb + 1];
        bs = p2 - p1;
        ns = nsA + p1;
        ps = psA + p1;
        levs = dc_num_levels(bs);
        blks = 1 << levs;
        tn = (bs - 1) / blks + 1;
        if (mid < tn * blks && k < levs) {
            int iam, sz, bdm;
            S valf;
            int bd = 1 << k;
            bdm = bd << 1;
            tid = mid / tn;
            p2 = ps[tid];
            vidb = mid % tn;
            iam = tid % bdm;
            int in = ps[tid - iam];
            sz = ns[tid];
            for (int i = iam; i > 0; --i) sz += ns[tid - i];
            for (int i = bdm - 1 - iam; i > 0; --i) sz += ns[tid + i];
            int tsz = 1 << (levs - 1 - k);
            tsz = (bs - 1) / tsz + 1;
            int *per = pers + in;
            S *zz = z + in;
            int *mask = idd + in;
            int dd = 0;
            for (int i = 0; i < sz; ++i) {
                if (mask[i] == 1) dd++;
            }
            __syncthreads();
            // 3f. vectors of the non-deflated values
            S temp, nrm;
            int j = vidb;
            bool go = (j < ns[tid]);
            S *putvec = temps;
            if (go) {
                if (idd[p2 + j] == 1) {
                    nrm = 0;
                    for (int i = tidb; i < dd; i += dim) {
                        valf = zz[i] / temps[i + (p2 + j) * n];
                        nrm += valf * valf;
                        putvec[i + (p2 + j) * n] = valf;
                    }
                    inrms[tidb] = nrm;
                    __syncthreads();
                    for (int r = dim / 2; r > 0; r /= 2) {
                        if (tidb < r) {
                            nrm += inrms[tidb + r];
                            inrms[tidb] = nrm;
                        }
                        __syncthreads();
                    }
                    nrm = sqrt(inrms[0]);
                }
                if (idd[p2 + j] == 1) {
                    for (int ii = 0; ii < tsz; ++ii) {
                        int i = in + ii;
                        temp = 0;
                        if (ii < sz) {
                            for (int kk = tidb; kk < dd; kk += dim)
                                temp += C[i + (per[kk] + in) * ldc] * temps[kk + (p2 + j) * n];
                        }
                        inrms[tidb] = temp;
                        __syncthreads();
                        for (int r = dim / 2; r > 0; r /= 2) {
                            if (ii < sz && tidb < r) {
                                temp += inrms[tidb + r];
                                inrms[tidb] = temp;
                            }
                            __syncthreads();
                        }
                        if (ii < sz && tidb == 0) vecs[i + (p2 + j) * n] = temp / nrm;
                        __syncthreads();
                    }
                }
            }
        }
    }
}

// mergeUpdate_kernel: as dc_vectors's grid.
template <class S> __device__ void dc_update(int k, int n, Buf DD, Buf CC, int ldc, S *tmpzA, S *vecsA,
                                                 int *splitsA) {
    int bid = blockIdx.z;
    int sid = blockIdx.y;
    int mid = blockIdx.x;
    int tidb = threadIdx.x;
    int dim = blockDim.x;
    int tid, vidb;
    S *C = ptr<S>(CC, bid);
    S *D = ptr<S>(DD, bid);
    DECL_MERGE
    int nb = splits[n + 1];
    int bs, p1, p2, blks, levs, tn;
    int *ns, *ps;
    for (int kb = sid; kb < nb; kb += STEDC_NUM_SPLIT_BLKS) {
        __syncthreads();
        p1 = splits[kb];
        p2 = splits[kb + 1];
        bs = p2 - p1;
        ns = nsA + p1;
        ps = psA + p1;
        levs = dc_num_levels(bs);
        blks = 1 << levs;
        tn = (bs - 1) / blks + 1;
        if (mid < tn * blks && k < levs) {
            int iam, sz, bdm;
            int bd = 1 << k;
            bdm = bd << 1;
            tid = mid / tn;
            p2 = ps[tid];
            vidb = mid % tn;
            iam = tid % bdm;
            int in = ps[tid - iam];
            sz = ns[tid];
            for (int i = iam; i > 0; --i) sz += ns[tid - i];
            for (int i = bdm - 1 - iam; i > 0; --i) sz += ns[tid + i];
            // 3g. D and C updated
            int j = vidb;
            bool go = (j < ns[tid] && idd[p2 + j] == 1);
            if (go) {
                if (tidb == 0) D[p2 + j] = evs[p2 + j];
                for (int i = in + tidb; i < in + sz; i += dim) C[i + (p2 + j) * ldc] = vecs[i + (p2 + j) * n];
            }
        }
    }
}

// shell_sort_ascending (lib_device_helpers.hpp).
template <class S> __device__ void shell_sort_ascending(const int n, S *a, int *map) {
    if ((n <= 0) || (a == nullptr)) return;
    bool const is_root_thread = threadIdx.x == 0 && threadIdx.y == 0 && threadIdx.z == 0;
    int constexpr ngaps = 8;
    int const gaps[ngaps] = {701, 301, 132, 57, 23, 10, 4, 1};
    int const k_start = threadIdx.x + threadIdx.y * blockDim.x + threadIdx.z * (blockDim.x * blockDim.y);
    int const k_inc = (blockDim.x * blockDim.y) * blockDim.z;
    bool const has_map = (map != nullptr);
    __syncthreads();
    if (has_map) {
        for (int k = k_start; k < n; k += k_inc) map[k] = k;
    }
    __syncthreads();
    if (is_root_thread) {
        for (int igap = 0; igap < ngaps; igap++) {
            int const gap = gaps[igap];
            for (int i = gap; i < n; i += 1) {
                S const temp = a[i];
                int const itemp = has_map ? map[i] : 0;
                int j = i;
                while ((j >= gap) && (a[j - gap] > temp)) {
                    a[j] = a[j - gap];
                    if (has_map) map[j] = map[j - gap];
                    j -= gap;
                }
                a[j] = temp;
                if (has_map) map[j] = itemp;
            }
        }
    }
    __syncthreads();
}

// permute_swap (lib_device_helpers.hpp).
template <class T> __device__ void permute_swap(const int n, T *C, int ldc, int *map, const int nev) {
    if (!((n >= 1) && (C != nullptr) && (ldc >= 1) && (map != nullptr))) return;
    int const tid = threadIdx.x + threadIdx.y * blockDim.x + threadIdx.z * (blockDim.x * blockDim.y);
    int const nthreads = (blockDim.x * blockDim.y) * blockDim.z;
    bool const is_root_thread = (tid == 0);
    int const nn = (nev >= 0) ? nev : n;
    for (int i = 0; i < nn; i++) {
        __syncthreads();
        while (map[i] != i) {
            int const map_i = map[i];
            int const map_ii = map[map[i]];
            __syncthreads();
            if (is_root_thread) {
                map[map_i] = map_i;
                map[i] = map_ii;
            }
            __syncthreads();
            for (int k = tid; k < n; k += nthreads) {
                i64 const k_map_i = k + (map_i * (i64)ldc);
                i64 const k_map_ii = k + (map_ii * (i64)ldc);
                T const ctemp = C[k_map_i];
                C[k_map_i] = C[k_map_ii];
                C[k_map_ii] = ctemp;
            }
            __syncthreads();
        }
    }
}

