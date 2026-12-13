//! zlocm's rocSPARSE (zlocm-rocsparse, linked into the test binary) as the library zlocm's hipSPARSE resolves from
//! the process: every export is kept in the binary (and exported with -rdynamic, see zlocm-sparse's build.rs) by
//! referencing it here. Included with `#[path = "common/sparse_links.rs"] mod sparse_links;`.
#![allow(dead_code)]

use zlocm_rocsparse as _;

/// Function addresses, shareable in a static.
pub struct KeepRocsparse<const N: usize>(pub [*const (); N]);
// SAFETY: the addresses are only kept, never called through here.
unsafe impl<const N: usize> Sync for KeepRocsparse<N> {}

include!(concat!(env!("OUT_DIR"), "/keep_rocsparse.rs"));
