//! zlocm-dnn (`env`): MIOpen's environment variables, each read once per process, so every case runs this binary
//! again (`scenario`, named by `ZLOCM_DNN_ENV_SCENARIO`) with its variables and checks what it printed and returned:
//! API call logging (`MIOPEN_ENABLE_LOGGING`) with descriptors as MIOpen prints them, the logging prefix options,
//! levels and quieting, MIOpenDriver commands (`MIOPEN_ENABLE_LOGGING_CMD`), `MIOpen Error` lines, the convolution
//! switches (`MIOPEN_DEBUG_CONV_*`, `MIOPEN_DEBUG_FIND_ONLY_SOLVER`, `MIOPEN_DEBUG_COMPILE_ONLY`) and the numerics
//! checks (`MIOPEN_CHECK_NUMERICS`, `MIOPEN_DUMP_TENSOR_PATH`), the softmax solvers' switches
//! (`MIOPEN_DEBUG_OCL_SOFTMAX`, `MIOPEN_DEBUG_ATTN_SOFTMAX`) in find 2.0 and the softmax API. The cases running convolutions skip without a GPU.

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dnn.rs"]
mod dnn;
#[path = "common/num.rs"]
mod num;
#[path = "common/process.rs"]
mod process;

use dnn::*;
use std::ffi::c_void;
use std::process::Command;
use std::ptr::null_mut;
use zlocm_dnn::*;

const SCENARIO: &str = "ZLOCM_DNN_ENV_SCENARIO";

/// Every MIOpen variable a scenario may see, cleared for each run so the caller's environment does not leak in.
const VARS: &[&str] = &[
    "MIOPEN_ENABLE_LOGGING",
    "MIOPEN_ENABLE_LOGGING_CMD",
    "MIOPEN_ENABLE_LOGGING_MPMT",
    "MIOPEN_ENABLE_LOGGING_ELAPSED_TIME",
    "MIOPEN_ENABLE_LOGGING_DATE_TIME",
    "MIOPEN_LOG_LEVEL",
    "MIOPEN_DEBUG_LOGGING_QUIETING_DISABLE",
    "MIOPEN_CHECK_NUMERICS",
    "MIOPEN_DUMP_TENSOR_PATH",
    "MIOPEN_DEBUG_FIND_ONLY_SOLVER",
    "MIOPEN_DEBUG_COMPILE_ONLY",
    "MIOPEN_FIND_MODE",
    "MIOPEN_DEBUG_OCL_SOFTMAX",
    "MIOPEN_DEBUG_ATTN_SOFTMAX",
];

/// This binary's `scenario` test run with `name` and `vars`: whether it passed, and what it printed.
fn spawn(name: &str, vars: &[(&str, &str)]) -> String {
    let mut cmd = Command::new(std::env::current_exe().unwrap());
    cmd.args(["scenario", "--exact", "--nocapture", "--test-threads", "1"]).env(SCENARIO, name);
    for v in VARS {
        cmd.env_remove(v);
    }
    for (k, v) in vars {
        cmd.env(k, v);
    }
    let (ok, out) = process::output(name, cmd);
    print!("{out}");
    assert!(ok, "scenario {name} failed (its output above)");
    out
}

/// The scenario this process runs, the variables set by `spawn`; nothing when run by the harness directly.
#[test]
fn scenario() {
    match std::env::var(SCENARIO).as_deref() {
        Ok("descriptors") => descriptors(),
        Ok("null") => null(),
        Ok("conv") => conv(),
        Ok("conv_status") => conv_status(),
        Ok("numerics") => numerics(),
        Ok("numerics_strided") => numerics_strided(),
        Ok("softmax") => softmax(),
        Ok(s) => panic!("no scenario {s}"),
        Err(_) => {}
    }
}

fn descriptors() {
    let t = tensor(miopenDataType_t::miopenFloat, &[2, 3, 4, 5]);
    let mut c = null_mut();
    ok(unsafe { miopenCreateConvolutionDescriptor(&mut c) });
    ok(unsafe { miopenInitConvolutionDescriptor(c, miopenConvolutionMode_t::miopenConvolution, 1, 2, 1, 1, 1, 1) });
    let (mut dt, mut lens, mut strides) = (0, [0i32; 4], [0i32; 4]);
    ok(unsafe { miopenGetTensorDescriptor(t, &mut dt, lens.as_mut_ptr(), strides.as_mut_ptr()) });
    ok(unsafe { miopenDestroyConvolutionDescriptor(c) });
    ok(unsafe { miopenDestroyTensorDescriptor(t) });
}

