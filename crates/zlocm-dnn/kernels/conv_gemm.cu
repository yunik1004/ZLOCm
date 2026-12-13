// MIOpen's GEMM convolution solvers' kernels (src/solver/conv/gemm.cpp, gemm_bwd.cpp, gemm_wrw.cpp) besides the GEMMs,
// which run on rocBLAS (src/rocblas.rs): Im2ColGPU (src/kernels/MIOpenIm2d2Col.cl, MIOpenIm3d2Col.cpp),
// transpose_NCHW2CNHW and transpose_CNHW2NCHW (src/kernels/MIOpenUtilKernels4.cl) and Col2ImGPU
// (src/kernels/MIOpenCol2Im{2,3}d.cpp), on packed NCHW / NCDHW tensors addressed as MIOpen's invokers address them
// (image i at i * C * spatial). Im2col and the transposes copy elements, so they equal MIOpen's bit for bit.
#include "common.cuh"

struct GemmParams {
    int64_t n, c, k, groups;
    int64_t i[3], o[3], f[3];
    int32_t pad[3], stride[3], dil[3];
};

// The input element im2col puts at row (c, fz, fy, fx), column (oz, oy, ox) of image n; 0 in the padding.
template <class T>
__device__ __forceinline__ T im2col_at(const T* x, const GemmParams& p, int64_t n, int64_t c, const int64_t* f,
                                       const int64_t* o) {
    int64_t off = n * p.c + c;
    for (int d = 0; d < 3; ++d) {
        int64_t at = o[d] * p.stride[d] - p.pad[d] + f[d] * p.dil[d];
        if (at < 0 || at >= p.i[d]) return from_acc<T>(0);
        off = off * p.i[d] + at;
    }
    return x[off];
}

// Col2Im3dU (Col2Im2dU is its depth-1 case): each element of image n of dx sums, in float, the columns that hold
// it, depth, then height, then width ascending; half and bfloat16 results above the type's largest value are that
// value.
template <class T> __device__ __forceinline__ T col2im_out(typename Acc<T>::type v) { return from_acc<T>(v); }
template <> __device__ __forceinline__ __half col2im_out<__half>(float v) {
    return v > 65504.0f ? __float2half(65504.0f) : __float2half(v);
}
template <> __device__ __forceinline__ __nv_bfloat16 col2im_out<__nv_bfloat16>(float v) {
    return v > __uint_as_float(0x7f7f0000u) ? __ushort_as_bfloat16(0x7f7f) : __float2bfloat16(v);
}
template <class T> __device__ void col2im_impl(const T* col, T* dx, GemmParams p, int64_t n) {
    const int64_t isp = p.i[0] * p.i[1] * p.i[2], osp = p.o[0] * p.o[1] * p.o[2];
    const int64_t fsp = p.f[0] * p.f[1] * p.f[2];
    GRID_LOOP(gid, p.c * isp) {
        int64_t ch = gid / isp, pix = gid % isp;
        int64_t im[3] = {pix / (p.i[1] * p.i[2]) + p.pad[0], (pix / p.i[2]) % p.i[1] + p.pad[1], pix % p.i[2] + p.pad[2]};
        int64_t lo[3], hi[3];
        for (int d = 0; d < 3; ++d) {
            int64_t span = (int64_t)p.dil[d] * (p.f[d] - 1) + 1;
            lo[d] = im[d] < span ? 0 : (im[d] - span) / p.stride[d] + 1;
            hi[d] = min(p.o[d], im[d] / p.stride[d] + 1);
        }
        const T* cc = col + ch * osp * fsp;
        typename Acc<T>::type tmp = 0;
        for (int64_t cz = lo[0]; cz < hi[0]; ++cz)
            for (int64_t cy = lo[1]; cy < hi[1]; ++cy)
                for (int64_t cx = lo[2]; cx < hi[2]; ++cx) {
                    int64_t rz = im[0] - cz * p.stride[0], ry = im[1] - cy * p.stride[1], rx = im[2] - cx * p.stride[2];
                    if (rz % p.dil[0] == 0 && ry % p.dil[1] == 0 && rx % p.dil[2] == 0) {
                        int64_t r = ((rz / p.dil[0]) * p.f[1] + ry / p.dil[1]) * p.f[2] + rx / p.dil[2];
                        tmp += to_acc(cc[r * osp + (cz * p.o[1] + cy) * p.o[2] + cx]);
                    }
                }
        dx[n * p.c * isp + gid] = col2im_out<T>(tmp);
    }
}
INSTANTIATE(col2im, (const T* col, T* dx, GemmParams p, int64_t n), (col, dx, p, n))

