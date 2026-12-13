//! MIOpen's tensor reduction (add, multiply, minimum, maximum, absolute maximum, average, L1 and L2 norms) on the
//! kernels of `ops_reduce.cu`, which compute as MIOpen 7.2.4's legacy composable-kernel reduction: in the
//! descriptor's compute type (float, half, double, int8 or int32), the source and destination types converted from
//! and to it.

use crate::entry::{R, Status, check, deref, status};
use crate::handle::{Handle, handle};
use crate::kernels::launch;
use crate::object::{self, Kind};
use crate::ops::{REDUCE, addr, factor};
use crate::tensor::{TensorDesc, tensor};
use std::ffi::c_void;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenIndicesType_t::*;
use zlocm_dnn_sys::miopenNanPropagation_t::*;
use zlocm_dnn_sys::miopenReduceTensorIndices_t::*;
use zlocm_dnn_sys::miopenReduceTensorOp_t::*;
use zlocm_dnn_sys::*;
use zlocm_kernels::Shape;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reduce {
    pub op: u32,
    pub comp: u32,
    pub nan: u32,
    pub indices: u32,
    pub index_type: u32,
}

impl Kind for Reduce {
    const TAG: u64 = 0x7a6c_6f63_6d72_6564;
}

impl Default for Reduce {
    fn default() -> Self {
        Self {
            op: MIOPEN_REDUCE_TENSOR_ADD,
            comp: miopenFloat,
            nan: MIOPEN_NOT_PROPAGATE_NAN,
            indices: MIOPEN_REDUCE_TENSOR_NO_INDICES,
            index_type: MIOPEN_32BIT_INDICES,
        }
    }
}

fn reduce<'a>(d: miopenReduceTensorDescriptor_t) -> R<&'a Reduce> {
    object::get::<Reduce, _>(d)
}

impl Reduce {
    /// The operation gives indices (reducetensor.cpp:497-500).
    fn needs_indices(&self) -> bool {
        self.indices == MIOPEN_REDUCE_TENSOR_FLATTENED_INDICES
            && matches!(self.op, MIOPEN_REDUCE_TENSOR_MIN | MIOPEN_REDUCE_TENSOR_MAX | MIOPEN_REDUCE_TENSOR_AMAX)
    }
}

/// Fails with `miopenStatusUnknownError` unless `c`: a `MIOPEN_THROW` without a status, or a kernel that does not
/// build.
fn unknown(c: bool, what: &str) -> R {
    check(c, what).map_err(|_| miopenStatus_t::miopenStatusUnknownError)
}

/// MIOpen's checks of a reduction's tensors (reducetensor.cpp:445-457): as many dimensions, each of C's 1 or A's.
fn check_shapes(a: &TensorDesc, c: &TensorDesc) -> R {
    unknown(a.lens.len() == c.lens.len(), "reduce: dimensions differ")?;
    unknown(c.lens.iter().zip(&a.lens).all(|(&cl, &al)| cl == 1 || cl == al), "reduce: C does not reduce A")
}

/// `GetDataTypeSize` (reducetensor.cpp:215-229).
fn type_size(t: u32) -> R<usize> {
    Ok(match t {
        miopenHalf | miopenBFloat16 => 2,
        miopenFloat | miopenInt32 => 4,
        miopenDouble => 8,
        miopenInt8 | miopenFloat8_fnuz | miopenBFloat8_fnuz => 1,
        _ => return unknown(false, "reduce: unsupported data type").map(|_| 0),
    })
}

/// The kernels' type code of `t`: float, half, double, int8 and int32 (`mapDataTypeId`). bfloat16 names no kernel
/// type (`get_datatype_from_enum` has none: the kernels do not build).
fn code(t: u32) -> R<i32> {
    match t {
        miopenFloat => Ok(0),
        miopenHalf => Ok(1),
        miopenDouble => Ok(2),
        miopenInt8 => Ok(3),
        miopenInt32 => Ok(4),
        _ => unknown(false, "reduce: unsupported data type").map(|_| 0),
    }
}

