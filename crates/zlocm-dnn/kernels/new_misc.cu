// MIOpen's element-wise and indexing operations cuDNN lacks: concatenation (a strided copy of any element size),
// getitem's backward pass (index building and scatter-add, as MIOpen's MIOpenGetitem.cpp), rotary position
// embedding, PReLU's backward pass, gated linear units and the k-th smallest value along a dimension.
#include "amd_math.h"
#include "common.cuh"

// MIOpen's float_to_bfloat16 (bfloat16_dev.hpp:65-111) as these operations' solvers build it, without
// MIOPEN_USE_RNE_BFLOAT16: the float's high half, a NaN whose low half is nonzero keeping a low mantissa bit.
__device__ __forceinline__ __nv_bfloat16 bf16_trunc(float v) {
    uint32_t u = __float_as_uint(v);
    if ((~u & 0x7f800000u) == 0 && (u & 0xffffu) != 0) u |= 0x10000u;
    return __ushort_as_bfloat16((unsigned short)(u >> 16));
}

// CVT_ACCUM2FLOAT of these kernels: to nearest for half, truncating for bfloat16.
template <class T> __device__ __forceinline__ T from_hip(float v) { return from_f<T>(v); }
template <> __device__ __forceinline__ __nv_bfloat16 from_hip<__nv_bfloat16>(float v) { return bf16_trunc(v); }

// Copies the elements of `src` (lengths of `dst`) to `dst`, both strided, elements of `esize` bytes.
extern "C" __global__ void copy_elems(Tensor src, const char* sp, Tensor dst, char* dp, int esize) {
    GRID_LOOP(i, dst.numel()) {
        int64_t s = src.offset(i), d = dst.offset(i);
        switch (esize) {
        case 1: dp[d] = sp[s]; break;
        case 2: reinterpret_cast<uint16_t*>(dp)[d] = reinterpret_cast<const uint16_t*>(sp)[s]; break;
        case 4: reinterpret_cast<uint32_t*>(dp)[d] = reinterpret_cast<const uint32_t*>(sp)[s]; break;
        default: reinterpret_cast<uint64_t*>(dp)[d] = reinterpret_cast<const uint64_t*>(sp)[s]; break;
        }
    }
}

// MIOpen's tensor_view_t<5>: strides, then lengths.
struct View5 {
    uint64_t stride[5];
    uint64_t size[5];
};

// MIOpen's tensor_layout_t<5> of the linear index `idx` over `v`'s lengths.
__device__ __forceinline__ void layout5(const View5& v, uint64_t idx, uint64_t* l) {
    for (int i = 4; i > 1; --i) {
        l[i] = idx % v.size[i];
        idx /= v.size[i];
    }
    l[1] = idx % v.size[1];
    l[0] = idx / v.size[1];
}

__device__ __forceinline__ uint64_t at5(const View5& v, const uint64_t* l) {
    uint64_t o = 0;
    for (int i = 0; i < 5; ++i) o += v.stride[i] * l[i];
    return o;
}

// GetItemBuildIndices: index `dim_offset` of the getitem, its values made non-negative into the workspace
// (`element_index`), an out-of-range value stored as -1 there and setting error[dim_offset] to -1 (`err_kind` 0:
// int32, 1: int64, 2: float); thread 0 records the indexed dimension.
template <class IDX>
__device__ void build_indices(const IDX* index, IDX* element_index, void* error, int err_kind, int32_t index_dim,
                              int32_t index_count, int32_t dim_size, View5 index_tv, int32_t dim_offset,
                              int32_t dim_info_offset) {
    uint64_t gid = (uint64_t)blockIdx.x * blockDim.x + threadIdx.x;
    uint64_t l[5];
    layout5(index_tv, gid, l);
    if (l[0] >= index_tv.size[0]) return;
    IDX v = index[at5(index_tv, l)];
    if (v >= 0 && v < dim_size) {
        element_index[gid * index_count + dim_offset] = v;
    } else if (v >= -dim_size && v < 0) {
        element_index[gid * index_count + dim_offset] = v + dim_size;
    } else {
        element_index[gid * index_count + dim_offset] = -1;
        if (error) {
            if (err_kind == 0) reinterpret_cast<int32_t*>(error)[dim_offset] = -1;
            else if (err_kind == 1) reinterpret_cast<int64_t*>(error)[dim_offset] = -1;
            else reinterpret_cast<float*>(error)[dim_offset] = -1.f;
        }
    }
    if (gid == 0) element_index[dim_info_offset + dim_offset] = index_dim;
}

