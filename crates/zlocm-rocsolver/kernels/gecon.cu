// Estimate the reciprocal condition number of an LU factorization on the handle's stream.
#include "blas.cuh"
#include <type_traits>

namespace gecon_detail {

// A normalized mantissa and a separate power of two. The exponent is retained through both triangular
// solves, the norm estimate, and the final reciprocal. It is narrowed only when returning the result.
struct Scaled {
    double mantissa;
    i64 exponent;
};

__device__ Scaled scaled(double x, i64 exponent = 0) {
    if (x == 0 || !isfinite(x)) return {x, 0};
    int adjustment;
    const double mantissa = frexp(x, &adjustment);
    return {mantissa, exponent + adjustment};
}

__device__ Scaled operator+(Scaled a, Scaled b) {
    if (!isfinite(a.mantissa) || !isfinite(b.mantissa)) return scaled(a.mantissa + b.mantissa);
    if (a.mantissa == 0) return b;
    if (b.mantissa == 0) return a;
    if (a.exponent < b.exponent) swapv(a, b);
    const i64 gap = a.exponent - b.exponent;
    if (gap > 60) return a;
    return scaled(a.mantissa + ldexp(b.mantissa, -(int)gap), a.exponent);
}

__device__ Scaled operator-(Scaled a, Scaled b) { return a + Scaled{-b.mantissa, b.exponent}; }
__device__ Scaled operator*(Scaled a, Scaled b) { return scaled(a.mantissa * b.mantissa, a.exponent + b.exponent); }
__device__ Scaled operator/(Scaled a, Scaled b) { return scaled(a.mantissa / b.mantissa, a.exponent - b.exponent); }
__device__ Scaled &operator+=(Scaled &a, Scaled b) { return a = a + b; }

// Compare nonnegative finite magnitudes without converting either to an ordinary floating-point value.
__device__ bool larger(Scaled a, Scaled b) {
    if (b.mantissa == 0) return a.mantissa > 0;
    if (a.mantissa == 0) return false;
    return a.exponent == b.exponent ? a.mantissa > b.mantissa : a.exponent > b.exponent;
}

__device__ double narrow(Scaled x) {
    constexpr int cutoff = 4096;
    const int exponent = x.exponent < -cutoff ? -cutoff : x.exponent > cutoff ? cutoff : (int)x.exponent;
    return ldexp(x.mantissa, exponent);
}

struct ScaledComplex {
    Scaled re, im;
};

__device__ ScaledComplex operator-(ScaledComplex a, ScaledComplex b) { return {a.re - b.re, a.im - b.im}; }

__device__ ScaledComplex operator*(ScaledComplex a, ScaledComplex b) {
    return {a.re * b.re - a.im * b.im, a.im * b.re + a.re * b.im};
}

__device__ Scaled abs_square(ScaledComplex a) { return a.re * a.re + a.im * a.im; }

__device__ ScaledComplex operator/(ScaledComplex a, ScaledComplex b) {
    const Scaled denominator = abs_square(b);
    return {(a.re * b.re + a.im * b.im) / denominator, (a.im * b.re - a.re * b.im) / denominator};
}

__device__ Scaled magnitude(Scaled x) { return {fabs(x.mantissa), x.exponent}; }

__device__ Scaled magnitude(ScaledComplex x) {
    Scaled s = abs_square(x);
    if (s.exponent % 2 != 0) {
        s.mantissa *= 2;
        --s.exponent;
    }
    return scaled(sqrt(s.mantissa), s.exponent / 2);
}

template <class T> using Number = std::conditional_t<tr<T>::cx, ScaledComplex, Scaled>;

template <class T> __device__ Number<T> extend(T value) {
    if constexpr (tr<T>::cx) return {scaled(re(value)), scaled(im(value))};
    else return scaled(value);
}

// Like b_trsm_left, divide the pivot entry and update the unsolved rows in parallel. The input
// coefficients are ordinary LU values and the working vector entries retain their wider exponents.
template <class T>
__device__ void solve_triangle(bool upper, bool adjoint, bool unit, i64 n, const T* a, i64 lda, Number<T>* x) {
    const bool forward = upper == adjoint;
    for (i64 step = 0; step < n; ++step) {
        const i64 k = forward ? step : n - 1 - step;
        if (!unit) {
            if (TID == 0) {
                const T diagonal = a[k + k * lda];
                x[k] = x[k] / extend(adjoint ? conj(diagonal) : diagonal);
            }
            __syncthreads();
        }
        const i64 first = forward ? k + 1 : 0, end = forward ? n : k;
        const Number<T> solved = x[k];
        for (i64 i = first + TID; i < end; i += NT) {
            const T coefficient = adjoint ? conj(a[k + i * lda]) : a[i + k * lda];
            x[i] = x[i] - extend(coefficient) * solved;
        }
        __syncthreads();
    }
}

template <class T> __device__ void solve(bool adjoint, i64 n, const T* a, i64 lda, Number<T>* x) {
    // A row permutation leaves the inverse 1- and infinity-norms invariant.
    solve_triangle<T>(adjoint, adjoint, !adjoint, n, a, lda, x);
    solve_triangle<T>(!adjoint, adjoint, adjoint, n, a, lda, x);
}

template <class W> __device__ Scaled sum_magnitudes(i64 n, const W* x) {
    Scaled sum{};
    for (i64 i = TID; i < n; i += NT) sum += magnitude(x[i]);
    return b_sum(sum);
}

struct Candidate {
    Scaled magnitude;
    i64 index;
};

__device__ Candidate choose(Candidate a, Candidate b) {
    if (b.index < 0) return a;
    if (a.index < 0 || larger(b.magnitude, a.magnitude)) return b;
    if (b.index < a.index && !larger(a.magnitude, b.magnitude)) return b;
    return a;
}

template <class W> __device__ i64 max_index(i64 n, const W* x) {
    Candidate best{{}, -1};
    for (i64 i = TID; i < n; i += NT) best = choose(best, {magnitude(x[i]), i});
    __shared__ Candidate maxima[NT];
    maxima[TID] = best;
    __syncthreads();
    for (int step = NT / 2; step != 0; step /= 2) {
        if (TID < step) maxima[TID] = choose(maxima[TID], maxima[TID + step]);
        __syncthreads();
    }
    const i64 index = maxima[0].index;
    __syncthreads();
    return index;
}

template <class T> __device__ void phases(i64 n, Number<T>* x, int8_t* previous) {
    for (i64 i = TID; i < n; i += NT) {
        if constexpr (tr<T>::cx) {
            const Scaled mag = magnitude(x[i]);
            x[i] = mag.mantissa == 0 ? extend(one<T>()) : ScaledComplex{x[i].re / mag, x[i].im / mag};
        } else {
            const int sign = x[i].mantissa >= 0 ? 1 : -1;
            previous[i] = (int8_t)sign;
            x[i] = scaled(sign);
        }
    }
    __syncthreads();
}

// Run the LACN2 estimator without a host round trip for each matrix-vector operation. The infinity-
// norm uses the same estimator on the adjoint. Each basis-vector iteration uses two LU solves.
template <class T>
__device__ Scaled estimate(bool adjoint, i64 n, const T* a, i64 lda, Number<T>* x, int8_t* signs) {
    using R = typename tr<T>::R;
    for (i64 i = TID; i < n; i += NT) x[i] = extend(mk<T>(R(1) / R(n)));
    __syncthreads();
    solve(adjoint, n, a, lda, x);
    Scaled estimate = sum_magnitudes(n, x);
    if (n == 1 || !isfinite(estimate.mantissa)) return estimate;

    phases<T>(n, x, signs);
    solve(!adjoint, n, a, lda, x);
    i64 j = max_index(n, x);
    for (int iteration = 2; iteration <= 5; ++iteration) {
        for (i64 i = TID; i < n; i += NT) x[i] = extend(mk<T>(i == j ? R(1) : R(0)));
        __syncthreads();
        solve(adjoint, n, a, lda, x);
        const Scaled old = estimate;
        estimate = sum_magnitudes(n, x);
        if (!isfinite(estimate.mantissa)) return estimate;
        if (!larger(estimate, old)) break;
        if constexpr (!tr<T>::cx) {
            int changed = 0;
            for (i64 i = TID; i < n; i += NT) changed |= signs[i] != (x[i].mantissa >= 0 ? 1 : -1);
            if (b_sum(changed) == 0) break;
        }
        phases<T>(n, x, signs);
        solve(!adjoint, n, a, lda, x);
        const i64 next = max_index(n, x);
        if (!larger(magnitude(x[next]), magnitude(x[j]))) break;
        j = next;
    }

    for (i64 i = TID; i < n; i += NT) {
        const R sign = i % 2 == 0 ? R(1) : R(-1);
        x[i] = extend(mk<T>(sign * (R(1) + R(i) / R(n - 1))));
    }
    __syncthreads();
    solve(adjoint, n, a, lda, x);
    const Scaled alternate = sum_magnitudes(n, x) * scaled(2. / (3. * (double)n));
    return !isfinite(alternate.mantissa) || larger(alternate, estimate) ? alternate : estimate;
}

} // namespace gecon_detail

