// Scalar instructions the compiler rarely or never emits, in inline assembly: lane-mask ALU, SGPR indexing, fork and
// join, MODE's rounding and denormal fields, hardware registers, scalar scratch and wrapping atomics, GFX12's scalar
// float. Every kernel is (unsigned* out, const unsigned* a, const unsigned* b, int n) and runs as one wave;
// tests/integration/hip_scalar.rs checks them against the CPU.
#include <hip/hip_runtime.h>

#define KERNEL extern "C" __global__ void
#define ARGS unsigned* out, const unsigned* a, const unsigned* b, int n
#define U(x) ((unsigned)__builtin_amdgcn_readfirstlane(x))
typedef unsigned long long u64;

// For each pair (a[k], b[k]) = (x, y), out[48 k + ...]: 0 s_wqm_b32 x, 1 its SCC, 2-3 s_wqm_b64 y:x, 4
// s_quadmask_b32 x, 5-6 s_quadmask_b64 y:x, 7-8 s_bitreplicate_b64_b32 x; s20-s23 being y, y + 1, y + 2, y + 3:
// 9 s_movrels_b32 at M0 = x & 3, 10-11 s_movrels_b64 at M0 = 2 (x & 1); s20-s23 being 0: 12-15 them after
// s_movreld_b32 y at M0 = x & 3, 16-19 after s_movreld_b64 y:x at M0 = 2 (x & 1). GFX12: 20 s_pack_hl_b32_b16 x, y;
// 21-24 s20-s23 (0 before) after s_movrelsd_2_b32 s20, s24 with s24-s27 = x, x + 1, x + 2, x + 3 and
// M0 = (x & 3) | (y & 3) << 16. Constant sources, s20-s23 being 0: 25-28 after s_movreld_b32 7 at M0 = x & 3,
// 29-32 after s_movreld_b64 -2 at M0 = 2 (x & 1); GFX12: 33-36 after s_movrelsd_2_b32 s20, 5 with s0 = x and M0
// as above (a constant's code plus the index is past the SGPRs: SGPR 0 is read).
KERNEL lane_masks(ARGS) {
    for (int k = 0; k < n; k++) {
        unsigned x = U(a[k]), y = U(b[k]), r[48] = {};
        u64 xy = (u64)y << 32 | x, w64, q64, b64, m64;
        unsigned i4 = x & 3, i2 = (x & 1) * 2;
        asm volatile("s_wqm_b32 %0, %2\n s_cselect_b32 %1, 1, 0" : "=&s"(r[0]), "=s"(r[1]) : "s"(x) : "scc");
        asm volatile("s_wqm_b64 %0, %1" : "=s"(w64) : "s"(xy) : "scc");
        asm volatile("s_quadmask_b32 %0, %1" : "=s"(r[4]) : "s"(x) : "scc");
        asm volatile("s_quadmask_b64 %0, %1" : "=s"(q64) : "s"(xy) : "scc");
        asm volatile("s_bitreplicate_b64_b32 %0, %1" : "=s"(b64) : "s"(x));
        asm volatile("s_mov_b32 s20, %2\n s_add_u32 s21, %2, 1\n s_add_u32 s22, %2, 2\n s_add_u32 s23, %2, 3\n"
                     "s_mov_b32 m0, %3\n s_movrels_b32 %0, s20\n s_mov_b32 m0, %4\n s_movrels_b64 %1, s[20:21]"
                     : "=&s"(r[9]), "=&s"(m64)
                     : "s"(y), "s"(i4), "s"(i2)
                     : "s20", "s21", "s22", "s23", "scc");
        asm volatile("s_mov_b64 s[20:21], 0\n s_mov_b64 s[22:23], 0\n s_mov_b32 m0, %4\n s_movreld_b32 s20, %5\n"
                     "s_mov_b32 %0, s20\n s_mov_b32 %1, s21\n s_mov_b32 %2, s22\n s_mov_b32 %3, s23"
                     : "=&s"(r[12]), "=&s"(r[13]), "=&s"(r[14]), "=&s"(r[15])
                     : "s"(i4), "s"(y)
                     : "s20", "s21", "s22", "s23");
        asm volatile("s_mov_b64 s[20:21], 0\n s_mov_b64 s[22:23], 0\n s_mov_b32 m0, %4\n s_movreld_b64 s[20:21], %5\n"
                     "s_mov_b32 %0, s20\n s_mov_b32 %1, s21\n s_mov_b32 %2, s22\n s_mov_b32 %3, s23"
                     : "=&s"(r[16]), "=&s"(r[17]), "=&s"(r[18]), "=&s"(r[19])
                     : "s"(i2), "s"(xy)
                     : "s20", "s21", "s22", "s23");
        asm volatile("s_mov_b64 s[20:21], 0\n s_mov_b64 s[22:23], 0\n s_mov_b32 m0, %4\n s_movreld_b32 s20, 7\n"
                     "s_mov_b32 %0, s20\n s_mov_b32 %1, s21\n s_mov_b32 %2, s22\n s_mov_b32 %3, s23"
                     : "=&s"(r[25]), "=&s"(r[26]), "=&s"(r[27]), "=&s"(r[28])
                     : "s"(i4)
                     : "s20", "s21", "s22", "s23");
        asm volatile("s_mov_b64 s[20:21], 0\n s_mov_b64 s[22:23], 0\n s_mov_b32 m0, %4\n s_movreld_b64 s[20:21], -2\n"
                     "s_mov_b32 %0, s20\n s_mov_b32 %1, s21\n s_mov_b32 %2, s22\n s_mov_b32 %3, s23"
                     : "=&s"(r[29]), "=&s"(r[30]), "=&s"(r[31]), "=&s"(r[32])
                     : "s"(i2)
                     : "s20", "s21", "s22", "s23");
#ifdef __GFX12__
        asm volatile("s_mov_b64 s[20:21], 0\n s_mov_b64 s[22:23], 0\n s_mov_b32 s0, %4\n s_mov_b32 m0, %5\n"
                     "s_movrelsd_2_b32 s20, 5\n"
                     "s_mov_b32 %0, s20\n s_mov_b32 %1, s21\n s_mov_b32 %2, s22\n s_mov_b32 %3, s23"
                     : "=&s"(r[33]), "=&s"(r[34]), "=&s"(r[35]), "=&s"(r[36])
                     : "s"(x), "s"(i4 | (y & 3) << 16)
                     : "s0", "s20", "s21", "s22", "s23");
        asm volatile("s_pack_hl_b32_b16 %0, %1, %2" : "=s"(r[20]) : "s"(x), "s"(y));
        asm volatile("s_mov_b64 s[20:21], 0\n s_mov_b64 s[22:23], 0\n s_mov_b32 s24, %4\n s_add_co_u32 s25, %4, 1\n"
                     "s_add_co_u32 s26, %4, 2\n s_add_co_u32 s27, %4, 3\n s_mov_b32 m0, %5\n s_movrelsd_2_b32 s20, s24\n"
                     "s_mov_b32 %0, s20\n s_mov_b32 %1, s21\n s_mov_b32 %2, s22\n s_mov_b32 %3, s23"
                     : "=&s"(r[21]), "=&s"(r[22]), "=&s"(r[23]), "=&s"(r[24])
                     : "s"(x), "s"(i4 | (y & 3) << 16)
                     : "s20", "s21", "s22", "s23", "s24", "s25", "s26", "s27", "scc");
#endif
        r[2] = w64, r[3] = w64 >> 32, r[5] = q64, r[6] = q64 >> 32, r[7] = b64, r[8] = b64 >> 32;
        r[10] = m64, r[11] = m64 >> 32;
        if (threadIdx.x == 0)
            for (int j = 0; j < 48; j++) out[48 * k + j] = r[j];
    }
}

