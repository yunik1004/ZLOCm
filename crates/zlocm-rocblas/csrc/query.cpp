// The device memory rocBLAS 7.2.4's BLAS functions report in a size query (rocblas_start_device_memory_size_query),
// by rocBLAS's own formulas: the reductions' workspace (library/src/blas1/rocblas_reduction.hpp, with the constants
// of include/int64_helpers.hpp), syrk's and herk's GEMM-only algorithm (blas3/rocblas_syrk_herk.hpp, thresholds of
// blas3/rocblas_level3_threshold.hpp), and gemv's and hemv's/symv's kernel workspace (internal.cpp's ports of
// rocblas_internal_gemv_kernel_workspace_size{,_64} and rocblas_internal_hemv_symv_kernel_workspace_size). An element
// type is passed as its letter: 's' float, 'd' double, 'c' float complex, 'z' double complex, 'h' half, 'b' bfloat16.
#include <algorithm>
#include <cstdint>
#include <cstdlib>
#include <limits>
#include <string>
#include <type_traits>

#include "internal.hpp"

namespace {

// include/int64_helpers.hpp (production constants).
constexpr int64_t c_i32_max = int64_t(std::numeric_limits<int32_t>::max());
constexpr int64_t c_i64_grid_X_chunk = 1ULL << 28;
constexpr int64_t c_i64_grid_YZ_chunk = int64_t((std::numeric_limits<uint16_t>::max() & ~0xf)); // % 16 == 0

// blas1/rocblas_reduction.hpp, with the output type To as its size `to` (all the formulas take of it).
template <typename API_INT> size_t rocblas_reduction_kernel_block_count(API_INT n, int NB) {
    if (n <= 0)
        n = 1; // avoid sign loss issues
    return size_t(n - 1) / NB + 1;
}

inline size_t rocblas_reduction_kernel_pass_count(int64_t n) {
    if (n <= 0)
        n = 0;
    int64_t passes = (n - 1) / c_i64_grid_X_chunk + 1;
    return size_t(passes);
}

template <typename API_INT>
size_t rocblas_single_pass_reduction_workspace_size(int NB, size_t to, API_INT n, API_INT batch_count = 1) {
    if (n <= 0)
        n = 1; // allow for return value of empty set
    if (batch_count <= 0)
        batch_count = 1;
    API_INT n_chunked = n;
    if constexpr (std::is_same_v<API_INT, int64_t>) {
        // algorithm in launcher required to always chunk, no 32bit pass-through for n < int32 max
        n_chunked = std::min(n_chunked, c_i64_grid_X_chunk);
    }
    auto blocks = rocblas_reduction_kernel_block_count<API_INT>(n_chunked, NB);
    if constexpr (std::is_same_v<API_INT, int64_t>) {
        int64_t batches = std::min(batch_count, c_i64_grid_YZ_chunk);
        return to * (blocks + 1) * batches;
    } else {
        // original API
        return to * (blocks + 1) * batch_count;
    }
}

template <typename API_INT>
size_t rocblas_multi_pass_reduction_workspace_size(int NB, size_t to, API_INT n, API_INT batch_count = 1) {
    if (n <= 0)
        n = 1; // allow for return value of empty set
    if (batch_count <= 0)
        batch_count = 1;
    API_INT n_chunked = n;
    if constexpr (std::is_same_v<API_INT, int64_t>) {
        // algorithm in launcher required to always chunk, no 32bit pass-through for n < int32 max
        n_chunked = std::min(n_chunked, c_i64_grid_X_chunk);
    }
    auto blocks = rocblas_reduction_kernel_block_count<API_INT>(n_chunked, NB);
    if constexpr (std::is_same_v<API_INT, int64_t>) {
        auto passes = rocblas_reduction_kernel_pass_count(n);
        int64_t batches = std::min(batch_count, c_i64_grid_YZ_chunk);
        // each pass is reduced so only addition of passes * batches
        return to * ((blocks + 1) * batches + passes * batches);
    } else {
        // original API
        return to * (blocks + 1) * batch_count;
    }
}

template <typename API_INT>
size_t rocblas_reduction_workspace_non_chunked_size(int NB, size_t to, API_INT n, API_INT batch_count = 1) {
    if (n <= 0)
        n = 1; // allow for return value of empty set
    if (batch_count <= 0)
        batch_count = 1;
    auto blocks = rocblas_reduction_kernel_block_count<API_INT>(n, NB);
    // original API
    return to * (blocks + 1) * batch_count;
}

template <typename API_INT>
size_t rocblas_reduction_workspace_size(int NB, size_t to, API_INT n, API_INT incx, API_INT incy,
                                        API_INT batch_count = 1) {
    if (n <= 0)
        n = 1; // allow for return value of empty set
    if (batch_count <= 0)
        batch_count = 1;
    if constexpr (std::is_same_v<API_INT, int64_t>) {
        // must track _64 kernel decision code
        if (std::abs(incx) <= c_i32_max && std::abs(incy) <= c_i32_max && n <= c_i32_max &&
            batch_count < c_i64_grid_YZ_chunk) {
            // reusing 32- bit API
            return rocblas_reduction_workspace_non_chunked_size<API_INT>(NB, to, n, batch_count);
        } else {
            // algorithm in launcher required to always chunk for these sizes or workspace too small
            return rocblas_multi_pass_reduction_workspace_size<API_INT>(NB, to, n, batch_count);
        }
    } else {
        // original API
        return rocblas_reduction_workspace_non_chunked_size<API_INT>(NB, to, n, batch_count);
    }
}

// blas3/rocblas_level3_threshold.hpp.
constexpr int zsyrk_gfx942_n_higher_threshold = 3000;
constexpr int sdsyrk_gfx942_n_higher_threshold = 4000;
constexpr int csyrk_gfx942_n_higher_threshold = 1600;
constexpr int syrk_k_lower_threshold = 500;
constexpr int sdsyrk_gfx90a_n_higher_threshold = 3000;
constexpr int czsyrk_gfx90a_n_higher_threshold = 2500;

// handle.cpp's getActiveArch() as rocblas_use_only_gemm compares it: 942 for gfx942, 910 for gfx90a.
int active_arch() {
    std::string name = rocblas_internal_get_arch_name();
    if (name.find("gfx942") != std::string::npos)
        return 942;
    if (name.find("gfx90a") != std::string::npos)
        return 910;
    return 0;
}

// blas3/rocblas_syrk_herk.hpp's rocblas_use_only_gemm<T> (its && within || parenthesized as it binds), the arch read
// once per process (rocBLAS reads it per handle, of its device).
bool rocblas_use_only_gemm(char t, rocblas_int n, rocblas_int k) {
    static const int arch = active_arch();
    // Identifying the architecture to have an appropriate optimization
    bool is_gfx942 = arch == 942;
    bool is_gfx90a = arch == 910;

    // Identifying the precision to have an appropriate optimization
    bool is_float = t == 's';
    bool is_double = t == 'd';
    bool is_complex_float = t == 'c';
    bool is_complex_double = t == 'z';

    // Optimized kernel which uses only GEMM
    return k >= syrk_k_lower_threshold &&
           ((is_gfx942 && (((is_float || is_double) && n < sdsyrk_gfx942_n_higher_threshold) ||
                           (is_complex_double && n < zsyrk_gfx942_n_higher_threshold) ||
                           (is_complex_float && n < csyrk_gfx942_n_higher_threshold))) ||
            (is_gfx90a && (((is_float || is_double) && n < sdsyrk_gfx90a_n_higher_threshold) ||
                           ((is_complex_float || is_complex_double) && n < czsyrk_gfx90a_n_higher_threshold))));
}

size_t type_size(char t) {
    switch (t) {
    case 'h':
    case 'b':
        return 2;
    case 's':
        return 4;
    case 'd':
    case 'c':
        return 8;
    case 'z':
        return 16;
    default:
        return 0;
    }
}

} // namespace

