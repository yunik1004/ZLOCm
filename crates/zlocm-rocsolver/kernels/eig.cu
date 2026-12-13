// Symmetric tridiagonal eigenproblems and bidiagonal SVDs, one problem per block: implicit QL iteration (steqr),
// bisection (stebz), inverse iteration (stein), LAPACK's QR iteration on the bidiagonal matrix (bdsqr), bdsvdx's
// steps around stebz and stein on the Golub-Kahan tridiagonal, and gesvdx's copies of its vectors.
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

// rocSOLVER's Sturm count: the number of eigenvalues of the tridiagonal (d, e2 = e^2) of order n in (-inf, c].
template <class R> __device__ i64 sturm_count(i64 n, const R *d, const R *e2, R pmin, R c) {
    i64 ev = 0;
    R t = d[0] - c;
    if (t <= pmin) {
        ev++;
        t = fmin(t, -pmin);
    }
    for (i64 i = 1; i < n; ++i) {
        t = d[i] - c - e2[i - 1] / t;
        if (t <= pmin) {
            ev++;
            t = fmin(t, -pmin);
        }
    }
    return ev;
}

// rocSOLVER's increasing_order: selection sort of x[0..nn) ascending, moving y (when given) along.
template <class R> __device__ void increasing_order(i64 nn, R *x, i64 *y) {
    for (i64 i = 1; i < nn; i++) {
        i64 s1 = i - 1, s2 = s1;
        R v = x[s1];
        for (i64 j = i; j < nn; j++)
            if (x[j] < v) {
                s2 = j;
                v = x[j];
            }
        if (s2 != s1) {
            x[s2] = x[s1];
            x[s1] = v;
            if (y) swapv(y[s2], y[s1]);
        }
    }
}

