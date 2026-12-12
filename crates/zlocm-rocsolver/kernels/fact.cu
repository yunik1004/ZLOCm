// Factorizations and solves, one problem per block: LU (getf2, getrs, getri), Cholesky (potf2, potrs, potri),
// triangular inverses (trtri, lauum), symmetric indefinite (sytf2, lasyf) and block tridiagonal (geblttrf,
// geblttrs) ones.
#include "lapack.cuh"

template <class T> __device__ void getf2(i64 m, i64 n, Buf A, i64 lda, Buf ipiv, Buf info, int pivot, i64 batch) {
    BATCH {
        i64 r = b_getf2(m, n, ptr<T>(A, bj), lda, iptr(ipiv, bj), 0, pivot);
        if (TID == 0 && info.p) iptr(info, bj).set(0, r);
        __syncthreads();
    }
}
INST(getf2, (i64 m, i64 n, Buf A, i64 lda, Buf ipiv, Buf info, int pivot, i64 batch),
     (m, n, A, lda, ipiv, info, pivot, batch))

template <class T> __device__ void getrs(int trans, i64 n, i64 nrhs, Buf A, i64 lda, Buf ipiv, Buf B, i64 ldb, i64 batch) {
    BATCH b_getrs((char)trans, n, nrhs, ptr<T>(A, bj), lda, iptr(ipiv, bj), 0, ptr<T>(B, bj), ldb);
}
INST(getrs, (int trans, i64 n, i64 nrhs, Buf A, i64 lda, Buf ipiv, Buf B, i64 ldb, i64 batch),
     (trans, n, nrhs, A, lda, ipiv, B, ldb, batch))

template <class T> __device__ void potf2(int upper, i64 n, Buf A, i64 lda, Buf info, i64 batch) {
    BATCH {
        i64 r = b_potf2(upper, n, ptr<T>(A, bj), lda);
        if (TID == 0 && info.p) iptr(info, bj).set(0, r);
        __syncthreads();
    }
}
INST(potf2, (int upper, i64 n, Buf A, i64 lda, Buf info, i64 batch), (upper, n, A, lda, info, batch))

template <class T> __device__ void potrs(int upper, i64 n, i64 nrhs, Buf A, i64 lda, Buf B, i64 ldb, i64 batch) {
    BATCH b_potrs(upper, n, nrhs, ptr<T>(A, bj), lda, ptr<T>(B, bj), ldb);
}
INST(potrs, (int upper, i64 n, i64 nrhs, Buf A, i64 lda, Buf B, i64 ldb, i64 batch),
     (upper, n, nrhs, A, lda, B, ldb, batch))

template <class T> __device__ void trtri(int upper, int unit, i64 n, Buf A, i64 lda, Buf info, Buf work, i64 batch) {
    BATCH {
        i64 r = b_trtri(upper, unit, n, ptr<T>(A, bj), lda, ptr<T>(work, bj));
        if (TID == 0 && info.p) iptr(info, bj).set(0, r);
        __syncthreads();
    }
}
INST(trtri, (int upper, int unit, i64 n, Buf A, i64 lda, Buf info, Buf work, i64 batch),
     (upper, unit, n, A, lda, info, work, batch))

template <class T> __device__ void lauum(int upper, i64 n, Buf A, i64 lda, Buf work, i64 batch) {
    BATCH b_lauum(upper, n, ptr<T>(A, bj), lda, ptr<T>(work, bj));
}
INST(lauum, (int upper, i64 n, Buf A, i64 lda, Buf work, i64 batch), (upper, n, A, lda, work, batch))

// The inverse of A from its Cholesky factor (work: n * n).
template <class T> __device__ void potri(int upper, i64 n, Buf A, i64 lda, Buf info, Buf work, i64 batch) {
    BATCH {
        T *a = ptr<T>(A, bj), *w = ptr<T>(work, bj);
        i64 r = b_trtri(upper, 0, n, a, lda, w);
        if (r == 0) b_lauum(upper, n, a, lda, w);
        if (TID == 0 && info.p) iptr(info, bj).set(0, r);
        __syncthreads();
    }
}
INST(potri, (int upper, i64 n, Buf A, i64 lda, Buf info, Buf work, i64 batch), (upper, n, A, lda, info, work, batch))

