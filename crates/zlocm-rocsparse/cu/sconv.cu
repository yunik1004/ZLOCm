// Kernels of the generic sparse conversions and checks (sconv.rs): rocSPARSE's convert_array, csr2coo, coo2csr,
// csr2csc (a stable sort by column), csr2ell, ell2csr, csr2bsr, bsr2csr and the triangle extraction, over index
// arrays of 32- or 64-bit integers (type tags of rocsparse_indextype) and values moved as bytes.
#include "sort.cuh"
#include <cuda_bf16.h>
#include <cuda_fp16.h>

// rocsparse_indextype_i64 and the rocsparse_datatype values.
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

__device__ __forceinline__ int64_t ld(const void* p, int64_t t, int64_t k) {
    return t == IT_I64 ? ((const int64_t*)p)[k] : (int64_t)((const int32_t*)p)[k];
}
__device__ __forceinline__ void st(void* p, int64_t t, int64_t k, int64_t v) {
    if (t == IT_I64) ((int64_t*)p)[k] = v;
    else ((int32_t*)p)[k] = (int32_t)v;
}
// Copies element `s` of src to element `d` of dst, elements of es bytes.
__device__ __forceinline__ void mv(char* dst, int64_t d, const char* src, int64_t s, int64_t es) {
    for (int64_t b = 0; b < es; b++) dst[d * es + b] = src[s * es + b];
}
__device__ __forceinline__ void zero(char* dst, int64_t d, int64_t es) {
    for (int64_t b = 0; b < es; b++) dst[d * es + b] = 0;
}

// In-place inclusive scan of the n integers of type t at a, by one block of 1024 threads.
extern "C" __global__ void scan_idx(int64_t n, void* a, int64_t t) {
    __shared__ int64_t s[1024];
    __shared__ int64_t carry;
    if (threadIdx.x == 0) carry = 0;
    __syncthreads();
    for (int64_t start = 0; start < n; start += 1024) {
        const int64_t i = start + threadIdx.x;
        s[threadIdx.x] = i < n ? ld(a, t, i) : 0;
        __syncthreads();
        for (int off = 1; off < 1024; off *= 2) {
            const int64_t v = threadIdx.x >= off ? s[threadIdx.x - off] : 0;
            __syncthreads();
            s[threadIdx.x] += v;
            __syncthreads();
        }
        if (i < n) st(a, t, i, s[threadIdx.x] + carry);
        __syncthreads();
        if (threadIdx.x == 0) carry += s[1023];
        __syncthreads();
    }
}

// *out = a[k] - base, a 64-bit integer (the number of entries an offset array ends with).
extern "C" __global__ void grab(const void* a, int64_t t, int64_t k, int64_t base, int64_t* out) {
    if (tid() == 0) *out = ld(a, t, k) - base;
}

// rocSPARSE's copy_indexbase_iarray_mix_safe and copy_iarray_mix_safe: dst[i * dinc] = src[i * sinc] - sbase +
// dbase, counting in *bad the values the destination type cannot hold (left unwritten).
extern "C" __global__ void cvt_idx(int64_t n, void* dst, int64_t dt, int64_t dinc, int64_t dbase, const void* src,
                                   int64_t sty, int64_t sinc, int64_t sbase, unsigned long long* bad) {
    GRID_LOOP(i, n) {
        const int64_t s = ld(src, sty, i * sinc);
        if (dt != IT_I64 && (s > INT32_MAX || s < INT32_MIN))
            atomicAdd(bad, 1ull);
        else
            st(dst, dt, i * dinc, s - sbase + dbase);
    }
}

// The largest of the non-negative doubles at p and v.
__device__ __forceinline__ void atomic_max_pos(double* p, double v) {
    atomicMax((unsigned long long*)p, (unsigned long long)__double_as_longlong(v));
}

