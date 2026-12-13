// MIOpen 7.2.4's OpTensor of floating-point tensors, C = op(alpha0 * A, alpha1 * B) + beta * C, as its solvers'
// kernels compute it (projects/miopen/src/kernels/MIOpenTensorKernelsHip.cpp, MIOpenTensorKernels.cl): in the data
// type's precision (prec.cuh), each kernel's expression with the multiply-adds AMD's compilers contract in it (HIP
// kernels contract across statements and inlined calls, `-ffp-contract=fast`; OpenCL ones within an expression
// only, and not into the operation, a called function), and the 1-to-3-dimensional kernels' own walk over C.
#include "prec.cuh"

// op: 0 add, 1 multiply, 2 minimum, 3 maximum (miopenAdd ... miopenMax, the comparisons' NaN rules included).
template <class P> __device__ __forceinline__ P op_of(int op, P x, P y) {
    switch (op) {
    case 0: return x + y;
    case 1: return x * y;
    case 2: return x < y ? x : y;
    default: return x > y ? x : y;
    }
}

// op(x * ax, y * ay) where AMD's compiler contracts the add into a fused multiply-add of the first product.
template <class P> __device__ __forceinline__ P op_fused(int op, P x, P ax, P y, P ay) {
    return op == 0 ? p_fma(x, ax, y * ay) : op_of(op, x * ax, y * ay);
}

// Forms of the expression, by kernel:
// 0: Op1dTensorGeneric (HIP): r = op(a*al0, b*al1); c = use_beta ? c*beta + r : r.
// 1: Op2dTensorGeneric, Op3dTensorGeneric (HIP): c = op(b*al1, a*al0) + (use_beta ? c : 0) * beta.
// 2: OpTensorFwdBias, OpTensorLeadingOnes, Op4dTensorGeneric, Op5dTensorGeneric (OpenCL):
//    c = op(a*al0, b*al1), plus beta * c (contracted) unless beta is 0.
// 3: Op4dTensorLite (HIP): c = (beta == 0 || !use_beta ? 0 : c*beta) + op(a*al0, b*al1).
// 4: Op2dTensorLite (OpenCL): as 3, the statements not contracted together.
template <class P>
__device__ __forceinline__ P op_tensor_form(int form, int op, P a, P b, P c, P al0, P al1, P beta, int use_beta) {
    const P zero = p_of<P>(0.f);
    switch (form) {
    case 0: {
        P r = op_fused(op, a, al0, b, al1);
        return use_beta ? p_fma(c, beta, r) : r;
    }
    case 1: {
        P cv = use_beta ? c : zero;
        // A product of products fuses with the sum itself, being its first operand.
        if (op == 1) return p_fma(b * al1, a * al0, cv * beta);
        return p_fma(cv, beta, op_fused(op, b, al1, a, al0));
    }
    case 2: {
        P r = op_of(op, a * al0, b * al1);
        return beta == zero ? r : p_fma(beta, c, r);
    }
    case 3: {
        P r = op_fused(op, a, al0, b, al1);
        if (beta == zero || !use_beta) return zero + r;
        return p_fma(c, beta, r);
    }
    default: {
        P r = op_of(op, a * al0, b * al1);
        if (beta == zero || !use_beta) return zero + r;
        return c * beta + r;
    }
    }
}

// Forms 2 to 4 over C's elements, A, B and C where the host's layouts say (B broadcast by zero strides).
template <class T>
__device__ void op_tensor_elem_impl(int form, int op, Tensor a, const T* ap, Tensor b, const T* bp, Tensor c, T* cp,
                                    typename Param<typename Prec<T>::type>::type al0,
                                    typename Param<typename Prec<T>::type>::type al1,
                                    typename Param<typename Prec<T>::type>::type beta, int use_beta) {
    typedef typename Prec<T>::type P;
    GRID_LOOP(i, c.numel()) {
        T* o = cp + c.offset(i);
        P cv = (form == 2 || use_beta) ? to_p(*o) : p_of<P>(0.f);
        *o = from_p<T>(op_tensor_form<P>(form, op, to_p(ap[a.offset(i)]), to_p(bp[b.offset(i)]), cv, param<P>(al0),
                                         param<P>(al1), param<P>(beta), use_beta));
    }
}
INSTANTIATE(op_tensor_elem,
            (int form, int op, Tensor a, const T* ap, Tensor b, const T* bp, Tensor c, T* cp,
             typename Param<typename Prec<T>::type>::type al0, typename Param<typename Prec<T>::type>::type al1,
             typename Param<typename Prec<T>::type>::type beta, int use_beta),
            (form, op, a, ap, b, bp, c, cp, al0, al1, beta, use_beta))

