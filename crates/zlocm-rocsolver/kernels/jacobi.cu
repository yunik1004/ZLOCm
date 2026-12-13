// rocSOLVER's Jacobi eigensolver (syevj / heevj, and through it sygvj / hegvj and gesvdj): the kernels of
// `jacobi_rocsolver.cuh`, launched with rocSOLVER's grids and blocks (src/imp/jacobi.rs), and the small kernels of
// rocSOLVER's helpers its drivers launch around them (lib_device_helpers.hpp, roclapack_gesvdj.hpp).
//
// Unlike the other kernel files, these kernels do not walk the batch with one block of NT threads: each takes the
// launch shape rocSOLVER gives it (problems in a grid dimension, up to 1024 threads).
#include "jacobi_rocsolver.cuh"

template <class T> struct jtr {
    typedef T S;
};
template <class R> struct jtr<jcx<R>> {
    typedef R S;
};

#define JINST1(NAME, P, TT, ARGS, CALL)                                                                              \
    extern "C" __global__ void __launch_bounds__(1024) NAME##_##P ARGS {                                             \
        typedef TT T;                                                                                                \
        typedef typename jtr<TT>::S S;                                                                               \
        CALL;                                                                                                        \
    }
#define JINST(NAME, ARGS, CALL)                                                                                      \
    JINST1(NAME, s, float, ARGS, CALL)                                                                               \
    JINST1(NAME, d, double, ARGS, CALL)                                                                              \
    JINST1(NAME, c, jcx<float>, ARGS, CALL)                                                                          \
    JINST1(NAME, z, jcx<double>, ARGS, CALL)

JINST(jac_small,
      (int esort, int evect, int uplo, int n, Buf A, int lda, double abstol, double eps, void *residual,
       int max_sweeps, void *n_sweeps, Buf W, void *info, void *Acpy),
      (syevj_small_kernel<T, S, Buf>(esort, evect, uplo, n, A, 0, lda, 0, (S)abstol, (S)eps, (S *)residual,
                                     max_sweeps, (int *)n_sweeps, ptr<S>(W, 0), W.stride, (int *)info, (T *)Acpy)))

JINST(jac_init,
      (int evect, int uplo, int half_blocks, int n, Buf A, int lda, double abstol, void *residual, void *Acpy,
       void *norms, void *top, void *bottom, void *completed),
      (syevj_init<T, S, Buf>(evect, uplo, half_blocks, n, A, 0, lda, 0, (S)abstol, (S *)residual, (T *)Acpy,
                             (S *)norms, (int *)top, (int *)bottom, (int *)completed)))

JINST(jac_diag, (int n, Buf A, int lda, double eps, void *J, void *completed),
      (syevj_diag_kernel<T, S, Buf>(n, A, 0, lda, 0, (S)eps, (T *)J, (int *)completed)))

JINST(jac_diag_rotate_org_r, (int skip, int n, Buf A, int lda, void *J, void *completed),
      (syevj_diag_rotate_org<false, T, S, Buf>(skip, n, A, 0, lda, 0, (T *)J, (int *)completed)))
JINST(jac_diag_rotate_org_l, (int skip, int n, Buf A, int lda, void *J, void *completed),
      (syevj_diag_rotate_org<true, T, S, Buf>(skip, n, A, 0, lda, 0, (T *)J, (int *)completed)))
JINST(jac_diag_rotate_r, (int skip, int nb_max, int n, Buf A, int lda, void *J, void *completed, int batch),
      (syevj_diag_rotate<false, T, S, Buf>(skip, nb_max, n, A, 0, lda, 0, (T *)J, (int *)completed, batch)))
JINST(jac_diag_rotate_l, (int skip, int nb_max, int n, Buf A, int lda, void *J, void *completed, int batch),
      (syevj_diag_rotate<true, T, S, Buf>(skip, nb_max, n, A, 0, lda, 0, (T *)J, (int *)completed, batch)))

JINST(jac_offd_org,
      (int blocks, int n, Buf A, int lda, double eps, void *J, void *top, void *bottom, void *completed),
      (syevj_offd_kernel_org<T, S, Buf>(blocks, n, A, 0, lda, 0, (S)eps, (T *)J, (int *)top, (int *)bottom,
                                        (int *)completed)))
JINST(jac_offd,
      (int nb_max, int n, Buf A, int lda, double eps, void *J, void *top, void *bottom, void *completed, int batch),
      (syevj_offd_kernel<T, S, Buf>(nb_max, n, A, 0, lda, 0, (S)eps, (T *)J, (int *)top, (int *)bottom,
                                    (int *)completed, batch)))