// Value `i` of the array `p` of data type `t` as a complex double (every data type's values are exact there).
__device__ __forceinline__ cd ldv(const void* p, int64_t t, int64_t i) {
    switch (t) {
    case DT_I8: return {(double)((const int8_t*)p)[i], 0.0};
    case DT_U8: return {(double)((const uint8_t*)p)[i], 0.0};
    case DT_I32: return {(double)((const int32_t*)p)[i], 0.0};
    case DT_U32: return {(double)((const uint32_t*)p)[i], 0.0};
    case DT_F16: return {(double)__half2float(((const __half*)p)[i]), 0.0};
    case DT_BF16: return {(double)__bfloat162float(((const __nv_bfloat16*)p)[i]), 0.0};
    case DT_F32: return {(double)((const float*)p)[i], 0.0};
    case DT_F64: return {((const double*)p)[i], 0.0};
    case DT_C32: {
        const cf v = ((const cf*)p)[i];
        return {(double)v.x, (double)v.y};
    }
    default: return ((const cd*)p)[i];
    }
}

// x truncated towards zero and saturated to [lo, hi], NaN to 0: an integer target's value.
__device__ __forceinline__ double sat(double x, double lo, double hi) {
    return isnan(x) ? 0.0 : fmin(fmax(trunc(x), lo), hi);
}

// Stores v as value `i` of the array `p` of data type `t` (a real target takes the real part: the caller refuses
// complex sources for those); returns the value stored, as a complex double.
__device__ __forceinline__ cd stv(void* p, int64_t t, int64_t i, cd v) {
    switch (t) {
    case DT_I8: {
        const int8_t r = (int8_t)sat(v.x, INT8_MIN, INT8_MAX);
        ((int8_t*)p)[i] = r;
        return {(double)r, 0.0};
    }
    case DT_U8: {
        const uint8_t r = (uint8_t)sat(v.x, 0, UINT8_MAX);
        ((uint8_t*)p)[i] = r;
        return {(double)r, 0.0};
    }
    case DT_I32: {
        const int32_t r = (int32_t)sat(v.x, INT32_MIN, INT32_MAX);
        ((int32_t*)p)[i] = r;
        return {(double)r, 0.0};
    }
    case DT_U32: {
        const uint32_t r = (uint32_t)sat(v.x, 0, UINT32_MAX);
        ((uint32_t*)p)[i] = r;
        return {(double)r, 0.0};
    }
    case DT_F16: {
        const __half r = __double2half(v.x);
        ((__half*)p)[i] = r;
        return {(double)__half2float(r), 0.0};
    }
    case DT_BF16: {
        const __nv_bfloat16 r = __double2bfloat16(v.x);
        ((__nv_bfloat16*)p)[i] = r;
        return {(double)__bfloat162float(r), 0.0};
    }
    case DT_F32: {
        const float r = (float)v.x;
        ((float*)p)[i] = r;
        return {(double)r, 0.0};
    }
    case DT_F64: ((double*)p)[i] = v.x; return {v.x, 0.0};
    case DT_C32: {
        const cf r = {(float)v.x, (float)v.y};
        ((cf*)p)[i] = r;
        return {(double)r.x, (double)r.y};
    }
    default: ((cd*)p)[i] = v; return v;
    }
}

// rocSPARSE's copy_farray_mix_safe_kernel_t, for every pair of different data types whose source is not complex
// or whose target is (sconv.rs refuses the others): each value rounded to the nearest of the target type (integers:
// truncated towards zero and saturated, NaN to 0; a real source's imaginary part 0), the largest error |s - t| in
// *err (as rocSPARSE's for the pairs it converts). rocSPARSE 7.2.4 has kernels for f32 to f64, c32 to c64, f32,
// f64 or c64 to c32 and f64 to f32 only, and an empty kernel that writes nothing for every other pair: those are
// converted here (ARCHITECTURE.md, rocSPARSE's deliberate deviations).
extern "C" __global__ void cvt_val(int64_t n, void* dst, int64_t dt, const void* src, int64_t sdt, double* err) {
    GRID_LOOP(i, n) {
        const cd s = ldv(src, sdt, i);
        const cd t = stv(dst, dt, i, s);
        const double e = hypot(s.x - t.x, s.y - t.y);
        if (e != 0.0) atomic_max_pos(err, e);
    }
}

