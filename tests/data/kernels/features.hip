// Kernels that each exercise one group of instructions the translation must get right: cross-lane operations,
// packed math, division. Every kernel is (unsigned* out, const unsigned* a, const unsigned* b, int n); float data
// travels as its bits. tests/integration/hip_features.rs checks them against the CPU.
#include <hip/hip_runtime.h>

typedef float f2 __attribute__((ext_vector_type(2)));

#define KERNEL extern "C" __global__ void
#define ARGS unsigned* out, const unsigned* a, const unsigned* b, int n
#define LANE (threadIdx.x % warpSize)

// Sum of a wave by __shfl_down (ds_bpermute / DPP): lane 0 writes it.
KERNEL shfl_down_sum(ARGS) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    unsigned v = i < n ? a[i] : 0;
    for (int o = warpSize / 2; o > 0; o >>= 1) v += __shfl_down(v, o);
    if (LANE == 0) out[i / warpSize] = v;
}

// Butterfly sum by __shfl_xor: every lane gets the wave's sum.
KERNEL shfl_xor_sum(ARGS) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    unsigned v = i < n ? a[i] : 0;
    for (int o = 1; o < warpSize; o <<= 1) v += __shfl_xor(v, o);
    if (i < n) out[i] = v;
}

// out[i] = a[lane (lane * 7 + 3) % warpSize of the same wave].
KERNEL shfl_index(ARGS) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    unsigned v = i < n ? a[i] : 0;
    unsigned r = __shfl(v, (LANE * 7 + 3) % warpSize);
    if (i < n) out[i] = r;
}

// Lanes of the wave with an odd a, counted; and how many lanes below this one have one.
KERNEL ballot_count(ARGS) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    bool odd = i < n && (a[i] & 1);
    unsigned long long m = __ballot(odd);
    unsigned below = __popcll(m & ((1ull << LANE) - 1));
    if (i < n) out[i] = __popcll(m) << 16 | below;
}

// Packed f32: (a*b + a, a + b) on float2 vectors.
KERNEL packed_f32(ARGS) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    if (2 * i + 1 >= n) return;
    f2 x = {__uint_as_float(a[2 * i]), __uint_as_float(a[2 * i + 1])};
    f2 y = {__uint_as_float(b[2 * i]), __uint_as_float(b[2 * i + 1])};
    f2 r = __builtin_elementwise_fma(x, y, x) + y;
    out[2 * i] = __float_as_uint(r.x);
    out[2 * i + 1] = __float_as_uint(r.y);
}

// IEEE f32 division and square root.
KERNEL divide(ARGS) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    if (i >= n) return;
    float x = __uint_as_float(a[i]), y = __uint_as_float(b[i]);
    out[2 * i] = __float_as_uint(x / y);
    out[2 * i + 1] = __float_as_uint(sqrtf(fabsf(x)));
}

// Leading zeros of a vector value and of a uniform one (s_flbit).
KERNEL count_zeros(ARGS) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    if (i >= n) return;
    out[i] = __clz(a[i]) << 8 | __clz(n + blockIdx.x);
}

// Block sum through LDS: each block's sum at out[block].
KERNEL block_sum(ARGS) {
    __shared__ unsigned part[16];
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    unsigned v = i < n ? a[i] : 0;
    for (int o = warpSize / 2; o > 0; o >>= 1) v += __shfl_down(v, o);
    if (LANE == 0) part[threadIdx.x / warpSize] = v;
    __syncthreads();
    if (threadIdx.x == 0) {
        unsigned s = 0;
        for (int w = 0; w < (blockDim.x + warpSize - 1) / warpSize; w++) s += part[w];
        out[blockIdx.x] = s;
    }
}

// Shared-memory atomics: histogram of a % 16 per block, at out[block * 16 + bin].
KERNEL lds_histogram(ARGS) {
    __shared__ unsigned bins[16];
    if (threadIdx.x < 16) bins[threadIdx.x] = 0;
    __syncthreads();
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    if (i < n) atomicAdd(&bins[a[i] % 16], 1u);
    __syncthreads();
    if (threadIdx.x < 16) out[blockIdx.x * 16 + threadIdx.x] = bins[threadIdx.x];
}

// Welford mean / M2 of each block, combined as torch's WelfordOps does (shuffles, then LDS): out[2 block] mean,
// out[2 block + 1] M2, out[2 grid + block] 1/sqrt(M2/n + eps).
struct Welford { float mean, m2, nf; };

__device__ Welford combine(Welford a, Welford b) {
    float delta = b.mean - a.mean;
    float nf = a.nf + b.nf;
    float nb_over_n = nf == 0 ? 0.f : b.nf / nf;
    return {a.mean + delta * nb_over_n, a.m2 + b.m2 + delta * delta * a.nf * nb_over_n, nf};
}

KERNEL welford(ARGS) {
    __shared__ Welford part[16];
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    Welford w = {0.f, 0.f, 0.f};
    if (i < n) w = {__uint_as_float(a[i]), 0.f, 1.f};
    for (int o = warpSize / 2; o > 0; o >>= 1) {
        Welford x = {__shfl_down(w.mean, o), __shfl_down(w.m2, o), __shfl_down(w.nf, o)};
        w = combine(w, x);
    }
    if (LANE == 0) part[threadIdx.x / warpSize] = w;
    __syncthreads();
    if (threadIdx.x < warpSize) {
        w = threadIdx.x < blockDim.x / warpSize ? part[threadIdx.x] : Welford{0.f, 0.f, 0.f};
        for (int o = warpSize / 2; o > 0; o >>= 1) {
            Welford x = {__shfl_down(w.mean, o), __shfl_down(w.m2, o), __shfl_down(w.nf, o)};
            w = combine(w, x);
        }
        if (threadIdx.x == 0) {
            out[2 * blockIdx.x] = __float_as_uint(w.mean);
            out[2 * blockIdx.x + 1] = __float_as_uint(w.m2);
            out[2 * gridDim.x + blockIdx.x] = __float_as_uint(rsqrtf(w.m2 / w.nf + 1e-5f));
        }
    }
}

