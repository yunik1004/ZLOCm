//! zlocm-dnn's port of composable_kernel's convolution instances (`kernels/conv_ck.cu`) against composable_kernel's
//! own code: for the instance MIOpen's grouped CK solvers select on a problem (`zlocm_dnn::ck_select`), its HIP
//! source from ROCm 7.2.4's composable_kernel headers (zlocm-cli's `CK`) compiled for gfx950 by zlocm's hipRTC with
//! ROCm 7.2.4's code object manager (`COMGR`, `HIP_RUNTIME`), as composable_kernel's library builds it, and run
//! through zlocm's HIP runtime on the same inputs; the outputs agree bit for bit.
//!
//! The device operation's host code (`MakeArgument`, `Invoker::Run`, what MIOpen's invoker calls) is compiled for
//! the device too and run there in one thread (`tests/data/ck/`): it records the kernels it launches with their
//! arguments, which the test then launches from a second code object holding the kernels. Fails without a CUDA
//! device, a C compiler (for the compiler's own headers) or the packages.

#[path = "common/ck_origins.rs"]
mod ck_origins;
#[path = "common/conv_ref.rs"]
mod conv_ref;
#[path = "common/conv_solve.rs"]
mod conv_solve;
#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dnn.rs"]
mod dnn;
#[path = "common/num.rs"]
mod num;
#[path = "common/require.rs"]
mod require;

use conv_ref::*;
use conv_solve::*;
use dnn::*;
use std::collections::HashMap;
use std::ffi::{CString, c_void};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::{Arc, Mutex, OnceLock};
use zlocm_dnn::ck_select::Sums;
use zlocm_dnn::*;

/// A handle, the model files the system database's (as `dnn_conv_ck.rs`), set before the binary's first MIOpen
/// call.
fn ck_handle() -> Option<miopenHandle_t> {
    static ENV: std::sync::Once = std::sync::Once::new();
    ENV.call_once(|| {
        let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/data/miopen");
        // SAFETY: every test of the binary waits here until the variables are set, before any reads them.
        unsafe {
            std::env::set_var("MIOPEN_SYSTEM_DB_PATH", data);
            std::env::set_var("ZLOCM_ARCH", "gfx950");
        }
    });
    handle()
}

/// The composable_kernel include directory, with ROCm's code object manager and hipRTC headers loaded for zlocm's
/// hipRTC (by soname, as `common/rocm.rs` does), and the C++ compiler's own headers' directory (comgr has the
/// standard library's but not these).
fn toolchain() -> &'static (PathBuf, String) {
    static ONCE: OnceLock<(PathBuf, String)> = OnceLock::new();
    ONCE.get_or_init(|| {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("rocm-7.2.4");
        std::fs::create_dir_all(&dir).unwrap();
        for pkg in [&zlocm_cli::COMGR, &zlocm_cli::HIP_RUNTIME, &zlocm_cli::CK] {
            if let Err(e) = zlocm_cli::rocm_package(pkg, &dir) {
                require::missing(pkg.what, &e);
            }
        }
        for name in ["libamd_comgr.so.3", "libhiprtc-builtins.so.7"] {
            const RTLD_NOW: i32 = 2;
            const RTLD_GLOBAL: i32 = 0x100;
            // SAFETY: ROCm's libraries, never unloaded.
            let lib = unsafe { libloading::os::unix::Library::open(Some(dir.join(name)), RTLD_NOW | RTLD_GLOBAL) };
            std::mem::forget(lib.unwrap_or_else(|e| panic!("{name}: {e}")));
        }
        let cc = std::env::var("CC").unwrap_or_else(|_| "cc".into());
        let out = std::process::Command::new(&cc).arg("-print-file-name=include").output();
        let builtin = match out {
            Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).trim().to_string(),
            r => require::missing(&format!("a C compiler for its own headers ({r:?})"), "cc on PATH, or CC"),
        };
        (dir.join("ck/include"), builtin)
    })
}

