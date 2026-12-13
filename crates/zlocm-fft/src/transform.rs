//! rocFFT's model of a transform, run on cuFFT: a plan of a placement, transform type, precision, lengths (fastest
//! dimension first, at most three) and batch, with a description of each side's memory (array type, offsets,
//! strides, distance, or fields of bricks), a scale factor, and an execution info (stream, work buffer, callbacks).
//! hipFFT and hipFFTW build on it as they do on rocFFT.
//!
//! A plan whose two sides cuFFT can address (interleaved data, strides each a multiple of the previous one, no
//! fields) runs as one cuFFT transform on the user's buffers from the description's offsets on, followed by a
//! scaling pass when the scale factor is not 1. rocFFT's multi-device plan runs on cuFFT on each brick's device
//! (`multi`); other plans with fields gather their bricks into the description's layout, run ROCm's plan of the
//! transform without fields there and scatter the result (`Run::Fields`); the rest (half precision, planar data,
//! other strides, callbacks) runs on ROCm's own plan (`real`).

#![allow(non_upper_case_globals)]

use crate::cufft;
use crate::device::{self, Scope};
use crate::multi;
use crate::real;
use std::collections::BTreeMap;
use std::ffi::{c_int, c_void};
use std::sync::Arc;
use zlocm_cuda::CUstream;
use zlocm_fft_sys::rocfft_array_type_e::*;
use zlocm_fft_sys::rocfft_precision_e::*;
use zlocm_fft_sys::rocfft_result_placement_e::*;
use zlocm_fft_sys::rocfft_status_e::*;
use zlocm_fft_sys::rocfft_transform_type_e::*;
use zlocm_kernels::{Kernels, Shape, args};

static KERNELS: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/fft.fatbin")));

/// A rocFFT status (`rocfft_status`).
pub type Status = u32;

/// A part of a field: the index range `[lower, upper)` of the field it holds (FFT dimensions fastest first, then
/// the batch), its strides in its own memory, and its device.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Brick {
    pub lower: Vec<usize>,
    pub upper: Vec<usize>,
    pub stride: Vec<usize>,
    pub device: c_int,
}

impl Brick {
    pub fn length(&self) -> Vec<usize> {
        self.lower.iter().zip(&self.upper).map(|(l, u)| u.saturating_sub(*l)).collect()
    }

    pub(crate) fn count(&self) -> usize {
        self.length().iter().product()
    }

    pub(crate) fn intersect(&self, other: &Brick) -> Brick {
        Brick {
            lower: self.lower.iter().zip(&other.lower).map(|(a, b)| *a.max(b)).collect(),
            upper: self.upper.iter().zip(&other.upper).map(|(a, b)| *a.min(b)).collect(),
            ..Brick::default()
        }
    }
}

/// The bricks a side's data is split into, one buffer pointer each at execution, in this order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Field {
    pub bricks: Vec<Brick>,
}

/// `rocfft_plan_description`: how each side lies in memory, and the scale factor.
#[derive(Clone, Debug, PartialEq)]
pub struct Description {
    pub in_array: u32,
    pub out_array: u32,
    pub in_offset: [usize; 2],
    pub out_offset: [usize; 2],
    pub in_strides: Vec<usize>,
    pub out_strides: Vec<usize>,
    pub in_dist: usize,
    pub out_dist: usize,
    pub scale: f64,
    pub in_fields: Vec<Field>,
    pub out_fields: Vec<Field>,
    /// `rocfft_comm_type` of `rocfft_plan_description_set_comm`, kept even when the type is refused, as rocFFT does.
    pub comm_type: u32,
}

impl Default for Description {
    fn default() -> Self {
        Self {
            in_array: rocfft_array_type_unset,
            out_array: rocfft_array_type_unset,
            in_offset: [0; 2],
            out_offset: [0; 2],
            in_strides: Vec::new(),
            out_strides: Vec::new(),
            in_dist: 0,
            out_dist: 0,
            scale: 1.0,
            in_fields: Vec::new(),
            out_fields: Vec::new(),
            comm_type: zlocm_fft_sys::rocfft_comm_type_e::rocfft_comm_none,
        }
    }
}

/// A load or store callback: a device function of the program's code and its data (`function` 0: none).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Callback {
    pub function: u64,
    pub data: u64,
}

impl Callback {
    /// The first of rocFFT's and hipFFT's arrays of callbacks and their data (one per device), either null.
    ///
    /// # Safety
    /// Each array is null or holds a pointer.
    pub unsafe fn first(functions: *const *mut c_void, data: *const *mut c_void) -> Self {
        // SAFETY: the caller's.
        let at = |p: *const *mut c_void| if p.is_null() { 0 } else { unsafe { *p as u64 } };
        Self { function: at(functions), data: at(data) }
    }
}

/// rocFFT's arrays of callbacks and of their data as the program passed them (0: none), read at execution: one
/// entry per brick of a side's fields, in the order the bricks were added, or one for a side without fields.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CallbackArrays {
    pub functions: u64,
    pub data: u64,
}

impl CallbackArrays {
    /// The entries at `index` of the arrays (0 for a null array).
    ///
    /// # Safety
    /// Each array is null or holds more than `index` pointers.
    unsafe fn at(&self, index: usize) -> Callback {
        // SAFETY: the caller's.
        let at = |p: u64| if p == 0 { 0 } else { unsafe { *(p as *const u64).add(index) } };
        Callback { function: at(self.functions), data: at(self.data) }
    }
}

