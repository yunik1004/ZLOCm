// Symmetric tridiagonal eigenproblems and bidiagonal SVDs, one problem per block: implicit QL iteration (sterf,
// steqr, and stedc / stedcj / stedcx, which compute the same eigenpairs), bisection (stebz), inverse iteration
// (stein), one-sided Jacobi on the bidiagonal matrix (bdsqr, bdsvdx), and the selection of singular triplets by
// range (gesvdx).
#include "lapack.cuh"

// The next 16-byte aligned piece of `bytes` elements of type U from the work cursor p.
template <class U> __device__ __forceinline__ U *carve(char *&p, i64 count) {
    U *r = (U *)p;
    p += ((count * (i64)sizeof(U) + 15) / 16) * 16;
    return r;
}

// Eigenvalues (and, with Z, eigenvectors: Z := Z Q) of the symmetric tridiagonal (d, e) by implicit QL with
// Wilkinson shifts, sorted ascending. e: n elements (e[n-1] scratch). rot: 2 n reals. Returns info: the number of
// off-diagonal elements that did not converge.
template <class T, class R> __device__ i64 b_tql(i64 n, R *d, R *e, T *Z, i64 ldz, i64 zrows, R *rot) {
    __shared__ i64 sh[4];
    if (n <= 1) return 0;
    const R ep = eps<R>();
    i64 info = 0;
    if (TID == 0) e[n - 1] = 0;
    __syncthreads();
    for (i64 l = 0; l < n; l++) {
        i64 iter = 0;
        for (;;) {
            // thread 0 runs one sweep and records its rotations
            if (TID == 0) {
                i64 m;
                for (m = l; m < n - 1; m++) {
                    R dd = fabs(d[m]) + fabs(d[m + 1]);
                    if (fabs(e[m]) <= ep * dd || fabs(e[m]) < sfmin<R>()) break;
                }
                i64 cnt = 0, status = 0; // status: 0 converged, 1 swept, 2 failed
                if (m != l) {
                    if (iter++ >= 30 * n) {
                        status = 2;
                    } else {
                        status = 1;
                        R g = (d[l + 1] - d[l]) / (2 * e[l]);
                        R r = hypot(g, (R)1);
                        g = d[m] - d[l] + e[l] / (g + (g >= 0 ? fabs(r) : -fabs(r)));
                        R s = 1, c = 1, p = 0;
                        i64 i;
                        bool early = false;
                        for (i = m - 1; i >= l; i--) {
                            R f = s * e[i], b = c * e[i];
                            e[i + 1] = (r = hypot(f, g));
                            if (r == 0) {
                                d[i + 1] -= p;
                                e[m] = 0;
                                early = true;
                                break;
                            }
                            s = f / r;
                            c = g / r;
                            g = d[i + 1] - p;
                            r = (d[i] - g) * s + 2 * c * b;
                            d[i + 1] = g + (p = s * r);
                            g = c * r - b;
                            rot[2 * cnt] = c;
                            rot[2 * cnt + 1] = s;
                            cnt++;
                        }
                        if (!early) {
                            d[l] -= p;
                            e[l] = g;
                            e[m] = 0;
                        }
                    }
                }
                sh[0] = m;
                sh[1] = cnt;
                sh[2] = status;
                sh[3] = iter;
            }
            __syncthreads();
            i64 m = sh[0], cnt = sh[1], status = sh[2];
            iter = sh[3];
            __syncthreads();
            if (status == 0) break;
            if (status == 2) {
                for (i64 i = 0; i < n - 1; i++)
                    if (e[i] != 0) info++;
                __syncthreads();
                return info;
            }
            if (Z)
                for (i64 k = TID; k < zrows; k += NT) {
                    for (i64 q = 0; q < cnt; q++) {
                        i64 i = m - 1 - q;
                        R c = rot[2 * q], s = rot[2 * q + 1];
                        T f = Z[k + (i + 1) * ldz];
                        Z[k + (i + 1) * ldz] = s * Z[k + i * ldz] + c * f;
                        Z[k + i * ldz] = c * Z[k + i * ldz] - s * f;
                    }
                }
            __syncthreads();
        }
    }
    // selection sort, ascending
    for (i64 i = 0; i < n - 1; i++) {
        if (TID == 0) {
            i64 k = i;
            for (i64 j = i + 1; j < n; j++)
                if (d[j] < d[k]) k = j;
            sh[0] = k;
            if (k != i) {
                R t = d[i];
                d[i] = d[k];
                d[k] = t;
            }
        }
        __syncthreads();
        i64 k = sh[0];
        __syncthreads();
        if (k != i && Z)
            for (i64 r = TID; r < zrows; r += NT) swapv(Z[r + i * ldz], Z[r + k * ldz]);
        __syncthreads();
    }
    return 0;
}

