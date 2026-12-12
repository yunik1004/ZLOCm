// Matrix instructions and kernels beyond matrix.hip: gfx950's MFMAs with ABID but no broadcast (CBSZ 0) and f64
// MFMAs negating by BLGP; gfx1250's GFX12 WMMAs of 4-bit integers, GFX12's sparse WMMAs, sparse WMMAs with
// INDEX_KEY 1, the f8f6f4 WMMA with a reserved B format, block-scaled WMMAs, integer WMMAs with CLAMP, sparse ones
// negating half of A and WMMAs with a null A; and kernels with a dynamic stack (recursion, a
// variable-size array) on both. Every kernel is (unsigned* out, const unsigned* a, const unsigned* b, int n), run as
// one wave unless noted. tests/integration/hip_matrix2.rs checks them against the CPU.
#include <hip/hip_runtime.h>

#define KERNEL extern "C" __global__ void
#define ARGS unsigned* out, const unsigned* a, const unsigned* b, int n

#if defined(__gfx950__)
typedef float f4 __attribute__((ext_vector_type(4)));
typedef float f16v __attribute__((ext_vector_type(16)));
typedef int i4 __attribute__((ext_vector_type(4)));
typedef int i16v __attribute__((ext_vector_type(16)));
typedef double d4 __attribute__((ext_vector_type(4)));
typedef _Float16 h4 __attribute__((ext_vector_type(4)));
typedef _Float16 h8 __attribute__((ext_vector_type(8)));

// One MFMA: lane l's A registers are a[l * |A| ...], its C registers follow all of A (a[64 * |A| + l * |C| ...]),
// its B registers are b[l * |B| ...]; its D registers go to out[l * |C| ...] (|X| in dwords).
#define MFMA(name, AT, BT, CT, builtin, ...)                                              \
    KERNEL name(ARGS) {                                                                   \
        int l = threadIdx.x;                                                              \
        AT x;                                                                             \
        BT y;                                                                             \
        CT c;                                                                             \
        __builtin_memcpy(&x, a + l * (sizeof(AT) / 4), sizeof(AT));                       \
        __builtin_memcpy(&c, a + 64 * (sizeof(AT) / 4) + l * (sizeof(CT) / 4), sizeof(CT)); \
        __builtin_memcpy(&y, b + l * (sizeof(BT) / 4), sizeof(BT));                       \
        CT d = builtin(x, y, c, __VA_ARGS__);                                             \
        __builtin_memcpy(out + l * (sizeof(CT) / 4), &d, sizeof(CT));                     \
    }

// ABID without CBSZ: no broadcast.
MFMA(mfma_f32_16x16x16_f16_abid8, h4, h4, f4, __builtin_amdgcn_mfma_f32_16x16x16f16, 0, 8, 0)
MFMA(mfma_f32_16x16x32_f16_abid3, h8, h8, f4, __builtin_amdgcn_mfma_f32_16x16x32_f16, 0, 3, 0)
MFMA(mfma_f32_4x4x1_16b_f32_abid15, float, float, f4, __builtin_amdgcn_mfma_f32_4x4x1f32, 0, 15, 0)
MFMA(mfma_f32_16x16x1_4b_f32_abid2, float, float, f16v, __builtin_amdgcn_mfma_f32_16x16x1f32, 0, 2, 0)
MFMA(mfma_i32_16x16x64_i8_abid8, i4, i4, i4, __builtin_amdgcn_mfma_i32_16x16x64_i8, 0, 8, 0)
MFMA(mfma_i32_4x4x4_16b_i8_abid7, int, int, i4, __builtin_amdgcn_mfma_i32_4x4x4i8, 0, 7, 0)
MFMA(mfma_f32_16x16x32_fp8_bf8_abid8, long, long, f4, __builtin_amdgcn_mfma_f32_16x16x32_fp8_bf8, 0, 8, 0)
// f64: CBSZ and ABID ignored, BLGP negates A (1), B (2) and C (4).
MFMA(mfma_f64_16x16x4_f64_neg5, double, double, d4, __builtin_amdgcn_mfma_f64_16x16x4f64, 0, 8, 5)
MFMA(mfma_f64_4x4x4_4b_f64_neg2, double, double, double, __builtin_amdgcn_mfma_f64_4x4x4f64, 0, 0, 2)
MFMA(mfma_f64_16x16x4_f64_neg6, double, double, d4, __builtin_amdgcn_mfma_f64_16x16x4f64, 1, 1, 6)
#endif

