//! clr's `LinkProgram` (`hip_comgr_helper.cpp`, ROCm 7.2.4), behind both `hipLink*` and `hiprtcLink*`: link options
//! as `AddLinkerOptions` records them. ZLOCm selects Clang bundle entries for SPIR-V and for bitcode when
//! `HIPRTC_USE_RUNTIME_UNBUNDLER` is set. `LinkComplete` translates SPIR-V to bitcode, joins the bitcode modules,
//! and builds an executable with the IR-to-ISA options.
#![allow(non_upper_case_globals)]

use crate::{
    Comgr, DataSet, add_code_obj_data, check_if_bundled, convert_spirv_to_bc, create_executable, kind,
    link_llvm_bitcode,
};
use std::borrow::Cow;
use std::collections::HashSet;
use std::ffi::{CStr, c_char, c_uint, c_void};
use std::path::Path;
use std::sync::Mutex;
use zlocm_hip_sys::*;
use zlocm_loader::{Error, bundle};

/// The bundle entry of AMD's SPIR-V (`SPIRV_BUNDLE_ENTRY_ID`).
const SPIRV_BUNDLE_ENTRY_ID: &str = "hip-spirv64-amd-amdhsa-unknown-amdgcnspirv";

/// `LinkArguments`: the options of a link as `AddLinkerOptions` records them (each read from its value as clr reads
/// it). Only the optimization level and the IR-to-ISA options change what is built.
#[derive(Clone, Debug)]
pub struct LinkArguments {
    pub max_registers: u64,
    pub threads_per_block: u64,
    pub wall_time: f32,
    pub info_log: *mut c_char,
    pub info_log_size: u64,
    pub error_log: *mut c_char,
    pub error_log_size: u64,
    pub optimization_level: u64,
    pub target_from_hip_context: u64,
    pub jit_target: u64,
    pub fallback_strategy: u64,
    pub generate_debug_info: u32,
    pub log_verbose: u64,
    pub generate_line_info: u32,
    pub cache_mode: u64,
    pub sm3x_opt: bool,
    pub fast_compile: bool,
    pub global_symbol_names: *const *const c_char,
    pub global_symbol_addresses: *mut *mut c_void,
    pub global_symbol_count: u64,
    pub lto: i32,
    pub ftz: i32,
    pub prec_div: i32,
    pub prec_sqrt: i32,
    pub fma: i32,
    pub pic: i32,
    pub min_cta_per_sm: i32,
    pub max_threads_per_block: i32,
    pub override_directive_values: i32,
    pub linker_ir2isa_args: *const *const c_char,
    pub linker_ir2isa_args_count: u64,
}

impl Default for LinkArguments {
    fn default() -> Self {
        LinkArguments {
            max_registers: 0,
            threads_per_block: 0,
            wall_time: 0.0,
            info_log: std::ptr::null_mut(),
            info_log_size: 0,
            error_log: std::ptr::null_mut(),
            error_log_size: 0,
            optimization_level: 3,
            target_from_hip_context: 0,
            jit_target: 0,
            fallback_strategy: 0,
            generate_debug_info: 0,
            log_verbose: 0,
            generate_line_info: 0,
            cache_mode: 0,
            sm3x_opt: false,
            fast_compile: false,
            global_symbol_names: std::ptr::null(),
            global_symbol_addresses: std::ptr::null_mut(),
            global_symbol_count: 0,
            lto: 0,
            ftz: 0,
            prec_div: 1,
            prec_sqrt: 1,
            fma: 1,
            pic: 0,
            min_cta_per_sm: 0,
            max_threads_per_block: 0,
            override_directive_values: 0,
            linker_ir2isa_args: std::ptr::null(),
            linker_ir2isa_args_count: 0,
        }
    }
}

/// How a link finds the ISA it builds for (`RTCProgram::findIsa`): the current device's
/// (`amdgcn-amd-amdhsa--<gcnArchName>`), or `None` after appending why not to the log.
pub type FindIsa = fn(&mut Vec<u8>) -> Option<String>;