// MODE's rounding and denormal fields, lane l of L with x = a[l], y = a[L + l] (floats): out[j L + l] for j = 0-3
// v_add_f32 x, y with MODE.FP_ROUND[1:0] = j (round to nearest even, up, down, toward zero); 4-7 v_mul_f32 x, y
// likewise; 8 v_add_f32 with the rounding b[0] & 3 from a register; 9 v_mul_f32 x, y with f32 denormals flushed
// (MODE[5:4] = 0); 10 v_mul_f32 x, y with MODE[5:4] = b[1] & 3 from a register; 11 MODE[7:0] as s_getreg reads it
// after s_setreg_b32 of b[2] & 0xff; 12 v_cvt_f16_f32 x with the f16 rounding (MODE[3:2]) toward zero; 13 x + y
// with MODE.FP_ROUND[1:0] = 3, in a loop of b[3] rounds whose other half sets it to nearest, then left as the
// loop's last round has it. GFX9: 14-15 v_add_f64 (double) x + y * 2^-40 toward zero (MODE[3:2] = 3); 16 TRAPSTS
// as read after s_setreg_imm32_b32 0x1ff into it, 18 as read after a v_clrexcp next. 17: MODE[7:0] at the start.
KERNEL modes(ARGS) {
    int l = threadIdx.x, L = blockDim.x;
    float x = __uint_as_float(a[l]), y = __uint_as_float(a[L + l]), r;
    unsigned save;
    asm volatile("s_getreg_b32 %0, hwreg(1, 0, 8)" : "=s"(save));
    out[17 * L + l] = save;
#define ROUNDED(op, mode, j)                                                                                          \
    asm volatile("s_setreg_imm32_b32 hwreg(1, 0, 2), " #mode "\n " op " %0, %1, %2\n s_setreg_b32 hwreg(1, 0, 8), %3" \
                 : "=v"(r) : "v"(x), "v"(y), "s"(save));                                                              \
    out[j * L + l] = __float_as_uint(r);
    ROUNDED("v_add_f32", 0, 0) ROUNDED("v_add_f32", 1, 1) ROUNDED("v_add_f32", 2, 2) ROUNDED("v_add_f32", 3, 3)
    ROUNDED("v_mul_f32", 0, 4) ROUNDED("v_mul_f32", 1, 5) ROUNDED("v_mul_f32", 2, 6) ROUNDED("v_mul_f32", 3, 7)
    unsigned m = U(b[0]) & 3, d = U(b[1]) & 3, all = U(b[2]) & 0xff, rounds = U(b[3]), got;
    asm volatile("s_setreg_b32 hwreg(1, 0, 2), %3\n v_add_f32 %0, %1, %2\n s_setreg_b32 hwreg(1, 0, 8), %4"
                 : "=v"(r) : "v"(x), "v"(y), "s"(m), "s"(save));
    out[8 * L + l] = __float_as_uint(r);
    asm volatile("s_setreg_imm32_b32 hwreg(1, 4, 2), 0\n v_mul_f32 %0, %1, %2\n s_setreg_b32 hwreg(1, 0, 8), %3"
                 : "=v"(r) : "v"(x), "v"(y), "s"(save));
    out[9 * L + l] = __float_as_uint(r);
    asm volatile("s_setreg_b32 hwreg(1, 4, 2), %3\n v_mul_f32 %0, %1, %2\n s_setreg_b32 hwreg(1, 0, 8), %4"
                 : "=v"(r) : "v"(x), "v"(y), "s"(d), "s"(save));
    out[10 * L + l] = __float_as_uint(r);
    asm volatile("s_setreg_b32 hwreg(1, 0, 8), %1\n s_getreg_b32 %0, hwreg(1, 0, 8)\n s_setreg_b32 hwreg(1, 0, 8), %2"
                 : "=&s"(got) : "s"(all), "s"(save));
    out[11 * L + l] = got;
    unsigned h;
    asm volatile("s_setreg_imm32_b32 hwreg(1, 2, 2), 3\n v_cvt_f16_f32 %0, %1\n s_setreg_b32 hwreg(1, 0, 8), %2"
                 : "=v"(h) : "v"(x), "s"(save));
    out[12 * L + l] = h & 0xffff;
    // MODE differs between the loop's two ways into the add.
    asm volatile("s_mov_b32 s20, %3\n"
                 "1: s_cmp_eq_u32 s20, 0\n s_cbranch_scc1 2f\n"
                 "s_setreg_imm32_b32 hwreg(1, 0, 2), 3\n s_add_u32 s20, s20, -1\n s_cmp_eq_u32 s20, 0\n s_cbranch_scc1 2f\n"
                 "s_setreg_imm32_b32 hwreg(1, 0, 2), 0\n s_add_u32 s20, s20, -1\n s_branch 1b\n"
                 "2: v_add_f32 %0, %1, %2\n s_setreg_b32 hwreg(1, 0, 8), %4"
                 : "=v"(r) : "v"(x), "v"(y), "s"(rounds), "s"(save) : "s20", "scc");
    out[13 * L + l] = __float_as_uint(r);
#ifdef __GFX9__
    double dx = x, dy = (double)y * 0x1p-40, dr;
    asm volatile("s_setreg_imm32_b32 hwreg(1, 2, 2), 3\n v_add_f64 %0, %1, %2\n s_setreg_b32 hwreg(1, 0, 8), %3"
                 : "=v"(dr) : "v"(dx), "v"(dy), "s"(save));
    out[14 * L + l] = (unsigned)__double_as_longlong(dr);
    out[15 * L + l] = (unsigned)(__double_as_longlong(dr) >> 32);
    asm volatile("s_setreg_imm32_b32 hwreg(HW_REG_TRAPSTS, 0, 9), 0x1ff\n s_getreg_b32 %0, hwreg(HW_REG_TRAPSTS, 0, 9)"
                 : "=s"(got));
    out[16 * L + l] = got;
    asm volatile("v_clrexcp\n s_getreg_b32 %0, hwreg(HW_REG_TRAPSTS, 0, 9)" : "=s"(got));
    out[18 * L + l] = got;
#endif
}

