// Memory instructions beyond plain loads and stores: LDS read-modify-writes, exchanges and permutes, transposing
// reads, typed and swizzled buffers, 64-bit and conditional atomics, gfx1250's monitored, block, add-tid and
// cluster loads and LDS barriers. Kernels are (unsigned* out, const unsigned* a, const unsigned* b, int n); a
// kernel an architecture lacks is left out of its code object. tests/integration/hip_memory.rs checks them.
#include <hip/hip_runtime.h>

#define KERNEL extern "C" __global__ void
#define ARGS unsigned* out, const unsigned* a, const unsigned* b, int n
#define LANE (threadIdx.x % warpSize)
#define LDS(p) ((unsigned)(size_t)(__attribute__((address_space(3))) void*)(p))

typedef unsigned u2 __attribute__((ext_vector_type(2)));
typedef unsigned u3 __attribute__((ext_vector_type(3)));
typedef unsigned u4 __attribute__((ext_vector_type(4)));
typedef int i4 __attribute__((ext_vector_type(4)));
typedef unsigned long long u64;

#if defined(__gfx1250__)
#define GFX12(x) x
#define GFX9(x)
#define WAIT_DS "\n s_wait_dscnt 0"
#define WAIT_VM "\n s_wait_loadcnt 0\n s_wait_storecnt 0"
#define RTN " th:TH_ATOMIC_RETURN"
#else
#define GFX12(x)
#define GFX9(x) x
#define WAIT_DS "\n s_waitcnt lgkmcnt(0)"
#define WAIT_VM "\n s_waitcnt vmcnt(0)"
#define RTN " sc0"
#endif

// LDS read-modify-writes, one workgroup of 256 lanes: lane i's LDS word (or pair) starts as a[i] (a[2i], a[2i+1]),
// data0 is b[i] (b[2i..]), data1 b[256 + i] (b[512 + 2i..]); out gets the returned value (0xDEADBEEF if none) and
// the word after: out[2i], out[2i + 1] (64-bit: out[4i ..]).
#define DS32(NAME, INSN)                                                                                    \
    KERNEL NAME(ARGS) {                                                                                     \
        __shared__ unsigned s[256];                                                                         \
        int i = threadIdx.x;                                                                                \
        s[i] = a[i];                                                                                        \
        __syncthreads();                                                                                    \
        unsigned r = 0xDEADBEEF, d0 = b[i], d1 = b[256 + i], p = LDS(&s[i]);                                \
        asm volatile(INSN WAIT_DS : "+v"(r) : "v"(p), "v"(d0), "v"(d1) : "memory");                         \
        __syncthreads();                                                                                    \
        out[2 * i] = r, out[2 * i + 1] = s[i];                                                              \
    }
#define DS64(NAME, INSN)                                                                                    \
    KERNEL NAME(ARGS) {                                                                                     \
        __shared__ u64 s[256];                                                                              \
        int i = threadIdx.x;                                                                                \
        s[i] = a[2 * i] | (u64)a[2 * i + 1] << 32;                                                          \
        __syncthreads();                                                                                    \
        u64 r = 0xDEADBEEFDEADBEEFull, d0 = b[2 * i] | (u64)b[2 * i + 1] << 32;                             \
        u64 d1 = b[512 + 2 * i] | (u64)b[513 + 2 * i] << 32;                                                \
        unsigned p = LDS(&s[i]);                                                                            \
        asm volatile(INSN WAIT_DS : "+v"(r) : "v"(p), "v"(d0), "v"(d1) : "memory");                         \
        __syncthreads();                                                                                    \
        out[4 * i] = (unsigned)r, out[4 * i + 1] = r >> 32, out[4 * i + 2] = (unsigned)s[i];                \
        out[4 * i + 3] = s[i] >> 32;                                                                        \
    }

