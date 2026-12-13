// Kernels of the preconditioners, iterative triangular solves and tridiagonal solvers (precond.rs, solve.rs,
// itilu0.rs, gtsv.rs): rocSPARSE's csrilu0, csric0, bsrilu0 and bsric0, csritsv's Jacobi iterations, csritilu0's
// algorithms, strided copies and rocSPARSE's interleaved tridiagonal and pentadiagonal batch solvers.
#include "common.cuh"

// y = alpha * x.
#define SCALE_COPY_P(T) int64_t n, Scal<T> alpha, const T* x, T* y
template <class T> __device__ void scale_copy(SCALE_COPY_P(T)) {
    T a = alpha.get();
    GRID_LOOP(i, n) y[i] = a * x[i];
}
INST_T(scale_copy, SCALE_COPY_P, (n, alpha, x, y))

// The columns 0..cols of rows 0..rows of a row-major array with leading dimension lds, to one with ldd.
#define STRIDED_COPY_P(T) int64_t rows, int64_t cols, const T* src, int64_t lds, T* dst, int64_t ldd
template <class T> __device__ void strided_copy(STRIDED_COPY_P(T)) {
    GRID_LOOP(k, rows * cols) {
        int64_t i = k / cols, j = k % cols;
        dst[i * ldd + j] = src[i * lds + j];
    }
}
INST_T(strided_copy, STRIDED_COPY_P, (rows, cols, src, lds, dst, ldd))

// --- csritsv: Jacobi iterations on a triangle ---

// The inverse of the diagonal of each row (conjugated for conj) into `inv` (when not null); 1 and a zero pivot
// where it is missing or zero.
#define ITSV_INVDIAG_P(T, I, J) \
    int64_t m, const I* ptr, const J* ind, const T* val, int64_t base, int32_t conjugate, T* inv, J* piv
template <class T, class I, class J> __device__ void itsv_invdiag(ITSV_INVDIAG_P(T, I, J)) {
    GRID_LOOP(i, m) {
        int64_t found = -1;
        for (int64_t k = (int64_t)ptr[i] - base; k < (int64_t)ptr[i + 1] - base; k++)
            if ((int64_t)ind[k] - base == i) {
                found = k;
                break;
            }
        T v = found >= 0 ? cj(val[found], conjugate) : zero<T>();
        if (v == zero<T>()) {
            atomic_min_idx(piv, i + base);
            if (inv) inv[i] = one<T>();
        } else if (inv) {
            inv[i] = one<T>() / v;
        }
    }
}
INST_TIJ(itsv_invdiag, ITSV_INVDIAG_P, (m, ptr, ind, val, base, conjugate, inv, piv))

// Whether column j of row i is in the triangle (the diagonal when `diag`).
__device__ __forceinline__ bool in_triangle(int64_t i, int64_t j, int32_t upper, int32_t diag) {
    return upper ? (j > i || (diag && j == i)) : (j < i || (diag && j == i));
}

// r = alpha * x - T y for the triangle T (rows of the matrix: no transpose).
#define ITSV_RESID_P(T, I, J)                                                                                \
    int64_t m, const I* ptr, const J* ind, const T* val, int64_t base, int32_t upper, int32_t diag, Scal<T> alpha, \
        const T* x, const T* y, T* r
template <class T, class I, class J> __device__ void itsv_resid(ITSV_RESID_P(T, I, J)) {
    T a = alpha.get();
    GRID_LOOP(i, m) {
        T s = zero<T>();
        for (int64_t k = (int64_t)ptr[i] - base; k < (int64_t)ptr[i + 1] - base; k++) {
            int64_t j = (int64_t)ind[k] - base;
            if (in_triangle(i, j, upper, diag)) s += val[k] * y[j];
        }
        r[i] = a * x[i] - s;
    }
}
INST_TIJ(itsv_resid, ITSV_RESID_P, (m, ptr, ind, val, base, upper, diag, alpha, x, y, r))

// r -= op(T) y for a transposed triangle, r holding alpha * x: each entry scattered.
#define ITSV_RESID_T_P(T, I, J)                                                                            \
    int64_t m, const I* ptr, const J* ind, const T* val, int64_t base, int32_t upper, int32_t diag, \
        int32_t conjugate, const T* y, T* r
template <class T, class I, class J> __device__ void itsv_resid_t(ITSV_RESID_T_P(T, I, J)) {
    GRID_LOOP(i, m) {
        T yi = y[i];
        for (int64_t k = (int64_t)ptr[i] - base; k < (int64_t)ptr[i + 1] - base; k++) {
            int64_t j = (int64_t)ind[k] - base;
            if (in_triangle(i, j, upper, diag)) atomic_add(&r[j], -(cj(val[k], conjugate) * yi));
        }
    }
}
INST_TIJ(itsv_resid_t, ITSV_RESID_T_P, (m, ptr, ind, val, base, upper, diag, conjugate, y, r))

// atomicMax of a non-negative double (its bits order as unsigned integers).
__device__ __forceinline__ void atomic_max_pos(double* p, double v) {
    atomicMax((unsigned long long*)p, (unsigned long long)__double_as_longlong(v));
}

// nrm = max |r| (with y: max |r - y|), and y += inv * r (non-unit) or y = r (unit, inv null).
#define ITSV_UPDATE_P(T) int64_t m, const T* r, T* y, const T* inv, int32_t diff, int32_t update, double* nrm
template <class T> __device__ void itsv_update(ITSV_UPDATE_P(T)) {
    GRID_LOOP(i, m) {
        T ri = r[i];
        double e = diff ? (double)absval(ri - y[i]) : (double)absval(ri);
        if (nrm) atomic_max_pos(nrm, e);
        if (update) y[i] = inv ? y[i] + inv[i] * ri : ri;
    }
}
INST_T(itsv_update, ITSV_UPDATE_P, (m, r, y, inv, diff, update, nrm))

// --- csritilu0: rocSPARSE 7.2.4's iterative ILU(0) algorithms (precond/itilu0/) ---
//
// Blocks of ITL_BLOCK threads; a block owns ITL_BLOCK rows, each served by a group of `wf` lanes (rocSPARSE's
// WFSIZE): row 1024 b + w + (1024 / wf) l of group w, l < wf, the group's lanes striding over the row's entries.

#define ITL_BLOCK 1024
// The kernels of blocks of ITL_BLOCK threads, as INST_T.
#define ITL_INST(name, t, T, PARAMS, ARGS) \
    extern "C" __global__ void __launch_bounds__(ITL_BLOCK) name##_##t(PARAMS(T)) { name<T> ARGS; }
#define ITL_INST_T(name, PARAMS, ARGS)           \
    ITL_INST(name, s, float, PARAMS, ARGS)       \
    ITL_INST(name, d, double, PARAMS, ARGS)      \
    ITL_INST(name, c, cf, PARAMS, ARGS)          \
    ITL_INST(name, z, cd, PARAMS, ARGS)

// rocSPARSE's complex arithmetic (rocsparse-complex-types.h): fma by parts, multiplication by fma, division by
// the squared modulus, and the scaled modulus.
__device__ __forceinline__ float itl_fma(float p, float q, float r) { return fmaf(p, q, r); }
__device__ __forceinline__ double itl_fma(double p, double q, double r) { return fma(p, q, r); }
template <class R> __device__ __forceinline__ cplx<R> itl_fma(cplx<R> p, cplx<R> q, cplx<R> r) {
    return {itl_fma(-p.y, q.y, itl_fma(p.x, q.x, r.x)), itl_fma(p.x, q.y, itl_fma(p.y, q.x, r.y))};
}
__device__ __forceinline__ float itl_mul(float a, float b) { return a * b; }
__device__ __forceinline__ double itl_mul(double a, double b) { return a * b; }
template <class R> __device__ __forceinline__ cplx<R> itl_mul(cplx<R> a, cplx<R> b) {
    return {itl_fma(a.x, b.x, -a.y * b.y), itl_fma(a.y, b.x, a.x * b.y)};
}
__device__ __forceinline__ float itl_div(float a, float b) { return a / b; }
__device__ __forceinline__ double itl_div(double a, double b) { return a / b; }
template <class R> __device__ __forceinline__ cplx<R> itl_div(cplx<R> a, cplx<R> b) {
    R s = (R)1 / itl_fma(b.x, b.x, b.y * b.y);
    return {itl_fma(a.x, b.x, a.y * b.y) * s, itl_fma(a.y, b.x, -a.x * b.y) * s};
}
__device__ __forceinline__ float itl_abs(float a) { return a < 0.0f ? -a : a; }
__device__ __forceinline__ double itl_abs(double a) { return a < 0.0 ? -a : a; }
template <class R> __device__ __forceinline__ R itl_abs(cplx<R> z) {
    R re = itl_abs(z.x), im = itl_abs(z.y);
    if (re > im) {
        im /= re;
        return re * sqrt(im * im + 1);
    }
    if (im) {
        re /= im;
        return im * sqrt(re * re + 1);
    }
    return 0;
}
// std::max, as rocsparse::max.
template <class R> __device__ __forceinline__ R itl_max(R a, R b) { return a < b ? b : a; }
template <class R> __device__ __forceinline__ bool itl_finite(R v) { return !isinf(v) && !isnan(v); }

// atomicMax of a non-negative value (its bits order as unsigned integers).
__device__ __forceinline__ void itl_atomic_max(float* p, float v) { atomicMax((unsigned int*)p, __float_as_uint(v)); }
__device__ __forceinline__ void itl_atomic_max(double* p, double v) {
    atomicMax((unsigned long long*)p, (unsigned long long)__double_as_longlong(v));
}

// The largest `v` of the block, in every thread; every thread of the block calls it.
template <class R> __device__ R itl_block_max(R v) {
    __shared__ R sh[32];
    for (int o = 16; o > 0; o >>= 1) v = itl_max(v, __shfl_xor_sync(0xffffffffu, v, o));
    int w = threadIdx.x >> 5, l = threadIdx.x & 31;
    __syncthreads();
    if (l == 0) sh[w] = v;
    __syncthreads();
    v = l < (int)(blockDim.x >> 5) ? sh[l] : (R)0;
    for (int o = 16; o > 0; o >>= 1) v = itl_max(v, __shfl_xor_sync(0xffffffffu, v, o));
    __syncthreads();
    return v;
}

