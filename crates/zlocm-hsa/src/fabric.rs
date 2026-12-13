//! HSA tokens name either a same-host POSIX descriptor or a native CUDA IMEX fabric handle.

use std::ffi::{CStr, CString};
use std::fs::File;
use std::fs::OpenOptions;
use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::linux::net::SocketAddrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::os::unix::net::{SocketAddr, UnixListener, UnixStream};
use std::sync::OnceLock;
use std::thread::JoinHandle;
use std::time::Duration;

// ROCm 7.14 and CUDA use value 8 and 64 bytes for HIP/CUDA native fabric handles.
pub(crate) const FABRIC_HANDLE_TYPE: zlocm_hip_sys::hipMemAllocationHandleType = 8;
pub(crate) type NativeHandle = [u8; 64];

pub(crate) struct Export {
    pub token: [u8; 16],
    _lifetime: Lease,
}

enum Lease {
    Local { _local: LocalLease },
    Fabric { _ticket: Ticket },
}

struct LocalLease {
    lifetime: UnixStream,
    worker: Option<JoinHandle<()>>,
    owner: u32,
}

impl Drop for LocalLease {
    fn drop(&mut self) {
        let Some(worker) = self.worker.take() else { return };
        // A child can inherit the descriptors, but only the exporter owns the worker.
        if self.owner != std::process::id() {
            std::mem::forget(worker);
            return;
        }
        // Shutting down the socket signals EOF even when a duplicate descriptor remains open.
        let _ = self.lifetime.shutdown(Shutdown::Write);
        let _ = worker.join();
    }
}

fn token() -> io::Result<[u8; 16]> {
    let mut token = [0; 16];
    File::open("/dev/urandom")?.read_exact(&mut token)?;
    Ok(token)
}

fn address(token: [u8; 16]) -> io::Result<SocketAddr> {
    let mut name = b"zlocm-hsa-vmm-".to_vec();
    name.extend(token);
    SocketAddr::from_abstract_name(name)
}

impl Export {
    pub(crate) fn new(fd: OwnedFd) -> io::Result<Self> {
        let token = token()?;
        let listener = UnixListener::bind_addr(&address(token)?)?;
        listener.set_nonblocking(true)?;
        let (lifetime, stop) = UnixStream::pair()?;
        let worker = std::thread::Builder::new().name("zlocm-hsa-fabric".into()).spawn(move || {
            let mut fds = [
                libc::pollfd { fd: listener.as_raw_fd(), events: libc::POLLIN, revents: 0 },
                libc::pollfd { fd: stop.as_raw_fd(), events: libc::POLLIN, revents: 0 },
            ];
            loop {
                // SAFETY: both owned descriptors and the two poll entries stay alive.
                if unsafe { libc::poll(fds.as_mut_ptr(), 2, -1) } < 0 {
                    if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                        continue;
                    }
                    break;
                }
                if fds[1].revents != 0 {
                    break;
                }
                match listener.accept() {
                    Ok((socket, _)) => {
                        if same_user(&socket) {
                            let _ = message(&socket, Some(&fd));
                        }
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                    Err(_) => break,
                }
            }
            // SAFETY: the listener is open. Retire the endpoint even if a forked child still owns a descriptor.
            unsafe { libc::shutdown(listener.as_raw_fd(), libc::SHUT_RDWR) };
        })?;
        let local = LocalLease { lifetime, worker: Some(worker), owner: std::process::id() };
        Ok(Self { token, _lifetime: Lease::Local { _local: local } })
    }

    pub(crate) fn native(directory: &'static File, handle: &NativeHandle) -> io::Result<Self> {
        let token = token()?;
        let name = filename(token, "");
        let temp = filename(token, ".tmp");
        let mut file = open_at(directory, &temp, libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL)?;
        let temporary = Ticket { directory, name: temp };
        file.write_all(handle)?;
        drop(file);
        // Publish only a complete handle and never overwrite an existing ticket.
        // SAFETY: both names are NUL-terminated; the directory stays open.
        let result = unsafe {
            libc::linkat(directory.as_raw_fd(), temporary.name.as_ptr(), directory.as_raw_fd(), name.as_ptr(), 0)
        };
        if result != 0 {
            return Err(io::Error::last_os_error());
        }
        let ticket = Ticket { directory, name };
        Ok(Self { token, _lifetime: Lease::Fabric { _ticket: ticket } })
    }
}

pub(crate) fn native_directory() -> Result<Option<&'static File>, ()> {
    static DIRECTORY: OnceLock<Option<io::Result<File>>> = OnceLock::new();
    let configured = DIRECTORY.get_or_init(|| {
        let path = std::env::var_os("ZLOCM_HSA_FABRIC_DIR").filter(|p| !p.is_empty())?;
        Some((|| {
            let directory =
                OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW).open(path)?;
            let metadata = directory.metadata()?;
            // SAFETY: geteuid takes no arguments.
            if metadata.uid() != unsafe { libc::geteuid() } || metadata.mode() & 0o777 != 0o700 {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            Ok(directory)
        })())
    });
    configured.as_ref().map(|result| result.as_ref().map_err(|_| ())).transpose()
}

