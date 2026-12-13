// MIOpen's RNN element-wise steps: the 2D tensor operations its legacy RNN code calls (OpTensor, CopyTensor,
// activation forward and backward, the squashed OpTensor that sums rows) and the LSTM hidden-state update kernels
// of MIOpenRNNHiddenStateUpdate.cl (LSTMFwdHidUpdate, LSTMBwdHidUpdate). The activations and the LSTM updates compute
// in the tensor's type (float, or half) operation for operation as MIOpen's OpenCL build does on gfx950: AMD's math
// (amd_math.h), OpenCL's float and half division, and fp-contract on (a product added within one expression fused).
// OpTensor computes as Op2dTensorLite (MIOpenTensorKernels.cl:678-800, OpenCL: nothing fused) and the row sums as
// Op2dTensorSquash (MIOpenTensorKernelsHip.cpp:161-340, HIP: fused), in the tensor's type too. The file builds with
// -fmad=false: every fused multiply-add is the source's.
#include "common.cuh"

#include "amd_math.h"

// A matrix: the address of its first element and its row stride in elements.
struct Mat {
    uint64_t p;
    int64_t rs;
};

template <class T> __device__ __forceinline__ T* at(const Mat& m, int64_t r, int64_t c) {
    return reinterpret_cast<T*>(m.p) + r * m.rs + c;
}

#define RNN_ADD 0
#define RNN_MUL 1
#define RNN_COPY 2
#define RNN_SIGMOID 3
#define RNN_TANH 4
#define RNN_RELU 5
#define RNN_FILL 6

// Each operation of type T rounded once: float, or half (MIOpen's `_FLOAT_PREC` half arithmetic).
template <class T> struct Ar;
template <> struct Ar<float> {
    static __device__ __forceinline__ float c(float v) { return v; }
    static __device__ __forceinline__ float factor(float v) { return v; }
    static __device__ __forceinline__ float mul(float a, float b) { return __fmul_rn(a, b); }
    static __device__ __forceinline__ float add(float a, float b) { return __fadd_rn(a, b); }
    static __device__ __forceinline__ float sub(float a, float b) { return __fsub_rn(a, b); }
    static __device__ __forceinline__ float fma(float a, float b, float d) { return __fmaf_rn(a, b, d); }
    static __device__ __forceinline__ float div(float a, float b) { return zlocm_amd::divf(a, b); }
    static __device__ __forceinline__ float exp(float a) { return zlocm_amd::expf(a); }
    static __device__ __forceinline__ float tanh(float a) { return zlocm_amd::tanhf(a); }
    static __device__ __forceinline__ float neg(float a) { return -a; }
    static __device__ __forceinline__ bool gt0(float a) { return a > 0.f; }
};
template <> struct Ar<__half> {
    static __device__ __forceinline__ __half c(float v) { return __float2half_rn(v); }
    // A float factor as the half `as_float` gives the kernels (half_float's conversion, toward zero).
    static __device__ __forceinline__ __half factor(float v) { return __float2half_rz(v); }
    static __device__ __forceinline__ __half mul(__half a, __half b) { return __hmul_rn(a, b); }
    static __device__ __forceinline__ __half add(__half a, __half b) { return __hadd_rn(a, b); }
    static __device__ __forceinline__ __half sub(__half a, __half b) { return __hsub_rn(a, b); }
    static __device__ __forceinline__ __half fma(__half a, __half b, __half d) { return __hfma(a, b, d); }
    static __device__ __forceinline__ __half div(__half a, __half b) { return zlocm_amd::hdiv(a, b); }
    static __device__ __forceinline__ __half exp(__half a) { return zlocm_amd::hexp(a); }
    static __device__ __forceinline__ __half tanh(__half a) { return zlocm_amd::htanh(a); }
    static __device__ __forceinline__ __half neg(__half a) { return __hneg(a); }
    static __device__ __forceinline__ bool gt0(__half a) { return __hgt(a, __float2half_rn(0.f)); }
};

// activation_functions.h's Sigmoid (:59): 1 / (1 + exp(-x)).
template <class T> __device__ __forceinline__ T sigmoid(T x) {
    using A = Ar<T>;
    return A::div(A::c(1.f), A::add(A::c(1.f), A::exp(A::neg(x))));
}