// Real only: eigenvalues of the tridiagonal (D, E) into D. work: 3 n reals.
template <class T> __device__ void sterf(i64 n, Buf D, Buf E, Buf info, Buf work, i64 batch) {
    typedef typename tr<T>::R R;
    BATCH {
        R *d = ptr<R>(D, bj), *e = ptr<R>(E, bj), *w = ptr<R>(work, bj);
        for (i64 i = TID; i < n - 1; i += NT) w[i] = e[i];
        __syncthreads();
        i64 r = b_tql<T, R>(n, d, w, (T *)nullptr, 0, 0, w + n);
        for (i64 i = TID; i < n - 1; i += NT) e[i] = w[i];
        if (TID == 0 && info.p) iptr(info, bj).set(0, r);
        __syncthreads();
    }
}
INST_REAL(sterf, (i64 n, Buf D, Buf E, Buf info, Buf work, i64 batch), (n, D, E, info, work, batch))

// evect: 0 none, 1 C := C Q (C holds the matrix reduced to tridiagonal form), 2 C := Q. work: 3 n reals.
template <class T>
__device__ void steqr(int evect, i64 n, Buf D, Buf E, Buf Cb, i64 ldc, Buf info, Buf work, i64 batch) {
    typedef typename tr<T>::R R;
    BATCH {
        R *d = ptr<R>(D, bj), *e = ptr<R>(E, bj), *w = ptr<R>(work, bj);
        T *C = evect ? ptr<T>(Cb, bj) : nullptr;
        if (evect == 2)
            for (i64 x = TID; x < n * n; x += NT) C[x % n + (x / n) * ldc] = x % n == x / n ? one<T>() : zero<T>();
        for (i64 i = TID; i < n - 1; i += NT) w[i] = e[i];
        __syncthreads();
        i64 r = b_tql<T, R>(n, d, w, C, ldc, n, w + n);
        for (i64 i = TID; i < n - 1; i += NT) e[i] = w[i];
        if (TID == 0 && info.p) iptr(info, bj).set(0, r);
        __syncthreads();
    }
}
INST(steqr, (int evect, i64 n, Buf D, Buf E, Buf C, i64 ldc, Buf info, Buf work, i64 batch),
     (evect, n, D, E, C, ldc, info, work, batch))

// stedcx: the eigenpairs of steqr, then those in range (erange 0 all, 1 (vl, vu], 2 il..iu) moved to the front:
// nev, W (ascending) and the first nev columns of C. work: 3 n reals.
template <class T>
__device__ void stedcx(int evect, int erange, i64 n, double vl, double vu, i64 il, i64 iu, Buf D, Buf E, Buf nevb,
                       Buf Wb, Buf Cb, i64 ldc, Buf info, Buf work, i64 batch) {
    typedef typename tr<T>::R R;
    __shared__ i64 shn;
    BATCH {
        R *d = ptr<R>(D, bj), *e = ptr<R>(E, bj), *w = ptr<R>(work, bj), *W = ptr<R>(Wb, bj);
        T *C = evect ? ptr<T>(Cb, bj) : nullptr;
        if (evect == 2)
            for (i64 x = TID; x < n * n; x += NT) C[x % n + (x / n) * ldc] = x % n == x / n ? one<T>() : zero<T>();
        for (i64 i = TID; i < n - 1; i += NT) w[i] = e[i];
        __syncthreads();
        i64 r = b_tql<T, R>(n, d, w, C, ldc, n, w + n);
        if (TID == 0) {
            i64 out = 0;
            for (i64 j = 0; j < n; j++) {
                bool keep = erange == 0 || (erange == 1 && d[j] > (R)vl && d[j] <= (R)vu) ||
                            (erange == 2 && j + 1 >= il && j + 1 <= iu);
                if (keep) {
                    W[out] = d[j];
                    w[out] = (R)j; // source column
                    out++;
                }
            }
            shn = out;
            iptr(nevb, bj).set(0, out);
            if (info.p) iptr(info, bj).set(0, r);
        }
        __syncthreads();
        i64 nev = shn;
        // compact the kept columns (sources are increasing, so moving left in order is safe per row)
        if (C)
            for (i64 row = TID; row < n; row += NT)
                for (i64 j = 0; j < nev; j++) {
                    i64 src = (i64)w[j];
                    if (src != j) C[row + j * ldc] = C[row + src * ldc];
                }
        __syncthreads();
    }
}
INST(stedcx,
     (int evect, int erange, i64 n, double vl, double vu, i64 il, i64 iu, Buf D, Buf E, Buf nev, Buf W, Buf C,
      i64 ldc, Buf info, Buf work, i64 batch),
     (evect, erange, n, vl, vu, il, iu, D, E, nev, W, C, ldc, info, work, batch))