fn null() {
    let t = tensor(miopenDataType_t::miopenFloat, &[1, 1, 1, 1]);
    assert_eq!(unsafe { miopenGetTensorDescriptorSize(t, null_mut()) }, miopenStatus_t::miopenStatusBadParm);
}

/// A 1x1x6x6 float convolution with a 1x1x3x3 filter, its descriptors and buffers (x of `x`).
struct Conv {
    h: miopenHandle_t,
    x: miopenTensorDescriptor_t,
    w: miopenTensorDescriptor_t,
    y: miopenTensorDescriptor_t,
    c: miopenConvolutionDescriptor_t,
    xp: *mut c_void,
    wp: *mut c_void,
    yp: *mut c_void,
}

fn setup(x: &[f32]) -> Option<Conv> {
    let h = handle()?;
    let mut c = null_mut();
    ok(unsafe { miopenCreateConvolutionDescriptor(&mut c) });
    ok(unsafe { miopenInitConvolutionDescriptor(c, miopenConvolutionMode_t::miopenConvolution, 0, 0, 1, 1, 1, 1) });
    let (xd, wd, yd) = (f32_tensor(&[1, 1, 6, 6]), f32_tensor(&[1, 1, 3, 3]), f32_tensor(&[1, 1, 4, 4]));
    Some(Conv { h, x: xd, w: wd, y: yd, c, xp: dev(x), wp: dev(&[1f32; 9]), yp: zeros::<f32>(16) })
}

/// Find, forward: the status and the algorithms found.
fn find(s: &Conv) -> (u32, Vec<u32>) {
    let mut perf = [miopenConvAlgoPerf_t::default(); 8];
    let mut got = 0;
    let st = unsafe {
        miopenFindConvolutionForwardAlgorithm(
            s.h,
            s.x,
            s.xp,
            s.w,
            s.wp,
            s.c,
            s.y,
            s.yp,
            8,
            &mut got,
            perf.as_mut_ptr(),
            null_mut(),
            0,
            false,
        )
    };
    (st, perf[..got.max(0) as usize].iter().map(|p| unsafe { p.__bindgen_anon_1.fwd_algo }).collect())
}

fn conv() {
    let Some(s) = setup(&[1.0; 36]) else { return };
    let (st, algos) = find(&s);
    ok(st);
    println!("algorithms {algos:?}");
    let (a, b) = (1f32, 0f32);
    ok(unsafe {
        miopenConvolutionForward(
            s.h,
            (&a as *const f32).cast(),
            s.x,
            s.xp,
            s.w,
            s.wp,
            s.c,
            algos[0],
            (&b as *const f32).cast(),
            s.y,
            s.yp,
            null_mut(),
            0,
        )
    });
}

fn conv_status() {
    let Some(s) = setup(&[1.0; 36]) else { return };
    let (st, algos) = find(&s);
    println!("status {st} algorithms {algos:?}");
}

fn numerics() {
    let mut x = [1f32; 36];
    x[7] = f32::NAN;
    let Some(s) = setup(&x) else { return };
    let (st, algos) = find(&s);
    ok(st);
    let (a, b) = (1f32, 0f32);
    let st = unsafe {
        miopenConvolutionForward(
            s.h,
            (&a as *const f32).cast(),
            s.x,
            s.xp,
            s.w,
            s.wp,
            s.c,
            algos[0],
            (&b as *const f32).cast(),
            s.y,
            s.yp,
            null_mut(),
            0,
        )
    };
    println!("status {st}");
}

