// Householder transformations, one problem per block: the QR, LQ, QL and RQ factorizations, their orthogonal /
// unitary factors and products, reductions to bidiagonal and tridiagonal form, the generalized eigenproblem's
// reduction, and LAPACK's auxiliaries on reflectors and rotations (larfg, larf, larft, larfb, labrd, latrd, lacgv,
// laswp, lasr).
#include "lapack.cuh"

// kind: 0 QR, 1 LQ, 2 QL, 3 RQ. work: max(m, n).
template <class T> __device__ void qrfac(int kind, i64 m, i64 n, Buf A, i64 lda, Buf tau, Buf work, i64 batch) {
    BATCH {
        T *a = ptr<T>(A, bj), *t = ptr<T>(tau, bj), *w = ptr<T>(work, bj);
        switch (kind) {
        case 0: b_geqr2(m, n, a, lda, t, w); break;
        case 1: b_gelq2(m, n, a, lda, t, w); break;
        case 2: b_geql2(m, n, a, lda, t, w); break;
        default: b_gerq2(m, n, a, lda, t, w); break;
        }
    }
}
INST(qrfac, (int kind, i64 m, i64 n, Buf A, i64 lda, Buf tau, Buf work, i64 batch), (kind, m, n, A, lda, tau, work, batch))

// kind: 0 org2r, 1 orgl2, 2 org2l, 3 orgbr (column-wise), 4 orgbr (row-wise), 5 orgtr (upper), 6 orgtr (lower).
template <class T> __device__ void orgq(int kind, i64 m, i64 n, i64 k, Buf A, i64 lda, Buf tau, Buf work, i64 batch) {
    BATCH {
        T *a = ptr<T>(A, bj), *t = ptr<T>(tau, bj), *w = ptr<T>(work, bj);
        switch (kind) {
        case 0: b_org2r(m, n, k, a, lda, t, w); break;
        case 1: b_orgl2(m, n, k, a, lda, t, w); break;
        case 2: b_org2l(m, n, k, a, lda, t, w); break;
        case 3: b_orgbr(true, m, n, k, a, lda, t, w); break;
        case 4: b_orgbr(false, m, n, k, a, lda, t, w); break;
        case 5: b_orgtr(true, n, a, lda, t, w); break;
        default: b_orgtr(false, n, a, lda, t, w); break;
        }
    }
}
INST(orgq, (int kind, i64 m, i64 n, i64 k, Buf A, i64 lda, Buf tau, Buf work, i64 batch),
     (kind, m, n, k, A, lda, tau, work, batch))

// kind: 0 orm2r, 1 orml2, 2 orm2l, 3 ormbr (Q), 4 ormbr (P), 5 ormtr (upper), 6 ormtr (lower).
template <class T>
__device__ void ormq(int kind, int left, int trans, i64 m, i64 n, i64 k, Buf A, i64 lda, Buf tau, Buf C, i64 ldc,
                     Buf work, i64 batch) {
    BATCH {
        T *a = ptr<T>(A, bj), *t = ptr<T>(tau, bj), *c = ptr<T>(C, bj), *w = ptr<T>(work, bj);
        char tr_ = (char)trans;
        switch (kind) {
        case 0: b_orm2r(left, tr_, m, n, k, a, lda, t, c, ldc, w); break;
        case 1: b_orml2(left, tr_, m, n, k, a, lda, t, c, ldc, w); break;
        case 2: b_orm2l(left, tr_, m, n, k, a, lda, t, c, ldc, w); break;
        case 3: b_ormbr(true, left, tr_, m, n, k, a, lda, t, c, ldc, w); break;
        case 4: b_ormbr(false, left, tr_, m, n, k, a, lda, t, c, ldc, w); break;
        case 5: b_ormtr(left, true, tr_, m, n, a, lda, t, c, ldc, w); break;
        default: b_ormtr(left, false, tr_, m, n, a, lda, t, c, ldc, w); break;
        }
    }
}
INST(ormq,
     (int kind, int left, int trans, i64 m, i64 n, i64 k, Buf A, i64 lda, Buf tau, Buf C, i64 ldc, Buf work,
      i64 batch),
     (kind, left, trans, m, n, k, A, lda, tau, C, ldc, work, batch))