#if defined(__gfx1250__)
typedef unsigned u2 __attribute__((ext_vector_type(2)));
typedef unsigned u4 __attribute__((ext_vector_type(4)));
typedef unsigned u8 __attribute__((ext_vector_type(8)));
typedef unsigned u16 __attribute__((ext_vector_type(16)));

// One WMMA written out: lane l's A registers are a[l * |A| ...], its C registers follow all of A
// (a[32 * |A| + l * |C| ...]), its B registers b[l * |B| ...]; D goes to out[l * |C| ...].
#define WMMA(name, AT, BT, CT, insn)                                                          \
    KERNEL name(ARGS) {                                                                       \
        int l = threadIdx.x;                                                                  \
        AT x;                                                                                 \
        BT y;                                                                                 \
        CT c, d;                                                                              \
        __builtin_memcpy(&x, a + l * (sizeof(AT) / 4), sizeof(AT));                           \
        __builtin_memcpy(&c, a + 32 * (sizeof(AT) / 4) + l * (sizeof(CT) / 4), sizeof(CT));   \
        __builtin_memcpy(&y, b + l * (sizeof(BT) / 4), sizeof(BT));                           \
        asm volatile(insn " %0, %1, %2, %3" : "=&v"(d) : "v"(x), "v"(y), "v"(c));               \
        __builtin_memcpy(out + l * (sizeof(CT) / 4), &d, sizeof(CT));                         \
    }

// One sparse WMMA: as WMMA, its index registers after all of B (b[32 * |B| + l * |I| ...]); D is C.
#define SWMMAC(name, AT, BT, CT, IT, insn, mods)                                              \
    KERNEL name(ARGS) {                                                                       \
        int l = threadIdx.x;                                                                  \
        AT x;                                                                                 \
        BT y;                                                                                 \
        CT d;                                                                                 \
        IT i;                                                                                 \
        __builtin_memcpy(&x, a + l * (sizeof(AT) / 4), sizeof(AT));                           \
        __builtin_memcpy(&d, a + 32 * (sizeof(AT) / 4) + l * (sizeof(CT) / 4), sizeof(CT));   \
        __builtin_memcpy(&y, b + l * (sizeof(BT) / 4), sizeof(BT));                           \
        __builtin_memcpy(&i, b + 32 * (sizeof(BT) / 4) + l * (sizeof(IT) / 4), sizeof(IT));   \
        asm volatile(insn " %0, %1, %2, %3" mods : "+v"(d) : "v"(x), "v"(y), "v"(i));          \
    __builtin_memcpy(out + l * (sizeof(CT) / 4), &d, sizeof(CT));                             \
    }

// As WMMA, encoded by hand in fixed registers (A from v0, B from v2 or v16, C and D in v4 or v32) for what the
// assembler takes for no gfx1250 instruction: signed (NEG_LO) GFX12 4-bit WMMAs, a reserved f8f6f4 format.
#define WMMA_RAW(name, AT, BT, CT, ra, rb, rd, words)                                         \
    KERNEL name(ARGS) {                                                                       \
        int l = threadIdx.x;                                                                  \
        AT x;                                                                                 \
        BT y;                                                                                 \
        CT d;                                                                                 \
        __builtin_memcpy(&x, a + l * (sizeof(AT) / 4), sizeof(AT));                           \
        __builtin_memcpy(&d, a + 32 * (sizeof(AT) / 4) + l * (sizeof(CT) / 4), sizeof(CT));   \
        __builtin_memcpy(&y, b + l * (sizeof(BT) / 4), sizeof(BT));                           \
        asm volatile(".long " words : "+{" rd "}"(d) : "{" ra "}"(x), "{" rb "}"(y));             \
        __builtin_memcpy(out + l * (sizeof(CT) / 4), &d, sizeof(CT));                         \
    }