#ifdef __GFX9__
// Fork and join, one wave of 64 lanes, v = a[l]: for k < 4, with the mask b[2k + 1]:b[2k], out[64 k + l] = v + 100
// for a lane in the mask, 3 v for the others (s_cbranch_i_fork for k even, s_cbranch_g_fork for k odd), and
// out[256 + k] = MODE.CSP after the join (as before). out[260 + l]: s_set_gpr_idx_on (DST) at 1, then
// s_set_gpr_idx_idx to b[8] & 3 and s_set_gpr_idx_mode to SRC0: v_mov_b32 of v40 reads v[40 + (b[8] & 3)], v40-v43
// being v + 0-3. out[324 + l]: 7, unless s_rfe_b64 to a label past the write of 9 did not jump; out[388 + l] likewise
// past an s_cbranch_cdbguser (not taken: 7) and an s_setkill 0, s_sethalt 0 and s_sleep 1 in between.
// out[452 + l]: v + 3, from s_set_gpr_idx_on with the constant index 3 (SRC0).
KERNEL control_gfx950(ARGS) {
    int l = threadIdx.x;
    unsigned v = a[l];
    for (int k = 0; k < 4; k++) {
        u64 mask = (u64)U(b[2 * k + 1]) << 32 | U(b[2 * k]);
        unsigned r = v, csp, after;
        if (k % 2 == 0)
            asm volatile("s_getreg_b32 %1, hwreg(HW_REG_MODE, 29, 3)\n s_mov_b64 s[40:41], exec\n"
                         "s_cbranch_i_fork %3, 1f\n"
                         "v_mul_lo_u32 %0, %0, 3\n s_cbranch_join %1\n s_branch 2f\n"
                         "1: v_add_u32 %0, 100, %0\n s_cbranch_join %1\n"
                         "2: s_mov_b64 exec, s[40:41]\n s_getreg_b32 %2, hwreg(HW_REG_MODE, 29, 3)"
                         : "+v"(r), "=&s"(csp), "=&s"(after)
                         : "s"(mask)
                         : "s0", "s1", "s2", "s3", "s4", "s5", "s6", "s7", "s40", "s41", "scc");
        else
            asm volatile("s_getreg_b32 %1, hwreg(HW_REG_MODE, 29, 3)\n s_mov_b64 s[40:41], exec\n"
                         "s_getpc_b64 s[42:43]\n3: s_add_u32 s42, s42, 1f-3b\n s_addc_u32 s43, s43, 0\n"
                         "s_cbranch_g_fork %3, s[42:43]\n"
                         "v_mul_lo_u32 %0, %0, 3\n s_cbranch_join %1\n s_branch 2f\n"
                         "1: v_add_u32 %0, 100, %0\n s_cbranch_join %1\n"
                         "2: s_mov_b64 exec, s[40:41]\n s_getreg_b32 %2, hwreg(HW_REG_MODE, 29, 3)"
                         : "+v"(r), "=&s"(csp), "=&s"(after)
                         : "s"(mask)
                         : "s0", "s1", "s2", "s3", "s4", "s5", "s6", "s7", "s40", "s41", "s42", "s43", "scc");
        out[64 * k + l] = r;
        if (l == 0) out[256 + k] = after == csp ? after : 0xbad;
    }
    unsigned g, idx = U(b[8]) & 3, one = 1;
    asm volatile("v_mov_b32 v40, %1\n v_add_u32 v41, 1, %1\n v_add_u32 v42, 2, %1\n v_add_u32 v43, 3, %1\n"
                 "s_set_gpr_idx_on %2, gpr_idx(DST)\n s_set_gpr_idx_idx %3\n s_set_gpr_idx_mode gpr_idx(SRC0)\n"
                 "v_mov_b32 %0, v40\n s_set_gpr_idx_off"
                 : "=&v"(g) : "v"(v), "s"(one), "s"(idx) : "v40", "v41", "v42", "v43");
    out[260 + l] = g;
    asm volatile("v_mov_b32 v40, %1\n v_add_u32 v41, 1, %1\n v_add_u32 v42, 2, %1\n v_add_u32 v43, 3, %1\n"
                 "s_set_gpr_idx_on 3, gpr_idx(SRC0)\n v_mov_b32 %0, v40\n s_set_gpr_idx_off"
                 : "=&v"(g) : "v"(v) : "v40", "v41", "v42", "v43");
    out[452 + l] = g;
    unsigned t = 7;
    asm volatile("s_getpc_b64 s[42:43]\n3: s_add_u32 s42, s42, 1f-3b\n s_addc_u32 s43, s43, 0\n"
                 "s_rfe_b64 s[42:43]\n v_mov_b32 %0, 9\n1:"
                 : "+v"(t) : : "s42", "s43", "scc");
    out[324 + l] = t;
    t = 7;
    asm volatile("s_setkill 0\n s_sethalt 0\n s_sleep 1\n s_cbranch_cdbguser 1f\n s_branch 2f\n1: v_mov_b32 %0, 9\n2:"
                 : "+v"(t));
    out[388 + l] = t;
}

