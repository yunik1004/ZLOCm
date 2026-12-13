//! zlocm-dnn (`miopen_ser`): solutions and execution plans serialized by MIOpen 7.2.4 itself, loaded and run
//! against a CPU reference. The bytes are built here as MIOpen's `to_json` functions build them (`solution.cpp`,
//! `problem.cpp`, the descriptors', `graphapi/execution_plan.hpp`, `graphapi/engine.cpp`,
//! `graphapi/conv_bias_res_add_activ_forward_executor.cpp`), written as MessagePack: convolution solutions of each
//! direction and algorithm class, an activation and a fused problem's; find 2.0 and convolution + bias + residual
//! add + ReLU execution plans. MIOpen's refusals: validation and magic numbers, versions, malformed data, solutions
//! of a plan that do not load, variant packs with unknown tensors. GPU tests fail without a CUDA
//! device or cuDNN.

#[path = "common/conv_ref.rs"]
mod conv_ref;
#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dnn.rs"]
mod dnn;
#[path = "common/num.rs"]
mod num;

use conv_ref::*;
use dnn::*;
use miopenTensorArgumentId_t::*;
use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_dnn::*;
use zlocm_dnn_sys::miopenBackendAttributeName_t::*;
use zlocm_dnn_sys::miopenBackendAttributeType_t::*;
use zlocm_dnn_sys::miopenBackendDescriptorType_t::*;
use zlocm_dnn_sys::miopenConvAlgorithm_t::*;
use zlocm_dnn_sys::miopenProblemDirection_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;