JINST(jac_offd_rotate_org_r,
      (int skip, int blocks, int n, Buf A, int lda, void *J, void *top, void *bottom, void *completed),
      (syevj_offd_rotate_org<false, T, S, Buf>(skip, blocks, n, A, 0, lda, 0, (T *)J, (int *)top, (int *)bottom,
                                               (int *)completed)))
JINST(jac_offd_rotate_org_l,
      (int skip, int blocks, int n, Buf A, int lda, void *J, void *top, void *bottom, void *completed),
      (syevj_offd_rotate_org<true, T, S, Buf>(skip, blocks, n, A, 0, lda, 0, (T *)J, (int *)top, (int *)bottom,
                                              (int *)completed)))
JINST(jac_offd_rotate_r,
      (int skip, int nb_max, int n, Buf A, int lda, void *J, void *top, void *bottom, void *completed, int batch),
      (syevj_offd_rotate<false, T, S, Buf>(skip, nb_max, n, A, 0, lda, 0, (T *)J, (int *)top, (int *)bottom,
                                           (int *)completed, batch)))
JINST(jac_offd_rotate_l,
      (int skip, int nb_max, int n, Buf A, int lda, void *J, void *top, void *bottom, void *completed, int batch),
      (syevj_offd_rotate<true, T, S, Buf>(skip, nb_max, n, A, 0, lda, 0, (T *)J, (int *)top, (int *)bottom,
                                          (int *)completed, batch)))

extern "C" __global__ void __launch_bounds__(1024) jac_cycle_pairs(int half_blocks, void *top, void *bottom) {
    syevj_cycle_pairs<float>(half_blocks, (int *)top, (int *)bottom);
}

JINST(jac_calc_norm, (int n, int sweeps, void *residual, void *Acpy, void *norms, void *completed),
      (syevj_calc_norm<T, S>(n, sweeps, (S *)residual, (T *)Acpy, (S *)norms, (int *)completed)))

JINST(jac_finalize,
      (int esort, int evect, int n, Buf A, int lda, void *residual, int max_sweeps, void *n_sweeps, Buf W,
       void *info, void *Acpy, void *completed),
      (syevj_finalize<T, S, Buf>(esort, evect, n, A, 0, lda, 0, (S *)residual, max_sweeps, (int *)n_sweeps,
                                 ptr<S>(W, 0), W.stride, (int *)info, (T *)Acpy, (int *)completed)))

// syev_scalar_case (n = 1): the eigenvalue is A's real entry, the eigenvector 1.
JINST(jac_scalar, (int evect, Buf A, Buf W, int bc), {
    int b = blockIdx.x * blockDim.x + threadIdx.x;
    if (b < bc) {
        T *a = ptr<T>(A, b);
        ptr<S>(W, b)[0] = j_real(a[0]);
        if (evect == rocblas_evect_original) a[0] = T(1);
    }
})

// roclapack_gesvdj.hpp's gesvdj_finalize: S[j] = |R[j, j]| (the real part of the diagonal of A), and the columns of
// B whose R[j, j] is negative negated. One thread per row of B, problems in y (walked when more than the grid).
JINST(jac_gesvdj_finalize, (int n, Buf Sv, Buf A, int lda, Buf B, int ldb, int bc), {
    int tid = blockIdx.x * blockDim.x + threadIdx.x;
    if (tid >= n) return;
    for (int bid = blockIdx.y; bid < bc; bid += gridDim.y) {
        S *s = ptr<S>(Sv, bid);
        T *a = ptr<T>(A, bid);
        T *b = ptr<T>(B, bid);
        for (int j = 0; j < n; j++) {
            S sigma = j_real(a[j + (i64)j * lda]);
            if (tid == 0) s[j] = fabs(sigma);
            if (sigma < 0) b[tid + (i64)j * ldb] = -b[tid + (i64)j * ldb];
        }
    }
})

// sygv_update_info: a failed Cholesky factorization of B gives n + its info, else the eigensolver's info.
extern "C" __global__ void __launch_bounds__(1024) jac_sygv_update_info(void *info, void *iinfo, int n, int bc) {
    int b = blockIdx.x * blockDim.x + threadIdx.x;
    int *in = (int *)info, *ii = (int *)iinfo;
    if (b < bc) {
        if (in[b] != 0)
            in[b] += n;
        else
            in[b] = ii[b];
    }
}