extern "C" __global__ void getitem_build_i32(const int32_t* index, int32_t* element_index, void* error, int err_kind,
                                             int32_t index_dim, int32_t index_count, int32_t dim_size,
                                             View5 index_tv, int32_t dim_offset, int32_t dim_info_offset) {
    build_indices(index, element_index, error, err_kind, index_dim, index_count, dim_size, index_tv, dim_offset,
                  dim_info_offset);
}
extern "C" __global__ void getitem_build_i64(const int64_t* index, int64_t* element_index, void* error, int err_kind,
                                             int32_t index_dim, int32_t index_count, int32_t dim_size,
                                             View5 index_tv, int32_t dim_offset, int32_t dim_info_offset) {
    build_indices(index, element_index, error, err_kind, index_dim, index_count, dim_size, index_tv, dim_offset,
                  dim_info_offset);
}

__device__ __forceinline__ void add_to(float* p, float v) { atomicAdd(p, v); }
__device__ __forceinline__ void add_to(double* p, double v) { atomicAdd(p, v); }
__device__ __forceinline__ void add_to(__half* p, __half v) { atomicAdd(p, v); }
// hip_atomic.hpp:44-64's compare-and-swap of the 32-bit word holding the element: the element widened to float, dy
// added in float, the sum truncated to its high half. dy is widened as a bfloat16 (its bits the high half of a float);
// MIOpen 7.2.4 reaches this overload with bfloat16 as `ushort` and converts dy's bits to float as an integer
// (ARCHITECTURE.md, deliberate deviations).
__device__ __forceinline__ void add_to(__nv_bfloat16* p, __nv_bfloat16 v) {
    const float val = __uint_as_float((unsigned)__bfloat16_as_ushort(v) << 16);
    const bool high = ((uintptr_t)p & 2) != 0;
    unsigned int* w = (unsigned int*)((uintptr_t)p & ~(uintptr_t)3);
    unsigned int cur = *w, expected;
    do {
        expected = cur;
        unsigned int c = high ? cur >> 16 : cur & 0xffffu;
        unsigned int next = __float_as_uint(__fadd_rn(__uint_as_float(c << 16), val)) >> 16;
        cur = atomicCAS(w, expected, high ? (cur & 0xffffu) | (next << 16) : (cur & 0xffff0000u) | next);
    } while (cur != expected);
}

// GetitemBwd: each element of dy added to the element of dx its indices select, atomically (MIOpenGetitem.cpp:124):
// where several elements of dy select one of dx, the order of their additions is the threads' as they come, on
// gfx950 as here. `offset` moves dx's index along dimension 0; an element whose index value is out of range, or
// whose dx index falls outside dx's (sliced) lengths, adds nothing.
template <class T, class IDX>
__device__ void getitem_bwd(const T* dy, const IDX* element_index, T* dx, int32_t start_dim, int32_t index_count,
                            View5 dy_tv, View5 dx_tv, int32_t dim_info_offset, int32_t offset) {
    uint64_t gid = (uint64_t)blockIdx.x * blockDim.x + threadIdx.x;
    uint64_t l[5], idx[5];
    layout5(dy_tv, gid, l);
    if (l[0] >= dy_tv.size[0]) return;
    for (int i = 0; i < 5; ++i) idx[i] = l[i];
    if (index_count > 0) {
        int32_t cursor = (int32_t)l[start_dim];
        int32_t i = start_dim, j = 0;
        for (; i < start_dim + index_count; ++i, ++j) {
            uint64_t d = (uint64_t)element_index[dim_info_offset + j];
            IDX v = element_index[(cursor * index_count) + j];
            if (v < 0 || d >= 5) return;
            idx[d] = (uint64_t)v;
        }
        i = (int32_t)element_index[dim_info_offset + index_count - 1] + 1;
        cursor = start_dim + 1;
        for (; i < 5 && cursor < 5; ++i, ++cursor) idx[i] = l[cursor];
    }
    idx[0] += offset;
    for (int i = 0; i < 5; ++i)
        if (idx[i] >= dx_tv.size[i]) return;
    add_to(&dx[at5(dx_tv, idx)], dy[at5(dy_tv, l)]);
}