// nrm = max(nrm, max |x| (with y: |x - y|) / nrm0) over n values (nrm0 null: not divided); rocSPARSE's nrminf and
// nrminf_diff (common.cpp), without a check for finite values.
#define ITL_NRM_P(T) \
    int64_t n, const T* x, const T* y, typename num<T>::real* nrm, const typename num<T>::real* nrm0
template <class T> __device__ void itl_nrm(ITL_NRM_P(T)) {
    typedef typename num<T>::real R;
    int64_t i = (int64_t)blockIdx.x * blockDim.x + threadIdx.x;
    R v = 0;
    if (i < n) v = itl_abs(y ? x[i] - y[i] : x[i]);
    v = itl_block_max(v);
    if (threadIdx.x == 0) itl_atomic_max(nrm, nrm0 ? v / nrm0[0] : v);
}
ITL_INST_T(itl_nrm, ITL_NRM_P, (n, x, y, nrm, nrm0))

// dst[i] = src[perm[i]] (scatter 0) or dst[perm[i]] = src[i] (scatter 1), i < n: rocSPARSE's get_permuted_array and
// set_permuted_array.
#define ITL_PERMUTE_P(T) int64_t n, const int32_t* perm, const T* src, T* dst, int32_t scatter
template <class T> __device__ void itl_permute(ITL_PERMUTE_P(T)) {
    GRID_LOOP(i, n) {
        if (scatter) dst[perm[i]] = src[i];
        else dst[i] = src[perm[i]];
    }
}
INST_T(itl_permute, ITL_PERMUTE_P, (n, perm, src, dst, scatter))

// The pattern's parts, per row i: `lout` (when not null) gets the position of the first entry of column >= i (in
// place, rocSPARSE's lptr_end) or the number of entries left of the diagonal (split); `ucnt[j]` (when not null)
// counts the entries right of the diagonal in column j. counters: [0] entries right of the diagonal, [1] diagonal
// entries, [2] rows without a diagonal entry.
extern "C" __global__ void itl_count(int64_t m, const int32_t* ptr, const int32_t* ind, int32_t base, int32_t* lout,
                                     int32_t split, int32_t* ucnt, int32_t* counters) {
    GRID_LOOP(i, m) {
        int32_t b = ptr[i] - base, e = ptr[i + 1] - base;
        int32_t l = 0, u = 0, d = 0, first = e;
        for (int32_t k = b; k < e; k++) {
            int64_t j = ind[k] - base;
            if (j >= i && first == e) first = k;
            if (j < i) l++;
            else if (j > i) {
                u++;
                if (ucnt && j < m) atomicAdd(&ucnt[j], 1);
            } else d++;
        }
        if (lout) lout[i] = split ? l : first;
        if (u) atomicAdd(&counters[0], u);
        if (d) atomicAdd(&counters[1], d);
        if (!d) atomicAdd(&counters[2], 1);
    }
}

// v[0..n) becomes its exclusive prefix sums and v[n] the total, by one block of 1024 threads.
extern "C" __global__ void itl_scan(int64_t n, int32_t* v) {
    __shared__ int32_t s[1024];
    __shared__ int32_t carry;
    if (threadIdx.x == 0) carry = 0;
    __syncthreads();
    for (int64_t start = 0; start < n; start += 1024) {
        int64_t i = start + threadIdx.x;
        int32_t own = i < n ? v[i] : 0;
        s[threadIdx.x] = own;
        __syncthreads();
        for (int off = 1; off < 1024; off *= 2) {
            int32_t t = threadIdx.x >= off ? s[threadIdx.x - off] : 0;
            __syncthreads();
            s[threadIdx.x] += t;
            __syncthreads();
        }
        if (i < n) v[i] = s[threadIdx.x] - own + carry;
        __syncthreads();
        if (threadIdx.x == 0) carry += s[1023];
        __syncthreads();
    }
    if (threadIdx.x == 0) v[n] = carry;
}

// v[j] = v[j - 1] for 0 < j <= n and v[0] = 0, by one block of 1024 threads: column ends back to column starts.
extern "C" __global__ void itl_shift(int64_t n, int32_t* v) {
    for (int64_t top = n; top >= 1; top -= 1024) {
        int64_t j = top - threadIdx.x;
        int32_t t = j >= 1 ? v[j - 1] : 0;
        __syncthreads();
        if (j >= 1) v[j] = t;
        __syncthreads();
    }
    if (threadIdx.x == 0) v[0] = 0;
}

// The parts' indices, per row i, after itl_count and itl_scan: the entries right of the diagonal go to the columns
// of U at `ucur` (each column's next free slot, advanced), as their row (uind) and position in A (uperm); with
// `lptr`, the entries left of it to row i of L (lind, lperm) and the diagonal's position to dperm[i]; with `coo`,
// each entry's row.
extern "C" __global__ void itl_fill(int64_t m, const int32_t* ptr, const int32_t* ind, int32_t base,
                                    const int32_t* lptr, int32_t* lind, int32_t* lperm, int32_t* dperm, int32_t* ucur,
                                    int32_t* uind, int32_t* uperm, int32_t* coo) {
    GRID_LOOP(i, m) {
        int32_t b = ptr[i] - base, e = ptr[i + 1] - base;
        int32_t l = lptr ? lptr[i] : 0;
        bool diag = false;
        for (int32_t k = b; k < e; k++) {
            int64_t j = ind[k] - base;
            if (coo) coo[k] = (int32_t)i;
            if (j > i) {
                if (j >= m) continue;
                int32_t p = atomicAdd(&ucur[j], 1);
                uind[p] = (int32_t)i;
                uperm[p] = k;
            } else if (!lptr) {
                continue;
            } else if (j < i) {
                lind[l] = (int32_t)j;
                lperm[l++] = k;
            } else if (!diag) {
                dperm[i] = k;
                diag = true;
            }
        }
    }
}

// Each column of U (uptr's ranges) in increasing position in A, that is increasing row: a heap sort of (uperm,
// uind) per column.
extern "C" __global__ void itl_sort(int64_t m, const int32_t* uptr, int32_t* uind, int32_t* uperm) {
    GRID_LOOP(j, m) {
        int32_t b = uptr[j], n = uptr[j + 1] - b;
        int32_t *key = uperm + b, *val = uind + b;
        auto sift = [&](int32_t root, int32_t end) {
            while (2 * root + 1 < end) {
                int32_t c = 2 * root + 1;
                if (c + 1 < end && key[c + 1] > key[c]) c++;
                if (key[root] >= key[c]) return;
                int32_t tk = key[root], tv = val[root];
                key[root] = key[c];
                val[root] = val[c];
                key[c] = tk;
                val[c] = tv;
                root = c;
            }
        };
        for (int32_t s = n / 2 - 1; s >= 0; s--) sift(s, n);
        for (int32_t end = n - 1; end > 0; end--) {
            int32_t tk = key[0], tv = val[0];
            key[0] = key[end];
            val[0] = val[end];
            key[end] = tk;
            val[end] = tv;
            sift(0, end);
        }
    }
}

// --- the in-place algorithm (rocsparse_csritilu0_async_inplace.cpp): one array holds L and U on A's pattern ---

// Entry k = (i, j) of A updated in place from the current values (device_calculate, :75-166): with `resid`, rn gets
// |(LU)_ij - a_ij| first when finite; the new value is stored when finite.
template <class T>
__device__ __forceinline__ void itl_inplace_entry(int64_t i, int64_t j, int64_t k, const int32_t* ptr,
                                                  const int32_t* ind, const T* a, int32_t base, const int32_t* lend,
                                                  const int32_t* uptr, const int32_t* uind, const int32_t* uperm,
                                                  T* lu, bool resid, typename num<T>::real& rn) {
    typedef typename num<T>::real R;
    T val = a[k];
    const int32_t uend = uptr[j + 1], le = lend[i];
    const T diag = lu[lend[j]];
    int32_t kx = ptr[i] - base, ky = uptr[j];
    T sum = zero<T>();
    while (kx < le && ky < uend) {
        int32_t jx = ind[kx] - base, jy = uind[ky];
        if (jx == jy) sum = itl_fma(lu[kx], lu[uperm[ky]], sum);
        kx = jx <= jy ? kx + 1 : kx;
        ky = jx >= jy ? ky + 1 : ky;
    }
    T tmp = val;
    val = val - sum;
    if (i > j) val = itl_div(val, diag);
    if (resid) {
        sum = sum - tmp;
        for (; ky < uend; ++ky)
            if (uind[ky] == i) {
                sum += lu[uperm[ky]];
                break;
            }
        for (; kx < le; ++kx)
            if (ind[kx] - base == j) {
                sum = itl_fma(lu[kx], diag, sum);
                break;
            }
        if (i == j) sum += diag;
        R ab = itl_abs(sum);
        if (itl_finite(ab)) rn = rn > ab ? rn : ab;
    }
    R av = itl_abs(val);
    if (itl_finite(av)) lu[k] = val;
}

// One in-place sweep (kernel_calculate, :170-256, or with `coo` kernel_calculate_coo, :331-399: 64 entries per
// thread); with nrm, nrm = max(nrm, max residual / nrm0).
#define ITL_INPLACE_P(T)                                                                                           \
    int64_t m, int64_t nnz, const int32_t* ptr, const int32_t* ind, const T* a, int32_t base, const int32_t* lend, \
        const int32_t* uptr, const int32_t* uind, const int32_t* uperm, const int32_t* coo, int32_t wf, T* lu,     \
        typename num<T>::real* nrm, const typename num<T>::real* nrm0