// Swapping the halves of float2 values (v_pk_mov_b32 with op_sel), and a broadcast operand (op_sel_hi).
KERNEL packed_swap(ARGS) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    if (2 * i + 1 >= n) return;
    f2 x = {__uint_as_float(a[2 * i]), __uint_as_float(a[2 * i + 1])};
    f2 y = {__uint_as_float(b[2 * i]), __uint_as_float(b[2 * i + 1])};
    f2 r = x.yx + y * y.x;
    out[2 * i] = __float_as_uint(r.x);
    out[2 * i + 1] = __float_as_uint(r.y);
}

// out[i] = a[i - 1] within the wave (lane 0 keeps its own): the shuffle overwrites its source register, and
// lane 32 reads lane 31.
KERNEL shfl_up_in_place(ARGS) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    unsigned v = a[i];
    v = __shfl_up(v, 1);
    out[i] = v;
}

// Saturating unsigned add and sub (VOP3 clamp on integer ops); signed too.
KERNEL saturate(ARGS) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    if (i >= n) return;
    unsigned x = a[i], y = b[i];
    out[4 * i] = __builtin_elementwise_add_sat(x, y);
    out[4 * i + 1] = __builtin_elementwise_sub_sat(x, y);
    out[4 * i + 2] = (unsigned)__builtin_elementwise_add_sat((int)x, (int)y);
    out[4 * i + 3] = (unsigned)__builtin_elementwise_sub_sat((int)x, (int)y);
}

// Calls of functions that are not inlined: nested, with scratch (a dynamically indexed array) in the callee, and
// one made with only part of the wave active.
__device__ __attribute__((noinline)) unsigned mix(unsigned x, unsigned y) {
    unsigned t[8];
    for (int k = 0; k < 8; k++) t[k] = x * (k + 1) + y;
    return t[y & 7] ^ (x >> 3);
}

__device__ __attribute__((noinline)) unsigned twice(unsigned x, unsigned y) { return mix(x, y) + mix(y, x); }

KERNEL calls(ARGS) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    if (i >= n) return;
    unsigned x = a[i], y = b[i];
    unsigned r = twice(x, y);
    if (x & 1) r += mix(r, x);
    out[i] = r;
}

// Calls through a table of function pointers in device memory (the code object's relocations fill it), chosen per
// lane: out[i] = op_{b[i] % 3}(a[i], b[i]) with op_0 = mix, op_1 = x * 3 + y, op_2 = x ^ (y << 1).
__device__ __attribute__((noinline)) unsigned op1(unsigned x, unsigned y) { return x * 3 + y; }
__device__ __attribute__((noinline)) unsigned op2(unsigned x, unsigned y) { return x ^ (y << 1); }
__device__ unsigned (*ops[3])(unsigned, unsigned) = {mix, op1, op2};

KERNEL table_calls(ARGS) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    if (i >= n) return;
    out[i] = ops[b[i] % 3](a[i], b[i]);
}

#ifdef __GFX9__  // GFX9 DPP (row broadcasts) and wave64.
// DPP lane movement: out[i * 12 + k] is lane i's result for the k-th control below; lanes with no valid source
// keep `old` (0xFFFFFFFF): bound_ctrl off, all rows and banks enabled.
#define DPP(k, ctrl) out[i * 12 + k] = __builtin_amdgcn_update_dpp(0xFFFFFFFFu, v, ctrl, 0xf, 0xf, false)
KERNEL dpp_moves(ARGS) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    unsigned v = a[i];
    DPP(0, 0x111);   // row_shr:1
    DPP(1, 0x112);   // row_shr:2
    DPP(2, 0x114);   // row_shr:4
    DPP(3, 0x118);   // row_shr:8
    DPP(4, 0x101);   // row_shl:1
    DPP(5, 0x124);   // row_ror:4
    DPP(6, 0x128);   // row_ror:8
    DPP(7, 0x4E);    // quad_perm:[2,3,0,1]
    DPP(8, 0xB1);    // quad_perm:[1,0,3,2]
    DPP(9, 0x142);   // row_bcast:15
    DPP(10, 0x143);  // row_bcast:31
    DPP(11, 0x140);  // row_mirror
}

// Row-masked DPP add as rocPRIM's wave scan does it: inclusive prefix sums of each wave.
KERNEL dpp_scan(ARGS) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    unsigned v = a[i];
    v += __builtin_amdgcn_update_dpp(0u, v, 0x111, 0xf, 0xf, false);
    v += __builtin_amdgcn_update_dpp(0u, v, 0x112, 0xf, 0xf, false);
    v += __builtin_amdgcn_update_dpp(0u, v, 0x114, 0xf, 0xf, false);
    v += __builtin_amdgcn_update_dpp(0u, v, 0x118, 0xf, 0xf, false);
    v += __builtin_amdgcn_update_dpp(0u, v, 0x142, 0xa, 0xf, false);
    v += __builtin_amdgcn_update_dpp(0u, v, 0x143, 0xc, 0xf, false);
    out[i] = v;
}

