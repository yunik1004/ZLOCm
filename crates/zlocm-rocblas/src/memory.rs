//! rocBLAS's device memory API, as `handle.cpp` and `handle.hpp` of rocBLAS 7.2 define it: each handle has device
//! memory (rocBLAS-managed and grown on demand, of a size the caller set, or the caller's own workspace) that
//! operations borrow last in, first out (`rocblas_device_malloc_*`, which rocSOLVER uses, and zlocm's own
//! operations needing scratch space); in a size query the operations report the memory they would borrow instead of
//! running. Sizes are rounded up to 64 bytes.
#![allow(clippy::missing_safety_doc)]

use crate::handle::{Handle, Owner, cu_ok, cuda_status, driver};
use std::cell::Cell;
use std::ffi::c_void;
use zlocm_rocblas_sys::rocblas_status_::*;
use zlocm_rocblas_sys::{rocblas_device_malloc_base, rocblas_handle, rocblas_status};

/// `size` rounded up to rocBLAS's 64-byte chunk.
pub fn roundup(size: usize) -> usize {
    size.div_ceil(64) * 64
}

thread_local! {
    static DEFAULT_SIZE: Cell<usize> = const { Cell::new(0) };
}

/// The device memory size the next handle made on this thread starts with (0 for the default), forgotten once read.
pub fn take_default_size() -> usize {
    DEFAULT_SIZE.with(|s| s.replace(0))
}

/// Memory borrowed from a handle: `pointers` (null for 0 bytes), returned when dropped.
pub struct Malloc {
    handle: *mut Handle,
    prev_in_use: usize,
    size: usize,
    /// The allocation of a stream-ordered borrow.
    own: u64,
    stream: zlocm_cuda::CUstream,
    pub success: bool,
    pub pointers: Vec<u64>,
}

impl Handle {
    /// Whether `size` more bytes can be borrowed, growing rocBLAS-managed memory if not (as rocBLAS's
    /// `device_allocator`: to the size plus the default, when nothing is borrowed).
    fn reserve(&mut self, size: usize) -> bool {
        if size <= self.mem_size - self.mem_in_use {
            return true;
        }
        if self.owner != Owner::Rocblas || self.mem_in_use != 0 {
            return false;
        }
        let Ok(d) = driver() else { return false };
        let total = size + 32 * 1024 * 1024;
        // SAFETY: the handle's memory, replaced.
        unsafe {
            if self.mem != 0 && (d.cuMemFree_v2)(self.mem) != 0 {
                return false;
            }
            self.mem = 0;
            self.mem_size = 0;
            if (d.cuMemAlloc_v2)(&mut self.mem, total) != 0 {
                self.mem = 0;
                return false;
            }
        }
        self.mem_size = total;
        true
    }

    /// Borrows one block per size of `sizes` (each rounded up), laid out one after the other.
    pub fn malloc(&mut self, sizes: &[usize]) -> Malloc {
        let total: usize = sizes.iter().map(|&s| roundup(s)).sum();
        let mut m = Malloc {
            handle: self,
            prev_in_use: self.mem_in_use,
            size: total,
            own: 0,
            stream: self.stream,
            success: true,
            pointers: vec![0; sizes.len()],
        };
        if total == 0 {
            return m;
        }
        let base = if self.stream_order && self.owner == Owner::Rocblas {
            let mut p = 0;
            // SAFETY: stream-ordered memory, freed on the same stream when the borrow ends.
            m.success = driver().is_ok_and(|d| unsafe { (d.cuMemAllocAsync)(&mut p, total, self.stream) } == 0);
            m.own = p;
            p
        } else {
            m.success = self.reserve(total);
            let p = self.mem + self.mem_in_use as u64;
            if m.success {
                self.mem_in_use += total;
            }
            p
        };
        if m.success {
            let mut at = base;
            for (p, &s) in m.pointers.iter_mut().zip(sizes) {
                *p = if s == 0 { 0 } else { at };
                at += roundup(s) as u64;
            }
        }
        m
    }

    /// In a size query, records `sizes` as an operation's need (`rocblas_status_size_increased` if it is the largest
    /// yet, else `rocblas_status_size_unchanged`); outside one, `rocblas_status_size_query_mismatch`.
    pub fn set_optimal(&mut self, sizes: &[usize]) -> rocblas_status {
        if !self.query {
            return rocblas_status_size_query_mismatch;
        }
        let total: usize = sizes.iter().map(|&s| roundup(s)).sum();
        if total > self.query_size {
            self.query_size = total;
            rocblas_status_size_increased
        } else {
            rocblas_status_size_unchanged
        }
    }

