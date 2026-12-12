//! The implemented hipSPARSELt functions, as `sparse_entry_points!` calls them.
#![allow(non_snake_case, clippy::missing_safety_doc, clippy::too_many_arguments)]

use std::ffi::{c_char, c_int, c_void};
use std::sync::OnceLock;
use zlocm_kernels::{Kernels, Shape, args};
use zlocm_sparse_sys::cusparselt::{self as cu, CusparseLt};
use zlocm_sparse_sys::hipDataType::*;
use zlocm_sparse_sys::hipsparseLtComputetype_t::*;
use zlocm_sparse_sys::hipsparseLtMatmulAlgAttribute_t::*;
use zlocm_sparse_sys::hipsparseLtMatmulDescAttribute_t::*;
use zlocm_sparse_sys::hipsparseLtSplitKMode_t::*;
use zlocm_sparse_sys::hipsparseStatus_t::*;
use zlocm_sparse_sys::*;

type Status = hipsparseStatus_t::Type;
type Handle = *const hipsparseLtHandle_t;

/// hipSPARSELt's version (`hipsparselt-version.h` of the release this library replaces): 0.2.6.
const VERSION: (c_int, c_int, c_int) = (0, 2, 6);
/// hipSPARSELt's `hipsparseltVersionTweak`.
const REVISION: &std::ffi::CStr = c"dabb6df2b9";

/// Where hipSPARSELt's structures keep zlocm's records, after cuSPARSELt's 512 bytes.
const RECORD: usize = 8192;
/// Marks a record zlocm wrote.
const MAGIC: u64 = 0x7a6c_6f63_6d5f_6c74;

/// cuSPARSELt, loaded once (`zlocm_entry::open_nvidia`); `HIPSPARSE_STATUS_NOT_INITIALIZED` when it is not found.
fn lt() -> Result<&'static CusparseLt, Status> {
    static LT: OnceLock<Result<CusparseLt, String>> = OnceLock::new();
    let load = || -> Result<CusparseLt, String> {
        let lib = zlocm_entry::open_nvidia("libcusparseLt.so.0")?;
        // SAFETY: cuSPARSELt's functions with the declarations of its header.
        unsafe { CusparseLt::from_library(lib) }.map_err(|e| e.to_string())
    };
    LT.get_or_init(load).as_ref().map_err(|e| {
        zlocm_entry::warn_once(&format!("hipSPARSELt: {e}"));
        HIPSPARSE_STATUS_NOT_INITIALIZED
    })
}

/// The cuSPARSELt function `f` (a field of `CusparseLt`), or `HIPSPARSE_STATUS_NOT_SUPPORTED` when it lacks it.
macro_rules! lt {
    ($f:ident) => {
        match lt() {
            Ok(api) => match api.$f.as_ref() {
                Ok(f) => *f,
                Err(_) => {
                    zlocm_entry::warn_once(concat!("hipSPARSELt: libcusparseLt has no ", stringify!($f)));
                    return HIPSPARSE_STATUS_NOT_SUPPORTED;
                }
            },
            Err(s) => return s,
        }
    };
}

/// The `Ok` value, or returns the `Err` status from the enclosing function.
macro_rules! or_return {
    ($e:expr) => {
        match $e {
            Ok(v) => v,
            Err(s) => return s,
        }
    };
}

/// hipSPARSELt's status of cuSPARSELt's: the same values, up to `HIPSPARSE_STATUS_INSUFFICIENT_RESOURCES`.
fn status(s: cu::cusparseStatus_t::Type) -> Status {
    if s <= HIPSPARSE_STATUS_INSUFFICIENT_RESOURCES { s } else { HIPSPARSE_STATUS_INTERNAL_ERROR }
}

fn check(s: cu::cusparseStatus_t::Type) -> Result<(), Status> {
    if s == 0 { Ok(()) } else { Err(status(s)) }
}

/// cuSPARSELt's data type of hipSPARSELt's: the same values, except AMD's FNUZ 8-bit floats, which NVIDIA lacks.
fn data_type(t: hipDataType::Type) -> Result<cu::cudaDataType, Status> {
    match t {
        HIP_R_8F_E4M3_FNUZ | HIP_R_8F_E5M2_FNUZ => Err(HIPSPARSE_STATUS_NOT_SUPPORTED),
        t => Ok(t),
    }
}

/// cuSPARSELt's compute type of hipSPARSELt's; TF32 is cuSPARSELt's 32-bit float compute on 32-bit float input.
fn compute_type(t: hipsparseLtComputetype_t::Type) -> Result<cu::cusparseComputeType, Status> {
    match t {
        HIPSPARSELT_COMPUTE_16F => Ok(cu::CUSPARSE_COMPUTE_16F),
        HIPSPARSELT_COMPUTE_32I => Ok(cu::CUSPARSE_COMPUTE_32I),
        HIPSPARSELT_COMPUTE_32F | HIPSPARSELT_COMPUTE_TF32 | HIPSPARSELT_COMPUTE_TF32_FAST => {
            Ok(cu::CUSPARSE_COMPUTE_32F)
        }
        _ => Err(HIPSPARSE_STATUS_INVALID_VALUE),
    }
}