template <class T> __device__ void itl_inplace(ITL_INPLACE_P(T)) {
    typedef typename num<T>::real R;
    R rn = 0;
    bool resid = nrm != nullptr;
    if (coo) {
        int64_t id = (int64_t)blockIdx.x * (ITL_BLOCK * 64) + threadIdx.x;
        for (int r = 0; r < 64; ++r, id += ITL_BLOCK)
            if (id < nnz) itl_inplace_entry(coo[id], ind[id] - base, id, ptr, ind, a, base, lend, uptr, uind, uperm, lu, resid, rn);
    } else {
        int32_t nid = ITL_BLOCK / wf, lid = threadIdx.x & (wf - 1), wid = threadIdx.x / wf;
        int64_t i0 = (int64_t)ITL_BLOCK * blockIdx.x + wid;
        for (int32_t l = 0; l < wf; ++l) {
            int64_t i = i0 + (int64_t)nid * l;
            if (i >= m) continue;
            for (int64_t k = ptr[i] - base + lid; k < ptr[i + 1] - base; k += wf)
                itl_inplace_entry(i, (int64_t)(ind[k] - base), k, ptr, ind, a, base, lend, uptr, uind, uperm, lu, resid, rn);
        }
    }
    if (resid) {
        rn = itl_block_max(rn);
        if (threadIdx.x == 0) itl_atomic_max(nrm, rn / nrm0[0]);
    }
}
ITL_INST_T(itl_inplace, ITL_INPLACE_P, (m, nnz, ptr, ind, a, base, lend, uptr, uind, uperm, coo, wf, lu, nrm, nrm0))

// --- the split algorithms (rocsparse_csritilu0x_{sync,async,sync_fusion}.cpp): L strictly lower by rows (lptr,
// lind), U strictly upper by columns (uptr, uind) and D, their values one array x = [L | U | D] ---

#define ITL_SPLIT_P(T)                                                                                     \
    int64_t m, const int32_t *ptr, const int32_t *ind, const T *a, int32_t base, const int32_t *lptr,       \
        const int32_t *lind, const int32_t *uptr, const int32_t *uind, int32_t lnnz, int32_t unnz, int32_t wf
#define ITL_SPLIT_A ptr, ind, a, base, lptr, lind, uptr, uind, lnnz, unnz

// sum_{c < min(row, col)} l_rc u_cc' by a merge of row `row` of L and column `col` of U (sparse_dotproduct,
// csritilu0x_driver.hpp:330-352); i and j stop where the merge did.
template <class T>
__device__ __forceinline__ T itl_dot(const int32_t* lind, const T* lv, int32_t nl, const int32_t* uind, const T* uv,
                                     int32_t nu, int32_t& i, int32_t& j) {
    T s = zero<T>();
    while (i < nl && j < nu) {
        int32_t jx = lind[i], jy = uind[j];
        if (jx == jy) s = itl_fma(lv[i], uv[j], s);
        i = jx <= jy ? i + 1 : i;
        j = jx >= jy ? j + 1 : j;
    }
    return s;
}

// (LU)_{row,col} from the dot product and where its merge stopped (kernel_nrm_residual, sync.cpp:92-118).
template <class T>
__device__ __forceinline__ T itl_lu(T sum, int64_t row, int64_t col, const int32_t* lind, const T* lv, int32_t nl,
                                    int32_t i, const int32_t* uind, const T* uv, int32_t nu, int32_t j, const T* dv) {
    if (j < nu) {
        for (int32_t h = j; h < nu; ++h)
            if (uind[h] == row) {
                sum += uv[h];
                break;
            }
    } else if (i < nl) {
        for (int32_t h = i; h < nl; ++h)
            if (lind[h] == col) {
                sum += itl_mul(lv[h], dv[col]);
                break;
            }
    }
    if (row == col) sum += dv[col];
    return sum;
}

// Stores s at (row, col): in L, U (searched from where the merge stopped) or D.
template <class T>
__device__ __forceinline__ void itl_store(T s, int64_t row, int64_t col, const int32_t* lind, T* lv, int32_t nl,
                                          int32_t i, const int32_t* uind, T* uv, int32_t nu, int32_t j, T* dv,
                                          const T* l0, const T* u0, const T* d0, typename num<T>::real* corr) {
    typedef typename num<T>::real R;
    R t = 0;
    bool found = false;
    if (row > col) {
        for (int32_t h = i; h < nl; ++h)
            if (lind[h] == col) {
                lv[h] = s;
                if (corr) t = itl_abs(l0[h] - s), found = true;
                break;
            }
    } else if (row < col) {
        for (int32_t h = j; h < nu; ++h)
            if (uind[h] == row) {
                uv[h] = s;
                if (corr) t = itl_abs(u0[h] - s), found = true;
                break;
            }
    } else {
        dv[col] = s;
        if (corr) t = itl_abs(d0[col] - s), found = true;
    }
    if (found && itl_finite(t)) *corr = itl_max(*corr, t);
}

// One Jacobi sweep of sync_split (kernel_correction, sync.cpp:214-316): x1 from x0, an entry not finite left as
// it was in x1.
#define ITL_SWEEP_P(T) ITL_SPLIT_P(T), const T *x0, T *x1
template <class T> __device__ void itl_sweep(ITL_SWEEP_P(T)) {
    const T *l0 = x0, *u0 = x0 + lnnz, *d0 = x0 + lnnz + unnz;
    T *l1 = x1, *u1 = x1 + lnnz, *d1 = x1 + lnnz + unnz;
    int32_t nid = ITL_BLOCK / wf, lid = threadIdx.x & (wf - 1), wid = threadIdx.x / wf;
    for (int64_t row = (int64_t)ITL_BLOCK * blockIdx.x + wid; row < (int64_t)ITL_BLOCK * (blockIdx.x + 1); row += nid) {
        if (row >= m) continue;
        int32_t lb = lptr[row], nl = lptr[row + 1] - lb;
        for (int64_t k = ptr[row] - base + lid; k < ptr[row + 1] - base; k += wf) {
            int64_t col = ind[k] - base;
            int32_t ub = uptr[col], nu = uptr[col + 1] - ub, i = 0, j = 0;
            T sum = itl_dot(lind + lb, l0 + lb, nl, uind + ub, u0 + ub, nu, i, j);
            T s = a[k] - sum;
            if (row > col) s = itl_div(s, d0[col]);
            if (itl_finite(itl_abs(s)))
                itl_store<T>(s, row, col, lind + lb, l1 + lb, nl, i, uind + ub, u1 + ub, nu, j, d1, nullptr, nullptr,
                             nullptr, nullptr);
        }
    }
}
ITL_INST_T(itl_sweep, ITL_SWEEP_P, (m, ITL_SPLIT_A, wf, x0, x1))

// nrm = max(nrm, max |a - LU| / nrm0) over the finite residuals of x (kernel_nrm_residual, sync.cpp:36-141).
#define ITL_RESID_P(T) ITL_SPLIT_P(T), const T *x, typename num<T>::real *nrm, const typename num<T>::real *nrm0
template <class T> __device__ void itl_resid(ITL_RESID_P(T)) {
    typedef typename num<T>::real R;
    const T *lv = x, *uv = x + lnnz, *dv = x + lnnz + unnz;
    int32_t nid = ITL_BLOCK / wf, lid = threadIdx.x & (wf - 1), wid = threadIdx.x / wf;
    R rn = 0;
    for (int64_t row = (int64_t)ITL_BLOCK * blockIdx.x + wid; row < (int64_t)ITL_BLOCK * (blockIdx.x + 1); row += nid) {
        if (row >= m) continue;
        int32_t lb = lptr[row], nl = lptr[row + 1] - lb;
        for (int64_t k = ptr[row] - base + lid; k < ptr[row + 1] - base; k += wf) {
            int64_t col = ind[k] - base;
            int32_t ub = uptr[col], nu = uptr[col + 1] - ub, i = 0, j = 0;
            T sum = itl_dot(lind + lb, lv + lb, nl, uind + ub, uv + ub, nu, i, j);
            sum = itl_lu(sum, row, col, lind + lb, lv + lb, nl, i, uind + ub, uv + ub, nu, j, dv);
            R t = itl_abs(a[k] - sum);
            if (itl_finite(t)) rn = rn > t ? rn : t;
        }
    }
    rn = itl_block_max(rn);
    if (threadIdx.x == 0) itl_atomic_max(nrm, rn / nrm0[0]);
}
ITL_INST_T(itl_resid, ITL_RESID_P, (m, ITL_SPLIT_A, wf, x, nrm, nrm0))

// One in-place sweep of async_split (kernel_correction and kernel_correction_no_norm, async.cpp:37-389): each
// entry from the current values, its residual first (with nrm), stored when finite.
#define ITL_ASYNC_P(T) ITL_SPLIT_P(T), T *x, typename num<T>::real *nrm, const typename num<T>::real *nrm0
template <class T> __device__ void itl_async(ITL_ASYNC_P(T)) {
    typedef typename num<T>::real R;
    T *lv = x, *uv = x + lnnz, *dv = x + lnnz + unnz;
    int32_t nid = ITL_BLOCK / wf, lid = threadIdx.x & (wf - 1), wid = threadIdx.x / wf;
    R rn = 0;
    for (int64_t row = (int64_t)ITL_BLOCK * blockIdx.x + wid; row < (int64_t)ITL_BLOCK * (blockIdx.x + 1); row += nid) {
        if (row >= m) continue;
        int32_t lb = lptr[row], nl = lptr[row + 1] - lb;
        for (int64_t k = ptr[row] - base + lid; k < ptr[row + 1] - base; k += wf) {
            int64_t col = ind[k] - base;
            int32_t ub = uptr[col], nu = uptr[col + 1] - ub, i = 0, j = 0;
            T sum = itl_dot(lind + lb, lv + lb, nl, uind + ub, uv + ub, nu, i, j);
            T s = a[k] - sum;
            if (row > col) s = itl_div(s, dv[col]);
            if (nrm) {
                sum = itl_lu(sum, row, col, lind + lb, lv + lb, nl, i, uind + ub, uv + ub, nu, j, dv);
                R t = itl_abs(a[k] - sum);
                if (itl_finite(t)) rn = rn > t ? rn : t;
            }
            if (itl_finite(itl_abs(s)))
                itl_store<T>(s, row, col, lind + lb, lv + lb, nl, i, uind + ub, uv + ub, nu, j, dv, nullptr, nullptr,
                             nullptr, nullptr);
        }
    }
    if (nrm) {
        rn = itl_block_max(rn);
        if (threadIdx.x == 0) itl_atomic_max(nrm, rn / nrm0[0]);
    }
}
ITL_INST_T(itl_async, ITL_ASYNC_P, (m, ITL_SPLIT_A, wf, x, nrm, nrm0))

