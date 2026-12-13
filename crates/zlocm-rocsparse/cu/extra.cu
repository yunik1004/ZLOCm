// Sparse products and sums by rows (product.rs): C = alpha * A * B + s1 * D1 + s2 * D2, A, B, D1 and D2 each
// optional, in CSR (block dimension 1) or BSR. Structure first (each row's distinct columns in increasing order,
// with no workspace beyond a cursor per entry of A), then values accumulated into C's sorted rows.
#include "gen.cuh"
#include <cuda_bf16.h>
#include <cuda_fp16.h>

#define SRC4(I, J) Src<I, J> a, Src<I, J> b, Src<I, J> d1, Src<I, J> d2

// Whether the rows row r gathers (B's rows at A's columns, D1's and D2's rows) each hold increasing columns.
template <class I, class J> __device__ bool rows_sorted(int64_t r, SRC4(I, J)) {
    auto inc = [](const Src<I, J>& s, int64_t row) {
        for (int64_t y = s.begin(row) + 1; y < s.end(row); y++)
            if (s.col(y) < s.col(y - 1)) return false;
        return true;
    };
    if (a.on())
        for (int64_t x = a.begin(r); x < a.end(r); x++)
            if (!inc(b, a.col(x))) return false;
    return (!d1.on() || inc(d1, r)) && (!d2.on() || inc(d2, r));
}

// Each row's distinct columns, in increasing order: counted into cnt when ci is null, else written to ci at C's
// offsets cp. Sorted rows merge, a cursor into B's row for each of A's entries kept in cur (one per entry of A);
// rows with unsorted columns take, column after column, the least one above the last.
#define SYM_P(I, J) int64_t m, SRC4(I, J), int64_t* cur, int64_t* cnt, const I* cp, J* ci, int64_t cbase
template <class I, class J> __device__ void prod_sym(SYM_P(I, J)) {
    const int64_t NONE = INT64_MAX;
    GRID_LOOP(r, m) {
        int64_t u = 0;
        int64_t out = ci ? (int64_t)cp[r] - cbase : 0;
        auto emit = [&](int64_t c) {
            if (ci) ci[out + u] = (J)(c + cbase);
            u++;
        };
        if (rows_sorted(r, a, b, d1, d2)) {
            int64_t x1 = d1.on() ? d1.begin(r) : 0, e1 = d1.on() ? d1.end(r) : 0;
            int64_t x2 = d2.on() ? d2.begin(r) : 0, e2 = d2.on() ? d2.end(r) : 0;
            if (a.on())
                for (int64_t x = a.begin(r); x < a.end(r); x++) cur[x] = b.begin(a.col(x));
            for (;;) {
                int64_t c = NONE;
                if (a.on())
                    for (int64_t x = a.begin(r); x < a.end(r); x++)
                        if (cur[x] < b.end(a.col(x))) c = min(c, b.col(cur[x]));
                if (x1 < e1) c = min(c, d1.col(x1));
                if (x2 < e2) c = min(c, d2.col(x2));
                if (c == NONE) break;
                emit(c);
                if (a.on())
                    for (int64_t x = a.begin(r); x < a.end(r); x++) {
                        int64_t k = a.col(x);
                        while (cur[x] < b.end(k) && b.col(cur[x]) == c) cur[x]++;
                    }
                while (x1 < e1 && d1.col(x1) == c) x1++;
                while (x2 < e2 && d2.col(x2) == c) x2++;
            }
        } else {
            int64_t last = -1;
            for (;;) {
                int64_t c = NONE;
                auto least = [&](const Src<I, J>& s, int64_t row) {
                    for (int64_t y = s.begin(row); y < s.end(row); y++) {
                        int64_t q = s.col(y);
                        if (q > last && q < c) c = q;
                    }
                };
                if (a.on())
                    for (int64_t x = a.begin(r); x < a.end(r); x++) least(b, a.col(x));
                if (d1.on()) least(d1, r);
                if (d2.on()) least(d2, r);
                if (c == NONE) break;
                emit(c);
                last = c;
            }
        }
        if (!ci) cnt[r] = u;
    }
}
INST_IJ(prod_sym, SYM_P, (m, a, b, d1, d2, cur, cnt, cp, ci, cbase))

// *dst = *last - base: a sum's count of entries, from its last row offset, left on the device.
extern "C" __global__ void count_out(const int32_t* last, int64_t base, int32_t* dst) {
    if (threadIdx.x == 0 && blockIdx.x == 0) *dst = (int32_t)(*last - base);
}

// The arithmetic of a stored value type: half and brain float values (and scalars) compute in float.
template <class S> struct Arith {
    using T = S;
    static __device__ __forceinline__ T up(S x) { return x; }
    static __device__ __forceinline__ S down(T x) { return x; }
};
template <> struct Arith<__half> {
    using T = float;
    static __device__ __forceinline__ float up(__half x) { return __half2float(x); }
    static __device__ __forceinline__ __half down(float x) { return __float2half(x); }
};
template <> struct Arith<__nv_bfloat16> {
    using T = float;
    static __device__ __forceinline__ float up(__nv_bfloat16 x) { return __bfloat162float(x); }
    static __device__ __forceinline__ __nv_bfloat16 down(float x) { return __float2bfloat16(x); }
};

