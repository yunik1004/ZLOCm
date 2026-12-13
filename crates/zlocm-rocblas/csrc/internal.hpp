// The declarations of rocBLAS's internal C++ templates (rocblas_internal_*), as rocBLAS 7.2's headers spell them
// (rocblas-exported-proto.hpp and the library's own headers: their parameter types make their mangled names), and
// its other internal C++ functions. internal.cpp defines them.
#pragma once

#include <atomic>

#include "rocblas_types.hpp"

template <typename T> rocblas_status rocblas_internal_axpy_batched_template(rocblas_handle handle, rocblas_int n, const T* alpha, rocblas_stride stride_alpha, const T* const* x, rocblas_stride offset_x, rocblas_int incx, rocblas_stride stride_x, T* const* y, rocblas_stride offset_y, rocblas_int incy, rocblas_stride stride_y, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_axpy_batched_template_64(rocblas_handle handle, int64_t n, const T* alpha, rocblas_stride stride_alpha, const T* const* x, rocblas_stride offset_x, int64_t incx, rocblas_stride stride_x, T* const* y, rocblas_stride offset_y, int64_t incy, rocblas_stride stride_y, int64_t batch_count);

template <typename API_INT, int NB, typename Tex, typename Ta, typename Tx, typename Ty> rocblas_status rocblas_internal_axpy_launcher(rocblas_handle handle, API_INT n, Ta alpha, rocblas_stride stride_alpha, Tx x, rocblas_stride offset_x, API_INT incx, rocblas_stride stride_x, Ty y, rocblas_stride offset_y, API_INT incy, rocblas_stride stride_y, API_INT batch_count);

template <typename API_INT, rocblas_int NB, typename Tex, typename Ta, typename Tx, typename Ty> rocblas_status rocblas_internal_axpy_launcher_64(rocblas_handle handle, API_INT n, Ta alpha, rocblas_stride stride_alpha, Tx x, rocblas_stride offset_x, API_INT incx, rocblas_stride stride_x, Ty y, rocblas_stride offset_y, API_INT incy, rocblas_stride stride_y, API_INT batch_count);

template <typename T> rocblas_status rocblas_internal_axpy_template(rocblas_handle handle, rocblas_int n, const T* alpha, rocblas_stride stride_alpha, const T* x, rocblas_stride offset_x, rocblas_int incx, rocblas_stride stride_x, T* y, rocblas_stride offset_y, rocblas_int incy, rocblas_stride stride_y, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_axpy_template_64(rocblas_handle handle, int64_t n, const T* alpha, rocblas_stride stride_alpha, const T* x, rocblas_stride offset_x, int64_t incx, rocblas_stride stride_x, T* y, rocblas_stride offset_y, int64_t incy, rocblas_stride stride_y, int64_t batch_count);

template <typename T> rocblas_status rocblas_internal_check_numerics_matrix_template(const char* function_name, rocblas_handle handle, rocblas_operation trans_a, rocblas_fill uplo, rocblas_check_matrix_type matrix_type, int64_t m, int64_t n, T A, rocblas_stride offset_a, int64_t lda, rocblas_stride stride_a, int64_t batch_count, const int check_numerics, bool is_input);

template <typename T> rocblas_status rocblas_internal_check_numerics_vector_template(const char* function_name, rocblas_handle handle, int64_t n, T x, rocblas_stride offset_x, int64_t inc_x, rocblas_stride stride_x, int64_t batch_count, const int check_numerics, bool is_input);

template <typename API_INT, int NB, typename T, typename U> rocblas_status rocblas_internal_copy_launcher(rocblas_handle handle, API_INT n, T x, rocblas_stride offsetx, API_INT incx, rocblas_stride stridex, U y, rocblas_stride offsety, API_INT incy, rocblas_stride stridey, API_INT batch_count);

template <typename API_INT, rocblas_int NB, typename T, typename U> rocblas_status rocblas_internal_copy_launcher_64(rocblas_handle handle, API_INT n_64, T x, rocblas_stride offsetx, API_INT incx_64, rocblas_stride stridex, U y, rocblas_stride offsety, API_INT incy_64, rocblas_stride stridey, API_INT batch_count_64);

template <typename API_INT, typename T, typename U> rocblas_status rocblas_internal_copy_template(rocblas_handle handle, API_INT n, T x, rocblas_stride offsetx, API_INT incx, rocblas_stride stridex, U y, rocblas_stride offsety, API_INT incy, rocblas_stride stridey, API_INT batch_count);

template <typename T, typename Tex> rocblas_status rocblas_internal_dot_batched_template(rocblas_handle handle, rocblas_int n, const T* const* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* const* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, rocblas_int batch_count, T* results, Tex* workspace);

template <typename T, typename Tex> rocblas_status rocblas_internal_dot_batched_template_64(rocblas_handle handle, int64_t n, const T* const* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, const T* const* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, int64_t batch_count, T* results, Tex* workspace);

template <typename T, typename Tex> rocblas_status rocblas_internal_dotc_batched_template(rocblas_handle handle, rocblas_int n, const T* const* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* const* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, rocblas_int batch_count, T* results, Tex* workspace);

template <typename T, typename Tex> rocblas_status rocblas_internal_dotc_batched_template_64(rocblas_handle handle, int64_t n, const T* const* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, const T* const* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, int64_t batch_count, T* results, Tex* workspace);

template <typename T, typename Tex> rocblas_status rocblas_internal_dotc_template(rocblas_handle handle, rocblas_int n, const T* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, rocblas_int batch_count, T* results, Tex* workspace);

template <typename T, typename Tex> rocblas_status rocblas_internal_dotc_template_64(rocblas_handle handle, int64_t n, const T* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, const T* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, int64_t batch_count, T* results, Tex* workspace);

template <typename API_INT, int NB, bool CONJ, typename T, typename U, typename V> rocblas_status rocblas_internal_dot_launcher(rocblas_handle handle, API_INT n, const U x, rocblas_stride offsetx, API_INT incx, rocblas_stride stridex, const U y, rocblas_stride offsety, API_INT incy, rocblas_stride stridey, API_INT batch_count, T* results, V* workspace);

template <typename API_INT, int NB, bool CONJ, typename T, typename U, typename V> rocblas_status rocblas_internal_dot_launcher_64(rocblas_handle handle, int64_t n_64, const U x, rocblas_stride offsetx, int64_t incx_64, rocblas_stride stridex, const U y, rocblas_stride offsety, int64_t incy_64, rocblas_stride stridey, int64_t batch_count_64, T* results, V* workspace);

template <typename T, typename Tex> rocblas_status rocblas_internal_dot_template(rocblas_handle handle, rocblas_int n, const T* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, rocblas_int batch_count, T* results, Tex* workspace);

template <typename T, typename Tex> rocblas_status rocblas_internal_dot_template_64(rocblas_handle handle, int64_t n, const T* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, const T* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, int64_t batch_count, T* results, Tex* workspace);

template <typename T, typename TConstPtr, typename TPtr> rocblas_status rocblas_internal_geam_ex_template(rocblas_handle handle, rocblas_operation trans_A, rocblas_operation trans_B, rocblas_int m, rocblas_int n, rocblas_int k, const T* alpha, TConstPtr A, rocblas_stride offset_A, rocblas_int lda, rocblas_stride stride_A, TConstPtr B, rocblas_stride offset_B, rocblas_int ldb, rocblas_stride stride_B, const T* beta, TConstPtr C, rocblas_stride offset_C, rocblas_int ldc, rocblas_stride stride_C, TPtr D, rocblas_stride offset_D, rocblas_int ldd, rocblas_stride stride_D, rocblas_int batch_count, rocblas_geam_ex_operation geam_ex_op);

template <typename T> rocblas_status rocblas_internal_gemm_batched_template(rocblas_handle handle, rocblas_operation trans_a, rocblas_operation trans_b, rocblas_int m, rocblas_int n, rocblas_int k, const T* alpha, const T* const* A, rocblas_stride offset_a, rocblas_int lda, rocblas_stride stride_a, const T* const* B, rocblas_stride offset_b, rocblas_int ldb, rocblas_stride stride_b, const T* beta, T* const* C, rocblas_stride offset_c, rocblas_int ldc, rocblas_stride stride_c, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_gemm_batched_template_64(rocblas_handle handle, rocblas_operation trans_a, rocblas_operation trans_b, int64_t m, int64_t n, int64_t k, const T* alpha, const T* const* A, rocblas_stride offset_a, int64_t lda, rocblas_stride stride_a, const T* const* B, rocblas_stride offset_b, int64_t ldb, rocblas_stride stride_b, const T* beta, T* const* C, rocblas_stride offset_c, int64_t ldc, rocblas_stride stride_c, int64_t batch_count);

template <typename T> rocblas_status rocblas_internal_gemm_template(rocblas_handle handle, rocblas_operation trans_a, rocblas_operation trans_b, rocblas_int m, rocblas_int n, rocblas_int k, const T* alpha, const T* A, rocblas_stride offset_a, rocblas_int lda, rocblas_stride stride_a, const T* B, rocblas_stride offset_b, rocblas_int ldb, rocblas_stride stride_b, const T* beta, T* C, rocblas_stride offset_c, rocblas_int ldc, rocblas_stride stride_c, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_gemm_template_64(rocblas_handle handle, rocblas_operation trans_a, rocblas_operation trans_b, int64_t m, int64_t n, int64_t k, const T* alpha, const T* A, rocblas_stride offset_a, int64_t lda, rocblas_stride stride_a, const T* B, rocblas_stride offset_b, int64_t ldb, rocblas_stride stride_b, const T* beta, T* C, rocblas_stride offset_c, int64_t ldc, rocblas_stride stride_c, int64_t batch_count);

template <typename T> rocblas_status rocblas_internal_gemv_batched_template(rocblas_handle handle, rocblas_operation transA, rocblas_int m, rocblas_int n, const T* alpha, rocblas_stride stride_alpha, const T* const* A, rocblas_stride offseta, rocblas_int lda, rocblas_stride strideA, const T* const* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* beta, rocblas_stride stride_beta, T* const* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, rocblas_int batch_count, T* workspace);

template <typename T> rocblas_status rocblas_internal_gemv_batched_template_64(rocblas_handle handle, rocblas_operation transA, int64_t m, int64_t n, const T* alpha, rocblas_stride stride_alpha, const T* const* A, rocblas_stride offseta, int64_t lda, rocblas_stride strideA, const T* const* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, const T* beta, rocblas_stride stride_beta, T* const* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, int64_t batch_count, T* workspace);

template <typename To> size_t rocblas_internal_gemv_kernel_workspace_size( rocblas_operation transA, rocblas_int m, rocblas_int n, rocblas_int batch_count);

template <typename To> size_t rocblas_internal_gemv_kernel_workspace_size_64( rocblas_operation transA, int64_t m_64, int64_t n_64, int64_t batch_count_64);

template <typename Ti, typename Tex, typename To> rocblas_status rocblas_internal_gemv_launcher(rocblas_handle handle, rocblas_operation transA, rocblas_int m, rocblas_int n, const Tex* alpha, rocblas_stride stride_alpha, const Ti* A, rocblas_stride offseta, int64_t lda, rocblas_stride strideA, const Ti* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, const Tex* beta, rocblas_stride stride_beta, To* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, rocblas_int batch_count, Tex* workspace);

template <typename T> rocblas_status rocblas_internal_gemv_template(rocblas_handle handle, rocblas_operation transA, rocblas_int m, rocblas_int n, const T* alpha, rocblas_stride stride_alpha, const T* A, rocblas_stride offseta, rocblas_int lda, rocblas_stride strideA, const T* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* beta, rocblas_stride stride_beta, T* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, rocblas_int batch_count, T* workspace);

template <typename T> rocblas_status rocblas_internal_gemv_template_64(rocblas_handle handle, rocblas_operation transA, int64_t m, int64_t n, const T* alpha, rocblas_stride stride_alpha, const T* A, rocblas_stride offseta, int64_t lda, rocblas_stride strideA, const T* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, const T* beta, rocblas_stride stride_beta, T* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, int64_t batch_count, T* workspace);

template <typename T> rocblas_status rocblas_internal_ger_batched_template(rocblas_handle handle, rocblas_int m, rocblas_int n, const T* alpha, rocblas_stride stride_alpha, const T* const* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* const* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, T* const* A, rocblas_stride offsetA, rocblas_int lda, rocblas_stride strideA, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_ger_batched_template_64(rocblas_handle handle, int64_t m, int64_t n, const T* alpha, rocblas_stride stride_alpha, const T* const* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, const T* const* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, T* const* A, rocblas_stride offsetA, int64_t lda, rocblas_stride strideA, int64_t batch_count);

template <typename T> rocblas_status rocblas_internal_gerc_batched_template(rocblas_handle handle, rocblas_int m, rocblas_int n, const T* alpha, rocblas_stride stride_alpha, const T* const* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* const* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, T* const* A, rocblas_stride offsetA, rocblas_int lda, rocblas_stride strideA, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_gerc_batched_template_64(rocblas_handle handle, int64_t m, int64_t n, const T* alpha, rocblas_stride stride_alpha, const T* const* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, const T* const* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, T* const* A, rocblas_stride offsetA, int64_t lda, rocblas_stride strideA, int64_t batch_count);

template <typename T> rocblas_status rocblas_internal_gerc_template(rocblas_handle handle, rocblas_int m, rocblas_int n, const T* alpha, rocblas_stride stride_alpha, const T* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, T* A, rocblas_stride offsetA, rocblas_int lda, rocblas_stride strideA, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_gerc_template_64(rocblas_handle handle, int64_t m, int64_t n, const T* alpha, rocblas_stride stride_alpha, const T* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, const T* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, T* A, rocblas_stride offsetA, int64_t lda, rocblas_stride strideA, int64_t batch_count);

template <typename T> rocblas_status rocblas_internal_ger_template(rocblas_handle handle, rocblas_int m, rocblas_int n, const T* alpha, rocblas_stride stride_alpha, const T* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, T* A, rocblas_stride offsetA, rocblas_int lda, rocblas_stride strideA, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_ger_template_64(rocblas_handle handle, int64_t m, int64_t n, const T* alpha, rocblas_stride stride_alpha, const T* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, const T* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, T* A, rocblas_stride offsetA, int64_t lda, rocblas_stride strideA, int64_t batch_count);

template <typename T> rocblas_status rocblas_internal_hemm_batched_template(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, rocblas_int m, rocblas_int n, const T* alpha, const T* const* A, rocblas_stride offsetA, rocblas_int lda, rocblas_stride strideA, const T* const* B, rocblas_stride offsetB, rocblas_int ldb, rocblas_stride strideB, const T* beta, T* const* C, rocblas_stride offsetC, rocblas_int ldc, rocblas_stride strideC, rocblas_int batch_count);

template <typename T_> rocblas_status rocblas_internal_hemm_batched_template_64(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, int64_t m_64, int64_t n_64, const T_* alpha, const T_* const* A, rocblas_stride offsetA, int64_t lda_64, rocblas_stride strideA, const T_* const* B, rocblas_stride offsetB, int64_t ldb_64, rocblas_stride strideB, const T_* beta, T_* const* C, rocblas_stride offsetC, int64_t ldc_64, rocblas_stride strideC, int64_t batch_count_64);

template <typename T> rocblas_status rocblas_internal_hemm_template(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, rocblas_int m, rocblas_int n, const T* alpha, const T* A, rocblas_stride offsetA, rocblas_int lda, rocblas_stride strideA, const T* B, rocblas_stride offsetB, rocblas_int ldb, rocblas_stride strideB, const T* beta, T* C, rocblas_stride offsetC, rocblas_int ldc, rocblas_stride strideC, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_hemm_template_64(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, int64_t m_64, int64_t n_64, const T* alpha, const T* A, rocblas_stride offsetA, int64_t lda_64, rocblas_stride strideA, const T* B, rocblas_stride offsetB, int64_t ldb_64, rocblas_stride strideB, const T* beta, T* C, rocblas_stride offsetC, int64_t ldc_64, rocblas_stride strideC, int64_t batch_count_64);

template <typename T> rocblas_status rocblas_internal_hemv_batched_template(rocblas_handle handle, rocblas_fill uplo, rocblas_int n, const T* alpha, rocblas_stride stride_alpha, const T* const* A, rocblas_stride offseta, rocblas_int lda, rocblas_stride strideA, const T* const* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* beta, rocblas_stride stride_beta, T* const* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, rocblas_int batch_count, T* workspace);

template <typename To> size_t rocblas_internal_hemv_symv_kernel_workspace_size(rocblas_int n, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_hemv_template(rocblas_handle handle, rocblas_fill uplo, rocblas_int n, const T* alpha, rocblas_stride stride_alpha, const T* A, rocblas_stride offseta, rocblas_int lda, rocblas_stride strideA, const T* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* beta, rocblas_stride stride_beta, T* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, rocblas_int batch_count, T* workspace);

template <typename T> rocblas_status rocblas_internal_her2_batched_template(rocblas_handle handle, rocblas_fill uplo, rocblas_int n, const T* alpha, const T* const* x, rocblas_stride offset_x, rocblas_int incx, rocblas_stride stride_x, const T* const* y, rocblas_stride offset_y, rocblas_int incy, rocblas_stride stride_y, T* const* A, rocblas_int lda, rocblas_stride offset_A, rocblas_stride stride_A, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_her2_batched_template_64(rocblas_handle handle, rocblas_fill uplo, int64_t n, const T* alpha, const T* const* x, rocblas_stride offset_x, int64_t incx, rocblas_stride stride_x, const T* const* y, rocblas_stride offset_y, int64_t incy, rocblas_stride stride_y, T* const* A, int64_t lda, rocblas_stride offset_A, rocblas_stride stride_A, int64_t batch_count);

template <typename T> rocblas_status rocblas_internal_her2k_batched_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, rocblas_int n, rocblas_int k, const T* alpha, const T* const* dA_in, rocblas_stride offset_a, rocblas_int lda, rocblas_stride stride_a, const T* const* dB_in, rocblas_stride offset_b, rocblas_int ldb, rocblas_stride stride_b, const real_t<T>* beta, T* const* dC_in, rocblas_stride offset_c, rocblas_int ldc, rocblas_stride stride_c, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_her2k_batched_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, int64_t n_64, int64_t k_64, const T* alpha, const T* const* A, rocblas_stride offset_A, int64_t lda_64, rocblas_stride stride_A, const T* const* B, rocblas_stride offset_b, int64_t ldb_64, rocblas_stride stride_B, const real_t<T>* beta, T* const* C, rocblas_stride offset_c, int64_t ldc_64, rocblas_stride stride_C, int64_t batch_count_64);

template <typename T> rocblas_status rocblas_internal_her2k_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, rocblas_int n, rocblas_int k, const T* alpha, const T* dA_in, rocblas_stride offset_a, rocblas_int lda, rocblas_stride stride_a, const T* dB_in, rocblas_stride offset_b, rocblas_int ldb, rocblas_stride stride_b, const real_t<T>* beta, T* dC_in, rocblas_stride offset_c, rocblas_int ldc, rocblas_stride stride_c, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_her2k_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, int64_t n_64, int64_t k_64, const T* alpha, const T* A, rocblas_stride offset_A, int64_t lda_64, rocblas_stride stride_A, const T* B, rocblas_stride offset_b, int64_t ldb_64, rocblas_stride stride_B, const real_t<T>* beta, T* C, rocblas_stride offset_c, int64_t ldc_64, rocblas_stride stride_C, int64_t batch_count_64);

template <typename T> rocblas_status rocblas_internal_her2_template(rocblas_handle handle, rocblas_fill uplo, rocblas_int n, const T* alpha, const T* x, rocblas_stride offset_x, rocblas_int incx, rocblas_stride stride_x, const T* y, rocblas_stride offset_y, rocblas_int incy, rocblas_stride stride_y, T* A, rocblas_int lda, rocblas_stride offset_A, rocblas_stride stride_A, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_her2_template_64(rocblas_handle handle, rocblas_fill uplo, int64_t n, const T* alpha, const T* x, rocblas_stride offset_x, int64_t incx, rocblas_stride stride_x, const T* y, rocblas_stride offset_y, int64_t incy, rocblas_stride stride_y, T* A, int64_t lda, rocblas_stride offset_A, rocblas_stride stride_A, int64_t batch_count);

template <typename T> rocblas_status rocblas_internal_herk_batched_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transA, rocblas_int n, rocblas_int k, const real_t<T>* alpha, const T* const* A, rocblas_stride offsetA, rocblas_int lda, rocblas_stride strideA, const real_t<T>* beta, T* const* C, rocblas_stride offsetC, rocblas_int ldc, rocblas_stride strideC, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_herk_batched_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transA, int64_t n_64, int64_t k_64, const real_t<T>* alpha, const T* const* A, rocblas_stride offsetA, int64_t lda_64, rocblas_stride strideA, const real_t<T>* beta, T* const* C, rocblas_stride offsetC, int64_t ldc_64, rocblas_stride strideC, int64_t batch_count_64);

template <typename T> rocblas_status rocblas_internal_herk_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transA, rocblas_int n, rocblas_int k, const real_t<T>* alpha, const T* A, rocblas_stride offsetA, rocblas_int lda, rocblas_stride strideA, const real_t<T>* beta, T* C, rocblas_stride offsetC, rocblas_int ldc, rocblas_stride strideC, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_herk_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transA, int64_t n_64, int64_t k_64, const real_t<T>* alpha, const T* A, rocblas_stride offsetA, int64_t lda_64, rocblas_stride strideA, const real_t<T>* beta, T* C, rocblas_stride offsetC, int64_t ldc_64, rocblas_stride strideC, int64_t batch_count_64);

template <typename T> rocblas_status rocblas_internal_herkx_batched_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, rocblas_int n, rocblas_int k, const T* alpha, const T* const* A, rocblas_stride offset_a, rocblas_int lda, rocblas_stride stride_a, const T* const* B, rocblas_stride offset_b, rocblas_int ldb, rocblas_stride stride_b, const real_t<T>* beta, T* const* C, rocblas_stride offset_c, rocblas_int ldc, rocblas_stride stride_c, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_herkx_batched_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, int64_t n_64, int64_t k_64, const T* alpha, const T* const* A, rocblas_stride offset_A, int64_t lda_64, rocblas_stride stride_A, const T* const* B, rocblas_stride offset_B, int64_t ldb_64, rocblas_stride stride_B, const real_t<T>* beta, T* const* C, rocblas_stride offset_C, int64_t ldc_64, rocblas_stride stride_C, int64_t batch_count_64);

template <typename T> rocblas_status rocblas_internal_herkx_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, rocblas_int n, rocblas_int k, const T* alpha, const T* A, rocblas_stride offset_a, rocblas_int lda, rocblas_stride stride_a, const T* B, rocblas_stride offset_b, rocblas_int ldb, rocblas_stride stride_b, const real_t<T>* beta, T* C, rocblas_stride offset_c, rocblas_int ldc, rocblas_stride stride_c, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_herkx_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, int64_t n_64, int64_t k_64, const T* alpha, const T* A, rocblas_stride offset_A, int64_t lda_64, rocblas_stride stride_A, const T* B, rocblas_stride offset_B, int64_t ldb_64, rocblas_stride stride_B, const real_t<T>* beta, T* C, rocblas_stride offset_C, int64_t ldc_64, rocblas_stride stride_C, int64_t batch_count_64);

template <typename T, typename S> rocblas_status rocblas_internal_iamax_batched_template(rocblas_handle handle, rocblas_int n, const T* const* x, rocblas_stride shiftx, rocblas_int incx, rocblas_stride stridex, rocblas_int batch_count, rocblas_int* result, rocblas_index_value_t<S>* workspace);

template <typename T, typename S> rocblas_status rocblas_internal_iamax_batched_template_64(rocblas_handle handle, int64_t n, const T* const* x, rocblas_stride shiftx, int64_t incx, rocblas_stride stridex, int64_t batch_count, int64_t* result, rocblas_index_64_value_t<S>* workspace);

template <typename T, typename S> rocblas_status rocblas_internal_iamax_template(rocblas_handle handle, rocblas_int n, const T* x, rocblas_stride shiftx, rocblas_int incx, rocblas_stride stridex, rocblas_int batch_count, rocblas_int* result, rocblas_index_value_t<S>* workspace);

template <typename T, typename S> rocblas_status rocblas_internal_iamax_template_64(rocblas_handle handle, int64_t n, const T* x, rocblas_stride shiftx, int64_t incx, rocblas_stride stridex, int64_t batch_count, int64_t* result, rocblas_index_64_value_t<S>* workspace);

template <typename T, typename S> rocblas_status rocblas_internal_iamin_batched_template(rocblas_handle handle, rocblas_int n, const T* const* x, rocblas_stride shiftx, rocblas_int incx, rocblas_stride stridex, rocblas_int batch_count, rocblas_int* result, rocblas_index_value_t<S>* workspace);

template <typename T, typename S> rocblas_status rocblas_internal_iamin_batched_template_64(rocblas_handle handle, int64_t n, const T* const* x, rocblas_stride shiftx, int64_t incx, rocblas_stride stridex, int64_t batch_count, int64_t* result, rocblas_index_64_value_t<S>* workspace);

template <typename T, typename S> rocblas_status rocblas_internal_iamin_template(rocblas_handle handle, rocblas_int n, const T* x, rocblas_stride shiftx, rocblas_int incx, rocblas_stride stridex, rocblas_int batch_count, rocblas_int* result, rocblas_index_value_t<S>* workspace);

template <typename T, typename S> rocblas_status rocblas_internal_iamin_template_64(rocblas_handle handle, int64_t n, const T* x, rocblas_stride shiftx, int64_t incx, rocblas_stride stridex, int64_t batch_count, int64_t* result, rocblas_index_64_value_t<S>* workspace);

template <typename API_INT, typename T, typename U> rocblas_status rocblas_internal_rotg_launcher(rocblas_handle handle, T a_in, rocblas_stride offset_a, rocblas_stride stride_a, T b_in, rocblas_stride offset_b, rocblas_stride stride_b, U c_in, rocblas_stride offset_c, rocblas_stride stride_c, T s_in, rocblas_stride offset_s, rocblas_stride stride_s, API_INT batch_count);

template <typename API_INT, typename T, typename U> rocblas_status rocblas_internal_rotg_launcher_64(rocblas_handle handle, T a_in, rocblas_stride offset_a, rocblas_stride stride_a, T b_in, rocblas_stride offset_b, rocblas_stride stride_b, U c_in, rocblas_stride offset_c, rocblas_stride stride_c, T s_in, rocblas_stride offset_s, rocblas_stride stride_s, API_INT batch_count_64);

template <typename API_INT, rocblas_int NB, typename Tex, typename Tx, typename Ty, typename Tc, typename Ts> rocblas_status rocblas_internal_rot_launcher(rocblas_handle handle, API_INT n, Tx x, rocblas_stride offset_x, int64_t incx, rocblas_stride stride_x, Ty y, rocblas_stride offset_y, int64_t incy, rocblas_stride stride_y, Tc* c, rocblas_stride c_stride, Ts* s, rocblas_stride s_stride, API_INT batch_count);

template <typename API_INT, rocblas_int NB, typename Tex, typename Tx, typename Ty, typename Tc, typename Ts> rocblas_status rocblas_internal_rot_launcher_64(rocblas_handle handle, API_INT n_64, Tx x, rocblas_stride offset_x, int64_t incx_64, rocblas_stride stride_x, Ty y, rocblas_stride offset_y, int64_t incy_64, rocblas_stride stride_y, Tc* c, rocblas_stride c_stride, Ts* s, rocblas_stride s_stride, API_INT batch_count_64);

template <typename API_INT, typename T, typename U> rocblas_status rocblas_internal_rotmg_launcher_64(rocblas_handle handle, T d1_in, rocblas_stride offset_d1, rocblas_stride stride_d1, T d2_in, rocblas_stride offset_d2, rocblas_stride stride_d2, T x1_in, rocblas_stride offset_x1, rocblas_stride stride_x1, U y1_in, rocblas_stride offset_y1, rocblas_stride stride_y1, T param, rocblas_stride offset_param, rocblas_stride stride_param, API_INT batch_count_64);

template <typename API_INT, rocblas_int NB, bool BATCHED_OR_STRIDED, typename T, typename U> rocblas_status rocblas_internal_rotm_launcher(rocblas_handle handle, API_INT n, T x, rocblas_stride offset_x, int64_t incx, rocblas_stride stride_x, T y, rocblas_stride offset_y, int64_t incy, rocblas_stride stride_y, U param, rocblas_stride offset_param, rocblas_stride stride_param, API_INT batch_count);

template <typename T, typename Ta> rocblas_status rocblas_internal_scal_batched_template(rocblas_handle handle, rocblas_int n, const Ta* alpha, rocblas_stride stride_alpha, T* const* x, rocblas_stride offset_x, rocblas_int incx, rocblas_stride stride_x, rocblas_int batch_count);

template <typename T, typename Ta> rocblas_status rocblas_internal_scal_batched_template_64(rocblas_handle handle, int64_t n, const Ta* alpha, rocblas_stride stride_alpha, T* const* x, rocblas_stride offset_x, int64_t incx, rocblas_stride stride_x, int64_t batch_count);

template <typename API_INT, int NB, typename T, typename Tex, typename Ta, typename Tx> rocblas_status rocblas_internal_scal_launcher(rocblas_handle handle, API_INT n, const Ta* alpha, rocblas_stride stride_alpha, Tx x, rocblas_stride offset_x, API_INT incx, rocblas_stride stride_x, API_INT batch_count);

template <typename API_INT, int NB, typename T, typename Tex, typename Ta, typename Tx> rocblas_status rocblas_internal_scal_launcher_64(rocblas_handle handle, API_INT n_64, const Ta* alpha, rocblas_stride stride_alpha, Tx x, rocblas_stride offset_x, API_INT incx_64, rocblas_stride stride_x, API_INT batch_count_64);

template <typename T, typename Ta> rocblas_status rocblas_internal_scal_template(rocblas_handle handle, rocblas_int n, const Ta* alpha, rocblas_stride stride_alpha, T* x, rocblas_stride offset_x, rocblas_int incx, rocblas_stride stride_x, rocblas_int batch_count);

template <typename T, typename Ta> rocblas_status rocblas_internal_scal_template_64(rocblas_handle handle, int64_t n, const Ta* alpha, rocblas_stride stride_alpha, T* x, rocblas_stride offset_x, int64_t incx, rocblas_stride stride_x, int64_t batch_count);

template <typename API_INT, int NB, typename T> rocblas_status rocblas_internal_swap_launcher_64(rocblas_handle handle, API_INT n_64, T x, rocblas_stride offsetx, API_INT incx_64, rocblas_stride stridex, T y, rocblas_stride offsety, API_INT incy_64, rocblas_stride stridey, API_INT batch_count_64);

template <typename T> rocblas_status rocblas_internal_symm_batched_template(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, rocblas_int m, rocblas_int n, const T* alpha, const T* const* A, rocblas_stride offsetA, rocblas_int lda, rocblas_stride strideA, const T* const* B, rocblas_stride offsetB, rocblas_int ldb, rocblas_stride strideB, const T* beta, T* const* C, rocblas_stride offsetC, rocblas_int ldc, rocblas_stride strideC, rocblas_int batch_count);

template <typename T_> rocblas_status rocblas_internal_symm_batched_template_64(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, int64_t m_64, int64_t n_64, const T_* alpha, const T_* const* A, rocblas_stride offsetA, int64_t lda_64, rocblas_stride strideA, const T_* const* B, rocblas_stride offsetB, int64_t ldb_64, rocblas_stride strideB, const T_* beta, T_* const* C, rocblas_stride offsetC, int64_t ldc_64, rocblas_stride strideC, int64_t batch_count_64);

template <typename T> rocblas_status rocblas_internal_symm_template(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, rocblas_int m, rocblas_int n, const T* alpha, const T* A, rocblas_stride offsetA, rocblas_int lda, rocblas_stride strideA, const T* B, rocblas_stride offsetB, rocblas_int ldb, rocblas_stride strideB, const T* beta, T* C, rocblas_stride offsetC, rocblas_int ldc, rocblas_stride strideC, rocblas_int batch_count);

template <typename T_> rocblas_status rocblas_internal_symm_template_64(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, int64_t m_64, int64_t n_64, const T_* alpha, const T_* A, rocblas_stride offsetA, int64_t lda_64, rocblas_stride strideA, const T_* B, rocblas_stride offsetB, int64_t ldb_64, rocblas_stride strideB, const T_* beta, T_* C, rocblas_stride offsetC, int64_t ldc_64, rocblas_stride strideC, int64_t batch_count_64);

template <typename T> rocblas_status rocblas_internal_symv_batched_template(rocblas_handle handle, rocblas_fill uplo, rocblas_int n, const T* alpha, rocblas_stride stride_alpha, const T* const* A, rocblas_stride offseta, rocblas_int lda, rocblas_stride strideA, const T* const* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* beta, rocblas_stride stride_beta, T* const* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, rocblas_int batch_count, T* workspace);

template <typename T> rocblas_status rocblas_internal_symv_template(rocblas_handle handle, rocblas_fill uplo, rocblas_int n, const T* alpha, rocblas_stride stride_alpha, const T* A, rocblas_stride offseta, rocblas_int lda, rocblas_stride strideA, const T* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* beta, rocblas_stride stride_beta, T* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, rocblas_int batch_count, T* workspace);

template <typename T> rocblas_status rocblas_internal_syr2_batched_template(rocblas_handle handle, rocblas_fill uplo, rocblas_int n, const T* alpha, const T* const* x, rocblas_stride offset_x, rocblas_int incx, rocblas_stride stride_x, const T* const* y, rocblas_stride offset_y, rocblas_int incy, rocblas_stride stride_y, T* const* A, rocblas_int lda, rocblas_stride offset_A, rocblas_stride stride_A, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_syr2_batched_template_64(rocblas_handle handle, rocblas_fill uplo, int64_t n, const T* alpha, const T* const* x, rocblas_stride offset_x, int64_t incx, rocblas_stride stride_x, const T* const* y, rocblas_stride offset_y, int64_t incy, rocblas_stride stride_y, T* const* A, int64_t lda, rocblas_stride offset_A, rocblas_stride stride_A, int64_t batch_count);

template <typename T> rocblas_status rocblas_internal_syr2k_batched_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, rocblas_int n, rocblas_int k, const T* alpha, const T* const* dA_in, rocblas_stride offset_a, rocblas_int lda, rocblas_stride stride_a, const T* const* dB_in, rocblas_stride offset_b, rocblas_int ldb, rocblas_stride stride_b, const T* beta, T* const* dC_in, rocblas_stride offset_c, rocblas_int ldc, rocblas_stride stride_c, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_syr2k_batched_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, int64_t n_64, int64_t k_64, const T* alpha, const T* const* A, rocblas_stride offset_A, int64_t lda_64, rocblas_stride stride_A, const T* const* B, rocblas_stride offset_B, int64_t ldb_64, rocblas_stride stride_B, const T* beta, T* const* C, rocblas_stride offset_C, int64_t ldc_64, rocblas_stride stride_C, int64_t batch_count_64);

template <typename API_INT, rocblas_int MIN_NB, bool BATCHED, bool TWOK, bool HERK, typename T, typename TScala, typename TScalb, typename TConstPtr, typename TPtr> rocblas_status rocblas_internal_syr2k_her2k_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, rocblas_int n, API_INT k, const TScala* alpha_in, TConstPtr dA_in, rocblas_stride offset_a, API_INT lda, rocblas_stride stride_a, TConstPtr dB_in, rocblas_stride offset_b, API_INT ldb, rocblas_stride stride_b, const TScalb* beta_in, TPtr dC_in, rocblas_stride offset_c, API_INT ldc, rocblas_stride stride_c, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_syr2k_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, rocblas_int n, rocblas_int k, const T* alpha, const T* dA_in, rocblas_stride offset_a, rocblas_int lda, rocblas_stride stride_a, const T* dB_in, rocblas_stride offset_b, rocblas_int ldb, rocblas_stride stride_b, const T* beta, T* dC_in, rocblas_stride offset_c, rocblas_int ldc, rocblas_stride stride_c, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_syr2k_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, int64_t n_64, int64_t k_64, const T* alpha, const T* A, rocblas_stride offset_A, int64_t lda_64, rocblas_stride stride_A, const T* B, rocblas_stride offset_B, int64_t ldb_64, rocblas_stride stride_B, const T* beta, T* C, rocblas_stride offset_C, int64_t ldc_64, rocblas_stride stride_C, int64_t batch_count_64);

template <typename TScal, typename TConstPtr, typename TPtr> rocblas_status rocblas_internal_syr2_launcher_64(rocblas_handle handle, rocblas_fill uplo, int64_t n_64, TScal alpha, TConstPtr x, rocblas_stride offset_x, int64_t incx_64, rocblas_stride stride_x, TConstPtr y, rocblas_stride offset_y, int64_t incy_64, rocblas_stride stride_y, TPtr A, int64_t lda_64, rocblas_stride offset_A, rocblas_stride stride_A, int64_t batch_count_64);

template <typename T> rocblas_status rocblas_internal_syr2_template(rocblas_handle handle, rocblas_fill uplo, rocblas_int n, const T* alpha, const T* x, rocblas_stride offset_x, rocblas_int incx, rocblas_stride stride_x, const T* y, rocblas_stride offset_y, rocblas_int incy, rocblas_stride stride_y, T* A, rocblas_int lda, rocblas_stride offset_A, rocblas_stride stride_A, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_syr2_template_64(rocblas_handle handle, rocblas_fill uplo, int64_t n, const T* alpha, const T* x, rocblas_stride offset_x, int64_t incx, rocblas_stride stride_x, const T* y, rocblas_stride offset_y, int64_t incy, rocblas_stride stride_y, T* A, int64_t lda, rocblas_stride offset_A, rocblas_stride stride_A, int64_t batch_count);

template <typename T> rocblas_status rocblas_internal_syrk_batched_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transA, rocblas_int n, rocblas_int k, const T* alpha, const T* const* A, rocblas_stride offsetA, rocblas_int lda, rocblas_stride strideA, const T* beta, T* const* C, rocblas_stride offsetC, rocblas_int ldc, rocblas_stride strideC, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_syrk_batched_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transA, int64_t n_64, int64_t k_64, const T* alpha, const T* const* A, rocblas_stride offsetA, int64_t lda_64, rocblas_stride strideA, const T* beta, T* const* C, rocblas_stride offsetC, int64_t ldc_64, rocblas_stride strideC, int64_t batch_count_64);

template <typename Tex, typename Ta, typename T> rocblas_status rocblas_internal_syrk_ex_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans_A, rocblas_int n, rocblas_int k, const Tex* alpha_in, const Ta* A, rocblas_datatype A_type, rocblas_stride offset_A, rocblas_int lda, rocblas_stride stride_A, const Tex* beta_in, T* C, rocblas_datatype C_type, rocblas_stride offset_C, rocblas_int ldc, rocblas_stride stride_C, rocblas_datatype compute_type, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_syrk_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transA, rocblas_int n, rocblas_int k, const T* alpha, const T* A, rocblas_stride offsetA, rocblas_int lda, rocblas_stride strideA, const T* beta, T* C, rocblas_stride offsetC, rocblas_int ldc, rocblas_stride strideC, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_syrk_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transA, int64_t n_64, int64_t k_64, const T* alpha, const T* A, rocblas_stride offsetA, int64_t lda_64, rocblas_stride strideA, const T* beta, T* C, rocblas_stride offsetC, int64_t ldc_64, rocblas_stride strideC, int64_t batch_count_64);

template <typename T> rocblas_status rocblas_internal_syrkx_batched_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, rocblas_int n, rocblas_int k, const T* alpha, const T* const* A, rocblas_stride offset_a, rocblas_int lda, rocblas_stride stride_a, const T* const* B, rocblas_stride offset_b, rocblas_int ldb, rocblas_stride stride_b, const T* beta, T* const* C, rocblas_stride offset_c, rocblas_int ldc, rocblas_stride stride_c, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_syrkx_batched_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, int64_t n_64, int64_t k_64, const T* alpha, const T* const* A, rocblas_stride offset_A, int64_t lda_64, rocblas_stride stride_A, const T* const* B, rocblas_stride offset_B, int64_t ldb_64, rocblas_stride stride_B, const T* beta, T* const* C, rocblas_stride offset_C, int64_t ldc_64, rocblas_stride stride_C, int64_t batch_count_64);

template <typename T> rocblas_status rocblas_internal_syrkx_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, rocblas_int n, rocblas_int k, const T* alpha, const T* A, rocblas_stride offset_a, rocblas_int lda, rocblas_stride stride_a, const T* B, rocblas_stride offset_b, rocblas_int ldb, rocblas_stride stride_b, const T* beta, T* C, rocblas_stride offset_c, rocblas_int ldc, rocblas_stride stride_c, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_syrkx_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, int64_t n_64, int64_t k_64, const T* alpha, const T* A, rocblas_stride offset_A, int64_t lda_64, rocblas_stride stride_A, const T* B, rocblas_stride offset_B, int64_t ldb_64, rocblas_stride stride_B, const T* beta, T* C, rocblas_stride offset_C, int64_t ldc_64, rocblas_stride stride_C, int64_t batch_count_64);

template <typename T, typename U, typename V, typename W> rocblas_status rocblas_internal_syr_launcher(rocblas_handle handle, rocblas_fill uplo, rocblas_int n, U alpha, rocblas_stride stride_alpha, V x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, W A, rocblas_stride offseta, int64_t lda, rocblas_stride strideA, rocblas_int batch_count);

template <typename T, typename U, typename V, typename W> rocblas_status rocblas_internal_syr_template(rocblas_handle handle, rocblas_fill uplo, rocblas_int n, U alpha, rocblas_stride stride_alpha, V x, rocblas_stride offset_x, int64_t incx, rocblas_stride stride_x, W A, rocblas_stride offset_A, int64_t lda, rocblas_stride stride_A, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_trmm_batched_template(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, rocblas_operation trans_a, rocblas_diagonal diag, rocblas_int m, rocblas_int n, const T* alpha, rocblas_stride stride_alpha, const T* const* dA, rocblas_stride offset_a, rocblas_int lda, rocblas_stride stride_a, const T* const* dB, rocblas_stride offset_b, rocblas_int ldb, rocblas_stride stride_b, T* const* dC, rocblas_stride offset_c, rocblas_int lddc, rocblas_stride stride_c, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_trmm_batched_template_64(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, rocblas_operation trans_a, rocblas_diagonal diag, int64_t m_64, int64_t n_64, const T* alpha, rocblas_stride stride_alpha, const T* const* dA, rocblas_stride offset_a, int64_t lda_64, rocblas_stride stride_a, const T* const* dB, rocblas_stride offset_b, int64_t ldb_64, rocblas_stride stride_b, T* const* dC, rocblas_stride offset_c, int64_t ldc_64, rocblas_stride stride_c, int64_t batch_count);

template <typename T> rocblas_status rocblas_internal_trmm_template(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, rocblas_operation trans_a, rocblas_diagonal diag, rocblas_int m, rocblas_int n, const T* alpha, rocblas_stride stride_alpha, const T* dA, rocblas_stride offset_a, rocblas_int lda, rocblas_stride stride_a, const T* dB, rocblas_stride offset_b, rocblas_int ldb, rocblas_stride stride_b, T* dC, rocblas_stride offset_c, rocblas_int lddc, rocblas_stride stride_c, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_trmm_template_64(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, rocblas_operation trans_a, rocblas_diagonal diag, int64_t m_64, int64_t n_64, const T* alpha, rocblas_stride stride_alpha, const T* dA, rocblas_stride offset_a, int64_t lda_64, rocblas_stride stride_a, const T* dB, rocblas_stride offset_b, int64_t ldb_64, rocblas_stride stride_b, T* dC, rocblas_stride offset_c, int64_t ldc_64, rocblas_stride stride_c, int64_t batch_count);

template <typename T> rocblas_status rocblas_internal_trmv_batched_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transA, rocblas_diagonal diag, rocblas_int n, const T* const* A, rocblas_stride offset_A, rocblas_int lda, rocblas_stride stride_A, T* const* x, rocblas_stride offset_x, rocblas_int incx, rocblas_stride stride_x, T* workspace, rocblas_stride stride_w, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_trmv_batched_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transA, rocblas_diagonal diag, int64_t n_64, const T* const* A, rocblas_stride offset_A, int64_t lda, rocblas_stride stride_A, T* const* x, rocblas_stride offset_x, int64_t incx_64, rocblas_stride stride_x, T* workspace, rocblas_stride stride_w, int64_t batch_count_64);

template <typename T> rocblas_status rocblas_internal_trmv_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transA, rocblas_diagonal diag, rocblas_int n, const T* A, rocblas_stride offset_A, rocblas_int lda, rocblas_stride stride_A, T* x, rocblas_stride offset_x, rocblas_int incx, rocblas_stride stride_x, T* workspace, rocblas_stride stride_w, rocblas_int batch_count);

template <typename T> rocblas_status rocblas_internal_trmv_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transA, rocblas_diagonal diag, int64_t n_64, const T* A, rocblas_stride offset_A, int64_t lda, rocblas_stride stride_A, T* x, rocblas_stride offset_x, int64_t incx_64, rocblas_stride stride_x, T* workspace, rocblas_stride stride_w, int64_t batch_count_64);

template <typename T> rocblas_status rocblas_internal_trsm_batched_template(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, rocblas_operation transA, rocblas_diagonal diag, rocblas_int m, rocblas_int n, const T* alpha, const T* const* A, rocblas_stride offset_A, rocblas_int lda, rocblas_stride stride_A, T* const* B, rocblas_stride offset_B, rocblas_int ldb, rocblas_stride stride_B, rocblas_int batch_count, bool optimal_mem, void* w_x_temp, void* w_x_temparr, void* invA, void* invAarr, const T* const* supplied_invA, rocblas_int supplied_invA_size, rocblas_stride offset_invA, rocblas_stride stride_invA);

template <typename T> rocblas_status rocblas_internal_trsm_batched_template_64(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, rocblas_operation transA, rocblas_diagonal diag, int64_t m_64, int64_t n_64, const T* alpha, const T* const* A, rocblas_stride offset_A, int64_t lda_64, rocblas_stride stride_A, T* const* B, rocblas_stride offset_B, int64_t ldb_64, rocblas_stride stride_B, int64_t batch_count_64, bool optimal_mem, void* w_x_temp, void* w_x_temparr, void* invA, void* invAarr, const T* const* supplied_invA, int64_t supplied_invA_size_64, rocblas_stride offset_invA, rocblas_stride stride_invA);

template <typename T> rocblas_status rocblas_internal_trsm_batched_workspace_max_size_64(rocblas_side side, int64_t m, int64_t n, int64_t batch_count, size_t* w_x_tmp_size, size_t* w_x_tmp_arr_size, size_t* w_invA_size, size_t* w_invA_arr_size, size_t* w_x_tmp_size_backup);

template <typename T> rocblas_status rocblas_internal_trsm_batched_workspace_size(rocblas_side side, rocblas_operation transA, rocblas_int m, rocblas_int n, rocblas_int batch_count, rocblas_int supplied_invA_size, size_t* w_x_tmp_size, size_t* w_x_tmp_arr_size, size_t* w_invA_size, size_t* w_invA_arr_size, size_t* w_x_tmp_size_backup);

template <typename T> rocblas_status rocblas_internal_trsm_batched_workspace_size_64(rocblas_side side, rocblas_operation transA, int64_t m_64, int64_t n_64, int64_t lda_64, int64_t ldb_64, int64_t batch_count_64, int64_t supplied_invA_size, size_t* w_x_tmp_size, size_t* w_x_tmp_arr_size, size_t* w_invA_size, size_t* w_invA_arr_size, size_t* w_x_tmp_size_backup);

template <typename T> rocblas_status rocblas_internal_trsm_template(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, rocblas_operation transA, rocblas_diagonal diag, rocblas_int m, rocblas_int n, const T* alpha, const T* A, rocblas_stride offset_A, rocblas_int lda, rocblas_stride stride_A, T* B, rocblas_stride offset_B, rocblas_int ldb, rocblas_stride stride_B, rocblas_int batch_count, bool optimal_mem, void* w_x_temp, void* w_x_temparr, void* invA, void* invAarr, const T* supplied_invA, rocblas_int supplied_invA_size, rocblas_stride offset_invA, rocblas_stride stride_invA);

template <typename T> rocblas_status rocblas_internal_trsm_template_64(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, rocblas_operation transA, rocblas_diagonal diag, int64_t m_64, int64_t n_64, const T* alpha, const T* A, rocblas_stride offset_A, int64_t lda_64, rocblas_stride stride_A, T* B, rocblas_stride offset_B, int64_t ldb_64, rocblas_stride stride_B, int64_t batch_count_64, bool optimal_mem, void* w_x_temp, void* w_x_temparr, void* invA, void* invAarr, const T* supplied_invA, int64_t supplied_invA_size_64, rocblas_stride offset_invA, rocblas_stride stride_invA);

template <typename T> rocblas_status rocblas_internal_trsm_workspace_max_size_64(rocblas_side side, int64_t m, int64_t n, int64_t batch_count, size_t* w_x_tmp_size, size_t* w_invA_size, size_t* w_x_tmp_size_backup);

template <typename T> rocblas_status rocblas_internal_trsm_workspace_size(rocblas_side side, rocblas_operation transA, rocblas_int m, rocblas_int n, rocblas_int batch_count, rocblas_int supplied_invA_size, size_t* w_x_tmp_size, size_t* w_x_tmp_arr_size, size_t* w_invA_size, size_t* w_invA_arr_size, size_t* w_x_tmp_size_backup);

template <typename T> rocblas_status rocblas_internal_trsm_workspace_size_64(rocblas_side side, rocblas_operation transA, int64_t m_64, int64_t n_64, int64_t lda_64, int64_t ldb_64, int64_t batch_count_64, int64_t supplied_invA_size, size_t* w_x_tmp_size, size_t* w_x_tmp_arr_size, size_t* w_invA_size, size_t* w_invA_arr_size, size_t* w_x_tmp_size_backup);

template <typename T> rocblas_status rocblas_internal_trsv_batched_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transA, rocblas_diagonal diag, rocblas_int n, const T* const* dA, rocblas_stride offset_A, rocblas_int lda, rocblas_stride stride_A, T* const* dx, rocblas_stride offset_x, rocblas_int incx, rocblas_stride stride_x, rocblas_int batch_count, rocblas_int* w_completed_sec);

template <typename T> rocblas_status rocblas_internal_trsv_batched_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transA, rocblas_diagonal diag, int64_t n_64, const T* const* dA, rocblas_stride offset_A, int64_t lda_64, rocblas_stride stride_A, T* const* dx, rocblas_stride offset_x, int64_t incx_64, rocblas_stride stride_x, int64_t batch_count_64, rocblas_int* w_completed_sec);

