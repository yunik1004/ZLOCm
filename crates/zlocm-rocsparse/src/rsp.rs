//! What the kernels reproducing rocSPARSE 7.2.4's generic products (`cu/rsp.cuh`) need from the Rust side: the
//! device rocSPARSE's launch heuristics read (the gfx950 profile's wavefront size and compute units, its handle's
//! `properties`), and the name suffix of a compute type's instantiation.

use crate::core::*;
use zlocm_rocsparse_sys::rocsparse_datatype_::*;
use zlocm_rocsparse_sys::*;

/// The properties of the AMD device rocSPARSE's handle reads to choose launch shapes and algorithms
/// (`handle->wavefront_size`, `handle->properties`): those of the architecture zlocm presents (`ZLOCM_ARCH`, gfx950
/// when unset), gfx950's where its profile leaves one unknown.
#[derive(Clone, Copy, Debug)]
pub struct Dev {
    pub wavefront_size: i64,
    pub multi_processor_count: i64,
    pub max_threads_per_block: i64,
}

/// The device of rocSPARSE's handle.
pub fn dev() -> Dev {
    let gfx950 = zlocm_isa::profile("gfx950").expect("the gfx950 profile");
    let arch = std::env::var("ZLOCM_ARCH").ok().filter(|a| !a.is_empty());
    let p = arch.as_deref().and_then(zlocm_isa::profile).unwrap_or(gfx950);
    let cus = p.device.compute_units.or(gfx950.device.compute_units).unwrap_or(256);
    Dev { wavefront_size: p.wave_size as i64, multi_processor_count: cus as i64, max_threads_per_block: 1024 }
}

/// The suffix of the instantiation of a kernel template of `cu/rsp.cuh` for compute type `t` (`INST_V`, `INST_VH`):
/// `s`, `d`, `c`, `z`, `i` or `h`.
pub fn suffix(t: rocsparse_datatype) -> Result<&'static str> {
    Ok(match t {
        rocsparse_datatype_f32_r => "s",
        rocsparse_datatype_f64_r => "d",
        rocsparse_datatype_f32_c => "c",
        rocsparse_datatype_f64_c => "z",
        rocsparse_datatype_i32_r => "i",
        rocsparse_datatype_f16_r => "h",
        _ => return Err(INVALID_VALUE),
    })
}

/// `name_SUFFIX` for compute type `t`.
pub fn kernel(name: &str, t: rocsparse_datatype) -> Result<String> {
    Ok(format!("{name}_{}", suffix(t)?))
}
