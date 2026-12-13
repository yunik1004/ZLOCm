//! Same-host VMM fabric handles carry a capability for a CUDA POSIX allocation descriptor.

use std::fs::File;
use std::io::{self, Read};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixListener, UnixStream};
use std::time::Duration;

pub(crate) struct Export {
    pub token: [u8; 16],
    _lifetime: UnixStream,
}

fn address(token: [u8; 16]) -> io::Result<SocketAddr> {
    let mut name = b"zlocm-hsa-vmm-".to_vec();
    name.extend(token);
    SocketAddr::from_abstract_name(name)
}

impl Export {
    pub(crate) fn new(fd: OwnedFd) -> io::Result<Self> {
        let mut token = [0; 16];
        File::open("/dev/urandom")?.read_exact(&mut token)?;
        let listener = UnixListener::bind_addr(&address(token)?)?;
        listener.set_nonblocking(true)?;
        let (lifetime, stop) = UnixStream::pair()?;
        std::thread::Builder::new().name("zlocm-hsa-fabric".into()).spawn(move || {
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
                    Err(_) => return,
                }
            }
        })?;
        Ok(Self { token, _lifetime: lifetime })
    }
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
