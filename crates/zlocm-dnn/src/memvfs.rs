//! `miopen_sqlite3_memvfs_init`: MIOpen's SQLite extension registering "memvfs", a VFS whose one database file is a
//! caller-owned memory buffer named by URI parameters (`file:/x?vfs=memvfs&ptr=ADDRESS&sz=BYTES&max=CAPACITY&
//! freeonclose=0|1`). A port of MIOpen's `src/sqlite/memvfs.cpp` (itself SQLite's `ext/misc/memvfs.c`): the extension
//! takes SQLite's functions from the `sqlite3_api_routines` table SQLite passes in, so zlocm-dnn links no SQLite.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicPtr, Ordering};

const SQLITE_OK: c_int = 0;
const SQLITE_IOERR: c_int = 10;
const SQLITE_NOTFOUND: c_int = 12;
const SQLITE_FULL: c_int = 13;
const SQLITE_CANTOPEN: c_int = 14;
const SQLITE_IOERR_DELETE: c_int = SQLITE_IOERR | (10 << 8);
const SQLITE_IOERR_SHMLOCK: c_int = SQLITE_IOERR | (20 << 8);
const SQLITE_IOERR_SHMMAP: c_int = SQLITE_IOERR | (21 << 8);
const SQLITE_OK_LOAD_PERMANENTLY: c_int = SQLITE_OK | (1 << 8);
const SQLITE_OPEN_MAIN_DB: c_int = 0x100;
const SQLITE_FCNTL_VFSNAME: c_int = 12;
/// ATOMIC | SAFE_APPEND | SEQUENTIAL | POWERSAFE_OVERWRITE.
const IOCAP: c_int = 0x1 | 0x200 | 0x400 | 0x1000;

/// Slots (pointer-sized, from 0) of the functions used in SQLite's `sqlite3_api_routines`, a table SQLite only
/// appends to.
mod slot {
    pub const FREE: usize = 58;
    pub const MPRINTF: usize = 69;
    pub const VFS_FIND: usize = 141;
    pub const VFS_REGISTER: usize = 142;
    pub const URI_BOOLEAN: usize = 187;
    pub const URI_INT64: usize = 188;
}

/// The `sqlite3_api_routines` table of the last initialization.
static API: AtomicPtr<*const c_void> = AtomicPtr::new(null_mut());

/// The function in `slot` of the API table, as `F` (a function pointer type).
unsafe fn api<F: Copy>(slot: usize) -> F {
    unsafe { std::mem::transmute_copy(&*API.load(Ordering::Acquire).add(slot)) }
}

type Vfs = Sqlite3Vfs;

/// SQLite's `sqlite3_vfs` (version 2).
#[repr(C)]
pub struct Sqlite3Vfs {
    version: c_int,
    os_file: c_int,
    max_pathname: c_int,
    next: *mut Vfs,
    name: *const c_char,
    app_data: *mut c_void,
    open: unsafe extern "C" fn(*mut Vfs, *const c_char, *mut MemFile, c_int, *mut c_int) -> c_int,
    delete: unsafe extern "C" fn(*mut Vfs, *const c_char, c_int) -> c_int,
    access: unsafe extern "C" fn(*mut Vfs, *const c_char, c_int, *mut c_int) -> c_int,
    full_pathname: unsafe extern "C" fn(*mut Vfs, *const c_char, c_int, *mut c_char) -> c_int,
    dl_open: unsafe extern "C" fn(*mut Vfs, *const c_char) -> *mut c_void,
    dl_error: unsafe extern "C" fn(*mut Vfs, c_int, *mut c_char),
    dl_sym: unsafe extern "C" fn(*mut Vfs, *mut c_void, *const c_char) -> *mut c_void,
    dl_close: unsafe extern "C" fn(*mut Vfs, *mut c_void),
    randomness: unsafe extern "C" fn(*mut Vfs, c_int, *mut c_char) -> c_int,
    sleep: unsafe extern "C" fn(*mut Vfs, c_int) -> c_int,
    current_time: unsafe extern "C" fn(*mut Vfs, *mut f64) -> c_int,
    get_last_error: unsafe extern "C" fn(*mut Vfs, c_int, *mut c_char) -> c_int,
    current_time_int64: unsafe extern "C" fn(*mut Vfs, *mut i64) -> c_int,
}