/// A max pooling of a 4 by 4 input of twos with W stride 2 (its gaps NaN) into 2 by 2.
fn numerics_strided() {
    let Some(h) = handle() else { return };
    let mut x = [f32::NAN; 31];
    for r in 0..4 {
        for c in 0..4 {
            x[r * 8 + c * 2] = 2.0;
        }
    }
    let xd = strided(miopenDataType_t::miopenFloat, &[1, 1, 4, 4], &[32, 32, 8, 2]);
    let yd = tensor(miopenDataType_t::miopenFloat, &[1, 1, 2, 2]);
    let mut d = null_mut();
    ok(unsafe { miopenCreatePoolingDescriptor(&mut d) });
    ok(unsafe { miopenSet2dPoolingDescriptor(d, miopenPoolingMode_t::miopenPoolingMax, 2, 2, 0, 0, 2, 2) });
    let (xp, yp) = (dev(&x), zeros::<f32>(4));
    let (a, b) = (1f32, 0f32);
    let (a, b) = ((&a as *const f32).cast(), (&b as *const f32).cast());
    let st = unsafe { miopenPoolingForward(h, d, a, xd, xp, b, yd, yp, false, null_mut(), 0) };
    println!("status {st} y {:?}", host::<f32>(yp, 4));
}

/// Softmax with MIOpen's two solvers: the find 2.0 solutions of an INSTANCE forward problem `AttnSoftmax` takes
/// (and the solvers' runs), then the API's forward over instances and channels and its backward.
fn softmax() {
    use miopenSoftmaxAlgorithm_t::MIOPEN_SOFTMAX_ACCURATE;
    use miopenSoftmaxMode_t::{MIOPEN_SOFTMAX_MODE_CHANNEL, MIOPEN_SOFTMAX_MODE_INSTANCE};
    let Some(h) = handle() else { return };
    let lens = [2usize, 4, 8, 8];
    let n = lens.iter().product::<usize>();
    let xd = f32_tensor(&lens);
    let (xp, yp, dyp, dxp) = (dev(&data(n, 3)), zeros::<f32>(n), dev(&data(n, 4)), zeros::<f32>(n));
    let mut sd = null_mut();
    ok(unsafe { miopenCreateSoftmaxDescriptor(&mut sd) });
    ok(unsafe { miopenSetSoftmaxDescriptor(sd, 1.0, 0.0, MIOPEN_SOFTMAX_ACCURATE, MIOPEN_SOFTMAX_MODE_INSTANCE) });
    let mut p = null_mut();
    ok(unsafe { miopenCreateSoftmaxProblem(&mut p, sd, miopenProblemDirection_t::miopenProblemDirectionForward) });
    ok(unsafe { miopenSetProblemTensorDescriptor(p, miopenTensorArgumentId_t::miopenTensorSoftmaxX, xd) });
    ok(unsafe { miopenSetProblemTensorDescriptor(p, miopenTensorArgumentId_t::miopenTensorSoftmaxY, xd) });
    let mut sols = [null_mut(); 4];
    let mut got = 0;
    ok(unsafe { miopenFindSolutions(h, p, null_mut(), sols.as_mut_ptr(), &mut got, 4) });
    let mut found = Vec::new();
    for &sol in &sols[..got] {
        let (mut id, mut time) = (0u64, 0f32);
        ok(unsafe { miopenGetSolutionSolverId(sol, &mut id) });
        ok(unsafe { miopenGetSolutionTime(sol, &mut time) });
        let args = [
            miopenTensorArgument_t {
                id: miopenTensorArgumentId_t::miopenTensorSoftmaxX,
                descriptor: null_mut(),
                buffer: xp,
            },
            miopenTensorArgument_t {
                id: miopenTensorArgumentId_t::miopenTensorSoftmaxY,
                descriptor: null_mut(),
                buffer: yp,
            },
        ];
        ok(unsafe { miopenRunSolution(h, sol, 2, args.as_ptr(), null_mut(), 0) });
        found.push(format!("{id}@{time}"));
        ok(unsafe { miopenDestroySolution(sol) });
    }
    println!("\nsolutions {found:?}");
    let (a, b) = (1f32, 0f32);
    let (ap, bp) = ((&a as *const f32).cast(), (&b as *const f32).cast());
    for (name, mode) in [("instance", MIOPEN_SOFTMAX_MODE_INSTANCE), ("channel", MIOPEN_SOFTMAX_MODE_CHANNEL)] {
        let st = unsafe { miopenSoftmaxForward_V2(h, ap, xd, xp, bp, xd, yp, MIOPEN_SOFTMAX_ACCURATE, mode) };
        println!("\nforward {name} {st}");
    }
    let st = unsafe {
        miopenSoftmaxBackward_V2(
            h,
            ap,
            xd,
            yp,
            xd,
            dyp,
            bp,
            xd,
            dxp,
            MIOPEN_SOFTMAX_ACCURATE,
            MIOPEN_SOFTMAX_MODE_CHANNEL,
        )
    };
    println!("\nbackward {st}");
}

