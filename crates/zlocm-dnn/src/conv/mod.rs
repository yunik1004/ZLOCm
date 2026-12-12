//! MIOpen convolutions: descriptors (`desc`), the cuDNN side (`algo`), and the operations (`api`): forward, backward
//! data and backward weights, transposed (MIOpen's transposed forward is cuDNN's backward data, and back), grouped,
//! 1- to 3-dimensional, through Find and algorithms, or solutions and Immediate; bias forward and backward.

pub mod algo;
pub(crate) mod api;
pub mod desc;

pub use api::*;
pub use desc::*;
