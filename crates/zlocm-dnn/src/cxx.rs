//! MIOpen's C++ objects in the layout of MIOpen 7.2.4 built by GCC's libstdc++ (x86-64): `std::vector`,
//! `std::string`, `std::optional` and the descriptors MIOpenDriver reads in place through `miopen::deref`
//! (`TensorDescriptor`, `ConvolutionDescriptor`, `PoolingDescriptor`, `DropoutDescriptor`, from
//! `projects/miopen/src/include/miopen/{tensor,convolution,pooling,dropout}.hpp`). Their memory comes from and goes
//! back to the program's `operator new` / `operator delete`, as the program's inline code frees and copies them.

use crate::conv::desc::ConvDesc;
use crate::dropout::Dropout;
use crate::pooling::Pooling;
use crate::tensor::TensorDesc;
use std::ffi::c_void;
use std::sync::OnceLock;
use zlocm_dnn_sys::miopenDataType_t::*;

unsafe extern "C" {
    fn malloc(n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
}

type NewFn = unsafe extern "C" fn(usize) -> *mut c_void;
type DeleteFn = unsafe extern "C" fn(*mut c_void, usize);

/// The process's `operator new(size_t)` and sized `operator delete`, else malloc and free (a process without the C++
/// runtime has no C++ objects to share them with).
fn allocator() -> (Option<NewFn>, Option<DeleteFn>) {
    static A: OnceLock<(usize, usize)> = OnceLock::new();
    let &(n, d) = A.get_or_init(|| {
        let this = libloading::os::unix::Library::this();
        // SAFETY: the symbols are libstdc++'s operator new and delete, of these signatures.
        unsafe {
            let n = this.get::<NewFn>(b"_Znwm\0").map(|f| *f as usize).unwrap_or(0);
            let d = this.get::<DeleteFn>(b"_ZdlPvm\0").map(|f| *f as usize).unwrap_or(0);
            if n == 0 || d == 0 { (0, 0) } else { (n, d) }
        }
    });
    if n == 0 {
        return (None, None);
    }
    // SAFETY: the addresses of the functions found above, of these types.
    unsafe { (Some(std::mem::transmute::<usize, NewFn>(n)), Some(std::mem::transmute::<usize, DeleteFn>(d))) }
}

/// `bytes` of memory from `operator new`.
fn alloc(bytes: usize) -> *mut u8 {
    match allocator().0 {
        // SAFETY: operator new, which throws rather than return null.
        Some(n) => unsafe { n(bytes) }.cast(),
        None => {
            // SAFETY: C's allocator.
            let p = unsafe { malloc(bytes.max(1)) }.cast::<u8>();
            if p.is_null() {
                std::process::abort();
            }
            p
        }
    }
}

/// Returns `bytes` at `p` that `alloc` gave.
fn dealloc(p: *mut u8, bytes: usize) {
    match allocator().1 {
        // SAFETY: memory operator new gave, of this size.
        Some(d) => unsafe { d(p.cast(), bytes) },
        // SAFETY: memory malloc gave.
        None => unsafe { free(p.cast()) },
    }
}

/// `std::vector<T>`: begin, end and end of capacity.
#[repr(C)]
pub struct StdVec<T> {
    begin: *mut T,
    end: *mut T,
    cap: *mut T,
}

impl<T: Copy> StdVec<T> {
    /// An empty vector, as its default constructor makes it.
    pub const EMPTY: Self = Self { begin: std::ptr::null_mut(), end: std::ptr::null_mut(), cap: std::ptr::null_mut() };

    /// The elements.
    pub fn as_slice(&self) -> &[T] {
        if self.begin.is_null() {
            return &[];
        }
        // SAFETY: a vector's elements lie between begin and end.
        unsafe { std::slice::from_raw_parts(self.begin, self.end.offset_from(self.begin) as usize) }
    }

    fn capacity(&self) -> usize {
        // SAFETY: both ends of one allocation, or both null.
        if self.begin.is_null() { 0 } else { unsafe { self.cap.offset_from(self.begin) as usize } }
    }

    /// Makes the elements `v`, as `operator=` does (the memory kept when it has room).
    pub fn assign(&mut self, v: &[T]) {
        if v.len() > self.capacity() {
            self.free();
            if v.is_empty() {
                return;
            }
            self.begin = alloc(size_of_val(v)).cast();
            // SAFETY: the allocation just made, of `v.len()` elements.
            self.cap = unsafe { self.begin.add(v.len()) };
        }
        if !v.is_empty() {
            // SAFETY: room for `v.len()` elements (checked above).
            unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), self.begin, v.len()) };
        }
        // SAFETY: within the allocation, or null plus 0.
        self.end = if self.begin.is_null() { self.begin } else { unsafe { self.begin.add(v.len()) } };
    }

    /// A new vector of `v`.
    pub fn of(v: &[T]) -> Self {
        let mut s = Self::EMPTY;
        s.assign(v);
        s
    }

    /// Frees the memory, leaving an empty vector.
    pub fn free(&mut self) {
        if !self.begin.is_null() {
            dealloc(self.begin.cast(), self.capacity() * size_of::<T>());
        }
        *self = Self::EMPTY;
    }
}