/// A link in progress (`hip::LinkProgram`).
pub struct LinkProgram {
    c: &'static Comgr,
    find_isa: FindIsa,
    isa: String,
    /// The log of comgr's actions, as `build_log_`.
    pub build_log: Vec<u8>,
    executables: Vec<Box<[u8]>>,
    link_input: DataSet,
    spirv: bool,
    pub args: LinkArguments,
}

/// The links alive (`linker_set_`), by address.
static LINKERS: Mutex<Option<HashSet<usize>>> = Mutex::new(None);

impl LinkProgram {
    /// A new link (`new LinkProgram`), registered; `None` when comgr is missing.
    pub fn create(find_isa: FindIsa) -> Option<*mut LinkProgram> {
        let c = crate::comgr().map_err(|e| zlocm_entry::warn_once(&e)).ok()?;
        let p = Box::into_raw(Box::new(LinkProgram {
            c,
            find_isa,
            isa: String::new(),
            build_log: Vec::new(),
            executables: Vec::new(),
            link_input: DataSet::new(c)?,
            spirv: false,
            args: LinkArguments::default(),
        }));
        LINKERS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashSet::new).insert(p as usize);
        Some(p)
    }

    /// The link at `p` if it is one `create` made and `destroy` has not freed (`isLinkerValid`).
    ///
    /// # Safety
    /// No other reference to the link is alive while the returned one is.
    pub unsafe fn valid<'a>(p: *mut c_void) -> Option<&'a mut LinkProgram> {
        let live =
            LINKERS.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|s| s.contains(&(p as usize)));
        // SAFETY: a live link; exclusive by the caller's promise.
        live.then(|| unsafe { &mut *(p as *mut LinkProgram) })
    }

    /// Frees a link `valid` accepts; false otherwise.
    ///
    /// # Safety
    /// No reference to the link is alive.
    pub unsafe fn destroy(p: *mut c_void) -> bool {
        let removed =
            LINKERS.lock().unwrap_or_else(|e| e.into_inner()).as_mut().is_some_and(|s| s.remove(&(p as usize)));
        if removed {
            // SAFETY: made by `create` and now unregistered, freed once.
            drop(unsafe { Box::from_raw(p as *mut LinkProgram) });
        }
        removed
    }

    /// `AddLinkerOptions`: false when a value is null, as clr refuses it (a value passed by value too, such as an
    /// optimization level of 0).
    ///
    /// # Safety
    /// `options` and `values` hold `n` entries when `n` is nonzero; a wall-time value points at an `f32`.
    pub unsafe fn add_linker_options(
        &mut self,
        n: c_uint,
        options: *const hipJitOption,
        values: *const *mut c_void,
    ) -> bool {
        if n == 0 {
            return true;
        }
        // SAFETY: the caller's.
        let (options, values) = unsafe {
            (std::slice::from_raw_parts(options, n as usize), std::slice::from_raw_parts(values, n as usize))
        };
        let a = &mut self.args;
        for (&o, &v) in options.iter().zip(values) {
            if v.is_null() {
                return false;
            }
            let (u64v, u32v, i32v) = (v as u64, v as u64 as u32, v as u64 as u32 as i32);
            match o {
                hipJitOptionMaxRegisters => a.max_registers = u64v,
                hipJitOptionThreadsPerBlock => a.threads_per_block = u64v,
                // SAFETY: the value points at the wall time, as clr reads it.
                hipJitOptionWallTime => a.wall_time = unsafe { *(v as *const f32) },
                hipJitOptionInfoLogBuffer => a.info_log = v as *mut c_char,
                hipJitOptionInfoLogBufferSizeBytes => a.info_log_size = u64v,
                hipJitOptionErrorLogBuffer => a.error_log = v as *mut c_char,
                hipJitOptionErrorLogBufferSizeBytes => a.error_log_size = u64v,
                hipJitOptionOptimizationLevel => a.optimization_level = u64v,
                hipJitOptionTargetFromContext => a.target_from_hip_context = u64v,
                hipJitOptionTarget => a.jit_target = u64v,
                hipJitOptionFallbackStrategy => a.fallback_strategy = u64v,
                hipJitOptionGenerateDebugInfo => a.generate_debug_info = u32v,
                hipJitOptionLogVerbose => a.log_verbose = u64v,
                hipJitOptionGenerateLineInfo => a.generate_line_info = u32v,
                hipJitOptionCacheMode => a.cache_mode = u64v,
                hipJitOptionSm3xOpt => a.sm3x_opt = (u64v & 0xff) != 0,
                hipJitOptionFastCompile => a.fast_compile = (u64v & 0xff) != 0,
                hipJitOptionGlobalSymbolNames => a.global_symbol_names = v as *const *const c_char,
                hipJitOptionGlobalSymbolAddresses => a.global_symbol_addresses = v as *mut *mut c_void,
                hipJitOptionGlobalSymbolCount => a.global_symbol_count = u64v,
                hipJitOptionLto => a.lto = i32v,
                hipJitOptionFtz => a.ftz = i32v,
                hipJitOptionPrecDiv => a.prec_div = i32v,
                hipJitOptionPrecSqrt => a.prec_sqrt = i32v,
                hipJitOptionFma => a.fma = i32v,
                hipJitOptionPositionIndependentCode => a.pic = i32v,
                hipJitOptionMinCTAPerSM => a.min_cta_per_sm = i32v,
                hipJitOptionMaxThreadsPerBlock => a.max_threads_per_block = i32v,
                hipJitOptionOverrideDirectiveValues => a.override_directive_values = i32v,
                hipJitOptionIRtoISAOptExt => a.linker_ir2isa_args = v as *const *const c_char,
                hipJitOptionIRtoISAOptCountExt => a.linker_ir2isa_args_count = u64v,
                _ => {}
            }
        }
        true
    }

    /// `GetCOMGRDataKind`.
    fn data_kind_of(t: hipJitInputType) -> c_uint {
        match t {
            hipJitInputLLVMBitcode => kind::BC,
            hipJitInputLLVMBundledBitcode if runtime_unbundler() => kind::BC,
            hipJitInputLLVMBundledBitcode => kind::BC_BUNDLE,
            hipJitInputLLVMArchivesOfBundledBitcode => kind::AR_BUNDLE,
            hipJitInputSpirv => kind::SPIRV,
            _ => kind::UNDEF,
        }
    }

    /// `findIsa`, into `isa`.
    fn find_isa(&mut self) -> bool {
        match (self.find_isa)(&mut self.build_log) {
            Some(isa) => {
                self.isa = isa;
                true
            }
            None => false,
        }
    }

    /// `AddLinkerDataImpl`.
    fn add_impl(&mut self, data: &[u8], t: hipJitInputType, name: &str) -> bool {
        let data_kind = Self::data_kind_of(t);
        if data_kind == kind::UNDEF {
            return false;
        }
        let object = if t == hipJitInputLLVMBundledBitcode && data_kind == kind::BC {
            if !self.find_isa() {
                return false;
            }
            unbundle_bitcode(data, &self.isa)
        } else if t == hipJitInputSpirv && check_if_bundled(data) {
            unbundle_spirv(data).map(Cow::Owned)
        } else {
            Ok(Cow::Borrowed(data))
        };
        let mut object = match object {
            Ok(object) => object,
            Err(error) => {
                self.build_log.extend_from_slice(format!("{error}\n").as_bytes());
                return false;
            }
        };
        if data_kind == kind::SPIRV
            && let Some(normalized) = crate::spirv::normalize_embedded_marker(&object)
        {
            object = Cow::Owned(normalized);
        }
        if !add_code_obj_data(&self.link_input, &object, name, data_kind) {
            return false;
        }
        self.spirv |= data_kind == kind::SPIRV;
        true
    }

    /// `AddLinkerFile`: the file's contents, named `LinkerProgram`; false when it cannot be read.
    pub fn add_file(&mut self, path: &Path, t: hipJitInputType) -> bool {
        match std::fs::read(path) {
            Ok(data) => self.add_impl(&data, t, "LinkerProgram"),
            Err(_) => false,
        }
    }

    /// `AddLinkerData`.
    pub fn add_data(&mut self, data: &[u8], name: &str, t: hipJitInputType) -> bool {
        self.add_impl(data, t, name)
    }

    /// `getLinkOptions`: `-O<level>`, then the IR-to-ISA options.
    fn link_options(&self) -> Vec<String> {
        let mut res = vec![format!("-O{}", self.args.optimization_level)];
        if !self.args.linker_ir2isa_args.is_null() {
            for k in 0..self.args.linker_ir2isa_args_count as usize {
                // SAFETY: the option list holds as many C strings as its count says, as hipLinkCreate's caller
                // passes them.
                let s = unsafe { *self.args.linker_ir2isa_args.add(k) };
                if !s.is_null() {
                    // SAFETY: a C string.
                    res.push(unsafe { CStr::from_ptr(s) }.to_string_lossy().into_owned());
                }
            }
        }
        res
    }

    /// Links the submitted inputs without modifying them. Successful results stay live until the state is destroyed.
    pub fn complete(&mut self) -> Option<&[u8]> {
        self.build_log.clear();
        if !self.find_isa() {
            return None;
        }
        let translated;
        let link_input = if self.spirv {
            // Every module translated and linked: AMD's runtime keeps only the first one comgr translates, losing
            // the code of the others (a deliberate deviation).
            let modules = convert_spirv_to_bc(&self.link_input, &self.isa, &[], &mut self.build_log)?;
            translated = DataSet::new(self.c)?;
            for bc in modules {
                if !add_code_obj_data(&translated, &bc, "LLVMBitcodeFromSPIRV.bc", kind::BC) {
                    return None;
                }
            }
            &translated
        } else {
            &self.link_input
        };
        let bc = link_llvm_bitcode(link_input, &self.isa, &[], &mut self.build_log)?;
        let exec_input = DataSet::new(self.c)?;
        if !add_code_obj_data(&exec_input, &bc, "LLVMBitcode.bc", kind::BC) {
            return None;
        }
        let executable =
            create_executable(&exec_input, &self.isa, &self.link_options(), &mut self.build_log, self.spirv)?;
        if self.executables.last().is_none_or(|previous| previous.as_ref() != executable.as_slice()) {
            self.executables.push(executable.into_boxed_slice());
        }
        self.executables.last().map(Box::as_ref)
    }
}