// The inverse of A from its LU factorization (ipiv null: none), into C (null: into A). A singular U leaves both
// unchanged, with info its first zero pivot. work: n * n.
template <class T>
__device__ void getri(i64 n, Buf A, i64 lda, Buf ipiv, Buf C, i64 ldc, Buf info, Buf work, i64 batch) {
    BATCH {
        T *a = ptr<T>(A, bj), *w = ptr<T>(work, bj);
        T *x = C.p ? ptr<T>(C, bj) : a;
        i64 ldx = C.p ? ldc : lda;
        i64 r = b_first_zero_diag(n, a, lda);
        if (r == 0) {
            for (i64 e = TID; e < n * n; e += NT) w[e] = a[e % n + (e / n) * lda];
            __syncthreads();
            for (i64 e = TID; e < n * n; e += NT) x[e % n + (e / n) * ldx] = e % n == e / n ? one<T>() : zero<T>();
            __syncthreads();
            b_getrs('N', n, n, w, n, iptr(ipiv, bj), 0, x, ldx);
        }
        if (TID == 0 && info.p) iptr(info, bj).set(0, r);
        __syncthreads();
    }
}
INST(getri, (i64 n, Buf A, i64 lda, Buf ipiv, Buf C, i64 ldc, Buf info, Buf work, i64 batch),
     (n, A, lda, ipiv, C, ldc, info, work, batch))

// work: 2 n.
template <class T> __device__ void sytf2(int upper, i64 n, Buf A, i64 lda, Buf ipiv, Buf info, Buf work, i64 batch) {
    BATCH {
        i64 r = b_sytf2(upper, n, ptr<T>(A, bj), lda, iptr(ipiv, bj), ptr<T>(work, bj));
        if (TID == 0 && info.p) iptr(info, bj).set(0, r);
        __syncthreads();
    }
}
INST(sytf2, (int upper, i64 n, Buf A, i64 lda, Buf ipiv, Buf info, Buf work, i64 batch),
     (upper, n, A, lda, ipiv, info, work, batch))

// LAPACK's lasyf: nb columns of the Bunch-Kaufman factorization, with the trailing (leading, for upper) part updated.
// W: n x nb (leading dimension n).
template <class T>
__device__ void lasyf(int upper, i64 n, i64 nb, Buf kbb, Buf Ab, i64 lda, Buf ipivb, Buf infob, Buf Wb, i64 batch) {
    typedef typename tr<T>::R R;
    const R alpha = (1 + sqrt(17.0)) / 8;
    BATCH {
        T *A = ptr<T>(Ab, bj), *W = ptr<T>(Wb, bj);
        Ints ipiv = iptr(ipivb, bj);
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
        if (TID == 0) {
            iptr(kbb, bj).set(0, kb);
            iptr(infob, bj).set(0, info);
        }
        __syncthreads();
    }
}
INST(lasyf, (int upper, i64 n, i64 nb, Buf kb, Buf A, i64 lda, Buf ipiv, Buf info, Buf W, i64 batch),
     (upper, n, nb, kb, A, lda, ipiv, info, W, batch))