/// composable_kernel's options for its gfx950 instances (its CMake files): C++20, the XDL instances and gfx950's
/// types, and its code generation options (that comgr takes).
const CK_OPTIONS: &[&str] = &[
    "--offload-arch=gfx950",
    "-std=c++20",
    "-DCK_USE_XDL",
    "-DCK_USE_GFX94",
    "-DCK_USE_OCP_FP8",
    "-DCK_USE_NATIVE_MX_SUPPORT",
    "-DCK_GFX950_SUPPORT",
    "-DCK_TILE_USE_WMMA=0",
    "-mllvm",
    "--lsr-drop-solution=1",
    "-mllvm",
    "-enable-post-misched=0",
    "-mllvm",
    "-amdgpu-early-inline-all=true",
    "-mllvm",
    "-amdgpu-function-calls=false",
    "-fno-offload-uniform-block",
];

/// `source` compiled by zlocm's hipRTC, with `extra` options: the code object.
fn compile(source: &str, extra: &[&str]) -> Vec<u8> {
    use zlocm_rtc::hiprtc::*;
    let (ck, builtin) = toolchain();
    let shims = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/data/ck");
    let mut options: Vec<String> = CK_OPTIONS.iter().chain(extra).map(|o| o.to_string()).collect();
    options.extend([format!("-I{shims}"), format!("-I{}", ck.display()), "-isystem".into(), builtin.clone()]);
    let options: Vec<CString> = options.into_iter().map(|o| CString::new(o).unwrap()).collect();
    let pointers: Vec<_> = options.iter().map(|o| o.as_ptr()).collect();
    let (src, name) = (CString::new(source).unwrap(), c"instance.hip");
    let mut prog = null_mut();
    // SAFETY: C strings that outlive the program, no headers.
    assert_eq!(unsafe { hiprtcCreateProgram(&mut prog, src.as_ptr(), name.as_ptr(), 0, null_mut(), null_mut()) }, 0);
    // SAFETY: the program and its options.
    let r = unsafe { hiprtcCompileProgram(prog, pointers.len() as i32, pointers.as_ptr()) };
    let mut size = 0;
    if r != 0 {
        // SAFETY: the program; a buffer of the log's size.
        assert_eq!(unsafe { hiprtcGetProgramLogSize(prog, &mut size) }, 0);
        let mut log = vec![0u8; size];
        assert_eq!(unsafe { hiprtcGetProgramLog(prog, log.as_mut_ptr().cast()) }, 0);
        panic!("hipRTC {r}:\n{}\n{source}", String::from_utf8_lossy(&log));
    }
    // SAFETY: the program; a buffer of the code's size.
    assert_eq!(unsafe { hiprtcGetCodeSize(prog, &mut size) }, 0);
    let mut code = vec![0u8; size];
    assert_eq!(unsafe { hiprtcGetCode(prog, code.as_mut_ptr().cast()) }, 0);
    assert_eq!(unsafe { hiprtcDestroyProgram(&mut prog) }, 0);
    code
}

/// An instance compiled: the setup kernel's code object and the kernels', loaded.
struct Instance {
    setup: Vec<u8>,
    setup_module: zlocm_hip_sys::hipModule_t,
    kernels: zlocm_hip_sys::hipModule_t,
}

// SAFETY: modules are process-wide handles HIP takes from any thread.
unsafe impl Send for Instance {}
unsafe impl Sync for Instance {}

fn hip(r: zlocm_hip_sys::hipError_t, what: &str) {
    assert_eq!(r, 0, "{what}");
}

fn load(code: &[u8]) -> zlocm_hip_sys::hipModule_t {
    let mut m = null_mut();
    // SAFETY: a code object that outlives the call.
    hip(unsafe { amdhip64::hipModuleLoadData(&mut m, code.as_ptr().cast()) }, "hipModuleLoadData");
    m
}

fn function(m: zlocm_hip_sys::hipModule_t, name: &str) -> zlocm_hip_sys::hipFunction_t {
    let mut f = null_mut();
    let c = CString::new(name).unwrap();
    // SAFETY: a loaded module and a C string.
    hip(unsafe { amdhip64::hipModuleGetFunction(&mut f, m, c.as_ptr()) }, name);
    f
}

/// The instances compiled, by factory, position and direction.
type Compiled = HashMap<(usize, usize, usize), Arc<Instance>>;