/// A matrix descriptor's layout, recorded at `RECORD`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Layout {
    magic: u64,
    rows: i64,
    cols: i64,
    ld: i64,
    kind: hipDataType::Type,
    order: hipsparseOrder_t::Type,
    batches: i32,
    batch_stride: i64,
}

/// No activation (hipSPARSELt numbers the others as their attributes).
const NONE: u32 = u32::MAX;

/// A matmul descriptor's (and its plans') activation and bias type, and D's layout, recorded at `RECORD`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Epilogue {
    magic: u64,
    activation: u32,
    relu_upperbound: f32,
    relu_threshold: f32,
    leakyrelu_alpha: f32,
    tanh_alpha: f32,
    tanh_beta: f32,
    gelu_scaling: f32,
    bias_type: hipDataType::Type,
    d: Layout,
}

/// zlocm's record in the hipSPARSELt structure `p`.
///
/// # Safety
/// `p` is a hipSPARSELt structure of 11024 bytes.
unsafe fn record<R, S>(p: *const S) -> *mut R {
    // SAFETY: the caller's; the records are smaller than the structures' rest.
    unsafe { p.cast::<u8>().add(RECORD).cast_mut().cast() }
}

/// The record `R` (whose first field is `MAGIC`) in `p`, or `HIPSPARSE_STATUS_INVALID_VALUE` when zlocm never wrote
/// one there.
unsafe fn read<R: Copy, S>(p: *const S) -> Result<R, Status> {
    if p.is_null() {
        return Err(HIPSPARSE_STATUS_INVALID_VALUE);
    }
    // SAFETY: the caller's structure.
    unsafe {
        let r = record::<R, S>(p);
        if r.cast::<u64>().read_unaligned() != MAGIC {
            return Err(HIPSPARSE_STATUS_INVALID_VALUE);
        }
        Ok(r.read_unaligned())
    }
}

pub unsafe fn hipsparseLtInit(handle: *mut hipsparseLtHandle_t) -> Status {
    let f = lt!(cusparseLtInit);
    // SAFETY: the caller's handle.
    status(unsafe { f(handle.cast()) })
}

pub unsafe fn hipsparseLtDestroy(handle: Handle) -> Status {
    let f = lt!(cusparseLtDestroy);
    // SAFETY: the caller's handle.
    status(unsafe { f(handle.cast()) })
}

/// hipSPARSELt's warm-up for the current device: cuSPARSELt has none.
pub fn hipsparseLtInitialize() {}

/// hipSPARSELt's version, `major * 100000 + minor * 100 + patch`.
pub unsafe fn hipsparseLtGetVersion(handle: Handle, version: *mut c_int) -> Status {
    if handle.is_null() || version.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    // SAFETY: the caller's pointer.
    unsafe { *version = VERSION.0 * 100000 + VERSION.1 * 100 + VERSION.2 };
    HIPSPARSE_STATUS_SUCCESS
}

pub unsafe fn hipsparseLtGetProperty(property: hipLibraryPropertyType::Type, value: *mut c_int) -> Status {
    use hipLibraryPropertyType::*;
    if value.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let v = match property {
        HIP_LIBRARY_MAJOR_VERSION => VERSION.0,
        HIP_LIBRARY_MINOR_VERSION => VERSION.1,
        HIP_LIBRARY_PATCH_LEVEL => VERSION.2,
        _ => return HIPSPARSE_STATUS_INVALID_VALUE,
    };
    // SAFETY: the caller's pointer.
    unsafe { *value = v };
    HIPSPARSE_STATUS_SUCCESS
}

/// hipSPARSELt's revision string, which the caller's `rev` has room for.
pub unsafe fn hipsparseLtGetGitRevision(_handle: hipsparseLtHandle_t, rev: *mut c_char) -> Status {
    if rev.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let bytes = REVISION.to_bytes_with_nul();
    // SAFETY: the caller's buffer.
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr().cast(), rev, bytes.len()) };
    HIPSPARSE_STATUS_SUCCESS
}

/// The architecture zlocm presents (`ZLOCM_ARCH`, gfx950 by default), in storage from `malloc` the caller frees.
pub unsafe fn hipsparseLtGetArchName(name: *mut *mut c_char) -> Status {
    if name.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    let arch = std::env::var("ZLOCM_ARCH").ok().filter(|a| !a.is_empty()).unwrap_or_else(|| "gfx950".into());
    unsafe extern "C" {
        fn malloc(size: usize) -> *mut c_void;
    }
    // SAFETY: storage for the name and its terminator, written whole.
    unsafe {
        let p = malloc(arch.len() + 1).cast::<c_char>();
        if p.is_null() {
            return HIPSPARSE_STATUS_ALLOC_FAILED;
        }
        std::ptr::copy_nonoverlapping(arch.as_ptr().cast(), p, arch.len());
        p.add(arch.len()).write(0);
        name.write(p);
    }
    HIPSPARSE_STATUS_SUCCESS
}

