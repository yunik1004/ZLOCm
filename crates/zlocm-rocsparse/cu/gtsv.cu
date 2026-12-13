// rocSPARSE 7.2.4's tridiagonal solvers (gtsv.rs): gtsv's padded LBM/spike algorithm (precond/gtsv_device.h) and
// gtsv_no_pivot's and gtsv_no_pivot_strided_batch's cyclic reductions, parallel cyclic reductions and Thomas
// solves (gtsv_nopivot_device.h, gtsv_nopivot_strided_batch_device.h), each kernel computing rocSPARSE's values with
// AMD's operations in AMD's order (amd.cuh): every source expression rounded as hipcc compiles it for gfx9, `y - a *
// b` one fma, `a * b - c * d` an fma on the first product with the second rounded, products and quotients rounded
// one by one; complex values as rocsparse_complex_num computes them. The template parameters of rocSPARSE's kernels
// (BLOCKSIZE, BLOCKDIM, COLS) are launch arguments here: the block size the launch gives, `bdim` and `cols`.
// Shared memory is dynamic, sized by the launch. Kernels over grids of columns or systems in y take `y0`, the
// index of their first row of blocks: CUDA grids have at most 65535 rows, rocSPARSE's AMD grids more, so the
// launches run in parts.
#include "common.cuh"
#include "amd.cuh"

// a * b - c * d: one fma on the first product for real values; two products and a difference for complex ones.
__device__ __forceinline__ float dot_diff(float a, float b, float c, float d) {
    return amd::fma(a, b, -amd::mul(c, d));
}
__device__ __forceinline__ double dot_diff(double a, double b, double c, double d) {
    return amd::fma(a, b, -amd::mul(c, d));
}
template <class R> __device__ __forceinline__ cplx<R> dot_diff(cplx<R> a, cplx<R> b, cplx<R> c, cplx<R> d) {
    return amd::sub(amd::mul(a, b), amd::mul(c, d));
}

// --- gtsv: the padded spike solver ---

// gtsv_transpose_and_pad_array_shared_kernel: column bidy of `in` (leading dimension `stride`, m rows) padded with
// `pad` to m_pad rows and transposed by blocks of `bdim` rows, into column bidy of `out` (leading dimension m_pad).
#define GTSV_PAD_P(T) int64_t m, int64_t m_pad, int64_t stride, int64_t bdim, const T* in, T* out, T pad, int64_t y0
template <class T> __device__ void gtsv_pad(GTSV_PAD_P(T)) {
    extern __shared__ char smem[];
    T* stile = (T*)smem;
    int64_t bs = blockDim.x, tidx = threadIdx.x, bidx = blockIdx.x, bidy = (blockIdx.y + y0);
    int64_t gidx = tidx + bs * bidx;
    int64_t wid = tidx / (bs / bdim), lid = tidx % (bs / bdim);
    stile[tidx] = gidx < m ? in[gidx + bidy * stride] : pad;
    __syncthreads();
    int64_t nblocks = m_pad / bdim;
    int64_t k = (bs / bdim) * bidx + nblocks * wid + lid;
    if (k < m_pad) out[k + bidy * m_pad] = stile[bdim * lid + wid];
}
INST_T(gtsv_pad, GTSV_PAD_P, (m, m_pad, stride, bdim, in, out, pad, y0))

// gtsv_transpose_back_array_kernel: the inverse of gtsv_pad for the m rows of column bidy.
#define GTSV_BACK_P(T) int64_t m, int64_t m_pad, int64_t stride, int64_t bdim, const T* in, T* out, int64_t y0
template <class T> __device__ void gtsv_back(GTSV_BACK_P(T)) {
    int64_t gidx = threadIdx.x + (int64_t)blockDim.x * blockIdx.x, bidy = (blockIdx.y + y0);
    int64_t i = (gidx * bdim) % m_pad, j = (gidx * bdim) / m_pad, k = i + j;
    if (k < m) out[k + bidy * stride] = in[gidx + bidy * m_pad];
}
INST_T(gtsv_back, GTSV_BACK_P, (m, m_pad, stride, bdim, in, out, y0))

// rocsparse::abs of a value, as a double.
template <class T> __device__ __forceinline__ double dabs(T v) { return (double)amd::abs(v); }
// std::max of doubles.
__device__ __forceinline__ double dmax(double a, double b) { return a < b ? b : a; }

