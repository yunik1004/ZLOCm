// arch: gfx950
// Kernels for the matrix and buffer instructions: one MFMA each, buffer (MUBUF) loads, stores and atomics, the
// integer dot products, and GFX950's lane swaps and transposing LDS reads, with what hand-written kernels rely on
// (LDS bounds, subroutine calls, disabled buffers, large argument blocks). Every kernel is (unsigned* out, const unsigned* a, const unsigned* b, int n), run as one
// wave of 64 lanes unless noted. tests/integration/hip_matrix.rs checks them against the CPU.
#include <hip/hip_runtime.h>

#define KERNEL extern "C" __global__ void
#define ARGS unsigned* out, const unsigned* a, const unsigned* b, int n

typedef float f4 __attribute__((ext_vector_type(4)));
typedef float f16v __attribute__((ext_vector_type(16)));
typedef float f32v __attribute__((ext_vector_type(32)));
typedef int i4 __attribute__((ext_vector_type(4)));
typedef int i16v __attribute__((ext_vector_type(16)));
typedef double d4 __attribute__((ext_vector_type(4)));
typedef _Float16 h4 __attribute__((ext_vector_type(4)));
typedef _Float16 h8 __attribute__((ext_vector_type(8)));
typedef short s4 __attribute__((ext_vector_type(4)));
typedef __bf16 bf8 __attribute__((ext_vector_type(8)));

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

MFMA(mfma_f32_32x32x1_2b_f32, float, float, f32v, __builtin_amdgcn_mfma_f32_32x32x1f32, 0, 0, 0)
MFMA(mfma_f32_16x16x1_4b_f32, float, float, f16v, __builtin_amdgcn_mfma_f32_16x16x1f32, 0, 0, 0)
MFMA(mfma_f32_4x4x1_16b_f32, float, float, f4, __builtin_amdgcn_mfma_f32_4x4x1f32, 0, 0, 0)
MFMA(mfma_f32_32x32x2_f32, float, float, f16v, __builtin_amdgcn_mfma_f32_32x32x2f32, 0, 0, 0)
MFMA(mfma_f32_16x16x4_f32, float, float, f4, __builtin_amdgcn_mfma_f32_16x16x4f32, 0, 0, 0)
MFMA(mfma_f32_32x32x4_2b_f16, h4, h4, f32v, __builtin_amdgcn_mfma_f32_32x32x4f16, 0, 0, 0)
MFMA(mfma_f32_16x16x4_4b_f16, h4, h4, f16v, __builtin_amdgcn_mfma_f32_16x16x4f16, 0, 0, 0)
MFMA(mfma_f32_4x4x4_16b_f16, h4, h4, f4, __builtin_amdgcn_mfma_f32_4x4x4f16, 0, 0, 0)
MFMA(mfma_f32_32x32x8_f16, h4, h4, f16v, __builtin_amdgcn_mfma_f32_32x32x8f16, 0, 0, 0)
MFMA(mfma_f32_16x16x16_f16, h4, h4, f4, __builtin_amdgcn_mfma_f32_16x16x16f16, 0, 0, 0)
MFMA(mfma_f32_32x32x8_bf16, s4, s4, f16v, __builtin_amdgcn_mfma_f32_32x32x8bf16_1k, 0, 0, 0)
MFMA(mfma_f32_16x16x16_bf16, s4, s4, f4, __builtin_amdgcn_mfma_f32_16x16x16bf16_1k, 0, 0, 0)
MFMA(mfma_f32_16x16x32_f16, h8, h8, f4, __builtin_amdgcn_mfma_f32_16x16x32_f16, 0, 0, 0)
MFMA(mfma_f32_32x32x16_f16, h8, h8, f16v, __builtin_amdgcn_mfma_f32_32x32x16_f16, 0, 0, 0)
MFMA(mfma_f32_16x16x32_bf16, bf8, bf8, f4, __builtin_amdgcn_mfma_f32_16x16x32_bf16, 0, 0, 0)
MFMA(mfma_f32_32x32x16_bf16, bf8, bf8, f16v, __builtin_amdgcn_mfma_f32_32x32x16_bf16, 0, 0, 0)
MFMA(mfma_i32_32x32x16_i8, long, long, i16v, __builtin_amdgcn_mfma_i32_32x32x16_i8, 0, 0, 0)
MFMA(mfma_i32_16x16x32_i8, long, long, i4, __builtin_amdgcn_mfma_i32_16x16x32_i8, 0, 0, 0)
MFMA(mfma_i32_16x16x64_i8, i4, i4, i4, __builtin_amdgcn_mfma_i32_16x16x64_i8, 0, 0, 0)
MFMA(mfma_f64_16x16x4_f64, double, double, d4, __builtin_amdgcn_mfma_f64_16x16x4f64, 0, 0, 0)
MFMA(mfma_f64_4x4x4_4b_f64, double, double, double, __builtin_amdgcn_mfma_f64_4x4x4f64, 0, 0, 0)
MFMA(mfma_f32_16x16x32_fp8_fp8, long, long, f4, __builtin_amdgcn_mfma_f32_16x16x32_fp8_fp8, 0, 0, 0)
MFMA(mfma_f32_32x32x16_bf8_fp8, long, long, f16v, __builtin_amdgcn_mfma_f32_32x32x16_bf8_fp8, 0, 0, 0)
// gfx950's f8f6f4 forms, the formats of A and B in CBSZ and BLGP (0 fp8, 1 bf8, 2 fp6, 3 bf6, 4 fp4): A and B
// take 8, 6 or 4 registers by their format.
typedef int i6 __attribute__((ext_vector_type(6)));
typedef int i8v __attribute__((ext_vector_type(8)));
// A and B take NA and NB dwords: a 6-dword vector type is 8 dwords in memory.
#define F8F6F4(name, AT, NA, BT, NB, CT, shape, mods)                                     \
    KERNEL name(ARGS) {                                                                   \
        int l = threadIdx.x;                                                              \
        AT x;                                                                             \
        BT y;                                                                             \
        CT c;                                                                             \
        __builtin_memcpy(&x, a + l * NA, NA * 4);                                         \
        __builtin_memcpy(&c, a + 64 * NA + l * (sizeof(CT) / 4), sizeof(CT));             \
        __builtin_memcpy(&y, b + l * NB, NB * 4);                                         \
        asm volatile("v_mfma_f32_" shape "_f8f6f4 %0, %1, %2, %3 " mods                   \
                     : "=v"(c) : "v"(x), "v"(y), "0"(c));                                 \
        __builtin_memcpy(out + l * (sizeof(CT) / 4), &c, sizeof(CT));                     \
    }