template <class T>
__device__ void gebd2(i64 m, i64 n, Buf A, i64 lda, Buf D, Buf E, Buf tauq, Buf taup, Buf work, i64 batch) {
    typedef typename tr<T>::R R;
    BATCH b_gebd2(m, n, ptr<T>(A, bj), lda, ptr<R>(D, bj), ptr<R>(E, bj), ptr<T>(tauq, bj), ptr<T>(taup, bj),
                  ptr<T>(work, bj));
}
INST(gebd2, (i64 m, i64 n, Buf A, i64 lda, Buf D, Buf E, Buf tauq, Buf taup, Buf work, i64 batch),
     (m, n, A, lda, D, E, tauq, taup, work, batch))

template <class T> __device__ void sytd2(int upper, i64 n, Buf A, i64 lda, Buf D, Buf E, Buf tau, Buf work, i64 batch) {
    typedef typename tr<T>::R R;
    BATCH b_sytd2(upper, n, ptr<T>(A, bj), lda, ptr<R>(D, bj), ptr<R>(E, bj), ptr<T>(tau, bj), ptr<T>(work, bj));
}
INST(sytd2, (int upper, i64 n, Buf A, i64 lda, Buf D, Buf E, Buf tau, Buf work, i64 batch),
     (upper, n, A, lda, D, E, tau, work, batch))

template <class T> __device__ void sygs2(int itype, int upper, i64 n, Buf A, i64 lda, Buf B, i64 ldb, Buf work, i64 batch) {
    BATCH b_sygs2(itype, upper, n, ptr<T>(A, bj), lda, ptr<T>(B, bj), ldb, ptr<T>(work, bj));
}
INST(sygs2, (int itype, int upper, i64 n, Buf A, i64 lda, Buf B, i64 ldb, Buf work, i64 batch),
     (itype, upper, n, A, lda, B, ldb, work, batch))

#define A_(i, j) A[((i) - 1) + ((j) - 1) * lda]
#define X_(i, j) X[((i) - 1) + ((j) - 1) * ldx]
#define Y_(i, j) Y[((i) - 1) + ((j) - 1) * ldy]
#define W_(i, j) W[((i) - 1) + ((j) - 1) * ldw]