unsafe fn descriptor_init(
    handle: Handle,
    descr: *mut hipsparseLtMatDescriptor_t,
    rows: i64,
    cols: i64,
    ld: i64,
    alignment: u32,
    kind: hipDataType::Type,
    order: hipsparseOrder_t::Type,
    sparsity: Option<hipsparseLtSparsity_t::Type>,
) -> Status {
    let t = or_return!(data_type(kind));
    // SAFETY: the caller's handle and descriptor.
    unsafe {
        let s = match sparsity {
            None => {
                lt!(cusparseLtDenseDescriptorInit)(handle.cast(), descr.cast(), rows, cols, ld, alignment, t, order)
            }
            Some(sp) => lt!(cusparseLtStructuredDescriptorInit)(
                handle.cast(),
                descr.cast(),
                rows,
                cols,
                ld,
                alignment,
                t,
                order,
                sp,
            ),
        };
        if s == 0 {
            let layout = Layout { magic: MAGIC, rows, cols, ld, kind, order, batches: 1, batch_stride: 0 };
            record::<Layout, _>(descr).write_unaligned(layout);
        }
        status(s)
    }
}

pub unsafe fn hipsparseLtDenseDescriptorInit(
    handle: Handle,
    matDescr: *mut hipsparseLtMatDescriptor_t,
    rows: i64,
    cols: i64,
    ld: i64,
    alignment: u32,
    valueType: hipDataType::Type,
    order: hipsparseOrder_t::Type,
) -> Status {
    // SAFETY: the caller's.
    unsafe { descriptor_init(handle, matDescr, rows, cols, ld, alignment, valueType, order, None) }
}

pub unsafe fn hipsparseLtStructuredDescriptorInit(
    handle: Handle,
    matDescr: *mut hipsparseLtMatDescriptor_t,
    rows: i64,
    cols: i64,
    ld: i64,
    alignment: u32,
    valueType: hipDataType::Type,
    order: hipsparseOrder_t::Type,
    sparsity: hipsparseLtSparsity_t::Type,
) -> Status {
    // SAFETY: the caller's.
    unsafe { descriptor_init(handle, matDescr, rows, cols, ld, alignment, valueType, order, Some(sparsity)) }
}

pub unsafe fn hipsparseLtMatDescriptorDestroy(matDescr: *const hipsparseLtMatDescriptor_t) -> Status {
    let f = lt!(cusparseLtMatDescriptorDestroy);
    // SAFETY: the caller's descriptor.
    unsafe {
        let s = f(matDescr.cast());
        if s == 0 {
            record::<u64, _>(matDescr).write_unaligned(0);
        }
        status(s)
    }
}

pub unsafe fn hipsparseLtMatDescSetAttribute(
    handle: Handle,
    matDescr: *mut hipsparseLtMatDescriptor_t,
    matAttribute: hipsparseLtMatDescAttribute_t::Type,
    data: *const c_void,
    dataSize: usize,
) -> Status {
    use hipsparseLtMatDescAttribute_t::*;
    let f = lt!(cusparseLtMatDescSetAttribute);
    // SAFETY: the caller's descriptor and data, of `dataSize` bytes.
    unsafe {
        let s = f(handle.cast(), matDescr.cast(), matAttribute, data, dataSize);
        if s == 0
            && let Ok(mut layout) = read::<Layout, _>(matDescr)
        {
            match matAttribute {
                HIPSPARSELT_MAT_NUM_BATCHES if dataSize == 4 => layout.batches = data.cast::<i32>().read_unaligned(),
                HIPSPARSELT_MAT_BATCH_STRIDE if dataSize == 8 => {
                    layout.batch_stride = data.cast::<i64>().read_unaligned()
                }
                _ => {}
            }
            record::<Layout, _>(matDescr).write_unaligned(layout);
        }
        status(s)
    }
}

pub unsafe fn hipsparseLtMatDescGetAttribute(
    handle: Handle,
    matDescr: *const hipsparseLtMatDescriptor_t,
    matAttribute: hipsparseLtMatDescAttribute_t::Type,
    data: *mut c_void,
    dataSize: usize,
) -> Status {
    let f = lt!(cusparseLtMatDescGetAttribute);
    // SAFETY: the caller's descriptor and data.
    status(unsafe { f(handle.cast(), matDescr.cast(), matAttribute, data, dataSize) })
}

/// The bias type hipSPARSELt gives a matmul whose A has type `a`: A's for 16-bit floats, 32-bit float otherwise.
fn default_bias(a: hipDataType::Type) -> hipDataType::Type {
    match a {
        HIP_R_16F | HIP_R_16BF => a,
        _ => HIP_R_32F,
    }
}

pub unsafe fn hipsparseLtMatmulDescriptorInit(
    handle: Handle,
    matmulDescr: *mut hipsparseLtMatmulDescriptor_t,
    opA: hipsparseOperation_t::Type,
    opB: hipsparseOperation_t::Type,
    matA: *const hipsparseLtMatDescriptor_t,
    matB: *const hipsparseLtMatDescriptor_t,
    matC: *const hipsparseLtMatDescriptor_t,
    matD: *const hipsparseLtMatDescriptor_t,
    computeType: hipsparseLtComputetype_t::Type,
) -> Status {
    let f = lt!(cusparseLtMatmulDescriptorInit);
    let compute = or_return!(compute_type(computeType));
    // SAFETY: the caller's descriptors.
    unsafe {
        let a = or_return!(read::<Layout, _>(matA));
        let d = or_return!(read::<Layout, _>(matD));
        let s =
            f(handle.cast(), matmulDescr.cast(), opA, opB, matA.cast(), matB.cast(), matC.cast(), matD.cast(), compute);
        if s == 0 {
            let e = Epilogue {
                magic: MAGIC,
                activation: NONE,
                relu_upperbound: f32::INFINITY,
                relu_threshold: 0.0,
                leakyrelu_alpha: 1.0,
                tanh_alpha: 1.0,
                tanh_beta: 1.0,
                gelu_scaling: 1.0,
                bias_type: default_bias(a.kind),
                d,
            };
            record::<Epilogue, _>(matmulDescr).write_unaligned(e);
        }
        status(s)
    }
}

