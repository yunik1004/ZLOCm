//! NVIDIA's cuDNN 9, loaded from `libcudnn.so.9` on first use (`zlocm_entry::open_nvidia`). Each module declares
//! the functions it calls as a table (`cudnn_fns!`), resolved once; types and values follow cuDNN 9's headers
//! (`cudnn_graph.h`, `cudnn_ops.h`, `cudnn_cnn.h`, `cudnn_adv.h`). Also here: cuDNN's statuses and data types as
//! MIOpen's, and the tensor and filter descriptors operations take, made from MIOpen tensor descriptors.
#![allow(non_snake_case)]

use crate::entry::{R, Status};
use crate::tensor::TensorDesc;
use std::ffi::{c_int, c_void};
use std::sync::OnceLock;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;

pub type CudnnStatus = c_int;
pub type Handle = *mut c_void;
pub type Desc = *mut c_void;

/// `cudnnDataType_t` values.
pub mod dt {
    pub const FLOAT: u32 = 0;
    pub const DOUBLE: u32 = 1;
    pub const HALF: u32 = 2;
    pub const INT8: u32 = 3;
    pub const INT32: u32 = 4;
    pub const BFLOAT16: u32 = 9;
    pub const INT64: u32 = 10;
}

/// `cudnnTensorFormat_t` values.
pub const FORMAT_NCHW: u32 = 0;
pub const FORMAT_NHWC: u32 = 1;

/// libcudnn, loaded once.
pub fn library() -> Option<&'static libloading::Library> {
    static LIB: OnceLock<Option<libloading::Library>> = OnceLock::new();
    LIB.get_or_init(|| match zlocm_entry::open_nvidia("libcudnn.so.9") {
        Ok(l) => Some(l),
        Err(e) => {
            zlocm_entry::warn_once(&format!("MIOpen: {e}"));
            None
        }
    })
    .as_ref()
}

/// `struct NAME { fn cudnnX(args) -> ret; ... }`: a table of cuDNN functions, `NAME::get()` resolving it once
/// (`miopenStatusNotInitialized` when libcudnn or one of the functions is missing).
macro_rules! cudnn_fns {
    ($vis:vis struct $name:ident { $(fn $f:ident($($a:ident: $t:ty),* $(,)?) -> $r:ty;)* }) => {
        #[allow(non_snake_case)]
        $vis struct $name { $(pub $f: unsafe extern "C" fn($($t),*) -> $r,)* }
        impl $name {
            /// The functions, resolved from libcudnn once.
            pub fn get() -> $crate::entry::R<&'static Self> {
                static TABLE: ::std::sync::OnceLock<Option<$name>> = ::std::sync::OnceLock::new();
                TABLE
                    .get_or_init(|| {
                        let lib = $crate::cudnn::library()?;
                        Some(Self {
                            $($f: {
                                // SAFETY: the symbol is cuDNN's function of this signature (cuDNN 9's headers).
                                match unsafe { lib.get::<unsafe extern "C" fn($($t),*) -> $r>(
                                    concat!(stringify!($f), "\0").as_bytes()) } {
                                    Ok(f) => *f,
                                    Err(e) => {
                                        ::zlocm_entry::warn_once(&format!("MIOpen: libcudnn: {e}"));
                                        return None;
                                    }
                                }
                            },)*
                        })
                    })
                    .as_ref()
                    .ok_or(::zlocm_dnn_sys::miopenStatus_t::miopenStatusNotInitialized)
            }
        }
    };
}
pub(crate) use cudnn_fns;

cudnn_fns! {
    pub struct Core {
        fn cudnnCreate(handle: *mut Handle) -> CudnnStatus;
        fn cudnnDestroy(handle: Handle) -> CudnnStatus;
        fn cudnnSetStream(handle: Handle, stream: *mut c_void) -> CudnnStatus;
        fn cudnnGetErrorString(status: CudnnStatus) -> *const std::ffi::c_char;
        fn cudnnCreateTensorDescriptor(d: *mut Desc) -> CudnnStatus;
        fn cudnnSetTensorNdDescriptor(d: Desc, dt: u32, n: c_int, dims: *const c_int, strides: *const c_int)
            -> CudnnStatus;
        fn cudnnDestroyTensorDescriptor(d: Desc) -> CudnnStatus;
        fn cudnnCreateFilterDescriptor(d: *mut Desc) -> CudnnStatus;
        fn cudnnSetFilterNdDescriptor(d: Desc, dt: u32, format: u32, n: c_int, dims: *const c_int) -> CudnnStatus;
        fn cudnnDestroyFilterDescriptor(d: Desc) -> CudnnStatus;
    }
}

/// cuDNN's status as MIOpen's: success, or the failure closest in meaning.
pub fn status(s: CudnnStatus) -> Status {
    match s {
        0 => miopenStatusSuccess,
        1000..=1999 => miopenStatusNotInitialized,
        2000..=2999 => miopenStatusBadParm,
        3000..=3999 => miopenStatusUnsupportedOp,
        4003 | 4004 => miopenStatusAllocFailed,
        _ => miopenStatusInternalError,
    }
}