/// `std::string` (the C++11 ABI's): data, length, then the inline buffer or the capacity.
#[repr(C)]
pub struct StdString {
    ptr: *mut u8,
    len: usize,
    buf: [u8; 16],
}

impl StdString {
    /// Makes a string of `s` at `this`, which it points into while short.
    ///
    /// # Safety
    /// `this` is valid for writes and stays where it is while the string lives there.
    pub unsafe fn init(this: *mut Self, s: &[u8]) {
        // SAFETY: the caller's.
        unsafe {
            let buf = (&raw mut (*this).buf).cast::<u8>();
            let ptr = if s.len() < 16 {
                buf
            } else {
                buf.cast::<usize>().write_unaligned(s.len());
                alloc(s.len() + 1)
            };
            std::ptr::copy_nonoverlapping(s.as_ptr(), ptr, s.len());
            ptr.add(s.len()).write(0);
            (&raw mut (*this).ptr).write(ptr);
            (&raw mut (*this).len).write(s.len());
        }
    }

    /// The characters.
    pub fn as_bytes(&self) -> &[u8] {
        // SAFETY: a string's characters.
        unsafe { std::slice::from_raw_parts(self.ptr, self.len) }
    }

    /// Frees the memory of a long string; the string must be made again before use.
    pub fn free(&mut self) {
        let buf = (&raw mut self.buf).cast::<u8>();
        if self.ptr != buf {
            // SAFETY: a long string's capacity is in the buffer's first word.
            let cap = unsafe { buf.cast::<usize>().read_unaligned() };
            dealloc(self.ptr, cap + 1);
        }
    }

    /// Makes the string `s` in place.
    pub fn assign(&mut self, s: &[u8]) {
        self.free();
        // SAFETY: `self` stays where it is.
        unsafe { Self::init(self, s) };
    }
}

/// `std::optional<T>` of a trivial `T`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Opt<T: Copy> {
    value: T,
    engaged: bool,
}

impl<T: Copy + Default> Opt<T> {
    pub fn of(v: Option<T>) -> Self {
        Self { value: v.unwrap_or_default(), engaged: v.is_some() }
    }
    pub fn get(&self) -> Option<T> {
        self.engaged.then_some(self.value)
    }
}

/// `miopen::TensorDescriptor` (`tensor.hpp:303-327`).
#[repr(C)]
pub struct CxxTensor {
    pub lens: StdVec<usize>,
    pub strides: StdVec<usize>,
    pub packed: bool,
    pub vector_length: usize,
    pub dtype: u32,
    pub cast_type: Opt<u32>,
    pub layout: Opt<u32>,
    pub cached_layout_enum: Opt<u32>,
    pub cached_layout_enum_calculated: bool,
    pub cached_layout_str: StdString,
    pub cached_permutation: StdVec<i64>,
    pub cached_lengths_fit: Opt<bool>,
    pub cached_strides_fit: Opt<bool>,
}

const _: () = assert!(size_of::<CxxTensor>() == 160 && std::mem::offset_of!(CxxTensor, cached_layout_str) == 96);

impl CxxTensor {
    /// Makes `TensorDescriptor()` at `this`: no dimensions, float, packed.
    ///
    /// # Safety
    /// `this` is valid for writes of a `CxxTensor` and stays where it is.
    pub unsafe fn init(this: *mut Self) {
        // SAFETY: the caller's; every field is written before the value is used.
        unsafe {
            this.write(Self {
                lens: StdVec::EMPTY,
                strides: StdVec::EMPTY,
                packed: true,
                vector_length: 1,
                dtype: miopenFloat,
                cast_type: Opt::of(None),
                layout: Opt::of(None),
                cached_layout_enum: Opt::of(None),
                cached_layout_enum_calculated: false,
                cached_layout_str: StdString { ptr: std::ptr::null_mut(), len: 0, buf: [0; 16] },
                cached_permutation: StdVec::EMPTY,
                cached_lengths_fit: Opt::of(None),
                cached_strides_fit: Opt::of(None),
            });
            StdString::init(&raw mut (*this).cached_layout_str, b"");
        }
    }

