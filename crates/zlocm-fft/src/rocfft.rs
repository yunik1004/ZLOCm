//! librocfft's functions (`rocfft.h`) over `transform`. Plans, descriptions, execution infos, fields and bricks
//! are boxed Rust values behind rocFFT's opaque pointers. rocFFT's kernel cache, open between `rocfft_setup` and
//! `rocfft_cleanup`, is a cache of the cuFFT plans zlocm's plans run on: it keeps them alive, serializes their
//! shapes, and deserializing makes the plans of the shapes it holds, so later rocFFT plans of those shapes find them
//! made, as rocFFT's plans find their kernels compiled.

#![allow(non_snake_case, non_upper_case_globals, clippy::missing_safety_doc, clippy::too_many_arguments)]

use crate::cufft;
use crate::log;
use crate::transform::{Brick, Callback, CallbackArrays, Description, ExecInfo, Field, Plan};
use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_void};
use std::sync::{Arc, Mutex};
use zlocm_fft_sys::rocfft_array_type_e::*;
use zlocm_fft_sys::rocfft_comm_type_e::*;
use zlocm_fft_sys::rocfft_precision_e::*;
use zlocm_fft_sys::rocfft_result_placement_e::*;
use zlocm_fft_sys::rocfft_status_e::*;
use zlocm_fft_sys::rocfft_transform_type_e::*;
use zlocm_fft_sys::*;

library_entry!(crate::entry::RocFft);

/// librocfft's version string, the real library's (ROCm 7.2.4's rocFFT 1.0.36).
pub const VERSION: &str = "1.0.36.dabb6df2b9";

/// A slice of `n` values at `p` (empty for null).
///
/// # Safety
/// `p` is null or points at `n` values.
pub(crate) unsafe fn slice<'a, T>(p: *const T, n: usize) -> &'a [T] {
    // SAFETY: the caller's.
    if p.is_null() || n == 0 { &[] } else { unsafe { std::slice::from_raw_parts(p, n) } }
}

fn status(r: Result<(), u32>) -> rocfft_status {
    r.err().unwrap_or(rocfft_status_success)
}

/// The kernel cache of `rocfft_setup`: the cuFFT plans of rocFFT plans made or of shapes deserialized since.
#[derive(Default)]
struct Cache {
    plans: Vec<Arc<cufft::Plan>>,
}

impl Cache {
    fn add(&mut self, plan: Arc<cufft::Plan>) {
        if !self.plans.iter().any(|p| p.shape == plan.shape) {
            self.plans.push(plan);
        }
    }
}

/// The cache, open between `rocfft_setup` and `rocfft_cleanup` (rocFFT's `RTCCache::single`).
static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

fn cache() -> std::sync::MutexGuard<'static, Option<Cache>> {
    CACHE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Opens the kernel cache; one already open stays, as rocFFT's reopens the same database.
pub fn rocfft_setup() -> rocfft_status {
    cache().get_or_insert_with(Cache::default);
    log::setup();
    // ROCm's rocFFT, which zlocm-fft's plans are made with: its setup's status, a failure without it.
    let status = crate::real::setup();
    log::calls::setup();
    status
}

/// Closes the kernel cache, releasing the plans it keeps.
pub fn rocfft_cleanup() -> rocfft_status {
    let closed = cache().take();
    drop(closed);
    crate::real::cleanup();
    log::cleanup();
    rocfft_status_success
}

