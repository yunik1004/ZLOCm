// Kernels of the generic API (generic.rs): a sparse matrix of any format is expanded into the coordinates of each
// of its stored values (its "slots", numbered as its values array), and products, conversions and scatters work on
// those coordinates. Values of any data type are read into, and computed in, double precision complex numbers.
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

// A sparse matrix as its descriptor describes it (generic.rs's View).
struct View {
    int32_t fmt, rtype, ctype, vtype;
    int64_t rows, cols, nnz;
    const void *row, *col, *ind, *val;
    int64_t base, bd, dircol, ell_w, ell_cols, slice;
};

// The coordinates of each slot of `v` (row -1 for padding); `row` holds -1 everywhere beforehand.
extern "C" __global__ void expand(View v, int64_t* row, int64_t* col) {
    const int64_t b = v.base;
    switch (v.fmt) {
    case 0: // COO
        GRID_LOOP(k, v.nnz) {
            row[k] = ldi(v.row, v.rtype, k) - b;
            col[k] = ldi(v.col, v.ctype, k) - b;
        }
        break;
    case 1: // COO AoS
        GRID_LOOP(k, v.nnz) {
            row[k] = ldi(v.ind, v.rtype, 2 * k) - b;
            col[k] = ldi(v.ind, v.rtype, 2 * k + 1) - b;
        }
        break;
    case 2: // CSR
        GRID_LOOP(r, v.rows) {
            for (int64_t k = ldi(v.row, v.rtype, r) - b; k < ldi(v.row, v.rtype, r + 1) - b; k++) {
                row[k] = r;
                col[k] = ldi(v.col, v.ctype, k) - b;
            }
        }
        break;
    case 3: // CSC
        GRID_LOOP(c, v.cols) {
            for (int64_t k = ldi(v.col, v.ctype, c) - b; k < ldi(v.col, v.ctype, c + 1) - b; k++) {
                row[k] = ldi(v.row, v.rtype, k) - b;
                col[k] = c;
            }
        }
        break;
    case 4: // ELL, column major
        GRID_LOOP(k, v.rows * v.ell_w) {
            int64_t c = ldi(v.col, v.ctype, k) - b;
            if (c >= 0 && c < v.cols) {
                row[k] = k % v.rows;
                col[k] = c;
            }
        }
        break;
    case 5: { // blocked ELL: values row major, rows x ell_cols
        const int64_t bd = v.bd, w = v.ell_cols / bd;
        GRID_LOOP(k, v.rows * v.ell_cols) {
            const int64_t r = k / v.ell_cols, q = k % v.ell_cols;
            const int64_t bc = ldi(v.col, v.ctype, (r / bd) * w + q / bd) - b;
            if (bc >= 0) {
                row[k] = r;
                col[k] = bc * bd + q % bd;
            }
        }
        break;
    }
    case 6: { // BSR
        const int64_t bd = v.bd;
        GRID_LOOP(br, v.rows) {
            for (int64_t k = ldi(v.row, v.rtype, br) - b; k < ldi(v.row, v.rtype, br + 1) - b; k++) {
                const int64_t bc = ldi(v.col, v.ctype, k) - b;
                for (int64_t e = 0; e < bd * bd; e++) {
                    const int64_t ri = v.dircol ? e % bd : e / bd, ci = v.dircol ? e / bd : e % bd;
                    row[k * bd * bd + e] = br * bd + ri;
                    col[k * bd * bd + e] = bc * bd + ci;
                }
            }
        }
        break;
    }
    case 7: { // sliced ELL
        const int64_t S = v.slice;
        GRID_LOOP(i, v.rows) {
            const int64_t s = i / S, r = i % S;
            const int64_t beg = ldi(v.row, v.rtype, s) - b, end = ldi(v.row, v.rtype, s + 1) - b;
            for (int64_t j = 0; j < (end - beg) / S; j++) {
                const int64_t k = beg + j * S + r;
                const int64_t c = ldi(v.col, v.ctype, k) - b;
                if (c >= 0 && c < v.cols) {
                    row[k] = i;
                    col[k] = c;
                }
            }
        }
        break;
    }
    }
}