DS32(ds_rsub_rtn_u32, "ds_rsub_rtn_u32 %0, %1, %2")
DS32(ds_rsub_u32, "ds_rsub_u32 %1, %2")
DS32(ds_mskor_rtn_b32, "ds_mskor_rtn_b32 %0, %1, %2, %3")
DS32(ds_mskor_b32, "ds_mskor_b32 %1, %2, %3")
DS32(ds_min_rtn_f32, GFX9("ds_min_rtn_f32 %0, %1, %2") GFX12("ds_min_num_rtn_f32 %0, %1, %2"))
DS32(ds_max_rtn_f32, GFX9("ds_max_rtn_f32 %0, %1, %2") GFX12("ds_max_num_rtn_f32 %0, %1, %2"))
DS32(ds_max_f32, GFX9("ds_max_f32 %1, %2") GFX12("ds_max_num_f32 %1, %2"))
DS32(ds_pk_add_rtn_f16, "ds_pk_add_rtn_f16 %0, %1, %2")
DS32(ds_pk_add_bf16, "ds_pk_add_bf16 %1, %2")
DS32(ds_pk_add_rtn_bf16, "ds_pk_add_rtn_bf16 %0, %1, %2")
DS64(ds_rsub_rtn_u64, "ds_rsub_rtn_u64 %0, %1, %2")
DS64(ds_inc_rtn_u64, "ds_inc_rtn_u64 %0, %1, %2")
DS64(ds_dec_rtn_u64, "ds_dec_rtn_u64 %0, %1, %2")
DS64(ds_dec_u64, "ds_dec_u64 %1, %2")
DS64(ds_mskor_rtn_b64, "ds_mskor_rtn_b64 %0, %1, %2, %3")
DS64(ds_min_rtn_f64, GFX9("ds_min_rtn_f64 %0, %1, %2") GFX12("ds_min_num_rtn_f64 %0, %1, %2"))
DS64(ds_max_f64, GFX9("ds_max_f64 %1, %2") GFX12("ds_max_num_f64 %1, %2"))
DS64(ds_condxchg32_rtn_b64, "ds_condxchg32_rtn_b64 %0, %1, %2")
#if defined(__gfx1250__)
DS32(ds_cond_sub_rtn_u32, "ds_cond_sub_rtn_u32 %0, %1, %2")
DS32(ds_cond_sub_u32, "ds_cond_sub_u32 %1, %2")
DS32(ds_sub_clamp_rtn_u32, "ds_sub_clamp_rtn_u32 %0, %1, %2")
#else
DS32(ds_cmpst_rtn_f32, "ds_cmpst_rtn_f32 %0, %1, %2, %3")
DS32(ds_wrap_rtn_b32, "ds_wrap_rtn_b32 %0, %1, %2, %3")
DS64(ds_cmpst_rtn_f64, "ds_cmpst_rtn_f64 %0, %1, %2, %3")
DS64(ds_cmpst_f64, "ds_cmpst_f64 %1, %2, %3")
#endif

// Two exchanges a lane, lanes 0-63 (the rest idle): lane i's dwords at word 2i and 2i + 1 (pairs at 64-bit words i and
// i + 64, stride 64) start as a[...], take b[i] and b[256 + i]; out[4i ...] the returned pair, then the words.
KERNEL ds_exchange2(ARGS) {
    __shared__ unsigned s[512];
    int i = threadIdx.x;
    s[i] = a[i], s[256 + i] = a[256 + i];
    __syncthreads();
    if (i < 64) {
        u2 r;
        asm volatile(GFX9("ds_wrxchg2_rtn_b32 %0, %1, %2, %3 offset1:1") GFX12("ds_storexchg_2addr_rtn_b32 %0, %1, %2, %3 offset1:1") WAIT_DS
                     : "=v"(r)
                     : "v"(LDS(&s[2 * i])), "v"(b[i]), "v"(b[256 + i])
                     : "memory");
        out[4 * i] = r.x, out[4 * i + 1] = r.y;
    }
    __syncthreads();
    if (i < 64) out[4 * i + 2] = s[2 * i], out[4 * i + 3] = s[2 * i + 1];
}

KERNEL ds_exchange2_st64(ARGS) {
    __shared__ u64 s[256];
    int i = threadIdx.x;
    s[i] = a[2 * i] | (u64)a[2 * i + 1] << 32;
    __syncthreads();
    if (i < 64) {
        u4 r;
        u64 d0 = b[2 * i] | (u64)b[2 * i + 1] << 32, d1 = b[512 + 2 * i] | (u64)b[513 + 2 * i] << 32;
        asm volatile(GFX9("ds_wrxchg2st64_rtn_b64 %0, %1, %2, %3 offset1:1") GFX12("ds_storexchg_2addr_stride64_rtn_b64 %0, %1, %2, %3 offset1:1") WAIT_DS
                     : "=v"(r)
                     : "v"(LDS(&s[i])), "v"(d0), "v"(d1)
                     : "memory");
        out[8 * i] = r.x, out[8 * i + 1] = r.y, out[8 * i + 2] = r.z, out[8 * i + 3] = r.w;
    }
    __syncthreads();
    if (i < 64) {
        out[8 * i + 4] = (unsigned)s[i], out[8 * i + 5] = s[i] >> 32;
        out[8 * i + 6] = (unsigned)s[i + 64], out[8 * i + 7] = s[i + 64] >> 32;
    }
}