// MIOpenNeuron.cl's activations as the RNN's descriptors set them (ocl/rnnocl.cpp:1502-1512: logistic, tanh with
// alpha and beta 1, relu), alpha and beta kernel arguments: sigmoid (activation_functions.h:59), beta tanh(alpha x)
// (:73), x (x > 0) (:45).
template <class T> __device__ __forceinline__ T activ(int kind, T x) {
    using A = Ar<T>;
    const T one = A::c(1.f);
    switch (kind) {
    case RNN_SIGMOID: return sigmoid(x);
    case RNN_TANH: return A::mul(one, A::tanh(A::mul(one, x)));
    default: return A::mul(x, A::c(A::gt0(x) ? 1.f : 0.f));
    }
}

// Their derivatives times `dy` (activation_functions.h): dy y (1 - y) (:337), dy alpha (beta - y y / beta) with
// alpha and beta 1 (:318), dy (x > 0) (:299).
template <class T> __device__ __forceinline__ T activ_diff(int kind, T dy, T x, T y) {
    using A = Ar<T>;
    const T one = A::c(1.f);
    switch (kind) {
    case RNN_SIGMOID: return A::mul(A::mul(dy, y), A::sub(one, y));
    case RNN_TANH: return A::mul(A::mul(dy, one), A::sub(one, A::div(A::mul(y, y), one)));
    default: return A::mul(dy, A::c(A::gt0(x) ? 1.f : 0.f));
    }
}

// MIOpenRNNHiddenStateUpdate.cl's activations, their parameters the constant 1 (folded): tanh(x), and the tanh
// derivative dy (1 - y y).
template <class T> __device__ __forceinline__ T tanh_diff1(T dy, T y) {
    using A = Ar<T>;
    return A::mul(dy, A::sub(A::c(1.f), A::mul(y, y)));
}
template <class T> __device__ __forceinline__ T sigmoid_diff(T dy, T y) {
    using A = Ar<T>;
    return A::mul(A::mul(dy, y), A::sub(A::c(1.f), y));
}

// c = op(alpha0 a, alpha1 b) + beta c (OpTensor), c = a (copy), or c = f(a) (activation forward), or c = alpha0
// (fill); b of row stride 0 broadcasts a row.
struct Op2d {
    Mat a, b, c;
    int64_t rows, cols;
    int32_t kind;
    float alpha0, alpha1, beta;
};

// Op2dTensorLite's element (MIOpenTensorKernels.cl:710-800): both operands read and scaled, the operation
// (miopenAdd or miopenMul, a function: nothing fused), added to 0 when beta is 0, else to c beta.
template <class T> __device__ __forceinline__ T lite(const Op2d& o, T a, T b, const T* c) {
    using A = Ar<T>;
    const T beta = A::factor(o.beta);
    const T x = A::mul(a, A::factor(o.alpha0)), y = A::mul(b, A::factor(o.alpha1));
    const T v = o.kind == RNN_ADD ? A::add(x, y) : A::mul(x, y);
    return A::add(to_f(beta) == 0.f ? A::c(0.f) : A::mul(*c, beta), v);
}

template <class T> __device__ void rnn_op_impl(const Op2d& o) {
    GRID_LOOP(i, o.rows * o.cols) {
        int64_t r = i / o.cols, k = i % o.cols;
        T* c = at<T>(o.c, r, k);
        if (o.kind == RNN_COPY) {
            *c = *at<T>(o.a, r, k);
        } else if (o.kind == RNN_FILL) {
            *c = from_f<T>(o.alpha0);
        } else if (o.kind >= RNN_SIGMOID) {
            *c = activ<T>(o.kind, *at<T>(o.a, r, k));
        } else {
            *c = lite<T>(o, *at<T>(o.a, r, k), *at<T>(o.b, r, k), c);
        }
    }
}

extern "C" __global__ void rnn_op_f32(const Op2d o) { rnn_op_impl<float>(o); }
extern "C" __global__ void rnn_op_f16(const Op2d o) { rnn_op_impl<__half>(o); }

// dx = f'(x, y) dy (activation backward with alpha 1, beta 0).
struct ActBwd {
    Mat y, dy, x, dx;
    int64_t rows, cols;
    int32_t kind;
};

