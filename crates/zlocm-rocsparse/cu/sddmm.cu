// rocSPARSE 7.2.4's kernels of SDDMM (sddmm.rs), reproduced operation by operation on rsp.cuh: the default
// algorithm's dot products (level3/rocsparse_sddmm_csx_kernel.hpp, rocsparse_sddmm_coox_kernel.hpp,
// rocsparse_sddmm_ell.cpp) and the dense algorithm's conversion of C to a dense matrix (conversion/*2dense*) and
// sampling of the product back into C. Compute type T: float, double, the complex types and _Float16 (`_h`).
#include "rsp.cuh"

// An SDDMM as the kernels take it (`Sd` of sddmm.rs). A and B: dense, of data types at and bt, transposed when ta
// (tb), column-major when ca (cb). C: m x n with nnz entries of data type vt at val; ptr the CSR/CSC offsets or
// COO rows (index type pt), ind the column (CSR, COO, ELL) or row (CSC) indices (index type it). nt: the threads
// of one dot product; col: CSC (the column direction), or for COO the stride 2 of AOS indices; fma: the ELL kernel's
// `beta * val + alpha * sum` compiled to fma(alpha, sum, beta * val).
struct Sd {
    int64_t ta, tb, ca, cb;
    int64_t m, n, k, nnz;
    const void* a;
    int64_t at, lda;
    const void* b;
    int64_t bt, ldb;
    Sc alpha, beta;
    void* val;
    int64_t vt;
    const void* ptr;
    const void* ind;
    int64_t pt, it, base, nt, col, fma;
};

// rocsparse::wfreduce_sum<NT>; a _Float16 summed as float and rounded back (rocsparse_common.hpp).
template <class T> __device__ __forceinline__ T sd_reduce(T v, int nt) { return wf_sum<T>(v, nt); }
template <> __device__ __forceinline__ hf sd_reduce<hf>(hf v, int nt) {
    return __float2half_rn(wf_sum<float>(__half2float(v), nt));
}

// sum over k = slid, slid + nt, .. < K of fma(x[k * xinc], y[k * yinc], sum), x and y entries of arrays of data
// types xt and yt from offsets xo and yo.
template <class T>
__device__ __forceinline__ T sd_dot(const Sd& s, const void* xp, int64_t xt, int64_t xo, int64_t xinc,
                                    const void* yp, int64_t yt, int64_t yo, int64_t yinc, int slid) {
    T sum = tz<T>();
    for (int64_t k = slid; k < s.k; k += s.nt)
        sum = amd::fma(ldv<T>(xp, (int)xt, xo + k * xinc), ldv<T>(yp, (int)yt, yo + k * yinc), sum);
    return sum;
}

// incx and incy of the kernels: the steps along k of A's row and of B's column.
__device__ __forceinline__ int64_t sd_incx(const Sd& s) { return s.ca ? (!s.ta ? s.lda : 1) : (!s.ta ? 1 : s.lda); }
__device__ __forceinline__ int64_t sd_incy(const Sd& s) { return s.cb ? (!s.tb ? 1 : s.ldb) : (!s.tb ? s.ldb : 1); }
// The offsets of row i of op(A) and column j of op(B).
__device__ __forceinline__ int64_t sd_arow(const Sd& s, int64_t i) {
    return s.ca ? (!s.ta ? i : s.lda * i) : (!s.ta ? s.lda * i : i);
}
__device__ __forceinline__ int64_t sd_bcol(const Sd& s, int64_t j) {
    return s.cb ? (!s.tb ? s.ldb * j : j) : (!s.tb ? j : s.ldb * j);
}

// csx_val[at] = fma(beta, csx_val[at], alpha * sum) (the CSR, CSC and COO kernels), stored as `C = T` does; a
// float rounded to a half once more after its fma (gfx950's v_fma_mixlo_f16 of the fma's float result).
template <class T> __device__ __forceinline__ void sd_out(const Sd& s, int64_t at, T alpha, T beta, T sum) {
    stv<T>(s.val, (int)s.vt, at, amd::fma(beta, ldv<T>(s.val, (int)s.vt, at), amd::mul(alpha, sum)));
}

