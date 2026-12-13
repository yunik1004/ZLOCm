// The OpenCL C that MIOpen's MIOpenConvFFT.cl uses, for `conv_fft.cuh` on the GPU (nvcc) and on the CPU (a C++
// compiler, the reference the tests compare with; `CFF_HOST`).
//
// Arithmetic is AMD's: MIOpen builds the file with comgr's options (`src/comgr.cpp:168-195`: `-cl-std=CL2.0 -O3`,
// no fast or relaxed math, denormals kept), so clang contracts a multiply into an add or subtract of the same
// expression (`FP_CONTRACT` on: `fmuladd`, an FMA on gfx950) and nothing else. `F` and `F2` make that explicit: a
// product stays unrounded (`P`, `P2`) until an add or subtract takes it, the left operand's product first, as clang's
// `tryEmitFMulAdd` does, and every other operation rounds on its own (`__fadd_rn`, `__fmul_rn`, `__fmaf_rn` here,
// plain operations compiled without contraction on the CPU). `mad` is an FMA. A float times a double constant is a
// double product, rounded when converted back.
//
// Work-items: barriers (`barrier.sync`, which threads may reach at different instructions, so a branch's skipped
// lanes match its barriers in `cff_barriers`), group and local ids, and the problem's sizes MIOpen compiles in as
// macros, here a kernel argument copied to group-shared memory first. On the CPU each work-item of a group is a
// thread and groups run one after another (`conv_fft_cpu.cpp`), group-shared memory a static.
#pragma once

#ifdef CFF_HOST
#include <cmath>
#define __device__
#define __global__
#define __constant__
#define CFF_SHARED static
#define CFF_KERNEL
#define CFF_ADD(a, b) ((a) + (b))
#define CFF_SUB(a, b) ((a) - (b))
#define CFF_MUL(a, b) ((a) * (b))
#define CFF_FMA(a, b, c) std::fmaf(a, b, c)
#define CFF_DMUL(a, b) ((a) * (b))
#else
#define CFF_SHARED __shared__
#define CFF_KERNEL extern "C" __global__
#define CFF_ADD(a, b) __fadd_rn(a, b)
#define CFF_SUB(a, b) __fsub_rn(a, b)
#define CFF_MUL(a, b) __fmul_rn(a, b)
#define CFF_FMA(a, b, c) __fmaf_rn(a, b, c)
#define CFF_DMUL(a, b) __dmul_rn(a, b)
#endif

typedef unsigned int uint;

struct P;

/// An OpenCL float.
struct F {
    float v;
    F() = default;
    __device__ constexpr F(float x) : v(x) {}
    __device__ constexpr F(double x) : v(static_cast<float>(x)) {}
    __device__ constexpr F(int x) : v(static_cast<float>(x)) {}
    __device__ constexpr F(uint x) : v(static_cast<float>(x)) {}
    __device__ inline F(P p);
};

/// A float product not yet rounded.
struct P {
    F a, b;
};

__device__ inline F::F(P p) : v(CFF_MUL(p.a.v, p.b.v)) {}

/// An OpenCL float2.
struct F2 {
    F x, y;
};

/// A float2 product not yet rounded.
struct P2 {
    F2 a, b;
    __device__ operator F2() const { return F2{P{a.x, b.x}, P{a.y, b.y}}; }
};

// The operand kinds: a scalar (F, or a float, int or uint constant), a scalar product, a vector, a vector product.
__device__ inline F val(F x) { return x; }
__device__ inline F val(float x) { return F(x); }
__device__ inline F val(int x) { return F(x); }
__device__ inline F val(uint x) { return F(x); }
__device__ inline F val(P x) { return F(x); }
__device__ inline F2 vval(F2 x) { return x; }
__device__ inline F2 vval(P2 x) { return x; }
__device__ inline F2 vval(F x) { return F2{x, x}; }
__device__ inline F2 vval(float x) { return F2{F(x), F(x)}; }
__device__ inline F2 vval(P x) { return F2{F(x), F(x)}; }

template <class T> struct kind { static constexpr int v = 0; };
template <> struct kind<F> { static constexpr int v = 1; };
template <> struct kind<P> { static constexpr int v = 2; };
template <> struct kind<F2> { static constexpr int v = 3; };
template <> struct kind<P2> { static constexpr int v = 4; };
template <class A, class B> constexpr bool ours = kind<A>::v != 0 || kind<B>::v != 0;
template <class A, class B> constexpr bool vec = kind<A>::v >= 3 || kind<B>::v >= 3;

template <bool C, class T = void> struct when {};
template <class T> struct when<true, T> { typedef T type; };

__device__ inline F fadd(F a, F b) { return F(CFF_ADD(a.v, b.v)); }
__device__ inline F fsub(F a, F b) { return F(CFF_SUB(a.v, b.v)); }
__device__ inline F ffma(F a, F b, F c) { return F(CFF_FMA(a.v, b.v, c.v)); }
__device__ inline F fneg(F a) { return F(-a.v); }