// stebz: eigenvalues by bisection, as rocSOLVER computes them. The matrix splits where
// |d[j] d[j+1]| eps^2 + sfmin > e[j]^2; each block's eigenvalues in the search range start from the block's
// Gershgorin interval widened by bnorm eps bdim + pmin (clipped to (vl, vu] for a value or index range) and are
// bisected all together, every interval halving each step, until the interval of the block's first eigenvalue (of
// the thread block's last group of 128 intervals, as rocSOLVER's kernel checks) is narrower than
// max(tol, 2 eps max(|lo|, |hi|)), tol = max(abstol < 0 ? eps bnorm : abstol, pmin), abstol = 0 meaning 2 sfmin,
// or after log2((hi - lo + pmin) / pmin) + 2 steps (not converged: iblock negative, info 1). Each eigenvalue is
// the midpoint of its final interval (eigenvalues sharing one repeat it). eps is the machine epsilon, sfmin the
// smallest normal number, pmin = max(max e^2 sfmin, sfmin). An index range searches the (vl, vu] rocSOLVER derives
// from sorted Gershgorin bounds and keeps the eigenvalues whose Sturm count at the midpoint to the next lies in
// [il, iu]. erange 0 all, 1 (vl, vu], 2 il..iu; eorder 0 by block, 1 entire (ascending by selection sort).
template <class T>
__device__ void stebz(int erange, int eorder, i64 n, double vl_, double vu_, i64 il, i64 iu, double abstol_, Buf Db,
                      Buf Eb, Buf nevb, Buf nsplitb, Buf Wb, Buf iblockb, Buf isplitb, Buf infob, Buf work,
                      i64 batch) {
    typedef typename tr<T>::R R;
    __shared__ R shr[4];
    __shared__ i64 shi[6];
    const R eps = 2 * ::eps<R>(), sfm = sfmin<R>();
    const R vlow = (R)vl_, vup = (R)vu_, abstol = (R)abstol_;
    const R atol = abstol == 0 ? 2 * sfm : abstol;
    BATCH {
        const R *d = ptr<R>(Db, bj), *e = ptr<R>(Eb, bj);
        R *W = ptr<R>(Wb, bj);
        Ints iblock = iptr(iblockb, bj), isplit = iptr(isplitb, bj), nevi = iptr(nevb, bj),
             nspl = iptr(nsplitb, bj), info = iptr(infob, bj);
        if (n == 1) {
            if (TID == 0) {
                nspl.set(0, 1);
                isplit.set(0, 1);
                if (!info.null()) info.set(0, 0);
                R d0 = d[0];
                if (erange == 1 && (d0 <= vlow || d0 > vup)) {
                    nevi.set(0, 0);
                } else {
                    nevi.set(0, 1);
                    W[0] = d0;
                    iblock.set(0, 1);
                }
            }
            __syncthreads();
            continue;
        }
        char *cur = ptr<char>(work, bj);
        R *es = carve<R>(cur, n), *ec = carve<R>(cur, n), *inter = carve<R>(cur, 4 * n), *lo = carve<R>(cur, n),
          *hi = carve<R>(cur, n);
        i64 *ninter = carve<i64>(cur, 4 * n), *nlo = carve<i64>(cur, n), *nhi = carve<i64>(cur, n),
            *tmpnev = carve<i64>(cur, n), *is = carve<i64>(cur, n), *ib = carve<i64>(cur, n);
        // splitting
        if (TID == 0) {
            i64 nb = 0;
            R mx = 0;
            for (i64 j = 0; j < n - 1; j++) {
                R t = e[j], t2 = t * t;
                if (fabs(d[j] * d[j + 1]) * eps * eps + sfm > t2) {
                    is[nb++] = j + 1;
                    es[j] = 0;
                    ec[j] = 0;
                } else {
                    es[j] = t2;
                    ec[j] = t;
                }
                mx = fmax(mx, es[j]);
            }
            is[nb] = n;
            shi[0] = nb + 1;
            shr[0] = fmax(mx * sfm, sfm);
            nspl.set(0, nb + 1);
            for (i64 j = 0; j <= nb; j++) isplit.set(j, is[j]);
            if (!info.null()) info.set(0, 0);
        }
        __syncthreads();
        const i64 nofb = shi[0];
        const R pmin = shr[0];
        R vl = vlow, vu = vup;
        if (erange == 2) {
            // Gershgorin bounds of every row and their Sturm counts
            for (i64 i = TID; i < n; i += NT) {
                R r = i == 0 ? fabs(ec[0]) : i == n - 1 ? fabs(ec[n - 2]) : fabs(ec[i]) + fabs(ec[i - 1]);
                R a = d[i] - r, b = d[i] + r;
                inter[2 * i] = a;
                ninter[2 * i] = sturm_count(n, d, es, pmin, a);
                inter[2 * i + 1] = b;
                ninter[2 * i + 1] = sturm_count(n, d, es, pmin, b);
            }
            __syncthreads();
            if (TID == 0) {
                increasing_order(2 * n, inter, ninter);
                R a = inter[0], b = inter[2 * n - 1];
                R t = fmax(fabs(a), fabs(b));
                inter[0] = a - t * eps * n - pmin;
                inter[2 * n - 1] = b + t * eps * n + pmin;
                i64 j = 0;
                for (i64 i = 1; i < 2 * n; ++i) {
                    if (ninter[i] < il)
                        j++;
                    else
                        break;
                }
                shr[1] = inter[j];
                j = 0;
                for (i64 i = 1; i < 2 * n; ++i) {
                    j++;
                    if (ninter[i] >= iu) break;
                }
                shr[2] = inter[j];
            }
            __syncthreads();
            vl = shr[1];
            vu = shr[2];
        }
        const R bnd0 = erange == 0 ? 0 : vl, bnd1 = erange == 0 ? 0 : vu;
        bool failed = false;
        // bisection, block by block
        for (i64 b = 0; b < nofb; b++) {
            i64 bin = b == 0 ? 0 : is[b - 1], bdim = is[b] - bin;
            if (bdim == 1) {
                if (TID == 0) {
                    R t = d[bin];
                    if (erange == 0 || (bnd0 < t - pmin && bnd1 >= t - pmin)) {
                        W[bin] = t;
                        tmpnev[b] = 1;
                        ib[bin] = b + 1;
                    } else {
                        tmpnev[b] = 0;
                    }
                }
                __syncthreads();
                continue;
            }
            if (TID == 0) {
                // the block's Gershgorin bounds
                const R *db = d + bin, *eb = e + bin;
                R t = db[0], t1 = fabs(eb[0]);
                R gl = t - t1, gu = t + t1;
                for (i64 i = 1; i < bdim - 1; ++i) {
                    t = db[i];
                    R t2 = fabs(eb[i]);
                    gl = fmin(gl, t - t1 - t2);
                    gu = fmax(gu, t + t1 + t2);
                    t1 = t2;
                }
                t = db[bdim - 1];
                gl = fmin(gl, t - t1);
                gu = fmax(gu, t + t1);
                R bnorm = fmax(fabs(gl), fabs(gu));
                R tol = atol < 0 ? eps * bnorm : atol;
                tol = fmax(tol, pmin);
                gl = gl - bnorm * eps * (R)bdim - pmin;
                gu = gu + bnorm * eps * (R)bdim + pmin;
                if (erange != 0) {
                    gl = fmax(gl, bnd0);
                    gu = fmin(gu, bnd1);
                }
                i64 cnt = 0, maxite = 0, nl = 0, nu = 0;
                if (gl < gu) {
                    maxite = (i64)(int)((log(gu - gl + pmin) - log(pmin)) / log(2.0)) + 2;
                    nl = sturm_count(bdim, db, es + bin, pmin, gl);
                    nu = sturm_count(bdim, db, es + bin, pmin, gu);
                    cnt = nu - nl > 0 ? nu - nl : 0;
                }
                tmpnev[b] = cnt;
                shr[0] = gl, shr[1] = gu, shr[2] = tol;
                shi[1] = cnt, shi[2] = maxite, shi[3] = nl, shi[4] = nu;
            }
            __syncthreads();
            const R gl = shr[0], gu = shr[1], tol = shr[2];
            const i64 cnt = shi[1], maxite = shi[2], nl = shi[3], nu = shi[4];
            __syncthreads();
            if (cnt == 0) continue;
            for (i64 k = TID; k < cnt; k += NT) lo[k] = gl, hi[k] = gu, nlo[k] = nl, nhi[k] = nu;
            bool conv = false;
            for (i64 ite = 0; !conv && ite < maxite; ite++) {
                __syncthreads();
                if (TID == 0) {
                    // the interval rocSOLVER checks: the first of the last group of 128 (by rank)
                    i64 nofi = 0;
                    for (i64 k = 0; k < cnt; k++)
                        if (k == 0 || lo[k] != lo[k - 1] || hi[k] != hi[k - 1]) nofi++;
                    i64 i0 = 128 * ((nofi - 1) / 128), r = -1, k0 = 0;
                    for (i64 k = 0; k < cnt; k++) {
                        if (k == 0 || lo[k] != lo[k - 1] || hi[k] != hi[k - 1]) r++;
                        if (r == i0) {
                            k0 = k;
                            break;
                        }
                    }
                    shi[5] = k0;
                }
                __syncthreads();
                for (i64 k = TID; k < cnt; k += NT) {
                    R mid = (lo[k] + hi[k]) / 2;
                    i64 c = sturm_count(bdim, d + bin, es + bin, pmin, mid);
                    c = c > nlo[k] ? c : nlo[k];
                    c = c < nhi[k] ? c : nhi[k];
                    if (c > nl + k)
                        hi[k] = mid, nhi[k] = c;
                    else
                        lo[k] = mid, nlo[k] = c;
                }
                __syncthreads();
                if (TID == 0) {
                    i64 k0 = shi[5];
                    R a = lo[k0], c = hi[k0];
                    shi[5] = (c - a) < fmax(tol, 2 * eps * fmax(fabs(a), fabs(c)));
                }
                __syncthreads();
                conv = shi[5] != 0;
            }
            for (i64 k = TID; k < cnt; k += NT) {
                W[bin + k] = (lo[k] + hi[k]) / 2;
                ib[bin + k] = conv ? b + 1 : -(b + 1);
            }
            if (!conv) failed = true;
            __syncthreads();
        }
        // synthesis
        if (TID == 0) {
            if (failed && !info.null()) info.set(0, 1);
            i64 nn = 0;
            if (erange == 2) {
                i64 nnt = 0;
                for (i64 b = 0; b < nofb; ++b) {
                    i64 bin = b == 0 ? 0 : is[b - 1];
                    for (i64 bb = 0; bb < tmpnev[b]; ++bb) {
                        inter[nnt] = W[bin + bb];
                        ninter[nnt] = ib[bin + bb];
                        inter[nnt + n] = W[bin + bb];
                        nnt++;
                    }
                }
                increasing_order(nnt, inter + n, ninter + n);
                for (i64 i = 0; i < nnt; ++i) {
                    R t = inter[i];
                    for (i64 j = 0; j < nnt; ++j) {
                        R t2 = inter[n + j];
                        if (t == t2) {
                            t2 = j == nnt - 1 ? (bnd1 - t2) / 2 : (inter[n + j + 1] - t2) / 2;
                            t2 += t;
                            i64 c = sturm_count(n, d, es, pmin, t2);
                            if (c >= il && c <= iu) {
                                W[nn] = t;
                                ib[nn] = ninter[i];
                                nn++;
                            }
                            break;
                        }
                    }
                }
            } else {
                for (i64 b = 0; b < nofb; ++b) {
                    i64 bin = b == 0 ? 0 : is[b - 1];
                    for (i64 bb = 0; bb < tmpnev[b]; ++bb) {
                        W[nn] = W[bin + bb];
                        ib[nn] = ib[bin + bb];
                        nn++;
                    }
                }
            }
            nevi.set(0, nn);
            if (eorder == 1) increasing_order(nn, W, ib);
            for (i64 k = 0; k < nn; k++) iblock.set(k, ib[k]);
        }
        __syncthreads();
    }
}
INST_REAL(stebz,
          (int erange, int eorder, i64 n, double vl, double vu, i64 il, i64 iu, double abstol, Buf D, Buf E, Buf nev,
           Buf nsplit, Buf W, Buf iblock, Buf isplit, Buf info, Buf work, i64 batch),
          (erange, eorder, n, vl, vu, il, iu, abstol, D, E, nev, nsplit, W, iblock, isplit, info, work, batch))

// rocSOLVER's pseudo-random integers (L'Ecuyer's combination of two Lehmer generators) that start stein's
// iterations.
struct Prng {
    int y, z;
    __device__ Prng(int y0, int z0) {
        const int m = 2147483647, mz = 2147483399;
        y = y0 % m > 1 ? y0 % m : 1;
        z = z0 == 0 ? y : (z0 % mz > 1 ? z0 % mz : 1);
    }
    __device__ int next() {
        const int m = 2147483647, mz = 2147483399;
        int yn = 48271 * (y % 44488) - 3399 * (y / 44488);
        if (yn < 0) yn += m;
        y = yn;
        int zn = 40692 * (z % 52774) - 3791 * (z / 52774);
        if (zn < 0) zn += mz;
        z = zn;
        int x = yn - zn;
        if (x < 0) x += m;
        return x;
    }
};

