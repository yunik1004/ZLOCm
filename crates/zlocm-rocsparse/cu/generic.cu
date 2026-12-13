// Kernels of the generic API's shared parts (generic.rs): scalars, dense updates, and the conversions between sparse
// and dense matrices. Values of any data type are read into, and computed in, double precision complex numbers.
#include "gen.cuh"
#include <cuda_bf16.h>
#include <cuda_fp16.h>

// rocsparse_indextype and rocsparse_datatype values.
#define IT_I64 3
#define DT_F16 150
#define DT_F32 151
#define DT_F64 152
#define DT_C32 154
#define DT_C64 155
#define DT_I8 160
#define DT_U8 161
#define DT_I32 162
#define DT_U32 163
#define DT_BF16 168

__device__ __forceinline__ int64_t ldi(const void* p, int t, int64_t k) {
    return t == IT_I64 ? ((const int64_t*)p)[k] : (int64_t)((const int32_t*)p)[k];
}
__device__ __forceinline__ void sti(void* p, int t, int64_t k, int64_t v) {
    if (t == IT_I64) ((int64_t*)p)[k] = v;
    else ((int32_t*)p)[k] = (int32_t)v;
}

__device__ cd ldv(const void* p, int dt, int64_t k) {
    switch (dt) {
    case DT_F16: return {(double)__half2float(((const __half*)p)[k]), 0};
    case DT_BF16: return {(double)__bfloat162float(((const __nv_bfloat16*)p)[k]), 0};
    case DT_F32: return {(double)((const float*)p)[k], 0};
    case DT_F64: return {((const double*)p)[k], 0};
    case DT_C32: { cf v = ((const cf*)p)[k]; return {(double)v.x, (double)v.y}; }
    case DT_C64: return ((const cd*)p)[k];
    case DT_I8: return {(double)((const int8_t*)p)[k], 0};
    case DT_U8: return {(double)((const uint8_t*)p)[k], 0};
    case DT_I32: return {(double)((const int32_t*)p)[k], 0};
    case DT_U32: return {(double)((const uint32_t*)p)[k], 0};
    }
    return {0, 0};
}

__device__ void stv(void* p, int dt, int64_t k, cd v) {
    switch (dt) {
    case DT_F16: ((__half*)p)[k] = __float2half((float)v.x); break;
    case DT_BF16: ((__nv_bfloat16*)p)[k] = __float2bfloat16((float)v.x); break;
    case DT_F32: ((float*)p)[k] = (float)v.x; break;
    case DT_F64: ((double*)p)[k] = v.x; break;
    case DT_C32: ((cf*)p)[k] = {(float)v.x, (float)v.y}; break;
    case DT_C64: ((cd*)p)[k] = v; break;
    case DT_I8: ((int8_t*)p)[k] = (int8_t)llrint(v.x); break;
    case DT_U8: ((uint8_t*)p)[k] = (uint8_t)llrint(v.x); break;
    case DT_I32: ((int32_t*)p)[k] = (int32_t)llrint(v.x); break;
    case DT_U32: ((uint32_t*)p)[k] = (uint32_t)llrint(v.x); break;
    }
}

// A scalar: read through p (of data type dt) on the device, else the host value v.
struct Sc {
    const void* p;
    int64_t dt;
    cd v;
    __device__ __forceinline__ cd get() const { return p ? ldv(p, (int)dt, 0) : v; }
};

// *dst, of data type dt: the scalar s converted (a device scalar of another data type than the computation's).
extern "C" __global__ void cast_scalar(Sc s, int32_t dt, void* dst) {
    if (threadIdx.x == 0 && blockIdx.x == 0) stv(dst, dt, 0, s.get());
}

// A sparse matrix as its descriptor describes it (generic.rs's View).
struct View {
    int32_t fmt, rtype, ctype, vtype;
    int64_t rows, cols, nnz;
    const void *row, *col, *ind, *val;
    int64_t base, bd, dircol, ell_w, ell_cols, slice;
};

// The index of element (r, c) of a dense matrix with leading dimension ld (column major unless row).
__device__ __forceinline__ int64_t at(int64_t r, int64_t c, int64_t ld, int64_t row_major) {
    return row_major ? r * ld + c : c * ld + r;
}

// C = alpha tmp + beta C for an m x n dense C (tmp row major m x n, or absent: alpha is then 0), beta 0 ignoring C.
extern "C" __global__ void axpby_out(int64_t m, int64_t n, const cd* tmp, Sc alpha, void* C, int64_t ct, int64_t ld,
                                     int64_t row_major, Sc beta) {
    const cd al = alpha.get(), be = beta.get();
    GRID_LOOP(t, m * n) {
        const int64_t i = t / n, j = t % n, k = at(i, j, ld, row_major);
        cd v = tmp ? al * tmp[t] : cd{0, 0};
        if (be.x != 0 || be.y != 0) v += be * ldv(C, (int)ct, k);
        stv(C, (int)ct, k, v);
    }
}

