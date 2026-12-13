//! rocBLAS's device memory API, as `handle.cpp` and `handle.hpp` of rocBLAS 7.2 define it: each handle has device
//! memory (rocBLAS-managed and grown on demand, of a size the caller set, or the caller's own workspace) that
//! operations borrow last in, first out (`rocblas_device_malloc_*`, which rocSOLVER uses, and zlocm's own
//! operations needing scratch space); in a size query the operations report the memory they would borrow instead of
//! running. Sizes are rounded up to 64 bytes.
//!
//! The memory is allocated when first borrowed (rocBLAS allocates it when the handle is made), and grown, both
//! stream-ordered on the handle's stream in its device's context. In a stream being captured nothing is allocated
//! or freed outside the graph (CUDA's synchronous allocator would invalidate the capture): a first borrow there
//! takes graph memory of the stream (allocated and freed by the graph, as with `ROCBLAS_STREAM_ORDER_ALLOC`), as
//! rocBLAS has its memory already; growth there fails with `rocblas_status_memory_error`, as rocBLAS's does (HIP
//! refuses its hipFree and hipMalloc in a capture).
#![allow(clippy::missing_safety_doc)]

use crate::handle::{Current, Handle, Owner, arch_memory_size, cu_ok, cuda_status, driver};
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

/// What [`Handle::reserve`] found.
#[derive(Debug, PartialEq, Eq)]
enum Reserve {
    /// The bytes can be borrowed from the handle's memory.
    Yes,
    /// They cannot.
    No,
    /// The handle's memory is not allocated yet and its stream is being captured.
    Captured,
}

/// `CUDA_ERROR_NOT_SUPPORTED`: a device without stream-ordered allocation.
const NOT_SUPPORTED: i32 = 801;

impl Handle {
    /// Whether `size` more bytes can be borrowed: allocating the handle's memory on first need, and growing
    /// rocBLAS-managed memory when nothing is borrowed (to the size plus the default, as rocBLAS's
    /// `device_allocator`), outside a capture of the handle's stream.
    fn reserve(&mut self, size: usize) -> Reserve {
        if size <= self.mem_size - self.mem_in_use {
            if self.mem != 0 || self.owner == Owner::UserOwned {
                return Reserve::Yes;
            }
            return match self.capturing() {
                Ok(false) if self.allocate(self.mem_size) => Reserve::Yes,
                Ok(true) => Reserve::Captured,
                _ => Reserve::No,
            };
        }
        if self.owner != Owner::Rocblas || self.mem_in_use != 0 || self.capturing() != Ok(false) {
            return Reserve::No;
        }
        let total = size + arch_memory_size();
        if !self.allocate(total) {
            return Reserve::No;
        }
        self.mem_size = total;
        Reserve::Yes
    }

    /// Replaces the handle's memory (none of it borrowed) by `size` new bytes, freed and allocated in the order of
    /// the handle's stream (synchronously allocated where the device has no stream-ordered allocator); the handle
    /// has none if that fails.
    fn allocate(&mut self, size: usize) -> bool {
        let Ok(d) = driver() else { return false };
        // SAFETY: memory the handle allocated, none of it borrowed; then new memory on the handle's stream.
        unsafe {
            if self.mem != 0 {
                let mem = self.mem;
                self.mem = 0;
                self.lend_cublas();
                if self.release(d, mem) != 0 {
                    self.mem = mem;
                    self.lend_cublas();
                    return false;
                }
                self.mem_size = 0;
            }
            let mut p = 0;
            let r = (d.cuMemAllocAsync)(&mut p, size, self.stream);
            let stream_ordered = r != NOT_SUPPORTED;
            let r = if stream_ordered { r } else { (d.cuMemAlloc_v2)(&mut p, size) };
            if r != 0 {
                return false;
            }
            self.mem = p;
            self.mem_async = stream_ordered;
        }
        self.lend_cublas();
        true
    }

    /// Allocates the handle's memory (rocBLAS-managed or of the environment's size) if it is not yet, outside a
    /// capture of the handle's stream; rocBLAS allocates it when the handle is made.
    pub fn ensure_memory(&mut self) {
        if self.mem == 0
            && self.mem_size != 0
            && self.owner != Owner::UserOwned
            && !self.stream_order
            && self.capturing() == Ok(false)
        {
            self.allocate(self.mem_size);
        }
        self.lend_cublas();
    }

    /// Gives cuBLAS the handle's device memory not borrowed (from 256 bytes on, cuBLAS's alignment) as its
    /// workspace, as rocBLAS gives Tensile `get_available_workspace()` (`tensile_host.cpp`), so cuBLAS allocates no
    /// workspace of its own; kept current as memory is borrowed and returned. While the handle has none to lend
    /// (unallocated, all borrowed, or allocated per borrow with `ROCBLAS_STREAM_ORDER_ALLOC`) cuBLAS has its default
    /// pool back (`cublasSetStream` restores it), some of its functions (dot's reduction) needing a workspace.
    pub fn lend_cublas(&self) {
        use crate::cublas::{Cu, cublas};
        let mut lend = None;
        if self.mem != 0 && !self.stream_order {
            let end = self.mem + self.mem_size as u64;
            let at = (self.mem + self.mem_in_use as u64).next_multiple_of(256);
            if at + 256 <= end {
                lend = Some((at, ((end - at) / 256 * 256) as usize));
            }
        }
        if self.lent.get() == lend {
            return;
        }
        let s = match lend {
            Some((p, n)) => {
                cublas!(cublasSetWorkspace_v2(self.cublas, p as *mut c_void, n) as fn(Cu, *mut c_void, usize))
            }
            None => cublas!(cublasSetStream_v2(self.cublas, self.stream) as fn(Cu, zlocm_cuda::CUstream)),
        };
        if s == rocblas_status_success {
            self.lent.set(lend);
        }
    }