// LAPACK's lagtf as rocSOLVER ports it: the LU factorization with partial pivoting of T - lambda I.
template <class R> __device__ void lagtf(i64 n, R *a, R lambda, R *b, R *c, R tol, R *d, i64 *in, R eps) {
    a[0] = a[0] - lambda;
    in[n - 1] = 0;
    if (n == 1) {
        if (a[0] == 0) in[0] = 1;
        return;
    }
    tol = fmax(tol, eps);
    R scale1 = fabs(a[0]) + fabs(b[0]);
    for (i64 k = 0; k < n - 1; k++) {
        R temp = a[k + 1] - lambda;
        a[k + 1] = temp;
        R scale2 = fabs(c[k]) + fabs(temp);
        if (k < n - 2) scale2 = scale2 + fabs(b[k + 1]);
        R piv1 = a[k] == 0 ? 0 : fabs(a[k]) / scale1, piv2;
        if (c[k] == 0) {
            in[k] = 0;
            piv2 = 0;
            scale1 = scale2;
            if (k < n - 2) d[k] = 0;
        } else {
            piv2 = fabs(c[k]) / scale2;
            if (piv2 <= piv1) {
                in[k] = 0;
                scale1 = scale2;
                R mult = c[k] / a[k];
                c[k] = mult;
                a[k + 1] = a[k + 1] - mult * b[k];
                if (k < n - 2) d[k] = 0;
            } else {
                in[k] = 1;
                R mult = a[k] / c[k];
                a[k] = c[k];
                a[k + 1] = b[k] - mult * temp;
                if (k < n - 2) {
                    d[k] = b[k + 1];
                    b[k + 1] = -mult * b[k + 1];
                }
                b[k] = temp;
                c[k] = mult;
            }
        }
        if (fmax(piv1, piv2) <= tol && in[n - 1] == 0) in[n - 1] = k + 1;
    }
    if (fabs(a[n - 1]) <= scale1 * tol && in[n - 1] == 0) in[n - 1] = n;
}

// LAPACK's lagts (job -1) as rocSOLVER ports it: solves (T - lambda I) x = y with lagtf's factors, perturbing
// small pivots.
template <class R> __device__ void lagts(i64 n, R *a, R *b, R *c, R *d, i64 *in, R *y, R tol, R eps, R ssfmin) {
    R bignum = R(1) / ssfmin;
    if (tol <= 0) {
        tol = fabs(a[0]);
        if (n > 1) tol = fmax(tol, fmax(fabs(a[1]), fabs(b[0])));
        for (i64 k = 2; k < n; k++) tol = fmax(fmax(tol, fabs(a[k])), fmax(fabs(b[k - 1]), fabs(d[k - 2])));
        tol = tol * eps;
        if (tol == 0) tol = eps;
    }
    for (i64 k = 1; k < n; k++) {
        if (in[k - 1] == 0) {
            y[k] = y[k] - c[k - 1] * y[k - 1];
        } else {
            R temp = y[k - 1];
            y[k - 1] = y[k];
            y[k] = temp - c[k - 1] * y[k];
        }
    }
    for (i64 k = n - 1; k >= 0; k--) {
        R temp = y[k];
        if (k < n - 1) temp = temp - b[k] * y[k + 1];
        if (k < n - 2) temp = temp - d[k] * y[k + 2];
        R ak = a[k], absak;
        R pert = ak >= 0 ? fabs(tol) : -fabs(tol);
        while ((absak = fabs(ak)) < 1) {
            if (absak < ssfmin) {
                if (absak == 0 || fabs(temp) * ssfmin > absak) {
                    ak = ak + pert;
                    pert = 2 * pert;
                } else {
                    temp = temp * bignum;
                    ak = ak * bignum;
                    break;
                }
            } else {
                if (fabs(temp) > absak * bignum) {
                    ak = ak + pert;
                    pert = 2 * pert;
                } else {
                    break;
                }
            }
        }
        y[k] = temp / ak;
    }
}

// The largest |x[i]| of x[0..n) and its first index, to every thread.
template <class R> __device__ R b_amax(i64 n, const R *x, i64 *at) {
    R m = -1;
    i64 k = -1;
    for (i64 i = TID; i < n; i += NT)
        if (fabs(x[i]) > m) m = fabs(x[i]), k = i;
    k = b_argmax(m, k);
    *at = k;
    return fabs(x[k]);
}