// LAPACK's labrd: the first nb rows and columns of A reduced to bidiagonal form, with X and Y to update the rest.
template <class T>
__device__ void labrd(i64 m, i64 n, i64 nb, Buf Ab, i64 lda, Buf Db, Buf Eb, Buf tauqb, Buf taupb, Buf Xb, i64 ldx,
                      Buf Yb, i64 ldy, i64 batch) {
    typedef typename tr<T>::R R;
    const T ONE = one<T>(), ZERO = zero<T>(), M1 = -one<T>();
    BATCH {
        T *A = ptr<T>(Ab, bj), *X = ptr<T>(Xb, bj), *Y = ptr<T>(Yb, bj), *TAUQ = ptr<T>(tauqb, bj) - 1,
          *TAUP = ptr<T>(taupb, bj) - 1;
        R *D = ptr<R>(Db, bj) - 1, *E = ptr<R>(Eb, bj) - 1;
        if (m <= 0 || n <= 0) continue;
        if (m >= n) {
            for (i64 i = 1; i <= nb; i++) {
                b_lacgv(i - 1, &Y_(i, 1), ldy);
                b_gemv('N', m - i + 1, i - 1, M1, &A_(i, 1), lda, &Y_(i, 1), ldy, ONE, &A_(i, i), 1);
                b_lacgv(i - 1, &Y_(i, 1), ldy);
                b_gemv('N', m - i + 1, i - 1, M1, &X_(i, 1), ldx, &A_(1, i), 1, ONE, &A_(i, i), 1);
                b_larfg(m - i + 1, &A_(i, i), &A_(i + 1 < m ? i + 1 : m, i), 1, &TAUQ[i]);
                R d = re(A_(i, i));
                if (TID == 0) D[i] = d;
                if (i < n) {
                    b_put(&A_(i, i), ONE);
                    b_gemv('C', m - i + 1, n - i, ONE, &A_(i, i + 1), lda, &A_(i, i), 1, ZERO, &Y_(i + 1, i), 1);
                    b_gemv('C', m - i + 1, i - 1, ONE, &A_(i, 1), lda, &A_(i, i), 1, ZERO, &Y_(1, i), 1);
                    b_gemv('N', n - i, i - 1, M1, &Y_(i + 1, 1), ldy, &Y_(1, i), 1, ONE, &Y_(i + 1, i), 1);
                    b_gemv('C', m - i + 1, i - 1, ONE, &X_(i, 1), ldx, &A_(i, i), 1, ZERO, &Y_(1, i), 1);
                    b_gemv('C', i - 1, n - i, M1, &A_(1, i + 1), lda, &Y_(1, i), 1, ONE, &Y_(i + 1, i), 1);
                    b_scal(n - i, TAUQ[i], &Y_(i + 1, i), 1);
                    b_lacgv(n - i, &A_(i, i + 1), lda);
                    b_lacgv(i, &A_(i, 1), lda);
                    b_gemv('N', n - i, i, M1, &Y_(i + 1, 1), ldy, &A_(i, 1), lda, ONE, &A_(i, i + 1), lda);
                    b_lacgv(i, &A_(i, 1), lda);
                    b_lacgv(i - 1, &X_(i, 1), ldx);
                    b_gemv('C', i - 1, n - i, M1, &A_(1, i + 1), lda, &X_(i, 1), ldx, ONE, &A_(i, i + 1), lda);
                    b_lacgv(i - 1, &X_(i, 1), ldx);
                    b_larfg(n - i, &A_(i, i + 1), &A_(i, i + 2 < n ? i + 2 : n), lda, &TAUP[i]);
                    R e = re(A_(i, i + 1));
                    if (TID == 0) E[i] = e;
                    b_put(&A_(i, i + 1), ONE);
                    b_gemv('N', m - i, n - i, ONE, &A_(i + 1, i + 1), lda, &A_(i, i + 1), lda, ZERO, &X_(i + 1, i), 1);
                    b_gemv('C', n - i, i, ONE, &Y_(i + 1, 1), ldy, &A_(i, i + 1), lda, ZERO, &X_(1, i), 1);
                    b_gemv('N', m - i, i, M1, &A_(i + 1, 1), lda, &X_(1, i), 1, ONE, &X_(i + 1, i), 1);
                    b_gemv('N', i - 1, n - i, ONE, &A_(1, i + 1), lda, &A_(i, i + 1), lda, ZERO, &X_(1, i), 1);
                    b_gemv('N', m - i, i - 1, M1, &X_(i + 1, 1), ldx, &X_(1, i), 1, ONE, &X_(i + 1, i), 1);
                    b_scal(m - i, TAUP[i], &X_(i + 1, i), 1);
                    b_lacgv(n - i, &A_(i, i + 1), lda);
                }
                __syncthreads();
            }
        } else {
            for (i64 i = 1; i <= nb; i++) {
                b_lacgv(n - i + 1, &A_(i, i), lda);
                b_lacgv(i - 1, &A_(i, 1), lda);
                b_gemv('N', n - i + 1, i - 1, M1, &Y_(i, 1), ldy, &A_(i, 1), lda, ONE, &A_(i, i), lda);
                b_lacgv(i - 1, &A_(i, 1), lda);
                b_lacgv(i - 1, &X_(i, 1), ldx);
                b_gemv('C', i - 1, n - i + 1, M1, &A_(1, i), lda, &X_(i, 1), ldx, ONE, &A_(i, i), lda);
                b_lacgv(i - 1, &X_(i, 1), ldx);
                b_larfg(n - i + 1, &A_(i, i), &A_(i, i + 1 < n ? i + 1 : n), lda, &TAUP[i]);
                R d = re(A_(i, i));
                if (TID == 0) D[i] = d;
                if (i < m) {
                    b_put(&A_(i, i), ONE);
                    b_gemv('N', m - i, n - i + 1, ONE, &A_(i + 1, i), lda, &A_(i, i), lda, ZERO, &X_(i + 1, i), 1);
                    b_gemv('C', n - i + 1, i - 1, ONE, &Y_(i, 1), ldy, &A_(i, i), lda, ZERO, &X_(1, i), 1);
                    b_gemv('N', m - i, i - 1, M1, &A_(i + 1, 1), lda, &X_(1, i), 1, ONE, &X_(i + 1, i), 1);
                    b_gemv('N', i - 1, n - i + 1, ONE, &A_(1, i), lda, &A_(i, i), lda, ZERO, &X_(1, i), 1);
                    b_gemv('N', m - i, i - 1, M1, &X_(i + 1, 1), ldx, &X_(1, i), 1, ONE, &X_(i + 1, i), 1);
                    b_scal(m - i, TAUP[i], &X_(i + 1, i), 1);
                    b_lacgv(n - i + 1, &A_(i, i), lda);
                    b_lacgv(i - 1, &Y_(i, 1), ldy);
                    b_gemv('N', m - i, i - 1, M1, &A_(i + 1, 1), lda, &Y_(i, 1), ldy, ONE, &A_(i + 1, i), 1);
                    b_lacgv(i - 1, &Y_(i, 1), ldy);
                    b_gemv('N', m - i, i, M1, &X_(i + 1, 1), ldx, &A_(1, i), 1, ONE, &A_(i + 1, i), 1);
                    b_larfg(m - i, &A_(i + 1, i), &A_(i + 2 < m ? i + 2 : m, i), 1, &TAUQ[i]);
                    R e = re(A_(i + 1, i));
                    if (TID == 0) E[i] = e;
                    b_put(&A_(i + 1, i), ONE);
                    b_gemv('C', m - i, n - i, ONE, &A_(i + 1, i + 1), lda, &A_(i + 1, i), 1, ZERO, &Y_(i + 1, i), 1);
                    b_gemv('C', m - i, i - 1, ONE, &A_(i + 1, 1), lda, &A_(i + 1, i), 1, ZERO, &Y_(1, i), 1);
                    b_gemv('N', n - i, i - 1, M1, &Y_(i + 1, 1), ldy, &Y_(1, i), 1, ONE, &Y_(i + 1, i), 1);
                    b_gemv('C', m - i, i, ONE, &X_(i + 1, 1), ldx, &A_(i + 1, i), 1, ZERO, &Y_(1, i), 1);
                    b_gemv('C', i, n - i, M1, &A_(1, i + 1), lda, &Y_(1, i), 1, ONE, &Y_(i + 1, i), 1);
                    b_scal(n - i, TAUQ[i], &Y_(i + 1, i), 1);
                } else {
                    b_lacgv(n - i + 1, &A_(i, i), lda);
                }
                __syncthreads();
            }
        }
    }
}
INST(labrd,
     (i64 m, i64 n, i64 nb, Buf A, i64 lda, Buf D, Buf E, Buf tauq, Buf taup, Buf X, i64 ldx, Buf Y, i64 ldy,
      i64 batch),
     (m, n, nb, A, lda, D, E, tauq, taup, X, ldx, Y, ldy, batch))