// s_set_gpr_idx_on: v[40 + (n & 3)] = a[i], as compilers store into a register array at a uniform index; out gets
// v40..v43 (zero before) for each lane.
KERNEL indexed_registers(ARGS) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    unsigned v = a[i], r0, r1, r2, r3;
    asm volatile(
        "v_mov_b32 v40, 0\n v_mov_b32 v41, 0\n v_mov_b32 v42, 0\n v_mov_b32 v43, 0\n"
        "s_set_gpr_idx_on %4, gpr_idx(DST)\n v_mov_b32 v40, %5\n s_set_gpr_idx_off\n"
        "v_mov_b32 %0, v40\n v_mov_b32 %1, v41\n v_mov_b32 %2, v42\n v_mov_b32 %3, v43"
        : "=v"(r0), "=v"(r1), "=v"(r2), "=v"(r3)
        : "s"(n & 3), "v"(v)
        : "v40", "v41", "v42", "v43");
    out[4 * i] = r0, out[4 * i + 1] = r1, out[4 * i + 2] = r2, out[4 * i + 3] = r3;
}

// SDWA subtraction with carry out: byte 0 of a[i] minus b[i], and the borrow (vcc) as 0 / 1.
KERNEL sdwa_borrow(ARGS) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    unsigned d, c;
    asm volatile(
        "v_sub_co_u32_sdwa %0, vcc, %2, %3 dst_sel:DWORD dst_unused:UNUSED_PAD src0_sel:BYTE_0 src1_sel:DWORD\n"
        "v_cndmask_b32 %1, 0, 1, vcc"
        : "=v"(d), "=v"(c)
        : "v"(a[i]), "v"(b[i])
        : "vcc");
    out[2 * i] = d, out[2 * i + 1] = c;
}

// The clocks, read twice around a wait: out = shader clocks and 100 MHz ticks that passed (wave 0, lane 0).
KERNEL clocks(ARGS) {
    unsigned long t0 = __builtin_amdgcn_s_memtime(), r0 = __builtin_amdgcn_s_memrealtime();
    unsigned x = a[threadIdx.x];
    for (int k = 0; k < n; k++) x = x * 1664525u + 1013904223u;
    unsigned long t1 = __builtin_amdgcn_s_memtime(), r1 = __builtin_amdgcn_s_memrealtime();
    if (threadIdx.x == 0) out[0] = t1 - t0, out[1] = r1 - r0, out[2] = x;
}

// s_set_gpr_idx_on with an indexed source: out[i] = v[40 + (n & 3)], v40..v43 holding a[i] + 0..3.
KERNEL indexed_register_reads(ARGS) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    unsigned v = a[i], r;
    asm volatile(
        "v_mov_b32 v40, %2\n v_add_u32 v41, 1, %2\n v_add_u32 v42, 2, %2\n v_add_u32 v43, 3, %2\n"
        "s_set_gpr_idx_on %1, gpr_idx(SRC0)\n v_mov_b32 %0, v40\n s_set_gpr_idx_off"
        : "=v"(r)
        : "s"(n & 3), "v"(v)
        : "v40", "v41", "v42", "v43");
    out[i] = r;
}

// The 8-bit float conversions, per lane on x = a[i] and y = b[i] (f32 bits), into out[10i ...]: x and y to FP8
// into the high half of 0x5A5A5A5A, to BF8 into the low half of 0xA5A5A5A5; byte 2 of x from FP8, byte 3 from
// BF8; word 1 of x as two BF8s; word 1 of x as two FP8s to f16, times 2; x xnor y; and h = the high halves of x and
// y (low, high), as f16s divided by 4 to FP8 into the high half of 0x5A5A5A5A, as bf16s divided by 4 to BF8 into
// the low half of 0xA5A5A5A5.
KERNEL fp8_conversions(ARGS) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    unsigned x = a[i], y = b[i], h16 = (x >> 16) | (y & 0xffff0000u), p0, p1, f0, f1, h, q, s0, s1;
    float two = 2.0f, four = 4.0f;
    __attribute__((ext_vector_type(2))) float pk;
    asm volatile(
        "v_mov_b32 %0, 0x5a5a5a5a\n v_cvt_pk_fp8_f32 %0, %9, %10 op_sel:[0,0,1]\n"
        "v_mov_b32 %1, 0xa5a5a5a5\n v_cvt_pk_bf8_f32 %1, %9, %10\n"
        "v_cvt_f32_fp8_sdwa %2, %9 src0_sel:BYTE_2\n"
        "v_cvt_f32_bf8_sdwa %3, %9 src0_sel:BYTE_3\n"
        "v_cvt_pk_f32_bf8_sdwa %4, %9 src0_sel:WORD_1\n"
        "v_cvt_scalef32_pk_f16_fp8 %5, %9, %12 op_sel:[1,0,0]\n"
        "v_xnor_b32 %6, %9, %10\n"
        "v_mov_b32 %7, 0x5a5a5a5a\n v_cvt_scalef32_pk_fp8_f16 %7, %11, %13 op_sel:[0,0,1]\n"
        "v_mov_b32 %8, 0xa5a5a5a5\n v_cvt_scalef32_pk_bf8_bf16 %8, %11, %13"
        : "=&v"(p0), "=&v"(p1), "=&v"(f0), "=&v"(f1), "=&v"(pk), "=&v"(h), "=&v"(q), "=&v"(s0), "=&v"(s1)
        : "v"(x), "v"(y), "v"(h16), "v"(two), "v"(four));
    unsigned* o = out + 10 * i;
    o[0] = p0, o[1] = p1, o[2] = f0, o[3] = f1, o[4] = __float_as_uint(pk.x), o[5] = __float_as_uint(pk.y);
    o[6] = h, o[7] = q, o[8] = s0, o[9] = s1;
}

