// rocBLAS's C++ view of its types (rocblas-types.h, rocblas-complex-types.h, rocblas_bfloat16.h, utility.hpp of
// rocBLAS 7.2): their names, which the mangled names of its internal templates spell, and their layouts.
#pragma once

#include <cstddef>
#include <cstdint>
#include <memory>
#include <string>
#include <type_traits>

#include "../kernels/rot_calc.h"

#define ROCBLAS_INTERNAL_EXPORT __attribute__((visibility("default")))

typedef int32_t rocblas_int;
typedef int64_t rocblas_stride;
typedef _Float16 rocblas_half;
typedef float rocblas_float;
typedef double rocblas_double;

struct rocblas_bfloat16 {
    uint16_t data;
    explicit operator float() const {
        uint32_t bits = uint32_t(data) << 16;
        float f;
        __builtin_memcpy(&f, &bits, 4);
        return f;
    }
};

typedef rocblas_complex_num<float> rocblas_float_complex;
typedef rocblas_complex_num<double> rocblas_double_complex;

struct _rocblas_handle;
typedef struct _rocblas_handle* rocblas_handle;
struct ihipStream_t;
struct hipDeviceProp_tR0600;
typedef hipDeviceProp_tR0600 hipDeviceProp_t;

typedef enum rocblas_operation_ {
    rocblas_operation_none = 111,
    rocblas_operation_transpose = 112,
    rocblas_operation_conjugate_transpose = 113
} rocblas_operation;
typedef enum rocblas_fill_ { rocblas_fill_upper = 121, rocblas_fill_lower = 122, rocblas_fill_full = 123 } rocblas_fill;
typedef enum rocblas_diagonal_ { rocblas_diagonal_non_unit = 131, rocblas_diagonal_unit = 132 } rocblas_diagonal;
typedef enum rocblas_side_ { rocblas_side_left = 141, rocblas_side_right = 142, rocblas_side_both = 143 } rocblas_side;
typedef enum rocblas_datatype_ {
    rocblas_datatype_f16_r = 150,
    rocblas_datatype_f32_r = 151,
    rocblas_datatype_f64_r = 152,
    rocblas_datatype_f16_c = 153,
    rocblas_datatype_f32_c = 154,
    rocblas_datatype_f64_c = 155,
    rocblas_datatype_i8_r = 160,
    rocblas_datatype_u8_r = 161,
    rocblas_datatype_i32_r = 162,
    rocblas_datatype_u32_r = 163,
    rocblas_datatype_i8_c = 164,
    rocblas_datatype_u8_c = 165,
    rocblas_datatype_i32_c = 166,
    rocblas_datatype_u32_c = 167,
    rocblas_datatype_bf16_r = 168,
    rocblas_datatype_bf16_c = 169,
    rocblas_datatype_f8_r = 170,
    rocblas_datatype_bf8_r = 171,
    rocblas_datatype_invalid = 255,
} rocblas_datatype;
typedef enum rocblas_status_ {
    rocblas_status_success = 0,
    rocblas_status_invalid_handle = 1,
    rocblas_status_not_implemented = 2,
    rocblas_status_invalid_pointer = 3,
    rocblas_status_invalid_size = 4,
    rocblas_status_memory_error = 5,
    rocblas_status_internal_error = 6,
    rocblas_status_perf_degraded = 7,
    rocblas_status_size_query_mismatch = 8,
    rocblas_status_size_increased = 9,
    rocblas_status_size_unchanged = 10,
    rocblas_status_invalid_value = 11,
    rocblas_status_continue = 12,
    rocblas_status_check_numerics_fail = 13,
    rocblas_status_excluded_from_build = 14,
    rocblas_status_arch_mismatch = 15,
} rocblas_status;
typedef enum rocblas_pointer_mode_ { rocblas_pointer_mode_host = 0, rocblas_pointer_mode_device = 1 } rocblas_pointer_mode;
typedef enum rocblas_atomics_mode_ { rocblas_atomics_not_allowed = 0, rocblas_atomics_allowed = 1 } rocblas_atomics_mode;
typedef enum rocblas_geam_ex_operation_ {
    rocblas_geam_ex_operation_min_plus = 0,
    rocblas_geam_ex_operation_plus_min = 1
} rocblas_geam_ex_operation;
typedef enum rocblas_gemm_flags_ {
    rocblas_gemm_flags_none = 0x0,
    rocblas_gemm_flags_use_cu_efficiency = 0x2,
    rocblas_gemm_flags_fp16_alt_impl = 0x4,
    rocblas_gemm_flags_check_solution_index = 0x8,
    rocblas_gemm_flags_fp16_alt_impl_rnz = 0x10,
    rocblas_gemm_flags_stochastic_rounding = 0x20
} rocblas_gemm_flags;
typedef enum rocblas_check_numerics_mode_ {
    rocblas_check_numerics_mode_no_check = 0x0,
    rocblas_check_numerics_mode_info = 0x1,
    rocblas_check_numerics_mode_warn = 0x2,
    rocblas_check_numerics_mode_fail = 0x4,
    rocblas_check_numerics_mode_only_nan_inf = 0x8,
} rocblas_check_numerics_mode;
typedef enum rocblas_math_mode_ { rocblas_default_math = 0x0, rocblas_xf32_xdl_math_op = 0x1 } rocblas_math_mode;
typedef enum rocblas_check_matrix_type_ {
    rocblas_client_general_matrix,
    rocblas_client_hermitian_matrix,
    rocblas_client_symmetric_matrix,
    rocblas_client_triangular_matrix,
} rocblas_check_matrix_type;
// HIP's errors, of hip_runtime_api.h (those rocBLAS converts).
typedef enum hipError_t {
    hipSuccess = 0,
    hipErrorInvalidValue = 1,
    hipErrorMemoryAllocation = 2,
    hipErrorInvalidDevicePointer = 17,
    hipErrorInvalidDevice = 101,
    hipErrorNoDevice = 100,
    hipErrorNoBinaryForGpu = 209,
    hipErrorInvalidResourceHandle = 400,
    hipErrorNotFound = 500,
    hipErrorLaunchOutOfResources = 701,
    hipErrorUnknown = 999,
} hipError_t;