// Up to `niter` Jacobi sweeps of each block's rows on their own (sync_fusion.cpp:34-350, kernel and
// kernel_freerun): each sweep computes x1 from x0 (an L entry over a zero pivot becomes 0), then copies the block's
// rows of L, columns of U and D back to x0; with the norms, the block's correction and residual of that sweep
// (divided by nrm0), and with `stop` the block stops once they are within tol. nrm_corr and nrm_resid get the
// blocks' last norms, local_iter the most sweeps a block made.
#define ITL_FUSED_P(T)                                                                                            \
    ITL_SPLIT_P(T), T *x0, T *x1, int32_t niter, int32_t stop, int32_t want_corr, int32_t want_resid,             \
        typename num<T>::real tol, int32_t *local_iter, typename num<T>::real *nrm_corr,                        \
        typename num<T>::real *nrm_resid, const typename num<T>::real *nrm0
template <class T> __device__ void itl_fused(ITL_FUSED_P(T)) {
    typedef typename num<T>::real R;
    T *l0 = x0, *u0 = x0 + lnnz, *d0 = x0 + lnnz + unnz;
    T *l1 = x1, *u1 = x1 + lnnz, *d1 = x1 + lnnz + unnz;
    int32_t nid = ITL_BLOCK / wf, lid = threadIdx.x & (wf - 1), wid = threadIdx.x / wf;
    int64_t first = (int64_t)ITL_BLOCK * blockIdx.x + wid, last = (int64_t)ITL_BLOCK * (blockIdx.x + 1);
    R nc = 0, nr = 0;
    int32_t iter = 0;
    for (; iter < niter; ++iter) {
        nc = 0;
        nr = 0;
        for (int64_t row = first; row < last; row += nid) {
            if (row >= m) continue;
            int32_t lb = lptr[row], nl = lptr[row + 1] - lb;
            for (int64_t k = ptr[row] - base + lid; k < ptr[row + 1] - base; k += wf) {
                int64_t col = ind[k] - base;
                int32_t ub = uptr[col], nu = uptr[col + 1] - ub, i = 0, j = 0;
                T sum = itl_dot(lind + lb, l0 + lb, nl, uind + ub, u0 + ub, nu, i, j);
                T s = a[k] - sum;
                if (row > col) s = itl_abs(d0[col]) > 0 ? itl_div(s, d0[col]) : zero<T>();
                if (!itl_finite(itl_abs(s))) continue;
                itl_store<T>(s, row, col, lind + lb, l1 + lb, nl, i, uind + ub, u1 + ub, nu, j, d1, l0 + lb, u0 + ub,
                             d0, want_corr ? &nc : nullptr);
                if (want_resid) {
                    T r = itl_lu(sum, row, col, lind + lb, l0 + lb, nl, i, uind + ub, u0 + ub, nu, j, d0);
                    R t = itl_abs(a[k] - r);
                    if (itl_finite(t)) nr = itl_max(nr, t);
                }
            }
        }
        __syncthreads();
        if (want_corr) nc = itl_block_max(nc) / nrm0[0];
        if (want_resid) nr = itl_block_max(nr) / nrm0[0];
        for (int64_t row = first; row < last; row += nid) {
            if (row >= m) continue;
            for (int32_t h = lptr[row] + lid; h < lptr[row + 1]; h += wf) l0[h] = l1[h];
            for (int32_t h = uptr[row] + lid; h < uptr[row + 1]; h += wf) u0[h] = u1[h];
            if (lid == 0) d0[row] = d1[row];
        }
        __syncthreads();
        if (stop) {
            bool done = want_corr && want_resid ? (nc <= tol && nr <= tol) : want_corr ? nc <= tol : nr <= tol;
            if (done) break;
        }
    }
    if (threadIdx.x == 0) {
        if (stop) atomicMax(local_iter, iter + 1);
        if (want_corr) itl_atomic_max(nrm_corr, nc);
        if (want_resid) itl_atomic_max(nrm_resid, nr);
    }
}
ITL_INST_T(itl_fused, ITL_FUSED_P,
           (m, ITL_SPLIT_A, wf, x0, x1, niter, stop, want_corr, want_resid, tol, local_iter, nrm_corr, nrm_resid, nrm0))

// x = conj(x) over n values.
#define CONJ_P(T) int64_t n, T* x
template <class T> __device__ void conj_inplace(CONJ_P(T)) {
    GRID_LOOP(i, n) x[i] = conj(x[i]);
}
INST_T(conj_inplace, CONJ_P, (n, x))

// dst(i, j) = src(i, j) (conjugated for conj) over rows x cols, element (i, j) of each at i * rs + j * cs.
#define DENSE_COPY_P(T) \
    int64_t rows, int64_t cols, const T* src, int64_t srs, int64_t scs, T* dst, int64_t drs, int64_t dcs, int32_t conjugate
template <class T> __device__ void dense_copy(DENSE_COPY_P(T)) {
    GRID_LOOP(k, rows * cols) {
        int64_t i = k % rows, j = k / rows;
        dst[i * drs + j * dcs] = cj(src[i * srs + j * scs], conjugate);
    }
}
INST_T(dense_copy, DENSE_COPY_P, (rows, cols, src, srs, scs, dst, drs, dcs, conjugate))

// --- csric0 and csrilu0 as rocSPARSE 7.2.4 computes them (precond/csric0_device.h, csrilu0_device.h) ---

#include "amd.cuh"

// A value another warp wrote, read past the (incoherent) L1 cache.
__device__ __forceinline__ float ld_cg(const float* p) { return __ldcg(p); }
__device__ __forceinline__ double ld_cg(const double* p) { return __ldcg(p); }
template <class R> __device__ __forceinline__ cplx<R> ld_cg(const cplx<R>* p) { return {__ldcg(&p->x), __ldcg(&p->y)}; }

// Waits until row `c` is done, then orders the reads after it.
__device__ __forceinline__ void wait_done(const int32_t* done, int32_t c) {
    while (((volatile const int32_t*)done)[c] == 0) {
    }
    __threadfence();
}

// Marks `row` done once the warp's writes are visible.
__device__ __forceinline__ void mark_done(int32_t* done, int32_t row) {
    __syncwarp();
    __threadfence();
    if ((threadIdx.x & 31) == 0) ((volatile int32_t*)done)[row] = 1;
}

// The position of column `col` (with base) in [l, r] of a sorted row, -1 when absent.
__device__ __forceinline__ int32_t find_col(const int32_t* ind, int32_t l, int32_t r, int32_t col) {
    while (l < r) {
        int32_t mid = (l + r) >> 1;
        if (ind[mid] < col) l = mid + 1; else r = mid;
    }
    return (l <= r && ind[l] == col) ? l : -1;
}

// csric0, one warp per row in row order, each waiting on the rows it reads (`done`, zeroed): for each entry j of
// row i left of the diagonal (column c), L_ij = (a_ij - sum_k L_ck conj(L_ik)) * (1 / L_cc), the sum over the
// entries of row c left of its diagonal summed as AMD's 64-lane wavefronts sum them (lane l the entries l, l + 64,
// ...); a zero L_cc ends the row. Then L_ii = sqrt(|a_ii - sum_j L_ij conj(L_ij)|): a real part <= tol^2 (imaginary
// part 0) is a singular pivot (`piv[1]`), a zero result a zero pivot (`piv[0]`). A row c without diagonal makes
// rocSPARSE read entry diag_i - 1 for it, which this does too, and sum over the entries from row c's start to it,
// which span rows c + 1 .. i - 1: those are waited on as well, so that the result is the one of rows done in order
// (rocSPARSE 7.2.4 reads them while they may still be factored). `bins` selects the binary-search kernel
// (rows of more than 1024 entries on gfx950), which also reports a zero L_cc as zero pivot c and checks L_cc against
// tol; the hash kernels do neither.
#define CSRIC0_P(T)                                                                                                \
    int32_t m, const int32_t* ptr, const int32_t* ind, T* val, const int32_t* diag, int32_t* done, int32_t* piv, \
        double tol, int32_t base, int32_t bins
template <class T> __device__ void csric0_amd(CSRIC0_P(T)) {
    typedef typename num<T>::real R;
    int64_t row = tid() >> 5;
    int32_t lane = threadIdx.x & 31;
    if (row >= m) return;
    const double tol_sq = tol * tol;
    int32_t rd = diag[row];
    int32_t rb = ptr[row] - base, re = ptr[row + 1] - base;
    T sum = zero<T>();
    for (int32_t j = rb; j < rd; ++j) {
        int32_t c = ind[j] - base;
        T lv = ld_cg(val + j);
        int32_t lb = ptr[c] - base;
        int32_t ldg = diag[c];
        if (ldg == -1) {
            ldg = rd - 1;
            for (int32_t r = c + 1; r < (int32_t)row; ++r) wait_done(done, r);
        }
        wait_done(done, c);
        T dv = ld_cg(val + ldg);
        if (dv == zero<T>()) {
            if (bins && lane == 0) atomicMin(&piv[0], c + base);
            break;
        }
        if (bins && imag(dv) == 0 && (double)real(dv) <= tol && lane == 0) atomicMin(&piv[1], c + base);
        dv = amd::div(one<T>(), dv);
        T part[2] = {zero<T>(), zero<T>()};
        for (int h = 0; h < 2; h++)
            for (int32_t k = lb + lane + 32 * h; k < ldg; k += 64) {
                int32_t at = find_col(ind, rb, re - 1, ind[k]);
                if (at >= 0) part[h] = amd::fma(ld_cg(val + k), conj(ld_cg(val + at)), part[h]);
            }
        T ls = amd::wf64_sum(part[0], part[1]);
        lv = amd::mul(amd::sub(lv, ls), dv);
        sum = amd::fma(lv, conj(lv), sum);
        __syncwarp();
        if (lane == 0) val[j] = lv;
        __syncwarp();
    }
    if (lane == 0 && rd >= 0) {
        T d = amd::sub(ld_cg(val + rd), sum);
        if (imag(d) == 0 && (double)real(d) <= tol_sq) atomicMin(&piv[1], (int32_t)row + base);
        R r = amd::sqrt(amd::abs(d));
        val[rd] = num<T>::make(r);
        if (r == R(0)) atomicMin(&piv[0], (int32_t)row + base);
    }
    mark_done(done, (int32_t)row);
}
INST_T(csric0_amd, CSRIC0_P, (m, ptr, ind, val, diag, done, piv, tol, base, bins))

