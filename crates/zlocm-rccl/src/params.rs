//! RCCL parameter plugins share a C++ registry. NCCL's own parameter handles remain native.

use super::{Rccl, call, from_nccl, nccl_fn, ncclResult_t, result};
use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

const ABSENT: ncclResult_t = -1;

unsafe extern "C" {
    fn zlocm_rccl_registry() -> *mut c_void;
    fn zlocm_rccl_param_bind(out: *mut *mut c_void, key: *const c_char) -> ncclResult_t;
    fn zlocm_rccl_param_raw(
        handle: *const c_void,
        kind: c_int,
        out: *mut c_void,
        size: c_int,
        len: *mut c_int,
    ) -> ncclResult_t;
    fn zlocm_rccl_param_text(handle: *const c_void, out: *mut *const c_char, len: *mut c_int) -> ncclResult_t;
    fn zlocm_rccl_param_keys(
        table: *mut *mut *const c_char,
        len: *mut c_int,
        native: *const *const c_char,
        native_len: c_int,
        all: bool,
    ) -> ncclResult_t;
    fn zlocm_rccl_param_dump(all: bool);

    fn getenv(name: *const c_char) -> *const c_char;
    fn strtoll(s: *const c_char, end: *mut *mut c_char, base: c_int) -> i64;
    fn __errno_location() -> *mut c_int;
    fn atexit(f: extern "C" fn()) -> c_int;
}

impl zlocm_entry::Ret<Rccl> for *mut c_void {
    fn unimplemented() -> Self {
        null_mut()
    }
}

impl zlocm_entry::Ret<Rccl> for bool {
    fn unimplemented() -> Self {
        false
    }
}

impl zlocm_entry::Ret<Rccl> for i64 {
    fn unimplemented() -> Self {
        0
    }
}

fn config() -> &'static HashMap<Vec<u8>, CString> {
    static CONFIG: OnceLock<HashMap<Vec<u8>, CString>> = OnceLock::new();
    CONFIG.get_or_init(|| {
        let user = std::env::var_os("NCCL_CONF_FILE")
            .filter(|p| !p.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|p| Path::new(&p).join(".rccl.conf")));
        let mut config = HashMap::new();
        for file in user.into_iter().chain([PathBuf::from("/etc/rccl.conf")]) {
            let Ok(contents) = std::fs::read(file) else { continue };
            for line in contents.split(|&b| b == b'\n') {
                let line = line.trim_ascii();
                if line.starts_with(b"#") {
                    continue;
                }
                let Some(i) = line.iter().position(|&b| b == b'=') else { continue };
                let Ok(value) = CString::new(&line[i + 1..]) else { continue };
                config.entry(line[..i].to_vec()).or_insert(value);
            }
        }
        config
    })
}

fn local_env(key: &CStr) -> *const c_char {
    // SAFETY: getenv borrows a NUL-terminated name. Its result has C's process environment lifetime.
    let value = unsafe { getenv(key.as_ptr()) };
    if value.is_null() { config().get(key.to_bytes()).map_or(null(), |value| value.as_ptr()) } else { value }
}

type EnvGet = unsafe extern "C" fn(*const c_char) -> *const c_char;
type Finalize = unsafe extern "C" fn() -> ncclResult_t;

// RCCL's public ncclEnvPlugin_v1 table.
#[repr(C)]
struct EnvV1 {
    name: *const c_char,
    init: Option<unsafe extern "C" fn(u8, u8, u8, *const c_char) -> ncclResult_t>,
    finalize: Option<Finalize>,
    get_env: Option<EnvGet>,
}

struct Plugin {
    _library: libloading::Library,
    get: EnvGet,
    finalize: Option<Finalize>,
}

static PLUGIN: OnceLock<Option<Plugin>> = OnceLock::new();
thread_local! {
    static LOADING: Cell<bool> = const { Cell::new(false) };
}

extern "C" fn finalize_plugin() {
    if let Some(finalize) = PLUGIN.get().and_then(Option::as_ref).and_then(|p| p.finalize) {
        // SAFETY: the loaded plugin is kept until process shutdown.
        unsafe { finalize() };
    }
}

fn load_plugin() -> Option<Plugin> {
    let configured = std::env::var_os("NCCL_ENV_PLUGIN").filter(|p| !p.is_empty());
    if configured.as_ref().is_some_and(|p| p.as_bytes().eq_ignore_ascii_case(b"none")) {
        return None;
    }
    let mut names = vec![configured.clone().unwrap_or_else(|| "libnccl-env.so".into())];
    if let Some(configured) = configured
        && !configured.as_bytes().contains(&b'/')
    {
        let mut name = std::ffi::OsString::from("libnccl-env-");
        name.push(configured);
        name.push(".so");
        names.push(name);
    }
    for name in names {
        // SAFETY: loading this library is the user's environment plugin configuration.
        let Ok(library) = (unsafe { libloading::Library::new(&name) }) else { continue };
        // SAFETY: the v1 environment plugin exports the documented data table, kept alive by library.
        let Ok(api) = (unsafe { library.get::<*const EnvV1>(b"ncclEnvPlugin_v1\0") }) else { continue };
        let Some(api) = (unsafe { (*api).as_ref() }) else { continue };
        let (Some(init), Some(get)) = (api.init, api.get_env) else { continue };
        // SAFETY: init takes RCCL's advertised version and an empty suffix.
        if unsafe { init(2, 27, 7, c"".as_ptr()) } != result::SUCCESS {
            continue;
        }
        let finalize = api.finalize;
        // SAFETY: the callback takes no parameters and remains loaded while the plugin is in use.
        if finalize.is_some() {
            unsafe { atexit(finalize_plugin) };
        }
        return Some(Plugin { _library: library, get, finalize });
    }
    None
}