// The wave's scratch from scalar instructions, lane l: its private dwords 0-3 being 1000 l + 0-3, after
// s_scratch_store_dwordx4 of b[0..4] at 4 b[4] (lanes b[4] to b[4] + 3's dword 0) and s_scratch_store_dword b[5] at
// 256 + 4 b[6] (lane b[6]'s dword 1), out[4 l + j] = its dword j; out[256 + 0-3] then s_scratch_load_dwordx4 at
// 512 + 4 b[7] + 64 (SOFFSET 1) and out[260 + 0-1] s_scratch_load_dwordx2 at 768 + 4 b[7].
KERNEL scratch_gfx950(ARGS) {
    int l = threadIdx.x;
    unsigned w[4];
    unsigned at = U(b[4]) * 4, one = U(b[6]) * 4 + 256, from = U(b[7]) * 4, b5 = U(b[5]);
    unsigned p0 = U(b[0]), p1 = U(b[1]), p2 = U(b[2]), p3 = U(b[3]);
    unsigned l4[4], l2[2];
    asm volatile("v_add_u32 v40, %4, 0\n v_add_u32 v41, %4, 1\n v_add_u32 v42, %4, 2\n v_add_u32 v43, %4, 3\n"
                 "scratch_store_dwordx4 off, v[40:43], off\n s_waitcnt vmcnt(0)\n"
                 "s_mov_b32 s20, %5\n s_mov_b32 s21, %6\n s_mov_b32 s22, %7\n s_mov_b32 s23, %8\n"
                 "s_mov_b32 s24, %9\n s_mov_b32 s25, 0\n s_scratch_store_dwordx4 s[20:23], s[24:25], 0\n"
                 "s_mov_b32 s24, %10\n s_mov_b32 s26, %11\n s_scratch_store_dword s26, s[24:25], 0\n s_waitcnt lgkmcnt(0)\n"
                 "scratch_load_dwordx4 v[40:43], off, off\n s_waitcnt vmcnt(0)\n"
                 "v_mov_b32 %0, v40\n v_mov_b32 %1, v41\n v_mov_b32 %2, v42\n v_mov_b32 %3, v43"
                 : "=&v"(w[0]), "=&v"(w[1]), "=&v"(w[2]), "=&v"(w[3])
                 : "v"(1000 * l), "s"(p0), "s"(p1), "s"(p2), "s"(p3), "s"(at), "s"(one), "s"(b5)
                 : "v40", "v41", "v42", "v43", "s20", "s21", "s22", "s23", "s24", "s25", "s26", "memory");
    for (int j = 0; j < 4; j++) out[4 * l + j] = w[j];
    // Lanes' dwords 2 and 3 are 1000 l + 2, 3 still.
    asm volatile("s_add_u32 s24, %6, 0x200\n s_mov_b32 s25, 0\n s_mov_b32 s26, 1\n"
                 "s_scratch_load_dwordx4 s[20:23], s[24:25], s26\n s_sub_u32 s24, s24, 0x200\n"
                 "s_scratch_load_dwordx2 s[28:29], s[24:25], 0x300\n s_waitcnt lgkmcnt(0)\n"
                 "s_mov_b32 %0, s20\n s_mov_b32 %1, s21\n s_mov_b32 %2, s22\n s_mov_b32 %3, s23\n"
                 "s_mov_b32 %4, s28\n s_mov_b32 %5, s29"
                 : "=&s"(l4[0]), "=&s"(l4[1]), "=&s"(l4[2]), "=&s"(l4[3]), "=&s"(l2[0]), "=&s"(l2[1])
                 : "s"(from)
                 : "s20", "s21", "s22", "s23", "s24", "s25", "s26", "s28", "s29", "scc", "memory");
    if (l == 0) {
        for (int j = 0; j < 4; j++) out[256 + j] = l4[j];
        out[260] = l2[0], out[261] = l2[1];
    }
}