pub unsafe fn rocfft_plan_create(
    plan: Option<&mut rocfft_plan>,
    placement: rocfft_result_placement,
    transform_type: rocfft_transform_type,
    precision: rocfft_precision,
    dimensions: usize,
    lengths: *const usize,
    number_of_transforms: usize,
    description: rocfft_plan_description,
) -> rocfft_status {
    let Some(plan) = plan else { return rocfft_status_invalid_arg_value };
    // rocFFT logs the plan it allocated, before creating it; zlocm's is allocated once created.
    log::calls::plan_create(
        *plan as _,
        placement,
        transform_type,
        precision,
        dimensions,
        lengths,
        number_of_transforms,
        description as _,
    );
    if dimensions > 3 || (dimensions > 0 && lengths.is_null()) {
        return rocfft_status_invalid_dimensions;
    }
    // SAFETY: the caller's `dimensions` lengths; a description from rocfft_plan_description_create, or null.
    let (lengths, desc) = unsafe { (slice(lengths, dimensions), description.cast::<Description>().as_ref()) };
    match Plan::create(placement, transform_type, precision, lengths, number_of_transforms, desc) {
        Ok(p) => {
            if let (Some(c), Some(f)) = (cache().as_mut(), p.cufft()) {
                c.add(f.clone());
            }
            *plan = Box::into_raw(Box::new(p)).cast();
            rocfft_status_success
        }
        Err(e) => e,
    }
}

/// The plan behind a handle.
///
/// # Safety
/// `plan` is null or a plan of `rocfft_plan_create`.
pub(crate) unsafe fn plan_ref<'a>(plan: rocfft_plan) -> Option<&'a Plan> {
    // SAFETY: the caller's.
    unsafe { plan.cast::<Plan>().as_ref() }
}

pub unsafe fn rocfft_execute(
    plan: rocfft_plan,
    in_buffer: *mut *mut c_void,
    out_buffer: *mut *mut c_void,
    info: rocfft_execution_info,
) -> rocfft_status {
    log::calls::execute(plan as _, in_buffer as _, out_buffer as _, info as _);
    // SAFETY: the caller's plan.
    let Some(plan) = (unsafe { plan_ref(plan) }) else { return rocfft_status_failure };
    if in_buffer.is_null() {
        return rocfft_status_failure;
    }
    // SAFETY: the caller's info, or null.
    let info = unsafe { info.cast::<ExecInfo>().as_ref() }.copied().unwrap_or_default();
    // SAFETY: rocFFT's arrays of as many pointers as the plan's sides take.
    let (input, output) = unsafe {
        (
            slice(in_buffer.cast::<u64>(), plan.pointers(true)),
            slice(out_buffer.cast::<u64>(), if out_buffer.is_null() { 0 } else { plan.pointers(false) }),
        )
    };
    // SAFETY: the caller's buffers, in the plan's layouts.
    status(unsafe { plan.execute(input, output, &info) })
}

pub unsafe fn rocfft_plan_destroy(plan: rocfft_plan) -> rocfft_status {
    log::calls::plan_destroy(plan as _);
    if !plan.is_null() {
        // SAFETY: a plan of `rocfft_plan_create`, destroyed once.
        drop(unsafe { Box::from_raw(plan.cast::<Plan>()) });
    }
    rocfft_status_success
}

/// The description behind a handle.
///
/// # Safety
/// `d` is null or a description of `rocfft_plan_description_create` no other reference uses.
unsafe fn desc_mut<'a>(d: rocfft_plan_description) -> Option<&'a mut Description> {
    // SAFETY: the caller's.
    unsafe { d.cast::<Description>().as_mut() }
}

pub unsafe fn rocfft_plan_description_set_scale_factor(
    description: rocfft_plan_description,
    scale_factor: f64,
) -> rocfft_status {
    log::calls::scale_factor(description as _, scale_factor);
    if !scale_factor.is_finite() {
        return rocfft_status_invalid_arg_value;
    }
    // SAFETY: the caller's description.
    let Some(d) = (unsafe { desc_mut(description) }) else { return rocfft_status_invalid_arg_value };
    d.scale = scale_factor;
    rocfft_status_success
}

