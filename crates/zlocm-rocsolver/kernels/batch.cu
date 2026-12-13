// The steps of rocSOLVER's blocked factorizations over a whole batch (src/imp/bat.rs), between the cuBLAS batched
// calls that update the trailing matrices: the arrays of device pointers cuBLAS takes, the panel factorizations
// (getrf's panelLU with its row interchanges, potrf's diagonal block with chk_positive) and the triangular rank-k
// update cuBLAS has no batched form of (syrk / herk).
#include "lapack.cuh"

// out[j] = the address of element `off` of problem j's array of `b` (elements of `esize` bytes), for j < batch.
extern "C" __global__ void __launch_bounds__(NT) ptr_array(Buf b, i64 off, i64 esize, unsigned long long *out,
                                                           i64 batch) {
    for (i64 j = blockIdx.x * (i64)blockDim.x + threadIdx.x; j < batch; j += (i64)gridDim.x * blockDim.x) {
        char *base = b.arr ? ((char *const *)b.p)[j] : (char *)b.p + j * b.stride * esize;
        out[j] = (unsigned long long)(base + (b.off + off) * esize);
    }
}

// The panel of getrf at column j: LU (getf2, with partial pivoting when `pivot`) of the `rows` x jb block at (j, j),
// its pivots (global 1-based rows) into ipiv[j..j+jb), the interchanges applied to columns 0..j and j+jb..n of the
// rows, and its first zero pivot (+ j) into info when info is still 0.
template <class T>
__device__ void getrf_panel(i64 rows, i64 n, i64 jb, i64 j, Buf A, i64 lda, Buf ipiv, Buf info, int pivot,
                            i64 batch) {
    BATCH {
        T *a = ptr<T>(A, bj);
        Ints piv = iptr(ipiv, bj);
        Ints pj = piv;
        if (!pj.null()) pj.p = (char *)pj.p + j * (pj.wide ? 8 : 4);
        i64 r = b_getf2(rows, jb, a + j + j * lda, lda, pj, j, pivot);
        if (pivot) {
            b_laswp(j, a, lda, j, j + jb - 1, piv, 0, 1);
            b_laswp(n - j - jb, a + (j + jb) * lda, lda, j, j + jb - 1, piv, 0, 1);
        }
        if (TID == 0 && r > 0) {
            Ints in = iptr(info, bj);
            if (in.get(0) == 0) in.set(0, r + j);
        }
        __syncthreads();
    }
}
INST(getrf_panel, (i64 rows, i64 n, i64 jb, i64 j, Buf A, i64 lda, Buf ipiv, Buf info, int pivot, i64 batch),
     (rows, n, jb, j, A, lda, ipiv, info, pivot, batch))

// potrf's diagonal block at (j, j): potf2 of the jb x jb block, and chk_positive (its info + j into info when info
// is still 0).
template <class T> __device__ void potrf_block(int upper, i64 jb, i64 j, Buf A, i64 lda, Buf info, i64 batch) {
    BATCH {
        T *a = ptr<T>(A, bj);
        i64 r = b_potf2(upper, jb, a + j + j * lda, lda);
        if (TID == 0 && r > 0) {
            Ints in = iptr(info, bj);
            if (in.get(0) == 0) in.set(0, r + j);
        }
        __syncthreads();
    }
}
INST(potrf_block, (int upper, i64 jb, i64 j, Buf A, i64 lda, Buf info, i64 batch), (upper, jb, j, A, lda, info, batch))

// V := the unit lower trapezoidal rows x k matrix of the reflectors stored below the diagonal of A (ones on the
// diagonal, zeros above), for cuBLAS's general products.
template <class T> __device__ void unit_lower(i64 rows, i64 k, Buf A, i64 lda, Buf V, i64 ldv, i64 batch) {
    BATCH {
        const T *a = ptr<T>(A, bj);
        T *v = ptr<T>(V, bj);
        for (i64 e = TID; e < rows * k; e += NT) {
            i64 i = e % rows, c = e / rows;
            v[i + c * ldv] = i > c ? a[i + c * lda] : i == c ? one<T>() : zero<T>();
        }
    }
}
INST(unit_lower, (i64 rows, i64 k, Buf A, i64 lda, Buf V, i64 ldv, i64 batch), (rows, k, A, lda, V, ldv, batch))

// syrk / herk, beta = 1: the `upper` (or lower) triangle of the n x n C gets alpha op(A) op(A)^H added, A n x k (trans
// 'N') or k x n (trans 'C': A^H A); the diagonal stays real. Tiles of 16 x 16 in x and y, problems in z.
template <class T>
__device__ void herk(int upper, int trans, i64 n, i64 k, double alpha, Buf A, i64 lda, Buf C, i64 ldc, i64 batch) {
    typedef typename tr<T>::R R;
    i64 i = blockIdx.x * 16 + threadIdx.x, c = blockIdx.y * 16 + threadIdx.y;
    if (i >= n || c >= n || (upper ? i > c : i < c)) return;
    for (i64 bj = blockIdx.z; bj < batch; bj += gridDim.z) {
        const T *a = ptr<T>(A, bj);
        T *cc = ptr<T>(C, bj);
        T s = zero<T>();
        if (trans == 'N')
            for (i64 l = 0; l < k; l++) s += a[i + l * lda] * conj(a[c + l * lda]);
        else
            for (i64 l = 0; l < k; l++) s += conj(a[l + i * lda]) * a[l + c * lda];
        T v = cc[i + c * ldc] + s * (R)alpha;
        if (i == c) v = mk<T>(re(v));
        cc[i + c * ldc] = v;
    }
}
INST(herk, (int upper, int trans, i64 n, i64 k, double alpha, Buf A, i64 lda, Buf C, i64 ldc, i64 batch),
     (upper, trans, n, k, alpha, A, lda, C, ldc, batch))
