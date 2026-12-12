// One vector instruction per kernel, by inline assembly: the GFX12-era and packed instructions of
// crates/zlocm-ptx/src/valu12.rs. Every kernel is (unsigned* out, const unsigned* a, const unsigned* b, int n): lane i
// reads the 8 dwords a[8i..8i+8] (sources from p[0], the destination's old value p[3] for one-dword results) and writes
// out[8i..]. tests/integration/hip_valu12.rs checks them against the CPU.
#include <hip/hip_runtime.h>

typedef unsigned u2 __attribute__((ext_vector_type(2)));
typedef unsigned u3 __attribute__((ext_vector_type(3)));
typedef unsigned u4 __attribute__((ext_vector_type(4)));
typedef unsigned long long u64;

#define KERNEL extern "C" __global__ void
#define ARGS unsigned *out, const unsigned *a, const unsigned *b, int n
#define LANE                                                                                                           \
    int i = blockIdx.x * blockDim.x + threadIdx.x;                                                                     \
    if (8 * i + 7 >= n) return;                                                                                        \
    const unsigned *p = a + 8 * i;                                                                                     \
    unsigned *q = out + 8 * i;

// d = op(p[0], p[1], p[2]) with d = p[3] before.
#define OP1(name, text)                                                                                                \
    KERNEL name(ARGS) {                                                                                                \
        LANE unsigned d = p[3];                                                                                        \
        asm volatile(text : "+v"(d) : "v"(p[0]));                                                                      \
        q[0] = d;                                                                                                      \
    }
#define OP2(name, text)                                                                                                \
    KERNEL name(ARGS) {                                                                                                \
        LANE unsigned d = p[3];                                                                                        \
        asm volatile(text : "+v"(d) : "v"(p[0]), "v"(p[1]));                                                           \
        q[0] = d;                                                                                                      \
    }
#define OP3(name, text)                                                                                                \
    KERNEL name(ARGS) {                                                                                                \
        LANE unsigned d = p[3];                                                                                        \
        asm volatile(text : "+v"(d) : "v"(p[0]), "v"(p[1]), "v"(p[2]));                                                \
        q[0] = d;                                                                                                      \
    }
// 64-bit: d = op(p[0:1], p[2:3]).
#define OP64(name, text)                                                                                               \
    KERNEL name(ARGS) {                                                                                                \
        LANE u64 x = p[0] | (u64)p[1] << 32, y = p[2] | (u64)p[3] << 32, d;                                            \
        asm volatile(text : "=v"(d) : "v"(x), "v"(y));                                                                 \
        q[0] = d;                                                                                                      \
        q[1] = d >> 32;                                                                                                \
    }

// DPP with lanes off: lanes with p[4] odd run it (exec set around it); d's old value is p[3].
#if defined(__gfx1250__)
#define SAVE_EXEC "v_cmp_ne_u32 vcc_lo, 0, %4\n s_and_saveexec_b32 s20, vcc_lo\n "
#define RESTORE_EXEC "\n s_mov_b32 exec_lo, s20"
#else
#define SAVE_EXEC "v_cmp_ne_u32 vcc, 0, %4\n s_and_saveexec_b64 s[20:21], vcc\n "
#define RESTORE_EXEC "\n s_mov_b64 exec, s[20:21]"
#endif
#define PARTIAL(name, text)                                                                                            \
    KERNEL name(ARGS) {                                                                                                \
        LANE unsigned d = p[3], on = p[4] & 1;                                                                         \
        asm volatile(SAVE_EXEC text RESTORE_EXEC                                                                       \
                     : "+v"(d)                                                                                         \
                     : "v"(p[0]), "v"(p[1]), "v"(p[2]), "v"(on)                                                        \
                     : "s20", "s21", "vcc");                                                                           \
        q[0] = d;                                                                                                      \
    }