pub unsafe fn rocfft_plan_description_set_data_layout(
    description: rocfft_plan_description,
    in_array_type: rocfft_array_type,
    out_array_type: rocfft_array_type,
    in_offsets: *const usize,
    out_offsets: *const usize,
    in_strides_size: usize,
    in_strides: *const usize,
    in_distance: usize,
    out_strides_size: usize,
    out_strides: *const usize,
    out_distance: usize,
) -> rocfft_status {
    log::calls::data_layout(
        description as _,
        in_array_type,
        out_array_type,
        in_offsets,
        out_offsets,
        in_strides_size,
        in_strides,
        in_distance,
        out_strides_size,
        out_strides,
        out_distance,
    );
    // SAFETY: the caller's description.
    let Some(d) = (unsafe { desc_mut(description) }) else { return rocfft_status_invalid_arg_value };
    d.in_array = in_array_type;
    d.out_array = out_array_type;
    let planar = crate::transform::is_planar;
    // SAFETY: rocFFT's offsets: two for planar data, else one; the strides as many as their sizes say.
    unsafe {
        if !in_offsets.is_null() {
            d.in_offset[0] = *in_offsets;
            if planar(in_array_type) {
                d.in_offset[1] = *in_offsets.add(1);
            }
        }
        if !out_offsets.is_null() {
            d.out_offset[0] = *out_offsets;
            if planar(out_array_type) {
                d.out_offset[1] = *out_offsets.add(1);
            }
        }
        if !in_strides.is_null() {
            d.in_strides = slice(in_strides, in_strides_size).to_vec();
        }
        if !out_strides.is_null() {
            d.out_strides = slice(out_strides, out_strides_size).to_vec();
        }
    }
    if in_distance != 0 {
        d.in_dist = in_distance;
    }
    if out_distance != 0 {
        d.out_dist = out_distance;
    }
    rocfft_status_success
}

pub fn rocfft_field_create(field: Option<&mut rocfft_field>) -> rocfft_status {
    let Some(field) = field else { return rocfft_status_invalid_arg_value };
    *field = Box::into_raw(Box::<Field>::default()).cast();
    log::calls::field_create(*field as _);
    rocfft_status_success
}

pub unsafe fn rocfft_field_destroy(field: rocfft_field) -> rocfft_status {
    log::calls::field_destroy(field as _);
    if !field.is_null() {
        // SAFETY: a field of `rocfft_field_create`, destroyed once.
        drop(unsafe { Box::from_raw(field.cast::<Field>()) });
    }
    rocfft_status_success
}

pub unsafe fn rocfft_get_version_string(buf: *mut c_char, len: usize) -> rocfft_status {
    if buf.is_null() {
        return rocfft_status_failure;
    }
    if len < VERSION.len() + 1 {
        return rocfft_status_invalid_arg_value;
    }
    // SAFETY: the caller's buffer of `len` bytes.
    unsafe {
        std::ptr::copy_nonoverlapping(VERSION.as_ptr().cast(), buf, VERSION.len());
        *buf.add(VERSION.len()) = 0;
    }
    rocfft_status_success
}

/// No communication library is built in, as in ROCm 7.2.4's librocfft, which is built without MPI (no MPI
/// library linked, no MPI symbol): `rocfft_comm_none` is the only type accepted. As rocFFT
/// (projects/rocfft/library/src/plan.cpp:371-396), the type is stored before another is refused with
/// `rocfft_status_failure`, so a plan of the description then needs fields on both sides.
pub unsafe fn rocfft_plan_description_set_comm(
    description: rocfft_plan_description,
    comm_type: rocfft_comm_type,
    comm_handle: *mut c_void,
) -> rocfft_status {
    log::calls::set_comm(description as _, comm_type, comm_handle);
    if comm_type != rocfft_comm_none && comm_handle.is_null() {
        return rocfft_status_invalid_arg_value;
    }
    // SAFETY: the caller's description.
    let Some(d) = (unsafe { desc_mut(description) }) else { return rocfft_status_invalid_arg_value };
    d.comm_type = comm_type;
    if comm_type == rocfft_comm_none { rocfft_status_success } else { rocfft_status_failure }
}

