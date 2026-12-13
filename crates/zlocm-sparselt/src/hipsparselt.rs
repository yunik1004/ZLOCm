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
use zlocm_sparse_sys::hipsparseOperation_t::*;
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

/// The cuSPARSELt function `f`, or `HIPSPARSE_STATUS_NOT_SUPPORTED` when it lacks it (in a `Result` function).
macro_rules! ltf {
    ($f:ident) => {
        *lt()?.$f.as_ref().map_err(|_| HIPSPARSE_STATUS_NOT_SUPPORTED)?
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

/// cuSPARSELt's data type of hipSPARSELt's: the same values.
fn data_type(t: hipDataType::Type) -> cu::cudaDataType {
    t
}

/// rocSPARSELt's `validateMatrixArgs` (`rocsparselt_spmm_utils.hpp:188-276` of hipSPARSELt 7.2.4): a zero size is
/// `invalid_size`; sizes below or not multiples of 16 (8-bit types) or 8 (the others) `not_implemented`; a short
/// leading dimension `invalid_size`; a type other than f32, f16, bf16, int8 and OCP's 8-bit floats (gfx950 has
/// them) `not_implemented` (AMD's FNUZ ones among them, which no rocSPARSELt kernel takes). `invalid_size` is
/// `HIPSPARSE_STATUS_INVALID_VALUE`, `not_implemented` `HIPSPARSE_STATUS_NOT_SUPPORTED`.
fn validate_matrix(
    handle: Handle,
    descr: *const c_void,
    rows: i64,
    cols: i64,
    ld: i64,
    kind: hipDataType::Type,
    order: hipsparseOrder_t::Type,
) -> Result<(), Status> {
    if handle.is_null() || descr.is_null() || rows == 0 || cols == 0 {
        return Err(HIPSPARSE_STATUS_INVALID_VALUE);
    }
    let n = if matches!(kind, HIP_R_8I | HIP_R_8F_E4M3 | HIP_R_8F_E5M2) { 16 } else { 8 };
    if rows < n || cols < n || rows % n != 0 || cols % n != 0 {
        return Err(HIPSPARSE_STATUS_NOT_SUPPORTED);
    }
    if ld < if order == hipsparseOrder_t::HIPSPARSE_ORDER_COL { rows } else { cols } {
        return Err(HIPSPARSE_STATUS_INVALID_VALUE);
    }
    if !matches!(kind, HIP_R_32F | HIP_R_16F | HIP_R_16BF | HIP_R_8I | HIP_R_8F_E4M3 | HIP_R_8F_E5M2) {
        return Err(HIPSPARSE_STATUS_NOT_SUPPORTED);
    }
    Ok(())
}

/// cuSPARSELt's compute type of hipSPARSELt's. ROCm's hipSPARSELt takes 32-bit float and integer computation only
/// (`HIPComputetypeToRocSparseLtComputetype`, projects/hipsparselt/library/src/hcc_detail/hipsparselt.cpp:89-100 of
/// ROCm 7.2.4, throws `HIPSPARSE_STATUS_NOT_SUPPORTED` for the others, 16F, TF32 and TF32_FAST among them).
fn compute_type(t: hipsparseLtComputetype_t::Type) -> Result<cu::cusparseComputeType, Status> {
    match t {
        HIPSPARSELT_COMPUTE_32I => Ok(cu::CUSPARSE_COMPUTE_32I),
        HIPSPARSELT_COMPUTE_32F => Ok(cu::CUSPARSE_COMPUTE_32F),
        _ => Err(HIPSPARSE_STATUS_NOT_SUPPORTED),
    }
}

/// rocSPARSELt's matmul types (A, B, C, D, computation): `valid_matmul_datatypes` of rocsparselt/src/include/
/// handle.h. Any other combination is `not_implemented` (`HIPSPARSE_STATUS_NOT_SUPPORTED`).
fn matmul_types_valid(
    a: hipDataType::Type,
    b: hipDataType::Type,
    c: hipDataType::Type,
    d: hipDataType::Type,
    compute: hipsparseLtComputetype_t::Type,
) -> bool {
    const F32: u32 = HIPSPARSELT_COMPUTE_32F;
    const I32: u32 = HIPSPARSELT_COMPUTE_32I;
    [
        (HIP_R_16F, HIP_R_16F, HIP_R_16F, HIP_R_16F, F32),
        (HIP_R_16BF, HIP_R_16BF, HIP_R_16BF, HIP_R_16BF, F32),
        (HIP_R_8I, HIP_R_8I, HIP_R_8I, HIP_R_8I, I32),
        (HIP_R_8I, HIP_R_8I, HIP_R_16F, HIP_R_16F, I32),
        (HIP_R_8I, HIP_R_8I, HIP_R_16BF, HIP_R_16BF, I32),
        (HIP_R_8F_E4M3, HIP_R_8F_E4M3, HIP_R_32F, HIP_R_32F, F32),
        (HIP_R_8F_E5M2, HIP_R_8F_E5M2, HIP_R_32F, HIP_R_32F, F32),
    ]
    .contains(&(a, b, c, d, compute))
}

/// A matrix descriptor's layout, recorded at `RECORD`.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
struct Layout {
    magic: u64,
    rows: i64,
    cols: i64,
    ld: i64,
    kind: hipDataType::Type,
    order: hipsparseOrder_t::Type,
    batches: i32,
    batch_stride: i64,
    alignment: u32,
    /// The structured matrix's sparsity, or -1 for a dense one.
    sparsity: i32,
    /// Whether cuSPARSELt's descriptor (the structure's first bytes) is initialized: it is not for a matrix
    /// cuSPARSELt refuses and rocSPARSELt takes (8-bit integers or floats of sizes cuSPARSELt lacks), whose matmuls
    /// run on zlocm's kernels.
    lt: u32,
}

/// No activation (hipSPARSELt numbers the others as their attributes).
const NONE: u32 = u32::MAX;

/// A matmul descriptor's (and its plans') activation, bias and scaling, and its operands, recorded at `RECORD`.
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
    a: Layout,
    b: Layout,
    c: Layout,
    op_a: hipsparseOperation_t::Type,
    op_b: hipsparseOperation_t::Type,
    compute: cu::cusparseComputeType,
    bias_pointer: u64,
    bias_stride: i64,
    alpha_vector: i32,
    beta_vector: i32,
    /// A plan's `Own` (a `Box` pointer), or 0: the plan runs on cuSPARSELt's epilogue.
    own: u64,
    /// A plan's workspace: the structured operand made dense, cuSPARSELt's compressed one and its compression
    /// buffer (`Conversion`), each a multiple of 256 bytes, then the product's own workspace.
    conversion: [u64; 3],
    /// The product's workspace bytes: cuSPARSELt's plan's, or `Own`'s buffers.
    product_ws: u64,
    /// A plan's algorithm selection (the user's, which a search writes its best configuration to).
    sel: u64,
    /// Whether the matmul runs on zlocm's kernels (`dense_matmul`), cuSPARSELt having refused it: its cuSPARSELt
    /// descriptor is then not initialized, and the attributes cuSPARSELt would keep are recorded here.
    dense: u32,
    sparse_mat_pointer: u64,
}

/// An algorithm selection's configurations, recorded at `RECORD`: rocSPARSELt's (`config_max_id` of them, the
/// selection's `config_id`), each run on cuSPARSELt's configuration `id mod cu_max` (`cu_config`).
#[repr(C)]
#[derive(Clone, Copy)]
struct Selection {
    magic: u64,
    max_id: c_int,
    id: c_int,
    cu_max: c_int,
    /// Whether the selection is of a matmul on zlocm's kernels, cuSPARSELt's selection not initialized.
    dense: c_int,
    search_iterations: c_int,
}

impl Selection {
    /// The cuSPARSELt configuration of rocSPARSELt's `id`, of `cu_max` configurations.
    fn cu_config(id: c_int, cu_max: c_int) -> c_int {
        id.rem_euclid(cu_max.max(1))
    }
}

/// The number of configurations rocSPARSELt gives a matmul on gfx950 (`config_max_id`): `findTopConfigs` asks
/// Tensile for the top 10 solutions (rocsparselt_auxiliary.cpp:1158-1229), and Tensile gives every solution of the
/// problem type's logic, the gfx950 `Gridbased` file of its types, transposes and structured side
/// (projects/hipsparselt/library/src/hcc_detail/rocsparselt/src/spmm/Tensile/Logic/asm_full/gfx950/Gridbased,
/// whatever the sizes; checked against the real library by tests/image/hipsparselt_configs.cpp). Indexed as Tensile
/// names the problem in column-major terms: structured A or B, then A transposed (`Alik`), then B (`Bjlk`).
fn rocsparselt_configs(e: &Epilogue) -> c_int {
    // Rows: f16, bf16, int8, int8 to f16, int8 to bf16, e4m3, e5m2; columns: SPA NN NT TN TT, SPB NN NT TN TT.
    const COUNTS: [[c_int; 8]; 7] = [
        [10, 8, 9, 10, 10, 10, 10, 10],
        [10, 8, 9, 10, 10, 10, 10, 10],
        [9, 8, 10, 10, 8, 10, 10, 10],
        [9, 8, 10, 8, 10, 8, 10, 9],
        [9, 8, 10, 8, 10, 8, 10, 9],
        [10, 10, 10, 10, 10, 10, 10, 10],
        [8, 8, 8, 10, 10, 8, 10, 8],
    ];
    let row = match (e.a.kind, e.d.kind) {
        (HIP_R_16F, _) => 0,
        (HIP_R_16BF, _) => 1,
        (HIP_R_8I, HIP_R_16F) => 3,
        (HIP_R_8I, HIP_R_16BF) => 4,
        (HIP_R_8I, _) => 2,
        (HIP_R_8F_E4M3, _) => 5,
        (HIP_R_8F_E5M2, _) => 6,
        _ => return 0,
    };
    let (mut sparse_b, mut ta, mut tb) =
        (e.a.sparsity < 0, e.op_a == HIPSPARSE_OPERATION_TRANSPOSE, e.op_b == HIPSPARSE_OPERATION_TRANSPOSE);
    // Row-major matrices are the transposed column-major problem: D^T = B^T A^T.
    if e.d.order == hipsparseOrder_t::HIPSPARSE_ORDER_ROW {
        (sparse_b, ta, tb) = (!sparse_b, tb, ta);
    }
    COUNTS[row][usize::from(sparse_b) * 4 + usize::from(ta) * 2 + usize::from(tb)]
}

/// The rocSPARSELt compressed layout of `kernels/sparselt.cu`'s `Compressed`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Compressed {
    m: i64,
    k: i64,
    s0: i64,
    s1: i64,
    bs: i64,
    cs0: i64,
    cs1: i64,
    cbs: i64,
    ms0: i64,
    mbs: i64,
    batches: i64,
    mask: u32,
}

/// The bytes of an element of `kind` in rocSPARSELt's compressed matrices (`datatype_bpe` of
/// `rocsparselt_metadata_offset_in_compressed_matrix`, rocsparselt_spmm_utils.hpp:101-130): 0 for other types.
fn compressed_bpe(kind: hipDataType::Type) -> i64 {
    match kind {
        HIP_R_32F => 4,
        HIP_R_16F | HIP_R_16BF => 2,
        HIP_R_8F_E4M3 | HIP_R_8F_E5M2 | HIP_R_8I => 1,
        _ => 0,
    }
}