// Im2ColGPU for image n (`im` at element n * C * input spatial): col[(c * fsp + r) * osp + pix], the filter tap r
// (depth, height, width) and output pixel pix row-major, 0 in the padding.
template <class T> __device__ void im2col_impl(const T* x, T* col, GemmParams p, int64_t n) {
    const int64_t osp = p.o[0] * p.o[1] * p.o[2], fsp = p.f[0] * p.f[1] * p.f[2];
    GRID_LOOP(idx, p.c * fsp * osp) {
        int64_t pix = idx % osp, row = idx / osp, r = row % fsp, c = row / fsp;
        int64_t o[3] = {pix / (p.o[1] * p.o[2]), (pix / p.o[2]) % p.o[1], pix % p.o[2]};
        int64_t f[3] = {r / (p.f[1] * p.f[2]), (r / p.f[2]) % p.f[1], r % p.f[2]};
        col[idx] = im2col_at(x, p, n, c, f, o);
    }
}
INSTANTIATE(im2col, (const T* x, T* col, GemmParams p, int64_t n), (x, col, p, n))

// The arguments of transpose_NCHW2CNHW and transpose_CNHW2NCHW (`utilocl.cpp:790-1050`): the CNHW side is
// [c][n][h_c][w_c]; the NCHW side [n][c][h_n][w_n], sampled at (h * h_stride, w * w_stride); offsets in elements.
struct Transpose {
    int64_t in_off, out_off;
    int32_t n, c, h_n, w_n, h_c, w_c, h_stride, w_stride;
};

// out (CNHW) = in (NCHW) at the strided positions.
template <class T> __device__ void nchw2cnhw_impl(const T* in, T* out, Transpose t) {
    const int64_t hw_c = (int64_t)t.h_c * t.w_c, hw_n = (int64_t)t.h_n * t.w_n;
    GRID_LOOP(idx, (int64_t)t.c * t.n * hw_c) {
        int64_t hw = idx % hw_c, n = (idx / hw_c) % t.n, c = idx / hw_c / t.n;
        int64_t h = hw / t.w_c, w = hw % t.w_c;
        out[t.out_off + idx] = in[t.in_off + (n * t.c + c) * hw_n + h * t.h_stride * t.w_n + w * t.w_stride];
    }
}
INSTANTIATE(nchw2cnhw, (const T* in, T* out, Transpose t), (in, out, t))

// out (NCHW) at the strided positions = in (CNHW); the other elements of out are left.
template <class T> __device__ void cnhw2nchw_impl(const T* in, T* out, Transpose t) {
    const int64_t hw_c = (int64_t)t.h_c * t.w_c, hw_n = (int64_t)t.h_n * t.w_n;
    GRID_LOOP(idx, (int64_t)t.c * t.n * hw_c) {
        int64_t hw = idx % hw_c, n = (idx / hw_c) % t.n, c = idx / hw_c / t.n;
        int64_t h = hw / t.w_c, w = hw % t.w_c;
        out[t.out_off + (n * t.c + c) * hw_n + h * t.h_stride * t.w_n + w * t.w_stride] = in[t.in_off + idx];
    }
}
INSTANTIATE(cnhw2nchw, (const T* in, T* out, Transpose t), (in, out, t))

// The int8 problems' copies: Im2ColGPU and transpose_NCHW2CNHW of the int8 input, transpose_CNHW2NCHW of the
// GEMM's 32-bit output (float or int32: MIOpen copies it as the output type, bit for bit the same).
ZLOCM_INSTANCE_T(im2col, i8, int8_t, (const T* x, T* col, GemmParams p, int64_t n), (x, col, p, n))
ZLOCM_INSTANCE_T(nchw2cnhw, i8, int8_t, (const T* in, T* out, Transpose t), (in, out, t))
ZLOCM_INSTANCE_T(cnhw2nchw, i32, int32_t, (const T* in, T* out, Transpose t), (in, out, t))

// transpose_packed_MN2NM_off64 (MIOpenUtilKernels4.cl:529-553, int8 only, utilocl.cpp:1189-1233): out[out_off +
// n_i * M + m_i] = in[in_off + m_i * N + n_i] for the M * N elements.
extern "C" __global__ void mn2nm_i8(const int8_t* in, int8_t* out, int32_t n, int32_t m, int64_t in_off,
                                    int64_t out_off) {
    GRID_LOOP(i, (int64_t)m * n) {
        const int64_t m_i = i / n, n_i = i % n;
        out[out_off + n_i * m + m_i] = in[in_off + m_i * n + n_i];
    }
}

// CastTensor of packed int32 into float (SubTensorOpWithCastTensor1d of MIOpenSubTensorOpWithCastTensorKernel.cl,
// source int, destination float): v = alpha * (float)src, FLT_MAX where clamping and v >= FLT_MAX. In place when
// src and dst are the same buffer (each element read and written by one thread).
extern "C" __global__ void cast_i32_f32(const int32_t* src, float* dst, float alpha, int32_t clamping, int64_t n) {
    GRID_LOOP(i, n) {
        const float v = __fmul_rn(alpha, __int2float_rn(src[i]));
        const bool over = clamping != 0 && v >= 3.402823466e+38F;
        dst[i] = over ? 3.402823466e+38F : v;
    }
}