const BLOCK: usize = 256;
const WAVE: usize = 64;
/// `ReductionKernelConfigurator` (reducetensor.cpp:57-201) for blocks of 256 and wavefronts of 64.
const THREAD_UPPER: usize = WAVE;
const WARP_UPPER: usize = BLOCK;
const BLOCK_UPPER: usize = BLOCK * 4;
const UPPER_BLOCKS: usize = 32;

/// The first call's method and grid.
fn method(inv: usize, len: usize) -> (i32, usize) {
    if inv == 1 {
        return if len <= BLOCK_UPPER { (3, 1) } else { (4, len.div_ceil(BLOCK)) };
    }
    if len <= THREAD_UPPER {
        (1, inv.div_ceil(BLOCK))
    } else if len <= WARP_UPPER {
        (2, inv.div_ceil(BLOCK / WAVE))
    } else if len <= BLOCK_UPPER {
        (3, inv)
    } else {
        (4, inv * len.div_ceil(BLOCK_UPPER).min(UPPER_BLOCKS))
    }
}

/// The second call's method and grid (`getGridSize_2`, `GetReductionMethod_2`).
fn method2(inv: usize, len: usize) -> (i32, usize) {
    if len <= WAVE / 4 {
        (1, inv.div_ceil(BLOCK))
    } else if len <= BLOCK {
        (2, inv.div_ceil(BLOCK / WAVE))
    } else {
        (3, inv)
    }
}

/// Lengths of the invariant and to-reduce parts.
fn lengths(a: &TensorDesc, c: &TensorDesc) -> (usize, usize) {
    let inv = c.elements().max(1);
    (inv, a.elements() / inv)
}

/// MIOpen's workspace bytes (reducetensor.cpp:434-475): the multiblock partials in A's type (and their indices with
/// 64 + 4 + 64 bytes more) after 4096 bytes of kernel descriptors.
pub fn workspace_size(_h: &mut Handle, r: &Reduce, a: &TensorDesc, c: &TensorDesc) -> R<usize> {
    check_shapes(a, c)?;
    let (inv, len) = lengths(a, c);
    let (m, grid) = method(inv, len);
    let n = if m == 4 { grid } else { 0 };
    let ts = type_size(a.dtype)?;
    Ok(if r.needs_indices() { n * (ts + 4) + 64 + 4 + 64 } else { n * ts } + 4096)
}

/// Bytes of the indices of reducing `a` into `c`: one int per element of `c` when the operation gives indices.
pub fn indices_size(_h: &mut Handle, r: &Reduce, a: &TensorDesc, c: &TensorDesc) -> R<usize> {
    check_shapes(a, c)?;
    Ok(if r.needs_indices() { c.elements() * 4 } else { 0 })
}

/// `struct Red` of `ops_reduce.cu`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Red {
    lens: [i64; 6],
    strides: [i64; 6],
    ostrides: [i64; 6],
    ninv: i32,
    nred: i32,
    inv: i64,
    len: i64,
    src: i32,
    dst: i32,
    op: i32,
    nan: i32,
    idx: i32,
    first: i32,
    last: i32,
    from_ws: i32,
    orig: i32,
    method: i32,
    groups: i32,
    rspb: i64,
    alpha: f32,
    beta: f32,
}

