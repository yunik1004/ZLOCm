//! Drop-in `libhipsolver.so.1`: AMD's hipSOLVER (its `amd_detail` sources, ROCm 7.2.4) ported to Rust, on the
//! rocBLAS and rocSOLVER of the process (zlocm's or AMD's, by their public C APIs; `roc`). Every C function the real
//! library exports is defined here with its exact signature (from the hipSOLVER headers, `solver_entry_points!`) and
//! implemented in `imp`:
//!
//! - the regular API (`hipsolverSgetrf`): generic over the element type in `typed`;
//! - the hipsolverDn API: the regular functions of their names, and the few that differ, in `dn`; the 64-bit API
//!   (`hipsolverDnXgetrf`) in `dense64`;
//! - handles, streams and the gesvdj / syevj parameter objects (`handle`), the refactorization API (`refactor`, on
//!   rocSOLVER's `csrrf` routines) and the sparse API (`sparse`, on rocSPARSE and CHOLMOD loaded at run time).

mod compat64;
mod dense64;
pub(crate) mod dn;
mod entry;
mod handle;
mod refactor;
mod roc;
mod sparse;
mod typed;

/// Every exported function's implementation.
mod imp {
    pub use crate::dense64::*;
    pub use crate::handle::*;
    pub use crate::refactor::*;
    pub use crate::sparse::{hipsolverSpCreate, hipsolverSpDestroy, hipsolverSpSetStream};
    pub(crate) use crate::{dn, typed};

    /// The typed hipsolverSp functions.
    pub mod sp {
        pub use crate::sparse::{csrlsvchol, csrlsvcholHost, csrlsvqr};
    }
}

use zlocm_solver_sys::*;

zlocm_hip_macros::solver_entry_points!([
    gebrd, gels, geqrf, gesv, gesvd, gesvdj, gesvda, getrf, getrs, heevd, heevdx, heevj, hegvd, hegvdx, hegvj, hetrd,
    orgbr, orgqr, orgtr, ormqr, ormtr, potrf, potri, potrs, syevd, syevdx, syevj, sygvd, sygvdx, sygvj, sytrd, sytrf,
    ungbr, ungqr, ungtr, unmqr, unmtr, csrlsvchol, csrlsvqr
]);
