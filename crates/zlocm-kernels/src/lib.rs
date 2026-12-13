//! Kernels zlocm's libraries write in CUDA C++ for what NVIDIA's libraries lack. A crate compiles its `.cu` files
//! with nvcc from its build script (`zlocm_kernels_build::compile`), embeds each fat binary in a [`Kernels`], and
//! launches its functions by name; the module is loaded into each CUDA context on first use there.
//!
//! Loading a module waits for the device's work: a library that launches into a stream behind a wait loads its
//! kernels ([`Kernels::ready`]) when its handle is made. A module loads in relaxed capture mode, so a first use while
//! a stream is captured (in any mode) neither fails nor invalidates the capture.
//!
//! [`device`] has the device and context a library's call works in.

pub mod device;

use std::collections::HashMap;
use std::ffi::{CString, c_uint, c_void};
use std::sync::Mutex;
use zlocm_cuda::{CUDA_SUCCESS, CUfunction, CUresult, CUstream, driver};

/// `CUDA_ERROR_NOT_INITIALIZED`: no driver.
const NOT_INITIALIZED: CUresult = 3;
/// `CUDA_ERROR_INVALID_VALUE`: a name with a NUL.
const INVALID_VALUE: CUresult = 1;
/// `CUDA_ERROR_INVALID_CONTEXT`: no context is current.
const INVALID_CONTEXT: CUresult = 201;

/// (context, function name) to function, and context to module, as integers.
#[derive(Default)]
struct Loaded {
    functions: HashMap<(usize, String), usize>,
    modules: HashMap<usize, usize>,
    /// The contexts the module was loaded into with all its functions (`ready_all`).
    whole: std::collections::HashSet<usize>,
}

/// One fat binary's functions, by context.
pub struct Kernels {
    image: &'static [u8],
    loaded: Mutex<Option<Loaded>>,
}

/// A launch shape: grid and block dimensions and dynamic shared memory bytes.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub grid: (u32, u32, u32),
    pub block: (u32, u32, u32),
    pub shared: u32,
}

impl Shape {
    /// One dimension of `n` threads in blocks of `block`, no dynamic shared memory.
    pub fn linear(n: u64, block: u32) -> Self {
        let blocks = n.div_ceil(u64::from(block)).clamp(1, u64::from(u32::MAX)) as u32;
        Self { grid: (blocks, 1, 1), block: (block, 1, 1), shared: 0 }
    }
}

fn check(r: CUresult) -> Result<(), CUresult> {
    if r == CUDA_SUCCESS { Ok(()) } else { Err(r) }
}

impl Kernels {
    /// The functions of the fat binary `image`.
    pub const fn new(image: &'static [u8]) -> Self {
        Self { image, loaded: Mutex::new(None) }
    }

    /// The function `name` (its `extern "C"` name) in the current context.
    pub fn function(&self, name: &str) -> Result<CUfunction, CUresult> {
        let d = driver().map_err(|_| NOT_INITIALIZED)?;
        let mut ctx = std::ptr::null_mut();
        // SAFETY: writes the current context.
        check(unsafe { (d.cuCtxGetCurrent)(&mut ctx) })?;
        if ctx.is_null() {
            return Err(INVALID_CONTEXT);
        }
        let mut loaded = self.loaded.lock().unwrap_or_else(|e| e.into_inner());
        let Loaded { functions, modules, .. } = loaded.get_or_insert_with(Default::default);
        let key = (ctx as usize, name.to_string());
        if let Some(&f) = functions.get(&key) {
            return Ok(f as CUfunction);
        }
        let module = self.module(d, modules, ctx as usize)?;
        let cname = CString::new(name).map_err(|_| INVALID_VALUE)?;
        let mut f = std::ptr::null_mut();
        // SAFETY: a function of the module just loaded.
        check(unsafe { (d.cuModuleGetFunction)(&mut f, module, cname.as_ptr()) })?;
        functions.insert(key, f as usize);
        Ok(f)
    }

    /// The module in context `ctx` (current), loaded on first use there.
    fn module(
        &self,
        d: &'static zlocm_cuda::Driver,
        modules: &mut HashMap<usize, usize>,
        ctx: usize,
    ) -> Result<zlocm_cuda::CUmodule, CUresult> {
        if let Some(&m) = modules.get(&ctx) {
            return Ok(m as zlocm_cuda::CUmodule);
        }
        let mut m = std::ptr::null_mut();
        let (options, values) = (std::ptr::null_mut(), std::ptr::null_mut());
        let _relaxed = device::RelaxedCapture::new(d);
        // SAFETY: a fat binary nvcc wrote, loaded into the current context and kept for the process.
        check(unsafe { (d.cuModuleLoadDataEx)(&mut m, self.image.as_ptr().cast(), 0, options, values) })?;
        modules.insert(ctx, m as usize);
        Ok(m)
    }

