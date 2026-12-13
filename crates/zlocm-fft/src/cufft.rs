//! NVIDIA's cuFFT: the functions zlocm-fft uses, resolved from `libcufft.so.12` on first use (`zlocm_entry::open_nvidia`),
//! and cuFFT plans shared by every zlocm plan of the same shape on the same device. Types and values follow `cufft.h`
//! and `cufftXt.h` of CUDA 13.
#![allow(non_snake_case)]

use std::collections::HashMap;
use std::ffi::{c_int, c_longlong, c_void};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use zlocm_cuda::CUstream;

/// `cufftResult`.
pub type Status = c_int;
/// `cufftHandle`.
pub type Handle = c_int;

pub const SUCCESS: Status = 0;

/// `cudaDataType` values of the types cuFFT transforms.
pub mod dtype {
    pub const R_32F: u32 = 0;
    pub const R_64F: u32 = 1;
    pub const R_16F: u32 = 2;
    pub const C_32F: u32 = 4;
    pub const C_64F: u32 = 5;
    pub const C_16F: u32 = 6;
}

macro_rules! cufft {
    ($($name:ident($($t:ty),* $(,)?);)*) => {
        /// The resolved cuFFT entry points.
        pub struct CuFft {
            $(pub $name: unsafe extern "C" fn($($t),*) -> Status,)*
            _lib: libloading::Library,
        }

        impl CuFft {
            fn load() -> Result<Self, String> {
                let lib = zlocm_entry::open_nvidia("libcufft.so.12")?;
                Ok(Self {
                    $($name: *unsafe { lib.get(concat!(stringify!($name), "\0").as_bytes()) }
                        .map_err(|e| format!("{}: {e}", stringify!($name)))?,)*
                    _lib: lib,
                })
            }
        }
    };
}

cufft! {
    cufftCreate(*mut Handle);
    cufftDestroy(Handle);
    cufftSetAutoAllocation(Handle, c_int);
    cufftXtMakePlanMany(Handle, c_int, *mut c_longlong, *mut c_longlong, c_longlong, c_longlong, u32,
        *mut c_longlong, c_longlong, c_longlong, u32, c_longlong, *mut usize, u32);
    cufftSetWorkArea(Handle, *mut c_void);
    cufftSetStream(Handle, CUstream);
    cufftXtExec(Handle, *mut c_void, *mut c_void, c_int);
}

/// cuFFT, loaded on first use.
pub fn cufft() -> Result<&'static CuFft, &'static str> {
    static LIB: OnceLock<Result<CuFft, String>> = OnceLock::new();
    LIB.get_or_init(|| CuFft::load().inspect_err(|e| zlocm_entry::warn_once(&format!("zlocm-fft: {e}"))))
        .as_ref()
        .map_err(String::as_str)
}

/// What a cuFFT plan computes: `cufftXtMakePlanMany`'s arguments (lengths slowest first) and the device it is
/// made on.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Shape {
    pub device: c_int,
    pub n: Vec<i64>,
    pub inembed: Vec<i64>,
    pub istride: i64,
    pub idist: i64,
    pub itype: u32,
    pub onembed: Vec<i64>,
    pub ostride: i64,
    pub odist: i64,
    pub otype: u32,
    pub batch: i64,
    pub etype: u32,
}

/// A cuFFT plan without automatic work area allocation; the lock is held while a stream and work area are set
/// and the transform enqueued, so plans sharing it may run from any thread.
pub struct Plan {
    handle: Mutex<Handle>,
    /// The work area bytes each execution needs.
    pub work: usize,
    /// What the plan computes.
    pub shape: Shape,
}

impl Drop for Plan {
    fn drop(&mut self) {
        if let Ok(lib) = cufft() {
            let h = *self.handle.get_mut().unwrap_or_else(|e| e.into_inner());
            // SAFETY: a plan this made, destroyed once.
            unsafe { (lib.cufftDestroy)(h) };
        }
    }
}

impl Plan {
    /// The plan of `shape`, made in the current context unless one alive is shared; `Err` is cuFFT's status.
    pub fn get(shape: &Shape) -> Result<Arc<Plan>, Status> {
        static PLANS: OnceLock<Mutex<HashMap<Shape, Weak<Plan>>>> = OnceLock::new();
        let mut plans = PLANS.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
        if let Some(p) = plans.get(shape).and_then(Weak::upgrade) {
            return Ok(p);
        }
        plans.retain(|_, p| p.strong_count() > 0);
        let p = Arc::new(Self::make(shape)?);
        plans.insert(shape.clone(), Arc::downgrade(&p));
        Ok(p)
    }

    fn make(s: &Shape) -> Result<Plan, Status> {
        let lib = cufft().map_err(|_| 5)?;
        let mut h = 0;
        // SAFETY: writes the handle.
        check(unsafe { (lib.cufftCreate)(&mut h) })?;
        let mut plan = Plan { handle: Mutex::new(h), work: 0, shape: s.clone() };
        // SAFETY: a plan just created.
        check(unsafe { (lib.cufftSetAutoAllocation)(h, 0) })?;
        let (mut n, mut inembed, mut onembed) = (s.n.clone(), s.inembed.clone(), s.onembed.clone());
        let mut work = 0usize;
        // SAFETY: the arrays have rank elements and outlive the call; cuFFT writes the work size.
        check(unsafe {
            (lib.cufftXtMakePlanMany)(
                h,
                n.len() as c_int,
                n.as_mut_ptr(),
                inembed.as_mut_ptr(),
                s.istride,
                s.idist,
                s.itype,
                onembed.as_mut_ptr(),
                s.ostride,
                s.odist,
                s.otype,
                s.batch,
                &mut work,
                s.etype,
            )
        })?;
        plan.work = work;
        Ok(plan)
    }

    /// Enqueues the transform from `input` to `output` on `stream` with `work` (at least `self.work` bytes);
    /// `direction` is -1 (forward) or 1 (inverse) for complex transforms.
    ///
    /// # Safety
    /// The pointers hold the shape's input and output and the work area, on the plan's device.
    pub unsafe fn exec(
        &self,
        stream: CUstream,
        work: *mut c_void,
        input: *mut c_void,
        output: *mut c_void,
        direction: c_int,
    ) -> Result<(), Status> {
        let lib = cufft().map_err(|_| 5)?;
        // The lock keeps another thread from changing the stream or work area until the transform is enqueued.
        let h = self.handle.lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY: the caller's.
        unsafe {
            check((lib.cufftSetStream)(*h, stream))?;
            if self.work > 0 {
                check((lib.cufftSetWorkArea)(*h, work))?;
            }
            check((lib.cufftXtExec)(*h, input, output, direction))
        }
    }
}

fn check(s: Status) -> Result<(), Status> {
    if s == SUCCESS { Ok(()) } else { Err(s) }
}
