//! The find 2.0 API's operators other than convolutions: their descriptors, argument ids, Find and Run.
//!
//! Activation, bias and batch normalization problems alone are `miopenStatusNotImplemented` in Find and Run, as in
//! MIOpen (`projects/miopen/src/problem.cpp` `Problem::FindSolutions`, `solution.cpp` `Solution::Run`); fused they
//! are fusion plans (`crate::fusion`). Softmax problems run `softmax_forward` or `softmax_backward`; attention
//! problems run `mha::run`.

use crate::activation::{Activation, activation};
use crate::conv::ConvDesc;
use crate::entry::{BAD_PARM, R, Status};
use crate::find::{Container, Problem, RunArgs, Solution, arg, make_problem, solver};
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
    p.tensors.iter().collect()
}

fn mha_backward(p: &Problem) -> R<bool> {
    match p.dir {
        miopenProblemDirectionForward => Ok(false),
        miopenProblemDirectionBackward => Ok(true),
        _ => Err(BAD_PARM),
    }
}

/// The id of MIOpen's solver of the problem `p` (`crate::solvers::ids`): an activation's `ActivFwdSolver0` or
/// `ActivBwdSolver0`, a batch normalization's of its direction and mode (0 per activation, else spatial), `Softmax`,
/// `MhaForward` or `MhaBackward`; a bias's lies outside MIOpen's registry, which has none.
pub fn op_solver(p: &Problem) -> u64 {
    let fwd = p.dir == miopenProblemDirectionForward;
    match &p.op {
        Operator::Activation(_) => {
            if fwd {
                solver::ACTIVATION_FORWARD
            } else {
                solver::ACTIVATION_BACKWARD
            }
        }
        Operator::Bias => solver::BIAS,
        Operator::Batchnorm { mode, .. } => match (p.dir, *mode == 0) {
            (miopenProblemDirectionForward, true) => solver::BATCHNORM_TRAINING_PER_ACTIVATION,
            (miopenProblemDirectionForward, false) => solver::BATCHNORM_TRAINING_SPATIAL,
            (miopenProblemDirectionBackward, true) => solver::BATCHNORM_BACKWARD_PER_ACTIVATION,
            (miopenProblemDirectionBackward, false) => solver::BATCHNORM_BACKWARD_SPATIAL,
            _ => solver::BATCHNORM_INFERENCE,
        },
        Operator::Softmax(_) => solver::SOFTMAX,
        Operator::Mha(_) => {
            if fwd {
                solver::MHA_FORWARD
            } else {
                solver::MHA_BACKWARD
            }
        }
        Operator::Conv(_) => 0,
    }
}

/// The solutions of a problem as MIOpen's Find reports them, at most `max`.
pub fn find(p: &Problem, max: usize) -> R<Vec<Solution>> {
    let one = |solver, workspace| Solution::new(Container::Single(p.clone()), solver, 0.0, workspace);
    match &p.op {
        Operator::Activation(_) | Operator::Bias | Operator::Batchnorm { .. } => Err(miopenStatusNotImplemented),
        Operator::Softmax(sm) => {
            check_softmax(p)?;
            // MIOpen reports its softmax solvers at fixed times without running them.
            let forward = p.dir == miopenProblemDirectionForward;
            let (x, y) = if forward {
                (p.tensor(miopenTensorSoftmaxX)?, p.tensor(miopenTensorSoftmaxY)?)
            } else {
                (p.tensor(miopenTensorSoftmaxY)?, p.tensor(miopenTensorSoftmaxDX)?)
            };
            let found = crate::softmax::find_solvers(forward, sm, x, y);
            Ok(found.into_iter().take(max).map(|(id, time)| Solution { time, ..one(id, 0) }).collect())
        }
        Operator::Mha(_) => {
            let backward = mha_backward(p)?;
            // `MhaForward` / `MhaBackward`, MIOpen's only attention solvers, are off when their switch is set false
            // (`mha_solver_forward.cpp:83`, `mha_solver_backward.cpp:96`).
            if crate::env::disabled(if backward {
                "MIOPEN_DEBUG_ATTN_NAIVE_BWD"
            } else {
                "MIOPEN_DEBUG_ATTN_NAIVE_FWD"
            }) {
                return Ok(vec![]);
            }
            let descs = mha_descs(p);
            match mha::check(backward, &descs) {
                // No solver applies: MIOpen finds no solution.
                Err(miopenStatusUnsupportedOp) => return Ok(vec![]),
                r => r?,
            }
            // MIOpen reports its attention solvers at 1 ms without running them.
            let s = one(op_solver(p), mha::workspace(backward, &descs));
            Ok(if max == 0 { vec![] } else { vec![Solution { time: 1.0, ..s }] })
        }
        Operator::Conv(_) => Err(BAD_PARM),
    }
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

/// Runs problem `p` as solver `solver`'s solution.
pub fn run(h: &mut Handle, p: &Problem, solver: u64, a: &RunArgs, ws: u64, wss: usize) -> R {
    match &p.op {
        Operator::Activation(_) | Operator::Bias | Operator::Batchnorm { .. } => Err(miopenStatusNotImplemented),
        Operator::Softmax(sm) => {
            if p.dir == miopenProblemDirectionForward {
                let ((x, xp), (y, yp)) = (arg(a, p, miopenTensorSoftmaxX)?, arg(a, p, miopenTensorSoftmaxY)?);
                h.timed(|h| softmax_forward(h, sm.alpha, &x, xp, sm.beta, &y, yp, sm.algorithm, sm.mode, Some(solver)))
            } else {
                let (y, yp) = arg(a, p, miopenTensorSoftmaxY)?;
                let (dy, dyp) = arg(a, p, miopenTensorSoftmaxDY)?;
                let (dx, dxp) = arg(a, p, miopenTensorSoftmaxDX)?;
                h.timed(|h| softmax_backward(h, sm.alpha, &y, yp, &dy, dyp, sm.beta, &dx, dxp, sm.algorithm, sm.mode))
            }
        }
        Operator::Mha(m) => {
            let backward = mha_backward(p)?;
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
