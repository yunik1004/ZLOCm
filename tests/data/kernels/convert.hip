// Low-precision float conversions: stochastic rounding, packs of 8 to 32 small floats, gfx1250's f16 <-> FP8.
// Every kernel is (unsigned* out, const unsigned* a, const unsigned* b, int n): lane i converts values of a near i
// with the seed b[i] and the scale (an f32 whose exponent counts) b[(i + 1) % n]. tests/integration/hip_convert.rs
// checks them against the CPU.
#include <hip/hip_runtime.h>

typedef float f32x2 __attribute__((ext_vector_type(2)));
typedef unsigned u32x2 __attribute__((ext_vector_type(2)));
typedef unsigned u32x3 __attribute__((ext_vector_type(3)));
typedef unsigned u32x4 __attribute__((ext_vector_type(4)));
typedef unsigned u32x6 __attribute__((ext_vector_type(6)));
typedef unsigned u32x8 __attribute__((ext_vector_type(8)));
typedef unsigned u32x16 __attribute__((ext_vector_type(16)));
typedef unsigned u32x32 __attribute__((ext_vector_type(32)));

#define KERNEL extern "C" __global__ void
#define ARGS unsigned* out, const unsigned* a, const unsigned* b, int n

// Lane i's inputs: value k of a (a[(i + 37 k) % n]), its packed halves (value 2j's high half low, value 2j+1's
// high half high), the seed and the scale.
#define LANE_INPUTS                                                                                                \
    int i = blockIdx.x * blockDim.x + threadIdx.x;                                                                 \
    unsigned seed = b[i % n], scale = b[(i + 1) % n];                                                              \
    auto value = [&](int k) { return a[(i + 37 * k) % n]; };                                                       \
    auto halves = [&](int j) { return (value(2 * j) >> 16) | (value(2 * j + 1) & 0xffff0000u); };

template <int N, typename T> __device__ void store(unsigned* o, T v) {
    for (int k = 0; k < N; k++) o[k] = v[k];
}
template <int N> __device__ void store(unsigned* o, unsigned v) { o[0] = v; }

#if defined(__gfx950__)

// Stochastic conversions of one or two values, and scaled FP8/BF8 to one f16: 16 words a lane.
KERNEL sr_one(ARGS) {
    LANE_INPUTS
    unsigned x = value(0), h = halves(0), o[16];
    f32x2 xy = {__uint_as_float(value(0)), __uint_as_float(value(1))};
    for (int k = 0; k < 16; k++) o[k] = 0x5a5a5a5a + k;
    asm volatile(
        "v_cvt_sr_fp8_f32 %0, %16, %18 op_sel:[0,0,1,0]\n"
        "v_cvt_sr_bf8_f32 %1, -%16, %18 op_sel:[0,0,1,1]\n"
        "v_cvt_sr_f16_f32 %2, %16, %18 op_sel:[0,0,1]\n"
        "v_cvt_sr_bf16_f32 %3, %16, %18\n"
        "v_cvt_scalef32_sr_fp8_f32 %4, %16, %18, %19 op_sel:[0,0,0,1]\n"
        "v_cvt_scalef32_sr_bf8_f32 %5, %16, %18, %19\n"
        "v_cvt_scalef32_sr_fp8_f16 %6, %17, %18, %19 op_sel:[1,0,1,1]\n"
        "v_cvt_scalef32_sr_bf8_bf16 %7, %17, %18, %19\n"
        "v_cvt_scalef32_sr_bf8_f16 %8, %17, %18, %19 op_sel:[0,0,1,0]\n"
        "v_cvt_scalef32_sr_fp8_bf16 %9, %17, %18, %19 op_sel:[1,0,0,0]\n"
        "v_cvt_scalef32_sr_pk_fp4_f32 %10, %20, %18, %19 op_sel:[0,0,1,0]\n"
        "v_cvt_scalef32_sr_pk_fp4_f16 %11, %17, %18, %19 op_sel:[0,0,1,1]\n"
        "v_cvt_scalef32_sr_pk_fp4_bf16 %12, %17, %18, %19\n"
        "v_cvt_scalef32_f16_fp8 %13, %16, %19 op_sel:[0,1,1]\n"
        "v_cvt_scalef32_f16_bf8 %14, %16, %19 op_sel:[1,1,0]\n"
        "v_cvt_scalef32_f16_fp8 %15, %16, %19"
        : "+v"(o[0]), "+v"(o[1]), "+v"(o[2]), "+v"(o[3]), "+v"(o[4]), "+v"(o[5]), "+v"(o[6]), "+v"(o[7]),
          "+v"(o[8]), "+v"(o[9]), "+v"(o[10]), "+v"(o[11]), "+v"(o[12]), "+v"(o[13]), "+v"(o[14]), "+v"(o[15])
        : "v"(x), "v"(h), "v"(seed), "v"(scale), "v"(xy));
    for (int k = 0; k < 16; k++) out[16 * i + k] = o[k];
}