// The number of eigenvalues of the tridiagonal block (d, e2 = e^2) of order bn below x (Sturm count).
template <class R> __device__ i64 sturm(i64 bn, const R *d, const R *e2, R x, R pivmin) {
    i64 cnt = 0;
    R q = d[0] - x;
    if (fabs(q) < pivmin) q = -pivmin;
    if (q < 0) cnt++;
    for (i64 i = 1; i < bn; i++) {
        q = d[i] - x - e2[i - 1] / q;
        if (fabs(q) < pivmin) q = -pivmin;
        if (q < 0) cnt++;
    }
    return cnt;
}

// stebz: eigenvalues by bisection. erange 0 all, 1 (vl, vu], 2 il..iu; eorder 0 by block, 1 entire. work: 4 n
// reals and 4 n i64.
template <class T>
__device__ void stebz(int erange, int eorder, i64 n, double vl, double vu, i64 il, i64 iu, double abstol, Buf Db,
                      Buf Eb, Buf nevb, Buf nsplitb, Buf Wb, Buf iblockb, Buf isplitb, Buf infob, Buf work,
                      i64 batch) {
    typedef typename tr<T>::R R;
    __shared__ i64 shv[2];
    BATCH {
        const R *d = ptr<R>(Db, bj), *e = ptr<R>(Eb, bj);
        R *W = ptr<R>(Wb, bj);
        char *cur = ptr<char>(work, bj);
        R *e2 = carve<R>(cur, n), *lam = carve<R>(cur, n);
        i64 *blk = carve<i64>(cur, n), *first = carve<i64>(cur, n + 1), *rank = carve<i64>(cur, n),
            *ok = carve<i64>(cur, n);
        Ints iblock = iptr(iblockb, bj), isplit = iptr(isplitb, bj);
        const R ulp = 2 * eps<R>(), safmn = sfmin<R>();
        // splitting and Gershgorin bounds
        if (TID == 0) {
            i64 nb = 0;
            first[0] = 0;
            for (i64 j = 1; j < n; j++) {
                R t = e[j - 1] * e[j - 1];
                if (fabs(d[j] * d[j - 1]) * ulp * ulp + safmn > t) {
                    e2[j - 1] = 0;
                    isplit.set(nb, j);
                    first[++nb] = j;
                } else {
                    e2[j - 1] = t;
                }
            }
            if (n > 0) {
                isplit.set(nb, n);
                first[++nb] = n;
            }
            shv[0] = nb;
            iptr(nsplitb, bj).set(0, nb);
        }
        __syncthreads();
        i64 nblocks = shv[0];
        R pivmin = 1, tnorm = 0;
        for (i64 j = 0; j + 1 < n; j++) pivmin = fmax(pivmin, e2[j]);
        pivmin *= safmn;
        for (i64 j = 0; j < n; j++) {
            R a = fabs(d[j]) + (j > 0 ? fabs(e[j - 1]) : 0) + (j + 1 < n ? fabs(e[j]) : 0);
            tnorm = fmax(tnorm, a);
        }
        R atol = abstol < 0 ? ulp / 2 * tnorm : abstol == 0 ? 2 * safmn : (R)abstol;
        // every eigenvalue of every block: thread per global index
        for (i64 g = TID; g < n; g += NT) {
            i64 b = 0;
            while (first[b + 1] <= g) b++;
            i64 b0 = first[b], bn = first[b + 1] - b0, j = g - b0;
            R lo = d[b0], hi = d[b0];
            for (i64 i = 0; i < bn; i++) {
                R r = (i > 0 ? sqrt(e2[b0 + i - 1]) : 0) + (i + 1 < bn ? sqrt(e2[b0 + i]) : 0);
                lo = fmin(lo, d[b0 + i] - r);
                hi = fmax(hi, d[b0 + i] + r);
            }
            R bnorm = fmax(fabs(lo), fabs(hi));
            lo -= bnorm * ulp * bn * 2 + 4 * pivmin;
            hi += bnorm * ulp * bn * 2 + 4 * pivmin;
            i64 it = 0;
            bool conv = false;
            for (; it < 300; it++) {
                R tol = fmax(atol, fmax(ulp * fmax(fabs(lo), fabs(hi)), pivmin));
                if (hi - lo <= tol) {
                    conv = true;
                    break;
                }
                R mid = lo + (hi - lo) / 2;
                if (sturm(bn, d + b0, e2 + b0, mid, pivmin) > j)
                    hi = mid;
                else
                    lo = mid;
            }
            lam[g] = lo + (hi - lo) / 2;
            blk[g] = b;
            ok[g] = conv;
        }
        __syncthreads();
        // global ranks (ascending; ties by index)
        for (i64 g = TID; g < n; g += NT) {
            i64 r = 0;
            for (i64 h = 0; h < n; h++)
                if (lam[h] < lam[g] || (lam[h] == lam[g] && h < g)) r++;
            rank[g] = r;
        }
        __syncthreads();
        if (TID == 0) {
            // selection, in block order or rank order
            i64 nev = 0;
            bool fail = false;
            for (i64 q = 0; q < n; q++) {
                i64 g = q;
                if (eorder == 1)
                    for (g = 0; g < n && rank[g] != q; g++) {}
                R x = lam[g];
                bool keep = erange == 0 || (erange == 1 && x > (R)vl && x <= (R)vu) ||
                            (erange == 2 && rank[g] + 1 >= il && rank[g] + 1 <= iu);
                if (!keep) continue;
                W[nev] = x;
                iblock.set(nev, ok[g] ? blk[g] + 1 : -(blk[g] + 1));
                if (!ok[g]) fail = true;
                nev++;
            }
            iptr(nevb, bj).set(0, nev);
            if (infob.p) iptr(infob, bj).set(0, fail ? 1 : 0);
        }
        __syncthreads();
        (void)nblocks;
    }
}
INST_REAL(stebz,
          (int erange, int eorder, i64 n, double vl, double vu, i64 il, i64 iu, double abstol, Buf D, Buf E, Buf nev,
           Buf nsplit, Buf W, Buf iblock, Buf isplit, Buf info, Buf work, i64 batch),
          (erange, eorder, n, vl, vu, il, iu, abstol, D, E, nev, nsplit, W, iblock, isplit, info, work, batch))