PARTIAL(dpp_shr, "v_mov_b32_dpp %0, %1 row_shr:1 row_mask:0xf bank_mask:0xf")
PARTIAL(dpp_shr_bc, "v_mov_b32_dpp %0, %1 row_shr:1 row_mask:0xf bank_mask:0xf bound_ctrl:1")
#if defined(__gfx1250__)
PARTIAL(dpp_shr_fi, "v_mov_b32_dpp %0, %1 row_shr:1 row_mask:0xf bank_mask:0xf fi:1")
PARTIAL(dpp8_partial, "v_mov_b32_dpp %0, %1 dpp8:[7,6,5,4,3,2,1,0]")
PARTIAL(dpp8_fi_partial, "v_mov_b32_dpp %0, %1 dpp8:[7,6,5,4,3,2,1,0] fi:1")
PARTIAL(perm_dpp_shr_fi, "v_perm_b32_e64_dpp %0, %1, %2, %3 row_shr:1 row_mask:0xf bank_mask:0xf fi:1")
// v_fma_mix_f32_e64_dpp v4, v3, v2, v5 quad_perm:[1,0,3,2] with DPP16's abs and neg bits set, which VOP3P ignores.
KERNEL fma_mix_dpp_mods(ARGS) {
    LANE unsigned d;
    asm volatile("v_mov_b32 v3, %1\n v_mov_b32 v2, %2\n v_mov_b32 v5, %3\n .long 0xcc200004, 0x041604fa, 0xfff0b103\n"
                 " v_mov_b32 %0, v4"
                 : "=v"(d)
                 : "v"(p[0]), "v"(p[1]), "v"(p[2])
                 : "v2", "v3", "v4", "v5");
    q[0] = d;
}
#endif

// Both architectures.
OP3(minimum3_f32, "v_minimum3_f32 %0, %1, %2, %3")
OP3(maximum3_f32, "v_maximum3_f32 %0, %1, %2, %3")
OP3(maximum3_f32_mods, "v_maximum3_f32 %0, -%1, |%2|, %3 clamp")
OP3(pk_minimum3_f16, "v_pk_minimum3_f16 %0, %1, %2, %3")
OP3(pk_maximum3_f16, "v_pk_maximum3_f16 %0, %1, %2, %3")
OP3(pk_maximum3_f16_sel, "v_pk_maximum3_f16 %0, %1, %2, %3 op_sel:[1,0,0] op_sel_hi:[0,1,0] neg_lo:[0,1,0]")
OP2(pk_fmac_f16, "v_pk_fmac_f16 %0, %1, %2")