/// The kernel suffix and nonzero mask of a type rocSPARSELt compresses (`rocsparselt_smfmac_compress_impl`: f16,
/// bf16, int8 and OCP's 8-bit floats); `not_implemented` (`HIPSPARSE_STATUS_NOT_SUPPORTED`) for the others.
fn compressible(kind: hipDataType::Type) -> Result<(&'static str, u32), Status> {
    match kind {
        HIP_R_16F | HIP_R_16BF => Ok(("u16", 0x7fff)),
        HIP_R_8I => Ok(("u8", 0xff)),
        HIP_R_8F_E4M3 | HIP_R_8F_E5M2 => Ok(("u8", 0x7f)),
        _ => Err(HIPSPARSE_STATUS_NOT_SUPPORTED),
    }
}

/// The compressed layout of the structured matrix `l` as operand A (`sparse_a`) or B under `op`, as rocSPARSELt
/// lays it out (`initSparseMatrixLayout`, rocsparselt_spmm_utils.hpp:64-99; `get_compress_matrix_size` and
/// `rocsparselt_smfmac_compress`, rocsparselt_compress.cpp): the values of every batch (`c_ld` x `c_n` each), then
/// the metadata (`c_ld c_n / 4` bytes each). Returns it with the values' bytes and the whole size.
fn compressed_layout(l: &Layout, sparse_a: bool, op: hipsparseOperation_t::Type) -> (Compressed, i64, i64) {
    let t = op == HIPSPARSE_OPERATION_TRANSPOSE;
    let row = l.order == hipsparseOrder_t::HIPSPARSE_ORDER_ROW;
    let (c_k, mut c_ld, mut c_n);
    if sparse_a {
        let (m, k) = if t { (l.cols, l.rows) } else { (l.rows, l.cols) };
        c_k = k / 2;
        (c_ld, c_n) = (m, c_k);
    } else {
        let (k, n) = if t { (l.cols, l.rows) } else { (l.rows, l.cols) };
        c_k = k / 2;
        (c_ld, c_n) = (c_k, n);
    }
    if t != row {
        std::mem::swap(&mut c_ld, &mut c_n);
    }
    let (m, k, mut s0, mut s1, mut cs0, mut cs1) = if sparse_a {
        let (m, k) = if t { (l.cols, l.rows) } else { (l.rows, l.cols) };
        if t { (m, k, l.ld, 1, c_ld, 1) } else { (m, k, 1, l.ld, 1, c_ld) }
    } else {
        let (m, k) = if t { (l.rows, l.cols) } else { (l.cols, l.rows) };
        if t { (m, k, 1, l.ld, 1, c_ld) } else { (m, k, l.ld, 1, c_ld, 1) }
    };
    if row {
        std::mem::swap(&mut s0, &mut s1);
        std::mem::swap(&mut cs0, &mut cs1);
    }
    // A broadcast matrix (batch stride 0) has one batch to compress.
    let batches = if l.batch_stride == 0 { 1 } else { i64::from(l.batches.max(1)) };
    let bs = if l.batch_stride == 0 { l.ld * if row { l.rows } else { l.cols } } else { l.batch_stride };
    let per = c_ld * c_n;
    let mask = compressible(l.kind).map_or(0, |(_, m)| m);
    let c = Compressed { m, k, s0, s1, bs, cs0, cs1, cbs: per, ms0: c_k / 4, mbs: per / 4, batches, mask };
    let values = batches * per * compressed_bpe(l.kind);
    (c, values, per / 4 * batches + values)
}

/// The structured operand of a matmul: its layout, whether it is A, and its operation.
fn structured_operand(e: &Epilogue) -> (Layout, bool, hipsparseOperation_t::Type) {
    if e.a.sparsity >= 0 { (e.a, true, e.op_a) } else { (e.b, false, e.op_b) }
}