// csrilu0, one warp per row in row order as csric0: for each entry j of row i left of the diagonal (column c),
// L_ij = a_ij / U_cc (a zero U_cc ends the row, reporting nothing), then a_il -= L_ij U_cl (one fma) for the
// entries of row c right of its diagonal whose column row i has. A row c without diagonal has its last entry read
// as U_cc. Then the diagonal: with the boost on (`boost`), |d| <= the boost tolerance becomes the boost value and
// no pivot is reported; otherwise |d| <= tol is a singular pivot and d == 0 a zero pivot. The boost tolerance
// and value are read through `btp` (a float when `btf32`) and `bvp` when not null (device pointer mode), else
// are `bth` and `bvh`.
#define CSRILU0_P(T)                                                                                                \
    int32_t m, const int32_t* ptr, const int32_t* ind, T* val, const int32_t* diag, int32_t* done, int32_t* piv, \
        double tol, int32_t base, int32_t boost, const void* btp, int32_t btf32, double bth, const T* bvp, T bvh
template <class T> __device__ void csrilu0_amd(CSRILU0_P(T)) {
    int64_t row = tid() >> 5;
    int32_t lane = threadIdx.x & 31;
    if (row >= m) return;
    int32_t rd = diag[row];
    int32_t rb = ptr[row] - base, re = ptr[row + 1] - base;
    for (int32_t j = rb; j < rd; ++j) {
        int32_t c = ind[j] - base;
        T lv = ld_cg(val + j);
        int32_t le = ptr[c + 1] - base;
        int32_t ldg = diag[c];
        if (ldg == -1) ldg = le - 1;
        wait_done(done, c);
        T dv = ld_cg(val + ldg);
        if (dv == zero<T>()) break;
        lv = amd::div(lv, dv);
        __syncwarp();
        if (lane == 0) val[j] = lv;
        for (int32_t k = ldg + 1 + lane; k < le; k += 32) {
            int32_t at = find_col(ind, j + 1, re - 1, ind[k]);
            if (at >= 0) val[at] = amd::fma(-lv, ld_cg(val + k), val[at]);
        }
        __syncwarp();
    }
    if (lane == 0 && rd >= 0) {
        T d = val[rd];
        double a = (double)amd::abs(d);
        if (boost) {
            double bt = btp ? (btf32 ? (double)*(const float*)btp : *(const double*)btp) : bth;
            if (a <= bt) val[rd] = bvp ? *bvp : bvh;
        } else {
            if (a <= tol) atomicMin(&piv[1], (int32_t)row + base);
            if (d == zero<T>()) atomicMin(&piv[0], (int32_t)row + base);
        }
    }
    mark_done(done, (int32_t)row);
}
INST_T(csrilu0_amd, CSRILU0_P, (m, ptr, ind, val, diag, done, piv, tol, base, boost, btp, btf32, bth, bvp, bvh))

// --- bsrilu0 and bsric0 as rocSPARSE 7.2.4 computes them ---


// The position of value (r, c) of block j of bs x bs values stored by rows (dir 0) or columns.
__device__ __forceinline__ int64_t bsr_at(int64_t j, int32_t r, int32_t c, int32_t bs, int32_t dir) {
    return j * bs * bs + (dir ? r + (int64_t)c * bs : (int64_t)r * bs + c);
}

// The position of block column `col` (with base) in [l, r) of a sorted block row, -1 when absent.
__device__ __forceinline__ int32_t find_block(const int32_t* ind, int32_t l, int32_t r, int32_t col) {
    while (l < r) {
        int32_t mid = (l + r) >> 1;
        if (ind[mid] < col) l = mid + 1; else r = mid;
    }
    return ind[l] == col ? l : -1;
}

// Waits until block row `c` is done (thread 0), then lets the block read what it wrote.
__device__ __forceinline__ void block_wait(const int32_t* done, int32_t c) {
    if (threadIdx.x == 0) wait_done(done, c);
    __syncthreads();
}

// Marks block row `row` done once the block's writes are visible.
__device__ __forceinline__ void block_done(int32_t* done, int32_t row) {
    __syncthreads();
    __threadfence();
    if (threadIdx.x == 0) ((volatile int32_t*)done)[row] = 1;
}

// bsrilu0 (bsrilu0_device.h; every kernel gfx950 runs does each value's operations in one order), a block per
// block row of the row map, waiting on the rows it reads: for each block j left of the diagonal (block column c,
// diagonal block D of row c), A_j = A_j U_D^-1 row by row (a_kb /= d_bb, then a_kl = fma(-a_kb, d_bl, a_kl) for
// l > b), then for each block k right of D in row c whose column this row has (block m), A_m(i, l) -= the fma
// sum over b of A_j(i, b) B_k(b, l). A row c without diagonal block ends the loop (a zero pivot). Then the diagonal
// block is factored in place (d_kb /= d_bb, d_kl = fma(-d_kb, d_bl, d_kl)): a zero d_bb is a zero pivot and its
// step is skipped, or with the boost on (`boost`) d_bb with |d_bb| <= the tolerance becomes the boost value. Then
// each block right of the diagonal takes L_D^-1 (a_lk = fma(-d_lb, a_bk, a_lk) for l > b, in order of b). The boost
// tolerance and value are read through `btp` (a float when `btf32`) and `bvp` when not null (device pointer
// mode), else are `bth` and `bvh`.
#define BSRILU0_P(T)                                                                                            \
    int32_t mb, const int32_t* ptr, const int32_t* ind, T* val, int32_t bs, int32_t dir, const int32_t* diag,   \
        const int32_t* map, int32_t* done, int32_t* piv, int32_t base, int32_t boost, const void* btp,           \
        int32_t btf32, double bth, const T* bvp, T bvh
template <class T> __device__ void bsrilu0_amd(BSRILU0_P(T)) {
    int32_t row = map[blockIdx.x];
    int32_t rd = diag[row], rb = ptr[row] - base, re = ptr[row + 1] - base;
    int32_t t = threadIdx.x, nt = blockDim.x;
    int64_t bb = (int64_t)bs * bs;
    bool pivot = false;
    if (rd != -1) {
        for (int32_t j = rb; j < rd; ++j) {
            int32_t c = ind[j] - base, dj = diag[c], rej = ptr[c + 1] - base;
            if (dj == -1) {
                pivot = true;
                break;
            }
            block_wait(done, c);
            for (int32_t bk = t; bk < bs; bk += nt)
                for (int32_t bi = 0; bi < bs; ++bi) {
                    T v = amd::div(val[bsr_at(j, bk, bi, bs, dir)], ld_cg(val + bsr_at(dj, bi, bi, bs, dir)));
                    val[bsr_at(j, bk, bi, bs, dir)] = v;
                    for (int32_t bj = bi + 1; bj < bs; ++bj) {
                        int64_t at = bsr_at(j, bk, bj, bs, dir);
                        val[at] = amd::fma(neg(v), ld_cg(val + bsr_at(dj, bi, bj, bs, dir)), val[at]);
                    }
                }
            __syncthreads();
            for (int32_t k = dj + 1; k < rej; ++k) {
                int32_t m = find_block(ind, rb, re - 1, ind[k]);
                if (m < 0) continue;
                for (int64_t e = t; e < bb; e += nt) {
                    int32_t bi = (int32_t)(e / bs), bj = (int32_t)(e % bs);
                    T sum = zero<T>();
                    for (int32_t bk = 0; bk < bs; ++bk)
                        sum = amd::fma(val[bsr_at(j, bi, bk, bs, dir)], ld_cg(val + bsr_at(k, bk, bj, bs, dir)), sum);
                    int64_t at = bsr_at(m, bi, bj, bs, dir);
                    val[at] = amd::sub(val[at], sum);
                }
            }
            __syncthreads();
        }
        if (ind[rd] - base == row) {
            for (int32_t bi = 0; bi < bs; ++bi) {
                int64_t at = bsr_at(rd, bi, bi, bs, dir);
                T d = val[at];
                __syncthreads();
                bool skip = false;
                if (boost) {
                    double bt = btp ? (btf32 ? (double)*(const float*)btp : *(const double*)btp) : bth;
                    if (bt >= (double)amd::abs(d)) d = bvp ? *bvp : bvh;
                    if (t == 0) val[at] = d;
                } else if (d == zero<T>()) {
                    pivot = true;
                    skip = true;
                }
                if (!skip)
                    for (int32_t bk = bi + 1 + t; bk < bs; bk += nt) {
                        T v = amd::div(val[bsr_at(rd, bk, bi, bs, dir)], d);
                        val[bsr_at(rd, bk, bi, bs, dir)] = v;
                        for (int32_t bj = bi + 1; bj < bs; ++bj) {
                            int64_t kl = bsr_at(rd, bk, bj, bs, dir);
                            val[kl] = amd::fma(neg(v), val[bsr_at(rd, bi, bj, bs, dir)], val[kl]);
                        }
                    }
                __syncthreads();
            }
        }
        for (int32_t j = rd + 1; j < re; ++j)
            for (int32_t bk = t; bk < bs; bk += nt)
                for (int32_t bi = 0; bi < bs; ++bi)
                    for (int32_t bj = bi + 1; bj < bs; ++bj) {
                        int64_t at = bsr_at(j, bj, bk, bs, dir);
                        val[at] = amd::fma(neg(val[bsr_at(rd, bj, bi, bs, dir)]), val[bsr_at(j, bi, bk, bs, dir)],
                                           val[at]);
                    }
    } else {
        pivot = true;
    }
    if (pivot && t == 0) atomicMin(piv, row + base);
    block_done(done, row);
}
INST_T(bsrilu0_amd, BSRILU0_P, (mb, ptr, ind, val, bs, dir, diag, map, done, piv, base, boost, btp, btf32, bth, bvp, bvh))