/// SQLite's `sqlite3_io_methods` (version 3).
#[repr(C)]
struct IoMethods {
    version: c_int,
    close: unsafe extern "C" fn(*mut MemFile) -> c_int,
    read: unsafe extern "C" fn(*mut MemFile, *mut c_void, c_int, i64) -> c_int,
    write: unsafe extern "C" fn(*mut MemFile, *const c_void, c_int, i64) -> c_int,
    truncate: unsafe extern "C" fn(*mut MemFile, i64) -> c_int,
    sync: unsafe extern "C" fn(*mut MemFile, c_int) -> c_int,
    file_size: unsafe extern "C" fn(*mut MemFile, *mut i64) -> c_int,
    lock: unsafe extern "C" fn(*mut MemFile, c_int) -> c_int,
    unlock: unsafe extern "C" fn(*mut MemFile, c_int) -> c_int,
    check_reserved_lock: unsafe extern "C" fn(*mut MemFile, *mut c_int) -> c_int,
    file_control: unsafe extern "C" fn(*mut MemFile, c_int, *mut c_void) -> c_int,
    sector_size: unsafe extern "C" fn(*mut MemFile) -> c_int,
    device_characteristics: unsafe extern "C" fn(*mut MemFile) -> c_int,
    shm_map: unsafe extern "C" fn(*mut MemFile, c_int, c_int, c_int, *mut *mut c_void) -> c_int,
    shm_lock: unsafe extern "C" fn(*mut MemFile, c_int, c_int, c_int) -> c_int,
    shm_barrier: unsafe extern "C" fn(*mut MemFile),
    shm_unmap: unsafe extern "C" fn(*mut MemFile, c_int) -> c_int,
    fetch: unsafe extern "C" fn(*mut MemFile, i64, c_int, *mut *mut c_void) -> c_int,
    unfetch: unsafe extern "C" fn(*mut MemFile, i64, *mut c_void) -> c_int,
}

/// An open file: SQLite's `sqlite3_file` (its methods) followed by the buffer.
#[repr(C)]
pub struct MemFile {
    methods: *const IoMethods,
    size: i64,
    capacity: i64,
    data: *mut u8,
    free_on_close: c_int,
}

unsafe extern "C" fn close(f: *mut MemFile) -> c_int {
    let f = unsafe { &mut *f };
    if f.free_on_close != 0 {
        unsafe { api::<unsafe extern "C" fn(*mut c_void)>(slot::FREE)(f.data.cast()) };
    }
    SQLITE_OK
}

unsafe extern "C" fn read(f: *mut MemFile, buf: *mut c_void, n: c_int, at: i64) -> c_int {
    let f = unsafe { &*f };
    unsafe { std::ptr::copy_nonoverlapping(f.data.add(at as usize), buf.cast(), n as usize) };
    SQLITE_OK
}

unsafe extern "C" fn write(f: *mut MemFile, buf: *const c_void, n: c_int, at: i64) -> c_int {
    let f = unsafe { &mut *f };
    let end = at + n as i64;
    if end > f.size {
        if end > f.capacity {
            return SQLITE_FULL;
        }
        if at > f.size {
            unsafe { std::ptr::write_bytes(f.data.add(f.size as usize), 0, (at - f.size) as usize) };
        }
        f.size = end;
    }
    unsafe { std::ptr::copy_nonoverlapping(buf.cast(), f.data.add(at as usize), n as usize) };
    SQLITE_OK
}

unsafe extern "C" fn truncate(f: *mut MemFile, size: i64) -> c_int {
    let f = unsafe { &mut *f };
    if size > f.size {
        if size > f.capacity {
            return SQLITE_FULL;
        }
        unsafe { std::ptr::write_bytes(f.data.add(f.size as usize), 0, (size - f.size) as usize) };
    }
    f.size = size;
    SQLITE_OK
}

unsafe extern "C" fn ok_int(_: *mut MemFile, _: c_int) -> c_int {
    SQLITE_OK
}

unsafe extern "C" fn file_size(f: *mut MemFile, out: *mut i64) -> c_int {
    unsafe { *out = (*f).size };
    SQLITE_OK
}

unsafe extern "C" fn check_reserved_lock(_: *mut MemFile, out: *mut c_int) -> c_int {
    unsafe { *out = 0 };
    SQLITE_OK
}