// Every lane counts itself in at one 64-bit LDS word (ds_inc_rtn_u64 below b[0]) and takes the maximum of a[i] as a
// float at another: out[i] the returned count, out[256 + i] the returned maximum, out[512 ...] the words after.
KERNEL ds_contention(ARGS) {
    __shared__ u64 c;
    __shared__ unsigned m;
    int i = threadIdx.x;
    if (i == 0) c = 0, m = 0xFF800000;
    __syncthreads();
    u64 lim = b[0], old;
    unsigned x = a[i], mo;
    asm volatile("ds_inc_rtn_u64 %0, %2, %3\n" GFX9("ds_max_rtn_f32 %1, %4, %5") GFX12("ds_max_num_rtn_f32 %1, %4, %5") WAIT_DS
                 : "=&v"(old), "=&v"(mo)
                 : "v"(LDS(&c)), "v"(lim), "v"(LDS(&m)), "v"(x)
                 : "memory");
    out[i] = (unsigned)old, out[256 + i] = mo;
    __syncthreads();
    if (i == 0) out[512] = (unsigned)c, out[513] = c >> 32, out[514] = m;
}

// Forward permute: lanes with an odd a[i] send b[i] to lane (5 lane + 3) % wave; out[i] what lane i gets (0x5555
// where inactive). Backward permute from lane (7 lane + 1) % wave by the active lanes into out[n + i], and (gfx1250)
// fetching inactive lanes too into out[2n + i].
KERNEL permutes(ARGS) {
    int i = blockIdx.x * blockDim.x + threadIdx.x, l = LANE;
    unsigned r = 0x5555, q = 0x5555, f = 0x5555, v = b[i];
    asm volatile("" : "+v"(v));
    if (a[i] & 1) {
        r = __builtin_amdgcn_ds_permute(4 * ((5 * l + 3) % warpSize), v);
        q = __builtin_amdgcn_ds_bpermute(4 * ((7 * l + 1) % warpSize), v);
        GFX12(f = __builtin_amdgcn_ds_bpermute_fi_b32(4 * ((7 * l + 1) % warpSize), v));
    }
    out[i] = r, out[n + i] = q, out[2 * n + i] = f;
}

// Transposing reads of 6-bit elements from LDS: LDS holds a[0..768]; lane l reads 96 bits at byte 12 ((5l) % wave),
// out[3l ...].
KERNEL ds_tr6(ARGS) {
    __shared__ unsigned s[768];
    int l = threadIdx.x;
    for (int k = l; k < 768; k += blockDim.x) s[k] = a[k];
    __syncthreads();
    u3 r;
    asm volatile(GFX9("ds_read_b96_tr_b6 %0, %1") GFX12("ds_load_tr6_b96 %0, %1") WAIT_DS
                 : "=v"(r)
                 : "v"(LDS(&s[3 * ((5 * l) % warpSize)]))
                 : "memory");
    out[3 * l] = r.x, out[3 * l + 1] = r.y, out[3 * l + 2] = r.z;
}

#if defined(__gfx1250__)
// Use different, permuted LDS addresses for each format so address and lane selection are observable.
KERNEL ds_tr_formats(ARGS) {
    __shared__ unsigned s[768];
    int l = threadIdx.x;
    for (int k = l; k < 768; k += blockDim.x) s[k] = a[k];
    __syncthreads();
    u2 tr4, tr8;
    u4 tr16;
    asm volatile("ds_load_tr4_b64 %0, %3\n ds_load_tr8_b64 %1, %4\n ds_load_tr16_b128 %2, %5" WAIT_DS
                 : "=&v"(tr4), "=&v"(tr8), "=&v"(tr16)
                 : "v"(LDS(&s[2 * ((5 * l) % 32)])), "v"(LDS(&s[64 + 2 * ((7 * l) % 32)])),
                   "v"(LDS(&s[128 + 4 * ((11 * l) % 32)]))
                 : "memory");
    reinterpret_cast<u2*>(out)[l] = tr4;
    reinterpret_cast<u2*>(out)[32 + l] = tr8;
    reinterpret_cast<u4*>(out + 128)[l] = tr16;
}
#endif

// A raw buffer resource of `bytes` bytes at p, in either architecture's layout.
__device__ i4 raw_resource(const void* p, unsigned bytes) {
    size_t q = (size_t)p;
#if defined(__gfx1250__)
    return i4{(int)q, (int)((q >> 32) & 0x1FFFFFF) | (int)(bytes << 25), (int)(bytes >> 7), 0};
#else
    return i4{(int)q, (int)(q >> 32), (int)bytes, 4 << 15};
#endif
}

