// One variant (image size, direction, complex-GEMM choice) of MIOpen's FFT convolution kernels on the CPU: the same
// source as the GPU's (`crates/zlocm-dnn/kernels/conv_fft.cuh`), compiled with CFF_HOST, and an entry that runs one
// work-item of one kernel (`conv_fft_cpu_run.cpp` runs every work-item of a group as a thread). The build defines
// the variant's CFF_* macros and CFF_ENTRY, the entry's name.
#include <cmath>
#include <cstring>

struct CffDim {
    unsigned x, y, z;
};
extern thread_local CffDim cff_tid, cff_bid;
void cff_host_barrier();
#define threadIdx cff_tid
#define blockIdx cff_bid
#define CFF_HOST 1

namespace {
#include "conv_fft_prelude.cuh"
#include "conv_fft.cuh"
} // namespace

#undef float
#undef float2

/// Runs kernel `name` as the calling thread's work-item with the arguments `a` (pointers to each, in order); -1 when
/// the variant has no such kernel.
extern "C" int CFF_ENTRY(const char* name, void* const* a)
{
    auto is = [&](const char* k) { return std::strcmp(name, k) == 0; };
    auto u  = [&](int i) { return *static_cast<const unsigned*>(a[i]); };
#define CFF_IO(K, In, Out)                                                                        \
    if(is(#K))                                                                                    \
    {                                                                                             \
        K(*static_cast<In* const*>(a[0]), *static_cast<Out* const*>(a[1]), *static_cast<const CffParams*>(a[2])); \
        return 0;                                                                                 \
    }
#define CFF_T(K)                                                                                  \
    if(is(#K))                                                                                    \
    {                                                                                             \
        K(*static_cast<F2* const*>(a[0]), *static_cast<const CffParams*>(a[1]));                  \
        return 0;                                                                                 \
    }
    CFF_IO(MIOpenConvFFT_fwd_in, const F, F2)
    CFF_IO(MIOpenConvFFT_fwd_we, const F, F2)
    CFF_IO(MIOpenConvFFT_inv_out, const F2, F)
    CFF_T(MIOpenConvFFT_transpose_out)
#if !defined(CFF_IMG_SZ_7_7)
    CFF_T(MIOpenConvFFT_transpose_in)
    CFF_T(MIOpenConvFFT_transpose_we)
#endif
#if defined(CFF_IMG_SZ_27_27) || defined(CFF_IMG_SZ_28_28)
    CFF_T(MIOpenConvFFT_transpose_in_mod16)
    CFF_T(MIOpenConvFFT_transpose_we_mod16)
    CFF_T(MIOpenConvFFT_transpose_out_mod16)
#endif
    if(is("MIOpenConvFFT_cgemm"))
    {
        MIOpenConvFFT_cgemm(*static_cast<F2* const*>(a[0]), u(1), u(2), u(3), u(4), u(5), u(6), u(7), u(8), u(9),
                            u(10), u(11), u(12), u(13), *static_cast<const CffParams*>(a[14]));
        return 0;
    }
    return -1;
}
