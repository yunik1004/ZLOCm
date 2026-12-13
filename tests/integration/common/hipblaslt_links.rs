// zlocm's hipBLASLt (zlocm-blas, linked into the test binary, which defines the C entry points crates/zlocm-so
// exports from libhipblaslt.so.1) as the library zlocm's MIOpen resolves from the process (`hipblaslt.rs`): the
// functions MIOpen calls are kept in the binary, and exported with -rdynamic (see zlocm-dnn's build.rs), by
// referencing them here. Included textually by common/dnn.rs after rocblas_links.rs (`Keep`).

use zlocm_blas as _;
use zlocm_blas_sys as lt;

/// The hipBLASLt functions zlocm's MIOpen resolves, referenced.
#[used]
pub static KEEP_HIPBLASLT: super::rocblas_links::Keep<13> = super::rocblas_links::Keep([
    lt::hipblasLtCreate as *const (),
    lt::hipblasLtDestroy as *const (),
    lt::hipblasLtMatrixLayoutCreate as *const (),
    lt::hipblasLtMatrixLayoutDestroy as *const (),
    lt::hipblasLtMatrixLayoutSetAttribute as *const (),
    lt::hipblasLtMatmulDescCreate as *const (),
    lt::hipblasLtMatmulDescDestroy as *const (),
    lt::hipblasLtMatmulDescSetAttribute as *const (),
    lt::hipblasLtMatmulPreferenceCreate as *const (),
    lt::hipblasLtMatmulPreferenceDestroy as *const (),
    lt::hipblasLtMatmulPreferenceSetAttribute as *const (),
    lt::hipblasLtMatmulAlgoGetHeuristic as *const (),
    lt::hipblasLtMatmul as *const (),
]);