// The 64-bit increment and decrement on global, flat and buffer memory: lane i's pair out[2i] starts as a[2i ...],
// data b[2i ...] (inc: global, dec: flat, inc: buffer for lanes past 128); the returned values go to out[512 + 2i].
KERNEL atomic_inc_dec_x2(ARGS) {
    int i = threadIdx.x;
    out[2 * i] = a[2 * i], out[2 * i + 1] = a[2 * i + 1];
    u64 d = b[2 * i] | (u64)b[2 * i + 1] << 32, r;
    u64* p = (u64*)out + i;
    if (i < 64) {
        asm volatile(GFX9("global_atomic_inc_x2 %0, %1, %2, off sc0") GFX12("global_atomic_inc_u64 %0, %1, %2, off" RTN) WAIT_VM
                     : "=v"(r)
                     : "v"(p), "v"(d)
                     : "memory");
    } else if (i < 128) {
        asm volatile(GFX9("flat_atomic_dec_x2 %0, %1, %2 sc0") GFX12("flat_atomic_dec_u64 %0, %1, %2" RTN) WAIT_VM "\n" GFX9("s_waitcnt lgkmcnt(0)") GFX12("s_wait_dscnt 0")
                     : "=v"(r)
                     : "v"(p), "v"(d)
                     : "memory");
    } else {
        i4 rs = raw_resource(out, 2048);
        r = d;
        asm volatile(GFX9("buffer_atomic_inc_x2 %0, %1, %2, 0 offen sc0") GFX12("buffer_atomic_inc_u64 %0, %1, %2, null offen" RTN) WAIT_VM
                     : "+v"(r)
                     : "v"(8 * i), "s"(rs)
                     : "memory");
    }
    out[512 + 2 * i] = (unsigned)r, out[513 + 2 * i] = r >> 32;
}

// Every lane counts itself in at out[0..2] with the 64-bit global increment below b[0]: out[2 + i] the returned value.
KERNEL atomic_inc_x2_contention(ARGS) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    u64 lim = b[0] | (u64)b[1] << 32, r;
    asm volatile(GFX9("global_atomic_inc_x2 %0, %1, %2, off sc0") GFX12("global_atomic_inc_u64 %0, %1, %2, off" RTN) WAIT_VM
                 : "=v"(r)
                 : "v"((u64*)out), "v"(lim)
                 : "memory");
    out[2 + i] = (unsigned)r;
}

#if defined(__gfx950__)
// A buffer resource over p: stride, num_records and word 3 (DST_SEL, NUM_FORMAT, DATA_FORMAT, ...).
__device__ i4 resource(const void* p, unsigned stride, unsigned records, unsigned word3) {
    size_t q = (size_t)p;
    return i4{(int)q, (int)((q >> 32) | stride << 16), (int)records, (int)word3};
}

// buffer_load_format_xyzw of record i of a (stride b[1], b[2] records, word 3 b[0]) into out[4i ...].
KERNEL format_load(ARGS) {
    int i = threadIdx.x;
    i4 r = resource(a, b[1], b[2], b[0]);
    u4 v;
    asm volatile("buffer_load_format_xyzw %0, %1, %2, 0 idxen" WAIT_VM : "=v"(v) : "v"(i), "s"(r) : "memory");
    out[4 * i] = v.x, out[4 * i + 1] = v.y, out[4 * i + 2] = v.z, out[4 * i + 3] = v.w;
}

// The d16 forms on record i: xyzw into out[8i], [8i + 1]; xyz into out[8i + 2] and the low half of out[8i + 3]
// (high half 0xAAAA kept); x into the high half of out[8i + 4] (low 0x5555 kept); x into the low half of out[8i + 5]
// (high 0x7777 kept).
KERNEL format_load_d16(ARGS) {
    int i = threadIdx.x;
    i4 r = resource(a, b[1], b[2], b[0]);
    u2 v, w = {0x11111111, 0xAAAA1111};
    unsigned h = 0x22225555, x = 0x77772222;
    asm volatile("buffer_load_format_d16_xyzw %0, %4, %5, 0 idxen\n buffer_load_format_d16_xyz %1, %4, %5, 0 idxen\n"
                 "buffer_load_format_d16_hi_x %2, %4, %5, 0 idxen\n buffer_load_format_d16_x %3, %4, %5, 0 idxen" WAIT_VM
                 : "=&v"(v), "+&v"(w), "+&v"(h), "+&v"(x)
                 : "v"(i), "s"(r)
                 : "memory");
    out[8 * i] = v.x, out[8 * i + 1] = v.y, out[8 * i + 2] = w.x, out[8 * i + 3] = w.y, out[8 * i + 4] = h;
    out[8 * i + 5] = x;
}