/// Runs `compress_*` (`decompress`: `decompress_*`) over `c` on `stream`: from the dense `dense` into the
/// compressed `comp`, or back.
///
/// # Safety
/// The matrices hold what `c` lays out.
unsafe fn compression(
    kind: hipDataType::Type,
    c: &Compressed,
    values: i64,
    dense: *mut c_void,
    comp: *mut c_void,
    decompress: bool,
    stream: hipStream_t,
) -> Result<(), Status> {
    let (suffix, _) = compressible(kind)?;
    let total = (c.batches * c.m * (c.k / 8)) as u64;
    // SAFETY: the metadata follows the values.
    let meta = unsafe { comp.cast::<u8>().add(values as usize) };
    if decompress {
        launch(&format!("decompress_{suffix}"), total, stream, &args![*c, comp, meta, dense])
    } else {
        launch(&format!("compress_{suffix}"), total, stream, &args![*c, dense, comp, meta])
    }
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

/// Initializes the handle in the current context (the HIP device's), which its calls run in after.
pub unsafe fn hipsparseLtInit(handle: *mut hipsparseLtHandle_t) -> Status {
    let f = lt!(cusparseLtInit);
    // SAFETY: the caller's handle.
    let s = status(unsafe { f(handle.cast()) });
    if s == HIPSPARSE_STATUS_SUCCESS {
        crate::entry::HANDLES.insert(handle.cast());
    }
    s
}

pub unsafe fn hipsparseLtDestroy(handle: Handle) -> Status {
    let f = lt!(cusparseLtDestroy);
    // SAFETY: the caller's handle.
    let s = status(unsafe { f(handle.cast()) });
    crate::entry::HANDLES.remove(handle.cast());
    s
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
    or_return!(validate_matrix(handle, descr.cast(), rows, cols, ld, kind, order));
    let t = data_type(kind);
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
        let sparsity = sparsity.map_or(-1, |s| s as i32);
        // rocSPARSELt's default batch stride (rocsparselt_auxiliary.cpp:167, :258); 0 repeats the matrix.
        let batch_stride = ld * if order == hipsparseOrder_t::HIPSPARSE_ORDER_COL { cols } else { rows };
        let lt = u32::from(s == 0);
        let layout =
            Layout { magic: MAGIC, rows, cols, ld, kind, order, batches: 1, batch_stride, alignment, sparsity, lt };
        record::<Layout, _>(descr).write_unaligned(layout);
        HIPSPARSE_STATUS_SUCCESS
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
        let s = match read::<Layout, _>(matDescr) {
            Ok(l) if l.lt == 0 => 0,
            _ => f(matDescr.cast()),
        };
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
        if let Ok(mut l) = read::<Layout, _>(matDescr)
            && l.lt == 0
        {
            // rocSPARSELt's `rocsparselt_mat_descr_set_attribute` (rocsparselt_auxiliary.cpp:326-448): exactly the
            // value's size, at least one batch, a stride of 0 or at least the matrix's.
            if handle.is_null() || data.is_null() {
                return HIPSPARSE_STATUS_INVALID_VALUE;
            }
            match matAttribute {
                HIPSPARSELT_MAT_NUM_BATCHES => match value::<i32>(data, dataSize) {
                    Ok(n) if n >= 1 => l.batches = n,
                    _ => return HIPSPARSE_STATUS_INVALID_VALUE,
                },
                HIPSPARSELT_MAT_BATCH_STRIDE => {
                    let least = l.ld * if l.order == hipsparseOrder_t::HIPSPARSE_ORDER_COL { l.cols } else { l.rows };
                    match value::<i64>(data, dataSize) {
                        Ok(st) if st == 0 || st >= least => l.batch_stride = st,
                        _ => return HIPSPARSE_STATUS_INVALID_VALUE,
                    }
                }
                _ => {}
            }
            record::<Layout, _>(matDescr).write_unaligned(l);
            return HIPSPARSE_STATUS_SUCCESS;
        }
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
    use hipsparseLtMatDescAttribute_t::*;
    let f = lt!(cusparseLtMatDescGetAttribute);
    // SAFETY: the caller's descriptor and data.
    unsafe {
        if let Ok(l) = read::<Layout, _>(matDescr)
            && l.lt == 0
        {
            // rocSPARSELt's `rocsparselt_mat_descr_get_attribute` (rocsparselt_auxiliary.cpp:450-520): at least the
            // value's size.
            if handle.is_null() || data.is_null() {
                return HIPSPARSE_STATUS_INVALID_VALUE;
            }
            match matAttribute {
                HIPSPARSELT_MAT_NUM_BATCHES if dataSize >= 4 => data.cast::<i32>().write_unaligned(l.batches),
                HIPSPARSELT_MAT_BATCH_STRIDE if dataSize >= 8 => data.cast::<i64>().write_unaligned(l.batch_stride),
                _ => return HIPSPARSE_STATUS_INVALID_VALUE,
            }
            return HIPSPARSE_STATUS_SUCCESS;
        }
        status(f(handle.cast(), matDescr.cast(), matAttribute, data, dataSize))
    }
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
    let valid_op = |op| matches!(op, HIPSPARSE_OPERATION_NON_TRANSPOSE | HIPSPARSE_OPERATION_TRANSPOSE);
    if !valid_op(opA) || !valid_op(opB) {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    // SAFETY: the caller's descriptors.
    unsafe {
        let a = or_return!(read::<Layout, _>(matA));
        let b = or_return!(read::<Layout, _>(matB));
        let c = or_return!(read::<Layout, _>(matC));
        let d = or_return!(read::<Layout, _>(matD));
        or_return!(validate_matmul(opA, opB, &a, &b, &c, &d, computeType));
        // A matmul rocSPARSELt runs that cuSPARSELt refuses (8-bit integers in other layouts or sizes than its, 8-bit
        // floats without the GPU's support) runs on zlocm's kernels.
        let lt = [a, b, c, d].iter().all(|l| l.lt != 0)
            && f(
                handle.cast(),
                matmulDescr.cast(),
                opA,
                opB,
                matA.cast(),
                matB.cast(),
                matC.cast(),
                matD.cast(),
                compute,
            ) == 0;
        let dense = u32::from(!lt);
        {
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
                a,
                b,
                c,
                op_a: opA,
                op_b: opB,
                compute,
                bias_pointer: 0,
                bias_stride: 0,
                alpha_vector: 0,
                beta_vector: 0,
                own: 0,
                conversion: [0; 3],
                product_ws: 0,
                sel: 0,
                dense,
                sparse_mat_pointer: 0,
            };
            record::<Epilogue, _>(matmulDescr).write_unaligned(e);
        }
        HIPSPARSE_STATUS_SUCCESS
    }
}

/// rocSPARSELt's `validateMatmulDescrArgs` (rocsparselt_spmm_utils.hpp:281-397 of ROCm 7.2.4) after the operations:
/// sizes that do not multiply are `invalid_size`, types other than `valid_matmul_datatypes`' and a pair of operands
/// not one structured `not_implemented`, C or D structured or of other orders `invalid_value`.
fn validate_matmul(
    op_a: hipsparseOperation_t::Type,
    op_b: hipsparseOperation_t::Type,
    a: &Layout,
    b: &Layout,
    c: &Layout,
    d: &Layout,
    compute: hipsparseLtComputetype_t::Type,
) -> Result<(), Status> {
    let n_op = |op| op == HIPSPARSE_OPERATION_NON_TRANSPOSE;
    let (m, k) = if n_op(op_a) { (a.rows, a.cols) } else { (a.cols, a.rows) };
    let (k2, n) = if n_op(op_b) { (b.rows, b.cols) } else { (b.cols, b.rows) };
    if k != k2 || m != (c.rows | d.rows) || n != (c.cols | d.cols) {
        return Err(HIPSPARSE_STATUS_INVALID_VALUE);
    }
    if !matmul_types_valid(a.kind, b.kind, c.kind, d.kind, compute) || (a.sparsity >= 0) == (b.sparsity >= 0) {
        return Err(HIPSPARSE_STATUS_NOT_SUPPORTED);
    }
    if c.sparsity >= 0 || d.sparsity >= 0 || c.order != d.order {
        return Err(HIPSPARSE_STATUS_INVALID_VALUE);
    }
    Ok(())
}

/// Whether zlocm's kernels (`kernels/sparselt.cu`) apply an activation to D of type `t`: in place for D of the
/// computation's type (f32), else finishing the computation from a wider product (16-bit floats, int8).
fn own_activation(t: hipDataType::Type) -> bool {
    matches!(t, HIP_R_32F | HIP_R_16F | HIP_R_16BF | HIP_R_8I)
}

/// The bias types rocSPARSELt's kernels for gfx950 take for D of type `d`: f32, or D's 16-bit float type (the
/// `BiasDataTypeList` of `library/src/hcc_detail/rocsparselt/src/spmm/Tensile/Logic/asm_full/gfx950/*.yaml` of
/// hipSPARSELt 7.2.4: `[0, 4]` for half output, `[0, 7]` for bfloat16 output, `[0]` otherwise).
fn bias_allowed(d: hipDataType::Type, bias: hipDataType::Type) -> bool {
    bias == HIP_R_32F || (bias == d && matches!(d, HIP_R_16F | HIP_R_16BF))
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
        let dense = e.dense != 0;
        let set = |attr, v: *const c_void, n| {
            if dense { Ok(()) } else { check(f(handle.cast(), matmulDescr.cast(), attr, v, n)) }
        };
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
                    if enable != 0 && own && !own_activation(e.d.kind) {
                        e.activation = NONE;
                        switches(&e)?;
                        return Err(HIPSPARSE_STATUS_NOT_SUPPORTED);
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
                // rocSPARSELt takes any type here (`rocsparselt_auxiliary.cpp:925-929` of hipSPARSELt 7.2.4) and
                // finds no kernel at the algorithm selection for one its kernels lack (`bias_allowed`). cuSPARSELt's
                // bias has the default type; zlocm's epilogue adds a bias of another type (`own`).
                HIPSPARSELT_MATMUL_BIAS_TYPE => {
                    e.bias_type = value::<hipDataType::Type>(data, dataSize)?;
                    Ok(())
                }
                HIPSPARSELT_MATMUL_ALPHA_VECTOR_SCALING => {
                    set(a::CUSPARSELT_MATMUL_ALPHA_VECTOR_SCALING, data, dataSize)?;
                    e.alpha_vector = value::<i32>(data, dataSize)?;
                    Ok(())
                }
                HIPSPARSELT_MATMUL_BETA_VECTOR_SCALING => {
                    set(a::CUSPARSELT_MATMUL_BETA_VECTOR_SCALING, data, dataSize)?;
                    e.beta_vector = value::<i32>(data, dataSize)?;
                    Ok(())
                }
                HIPSPARSELT_MATMUL_BIAS_STRIDE => {
                    set(a::CUSPARSELT_MATMUL_BIAS_STRIDE, data, dataSize)?;
                    e.bias_stride = value::<i64>(data, dataSize)?;
                    Ok(())
                }
                HIPSPARSELT_MATMUL_BIAS_POINTER => {
                    set(a::CUSPARSELT_MATMUL_BIAS_POINTER, data, dataSize)?;
                    e.bias_pointer = value::<u64>(data, dataSize)?;
                    Ok(())
                }
                HIPSPARSELT_MATMUL_SPARSE_MAT_POINTER => {
                    set(a::CUSPARSELT_MATMUL_SPARSE_MAT_POINTER, data, dataSize)?;
                    e.sparse_mat_pointer = value::<u64>(data, dataSize)?;
                    Ok(())
                }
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
        let get = |attr| {
            if e.dense == 0 {
                return status(f(handle.cast(), matmulDescr.cast(), attr, data, dataSize));
            }
            match attr {
                a::CUSPARSELT_MATMUL_ALPHA_VECTOR_SCALING => put((&raw const e.alpha_vector).cast(), 4),
                a::CUSPARSELT_MATMUL_BETA_VECTOR_SCALING => put((&raw const e.beta_vector).cast(), 4),
                a::CUSPARSELT_MATMUL_BIAS_STRIDE => put((&raw const e.bias_stride).cast(), 8),
                a::CUSPARSELT_MATMUL_BIAS_POINTER => put((&raw const e.bias_pointer).cast(), 8),
                _ => put((&raw const e.sparse_mat_pointer).cast(), 8),
            }
        };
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
    unsafe {
        // rocSPARSELt finds no kernel for a bias of a type its kernels lack: `rocsparselt_auxiliary.cpp:1220-1226`
        // of hipSPARSELt 7.2.4 (`not_implemented`).
        if let Ok(e) = read::<Epilogue, _>(matmulDescr)
            && e.bias_pointer != 0
            && !bias_allowed(e.d.kind, e.bias_type)
        {
            return HIPSPARSE_STATUS_NOT_SUPPORTED;
        }
        if handle.is_null() || algSelection.is_null() {
            return HIPSPARSE_STATUS_INVALID_VALUE;
        }
        let mut e = or_return!(read::<Epilogue, _>(matmulDescr));
        let max_id = rocsparselt_configs(&e);
        if max_id == 0 {
            return HIPSPARSE_STATUS_NOT_SUPPORTED;
        }
        // cuSPARSELt's selection, when it has kernels for the matmul; else the matmul runs on zlocm's from now on.
        let mut cu_max: c_int = 1;
        if e.dense == 0 && f(handle.cast(), algSelection.cast(), matmulDescr.cast(), alg) == 0 {
            let max = cu::cusparseLtMatmulAlgAttribute_t::CUSPARSELT_MATMUL_ALG_CONFIG_MAX_ID;
            let get = lt!(cusparseLtMatmulAlgGetAttribute);
            or_return!(check(get(handle.cast(), algSelection.cast(), max, (&raw mut cu_max).cast(), 4)));
        } else if e.dense == 0 {
            e.dense = 1;
            record::<Epilogue, _>(matmulDescr).write_unaligned(e);
        }
        let sel = Selection { magic: MAGIC, max_id, id: 0, cu_max, dense: e.dense as c_int, search_iterations: 10 };
        record::<Selection, _>(algSelection).write_unaligned(sel);
        HIPSPARSE_STATUS_SUCCESS
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn hipsparseLtMatmulAlgSelectionDestroy(selection: *const hipsparseLtMatmulAlgSelection_t) -> Status {
    crate::entry::call("hipsparseLtMatmulAlgSelectionDestroy", || unsafe {
        let state = or_return!(read::<Selection, _>(selection));
        if state.dense == 0 {
            let destroy = lt!(cusparseLtMatmulAlgSelectionDestroy);
            or_return!(check(destroy(selection.cast())));
        }
        record::<u64, _>(selection).write_unaligned(0);
        HIPSPARSE_STATUS_SUCCESS
    })
}

/// rocSPARSELt's answer for an algorithm attribute it has no case for: the split-K attributes and any past them
/// are `rocsparselt_status_not_implemented` (`HIPSPARSE_STATUS_NOT_SUPPORTED`) once the handle, selection and data
/// pointers pass (projects/hipsparselt/library/src/hcc_detail/rocsparselt/src/rocsparselt_auxiliary.cpp:1252-1347
/// set, :1372-1434 get, where a `dataSize` below an int is `invalid_size` first; hipsparselt.cpp:225-245 throws
/// `NOT_SUPPORTED` for attributes past the split-K ones). rocSPARSELt has no split-K.
fn unsupported_alg_attribute(
    handle: Handle,
    sel: *const c_void,
    attribute: hipsparseLtMatmulAlgAttribute_t::Type,
    data: *const c_void,
    get_size: Option<usize>,
) -> Option<Status> {
    if attribute < HIPSPARSELT_MATMUL_SPLIT_K {
        return None;
    }
    if attribute > HIPSPARSELT_MATMUL_SPLIT_K_BUFFERS {
        return Some(HIPSPARSE_STATUS_NOT_SUPPORTED);
    }
    if handle.is_null() || sel.is_null() || data.is_null() || get_size.is_some_and(|n| n < 4) {
        return Some(HIPSPARSE_STATUS_INVALID_VALUE);
    }
    Some(HIPSPARSE_STATUS_NOT_SUPPORTED)
}

pub unsafe fn hipsparseLtMatmulAlgSetAttribute(
    handle: Handle,
    algSelection: *mut hipsparseLtMatmulAlgSelection_t,
    attribute: hipsparseLtMatmulAlgAttribute_t::Type,
    data: *const c_void,
    dataSize: usize,
) -> Status {
    if let Some(s) = unsupported_alg_attribute(handle, algSelection.cast(), attribute, data, None) {
        return s;
    }
    let f = lt!(cusparseLtMatmulAlgSetAttribute);
    if matches!(attribute, HIPSPARSELT_MATMUL_ALG_CONFIG_ID | HIPSPARSELT_MATMUL_ALG_CONFIG_MAX_ID) {
        // rocSPARSELt's (rocsparselt_auxiliary.cpp:1252-1347): an id of exactly an int below `config_max_id` (a
        // negative one taken as it is), and the maximum only for query.
        if handle.is_null() || data.is_null() {
            return HIPSPARSE_STATUS_INVALID_VALUE;
        }
        // SAFETY: the caller's selection and data.
        unsafe {
            let mut sel = or_return!(read::<Selection, _>(algSelection));
            if attribute == HIPSPARSELT_MATMUL_ALG_CONFIG_MAX_ID || dataSize != 4 {
                return HIPSPARSE_STATUS_INVALID_VALUE;
            }
            let id = data.cast::<c_int>().read_unaligned();
            if id >= sel.max_id {
                return HIPSPARSE_STATUS_INVALID_VALUE;
            }
            let cu_id = Selection::cu_config(id, sel.cu_max);
            let s = if sel.dense != 0 {
                0
            } else {
                f(handle.cast(), algSelection.cast(), attribute, (&raw const cu_id).cast(), 4)
            };
            if s != 0 {
                return status(s);
            }
            sel.id = id;
            record::<Selection, _>(algSelection).write_unaligned(sel);
        }
        return HIPSPARSE_STATUS_SUCCESS;
    }
    // SAFETY: the caller's selection and data.
    unsafe {
        if let Ok(mut sel) = read::<Selection, _>(algSelection)
            && sel.dense != 0
        {
            // rocSPARSELt's search iterations: exactly an int, at least 1 (rocsparselt_auxiliary.cpp:1324-1340).
            if attribute != HIPSPARSELT_MATMUL_SEARCH_ITERATIONS {
                return HIPSPARSE_STATUS_NOT_SUPPORTED;
            }
            let n = or_return!(value::<c_int>(data, dataSize));
            if n < 1 {
                return HIPSPARSE_STATUS_INVALID_VALUE;
            }
            sel.search_iterations = n;
            record::<Selection, _>(algSelection).write_unaligned(sel);
            return HIPSPARSE_STATUS_SUCCESS;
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
    if let Some(s) = unsupported_alg_attribute(handle, algSelection.cast(), attribute, data, Some(dataSize)) {
        return s;
    }
    let f = lt!(cusparseLtMatmulAlgGetAttribute);
    if matches!(attribute, HIPSPARSELT_MATMUL_ALG_CONFIG_ID | HIPSPARSELT_MATMUL_ALG_CONFIG_MAX_ID) {
        if handle.is_null() || data.is_null() {
            return HIPSPARSE_STATUS_INVALID_VALUE;
        }
        // SAFETY: the caller's selection and data.
        unsafe {
            let sel = or_return!(read::<Selection, _>(algSelection));
            if dataSize < 4 {
                return HIPSPARSE_STATUS_INVALID_VALUE;
            }
            let v = if attribute == HIPSPARSELT_MATMUL_ALG_CONFIG_ID { sel.id } else { sel.max_id };
            data.cast::<c_int>().write_unaligned(v);
        }
        return HIPSPARSE_STATUS_SUCCESS;
    }
    // SAFETY: the caller's selection and data.
    unsafe {
        if let Ok(sel) = read::<Selection, _>(algSelection)
            && sel.dense != 0
        {
            if data.is_null() || dataSize < 4 {
                return HIPSPARSE_STATUS_INVALID_VALUE;
            }
            if attribute != HIPSPARSELT_MATMUL_SEARCH_ITERATIONS {
                return HIPSPARSE_STATUS_NOT_SUPPORTED;
            }
            data.cast::<c_int>().write_unaligned(sel.search_iterations);
            return HIPSPARSE_STATUS_SUCCESS;
        }
        status(f(handle.cast(), algSelection.cast(), attribute, data, dataSize))
    }
}

/// The plan's workspace: the conversion of rocSPARSELt's compressed operand into cuSPARSELt's (`Epilogue::
/// conversion`), then the product's.
pub unsafe fn hipsparseLtMatmulGetWorkspace(
    handle: Handle,
    plan: *const hipsparseLtMatmulPlan_t,
    workspaceSize: *mut usize,
) -> Status {
    if handle.is_null() || workspaceSize.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    // SAFETY: the caller's plan and size.
    unsafe {
        let e = or_return!(read::<Epilogue, _>(plan));
        workspaceSize.write((e.conversion.iter().sum::<u64>() + e.product_ws) as usize);
    }
    HIPSPARSE_STATUS_SUCCESS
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
        let mut e = or_return!(read::<Epilogue, _>(matmulDescr));
        if e.bias_pointer != 0 && !bias_allowed(e.d.kind, e.bias_type) {
            return HIPSPARSE_STATUS_NOT_SUPPORTED;
        }
        let sel = or_return!(read::<Selection, _>(algSelection));
        if e.dense != 0 || sel.dense != 0 {
            // zlocm's kernels: the structured operand made dense, then the 32-bit product.
            let (l, _, _) = structured_operand(&e);
            let al = |x: u64| x.next_multiple_of(256);
            let dense = KLayout::of(&l).extent(l.batches) * compressed_bpe(l.kind) as u64;
            let product = e.d.rows as u64 * e.d.cols as u64 * u64::from(e.d.batches.max(1) as u32) * 4;
            (e.dense, e.own, e.sel) = (1, 0, algSelection as u64);
            (e.conversion, e.product_ws) = ([al(dense), 0, 0], al(product));
            record::<Epilogue, _>(plan).write_unaligned(e);
            return HIPSPARSE_STATUS_SUCCESS;
        }
        let s = f(handle.cast(), plan.cast(), matmulDescr.cast(), algSelection.cast());
        if s != 0 {
            return status(s);
        }
        e.own = 0;
        e.sel = algSelection as u64;
        let sizes = (|| -> Result<([u64; 3], u64), Status> {
            let (l, _, _) = structured_operand(&e);
            let dense = KLayout::of(&l).extent(l.batches) * compressed_bpe(l.kind) as u64;
            let (mut comp, mut buf, mut ws) = (0, 0, 0);
            check(ltf!(cusparseLtSpMMACompressedSize)(handle.cast(), plan.cast(), &mut comp, &mut buf))?;
            check(ltf!(cusparseLtMatmulGetWorkspace)(handle.cast(), plan.cast(), &mut ws))?;
            let al = |x: u64| x.next_multiple_of(256);
            Ok(([al(dense), al(comp as u64), al(buf as u64)], ws as u64))
        })();
        match sizes {
            Ok((conversion, ws)) => (e.conversion, e.product_ws) = (conversion, ws),
            Err(st) => {
                lt!(cusparseLtMatmulPlanDestroy)(plan.cast());
                return st;
            }
        }
        if needs_own(&e) {
            match Own::new(handle, &e, algSelection) {
                Ok(own) => {
                    e.product_ws = own.workspace(&e);
                    e.own = Box::into_raw(Box::new(own)) as u64;
                }
                Err(st) => {
                    lt!(cusparseLtMatmulPlanDestroy)(plan.cast());
                    return st;
                }
            }
        }
        record::<Epilogue, _>(plan).write_unaligned(e);
        HIPSPARSE_STATUS_SUCCESS
    }
}

pub unsafe fn hipsparseLtMatmulPlanDestroy(plan: *const hipsparseLtMatmulPlan_t) -> Status {
    let f = lt!(cusparseLtMatmulPlanDestroy);
    // SAFETY: the caller's plan.
    unsafe {
        if let Ok(e) = read::<Epilogue, _>(plan)
            && e.dense != 0
        {
            record::<u64, _>(plan).write_unaligned(0);
            return HIPSPARSE_STATUS_SUCCESS;
        }
        let s = f(plan.cast());
        if s == 0 {
            if let Ok(e) = read::<Epilogue, _>(plan)
                && e.own != 0
            {
                drop(Box::from_raw(e.own as *mut Own));
            }
            record::<u64, _>(plan).write_unaligned(0);
        }
        status(s)
    }
}

static KERNELS: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/sparselt.fatbin")));

/// Whether the plan of `e` runs on zlocm's own epilogue (`Own`): D of 16-bit floats or 8-bit integers, whose
/// conversion must follow the activation and bias, with an activation cuSPARSELt lacks or a bias of a type other
/// than cuSPARSELt's (hipSPARSELt's default).
fn needs_own(e: &Epilogue) -> bool {
    let own_act = matches!(
        e.activation,
        HIPSPARSELT_MATMUL_ACTIVATION_ABS
            | HIPSPARSELT_MATMUL_ACTIVATION_LEAKYRELU
            | HIPSPARSELT_MATMUL_ACTIVATION_SIGMOID
            | HIPSPARSELT_MATMUL_ACTIVATION_TANH
    );
    let own_bias = e.bias_pointer != 0 && e.bias_type != default_bias(e.a.kind);
    matches!(e.d.kind, HIP_R_16F | HIP_R_16BF | HIP_R_8I) && (own_act || own_bias)
}

/// A matrix layout as `kernels/sparselt.cu`'s `Layout`: batches of rows x cols, `stride` apart.
#[repr(C)]
#[derive(Clone, Copy)]
struct KLayout {
    rows: i64,
    cols: i64,
    ld: i64,
    stride: i64,
    col_major: c_int,
}

impl KLayout {
    fn of(l: &Layout) -> Self {
        let col_major = l.order == hipsparseOrder_t::HIPSPARSE_ORDER_COL;
        KLayout { rows: l.rows, cols: l.cols, ld: l.ld, stride: l.batch_stride, col_major: c_int::from(col_major) }
    }

    /// Elements from the first batch's first to one past the last batch's last.
    fn extent(&self, batches: i32) -> u64 {
        let last = if self.col_major != 0 {
            (self.cols - 1) * self.ld + self.rows
        } else {
            (self.rows - 1) * self.ld + self.cols
        };
        (i64::from(batches.max(1) - 1) * self.stride + last).max(0) as u64
    }
}

/// `Finish` of `kernels/sparselt.cu`.
#[repr(C)]
struct Finish {
    total: u64,
    d: KLayout,
    c: KLayout,
    acc: KLayout,
    hi: *const c_void,
    lo: *const c_void,
    cmat: *const c_void,
    dmat: *mut c_void,
    alpha_dev: *const f32,
    alpha_host: f32,
    alpha_vector: c_int,
    beta_dev: *const f32,
    beta_host: f32,
    beta_vector: c_int,
    bias: *const c_void,
    bias_type: c_int,
    bias_stride: i64,
    kind: c_int,
    a: f32,
    b: f32,
}

/// The activation's kernel number and parameters.
fn activation(e: &Epilogue) -> (c_int, f32, f32) {
    match e.activation {
        HIPSPARSELT_MATMUL_ACTIVATION_RELU => (0, e.relu_threshold, e.relu_upperbound),
        HIPSPARSELT_MATMUL_ACTIVATION_GELU => (3, e.gelu_scaling, 0.0),
        HIPSPARSELT_MATMUL_ACTIVATION_ABS => (9, 0.0, 0.0),
        HIPSPARSELT_MATMUL_ACTIVATION_LEAKYRELU => (10, e.leakyrelu_alpha, 0.0),
        HIPSPARSELT_MATMUL_ACTIVATION_SIGMOID => (12, 0.0, 0.0),
        HIPSPARSELT_MATMUL_ACTIVATION_TANH => (13, e.tanh_alpha, e.tanh_beta),
        _ => (-1, 0.0, 0.0),
    }
}

/// A plan's own product: cuSPARSELt's matmul of the plan's A and B, without scaling, bias or activation, into a
/// wider type (`acc`: int32 for 8-bit integers; for 16-bit floats, which cuSPARSELt does not multiply into f32, D's
/// type twice, the second time the rest of the product, so that the two sum to the f32 product), which `finish_*` then scales, adds C and the bias
/// to, activates and converts to D, as rocSPARSELt's kernels do in one pass. cuSPARSELt's compressed A depends on
/// A's descriptor alone (`cusparseLtSpMMACompress2`), so the plan's compressed A serves this product too.
struct Own {
    a: Box<cu::cusparseLtMatDescriptor_t>,
    b: Box<cu::cusparseLtMatDescriptor_t>,
    c: Box<cu::cusparseLtMatDescriptor_t>,
    matmul: Box<cu::cusparseLtMatmulDescriptor_t>,
    sel: Box<cu::cusparseLtMatmulAlgSelection_t>,
    acc: hipDataType::Type,
    handle: Handle,
    /// The user's algorithm selection, which the plan follows as rocSPARSELt's plans do theirs (its configuration
    /// read at each matmul, a search's best written back).
    user_sel: u64,
    /// The configurations of the product (cuSPARSELt's `CONFIG_MAX_ID` of `sel`).
    configs: c_int,
    /// Whether `sel` is initialized.
    sel_ready: bool,
    planned: std::sync::Mutex<Planned>,
}

/// The product's cuSPARSELt plans, one per configuration of `Own::sel` made when first used (with its workspace
/// bytes), kept to the end: cuSPARSELt fails making a plan after destroying another of the same descriptors.
struct Planned {
    plans: Vec<Option<(Box<cu::cusparseLtMatmulPlan_t>, usize)>>,
    /// The configuration the product runs on.
    config: c_int,
    /// The user's selection's configuration when last followed (or searched): a later one is followed again.
    followed: Option<c_int>,
}

impl Planned {
    /// The plan of the current configuration and its workspace bytes.
    fn current(&self) -> Result<(&cu::cusparseLtMatmulPlan_t, usize), Status> {
        match self.plans.get(self.config as usize) {
            Some(Some((plan, ws))) => Ok((plan, *ws)),
            _ => Err(HIPSPARSE_STATUS_INTERNAL_ERROR),
        }
    }
}

impl Own {
    /// # Safety
    /// `handle` is the plan's, alive as long as the plan.
    unsafe fn new(
        handle: Handle,
        e: &Epilogue,
        user_sel: *const hipsparseLtMatmulAlgSelection_t,
    ) -> Result<Own, Status> {
        let acc = if e.d.kind == HIP_R_8I { HIP_R_32I } else { e.d.kind };
        let h = handle.cast::<cu::cusparseLtHandle_t>();
        let set_attr = ltf!(cusparseLtMatDescSetAttribute);
        let init = |l: &Layout, kind: hipDataType::Type| -> Result<Box<cu::cusparseLtMatDescriptor_t>, Status> {
            let mut m = Box::<cu::cusparseLtMatDescriptor_t>::default();
            // SAFETY: a descriptor of this box, with the recorded layout.
            unsafe {
                if l.sparsity >= 0 {
                    check(ltf!(cusparseLtStructuredDescriptorInit)(
                        h,
                        &mut *m,
                        l.rows,
                        l.cols,
                        l.ld,
                        l.alignment,
                        kind,
                        l.order,
                        l.sparsity as u32,
                    ))?;
                } else {
                    check(ltf!(cusparseLtDenseDescriptorInit)(
                        h,
                        &mut *m,
                        l.rows,
                        l.cols,
                        l.ld,
                        l.alignment,
                        kind,
                        l.order,
                    ))?;
                }
                if l.batches > 1 {
                    let n = l.batches;
                    check(set_attr(
                        h,
                        &mut *m,
                        cu::cusparseLtMatDescAttribute_t::CUSPARSELT_MAT_NUM_BATCHES,
                        (&raw const n).cast(),
                        4,
                    ))?;
                }
                if l.batches > 1 {
                    let st = l.batch_stride;
                    check(set_attr(
                        h,
                        &mut *m,
                        cu::cusparseLtMatDescAttribute_t::CUSPARSELT_MAT_BATCH_STRIDE,
                        (&raw const st).cast(),
                        8,
                    ))?;
                }
            }
            Ok(m)
        };
        let compute = if acc == HIP_R_32I { cu::CUSPARSE_COMPUTE_32I } else { e.compute };
        let (a, b) = (init(&e.a, e.a.kind)?, init(&e.b, e.b.kind)?);
        let c = init(&e.d, acc)?;
        let mut own = Own {
            a,
            b,
            c,
            matmul: Box::default(),
            sel: Box::default(),
            acc,
            handle,
            user_sel: user_sel as u64,
            configs: 1,
            sel_ready: false,
            planned: std::sync::Mutex::new(Planned { plans: Vec::new(), config: 0, followed: None }),
        };
        // SAFETY: descriptors of the boxes, which live as long as the plan.
        unsafe {
            check(ltf!(cusparseLtMatmulDescriptorInit)(
                h,
                &mut *own.matmul,
                e.op_a,
                e.op_b,
                &*own.a,
                &*own.b,
                &*own.c,
                &*own.c,
                compute,
            ))?;
            check(ltf!(cusparseLtMatmulAlgSelectionInit)(
                h,
                &mut *own.sel,
                &*own.matmul,
                cu::cusparseLtMatmulAlg_t::CUSPARSELT_MATMUL_ALG_DEFAULT,
            ))?;
            own.sel_ready = true;
            let get = ltf!(cusparseLtMatmulAlgGetAttribute);
            let max = cu::cusparseLtMatmulAlgAttribute_t::CUSPARSELT_MATMUL_ALG_CONFIG_MAX_ID;
            check(get(h, &*own.sel, max, (&raw mut own.configs).cast(), 4))?;
        }
        let first = own.user_selection().map(|s| s.id);
        let mut p = own.planned.lock().unwrap_or_else(|e| e.into_inner());
        p.plans.resize_with(own.configs.max(1) as usize, || None);
        own.plan_config(&mut p, Selection::cu_config(first.unwrap_or(0), own.configs))?;
        p.followed = first;
        drop(p);
        Ok(own)
    }

    /// The configurations of the user's algorithm selection.
    fn user_selection(&self) -> Option<Selection> {
        // SAFETY: the user's selection, alive as long as the plan (as rocSPARSELt's plans require theirs).
        unsafe { read::<Selection, _>(self.user_sel as *const hipsparseLtMatmulAlgSelection_t) }.ok()
    }

    /// An attribute of the user's algorithm selection, if cuSPARSELt answers for it.
    fn user_attr(&self, attr: cu::cusparseLtMatmulAlgAttribute_t::Type) -> Option<c_int> {
        let get = lt().ok()?.cusparseLtMatmulAlgGetAttribute.as_ref().ok()?;
        let mut v: c_int = 0;
        // SAFETY: the user's selection, alive as long as the plan (as rocSPARSELt's plans require theirs).
        let r = unsafe { get(self.handle.cast(), self.user_sel as *const _, attr, (&raw mut v).cast(), 4) };
        (r == 0).then_some(v)
    }

    /// Makes `p` the plan of configuration `config` of the product.
    fn plan_config(&self, p: &mut Planned, config: c_int) -> Result<(), Status> {
        let slot = p.plans.get_mut(config as usize).ok_or(HIPSPARSE_STATUS_INVALID_VALUE)?;
        if slot.is_none() {
            let h = self.handle.cast::<cu::cusparseLtHandle_t>();
            let mut plan = Box::<cu::cusparseLtMatmulPlan_t>::default();
            let mut ws = 0;
            // SAFETY: the plan's own objects; the selection's configuration set before the plan is made from it.
            unsafe {
                let id = cu::cusparseLtMatmulAlgAttribute_t::CUSPARSELT_MATMUL_ALG_CONFIG_ID;
                let sel = (&raw const *self.sel).cast_mut();
                check(ltf!(cusparseLtMatmulAlgSetAttribute)(h, sel, id, (&raw const config).cast(), 4))?;
                check(ltf!(cusparseLtMatmulPlanInit)(h, &mut *plan, &*self.matmul, &*self.sel))?;
                if let Err(e) = check(ltf!(cusparseLtMatmulGetWorkspace)(h, &*plan, &mut ws)) {
                    ltf!(cusparseLtMatmulPlanDestroy)(&*plan);
                    return Err(e);
                }
            }
            *slot = Some((plan, ws));
        }
        p.config = config;
        Ok(())
    }

    /// Enqueues the product of `p` into `hi` (and its rest into `lo` for 16-bit floats) on `stream`.
    ///
    /// # Safety
    /// The caller's A and B; `work` of `p`'s workspace bytes; `hi` and `lo` of the product's extent.
    unsafe fn product(
        &self,
        p: &Planned,
        d_A: *const c_void,
        d_B: *const c_void,
        hi: *mut c_void,
        lo: *mut c_void,
        work: *mut c_void,
        stream: hipStream_t,
    ) -> Result<(), Status> {
        let matmul = ltf!(cusparseLtMatmul);
        let (plan, _) = p.current()?;
        let (one, zero, minus) = (1f32, 0f32, -1f32);
        let mut streams = [stream.cast::<cu::CUstream_st>()];
        let h = self.handle.cast();
        // SAFETY: the caller's.
        unsafe {
            check(matmul(
                h,
                plan,
                (&raw const one).cast(),
                d_A,
                d_B,
                (&raw const zero).cast(),
                hi,
                hi,
                work,
                streams.as_mut_ptr(),
                1,
            ))?;
            if self.acc != HIP_R_32I {
                // The rest of the product: its f32 accumulation less the 16-bit value just stored.
                check(matmul(
                    h,
                    plan,
                    (&raw const one).cast(),
                    d_A,
                    d_B,
                    (&raw const minus).cast(),
                    hi,
                    lo,
                    work,
                    streams.as_mut_ptr(),
                    1,
                ))?;
            }
        }
        Ok(())
    }

    /// rocSPARSELt's search (`rocsparselt_matmul_impl` with `search`, projects/hipsparselt/library/src/hcc_detail/
    /// rocsparselt/src/spmm/rocsparselt_spmm.cpp:243-279 of ROCm 7.2.4) on the product: each configuration timed over
    /// the selection's search iterations, the fastest kept and written to the user's selection.
    ///
    /// # Safety
    /// As `run`'s.
    unsafe fn search(
        &self,
        p: &mut Planned,
        e: &Epilogue,
        d_A: *const c_void,
        d_B: *const c_void,
        stream: hipStream_t,
    ) -> Result<(), Status> {
        let drv = zlocm_cuda::driver().map_err(|_| HIPSPARSE_STATUS_NOT_INITIALIZED)?;
        let iterations =
            self.user_attr(cu::cusparseLtMatmulAlgAttribute_t::CUSPARSELT_MATMUL_SEARCH_ITERATIONS).unwrap_or(1).max(1);
        let cs: zlocm_cuda::CUstream = stream.cast();
        let (mut start, mut end) = (std::ptr::null_mut(), std::ptr::null_mut());
        // SAFETY: events made here, destroyed below.
        unsafe {
            if (drv.cuEventCreate)(&mut start, 0) != 0 || (drv.cuEventCreate)(&mut end, 0) != 0 {
                return Err(HIPSPARSE_STATUS_EXECUTION_FAILED);
            }
        }
        let mut best: Option<(f32, c_int)> = None;
        let max_id = self.user_selection().map_or(1, |s| s.max_id);
        let r = (|| -> Result<(), Status> {
            // rocSPARSELt's configurations, each timed once on the product's configuration it runs on.
            let mut timed = std::collections::BTreeSet::new();
            for id in 0..max_id {
                let config = Selection::cu_config(id, self.configs);
                if !timed.insert(config) || self.plan_config(p, config).is_err() {
                    continue;
                }
                // SAFETY: buffers of this configuration's sizes on the stream.
                let ms = unsafe {
                    let (alloc, base, hi, lo) = self.buffers(p, e, 0, 0, cs)?;
                    let work = if p.current()?.1 > 0 { base as *mut c_void } else { std::ptr::null_mut() };
                    (drv.cuEventRecord)(start, cs);
                    let mut ok = true;
                    for _ in 0..iterations {
                        ok &= self.product(p, d_A, d_B, hi, lo, work, stream).is_ok();
                    }
                    (drv.cuEventRecord)(end, cs);
                    (drv.cuMemFreeAsync)(alloc, cs);
                    let mut ms = 0f32;
                    let timed =
                        (drv.cuEventSynchronize)(end) == 0 && (drv.cuEventElapsedTime)(&mut ms, start, end) == 0;
                    (ok && timed).then_some(ms)
                };
                if let Some(ms) = ms
                    && best.is_none_or(|(b, _)| ms < b)
                {
                    best = Some((ms, id));
                }
            }
            let (_, id) = best.ok_or(HIPSPARSE_STATUS_EXECUTION_FAILED)?;
            self.plan_config(p, Selection::cu_config(id, self.configs))?;
            // The user's selection takes the fastest, as rocSPARSELt's `config_id`.
            // SAFETY: the user's selection.
            unsafe { set_config(self.handle, self.user_sel as *mut _, id) };
            p.followed = Some(id);
            Ok(())
        })();
        // SAFETY: the events above.
        unsafe {
            (drv.cuEventDestroy_v2)(start);
            (drv.cuEventDestroy_v2)(end);
        }
        r
    }

    /// The bytes of the product's buffers on configuration `ws` bytes of workspace: (workspace, one product buffer,
    /// whether there are two).
    fn sizes(&self, e: &Epilogue, ws: usize) -> (u64, u64, bool) {
        let two = self.acc != HIP_R_32I;
        let bytes = KLayout::of(&e.d).extent(e.d.batches) * if two { 2 } else { 4 };
        ((ws as u64).next_multiple_of(256), bytes.next_multiple_of(256), two)
    }

    /// The workspace the plan reports for its product: its configuration's, then the product buffers.
    fn workspace(&self, e: &Epilogue) -> u64 {
        let p = self.planned.lock().unwrap_or_else(|e| e.into_inner());
        let (ws, bytes, two) = self.sizes(e, p.current().map_or(0, |c| c.1));
        ws + bytes * if two { 2 } else { 1 }
    }

    /// The workspace and product buffers of `p`: in the caller's `work` of `work_bytes` when they fit (the plan's
    /// configuration's, which `workspace` reported), else in an allocation on `cs`: (allocation or 0, base, hi, lo).
    ///
    /// # Safety
    /// An allocation is freed by the caller on `cs`.
    unsafe fn buffers(
        &self,
        p: &Planned,
        e: &Epilogue,
        work: u64,
        work_bytes: u64,
        cs: zlocm_cuda::CUstream,
    ) -> Result<(u64, u64, *mut c_void, *mut c_void), Status> {
        let drv = zlocm_cuda::driver().map_err(|_| HIPSPARSE_STATUS_NOT_INITIALIZED)?;
        let (ws, bytes, two) = self.sizes(e, p.current()?.1);
        let total = ws + bytes * if two { 2 } else { 1 };
        let (alloc, base) = if work != 0 && total <= work_bytes {
            (0, work)
        } else {
            let mut base = 0;
            // SAFETY: an allocation on the stream.
            if unsafe { (drv.cuMemAllocAsync)(&mut base, total.max(1) as usize, cs) } != 0 {
                return Err(HIPSPARSE_STATUS_ALLOC_FAILED);
            }
            (base, base)
        };
        let hi = base + ws;
        let lo = hi + bytes;
        Ok((alloc, base, hi as *mut c_void, if two { lo as *mut c_void } else { std::ptr::null_mut() }))
    }

    /// The product into the plan's own buffers, then D from it, on `stream`: after a search (`search`) on the
    /// fastest configuration, else on the configuration the user's selection has (rocSPARSELt's plans read their
    /// selection's `config_id` at each matmul).
    ///
    /// # Safety
    /// The matmul's arguments, as hipSPARSELt takes them.
    unsafe fn run(
        &self,
        e: &Epilogue,
        alpha: *const c_void,
        d_A: *const c_void,
        d_B: *const c_void,
        beta: *const c_void,
        d_C: *const c_void,
        d_D: *mut c_void,
        work: u64,
        work_bytes: u64,
        stream: hipStream_t,
        search: bool,
    ) -> Result<(), Status> {
        let drv = zlocm_cuda::driver().map_err(|_| HIPSPARSE_STATUS_NOT_INITIALIZED)?;
        let mut p = self.planned.lock().unwrap_or_else(|e| e.into_inner());
        if search {
            // SAFETY: the caller's.
            unsafe { self.search(&mut p, e, d_A, d_B, stream) }?;
        } else if let Some(id) = self.user_selection().map(|s| s.id)
            && p.followed != Some(id)
        {
            self.plan_config(&mut p, Selection::cu_config(id, self.configs))?;
            p.followed = Some(id);
        }
        let dl = KLayout::of(&e.d);
        let two = self.acc != HIP_R_32I;
        let cs: zlocm_cuda::CUstream = stream.cast();
        // SAFETY: freed on the stream below.
        let (alloc, base, hi, lo) = unsafe { self.buffers(&p, e, work, work_bytes, cs) }?;
        let r = (|| -> Result<(), Status> {
            let work = if p.current()?.1 > 0 { base as *mut c_void } else { std::ptr::null_mut() };
            // SAFETY: the plan's own descriptors; A and B the caller's, the product buffers just allocated.
            unsafe { self.product(&p, d_A, d_B, hi, lo, work, stream) }?;
            let name = match e.d.kind {
                HIP_R_8I => "finish_i8",
                HIP_R_16F => "finish_f16",
                _ => "finish_bf16",
            };
            let lo = if two { lo.cast_const() } else { std::ptr::null() };
            // SAFETY: the caller's; the product just made.
            unsafe { finish(e, name, alpha, beta, d_C, d_D, hi.cast_const(), lo, dl, stream) }
        })();
        if alloc != 0 {
            // SAFETY: the allocation above, on its stream.
            unsafe { (drv.cuMemFreeAsync)(alloc, cs) };
        }
        r
    }
}

impl Drop for Own {
    fn drop(&mut self) {
        let Ok(api) = lt() else { return };
        let p = self.planned.get_mut().unwrap_or_else(|e| e.into_inner());
        // SAFETY: cuSPARSELt's objects of this plan that were initialized, destroyed once, the plan first.
        unsafe {
            if let Ok(f) = api.cusparseLtMatmulPlanDestroy.as_ref() {
                for (plan, _) in p.plans.iter().flatten() {
                    f(&**plan);
                }
            }
            if let Ok(f) = api.cusparseLtMatmulAlgSelectionDestroy.as_ref()
                && self.sel_ready
            {
                f(&*self.sel);
            }
            if let Ok(f) = api.cusparseLtMatDescriptorDestroy.as_ref() {
                for m in [&self.a, &self.b, &self.c] {
                    f(&**m);
                }
            }
        }
    }
}

/// A scalar argument: its device pointer (a vector of D's rows when `vector`), else its value on the host.
///
/// # Safety
/// `p` points at a float (or, when `vector`, device memory).
unsafe fn scalar(p: *const c_void, vector: bool) -> (*const f32, f32) {
    let Ok(drv) = zlocm_cuda::driver() else { return (std::ptr::null(), 0.0) };
    let mut kind = 0u32;
    // SAFETY: reads one attribute of an address.
    let r =
        unsafe { (drv.cuPointerGetAttribute)((&raw mut kind).cast(), zlocm_cuda::pointer_attr::MEMORY_TYPE, p as u64) };
    if vector || (r == 0 && kind == zlocm_cuda::memory_type::DEVICE) {
        (p.cast(), 0.0)
    } else {
        // SAFETY: the caller's host float.
        (std::ptr::null(), unsafe { p.cast::<f32>().read_unaligned() })
    }
}

/// Launches `name` over `total` elements on `stream`.
///
/// # Safety
/// `args` are the kernel's.
fn launch(name: &str, total: u64, stream: hipStream_t, args: &[*const c_void]) -> Result<(), Status> {
    if total == 0 {
        return Ok(());
    }
    // SAFETY: the caller's arguments.
    unsafe { KERNELS.launch(name, Shape::linear(total, 256), stream.cast(), args) }.map_err(|r| {
        zlocm_entry::warn_once(&format!("hipSPARSELt: kernel {name}: CUDA error {r}"));
        HIPSPARSE_STATUS_EXECUTION_FAILED
    })
}

/// Makes `streams[0]` wait for the work enqueued so far on the matmul's other streams, so that an epilogue on it
/// follows all of cuSPARSELt's.
///
/// # Safety
/// `streams` holds `n` streams, or is null.
unsafe fn join_streams(streams: *mut hipStream_t, n: i32) -> Result<(), Status> {
    if n < 2 || streams.is_null() {
        return Ok(());
    }
    let drv = zlocm_cuda::driver().map_err(|_| HIPSPARSE_STATUS_NOT_INITIALIZED)?;
    // SAFETY: the caller's streams.
    let all = unsafe { std::slice::from_raw_parts(streams, n as usize) };
    for &s in &all[1..] {
        let mut ev = std::ptr::null_mut();
        // SAFETY: an event made, recorded, waited for and destroyed here (CU_EVENT_DISABLE_TIMING).
        unsafe {
            if (drv.cuEventCreate)(&mut ev, 2) != 0 {
                return Err(HIPSPARSE_STATUS_EXECUTION_FAILED);
            }
            let ok = (drv.cuEventRecord)(ev, s.cast()) == 0 && (drv.cuStreamWaitEvent)(all[0].cast(), ev, 0) == 0;
            (drv.cuEventDestroy_v2)(ev);
            if !ok {
                return Err(HIPSPARSE_STATUS_EXECUTION_FAILED);
            }
        }
    }
    Ok(())
}

/// Applies the plan's activation that cuSPARSELt lacks to D of the computation's type (f32), on
/// the matmul's first stream once its others are done.
unsafe fn epilogue(e: &Epilogue, d: *mut c_void, streams: *mut hipStream_t, n: i32) -> Result<(), Status> {
    let (kind, a, b) = activation(e);
    if !matches!(kind, 9 | 10 | 12 | 13) {
        return Ok(());
    }
    let name = match e.d.kind {
        HIP_R_32F => "inplace_f32",
        _ => return Err(HIPSPARSE_STATUS_NOT_SUPPORTED),
    };
    // SAFETY: the caller's stream array of `n`.
    let stream = if n > 0 && !streams.is_null() { unsafe { *streams } } else { std::ptr::null_mut() };
    // SAFETY: as above.
    unsafe { join_streams(streams, n) }?;
    let l = KLayout::of(&e.d);
    let total = e.d.batches.max(1) as u64 * (e.d.rows * e.d.cols) as u64;
    launch(name, total, stream, &args![total, l, d, kind, a, b])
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

/// Sets rocSPARSELt's configuration `id` on the selection `sel` (and cuSPARSELt's it runs on).
///
/// # Safety
/// `sel` is a selection of `handle`.
unsafe fn set_config(handle: Handle, sel: *mut hipsparseLtMatmulAlgSelection_t, id: c_int) {
    // SAFETY: the caller's.
    unsafe {
        hipsparseLtMatmulAlgSetAttribute(handle, sel, HIPSPARSELT_MATMUL_ALG_CONFIG_ID, (&raw const id).cast(), 4)
    };
}

/// Makes the matmul's other streams wait for the work enqueued so far on `streams[0]`.
///
/// # Safety
/// `streams` holds `n` streams, or is null.
unsafe fn fork_streams(streams: *mut hipStream_t, n: i32) -> Result<(), Status> {
    if n < 2 || streams.is_null() {
        return Ok(());
    }
    let drv = zlocm_cuda::driver().map_err(|_| HIPSPARSE_STATUS_NOT_INITIALIZED)?;
    // SAFETY: the caller's streams.
    let all = unsafe { std::slice::from_raw_parts(streams, n as usize) };
    let mut ev = std::ptr::null_mut();
    // SAFETY: an event made, recorded, waited for and destroyed here (CU_EVENT_DISABLE_TIMING).
    unsafe {
        if (drv.cuEventCreate)(&mut ev, 2) != 0 {
            return Err(HIPSPARSE_STATUS_EXECUTION_FAILED);
        }
        let mut ok = (drv.cuEventRecord)(ev, all[0].cast()) == 0;
        for &s in &all[1..] {
            ok &= (drv.cuStreamWaitEvent)(s.cast(), ev, 0) == 0;
        }
        (drv.cuEventDestroy_v2)(ev);
        if !ok {
            return Err(HIPSPARSE_STATUS_EXECUTION_FAILED);
        }
    }
    Ok(())
}

/// cuSPARSELt's compressed operand of the plan from rocSPARSELt's `comp`, in the workspace's conversion region on
/// `stream`: `comp` made dense (`decompress_*`), then compressed by cuSPARSELt.
///
/// # Safety
/// The caller's plan, compressed operand and workspace of the plan's size.
unsafe fn convert(
    handle: Handle,
    plan: *const hipsparseLtMatmulPlan_t,
    e: &Epilogue,
    comp: *const c_void,
    workspace: *mut c_void,
    stream: hipStream_t,
) -> Result<*const c_void, Status> {
    let (l, sparse_a, op) = structured_operand(e);
    let (c, values, _) = compressed_layout(&l, sparse_a, op);
    let base = workspace as u64;
    let (dense, lt_comp, lt_buf) = (base, base + e.conversion[0], base + e.conversion[0] + e.conversion[1]);
    // SAFETY: the caller's; the regions are the plan's.
    unsafe {
        compression(l.kind, &c, values, dense as *mut c_void, comp.cast_mut(), true, stream)?;
        let f = ltf!(cusparseLtSpMMACompress);
        check(f(
            handle.cast(),
            plan.cast(),
            dense as *const c_void,
            lt_comp as *mut c_void,
            lt_buf as *mut c_void,
            stream.cast(),
        ))?;
    }
    Ok(lt_comp as *const c_void)
}

/// `kernels/sparselt.cu`'s `Gemm`.
#[repr(C)]
struct Gemm {
    m: i64,
    n: i64,
    k: i64,
    a: KLayout,
    b: KLayout,
    acc: KLayout,
    ta: c_int,
    tb: c_int,
    pa: *const c_void,
    pb: *const c_void,
    out: *mut c_void,
}

/// A matmul cuSPARSELt refuses, on zlocm's kernels as rocSPARSELt computes it: the structured operand made dense in
/// the workspace (`decompress_*`), the product of A and B accumulated in 32 bits (int32 for 8-bit integers, f32 for
/// floats) after it (`gemm_*`), then `alpha acc + beta C + bias`, the activation and D's type (`finish_*`). A search
/// runs it once and keeps the selection's configuration (all of them run the same kernels).
///
/// # Safety
/// The matmul's arguments; `workspace` of the plan's size.
unsafe fn dense_matmul(
    e: &Epilogue,
    alpha: *const c_void,
    d_A: *const c_void,
    d_B: *const c_void,
    beta: *const c_void,
    d_C: *const c_void,
    d_D: *mut c_void,
    workspace: *mut c_void,
    stream: hipStream_t,
) -> Result<(), Status> {
    let (l, sparse_a, op) = structured_operand(e);
    let (c, values, _) = compressed_layout(&l, sparse_a, op);
    let dense = workspace;
    // SAFETY: the plan's workspace regions.
    let product = unsafe { workspace.cast::<u8>().add(e.conversion[0] as usize).cast::<c_void>() };
    let comp = if sparse_a { d_A } else { d_B };
    // SAFETY: the caller's compressed operand; the dense one into the workspace.
    unsafe { compression(l.kind, &c, values, dense, comp.cast_mut(), true, stream) }?;
    let (pa, pb) = if sparse_a { (dense.cast_const(), d_B) } else { (d_A, dense.cast_const()) };
    let t = |op| c_int::from(op == HIPSPARSE_OPERATION_TRANSPOSE);
    let (m, n) = (e.d.rows, e.d.cols);
    let k = if e.op_a == HIPSPARSE_OPERATION_TRANSPOSE { e.a.rows } else { e.a.cols };
    let acc = KLayout { rows: m, cols: n, ld: m, stride: m * n, col_major: 1 };
    let (a, b) = (KLayout::of(&e.a), KLayout::of(&e.b));
    let g = Gemm { m, n, k, a, b, acc, ta: t(e.op_a), tb: t(e.op_b), pa, pb, out: product };
    let name = match e.a.kind {
        HIP_R_8I => "gemm_i8",
        HIP_R_16F => "gemm_f16",
        HIP_R_16BF => "gemm_bf16",
        HIP_R_8F_E4M3 => "gemm_e4m3",
        _ => "gemm_e5m2",
    };
    let (gx, gy) = ((m as u64).div_ceil(16) as u32, (n as u64).div_ceil(16) as u32);
    let shape = Shape { grid: (gx, gy, e.d.batches.max(1) as u32), block: (16, 16, 1), shared: 0 };
    // SAFETY: the kernel's arguments.
    unsafe { KERNELS.launch(name, shape, stream.cast(), &args![g]) }.map_err(|r| {
        zlocm_entry::warn_once(&format!("hipSPARSELt: kernel {name}: CUDA error {r}"));
        HIPSPARSE_STATUS_EXECUTION_FAILED
    })?;
    let name = match (e.a.kind == HIP_R_8I, e.d.kind) {
        (true, HIP_R_8I) => "finish_i8",
        (true, HIP_R_16F) => "finish_i32_f16",
        (true, _) => "finish_i32_bf16",
        (false, HIP_R_16F) => "finish_f32_f16",
        (false, HIP_R_16BF) => "finish_f32_bf16",
        (false, _) => "finish_f32_f32",
    };
    // SAFETY: the caller's.
    unsafe { finish(e, name, alpha, beta, d_C, d_D, product, std::ptr::null(), acc, stream) }
}

/// D from the product `hi` (and its rest `lo`) laid out as `acc`: `finish_*` named `name`, with the plan's scaling,
/// C, bias and activation.
///
/// # Safety
/// The matmul's arguments; the product of D's extent.
unsafe fn finish(
    e: &Epilogue,
    name: &str,
    alpha: *const c_void,
    beta: *const c_void,
    d_C: *const c_void,
    d_D: *mut c_void,
    hi: *const c_void,
    lo: *const c_void,
    acc: KLayout,
    stream: hipStream_t,
) -> Result<(), Status> {
    // SAFETY: the caller's scalars, host or device memory as their attributes say.
    let (alpha_dev, alpha_host) = unsafe { scalar(alpha, e.alpha_vector != 0) };
    // SAFETY: as above.
    let (beta_dev, beta_host) = unsafe { scalar(beta, e.beta_vector != 0) };
    let (kind, a, b) = activation(e);
    let f = Finish {
        total: i64::from(e.d.batches.max(1)) as u64 * (e.d.rows * e.d.cols) as u64,
        d: KLayout::of(&e.d),
        c: KLayout::of(&e.c),
        acc,
        hi,
        lo,
        cmat: d_C,
        dmat: d_D,
        alpha_dev,
        alpha_host,
        alpha_vector: e.alpha_vector,
        beta_dev,
        beta_host,
        beta_vector: e.beta_vector,
        bias: e.bias_pointer as *const c_void,
        bias_type: match e.bias_type {
            HIP_R_16F => 1,
            HIP_R_16BF => 2,
            _ => 0,
        },
        bias_stride: e.bias_stride,
        kind,
        a,
        b,
    };
    launch(name, f.total, stream, &args![f])
}

/// `f` (cuSPARSELt's matmul or its search, which also computes D) on the structured operand in cuSPARSELt's form
/// (`convert`), then the activation zlocm applies.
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
    search: bool,
) -> Status {
    // SAFETY: the caller's plan, matrices and streams.
    unsafe {
        let e = or_return!(read::<Epilogue, _>(plan));
        if workspace.is_null() || d_A.is_null() || d_B.is_null() {
            return HIPSPARSE_STATUS_INVALID_VALUE;
        }
        let stream = if numStreams > 0 && !streams.is_null() { *streams } else { std::ptr::null_mut() };
        let sparse_a = e.a.sparsity >= 0;
        if e.dense != 0 {
            return match dense_matmul(&e, alpha, d_A, d_B, beta, d_C, d_D, workspace, stream) {
                Ok(()) => HIPSPARSE_STATUS_SUCCESS,
                Err(s) => s,
            };
        }
        let comp = or_return!(convert(handle, plan, &e, if sparse_a { d_A } else { d_B }, workspace, stream));
        let (d_A, d_B) = if sparse_a { (comp, d_B) } else { (d_A, comp) };
        let conversion: u64 = e.conversion.iter().sum();
        let work = workspace.cast::<u8>().add(conversion as usize).cast::<c_void>();
        if e.own != 0 {
            let own = &*(e.own as *const Own);
            let r = own.run(&e, alpha, d_A, d_B, beta, d_C, d_D, work as u64, e.product_ws, stream, search);
            return match r {
                Ok(()) => HIPSPARSE_STATUS_SUCCESS,
                Err(s) => s,
            };
        }
        or_return!(fork_streams(streams, numStreams));
        let workspace = if e.product_ws > 0 { work } else { std::ptr::null_mut() };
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
        if search {
            // cuSPARSELt's search set its fastest configuration on the selection: rocSPARSELt's `config_id` is the
            // first of the selection's that runs on it, else that configuration's place among them.
            let sel = e.sel as *mut hipsparseLtMatmulAlgSelection_t;
            if let Ok(r) = read::<Selection, _>(sel) {
                let get = lt!(cusparseLtMatmulAlgGetAttribute);
                let attr = cu::cusparseLtMatmulAlgAttribute_t::CUSPARSELT_MATMUL_ALG_CONFIG_ID;
                let mut cu_id: c_int = 0;
                if get(handle.cast(), sel.cast(), attr, (&raw mut cu_id).cast(), 4) == 0 {
                    let id = (0..r.max_id)
                        .find(|&i| Selection::cu_config(i, r.cu_max) == cu_id)
                        .unwrap_or(cu_id.rem_euclid(r.max_id));
                    record::<Selection, _>(sel).write_unaligned(Selection { id, ..r });
                }
            }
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
    unsafe { matmul(f, handle, plan, alpha, d_A, d_B, beta, d_C, d_D, workspace, streams, numStreams, false) }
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
    unsafe { matmul(f, handle, plan, alpha, d_A, d_B, beta, d_C, d_D, workspace, streams, numStreams, true) }
}

/// `kernels/sparselt.cu`'s `Prune`.
#[repr(C)]
struct PruneArgs {
    m: i64,
    n: i64,
    s0: i64,
    s1: i64,
    bs: i64,
    sizes: i64,
    batches: i64,
    input: *const c_void,
    out: *mut c_void,
}

/// rocSPARSELt's pruning (`prune`: the algorithm, else its check into `out`) of the structured matrix `l`, operand A
/// (`sparse_a`) or B under `op`, on zlocm's kernels: rocsparselt_prune.cpp's `get_prune_matrix_size` gives the
/// m x n operand pruned in groups of 4 along n, `rocsparselt_smfmac_prune_impl` and `_check_impl` the batches (a
/// stride of 0 is one batch, of the matrix's extent; the check's of `cols * ld` in either order).
///
/// # Safety
/// The caller's matrices, of `l`'s layout.
unsafe fn prune(
    l: &Layout,
    sparse_a: bool,
    op: hipsparseOperation_t::Type,
    input: *const c_void,
    out: *mut c_void,
    prune: Option<hipsparseLtPruneAlg_t::Type>,
    stream: hipStream_t,
) -> Result<(), Status> {
    use hipsparseLtPruneAlg_t::*;
    let t = op == HIPSPARSE_OPERATION_TRANSPOSE;
    let (rows, cols, ld) = (l.rows, l.cols, l.ld);
    let (m, n, mut s0, mut s1) = match (sparse_a, t) {
        (true, false) => (rows, cols, 1, ld),
        (true, true) => (cols, rows, ld, 1),
        (false, false) => (cols, rows, ld, 1),
        (false, true) => (rows, cols, 1, ld),
    };
    if l.order == hipsparseOrder_t::HIPSPARSE_ORDER_ROW {
        std::mem::swap(&mut s0, &mut s1);
    }
    let (mut batches, mut bs) = (i64::from(l.batches), l.batch_stride);
    if bs == 0 {
        let col = l.order == hipsparseOrder_t::HIPSPARSE_ORDER_COL;
        (batches, bs) = (1, if prune.is_none() || col { cols * ld } else { rows * ld });
    }
    let suffix = match l.kind {
        HIP_R_8I => "i8",
        HIP_R_16F => "f16",
        HIP_R_16BF => "bf16",
        HIP_R_8F_E4M3 => "e4m3",
        HIP_R_8F_E5M2 => "e5m2",
        _ => return Err(HIPSPARSE_STATUS_NOT_SUPPORTED),
    };
    let args = PruneArgs { m, n, s0, s1, bs, sizes: batches * bs, batches, input, out };
    let (groups, tiles) = (batches * m * ((n + 3) / 4), batches * ((m + 3) / 4) * ((n + 3) / 4));
    match prune {
        Some(HIPSPARSELT_PRUNE_SPMMA_STRIP) => {
            launch(&format!("prune_strip_{suffix}"), groups as u64, stream, &args![args])
        }
        Some(_) => launch(&format!("prune_tile_{suffix}"), tiles as u64, stream, &args![args]),
        None => {
            launch("clear_valid", 1, stream, &args![out])?;
            launch(&format!("prune_check_{suffix}"), groups as u64, stream, &args![args])
        }
    }
}

/// rocSPARSELt's checks of a pruning call (rocsparselt_prune.cpp): a null handle, descriptor or matrix is
/// `invalid_handle` or `invalid_pointer`, an algorithm other than strip and tile `not_implemented`.
fn prune_args(
    handle: Handle,
    descr: *const c_void,
    d_in: *const c_void,
    d_out: *const c_void,
    alg: Option<hipsparseLtPruneAlg_t::Type>,
) -> Result<(), Status> {
    use hipsparseLtPruneAlg_t::*;
    if handle.is_null() || descr.is_null() || d_in.is_null() || d_out.is_null() {
        return Err(HIPSPARSE_STATUS_INVALID_VALUE);
    }
    match alg {
        Some(a) if a != HIPSPARSELT_PRUNE_SPMMA_STRIP && a != HIPSPARSELT_PRUNE_SPMMA_TILE => {
            Err(HIPSPARSE_STATUS_NOT_SUPPORTED)
        }
        _ => Ok(()),
    }
}

/// The structured matrix of a `Prune2` or `PruneCheck2` call, after rocSPARSELt's checks: an operation other than
/// none and transpose is `invalid_value`, a dense matrix `not_implemented`.
///
/// # Safety
/// The caller's descriptor.
unsafe fn prune2_matrix(
    handle: Handle,
    descr: *const hipsparseLtMatDescriptor_t,
    op: hipsparseOperation_t::Type,
    d_in: *const c_void,
    d_out: *const c_void,
    alg: Option<hipsparseLtPruneAlg_t::Type>,
) -> Result<Layout, Status> {
    if handle.is_null() || descr.is_null() {
        return Err(HIPSPARSE_STATUS_INVALID_VALUE);
    }
    // SAFETY: the caller's.
    let l = unsafe { read::<Layout, _>(descr) }?;
    if !matches!(op, HIPSPARSE_OPERATION_NON_TRANSPOSE | HIPSPARSE_OPERATION_TRANSPOSE) {
        return Err(HIPSPARSE_STATUS_INVALID_VALUE);
    }
    prune_args(handle, descr.cast(), d_in, d_out, alg)?;
    if l.sparsity < 0 {
        return Err(HIPSPARSE_STATUS_NOT_SUPPORTED);
    }
    Ok(l)
}

/// rocSPARSELt's `rocsparselt_smfmac_prune` (rocsparselt_prune.cpp), on zlocm's kernels.
pub unsafe fn hipsparseLtSpMMAPrune(
    handle: Handle,
    matmulDescr: *const hipsparseLtMatmulDescriptor_t,
    d_in: *const c_void,
    d_out: *mut c_void,
    pruneAlg: hipsparseLtPruneAlg_t::Type,
    stream: hipStream_t,
) -> Status {
    // SAFETY: the caller's descriptor and matrices.
    let r = (|| unsafe {
        prune_args(handle, matmulDescr.cast(), d_in, d_out, Some(pruneAlg))?;
        let e = read::<Epilogue, _>(matmulDescr)?;
        let (l, sparse_a, op) = structured_operand(&e);
        prune(&l, sparse_a, op, d_in, d_out, Some(pruneAlg), stream)
    })();
    r.err().unwrap_or(HIPSPARSE_STATUS_SUCCESS)
}

/// rocSPARSELt's `rocsparselt_smfmac_prune_check` (rocsparselt_prune.cpp), on zlocm's kernels.
pub unsafe fn hipsparseLtSpMMAPruneCheck(
    handle: Handle,
    matmulDescr: *const hipsparseLtMatmulDescriptor_t,
    d_in: *const c_void,
    d_valid: *mut c_int,
    stream: hipStream_t,
) -> Status {
    // SAFETY: the caller's descriptor and matrix.
    let r = (|| unsafe {
        prune_args(handle, matmulDescr.cast(), d_in, d_valid.cast(), None)?;
        let e = read::<Epilogue, _>(matmulDescr)?;
        let (l, sparse_a, op) = structured_operand(&e);
        prune(&l, sparse_a, op, d_in, d_valid.cast(), None, stream)
    })();
    r.err().unwrap_or(HIPSPARSE_STATUS_SUCCESS)
}

/// rocSPARSELt's `rocsparselt_smfmac_prune2` (rocsparselt_prune.cpp), on zlocm's kernels.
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
    // SAFETY: the caller's descriptor and matrices.
    let r = (|| unsafe {
        let l = prune2_matrix(handle, sparseMatDescr, op, d_in, d_out, Some(pruneAlg))?;
        prune(&l, isSparseA != 0, op, d_in, d_out, Some(pruneAlg), stream)
    })();
    r.err().unwrap_or(HIPSPARSE_STATUS_SUCCESS)
}

/// rocSPARSELt's `rocsparselt_smfmac_prune_check2` (rocsparselt_prune.cpp), on zlocm's kernels.
pub unsafe fn hipsparseLtSpMMAPruneCheck2(
    handle: Handle,
    sparseMatDescr: *const hipsparseLtMatDescriptor_t,
    isSparseA: c_int,
    op: hipsparseOperation_t::Type,
    d_in: *const c_void,
    d_valid: *mut c_int,
    stream: hipStream_t,
) -> Status {
    // SAFETY: the caller's descriptor and matrix.
    let r = (|| unsafe {
        let l = prune2_matrix(handle, sparseMatDescr, op, d_in, d_valid.cast(), None)?;
        prune(&l, isSparseA != 0, op, d_in, d_valid.cast(), None, stream)
    })();
    r.err().unwrap_or(HIPSPARSE_STATUS_SUCCESS)
}

/// rocSPARSELt's size of the plan's compressed structured matrix (`rocsparselt_smfmac_compressed_size`,
/// rocsparselt_compress.cpp): its values and metadata, no compression buffer.
pub unsafe fn hipsparseLtSpMMACompressedSize(
    handle: Handle,
    plan: *const hipsparseLtMatmulPlan_t,
    compressedSize: *mut usize,
    compressBufferSize: *mut usize,
) -> Status {
    if handle.is_null() || compressedSize.is_null() || compressBufferSize.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    // SAFETY: the caller's plan and sizes.
    unsafe {
        let e = or_return!(read::<Epilogue, _>(plan));
        let (l, sparse_a, op) = structured_operand(&e);
        compressedSize.write(compressed_layout(&l, sparse_a, op).2 as usize);
        compressBufferSize.write(0);
    }
    HIPSPARSE_STATUS_SUCCESS
}

/// rocSPARSELt's compression of the plan's structured matrix (`rocsparselt_smfmac_compress`).
pub unsafe fn hipsparseLtSpMMACompress(
    handle: Handle,
    plan: *const hipsparseLtMatmulPlan_t,
    d_dense: *const c_void,
    d_compressed: *mut c_void,
    _d_compressBuffer: *mut c_void,
    stream: hipStream_t,
) -> Status {
    if handle.is_null() || d_dense.is_null() || d_compressed.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    // SAFETY: the caller's plan and matrices.
    unsafe {
        let e = or_return!(read::<Epilogue, _>(plan));
        let (l, sparse_a, op) = structured_operand(&e);
        let (c, values, _) = compressed_layout(&l, sparse_a, op);
        match compression(l.kind, &c, values, d_dense.cast_mut(), d_compressed, false, stream) {
            Ok(()) => HIPSPARSE_STATUS_SUCCESS,
            Err(s) => s,
        }
    }
}

/// rocSPARSELt's size of a compressed structured matrix (`rocsparselt_smfmac_compressed_size2`): the same for
/// either operand and operation.
pub unsafe fn hipsparseLtSpMMACompressedSize2(
    handle: Handle,
    sparseMatDescr: *const hipsparseLtMatDescriptor_t,
    compressedSize: *mut usize,
    compressBufferSize: *mut usize,
) -> Status {
    if handle.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    // SAFETY: the caller's descriptor and sizes.
    unsafe {
        let l = or_return!(read::<Layout, _>(sparseMatDescr));
        if compressedSize.is_null() || compressBufferSize.is_null() {
            return HIPSPARSE_STATUS_INVALID_VALUE;
        }
        if l.sparsity < 0 {
            return HIPSPARSE_STATUS_NOT_SUPPORTED;
        }
        compressedSize.write(compressed_layout(&l, true, HIPSPARSE_OPERATION_NON_TRANSPOSE).2 as usize);
        compressBufferSize.write(0);
    }
    HIPSPARSE_STATUS_SUCCESS
}

/// rocSPARSELt's compression of a structured matrix as operand A (`isSparseA`) or B under `op`
/// (`rocsparselt_smfmac_compress2`).
pub unsafe fn hipsparseLtSpMMACompress2(
    handle: Handle,
    sparseMatDescr: *const hipsparseLtMatDescriptor_t,
    isSparseA: c_int,
    op: hipsparseOperation_t::Type,
    d_dense: *const c_void,
    d_compressed: *mut c_void,
    _d_compressBuffer: *mut c_void,
    stream: hipStream_t,
) -> Status {
    if handle.is_null() {
        return HIPSPARSE_STATUS_INVALID_VALUE;
    }
    // SAFETY: the caller's descriptor and matrices.
    unsafe {
        let l = or_return!(read::<Layout, _>(sparseMatDescr));
        if !matches!(op, HIPSPARSE_OPERATION_NON_TRANSPOSE | HIPSPARSE_OPERATION_TRANSPOSE)
            || d_dense.is_null()
            || d_compressed.is_null()
        {
            return HIPSPARSE_STATUS_INVALID_VALUE;
        }
        if l.sparsity < 0 {
            return HIPSPARSE_STATUS_NOT_SUPPORTED;
        }
        let (c, values, _) = compressed_layout(&l, isSparseA != 0, op);
        match compression(l.kind, &c, values, d_dense.cast_mut(), d_compressed, false, stream) {
            Ok(()) => HIPSPARSE_STATUS_SUCCESS,
            Err(s) => s,
        }
    }
}