/// Whether zlocm's kernels apply activations to D of type `t`.
fn epilogue_type(t: hipDataType::Type) -> Option<&'static str> {
    match t {
        HIP_R_32F => Some("epilogue_f32"),
        HIP_R_16F => Some("epilogue_f16"),
        HIP_R_16BF => Some("epilogue_bf16"),
        HIP_R_8I => Some("epilogue_i8"),
        HIP_R_32I => Some("epilogue_i32"),
        _ => None,
    }
}

/// The value of type `T` at `data`, which holds exactly its size.
unsafe fn value<T: Copy>(data: *const c_void, size: usize) -> Result<T, Status> {
    if data.is_null() || size != size_of::<T>() {
        return Err(HIPSPARSE_STATUS_INVALID_VALUE);
    }
    // SAFETY: the caller's data of `size` bytes.
    Ok(unsafe { data.cast::<T>().read_unaligned() })
}

pub unsafe fn hipsparseLtMatmulDescSetAttribute(
    handle: Handle,
    matmulDescr: *mut hipsparseLtMatmulDescriptor_t,
    matmulAttribute: hipsparseLtMatmulDescAttribute_t::Type,
    data: *const c_void,
    dataSize: usize,
) -> Status {
    use cu::cusparseLtMatmulDescAttribute_t as a;
    let f = lt!(cusparseLtMatmulDescSetAttribute);
    // SAFETY: the caller's descriptor and data.
    unsafe {
        let mut e = or_return!(read::<Epilogue, _>(matmulDescr));
        let set = |attr, v: *const c_void, n| check(f(handle.cast(), matmulDescr.cast(), attr, v, n));
        // cuSPARSELt's ReLU and GELU switches, as the one activation hipSPARSELt has, after `prev`. cuSPARSELt keeps
        // one activation, which turning either switch off clears, and refuses GELU's switch (even off) on matmuls
        // without GELU kernels: so only `prev`'s switch is turned off, and then only the new one on (or, when
        // that fails, `prev`'s back on).
        let prev = e.activation;
        let switches = |e: &Epilogue| -> Result<(), Status> {
            let cu = |act| match act {
                HIPSPARSELT_MATMUL_ACTIVATION_RELU => Some(a::CUSPARSELT_MATMUL_ACTIVATION_RELU),
                HIPSPARSELT_MATMUL_ACTIVATION_GELU => Some(a::CUSPARSELT_MATMUL_ACTIVATION_GELU),
                _ => None,
            };
            let (off, on): (c_int, c_int) = (0, 1);
            if let Some(attr) = cu(prev)
                && prev != e.activation
            {
                set(attr, (&raw const off).cast(), 4)?;
            }
            if let Some(attr) = cu(e.activation)
                && let Err(s) = set(attr, (&raw const on).cast(), 4)
            {
                if let Some(p) = cu(prev) {
                    let _ = set(p, (&raw const on).cast(), 4);
                }
                return Err(s);
            }
            Ok(())
        };
        let r = (|| -> Result<(), Status> {
            match matmulAttribute {
                HIPSPARSELT_MATMUL_ACTIVATION_RELU
                | HIPSPARSELT_MATMUL_ACTIVATION_GELU
                | HIPSPARSELT_MATMUL_ACTIVATION_ABS
                | HIPSPARSELT_MATMUL_ACTIVATION_LEAKYRELU
                | HIPSPARSELT_MATMUL_ACTIVATION_SIGMOID
                | HIPSPARSELT_MATMUL_ACTIVATION_TANH => {
                    let enable = value::<c_int>(data, dataSize)?;
                    let own = !matches!(
                        matmulAttribute,
                        HIPSPARSELT_MATMUL_ACTIVATION_RELU | HIPSPARSELT_MATMUL_ACTIVATION_GELU
                    );
                    if enable != 0 && own {
                        let int8 = e.d.kind == HIP_R_8I;
                        let smooth = matches!(
                            matmulAttribute,
                            HIPSPARSELT_MATMUL_ACTIVATION_SIGMOID | HIPSPARSELT_MATMUL_ACTIVATION_TANH
                        );
                        if epilogue_type(e.d.kind).is_none() || (int8 && smooth) {
                            e.activation = NONE;
                            switches(&e)?;
                            return Err(HIPSPARSE_STATUS_NOT_SUPPORTED);
                        }
                    }
                    e.activation = if enable != 0 { matmulAttribute } else { NONE };
                    switches(&e).inspect_err(|_| e.activation = prev)
                }
                HIPSPARSELT_MATMUL_ACTIVATION_RELU_UPPERBOUND => {
                    e.relu_upperbound = value(data, dataSize)?;
                    set(a::CUSPARSELT_MATMUL_ACTIVATION_RELU_UPPERBOUND, data, dataSize)
                }
                HIPSPARSELT_MATMUL_ACTIVATION_RELU_THRESHOLD => {
                    e.relu_threshold = value(data, dataSize)?;
                    set(a::CUSPARSELT_MATMUL_ACTIVATION_RELU_THRESHOLD, data, dataSize)
                }
                HIPSPARSELT_MATMUL_ACTIVATION_GELU_SCALING => {
                    e.gelu_scaling = value(data, dataSize)?;
                    set(a::CUSPARSELT_MATMUL_ACTIVATION_GELU_SCALING, data, dataSize)?;
                    e.activation = HIPSPARSELT_MATMUL_ACTIVATION_GELU;
                    switches(&e).inspect_err(|_| e.activation = prev)
                }
                HIPSPARSELT_MATMUL_ACTIVATION_LEAKYRELU_ALPHA => {
                    e.leakyrelu_alpha = value(data, dataSize)?;
                    Ok(())
                }
                HIPSPARSELT_MATMUL_ACTIVATION_TANH_ALPHA => {
                    e.tanh_alpha = value(data, dataSize)?;
                    Ok(())
                }
                HIPSPARSELT_MATMUL_ACTIVATION_TANH_BETA => {
                    e.tanh_beta = value(data, dataSize)?;
                    Ok(())
                }
                // cuSPARSELt's bias has the type hipSPARSELt gives it by default, and no other.
                HIPSPARSELT_MATMUL_BIAS_TYPE => {
                    let t = value::<hipDataType::Type>(data, dataSize)?;
                    if t != e.bias_type {
                        return Err(HIPSPARSE_STATUS_NOT_SUPPORTED);
                    }
                    Ok(())
                }
                HIPSPARSELT_MATMUL_ALPHA_VECTOR_SCALING => {
                    set(a::CUSPARSELT_MATMUL_ALPHA_VECTOR_SCALING, data, dataSize)
                }
                HIPSPARSELT_MATMUL_BETA_VECTOR_SCALING => set(a::CUSPARSELT_MATMUL_BETA_VECTOR_SCALING, data, dataSize),
                HIPSPARSELT_MATMUL_BIAS_STRIDE => set(a::CUSPARSELT_MATMUL_BIAS_STRIDE, data, dataSize),
                HIPSPARSELT_MATMUL_BIAS_POINTER => set(a::CUSPARSELT_MATMUL_BIAS_POINTER, data, dataSize),
                HIPSPARSELT_MATMUL_SPARSE_MAT_POINTER => set(a::CUSPARSELT_MATMUL_SPARSE_MAT_POINTER, data, dataSize),
                _ => Err(HIPSPARSE_STATUS_INVALID_VALUE),
            }
        })();
        record::<Epilogue, _>(matmulDescr).write_unaligned(e);
        match r {
            Ok(()) => HIPSPARSE_STATUS_SUCCESS,
            Err(s) => s,
        }
    }
}