struct Ticket {
    directory: &'static File,
    name: CString,
}

impl Drop for Ticket {
    fn drop(&mut self) {
        // SAFETY: name is NUL-terminated and the directory stays open.
        unsafe { libc::unlinkat(self.directory.as_raw_fd(), self.name.as_ptr(), 0) };
    }
}

fn filename(token: [u8; 16], suffix: &str) -> CString {
    CString::new(format!("{:032x}{suffix}", u128::from_be_bytes(token))).unwrap()
}

fn open_at(directory: &File, name: &CStr, flags: libc::c_int) -> io::Result<File> {
    // SAFETY: name is NUL-terminated and this call either returns a new owned file descriptor or fails.
    let fd = unsafe {
        libc::openat(
            directory.as_raw_fd(),
            name.as_ptr(),
            flags | libc::O_CLOEXEC | libc::O_NOFOLLOW | libc::O_NONBLOCK,
            0o600,
        )
    };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: openat returned a new owned descriptor.
    Ok(unsafe { File::from_raw_fd(fd) })
}

pub(crate) fn import_native(directory: &File, token: [u8; 16]) -> io::Result<NativeHandle> {
    let mut file = open_at(directory, &filename(token, ""), libc::O_RDONLY)?;
    let metadata = file.metadata()?;
    // SAFETY: geteuid takes no arguments.
    if !metadata.is_file() || metadata.uid() != unsafe { libc::geteuid() } || metadata.mode() & 0o077 != 0 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let mut bytes = [0; 64];
    if metadata.len() != bytes.len() as u64 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    file.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn same_user(socket: &UnixStream) -> bool {
    let mut credential = libc::ucred { pid: 0, uid: 0, gid: 0 };
    let mut size = size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: the option points to a writable credential and length.
    unsafe {
        libc::getsockopt(
            socket.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&raw mut credential).cast(),
            &mut size,
        ) == 0
            && size as usize == size_of::<libc::ucred>()
            && credential.uid == libc::geteuid()
    }
}

pub(crate) fn import(token: [u8; 16]) -> io::Result<OwnedFd> {
    let socket = UnixStream::connect_addr(&address(token)?)?;
    socket.set_read_timeout(Some(Duration::from_secs(2)))?;
    if !same_user(&socket) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    message(&socket, None)?.ok_or_else(|| io::ErrorKind::InvalidData.into())
}

fn message(socket: &UnixStream, send: Option<&OwnedFd>) -> io::Result<Option<OwnedFd>> {
    let mut byte = 0u8;
    let mut buffer = libc::iovec { iov_base: (&raw mut byte).cast(), iov_len: 1 };
    // A word array supplies the cmsghdr alignment and room for a single descriptor.
    let mut control = [0usize; 4];
    // SAFETY: a zeroed msghdr has no optional fields set.
    let mut msg: libc::msghdr = unsafe { std::mem::zeroed() };
    msg.msg_iov = &mut buffer;
    msg.msg_iovlen = 1;
    msg.msg_control = control.as_mut_ptr().cast();
    // SAFETY: all message buffers are stack-owned; CMSG_SPACE covers one c_int payload.
    unsafe {
        let payload = size_of::<libc::c_int>() as libc::c_uint;
        msg.msg_controllen = libc::CMSG_SPACE(payload) as usize;
        if let Some(fd) = send {
            let header = libc::CMSG_FIRSTHDR(&msg);
            (*header).cmsg_level = libc::SOL_SOCKET;
            (*header).cmsg_type = libc::SCM_RIGHTS;
            (*header).cmsg_len = libc::CMSG_LEN(payload) as usize;
            libc::CMSG_DATA(header).cast::<libc::c_int>().write(fd.as_raw_fd());
            if libc::sendmsg(socket.as_raw_fd(), &msg, libc::MSG_NOSIGNAL | libc::MSG_DONTWAIT) != 1 {
                return Err(io::Error::last_os_error());
            }
            return Ok(None);
        }
        let count = libc::recvmsg(socket.as_raw_fd(), &mut msg, libc::MSG_CMSG_CLOEXEC);
        if count < 0 {
            return Err(io::Error::last_os_error());
        }
        let header = libc::CMSG_FIRSTHDR(&msg);
        if count != 1
            || header.is_null()
            || (*header).cmsg_level != libc::SOL_SOCKET
            || (*header).cmsg_type != libc::SCM_RIGHTS
            || (*header).cmsg_len < libc::CMSG_LEN(payload) as usize
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let len = ((*header).cmsg_len - libc::CMSG_LEN(0) as usize) / size_of::<libc::c_int>();
        let received = libc::CMSG_DATA(header).cast::<libc::c_int>();
        let fd = OwnedFd::from_raw_fd(received.read());
        for index in 1..len {
            drop(OwnedFd::from_raw_fd(received.add(index).read()));
        }
        if len != 1 || msg.msg_flags & libc::MSG_CTRUNC != 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Some(fd))
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-hsa/fabric.rs"]
mod tests;
