// Sparse refactorization on a fixed pattern (rocSOLVER's csrrf_*), real types, one block: CSR matrices with
// 0-based, sorted column indices per row (32-bit integers).
#include "lapack.cuh"

// The position of column c in the sorted entries [lo, hi) of ind, or -1.
__device__ __forceinline__ int findr(const int *ind, int lo, int hi, int c) {
    int r = lo, e = hi;
    while (r < e) {
        int mid = (r + e) / 2;
        if (ind[mid] < c) r = mid + 1;
        else e = mid;
    }
    return (r < hi && ind[r] == c) ? r : -1;
}

// T = (L - I) + U: row i of T is row i of L without its diagonal, then row i of U.
template <class T>
__device__ void sumlu(i64 n, Buf ptrLb, Buf indLb, Buf valLb, Buf ptrUb, Buf indUb, Buf valUb, Buf ptrTb, Buf indTb,
                      Buf valTb) {
    const int *pL = (const int *)ptrLb.p, *iL = (const int *)indLb.p, *pU = (const int *)ptrUb.p,
              *iU = (const int *)indUb.p;
    const T *vL = (const T *)valLb.p, *vU = (const T *)valUb.p;
    int *pT = (int *)ptrTb.p, *iT = (int *)indTb.p;
    T *vT = (T *)valTb.p;
    for (i64 i = TID; i <= n; i += NT) pT[i] = pL[i] - (int)i + pU[i];
    for (i64 i = TID; i < n; i += NT) {
        int o = pL[i] - (int)i + pU[i];
        for (int p = pL[i]; p < pL[i + 1]; p++)
            if (iL[p] < i) iT[o] = iL[p], vT[o] = vL[p], o++;
        for (int p = pU[i]; p < pU[i + 1]; p++) iT[o] = iU[p], vT[o] = vU[p], o++;
    }
}
INST_REAL(sumlu, (i64 n, Buf pL, Buf iL, Buf vL, Buf pU, Buf iU, Buf vU, Buf pT, Buf iT, Buf vT),
          (n, pL, iL, vL, pU, iU, vU, pT, iT, vT))

// L = strictly lower part of T + I, U = upper part of T (with the diagonal).
template <class T>
__device__ void splitlu(i64 n, Buf ptrTb, Buf indTb, Buf valTb, Buf ptrLb, Buf indLb, Buf valLb, Buf ptrUb, Buf indUb,
                        Buf valUb) {
    const int *pT = (const int *)ptrTb.p, *iT = (const int *)indTb.p;
    const T *vT = (const T *)valTb.p;
    int *pL = (int *)ptrLb.p, *iL = (int *)indLb.p, *pU = (int *)ptrUb.p, *iU = (int *)indUb.p;
    T *vL = (T *)valLb.p, *vU = (T *)valUb.p;
    if (TID == 0) {
        int l = 0, u = 0;
        for (i64 i = 0; i < n; i++) {
            pL[i] = l, pU[i] = u;
            for (int p = pT[i]; p < pT[i + 1]; p++) {
                if (iT[p] < i) l++;
                else u++;
            }
            l++; // the unit diagonal
        }
        pL[n] = l, pU[n] = u;
    }
    __syncthreads();
    for (i64 i = TID; i < n; i += NT) {
        int l = pL[i], u = pU[i];
        for (int p = pT[i]; p < pT[i + 1]; p++) {
            if (iT[p] < i) iL[l] = iT[p], vL[l] = vT[p], l++;
            else iU[u] = iT[p], vU[u] = vT[p], u++;
        }
        iL[l] = (int)i, vL[l] = one<T>();
    }
}
INST_REAL(splitlu, (i64 n, Buf pT, Buf iT, Buf vT, Buf pL, Buf iL, Buf vL, Buf pU, Buf iU, Buf vU),
          (n, pT, iT, vT, pL, iL, vL, pU, iU, vU))

