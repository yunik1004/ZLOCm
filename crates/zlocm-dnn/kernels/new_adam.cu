// MIOpen's fused Adam optimizers (MIOpenAdam.cpp): Adam/AdamW with amsgrad and maximize, and Hugging Face
// Transformers' AdamW, each with automatic mixed precision (a gradient scale to divide by, a found-inf flag that
// turns the step into a copy, a half copy of the parameters) and a device step counter. Tensors are contiguous.
// Parameters and gradients are each float, half, double, int8 or int32, as MIOpen's kernel compiled with PTYPE and
// GTYPE of those types; arithmetic is in double for double parameters, else float (CTYPE). Each rounding is explicit
// (nvcc fuses nothing): the products and sums are fused as hiprtc compiles MIOpenAdam.cpp for gfx950, where float
// moments are two products added and double moments one product fused into the other (MIOpenAdam.cpp:77-104,
// 428-434).
#include "amd_math.h"
#include "common.cuh"

__device__ __forceinline__ float add_rn(float a, float b) { return __fadd_rn(a, b); }
__device__ __forceinline__ double add_rn(double a, double b) { return __dadd_rn(a, b); }
__device__ __forceinline__ float sub_rn(float a, float b) { return __fsub_rn(a, b); }
__device__ __forceinline__ double sub_rn(double a, double b) { return __dsub_rn(a, b); }
__device__ __forceinline__ float mul_rn(float a, float b) { return __fmul_rn(a, b); }
__device__ __forceinline__ double mul_rn(double a, double b) { return __dmul_rn(a, b); }
__device__ __forceinline__ float div_rn(float a, float b) { return __fdiv_rn(a, b); }
__device__ __forceinline__ double div_rn(double a, double b) { return __ddiv_rn(a, b); }
__device__ __forceinline__ float fma_rn(float a, float b, float c) { return __fmaf_rn(a, b, c); }
__device__ __forceinline__ double fma_rn(double a, double b, double c) { return __fma_rn(a, b, c); }
// HIP's sqrt: correctly rounded for float, LLVM's AMDGPU lowering for double.
__device__ __forceinline__ float sqrt_c(float a) { return __fsqrt_rn(a); }
__device__ __forceinline__ double sqrt_c(double a) { return zlocm_amd::sqrt(a); }

/// MIOpen's bias correction 1 - pow(beta, step), in double: HIP's pow of a float and a uint32 promotes both to double
/// and takes ocml's (MIOpenAdam.cpp:63-64, 580-581).
__device__ __forceinline__ double bias_correction(float beta, uint32_t step)
{
    return __dsub_rn(1.0, zlocm_amd::pow(static_cast<double>(beta), static_cast<double>(step)));
}

// `static_cast<C>(v)` of MIOpen's kernel: a direct conversion, through float only for half.
template <class C, class T> __device__ __forceinline__ C cvt(T v) { return static_cast<C>(v); }
template <> __device__ __forceinline__ float cvt<float, __half>(__half v) { return __half2float(v); }
template <> __device__ __forceinline__ double cvt<double, __half>(__half v) { return __half2float(v); }

// `static_cast<P>(c)` of MIOpen's kernel. To integers it truncates toward zero, saturating at int32's range (NaN gives
// 0), as gfx9's v_cvt_i32_f32/v_cvt_i32_f64; an int8 keeps the low 8 bits of that, as LLVM lowers fptosi to i8.
template <class P, class C> __device__ __forceinline__ P store(C v) { return static_cast<P>(v); }
template <> __device__ __forceinline__ __half store<__half, float>(float v) { return __float2half(v); }
template <> __device__ __forceinline__ int32_t store<int32_t, float>(float v) { return __float2int_rz(v); }
template <> __device__ __forceinline__ int8_t store<int8_t, float>(float v) { return (int8_t)__float2int_rz(v); }