// stein: eigenvectors of the given eigenvalues by inverse iteration, as rocSOLVER computes them (LAPACK's stein:
// lagtf / lagts on T - w I from rocSOLVER's pseudo-random start, at most 5 iterations until the scaled iterate's
// largest entry reaches sqrt(0.1 / bsize) twice, modified Gram-Schmidt against the block's previous vectors whose
// eigenvalues are within 1e-3 |T|_1, normalized with the largest entry positive). Vectors that did not converge are
// listed (1-based) in ifail[0..info). work: 5 n reals and n i64.
template <class T>
__device__ void stein(i64 n, Buf Db, Buf Eb, Buf nevb, Buf Wb, Buf iblockb, Buf isplitb, Buf Zb, i64 ldz, Buf ifailb,
                      Buf infob, Buf work, i64 batch) {
    typedef typename tr<T>::R R;
    __shared__ i64 sh_info;
    const R eps = 2 * ::eps<R>(), ssfmin = sfmin<R>();
    BATCH {
        Ints iblock = iptr(iblockb, bj), isplit = iptr(isplitb, bj), ifail = iptr(ifailb, bj), info = iptr(infob, bj);
        const i64 nev = iptr(nevb, bj).get(0);
        if (TID == 0 && !info.null()) info.set(0, 0);
        if (nev <= 0) {
            __syncthreads();
            continue;
        }
        const R *D = ptr<R>(Db, bj), *E = ptr<R>(Eb, bj), *W = ptr<R>(Wb, bj);
        T *Z = ptr<T>(Zb, bj);
        char *cur = ptr<char>(work, bj);
        R *wk = carve<R>(cur, 5 * n);
        i64 *iwork = carve<i64>(cur, n);
        if (TID == 0) sh_info = 0;
        if (!ifail.null())
            for (i64 i = TID; i < nev; i += NT) ifail.set(i, 0);
        __syncthreads();
        i64 j1 = 0, gpind = 0, b1 = 0, bn = 0, blksize = 0;
        R onenrm = 0, ortol = 0, stpcrt = 0, xjm = 0;
        const i64 nblocks = iblock.get(nev - 1);
        for (i64 nblk = 0; nblk < nblocks; nblk++) {
            b1 = nblk == 0 ? 0 : isplit.get(nblk - 1);
            bn = isplit.get(nblk) - 1;
            blksize = bn - b1 + 1;
            if (blksize > 1) {
                gpind = j1;
                onenrm = fabs(D[b1]) + fabs(E[b1]);
                onenrm = fmax(onenrm, fabs(D[bn]) + fabs(E[bn - 1]));
                for (i64 j = b1 + 1; j <= bn - 1; j++) onenrm = fmax(onenrm, fabs(D[j]) + fabs(E[j - 1]) + fabs(E[j]));
                ortol = (R)0.001 * onenrm;
                stpcrt = sqrt((R)0.1 / blksize);
            }
            i64 jblk = 0;
            for (i64 j = j1; j < nev; j++) {
                if (iblock.get(j) - 1 != nblk) {
                    j1 = j;
                    break;
                }
                jblk++;
                R xj = W[j];
                if (blksize > 1) {
                    if (jblk > 1) {
                        R pertol = 10 * fabs(eps * xj);
                        if (xj - xjm < pertol) xj = xjm + pertol;
                    }
                    i64 iters = 0, nrmchk = 0;
                    int seed = (int)(TID + (j + nblk * nev) * NT + 1);
                    Prng prng(seed, 2147483646 + 1 - seed);
                    for (i64 i = TID; i < blksize; i += NT) wk[i] = (R)((double)prng.next() / 2147483646);
                    for (i64 i = TID; i < blksize - 1; i += NT) {
                        wk[3 * n + i] = D[b1 + i];
                        wk[2 * n + i] = E[b1 + i];
                        wk[n + i + 1] = E[b1 + i];
                    }
                    if (TID == 0) wk[3 * n + blksize - 1] = D[bn];
                    __syncthreads();
                    if (TID == 0) lagtf<R>(blksize, wk + 3 * n, xj, wk + n + 1, wk + 2 * n, 0, wk + 4 * n, iwork, eps);
                    __syncthreads();
                    while (iters < 5 && nrmchk < 2) {
                        i64 at;
                        R mx = b_amax(blksize, wk, &at);
                        R scl = blksize * onenrm * fmax(eps, fabs(wk[3 * n + blksize - 1])) / mx;
                        __syncthreads();
                        for (i64 i = TID; i < blksize; i += NT) wk[i] = wk[i] * scl;
                        __syncthreads();
                        if (TID == 0) lagts<R>(blksize, wk + 3 * n, wk + n + 1, wk + 2 * n, wk + 4 * n, iwork, wk, 0, eps, ssfmin);
                        __syncthreads();
                        if (jblk > 1) {
                            if (fabs(xj - xjm) > ortol) gpind = j;
                            if (gpind != j) {
                                if (TID == 0)
                                    for (i64 i = gpind; i <= j - 1; i++) {
                                        R ztr = 0;
                                        for (i64 jr = 0; jr < blksize; jr++) ztr = ztr + wk[jr] * re(Z[(b1 + jr) + i * ldz]);
                                        for (i64 jr = 0; jr < blksize; jr++) wk[jr] = wk[jr] - ztr * re(Z[(b1 + jr) + i * ldz]);
                                    }
                                __syncthreads();
                            }
                        }
                        mx = b_amax(blksize, wk, &at);
                        if (mx >= stpcrt) nrmchk++;
                        iters++;
                    }
                    if (TID == 0 && !ifail.null() && nrmchk < 2) {
                        ifail.set(sh_info, j + 1);
                        sh_info++;
                    }
                    i64 at;
                    b_amax(blksize, wk, &at);
                    R s2 = 0;
                    for (i64 i = TID; i < blksize; i += NT) s2 += wk[i] * wk[i];
                    s2 = b_sum(s2);
                    R scl = wk[at] >= 0 ? R(1) / sqrt(s2) : R(-1) / sqrt(s2);
                    __syncthreads();
                    for (i64 i = TID; i < blksize; i += NT) wk[i] = wk[i] * scl;
                    __syncthreads();
                } else {
                    if (TID == 0) wk[0] = 1;
                    __syncthreads();
                }
                for (i64 i = TID; i < n; i += NT) Z[i + j * ldz] = i >= b1 && i <= bn ? mk<T>(wk[i - b1]) : zero<T>();
                __syncthreads();
                xjm = xj;
            }
        }
        if (TID == 0 && !info.null()) info.set(0, sh_info);
        __syncthreads();
    }
}
INST(stein,
     (i64 n, Buf D, Buf E, Buf nev, Buf W, Buf iblock, Buf isplit, Buf Z, i64 ldz, Buf ifail, Buf info, Buf work,
      i64 batch),
     (n, D, E, nev, W, iblock, isplit, Z, ldz, ifail, info, work, batch))

// syevx's last step as rocSOLVER's syevx_sort_eigs: the nev eigenvalues sorted ascending (Ciura-gap shell sort),
// Z's columns permuted alike by swaps, and the first `info` entries of ifail renumbered. map: n i64.
template <class T>
__device__ void syevx_sort(i64 n, Buf nevb, Buf Wb, Buf Zb, i64 ldz, Buf ifailb, Buf infob, Buf work, i64 batch) {
    typedef typename tr<T>::R R;
    BATCH {
        const i64 nev = iptr(nevb, bj).get(0), info = iptr(infob, bj).get(0);
        R *W = ptr<R>(Wb, bj);
        T *Z = ptr<T>(Zb, bj);
        Ints ifail = iptr(ifailb, bj);
        i64 *map = (i64 *)ptr<char>(work, bj);
        for (i64 k = TID; k < nev; k += NT) map[k] = k;
        __syncthreads();
        if (TID == 0) {
            const int gaps[8] = {701, 301, 132, 57, 23, 10, 4, 1};
            for (int g = 0; g < 8; g++) {
                i64 gap = gaps[g];
                for (i64 i = gap; i < nev; i++) {
                    R t = W[i];
                    i64 it = map[i], j = i;
                    while (j >= gap && W[j - gap] > t) {
                        W[j] = W[j - gap];
                        map[j] = map[j - gap];
                        j -= gap;
                    }
                    W[j] = t;
                    map[j] = it;
                }
            }
        }
        __syncthreads();
        for (i64 ii = 0; ii < nev; ii++) {
            __syncthreads();
            while (map[ii] != ii) {
                i64 i = map[ii], j = map[map[ii]];
                __syncthreads();
                if (TID == 0) {
                    map[i] = i;
                    map[ii] = j;
                }
                __syncthreads();
                for (i64 k = TID; k < n; k += NT) swapv(Z[k + i * ldz], Z[k + j * ldz]);
                if (!ifail.null())
                    for (i64 k = TID; k < info; k += NT) {
                        i64 f = ifail.get(k);
                        if (f == i + 1)
                            ifail.set(k, j + 1);
                        else if (f == j + 1)
                            ifail.set(k, i + 1);
                    }
                __syncthreads();
            }
        }
    }
}
INST(syevx_sort, (i64 n, Buf nev, Buf W, Buf Z, i64 ldz, Buf ifail, Buf info, Buf work, i64 batch),
     (n, nev, W, Z, ldz, ifail, info, work, batch))

// sygvx's merge of the infos as rocSOLVER's sygvx_update_info: B not positive definite (potrf's info != 0) gives
// info n + potrf's info and nev 0; otherwise syevx's info.
extern "C" __global__ void __launch_bounds__(NT) gvx_info(i64 n, Buf infob, Buf iinfob, Buf nevb, i64 batch) {
    BATCH {
        if (TID == 0) {
            Ints info = iptr(infob, bj), iinfo = iptr(iinfob, bj), nev = iptr(nevb, bj);
            if (info.get(0) != 0) {
                info.set(0, info.get(0) + n);
                if (nevb.p) nev.set(0, 0);
            } else {
                info.set(0, iinfo.get(0));
            }
        }
    }
}