// stein: eigenvectors of the given eigenvalues by inverse iteration, orthogonalized within clusters of a block.
// work: 7 n reals.
template <class T>
__device__ void stein(i64 n, Buf Db, Buf Eb, Buf nevb, Buf Wb, Buf iblockb, Buf isplitb, Buf Zb, i64 ldz, Buf ifailb,
                      Buf infob, Buf work, i64 batch) {
    typedef typename tr<T>::R R;
    __shared__ R shx[2];
    BATCH {
        const R *d = ptr<R>(Db, bj), *e = ptr<R>(Eb, bj), *W = ptr<R>(Wb, bj);
        T *Z = ptr<T>(Zb, bj);
        R *wk = ptr<R>(work, bj);
        R *x = wk, *u0 = wk + n, *u1 = wk + 2 * n, *u2 = wk + 3 * n, *lm = wk + 4 * n, *sw = wk + 5 * n;
        Ints iblock = iptr(iblockb, bj), isplit = iptr(isplitb, bj), ifail = iptr(ifailb, bj);
        i64 nev = iptr(nevb, bj).get(0);
        const R ep = eps<R>();
        i64 gpind = 0; // first vector of the current cluster
        R xjm = 0;
        for (i64 j = 0; j < nev; j++) {
            i64 b = iblock.get(j);
            b = (b < 0 ? -b : b) - 1;
            i64 b1 = b == 0 ? 0 : isplit.get(b - 1), bn = isplit.get(b) - b1;
            R onenrm = 0;
            for (i64 i = b1; i < b1 + bn; i++) {
                R a = fabs(d[i]) + (i > b1 ? fabs(e[i - 1]) : 0) + (i + 1 < b1 + bn ? fabs(e[i]) : 0);
                onenrm = fmax(onenrm, a);
            }
            R ortol = (R)1e-3 * onenrm, pertol = 10 * ep * fmax(onenrm, (R)1);
            R xj = W[j];
            bool newblock = j == 0 || (iblock.get(j - 1) < 0 ? -iblock.get(j - 1) : iblock.get(j - 1)) - 1 != b;
            if (newblock) {
                gpind = j;
            } else {
                if (fabs(xj - xjm) < pertol) xj = xjm + pertol;
                if (fabs(xj - xjm) > ortol) gpind = j;
            }
            xjm = xj;
            for (i64 r = TID; r < n; r += NT) Z[r + j * ldz] = zero<T>();
            __syncthreads();
            if (bn == 1) {
                if (TID == 0) Z[b1 + j * ldz] = one<T>();
                __syncthreads();
                continue;
            }
            // factor T - xj I with partial pivoting (thread 0)
            if (TID == 0) {
                R ca = d[b1] - xj, cb = e[b1], cd = 0;
                for (i64 i = 0; i < bn - 1; i++) {
                    R c = e[b1 + i], an = d[b1 + i + 1] - xj, bnx = i + 1 < bn - 1 ? e[b1 + i + 1] : 0;
                    if (fabs(ca) >= fabs(c)) {
                        u0[i] = ca, u1[i] = cb, u2[i] = cd;
                        R l = ca == 0 ? 0 : c / ca;
                        lm[i] = l, sw[i] = 0;
                        ca = an - l * cb, cb = bnx - l * cd, cd = 0;
                    } else {
                        u0[i] = c, u1[i] = an, u2[i] = bnx;
                        R l = ca / c;
                        lm[i] = l, sw[i] = 1;
                        R na = cb - l * an, nb = cd - l * bnx;
                        ca = na, cb = nb, cd = 0;
                    }
                }
                u0[bn - 1] = ca;
                R tiny = pertol * ep + sfmin<R>();
                for (i64 i = 0; i < bn; i++)
                    if (fabs(u0[i]) < tiny) u0[i] = u0[i] < 0 ? -tiny : tiny;
                // a fixed pseudo-random start
                unsigned s = 12345u + (unsigned)j * 2654435761u;
                for (i64 i = 0; i < bn; i++) {
                    s = s * 1664525u + 1013904223u;
                    x[i] = (R)((s >> 8) & 0xffff) / 65536 * 2 - 1;
                }
            }
            __syncthreads();
            for (int it = 0; it < 4; it++) {
                if (TID == 0) {
                    for (i64 i = 0; i < bn - 1; i++) {
                        if (sw[i] != 0) {
                            R t = x[i];
                            x[i] = x[i + 1];
                            x[i + 1] = t;
                        }
                        x[i + 1] -= lm[i] * x[i];
                    }
                    for (i64 i = bn - 1; i >= 0; i--) {
                        R v = x[i];
                        if (i + 1 < bn) v -= u1[i] * x[i + 1];
                        if (i + 2 < bn) v -= u2[i] * x[i + 2];
                        x[i] = v / u0[i];
                    }
                    R mx = 0;
                    for (i64 i = 0; i < bn; i++) mx = fmax(mx, fabs(x[i]));
                    if (mx > 0)
                        for (i64 i = 0; i < bn; i++) x[i] /= mx;
                }
                __syncthreads();
                // orthogonalize against the cluster's previous vectors (real Z entries in rows b1 ..)
                for (i64 k = gpind; k < j; k++) {
                    R s = 0;
                    for (i64 i = TID; i < bn; i += NT) s += re(Z[b1 + i + k * ldz]) * x[i];
                    s = b_sum(s);
                    for (i64 i = TID; i < bn; i += NT) x[i] -= s * re(Z[b1 + i + k * ldz]);
                    __syncthreads();
                }
            }
            // normalize, largest component positive
            R s2 = 0, mx = 0;
            for (i64 i = TID; i < bn; i += NT) s2 += x[i] * x[i];
            s2 = b_sum(s2);
            if (TID == 0) {
                i64 jm = 0;
                for (i64 i = 0; i < bn; i++)
                    if (fabs(x[i]) > fabs(x[jm])) jm = i;
                mx = x[jm];
                shx[0] = (mx < 0 ? -1 : 1) / sqrt(s2);
            }
            __syncthreads();
            R scl = shx[0];
            for (i64 i = TID; i < bn; i += NT) Z[b1 + i + j * ldz] = mk<T>(x[i] * scl);
            __syncthreads();
        }
        for (i64 i = TID; i < n; i += NT) ifail.set(i, 0);
        if (TID == 0 && infob.p) iptr(infob, bj).set(0, 0);
        __syncthreads();
    }
}
INST(stein,
     (i64 n, Buf D, Buf E, Buf nev, Buf W, Buf iblock, Buf isplit, Buf Z, i64 ldz, Buf ifail, Buf info, Buf work,
      i64 batch),
     (n, D, E, nev, W, iblock, isplit, Z, ldz, ifail, info, work, batch))

