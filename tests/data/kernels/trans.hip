// arch: gfx950
// The transcendental instructions and the division steps, by inline assembly, and division as hipcc compiles it
// (v_div_scale, v_rcp, Newton-Raphson, v_div_fmas, v_div_fixup). Every kernel is (unsigned* out, const unsigned* a,
// const unsigned* b, int n), lane i reading x, y, z, w from a[4i .. 4i + 3] and writing out[16i .. 16i + 15].
// tests/integration/hip_trans.rs checks them against the CPU.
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

// x an f32: its rcp, rsq, sqrt, exp, log, sin, cos, rcp_iflag, the legacy exp and log; y's sin and cos by VOP3.
KERNEL trans_f32(ARGS) {
    INPUTS
    asm volatile("v_rcp_f32 %0, %1" : "+v"(r[0]) : "v"(x));
    asm volatile("v_rsq_f32 %0, %1" : "+v"(r[1]) : "v"(x));
    asm volatile("v_sqrt_f32 %0, %1" : "+v"(r[2]) : "v"(x));
    asm volatile("v_exp_f32 %0, %1" : "+v"(r[3]) : "v"(x));
    asm volatile("v_log_f32 %0, %1" : "+v"(r[4]) : "v"(x));
    asm volatile("v_sin_f32 %0, %1" : "+v"(r[5]) : "v"(x));
    asm volatile("v_cos_f32 %0, %1" : "+v"(r[6]) : "v"(x));
    asm volatile("v_rcp_iflag_f32 %0, %1" : "+v"(r[7]) : "v"(x));
    asm volatile("v_exp_legacy_f32 %0, %1" : "+v"(r[8]) : "v"(x));
    asm volatile("v_log_legacy_f32 %0, %1" : "+v"(r[9]) : "v"(x));
    asm volatile("v_sin_f32_e64 %0, -%1" : "+v"(r[10]) : "v"(y));
    asm volatile("v_cos_f32_e64 %0, |%1|" : "+v"(r[11]) : "v"(y));
    OUTPUTS
}

// x's low half an f16: its rcp, rsq, sqrt, exp, log, sin, cos.
KERNEL trans_f16(ARGS) {
    INPUTS
    asm volatile("v_rcp_f16 %0, %1" : "+v"(r[0]) : "v"(x));
    asm volatile("v_rsq_f16 %0, %1" : "+v"(r[1]) : "v"(x));
    asm volatile("v_sqrt_f16 %0, %1" : "+v"(r[2]) : "v"(x));
    asm volatile("v_exp_f16 %0, %1" : "+v"(r[3]) : "v"(x));
    asm volatile("v_log_f16 %0, %1" : "+v"(r[4]) : "v"(x));
    asm volatile("v_sin_f16 %0, %1" : "+v"(r[5]) : "v"(x));
    asm volatile("v_cos_f16 %0, %1" : "+v"(r[6]) : "v"(x));
    OUTPUTS
}

// (x, y) an f64 (x its low word): its rcp, rsq and sqrt, each into two words.
KERNEL trans_f64(ARGS) {
    INPUTS
    double v = __hiloint2double(y, x), d[3];
    asm volatile("v_rcp_f64 %0, %1" : "=v"(d[0]) : "v"(v));
    asm volatile("v_rsq_f64 %0, %1" : "=v"(d[1]) : "v"(v));
    asm volatile("v_sqrt_f64 %0, %1" : "=v"(d[2]) : "v"(v));
    for (int k = 0; k < 3; k++) {
        r[2 * k] = __double2loint(d[k]);
        r[2 * k + 1] = __double2hiint(d[k]);
    }
    OUTPUTS
}

// Division as compiled: x / y in f32, (x, y) / (z, w) in f64; the steps alone: v_div_fixup_f32 of (z, y, x),
// v_div_scale_f32 of (x, y, x) and its VCC, v_div_fmas_f32 of (x, y, z) with VCC clear and set.
KERNEL trans_div(ARGS) {
    INPUTS
    r[0] = __float_as_uint(__uint_as_float(x) / __uint_as_float(y));
    double q = __hiloint2double(y, x) / __hiloint2double(w, z);
    r[1] = __double2loint(q);
    r[2] = __double2hiint(q);
    asm volatile("v_div_fixup_f32 %0, %1, %2, %3" : "+v"(r[3]) : "v"(z), "v"(y), "v"(x));
    unsigned long long vcc;
    asm volatile("v_div_scale_f32 %0, %1, %2, %3, %2" : "+v"(r[4]), "=s"(vcc) : "v"(x), "v"(y));
    r[5] = vcc & 1ull << (threadIdx.x & 63) ? 1 : 0;
    asm volatile("s_mov_b64 vcc, 0\n v_div_fmas_f32 %0, %1, %2, %3" : "+v"(r[6]) : "v"(x), "v"(y), "v"(z) : "vcc");
    asm volatile("s_mov_b64 vcc, -1\n v_div_fmas_f32 %0, %1, %2, %3" : "+v"(r[7]) : "v"(x), "v"(y), "v"(z) : "vcc");
    OUTPUTS
}