// LAPACK's latrd: nb rows and columns of the Hermitian A reduced to tridiagonal form, with W to update the rest.
template <class T>
__device__ void latrd(int upper, i64 n, i64 nb, Buf Ab, i64 lda, Buf Eb, Buf taub, Buf Wb, i64 ldw, i64 batch) {
    typedef typename tr<T>::R R;
    const T ONE = one<T>(), ZERO = zero<T>(), M1 = -one<T>();
    BATCH {
        T *A = ptr<T>(Ab, bj), *W = ptr<T>(Wb, bj), *TAU = ptr<T>(taub, bj) - 1;
        R *E = ptr<R>(Eb, bj) - 1;
        if (n <= 0) continue;
        if (upper) {
            for (i64 i = n; i >= n - nb + 1; i--) {
                i64 iw = i - n + nb;
                if (i < n) {
                    b_put(&A_(i, i), mk<T>(re(A_(i, i))));
                    b_lacgv(n - i, &W_(i, iw + 1), ldw);
                    b_gemv('N', i, n - i, M1, &A_(1, i + 1), lda, &W_(i, iw + 1), ldw, ONE, &A_(1, i), 1);
                    b_lacgv(n - i, &W_(i, iw + 1), ldw);
                    b_lacgv(n - i, &A_(i, i + 1), lda);
                    b_gemv('N', i, n - i, M1, &W_(1, iw + 1), ldw, &A_(i, i + 1), lda, ONE, &A_(1, i), 1);
                    b_lacgv(n - i, &A_(i, i + 1), lda);
                    b_put(&A_(i, i), mk<T>(re(A_(i, i))));
                }
                if (i > 1) {
                    b_larfg(i - 1, &A_(i - 1, i), &A_(1, i), 1, &TAU[i - 1]);
                    R e = re(A_(i - 1, i));
                    if (TID == 0) E[i - 1] = e;
                    b_put(&A_(i - 1, i), ONE);
                    b_hemv(true, i - 1, ONE, A, lda, &A_(1, i), 1, ZERO, &W_(1, iw), 1);
                    if (i < n) {
                        b_gemv('C', i - 1, n - i, ONE, &W_(1, iw + 1), ldw, &A_(1, i), 1, ZERO, &W_(i + 1, iw), 1);
                        b_gemv('N', i - 1, n - i, M1, &A_(1, i + 1), lda, &W_(i + 1, iw), 1, ONE, &W_(1, iw), 1);
                        b_gemv('C', i - 1, n - i, ONE, &A_(1, i + 1), lda, &A_(1, i), 1, ZERO, &W_(i + 1, iw), 1);
                        b_gemv('N', i - 1, n - i, M1, &W_(1, iw + 1), ldw, &W_(i + 1, iw), 1, ONE, &W_(1, iw), 1);
                    }
                    b_scal(i - 1, TAU[i - 1], &W_(1, iw), 1);
                    T alpha = mk<T>(-0.5) * TAU[i - 1] * b_dotc(i - 1, &W_(1, iw), 1, &A_(1, i), 1);
                    b_axpy(i - 1, alpha, &A_(1, i), 1, &W_(1, iw), 1);
                }
            }
        } else {
            for (i64 i = 1; i <= nb; i++) {
                b_put(&A_(i, i), mk<T>(re(A_(i, i))));
                b_lacgv(i - 1, &W_(i, 1), ldw);
                b_gemv('N', n - i + 1, i - 1, M1, &A_(i, 1), lda, &W_(i, 1), ldw, ONE, &A_(i, i), 1);
                b_lacgv(i - 1, &W_(i, 1), ldw);
                b_lacgv(i - 1, &A_(i, 1), lda);
                b_gemv('N', n - i + 1, i - 1, M1, &W_(i, 1), ldw, &A_(i, 1), lda, ONE, &A_(i, i), 1);
                b_lacgv(i - 1, &A_(i, 1), lda);
                b_put(&A_(i, i), mk<T>(re(A_(i, i))));
                if (i < n) {
                    b_larfg(n - i, &A_(i + 1, i), &A_(i + 2 < n ? i + 2 : n, i), 1, &TAU[i]);
                    R e = re(A_(i + 1, i));
                    if (TID == 0) E[i] = e;
                    b_put(&A_(i + 1, i), ONE);
                    b_hemv(false, n - i, ONE, &A_(i + 1, i + 1), lda, &A_(i + 1, i), 1, ZERO, &W_(i + 1, i), 1);
                    b_gemv('C', n - i, i - 1, ONE, &W_(i + 1, 1), ldw, &A_(i + 1, i), 1, ZERO, &W_(1, i), 1);
                    b_gemv('N', n - i, i - 1, M1, &A_(i + 1, 1), lda, &W_(1, i), 1, ONE, &W_(i + 1, i), 1);
                    b_gemv('C', n - i, i - 1, ONE, &A_(i + 1, 1), lda, &A_(i + 1, i), 1, ZERO, &W_(1, i), 1);
                    b_gemv('N', n - i, i - 1, M1, &W_(i + 1, 1), ldw, &W_(1, i), 1, ONE, &W_(i + 1, i), 1);
                    b_scal(n - i, TAU[i], &W_(i + 1, i), 1);
                    T alpha = mk<T>(-0.5) * TAU[i] * b_dotc(n - i, &W_(i + 1, i), 1, &A_(i + 1, i), 1);
                    b_axpy(n - i, alpha, &A_(i + 1, i), 1, &W_(i + 1, i), 1);
                }
            }
        }
    }
}
INST(latrd, (int upper, i64 n, i64 nb, Buf A, i64 lda, Buf E, Buf tau, Buf W, i64 ldw, i64 batch),
     (upper, n, nb, A, lda, E, tau, W, ldw, batch))