    /// Frees memory the handle owns and makes it rocBLAS-managed with none (`free_existing_device_memory`).
    fn free_memory(&mut self) -> rocblas_status {
        if self.mem_in_use != 0 {
            return rocblas_status_internal_error;
        }
        if self.mem != 0 && self.owner != Owner::UserOwned {
            let Ok(d) = driver() else { return rocblas_status_internal_error };
            // SAFETY: memory the handle allocated.
            let r = unsafe {
                if self.stream_order { (d.cuMemFreeAsync)(self.mem, self.stream) } else { (d.cuMemFree_v2)(self.mem) }
            };
            if r != 0 {
                return cuda_status(r);
            }
        }
        self.mem_size = 0;
        self.mem = 0;
        self.owner = Owner::Rocblas;
        rocblas_status_success
    }
}

impl Drop for Malloc {
    fn drop(&mut self) {
        if !self.success || self.size == 0 {
            return;
        }
        // SAFETY: the handle outlives what is borrowed from it (rocBLAS's rule).
        let h = unsafe { &mut *self.handle };
        if self.own != 0 {
            if let Ok(d) = driver() {
                // SAFETY: the stream-ordered allocation of this borrow.
                unsafe { (d.cuMemFreeAsync)(self.own, self.stream) };
            }
        } else {
            h.mem_in_use -= self.size;
            if h.mem_in_use != self.prev_in_use {
                eprintln!("rocBLAS internal error: device_malloc() RAII object not destroyed in LIFO order.");
                std::process::abort();
            }
        }
    }
}

pub unsafe fn rocblas_start_device_memory_size_query(handle: rocblas_handle) -> rocblas_status {
    // SAFETY: the caller's handle.
    let h = or_return!(unsafe { Handle::of(handle) });
    if h.query {
        return rocblas_status_size_query_mismatch;
    }
    h.query = true;
    h.query_size = 0;
    rocblas_status_success
}

pub unsafe fn rocblas_stop_device_memory_size_query(
    handle: rocblas_handle,
    size: Option<&mut usize>,
) -> rocblas_status {
    // SAFETY: the caller's handle.
    let h = or_return!(unsafe { Handle::of(handle) });
    if !h.query {
        return rocblas_status_size_query_mismatch;
    }
    let Some(size) = size else { return rocblas_status_invalid_pointer };
    *size = h.query_size;
    h.query = false;
    rocblas_status_success
}

pub unsafe fn rocblas_get_device_memory_size(handle: rocblas_handle, size: Option<&mut usize>) -> rocblas_status {
    // SAFETY: the caller's handle.
    let h = or_return!(unsafe { Handle::of(handle) });
    let Some(size) = size else { return rocblas_status_invalid_pointer };
    *size = h.mem_size;
    rocblas_status_success
}

pub unsafe fn rocblas_set_device_memory_size(handle: rocblas_handle, size: usize) -> rocblas_status {
    // SAFETY: the caller's handle.
    unsafe {
        Handle::with(handle, |h| {
            or_return!(crate::handle::ok(h.free_memory()));
            if size == 0 {
                return rocblas_status_success;
            }
            let size = roundup(size);
            let Ok(d) = driver() else { return rocblas_status_internal_error };
            let mut p = 0;
            // SAFETY: the handle's memory, freed with it or when replaced.
            let r = if h.stream_order {
                (d.cuMemAllocAsync)(&mut p, size, h.stream)
            } else {
                (d.cuMemAlloc_v2)(&mut p, size)
            };
            if let Err(s) = cu_ok(r) {
                return s;
            }
            h.mem = p;
            h.mem_size = size;
            h.owner = Owner::UserManaged;
            rocblas_status_success
        })
    }
}

pub unsafe fn rocblas_set_workspace(handle: rocblas_handle, addr: *mut c_void, size: usize) -> rocblas_status {
    // SAFETY: the caller's handle.
    unsafe {
        Handle::with(handle, |h| {
            or_return!(crate::handle::ok(h.free_memory()));
            if size != 0 && !addr.is_null() {
                h.owner = Owner::UserOwned;
                h.mem_size = size;
                h.mem = addr as u64;
            }
            rocblas_status_success
        })
    }
}

pub unsafe fn rocblas_is_managing_device_memory(handle: rocblas_handle) -> bool {
    // SAFETY: the caller's handle.
    unsafe { Handle::of(handle) }.is_ok_and(|h| h.owner == Owner::Rocblas)
}

pub unsafe fn rocblas_is_user_managing_device_memory(handle: rocblas_handle) -> bool {
    // SAFETY: the caller's handle.
    unsafe { Handle::of(handle) }.is_ok_and(|h| h.owner == Owner::UserManaged)
}

pub unsafe fn rocblas_is_device_memory_size_query(handle: rocblas_handle) -> bool {
    // SAFETY: the caller's handle.
    unsafe { Handle::of(handle) }.is_ok_and(|h| h.query)
}