#define MODE(field, value, text) "s_setreg_imm32_b32 hwreg(HW_REG_MODE, " field "), " #value "\n " text \
    "\n s_setreg_imm32_b32 hwreg(HW_REG_MODE, 0, 10), 0x3f0\n s_setreg_imm32_b32 hwreg(HW_REG_MODE, 23, 1), 0"

// MODE fields PTX has no modifier for: f16 arithmetic rounded up, down and toward zero (x, y, z f16s in their low
// halves), f32 denormals flushed on output only and on input only (x * y), f64 denormals flushed both ways and on
// input only ((x, y) * (z, w), (x, y) + (z, w)).
KERNEL trans_mode(ARGS) {
    INPUTS
    double u = __hiloint2double(y, x), v = __hiloint2double(w, z), d[2];
    asm volatile(MODE("2, 2", 1, "v_add_f16 %0, %1, %2") : "+v"(r[0]) : "v"(x), "v"(y));
    asm volatile(MODE("2, 2", 2, "v_mul_f16 %0, %1, %2") : "+v"(r[1]) : "v"(x), "v"(y));
    asm volatile(MODE("2, 2", 3, "v_fma_f16 %0, %1, %2, %3") : "+v"(r[2]) : "v"(x), "v"(y), "v"(z));
    asm volatile(MODE("2, 2", 3, "v_sub_f16 %0, %1, %2") : "+v"(r[3]) : "v"(x), "v"(y));
    asm volatile(MODE("4, 2", 1, "v_mul_f32 %0, %1, %2") : "+v"(r[4]) : "v"(x), "v"(y));
    asm volatile(MODE("4, 2", 2, "v_mul_f32 %0, %1, %2") : "+v"(r[5]) : "v"(x), "v"(y));
    asm volatile(MODE("6, 2", 0, "v_mul_f64 %0, %1, %2") : "=v"(d[0]) : "v"(u), "v"(v));
    asm volatile(MODE("6, 2", 2, "v_add_f64 %0, %1, %2") : "=v"(d[1]) : "v"(u), "v"(v));
    for (int k = 0; k < 2; k++) {
        r[6 + 2 * k] = __double2loint(d[k]);
        r[7 + 2 * k] = __double2hiint(d[k]);
    }
    OUTPUTS
}