pub unsafe fn rocfft_brick_create(
    brick: Option<&mut rocfft_brick>,
    field_lower: *const usize,
    field_upper: *const usize,
    brick_stride: *const usize,
    dim_with_batch: usize,
    deviceID: c_int,
) -> rocfft_status {
    log::calls::brick_create(
        brick.as_deref().map_or(std::ptr::null(), |b| b as *const rocfft_brick as _),
        field_lower,
        field_upper,
        brick_stride,
        dim_with_batch,
        deviceID,
    );
    let Some(brick) = brick else { return rocfft_status_invalid_arg_value };
    if dim_with_batch > 0 && (field_lower.is_null() || field_upper.is_null() || brick_stride.is_null()) {
        return rocfft_status_invalid_arg_value;
    }
    // SAFETY: the caller's arrays of `dim_with_batch` values.
    let b = unsafe {
        Brick {
            lower: slice(field_lower, dim_with_batch).to_vec(),
            upper: slice(field_upper, dim_with_batch).to_vec(),
            stride: slice(brick_stride, dim_with_batch).to_vec(),
            device: deviceID,
        }
    };
    *brick = Box::into_raw(Box::new(b)).cast();
    rocfft_status_success
}

pub unsafe fn rocfft_brick_destroy(brick: rocfft_brick) -> rocfft_status {
    log::calls::brick_destroy(brick as _);
    if !brick.is_null() {
        // SAFETY: a brick of `rocfft_brick_create`, destroyed once.
        drop(unsafe { Box::from_raw(brick.cast::<Brick>()) });
    }
    rocfft_status_success
}

pub unsafe fn rocfft_field_add_brick(field: rocfft_field, brick: rocfft_brick) -> rocfft_status {
    log::calls::add_brick(field as _, brick as _);
    // SAFETY: the caller's field and brick, or null.
    let (Some(f), Some(b)) = (unsafe { field.cast::<Field>().as_mut() }, unsafe { brick.cast::<Brick>().as_ref() })
    else {
        return rocfft_status_invalid_arg_value;
    };
    f.bricks.push(b.clone());
    rocfft_status_success
}

/// Adds a copy of `field` to the description's inputs or outputs.
///
/// # Safety
/// As the entry points'.
unsafe fn add_field(description: rocfft_plan_description, field: rocfft_field, input: bool) -> rocfft_status {
    log::calls::add_field(input, description as _, field as _);
    // SAFETY: the caller's description and field, or null.
    let (Some(d), Some(f)) = (unsafe { desc_mut(description) }, unsafe { field.cast::<Field>().as_ref() }) else {
        return rocfft_status_invalid_arg_value;
    };
    if input { &mut d.in_fields } else { &mut d.out_fields }.push(f.clone());
    rocfft_status_success
}

pub unsafe fn rocfft_plan_description_add_infield(
    description: rocfft_plan_description,
    field: rocfft_field,
) -> rocfft_status {
    // SAFETY: the caller's.
    unsafe { add_field(description, field, true) }
}

pub unsafe fn rocfft_plan_description_add_outfield(
    description: rocfft_plan_description,
    field: rocfft_field,
) -> rocfft_status {
    // SAFETY: the caller's.
    unsafe { add_field(description, field, false) }
}

pub unsafe fn rocfft_plan_get_work_buffer_size(plan: rocfft_plan, size_in_bytes: Option<&mut usize>) -> rocfft_status {
    // SAFETY: the caller's plan.
    let Some(plan) = (unsafe { plan_ref(plan) }) else { return rocfft_status_failure };
    let Some(size) = size_in_bytes else { return rocfft_status_invalid_arg_value };
    *size = plan.work_bytes();
    log::calls::work_buffer_size(plan as *const Plan as _, size as *const usize, *size);
    rocfft_status_success
}