// rocSPARSE's csr2coo: row[k] = i + base for the entries k of row i.
extern "C" __global__ void csr2coo(int64_t m, const void* ptr, int64_t pt, int64_t base, void* row, int64_t rt) {
    GRID_LOOP(i, m) {
        const int64_t e = ld(ptr, pt, i + 1) - base;
        for (int64_t k = ld(ptr, pt, i) - base; k < e; k++) st(row, rt, k, i + base);
    }
}

// rocSPARSE's coo2csr_kernel: ptr[i] = the first entry whose row index is not below i + base (rows sorted).
extern "C" __global__ void coo2csr(int64_t m, int64_t nnz, const void* row, int64_t rt, void* ptr, int64_t pt,
                                   int64_t base) {
    GRID_LOOP(g, m) {
        if (g == 0) {
            st(ptr, pt, 0, base);
            st(ptr, pt, m, nnz + base);
            continue;
        }
        int64_t lo = 0, hi = nnz;
        const int64_t key = g + base;
        while (lo < hi) {
            const int64_t mid = lo + ((hi - lo) >> 1);
            if (ld(row, rt, mid) < key) lo = mid + 1;
            else hi = mid;
        }
        st(ptr, pt, g, lo + base);
    }
}

// The same over sorted 64-bit keys: the offsets of the lines the keys name.
extern "C" __global__ void keys2ptr(int64_t m, int64_t nnz, const uint64_t* keys, void* ptr, int64_t pt,
                                    int64_t base) {
    GRID_LOOP(g, m) {
        if (g == 0) {
            st(ptr, pt, 0, base);
            st(ptr, pt, m, nnz + base);
            continue;
        }
        int64_t lo = 0, hi = nnz;
        const int64_t key = g + base;
        while (lo < hi) {
            const int64_t mid = lo + ((hi - lo) >> 1);
            if ((int64_t)keys[mid] < key) lo = mid + 1;
            else hi = mid;
        }
        st(ptr, pt, g, lo + base);
    }
}

// keys[k] = ind[k] as a sort key.
extern "C" __global__ void idx2keys(int64_t n, const void* ind, int64_t it, uint64_t* keys) {
    GRID_LOOP(k, n) keys[k] = (uint64_t)ld(ind, it, k);
}

// dst[i] = src[perm[i]] of an index array, and of values of es bytes when both value arrays are given.
extern "C" __global__ void permute(int64_t n, const int64_t* perm, const void* src, int64_t sty, void* dst,
                                   int64_t dty, const char* vsrc, char* vdst, int64_t es) {
    GRID_LOOP(i, n) {
        const int64_t p = perm[i];
        if (src) st(dst, dty, i, ld(src, sty, p));
        if (vsrc && vdst) mv(vdst, i, vsrc, p, es);
    }
}

// rocSPARSE's ell_width_kernel: *w = the largest row length of a CSR matrix.
extern "C" __global__ void csr_width(int64_t m, const void* ptr, int64_t pt, unsigned long long* w) {
    GRID_LOOP(i, m) atomicMax(w, (unsigned long long)(ld(ptr, pt, i + 1) - ld(ptr, pt, i)));
}

// rocSPARSE's csr2ell_device: row i's first `width` entries in ELL slots p * m + i, the rest padded with column -1
// and value 0.
extern "C" __global__ void csr2ell(int64_t m, const void* ptr, int64_t pt, const void* ind, int64_t it,
                                   const char* val, int64_t es, int64_t cbase, int64_t width, void* eind, int64_t et,
                                   char* eval, int64_t ebase) {
    GRID_LOOP(i, m) {
        const int64_t s = ld(ptr, pt, i) - cbase, e = ld(ptr, pt, i + 1) - cbase;
        int64_t p = 0;
        for (int64_t k = s; k < e && p < width; k++, p++) {
            st(eind, et, p * m + i, ld(ind, it, k) - cbase + ebase);
            if (val && eval) mv(eval, p * m + i, val, k, es);
        }
        for (int64_t q = e - s; q < width; q++) {
            st(eind, et, q * m + i, -1);
            if (val && eval) zero(eval, q * m + i, es);
        }
    }
}

