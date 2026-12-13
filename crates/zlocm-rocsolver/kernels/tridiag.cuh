// rocSOLVER 3.32's symmetric tridiagonal QL/QR iterations, as its device code computes them, with its helpers
// (lartg, lae2, laev2, lasr, find_max_tridiag, scale_tridiag): run_sterf (rocauxiliary_sterf.hpp) and run_steqr
// (rocauxiliary_steqr.hpp), statement for statement, so results follow rocSOLVER's operation order.
//
// Derived from rocSOLVER (https://github.com/ROCm/rocm-libraries, projects/rocsolver), Copyright (c) 2018-2025
// Advanced Micro Devices, Inc., BSD 2-clause license: redistributions of source code must retain this notice; the
// software is provided "as is", without warranties of any kind.
#pragma once
#include "common.cuh"

namespace roc {

template <class T> __device__ __forceinline__ T rabs(T x) { return fabs(x); }

// LARTG (lapack_device_functions.hpp): [c s; -s c]' [f; g] = [r; 0].
template <class T> __device__ void lartg(T f, T g, T &c, T &s, T &r) {
    if (g == 0) {
        c = 1;
        s = 0;
        r = f;
    } else if (f == 0) {
        c = 0;
        s = 1;
        r = -g;
    } else {
        T t;
        if (rabs(g) > rabs(f)) {
            t = -f / g;
            s = 1 / sqrt(1 + t * t);
            c = s * t;
        } else {
            t = -g / f;
            c = 1 / sqrt(1 + t * t);
            s = c * t;
        }
        r = c * f - s * g;
    }
}

// LAE2: the eigenvalues of [a b; b c].
template <class T> __device__ void lae2(T a, T b, T c, T &rt1, T &rt2) {
    T sm = a + c;
    T adf = rabs(a - c);
    T ab = rabs(b + b);
    T rt, acmx, acmn;
    if (adf > ab) {
        rt = ab / adf;
        rt = adf * sqrt(1 + rt * rt);
    } else if (adf < ab) {
        rt = adf / ab;
        rt = ab * sqrt(1 + rt * rt);
    } else
        rt = ab * sqrt(2.0);
    if (rabs(a) > rabs(c)) {
        acmx = a;
        acmn = c;
    } else {
        acmx = c;
        acmn = a;
    }
    if (sm < 0) {
        rt1 = T(0.5) * (sm - rt);
        rt2 = T((acmx / (double)rt1) * acmn - (b / (double)rt1) * b);
    } else if (sm > 0) {
        rt1 = T(0.5) * (sm + rt);
        rt2 = T((acmx / (double)rt1) * acmn - (b / (double)rt1) * b);
    } else {
        rt1 = T(0.5) * rt;
        rt2 = T(-0.5) * rt;
    }
}

// LAEV2: the eigenvalues and eigenvector of [a b; b c].
template <class T> __device__ void laev2(T a, T b, T c, T &rt1, T &rt2, T &cs1, T &sn1) {
    int sgn1, sgn2;
    T sm = a + c;
    T df = a - c;
    T adf = rabs(df);
    T tb = b + b;
    T ab = rabs(tb);
    T rt, temp1, temp2;
    if (adf > ab) {
        rt = ab / adf;
        rt = adf * sqrt(1 + rt * rt);
    } else if (adf < ab) {
        rt = adf / ab;
        rt = ab * sqrt(1 + rt * rt);
    } else
        rt = ab * sqrt(2.0);
    if (rabs(a) > rabs(c)) {
        temp1 = a;
        temp2 = c;
    } else {
        temp1 = c;
        temp2 = a;
    }
    if (sm < 0) {
        sgn1 = -1;
        rt1 = T(0.5) * (sm - rt);
        rt2 = T((temp1 / (double)rt1) * temp2 - (b / (double)rt1) * b);
    } else if (sm > 0) {
        sgn1 = 1;
        rt1 = T(0.5) * (sm + rt);
        rt2 = T((temp1 / (double)rt1) * temp2 - (b / (double)rt1) * b);
    } else {
        sgn1 = 1;
        rt1 = T(0.5) * rt;
        rt2 = T(-0.5) * rt;
    }
    if (df >= 0) {
        temp1 = df + rt;
        sgn2 = 1;
    } else {
        temp1 = df - rt;
        sgn2 = -1;
    }
    if (rabs(temp1) > ab) {
        temp2 = -tb / temp1;
        sn1 = T(1) / sqrt(1 + temp2 * temp2);
        cs1 = temp2 * sn1;
    } else {
        if (ab == 0) {
            cs1 = 1;
            sn1 = 0;
        } else {
            temp2 = -temp1 / tb;
            cs1 = T(1) / sqrt(1 + temp2 * temp2);
            sn1 = temp2 * cs1;
        }
    }
    if (sgn1 == sgn2) {
        temp1 = cs1;
        cs1 = -sn1;
        sn1 = temp1;
    }
}

template <class T> __device__ T find_max_tridiag(int start, int end, const T *D, const T *E) {
    T anorm = rabs(D[end]);
    for (int i = start; i < end; i++) anorm = fmax(anorm, fmax(rabs(D[i]), rabs(E[i])));
    return anorm;
}

template <class T>
__device__ void scale_tridiag(int start, int end, T *D, T *E, T scale, int tid = 0, int tid_inc = 1) {
    if (tid == 0) D[end] *= scale;
    for (int i = tid + start; i < end; i += tid_inc) {
        D[i] *= scale;
        E[i] *= scale;
    }
}

// run_lasr (rocauxiliary_lasr.hpp), right side, variable pivot: A := A P^T over this thread's rows.
template <class T, class S>
__device__ void lasr_right(bool forward, int m, int n, const S *c, const S *s, T *A, int lda, int tid, int t_inc) {
    if (forward) {
        for (int i = tid; i < m; i += t_inc) {
            T temp = A[i];
            for (int j = 0; j <= n - 2; j++) {
                const S ctemp = c[j];
                const S stemp = s[j];
                const T temp_hold = A[i + (i64)(j + 1) * lda];
                A[i + (i64)j * lda] = stemp * temp_hold + ctemp * temp;
                temp = ctemp * temp_hold - stemp * temp;
            }
            A[i + (i64)(n - 1) * lda] = temp;
        }
    } else {
        for (int i = tid; i < m; i += t_inc) {
            T temp = A[i + (i64)(n - 1) * lda];
            for (int j = n - 2; j >= 0; j--) {
                const S ctemp = c[j];
                const S stemp = s[j];
                const T temp_hold = A[i + (i64)j * lda];
                A[i + (i64)(j + 1) * lda] = ctemp * temp - stemp * temp_hold;
                temp = stemp * temp + ctemp * temp_hold;
            }
            A[i] = temp;
        }
    }
}

// run_sterf: one thread. E is squared in place; info counts the e not converged. A block of norm out of range is
// scaled towards ssfmax or ssfmin and back, as LAPACK's sterf does (see run_steqr).
template <class T>
__device__ void run_sterf(int n, T *D, T *E, int &info, int max_iters, T eps, T ssfmin, T ssfmax) {
    int m, l, lsv, lend, lendsv;
    int l1 = 0;
    int iters = 0;
    T anorm, p;

    while (l1 < n && iters < max_iters) {
        if (l1 > 0) E[l1 - 1] = 0;
        for (m = l1; m < n - 1; m++) {
            if (rabs(E[m]) <= sqrt(rabs(D[m])) * sqrt(rabs(D[m + 1])) * eps) {
                E[m] = 0;
                break;
            }
        }
        lsv = l = l1;
        lendsv = lend = m;
        l1 = m + 1;
        if (lend == l) continue;

        anorm = find_max_tridiag(l, lend, D, E);
        if (anorm == 0)
            continue;
        else if (anorm > ssfmax)
            scale_tridiag(l, lend, D, E, ssfmax / anorm);
        else if (anorm < ssfmin)
            scale_tridiag(l, lend, D, E, ssfmin / anorm);
        for (int i = l; i < lend; i++) E[i] = E[i] * E[i];

        if (rabs(D[lend]) < rabs(D[l])) {
            lend = lsv;
            l = lendsv;
        }

        if (lend >= l) {
            // QL iteration
            while (l <= lend && iters < max_iters) {
                for (m = l; m <= lend - 1; m++)
                    if (rabs(E[m]) <= eps * eps * rabs(D[m] * D[m + 1])) break;
                if (m < lend) E[m] = 0;
                p = D[l];
                if (m == l) {
                    D[l] = p;
                    l++;
                } else if (m == l + 1) {
                    T rte, rt1, rt2;
                    rte = sqrt(E[l]);
                    lae2(D[l], rte, D[l + 1], rt1, rt2);
                    D[l] = rt1;
                    D[l + 1] = rt2;
                    E[l] = 0;
                    l = l + 2;
                } else {
                    if (iters == max_iters) break;
                    iters++;
                    T sigma, gamma, r, rte, c, s;
                    rte = sqrt(E[l]);
                    sigma = (D[l + 1] - p) / (2 * rte);
                    if (sigma >= 0)
                        r = rabs(sqrt(1 + sigma * sigma));
                    else
                        r = -rabs(sqrt(1 + sigma * sigma));
                    sigma = p - (rte / (sigma + r));
                    c = 1;
                    s = 0;
                    gamma = D[m] - sigma;
                    p = gamma * gamma;
                    for (int i = m - 1; i >= l; i--) {
                        T bb = E[i];
                        r = p + bb;
                        if (i != m - 1) E[i + 1] = s * r;
                        T oldc = c;
                        c = p / r;
                        s = bb / r;
                        T oldgam = gamma;
                        gamma = c * (D[i] - sigma) - s * oldgam;
                        D[i + 1] = oldgam + (D[i] - gamma);
                        if (c != 0)
                            p = (gamma * gamma) / c;
                        else
                            p = oldc * bb;
                    }
                    E[l] = s * p;
                    D[l] = sigma + gamma;
                }
            }
        } else {
            // QR iteration
            while (l >= lend && iters < max_iters) {
                for (m = l; m >= lend + 1; m--)
                    if (rabs(E[m - 1]) <= eps * eps * rabs(D[m] * D[m - 1])) break;
                if (m > lend) E[m - 1] = 0;
                p = D[l];
                if (m == l) {
                    D[l] = p;
                    l--;
                } else if (m == l - 1) {
                    T rte, rt1, rt2;
                    rte = sqrt(E[l - 1]);
                    lae2(D[l], rte, D[l - 1], rt1, rt2);
                    D[l] = rt1;
                    D[l - 1] = rt2;
                    E[l - 1] = 0;
                    l = l - 2;
                } else {
                    if (iters == max_iters) break;
                    iters++;
                    T sigma, gamma, r, rte, c, s;
                    rte = sqrt(E[l - 1]);
                    sigma = (D[l - 1] - p) / (2 * rte);
                    if (sigma >= 0)
                        r = rabs(sqrt(1 + sigma * sigma));
                    else
                        r = -rabs(sqrt(1 + sigma * sigma));
                    sigma = p - (rte / (sigma + r));
                    c = 1;
                    s = 0;
                    gamma = D[m] - sigma;
                    p = gamma * gamma;
                    for (int i = m; i <= l - 1; i++) {
                        T bb = E[i];
                        r = p + bb;
                        if (i != m) E[i - 1] = s * r;
                        T oldc = c;
                        c = p / r;
                        s = bb / r;
                        T oldgam = gamma;
                        gamma = c * (D[i + 1] - sigma) - s * oldgam;
                        D[i] = oldgam + (D[i + 1] - gamma);
                        if (c != 0)
                            p = (gamma * gamma) / c;
                        else
                            p = oldc * bb;
                    }
                    E[l - 1] = s * p;
                    D[l] = sigma + gamma;
                }
            }
        }

        // undo scaling
        if (anorm > ssfmax) scale_tridiag(lsv, lendsv, D, E, anorm / ssfmax);
        if (anorm < ssfmin) scale_tridiag(lsv, lendsv, D, E, anorm / ssfmin);
    }

    for (int i = 0; i < n - 1; i++)
        if (E[i] != 0) info++;

    // selection sort
    for (int ii = 1; ii < n; ii++) {
        l = ii - 1;
        m = l;
        p = D[l];
        for (int j = ii; j < n; j++) {
            if (D[j] < p) {
                m = j;
                p = D[j];
            }
        }
        if (m != l) {
            D[m] = D[l];
            D[l] = p;
        }
    }
}

// run_steqr: block-wide (threads tid, tid + tid_inc, ...), C := C Q (n rows). work: 2 n reals. info is added to
// atomically. A block's scaling is undone over the block it scaled (lsv..lendsv), as LAPACK's steqr does; each
// iteration's start (ls, where the rotations apply to C) is kept apart from it. A block of norm above ssfmax or
// below ssfmin is scaled towards that bound, as LAPACK's dlascl(anorm, ssfmax) does (rocSOLVER 7.2.4 multiplies by
// the inverse factor, away from it, which overflows or underflows).
template <class T, class S>
__device__ void run_steqr(int tid, int tid_inc, int n, S *D, S *E, T *C, int ldc, int *info, S *work, int max_iters,
                          S eps, S ssfmin, S ssfmax, bool ordered = true) {
    __shared__ int m, l, ls, lsv, lend, lendsv;
    __shared__ int l1;
    __shared__ int iters;
    __shared__ S anorm, p;

    if (tid == 0) {
        l1 = 0;
        iters = 0;
    }
    __syncthreads();

    while (l1 < n && iters < max_iters) {
        if (tid == 0) {
            if (l1 > 0) E[l1 - 1] = 0;
            for (m = l1; m < n - 1; m++) {
                if (rabs(E[m]) <= sqrt(rabs(D[m])) * sqrt(rabs(D[m + 1])) * eps) {
                    E[m] = 0;
                    break;
                }
            }
            lsv = l = l1;
            lendsv = lend = m;
            l1 = m + 1;
            if (rabs(D[lend]) < rabs(D[l])) {
                lend = lsv;
                l = lendsv;
            }
            anorm = find_max_tridiag(lsv, lendsv, D, E);
        }
        __syncthreads();

        if (lend == l) {
            __syncthreads();
            continue;
        }

        if (anorm == 0) {
            __syncthreads();
            continue;
        } else if (anorm > ssfmax)
            scale_tridiag(lsv, lendsv, D, E, ssfmax / anorm, tid, tid_inc);
        else if (anorm < ssfmin)
            scale_tridiag(lsv, lendsv, D, E, ssfmin / anorm, tid, tid_inc);
        __syncthreads();

        if (lend >= l) {
            // QL iteration
            while (l <= lend && iters < max_iters) {
                if (tid == 0) {
                    for (m = l; m <= lend - 1; m++)
                        if (rabs(E[m] * E[m]) <= eps * eps * rabs(D[m] * D[m + 1])) break;
                    ls = l;
                    if (m < lend) E[m] = 0;
                    p = D[l];
                    if (m == l) {
                        D[l] = p;
                        l++;
                    } else if (m == l + 1) {
                        S rt1, rt2, c, s;
                        laev2(D[l], E[l], D[l + 1], rt1, rt2, c, s);
                        work[l] = c;
                        work[n - 1 + l] = s;
                        D[l] = rt1;
                        D[l + 1] = rt2;
                        E[l] = 0;
                        l = l + 2;
                    } else {
                        iters++;
                        S f, g, c, s, b, r;
                        g = (D[l + 1] - p) / (2 * E[l]);
                        if (g >= 0)
                            r = rabs(sqrt(1 + g * g));
                        else
                            r = -rabs(sqrt(1 + g * g));
                        g = D[m] - p + (E[l] / (g + r));
                        c = 1;
                        s = 1;
                        p = 0;
                        for (int i = m - 1; i >= l; i--) {
                            f = s * E[i];
                            b = c * E[i];
                            lartg(g, f, c, s, r);
                            s = -s;
                            if (i != m - 1) E[i + 1] = r;
                            g = D[i + 1] - p;
                            r = (D[i] - g) * s + 2 * c * b;
                            p = s * r;
                            D[i + 1] = g + p;
                            g = c * r - b;
                            work[i] = c;
                            work[n - 1 + i] = -s;
                        }
                        D[l] -= p;
                        E[l] = g;
                    }
                }
                __syncthreads();
                if (m != l) {
                    lasr_right<T, S>(false, n, m - ls + 1, work + ls, work + n - 1 + ls, C + (i64)ls * ldc, ldc,
                                     tid, tid_inc);
                    __syncthreads();
                }
            }
        } else {
            // QR iteration
            while (l >= lend && iters < max_iters) {
                if (tid == 0) {
                    for (m = l; m >= lend + 1; m--)
                        if (rabs(E[m - 1] * E[m - 1]) <= eps * eps * rabs(D[m] * D[m - 1])) break;
                    ls = l;
                    if (m > lend) E[m - 1] = 0;
                    p = D[l];
                    if (m == l) {
                        D[l] = p;
                        l--;
                    } else if (m == l - 1) {
                        S rt1, rt2, c, s;
                        laev2(D[l - 1], E[l - 1], D[l], rt1, rt2, c, s);
                        work[m] = c;
                        work[n - 1 + m] = s;
                        D[l - 1] = rt1;
                        D[l] = rt2;
                        E[l - 1] = 0;
                        l = l - 2;
                    } else {
                        iters++;
                        S f, g, c, s, b, r;
                        g = (D[l - 1] - p) / (2 * E[l - 1]);
                        if (g >= 0)
                            r = rabs(sqrt(1 + g * g));
                        else
                            r = -rabs(sqrt(1 + g * g));
                        g = D[m] - p + (E[l - 1] / (g + r));
                        c = 1;
                        s = 1;
                        p = 0;
                        for (int i = m; i <= l - 1; i++) {
                            f = s * E[i];
                            b = c * E[i];
                            lartg(g, f, c, s, r);
                            s = -s;
                            if (i != m) E[i - 1] = r;
                            g = D[i] - p;
                            r = (D[i + 1] - g) * s + 2 * c * b;
                            p = s * r;
                            D[i] = g + p;
                            g = c * r - b;
                            work[i] = c;
                            work[n - 1 + i] = s;
                        }
                        D[l] -= p;
                        E[l - 1] = g;
                    }
                }
                __syncthreads();
                if (m != l) {
                    lasr_right<T, S>(true, n, ls - m + 1, work + m, work + n - 1 + m, C + (i64)m * ldc, ldc, tid,
                                     tid_inc);
                    __syncthreads();
                }
            }
        }
        __syncthreads();

        // undo scaling
        if (anorm > ssfmax) scale_tridiag(lsv, lendsv, D, E, anorm / ssfmax, tid, tid_inc);
        if (anorm < ssfmin) scale_tridiag(lsv, lendsv, D, E, anorm / ssfmin, tid, tid_inc);
        __syncthreads();
    }

    for (int i = tid; i < n - 1; i += tid_inc)
        if (E[i] != 0) atomicAdd(info, 1);

    if (ordered) {
        for (int ii = 1; ii < n; ii++) {
            if (tid == 0) {
                l = ii - 1;
                m = l;
                p = D[l];
                for (int j = ii; j < n; j++) {
                    if (D[j] < p) {
                        m = j;
                        p = D[j];
                    }
                }
                if (m != l) {
                    D[m] = D[l];
                    D[l] = p;
                }
            }
            __syncthreads();
            if (m != l)
                for (int j = tid; j < n; j += tid_inc) swapv(C[j + (i64)l * ldc], C[j + (i64)m * ldc]);
            __syncthreads();
        }
    }
}

// rocSOLVER's constants: eps = numeric_limits::epsilon, ssfmin = sqrt(safemin) / eps^2, ssfmax = sqrt(1 / safemin)
// / 3 (get_epsilon, get_safemin of common_host_helpers.hpp).
template <class S> __device__ __forceinline__ S roc_eps() {
    return sizeof(S) == 4 ? (S)1.1920928955078125e-07 : (S)2.220446049250313e-16;
}
template <class S> __device__ __forceinline__ void roc_consts(S &eps, S &ssfmin, S &ssfmax) {
    eps = roc_eps<S>();
    S safemin = sfmin<S>();
    ssfmax = S(1.0) / safemin;
    ssfmin = sqrt(safemin) / (eps * eps);
    ssfmax = sqrt(ssfmax) / S(3.0);
}

} // namespace roc
