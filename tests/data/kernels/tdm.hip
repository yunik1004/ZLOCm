// arch: gfx1250
// The tensor data mover's descriptor iteration and atomic barrier (CDNA 5 ISA 10.11.3), by inline assembly: one
// wave loads a 4 x 2 tile of a's u32s (rows 16 apart) three times, each time 4 elements further on in a and 8
// further on in LDS, then arrives once at an LDS barrier (pending count 5, init count 5). out[0 .. 32) is LDS
// words 0-31, out[32 .. 34) the barrier's two words. tests/integration/hip_memory.rs checks it.
#include <hip/hip_runtime.h>

typedef unsigned u4 __attribute__((ext_vector_type(4)));
typedef unsigned u8v __attribute__((ext_vector_type(8)));

extern "C" __global__ void tdm_iterate(unsigned* out, const unsigned* a, const unsigned* b, int n) {
    __shared__ unsigned lds[64];
    for (int k = threadIdx.x; k < 64; k += 32) lds[k] = 0xDEAD;
    if (threadIdx.x == 0) {
        lds[40] = 5;
        lds[41] = 5;
    }
    __syncthreads();
    unsigned long long g = (unsigned long long)a;
    unsigned base = (unsigned)(size_t)lds;
    u4 g0 = {1u, base, (unsigned)g, (unsigned)(g >> 32)};
    // 4-byte elements, atomic barrier and iteration on; barrier at byte base + 160; tensor 4 x 100; tile 4 x 2;
    // dim 1 stride 16.
    unsigned bar = (base + 160) >> 3;
    u8v g1 = {2u << 16 | 1u << 18 | 1u << 19, bar | 4u << 16, 100u << 16, 4u << 16, 2u, 16u, 0u, 0u};
    // tensor dim 2 1; LDS increment 8, global increment 4 (elements); iterate count 2 (three times).
    u4 g2 = {1u, 8u, 4u, 2u << 16};
    u4 g3 = {0u, 0u, 0u, 0u};
    asm volatile("tensor_load_to_lds %0, %1, %2, %3\n s_wait_tensorcnt 0" ::"s"(g0), "s"(g1), "s"(g2), "s"(g3)
                 : "memory");
    __syncthreads();
    for (int k = threadIdx.x; k < 34; k += 32) out[k] = k < 32 ? lds[k] : lds[40 + k - 32];
}