// 32 values to FP6/BF6: from f32 (stochastic, and two 16s), f16 and bf16 (to nearest and stochastic). 72 words.
KERNEL pk32_to(ARGS) {
    LANE_INPUTS
    u32x32 v;
    u32x16 lo, hi, hv;
    for (int k = 0; k < 32; k++) v[k] = value(k);
    for (int k = 0; k < 16; k++) lo[k] = v[k], hi[k] = v[16 + k], hv[k] = halves(k);
    u32x6 r[12];
    asm volatile("v_cvt_scalef32_sr_pk32_fp6_f32 %0, %2, %3, %4\n v_cvt_scalef32_sr_pk32_bf6_f32 %1, %2, %3, %4"
                 : "=&v"(r[0]), "=&v"(r[1])
                 : "v"(v), "v"(seed), "v"(scale));
    asm volatile("v_cvt_scalef32_2xpk16_fp6_f32 %0, %2, %3, %4\n v_cvt_scalef32_2xpk16_bf6_f32 %1, %2, %3, %4"
                 : "=&v"(r[2]), "=&v"(r[3])
                 : "v"(lo), "v"(hi), "v"(scale));
    asm volatile(
        "v_cvt_scalef32_pk32_fp6_f16 %0, %4, %5\n v_cvt_scalef32_pk32_bf6_f16 %1, %4, %5\n"
        "v_cvt_scalef32_pk32_fp6_bf16 %2, %4, %5\n v_cvt_scalef32_pk32_bf6_bf16 %3, %4, %5"
        : "=&v"(r[4]), "=&v"(r[5]), "=&v"(r[6]), "=&v"(r[7])
        : "v"(hv), "v"(scale));
    asm volatile(
        "v_cvt_scalef32_sr_pk32_fp6_f16 %0, %4, %5, %6\n v_cvt_scalef32_sr_pk32_bf6_f16 %1, %4, %5, %6\n"
        "v_cvt_scalef32_sr_pk32_fp6_bf16 %2, %4, %5, %6\n v_cvt_scalef32_sr_pk32_bf6_bf16 %3, %4, %5, %6"
        : "=&v"(r[8]), "=&v"(r[9]), "=&v"(r[10]), "=&v"(r[11])
        : "v"(hv), "v"(seed), "v"(scale));
    for (int k = 0; k < 12; k++) store<6>(out + 72 * i + 6 * k, r[k]);
}

// 32 FP6/BF6 (the bits of values 0-5) to f32, f16 and bf16: 128 words.
KERNEL pk32_from(ARGS) {
    LANE_INPUTS
    u32x6 w;
    for (int k = 0; k < 6; k++) w[k] = value(k);
    u32x32 f0, f1;
    u32x16 h[4];
    asm volatile("v_cvt_scalef32_pk32_f32_fp6 %0, %2, %3\n v_cvt_scalef32_pk32_f32_bf6 %1, %2, %3"
                 : "=&v"(f0), "=&v"(f1)
                 : "v"(w), "v"(scale));
    asm volatile(
        "v_cvt_scalef32_pk32_f16_fp6 %0, %4, %5\n v_cvt_scalef32_pk32_bf16_fp6 %1, %4, %5\n"
        "v_cvt_scalef32_pk32_f16_bf6 %2, %4, %5\n v_cvt_scalef32_pk32_bf16_bf6 %3, %4, %5"
        : "=&v"(h[0]), "=&v"(h[1]), "=&v"(h[2]), "=&v"(h[3])
        : "v"(w), "v"(scale));
    store<32>(out + 128 * i, f0);
    store<32>(out + 128 * i + 32, f1);
    for (int k = 0; k < 4; k++) store<16>(out + 128 * i + 64 + 16 * k, h[k]);
}

