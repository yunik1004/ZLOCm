//! libhipfft's functions (`hipfft.h`, `hipfftXt.h`) over `transform`, as ROCm's hipFFT builds them on rocFFT
//! (`library/src/amd_detail/hipfft.cpp`): a handle holds a rocFFT plan for each placement and direction its type
//! has, chosen at execution by whether input and output are the same buffer, and one execution info with the
//! stream and work area. `hipfftXtSetGPUs` splits the data into bricks over the devices given, which
//! `hipfftXtMalloc` / `hipfftXtMemcpy` / `hipfftXtExecDescriptor*` address.

#![allow(non_snake_case, non_upper_case_globals, clippy::missing_safety_doc, clippy::too_many_arguments)]

use crate::device;
use crate::log::calls;
use crate::transform::{Brick, Callback, CallbackArrays, Description, ExecInfo, Field, Plan};
use std::ffi::{c_int, c_longlong, c_void};
use zlocm_fft_sys::hipDataType::*;
use zlocm_fft_sys::hipfftLibraryPropertyType_t::*;
use zlocm_fft_sys::hipfftResult_t::*;
use zlocm_fft_sys::hipfftType_t::*;
use zlocm_fft_sys::hipfftXtCallbackType_t::*;
use zlocm_fft_sys::hipfftXtCopyType_t::*;
use zlocm_fft_sys::hipfftXtSubFormat_t::*;
use zlocm_fft_sys::rocfft_array_type_e::*;
use zlocm_fft_sys::rocfft_precision_e::*;
use zlocm_fft_sys::rocfft_result_placement_e::*;
use zlocm_fft_sys::rocfft_transform_type_e::*;
use zlocm_fft_sys::*;

library_entry!(crate::entry::HipFft);

const FORWARD: c_int = -1;
const BACKWARD: c_int = 1;

/// The data types of a plan's input and output (`hipfftIOType`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct IoType {
    input: hipDataType::Type,
    output: hipDataType::Type,
}

impl Default for IoType {
    fn default() -> Self {
        Self { input: HIP_C_32F, output: HIP_C_32F }
    }
}

impl IoType {
    fn from_type(t: hipfftType) -> Result<Self, hipfftResult> {
        let (input, output) = match t {
            HIPFFT_R2C => (HIP_R_32F, HIP_C_32F),
            HIPFFT_C2R => (HIP_C_32F, HIP_R_32F),
            HIPFFT_C2C => (HIP_C_32F, HIP_C_32F),
            HIPFFT_D2Z => (HIP_R_64F, HIP_C_64F),
            HIPFFT_Z2D => (HIP_C_64F, HIP_R_64F),
            HIPFFT_Z2Z => (HIP_C_64F, HIP_C_64F),
            _ => return Err(HIPFFT_NOT_IMPLEMENTED),
        };
        Ok(Self { input, output })
    }

    /// Real input has complex output and execution of its precision; complex input complex or real output of
    /// its precision and complex execution.
    fn from_types(input: u32, output: u32, exec: u32) -> Result<Self, hipfftResult> {
        let ok = match input {
            HIP_R_16F => output == HIP_C_16F && exec == HIP_C_16F,
            HIP_R_32F => output == HIP_C_32F && exec == HIP_C_32F,
            HIP_R_64F => output == HIP_C_64F && exec == HIP_C_64F,
            HIP_C_16F => (output == HIP_C_16F || output == HIP_R_16F) && exec == HIP_C_16F,
            HIP_C_32F => (output == HIP_C_32F || output == HIP_R_32F) && exec == HIP_C_32F,
            HIP_C_64F => (output == HIP_C_64F || output == HIP_R_64F) && exec == HIP_C_64F,
            _ => return Err(HIPFFT_NOT_IMPLEMENTED),
        };
        if ok { Ok(Self { input, output }) } else { Err(HIPFFT_INVALID_VALUE) }
    }

    fn precision(&self) -> u32 {
        match self.input {
            HIP_R_16F | HIP_C_16F => rocfft_precision_half,
            HIP_R_64F | HIP_C_64F => rocfft_precision_double,
            _ => rocfft_precision_single,
        }
    }

    fn real_to_complex(&self) -> bool {
        matches!(self.input, HIP_R_16F | HIP_R_32F | HIP_R_64F)
    }

    fn complex_to_real(&self) -> bool {
        matches!(self.output, HIP_R_16F | HIP_R_32F | HIP_R_64F)
    }

    fn transform_types(&self) -> Vec<u32> {
        if self.real_to_complex() {
            vec![rocfft_transform_type_real_forward]
        } else if self.complex_to_real() {
            vec![rocfft_transform_type_real_inverse]
        } else {
            vec![rocfft_transform_type_complex_forward, rocfft_transform_type_complex_inverse]
        }
    }
}

/// Bits of an element of a data type hipFFT allocates.
fn bits(t: u32) -> Result<usize, hipfftResult> {
    match t {
        HIP_R_16F => Ok(16),
        HIP_C_16F | HIP_R_32F => Ok(32),
        HIP_C_32F | HIP_R_64F => Ok(64),
        HIP_C_64F => Ok(128),
        _ => Err(HIPFFT_INTERNAL_ERROR),
    }
}

/// A brick of hipFFT's split over devices (`hipfft_brick`), dimensions fastest first with the batch last.
#[derive(Clone, Debug, Default)]
struct HBrick {
    device: c_int,
    lower: Vec<usize>,
    upper: Vec<usize>,
    stride: Vec<usize>,
    min_size: usize,
}

impl HBrick {
    fn length(&self) -> Vec<usize> {
        self.lower.iter().zip(&self.upper).map(|(l, u)| u - l).collect()
    }
}

/// hipFFT's `set_bricks`: `bricks` split `length` evenly along `split`, the last taking the rest.
fn set_bricks(length: &[usize], bricks: &mut [HBrick], split: usize) {
    let count = bricks.len();
    for (i, b) in bricks.iter_mut().enumerate() {
        b.lower = vec![0; length.len()];
        b.upper = length.to_vec();
        let split_len = length[split] / count;
        b.lower[split] = split_len * i;
        if i != count - 1 {
            b.upper[split] = b.lower[split] + split_len;
        }
        let len = b.length();
        b.stride = vec![1];
        for k in 0..len.len() - 1 {
            b.stride.push(b.stride[k] * len[k]);
        }
        let ptrdiff =
            1 + len.iter().zip(&b.stride).map(|(l, s)| l.wrapping_sub(1).wrapping_mul(*s)).fold(0, usize::wrapping_add);
        b.min_size = b.min_size.max(ptrdiff);
    }
}

/// `hipfftHandle_t`.
#[derive(Default)]
pub struct Handle {
    io: IoType,
    ip_forward: Option<Plan>,
    op_forward: Option<Plan>,
    ip_inverse: Option<Plan>,
    op_inverse: Option<Plan>,
    info: ExecInfo,
    work: u64,
    work_bytes: usize,
    auto_allocate: bool,
    work_needs_free: bool,
    in_length: Vec<usize>,
    in_strides: Vec<usize>,
    in_dist: usize,
    out_length: Vec<usize>,
    out_strides: Vec<usize>,
    out_dist: usize,
    batch: usize,
    scale: f64,
    in_bricks: Vec<HBrick>,
    out_bricks: Vec<HBrick>,
    multi_device: bool,
    /// The load and store callbacks set, and their shared memory bytes (hipFFT's `load_callback_ptrs`,
    /// `load_callback_lds_bytes` and the store ones), handed to the execution info together.
    callbacks: [Callback; 2],
    lds: [usize; 2],
    /// hipFFT's arrays of the callbacks and their data (one per device) by side, which it hands to rocFFT whole.
    arrays: [CallbackArrays; 2],
}