/// The text `rocfft_plan_get_print` prints, as rocFFT words it.
pub fn print(plan: &Plan) -> String {
    let d = &plan.desc;
    let array = |a: u32, out: bool| match a {
        rocfft_array_type_complex_interleaved => "complex interleaved",
        // rocFFT's own spelling of the output side.
        rocfft_array_type_complex_planar if out => "comple planar",
        rocfft_array_type_complex_planar => "complex planar",
        rocfft_array_type_real => "real",
        rocfft_array_type_hermitian_interleaved => "hermitian interleaved",
        rocfft_array_type_hermitian_planar => "hermitian planar",
        _ => "unset",
    };
    let list = |v: &[usize]| v.iter().map(usize::to_string).collect::<Vec<_>>().join(", ");
    let offsets = |o: [usize; 2], a: u32| {
        if crate::transform::is_planar(a) { format!("{}, {}", o[0], o[1]) } else { o[0].to_string() }
    };
    let precision = match plan.precision {
        rocfft_precision_double => "double",
        rocfft_precision_half => "half",
        _ => "single",
    };
    let kind = match plan.kind {
        rocfft_transform_type_complex_forward => "complex forward",
        rocfft_transform_type_complex_inverse => "complex inverse",
        rocfft_transform_type_real_forward => "real forward",
        _ => "real inverse",
    };
    let placement = if plan.placement == rocfft_placement_inplace { "in-place" } else { "not in-place" };
    let scale = if d.scale != 1.0 { format!("scale factor: {}\n", d.scale) } else { String::new() };
    format!(
        "\nprecision: {precision}\ntransform type: {kind}\nresult placement: {placement}\n\n\
         input array type: {}\noutput array type: {}\n\ndimensions: {}\nlengths: {}\nbatch size: {}\n\n\
         input offset: {}\noutput offset: {}\n\ninput strides: {}\noutput strides: {}\ninput distance: {}\n\
         output distance: {}\n\n{scale}\n",
        array(d.in_array, false),
        array(d.out_array, true),
        plan.rank,
        list(&plan.lengths),
        plan.batch,
        offsets(d.in_offset, d.in_array),
        offsets(d.out_offset, d.out_array),
        list(&d.in_strides),
        list(&d.out_strides),
        d.in_dist,
        d.out_dist,
    )
}

pub unsafe fn rocfft_plan_get_print(plan: rocfft_plan) -> rocfft_status {
    // SAFETY: the caller's plan.
    let Some(plan) = (unsafe { plan_ref(plan) }) else { return rocfft_status_failure };
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(print(plan).as_bytes());
    let _ = out.flush();
    rocfft_status_success
}

pub fn rocfft_plan_description_create(description: Option<&mut rocfft_plan_description>) -> rocfft_status {
    let Some(description) = description else { return rocfft_status_invalid_arg_value };
    *description = Box::into_raw(Box::<Description>::default()).cast();
    log::calls::description_create(*description as _);
    rocfft_status_success
}

pub unsafe fn rocfft_plan_description_destroy(description: rocfft_plan_description) -> rocfft_status {
    log::calls::description_destroy(description as _);
    if !description.is_null() {
        // SAFETY: a description of `rocfft_plan_description_create`, destroyed once.
        drop(unsafe { Box::from_raw(description.cast::<Description>()) });
    }
    rocfft_status_success
}

pub fn rocfft_execution_info_create(info: Option<&mut rocfft_execution_info>) -> rocfft_status {
    let Some(info) = info else { return rocfft_status_invalid_arg_value };
    *info = Box::into_raw(Box::<ExecInfo>::default()).cast();
    log::calls::info_create(*info as _);
    rocfft_status_success
}

pub unsafe fn rocfft_execution_info_destroy(info: rocfft_execution_info) -> rocfft_status {
    log::calls::info_destroy(info as _);
    if !info.is_null() {
        // SAFETY: an info of `rocfft_execution_info_create`, destroyed once.
        drop(unsafe { Box::from_raw(info.cast::<ExecInfo>()) });
    }
    rocfft_status_success
}

/// The execution info behind a handle.
///
/// # Safety
/// `info` is null or an info of `rocfft_execution_info_create` no other reference uses.
unsafe fn info_mut<'a>(info: rocfft_execution_info) -> Option<&'a mut ExecInfo> {
    // SAFETY: the caller's.
    unsafe { info.cast::<ExecInfo>().as_mut() }
}