pub unsafe fn hipsparseLtMatmulDescGetAttribute(
    handle: Handle,
    matmulDescr: *const hipsparseLtMatmulDescriptor_t,
    matmulAttribute: hipsparseLtMatmulDescAttribute_t::Type,
    data: *mut c_void,
    dataSize: usize,
) -> Status {
    use cu::cusparseLtMatmulDescAttribute_t as a;
    let f = lt!(cusparseLtMatmulDescGetAttribute);
    // SAFETY: the caller's descriptor and data.
    unsafe {
        let e = or_return!(read::<Epilogue, _>(matmulDescr));
        let put = |v: *const c_void, n: usize| {
            if data.is_null() || dataSize != n {
                return HIPSPARSE_STATUS_INVALID_VALUE;
            }
            std::ptr::copy_nonoverlapping(v.cast::<u8>(), data.cast::<u8>(), n);
            HIPSPARSE_STATUS_SUCCESS
        };
        let get = |attr| status(f(handle.cast(), matmulDescr.cast(), attr, data, dataSize));
        match matmulAttribute {
            HIPSPARSELT_MATMUL_ACTIVATION_RELU
            | HIPSPARSELT_MATMUL_ACTIVATION_GELU
            | HIPSPARSELT_MATMUL_ACTIVATION_ABS
            | HIPSPARSELT_MATMUL_ACTIVATION_LEAKYRELU
            | HIPSPARSELT_MATMUL_ACTIVATION_SIGMOID
            | HIPSPARSELT_MATMUL_ACTIVATION_TANH => {
                let on = c_int::from(e.activation == matmulAttribute);
                put((&raw const on).cast(), 4)
            }
            HIPSPARSELT_MATMUL_ACTIVATION_RELU_UPPERBOUND => put((&raw const e.relu_upperbound).cast(), 4),
            HIPSPARSELT_MATMUL_ACTIVATION_RELU_THRESHOLD => put((&raw const e.relu_threshold).cast(), 4),
            HIPSPARSELT_MATMUL_ACTIVATION_GELU_SCALING => put((&raw const e.gelu_scaling).cast(), 4),
            HIPSPARSELT_MATMUL_ACTIVATION_LEAKYRELU_ALPHA => put((&raw const e.leakyrelu_alpha).cast(), 4),
            HIPSPARSELT_MATMUL_ACTIVATION_TANH_ALPHA => put((&raw const e.tanh_alpha).cast(), 4),
            HIPSPARSELT_MATMUL_ACTIVATION_TANH_BETA => put((&raw const e.tanh_beta).cast(), 4),
            HIPSPARSELT_MATMUL_BIAS_TYPE => put((&raw const e.bias_type).cast(), 4),
            HIPSPARSELT_MATMUL_ALPHA_VECTOR_SCALING => get(a::CUSPARSELT_MATMUL_ALPHA_VECTOR_SCALING),
            HIPSPARSELT_MATMUL_BETA_VECTOR_SCALING => get(a::CUSPARSELT_MATMUL_BETA_VECTOR_SCALING),
            HIPSPARSELT_MATMUL_BIAS_STRIDE => get(a::CUSPARSELT_MATMUL_BIAS_STRIDE),
            HIPSPARSELT_MATMUL_BIAS_POINTER => get(a::CUSPARSELT_MATMUL_BIAS_POINTER),
            HIPSPARSELT_MATMUL_SPARSE_MAT_POINTER => get(a::CUSPARSELT_MATMUL_SPARSE_MAT_POINTER),
            _ => HIPSPARSE_STATUS_INVALID_VALUE,
        }
    }
}