// rocSPARSE's ell2csr_nnz_per_row: ptr[i + 1] = the entries of ELL row i with a column in [0, n); ptr[0] = base.
extern "C" __global__ void ell_count(int64_t m, int64_t n, int64_t width, const void* eind, int64_t et,
                                     int64_t ebase, void* ptr, int64_t pt, int64_t base) {
    GRID_LOOP(i, m) {
        if (i == 0) st(ptr, pt, 0, base);
        int64_t c = 0;
        for (int64_t p = 0; p < width; p++) {
            const int64_t col = ld(eind, et, p * m + i) - ebase;
            c += col >= 0 && col < n;
        }
        st(ptr, pt, i + 1, c);
    }
}

// rocSPARSE's ell2csr_fill: the entries of ELL row i with a column in [0, n), in order.
extern "C" __global__ void ell2csr(int64_t m, int64_t n, int64_t width, const void* eind, int64_t et,
                                   const char* eval, int64_t es, int64_t ebase, const void* ptr, int64_t pt,
                                   void* ind, int64_t it, char* val, int64_t base) {
    GRID_LOOP(i, m) {
        int64_t k = ld(ptr, pt, i) - base;
        for (int64_t p = 0; p < width; p++) {
            const int64_t col = ld(eind, et, p * m + i) - ebase;
            if (col >= 0 && col < n) {
                st(ind, it, k, col + base);
                if (eval && val) mv(val, k, eval, p * m + i, es);
                k++;
            }
        }
    }
}

// The smallest block column above `after` of the entries of block row br (rows [r0, r1)), or INT64_MAX.
__device__ int64_t next_block(const void* ptr, int64_t pt, const void* ind, int64_t it, int64_t base, int64_t r0,
                              int64_t r1, int64_t bd, int64_t after) {
    int64_t best = INT64_MAX;
    for (int64_t r = r0; r < r1; r++) {
        const int64_t e = ld(ptr, pt, r + 1) - base;
        for (int64_t k = ld(ptr, pt, r) - base; k < e; k++) {
            const int64_t b = (ld(ind, it, k) - base) / bd;
            if (b > after && b < best) best = b;
        }
    }
    return best;
}

// rocSPARSE's csr2bsr_nnz: bptr[br + 1] = the distinct block columns of block row br; bptr[0] = bbase.
extern "C" __global__ void csr2bsr_count(int64_t m, int64_t mb, int64_t bd, const void* ptr, int64_t pt,
                                         const void* ind, int64_t it, int64_t base, void* bptr, int64_t bpt,
                                         int64_t bbase) {
    GRID_LOOP(br, mb) {
        if (br == 0) st(bptr, bpt, 0, bbase);
        const int64_t r0 = br * bd, r1 = min(m, r0 + bd);
        int64_t c = 0;
        for (int64_t b = next_block(ptr, pt, ind, it, base, r0, r1, bd, -1); b != INT64_MAX;
             b = next_block(ptr, pt, ind, it, base, r0, r1, bd, b))
            c++;
        st(bptr, bpt, br + 1, c);
    }
}

