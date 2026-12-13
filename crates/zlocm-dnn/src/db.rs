//! MIOpen 7.2.4's text databases as the shipped library keeps them (`MIOPEN_USE_SQLITE_PERFDB` off): the user
//! find-db `<user db>/<basename>.HIP.3_5_1_dabb6df2b9.ufdb.txt`, the user perf-db `...udb.txt` beside it, and the
//! read-only system find-db `<system db>/<basename>.HIP.fdb.txt` (`find_db.cpp`, `execution_context.hpp`,
//! `db_path.cpp.in`). A file is lines `key=id:values;id:values` (`db_record.cpp`, `db.cpp`'s `PlainTextDb`): a
//! record's entries in the order of its `std::unordered_map<std::string, std::string>` (`crate::stdhash`), stored
//! by rewriting the file through a temporary one, under the lock file `miopen-lockfiles/<name>.lock` beside it.

use crate::stdhash::{Order, hash_str};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};

/// `MIOPEN_USER_DB_SUFFIX` of the shipped library (its backend, version and commit).
pub const USER_DB_SUFFIX: &str = "HIP.3_5_1_dabb6df2b9";

/// `MIOPEN_SYSTEM_FIND_DB_SUFFIX`.
pub const SYSTEM_FIND_DB_SUFFIX: &str = "HIP";

/// `ExpandUser` (`expanduser.cpp:186-205`): each `~` replaced by `$HOME`, or by the temporary directory when `HOME` is
/// unset, empty or `/`.
fn expand_user(p: &str) -> PathBuf {
    let home = std::env::var("HOME").ok().filter(|h| !h.is_empty() && h != "/");
    let home = home.unwrap_or_else(|| std::env::temp_dir().to_string_lossy().into_owned());
    PathBuf::from(p.replace('~', &home))
}

/// `GetUserDbPath`: `MIOPEN_USER_DB_PATH` (expanded), else `~/.config/miopen/`.
pub fn user_db_path() -> &'static Path {
    static P: OnceLock<PathBuf> = OnceLock::new();
    P.get_or_init(|| {
        let p = crate::env::string("MIOPEN_USER_DB_PATH").unwrap_or_default();
        expand_user(if p.is_empty() { "~/.config/miopen/" } else { &p })
    })
}

/// The directory of this library's file, from the process's mappings (MIOpen's `dladdr` of `miopenCreate`).
fn lib_dir() -> Option<PathBuf> {
    let at = lib_dir as fn() -> Option<PathBuf> as usize;
    let maps = fs::read_to_string("/proc/self/maps").ok()?;
    maps.lines().find_map(|l| {
        let mut f = l.split_whitespace();
        let (lo, hi) = f.next()?.split_once('-')?;
        let (lo, hi) = (usize::from_str_radix(lo, 16).ok()?, usize::from_str_radix(hi, 16).ok()?);
        let path = f.nth(4)?;
        ((lo..hi).contains(&at) && path.starts_with('/'))
            .then(|| fs::canonicalize(path).ok())?
            .map(|p| p.parent().map(Path::to_path_buf).unwrap_or(p))
    })
}

/// `GetSystemDbPath`: `MIOPEN_SYSTEM_DB_PATH`, else `share/miopen/db` beside the library's directory.
pub fn system_db_path() -> &'static Path {
    static P: OnceLock<PathBuf> = OnceLock::new();
    P.get_or_init(|| {
        let p = crate::env::string("MIOPEN_SYSTEM_DB_PATH").unwrap_or_default();
        if p.is_empty() {
            lib_dir().and_then(|d| d.parent().map(|p| p.join("share/miopen/db"))).unwrap_or_default()
        } else {
            PathBuf::from(p)
        }
    })
}

/// The device's raw architecture name (`MIOPEN_DEVICE_ARCH`, else `arch`, `hipDeviceProp_t::gcnArchName`) and its
/// name (`TargetProperties::Name`: the raw name before its features, or `MIOPEN_DEBUG_ENFORCE_DEVICE`;
/// `target_properties.cpp:66-130`).
pub fn device_name(arch: &str) -> (String, String) {
    let dev = crate::env::string("MIOPEN_DEVICE_ARCH").unwrap_or_default();
    let raw = if dev.is_empty() { arch.to_owned() } else { dev };
    let enforced = crate::env::string("MIOPEN_DEBUG_ENFORCE_DEVICE").unwrap_or_default();
    let name = if enforced.is_empty() { raw.split(':').next().unwrap_or(&raw).to_owned() } else { enforced };
    (raw, name)
}