// LAPACK's dlartg (3.10): the rotation [c s; -s c] [f; g] = [r; 0].
template <class R> __device__ void lartg(R f, R g, R &c, R &s, R &r) {
    if (g == 0) {
        c = 1, s = 0, r = f;
    } else if (f == 0) {
        c = 0, s = g < 0 ? -1 : 1, r = fabs(g);
    } else {
        R d = sqrt(f * f + g * g);
        c = fabs(f) / d;
        r = f < 0 ? -d : d;
        s = g / r;
    }
}

template <class R> __device__ __forceinline__ R fsign(R a, R b) { return b >= 0 ? fabs(a) : -fabs(a); }

// LAPACK's dlas2: the singular values of [f g; 0 h].
template <class R> __device__ void las2(R f, R g, R h, R &ssmin, R &ssmax) {
    R fa = fabs(f), ga = fabs(g), ha = fabs(h), fhmn = fmin(fa, ha), fhmx = fmax(fa, ha);
    if (fhmn == 0) {
        ssmin = 0;
        if (fhmx == 0) {
            ssmax = ga;
        } else {
            R a = fmin(fhmx, ga) / fmax(fhmx, ga);
            ssmax = fmax(fhmx, ga) * sqrt(1 + a * a);
        }
    } else if (ga < fhmx) {
        R as = 1 + fhmn / fhmx, at = (fhmx - fhmn) / fhmx, au = (ga / fhmx) * (ga / fhmx);
        R c = 2 / (sqrt(as * as + au) + sqrt(at * at + au));
        ssmin = fhmn * c;
        ssmax = fhmx / c;
    } else {
        R au = fhmx / ga;
        if (au == 0) {
            ssmin = (fhmn * fhmx) / ga;
            ssmax = ga;
        } else {
            R as = 1 + fhmn / fhmx, at = (fhmx - fhmn) / fhmx;
            R c = 1 / (sqrt(1 + (as * au) * (as * au)) + sqrt(1 + (at * au) * (at * au)));
            ssmin = (fhmn * c) * au;
            ssmin = ssmin + ssmin;
            ssmax = ga / (c + c);
        }
    }
}

// LAPACK's dlasv2: the SVD of [f g; 0 h].
template <class R>
__device__ void lasv2(R f, R g, R h, R &ssmin, R &ssmax, R &snr, R &csr, R &snl, R &csl) {
    R ft = f, fa = fabs(ft), ht = h, ha = fabs(h);
    int pmax = 1;
    bool swap = ha > fa;
    if (swap) {
        pmax = 3;
        R t = ft;
        ft = ht, ht = t;
        t = fa;
        fa = ha, ha = t;
    }
    R gt = g, ga = fabs(gt), clt, crt, slt, srt;
    if (ga == 0) {
        ssmin = ha, ssmax = fa, clt = 1, crt = 1, slt = 0, srt = 0;
    } else {
        bool gasmal = true;
        if (ga > fa) {
            pmax = 2;
            if (fa / ga < eps<R>()) {
                gasmal = false;
                ssmax = ga;
                ssmin = ha > 1 ? fa / (ga / ha) : (fa / ga) * ha;
                clt = 1, slt = ht / gt, srt = 1, crt = ft / gt;
            }
        }
        if (gasmal) {
            R d = fa - ha, l = d == fa ? 1 : d / fa, m = gt / ft, t = 2 - l, mm = m * m, tt = t * t;
            R s = sqrt(tt + mm), r = l == 0 ? fabs(m) : sqrt(l * l + mm), a = (R)0.5 * (s + r);
            ssmin = ha / a, ssmax = fa * a;
            if (mm == 0)
                t = l == 0 ? fsign((R)2, ft) * fsign((R)1, gt) : gt / fsign(d, ft) + m / t;
            else
                t = (m / (s + t) + m / (r + l)) * (1 + a);
            l = sqrt(t * t + 4);
            crt = 2 / l, srt = t / l, clt = (crt + srt * m) / a, slt = (ht / ft) * srt / a;
        }
    }
    if (swap)
        csl = srt, snl = crt, csr = slt, snr = clt;
    else
        csl = clt, snl = slt, csr = crt, snr = srt;
    R tsign = pmax == 1 ? fsign((R)1, csr) * fsign((R)1, csl) * fsign((R)1, f)
              : pmax == 2 ? fsign((R)1, snr) * fsign((R)1, csl) * fsign((R)1, g)
                          : fsign((R)1, snr) * fsign((R)1, snl) * fsign((R)1, h);
    ssmax = fsign(ssmax, tsign);
    ssmin = fsign(ssmin, tsign * fsign((R)1, f) * fsign((R)1, h));
}

// The scalar state of LAPACK's dbdsqr between vector updates.
template <class R> struct BdState {
    i64 n, m, oldll, oldm, idir, iter, maxit;
    R tol, thresh, eps;
    int done; // 0 running, 1 converged, 2 out of iterations
};

// A vector update dbdsqr asks for: kind 0 none, 1 a sweep's rotations of rows / columns ll.. (len of them, forward
// or not; V takes the work pair vpair, U and C the other), 2 one rotation of rows / columns ll, ll + 1 (V by (cr,
// sr), U and C by (cl, sl)), 3 the lower-to-upper rotations of U and C (work pair 0, forward).
template <class R> struct BdOp {
    int kind, fwd, vpair;
    i64 ll, len;
    R cr, sr, cl, sl;
};

#define D_(i) d_[(i) - 1]
#define E_(i) e_[(i) - 1]
#define W_(i) w_[(i) - 1]

// dbdsqr's set-up (relative accuracy, tol = max(10, min(100, eps^-1/8)) eps): a lower bidiagonal rotated to upper
// (op kind 3 when U or C are given), the threshold, the iteration limit 6 n^2.
template <class R> __device__ void bd_init(BdState<R> &s, BdOp<R> &op, bool upper, i64 n, R *d_, R *e_, R *w_, bool uc) {
    const R eps = ::eps<R>(), unfl = sfmin<R>();
    const i64 nm1 = n - 1;
    s.n = n, s.m = n, s.oldll = -1, s.oldm = -1, s.idir = 0, s.iter = 0, s.maxit = 6 * n * n, s.eps = eps;
    s.done = 0;
    op.kind = 0;
    // rocSOLVER's bdsqr_init: a NaN or an infinity in the input makes every d and e NaN (done 3)
    bool bad = false;
    for (i64 i = 1; i <= n; i++) bad |= !isfinite(D_(i)) || (i < n && !isfinite(E_(i)));
    if (bad) {
        for (i64 i = 1; i <= n; i++) {
            D_(i) = NAN;
            if (i < n) E_(i) = NAN;
        }
        s.done = 3;
        return;
    }
    if (!upper) {
        for (i64 i = 1; i <= n - 1; i++) {
            R cs, sn, r;
            lartg(D_(i), E_(i), cs, sn, r);
            D_(i) = r;
            E_(i) = sn * D_(i + 1);
            D_(i + 1) = cs * D_(i + 1);
            W_(i) = cs;
            W_(nm1 + i) = sn;
        }
        if (uc) op.kind = 3;
    }
    R tolmul = fmax((R)10, fmin((R)100, pow(eps, (R)-0.125)));
    s.tol = tolmul * eps;
    R smax = 0;
    for (i64 i = 1; i <= n; i++) smax = fmax(smax, fabs(D_(i)));
    for (i64 i = 1; i <= n - 1; i++) smax = fmax(smax, fabs(E_(i)));
    R sminoa = fabs(D_(1));
    if (sminoa != 0) {
        R mu = sminoa;
        for (i64 i = 2; i <= n; i++) {
            mu = fabs(D_(i)) * (mu / (mu + fabs(E_(i - 1))));
            sminoa = fmin(sminoa, mu);
            if (sminoa == 0) break;
        }
    }
    sminoa = sminoa / sqrt((R)n);
    s.thresh = fmax(s.tol * sminoa, (R)6 * ((R)n * ((R)n * unfl)));
    if (n == 1 || smax == 0) s.m = 0;
}