/// `HIPRTC_USE_RUNTIME_UNBUNDLER` (rocclr flag, false by default).
fn runtime_unbundler() -> bool {
    crate::flag_bool("HIPRTC_USE_RUNTIME_UNBUNDLER", false)
}

/// Selects bitcode for `isa` from a plain or compressed Clang bundle. Standalone bitcode passes through.
pub fn unbundle_bitcode<'a>(data: &'a [u8], isa: &str) -> zlocm_loader::Result<Cow<'a, [u8]>> {
    if !check_if_bundled(data) {
        return Ok(Cow::Borrowed(data));
    }
    select_image(data, isa, &|id, head| is_code_object_compatible_with_device(id, isa, generic_version(head)))
        .map(Cow::Owned)
}

pub(crate) fn unbundle_spirv(data: &[u8]) -> zlocm_loader::Result<Vec<u8>> {
    select_image(data, SPIRV_BUNDLE_ENTRY_ID, &|id, _| {
        matches!(hip_triple(id), Some("spirv64-amd-amdhsa-unknown-amdgcnspirv" | "spirv64-amd-amdhsa--amdgcnspirv"))
    })
}

fn select_image(data: &[u8], target: &str, keep: &dyn Fn(&str, &[u8]) -> bool) -> zlocm_loader::Result<Vec<u8>> {
    let (entries, _) = bundle::parse_matching(data, &|id, head| !head.is_empty() && keep(id, head))?;
    entries
        .into_iter()
        .next()
        .map(|entry| entry.data)
        .ok_or_else(|| Error::Unsupported(format!("Clang bundle contains no device image for {target}")))
}

