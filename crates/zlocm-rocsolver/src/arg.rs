//! The arguments of rocSOLVER's typed functions as the routines take them (`rocsolver_entry_points!` converts
//! them): every array, alone or one of a batch, a [`Buf`]; every integer an `i64`.

use std::ffi::c_void;
use std::marker::PhantomData;
use zlocm_rocsolver_sys::{rocblas_double_complex, rocblas_float_complex, rocblas_handle, rocsolver_rfinfo};

/// An element type of rocSOLVER's arrays: float, double and their complex pairs.
pub trait Elem: Copy + Default + Send + Sync + std::fmt::Debug + 'static {
    /// The real type of the same precision.
    type Real: Elem<Real = Self::Real> + Into<f64> + PartialOrd;
    /// The precision's letter in kernel names (s, d, c, z).
    const P: &'static str;
    /// The precision's letter in cuSOLVER's and cuBLAS's names (S, D, C, Z).
    const NV: &'static str;
    const COMPLEX: bool;
    /// `cudaDataType` (CUDA_R_32F, ...).
    const CUDA: u32;
    /// The value with real part `re` and imaginary part `im` (dropped for a real type).
    fn mk(re: f64, im: f64) -> Self;
    fn re(self) -> f64;
    fn im(self) -> f64;
}

macro_rules! real {
    ($t:ty, $p:literal, $nv:literal, $cuda:literal) => {
        impl Elem for $t {
            type Real = $t;
            const P: &'static str = $p;
            const NV: &'static str = $nv;
            const COMPLEX: bool = false;
            const CUDA: u32 = $cuda;
            fn mk(re: f64, _: f64) -> Self {
                re as $t
            }
            fn re(self) -> f64 {
                self as f64
            }
            fn im(self) -> f64 {
                0.0
            }
        }
    };
}
real!(f32, "s", "S", 0);
real!(f64, "d", "D", 1);

macro_rules! complex {
    ($t:ty, $r:ty, $p:literal, $nv:literal, $cuda:literal) => {
        impl Elem for $t {
            type Real = $r;
            const P: &'static str = $p;
            const NV: &'static str = $nv;
            const COMPLEX: bool = true;
            const CUDA: u32 = $cuda;
            fn mk(re: f64, im: f64) -> Self {
                Self { x: re as $r, y: im as $r }
            }
            fn re(self) -> f64 {
                self.x as f64
            }
            fn im(self) -> f64 {
                self.y as f64
            }
        }
    };
}
complex!(rocblas_float_complex, f32, "c", "C", 4);
complex!(rocblas_double_complex, f64, "z", "Z", 5);

/// The 32- or 64-bit integers of an integer array, as [`Buf`]'s type.
#[derive(Clone, Copy, Debug)]
pub struct Int;

/// An array of each problem of a batch, laid out as the kernels' `Buf`: problem j's array starts `off` elements
/// after `p + j * stride`, or after `p[j]` when `arr` (an array of device pointers). `wide`: 64-bit integers.
#[repr(C)]
#[derive(Debug)]
pub struct Buf<T> {
    pub p: *mut c_void,
    pub stride: i64,
    pub off: i64,
    pub arr: i32,
    pub wide: i32,
    _t: PhantomData<T>,
}

impl<T> Clone for Buf<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Buf<T> {}

/// An integer array of each problem.
pub type Ints = Buf<Int>;