// gtsv_LBM_wv_kernel: the spikes w and v of each block of bdim rows, with Bunch-Kaufman's 1 x 1 or 2 x 2 pivots
// (kept in `pivot`, the multipliers in `mt`) for the right-hand sides to replay.
#define GTSV_WV_P(T) int64_t m_pad, int64_t bdim, const T* a, const T* b, const T* c, T* w, T* v, T* mt, int32_t* pivot
template <class T> __device__ void gtsv_wv(GTSV_WV_P(T)) {
    const double kappa = 0.5 * (sqrt(5.0) - 1.0);
    int64_t gid = threadIdx.x + (int64_t)blockDim.x * blockIdx.x;
    int64_t nblocks = m_pad / bdim;
    if (gid >= nblocks) return;
    T bk = b[gid];
    w[gid] = a[gid];
    v[gid + (bdim - 1) * nblocks] = c[gid + (bdim - 1) * nblocks];
    int64_t k = 0;
    while (k < m_pad) {
        T ck = c[k + gid];
        bool r1 = k < (bdim - 1) * nblocks, r2 = k < (bdim - 2) * nblocks;
        T ak_1 = r1 ? a[k + nblocks + gid] : zero<T>();
        T bk_1 = r1 ? b[k + nblocks + gid] : zero<T>();
        T ck_1 = r1 ? c[k + nblocks + gid] : zero<T>();
        T ak_2 = r2 ? a[k + 2 * nblocks + gid] : zero<T>();
        double sigma = dmax(dabs(ak_1), dabs(ak_2));
        sigma = dmax(dabs(bk_1), sigma);
        sigma = dmax(dabs(ck), sigma);
        sigma = dmax(dabs(ck_1), sigma);
        if (dabs(bk) * sigma >= kappa * dabs(amd::mul(ak_1, ck)) || k == (bdim - 1) * nblocks) {
            T iBk = amd::div(one<T>(), bk);
            bk_1 = sub_mul(bk_1, amd::mul(ak_1, ck), iBk);
            ak_1 = amd::mul(ak_1, iBk);
            ck = amd::mul(ck, iBk);
            T wk = w[k + gid], vk = v[k + gid];
            w[k + gid] = amd::mul(wk, iBk);
            v[k + gid] = amd::mul(vk, iBk);
            mt[k + gid] = ck;
            pivot[k + gid] = 1;
            if (r1) w[k + nblocks + gid] = sub_mul(w[k + nblocks + gid], ak_1, wk);
            bk = bk_1;
            k += nblocks;
        } else {
            T det = amd::div(one<T>(), dot_diff(bk, bk_1, ak_1, ck));
            T wk = w[k + gid], wk_1 = w[k + nblocks + gid];
            T vk = v[k + gid], vk_1 = v[k + nblocks + gid];
            w[k + gid] = amd::mul(dot_diff(bk_1, wk, ck, wk_1), det);
            v[k + gid] = amd::mul(dot_diff(bk_1, vk, ck, vk_1), det);
            mt[k + gid] = amd::mul(amd::mul(neg(ck), ck_1), det);
            pivot[k + gid] = 2;
            if (r1) {
                // -ak_1 * wk + bk * wk_1, as bk * wk_1 - ak_1 * wk.
                w[k + nblocks + gid] = amd::mul(dot_diff(bk, wk_1, ak_1, wk), det);
                v[k + nblocks + gid] = amd::mul(dot_diff(bk, vk_1, ak_1, vk), det);
                mt[k + nblocks + gid] = amd::mul(amd::mul(bk, ck_1), det);
                pivot[k + nblocks + gid] = 2;
            }
            T bk_2 = zero<T>();
            if (r2) {
                T p = amd::mul(amd::mul(ak_1, ak_2), det), q = amd::mul(amd::mul(bk, ak_2), det);
                w[k + 2 * nblocks + gid] = amd::add(w[k + 2 * nblocks + gid], dot_diff(p, wk, q, wk_1));
                bk_2 = sub_mul(b[k + 2 * nblocks + gid], amd::mul(amd::mul(ak_2, bk), ck_1), det);
            }
            bk = bk_2;
            k += 2 * nblocks;
        }
    }
    __threadfence();
    k -= nblocks;
    k -= nblocks * pivot[k + gid];
    while (k >= 0) {
        if (pivot[k + gid] == 1) {
            T tmp = mt[k + gid];
            w[k + gid] = sub_mul(w[k + gid], tmp, w[k + nblocks + gid]);
            v[k + gid] = sub_mul(v[k + gid], tmp, v[k + nblocks + gid]);
            k -= nblocks;
        } else {
            T tmp1 = mt[k + gid], tmp2 = mt[k - nblocks + gid];
            w[k + gid] = sub_mul(w[k + gid], tmp1, w[k + nblocks + gid]);
            w[k - nblocks + gid] = sub_mul(w[k - nblocks + gid], tmp2, w[k + nblocks + gid]);
            v[k + gid] = sub_mul(v[k + gid], tmp1, v[k + nblocks + gid]);
            v[k - nblocks + gid] = sub_mul(v[k - nblocks + gid], tmp2, v[k + nblocks + gid]);
            k -= 2 * nblocks;
        }
    }
}
INST_T(gtsv_wv, GTSV_WV_P, (m_pad, bdim, a, b, c, w, v, mt, pivot))

// gtsv_LBM_rhs_kernel: the pivots of gtsv_wv replayed on columns cols * bidy .. cols * (bidy + 1) of the padded
// right-hand sides (each column's arithmetic the same whatever cols).
#define GTSV_RHS_P(T) \
    int64_t m_pad, int64_t bdim, int64_t cols, const T* a, const T* b, const T* c, T* rhs, const T* mt, \
        const int32_t* pivot, int64_t y0
