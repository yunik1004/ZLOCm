//! NVIDIA's PTX compiler library (nvPTXCompiler), which compiles PTX to a relocatable object: the CUDA driver
//! only compiles PTX it links, so a function many kernels call (torch's dtype-casting ones, minutes of ptxas each)
//! is compiled once this way and linked into each (`Module::parts`). CUDA ships it as a static library only;
//! zlocm-so makes it a shared one (`target/zlocm/libnvptxcompiler.so`), which `ZLOCM_PTXCOMPILER` names (zlocm-run
//! mounts and sets it). Without it, a kernel is compiled whole, as the driver does.

use std::ffi::{c_char, c_int, c_void};
use std::sync::OnceLock;

type Handle = *mut c_void;
type Res = c_int;

/// The library's functions, and its version (major, minor).
pub struct Compiler {
    _lib: libloading::Library,
    create: unsafe extern "C" fn(*mut Handle, usize, *const c_char) -> Res,
    destroy: unsafe extern "C" fn(*mut Handle) -> Res,
    compile: unsafe extern "C" fn(Handle, c_int, *const *const c_char) -> Res,
    program_size: unsafe extern "C" fn(Handle, *mut usize) -> Res,
    program: unsafe extern "C" fn(Handle, *mut c_void) -> Res,
    log_size: unsafe extern "C" fn(Handle, *mut usize) -> Res,
    log: unsafe extern "C" fn(Handle, *mut c_char) -> Res,
    pub version: (u32, u32),
}

/// The library, loaded once; None if `ZLOCM_PTXCOMPILER` is unset or names nothing loadable.
pub fn get() -> Option<&'static Compiler> {
    static C: OnceLock<Option<Compiler>> = OnceLock::new();
    C.get_or_init(|| {
        let path = std::env::var_os("ZLOCM_PTXCOMPILER").filter(|p| !p.is_empty())?;
        match Compiler::load(&path) {
            Ok(c) => Some(c),
            Err(e) => {
                eprintln!("zlocm: ZLOCM_PTXCOMPILER {}: {e}", path.to_string_lossy());
                None
            }
        }
    })
    .as_ref()
}

impl Compiler {
    fn load(path: &std::ffi::OsStr) -> Result<Compiler, String> {
        // SAFETY: loading the library runs its initializers, which is what using it means; each symbol is taken
        // with the type nvPTXCompiler.h gives it.
        unsafe {
            let lib = libloading::Library::new(path).map_err(|e| e.to_string())?;
            macro_rules! sym {
                ($n:literal) => {
                    *lib.get($n).map_err(|e| e.to_string())?
                };
            }
            let get_version: unsafe extern "C" fn(*mut u32, *mut u32) -> Res = sym!(b"nvPTXCompilerGetVersion\0");
            let mut version = (0, 0);
            if get_version(&mut version.0, &mut version.1) != 0 {
                return Err("no version".into());
            }
            Ok(Compiler {
                create: sym!(b"nvPTXCompilerCreate\0"),
                destroy: sym!(b"nvPTXCompilerDestroy\0"),
                compile: sym!(b"nvPTXCompilerCompile\0"),
                program_size: sym!(b"nvPTXCompilerGetCompiledProgramSize\0"),
                program: sym!(b"nvPTXCompilerGetCompiledProgram\0"),
                log_size: sym!(b"nvPTXCompilerGetErrorLogSize\0"),
                log: sym!(b"nvPTXCompilerGetErrorLog\0"),
                version,
                _lib: lib,
            })
        }
    }

    /// `ptx` compiled for `sm_<sm>` to a relocatable object; Err holds the compiler's log.
    pub fn object(&self, ptx: &str, sm: u32) -> Result<Vec<u8>, String> {
        let arch = std::ffi::CString::new(format!("--gpu-name=sm_{sm}")).unwrap();
        let opts = [arch.as_ptr(), c"--compile-only".as_ptr()];
        let mut h: Handle = std::ptr::null_mut();
        // SAFETY: `ptx` outlives the handle's use of it (the compile); the options are NUL-terminated strings that
        // outlive the call; the program and the log are copied into buffers of the sizes the library gives.
        unsafe {
            if (self.create)(&mut h, ptx.len(), ptx.as_ptr() as *const c_char) != 0 {
                return Err("nvPTXCompilerCreate failed".into());
            }
            let out = if (self.compile)(h, opts.len() as c_int, opts.as_ptr()) == 0 {
                let mut n = 0;
                (self.program_size)(h, &mut n);
                let mut obj = vec![0u8; n];
                (self.program)(h, obj.as_mut_ptr() as *mut c_void);
                Ok(obj)
            } else {
                let mut n = 0;
                (self.log_size)(h, &mut n);
                let mut log = vec![0u8; n + 1];
                (self.log)(h, log.as_mut_ptr() as *mut c_char);
                let end = log.iter().position(|&b| b == 0).unwrap_or(log.len());
                Err(String::from_utf8_lossy(&log[..end]).into_owned())
            };
            (self.destroy)(&mut h);
            out
        }
    }
}