pub unsafe fn rocfft_execution_info_set_work_buffer(
    info: rocfft_execution_info,
    work_buffer: *mut c_void,
    size_in_bytes: usize,
) -> rocfft_status {
    log::calls::work_buffer(info as _, work_buffer, size_in_bytes);
    if work_buffer.is_null() {
        return rocfft_status_invalid_work_buffer;
    }
    // SAFETY: the caller's info.
    let Some(i) = (unsafe { info_mut(info) }) else { return rocfft_status_failure };
    i.work = work_buffer as u64;
    i.work_bytes = size_in_bytes;
    rocfft_status_success
}

pub unsafe fn rocfft_execution_info_set_stream(info: rocfft_execution_info, stream: *mut c_void) -> rocfft_status {
    log::calls::stream(info as _, stream);
    // SAFETY: the caller's info.
    let Some(i) = (unsafe { info_mut(info) }) else { return rocfft_status_failure };
    i.stream = stream;
    rocfft_status_success
}

/// The callback runs as each input element is read (`transform`); rocFFT allocates no shared memory for callbacks,
/// so asking for some fails with `rocfft_status_invalid_arg_value` (projects/rocfft/library/src/transform.cpp:101-104
/// of ROCm 7.2.4). The arrays are kept, and read at execution, as rocFFT does.
pub unsafe fn rocfft_execution_info_set_load_callback(
    info: rocfft_execution_info,
    cb_functions: *mut *mut c_void,
    cb_data: *mut *mut c_void,
    shared_mem_bytes: usize,
) -> rocfft_status {
    if shared_mem_bytes != 0 {
        return rocfft_status_invalid_arg_value;
    }
    // SAFETY: the caller's info.
    let Some(i) = (unsafe { info_mut(info) }) else { return rocfft_status_failure };
    // SAFETY: rocFFT's arrays, a callback (and its data) per device, or null.
    i.load = unsafe { Callback::first(cb_functions, cb_data) };
    i.load_all = CallbackArrays { functions: cb_functions as u64, data: cb_data as u64 };
    rocfft_status_success
}

pub unsafe fn rocfft_execution_info_set_store_callback(
    info: rocfft_execution_info,
    cb_functions: *mut *mut c_void,
    cb_data: *mut *mut c_void,
    shared_mem_bytes: usize,
) -> rocfft_status {
    if shared_mem_bytes != 0 {
        return rocfft_status_invalid_arg_value;
    }
    // SAFETY: the caller's info.
    let Some(i) = (unsafe { info_mut(info) }) else { return rocfft_status_failure };
    // SAFETY: as above.
    i.store = unsafe { Callback::first(cb_functions, cb_data) };
    i.store_all = CallbackArrays { functions: cb_functions as u64, data: cb_data as u64 };
    rocfft_status_success
}

/// The serialized cache: `MAGIC`, then the count and each plan's shape, little-endian.
const MAGIC: &[u8; 8] = b"ZLOCMFFT";
/// A real rocFFT's serialized cache, an SQLite database of AMD code objects: accepted, with nothing for zlocm in it.
const SQLITE: &[u8; 16] = b"SQLite format 3\0";

/// Buffers of `rocfft_cache_serialize` not yet freed, by address.
static BUFFERS: Mutex<Option<HashMap<usize, Box<[u8]>>>> = Mutex::new(None);

fn encode(shapes: &[cufft::Shape]) -> Vec<u8> {
    let mut b = MAGIC.to_vec();
    let mut u = |v: u64| b.extend_from_slice(&v.to_le_bytes());
    u(shapes.len() as u64);
    for s in shapes {
        u(s.device as u64);
        u(s.n.len() as u64);
        for v in s.n.iter().chain(&s.inembed).chain(&s.onembed) {
            u(*v as u64);
        }
        for v in [s.istride, s.idist, s.ostride, s.odist, s.batch] {
            u(v as u64);
        }
        for v in [s.itype, s.otype, s.etype] {
            u(v.into());
        }
    }
    b
}

