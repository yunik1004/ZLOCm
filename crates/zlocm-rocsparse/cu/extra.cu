// Sparse products and sums by rows (product.rs): C = alpha * A * B + s1 * D1 + s2 * D2, A, B, D1 and D2 each
// optional, in CSR (block dimension 1) or BSR. Structure first (each row's columns gathered, sorted and made
// unique in a workspace), then values accumulated into C's sorted rows.
#include "gen.cuh"
#include <cuda_bf16.h>
#include <cuda_fp16.h>

#define SRC4(I, J) Src<I, J> a, Src<I, J> b, Src<I, J> d1, Src<I, J> d2

// bound[r]: how many column entries row r gathers (with repeats).
#define BOUND_P(I, J) int64_t m, SRC4(I, J), int64_t* bound
template <class I, class J> __device__ void prod_bound(BOUND_P(I, J)) {
    GRID_LOOP(r, m) {
        int64_t s = 0;
        if (a.on())
            for (int64_t x = a.begin(r); x < a.end(r); x++) {
                int64_t k = a.col(x);
                s += b.end(k) - b.begin(k);
            }
        if (d1.on()) s += d1.end(r) - d1.begin(r);
        if (d2.on()) s += d2.end(r) - d2.begin(r);
        bound[r] = s;
    }
}
INST_IJ(prod_bound, BOUND_P, (m, a, b, d1, d2, bound))

// Each row's distinct columns: counted into cnt when ci is null, else written to ci at C's offsets cp.
#define SYM_P(I, J) \
    int64_t m, SRC4(I, J), const int64_t* woff, int64_t* w, int64_t* cnt, const I* cp, J* ci, int64_t cbase
template <class I, class J> __device__ void prod_sym(SYM_P(I, J)) {
    GRID_LOOP(r, m) {
        int64_t* seg = w + woff[r];
        int64_t n = 0;
        if (a.on())
            for (int64_t x = a.begin(r); x < a.end(r); x++) {
                int64_t k = a.col(x);
                for (int64_t y = b.begin(k); y < b.end(k); y++) seg[n++] = b.col(y);
            }
        if (d1.on())
            for (int64_t x = d1.begin(r); x < d1.end(r); x++) seg[n++] = d1.col(x);
        if (d2.on())
            for (int64_t x = d2.begin(r); x < d2.end(r); x++) seg[n++] = d2.col(x);
        heap_sort(seg, n);
        int64_t u = 0;
        int64_t out = ci ? (int64_t)cp[r] - cbase : 0;
        for (int64_t x = 0; x < n; x++) {
            if (x > 0 && seg[x] == seg[x - 1]) continue;
            if (ci) ci[out + u] = (J)(seg[x] + cbase);
            u++;
        }
        if (!ci) cnt[r] = u;
    }
}
INST_IJ(prod_sym, SYM_P, (m, a, b, d1, d2, woff, w, cnt, cp, ci, cbase))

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