// A scalar store: out[0..2] = n and n + 1 from wave 0 (s_store_dwordx2, whatever exec).
KERNEL scalar_store(ARGS) {
    if (threadIdx.x < 64) {
        int m = __builtin_amdgcn_readfirstlane(n);
        unsigned long p = (unsigned long)out;
        asm volatile("s_mov_b32 s20, %1\n s_add_u32 s21, %1, 1\n s_store_dwordx2 s[20:21], %0, 0x0\n s_dcache_wb\n s_waitcnt lgkmcnt(0)"
                     :
                     : "s"(p), "s"(m)
                     : "s20", "s21", "memory");
    }
}

// Scalar atomics, each the wave's one access: out[0] counts down from n by s_atomic_dec (wrapping to 5 at 0), its
// old values going to out[2 + wave]; out[1] gets 3 added per wave by s_atomic_add. Waves of 64 lanes.
KERNEL scalar_atomics(ARGS) {
    if (threadIdx.x == 0) out[0] = n, out[1] = 0;
    __syncthreads();
    unsigned long p = (unsigned long)out;
    unsigned old;
    asm volatile("s_mov_b32 s20, 5\n s_atomic_dec s20, %1, 0x0 glc\n s_mov_b32 s21, 3\n s_atomic_add s21, %1, 0x4\n"
                 "s_waitcnt lgkmcnt(0)\n s_mov_b32 %0, s20"
                 : "=s"(old)
                 : "s"(p)
                 : "s20", "s21", "memory");
    if (threadIdx.x % 64 == 0) out[2 + threadIdx.x / 64] = old;
}

// LDS reads into one half of a register, the other kept: the LDS holds a[0..64] as dwords; lane l
// reads the u16 at byte 2l + 2 into the high half of 0x11112222, the u8 at byte 3l into the low half of
// 0x33334444, the i8 at byte 3l + 1 into the high half of 0x55556666, and the u16 at byte 2l into the low half of
// 0x77778888, to out[4l ...].
KERNEL lds_half_reads(ARGS) {
    __shared__ unsigned lds[64];
    int l = threadIdx.x;
    lds[l] = a[l];
    __syncthreads();
    unsigned base = (unsigned)(size_t)(__attribute__((address_space(3))) unsigned*)lds;
    unsigned r0 = 0x11112222, r1 = 0x33334444, r2 = 0x55556666, r3 = 0x77778888;
    asm volatile(
        "ds_read_u16_d16_hi %0, %4\n ds_read_u8_d16 %1, %5\n ds_read_i8_d16_hi %2, %6\n ds_read_u16_d16 %3, %7\n"
        "s_waitcnt lgkmcnt(0)"
        : "+v"(r0), "+v"(r1), "+v"(r2), "+v"(r3)
        : "v"(base + 2 * l + 2), "v"(base + 3 * l), "v"(base + 3 * l + 1), "v"(base + 2 * l)
        : "memory");
    out[4 * l] = r0, out[4 * l + 1] = r1, out[4 * l + 2] = r2, out[4 * l + 3] = r3;
}

// f64 atomic max and min of every lane's double (a[2l], a[2l + 1]) at out[0..2] and out[2..4]; a returning max at
// out[6..8], what lane 0's found there before it going to out[4..6].
KERNEL atomic_f64_minmax(ARGS) {
    int l = threadIdx.x;
    double* o = (double*)out;
    if (l == 0) o[0] = -__builtin_inf(), o[1] = __builtin_inf(), o[3] = -__builtin_inf();
    __threadfence();
    __syncthreads();
    double x = ((const double*)a)[l];
    asm volatile("global_atomic_max_f64 %0, %1, off\n global_atomic_min_f64 %2, %1, off\n s_waitcnt vmcnt(0)"
                 :
                 : "v"(o), "v"(x), "v"(o + 1)
                 : "memory");
    double old;
    asm volatile("global_atomic_max_f64 %0, %1, %2, off sc0\n s_waitcnt vmcnt(0)" : "=v"(old) : "v"(o + 3), "v"(x) : "memory");
    __syncthreads();
    if (l == 0) o[2] = old;
}

// Hardware registers, to out[2l ...]: the XCC (there is one: 0), and HW_ID's wave and SIMD bits (6 bits).
KERNEL hardware_registers(ARGS) {
    int l = threadIdx.x;
    unsigned x, w;
    asm volatile("s_getreg_b32 %0, hwreg(HW_REG_XCC_ID)\n s_getreg_b32 %1, hwreg(HW_REG_HW_ID, 0, 6)" : "=s"(x), "=s"(w));
    out[2 * l] = x, out[2 * l + 1] = w;
}
#endif

#ifdef __GFX12__  // GFX12 DPP (row_share, row_xmask, DPP8), 64-bit literals, buffer resources, small scalar loads.
// DPP lane movement: out[i * 6 + k] is lane i's result for the k-th control below (0xFFFFFFFF: no valid source).
#define DPP12(k, ctrl) out[i * 6 + k] = __builtin_amdgcn_update_dpp(0xFFFFFFFFu, v, ctrl, 0xf, 0xf, false)
KERNEL dpp_gfx12(ARGS) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    unsigned v = a[i];
    DPP12(0, 0x153);  // row_share:3
    DPP12(1, 0x165);  // row_xmask:5
    DPP12(2, 0x1B);   // quad_perm:[3,2,1,0]
    DPP12(3, 0x111);  // row_shr:1
    // dpp8:[0,1,2,3,4,5,6,7] and dpp8:[1,2,3,4,5,6,7,0].
    out[i * 6 + 4] = __builtin_amdgcn_mov_dpp8(v, 0 | 1 << 3 | 2 << 6 | 3 << 9 | 4 << 12 | 5 << 15 | 6 << 18 | 7 << 21);
    out[i * 6 + 5] = __builtin_amdgcn_mov_dpp8(v, 1 | 2 << 3 | 3 << 6 | 4 << 9 | 5 << 12 | 6 << 15 | 7 << 18 | 0 << 21);
}

