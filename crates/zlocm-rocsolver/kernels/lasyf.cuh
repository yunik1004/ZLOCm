// LAPACK's lasyf on one problem (block-wide), for sytrf's and lasyf's kernels.
#pragma once
#include "lapack.cuh"

// LAPACK's lasyf: nb columns of the Bunch-Kaufman factorization, with the trailing (leading, for upper) part updated.
// W: n x nb (leading dimension n).
// Returns info (as LAPACK's, 1-based) and sets *kbp to the number of columns factored (every thread).
template <class T> __device__ i64 b_lasyf(bool upper, i64 n, i64 nb, T *A, i64 lda, Ints ipiv, T *W, i64 *kbp) {
    typedef typename tr<T>::R R;
    const R alpha = (1 + sqrt(17.0)) / 8;
    {
        const i64 ldw = n;
#define A_(i, j) A[((i) - 1) + ((j) - 1) * lda]
#define W_(i, j) W[((i) - 1) + ((j) - 1) * ldw]
#define CABS1(x) abs1(x)
        i64 info = 0, k, kb;
        if (upper) {
            k = n;
            i64 kw;
            for (;;) {
                kw = nb + k - n;
                if ((k <= n - nb + 1 && nb < n) || k < 1) break;
                b_copy(k, &A_(1, k), 1, &W_(1, kw), 1);
                if (k < n) b_gemv('N', k, n - k, -one<T>(), &A_(1, k + 1), lda, &W_(k, kw + 1), ldw, one<T>(), &W_(1, kw), 1);
                i64 kstep = 1, kp, imax = 0;
                R absakk = CABS1(W_(k, kw)), colmax = 0;
                if (k > 1) {
                    imax = 1 + b_iamax(k - 1, &W_(1, kw), 1);
                    colmax = CABS1(W_(imax, kw));
                }
                if ((absakk > colmax ? absakk : colmax) == 0) {
                    if (info == 0) info = k;
                    kp = k;
                    b_copy(k, &W_(1, kw), 1, &A_(1, k), 1);
                } else {
                    if (absakk >= alpha * colmax) {
                        kp = k;
                    } else {
                        b_copy(imax, &A_(1, imax), 1, &W_(1, kw - 1), 1);
                        b_copy(k - imax, &A_(imax, imax + 1), lda, &W_(imax + 1, kw - 1), 1);
                        if (k < n)
                            b_gemv('N', k, n - k, -one<T>(), &A_(1, k + 1), lda, &W_(imax, kw + 1), ldw, one<T>(),
                                   &W_(1, kw - 1), 1);
                        i64 jmax = imax + 1 + b_iamax(k - imax, &W_(imax + 1, kw - 1), 1);
                        R rowmax = CABS1(W_(jmax, kw - 1));
                        if (imax > 1) {
                            jmax = 1 + b_iamax(imax - 1, &W_(1, kw - 1), 1);
                            R v = CABS1(W_(jmax, kw - 1));
                            rowmax = rowmax > v ? rowmax : v;
                        }
                        if (absakk >= alpha * colmax * (colmax / rowmax)) {
                            kp = k;
                        } else if (CABS1(W_(imax, kw - 1)) >= alpha * rowmax) {
                            kp = imax;
                            b_copy(k, &W_(1, kw - 1), 1, &W_(1, kw), 1);
                        } else {
                            kp = imax;
                            kstep = 2;
                        }
                    }
                    i64 kk = k - kstep + 1, kkw = nb + kk - n;
                    if (kp != kk) {
                        b_put(&A_(kp, kp), A_(kk, kk));
                        b_copy(kk - 1 - kp, &A_(kp + 1, kk), 1, &A_(kp, kp + 1), lda);
                        if (kp > 1) b_copy(kp - 1, &A_(1, kk), 1, &A_(1, kp), 1);
                        if (k < n) b_swap(n - k, &A_(kk, k + 1), lda, &A_(kp, k + 1), lda);
                        b_swap(n - kk + 1, &W_(kk, kkw), ldw, &W_(kp, kkw), ldw);
                    }
                    if (kstep == 1) {
                        b_copy(k, &W_(1, kw), 1, &A_(1, k), 1);
                        T r1 = one<T>() / A_(k, k);
                        b_scal(k - 1, r1, &A_(1, k), 1);
                    } else {
                        if (k > 2) {
                            T d21 = W_(k - 1, kw);
                            T d11 = W_(k, kw) / d21;
                            T d22 = W_(k - 1, kw - 1) / d21;
                            T t = one<T>() / (d11 * d22 - one<T>());
                            for (i64 j = 1 + TID; j <= k - 2; j += NT) {
                                A_(j, k - 1) = t * ((d11 * W_(j, kw - 1) - W_(j, kw)) / d21);
                                A_(j, k) = t * ((d22 * W_(j, kw) - W_(j, kw - 1)) / d21);
                            }
                        }
                        __syncthreads();
                        if (TID == 0) {
                            A_(k - 1, k - 1) = W_(k - 1, kw - 1);
                            A_(k - 1, k) = W_(k - 1, kw);
                            A_(k, k) = W_(k, kw);
                        }
                        __syncthreads();
                    }
                }
                if (TID == 0) {
                    if (kstep == 1) {
                        ipiv.set(k - 1, kp);
                    } else {
                        ipiv.set(k - 1, -kp);
                        ipiv.set(k - 2, -kp);
                    }
                }
                __syncthreads();
                k -= kstep;
            }
            // A11 := A11 - U12 D U12^T = A11 - U12 W^T on the upper triangle
            for (i64 e = TID; e < k * k; e += NT) {
                i64 i = 1 + e % k, j = 1 + e / k;
                if (i > j) continue;
                T s = zero<T>();
                for (i64 l = 1; l <= n - k; l++) s += A_(i, k + l) * W_(j, kw + l);
                A_(i, j) -= s;
            }
            __syncthreads();
            i64 j = k + 1;
            while (j <= n) {
                i64 jj = j, jp = ipiv.get(j - 1);
                if (jp < 0) {
                    jp = -jp;
                    j++;
                }
                j++;
                if (jp != jj && j <= n) b_swap(n - j + 1, &A_(jp, j), lda, &A_(jj, j), lda);
                if (!(j < n)) break;
            }
            kb = n - k;
        } else {
            k = 1;
            for (;;) {
                if ((k >= nb && nb < n) || k > n) break;
                b_copy(n - k + 1, &A_(k, k), 1, &W_(k, k), 1);
                b_gemv('N', n - k + 1, k - 1, -one<T>(), &A_(k, 1), lda, &W_(k, 1), ldw, one<T>(), &W_(k, k), 1);
                i64 kstep = 1, kp, imax = 0;
                R absakk = CABS1(W_(k, k)), colmax = 0;
                if (k < n) {
                    imax = k + 1 + b_iamax(n - k, &W_(k + 1, k), 1);
                    colmax = CABS1(W_(imax, k));
                }
                if ((absakk > colmax ? absakk : colmax) == 0) {
                    if (info == 0) info = k;
                    kp = k;
                    b_copy(n - k + 1, &W_(k, k), 1, &A_(k, k), 1);
                } else {
                    if (absakk >= alpha * colmax) {
                        kp = k;
                    } else {
                        b_copy(imax - k, &A_(imax, k), lda, &W_(k, k + 1), 1);
                        b_copy(n - imax + 1, &A_(imax, imax), 1, &W_(imax, k + 1), 1);
                        b_gemv('N', n - k + 1, k - 1, -one<T>(), &A_(k, 1), lda, &W_(imax, 1), ldw, one<T>(),
                               &W_(k, k + 1), 1);
                        i64 jmax = k + b_iamax(imax - k, &W_(k, k + 1), 1);
                        R rowmax = CABS1(W_(jmax, k + 1));
                        if (imax < n) {
                            jmax = imax + 1 + b_iamax(n - imax, &W_(imax + 1, k + 1), 1);
                            R v = CABS1(W_(jmax, k + 1));
                            rowmax = rowmax > v ? rowmax : v;
                        }
                        if (absakk >= alpha * colmax * (colmax / rowmax)) {
                            kp = k;
                        } else if (CABS1(W_(imax, k + 1)) >= alpha * rowmax) {
                            kp = imax;
                            b_copy(n - k + 1, &W_(k, k + 1), 1, &W_(k, k), 1);
                        } else {
                            kp = imax;
                            kstep = 2;
                        }
                    }
                    i64 kk = k + kstep - 1;
                    if (kp != kk) {
                        b_put(&A_(kp, kp), A_(kk, kk));
                        b_copy(kp - kk - 1, &A_(kk + 1, kk), 1, &A_(kp, kk + 1), lda);
                        if (kp < n) b_copy(n - kp, &A_(kp + 1, kk), 1, &A_(kp + 1, kp), 1);
                        if (k > 1) b_swap(k - 1, &A_(kk, 1), lda, &A_(kp, 1), lda);
                        b_swap(kk, &W_(kk, 1), ldw, &W_(kp, 1), ldw);
                    }
                    if (kstep == 1) {
                        b_copy(n - k + 1, &W_(k, k), 1, &A_(k, k), 1);
                        if (k < n) {
                            T r1 = one<T>() / A_(k, k);
                            b_scal(n - k, r1, &A_(k + 1, k), 1);
                        }
                    } else {
                        if (k < n - 1) {
                            T d21 = W_(k + 1, k);
                            T d11 = W_(k + 1, k + 1) / d21;
                            T d22 = W_(k, k) / d21;
                            T t = one<T>() / (d11 * d22 - one<T>());
                            for (i64 j = k + 2 + TID; j <= n; j += NT) {
                                A_(j, k) = t * ((d11 * W_(j, k) - W_(j, k + 1)) / d21);
                                A_(j, k + 1) = t * ((d22 * W_(j, k + 1) - W_(j, k)) / d21);
                            }
                        }
                        __syncthreads();
                        if (TID == 0) {
                            A_(k, k) = W_(k, k);
                            A_(k + 1, k) = W_(k + 1, k);
                            A_(k + 1, k + 1) = W_(k + 1, k + 1);
                        }
                        __syncthreads();
                    }
                }
                if (TID == 0) {
                    if (kstep == 1) {
                        ipiv.set(k - 1, kp);
                    } else {
                        ipiv.set(k - 1, -kp);
                        ipiv.set(k, -kp);
                    }
                }
                __syncthreads();
                k += kstep;
            }
            // A22 := A22 - L21 W^T on the lower triangle
            i64 r = n - k + 1;
            for (i64 e = TID; e < r * r; e += NT) {
                i64 i = k + e % r, j = k + e / r;
                if (i < j) continue;
                T s = zero<T>();
                for (i64 l = 1; l <= k - 1; l++) s += A_(i, l) * W_(j, l);
                A_(i, j) -= s;
            }
            __syncthreads();
            i64 j = k - 1;
            while (j >= 1) {
                i64 jj = j, jp = ipiv.get(j - 1);
                if (jp < 0) {
                    jp = -jp;
                    j--;
                }
                j--;
                if (jp != jj && j >= 1) b_swap(j, &A_(jp, 1), lda, &A_(jj, 1), lda);
                if (!(j > 1)) break;
            }
            kb = k - 1;
        }
#undef A_
#undef W_
#undef CABS1
        __syncthreads();
        *kbp = kb;
        return info;
    }
}

