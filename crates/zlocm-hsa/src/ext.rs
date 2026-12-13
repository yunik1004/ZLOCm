//! The extensions without a device path here: images (zlocm's HIP has no texture path, so every format's capability
//! is 0 and image creation reports the format unsupported, as ROCr does for a format the device lacks; samplers are
//! kept as their descriptors), the finalizer (ROCr 7 has none: `hsa_ext_null` answers not initialized), PC sampling
//! (no sampling hardware: ROCr's KFD query fails), and SPM (streaming performance monitor, a KFD feature).

use crate::runtime::{Agent, Kind, agent, bad_ptr, is_open};
use std::ffi::{c_char, c_void};
use std::sync::Mutex;
use zlocm_hsa_sys::*;

macro_rules! gpu {
    ($a:expr) => {
        match Agent::of($a) {
            Some(a) if a.kind != Kind::Cpu => a,
            _ => return HSA_STATUS_ERROR_INVALID_AGENT,
        }
    };
}

pub unsafe fn hsa_ext_image_get_capability(
    agent: hsa_agent_t,
    geometry: hsa_ext_image_geometry_t,
    image_format: *const hsa_ext_image_format_t,
    capability_mask: *mut u32,
) -> hsa_status_t {
    if agent.handle == 0 {
        return HSA_STATUS_ERROR_INVALID_AGENT;
    }
    if image_format.is_null() || capability_mask.is_null() || geometry > HSA_EXT_IMAGE_GEOMETRY_2DADEPTH {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let _ = agent!(agent);
    // SAFETY: checked not null.
    unsafe { *capability_mask = 0 };
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_ext_image_get_capability_with_layout(
    agent: hsa_agent_t,
    geometry: hsa_ext_image_geometry_t,
    image_format: *const hsa_ext_image_format_t,
    image_data_layout: hsa_ext_image_data_layout_t,
    capability_mask: *mut u32,
) -> hsa_status_t {
    if image_data_layout != HSA_EXT_IMAGE_DATA_LAYOUT_LINEAR {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    // SAFETY: the caller's arguments.
    unsafe { hsa_ext_image_get_capability(agent, geometry, image_format, capability_mask) }
}

/// What every image operation that needs a supported format answers.
fn unsupported(agent: hsa_agent_t, descriptor: *const c_void, out: *const c_void) -> hsa_status_t {
    if agent.handle == 0 {
        return HSA_STATUS_ERROR_INVALID_AGENT;
    }
    if descriptor.is_null() || out.is_null() {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    if Agent::of(agent).is_none() {
        return HSA_STATUS_ERROR_INVALID_AGENT;
    }
    HSA_EXT_STATUS_ERROR_IMAGE_FORMAT_UNSUPPORTED
}

pub fn hsa_ext_image_data_get_info(
    agent: hsa_agent_t,
    image_descriptor: *const hsa_ext_image_descriptor_t,
    access_permission: hsa_access_permission_t,
    image_data_info: *mut hsa_ext_image_data_info_t,
) -> hsa_status_t {
    let _ = access_permission;
    unsupported(agent, image_descriptor.cast(), image_data_info.cast())
}

pub fn hsa_ext_image_data_get_info_with_layout(
    agent: hsa_agent_t,
    image_descriptor: *const hsa_ext_image_descriptor_t,
    access_permission: hsa_access_permission_t,
    image_data_layout: hsa_ext_image_data_layout_t,
    image_data_row_pitch: usize,
    image_data_slice_pitch: usize,
    image_data_info: *mut hsa_ext_image_data_info_t,
) -> hsa_status_t {
    let _ = (access_permission, image_data_layout, image_data_row_pitch, image_data_slice_pitch);
    unsupported(agent, image_descriptor.cast(), image_data_info.cast())
}

pub fn hsa_ext_image_create(
    agent: hsa_agent_t,
    image_descriptor: *const hsa_ext_image_descriptor_t,
    image_data: *const c_void,
    access_permission: hsa_access_permission_t,
    image: *mut hsa_ext_image_t,
) -> hsa_status_t {
    let _ = access_permission;
    if image_data.is_null() {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    unsupported(agent, image_descriptor.cast(), image.cast())
}

pub fn hsa_ext_image_create_with_layout(
    agent: hsa_agent_t,
    image_descriptor: *const hsa_ext_image_descriptor_t,
    image_data: *const c_void,
    access_permission: hsa_access_permission_t,
    image_data_layout: hsa_ext_image_data_layout_t,
    image_data_row_pitch: usize,
    image_data_slice_pitch: usize,
    image: *mut hsa_ext_image_t,
) -> hsa_status_t {
    let _ = (image_data_layout, image_data_row_pitch, image_data_slice_pitch);
    hsa_ext_image_create(agent, image_descriptor, image_data, access_permission, image)
}

pub fn hsa_amd_image_create(
    agent: hsa_agent_t,
    image_descriptor: *const hsa_ext_image_descriptor_t,
    image_layout: *const hsa_amd_image_descriptor_t,
    image_data: *const c_void,
    access_permission: hsa_access_permission_t,
    image: *mut hsa_ext_image_t,
) -> hsa_status_t {
    is_open!();
    if image_layout.is_null() {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    hsa_ext_image_create(agent, image_descriptor, image_data, access_permission, image)
}

/// No image exists, so every image handle is invalid.
fn no_image(agent: hsa_agent_t) -> hsa_status_t {
    if Agent::of(agent).is_none() {
        return HSA_STATUS_ERROR_INVALID_AGENT;
    }
    HSA_STATUS_ERROR_INVALID_ARGUMENT
}

pub fn hsa_ext_image_destroy(agent: hsa_agent_t, image: hsa_ext_image_t) -> hsa_status_t {
    let _ = image;
    no_image(agent)
}

pub fn hsa_ext_image_copy(
    agent: hsa_agent_t,
    src_image: hsa_ext_image_t,
    src_offset: *const hsa_dim3_t,
    dst_image: hsa_ext_image_t,
    dst_offset: *const hsa_dim3_t,
    range: *const hsa_dim3_t,
) -> hsa_status_t {
    let _ = (src_image, src_offset, dst_image, dst_offset, range);
    no_image(agent)
}

pub fn hsa_ext_image_import(
    agent: hsa_agent_t,
    src_memory: *const c_void,
    src_row_pitch: usize,
    src_slice_pitch: usize,
    dst_image: hsa_ext_image_t,
    image_region: *const hsa_ext_image_region_t,
) -> hsa_status_t {
    let _ = (src_memory, src_row_pitch, src_slice_pitch, dst_image, image_region);
    no_image(agent)
}

pub fn hsa_ext_image_export(
    agent: hsa_agent_t,
    src_image: hsa_ext_image_t,
    dst_memory: *mut c_void,
    dst_row_pitch: usize,
    dst_slice_pitch: usize,
    image_region: *const hsa_ext_image_region_t,
) -> hsa_status_t {
    let _ = (src_image, dst_memory, dst_row_pitch, dst_slice_pitch, image_region);
    no_image(agent)
}

pub fn hsa_ext_image_clear(
    agent: hsa_agent_t,
    image: hsa_ext_image_t,
    data: *const c_void,
    image_region: *const hsa_ext_image_region_t,
) -> hsa_status_t {
    let _ = (image, data, image_region);
    no_image(agent)
}

pub unsafe fn hsa_amd_image_get_info_max_dim(
    agent: hsa_agent_t,
    attribute: hsa_agent_info_t,
    value: *mut c_void,
) -> hsa_status_t {
    is_open!();
    bad_ptr!(value);
    let _ = gpu!(agent);
    // SAFETY: the caller's value of the attribute's type.
    unsafe {
        match attribute {
            HSA_EXT_AGENT_INFO_IMAGE_1D_MAX_ELEMENTS
            | HSA_EXT_AGENT_INFO_IMAGE_1DA_MAX_ELEMENTS
            | HSA_EXT_AGENT_INFO_IMAGE_1DB_MAX_ELEMENTS
            | HSA_EXT_AGENT_INFO_IMAGE_ARRAY_MAX_LAYERS => *value.cast::<u32>() = 0,
            HSA_EXT_AGENT_INFO_IMAGE_2D_MAX_ELEMENTS
            | HSA_EXT_AGENT_INFO_IMAGE_2DA_MAX_ELEMENTS
            | HSA_EXT_AGENT_INFO_IMAGE_2DDEPTH_MAX_ELEMENTS
            | HSA_EXT_AGENT_INFO_IMAGE_2DADEPTH_MAX_ELEMENTS => *value.cast::<[u32; 2]>() = [0; 2],
            HSA_EXT_AGENT_INFO_IMAGE_3D_MAX_ELEMENTS => *value.cast::<[u32; 3]>() = [0; 3],
            _ => return HSA_STATUS_ERROR_INVALID_ARGUMENT,
        }
    }
    HSA_STATUS_SUCCESS
}

/// Samplers: their descriptors (v2 form), the handle the box's address.
static SAMPLERS: Mutex<Vec<usize>> = Mutex::new(Vec::new());

fn new_sampler(d: hsa_ext_sampler_descriptor_v2_t, sampler: *mut hsa_ext_sampler_t) -> hsa_status_t {
    let b = Box::into_raw(Box::new(d));
    SAMPLERS.lock().unwrap_or_else(|e| e.into_inner()).push(b as usize);
    // SAFETY: the caller checked `sampler`.
    unsafe { (*sampler).handle = b as u64 };
    HSA_STATUS_SUCCESS
}

pub unsafe fn hsa_ext_sampler_create(
    agent: hsa_agent_t,
    sampler_descriptor: *const hsa_ext_sampler_descriptor_t,
    sampler: *mut hsa_ext_sampler_t,
) -> hsa_status_t {
    if agent.handle == 0 {
        return HSA_STATUS_ERROR_INVALID_AGENT;
    }
    bad_ptr!(sampler_descriptor, sampler);
    let _ = agent!(agent);
    // SAFETY: checked not null.
    let d = unsafe { *sampler_descriptor };
    new_sampler(
        hsa_ext_sampler_descriptor_v2_t {
            coordinate_mode: d.coordinate_mode,
            filter_mode: d.filter_mode,
            address_modes: [d.address_mode; 3],
        },
        sampler,
    )
}

pub unsafe fn hsa_ext_sampler_create_v2(
    agent: hsa_agent_t,
    sampler_descriptor: *const hsa_ext_sampler_descriptor_v2_t,
    sampler: *mut hsa_ext_sampler_t,
) -> hsa_status_t {
    if agent.handle == 0 {
        return HSA_STATUS_ERROR_INVALID_AGENT;
    }
    bad_ptr!(sampler_descriptor, sampler);
    let _ = agent!(agent);
    // SAFETY: checked not null.
    new_sampler(unsafe { *sampler_descriptor }, sampler)
}

pub fn hsa_ext_sampler_destroy(agent: hsa_agent_t, sampler: hsa_ext_sampler_t) -> hsa_status_t {
    if agent.handle == 0 {
        return HSA_STATUS_ERROR_INVALID_AGENT;
    }
    let _ = agent!(agent);
    let mut list = SAMPLERS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(i) = list.iter().position(|&s| s as u64 == sampler.handle) else {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    };
    list.remove(i);
    // SAFETY: the sampler's own box, no longer listed.
    drop(unsafe { Box::from_raw(sampler.handle as *mut hsa_ext_sampler_descriptor_v2_t) });
    HSA_STATUS_SUCCESS
}

// The finalizer: ROCr 7.2.4 loads none, and `hsa_ext_null`'s functions answer not initialized.

pub fn hsa_ext_program_create(
    machine_model: hsa_machine_model_t,
    profile: hsa_profile_t,
    default_float_rounding_mode: hsa_default_float_rounding_mode_t,
    options: *const c_char,
    program: *mut hsa_ext_program_t,
) -> hsa_status_t {
    let _ = (machine_model, profile, default_float_rounding_mode, options, program);
    HSA_STATUS_ERROR_NOT_INITIALIZED
}

pub fn hsa_ext_program_destroy(program: hsa_ext_program_t) -> hsa_status_t {
    let _ = program;
    HSA_STATUS_ERROR_NOT_INITIALIZED
}

pub fn hsa_ext_program_add_module(program: hsa_ext_program_t, module: hsa_ext_module_t) -> hsa_status_t {
    let _ = (program, module);
    HSA_STATUS_ERROR_NOT_INITIALIZED
}

pub fn hsa_ext_program_iterate_modules(
    program: hsa_ext_program_t,
    callback: Option<unsafe extern "C" fn(hsa_ext_program_t, hsa_ext_module_t, *mut c_void) -> hsa_status_t>,
    data: *mut c_void,
) -> hsa_status_t {
    let _ = (program, callback, data);
    HSA_STATUS_ERROR_NOT_INITIALIZED
}

pub fn hsa_ext_program_get_info(
    program: hsa_ext_program_t,
    attribute: hsa_ext_program_info_t,
    value: *mut c_void,
) -> hsa_status_t {
    let _ = (program, attribute, value);
    HSA_STATUS_ERROR_NOT_INITIALIZED
}

pub fn hsa_ext_program_finalize(
    program: hsa_ext_program_t,
    isa: hsa_isa_t,
    call_convention: i32,
    control_directives: hsa_ext_control_directives_t,
    options: *const c_char,
    code_object_type: hsa_code_object_type_t,
    code_object: *mut hsa_code_object_t,
) -> hsa_status_t {
    let _ = (program, isa, call_convention, control_directives, options, code_object_type, code_object);
    HSA_STATUS_ERROR_NOT_INITIALIZED
}

// PC sampling: ROCr asks KFD for the device's sampling methods, of which there are none.

pub fn hsa_ven_amd_pcs_iterate_configuration(
    agent: hsa_agent_t,
    configuration_callback: hsa_ven_amd_pcs_iterate_configuration_callback_t,
    callback_data: *mut c_void,
) -> hsa_status_t {
    let _ = (configuration_callback, callback_data);
    is_open!();
    let _ = gpu!(agent);
    HSA_STATUS_ERROR
}

pub fn hsa_ven_amd_pcs_create(
    agent: hsa_agent_t,
    method: hsa_ven_amd_pcs_method_kind_t,
    units: hsa_ven_amd_pcs_units_t,
    interval: usize,
    latency: usize,
    buffer_size: usize,
    data_ready_callback: hsa_ven_amd_pcs_data_ready_callback_t,
    client_callback_data: *mut c_void,
    pc_sampling: *mut hsa_ven_amd_pcs_t,
) -> hsa_status_t {
    let _ = (method, units, interval, latency, buffer_size, data_ready_callback, client_callback_data, pc_sampling);
    is_open!();
    let _ = gpu!(agent);
    HSA_STATUS_ERROR
}

pub fn hsa_ven_amd_pcs_create_from_id(
    pcs_id: u32,
    agent: hsa_agent_t,
    method: hsa_ven_amd_pcs_method_kind_t,
    units: hsa_ven_amd_pcs_units_t,
    interval: usize,
    latency: usize,
    buffer_size: usize,
    data_ready_callback: hsa_ven_amd_pcs_data_ready_callback_t,
    client_callback_data: *mut c_void,
    pc_sampling: *mut hsa_ven_amd_pcs_t,
) -> hsa_status_t {
    let _ = pcs_id;
    hsa_ven_amd_pcs_create(
        agent,
        method,
        units,
        interval,
        latency,
        buffer_size,
        data_ready_callback,
        client_callback_data,
        pc_sampling,
    )
}

/// No session exists, so every session handle is invalid.
fn no_session() -> hsa_status_t {
    is_open!();
    HSA_STATUS_ERROR_INVALID_ARGUMENT
}

pub fn hsa_ven_amd_pcs_destroy(pc_sampling: hsa_ven_amd_pcs_t) -> hsa_status_t {
    let _ = pc_sampling;
    no_session()
}

pub fn hsa_ven_amd_pcs_start(pc_sampling: hsa_ven_amd_pcs_t) -> hsa_status_t {
    let _ = pc_sampling;
    no_session()
}

pub fn hsa_ven_amd_pcs_stop(pc_sampling: hsa_ven_amd_pcs_t) -> hsa_status_t {
    let _ = pc_sampling;
    no_session()
}

pub fn hsa_ven_amd_pcs_flush(pc_sampling: hsa_ven_amd_pcs_t) -> hsa_status_t {
    let _ = pc_sampling;
    no_session()
}

// SPM: a KFD interface (`hsaKmtSPMAcquire`), which fails without KFD.

pub fn hsa_amd_spm_acquire(preferred_agent: hsa_agent_t) -> hsa_status_t {
    is_open!();
    let _ = gpu!(preferred_agent);
    HSA_STATUS_ERROR
}

pub fn hsa_amd_spm_release(preferred_agent: hsa_agent_t) -> hsa_status_t {
    is_open!();
    let _ = gpu!(preferred_agent);
    HSA_STATUS_ERROR
}

pub fn hsa_amd_spm_set_dest_buffer(
    preferred_agent: hsa_agent_t,
    size_in_bytes: usize,
    timeout: *mut u32,
    size_copied: *mut u32,
    dest: *mut c_void,
    is_data_loss: *mut bool,
) -> hsa_status_t {
    let _ = (size_in_bytes, timeout, size_copied, dest, is_data_loss);
    is_open!();
    let _ = gpu!(preferred_agent);
    HSA_STATUS_ERROR
}