// The SVD B = Q S P^T of the n x n bidiagonal (d, e) by one-sided Jacobi: S descending into s, Q and P (n x n,
// leading dimension n) into q and p. g: n * n scratch. Returns the sweeps' convergence (0) or 1.
template <class R> __device__ i64 b_bdsvd(bool upper, i64 n, const R *d, const R *e, R *s, R *q, R *p, R *g, i64 *perm) {
    __shared__ R sh[3];
    for (i64 x = TID; x < n * n; x += NT) {
        i64 i = x % n, j = x / n;
        R v = 0;
        if (i == j) v = d[i];
        else if (upper && j == i + 1) v = e[i];
        else if (!upper && i == j + 1) v = e[j];
        g[x] = v;
        p[x] = i == j ? 1 : 0;
    }
    __syncthreads();
    const R tol = eps<R>() * 2;
    i64 info = 1;
    for (int sweep = 0; sweep < 60; sweep++) {
        bool rotated = false;
        for (i64 a = 0; a < n - 1; a++)
            for (i64 b = a + 1; b < n; b++) {
                R al = 0, be = 0, ga = 0;
                for (i64 r = TID; r < n; r += NT) {
                    R ga_ = g[r + a * n], gb = g[r + b * n];
                    al += ga_ * ga_, be += gb * gb, ga += ga_ * gb;
                }
                al = b_sum(al), be = b_sum(be), ga = b_sum(ga);
                if (fabs(ga) <= tol * sqrt(al * be) || ga == 0) continue;
                rotated = true;
                R zeta = (be - al) / (2 * ga);
                R t = (zeta >= 0 ? 1 : -1) / (fabs(zeta) + sqrt(1 + zeta * zeta));
                R c = 1 / sqrt(1 + t * t), sn = c * t;
                for (i64 r = TID; r < n; r += NT) {
                    R x = g[r + a * n], y = g[r + b * n];
                    g[r + a * n] = c * x - sn * y;
                    g[r + b * n] = sn * x + c * y;
                    x = p[r + a * n], y = p[r + b * n];
                    p[r + a * n] = c * x - sn * y;
                    p[r + b * n] = sn * x + c * y;
                }
                __syncthreads();
            }
        if (!rotated) {
            info = 0;
            break;
        }
    }
    // singular values and their order
    for (i64 j = TID; j < n; j += NT) {
        R t = 0;
        for (i64 r = 0; r < n; r++) t += g[r + j * n] * g[r + j * n];
        s[j] = sqrt(t);
    }
    __syncthreads();
    if (TID == 0) {
        for (i64 j = 0; j < n; j++) perm[j] = j;
        for (i64 i = 0; i < n; i++) {
            i64 k = i;
            for (i64 j = i + 1; j < n; j++)
                if (s[perm[j]] > s[perm[k]]) k = j;
            i64 t = perm[i];
            perm[i] = perm[k];
            perm[k] = t;
        }
    }
    __syncthreads();
    // Q columns: g_j / s_j, zero singular values completed to an orthonormal basis
    R smax = 0;
    for (i64 j = 0; j < n; j++) smax = fmax(smax, s[j]);
    R small = smax * n * eps<R>();
    for (i64 jj = 0; jj < n; jj++) {
        i64 j = perm[jj];
        if (s[j] > small && s[j] > 0) {
            for (i64 r = TID; r < n; r += NT) q[r + jj * n] = g[r + j * n] / s[j];
            __syncthreads();
        } else {
            for (i64 cand = 0; cand < n; cand++) {
                for (i64 r = TID; r < n; r += NT) q[r + jj * n] = r == cand ? 1 : 0;
                __syncthreads();
                for (int pass = 0; pass < 2; pass++)
                    for (i64 k = 0; k < jj; k++) {
                        R dot = 0;
                        for (i64 r = TID; r < n; r += NT) dot += q[r + k * n] * q[r + jj * n];
                        dot = b_sum(dot);
                        for (i64 r = TID; r < n; r += NT) q[r + jj * n] -= dot * q[r + k * n];
                        __syncthreads();
                    }
                R nr = 0;
                for (i64 r = TID; r < n; r += NT) nr += q[r + jj * n] * q[r + jj * n];
                nr = sqrt(b_sum(nr));
                if (nr > (R)0.5) {
                    for (i64 r = TID; r < n; r += NT) q[r + jj * n] /= nr;
                    __syncthreads();
                    break;
                }
            }
        }
    }
    // P columns in the same order, then s
    for (i64 x = TID; x < n * n; x += NT) g[x] = p[x];
    __syncthreads();
    for (i64 x = TID; x < n * n; x += NT) p[x] = g[x % n + perm[x / n] * n];
    __syncthreads();
    for (i64 j = TID; j < n; j += NT) g[j] = s[perm[j]];
    __syncthreads();
    for (i64 j = TID; j < n; j += NT) s[j] = g[j] < small ? (g[j] < 0 ? 0 : g[j]) : g[j];
    __syncthreads();
    (void)sh;
    return info;
}