// buffer_store_format_xyzw of a[4i ...] to record i of out (stride b[1], b[2] records, word 3 b[0]); lanes past 32
// store only xy, as d16 (a[4i] packed).
KERNEL format_store(ARGS) {
    int i = threadIdx.x;
    i4 r = resource(out, b[1], b[2], b[0]);
    u4 v = {a[4 * i], a[4 * i + 1], a[4 * i + 2], a[4 * i + 3]};
    if (i < 32)
        asm volatile("buffer_store_format_xyzw %0, %1, %2, 0 idxen" WAIT_VM : : "v"(v), "v"(i), "s"(r) : "memory");
    else
        asm volatile("buffer_store_format_d16_xy %0, %1, %2, 0 idxen" WAIT_VM : : "v"(v.x), "v"(i), "s"(r) : "memory");
}

// tbuffer_load_format_xyzw (16_16_16_16 snorm) of record i of a (stride 8, b[2] records) into out[4i ...];
// tbuffer_load_format_d16_xy (10_11_11 float) of record i of a + 2048 (stride 4) into out[256 + i];
// tbuffer_store_format_xyz (8_8_8_8 unorm, so w stays) of b[4 + 4i ...] to record i of out + 1024 (stride 4).
KERNEL tbuffer(ARGS) {
    int i = threadIdx.x;
    i4 r = resource(a, 8, b[2], 4 << 15), q = resource((char*)a + 2048, 4, 64, 4 << 15);
    i4 s = resource((char*)out + 4096, 4, 64, 4 << 15);
    u4 v;
    unsigned h = 0x12345678;
    u3 st = {b[4 + 4 * i], b[5 + 4 * i], b[6 + 4 * i]};
    asm volatile("tbuffer_load_format_xyzw %0, %2, %3, 0 format:[BUF_DATA_FORMAT_16_16_16_16,BUF_NUM_FORMAT_SNORM] idxen\n"
                 "tbuffer_load_format_d16_xy %1, %2, %4, 0 format:[BUF_DATA_FORMAT_10_11_11,BUF_NUM_FORMAT_FLOAT] idxen\n"
                 "tbuffer_store_format_xyz %5, %2, %6, 0 format:[BUF_DATA_FORMAT_8_8_8_8,BUF_NUM_FORMAT_UNORM] idxen" WAIT_VM
                 : "=&v"(v), "+&v"(h)
                 : "v"(i), "s"(r), "s"(q), "v"(st), "s"(s)
                 : "memory");
    out[4 * i] = v.x, out[4 * i + 1] = v.y, out[4 * i + 2] = v.z, out[4 * i + 3] = v.w, out[256 + i] = h;
}

// Typed accesses without idxen, through resources of stride 0 (b[2] bytes of a to load, b[4] bytes of out + 4096
// to store; word 3 b[0]). Into out: buffer_load_format_xyzw at byte 16i (offen) to [4i ...]; buffer_load_format_x
// at soffset b[3] (plain) to [256 + i]; tbuffer_load_format_xyzw (16_16_16_16 snorm) at byte 8i (offen) to
// [320 + 4i ...]; tbuffer_load_format_d16_xy (10_11_11 float) at soffset b[3] + 4 (plain) to [576 + i]. Stores:
// buffer_store_format_xyzw of b[16 + 4i ...] at byte 16i (offen); lane 0's tbuffer_store_format_xy (16_16 unorm)
// of b[16], b[17] at soffset 700 + 4.
KERNEL typed_raw(ARGS) {
    int i = threadIdx.x;
    i4 r = resource(a, 0, b[2], b[0]), s = resource((char*)out + 4096, 0, b[4], b[0]);
    u4 v, t, st = {b[16 + 4 * i], b[17 + 4 * i], b[18 + 4 * i], b[19 + 4 * i]};
    unsigned x, h = 0x12345678, so = __builtin_amdgcn_readfirstlane(b[3]);
    asm volatile("buffer_load_format_xyzw %0, %4, %6, 0 offen\n buffer_load_format_x %1, off, %6, %7\n"
                 "tbuffer_load_format_xyzw %2, %5, %6, 0 format:[BUF_DATA_FORMAT_16_16_16_16,BUF_NUM_FORMAT_SNORM] offen\n"
                 "tbuffer_load_format_d16_xy %3, off, %6, %7 format:[BUF_DATA_FORMAT_10_11_11,BUF_NUM_FORMAT_FLOAT] offset:4\n"
                 "buffer_store_format_xyzw %8, %4, %9, 0 offen" WAIT_VM
                 : "=&v"(v), "=&v"(x), "=&v"(t), "+&v"(h)
                 : "v"(16 * i), "v"(8 * i), "s"(r), "s"(so), "v"(st), "s"(s)
                 : "memory");
    if (i == 0) {
        u2 p = {b[16], b[17]};
        asm volatile("tbuffer_store_format_xy %0, off, %1, %2 format:[BUF_DATA_FORMAT_16_16,BUF_NUM_FORMAT_UNORM] offset:4" WAIT_VM
                     :
                     : "v"(p), "s"(s), "s"(700)
                     : "memory");
    }
    out[4 * i] = v.x, out[4 * i + 1] = v.y, out[4 * i + 2] = v.z, out[4 * i + 3] = v.w, out[256 + i] = x;
    out[320 + 4 * i] = t.x, out[321 + 4 * i] = t.y, out[322 + 4 * i] = t.z, out[323 + 4 * i] = t.w;
    out[576 + i] = h;
}