// GPR indexing switched on by s_setreg_b32 of MODE.GPR_IDX_EN from an SGPR, one wave of 64 lanes: for each case
// c < 4 with e = b[2c] & 1 and M0 = b[2c + 1] (index in bits 7:0, operands in 15:12: 1 src0, 8 the destination),
// v40-v47 being 100 l + 0-7, `v_mov_b32 v40, v41` with M0 written before the setreg; out[(24 c + k) 64 + l] is
// v[40 + k] after it, then for k 8-15 the same with indexing on from s_setreg_imm32_b32 and M0 written after, for
// k 16-23 with the setreg followed by an immediate one turning indexing off, which a branch skips when c is odd.
KERNEL gpr_index_gfx950(ARGS) {
    int l = threadIdx.x;
    for (int c = 0; c < 4; c++) {
        unsigned en = U(b[2 * c]) & 1, m = U(b[2 * c + 1]), r[24], odd = c & 1;
#define INIT                                                                                                          \
    "v_mov_b32 v40, %8\n v_add_u32 v41, 1, %8\n v_add_u32 v42, 2, %8\n v_add_u32 v43, 3, %8\n"                        \
    "v_add_u32 v44, 4, %8\n v_add_u32 v45, 5, %8\n v_add_u32 v46, 6, %8\n v_add_u32 v47, 7, %8\n"
#define READ "v_mov_b32 %0, v40\n v_mov_b32 %1, v41\n v_mov_b32 %2, v42\n v_mov_b32 %3, v43\n" \
             "v_mov_b32 %4, v44\n v_mov_b32 %5, v45\n v_mov_b32 %6, v46\n v_mov_b32 %7, v47"
#define OUTS(o) "=&v"(r[o]), "=&v"(r[o + 1]), "=&v"(r[o + 2]), "=&v"(r[o + 3]), "=&v"(r[o + 4]), "=&v"(r[o + 5]), \
                "=&v"(r[o + 6]), "=&v"(r[o + 7])
#define CLOBBERS "v40", "v41", "v42", "v43", "v44", "v45", "v46", "v47"
        asm volatile(INIT "s_mov_b32 m0, %10\n s_setreg_b32 hwreg(HW_REG_MODE, 27, 1), %9\n v_mov_b32 v40, v41\n"
                     "s_setreg_imm32_b32 hwreg(HW_REG_MODE, 27, 1), 0\n" READ
                     : OUTS(0) : "v"(100 * l), "s"(en), "s"(m) : CLOBBERS);
        asm volatile(INIT "s_setreg_imm32_b32 hwreg(HW_REG_MODE, 27, 1), 1\n s_mov_b32 m0, %10\n v_mov_b32 v40, v41\n"
                     "s_set_gpr_idx_off\n" READ
                     : OUTS(8) : "v"(100 * l), "s"(en), "s"(m) : CLOBBERS);
        // On from a register, then off from an immediate on the way only when c is even.
        asm volatile(INIT "s_mov_b32 m0, %10\n s_setreg_b32 hwreg(HW_REG_MODE, 27, 1), %9\n s_cmp_eq_u32 %11, 1\n"
                     "s_cbranch_scc1 1f\n s_setreg_imm32_b32 hwreg(HW_REG_MODE, 27, 1), 0\n1: v_mov_b32 v40, v41\n"
                     "s_setreg_imm32_b32 hwreg(HW_REG_MODE, 27, 1), 0\n" READ
                     : OUTS(16) : "v"(100 * l), "s"(en), "s"(m), "s"(odd) : CLOBBERS, "scc");
        for (int k = 0; k < 24; k++) out[(24 * c + k) * 64 + l] = r[k];
    }
}