// Block tridiagonal LU without pivoting (rocSOLVER's geblttrf_npvt): element (i, j) of block k of A is at
// A[k nb lda + i inca + j lda] (likewise B, C). B_k becomes the getrf_npvt factors of L_k, C_k becomes U_k.
// work: 2 nb * nb.
#define BLK(p, inc, ld, k, i, j) (p)[(k) * nb * (ld) + (i) * (inc) + (j) * (ld)]
template <class T>
__device__ void geblttrf(i64 nb, i64 nblocks, Buf Ab, i64 inca, i64 lda, Buf Bb, i64 incb, i64 ldb, Buf Cb, i64 incc,
                         i64 ldc, Buf infob, Buf work, i64 batch) {
    BATCH {
        T *A = ptr<T>(Ab, bj), *B = ptr<T>(Bb, bj), *C = ptr<T>(Cb, bj), *w1 = ptr<T>(work, bj), *w2 = w1 + nb * nb;
        i64 info = 0;
        for (i64 k = 0; k < nblocks; k++) {
            if (k > 0) {
                for (i64 e = TID; e < nb * nb; e += NT) {
                    i64 i = e % nb, j = e / nb;
                    T s = zero<T>();
                    for (i64 l = 0; l < nb; l++) s += BLK(A, inca, lda, k - 1, i, l) * BLK(C, incc, ldc, k - 1, l, j);
                    BLK(B, incb, ldb, k, i, j) -= s;
                }
                __syncthreads();
            }
            for (i64 e = TID; e < nb * nb; e += NT) w1[e] = BLK(B, incb, ldb, k, e % nb, e / nb);
            __syncthreads();
            i64 r = b_getf2(nb, nb, w1, nb, Ints{nullptr, 0}, 0, false);
            if (info == 0 && r != 0) info = r + k * nb;
            for (i64 e = TID; e < nb * nb; e += NT) BLK(B, incb, ldb, k, e % nb, e / nb) = w1[e];
            if (k < nblocks - 1) {
                for (i64 e = TID; e < nb * nb; e += NT) w2[e] = BLK(C, incc, ldc, k, e % nb, e / nb);
                __syncthreads();
                b_getrs('N', nb, nb, w1, nb, Ints{nullptr, 0}, 0, w2, nb);
                for (i64 e = TID; e < nb * nb; e += NT) BLK(C, incc, ldc, k, e % nb, e / nb) = w2[e];
            }
            __syncthreads();
        }
        if (TID == 0 && infob.p) iptr(infob, bj).set(0, info);
        __syncthreads();
    }
}
INST(geblttrf,
     (i64 nb, i64 nblocks, Buf A, i64 inca, i64 lda, Buf B, i64 incb, i64 ldb, Buf C, i64 incc, i64 ldc, Buf info,
      Buf work, i64 batch),
     (nb, nblocks, A, inca, lda, B, incb, ldb, C, incc, ldc, info, work, batch))

// Solves with geblttrf's factors; X (blocks nb x nrhs, block k at k nrhs ldx) holds R and becomes the solution.
// work: nb * nb + nb * nrhs.
template <class T>
__device__ void geblttrs(i64 nb, i64 nblocks, i64 nrhs, Buf Ab, i64 inca, i64 lda, Buf Bb, i64 incb, i64 ldb, Buf Cb,
                         i64 incc, i64 ldc, Buf Xb, i64 incx, i64 ldx, Buf work, i64 batch) {
    BATCH {
        T *A = ptr<T>(Ab, bj), *B = ptr<T>(Bb, bj), *C = ptr<T>(Cb, bj), *X = ptr<T>(Xb, bj);
        T *w1 = ptr<T>(work, bj), *w2 = w1 + nb * nb;
#define XB(k, i, j) X[(k) * nrhs * ldx + (i) * incx + (j) * ldx]
        for (i64 k = 0; k < nblocks; k++) {
            if (k > 0) {
                for (i64 e = TID; e < nb * nrhs; e += NT) {
                    i64 i = e % nb, j = e / nb;
                    T s = zero<T>();
                    for (i64 l = 0; l < nb; l++) s += BLK(A, inca, lda, k - 1, i, l) * XB(k - 1, l, j);
                    XB(k, i, j) -= s;
                }
                __syncthreads();
            }
            for (i64 e = TID; e < nb * nb; e += NT) w1[e] = BLK(B, incb, ldb, k, e % nb, e / nb);
            for (i64 e = TID; e < nb * nrhs; e += NT) w2[e] = XB(k, e % nb, e / nb);
            __syncthreads();
            b_getrs('N', nb, nrhs, w1, nb, Ints{nullptr, 0}, 0, w2, nb);
            for (i64 e = TID; e < nb * nrhs; e += NT) XB(k, e % nb, e / nb) = w2[e];
            __syncthreads();
        }
        for (i64 k = nblocks - 2; k >= 0; k--) {
            for (i64 e = TID; e < nb * nrhs; e += NT) {
                i64 i = e % nb, j = e / nb;
                T s = zero<T>();
                for (i64 l = 0; l < nb; l++) s += BLK(C, incc, ldc, k, i, l) * XB(k + 1, l, j);
                XB(k, i, j) -= s;
            }
            __syncthreads();
        }
#undef XB
    }
}
INST(geblttrs,
     (i64 nb, i64 nblocks, i64 nrhs, Buf A, i64 inca, i64 lda, Buf B, i64 incb, i64 ldb, Buf C, i64 incc, i64 ldc,
      Buf X, i64 incx, i64 ldx, Buf work, i64 batch),
     (nb, nblocks, nrhs, A, inca, lda, B, incb, ldb, C, incc, ldc, X, incx, ldx, work, batch))
#undef BLK