#undef A_
#undef X_
#undef Y_
#undef W_

template <class T> __device__ void larfg(i64 n, Buf alpha, Buf x, i64 incx, Buf tau, i64 batch) {
    BATCH b_larfg(n, ptr<T>(alpha, bj), ptr<T>(x, bj), incx, ptr<T>(tau, bj));
}
INST(larfg, (i64 n, Buf alpha, Buf x, i64 incx, Buf tau, i64 batch), (n, alpha, x, incx, tau, batch))

// A := H A (left) or A H, H = I - tau v v^H with v = x (incx < 0: in reverse order); work: n (left) or m.
template <class T>
__device__ void larf(int left, i64 m, i64 n, Buf x, i64 incx, Buf tau, Buf A, i64 lda, Buf work, i64 batch) {
    BATCH {
        i64 len = left ? m : n;
        T *v = ptr<T>(x, bj);
        if (incx < 0) v += (len - 1) * (-incx);
        T t = *ptr<T>(tau, bj);
        b_larf(left, m, n, v, incx, t, ptr<T>(A, bj), lda, ptr<T>(work, bj));
    }
}
INST(larf, (int left, i64 m, i64 n, Buf x, i64 incx, Buf tau, Buf A, i64 lda, Buf work, i64 batch),
     (left, m, n, x, incx, tau, A, lda, work, batch))