fn parameter_env(key: &CStr) -> *const c_char {
    static NATIVE: OnceLock<Option<EnvGet>> = OnceLock::new();
    if LOADING.with(|loading| loading.replace(true)) {
        return local_env(key);
    }
    // Library constructors and plugin callbacks can query an RCCL parameter on this thread.
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            LOADING.with(|loading| loading.set(false));
        }
    }
    let _reset = Reset;
    let native = NATIVE.get_or_init(|| {
        // SAFETY: the optional NCCL export uses this v1 lookup ABI, and its provider remains loaded.
        unsafe { super::nccl().ok()?.get::<EnvGet>(b"ncclParamEnvPluginGet\0").ok().map(|get| *get) }
    });
    if let Some(get) = native {
        // SAFETY: the key is a NUL-terminated name.
        return unsafe { get(key.as_ptr()) };
    }
    PLUGIN.get_or_init(load_plugin).as_ref().map_or_else(
        || local_env(key),
        |plugin| {
            // SAFETY: the plugin is initialized and key is a NUL-terminated name.
            unsafe { (plugin.get)(key.as_ptr()) }
        },
    )
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclParamEnvPluginGet(key: *const c_char) -> *const c_char {
    zlocm_entry::call::<Rccl, _>("ncclParamEnvPluginGet", || {
        // SAFETY: the caller's key, unless null.
        if key.is_null() { null() } else { parameter_env(unsafe { CStr::from_ptr(key) }) }
    })
}