    /// Makes the descriptor `t` at `this`.
    ///
    /// # Safety
    /// As `init`.
    pub unsafe fn init_from(this: *mut Self, t: &TensorDesc) {
        // SAFETY: the caller's.
        unsafe {
            Self::init(this);
            (*this).set(t);
        }
    }

    /// Assigns the descriptor `t`, its caches cleared.
    pub fn set(&mut self, t: &TensorDesc) {
        self.lens.assign(&t.lens);
        self.strides.assign(&t.strides);
        self.packed = t.lens.is_empty() || t.is_packed();
        self.vector_length = t.vector;
        self.dtype = t.dtype;
        self.cast_type = Opt::of(t.cast);
        self.layout = Opt::of(t.layout);
        self.cached_layout_enum = Opt::of(None);
        self.cached_layout_enum_calculated = false;
        self.cached_layout_str.assign(b"");
        self.cached_permutation.free();
        self.cached_lengths_fit = Opt::of(None);
        self.cached_strides_fit = Opt::of(None);
    }

    /// The descriptor as zlocm's.
    pub fn desc(&self) -> TensorDesc {
        TensorDesc {
            dtype: self.dtype,
            lens: self.lens.as_slice().to_vec(),
            strides: self.strides.as_slice().to_vec(),
            layout: self.layout.get(),
            vector: self.vector_length,
            cast: self.cast_type.get(),
        }
    }

    /// Ends the descriptor at `this`.
    ///
    /// # Safety
    /// `this` is a descriptor `init` made.
    pub unsafe fn drop_at(this: *mut Self) {
        // SAFETY: the caller's.
        let t = unsafe { &mut *this };
        t.lens.free();
        t.strides.free();
        t.cached_layout_str.free();
        t.cached_permutation.free();
    }
}

/// `miopen::ConvolutionDescriptor` (`convolution.hpp:193-203`, with `ConvolutionAttribute` of lines 70-140).
#[repr(C)]
pub struct CxxConv {
    pub spatial_dim: usize,
    pub mode: u32,
    pub padding_mode: u32,
    pub pads: StdVec<i32>,
    pub strides: StdVec<i32>,
    pub dilations: StdVec<i32>,
    pub trans_output_pads: StdVec<i32>,
    pub group_count: i32,
    pub lowp_quant: f32,
    pub find_mode: i32,
    pub fp16_alt: i32,
    pub fp8_rounding_mode: u32,
    pub fp8_seed: u32,
    pub deterministic: i32,
}

const _: () = assert!(size_of::<CxxConv>() == 144 && std::mem::offset_of!(CxxConv, fp16_alt) == 124);

impl CxxConv {
    /// Writes `c` at `this` (made or not, as `made` says).
    ///
    /// # Safety
    /// `this` is valid for a `CxxConv`, a made one when `made`.
    pub unsafe fn write(this: *mut Self, c: &ConvDesc, made: bool) {
        // SAFETY: the caller's.
        unsafe {
            if !made {
                this.write(Self {
                    spatial_dim: 0,
                    mode: 0,
                    padding_mode: 0,
                    pads: StdVec::EMPTY,
                    strides: StdVec::EMPTY,
                    dilations: StdVec::EMPTY,
                    trans_output_pads: StdVec::EMPTY,
                    group_count: 1,
                    lowp_quant: 1.0,
                    find_mode: 0,
                    fp16_alt: -1,
                    fp8_rounding_mode: 0,
                    fp8_seed: 0,
                    deterministic: 0,
                });
            }
            let h = &mut *this;
            h.spatial_dim = c.pads.len();
            h.mode = c.mode;
            h.padding_mode = c.padding_mode;
            h.pads.assign(&c.pads);
            h.strides.assign(&c.strides);
            h.dilations.assign(&c.dilations);
            h.trans_output_pads.assign(&c.trans_pads);
            h.group_count = c.groups;
            h.find_mode = c.find_mode;
            h.fp16_alt = c.fp16_alt;
            h.fp8_rounding_mode = c.fp8_rounding as u32;
            h.fp8_seed = c.fp8_seed;
            h.deterministic = c.deterministic;
        }
    }