WMMA(wmma_i32_16x16x16_iu4_uu, unsigned, unsigned, u8, "v_wmma_i32_16x16x16_iu4")
// v_wmma_i32_16x16x16_iu4 v[4:11], v0, v2, v[4:11] neg_lo:[1,0,0]
WMMA_RAW(wmma_i32_16x16x16_iu4_su, unsigned, unsigned, u8, "v0", "v2", "v[4:11]", "0xcc454004, 0x3c120500")
// v_wmma_i32_16x16x32_iu4 v[4:11], v[0:1], v[2:3], v[4:11] neg_lo:[0,1,0], then neg_lo:[1,1,0]
WMMA_RAW(wmma_i32_16x16x32_iu4_us, u2, u2, u8, "v[0:1]", "v[2:3]", "v[4:11]", "0xcc4a4004, 0x5c120500")
WMMA_RAW(wmma_i32_16x16x32_iu4_ss, u2, u2, u8, "v[0:1]", "v[2:3]", "v[4:11]", "0xcc4a4004, 0x7c120500")

// As WMMA, with modifiers after the operands.
#define WMMA_MODS(name, AT, BT, CT, insn, mods)                                               \
    KERNEL name(ARGS) {                                                                       \
        int l = threadIdx.x;                                                                  \
        AT x;                                                                                 \
        BT y;                                                                                 \
        CT c, d;                                                                              \
        __builtin_memcpy(&x, a + l * (sizeof(AT) / 4), sizeof(AT));                           \
        __builtin_memcpy(&c, a + 32 * (sizeof(AT) / 4) + l * (sizeof(CT) / 4), sizeof(CT));   \
        __builtin_memcpy(&y, b + l * (sizeof(BT) / 4), sizeof(BT));                           \
        asm volatile(insn " %0, %1, %2, %3" mods : "=&v"(d) : "v"(x), "v"(y), "v"(c));          \
        __builtin_memcpy(out + l * (sizeof(CT) / 4), &d, sizeof(CT));                         \
    }

// Integer WMMAs with CLAMP (saturating the i32 result).
WMMA_MODS(wmma_i32_16x16x16_iu8_ss_clamp, u2, u2, u8, "v_wmma_i32_16x16x16_iu8", " neg_lo:[1,1,0] clamp")
WMMA_MODS(wmma_i32_16x16x16_iu4_uu_clamp, unsigned, unsigned, u8, "v_wmma_i32_16x16x16_iu4", " clamp")
// v_wmma_i32_16x16x32_iu4 v[4:11], v[0:1], v[2:3], v[4:11] neg_lo:[1,1,0] clamp
WMMA_RAW(wmma_i32_16x16x32_iu4_ss_clamp, u2, u2, u8, "v[0:1]", "v[2:3]", "v[4:11]", "0xcc4ac004, 0x7c120500")
SWMMAC(swmmac_i32_16x16x64_iu4_k0_ss_clamp, u2, u4, u8, unsigned, "v_swmmac_i32_16x16x64_iu4", " neg_lo:[1,1,0] clamp")
SWMMAC(swmmac_i32_16x16x32_iu8_k1_su_clamp, u2, u4, u8, unsigned, "v_swmmac_i32_16x16x32_iu8", " index_key:1 neg_lo:[1,0,0] clamp")
// Sparse 16-bit WMMAs negating the low or the high halves of A's packed registers.
SWMMAC(swmmac_f32_16x16x32_f16_k0_negh, u4, u8, u8, unsigned, "v_swmmac_f32_16x16x32_f16", " neg_hi:[1,0,0]")
SWMMAC(swmmac_f16_16x16x32_f16_k1_negl, u4, u8, u4, unsigned, "v_swmmac_f16_16x16x32_f16", " index_key:1 neg_lo:[1,0,0]")