/// `Ok` for `CUDNN_STATUS_SUCCESS`, else the MIOpen status, logged with `ZLOCM_LOG=trace` with `what` failed.
pub fn check(s: CudnnStatus, what: &str) -> R {
    if s == 0 {
        return Ok(());
    }
    if zlocm_entry::tracing() {
        let text = Core::get()
            .ok()
            // SAFETY: cuDNN returns a static NUL-terminated string.
            .map(|c| unsafe { std::ffi::CStr::from_ptr((c.cudnnGetErrorString)(s)) }.to_string_lossy().into_owned())
            .unwrap_or_default();
        eprintln!("zlocm: MIOpen: {what}: cuDNN status {s} {text}");
    }
    Err(status(s))
}

/// Calls a cuDNN function and converts its status: `call!(table.cudnnX(args...))`.
macro_rules! call {
    ($t:ident . $f:ident ( $($a:expr),* $(,)? )) => {
        // SAFETY: the arguments follow cuDNN's contract for the function, as the caller built them.
        $crate::cudnn::check(unsafe { ($t.$f)($($a),*) }, stringify!($f))
    };
}
pub(crate) use call;

/// The cuDNN data type of a MIOpen one; `miopenStatusUnsupportedOp` for the types cuDNN lacks (AMD's FNUZ 8-bit
/// floats).
pub fn data_type(t: u32) -> R<u32> {
    Ok(match t {
        miopenHalf => dt::HALF,
        miopenFloat => dt::FLOAT,
        miopenInt32 => dt::INT32,
        miopenInt8 => dt::INT8,
        miopenBFloat16 => dt::BFLOAT16,
        miopenDouble => dt::DOUBLE,
        miopenInt64 => dt::INT64,
        _ => return Err(miopenStatusUnsupportedOp),
    })
}

/// A cuDNN tensor descriptor, destroyed on drop.
pub struct Tensor(pub Desc);

impl Tensor {
    /// A descriptor of `t`'s shape and strides with at least `min_dims` dimensions (trailing ones of length 1 are
    /// added: cuDNN's operations take 4 or more), as the data type `dtype` (cuDNN's), or `t`'s own when `None`.
    pub fn new(t: &TensorDesc, min_dims: usize, dtype: Option<u32>) -> R<Self> {
        let (lens, strides) = t.padded(min_dims);
        Self::with(&lens, &strides, dtype.map_or_else(|| data_type(t.dtype), Ok)?)
    }

    /// A descriptor of `lens` and `strides` of the cuDNN type `dtype`.
    pub fn with(lens: &[usize], strides: &[usize], dtype: u32) -> R<Self> {
        let c = Core::get()?;
        let dims = ints(lens)?;
        let strides = ints(strides)?;
        let mut d = std::ptr::null_mut();
        call!(c.cudnnCreateTensorDescriptor(&mut d))?;
        let t = Self(d);
        call!(c.cudnnSetTensorNdDescriptor(d, dtype, dims.len() as c_int, dims.as_ptr(), strides.as_ptr()))?;
        Ok(t)
    }
}

impl Drop for Tensor {
    fn drop(&mut self) {
        if let Ok(c) = Core::get() {
            // SAFETY: a descriptor this value owns.
            unsafe { (c.cudnnDestroyTensorDescriptor)(self.0) };
        }
    }
}

/// A cuDNN filter descriptor, destroyed on drop.
pub struct Filter(pub Desc);

impl Filter {
    /// A filter of `lens` (K, C, spatial...) stored as `format` (`FORMAT_NCHW` or `FORMAT_NHWC`).
    pub fn new(lens: &[usize], dtype: u32, format: u32) -> R<Self> {
        let c = Core::get()?;
        let dims = ints(lens)?;
        let mut d = std::ptr::null_mut();
        call!(c.cudnnCreateFilterDescriptor(&mut d))?;
        let f = Self(d);
        call!(c.cudnnSetFilterNdDescriptor(d, dtype, format, dims.len() as c_int, dims.as_ptr()))?;
        Ok(f)
    }
}

impl Drop for Filter {
    fn drop(&mut self) {
        if let Ok(c) = Core::get() {
            // SAFETY: a descriptor this value owns.
            unsafe { (c.cudnnDestroyFilterDescriptor)(self.0) };
        }
    }
}

/// `v` as C ints; `miopenStatusBadParm` when one does not fit.
pub fn ints(v: &[usize]) -> R<Vec<c_int>> {
    v.iter().map(|&x| c_int::try_from(x).map_err(|_| miopenStatusBadParm)).collect()
}

/// A pointer to a scaling factor of cuDNN's type for the data type `dtype`: double for double data, float else.
pub enum Scale {
    F32(f32),
    F64(f64),
}

impl Scale {
    /// `v` in the type cuDNN reads for the cuDNN data type `dtype`.
    pub fn new(v: f64, dtype: u32) -> Self {
        if dtype == dt::DOUBLE { Self::F64(v) } else { Self::F32(v as f32) }
    }

    pub fn ptr(&self) -> *const c_void {
        match self {
            Self::F32(v) => (v as *const f32).cast(),
            Self::F64(v) => (v as *const f64).cast(),
        }
    }
}