// Minimum, maximum and median by the pseudocode: x, y, z f32s; (x, y), (z, w) f64s; with MODE.IEEE set (the
// kernel's) and clear.
KERNEL trans_minmax(ARGS) {
    INPUTS
    double u = __hiloint2double(y, x), v = __hiloint2double(w, z), d[2];
    asm volatile("v_min_f32 %0, %1, %2" : "+v"(r[0]) : "v"(x), "v"(y));
    asm volatile("v_max_f32 %0, %1, %2" : "+v"(r[1]) : "v"(x), "v"(y));
    asm volatile("v_min3_f32 %0, %1, %2, %3" : "+v"(r[2]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_max3_f32 %0, %1, %2, %3" : "+v"(r[3]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_med3_f32 %0, %1, %2, %3" : "+v"(r[4]) : "v"(x), "v"(y), "v"(z));
    asm volatile(MODE("9, 1", 0, "v_min_f32 %0, %1, %2") : "+v"(r[5]) : "v"(x), "v"(y));
    asm volatile(MODE("9, 1", 0, "v_med3_f32 %0, %1, %2, %3") : "+v"(r[6]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_min_f64 %0, %1, %2" : "=v"(d[0]) : "v"(u), "v"(v));
    asm volatile("v_max_f64 %0, %1, %2" : "=v"(d[1]) : "v"(u), "v"(v));
    for (int k = 0; k < 2; k++) {
        r[8 + 2 * k] = __double2loint(d[k]);
        r[9 + 2 * k] = __double2hiint(d[k]);
    }
    asm volatile("v_max_f32_e64 %0, %1, %2 clamp" : "+v"(r[12]) : "v"(x), "v"(y));
    asm volatile(MODE("8, 1", 0, "v_max_f32_e64 %0, %1, %2 clamp") : "+v"(r[13]) : "v"(x), "v"(y));
    asm volatile("v_add_f32_e64 %0, %1, %2 mul:2" : "+v"(r[14]) : "v"(x), "v"(y));
    asm volatile(MODE("9, 1", 0, MODE("4, 2", 0, "v_add_f32_e64 %0, %1, %2 mul:2")) : "+v"(r[15]) : "v"(x), "v"(y));
    OUTPUTS
}

// MODE in matrix instructions (64 lanes a wave): v_mfma_f32_4x4x1_16b_f32 (lane l's D[e] = C[e] + A(lane
// 4 (l / 4) + e) B(lane l)) of A = x, B = y, C = z with the kernel's MODE, with f32 denormals flushed (which an
// f32 MFMA's sources follow) and with FP16_OVFL (overflow clamped to +/-MAX); v_mfma_i32_4x4x4_16b_i8 (D[e] =
// C[e] + the dot product of lane 4 (l / 4) + e's x and lane l's y as four i8s) with FP16_OVFL (saturating).
typedef float f32x4 __attribute__((ext_vector_type(4)));
typedef int i32x4 __attribute__((ext_vector_type(4)));
#define WAIT "\n s_nop 7\n s_nop 7"
KERNEL trans_mfma(ARGS) {
    INPUTS
    f32x4 c = {__uint_as_float(z), __uint_as_float(z), __uint_as_float(z), __uint_as_float(z)}, d[3];
    i32x4 ci = {(int)z, (int)z, (int)z, (int)z}, di;
    asm volatile("v_mfma_f32_4x4x1_16b_f32 %0, %1, %2, %3" WAIT : "=v"(d[0]) : "v"(x), "v"(y), "v"(c));
    asm volatile(MODE("4, 2", 0, "v_mfma_f32_4x4x1_16b_f32 %0, %1, %2, %3" WAIT) : "=v"(d[1]) : "v"(x), "v"(y), "v"(c));
    asm volatile(MODE("23, 1", 1, "v_mfma_f32_4x4x1_16b_f32 %0, %1, %2, %3" WAIT) : "=v"(d[2]) : "v"(x), "v"(y), "v"(c));
    asm volatile(MODE("23, 1", 1, "v_mfma_i32_4x4x4_16b_i8 %0, %1, %2, %3" WAIT) : "=v"(di) : "v"(x), "v"(y), "v"(ci));
    for (int k = 0; k < 4; k++) {
        r[k] = __float_as_uint(d[0][k]);
        r[4 + k] = __float_as_uint(d[1][k]);
        r[8 + k] = __float_as_uint(d[2][k]);
        r[12 + k] = di[k];
    }
    OUTPUTS
}

// MODE.FP16_OVFL: f16 sums, products and conversions clamp an overflow (not a true infinity) to the largest f16,
// conversions to FP8 an out-of-range value or infinity to the largest FP8 (x, y f16s in their low halves; z, w
// f32s); and the same without it.
KERNEL trans_ovfl(ARGS) {
    INPUTS
    asm volatile(MODE("23, 1", 1, "v_add_f16 %0, %1, %2") : "+v"(r[0]) : "v"(x), "v"(y));
    asm volatile(MODE("23, 1", 1, "v_mul_f16 %0, %1, %2") : "+v"(r[1]) : "v"(x), "v"(y));
    asm volatile(MODE("23, 1", 1, "v_cvt_f16_f32 %0, %1") : "+v"(r[2]) : "v"(z));
    asm volatile(MODE("23, 1", 1, "v_cvt_pk_fp8_f32 %0, %1, %2") : "+v"(r[3]) : "v"(z), "v"(w));
    asm volatile("v_cvt_pk_fp8_f32 %0, %1, %2" : "+v"(r[4]) : "v"(z), "v"(w));
    asm volatile(MODE("23, 1", 1, "v_pk_add_f16 %0, %1, %2") : "+v"(r[5]) : "v"(x), "v"(y));
    asm volatile("v_add_f16 %0, %1, %2" : "+v"(r[6]) : "v"(x), "v"(y));
    asm volatile("v_cvt_f16_f32 %0, %1" : "+v"(r[7]) : "v"(z));
    OUTPUTS
}

// Float dot products, which flush input and output denormals whatever MODE says: x, y pairs of f16 (bf16), z an
// f32.
KERNEL trans_dot(ARGS) {
    INPUTS
    asm volatile("v_dot2_f32_f16 %0, %1, %2, %3" : "+v"(r[0]) : "v"(x), "v"(y), "v"(z));
    asm volatile("v_dot2_f32_bf16 %0, %1, %2, %3" : "+v"(r[1]) : "v"(x), "v"(y), "v"(z));
    r[2] = z;
    asm volatile("v_dot2c_f32_f16 %0, %1, %2" : "+v"(r[2]) : "v"(x), "v"(y));
    OUTPUTS
}

// An indirect jump through a table of addresses in memory (relocated into the code), the entry by n / 4's low bit (the lane count's):
// r[0] is 1 or 2 by the entry taken.
KERNEL trans_jump_table(ARGS) {
    INPUTS
    asm volatile(
        "s_getpc_b64 s[4:5]\n"
        " s_add_u32 s4, s4, zlocm_table%=@rel32@lo+4\n"
        " s_addc_u32 s5, s5, zlocm_table%=@rel32@hi+12\n"
        " s_lshr_b32 s6, %1, 2\n"
        " s_and_b32 s6, s6, 1\n"
        " s_lshl_b32 s6, s6, 3\n"
        " s_add_u32 s4, s4, s6\n"
        " s_addc_u32 s5, s5, 0\n"
        " s_load_dwordx2 s[4:5], s[4:5], 0\n"
        " s_waitcnt lgkmcnt(0)\n"
        " s_setpc_b64 s[4:5]\n"
        "zlocm_one%=:\n"
        " v_mov_b32 %0, 1\n"
        " s_branch zlocm_end%=\n"
        "zlocm_two%=:\n"
        " v_mov_b32 %0, 2\n"
        "zlocm_end%=:\n"
        " .pushsection .data.rel.ro\n"
        " .p2align 3\n"
        "zlocm_table%=:\n"
        " .quad zlocm_one%=\n"
        " .quad zlocm_two%=\n"
        " .popsection"
        : "+v"(r[0]) : "s"(n) : "s4", "s5", "s6", "scc");
    OUTPUTS
}

// llvm.debugtrap (s_trap 3), which with no debugger goes on: r[0] = x after it.
KERNEL trans_debugtrap(ARGS) {
    INPUTS
    __builtin_debugtrap();
    r[0] = x;
    OUTPUTS
}

// An encoding no gfx950 instruction has, on a path not taken (n is never 1): the kernel still runs, r[0] = x.
KERNEL trans_undecodable(ARGS) {
    INPUTS
    if (n == 1) asm volatile(".long 0xFFFFFFFF\n .long 0xFFFFFFFF");
    r[0] = x;
    OUTPUTS
}

// Float exceptions: TRAPSTS.EXCP (the wave's, sticky) after each of v_add_f32 x + y, v_mul_f32 x * y, v_fma_f32
// x * y + z, v_cvt_f16_f32 x, v_add_f16 (low halves of x, y), v_add_f64 (x, y) + (z, w), each from cleared flags,
// and v_mul_f32 x * y in the even lanes only; nothing enabled (no trap).
#define FLAGS(text) "s_setreg_imm32_b32 hwreg(HW_REG_TRAPSTS, 0, 9), 0\n " text "\n s_getreg_b32 %0, hwreg(HW_REG_TRAPSTS, 0, 9)"
KERNEL trans_flags(ARGS) {
    INPUTS
    unsigned t, s;
    double u = __hiloint2double(y, x), v = __hiloint2double(w, z), d;
    asm volatile(FLAGS("v_add_f32 %1, %2, %3") : "=s"(s), "=v"(t) : "v"(x), "v"(y));
    r[0] = s;
    asm volatile(FLAGS("v_mul_f32 %1, %2, %3") : "=s"(s), "=v"(t) : "v"(x), "v"(y));
    r[1] = s;
    asm volatile(FLAGS("v_fma_f32 %1, %2, %3, %4") : "=s"(s), "=v"(t) : "v"(x), "v"(y), "v"(z));
    r[2] = s;
    asm volatile(FLAGS("v_cvt_f16_f32 %1, %2") : "=s"(s), "=v"(t) : "v"(x));
    r[3] = s;
    asm volatile(FLAGS("v_add_f16 %1, %2, %3") : "=s"(s), "=v"(t) : "v"(x), "v"(y));
    r[4] = s;
    asm volatile(FLAGS("v_add_f64 %1, %2, %3") : "=s"(s), "=v"(d) : "v"(u), "v"(v));
    r[5] = s;
    asm volatile("s_setreg_imm32_b32 hwreg(HW_REG_TRAPSTS, 0, 9), 0");
    if (i % 2 == 0) asm volatile("v_mul_f32 %0, %1, %2" : "=v"(t) : "v"(x), "v"(y));
    asm volatile("s_getreg_b32 %0, hwreg(HW_REG_TRAPSTS, 0, 9)" : "=s"(s));
    r[6] = s;
    OUTPUTS
}

// MODE.EXCP_EN with overflow enabled: v_mul_f32 x * y traps where it overflows; r[0] = x * y.
KERNEL trans_trap_overflow(ARGS) {
    INPUTS
    asm volatile("s_setreg_imm32_b32 hwreg(HW_REG_MODE, 15, 1), 1\n v_mul_f32 %0, %1, %2\n"
                 " s_setreg_imm32_b32 hwreg(HW_REG_MODE, 15, 1), 0" : "=v"(r[0]) : "v"(x), "v"(y));
    OUTPUTS
}

// TRAPSTS.EXCP of the transcendentals and division steps (r[0..8]) with their results (r[8..16]): rcp, sqrt, log,
// exp of x; div_fixup of x / y over z (quotient, denominator, numerator); div_fmas x * y + z (VCC clear); rsq, sin of
// x.
KERNEL trans_flags_trans(ARGS) {
    INPUTS
    unsigned s;
    asm volatile(FLAGS("v_rcp_f32 %1, %2") : "=s"(s), "=v"(r[8]) : "v"(x));
    r[0] = s;
    asm volatile(FLAGS("v_sqrt_f32 %1, %2") : "=s"(s), "=v"(r[9]) : "v"(x));
    r[1] = s;
    asm volatile(FLAGS("v_log_f32 %1, %2") : "=s"(s), "=v"(r[10]) : "v"(x));
    r[2] = s;
    asm volatile(FLAGS("v_exp_f32 %1, %2") : "=s"(s), "=v"(r[11]) : "v"(x));
    r[3] = s;
    asm volatile(FLAGS("v_div_fixup_f32 %1, %2, %3, %4") : "=s"(s), "=v"(r[12]) : "v"(x), "v"(y), "v"(z));
    r[4] = s;
    asm volatile(FLAGS("s_mov_b64 vcc, 0\n v_div_fmas_f32 %1, %2, %3, %4")
                 : "=s"(s), "=v"(r[13]) : "v"(x), "v"(y), "v"(z) : "vcc");
    r[5] = s;
    asm volatile(FLAGS("v_rsq_f32 %1, %2") : "=s"(s), "=v"(r[14]) : "v"(x));
    r[6] = s;
    asm volatile(FLAGS("v_sin_f32 %1, %2") : "=s"(s), "=v"(r[15]) : "v"(x));
    r[7] = s;
    OUTPUTS
}

// TRAPSTS.EXCP of: rcp_iflag x; div_scale x, y, z; max x, y; med3 x, y, z; cmp lt, eq, nge of x, y; pk_max of x, y;
// max with MODE.IEEE clear; sqrt of x's low f16; cmp lt of x, y's low f16s; min of the f64s (x, y) and (z, w); in
// even lanes only, max of q, q (1 there, a signaling NaN in the odd lanes); in all lanes, the same.
KERNEL trans_flags_ieee(ARGS) {
    INPUTS
    unsigned s, t;
    unsigned q = i % 2 ? 0x7F800001u : 0x3F800000u;
    double u = __hiloint2double(y, x), v = __hiloint2double(w, z), d;
    asm volatile(FLAGS("v_rcp_iflag_f32 %1, %2") : "=s"(s), "=v"(t) : "v"(x));
    r[0] = s;
    asm volatile(FLAGS("v_div_scale_f32 %1, vcc, %2, %3, %4") : "=s"(s), "=v"(t) : "v"(x), "v"(y), "v"(z) : "vcc");
    r[1] = s;
    asm volatile(FLAGS("v_max_f32 %1, %2, %3") : "=s"(s), "=v"(t) : "v"(x), "v"(y));
    r[2] = s;
    asm volatile(FLAGS("v_med3_f32 %1, %2, %3, %4") : "=s"(s), "=v"(t) : "v"(x), "v"(y), "v"(z));
    r[3] = s;
    asm volatile(FLAGS("v_cmp_lt_f32 vcc, %1, %2") : "=s"(s) : "v"(x), "v"(y) : "vcc");
    r[4] = s;
    asm volatile(FLAGS("v_cmp_eq_f32 vcc, %1, %2") : "=s"(s) : "v"(x), "v"(y) : "vcc");
    r[5] = s;
    asm volatile(FLAGS("v_cmp_nge_f32 vcc, %1, %2") : "=s"(s) : "v"(x), "v"(y) : "vcc");
    r[6] = s;
    asm volatile(FLAGS("v_pk_max_f16 %1, %2, %3") : "=s"(s), "=v"(t) : "v"(x), "v"(y));
    r[7] = s;
    asm volatile(FLAGS("s_setreg_imm32_b32 hwreg(HW_REG_MODE, 9, 1), 0\n v_max_f32 %1, %2, %3\n"
                       " s_setreg_imm32_b32 hwreg(HW_REG_MODE, 9, 1), 1") : "=s"(s), "=v"(t) : "v"(x), "v"(y));
    r[8] = s;
    asm volatile(FLAGS("v_sqrt_f16 %1, %2") : "=s"(s), "=v"(t) : "v"(x));
    r[9] = s;
    asm volatile(FLAGS("v_cmp_lt_f16 vcc, %1, %2") : "=s"(s) : "v"(x), "v"(y) : "vcc");
    r[10] = s;
    asm volatile(FLAGS("v_min_f64 %1, %2, %3") : "=s"(s), "=v"(d) : "v"(u), "v"(v));
    r[11] = s;
    asm volatile("s_setreg_imm32_b32 hwreg(HW_REG_TRAPSTS, 0, 9), 0");
    if (i % 2 == 0) asm volatile("v_max_f32 %0, %1, %1" : "=v"(t) : "v"(q));
    asm volatile("s_getreg_b32 %0, hwreg(HW_REG_TRAPSTS, 0, 9)" : "=s"(s));
    r[12] = s;
    asm volatile(FLAGS("v_max_f32 %1, %2, %2") : "=s"(s), "=v"(t) : "v"(q));
    r[13] = s;
    OUTPUTS
}

// TRAPSTS.EXCP (invalid) of sources read from other lanes or halves, v a signaling NaN in lane 15 of each row of
// 16 and 1.0 elsewhere: v_max_f32 DPP of v by row_shl:1 (lane 14 reads it) and row_shr:1 (no lane does: lane 16's
// read is out of the row); SDWA v_max_f16 of a signaling NaN high half (0x7C013C00) by WORD_1 and WORD_0; v_pk_max_f16
// of a signaling NaN low half (0x3C007C01) with op_sel and op_sel_hi picking the high halves, and by default.
KERNEL trans_flags_lanes(ARGS) {
    INPUTS
    unsigned s, t;
    unsigned v = i % 16 == 15 ? 0x7F800001u : 0x3F800000u, one = 0x3F800000u, hi = 0x7C013C00u, lo = 0x3C007C01u;
    asm volatile(FLAGS("v_max_f32_dpp %1, %2, %3 row_shl:1") : "=s"(s), "=v"(t) : "v"(v), "v"(one));
    r[0] = s;
    asm volatile(FLAGS("v_max_f32_dpp %1, %2, %3 row_shr:1") : "=s"(s), "=v"(t) : "v"(v), "v"(one));
    r[1] = s;
    asm volatile(FLAGS("v_max_f16_sdwa %1, %2, %3 src0_sel:WORD_1 src1_sel:WORD_0") : "=s"(s), "=v"(t) : "v"(hi), "v"(one));
    r[2] = s;
    asm volatile(FLAGS("v_max_f16_sdwa %1, %2, %3 src0_sel:WORD_0 src1_sel:WORD_0") : "=s"(s), "=v"(t) : "v"(hi), "v"(one));
    r[3] = s;
    asm volatile(FLAGS("v_pk_max_f16 %1, %2, %3 op_sel:[1,1] op_sel_hi:[1,1]") : "=s"(s), "=v"(t) : "v"(lo), "v"(lo));
    r[4] = s;
    asm volatile(FLAGS("v_pk_max_f16 %1, %2, %3") : "=s"(s), "=v"(t) : "v"(lo), "v"(lo));
    r[5] = s;
    OUTPUTS
}