// gfx950's RNE scaled FP4 pairs (NaN and a NaN scale included): 3 words.
KERNEL fp4_rne(ARGS) {
    LANE_INPUTS
    unsigned o[3];
    for (int k = 0; k < 3; k++) o[k] = 0x5a5a5a5a + k;
    asm volatile(
        "v_cvt_scalef32_pk_fp4_f32 %0, %3, %4, %6 op_sel:[0,0,1,0]\n"
        "v_cvt_scalef32_pk_fp4_f16 %1, %5, %6 op_sel:[0,0,0,1]\n"
        "v_cvt_scalef32_pk_fp4_bf16 %2, %5, %6 op_sel:[0,0,1,1]"
        : "+v"(o[0]), "+v"(o[1]), "+v"(o[2])
        : "v"(value(0)), "v"(value(1)), "v"(halves(0)), "v"(scale));
    for (int k = 0; k < 3; k++) out[3 * i + k] = o[k];
}

// DPP forms, every lane active: 8 words. v_cvt_pk_f32_bf8 with quad_perm, which llvm-mc refuses ("DP ALU dpp only
// supports row_newbcast"), is written as its encoding: v41:v42 from v40 quad_perm:[3,2,1,0] row_mask:0x5
// bound_ctrl:1.
KERNEL dpp(ARGS) {
    LANE_INPUTS
    unsigned x = value(0), o[8];
    for (int k = 0; k < 8; k++) o[k] = 0x5a5a5a5a + k;
    u32x2 p = {o[2], o[3]};
    asm volatile(
        "s_nop 1\n"
        "v_cvt_f32_fp8_dpp %0, %3 quad_perm:[1,0,3,2] row_mask:0xf bank_mask:0xf\n"
        "v_cvt_f32_bf8_dpp %1, %3 row_shr:1 row_mask:0xf bank_mask:0xf\n"
        "v_cvt_pk_f32_fp8_dpp %2, %3 row_newbcast:3 row_mask:0xf bank_mask:0xf"
        : "+v"(o[0]), "+v"(o[1]), "+v"(p)
        : "v"(x));
    asm volatile(
        "v_mov_b32 v40, %2\n v_mov_b32 v41, %0\n v_mov_b32 v42, %1\n s_nop 1\n"
        ".long 0x7e52aefa, 0x5f081b28\n"
        "v_mov_b32 %0, v41\n v_mov_b32 %1, v42"
        : "+v"(o[4]), "+v"(o[5])
        : "v"(x)
        : "v40", "v41", "v42");
    o[2] = p[0], o[3] = p[1];
    for (int k = 0; k < 6; k++) out[8 * i + k] = o[k];
    out[8 * i + 6] = 0, out[8 * i + 7] = 0;
}