/// The generic version of an AMD GPU code object (`getGenericVersion`): from `e_flags` of a code object of ABI
/// version 6, 0 otherwise.
fn generic_version(image: &[u8]) -> u32 {
    const ELFABIVERSION_AMDGPU_HSA_V6: u8 = 4;
    if zlocm_loader::amdgpu_mach(image).is_none() || image[8] != ELFABIVERSION_AMDGPU_HSA_V6 {
        return 0;
    }
    image.get(48..52).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap_or_default()) >> 24)
}

/// A processor and its sramecc and xnack settings (`getTargetIDValue`): `' '` when unspecified; `None` when
/// malformed.
fn target_id(input: &str) -> Option<(&str, char, char)> {
    let (processor, mut rest) = input.find(':').map_or((input, ""), |p| (&input[..p], &input[p..]));
    let mut feature = |name: &str| -> Option<char> {
        match rest.strip_prefix(name) {
            Some(r) => {
                let v = r.chars().next().unwrap_or(' ');
                rest = r.get(1..).unwrap_or("");
                matches!(v, '+' | '-').then_some(v)
            }
            None => Some(' '),
        }
    };
    let sramecc = feature(":sramecc")?;
    let xnack = feature(":xnack")?;
    rest.is_empty().then_some((processor, sramecc, xnack))
}