// WMMAs with a null A (SRC0 124), which the assembler does not take, so D is C; A's registers (v0) unused, a sparse
// form's index register (v40 or v12) read but of no account.
// v_wmma_f32_16x16x32_f16 v[32:39], null, v[16:23], v[32:39]
WMMA_RAW(wmma_f32_16x16x32_f16_null, unsigned, u8, u8, "v0", "v[16:23]", "v[32:39]", "0xcc600020, 0x1c82207c")
// v_wmma_i32_16x16x16_iu8 v[4:11], null, v[2:3], v[4:11]
WMMA_RAW(wmma_i32_16x16x16_iu8_null, unsigned, u2, u8, "v0", "v[2:3]", "v[4:11]", "0xcc444004, 0x1c12047c")
// v_swmmac_f32_16x16x64_f16 v[32:39], null, v[16:31], v40
WMMA_RAW(swmmac_f32_16x16x64_f16_null, unsigned, u16, u8, "v0", "v[16:31]", "v[32:39]", "0xcc650020, 0x1ca2207c")
// v_swmmac_i32_16x16x128_iu8 v[32:39], null, v[16:31], v[40:41]
WMMA_RAW(swmmac_i32_16x16x128_iu8_null, unsigned, u16, u8, "v0", "v[16:31]", "v[32:39]", "0xcc7b0020, 0x1ca2207c")
// v_swmmac_f32_16x16x32_f16 v[4:11], null, v[16:23], v12
WMMA_RAW(swmmac_f32_16x16x32_f16_null, unsigned, u8, u8, "v0", "v[16:23]", "v[4:11]", "0xcc504004, 0x1c32207c")
// v_wmma_f32_32x16x128_f4 v[32:47], null, v[16:23], v[32:47]
WMMA_RAW(wmma_f32_32x16x128_f4_null, unsigned, u8, u16, "v0", "v[16:23]", "v[32:47]", "0xcc884020, 0x1c82207c")

SWMMAC(swmmac_f32_16x16x32_f16_k0, u4, u8, u8, unsigned, "v_swmmac_f32_16x16x32_f16", "")
SWMMAC(swmmac_f32_16x16x32_bf16_k1, u4, u8, u8, unsigned, "v_swmmac_f32_16x16x32_bf16", " index_key:1")
SWMMAC(swmmac_f16_16x16x32_f16_k1, u4, u8, u4, unsigned, "v_swmmac_f16_16x16x32_f16", " index_key:1")
SWMMAC(swmmac_bf16_16x16x32_bf16_k0, u4, u8, u4, unsigned, "v_swmmac_bf16_16x16x32_bf16", "")
SWMMAC(swmmac_i32_16x16x32_iu8_k1_su, u2, u4, u8, unsigned, "v_swmmac_i32_16x16x32_iu8", " index_key:1 neg_lo:[1,0,0]")
SWMMAC(swmmac_i32_16x16x32_iu4_k0_us, unsigned, u2, u8, unsigned, "v_swmmac_i32_16x16x32_iu4", " neg_lo:[0,1,0]")
SWMMAC(swmmac_i32_16x16x32_iu4_k1_ss, unsigned, u2, u8, unsigned, "v_swmmac_i32_16x16x32_iu4", " index_key:1 neg_lo:[1,1,0]")
SWMMAC(swmmac_i32_16x16x64_iu4_k0_ss, u2, u4, u8, unsigned, "v_swmmac_i32_16x16x64_iu4", " neg_lo:[1,1,0]")
SWMMAC(swmmac_f32_16x16x32_fp8_fp8_k0, u2, u4, u8, unsigned, "v_swmmac_f32_16x16x32_fp8_fp8", "")
SWMMAC(swmmac_f32_16x16x32_fp8_bf8_k1, u2, u4, u8, unsigned, "v_swmmac_f32_16x16x32_fp8_bf8", " index_key:1")
SWMMAC(swmmac_f32_16x16x32_bf8_fp8_k0, u2, u4, u8, unsigned, "v_swmmac_f32_16x16x32_bf8_fp8", "")
SWMMAC(swmmac_f32_16x16x32_bf8_bf8_k1, u2, u4, u8, unsigned, "v_swmmac_f32_16x16x32_bf8_bf8", " index_key:1")
// gfx1250's own sparse forms with INDEX_KEY 1.
SWMMAC(swmmac_f32_16x16x64_f16_k1, u8, u16, u8, unsigned, "v_swmmac_f32_16x16x64_f16", " index_key:1")
SWMMAC(swmmac_f32_16x16x64_f16_k1_negl, u8, u16, u8, unsigned, "v_swmmac_f32_16x16x64_f16", " index_key:1 neg_lo:[1,0,0]")
SWMMAC(swmmac_f32_16x16x64_f16_k1_negh, u8, u16, u8, unsigned, "v_swmmac_f32_16x16x64_f16", " index_key:1 neg_hi:[1,0,0]")
SWMMAC(swmmac_f32_16x16x128_fp8_fp8_k1, u8, u16, u8, u2, "v_swmmac_f32_16x16x128_fp8_fp8", " index_key:1")