template <class T> __device__ void rnn_act_bwd_impl(const ActBwd& o) {
    GRID_LOOP(i, o.rows * o.cols) {
        int64_t r = i / o.cols, k = i % o.cols;
        *at<T>(o.dx, r, k) = activ_diff<T>(o.kind, *at<T>(o.dy, r, k), *at<T>(o.x, r, k), *at<T>(o.y, r, k));
    }
}

extern "C" __global__ void rnn_act_bwd_f32(const ActBwd o) { rnn_act_bwd_impl<float>(o); }
extern "C" __global__ void rnn_act_bwd_f16(const ActBwd o) { rnn_act_bwd_impl<__half>(o); }

// The one-row c = beta c + sum over the rows r of b of (alpha0 a + alpha1 b[r]) (Op2dTensorSquash with add,
// MIOpenTensorKernelsHip.cpp:161-340): per column, a scaled once (0 when alpha0 is 0), c scaled (0 when beta is 0),
// then row after row c += a + b[r] alpha1 (b not read when alpha1 is 0), in the tensor's type. hipcc fuses
// a + b[r] alpha1; a and c beta come from branches of their own, so neither fuses.
struct Squash {
    Mat a, b, c;
    int64_t rows, cols;
    float alpha0, alpha1, beta;
};

template <class T> __device__ void rnn_squash_impl(const Squash& o) {
    using A = Ar<T>;
    const T alpha0 = A::factor(o.alpha0), alpha1 = A::factor(o.alpha1), beta = A::factor(o.beta);
    const bool use0 = to_f(alpha0) != 0.f, use1 = to_f(alpha1) != 0.f, use_beta = to_f(beta) != 0.f;
    GRID_LOOP(k, o.cols) {
        const T a = use0 ? A::mul(*at<T>(o.a, 0, k), alpha0) : A::c(0.f);
        T* c = at<T>(o.c, 0, k);
        T v = use_beta ? A::mul(*c, beta) : A::c(0.f);
        for (int64_t r = 0; r < o.rows; ++r)
            v = A::add(v, use1 ? A::fma(*at<T>(o.b, r, k), alpha1, a) : A::add(a, A::c(0.f)));
        *c = v;
    }
}

extern "C" __global__ void rnn_squash_f32(const Squash o) { rnn_squash_impl<float>(o); }
extern "C" __global__ void rnn_squash_f16(const Squash o) { rnn_squash_impl<__half>(o); }

// LSTMFwdHidUpdate's arguments: element offsets into the reserve space `rs` (the workspace for inference) and `cx`.
struct LstmFwd {
    uint64_t cx, rs;
    int64_t hy_h, hy_stride;
    int64_t cx_offset, i_offset, f_offset, o_offset, c_offset, cell_offset, cell_offset_pre, activ_cell_offset,
        hidden_offset;
    int32_t use_cx, is_seq_begin, direction, cur_batch, use_batch, inference;
};

// LSTMFwdHidUpdate (MIOpenRNNHiddenStateUpdate.cl:71-195), one element per thread: s = i c + f c_prev fused as
// the source's `i * c + f * cx` (:170), h = o tanh(s) (:190).
template <class T> __device__ void rnn_lstm_fwd_impl(const LstmFwd& a) {
    using A = Ar<T>;
    T* rs = reinterpret_cast<T*>(a.rs);
    const T* cx = reinterpret_cast<const T*>(a.cx);
    int64_t total = a.cur_batch * a.hy_h;
    if (total < 1) total = 1;
    GRID_LOOP(gid, total) {
        int64_t b = gid / a.hy_h, h = gid - b * a.hy_h, rsv = b * a.hy_stride + h;
        T i = sigmoid(rs[a.i_offset + rsv]);
        T f = sigmoid(rs[a.f_offset + rsv]);
        T o = sigmoid(rs[a.o_offset + rsv]);
        T c = A::tanh(rs[a.c_offset + rsv]);
        T prev = A::c(0.f);
        if (a.is_seq_begin) {
            if (a.use_cx) prev = cx[a.cx_offset + gid];
        } else if (b < a.use_batch) {
            prev = rs[a.cell_offset_pre + rsv];
        } else if (a.direction == 1 && a.use_cx) {
            prev = cx[a.cx_offset + gid];
        }
        T s = A::fma(i, c, A::mul(f, prev));
        T tc = A::tanh(s);
        if (!a.inference) {
            rs[a.i_offset + rsv] = i;
            rs[a.f_offset + rsv] = f;
            rs[a.o_offset + rsv] = o;
            rs[a.c_offset + rsv] = c;
        }
        rs[a.cell_offset + rsv] = s;
        if (!a.inference) rs[a.activ_cell_offset + b * a.hy_stride / 6 + h] = tc;
        rs[a.hidden_offset + rsv] = A::mul(o, tc);
    }
}