// 64-bit math with 64-bit literals: an integer multiply-add, f64 fma (v_fmaak_f64), a 32-bit multiply-add; three
// u64 per element.
KERNEL wide_math(ARGS) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    if (i >= n) return;
    unsigned long long x = (unsigned long long)a[i] << 32 | b[i];
    double d = (double)a[i] * 0.37 - (double)b[i];
    unsigned long long y = x * 0x9E3779B97F4A7C15ull + 0x123456789ABCDEFull;
    double e = __builtin_fma(d, 1.0000001, -3.25e10);
    ((unsigned long long*)out)[3 * i] = y;
    ((double*)out)[3 * i + 1] = e;
    out[6 * i + 4] = a[i] * b[i] + 12345u;
    out[6 * i + 5] = (unsigned)(x >> 17);
}

// Raw buffer loads and stores through resources: out[i] = a[i] + 1 where a has n elements, 1 past them.
KERNEL buffer_copy(ARGS) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    __amdgpu_buffer_rsrc_t in = __builtin_amdgcn_make_buffer_rsrc((void*)a, 0, n * 4, 0x31004000);
    __amdgpu_buffer_rsrc_t o = __builtin_amdgcn_make_buffer_rsrc((void*)out, 0, 0x7FFFFFFF, 0x31004000);
    unsigned v = __builtin_amdgcn_raw_buffer_load_b32(in, i * 4, 0, 0);
    __builtin_amdgcn_raw_buffer_store_b32(v + 1, o, i * 4, 0, 0);
}

// Uniform byte and short loads (s_load_u8, s_load_i16): out[i] = byte n of b + 3 * short n + 1 of b.
KERNEL scalar_small(ARGS) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    const unsigned char* p = (const unsigned char*)b;
    const short* q = (const short*)b;
    out[i] = p[n] + q[n + 1] * 3;
}

// WMMA, one wave: A (16 x k) and B (k x 16) made from a and b, k spread over a lane's elements the same way for
// both, D written out row-major. out[0, 256): f32 = f16 A x B + C; [256, 384): f16 halves = -(A x B) + C;
// [384, 640): i32 = signed i8 A x unsigned i8 B + C; [640, 896): f32 = f32 A x B (k = 4); [896, 1152): f32 = fp8 A
// x fp8 B; [1152, 1408): f32 = fp6 (E2M3) A x fp4 (E2M1) B, k = 128.
typedef int v16i __attribute__((ext_vector_type(16)));
typedef float v16f __attribute__((ext_vector_type(16)));
typedef _Float16 v16h __attribute__((ext_vector_type(16)));
typedef _Float16 v8h __attribute__((ext_vector_type(8)));
typedef float v8f __attribute__((ext_vector_type(8)));
typedef float v2f __attribute__((ext_vector_type(2)));
typedef int v8i __attribute__((ext_vector_type(8)));
KERNEL wmma12(ARGS) {
    int l = threadIdx.x, g = l / 16, r = l % 16;
    v16h ha, hb;
    for (int e = 0; e < 16; e++) {
        int k = g * 16 + e;
        ha[e] = (_Float16)((int)(a[r * 32 + k] % 17) - 8) * (_Float16)0.25f;
        hb[e] = (_Float16)((int)(b[k * 16 + r] % 13) - 6) * (_Float16)0.5f;
    }
    v8f c;
    v8h c16;
    v8i ci;
    for (int e = 0; e < 8; e++) {
        c[e] = (float)(e + 8 * g - r);
        c16[e] = (_Float16)((e + 8 * g + r) * 0.5f);
        ci[e] = (e + 8 * g) * r;
    }
    v8f d = __builtin_amdgcn_wmma_f32_16x16x32_f16(false, ha, false, hb, (short)0, c, false, false);
    v8h d16 = __builtin_amdgcn_wmma_f16_16x16x32_f16(true, ha, false, hb, (short)0, c16, false, false);
    v8i ia, ib, fa, fb;
    for (int w = 0; w < 8; w++) {
        unsigned x = 0, y = 0, u = 0, v = 0;
        for (int q = 0; q < 4; q++) {
            int k = g * 32 + w * 4 + q;
            x |= (a[r * 64 + k] & 0xFF) << 8 * q;
            y |= (b[k * 16 + r] & 0xFF) << 8 * q;
            u |= (a[r * 64 + k] & 0xF7) << 8 * q;
            v |= (b[k * 16 + r] & 0xF7) << 8 * q;
        }
        ia[w] = x, ib[w] = y, fa[w] = u, fb[w] = v;
    }
    v8i di = __builtin_amdgcn_wmma_i32_16x16x64_iu8(true, ia, false, ib, ci, false, false);
    v2f sa, sb;
    for (int e = 0; e < 2; e++) {
        sa[e] = (float)(int)(a[r * 4 + g * 2 + e] % 101) - 50.0f;
        sb[e] = (float)(int)(b[(g * 2 + e) * 16 + r] % 7) - 3.0f;
    }
    v8f zero = {};
    v8f ds = __builtin_amdgcn_wmma_f32_16x16x4_f32(false, sa, false, sb, (short)0, zero, false, false);
    v8f df = __builtin_amdgcn_wmma_f32_16x16x64_fp8_fp8(fa, fb, (short)0, zero, false, false);
    v16i a6 = {}, b4 = {};  // the builtin takes 16 registers each; fp6 uses 12, fp4 8.
    // Here k is spread as gfx1250 lays these out: by turns between the lane halves, 32 fp6 or fp4 at a time.
    for (int e = 0; e < 64; e++) {
        int k = e / 32 * 64 + g * 32 + e % 32;
        unsigned long long x = (unsigned long long)(a[(r * 128 + k) % 1024] & 0x3F) << (6 * e % 32);
        a6[6 * e / 32] |= (unsigned)x;
        if (6 * e % 32 > 26) a6[6 * e / 32 + 1] |= (unsigned)(x >> 32);
        k = e / 32 * 64 + g * 32 + e % 32;
        b4[e / 8] |= (b[(k * 16 + r) % 1024] & 0xF) << (4 * (e % 8));
    }
    v8f d64 = __builtin_amdgcn_wmma_f32_16x16x128_f8f6f4(2, a6, 4, b4, (short)0, zero);
    for (int e = 0; e < 8; e++) {
        int at = (e + 8 * g) * 16 + r;
        ((float*)out)[at] = d[e];
        ((_Float16*)(out + 256))[at] = d16[e];
        out[384 + at] = di[e];
        ((float*)out)[640 + at] = ds[e];
        ((float*)out)[896 + at] = df[e];
        ((float*)out)[1152 + at] = d64[e];
    }
}