// A full MODE save and restore from a register (it may switch GPR indexing) around an MFMA and an FP8 conversion,
// one wave: out[4 l + r] D's register r of v_mfma_f32_16x16x4_f32 with A = a[l], B = b[l], C = a[64 + 4 l + r]
// (floats); out[256 + 2 l + 0-1] v_cvt_pk_f32_fp8 of a[320 + l]'s low two bytes.
typedef float f4v __attribute__((ext_vector_type(4)));
typedef float f2v __attribute__((ext_vector_type(2)));
KERNEL mode_restore_gfx950(ARGS) {
    int l = threadIdx.x;
    unsigned save;
    asm volatile("s_getreg_b32 %0, hwreg(HW_REG_MODE)" : "=s"(save));
    f4v c = {__uint_as_float(a[64 + 4 * l]), __uint_as_float(a[65 + 4 * l]), __uint_as_float(a[66 + 4 * l]),
             __uint_as_float(a[67 + 4 * l])};
    f4v d = __builtin_amdgcn_mfma_f32_16x16x4f32(__uint_as_float(a[l]), __uint_as_float(b[l]), c, 0, 0, 0);
    f2v f = __builtin_amdgcn_cvt_pk_f32_fp8((int)a[320 + l], false);
    asm volatile("s_setreg_b32 hwreg(HW_REG_MODE), %0" : : "s"(save));
    for (int r = 0; r < 4; r++) out[4 * l + r] = __float_as_uint(d[r]);
    out[256 + 2 * l] = __float_as_uint(f[0]);
    out[257 + 2 * l] = __float_as_uint(f[1]);
}

// 64-bit wrapping scalar atomics on out[0..8] (4 counters, a[0..8] before): for k < n, with s = b[2k + 1]:b[2k] and
// c = k % 4, s_atomic_inc_x2 (k % 8 < 4) or s_atomic_dec_x2 of counter c by s, glc, out[8 + 2k..] the value
// returned; then s_buffer_atomic_inc_x2 / dec_x2 of counter 3 by 5 through a buffer resource, out[8 + 2n..] the
// returned values, and s_atc_probe, s_atc_probe_buffer, s_dcache_discard and s_dcache_discard_x2 in between.
KERNEL atomics_gfx950(ARGS) {
    int l = threadIdx.x;
    if (l < 8) out[l] = a[l];
    __syncthreads();
    for (int k = 0; k < n; k++) {
        u64 s = (u64)U(b[2 * k + 1]) << 32 | U(b[2 * k]), r;
        u64 p = (u64)(out + 2 * (k % 4));
        if (k % 8 < 4)
            asm volatile("s_mov_b64 %0, %1\n s_atomic_inc_x2 %0, %2, 0 glc\n s_waitcnt lgkmcnt(0)"
                         : "=&s"(r) : "s"(s), "s"(p) : "memory");
        else
            asm volatile("s_mov_b64 %0, %1\n s_atomic_dec_x2 %0, %2, 0 glc\n s_waitcnt lgkmcnt(0)"
                         : "=&s"(r) : "s"(s), "s"(p) : "memory");
        if (l == 0) out[8 + 2 * k] = r, out[9 + 2 * k] = r >> 32;
    }
    __amdgpu_buffer_rsrc_t rs = __builtin_amdgcn_make_buffer_rsrc((void*)out, 0, 64, 0x00027000);
    u64 r1, r2, five = 5;
    asm volatile("s_mov_b64 %0, %3\n s_buffer_atomic_inc_x2 %0, %2, 24 glc\n s_waitcnt lgkmcnt(0)\n"
                 "s_atc_probe 0, %4, 0\n s_atc_probe_buffer 0, %2, 0\n s_dcache_discard %4, 0\n"
                 "s_dcache_discard_x2 %4, 0\n"
                 "s_mov_b64 %1, %3\n s_buffer_atomic_dec_x2 %1, %2, 24 glc\n s_waitcnt lgkmcnt(0)"
                 : "=&s"(r1), "=&s"(r2) : "s"(rs), "s"(five), "s"((u64)out) : "memory");
    if (l == 0) out[8 + 2 * n] = r1, out[9 + 2 * n] = r1 >> 32, out[10 + 2 * n] = r2, out[11 + 2 * n] = r2 >> 32;
}
#endif

#ifdef __GFX12__
#define F16OP(op, x, y)                                                                                               \
    ({                                                                                                                \
        unsigned _r;                                                                                                  \
        asm volatile(op " %0, %1, %2" : "=s"(_r) : "s"(x), "s"(y));                                                   \
        _r;                                                                                                           \
    })
#define F16UN(op, x)                                                                                                  \
    ({                                                                                                                \
        unsigned _r;                                                                                                  \
        asm volatile(op " %0, %1" : "=s"(_r) : "s"(x));                                                               \
        _r;                                                                                                           \
    })
#define CMP(op, x, y)                                                                                                 \
    ({                                                                                                                \
        unsigned _r;                                                                                                  \
        asm volatile("s_cmp_" op " %1, %2\n s_cselect_b32 %0, 1, 0" : "=s"(_r) : "s"(x), "s"(y) : "scc");            \
        _r;                                                                                                           \
    })

