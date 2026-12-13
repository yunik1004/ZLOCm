//! Helpers of the find-db tests (`dnn_find_db*.rs`): a user database directory of the test binary's own, set in
//! the environment with the binary's other MIOpen variables before its first MIOpen call; forward convolutions found
//! with the legacy API and queried in immediate mode; and the databases' lines. Included with
//! `#[path = "common/find_db.rs"]` beside `cuda.rs` and `dnn.rs`.
#![allow(dead_code)]

use super::dnn::*;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::OnceLock;
use zlocm_dnn::*;

/// `MIOPEN_USER_DB_SUFFIX` of MIOpen 7.2.4.
pub const SUFFIX: &str = "HIP.3_5_1_dabb6df2b9";

/// The binary's user database directory (new for the process), with `vars` set beside `MIOPEN_USER_DB_PATH`; the
/// first call sets them, under the GPU lock `handle` takes, before any MIOpen call.
pub fn user_db(vars: &[(&str, &str)]) -> &'static Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("find-db-{}", std::process::id()));
        // SAFETY: the tests of the binary run one at a time (the GPU lock), and none has called MIOpen yet.
        unsafe {
            std::env::set_var("MIOPEN_USER_DB_PATH", &dir);
            for (k, v) in vars {
                std::env::set_var(k, v);
            }
        }
        dir
    })
}

/// The one file of `dir` ending in `ext`, if any.
pub fn db_file(dir: &Path, ext: &str) -> Option<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.to_string_lossy().ends_with(ext))
        .collect();
    assert!(v.len() <= 1, "{v:?}");
    v.pop()
}

/// The user find-db's file: `<basename>.HIP.3_5_1_dabb6df2b9.ufdb.txt`, the basename gfx950 and the GPU's
/// multiprocessors (`_N` up to 64, else hexadecimal).
pub fn find_db(dir: &Path) -> PathBuf {
    let f = db_file(dir, &format!("{SUFFIX}.ufdb.txt")).expect("a user find-db");
    let name = f.file_name().unwrap().to_string_lossy().into_owned();
    let base = name.strip_suffix(&format!(".{SUFFIX}.ufdb.txt")).expect("MIOpen's suffix");
    let cus = base.strip_prefix("gfx950").expect("gfx950");
    let n = match cus.strip_prefix('_') {
        Some(d) => d.parse::<u32>().ok().filter(|&n| n <= 64),
        None => u32::from_str_radix(cus, 16).ok().filter(|&n| n > 64),
    };
    assert!(n.is_some(), "{name}");
    assert!(dir.join("miopen-lockfiles").join(format!("{name}.lock")).exists());
    f
}

/// The database basename, from the find-db's name.
pub fn basename(dir: &Path) -> String {
    let f = find_db(dir);
    let name = f.file_name().unwrap().to_string_lossy().into_owned();
    name[..name.find('.').unwrap()].to_owned()
}

/// The lines of a database file (none when it does not exist).
pub fn lines(f: &Path) -> Vec<String> {
    std::fs::read_to_string(f).map(|s| s.lines().map(str::to_owned).collect()).unwrap_or_default()
}

/// The entries of the record of `key` in `f`: (id, values) in the line's order.
pub fn record(f: &Path, key: &str) -> Option<Vec<(String, String)>> {
    let line = lines(f).into_iter().find(|l| l.split_once('=').is_some_and(|(k, _)| k == key))?;
    let (_, contents) = line.split_once('=').unwrap();
    Some(
        contents
            .split(';')
            .map(|i| {
                let (id, v) = i.split_once(':').unwrap();
                (id.to_owned(), v.to_owned())
            })
            .collect(),
    )
}

/// Replaces (or adds) the line of `key` in `f`, without recording the write in `<f>.time`: a process that has read
/// the file keeps what it read.
pub fn put_quietly(f: &Path, key: &str, contents: &str) {
    let mut v: Vec<String> = lines(f).into_iter().filter(|l| !l.starts_with(&format!("{key}="))).collect();
    v.push(format!("{key}={contents}"));
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(f, v.join("\n") + "\n").unwrap();
}

/// Replaces (or adds) the line of `key` in `f` as MIOpen writes, recording the `steady_clock` time of the write in
/// `<f>.time`.
pub fn put(f: &Path, key: &str, contents: &str) {
    put_quietly(f, key, contents);
    let mut time = f.as_os_str().to_owned();
    time.push(".time");
    std::fs::write(time, steady_now().to_string()).unwrap();
}