template <class T> __device__ void gtsv_rhs(GTSV_RHS_P(T)) {
    int64_t gid = threadIdx.x + (int64_t)blockDim.x * blockIdx.x, bidy = (blockIdx.y + y0);
    int64_t nblocks = m_pad / bdim;
    if (gid >= nblocks) return;
    T bk = b[gid];
    int64_t k = 0;
    while (k < m_pad) {
        T ck = c[k + gid];
        bool r1 = k < (bdim - 1) * nblocks, r2 = k < (bdim - 2) * nblocks;
        T ak_1 = r1 ? a[k + nblocks + gid] : zero<T>();
        T bk_1 = r1 ? b[k + nblocks + gid] : zero<T>();
        T ck_1 = r1 ? c[k + nblocks + gid] : zero<T>();
        T ak_2 = r2 ? a[k + 2 * nblocks + gid] : zero<T>();
        if (pivot[k + gid] == 1 || k == (bdim - 1) * nblocks) {
            T iBk = amd::div(one<T>(), bk);
            bk_1 = sub_mul(bk_1, amd::mul(ak_1, ck), iBk);
            for (int64_t col = 0; col < cols; col++) {
                T* r = rhs + m_pad * (cols * bidy + col);
                T rk = amd::mul(r[k + gid], iBk);
                r[k + gid] = rk;
                if (r1) r[k + nblocks + gid] = amd::fma(neg(ak_1), rk, r[k + nblocks + gid]);
            }
            bk = bk_1;
            k += nblocks;
        } else {
            T det = amd::div(one<T>(), dot_diff(bk, bk_1, ak_1, ck));
            T tmp1 = amd::mul(ak_1, ak_2), tmp2 = amd::mul(bk, ak_2);
            for (int64_t col = 0; col < cols; col++) {
                T* r = rhs + m_pad * (cols * bidy + col);
                T rk = amd::mul(r[k + gid], det), rk_1 = amd::mul(r[k + nblocks + gid], det);
                r[k + gid] = dot_diff(bk_1, rk, ck, rk_1);
                r[k + nblocks + gid] = dot_diff(bk, rk_1, ak_1, rk);
                if (r2) r[k + 2 * nblocks + gid] = amd::add(r[k + 2 * nblocks + gid], dot_diff(tmp1, rk, tmp2, rk_1));
            }
            T bk_2 = zero<T>();
            if (r2) bk_2 = sub_mul(b[k + 2 * nblocks + gid], amd::mul(amd::mul(ak_2, bk), ck_1), det);
            bk = bk_2;
            k += 2 * nblocks;
        }
    }
    __threadfence();
    k -= nblocks;
    k -= nblocks * pivot[k + gid];
    while (k >= 0) {
        if (pivot[k + gid] == 1) {
            T t = neg(mt[k + gid]);
            for (int64_t col = 0; col < cols; col++) {
                T* r = rhs + m_pad * (cols * bidy + col);
                r[k + gid] = amd::fma(t, r[k + nblocks + gid], r[k + gid]);
            }
            k -= nblocks;
        } else {
            T t = neg(mt[k + gid]), t1 = neg(mt[k - nblocks + gid]);
            for (int64_t col = 0; col < cols; col++) {
                T* r = rhs + m_pad * (cols * bidy + col);
                T x = r[k + nblocks + gid];
                r[k + gid] = amd::fma(t, x, r[k + gid]);
                r[k - nblocks + gid] = amd::fma(t1, x, r[k - nblocks + gid]);
            }
            k -= 2 * nblocks;
        }
    }
}
INST_T(gtsv_rhs, GTSV_RHS_P, (m_pad, bdim, cols, a, b, c, rhs, mt, pivot, y0))

// One reduction step of the spike solves, shared by the block and grid levels (bs the block size).
template <class T>
__device__ __forceinline__ void spike_reduce(int64_t bs, int64_t tidx, T* sw, T* sv, T* srhs) {
    for (int64_t stride = 2; stride <= bs; stride *= 2) {
        if (tidx < bs / stride) {
            int64_t index = stride * tidx + stride / 2 - 1;
            int64_t minus = index - stride / 2, plus = index + stride / 2;
            T det = amd::div(one<T>(), sub_mul(one<T>(), sw[index + 1], sv[index + bs]));
            T tmp1 = srhs[index + bs], tmp2 = srhs[index + 1];
            srhs[index + bs] = amd::mul(sub_mul(tmp1, sv[index + bs], tmp2), det);
            srhs[index + 1] = amd::mul(sub_mul(tmp2, tmp1, sw[index + 1]), det);
            srhs[minus + 1] = sub_mul(srhs[minus + 1], sv[minus + 1], srhs[index + 1]);
            srhs[plus + bs] = sub_mul(srhs[plus + bs], sw[plus + bs], srhs[index + bs]);
            sv[index + bs] = amd::mul(neg(det), amd::mul(sv[index + bs], sv[index + 1]));
            sv[index + 1] = amd::mul(det, sv[index + 1]);
            sw[index + 1] = amd::mul(neg(det), amd::mul(sw[index + bs], sw[index + 1]));
            sw[index + bs] = amd::mul(det, sw[index + bs]);
            sw[minus + 1] = sub_mul(sw[minus + 1], sv[minus + 1], sw[index + 1]);
            sv[minus + 1] = amd::mul(neg(sv[minus + 1]), sv[index + 1]);
            sv[plus + bs] = sub_mul(sv[plus + bs], sv[index + bs], sw[plus + bs]);
            sw[plus + bs] = amd::mul(neg(sw[plus + bs]), sw[index + bs]);
        }
        __syncthreads();
    }
}