F8F6F4(mfma_f32_16x16x128_fp8_fp8, i8v, 8, i8v, 8, f4, "16x16x128", "")
F8F6F4(mfma_f32_32x32x64_bf8_fp6, i8v, 8, i6, 6, f16v, "32x32x64", "cbsz:1 blgp:2")
F8F6F4(mfma_f32_16x16x128_bf6_fp4, i6, 6, i4, 4, f4, "16x16x128", "cbsz:3 blgp:4")
F8F6F4(mfma_f32_32x32x64_fp4_fp4, i4, 4, i4, 4, f16v, "32x32x64", "cbsz:4 blgp:4")

// Sparse MFMAs: as MFMA, with the index register after all of B (b[64 * |B| + l]) and D accumulated onto C.
typedef _Float16 h16 __attribute__((ext_vector_type(16)));
typedef short s8v __attribute__((ext_vector_type(8)));
typedef int i2 __attribute__((ext_vector_type(2)));
#define SMFMAC(name, AT, BT, CT, builtin, abid)                                           \
    KERNEL name(ARGS) {                                                                   \
        int l = threadIdx.x;                                                              \
        AT x;                                                                             \
        BT y;                                                                             \
        CT c;                                                                             \
        __builtin_memcpy(&x, a + l * (sizeof(AT) / 4), sizeof(AT));                       \
        __builtin_memcpy(&c, a + 64 * (sizeof(AT) / 4) + l * (sizeof(CT) / 4), sizeof(CT)); \
        __builtin_memcpy(&y, b + l * (sizeof(BT) / 4), sizeof(BT));                       \
        int idx = b[64 * (sizeof(BT) / 4) + l];                                           \
        CT d = builtin(x, y, c, idx, 0, abid);                                            \
        __builtin_memcpy(out + l * (sizeof(CT) / 4), &d, sizeof(CT));                     \
    }
SMFMAC(smfmac_f32_16x16x32_f16, h4, h8, f4, __builtin_amdgcn_smfmac_f32_16x16x32_f16, 1)
SMFMAC(smfmac_f32_32x32x16_bf16, s4, s8v, f16v, __builtin_amdgcn_smfmac_f32_32x32x16_bf16, 0)
SMFMAC(smfmac_i32_16x16x64_i8, i2, i4, i4, __builtin_amdgcn_smfmac_i32_16x16x64_i8, 1)
SMFMAC(smfmac_f32_16x16x64_f16, h8, h16, f4, __builtin_amdgcn_smfmac_f32_16x16x64_f16, 0)
SMFMAC(smfmac_f32_16x16x128_fp8_fp8, i4, i8v, f4, __builtin_amdgcn_smfmac_f32_16x16x128_fp8_fp8, 0)

