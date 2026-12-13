//! ROCm 7.14's rocSOLVER GEMM test exports, which accept a row increment for each matrix.

use crate::entry;
use crate::imp::common::*;
use crate::rocblas::rocblas;
use crate::run::start;
use zlocm_rocsolver_sys::rocblas_pointer_mode_::rocblas_pointer_mode_host;
use zlocm_rocsolver_sys::{rocblas_double_complex, rocblas_float_complex};

#[derive(Clone, Copy)]
struct Matrix<T> {
    data: Buf<T>,
    row: i64,
    col: i64,
}

impl<T> Matrix<T> {
    fn new(data: Buf<T>, inc: i32, ld: i32) -> Self {
        Self { data, row: i64::from(inc), col: i64::from(ld) }
    }

    fn transpose(&mut self, op: i32) {
        if op != i32::from(b'N') {
            std::mem::swap(&mut self.row, &mut self.col);
        }
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn gemm<T: Elem>(
    handle: rocblas_handle,
    ops: [u32; 2],
    shape: [i32; 3],
    alpha: *const T,
    beta: *const T,
    mut a: Matrix<T>,
    mut b: Matrix<T>,
    c: Matrix<T>,
    batch: i32,
) -> Result<(), Status> {
    let [m, n, k] = shape.map(i64::from);
    let batch = i64::from(batch);
    if m == 0 || n == 0 || k == 0 || batch == 0 {
        return Ok(());
    }
    let [ta, tb] = ops.map(trans::<T>);
    let dimensions = [m, n, k, batch, a.row, a.col, b.row, b.col, c.row, c.col];
    check(
        handle,
        ta.is_some() && tb.is_some(),
        dimensions.iter().all(|&size| size > 0),
        !alpha.is_null() && !beta.is_null() && has(&a.data) && has(&b.data) && has(&c.data),
    )?;
    let (ta, tb) = (ta.unwrap(), tb.unwrap());
    a.transpose(ta);
    b.transpose(tb);
    let run = start(handle, 0)?;
    let rb = rocblas().map_err(|_| rocblas_status_internal_error)?;
    let get_mode = rb.get_pointer_mode.ok_or(rocblas_status_not_implemented)?;
    let mut mode = rocblas_pointer_mode_host;
    let status = unsafe { get_mode(handle, &mut mode) };
    if status != rocblas_status_success {
        return Err(status);
    }
    let (ap, bp, av, bv) = if mode == rocblas_pointer_mode_host {
        // SAFETY: rocBLAS's host pointer mode uses readable scalar pointers until this call returns.
        unsafe { (std::ptr::null(), std::ptr::null(), *alpha, *beta) }
    } else {
        (alpha, beta, T::default(), T::default())
    };
    run.launch_grid(
        &UTIL,
        "gemm_strided_rows",
        T::P,
        (m * n + 255) / 256,
        1,
        batch,
        &args![
            m, n, k, a.data, a.row, a.col, ta, b.data, b.row, b.col, tb, c.data, c.row, c.col, ap, bp, av, bv, batch
        ],
    )
}

macro_rules! gemm_exports {
    ($t:ty, $plain:ident, $batched:ident, $strided:ident) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $plain(
            h: rocblas_handle,
            ta: u32,
            tb: u32,
            m: i32,
            n: i32,
            k: i32,
            alpha: *const $t,
            a: *mut $t,
            inc_a: i32,
            ld_a: i32,
            b: *mut $t,
            inc_b: i32,
            ld_b: i32,
            beta: *const $t,
            c: *mut $t,
            inc_c: i32,
            ld_c: i32,
        ) -> Status {
            entry::call(stringify!($plain), || unsafe {
                st(gemm(
                    h,
                    [ta, tb],
                    [m, n, k],
                    alpha,
                    beta,
                    Matrix::new(Buf::new(a.cast(), 0), inc_a, ld_a),
                    Matrix::new(Buf::new(b.cast(), 0), inc_b, ld_b),
                    Matrix::new(Buf::new(c.cast(), 0), inc_c, ld_c),
                    1,
                ))
            })
        }

        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $batched(
            h: rocblas_handle,
            ta: u32,
            tb: u32,
            m: i32,
            n: i32,
            k: i32,
            alpha: *const $t,
            a: *const *mut $t,
            inc_a: i32,
            ld_a: i32,
            b: *const *mut $t,
            inc_b: i32,
            ld_b: i32,
            beta: *const $t,
            c: *const *mut $t,
            inc_c: i32,
            ld_c: i32,
            batch: i32,
        ) -> Status {
            entry::call(stringify!($batched), || unsafe {
                st(gemm(
                    h,
                    [ta, tb],
                    [m, n, k],
                    alpha,
                    beta,
                    Matrix::new(Buf::array(a.cast_mut().cast()), inc_a, ld_a),
                    Matrix::new(Buf::array(b.cast_mut().cast()), inc_b, ld_b),
                    Matrix::new(Buf::array(c.cast_mut().cast()), inc_c, ld_c),
                    batch,
                ))
            })
        }

        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $strided(
            h: rocblas_handle,
            ta: u32,
            tb: u32,
            m: i32,
            n: i32,
            k: i32,
            alpha: *const $t,
            a: *mut $t,
            inc_a: i32,
            ld_a: i32,
            stride_a: i64,
            b: *mut $t,
            inc_b: i32,
            ld_b: i32,
            stride_b: i64,
            beta: *const $t,
            c: *mut $t,
            inc_c: i32,
            ld_c: i32,
            stride_c: i64,
            batch: i32,
        ) -> Status {
            entry::call(stringify!($strided), || unsafe {
                st(gemm(
                    h,
                    [ta, tb],
                    [m, n, k],
                    alpha,
                    beta,
                    Matrix::new(Buf::new(a.cast(), stride_a), inc_a, ld_a),
                    Matrix::new(Buf::new(b.cast(), stride_b), inc_b, ld_b),
                    Matrix::new(Buf::new(c.cast(), stride_c), inc_c, ld_c),
                    batch,
                ))
            })
        }
    };
}

gemm_exports!(f32, rocsolver_sgemm, rocsolver_sgemm_batched, rocsolver_sgemm_strided_batched);
gemm_exports!(f64, rocsolver_dgemm, rocsolver_dgemm_batched, rocsolver_dgemm_strided_batched);
gemm_exports!(rocblas_float_complex, rocsolver_cgemm, rocsolver_cgemm_batched, rocsolver_cgemm_strided_batched);
gemm_exports!(rocblas_double_complex, rocsolver_zgemm, rocsolver_zgemm_batched, rocsolver_zgemm_strided_batched);