/// `Handle::GetDbBasename` for the device architecture name `arch` and compute-unit count `cus`:
/// `TargetProperties::DbId` (the device's name, with `_xnack` when xnack is on) and the count, after `_` up to 64,
/// else in hexadecimal.
pub fn basename(arch: &str, cus: usize) -> String {
    let (raw, mut id) = device_name(arch);
    if raw.contains(":xnack+") {
        id += "_xnack";
    }
    if cus <= 64 { format!("{id}_{cus}") } else { format!("{id}{cus:x}") }
}

/// The user find-db of a device with database basename `base`, of the primitive `suffix` names ("" for
/// convolutions, "fusion" for fusion plans) (`FindDbRecord_t::GetUserPath`).
pub fn user_find_db(base: &str, suffix: &str) -> PathBuf {
    let dot = if suffix.is_empty() { "" } else { "." };
    user_db_path().join(format!("{base}.{USER_DB_SUFFIX}{dot}{suffix}.ufdb.txt"))
}

/// The user perf-db (`ExecutionContext::GetUserPerfDbPath`).
pub fn user_perf_db(base: &str) -> PathBuf {
    user_db_path().join(format!("{base}.{USER_DB_SUFFIX}.udb.txt"))
}

/// The system find-db (`GetInstalledPathFile`): the exact name only, as the inexact search compares a file's last
/// extension with `.fdb.txt` (or `fusion.fdb.txt`) and so matches none. MIOpen keeps the first answer for the
/// process (a function-local static), whichever device and primitive asked, so a fusion plan's first lookup fixes
/// convolutions' system find-db too, and the reverse.
pub fn system_find_db(base: &str, suffix: &str) -> Option<PathBuf> {
    static PATH: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    PATH.get_or_init(|| {
        let dot = if suffix.is_empty() { "" } else { "." };
        let p = system_db_path().join(format!("{base}.{SYSTEM_FIND_DB_SUFFIX}{dot}{suffix}.fdb.txt"));
        p.exists().then_some(p)
    })
    .clone()
}

/// A record: a key and its entries (`DbRecord`).
#[derive(Clone, Debug, Default)]
pub struct Record {
    pub key: String,
    order: Order<String>,
    map: HashMap<String, String>,
}

/// The directional algorithm names (`conv_algo_name.cpp`), the ids of find-db 1.0 entries.
const ALGO_NAMES: [&str; 15] = [
    "miopenConvolutionFwdAlgoGEMM",
    "miopenConvolutionFwdAlgoDirect",
    "miopenConvolutionFwdAlgoFFT",
    "miopenConvolutionFwdAlgoWinograd",
    "miopenConvolutionFwdAlgoImplicitGEMM",
    "miopenConvolutionBwdDataAlgoGEMM",
    "miopenConvolutionBwdDataAlgoDirect",
    "miopenConvolutionBwdDataAlgoFFT",
    "miopenConvolutionBwdDataAlgoWinograd",
    "miopenTransposeBwdDataAlgoGEMM",
    "miopenConvolutionBwdDataAlgoImplicitGEMM",
    "miopenConvolutionBwdWeightsAlgoGEMM",
    "miopenConvolutionBwdWeightsAlgoDirect",
    "miopenConvolutionBwdWeightsAlgoWinograd",
    "miopenConvolutionBwdWeightsAlgoImplicitGEMM",
];

impl Record {
    pub fn new(key: &str) -> Self {
        Self { key: key.to_owned(), ..Self::default() }
    }

    /// `ParseContents`: `id:values` items separated by `;`, values trimmed; an item without `:` or with an id seen
    /// before is skipped; a find-db 1.0 item (an algorithm name as id) becomes `solver:time,workspace,algorithm`.
    /// Whether any item was read.
    fn parse(&mut self, contents: &str) -> bool {
        self.order = Order::default();
        self.map.clear();
        let mut found = false;
        let mut items: Vec<&str> = contents.split(';').collect();
        if contents.ends_with(';') {
            items.pop();
        }
        for item in items {
            let Some((id, values)) = item.split_once(':') else { continue };
            let (mut id, mut values) = (id.to_owned(), values.trim().to_owned());
            if ALGO_NAMES.contains(&id.as_str()) {
                let f: Vec<String> = values.splitn(4, ',').map(str::to_owned).collect();
                if f.len() < 4 {
                    continue;
                }
                values = format!("{},{},{id}", f[1], f[2]);
                id = f[0].clone();
            }
            if self.map.contains_key(&id) {
                continue;
            }
            self.order.insert(id.clone(), hash_str(&id));
            self.map.insert(id, values);
            found = true;
        }
        found
    }