// D[i, j] = A's value for each entry (i, j) of A in COO, CSR or CSC (D zero beforehand): a thread per entry of
// COO (rocSPARSE's coo2dense), per row of CSR and per column of CSC (csx2dense).
extern "C" __global__ void to_dense(View v, void* D, int64_t dt, int64_t ld, int64_t row_major) {
    const int64_t b = v.base;
    switch (v.fmt) {
    case 0: // COO
        GRID_LOOP(k, v.nnz) {
            const int64_t r = ldi(v.row, v.rtype, k) - b, c = ldi(v.col, v.ctype, k) - b;
            stv(D, (int)dt, at(r, c, ld, row_major), ldv(v.val, v.vtype, k));
        }
        break;
    case 2: // CSR
        GRID_LOOP(r, v.rows) {
            for (int64_t k = ldi(v.row, v.rtype, r) - b; k < ldi(v.row, v.rtype, r + 1) - b; k++)
                stv(D, (int)dt, at(r, ldi(v.col, v.ctype, k) - b, ld, row_major), ldv(v.val, v.vtype, k));
        }
        break;
    case 3: // CSC
        GRID_LOOP(c, v.cols) {
            for (int64_t k = ldi(v.col, v.ctype, c) - b; k < ldi(v.col, v.ctype, c + 1) - b; k++)
                stv(D, (int)dt, at(ldi(v.row, v.rtype, k) - b, c, ld, row_major), ldv(v.val, v.vtype, k));
        }
        break;
    }
}

__device__ __forceinline__ bool nonzero(cd v) { return v.x != 0 || v.y != 0; }

// cnt[l] (index type ct) = the nonzeros of line l of the m x n dense D (lines: rows unless by_col).
extern "C" __global__ void dense_count(int64_t m, int64_t n, const void* D, int64_t dt, int64_t ld, int64_t row_major,
                                       int64_t by_col, void* cnt, int64_t ct) {
    const int64_t lines = by_col ? n : m, len = by_col ? m : n;
    GRID_LOOP(l, lines) {
        int64_t c = 0;
        for (int64_t q = 0; q < len; q++) {
            const int64_t k = by_col ? at(q, l, ld, row_major) : at(l, q, ld, row_major);
            c += nonzero(ldv(D, (int)dt, k));
        }
        sti(cnt, (int)ct, l, c);
    }
}

// off[0] = base, off[l + 1] = base + cnt[0] + .. + cnt[l] for the n counts (index type ct) into off (type ot): one
// block of 1024 threads.
extern "C" __global__ void dense_offsets(int64_t n, const void* cnt, int64_t ct, void* off, int64_t ot, int64_t base) {
    __shared__ int64_t s[1024];
    __shared__ int64_t carry;
    if (threadIdx.x == 0) {
        carry = base;
        sti(off, (int)ot, 0, base);
    }
    __syncthreads();
    for (int64_t start = 0; start < n; start += 1024) {
        const int64_t i = start + threadIdx.x;
        s[threadIdx.x] = i < n ? ldi(cnt, (int)ct, i) : 0;
        __syncthreads();
        for (int o = 1; o < 1024; o *= 2) {
            const int64_t v = threadIdx.x >= o ? s[threadIdx.x - o] : 0;
            __syncthreads();
            s[threadIdx.x] += v;
            __syncthreads();
        }
        if (i < n) sti(off, (int)ot, i + 1, s[threadIdx.x] + carry);
        __syncthreads();
        if (threadIdx.x == 0) carry += s[1023];
        __syncthreads();
    }
}

// Writes the nonzeros of each line l of D from off[l] - obase on (off of index type ot): their minor index (and
// major index, when maj is given) plus base, and value.
extern "C" __global__ void dense_fill(int64_t m, int64_t n, const void* D, int64_t dt, int64_t ld, int64_t row_major,
                                      int64_t by_col, const void* off, int64_t ot, int64_t obase, void* maj,
                                      int64_t majt, void* mnr, int64_t mnrt, void* val, int64_t vt, int64_t base) {
    const int64_t lines = by_col ? n : m, len = by_col ? m : n;
    GRID_LOOP(l, lines) {
        int64_t p = ldi(off, (int)ot, l) - obase;
        for (int64_t q = 0; q < len; q++) {
            const int64_t k = by_col ? at(q, l, ld, row_major) : at(l, q, ld, row_major);
            const cd v = ldv(D, (int)dt, k);
            if (!nonzero(v)) continue;
            if (maj) sti(maj, (int)majt, p, l + base);
            sti(mnr, (int)mnrt, p, q + base);
            stv(val, (int)vt, p, v);
            p++;
        }
    }
}
