// The epilogue of rocBLAS's half and bfloat16 GEMMs as Tensile's gfx950 kernels apply it (Tensile's
// KernelWriterAssembly.py: applyAlpha and the beta part of the global write), over the product's sums `acc`
// (single precision, computed by cuBLAS with alpha 1 and beta 0):
// - half compute (HHH, rocBLAS's hgemm and gemm_ex's f16 compute, not high-precision-accumulate): the sum converted
//   to half, then v_pk_mul_f16 by alpha, and with beta not 0, v_pk_mul_f16 C by beta and v_pk_add_f16;
// - single compute (HHS, HSS, BBS, BSS: high-precision-accumulate): v_mul_f32 by alpha, then with beta not 0
//   v_fma_mix_f32 / v_fma_f32 of beta and C (converted to single) added to it, one rounding, and the result
//   converted to D's type (round to nearest).
// C is not read when beta is 0 (Tensile's beta-zero kernels).

#include "blas.cuh"

// Tensile's epilogue of element (r, col) from its single-precision sum `acc` (scalars of the compute type: f32
// for high-precision-accumulate, else half).
struct Scalars {
    float al, be;
    h hal, hbe;
};

__device__ inline Scalars scalars(int hpa, const Sc& alpha, const Sc& beta, int64_t bi) {
    Scalars k{0.f, 0.f, __float2half(0.f), __float2half(0.f)};
    if (hpa) {
        k.al = scalar<float>(alpha, bi);
        k.be = scalar<float>(beta, bi);
    } else {
        k.hal = scalar<h>(alpha, bi);
        k.hbe = scalar<h>(beta, bi);
    }
    return k;
}

__device__ inline void finish(int hpa, const Scalars& k, float acc, const char* cb, const Op& C, char* db, const Op& D,
                              int64_t r, int64_t col) {
    if (hpa) {
        float x = __fmul_rn(k.al, acc);
        if (k.be != 0.f) x = __fmaf_rn(k.be, ld<float>(cb, C.type, r + col * C.ld), x);
        st<float>(db, D.type, r + col * D.ld, x);
    } else {
        h x = __hmul_rn(k.hal, __float2half_rn(acc));
        if (!__heq(k.hbe, __float2half(0.f)))
            x = __hadd_rn(x, __hmul_rn(k.hbe, reinterpret_cast<const h*>(cb)[r + col * C.ld]));
        reinterpret_cast<h*>(db)[r + col * D.ld] = x;
    }
}

extern "C" __global__ void zl_gemm_epilogue(int hpa, int64_t m, int64_t n, Sc alpha, Sc beta, Op acc, Op C, Op D,
                                            int64_t batch) {
    BATCH_LOOP(bi, batch) {
        const float* a = reinterpret_cast<const float*>(base(acc, bi));
        const char* cb = base(C, bi);
        char* db = base(D, bi);
        Scalars k = scalars(hpa, alpha, beta, bi);
        GRID_LOOP(i, m * n) {
            int64_t r = i % m, col = i / m;
            finish(hpa, k, a[r + col * acc.ld], cb, C, db, D, r, col);
        }
    }
}

// The whole product with no memory beyond its operands, for when the handle cannot lend the sums': a copy of
// zlocm-blas's tensor-core kernel (crates/zlocm-blas/kernels/gemm.cu, gemm_mma_h / gemm_mma_bf): 128 x 128 tiles of
// 8 warps (2 x 4, each 64 x 32), K slices of 32 in shared memory, mma.sync.m16n8k16 accumulating in single
// precision, and the epilogue above applied in registers. A and B are half or bfloat16 (`BF`), op 0 none, else
// transposed (real types: conjugation is the transpose).
constexpr int MT = 128, NT = 128, KT = 32, KP = KT + 8;

