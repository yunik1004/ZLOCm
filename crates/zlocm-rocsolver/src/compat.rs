//! Public and verified host-side ROCm 7.14.1 entry points.

use crate::{Buf, Status, entry, imp};
use zlocm_rocsolver_sys::{rocblas_double_complex, rocblas_float_complex, rocblas_handle};

macro_rules! getrs_npvt {
    ($t:ty, $plain:ident, $batched:ident, $strided:ident, $i:ty) => {
        #[unsafe(no_mangle)]
        pub extern "C" fn $plain(
            h: rocblas_handle,
            op: u32,
            n: $i,
            nrhs: $i,
            a: *mut $t,
            lda: $i,
            b: *mut $t,
            ldb: $i,
        ) -> Status {
            entry::call(stringify!($plain), || {
                imp::fact::getrs_npvt(
                    h,
                    op,
                    i64::from(n),
                    i64::from(nrhs),
                    Buf::<$t>::new(a.cast(), 0),
                    i64::from(lda),
                    Buf::<$t>::new(b.cast(), 0),
                    i64::from(ldb),
                    1,
                )
            })
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn $batched(
            h: rocblas_handle,
            op: u32,
            n: $i,
            nrhs: $i,
            a: *const *mut $t,
            lda: $i,
            b: *const *mut $t,
            ldb: $i,
            batch: $i,
        ) -> Status {
            entry::call(stringify!($batched), || {
                imp::fact::getrs_npvt(
                    h,
                    op,
                    i64::from(n),
                    i64::from(nrhs),
                    Buf::<$t>::array(a.cast_mut().cast()),
                    i64::from(lda),
                    Buf::<$t>::array(b.cast_mut().cast()),
                    i64::from(ldb),
                    i64::from(batch),
                )
            })
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn $strided(
            h: rocblas_handle,
            op: u32,
            n: $i,
            nrhs: $i,
            a: *mut $t,
            lda: $i,
            stride_a: i64,
            b: *mut $t,
            ldb: $i,
            stride_b: i64,
            batch: $i,
        ) -> Status {
            entry::call(stringify!($strided), || {
                imp::fact::getrs_npvt(
                    h,
                    op,
                    i64::from(n),
                    i64::from(nrhs),
                    Buf::<$t>::new(a.cast(), stride_a),
                    i64::from(lda),
                    Buf::<$t>::new(b.cast(), stride_b),
                    i64::from(ldb),
                    i64::from(batch),
                )
            })
        }
    };
}

getrs_npvt!(f32, rocsolver_sgetrs_npvt, rocsolver_sgetrs_npvt_batched, rocsolver_sgetrs_npvt_strided_batched, i32);
getrs_npvt!(f64, rocsolver_dgetrs_npvt, rocsolver_dgetrs_npvt_batched, rocsolver_dgetrs_npvt_strided_batched, i32);
getrs_npvt!(
    rocblas_float_complex,
    rocsolver_cgetrs_npvt,
    rocsolver_cgetrs_npvt_batched,
    rocsolver_cgetrs_npvt_strided_batched,
    i32
);
getrs_npvt!(
    rocblas_double_complex,
    rocsolver_zgetrs_npvt,
    rocsolver_zgetrs_npvt_batched,
    rocsolver_zgetrs_npvt_strided_batched,
    i32
);
getrs_npvt!(
    f32,
    rocsolver_sgetrs_npvt_64,
    rocsolver_sgetrs_npvt_batched_64,
    rocsolver_sgetrs_npvt_strided_batched_64,
    i64
);
getrs_npvt!(
    f64,
    rocsolver_dgetrs_npvt_64,
    rocsolver_dgetrs_npvt_batched_64,
    rocsolver_dgetrs_npvt_strided_batched_64,
    i64
);
getrs_npvt!(
    rocblas_float_complex,
    rocsolver_cgetrs_npvt_64,
    rocsolver_cgetrs_npvt_batched_64,
    rocsolver_cgetrs_npvt_strided_batched_64,
    i64
);
getrs_npvt!(
    rocblas_double_complex,
    rocsolver_zgetrs_npvt_64,
    rocsolver_zgetrs_npvt_batched_64,
    rocsolver_zgetrs_npvt_strided_batched_64,
    i64
);

use imp::common::{Elem, Re, UTIL, args, rocblas_status_success, st};

macro_rules! latrd_forsytrd {
    ($($t:ty => $name:ident),* $(,)?) => {$(
        #[unsafe(no_mangle)]
        pub extern "C" fn $name(h: rocblas_handle, uplo: u32, n: i32, k: i32, a: *mut $t, lda: i32,
                                e: *mut Re<$t>, tau: *mut $t, w: *mut $t, ldw: i32) -> Status {
            entry::call(stringify!($name), || imp::qr::latrd_form(
                h, uplo, true, i64::from(n), i64::from(k), Buf::<$t>::new(a.cast(), 0), i64::from(lda),
                Buf::new(e.cast(), 0), Buf::new(tau.cast(), 0), Buf::new(w.cast(), 0), i64::from(ldw), 1))
        }
    )*};
}

latrd_forsytrd!(f32 => rocsolver_slatrd_forsytrd, f64 => rocsolver_dlatrd_forsytrd,
    rocblas_float_complex => rocsolver_clatrd_forsytrd, rocblas_double_complex => rocsolver_zlatrd_forsytrd);

fn lange<T: Elem>(h: rocblas_handle, norm: u32, m: i64, n: i64, a: Buf<T>, lda: i64, out: Buf<Re<T>>) -> Status {
    let empty = m == 0 || n == 0;
    crate::ck!(
        h,
        (301..=304).contains(&norm),
        m >= 0 && n >= 0 && lda >= m && m.checked_mul(n).is_some(),
        empty || (!a.is_null() && !out.is_null())
    );
    let run = crate::start!(h, 0);
    if empty {
        return rocblas_status_success;
    }
    st(run.launch(&UTIL, "lange", T::P, 1, &args![norm, m, n, a, lda, out]))
}

macro_rules! lange_exports {
    ($($t:ty, $i:ty => $name:ident);* $(;)?) => {$(
        #[unsafe(no_mangle)]
        pub extern "C" fn $name(h: rocblas_handle, norm: u32, m: $i, n: $i, a: *mut $t, lda: $i,
                                out: *mut Re<$t>) -> Status {
            entry::call(stringify!($name), || lange(h, norm, i64::from(m), i64::from(n),
                Buf::<$t>::new(a.cast(), 0), i64::from(lda), Buf::new(out.cast(), 0)))
        }
    )*};
}

lange_exports! {
    f32, i32 => rocsolver_slange; f32, i64 => rocsolver_slange_64;
    f64, i32 => rocsolver_dlange; f64, i64 => rocsolver_dlange_64;
    rocblas_float_complex, i32 => rocsolver_clange; rocblas_float_complex, i64 => rocsolver_clange_64;
    rocblas_double_complex, i32 => rocsolver_zlange; rocblas_double_complex, i64 => rocsolver_zlange_64;
}

#[allow(clippy::too_many_arguments)]
fn sytrs<T: Elem>(
    h: rocblas_handle,
    uplo: u32,
    n: i64,
    nrhs: i64,
    a: Buf<T>,
    lda: i64,
    piv: crate::Ints,
    b: Buf<T>,
    ldb: i64,
    batch: i64,
) -> Status {
    let upper = imp::common::upper(uplo);
    let empty = n == 0 || nrhs == 0 || batch == 0;
    crate::ck!(
        h,
        upper.is_some(),
        n >= 0 && nrhs >= 0 && batch >= 0 && lda >= n && ldb >= n,
        (n == 0 || batch == 0 || (!a.is_null() && !piv.is_null())) && (empty || !b.is_null())
    );
    let run = crate::start!(h, 0);
    if empty {
        return rocblas_status_success;
    }
    let tiles = nrhs / 256 + i64::from(nrhs % 256 != 0);
    st(run.launch_grid(
        &crate::run::FACT,
        "sytrs",
        T::P,
        tiles,
        1,
        batch,
        &args![i32::from(upper.unwrap()), n, nrhs, a, lda, piv, b, ldb, batch],
    ))
}

macro_rules! sytrs_exports {
    ($t:ty, $plain:ident, $batched:ident, $strided:ident, $i:ty, $wide:literal) => {
        #[unsafe(no_mangle)]
        pub extern "C" fn $plain(
            h: rocblas_handle,
            uplo: u32,
            n: $i,
            nrhs: $i,
            a: *mut $t,
            lda: $i,
            piv: *mut $i,
            b: *mut $t,
            ldb: $i,
        ) -> Status {
            entry::call(stringify!($plain), || {
                sytrs(
                    h,
                    uplo,
                    i64::from(n),
                    i64::from(nrhs),
                    Buf::<$t>::new(a.cast(), 0),
                    i64::from(lda),
                    crate::Ints::ints(piv.cast(), 0, $wide),
                    Buf::<$t>::new(b.cast(), 0),
                    i64::from(ldb),
                    1,
                )
            })
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn $batched(
            h: rocblas_handle,
            uplo: u32,
            n: $i,
            nrhs: $i,
            a: *const *mut $t,
            lda: $i,
            piv: *mut $i,
            sp: i64,
            b: *const *mut $t,
            ldb: $i,
            batch: $i,
        ) -> Status {
            entry::call(stringify!($batched), || {
                sytrs(
                    h,
                    uplo,
                    i64::from(n),
                    i64::from(nrhs),
                    Buf::<$t>::array(a.cast_mut().cast()),
                    i64::from(lda),
                    crate::Ints::ints(piv.cast(), sp, $wide),
                    Buf::<$t>::array(b.cast_mut().cast()),
                    i64::from(ldb),
                    i64::from(batch),
                )
            })
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn $strided(
            h: rocblas_handle,
            uplo: u32,
            n: $i,
            nrhs: $i,
            a: *mut $t,
            lda: $i,
            sa: i64,
            piv: *mut $i,
            sp: i64,
            b: *mut $t,
            ldb: $i,
            sb: i64,
            batch: $i,
        ) -> Status {
            entry::call(stringify!($strided), || {
                sytrs(
                    h,
                    uplo,
                    i64::from(n),
                    i64::from(nrhs),
                    Buf::<$t>::new(a.cast(), sa),
                    i64::from(lda),
                    crate::Ints::ints(piv.cast(), sp, $wide),
                    Buf::<$t>::new(b.cast(), sb),
                    i64::from(ldb),
                    i64::from(batch),
                )
            })
        }
    };
}

sytrs_exports!(f32, rocsolver_ssytrs, rocsolver_ssytrs_batched, rocsolver_ssytrs_strided_batched, i32, false);
sytrs_exports!(f64, rocsolver_dsytrs, rocsolver_dsytrs_batched, rocsolver_dsytrs_strided_batched, i32, false);
sytrs_exports!(
    rocblas_float_complex,
    rocsolver_csytrs,
    rocsolver_csytrs_batched,
    rocsolver_csytrs_strided_batched,
    i32,
    false
);
sytrs_exports!(
    rocblas_double_complex,
    rocsolver_zsytrs,
    rocsolver_zsytrs_batched,
    rocsolver_zsytrs_strided_batched,
    i32,
    false
);
sytrs_exports!(f32, rocsolver_ssytrs_64, rocsolver_ssytrs_batched_64, rocsolver_ssytrs_strided_batched_64, i64, true);
sytrs_exports!(f64, rocsolver_dsytrs_64, rocsolver_dsytrs_batched_64, rocsolver_dsytrs_strided_batched_64, i64, true);
sytrs_exports!(
    rocblas_float_complex,
    rocsolver_csytrs_64,
    rocsolver_csytrs_batched_64,
    rocsolver_csytrs_strided_batched_64,
    i64,
    true
);
sytrs_exports!(
    rocblas_double_complex,
    rocsolver_zsytrs_64,
    rocsolver_zsytrs_batched_64,
    rocsolver_zsytrs_strided_batched_64,
    i64,
    true
);
sytrs_exports!(f32, rocsolver_ssytrs2, rocsolver_ssytrs2_batched, rocsolver_ssytrs2_strided_batched, i32, false);
sytrs_exports!(f64, rocsolver_dsytrs2, rocsolver_dsytrs2_batched, rocsolver_dsytrs2_strided_batched, i32, false);
sytrs_exports!(
    rocblas_float_complex,
    rocsolver_csytrs2,
    rocsolver_csytrs2_batched,
    rocsolver_csytrs2_strided_batched,
    i32,
    false
);
sytrs_exports!(
    rocblas_double_complex,
    rocsolver_zsytrs2,
    rocsolver_zsytrs2_batched,
    rocsolver_zsytrs2_strided_batched,
    i32,
    false
);
sytrs_exports!(
    f32,
    rocsolver_ssytrs2_64,
    rocsolver_ssytrs2_batched_64,
    rocsolver_ssytrs2_strided_batched_64,
    i64,
    true
);
sytrs_exports!(
    f64,
    rocsolver_dsytrs2_64,
    rocsolver_dsytrs2_batched_64,
    rocsolver_dsytrs2_strided_batched_64,
    i64,
    true
);
sytrs_exports!(
    rocblas_float_complex,
    rocsolver_csytrs2_64,
    rocsolver_csytrs2_batched_64,
    rocsolver_csytrs2_strided_batched_64,
    i64,
    true
);
sytrs_exports!(
    rocblas_double_complex,
    rocsolver_zsytrs2_64,
    rocsolver_zsytrs2_batched_64,
    rocsolver_zsytrs2_strided_batched_64,
    i64,
    true
);

/// Estimate the reciprocal condition number from the LU factors and a device norm scalar.
fn gecon<T: Elem>(
    h: rocblas_handle,
    norm: u32,
    n: i64,
    a: Buf<T>,
    lda: i64,
    anorm: Buf<Re<T>>,
    rcond: Buf<Re<T>>,
) -> Status {
    // The scaled work vector holds a double mantissa and a 64-bit exponent per real component.
    // The real estimator also keeps one byte per element for sign-vector convergence checks.
    let bytes = usize::try_from(n).ok().and_then(|n| n.checked_mul(if T::COMPLEX { 32 } else { 17 }));
    crate::ck!(
        h,
        matches!(norm, 301 | 303),
        n >= 0 && lda >= n && n.checked_mul(lda).is_some() && bytes.is_some_and(|bytes| bytes <= isize::MAX as usize),
        n == 0 || (!a.is_null() && !anorm.is_null() && !rcond.is_null())
    );
    let bytes = bytes.unwrap();
    let mut run = crate::start!(h, crate::run::al(bytes));
    if n == 0 && rcond.is_null() {
        return rocblas_status_success;
    }
    let workspace = run.take(bytes);
    st(run.launch(
        &crate::run::GECON,
        "gecon",
        T::P,
        1,
        &args![i32::from(norm == 303), n, a, lda, anorm, rcond, workspace],
    ))
}

macro_rules! gecon_exports {
    ($($t:ty, $i:ty => $name:ident);* $(;)?) => {$(
        #[unsafe(no_mangle)]
        pub extern "C" fn $name(h: rocblas_handle, norm: u32, n: $i, a: *mut $t,
                                lda: $i, anorm: *const Re<$t>, rcond: *mut Re<$t>) -> Status {
            entry::call(stringify!($name), || gecon(h, norm, i64::from(n), Buf::<$t>::new(a.cast(), 0),
                i64::from(lda), Buf::new(anorm.cast_mut().cast(), 0), Buf::new(rcond.cast(), 0)))
        }
    )*};
}

gecon_exports! {
    f32, i32 => rocsolver_sgecon; f32, i64 => rocsolver_sgecon_64;
    f64, i32 => rocsolver_dgecon; f64, i64 => rocsolver_dgecon_64;
    rocblas_float_complex, i32 => rocsolver_cgecon; rocblas_float_complex, i64 => rocsolver_cgecon_64;
    rocblas_double_complex, i32 => rocsolver_zgecon; rocblas_double_complex, i64 => rocsolver_zgecon_64;
}