// Modifiers: A broadcast from block 1 to every pair of blocks (cbsz 1, abid 1), B lanes rotated by 16 (blgp 3).
MFMA(mfma_f32_16x16x4_4b_f16_mods, h4, h4, f16v, __builtin_amdgcn_mfma_f32_16x16x4f16, 1, 1, 3)

// Two MFMAs in a row, the second accumulating onto the first: D = A B + (A B + C).
KERNEL mfma_chain(ARGS) {
    int l = threadIdx.x;
    h4 x, y;
    f4 c;
    __builtin_memcpy(&x, a + l * 2, 8);
    __builtin_memcpy(&c, a + 128 + l * 4, 16);
    __builtin_memcpy(&y, b + l * 2, 8);
    c = __builtin_amdgcn_mfma_f32_16x16x16f16(x, y, c, 0, 0, 0);
    c = __builtin_amdgcn_mfma_f32_16x16x16f16(x, y, c, 0, 0, 0);
    __builtin_memcpy(out + l * 4, &c, 16);
}

// Buffer resources over a with n bytes and over out; offsets past the end read 0 and drop stores.
#define RSRC(p, bytes) __builtin_amdgcn_make_buffer_rsrc((void*)(p), 0, (bytes), 0x00027000)

// out[i] = a[i] by dword, dwordx2, dwordx4, short and byte loads at lane offsets, some out of range.
KERNEL buffer_loads(ARGS) {
    int l = threadIdx.x;
    __amdgpu_buffer_rsrc_t ra = RSRC(a, n * 4), ro = RSRC(out, 64 * 16 * 4);
    unsigned v1 = __builtin_amdgcn_raw_buffer_load_b32(ra, l * 4, 0, 0);
    __builtin_amdgcn_raw_buffer_store_b32(v1, ro, l * 4, 0, 0);
    __attribute__((ext_vector_type(2))) unsigned v2 = __builtin_amdgcn_raw_buffer_load_b64(ra, l * 8, 4, 0);
    __builtin_amdgcn_raw_buffer_store_b64(v2, ro, 256 + l * 8, 0, 0);
    __attribute__((ext_vector_type(4))) unsigned v4 = __builtin_amdgcn_raw_buffer_load_b128(ra, l * 16, 0, 0);
    __builtin_amdgcn_raw_buffer_store_b128(v4, ro, 768 + l * 16, 0, 0);
    unsigned short s = __builtin_amdgcn_raw_buffer_load_b16(ra, l * 2 + 1, 0, 0);
    __builtin_amdgcn_raw_buffer_store_b32(s, ro, 1792 + l * 4, 0, 0);
    unsigned char c = __builtin_amdgcn_raw_buffer_load_b8(ra, l * 3, 0, 0);
    __builtin_amdgcn_raw_buffer_store_b32(c, ro, 2048 + l * 4, 0, 0);
    // Stores: bytes and shorts into out[640..], every other lane's out of range.
    __builtin_amdgcn_raw_buffer_store_b8((unsigned char)(l + 1), ro, 2560 + l, 0, 0);
    __builtin_amdgcn_raw_buffer_store_b16((unsigned short)(l * 3), ro, 2624 + l * 2, 0, 0);
    __builtin_amdgcn_raw_buffer_store_b32(0x77u, ro, (l & 1) ? 1 << 20 : 2752 + l * 4, 0, 0);
}

// Atomic adds through a buffer: every lane adds a[l] (as float) and 1 (as int) at out[l % 4] and out[4 + l % 4].
KERNEL buffer_atomics(ARGS) {
    int l = threadIdx.x;
    __amdgpu_buffer_rsrc_t ro = RSRC(out, 64);
    float f = __uint_as_float(a[l]);
    __builtin_amdgcn_raw_ptr_buffer_atomic_fadd_f32(f, ro, (l % 4) * 4, 0, 0);
    __builtin_amdgcn_raw_ptr_buffer_atomic_add_i32(1, ro, 16 + (l % 4) * 4, 0, 0);
}

// Integer dot products of a and b as 4 bytes each: signed with an accumulator, unsigned, and 2-element i16.
KERNEL dots(ARGS) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    if (i >= n) return;
    int x = a[i], y = b[i];
    out[4 * i] = __builtin_amdgcn_sdot4(x, y, i, false);
    out[4 * i + 1] = __builtin_amdgcn_udot4(x, y, 7u, false);
    out[4 * i + 2] = __builtin_amdgcn_sdot4(x, y, -i, true);
    int acc = i;
    asm volatile("v_dot4c_i32_i8 %0, %1, %2" : "+v"(acc) : "v"(x), "v"(y));
    out[4 * i + 3] = acc;
}

