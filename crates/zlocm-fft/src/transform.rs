//! rocFFT's model of a transform, run on cuFFT: a plan of a placement, transform type, precision, lengths (fastest
//! dimension first, at most three) and batch, with a description of each side's memory (array type, offsets,
//! strides, distance, or fields of bricks), a scale factor, and an execution info (stream, work buffer, callbacks).
//! hipFFT and hipFFTW build on it as they do on rocFFT.
//!
//! A plan whose two sides cuFFT can address (interleaved data, strides each a multiple of the previous one, no
//! fields) runs as one cuFFT transform on the user's buffers, followed by a scaling pass when the scale factor is
//! not 1. Any other plan (planar data, other strides, fields, half precision at a length cuFFT's half transforms do
//! not take) gathers its input into a packed buffer, runs cuFFT there, and scatters the result with the scale
//! (`strided_copy`, `cu/fft.cu`); a half-precision transform cuFFT cannot plan runs in single precision. The packed
//! buffers are part of the plan's work buffer.

#![allow(non_upper_case_globals)]

use crate::cufft;
use crate::device::{self, Scope};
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

    fn count(&self) -> usize {
        self.length().iter().product()
    }

    fn intersect(&self, other: &Brick) -> Brick {
        Brick {
            lower: self.lower.iter().zip(&other.lower).map(|(a, b)| *a.max(b)).collect(),
            upper: self.upper.iter().zip(&other.upper).map(|(a, b)| *a.min(b)).collect(),
            ..Brick::default()
        }
    }

    /// Elements from the brick's first to one past its last.
    fn extent(&self) -> usize {
        self.length().iter().zip(&self.stride).map(|(l, s)| l.saturating_sub(1) * s).sum::<usize>() + 1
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

/// `rocfft_execution_info`: the stream, the work buffer and the callbacks of an execution.
#[derive(Clone, Copy, Debug)]
pub struct ExecInfo {
    pub work: u64,
    pub work_bytes: usize,
    pub stream: CUstream,
    pub load: Callback,
    pub store: Callback,
}

impl Default for ExecInfo {
    fn default() -> Self {
        Self {
            work: 0,
            work_bytes: 0,
            stream: std::ptr::null_mut(),
            load: Callback::default(),
            store: Callback::default(),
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
struct KSide {
    ptr: [u64; 2],
    stride: [i64; 4],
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

/// `Args` of `hip/callbacks.hip`.
#[repr(C)]
struct CallbackArgs {
    callback: u64,
    data: u64,
    shared: u64,
    buffer: u64,
    packed: u64,
    count: u64,
    length: [u64; 4],
    stride: [i64; 4],
    offset: u64,
    scale: f64,
}

impl KSide {
    /// Data of `array` type and `precision` at `ptrs` (one, or two for planar), from `offset` with `strides`
    /// (fastest first; the batch's last).
    fn new(array: u32, precision: u32, ptrs: [u64; 2], offset: [usize; 2], strides: &[usize]) -> Self {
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

/// Strides of packed data of `lengths` (fastest first), with the batch's last.
fn packed_strides(lengths: &[usize]) -> Vec<usize> {
    let mut s = Vec::with_capacity(lengths.len() + 1);
    let mut d = 1;
    for l in lengths {
        s.push(d);
        d *= l;
    }
    s.push(d);
    s
}

/// Copies `length` elements from `src` to `dst` on `stream`, multiplied by `scale`.
fn launch_copy(src: KSide, dst: KSide, length: [u64; 4], scale: f64, stream: CUstream) -> Result<(), Status> {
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
    /// Gathered into a packed buffer of `exec_precision`, transformed, scattered back.
    Staged { cufft: Arc<cufft::Plan>, exec_precision: u32, in_bytes: usize, out_bytes: usize },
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

/// rocFFT's `ValidateFields` for one side: bricks of rank + 1 dimensions inside the field, not overlapping,
/// covering it.
fn validate_field(lengths: &[usize], batch: usize, field: &Field) -> bool {
    let n = lengths.len() + 1;
    let whole =
        Brick { lower: vec![0; n], upper: lengths.iter().copied().chain([batch]).collect(), ..Brick::default() };
    for (i, b) in field.bricks.iter().enumerate() {
        if b.lower.len() != n || b.upper.len() != n || b.stride.len() != n {
            return false;
        }
        if field.bricks[i + 1..].iter().any(|o| b.intersect(o).count() != 0) {
            return false;
        }
        let inside = b.intersect(&whole);
        if inside.lower != b.lower || inside.upper != b.upper {
            return false;
        }
    }
    field.bricks.iter().map(Brick::count).sum::<usize>() == whole.count()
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
fn cufft_types(kind: u32, precision: u32) -> (u32, u32, u32) {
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

const ALIGN: usize = 256;

fn align(n: usize) -> usize {
    n.div_ceil(ALIGN) * ALIGN
}

impl Plan {
    /// `rocfft_plan_create`.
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
        if rank == 0 || rank > 3 {
            return Err(rocfft_status_invalid_dimensions);
        }
        if kind > rocfft_transform_type_real_inverse
            || precision > rocfft_precision_half
            || placement > rocfft_placement_notinplace
        {
            return Err(rocfft_status_invalid_arg_value);
        }
        if lengths.contains(&0) || batch == 0 {
            return Err(rocfft_status_invalid_dimensions);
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
        };
        plan.sort();
        check_array_types(kind, placement, &plan.desc)?;
        let fields = |f: &[Field]| f.len() > 1 || f.first().is_some_and(|f| f.bricks.is_empty());
        if fields(&plan.desc.in_fields) || fields(&plan.desc.out_fields) {
            return Err(rocfft_status_failure);
        }
        if let Some(f) = plan.desc.in_fields.first()
            && (!validate_field(&plan.lengths, batch, f) || is_planar(plan.desc.in_array))
        {
            return Err(rocfft_status_failure);
        }
        if let Some(f) = plan.desc.out_fields.first()
            && (!validate_field(&plan.out_lengths, batch, f) || is_planar(plan.desc.out_array))
        {
            return Err(rocfft_status_failure);
        }
        let _scope = Scope::enter(plan.device).map_err(|_| rocfft_status_failure)?;
        plan.run = Some(plan.build()?);
        Ok(plan)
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

    fn build(&self) -> Result<Run, Status> {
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
                return Ok(Run::Direct(p));
            }
        }
        let packed = |lengths: &[usize]| {
            let embed: Vec<i64> = lengths.iter().rev().map(|&l| l as i64).collect();
            (embed, lengths.iter().product::<usize>())
        };
        let ((inembed, idist), (onembed, odist)) = (packed(&self.lengths), packed(&self.out_lengths));
        let mut last = rocfft_status_failure;
        for exec_precision in [self.precision, rocfft_precision_single] {
            let (itype, otype, etype) = cufft_types(self.kind, exec_precision);
            let shape = cufft::Shape {
                device: self.device,
                n: n.clone(),
                inembed: inembed.clone(),
                istride: 1,
                idist: idist as i64,
                itype,
                onembed: onembed.clone(),
                ostride: 1,
                odist: odist as i64,
                otype,
                batch: self.batch as i64,
                etype,
            };
            match cufft::Plan::get(&shape) {
                Ok(cufft) => {
                    let real = real_bytes(exec_precision);
                    let side = |array: u32| if array == rocfft_array_type_real { real } else { 2 * real };
                    return Ok(Run::Staged {
                        cufft,
                        exec_precision,
                        in_bytes: align(idist * self.batch * side(self.desc.in_array)),
                        out_bytes: align(odist * self.batch * side(self.desc.out_array)),
                    });
                }
                Err(e) => {
                    last = if e == 2 { rocfft_status_failure } else { rocfft_status_invalid_arg_value };
                    if self.precision != rocfft_precision_half {
                        break;
                    }
                }
            }
        }
        Err(last)
    }

    /// The work buffer bytes an execution needs.
    pub fn work_bytes(&self) -> usize {
        match &self.run {
            Some(Run::Direct(p)) => p.work,
            Some(Run::Staged { cufft, in_bytes, out_bytes, .. }) => align(cufft.work) + in_bytes + out_bytes,
            None => 0,
        }
    }

    fn direction(&self) -> c_int {
        match self.kind {
            rocfft_transform_type_complex_forward | rocfft_transform_type_real_forward => -1,
            _ => 1,
        }
    }

    /// How many buffer pointers a side takes at execution: one per brick of a field, else two for planar data
    /// and one otherwise.
    pub fn pointers(&self, input: bool) -> usize {
        let (fields, array) = if input {
            (&self.desc.in_fields, self.desc.in_array)
        } else {
            (&self.desc.out_fields, self.desc.out_array)
        };
        match fields.first() {
            Some(f) => f.bricks.len(),
            None if is_planar(array) => 2,
            None => 1,
        }
    }

    /// `rocfft_execute`: enqueues the transform of `input` into `output` (ignored in place, where the result
    /// overwrites the input buffers) on the info's stream.
    ///
    /// # Safety
    /// The buffers hold the plan's data in its layouts on the devices it names; the info's buffers are valid.
    pub unsafe fn execute(&self, input: &[u64], output: &[u64], info: &ExecInfo) -> Result<(), Status> {
        let callbacks = info.load.function != 0 || info.store.function != 0;
        if callbacks
            && (!self.desc.in_fields.is_empty()
                || !self.desc.out_fields.is_empty()
                || is_planar(self.desc.in_array)
                || is_planar(self.desc.out_array))
        {
            zlocm_entry::warn_once(
                "zlocm-fft: callbacks with fields or planar data are not supported; the execution fails",
            );
            return Err(rocfft_status_failure);
        }
        let output = if self.placement == rocfft_placement_inplace { input } else { output };
        if input.len() < self.pointers(true) || output.len() < self.pointers(false) {
            return Err(rocfft_status_invalid_arg_value);
        }
        let _scope = Scope::enter(self.device).map_err(|_| rocfft_status_failure)?;
        let stream = info.stream;
        if callbacks {
            // SAFETY: the caller's.
            return unsafe { self.run_callbacks(input[0], output[0], info) };
        }
        let need = self.work_bytes();
        let mut owned = 0;
        let work = if need == 0 {
            0
        } else if info.work != 0 {
            if info.work_bytes < need {
                return Err(rocfft_status_invalid_work_buffer);
            }
            info.work
        } else {
            owned = device::alloc_async(need, stream).map_err(|_| rocfft_status_failure)?;
            owned
        };
        // SAFETY: the caller's; the work buffer has `need` bytes.
        let r = unsafe { self.run(input, output, work, stream) };
        device::free_async(owned, stream);
        r
    }

    /// The packed cuFFT plan of the transform, in its precision or else (half precision) in single precision.
    fn packed(&self) -> Result<(Arc<cufft::Plan>, u32), Status> {
        if let Some(Run::Staged { cufft, exec_precision, .. }) = &self.run {
            return Ok((cufft.clone(), *exec_precision));
        }
        let n: Vec<i64> = self.fft_lengths().iter().rev().map(|&l| l as i64).collect();
        let embed = |lengths: &[usize]| lengths.iter().rev().map(|&l| l as i64).collect::<Vec<_>>();
        let dist = |lengths: &[usize]| lengths.iter().product::<usize>() as i64;
        let mut last = rocfft_status_failure;
        for exec_precision in [self.precision, rocfft_precision_single] {
            let (itype, otype, etype) = cufft_types(self.kind, exec_precision);
            let shape = cufft::Shape {
                device: self.device,
                n: n.clone(),
                inembed: embed(&self.lengths),
                istride: 1,
                idist: dist(&self.lengths),
                itype,
                onembed: embed(&self.out_lengths),
                ostride: 1,
                odist: dist(&self.out_lengths),
                otype,
                batch: self.batch as i64,
                etype,
            };
            match cufft::Plan::get(&shape) {
                Ok(p) => return Ok((p, exec_precision)),
                Err(_) if self.precision == rocfft_precision_half => last = rocfft_status_failure,
                Err(_) => break,
            }
        }
        Err(last)
    }

    /// `execute` with a load or store callback: the load callback reads each input element into the packed
    /// buffer (else the input is gathered there), cuFFT transforms it, and the store callback gets each output
    /// element, scaled (else it is scattered with the scale). The callbacks' kernels (`hip/callbacks.hip`) run
    /// through libamdhip64, translated with the program whose functions they call. The buffers are allocated on the
    /// stream.
    ///
    /// # Safety
    /// As `execute`'s.
    unsafe fn run_callbacks(&self, input: u64, output: u64, info: &ExecInfo) -> Result<(), Status> {
        let output = if self.placement == rocfft_placement_inplace { input } else { output };
        let d = &self.desc;
        let stream = info.stream;
        let (cufft, exec) = self.packed()?;
        let count = |lengths: &[usize]| lengths.iter().product::<usize>() * self.batch;
        let bytes = |array: u32, precision: u32, lengths: &[usize]| {
            align(count(lengths) * real_bytes(precision) * if array == rocfft_array_type_real { 1 } else { 2 })
        };
        let (in_exec, out_exec) = (bytes(d.in_array, exec, &self.lengths), bytes(d.out_array, exec, &self.out_lengths));
        // Elements in the plan's precision, when cuFFT runs in another.
        let convert = exec != self.precision;
        let (in_own, out_own) = match convert {
            true => (
                bytes(d.in_array, self.precision, &self.lengths),
                bytes(d.out_array, self.precision, &self.out_lengths),
            ),
            false => (0, 0),
        };
        let total = align(cufft.work) + in_exec + out_exec + in_own + out_own;
        let work = device::alloc_async(total, stream).map_err(|_| rocfft_status_failure)?;
        let t_in = work + align(cufft.work) as u64;
        let t_out = t_in + in_exec as u64;
        let (own_in, own_out) = (t_out + out_exec as u64, t_out + (out_exec + in_own) as u64);
        let r = (|| {
            let pin = packed_side(d.in_array, exec, t_in, &self.lengths);
            let pout = packed_side(d.out_array, exec, t_out, &self.out_lengths);
            let in_len = lengths4(&self.lengths, self.batch);
            if info.load.function != 0 {
                let target = if convert { own_in } else { t_in };
                self.callback(true, info.load, input, target, stream)?;
                if convert {
                    let own = packed_side(d.in_array, self.precision, own_in, &self.lengths);
                    launch_copy(own, pin, in_len, 1.0, stream)?;
                }
            } else {
                let src = KSide::new(d.in_array, self.precision, [input, 0], d.in_offset, &in_strides(d));
                launch_copy(src, pin, in_len, 1.0, stream)?;
            }
            // SAFETY: packed buffers of the plan's shape, and the cuFFT plan's work area.
            unsafe {
                cufft.exec(stream, work as *mut c_void, t_in as *mut c_void, t_out as *mut c_void, self.direction())
            }
            .map_err(|_| rocfft_status_failure)?;
            let out_len = lengths4(&self.out_lengths, self.batch);
            if info.store.function != 0 {
                let source = if convert {
                    let own = packed_side(d.out_array, self.precision, own_out, &self.out_lengths);
                    launch_copy(pout, own, out_len, 1.0, stream)?;
                    own_out
                } else {
                    t_out
                };
                self.callback(false, info.store, output, source, stream)
            } else {
                let dst = KSide::new(d.out_array, self.precision, [output, 0], d.out_offset, &out_strides(d));
                launch_copy(pout, dst, out_len, d.scale, stream)
            }
        })();
        device::free_async(work, stream);
        r
    }

    /// Launches the load (`load`) or store callback kernel of the input or output side: between the user's
    /// `buffer` and the packed buffer `packed` in the plan's precision.
    fn callback(&self, load: bool, cb: Callback, buffer: u64, packed: u64, stream: CUstream) -> Result<(), Status> {
        static CODE: &[u8] = include_bytes!("../hip/callbacks.co");
        let Some(launch) = device::launch_with_function() else {
            zlocm_entry::warn_once("zlocm-fft: callbacks need zlocm's libamdhip64 loaded; the execution fails");
            return Err(rocfft_status_failure);
        };
        let d = &self.desc;
        let (array, lengths, strides, offset) = match load {
            true => (d.in_array, &self.lengths, in_strides(d), d.in_offset[0]),
            false => (d.out_array, &self.out_lengths, out_strides(d), d.out_offset[0]),
        };
        let kind = if array == rocfft_array_type_real { "r" } else { "c" };
        let bits = real_bytes(self.precision) * 8;
        let name = std::ffi::CString::new(format!("zlocm_{}_{kind}{bits}", if load { "load" } else { "store" }))
            .map_err(|_| rocfft_status_failure)?;
        let length = lengths4(lengths, self.batch);
        let count: u64 = length.iter().product();
        let args = CallbackArgs {
            callback: cb.function,
            data: cb.data,
            shared: 0,
            buffer,
            packed,
            count,
            length,
            stride: to4(&strides, lengths.len(), 0).map(|s| s as i64),
            offset: offset as u64,
            scale: if load { 1.0 } else { d.scale },
        };
        let block = 256u32;
        let request = device::LaunchRequest {
            code: CODE.as_ptr(),
            code_bytes: CODE.len(),
            kernel: name.as_ptr(),
            function: cb.function,
            args: (&raw const args).cast(),
            args_bytes: size_of::<CallbackArgs>(),
            grid: count.div_ceil(block as u64).clamp(1, 65_535) as u32,
            block,
            stream,
        };
        // SAFETY: the request's pointers live through the call, which copies the arguments; the kernel takes
        // `Args` of `hip/callbacks.hip`, which `CallbackArgs` is.
        match unsafe { launch(&request) } {
            0 => Ok(()),
            e => {
                zlocm_entry::warn_once(&format!("zlocm-fft: a callback kernel failed to launch (HIP error {e})"));
                Err(rocfft_status_failure)
            }
        }
    }

    /// # Safety
    /// As `execute`'s, with `work` of `work_bytes` bytes.
    unsafe fn run(&self, input: &[u64], output: &[u64], work: u64, stream: CUstream) -> Result<(), Status> {
        let d = &self.desc;
        let Some(run) = &self.run else { return Err(rocfft_status_failure) };
        let pair = |ptrs: &[u64]| [ptrs[0], ptrs.get(1).copied().unwrap_or(0)];
        match run {
            Run::Direct(cufft) => {
                let real = real_bytes(self.precision) as u64;
                let elem = |array: u32| if array == rocfft_array_type_real { real } else { 2 * real };
                let i = input[0] + d.in_offset[0] as u64 * elem(d.in_array);
                let o = output[0] + d.out_offset[0] as u64 * elem(d.out_array);
                // SAFETY: the caller's.
                unsafe {
                    cufft.exec(stream, work as *mut c_void, i as *mut c_void, o as *mut c_void, self.direction())
                }
                .map_err(|_| rocfft_status_failure)?;
                if d.scale != 1.0 {
                    let side = KSide::new(d.out_array, self.precision, pair(output), d.out_offset, &out_strides(d));
                    launch_copy(side, side, lengths4(&self.out_lengths, self.batch), d.scale, stream)?;
                }
                Ok(())
            }
            Run::Staged { cufft, exec_precision, in_bytes, .. } => {
                let t_in = work + align(cufft.work) as u64;
                let t_out = t_in + *in_bytes as u64;
                let pin = packed_side(d.in_array, *exec_precision, t_in, &self.lengths);
                let pout = packed_side(d.out_array, *exec_precision, t_out, &self.out_lengths);
                match d.in_fields.first() {
                    Some(f) => self.bricks(f, input, d.in_array, pin, &self.lengths, true, stream)?,
                    None => {
                        let src = KSide::new(d.in_array, self.precision, pair(input), d.in_offset, &in_strides(d));
                        launch_copy(src, pin, lengths4(&self.lengths, self.batch), 1.0, stream)?;
                    }
                }
                // SAFETY: packed buffers of the plan's shape in the work buffer.
                unsafe {
                    cufft.exec(stream, work as *mut c_void, t_in as *mut c_void, t_out as *mut c_void, self.direction())
                }
                .map_err(|_| rocfft_status_failure)?;
                match d.out_fields.first() {
                    Some(f) => self.bricks(f, output, d.out_array, pout, &self.out_lengths, false, stream),
                    None => {
                        let dst = KSide::new(d.out_array, self.precision, pair(output), d.out_offset, &out_strides(d));
                        launch_copy(pout, dst, lengths4(&self.out_lengths, self.batch), d.scale, stream)
                    }
                }
            }
        }
    }

    /// Gathers the bricks of `field` at `ptrs` into the packed buffer `packed` of `lengths` (`gather`), or scatters
    /// the packed buffer into them with the scale. A brick on another device is copied through a buffer on the
    /// plan's.
    #[allow(clippy::too_many_arguments)]
    fn bricks(
        &self,
        field: &Field,
        ptrs: &[u64],
        array: u32,
        packed: KSide,
        lengths: &[usize],
        gather: bool,
        stream: CUstream,
    ) -> Result<(), Status> {
        let full = packed_strides(lengths);
        let packed_elem = if packed.kind == 0 { 1 } else { 2 } * packed_real_bytes(packed.precision);
        let elem = real_bytes(self.precision) * if array == rocfft_array_type_real { 1 } else { 2 };
        let rank = lengths.len();
        for (b, &ptr) in field.bricks.iter().zip(ptrs) {
            let offset: usize = b.lower.iter().zip(&full).map(|(l, s)| l * s).sum();
            let mut part = packed;
            part.ptr[0] += (offset * packed_elem) as u64;
            let length = to4(&b.length(), rank, 1).map(|l| l as u64);
            let bytes = b.extent() * elem;
            let remote = b.device != self.device;
            let place =
                if remote { device::alloc_async(bytes, stream).map_err(|_| rocfft_status_failure)? } else { ptr };
            let mut side = KSide::new(array, self.precision, [place, 0], [0; 2], &[]);
            side.stride = to4(&b.stride, rank, 0).map(|s| s as i64);
            let r = if gather {
                if remote {
                    // SAFETY: the brick's memory spans `bytes`; the buffer was just allocated with them.
                    unsafe { device::copy_async(place, ptr, bytes, stream) }.map_err(|_| rocfft_status_failure)?;
                }
                launch_copy(side, part, length, 1.0, stream)
            } else {
                launch_copy(part, side, length, self.desc.scale, stream).and_then(|()| {
                    if remote {
                        // SAFETY: as above.
                        unsafe { device::copy_async(ptr, place, bytes, stream) }.map_err(|_| rocfft_status_failure)
                    } else {
                        Ok(())
                    }
                })
            };
            if remote {
                device::free_async(place, stream);
            }
            r?;
        }
        Ok(())
    }
}

/// The input side's strides with the distance last.
fn in_strides(d: &Description) -> Vec<usize> {
    d.in_strides.iter().copied().chain([d.in_dist]).collect()
}

/// The output side's strides with the distance last.
fn out_strides(d: &Description) -> Vec<usize> {
    d.out_strides.iter().copied().chain([d.out_dist]).collect()
}

/// Packed data of `lengths` in `precision` at `ptr`: real when `array` is, complex interleaved otherwise.
fn packed_side(array: u32, precision: u32, ptr: u64, lengths: &[usize]) -> KSide {
    let kind = if array == rocfft_array_type_real { array } else { rocfft_array_type_complex_interleaved };
    KSide::new(kind, precision, [ptr, 0], [0; 2], &packed_strides(lengths))
}

/// Bytes of a real value of `strided_copy`'s precision code.
fn packed_real_bytes(code: i32) -> usize {
    match code {
        0 => 2,
        2 => 8,
        _ => 4,
    }
}

/// Values of `rank` FFT dimensions and the batch (`v`, fastest first) as `strided_copy`'s four, the dimensions past
/// `rank` set to `pad`.
fn to4(v: &[usize], rank: usize, pad: usize) -> [usize; 4] {
    let mut r = [pad; 4];
    r[..rank].copy_from_slice(&v[..rank]);
    r[3] = v[rank];
    r
}