// VOP3 neg and abs, inline constants, and DPP of a 64-bit source: 15 words.
KERNEL mods(ARGS) {
    LANE_INPUTS
    unsigned x = value(0), y = value(1), h = halves(0), o[15];
    u32x2 d = {x, y};
    for (int k = 0; k < 15; k++) o[k] = 0x5a5a5a5a + k;
    asm volatile(
        "v_cvt_scalef32_sr_fp8_f16 %0, -%11, %12, %13\n"
        "v_cvt_scalef32_sr_bf8_bf16 %1, |%11|, %12, %13 op_sel:[1,0,0,0]\n"
        "v_cvt_scalef32_pk_fp8_f16 %2, -%11, %13\n"
        "v_cvt_scalef32_pk_fp8_bf16 %3, |%11|, %13\n"
        "v_cvt_scalef32_pk_fp4_f16 %4, -%11, %13\n"
        "v_cvt_scalef32_pk_fp4_f32 %5, -%9, |%10|, %13\n"
        "v_cvt_scalef32_sr_pk_fp4_f16 %6, -%11, %12, %13\n"
        "v_cvt_pk_fp8_f32 %7, -%9, |%10|\n"
        "v_cvt_sr_f16_f32 %8, -%9, %12"
        : "+v"(o[0]), "+v"(o[1]), "+v"(o[2]), "+v"(o[3]), "+v"(o[4]), "+v"(o[5]), "+v"(o[6]), "+v"(o[7]),
          "+v"(o[8])
        : "v"(x), "v"(y), "v"(h), "v"(seed), "v"(scale));
    asm volatile(
        "v_cvt_scalef32_pk_fp8_f32 %0, -1.0, %6, %9\n"
        "v_cvt_scalef32_pk_fp4_f32 %1, 0.5, -%6, %9\n"
        "v_cvt_sr_f16_f32 %2, 0.15915494, %8\n"
        "v_cvt_sr_bf16_f32 %3, 2.0, %8\n"
        "s_nop 1\n"
        "v_cvt_f32_f64_dpp %4, %7 row_newbcast:1 row_mask:0xf bank_mask:0xf\n"
        "v_cvt_i32_f64_dpp %5, -%7 row_newbcast:2 row_mask:0xf bank_mask:0xf"
        : "+v"(o[9]), "+v"(o[10]), "+v"(o[11]), "+v"(o[12]), "+v"(o[13]), "+v"(o[14])
        : "v"(x), "v"(d), "v"(seed), "v"(scale));
    for (int k = 0; k < 15; k++) out[15 * i + k] = o[k];
}

#endif

#if defined(__gfx1250__)

// VOP3 neg and abs, and inline constants, on the sources: 6 words.
KERNEL mods(ARGS) {
    LANE_INPUTS
    unsigned x = value(0), y = value(1), h = halves(0), o[6];
    for (int k = 0; k < 6; k++) o[k] = 0x5a5a5a5a + k;
    asm volatile(
        "v_cvt_sr_fp8_f16 %0, -%6, %7\n"
        "v_cvt_sr_bf8_f16 %1, |%6|, %7 op_sel:[1,0,0]\n"
        "v_cvt_pk_fp8_f16 %2, |%6|\n"
        "v_cvt_sr_pk_f16_f32 %3, -%4, |%5|, %7"
        : "+v"(o[0]), "+v"(o[1]), "+v"(o[2]), "+v"(o[3])
        : "v"(x), "v"(y), "v"(h), "v"(seed));
    asm volatile(
        "v_cvt_sr_pk_f16_f32 %0, 0.5, -1.0, %3\n"
        "v_cvt_sr_pk_bf16_f32 %1, 0.15915494, -%2, %3"
        : "+v"(o[4]), "+v"(o[5])
        : "v"(x), "v"(seed));
    for (int k = 0; k < 6; k++) out[6 * i + k] = o[k];
}