// bdsqr: D := singular values (descending), V := P^T V (n x nv), U := U Q (nu x n), C := Q^T C (n x nc).
// work: 4 n^2 + n reals, n i64, and max(nv, nu, nc) n elements.
template <class T>
__device__ void bdsqr(int upper, i64 n, i64 nv, i64 nu, i64 nc, Buf Db, Buf Eb, Buf Vb, i64 ldv, Buf Ub, i64 ldu,
                      Buf Cb, i64 ldc, Buf infob, Buf work, i64 batch) {
    typedef typename tr<T>::R R;
    BATCH {
        R *d = ptr<R>(Db, bj), *e = ptr<R>(Eb, bj);
        char *cur = ptr<char>(work, bj);
        R *s = carve<R>(cur, n), *q = carve<R>(cur, n * n), *p = carve<R>(cur, n * n), *g = carve<R>(cur, n * n);
        i64 *perm = carve<i64>(cur, n);
        i64 mx = nv > nu ? nv : nu;
        mx = mx > nc ? mx : nc;
        T *tmp = carve<T>(cur, mx * n);
        i64 info = b_bdsvd<R>(upper, n, d, e, s, q, p, g, perm);
        if (nv > 0) {
            T *V = ptr<T>(Vb, bj);
            for (i64 x = TID; x < n * nv; x += NT) {
                i64 i = x % n, c = x / n;
                T acc = zero<T>();
                for (i64 k = 0; k < n; k++) acc += p[k + i * n] * V[k + c * ldv];
                tmp[x] = acc;
            }
            __syncthreads();
            for (i64 x = TID; x < n * nv; x += NT) V[x % n + (x / n) * ldv] = tmp[x];
            __syncthreads();
        }
        if (nu > 0) {
            T *U = ptr<T>(Ub, bj);
            for (i64 x = TID; x < nu * n; x += NT) {
                i64 r = x % nu, j = x / nu;
                T acc = zero<T>();
                for (i64 k = 0; k < n; k++) acc += U[r + k * ldu] * q[k + j * n];
                tmp[x] = acc;
            }
            __syncthreads();
            for (i64 x = TID; x < nu * n; x += NT) U[x % nu + (x / nu) * ldu] = tmp[x];
            __syncthreads();
        }
        if (nc > 0) {
            T *C = ptr<T>(Cb, bj);
            for (i64 x = TID; x < n * nc; x += NT) {
                i64 i = x % n, c = x / n;
                T acc = zero<T>();
                for (i64 k = 0; k < n; k++) acc += q[k + i * n] * C[k + c * ldc];
                tmp[x] = acc;
            }
            __syncthreads();
            for (i64 x = TID; x < n * nc; x += NT) C[x % n + (x / n) * ldc] = tmp[x];
            __syncthreads();
        }
        for (i64 j = TID; j < n; j += NT) d[j] = s[j];
        for (i64 j = TID; j < n - 1; j += NT) e[j] = 0;
        if (TID == 0 && infob.p) iptr(infob, bj).set(0, info ? n - 1 : 0);
        __syncthreads();
    }
}
INST(bdsqr,
     (int upper, i64 n, i64 nv, i64 nu, i64 nc, Buf D, Buf E, Buf V, i64 ldv, Buf U, i64 ldu, Buf C, i64 ldc,
      Buf info, Buf work, i64 batch),
     (upper, n, nv, nu, nc, D, E, V, ldv, U, ldu, C, ldc, info, work, batch))