    /// Ends the descriptor at `this`.
    ///
    /// # Safety
    /// `this` is one `write` made.
    pub unsafe fn drop_at(this: *mut Self) {
        // SAFETY: the caller's.
        let h = unsafe { &mut *this };
        for v in [&mut h.pads, &mut h.strides, &mut h.dilations, &mut h.trans_output_pads] {
            v.free();
        }
    }
}

/// `miopen::PoolingDescriptor` (`pooling.hpp:153-162`).
#[repr(C)]
pub struct CxxPooling {
    pub lens: StdVec<i32>,
    pub strides: StdVec<i32>,
    pub pads: StdVec<i32>,
    pub mode: u32,
    pub pmode: u32,
    pub index_type: u32,
    pub workspace_index_mode: u32,
}

const _: () = assert!(size_of::<CxxPooling>() == 88);

impl CxxPooling {
    /// Writes `p` at `this` (made or not, as `made` says). The padding mode, which zlocm's descriptor does not hold,
    /// is kept while the window, pads, strides and mode stay, else MIOpen's default, as the C API's setters assign a
    /// new descriptor of it.
    ///
    /// # Safety
    /// `this` is valid for a `CxxPooling`, a made one when `made`.
    pub unsafe fn write(this: *mut Self, p: &Pooling, made: bool) {
        // SAFETY: the caller's.
        unsafe {
            if !made {
                this.write(Self {
                    lens: StdVec::EMPTY,
                    strides: StdVec::EMPTY,
                    pads: StdVec::EMPTY,
                    mode: 0,
                    pmode: 0,
                    index_type: 0,
                    workspace_index_mode: 0,
                });
            }
            let h = &mut *this;
            let same = h.lens.as_slice() == p.window.as_slice()
                && h.strides.as_slice() == p.strides.as_slice()
                && h.pads.as_slice() == p.pads.as_slice()
                && h.mode == p.mode;
            if !same {
                h.pmode = zlocm_dnn_sys::miopenPaddingMode_t::miopenPaddingDefault;
            }
            h.lens.assign(&p.window);
            h.strides.assign(&p.strides);
            h.pads.assign(&p.pads);
            h.mode = p.mode;
            h.index_type = p.index_type;
            h.workspace_index_mode = p.index_mode;
        }
    }

    /// Takes what a program assigned to the descriptor into `p`.
    pub fn read(&self, p: &mut Pooling) {
        if p.window != self.lens.as_slice() {
            p.window = self.lens.as_slice().to_vec();
        }
        if p.strides != self.strides.as_slice() {
            p.strides = self.strides.as_slice().to_vec();
        }
        if p.pads != self.pads.as_slice() {
            p.pads = self.pads.as_slice().to_vec();
        }
        p.mode = self.mode;
        p.index_type = self.index_type;
        p.index_mode = self.workspace_index_mode;
    }

    /// Ends the descriptor at `this`.
    ///
    /// # Safety
    /// `this` is one `write` made.
    pub unsafe fn drop_at(this: *mut Self) {
        // SAFETY: the caller's.
        let h = unsafe { &mut *this };
        for v in [&mut h.lens, &mut h.strides, &mut h.pads] {
            v.free();
        }
    }
}

/// `miopen::DropoutDescriptor` (`dropout.hpp:61-69`).
#[repr(C)]
pub struct CxxDropout {
    pub dropout: f32,
    pub pstates: u64,
    pub state_size: usize,
    pub seed: u64,
    pub use_mask: bool,
    pub state_evo: bool,
    pub rng_mode: u32,
    pub data_type: u32,
}

const _: () = assert!(size_of::<CxxDropout>() == 48 && std::mem::offset_of!(CxxDropout, rng_mode) == 36);

impl CxxDropout {
    /// Writes `d` at `this` (`dataType_` is always float, as MIOpen's constructor sets it, `dropout.cpp:42`).
    ///
    /// # Safety
    /// `this` is valid for writes of a `CxxDropout`.
    pub unsafe fn write(this: *mut Self, d: &Dropout) {
        // SAFETY: the caller's.
        unsafe {
            this.write(Self {
                dropout: d.dropout,
                pstates: d.states,
                state_size: d.states_size,
                seed: d.seed,
                use_mask: d.use_mask,
                state_evo: d.state_evo,
                rng_mode: d.rng_mode,
                data_type: miopenFloat,
            })
        };
    }
}