// Element l of reflector c of V, with the implicit unit and zeros of its storage (length n vectors, k of them); a
// row-wise V holds the reflectors conjugated (H = I - V^H T V).
template <class T>
__device__ __forceinline__ T vref(const T *V, i64 ldv, bool fwd, bool colwise, i64 n, i64 k, i64 l, i64 c) {
    i64 d = fwd ? c : n - k + c; // position of the unit
    if (l == d) return one<T>();
    if (fwd ? l < d : l > d) return zero<T>();
    return colwise ? V[l + c * ldv] : conj(V[c + l * ldv]);
}

// T of the block reflector H = H(0) ... H(k-1) (forward) or H(k-1) ... H(0) (backward) = I - V T V^H.
template <class T>
__device__ void larft(int fwd, int colwise, i64 n, i64 k, Buf Vb, i64 ldv, Buf taub, Buf Tb, i64 ldt, i64 batch) {
    BATCH {
        const T *V = ptr<T>(Vb, bj), *tau = ptr<T>(taub, bj);
        T *Tm = ptr<T>(Tb, bj);
        for (i64 s = 0; s < k; s++) {
            i64 i = fwd ? s : k - 1 - s;
            T t = tau[i];
            i64 lo = fwd ? 0 : i + 1, hi = fwd ? i : k; // rows of column i of T to fill
            // w_j = -tau v_j^H v_i, into T(j, i)
            for (i64 j = lo + TID; j < hi; j += NT) {
                T acc = zero<T>();
                for (i64 l = 0; l < n; l++) {
                    T a = vref(V, ldv, fwd, colwise, n, k, l, j), b = vref(V, ldv, fwd, colwise, n, k, l, i);
                    acc += conj(a) * b;
                }
                Tm[j + i * ldt] = t == zero<T>() ? zero<T>() : -t * acc;
            }
            __syncthreads();
            // T(lo:hi, i) := T(lo:hi, lo:hi) T(lo:hi, i), triangular (upper forward, lower backward)
            if (hi - lo <= 4 * NT) {
                T vals[4];
                for (int q = 0; q < 4; q++) {
                    i64 j = lo + q * NT + TID;
                    if (j >= hi) continue;
                    T acc = zero<T>();
                    i64 a0 = fwd ? j : lo, a1 = fwd ? hi : j + 1;
                    for (i64 l = a0; l < a1; l++) acc += Tm[j + l * ldt] * Tm[l + i * ldt];
                    vals[q] = acc;
                }
                __syncthreads();
                for (int q = 0; q < 4; q++) {
                    i64 j = lo + q * NT + TID;
                    if (j < hi) Tm[j + i * ldt] = vals[q];
                }
            } else if (TID == 0) {
                // in place, in the order that reads only rows not yet written
                for (i64 q = 0; q < hi - lo; q++) {
                    i64 j = fwd ? lo + q : hi - 1 - q;
                    T acc = zero<T>();
                    i64 a0 = fwd ? j : lo, a1 = fwd ? hi : j + 1;
                    for (i64 l = a0; l < a1; l++) acc += Tm[j + l * ldt] * Tm[l + i * ldt];
                    Tm[j + i * ldt] = acc;
                }
            }
            __syncthreads();
            if (TID == 0) Tm[i + i * ldt] = t;
            __syncthreads();
        }
    }
}
INST(larft, (int fwd, int colwise, i64 n, i64 k, Buf V, i64 ldv, Buf tau, Buf T_, i64 ldt, i64 batch),
     (fwd, colwise, n, k, V, ldv, tau, T_, ldt, batch))