template <class T>
__device__ void getitem_bwd_i32_impl(const T* dy, const int32_t* e, T* dx, int32_t s, int32_t c, View5 a, View5 b,
                                     int32_t o1, int32_t o2) {
    getitem_bwd<T, int32_t>(dy, e, dx, s, c, a, b, o1, o2);
}
template <class T>
__device__ void getitem_bwd_i64_impl(const T* dy, const int64_t* e, T* dx, int32_t s, int32_t c, View5 a, View5 b,
                                     int32_t o1, int32_t o2) {
    getitem_bwd<T, int64_t>(dy, e, dx, s, c, a, b, o1, o2);
}
INSTANTIATE(getitem_bwd_i32,
            (const T* dy, const int32_t* e, T* dx, int32_t s, int32_t c, View5 a, View5 b, int32_t o1, int32_t o2),
            (dy, e, dx, s, c, a, b, o1, o2))
INSTANTIATE(getitem_bwd_i64,
            (const T* dy, const int64_t* e, T* dx, int32_t s, int32_t c, View5 a, View5 b, int32_t o1, int32_t o2),
            (dy, e, dx, s, c, a, b, o1, o2))

// `-v` of MIOpenRoPE.cpp:48, 77 before the conversion to float: the sign flipped, in every type. MIOpen 7.2.4 reads
// bfloat16 as `ushort` and negates its bits as an integer (ARCHITECTURE.md, deliberate deviations).
template <class T> __device__ __forceinline__ float rope_neg(T v) { return -to_f(v); }

// `(input * cos_val) + (input_rotate_half * sin_val)` (MIOpenRoPE.cpp:54, 83) as hipcc builds it on gfx950: for
// float both products rounded (one v_pk_mul_f32), then added; for half and bfloat16 the second product rounded and
// the first fused into it (v_fma_mix, v_pk_fma_f32).
template <class T> __device__ __forceinline__ float rope_sum(float v, float c, float o, float s) {
    return fmaf(v, c, __fmul_rn(o, s));
}
template <> __device__ __forceinline__ float rope_sum<float>(float v, float c, float o, float s) {
    return __fadd_rn(__fmul_rn(v, c), __fmul_rn(o, s));
}
template <> __device__ __forceinline__ float rope_sum<double>(float v, float c, float o, float s) {
    return __fadd_rn(__fmul_rn(v, c), __fmul_rn(o, s));
}

// Rotary embedding over the elements in row-major order (MIOpenRoPE.cpp): y = x cos + rotate_half(x) sin,
// rotate_half pairing even element i with i + 1 (-x[i+1]) and odd i with i - 1 (x[i-1]); cos and sin repeat every
// `rotary` elements. `backward` gives MIOpen's backward pass: dx = dy cos + (dy[i+1] for even, -dy[i-1] for odd)
// times the sine of the paired frequency. Elements MIOpen would read past the tensors count as zeros.
template <class T>
__device__ void rope_impl(Tensor xt, const T* x, Tensor ct, const T* c, Tensor st, const T* s, Tensor yt, T* y,
                          int64_t rotary, int backward) {
    int64_t n = xt.numel();
    GRID_LOOP(i, n) {
        float v = to_f(x[xt.offset(i)]);
        int64_t f = i % rotary;
        float other = 0.f;
        if (i % 2 == 0) {
            if (i + 1 < n) {
                T o = x[xt.offset(i + 1)];
                other = backward ? to_f(o) : rope_neg(o);
            }
        } else {
            T o = x[xt.offset(i - 1)];
            other = backward ? rope_neg(o) : to_f(o);
        }
        float cv = to_f(c[ct.offset(f)]);
        float sv;
        if (backward) {
            int64_t g = (f % 2 == 0) ? f + 1 : f - 1;
            sv = g < rotary ? to_f(s[st.offset(g)]) : 0.f;
        } else {
            sv = to_f(s[st.offset(f)]);
        }
        y[yt.offset(i)] = from_hip<T>(rope_sum<T>(v, cv, other, sv));
    }
}
INSTANTIATE(rope,
            (Tensor xt, const T* x, Tensor ct, const T* c, Tensor st, const T* s, Tensor yt, T* y, int64_t rotary,
             int backward),
            (xt, x, ct, c, st, s, yt, y, rotary, backward))