// Scaled and 32-row WMMA, one wave, k spread as gfx1250 lays it out (by turns between the lane halves, 128 bits
// at a time). out[0, 256): fp8 A x fp4 B with E8M0 scales, A's from lanes 16-31; [256, 512): fp4 x fp4 with
// scales per 16 k, E4M3 for A and E5M3 for B (lanes 16-31); [512, 1024): 32 x 16 fp4 product. Rows of D in order.
__device__ int k_of(int e, int g, int run) { return e / run * 2 * run + g * run + e % run; }
KERNEL wmma12_scaled(ARGS) {
    int l = threadIdx.x, g = l / 16, r = l % 16;
    v16i a8 = {}, b4 = {}, a4 = {}, a32 = {};
    for (int e = 0; e < 64; e++) {
        int k = k_of(e, g, 16);
        a8[e / 4] |= (a[(r * 128 + k) % 1024] & 0xF7) << 8 * (e % 4);
    }
    for (int e = 0; e < 64; e++) {
        int k = k_of(e, g, 32);
        b4[e / 8] |= (b[(k * 16 + r) % 1024] & 0xF) << 4 * (e % 8);
        a4[e / 8] |= (a[(r * 128 + k + 7) % 1024] & 0xF) << 4 * (e % 8);
        // Rows 16-31 of the 32-row A in registers 8-15.
        a32[e / 8] |= (a[(r * 128 + k + 3) % 1024] & 0xF) << 4 * (e % 8);
        a32[8 + e / 8] |= (a[((r + 16) * 128 + k + 3) % 1024] & 0xF) << 4 * (e % 8);
    }
    v8i b4v = {b4[0], b4[1], b4[2], b4[3], b4[4], b4[5], b4[6], b4[7]};
    unsigned sa = 0, sb = 0;
    unsigned long long la = 0, lb = 0;
    const unsigned char e4m3[3] = {0x30, 0x38, 0x40}, e5m3[3] = {0x70, 0x78, 0x80};  // 0.5, 1, 2
    for (int q = 0; q < 4; q++) {
        sa |= (unsigned)(127 + (r + q + 3 * g) % 5 - 2) << 8 * q;
        sb |= (unsigned)(127 + (r * 3 + q) % 4 - 1) << 8 * q;
    }
    for (int q = 0; q < 8; q++) {
        la |= (unsigned long long)e4m3[(r + q) % 3] << 8 * q;
        lb |= (unsigned long long)e5m3[(r + 2 * q + g) % 3] << 8 * q;
    }
    v8f zero = {};
    v8f d1 = __builtin_amdgcn_wmma_scale_f32_16x16x128_f8f6f4(0, a8, 4, b4, (short)0, zero, 1, 0, sa, 0, 0, sb,
                                                                false, false);
    v8f d2 = __builtin_amdgcn_wmma_scale16_f32_16x16x128_f8f6f4(4, a4, 4, b4, (short)0, zero, 0, 2, la, 1, 1, lb,
                                                                  false, false);
    v16f zero16 = {};
    v16f d3 = __builtin_amdgcn_wmma_f32_32x16x128_f4(a32, b4v, (short)0, zero16);
    for (int e = 0; e < 8; e++) {
        int at = (e + 8 * g) * 16 + r;
        ((float*)out)[at] = d1[e];
        ((float*)out)[256 + at] = d2[e];
    }
    for (int e = 0; e < 16; e++) ((float*)out)[512 + (e % 8 + 8 * g + 16 * (e / 8)) * 16 + r] = d3[e];
}

// More than 256 live VGPRs (s_set_vgpr_msb): out[i] = sum over k of (a[k * 32 + lane] * (k + 1)) ^ rotations of
// the others, all 384 values loaded before any is combined.
#define WIDE 384
KERNEL __launch_bounds__(32) __attribute__((amdgpu_waves_per_eu(1, 1))) many_vgprs(ARGS) {
    int l = threadIdx.x;
    unsigned v[WIDE];
#pragma unroll
    for (int k = 0; k < WIDE; k++) v[k] = a[k * 32 + l] * (k + 1);
    unsigned acc = 0;
#pragma unroll
    for (int k = 0; k < WIDE; k++) acc += v[k] ^ (v[(k * 7 + 3) % WIDE] >> (k % 5));
    out[l] = acc;
}