// rocSPARSE's csr2bsr: block row br's blocks by ascending block column, each zero but the entries it holds, laid
// out by rows (dircol 0) or columns.
extern "C" __global__ void csr2bsr(int64_t m, int64_t mb, int64_t bd, int64_t dircol, const void* ptr, int64_t pt,
                                   const void* ind, int64_t it, const char* val, int64_t es, int64_t base,
                                   const void* bptr, int64_t bpt, void* bind, int64_t bit, char* bval,
                                   int64_t bbase) {
    GRID_LOOP(br, mb) {
        const int64_t r0 = br * bd, r1 = min(m, r0 + bd);
        int64_t q = ld(bptr, bpt, br) - bbase;
        for (int64_t b = next_block(ptr, pt, ind, it, base, r0, r1, bd, -1); b != INT64_MAX;
             b = next_block(ptr, pt, ind, it, base, r0, r1, bd, b), q++) {
            st(bind, bit, q, b + bbase);
            if (!val || !bval) continue;
            for (int64_t x = 0; x < bd * bd; x++) zero(bval, q * bd * bd + x, es);
            for (int64_t r = r0; r < r1; r++) {
                const int64_t e = ld(ptr, pt, r + 1) - base;
                for (int64_t k = ld(ptr, pt, r) - base; k < e; k++) {
                    const int64_t c = ld(ind, it, k) - base;
                    if (c / bd != b) continue;
                    const int64_t rr = r - r0, cc = c % bd;
                    mv(bval, q * bd * bd + (dircol ? cc * bd + rr : rr * bd + cc), val, k, es);
                }
            }
        }
    }
}

// rocSPARSE's bsr2csr kernels: CSR row br * bd + r holds row r of each block of block row br, in order.
extern "C" __global__ void bsr2csr(int64_t mb, int64_t bd, int64_t dircol, const void* bptr, int64_t pt,
                                   const void* bind, int64_t it, const char* bval, int64_t es, int64_t bbase,
                                   void* ptr, void* ind, char* val, int64_t base) {
    GRID_LOOP(x, mb * bd) {
        const int64_t br = x / bd, r = x % bd;
        const int64_t s = ld(bptr, pt, br) - bbase, e = ld(bptr, pt, br + 1) - bbase;
        if (x == 0) st(ptr, pt, 0, base);
        st(ptr, pt, x + 1, bd * bd * s + bd * (e - s) * (r + 1) + base);
        const int64_t first = bd * bd * s + bd * (e - s) * r;
        for (int64_t i = s; i < e; i++) {
            const int64_t col = ld(bind, it, i) - bbase;
            for (int64_t c = 0; c < bd; c++) {
                const int64_t p = first + bd * (i - s) + c;
                st(ind, it, p, bd * col + c + base);
                if (bval && val) mv(val, p, bval, bd * bd * i + (dircol ? bd * c + r : bd * r + c), es);
            }
        }
    }
}

// Whether rocSPARSE's extraction keeps (i, j) of line i: below (before) or above the diagonal, the diagonal too
// unless unit.
__device__ __forceinline__ bool keep(bool before, bool unit, int64_t i, int64_t j) {
    return before ? (unit ? i > j : i >= j) : (unit ? i < j : i <= j);
}

// rocSPARSE's extract_count_kernel: tptr[i + 1] = the kept entries of line i; tptr[0] = tbase.
extern "C" __global__ void extract_count(int64_t lines, const void* ptr, int64_t pt, const void* ind, int64_t it,
                                         int64_t base, int64_t before, int64_t unit, void* tptr, int64_t tbase) {
    if (tid() == 0) st(tptr, pt, 0, tbase);
    GRID_LOOP(i, lines) {
        const int64_t e = ld(ptr, pt, i + 1) - base;
        int64_t c = 0;
        for (int64_t k = ld(ptr, pt, i) - base; k < e; k++) c += keep(before, unit, i, ld(ind, it, k) - base);
        st(tptr, pt, i + 1, c);
    }
}

// rocSPARSE's internal_extract_fill_kernel: the kept entries of line i, in order.
extern "C" __global__ void extract_fill(int64_t lines, const void* ptr, int64_t pt, const void* ind, int64_t it,
                                        const char* val, int64_t es, int64_t base, int64_t before, int64_t unit,
                                        const void* tptr, void* tind, char* tval, int64_t tbase) {
    GRID_LOOP(i, lines) {
        const int64_t e = ld(ptr, pt, i + 1) - base;
        int64_t t = ld(tptr, pt, i) - tbase;
        for (int64_t k = ld(ptr, pt, i) - base; k < e; k++) {
            const int64_t j = ld(ind, it, k) - base;
            if (keep(before, unit, i, j)) {
                st(tind, it, t, j + tbase);
                mv(tval, t, val, k, es);
                t++;
            }
        }
    }
}