// One pass of dbdsqr's main loop (its label 60): a split, a 2 x 2 block, or a QR sweep (op), or the end.
template <class R> __device__ void bd_step(BdState<R> &s, BdOp<R> &op, R *d_, R *e_, R *w_) {
    op.kind = 0;
    const i64 n = s.n, nm1 = n - 1, nm12 = 2 * nm1, nm13 = 3 * nm1, m = s.m;
    if (m <= 1) {
        s.done = 1;
        return;
    }
    if (s.iter >= s.maxit) {
        s.done = 2;
        return;
    }
    R smax = fabs(D_(m));
    i64 ll = 0;
    bool split = false;
    for (i64 lll = 1; lll <= m - 1; lll++) {
        ll = m - lll;
        R abss = fabs(D_(ll)), abse = fabs(E_(ll));
        if (abse <= s.thresh) {
            split = true;
            break;
        }
        smax = fmax(smax, fmax(abss, abse));
    }
    if (split) {
        E_(ll) = 0;
        if (ll == m - 1) {
            s.m = m - 1;
            return;
        }
    } else {
        ll = 0;
    }
    ll = ll + 1;
    if (ll == m - 1) {
        R sigmn, sigmx, sinr, cosr, sinl, cosl;
        lasv2(D_(m - 1), E_(m - 1), D_(m), sigmn, sigmx, sinr, cosr, sinl, cosl);
        D_(m - 1) = sigmx;
        E_(m - 1) = 0;
        D_(m) = sigmn;
        op.kind = 2, op.ll = m - 1, op.len = 2, op.cr = cosr, op.sr = sinr, op.cl = cosl, op.sl = sinl;
        s.m = m - 2;
        return;
    }
    if (ll > s.oldm || m < s.oldll) s.idir = fabs(D_(ll)) >= fabs(D_(m)) ? 1 : 2;
    R sminl;
    if (s.idir == 1) {
        if (fabs(E_(m - 1)) <= fabs(s.tol) * fabs(D_(m))) {
            E_(m - 1) = 0;
            return;
        }
        R mu = fabs(D_(ll));
        sminl = mu;
        for (i64 lll = ll; lll <= m - 1; lll++) {
            if (fabs(E_(lll)) <= s.tol * mu) {
                E_(lll) = 0;
                return;
            }
            mu = fabs(D_(lll + 1)) * (mu / (mu + fabs(E_(lll))));
            sminl = fmin(sminl, mu);
        }
    } else {
        if (fabs(E_(ll)) <= fabs(s.tol) * fabs(D_(ll))) {
            E_(ll) = 0;
            return;
        }
        R mu = fabs(D_(m));
        sminl = mu;
        for (i64 lll = m - 1; lll >= ll; lll--) {
            if (fabs(E_(lll)) <= s.tol * mu) {
                E_(lll) = 0;
                return;
            }
            mu = fabs(D_(lll)) * (mu / (mu + fabs(E_(lll))));
            sminl = fmin(sminl, mu);
        }
    }
    s.oldll = ll, s.oldm = m;
    R shift, r;
    if ((R)n * s.tol * (sminl / smax) <= fmax(s.eps, (R)0.01 * s.tol)) {
        shift = 0;
    } else {
        R sll;
        if (s.idir == 1) {
            sll = fabs(D_(ll));
            las2(D_(m - 1), E_(m - 1), D_(m), shift, r);
        } else {
            sll = fabs(D_(m));
            las2(D_(ll), E_(ll), D_(ll + 1), shift, r);
        }
        if (sll > 0 && (shift / sll) * (shift / sll) < s.eps) shift = 0;
    }
    s.iter += m - ll;
    op.kind = 1, op.ll = ll, op.len = m - ll + 1;
    if (shift == 0) {
        R cs = 1, oldcs = 1, sn, oldsn = 0;
        if (s.idir == 1) {
            for (i64 i = ll; i <= m - 1; i++) {
                lartg(D_(i) * cs, E_(i), cs, sn, r);
                if (i > ll) E_(i - 1) = oldsn * r;
                lartg(oldcs * r, D_(i + 1) * sn, oldcs, oldsn, D_(i));
                W_(i - ll + 1) = cs, W_(i - ll + 1 + nm1) = sn, W_(i - ll + 1 + nm12) = oldcs;
                W_(i - ll + 1 + nm13) = oldsn;
            }
            R h = D_(m) * cs;
            D_(m) = h * oldcs;
            E_(m - 1) = h * oldsn;
            op.fwd = 1, op.vpair = 0;
            if (fabs(E_(m - 1)) <= s.thresh) E_(m - 1) = 0;
        } else {
            for (i64 i = m; i >= ll + 1; i--) {
                lartg(D_(i) * cs, E_(i - 1), cs, sn, r);
                if (i < m) E_(i) = oldsn * r;
                lartg(oldcs * r, D_(i - 1) * sn, oldcs, oldsn, D_(i));
                W_(i - ll) = cs, W_(i - ll + nm1) = -sn, W_(i - ll + nm12) = oldcs, W_(i - ll + nm13) = -oldsn;
            }
            R h = D_(ll) * cs;
            D_(ll) = h * oldcs;
            E_(ll) = h * oldsn;
            op.fwd = 0, op.vpair = 1;
            if (fabs(E_(ll)) <= s.thresh) E_(ll) = 0;
        }
    } else {
        R cosr, sinr, cosl, sinl;
        if (s.idir == 1) {
            R f = (fabs(D_(ll)) - shift) * (fsign((R)1, D_(ll)) + shift / D_(ll)), g = E_(ll);
            for (i64 i = ll; i <= m - 1; i++) {
                lartg(f, g, cosr, sinr, r);
                if (i > ll) E_(i - 1) = r;
                f = cosr * D_(i) + sinr * E_(i);
                E_(i) = cosr * E_(i) - sinr * D_(i);
                g = sinr * D_(i + 1);
                D_(i + 1) = cosr * D_(i + 1);
                lartg(f, g, cosl, sinl, r);
                D_(i) = r;
                f = cosl * E_(i) + sinl * D_(i + 1);
                D_(i + 1) = cosl * D_(i + 1) - sinl * E_(i);
                if (i < m - 1) {
                    g = sinl * E_(i + 1);
                    E_(i + 1) = cosl * E_(i + 1);
                }
                W_(i - ll + 1) = cosr, W_(i - ll + 1 + nm1) = sinr, W_(i - ll + 1 + nm12) = cosl;
                W_(i - ll + 1 + nm13) = sinl;
            }
            E_(m - 1) = f;
            op.fwd = 1, op.vpair = 0;
            if (fabs(E_(m - 1)) <= s.thresh) E_(m - 1) = 0;
        } else {
            R f = (fabs(D_(m)) - shift) * (fsign((R)1, D_(m)) + shift / D_(m)), g = E_(m - 1);
            for (i64 i = m; i >= ll + 1; i--) {
                lartg(f, g, cosr, sinr, r);
                if (i < m) E_(i) = r;
                f = cosr * D_(i) + sinr * E_(i - 1);
                E_(i - 1) = cosr * E_(i - 1) - sinr * D_(i);
                g = sinr * D_(i - 1);
                D_(i - 1) = cosr * D_(i - 1);
                lartg(f, g, cosl, sinl, r);
                D_(i) = r;
                f = cosl * E_(i - 1) + sinl * D_(i - 1);
                D_(i - 1) = cosl * D_(i - 1) - sinl * E_(i - 1);
                if (i > ll + 1) {
                    g = sinl * E_(i - 2);
                    E_(i - 2) = cosl * E_(i - 2);
                }
                W_(i - ll) = cosr, W_(i - ll + nm1) = -sinr, W_(i - ll + nm12) = cosl, W_(i - ll + nm13) = -sinl;
            }
            E_(ll) = f;
            if (fabs(E_(ll)) <= s.thresh) E_(ll) = 0;
            op.fwd = 0, op.vpair = 1;
        }
    }
}
#undef D_
#undef E_
#undef W_

