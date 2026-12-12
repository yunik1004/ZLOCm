// MIOpen's fused Adam optimizers (MIOpenAdam.cpp): Adam/AdamW with amsgrad and maximize, and Hugging Face
// Transformers' AdamW, each with automatic mixed precision (a gradient scale to divide by, a found-inf flag that
// turns the step into a copy, a half copy of the parameters) and a device step counter. Tensors are contiguous.
#include "common.cuh"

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
    const void* grad_scale;
    const bool* found_inf;
    const int32_t* step_in;
    int64_t n;
    int32_t scale_kind; // the grad scale's type: 0 int32, 1 float, 2 half
    uint32_t step;
    float lr, beta1, beta2, weight_decay, eps, step_size;
    int32_t amsgrad, maximize, adamw, transformers, correct_bias;
};

template <class P, class G> __device__ void adam_impl(const AdamArgs& a) {
    typedef typename Acc<P>::type C;
    P* pin = static_cast<P*>(a.param_in);
    P* pout = static_cast<P*>(a.param_out);
    P* min_ = static_cast<P*>(a.m_in);
    P* mout = static_cast<P*>(a.m_out);
    P* vin = static_cast<P*>(a.v_in);
    P* vout = static_cast<P*>(a.v_out);
    P* xin = static_cast<P*>(a.vmax_in);
    P* xout = static_cast<P*>(a.vmax_out);
    if (a.found_inf && *a.found_inf) {
        GRID_LOOP(i, a.n) {
            if (pin != pout) pout[i] = pin[i];
            if (a.param_out_fp16) a.param_out_fp16[i] = __float2half((float)to_acc(pin[i]));
            if (min_ != mout) mout[i] = min_[i];
            if (vin != vout) vout[i] = vin[i];
            if (a.amsgrad && xin != xout) xout[i] = xin[i];
        }
        return;
    }
    C scale = 1;
    if (a.grad_scale) {
        if (a.scale_kind == 0) scale = C(*static_cast<const int32_t*>(a.grad_scale));
        else if (a.scale_kind == 1) scale = C(*static_cast<const float*>(a.grad_scale));
        else scale = C(__half2float(*static_cast<const __half*>(a.grad_scale)));
    }
    uint32_t step = a.step_in ? (uint32_t)(*a.step_in) + 1 : a.step;
    C b1 = a.beta1, b2 = a.beta2, lr = a.lr, wd = a.weight_decay, eps = a.eps;
    C bc1 = C(1) - pow(b1, C(step));
    C bc2 = C(1) - pow(b2, C(step));
    C step_size = a.step_size;
    if (a.transformers && step_size < 0) step_size = a.correct_bias ? lr * sqrt(bc2) / bc1 : lr;
    const G* grad = static_cast<const G*>(a.grad);
    GRID_LOOP(i, a.n) {
        C g = to_acc(grad[i]);
        if (a.grad_scale) g /= scale;
        C p = to_acc(pin[i]);
        C m = to_acc(min_[i]);
        C v = to_acc(vin[i]);
        if (a.transformers) {
            m = m * b1 + g * (C(1) - b1);
            v = v * b2 + g * g * (C(1) - b2);
            p = p - step_size * m / (sqrt(v) + eps);
            p = p - p * (lr * wd);
        } else {
            if (a.maximize) g = -g;
            if (wd != C(0)) {
                if (a.adamw) p -= lr * wd * p;
                else g += p * wd;
            }
            m = m * b1 + g * (C(1) - b1);
            v = v * b2 + g * g * (C(1) - b2);
            C denom;
            if (a.amsgrad) {
                C x = to_acc(xin[i]);
                x = x > v ? x : v;
                xout[i] = from_acc<P>(x);
                denom = sqrt(x) / sqrt(bc2) + eps;
            } else {
                denom = sqrt(v) / sqrt(bc2) + eps;
            }
            p = p - (lr / bc1) * m / denom;
        }
        pout[i] = from_acc<P>(p);
        mout[i] = from_acc<P>(m);
        vout[i] = from_acc<P>(v);
        if (a.param_out_fp16) a.param_out_fp16[i] = __float2half((float)p);
    }
}

extern "C" __global__ void adam_f32_f32(AdamArgs a) { adam_impl<float, float>(a); }
extern "C" __global__ void adam_f32_f16(AdamArgs a) { adam_impl<float, __half>(a); }
extern "C" __global__ void adam_f16_f16(AdamArgs a) { adam_impl<__half, __half>(a); }
extern "C" __global__ void adam_f16_f32(AdamArgs a) { adam_impl<__half, float>(a); }
extern "C" __global__ void adam_f64_f64(AdamArgs a) { adam_impl<double, double>(a); }

// The device step counter after a step: unchanged when the step found infinities, else one more.
extern "C" __global__ void adam_step(const bool* found_inf, const int32_t* step_in, int32_t* step_out) {
    if (blockIdx.x != 0 || threadIdx.x != 0) return;
    *step_out = (found_inf && *found_inf) ? *step_in : *step_in + 1;
}