// A swizzled resource over a (stride b[1], index stride 8 << b[0], b[2] records): lane i loads the dword at index i,
// offset 4 (i % 3) into out[i].
KERNEL swizzled_load(ARGS) {
    int i = threadIdx.x;
    i4 r = resource(a, b[1], b[2], 4 << 15 | b[0] << 21);
    r.y |= 1u << 31;
    u2 at = {(unsigned)i, 4u * (i % 3)};
    unsigned v;
    asm volatile("buffer_load_dword %0, %1, %2, 0 idxen offen" WAIT_VM : "=v"(v) : "v"(at), "s"(r) : "memory");
    out[i] = v;
}

// Buffer loads to LDS: lane l's unsigned byte at a + 3l to LDS dword l, its signed short at a + 2l + 1 to dword 64 + l
// and its dwordx3 at a + 12 l to dwords 128 + 4l (+ 0..2); out[0..384] the LDS after (dword 0x5A5A5A5A before).
KERNEL buffer_load_lds(ARGS) {
    __shared__ unsigned s[384];
    int l = threadIdx.x;
    for (int k = l; k < 384; k += 64) s[k] = 0x5A5A5A5A;
    __syncthreads();
    i4 r = resource(a, 0, 4096, 4 << 15);
    asm volatile("s_mov_b32 m0, %3\n buffer_load_ubyte %0, %4, 0 offen lds\n"
                 "s_mov_b32 m0, %5\n buffer_load_sshort %1, %4, 0 offen lds\n"
                 "s_mov_b32 m0, %6\n buffer_load_dwordx3 %2, %4, 0 offen lds" WAIT_VM
                 :
                 : "v"(3 * l), "v"(2 * l + 1), "v"(12 * l), "s"(LDS(s)), "s"(r), "s"(LDS(s + 64)), "s"(LDS(s + 128))
                 : "memory");
    __syncthreads();
    for (int k = l; k < 384; k += 64) out[k] = s[k];
}

// gfx950's global and scratch loads to LDS (their own opcodes): LDS starts as 0x5A5A5A5A, its 64-dword regions r get
// ubyte at a + 3l (r 0), sbyte at a + 3l + 1 (1), ushort at a + 2l + 1 (2), sshort at a + 2l (3), dword at a + 4l
// with offset 4 (to region 4 + 1 dword); from the lane's private words p[k] = a[16l + k]: dword p[3] (6) and the
// high half of p[5] as ushort (7, saddr form). out = LDS.
KERNEL load_lds_forms(ARGS) {
    __shared__ unsigned s[512];
    int l = threadIdx.x;
    for (int k = l; k < 512; k += 64) s[k] = 0x5A5A5A5A;
    unsigned pad[16];
    auto* priv = (__attribute__((address_space(5))) volatile unsigned*)pad;
    for (int k = 0; k < 16; ++k) priv[k] = a[16 * l + k];
    unsigned base = (unsigned)(size_t)priv;
    __syncthreads();
    const unsigned char* c = (const unsigned char*)a;
    asm volatile("s_mov_b32 m0, %5\n global_load_lds_ubyte %0, off\n s_waitcnt vmcnt(0)\n"
                 "s_mov_b32 m0, %6\n global_load_lds_sbyte %1, off\n s_waitcnt vmcnt(0)\n"
                 "s_mov_b32 m0, %7\n global_load_lds_ushort %2, off\n s_waitcnt vmcnt(0)\n"
                 "s_mov_b32 m0, %8\n global_load_lds_sshort %3, off\n s_waitcnt vmcnt(0)\n"
                 "s_mov_b32 m0, %9\n global_load_lds_dword %4, off offset:4\n s_waitcnt vmcnt(0)\n"
                 "s_mov_b32 m0, %10\n scratch_load_lds_dword %11, off\n s_waitcnt vmcnt(0)\n"
                 "s_mov_b32 m0, %12\n scratch_load_lds_ushort off, %13\n s_waitcnt vmcnt(0)"
                 :
                 : "v"(c + 3 * l), "v"(c + 3 * l + 1), "v"(c + 2 * l + 1), "v"(c + 2 * l), "v"(a + l),
                   "s"(LDS(s)), "s"(LDS(s + 64)), "s"(LDS(s + 128)), "s"(LDS(s + 192)), "s"(LDS(s + 256)),
                   "s"(LDS(s + 384)), "v"(base + 12), "s"(LDS(s + 448)), "s"(__builtin_amdgcn_readfirstlane(base + 22))
                 : "memory");
    __syncthreads();
    for (int k = l; k < 512; k += 64) out[k] = s[k];
}
#endif