// A := op(H) A (left) or A op(H), H = I - V T V^H the block reflector of larft. work: 2 k max(m, n).
template <class T>
__device__ void larfb(int left, int trans, int fwd, int colwise, i64 m, i64 n, i64 k, Buf Vb, i64 ldv, Buf Tb,
                      i64 ldt, Buf Ab, i64 lda, Buf work, i64 batch) {
    BATCH {
        const T *V = ptr<T>(Vb, bj), *Tm = ptr<T>(Tb, bj);
        T *A = ptr<T>(Ab, bj), *W1 = ptr<T>(work, bj);
        i64 nv = left ? m : n, other = left ? n : m;
        T *W2 = W1 + k * other;
        bool conjt = trans != 'N'; // op(H) = I - V op(T) V^H with op(T) = T^H
        if (left) {
            // W1 = V^H A (k x n); W2 = op(T) W1; A -= V W2
            for (i64 e = TID; e < k * n; e += NT) {
                i64 c = e % k, j = e / k;
                T s = zero<T>();
                for (i64 l = 0; l < m; l++) s += conj(vref(V, ldv, fwd, colwise, nv, k, l, c)) * A[l + j * lda];
                W1[e] = s;
            }
        } else {
            // W1 = A V (m x k); W2 = W1 op(T); A -= W2 V^H
            for (i64 e = TID; e < m * k; e += NT) {
                i64 i = e % m, c = e / m;
                T s = zero<T>();
                for (i64 l = 0; l < n; l++) s += A[i + l * lda] * vref(V, ldv, fwd, colwise, nv, k, l, c);
                W1[e] = s;
            }
        }
        __syncthreads();
        // T is upper (forward) or lower triangular
        auto tel = [&](i64 r, i64 c) -> T {
            if (fwd ? r > c : r < c) return zero<T>();
            return Tm[r + c * ldt];
        };
        if (left) {
            for (i64 e = TID; e < k * n; e += NT) {
                i64 r = e % k, j = e / k;
                T s = zero<T>();
                for (i64 c = 0; c < k; c++) s += (conjt ? conj(tel(c, r)) : tel(r, c)) * W1[c + j * k];
                W2[e] = s;
            }
            __syncthreads();
            for (i64 e = TID; e < m * n; e += NT) {
                i64 l = e % m, j = e / m;
                T s = zero<T>();
                for (i64 c = 0; c < k; c++) s += vref(V, ldv, fwd, colwise, nv, k, l, c) * W2[c + j * k];
                A[l + j * lda] -= s;
            }
        } else {
            for (i64 e = TID; e < m * k; e += NT) {
                i64 i = e % m, c = e / m;
                T s = zero<T>();
                for (i64 r = 0; r < k; r++) s += W1[i + r * m] * (conjt ? conj(tel(c, r)) : tel(r, c));
                W2[e] = s;
            }
            __syncthreads();
            for (i64 e = TID; e < m * n; e += NT) {
                i64 i = e % m, l = e / m;
                T s = zero<T>();
                for (i64 c = 0; c < k; c++) s += W2[i + c * m] * conj(vref(V, ldv, fwd, colwise, nv, k, l, c));
                A[i + l * lda] -= s;
            }
        }
        __syncthreads();
    }
}
INST(larfb,
     (int left, int trans, int fwd, int colwise, i64 m, i64 n, i64 k, Buf V, i64 ldv, Buf T_, i64 ldt, Buf A,
      i64 lda, Buf work, i64 batch),
     (left, trans, fwd, colwise, m, n, k, V, ldv, T_, ldt, A, lda, work, batch))