extern "C" {

// rocblas_reduction_workspace_size<API_INT, NB, To>(n, incx, incy, batch_count) (asum, nrm2, dot and their _ex
// forms), API_INT int64_t when `api64`, else rocblas_int (the arguments truncated to it, as the 32-bit API's are).
size_t zlocm_rbq_reduction(int api64, int nb, size_t to, int64_t n, int64_t incx, int64_t incy, int64_t batch_count) {
    if (api64)
        return rocblas_reduction_workspace_size<int64_t>(nb, to, n, incx, incy, batch_count);
    return rocblas_reduction_workspace_size<rocblas_int>(nb, to, rocblas_int(n), rocblas_int(incx), rocblas_int(incy),
                                                         rocblas_int(batch_count));
}

// rocblas_single_pass_reduction_workspace_size<API_INT, NB, To>(n, batch_count) (iamax, iamin).
size_t zlocm_rbq_single_pass(int api64, int nb, size_t to, int64_t n, int64_t batch_count) {
    if (api64)
        return rocblas_single_pass_reduction_workspace_size<int64_t>(nb, to, n, batch_count);
    return rocblas_single_pass_reduction_workspace_size<rocblas_int>(nb, to, rocblas_int(n),
                                                                     rocblas_int(batch_count));
}

// ROCBLAS_API(rocblas_internal_gemv_kernel_workspace_size)<To>(transA, m, n, batch_count), `transA` rocBLAS's.
size_t zlocm_rbq_gemv(int api64, char to, int32_t transA, int64_t m, int64_t n, int64_t batch_count) {
    auto op = rocblas_operation(transA);
    if (api64) {
        switch (to) {
        case 's':
            return rocblas_internal_gemv_kernel_workspace_size_64<float>(op, m, n, batch_count);
        case 'd':
            return rocblas_internal_gemv_kernel_workspace_size_64<double>(op, m, n, batch_count);
        case 'c':
            return rocblas_internal_gemv_kernel_workspace_size_64<rocblas_float_complex>(op, m, n, batch_count);
        case 'z':
            return rocblas_internal_gemv_kernel_workspace_size_64<rocblas_double_complex>(op, m, n, batch_count);
        default:
            return 0;
        }
    }
    auto m32 = rocblas_int(m), n32 = rocblas_int(n), b32 = rocblas_int(batch_count);
    switch (to) {
    case 's':
        return rocblas_internal_gemv_kernel_workspace_size<float>(op, m32, n32, b32);
    case 'd':
        return rocblas_internal_gemv_kernel_workspace_size<double>(op, m32, n32, b32);
    case 'c':
        return rocblas_internal_gemv_kernel_workspace_size<rocblas_float_complex>(op, m32, n32, b32);
    case 'z':
        return rocblas_internal_gemv_kernel_workspace_size<rocblas_double_complex>(op, m32, n32, b32);
    default:
        return 0;
    }
}

// rocblas_internal_hemv_symv_kernel_workspace_size<T>(n, batch_count) (its arguments rocblas_int, as the _64
// functions pass theirs).
size_t zlocm_rbq_hemv_symv(char t, int64_t n, int64_t batch_count) {
    auto n32 = rocblas_int(n), b32 = rocblas_int(batch_count);
    switch (t) {
    case 's':
        return rocblas_internal_hemv_symv_kernel_workspace_size<float>(n32, b32);
    case 'd':
        return rocblas_internal_hemv_symv_kernel_workspace_size<double>(n32, b32);
    case 'c':
        return rocblas_internal_hemv_symv_kernel_workspace_size<rocblas_float_complex>(n32, b32);
    case 'z':
        return rocblas_internal_hemv_symv_kernel_workspace_size<rocblas_double_complex>(n32, b32);
    default:
        return 0;
    }
}

// syrk's and herk's query (rocblas_{syrk,herk}*_impl): whether rocblas_use_only_gemm<T>(handle, n, k) holds, and
// then rocblas_internal_syrk_herk_workspace<T>(handle, n, k, batch_count) in `size`.
bool zlocm_rbq_syrk(char t, int64_t n, int64_t k, int64_t batch_count, size_t* size) {
    auto n32 = rocblas_int(n), k32 = rocblas_int(k), b32 = rocblas_int(batch_count);
    if (!rocblas_use_only_gemm(t, n32, k32))
        return false;
    size_t s = 1;
    // Allocating workspace memory when only using gemm
    if (n32 > 0 && b32 > 0)
        s = ((int64_t(n32) * (n32 - 1)) / 2) * type_size(t) * b32;
    *size = s;
    return true;
}

} // extern "C"