fn decode(b: &[u8]) -> Option<Vec<cufft::Shape>> {
    let (words, rest) = b.strip_prefix(MAGIC)?.as_chunks::<8>();
    if !rest.is_empty() {
        return None;
    }
    let mut words = words.iter().map(|w| u64::from_le_bytes(*w));
    let mut next = || words.next();
    let count = next()?;
    let mut shapes = Vec::new();
    for _ in 0..count {
        let device = i32::try_from(next()? as i64).ok()?;
        let rank = next()? as usize;
        if !(1..=3).contains(&rank) {
            return None;
        }
        let mut vec = || (0..rank).map(|_| next().map(|v| v as i64)).collect::<Option<Vec<_>>>();
        let (n, inembed, onembed) = (vec()?, vec()?, vec()?);
        let mut i = || next().map(|v| v as i64);
        let (istride, idist, ostride, odist, batch) = (i()?, i()?, i()?, i()?, i()?);
        let mut t = || next().and_then(|v| u32::try_from(v).ok());
        let (itype, otype, etype) = (t()?, t()?, t()?);
        shapes.push(cufft::Shape {
            device,
            n,
            inembed,
            istride,
            idist,
            itype,
            onembed,
            ostride,
            odist,
            otype,
            batch,
            etype,
        });
    }
    next().is_none().then_some(shapes)
}

/// rocFFT's checks (projects/rocfft/library/src/rtc_exports.cpp:24-67 of ROCm 7.2.4): null arguments are
/// `rocfft_status_invalid_arg_value`, a cache not open (before `rocfft_setup`) `rocfft_status_failure`.
pub fn rocfft_cache_serialize(buffer: Option<&mut *mut c_void>, buffer_len_bytes: Option<&mut usize>) -> rocfft_status {
    let (Some(buffer), Some(len)) = (buffer, buffer_len_bytes) else { return rocfft_status_invalid_arg_value };
    let bytes = match cache().as_ref() {
        Some(c) => encode(&c.plans.iter().map(|p| p.shape.clone()).collect::<Vec<_>>()).into_boxed_slice(),
        None => return rocfft_status_failure,
    };
    *buffer = bytes.as_ptr().cast_mut().cast();
    *len = bytes.len();
    BUFFERS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(*buffer as usize, bytes);
    rocfft_status_success
}

pub unsafe fn rocfft_cache_buffer_free(buffer: *mut c_void) -> rocfft_status {
    if cache().is_none() {
        return rocfft_status_failure;
    }
    if let Some(b) = BUFFERS.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        b.remove(&(buffer as usize));
    }
    rocfft_status_success
}

/// Merges a serialized cache into the open one: the cuFFT plan of each shape is made on its device (a shape whose
/// device is missing, or that cuFFT does not plan, is skipped). A buffer that is neither zlocm's nor a real rocFFT's
/// fails, as SQLite's refusal does in rocFFT.
pub unsafe fn rocfft_cache_deserialize(buffer: *const c_void, buffer_len_bytes: usize) -> rocfft_status {
    if buffer.is_null() || buffer_len_bytes == 0 {
        return rocfft_status_invalid_arg_value;
    }
    if cache().is_none() {
        return rocfft_status_failure;
    }
    // SAFETY: the caller's buffer of `buffer_len_bytes` bytes.
    let bytes = unsafe { slice(buffer.cast::<u8>(), buffer_len_bytes) };
    if bytes.starts_with(SQLITE) {
        return rocfft_status_success;
    }
    let Some(shapes) = decode(bytes) else { return rocfft_status_failure };
    let plans: Vec<_> = shapes
        .iter()
        .filter_map(|s| {
            let _scope = crate::device::Scope::enter(s.device).ok()?;
            cufft::Plan::get(s).ok()
        })
        .collect();
    match cache().as_mut() {
        Some(c) => {
            plans.into_iter().for_each(|p| c.add(p));
            rocfft_status_success
        }
        None => rocfft_status_failure,
    }
}