impl Handle {
    /// hipFFT's hand-over of the callbacks to rocFFT's execution info (projects/hipfft/library/src/amd_detail/
    /// hipfft.cpp:1691-1703 of ROCm 7.2.4): the load side, then the store side; rocFFT refuses a side with shared
    /// memory bytes (`rocfft_status_invalid_arg_value`, leaving that side as it was), which hipFFT answers with
    /// `HIPFFT_INVALID_VALUE`.
    fn hand_over_callbacks(&mut self) -> hipfftResult {
        for side in 0..2 {
            if self.lds[side] != 0 {
                return HIPFFT_INVALID_VALUE;
            }
            if side == 0 {
                self.info.load = self.callbacks[0];
                self.info.load_all = self.arrays[0];
            } else {
                self.info.store = self.callbacks[1];
                self.info.store_all = self.arrays[1];
            }
        }
        HIPFFT_SUCCESS
    }
}

impl Handle {
    fn new() -> Self {
        let mut h = Self::default();
        h.auto_allocate = true;
        h.scale = 1.0;
        h
    }

    fn release_work(&mut self) {
        if self.work_needs_free {
            device::free(self.work);
        }
        self.work = 0;
        self.work_needs_free = false;
    }

    fn exec_plan(&self, inplace: bool, direction: c_int) -> Option<&Plan> {
        match direction {
            FORWARD if inplace => self.ip_forward.as_ref(),
            FORWARD => self.op_forward.as_ref(),
            BACKWARD if inplace => self.ip_inverse.as_ref(),
            BACKWARD => self.op_inverse.as_ref(),
            _ => None,
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        self.release_work();
    }
}

/// The handle behind a `hipfftHandle`.
///
/// # Safety
/// `plan` is null or a handle of `hipfftCreate` no other reference uses.
unsafe fn handle<'a>(plan: hipfftHandle) -> Result<&'a mut Handle, hipfftResult> {
    // SAFETY: the caller's.
    unsafe { plan.cast::<Handle>().as_mut() }.ok_or(HIPFFT_INVALID_PLAN)
}

fn result(r: Result<(), hipfftResult>) -> hipfftResult {
    r.err().unwrap_or(HIPFFT_SUCCESS)
}

/// The layout hipFFT's plan-many functions pass to `make_plan`.
struct Layout {
    in_array: u32,
    out_array: u32,
    in_strides: [usize; 3],
    out_strides: [usize; 3],
    in_dist: usize,
    out_dist: usize,
}

/// `hipfftMakePlan_internal`: the handle's plans of `lengths` (fastest first), one per placement and direction its
/// type has, with `layout` (rocFFT's defaults when `None`; recomputed packed strides when `recalc`), and its work
/// area.
fn make_plan(
    h: &mut Handle,
    lengths: &[usize],
    io: IoType,
    batch: usize,
    layout: Option<&mut Layout>,
    work_size: Option<&mut usize>,
    recalc: bool,
) -> Result<(), hipfftResult> {
    let dim = lengths.len();
    // hipFFT's static initializer: rocFFT set up at its first plan (hipfft.cpp:414-425), its status unread. Without
    // ROCm's librocfft that setup fails, and so does every `rocfft_plan_create`, which hipFFT answers with
    // HIPFFT_PARSE_ERROR when no plan was made (hipfft.cpp:60-71, 819-820).
    static SETUP: std::sync::Once = std::sync::Once::new();
    SETUP.call_once(|| {
        crate::rocfft::rocfft_setup();
    });
    let mut descs: [Description; 4] = Default::default(); // ip forward, op forward, ip inverse, op inverse
    // hipFFT's calls into rocFFT (hipfft.cpp:427-886), on rocFFT's trace layer.
    let at = |d: &Description| d as *const Description as *const c_void;
    descs.iter().for_each(|d| calls::description_create(at(d)));
    h.in_length = lengths.to_vec();
    h.out_length = lengths.to_vec();
    if io.real_to_complex() {
        h.out_length[0] = h.out_length[0] / 2 + 1;
    } else if io.complex_to_real() {
        h.in_length[0] = h.in_length[0] / 2 + 1;
    }
    h.batch = batch;
    let set = |d: &mut Description, l: &Layout, is: &[usize], os: &[usize], idist: usize, odist: usize| {
        let none = std::ptr::null();
        let (isp, osp) = (is.as_ptr(), os.as_ptr());
        calls::data_layout(at(d), l.in_array, l.out_array, none, none, dim, isp, idist, dim, osp, odist);
        d.in_array = l.in_array;
        d.out_array = l.out_array;
        d.in_strides = is[..dim].to_vec();
        d.out_strides = os[..dim].to_vec();
        if idist != 0 {
            d.in_dist = idist;
        }
        if odist != 0 {
            d.out_dist = odist;
        }
    };
    if let Some(l) = layout {
        let (mut is, mut os) = (l.in_strides, l.out_strides);
        if recalc {
            // Strides from the lengths: packed, or for the in-place plan of a real transform padded real data.
            let strided = |is: &mut [usize; 3], os: &mut [usize; 3], mut idist: usize, mut odist: usize| {
                for i in 1..dim {
                    is[i] = idist;
                    idist *= lengths[i];
                    os[i] = odist;
                    odist *= lengths[i];
                }
                (idist, odist)
            };
            let half = 1 + lengths[0] / 2;
            if l.in_array == rocfft_array_type_real {
                (l.in_dist, l.out_dist) = strided(&mut is, &mut os, 2 * half, half);
                set(&mut descs[0], l, &is, &os, l.in_dist, l.out_dist);
                (l.in_dist, l.out_dist) = strided(&mut is, &mut os, lengths[0], half);
                set(&mut descs[1], l, &is, &os, l.in_dist, l.out_dist);
            } else if l.out_array == rocfft_array_type_real {
                (l.in_dist, l.out_dist) = strided(&mut is, &mut os, half, 2 * half);
                set(&mut descs[2], l, &is, &os, l.in_dist, l.out_dist);
                (l.in_dist, l.out_dist) = strided(&mut is, &mut os, half, lengths[0]);
                set(&mut descs[3], l, &is, &os, l.in_dist, l.out_dist);
            } else {
                let dist = lengths.iter().product();
                (l.in_dist, l.out_dist) = (dist, dist);
                for d in &mut descs {
                    set(d, l, &is, &os, dist, dist);
                }
            }
        } else {
            for d in &mut descs {
                set(d, l, &is, &os, l.in_dist, l.out_dist);
            }
        }
        h.in_strides = is[..dim].to_vec();
        h.out_strides = os[..dim].to_vec();
        h.in_dist = l.in_dist;
        h.out_dist = l.out_dist;
    } else {
        let (mut id, mut od) = (1, 1);
        h.in_strides.clear();
        h.out_strides.clear();
        for i in 0..dim {
            h.in_strides.push(id);
            h.out_strides.push(od);
            id *= h.in_length[i];
            od *= h.out_length[i];
        }
        h.in_dist = id;
        h.out_dist = od;
    }
    if h.multi_device {
        let with_batch = |l: &[usize]| l.iter().copied().chain([batch]).collect::<Vec<_>>();
        let (il, ol) = (with_batch(&h.in_length), with_batch(&h.out_length));
        let split = |l: &Vec<usize>| if batch > 1 { l.len() - 1 } else { l.len() - 2 };
        set_bricks(&il, &mut h.in_bricks, split(&il));
        set_bricks(&ol, &mut h.out_bricks, split(&ol));
    }
    let field = |bricks: &[HBrick]| Field {
        bricks: bricks
            .iter()
            .map(|b| Brick {
                lower: b.lower.clone(),
                upper: b.upper.clone(),
                stride: b.stride.clone(),
                device: b.device,
            })
            .collect(),
    };
    // The field's creation and its bricks', traced as hipFFT makes them.
    let trace_field = |f: &Field| {
        let fp = f as *const Field as *const c_void;
        calls::field_create(fp);
        for b in &f.bricks {
            let bp = b as *const Brick as *const c_void;
            let (lo, hi, st) = (b.lower.as_ptr(), b.upper.as_ptr(), b.stride.as_ptr());
            calls::brick_create(bp, lo, hi, st, b.lower.len(), b.device);
            calls::add_brick(fp, bp);
            calls::brick_destroy(bp);
        }
        fp
    };
    if !h.in_bricks.is_empty() {
        let f = field(&h.in_bricks);
        let fp = trace_field(&f);
        for i in [1, 3] {
            calls::add_field(true, at(&descs[i]), fp);
        }
        calls::field_destroy(fp);
        descs[1].in_fields.push(f.clone());
        descs[3].in_fields.push(f);
    }
    if !h.out_bricks.is_empty() {
        let f = field(&h.out_bricks);
        let fp = trace_field(&f);
        for i in [0, 2] {
            calls::add_field(true, at(&descs[i]), fp);
            calls::add_field(false, at(&descs[i]), fp);
        }
        for i in [1, 3] {
            calls::add_field(false, at(&descs[i]), fp);
        }
        calls::field_destroy(fp);
        for i in [0, 2] {
            descs[i].in_fields.push(f.clone());
            descs[i].out_fields.push(f.clone());
        }
        for i in [1, 3] {
            descs[i].out_fields.push(f.clone());
        }
    }
    for d in &mut descs {
        if h.scale != 1.0 {
            calls::scale_factor(at(d), h.scale);
        }
        d.scale = h.scale;
    }
    let precision = io.precision();
    let mut created = 0;
    for t in io.transform_types() {
        let forward = t == rocfft_transform_type_complex_forward || t == rocfft_transform_type_real_forward;
        let base = if forward { 0 } else { 2 };
        for (k, placement) in [rocfft_placement_inplace, rocfft_placement_notinplace].into_iter().enumerate() {
            let slot = match (forward, k) {
                (true, 0) => &h.ip_forward,
                (true, _) => &h.op_forward,
                (false, 0) => &h.ip_inverse,
                (false, _) => &h.op_inverse,
            } as *const Option<Plan> as *const c_void;
            let d = at(&descs[base + k]);
            calls::plan_create(slot, placement, t, precision, dim, lengths.as_ptr(), batch, d);
            let plan = Plan::create(placement, t, precision, lengths, batch, Some(&descs[base + k])).ok();
            created += usize::from(plan.is_some());
            match (forward, k) {
                (true, 0) => h.ip_forward = plan,
                (true, _) => h.op_forward = plan,
                (false, 0) => h.ip_inverse = plan,
                (false, _) => h.op_inverse = plan,
            }
        }
    }
    if created == 0 {
        return Err(HIPFFT_PARSE_ERROR);
    }
    h.io = io;
    let mut work = 0;
    let sized = |slot: &Option<Plan>| {
        let p = slot.as_ref()?;
        let n = p.work_bytes();
        calls::work_buffer_size(slot as *const Option<Plan> as *const c_void, &n, n);
        Some(n)
    };
    if !io.complex_to_real() {
        work = [&h.ip_forward, &h.op_forward].into_iter().filter_map(sized).fold(work, usize::max);
    }
    if !io.real_to_complex() {
        work = [&h.ip_inverse, &h.op_inverse].into_iter().filter_map(sized).fold(work, usize::max);
    }
    if let Some(w) = work_size {
        *w = work;
    }
    h.work_bytes = work;
    if work > 0 && h.auto_allocate {
        h.release_work();
        h.work = device::alloc(work).map_err(|_| HIPFFT_ALLOC_FAILED)?;
        h.work_needs_free = true;
        h.info.work = h.work;
        h.info.work_bytes = work;
        calls::work_buffer(&h.info as *const ExecInfo as *const c_void, h.work as *const c_void, work);
    }
    descs.iter().for_each(|d| calls::description_destroy(at(d)));
    Ok(())
}

/// `hipfftMakePlanMany_internal`.
#[allow(clippy::too_many_arguments)]
fn make_plan_many(
    h: &mut Handle,
    n: &[i64],
    inembed: Option<&[i64]>,
    istride: i64,
    idist: i64,
    onembed: Option<&[i64]>,
    ostride: i64,
    odist: i64,
    io: IoType,
    batch: i64,
    work_size: Option<&mut usize>,
) -> Result<(), hipfftResult> {
    let rank = n.len();
    if inembed.is_some() != onembed.is_some()
        || istride < 0
        || idist < 0
        || ostride < 0
        || odist < 0
        || n.iter().any(|&v| v < 0)
        || rank > 3
    {
        return Err(HIPFFT_INVALID_VALUE);
    }
    if inembed.into_iter().chain(onembed).any(|e| e.iter().any(|&v| v < 0)) || batch < 0 {
        return Err(HIPFFT_INVALID_SIZE);
    }
    let lengths: Vec<usize> = n.iter().rev().map(|&v| v as usize).collect();
    let (in_array, out_array) = if io.real_to_complex() {
        (rocfft_array_type_real, rocfft_array_type_hermitian_interleaved)
    } else if io.complex_to_real() {
        (rocfft_array_type_hermitian_interleaved, rocfft_array_type_real)
    } else {
        (rocfft_array_type_complex_interleaved, rocfft_array_type_complex_interleaved)
    };
    let recalc = inembed.is_none() || onembed.is_none();
    let mut is = [1usize; 3];
    let mut os = [1usize; 3];
    for i in 1..rank {
        is[i] = lengths[i - 1] * is[i - 1];
        os[i] = lengths[i - 1] * os[i - 1];
    }
    for (embed, stride, strides) in [(inembed, istride, &mut is), (onembed, ostride, &mut os)] {
        if let Some(e) = embed {
            strides[0] = stride as usize;
            let el: Vec<usize> = e.iter().rev().map(|&v| v as usize).collect();
            for i in 1..rank {
                strides[i] = el[i - 1] * strides[i - 1];
            }
        }
    }
    let mut layout = Layout {
        in_array,
        out_array,
        in_strides: is,
        out_strides: os,
        in_dist: idist as usize,
        out_dist: odist as usize,
    };
    make_plan(h, &lengths, io, batch as usize, Some(&mut layout), work_size, recalc)
}

/// A slice of `n` values at `p` as `i64`s (`None` for null).
///
/// # Safety
/// `p` is null or points at `n` values.
unsafe fn values<T: Copy + Into<i64>>(p: *const T, n: c_int) -> Option<Vec<i64>> {
    // SAFETY: the caller's.
    (!p.is_null()).then(|| unsafe { crate::rocfft::slice(p, n.max(0) as usize) }.iter().map(|&v| v.into()).collect())
}

/// Runs `f` on a new handle that allocates no work area, then destroys it (the size queries).
fn with_temporary(f: impl FnOnce(&mut Handle) -> Result<(), hipfftResult>) -> hipfftResult {
    let mut h = Handle::new();
    h.auto_allocate = false;
    result(f(&mut h))
}

pub fn hipfftPlan1d(plan: Option<&mut hipfftHandle>, nx: c_int, type_: hipfftType, batch: c_int) -> hipfftResult {
    let Some(plan) = plan else { return HIPFFT_INVALID_VALUE };
    let mut h = Box::new(Handle::new());
    let r = make_plan_1d(&mut h, nx, type_, batch, None);
    if r == HIPFFT_SUCCESS {
        *plan = Box::into_raw(h).cast();
    }
    r
}

pub fn hipfftPlan2d(plan: Option<&mut hipfftHandle>, nx: c_int, ny: c_int, type_: hipfftType) -> hipfftResult {
    let Some(plan) = plan else { return HIPFFT_INVALID_VALUE };
    let mut h = Box::new(Handle::new());
    let r = make_plan_2d(&mut h, nx, ny, type_, None);
    if r == HIPFFT_SUCCESS {
        *plan = Box::into_raw(h).cast();
    }
    r
}

pub fn hipfftPlan3d(
    plan: Option<&mut hipfftHandle>,
    nx: c_int,
    ny: c_int,
    nz: c_int,
    type_: hipfftType,
) -> hipfftResult {
    let Some(plan) = plan else { return HIPFFT_INVALID_VALUE };
    let mut h = Box::new(Handle::new());
    let r = make_plan_3d(&mut h, nx, ny, nz, type_, None);
    if r == HIPFFT_SUCCESS {
        *plan = Box::into_raw(h).cast();
    }
    r
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn hipfftPlanMany(
    plan: Option<&mut hipfftHandle>,
    rank: c_int,
    n: *mut c_int,
    inembed: *mut c_int,
    istride: c_int,
    idist: c_int,
    onembed: *mut c_int,
    ostride: c_int,
    odist: c_int,
    type_: hipfftType,
    batch: c_int,
) -> hipfftResult {
    let Some(plan) = plan else { return HIPFFT_INVALID_VALUE };
    let mut h = Box::new(Handle::new());
    // SAFETY: the caller's arrays of `rank` values.
    let r = unsafe {
        many_inner(
            &mut h,
            rank,
            n,
            inembed,
            istride.into(),
            idist.into(),
            onembed,
            ostride.into(),
            odist.into(),
            type_,
            batch.into(),
            None,
        )
    };
    if r == HIPFFT_SUCCESS {
        *plan = Box::into_raw(h).cast();
    }
    r
}

/// `hipfftMakePlanMany` with arrays of `T`.
///
/// # Safety
/// The arrays hold `rank` values or are null.
#[allow(clippy::too_many_arguments)]
unsafe fn many_inner<T: Copy + Into<i64>>(
    h: &mut Handle,
    rank: c_int,
    n: *const T,
    inembed: *const T,
    istride: i64,
    idist: i64,
    onembed: *const T,
    ostride: i64,
    odist: i64,
    type_: hipfftType,
    batch: i64,
    work_size: Option<&mut usize>,
) -> hipfftResult {
    let io = match IoType::from_type(type_) {
        Ok(io) => io,
        Err(e) => return e,
    };
    // SAFETY: the caller's.
    unsafe { many_io(h, rank, n, inembed, istride, idist, onembed, ostride, odist, io, batch, work_size) }
}

/// # Safety
/// As `many_inner`'s.
#[allow(clippy::too_many_arguments)]
unsafe fn many_io<T: Copy + Into<i64>>(
    h: &mut Handle,
    rank: c_int,
    n: *const T,
    inembed: *const T,
    istride: i64,
    idist: i64,
    onembed: *const T,
    ostride: i64,
    odist: i64,
    io: IoType,
    batch: i64,
    work_size: Option<&mut usize>,
) -> hipfftResult {
    if rank < 0 || (rank > 0 && n.is_null()) {
        return HIPFFT_INVALID_VALUE;
    }
    // SAFETY: the caller's.
    let (n, ie, oe) = unsafe { (values(n, rank).unwrap_or_default(), values(inembed, rank), values(onembed, rank)) };
    result(make_plan_many(h, &n, ie.as_deref(), istride, idist, oe.as_deref(), ostride, odist, io, batch, work_size))
}

pub fn hipfftCreate(plan: Option<&mut hipfftHandle>) -> hipfftResult {
    let Some(plan) = plan else { return HIPFFT_INVALID_VALUE };
    let h = Box::into_raw(Box::new(Handle::new()));
    // SAFETY: the handle just made.
    calls::info_create(unsafe { &(*h).info } as *const ExecInfo as *const c_void);
    *plan = h.cast();
    HIPFFT_SUCCESS
}

pub unsafe fn hipfftExtPlanScaleFactor(plan: hipfftHandle, scalefactor: f64) -> hipfftResult {
    // SAFETY: the caller's handle.
    let h = match unsafe { handle(plan) } {
        Ok(h) => h,
        Err(e) => return e,
    };
    if !scalefactor.is_finite() {
        return HIPFFT_INVALID_VALUE;
    }
    h.scale = scalefactor;
    HIPFFT_SUCCESS
}

fn make_plan_1d(h: &mut Handle, nx: c_int, t: hipfftType, batch: c_int, ws: Option<&mut usize>) -> hipfftResult {
    if nx < 0 || batch < 0 {
        return HIPFFT_INVALID_SIZE;
    }
    match IoType::from_type(t) {
        Ok(io) => result(make_plan(h, &[nx as usize], io, batch as usize, None, ws, false)),
        Err(e) => e,
    }
}

fn make_plan_2d(h: &mut Handle, nx: c_int, ny: c_int, t: hipfftType, ws: Option<&mut usize>) -> hipfftResult {
    if nx < 0 || ny < 0 {
        return HIPFFT_INVALID_SIZE;
    }
    match IoType::from_type(t) {
        Ok(io) => result(make_plan(h, &[ny as usize, nx as usize], io, 1, None, ws, false)),
        Err(e) => e,
    }
}

fn make_plan_3d(
    h: &mut Handle,
    nx: c_int,
    ny: c_int,
    nz: c_int,
    t: hipfftType,
    ws: Option<&mut usize>,
) -> hipfftResult {
    if nx < 0 || ny < 0 || nz < 0 {
        return HIPFFT_INVALID_SIZE;
    }
    match IoType::from_type(t) {
        Ok(io) => result(make_plan(h, &[nz as usize, ny as usize, nx as usize], io, 1, None, ws, false)),
        Err(e) => e,
    }
}

pub unsafe fn hipfftMakePlan1d(
    plan: hipfftHandle,
    nx: c_int,
    type_: hipfftType,
    batch: c_int,
    workSize: Option<&mut usize>,
) -> hipfftResult {
    // SAFETY: the caller's handle.
    match unsafe { handle(plan) } {
        Ok(h) => make_plan_1d(h, nx, type_, batch, workSize),
        Err(e) => e,
    }
}

pub unsafe fn hipfftMakePlan2d(
    plan: hipfftHandle,
    nx: c_int,
    ny: c_int,
    type_: hipfftType,
    workSize: Option<&mut usize>,
) -> hipfftResult {
    // SAFETY: the caller's handle.
    match unsafe { handle(plan) } {
        Ok(h) => make_plan_2d(h, nx, ny, type_, workSize),
        Err(e) => e,
    }
}

pub unsafe fn hipfftMakePlan3d(
    plan: hipfftHandle,
    nx: c_int,
    ny: c_int,
    nz: c_int,
    type_: hipfftType,
    workSize: Option<&mut usize>,
) -> hipfftResult {
    // SAFETY: the caller's handle.
    match unsafe { handle(plan) } {
        Ok(h) => make_plan_3d(h, nx, ny, nz, type_, workSize),
        Err(e) => e,
    }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn hipfftMakePlanMany(
    plan: hipfftHandle,
    rank: c_int,
    n: *mut c_int,
    inembed: *mut c_int,
    istride: c_int,
    idist: c_int,
    onembed: *mut c_int,
    ostride: c_int,
    odist: c_int,
    type_: hipfftType,
    batch: c_int,
    workSize: Option<&mut usize>,
) -> hipfftResult {
    // SAFETY: the caller's handle and arrays.
    unsafe {
        match handle(plan) {
            Ok(h) => many_inner(
                h,
                rank,
                n,
                inembed,
                istride.into(),
                idist.into(),
                onembed,
                ostride.into(),
                odist.into(),
                type_,
                batch.into(),
                workSize,
            ),
            Err(e) => e,
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn hipfftMakePlanMany64(
    plan: hipfftHandle,
    rank: c_int,
    n: *mut c_longlong,
    inembed: *mut c_longlong,
    istride: c_longlong,
    idist: c_longlong,
    onembed: *mut c_longlong,
    ostride: c_longlong,
    odist: c_longlong,
    type_: hipfftType,
    batch: c_longlong,
    workSize: Option<&mut usize>,
) -> hipfftResult {
    // SAFETY: the caller's handle and arrays.
    unsafe {
        match handle(plan) {
            Ok(h) => many_inner(h, rank, n, inembed, istride, idist, onembed, ostride, odist, type_, batch, workSize),
            Err(e) => e,
        }
    }
}

pub fn hipfftEstimate1d(nx: c_int, type_: hipfftType, batch: c_int, workSize: Option<&mut usize>) -> hipfftResult {
    get_size_1d(nx, type_, batch, workSize)
}

pub fn hipfftEstimate2d(nx: c_int, ny: c_int, type_: hipfftType, workSize: Option<&mut usize>) -> hipfftResult {
    get_size_2d(nx, ny, type_, workSize)
}

pub fn hipfftEstimate3d(
    nx: c_int,
    ny: c_int,
    nz: c_int,
    type_: hipfftType,
    workSize: Option<&mut usize>,
) -> hipfftResult {
    get_size_3d(nx, ny, nz, type_, workSize)
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn hipfftEstimateMany(
    rank: c_int,
    n: *mut c_int,
    inembed: *mut c_int,
    istride: c_int,
    idist: c_int,
    onembed: *mut c_int,
    ostride: c_int,
    odist: c_int,
    type_: hipfftType,
    batch: c_int,
    workSize: Option<&mut usize>,
) -> hipfftResult {
    // SAFETY: the caller's arrays.
    with_temporary(|h| {
        match unsafe {
            many_inner(
                h,
                rank,
                n,
                inembed,
                istride.into(),
                idist.into(),
                onembed,
                ostride.into(),
                odist.into(),
                type_,
                batch.into(),
                workSize,
            )
        } {
            HIPFFT_SUCCESS => Ok(()),
            e => Err(e),
        }
    })
}

fn get_size_1d(nx: c_int, t: hipfftType, batch: c_int, ws: Option<&mut usize>) -> hipfftResult {
    if nx < 0 || batch < 0 {
        return HIPFFT_INVALID_SIZE;
    }
    with_temporary(|h| match make_plan_1d(h, nx, t, batch, ws) {
        HIPFFT_SUCCESS => Ok(()),
        e => Err(e),
    })
}

fn get_size_2d(nx: c_int, ny: c_int, t: hipfftType, ws: Option<&mut usize>) -> hipfftResult {
    if nx < 0 || ny < 0 {
        return HIPFFT_INVALID_SIZE;
    }
    with_temporary(|h| match make_plan_2d(h, nx, ny, t, ws) {
        HIPFFT_SUCCESS => Ok(()),
        e => Err(e),
    })
}

fn get_size_3d(nx: c_int, ny: c_int, nz: c_int, t: hipfftType, ws: Option<&mut usize>) -> hipfftResult {
    if nx < 0 || ny < 0 || nz < 0 {
        return HIPFFT_INVALID_SIZE;
    }
    with_temporary(|h| match make_plan_3d(h, nx, ny, nz, t, ws) {
        HIPFFT_SUCCESS => Ok(()),
        e => Err(e),
    })
}

/// The size queries make their plan on a temporary handle, as hipFFT does: the handle passed is not used.
pub unsafe fn hipfftGetSize1d(
    _plan: hipfftHandle,
    nx: c_int,
    type_: hipfftType,
    batch: c_int,
    workSize: Option<&mut usize>,
) -> hipfftResult {
    get_size_1d(nx, type_, batch, workSize)
}

pub unsafe fn hipfftGetSize2d(
    _plan: hipfftHandle,
    nx: c_int,
    ny: c_int,
    type_: hipfftType,
    workSize: Option<&mut usize>,
) -> hipfftResult {
    get_size_2d(nx, ny, type_, workSize)
}

pub unsafe fn hipfftGetSize3d(
    _plan: hipfftHandle,
    nx: c_int,
    ny: c_int,
    nz: c_int,
    type_: hipfftType,
    workSize: Option<&mut usize>,
) -> hipfftResult {
    get_size_3d(nx, ny, nz, type_, workSize)
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn hipfftGetSizeMany(
    _plan: hipfftHandle,
    rank: c_int,
    n: *mut c_int,
    inembed: *mut c_int,
    istride: c_int,
    idist: c_int,
    onembed: *mut c_int,
    ostride: c_int,
    odist: c_int,
    type_: hipfftType,
    batch: c_int,
    workSize: Option<&mut usize>,
) -> hipfftResult {
    // SAFETY: the caller's.
    unsafe { hipfftEstimateMany(rank, n, inembed, istride, idist, onembed, ostride, odist, type_, batch, workSize) }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn hipfftGetSizeMany64(
    _plan: hipfftHandle,
    rank: c_int,
    n: *mut c_longlong,
    inembed: *mut c_longlong,
    istride: c_longlong,
    idist: c_longlong,
    onembed: *mut c_longlong,
    ostride: c_longlong,
    odist: c_longlong,
    type_: hipfftType,
    batch: c_longlong,
    workSize: Option<&mut usize>,
) -> hipfftResult {
    // SAFETY: the caller's arrays.
    with_temporary(|h| {
        match unsafe {
            many_inner(h, rank, n, inembed, istride, idist, onembed, ostride, odist, type_, batch, workSize)
        } {
            HIPFFT_SUCCESS => Ok(()),
            e => Err(e),
        }
    })
}

pub unsafe fn hipfftGetSize(plan: hipfftHandle, workSize: Option<&mut usize>) -> hipfftResult {
    // SAFETY: the caller's handle.
    let h = match unsafe { handle(plan) } {
        Ok(h) => h,
        Err(e) => return e,
    };
    let Some(ws) = workSize else { return HIPFFT_INVALID_VALUE };
    *ws = h.work_bytes;
    HIPFFT_SUCCESS
}

pub unsafe fn hipfftSetAutoAllocation(plan: hipfftHandle, autoAllocate: c_int) -> hipfftResult {
    // SAFETY: the caller's handle; hipFFT ignores a null one.
    if let Ok(h) = unsafe { handle(plan) } {
        h.auto_allocate = autoAllocate != 0;
    }
    HIPFFT_SUCCESS
}

pub unsafe fn hipfftSetWorkArea(plan: hipfftHandle, workArea: *mut c_void) -> hipfftResult {
    // SAFETY: the caller's handle.
    let h = match unsafe { handle(plan) } {
        Ok(h) => h,
        Err(e) => return e,
    };
    h.release_work();
    if !workArea.is_null() {
        calls::work_buffer(&h.info as *const ExecInfo as *const c_void, workArea, h.work_bytes);
        h.info.work = workArea as u64;
        h.info.work_bytes = h.work_bytes;
    } else {
        h.info.work = 0;
        h.info.work_bytes = 0;
    }
    HIPFFT_SUCCESS
}

/// Runs `plan` from `input` into `output` (one pointer each, or one per brick).
///
/// # Safety
/// The caller's buffers.
unsafe fn exec(
    plan: Option<&Plan>,
    info: &ExecInfo,
    input: &[u64],
    output: &[u64],
    failure: hipfftResult,
) -> hipfftResult {
    let Some(plan) = plan else { return failure };
    if input.first().is_none_or(|&p| p == 0) || output.first().is_none_or(|&p| p == 0) {
        return HIPFFT_EXEC_FAILED;
    }
    let p = |x: &[u64]| x.as_ptr() as *const c_void;
    calls::execute(plan as *const Plan as *const c_void, p(input), p(output), info as *const ExecInfo as *const c_void);
    // SAFETY: the caller's.
    match unsafe { plan.execute(input, output, info) } {
        Ok(()) => HIPFFT_SUCCESS,
        Err(_) => HIPFFT_EXEC_FAILED,
    }
}

/// # Safety
/// As the exec entry points'.
unsafe fn exec_direction(plan: hipfftHandle, idata: *mut c_void, odata: *mut c_void, direction: c_int) -> hipfftResult {
    // SAFETY: the caller's handle.
    let h = match unsafe { handle(plan) } {
        Ok(h) => h,
        Err(e) => return e,
    };
    let p = h.exec_plan(idata == odata, direction);
    // SAFETY: the caller's buffers.
    unsafe { exec(p, &h.info, &[idata as u64], &[odata as u64], HIPFFT_EXEC_FAILED) }
}

pub unsafe fn hipfftExecC2C(
    plan: hipfftHandle,
    idata: *mut hipfftComplex,
    odata: *mut hipfftComplex,
    direction: c_int,
) -> hipfftResult {
    if direction != FORWARD && direction != BACKWARD {
        return HIPFFT_EXEC_FAILED;
    }
    // SAFETY: the caller's.
    unsafe { exec_direction(plan, idata.cast(), odata.cast(), direction) }
}

pub unsafe fn hipfftExecR2C(plan: hipfftHandle, idata: *mut hipfftReal, odata: *mut hipfftComplex) -> hipfftResult {
    // SAFETY: the caller's.
    unsafe { exec_direction(plan, idata.cast(), odata.cast(), FORWARD) }
}

pub unsafe fn hipfftExecC2R(plan: hipfftHandle, idata: *mut hipfftComplex, odata: *mut hipfftReal) -> hipfftResult {
    // SAFETY: the caller's.
    unsafe { exec_direction(plan, idata.cast(), odata.cast(), BACKWARD) }
}

pub unsafe fn hipfftExecZ2Z(
    plan: hipfftHandle,
    idata: *mut hipfftDoubleComplex,
    odata: *mut hipfftDoubleComplex,
    direction: c_int,
) -> hipfftResult {
    if direction != FORWARD && direction != BACKWARD {
        return HIPFFT_EXEC_FAILED;
    }
    // SAFETY: the caller's.
    unsafe { exec_direction(plan, idata.cast(), odata.cast(), direction) }
}

pub unsafe fn hipfftExecD2Z(
    plan: hipfftHandle,
    idata: *mut hipfftDoubleReal,
    odata: *mut hipfftDoubleComplex,
) -> hipfftResult {
    // SAFETY: the caller's.
    unsafe { exec_direction(plan, idata.cast(), odata.cast(), FORWARD) }
}

pub unsafe fn hipfftExecZ2D(
    plan: hipfftHandle,
    idata: *mut hipfftDoubleComplex,
    odata: *mut hipfftDoubleReal,
) -> hipfftResult {
    // SAFETY: the caller's.
    unsafe { exec_direction(plan, idata.cast(), odata.cast(), BACKWARD) }
}

pub unsafe fn hipfftSetStream(plan: hipfftHandle, stream: hipStream_t) -> hipfftResult {
    // SAFETY: the caller's handle.
    match unsafe { handle(plan) } {
        Ok(h) => {
            calls::stream(&h.info as *const ExecInfo as *const c_void, stream as *const c_void);
            h.info.stream = stream.cast();
            HIPFFT_SUCCESS
        }
        Err(e) => e,
    }
}

pub unsafe fn hipfftDestroy(plan: hipfftHandle) -> hipfftResult {
    if !plan.is_null() {
        // SAFETY: a handle of hipfftCreate (or a plan function), destroyed once.
        let h = unsafe { Box::from_raw(plan.cast::<Handle>()) };
        for slot in [&h.ip_forward, &h.op_forward, &h.ip_inverse, &h.op_inverse] {
            if slot.is_some() {
                calls::plan_destroy(slot as *const Option<Plan> as *const c_void);
            }
        }
        calls::info_destroy(&h.info as *const ExecInfo as *const c_void);
        drop(h);
    }
    HIPFFT_SUCCESS
}

/// hipFFT's version: rocFFT's major, minor and patch, two digits each (10036 for rocFFT 1.0.36).
fn version() -> c_int {
    let digits: String = crate::rocfft::VERSION
        .split('.')
        .take(3)
        .map(|s| if s.len() == 1 { format!("0{s}") } else { s.to_string() })
        .collect();
    digits.parse().unwrap_or(0)
}

pub fn hipfftGetVersion(version_out: Option<&mut c_int>) -> hipfftResult {
    let Some(v) = version_out else { return HIPFFT_INVALID_VALUE };
    *v = version();
    HIPFFT_SUCCESS
}

pub fn hipfftGetProperty(type_: hipfftLibraryPropertyType, value: Option<&mut c_int>) -> hipfftResult {
    let Some(value) = value else { return HIPFFT_INVALID_VALUE };
    let full = version();
    let (major, minor) = (full / 10000, full % 10000 / 100);
    *value = match type_ {
        HIPFFT_MAJOR_VERSION => major,
        HIPFFT_MINOR_VERSION => minor,
        HIPFFT_PATCH_LEVEL => full % 100,
        _ => return HIPFFT_INVALID_VALUE,
    };
    HIPFFT_SUCCESS
}

/// hipFFT checks a callback's type against the plan's precision and kind, then hands the callbacks to rocFFT's
/// execution info (`transform` runs them).
pub unsafe fn hipfftXtSetCallback(
    plan: hipfftHandle,
    callbacks: *mut *mut c_void,
    cbtype: hipfftXtCallbackType,
    callbackData: *mut *mut c_void,
) -> hipfftResult {
    // SAFETY: the caller's handle.
    let h = match unsafe { handle(plan) } {
        Ok(h) => h,
        Err(e) => return e,
    };
    let (single, double) = (h.io.precision() == rocfft_precision_single, h.io.precision() == rocfft_precision_double);
    let (r2c, c2r) = (h.io.real_to_complex(), h.io.complex_to_real());
    let ok = match cbtype {
        HIPFFT_CB_LD_COMPLEX => single && !r2c,
        HIPFFT_CB_LD_COMPLEX_DOUBLE => double && !r2c,
        HIPFFT_CB_LD_REAL => single && r2c,
        HIPFFT_CB_LD_REAL_DOUBLE => double && r2c,
        HIPFFT_CB_ST_COMPLEX => single && !c2r,
        HIPFFT_CB_ST_COMPLEX_DOUBLE => double && !c2r,
        HIPFFT_CB_ST_REAL => single && c2r,
        HIPFFT_CB_ST_REAL_DOUBLE => double && c2r,
        _ => false,
    };
    if !ok {
        return HIPFFT_INVALID_VALUE;
    }
    // SAFETY: hipFFT's arrays, a callback (and its data) per device, or null.
    let cb = unsafe { Callback::first(callbacks, callbackData) };
    let side = usize::from(cbtype > HIPFFT_CB_LD_REAL_DOUBLE);
    h.callbacks[side] = cb;
    h.arrays[side] = CallbackArrays { functions: callbacks as u64, data: callbackData as u64 };
    h.lds[side] = 0;
    h.hand_over_callbacks()
}

pub unsafe fn hipfftXtClearCallback(plan: hipfftHandle, cbtype: hipfftXtCallbackType) -> hipfftResult {
    // SAFETY: the caller's.
    unsafe { hipfftXtSetCallback(plan, std::ptr::null_mut(), cbtype, std::ptr::null_mut()) }
}

/// rocFFT allocates no shared memory for callbacks: hipFFT keeps the size (until the side's callback is set again)
/// and hands it over, so a nonzero one fails here and in later `hipfftXtSetCallback` calls, as in hipFFT
/// (projects/hipfft/library/src/amd_detail/hipfft.cpp:1721-1762 of ROCm 7.2.4).
pub unsafe fn hipfftXtSetCallbackSharedSize(
    plan: hipfftHandle,
    cbtype: hipfftXtCallbackType,
    sharedSize: usize,
) -> hipfftResult {
    // SAFETY: the caller's handle.
    let h = match unsafe { handle(plan) } {
        Ok(h) => h,
        Err(e) => return e,
    };
    // A value past the enumeration falls through hipFFT's switch to the hand-over.
    match cbtype {
        HIPFFT_CB_UNDEFINED => return HIPFFT_INVALID_VALUE,
        t if t < HIPFFT_CB_UNDEFINED => h.lds[usize::from(t > HIPFFT_CB_LD_REAL_DOUBLE)] = sharedSize,
        _ => {}
    }
    h.hand_over_callbacks()
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn hipfftXtMakePlanMany(
    plan: hipfftHandle,
    rank: c_int,
    n: *mut c_longlong,
    inembed: *mut c_longlong,
    istride: c_longlong,
    idist: c_longlong,
    inputType: hipDataType::Type,
    onembed: *mut c_longlong,
    ostride: c_longlong,
    odist: c_longlong,
    outputType: hipDataType::Type,
    batch: c_longlong,
    workSize: Option<&mut usize>,
    executionType: hipDataType::Type,
) -> hipfftResult {
    // SAFETY: the caller's handle.
    let h = match unsafe { handle(plan) } {
        Ok(h) => h,
        Err(e) => return e,
    };
    let io = match IoType::from_types(inputType, outputType, executionType) {
        Ok(io) => io,
        Err(e) => return e,
    };
    // SAFETY: the caller's arrays.
    unsafe { many_io(h, rank, n, inembed, istride, idist, onembed, ostride, odist, io, batch, workSize) }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn hipfftXtGetSizeMany(
    _plan: hipfftHandle,
    rank: c_int,
    n: *mut c_longlong,
    inembed: *mut c_longlong,
    istride: c_longlong,
    idist: c_longlong,
    inputType: hipDataType::Type,
    onembed: *mut c_longlong,
    ostride: c_longlong,
    odist: c_longlong,
    outputType: hipDataType::Type,
    batch: c_longlong,
    workSize: Option<&mut usize>,
    executionType: hipDataType::Type,
) -> hipfftResult {
    let io = match IoType::from_types(inputType, outputType, executionType) {
        Ok(io) => io,
        Err(e) => return e,
    };
    // SAFETY: the caller's arrays.
    with_temporary(|h| {
        match unsafe { many_io(h, rank, n, inembed, istride, idist, onembed, ostride, odist, io, batch, workSize) } {
            HIPFFT_SUCCESS => Ok(()),
            e => Err(e),
        }
    })
}

pub unsafe fn hipfftXtExec(
    plan: hipfftHandle,
    input: *mut c_void,
    output: *mut c_void,
    direction: c_int,
) -> hipfftResult {
    // SAFETY: the caller's handle.
    let h = match unsafe { handle(plan) } {
        Ok(h) => h,
        Err(e) => return e,
    };
    let inplace = input == output;
    let p = if h.io.real_to_complex() || direction == FORWARD {
        h.exec_plan(inplace, FORWARD)
    } else if h.io.complex_to_real() || direction == BACKWARD {
        h.exec_plan(inplace, BACKWARD)
    } else {
        None
    };
    // SAFETY: the caller's buffers.
    unsafe { exec(p, &h.info, &[input as u64], &[output as u64], HIPFFT_INTERNAL_ERROR) }
}

pub unsafe fn hipfftXtSetGPUs(plan: hipfftHandle, count: c_int, gpus: *mut c_int) -> hipfftResult {
    // SAFETY: the caller's handle.
    let h = match unsafe { handle(plan) } {
        Ok(h) => h,
        Err(e) => return e,
    };
    if count <= 0 || gpus.is_null() {
        return HIPFFT_INVALID_VALUE;
    }
    // SAFETY: the caller's `count` devices.
    let gpus = unsafe { crate::rocfft::slice(gpus, count as usize) };
    h.in_bricks = gpus.iter().map(|&device| HBrick { device, ..HBrick::default() }).collect();
    h.out_bricks = h.in_bricks.clone();
    h.multi_device = true;
    HIPFFT_SUCCESS
}

pub unsafe fn hipfftXtMalloc(
    plan: hipfftHandle,
    desc: Option<&mut *mut hipLibXtDesc>,
    format: hipfftXtSubFormat,
) -> hipfftResult {
    // SAFETY: the caller's handle.
    let (Ok(h), Some(desc)) = (unsafe { handle(plan) }, desc) else { return HIPFFT_INVALID_VALUE };
    let (bricks, bits) = match format {
        HIPFFT_XT_FORMAT_INPUT => (&h.in_bricks, bits(h.io.input)),
        HIPFFT_XT_FORMAT_OUTPUT => (&h.out_bricks, bits(h.io.output)),
        HIPFFT_XT_FORMAT_INPLACE => (&h.out_bricks, bits(h.io.input).and_then(|i| bits(h.io.output).map(|o| i.max(o)))),
        _ => return HIPFFT_NOT_IMPLEMENTED,
    };
    let bits = match bits {
        Ok(b) => b,
        Err(e) => return e,
    };
    // SAFETY: plain data, all zero.
    let mut xt: Box<hipXtDesc> = Box::new(unsafe { std::mem::zeroed() });
    xt.nGPUs = bricks.len() as c_int;
    for (i, b) in bricks.iter().enumerate() {
        let Ok(_scope) = device::Scope::enter(b.device) else { return HIPFFT_INTERNAL_ERROR };
        xt.GPUs[i] = b.device;
        xt.size[i] = b.min_size * bits / 8;
        match device::alloc(xt.size[i]) {
            Ok(p) => xt.data[i] = p as *mut c_void,
            Err(_) => {
                for p in &xt.data[..i] {
                    device::free(*p as u64);
                }
                return HIPFFT_INTERNAL_ERROR;
            }
        }
    }
    let lib = hipLibXtDesc {
        version: 0,
        descriptor: Box::into_raw(xt),
        library: hiplibFormat_t::HIPLIB_FORMAT_HIPFFT,
        subFormat: format as c_int,
        libDescriptor: std::ptr::null_mut(),
    };
    *desc = Box::into_raw(Box::new(lib));
    HIPFFT_SUCCESS
}

/// hipFFT's `collapse_contiguous_dims`: dimensions merged while a brick and the field are both contiguous across
/// them, which leaves at most two, the fastest contiguous.
fn collapse(length: &mut Vec<usize>, brick: &mut Vec<usize>, field: &mut Vec<usize>) -> Result<(), hipfftResult> {
    let mut i = length.len() - 1;
    while i != 0 {
        if length[i - 1] * brick[i - 1] == brick[i] && length[i - 1] * field[i - 1] == field[i] {
            length[i - 1] *= length[i];
            length.remove(i);
            brick.remove(i);
            field.remove(i);
        }
        i -= 1;
    }
    if length.len() > 2 || brick[0] != 1 || field[0] != 1 {
        return Err(HIPFFT_INTERNAL_ERROR);
    }
    Ok(())
}

/// Copies between a host array of the plan's layout (`field_stride`, elements of `elem_bits`) and the bricks of
/// a descriptor: to the bricks when `to_device`.
///
/// # Safety
/// `host` holds the plan's data; the descriptor's buffers hold the bricks.
unsafe fn copy_bricks(
    host: *mut c_void,
    xt: &hipXtDesc,
    bricks: &[HBrick],
    field_stride: &[usize],
    elem_bits: usize,
    to_device: bool,
) -> Result<(), hipfftResult> {
    let bytes = |n: usize| elem_bits * n / 8;
    for i in 0..xt.nGPUs.max(0) as usize {
        let b = bricks.get(i).ok_or(HIPFFT_INVALID_VALUE)?;
        let _scope = device::Scope::enter(xt.GPUs[i]).map_err(|_| HIPFFT_INTERNAL_ERROR)?;
        let (mut len, mut bs, mut fs) = (b.length(), b.stride.clone(), field_stride.to_vec());
        collapse(&mut len, &mut bs, &mut fs)?;
        let offset: usize = b.lower.iter().zip(field_stride).map(|(l, s)| l * s).sum();
        let host = host as u64 + bytes(offset) as u64;
        let dev = xt.data[i] as u64;
        let (dst, src) = if to_device { (dev, host) } else { (host, dev) };
        // SAFETY: the caller's.
        let r = unsafe {
            if len.len() == 1 {
                device::copy(dst, src, xt.size[i])
            } else {
                let (dp, sp) = if to_device { (bytes(bs[1]), bytes(fs[1])) } else { (bytes(fs[1]), bytes(bs[1])) };
                device::copy_2d(dst, dp, src, sp, bytes(len[0]), len[1])
            }
        };
        r.map_err(|_| HIPFFT_INTERNAL_ERROR)?;
    }
    Ok(())
}

pub unsafe fn hipfftXtMemcpy(
    plan: hipfftHandle,
    dest: *mut c_void,
    src: *mut c_void,
    type_: hipfftXtCopyType,
) -> hipfftResult {
    // SAFETY: the caller's handle.
    let Ok(h) = (unsafe { handle(plan) }) else { return HIPFFT_INVALID_VALUE };
    if dest.is_null() || src.is_null() {
        return HIPFFT_INVALID_VALUE;
    }
    let layout = |sub: c_int| match sub as u32 {
        HIPFFT_XT_FORMAT_INPUT => Ok(&h.in_bricks),
        HIPFFT_XT_FORMAT_OUTPUT | HIPFFT_XT_FORMAT_INPLACE => Ok(&h.out_bricks),
        _ => Err(HIPFFT_INVALID_VALUE),
    };
    // SAFETY: the caller's descriptors and host arrays.
    let r = unsafe {
        match type_ {
            HIPFFT_COPY_HOST_TO_DEVICE => {
                let d = &*dest.cast::<hipLibXtDesc>();
                let Some(xt) = d.descriptor.as_ref() else { return HIPFFT_INVALID_VALUE };
                let stride: Vec<usize> = h.in_strides.iter().copied().chain([h.in_dist]).collect();
                let bits = match bits(h.io.input) {
                    Ok(b) => b,
                    Err(e) => return e,
                };
                layout(d.subFormat).and_then(|b| copy_bricks(src, xt, b, &stride, bits, true))
            }
            HIPFFT_COPY_DEVICE_TO_HOST => {
                let s = &*src.cast::<hipLibXtDesc>();
                let Some(xt) = s.descriptor.as_ref() else { return HIPFFT_INVALID_VALUE };
                let stride: Vec<usize> = h.out_strides.iter().copied().chain([h.out_dist]).collect();
                let bits = match bits(h.io.output) {
                    Ok(b) => b,
                    Err(e) => return e,
                };
                layout(s.subFormat).and_then(|b| copy_bricks(dest, xt, b, &stride, bits, false))
            }
            HIPFFT_COPY_DEVICE_TO_DEVICE => {
                let (s, d) = (&*src.cast::<hipLibXtDesc>(), &*dest.cast::<hipLibXtDesc>());
                let (Some(sx), Some(dx)) = (s.descriptor.as_ref(), d.descriptor.as_ref()) else {
                    return HIPFFT_INVALID_VALUE;
                };
                if sx.nGPUs != dx.nGPUs {
                    return HIPFFT_INVALID_VALUE;
                }
                (0..sx.nGPUs.max(0) as usize).try_for_each(|i| {
                    let _scope = device::Scope::enter(sx.GPUs[i]).map_err(|_| HIPFFT_INTERNAL_ERROR)?;
                    device::copy(dx.data[i] as u64, sx.data[i] as u64, sx.size[i]).map_err(|_| HIPFFT_INTERNAL_ERROR)
                })
            }
            HIPFFT_COPY_UNDEFINED => Err(HIPFFT_NOT_IMPLEMENTED),
            _ => Err(HIPFFT_INVALID_VALUE),
        }
    };
    result(r)
}

pub unsafe fn hipfftXtFree(desc: *mut hipLibXtDesc) -> hipfftResult {
    if desc.is_null() {
        return HIPFFT_SUCCESS;
    }
    // SAFETY: a descriptor of hipfftXtMalloc, freed once with its buffers.
    unsafe {
        let d = Box::from_raw(desc);
        if !d.descriptor.is_null() {
            let xt = Box::from_raw(d.descriptor);
            for i in 0..xt.nGPUs.max(0) as usize {
                if let Ok(_scope) = device::Scope::enter(xt.GPUs[i]) {
                    device::free(xt.data[i] as u64);
                }
            }
        }
    }
    HIPFFT_SUCCESS
}

/// Runs the handle's plan for `direction` on descriptors, one buffer per brick.
///
/// # Safety
/// The caller's handle and descriptors.
unsafe fn exec_descriptor(
    plan: hipfftHandle,
    input: *mut hipLibXtDesc,
    output: *mut hipLibXtDesc,
    direction: c_int,
) -> hipfftResult {
    // SAFETY: the caller's handle.
    let h = match unsafe { handle(plan) } {
        Ok(h) => h,
        Err(e) => return e,
    };
    let p = h.exec_plan(input == output, direction);
    // SAFETY: the caller's descriptors.
    let (Some(i), Some(o)) = (unsafe { input.as_ref() }, unsafe { output.as_ref() }) else {
        return HIPFFT_EXEC_FAILED;
    };
    // SAFETY: as above.
    let (Some(ix), Some(ox)) = (unsafe { i.descriptor.as_ref() }, unsafe { o.descriptor.as_ref() }) else {
        return HIPFFT_EXEC_FAILED;
    };
    let ptrs = |x: &hipXtDesc| x.data[..x.nGPUs.clamp(0, 64) as usize].iter().map(|&p| p as u64).collect::<Vec<_>>();
    let Some(p) = p else { return HIPFFT_EXEC_FAILED };
    let (ins, outs) = (ptrs(ix), ptrs(ox));
    let info = &h.info as *const ExecInfo as *const c_void;
    calls::execute(p as *const Plan as *const c_void, ins.as_ptr().cast(), outs.as_ptr().cast(), info);
    // SAFETY: the descriptors' buffers hold the bricks.
    match unsafe { p.execute(&ins, &outs, &h.info) } {
        Ok(()) => HIPFFT_SUCCESS,
        Err(_) => HIPFFT_EXEC_FAILED,
    }
}

pub unsafe fn hipfftXtExecDescriptorC2C(
    plan: hipfftHandle,
    input: *mut hipLibXtDesc,
    output: *mut hipLibXtDesc,
    direction: c_int,
) -> hipfftResult {
    // SAFETY: the caller's.
    unsafe { exec_descriptor(plan, input, output, direction) }
}

pub unsafe fn hipfftXtExecDescriptorR2C(
    plan: hipfftHandle,
    input: *mut hipLibXtDesc,
    output: *mut hipLibXtDesc,
) -> hipfftResult {
    // SAFETY: the caller's.
    unsafe { exec_descriptor(plan, input, output, FORWARD) }
}

pub unsafe fn hipfftXtExecDescriptorC2R(
    plan: hipfftHandle,
    input: *mut hipLibXtDesc,
    output: *mut hipLibXtDesc,
) -> hipfftResult {
    // SAFETY: the caller's.
    unsafe { exec_descriptor(plan, input, output, BACKWARD) }
}

pub unsafe fn hipfftXtExecDescriptorZ2Z(
    plan: hipfftHandle,
    input: *mut hipLibXtDesc,
    output: *mut hipLibXtDesc,
    direction: c_int,
) -> hipfftResult {
    // SAFETY: the caller's.
    unsafe { exec_descriptor(plan, input, output, direction) }
}

pub unsafe fn hipfftXtExecDescriptorD2Z(
    plan: hipfftHandle,
    input: *mut hipLibXtDesc,
    output: *mut hipLibXtDesc,
) -> hipfftResult {
    // SAFETY: the caller's.
    unsafe { exec_descriptor(plan, input, output, FORWARD) }
}

pub unsafe fn hipfftXtExecDescriptorZ2D(
    plan: hipfftHandle,
    input: *mut hipLibXtDesc,
    output: *mut hipLibXtDesc,
) -> hipfftResult {
    // SAFETY: the caller's.
    unsafe { exec_descriptor(plan, input, output, BACKWARD) }
}

pub unsafe fn hipfftXtExecDescriptor(
    plan: hipfftHandle,
    input: *mut hipLibXtDesc,
    output: *mut hipLibXtDesc,
    direction: c_int,
) -> hipfftResult {
    // SAFETY: the caller's.
    unsafe { exec_descriptor(plan, input, output, direction) }
}