/// `C = alpha * reduce(A) + beta * C` as MIOpen 7.2.4 computes it, with the indices of the extrema when the
/// descriptor asks (reducetensor.cpp:477-870, `kernels/ops_reduce.cu`).
#[allow(clippy::too_many_arguments)]
pub fn reduce_tensor(
    h: &mut Handle,
    r: &Reduce,
    indices: u64,
    indices_size: usize,
    ws: u64,
    ws_size: usize,
    alpha: f32,
    a: &TensorDesc,
    ap: u64,
    beta: f32,
    c: &TensorDesc,
    cp: u64,
) -> R {
    let need = r.needs_indices();
    unknown(a.lens.len() <= 6, "reduce: at most 6 dimensions")?;
    unknown(!need || r.index_type == MIOPEN_32BIT_INDICES, "reduce: only 32-bit indices")?;
    check_shapes(a, c)?;
    unknown(workspace_size(h, r, a, c)? <= ws_size, "reduce: workspace too small")?;
    unknown(self::indices_size(h, r, a, c)? <= indices_size, "reduce: indices too small")?;
    let (inv, len) = lengths(a, c);
    let (m, grid) = method(inv, len);
    let red_dims: Vec<usize> = (0..a.lens.len()).filter(|&i| c.lens[i] == 1).collect();
    let inv_dims: Vec<usize> = (0..a.lens.len()).filter(|&i| c.lens[i] != 1).collect();
    unknown(!red_dims.is_empty(), "reduce: no dimension reduced")?;
    let (src, dst, comp) = (code(a.dtype)?, code(c.dtype)?, code(r.comp)?);
    check(ws != 0, "reduce: workspace missing")?;
    let mut d = Red {
        ninv: inv_dims.len() as i32,
        nred: red_dims.len() as i32,
        inv: inv as i64,
        len: len as i64,
        src,
        dst,
        op: r.op as i32,
        nan: r.nan as i32,
        idx: i32::from(need),
        first: 1,
        last: 1,
        orig: len as i32,
        method: m,
        alpha,
        beta,
        ..Red::default()
    };
    for (j, &i) in inv_dims.iter().chain(&red_dims).enumerate() {
        d.lens[j] = a.lens[i] as i64;
        d.strides[j] = a.strides[i] as i64;
    }
    for (j, &i) in inv_dims.iter().enumerate() {
        d.ostrides[j] = c.strides[i] as i64;
    }
    let name = format!("reduce{}", ["_f32", "_f16", "_f64", "_i8", "_i32"][comp as usize]);
    let shape = |g: usize| Shape { grid: (g as u32, 1, 1), block: (BLOCK as u32, 1, 1), shared: 0 };
    // MIOpen's layout (reducetensor.cpp:592-600, 740-746): the workspace aligned up to 64 bytes, the partials
    // after 4096 bytes of descriptors, the indices after the partials (aligned to 64). Without indices MIOpen's size
    // leaves no room for the alignment, so from an unaligned workspace (the RNN's, past its main workspace) its
    // partials would end up to 63 bytes past it; there they start 64 bytes earlier, in the descriptors' space, which
    // zlocm's kernels do not use.
    let groups = grid / inv;
    let partials = (groups * inv * type_size(a.dtype)?) as u64;
    // The bytes from the partials' start: the partials, or the partials aligned and the indices.
    let used = if need { partials.div_ceil(64) * 64 + (groups * inv * 4) as u64 } else { partials };
    let miopen = ws.div_ceil(64) * 64 + 4096;
    let wsv = if miopen + used <= ws + ws_size as u64 { miopen } else { miopen - 64 };
    let wsi = wsv + partials.div_ceil(64) * 64;
    let null = 0u64;
    if m == 4 {
        d.groups = groups as i32;
        d.rspb = (len.div_ceil(groups).div_ceil(2 * BLOCK) * 2 * BLOCK) as i64;
        d.last = 0;
        let args = zlocm_kernels::args![d, ap, null, null, null, wsv, wsi];
        // SAFETY: A's device memory and the caller's workspace of MIOpen's size.
        unsafe { launch(&REDUCE, h, &name, shape(grid), &args)? };
        let (m2, grid2) = method2(inv, groups);
        d = Red { first: 0, last: 1, from_ws: 1, len: groups as i64, method: m2, ..d };
        let args = zlocm_kernels::args![d, wsv, wsi, cp, indices, null, null];
        // SAFETY: the partials; C's and the indices' device memory.
        return unsafe { launch(&REDUCE, h, &name, shape(grid2), &args) };
    }
    let args = zlocm_kernels::args![d, ap, null, cp, indices, null, null];
    // SAFETY: A's, C's and the indices' device memory.
    unsafe { launch(&REDUCE, h, &name, shape(grid), &args) }
}

pub fn miopenCreateReduceTensorDescriptor(d: Option<&mut miopenReduceTensorDescriptor_t>) -> Status {
    status(object::create(d, Reduce::default()))
}

pub unsafe fn miopenDestroyReduceTensorDescriptor(d: miopenReduceTensorDescriptor_t) -> Status {
    status(object::destroy::<Reduce, _>(d))
}

