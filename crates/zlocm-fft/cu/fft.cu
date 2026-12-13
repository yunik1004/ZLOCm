// Kernels of zlocm-fft (crates/zlocm-fft/src/transform.rs): copies between any two layouts rocFFT describes, which
// gather a transform's input into the packed layout cuFFT runs on and scatter its result back, converting precision
// and scaling on the way.
#include <cuda_fp16.h>

// One side of a copy: where element (i0, i1, i2, i3) is (i0 fastest; i3 the batch), counted in scalars for real and
// planar data and in complex values for interleaved data, from ptr[0] (planar: real parts at ptr[0], imaginary at
// ptr[1]).
struct Side {
    unsigned long long ptr[2];
    long long stride[4];
    // 0: real, 1: complex interleaved, 2: complex planar.
    int kind;
    // 0: half, 1: float, 2: double.
    int precision;
};

struct Copy {
    Side src;
    Side dst;
    unsigned long long length[4];
    double scale;
};

__device__ double load(unsigned long long base, int precision, long long i) {
    switch (precision) {
    case 0:
        return __half2float(reinterpret_cast<const __half *>(base)[i]);
    case 1:
        return reinterpret_cast<const float *>(base)[i];
    default:
        return reinterpret_cast<const double *>(base)[i];
    }
}

__device__ void store(unsigned long long base, int precision, long long i, double v) {
    switch (precision) {
    case 0:
        reinterpret_cast<__half *>(base)[i] = __float2half_rn((float)v);
        break;
    case 1:
        reinterpret_cast<float *>(base)[i] = (float)v;
        break;
    default:
        reinterpret_cast<double *>(base)[i] = v;
    }
}

// `v` rounded to `precision` times `scale` rounded to it, in that precision: as rocFFT's kernels scale a result
// in the transform's precision (`scale_factor` as `real_type_t`), a half product of halves rounded once.
__device__ double scaled(double v, double scale, int precision) {
    switch (precision) {
    case 0:
        return (double)__half2float(
            __float2half_rn(__half2float(__float2half_rn((float)v)) * __half2float(__float2half_rn((float)scale))));
    case 1:
        return (double)((float)v * (float)scale);
    default:
        return v * scale;
    }
}

// Copies every element of `length` from `src` to `dst`, multiplied by `scale` in the destination's precision. A
// complex source copied to a real destination keeps the real part; a real source copied to a complex destination has
// imaginary part 0.
extern "C" __global__ void strided_copy(Copy c) {
    unsigned long long n = c.length[0] * c.length[1] * c.length[2] * c.length[3];
    for (unsigned long long e = blockIdx.x * (unsigned long long)blockDim.x + threadIdx.x; e < n;
         e += (unsigned long long)gridDim.x * blockDim.x) {
        unsigned long long r = e;
        long long s = 0, d = 0;
        for (int k = 0; k < 4; ++k) {
            long long i = (long long)(r % c.length[k]);
            r /= c.length[k];
            s += i * c.src.stride[k];
            d += i * c.dst.stride[k];
        }
        double re, im = 0.0;
        switch (c.src.kind) {
        case 0:
            re = load(c.src.ptr[0], c.src.precision, s);
            break;
        case 1:
            re = load(c.src.ptr[0], c.src.precision, 2 * s);
            im = load(c.src.ptr[0], c.src.precision, 2 * s + 1);
            break;
        default:
            re = load(c.src.ptr[0], c.src.precision, s);
            im = load(c.src.ptr[1], c.src.precision, s);
        }
        if (c.scale != 1.0) {
            re = scaled(re, c.scale, c.dst.precision);
            im = scaled(im, c.scale, c.dst.precision);
        }
        switch (c.dst.kind) {
        case 0:
            store(c.dst.ptr[0], c.dst.precision, d, re);
            break;
        case 1:
            store(c.dst.ptr[0], c.dst.precision, 2 * d, re);
            store(c.dst.ptr[0], c.dst.precision, 2 * d + 1, im);
            break;
        default:
            store(c.dst.ptr[0], c.dst.precision, d, re);
            store(c.dst.ptr[1], c.dst.precision, d, im);
        }
    }
}