// The plane rotations (c, s) of lasr (pivot variable) on this thread's lines of the m x n A: its columns (left) or
// rows (right).
template <class T, class R>
__device__ void lasr_lines(bool left, bool fwd, i64 m, i64 n, const R *c, const R *s, T *A, i64 lda) {
    i64 z = left ? m : n, lines = left ? n : m;
    for (i64 t = TID; t < lines; t += NT) {
        for (i64 q = 0; q < z - 1; q++) {
            i64 j = fwd ? q : z - 2 - q;
            R ct = c[j], st = s[j];
            if (ct == 1 && st == 0) continue;
            T &x = left ? A[j + t * lda] : A[t + j * lda];
            T &y = left ? A[j + 1 + t * lda] : A[t + (j + 1) * lda];
            T tmp = y;
            y = ct * tmp - st * x;
            x = st * tmp + ct * x;
        }
    }
}

// rocSOLVER's bdsqr_finalize: info the number of e not zero; negative singular values made positive by negating
// V's rows; then, with every e zero, the values sorted descending (V's rows, U's columns and C's rows alike).
template <class T, class R>
__device__ void bd_finalize(i64 n, i64 nv, i64 nu, i64 nc, R *d, R *e, T *V, i64 ldv, T *U, i64 ldu, T *C, i64 ldc,
                            Buf infob, i64 bj) {
    __shared__ i64 sh[1];
    if (TID == 0) {
        i64 info = 0;
        for (i64 i = 0; i < n - 1; i++)
            if (e[i] != 0) info++;
        sh[0] = info;
    }
    __syncthreads();
    const i64 info = sh[0];
    for (i64 i = 0; i < n; i++) {
        if (d[i] < 0) {
            if (V)
                for (i64 j = TID; j < nv; j += NT) V[i + j * ldv] = -V[i + j * ldv];
            __syncthreads();
            if (TID == 0) d[i] = -d[i];
            __syncthreads();
        }
    }
    if (info == 0) {
        for (i64 i = 0; i < n - 1; i++) {
            i64 mpos = i;
            R p = d[i];
            for (i64 j = i + 1; j < n; j++)
                if (d[j] > p) mpos = j, p = d[j];
            __syncthreads();
            if (mpos != i) {
                if (TID == 0) d[mpos] = d[i], d[i] = p;
                if (V)
                    for (i64 j = TID; j < nv; j += NT) swapv(V[mpos + j * ldv], V[i + j * ldv]);
                if (U)
                    for (i64 j = TID; j < nu; j += NT) swapv(U[j + mpos * ldu], U[j + i * ldu]);
                if (C)
                    for (i64 j = TID; j < nc; j += NT) swapv(C[mpos + j * ldc], C[i + j * ldc]);
            }
            __syncthreads();
        }
    }
    if (TID == 0 && infob.p) iptr(infob, bj).set(0, info);
    __syncthreads();
}

// bdsqr: the SVD of the bidiagonal (d, e) by LAPACK's implicit zero-shift / shifted QR (dbdsqr), its rotations
// applied to V's rows, U's columns and C's rows; then, as rocSOLVER's bdsqr_finalize, negative singular values made
// positive by negating V's rows, and with every e zero the values sorted descending (V's rows, U's columns and C's
// rows alike); info the number of e that did not converge (then unsorted). work: 4 n reals.
template <class T>
__device__ void bdsqr(int upper, i64 n, i64 nv, i64 nu, i64 nc, Buf Db, Buf Eb, Buf Vb, i64 ldv, Buf Ub, i64 ldu,
                      Buf Cb, i64 ldc, Buf infob, Buf work, i64 batch) {
    typedef typename tr<T>::R R;
    __shared__ BdState<R> st;
    __shared__ BdOp<R> op;
    BATCH {
        R *d = ptr<R>(Db, bj), *e = ptr<R>(Eb, bj), *w = ptr<R>(work, bj);
        T *V = nv > 0 ? ptr<T>(Vb, bj) : nullptr, *U = nu > 0 ? ptr<T>(Ub, bj) : nullptr,
          *C = nc > 0 ? ptr<T>(Cb, bj) : nullptr;
        const i64 nm1 = n - 1;
        if (TID == 0) bd_init(st, op, upper != 0, n, d, e, w, nu > 0 || nc > 0);
        __syncthreads();
        while (st.done == 0) {
            if (op.kind == 1) {
                const R *ca = w, *sa = w + nm1, *cb = w + 2 * nm1, *sb = w + 3 * nm1;
                const R *cv = op.vpair ? cb : ca, *sv = op.vpair ? sb : sa, *cu = op.vpair ? ca : cb,
                        *su = op.vpair ? sa : sb;
                i64 o = op.ll - 1;
                if (V) lasr_lines<T, R>(true, op.fwd, op.len, nv, cv, sv, V + o, ldv);
                if (U) lasr_lines<T, R>(false, op.fwd, nu, op.len, cu, su, U + o * ldu, ldu);
                if (C) lasr_lines<T, R>(true, op.fwd, op.len, nc, cu, su, C + o, ldc);
            } else if (op.kind == 2) {
                i64 o = op.ll - 1;
                if (V) lasr_lines<T, R>(true, true, 2, nv, &op.cr, &op.sr, V + o, ldv);
                if (U) lasr_lines<T, R>(false, true, nu, 2, &op.cl, &op.sl, U + o * ldu, ldu);
                if (C) lasr_lines<T, R>(true, true, 2, nc, &op.cl, &op.sl, C + o, ldc);
            } else if (op.kind == 3) {
                if (U) lasr_lines<T, R>(false, true, nu, n, w, w + nm1, U, ldu);
                if (C) lasr_lines<T, R>(true, true, n, nc, w, w + nm1, C, ldc);
            }
            __syncthreads();
            if (TID == 0) bd_step(st, op, d, e, w);
            __syncthreads();
        }
        if (st.done == 3) {
            if (TID == 0 && infob.p) iptr(infob, bj).set(0, n);
            __syncthreads();
            continue;
        }
        bd_finalize<T>(n, nv, nu, nc, d, e, V, ldv, U, ldu, C, ldc, infob, bj);
    }
}
template <class T>
__device__ void bdsqr_fin(i64 n, i64 nv, i64 nu, i64 nc, Buf Db, Buf Eb, Buf Vb, i64 ldv, Buf Ub, i64 ldu, Buf Cb,
                          i64 ldc, Buf infob, i64 batch) {
    typedef typename tr<T>::R R;
    BATCH {
        T *V = nv > 0 ? ptr<T>(Vb, bj) : nullptr, *U = nu > 0 ? ptr<T>(Ub, bj) : nullptr,
          *C = nc > 0 ? ptr<T>(Cb, bj) : nullptr;
        bd_finalize<T>(n, nv, nu, nc, ptr<R>(Db, bj), ptr<R>(Eb, bj), V, ldv, U, ldu, C, ldc, infob, bj);
    }
}
INST(bdsqr_fin,
     (i64 n, i64 nv, i64 nu, i64 nc, Buf D, Buf E, Buf V, i64 ldv, Buf U, i64 ldu, Buf C, i64 ldc, Buf info,
      i64 batch),
     (n, nv, nu, nc, D, E, V, ldv, U, ldu, C, ldc, info, batch))