template <rocblas_int BLOCK, bool BATCHED, typename T, typename U, typename V> rocblas_status rocblas_internal_trsv_inverse_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transA, rocblas_diagonal diag, rocblas_int m, U A, rocblas_stride offset_A, rocblas_int lda, rocblas_stride stride_A, V B, rocblas_stride offset_B, rocblas_int incx, rocblas_stride stride_B, rocblas_int batch_count, void* x_temp, void* x_temparr, void* invA, void* invAarr, U supplied_invA, rocblas_int supplied_invA_size, rocblas_stride offset_invA, rocblas_stride stride_invA);

template <typename T> rocblas_status rocblas_internal_trsv_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transA, rocblas_diagonal diag, rocblas_int n, const T* dA, rocblas_stride offset_A, rocblas_int lda, rocblas_stride stride_A, T* dx, rocblas_stride offset_x, rocblas_int incx, rocblas_stride stride_x, rocblas_int batch_count, rocblas_int* w_completed_sec);

template <typename T> rocblas_status rocblas_internal_trsv_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transA, rocblas_diagonal diag, int64_t n_64, const T* dA, rocblas_stride offset_A, int64_t lda_64, rocblas_stride stride_A, T* dx, rocblas_stride offset_x, int64_t incx_64, rocblas_stride stride_x, int64_t batch_count_64, rocblas_int* w_completed_sec);