/// `CLOCK_MONOTONIC` in nanoseconds.
pub fn steady_now() -> u64 {
    #[repr(C)]
    struct Timespec {
        sec: i64,
        nsec: i64,
    }
    unsafe extern "C" {
        fn clock_gettime(clock: i32, t: *mut Timespec) -> i32;
    }
    let mut ts = Timespec { sec: 0, nsec: 0 };
    // SAFETY: writes one timespec (CLOCK_MONOTONIC = 1).
    assert_eq!(unsafe { clock_gettime(1, &mut ts) }, 0);
    ts.sec as u64 * 1_000_000_000 + ts.nsec as u64
}

/// A forward 2-dimensional convolution of packed NCHW float tensors, with device buffers.
pub struct Conv {
    pub c: miopenConvolutionDescriptor_t,
    pub x: miopenTensorDescriptor_t,
    pub w: miopenTensorDescriptor_t,
    pub y: miopenTensorDescriptor_t,
    pub xp: *mut c_void,
    pub wp: *mut c_void,
    pub yp: *mut c_void,
    pub ws: *mut c_void,
    pub ws_size: usize,
}

impl Conv {
    /// `n` images of `c` channels of `hw`, `k` filters of `f`, with `pad` (stride and dilation 1).
    pub fn new(h: miopenHandle_t, n: usize, c: usize, hw: [usize; 2], k: usize, f: [usize; 2], pad: usize) -> Self {
        let mut cd = null_mut();
        ok(unsafe { miopenCreateConvolutionDescriptor(&mut cd) });
        let p = pad as i32;
        ok(unsafe {
            miopenInitConvolutionDescriptor(cd, miopenConvolutionMode_t::miopenConvolution, p, p, 1, 1, 1, 1)
        });
        let out = [hw[0] + 2 * pad - f[0] + 1, hw[1] + 2 * pad - f[1] + 1];
        let (xl, wl, yl) = ([n, c, hw[0], hw[1]], [k, c, f[0], f[1]], [n, k, out[0], out[1]]);
        let (x, w, y) = (f32_tensor(&xl), f32_tensor(&wl), f32_tensor(&yl));
        let numel = |l: &[usize]| l.iter().product::<usize>();
        let (xp, wp, yp) = (zeros::<f32>(numel(&xl)), zeros::<f32>(numel(&wl)), zeros::<f32>(numel(&yl)));
        let mut ws_size = 0;
        ok(unsafe { miopenConvolutionForwardGetWorkSpaceSize(h, w, x, cd, y, &mut ws_size) });
        let ws = if ws_size > 0 { zeros::<u8>(ws_size) } else { null_mut() };
        Self { c: cd, x, w, y, xp, wp, yp, ws, ws_size }
    }

    pub fn find_mode(&self, mode: u32) {
        ok(unsafe { miopenSetConvolutionFindMode(self.c, mode) });
    }

    /// Legacy Find: (algorithm, time, workspace) of each result, at most 5.
    pub fn find(&self, h: miopenHandle_t) -> Vec<(u32, f32, usize)> {
        self.find_in(h, self.ws, self.ws_size)
    }

    /// Legacy Find with workspace `ws` of `ws_size` bytes.
    pub fn find_in(&self, h: miopenHandle_t, ws: *mut c_void, ws_size: usize) -> Vec<(u32, f32, usize)> {
        let mut perf = [miopenConvAlgoPerf_t::default(); 5];
        let mut n = 0;
        ok(unsafe {
            miopenFindConvolutionForwardAlgorithm(
                h,
                self.x,
                self.xp,
                self.w,
                self.wp,
                self.c,
                self.y,
                self.yp,
                5,
                &mut n,
                perf.as_mut_ptr(),
                ws,
                ws_size,
                false,
            )
        });
        perf[..n as usize].iter().map(|p| (unsafe { p.__bindgen_anon_1.fwd_algo }, p.time, p.memory)).collect()
    }

    /// Immediate mode's solution count.
    pub fn count(&self, h: miopenHandle_t) -> usize {
        self.try_count(h).unwrap()
    }