#if defined(__gfx1250__)
OP1(tanh_f32, "v_tanh_f32 %0, %1")
OP1(tanh_f16, "v_tanh_f16 %0, %1")
OP1(tanh_bf16, "v_tanh_bf16 %0, %1")
OP1(rcp_bf16, "v_rcp_bf16 %0, %1")
OP1(sqrt_bf16, "v_sqrt_bf16 %0, %1")
OP1(rsq_bf16, "v_rsq_bf16 %0, %1")
OP1(log_bf16, "v_log_bf16 %0, %1")
OP1(exp_bf16, "v_exp_bf16 %0, %1")
OP1(sin_bf16, "v_sin_bf16 %0, %1")
OP1(cos_bf16, "v_cos_bf16 %0, %1")
OP1(not_b16, "v_not_b16 %0, %1")
OP1(cvt_i32_i16, "v_cvt_i32_i16 %0, %1")
OP1(cvt_u32_u16, "v_cvt_u32_u16 %0, %1")
OP1(sat_pk4_i4_i8, "v_sat_pk4_i4_i8 %0, %1")
OP1(sat_pk4_u4_u8, "v_sat_pk4_u4_u8 %0, %1")
OP1(permlane64, "v_permlane64_b32 %0, %1")
OP3(fma_dx9_zero_f32, "v_fma_dx9_zero_f32 %0, %1, %2, %3")
OP3(mullit_f32, "v_mullit_f32 %0, %1, %2, %3")
OP3(minimum3_f16, "v_minimum3_f16 %0, %1, %2, %3")
OP3(maximum3_f16, "v_maximum3_f16 %0, %1, %2, %3")
OP3(xor3_b32, "v_xor3_b32 %0, %1, %2, %3")
OP3(add_max_i32, "v_add_max_i32 %0, %1, %2, %3")
OP3(add_max_u32, "v_add_max_u32 %0, %1, %2, %3")
OP3(add_min_i32, "v_add_min_i32 %0, %1, %2, %3")
OP3(add_min_u32, "v_add_min_u32 %0, %1, %2, %3")
OP3(maxmin_u32, "v_maxmin_u32 %0, %1, %2, %3")
OP3(minmax_u32, "v_minmax_u32 %0, %1, %2, %3")
OP3(maxmin_i32, "v_maxmin_i32 %0, %1, %2, %3")
OP3(minmax_i32, "v_minmax_i32 %0, %1, %2, %3")
OP3(minmax_num_f32, "v_minmax_num_f32 %0, %1, %2, %3")
OP3(maxmin_num_f32, "v_maxmin_num_f32 %0, %1, %2, %3")
OP3(minmax_num_f16, "v_minmax_num_f16 %0, %1, %2, %3")
OP3(maxmin_num_f16, "v_maxmin_num_f16 %0, %1, %2, %3")
OP3(minimummaximum_f32, "v_minimummaximum_f32 %0, %1, %2, %3")
OP3(maximumminimum_f32, "v_maximumminimum_f32 %0, %1, %2, %3")
OP3(minimummaximum_f16, "v_minimummaximum_f16 %0, %1, %2, %3")
OP3(maximumminimum_f16, "v_maximumminimum_f16 %0, %1, %2, %3")
OP2(and_b16, "v_and_b16 %0, %1, %2")
OP2(or_b16, "v_or_b16 %0, %1, %2")
OP2(xor_b16, "v_xor_b16 %0, %1, %2")
OP2(minimum_f32, "v_minimum_f32 %0, %1, %2")
OP2(maximum_f32, "v_maximum_f32 %0, %1, %2")
OP2(minimum_f16, "v_minimum_f16 %0, %1, %2")
OP2(maximum_f16, "v_maximum_f16 %0, %1, %2")
OP2(minimum_f16_sel, "v_minimum_f16 %0, %1, -%2 op_sel:[0,1,1]")
OP64(min_u64, "v_min_u64 %0, %1, %2")
OP64(max_u64, "v_max_u64 %0, %1, %2")
OP64(min_i64, "v_min_i64 %0, %1, %2")
OP64(max_i64, "v_max_i64 %0, %1, %2")
OP64(minimum_f64, "v_minimum_f64 %0, %1, %2")
OP64(maximum_f64, "v_maximum_f64 %0, %1, %2")
OP3(pk_fma_bf16, "v_pk_fma_bf16 %0, %1, %2, %3")
OP3(pk_fma_bf16_mods, "v_pk_fma_bf16 %0, %1, %2, %3 op_sel:[1,0,0] neg_lo:[1,0,0] neg_hi:[0,0,1] clamp")
OP2(pk_add_bf16, "v_pk_add_bf16 %0, %1, %2")
OP2(pk_mul_bf16, "v_pk_mul_bf16 %0, %1, %2")
OP2(pk_min_num_bf16, "v_pk_min_num_bf16 %0, %1, %2")
OP2(pk_max_num_bf16, "v_pk_max_num_bf16 %0, %1, %2")
OP2(pk_minimum_f16, "v_pk_minimum_f16 %0, %1, %2")
OP2(pk_maximum_f16, "v_pk_maximum_f16 %0, %1, %2")
OP3(pk_min3_num_f16, "v_pk_min3_num_f16 %0, %1, %2, %3")
OP3(pk_max3_num_f16, "v_pk_max3_num_f16 %0, %1, %2, %3")
OP3(pk_add_max_i16, "v_pk_add_max_i16 %0, %1, %2, %3")
OP3(pk_add_max_u16, "v_pk_add_max_u16 %0, %1, %2, %3")
OP3(pk_add_min_i16, "v_pk_add_min_i16 %0, %1, %2, %3")
OP3(pk_add_min_u16, "v_pk_add_min_u16 %0, %1, %2, %3")
// Clamp is the ReLU of the result (CDNA5). v_add_{max,min}_{i32,u32} v5, v2, v3, v4 clamp: the assembler takes no
// clamp there.
#define RAW3(name, word)                                                                                               \
    KERNEL name(ARGS) {                                                                                                \
        LANE unsigned d;                                                                                               \
        asm volatile("v_mov_b32 v2, %1\n v_mov_b32 v3, %2\n v_mov_b32 v4, %3\n .long " word ", 0x04120702\n"        \
                     " v_mov_b32 %0, v5"                                                                               \
                     : "=v"(d)                                                                                         \
                     : "v"(p[0]), "v"(p[1]), "v"(p[2])                                                                 \
                     : "v2", "v3", "v4", "v5");                                                                        \
        q[0] = d;                                                                                                      \
    }