// bsric0 (bsric0_device.h), a block per block row of the row map as bsrilu0, `mode` the kernel gfx950 runs: 0
// for blocks of up to 8 (bsric0_2_8_unrolled_kernel, bsric0_2_8_kernel), 1 for blocks of 9 to 32
// (bsric0_9_16_kernel, bsric0_17_32_kernel), 2 for larger blocks or block rows of more than 128 blocks
// (bsric0_binsearch_kernel). For each block j left of the diagonal (block column c, diagonal block L_cc of row c),
// row by row of the block, L_j(r, k) = (A_j(r, k) - s) / L_cc(k, k) for k in order, s the fma sum of
// L_p(k, q) conj(L_m(r, q)) over the blocks p of row c left of its diagonal whose column this row has (block m) and
// their columns q, then of L_cc(k, q) conj(L_j(r, q)) over q < k (mode 1: each block p's sum from zero, added to
// the total); a zero L_cc(k, k) is a zero pivot c and divides as 1. A row c without diagonal block ends the loop.
// Then the diagonal block column by column: L(k, k) = sqrt(|A(k, k) - s|), s the fma sum of L_j(k, q) conj(L_j(k, q))
// over the blocks done and of L(k, q) conj(L(k, q)) over q < k (zero: a zero pivot, dividing as 1), and below it
// L(r, k) = (A(r, k) - s) / L(k, k), s the fma sum of L_j(r, q) conj(L_j(k, q)) over the blocks done and of
// L(r, q) conj(L(k, q)) over q < k (modes 0 and 1), or of L_j(k, q) conj(L_j(r, q)) over every block left of the
// diagonal and of L(k, q) conj(L(r, q)) (mode 2, whose lanes also check the diagonal values past the first 64 as
// they were before the factorization). A row without diagonal block is a zero pivot.
#define BSRIC0_P(T)                                                                                           \
    int32_t mb, const int32_t* ptr, const int32_t* ind, T* val, int32_t bs, int32_t dir, const int32_t* diag, \
        const int32_t* map, int32_t* done, int32_t* piv, int32_t base, int32_t mode
template <class T> __device__ void bsric0_amd(BSRIC0_P(T)) {
    int32_t row = map[blockIdx.x];
    int32_t rd = diag[row], rb = ptr[row] - base, re = ptr[row + 1] - base;
    int32_t t = threadIdx.x, nt = blockDim.x;
    if (rd == -1) {
        if (t == 0) atomicMin(piv, row + base);
        block_done(done, row);
        return;
    }
    int32_t stop = rd;
    for (int32_t j = rb; j < rd; ++j) {
        int32_t c = ind[j] - base, ldc = diag[c], lb = ptr[c] - base;
        if (ldc == -1) {
            stop = j;
            break;
        }
        block_wait(done, c);
        for (int32_t r = t; r < bs; r += nt)
            for (int32_t k = 0; k < bs; ++k) {
                T dv = ld_cg(val + bsr_at(ldc, k, k, bs, dir));
                if (dv == zero<T>()) {
                    if (r == 0) atomicMin(piv, c + base);
                    dv = one<T>();
                }
                T s = zero<T>();
                for (int32_t p = lb; p < ldc; ++p) {
                    int32_t m = find_block(ind, rb, re - 1, ind[p]);
                    if (m < 0) continue;
                    T ls = mode == 1 ? zero<T>() : s;
                    for (int32_t q = 0; q < bs; ++q)
                        ls = amd::fma(ld_cg(val + bsr_at(p, k, q, bs, dir)), conj(val[bsr_at(m, r, q, bs, dir)]), ls);
                    s = mode == 1 ? amd::add(s, ls) : ls;
                }
                for (int32_t q = 0; q < k; ++q)
                    s = amd::fma(ld_cg(val + bsr_at(ldc, k, q, bs, dir)), conj(val[bsr_at(j, r, q, bs, dir)]), s);
                int64_t at = bsr_at(j, r, k, bs, dir);
                val[at] = amd::div(amd::sub(val[at], s), dv);
            }
        __syncthreads();
    }
    if (mode == 2 && t == 0)
        for (int32_t k = 64; k < bs; ++k)
            if (val[bsr_at(rd, k, k, bs, dir)] == zero<T>()) atomicMin(piv, row + base);
    __syncthreads();
    for (int32_t k = 0; k < bs; ++k) {
        int64_t kk = bsr_at(rd, k, k, bs, dir);
        if (t == 0) {
            T s = zero<T>();
            for (int32_t j = rb; j < stop; ++j)
                for (int32_t q = 0; q < bs; ++q) {
                    T x = val[bsr_at(j, k, q, bs, dir)];
                    s = amd::fma(x, conj(x), s);
                }
            for (int32_t q = 0; q < k; ++q) {
                T x = val[bsr_at(rd, k, q, bs, dir)];
                s = amd::fma(x, conj(x), s);
            }
            T d = num<T>::make(amd::sqrt(amd::abs(amd::sub(val[kk], s))));
            val[kk] = d;
            if (d == zero<T>()) atomicMin(piv, row + base);
        }
        __syncthreads();
        T dv = val[kk];
        if (dv == zero<T>()) dv = one<T>();
        for (int32_t r = k + 1 + t; r < bs; r += nt) {
            T s = zero<T>();
            if (mode == 2) {
                for (int32_t j = rb; j < rd; ++j)
                    for (int32_t q = 0; q < bs; ++q)
                        s = amd::fma(val[bsr_at(j, k, q, bs, dir)], conj(val[bsr_at(j, r, q, bs, dir)]), s);
                for (int32_t q = 0; q < k; ++q)
                    s = amd::fma(val[bsr_at(rd, k, q, bs, dir)], conj(val[bsr_at(rd, r, q, bs, dir)]), s);
            } else {
                for (int32_t j = rb; j < stop; ++j)
                    for (int32_t q = 0; q < bs; ++q)
                        s = amd::fma(val[bsr_at(j, r, q, bs, dir)], conj(val[bsr_at(j, k, q, bs, dir)]), s);
                for (int32_t q = 0; q < k; ++q)
                    s = amd::fma(val[bsr_at(rd, r, q, bs, dir)], conj(val[bsr_at(rd, k, q, bs, dir)]), s);
            }
            int64_t at = bsr_at(rd, r, k, bs, dir);
            val[at] = amd::div(amd::sub(val[at], s), dv);
        }
        __syncthreads();
    }
    block_done(done, row);
}
INST_T(bsric0_amd, BSRIC0_P, (mb, ptr, ind, val, bs, dir, diag, map, done, piv, base, mode))

// --- gtsv_interleaved_batch and gpsv_interleaved_batch: rocSPARSE's kernels (precond/
// gtsv_interleaved_batch_device.h, gpsv_interleaved_batch_device.h), one thread per system, element i of system
// b at i * stride + b, the work arrays compact (element i at i * count + b) in the caller's buffer, each value
// computed with AMD's operations in AMD's order (amd.cuh; source expressions `y - a * b` contracted as hipcc does).

// The sqrt of the abs of `v` as a value of T (rocsparse::sqrt(rocsparse::abs(v)) assigned to T).
template <class T> __device__ __forceinline__ T sqrt_abs(T v) { return num<T>::make(amd::sqrt(amd::abs(v))); }

// a * b + c * d as hipcc compiles it: one fma on the first product for real values (contracted), two complex
// products and a sum for complex ones.
__device__ __forceinline__ float dot2(float a, float b, float c, float d) { return amd::fma(a, b, amd::mul(c, d)); }
__device__ __forceinline__ double dot2(double a, double b, double c, double d) { return amd::fma(a, b, amd::mul(c, d)); }
template <class R> __device__ __forceinline__ cplx<R> dot2(cplx<R> a, cplx<R> b, cplx<R> c, cplx<R> d) {
    return amd::add(amd::mul(a, b), amd::mul(c, d));
}

// Thomas' algorithm: c1 and x1 the forward sweep's.
#define GTSV_IB_THOMAS_P(T) \
    int64_t m, int64_t count, int64_t stride, const T* a0, const T* b0, const T* c0, T* c1, T* x1, T* x
template <class T> __device__ void gtsv_ib_thomas(GTSV_IB_THOMAS_P(T)) {
    GRID_LOOP(b, count) {
        c1[b] = amd::div(c0[b], b0[b]);
        x1[b] = amd::div(x[b], b0[b]);
        for (int64_t k = 1; k < m; k++) {
            int64_t i = count * k + b, mi = count * (k - 1) + b, s = stride * k + b;
            T den = sub_mul(b0[s], c1[mi], a0[s]);
            c1[i] = amd::div(c0[s], den);
            x1[i] = amd::div(sub_mul(x[s], x1[mi], a0[s]), den);
        }
        x[stride * (m - 1) + b] = x1[count * (m - 1) + b];
        for (int64_t k = m - 2; k >= 0; k--) {
            int64_t i = count * k + b;
            x[stride * k + b] = sub_mul(x1[i], c1[i], x[stride * (k + 1) + b]);
        }
    }
}
INST_T(gtsv_ib_thomas, GTSV_IB_THOMAS_P, (m, count, stride, a0, b0, c0, c1, x1, x))