    /// `SetValues`: whether the entry changed.
    pub fn set(&mut self, id: &str, values: String) -> bool {
        if self.map.get(id) == Some(&values) {
            return false;
        }
        self.order.insert(id.to_owned(), hash_str(id));
        self.map.insert(id.to_owned(), values);
        true
    }

    /// `EraseValues`: whether the entry was there.
    pub fn erase(&mut self, id: &str) -> bool {
        self.order.remove(&id.to_owned());
        self.map.remove(id).is_some()
    }

    /// The entries in the map's order.
    pub fn entries(&self) -> impl Iterator<Item = (&str, &str)> {
        self.order.iter().map(|k| (k.as_str(), self.map[k].as_str()))
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// `WriteContents`: the record's line, nothing when it is empty.
    fn line(&self) -> String {
        if self.map.is_empty() {
            return String::new();
        }
        let items: Vec<String> = self.entries().map(|(k, v)| format!("{k}:{v}")).collect();
        format!("{}={}\n", self.key, items.join(";"))
    }
}

/// `struct flock`.
#[repr(C)]
struct Flock {
    l_type: i16,
    l_whence: i16,
    l_start: i64,
    l_len: i64,
    l_pid: i32,
}

const F_SETLKW: i32 = 7;
const F_WRLCK: i16 = 1;

unsafe extern "C" {
    fn fcntl(fd: i32, cmd: i32, ...) -> i32;
}

/// A held database lock; closing the file releases its record lock.
struct Lock {
    _file: Option<File>,
    _guard: MutexGuard<'static, ()>,
}

/// `CLOCK_MONOTONIC` in nanoseconds: `std::chrono::steady_clock`, `ramdb_clock`.
fn steady_now() -> u64 {
    #[repr(C)]
    struct Timespec {
        sec: i64,
        nsec: i64,
    }
    unsafe extern "C" {
        fn clock_gettime(clock: i32, t: *mut Timespec) -> i32;
    }
    let mut t = Timespec { sec: 0, nsec: 0 };
    // SAFETY: writes one timespec (CLOCK_MONOTONIC = 1).
    unsafe { clock_gettime(1, &mut t) };
    (t.sec as u64).wrapping_mul(1_000_000_000).wrapping_add(t.nsec as u64)
}

/// A user database's contents as the process last read them (`RamDb`): the contents of each key's first line, and
/// when they were read.
#[derive(Default)]
struct Cache {
    lines: HashMap<String, String>,
    read_time: u64,
}

/// The caches of the process, by file (`RamDb::GetCached`).
fn caches() -> &'static Mutex<HashMap<PathBuf, Cache>> {
    static C: OnceLock<Mutex<HashMap<PathBuf, Cache>>> = OnceLock::new();
    C.get_or_init(Default::default)
}

/// A text database file: a user database (`RamDb`, as MIOpen 7.2.4 is built with `MIOPEN_DEBUG_FIND_DB_CACHING`),
/// read once into the process's cache and again when its `<file>.time` (the `steady_clock` time of the last write
/// by any process) is not older than the cache, each write recording that time; or a read-only system database.
pub struct TextDb {
    path: PathBuf,
    lock: PathBuf,
    ram: bool,
}

fn permit_all(p: &Path) {
    let _ = fs::set_permissions(p, fs::Permissions::from_mode(0o777));
}

/// The byte range of a record's line in its file.
type Span = Option<(usize, usize)>;