/// Whether a GPU and cuDNN are there (the child's scenarios using them return early otherwise).
fn gpu() -> bool {
    cuda::context() && zlocm_entry::open_nvidia("libcudnn.so.9").is_ok()
}

#[test]
fn function_calls_log_as_miopen() {
    let out = spawn("descriptors", &[("MIOPEN_ENABLE_LOGGING", "1")]);
    assert!(out.contains("MIOpen(HIP): miopenStatus_t miopenInitConvolutionDescriptor("), "{out}");
    assert!(out.contains("MIOpen(HIP): \tpad_h = 1\n"), "{out}");
    assert!(out.contains("MIOpen(HIP): \tpad_w = 2\n"), "{out}");
    assert!(out.contains("MIOpen(HIP): }\n"), "{out}");
    assert!(out.contains("MIOpen(HIP): \ttensorDesc = {2, 3, 4, 5}, {60, 20, 5, 1}, packed, \n"), "{out}");
    let quiet = spawn("descriptors", &[]);
    assert!(!quiet.contains("MIOpen(HIP)"), "{quiet}");
    // The level does not quiet the call log (only the program's `miopen::debug::LoggingQuiet` does).
    let low = spawn("descriptors", &[("MIOPEN_ENABLE_LOGGING", "1"), ("MIOPEN_LOG_LEVEL", "1")]);
    assert!(low.contains("MIOpen(HIP): }\n"), "{low}");
}

#[test]
fn logging_prefix_options() {
    let out = spawn(
        "descriptors",
        &[
            ("MIOPEN_ENABLE_LOGGING", "1"),
            ("MIOPEN_ENABLE_LOGGING_MPMT", "1"),
            ("MIOPEN_ENABLE_LOGGING_ELAPSED_TIME", "1"),
            ("MIOPEN_ENABLE_LOGGING_DATE_TIME", "1"),
        ],
    );
    let line = out.lines().find(|l| l.ends_with("}") && l.contains("MIOpen(HIP)")).unwrap_or_else(|| panic!("{out}"));
    // `<host> <tid> MIOpen(HIP) <ms> (<date>): }`
    let (head, rest) = line.split_once(" MIOpen(HIP)").unwrap();
    assert_eq!(head.split(' ').count(), 2, "{line}");
    let (ms, rest) = rest.trim_start().split_once(' ').unwrap();
    assert!(ms.parse::<f64>().is_ok() && ms.contains('.'), "{line}");
    assert!(rest.starts_with('(') && rest.ends_with("Z): }"), "{line}");
}

#[test]
fn errors_print_as_miopen_throws() {
    let out = spawn("null", &[]);
    let line = out.lines().find(|l| l.contains("MIOpen Error: ")).unwrap_or_else(|| panic!("{out}"));
    assert!(
        line.ends_with(
            ":/longer_pathname_so_that_rpms_can_support_packaging_the_debug_info_for_all_os_profiles/src/\
             rocm-libraries/projects/miopen/src/include/miopen/errors.hpp:125: Dereferencing nullptr"
        ),
        "{line}"
    );
}

#[test]
fn driver_commands_of_convolutions() {
    if !gpu() {
        return;
    }
    let out = spawn("conv", &[("MIOPEN_ENABLE_LOGGING_CMD", "1")]);
    let find = "MIOpen(HIP): Command [LogCmdFindConvolution] ./bin/MIOpenDriver conv -n 1 -c 1 -H 6 -W 6 -k 1 -y 3 \
                -x 3 -p 0 -q 0 -u 1 -v 1 -l 1 -j 1 -m conv -g 1 -F 1 -t 1\n";
    assert!(out.contains(find), "{out}");
    let run = "MIOpen(HIP): Command [LogCmdConvolution] ./bin/MIOpenDriver conv -n 1 -c 1 -H 6 -W 6 -k 1 -y 3 -x 3 \
               -p 0 -q 0 -u 1 -v 1 -l 1 -j 1 -m conv -g 1 -F 1 -t 1\n";
    assert!(out.contains(run), "{out}");
}