template <bool BF> __device__ inline void mma(float* c, const uint32_t* a, const uint32_t* b) {
    if (BF)
        asm volatile("mma.sync.aligned.m16n8k16.row.col.f32.bf16.bf16.f32 {%0,%1,%2,%3}, {%4,%5,%6,%7}, {%8,%9}, "
                     "{%0,%1,%2,%3};"
                     : "+f"(c[0]), "+f"(c[1]), "+f"(c[2]), "+f"(c[3])
                     : "r"(a[0]), "r"(a[1]), "r"(a[2]), "r"(a[3]), "r"(b[0]), "r"(b[1]));
    else
        asm volatile("mma.sync.aligned.m16n8k16.row.col.f32.f16.f16.f32 {%0,%1,%2,%3}, {%4,%5,%6,%7}, {%8,%9}, "
                     "{%0,%1,%2,%3};"
                     : "+f"(c[0]), "+f"(c[1]), "+f"(c[2]), "+f"(c[3])
                     : "r"(a[0]), "r"(a[1]), "r"(a[2]), "r"(a[3]), "r"(b[0]), "r"(b[1]));
}

// Eight 16-bit elements along the dimension contiguous in memory (k when `kcont`, else rows), zero outside.
__device__ inline uint4 chunk(const uint16_t* p, int64_t ld, int64_t rows, int64_t k, int64_t r, int64_t kk,
                              bool kcont) {
    bool whole = kcont ? (r < rows && kk + 8 <= k) : (r + 8 <= rows && kk < k);
    const uint16_t* e = p + (kcont ? kk + r * ld : r + kk * ld);
    if (whole && ((uintptr_t)e & 15) == 0) return *(const uint4*)e;
    uint4 v;
    uint16_t* out = (uint16_t*)&v;
    for (int x = 0; x < 8; ++x) {
        int64_t rr = kcont ? r : r + x, kq = kcont ? kk + x : kk;
        out[x] = (rr < rows && kq < k) ? p[kcont ? kq + rr * ld : rr + kq * ld] : 0;
    }
    return v;
}

struct Chunks {
    uint4 a[2], b[2];
};

__device__ inline void fetch(const uint16_t* pa, const uint16_t* pb, const Op& A, const Op& B, int ka, int kb,
                             int64_t m, int64_t n, int64_t k, int64_t row0, int64_t col0, int64_t k0, Chunks& c) {
    for (int s = 0; s < 2; ++s) {
        int x = threadIdx.x + 256 * s;
        c.a[s] = chunk(pa, A.ld, m, k, row0 + (ka ? x / 4 : (x % 16) * 8), k0 + (ka ? (x % 4) * 8 : x / 16), ka);
        c.b[s] = chunk(pb, B.ld, n, k, col0 + (kb ? x / 4 : (x % 16) * 8), k0 + (kb ? (x % 4) * 8 : x / 16), kb);
    }
}

__device__ inline void put(int ka, int kb, uint16_t (*sa)[KP], uint16_t (*sb)[KP], const Chunks& c) {
    for (int s = 0; s < 2; ++s) {
        int x = threadIdx.x + 256 * s;
        if (ka) {
            *(uint4*)&sa[x / 4][(x % 4) * 8] = c.a[s];
        } else {
            const uint16_t* e = (const uint16_t*)&c.a[s];
            for (int y = 0; y < 8; ++y) sa[(x % 16) * 8 + y][x / 16] = e[y];
        }
        if (kb) {
            *(uint4*)&sb[x / 4][(x % 4) * 8] = c.b[s];
        } else {
            const uint16_t* e = (const uint16_t*)&c.b[s];
            for (int y = 0; y < 8; ++y) sb[(x % 16) * 8 + y][x / 16] = e[y];
        }
    }
}

