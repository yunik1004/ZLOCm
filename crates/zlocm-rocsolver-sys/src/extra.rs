// rocSOLVER functions librocsolver exports that its headers do not declare (hipSOLVER calls them), with the
// signatures of their definitions in rocSOLVER's source (library/src/lapack, library/src/auxiliary). Written by hand.

unsafe extern "C" {
    pub fn rocsolver_sgesvdx_notransv_strided_batched(
        handle: rocblas_handle,
        left_svect: rocblas_svect,
        right_svect: rocblas_svect,
        srange: rocblas_srange,
        m: rocblas_int,
        n: rocblas_int,
        A: *mut f32,
        lda: rocblas_int,
        strideA: rocblas_stride,
        vl: f32,
        vu: f32,
        il: rocblas_int,
        iu: rocblas_int,
        nsv: *mut rocblas_int,
        S: *mut f32,
        strideS: rocblas_stride,
        U: *mut f32,
        ldu: rocblas_int,
        strideU: rocblas_stride,
        V: *mut f32,
        ldv: rocblas_int,
        strideV: rocblas_stride,
        ifail: *mut rocblas_int,
        strideF: rocblas_stride,
        info: *mut rocblas_int,
        batch_count: rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_dgesvdx_notransv_strided_batched(
        handle: rocblas_handle,
        left_svect: rocblas_svect,
        right_svect: rocblas_svect,
        srange: rocblas_srange,
        m: rocblas_int,
        n: rocblas_int,
        A: *mut f64,
        lda: rocblas_int,
        strideA: rocblas_stride,
        vl: f64,
        vu: f64,
        il: rocblas_int,
        iu: rocblas_int,
        nsv: *mut rocblas_int,
        S: *mut f64,
        strideS: rocblas_stride,
        U: *mut f64,
        ldu: rocblas_int,
        strideU: rocblas_stride,
        V: *mut f64,
        ldv: rocblas_int,
        strideV: rocblas_stride,
        ifail: *mut rocblas_int,
        strideF: rocblas_stride,
        info: *mut rocblas_int,
        batch_count: rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_cgesvdx_notransv_strided_batched(
        handle: rocblas_handle,
        left_svect: rocblas_svect,
        right_svect: rocblas_svect,
        srange: rocblas_srange,
        m: rocblas_int,
        n: rocblas_int,
        A: *mut rocblas_float_complex,
        lda: rocblas_int,
        strideA: rocblas_stride,
        vl: f32,
        vu: f32,
        il: rocblas_int,
        iu: rocblas_int,
        nsv: *mut rocblas_int,
        S: *mut f32,
        strideS: rocblas_stride,
        U: *mut rocblas_float_complex,
        ldu: rocblas_int,
        strideU: rocblas_stride,
        V: *mut rocblas_float_complex,
        ldv: rocblas_int,
        strideV: rocblas_stride,
        ifail: *mut rocblas_int,
        strideF: rocblas_stride,
        info: *mut rocblas_int,
        batch_count: rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_zgesvdx_notransv_strided_batched(
        handle: rocblas_handle,
        left_svect: rocblas_svect,
        right_svect: rocblas_svect,
        srange: rocblas_srange,
        m: rocblas_int,
        n: rocblas_int,
        A: *mut rocblas_double_complex,
        lda: rocblas_int,
        strideA: rocblas_stride,
        vl: f64,
        vu: f64,
        il: rocblas_int,
        iu: rocblas_int,
        nsv: *mut rocblas_int,
        S: *mut f64,
        strideS: rocblas_stride,
        U: *mut rocblas_double_complex,
        ldu: rocblas_int,
        strideU: rocblas_stride,
        V: *mut rocblas_double_complex,
        ldv: rocblas_int,
        strideV: rocblas_stride,
        ifail: *mut rocblas_int,
        strideF: rocblas_stride,
        info: *mut rocblas_int,
        batch_count: rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_ssygvdx_inplace(
        handle: rocblas_handle,
        itype: rocblas_eform,
        evect: rocblas_evect,
        erange: rocblas_erange,
        uplo: rocblas_fill,
        n: rocblas_int,
        A: *mut f32,
        lda: rocblas_int,
        B: *mut f32,
        ldb: rocblas_int,
        vl: f32,
        vu: f32,
        il: rocblas_int,
        iu: rocblas_int,
        abstol: f32,
        h_nev: *mut rocblas_int,
        W: *mut f32,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_dsygvdx_inplace(
        handle: rocblas_handle,
        itype: rocblas_eform,
        evect: rocblas_evect,
        erange: rocblas_erange,
        uplo: rocblas_fill,
        n: rocblas_int,
        A: *mut f64,
        lda: rocblas_int,
        B: *mut f64,
        ldb: rocblas_int,
        vl: f64,
        vu: f64,
        il: rocblas_int,
        iu: rocblas_int,
        abstol: f64,
        h_nev: *mut rocblas_int,
        W: *mut f64,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_chegvdx_inplace(
        handle: rocblas_handle,
        itype: rocblas_eform,
        evect: rocblas_evect,
        erange: rocblas_erange,
        uplo: rocblas_fill,
        n: rocblas_int,
        A: *mut rocblas_float_complex,
        lda: rocblas_int,
        B: *mut rocblas_float_complex,
        ldb: rocblas_int,
        vl: f32,
        vu: f32,
        il: rocblas_int,
        iu: rocblas_int,
        abstol: f32,
        h_nev: *mut rocblas_int,
        W: *mut f32,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_zhegvdx_inplace(
        handle: rocblas_handle,
        itype: rocblas_eform,
        evect: rocblas_evect,
        erange: rocblas_erange,
        uplo: rocblas_fill,
        n: rocblas_int,
        A: *mut rocblas_double_complex,
        lda: rocblas_int,
        B: *mut rocblas_double_complex,
        ldb: rocblas_int,
        vl: f64,
        vu: f64,
        il: rocblas_int,
        iu: rocblas_int,
        abstol: f64,
        h_nev: *mut rocblas_int,
        W: *mut f64,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_sgesv_outofplace(
        handle: rocblas_handle,
        n: rocblas_int,
        nrhs: rocblas_int,
        A: *mut f32,
        lda: rocblas_int,
        ipiv: *mut rocblas_int,
        B: *mut f32,
        ldb: rocblas_int,
        X: *mut f32,
        ldx: rocblas_int,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_dgesv_outofplace(
        handle: rocblas_handle,
        n: rocblas_int,
        nrhs: rocblas_int,
        A: *mut f64,
        lda: rocblas_int,
        ipiv: *mut rocblas_int,
        B: *mut f64,
        ldb: rocblas_int,
        X: *mut f64,
        ldx: rocblas_int,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_cgesv_outofplace(
        handle: rocblas_handle,
        n: rocblas_int,
        nrhs: rocblas_int,
        A: *mut rocblas_float_complex,
        lda: rocblas_int,
        ipiv: *mut rocblas_int,
        B: *mut rocblas_float_complex,
        ldb: rocblas_int,
        X: *mut rocblas_float_complex,
        ldx: rocblas_int,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_zgesv_outofplace(
        handle: rocblas_handle,
        n: rocblas_int,
        nrhs: rocblas_int,
        A: *mut rocblas_double_complex,
        lda: rocblas_int,
        ipiv: *mut rocblas_int,
        B: *mut rocblas_double_complex,
        ldb: rocblas_int,
        X: *mut rocblas_double_complex,
        ldx: rocblas_int,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_ssyevdx_inplace(
        handle: rocblas_handle,
        evect: rocblas_evect,
        erange: rocblas_erange,
        uplo: rocblas_fill,
        n: rocblas_int,
        A: *mut f32,
        lda: rocblas_int,
        vl: f32,
        vu: f32,
        il: rocblas_int,
        iu: rocblas_int,
        abstol: f32,
        h_nev: *mut rocblas_int,
        W: *mut f32,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_dsyevdx_inplace(
        handle: rocblas_handle,
        evect: rocblas_evect,
        erange: rocblas_erange,
        uplo: rocblas_fill,
        n: rocblas_int,
        A: *mut f64,
        lda: rocblas_int,
        vl: f64,
        vu: f64,
        il: rocblas_int,
        iu: rocblas_int,
        abstol: f64,
        h_nev: *mut rocblas_int,
        W: *mut f64,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_cheevdx_inplace(
        handle: rocblas_handle,
        evect: rocblas_evect,
        erange: rocblas_erange,
        uplo: rocblas_fill,
        n: rocblas_int,
        A: *mut rocblas_float_complex,
        lda: rocblas_int,
        vl: f32,
        vu: f32,
        il: rocblas_int,
        iu: rocblas_int,
        abstol: f32,
        h_nev: *mut rocblas_int,
        W: *mut f32,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_zheevdx_inplace(
        handle: rocblas_handle,
        evect: rocblas_evect,
        erange: rocblas_erange,
        uplo: rocblas_fill,
        n: rocblas_int,
        A: *mut rocblas_double_complex,
        lda: rocblas_int,
        vl: f64,
        vu: f64,
        il: rocblas_int,
        iu: rocblas_int,
        abstol: f64,
        h_nev: *mut rocblas_int,
        W: *mut f64,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_sgetrf_info32(
        handle: rocblas_handle,
        m: i64,
        n: i64,
        A: *mut f32,
        lda: i64,
        ipiv: *mut i64,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_dgetrf_info32(
        handle: rocblas_handle,
        m: i64,
        n: i64,
        A: *mut f64,
        lda: i64,
        ipiv: *mut i64,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_cgetrf_info32(
        handle: rocblas_handle,
        m: i64,
        n: i64,
        A: *mut rocblas_float_complex,
        lda: i64,
        ipiv: *mut i64,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_zgetrf_info32(
        handle: rocblas_handle,
        m: i64,
        n: i64,
        A: *mut rocblas_double_complex,
        lda: i64,
        ipiv: *mut i64,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_sgetrf_npvt_info32(
        handle: rocblas_handle,
        m: i64,
        n: i64,
        A: *mut f32,
        lda: i64,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_dgetrf_npvt_info32(
        handle: rocblas_handle,
        m: i64,
        n: i64,
        A: *mut f64,
        lda: i64,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_cgetrf_npvt_info32(
        handle: rocblas_handle,
        m: i64,
        n: i64,
        A: *mut rocblas_float_complex,
        lda: i64,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_zgetrf_npvt_info32(
        handle: rocblas_handle,
        m: i64,
        n: i64,
        A: *mut rocblas_double_complex,
        lda: i64,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_sgeqrf_ptr_batched(
        handle: rocblas_handle,
        m: rocblas_int,
        n: rocblas_int,
        A: *const *mut f32,
        lda: rocblas_int,
        ipiv: *const *mut f32,
        batch_count: rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_dgeqrf_ptr_batched(
        handle: rocblas_handle,
        m: rocblas_int,
        n: rocblas_int,
        A: *const *mut f64,
        lda: rocblas_int,
        ipiv: *const *mut f64,
        batch_count: rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_cgeqrf_ptr_batched(
        handle: rocblas_handle,
        m: rocblas_int,
        n: rocblas_int,
        A: *const *mut rocblas_float_complex,
        lda: rocblas_int,
        ipiv: *const *mut rocblas_float_complex,
        batch_count: rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_zgeqrf_ptr_batched(
        handle: rocblas_handle,
        m: rocblas_int,
        n: rocblas_int,
        A: *const *mut rocblas_double_complex,
        lda: rocblas_int,
        ipiv: *const *mut rocblas_double_complex,
        batch_count: rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_sgesvdj_notransv(
        handle: rocblas_handle,
        left_svect: rocblas_svect,
        right_svect: rocblas_svect,
        m: rocblas_int,
        n: rocblas_int,
        A: *mut f32,
        lda: rocblas_int,
        abstol: f32,
        residual: *mut f32,
        max_sweeps: rocblas_int,
        n_sweeps: *mut rocblas_int,
        S: *mut f32,
        U: *mut f32,
        ldu: rocblas_int,
        V: *mut f32,
        ldv: rocblas_int,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_dgesvdj_notransv(
        handle: rocblas_handle,
        left_svect: rocblas_svect,
        right_svect: rocblas_svect,
        m: rocblas_int,
        n: rocblas_int,
        A: *mut f64,
        lda: rocblas_int,
        abstol: f64,
        residual: *mut f64,
        max_sweeps: rocblas_int,
        n_sweeps: *mut rocblas_int,
        S: *mut f64,
        U: *mut f64,
        ldu: rocblas_int,
        V: *mut f64,
        ldv: rocblas_int,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_cgesvdj_notransv(
        handle: rocblas_handle,
        left_svect: rocblas_svect,
        right_svect: rocblas_svect,
        m: rocblas_int,
        n: rocblas_int,
        A: *mut rocblas_float_complex,
        lda: rocblas_int,
        abstol: f32,
        residual: *mut f32,
        max_sweeps: rocblas_int,
        n_sweeps: *mut rocblas_int,
        S: *mut f32,
        U: *mut rocblas_float_complex,
        ldu: rocblas_int,
        V: *mut rocblas_float_complex,
        ldv: rocblas_int,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_zgesvdj_notransv(
        handle: rocblas_handle,
        left_svect: rocblas_svect,
        right_svect: rocblas_svect,
        m: rocblas_int,
        n: rocblas_int,
        A: *mut rocblas_double_complex,
        lda: rocblas_int,
        abstol: f64,
        residual: *mut f64,
        max_sweeps: rocblas_int,
        n_sweeps: *mut rocblas_int,
        S: *mut f64,
        U: *mut rocblas_double_complex,
        ldu: rocblas_int,
        V: *mut rocblas_double_complex,
        ldv: rocblas_int,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_spotrf_info32(
        handle: rocblas_handle,
        uplo: rocblas_fill,
        n: i64,
        A: *mut f32,
        lda: i64,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_dpotrf_info32(
        handle: rocblas_handle,
        uplo: rocblas_fill,
        n: i64,
        A: *mut f64,
        lda: i64,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_cpotrf_info32(
        handle: rocblas_handle,
        uplo: rocblas_fill,
        n: i64,
        A: *mut rocblas_float_complex,
        lda: i64,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_zpotrf_info32(
        handle: rocblas_handle,
        uplo: rocblas_fill,
        n: i64,
        A: *mut rocblas_double_complex,
        lda: i64,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_sgels_outofplace(
        handle: rocblas_handle,
        trans: rocblas_operation,
        m: rocblas_int,
        n: rocblas_int,
        nrhs: rocblas_int,
        A: *mut f32,
        lda: rocblas_int,
        B: *mut f32,
        ldb: rocblas_int,
        X: *mut f32,
        ldx: rocblas_int,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_dgels_outofplace(
        handle: rocblas_handle,
        trans: rocblas_operation,
        m: rocblas_int,
        n: rocblas_int,
        nrhs: rocblas_int,
        A: *mut f64,
        lda: rocblas_int,
        B: *mut f64,
        ldb: rocblas_int,
        X: *mut f64,
        ldx: rocblas_int,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_cgels_outofplace(
        handle: rocblas_handle,
        trans: rocblas_operation,
        m: rocblas_int,
        n: rocblas_int,
        nrhs: rocblas_int,
        A: *mut rocblas_float_complex,
        lda: rocblas_int,
        B: *mut rocblas_float_complex,
        ldb: rocblas_int,
        X: *mut rocblas_float_complex,
        ldx: rocblas_int,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_zgels_outofplace(
        handle: rocblas_handle,
        trans: rocblas_operation,
        m: rocblas_int,
        n: rocblas_int,
        nrhs: rocblas_int,
        A: *mut rocblas_double_complex,
        lda: rocblas_int,
        B: *mut rocblas_double_complex,
        ldb: rocblas_int,
        X: *mut rocblas_double_complex,
        ldx: rocblas_int,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_sgesvdj_notransv_strided_batched(
        handle: rocblas_handle,
        left_svect: rocblas_svect,
        right_svect: rocblas_svect,
        m: rocblas_int,
        n: rocblas_int,
        A: *mut f32,
        lda: rocblas_int,
        strideA: rocblas_stride,
        abstol: f32,
        residual: *mut f32,
        max_sweeps: rocblas_int,
        n_sweeps: *mut rocblas_int,
        S: *mut f32,
        strideS: rocblas_stride,
        U: *mut f32,
        ldu: rocblas_int,
        strideU: rocblas_stride,
        V: *mut f32,
        ldv: rocblas_int,
        strideV: rocblas_stride,
        info: *mut rocblas_int,
        batch_count: rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_dgesvdj_notransv_strided_batched(
        handle: rocblas_handle,
        left_svect: rocblas_svect,
        right_svect: rocblas_svect,
        m: rocblas_int,
        n: rocblas_int,
        A: *mut f64,
        lda: rocblas_int,
        strideA: rocblas_stride,
        abstol: f64,
        residual: *mut f64,
        max_sweeps: rocblas_int,
        n_sweeps: *mut rocblas_int,
        S: *mut f64,
        strideS: rocblas_stride,
        U: *mut f64,
        ldu: rocblas_int,
        strideU: rocblas_stride,
        V: *mut f64,
        ldv: rocblas_int,
        strideV: rocblas_stride,
        info: *mut rocblas_int,
        batch_count: rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_cgesvdj_notransv_strided_batched(
        handle: rocblas_handle,
        left_svect: rocblas_svect,
        right_svect: rocblas_svect,
        m: rocblas_int,
        n: rocblas_int,
        A: *mut rocblas_float_complex,
        lda: rocblas_int,
        strideA: rocblas_stride,
        abstol: f32,
        residual: *mut f32,
        max_sweeps: rocblas_int,
        n_sweeps: *mut rocblas_int,
        S: *mut f32,
        strideS: rocblas_stride,
        U: *mut rocblas_float_complex,
        ldu: rocblas_int,
        strideU: rocblas_stride,
        V: *mut rocblas_float_complex,
        ldv: rocblas_int,
        strideV: rocblas_stride,
        info: *mut rocblas_int,
        batch_count: rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_zgesvdj_notransv_strided_batched(
        handle: rocblas_handle,
        left_svect: rocblas_svect,
        right_svect: rocblas_svect,
        m: rocblas_int,
        n: rocblas_int,
        A: *mut rocblas_double_complex,
        lda: rocblas_int,
        strideA: rocblas_stride,
        abstol: f64,
        residual: *mut f64,
        max_sweeps: rocblas_int,
        n_sweeps: *mut rocblas_int,
        S: *mut f64,
        strideS: rocblas_stride,
        U: *mut rocblas_double_complex,
        ldu: rocblas_int,
        strideU: rocblas_stride,
        V: *mut rocblas_double_complex,
        ldv: rocblas_int,
        strideV: rocblas_stride,
        info: *mut rocblas_int,
        batch_count: rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_sstedcx(
        handle: rocblas_handle,
        evect: rocblas_evect,
        erange: rocblas_erange,
        n: rocblas_int,
        vl: f32,
        vu: f32,
        il: rocblas_int,
        iu: rocblas_int,
        D: *mut f32,
        E: *mut f32,
        nev: *mut rocblas_int,
        W: *mut f32,
        C: *mut f32,
        ldc: rocblas_int,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_dstedcx(
        handle: rocblas_handle,
        evect: rocblas_evect,
        erange: rocblas_erange,
        n: rocblas_int,
        vl: f64,
        vu: f64,
        il: rocblas_int,
        iu: rocblas_int,
        D: *mut f64,
        E: *mut f64,
        nev: *mut rocblas_int,
        W: *mut f64,
        C: *mut f64,
        ldc: rocblas_int,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_cstedcx(
        handle: rocblas_handle,
        evect: rocblas_evect,
        erange: rocblas_erange,
        n: rocblas_int,
        vl: f32,
        vu: f32,
        il: rocblas_int,
        iu: rocblas_int,
        D: *mut f32,
        E: *mut f32,
        nev: *mut rocblas_int,
        W: *mut f32,
        C: *mut rocblas_float_complex,
        ldc: rocblas_int,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_zstedcx(
        handle: rocblas_handle,
        evect: rocblas_evect,
        erange: rocblas_erange,
        n: rocblas_int,
        vl: f64,
        vu: f64,
        il: rocblas_int,
        iu: rocblas_int,
        D: *mut f64,
        E: *mut f64,
        nev: *mut rocblas_int,
        W: *mut f64,
        C: *mut rocblas_double_complex,
        ldc: rocblas_int,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_sstedcj(
        handle: rocblas_handle,
        evect: rocblas_evect,
        n: rocblas_int,
        D: *mut f32,
        E: *mut f32,
        C: *mut f32,
        ldc: rocblas_int,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_dstedcj(
        handle: rocblas_handle,
        evect: rocblas_evect,
        n: rocblas_int,
        D: *mut f64,
        E: *mut f64,
        C: *mut f64,
        ldc: rocblas_int,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_cstedcj(
        handle: rocblas_handle,
        evect: rocblas_evect,
        n: rocblas_int,
        D: *mut f32,
        E: *mut f32,
        C: *mut rocblas_float_complex,
        ldc: rocblas_int,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}

unsafe extern "C" {
    pub fn rocsolver_zstedcj(
        handle: rocblas_handle,
        evect: rocblas_evect,
        n: rocblas_int,
        D: *mut f64,
        E: *mut f64,
        C: *mut rocblas_double_complex,
        ldc: rocblas_int,
        info: *mut rocblas_int,
    ) -> rocblas_status;
}
