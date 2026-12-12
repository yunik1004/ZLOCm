//! MIOpen's tensor reduction on cuDNN's: the operations (add, multiply, minimum, maximum, absolute maximum, average,
//! L1 and L2 norms), NaN propagation, index options and index types have the same values in both. Half and bfloat16
//! compute types compute in float, which cuDNN requires.

use crate::cudnn::{self, CudnnStatus, Desc, call, cudnn_fns};
use crate::entry::{R, Status, check, deref, status};
use crate::handle::{Handle, handle};
use crate::object::{self, Kind};
use crate::ops::{addr, desc, factor, scale};
use crate::tensor::{TensorDesc, tensor};
use std::ffi::c_void;
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenIndicesType_t::*;
use zlocm_dnn_sys::miopenNanPropagation_t::*;
use zlocm_dnn_sys::miopenReduceTensorIndices_t::*;
use zlocm_dnn_sys::miopenReduceTensorOp_t::*;
use zlocm_dnn_sys::*;

cudnn_fns! {
    pub struct Fns {
        fn cudnnCreateReduceTensorDescriptor(d: *mut Desc) -> CudnnStatus;
        fn cudnnSetReduceTensorDescriptor(d: Desc, op: u32, comp: u32, nan: u32, indices: u32, itype: u32)
            -> CudnnStatus;
        fn cudnnDestroyReduceTensorDescriptor(d: Desc) -> CudnnStatus;
        fn cudnnGetReductionIndicesSize(h: cudnn::Handle, d: Desc, ad: Desc, cd: Desc, size: *mut usize)
            -> CudnnStatus;
        fn cudnnGetReductionWorkspaceSize(h: cudnn::Handle, d: Desc, ad: Desc, cd: Desc, size: *mut usize)
            -> CudnnStatus;
        fn cudnnReduceTensor(h: cudnn::Handle, d: Desc, indices: *mut c_void, isize: usize, ws: *mut c_void,
            wsize: usize, alpha: *const c_void, ad: Desc, a: *const c_void, beta: *const c_void, cd: Desc,
            c: *mut c_void) -> CudnnStatus;
    }
}

/// A MIOpen reduction descriptor.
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

/// A cuDNN reduction descriptor, destroyed on drop.
struct CudnnReduce(&'static Fns, Desc);

impl Drop for CudnnReduce {
    fn drop(&mut self) {
        // SAFETY: a descriptor this value owns.
        unsafe { (self.0.cudnnDestroyReduceTensorDescriptor)(self.1) };
    }
}

impl Reduce {
    fn needs_indices(&self) -> bool {
        self.indices == MIOPEN_REDUCE_TENSOR_FLATTENED_INDICES
            && matches!(self.op, MIOPEN_REDUCE_TENSOR_MIN | MIOPEN_REDUCE_TENSOR_MAX | MIOPEN_REDUCE_TENSOR_AMAX)
    }

    fn cudnn(&self) -> R<CudnnReduce> {
        let f = Fns::get()?;
        let comp = match self.comp {
            miopenDouble => cudnn::dt::DOUBLE,
            _ => cudnn::dt::FLOAT,
        };
        let mut d = std::ptr::null_mut();
        call!(f.cudnnCreateReduceTensorDescriptor(&mut d))?;
        let r = CudnnReduce(f, d);
        call!(f.cudnnSetReduceTensorDescriptor(d, self.op, comp, self.nan, self.indices, self.index_type))?;
        Ok(r)
    }
}

/// MIOpen's checks of a reduction's tensors: as many dimensions, each of C's 1 or A's.
fn check_shapes(a: &TensorDesc, c: &TensorDesc) -> R {
    check(a.lens.len() == c.lens.len(), "reduce: dimensions differ")?;
    check(a.lens.len() <= 6, "reduce: more than 6 dimensions")?;
    check(c.lens.iter().zip(&a.lens).all(|(&cl, &al)| cl == 1 || cl == al), "reduce: C does not reduce A")
}

/// cuDNN's workspace bytes for reducing `a` into `c`.
pub fn workspace_size(h: &mut Handle, r: &Reduce, a: &TensorDesc, c: &TensorDesc) -> R<usize> {
    check_shapes(a, c)?;
    let d = r.cudnn()?;
    let (ad, cd) = (desc(a)?, desc(c)?);
    let mut size = 0;
    let ch = h.cudnn()?;
    let f = d.0;
    call!(f.cudnnGetReductionWorkspaceSize(ch, d.1, ad.0, cd.0, &mut size))?;
    Ok(size)
}

/// Bytes of the indices of reducing `a` into `c`: one int per element of `c` when the operation gives indices.
pub fn indices_size(h: &mut Handle, r: &Reduce, a: &TensorDesc, c: &TensorDesc) -> R<usize> {
    check_shapes(a, c)?;
    if !r.needs_indices() {
        return Ok(0);
    }
    let d = r.cudnn()?;
    let (ad, cd) = (desc(a)?, desc(c)?);
    let mut size = 0;
    let ch = h.cudnn()?;
    let f = d.0;
    call!(f.cudnnGetReductionIndicesSize(ch, d.1, ad.0, cd.0, &mut size))?;
    Ok(size.max(c.elements() * 4))
}

/// `C = alpha * reduce(A) + beta * C`, with the indices of the extrema when the descriptor asks.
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
    check_shapes(a, c)?;
    check(r.index_type == MIOPEN_32BIT_INDICES, "reduce: only 32-bit indices")?;
    let d = r.cudnn()?;
    let (ad, cd) = (desc(a)?, desc(c)?);
    let (al, be) = (scale(alpha, a.dtype), scale(beta, a.dtype));
    let ch = h.cudnn()?;
    let f = d.0;
    let (indices, indices_size) = if r.needs_indices() { (indices, indices_size) } else { (0, 0) };
    call!(f.cudnnReduceTensor(
        ch,
        d.1,
        indices as *mut c_void,
        indices_size,
        ws as *mut c_void,
        ws_size,
        al.ptr(),
        ad.0,
        ap as *const c_void,
        be.ptr(),
        cd.0,
        cp as *mut c_void
    ))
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
        let (al, be) = (factor(alpha, 1.0), factor(beta, 0.0));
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