template <typename T> rocblas_status rocblas_internal_trtri_batched_template(rocblas_handle handle, rocblas_fill uplo, rocblas_diagonal diag, rocblas_int n, const T* const* A, rocblas_stride offset_A, rocblas_int lda, rocblas_stride stride_A, rocblas_stride sub_stride_A, T* const* invA, rocblas_stride offset_invA, rocblas_int ldinvA, rocblas_stride stride_invA, rocblas_stride sub_stride_invA, rocblas_int batch_count, rocblas_int sub_batch_count, T* const* w_C_tmp);

template <typename T> rocblas_status rocblas_internal_trtri_template(rocblas_handle handle, rocblas_fill uplo, rocblas_diagonal diag, rocblas_int n, const T* A, rocblas_stride offset_A, rocblas_int lda, rocblas_stride stride_A, rocblas_stride sub_stride_A, T* invA, rocblas_stride offset_invA, rocblas_int ldinvA, rocblas_stride stride_invA, rocblas_stride sub_stride_invA, rocblas_int batch_count, rocblas_int sub_batch_count, T* w_C_tmp);

ROCBLAS_INTERNAL_EXPORT rocblas_status rocblas_internal_convert_hip_to_rocblas_status(hipError_t status);
ROCBLAS_INTERNAL_EXPORT rocblas_status rocblas_internal_convert_hip_to_rocblas_status_and_log(hipError_t status);
ROCBLAS_INTERNAL_EXPORT std::string rocblas_internal_get_arch_name();
ROCBLAS_INTERNAL_EXPORT rocblas_status rocblas_internal_get_data_ptr(rocblas_handle handle,
                                                                     std::shared_ptr<void>& data_ptr);
ROCBLAS_INTERNAL_EXPORT rocblas_status rocblas_internal_set_data_ptr(rocblas_handle handle,
                                                                     std::shared_ptr<void>& data_ptr);
ROCBLAS_INTERNAL_EXPORT const hipDeviceProp_t* rocblas_internal_get_device_prop(rocblas_handle handle);
ROCBLAS_INTERNAL_EXPORT bool rocblas_internal_tensile_debug_skip_launch();
ROCBLAS_INTERNAL_EXPORT std::atomic_bool& rocblas_internal_tensile_is_initialized();
ROCBLAS_INTERNAL_EXPORT bool rocblas_internal_tensile_supports_xdl_math_op(rocblas_math_mode mode);
ROCBLAS_INTERNAL_EXPORT size_t rocblas_internal_trtri_temp_elements(rocblas_int n, rocblas_int batch_count);