/// Factory `f`'s instance at `pos` compiled for direction `dir` (0 forward, 1 backward data, 2 backward weights, 3
/// backward weights with D tensors) and `nd` spatial dimensions, once per process.
fn instance(f: usize, pos: usize, dir: usize, nd: usize) -> Arc<Instance> {
    static DONE: OnceLock<Mutex<Compiled>> = OnceLock::new();
    let done = DONE.get_or_init(Default::default);
    if let Some(i) = done.lock().unwrap().get(&(f, pos, dir)) {
        return i.clone();
    }
    let (t, at) = ck_origins::FACTORIES[f][pos];
    let (headers, ty) = ck_origins::TYPES[t as usize];
    let includes: String = headers.lines().map(|h| format!("#include \"{h}\"\n")).collect();
    let source = format!(
        "#include \"zlocm_ck_begin.hpp\"\n{includes}#include \"zlocm_ck_end.hpp\"\n\
         namespace ck::tensor_operation::device::instance {{\nusing ZlocmCkOp = {};\n}}\n\
         #define ZLOCM_CK_ND {nd}\n#define ZLOCM_CK_DIR {dir}\n#include \"zlocm_ck_run.hpp\"\n",
        ty.replace("{}", &at.to_string())
    );
    let (setup, kernels) = std::thread::scope(|s| {
        let setup = s.spawn(|| compile(&source, &["-DZLOCM_CK_SETUP"]));
        let kernels = compile(&source, &[]);
        (setup.join().unwrap(), kernels)
    });
    let i = Arc::new(Instance { setup_module: load(&setup), kernels: load(&kernels), setup });
    done.lock().unwrap().insert((f, pos, dir), i.clone());
    i
}

/// `ZlocmCkProblem` (`tests/data/ck/zlocm_ck_run.hpp`).
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Problem {
    a: u64,
    b: u64,
    e: u64,
    workspace: u64,
    split_k: i32,
    al: [i32; 6],
    as_: [i32; 6],
    bl: [i32; 6],
    bs: [i32; 6],
    el: [i32; 6],
    es: [i32; 6],
    stride: [i32; 3],
    dil: [i32; 3],
    lpad: [i32; 3],
    rpad: [i32; 3],
}

/// An image tensor's (`l`: lengths in NCHW order) lengths and strides as MIOpen's CK solvers pass them (`CKArgs`): G,
/// N, channels per group, the spatial lengths, with packed NHWC strides, G's the channels per group.
fn ck_dims(l: &[usize], g: usize) -> ([i32; 6], [i32; 6]) {
    let st = nhwc_strides(l);
    let ch = l[1] / g;
    let (mut lens, mut strides) = ([0; 6], [0; 6]);
    let gl: Vec<usize> = [g, l[0], ch].into_iter().chain(l[2..].iter().copied()).collect();
    let gs: Vec<usize> = [ch * st[1], st[0], st[1]].into_iter().chain(st[2..].iter().copied()).collect();
    for i in 0..gl.len() {
        (lens[i], strides[i]) = (gl[i] as i32, gs[i] as i32);
    }
    (lens, strides)
}

/// The problem's weights: K, C per group, the filter; G's stride K per group's.
fn ck_wdims(wl: &[usize], g: usize) -> ([i32; 6], [i32; 6]) {
    let st = nhwc_strides(wl);
    let (mut lens, mut strides) = ([0; 6], [0; 6]);
    let gl: Vec<usize> = [g, wl[0] / g, wl[1]].into_iter().chain(wl[2..].iter().copied()).collect();
    let gs: Vec<usize> = [wl[0] / g * st[0], st[0], st[1]].into_iter().chain(st[2..].iter().copied()).collect();
    for i in 0..gl.len() {
        (lens[i], strides[i]) = (gl[i] as i32, gs[i] as i32);
    }
    (lens, strides)
}

/// What the setup kernel recorded: each launch (kernel name, grid, block, LDS bytes, arguments) and memset.
enum Call {
    Launch(String, [u32; 7], Vec<u8>),
    Memset(u64, u64, i32),
}