// `static_cast<half>(v)` of MIOpen's kernel, for the half copy of the parameters.
template <class T> __device__ __forceinline__ __half to_half(T v) { return __float2half((float)v); }
template <> __device__ __forceinline__ __half to_half<__half>(__half v) { return v; }
template <> __device__ __forceinline__ __half to_half<double>(double v) { return __double2half(v); }
template <> __device__ __forceinline__ __half to_half<int32_t>(int32_t v) { return __int2half_rn(v); }

// The arguments of one optimizer step, as `adam::Step` in Rust.
struct AdamArgs {
    void* param_in;
    void* param_out;
    __half* param_out_fp16;
    const void* grad;
    void* m_in;
    void* m_out;
    void* v_in;
    void* v_out;
    void* vmax_in;
    void* vmax_out;
    const void* grad_scale; // of MIOpen data type `scale_type` (int32 without a descriptor)
    const void* found_inf;  // of MIOpen data type `inf_type` (a one-byte bool without a descriptor)
    const int32_t* step_in;
    int64_t n;
    uint32_t step;
    float lr, beta1, beta2, weight_decay, eps, step_size;
    int32_t amsgrad, maximize, adamw, transformers, correct_bias;
    int32_t scale_type, inf_type;
};

// The value at `p` of MIOpen data type `t` (miopenHalf 0, miopenFloat 1, miopenInt8 3, miopenBFloat16 5,
// miopenDouble 6, miopenInt64 9; otherwise int32), as a double.
__device__ __forceinline__ double read_as(const void* p, int t) {
    switch (t) {
    case 0: return __half2float(*static_cast<const __half*>(p));
    case 1: return *static_cast<const float*>(p);
    case 3: return *static_cast<const int8_t*>(p);
    case 5: return __uint_as_float((unsigned)*static_cast<const uint16_t*>(p) << 16);
    case 6: return *static_cast<const double*>(p);
    case 9: return (double)*static_cast<const int64_t*>(p);
    default: return *static_cast<const int32_t*>(p);
    }
}

// Whether the found-inf flag at `p` (of MIOpen data type `t`, or -1 for a one-byte bool) is set: nonzero.
__device__ __forceinline__ bool flag_set(const void* p, int t) {
    if (!p) return false;
    return t < 0 ? *static_cast<const bool*>(p) : read_as(p, t) != 0.0;
}