#[test]
fn convolution_switches() {
    if !gpu() {
        return;
    }
    let direct = miopenConvFwdAlgorithm_t::miopenConvolutionFwdAlgoDirect.to_string();
    let all = spawn("conv_status", &[]);
    assert!(all.contains("status 0 "), "{all}");
    // Only the naive direct solver: Find reports the direct class alone.
    let only = spawn("conv_status", &[("MIOPEN_DEBUG_FIND_ONLY_SOLVER", "ConvDirectNaiveConvFwd")]);
    assert!(only.contains(&format!("status 0 algorithms [{direct}]")), "{only}");
    let bad = spawn("conv_status", &[("MIOPEN_DEBUG_FIND_ONLY_SOLVER", "NoSuchSolver")]);
    assert!(bad.contains("Invalid value of MIOPEN_DEBUG_FIND_ONLY_SOLVER: NoSuchSolver"), "{bad}");
    assert!(bad.contains("status 3 "), "{bad}");
    // Every class off: nothing applies.
    let off = [
        ("MIOPEN_DEBUG_CONV_DIRECT", "0"),
        ("MIOPEN_DEBUG_CONV_GEMM", "0"),
        ("MIOPEN_DEBUG_CONV_FFT", "0"),
        ("MIOPEN_DEBUG_CONV_WINOGRAD", "0"),
        ("MIOPEN_DEBUG_CONV_IMPLICIT_GEMM", "0"),
    ];
    let none = spawn("conv_status", &off);
    assert!(none.contains("No suitable algorithm was found to execute the required convolution"), "{none}");
    assert!(none.contains("status 7 "), "{none}");
    // The direct class off: no direct result.
    let no_direct = spawn("conv_status", &[("MIOPEN_DEBUG_CONV_DIRECT", "0")]);
    let line =
        no_direct.lines().find_map(|l| l.split_once("status 0 algorithms ")).unwrap_or_else(|| panic!("{no_direct}"));
    assert!(!line.1.contains(&direct), "{no_direct}");
    let compile = spawn("conv_status", &[("MIOPEN_DEBUG_COMPILE_ONLY", "1")]);
    let skipped = miopenStatus_t::miopenStatusGpuOperationsSkipped;
    assert!(compile.contains(&format!("status {skipped} ")), "{compile}");
    assert!(compile.contains("MIOPEN_DEBUG_COMPILE_ONLY is enabled, escaping forward convolution. Search skipped."));
}

