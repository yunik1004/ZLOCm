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