template <bool BF>
__device__ void tile(int hpa, int opa, int opb, int64_t m, int64_t n, int64_t k, const Sc& alpha, const Sc& beta,
                     const Op& A, const Op& B, const Op& C, const Op& D, int64_t bi, int64_t tm, int64_t tn) {
    __shared__ __align__(16) uint16_t sa[2][MT][KP];
    __shared__ __align__(16) uint16_t sb[2][NT][KP];
    const uint16_t* pa = (const uint16_t*)base(A, bi);
    const uint16_t* pb = (const uint16_t*)base(B, bi);
    int ka = opa != 0, kb = opb == 0;
    int warp = threadIdx.x / 32, lane = threadIdx.x % 32, g = lane / 4, t = lane % 4;
    int wm = (warp / 4) * 64, wn = (warp % 4) * 32;
    int64_t row0 = tm * MT, col0 = tn * NT;
    float acc[4][4][4] = {};
    Chunks ch;
    fetch(pa, pb, A, B, ka, kb, m, n, k, row0, col0, 0, ch);
    put(ka, kb, sa[0], sb[0], ch);
    __syncthreads();
    int buf = 0;
    for (int64_t k0 = 0; k0 < k; k0 += KT) {
        bool more = k0 + KT < k;
        if (more) fetch(pa, pb, A, B, ka, kb, m, n, k, row0, col0, k0 + KT, ch);
        for (int ks = 0; ks < KT; ks += 16) {
            uint32_t af[4][4], bfr[4][2];
            for (int u = 0; u < 4; ++u) {
                int r = wm + 16 * u + g;
                af[u][0] = *(const uint32_t*)&sa[buf][r][ks + 2 * t];
                af[u][1] = *(const uint32_t*)&sa[buf][r + 8][ks + 2 * t];
                af[u][2] = *(const uint32_t*)&sa[buf][r][ks + 2 * t + 8];
                af[u][3] = *(const uint32_t*)&sa[buf][r + 8][ks + 2 * t + 8];
            }
            for (int v = 0; v < 4; ++v) {
                int c = wn + 8 * v + g;
                bfr[v][0] = *(const uint32_t*)&sb[buf][c][ks + 2 * t];
                bfr[v][1] = *(const uint32_t*)&sb[buf][c][ks + 2 * t + 8];
            }
            for (int u = 0; u < 4; ++u)
                for (int v = 0; v < 4; ++v) mma<BF>(acc[u][v], af[u], bfr[v]);
        }
        if (more) {
            put(ka, kb, sa[buf ^ 1], sb[buf ^ 1], ch);
            __syncthreads();
            buf ^= 1;
        }
    }
    // Every thread is done with the shared slices before the next tile overwrites them.
    __syncthreads();
    Scalars sc = scalars(hpa, alpha, beta, bi);
    const char* cb = base(C, bi);
    char* db = base(D, bi);
    for (int u = 0; u < 4; ++u)
        for (int v = 0; v < 4; ++v)
            for (int e = 0; e < 4; ++e) {
                int64_t i = row0 + wm + 16 * u + g + 8 * (e / 2), j = col0 + wn + 8 * v + 2 * t + e % 2;
                if (i < m && j < n) finish(hpa, sc, acc[u][v][e], cb, C, db, D, i, j);
            }
}

// Grid (tiles of N, tiles of M, batches).
#define TENSILE_GEMM(NAME, BF)                                                                                      \
    extern "C" __global__ void __launch_bounds__(256, 1)                                                            \
        NAME(int hpa, int opa, int opb, int64_t m, int64_t n, int64_t k, Sc alpha, Sc beta, Op A, Op B, Op C, Op D, \
             int64_t batch) {                                                                                       \
        BATCH_LOOP(bi, batch) {                                                                                     \
            for (int64_t tm = blockIdx.y; tm * MT < m; tm += gridDim.y)                                             \
                tile<BF>(hpa, opa, opb, m, n, k, alpha, beta, A, B, C, D, bi, tm, blockIdx.x);                      \
        }                                                                                                           \
    }
TENSILE_GEMM(zl_gemm_tensile_h, false)
TENSILE_GEMM(zl_gemm_tensile_bf, true)

// out[i] = base + i * stride (bytes): the array of pointers to the batches of a strided workspace.
extern "C" __global__ void zl_pointer_array(uint64_t base_, int64_t stride, uint64_t* out, int64_t n) {
    GRID_LOOP(i, n) out[i] = base_ + i * stride;
}

