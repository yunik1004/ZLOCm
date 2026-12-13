//! zlocm-dnn (`find`): MIOpen's find 2.0 API against a CPU reference: convolution problems in each direction (and
//! transposed) found with preallocated or Find-allocated buffers, each solution run with `miopenRunSolution`
//! (with the problem's descriptors and with descriptors given at run time); find options (order, workspace limit),
//! solutions saved and loaded, solver ids, tuning policies, and refusals. Fails without a CUDA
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
use std::ptr::{null, null_mut};
use zlocm_dnn::*;

fn conv_desc(s: &Shape, mode: u32) -> miopenConvolutionDescriptor_t {
    let mut c = null_mut();
    ok(unsafe { miopenCreateConvolutionDescriptor(&mut c) });
    let i = |v: &[usize]| v.iter().map(|&x| x as i32).collect::<Vec<_>>();
    let (p, st, d) = (i(&s.pad), i(&s.stride), i(&s.dil));
    ok(unsafe { miopenInitConvolutionNdDescriptor(c, p.len() as i32, p.as_ptr(), st.as_ptr(), d.as_ptr(), mode) });
    ok(unsafe { miopenSetConvolutionGroupCount(c, s.g as i32) });
    c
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

/// Finds the solutions of `p` (preallocating the buffers when `pre`), runs each, and checks the output.
#[allow(clippy::too_many_arguments)]
fn find_and_run(
    h: miopenHandle_t,
    p: miopenProblem_t,
    args: &[(u32, miopenTensorDescriptor_t, *mut c_void)],
    out: (*mut c_void, usize),
    want: &[f32],
    pre: bool,
) -> usize {
    let mut o = null_mut();
    ok(unsafe { miopenCreateFindOptions(&mut o) });
    if pre {
        for &(id, _, ptr) in args {
            ok(unsafe { miopenSetFindOptionPreallocatedTensor(o, id, ptr) });
        }
    }
    let mut sols = [null_mut(); 16];
    let mut n = 0;
    ok(unsafe { miopenFindSolutions(h, p, o, sols.as_mut_ptr(), &mut n, sols.len()) });
    assert!(n >= 2, "cuDNN's and the direct kernels'");
    let mut last = -1f32;
    for (i, &s) in sols[..n].iter().enumerate() {
        let (mut ws, mut t, mut id) = (0, 0f32, 0u64);
        ok(unsafe { miopenGetSolutionWorkspaceSize(s, &mut ws) });
        ok(unsafe { miopenGetSolutionTime(s, &mut t) });
        ok(unsafe { miopenGetSolutionSolverId(s, &mut id) });
        assert!(t >= last, "ordered by time");
        last = t;
        let mut algo = 9;
        ok(unsafe { miopenGetSolverIdConvAlgorithm(id, &mut algo) });
        assert!(algo <= 5);
        let wsp = zeros::<u8>(ws.max(1));
        // Odd solutions get their descriptors at run time.
        let targs: Vec<miopenTensorArgument_t> = args
            .iter()
            .map(|(id, d, ptr)| miopenTensorArgument_t {
                id: *id,
                descriptor: if i % 2 == 1 { d as *const _ as *mut _ } else { null_mut() },
                buffer: *ptr,
            })
            .collect();
        ok(unsafe { miopenRunSolution(h, s, targs.len(), targs.as_ptr(), wsp, ws) });
        close(&peek::<f32>(out.0, out.1), want, 1e-4);
        if ws > 0 {
            assert_eq!(unsafe { miopenRunSolution(h, s, targs.len(), targs.as_ptr(), wsp, ws - 1) }, 3);
        }
        free(wsp);
    }
    // Saved and loaded, a solution runs the same.
    let mut size = 0;
    ok(unsafe { miopenGetSolutionSize(sols[0], &mut size) });
    let mut blob = vec![0i8; size];
    ok(unsafe { miopenSaveSolution(sols[0], blob.as_mut_ptr()) });
    let mut loaded = null_mut();
    ok(unsafe { miopenLoadSolution(&mut loaded, blob.as_ptr(), size) });
    let (mut a, mut b) = (0u64, 0u64);
    ok(unsafe { miopenGetSolutionSolverId(sols[0], &mut a) });
    ok(unsafe { miopenGetSolutionSolverId(loaded, &mut b) });
    assert_eq!(a, b);
    // Truncated MessagePack: nlohmann's parse error.
    assert_eq!(unsafe { miopenLoadSolution(&mut loaded, blob.as_ptr(), size - 1) }, 7);
    ok(unsafe { miopenDestroySolution(loaded) });
    for &s in &sols[..n] {
        ok(unsafe { miopenDestroySolution(s) });
    }
    ok(unsafe { miopenDestroyFindOptions(o) });
    n
}

#[test]
fn convolution_problems() {
    let Some(h) = handle() else { return };
    let s = shape();
    let (xl, wl, yl) = (s.xl(), s.wl(), s.yl());
    let (x, w, dy) = (data(numel(&xl), 1), data(numel(&wl), 2), data(numel(&yl), 3));
    let (xd, wd, yd) = (f32_tensor(&xl), f32_tensor(&wl), f32_tensor(&yl));
    let c = conv_desc(&s, 0);
    let (xp, wp, yp) = (dev(&x), dev(&w), dev(&dy));
    for (dir, want, out) in [
        (miopenProblemDirection_t::miopenProblemDirectionForward, ref_fwd(&s, &x, &w), "y"),
        (miopenProblemDirection_t::miopenProblemDirectionBackward, ref_bwd_data(&s, &dy, &w), "x"),
        (miopenProblemDirection_t::miopenProblemDirectionBackwardWeights, ref_bwd_weights(&s, &dy, &x), "w"),
    ] {
        let mut p = null_mut();
        ok(unsafe { miopenCreateConvProblem(&mut p, c, dir) });
        ok(unsafe { miopenSetProblemTensorDescriptor(p, miopenTensorConvolutionX, xd) });
        ok(unsafe { miopenSetProblemTensorDescriptor(p, miopenTensorConvolutionW, wd) });
        assert_eq!(unsafe { miopenSetProblemTensorDescriptor(p, miopenTensorConvolutionW, wd) }, 3);
        // Two of three descriptors: Find refuses.
        let mut sol = null_mut();
        let mut n = 0;
        assert_eq!(unsafe { miopenFindSolutions(h, p, null_mut(), &mut sol, &mut n, 1) }, 2);
        ok(unsafe { miopenSetProblemTensorDescriptor(p, miopenTensorConvolutionY, yd) });
        let (xo, wo, yo) = (dev(&x), dev(&w), dev(&dy));
        let (o, len) = match out {
            "y" => (yo, yl.iter().product()),
            "x" => (xo, xl.iter().product()),
            _ => (wo, wl.iter().product()),
        };
        let args = [
            (miopenTensorConvolutionX, xd, xo),
            (miopenTensorConvolutionW, wd, wo),
            (miopenTensorConvolutionY, yd, yo),
        ];
        find_and_run(h, p, &args, (o, len), &want, out == "y");
        // A missing argument at run time.
        let mut o2 = null_mut();
        ok(unsafe { miopenCreateFindOptions(&mut o2) });
        ok(unsafe {
            miopenSetFindOptionResultsOrder(o2, miopenFindResultsOrder_t::miopenFindResultsOrderByWorkspaceSize)
        });
        ok(unsafe { miopenSetFindOptionWorkspaceLimit(o2, 0) });
        let mut sols = [null_mut(); 8];
        ok(unsafe { miopenFindSolutions(h, p, o2, sols.as_mut_ptr(), &mut n, 8) });
        for &sl in &sols[..n] {
            let mut ws = 1;
            ok(unsafe { miopenGetSolutionWorkspaceSize(sl, &mut ws) });
            assert_eq!(ws, 0, "within the workspace limit");
        }
        let two = [
            miopenTensorArgument_t { id: miopenTensorConvolutionX, descriptor: null_mut(), buffer: xo },
            miopenTensorArgument_t { id: miopenTensorConvolutionW, descriptor: null_mut(), buffer: wo },
        ];
        assert_eq!(unsafe { miopenRunSolution(h, sols[0], 2, two.as_ptr(), null_mut(), 0) }, 2);
        for &sl in &sols[..n] {
            ok(unsafe { miopenDestroySolution(sl) });
        }
        ok(unsafe { miopenDestroyFindOptions(o2) });
        for q in [xo, wo, yo] {
            free(q);
        }
        ok(unsafe { miopenDestroyProblem(p) });
    }
    for q in [xp, wp, yp] {
        free(q);
    }
    ok(unsafe { miopenDestroy(h) });
}

/// A transposed convolution's forward problem: the reference's backward data.
#[test]
fn transposed_problem() {
    let Some(h) = handle() else { return };
    let s = Shape {
        n: 1,
        c: 4,
        k: 2,
        g: 1,
        input: vec![5, 5],
        kernel: vec![3, 3],
        pad: vec![1, 1],
        stride: vec![1, 1],
        dil: vec![1, 1],
    };
    let (big, wl, small) = (s.xl(), s.wl(), s.yl());
    let c = conv_desc(&s, miopenConvolutionMode_t::miopenTranspose);
    let (ind, wd, outd) = (f32_tensor(&small), f32_tensor(&wl), f32_tensor(&big));
    let (inp, w) = (data(numel(&small), 7), data(numel(&wl), 8));
    let (ip, wp, op) = (dev(&inp), dev(&w), zeros::<f32>(numel(&big)));
    let mut p = null_mut();
    ok(unsafe { miopenCreateConvProblem(&mut p, c, miopenProblemDirection_t::miopenProblemDirectionForward) });
    ok(unsafe { miopenSetProblemTensorDescriptor(p, miopenTensorConvolutionX, ind) });
    ok(unsafe { miopenSetProblemTensorDescriptor(p, miopenTensorConvolutionW, wd) });
    ok(unsafe { miopenSetProblemTensorDescriptor(p, miopenTensorConvolutionY, outd) });
    let args =
        [(miopenTensorConvolutionX, ind, ip), (miopenTensorConvolutionW, wd, wp), (miopenTensorConvolutionY, outd, op)];
    find_and_run(h, p, &args, (op, numel(&big)), &ref_bwd_data(&s, &inp, &w), false);
    ok(unsafe { miopenDestroyProblem(p) });
    for q in [ip, wp, op] {
        free(q);
    }
    ok(unsafe { miopenDestroy(h) });
}

#[test]
fn options_policies_and_ids() {
    let Some(h) = handle() else { return };
    let mut v = 0;
    ok(unsafe { miopenGetTuningPolicy(h, &mut v) });
    assert_eq!(v, miopenTuningPolicy_t::miopenTuningPolicyNone);
    ok(unsafe { miopenSetTuningPolicy(h, miopenTuningPolicy_t::miopenTuningPolicySearch) });
    ok(unsafe { miopenGetTuningPolicy(h, &mut v) });
    assert_eq!(v, miopenTuningPolicy_t::miopenTuningPolicySearch);
    assert_eq!(unsafe { miopenSetTuningPolicy(h, 0) }, 3);
    assert_eq!(unsafe { miopenSetTuningPolicy(h, 6) }, 3);
    assert_eq!(unsafe { miopenGetTuningPolicy(h, null_mut()) }, 3);
    let mut o = null_mut();
    ok(unsafe { miopenCreateFindOptions(&mut o) });
    ok(unsafe { miopenSetFindOptionTuning(o, 1) });
    ok(unsafe { miopenSetFindOptionAttachBinaries(o, 1) });
    ok(unsafe { miopenSetFindOptionPreallocatedWorkspace(o, null_mut(), 0) });
    ok(unsafe { miopenDestroyFindOptions(o) });
    // MIOpen 7.2.4's registry (projects/miopen/src/solver.cpp): convolution solvers' algorithms; other primitives'
    // solvers, unused ids and ids outside it are invalid values.
    for (id, want) in [
        (7, Some(miopenConvAlgorithm_t::miopenConvolutionAlgoDirect)),
        (34, Some(miopenConvAlgorithm_t::miopenConvolutionAlgoFFT)),
        (53, Some(miopenConvAlgorithm_t::miopenConvolutionAlgoWinograd)),
        (91, Some(miopenConvAlgorithm_t::miopenConvolutionAlgoGEMM)),
        (128, Some(miopenConvAlgorithm_t::miopenConvolutionAlgoImplicitGEMM)),
        (0, None),
        (10, None),
        (106, None),
        (157, None),
        (3400, None),
    ] {
        let mut a = 9;
        let st = unsafe { miopenGetSolverIdConvAlgorithm(id, &mut a) };
        match want {
            Some(w) => assert_eq!((st, a), (0, w), "solver {id}"),
            None => assert_eq!(st, 2, "solver {id}"),
        }
    }
    let mut s = null_mut();
    assert_eq!(unsafe { miopenLoadSolution(&mut s, null(), 0) }, 3);
    // Neither zlocm's form nor MIOpen's MessagePack: the JSON library's error, as MIOpen.
    assert_eq!(unsafe { miopenLoadSolution(&mut s, c"garbage".as_ptr(), 7) }, 7);
    ok(unsafe { miopenDestroy(h) });
}