INST(bdsqr,
     (int upper, i64 n, i64 nv, i64 nu, i64 nc, Buf D, Buf E, Buf V, i64 ldv, Buf U, i64 ldu, Buf C, i64 ldc,
      Buf info, Buf work, i64 batch),
     (upper, n, nv, nu, nc, D, E, V, ldv, U, ldu, C, ldc, info, work, batch))

// bdsvdx's Golub-Kahan-Lanczos tridiagonal (rocauxiliary_bdsvdx.hpp): the 2n x 2n TGK matrix of zero diagonal (Dt)
// and off-diagonal d0, e0, d1, e1, ..., d(n-1) (Et).
template <class T> __device__ void bdsvdx_tgk(i64 n, Buf Db, Buf Eb, Buf Dtb, Buf Etb, i64 batch) {
    BATCH {
        const T *d = ptr<T>(Db, bj), *e = ptr<T>(Eb, bj);
        T *Dt = ptr<T>(Dtb, bj), *Et = ptr<T>(Etb, bj);
        for (i64 i = TID; i < 2 * n; i += NT) Dt[i] = 0;
        for (i64 i = TID; i < n; i += NT) Et[2 * i] = d[i];
        for (i64 i = TID; i < n - 1; i += NT) Et[2 * i + 1] = e[i];
    }
}
INST_REAL(bdsvdx_tgk, (i64 n, Buf D, Buf E, Buf Dt, Buf Et, i64 batch), (n, D, E, Dt, Et, batch))

// bdsvdx_abs_eigs (vectors: bdsvdx_reorder_vect): nsv capped at n, S = -Stmp (the TGK's negative eigenvalues,
// ascending, are the singular values descending); with vectors each of Z's first nsv columns (TGK's eigenvectors,
// 2n long) becomes U above V: upper, U(i) = sqrt(2) z(2i + 1), V(i) = -sqrt(2) z(2i); lower, U(i) = sqrt(2) z(2i),
// V(i) = -sqrt(2) z(2i + 1). Stmp then serves as the column's copy.
template <class T> __device__ void bdsvdx_fin(int upper, int vect, i64 n, Buf nsvb, Buf Sb, Buf Zb, i64 ldz, Buf Stb,
                                              i64 batch) {
    BATCH {
        Ints nsvp = iptr(nsvb, bj);
        i64 nsv = nsvp.get(0);
        __syncthreads();
        if (nsv > n) {
            nsv = n;
            if (TID == 0) nsvp.set(0, n);
        }
        T *S = ptr<T>(Sb, bj), *work = ptr<T>(Stb, bj);
        for (i64 i = TID; i < nsv; i += NT) S[i] = -work[i];
        __syncthreads();
        if (vect) {
            T *Z = ptr<T>(Zb, bj);
            const T scl = T(sqrt(2.0));
            for (i64 j = 0; j < nsv; j++) {
                for (i64 i = TID; i < 2 * n; i += NT) work[i] = Z[i + j * ldz];
                __syncthreads();
                for (i64 i = TID; i < n; i += NT) {
                    if (upper) {
                        Z[i + j * ldz] = work[2 * i + 1] * scl;
                        Z[(n + i) + j * ldz] = -work[2 * i] * scl;
                    } else {
                        Z[i + j * ldz] = work[2 * i] * scl;
                        Z[(n + i) + j * ldz] = -work[2 * i + 1] * scl;
                    }
                }
                __syncthreads();
            }
        }
        __syncthreads();
    }
}
INST_REAL(bdsvdx_fin, (int upper, int vect, i64 n, Buf nsv, Buf S, Buf Z, i64 ldz, Buf St, i64 batch),
          (upper, vect, n, nsv, S, Z, ldz, St, batch))

// syev_scalar_case (n = 1): D = real(A(0, 0)), and A(0, 0) = 1 with vectors.
template <class T> __device__ void syev_scalar(int vect, Buf Ab, Buf Db, i64 batch) {
    typedef typename tr<T>::R R;
    BATCH {
        if (TID == 0) {
            T *A = ptr<T>(Ab, bj);
            ptr<R>(Db, bj)[0] = re(A[0]);
            if (vect) A[0] = mk<T>(1);
        }
    }
}
INST(syev_scalar, (int vect, Buf A, Buf D, i64 batch), (vect, A, D, batch))

// gesvdx's thin SVD: the k x k triangle of A (upper when `upper`, with the diagonal) into T, the other triangle
// zeroed (copy_mat and set_zero with uplo).
template <class T> __device__ void gesvdx_tri(int upper, i64 k, Buf Ab, i64 lda, Buf Tb, i64 batch) {
    BATCH {
        const T *A = ptr<T>(Ab, bj);
        T *Tm = ptr<T>(Tb, bj);
        for (i64 x = TID; x < k * k; x += NT) {
            i64 i = x % k, j = x / k;
            bool keep = upper ? i <= j : i >= j;
            Tm[i + j * k] = keep ? A[i + j * lda] : zero<T>();
        }
    }
}
INST(gesvdx_tri, (int upper, i64 k, Buf A, i64 lda, Buf T, i64 batch), (upper, k, A, lda, T, batch))

// gesvdx's vectors from bdsvdx's Z (2k x nsv, U above V; reals): the rows x cols X zeroed, then rows `off`..
// off + k of Z's first nsv columns copied into it (trans: transposed, X(j, i) = Z(off + i, j); copy_trans_mat).
template <class T>
__device__ void gesvdx_copyz(int trans, i64 rows, i64 cols, i64 k, i64 nsv, i64 off, Buf Zb, i64 ldz, Buf Xb, i64 ldx,
                             i64 batch) {
    typedef typename tr<T>::R R;
    BATCH {
        const R *Z = ptr<R>(Zb, bj);
        T *X = ptr<T>(Xb, bj);
        for (i64 x = TID; x < rows * cols; x += NT) X[x % rows + (x / rows) * ldx] = zero<T>();
        __syncthreads();
        for (i64 x = TID; x < k * nsv; x += NT) {
            i64 i = x % k, j = x / k;
            T v = mk<T>(Z[off + i + j * ldz]);
            if (trans)
                X[j + i * ldx] = v;
            else
                X[i + j * ldx] = v;
        }
        __syncthreads();
    }
}
INST(gesvdx_copyz,
     (int trans, i64 rows, i64 cols, i64 k, i64 nsv, i64 off, Buf Z, i64 ldz, Buf X, i64 ldx, i64 batch),
     (trans, rows, cols, k, nsv, off, Z, ldz, X, ldx, batch))