// rocBLAS's half GEMMs with a half compute type (hgemm, gemm_ex's f16 compute) as Tensile's gfx950 kernels for them
// compute: every gfx950 solution of rocBLAS 7.2.4's HH (not high-precision-accumulate) libraries is an `HB` kernel,
// on the vector unit (no MFMA), whose sums are half: each element's products added in k order with v_pk_fma_f16 (a
// fused multiply-add rounded to half). Then the epilogue above (`finish` with hpa 0): v_pk_mul_f16 by alpha, and with
// beta not 0, C times beta added (v_pk_mul_f16, v_pk_add_f16). Tiles of 64 x 64, a thread's 4 x 4 elements, k slices
// of 16 in shared memory. A Tensile solution's StaggerU starts a workgroup's k loop at a rotated slice and its
// global split-U sums parts of k apart: those orders are the selected solution's, which only ROCm's library knows
// (`ZLOCM_TENSILE=1` runs it); here k runs from 0 up.
constexpr int HT = 64, HK = 16;

extern "C" __global__ void __launch_bounds__(256) zl_gemm_hb(int opa, int opb, int64_t m, int64_t n, int64_t k,
                                                             Sc alpha, Sc beta, Op A, Op B, Op C, Op D,
                                                             int64_t batch) {
    __shared__ h sa[HK][HT + 1];
    __shared__ h sb[HK][HT + 1];
    int tx = threadIdx.x % 16, ty = threadIdx.x / 16;
    BATCH_LOOP(bi, batch) {
        const h* pa = reinterpret_cast<const h*>(base(A, bi));
        const h* pb = reinterpret_cast<const h*>(base(B, bi));
        for (int64_t tm = blockIdx.y; tm * HT < m; tm += gridDim.y) {
            int64_t row0 = tm * HT, col0 = (int64_t)blockIdx.x * HT;
            h acc[4][4];
            for (int u = 0; u < 4; ++u)
                for (int v = 0; v < 4; ++v) acc[u][v] = __float2half(0.f);
            for (int64_t k0 = 0; k0 < k; k0 += HK) {
                // 64 x 16 of A and 16 x 64 of B: 4 elements of each per thread.
                for (int x = threadIdx.x; x < HT * HK; x += 256) {
                    int r = x % HT, p = x / HT;
                    int64_t gr = row0 + r, gp = k0 + p, gc = col0 + r;
                    h va = __float2half(0.f), vb = __float2half(0.f);
                    if (gr < m && gp < k) va = opa ? pa[gp + gr * A.ld] : pa[gr + gp * A.ld];
                    if (gc < n && gp < k) vb = opb ? pb[gc + gp * B.ld] : pb[gp + gc * B.ld];
                    sa[p][r] = va;
                    sb[p][r] = vb;
                }
                __syncthreads();
                int kk = k - k0 < HK ? (int)(k - k0) : HK;
                for (int p = 0; p < kk; ++p) {
                    h a[4], b[4];
                    for (int u = 0; u < 4; ++u) a[u] = sa[p][ty + 16 * u];
                    for (int v = 0; v < 4; ++v) b[v] = sb[p][tx + 16 * v];
                    for (int u = 0; u < 4; ++u)
                        for (int v = 0; v < 4; ++v) acc[u][v] = __hfma(a[u], b[v], acc[u][v]);
                }
                __syncthreads();
            }
            Scalars sc = scalars(0, alpha, beta, bi);
            const char* cb = base(C, bi);
            char* db = base(D, bi);
            for (int u = 0; u < 4; ++u)
                for (int v = 0; v < 4; ++v) {
                    int64_t i = row0 + ty + 16 * u, j = col0 + tx + 16 * v;
                    if (i < m && j < n) {
                        h x = __hmul_rn(sc.hal, acc[u][v]);
                        if (!__heq(sc.hbe, __float2half(0.f)))
                            x = __hadd_rn(x, __hmul_rn(sc.hbe, reinterpret_cast<const h*>(cb)[i + j * C.ld]));
                        reinterpret_cast<h*>(db)[i + j * D.ld] = x;
                    }
                }
        }
    }
}