// One- and two-value conversions: stochastic to FP8/BF8, f16, bf16; f16 pairs to FP8/BF8; FP8/BF8 to f16. 13 words.
KERNEL small(ARGS) {
    LANE_INPUTS
    unsigned x = value(0), y = value(1), h = halves(0), o[13];
    for (int k = 0; k < 13; k++) o[k] = 0x5a5a5a5a + k;
    asm volatile(
        "v_cvt_sr_fp8_f32 %0, %13, %16 byte_sel:1\n"
        "v_cvt_sr_bf8_f32 %1, %13, %16 byte_sel:3\n"
        "v_cvt_sr_fp8_f16 %2, %15, %16 op_sel:[1,0,0] byte_sel:2\n"
        "v_cvt_sr_bf8_f16 %3, %15, %16\n"
        "v_cvt_pk_fp8_f16 %4, %15 op_sel:[0,1]\n"
        "v_cvt_pk_bf8_f16 %5, -%15\n"
        "v_cvt_sr_pk_f16_f32 %6, %13, %14, %16\n"
        "v_cvt_sr_pk_bf16_f32 %7, %13, %14, %16\n"
        "v_cvt_pk_f16_fp8 %8, %13 op_sel:[1,0]\n"
        "v_cvt_pk_f16_bf8_e32 %9, %13\n"
        "v_cvt_f16_fp8_e64 %10, %13 byte_sel:1\n"
        "v_cvt_f16_bf8_e64 %11, %13 op_sel:[0,1] byte_sel:2\n"
        "v_cvt_f16_fp8_e32 %12, %13"
        : "+v"(o[0]), "+v"(o[1]), "+v"(o[2]), "+v"(o[3]), "+v"(o[4]), "+v"(o[5]), "+v"(o[6]), "+v"(o[7]),
          "+v"(o[8]), "+v"(o[9]), "+v"(o[10]), "+v"(o[11]), "+v"(o[12])
        : "v"(x), "v"(y), "v"(h), "v"(seed));
    for (int k = 0; k < 13; k++) out[13 * i + k] = o[k];
}

// Byte and word selection of FP8/BF8 to f32, and E5M3 (clamp) to and from f32: 14 words.
KERNEL sel(ARGS) {
    LANE_INPUTS
    unsigned x = value(0), y = value(1), o[14];
    u32x2 p, q;
    for (int k = 0; k < 10; k++) o[k] = 0x5a5a5a5a + k;
    asm volatile(
        "v_cvt_f32_fp8_e64 %0, %11 byte_sel:1\n"
        "v_cvt_f32_fp8_e64 %1, %11 byte_sel:2\n"
        "v_cvt_f32_bf8_e64 %2, %11 byte_sel:3\n"
        "v_cvt_f32_bf8_e64 %3, %11 byte_sel:1\n"
        "v_cvt_sr_fp8_f32 %4, %11, %13 byte_sel:2 clamp\n"
        "v_cvt_sr_fp8_f32 %5, %12, %13 clamp\n"
        "v_cvt_pk_fp8_f32 %6, %11, %12 op_sel:[0,0,1] clamp\n"
        "v_cvt_pk_fp8_f32 %7, %12, %11 clamp\n"
        "v_cvt_f32_fp8_e64 %8, %11 byte_sel:2 clamp\n"
        "v_cvt_f32_fp8_e64 %9, %11 clamp\n"
        "v_cvt_pk_f32_fp8_e64 %10, %11 op_sel:[1,0]"
        : "+v"(o[0]), "+v"(o[1]), "+v"(o[2]), "+v"(o[3]), "+v"(o[4]), "+v"(o[5]), "+v"(o[6]), "+v"(o[7]),
          "+v"(o[8]), "+v"(o[9]), "=&v"(p)
        : "v"(x), "v"(y), "v"(seed));
    asm volatile("v_cvt_pk_f32_bf8_e64 %0, %1 op_sel:[1,0]" : "=v"(q) : "v"(x));
    o[10] = p[0], o[11] = p[1], o[12] = q[0], o[13] = q[1];
    for (int k = 0; k < 14; k++) out[14 * i + k] = o[k];
}