#[test]
fn numerics_checks() {
    if !gpu() {
        return;
    }
    let out = spawn("numerics", &[("MIOPEN_CHECK_NUMERICS", "0x02")]);
    assert!(out.contains("status 0"), "{out}");
    let warn = out.lines().find(|l| l.contains("[checkNumericsImpl]")).unwrap_or_else(|| panic!("{out}"));
    assert!(warn.contains("MIOpen(HIP): Warning [checkNumericsImpl] INPUT  ptr=0x"), "{warn}");
    assert!(warn.ends_with(" zeros=0 nans=1 infs=0  {{1, 1, 6, 6}, {36, 36, 6, 1}, packed, }"), "{warn}");
    // The NaN reaches y: its output is abnormal too.
    assert!(out.contains("MIOpen(HIP): Warning [checkNumericsImpl] OUTPUT ptr=0x"), "{out}");
    // Info checks of normal tensors print at MIOPEN_LOG_LEVEL 5 and up only.
    let info = [("MIOPEN_CHECK_NUMERICS", "0x11")];
    let quiet = spawn("conv", &info);
    assert!(!quiet.contains("[checkNumericsImpl]"), "{quiet}");
    let shown = spawn("conv", &[info[0], ("MIOPEN_LOG_LEVEL", "5")]);
    assert!(shown.contains("MIOpen(HIP): Info [checkNumericsImpl] INPUT  ptr=0x"), "{shown}");
    assert!(shown.contains(" zeros=0 nans=0 infs=0  {{1, 1, 4, 4}, {16, 16, 4, 1}, packed, }"), "{shown}");
    // The minimum and maximum are the elements' (MIOpen's start from 0; ARCHITECTURE.md, MIOpen's deviations).
    assert!(shown.contains("MIOpen(HIP): Info [checkNumericsImpl] Stats: mean=1 absmean=1 min=1 max=1\n"), "{shown}");
    // A strided tensor's elements, not the memory's first elements (its NaN gaps): nothing abnormal.
    let strided = spawn("numerics_strided", &[("MIOPEN_CHECK_NUMERICS", "0x13"), ("MIOPEN_LOG_LEVEL", "5")]);
    assert!(strided.contains("status 0 y [2.0, 2.0, 2.0, 2.0]"), "{strided}");
    let input =
        strided.lines().find(|l| l.contains("[checkNumericsImpl] INPUT")).unwrap_or_else(|| panic!("{strided}"));
    assert!(input.contains("MIOpen(HIP): Info [checkNumericsImpl] INPUT  ptr=0x"), "{input}");
    assert!(input.contains(" zeros=0 nans=0 infs=0 "), "{input}");
    assert!(strided.contains("[checkNumericsImpl] Stats: mean=2 absmean=2 min=2 max=2\n"), "{strided}");
    let thrown = spawn("numerics", &[("MIOPEN_CHECK_NUMERICS", "0x04")]);
    let internal = miopenStatus_t::miopenStatusInternalError;
    assert!(thrown.contains(&format!("status {internal}")), "{thrown}");
    assert!(thrown.contains("check_numerics.cpp:139: abnormal checkNumerics result detected on INPUT"), "{thrown}");
    let dir = std::env::temp_dir().join(format!("zlocm-dnn-env-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let prefix = dir.join("t");
    spawn("numerics", &[("MIOPEN_CHECK_NUMERICS", "0x02"), ("MIOPEN_DUMP_TENSOR_PATH", prefix.to_str().unwrap())]);
    for (name, bytes) in [("x", 144), ("w", 36), ("y", 64)] {
        let f = dir.join(format!("t_{name}.bin"));
        assert_eq!(std::fs::metadata(&f).map(|m| m.len()).ok(), Some(bytes), "{}", f.display());
        std::fs::remove_file(f).unwrap();
    }
    std::fs::remove_dir(&dir).unwrap();
}

#[test]
fn softmax_switches() {
    if !gpu() {
        return;
    }
    let lines = |vars: &[(&str, &str)]| {
        let out = spawn("softmax", vars);
        let pick = |key: &str| {
            out.lines().find(|l| l.starts_with(key)).unwrap_or_else(|| panic!("no {key} in {out}")).to_string()
        };
        (pick("solutions "), pick("forward instance "), pick("forward channel "), pick("backward "), out.clone())
    };
    let not_impl = miopenStatus_t::miopenStatusNotImplemented;
    let (sols, fi, fc, bw, _) = lines(&[]);
    assert_eq!(sols, r#"solutions ["158@1", "157@2"]"#);
    assert_eq!((fi.as_str(), fc.as_str(), bw.as_str()), ("forward instance 0", "forward channel 0", "backward 0"));
    let (sols, fi, ..) = lines(&[("MIOPEN_DEBUG_ATTN_SOFTMAX", "0")]);
    assert_eq!(sols, r#"solutions ["157@2"]"#);
    assert_eq!(fi, "forward instance 0");
    // Only AttnSoftmax: what it does not take, and every backward, has no solver.
    let (sols, fi, fc, bw, out) = lines(&[("MIOPEN_DEBUG_OCL_SOFTMAX", "0")]);
    assert_eq!(sols, r#"solutions ["158@1"]"#);
    assert_eq!(fi, "forward instance 0");
    assert_eq!(fc, format!("forward channel {not_impl}"));
    assert_eq!(bw, format!("backward {not_impl}"));
    assert!(out.contains("src/include/miopen/find_solution.hpp:482: No solver found."), "{out}");
    let (sols, fi, ..) = lines(&[("MIOPEN_DEBUG_OCL_SOFTMAX", "0"), ("MIOPEN_DEBUG_ATTN_SOFTMAX", "0")]);
    assert_eq!(sols, "solutions []");
    assert_eq!(fi, format!("forward instance {not_impl}"));
}