// Op1dTensorGeneric, Op2dTensorGeneric and Op3dTensorGeneric as they walk C: each thread from its global id, A and C
// advanced by the offsets of the grid's size (not the offsets of the next elements, when a dimension's index carries),
// until C's pointer passes its first dimension's length times that stride; B addressed from the id each time. `c`
// holds C's lengths and strides (1 to 3 dimensions), `a` and `b` their strides (B's 0 where broadcast).
template <class T>
__device__ void op_tensor_generic_impl(int op, Tensor a, const T* ap, Tensor b, const T* bp, Tensor c, T* cp,
                                       typename Param<typename Prec<T>::type>::type al0,
                                       typename Param<typename Prec<T>::type>::type al1,
                                       typename Param<typename Prec<T>::type>::type beta, int use_beta) {
    typedef typename Prec<T>::type P;
    const int nd = c.ndim;
    const uint64_t gid0 = (uint64_t)blockIdx.x * blockDim.x + threadIdx.x;
    const uint64_t step = (uint64_t)gridDim.x * blockDim.x;
    // The offset `idx` maps to by the kernel's division by C's inner lengths.
    auto at = [&](const Tensor& t, uint64_t idx) -> int64_t {
        if (nd == 1) return (int64_t)idx * t.strides[0];
        if (nd == 2) return (int64_t)(idx / c.lens[1]) * t.strides[0] + (int64_t)(idx % c.lens[1]) * t.strides[1];
        uint64_t ch = c.lens[1] * c.lens[2];
        return (int64_t)(idx / ch) * t.strides[0] + (int64_t)((idx % ch) / c.lens[2]) * t.strides[1] +
               (int64_t)((idx % ch) % c.lens[2]) * t.strides[2];
    };
    int64_t ao = at(a, gid0), co = at(c, gid0);
    const int64_t astep = at(a, step), cstep = at(c, step);
    const int64_t cend = c.lens[0] * c.strides[0];
    // Elements the tensors span: where the walk leaves them (strides not ordered outermost first), it skips the
    // element MIOpen's kernel would touch past them.
    auto span = [&](const Tensor& t) -> int64_t {
        int64_t s = 1;
        for (int d = 0; d < nd; ++d) s += (c.lens[d] - 1) * t.strides[d];
        return s;
    };
    const int64_t aspan = span(a), cspan = span(c);
    uint64_t gid = gid0;
    const P pa0 = param<P>(al0), pa1 = param<P>(al1), pb = param<P>(beta);
    while (co < cend) {
        if (ao >= aspan || co >= cspan) {
            ao += astep;
            co += cstep;
            gid += step;
            continue;
        }
        P av = to_p(ap[ao]), bv = to_p(bp[at(b, gid)]);
        T* o = cp + co;
        if (nd == 1) {
            *o = from_p<T>(op_tensor_form<P>(0, op, av, bv, use_beta ? to_p(*o) : p_of<P>(0.f), pa0, pa1, pb, use_beta));
        } else {
            *o = from_p<T>(op_tensor_form<P>(1, op, av, bv, use_beta ? to_p(*o) : p_of<P>(0.f), pa0, pa1, pb, use_beta));
        }
        ao += astep;
        co += cstep;
        gid += step;
    }
}
INSTANTIATE(op_tensor_generic,
            (int op, Tensor a, const T* ap, Tensor b, const T* bp, Tensor c, T* cp,
             typename Param<typename Prec<T>::type>::type al0, typename Param<typename Prec<T>::type>::type al1,
             typename Param<typename Prec<T>::type>::type beta, int use_beta),
            (op, a, ap, b, bp, c, cp, al0, al1, beta, use_beta))

// TransformTensor's SubTensorOpWithTransform<n>d (MIOpenSubTensorOpWithTransformKernel.cl:110-138, OpenCL, `mad` a
// fused multiply-add), by `form`: 0 y = x (alpha one and beta zero), 1 y = x * alpha (beta zero), 2
// y = fma(y, beta, x) (alpha one), 3 y = fma(x, alpha, y * beta); in the data type's precision.
template <class T>
__device__ void transform_float_impl(int form, Tensor x, const T* xp, Tensor y, T* yp,
                                     typename Param<typename Prec<T>::type>::type alpha,
                                     typename Param<typename Prec<T>::type>::type beta) {
    typedef typename Prec<T>::type P;
    const P al = param<P>(alpha), be = param<P>(beta);
    GRID_LOOP(i, y.numel()) {
        T* o = yp + y.offset(i);
        const T s = xp[x.offset(i)];
        if (form == 0) {
            *o = s;
            continue;
        }
        const P v = to_p(s);
        P r;
        if (form == 1) r = v * al;
        else if (form == 2) r = p_fma(to_p(*o), be, v);
        else r = p_fma(v, al, to_p(*o) * be);
        *o = from_p<T>(r);
    }
}
INSTANTIATE(transform_float,
            (int form, Tensor x, const T* xp, Tensor y, T* yp, typename Param<typename Prec<T>::type>::type alpha,
             typename Param<typename Prec<T>::type>::type beta),
            (form, x, xp, y, yp, alpha, beta))