template <class T>
__device__ void gecon(int adjoint, i64 n, Buf input, i64 lda, Buf anorm, Buf rcond, void* workspace) {
    using namespace gecon_detail;
    using R = typename tr<T>::R;
    static_assert(sizeof(Scaled) == 16 && sizeof(ScaledComplex) == 32);
    auto* result = ptr<R>(rcond, 0);
    if (n == 0) {
        if (TID == 0 && result) *result = R(1);
        return;
    }
    const R norm = b_bcast(TID == 0 ? *ptr<R>(anorm, 0) : R(0));
    if (norm == 0 || !isfinite(norm)) {
        if (TID == 0) *result = isnan(norm) ? norm : R(0);
        return;
    }
    const T* a = ptr<T>(input, 0);
    int singular = 0;
    for (i64 i = TID; i < n; i += NT) singular |= a[i + i * lda] == zero<T>();
    if (b_sum(singular)) {
        if (TID == 0) *result = R(0);
        return;
    }
    auto* x = static_cast<Number<T>*>(workspace);
    auto* signs = reinterpret_cast<int8_t*>(x + n);
    const Scaled inverse_norm = estimate(adjoint != 0, n, a, lda, x, signs);
    if (TID == 0)
        *result = inverse_norm.mantissa == 0 ? R(0) : R(narrow(scaled(1) / (scaled(norm) * inverse_norm)));
}

INST(gecon, (int adjoint, i64 n, Buf A, i64 lda, Buf anorm, Buf rcond, void* workspace),
     (adjoint, n, A, lda, anorm, rcond, workspace))