/// `rocfft_execution_info`: the stream, the work buffer and the callbacks of an execution. `load` and `store` are
/// the callbacks of sides without fields; `load_all` and `store_all`, when set (rocFFT's setters), are rocFFT's
/// arrays, which give the callbacks of sides with fields.
#[derive(Clone, Copy, Debug)]
pub struct ExecInfo {
    pub work: u64,
    pub work_bytes: usize,
    pub stream: CUstream,
    pub load: Callback,
    pub store: Callback,
    pub load_all: CallbackArrays,
    pub store_all: CallbackArrays,
}

impl Default for ExecInfo {
    fn default() -> Self {
        Self {
            work: 0,
            work_bytes: 0,
            stream: std::ptr::null_mut(),
            load: Callback::default(),
            store: Callback::default(),
            load_all: CallbackArrays::default(),
            store_all: CallbackArrays::default(),
        }
    }
}

pub fn is_planar(array: u32) -> bool {
    array == rocfft_array_type_complex_planar || array == rocfft_array_type_hermitian_planar
}

/// Bytes of a real value of `precision`.
pub fn real_bytes(precision: u32) -> usize {
    match precision {
        rocfft_precision_half => 2,
        rocfft_precision_double => 8,
        _ => 4,
    }
}

/// `strided_copy`'s precision code.
fn kernel_precision(precision: u32) -> i32 {
    match precision {
        rocfft_precision_half => 0,
        rocfft_precision_double => 2,
        _ => 1,
    }
}

/// One side of a `strided_copy` (`Side` of `cu/fft.cu`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct KSide {
    ptr: [u64; 2],
    pub(crate) stride: [i64; 4],
    kind: i32,
    precision: i32,
}

/// `Copy` of `cu/fft.cu`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct KCopy {
    src: KSide,
    dst: KSide,
    length: [u64; 4],
    scale: f64,
}

impl KSide {
    /// Data of `array` type and `precision` at `ptrs` (one, or two for planar), from `offset` with `strides`
    /// (fastest first; the batch's last).
    pub(crate) fn new(array: u32, precision: u32, ptrs: [u64; 2], offset: [usize; 2], strides: &[usize]) -> Self {
        let real = real_bytes(precision) as u64;
        let (kind, ptr) = match array {
            rocfft_array_type_real => (0, [ptrs[0] + offset[0] as u64 * real, 0]),
            a if is_planar(a) => (2, [ptrs[0] + offset[0] as u64 * real, ptrs[1] + offset[1] as u64 * real]),
            _ => (1, [ptrs[0] + offset[0] as u64 * 2 * real, 0]),
        };
        let stride = if strides.is_empty() { [0; 4] } else { to4(strides, strides.len() - 1, 0).map(|s| s as i64) };
        Self { ptr, stride, kind, precision: kernel_precision(precision) }
    }
}

/// Lengths fastest first with the batch, padded to four with ones.
fn lengths4(lengths: &[usize], batch: usize) -> [u64; 4] {
    let v: Vec<usize> = lengths.iter().copied().chain([batch]).collect();
    to4(&v, lengths.len(), 1).map(|l| l as u64)
}

/// Copies `length` elements from `src` to `dst` on `stream`, multiplied by `scale`.
pub(crate) fn launch_copy(
    src: KSide,
    dst: KSide,
    length: [u64; 4],
    scale: f64,
    stream: CUstream,
) -> Result<(), Status> {
    let n: u64 = length.iter().product();
    if n == 0 {
        return Ok(());
    }
    let copy = KCopy { src, dst, length, scale };
    let mut shape = Shape::linear(n, 256);
    shape.grid.0 = shape.grid.0.min(65_535);
    // SAFETY: `strided_copy` takes one `Copy`; the pointers in it are the plan's buffers, valid for the layouts.
    unsafe { KERNELS.launch("strided_copy", shape, stream, &args![copy]) }.map_err(|_| rocfft_status_failure)
}

/// How a plan runs.
enum Run {
    /// One cuFFT transform on the user's buffers.
    Direct(Arc<cufft::Plan>),
    /// rocFFT's optimized multi-device plan, each brick transformed on its device (`multi`).
    Multi(Box<multi::MultiPlan>),
    /// ROCm's own rocFFT plan (`real`), for what cuFFT does not compute as rocFFT does.
    Real,
    /// Fields outside the multi-device plan: the bricks gathered into the description's layout on the plan's
    /// device, ROCm's plan of the transform without fields run there, its result scattered to the bricks.
    Fields(Box<FieldsRun>),
}

/// A plan of `Run::Fields`: the gather and scatter items around the transform, and the temporary buffers the
/// transform reads and writes (`None`: the user's buffers of that side).
struct FieldsRun {
    plan: multi::MultiPlan,
    input: Option<usize>,
    output: Option<usize>,
    /// The work area of ROCm's plan, the plan's own where its work buffer size is not ROCm's plan's (a multi-device
    /// plan's, 0); 0 otherwise, the execution's work buffer serving.
    work: u64,
    device: c_int,
}

impl Drop for FieldsRun {
    fn drop(&mut self) {
        if self.work != 0
            && let Ok(_scope) = Scope::enter(self.device)
        {
            device::free(self.work);
        }
    }
}