RAW3(add_max_i32_clamp, "0xd65e8005")
RAW3(add_min_i32_clamp, "0xd6608005")
RAW3(add_min_u32_clamp, "0xd6618005")
OP3(pk_add_max_i16_clamp, "v_pk_add_max_i16 %0, %1, %2, %3 clamp")
OP3(pk_add_min_i16_clamp, "v_pk_add_min_i16 %0, %1, %2, %3 clamp")
OP3(pk_add_min_u16_clamp, "v_pk_add_min_u16 %0, %1, %2, %3 clamp")
OP3(pk_max3_i16_clamp, "v_pk_max3_i16 %0, %1, %2, %3 clamp")
OP3(pk_min3_i16_clamp, "v_pk_min3_i16 %0, %1, %2, %3 clamp")
OP3(pk_min3_u16_clamp, "v_pk_min3_u16 %0, %1, %2, %3 clamp")
OP3(pk_maximum3_f16_clamp, "v_pk_maximum3_f16 %0, %1, %2, %3 clamp")
OP3(pk_max3_i16, "v_pk_max3_i16 %0, %1, %2, %3")
OP3(pk_max3_u16, "v_pk_max3_u16 %0, %1, %2, %3")
OP3(pk_min3_i16, "v_pk_min3_i16 %0, %1, %2, %3")
OP3(pk_min3_u16, "v_pk_min3_u16 %0, %1, %2, %3")

// The high halves by true16 register fields: v_not_b16_e32 v2.h, v3.h; out = v2.
KERNEL not_b16_true16(ARGS) {
    LANE unsigned d;
    asm volatile("v_mov_b32 v2, %1\n v_mov_b32 v3, %2\n .long 0x7f04d383\n v_mov_b32 %0, v2"
                 : "=v"(d)
                 : "v"(p[3]), "v"(p[0])
                 : "v2", "v3");
    q[0] = d;
}

// v_cvt_i32_i16_e64 v2, v3 op_sel:[1,0] (the assembler takes no op_sel here): the high half of p[0].
KERNEL cvt_i32_i16_hi(ARGS) {
    LANE unsigned d;
    asm volatile("v_mov_b32 v3, %1\n .long 0xd5ea0802, 0x103\n v_mov_b32 %0, v2" : "=v"(d) : "v"(p[0]) : "v2", "v3");
    q[0] = d;
}

// Lanes with p[4] odd run it (exec set around it, so that every lane holds its sources); d's old value is p[3].
#define LANES(name, text)                                                                                              \
    KERNEL name(ARGS) {                                                                                                \
        LANE unsigned d = p[3], on = p[4] & 1;                                                                         \
        asm volatile("v_cmp_ne_u32 vcc_lo, 0, %3\n s_and_saveexec_b32 s20, vcc_lo\n " text "\n s_mov_b32 exec_lo, s20"  \
                     : "+v"(d)                                                                                         \
                     : "v"(p[0]), "v"(p[1]), "v"(on)                                                                   \
                     : "s20", "vcc");                                                                                  \
        q[0] = d;                                                                                                      \
    }
LANES(permlane16_var, "v_permlane16_var_b32 %0, %1, %2")
LANES(permlanex16_var, "v_permlanex16_var_b32 %0, %1, %2")
LANES(permlane16_var_fi, "v_permlane16_var_b32 %0, %1, %2 op_sel:[1,0]")
LANES(permlanex16_var_bc, "v_permlanex16_var_b32 %0, %1, %2 op_sel:[0,1]")

// v40-v47 = p[0..8], M0 = b[0]; out = v40-v47 after it.
#define RELATIVE(name, text)                                                                                           \
    KERNEL name(ARGS) {                                                                                                \
        LANE unsigned m = b[0];                                                                                        \
        asm volatile("s_mov_b32 m0, %8\n v_mov_b32 v40, %0\n v_mov_b32 v41, %1\n v_mov_b32 v42, %2\n"                  \
                     " v_mov_b32 v43, %3\n v_mov_b32 v44, %4\n v_mov_b32 v45, %5\n v_mov_b32 v46, %6\n"                \
                     " v_mov_b32 v47, %7\n " text "\n"                                                                  \
                     " global_store_b128 %9, v[40:43], off\n global_store_b128 %9, v[44:47], off offset:16\n"          \
                     " s_wait_storecnt 0"                                                                              \
                     :                                                                                                 \
                     : "v"(p[0]), "v"(p[1]), "v"(p[2]), "v"(p[3]), "v"(p[4]), "v"(p[5]), "v"(p[6]), "v"(p[7]),        \
                       "s"(m), "v"(q)                                                                                  \
                     : "v40", "v41", "v42", "v43", "v44", "v45", "v46", "v47", "m0", "memory");                        \
    }