// gtsv_spike_block_level_kernel: the spikes' tops and bottoms of each block of blockDim.x columns reduced, w2 and
// v2 (from bidy 0) and the right-hand side rows updated, the block's outer values to the scratch arrays.
#define GTSV_SPIKE_P(T)                                                                                              \
    int64_t m_pad, int64_t bdim, T* rhs, const T* w, const T* v, T* w2, T* v2, T* rhs_scratch, T* w_scratch, \
        T* v_scratch, int64_t y0
template <class T> __device__ void gtsv_spike(GTSV_SPIKE_P(T)) {
    extern __shared__ char smem[];
    int64_t bs = blockDim.x, tidx = threadIdx.x, bidx = blockIdx.x, bidy = (blockIdx.y + y0), g = gridDim.x;
    T *sw = (T*)smem, *sv = sw + 2 * bs, *srhs = sv + 2 * bs;
    int64_t gid = tidx + bs * bidx, nblocks = m_pad / bdim, last = (bdim - 1) * nblocks;
    bool in = gid < nblocks;
    sw[tidx] = in ? w[gid] : zero<T>();
    sw[tidx + bs] = in ? w[gid + last] : zero<T>();
    sv[tidx] = in ? v[gid] : zero<T>();
    sv[tidx + bs] = in ? v[gid + last] : zero<T>();
    srhs[tidx] = in ? rhs[gid + m_pad * bidy] : zero<T>();
    srhs[tidx + bs] = in ? rhs[gid + last + m_pad * bidy] : zero<T>();
    __syncthreads();
    spike_reduce(bs, tidx, sw, sv, srhs);
    if (in) {
        if (bidy == 0) {
            w2[gid] = sw[tidx];
            w2[gid + last] = sw[tidx + bs];
            v2[gid] = sv[tidx];
            v2[gid + last] = sv[tidx + bs];
        }
        rhs[gid + m_pad * bidy] = srhs[tidx];
        rhs[gid + last + m_pad * bidy] = srhs[tidx + bs];
    }
    if (tidx == 0) {
        if (bidy == 0) {
            w_scratch[bidx] = sw[0];
            w_scratch[g + bidx] = sw[2 * bs - 1];
            v_scratch[bidx] = sv[0];
            v_scratch[g + bidx] = sv[2 * bs - 1];
        }
        rhs_scratch[bidx + 2 * g * bidy] = srhs[0];
        rhs_scratch[g + bidx + 2 * g * bidy] = srhs[2 * bs - 1];
    }
}
INST_T(gtsv_spike, GTSV_SPIKE_P, (m_pad, bdim, rhs, w, v, w2, v2, rhs_scratch, w_scratch, v_scratch, y0))

// gtsv_solve_spike_grid_level_kernel: the blocks' outer values (blockDim.x blocks, a power of 2) solved, column
// blockIdx.y + y0 of rhs_scratch.
#define GTSV_GRID_P(T) T* rhs_scratch, const T* w_scratch, const T* v_scratch, int64_t y0
template <class T> __device__ void gtsv_grid(GTSV_GRID_P(T)) {
    extern __shared__ char smem[];
    int64_t bs = blockDim.x, tidx = threadIdx.x, bidy = (blockIdx.y + y0);
    T *sw = (T*)smem, *sv = sw + 2 * bs, *srhs = sv + 2 * bs;
    sw[tidx] = w_scratch[tidx];
    sw[tidx + bs] = w_scratch[tidx + bs];
    sv[tidx] = v_scratch[tidx];
    sv[tidx + bs] = v_scratch[tidx + bs];
    srhs[tidx] = rhs_scratch[tidx + 2 * bs * bidy];
    srhs[tidx + bs] = rhs_scratch[tidx + bs + 2 * bs * bidy];
    __syncthreads();
    spike_reduce(bs, tidx, sw, sv, srhs);
    for (int64_t stride = bs / 2; stride >= 2; stride /= 2) {
        if (tidx < bs / stride) {
            int64_t index = stride * tidx + stride / 2 - 1;
            int64_t minus = index - stride / 2, plus = index + stride / 2 + 1;
            minus = minus < 0 ? 0 : minus;
            plus = plus < bs ? plus : bs - 1;
            srhs[index + bs] = sub_mul(srhs[index + bs], sw[index + bs], srhs[minus + bs]);
            srhs[index + bs] = sub_mul(srhs[index + bs], sv[index + bs], srhs[plus]);
            srhs[index + 1] = sub_mul(srhs[index + 1], sw[index + 1], srhs[minus + bs]);
            srhs[index + 1] = sub_mul(srhs[index + 1], sv[index + 1], srhs[plus]);
        }
        __syncthreads();
    }
    rhs_scratch[tidx + 2 * bs * bidy] = srhs[tidx];
    rhs_scratch[tidx + bs + 2 * bs * bidy] = srhs[tidx + bs];
}
INST_T(gtsv_grid, GTSV_GRID_P, (rhs_scratch, w_scratch, v_scratch, y0))