impl TextDb {
    /// The user database at `path`, making its directory and the lock file (`LockFilePath`, `LockFile`).
    pub fn open(path: PathBuf) -> Self {
        let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
        if !dir.as_os_str().is_empty() && !dir.exists() && fs::create_dir_all(&dir).is_ok() {
            permit_all(&dir);
        }
        let lock_dir = if dir.as_os_str().is_empty() { std::env::temp_dir() } else { dir }.join("miopen-lockfiles");
        if !lock_dir.exists() && fs::create_dir_all(&lock_dir).is_ok() {
            permit_all(&lock_dir);
        }
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let lock = lock_dir.join(format!("{name}.lock"));
        if !lock.exists() && File::create(&lock).is_ok() {
            permit_all(&lock);
        }
        Self { path, lock, ram: true }
    }

    /// The read-only database at `path` (`ReadonlyRamDb`): no directory or lock file made.
    pub fn open_read(path: PathBuf) -> Self {
        Self { path, lock: PathBuf::new(), ram: false }
    }

    /// The exclusive lock of the file, held while the value lives: a process-wide mutex and a write lock of the whole
    /// lock file (`LockFile`: a mutex and boost's `file_lock`, an `fcntl` record lock).
    fn locked(&self) -> Lock {
        static MUTEX: Mutex<()> = Mutex::new(());
        let guard = MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        let file = OpenOptions::new().read(true).write(true).open(&self.lock).ok();
        if let Some(f) = &file {
            let l = Flock { l_type: F_WRLCK, l_whence: 0, l_start: 0, l_len: 0, l_pid: 0 };
            // SAFETY: a valid descriptor and lock description; waits until the lock is granted.
            while unsafe { fcntl(f.as_raw_fd(), F_SETLKW, &l) } != 0
                && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted
            {}
        }
        Lock { _file: file, _guard: guard }
    }

    fn time_file(&self) -> PathBuf {
        let mut p = self.path.clone().into_os_string();
        p.push(".time");
        PathBuf::from(p)
    }

    /// `Prefetch`: the file's lines into the cache, the first of each key; an unreadable file leaves it.
    fn prefetch(&self, c: &mut Cache) {
        let Ok(text) = fs::read(&self.path) else { return };
        c.lines.clear();
        for line in String::from_utf8_lossy(&text).lines() {
            if let Some((k, contents)) = line.split_once('=')
                && !k.is_empty()
            {
                c.lines.entry(k.to_owned()).or_insert_with(|| contents.to_owned());
            }
        }
        c.read_time = steady_now();
    }

    /// `ValidateUnsafe`: whether the cache is newer than the file's last recorded write (a file that does not
    /// exist: whether the cache is empty).
    fn valid(&self, c: &Cache) -> bool {
        if !self.path.exists() {
            return c.lines.is_empty();
        }
        let t = fs::read_to_string(self.time_file()).ok().and_then(|s| s.trim().parse::<u64>().ok()).unwrap_or(0);
        t < c.read_time
    }

    /// Runs `f` on the file's cache, made (and prefetched) on first use.
    fn with_cache<T>(&self, f: impl FnOnce(&mut Cache) -> T) -> T {
        let mut all = caches().lock().unwrap_or_else(|e| e.into_inner());
        let c = all.entry(self.path.clone()).or_insert_with(|| {
            let mut c = Cache::default();
            self.prefetch(&mut c);
            c
        });
        f(c)
    }

    /// The record of `key` among cached contents.
    fn cached(c: &Cache, key: &str) -> Option<Record> {
        let mut r = Record::new(key);
        r.parse(c.lines.get(key)?).then_some(r)
    }

    /// The record has been written to the file: `<file>.time` records it, and the cache takes it when it was valid.
    fn written(&self, c: &mut Cache, r: &Record, was_valid: bool) {
        let _ = fs::write(self.time_file(), steady_now().to_string());
        if was_valid {
            let items: Vec<String> = r.entries().map(|(k, v)| format!("{k}:{v}")).collect();
            c.lines.insert(r.key.clone(), items.join(";"));
            c.read_time = steady_now();
        }
    }

    /// `PlainTextDb::FindRecordUnsafe`: the file's first line of the key with contents, and its span.
    fn find_unsafe(&self, key: &str) -> (Option<Record>, Span) {
        let Ok(text) = fs::read(&self.path) else { return (None, None) };
        let mut at = 0;
        for line in text.split_inclusive(|&b| b == b'\n') {
            let (begin, end) = (at, at + line.len());
            at = end;
            let body = String::from_utf8_lossy(line.strip_suffix(b"\n").unwrap_or(line)).into_owned();
            let Some((k, contents)) = body.split_once('=') else { continue };
            if k.is_empty() || k != key || contents.is_empty() {
                continue;
            }
            let mut r = Record::new(key);
            r.parse(contents);
            return (Some(r), Some((begin, end)));
        }
        (None, None)
    }

