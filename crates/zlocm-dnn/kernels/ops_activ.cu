// MIOpen 7.2.4's activations, forward and backward, as its kernels compute them
// (projects/miopen/src/kernels/activation_functions.h, MIOpenNeuron.cl): each mode's formula in the data type's
// precision with OpenCL's built-ins and division as MIOpen's kernels take them on gfx950 (prec.cuh), with the
// parameters MIOpen converts to it, over tensors whose element `i` is where the host says (the solver's addressing,
// src/activation.rs).
#include "prec.cuh"

template <class P> __device__ __forceinline__ P activ(int mode, P x, P a, P b, P g) {
    const P eps = p_of<P>(sizeof(P) == 2 ? 0.0001f : 0.000001f);
    const P zero = p_of<P>(0.f), one = p_of<P>(1.f);
    switch (mode) {
    case 0: return x;
    case 1: return p_div(one, one + p_exp(-x));
    case 2: return b * p_tanh(a * x);
    case 3: return x * (x > zero ? one : zero);
    case 4: return x > zero ? x + p_log(one + p_exp(-x)) : p_log(one + p_exp(x));
    case 5: return p_fabs(x);
    case 6: {
        P arg = p_fma(x, b, a);
        return arg <= eps ? zero : p_pow(arg, g);
    }
    case 7: return p_fmin(a, p_fmax(x, zero));
    case 8: return x * (x > zero ? one : a);
    case 9: return x > zero ? x : a * (p_exp(x) - one);
    default: return p_fmax(a, p_fmin(b, x));
    }
}

// `diff_scale` is MIOpen's beta * gamma; the power mode's gradient leaves out dy, as MIOpen's does.
template <class P> __device__ __forceinline__ P activ_diff(int mode, P dy, P x, P y, P a, P b, P ds) {
    const P eps = p_of<P>(sizeof(P) == 2 ? 0.0001f : 0.000001f);
    const P zero = p_of<P>(0.f), one = p_of<P>(1.f);
    switch (mode) {
    case 0: return dy;
    case 1: return dy * y * (one - y);
    case 2: return p_fabs(b) <= eps ? zero : dy * a * (b - p_div(y * y, b));
    case 3: return dy * (x > zero ? one : zero);
    case 4: {
        P e = p_exp(p_fmin(x, p_of<P>(50.f)));
        return p_div(dy * e, e + one);
    }
    case 5: return dy * (x > zero ? one : -one);
    case 6: {
        P arg = p_fma(x, b, a);
        return arg <= eps ? zero : p_div(ds * y, arg);
    }
    case 7: return dy * ((x > zero && x <= a) ? one : zero);
    case 8: return dy * (x > zero ? one : a);
    case 9: return dy * (x > zero ? one : y + a);
    default: return dy * ((x > a && x <= b) ? one : zero);
    }
}

template <class T>
__device__ void activ_fwd_impl(Tensor x, const T* xp, Tensor y, T* yp, int mode, typename Param<typename Prec<T>::type>::type a,
                               typename Param<typename Prec<T>::type>::type b,
                               typename Param<typename Prec<T>::type>::type g) {
    typedef typename Prec<T>::type P;
    GRID_LOOP(i, y.numel()) {
        yp[y.offset(i)] = from_p<T>(activ<P>(mode, to_p(xp[x.offset(i)]), param<P>(a), param<P>(b), param<P>(g)));
    }
}
INSTANTIATE(activ_fwd,
            (Tensor x, const T* xp, Tensor y, T* yp, int mode, typename Param<typename Prec<T>::type>::type a,
             typename Param<typename Prec<T>::type>::type b, typename Param<typename Prec<T>::type>::type g),
            (x, xp, y, yp, mode, a, b, g))

template <class T>
__device__ void activ_bwd_impl(Tensor y, const T* yp, Tensor dy, const T* dyp, Tensor x, const T* xp, Tensor dx,
                               T* dxp, int mode, typename Param<typename Prec<T>::type>::type a,
                               typename Param<typename Prec<T>::type>::type b,
                               typename Param<typename Prec<T>::type>::type ds) {
    typedef typename Prec<T>::type P;
    GRID_LOOP(i, dx.numel()) {
        P xv = xp ? to_p(xp[x.offset(i)]) : p_of<P>(0.f);
        P yv = yp ? to_p(yp[y.offset(i)]) : p_of<P>(0.f);
        P v = activ_diff<P>(mode, to_p(dyp[dy.offset(i)]), xv, yv, param<P>(a), param<P>(b), param<P>(ds));
        dxp[dx.offset(i)] = from_p<T>(v);
    }
}
INSTANTIATE(activ_bwd,
            (Tensor y, const T* yp, Tensor dy, const T* dyp, Tensor x, const T* xp, Tensor dx, T* dxp, int mode,
             typename Param<typename Prec<T>::type>::type a, typename Param<typename Prec<T>::type>::type b,
             typename Param<typename Prec<T>::type>::type ds),
            (y, yp, dy, dyp, x, xp, dx, dxp, mode, a, b, ds))