/// Runs the instance's host code on `p`: its calls.
fn setup(i: &Instance, p: &Problem) -> Vec<Call> {
    let image = zlocm_loader::kernel::image(&i.setup).unwrap();
    let anchor = image.symbols.iter().find(|s| s.0 == "_ZN8zlocm_ckL6anchorE").expect("anchor").1;
    const LOG: usize = 1 << 20;
    let (pd, log) = (dev(std::slice::from_ref(p)), zeros::<u8>(LOG));
    let f = function(i.setup_module, "zlocm_ck_setup");
    let (mut pa, mut la) = (pd, log);
    let mut params = [&mut pa as *mut _ as *mut c_void, &mut la as *mut _ as *mut c_void];
    // SAFETY: the setup kernel's two pointer arguments.
    let r =
        unsafe { amdhip64::hipModuleLaunchKernel(f, 1, 1, 1, 1, 1, 1, 0, null_mut(), params.as_mut_ptr(), null_mut()) };
    hip(r, "setup launch");
    // SAFETY: no arguments.
    hip(unsafe { amdhip64::hipDeviceSynchronize() }, "setup");
    let log = host::<u8>(log, LOG);
    free(pd);
    let (u32_at, u64_at) = (
        |o: usize| u32::from_le_bytes(log[o..o + 4].try_into().unwrap()),
        |o: usize| u64::from_le_bytes(log[o..o + 8].try_into().unwrap()),
    );
    let mut calls = Vec::new();
    let mut o = 0;
    loop {
        let (tag, size) = (u32_at(o), u32_at(o + 4) as usize);
        let (a, b) = (u64_at(o + 8), u64_at(o + 16));
        let v: [u32; 7] = std::array::from_fn(|j| u32_at(o + 24 + 4 * j));
        match tag {
            0 => break,
            1 => {
                let at = anchor.wrapping_add(a);
                let name = image.symbols.iter().find(|s| s.1 == at && s.0 != "_ZN8zlocm_ckL6anchorE");
                let name = name.unwrap_or_else(|| panic!("no kernel at {at:#x}")).0.clone();
                calls.push(Call::Launch(name, v, log[o + 64..o + 64 + size].to_vec()));
            }
            2 => calls.push(Call::Memset(a, b, v[0] as i32)),
            t => panic!("log tag {t} at {o}"),
        }
        o = (o + 64 + size).div_ceil(16) * 16;
    }
    calls
}

/// Makes the calls, the launches from the kernels' code object.
fn replay(i: &Instance, calls: &[Call]) {
    for c in calls {
        match c {
            Call::Memset(p, n, v) => {
                // SAFETY: device memory the problem owns.
                hip(unsafe { amdhip64::hipMemset(*p as *mut c_void, *v, *n as usize) }, "memset");
            }
            Call::Launch(name, d, args) => {
                let f = function(i.kernels, name);
                let (mut args, mut size) = (args.clone(), args.len());
                // HIP_LAUNCH_PARAM_BUFFER_POINTER, the buffer, HIP_LAUNCH_PARAM_BUFFER_SIZE, its size, the end.
                let mut extra = [
                    std::ptr::without_provenance_mut::<c_void>(1),
                    args.as_mut_ptr().cast(),
                    std::ptr::without_provenance_mut::<c_void>(2),
                    &mut size as *mut usize as *mut c_void,
                    std::ptr::without_provenance_mut::<c_void>(3),
                ];
                // SAFETY: the kernel's arguments as its host code laid them out.
                let r = unsafe {
                    amdhip64::hipModuleLaunchKernel(
                        f,
                        d[0],
                        d[1],
                        d[2],
                        d[3],
                        d[4],
                        d[5],
                        d[6],
                        null_mut(),
                        null_mut(),
                        extra.as_mut_ptr(),
                    )
                };
                hip(r, name);
            }
        }
    }
    // SAFETY: no arguments.
    hip(unsafe { amdhip64::hipDeviceSynchronize() }, "kernels");
}

