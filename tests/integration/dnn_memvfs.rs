//! zlocm-dnn (`memvfs`): `miopen_sqlite3_memvfs_init` registered in the host's SQLite (`libsqlite3.so.0`, loaded at
//! run time) as an automatic extension: a database written into a caller's buffer through "memvfs", read back from
//! a copy, refusals (a capacity too small, a missing buffer), and the VFS name. Fails without
//! SQLite.

#[path = "common/require.rs"]
mod require;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::ptr::{null, null_mut};

type Db = *mut c_void;

struct Sqlite {
    _lib: libloading::Library,
    open: unsafe extern "C" fn(*const c_char, *mut Db, c_int, *const c_char) -> c_int,
    close: unsafe extern "C" fn(Db) -> c_int,
    exec: unsafe extern "C" fn(Db, *const c_char, Option<Callback>, *mut c_void, *mut *mut c_char) -> c_int,
    file_control: unsafe extern "C" fn(Db, *const c_char, c_int, *mut c_void) -> c_int,
    free: unsafe extern "C" fn(*mut c_void),
}

type Callback = unsafe extern "C" fn(*mut c_void, c_int, *mut *mut c_char, *mut *mut c_char) -> c_int;

const READWRITE_CREATE_URI: c_int = 0x2 | 0x4 | 0x40;

fn sqlite() -> Option<Sqlite> {
    let lib = match unsafe { libloading::Library::new("libsqlite3.so.0") } {
        Ok(l) => l,
        Err(e) => require::missing(&format!("libsqlite3.so.0 ({e})"), "install SQLite 3's library"),
    };
    unsafe {
        let auto: unsafe extern "C" fn(*const c_void) -> c_int = *lib.get(b"sqlite3_auto_extension").unwrap();
        assert_eq!(auto(zlocm_dnn::miopen_sqlite3_memvfs_init as *const c_void), 0);
        let s = Sqlite {
            open: *lib.get(b"sqlite3_open_v2").unwrap(),
            close: *lib.get(b"sqlite3_close").unwrap(),
            exec: *lib.get(b"sqlite3_exec").unwrap(),
            file_control: *lib.get(b"sqlite3_file_control").unwrap(),
            free: *lib.get(b"sqlite3_free").unwrap(),
            _lib: lib,
        };
        // The extension runs at a connection's opening, before memvfs can be named in a URI.
        let mut db = null_mut();
        assert_eq!((s.open)(c":memory:".as_ptr(), &mut db, READWRITE_CREATE_URI, null()), 0);
        (s.close)(db);
        Some(s)
    }
}

impl Sqlite {
    fn open(&self, buf: &mut [u8], size: usize) -> Result<Db, c_int> {
        let uri = format!("file:/db?vfs=memvfs&ptr={}&sz={size}&max={}", buf.as_mut_ptr() as usize, buf.len());
        let uri = CString::new(uri).unwrap();
        let mut db = null_mut();
        match unsafe { (self.open)(uri.as_ptr(), &mut db, READWRITE_CREATE_URI, null()) } {
            0 => Ok(db),
            rc => {
                unsafe { (self.close)(db) };
                Err(rc)
            }
        }
    }

    fn exec(&self, db: Db, sql: &CStr) -> c_int {
        unsafe { (self.exec)(db, sql.as_ptr(), None, null_mut(), null_mut()) }
    }

    /// The text of the first column of each row `sql` returns.
    fn query(&self, db: Db, sql: &CStr) -> Vec<String> {
        unsafe extern "C" fn row(out: *mut c_void, _: c_int, v: *mut *mut c_char, _: *mut *mut c_char) -> c_int {
            let out = unsafe { &mut *out.cast::<Vec<String>>() };
            out.push(unsafe { CStr::from_ptr(*v) }.to_string_lossy().into_owned());
            0
        }
        let mut out = Vec::<String>::new();
        let rc = unsafe { (self.exec)(db, sql.as_ptr(), Some(row), (&mut out as *mut Vec<String>).cast(), null_mut()) };
        assert_eq!(rc, 0);
        out
    }
}

#[test]
fn memory_database() {
    let Some(s) = sqlite() else { return };
    let mut buf = vec![0u8; 64 << 10];
    let db = s.open(&mut buf, 0).unwrap();
    assert_eq!(s.exec(db, c"PRAGMA journal_mode=MEMORY"), 0);
    assert_eq!(s.exec(db, c"CREATE TABLE t(a TEXT); INSERT INTO t VALUES ('x'), ('y')"), 0);
    // The VFS's name for the file.
    let mut name: *mut c_char = null_mut();
    assert_eq!(unsafe { (s.file_control)(db, c"main".as_ptr(), 12, (&mut name as *mut *mut c_char).cast()) }, 0);
    let text = unsafe { CStr::from_ptr(name) }.to_string_lossy().into_owned();
    assert!(text.starts_with("mem("), "{text}");
    unsafe { (s.free)(name.cast()) };
    unsafe { (s.close)(db) };
    assert_eq!(&buf[..16], b"SQLite format 3\0");
    // A copy of the bytes written opens as the same database.
    let page = u16::from_be_bytes([buf[16], buf[17]]) as usize;
    let pages = u32::from_be_bytes(buf[28..32].try_into().unwrap()) as usize;
    let mut copy = buf[..page * pages].to_vec();
    let size = copy.len();
    let db = s.open(&mut copy, size).unwrap();
    assert_eq!(s.query(db, c"SELECT a FROM t ORDER BY a"), ["x", "y"]);
    unsafe { (s.close)(db) };
    // A capacity full: writes fail with SQLITE_FULL.
    let mut small = vec![0u8; 512];
    let db = s.open(&mut small, 0).unwrap();
    s.exec(db, c"PRAGMA journal_mode=MEMORY");
    assert_eq!(s.exec(db, c"CREATE TABLE t(a)"), 13);
    unsafe { (s.close)(db) };
    // No buffer, or a size beyond the capacity: SQLITE_CANTOPEN.
    let bad = |uri: &CStr| {
        let mut db = null_mut();
        let rc = unsafe { (s.open)(uri.as_ptr(), &mut db, READWRITE_CREATE_URI, null()) };
        unsafe { (s.close)(db) };
        rc
    };
    assert_eq!(bad(c"file:/db?vfs=memvfs&sz=0"), 14);
    assert_eq!(bad(c"file:/db?vfs=memvfs&ptr=4096&sz=10&max=5"), 14);
}