// valT := the values of P A Q' (LU: row i is A's row pivP[i], column j A's column pivQ[j]) or of Q' A Q's lower
// triangle (Cholesky, from A's lower triangle) on T's pattern, then factorized in place: T = (L - I) + U with P A Q'
// = L U, or the lower triangle of T = L with Q' A Q = L L'. work: n integers.
template <class T>
__device__ void refact(int chol, i64 n, Buf ptrAb, Buf indAb, Buf valAb, Buf ptrTb, Buf indTb, Buf valTb, Buf pivPb,
                       Buf pivQb, Buf workb) {
    const int *pA = (const int *)ptrAb.p, *iA = (const int *)indAb.p, *pT = (const int *)ptrTb.p,
              *iT = (const int *)indTb.p, *P = (const int *)pivPb.p, *Q = (const int *)pivQb.p;
    const T *vA = (const T *)valAb.p;
    T *vT = (T *)valTb.p;
    int *qinv = (int *)workb.p;
    __shared__ T sh;
    int nnzT = pT[n];
    for (int p = TID; p < nnzT; p += NT) vT[p] = zero<T>();
    for (i64 j = TID; j < n; j += NT) qinv[Q[j]] = (int)j;
    __syncthreads();
    // scatter
    if (!chol) {
        for (i64 i = TID; i < n; i += NT) {
            int r = P[i];
            for (int p = pA[r]; p < pA[r + 1]; p++) {
                int q = findr(iT, pT[i], pT[i + 1], qinv[iA[p]]);
                if (q >= 0) vT[q] += vA[p];
            }
        }
    } else if (TID == 0) {
        for (i64 r = 0; r < n; r++)
            for (int p = pA[r]; p < pA[r + 1]; p++) {
                int c = iA[p];
                if (c > r) continue;
                int a = qinv[r], b = qinv[c];
                int i = a > b ? a : b, j = a > b ? b : a;
                int q = findr(iT, pT[i], pT[i + 1], j);
                if (q >= 0) vT[q] += vA[p];
            }
    }
    __syncthreads();
    // factorize, row by row
    for (i64 i = 0; i < n; i++) {
        int lo = pT[i], hi = pT[i + 1];
        for (int p = lo; p < hi; p++) {
            int k = iT[p];
            if (k >= i) break;
            int dk = findr(iT, pT[k], pT[k + 1], k);
            if (!chol) {
                // l = T(i, k) / U(k, k); T(i, j) -= l U(k, j) for j > k
                if (TID == 0) vT[p] = vT[p] / vT[dk];
                __syncthreads();
                T l = vT[p];
                for (int q = dk + 1 + TID; q < pT[k + 1]; q += NT) {
                    int t = findr(iT, lo, hi, iT[q]);
                    if (t >= 0) vT[t] -= l * vT[q];
                }
                __syncthreads();
            } else {
                // L(i, k) = (T(i, k) - sum_{j < k} L(i, j) L(k, j)) / L(k, k)
                T s = zero<T>();
                for (int q = pT[k] + TID; q < dk; q += NT) {
                    int t = findr(iT, lo, p, iT[q]);
                    if (t >= 0) s += vT[t] * vT[q];
                }
                s = b_sum(s);
                if (TID == 0) vT[p] = (vT[p] - s) / vT[dk];
                __syncthreads();
            }
        }
        if (chol) {
            int di = findr(iT, lo, hi, (int)i);
            T s = zero<T>();
            for (int q = lo + TID; q < di; q += NT) s += vT[q] * vT[q];
            s = b_sum(s);
            if (TID == 0 && di >= 0) vT[di] = sqrt(vT[di] - s);
            __syncthreads();
        }
    }
    (void)sh;
}
INST_REAL(refact,
          (int chol, i64 n, Buf pA, Buf iA, Buf vA, Buf pT, Buf iT, Buf vT, Buf pivP, Buf pivQ, Buf work),
          (chol, n, pA, iA, vA, pT, iT, vT, pivP, pivQ, work))

// Solves A X = B with refact's factors: X = Q U^-1 L^-1 P B (LU) or Q L^-T L^-1 Q' B (Cholesky). work: n nrhs.
template <class T>
__device__ void rfsolve(int chol, i64 n, i64 nrhs, Buf ptrTb, Buf indTb, Buf valTb, Buf pivPb, Buf pivQb, Buf Bb,
                        i64 ldb, Buf workb) {
    const int *pT = (const int *)ptrTb.p, *iT = (const int *)indTb.p, *P = (const int *)pivPb.p,
              *Q = (const int *)pivQb.p;
    const T *vT = (const T *)valTb.p;
    T *B = (T *)Bb.p, *y = (T *)workb.p;
    for (i64 e = TID; e < n * nrhs; e += NT) {
        i64 i = e % n, c = e / n;
        y[i + c * n] = B[(chol ? Q[i] : P[i]) + c * ldb];
    }
    __syncthreads();
    for (i64 c = TID; c < nrhs; c += NT) {
        T *x = y + c * n;
        // forward: L z = y (unit diagonal for LU)
        for (i64 i = 0; i < n; i++) {
            T s = x[i];
            T d = one<T>();
            for (int p = pT[i]; p < pT[i + 1]; p++) {
                int k = iT[p];
                if (k < i) s -= vT[p] * x[k];
                else if (k == i) d = vT[p];
            }
            x[i] = chol ? s / d : s;
        }
        if (!chol) {
            // backward: U w = z
            for (i64 i = n - 1; i >= 0; i--) {
                T s = x[i], d = one<T>();
                for (int p = pT[i]; p < pT[i + 1]; p++) {
                    int k = iT[p];
                    if (k > i) s -= vT[p] * x[k];
                    else if (k == i) d = vT[p];
                }
                x[i] = s / d;
            }
        } else {
            // backward: L' w = z, by the columns of L' (the rows of L)
            for (i64 i = n - 1; i >= 0; i--) {
                T d = one<T>();
                for (int p = pT[i]; p < pT[i + 1]; p++)
                    if (iT[p] == i) d = vT[p];
                x[i] = x[i] / d;
                for (int p = pT[i]; p < pT[i + 1]; p++)
                    if (iT[p] < i) x[iT[p]] -= vT[p] * x[i];
            }
        }
    }
    __syncthreads();
    for (i64 e = TID; e < n * nrhs; e += NT) {
        i64 i = e % n, c = e / n;
        B[Q[i] + c * ldb] = y[i + c * n];
    }
}
INST_REAL(rfsolve,
          (int chol, i64 n, i64 nrhs, Buf pT, Buf iT, Buf vT, Buf pivP, Buf pivQ, Buf B, i64 ldb, Buf work),
          (chol, n, nrhs, pT, iT, vT, pivP, pivQ, B, ldb, work))