// sddmm_csx_kernel_wavefront_per_rowcol<256, 32, nt, row or column direction>: wavefront (32 lanes) w of block b
// takes row (column) 8 b + w; its groups of nt lanes take entries swid, swid + 32 / nt, ..; lane nt - 1 of a group
// writes.
template <class T> __device__ void sddmm_csx(Sd s) {
    const T alpha = s.alpha.get<T>(), beta = s.beta.get<T>();
    if (is0(alpha) && is1(beta)) return;
    const int nt = (int)s.nt, seqs = 32 / nt;
    const uint32_t tid = threadIdx.x, wid = tid / 32, lid = tid % 32, swid = lid / nt, slid = lid % nt;
    const int64_t rowcol = (int64_t)(256 / 32) * blockIdx.x + wid;
    if (rowcol >= (s.col ? s.n : s.m)) return;
    const int64_t incx = sd_incx(s), incy = sd_incy(s);
    const int64_t start = ldi(s.ptr, (int)s.pt, rowcol) - s.base, end = ldi(s.ptr, (int)s.pt, rowcol + 1) - s.base;
    for (int64_t at = start + swid; at < end; at += seqs) {
        const int64_t ind = ldi(s.ind, (int)s.it, at) - s.base;
        T sum = s.col ? sd_dot<T>(s, s.b, s.bt, sd_bcol(s, rowcol), incy, s.a, s.at, sd_arow(s, ind), incx, slid)
                      : sd_dot<T>(s, s.a, s.at, sd_arow(s, rowcol), incx, s.b, s.bt, sd_bcol(s, ind), incy, slid);
        sum = sd_reduce<T>(sum, nt);
        if (slid == (uint32_t)nt - 1) sd_out<T>(s, at, alpha, beta, sum);
    }
}

// sddmm_coox_kernel<512, nt, AOS>: group g of nt lanes of block b takes entry (512 / nt) b + g.
template <class T> __device__ void sddmm_coo(Sd s) {
    const T alpha = s.alpha.get<T>(), beta = s.beta.get<T>();
    if (is0(alpha) && is1(beta)) return;
    const int nt = (int)s.nt;
    const int64_t innz = (int64_t)blockIdx.x * (512 / nt) + threadIdx.x / nt;
    const uint32_t slid = threadIdx.x % nt;
    if (innz >= s.nnz) return;
    const int64_t stride = s.col ? 2 : 1;
    const int64_t i = ldi(s.ptr, (int)s.pt, innz * stride) - s.base, j = ldi(s.ind, (int)s.it, innz * stride) - s.base;
    T sum = sd_dot<T>(s, s.a, s.at, sd_arow(s, i), sd_incx(s), s.b, s.bt, sd_bcol(s, j), sd_incy(s), slid);
    sum = sd_reduce<T>(sum, nt);
    if (slid == (uint32_t)nt - 1) sd_out<T>(s, innz, alpha, beta, sum);
}

// beta * val + alpha * sum as hipcc compiles the ELL kernel's expression for T and C: two products and their sum
// (float into float or half, and the complex types), else fma(alpha, sum, beta * val).
template <class T> __device__ __forceinline__ T sd_ell_out(const Sd& s, T alpha, T sum, T bv) {
    if constexpr (std::is_same<T, cf>::value || std::is_same<T, cd>::value) {
        return amd::add(bv, amd::mul(alpha, sum));
    } else {
        return s.fma ? amd::fma(alpha, sum, bv) : amd::add(bv, amd::mul(alpha, sum));
    }
}

// sddmm_ell_kernel<512, nt> (rocsparse_sddmm_ell.cpp): entry innz of the column-major ELL arrays is in row
// innz % m; padding (a negative column) is left.
template <class T> __device__ void sddmm_ell(Sd s) {
    const T alpha = s.alpha.get<T>(), beta = s.beta.get<T>();
    if (is0(alpha) && is1(beta)) return;
    const int nt = (int)s.nt;
    const int64_t innz = (int64_t)blockIdx.x * (512 / nt) + threadIdx.x / nt;
    const uint32_t slid = threadIdx.x % nt;
    if (innz >= s.nnz) return;
    const int64_t i = innz % s.m, j = ldi(s.ind, (int)s.it, innz) - s.base;
    if (j < 0) return;
    T sum = sd_dot<T>(s, s.a, s.at, sd_arow(s, i), sd_incx(s), s.b, s.bt, sd_bcol(s, j), sd_incy(s), slid);
    sum = sd_reduce<T>(sum, nt);
    if (slid == (uint32_t)nt - 1) {
        const T bv = amd::mul(beta, ldv<T>(s.val, (int)s.vt, innz));
        stv<T>(s.val, (int)s.vt, innz, sd_ell_out<T>(s, alpha, sum, bv));
    }
}