/// Runs solver `id` in direction `dir` (0 forward, 1 backward data, 2 backward weights) on an NHWC problem with
/// Immediate, and the instance it selects from composable_kernel's code on the same inputs; asserts the outputs'
/// bits agree. Returns the selection.
fn check(h: miopenHandle_t, s: &Shape, t: T, dir: usize, id: u64) -> Sums {
    let nd = s.input.len();
    let (xl, wl, yl) = (s.xl(), s.wl(), s.yl());
    let rnd = |n: usize, seed: u32| {
        let v = num::values_f32(n, seed);
        v.into_iter().map(|x| if t == T::I8 { x.round() } else { t.round(x) }).collect::<Vec<_>>()
    };
    let (xs, wst, ys) = (nhwc_strides(&xl), nhwc_strides(&wl), nhwc_strides(&yl));
    let (xd, wd, yd) = (strided(t.miopen(), &xl, &xs), strided(t.miopen(), &wl, &wst), strided(t.miopen(), &yl, &ys));
    let c = conv_desc(s);
    let sums = match dir {
        0 => zlocm_dnn::ck_select::sums(0, xd, wd, yd, c, id, 1.0, 0.0),
        1 => zlocm_dnn::ck_select::sums(1, yd, wd, xd, c, id, 1.0, 0.0),
        _ => zlocm_dnn::ck_select::sums(2, yd, wd, xd, c, id, 1.0, 0.0),
    }
    .unwrap_or_else(|| panic!("solver {id} {t:?} {dir}: no instance"));
    let (f, pos) = sums.at.unwrap_or_else(|| panic!("solver {id} {t:?} {dir}: no grouped instance"));
    let mut ws = 0;
    ok(unsafe {
        match dir {
            0 => miopenConvolutionForwardGetSolutionWorkspaceSize(h, wd, xd, c, yd, id, &mut ws),
            1 => miopenConvolutionBackwardDataGetSolutionWorkspaceSize(h, yd, wd, c, xd, id, &mut ws),
            _ => miopenConvolutionBackwardWeightsGetSolutionWorkspaceSize(h, yd, xd, c, wd, id, &mut ws),
        }
    });
    // The same packed NHWC values for both: x, w, dy, and the output's old contents for MIOpen.
    let (x, w, dy) = (rnd(numel(&xl), 3 + dir as u32), rnd(numel(&wl), 5), rnd(numel(&yl), 11));
    let out_l = [&yl, &xl, &wl][dir];
    let old = t.upload(&rnd(numel(out_l), 17));
    let (xp, wp, yp) = (t.upload(&x), t.upload(&w), t.upload(&dy));
    let wsp = if ws > 0 { zeros::<u8>(ws) } else { null_mut() };
    ok(unsafe {
        match dir {
            0 => miopenConvolutionForwardImmediate(h, wd, wp, xd, xp, c, yd, old, wsp, ws, id),
            1 => miopenConvolutionBackwardDataImmediate(h, yd, yp, wd, wp, c, xd, old, wsp, ws, id),
            _ => miopenConvolutionBackwardWeightsImmediate(h, yd, yp, xd, xp, c, wd, old, wsp, ws, id),
        }
    });
    let port = t.download(old, numel(out_l));

    // composable_kernel's: its output zeroed (MIOpen's `ZeroOutputs` for backward; forward stores every element).
    let id_str = sums.id.unwrap();
    let kind = if dir == 2 && id_str.contains("MultipleD") { 3 } else { dir };
    let inst = instance(f, pos, kind, nd);
    let e = zeros::<u8>(numel(out_l) * 4);
    let wsa = if ws > 0 { zeros::<u8>(ws) } else { null_mut() };
    let (xdims, wdims, ydims) = (ck_dims(&xl, s.g), ck_wdims(&wl, s.g), ck_dims(&yl, s.g));
    let ((a, (al, as_)), (b, (bl, bs)), (el, es)) = match dir {
        0 => ((xp, xdims), (wp, wdims), ydims),
        1 => ((yp, ydims), (wp, wdims), xdims),
        _ => ((xp, xdims), (yp, ydims), wdims),
    };
    let mut p = Problem {
        a: a as u64,
        b: b as u64,
        e: e as u64,
        workspace: wsa as u64,
        split_k: sums.kb as i32,
        al,
        as_,
        bl,
        bs,
        el,
        es,
        ..Default::default()
    };
    for d in 0..nd {
        let (o, f) = (s.out()[d], s.kernel[d]);
        p.stride[d] = if o == 1 { 1 } else { s.stride[d] as i32 };
        p.dil[d] = if f == 1 { 1 } else { s.dil[d] as i32 };
        p.lpad[d] = s.pad[d] as i32;
        let span = 1 + (f - 1) * s.dil[d] + (o - 1) * s.stride[d];
        p.rpad[d] = span.saturating_sub(s.pad[d] + s.input[d]) as i32;
    }
    replay(&inst, &setup(&inst, &p));
    let amd = t.download(e, numel(out_l));
    let bits = |v: &[f32]| v.iter().map(|f| f.to_bits()).collect::<Vec<_>>();
    if bits(&port) != bits(&amd) {
        let n = (0..port.len()).filter(|&i| port[i].to_bits() != amd[i].to_bits()).count();
        let bad = (0..port.len()).find(|&i| port[i].to_bits() != amd[i].to_bits()).unwrap();
        panic!(
            "solver {id} {t:?} {dir} {sums:?}: the port and composable_kernel differ at {n} of {} elements, first at \
             {bad}: {} against {}",
            port.len(),
            port[bad],
            amd[bad]
        );
    }
    for q in [xp, wp, yp, old, e] {
        free(q);
    }
    for q in [wsp, wsa] {
        if !q.is_null() {
            free(q);
        }
    }
    sums
}

