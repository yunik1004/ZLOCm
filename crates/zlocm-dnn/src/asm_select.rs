//! MIOpen's assembly convolution kernels zlocm-dnn runs (`conv::asm`): the code objects it ships, and the launch a
//! solver makes on a problem.

use crate::conv::api::{Op, problem};
use crate::conv::desc::conv;
use crate::conv::view::View;
use crate::tensor::tensor;
use zlocm_dnn_sys::{miopenConvolutionDescriptor_t, miopenHandle_t, miopenTensorDescriptor_t};

/// Every code object, by the source file it was assembled from.
pub fn objects() -> &'static [(String, Vec<u8>)] {
    crate::conv::asm::objects()
}

/// The assembly kernel launches made in the process.
pub fn launches() -> u64 {
    crate::conv::asm::launches()
}

/// The code object file and kernel solver `id` (Winograd 37, 53, 84; GTC 107, 108, 110) launches on the problem
/// MIOpen's `op` (0 forward, 1 backward data, 2 backward weights) poses with tensors `a`, `w` and `b` in the order
/// of that call (forward x, w, y; backward dy, w, dx; backward weights dy, dw, x), on the handle's device; `None`
/// when the solver does not apply on gfx950.
pub fn kernel(
    h: miopenHandle_t,
    op: u32,
    a: miopenTensorDescriptor_t,
    w: miopenTensorDescriptor_t,
    b: miopenTensorDescriptor_t,
    c: miopenConvolutionDescriptor_t,
    id: u64,
) -> Option<(String, String)> {
    let cus = crate::newop::compute_units(crate::handle::handle(h).ok()?).ok()?;
    let op = match op {
        0 => Op::Forward,
        1 => Op::BackwardData,
        _ => Op::BackwardWeights,
    };
    let p = problem(op, conv(c).ok()?, tensor(a).ok()?, tensor(w).ok()?, tensor(b).ok()?).ok()?;
    crate::conv::gfx950::applicable_one(&p, id, cus)?;
    let v = View::of(&p);
    let l = match id {
        37 | 53 | 84 => crate::conv::wino::launch(id, &v, cus),
        107 | 108 | 110 => crate::conv::gtc::plan(&v, cus)?.launch,
        _ => return None,
    };
    Some((l.file, l.name))
}

fn dir_of(op: u32) -> crate::conv::algo::Dir {
    use crate::conv::algo::Dir;
    match op {
        0 => Dir::Fwd,
        1 => Dir::BwdData,
        _ => Dir::BwdFilter,
    }
}

/// The kernels of the config list of GTC solver `op` (0 forward 107, 1 backward data 108, 2 backward weights 110),
/// in list order, with each config's data type.
pub fn gtc_kernels(op: u32) -> Vec<(String, u32)> {
    let dir = dir_of(op);
    crate::conv::gtc::configs(dir).iter().map(|c| (c.name(dir), c.prec)).collect()
}

/// Whether the config of kernel `name` (of `gtc_kernels(op)`) is valid on the problem posed as in `kernel`.
pub fn gtc_valid(
    op: u32,
    a: miopenTensorDescriptor_t,
    w: miopenTensorDescriptor_t,
    b: miopenTensorDescriptor_t,
    c: miopenConvolutionDescriptor_t,
    name: &str,
) -> bool {
    let dir = dir_of(op);
    let Some(cfg) = crate::conv::gtc::configs(dir).iter().find(|g| g.name(dir) == name) else { return false };
    let o = [Op::Forward, Op::BackwardData, Op::BackwardWeights][op.min(2) as usize];
    let p = (|| problem(o, conv(c).ok()?, tensor(a).ok()?, tensor(w).ok()?, tensor(b).ok()?).ok())();
    p.is_some_and(|p| crate::conv::gtc::valid(&View::of(&p), cfg))
}

/// Makes the calling thread's GTC runs of `op`'s direction take the config of kernel `name` (of `gtc_kernels(op)`)
/// instead of the default, as a perf-db entry would; `None` restores the default. False when no config has that
/// name.
pub fn gtc_force(op: u32, name: Option<&str>) -> bool {
    let dir = dir_of(op);
    let cfg = match name {
        Some(n) => match crate::conv::gtc::configs(dir).iter().find(|g| g.name(dir) == n) {
            Some(c) => Some(*c),
            None => return false,
        },
        None => None,
    };
    crate::conv::gtc::force(dir, cfg);
    true
}