    /// Immediate mode's solution count, or the failing status.
    pub fn try_count(&self, h: miopenHandle_t) -> Result<usize, u32> {
        let mut n = 0;
        match unsafe { miopenConvolutionForwardGetSolutionCount(h, self.w, self.x, self.c, self.y, &mut n) } {
            0 => Ok(n),
            s => Err(s),
        }
    }

    /// Immediate mode's solutions: (solver id, time, workspace), at most `max`.
    pub fn solutions(&self, h: miopenHandle_t, max: usize) -> Vec<(u64, f32, usize)> {
        let mut v = vec![miopenConvSolution_t::default(); max];
        let mut n = 0;
        ok(unsafe {
            miopenConvolutionForwardGetSolution(h, self.w, self.x, self.c, self.y, max, &mut n, v.as_mut_ptr())
        });
        v[..n].iter().map(|s| (s.solution_id, s.time, s.workspace_size)).collect()
    }
}

impl Drop for Conv {
    fn drop(&mut self) {
        for p in [self.xp, self.wp, self.yp, self.ws] {
            if !p.is_null() {
                free(p);
            }
        }
        for t in [self.x, self.w, self.y] {
            ok(unsafe { miopenDestroyTensorDescriptor(t) });
        }
        ok(unsafe { miopenDestroyConvolutionDescriptor(self.c) });
    }
}

/// The find-db key of `Conv::new(h, n, c, hw, k, f, pad)`'s problem (`conv::ProblemDescription::Serialize`).
pub fn conv_key(n: usize, c: usize, hw: [usize; 2], k: usize, f: [usize; 2], pad: usize) -> String {
    let out = [hw[0] + 2 * pad - f[0] + 1, hw[1] + 2 * pad - f[1] + 1];
    format!("{c}-{}-{}-{}x{}-{k}-{}-{}-{n}-{pad}x{pad}-1x1-1x1-0-NCHW-FP32-F", hw[0], hw[1], f[0], f[1], out[0], out[1])
}

/// Whether `time` is the `%g` rendering `s` of a float (6 significant digits).
pub fn same_time(time: f32, s: &str) -> bool {
    let v: f32 = s.parse().unwrap();
    (time - v).abs() <= v.abs() * 1e-5
}

/// A fusion plan of batch normalization (spatial, inference) and ReLU over a packed float 2x3x4x5 tensor.
pub struct BnPlan {
    pub plan: miopenFusionPlanDescriptor_t,
    x: miopenTensorDescriptor_t,
    p: miopenTensorDescriptor_t,
}

impl BnPlan {
    /// The plan's find-db key (`FusionDescription::Serialize`).
    pub const KEY: &str =
        "2, 3, 4, 5FP322, 3, 4, 5FP323x1x4x5x2xNCHWxNCHWxFP32xFP32xFP32xFP32xFP32xFP32x0xInfx1x0ActivFwd3";

    pub fn new() -> Self {
        let (x, p) = (f32_tensor(&[2, 3, 4, 5]), f32_tensor(&[1, 3, 1, 1]));
        let mut plan = null_mut();
        ok(unsafe { miopenCreateFusionPlan(&mut plan, miopenFusionDirection_t::miopenVerticalFusion, x) });
        let (mut bn, mut act) = (null_mut(), null_mut());
        ok(unsafe { miopenCreateOpBatchNormInference(plan, &mut bn, miopenBatchNormMode_t::miopenBNSpatial, p) });
        ok(unsafe { miopenCreateOpActivationForward(plan, &mut act, miopenActivationMode_t::miopenActivationRELU) });
        Self { plan, x, p }
    }

    pub fn compile(&self, h: miopenHandle_t) -> u32 {
        unsafe { miopenCompileFusionPlan(h, self.plan) }
    }
}

impl Drop for BnPlan {
    fn drop(&mut self) {
        ok(unsafe { miopenDestroyFusionPlan(self.plan) });
        for t in [self.x, self.p] {
            ok(unsafe { miopenDestroyTensorDescriptor(t) });
        }
    }
}

/// The user's fusion find-db: `<basename>.HIP.3_5_1_dabb6df2b9.fusion.ufdb.txt`.
pub fn fusion_db(dir: &Path, base: &str) -> PathBuf {
    dir.join(format!("{base}.{SUFFIX}.fusion.ufdb.txt"))
}