__device__ __forceinline__ void add_at(cd* p, cd v) {
    atomicAdd(&p->x, v.x);
    atomicAdd(&p->y, v.y);
}

// The index of element (r, c) of a dense matrix with leading dimension ld (column major unless row).
__device__ __forceinline__ int64_t at(int64_t r, int64_t c, int64_t ld, int64_t row_major) {
    return row_major ? r * ld + c : c * ld + r;
}

// tmp[i] += op(A)[i, j] x[j] over the slots (both triangles of a symmetric A).
extern "C" __global__ void spmv_acc(int64_t n, const int64_t* row, const int64_t* col, const void* val, int64_t vt,
                                    int64_t trans, int64_t conjA, int64_t sym, const void* x, int64_t xt, cd* tmp) {
    GRID_LOOP(s, n) {
        int64_t i = row[s], j = col[s];
        if (i < 0) continue;
        cd a = ldv(val, (int)vt, s);
        if (conjA) a = conj(a);
        if (trans) {
            int64_t t = i;
            i = j;
            j = t;
        }
        add_at(&tmp[i], a * ldv(x, (int)xt, j));
        if (sym && i != j) add_at(&tmp[j], a * ldv(x, (int)xt, i));
    }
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

// tmp[i, jj] += op(A)[i, j] op(B)[j, jj] for each slot and each of the nc columns of C (tmp row major).
extern "C" __global__ void spmm_acc(int64_t n, int64_t nc, const int64_t* row, const int64_t* col, const void* val,
                                    int64_t vt, int64_t transA, int64_t conjA, const void* B, int64_t bt, int64_t ldb,
                                    int64_t rowB, int64_t transB, int64_t conjB, cd* tmp) {
    GRID_LOOP(t, n * nc) {
        const int64_t s = t / nc, jj = t % nc;
        int64_t i = row[s], j = col[s];
        if (i < 0) continue;
        cd a = ldv(val, (int)vt, s);
        if (conjA) a = conj(a);
        if (transA) {
            int64_t x = i;
            i = j;
            j = x;
        }
        cd b = ldv(B, (int)bt, transB ? at(jj, j, ldb, rowB) : at(j, jj, ldb, rowB));
        if (conjB) b = conj(b);
        add_at(&tmp[i * nc + jj], a * b);
    }
}

// C[s] = alpha sum_k op(A)[i, k] op(B)[k, j] + beta C[s] over the slots (i, j) of C.
extern "C" __global__ void sddmm(int64_t n, const int64_t* row, const int64_t* col, void* val, int64_t vt, int64_t K,
                                 const void* A, int64_t at_, int64_t lda, int64_t rowA, int64_t transA, const void* B,
                                 int64_t bt, int64_t ldb, int64_t rowB, int64_t transB, Sc alpha, Sc beta) {
    const cd al = alpha.get(), be = beta.get();
    GRID_LOOP(s, n) {
        const int64_t i = row[s], j = col[s];
        if (i < 0) continue;
        cd sum = {0, 0};
        for (int64_t k = 0; k < K; k++) {
            const cd a = ldv(A, (int)at_, transA ? at(k, i, lda, rowA) : at(i, k, lda, rowA));
            const cd b = ldv(B, (int)bt, transB ? at(j, k, ldb, rowB) : at(k, j, ldb, rowB));
            sum += a * b;
        }
        cd v = al * sum;
        if (be.x != 0 || be.y != 0) v += be * ldv(val, (int)vt, s);
        stv(val, (int)vt, s, v);
    }
}

// D[i, j] = A's value for each slot (i, j) (D zero beforehand).
extern "C" __global__ void scatter(int64_t n, const int64_t* row, const int64_t* col, const void* val, int64_t vt,
                                   void* D, int64_t dt, int64_t ld, int64_t row_major) {
    GRID_LOOP(s, n) {
        if (row[s] < 0) continue;
        stv(D, (int)dt, at(row[s], col[s], ld, row_major), ldv(val, (int)vt, s));
    }
}

__device__ __forceinline__ bool nonzero(cd v) { return v.x != 0 || v.y != 0; }

// cnt[l] = the nonzeros of line l of the m x n dense D (lines: rows unless by_col).
extern "C" __global__ void dense_count(int64_t m, int64_t n, const void* D, int64_t dt, int64_t ld, int64_t row_major,
                                       int64_t by_col, int64_t* cnt) {
    const int64_t lines = by_col ? n : m, len = by_col ? m : n;
    GRID_LOOP(l, lines) {
        int64_t c = 0;
        for (int64_t q = 0; q < len; q++) {
            const int64_t k = by_col ? at(q, l, ld, row_major) : at(l, q, ld, row_major);
            c += nonzero(ldv(D, (int)dt, k));
        }
        cnt[l] = c;
    }
}

// Writes the nonzeros of each line l of D at off[l]..: their minor index (and major index, when maj is given) plus
// base, and value.
extern "C" __global__ void dense_fill(int64_t m, int64_t n, const void* D, int64_t dt, int64_t ld, int64_t row_major,
                                      int64_t by_col, const int64_t* off, void* maj, int64_t majt, void* mnr,
                                      int64_t mnrt, void* val, int64_t vt, int64_t base) {
    const int64_t lines = by_col ? n : m, len = by_col ? m : n;
    GRID_LOOP(l, lines) {
        int64_t p = off[l];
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

// cnt[br] = the nonzero bd x bd blocks of block row br of D.
extern "C" __global__ void dense_bell_count(int64_t m, int64_t n, int64_t bd, const void* D, int64_t dt, int64_t ld,
                                            int64_t row_major, int64_t* cnt) {
    const int64_t mb = (m + bd - 1) / bd, nb = (n + bd - 1) / bd;
    GRID_LOOP(br, mb) {
        int64_t c = 0;
        for (int64_t bc = 0; bc < nb; bc++) {
            bool any = false;
            for (int64_t r = br * bd; r < min(m, (br + 1) * bd) && !any; r++)
                for (int64_t q = bc * bd; q < min(n, (bc + 1) * bd) && !any; q++)
                    any = nonzero(ldv(D, (int)dt, at(r, q, ld, row_major)));
            c += any;
        }
        cnt[br] = c;
    }
}

// Blocked ELL of D with ell_cols columns: block column indices (padding -1) and values (padding 0, set beforehand).
extern "C" __global__ void dense_bell_fill(int64_t m, int64_t n, int64_t bd, const void* D, int64_t dt, int64_t ld,
                                           int64_t row_major, int64_t ell_cols, void* ind, int64_t it, void* val,
                                           int64_t vt, int64_t base) {
    const int64_t mb = (m + bd - 1) / bd, nb = (n + bd - 1) / bd, w = ell_cols / bd;
    GRID_LOOP(br, mb) {
        int64_t e = 0;
        for (int64_t bc = 0; bc < nb && e < w; bc++) {
            bool any = false;
            for (int64_t r = br * bd; r < min(m, (br + 1) * bd) && !any; r++)
                for (int64_t q = bc * bd; q < min(n, (bc + 1) * bd) && !any; q++)
                    any = nonzero(ldv(D, (int)dt, at(r, q, ld, row_major)));
            if (!any) continue;
            sti(ind, (int)it, br * w + e, bc + base);
            for (int64_t r = br * bd; r < min(m, (br + 1) * bd); r++)
                for (int64_t q = bc * bd; q < min(n, (bc + 1) * bd); q++)
                    stv(val, (int)vt, r * ell_cols + e * bd + (q - bc * bd), ldv(D, (int)dt, at(r, q, ld, row_major)));
            e++;
        }
        for (; e < w; e++) sti(ind, (int)it, br * w + e, -1);
    }
}

// dst[i] = src[perm[i]] for elements of es bytes (zero where perm[i] < 0).
extern "C" __global__ void gather(int64_t n, const char* src, const int64_t* perm, char* dst, int64_t es) {
    GRID_LOOP(i, n) {
        const int64_t p = perm[i];
        for (int64_t b = 0; b < es; b++) dst[i * es + b] = p < 0 ? 0 : src[p * es + b];
    }
}