// The back substitution of an upper triangle of three diagonals d, du and u2 (u2 compact).
template <class T>
__device__ __forceinline__ void tri_back(int64_t m, int64_t count, int64_t stride, int64_t b, const T* d, const T* du,
                                         const T* u2, T* x) {
    int64_t l = stride * (m - 1) + b, l2 = stride * (m - 2) + b;
    x[l] = amd::div(x[l], d[l]);
    x[l2] = amd::div(sub_mul(x[l2], du[l2], x[l]), d[l2]);
    for (int64_t k = m - 3; k >= 0; k--) {
        int64_t i = stride * k + b, i1 = stride * (k + 1) + b, i2 = stride * (k + 2) + b;
        x[i] = amd::div(sub_mul(sub_mul(x[i], du[i], x[i1]), u2[count * k + b], x[i2]), d[i]);
    }
}

// LU with partial pivoting: u2 the second superdiagonal, p the pivots (both compact); u2 starts zero.
#define GTSV_IB_LU_P(T) int64_t m, int64_t count, int64_t stride, T* dl, T* d, T* du, T* u2, int32_t* p, T* x
template <class T> __device__ void gtsv_ib_lu(GTSV_IB_LU_P(T)) {
    GRID_LOOP(b, count) {
        for (int64_t k = 0; k < m; k++) u2[count * k + b] = zero<T>();
        p[b] = 0;
        for (int64_t k = 0; k < m - 1; k++) {
            int64_t ik = stride * k + b, ik1 = stride * (k + 1) + b, ck = count * k + b, ck1 = count * (k + 1) + b;
            T ak1 = dl[ik1], bk = d[ik];
            T l;
            if (amd::abs(bk) < amd::abs(ak1)) {
                T bk1 = d[ik1], c = du[ik], c1 = du[ik1], dk = u2[ck];
                d[ik] = ak1;
                du[ik] = bk1;
                u2[ck] = c1;
                d[ik1] = c;
                du[ik1] = dk;
                int32_t pk = p[ck];
                p[ck] = (int32_t)(k + 1);
                p[ck1] = pk;
                T xk = x[ik];
                x[ik] = x[ik1];
                x[ik1] = xk;
                l = amd::div(bk, ak1);
            } else {
                p[ck1] = (int32_t)(k + 1);
                l = amd::div(ak1, bk);
            }
            dl[ik1] = l;
            d[ik1] = sub_mul(d[ik1], l, du[ik]);
            du[ik1] = sub_mul(du[ik1], l, u2[ck]);
        }
        int64_t start = 0;
        for (int64_t k = 1; k < m; k++) {
            if (p[count * k + b] <= k) {
                T t = zero<T>();
                for (int64_t s = start; s < k; s++) t = sub_mul(t, dl[stride * (s + 1) + b], x[stride * s + b]);
                int64_t ik = stride * k + b;
                x[ik] = amd::add(x[ik], t);
                start = k;
            }
        }
        tri_back(m, count, stride, b, d, du, u2, x);
    }
}
INST_T(gtsv_ib_lu, GTSV_IB_LU_P, (m, count, stride, dl, d, du, u2, p, x))

// Givens rotations (QR): r2 the second superdiagonal (compact), starting zero.
#define GTSV_IB_QR_P(T) int64_t m, int64_t count, int64_t stride, const T* dl, T* d, T* du, T* r2, T* x
template <class T> __device__ void gtsv_ib_qr(GTSV_IB_QR_P(T)) {
    GRID_LOOP(b, count) {
        for (int64_t k = 0; k < m; k++) r2[count * k + b] = zero<T>();
        for (int64_t i = 0; i < m - 1; i++) {
            int64_t ik = stride * i + b, ik1 = stride * (i + 1) + b;
            T ak1 = dl[ik1], bk = d[ik], bk1 = d[ik1], ck = du[ik], ck1 = du[ik1];
            T radius = sqrt_abs(dot2(bk, conj(bk), ak1, conj(ak1)));
            T cs = amd::div(conj(bk), radius), sn = amd::div(conj(ak1), radius);
            d[ik] = amd::fma(bk, cs, amd::mul(ak1, sn));
            d[ik1] = amd::fma(neg(ck), conj(sn), amd::mul(bk1, conj(cs)));
            du[ik] = amd::fma(ck, cs, amd::mul(bk1, sn));
            du[ik1] = amd::mul(ck1, conj(cs));
            r2[count * i + b] = amd::mul(ck1, sn);
            T xk = x[ik], xk1 = x[ik1];
            x[ik] = amd::fma(xk, cs, amd::mul(xk1, sn));
            x[ik1] = amd::fma(neg(xk), conj(sn), amd::mul(xk1, conj(cs)));
        }
        tri_back(m, count, stride, b, d, du, r2, x);
    }
}
INST_T(gtsv_ib_qr, GTSV_IB_QR_P, (m, count, stride, dl, d, du, r2, x))

// gpsv of real values: Householder reflections over rows row + 1 and row + 2, t1 and t2 the fill-in superdiagonals
// (starting zero), B the right-hand side gathered compact.
#define GPSV_HQR_P(T)                                                                                             \
    int64_t m, int64_t count, int64_t stride, T* ds, T* dl, T* d, T* du, T* dw, T* X, T* t1, T* t2, T* B
template <class T> __device__ void gpsv_hqr(GPSV_HQR_P(T)) {
    GRID_LOOP(b, count) {
        for (int64_t k = 0; k < m; k++) {
            t1[count * k + b] = zero<T>();
            t2[count * k + b] = zero<T>();
            B[count * k + b] = X[stride * k + b];
        }
        for (int64_t row = 0; row < m - 1; ++row) {
            bool last = row == m - 2;
            int64_t p0 = stride * row + b, p1 = p0 + stride, p2 = p1 + stride;
            int64_t c0 = count * row + b, c1 = c0 + count, c2 = c1 + count;
            T dlp1 = dl[p1], dp1 = d[p1], dup1 = du[p1], dwp1 = dw[p1], Bp1 = B[c1];
            T dsp2 = 0, dlp2 = 0, dp2 = 0, dup2 = 0, dwp2 = 0, Bp2 = 0;
            if (!last) {
                dsp2 = ds[p2];
                dlp2 = dl[p2];
                dp2 = d[p2];
                dup2 = du[p2];
                dwp2 = dw[p2];
                Bp2 = B[c2];
            }
            T v1 = dlp1, v2 = dsp2;
            T v1v2sq = amd::fma(v1, v1, amd::mul(v2, v2));
            if (v1v2sq != T(0)) {
                T diag = d[p0];
                T val = amd::sqrt(amd::fma(diag, diag, v1v2sq));
                T a = diag > T(0) ? amd::add(diag, val) : amd::sub(diag, val);
                v1 = amd::div(v1, a);
                v2 = amd::div(v2, a);
                T sq = amd::mul(a, a);
                T beta = amd::div(amd::mul(T(2), sq), amd::add(v1v2sq, sq));
                T tau = amd::div(T(2), amd::fma(v2, v2, amd::fma(v1, v1, T(1))));
                T d1 = amd::mul(amd::fma(v2, dsp2, amd::fma(v1, dlp1, diag)), beta);
                T d2 = amd::mul(amd::fma(v2, dlp2, amd::fma(v1, dp1, du[p0])), beta);
                T d3 = amd::mul(amd::fma(v2, dp2, amd::fma(v1, dup1, dw[p0])), beta);
                T d4 = amd::mul(amd::fma(v2, dup2, amd::fma(v1, dwp1, t1[c0])), beta);
                T d5 = amd::mul(amd::fma(v2, dwp2, amd::fma(v1, t1[c1], t2[c0])), beta);
                T fs = amd::mul(amd::fma(v2, Bp2, amd::fma(v1, Bp1, B[c0])), tau);
                d[p0] = amd::sub(d[p0], d1);
                du[p0] = amd::sub(du[p0], d2);
                dw[p0] = amd::sub(dw[p0], d3);
                t1[c0] = amd::sub(t1[c0], d4);
                t2[c0] = amd::sub(t2[c0], d5);
                B[c0] = amd::sub(B[c0], fs);
                dl[p1] = v1;
                d[p1] = amd::fma(-d2, v1, dp1);
                du[p1] = amd::fma(-d3, v1, dup1);
                dw[p1] = amd::fma(-d4, v1, dwp1);
                t1[c1] = amd::fma(-d5, v1, t1[c1]);
                B[c1] = amd::fma(-v1, fs, Bp1);
                if (!last) {
                    ds[p2] = v2;
                    dl[p2] = amd::fma(-d2, v2, dlp2);
                    d[p2] = amd::fma(-d3, v2, dp2);
                    du[p2] = amd::fma(-d4, v2, dup2);
                    dw[p2] = amd::fma(-d5, v2, dwp2);
                    B[c2] = amd::fma(-v2, fs, Bp2);
                }
            }
        }
        for (int64_t row = m - 1; row >= 0; --row) {
            int64_t p0 = stride * row + b, c0 = count * row + b;
            T sum = 0;
            if (row + 1 < m) sum = add_mul(sum, du[p0], X[stride * (row + 1) + b]);
            if (row + 2 < m) sum = add_mul(sum, dw[p0], X[stride * (row + 2) + b]);
            if (row + 3 < m) sum = add_mul(sum, t1[c0], X[stride * (row + 3) + b]);
            if (row + 4 < m) sum = add_mul(sum, t2[c0], X[stride * (row + 4) + b]);
            X[p0] = amd::div(amd::sub(B[c0], sum), d[p0]);
        }
    }
}
extern "C" __global__ void gpsv_hqr_s(GPSV_HQR_P(float)) { gpsv_hqr(m, count, stride, ds, dl, d, du, dw, X, t1, t2, B); }
extern "C" __global__ void gpsv_hqr_d(GPSV_HQR_P(double)) { gpsv_hqr(m, count, stride, ds, dl, d, du, dw, X, t1, t2, B); }

// One Givens rotation of rows i and j by (cs, sn): row i = a cs + b sn, row j = -a conj(sn) + b conj(cs).
template <class T> __device__ __forceinline__ T rot_i(T a, T b, T cs, T sn) { return amd::fma(a, cs, amd::mul(b, sn)); }
template <class T> __device__ __forceinline__ T rot_j(T a, T b, T cs, T sn) {
    return amd::fma(neg(a), conj(sn), amd::mul(b, conj(cs)));
}