template <class T> __device__ void lacgv(i64 n, Buf x, i64 incx, i64 batch) {
    BATCH b_lacgv(n, ptr<T>(x, bj), incx < 0 ? -incx : incx);
}
INST(lacgv, (i64 n, Buf x, i64 incx, i64 batch), (n, x, incx, batch))

// LAPACK's laswp with 1-based k1, k2.
template <class T> __device__ void laswp(i64 n, Buf A, i64 lda, i64 k1, i64 k2, Buf ipiv, i64 incx, i64 batch) {
    BATCH b_laswp(n, ptr<T>(A, bj), lda, k1 - 1, k2 - 1, iptr(ipiv, bj), 0, incx);
}
INST(laswp, (i64 n, Buf A, i64 lda, i64 k1, i64 k2, Buf ipiv, i64 incx, i64 batch), (n, A, lda, k1, k2, ipiv, incx, batch))

// LAPACK's lasr: a sequence of plane rotations (c, s) applied to A from the left (side) or right. pivot: 0
// variable, 1 top, 2 bottom.
template <class T>
__device__ void lasr(int left, int pivot, int fwd, i64 m, i64 n, Buf Cb, Buf Sb, Buf Ab, i64 lda, i64 batch) {
    typedef typename tr<T>::R R;
    BATCH {
        const R *c = ptr<R>(Cb, bj), *s = ptr<R>(Sb, bj);
        T *A = ptr<T>(Ab, bj);
        i64 z = left ? m : n, lines = left ? n : m;
        for (i64 t = TID; t < lines; t += NT) {
            // element p of the line (a column for left, a row for right)
            auto el = [&](i64 p) -> T & { return left ? A[p + t * lda] : A[t + p * lda]; };
            for (i64 q = 0; q < z - 1; q++) {
                i64 j = fwd ? q : z - 2 - q; // rotation index
                R ct = c[j], st = s[j];
                if (ct == 1 && st == 0) continue;
                if (pivot == 0) {
                    T tmp = el(j + 1);
                    el(j + 1) = ct * tmp - st * el(j);
                    el(j) = st * tmp + ct * el(j);
                } else if (pivot == 1) {
                    T tmp = el(j + 1);
                    el(j + 1) = ct * tmp - st * el(0);
                    el(0) = st * tmp + ct * el(0);
                } else {
                    T tmp = el(j);
                    el(j) = st * el(z - 1) + ct * tmp;
                    el(z - 1) = ct * el(z - 1) - st * tmp;
                }
            }
        }
        __syncthreads();
    }
}
INST(lasr, (int left, int pivot, int fwd, i64 m, i64 n, Buf C, Buf S, Buf A, i64 lda, i64 batch),
     (left, pivot, fwd, m, n, C, S, A, lda, batch))
