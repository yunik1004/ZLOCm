// An instance's setup kernel or its kernels (zlocm_ck_begin.hpp), for `ck::tensor_operation::device::instance::
// ZlocmCkOp` (the instance), `ZLOCM_CK_ND` (spatial dimensions) and `ZLOCM_CK_DIR` (0 forward, 1 backward data,
// 2 backward weights, 3 backward weights with D tensors).

// The problem as MIOpen's CK solvers pass it (`CKArgs::MakeArgPtr`): forward x, w, y; backward data dy, w, dx;
// backward weights x, dy, dw (`a`, `b`, `e`, the last the output), each with its G, N or K, C or K, spatial lengths
// and strides; the convolution's strides, dilations and pads (the right ones as MIOpen adjusts them); the K batches
// (`split_k`) and the workspace.
struct ZlocmCkProblem
{
    const void* a;
    const void* b;
    void* e;
    void* workspace;
    int split_k;
    int al[6], as[6], bl[6], bs[6], el[6], es[6];
    int stride[3], dil[3], lpad[3], rpad[3];
};

namespace zlocm_ck {
using Op          = ck::tensor_operation::device::instance::ZlocmCkOp;
constexpr int D = ZLOCM_CK_ND;

#ifdef ZLOCM_CK_SETUP
template <int N>
__device__ std::array<ck::index_t, N> arr(const int* v)
{
    std::array<ck::index_t, N> r{};
    for(int i = 0; i < N; ++i)
        r[i] = v[i];
    return r;
}

// A pointer the operation's typed pointer parameters take.
struct Ptr
{
    void* p;
    template <class T>
    __device__ operator T*() const
    {
        return static_cast<T*>(p);
    }
};

__device__ auto make(const ZlocmCkProblem& p)
{
    const Ptr a{const_cast<void*>(p.a)}, b{const_cast<void*>(p.b)}, e{p.e};
#if ZLOCM_CK_DIR == 0
    return Op::MakeArgument(p.a, p.b, {}, p.e, arr<D + 3>(p.al), arr<D + 3>(p.as), arr<D + 3>(p.bl),
                            arr<D + 3>(p.bs), {}, {}, arr<D + 3>(p.el), arr<D + 3>(p.es), arr<D>(p.stride),
                            arr<D>(p.dil), arr<D>(p.lpad), arr<D>(p.rpad), {}, {}, {});
#elif ZLOCM_CK_DIR == 1
    return Op::MakeArgument(p.a, p.b, {}, p.e, arr<D + 3>(p.al), arr<D + 3>(p.as), arr<D + 3>(p.bl),
                            arr<D + 3>(p.bs), {}, {}, arr<D + 3>(p.el), arr<D + 3>(p.es), arr<D>(p.stride),
                            arr<D>(p.dil), arr<D>(p.lpad), arr<D>(p.rpad), {}, {}, {}, p.split_k);
#elif ZLOCM_CK_DIR == 2
    return Op::MakeArgument(a, e, b, arr<D + 3>(p.al), arr<D + 3>(p.as), arr<D + 3>(p.el), arr<D + 3>(p.es),
                            arr<D + 3>(p.bl), arr<D + 3>(p.bs), arr<D>(p.stride), arr<D>(p.dil), arr<D>(p.lpad),
                            arr<D>(p.rpad), {}, {}, {}, p.split_k);
#else
    return Op::MakeArgument(a, e, b, {}, arr<D + 3>(p.al), arr<D + 3>(p.as), arr<D + 3>(p.el), arr<D + 3>(p.es),
                            arr<D + 3>(p.bl), arr<D + 3>(p.bs), {}, {}, arr<D>(p.stride), arr<D>(p.dil),
                            arr<D>(p.lpad), arr<D>(p.rpad), {}, {}, {}, p.split_k);
#endif
}
} // namespace zlocm_ck

// What MIOpen's invoker does with the instance (`InitInvokerFactoryNHWC`): the argument, the workspace given to it
// (`SetWorkSpacePointer`'s assignment), the invoker run; one thread runs it, into `out`.
extern "C" __global__ void zlocm_ck_setup(const ZlocmCkProblem* p, unsigned char* out)
{
    zlocm_ck::log  = out;
    zlocm_ck::used = 0;
    auto arg       = zlocm_ck::make(*p);
    if(p->workspace)
        arg.p_workspace_ = p->workspace;
    zlocm_ck::Op::Invoker{}.Run(arg, StreamConfig{});
    const unsigned none[7] = {};
    zlocm_ck::head(0, 0, 0, none);
}
#else
} // namespace zlocm_ck

// Every kernel the invoker can launch, instantiated.
void zlocm_ck_kernels(const zlocm_ck::Op::Argument& arg) { zlocm_ck::Op::Invoker{}.Run(arg, StreamConfig{}); }
#endif
