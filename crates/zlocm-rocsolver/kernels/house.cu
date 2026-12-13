// Householder transformations, one problem per block: the QR, LQ, QL and RQ factorizations, their orthogonal /
// unitary factors and products, reductions to bidiagonal and tridiagonal form, the generalized eigenproblem's
// reduction, and LAPACK's auxiliaries on reflectors and rotations (larfg, larf, larft, lacgv, laswp, lasr).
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
