// Small kernels the other modules share: strided copy with scaling (y = alpha * x + beta * y over two strided
// tensors of the same lengths), used where cuDNN needs a layout it can take.
#include "common.cuh"

template <class T>
__device__ void copy_scaled_impl(Tensor x, const T* xp, Tensor y, T* yp, float alpha, float beta) {
    GRID_LOOP(i, y.numel()) {
        float v = alpha * to_f(xp[x.offset(i)]);
        T* o = yp + y.offset(i);
        if (beta != 0.f) v += beta * to_f(*o);
        *o = from_f<T>(v);
    }
}
INSTANTIATE(copy_scaled, (Tensor x, const T* xp, Tensor y, T* yp, float alpha, float beta),
            (x, xp, y, yp, alpha, beta))