extern "C" __global__ void rnn_lstm_fwd_f32(const LstmFwd a) { rnn_lstm_fwd_impl<float>(a); }
extern "C" __global__ void rnn_lstm_fwd_f16(const LstmFwd a) { rnn_lstm_fwd_impl<__half>(a); }

// LSTMBwdHidUpdate's arguments: element offsets into `cx`, `dcy`, the reserve space `rs` and the workspace `ws`.
struct LstmBwd {
    uint64_t cx, dcy, rs, ws;
    int64_t hy_h, hy_stride;
    int64_t cx_offset, dcy_offset, i_offset, f_offset, o_offset, c_offset, activ_cell_offset, cell_offset_pre,
        di_offset, df_offset, do_offset, dc_offset, dcell_offset, dcell_offset_pre, dhidden_offset, f_offset_pre;
    int32_t use_cx, use_dcy, is_seq_begin, is_seq_end, direction, cur_batch, use_batch, use_batch2;
};

// LSTMBwdHidUpdate (MIOpenRNNHiddenStateUpdate.cl:199-447), one element per thread: dc_t = dh o (1 - tanh(c)^2)
// plus dcy, or the next step's dc f fused as the source's `dcx += s * f` (:306); the gates' gradients through the
// derivatives of their activations.
template <class T> __device__ void rnn_lstm_bwd_impl(const LstmBwd& a) {
    using A = Ar<T>;
    T* rs = reinterpret_cast<T*>(a.rs);
    T* ws = reinterpret_cast<T*>(a.ws);
    const T* cx = reinterpret_cast<const T*>(a.cx);
    const T* dcy = reinterpret_cast<const T*>(a.dcy);
    int64_t total = a.cur_batch * a.hy_h;
    if (total < 1) total = 1;
    GRID_LOOP(gid, total) {
        int64_t b = gid / a.hy_h, h = gid - b * a.hy_h, rsv = b * a.hy_stride + h;
        T dh = ws[a.dhidden_offset + rsv];
        T o = rs[a.o_offset + rsv];
        T i = rs[a.i_offset + rsv];
        T c = rs[a.c_offset + rsv];
        T tc = rs[a.activ_cell_offset + b * a.hy_stride / 6 + h];
        T dcx = tanh_diff1(A::mul(dh, o), tc);
        if (a.is_seq_end) {
            if (a.use_dcy) dcx = A::add(dcx, dcy[a.dcy_offset + gid]);
        } else if (b < a.use_batch) {
            dcx = A::fma(ws[a.dcell_offset_pre + rsv], rs[a.f_offset_pre + rsv], dcx);
        } else if (a.direction == 0 && a.use_dcy) {
            dcx = A::add(dcx, dcy[a.dcy_offset + gid]);
        }
        T df = A::c(0.f);
        if (a.is_seq_begin) {
            if (a.use_cx) df = A::mul(cx[a.cx_offset + gid], dcx);
        } else if (b < a.use_batch2) {
            df = A::mul(rs[a.cell_offset_pre + rsv], dcx);
        } else if (a.direction == 1 && a.use_cx) {
            df = A::mul(cx[a.cx_offset + gid], dcx);
        }
        T f = rs[a.f_offset + rsv];
        ws[a.df_offset + rsv] = sigmoid_diff(df, f);
        ws[a.di_offset + rsv] = sigmoid_diff(A::mul(c, dcx), i);
        ws[a.do_offset + rsv] = sigmoid_diff(A::mul(tc, dh), o);
        ws[a.dc_offset + rsv] = tanh_diff1(A::mul(i, dcx), c);
        ws[a.dcell_offset + rsv] = dcx;
        ws[a.dhidden_offset + rsv] = dh;
    }
}

extern "C" __global__ void rnn_lstm_bwd_f32(const LstmBwd a) { rnn_lstm_bwd_impl<float>(a); }
extern "C" __global__ void rnn_lstm_bwd_f16(const LstmBwd a) { rnn_lstm_bwd_impl<__half>(a); }