/// `rocfft_plan`.
pub struct Plan {
    pub placement: u32,
    pub kind: u32,
    pub precision: u32,
    pub rank: usize,
    /// The input side's lengths (for a real inverse transform, the Hermitian ones).
    pub lengths: Vec<usize>,
    /// The output side's lengths.
    pub out_lengths: Vec<usize>,
    pub batch: usize,
    /// The description with rocFFT's defaults filled in.
    pub desc: Description,
    /// The device the plan was made on, where it runs.
    pub device: c_int,
    /// How it runs, once built.
    run: Option<Run>,
    /// ROCm's own rocFFT plan of the same arguments (`real`): its work buffer size is the plan's, and it runs what
    /// cuFFT does not compute as rocFFT does. Taken out only to be destroyed first.
    real: Option<real::RealPlan>,
    /// The cuFFT work area a direct transform runs with when the work buffer is rocFFT's size, allocated with the
    /// plan.
    cufft_work: u64,
    /// The gathered form of a multi-device plan, for its executions with callbacks: made at the first.
    gathered: std::sync::OnceLock<Result<Box<FieldsRun>, Status>>,
}

impl Drop for Plan {
    fn drop(&mut self) {
        // ROCm's plan is destroyed in the caller's context, as it was made.
        drop(self.real.take());
        let _scope = Scope::enter(self.device);
        device::free(self.cufft_work);
    }
}

fn is_real(kind: u32) -> bool {
    kind == rocfft_transform_type_real_forward || kind == rocfft_transform_type_real_inverse
}

impl Description {
    /// rocFFT's `init_defaults`: array types, strides and distances left unset.
    fn init_defaults(&mut self, kind: u32, placement: u32, lengths: &[usize], out_lengths: &[usize]) {
        let rank = lengths.len();
        if self.in_array == rocfft_array_type_unset {
            self.in_array = match kind {
                rocfft_transform_type_real_inverse => rocfft_array_type_hermitian_interleaved,
                rocfft_transform_type_real_forward => rocfft_array_type_real,
                _ => rocfft_array_type_complex_interleaved,
            };
        }
        if self.out_array == rocfft_array_type_unset {
            self.out_array = match kind {
                rocfft_transform_type_real_forward => rocfft_array_type_hermitian_interleaved,
                rocfft_transform_type_real_inverse => rocfft_array_type_real,
                _ => rocfft_array_type_complex_interleaved,
            };
        }
        let inplace = placement == rocfft_placement_inplace;
        if self.in_strides.is_empty() {
            self.in_strides.push(1);
            if kind == rocfft_transform_type_real_forward && inplace {
                let mut dist = 2 * out_lengths[0];
                for l in &lengths[1..] {
                    self.in_strides.push(dist);
                    dist *= l;
                }
            } else {
                for i in 1..rank {
                    self.in_strides.push(lengths[i - 1] * self.in_strides[i - 1]);
                }
            }
        }
        if self.out_strides.is_empty() {
            self.out_strides.push(1);
            if kind == rocfft_transform_type_real_inverse && inplace {
                let mut dist = 2 * lengths[0];
                for l in &lengths[1..] {
                    self.out_strides.push(dist);
                    dist *= l;
                }
            } else {
                for i in 1..rank {
                    self.out_strides.push(out_lengths[i - 1] * self.out_strides[i - 1]);
                }
            }
        }
        if self.in_dist == 0 {
            self.in_dist = if kind == rocfft_transform_type_real_forward && rank == 1 && inplace {
                2 * (lengths[0] / 2 + 1) * self.in_strides[0]
            } else {
                lengths[rank - 1] * self.in_strides[rank - 1]
            };
        }
        if self.out_dist == 0 {
            self.out_dist = if kind == rocfft_transform_type_real_inverse && rank == 1 && inplace {
                2 * lengths[0] * self.out_strides[0]
            } else {
                out_lengths[rank - 1] * self.out_strides[rank - 1]
            };
        }
    }
}

/// rocFFT's `check_array_type_validity`.
fn check_array_types(kind: u32, placement: u32, desc: &Description) -> Result<(), Status> {
    let (i, o) = (desc.in_array, desc.out_array);
    let inplace = placement == rocfft_placement_inplace;
    let complex = |a| a == rocfft_array_type_complex_interleaved || a == rocfft_array_type_complex_planar;
    let hermitian = |a| a == rocfft_array_type_hermitian_interleaved || a == rocfft_array_type_hermitian_planar;
    let ok = match kind {
        rocfft_transform_type_complex_forward | rocfft_transform_type_complex_inverse => {
            complex(i) && complex(o) && (!inplace || i == o)
        }
        rocfft_transform_type_real_forward => {
            i == rocfft_array_type_real && hermitian(o) && (!inplace || o == rocfft_array_type_hermitian_interleaved)
        }
        _ => o == rocfft_array_type_real && hermitian(i) && (!inplace || i == rocfft_array_type_hermitian_interleaved),
    };
    if ok { Ok(()) } else { Err(rocfft_status_invalid_array_type) }
}

/// Whether brick `b` has rank + 1 dimensions and lies inside the field of `lengths` and `batch`.
fn brick_inside(lengths: &[usize], batch: usize, b: &Brick) -> bool {
    let n = lengths.len() + 1;
    if b.lower.len() != n || b.upper.len() != n || b.stride.len() != n {
        return false;
    }
    let whole =
        Brick { lower: vec![0; n], upper: lengths.iter().copied().chain([batch]).collect(), ..Brick::default() };
    let inside = b.intersect(&whole);
    inside.lower == b.lower && inside.upper == b.upper
}