pub unsafe fn hipsparseLtMatmulAlgSelectionInit(
    handle: Handle,
    algSelection: *mut hipsparseLtMatmulAlgSelection_t,
    matmulDescr: *const hipsparseLtMatmulDescriptor_t,
    alg: hipsparseLtMatmulAlg_t::Type,
) -> Status {
    let f = lt!(cusparseLtMatmulAlgSelectionInit);
    // SAFETY: the caller's descriptors.
    status(unsafe { f(handle.cast(), algSelection.cast(), matmulDescr.cast(), alg) })
}

/// cuSPARSELt's split-K mode of hipSPARSELt's (one kernel 0, two kernels 1).
fn split_k_mode(m: hipsparseLtSplitKMode_t::Type) -> Result<cu::cusparseLtSplitKMode_t::Type, Status> {
    use cu::cusparseLtSplitKMode_t::*;
    match m {
        HIPSPARSELT_SPLIT_K_MODE_ONE_KERNEL => Ok(CUSPARSELT_SPLIT_K_MODE_ONE_KERNEL),
        HIPSPARSELT_SPLIT_K_MODE_TWO_KERNELS => Ok(CUSPARSELT_SPLIT_K_MODE_TWO_KERNELS),
        _ => Err(HIPSPARSE_STATUS_INVALID_VALUE),
    }
}

pub unsafe fn hipsparseLtMatmulAlgSetAttribute(
    handle: Handle,
    algSelection: *mut hipsparseLtMatmulAlgSelection_t,
    attribute: hipsparseLtMatmulAlgAttribute_t::Type,
    data: *const c_void,
    dataSize: usize,
) -> Status {
    let f = lt!(cusparseLtMatmulAlgSetAttribute);
    // SAFETY: the caller's selection and data.
    unsafe {
        if attribute == HIPSPARSELT_MATMUL_SPLIT_K_MODE {
            let mode = or_return!(value::<hipsparseLtSplitKMode_t::Type>(data, dataSize));
            let m = or_return!(split_k_mode(mode));
            return status(f(handle.cast(), algSelection.cast(), attribute, (&raw const m).cast(), 4));
        }
        status(f(handle.cast(), algSelection.cast(), attribute, data, dataSize))
    }
}

pub unsafe fn hipsparseLtMatmulAlgGetAttribute(
    handle: Handle,
    algSelection: *const hipsparseLtMatmulAlgSelection_t,
    attribute: hipsparseLtMatmulAlgAttribute_t::Type,
    data: *mut c_void,
    dataSize: usize,
) -> Status {
    use cu::cusparseLtSplitKMode_t::*;
    let f = lt!(cusparseLtMatmulAlgGetAttribute);
    // SAFETY: the caller's selection and data.
    unsafe {
        let s = f(handle.cast(), algSelection.cast(), attribute, data, dataSize);
        if s == 0 && attribute == HIPSPARSELT_MATMUL_SPLIT_K_MODE && dataSize == 4 {
            let p = data.cast::<u32>();
            // cuSPARSELt's modes beyond the two hipSPARSELt has (its heuristics) run as one kernel.
            let m = match p.read_unaligned() {
                CUSPARSELT_SPLIT_K_MODE_TWO_KERNELS => HIPSPARSELT_SPLIT_K_MODE_TWO_KERNELS,
                _ => HIPSPARSELT_SPLIT_K_MODE_ONE_KERNEL,
            };
            p.write_unaligned(m);
        }
        status(s)
    }
}

pub unsafe fn hipsparseLtMatmulGetWorkspace(
    handle: Handle,
    plan: *const hipsparseLtMatmulPlan_t,
    workspaceSize: *mut usize,
) -> Status {
    let f = lt!(cusparseLtMatmulGetWorkspace);
    // SAFETY: the caller's plan.
    status(unsafe { f(handle.cast(), plan.cast(), workspaceSize) })
}

