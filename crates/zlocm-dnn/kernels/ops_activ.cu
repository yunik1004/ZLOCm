// MIOpen's activations (MIOpenNeuron.cl's formulas) forward and backward over strided tensors, blended into the
// output (out = alpha * f + beta * out), for the modes and types cuDNN does not cover.
#include "common.cuh"

template <class F>
__device__ __forceinline__ F activ(int mode, F x, F a, F b, F g, F eps) {
    switch (mode) {
    case 0: return x;
    case 1: return F(1) / (F(1) + exp(-x));
    case 2: return b * tanh(a * x);
    case 3: return x > F(0) ? x : F(0);
    case 4: return x > F(0) ? x + log(F(1) + exp(-x)) : log(F(1) + exp(x));
    case 5: return fabs(x);
    case 6: {
        F arg = a + b * x;
        return arg <= eps ? F(0) : pow(arg, g);
    }
    case 7: return fmin(a, fmax(x, F(0)));
    case 8: return x > F(0) ? x : a * x;
    case 9: return x > F(0) ? x : a * (exp(x) - F(1));
    case 10: return fmax(a, fmin(b, x));
    default: return x;
    }
}

template <class F>
__device__ __forceinline__ F activ_diff(int mode, F dy, F x, F y, F a, F b, F g, F eps) {
    switch (mode) {
    case 0: return dy;
    case 1: return dy * y * (F(1) - y);
    case 2: return fabs(b) <= eps ? F(0) : dy * a * (b - y * y / b);
    case 3: return x > F(0) ? dy : F(0);
    case 4: {
        F e = exp(fmin(x, F(50)));
        return dy * e / (e + F(1));
    }
    case 5: return dy * (x > F(0) ? F(1) : F(-1));
    case 6: {
        F arg = a + b * x;
        return arg <= eps ? F(0) : dy * b * g * y / arg;
    }
    case 7: return (x > F(0) && x <= a) ? dy : F(0);
    case 8: return dy * (x > F(0) ? F(1) : a);
    case 9: return dy * (x > F(0) ? F(1) : y + a);
    case 10: return (x > a && x <= b) ? dy : F(0);
    default: return dy;
    }
}

template <class T>
__device__ void activ_fwd_impl(Tensor x, const T* xp, Tensor y, T* yp, int mode, double a, double b, double g,
                               double eps, double alpha, double beta) {
    typedef typename Acc<T>::type F;
    GRID_LOOP(i, y.numel()) {
        F v = activ<F>(mode, to_acc(xp[x.offset(i)]), F(a), F(b), F(g), F(eps));
        T* o = yp + y.offset(i);
        F r = F(alpha) * v;
        if (beta != 0.0) r += F(beta) * to_acc(*o);
        *o = from_acc<T>(r);
    }
}
INSTANTIATE(activ_fwd,
            (Tensor x, const T* xp, Tensor y, T* yp, int mode, double a, double b, double g, double eps,
             double alpha, double beta),
            (x, xp, y, yp, mode, a, b, g, eps, alpha, beta))

template <class T>
__device__ void activ_bwd_impl(Tensor y, const T* yp, Tensor dy, const T* dyp, Tensor x, const T* xp, Tensor dx,
                               T* dxp, int mode, double a, double b, double g, double eps, double alpha,
                               double beta) {
    typedef typename Acc<T>::type F;
    GRID_LOOP(i, dx.numel()) {
        F xv = xp ? to_acc(xp[x.offset(i)]) : F(0);
        F yv = yp ? to_acc(yp[y.offset(i)]) : F(0);
        F v = activ_diff<F>(mode, to_acc(dyp[dy.offset(i)]), xv, yv, F(a), F(b), F(g), F(eps));
        T* o = dxp + dx.offset(i);
        F r = F(alpha) * v;
        if (beta != 0.0) r += F(beta) * to_acc(*o);
        *o = from_acc<T>(r);
    }
}
INSTANTIATE(activ_bwd,
            (Tensor y, const T* yp, Tensor dy, const T* dyp, Tensor x, const T* xp, Tensor dx, T* dxp, int mode,
             double a, double b, double g, double eps, double alpha, double beta),
            (y, yp, dy, dyp, x, xp, dx, dxp, mode, a, b, g, eps, alpha, beta))