// gpsv of complex values: Givens rotations, r3 and r4 the fill-in superdiagonals (compact, starting zero). For m = 3
// rocSPARSE's back substitution also writes row m - 4 = -1, before the arrays; zlocm's stops at row 0.
#define GPSV_GQR_P(T) int64_t m, int64_t count, int64_t stride, T* ds, T* dl, T* d, T* du, T* dw, T* r3, T* r4, T* x
template <class T> __device__ void gpsv_gqr(GPSV_GQR_P(T)) {
    GRID_LOOP(b, count) {
        for (int64_t k = 0; k < m; k++) {
            r3[count * k + b] = zero<T>();
            r4[count * k + b] = zero<T>();
        }
        for (int64_t i = 0; i < m - 2; i++) {
            int64_t k0 = stride * i + b, k1 = k0 + stride, k2 = k1 + stride;
            T sk2 = ds[k2], lk1 = dl[k1], lk2 = dl[k2], dk1 = d[k1], dk2 = d[k2];
            T uk1 = du[k1], uk2 = du[k2], wk1 = dw[k1], wk2 = dw[k2];
            T radius = sqrt_abs(amd::fma(lk1, conj(lk1), amd::mul(sk2, conj(sk2))));
            T cs = amd::div(conj(lk1), radius), sn = amd::div(conj(sk2), radius);
            T dl1 = rot_i(lk1, sk2, cs, sn), d1 = rot_i(dk1, lk2, cs, sn);
            T du1 = rot_i(uk1, dk2, cs, sn), dw1 = rot_i(wk1, uk2, cs, sn);
            dl[k1] = dl1;
            dl[k2] = rot_j(dk1, lk2, cs, sn);
            d[k1] = d1;
            d[k2] = rot_j(uk1, dk2, cs, sn);
            du[k1] = du1;
            du[k2] = rot_j(wk1, uk2, cs, sn);
            dw[k1] = dw1;
            dw[k2] = amd::mul(wk2, conj(cs));
            r3[count * (i + 1) + b] = amd::mul(wk2, sn);
            T xk1 = x[k1], xk2 = x[k2];
            x[k1] = rot_i(xk1, xk2, cs, sn);
            x[k2] = rot_j(xk1, xk2, cs, sn);
            T dk = d[k0], uk = du[k0], wk = dw[k0], rk = r3[count * i + b], rk1 = r3[count * (i + 1) + b];
            radius = sqrt_abs(amd::fma(dk, conj(dk), amd::mul(dl1, conj(dl1))));
            cs = amd::div(conj(dk), radius);
            sn = amd::div(conj(dl1), radius);
            d[k0] = rot_i(dk, dl1, cs, sn);
            d[k1] = rot_j(uk, d1, cs, sn);
            du[k0] = rot_i(uk, d1, cs, sn);
            du[k1] = rot_j(wk, du1, cs, sn);
            dw[k0] = rot_i(wk, du1, cs, sn);
            dw[k1] = rot_j(rk, dw1, cs, sn);
            r3[count * i + b] = rot_i(rk, dw1, cs, sn);
            r3[count * (i + 1) + b] = amd::mul(rk1, conj(cs));
            r4[count * i + b] = amd::mul(rk1, sn);
            T xk = x[k0];
            xk1 = x[k1];
            x[k0] = rot_i(xk, xk1, cs, sn);
            x[k1] = rot_j(xk, xk1, cs, sn);
        }
        int64_t a = stride * (m - 2) + b, z = stride * (m - 1) + b;
        T lk1 = dl[z], dk = d[a], dk1 = d[z], uk = du[a], uk1 = du[z], wk = dw[a], wk1 = dw[z];
        T rk = r3[count * (m - 2) + b], rk1 = r3[count * (m - 1) + b];
        T radius = sqrt_abs(amd::fma(dk, conj(dk), amd::mul(lk1, conj(lk1))));
        T cs = amd::div(conj(dk), radius), sn = amd::div(conj(lk1), radius);
        d[a] = rot_i(dk, lk1, cs, sn);
        d[z] = rot_j(uk, dk1, cs, sn);
        du[a] = rot_i(uk, dk1, cs, sn);
        du[z] = rot_j(wk, uk1, cs, sn);
        dw[a] = rot_i(wk, uk1, cs, sn);
        dw[z] = rot_j(rk, wk1, cs, sn);
        r3[count * (m - 2) + b] = rot_i(rk, wk1, cs, sn);
        r3[count * (m - 1) + b] = amd::mul(rk1, conj(cs));
        r4[count * (m - 2) + b] = amd::mul(rk1, sn);
        T xk = x[a], xk1 = x[z];
        x[a] = rot_i(xk, xk1, cs, sn);
        x[z] = rot_j(xk, xk1, cs, sn);
        x[z] = amd::div(x[z], d[z]);
        x[a] = amd::div(sub_mul(x[a], du[a], x[z]), d[a]);
        int64_t q = stride * (m - 3) + b;
        x[q] = amd::div(sub_mul(sub_mul(x[q], du[q], x[a]), dw[q], x[z]), d[q]);
        if (m >= 4) {
            int64_t r = stride * (m - 4) + b;
            T v = sub_mul(sub_mul(x[r], du[r], x[q]), dw[r], x[a]);
            x[r] = amd::div(sub_mul(v, r3[count * (m - 4) + b], x[z]), d[r]);
        }
        for (int64_t i = m - 5; i >= 0; i--) {
            int64_t k0 = stride * i + b, k1 = k0 + stride, k2 = k1 + stride, k3 = k2 + stride, k4 = k3 + stride;
            T v = sub_mul(sub_mul(x[k0], du[k0], x[k1]), dw[k0], x[k2]);
            v = sub_mul(sub_mul(v, r3[count * i + b], x[k3]), r4[count * i + b], x[k4]);
            x[k0] = amd::div(v, d[k0]);
        }
    }
}
extern "C" __global__ void gpsv_gqr_c(GPSV_GQR_P(cf)) { gpsv_gqr(m, count, stride, ds, dl, d, du, dw, r3, r4, x); }
extern "C" __global__ void gpsv_gqr_z(GPSV_GQR_P(cd)) { gpsv_gqr(m, count, stride, ds, dl, d, du, dw, r3, r4, x); }

// CSR ILDLT(0) follows rocSPARSE 7.14.1's 64-lane binary-search reduction with the analyzed row order.
// The strict lower triangle stores L, whose diagonal is implicit. The explicit D is real.
#define CSRILDLT0_P(T)                                                                                             \
    int32_t m, const int32_t* ptr, const int32_t* ind, T* val, typename num<T>::real* d,                             \
        const int32_t* map, const int32_t* positions, int32_t* done, int32_t* piv, double tol, int32_t base
template <class T> __device__ void csrildlt0_amd(CSRILDLT0_P(T)) {
    using R = typename num<T>::real;
    const int64_t task = tid() >> 5;
    const int32_t lane = threadIdx.x & 31;
    if (task >= m) return;
    const int32_t row = map[task], rd = positions[row];
    const int32_t rb = ptr[row] - base;
    R diagonal_sum = R(0);
    for (int32_t j = rb; j < rd; ++j) {
        const int32_t c = ind[j] - base, cd = positions[c];
        // Analysis records a missing diagonal. Its D element is not defined.
        if (cd < 0) break;
        wait_done(done, c);
        const R dc = ld_cg(d + c);
        if (dc == R(0)) {
            if (lane == 0) atomicMin(&piv[0], c + base);
            break;
        }
        if (amd::abs(dc) <= tol && lane == 0) atomicMin(&piv[1], c + base);
        const int32_t cb = ptr[c] - base;
        T parts[2] = {zero<T>(), zero<T>()};
        for (int half = 0; half < 2; ++half) {
            for (int64_t k = (int64_t)cb + lane + 32 * half; k < cd; k += 64) {
                const int32_t at = find_col(ind, rb, j - 1, ind[k]);
                if (at >= 0) {
                    const R dk = ld_cg(d + ind[k] - base);
                    const T weight = amd::mul(num<T>::make(dk), conj(ld_cg(val + k)));
                    parts[half] = amd::fma(ld_cg(val + at), weight, parts[half]);
                }
            }
        }
        const T dot = amd::wf64_sum(parts[0], parts[1]);
        if (lane == 0) {
            const T lij = amd::mul(amd::sub(val[j], dot), num<T>::make(amd::div(R(1), dc)));
            val[j] = lij;
            const R norm = amd::fma(real(lij), real(lij), amd::mul(imag(lij), imag(lij)));
            diagonal_sum = amd::fma(norm, dc, diagonal_sum);
        }
        __syncwarp();
    }
    if (lane == 0 && rd >= 0) {
        const R dj = amd::sub(real(val[rd]), diagonal_sum);
        if (amd::abs(dj) <= tol) atomicMin(&piv[1], row + base);
        if (dj == R(0)) atomicMin(&piv[0], row + base);
        d[row] = dj;
        val[rd] = zero<T>();
    }
    mark_done(done, row);
}
INST_T(csrildlt0_amd, CSRILDLT0_P, (m, ptr, ind, val, d, map, positions, done, piv, tol, base))

// The legacy factorization records the exact and near minima. The descriptor keeps the
// analysis's symbolic minimum beside them, which wins ties with either numeric result.
extern "C" __global__ void sparse_factor_output(const int32_t* pivots, int32_t by_position, void* output) {
    if (threadIdx.x != 0 || blockIdx.x != 0) return;
    const int32_t exact = pivots[0], near = pivots[1], symbolic = pivots[2];
    const int32_t earliest = min(symbolic, min(exact, near));
    if (by_position) {
        *static_cast<int64_t*>(output) = earliest == INT32_MAX ? -1 : earliest;
    } else {
        *static_cast<uint32_t*>(output) = earliest == INT32_MAX ? 0 : earliest == symbolic ? 1 : earliest == exact ? 2 : 3;
    }
}