// bdsvdx: srange 0 all, 1 [vl, vu), 2 il..iu (descending order). Z (2n x nsv): U above V. work: 4 n^2 + n reals
// and n i64.
template <class T>
__device__ void bdsvdx(int upper, int vect, int srange, i64 n, double vl, double vu, i64 il, i64 iu, Buf Db, Buf Eb,
                       Buf nsvb, Buf Sb, Buf Zb, i64 ldz, Buf ifailb, Buf infob, Buf work, i64 batch) {
    typedef typename tr<T>::R R;
    __shared__ i64 shn;
    BATCH {
        const R *d = ptr<R>(Db, bj), *e = ptr<R>(Eb, bj);
        R *S = ptr<R>(Sb, bj);
        char *cur = ptr<char>(work, bj);
        R *s = carve<R>(cur, n), *q = carve<R>(cur, n * n), *p = carve<R>(cur, n * n), *g = carve<R>(cur, n * n);
        i64 *perm = carve<i64>(cur, n);
        i64 info = b_bdsvd<R>(upper, n, d, e, s, q, p, g, perm);
        if (TID == 0) {
            i64 out = 0;
            for (i64 j = 0; j < n; j++) {
                bool keep = srange == 0 || (srange == 1 && s[j] >= (R)vl && s[j] < (R)vu) ||
                            (srange == 2 && j + 1 >= il && j + 1 <= iu);
                if (keep) {
                    S[out] = s[j];
                    perm[out] = j;
                    out++;
                }
            }
            shn = out;
            iptr(nsvb, bj).set(0, out);
            if (infob.p) iptr(infob, bj).set(0, info);
        }
        __syncthreads();
        i64 nsv = shn;
        if (vect) {
            T *Z = ptr<T>(Zb, bj);
            for (i64 x = TID; x < 2 * n * nsv; x += NT) {
                i64 r = x % (2 * n), c = x / (2 * n);
                i64 src = perm[c];
                Z[r + c * ldz] = mk<T>(r < n ? q[r + src * n] : p[(r - n) + src * n]);
            }
            Ints ifail = iptr(ifailb, bj);
            if (!ifail.null())
                for (i64 i = TID; i < n; i += NT) ifail.set(i, 0);
        }
        __syncthreads();
    }
}
INST_REAL(bdsvdx,
          (int upper, int vect, int srange, i64 n, double vl, double vu, i64 il, i64 iu, Buf D, Buf E, Buf nsv, Buf S,
           Buf Z, i64 ldz, Buf ifail, Buf info, Buf work, i64 batch),
          (upper, vect, srange, n, vl, vu, il, iu, D, E, nsv, S, Z, ldz, ifail, info, work, batch))