#define SD_PARAMS(T) Sd s
#define SD_ARGS (s)
#define SD_INST(name)                                \
    INST_V1(name, s, float, SD_PARAMS, SD_ARGS)      \
    INST_V1(name, d, double, SD_PARAMS, SD_ARGS)     \
    INST_V1(name, c, cf, SD_PARAMS, SD_ARGS)         \
    INST_V1(name, z, cd, SD_PARAMS, SD_ARGS)         \
    INST_V1(name, h, hf, SD_PARAMS, SD_ARGS)
SD_INST(sddmm_csx)
SD_INST(sddmm_coo)
SD_INST(sddmm_ell)

// ---- the dense algorithm: C to a dense matrix D, the GEMM (sddmm.rs, on cuBLAS), D's entries back into C ----

// Copies value `from` of the array at p to entry `to` of the array at q, values of `size` bytes.
__device__ __forceinline__ void sd_copy(void* q, int64_t to, const void* p, int64_t from, int64_t size) {
    switch (size) {
    case 2: ((uint16_t*)q)[to] = ((const uint16_t*)p)[from]; break;
    case 4: ((uint32_t*)q)[to] = ((const uint32_t*)p)[from]; break;
    case 8: ((uint64_t*)q)[to] = ((const uint64_t*)p)[from]; break;
    default: ((uint4*)q)[to] = ((const uint4*)p)[from];
    }
}

// valset_2d: the n bytes at d zeroed (rocSPARSE writes static_cast<T>(0), all bits zero for every type).
extern "C" __global__ void sddmm_zero(uint32_t* d, int64_t n) {
    for (int64_t i = (int64_t)blockIdx.x * blockDim.x + threadIdx.x; i < n; i += (int64_t)gridDim.x * blockDim.x)
        d[i] = 0;
}

// The conversions of C to the column-major dense matrix d the SDDMM gives them (csx2dense, coo2dense,
// coo2dense_aos, ell2dense: entry (row, col) at d[col * ld + row], with CSR passed as the CSC matrix of C's
// transpose: entry (i, j) at d[i * ld + j]) when `back` is 0, and when it is 1 the sample kernels taking d's
// entries back into C's values (of `size` bytes). Each copies values; rocSPARSE's mapping of threads only orders
// writes of duplicate entries.

// CSR and CSC: outer index o (a CSR row, a CSC column) per block, its entries at d[o * ld + index].
extern "C" __global__ void sddmm_csx_dense(int64_t outer, const void* ptr, int64_t pt, const void* ind, int64_t it,
                                           int64_t base, void* val, int64_t size, void* d, int64_t ld, int64_t back) {
    for (int64_t o = blockIdx.x; o < outer; o += gridDim.x) {
        const int64_t start = ldi(ptr, (int)pt, o) - base, end = ldi(ptr, (int)pt, o + 1) - base;
        for (int64_t at = start + threadIdx.x; at < end; at += blockDim.x) {
            const int64_t at_d = o * ld + (ldi(ind, (int)it, at) - base);
            if (back) sd_copy(val, at, d, at_d, size);
            else sd_copy(d, at_d, val, at, size);
        }
    }
}

// COO (stride 1) and COO AOS (stride 2): entry e at d[col * ld + row].
extern "C" __global__ void sddmm_coo_dense(int64_t nnz, const void* row, const void* col, int64_t it, int64_t stride,
                                           int64_t base, void* val, int64_t size, void* d, int64_t ld, int64_t back) {
    for (int64_t e = (int64_t)blockIdx.x * blockDim.x + threadIdx.x; e < nnz; e += (int64_t)gridDim.x * blockDim.x) {
        const int64_t i = ldi(row, (int)it, e * stride) - base, j = ldi(col, (int)it, e * stride) - base;
        if (back) sd_copy(val, e, d, j * ld + i, size);
        else sd_copy(d, j * ld + i, val, e, size);
    }
}

// ELL (column-major, m rows, nnz = m * width): entries with a column in 0 .. n - 1 (ell2dense and
// sddmm_ell_sample_kernel skip the others).
extern "C" __global__ void sddmm_ell_dense(int64_t m, int64_t n, int64_t nnz, const void* col, int64_t it,
                                           int64_t base, void* val, int64_t size, void* d, int64_t ld, int64_t back) {
    for (int64_t e = (int64_t)blockIdx.x * blockDim.x + threadIdx.x; e < nnz; e += (int64_t)gridDim.x * blockDim.x) {
        const int64_t i = e % m, j = ldi(col, (int)it, e) - base;
        if (j < 0 || j >= n) continue;
        if (back) sd_copy(val, e, d, j * ld + i, size);
        else sd_copy(d, j * ld + i, val, e, size);
    }
}