// The f8f6f4 WMMA with B's format 7 (reserved; the encoding's OP_SEL_HI all ones): A FP8 (format 0), B read as FP8.
// v_wmma_f32_16x16x128_f8f6f4 v[32:39], v[0:15], v[16:31], v[32:39] matrix_b_fmt:7
WMMA_RAW(wmma_f8f6f4_b_fmt7, u16, u16, u8, "v[0:15]", "v[16:31]", "v[32:39]", "0xcc334020, 0x1c822100")

// One block-scaled 16x16x128 WMMA, A of format fa and B of fb (as MATRIX_*_FMT), their scales of format sf: as
// WMMA (16 registers of A, 16 of B, 8 of C), A's two scale registers after C (a[768 + l * 2 ...]), B's after B
// (b[512 + l * 2 ...]); scales from lanes 0-15. The scale16 builtins take both registers, the others the first.
typedef int i16x __attribute__((ext_vector_type(16)));
typedef float f8x __attribute__((ext_vector_type(8)));
#define WMMA_SCALED(name, builtin, fa, fb, sf, ST)                                            \
    KERNEL name(ARGS) {                                                                       \
        int l = threadIdx.x;                                                                  \
        i16x x, y;                                                                            \
        f8x c;                                                                                \
        unsigned long long sa, sb;                                                            \
        __builtin_memcpy(&x, a + l * 16, 64);                                                 \
        __builtin_memcpy(&c, a + 512 + l * 8, 32);                                            \
        __builtin_memcpy(&sa, a + 768 + l * 2, 8);                                            \
        __builtin_memcpy(&y, b + l * 16, 64);                                                 \
        __builtin_memcpy(&sb, b + 512 + l * 2, 8);                                            \
        f8x d = builtin(fa, x, fb, y, (short)0, c, 0, sf, (ST)sa, 0, sf, (ST)sb, false, false); \
        __builtin_memcpy(out + l * 8, &d, 32);                                                \
    }

WMMA_SCALED(wmma_scale16_fp8_fp8_e8m0, __builtin_amdgcn_wmma_scale16_f32_16x16x128_f8f6f4, 0, 0, 0, long)
WMMA_SCALED(wmma_scale_fp6_fp8_e8m0, __builtin_amdgcn_wmma_scale_f32_16x16x128_f8f6f4, 2, 0, 0, int)
WMMA_SCALED(wmma_scale_fp4_fp4_e5m3, __builtin_amdgcn_wmma_scale_f32_16x16x128_f8f6f4, 4, 4, 1, int)
WMMA_SCALED(wmma_scale16_fp4_fp4_e4m3, __builtin_amdgcn_wmma_scale16_f32_16x16x128_f8f6f4, 4, 4, 2, long)
#endif

// Dynamic stacks. Recursion: each thread sums f(a[t] % 16), f(m) = m for m < 2, else f(m - 1) + f(m - 2) + its
// frame's array element 3 (m + 3) - m - 3: Fibonacci, through frames of an array each.
__device__ __attribute__((noinline)) unsigned fib(unsigned m) {
    volatile unsigned frame[8];
    for (int i = 0; i < 8; i++) frame[i] = m + i;
    if (m < 2) return frame[0];
    return fib(m - 1) + fib(m - 2) + frame[3] - m - 3;
}

KERNEL recursion(ARGS) {
    int t = blockIdx.x * blockDim.x + threadIdx.x;
    out[t] = fib(a[t] % 16);
}

// A variable-size array: thread t keeps a[t] words, b[(t + i) % n] ^ i, and folds them from the last.
KERNEL variable_array(ARGS) {
    int t = blockIdx.x * blockDim.x + threadIdx.x;
    unsigned len = a[t];
    volatile unsigned words[len];
    for (unsigned i = 0; i < len; i++) words[i] = b[(t + i) % n] ^ i;
    unsigned s = 0;
    for (unsigned i = len; i-- > 0;) s = s * 31 + words[i];
    out[t] = s;
}