// DPP forms, every lane active: 10 words.
KERNEL dpp(ARGS) {
    LANE_INPUTS
    unsigned x = value(0), y = value(1), o[10];
    for (int k = 0; k < 10; k++) o[k] = 0x5a5a5a5a + k;
    asm volatile(
        "s_nop 1\n"
        "v_cvt_f32_fp8_dpp %0, %10 quad_perm:[1,0,3,2] row_mask:0xf bank_mask:0xf\n"
        "v_cvt_f32_bf8_dpp %1, %10 dpp8:[7,6,5,4,3,2,1,0]\n"
        "v_cvt_f32_fp8_e64_dpp %2, %10 byte_sel:2 row_shr:2 row_mask:0xf bank_mask:0xf\n"
        "v_cvt_f32_bf8_e64_dpp %3, %10 byte_sel:1 dpp8:[1,0,3,2,5,4,7,6]\n"
        "v_cvt_pk_fp8_f32_e64_dpp %4, %10, %11 op_sel:[0,0,1] row_mirror row_mask:0xf bank_mask:0x5\n"
        "v_cvt_pk_bf8_f32_e64_dpp %5, %10, %11 dpp8:[2,3,0,1,6,7,4,5]\n"
        "v_cvt_sr_pk_f16_f32_e64_dpp %6, %10, %11, %12 quad_perm:[2,3,0,1] row_mask:0x1 bank_mask:0xf\n"
        "v_cvt_sr_pk_bf16_f32_e64_dpp %7, %10, %11, %12 dpp8:[7,6,5,4,3,2,1,0]\n"
        "v_cvt_f32_fp8_e64_dpp %8, %10 byte_sel:3 row_shl:1 row_mask:0xf bank_mask:0xf bound_ctrl:1\n"
        "v_cvt_pk_fp8_f32_e64_dpp %9, %10, %11 clamp quad_perm:[1,0,3,2] row_mask:0xf bank_mask:0xf"
        : "+v"(o[0]), "+v"(o[1]), "+v"(o[2]), "+v"(o[3]), "+v"(o[4]), "+v"(o[5]), "+v"(o[6]), "+v"(o[7]),
          "+v"(o[8]), "+v"(o[9])
        : "v"(x), "v"(y), "v"(seed));
    for (int k = 0; k < 10; k++) out[10 * i + k] = o[k];
}

// null (zero) sources of the scaled packing conversions, which the assembler does not take, written as encodings
// into v[40:47] (seed in v51, scale in v50): 21 words.
#define NULL_SRC(enc, n, at)                                                                                       \
    asm volatile("v_mov_b32 v50, %8\n v_mov_b32 v51, %9\n .long " enc "\n"                                      \
                 "v_mov_b32 %0, v40\n v_mov_b32 %1, v41\n v_mov_b32 %2, v42\n v_mov_b32 %3, v43\n"               \
                 "v_mov_b32 %4, v44\n v_mov_b32 %5, v45\n v_mov_b32 %6, v46\n v_mov_b32 %7, v47"                  \
                 : "=v"(w[0]), "=v"(w[1]), "=v"(w[2]), "=v"(w[3]), "=v"(w[4]), "=v"(w[5]), "=v"(w[6]), "=v"(w[7])  \
                 : "v"(scale), "v"(seed)                                                                           \
                 : "v40", "v41", "v42", "v43", "v44", "v45", "v46", "v47", "v50", "v51");                        \
    for (int k = 0; k < n; k++) o[at + k] = w[k];
KERNEL nulls(ARGS) {
    LANE_INPUTS
    unsigned* o = out + 21 * i;
    unsigned w[8];
    NULL_SRC("0xd6c30028, 0x0002647c", 2, 0)  // v_cvt_scalef32_pk8_fp8_f32 v[40:41], null, v50
    NULL_SRC("0xd6d60028, 0x04ca667c", 3, 2)  // v_cvt_scalef32_sr_pk16_bf6_f16 v[40:42], null, v51, v50
    NULL_SRC("0xd6aa0028, 0x0002647c", 8, 5)  // v_cvt_scale_pk8_f32_fp8 v[40:47], null, v50
    NULL_SRC("0xd6ca0028, 0x0002647c", 8, 13) // v_cvt_scale_pk16_f16_bf6 v[40:47], null, v50
}

// 8 and 16 values to FP8/BF8/FP4 and FP6/BF6 from f32, f16 and bf16, to nearest and stochastic: 66 words.
#define PK8(op, D, N, src, ...)                                                                                    \
    {                                                                                                              \
        D r;                                                                                                       \
        asm volatile(op " %0, %1, " __VA_ARGS__ : "=&v"(r) : "v"(src), "v"(seed), "v"(scale));                   \
        store<N>(o + at, r);                                                                           \
        at += N;                                                                                       \
    }