RELATIVE(movrelsd_2, "v_movrelsd_2_b32 v40, v44")
RELATIVE(swaprel, "v_swaprel_b32 v40, v44")

KERNEL perm_pk16_b4_u4(ARGS) {
    LANE u2 d, x = {p[2], p[3]};
    asm volatile("v_perm_pk16_b4_u4 %0, %1, %2, %3" : "=v"(d) : "v"(p[0]), "v"(p[1]), "v"(x));
    q[0] = d.x;
    q[1] = d.y;
}
KERNEL perm_pk16_b6_u4(ARGS) {
    LANE u3 d;
    u2 t = {p[1], p[2]}, x = {p[3], p[4]};
    asm volatile("v_perm_pk16_b6_u4 %0, %1, %2, %3" : "=v"(d) : "v"(p[0]), "v"(t), "v"(x));
    q[0] = d.x;
    q[1] = d.y;
    q[2] = d.z;
}
KERNEL perm_pk16_b8_u4(ARGS) {
    LANE u4 d;
    u2 s = {p[0], p[1]}, t = {p[2], p[3]}, x = {p[4], p[5]};
    asm volatile("v_perm_pk16_b8_u4 %0, %1, %2, %3" : "=v"(d) : "v"(s), "v"(t), "v"(x));
    q[0] = d.x;
    q[1] = d.y;
    q[2] = d.z;
    q[3] = d.w;
}
// The pseudo-scalar transcendentals: s20 = p[0] of the wave's first lane, run with exec 0; out = the SGPR result.
#define STRANS(name, text)                                                                                             \
    KERNEL name(ARGS) {                                                                                                \
        LANE unsigned d;                                                                                               \
        asm volatile("v_readfirstlane_b32 s20, %1\n s_mov_b32 s21, exec_lo\n s_mov_b32 exec_lo, 0\n " text           \
                     "\n s_mov_b32 exec_lo, s21\n v_mov_b32 %0, s22"                                                   \
                     : "=v"(d)                                                                                         \
                     : "v"(p[0])                                                                                       \
                     : "s20", "s21", "s22");                                                                           \
        q[0] = d;                                                                                                      \
    }
STRANS(s_exp_f32, "v_s_exp_f32 s22, s20")
STRANS(s_log_f32, "v_s_log_f32 s22, s20")
STRANS(s_rcp_f32, "v_s_rcp_f32 s22, s20")
STRANS(s_rsq_f32, "v_s_rsq_f32 s22, s20")
STRANS(s_sqrt_f32, "v_s_sqrt_f32 s22, s20")
STRANS(s_exp_f16, "v_s_exp_f16 s22, s20")
STRANS(s_log_f16, "v_s_log_f16 s22, s20")
STRANS(s_rcp_f16, "v_s_rcp_f16 s22, s20")
STRANS(s_rsq_f16, "v_s_rsq_f16 s22, s20")
STRANS(s_sqrt_f16, "v_s_sqrt_f16 s22, s20")
STRANS(s_exp_f32_mods, "v_s_exp_f32 s22, -|s20| clamp")
STRANS(s_sqrt_f16_mul2, "v_s_sqrt_f16 s22, s20 mul:2")

// Constant and null sources.
KERNEL s_constants(ARGS) {
    LANE unsigned d0, d1, d2, d3;
    asm volatile("v_s_sqrt_f32 s20, 4.0\n v_s_rcp_f16 s21, 2.0\n v_s_log_f32 s22, null\n v_s_rsq_f32 s23, 0.5\n"
                 " v_mov_b32 %0, s20\n v_mov_b32 %1, s21\n v_mov_b32 %2, s22\n v_mov_b32 %3, s23"
                 : "=v"(d0), "=v"(d1), "=v"(d2), "=v"(d3)
                 :
                 : "s20", "s21", "s22", "s23");
    q[0] = d0;
    q[1] = d1;
    q[2] = d2;
    q[3] = d3;
}