// v_permlane32_swap / v_permlane16_swap of x = a[l] and y = b[l]: out[l], out[64 + l] = x, y after the 32-swap;
// out[128 + l], out[192 + l] after the 16-swap of the originals.
KERNEL lane_swaps(ARGS) {
    int l = threadIdx.x;
    unsigned x = a[l], y = b[l], p = a[l], q = b[l];
    asm volatile("v_permlane32_swap_b32 %0, %1" : "+v"(x), "+v"(y));
    asm volatile("v_permlane16_swap_b32 %0, %1" : "+v"(p), "+v"(q));
    out[l] = x;
    out[64 + l] = y;
    out[128 + l] = p;
    out[192 + l] = q;
}

// Transposing LDS reads of the LDS holding a: lane l reads the 8 bytes at 8 * l with ds_read_b64_tr_b16 into
// out[2l..2l+2], and with ds_read_b64_tr_b8 into out[128 + 2l..].
KERNEL transpose_reads(ARGS) {
    __shared__ unsigned lds[128];
    int l = threadIdx.x;
    lds[l] = a[l];
    lds[64 + l] = a[64 + l];
    __syncthreads();
    unsigned at = (unsigned)(size_t)&lds[2 * l];
    __attribute__((ext_vector_type(2))) unsigned v, w;
    asm volatile("ds_read_b64_tr_b16 %0, %1\n s_waitcnt lgkmcnt(0)" : "=v"(v) : "v"(at));
    asm volatile("ds_read_b64_tr_b8 %0, %1\n s_waitcnt lgkmcnt(0)" : "=v"(w) : "v"(at));
    out[2 * l] = v.x;
    out[2 * l + 1] = v.y;
    out[128 + 2 * l] = w.x;
    out[128 + 2 * l + 1] = w.y;
}

// v_cvt_pk_bf16_f32 of the floats a[i], b[i]: bf16(a) low, bf16(b) high, rounded to nearest even.
KERNEL bf16_pairs(ARGS) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    if (i >= n) return;
    unsigned r;
    asm volatile("v_cvt_pk_bf16_f32 %0, %1, %2" : "=v"(r) : "v"(__uint_as_float(a[i])), "v"(__uint_as_float(b[i])));
    out[i] = r;
}

// LDS accesses past the work-group's LDS: odd lanes store a[l] at 64 KiB + 4l and read it back, which drops the
// store and reads 0; even lanes do it in range. out[l] is what each read.
KERNEL lds_bounds(ARGS) {
    __shared__ unsigned lds[64];
    int l = threadIdx.x;
    unsigned at = (l & 1) ? 0x10000u + 4 * l : (unsigned)(size_t)&lds[l], v;
    asm volatile("ds_write_b32 %1, %2\n s_waitcnt lgkmcnt(0)\n ds_read_b32 %0, %1\n s_waitcnt lgkmcnt(0)"
                 : "=v"(v) : "v"(at), "v"(a[l]) : "memory");
    out[l] = v;
}

// A subroutine of the kernel called twice by s_call_b64, returning by s_setpc_b64: out[l] = a[l] + 5 + 5.
KERNEL subroutine_calls(ARGS) {
    int l = threadIdx.x;
    unsigned x = a[l];
    asm volatile("s_call_b64 s[40:41], 1f\n"
                 "s_call_b64 s[40:41], 1f\n"
                 "s_branch 2f\n"
                 "1: v_add_u32 %0, %0, 5\n"
                 "s_setpc_b64 s[40:41]\n"
                 "2:"
                 : "+v"(x) : : "s40", "s41");
    out[l] = x;
}

// A buffer resource with data format 0 is disabled: loads read 0 and stores do nothing. out[l] = the load,
// out[64 + l] stays as it was.
KERNEL buffer_disabled(ARGS) {
    int l = threadIdx.x;
    __amdgpu_buffer_rsrc_t ra = __builtin_amdgcn_make_buffer_rsrc((void*)a, 0, n * 4, 0);
    __amdgpu_buffer_rsrc_t ro = __builtin_amdgcn_make_buffer_rsrc((void*)(out + 64), 0, 256, 0);
    out[l] = __builtin_amdgcn_raw_buffer_load_b32(ra, l * 4, 0, 0);
    __builtin_amdgcn_raw_buffer_store_b32(1u, ro, l * 4, 0, 0);
}

// An argument block past 4352 bytes (which takes PTX 8.1): out[l] = big.v[l * 17].
struct Big { unsigned v[1200]; };
KERNEL large_arguments(unsigned* out, Big big) {
    int l = threadIdx.x;
    out[l] = big.v[l * 17];
}
