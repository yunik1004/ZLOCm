//! A stand-in for rocBLAS in zlocm-rocsolver's tests: the public C functions rocSOLVER uses on its handles (a handle
//! holds a stream, the size query state and the device memory size it learnt; borrowed device memory is poisoned).
//! Included with `#[path = "common/rocblas_mock.rs"] mod rocblas;` next to `common/cuda.rs` as `cuda`.
#![allow(dead_code, clippy::missing_safety_doc)]

use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_cuda::{CUDA_SUCCESS, CUstream, driver};

/// A handle: a stream, the size query state and the device memory size it learnt.
pub struct MockHandle {
    stream: CUstream,
    query: bool,
    size: usize,
}

pub type Handle = *mut c_void;

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rocblas_create_handle(h: *mut Handle) -> u32 {
    let b = Box::new(MockHandle { stream: null_mut(), query: false, size: 0 });
    unsafe { *h = Box::into_raw(b).cast() };
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rocblas_destroy_handle(h: Handle) -> u32 {
    drop(unsafe { Box::from_raw(h.cast::<MockHandle>()) });
    0
}

fn mh<'a>(h: Handle) -> &'a mut MockHandle {
    unsafe { &mut *h.cast::<MockHandle>() }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rocblas_set_stream(h: Handle, s: CUstream) -> u32 {
    mh(h).stream = s;
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rocblas_get_stream(h: Handle, s: *mut CUstream) -> u32 {
    unsafe { *s = mh(h).stream };
    0
}

unsafe fn copy2d(rows: i32, cols: i32, elem: i32, a: u64, lda: i32, b: u64, ldb: i32) -> u32 {
    let d = driver().unwrap();
    for c in 0..cols as u64 {
        for r in 0..rows as u64 {
            let (s, t) = ((r + c * lda as u64) * elem as u64, (r + c * ldb as u64) * elem as u64);
            assert_eq!(unsafe { (d.cuMemcpy)(b + t, a + s, elem as usize) }, CUDA_SUCCESS);
        }
    }
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rocblas_set_vector(
    n: i32,
    e: i32,
    x: *const c_void,
    incx: i32,
    y: *mut c_void,
    incy: i32,
) -> u32 {
    unsafe { copy2d(1, n, e, x as u64, incx, y as u64, incy) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rocblas_get_vector(
    n: i32,
    e: i32,
    x: *const c_void,
    incx: i32,
    y: *mut c_void,
    incy: i32,
) -> u32 {
    unsafe { copy2d(1, n, e, x as u64, incx, y as u64, incy) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rocblas_set_matrix(
    r: i32,
    c: i32,
    e: i32,
    a: *const c_void,
    lda: i32,
    b: *mut c_void,
    ldb: i32,
) -> u32 {
    unsafe { copy2d(r, c, e, a as u64, lda, b as u64, ldb) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rocblas_get_matrix(
    r: i32,
    c: i32,
    e: i32,
    a: *const c_void,
    lda: i32,
    b: *mut c_void,
    ldb: i32,
) -> u32 {
    unsafe { copy2d(r, c, e, a as u64, lda, b as u64, ldb) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rocblas_is_device_memory_size_query(h: Handle) -> bool {
    mh(h).query
}

/// rocBLAS's is variadic (one size per count); with one size, the x86-64 calling convention passes it as a third
/// integer argument.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rocblas_set_optimal_device_memory_size_impl(h: Handle, count: usize, size: usize) -> u32 {
    assert_eq!(count, 1);
    let m = mh(h);
    if size > m.size {
        m.size = size;
        9
    } else {
        10
    }
}

struct Alloc {
    p: u64,
    stream: CUstream,
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rocblas_device_malloc_alloc(
    h: Handle,
    out: *mut *mut c_void,
    count: usize,
    size: usize,
) -> u32 {
    assert_eq!(count, 1);
    let d = driver().unwrap();
    let stream = mh(h).stream;
    let mut p = 0;
    assert_eq!(unsafe { (d.cuMemAllocAsync)(&mut p, size.max(1), stream) }, CUDA_SUCCESS);
    // poison the workspace: the routines must not depend on its contents
    assert_eq!(unsafe { (d.cuMemsetD8Async)(p, 0xff, size.max(1), stream) }, CUDA_SUCCESS);
    unsafe { *out = Box::into_raw(Box::new(Alloc { p, stream })).cast() };
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rocblas_device_malloc_success(a: *mut c_void) -> bool {
    !a.is_null()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rocblas_device_malloc_get(a: *mut c_void, i: usize, out: *mut *mut c_void) -> u32 {
    assert_eq!(i, 0);
    unsafe { *out = (*a.cast::<Alloc>()).p as *mut c_void };
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rocblas_device_malloc_free(a: *mut c_void) -> u32 {
    let a = unsafe { Box::from_raw(a.cast::<Alloc>()) };
    let d = driver().unwrap();
    assert_eq!(unsafe { (d.cuMemFreeAsync)(a.p, a.stream) }, CUDA_SUCCESS);
    0
}

/// Starts (true) or ends the handle's device memory size query; ending returns the size learnt.
pub fn size_query(h: Handle, on: bool) -> usize {
    let m = mh(h);
    m.query = on;
    if on {
        m.size = 0;
    }
    m.size
}
