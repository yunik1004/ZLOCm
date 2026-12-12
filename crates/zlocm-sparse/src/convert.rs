//! The hipSPARSE values cuSPARSE numbers otherwise (`tools/gen-hipsparse.py` checks that the other enums agree).

use zlocm_rocsparse_sys::cusparse::cusparseCsr2CscAlg_t::*;
use zlocm_sparse_sys::hipsparseCsr2CscAlg_t::*;

/// `hipsparseCsr2CscAlg_t`: hipSPARSE's default (0), first and second algorithms are cuSPARSE's one (1).
pub fn csr2csc_alg(a: u32) -> Option<u32> {
    match a {
        HIPSPARSE_CSR2CSC_ALG_DEFAULT | HIPSPARSE_CSR2CSC_ALG1 | HIPSPARSE_CSR2CSC_ALG2 => Some(CUSPARSE_CSR2CSC_ALG1),
        _ => None,
    }
}