/// The instances the port mirrors, each on a problem the 2- and 3-dimensional grouped solvers (137, 155, 156, 138)
/// select it for: the generic forward, backward-data and backward-weights instances (vectors of 1), a forward
/// instance for odd C, 16 x 16 MFMA forward instances (grouped, and V3 in 2 and 3 dimensions), backward weights split
/// K 2 ways (one-stage, added in the data type; two-stage, in float). Split-K stays at 2: with three batches or more
/// the atomic adds meet in the order the work-groups arrive, which varies from run to run.
#[test]
fn instances() {
    let Some(h) = ck_handle() else { return };
    // The instance's type string holds each of `want`'s parts; the split-K, `kb`.
    for (s, t, dir, want, kb) in [
        (
            shape(1, 3, 5, 1, &[5, 5], &[3, 3], 1, 1, 1),
            T::F32,
            0,
            "FwdMultipleABD_Xdl_CShuffle<|Default, 32, 32, 2, 2, 1, 1, 1, 1, 1, 1>",
            1,
        ),
        (shape(2, 3, 8, 1, &[9, 8], &[3, 3], 1, 1, 1), T::F32, 0, "FwdMultipleABD_Xdl_CShuffle<|OddC", 1),
        (shape(2, 3, 5, 1, &[7, 7], &[3, 3], 1, 1, 1), T::F32, 1, "BwdData|Default, 32, 32, 2, 2, 1, 1, 1, 1>", 1),
        (shape(1, 3, 5, 1, &[4, 4], &[3, 3], 1, 1, 1), T::F32, 2, "BwdWeight_Xdl|4, 2, 2, 1, 4, 1, 4, 1, 1, 1>", 1),
        (shape(1, 8, 3, 1, &[4, 4], &[3, 3], 1, 1, 1), T::F32, 2, "BwdWeight_Xdl", 2),
        (shape(4, 32, 32, 32, &[8, 8], &[3, 3], 1, 1, 1), T::BF16, 0, "CShuffle<|Default, 16, 16,", 1),
        (shape(2, 64, 64, 1, &[14, 14], &[3, 3], 1, 1, 1), T::F16, 0, "_V3<|, 16, 16,", 1),
        (shape(2, 16, 32, 1, &[3, 6, 6], &[3, 3, 3], 1, 1, 1), T::F16, 0, "_V3<|, 16, 16,", 1),
        (shape(1, 3, 5, 1, &[4, 4], &[3, 3], 1, 1, 1), T::F16, 2, "TwoStage", 2),
    ] {
        let id = if s.input.len() == 3 { [138, 141, 140][dir] } else { [137, 155, 156][dir] };
        let got = check(h, &s, t, dir, id);
        let name = got.id.unwrap();
        assert!(want.split('|').all(|w| name.contains(w)) && got.kb == kb, "{want} {kb}: {got:?}");
    }
    ok(unsafe { miopenDestroy(h) });
}