/// rocFFT's `ValidateFields` for one side: bricks of rank + 1 dimensions inside the field, not overlapping,
/// covering it.
fn validate_field(lengths: &[usize], batch: usize, field: &Field) -> bool {
    for (i, b) in field.bricks.iter().enumerate() {
        if !brick_inside(lengths, batch, b) || field.bricks[i + 1..].iter().any(|o| b.intersect(o).count() != 0) {
            return false;
        }
    }
    let whole: usize = lengths.iter().product::<usize>() * batch;
    field.bricks.iter().map(Brick::count).sum::<usize>() == whole
}

/// rocFFT's checks of one side's fields at plan creation: the first field is validated (`ValidateFields`,
/// projects/rocfft/library/src/plan.cpp:3290-3362 of ROCm 7.2.4, which checks `inFields.front()` and
/// `outFields.front()` only) and may not be planar (`fields must be not be planar`, plan.cpp:1620-1625). rocFFT
/// leaves further fields unchecked; zlocm requires their bricks to lie inside the field, so that no copy leaves its
/// buffers, and numbers the bricks' pointers across the fields (`Graph::fields`).
fn check_fields(lengths: &[usize], batch: usize, array: u32, fields: &[Field]) -> Result<(), Status> {
    let Some(first) = fields.first() else { return Ok(()) };
    if !validate_field(lengths, batch, first) || is_planar(array) {
        return Err(rocfft_status_failure);
    }
    if fields[1..].iter().flat_map(|f| &f.bricks).all(|b| brick_inside(lengths, batch, b)) {
        Ok(())
    } else {
        Err(rocfft_status_failure)
    }
}

/// cuFFT's advanced layout of data with `lengths` and `strides` (fastest first): the storage lengths slowest first
/// and the element stride; `None` when each stride is not a multiple of the previous one at least its length.
fn cufft_layout(lengths: &[usize], strides: &[usize]) -> Option<(Vec<i64>, i64)> {
    let rank = lengths.len();
    if strides[0] == 0 {
        return None;
    }
    let mut embed = vec![lengths[rank - 1] as i64];
    for k in (0..rank - 1).rev() {
        if !strides[k + 1].is_multiple_of(strides[k]) || strides[k + 1] / strides[k] < lengths[k] {
            return None;
        }
        embed.push((strides[k + 1] / strides[k]) as i64);
    }
    Some((embed, strides[0] as i64))
}

/// `cudaDataType`s of input, output and execution of a transform of `kind` in `precision`.
pub(crate) fn cufft_types(kind: u32, precision: u32) -> (u32, u32, u32) {
    use cufft::dtype::*;
    let (r, c) = match precision {
        rocfft_precision_half => (R_16F, C_16F),
        rocfft_precision_double => (R_64F, C_64F),
        _ => (R_32F, C_32F),
    };
    match kind {
        rocfft_transform_type_real_forward => (r, c, c),
        rocfft_transform_type_real_inverse => (c, r, c),
        _ => (c, c, c),
    }
}

impl Plan {
    /// `rocfft_plan_create`.
    ///
    /// No plan of a length of 0 or of no dimensions is made (`rocfft_status_invalid_dimensions`): ROCm 7.2.4's
    /// rocFFT checks neither, does not return from a plan of a length of 0, and reads before its lengths without
    /// dimensions. ROCm's plan beside a plan with fields is made without them: zlocm gathers and scatters them
    /// around it (`Run::Fields`), or runs rocFFT's multi-device plan on cuFFT, gathering and scattering around ROCm's
    /// plan for an execution with callbacks.
    #[allow(clippy::too_many_arguments)]
    pub fn create(
        placement: u32,
        kind: u32,
        precision: u32,
        lengths: &[usize],
        batch: usize,
        description: Option<&Description>,
    ) -> Result<Plan, Status> {
        let rank = lengths.len();
        if rank == 0 || (rank <= 3 && lengths.contains(&0)) {
            if real::lib().is_none() {
                return Err(real::absent());
            }
            return Err(rocfft_status_invalid_dimensions);
        }
        let fields = description.is_some_and(|d| !d.in_fields.is_empty() || !d.out_fields.is_empty());
        // ROCm's rocFFT decides what it accepts; without it zlocm makes no plan (`real::absent`). A plan with fields
        // has zlocm's checks, which are rocFFT's, first: ROCm's plan of it is made once zlocm knows how it runs.
        let real = if fields && rank <= 3 {
            None
        } else {
            Some(real::RealPlan::create(placement, kind, precision, lengths, batch, description)?)
        };
        if rank > 3 {
            return Err(rocfft_status_invalid_dimensions);
        }
        if kind > rocfft_transform_type_real_inverse
            || precision > rocfft_precision_half
            || placement > rocfft_placement_notinplace
        {
            return Err(rocfft_status_invalid_arg_value);
        }
        let mut lengths = lengths.to_vec();
        let mut out_lengths = lengths.clone();
        if is_real(kind) {
            out_lengths[0] = out_lengths[0] / 2 + 1;
        }
        if kind == rocfft_transform_type_real_inverse {
            std::mem::swap(&mut lengths, &mut out_lengths);
        }
        let mut desc = description.cloned().unwrap_or_default();
        desc.init_defaults(kind, placement, &lengths, &out_lengths);
        if desc.in_strides.len() < rank || desc.out_strides.len() < rank {
            return Err(rocfft_status_invalid_strides);
        }
        desc.in_strides.truncate(rank);
        desc.out_strides.truncate(rank);
        let mut plan = Plan {
            placement,
            kind,
            precision,
            rank,
            lengths,
            out_lengths,
            batch,
            desc,
            device: device::current(),
            run: None,
            real,
            cufft_work: 0,
            gathered: std::sync::OnceLock::new(),
        };
        plan.sort();
        check_array_types(kind, placement, &plan.desc)?;
        crate::log::bench(|| crate::log::bench_command(&plan));
        check_fields(&plan.lengths, batch, plan.desc.in_array, &plan.desc.in_fields)?;
        check_fields(&plan.out_lengths, batch, plan.desc.out_array, &plan.desc.out_fields)?;
        // Multi-process transforms need fields on both sides (plan.cpp:3364-3367); the type stays set when
        // `rocfft_plan_description_set_comm` refused it.
        if plan.desc.comm_type != zlocm_fft_sys::rocfft_comm_type_e::rocfft_comm_none
            && (plan.desc.in_fields.is_empty() || plan.desc.out_fields.is_empty())
        {
            return Err(rocfft_status_failure);
        }
        let _scope = Scope::enter(plan.device).map_err(|_| rocfft_status_failure)?;
        if fields {
            let (inner_placement, inner) = plan.without_fields();
            plan.real = Some(real::RealPlan::create(
                inner_placement,
                kind,
                precision,
                plan.fft_lengths(),
                batch,
                Some(&inner),
            )?);
            let run = match precision {
                rocfft_precision_half => None,
                _ => plan.build_multi()?,
            };
            let run = match run {
                Some(m) => m,
                None => Run::Fields(plan.build_fields()?),
            };
            plan.run = Some(run);
            return Ok(plan);
        }
        // ROCm's rocFFT runs half precision (in half arithmetic, at any length) and whatever cuFFT cannot address
        // or plan as its own plan does; cuFFT runs the rest.
        let run = match precision {
            rocfft_precision_half => Run::Real,
            _ => plan.build().ok().flatten().unwrap_or(Run::Real),
        };
        if let Run::Direct(p) = &run
            && p.work > 0
        {
            plan.cufft_work = device::alloc(p.work).map_err(|_| rocfft_status_failure)?;
        }
        plan.run = Some(run);
        Ok(plan)
    }