/// `isCodeObjectCompatibleWithDevice`: a bundle entry id (`hip-amdgcn-amd-amdhsa--gfx950`) against the device's ISA
/// (`amdgcn-amd-amdhsa--gfx950:sramecc+:xnack-`).
fn is_code_object_compatible_with_device(co: &str, agent: &str, generic: u32) -> bool {
    if co == agent {
        return true;
    }
    let Some(co) = hip_triple(co) else { return false };
    let Some(co) = co.strip_prefix("amdgcn-amd-amdhsa-") else { return false };
    // The target triple can have an empty environment field. Older bundles also use a single separator.
    let co = co.strip_prefix('-').or_else(|| co.strip_prefix("unknown-")).unwrap_or(co);
    let Some((co_proc, co_sramecc, co_xnack)) = target_id(co) else { return false };
    let Some(agent) = agent.strip_prefix("amdgcn-amd-amdhsa--") else { return false };
    let Some((agent_proc, sramecc, xnack)) = target_id(agent) else { return false };
    let processor_ok = if generic >= 1 { generic_target(agent_proc) == Some(co_proc) } else { agent_proc == co_proc };
    processor_ok && (co_sramecc == ' ' || co_sramecc == sramecc) && (co_xnack == ' ' || co_xnack == xnack)
}

fn hip_triple(id: &str) -> Option<&str> {
    id.strip_prefix("hipv4-").or_else(|| id.strip_prefix("hip-"))
}

/// The generic target a processor's code objects may be built for (`GenericTargetMapping`).
fn generic_target(processor: &str) -> Option<&'static str> {
    Some(match processor {
        "gfx900" | "gfx902" | "gfx904" | "gfx906" | "gfx909" | "gfx90c" => "gfx9-generic",
        "gfx942" | "gfx950" => "gfx9-4-generic",
        "gfx1010" | "gfx1011" | "gfx1012" | "gfx1013" => "gfx10-1-generic",
        "gfx1030" | "gfx1031" | "gfx1032" | "gfx1033" | "gfx1034" | "gfx1035" | "gfx1036" => "gfx10-3-generic",
        "gfx1100" | "gfx1101" | "gfx1102" | "gfx1103" | "gfx1150" | "gfx1151" => "gfx11-generic",
        "gfx1200" | "gfx1201" => "gfx12-generic",
        _ => return None,
    })
}