// gtsv_solve_spike_propagate_kernel: the solved outer values propagated into each block's top and bottom rows.
#define GTSV_PROP_P(T) \
    int64_t m_pad, int64_t bdim, T* rhs, const T* w, const T* v, const T* rhs_scratch, int64_t y0
template <class T> __device__ void gtsv_prop(GTSV_PROP_P(T)) {
    extern __shared__ char smem[];
    int64_t bs = blockDim.x, tidx = threadIdx.x, bidx = blockIdx.x, bidy = (blockIdx.y + y0), g = gridDim.x;
    T *sw = (T*)smem, *sv = sw + 2 * bs, *srhs = sv + 2 * bs;
    int64_t gid = tidx + bs * bidx, nblocks = m_pad / bdim, last = (bdim - 1) * nblocks;
    bool in = gid < nblocks;
    sw[tidx] = in ? w[gid] : zero<T>();
    sw[tidx + bs] = in ? w[gid + last] : zero<T>();
    sv[tidx] = in ? v[gid] : zero<T>();
    sv[tidx + bs] = in ? v[gid + last] : zero<T>();
    srhs[tidx + 1] = in ? rhs[gid + last + m_pad * bidy] : zero<T>();
    srhs[tidx + 1 + bs] = in ? rhs[gid + m_pad * bidy] : zero<T>();
    __syncthreads();
    if (tidx == 0) {
        srhs[0] = bidx > 0 ? rhs_scratch[bidx + g - 1 + 2 * g * bidy] : zero<T>();
        srhs[2 * bs + 1] = bidx < g - 1 ? rhs_scratch[bidx + 1 + 2 * g * bidy] : zero<T>();
        srhs[bs + 1] = rhs_scratch[bidx + 2 * g * bidy];
        srhs[bs] = rhs_scratch[bidx + g + 2 * g * bidy];
    }
    __syncthreads();
    for (int64_t stride = bs; stride >= 2; stride /= 2) {
        if (tidx < bs / stride) {
            int64_t index = stride * tidx + stride / 2 - 1;
            int64_t minus = index - stride / 2, plus = index + stride / 2;
            srhs[index + 1] = sub_mul(srhs[index + 1], sv[index + bs], srhs[plus + 2 + bs]);
            srhs[index + 1] = sub_mul(srhs[index + 1], sw[index + bs], srhs[minus + 1]);
            srhs[index + bs + 2] = sub_mul(srhs[index + bs + 2], sv[index + 1], srhs[plus + 2 + bs]);
            srhs[index + bs + 2] = sub_mul(srhs[index + bs + 2], sw[index + 1], srhs[minus + 1]);
        }
        __syncthreads();
    }
    if (in) {
        rhs[gid + m_pad * bidy] = srhs[tidx + 1 + bs];
        rhs[gid + last + m_pad * bidy] = srhs[tidx + 1];
    }
}
INST_T(gtsv_prop, GTSV_PROP_P, (m_pad, bdim, rhs, w, v, rhs_scratch, y0))

// gtsv_spike_backward_substitution_kernel: each block's inner rows from its neighbours' outer rows.
#define GTSV_BSUB_P(T) int64_t m_pad, int64_t bdim, T* rhs, const T* w, const T* v, int64_t y0
template <class T> __device__ void gtsv_bsub(GTSV_BSUB_P(T)) {
    int64_t gid = threadIdx.x + (int64_t)blockDim.x * blockIdx.x, bidy = (blockIdx.y + y0);
    int64_t nblocks = m_pad / bdim;
    if (gid >= nblocks) return;
    T* r = rhs + m_pad * bidy;
    T tmp1 = gid > 0 ? r[gid - 1 + (bdim - 1) * nblocks] : zero<T>();
    T tmp2 = gid + bdim < m_pad ? r[gid + 1] : zero<T>();
    for (int64_t i = 1; i < bdim - 1; i++) {
        int64_t at = gid + i * nblocks;
        r[at] = sub_mul(r[at], w[at], tmp1);
        r[at] = sub_mul(r[at], v[at], tmp2);
    }
}
INST_T(gtsv_bsub, GTSV_BSUB_P, (m_pad, bdim, rhs, w, v, y0))

// --- gtsv_no_pivot and gtsv_no_pivot_strided_batch ---
//
// System blockIdx (x for the shared-memory kernels, y for the staged ones) has its diagonals at `ds` times its
// index (0 for gtsv_no_pivot's one matrix, the batch stride for a strided batch) and its right-hand side at `xs`
// times its index (ldb, or the batch stride).

