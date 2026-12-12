//! The find 2.0 API's operators other than convolutions: their descriptors, argument ids, Find and Run.
//!
//! Activation, bias and batch normalization problems (which MIOpen's Find refuses unless fused) run as a fusion plan
//! of one operator; softmax problems run `softmax_forward` or `softmax_backward`; attention problems run `mha::run`.

use crate::activation::{Activation, activation};
use crate::conv::ConvDesc;
use crate::entry::{BAD_PARM, R, Status};
use crate::find::{Container, FindBuffers, FindOptions, Problem, RunArgs, Solution, arg, make_problem, ser, solver};
use crate::handle::Handle;
use crate::mha::{self, MhaDesc, mha};
use crate::softmax::{Softmax, softmax, softmax_backward, softmax_forward};
use crate::tensor::TensorDesc;
use std::collections::HashMap;
use zlocm_dnn_sys::miopenProblemDirection_t::*;
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_dnn_sys::miopenTensorArgumentId_t::*;
use zlocm_dnn_sys::*;

/// A problem's operator, a copy of its descriptor.
#[derive(Clone, Debug, PartialEq)]
pub enum Operator {
    Conv(ConvDesc),
    Activation(Activation),
    Bias,
    Batchnorm { mode: u32, running: bool },
    Softmax(Softmax),
    Mha(MhaDesc),
}

/// The input argument of an activation, softmax or attention problem.
pub fn input_id(op: &Operator, dir: u32) -> u32 {
    match op {
        Operator::Activation(_) if dir == miopenProblemDirectionForward => miopenTensorActivationX,
        Operator::Activation(_) => miopenTensorActivationDY,
        Operator::Softmax(_) => miopenTensorSoftmaxX,
        Operator::Mha(_) => miopenTensorMhaK,
        _ => miopenTensorArgumentIdInvalid,
    }
}

/// The output argument of an activation, softmax or attention problem.
pub fn output_id(op: &Operator, dir: u32) -> u32 {
    match op {
        Operator::Activation(_) if dir == miopenProblemDirectionForward => miopenTensorActivationY,
        Operator::Activation(_) => miopenTensorActivationDX,
        Operator::Softmax(_) => miopenTensorSoftmaxY,
        Operator::Mha(_) => miopenTensorMhaO,
        _ => miopenTensorArgumentIdInvalid,
    }
}

pub fn miopenCreateActivationProblem(
    out: Option<&mut miopenProblem_t>,
    d: miopenActivationDescriptor_t,
    dir: miopenProblemDirection_t::Type,
) -> Status {
    match activation(d) {
        Ok(a) => make_problem(out, Operator::Activation(*a), dir),
        Err(e) => e,
    }
}

pub fn miopenCreateSoftmaxProblem(
    out: Option<&mut miopenProblem_t>,
    d: miopenSoftmaxDescriptor_t,
    dir: miopenProblemDirection_t::Type,
) -> Status {
    match softmax(d) {
        Ok(s) => make_problem(out, Operator::Softmax(*s), dir),
        Err(e) => e,
    }
}

pub fn miopenCreateMhaProblem(
    out: Option<&mut miopenProblem_t>,
    d: miopenMhaDescriptor_t,
    dir: miopenProblemDirection_t::Type,
) -> Status {
    match mha(d) {
        Ok(m) => make_problem(out, Operator::Mha(*m), dir),
        Err(e) => e,
    }
}

/// The ids of an attention problem's descriptors.
fn mha_descs(p: &Problem) -> HashMap<u32, &TensorDesc> {
    p.tensors.iter().map(|(&id, d)| (id, d)).collect()
}

fn mha_backward(p: &Problem) -> R<bool> {
    match p.dir {
        miopenProblemDirectionForward => Ok(false),
        miopenProblemDirectionBackward => Ok(true),
        _ => Err(BAD_PARM),
    }
}

/// One solution of a problem, timed by running it once on Find's buffers.
pub fn find(h: &mut Handle, p: &Problem, o: &FindOptions, max: usize) -> R<Vec<Solution>> {
    let one = |solver, workspace| Solution { problem: Container::Single(p.clone()), solver, time: 0.0, workspace };
    let mut s = match &p.op {
        Operator::Activation(_) | Operator::Bias | Operator::Batchnorm { .. } => {
            let mut v = crate::fusion::find_fused(h, std::slice::from_ref(p), o, max)?;
            for s in &mut v {
                s.problem = Container::Single(p.clone());
                s.solver = match p.op {
                    Operator::Activation(_) => solver::ACTIVATION,
                    Operator::Bias => solver::BIAS,
                    _ => solver::BATCHNORM,
                };
            }
            return Ok(v);
        }
        Operator::Softmax(_) => {
            check_softmax(p)?;
            one(solver::SOFTMAX, 0)
        }
        Operator::Mha(_) => {
            let backward = mha_backward(p)?;
            let descs = mha_descs(p);
            match mha::check(backward, &descs) {
                // No solver applies: MIOpen finds no solution.
                Err(miopenStatusUnsupportedOp) => return Ok(vec![]),
                r => r?,
            }
            // MIOpen reports its attention solvers at 1 ms without running them.
            let s = one(
                if backward { solver::MHA_BACKWARD } else { solver::MHA_FORWARD },
                mha::workspace(backward, &descs),
            );
            return Ok(if max == 0 { vec![] } else { vec![Solution { time: 1.0, ..s }] });
        }
        Operator::Conv(_) => return Err(BAD_PARM),
    };
    // Time one run on Find's buffers.
    let tensors: Vec<(u32, &TensorDesc)> = p.tensors.iter().map(|(&id, d)| (id, d)).collect();
    let bufs = FindBuffers::new(h, o, &tensors)?;
    let args: RunArgs = bufs.ptrs.iter().map(|(&id, &ptr)| (id, crate::find::RunArg { desc: None, ptr })).collect();
    let ws = if s.workspace > 0 { Some(h.scratch(s.workspace)?) } else { None };
    let (wsp, wss) = ws.as_ref().map_or((0, 0), |w| (w.ptr, s.workspace));
    s.time = h.measure(|h| run(h, &s, p, &args, wsp, wss))?;
    Ok(if max == 0 { vec![] } else { vec![s] })
}