#if defined(__gfx1250__)
// Conditional and clamped subtraction and float minimum / maximum on global (lanes 0-63), flat (64-127) and buffer
// (128-191) memory: lane i's dword out[i] starts as a[i], data b[i]; op by i % 4: cond_sub, sub_clamp, min_num,
// max_num. The returned values go to out[256 + i].
KERNEL atomics_gfx12(ARGS) {
    int i = threadIdx.x;
    out[i] = a[i];
    unsigned d = b[i], r = 0;
    unsigned* p = out + i;
    i4 rs = raw_resource(out, 1024);
#define OPS(SEG, A)                                                                                         \
    switch (i % 4) {                                                                                       \
    case 0: asm volatile(SEG "_atomic_cond_sub_u32 " A RTN WAIT_VM : "+v"(r) : "v"(p), "v"(d), "s"(rs), "v"(4 * i) : "memory"); break; \
    case 1: asm volatile(SEG "_atomic_sub_clamp_u32 " A RTN WAIT_VM : "+v"(r) : "v"(p), "v"(d), "s"(rs), "v"(4 * i) : "memory"); break; \
    case 2: asm volatile(SEG "_atomic_min_num_f32 " A RTN WAIT_VM : "+v"(r) : "v"(p), "v"(d), "s"(rs), "v"(4 * i) : "memory"); break; \
    default: asm volatile(SEG "_atomic_max_num_f32 " A RTN WAIT_VM : "+v"(r) : "v"(p), "v"(d), "s"(rs), "v"(4 * i) : "memory"); \
    }
    if (i < 64) {
        OPS("global", "%0, %1, %2, off")
    } else if (i < 128) {
        OPS("flat", "%0, %1, %2")
    } else if (i < 192) {
        r = d;
        OPS("buffer", "%0, %4, %3, null offen")
    }
    out[256 + i] = r;
}

// LDS barriers: word 0 starts with init and pending count b[0] - 1, phase 0; every lane arrives once with a count
// of 1 (returned states to out[2i ...]); word 1 likewise by the asynchronous arrival. out[512 ...] the words after.
KERNEL lds_barriers(ARGS) {
    __shared__ u64 bar[2];
    int i = threadIdx.x;
    if (i == 0) bar[0] = bar[1] = (u64)(b[0] - 1) << 32 | (b[0] - 1);
    __syncthreads();
    u64 one = 1, r;
    asm volatile("ds_atomic_barrier_arrive_rtn_b64 %0, %1, %2\n ds_atomic_async_barrier_arrive_b64 %3" WAIT_DS
                 : "=v"(r)
                 : "v"(LDS(&bar[0])), "v"(one), "v"(LDS(&bar[1]))
                 : "memory");
    out[2 * i] = (unsigned)r, out[2 * i + 1] = r >> 32;
    __syncthreads();
    if (i == 0) out[512] = (unsigned)bar[0], out[513] = bar[0] >> 32, out[514] = (unsigned)bar[1], out[515] = bar[1] >> 32;
}

// Global transposing reads: lane l reads at a + bytes x ((5l) % 32): tr4_b64 to out[2l ...], tr6_b96 to
// out[64 + 3l ...], tr8_b64 to out[160 + 2l ...], tr16_b128 to out[224 + 4l ...].
KERNEL global_tr(ARGS) {
    int l = threadIdx.x, m = (5 * l) % 32;
    const char* p = (const char*)a;
    u2 x, z;
    u3 y;
    u4 w;
    asm volatile("global_load_tr4_b64 %0, %4, off\n global_load_tr6_b96 %1, %5, off\n global_load_tr8_b64 %2, %6, off\n"
                 "global_load_tr16_b128 %3, %7, off" WAIT_VM
                 : "=&v"(x), "=&v"(y), "=&v"(z), "=&v"(w)
                 : "v"(p + 8 * m), "v"(p + 12 * m), "v"(p + 8 * m), "v"(p + 16 * m)
                 : "memory");
    out[2 * l] = x.x, out[2 * l + 1] = x.y, out[64 + 3 * l] = y.x, out[65 + 3 * l] = y.y, out[66 + 3 * l] = y.z;
    out[160 + 2 * l] = z.x, out[161 + 2 * l] = z.y;
    out[224 + 4 * l] = w.x, out[225 + 4 * l] = w.y, out[226 + 4 * l] = w.z, out[227 + 4 * l] = w.w;
}