// C's values over its structure: blocks of bd x bd (row-major in a block unless dircol), stored as S. Each sum
// into C rounds to S, as rocSPARSE's computation in S does.
#define NUM_P(S, I, J)                                                                                       \
    int64_t m, int64_t bd, int32_t dircol, SRC4(I, J), Scal<S> alpha, Scal<S> s1, Scal<S> s2, const I* cp, \
        const J* ci, int64_t cbase, S* c
template <class S, class I, class J> __device__ void prod_num(NUM_P(S, I, J)) {
    using A = Arith<S>;
    using T = typename A::T;
    const int64_t bb = bd * bd;
    auto at = [&](int64_t r, int64_t q) { return dircol ? q * bd + r : r * bd + q; };
    auto acc = [&](int64_t k, T v) { c[k] = A::down(A::up(c[k]) + v); };
    GRID_LOOP(r, m) {
        int64_t cs = (int64_t)cp[r] - cbase, ce = (int64_t)cp[r + 1] - cbase;
        for (int64_t x = cs * bb; x < ce * bb; x++) c[x] = A::down(zero<T>());
        if (a.on()) {
            T al = A::up(alpha.get());
            for (int64_t x = a.begin(r); x < a.end(r); x++) {
                int64_t k = a.col(x);
                const S* av = (const S*)a.v + x * bb;
                for (int64_t y = b.begin(k); y < b.end(k); y++) {
                    int64_t pos = find(ci, cs, ce, b.col(y), cbase);
                    if (pos < 0) continue;
                    const S* bv = (const S*)b.v + y * bb;
                    for (int64_t i = 0; i < bd; i++)
                        for (int64_t j = 0; j < bd; j++) {
                            T s = zero<T>();
                            for (int64_t t = 0; t < bd; t++) s += A::up(av[at(i, t)]) * A::up(bv[at(t, j)]);
                            acc(pos * bb + at(i, j), al * s);
                        }
                }
            }
        }
        if (d1.on()) {
            T sc = A::up(s1.get());
            for (int64_t x = d1.begin(r); x < d1.end(r); x++) {
                int64_t pos = find(ci, cs, ce, d1.col(x), cbase);
                if (pos < 0) continue;
                for (int64_t e = 0; e < bb; e++) acc(pos * bb + e, sc * A::up(((const S*)d1.v)[x * bb + e]));
            }
        }
        if (d2.on()) {
            T sc = A::up(s2.get());
            for (int64_t x = d2.begin(r); x < d2.end(r); x++) {
                int64_t pos = find(ci, cs, ce, d2.col(x), cbase);
                if (pos < 0) continue;
                for (int64_t e = 0; e < bb; e++) acc(pos * bb + e, sc * A::up(((const S*)d2.v)[x * bb + e]));
            }
        }
    }
}
INST_TIJ(prod_num, NUM_P, (m, bd, dircol, a, b, d1, d2, alpha, s1, s2, cp, ci, cbase, c))
// h: half, b: brain float (rocsparse_spgemm's f16 and bf16).
INST_TIJ_T(prod_num, h, __half, NUM_P, (m, bd, dircol, a, b, d1, d2, alpha, s1, s2, cp, ci, cbase, c))
INST_TIJ_T(prod_num, b, __nv_bfloat16, NUM_P, (m, bd, dircol, a, b, d1, d2, alpha, s1, s2, cp, ci, cbase, c))

// The sum's row offsets in C's 32-bit offsets cp: each row's merged count, then a scan with C's base, by one block
// of 1024 threads (the sums of the legacy API, which take no buffer).
#define GEAM_ROWPTR_P(I, J) int64_t m, SRC4(I, J), int32_t* cp, int64_t cbase
template <class I, class J> __device__ void geam_rowptr(GEAM_ROWPTR_P(I, J)) {
    for (int64_t r = threadIdx.x; r < m; r += blockDim.x) {
        int64_t x = d1.on() ? d1.begin(r) : 0, xe = d1.on() ? d1.end(r) : 0;
        int64_t y = d2.on() ? d2.begin(r) : 0, ye = d2.on() ? d2.end(r) : 0;
        int64_t u = 0, last = -1;
        while (x < xe || y < ye) {
            int64_t c = (y >= ye || (x < xe && d1.col(x) <= d2.col(y))) ? d1.col(x++) : d2.col(y++);
            if (u > 0 && c == last) continue;
            last = c;
            u++;
        }
        cp[r + 1] = (int32_t)u;
    }
    __syncthreads();
    __shared__ int32_t s[1024];
    __shared__ int32_t carry;
    if (threadIdx.x == 0) {
        carry = (int32_t)cbase;
        cp[0] = (int32_t)cbase;
    }
    __syncthreads();
    for (int64_t start = 0; start < m; start += 1024) {
        int64_t i = start + threadIdx.x;
        s[threadIdx.x] = i < m ? cp[i + 1] : 0;
        __syncthreads();
        for (int off = 1; off < 1024; off *= 2) {
            int32_t v = threadIdx.x >= off ? s[threadIdx.x - off] : 0;
            __syncthreads();
            s[threadIdx.x] += v;
            __syncthreads();
        }
        if (i < m) cp[i + 1] = s[threadIdx.x] + carry;
        __syncthreads();
        if (threadIdx.x == 0) carry += s[1023];
        __syncthreads();
    }
}
INST_IJ(geam_rowptr, GEAM_ROWPTR_P, (m, a, b, d1, d2, cp, cbase))