    /// Borrows one block per size of `sizes` (each rounded up), laid out one after the other.
    pub fn malloc(&mut self, sizes: &[usize]) -> Malloc {
        self.borrow(sizes, false)
    }

    /// Scratch space of zlocm's own (not rocBLAS's): as [`Handle::malloc`], but stream-ordered memory (graph memory
    /// in a capture) where the handle's cannot serve it, or always when `stream_ordered` (the caller's work borrows
    /// the handle's memory itself).
    pub fn scratch(&mut self, sizes: &[usize], stream_ordered: bool) -> Malloc {
        if !stream_ordered {
            let m = self.borrow(sizes, false);
            if m.success {
                return m;
            }
        }
        self.borrow(sizes, true)
    }

    /// [`Handle::malloc`], or stream-ordered memory when `stream_ordered`.
    fn borrow(&mut self, sizes: &[usize], stream_ordered: bool) -> Malloc {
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
        let reserve = if stream_ordered || self.stream_order && self.owner == Owner::Rocblas {
            Reserve::Captured
        } else {
            self.reserve(total)
        };
        let base = match reserve {
            Reserve::Yes => {
                let p = self.mem + self.mem_in_use as u64;
                self.mem_in_use += total;
                self.lend_cublas();
                p
            }
            Reserve::No => {
                m.success = false;
                0
            }
            Reserve::Captured => {
                let mut p = 0;
                // SAFETY: stream-ordered memory (graph memory in a capture), freed on the same stream when the
                // borrow ends.
                m.success = driver().is_ok_and(|d| unsafe { (d.cuMemAllocAsync)(&mut p, total, self.stream) } == 0);
                m.own = p;
                p
            }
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

    /// Releases an allocation of the handle with the allocator that created it.
    pub(crate) fn release(&self, d: &zlocm_cuda::Driver, mem: u64) -> zlocm_cuda::CUresult {
        // SAFETY: memory the handle allocated, freed on the stream when it is stream-ordered.
        unsafe { if self.mem_async { (d.cuMemFreeAsync)(mem, self.stream) } else { (d.cuMemFree_v2)(mem) } }
    }

    /// Frees memory the handle owns and makes it rocBLAS-managed with none (`free_existing_device_memory`).
    fn free_memory(&mut self) -> rocblas_status {
        if self.mem_in_use != 0 {
            return rocblas_status_internal_error;
        }
        let (mem, size) = (self.mem, self.mem_size);
        self.mem = 0;
        self.lend_cublas();
        (self.mem, self.mem_size) = (mem, size);
        if self.mem != 0 && self.owner != Owner::UserOwned {
            let Ok(d) = driver() else { return rocblas_status_internal_error };
            let r = self.release(d, self.mem);
            if r != 0 {
                return cuda_status(r);
            }
        }
        self.mem_size = 0;
        self.mem = 0;
        self.mem_async = false;
        self.owner = Owner::Rocblas;
        rocblas_status_success
    }
}

impl Malloc {
    /// Whether the memory is the handle's own, not stream-ordered memory taken for the borrow.
    pub fn of_handle(&self) -> bool {
        self.own == 0
    }
}

impl Drop for Malloc {
    fn drop(&mut self) {
        if !self.success || self.size == 0 {
            return;
        }
        // SAFETY: the handle outlives what is borrowed from it (rocBLAS's rule).
        let h = unsafe { &mut *self.handle };
        // Freed in the handle's context.
        let _ = zlocm_kernels::device::bind(h.ctx);
        if self.own != 0 {
            if let Ok(d) = driver() {
                // SAFETY: the handle's live context; the stream-ordered allocation of this borrow.
                unsafe {
                    let _current = Current::push(d, h.ctx);
                    (d.cuMemFreeAsync)(self.own, self.stream)
                };
            }
        } else {
            h.mem_in_use -= self.size;
            if h.mem_in_use != self.prev_in_use {
                eprintln!("rocBLAS internal error: device_malloc() RAII object not destroyed in LIFO order.");
                std::process::abort();
            }
            h.lend_cublas();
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
            h.mem_async = h.stream_order;
            h.mem_size = size;
            h.owner = Owner::UserManaged;
            h.lend_cublas();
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
                h.lend_cublas();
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
            // SAFETY: the caller's handle and result pointer; the memory is allocated in the handle's context.
            unsafe {
                Handle::with(handle, |h| {
                    let Some(res) = res.as_mut() else { return rocblas_status_invalid_pointer };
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
                })
            }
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