unsafe extern "C" fn file_control(f: *mut MemFile, op: c_int, arg: *mut c_void) -> c_int {
    if op != SQLITE_FCNTL_VFSNAME {
        return SQLITE_NOTFOUND;
    }
    let f = unsafe { &*f };
    let mprintf = unsafe { api::<unsafe extern "C" fn(*const c_char, ...) -> *mut c_char>(slot::MPRINTF) };
    unsafe { *arg.cast::<*mut c_char>() = mprintf(c"mem(%p,%lld)".as_ptr(), f.data, f.size) };
    SQLITE_OK
}

unsafe extern "C" fn sector_size(_: *mut MemFile) -> c_int {
    1024
}

unsafe extern "C" fn device_characteristics(_: *mut MemFile) -> c_int {
    IOCAP
}

unsafe extern "C" fn shm_map(_: *mut MemFile, _: c_int, _: c_int, _: c_int, _: *mut *mut c_void) -> c_int {
    SQLITE_IOERR_SHMMAP
}

unsafe extern "C" fn shm_lock(_: *mut MemFile, _: c_int, _: c_int, _: c_int) -> c_int {
    SQLITE_IOERR_SHMLOCK
}

unsafe extern "C" fn shm_barrier(_: *mut MemFile) {}

unsafe extern "C" fn fetch(f: *mut MemFile, at: i64, _: c_int, out: *mut *mut c_void) -> c_int {
    unsafe { *out = (*f).data.add(at as usize).cast() };
    SQLITE_OK
}

unsafe extern "C" fn unfetch(_: *mut MemFile, _: i64, _: *mut c_void) -> c_int {
    SQLITE_OK
}

static IO: IoMethods = IoMethods {
    version: 3,
    close,
    read,
    write,
    truncate,
    sync: ok_int,
    file_size,
    lock: ok_int,
    unlock: ok_int,
    check_reserved_lock,
    file_control,
    sector_size,
    device_characteristics,
    shm_map,
    shm_lock,
    shm_barrier,
    shm_unmap: ok_int,
    fetch,
    unfetch,
};

/// Opens the main database only, on the buffer the URI names; refuses a null buffer, a negative size or a capacity
/// below the size.
unsafe extern "C" fn open(_: *mut Vfs, name: *const c_char, f: *mut MemFile, flags: c_int, _: *mut c_int) -> c_int {
    unsafe {
        std::ptr::write_bytes(f, 0, 1);
        if flags & SQLITE_OPEN_MAIN_DB == 0 {
            return SQLITE_CANTOPEN;
        }
        let int64 = api::<unsafe extern "C" fn(*const c_char, *const c_char, i64) -> i64>(slot::URI_INT64);
        let boolean = api::<unsafe extern "C" fn(*const c_char, *const c_char, c_int) -> c_int>(slot::URI_BOOLEAN);
        let f = &mut *f;
        f.data = int64(name, c"ptr".as_ptr(), 0) as usize as *mut u8;
        if f.data.is_null() {
            return SQLITE_CANTOPEN;
        }
        f.size = int64(name, c"sz".as_ptr(), 0);
        if f.size < 0 {
            return SQLITE_CANTOPEN;
        }
        f.capacity = int64(name, c"max".as_ptr(), f.size);
        if f.capacity < f.size {
            return SQLITE_CANTOPEN;
        }
        f.free_on_close = boolean(name, c"freeonclose".as_ptr(), 0);
        f.methods = &IO;
    }
    SQLITE_OK
}

unsafe extern "C" fn delete(_: *mut Vfs, _: *const c_char, _: c_int) -> c_int {
    SQLITE_IOERR_DELETE
}

unsafe extern "C" fn access(_: *mut Vfs, _: *const c_char, _: c_int, out: *mut c_int) -> c_int {
    unsafe { *out = 0 };
    SQLITE_OK
}

/// Copies the path as it is, cut to `n - 1` bytes (as `sqlite3_snprintf(n, out, "%s", path)`).
unsafe extern "C" fn full_pathname(_: *mut Vfs, path: *const c_char, n: c_int, out: *mut c_char) -> c_int {
    if n > 0 {
        let p = unsafe { CStr::from_ptr(path) }.to_bytes();
        let len = p.len().min(n as usize - 1);
        unsafe {
            std::ptr::copy_nonoverlapping(p.as_ptr().cast(), out, len);
            *out.add(len) = 0;
        }
    }
    SQLITE_OK
}