// Scalar float, for each k < n / 2 with h = a[k], g = b[k] (two f16s each, the low ones the operands) and the
// f32s x = a[n / 2 + k], y = b[n / 2 + k], out[32 k + ...]: 0 s_add_f16 h, g, 1 s_sub_f16, 2 s_mul_f16, 3 s_fmac_f16 (onto g's
// high half), 4 s_min_num_f16, 5 s_max_num_f16, 6 s_minimum_f16, 7 s_maximum_f16, 8 s_minimum_f32 x, y, 9
// s_maximum_f32, 10 s_cvt_f16_f32 x, 11 s_cvt_f32_f16 h, 12 s_cvt_hi_f32_f16 h, 13 s_cvt_pk_rtz_f16_f32 x, y,
// 14-17 s_ceil, s_floor, s_trunc, s_rndne_f16 h, 18 the f16 compares lt eq le gt lg ge o u nge nlg ngt nle neq nlt
// of h, g as bits 0-13, 19 the f32 compares o u nge nlg ngt nle nlt of x, y as bits 0-6.
KERNEL float_gfx1250(ARGS) {
    for (int k = 0; k < n / 2; k++) {
        unsigned h = U(a[k]), g = U(b[k]), x = U(a[n / 2 + k]), y = U(b[n / 2 + k]), r[32] = {};
        r[0] = F16OP("s_add_f16", h, g);
        r[1] = F16OP("s_sub_f16", h, g);
        r[2] = F16OP("s_mul_f16", h, g);
        r[3] = g >> 16;
        asm volatile("s_fmac_f16 %0, %1, %2" : "+s"(r[3]) : "s"(h), "s"(g));
        r[4] = F16OP("s_min_num_f16", h, g);
        r[5] = F16OP("s_max_num_f16", h, g);
        r[6] = F16OP("s_minimum_f16", h, g);
        r[7] = F16OP("s_maximum_f16", h, g);
        r[8] = F16OP("s_minimum_f32", x, y);
        r[9] = F16OP("s_maximum_f32", x, y);
        r[10] = F16UN("s_cvt_f16_f32", x);
        r[11] = F16UN("s_cvt_f32_f16", h);
        r[12] = F16UN("s_cvt_hi_f32_f16", h);
        r[13] = F16OP("s_cvt_pk_rtz_f16_f32", x, y);
        r[14] = F16UN("s_ceil_f16", h);
        r[15] = F16UN("s_floor_f16", h);
        r[16] = F16UN("s_trunc_f16", h);
        r[17] = F16UN("s_rndne_f16", h);
        r[18] = CMP("lt_f16", h, g) | CMP("eq_f16", h, g) << 1 | CMP("le_f16", h, g) << 2 |
                CMP("gt_f16", h, g) << 3 | CMP("lg_f16", h, g) << 4 | CMP("ge_f16", h, g) << 5 |
                CMP("o_f16", h, g) << 6 | CMP("u_f16", h, g) << 7 | CMP("nge_f16", h, g) << 8 |
                CMP("nlg_f16", h, g) << 9 | CMP("ngt_f16", h, g) << 10 | CMP("nle_f16", h, g) << 11 |
                CMP("neq_f16", h, g) << 12 | CMP("nlt_f16", h, g) << 13;
        r[19] = CMP("o_f32", x, y) | CMP("u_f32", x, y) << 1 | CMP("nge_f32", x, y) << 2 | CMP("nlg_f32", x, y) << 3 |
                CMP("ngt_f32", x, y) << 4 | CMP("nle_f32", x, y) << 5 | CMP("nlt_f32", x, y) << 6;
        if (threadIdx.x == 0)
            for (int j = 0; j < 32; j++) out[32 * k + j] = r[j];
    }
}