/// A JSON value as nlohmann::json holds it, written as its `to_msgpack` writes it (shortest integer forms, floats
/// as float 32 when exact, objects with sorted keys).
#[derive(Clone)]
enum J {
    I(i128),
    F(f64),
    S(String),
    B(bool),
    Bin(Vec<u8>),
    A(Vec<J>),
    O(Vec<(&'static str, J)>),
}

fn s(v: &str) -> J {
    J::S(v.to_owned())
}

fn ints<T: Copy + Into<i128>>(v: &[T]) -> J {
    J::A(v.iter().map(|&x| J::I(x.into())).collect())
}

impl J {
    fn bytes(&self) -> Vec<u8> {
        let mut o = Vec::new();
        self.write(&mut o);
        o
    }

    fn len(o: &mut Vec<u8>, n: usize, fix: Option<(u8, usize)>, tags: [u8; 3]) {
        match fix {
            Some((t, max)) if n < max => o.push(t | n as u8),
            _ if n <= 0xff && tags[0] != 0 => o.extend([tags[0], n as u8]),
            _ if n <= 0xffff => {
                o.push(tags[1]);
                o.extend((n as u16).to_be_bytes());
            }
            _ => {
                o.push(tags[2]);
                o.extend((n as u32).to_be_bytes());
            }
        }
    }

    fn write(&self, o: &mut Vec<u8>) {
        match self {
            J::I(v) => {
                let v = *v;
                if (0..128).contains(&v) || (-32..0).contains(&v) {
                    o.push(v as i8 as u8);
                } else if v > 0 {
                    let (tag, n) = match v {
                        _ if v <= 0xff => (0xcc, 1),
                        _ if v <= 0xffff => (0xcd, 2),
                        _ if v <= 0xffff_ffff => (0xce, 4),
                        _ => (0xcf, 8),
                    };
                    o.push(tag);
                    o.extend(&(v as u64).to_be_bytes()[8 - n..]);
                } else {
                    let (tag, n) = match v {
                        _ if v >= -0x80 => (0xd0, 1),
                        _ if v >= -0x8000 => (0xd1, 2),
                        _ if v >= -0x8000_0000 => (0xd2, 4),
                        _ => (0xd3, 8),
                    };
                    o.push(tag);
                    o.extend(&(v as i64).to_be_bytes()[8 - n..]);
                }
            }
            J::F(v) => {
                if f64::from(*v as f32) == *v {
                    o.push(0xca);
                    o.extend((*v as f32).to_be_bytes());
                } else {
                    o.push(0xcb);
                    o.extend(v.to_be_bytes());
                }
            }
            J::S(v) => {
                J::len(o, v.len(), Some((0xa0, 32)), [0xd9, 0xda, 0xdb]);
                o.extend(v.as_bytes());
            }
            J::B(b) => o.push(if *b { 0xc3 } else { 0xc2 }),
            J::Bin(b) => {
                J::len(o, b.len(), None, [0xc4, 0xc5, 0xc6]);
                o.extend(b);
            }
            J::A(v) => {
                J::len(o, v.len(), Some((0x90, 16)), [0, 0xdc, 0xdd]);
                v.iter().for_each(|x| x.write(o));
            }
            J::O(m) => {
                let mut m = m.clone();
                m.sort_by_key(|(k, _)| *k);
                J::len(o, m.len(), Some((0x80, 16)), [0, 0xde, 0xdf]);
                for (k, v) in &m {
                    s(k).write(o);
                    v.write(o);
                }
            }
        }
    }

    /// The object with member `key` replaced (or added).
    fn with(&self, key: &'static str, v: J) -> J {
        let J::O(m) = self else { panic!("not an object") };
        let mut m: Vec<_> = m.iter().filter(|(k, _)| *k != key).cloned().collect();
        m.push((key, v));
        J::O(m)
    }

    /// The object without member `key`.
    fn without(&self, key: &str) -> J {
        let J::O(m) = self else { panic!("not an object") };
        J::O(m.iter().filter(|(k, _)| *k != key).cloned().collect())
    }
}

/// MIOpen's `base64Encode`.
fn base64(b: &[u8]) -> String {
    const C: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in b.chunks(3) {
        let v = chunk.iter().enumerate().fold(0u32, |a, (i, &x)| a | u32::from(x) << (16 - 8 * i));
        for i in 0..=chunk.len() {
            out.push(C[(v >> (18 - 6 * i) & 63) as usize] as char);
        }
        out.extend(std::iter::repeat_n('=', 3 - chunk.len()));
    }
    out
}

fn packed_strides(lens: &[usize]) -> Vec<usize> {
    let mut st = vec![1; lens.len()];
    for i in (0..lens.len().saturating_sub(1)).rev() {
        st[i] = st[i + 1] * lens[i + 1];
    }
    st
}

/// A packed float `TensorDescriptor`.
fn tensor_json(lens: &[usize]) -> J {
    let u = |v: &[usize]| J::A(v.iter().map(|&x| J::I(x as i128)).collect());
    J::O(vec![
        ("lengths", u(lens)),
        ("strides", u(&packed_strides(lens))),
        ("packed", J::B(true)),
        ("type", J::I(miopenDataType_t::miopenFloat.into())),
    ])
}

/// A `ConvolutionDescriptor` of `s`.
fn conv_json(s: &Shape) -> J {
    let i = |v: &[usize]| J::A(v.iter().map(|&x| J::I(x as i128)).collect());
    J::O(vec![
        ("spatialDim", J::I(s.input.len() as i128)),
        ("mode", J::I(miopenConvolutionMode_t::miopenConvolution.into())),
        ("paddingMode", J::I(0)),
        ("pads", i(&s.pad)),
        ("strides", i(&s.stride)),
        ("dilations", i(&s.dil)),
        ("transOutputPads", i(&vec![0; s.input.len()])),
        ("groupCount", J::I(s.g as i128)),
        ("lowpQuant", J::F(1.0)),
        ("attribute", J::O(vec![("gfx90aFp16alt", J::O(vec![("value", J::I(-1))]))])),
    ])
}

/// A `Problem`: its tensors as nlohmann writes a map of enumeration keys, an array of pairs.
fn problem_json(dir: u32, tensors: &[(u32, J)], primitive: i128, op: J) -> J {
    J::O(vec![
        ("direction", J::I(dir.into())),
        ("tensors", J::A(tensors.iter().map(|(id, t)| J::A(vec![J::I((*id).into()), t.clone()])).collect())),
        ("primitive", J::I(primitive)),
        ("operator", op),
    ])
}

/// A `Solution` of the problem container `problem` with MIOpen's AMD kernels and code objects, which zlocm skips.
fn solution_json(solver: &str, workspace: usize, problem: J) -> J {
    J::O(vec![
        ("header", J::O(vec![("validation", J::I(0x1234_5678_9abc_def0)), ("version", J::I(1))])),
        ("time", J::F(0.25)),
        ("workspace", J::I(workspace as i128)),
        ("solver", s(solver)),
        ("problem", problem),
        ("perf_cfg", s("64,16,1,1")),
        (
            "kernels",
            J::A(vec![J::O(vec![
                ("program", J::I(0)),
                ("name", s("miopenSp3AsmConv_v30_3_1_gfx9_fp32_f2x3_stride1")),
                ("file", s("Conv_Winograd_v30_3_1_gfx9_fp32_f2x3_stride1.s")),
                ("local_work_dims", ints(&[256u32, 1, 1])),
                ("global_work_dims", ints(&[15360u32, 1, 1])),
            ])]),
        ),
        ("binaries", J::A(vec![J::Bin(b"\x7fELF not a real code object".to_vec())])),
    ])
}

fn single(p: J) -> J {
    J::O(vec![("problem_type", J::I(0)), ("value", p)])
}

fn shape() -> Shape {
    Shape {
        n: 2,
        c: 4,
        k: 6,
        g: 2,
        input: vec![7, 6],
        kernel: vec![3, 3],
        pad: vec![1, 1],
        stride: vec![1, 2],
        dil: vec![1, 1],
    }
}

fn conv_solution(s: &Shape, dir: u32, solver: &str, ws: usize) -> J {
    let tensors = [
        (miopenTensorConvolutionX, tensor_json(&s.xl())),
        (miopenTensorConvolutionW, tensor_json(&s.wl())),
        (miopenTensorConvolutionY, tensor_json(&s.yl())),
    ];
    solution_json(solver, ws, single(problem_json(dir, &tensors, 0, conv_json(s))))
}

fn load(bytes: &[u8]) -> Result<miopenSolution_t, u32> {
    let mut sol = null_mut();
    match unsafe { miopenLoadSolution(&mut sol, bytes.as_ptr().cast(), bytes.len()) } {
        0 => Ok(sol),
        e => Err(e),
    }
}

fn run(h: miopenHandle_t, sol: miopenSolution_t, args: &[(u32, *mut c_void)], ws: usize) -> u32 {
    let t: Vec<miopenTensorArgument_t> =
        args.iter().map(|&(id, buffer)| miopenTensorArgument_t { id, descriptor: null_mut(), buffer }).collect();
    let wsp = zeros::<u8>(ws.max(1));
    let st = unsafe { miopenRunSolution(h, sol, t.len(), t.as_ptr(), wsp, ws) };
    free(wsp);
    st
}

/// The channel of the flat NCHW index `i` with `c` channels of `sp` elements.
fn ch(i: usize, c: usize, sp: usize) -> usize {
    i / sp % c
}

#[test]
fn miopen_solutions() {
    let Some(h) = handle() else { return };
    let s = shape();
    let (xl, wl, yl) = (s.xl(), s.wl(), s.yl());
    let (x, w, dy) = (data(numel(&xl), 31), data(numel(&wl), 32), data(numel(&yl), 33));
    let (xp, wp, yp) = (dev(&x), dev(&w), dev(&dy));
    // Convolutions in each direction, named by solvers of MIOpen's registry of each algorithm class; the last's
    // solver unknown to MIOpen 7.2.4 (id 0, no class: any algorithm).
    let cases = [
        (miopenProblemDirectionForward, "ConvBinWinogradRxSf2x3g1", Some(miopenConvolutionAlgoWinograd), 0, "y"),
        (miopenProblemDirectionBackward, "GemmBwdRest", Some(miopenConvolutionAlgoGEMM), 1 << 20, "x"),
        (
            miopenProblemDirectionBackwardWeights,
            "ConvHipImplicitGemmWrwV4R4Xdlops",
            Some(miopenConvolutionAlgoImplicitGEMM),
            0,
            "w",
        ),
        (miopenProblemDirectionForward, "ConvOclDirectFwd", Some(miopenConvolutionAlgoDirect), 4096, "y"),
        (miopenProblemDirectionForward, "fft", Some(miopenConvolutionAlgoFFT), 1 << 22, "y"),
        (miopenProblemDirectionForward, "SolverOfALaterMIOpen", None, 0, "y"),
    ];
    for (dir, solver, class, ws, out) in cases {
        let bytes = conv_solution(&s, dir, solver, ws).bytes();
        let sol = load(&bytes).unwrap_or_else(|e| panic!("{solver}: status {e}"));
        let (mut got_ws, mut time, mut id, mut algo) = (0, 0f32, 0u64, 9);
        ok(unsafe { miopenGetSolutionWorkspaceSize(sol, &mut got_ws) });
        ok(unsafe { miopenGetSolutionTime(sol, &mut time) });
        ok(unsafe { miopenGetSolutionSolverId(sol, &mut id) });
        assert_eq!((got_ws, time), (ws, 0.25));
        // MIOpen 7.2.4's registry id of the solver's name (projects/miopen/src/solver.cpp), 0 for an unknown name.
        let registry =
            [("ConvBinWinogradRxSf2x3g1", 84), ("GemmBwdRest", 97), ("ConvHipImplicitGemmWrwV4R4Xdlops", 73)]
                .into_iter()
                .chain([("ConvOclDirectFwd", 11), ("fft", 34)])
                .find(|&(n, _)| n == solver)
                .map_or(0, |(_, i)| i);
        assert_eq!(id, registry, "{solver}");
        match class {
            Some(c) => {
                ok(unsafe { miopenGetSolverIdConvAlgorithm(id, &mut algo) });
                assert_eq!(algo, c, "{solver}");
            }
            None => assert_eq!(unsafe { miopenGetSolverIdConvAlgorithm(id, &mut algo) }, miopenStatusInvalidValue),
        }
        // Run as loaded. Loaded with kernels it does not save again (as MIOpen's); without them it saves, and is
        // loaded and run on fresh buffers.
        let mut size = 0;
        assert_eq!(unsafe { miopenGetSolutionSize(sol, &mut size) }, miopenStatusInvalidValue);
        let plain = load(&conv_solution(&s, dir, solver, ws).without("kernels").without("binaries").bytes()).unwrap();
        ok(unsafe { miopenGetSolutionSize(plain, &mut size) });
        let mut blob = vec![0u8; size];
        ok(unsafe { miopenSaveSolution(plain, blob.as_mut_ptr().cast()) });
        ok(unsafe { miopenDestroySolution(plain) });
        let again = load(&blob).expect("saved again");
        let mut id2 = 0;
        ok(unsafe { miopenGetSolutionSolverId(again, &mut id2) });
        assert_eq!(id, id2);
        for q in [sol, again] {
            let (xo, wo, yo) = (dev(&x), dev(&w), dev(&dy));
            let (outp, want) = match out {
                "y" => (yo, ref_fwd(&s, &x, &w)),
                "x" => (xo, ref_bwd_data(&s, &dy, &w)),
                _ => (wo, ref_bwd_weights(&s, &dy, &x)),
            };
            let args = [(miopenTensorConvolutionX, xo), (miopenTensorConvolutionW, wo), (miopenTensorConvolutionY, yo)];
            ok(run(h, q, &args, ws));
            close(&peek::<f32>(outp, want.len()), &want, 1e-4);
            if ws > 0 {
                assert_eq!(run(h, q, &args, ws - 1), miopenStatusBadParm, "{solver}: workspace too small");
            }
            for p in [xo, wo, yo] {
                free(p);
            }
            ok(unsafe { miopenDestroySolution(q) });
        }
    }

    // An activation problem (leaky ReLU, alpha 0.1).
    let leaky = J::O(vec![
        ("mode", J::I(miopenActivationMode_t::miopenActivationLEAKYRELU.into())),
        ("params", J::A(vec![J::F(0.1), J::F(0.0), J::F(0.0)])),
    ]);
    let tensors = [(miopenTensorActivationX, tensor_json(&xl)), (miopenTensorActivationY, tensor_json(&xl))];
    let sol = load(
        &solution_json("ActivFwdSolver0", 0, single(problem_json(miopenProblemDirectionForward, &tensors, 1, leaky)))
            .without("kernels")
            .without("binaries")
            .without("perf_cfg")
            .bytes(),
    )
    .expect("activation solution");
    let ay = zeros::<f32>(x.len());
    // MIOpen's Solution::Run refuses an activation problem alone (projects/miopen/src/solution.cpp).
    assert_eq!(
        run(h, sol, &[(miopenTensorActivationX, xp), (miopenTensorActivationY, ay)], 0),
        miopenStatusNotImplemented
    );
    ok(unsafe { miopenDestroySolution(sol) });

    // Fused convolution + bias + ReLU, each problem with the descriptors MIOpen's propagation gives it.
    let bl = [1, s.k, 1, 1];
    let b = data(s.k, 34);
    let bp = dev(&b);
    let relu = J::O(vec![
        ("mode", J::I(miopenActivationMode_t::miopenActivationRELU.into())),
        ("params", J::A(vec![J::F(1.0), J::F(1.0), J::F(1.0)])),
    ]);
    let fwd = miopenProblemDirectionForward;
    let problems = J::A(vec![
        problem_json(
            fwd,
            &[
                (miopenTensorConvolutionX, tensor_json(&xl)),
                (miopenTensorConvolutionW, tensor_json(&wl)),
                (miopenTensorConvolutionY, tensor_json(&yl)),
            ],
            0,
            conv_json(&s),
        ),
        problem_json(
            fwd,
            &[
                (miopenTensorBiasX, tensor_json(&yl)),
                (miopenTensorBias, tensor_json(&bl)),
                (miopenTensorBiasY, tensor_json(&yl)),
            ],
            2,
            J::O(vec![]),
        ),
        problem_json(
            fwd,
            &[(miopenTensorActivationX, tensor_json(&yl)), (miopenTensorActivationY, tensor_json(&yl))],
            1,
            relu,
        ),
    ]);
    let fused = J::O(vec![("problem_type", J::I(1)), ("value", J::O(vec![("problems", problems)]))]);
    let sol = load(&solution_json("ConvBiasActivAsm1x1U", 0, fused).bytes()).expect("fused solution");
    let fy = zeros::<f32>(numel(&yl));
    let args = [
        (miopenTensorConvolutionX, xp),
        (miopenTensorConvolutionW, wp),
        (miopenTensorBias, bp),
        (miopenTensorActivationY, fy),
    ];
    ok(run(h, sol, &args, 0));
    let sp = yl[2] * yl[3];
    let want: Vec<f32> =
        ref_fwd(&s, &x, &w).iter().enumerate().map(|(i, v)| (v + b[ch(i, s.k, sp)]).max(0.0)).collect();
    close(&peek::<f32>(fy, want.len()), &want, 1e-4);
    ok(unsafe { miopenDestroySolution(sol) });

    for p in [xp, wp, yp, ay, bp, fy] {
        free(p);
    }
    ok(unsafe { miopenDestroy(h) });
}

/// A convolution of MIOpen's Same and Valid padding modes, which only MIOpen's own serialized descriptors carry: the
/// pads as given, the output's lengths the problem's (projects/miopen/src/convolution.cpp:298-352,
/// problem.cpp:863-875).
#[test]
fn padding_modes() {
    let Some(h) = handle() else { return };
    // Same with pads 1 of a 3x3 filter, stride (1, 2): output 7x3, as the default mode's.
    let same = shape();
    // Valid: no pads, output 5x2.
    let valid = Shape { pad: vec![0, 0], ..shape() };
    for (s, mode) in [(same, 1), (valid, 2)] {
        let (xl, wl, yl) = (s.xl(), s.wl(), s.yl());
        let (x, w) = (data(numel(&xl), 41), data(numel(&wl), 42));
        let tensors = [
            (miopenTensorConvolutionX, tensor_json(&xl)),
            (miopenTensorConvolutionW, tensor_json(&wl)),
            (miopenTensorConvolutionY, tensor_json(&yl)),
        ];
        let op = conv_json(&s).with("paddingMode", J::I(mode));
        let problem = single(problem_json(miopenProblemDirectionForward, &tensors, 0, op));
        let sol = load(&solution_json("ConvDirectNaiveConvFwd", 0, problem).bytes()).expect("loads");
        let (xp, wp, yp) = (dev(&x), dev(&w), zeros::<f32>(numel(&yl)));
        ok(run(
            h,
            sol,
            &[(miopenTensorConvolutionX, xp), (miopenTensorConvolutionW, wp), (miopenTensorConvolutionY, yp)],
            0,
        ));
        close(&peek::<f32>(yp, numel(&yl)), &ref_fwd(&s, &x, &w), 1e-4);
        ok(unsafe { miopenDestroySolution(sol) });
    }
}

#[test]
fn solution_refusals() {
    let s = shape();
    let good = conv_solution(&s, miopenProblemDirectionForward, "ConvBinWinogradRxSf2x3g1", 0);
    let header = |v: i128, ver: i128| J::O(vec![("validation", J::I(v)), ("version", J::I(ver))]);
    let bytes = good.bytes();
    assert!(load(&bytes).is_ok());
    // Another validation number, another version (MIOpen's statuses).
    assert_eq!(load(&good.with("header", header(0x1234, 1)).bytes()), Err(miopenStatusInvalidValue));
    assert_eq!(load(&good.with("header", header(0x1234_5678_9abc_def0, 2)).bytes()), Err(miopenStatusVersionMismatch));
    // Not MessagePack, truncated, followed by more, no header, a member of the wrong type: the JSON library's
    // exceptions.
    assert_eq!(load(b"garbage"), Err(miopenStatusUnknownError));
    assert_eq!(load(&bytes[..bytes.len() - 3]), Err(miopenStatusUnknownError));
    assert_eq!(load(&[bytes.as_slice(), &[0]].concat()), Err(miopenStatusUnknownError));
    assert_eq!(load(&good.without("header").bytes()), Err(miopenStatusUnknownError));
    assert_eq!(load(&good.with("time", s_("slow")).bytes()), Err(miopenStatusUnknownError));
    assert_eq!(load(&good.with("problem", J::O(vec![])).bytes()), Err(miopenStatusUnknownError));
    // A problem type or primitive MIOpen's variants do not have.
    let p = problem_json(miopenProblemDirectionForward, &[], 0, conv_json(&s));
    let bad_type = J::O(vec![("problem_type", J::I(7)), ("value", p.clone())]);
    assert_eq!(load(&good.with("problem", bad_type).bytes()), Err(miopenStatusInternalError));
    let bad_primitive = single(p.with("primitive", J::I(9)));
    assert_eq!(load(&good.with("problem", bad_primitive).bytes()), Err(miopenStatusInternalError));
    // Bytes that are no MessagePack value: nlohmann's parse error.
    let mut sol = null_mut();
    assert_eq!(unsafe { miopenLoadSolution(&mut sol, c"zlocmSol".as_ptr(), 8) }, miopenStatusUnknownError);
}

fn s_(v: &str) -> J {
    s(v)
}

type D = miopenBackendDescriptor_t;

fn create(ty: miopenBackendDescriptorType_t::Type) -> D {
    let mut d = null_mut();
    ok(unsafe { miopenBackendCreateDescriptor(ty, &mut d) });
    d
}

fn set<T>(d: D, name: u32, ty: u32, v: &[T]) -> u32 {
    unsafe { miopenBackendSetAttribute(d, name, ty, v.len() as i64, v.as_ptr() as *mut c_void) }
}

fn destroy(d: D) {
    ok(unsafe { miopenBackendDestroyDescriptor(d) });
}

/// An execution plan of MIOpen's bytes: set (no handle, as MIOpen needs none) and finalized.
fn plan_from(bytes: &[u8]) -> Result<D, u32> {
    let plan = create(MIOPEN_BACKEND_EXECUTION_PLAN_DESCRIPTOR);
    let st = set(plan, MIOPEN_ATTR_EXECUTION_PLAN_JSON_REPRESENTATION, MIOPEN_TYPE_CHAR, bytes);
    let st = if st == 0 { unsafe { miopenBackendFinalize(plan) } } else { st };
    if st != 0 {
        destroy(plan);
        return Err(st);
    }
    Ok(plan)
}

fn plan_json(executor: J) -> J {
    J::O(vec![
        ("header", J::O(vec![("magic_number", J::I(0xa4c9_c159_7ed9_e1ac)), ("version", J::I(1))])),
        ("engine_cfg", J::O(vec![("executor", executor), ("global_index", J::I(0)), ("sm_count", J::I(84))])),
        ("intermediate_ids", ints(&[7i64])),
    ])
}

fn get_i64(d: D, name: u32) -> i64 {
    let (mut v, mut n) = (0i64, 0i64);
    ok(unsafe { miopenBackendGetAttribute(d, name, MIOPEN_TYPE_INT64, 1, &mut n, (&mut v as *mut i64).cast()) });
    v
}

/// Executes `plan` with the tensors `io` and a workspace of `ws` bytes.
fn execute(h: miopenHandle_t, plan: D, io: &[(i64, *mut c_void)], ws: usize) -> u32 {
    let wsp = zeros::<u8>(ws.max(1));
    let pack = create(MIOPEN_BACKEND_VARIANT_PACK_DESCRIPTOR);
    let ids: Vec<i64> = io.iter().map(|p| p.0).collect();
    let ptrs: Vec<*mut c_void> = io.iter().map(|p| p.1).collect();
    ok(set(pack, MIOPEN_ATTR_VARIANT_PACK_UNIQUE_IDS, MIOPEN_TYPE_INT64, &ids));
    ok(set(pack, MIOPEN_ATTR_VARIANT_PACK_DATA_POINTERS, MIOPEN_TYPE_VOID_PTR, &ptrs));
    ok(set(pack, MIOPEN_ATTR_VARIANT_PACK_WORKSPACE, MIOPEN_TYPE_VOID_PTR, &[wsp]));
    ok(unsafe { miopenBackendFinalize(pack) });
    let st = unsafe { miopenBackendExecute(h, plan, pack) };
    free(wsp);
    destroy(pack);
    st
}

/// A graph API `Tensor`: a `TensorDescriptor` with its id.
fn graph_tensor(id: i64, lens: &[usize]) -> J {
    tensor_json(lens).with("id", J::I(id.into())).with("is_virtual", J::B(false))
}

/// The NHWC strides of N, C, H, W lengths.
fn nhwc_strides(l: &[usize]) -> Vec<usize> {
    vec![l[1] * l[2] * l[3], 1, l[3] * l[1], l[1]]
}

/// N, C, H, W data in NHWC order.
fn to_nhwc(v: &[f32], l: &[usize]) -> Vec<f32> {
    let st = nhwc_strides(l);
    let mut o = vec![0f32; v.len()];
    for (i, &e) in v.iter().enumerate() {
        let (n, c, y, x) = (i / (l[1] * l[2] * l[3]), (i / (l[2] * l[3])) % l[1], (i / l[3]) % l[2], i % l[3]);
        o[n * st[0] + c * st[1] + y * st[2] + x * st[3]] = e;
    }
    o
}

/// A graph tensor in NHWC memory.
fn graph_tensor_nhwc(id: i64, lens: &[usize]) -> J {
    let u = |v: &[usize]| J::A(v.iter().map(|&x| J::I(x as i128)).collect());
    graph_tensor(id, lens).with("strides", u(&nhwc_strides(lens)))
}

#[test]
fn miopen_plans() {
    let Some(h) = handle() else { return };
    let s = shape();
    let (xl, wl, yl) = (s.xl(), s.wl(), s.yl());
    let (x, w, dy) = (data(numel(&xl), 41), data(numel(&wl), 42), data(numel(&yl), 43));
    let (xp, wp) = (dev(&x), dev(&w));

    // Find 2.0 executors: a forward convolution and a backward data one with a workspace.
    for (dir, solver, ws) in [
        (miopenProblemDirectionForward, "ConvBinWinogradRxSf2x3g1", 0usize),
        (miopenProblemDirectionBackward, "GemmBwdRest", 1 << 20),
    ] {
        // MIOpen's solution without kernels, which saves again; the one with kernels does not.
        let with_kernels = conv_solution(&s, dir, solver, ws).bytes();
        let sol = conv_solution(&s, dir, solver, ws).without("kernels").without("binaries").bytes();
        let executor = J::O(vec![
            ("name", s_("GraphExecutorFind20")),
            ("solution", s_(&base64(&sol))),
            (
                "id_to_argument_map",
                J::A(vec![
                    ints(&[10i64, miopenTensorConvolutionX.into()]),
                    ints(&[11i64, miopenTensorConvolutionW.into()]),
                    ints(&[12i64, miopenTensorConvolutionY.into()]),
                ]),
            ),
        ]);
        let bytes = plan_json(executor.clone()).bytes();
        let plan = plan_from(&bytes).expect("MIOpen's find 2.0 plan");
        assert_eq!(get_i64(plan, MIOPEN_ATTR_EXECUTION_PLAN_WORKSPACE_SIZE), ws as i64);
        let (mut ids, mut n) = ([0i64; 4], 0i64);
        let name = MIOPEN_ATTR_EXECUTION_PLAN_RUN_ONLY_INTERMEDIATE_UIDS;
        ok(unsafe { miopenBackendGetAttribute(plan, name, MIOPEN_TYPE_INT64, 4, &mut n, ids.as_mut_ptr().cast()) });
        assert_eq!(&ids[..n as usize], &[7]);
        // Its bytes are given back as MIOpen writes them (`execution_plan.cpp:32-39`): the solution as loaded, saved
        // again (`GraphExecutorFind20`'s `to_json`), with the terminating zero.
        let (mut loaded, mut size) = (null_mut(), 0usize);
        ok(unsafe { miopenLoadSolution(&mut loaded, sol.as_ptr().cast(), sol.len()) });
        ok(unsafe { miopenGetSolutionSize(loaded, &mut size) });
        let mut resaved = vec![0u8; size];
        ok(unsafe { miopenSaveSolution(loaded, resaved.as_mut_ptr().cast()) });
        ok(unsafe { miopenDestroySolution(loaded) });
        let want = plan_json(executor.with("solution", s_(&base64(&resaved)))).bytes();
        let mut back = vec![0u8; want.len() + 1];
        let name = MIOPEN_ATTR_EXECUTION_PLAN_JSON_REPRESENTATION;
        let room = back.len() as i64;
        ok(unsafe { miopenBackendGetAttribute(plan, name, MIOPEN_TYPE_CHAR, room, &mut n, back.as_mut_ptr().cast()) });
        assert_eq!(back, [want.as_slice(), &[0]].concat());
        // A plan whose solution has kernels reads and runs, but MIOpen's `getJson` cannot save the solution again
        // ("Solution failed to be serialized").
        let kept = plan_from(&plan_json(executor.with("solution", s_(&base64(&with_kernels)))).bytes()).expect("plan");
        let st =
            unsafe { miopenBackendGetAttribute(kept, name, MIOPEN_TYPE_CHAR, room, &mut n, back.as_mut_ptr().cast()) };
        assert_eq!(st, miopenStatusUnknownError);
        destroy(kept);
        let (xo, yo) = (zeros::<f32>(x.len()), zeros::<f32>(dy.len()));
        let dyp = dev(&dy);
        let (io, outp, want) = if dir == miopenProblemDirectionForward {
            ([(10, xp), (11, wp), (12, yo)], yo, ref_fwd(&s, &x, &w))
        } else {
            ([(10, xo), (11, wp), (12, dyp)], xo, ref_bwd_data(&s, &dy, &w))
        };
        ok(execute(h, plan, &io, ws));
        close(&peek::<f32>(outp, want.len()), &want, 1e-4);
        // A tensor the executor's map does not have: MIOpen's "couldn't find a variant pack tensor id".
        let mut more = io.to_vec();
        more.push((13, zeros::<f32>(1)));
        assert_eq!(execute(h, plan, &more, ws), miopenStatusInternalError);
        destroy(plan);
        // A find 2.0 solution that does not load: "Failed to deserialize Solution".
        let broken = executor.with("solution", s_(&base64(&sol[..sol.len() - 1])));
        assert_eq!(plan_from(&plan_json(broken).bytes()), Err(miopenStatusInternalError));
        let not_base64 = executor.with("solution", s_("not*base64"));
        assert_eq!(plan_from(&plan_json(not_base64).bytes()), Err(miopenStatusInternalError));
        for p in [xo, yo, dyp, more[3].1] {
            free(p);
        }
    }

    // MIOpen's convolution + bias + residual add + ReLU executor: y = relu(conv(x, w) + z + bias), in NHWC (the
    // only layout ConvCKIgemmFwdBiasResAddActivFused takes; NCHW is miopenStatusUnsupportedOp).
    let bl = [1, s.k, 1, 1];
    let (z, b) = (data(numel(&yl), 44), data(s.k, 45));
    let (zp, bp, yp) = (dev(&to_nhwc(&z, &yl)), dev(&b), zeros::<f32>(numel(&yl)));
    let (xnp, wnp) = (dev(&to_nhwc(&x, &xl)), dev(&to_nhwc(&w, &wl)));
    let i = |v: &[usize]| J::A(v.iter().map(|&x| J::I(x as i128)).collect());
    let executor = J::O(vec![
        ("name", s_("ConvBiasResAddActivForwardExecutor")),
        ("x_tensor", graph_tensor_nhwc(1, &xl)),
        ("w_tensor", graph_tensor_nhwc(2, &wl)),
        (
            "convolution",
            J::O(vec![
                ("spatial_dims", J::I(2)),
                ("dilations", i(&s.dil)),
                ("filter_dtrides", i(&s.stride)),
                ("pre_paddings", i(&s.pad)),
                ("post_paddings", i(&s.pad)),
                ("comp_type", s_("miopenFloat")),
                ("mode", s_("miopenConvolution")),
            ]),
        ),
        ("group_count", J::I(s.g as i128)),
        ("z_tensor", graph_tensor_nhwc(3, &yl)),
        ("bias_tensor", graph_tensor(4, &bl)),
        ("y_tensor", graph_tensor_nhwc(5, &yl)),
        ("alpha1", J::F(1.0)),
        ("alpha2", J::F(1.0)),
        ("activation_alpha", J::F(1.0)),
    ]);
    let plan = plan_from(&plan_json(executor.clone()).bytes()).expect("MIOpen's fused plan");
    assert_eq!(get_i64(plan, MIOPEN_ATTR_EXECUTION_PLAN_WORKSPACE_SIZE), 0);
    ok(execute(h, plan, &[(1, xnp), (2, wnp), (3, zp), (4, bp), (5, yp)], 0));
    let sp = yl[2] * yl[3];
    let want: Vec<f32> =
        ref_fwd(&s, &x, &w).iter().enumerate().map(|(i, v)| (v + z[i] + b[ch(i, s.k, sp)]).max(0.0)).collect();
    close(&peek::<f32>(yp, want.len()), &to_nhwc(&want, &yl), 1e-4);
    // A tensor missing from the variant pack.
    assert_eq!(execute(h, plan, &[(1, xnp), (2, wnp), (3, zp), (5, yp)], 0), miopenStatusBadParm);
    destroy(plan);
    let nchw = executor
        .clone()
        .with("x_tensor", graph_tensor(1, &xl))
        .with("w_tensor", graph_tensor(2, &wl))
        .with("z_tensor", graph_tensor(3, &yl))
        .with("y_tensor", graph_tensor(5, &yl));
    let plan = plan_from(&plan_json(nchw).bytes()).expect("MIOpen's fused plan, NCHW");
    assert_eq!(execute(h, plan, &[(1, xp), (2, wp), (3, zp), (4, bp), (5, yp)], 0), miopenStatusUnsupportedOp);
    destroy(plan);

    // Refusals: another version; an executor MIOpen does not have; a member missing.
    let bytes = plan_json(executor.clone()).bytes();
    let v2 = plan_json(executor.clone())
        .with("header", J::O(vec![("magic_number", J::I(0xa4c9_c159_7ed9_e1ac)), ("version", J::I(2))]));
    assert_eq!(plan_from(&v2.bytes()), Err(miopenStatusVersionMismatch));
    assert_eq!(
        plan_from(&plan_json(executor.with("name", s_("ConvBiasActivForwardExecutor"))).bytes()),
        Err(miopenStatusUnknownError)
    );
    assert_eq!(plan_from(&plan_json(executor.without("alpha2")).bytes()), Err(miopenStatusUnknownError));
    assert_eq!(plan_from(&plan_json(executor).without("engine_cfg").bytes()), Err(miopenStatusUnknownError));
    assert!(plan_from(&bytes).is_ok_and(|p| {
        destroy(p);
        true
    }));

    for p in [xp, wp, zp, bp, yp, xnp, wnp] {
        free(p);
    }
    ok(unsafe { miopenDestroy(h) });
}

/// `conv_solution` with its tensors in the order `ids` and no kernels.
fn conv_solution_in(s: &Shape, ids: &[u32], perf_cfg: Option<&str>) -> J {
    let t = |id| {
        if id == miopenTensorConvolutionX {
            tensor_json(&s.xl())
        } else if id == miopenTensorConvolutionW {
            tensor_json(&s.wl())
        } else {
            tensor_json(&s.yl())
        }
    };
    let tensors: Vec<(u32, J)> = ids.iter().map(|&id| (id, t(id))).collect();
    let p = single(problem_json(miopenProblemDirectionForward, &tensors, 0, conv_json(s)));
    let j = solution_json("ConvBinWinogradRxSf2x3g1", 0, p).without("kernels").without("binaries");
    match perf_cfg {
        Some(c) => j.with("perf_cfg", s_(c)),
        None => j.without("perf_cfg"),
    }
}

fn save(sol: miopenSolution_t) -> Result<Vec<u8>, u32> {
    let mut size = 0usize;
    match unsafe { miopenGetSolutionSize(sol, &mut size) } {
        0 => {}
        e => return Err(e),
    }
    let mut out = vec![0u8; size];
    match unsafe { miopenSaveSolution(sol, out.as_mut_ptr().cast()) } {
        0 => Ok(out),
        e => Err(e),
    }
}

/// MIOpen's solutions saved again are MIOpen's bytes: `perf_cfg` kept, the tensors in the order MIOpen's
/// `std::unordered_map` gives after emplacing them as read (for argument ids 1, 2, 3 in 13 buckets, the reverse);
/// one with kernels loads and is not saved again (`miopenStatusInvalidValue`, `solution.cpp:740-744`).
#[test]
fn solution_bytes() {
    let s = shape();
    let (x, w, y) = (miopenTensorConvolutionX, miopenTensorConvolutionW, miopenTensorConvolutionY);
    for cfg in [Some("64,16,1,1"), None] {
        let sol = load(&conv_solution_in(&s, &[x, w, y], cfg).bytes()).expect("loads");
        assert_eq!(save(sol).expect("saves"), conv_solution_in(&s, &[y, w, x], cfg).bytes());
        let again = load(&save(sol).unwrap()).expect("loads again");
        assert_eq!(save(again).unwrap(), conv_solution_in(&s, &[x, w, y], cfg).bytes());
        ok(unsafe { miopenDestroySolution(again) });
        ok(unsafe { miopenDestroySolution(sol) });
    }
    let sol = load(&conv_solution(&s, miopenProblemDirectionForward, "ConvBinWinogradRxSf2x3g1", 0).bytes()).unwrap();
    assert_eq!(save(sol), Err(miopenStatusInvalidValue));
    let mut id = 0u64;
    ok(unsafe { miopenGetSolutionSolverId(sol, &mut id) });
    assert_eq!(id, 84);
    ok(unsafe { miopenDestroySolution(sol) });
    // A solver MIOpen 7.2.4 does not name is saved as `solver::Id::ToString` of the invalid id.
    let unknown = conv_solution_in(&s, &[x, w, y], None).with("solver", s_("NoSuchSolver"));
    let sol = load(&unknown.bytes()).unwrap();
    let want = conv_solution_in(&s, &[y, w, x], None).with("solver", s_("INVALID_SOLVER_ID_0"));
    assert_eq!(save(sol).unwrap(), want.bytes());
    ok(unsafe { miopenDestroySolution(sol) });
    // Kernels without binaries are not read (`solution.cpp:849`); a kernel of a program not there is refused.
    let no_bin = conv_solution(&s, miopenProblemDirectionForward, "ConvBinWinogradRxSf2x3g1", 0).without("binaries");
    let sol = load(&no_bin.bytes()).unwrap();
    assert!(save(sol).is_ok());
    ok(unsafe { miopenDestroySolution(sol) });
    let bad =
        conv_solution(&s, miopenProblemDirectionForward, "ConvBinWinogradRxSf2x3g1", 0).with("binaries", J::A(vec![]));
    assert_eq!(load(&bad.bytes()).err(), Some(miopenStatusUnknownError));
}

/// A solution Find gives saves as MIOpen's would: the problem's tensors in the order of its map filled X, W, Y (the
/// reverse), the solver's registry name, its time and workspace, no tuning and no kernels (zlocm has no AMD code
/// objects to attach, with or without `miopenSetFindOptionAttachBinaries`).
#[test]
fn found_solution_bytes() {
    let Some(h) = handle() else { return };
    let s = shape();
    let mut c = null_mut();
    ok(unsafe { miopenCreateConvolutionDescriptor(&mut c) });
    let i = |v: &[usize]| v.iter().map(|&x| x as i32).collect::<Vec<_>>();
    let (p, st, d) = (i(&s.pad), i(&s.stride), i(&s.dil));
    let mode = miopenConvolutionMode_t::miopenConvolution;
    ok(unsafe { miopenInitConvolutionNdDescriptor(c, p.len() as i32, p.as_ptr(), st.as_ptr(), d.as_ptr(), mode) });
    ok(unsafe { miopenSetConvolutionGroupCount(c, s.g as i32) });
    let mut prob = null_mut();
    ok(unsafe { miopenCreateConvProblem(&mut prob, c, miopenProblemDirectionForward) });
    let (x, w, y) = (miopenTensorConvolutionX, miopenTensorConvolutionW, miopenTensorConvolutionY);
    for (id, lens) in [(x, s.xl()), (w, s.wl()), (y, s.yl())] {
        ok(unsafe { miopenSetProblemTensorDescriptor(prob, id, f32_tensor(&lens)) });
    }
    let mut opts = null_mut();
    ok(unsafe { miopenCreateFindOptions(&mut opts) });
    ok(unsafe { miopenSetFindOptionAttachBinaries(opts, 1) });
    let (mut sols, mut n) = ([null_mut(); 8], 0usize);
    ok(unsafe { miopenFindSolutions(h, prob, opts, sols.as_mut_ptr(), &mut n, sols.len()) });
    // The registry names of the forward solvers zlocm reports (`solvers.rs`).
    let names = [
        (11, "ConvOclDirectFwd"),
        (34, "fft"),
        (53, "ConvBinWinogradRxSf2x3"),
        (84, "ConvBinWinogradRxSf2x3g1"),
        (85, "ConvDirectNaiveConvFwd"),
        (88, "GemmFwd1x1_0_1"),
        (91, "GemmFwdRest"),
        (128, "ConvHipImplicitGemmFwdXdlops"),
        (137, "ConvHipImplicitGemmGroupFwdXdlops"),
    ];
    assert!(n > 0);
    for &sol in &sols[..n] {
        let (mut id, mut time, mut ws) = (0u64, 0f32, 0usize);
        ok(unsafe { miopenGetSolutionSolverId(sol, &mut id) });
        ok(unsafe { miopenGetSolutionTime(sol, &mut time) });
        ok(unsafe { miopenGetSolutionWorkspaceSize(sol, &mut ws) });
        let name = names.iter().find(|e| e.0 == id).expect("a known solver").1;
        let want = conv_solution_in(&s, &[y, w, x], None)
            .with("solver", s_(name))
            .with("time", J::F(f64::from(time)))
            .with("workspace", J::I(ws as i128));
        assert_eq!(save(sol).unwrap(), want.bytes(), "{name}");
        ok(unsafe { miopenDestroySolution(sol) });
    }
    ok(unsafe { miopenDestroyFindOptions(opts) });
    ok(unsafe { miopenDestroyProblem(prob) });
    ok(unsafe { miopenDestroyConvolutionDescriptor(c) });
}