fn check_softmax(p: &Problem) -> R {
    let ids: &[u32] = match p.dir {
        miopenProblemDirectionForward => &[miopenTensorSoftmaxX, miopenTensorSoftmaxY],
        miopenProblemDirectionBackward => &[miopenTensorSoftmaxY, miopenTensorSoftmaxDY, miopenTensorSoftmaxDX],
        _ => return Err(BAD_PARM),
    };
    for &id in ids {
        p.tensor(id)?;
    }
    Ok(())
}

pub fn run(h: &mut Handle, s: &Solution, p: &Problem, a: &RunArgs, ws: u64, wss: usize) -> R {
    match &p.op {
        Operator::Activation(_) | Operator::Bias | Operator::Batchnorm { .. } => {
            crate::fusion::run_fused(h, std::slice::from_ref(p), a, ws, wss)
        }
        Operator::Softmax(sm) => {
            if p.dir == miopenProblemDirectionForward {
                let ((x, xp), (y, yp)) = (arg(a, p, miopenTensorSoftmaxX)?, arg(a, p, miopenTensorSoftmaxY)?);
                h.timed(|h| softmax_forward(h, sm.alpha, &x, xp, sm.beta, &y, yp, sm.algorithm, sm.mode))
            } else {
                let (y, yp) = arg(a, p, miopenTensorSoftmaxY)?;
                let (dy, dyp) = arg(a, p, miopenTensorSoftmaxDY)?;
                let (dx, dxp) = arg(a, p, miopenTensorSoftmaxDX)?;
                h.timed(|h| softmax_backward(h, sm.alpha, &y, yp, &dy, dyp, sm.beta, &dx, dxp, sm.algorithm, sm.mode))
            }
        }
        Operator::Mha(m) => {
            let backward = s.solver == solver::MHA_BACKWARD;
            // Each argument with its descriptor (its own, else the problem's); the mask has none (a host value).
            let mut descs: HashMap<u32, (Option<TensorDesc>, u64)> = HashMap::new();
            for (&id, r) in a {
                let d = r.desc.clone().or_else(|| p.tensors.get(&id).cloned());
                descs.insert(id, (d, r.ptr));
            }
            let args: mha::Args =
                descs.iter().map(|(&id, (d, ptr))| (id, (d.as_ref(), *ptr as *mut std::ffi::c_void))).collect();
            h.timed(|h| mha::run(h, m, backward, &args, ws as *mut std::ffi::c_void, wss))
        }
        Operator::Conv(_) => Err(miopenStatusInternalError),
    }
}

pub fn save_operator(w: &mut ser::W, op: &Operator) {
    match op {
        Operator::Conv(c) => {
            w.u32(0);
            w.conv(c);
        }
        Operator::Bias => w.u32(1),
        Operator::Batchnorm { mode, running } => {
            w.u32(2);
            w.u32(*mode);
            w.u32(u32::from(*running));
        }
        Operator::Activation(a) => {
            w.u32(3);
            w.u32(a.mode);
            for v in [a.alpha, a.beta, a.gamma] {
                w.f64(v);
            }
        }
        Operator::Softmax(s) => {
            w.u32(4);
            w.f64(f64::from(s.alpha));
            w.f64(f64::from(s.beta));
            w.u32(s.algorithm);
            w.u32(s.mode);
        }
        Operator::Mha(m) => {
            w.u32(5);
            w.f64(f64::from(m.scale));
        }
    }
}

pub fn load_operator(r: &mut ser::Rd) -> Option<Operator> {
    Some(match r.u32()? {
        0 => Operator::Conv(r.conv()?),
        1 => Operator::Bias,
        2 => Operator::Batchnorm { mode: r.u32()?, running: r.u32()? != 0 },
        3 => Operator::Activation(Activation { mode: r.u32()?, alpha: r.f64()?, beta: r.f64()?, gamma: r.f64()? }),
        4 => Operator::Softmax(Softmax {
            alpha: r.f64()? as f32,
            beta: r.f64()? as f32,
            algorithm: r.u32()?,
            mode: r.u32()?,
        }),
        5 => Operator::Mha(MhaDesc { scale: r.f64()? as f32 }),
        _ => return None,
    })
}