    /// Loads the module into the current context.
    pub fn ready(&self, any_function: &str) -> Result<(), CUresult> {
        self.function(any_function).map(drop)
    }

    /// Loads the module into the current context with every function in it, as HIP loads a code object whole: under
    /// CUDA's lazy loading a function is otherwise loaded at its first use, which then fails when the device's
    /// memory is exhausted. Functions stay lazily loaded with a driver lacking `cuModuleEnumerateFunctions`.
    pub fn ready_all(&self) -> Result<(), CUresult> {
        type Count = unsafe extern "C" fn(*mut c_uint, zlocm_cuda::CUmodule) -> CUresult;
        type Enumerate = unsafe extern "C" fn(*mut CUfunction, c_uint, zlocm_cuda::CUmodule) -> CUresult;
        type Load = unsafe extern "C" fn(CUfunction) -> CUresult;
        let d = driver().map_err(|_| NOT_INITIALIZED)?;
        let mut ctx = std::ptr::null_mut();
        // SAFETY: writes the current context.
        check(unsafe { (d.cuCtxGetCurrent)(&mut ctx) })?;
        if ctx.is_null() {
            return Err(INVALID_CONTEXT);
        }
        let mut loaded = self.loaded.lock().unwrap_or_else(|e| e.into_inner());
        let Loaded { modules, whole, .. } = loaded.get_or_insert_with(Default::default);
        if whole.contains(&(ctx as usize)) {
            return Ok(());
        }
        let module = self.module(d, modules, ctx as usize)?;
        // SAFETY: the driver's functions of these names (cuda.h, 12.4), of these signatures.
        let lib = unsafe { libloading::Library::new("libcuda.so.1") }.map_err(|_| NOT_INITIALIZED)?;
        // SAFETY: as above.
        let found = unsafe {
            (lib.get::<Count>(b"cuModuleGetFunctionCount\0"), lib.get::<Enumerate>(b"cuModuleEnumerateFunctions\0"))
        };
        // SAFETY: as above.
        let (Ok(count), Ok(enumerate), Ok(load)) = (found.0, found.1, unsafe { lib.get::<Load>(b"cuFuncLoad\0") })
        else {
            return Ok(());
        };
        let mut n = 0;
        // SAFETY: writes the count of a loaded module.
        check(unsafe { count(&mut n, module) })?;
        let mut fs = vec![std::ptr::null_mut(); n as usize];
        // SAFETY: room for `n` functions.
        check(unsafe { enumerate(fs.as_mut_ptr(), n, module) })?;
        let _relaxed = device::RelaxedCapture::new(d);
        for f in fs {
            // SAFETY: a function of the module.
            check(unsafe { load(f) })?;
        }
        whole.insert(ctx as usize);
        Ok(())
    }

    /// Launches `name` with `shape` on `stream`.
    ///
    /// # Safety
    /// `args` points at the kernel's parameters, in order, each of its type; the memory they refer to is valid for
    /// what the kernel does with it.
    pub unsafe fn launch(
        &self,
        name: &str,
        shape: Shape,
        stream: CUstream,
        args: &[*const c_void],
    ) -> Result<(), CUresult> {
        let f = self.function(name)?;
        let d = driver().map_err(|_| NOT_INITIALIZED)?;
        let Shape { grid, block, shared } = shape;
        let params = args.as_ptr() as *mut *mut c_void;
        // SAFETY: the caller's; the driver copies the parameters before returning.
        check(unsafe {
            (d.cuLaunchKernel)(
                f,
                grid.0 as c_uint,
                grid.1,
                grid.2,
                block.0,
                block.1,
                block.2,
                shared,
                stream,
                params,
                std::ptr::null_mut(),
            )
        })
    }
}

/// The parameter list of a launch: `args![a, b, c]` is the addresses of `a`, `b` and `c`.
#[macro_export]
macro_rules! args {
    ($($a:expr),* $(,)?) => {
        [$(&$a as *const _ as *const ::std::ffi::c_void),*]
    };
}