    /// The placement and description of the transform of this plan without fields, from and into the layouts the
    /// description gives (its strides and distances, filled in and sorted; no offsets): in place when the plan is
    /// in place with fields on both sides, else out of place.
    fn without_fields(&self) -> (u32, Description) {
        let d = &self.desc;
        let both = !d.in_fields.is_empty() && !d.out_fields.is_empty();
        let placement = if self.placement == rocfft_placement_inplace && both {
            rocfft_placement_inplace
        } else {
            rocfft_placement_notinplace
        };
        let inner = Description {
            in_array: d.in_array,
            out_array: d.out_array,
            in_strides: d.in_strides.clone(),
            out_strides: d.out_strides.clone(),
            in_dist: d.in_dist,
            out_dist: d.out_dist,
            scale: d.scale,
            ..Description::default()
        };
        (placement, inner)
    }

    /// The `Run::Fields` of this plan: each side with fields gathered or scattered in the description's layout.
    fn build_fields(&self) -> Result<Box<FieldsRun>, Status> {
        let d = &self.desc;
        let real = real_bytes(self.precision);
        let batch = self.batch;
        fn side<'a>(
            fields: &'a [Field],
            lengths: &[usize],
            strides: &[usize],
            dist: usize,
            array: u32,
            batch: usize,
            real: usize,
        ) -> Option<multi::FieldSide<'a>> {
            (!fields.is_empty()).then(|| multi::FieldSide {
                fields,
                length: lengths.iter().copied().chain([batch]).collect(),
                stride: strides.iter().copied().chain([dist]).collect(),
                real: array == rocfft_array_type_real,
                elem: if array == rocfft_array_type_real { real } else { 2 * real },
            })
        }
        let input = side(&d.in_fields, &self.lengths, &d.in_strides, d.in_dist, d.in_array, batch, real);
        let output = side(&d.out_fields, &self.out_lengths, &d.out_strides, d.out_dist, d.out_array, batch, real);
        let in_place = self.placement == rocfft_placement_inplace;
        let f = multi::Graph::fields(self.device, input.as_ref(), output.as_ref(), in_place);
        let plan = multi::MultiPlan::new(f.graph, self.precision, self.direction(), 1.0)?;
        Ok(Box::new(FieldsRun { plan, input: f.input, output: f.output, work: 0, device: self.device }))
    }

    /// rocFFT's `sort`: dimensions reordered fastest first by input stride when the output strides agree (a
    /// real transform's first dimension stays), and trailing dimensions of length 1 dropped.
    fn sort(&mut self) {
        let start = usize::from(is_real(self.kind));
        let mut dims: Vec<_> = (start..self.rank)
            .map(|d| (self.lengths[d], self.out_lengths[d], self.desc.in_strides[d], self.desc.out_strides[d]))
            .collect();
        if dims.is_empty() {
            return;
        }
        let key = |on_in: bool| {
            move |a: &(usize, usize, usize, usize), b: &(usize, usize, usize, usize)| {
                use std::cmp::Ordering::*;
                if a.0 == 1 && b.0 != 1 {
                    return Greater;
                }
                if b.0 == 1 && a.0 != 1 {
                    return Less;
                }
                if on_in { a.2.cmp(&b.2) } else { a.3.cmp(&b.3) }
            }
        };
        dims.sort_by(key(true));
        let by_out = key(false);
        if dims.windows(2).any(|w| by_out(&w[1], &w[0]) == std::cmp::Ordering::Less) {
            return;
        }
        while dims.len() > 1 && dims.last().is_some_and(|d| d.0 == 1) {
            self.rank -= 1;
            dims.pop();
        }
        for (i, d) in dims.iter().enumerate() {
            let k = start + i;
            (self.lengths[k], self.out_lengths[k], self.desc.in_strides[k], self.desc.out_strides[k]) = *d;
        }
        self.lengths.truncate(self.rank);
        self.out_lengths.truncate(self.rank);
        self.desc.in_strides.truncate(self.rank);
        self.desc.out_strides.truncate(self.rank);
    }

    /// The transform's lengths (the real side's for real transforms), fastest first.
    pub fn fft_lengths(&self) -> &[usize] {
        if self.kind == rocfft_transform_type_real_inverse { &self.out_lengths } else { &self.lengths }
    }

    /// rocFFT's optimized multi-device plan, where rocFFT builds one: a complex transform out of place with fields
    /// on both sides (plan.cpp:2629-2655, `BuildOptMultiDevicePlan`, which reads the first field of each).
    fn build_multi(&self) -> Result<Option<Run>, Status> {
        let complex =
            self.kind == rocfft_transform_type_complex_forward || self.kind == rocfft_transform_type_complex_inverse;
        let ([inf], [outf]) = (&self.desc.in_fields[..], &self.desc.out_fields[..]) else {
            return Ok(None);
        };
        if !complex || self.placement == rocfft_placement_inplace {
            return Ok(None);
        }
        let elem = 2 * real_bytes(self.precision);
        let Some(graph) = multi::Graph::build(&self.lengths, self.batch, &inf.bricks, &outf.bricks, elem) else {
            return Ok(None);
        };
        let plan = multi::MultiPlan::new(graph, self.precision, self.direction(), self.desc.scale)?;
        Ok(Some(Run::Multi(Box::new(plan))))
    }

    /// What cuFFT runs as rocFFT computes it: rocFFT's multi-device plan, or one cuFFT transform on the user's
    /// buffers; None for what ROCm's plan runs.
    fn build(&self) -> Result<Option<Run>, Status> {
        if let Some(run) = self.build_multi()? {
            return Ok(Some(run));
        }
        let n: Vec<i64> = self.fft_lengths().iter().rev().map(|&l| l as i64).collect();
        let direct = self.desc.in_fields.is_empty()
            && self.desc.out_fields.is_empty()
            && !is_planar(self.desc.in_array)
            && !is_planar(self.desc.out_array);
        if direct
            && let Some((inembed, istride)) = cufft_layout(&self.lengths, &self.desc.in_strides)
            && let Some((onembed, ostride)) = cufft_layout(&self.out_lengths, &self.desc.out_strides)
        {
            let (itype, otype, etype) = cufft_types(self.kind, self.precision);
            let shape = cufft::Shape {
                device: self.device,
                n: n.clone(),
                inembed,
                istride,
                idist: self.desc.in_dist as i64,
                itype,
                onembed,
                ostride,
                odist: self.desc.out_dist as i64,
                otype,
                batch: self.batch as i64,
                etype,
            };
            if let Ok(p) = cufft::Plan::get(&shape) {
                return Ok(Some(Run::Direct(p)));
            }
        }
        Ok(None)
    }

    /// The cuFFT plan the transform runs on, once built.
    pub(crate) fn cufft(&self) -> Option<&Arc<cufft::Plan>> {
        match &self.run {
            Some(Run::Direct(p)) => Some(p),
            Some(Run::Multi(_)) | Some(Run::Real) | Some(Run::Fields(_)) | None => None,
        }
    }

    /// The work buffer bytes an execution needs.
    pub fn work_bytes(&self) -> usize {
        // rocFFT's multi-device plan keeps its own buffers.
        if matches!(self.run, Some(Run::Multi(_))) {
            return 0;
        }
        self.real.as_ref().map_or(0, real::RealPlan::work_bytes)
    }

    fn direction(&self) -> c_int {
        match self.kind {
            rocfft_transform_type_complex_forward | rocfft_transform_type_real_forward => -1,
            _ => 1,
        }
    }

    /// How many buffer pointers a side takes at execution: one per brick of its fields (rocFFT's
    /// `count_pointers`), else two for planar data and one otherwise.
    pub fn pointers(&self, input: bool) -> usize {
        let (fields, array) = if input {
            (&self.desc.in_fields, self.desc.in_array)
        } else {
            (&self.desc.out_fields, self.desc.out_array)
        };
        match fields.len() {
            0 if is_planar(array) => 2,
            0 => 1,
            _ => fields.iter().map(|f| f.bricks.len()).sum(),
        }
    }

    /// rocFFT's `DeviceCallbackMap` (projects/rocfft/library/src/callback_map.cpp:24-110): each device's load and
    /// store callback. A side without fields has at most one, for the current device; with fields, rocFFT's array
    /// gives each brick's to the brick's device (hipFFT's arrays, one per device, when rocFFT's are not set), a
    /// second function for one device failing the execution.
    ///
    /// # Safety
    /// The arrays hold an entry per brick of the fields.
    unsafe fn callback_map(&self, info: &ExecInfo) -> Result<BTreeMap<c_int, (Callback, Callback)>, Status> {
        let mut map = BTreeMap::<c_int, (Callback, Callback)>::new();
        for load in [true, false] {
            let (fields, single, arrays) = match load {
                true => (&self.desc.in_fields, info.load, info.load_all),
                false => (&self.desc.out_fields, info.store, info.store_all),
            };
            let pick = |e: &mut (Callback, Callback)| -> *mut Callback { if load { &mut e.0 } else { &mut e.1 } };
            if fields.is_empty() {
                if single.function != 0 || single.data != 0 {
                    // SAFETY: a field of the map's entry.
                    unsafe { *pick(map.entry(device::current()).or_default()) = single };
                }
                continue;
            }
            if arrays == CallbackArrays::default() {
                continue;
            }
            for (index, brick) in fields.iter().flat_map(|f| &f.bricks).enumerate() {
                // SAFETY: the caller's.
                let cb = unsafe { arrays.at(index) };
                // SAFETY: a field of the map's entry, which lives through the block.
                let entry = unsafe { &mut *pick(map.entry(brick.device).or_default()) };
                if cb.function != 0 {
                    if entry.function != 0 {
                        // rocFFT's exception, thrown at execution (callback_map.cpp).
                        let side = if load { "load" } else { "store" };
                        crate::log::trace_text(&format!("Conflicting {side} callbacks for device {}", brick.device));
                        return Err(rocfft_status_failure);
                    }
                    entry.function = cb.function;
                }
                if cb.data != 0 {
                    entry.data = cb.data;
                }
            }
        }
        Ok(map)
    }

    /// The buffer pointers of a side without fields from the description's offsets on (in elements of the side's
    /// array type, one offset per planar buffer); a side with fields as given. ROCm 7.2.4's rocFFT keeps the
    /// offsets only to print them and for rocfft-bench (plan.cpp:442-453, 774-775, 3718-3727), so its plans read
    /// and write from each buffer's start; zlocm applies them, as the description documents them.
    fn with_offsets(&self, ptrs: &[u64], input: bool) -> Vec<u64> {
        let d = &self.desc;
        let (fields, array, offset) =
            if input { (&d.in_fields, d.in_array, d.in_offset) } else { (&d.out_fields, d.out_array, d.out_offset) };
        if !fields.is_empty() {
            return ptrs.to_vec();
        }
        let real = real_bytes(self.precision) as u64;
        let elem = if array == rocfft_array_type_real || is_planar(array) { real } else { 2 * real };
        ptrs.iter().enumerate().map(|(k, &p)| if k < 2 { p + offset[k] as u64 * elem } else { p }).collect()
    }

    /// `rocfft_execute`: enqueues the transform of `input` into `output` (ignored in place, where the result
    /// overwrites the input buffers) on the info's stream. A plan on one device takes that device's callbacks
    /// (rocFFT's `TransformPowX`, powX.cpp:554-575); a multi-device plan each device's.
    ///
    /// # Safety
    /// The buffers hold the plan's data in its layouts on the devices it names; the info's buffers are valid.
    pub unsafe fn execute(&self, input: &[u64], output: &[u64], info: &ExecInfo) -> Result<(), Status> {
        let output = if self.placement == rocfft_placement_inplace { input } else { output };
        if input.len() < self.pointers(true) || output.len() < self.pointers(false) {
            return Err(rocfft_status_invalid_arg_value);
        }
        let (input, output) = (&self.with_offsets(input, true)[..], &self.with_offsets(output, false)[..]);
        // SAFETY: rocFFT's arrays hold an entry per brick.
        let map = unsafe { self.callback_map(info)? };
        let callbacks = map.values().any(|(l, s)| l.function != 0 || s.function != 0);
        // rocFFT: "callbacks not supported with planar format" (projects/rocfft/library/src/transform.cpp:503-506),
        // which `rocfft_execute` answers with `rocfft_status_failure`.
        if callbacks && (is_planar(self.desc.in_array) || is_planar(self.desc.out_array)) {
            zlocm_entry::warn_once("zlocm-fft: callbacks with planar data fail, as in rocFFT");
            crate::log::trace_text("callbacks not supported with planar format");
            return Err(rocfft_status_failure);
        }
        let stream = info.stream;
        let Some(r) = &self.real else { return Err(rocfft_status_failure) };
        let need = self.work_bytes();
        if info.work != 0 && info.work_bytes < need {
            crate::log::trace_text("user work buffer too small");
            return Err(rocfft_status_invalid_work_buffer);
        }
        // A multi-device plan's execution with callbacks: ROCm 7.2.4 fails them on its multi-device plan, so they run
        // gathered, as on its single-device fallback, its buffers made at the first such execution.
        let gathered = match &self.run {
            Some(Run::Fields(f)) => Some(&**f),
            Some(Run::Multi(_)) if callbacks => {
                let _scope = Scope::enter(self.device).map_err(|_| rocfft_status_failure)?;
                let build = || {
                    let mut f = self.build_fields()?;
                    f.work = device::alloc(r.work_bytes()).map_err(|_| rocfft_status_failure)?;
                    Ok(f)
                };
                Some(&**self.gathered.get_or_init(build).as_ref().map_err(|e| *e)?)
            }
            _ => None,
        };
        if let Some(f) = gathered {
            // ROCm's plan without fields on the gathered data, with the callbacks of the plan's device, which see
            // the field in the description's layout as rocFFT's gathered plan does.
            let (load, store) = map.get(&self.device).copied().unwrap_or_default();
            let mut functions: Vec<u64> = [load.function, store.function].into_iter().filter(|&f| f != 0).collect();
            functions.dedup();
            let (lf, ld, sf, sd) = ([load.function], [load.data], [store.function], [store.data]);
            let array = |f: &[u64; 1], d: &[u64; 1]| -> [*mut *mut c_void; 2] {
                let ptr = |a: &[u64; 1]| if a[0] == 0 { std::ptr::null_mut() } else { a.as_ptr() as *mut *mut c_void };
                [ptr(f), ptr(d)]
            };
            let ins = f.input.map_or_else(|| input.to_vec(), |t| vec![f.plan.temp(t)]);
            let outs = f.output.map_or_else(|| output.to_vec(), |t| vec![f.plan.temp(t)]);
            let run = |s: CUstream| {
                // SAFETY: the gathered buffers or the caller's, the caller's work buffer; rocFFT only reads the
                // callback arrays.
                unsafe {
                    r.execute(
                        &ins,
                        &outs,
                        s.cast(),
                        if f.work != 0 { f.work } else { info.work },
                        if f.work != 0 { r.work_bytes() } else { info.work_bytes },
                        array(&lf, &ld),
                        array(&sf, &sd),
                        &functions,
                    )
                }
            };
            let _scope = Scope::enter(self.device).map_err(|_| rocfft_status_failure)?;
            // SAFETY: the caller's bricks.
            return unsafe { f.plan.execute(input, output, stream, Some(&run)) };
        }
        // cuFFT takes data aligned to its complex values, which an odd offset of real data is not.
        let align = 2 * real_bytes(self.precision) as u64;
        let misaligned =
            matches!(self.run, Some(Run::Direct(_))) && input.iter().chain(output).any(|&p| !p.is_multiple_of(align));
        // rocFFT's kernels with the callbacks fused, what cuFFT does not compute as rocFFT does, and data cuFFT
        // cannot take where it lies.
        if callbacks || misaligned || matches!(self.run, Some(Run::Real)) {
            let (mut lf, mut ld, mut sf, mut sd) = ([info.load.function], [info.load.data], [0u64], [0u64]);
            (sf[0], sd[0]) = (info.store.function, info.store.data);
            let arrays = |all: CallbackArrays, f: &mut [u64; 1], d: &mut [u64; 1]| -> [*mut *mut c_void; 2] {
                let ptr = |p: u64, local: &mut [u64; 1]| match (p, local[0]) {
                    (0, 0) => std::ptr::null_mut(),
                    (0, _) => local.as_mut_ptr().cast(),
                    (p, _) => p as *mut *mut c_void,
                };
                if all != CallbackArrays::default() {
                    [all.functions as *mut *mut c_void, all.data as *mut *mut c_void]
                } else {
                    [ptr(0, f), ptr(0, d)]
                }
            };
            let load = arrays(info.load_all, &mut lf, &mut ld);
            let store = arrays(info.store_all, &mut sf, &mut sd);
            let mut functions: Vec<u64> =
                map.values().flat_map(|(l, s)| [l.function, s.function]).filter(|&f| f != 0).collect();
            functions.sort_unstable();
            functions.dedup();
            // SAFETY: the caller's buffers and arrays.
            return unsafe {
                r.execute(input, output, stream.cast(), info.work, info.work_bytes, load, store, &functions)
            };
        }
        let _scope = Scope::enter(self.device).map_err(|_| rocfft_status_failure)?;
        match &self.run {
            // SAFETY: the caller's.
            Some(Run::Multi(m)) => unsafe { m.execute(input, output, stream, None) },
            // SAFETY: the caller's; the plan's own work area holds cuFFT's.
            Some(Run::Direct(cufft)) => unsafe { self.direct(cufft, input, output, stream) },
            _ => Err(rocfft_status_failure),
        }
    }

    /// One cuFFT transform on the user's buffers (from their offsets on), with the plan's own work area, then the
    /// scale in the transform's precision.
    ///
    /// # Safety
    /// As `execute`'s.
    unsafe fn direct(
        &self,
        cufft: &cufft::Plan,
        input: &[u64],
        output: &[u64],
        stream: CUstream,
    ) -> Result<(), Status> {
        let d = &self.desc;
        let pair = |ptrs: &[u64]| [ptrs[0], ptrs.get(1).copied().unwrap_or(0)];
        let (i, o) = (input[0] as *mut c_void, output[0] as *mut c_void);
        let work = self.cufft_work as *mut c_void;
        // SAFETY: the caller's.
        unsafe { cufft.exec(stream, work, i, o, self.direction()) }.map_err(|_| rocfft_status_failure)?;
        if d.scale != 1.0 {
            let side = KSide::new(d.out_array, self.precision, pair(output), [0; 2], &out_strides(d));
            launch_copy(side, side, lengths4(&self.out_lengths, self.batch), d.scale, stream)?;
        }
        Ok(())
    }
}

/// The output side's strides with the distance last.
fn out_strides(d: &Description) -> Vec<usize> {
    d.out_strides.iter().copied().chain([d.out_dist]).collect()
}

/// Values of `rank` FFT dimensions and the batch (`v`, fastest first) as `strided_copy`'s four, the dimensions past
/// `rank` set to `pad`.
fn to4(v: &[usize], rank: usize, pad: usize) -> [usize; 4] {
    let mut r = [pad; 4];
    r[..rank].copy_from_slice(&v[..rank]);
    r[3] = v[rank];
    r
}