// PReLU's input gradient: dx = dy where x > 0, else weight dy; the weight is the element's channel's (dimension 1,
// `channels` of them) or the single one.
template <class T>
__device__ void prelu_dx_impl(Tensor xt, const T* x, Tensor wt, const T* w, Tensor gt, const T* g, Tensor dxt, T* dx,
                              int64_t channels, int64_t inner) {
    GRID_LOOP(i, xt.numel()) {
        float xv = to_f(x[xt.offset(i)]);
        float gv = to_f(g[gt.offset(i)]);
        int64_t c = channels > 1 ? (i / inner) % channels : 0;
        float wv = to_f(w[wt.offset(c)]);
        dx[dxt.offset(i)] = from_hip<T>(xv > 0.f ? gv : __fmul_rn(wv, gv));
    }
}
INSTANTIATE(prelu_dx,
            (Tensor xt, const T* x, Tensor wt, const T* w, Tensor gt, const T* g, Tensor dxt, T* dx, int64_t channels,
             int64_t inner),
            (xt, x, wt, w, gt, g, dxt, dx, channels, inner))

// MIOpen's block_reduce of a sum over 256 threads as gfx950 runs it (kernels/block_reduce.hpp, warp_reduce.hpp):
// each wavefront of 64 adds lane l + d into lane l for d = 32, 16, ..., 1, then the first wavefront does the same
// over the four wavefront sums and 60 zeros, which turn a -0 sum +0. Thread 0 gets the sum; blocks of 256 threads.
__device__ float prelu_block_sum(float v) {
    __shared__ float sh[256];
    __shared__ float wsum[4];
    const int t = threadIdx.x, lane = t % 64, w = t / 64;
    sh[t] = v;
    __syncthreads();
    for (int d = 32; d >= 1; d >>= 1) {
        float o = lane < d ? sh[t + d] : 0.f;
        __syncthreads();
        if (lane < d) sh[t] += o;
        __syncthreads();
    }
    if (t < 4) wsum[t] = __fadd_rn(sh[t * 64], 0.f);
    __syncthreads();
    if (t == 0) return (wsum[0] + wsum[2]) + (wsum[1] + wsum[3]);
    return 0.f;
}

// PReLU's per-element weight gradients (MIOpen's PReLUBackward phase 1): ws[i] = x > 0 ? 0 : x dy, in float, i
// the element's row-major index.
template <class T>
__device__ void prelu_collect_impl(Tensor xt, const T* x, Tensor gt, const T* g, float* ws) {
    GRID_LOOP(i, xt.numel()) {
        float xv = to_f(x[xt.offset(i)]);
        ws[i] = xv > 0.f ? 0.f : __fmul_rn(xv, to_f(g[gt.offset(i)]));
    }
}
INSTANTIATE(prelu_collect, (Tensor xt, const T* x, Tensor gt, const T* g, float* ws), (xt, x, gt, g, ws))

// MIOpen's ReduceSumFLOATACCUM: out[block] = the sum of in[block * 256 ..][.. 256] (zeros past n).
extern "C" __global__ void prelu_reduce_acc(const float* in, float* out, uint64_t n) {
    uint64_t gid = (uint64_t)blockIdx.x * blockDim.x + threadIdx.x;
    float v = prelu_block_sum(gid < n ? in[gid] : 0.f);
    if (threadIdx.x == 0) out[blockIdx.x] = v;
}