pub unsafe fn miopenSetReduceTensorDescriptor(
    d: miopenReduceTensorDescriptor_t,
    op: miopenReduceTensorOp_t::Type,
    comp: miopenDataType_t::Type,
    nan: miopenNanPropagation_t::Type,
    indices: miopenReduceTensorIndices_t::Type,
    index_type: miopenIndicesType_t::Type,
) -> Status {
    status((|| {
        check(op <= MIOPEN_REDUCE_TENSOR_NORM2 && nan <= 1 && indices <= 1 && index_type <= 3, "reduce descriptor")?;
        // reducetensor.cpp:427-429.
        unknown(
            indices != MIOPEN_REDUCE_TENSOR_FLATTENED_INDICES || index_type == MIOPEN_32BIT_INDICES,
            "reduce: only int32 indices",
        )?;
        *object::get_mut::<Reduce, _>(d)? = Reduce { op, comp, nan, indices, index_type };
        Ok(())
    })())
}

pub unsafe fn miopenGetReduceTensorDescriptor(
    d: miopenReduceTensorDescriptor_t,
    op: Option<&mut miopenReduceTensorOp_t::Type>,
    comp: Option<&mut miopenDataType_t::Type>,
    nan: Option<&mut miopenNanPropagation_t::Type>,
    indices: Option<&mut miopenReduceTensorIndices_t::Type>,
    index_type: Option<&mut miopenIndicesType_t::Type>,
) -> Status {
    status((|| {
        let r = reduce(d)?;
        *deref(op)? = r.op;
        *deref(comp)? = r.comp;
        *deref(nan)? = r.nan;
        *deref(indices)? = r.indices;
        *deref(index_type)? = r.index_type;
        Ok(())
    })())
}

pub unsafe fn miopenGetReductionIndicesSize(
    h: miopenHandle_t,
    d: miopenReduceTensorDescriptor_t,
    a_desc: miopenTensorDescriptor_t,
    c_desc: miopenTensorDescriptor_t,
    size: Option<&mut usize>,
) -> Status {
    status((|| {
        let (h, r, a, c) = (handle(h)?, reduce(d)?, tensor(a_desc)?, tensor(c_desc)?);
        *deref(size)? = indices_size(h, r, a, c)?;
        Ok(())
    })())
}

pub unsafe fn miopenGetReductionWorkspaceSize(
    h: miopenHandle_t,
    d: miopenReduceTensorDescriptor_t,
    a_desc: miopenTensorDescriptor_t,
    c_desc: miopenTensorDescriptor_t,
    size: Option<&mut usize>,
) -> Status {
    status((|| {
        let (h, r, a, c) = (handle(h)?, reduce(d)?, tensor(a_desc)?, tensor(c_desc)?);
        *deref(size)? = workspace_size(h, r, a, c)?;
        Ok(())
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenReduceTensor(
    h: miopenHandle_t,
    d: miopenReduceTensorDescriptor_t,
    indices: *mut c_void,
    indices_size: usize,
    workspace: *mut c_void,
    workspace_size: usize,
    alpha: *const c_void,
    a_desc: miopenTensorDescriptor_t,
    a: *const c_void,
    beta: *const c_void,
    c_desc: miopenTensorDescriptor_t,
    c: *mut c_void,
) -> Status {
    status((|| {
        let (h, r, ad, cd) = (handle(h)?, reduce(d)?, tensor(a_desc)?, tensor(c_desc)?);
        check(!a.is_null() && !c.is_null(), "null data")?;
        // reducetensor.cpp:592-597: doubles for double A, made floats.
        let f = |p: *const c_void, v: f32| {
            if ad.dtype == miopenDouble {
                // SAFETY: a non-null factor of double data points at a double.
                unsafe { p.cast::<f64>().as_ref() }.map_or(v, |&d| d as f32)
            } else {
                factor(p, v)
            }
        };
        let (al, be) = (f(alpha, 1.0), f(beta, 0.0));
        h.timed(|h| {
            reduce_tensor(
                h,
                r,
                addr(indices),
                indices_size,
                addr(workspace),
                workspace_size,
                al,
                ad,
                addr(a),
                be,
                cd,
                addr(c),
            )
        })
    })())
}
