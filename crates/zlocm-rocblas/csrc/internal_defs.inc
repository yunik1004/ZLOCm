template <typename T>
rocblas_status  rocblas_internal_axpy_batched_template(rocblas_handle handle, rocblas_int n, const T* alpha, rocblas_stride stridealpha, const T* const* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, T* const* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, rocblas_int batchcount)
{
    return zl_axpy<T>(handle, n, alpha, stridealpha, x, offsetx, incx, stridex, y, offsety, incy, stridey, batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_axpy_batched_template_64(rocblas_handle handle, int64_t n, const T* alpha, rocblas_stride stridealpha, const T* const* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, T* const* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, int64_t batchcount)
{
    return zl_axpy<T>(handle, n, alpha, stridealpha, x, offsetx, incx, stridex, y, offsety, incy, stridey, batchcount);
}

template <typename API_INT, int NB, typename Tex, typename Ta, typename Tx, typename Ty>
rocblas_status  rocblas_internal_axpy_launcher(rocblas_handle handle, API_INT n, Ta alpha, rocblas_stride stridealpha, Tx x, rocblas_stride offsetx, API_INT incx, rocblas_stride stridex, Ty y, rocblas_stride offsety, API_INT incy, rocblas_stride stridey, API_INT batchcount)
{
    return zl_axpy<Tex>(handle, n, alpha, stridealpha, x, offsetx, incx, stridex, y, offsety, incy, stridey, batchcount);
}

template <typename API_INT, rocblas_int NB, typename Tex, typename Ta, typename Tx, typename Ty>
rocblas_status  rocblas_internal_axpy_launcher_64(rocblas_handle handle, API_INT n, Ta alpha, rocblas_stride stridealpha, Tx x, rocblas_stride offsetx, API_INT incx, rocblas_stride stridex, Ty y, rocblas_stride offsety, API_INT incy, rocblas_stride stridey, API_INT batchcount)
{
    return zl_axpy<Tex>(handle, n, alpha, stridealpha, x, offsetx, incx, stridex, y, offsety, incy, stridey, batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_axpy_template(rocblas_handle handle, rocblas_int n, const T* alpha, rocblas_stride stridealpha, const T* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, T* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, rocblas_int batchcount)
{
    return zl_axpy<T>(handle, n, alpha, stridealpha, x, offsetx, incx, stridex, y, offsety, incy, stridey, batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_axpy_template_64(rocblas_handle handle, int64_t n, const T* alpha, rocblas_stride stridealpha, const T* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, T* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, int64_t batchcount)
{
    return zl_axpy<T>(handle, n, alpha, stridealpha, x, offsetx, incx, stridex, y, offsety, incy, stridey, batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_check_numerics_matrix_template(const char* functionname, rocblas_handle handle, rocblas_operation transa, rocblas_fill uplo, rocblas_check_matrix_type matrixtype, int64_t m, int64_t n, T a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, int64_t batchcount, const int checknumerics, bool isinput)
{
    if(matrixtype == rocblas_client_general_matrix)
        return zl_numerics(functionname, handle, transa == rocblas_operation_none ? m : n,
                           transa == rocblas_operation_none ? n : m, 0, op(a, offseta, lda, stridea), batchcount,
                           checknumerics, isinput);
    int64_t order = transa == rocblas_operation_none ? n : m;
    return zl_numerics(functionname, handle, order, order, uplo == rocblas_fill_upper ? 1 : 2,
                       op(a, offseta, lda, stridea), batchcount, checknumerics, isinput);
}

template <typename T>
rocblas_status  rocblas_internal_check_numerics_vector_template(const char* functionname, rocblas_handle handle, int64_t n, T x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, int64_t batchcount, const int checknumerics, bool isinput)
{
    return zl_numerics(functionname, handle, 1, n, 0, op(x, offsetx, incx < 0 ? -incx : incx, stridex), batchcount, checknumerics, isinput);
}

template <typename API_INT, int NB, typename T, typename U>
rocblas_status  rocblas_internal_copy_launcher(rocblas_handle handle, API_INT n, T x, rocblas_stride offsetx, API_INT incx, rocblas_stride stridex, U y, rocblas_stride offsety, API_INT incy, rocblas_stride stridey, API_INT batchcount)
{
    return zlocm_rbi_copy(handle, n, op(x, offsetx, incx, stridex), op(y, offsety, incy, stridey), 0, batchcount);
}

template <typename API_INT, rocblas_int NB, typename T, typename U>
rocblas_status  rocblas_internal_copy_launcher_64(rocblas_handle handle, API_INT n, T x, rocblas_stride offsetx, API_INT incx, rocblas_stride stridex, U y, rocblas_stride offsety, API_INT incy, rocblas_stride stridey, API_INT batchcount)
{
    return zlocm_rbi_copy(handle, n, op(x, offsetx, incx, stridex), op(y, offsety, incy, stridey), 0, batchcount);
}

template <typename API_INT, typename T, typename U>
rocblas_status  rocblas_internal_copy_template(rocblas_handle handle, API_INT n, T x, rocblas_stride offsetx, API_INT incx, rocblas_stride stridex, U y, rocblas_stride offsety, API_INT incy, rocblas_stride stridey, API_INT batchcount)
{
    return zlocm_rbi_copy(handle, n, op(x, offsetx, incx, stridex), op(y, offsety, incy, stridey), 0, batchcount);
}

template <typename T, typename Tex>
rocblas_status  rocblas_internal_dot_batched_template(rocblas_handle handle, rocblas_int n, const T* const* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* const* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, rocblas_int batchcount, T* results, Tex* workspace)
{
    return zl_dot<Tex>(handle, 0, n, x, offsetx, incx, stridex, y, offsety, incy, stridey, batchcount, results, workspace);
}

template <typename T, typename Tex>
rocblas_status  rocblas_internal_dot_batched_template_64(rocblas_handle handle, int64_t n, const T* const* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, const T* const* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, int64_t batchcount, T* results, Tex* workspace)
{
    return zl_dot<Tex>(handle, 0, n, x, offsetx, incx, stridex, y, offsety, incy, stridey, batchcount, results, workspace);
}

template <typename T, typename Tex>
rocblas_status  rocblas_internal_dotc_batched_template(rocblas_handle handle, rocblas_int n, const T* const* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* const* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, rocblas_int batchcount, T* results, Tex* workspace)
{
    return zl_dot<Tex>(handle, 1, n, x, offsetx, incx, stridex, y, offsety, incy, stridey, batchcount, results, workspace);
}

template <typename T, typename Tex>
rocblas_status  rocblas_internal_dotc_batched_template_64(rocblas_handle handle, int64_t n, const T* const* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, const T* const* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, int64_t batchcount, T* results, Tex* workspace)
{
    return zl_dot<Tex>(handle, 1, n, x, offsetx, incx, stridex, y, offsety, incy, stridey, batchcount, results, workspace);
}

template <typename T, typename Tex>
rocblas_status  rocblas_internal_dotc_template(rocblas_handle handle, rocblas_int n, const T* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, rocblas_int batchcount, T* results, Tex* workspace)
{
    return zl_dot<Tex>(handle, 1, n, x, offsetx, incx, stridex, y, offsety, incy, stridey, batchcount, results, workspace);
}

template <typename T, typename Tex>
rocblas_status  rocblas_internal_dotc_template_64(rocblas_handle handle, int64_t n, const T* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, const T* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, int64_t batchcount, T* results, Tex* workspace)
{
    return zl_dot<Tex>(handle, 1, n, x, offsetx, incx, stridex, y, offsety, incy, stridey, batchcount, results, workspace);
}

template <typename API_INT, int NB, bool CONJ, typename T, typename U, typename V>
rocblas_status  rocblas_internal_dot_launcher(rocblas_handle handle, API_INT n, const U x, rocblas_stride offsetx, API_INT incx, rocblas_stride stridex, const U y, rocblas_stride offsety, API_INT incy, rocblas_stride stridey, API_INT batchcount, T* results, V* workspace)
{
    return zl_dot<V>(handle, CONJ ? 1 : 0, n, x, offsetx, incx, stridex, y, offsety, incy, stridey, batchcount, results, workspace);
}

template <typename API_INT, int NB, bool CONJ, typename T, typename U, typename V>
rocblas_status  rocblas_internal_dot_launcher_64(rocblas_handle handle, int64_t n, const U x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, const U y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, int64_t batchcount, T* results, V* workspace)
{
    return zl_dot<V>(handle, CONJ ? 1 : 0, n, x, offsetx, incx, stridex, y, offsety, incy, stridey, batchcount, results, workspace);
}

template <typename T, typename Tex>
rocblas_status  rocblas_internal_dot_template(rocblas_handle handle, rocblas_int n, const T* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, rocblas_int batchcount, T* results, Tex* workspace)
{
    return zl_dot<Tex>(handle, 0, n, x, offsetx, incx, stridex, y, offsety, incy, stridey, batchcount, results, workspace);
}

template <typename T, typename Tex>
rocblas_status  rocblas_internal_dot_template_64(rocblas_handle handle, int64_t n, const T* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, const T* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, int64_t batchcount, T* results, Tex* workspace)
{
    return zl_dot<Tex>(handle, 0, n, x, offsetx, incx, stridex, y, offsety, incy, stridey, batchcount, results, workspace);
}

template <typename T, typename TConstPtr, typename TPtr>
rocblas_status  rocblas_internal_geam_ex_template(rocblas_handle handle, rocblas_operation transa, rocblas_operation transb, rocblas_int m, rocblas_int n, rocblas_int k, const T* alpha, TConstPtr a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, TConstPtr b, rocblas_stride offsetb, rocblas_int ldb, rocblas_stride strideb, const T* beta, TConstPtr c, rocblas_stride offsetc, rocblas_int ldc, rocblas_stride stridec, TPtr d, rocblas_stride offsetd, rocblas_int ldd, rocblas_stride strided, rocblas_int batchcount, rocblas_geam_ex_operation geamexop)
{
    return zlocm_rbi_geam_ex(handle, ty<T>, geamexop == rocblas_geam_ex_operation_min_plus ? 0 : 1, transa != rocblas_operation_none, transb != rocblas_operation_none, m, n, k, sc(alpha), op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), sc(beta), op(c, offsetc, ldc, stridec), op(d, offsetd, ldd, strided), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_gemm_batched_template(rocblas_handle handle, rocblas_operation transa, rocblas_operation transb, rocblas_int m, rocblas_int n, rocblas_int k, const T* alpha, const T* const* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, const T* const* b, rocblas_stride offsetb, rocblas_int ldb, rocblas_stride strideb, const T* beta, T* const* c, rocblas_stride offsetc, rocblas_int ldc, rocblas_stride stridec, rocblas_int batchcount)
{
    return zlocm_rbi_gemm(handle, ty<T>, tr(transa), tr(transb), m, n, k, sc(alpha), op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_gemm_batched_template_64(rocblas_handle handle, rocblas_operation transa, rocblas_operation transb, int64_t m, int64_t n, int64_t k, const T* alpha, const T* const* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, const T* const* b, rocblas_stride offsetb, int64_t ldb, rocblas_stride strideb, const T* beta, T* const* c, rocblas_stride offsetc, int64_t ldc, rocblas_stride stridec, int64_t batchcount)
{
    return zlocm_rbi_gemm(handle, ty<T>, tr(transa), tr(transb), m, n, k, sc(alpha), op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_gemm_template(rocblas_handle handle, rocblas_operation transa, rocblas_operation transb, rocblas_int m, rocblas_int n, rocblas_int k, const T* alpha, const T* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, const T* b, rocblas_stride offsetb, rocblas_int ldb, rocblas_stride strideb, const T* beta, T* c, rocblas_stride offsetc, rocblas_int ldc, rocblas_stride stridec, rocblas_int batchcount)
{
    return zlocm_rbi_gemm(handle, ty<T>, tr(transa), tr(transb), m, n, k, sc(alpha), op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_gemm_template_64(rocblas_handle handle, rocblas_operation transa, rocblas_operation transb, int64_t m, int64_t n, int64_t k, const T* alpha, const T* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, const T* b, rocblas_stride offsetb, int64_t ldb, rocblas_stride strideb, const T* beta, T* c, rocblas_stride offsetc, int64_t ldc, rocblas_stride stridec, int64_t batchcount)
{
    return zlocm_rbi_gemm(handle, ty<T>, tr(transa), tr(transb), m, n, k, sc(alpha), op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_gemv_batched_template(rocblas_handle handle, rocblas_operation transa, rocblas_int m, rocblas_int n, const T* alpha, rocblas_stride stridealpha, const T* const* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, const T* const* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* beta, rocblas_stride stridebeta, T* const* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, rocblas_int batchcount, T* workspace)
{
    return zlocm_rbi_gemv(handle, ty<T>, tr(transa), m, n, sc(alpha, stridealpha), op(a, offseta, lda, stridea), op(x, offsetx, incx, stridex), sc(beta, stridebeta), op(y, offsety, incy, stridey), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_gemv_batched_template_64(rocblas_handle handle, rocblas_operation transa, int64_t m, int64_t n, const T* alpha, rocblas_stride stridealpha, const T* const* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, const T* const* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, const T* beta, rocblas_stride stridebeta, T* const* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, int64_t batchcount, T* workspace)
{
    return zlocm_rbi_gemv(handle, ty<T>, tr(transa), m, n, sc(alpha, stridealpha), op(a, offseta, lda, stridea), op(x, offsetx, incx, stridex), sc(beta, stridebeta), op(y, offsety, incy, stridey), batchcount);
}

template <typename Ti, typename Tex, typename To>
rocblas_status  rocblas_internal_gemv_launcher(rocblas_handle handle, rocblas_operation transa, rocblas_int m, rocblas_int n, const Tex* alpha, rocblas_stride stridealpha, const Ti* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, const Ti* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, const Tex* beta, rocblas_stride stridebeta, To* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, rocblas_int batchcount, Tex* workspace)
{
    return zlocm_rbi_gemv(handle, ty<Tex>, tr(transa), m, n, sc(alpha, stridealpha), op(a, offseta, lda, stridea), op(x, offsetx, incx, stridex), sc(beta, stridebeta), op(y, offsety, incy, stridey), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_gemv_template(rocblas_handle handle, rocblas_operation transa, rocblas_int m, rocblas_int n, const T* alpha, rocblas_stride stridealpha, const T* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, const T* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* beta, rocblas_stride stridebeta, T* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, rocblas_int batchcount, T* workspace)
{
    return zlocm_rbi_gemv(handle, ty<T>, tr(transa), m, n, sc(alpha, stridealpha), op(a, offseta, lda, stridea), op(x, offsetx, incx, stridex), sc(beta, stridebeta), op(y, offsety, incy, stridey), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_gemv_template_64(rocblas_handle handle, rocblas_operation transa, int64_t m, int64_t n, const T* alpha, rocblas_stride stridealpha, const T* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, const T* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, const T* beta, rocblas_stride stridebeta, T* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, int64_t batchcount, T* workspace)
{
    return zlocm_rbi_gemv(handle, ty<T>, tr(transa), m, n, sc(alpha, stridealpha), op(a, offseta, lda, stridea), op(x, offsetx, incx, stridex), sc(beta, stridebeta), op(y, offsety, incy, stridey), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_ger_batched_template(rocblas_handle handle, rocblas_int m, rocblas_int n, const T* alpha, rocblas_stride stridealpha, const T* const* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* const* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, T* const* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, rocblas_int batchcount)
{
    return zlocm_rbi_ger(handle, ty<T>, 0, m, n, sc(alpha, stridealpha), op(x, offsetx, incx, stridex), op(y, offsety, incy, stridey), op(a, offseta, lda, stridea), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_ger_batched_template_64(rocblas_handle handle, int64_t m, int64_t n, const T* alpha, rocblas_stride stridealpha, const T* const* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, const T* const* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, T* const* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, int64_t batchcount)
{
    return zlocm_rbi_ger(handle, ty<T>, 0, m, n, sc(alpha, stridealpha), op(x, offsetx, incx, stridex), op(y, offsety, incy, stridey), op(a, offseta, lda, stridea), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_gerc_batched_template(rocblas_handle handle, rocblas_int m, rocblas_int n, const T* alpha, rocblas_stride stridealpha, const T* const* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* const* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, T* const* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, rocblas_int batchcount)
{
    return zlocm_rbi_ger(handle, ty<T>, 1, m, n, sc(alpha, stridealpha), op(x, offsetx, incx, stridex), op(y, offsety, incy, stridey), op(a, offseta, lda, stridea), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_gerc_batched_template_64(rocblas_handle handle, int64_t m, int64_t n, const T* alpha, rocblas_stride stridealpha, const T* const* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, const T* const* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, T* const* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, int64_t batchcount)
{
    return zlocm_rbi_ger(handle, ty<T>, 1, m, n, sc(alpha, stridealpha), op(x, offsetx, incx, stridex), op(y, offsety, incy, stridey), op(a, offseta, lda, stridea), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_gerc_template(rocblas_handle handle, rocblas_int m, rocblas_int n, const T* alpha, rocblas_stride stridealpha, const T* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, T* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, rocblas_int batchcount)
{
    return zlocm_rbi_ger(handle, ty<T>, 1, m, n, sc(alpha, stridealpha), op(x, offsetx, incx, stridex), op(y, offsety, incy, stridey), op(a, offseta, lda, stridea), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_gerc_template_64(rocblas_handle handle, int64_t m, int64_t n, const T* alpha, rocblas_stride stridealpha, const T* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, const T* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, T* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, int64_t batchcount)
{
    return zlocm_rbi_ger(handle, ty<T>, 1, m, n, sc(alpha, stridealpha), op(x, offsetx, incx, stridex), op(y, offsety, incy, stridey), op(a, offseta, lda, stridea), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_ger_template(rocblas_handle handle, rocblas_int m, rocblas_int n, const T* alpha, rocblas_stride stridealpha, const T* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, T* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, rocblas_int batchcount)
{
    return zlocm_rbi_ger(handle, ty<T>, 0, m, n, sc(alpha, stridealpha), op(x, offsetx, incx, stridex), op(y, offsety, incy, stridey), op(a, offseta, lda, stridea), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_ger_template_64(rocblas_handle handle, int64_t m, int64_t n, const T* alpha, rocblas_stride stridealpha, const T* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, const T* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, T* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, int64_t batchcount)
{
    return zlocm_rbi_ger(handle, ty<T>, 0, m, n, sc(alpha, stridealpha), op(x, offsetx, incx, stridex), op(y, offsety, incy, stridey), op(a, offseta, lda, stridea), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_hemm_batched_template(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, rocblas_int m, rocblas_int n, const T* alpha, const T* const* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, const T* const* b, rocblas_stride offsetb, rocblas_int ldb, rocblas_stride strideb, const T* beta, T* const* c, rocblas_stride offsetc, rocblas_int ldc, rocblas_stride stridec, rocblas_int batchcount)
{
    return zl_symm(handle, true, side, uplo, m, n, alpha, op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), beta, op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T_>
rocblas_status  rocblas_internal_hemm_batched_template_64(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, int64_t m, int64_t n, const T_* alpha, const T_* const* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, const T_* const* b, rocblas_stride offsetb, int64_t ldb, rocblas_stride strideb, const T_* beta, T_* const* c, rocblas_stride offsetc, int64_t ldc, rocblas_stride stridec, int64_t batchcount)
{
    return zl_symm(handle, true, side, uplo, m, n, alpha, op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), beta, op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_hemm_template(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, rocblas_int m, rocblas_int n, const T* alpha, const T* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, const T* b, rocblas_stride offsetb, rocblas_int ldb, rocblas_stride strideb, const T* beta, T* c, rocblas_stride offsetc, rocblas_int ldc, rocblas_stride stridec, rocblas_int batchcount)
{
    return zl_symm(handle, true, side, uplo, m, n, alpha, op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), beta, op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_hemm_template_64(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, int64_t m, int64_t n, const T* alpha, const T* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, const T* b, rocblas_stride offsetb, int64_t ldb, rocblas_stride strideb, const T* beta, T* c, rocblas_stride offsetc, int64_t ldc, rocblas_stride stridec, int64_t batchcount)
{
    return zl_symm(handle, true, side, uplo, m, n, alpha, op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), beta, op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_hemv_batched_template(rocblas_handle handle, rocblas_fill uplo, rocblas_int n, const T* alpha, rocblas_stride stridealpha, const T* const* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, const T* const* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* beta, rocblas_stride stridebeta, T* const* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, rocblas_int batchcount, T* workspace)
{
    return zlocm_rbi_symv(handle, ty<T>, 1, uplo == rocblas_fill_upper, n, sc(alpha, stridealpha), op(a, offseta, lda, stridea), op(x, offsetx, incx, stridex), sc(beta, stridebeta), op(y, offsety, incy, stridey), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_hemv_template(rocblas_handle handle, rocblas_fill uplo, rocblas_int n, const T* alpha, rocblas_stride stridealpha, const T* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, const T* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* beta, rocblas_stride stridebeta, T* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, rocblas_int batchcount, T* workspace)
{
    return zlocm_rbi_symv(handle, ty<T>, 1, uplo == rocblas_fill_upper, n, sc(alpha, stridealpha), op(a, offseta, lda, stridea), op(x, offsetx, incx, stridex), sc(beta, stridebeta), op(y, offsety, incy, stridey), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_her2_batched_template(rocblas_handle handle, rocblas_fill uplo, rocblas_int n, const T* alpha, const T* const* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* const* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, T* const* a, rocblas_int lda, rocblas_stride offseta, rocblas_stride stridea, rocblas_int batchcount)
{
    return zlocm_rbi_syr2(handle, ty<T>, 1, uplo == rocblas_fill_upper, n, sc(alpha), op(x, offsetx, incx, stridex), op(y, offsety, incy, stridey), op(a, offseta, lda, stridea), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_her2_batched_template_64(rocblas_handle handle, rocblas_fill uplo, int64_t n, const T* alpha, const T* const* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, const T* const* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, T* const* a, int64_t lda, rocblas_stride offseta, rocblas_stride stridea, int64_t batchcount)
{
    return zlocm_rbi_syr2(handle, ty<T>, 1, uplo == rocblas_fill_upper, n, sc(alpha), op(x, offsetx, incx, stridex), op(y, offsety, incy, stridey), op(a, offseta, lda, stridea), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_her2k_batched_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, rocblas_int n, rocblas_int k, const T* alpha, const T* const* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, const T* const* b, rocblas_stride offsetb, rocblas_int ldb, rocblas_stride strideb, const real_t<T>* beta, T* const* c, rocblas_stride offsetc, rocblas_int ldc, rocblas_stride stridec, rocblas_int batchcount)
{
    return zl_rank(handle, true, true, uplo, trans, n, k, sc(alpha), op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_her2k_batched_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, int64_t n, int64_t k, const T* alpha, const T* const* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, const T* const* b, rocblas_stride offsetb, int64_t ldb, rocblas_stride strideb, const real_t<T>* beta, T* const* c, rocblas_stride offsetc, int64_t ldc, rocblas_stride stridec, int64_t batchcount)
{
    return zl_rank(handle, true, true, uplo, trans, n, k, sc(alpha), op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_her2k_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, rocblas_int n, rocblas_int k, const T* alpha, const T* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, const T* b, rocblas_stride offsetb, rocblas_int ldb, rocblas_stride strideb, const real_t<T>* beta, T* c, rocblas_stride offsetc, rocblas_int ldc, rocblas_stride stridec, rocblas_int batchcount)
{
    return zl_rank(handle, true, true, uplo, trans, n, k, sc(alpha), op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_her2k_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, int64_t n, int64_t k, const T* alpha, const T* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, const T* b, rocblas_stride offsetb, int64_t ldb, rocblas_stride strideb, const real_t<T>* beta, T* c, rocblas_stride offsetc, int64_t ldc, rocblas_stride stridec, int64_t batchcount)
{
    return zl_rank(handle, true, true, uplo, trans, n, k, sc(alpha), op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_her2_template(rocblas_handle handle, rocblas_fill uplo, rocblas_int n, const T* alpha, const T* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, T* a, rocblas_int lda, rocblas_stride offseta, rocblas_stride stridea, rocblas_int batchcount)
{
    return zlocm_rbi_syr2(handle, ty<T>, 1, uplo == rocblas_fill_upper, n, sc(alpha), op(x, offsetx, incx, stridex), op(y, offsety, incy, stridey), op(a, offseta, lda, stridea), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_her2_template_64(rocblas_handle handle, rocblas_fill uplo, int64_t n, const T* alpha, const T* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, const T* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, T* a, int64_t lda, rocblas_stride offseta, rocblas_stride stridea, int64_t batchcount)
{
    return zlocm_rbi_syr2(handle, ty<T>, 1, uplo == rocblas_fill_upper, n, sc(alpha), op(x, offsetx, incx, stridex), op(y, offsety, incy, stridey), op(a, offseta, lda, stridea), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_herk_batched_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transa, rocblas_int n, rocblas_int k, const real_t<T>* alpha, const T* const* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, const real_t<T>* beta, T* const* c, rocblas_stride offsetc, rocblas_int ldc, rocblas_stride stridec, rocblas_int batchcount)
{
    return zl_rank(handle, true, false, uplo, transa, n, k, sc(alpha), op(a, offseta, lda, stridea), op(a, offseta, lda, stridea), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_herk_batched_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transa, int64_t n, int64_t k, const real_t<T>* alpha, const T* const* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, const real_t<T>* beta, T* const* c, rocblas_stride offsetc, int64_t ldc, rocblas_stride stridec, int64_t batchcount)
{
    return zl_rank(handle, true, false, uplo, transa, n, k, sc(alpha), op(a, offseta, lda, stridea), op(a, offseta, lda, stridea), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_herk_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transa, rocblas_int n, rocblas_int k, const real_t<T>* alpha, const T* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, const real_t<T>* beta, T* c, rocblas_stride offsetc, rocblas_int ldc, rocblas_stride stridec, rocblas_int batchcount)
{
    return zl_rank(handle, true, false, uplo, transa, n, k, sc(alpha), op(a, offseta, lda, stridea), op(a, offseta, lda, stridea), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_herk_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transa, int64_t n, int64_t k, const real_t<T>* alpha, const T* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, const real_t<T>* beta, T* c, rocblas_stride offsetc, int64_t ldc, rocblas_stride stridec, int64_t batchcount)
{
    return zl_rank(handle, true, false, uplo, transa, n, k, sc(alpha), op(a, offseta, lda, stridea), op(a, offseta, lda, stridea), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_herkx_batched_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, rocblas_int n, rocblas_int k, const T* alpha, const T* const* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, const T* const* b, rocblas_stride offsetb, rocblas_int ldb, rocblas_stride strideb, const real_t<T>* beta, T* const* c, rocblas_stride offsetc, rocblas_int ldc, rocblas_stride stridec, rocblas_int batchcount)
{
    return zl_rank(handle, true, false, uplo, trans, n, k, sc(alpha), op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_herkx_batched_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, int64_t n, int64_t k, const T* alpha, const T* const* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, const T* const* b, rocblas_stride offsetb, int64_t ldb, rocblas_stride strideb, const real_t<T>* beta, T* const* c, rocblas_stride offsetc, int64_t ldc, rocblas_stride stridec, int64_t batchcount)
{
    return zl_rank(handle, true, false, uplo, trans, n, k, sc(alpha), op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_herkx_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, rocblas_int n, rocblas_int k, const T* alpha, const T* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, const T* b, rocblas_stride offsetb, rocblas_int ldb, rocblas_stride strideb, const real_t<T>* beta, T* c, rocblas_stride offsetc, rocblas_int ldc, rocblas_stride stridec, rocblas_int batchcount)
{
    return zl_rank(handle, true, false, uplo, trans, n, k, sc(alpha), op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_herkx_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, int64_t n, int64_t k, const T* alpha, const T* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, const T* b, rocblas_stride offsetb, int64_t ldb, rocblas_stride strideb, const real_t<T>* beta, T* c, rocblas_stride offsetc, int64_t ldc, rocblas_stride stridec, int64_t batchcount)
{
    return zl_rank(handle, true, false, uplo, trans, n, k, sc(alpha), op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T, typename S>
rocblas_status  rocblas_internal_iamax_batched_template(rocblas_handle handle, rocblas_int n, const T* const* x, rocblas_stride shiftx, rocblas_int incx, rocblas_stride stridex, rocblas_int batchcount, rocblas_int* result, rocblas_index_value_t<S>* workspace)
{
    return zl_amax(handle, 0, n, x, shiftx, incx, stridex, batchcount, result, workspace);
}

template <typename T, typename S>
rocblas_status  rocblas_internal_iamax_batched_template_64(rocblas_handle handle, int64_t n, const T* const* x, rocblas_stride shiftx, int64_t incx, rocblas_stride stridex, int64_t batchcount, int64_t* result, rocblas_index_64_value_t<S>* workspace)
{
    return zl_amax(handle, 0, n, x, shiftx, incx, stridex, batchcount, result, workspace);
}

template <typename T, typename S>
rocblas_status  rocblas_internal_iamax_template(rocblas_handle handle, rocblas_int n, const T* x, rocblas_stride shiftx, rocblas_int incx, rocblas_stride stridex, rocblas_int batchcount, rocblas_int* result, rocblas_index_value_t<S>* workspace)
{
    return zl_amax(handle, 0, n, x, shiftx, incx, stridex, batchcount, result, workspace);
}

template <typename T, typename S>
rocblas_status  rocblas_internal_iamax_template_64(rocblas_handle handle, int64_t n, const T* x, rocblas_stride shiftx, int64_t incx, rocblas_stride stridex, int64_t batchcount, int64_t* result, rocblas_index_64_value_t<S>* workspace)
{
    return zl_amax(handle, 0, n, x, shiftx, incx, stridex, batchcount, result, workspace);
}

template <typename T, typename S>
rocblas_status  rocblas_internal_iamin_batched_template(rocblas_handle handle, rocblas_int n, const T* const* x, rocblas_stride shiftx, rocblas_int incx, rocblas_stride stridex, rocblas_int batchcount, rocblas_int* result, rocblas_index_value_t<S>* workspace)
{
    return zl_amax(handle, 1, n, x, shiftx, incx, stridex, batchcount, result, workspace);
}

template <typename T, typename S>
rocblas_status  rocblas_internal_iamin_batched_template_64(rocblas_handle handle, int64_t n, const T* const* x, rocblas_stride shiftx, int64_t incx, rocblas_stride stridex, int64_t batchcount, int64_t* result, rocblas_index_64_value_t<S>* workspace)
{
    return zl_amax(handle, 1, n, x, shiftx, incx, stridex, batchcount, result, workspace);
}

template <typename T, typename S>
rocblas_status  rocblas_internal_iamin_template(rocblas_handle handle, rocblas_int n, const T* x, rocblas_stride shiftx, rocblas_int incx, rocblas_stride stridex, rocblas_int batchcount, rocblas_int* result, rocblas_index_value_t<S>* workspace)
{
    return zl_amax(handle, 1, n, x, shiftx, incx, stridex, batchcount, result, workspace);
}

template <typename T, typename S>
rocblas_status  rocblas_internal_iamin_template_64(rocblas_handle handle, int64_t n, const T* x, rocblas_stride shiftx, int64_t incx, rocblas_stride stridex, int64_t batchcount, int64_t* result, rocblas_index_64_value_t<S>* workspace)
{
    return zl_amax(handle, 1, n, x, shiftx, incx, stridex, batchcount, result, workspace);
}

template <typename API_INT, typename T, typename U>
rocblas_status  rocblas_internal_rotg_launcher(rocblas_handle handle, T a, rocblas_stride offseta, rocblas_stride stridea, T b, rocblas_stride offsetb, rocblas_stride strideb, U c, rocblas_stride offsetc, rocblas_stride stridec, T s, rocblas_stride offsets, rocblas_stride strides, API_INT batchcount)
{
    return zl_rotg(handle, a, offseta, stridea, b, offsetb, strideb, c, offsetc, stridec, s, offsets, strides, batchcount);
}

template <typename API_INT, typename T, typename U>
rocblas_status  rocblas_internal_rotg_launcher_64(rocblas_handle handle, T a, rocblas_stride offseta, rocblas_stride stridea, T b, rocblas_stride offsetb, rocblas_stride strideb, U c, rocblas_stride offsetc, rocblas_stride stridec, T s, rocblas_stride offsets, rocblas_stride strides, API_INT batchcount)
{
    return zl_rotg(handle, a, offseta, stridea, b, offsetb, strideb, c, offsetc, stridec, s, offsets, strides, batchcount);
}

template <typename API_INT, rocblas_int NB, typename Tex, typename Tx, typename Ty, typename Tc, typename Ts>
rocblas_status  rocblas_internal_rot_launcher(rocblas_handle handle, API_INT n, Tx x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, Ty y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, Tc* c, rocblas_stride cstride, Ts* s, rocblas_stride sstride, API_INT batchcount)
{
    return zlocm_rbi_rot(handle, ty<Tex>, n, op(x, offsetx, incx, stridex), op(y, offsety, incy, stridey), sc(c, cstride), sc(s, sstride), batchcount);
}

template <typename API_INT, rocblas_int NB, typename Tex, typename Tx, typename Ty, typename Tc, typename Ts>
rocblas_status  rocblas_internal_rot_launcher_64(rocblas_handle handle, API_INT n, Tx x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, Ty y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, Tc* c, rocblas_stride cstride, Ts* s, rocblas_stride sstride, API_INT batchcount)
{
    return zlocm_rbi_rot(handle, ty<Tex>, n, op(x, offsetx, incx, stridex), op(y, offsety, incy, stridey), sc(c, cstride), sc(s, sstride), batchcount);
}

template <typename API_INT, typename T, typename U>
rocblas_status  rocblas_internal_rotmg_launcher_64(rocblas_handle handle, T d1, rocblas_stride offsetd1, rocblas_stride strided1, T d2, rocblas_stride offsetd2, rocblas_stride strided2, T x1, rocblas_stride offsetx1, rocblas_stride stridex1, U y1, rocblas_stride offsety1, rocblas_stride stridey1, T param, rocblas_stride offsetparam, rocblas_stride strideparam, API_INT batchcount)
{
    return zl_rotmg(handle, d1, offsetd1, strided1, d2, offsetd2, strided2, x1, offsetx1, stridex1, y1, offsety1, stridey1, param, offsetparam, strideparam, batchcount);
}

template <typename API_INT, rocblas_int NB, bool BATCHED_OR_STRIDED, typename T, typename U>
rocblas_status  rocblas_internal_rotm_launcher(rocblas_handle handle, API_INT n, T x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, T y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, U param, rocblas_stride offsetparam, rocblas_stride strideparam, API_INT batchcount)
{
    return zl_rotm<BATCHED_OR_STRIDED>(handle, n, x, offsetx, incx, stridex, y, offsety, incy, stridey, param, offsetparam, strideparam, batchcount);
}

template <typename T, typename Ta>
rocblas_status  rocblas_internal_scal_batched_template(rocblas_handle handle, rocblas_int n, const Ta* alpha, rocblas_stride stridealpha, T* const* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, rocblas_int batchcount)
{
    return zlocm_rbi_scal(handle, ty<T>, n, sc(alpha, stridealpha), op(x, offsetx, incx, stridex), batchcount);
}

template <typename T, typename Ta>
rocblas_status  rocblas_internal_scal_batched_template_64(rocblas_handle handle, int64_t n, const Ta* alpha, rocblas_stride stridealpha, T* const* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, int64_t batchcount)
{
    return zlocm_rbi_scal(handle, ty<T>, n, sc(alpha, stridealpha), op(x, offsetx, incx, stridex), batchcount);
}

template <typename API_INT, int NB, typename T, typename Tex, typename Ta, typename Tx>
rocblas_status  rocblas_internal_scal_launcher(rocblas_handle handle, API_INT n, const Ta* alpha, rocblas_stride stridealpha, Tx x, rocblas_stride offsetx, API_INT incx, rocblas_stride stridex, API_INT batchcount)
{
    return zlocm_rbi_scal(handle, ty<Tex>, n, sc(alpha, stridealpha), op(x, offsetx, incx, stridex), batchcount);
}

template <typename API_INT, int NB, typename T, typename Tex, typename Ta, typename Tx>
rocblas_status  rocblas_internal_scal_launcher_64(rocblas_handle handle, API_INT n, const Ta* alpha, rocblas_stride stridealpha, Tx x, rocblas_stride offsetx, API_INT incx, rocblas_stride stridex, API_INT batchcount)
{
    return zlocm_rbi_scal(handle, ty<Tex>, n, sc(alpha, stridealpha), op(x, offsetx, incx, stridex), batchcount);
}

template <typename T, typename Ta>
rocblas_status  rocblas_internal_scal_template(rocblas_handle handle, rocblas_int n, const Ta* alpha, rocblas_stride stridealpha, T* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, rocblas_int batchcount)
{
    return zlocm_rbi_scal(handle, ty<T>, n, sc(alpha, stridealpha), op(x, offsetx, incx, stridex), batchcount);
}

template <typename T, typename Ta>
rocblas_status  rocblas_internal_scal_template_64(rocblas_handle handle, int64_t n, const Ta* alpha, rocblas_stride stridealpha, T* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, int64_t batchcount)
{
    return zlocm_rbi_scal(handle, ty<T>, n, sc(alpha, stridealpha), op(x, offsetx, incx, stridex), batchcount);
}

template <typename API_INT, int NB, typename T>
rocblas_status  rocblas_internal_swap_launcher_64(rocblas_handle handle, API_INT n, T x, rocblas_stride offsetx, API_INT incx, rocblas_stride stridex, T y, rocblas_stride offsety, API_INT incy, rocblas_stride stridey, API_INT batchcount)
{
    return zlocm_rbi_copy(handle, n, op(x, offsetx, incx, stridex), op(y, offsety, incy, stridey), 1, batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_symm_batched_template(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, rocblas_int m, rocblas_int n, const T* alpha, const T* const* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, const T* const* b, rocblas_stride offsetb, rocblas_int ldb, rocblas_stride strideb, const T* beta, T* const* c, rocblas_stride offsetc, rocblas_int ldc, rocblas_stride stridec, rocblas_int batchcount)
{
    return zl_symm(handle, false, side, uplo, m, n, alpha, op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), beta, op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T_>
rocblas_status  rocblas_internal_symm_batched_template_64(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, int64_t m, int64_t n, const T_* alpha, const T_* const* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, const T_* const* b, rocblas_stride offsetb, int64_t ldb, rocblas_stride strideb, const T_* beta, T_* const* c, rocblas_stride offsetc, int64_t ldc, rocblas_stride stridec, int64_t batchcount)
{
    return zl_symm(handle, false, side, uplo, m, n, alpha, op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), beta, op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_symm_template(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, rocblas_int m, rocblas_int n, const T* alpha, const T* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, const T* b, rocblas_stride offsetb, rocblas_int ldb, rocblas_stride strideb, const T* beta, T* c, rocblas_stride offsetc, rocblas_int ldc, rocblas_stride stridec, rocblas_int batchcount)
{
    return zl_symm(handle, false, side, uplo, m, n, alpha, op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), beta, op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T_>
rocblas_status  rocblas_internal_symm_template_64(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, int64_t m, int64_t n, const T_* alpha, const T_* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, const T_* b, rocblas_stride offsetb, int64_t ldb, rocblas_stride strideb, const T_* beta, T_* c, rocblas_stride offsetc, int64_t ldc, rocblas_stride stridec, int64_t batchcount)
{
    return zl_symm(handle, false, side, uplo, m, n, alpha, op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), beta, op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_symv_batched_template(rocblas_handle handle, rocblas_fill uplo, rocblas_int n, const T* alpha, rocblas_stride stridealpha, const T* const* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, const T* const* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* beta, rocblas_stride stridebeta, T* const* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, rocblas_int batchcount, T* workspace)
{
    return zlocm_rbi_symv(handle, ty<T>, 0, uplo == rocblas_fill_upper, n, sc(alpha, stridealpha), op(a, offseta, lda, stridea), op(x, offsetx, incx, stridex), sc(beta, stridebeta), op(y, offsety, incy, stridey), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_symv_template(rocblas_handle handle, rocblas_fill uplo, rocblas_int n, const T* alpha, rocblas_stride stridealpha, const T* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, const T* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* beta, rocblas_stride stridebeta, T* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, rocblas_int batchcount, T* workspace)
{
    return zlocm_rbi_symv(handle, ty<T>, 0, uplo == rocblas_fill_upper, n, sc(alpha, stridealpha), op(a, offseta, lda, stridea), op(x, offsetx, incx, stridex), sc(beta, stridebeta), op(y, offsety, incy, stridey), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_syr2_batched_template(rocblas_handle handle, rocblas_fill uplo, rocblas_int n, const T* alpha, const T* const* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* const* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, T* const* a, rocblas_int lda, rocblas_stride offseta, rocblas_stride stridea, rocblas_int batchcount)
{
    return zlocm_rbi_syr2(handle, ty<T>, 0, uplo == rocblas_fill_upper, n, sc(alpha), op(x, offsetx, incx, stridex), op(y, offsety, incy, stridey), op(a, offseta, lda, stridea), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_syr2_batched_template_64(rocblas_handle handle, rocblas_fill uplo, int64_t n, const T* alpha, const T* const* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, const T* const* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, T* const* a, int64_t lda, rocblas_stride offseta, rocblas_stride stridea, int64_t batchcount)
{
    return zlocm_rbi_syr2(handle, ty<T>, 0, uplo == rocblas_fill_upper, n, sc(alpha), op(x, offsetx, incx, stridex), op(y, offsety, incy, stridey), op(a, offseta, lda, stridea), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_syr2k_batched_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, rocblas_int n, rocblas_int k, const T* alpha, const T* const* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, const T* const* b, rocblas_stride offsetb, rocblas_int ldb, rocblas_stride strideb, const T* beta, T* const* c, rocblas_stride offsetc, rocblas_int ldc, rocblas_stride stridec, rocblas_int batchcount)
{
    return zl_rank(handle, false, true, uplo, trans, n, k, sc(alpha), op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_syr2k_batched_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, int64_t n, int64_t k, const T* alpha, const T* const* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, const T* const* b, rocblas_stride offsetb, int64_t ldb, rocblas_stride strideb, const T* beta, T* const* c, rocblas_stride offsetc, int64_t ldc, rocblas_stride stridec, int64_t batchcount)
{
    return zl_rank(handle, false, true, uplo, trans, n, k, sc(alpha), op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename API_INT, rocblas_int MIN_NB, bool BATCHED, bool TWOK, bool HERK, typename T, typename TScala, typename TScalb, typename TConstPtr, typename TPtr>
rocblas_status  rocblas_internal_syr2k_her2k_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, rocblas_int n, API_INT k, const TScala* alpha, TConstPtr a, rocblas_stride offseta, API_INT lda, rocblas_stride stridea, TConstPtr b, rocblas_stride offsetb, API_INT ldb, rocblas_stride strideb, const TScalb* beta, TPtr c, rocblas_stride offsetc, API_INT ldc, rocblas_stride stridec, rocblas_int batchcount)
{
    return zl_rank(handle, HERK, TWOK, uplo, trans, n, k, sc(alpha), op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_syr2k_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, rocblas_int n, rocblas_int k, const T* alpha, const T* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, const T* b, rocblas_stride offsetb, rocblas_int ldb, rocblas_stride strideb, const T* beta, T* c, rocblas_stride offsetc, rocblas_int ldc, rocblas_stride stridec, rocblas_int batchcount)
{
    return zl_rank(handle, false, true, uplo, trans, n, k, sc(alpha), op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_syr2k_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, int64_t n, int64_t k, const T* alpha, const T* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, const T* b, rocblas_stride offsetb, int64_t ldb, rocblas_stride strideb, const T* beta, T* c, rocblas_stride offsetc, int64_t ldc, rocblas_stride stridec, int64_t batchcount)
{
    return zl_rank(handle, false, true, uplo, trans, n, k, sc(alpha), op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename TScal, typename TConstPtr, typename TPtr>
rocblas_status  rocblas_internal_syr2_launcher_64(rocblas_handle handle, rocblas_fill uplo, int64_t n, TScal alpha, TConstPtr x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, TConstPtr y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, TPtr a, int64_t lda, rocblas_stride offseta, rocblas_stride stridea, int64_t batchcount)
{
    return zlocm_rbi_syr2(handle, ty<typename ptr<TPtr>::elem>, 0, uplo == rocblas_fill_upper, n, sc(alpha), op(x, offsetx, incx, stridex), op(y, offsety, incy, stridey), op(a, offseta, lda, stridea), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_syr2_template(rocblas_handle handle, rocblas_fill uplo, rocblas_int n, const T* alpha, const T* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, const T* y, rocblas_stride offsety, rocblas_int incy, rocblas_stride stridey, T* a, rocblas_int lda, rocblas_stride offseta, rocblas_stride stridea, rocblas_int batchcount)
{
    return zlocm_rbi_syr2(handle, ty<T>, 0, uplo == rocblas_fill_upper, n, sc(alpha), op(x, offsetx, incx, stridex), op(y, offsety, incy, stridey), op(a, offseta, lda, stridea), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_syr2_template_64(rocblas_handle handle, rocblas_fill uplo, int64_t n, const T* alpha, const T* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, const T* y, rocblas_stride offsety, int64_t incy, rocblas_stride stridey, T* a, int64_t lda, rocblas_stride offseta, rocblas_stride stridea, int64_t batchcount)
{
    return zlocm_rbi_syr2(handle, ty<T>, 0, uplo == rocblas_fill_upper, n, sc(alpha), op(x, offsetx, incx, stridex), op(y, offsety, incy, stridey), op(a, offseta, lda, stridea), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_syrk_batched_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transa, rocblas_int n, rocblas_int k, const T* alpha, const T* const* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, const T* beta, T* const* c, rocblas_stride offsetc, rocblas_int ldc, rocblas_stride stridec, rocblas_int batchcount)
{
    return zl_rank(handle, false, false, uplo, transa, n, k, sc(alpha), op(a, offseta, lda, stridea), op(a, offseta, lda, stridea), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_syrk_batched_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transa, int64_t n, int64_t k, const T* alpha, const T* const* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, const T* beta, T* const* c, rocblas_stride offsetc, int64_t ldc, rocblas_stride stridec, int64_t batchcount)
{
    return zl_rank(handle, false, false, uplo, transa, n, k, sc(alpha), op(a, offseta, lda, stridea), op(a, offseta, lda, stridea), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename Tex, typename Ta, typename T>
rocblas_status  rocblas_internal_syrk_ex_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transa, rocblas_int n, rocblas_int k, const Tex* alpha, const Ta* a, rocblas_datatype atype, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, const Tex* beta, T* c, rocblas_datatype ctype, rocblas_stride offsetc, rocblas_int ldc, rocblas_stride stridec, rocblas_datatype computetype, rocblas_int batchcount)
{
    return zlocm_rbi_gemm_shaped(handle, ty<Tex>, tr(transa), transa == rocblas_operation_none ? 1 : 0, n, n, k, sc(alpha), op(a, offseta, lda, stridea), Shape{}, op(a, offseta, lda, stridea), Shape{}, sc(beta), op(c, offsetc, ldc, stridec), uplo == rocblas_fill_upper ? 1 : 2, 0, batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_syrk_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transa, rocblas_int n, rocblas_int k, const T* alpha, const T* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, const T* beta, T* c, rocblas_stride offsetc, rocblas_int ldc, rocblas_stride stridec, rocblas_int batchcount)
{
    return zl_rank(handle, false, false, uplo, transa, n, k, sc(alpha), op(a, offseta, lda, stridea), op(a, offseta, lda, stridea), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_syrk_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transa, int64_t n, int64_t k, const T* alpha, const T* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, const T* beta, T* c, rocblas_stride offsetc, int64_t ldc, rocblas_stride stridec, int64_t batchcount)
{
    return zl_rank(handle, false, false, uplo, transa, n, k, sc(alpha), op(a, offseta, lda, stridea), op(a, offseta, lda, stridea), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_syrkx_batched_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, rocblas_int n, rocblas_int k, const T* alpha, const T* const* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, const T* const* b, rocblas_stride offsetb, rocblas_int ldb, rocblas_stride strideb, const T* beta, T* const* c, rocblas_stride offsetc, rocblas_int ldc, rocblas_stride stridec, rocblas_int batchcount)
{
    return zl_rank(handle, false, false, uplo, trans, n, k, sc(alpha), op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_syrkx_batched_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, int64_t n, int64_t k, const T* alpha, const T* const* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, const T* const* b, rocblas_stride offsetb, int64_t ldb, rocblas_stride strideb, const T* beta, T* const* c, rocblas_stride offsetc, int64_t ldc, rocblas_stride stridec, int64_t batchcount)
{
    return zl_rank(handle, false, false, uplo, trans, n, k, sc(alpha), op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_syrkx_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, rocblas_int n, rocblas_int k, const T* alpha, const T* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, const T* b, rocblas_stride offsetb, rocblas_int ldb, rocblas_stride strideb, const T* beta, T* c, rocblas_stride offsetc, rocblas_int ldc, rocblas_stride stridec, rocblas_int batchcount)
{
    return zl_rank(handle, false, false, uplo, trans, n, k, sc(alpha), op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_syrkx_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation trans, int64_t n, int64_t k, const T* alpha, const T* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, const T* b, rocblas_stride offsetb, int64_t ldb, rocblas_stride strideb, const T* beta, T* c, rocblas_stride offsetc, int64_t ldc, rocblas_stride stridec, int64_t batchcount)
{
    return zl_rank(handle, false, false, uplo, trans, n, k, sc(alpha), op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), sc(beta), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T, typename U, typename V, typename W>
rocblas_status  rocblas_internal_syr_launcher(rocblas_handle handle, rocblas_fill uplo, rocblas_int n, U alpha, rocblas_stride stridealpha, V x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, W a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, rocblas_int batchcount)
{
    return zlocm_rbi_syr2(handle, ty<T>, 0, uplo == rocblas_fill_upper, n, sc(alpha, stridealpha), op(x, offsetx, incx, stridex), Op{}, op(a, offseta, lda, stridea), batchcount);
}

template <typename T, typename U, typename V, typename W>
rocblas_status  rocblas_internal_syr_template(rocblas_handle handle, rocblas_fill uplo, rocblas_int n, U alpha, rocblas_stride stridealpha, V x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, W a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, rocblas_int batchcount)
{
    return zlocm_rbi_syr2(handle, ty<T>, 0, uplo == rocblas_fill_upper, n, sc(alpha, stridealpha), op(x, offsetx, incx, stridex), Op{}, op(a, offseta, lda, stridea), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_trmm_batched_template(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, rocblas_operation transa, rocblas_diagonal diag, rocblas_int m, rocblas_int n, const T* alpha, rocblas_stride stridealpha, const T* const* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, const T* const* b, rocblas_stride offsetb, rocblas_int ldb, rocblas_stride strideb, T* const* c, rocblas_stride offsetc, rocblas_int ldc, rocblas_stride stridec, rocblas_int batchcount)
{
    return zlocm_rbi_trmm(handle, ty<T>, side == rocblas_side_left, uplo == rocblas_fill_upper, tr(transa), diag == rocblas_diagonal_unit, m, n, sc(alpha, stridealpha), op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_trmm_batched_template_64(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, rocblas_operation transa, rocblas_diagonal diag, int64_t m, int64_t n, const T* alpha, rocblas_stride stridealpha, const T* const* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, const T* const* b, rocblas_stride offsetb, int64_t ldb, rocblas_stride strideb, T* const* c, rocblas_stride offsetc, int64_t ldc, rocblas_stride stridec, int64_t batchcount)
{
    return zlocm_rbi_trmm(handle, ty<T>, side == rocblas_side_left, uplo == rocblas_fill_upper, tr(transa), diag == rocblas_diagonal_unit, m, n, sc(alpha, stridealpha), op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_trmm_template(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, rocblas_operation transa, rocblas_diagonal diag, rocblas_int m, rocblas_int n, const T* alpha, rocblas_stride stridealpha, const T* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, const T* b, rocblas_stride offsetb, rocblas_int ldb, rocblas_stride strideb, T* c, rocblas_stride offsetc, rocblas_int ldc, rocblas_stride stridec, rocblas_int batchcount)
{
    return zlocm_rbi_trmm(handle, ty<T>, side == rocblas_side_left, uplo == rocblas_fill_upper, tr(transa), diag == rocblas_diagonal_unit, m, n, sc(alpha, stridealpha), op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_trmm_template_64(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, rocblas_operation transa, rocblas_diagonal diag, int64_t m, int64_t n, const T* alpha, rocblas_stride stridealpha, const T* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, const T* b, rocblas_stride offsetb, int64_t ldb, rocblas_stride strideb, T* c, rocblas_stride offsetc, int64_t ldc, rocblas_stride stridec, int64_t batchcount)
{
    return zlocm_rbi_trmm(handle, ty<T>, side == rocblas_side_left, uplo == rocblas_fill_upper, tr(transa), diag == rocblas_diagonal_unit, m, n, sc(alpha, stridealpha), op(a, offseta, lda, stridea), op(b, offsetb, ldb, strideb), op(c, offsetc, ldc, stridec), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_trmv_batched_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transa, rocblas_diagonal diag, rocblas_int n, const T* const* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, T* const* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, T* workspace, rocblas_stride stridew, rocblas_int batchcount)
{
    return zlocm_rbi_trmv(handle, ty<T>, uplo == rocblas_fill_upper, tr(transa), diag == rocblas_diagonal_unit, n, op(a, offseta, lda, stridea), op(x, offsetx, incx, stridex), workspace, stridew, batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_trmv_batched_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transa, rocblas_diagonal diag, int64_t n, const T* const* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, T* const* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, T* workspace, rocblas_stride stridew, int64_t batchcount)
{
    return zlocm_rbi_trmv(handle, ty<T>, uplo == rocblas_fill_upper, tr(transa), diag == rocblas_diagonal_unit, n, op(a, offseta, lda, stridea), op(x, offsetx, incx, stridex), workspace, stridew, batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_trmv_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transa, rocblas_diagonal diag, rocblas_int n, const T* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, T* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, T* workspace, rocblas_stride stridew, rocblas_int batchcount)
{
    return zlocm_rbi_trmv(handle, ty<T>, uplo == rocblas_fill_upper, tr(transa), diag == rocblas_diagonal_unit, n, op(a, offseta, lda, stridea), op(x, offsetx, incx, stridex), workspace, stridew, batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_trmv_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transa, rocblas_diagonal diag, int64_t n, const T* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, T* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, T* workspace, rocblas_stride stridew, int64_t batchcount)
{
    return zlocm_rbi_trmv(handle, ty<T>, uplo == rocblas_fill_upper, tr(transa), diag == rocblas_diagonal_unit, n, op(a, offseta, lda, stridea), op(x, offsetx, incx, stridex), workspace, stridew, batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_trsm_batched_template(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, rocblas_operation transa, rocblas_diagonal diag, rocblas_int m, rocblas_int n, const T* alpha, const T* const* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, T* const* b, rocblas_stride offsetb, rocblas_int ldb, rocblas_stride strideb, rocblas_int batchcount, bool optimalmem, void* wxtemp, void* wxtemparr, void* inva, void* invaarr, const T* const* suppliedinva, rocblas_int suppliedinvasize, rocblas_stride offsetinva, rocblas_stride strideinva)
{
    return zl_trsm<T>(handle, false, side, uplo, transa, diag, m, n, alpha, a, offseta, lda, stridea, b, offsetb, ldb, strideb, batchcount, optimalmem, wxtemp, inva, suppliedinva, suppliedinvasize, offsetinva, strideinva);
}

template <typename T>
rocblas_status  rocblas_internal_trsm_batched_template_64(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, rocblas_operation transa, rocblas_diagonal diag, int64_t m, int64_t n, const T* alpha, const T* const* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, T* const* b, rocblas_stride offsetb, int64_t ldb, rocblas_stride strideb, int64_t batchcount, bool optimalmem, void* wxtemp, void* wxtemparr, void* inva, void* invaarr, const T* const* suppliedinva, int64_t suppliedinvasize, rocblas_stride offsetinva, rocblas_stride strideinva)
{
    return zl_trsm<T>(handle, true, side, uplo, transa, diag, m, n, alpha, a, offseta, lda, stridea, b, offsetb, ldb, strideb, batchcount, optimalmem, wxtemp, inva, suppliedinva, suppliedinvasize, offsetinva, strideinva);
}

template <typename T>
rocblas_status  rocblas_internal_trsm_template(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, rocblas_operation transa, rocblas_diagonal diag, rocblas_int m, rocblas_int n, const T* alpha, const T* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, T* b, rocblas_stride offsetb, rocblas_int ldb, rocblas_stride strideb, rocblas_int batchcount, bool optimalmem, void* wxtemp, void* wxtemparr, void* inva, void* invaarr, const T* suppliedinva, rocblas_int suppliedinvasize, rocblas_stride offsetinva, rocblas_stride strideinva)
{
    return zl_trsm<T>(handle, false, side, uplo, transa, diag, m, n, alpha, a, offseta, lda, stridea, b, offsetb, ldb, strideb, batchcount, optimalmem, wxtemp, inva, suppliedinva, suppliedinvasize, offsetinva, strideinva);
}

template <typename T>
rocblas_status  rocblas_internal_trsm_template_64(rocblas_handle handle, rocblas_side side, rocblas_fill uplo, rocblas_operation transa, rocblas_diagonal diag, int64_t m, int64_t n, const T* alpha, const T* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, T* b, rocblas_stride offsetb, int64_t ldb, rocblas_stride strideb, int64_t batchcount, bool optimalmem, void* wxtemp, void* wxtemparr, void* inva, void* invaarr, const T* suppliedinva, int64_t suppliedinvasize, rocblas_stride offsetinva, rocblas_stride strideinva)
{
    return zl_trsm<T>(handle, true, side, uplo, transa, diag, m, n, alpha, a, offseta, lda, stridea, b, offsetb, ldb, strideb, batchcount, optimalmem, wxtemp, inva, suppliedinva, suppliedinvasize, offsetinva, strideinva);
}

template <typename T>
rocblas_status  rocblas_internal_trsv_batched_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transa, rocblas_diagonal diag, rocblas_int n, const T* const* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, T* const* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, rocblas_int batchcount, rocblas_int* wcompletedsec)
{
    return zlocm_rbi_trsv(handle, ty<T>, uplo == rocblas_fill_upper, tr(transa), diag == rocblas_diagonal_unit, n, op(a, offseta, lda, stridea), op(x, offsetx, incx, stridex), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_trsv_batched_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transa, rocblas_diagonal diag, int64_t n, const T* const* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, T* const* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, int64_t batchcount, rocblas_int* wcompletedsec)
{
    return zlocm_rbi_trsv(handle, ty<T>, uplo == rocblas_fill_upper, tr(transa), diag == rocblas_diagonal_unit, n, op(a, offseta, lda, stridea), op(x, offsetx, incx, stridex), batchcount);
}

template <rocblas_int BLOCK, bool BATCHED, typename T, typename U, typename V>
rocblas_status  rocblas_internal_trsv_inverse_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transa, rocblas_diagonal diag, rocblas_int m, U a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, V b, rocblas_stride offsetb, rocblas_int incx, rocblas_stride strideb, rocblas_int batchcount, void* xtemp, void* xtemparr, void* inva, void* invaarr, U suppliedinva, rocblas_int suppliedinvasize, rocblas_stride offsetinva, rocblas_stride strideinva)
{
    return zlocm_rbi_trsv(handle, ty<T>, uplo == rocblas_fill_upper, tr(transa), diag == rocblas_diagonal_unit, m, op(a, offseta, lda, stridea), op(b, offsetb, incx, strideb), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_trsv_template(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transa, rocblas_diagonal diag, rocblas_int n, const T* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, T* x, rocblas_stride offsetx, rocblas_int incx, rocblas_stride stridex, rocblas_int batchcount, rocblas_int* wcompletedsec)
{
    return zlocm_rbi_trsv(handle, ty<T>, uplo == rocblas_fill_upper, tr(transa), diag == rocblas_diagonal_unit, n, op(a, offseta, lda, stridea), op(x, offsetx, incx, stridex), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_trsv_template_64(rocblas_handle handle, rocblas_fill uplo, rocblas_operation transa, rocblas_diagonal diag, int64_t n, const T* a, rocblas_stride offseta, int64_t lda, rocblas_stride stridea, T* x, rocblas_stride offsetx, int64_t incx, rocblas_stride stridex, int64_t batchcount, rocblas_int* wcompletedsec)
{
    return zlocm_rbi_trsv(handle, ty<T>, uplo == rocblas_fill_upper, tr(transa), diag == rocblas_diagonal_unit, n, op(a, offseta, lda, stridea), op(x, offsetx, incx, stridex), batchcount);
}

template <typename T>
rocblas_status  rocblas_internal_trtri_batched_template(rocblas_handle handle, rocblas_fill uplo, rocblas_diagonal diag, rocblas_int n, const T* const* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, rocblas_stride substridea, T* const* inva, rocblas_stride offsetinva, rocblas_int ldinva, rocblas_stride strideinva, rocblas_stride substrideinva, rocblas_int batchcount, rocblas_int subbatchcount, T* const* wctmp)
{
    return zl_trtri(handle, uplo, diag, n, a, offseta, lda, stridea, substridea, inva, offsetinva, ldinva, strideinva, substrideinva, batchcount, subbatchcount, wctmp);
}

template <typename T>
rocblas_status  rocblas_internal_trtri_template(rocblas_handle handle, rocblas_fill uplo, rocblas_diagonal diag, rocblas_int n, const T* a, rocblas_stride offseta, rocblas_int lda, rocblas_stride stridea, rocblas_stride substridea, T* inva, rocblas_stride offsetinva, rocblas_int ldinva, rocblas_stride strideinva, rocblas_stride substrideinva, rocblas_int batchcount, rocblas_int subbatchcount, T* wctmp)
{
    return zl_trtri(handle, uplo, diag, n, a, offseta, lda, stridea, substridea, inva, offsetinva, ldinva, strideinva, substrideinva, batchcount, subbatchcount, wctmp);
}