pub fn rocblas_device_malloc_set_default_memory_size(size: usize) {
    DEFAULT_SIZE.with(|s| s.set(size));
}

/// The sizes of a variadic call (`csrc/variadic.c` collects them).
///
/// # Safety
/// `sizes` points at `count` sizes.
unsafe fn sizes<'a>(count: usize, sizes: *const usize) -> &'a [usize] {
    if count == 0 || sizes.is_null() {
        return &[];
    }
    // SAFETY: the caller's.
    unsafe { std::slice::from_raw_parts(sizes, count) }
}

/// `rocblas_set_optimal_device_memory_size_impl(handle, count, sizes...)`, its sizes collected.
///
/// # Safety
/// `handle` is null or a live handle; `sizes_` points at `count` sizes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zlocm_rocblas_set_optimal_device_memory_size(
    handle: rocblas_handle,
    count: usize,
    sizes_: *const usize,
) -> rocblas_status {
    // SAFETY: the caller's sizes.
    let sizes = unsafe { sizes(count, sizes_) };
    crate::entry::call(
        "rocblas_set_optimal_device_memory_size_impl",
        || vec![("handle", handle.into()), ("count", count.into())],
        // SAFETY: the caller's handle.
        || match unsafe { Handle::of(handle) } {
            Ok(h) => h.set_optimal(sizes),
            Err(s) => s,
        },
    )
}

/// `rocblas_device_malloc_alloc(handle, res, count, sizes...)`, its sizes collected: borrows `count` blocks from the
/// handle's memory (each null if its size is 0), as `*res`.
///
/// # Safety
/// `handle` is null or a live handle; `res` is null or writable; `sizes_` points at `count` sizes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zlocm_rocblas_device_malloc_alloc(
    handle: rocblas_handle,
    res: *mut *mut rocblas_device_malloc_base,
    count: usize,
    sizes_: *const usize,
) -> rocblas_status {
    // SAFETY: the caller's sizes.
    let sizes = unsafe { sizes(count, sizes_) };
    crate::entry::call(
        "rocblas_device_malloc_alloc",
        || vec![("handle", handle.into()), ("res", res.into()), ("count", count.into())],
        || {
            // SAFETY: the caller's handle and result pointer.
            let h = or_return!(unsafe { Handle::of(handle) });
            // SAFETY: as above.
            let Some(res) = (unsafe { res.as_mut() }) else { return rocblas_status_invalid_pointer };
            if count == 0 {
                return rocblas_status_invalid_size;
            }
            *res = std::ptr::null_mut();
            let m = h.malloc(sizes);
            if !m.success {
                return rocblas_status_memory_error;
            }
            *res = Box::into_raw(Box::new(m)).cast();
            rocblas_status_success
        },
    )
}

/// The borrow behind `ptr`.
///
/// # Safety
/// `ptr` is null or from `rocblas_device_malloc_alloc`, not freed.
unsafe fn borrow<'a>(ptr: *mut rocblas_device_malloc_base) -> Option<&'a Malloc> {
    // SAFETY: the caller's.
    unsafe { ptr.cast::<Malloc>().as_ref() }
}

pub unsafe fn rocblas_device_malloc_success(ptr: *mut rocblas_device_malloc_base) -> bool {
    // SAFETY: the caller's borrow.
    unsafe { borrow(ptr) }.is_some_and(|m| m.success)
}

pub unsafe fn rocblas_device_malloc_ptr(
    ptr: *mut rocblas_device_malloc_base,
    res: Option<&mut *mut c_void>,
) -> rocblas_status {
    // SAFETY: the caller's borrow.
    let (Some(m), Some(res)) = (unsafe { borrow(ptr) }, res) else { return rocblas_status_invalid_pointer };
    if m.pointers.len() != 1 {
        return rocblas_status_invalid_pointer;
    }
    *res = m.pointers[0] as *mut c_void;
    rocblas_status_success
}

pub unsafe fn rocblas_device_malloc_get(
    ptr: *mut rocblas_device_malloc_base,
    index: usize,
    res: Option<&mut *mut c_void>,
) -> rocblas_status {
    // SAFETY: the caller's borrow.
    let (Some(m), Some(res)) = (unsafe { borrow(ptr) }, res) else { return rocblas_status_invalid_pointer };
    let Some(&p) = m.pointers.get(index) else { return rocblas_status_invalid_pointer };
    *res = p as *mut c_void;
    rocblas_status_success
}

pub unsafe fn rocblas_device_malloc_free(ptr: *mut rocblas_device_malloc_base) -> rocblas_status {
    if !ptr.is_null() {
        // SAFETY: the box rocblas_device_malloc_alloc made.
        drop(unsafe { Box::from_raw(ptr.cast::<Malloc>()) });
    }
    rocblas_status_success
}