pub unsafe fn hipsparseLtMatmulPlanInit(
    handle: Handle,
    plan: *mut hipsparseLtMatmulPlan_t,
    matmulDescr: *const hipsparseLtMatmulDescriptor_t,
    algSelection: *const hipsparseLtMatmulAlgSelection_t,
) -> Status {
    let f = lt!(cusparseLtMatmulPlanInit);
    // SAFETY: the caller's descriptors.
    unsafe {
        let e = or_return!(read::<Epilogue, _>(matmulDescr));
        let s = f(handle.cast(), plan.cast(), matmulDescr.cast(), algSelection.cast());
        if s == 0 {
            record::<Epilogue, _>(plan).write_unaligned(e);
        }
        status(s)
    }
}

pub unsafe fn hipsparseLtMatmulPlanDestroy(plan: *const hipsparseLtMatmulPlan_t) -> Status {
    let f = lt!(cusparseLtMatmulPlanDestroy);
    // SAFETY: the caller's plan.
    unsafe {
        let s = f(plan.cast());
        if s == 0 {
            record::<u64, _>(plan).write_unaligned(0);
        }
        status(s)
    }
}

static KERNELS: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/sparselt.fatbin")));

/// Applies the plan's activation that cuSPARSELt lacks to D, on the matmul's first stream.
unsafe fn epilogue(e: &Epilogue, d: *mut c_void, streams: *mut hipStream_t, n: i32) -> Result<(), Status> {
    let (a, b) = match e.activation {
        HIPSPARSELT_MATMUL_ACTIVATION_ABS | HIPSPARSELT_MATMUL_ACTIVATION_SIGMOID => (0.0, 0.0),
        HIPSPARSELT_MATMUL_ACTIVATION_LEAKYRELU => (e.leakyrelu_alpha, 0.0),
        HIPSPARSELT_MATMUL_ACTIVATION_TANH => (e.tanh_alpha, e.tanh_beta),
        _ => return Ok(()),
    };
    let name = epilogue_type(e.d.kind).ok_or(HIPSPARSE_STATUS_NOT_SUPPORTED)?;
    // SAFETY: the caller's stream array of `n`.
    let stream = if n > 0 && !streams.is_null() { unsafe { *streams } } else { std::ptr::null_mut() };
    let l = &e.d;
    let col_major = c_int::from(l.order == hipsparseOrder_t::HIPSPARSE_ORDER_COL);
    let batches = l.batches.max(1) as u64;
    let stride = if l.batch_stride != 0 { l.batch_stride } else { l.ld * if col_major != 0 { l.cols } else { l.rows } };
    let total = batches * l.rows as u64 * l.cols as u64;
    if total == 0 {
        return Ok(());
    }
    let (rows, cols, ld, kind) = (l.rows, l.cols, l.ld, e.activation as c_int);
    let args = args![total, rows, cols, ld, col_major, stride, d, kind, a, b];
    // SAFETY: D, as its descriptor lays it out.
    unsafe { KERNELS.launch(name, Shape::linear(total, 256), stream.cast(), &args) }.map_err(|r| {
        zlocm_entry::warn_once(&format!("hipSPARSELt: kernel {name}: CUDA error {r}"));
        HIPSPARSE_STATUS_EXECUTION_FAILED
    })
}

type Matmul = unsafe extern "C" fn(
    *const cu::cusparseLtHandle_t,
    *mut cu::cusparseLtMatmulPlan_t,
    *const c_void,
    *const c_void,
    *const c_void,
    *const c_void,
    *const c_void,
    *mut c_void,
    *mut c_void,
    *mut cu::cudaStream_t,
    i32,
) -> u32;

/// `f` (cuSPARSELt's matmul or its search, which also computes D), then the activation zlocm applies.
unsafe fn matmul(
    f: Matmul,
    handle: Handle,
    plan: *const hipsparseLtMatmulPlan_t,
    alpha: *const c_void,
    d_A: *const c_void,
    d_B: *const c_void,
    beta: *const c_void,
    d_C: *const c_void,
    d_D: *mut c_void,
    workspace: *mut c_void,
    streams: *mut hipStream_t,
    numStreams: i32,
) -> Status {
    // SAFETY: the caller's plan, matrices and streams.
    unsafe {
        let e = or_return!(read::<Epilogue, _>(plan));
        let s = f(
            handle.cast(),
            plan.cast_mut().cast(),
            alpha,
            d_A,
            d_B,
            beta,
            d_C,
            d_D,
            workspace,
            streams.cast(),
            numStreams,
        );
        if s != 0 {
            return status(s);
        }
        match epilogue(&e, d_D, streams, numStreams) {
            Ok(()) => HIPSPARSE_STATUS_SUCCESS,
            Err(s) => s,
        }
    }
}

pub unsafe fn hipsparseLtMatmul(
    handle: Handle,
    plan: *const hipsparseLtMatmulPlan_t,
    alpha: *const c_void,
    d_A: *const c_void,
    d_B: *const c_void,
    beta: *const c_void,
    d_C: *const c_void,
    d_D: *mut c_void,
    workspace: *mut c_void,
    streams: *mut hipStream_t,
    numStreams: i32,
) -> Status {
    let f = lt!(cusparseLtMatmul);
    // SAFETY: the same function with its plan argument read-only.
    let f: Matmul = unsafe { std::mem::transmute(f) };
    // SAFETY: the caller's.
    unsafe { matmul(f, handle, plan, alpha, d_A, d_B, beta, d_C, d_D, workspace, streams, numStreams) }
}

