// What the kernels (blas.cuh) and the host side of rocBLAS's internal templates (csrc/internal.cpp) share: rocBLAS's
// complex type and its arithmetic (rocblas-complex-types.h: plain products, Smith's quotients, std::abs by scaling),
// and its rotg and rotmg (rocblas_rotg_kernels.cpp, rocblas_rotmg_kernels.cpp), computed alike on both.
#pragma once

#include <math.h>

#ifdef __CUDACC__
#define ZL_HD __host__ __device__
#else
#define ZL_HD
#endif

// rocBLAS's rocblas_complex_num (its name, for its mangled one in the internal templates' symbols).
template <typename T> struct rocblas_complex_num {
    T x, y;
    rocblas_complex_num() = default;
    ZL_HD constexpr rocblas_complex_num(T r, T i = 0) : x(r), y(i) {}
    ZL_HD rocblas_complex_num operator+(const rocblas_complex_num& r) const { return {x + r.x, y + r.y}; }
    ZL_HD rocblas_complex_num operator-(const rocblas_complex_num& r) const { return {x - r.x, y - r.y}; }
    ZL_HD rocblas_complex_num operator-() const { return {-x, -y}; }
    ZL_HD rocblas_complex_num operator*(const rocblas_complex_num& r) const {
        return {x * r.x - y * r.y, y * r.x + x * r.y};
    }
    ZL_HD rocblas_complex_num operator/(const rocblas_complex_num& r) const {
        // Robert L. Smith's Algorithm 116, as rocBLAS's.
        if (fabs((double)r.x) > fabs((double)r.y)) {
            T ratio = r.y / r.x;
            T scale = 1 / (r.x + r.y * ratio);
            return {(x + y * ratio) * scale, (y - x * ratio) * scale};
        }
        T ratio = r.x / r.y;
        T scale = 1 / (r.x * ratio + r.y);
        return {(y + x * ratio) * scale, (y * ratio - x) * scale};
    }
    ZL_HD bool operator!=(T r) const { return x != r || y != 0; }
};
template <typename T> using zl_complex = rocblas_complex_num<T>;

ZL_HD inline float zl_abs(float v) { return v < 0 ? -v : v; }
ZL_HD inline double zl_abs(double v) { return v < 0 ? -v : v; }
// std::abs of rocBLAS's complex type.
template <typename T> ZL_HD inline T zl_abs(const rocblas_complex_num<T>& z) {
    T tr = zl_abs(z.x), ti = zl_abs(z.y);
    return tr > ti ? (ti /= tr, tr * sqrt(ti * ti + 1)) : ti ? (tr /= ti, ti * sqrt(tr * tr + 1)) : 0;
}
template <typename T> ZL_HD inline rocblas_complex_num<T> zl_conj(const rocblas_complex_num<T>& z) {
    return {z.x, -z.y};
}

// rocblas_rotg_calc, real.
template <typename T> ZL_HD inline void zl_rotg_calc(T& a, T& b, T& c, T& s) {
    T scale = zl_abs(a) + zl_abs(b);
    if (scale == 0.0) {
        c = 1.0;
        s = 0.0;
        a = 0.0;
        b = 0.0;
    } else {
        T sa = a / scale;
        T sb = b / scale;
        T r = scale * sqrt(sa * sa + sb * sb);
        T roe = zl_abs(a) > zl_abs(b) ? a : b;
        r = copysign(r, roe);
        c = a / r;
        s = b / r;
        T z = 1.0;
        if (zl_abs(a) > zl_abs(b)) z = s;
        if (zl_abs(b) >= zl_abs(a) && c != 0.0) z = 1.0 / c;
        a = r;
        b = z;
    }
}

// rocblas_rotg_calc, complex.
template <typename T>
ZL_HD inline void zl_rotg_calc(rocblas_complex_num<T>& a, rocblas_complex_num<T>& b, T& c, rocblas_complex_num<T>& s) {
    if (zl_abs(a) != 0.) {
        T scale = zl_abs(a) + zl_abs(b);
        T sa = zl_abs(a / rocblas_complex_num<T>(scale));
        T sb = zl_abs(b / rocblas_complex_num<T>(scale));
        T norm = scale * sqrt(sa * sa + sb * sb);
        rocblas_complex_num<T> alpha = a / rocblas_complex_num<T>(zl_abs(a));
        c = zl_abs(a) / norm;
        s = alpha * zl_conj(b) / rocblas_complex_num<T>(norm);
        a = alpha * rocblas_complex_num<T>(norm);
    } else {
        c = 0;
        s = {1, 0};
        a = b;
    }
}

// rocblas_rotmg_calc.
template <typename T> ZL_HD inline void zl_rotmg_calc(T& d1, T& d2, T& x1, const T& y1, T* param) {
    const T gam = 4096;
    const T rgam = 1 / gam;
    const T gamsq = gam * gam;
    const T rgamsq = 1 / gamsq;
    T flag = -1;
    T h11 = 0, h21 = 0, h12 = 0, h22 = 0;
    if (d1 < 0) {
        d1 = d2 = x1 = 0;
    } else {
        T p2 = d2 * y1;
        if (p2 == 0) {
            flag = -2;
            param[0] = flag;
            return;
        }
        T p1 = d1 * x1;
        T q2 = p2 * y1;
        T q1 = p1 * x1;
        if (zl_abs(q1) > zl_abs(q2)) {
            h21 = -y1 / x1;
            h12 = p2 / p1;
            T u = 1 - h12 * h21;
            if (u > 0) {
                flag = 0;
                d1 /= u;
                d2 /= u;
                x1 *= u;
            }
        } else {
            if (q2 < 0) {
                d1 = d2 = x1 = 0;
            } else {
                flag = 1;
                h11 = p1 / p2;
                h22 = x1 / y1;
                T u = 1 + h11 * h22;
                T temp = d2 / u;
                d2 = d1 / u;
                d1 = temp;
                x1 = y1 * u;
            }
        }
        if (d1 != 0) {
            while ((d1 <= rgamsq) || (d1 >= gamsq)) {
                if (flag == 0) {
                    h11 = h22 = 1;
                    flag = -1;
                } else {
                    h21 = -1;
                    h12 = 1;
                    flag = -1;
                }
                if (d1 <= rgamsq) {
                    d1 *= gamsq;
                    x1 *= rgam;
                    h11 *= rgam;
                    h12 *= rgam;
                } else {
                    d1 *= rgamsq;
                    x1 *= gam;
                    h11 *= gam;
                    h12 *= gam;
                }
            }
        }
        if (d2 != 0) {
            while ((zl_abs(d2) <= rgamsq) || (zl_abs(d2) >= gamsq)) {
                if (flag == 0) {
                    h11 = h22 = 1;
                    flag = -1;
                } else {
                    h21 = -1;
                    h12 = 1;
                    flag = -1;
                }
                if (zl_abs(d2) <= rgamsq) {
                    d2 *= gamsq;
                    h21 *= rgam;
                    h22 *= rgam;
                } else {
                    d2 *= rgamsq;
                    h21 *= gam;
                    h22 *= gam;
                }
            }
        }
    }
    if (flag < 0) {
        param[1] = h11;
        param[2] = h21;
        param[3] = h12;
        param[4] = h22;
    } else if (flag == 0) {
        param[2] = h21;
        param[3] = h12;
    } else {
        param[1] = h11;
        param[4] = h22;
    }
    param[0] = flag;
}