// The mask in s20: lanes with p[4] odd.
#define MASKED(name, text)                                                                                             \
    KERNEL name(ARGS) {                                                                                                \
        LANE unsigned d = p[3], on = p[4] & 1;                                                                         \
        asm volatile("v_cmp_ne_u32_e64 s20, 0, %3\n " text : "+v"(d) : "v"(p[0]), "v"(p[1]), "v"(on) : "s20");      \
        q[0] = d;                                                                                                      \
    }
MASKED(cndmask_b16, "v_cndmask_b16 %0, %1, %2, s20")
MASKED(cndmask_b16_mods, "v_cndmask_b16 %0, -%1, |%2|, s20")
// v_cndmask_b16 v4, v2, v3, s20 op_sel:[1,0,0,1] (the assembler takes no op_sel here).
MASKED(cndmask_b16_sel,
       "v_mov_b32 v2, %1\n v_mov_b32 v3, %2\n v_mov_b32 v4, %0\n .long 0xd65d4804, 0x520702\n v_mov_b32 %0, v4")

// Lanes with p[4] odd active; S1 = b[0] & 0xFFFF, S2 = b[0] >> 16.
#define GROUP(name, text)                                                                                              \
    KERNEL name(ARGS) {                                                                                                \
        LANE unsigned d = p[3], on = p[4] & 1, s1 = b[0] & 0xFFFF, s2 = b[0] >> 16;                                    \
        asm volatile("v_cmp_ne_u32 vcc_lo, 0, %3\n s_and_saveexec_b32 s20, vcc_lo\n " text "\n s_mov_b32 exec_lo, s20"  \
                     : "+v"(d)                                                                                         \
                     : "v"(p[0]), "s"(s1), "v"(on), "s"(s2)                                                            \
                     : "s20", "vcc");                                                                                  \
        q[0] = d;                                                                                                      \
    }
GROUP(permlane_down, "v_permlane_down_b32 %0, %1, %2, %4")
GROUP(permlane_xor, "v_permlane_xor_b32 %0, %1, %2, %4")
KERNEL permlane_idx_gen(ARGS) {
    LANE unsigned d, w = b[0];
    asm volatile("v_permlane_idx_gen_b32 %0, %1, %2" : "=v"(d) : "v"(p[0]), "s"(w));
    q[0] = d;
}

// DPP forms, every lane active.
OP3(perm_dpp, "v_perm_b32_e64_dpp %0, %1, %2, %3 quad_perm:[3,2,1,0] row_mask:0xf bank_mask:0xf")
OP3(perm_dpp8, "v_perm_b32_e64_dpp %0, %1, %2, %3 dpp8:[7,6,5,4,3,2,1,0]")
OP3(bitop3_dpp, "v_bitop3_b32_e64_dpp %0, %1, %2, %3 bitop3:0xe8 row_shr:1 row_mask:0xf bank_mask:0xf")
OP3(bitop3_dpp_masks, "v_bitop3_b32_e64_dpp %0, %1, %2, %3 bitop3:0x96 row_shr:1 row_mask:0x2 bank_mask:0xd bound_ctrl:1")
OP3(bitop3_b16_sel, "v_bitop3_b16 %0, %1, %2, %3 bitop3:0x96 op_sel:[1,0,1,1]")
OP3(bitop3_b16_dpp8, "v_bitop3_b16_e64_dpp %0, %1, %2, %3 bitop3:0x6c dpp8:[1,0,3,2,5,4,7,6]")
OP3(fma_mix_f32_bf16, "v_fma_mix_f32_bf16 %0, %1, -%2, %3 op_sel:[1,0,0] op_sel_hi:[1,1,0]")
OP3(fma_mixlo_bf16, "v_fma_mixlo_bf16 %0, |%1|, %2, %3 op_sel_hi:[1,1,1]")
OP3(fma_mixhi_bf16, "v_fma_mixhi_bf16 %0, %1, %2, %3 op_sel:[0,1,1] op_sel_hi:[1,1,1] clamp")
// Inline constants as bf16 sources: the half OPSEL picks of the f32 constant (2.0's high half is bf16 2.0, -0.5's
// low half 0); null is 0.
OP3(fma_mix_f32_bf16_const, "v_fma_mix_f32_bf16 %0, 2.0, %2, %3 op_sel:[1,0,0] op_sel_hi:[1,1,0]")
OP3(fma_mixlo_bf16_const, "v_fma_mixlo_bf16 %0, -0.5, %2, %3 op_sel_hi:[1,1,1]")
OP3(fma_mixhi_bf16_null, "v_fma_mixhi_bf16 %0, null, %2, %3 op_sel_hi:[1,1,1]")
OP3(fma_mixhi_bf16_const_hi, "v_fma_mixhi_bf16 %0, %1, -4.0, %3 op_sel:[0,1,0] op_sel_hi:[1,1,1]")
OP3(fma_mix_f32_dpp, "v_fma_mix_f32_e64_dpp %0, %1, %2, %3 op_sel_hi:[1,1,0] quad_perm:[1,0,3,2] row_mask:0xf bank_mask:0xf")
OP3(fma_mixlo_f16_dpp,
    "v_fma_mixlo_f16_e64_dpp %0, %1, %2, %3 op_sel:[1,0,0] op_sel_hi:[1,1,1] row_shr:2 row_mask:0xf bank_mask:0xf")