/// The default VFS at registration, to which the rest goes.
unsafe fn orig(v: *mut Vfs) -> &'static mut Vfs {
    unsafe { &mut *(*v).app_data.cast::<Vfs>() }
}

unsafe extern "C" fn dl_open(v: *mut Vfs, p: *const c_char) -> *mut c_void {
    unsafe { (orig(v).dl_open)(orig(v), p) }
}
unsafe extern "C" fn dl_error(v: *mut Vfs, n: c_int, m: *mut c_char) {
    unsafe { (orig(v).dl_error)(orig(v), n, m) }
}
unsafe extern "C" fn dl_sym(v: *mut Vfs, h: *mut c_void, s: *const c_char) -> *mut c_void {
    unsafe { (orig(v).dl_sym)(orig(v), h, s) }
}
unsafe extern "C" fn dl_close(v: *mut Vfs, h: *mut c_void) {
    unsafe { (orig(v).dl_close)(orig(v), h) }
}
unsafe extern "C" fn randomness(v: *mut Vfs, n: c_int, o: *mut c_char) -> c_int {
    unsafe { (orig(v).randomness)(orig(v), n, o) }
}
unsafe extern "C" fn sleep(v: *mut Vfs, us: c_int) -> c_int {
    unsafe { (orig(v).sleep)(orig(v), us) }
}
unsafe extern "C" fn current_time(v: *mut Vfs, t: *mut f64) -> c_int {
    unsafe { (orig(v).current_time)(orig(v), t) }
}
unsafe extern "C" fn get_last_error(v: *mut Vfs, n: c_int, m: *mut c_char) -> c_int {
    unsafe { (orig(v).get_last_error)(orig(v), n, m) }
}
unsafe extern "C" fn current_time_int64(v: *mut Vfs, t: *mut i64) -> c_int {
    unsafe { (orig(v).current_time_int64)(orig(v), t) }
}

/// The VFS, registered once per initialization (SQLite keeps a pointer to it).
struct VfsCell(std::cell::UnsafeCell<Vfs>);
// SAFETY: written only in `miopen_sqlite3_memvfs_init`, before SQLite (re)registers it; SQLite serializes VFS use.
unsafe impl Sync for VfsCell {}

static VFS: VfsCell = VfsCell(std::cell::UnsafeCell::new(Vfs {
    version: 2,
    os_file: size_of::<MemFile>() as c_int,
    max_pathname: 1024,
    next: null_mut(),
    name: c"memvfs".as_ptr(),
    app_data: null_mut(),
    open,
    delete,
    access,
    full_pathname,
    dl_open,
    dl_error,
    dl_sym,
    dl_close,
    randomness,
    sleep,
    current_time,
    get_last_error,
    current_time_int64,
}));

/// Registers "memvfs" as the default VFS, delegating dynamic loading, randomness, sleep and time to the previous
/// default; returns `SQLITE_OK_LOAD_PERMANENTLY`, or the registration's error.
///
/// # Safety
/// `api` is SQLite's routine table (as SQLite passes to an extension's entry point).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn miopen_sqlite3_memvfs_init(
    _db: *mut c_void,
    _err: *mut *mut c_char,
    api: *const *const c_void,
) -> c_int {
    API.store(api.cast_mut(), Ordering::Release);
    // SAFETY: SQLITE_EXTENSION_INIT2, as MIOpen's build of the extension sets it; SQLite loads extensions one at a time.
    unsafe { crate::cxx_api::sqlite3_api = api.cast() };
    unsafe {
        let find = self::api::<unsafe extern "C" fn(*const c_char) -> *mut Vfs>(slot::VFS_FIND);
        let register = self::api::<unsafe extern "C" fn(*mut Vfs, c_int) -> c_int>(slot::VFS_REGISTER);
        let v = VFS.0.get();
        let default = find(std::ptr::null());
        // Registering again would make memvfs its own fallback.
        if default != v {
            (*v).app_data = default.cast();
        }
        match register(v, 1) {
            SQLITE_OK => SQLITE_OK_LOAD_PERMANENTLY,
            rc => rc,
        }
    }
}