// iamax's and iamin's partial results.
template <typename T> struct rocblas_index_value_t {
    rocblas_int index;
    T value;
};
template <typename T> struct rocblas_index_64_value_t {
    int64_t index;
    T value;
};

// The real type of a type (`real_t`), as rocBLAS spells it.
template <typename T, typename = void> struct rocblas_real_t_impl {
    using type = T;
};
template <typename T> struct rocblas_real_t_impl<rocblas_complex_num<T>, void> {
    using type = T;
};
template <typename T> using real_t = typename rocblas_real_t_impl<T>::type;

// rocBLAS's C functions the ostream's formatting uses (librocblas's own).
extern "C" {
const char* rocblas_status_to_string(rocblas_status status);
void rocblas_abort(void);
rocblas_status rocblas_get_pointer_mode(rocblas_handle handle, rocblas_pointer_mode* mode);
}

inline const char* rocblas_datatype_string(rocblas_datatype type) {
    switch (type) {
    case rocblas_datatype_f16_r: return "f16_r";
    case rocblas_datatype_f32_r: return "f32_r";
    case rocblas_datatype_f64_r: return "f64_r";
    case rocblas_datatype_f16_c: return "f16_c";
    case rocblas_datatype_f32_c: return "f32_c";
    case rocblas_datatype_f64_c: return "f64_c";
    case rocblas_datatype_i8_r: return "i8_r";
    case rocblas_datatype_u8_r: return "u8_r";
    case rocblas_datatype_i32_r: return "i32_r";
    case rocblas_datatype_u32_r: return "u32_r";
    case rocblas_datatype_i8_c: return "i8_c";
    case rocblas_datatype_u8_c: return "u8_c";
    case rocblas_datatype_i32_c: return "i32_c";
    case rocblas_datatype_u32_c: return "u32_c";
    case rocblas_datatype_bf16_r: return "bf16_r";
    case rocblas_datatype_bf16_c: return "bf16_c";
    case rocblas_datatype_f8_r: return "f8_r";
    case rocblas_datatype_bf8_r: return "bf8_r";
    default: return "invalid";
    }
}
inline char rocblas_transpose_letter(rocblas_operation trans) {
    switch (trans) {
    case rocblas_operation_none: return 'N';
    case rocblas_operation_transpose: return 'T';
    case rocblas_operation_conjugate_transpose: return 'C';
    }
    return ' ';
}
inline char rocblas_fill_letter(rocblas_fill fill) {
    switch (fill) {
    case rocblas_fill_upper: return 'U';
    case rocblas_fill_lower: return 'L';
    case rocblas_fill_full: return 'F';
    }
    return ' ';
}
inline char rocblas_diag_letter(rocblas_diagonal diag) {
    switch (diag) {
    case rocblas_diagonal_non_unit: return 'N';
    case rocblas_diagonal_unit: return 'U';
    }
    return ' ';
}
inline char rocblas_side_letter(rocblas_side side) {
    switch (side) {
    case rocblas_side_left: return 'L';
    case rocblas_side_right: return 'R';
    case rocblas_side_both: return 'B';
    }
    return ' ';
}
inline const char* rocblas_atomics_mode_to_string(rocblas_atomics_mode mode) {
    return mode != rocblas_atomics_not_allowed ? "atomics_allowed" : "atomics_not_allowed";
}
inline const char* rocblas_gemm_flags_to_string(rocblas_gemm_flags type) {
    switch (type) {
    case rocblas_gemm_flags_none: return "none";
    case rocblas_gemm_flags_use_cu_efficiency: return "use_cu_efficiency";
    case rocblas_gemm_flags_fp16_alt_impl: return "fp16_alt_impl";
    case rocblas_gemm_flags_fp16_alt_impl_rnz: return "fp16_alt_impl_round";
    case rocblas_gemm_flags_check_solution_index: return "check_solution_index";
    case rocblas_gemm_flags_stochastic_rounding: return "stochastic_rounding";
    }
    return "invalid";
}

// std::real and std::imag of the complex type, as rocBLAS injects them.
namespace std {
template <typename T> constexpr T real(const rocblas_complex_num<T>& z) { return z.x; }
template <typename T> constexpr T imag(const rocblas_complex_num<T>& z) { return z.y; }
}  // namespace std

// std::ostream output of the complex type (as rocblas-complex-types.h's).
#include <ostream>
template <typename T> std::ostream& operator<<(std::ostream& out, const rocblas_complex_num<T>& z) {
    return out << '(' << z.x << ',' << z.y << ')';
}