// One parallel cyclic reduction step of row `tid` of n rows (neighbours clamped to 0 and `last`): the new a, b, c
// and right-hand side.
template <class T>
__device__ __forceinline__ void pcr_row(const T* sa, const T* sb, const T* sc, const T* srhs, int64_t tid,
                                        int64_t stride, int64_t last, T& ta, T& tb, T& tc, T& trhs) {
    int64_t right = tid + stride, left = tid - stride;
    if (right >= last) right = last;
    if (left < 0) left = 0;
    T k1 = amd::div(sa[tid], sb[left]);
    T k2 = amd::div(sc[tid], sb[right]);
    tb = sub_mul(sub_mul(sb[tid], sc[left], k1), sa[right], k2);
    trhs = sub_mul(sub_mul(srhs[tid], srhs[left], k1), srhs[right], k2);
    ta = amd::mul(neg(sa[left]), k1);
    tc = amd::mul(neg(sc[right]), k2);
}

// The 2 x 2 system of rows i and j.
template <class T>
__device__ __forceinline__ void solve2(const T* sa, const T* sb, const T* sc, const T* srhs, T* sx, int64_t i,
                                       int64_t j) {
    T det = amd::div(one<T>(), dot_diff(sb[j], sb[i], sc[i], sa[j]));
    sx[i] = amd::mul(dot_diff(sb[j], srhs[i], sc[i], srhs[j]), det);
    sx[j] = amd::mul(dot_diff(srhs[j], sb[i], srhs[i], sa[j]), det);
}

// Parallel cyclic reduction of the n rows in shared memory, then the 2 x 2 systems (rows i and i + n / 2; for
// `odd`, a row without partner solved alone): gtsv_nopivot_pcr_pow2_shared_kernel (n = m) and
// gtsv_nopivot_pcr_shared_kernel (n the block size, m <= n, `odd`), and the pcr stage of the crpcr kernel.
template <class T>
__device__ void pcr_shared(int64_t n, int64_t tid, int64_t last, int64_t valid, T* sa, T* sb, T* sc, T* srhs,
                           T* sx) {
    int64_t iter = 0;
    while ((int64_t)2 << iter < n) iter++;
    int64_t stride = 1;
    for (int64_t j = 0; j < iter; j++) {
        T ta, tb, tc, trhs;
        if (tid < n) pcr_row(sa, sb, sc, srhs, tid, stride, last, ta, tb, tc, trhs);
        __syncthreads();
        if (tid < n) {
            sb[tid] = tb;
            srhs[tid] = trhs;
            sa[tid] = ta;
            sc[tid] = tc;
        }
        stride <<= 1;
        __syncthreads();
    }
    if (tid < n / 2) {
        int64_t i = tid, j = tid + stride;
        if (j < valid) solve2(sa, sb, sc, srhs, sx, i, j);
        else sx[i] = amd::div(srhs[i], sb[i]);
    }
}

#define NP_SMALL_P(T) int64_t m, const T* dl, const T* d, const T* du, int64_t ds, T* x, int64_t xs
// gtsv_nopivot_pcr_pow2_shared_kernel (m threads) and gtsv_nopivot_pcr_shared_kernel (a power of 2 threads, m or
// more), one system per block.
template <class T> __device__ void np_pcr(NP_SMALL_P(T)) {
    extern __shared__ char smem[];
    int64_t bs = blockDim.x, tid = threadIdx.x, sys = blockIdx.x;
    T *sa = (T*)smem, *sb = sa + bs + 1, *sc = sb + bs + 1, *srhs = sc + bs + 1, *sx = srhs + bs + 1;
    const T *a = dl + ds * sys, *b = d + ds * sys, *c = du + ds * sys;
    T* r = x + xs * sys;
    bool in = tid < m;
    sa[tid] = in ? a[tid] : zero<T>();
    sb[tid] = in ? b[tid] : zero<T>();
    sc[tid] = in ? c[tid] : zero<T>();
    srhs[tid] = in ? r[tid] : zero<T>();
    __syncthreads();
    // The power-of-2 kernel clamps neighbours to its block (= m); the other to m.
    pcr_shared(bs, tid, m - 1, m, sa, sb, sc, srhs, sx);
    __syncthreads();
    if (in) r[tid] = sx[tid];
}
INST_T(np_pcr, NP_SMALL_P, (m, dl, d, du, ds, x, xs))

// Cyclic reduction of the 2 * blockDim.x rows in shared memory, forward (`down`) or back: the CR steps of
// gtsv_nopivot_crpcr_pow2_shared_kernel and gtsv_nopivot_cr_pow2_stage2_kernel. `steps` reductions from
// stride 1; the back substitution from the stride the forward steps left, for the rows of `count` threads first.
template <class T>
__device__ int64_t cr_forward(int64_t bs, int64_t tid, int64_t steps, T* sa, T* sb, T* sc, T* srhs) {
    int64_t stride = 1, i = bs;
    for (int64_t j = 0; j < steps; j++) {
        stride <<= 1;
        if (tid < i) {
            int64_t index = stride * tid + stride - 1;
            int64_t left = index - (stride >> 1), right = index + (stride >> 1);
            if (right >= 2 * bs) right = 2 * bs - 1;
            T k1 = amd::div(sa[index], sb[left]);
            T k2 = amd::div(sc[index], sb[right]);
            sb[index] = sub_mul(sub_mul(sb[index], sc[left], k1), sa[right], k2);
            srhs[index] = sub_mul(sub_mul(srhs[index], srhs[left], k1), srhs[right], k2);
            sa[index] = amd::mul(neg(sa[left]), k1);
            sc[index] = amd::mul(neg(sc[right]), k2);
        }
        i >>= 1;
        __syncthreads();
    }
    return stride;
}