KERNEL pk(ARGS) {
    LANE_INPUTS
    u32x8 f8;
    u32x16 f16v;
    u32x4 h4;
    u32x8 h8;
    for (int k = 0; k < 16; k++) f16v[k] = value(k);
    for (int k = 0; k < 8; k++) f8[k] = value(k), h8[k] = halves(k);
    for (int k = 0; k < 4; k++) h4[k] = halves(k);
    unsigned* o = out + 66 * i;
    int at = 0;
    PK8("v_cvt_scalef32_pk8_fp8_f32", u32x2, 2, f8, "%3")
    PK8("v_cvt_scalef32_pk8_bf8_f32", u32x2, 2, f8, "%3")
    PK8("v_cvt_scalef32_pk8_fp4_f32", unsigned, 1, f8, "%3")
    PK8("v_cvt_scalef32_pk8_fp8_f16", u32x2, 2, h4, "%3")
    PK8("v_cvt_scalef32_pk8_bf8_f16", u32x2, 2, h4, "%3")
    PK8("v_cvt_scalef32_pk8_fp8_bf16", u32x2, 2, h4, "%3")
    PK8("v_cvt_scalef32_pk8_bf8_bf16", u32x2, 2, h4, "%3")
    PK8("v_cvt_scalef32_pk8_fp4_f16", unsigned, 1, h4, "%3")
    PK8("v_cvt_scalef32_pk8_fp4_bf16", unsigned, 1, h4, "%3")
    PK8("v_cvt_scalef32_sr_pk8_fp8_f32", u32x2, 2, f8, "%2, %3")
    PK8("v_cvt_scalef32_sr_pk8_bf8_f32", u32x2, 2, f8, "%2, %3")
    PK8("v_cvt_scalef32_sr_pk8_fp4_f32", unsigned, 1, f8, "%2, %3")
    PK8("v_cvt_scalef32_sr_pk8_fp8_f16", u32x2, 2, h4, "%2, %3")
    PK8("v_cvt_scalef32_sr_pk8_bf8_f16", u32x2, 2, h4, "%2, %3")
    PK8("v_cvt_scalef32_sr_pk8_fp8_bf16", u32x2, 2, h4, "%2, %3")
    PK8("v_cvt_scalef32_sr_pk8_bf8_bf16", u32x2, 2, h4, "%2, %3")
    PK8("v_cvt_scalef32_sr_pk8_fp4_f16", unsigned, 1, h4, "%2, %3")
    PK8("v_cvt_scalef32_sr_pk8_fp4_bf16", unsigned, 1, h4, "%2, %3")
    PK8("v_cvt_scalef32_pk16_fp6_f32", u32x3, 3, f16v, "%3")
    PK8("v_cvt_scalef32_pk16_bf6_f32", u32x3, 3, f16v, "%3")
    PK8("v_cvt_scalef32_pk16_fp6_f16", u32x3, 3, h8, "%3")
    PK8("v_cvt_scalef32_pk16_bf6_f16", u32x3, 3, h8, "%3")
    PK8("v_cvt_scalef32_pk16_fp6_bf16", u32x3, 3, h8, "%3")
    PK8("v_cvt_scalef32_pk16_bf6_bf16", u32x3, 3, h8, "%3")
    PK8("v_cvt_scalef32_sr_pk16_fp6_f32", u32x3, 3, f16v, "%2, %3")
    PK8("v_cvt_scalef32_sr_pk16_bf6_f32", u32x3, 3, f16v, "%2, %3")
    PK8("v_cvt_scalef32_sr_pk16_fp6_f16", u32x3, 3, h8, "%2, %3")
    PK8("v_cvt_scalef32_sr_pk16_bf6_f16", u32x3, 3, h8, "%2, %3")
    PK8("v_cvt_scalef32_sr_pk16_fp6_bf16", u32x3, 3, h8, "%2, %3")
    PK8("v_cvt_scalef32_sr_pk16_bf6_bf16", u32x3, 3, h8, "%2, %3")
}

#endif
