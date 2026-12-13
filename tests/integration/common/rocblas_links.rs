// zlocm's rocBLAS (zlocm-rocblas, linked into the test binary) as the library zlocm's MIOpen resolves from the
// process (`rocblas.rs`): the functions MIOpen calls are kept in the binary, and exported with -rdynamic (see
// zlocm-dnn's build.rs), by referencing them here. Included textually by common/dnn.rs.

use zlocm_rocblas as _;
use zlocm_rocblas_sys as rb;

/// Function addresses, shareable in a static.
pub struct Keep<const N: usize>(pub [*const (); N]);
// SAFETY: the addresses are only kept, never called through here.
unsafe impl<const N: usize> Sync for Keep<N> {}

/// The rocBLAS functions zlocm's MIOpen resolves, referenced.
#[used]
pub static KEEP_ROCBLAS: Keep<8> = Keep([
    rb::rocblas_create_handle as *const (),
    rb::rocblas_destroy_handle as *const (),
    rb::rocblas_set_stream as *const (),
    rb::rocblas_get_atomics_mode as *const (),
    rb::rocblas_set_atomics_mode as *const (),
    rb::rocblas_gemm_ex as *const (),
    rb::rocblas_gemm_strided_batched_ex as *const (),
    rb::rocblas_sgemv as *const (),
]);