pub unsafe fn hipsparseLtMatmulSearch(
    handle: Handle,
    plan: *mut hipsparseLtMatmulPlan_t,
    alpha: *const c_void,
    d_A: *const c_void,
    d_B: *const c_void,
    beta: *const c_void,
    d_C: *const c_void,
    d_D: *mut c_void,
    workspace: *mut c_void,
    streams: *mut hipStream_t,
    numStreams: i32,
) -> Status {
    let f = lt!(cusparseLtMatmulSearch);
    // SAFETY: the caller's.
    unsafe { matmul(f, handle, plan, alpha, d_A, d_B, beta, d_C, d_D, workspace, streams, numStreams) }
}

pub unsafe fn hipsparseLtSpMMAPrune(
    handle: Handle,
    matmulDescr: *const hipsparseLtMatmulDescriptor_t,
    d_in: *const c_void,
    d_out: *mut c_void,
    pruneAlg: hipsparseLtPruneAlg_t::Type,
    stream: hipStream_t,
) -> Status {
    let f = lt!(cusparseLtSpMMAPrune);
    // SAFETY: the caller's descriptor and matrices.
    status(unsafe { f(handle.cast(), matmulDescr.cast(), d_in, d_out, pruneAlg, stream.cast()) })
}

pub unsafe fn hipsparseLtSpMMAPruneCheck(
    handle: Handle,
    matmulDescr: *const hipsparseLtMatmulDescriptor_t,
    d_in: *const c_void,
    d_valid: *mut c_int,
    stream: hipStream_t,
) -> Status {
    let f = lt!(cusparseLtSpMMAPruneCheck);
    // SAFETY: the caller's descriptor and matrix.
    status(unsafe { f(handle.cast(), matmulDescr.cast(), d_in, d_valid, stream.cast()) })
}

pub unsafe fn hipsparseLtSpMMAPrune2(
    handle: Handle,
    sparseMatDescr: *const hipsparseLtMatDescriptor_t,
    isSparseA: c_int,
    op: hipsparseOperation_t::Type,
    d_in: *const c_void,
    d_out: *mut c_void,
    pruneAlg: hipsparseLtPruneAlg_t::Type,
    stream: hipStream_t,
) -> Status {
    let f = lt!(cusparseLtSpMMAPrune2);
    // SAFETY: the caller's descriptor and matrices.
    status(unsafe { f(handle.cast(), sparseMatDescr.cast(), isSparseA, op, d_in, d_out, pruneAlg, stream.cast()) })
}

pub unsafe fn hipsparseLtSpMMAPruneCheck2(
    handle: Handle,
    sparseMatDescr: *const hipsparseLtMatDescriptor_t,
    isSparseA: c_int,
    op: hipsparseOperation_t::Type,
    d_in: *const c_void,
    d_valid: *mut c_int,
    stream: hipStream_t,
) -> Status {
    let f = lt!(cusparseLtSpMMAPruneCheck2);
    // SAFETY: the caller's descriptor and matrix.
    status(unsafe { f(handle.cast(), sparseMatDescr.cast(), isSparseA, op, d_in, d_valid, stream.cast()) })
}

pub unsafe fn hipsparseLtSpMMACompressedSize(
    handle: Handle,
    plan: *const hipsparseLtMatmulPlan_t,
    compressedSize: *mut usize,
    compressBufferSize: *mut usize,
) -> Status {
    let f = lt!(cusparseLtSpMMACompressedSize);
    // SAFETY: the caller's plan and sizes.
    status(unsafe { f(handle.cast(), plan.cast(), compressedSize, compressBufferSize) })
}

pub unsafe fn hipsparseLtSpMMACompress(
    handle: Handle,
    plan: *const hipsparseLtMatmulPlan_t,
    d_dense: *const c_void,
    d_compressed: *mut c_void,
    d_compressBuffer: *mut c_void,
    stream: hipStream_t,
) -> Status {
    let f = lt!(cusparseLtSpMMACompress);
    // SAFETY: the caller's plan and matrices.
    status(unsafe { f(handle.cast(), plan.cast(), d_dense, d_compressed, d_compressBuffer, stream.cast()) })
}

pub unsafe fn hipsparseLtSpMMACompressedSize2(
    handle: Handle,
    sparseMatDescr: *const hipsparseLtMatDescriptor_t,
    compressedSize: *mut usize,
    compressBufferSize: *mut usize,
) -> Status {
    let f = lt!(cusparseLtSpMMACompressedSize2);
    // SAFETY: the caller's descriptor and sizes.
    status(unsafe { f(handle.cast(), sparseMatDescr.cast(), compressedSize, compressBufferSize) })
}

pub unsafe fn hipsparseLtSpMMACompress2(
    handle: Handle,
    sparseMatDescr: *const hipsparseLtMatDescriptor_t,
    isSparseA: c_int,
    op: hipsparseOperation_t::Type,
    d_dense: *const c_void,
    d_compressed: *mut c_void,
    d_compressBuffer: *mut c_void,
    stream: hipStream_t,
) -> Status {
    let f = lt!(cusparseLtSpMMACompress2);
    // SAFETY: the caller's descriptor and matrices.
    status(unsafe {
        f(handle.cast(), sparseMatDescr.cast(), isSparseA, op, d_dense, d_compressed, d_compressBuffer, stream.cast())
    })
}