    /// `FindRecord`.
    pub fn find(&self, key: &str) -> Option<Record> {
        let _l = self.locked();
        if !self.ram {
            return self.find_unsafe(key).0;
        }
        self.with_cache(|c| {
            if !self.valid(c) {
                self.prefetch(c);
            }
            Self::cached(c, key)
        })
    }

    /// `FlushUnsafe`: the record's line appended, or replacing the line at `span` through a temporary file.
    fn flush(&self, r: &Record, span: Span) -> bool {
        let line = r.line();
        let ok = match span {
            None => OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.path)
                .and_then(|mut f| f.write_all(line.as_bytes()))
                .is_ok(),
            Some((b, e)) => {
                let Ok(old) = fs::read(&self.path) else { return false };
                let temp = format!("{}.{}.{}.temp", self.path.display(), crate::env::hostname(), std::process::id());
                let new = [&old[..b], line.as_bytes(), &old[e.min(old.len())..]].concat();
                fs::write(&temp, new).is_ok() && fs::rename(&temp, &self.path).is_ok()
            }
        };
        if ok {
            permit_all(&self.path);
        }
        ok
    }

    /// `StoreRecord`: the record replaces the key's line in the file (removes it when empty), else is appended.
    pub fn store(&self, r: &Record) -> bool {
        let _l = self.locked();
        let (_, span) = self.find_unsafe(&r.key);
        if !self.flush(r, span) {
            return false;
        }
        if self.ram {
            self.with_cache(|c| self.written(c, r, true));
        }
        true
    }

    /// `Remove(key, id)`: the entry erased from the key's record (as cached) and the record stored; whether there
    /// was one.
    pub fn remove(&self, key: &str, id: &str) -> bool {
        let _l = self.locked();
        self.with_cache(|c| {
            let was_valid = self.valid(c);
            let Some(mut r) = Self::cached(c, key) else { return false };
            if !r.erase(id) {
                return false;
            }
            let (_, span) = self.find_unsafe(key);
            if !self.flush(&r, span) {
                return false;
            }
            self.written(c, &r, was_valid);
            true
        })
    }
}

/// A float as `std::ostream << float` writes it (`%g`, 6 significant digits).
pub fn fmt_float(v: f32) -> String {
    let v = f64::from(v);
    if v.is_nan() {
        return if v.is_sign_negative() { "-nan" } else { "nan" }.into();
    }
    if v.is_infinite() {
        return if v < 0.0 { "-inf" } else { "inf" }.into();
    }
    if v == 0.0 {
        return if v.is_sign_negative() { "-0" } else { "0" }.into();
    }
    let e = format!("{v:.5e}");
    let (mant, exp) = e.split_once('e').unwrap_or((&e, "0"));
    let x: i32 = exp.parse().unwrap_or(0);
    let trim = |s: &str| -> String {
        if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_owned() } else { s.to_owned() }
    };
    if !(-4..6).contains(&x) {
        format!("{}e{}{:02}", trim(mant), if x < 0 { '-' } else { '+' }, x.abs())
    } else {
        trim(&format!("{v:.*}", (5 - x) as usize))
    }
}

/// `FindDbData` (`perf_field.hpp`): time, workspace and algorithm name, as `,`-separated values.
#[derive(Clone, Debug, PartialEq)]
pub struct FindDbData {
    pub time: f32,
    pub workspace: usize,
    pub algorithm: String,
}

impl FindDbData {
    pub fn serialize(&self) -> String {
        format!("{},{},{}", fmt_float(self.time), self.workspace, self.algorithm)
    }

    /// `Deserialize`: three fields; a number that does not read is 0 (`operator>>`).
    pub fn parse(s: &str) -> Option<Self> {
        let mut f = s.split(',');
        let (t, w, a) = (f.next()?, f.next()?, f.next()?);
        Some(Self {
            time: t.trim().parse().unwrap_or(0.0),
            workspace: w.trim().parse().unwrap_or(0),
            algorithm: a.to_owned(),
        })
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-dnn/db.rs"]
mod tests;