fn no_cache(key: &CStr) -> bool {
    static KEYS: OnceLock<Vec<Vec<u8>>> = OnceLock::new();
    if key == c"NCCL_NO_CACHE" || LOADING.with(Cell::get) {
        return false;
    }
    KEYS.get_or_init(|| {
        let p = parameter_env(c"NCCL_NO_CACHE");
        if p.is_null() {
            return Vec::new();
        }
        // SAFETY: a NUL-terminated plugin value borrowed only during this lookup.
        unsafe { CStr::from_ptr(p) }.to_bytes().split(|&b| b == b',').map(<[u8]>::to_vec).collect()
    })
    .iter()
    .any(|p| p == b"ALL" || p.as_slice() == key.to_bytes())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclParamIsCacheDisabled(key: *const c_char) -> bool {
    zlocm_entry::call::<Rccl, _>("ncclParamIsCacheDisabled", || {
        // SAFETY: the caller's key, unless null.
        !key.is_null() && no_cache(unsafe { CStr::from_ptr(key) })
    })
}

pub(crate) fn legacy_integer(key: &CStr, default: i64, cache: &OnceLock<i64>) -> i64 {
    let read = || {
        let s = parameter_env(key);
        // SAFETY: the parameter provider returns a NUL-terminated string or NULL.
        unsafe {
            if s.is_null() || *s == 0 {
                return default;
            }
            let errno = __errno_location();
            let previous = *errno;
            *errno = 0;
            let value = strtoll(s, null_mut(), 0);
            let failed = *errno != 0;
            *errno = previous;
            if failed { default } else { value }
        }
    };
    if no_cache(key) { read() } else { *cache.get_or_init(read) }
}

#[unsafe(no_mangle)]
pub extern "C" fn ncclParamRegistryInstance() -> *mut c_void {
    zlocm_entry::call::<Rccl, _>("ncclParamRegistryInstance", || {
        // SAFETY: the bridge owns the process-lifetime C++ registry.
        unsafe { zlocm_rccl_registry() }
    })
}

macro_rules! native {
    ($name:ident : $ty:ty; $($args:expr),* $(,)?) => {{
        static F: OnceLock<Option<usize>> = OnceLock::new();
        // SAFETY: the native NCCL functions match the documented parameter C ABI.
        unsafe {
            nccl_fn::<$ty>(&F, CStr::from_bytes_with_nul(concat!(stringify!($name), "\0").as_bytes()).unwrap())
                .map(|f| f($($args),*))
        }
    }};
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclParamBind(out: *mut *mut c_void, key: *const c_char) -> ncclResult_t {
    call("ncclParamBind", || {
        // SAFETY: the bridge checks null and accepts the same output and key as the ABI.
        let status = unsafe { zlocm_rccl_param_bind(out, key) };
        if status != ABSENT {
            return status;
        }
        type Bind = unsafe extern "C" fn(*mut *mut c_void, *const c_char) -> ncclResult_t;
        from_nccl(native!(ncclParamBind: Bind; out, key).unwrap_or(result::INVALID_ARGUMENT))
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclParamGet(
    handle: *mut c_void,
    out: *mut c_void,
    size: c_int,
    len: *mut c_int,
) -> ncclResult_t {
    call("ncclParamGet", || {
        // SAFETY: the bridge handles its own registration handles, leaving native handles to NCCL.
        let status = unsafe { zlocm_rccl_param_raw(handle, 0, out, size, len) };
        if status != ABSENT {
            return status;
        }
        type Get = unsafe extern "C" fn(*mut c_void, *mut c_void, c_int, *mut c_int) -> ncclResult_t;
        from_nccl(native!(ncclParamGet: Get; handle, out, size, len).unwrap_or(result::INVALID_ARGUMENT))
    })
}

macro_rules! typed_get {
    ($($name:ident, $kind:literal, $ty:ty;)*) => {$(
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(handle: *mut c_void, out: *mut $ty) -> ncclResult_t {
            call(stringify!($name), || {
                let mut len = 0;
                // SAFETY: the typed output holds one value of the named parameter kind.
                let status = unsafe { zlocm_rccl_param_raw(handle, $kind, out.cast(), size_of::<$ty>() as c_int, &mut len) };
                if status != ABSENT {
                    return status;
                }
                type Get = unsafe extern "C" fn(*mut c_void, *mut $ty) -> ncclResult_t;
                from_nccl(native!($name: Get; handle, out).unwrap_or(result::INVALID_ARGUMENT))
            })
        }
    )*};
}

typed_get! {
    ncclParamGetI8, 1, i8;
    ncclParamGetI16, 2, i16;
    ncclParamGetI32, 3, i32;
    ncclParamGetI64, 4, i64;
    ncclParamGetU8, 5, u8;
    ncclParamGetU16, 6, u16;
    ncclParamGetU32, 7, u32;
    ncclParamGetU64, 8, u64;
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclParamGetStr(handle: *mut c_void, out: *mut *const c_char) -> ncclResult_t {
    call("ncclParamGetStr", || {
        // SAFETY: the bridge returns a thread-local string for a registered string parameter.
        let status = unsafe { zlocm_rccl_param_text(handle, out, null_mut()) };
        if status != ABSENT {
            return status;
        }
        type Get = unsafe extern "C" fn(*mut c_void, *mut *const c_char) -> ncclResult_t;
        from_nccl(native!(ncclParamGetStr: Get; handle, out).unwrap_or(result::INVALID_ARGUMENT))
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclParamGetParameter(
    key: *const c_char,
    value: *mut *const c_char,
    len: *mut c_int,
) -> ncclResult_t {
    call("ncclParamGetParameter", || {
        if value.is_null() || len.is_null() {
            return result::INVALID_ARGUMENT;
        }
        let mut handle = null_mut();
        // SAFETY: the bridge uses the same key string and owns the local handle and output lifetime.
        let status = unsafe { zlocm_rccl_param_bind(&mut handle, key) };
        if status == result::SUCCESS {
            return unsafe { zlocm_rccl_param_text(handle, value, len) };
        }
        if status != ABSENT {
            return status;
        }
        type Get = unsafe extern "C" fn(*const c_char, *mut *const c_char, *mut c_int) -> ncclResult_t;
        if let Some(status) = native!(ncclParamGetParameter: Get; key, value, len) {
            return from_nccl(status);
        }
        // SAFETY: the caller supplies these two writable outputs.
        unsafe { (*value, *len) = (null(), 0) };
        result::INVALID_ARGUMENT
    })
}

fn show_private() -> bool {
    let v = parameter_env(c"NCCL_PARAM_DUMP_ALL");
    // SAFETY: the parameter is a provider-owned NUL-terminated string or NULL.
    !v.is_null() && matches!(unsafe { CStr::from_ptr(v) }.to_bytes(), b"1" | b"true" | b"TRUE" | b"yes" | b"YES")
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ncclParamGetAllParameterKeys(table: *mut *mut *const c_char, len: *mut c_int) -> ncclResult_t {
    call("ncclParamGetAllParameterKeys", || {
        if table.is_null() || len.is_null() {
            return result::INVALID_ARGUMENT;
        }
        let (mut native, mut native_len) = (null_mut(), 0);
        type Keys = unsafe extern "C" fn(*mut *mut *const c_char, *mut c_int) -> ncclResult_t;
        if let Some(status) = native!(ncclParamGetAllParameterKeys: Keys; &mut native, &mut native_len)
            && status != result::SUCCESS
        {
            return from_nccl(status);
        }
        // SAFETY: NCCL returned the table for this thread; the bridge copies both registries' keys.
        unsafe { zlocm_rccl_param_keys(table, len, native, native_len, show_private()) }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn ncclParamDumpAll() {
    call("ncclParamDumpAll", || {
        type Dump = unsafe extern "C" fn();
        let _ = native!(ncclParamDumpAll: Dump;);
        // SAFETY: the bridge visits the compatibility registry.
        unsafe { zlocm_rccl_param_dump(show_private()) };
        result::SUCCESS
    });
}