OP3(fma_mixhi_bf16_dpp8, "v_fma_mixhi_bf16_e64_dpp %0, %1, %2, %3 op_sel_hi:[1,1,1] dpp8:[1,0,3,2,5,4,7,6]")

// Carry-in from lanes with p[4] odd; out = the sum, the carry-out.
#define CARRY(name, text)                                                                                              \
    KERNEL name(ARGS) {                                                                                                \
        LANE unsigned d = p[3], c, on = p[4] & 1;                                                                      \
        asm volatile("v_cmp_ne_u32 vcc_lo, 0, %4\n " text "\n v_cndmask_b32 %1, 0, 1, vcc_lo"                        \
                     : "+v"(d), "=v"(c)                                                                                \
                     : "v"(p[0]), "v"(p[1]), "v"(on)                                                                   \
                     : "vcc");                                                                                         \
        q[0] = d;                                                                                                      \
        q[1] = c;                                                                                                      \
    }
CARRY(addc_dpp, "v_add_co_ci_u32_dpp %0, vcc_lo, %2, %3, vcc_lo quad_perm:[1,0,3,2] row_mask:0xf bank_mask:0xf")
CARRY(subb_dpp, "v_sub_co_ci_u32_dpp %0, vcc_lo, %2, %3, vcc_lo row_shr:1 row_mask:0xf bank_mask:0xf")
CARRY(subbrev_dpp8, "v_subrev_co_ci_u32_dpp %0, vcc_lo, %2, %3, vcc_lo dpp8:[7,6,5,4,3,2,1,0]")

RELATIVE(movrelsd_2_dpp, "v_movrelsd_2_b32_dpp v40, v44 quad_perm:[1,0,3,2] row_mask:0xf bank_mask:0xf")
RELATIVE(movrelsd_2_dpp_shr, "v_movrelsd_2_b32_dpp v40, v44 row_shr:1 row_mask:0xf bank_mask:0xf")
RELATIVE(movrelsd_2_dpp8, "v_movrelsd_2_b32_dpp v40, v44 dpp8:[1,0,3,2,5,4,7,6]")
RELATIVE(movrelsd_2_e64_dpp, "v_movrelsd_2_b32_e64_dpp v40, v44 row_xmask:3 row_mask:0xf bank_mask:0xf")
// null as the source of v_movrels_b32 v40, v_swap_b32 v41, v_permlane16_swap_b32 v42, v_swaprel_b32 v43 and
// v_movrelsd_2_b32 v44 (the assembler takes no null here).
RELATIVE(null_sources, ".long 0x7e50867c, 0x7e52ca7c, 0x7e54927c, 0x7e56d07c, 0x7e58907c")

// v_readfirstlane_b32 src_scc, v40 (no scalar destination: SCC stays 1).
KERNEL readfirstlane_scc(ARGS) {
    LANE unsigned d;
    asm volatile("v_mov_b32 v40, 0\n s_cmp_eq_u32 0, 0\n .long 0x7ffa0528\n s_cselect_b32 s20, 1, 2\n v_mov_b32 %0, s20"
                 : "=v"(d)
                 :
                 : "v40", "s20", "scc");
    q[0] = d;
}
#endif