impl<T> Buf<T> {
    /// The array at `p` (problems `stride` elements apart).
    pub fn new(p: *mut c_void, stride: i64) -> Self {
        Self { p, stride, off: 0, arr: 0, wide: 0, _t: PhantomData }
    }
    /// The arrays of the device array of pointers `p`.
    pub fn array(p: *mut c_void) -> Self {
        Self { p, stride: 0, off: 0, arr: 1, wide: 0, _t: PhantomData }
    }
    /// No array.
    pub fn null() -> Self {
        Self::new(std::ptr::null_mut(), 0)
    }
    pub fn is_null(&self) -> bool {
        self.p.is_null()
    }
    /// The same arrays from element `off` on.
    pub fn at(self, off: i64) -> Self {
        Self { off: self.off + off, ..self }
    }
    /// The arrays at `p` (an array of pointers when this is one), `stride` and `off` elements as given.
    pub fn moved(self, p: *mut c_void, stride: i64, off: i64) -> Self {
        Self { p, stride, off, ..self }
    }
    /// The same memory seen as arrays of U (with `wide` 64-bit integers when U is [`Int`]).
    pub fn cast<U>(self) -> Buf<U> {
        Buf { p: self.p, stride: self.stride, off: self.off, arr: self.arr, wide: self.wide, _t: PhantomData }
    }
    /// The address of problem j's array, for a strided `Buf` (`elem`: bytes of an element).
    pub fn addr(&self, j: i64, elem: usize) -> u64 {
        debug_assert!(self.arr == 0);
        (self.p as i64 + (j * self.stride + self.off) * elem as i64) as u64
    }
}

impl Ints {
    /// The integers at `p`, 64-bit when `wide`.
    pub fn ints(p: *mut c_void, stride: i64, wide: bool) -> Self {
        Self { wide: wide as i32, ..Self::new(p, stride) }
    }
    /// The same arrays as 64-bit integers.
    pub fn wide64(self) -> Self {
        Self { wide: 1, ..self }
    }
    /// Bytes of an element.
    pub fn elem(&self) -> usize {
        if self.wide != 0 { 8 } else { 4 }
    }
}

/// The conversion of an argument of a typed rocSOLVER function.
pub trait Arg {
    type Out;
    fn arg(self) -> Self::Out;
}

/// The conversion of a pointer argument followed by its batch stride.
pub trait Strided {
    type Out;
    fn strided(self, stride: i64) -> Self::Out;
}

macro_rules! same {
    ($($t:ty),*) => {$(
        impl Arg for $t {
            type Out = $t;
            fn arg(self) -> $t {
                self
            }
        }
    )*};
}
same!(u32, f32, f64, rocblas_handle, rocsolver_rfinfo);

impl Arg for i32 {
    type Out = i64;
    fn arg(self) -> i64 {
        i64::from(self)
    }
}
impl Arg for i64 {
    type Out = i64;
    fn arg(self) -> i64 {
        self
    }
}

impl<T: Elem> Arg for *mut T {
    type Out = Buf<T>;
    fn arg(self) -> Buf<T> {
        Buf::new(self.cast(), 1)
    }
}
impl<T: Elem> Arg for *const T {
    type Out = Buf<T>;
    fn arg(self) -> Buf<T> {
        Buf::new(self as *mut c_void, 1)
    }
}
impl<T: Elem> Arg for *const *mut T {
    type Out = Buf<T>;
    fn arg(self) -> Buf<T> {
        Buf::array(self as *mut c_void)
    }
}
impl<T: Elem> Strided for *mut T {
    type Out = Buf<T>;
    fn strided(self, stride: i64) -> Buf<T> {
        Buf::new(self.cast(), stride)
    }
}
impl<T: Elem> Strided for *const T {
    type Out = Buf<T>;
    fn strided(self, stride: i64) -> Buf<T> {
        Buf::new(self as *mut c_void, stride)
    }
}

macro_rules! ints {
    ($($t:ty, $wide:literal);*) => {$(
        impl Arg for $t {
            type Out = Ints;
            fn arg(self) -> Ints {
                Ints::ints(self as *mut c_void, 1, $wide)
            }
        }
        impl Strided for $t {
            type Out = Ints;
            fn strided(self, stride: i64) -> Ints {
                Ints::ints(self as *mut c_void, stride, $wide)
            }
        }
    )*};
}
ints!(*mut i32, false; *const i32, false; *mut i64, true; *const i64, true);
