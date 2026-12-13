//! Helpers of the kernel tests: loading a test code object, device buffers, launches.
#![allow(dead_code, clippy::macro_metavars_in_unsafe)]

/// The shared `missing` (common/require.rs), textually: a test may also load the file as its own module.
mod require {
    include!("require.rs");
}
use amdhip64::*;
use std::ffi::{CString, c_void};
use std::ptr::null_mut;
use zlocm_hip_sys::{hipFunction_t, hipMemcpyDefault, hipModule_t, hipSuccess};

pub mod num;

pub const MATRIX: &[u8] = include_bytes!("../../data/gfx950/matrix.co");

/// Whether the tests run as gfx1250 (`ZLOCM_ARCH=gfx1250`, which zlocm reads too): with its code objects, wave32.
pub fn gfx1250() -> bool {
    std::env::var("ZLOCM_ARCH").is_ok_and(|a| a == "gfx1250")
}

/// Lanes of a wave of the architecture the tests run as.
pub fn lanes() -> usize {
    if gfx1250() { 32 } else { 64 }
}

/// tests/data/kernels/basic.hip, compiled for the architecture the tests run as.
pub fn basic() -> &'static [u8] {
    if gfx1250() { include_bytes!("../../data/gfx1250/basic.co") } else { include_bytes!("../../data/gfx950/basic.co") }
}

/// tests/data/kernels/features.hip, compiled for the architecture the tests run as.
pub fn features() -> &'static [u8] {
    if gfx1250() {
        include_bytes!("../../data/gfx1250/features.co")
    } else {
        include_bytes!("../../data/gfx950/features.co")
    }
}

/// tests/data/kernels/cooperative.hip, compiled for the architecture the tests run as.
pub fn cooperative() -> &'static [u8] {
    if gfx1250() {
        include_bytes!("../../data/gfx1250/cooperative.co")
    } else {
        include_bytes!("../../data/gfx950/cooperative.co")
    }
}

pub fn have_device() -> bool {
    let mut n = 0;
    let found = unsafe { hipGetDeviceCount(&mut n) } == hipSuccess && n > 0;
    if !found {
        require::missing("CUDA device", require::GPU);
    }
    found
}

#[macro_export]
macro_rules! ok {
    ($e:expr) => {
        assert_eq!(unsafe { $e }, zlocm_hip_sys::hipSuccess, "{}", stringify!($e))
    };
}

/// Kernel `name` of `basic()`.
pub fn function(name: &str) -> hipFunction_t {
    function_in(basic(), name)
}

/// Kernel `name` of the code object `co`.
pub fn function_in(co: &[u8], name: &str) -> hipFunction_t {
    // The image must stay valid while the module lives; a leaked copy does.
    let image: &'static [u8] = Box::leak(co.to_vec().into_boxed_slice());
    let (mut m, mut f): (hipModule_t, hipFunction_t) = (null_mut(), null_mut());
    ok!(hipModuleLoadData(&mut m, image.as_ptr() as *const c_void));
    let n = CString::new(name).unwrap();
    ok!(hipModuleGetFunction(&mut f, m, n.as_ptr()));
    f
}

/// Device memory holding `data`.
pub fn upload<T: Copy>(data: &[T]) -> *mut c_void {
    let mut p = null_mut();
    let bytes = std::mem::size_of_val(data).max(4);
    ok!(hipMalloc(&mut p, bytes));
    ok!(hipMemcpy(p, data.as_ptr() as *const c_void, std::mem::size_of_val(data), hipMemcpyDefault));
    p
}

pub fn download<T: Copy + Default>(p: *mut c_void, n: usize) -> Vec<T> {
    let mut v = vec![T::default(); n];
    ok!(hipMemcpy(v.as_mut_ptr() as *mut c_void, p, n * std::mem::size_of::<T>(), hipMemcpyDefault));
    ok!(hipFree(p));
    v
}

/// Launches `f` with `args` (each a pointer to one argument's value) and waits for it.
pub fn run(f: hipFunction_t, grid: [u32; 3], block: [u32; 3], args: &mut [*mut c_void]) {
    launch(f, grid, block, args);
    ok!(hipDeviceSynchronize());
}

/// Launches `f` with `args` (each a pointer to one argument's value).
pub fn launch(f: hipFunction_t, grid: [u32; 3], block: [u32; 3], args: &mut [*mut c_void]) {
    ok!(hipModuleLaunchKernel(
        f,
        grid[0],
        grid[1],
        grid[2],
        block[0],
        block[1],
        block[2],
        0,
        null_mut(),
        args.as_mut_ptr(),
        null_mut()
    ));
}

pub fn arg<T>(v: &mut T) -> *mut c_void {
    v as *mut T as *mut c_void
}

/// Runs kernel `name` of `co` with `grid` blocks of `block` threads on (out, `a`, `b`, n = `a`'s length) and returns
/// `out_len` dwords of out, each 0xDEAD before.
pub fn run_kernel(co: &[u8], name: &str, grid: u32, block: u32, a: &[u32], b: &[u32], out_len: usize) -> Vec<u32> {
    let f = function_in(co, name);
    let (mut out, mut pa, mut pb) = (upload(&vec![0xDEADu32; out_len]), upload(a), upload(b));
    let mut n = a.len() as i32;
    run(f, [grid, 1, 1], [block, 1, 1], &mut [arg(&mut out), arg(&mut pa), arg(&mut pb), arg(&mut n)]);
    download(out, out_len)
}