template <class P, class G> __device__ void adam_impl(const AdamArgs& a) {
    typedef typename Acc<P>::type C; // CTYPE: double for 8-byte parameters, else float
    P* pin = static_cast<P*>(a.param_in);
    P* pout = static_cast<P*>(a.param_out);
    P* min_ = static_cast<P*>(a.m_in);
    P* mout = static_cast<P*>(a.m_out);
    P* vin = static_cast<P*>(a.v_in);
    P* vout = static_cast<P*>(a.v_out);
    P* xin = static_cast<P*>(a.vmax_in);
    P* xout = static_cast<P*>(a.vmax_out);
    if (flag_set(a.found_inf, a.inf_type)) {
        GRID_LOOP(i, a.n) {
            if (pin != pout) pout[i] = pin[i];
            if (a.param_out_fp16) a.param_out_fp16[i] = to_half(pin[i]);
            if (min_ != mout) mout[i] = min_[i];
            if (vin != vout) vout[i] = vin[i];
            if (a.amsgrad && xin != xout) xout[i] = xin[i];
        }
        return;
    }
    C scale = 1;
    if (a.grad_scale) {
        scale = C(read_as(a.grad_scale, a.scale_type));
    }
    uint32_t step = a.step_in ? (uint32_t)(*a.step_in) + 1 : a.step;
    C b1 = a.beta1, b2 = a.beta2, lr = a.lr, wd = a.weight_decay, eps = a.eps;
    C bc1 = C(bias_correction(a.beta1, step));
    C bc2 = C(bias_correction(a.beta2, step));
    C one_b1 = sub_rn(C(1), b1), one_b2 = sub_rn(C(1), b2);
    // Transformers' step size and lr * weight_decay are floats. A negative step size with a device step is computed
    // here in CTYPE (MIOpenAdam.cpp:576-588); without one the host computed it (src/adam.rs).
    float step_size = a.step_size;
    if (a.transformers && a.step_in && step_size < 0) {
        step_size = a.correct_bias ? (float)div_rn(mul_rn(lr, sqrt_c(bc2)), bc1) : a.lr;
    }
    C lr_wd = __fmul_rn(a.lr, a.weight_decay);
    const G* grad = static_cast<const G*>(a.grad);
    GRID_LOOP(i, a.n) {
        C g = cvt<C>(grad[i]);
        if (a.grad_scale) g = div_rn(g, scale);
        C p = cvt<C>(pin[i]);
        C m = cvt<C>(min_[i]);
        C v = cvt<C>(vin[i]);
        if (a.transformers) {
            if (sizeof(C) == 8) {
                m = fma_rn(one_b1, g, mul_rn(m, b1));
                v = fma_rn(one_b2, mul_rn(g, g), mul_rn(v, b2));
            } else {
                m = add_rn(mul_rn(m, b1), mul_rn(g, one_b1));
                v = add_rn(mul_rn(v, b2), mul_rn(mul_rn(g, g), one_b2));
            }
            p = sub_rn(p, div_rn(mul_rn(C(step_size), m), add_rn(sqrt_c(v), eps)));
            p = fma_rn(-lr_wd, p, p);
        } else {
            if (a.maximize) g = -g;
            if (wd != C(0)) {
                if (a.adamw) p = fma_rn(-mul_rn(lr, wd), p, p);
                else g = fma_rn(p, wd, g);
            }
            if (sizeof(C) == 8) {
                m = fma_rn(m, b1, mul_rn(one_b1, g));
                v = fma_rn(v, b2, mul_rn(one_b2, mul_rn(g, g)));
            } else {
                m = add_rn(mul_rn(m, b1), mul_rn(g, one_b1));
                v = add_rn(mul_rn(v, b2), mul_rn(mul_rn(g, g), one_b2));
            }
            C x = v;
            if (a.amsgrad) {
                x = fmax(cvt<C>(xin[i]), v);
                xout[i] = store<P>(x);
            }
            p = sub_rn(p, div_rn(mul_rn(div_rn(lr, bc1), m), add_rn(div_rn(sqrt_c(x), sqrt_c(bc2)), eps)));
        }
        P q = store<P>(p);
        pout[i] = q;
        mout[i] = store<P>(m);
        vout[i] = store<P>(v);
        if (a.param_out_fp16) a.param_out_fp16[i] = to_half(q);
    }
}

// adam_<parameter type>_<gradient type>, for every pair of the five types.
#define ADAM(pn, P, gn, G)                                                                                            \
    extern "C" __global__ void adam_##pn##_##gn(AdamArgs a) { adam_impl<P, G>(a); }
#define ADAM_P(pn, P)                                                                                                 \
    ADAM(pn, P, f32, float)                                                                                           \
    ADAM(pn, P, f16, __half)                                                                                          \
    ADAM(pn, P, f64, double)                                                                                          \
    ADAM(pn, P, i8, int8_t)                                                                                           \
    ADAM(pn, P, i32, int32_t)
ADAM_P(f32, float)
ADAM_P(f16, __half)
ADAM_P(f64, double)
ADAM_P(i8, int8_t)
ADAM_P(i32, int32_t)

// The device step counter after a step: unchanged when the step found infinities, else one more.
extern "C" __global__ void adam_step(const void* found_inf, int32_t inf_type, const int32_t* step_in,
                                     int32_t* step_out) {
    if (blockIdx.x != 0 || threadIdx.x != 0) return;
    *step_out = flag_set(found_inf, inf_type) ? *step_in : *step_in + 1;
}