template <class T>
__device__ void cr_backward(int64_t tid, int64_t steps, int64_t stride, int64_t i, const T* sa, const T* sb,
                            const T* sc, const T* srhs, T* sx) {
    for (int64_t j = 0; j < steps; j++) {
        __syncthreads();
        if (tid < i) {
            int64_t index = stride * tid + stride / 2 - 1;
            int64_t left = index - (stride >> 1), right = index + (stride >> 1);
            if (left < 0) sx[index] = amd::div(sub_mul(srhs[index], sc[index], sx[right]), sb[index]);
            else
                sx[index] =
                    amd::div(sub_mul(sub_mul(srhs[index], sa[index], sx[left]), sc[index], sx[right]), sb[index]);
        }
        stride >>= 1;
        i <<= 1;
    }
}

// gtsv_nopivot_crpcr_pow2_shared_kernel: m = 2 * blockDim.x rows, CR down to 64 rows, PCR on those, CR back.
template <class T> __device__ void np_crpcr(NP_SMALL_P(T)) {
    extern __shared__ char smem[];
    const int64_t pcr = 64;
    int64_t bs = blockDim.x, tid = threadIdx.x, sys = blockIdx.x, n2 = 2 * bs;
    T *sa = (T*)smem, *sb = sa + n2, *sc = sb + n2, *srhs = sc + n2, *sx = srhs + n2;
    T *spa = sx + n2, *spb = spa + pcr, *spc = spb + pcr, *sprhs = spc + pcr, *spx = sprhs + pcr;
    const T *a = dl + ds * sys, *b = d + ds * sys, *c = du + ds * sys;
    T* r = x + xs * sys;
    sa[tid] = a[tid];
    sa[tid + bs] = a[tid + bs];
    sb[tid] = b[tid];
    sb[tid + bs] = b[tid + bs];
    sc[tid] = c[tid];
    sc[tid + bs] = c[tid + bs];
    srhs[tid] = r[tid];
    srhs[tid + bs] = r[tid + bs];
    __syncthreads();
    int64_t tot = 0, pcr_iter = 5; // log2(bs), log2(64 / 2)
    while (((int64_t)1 << tot) < bs) tot++;
    int64_t cr_iter = tot - pcr_iter;
    int64_t stride = cr_forward(bs, tid, cr_iter, sa, sb, sc, srhs);
    if (tid < pcr) {
        spa[tid] = sa[tid * stride + stride - 1];
        spb[tid] = sb[tid * stride + stride - 1];
        spc[tid] = sc[tid * stride + stride - 1];
        sprhs[tid] = srhs[tid * stride + stride - 1];
    }
    __syncthreads();
    pcr_shared(pcr, tid, pcr - 1, pcr, spa, spb, spc, sprhs, spx);
    __syncthreads();
    if (tid < pcr) sx[tid * stride + stride - 1] = spx[tid];
    cr_backward(tid, cr_iter, stride, pcr, sa, sb, sc, srhs, sx);
    __syncthreads();
    r[tid] = sx[tid];
    r[tid + bs] = sx[tid + bs];
}
INST_T(np_crpcr, NP_SMALL_P, (m, dl, d, du, ds, x, xs))

// gtsv_nopivot_pcr_stage1_kernel and its variants: one PCR step of the m rows of system blockIdx.y + y0 from the
// arrays `*0` (its diagonals at ds0 times its index, its right-hand side at xs0) to `*1` (at ds1, xs1).
#define NP_STAGE1_P(T)                                                                                     \
    int64_t stride, int64_t m, const T* a0, const T* b0, const T* c0, const T* rhs0, int64_t ds0, int64_t xs0, \
        T* a1, T* b1, T* c1, T* rhs1, int64_t ds1, int64_t xs1, int64_t y0
template <class T> __device__ void np_stage1(NP_STAGE1_P(T)) {
    int64_t gid = threadIdx.x + (int64_t)blockDim.x * blockIdx.x, sys = (blockIdx.y + y0);
    if (gid >= m) return;
    const T *a = a0 + ds0 * sys, *b = b0 + ds0 * sys, *c = c0 + ds0 * sys, *r = rhs0 + xs0 * sys;
    T ta, tb, tc, trhs;
    pcr_row(a, b, c, r, gid, stride, m - 1, ta, tb, tc, trhs);
    a1[ds1 * sys + gid] = ta;
    b1[ds1 * sys + gid] = tb;
    c1[ds1 * sys + gid] = tc;
    rhs1[xs1 * sys + gid] = trhs;
}
INST_T(np_stage1, NP_STAGE1_P, (stride, m, a0, b0, c0, rhs0, ds0, xs0, a1, b1, c1, rhs1, ds1, xs1, y0))