// gfx1250 lane and LDS instructions, one wave. out[0, 32): v_permlanex16_b32; [32, 64): v_permlane16_b32;
// [64, 96): LDS words 0-31 as global_load_async_to_lds_b32 wrote them from a; [96, 128): LDS words 132-163, from
// global_load_async_to_lds_b128 with offset 16 (which moves both ends); [128, 256): ds_load_tr16_b128 of each
// lane's 16 bytes, [256, 320): ds_load_tr8_b64 of its 8, the LDS words then being b's; [320]: scalar float math.
typedef short v8s __attribute__((ext_vector_type(8)));
typedef int v2i __attribute__((ext_vector_type(2)));
typedef int v4i __attribute__((ext_vector_type(4)));
#define GLOBAL(T, p) ((__attribute__((address_space(1))) T*)(p))
#define LOCAL(T, p) ((__attribute__((address_space(3))) T*)(p))
KERNEL lanes_gfx1250(ARGS) {
    __shared__ int lds[512];
    int l = threadIdx.x;
    out[l] = __builtin_amdgcn_permlanex16(0, a[l], 0x76543210, 0xfedcba98, false, false);
    out[32 + l] = __builtin_amdgcn_permlane16(0, a[l], 0x01234567, 0x89abcdef, false, false);
    __builtin_amdgcn_global_load_async_to_lds_b32(GLOBAL(int, a + l), LOCAL(int, lds + l), 0, 0);
    __builtin_amdgcn_global_load_async_to_lds_b128(GLOBAL(v4i, a + 4 * l), LOCAL(v4i, lds + 128 + 4 * l), 16, 0);
    __builtin_amdgcn_s_wait_asynccnt(0);
    __syncthreads();
    out[64 + l] = lds[l];
    out[96 + l] = lds[132 + l];
    __syncthreads();
    for (int j = 0; j < 4; j++) lds[4 * l + j] = b[4 * l + j];
    __syncthreads();
    v8s t = __builtin_amdgcn_ds_load_tr16_b128_v8i16(LOCAL(v8s, lds + 4 * l));
    v2i u = __builtin_amdgcn_ds_load_tr8_b64_v2i32(LOCAL(v2i, lds + 2 * l));
    for (int j = 0; j < 4; j++) out[128 + 4 * l + j] = (unsigned short)t[2 * j] | (unsigned)(unsigned short)t[2 * j + 1] << 16;
    out[256 + 2 * l] = u[0], out[257 + 2 * l] = u[1];
    out[320] = (unsigned)(int)((float)n * 1.5f + 0.25f);
}

typedef _Float16 v32h __attribute__((ext_vector_type(32)));

// The sparse WMMAs, register by register: lane l's packed A is the 8 words of a at 8 l, its B the 16 of b at 16 l,
// its index the words of b at 512 + 2 l (one for the f16 form, two for the fp8 one), its C the 8 floats of a at
// 256 + 8 l. D at 8 l, then the fp8 form's at 256 + 8 l.
KERNEL swmmac_gfx1250(ARGS) {
    int l = threadIdx.x;
    v8i pa = *(const v8i*)(a + 8 * l);
    v16i pb = *(const v16i*)(b + 16 * l);
    v8f c = *(const v8f*)(a + 256 + 8 * l);
    v8f d = __builtin_amdgcn_swmmac_f32_16x16x64_f16(false, __builtin_bit_cast(v16h, pa), false,
                                                     __builtin_bit_cast(v32h, pb), c, (int)b[512 + 2 * l], false, false);
    // The whole vector stored (the compiler takes its elements to be all the first).
    *(v8f*)(out + 8 * l) = d;
    // The compiler's builtin takes a 32-bit index; the instruction reads two registers.
    unsigned long index = *(const unsigned long*)(b + 512 + 2 * l);
    v8f d8 = c;
    asm volatile("v_swmmac_f32_16x16x128_fp8_fp8 %0, %1, %2, %3" : "+v"(d8) : "v"(pa), "v"(pb), "v"(index));
    *(v8f*)(out + 256 + 8 * l) = d8;
}

// Named barriers: waves 0-1 meet at barrier 1, waves 2-3 at barrier 2 (two members each); each thread then reads
// what the thread 32 lanes over in its pair wrote before.
__shared__ __amdgpu_named_workgroup_barrier_t pair_a, pair_b;
KERNEL named_barrier_gfx1250(ARGS) {
    __shared__ unsigned lds[128];
    int t = threadIdx.x, w = t / 32;
    lds[t] = a[t] * 3 + 1;
    if (w < 2) {
        __builtin_amdgcn_s_barrier_signal_var(&pair_a, 2);
        __builtin_amdgcn_s_barrier_wait(1);
    } else {
        __builtin_amdgcn_s_barrier_signal_var(&pair_b, 2);
        __builtin_amdgcn_s_barrier_wait(1);
    }
    out[t] = lds[t ^ 32];
}