// MIOpen's ReduceSum, the last step of a single weight's gradient: one block over n <= 256 sums into dw.
template <class T>
__device__ void prelu_reduce_out_impl(const float* in, Tensor dwt, T* dw, uint64_t n) {
    uint64_t gid = (uint64_t)blockIdx.x * blockDim.x + threadIdx.x;
    float v = prelu_block_sum(gid < n ? in[gid] : 0.f);
    if (threadIdx.x == 0) dw[dwt.offset(blockIdx.x)] = from_hip<T>(v);
}
INSTANTIATE(prelu_reduce_out, (const float* in, Tensor dwt, T* dw, uint64_t n), (in, dwt, dw, n))

// MIOpen's Reduce1dSum: weight c's gradient, one block of a wavefront (REDUCE_SIZE `warpSizeCTX`, 64 on gfx950,
// backward_prelu_multi_weights.cpp:38) each; each lane sums its strided share of the channel's elements in double,
// then the wavefront sums the lanes' floats (block_reduce.hpp:76-77: warp_reduce alone, lane l += lane l + d for
// d = 32 down to 1).
template <class T>
__device__ void prelu_reduce_1d_impl(const float* in, Tensor dwt, T* dw, uint64_t numel, uint64_t inner,
                                     uint64_t outer) {
    __shared__ float sh[64];
    const uint64_t c = blockIdx.x;
    const int t = threadIdx.x;
    double s = 0.0;
    for (uint64_t i = t; i < outer * inner; i += blockDim.x)
        s += (double)in[i / inner * numel * inner + c * inner + i % inner];
    sh[t] = (float)s;
    __syncthreads();
    for (int d = 32; d >= 1; d >>= 1) {
        float o = t < d ? sh[t + d] : 0.f;
        __syncthreads();
        if (t < d) sh[t] = __fadd_rn(sh[t], o);
        __syncthreads();
    }
    if (t == 0) dw[dwt.offset(c)] = from_hip<T>(sh[0]);
}
INSTANTIATE(prelu_reduce_1d, (const float* in, Tensor dwt, T* dw, uint64_t numel, uint64_t inner, uint64_t outer),
            (in, dwt, dw, numel, inner, outer))

// MIOpen's sigmoid 1 / (1 + exp(-v)) (MIOpenGLU.cpp:34), with ocml's exp.
__device__ __forceinline__ float sigmoidf(float v) { return __fdiv_rn(1.f, __fadd_rn(1.f, zlocm_amd::expf(-v))); }

// GLU over two halves `a` and `b` of the input (views of the output's lengths): y = a sigmoid(b).
template <class T>
__device__ void glu_fwd_impl(Tensor at, const T* a, Tensor bt, const T* b, Tensor yt, T* y) {
    GRID_LOOP(i, yt.numel()) {
        y[yt.offset(i)] = from_f<T>(__fmul_rn(to_f(a[at.offset(i)]), sigmoidf(to_f(b[bt.offset(i)]))));
    }
}
INSTANTIATE(glu_fwd, (Tensor at, const T* a, Tensor bt, const T* b, Tensor yt, T* y), (at, a, bt, b, yt, y))

// GLU's gradient: da = sigmoid(b) dy, db = (1 - sigmoid(b)) sigmoid(b) dy a, multiplied left to right
// (MIOpenGLU.cpp:67-69).
template <class T>
__device__ void glu_bwd_impl(Tensor at, const T* a, Tensor bt, const T* b, Tensor gt, const T* g, Tensor dat, T* da,
                             Tensor dbt, T* db) {
    GRID_LOOP(i, gt.numel()) {
        float av = to_f(a[at.offset(i)]);
        float s = sigmoidf(to_f(b[bt.offset(i)]));
        float gv = to_f(g[gt.offset(i)]);
        da[dat.offset(i)] = from_f<T>(__fmul_rn(s, gv));
        db[dbt.offset(i)] = from_f<T>(__fmul_rn(__fmul_rn(__fmul_rn(__fsub_rn(1.f, s), s), gv), av));
    }
}
INSTANTIATE(glu_bwd,
            (Tensor at, const T* a, Tensor bt, const T* b, Tensor gt, const T* g, Tensor dat, T* da, Tensor dbt,
             T* db),
            (at, a, bt, b, gt, g, dat, da, dbt, db))

