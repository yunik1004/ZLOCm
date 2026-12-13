//! The routines, one generic function per rocSOLVER routine (`imp::getrf::<T>` for `rocsolver_sgetrf`,
//! `rocsolver_dgetrf_batched`, ...), and the untyped functions under their own names.
//!
//! Every routine checks its arguments as rocSOLVER does (invalid handle, then values, then sizes; pointers are not
//! checked in a device memory size query), sizes its workspace, answers a size query with it, and then runs on the
//! rocBLAS handle's stream: NVIDIA's cuSOLVER one problem at a time for the large problems it has a routine for,
//! else this crate's kernels, one block per problem over the whole batch.
#![allow(clippy::too_many_arguments, clippy::missing_safety_doc, non_snake_case)]

pub mod aux;
pub mod bat;
pub mod blk;
pub mod common;
pub mod eig;
pub mod fact;
pub mod hybrid;
pub mod jacobi;
pub mod l3;
pub mod nvx;
pub mod qr;
pub mod rf;
pub mod stedc;
pub mod stedcj;
pub mod stedcx;
pub mod svd;
pub mod trace;

pub use aux::*;
pub use eig::*;
pub use fact::*;
pub use jacobi::*;
pub use qr::*;
pub use rf::*;
pub use svd::*;