// a * b + c and a * b - c, products of the left operand first (`tryEmitFMulAdd`).
__device__ inline F add_s(P l, F r) { return ffma(l.a, l.b, r); }
__device__ inline F add_s(F l, P r) { return ffma(r.a, r.b, l); }
__device__ inline F add_s(P l, P r) { return ffma(l.a, l.b, F(r)); }
__device__ inline F add_s(F l, F r) { return fadd(l, r); }
__device__ inline F sub_s(P l, F r) { return ffma(l.a, l.b, fneg(r)); }
__device__ inline F sub_s(F l, P r) { return ffma(fneg(r.a), r.b, l); }
__device__ inline F sub_s(P l, P r) { return ffma(l.a, l.b, fneg(F(r))); }
__device__ inline F sub_s(F l, F r) { return fsub(l, r); }

template <class T> __device__ inline auto lane(T x, int) -> typename when<kind<T>::v == 1, F>::type { return x; }
template <class T> __device__ inline auto lane(T x, int) -> typename when<kind<T>::v == 2, P>::type { return x; }
template <class T> __device__ inline auto lane(T x, int) -> typename when<kind<T>::v == 0, F>::type { return val(x); }
__device__ inline F lane(F2 x, int i) { return i ? x.y : x.x; }
__device__ inline P lane(P2 x, int i) { return i ? P{x.a.y, x.b.y} : P{x.a.x, x.b.x}; }

template <class A, class B>
__device__ inline auto operator+(A a, B b) -> typename when<ours<A, B> && !vec<A, B>, F>::type
{
    return add_s(lane(a, 0), lane(b, 0));
}
template <class A, class B>
__device__ inline auto operator-(A a, B b) -> typename when<ours<A, B> && !vec<A, B>, F>::type
{
    return sub_s(lane(a, 0), lane(b, 0));
}
template <class A, class B>
__device__ inline auto operator*(A a, B b) -> typename when<ours<A, B> && !vec<A, B>, P>::type
{
    return P{val(a), val(b)};
}
template <class A, class B>
__device__ inline auto operator+(A a, B b) -> typename when<vec<A, B>, F2>::type
{
    return F2{add_s(lane(a, 0), lane(b, 0)), add_s(lane(a, 1), lane(b, 1))};
}
template <class A, class B>
__device__ inline auto operator-(A a, B b) -> typename when<vec<A, B>, F2>::type
{
    return F2{sub_s(lane(a, 0), lane(b, 0)), sub_s(lane(a, 1), lane(b, 1))};
}
template <class A, class B>
__device__ inline auto operator*(A a, B b) -> typename when<vec<A, B>, P2>::type
{
    return P2{vval(a), vval(b)};
}

// A float times a double constant (`(a + b) * 0.5`): double arithmetic.
__device__ inline double operator*(F a, double b) { return CFF_DMUL(static_cast<double>(a.v), b); }
__device__ inline double operator*(double a, F b) { return CFF_DMUL(a, static_cast<double>(b.v)); }

__device__ inline F operator-(F a) { return fneg(a); }
__device__ inline P operator-(P a) { return P{fneg(a.a), a.b}; }
__device__ inline F2 operator-(F2 a) { return F2{fneg(a.x), fneg(a.y)}; }
__device__ inline P2 operator-(P2 a) { return P2{-a.a, a.b}; }
__device__ inline F operator+(F a) { return a; }

template <class B> __device__ inline F& operator+=(F& a, B b) { return a = a + b; }
template <class B> __device__ inline F& operator-=(F& a, B b) { return a = a - b; }
template <class B> __device__ inline F2& operator+=(F2& a, B b) { return a = a + b; }
template <class B> __device__ inline F2& operator-=(F2& a, B b) { return a = a - b; }
template <class B> __device__ inline F2& operator*=(F2& a, B b) { return a = a * b; }

/// OpenCL's `mad`: `fmuladd`, an FMA on gfx950.
__device__ inline F mad(F a, F b, F c) { return ffma(a, b, c); }

struct CffParams {
    int batch;
    int nfilter;
    int channels;
    int halfw;
};

CFF_SHARED CffParams cff_s;

#define CFF_BATCH (cff_s.batch)
#define CFF_NFILTER (cff_s.nfilter)
#define CFF_CHANNELS (cff_s.channels)
#define CFF_HALFW (cff_s.halfw)
#define CFF_INIT                                                    \
    if(threadIdx.x == 0 && threadIdx.y == 0 && threadIdx.z == 0)   \
        cff_s = cffp;                                               \
    cff_barrier();

#define CLK_LOCAL_MEM_FENCE 0

#ifdef CFF_HOST
__device__ inline void cff_barrier() { cff_host_barrier(); }
__device__ inline void __threadfence_block() {}
#else
__device__ inline void cff_barrier() { asm volatile("barrier.sync 0;" ::: "memory"); }
#endif
__device__ inline void cff_barriers(int n)
{
    for(int i = 0; i < n; i++)
        cff_barrier();
}

__device__ inline uint get_local_id(uint d) { return d == 0 ? threadIdx.x : d == 1 ? threadIdx.y : threadIdx.z; }
__device__ inline uint get_group_id(uint d) { return d == 0 ? blockIdx.x : d == 1 ? blockIdx.y : blockIdx.z; }

#define float F
#define float2 F2