// Order-preserving unsigned encodings of the element types (radix.hpp:58-94), every NaN the largest. MIOpen 7.2.4
// reads bfloat16 as `ushort`, whose `isnan` of an integer never holds, so its NaNs with the sign set rank below
// -infinity (ARCHITECTURE.md, deliberate deviations); here they are a NaN as for float and half.
__device__ __forceinline__ uint64_t enc(float v) {
    uint32_t b = __float_as_uint(v);
    return isnan(v) ? 0xffffffffu : (b & 0x80000000u) ? ~b : (b | 0x80000000u);
}
__device__ __forceinline__ uint64_t enc(double v) {
    uint64_t b = (uint64_t)__double_as_longlong(v);
    return isnan(v) ? ~0ull : (b & 0x8000000000000000ull) ? ~b : (b | 0x8000000000000000ull);
}
__device__ __forceinline__ uint64_t enc(__half v) {
    uint16_t b = __half_as_ushort(v);
    return __hisnan(v) ? 0xffffu : (b & 0x8000u) ? (uint16_t)~b : (uint16_t)(b | 0x8000u);
}
__device__ __forceinline__ uint64_t enc(__nv_bfloat16 v) {
    uint16_t b = __bfloat16_as_ushort(v);
    return (b & 0x7fffu) > 0x7f80u ? 0xffffu : (b & 0x8000u) ? (uint16_t)~b : (uint16_t)(b | 0x8000u);
}

// The k-th smallest (1-based) of each row along a dimension, one block a row, by radix selection on the encoded
// values 4 bits at a time, which selects the element MIOpenKthvalue.cpp's 2-bit selection does; its index is the
// first position holding it, where MIOpen's, for equal encodings, is whichever thread's store to shared memory lands
// last (MIOpenKthvalue.cpp:118-131). `base` addresses the rows (the input with the dimension's length 1), `stride`
// steps along the dimension.
template <class T>
__device__ void kthvalue_impl(Tensor base, const T* x, int64_t stride, int64_t len, uint64_t k, Tensor yt, T* y,
                              Tensor it, uint64_t* indices) {
    __shared__ unsigned long long counts[16];
    __shared__ uint64_t desired, mask, kk;
    __shared__ unsigned long long first;
    int64_t row = blockIdx.x;
    const T* p = x + base.offset(row);
    if (threadIdx.x == 0) {
        desired = 0;
        mask = 0;
        kk = k;
        first = ~0ull;
    }
    const int bits = sizeof(T) * 8;
    for (int pos = bits - 4; pos >= 0; pos -= 4) {
        if (threadIdx.x < 16) counts[threadIdx.x] = 0;
        __syncthreads();
        for (int64_t i = threadIdx.x; i < len; i += blockDim.x) {
            uint64_t v = enc(p[i * stride]);
            if ((v & mask) == desired) atomicAdd(&counts[(v >> pos) & 15], 1ull);
        }
        __syncthreads();
        if (threadIdx.x == 0) {
            for (int j = 0; j < 16; ++j) {
                if (counts[j] < kk) {
                    kk -= counts[j];
                    continue;
                }
                desired |= (uint64_t)j << pos;
                mask |= (uint64_t)15 << pos;
                break;
            }
        }
        __syncthreads();
    }
    for (int64_t i = threadIdx.x; i < len; i += blockDim.x) {
        if (enc(p[i * stride]) == desired) atomicMin(&first, (unsigned long long)i);
    }
    __syncthreads();
    if (threadIdx.x == 0) {
        y[yt.offset(row)] = p[first * stride];
        indices[it.offset(row)] = first;
    }
}
INSTANTIATE(kthvalue,
            (Tensor base, const T* x, int64_t stride, int64_t len, uint64_t k, Tensor yt, T* y, Tensor it,
             uint64_t* indices),
            (base, x, stride, len, k, yt, y, it, indices))