// Monitored and cluster loads of lane l's a[4l ...] (b32, b64, b128 each) into out[12l ...]; the asynchronous
// cluster load of a[l] to LDS then out[384 + l]; add-tid load of a[2 + l] to out[416 + l] and store of l to
// out[448 + l].
KERNEL gfx12_loads(ARGS) {
    __shared__ unsigned s[32];
    int l = threadIdx.x;
    const unsigned* p = a + 4 * l;
    unsigned x, y;
    u2 v2, w2;
    u4 v4, w4;
    asm volatile("global_load_monitor_b32 %0, %6, off\n flat_load_monitor_b64 %2, %6\n global_load_monitor_b128 %4, %6, off\n"
                 "cluster_load_b32 %1, %6, off\n cluster_load_b64 %3, %6, off\n cluster_load_b128 %5, %6, off" WAIT_VM
                 "\n s_wait_dscnt 0"
                 : "=&v"(x), "=&v"(y), "=&v"(v2), "=&v"(w2), "=&v"(v4), "=&v"(w4)
                 : "v"(p)
                 : "memory");
    unsigned* o = out + 12 * l;
    o[0] = x, o[1] = v2.x, o[2] = v2.y, o[3] = v4.x, o[4] = v4.y, o[5] = v4.z, o[6] = v4.w;
    o[7] = y, o[8] = w2.x, o[9] = w2.y, o[10] = w4.x, o[11] = w4.w;
    asm volatile("cluster_load_async_to_lds_b32 %0, %1, off\n s_wait_asynccnt 0" : : "v"(LDS(&s[l])), "v"(a + l) : "memory");
    __syncthreads();
    out[384 + l] = s[l];
    unsigned t;
    asm volatile("global_load_addtid_b32 %0, %1 offset:8\n global_store_addtid_b32 %2, %3 offset:1792" WAIT_VM
                 "\n tensor_stop"
                 : "=&v"(t)
                 : "s"(a), "v"(l), "s"(out)
                 : "memory");
    out[416 + l] = t;
}

// Block loads and stores of v[40:71] (M0 the mask): registers k start as 1000 + k; the block of lane l at a + 128 l
// loads where b[0] has bit k; it goes to scratch with mask b[1], comes back with the same mask over registers set to
// 2000 + k, and is stored whole to out + 32 l. (The private array gives the kernel scratch for the block.)
KERNEL blocks(ARGS) {
    int l = threadIdx.x;
    unsigned pad[40];
    auto *priv = (__attribute__((address_space(5))) volatile unsigned *)pad;
    for (int k = 0; k < 40; ++k) priv[k] = k;
    asm volatile(
#define M(k) "v_mov_b32 v" #k ", 1000 + " #k " - 40\n"
        M(40) M(41) M(42) M(43) M(44) M(45) M(46) M(47) M(48) M(49) M(50) M(51) M(52) M(53) M(54) M(55)
        M(56) M(57) M(58) M(59) M(60) M(61) M(62) M(63) M(64) M(65) M(66) M(67) M(68) M(69) M(70) M(71)
        "s_mov_b32 m0, %1\n global_load_block v[40:71], %0, off\n s_wait_loadcnt 0\n"
        "s_mov_b32 m0, %2\n scratch_store_block %4, v[40:71], off\n s_wait_storecnt 0\n"
#undef M
#define M(k) "v_mov_b32 v" #k ", 2000 + " #k " - 40\n"
        M(40) M(41) M(42) M(43) M(44) M(45) M(46) M(47) M(48) M(49) M(50) M(51) M(52) M(53) M(54) M(55)
        M(56) M(57) M(58) M(59) M(60) M(61) M(62) M(63) M(64) M(65) M(66) M(67) M(68) M(69) M(70) M(71)
        "scratch_load_block v[40:71], %4, off\n s_wait_loadcnt 0\n"
        "s_mov_b32 m0, -1\n global_store_block %3, v[40:71], off\n s_wait_storecnt 0"
        :
        : "v"(a + 32 * l), "s"(__builtin_amdgcn_readfirstlane(b[0])), "s"(__builtin_amdgcn_readfirstlane(b[1])), "v"(out + 32 * l), "v"(0)
        : "memory", "v40", "v41", "v42", "v43", "v44", "v45", "v46", "v47", "v48", "v49", "v50", "v51", "v52",
          "v53", "v54", "v55", "v56", "v57", "v58", "v59", "v60", "v61", "v62", "v63", "v64", "v65", "v66", "v67",
          "v68", "v69", "v70", "v71");
#undef M
}
#endif
