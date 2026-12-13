//! AMD Infinity Storage file transfers through the HIP storage backend.

use crate::hip;
use crate::memory::{allocation_remaining, copy};
use crate::runtime::is_open;
use std::ffi::{c_int, c_void};
use std::fs::File;
use std::io::{self, ErrorKind};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::fs::FileExt;
use std::ptr::null_mut;
use zlocm_hip_sys::{hipError_t, hipErrorInvalidDevicePointer, hipSuccess};
use zlocm_hsa_sys::*;

/// HIP's private storage callbacks accept the same Linux file handle layout as AIS.
pub(crate) type FileTransfer =
    unsafe extern "C" fn(hsa_amd_ais_file_handle_t, *mut c_void, u64, i64, *mut u64, *mut c_int) -> hipError_t;

fn remaining(h: &hip::Hip, device: *mut c_void) -> Option<usize> {
    if let Some(size) = allocation_remaining(device as usize) {
        return Some(size);
    }
    let mut base = null_mut();
    let mut size = 0;
    // SAFETY: HIP validates the address and both outputs are writable.
    hip::check(unsafe { (h.hipMemGetAddressRange)(&mut base, &mut size, device.cast()) }).ok()?;
    size.checked_sub((device as usize).checked_sub(base as usize)?)
}

/// A bounded, page-aligned buffer also usable with O_DIRECT.
#[repr(align(4096))]
struct Staging([u8; 64 * 1024]);

fn write_at(file: &File, buffer: &[u8], offset: u64, append: bool) -> io::Result<usize> {
    if !append {
        return file.write_at(buffer, offset);
    }
    // Linux pwrite honors O_APPEND. Override it for this write without changing the caller's file flags.
    let iov = libc::iovec { iov_base: buffer.as_ptr().cast_mut().cast(), iov_len: buffer.len() };
    // SAFETY: pwritev2 reads one live vector and its buffer. The transfer checked the signed file offset.
    let count = unsafe { libc::pwritev2(file.as_raw_fd(), &iov, 1, offset as libc::off_t, libc::RWF_NOAPPEND) };
    if count < 0 { Err(io::Error::last_os_error()) } else { Ok(count as usize) }
}

fn staged(file: &File, device: *mut c_void, size: usize, offset: u64, write: bool, append: bool) -> (usize, c_int) {
    let mut buf = Staging([0; 64 * 1024]);
    let mut transferred = 0;
    while transferred < size {
        let count = (size - transferred).min(buf.0.len());
        let address = device.cast::<u8>().wrapping_add(transferred).cast();
        if write && copy(buf.0.as_mut_ptr().cast(), address, count) != HSA_STATUS_SUCCESS {
            return (transferred, -libc::EFAULT);
        }
        let offset = offset + transferred as u64;
        let result = if write {
            write_at(file, &buf.0[..count], offset, append)
        } else {
            file.read_at(&mut buf.0[..count], offset)
        };
        match result {
            Ok(0) => return (transferred, if write { -libc::EIO } else { 0 }),
            Ok(n) => {
                if !write && copy(address, buf.0.as_ptr().cast(), n) != HSA_STATUS_SUCCESS {
                    return (transferred, -libc::EFAULT);
                }
                transferred += n;
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) => return (transferred, -e.raw_os_error().unwrap_or(libc::EIO)),
        }
    }
    (transferred, 0)
}

unsafe fn transfer(
    handle: hsa_amd_ais_file_handle_t,
    device: *mut c_void,
    size: u64,
    offset: i64,
    size_copied: *mut u64,
    status: *mut c_int,
    write: bool,
) -> hsa_status_t {
    is_open!();
    let Ok(size) = usize::try_from(size) else { return HSA_STATUS_ERROR_INVALID_ARGUMENT };
    // SAFETY: Linux's AIS handle contains a file descriptor.
    let fd = unsafe { handle.__bindgen_anon_1.fd };
    if fd < 0 || device.is_null() || size == 0 || offset < 0 || size as u64 > (i64::MAX - offset) as u64 {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    let Ok(h) = hip::hip() else { return HSA_STATUS_ERROR };
    if remaining(h, device).is_none_or(|remaining| size > remaining) {
        return HSA_STATUS_ERROR_INVALID_ALLOCATION;
    }

    // SAFETY: fcntl validates the caller's integer descriptor and returns an independent one.
    let duplicate = unsafe { libc::fcntl(fd, libc::F_DUPFD_CLOEXEC, 0) };
    if duplicate < 0 {
        return HSA_STATUS_ERROR_INVALID_ARGUMENT;
    }
    // SAFETY: the successful fcntl returned an owned descriptor.
    let file = unsafe { File::from_raw_fd(duplicate) };
    let flags = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETFL) };
    if flags < 0 {
        return HSA_STATUS_ERROR;
    }
    let append = write && flags & libc::O_APPEND != 0;
    let mut transferred = 0;
    let mut io_status = -libc::ENODEV;
    if flags & libc::O_DIRECT != 0
        && !append
        && let Some(operation) = h.file_transfer(write)
    {
        let mut handle = hsa_amd_ais_file_handle_t::default();
        handle.__bindgen_anon_1.fd = file.as_raw_fd();
        // SAFETY: both outputs and the file descriptor live for the call. The requested device range is valid.
        let result = unsafe { operation(handle, device, size as u64, offset, &mut transferred, &mut io_status) };
        if result != hipSuccess {
            io_status = if result == hipErrorInvalidDevicePointer { -libc::ENODEV } else { -libc::EIO };
        }
    }

    if transferred == 0
        && io_status == -libc::ENODEV
        && std::env::var_os("HIPFILE_ALLOW_COMPAT_MODE").is_none_or(|value| value != "0" && value != "false")
    {
        let (copied, result) = staged(&file, device, size, offset as u64, write, append);
        transferred = copied as u64;
        io_status = result;
    }
    // SAFETY: the optional output pointers are writable by the caller's contract.
    unsafe {
        if !size_copied.is_null() {
            size_copied.write(transferred);
        }
        if !status.is_null() {
            status.write(io_status);
        }
    }
    if io_status == 0 { HSA_STATUS_SUCCESS } else { HSA_STATUS_ERROR }
}

pub unsafe fn hsa_amd_ais_file_write(
    handle: hsa_amd_ais_file_handle_t,
    device_ptr: *mut c_void,
    size: u64,
    file_offset: i64,
    size_copied: *mut u64,
    status: *mut i32,
) -> hsa_status_t {
    // SAFETY: the caller supplies the optional output pointers and retains the source for the call.
    unsafe { transfer(handle, device_ptr, size, file_offset, size_copied, status, true) }
}

pub unsafe fn hsa_amd_ais_file_read(
    handle: hsa_amd_ais_file_handle_t,
    device_ptr: *mut c_void,
    size: u64,
    file_offset: i64,
    size_copied: *mut u64,
    status: *mut i32,
) -> hsa_status_t {
    // SAFETY: the caller supplies the optional output pointers and retains the destination for the call.
    unsafe { transfer(handle, device_ptr, size, file_offset, size_copied, status, false) }
}