// The stage-2 kernels: system blockIdx.y + y0's subsystem blockIdx.x (every gridDim.x-th row from blockIdx.x) of
// the stage-1 arrays (diagonals at ds times the system, right-hand side at m times it), solved into x (at xs).
#define NP_STAGE2_P(T) \
    int64_t m, const T* a, const T* b, const T* c, const T* rhs, int64_t ds, T* x, int64_t xs, int64_t y0

// gtsv_nopivot_cr_pow2_stage2_kernel: 2 * blockDim.x rows by cyclic reduction.
template <class T> __device__ void np_cr2(NP_STAGE2_P(T)) {
    extern __shared__ char smem[];
    int64_t bs = blockDim.x, tid = threadIdx.x, g = gridDim.x, sub = blockIdx.x, sys = (blockIdx.y + y0), n2 = 2 * bs;
    T *sa = (T*)smem, *sb = sa + n2, *sc = sb + n2, *srhs = sc + n2, *sx = srhs + n2;
    const T *pa = a + ds * sys, *pb = b + ds * sys, *pc = c + ds * sys, *pr = rhs + m * sys;
    for (int64_t h = 0; h < 2; h++) {
        int64_t t = tid + h * bs, at = g * t + sub;
        sa[t] = pa[at];
        sb[t] = pb[at];
        sc[t] = pc[at];
        srhs[t] = pr[at];
        sx[t] = zero<T>();
    }
    __syncthreads();
    int64_t iter = 0;
    while (((int64_t)1 << iter) < bs) iter++;
    int64_t stride = cr_forward(bs, tid, iter, sa, sb, sc, srhs);
    if (tid == 0) solve2(sa, sb, sc, srhs, sx, stride - 1, 2 * stride - 1);
    cr_backward(tid, iter, stride, 2, sa, sb, sc, srhs, sx);
    __syncthreads();
    x[xs * sys + g * tid + sub] = sx[tid];
    x[xs * sys + g * (tid + bs) + sub] = sx[tid + bs];
}
INST_T(np_cr2, NP_STAGE2_P, (m, a, b, c, rhs, ds, x, xs, y0))

// gtsv_nopivot_pcr_stage2_kernel: up to blockDim.x rows by parallel cyclic reduction, the rows past m padded with
// the subsystem's last row.
template <class T> __device__ void np_pcr2(NP_STAGE2_P(T)) {
    extern __shared__ char smem[];
    int64_t bs = blockDim.x, tid = threadIdx.x, g = gridDim.x, sub = blockIdx.x, sys = (blockIdx.y + y0);
    T *sa = (T*)smem, *sb = sa + bs, *sc = sb + bs, *srhs = sc + bs, *sx = srhs + bs;
    const T *pa = a + ds * sys, *pb = b + ds * sys, *pc = c + ds * sys, *pr = rhs + m * sys;
    int64_t gid = g * tid + sub, at = gid < m ? gid : m - g + sub;
    sa[tid] = pa[at];
    sb[tid] = pb[at];
    sc[tid] = pc[at];
    srhs[tid] = pr[at];
    __syncthreads();
    pcr_shared(bs, tid, bs - 1, bs, sa, sb, sc, srhs, sx);
    __syncthreads();
    if (gid < m) x[xs * sys + gid] = sx[tid];
}
INST_T(np_pcr2, NP_STAGE2_P, (m, a, b, c, rhs, ds, x, xs, y0))

// gtsv_nopivot_thomas_stage2_kernel (and its power-of-2 variant): subsystem gid (every stride-th row from gid) of
// column blockIdx.y + y0 by the Thomas algorithm, c1 and rhs1 the forward sweep's arrays, into B.
#define NP_THOMAS_P(T)                                                                                    \
    int64_t stride, int64_t m, const T* a0, const T* b0, const T* c0, const T* rhs0, T* c1, T* rhs1, T* B, \
        int64_t ldb, int64_t y0
template <class T> __device__ void np_thomas(NP_THOMAS_P(T)) {
    int64_t gid = threadIdx.x + (int64_t)blockDim.x * blockIdx.x, col = (blockIdx.y + y0);
    if (gid >= stride) return;
    int64_t size = (m - gid - 1) / stride + 1;
    const T* r0 = rhs0 + m * col;
    T *r1 = rhs1 + m * col, *x = B + ldb * col;
    c1[gid] = amd::div(c0[gid], b0[gid]);
    r1[gid] = amd::div(r0[gid], b0[gid]);
    for (int64_t i = 1; i < size; i++) {
        int64_t index = stride * i + gid, minus = stride * (i - 1) + gid;
        T k = amd::div(one<T>(), sub_mul(b0[index], c1[minus], a0[index]));
        c1[index] = amd::mul(c0[index], k);
        r1[index] = amd::mul(sub_mul(r0[index], r1[minus], a0[index]), k);
    }
    x[stride * (size - 1) + gid] = r1[stride * (size - 1) + gid];
    for (int64_t i = size - 2; i >= 0; i--) {
        int64_t index = stride * i + gid, plus = stride * (i + 1) + gid;
        x[index] = sub_mul(r1[index], c1[index], x[plus]);
    }
}
INST_T(np_thomas, NP_THOMAS_P, (stride, m, a0, b0, c0, rhs0, c1, rhs1, B, ldb, y0))