// VGPR MSBs from an SGPR (s_setreg_b32 of MODE[19:12]), one wave: v1, v257, v513, v769 being 11, 22, 33, 44 plus
// 1000 l (set with s_set_vgpr_msb), for each case c < 4 with q = b[c] & 3: out[8 c + 0] `v_mov_b32 %0, v1` with
// the src0 field q (MODE[15:14]), then after `v_mov_b32 v2, 55 + 1000 l` with the destination field q (MODE[13:12]),
// out[8 c + 1-4] v2, v258, v514, v770 (0 before); out[8 c + 5] v1 read with src0 field 1 (s_set_vgpr_msb), or q
// if c is even, when a branch skips (c odd) or takes the register write; out[8 c + 6] MODE[19:12] after
// s_set_vgpr_msb 0x41. Lane l's words at out[32 l + ...].
KERNEL vgpr_msb_gfx1250(ARGS) {
    int l = threadIdx.x;
    unsigned base = 1000 * l;
    for (int c = 0; c < 4; c++) {
        unsigned q = U(b[c]) & 3, r[7];
        asm volatile("v_add_nc_u32 v1, 11, %6\n s_set_vgpr_msb 0x40\n v_add_nc_u32 v1, 22, %6\n s_set_vgpr_msb 0x80\n"
                     "v_add_nc_u32 v1, 33, %6\n s_set_vgpr_msb 0xc0\n v_add_nc_u32 v1, 44, %6\n s_set_vgpr_msb 0\n"
                     "v_mov_b32 v2, 0\n s_set_vgpr_msb 0x40\n v_mov_b32 v2, 0\n s_set_vgpr_msb 0x80\n v_mov_b32 v2, 0\n"
                     "s_set_vgpr_msb 0xc0\n v_mov_b32 v2, 0\n s_set_vgpr_msb 0\n"
                     "s_lshl_b32 s20, %5, 2\n s_setreg_b32 hwreg(1, 12, 8), s20\n v_mov_b32 %0, v1\n"
                     "s_setreg_b32 hwreg(1, 12, 8), %5\n v_add_nc_u32 v2, 55, %6\n s_set_vgpr_msb 0\n"
                     "v_mov_b32 %1, v2\n s_set_vgpr_msb 1\n v_mov_b32 %2, v2\n s_set_vgpr_msb 2\n v_mov_b32 %3, v2\n"
                     "s_set_vgpr_msb 3\n v_mov_b32 %4, v2\n s_set_vgpr_msb 0"
                     : "=&v"(r[0]), "=&v"(r[1]), "=&v"(r[2]), "=&v"(r[3]), "=&v"(r[4])
                     : "s"(q), "v"(base)
                     : "s20", "v1", "v2", "scc");
        // A path around the register write: the MSBs s_set_vgpr_msb set stand.
        asm volatile("v_add_nc_u32 v1, 11, %3\n s_set_vgpr_msb 0x40\n v_add_nc_u32 v1, 22, %3\n s_set_vgpr_msb 0x80\n"
                     "v_add_nc_u32 v1, 33, %3\n s_set_vgpr_msb 0xc0\n v_add_nc_u32 v1, 44, %3\n s_set_vgpr_msb 1\n"
                     "s_cmp_eq_u32 %4, 1\n s_cbranch_scc1 1f\n s_setreg_b32 hwreg(1, 14, 2), %2\n"
                     "1: v_mov_b32 %0, v1\n s_set_vgpr_msb 0x41\n s_getreg_b32 %1, hwreg(1, 12, 8)\n s_set_vgpr_msb 0"
                     : "=&v"(r[5]), "=&s"(r[6])
                     : "s"(q), "v"(base), "s"(c & 1)
                     : "v1", "scc");
        for (int k = 0; k < 7; k++) out[32 * l + 8 * c + k] = r[k];
    }
}

// Program control and messages, one wave: out[0] 7 unless s_add_pc_i64 4 did not skip the write of 9 after it;
// out[1] 7 unless s_rfe_i64 to a label past the write of 9 did not jump; out[2] SCC after s_alloc_vgpr; out[3]
// whether s_get_shader_cycles_u64 grew across a loop of n rounds; out[4] whether GET_REALTIME (s_sendmsg_rtn_b64)
// did not go back, out[5] whether its b32 form is the low half's; s_sleep_var, s_monitor_sleep, s_ttracedata_imm,
// s_sethalt 0, s_dcache_inv and s_setreg of read-only and privileged registers (STATE_PRIV,
// PERF_SNAPSHOT_DATA2) in between.
KERNEL control_gfx1250(ARGS) {
    unsigned t = 7, scc, grew, ok;
    asm volatile("s_add_pc_i64 4\n v_mov_b32 %0, 9" : "+v"(t));
    if (threadIdx.x == 0) out[0] = t;
    t = 7;
    asm volatile("s_getpc_b64 s[42:43]\n3: s_add_co_u32 s42, s42, 1f-3b\n s_add_co_ci_u32 s43, s43, 0\n"
                 "s_rfe_i64 s[42:43]\n v_mov_b32 %0, 9\n1:"
                 : "+v"(t) : : "s42", "s43", "scc");
    if (threadIdx.x == 0) out[1] = t;
    asm volatile("s_alloc_vgpr 64\n s_cselect_b32 %0, 1, 0\n s_dcache_inv" : "=s"(scc) : : "scc");
    u64 c0, c1, r0, r1;
    unsigned w;
    asm volatile("s_get_shader_cycles_u64 %0" : "=s"(c0));
    for (int k = 0; k < n; k++) asm volatile("s_sleep_var %0\n s_monitor_sleep 1\n s_ttracedata_imm 0\n s_sethalt 0" : : "s"(k));
    asm volatile("s_setreg_imm32_b32 hwreg(HW_REG_WAVE_STATE_PRIV, 24, 1), 1\n"
                 "s_setreg_b32 hwreg(HW_REG_PERF_SNAPSHOT_DATA2, 0, 1), %0"
                 : : "s"(n));
    asm volatile("s_get_shader_cycles_u64 %0" : "=s"(c1));
    asm volatile("s_sendmsg_rtn_b64 %0, sendmsg(MSG_RTN_GET_REALTIME)\n s_wait_kmcnt 0" : "=s"(r0));
    asm volatile("s_sendmsg_rtn_b32 %0, sendmsg(MSG_RTN_GET_REALTIME)\n s_wait_kmcnt 0" : "=s"(w));
    asm volatile("s_sendmsg_rtn_b64 %0, sendmsg(MSG_RTN_GET_REALTIME)\n s_wait_kmcnt 0" : "=s"(r1));
    grew = c1 > c0;
    ok = r1 >= r0 && r0 > 0;
    unsigned low = (unsigned)(w - (unsigned)r0) <= (unsigned)(r1 - r0);
    if (threadIdx.x == 0) out[2] = scc, out[3] = grew, out[4] = ok, out[5] = low;
}
#endif
