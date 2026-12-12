// Vector ALU instructions no compiler builtin reaches, by inline assembly: SAD, cube map, byte packing,
// normalized conversions, the 16-bit ops with their VOP3 op_sel and high-half rules. Every kernel is
// (unsigned* out, const unsigned* a, const unsigned* b, int n), lane i reading its inputs from a[4i .. 4i + 3].
// tests/integration/hip_valu.rs checks them against the CPU.
#include <hip/hip_runtime.h>

#define KERNEL extern "C" __global__ void
#define ARGS unsigned* out, const unsigned* a, const unsigned* b, int n
#define INPUTS                                                                        \
    int i = blockIdx.x * blockDim.x + threadIdx.x;                                    \
    if (4 * i + 3 >= n) return;                                                       \
    unsigned x = a[4 * i], y = a[4 * i + 1], z = a[4 * i + 2], w = a[4 * i + 3];      \
    unsigned* o = out + 16 * i;                                                       \
    unsigned r[16];                                                                   \
    for (int k = 0; k < 16; k++) r[k] = w;
#define OUTPUTS for (int k = 0; k < 16; k++) o[k] = r[k];

typedef unsigned u4 __attribute__((ext_vector_type(4)));

// 32-bit results: x, y, z random; w an f32 exponent for the legacy exp, y's bits a float for the legacy log.
KERNEL valu_words(ARGS) {
    INPUTS
    asm volatile("v_cvt_off_f32_i4 %0, %1" : "+v"(r[0]) : "v"(x));
    asm volatile("v_prng_b32 %0, %1" : "+v"(r[1]) : "v"(x));
    asm volatile("v_lerp_u8 %0, %1, %2, %3" : "+v"(r[2]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_sad_u8 %0, %1, %2, %3" : "+v"(r[3]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_sad_hi_u8 %0, %1, %2, %3" : "+v"(r[4]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_sad_u16 %0, %1, %2, %3" : "+v"(r[5]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_sad_u32 %0, %1, %2, %3" : "+v"(r[6]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_msad_u8 %0, %1, %2, %3" : "+v"(r[7]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_sad_u32 %0, %1, %2, %3 clamp" : "+v"(r[8]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_cvt_off_f32_i4_e64 %0, %1 mul:2" : "+v"(r[9]) : "v"(x));
    asm volatile("v_prng_b32_e64 %0, %1" : "+v"(r[10]) : "v"(y));
#ifdef __GFX9__
    asm volatile("v_screen_partition_4se_b32 %0, %1" : "+v"(r[11]) : "v"(x));
    asm volatile("v_exp_legacy_f32 %0, %1" : "+v"(r[12]) : "v"(w));
    asm volatile("v_log_legacy_f32 %0, %1" : "+v"(r[13]) : "v"(y));
    asm volatile("v_prng_b32_sdwa %0, %1 dst_sel:WORD_1 dst_unused:UNUSED_PRESERVE src0_sel:BYTE_1" : "+v"(r[14]) : "v"(x));
    asm volatile("v_msad_u8 %0, %1, %2, %3 clamp" : "+v"(r[15]) : "v"(x), "v"(y), "v"(z));
#endif
    OUTPUTS
}

// Cube map: x, y, z f32 coordinates.
KERNEL valu_cube(ARGS) {
    INPUTS
    asm volatile("v_cubeid_f32 %0, %1, %2, %3" : "+v"(r[0]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_cubesc_f32 %0, %1, %2, %3" : "+v"(r[1]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_cubetc_f32 %0, %1, %2, %3" : "+v"(r[2]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_cubema_f32 %0, %1, %2, %3" : "+v"(r[3]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_cubema_f32 %0, -%1, |%2|, %3" : "+v"(r[4]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_cubesc_f32 %0, %1, -%2, %3 mul:2" : "+v"(r[5]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_cubeid_f32 %0, %1, %2, %3 clamp" : "+v"(r[6]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_cubetc_f32 %0, %1, %2, -|%3|" : "+v"(r[7]) : "v"(x), "v"(y), "v"(z));
    OUTPUTS
}

// Quad SADs: src0 = {x, y}, src1 = z, src2 = {y, x} ({x, y, z, w} for the 128-bit one).
KERNEL valu_qsad(ARGS) {
    INPUTS
    unsigned long long s0 = (unsigned long long)y << 32 | x, s2 = (unsigned long long)x << 32 | y, q, m;
    u4 c = {x, y, z, w}, d;
    asm volatile("v_qsad_pk_u16_u8 %0, %1, %2, %3" : "=&v"(q) : "v"(s0), "v"(z), "v"(s2));
    asm volatile("v_mqsad_pk_u16_u8 %0, %1, %2, %3" : "=&v"(m) : "v"(s0), "v"(z), "v"(s2));
    asm volatile("v_mqsad_u32_u8 %0, %1, %2, %3" : "=&v"(d) : "v"(s0), "v"(z), "v"(c));
    r[0] = q, r[1] = q >> 32, r[2] = m, r[3] = m >> 32, r[4] = d.x, r[5] = d.y, r[6] = d.z, r[7] = d.w;
    asm volatile("v_qsad_pk_u16_u8 %0, %1, %2, %3 clamp" : "=&v"(q) : "v"(s0), "v"(z), "v"(s2));
    r[8] = q, r[9] = q >> 32;
    // An inline float constant as the 64-bit src2: its f64 bits. (LLVM calls one for the 128-bit src2 invalid.)
    asm volatile("v_qsad_pk_u16_u8 %0, %1, %2, 1.0" : "=&v"(q) : "v"(s0), "v"(z));
    r[10] = q, r[11] = q >> 32;
    OUTPUTS
}

// Packing conversions: x an f32 in [-1.5, 1.5], y an f32 in [-20, 300], z random, w two f16s.
KERNEL valu_pack(ARGS) {
    INPUTS
    asm volatile("v_cvt_pk_u8_f32 %0, %1, %2, %3" : "+v"(r[0]) : "v"(y), "v"(z), "v"(x));
    asm volatile("v_ashr_pk_i8_i32 %0, %1, %2, %3" : "+v"(r[6]) : "v"(z), "v"(w), "v"(y));
    asm volatile("v_ashr_pk_u8_i32 %0, %1, %2, %3" : "+v"(r[7]) : "v"(z), "v"(w), "v"(y));
    asm volatile("v_cvt_pk_u8_f32 %0, -%1, 3, %2" : "+v"(r[10]) : "v"(y), "v"(z));
#ifdef __GFX9__
    r[1] = x;
    asm volatile("v_cvt_pkaccum_u8_f32 %0, %1, %2" : "+v"(r[1]) : "v"(y), "v"(z));
    asm volatile("v_cvt_pknorm_i16_f32 %0, %1, %2" : "+v"(r[2]) : "v"(x), "v"(y));
    asm volatile("v_cvt_pknorm_u16_f32 %0, %1, -%2" : "+v"(r[3]) : "v"(x), "v"(x));
    asm volatile("v_cvt_pknorm_i16_f16 %0, %1, %2 op_sel:[0,1]" : "+v"(r[4]) : "v"(w), "v"(w));
    asm volatile("v_cvt_pknorm_u16_f16 %0, -%1, %2 op_sel:[1,0]" : "+v"(r[5]) : "v"(w), "v"(w));
#else
    asm volatile("v_cvt_pk_norm_i16_f32 %0, %1, %2" : "+v"(r[2]) : "v"(x), "v"(y));
    asm volatile("v_cvt_pk_norm_u16_f32 %0, %1, -%2" : "+v"(r[3]) : "v"(x), "v"(x));
    asm volatile("v_cvt_pk_norm_i16_f16 %0, %1, %2 op_sel:[0,1,0]" : "+v"(r[4]) : "v"(w), "v"(w));
    asm volatile("v_cvt_pk_norm_u16_f16 %0, -%1, %2 op_sel:[1,0,0]" : "+v"(r[5]) : "v"(w), "v"(w));
    float big = __uint_as_float(y) * 200.0f;
    asm volatile("v_cvt_pk_i16_f32 %0, %1, %2" : "+v"(r[8]) : "v"(big), "v"(x));
    asm volatile("v_cvt_pk_u16_f32 %0, %1, -%2" : "+v"(r[9]) : "v"(big), "v"(big));
#endif
    OUTPUTS
}

// 16-bit ops: x, y, z two f16s (or i16s) each, w the destinations' value before.
KERNEL valu_half(ARGS) {
    INPUTS
#ifdef __GFX9__
    asm volatile("v_add_i16 %0, %1, %2" : "+v"(r[0]) : "v"(x), "v"(y));
    asm volatile("v_add_i16 %0, %1, %2 op_sel:[1,0,1]" : "+v"(r[1]) : "v"(x), "v"(y));
    asm volatile("v_sub_i16 %0, %1, %2 clamp" : "+v"(r[2]) : "v"(x), "v"(y));
    asm volatile("v_med3_f16 %0, %1, %2, %3" : "+v"(r[3]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_med3_f16 %0, -%1, %2, |%3| op_sel:[1,1,0,1]" : "+v"(r[4]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_mad_legacy_f16 %0, %1, %2, %3" : "+v"(r[5]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_fma_legacy_f16 %0, -%1, %2, %3 clamp" : "+v"(r[6]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_div_fixup_legacy_f16 %0, %1, %2, %3" : "+v"(r[7]) : "v"(z), "v"(y), "v"(x));
    asm volatile("v_frexp_mant_f16 %0, %1" : "+v"(r[8]) : "v"(x));
    asm volatile("v_frexp_exp_i16_f16 %0, %1" : "+v"(r[9]) : "v"(x));
    asm volatile("v_cvt_norm_i16_f16 %0, %1" : "+v"(r[10]) : "v"(x));
    asm volatile("v_cvt_norm_u16_f16 %0, %1" : "+v"(r[11]) : "v"(x));
    asm volatile("v_frexp_mant_f16_sdwa %0, %1 dst_sel:WORD_1 dst_unused:UNUSED_PRESERVE src0_sel:WORD_1"
                 : "+v"(r[12]) : "v"(x));
    asm volatile("v_madmk_f16 %0, %1, 0x3e00, %2" : "+v"(r[13]) : "v"(x), "v"(y));
    asm volatile("v_madak_f16 %0, %1, %2, 0xbc00" : "+v"(r[14]) : "v"(x), "v"(y));
#else
    asm volatile("v_add_nc_i16 %0, %1, %2" : "+v"(r[0]) : "v"(x), "v"(y));
    asm volatile("v_add_nc_i16 %0, %1, %2 op_sel:[1,0,1]" : "+v"(r[1]) : "v"(x), "v"(y));
    asm volatile("v_sub_nc_i16 %0, %1, %2 clamp" : "+v"(r[2]) : "v"(x), "v"(y));
    asm volatile("v_med3_num_f16 %0, %1, %2, %3" : "+v"(r[3]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_med3_num_f16 %0, -%1, %2, |%3| op_sel:[1,1,0,1]" : "+v"(r[4]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_frexp_mant_f16 %0, %1" : "+v"(r[8]) : "v"(x));
    asm volatile("v_frexp_exp_i16_f16 %0, %1" : "+v"(r[9]) : "v"(x));
    asm volatile("v_cvt_norm_i16_f16 %0, %1" : "+v"(r[10]) : "v"(x));
    asm volatile("v_cvt_norm_u16_f16 %0, %1" : "+v"(r[11]) : "v"(x));
    asm volatile("v_frexp_mant_f16_e64 %0, -%1 clamp" : "+v"(r[12]) : "v"(x));
    asm volatile("v_fmamk_f16 %0, %1, 0x3e00, %2" : "+v"(r[13]) : "v"(x), "v"(y));
    asm volatile("v_fmaak_f16 %0, %1, %2, 0xbc00" : "+v"(r[14]) : "v"(x), "v"(y));
#endif
    asm volatile("v_cvt_norm_i16_f16_e64 %0, -|%1|" : "+v"(r[15]) : "v"(x));
    OUTPUTS
}

// GFX9 DPP and SDWA forms: x, y two f16s each (bf16s, or packed integers, as an op reads them), z an f32 (the
// accumulators start as z), w random. vcc is set to z < w before each carry op.
KERNEL valu_forms(ARGS) {
    INPUTS
#ifdef __GFX9__
    unsigned c[4];
    for (int k = 0; k < 6; k++) r[k] = z;
    asm volatile("v_dot2c_f32_f16_dpp %0, -%1, |%2| quad_perm:[1,0,3,2] row_mask:0xf bank_mask:0xf" : "+v"(r[0]) : "v"(x), "v"(y));
    asm volatile("v_dot2c_f32_bf16_dpp %0, %1, -%2 quad_perm:[1,0,3,2] row_mask:0x5 bank_mask:0xf" : "+v"(r[1]) : "v"(x), "v"(y));
    asm volatile("v_dot2c_i32_i16_dpp %0, %1, %2 quad_perm:[1,0,3,2] row_mask:0xf bank_mask:0xf" : "+v"(r[2]) : "v"(x), "v"(y));
    asm volatile("v_dot4c_i32_i8_dpp %0, %1, %2 row_shr:1 row_mask:0xf bank_mask:0xf" : "+v"(r[3]) : "v"(x), "v"(y));
    asm volatile("v_dot8c_i32_i4_dpp %0, %1, %2 row_shr:1 row_mask:0xf bank_mask:0xf bound_ctrl:1" : "+v"(r[4]) : "v"(x), "v"(y));
    asm volatile("v_cmp_lt_u32 vcc, %2, %3\n v_addc_co_u32_dpp %0, vcc, %4, %5, vcc quad_perm:[1,0,3,2] row_mask:0xf bank_mask:0xf\n"
                 "v_cndmask_b32 %1, 0, 1, vcc"
                 : "+v"(r[6]), "=&v"(c[0]) : "v"(z), "v"(w), "v"(x), "v"(y) : "vcc");
    asm volatile("v_cmp_lt_u32 vcc, %2, %3\n v_subb_co_u32_sdwa %0, vcc, %4, %5, vcc dst_sel:WORD_1 dst_unused:UNUSED_PRESERVE src0_sel:BYTE_1 src1_sel:WORD_0\n"
                 "v_cndmask_b32 %1, 0, 1, vcc"
                 : "+v"(r[7]), "=&v"(c[1]) : "v"(z), "v"(w), "v"(x), "v"(y) : "vcc");
    asm volatile("v_cmp_lt_u32 vcc, %2, %3\n v_subbrev_co_u32_sdwa %0, vcc, %4, %5, vcc clamp dst_sel:DWORD dst_unused:UNUSED_PAD src0_sel:BYTE_0 src1_sel:BYTE_0\n"
                 "v_cndmask_b32 %1, 0, 1, vcc"
                 : "+v"(r[8]), "=&v"(c[2]) : "v"(z), "v"(w), "v"(x), "v"(y) : "vcc");
    asm volatile("v_cmp_lt_u32 vcc, %2, %3\n v_addc_co_u32_e64 %0, vcc, %4, %5, vcc clamp\n v_cndmask_b32 %1, 0, 1, vcc"
                 : "+v"(r[9]), "=&v"(c[3]) : "v"(z), "v"(w), "v"(x), "v"(y) : "vcc");
    asm volatile("v_pk_fmac_f16_sdwa %0, %1, %2 dst_sel:WORD_1 dst_unused:UNUSED_PRESERVE src0_sel:WORD_1 src1_sel:DWORD" : "+v"(r[10]) : "v"(x), "v"(y));
    r[11] = y;
    asm volatile("v_pk_fmac_f16_sdwa %0, -%1, %2 clamp dst_sel:DWORD dst_unused:UNUSED_PAD src0_sel:DWORD src1_sel:WORD_0" : "+v"(r[11]) : "v"(x), "v"(y));
    r[12] = c[0], r[13] = c[1], r[14] = c[2], r[15] = c[3];
#endif
    OUTPUTS
}

// Integer clamp: x, y, z random or small, w random.
KERNEL valu_clamp(ARGS) {
    INPUTS
    asm volatile("v_mul_i32_i24_e64 %0, %1, %2 clamp" : "+v"(r[0]) : "v"(x), "v"(y));
    asm volatile("v_mul_u32_u24_e64 %0, %1, %2 clamp" : "+v"(r[1]) : "v"(x), "v"(y));
    asm volatile("v_mad_i32_i24 %0, %1, %2, %3 clamp" : "+v"(r[2]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_mad_u32_u24 %0, %1, %2, %3 clamp" : "+v"(r[3]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_mad_u16 %0, %1, %2, %3 clamp" : "+v"(r[4]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_mad_i16 %0, %1, %2, %3 op_sel:[1,0,1,1] clamp" : "+v"(r[5]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_mad_u32_u16 %0, %1, %2, %3 clamp" : "+v"(r[6]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_mad_i32_i16 %0, %1, %2, %3 op_sel:[0,1,0,0] clamp" : "+v"(r[7]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_mad_u16 %0, %1, %2, %3" : "+v"(r[8]) : "v"(x), "v"(y), "v"(z));
#ifdef __GFX9__
    asm volatile("v_mad_legacy_u16 %0, %1, %2, %3 clamp" : "+v"(r[9]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_mad_legacy_i16 %0, %1, %2, %3 clamp" : "+v"(r[10]) : "v"(x), "v"(y), "v"(z));
#endif
    OUTPUTS
}

// f16 ops with an SGPR source: s is the wave's first lane's z; x, y two f16s each.
KERNEL valu_sgpr(ARGS) {
    INPUTS
    unsigned s = __builtin_amdgcn_readfirstlane(z);
#ifdef __GFX9__
    asm volatile("v_med3_f16 %0, %1, %2, %3" : "+v"(r[0]) : "s"(s), "v"(x), "v"(y));
    asm volatile("v_mad_legacy_f16 %0, %1, %2, %3" : "+v"(r[1]) : "v"(x), "s"(s), "v"(y));
    asm volatile("v_fma_legacy_f16 %0, %1, %2, %3" : "+v"(r[2]) : "v"(x), "v"(y), "s"(s));
    // (v_madak_f16 / v_madmk_f16 with an SGPR break GFX9's one-constant-bus rule with their literal.)
#else
    asm volatile("v_med3_num_f16 %0, %1, %2, %3" : "+v"(r[0]) : "s"(s), "v"(x), "v"(y));
    asm volatile("v_fmaak_f16 %0, %1, %2, 0x3c00" : "+v"(r[3]) : "s"(s), "v"(x));
    asm volatile("v_fmamk_f16 %0, %1, 0x3e00, %2" : "+v"(r[4]) : "s"(s), "v"(x));
#endif
    OUTPUTS
}

// GFX9 DPP of 64-bit data: d = {x, y} as an f64, e = {z, w}; results as dword pairs.
KERNEL valu_dpp64(ARGS) {
    INPUTS
#ifdef __GFX9__
    double d = __hiloint2double(y, x), e = __hiloint2double(w, z), m = e, f = e, q = e;
    asm volatile("v_mov_b64_dpp %0, %1 row_newbcast:3 row_mask:0xf bank_mask:0xf" : "+v"(m) : "v"(d));
    asm volatile("v_fmac_f64_dpp %0, %1, -%2 row_newbcast:14 row_mask:0xf bank_mask:0xf" : "+v"(f) : "v"(d), "v"(e));
    // Other controls, which the assembler refuses for 64-bit data, encoded: v_fmac_f64_dpp v[42:43], -v[40:41],
    // v[44:45] quad_perm:[1,0,3,2] and v_sqrt_f64_dpp v[46:47], |v[40:41]| row_shr:1 (lanes 0 of a row not written).
    double g = e;
    asm volatile("v_mov_b64 v[40:41], %2\n v_mov_b64 v[42:43], %3\n v_mov_b64 v[44:45], %3\n v_mov_b64 v[46:47], %3\n"
                 ".long 0x085458FA, 0xFF10B128\n .long 0x7E5C50FA, 0xFF211128\n"
                 "v_mov_b64 %0, v[42:43]\n v_mov_b64 %1, v[46:47]"
                 : "=&v"(g), "=&v"(q) : "v"(d), "v"(e) : "v40", "v41", "v42", "v43", "v44", "v45", "v46", "v47");
    unsigned long long bg = __double_as_longlong(g);
    r[6] = bg, r[7] = bg >> 32;
    unsigned long long bm = __double_as_longlong(m), bf = __double_as_longlong(f), bq = __double_as_longlong(q);
    r[0] = bm, r[1] = bm >> 32, r[2] = bf, r[3] = bf >> 32, r[4] = bq, r[5] = bq >> 32;
#endif
    OUTPUTS
}
