// Factorizations and solves, one problem per block: LU (getf2, getrs), Cholesky
// (potf2, potrs) and symmetric indefinite (sytf2, lasyf) ones.
#include "lasyf.cuh"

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

// LAPACK's lasyf (b_lasyf): W n x nb, leading dimension n.
template <class T>
__device__ void lasyf(int upper, i64 n, i64 nb, Buf kbb, Buf Ab, i64 lda, Buf ipivb, Buf infob, Buf Wb, i64 batch) {
    BATCH {
        i64 kb;
        i64 info = b_lasyf(upper, n, nb, ptr<T>(Ab, bj), lda, iptr(ipivb, bj), ptr<T>(Wb, bj), &kb);
        if (TID == 0) {
            iptr(kbb, bj).set(0, kb);
            iptr(infob, bj).set(0, info);
        }
        __syncthreads();
    }
}
INST(lasyf, (int upper, i64 n, i64 nb, Buf kb, Buf A, i64 lda, Buf ipiv, Buf info, Buf W, i64 batch),
     (upper, n, nb, kb, A, lda, ipiv, info, W, batch))

// Interpret an upper factor in reverse row and column order so both forms use the lower-factor algorithm.
__device__ i64 factor_index(bool upper, i64 n, i64 i) { return upper ? n - 1 - i : i; }

template <class T> __device__ void sytrs_rhs(bool upper, i64 n, const T *A, i64 lda, Ints piv, T *b) {
    auto row = [=](i64 i) -> T & { return b[factor_index(upper, n, i)]; };
    auto elt = [=](i64 i, i64 j) {
        return A[factor_index(upper, n, i) + factor_index(upper, n, j) * lda];
    };
    for (i64 i = 0; i < n;) {
        const i64 p = piv.get(factor_index(upper, n, i));
        if (p == 0 || p > n || p < -n) return;
        if (p > 0) {
            swapv(row(i), row(factor_index(upper, n, p - 1)));
            for (i64 j = i + 1; j < n; ++j) row(j) -= elt(j, i) * row(i);
            row(i) /= elt(i, i);
            ++i;
        } else {
            if (i + 1 == n) return;
            swapv(row(i + 1), row(factor_index(upper, n, -p - 1)));
            for (i64 j = i + 2; j < n; ++j) row(j) -= elt(j, i) * row(i) + elt(j, i + 1) * row(i + 1);
            const T d12 = elt(i + 1, i);
            const T d11 = elt(i, i) / d12, d22 = elt(i + 1, i + 1) / d12;
            const T det = d11 * d22 - one<T>();
            const T b0 = row(i) / d12, b1 = row(i + 1) / d12;
            row(i) = (d22 * b0 - b1) / det;
            row(i + 1) = (d11 * b1 - b0) / det;
            i += 2;
        }
    }
    for (i64 end = n; end > 0;) {
        const i64 last = end - 1;
        const i64 p = piv.get(factor_index(upper, n, last));
        if (p == 0 || p > n || p < -n) return;
        const i64 count = p > 0 ? 1 : 2;
        if (end < count) return;
        for (i64 i = end - count; i < end; ++i)
            for (i64 j = end; j < n; ++j) row(i) -= elt(j, i) * row(j);
        swapv(row(last), row(factor_index(upper, n, (p > 0 ? p : -p) - 1)));
        end -= count;
    }
}

template <class T> __device__ void sytrs(int upper, i64 n, i64 nrhs, Buf A, i64 lda, Buf piv, Buf B, i64 ldb,
                                        i64 batch) {
    for (i64 problem = blockIdx.z; problem < batch; problem += gridDim.z) {
        const T *a = ptr<T>(A, problem);
        const Ints p = iptr(piv, problem);
        T *b = ptr<T>(B, problem);
        for (i64 rhs = (i64)blockIdx.x * NT + TID; rhs < nrhs; rhs += (i64)gridDim.x * NT)
            sytrs_rhs(upper != 0, n, a, lda, p, b + rhs * ldb);
    }
}

INST(sytrs, (int upper, i64 n, i64 nrhs, Buf A, i64 lda, Buf piv, Buf B, i64 ldb, i64 batch),
     (upper, n, nrhs, A, lda, piv, B, ldb, batch))