// gesvdx's selection from a full SVD: s (k values, descending), Uf (m x k, ld m), VTf (k x n, ld k) into nsv, S,
// U (m x nsv), V (nsv x n; transposed when notransv: n x nsv) and ifail. srange 0 all, 1 [vl, vu), 2 il..iu.
template <class T>
__device__ void svdselect(int srange, i64 m, i64 n, i64 k, double vl, double vu, i64 il, i64 iu, Buf sfb, Buf Ufb,
                          Buf VTfb, Buf nsvb, Buf Sb, Buf Ub, i64 ldu, Buf Vb, i64 ldv, int notransv, Buf ifailb,
                          i64 batch) {
    typedef typename tr<T>::R R;
    __shared__ i64 lo_hi[2];
    BATCH {
        const R *sf = ptr<R>(sfb, bj);
        const T *Uf = ptr<T>(Ufb, bj), *VTf = ptr<T>(VTfb, bj);
        R *S = ptr<R>(Sb, bj);
        if (TID == 0) {
            i64 a = 0, b = 0; // kept: a .. b-1 (contiguous, as s is sorted)
            if (srange == 0) {
                a = 0, b = k;
            } else if (srange == 2) {
                a = il - 1, b = iu;
            } else {
                a = k, b = k;
                for (i64 j = 0; j < k; j++)
                    if (sf[j] >= (R)vl && sf[j] < (R)vu) {
                        if (a == k) a = j;
                        b = j + 1;
                    }
                if (a == k) a = b = 0;
            }
            lo_hi[0] = a, lo_hi[1] = b;
            iptr(nsvb, bj).set(0, b - a);
        }
        __syncthreads();
        i64 a = lo_hi[0], nsv = lo_hi[1] - lo_hi[0];
        for (i64 j = TID; j < nsv; j += NT) S[j] = sf[a + j];
        if (Ub.p) {
            T *U = ptr<T>(Ub, bj);
            for (i64 x = TID; x < m * nsv; x += NT) U[x % m + (x / m) * ldu] = Uf[x % m + (a + x / m) * m];
        }
        if (Vb.p) {
            T *V = ptr<T>(Vb, bj);
            for (i64 x = TID; x < nsv * n; x += NT) {
                i64 r = x % nsv, c = x / nsv;
                T v = VTf[(a + r) + c * k];
                if (notransv)
                    V[c + r * ldv] = conj(v);
                else
                    V[r + c * ldv] = v;
            }
        }
        Ints ifail = iptr(ifailb, bj);
        if (!ifail.null())
            for (i64 i = TID; i < k; i += NT) ifail.set(i, 0);
        __syncthreads();
    }
}
INST(svdselect,
     (int srange, i64 m, i64 n, i64 k, double vl, double vu, i64 il, i64 iu, Buf sf, Buf Uf, Buf VTf, Buf nsv, Buf S,
      Buf U, i64 ldu, Buf V, i64 ldv, int notransv, Buf ifail, i64 batch),
     (srange, m, n, k, vl, vu, il, iu, sf, Uf, VTf, nsv, S, U, ldu, V, ldv, notransv, ifail, batch))