// Named barriers counted by s_barrier_init: wave 0 sets barrier 3 to 3 waves; waves 0-2 join it and signal with no
// count, then leave (which lowers the count to 0), and wave 3 waits only at the workgroup's barrier. Each of waves
// 0-2 reads what the next of them wrote; out[128 + wave] is 1 for the one wave the workgroup's isfirst signal saw
// first (wave order is not fixed: the test counts them); out[132] and out[133] the states of barrier 3 and the
// workgroup's after the init.
__shared__ __amdgpu_named_workgroup_barrier_t trio;
KERNEL joined_barrier_gfx1250(ARGS) {
    __shared__ unsigned lds[128];
    int t = threadIdx.x, w = t / 32;
    if (w == 0) __builtin_amdgcn_s_barrier_init(&trio, 3);
    __syncthreads();
    unsigned named = __builtin_amdgcn_s_get_named_barrier_state(&trio), group = __builtin_amdgcn_s_get_barrier_state(-1);
    if (t == 0) out[132] = named, out[133] = group;
    lds[t] = a[t] + 5;
    if (w < 3) {
        __builtin_amdgcn_s_barrier_join(&trio);
        __builtin_amdgcn_s_barrier_signal_var(&trio, 0);
        __builtin_amdgcn_s_barrier_wait(1);
        out[t] = lds[(t + 32) % 96];
        __builtin_amdgcn_s_barrier_leave(1);
    } else {
        out[t] = 7;
    }
    bool first = __builtin_amdgcn_s_barrier_signal_isfirst(-1);
    __builtin_amdgcn_s_barrier_wait(-1);
    if (t % 32 == 0) out[128 + w] = first;
}

// bf16 x bf16 summed onto an f32 C, the result rounded to bf16 (`v_wmma_bf16f32`). Operands read as whole
// vectors: lane l's A and B the 16 bf16 of a and b at 8 l, its C the 8 floats of b at 256 + 8 l; its 4 result
// words at 4 l.
typedef __bf16 v16bfh __attribute__((ext_vector_type(16)));
typedef __bf16 v8bfh __attribute__((ext_vector_type(8)));
KERNEL wmma_bf16f32_gfx1250(ARGS) {
    int l = threadIdx.x;
    v16bfh ha = *(const v16bfh*)(a + 8 * l), hb = *(const v16bfh*)(b + 8 * l);
    v8f c = *(const v8f*)(b + 256 + 8 * l);
    v8bfh d = __builtin_amdgcn_wmma_bf16f32_16x16x32_bf16(false, ha, false, hb, (short)0, c, false, false);
    // The whole vector stored (the compiler takes its elements to be all the first).
    *(v8bfh*)(out + 4 * l) = d;
}

// Named barrier 16 (M0 = 16 | 4 waves << 16), twice: each thread reads what the thread 32 over wrote before each.
KERNEL barrier16_gfx1250(ARGS) {
    __shared__ unsigned lds[128];
    int t = threadIdx.x;
    lds[t] = a[t];
    asm volatile("s_mov_b32 m0, 0x40010\n\ts_barrier_signal m0\n\ts_barrier_wait 1" ::: "m0", "memory");
    unsigned x = lds[(t + 32) % 128];
    asm volatile("s_mov_b32 m0, 0x40010\n\ts_barrier_signal m0\n\ts_barrier_wait 1" ::: "m0", "memory");
    lds[t] = x * 2;
    asm volatile("s_mov_b32 m0, 0x40010\n\ts_barrier_signal m0\n\ts_barrier_wait 1" ::: "m0", "memory");
    out[t] = lds[(t + 32) % 128];
}

// The scaled conversions of 8 and 16 small floats, scales E8M0 bytes of b (exponents 120-135): [0, 128): fp8
// to bf16, scale_sel 3; [128, 256): the same, scale_sel 8 (per 16 lanes); [256, 512): fp4 to f32, scale_sel 5;
// [512, 768): fp6 to f16, scale_sel 1.
typedef unsigned v2u __attribute__((ext_vector_type(2)));
typedef unsigned v3u __attribute__((ext_vector_type(3)));
typedef __bf16 v8bf __attribute__((ext_vector_type(8)));
typedef _Float16 v16hf __attribute__((ext_vector_type(16)));
KERNEL scale_cvt_gfx1250(ARGS) {
    int l = threadIdx.x;
    unsigned s = (b[l] & 0x0f0f0f0f) + 0x78787878;
    v2u f8 = {a[2 * l] & 0x77777777, a[2 * l + 1] & 0x77777777};
    v8bf x = __builtin_amdgcn_cvt_scale_pk8_bf16_fp8(f8, s, 3);
    v8bf y = __builtin_amdgcn_cvt_scale_pk8_bf16_fp8(f8, s, 8);
    v8f z = __builtin_amdgcn_cvt_scale_pk8_f32_fp4(a[l], s, 5);
    v3u f6 = {a[3 * l], a[3 * l + 1], a[3 * l + 2]};
    v16hf w = __builtin_amdgcn_cvt_scale_pk16_f16_fp6(f6, s, 1);
    // Whole vectors stored (the compiler takes their elements to be all the first).
    *(v8bf*)(out + 4 * l) = x;
    *(v8bf*)(out + 128 + 4 * l) = y;
    *(v8f*)(out + 256 + 8 * l) = z;
    *(v16hf*)(out + 512 + 8 * l) = w;
}
#endif

// ds_swizzle in its two modes, three values per lane: lane (lane & 31) ^ 5 of its 32, lane (lane & 0x18) | 3, and
// the quad permute [2, 0, 3, 1].
KERNEL swizzle(ARGS) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    int v = i < n ? (int)a[i] : 0;
    int x = __builtin_amdgcn_ds_swizzle(v, 0x1f | 5 << 10);
    int y = __builtin_amdgcn_ds_swizzle(v, 0x18 | 3 << 5);
    int z = __builtin_amdgcn_ds_swizzle(v, 0x8000 | 2 | 0 << 2 | 3 << 4 | 1 << 6);
    if (i < n) {
        out[3 * i] = x;
        out[3 * i + 1] = y;
        out[3 * i + 2] = z;
    }
}
