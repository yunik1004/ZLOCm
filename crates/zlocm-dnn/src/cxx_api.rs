//! The C++ functions of MIOpen 7.2.4 that MIOpenDriver calls, under their Itanium-mangled names: the
//! `miopen::TensorDescriptor` constructors and getters (`tensor.cpp`), `PoolingDescriptor`'s constructor and index type
//! (`pooling.cpp`), `ConvolutionDescriptor`'s getters, `Handle::Finish` and `GetImage3dMaxWidth` (`hip/handlehip.cpp`),
//! `CallGemm` / `CallGemmStridedBatched` on rocBLAS (`gemm_v2.cpp`), logging (`logger.cpp`), `env`, `sysinfo`,
//! `solver::Id` (`solver.cpp`), `DeriveBNTensorDescriptor` and `BuildReshaped4DTensorDescriptor`
//! (`batch_norm.cpp`), the C++-linkage tensor getters of `tensor_api.cpp`, MIOpen's `MIOPEN_*` environment variable
//! objects and SQLite's `sqlite3_api`. `this` is MIOpen's object (`cxx.rs`): the program's own, or the head of
//! zlocm's descriptor its C handle points at. Where MIOpen throws `miopen::Exception` and the program does not
//! catch it, the program ends: these print MIOpen's message and abort as an uncaught exception does.

use crate::cxx::{CxxConv, CxxPooling, CxxTensor, Opt, StdString, StdVec};
use crate::entry::{R, deref, status};
use crate::env;
use crate::handle::handle;
use crate::rocblas;
pub use crate::rocblas::GemmDescriptor;
use crate::solvers::REGISTRY;
use crate::tensor::{TensorDesc, tensor};
use std::ffi::{CStr, c_char, c_int, c_void};
use zlocm_dnn_sys::miopenStatus_t::*;
use zlocm_dnn_sys::miopenTensorLayout_t::*;
use zlocm_dnn_sys::*;

/// Ends the program as an uncaught `miopen::Exception` of `msg` does.
fn throw(msg: &str) -> ! {
    eprintln!("terminate called after throwing an instance of 'miopen::Exception'\n  what():  {msg}");
    std::process::abort()
}

/// Runs a C++ entry point: a panic ends the program, as an exception would.
fn cxx<T>(name: &str, f: impl FnOnce() -> T) -> T {
    if zlocm_entry::tracing() {
        eprintln!("zlocm: {name}");
    }
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(v) => v,
        Err(_) => throw(&format!("{name} failed")),
    }
}

fn ok<T>(r: R<T>, what: &str) -> T {
    r.unwrap_or_else(|s| throw(&format!("MIOpen Error: {what} (status {s})")))
}

// --- TensorDescriptor -------------------------------------------------------------------------------------------

/// Makes `t` at `this`, or throws MIOpen's error.
unsafe fn construct(this: *mut CxxTensor, t: R<TensorDesc>) {
    let t = ok(t, "Invalid tensor descriptor");
    // SAFETY: the caller's memory for a `TensorDescriptor`, not yet made.
    unsafe { CxxTensor::init_from(this, &t) };
}

/// `ConvertLengthsOrThrow`: each value positive.
fn positive(v: &[i32], what: &str) -> Vec<usize> {
    v.iter().map(|&x| if x > 0 { x as usize } else { throw(&format!("MIOpen Error: {what}")) }).collect()
}

fn default_layout(dims: usize) -> Option<u32> {
    match dims {
        4 => Some(miopenTensorNCHW),
        5 => Some(miopenTensorNCDHW),
        _ => None,
    }
}

/// # Safety
/// `this` is memory for a `TensorDescriptor`.
#[unsafe(export_name = "_ZN6miopen16TensorDescriptorC1Ev")]
pub unsafe extern "C" fn tensor_new(this: *mut CxxTensor) {
    // SAFETY: the caller's.
    cxx("miopen::TensorDescriptor::TensorDescriptor", || unsafe { CxxTensor::init(this) })
}

/// # Safety
/// `this` is memory for a `TensorDescriptor`.
#[unsafe(export_name = "_ZN6miopen16TensorDescriptorC1E16miopenDataType_t")]
pub unsafe extern "C" fn tensor_new_type(this: *mut CxxTensor, t: u32) {
    cxx("miopen::TensorDescriptor::TensorDescriptor", || {
        // SAFETY: the caller's.
        unsafe {
            CxxTensor::init(this);
            (*this).dtype = t;
        }
    })
}

/// # Safety
/// `this` is memory for a `TensorDescriptor`; `lens` a vector.
#[unsafe(export_name = "_ZN6miopen16TensorDescriptorC1E16miopenDataType_t20miopenTensorLayout_tRKSt6vectorIiSaIiEE")]
pub unsafe extern "C" fn tensor_new_layout_int(this: *mut CxxTensor, t: u32, layout: u32, lens: &StdVec<i32>) {
    cxx("miopen::TensorDescriptor::TensorDescriptor", || {
        let lens = positive(lens.as_slice(), "Lengths must be > 0");
        // SAFETY: the caller's.
        unsafe { construct(this, TensorDesc::make(t, Some(layout), lens, None)) }
    })
}

/// # Safety
/// `this` is memory for a `TensorDescriptor`; `lens` a vector.
#[unsafe(export_name = "_ZN6miopen16TensorDescriptorC1E16miopenDataType_t20miopenTensorLayout_tRKSt6vectorImSaImEE")]
pub unsafe extern "C" fn tensor_new_layout(this: *mut CxxTensor, t: u32, layout: u32, lens: &StdVec<usize>) {
    cxx("miopen::TensorDescriptor::TensorDescriptor", || {
        // SAFETY: the caller's.
        unsafe { construct(this, TensorDesc::make(t, Some(layout), lens.as_slice().to_vec(), None)) }
    })
}

/// # Safety
/// `this` is memory for a `TensorDescriptor`; `lens` and `strides` vectors.
#[unsafe(export_name = "_ZN6miopen16TensorDescriptorC1E16miopenDataType_t20miopenTensorLayout_tRKSt6vectorImSaImEES7_")]
pub unsafe extern "C" fn tensor_new_layout_strides(
    this: *mut CxxTensor,
    t: u32,
    layout: u32,
    lens: &StdVec<usize>,
    strides: &StdVec<usize>,
) {
    cxx("miopen::TensorDescriptor::TensorDescriptor", || {
        let d = TensorDesc::make(t, Some(layout), lens.as_slice().to_vec(), Some(strides.as_slice().to_vec()));
        // SAFETY: the caller's.
        unsafe { construct(this, d) }
    })
}

/// # Safety
/// `this` is memory for a `TensorDescriptor`; `lens` and `strides` vectors.
#[unsafe(export_name = "_ZN6miopen16TensorDescriptorC1E16miopenDataType_tRKSt6vectorImSaImEES6_")]
pub unsafe extern "C" fn tensor_new_strides(
    this: *mut CxxTensor,
    t: u32,
    lens: &StdVec<usize>,
    strides: &StdVec<usize>,
) {
    cxx("miopen::TensorDescriptor::TensorDescriptor", || {
        let d = TensorDesc::make(t, None, lens.as_slice().to_vec(), Some(strides.as_slice().to_vec()));
        // SAFETY: the caller's.
        unsafe { construct(this, d) }
    })
}

#[unsafe(export_name = "_ZNK6miopen16TensorDescriptor10GetLengthsEv")]
pub extern "C" fn tensor_lengths(this: &CxxTensor) -> &StdVec<usize> {
    &this.lens
}

#[unsafe(export_name = "_ZNK6miopen16TensorDescriptor10GetStridesEv")]
pub extern "C" fn tensor_strides(this: &CxxTensor) -> &StdVec<usize> {
    &this.strides
}

#[unsafe(export_name = "_ZNK6miopen16TensorDescriptor10GetNumDimsEv")]
pub extern "C" fn tensor_num_dims(this: &CxxTensor) -> u32 {
    this.lens.as_slice().len() as u32
}

#[unsafe(export_name = "_ZNK6miopen16TensorDescriptor7GetTypeEv")]
pub extern "C" fn tensor_type(this: &CxxTensor) -> u32 {
    this.dtype
}

#[unsafe(export_name = "_ZNK6miopen16TensorDescriptor15GetVectorLengthEv")]
pub extern "C" fn tensor_vector_length(this: &CxxTensor) -> usize {
    this.vector_length
}

#[unsafe(export_name = "_ZNK6miopen16TensorDescriptor14GetElementSizeEv")]
pub extern "C" fn tensor_element_size(this: &CxxTensor) -> usize {
    this.lens.as_slice().iter().fold(this.vector_length, |a, &l| a.wrapping_mul(l))
}

#[unsafe(export_name = "_ZNK6miopen16TensorDescriptor15GetElementSpaceEv")]
pub extern "C" fn tensor_element_space(this: &CxxTensor) -> usize {
    let s = this.strides.as_slice();
    this.lens
        .as_slice()
        .iter()
        .zip(s)
        .fold(this.vector_length, |a, (&l, &st)| a.wrapping_add((l.wrapping_sub(1)).wrapping_mul(st)))
}

/// `GetIndex(std::initializer_list<int>)`: the list is passed as its pointer and length.
///
/// # Safety
/// `p` points at `n` values.
#[unsafe(export_name = "_ZNK6miopen16TensorDescriptor8GetIndexESt16initializer_listIiE")]
pub unsafe extern "C" fn tensor_index(this: &CxxTensor, p: *const c_int, n: usize) -> usize {
    // SAFETY: the caller's.
    let l = if n == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(p, n) } };
    index(this, l)
}

fn index(t: &CxxTensor, l: &[c_int]) -> usize {
    let s = t.strides.as_slice();
    let dot = |l: &[c_int], init: usize| {
        l.iter().zip(s).fold(init, |a, (&i, &st)| a.wrapping_add((i as isize as usize).wrapping_mul(st)))
    };
    match t.layout.get() {
        Some(miopenTensorCHWNc4 | miopenTensorCHWNc8) if l.len() >= 5 => {
            dot(&[l[2], l[3], l[4], l[1]], l[0] as isize as usize)
        }
        _ if t.vector_length > 1 && !l.is_empty() => dot(&l[1..], l[0] as isize as usize),
        _ => dot(l, 0),
    }
}

/// `LayoutEnumToStr`.
fn layout_name(l: u32) -> &'static str {
    match l {
        miopenTensorNCHW => "NCHW",
        miopenTensorNHWC => "NHWC",
        miopenTensorNCHWc4 | miopenTensorNCHWc8 => "NCHWc",
        miopenTensorCHWN => "CHWN",
        miopenTensorCHWNc4 | miopenTensorCHWNc8 => "CHWNc",
        miopenTensorNCDHW => "NCDHW",
        miopenTensorNDHWC => "NDHWC",
        _ => throw("MIOpen Error: Unknown layout"),
    }
}

/// `GetStorageLayout4D5D`.
fn storage_layout(dims: usize, chwnc: bool) -> &'static str {
    match (dims, chwnc) {
        (4, true) => "CHWN",
        (4, false) => "NCHW",
        (5, _) => "NCDHW",
        _ => throw("MIOpen Error: storage layout"),
    }
}

/// `GetLayout(storage)`: the storage letters ordered by decreasing (stride, length), the permutation cached.
fn layout_of(t: &mut CxxTensor, storage: &str) -> String {
    if t.cached_permutation.as_slice().is_empty() {
        let (lens, strides) = (t.lens.as_slice(), t.strides.as_slice());
        let mut p: Vec<i64> = (0..lens.len() as i64).collect();
        p.sort_by(|&a, &b| (strides[b as usize], lens[b as usize]).cmp(&(strides[a as usize], lens[a as usize])));
        t.cached_permutation.assign(&p);
    }
    let base = storage.as_bytes();
    let mut s: String = t.cached_permutation.as_slice().iter().map(|&i| base[i as usize] as char).collect();
    if t.vector_length > 1 {
        s.push('c');
    }
    s
}

/// `IsPossibleLayout4D5D(layout, IgnoreDegenerateStrides)`.
fn possible(t: &CxxTensor, layout: &str) -> bool {
    let nd = t.lens.as_slice().len();
    if nd != 4 && nd != 5 {
        return false;
    }
    let chwnc = matches!(t.layout.get(), Some(miopenTensorCHWNc4 | miopenTensorCHWNc8));
    let storage = storage_layout(nd, chwnc);
    let vect = t.vector_length > 1;
    if layout.ends_with('c') != vect || layout.len() != nd + usize::from(vect) {
        return false;
    }
    let (lens, strides) = (t.lens.as_slice(), t.strides.as_slice());
    let mut ls = vec![];
    for ch in layout[..nd].chars() {
        let Some(pos) = storage.find(ch) else { throw("MIOpen Error: wrong layout format") };
        if lens[pos] != 1 {
            ls.push(strides[pos]);
        }
    }
    ls.windows(2).all(|w| w[0] >= w[1])
}

/// `GetLayout_str`, cached in the descriptor.
fn layout_str(t: &mut CxxTensor) -> &StdString {
    if t.cached_layout_str.as_bytes().is_empty() {
        let s = match t.layout.get() {
            Some(l) => layout_name(l).to_string(),
            None => match t.lens.as_slice().len() {
                n @ (4 | 5) => layout_of(t, storage_layout(n, false)),
                _ => "UNKNOWN".into(),
            },
        };
        t.cached_layout_str.assign(s.as_bytes());
    }
    &t.cached_layout_str
}

/// `GetLayoutEnum`, cached in the descriptor.
fn layout_enum(t: &mut CxxTensor) -> Opt<u32> {
    if !t.cached_layout_enum_calculated {
        let e = match t.layout.get() {
            Some(l) => Some(l),
            None => {
                let s = String::from_utf8_lossy(layout_str(t).as_bytes()).into_owned();
                let parsed = if t.vector_length > 1 {
                    match t.vector_length {
                        4 => Some(if s == "CHWNc" { miopenTensorCHWNc4 } else { miopenTensorNCHWc4 }),
                        8 => Some(if s == "CHWNc" { miopenTensorCHWNc8 } else { miopenTensorNCHWc8 }),
                        _ => None,
                    }
                } else {
                    match s.as_str() {
                        "NCHW" => Some(miopenTensorNCHW),
                        "NHWC" => Some(miopenTensorNHWC),
                        "NDHWC" => Some(miopenTensorNDHWC),
                        "NCDHW" => Some(miopenTensorNCDHW),
                        "CHWN" => Some(miopenTensorCHWN),
                        _ => None,
                    }
                };
                parsed.or_else(|| {
                    let known = [
                        ("NCHW", miopenTensorNCHW),
                        ("NHWC", miopenTensorNHWC),
                        ("NCDHW", miopenTensorNCDHW),
                        ("NDHWC", miopenTensorNDHWC),
                        ("CHWN", miopenTensorCHWN),
                    ];
                    let r = known.iter().find(|(n, _)| possible(t, n)).map(|&(_, e)| e);
                    if r.is_none() {
                        env::log_from(env::level::WARNING, "GetLayoutEnum", || {
                            format!("Failed to convert layout string '{s}' to enum")
                        });
                    }
                    r
                })
            }
        };
        t.cached_layout_enum = Opt::of(e);
        t.cached_layout_enum_calculated = true;
    }
    t.cached_layout_enum
}

/// # Safety
/// `this` is a `TensorDescriptor`.
#[unsafe(export_name = "_ZNK6miopen16TensorDescriptor13GetLayout_strB5cxx11Ev")]
pub unsafe extern "C" fn tensor_layout_str(this: *mut CxxTensor) -> *const StdString {
    // SAFETY: the caller's; the caches are `mutable` in MIOpen's class.
    cxx("miopen::TensorDescriptor::GetLayout_str", || layout_str(unsafe { &mut *this }) as *const _)
}

/// # Safety
/// `this` is a `TensorDescriptor`.
#[unsafe(export_name = "_ZNK6miopen16TensorDescriptor13GetLayoutEnumEv")]
pub unsafe extern "C" fn tensor_layout_enum(this: *mut CxxTensor) -> *const Opt<u32> {
    cxx("miopen::TensorDescriptor::GetLayoutEnum", || {
        // SAFETY: as `tensor_layout_str`.
        let t = unsafe { &mut *this };
        layout_enum(t);
        &raw const t.cached_layout_enum
    })
}

/// # Safety
/// `this` is a `TensorDescriptor`.
#[unsafe(export_name = "_ZNK6miopen16TensorDescriptor11GetLayout_tEv")]
pub unsafe extern "C" fn tensor_layout_t(this: *mut CxxTensor) -> u32 {
    cxx("miopen::TensorDescriptor::GetLayout_t", || {
        // SAFETY: as `tensor_layout_str`.
        layout_enum(unsafe { &mut *this }).get().unwrap_or_else(|| throw("MIOpen Error: Unknown layout"))
    })
}

/// `DeriveBNTensorDescriptor`: float, C kept, and the spatial lengths too unless spatial.
///
/// # Safety
/// `out` and `x` are `TensorDescriptor`s.
#[unsafe(export_name = "_ZN6miopen24DeriveBNTensorDescriptorERNS_16TensorDescriptorERKS0_21miopenBatchNormMode_t")]
pub unsafe extern "C" fn derive_bn(out: *mut CxxTensor, x: *const CxxTensor, mode: u32) {
    cxx("miopen::DeriveBNTensorDescriptor", || {
        // SAFETY: the caller's.
        let (out, x) = unsafe { (&mut *out, &*x) };
        let l = x.lens.as_slice();
        let mut n = vec![0i32; l.len()];
        let get = |i: usize| l.get(i).map_or(0, |&v| v as i32);
        if n.len() > 1 {
            n[1] = get(1);
        }
        for i in [0, 2, 3, 4] {
            if i < n.len() {
                n[i] = if mode == miopenBatchNormMode_t::miopenBNSpatial || i == 0 { 1 } else { get(i) };
            }
        }
        let lens = positive(&n, "Lengths must be > 0");
        let t = ok(TensorDesc::make(miopenDataType_t::miopenFloat, default_layout(lens.len()), lens, None), "derive");
        out.set(&t);
    })
}

/// `BuildReshaped4DTensorDescriptor`: a 5-D NCDHW or NDHWC tensor as 4-D (D and H merged); any other layout ends
/// the program, as MIOpen's does.
///
/// # Safety
/// `ret` is memory for the result; `t` a `TensorDescriptor`.
#[unsafe(export_name = "_ZN6miopen31BuildReshaped4DTensorDescriptorERKNS_16TensorDescriptorE")]
pub unsafe extern "C" fn reshaped_4d(ret: *mut CxxTensor, t: *mut CxxTensor) -> *mut CxxTensor {
    cxx("miopen::BuildReshaped4DTensorDescriptor", || {
        // SAFETY: the caller's.
        let t = unsafe { &mut *t };
        let mut dims = t.lens.as_slice().to_vec();
        let layout = match layout_enum(t).get().unwrap_or_else(|| throw("MIOpen Error: Unknown layout")) {
            miopenTensorNCDHW => miopenTensorNCHW,
            miopenTensorNDHWC => miopenTensorNHWC,
            l => {
                println!("Cannot handle layout : {l}");
                std::process::exit(1);
            }
        };
        dims[2] *= dims[3];
        dims[3] = dims[4];
        dims.pop();
        // SAFETY: the caller's.
        unsafe { construct(ret, TensorDesc::make(t.dtype, Some(layout), dims, None)) };
        ret
    })
}

// --- The C++-linkage tensor getters of tensor_api.cpp -----------------------------------------------------------

fn tensor_get(d: miopenTensorDescriptor_t, outs: [*mut c_int; 5], n: usize, strides: bool) -> u32 {
    crate::entry::call("miopenGetTensorDescriptor (C++)", || {
        status((|| {
            let t = tensor(d)?;
            let v = if strides { &t.strides } else { &t.lens };
            for (i, &o) in outs[..n].iter().enumerate() {
                // SAFETY: a reference to an output, as a pointer (null is BadParm, as `deref`).
                let o = deref(unsafe { o.as_mut() })?;
                *o = v.get(i).map_or(0, |&x| x as c_int);
            }
            Ok(())
        })())
    })
}

/// # Safety
/// MIOpen's API contract.
#[unsafe(export_name = "_Z34miopenGet4dTensorDescriptorLengthsP22miopenTensorDescriptorPiS1_S1_S1_")]
pub unsafe extern "C" fn get4d_lengths(
    d: miopenTensorDescriptor_t,
    n: *mut c_int,
    c: *mut c_int,
    h: *mut c_int,
    w: *mut c_int,
) -> u32 {
    tensor_get(d, [n, c, h, w, std::ptr::null_mut()], 4, false)
}

/// # Safety
/// MIOpen's API contract.
#[unsafe(export_name = "_Z34miopenGet4dTensorDescriptorStridesP22miopenTensorDescriptorPiS1_S1_S1_")]
pub unsafe extern "C" fn get4d_strides(
    d: miopenTensorDescriptor_t,
    n: *mut c_int,
    c: *mut c_int,
    h: *mut c_int,
    w: *mut c_int,
) -> u32 {
    tensor_get(d, [n, c, h, w, std::ptr::null_mut()], 4, true)
}

/// # Safety
/// MIOpen's API contract.
#[unsafe(export_name = "_Z34miopenGet5dTensorDescriptorLengthsP22miopenTensorDescriptorPiS1_S1_S1_S1_")]
pub unsafe extern "C" fn get5d_lengths(
    d: miopenTensorDescriptor_t,
    n: *mut c_int,
    c: *mut c_int,
    dd: *mut c_int,
    h: *mut c_int,
    w: *mut c_int,
) -> u32 {
    tensor_get(d, [n, c, dd, h, w], 5, false)
}

/// # Safety
/// MIOpen's API contract.
#[unsafe(export_name = "_Z34miopenGet5dTensorDescriptorStridesP22miopenTensorDescriptorPiS1_S1_S1_S1_")]
pub unsafe extern "C" fn get5d_strides(
    d: miopenTensorDescriptor_t,
    n: *mut c_int,
    c: *mut c_int,
    dd: *mut c_int,
    h: *mut c_int,
    w: *mut c_int,
) -> u32 {
    tensor_get(d, [n, c, dd, h, w], 5, true)
}

/// # Safety
/// MIOpen's API contract.
#[unsafe(export_name = "_Z39miopenGetNdTensorDescriptorVectorLengthP22miopenTensorDescriptorPm")]
pub unsafe extern "C" fn get_vector_length(d: miopenTensorDescriptor_t, v: *mut usize) -> u32 {
    crate::entry::call("miopenGetNdTensorDescriptorVectorLength", || {
        status((|| {
            let t = tensor(d)?;
            // SAFETY: a reference to the output, as a pointer.
            *deref(unsafe { v.as_mut() })? = t.vector;
            Ok(())
        })())
    })
}

/// `miopenGetTensorIndex(desc, std::initializer_list<int>)`.
///
/// # Safety
/// MIOpen's API contract; `p` points at `n` values.
#[unsafe(export_name = "_Z20miopenGetTensorIndexP22miopenTensorDescriptorSt16initializer_listIiE")]
pub unsafe extern "C" fn get_tensor_index(d: miopenTensorDescriptor_t, p: *const c_int, n: usize) -> c_int {
    cxx("miopenGetTensorIndex", || {
        if d.is_null() {
            throw("MIOpen Error: Dereferencing nullptr");
        }
        // SAFETY: a descriptor this library made, whose head is MIOpen's object; `p` the caller's.
        unsafe { tensor_index(&*d.cast::<CxxTensor>(), p, n) as c_int }
    })
}

// --- Pooling and convolution descriptors -------------------------------------------------------------------------

/// `PoolingDescriptor(mode, padding mode, lens, pads, strides, size)`.
///
/// # Safety
/// `this` is memory for a `PoolingDescriptor`; the arrays have `size` values.
#[unsafe(export_name = "_ZN6miopen17PoolingDescriptorC1E19miopenPoolingMode_t19miopenPaddingMode_tPKiS4_S4_i")]
pub unsafe extern "C" fn pooling_new(
    this: *mut CxxPooling,
    mode: u32,
    pmode: u32,
    lens: *const c_int,
    pads: *const c_int,
    strides: *const c_int,
    size: c_int,
) {
    cxx("miopen::PoolingDescriptor::PoolingDescriptor", || {
        let n = size.max(0) as usize;
        // SAFETY: the caller's.
        let v = |p: *const c_int| if n == 0 { vec![] } else { unsafe { std::slice::from_raw_parts(p, n) }.to_vec() };
        // SAFETY: the caller's memory, written whole.
        unsafe {
            this.write(CxxPooling {
                lens: StdVec::of(&v(lens)),
                strides: StdVec::of(&v(strides)),
                pads: StdVec::of(&v(pads)),
                mode,
                pmode,
                index_type: miopenIndexType_t::miopenIndexUint8,
                workspace_index_mode: if n == 3 {
                    miopenPoolingWorkspaceIndexMode_t::miopenPoolingWorkspaceIndexImage
                } else {
                    miopenPoolingWorkspaceIndexMode_t::miopenPoolingWorkspaceIndexMask
                },
            })
        }
    })
}

#[unsafe(export_name = "_ZN6miopen17PoolingDescriptor12SetIndexTypeE17miopenIndexType_t")]
pub extern "C" fn pooling_set_index_type(this: &mut CxxPooling, t: u32) {
    this.index_type = t;
}

#[unsafe(export_name = "_ZNK6miopen21ConvolutionDescriptor11GetConvPadsEv")]
pub extern "C" fn conv_pads(this: &CxxConv) -> &StdVec<i32> {
    &this.pads
}

#[unsafe(export_name = "_ZNK6miopen21ConvolutionDescriptor14GetConvStridesEv")]
pub extern "C" fn conv_strides(this: &CxxConv) -> &StdVec<i32> {
    &this.strides
}

#[unsafe(export_name = "_ZNK6miopen21ConvolutionDescriptor16GetConvDilationsEv")]
pub extern "C" fn conv_dilations(this: &CxxConv) -> &StdVec<i32> {
    &this.dilations
}

#[unsafe(export_name = "_ZNK6miopen21ConvolutionDescriptor13GetGroupCountEv")]
pub extern "C" fn conv_group_count(this: &CxxConv) -> c_int {
    this.group_count
}

#[unsafe(export_name = "_ZNK6miopen21ConvolutionDescriptor19GetSpatialDimensionEv")]
pub extern "C" fn conv_spatial_dim(this: &CxxConv) -> usize {
    this.spatial_dim
}

// --- Handle -----------------------------------------------------------------------------------------------------

/// `Handle::Finish`: waits for the handle's stream.
#[unsafe(export_name = "_ZNK6miopen6Handle6FinishEv")]
pub extern "C" fn handle_finish(this: miopenHandle_t) {
    cxx("miopen::Handle::Finish", || {
        let h = ok(handle(this), "handle");
        let d = ok(crate::handle::drv(), "driver");
        // SAFETY: the handle's stream.
        ok(crate::handle::cu(unsafe { (d.cuStreamSynchronize)(h.stream) }), "hipStreamSynchronize");
    })
}

/// `Handle::GetImage3dMaxWidth`: the device's largest grid in x (`hipDeviceAttributeMaxGridDimX`).
#[unsafe(export_name = "_ZNK6miopen6Handle18GetImage3dMaxWidthEv")]
pub extern "C" fn handle_image3d_max_width(this: miopenHandle_t) -> usize {
    cxx("miopen::Handle::GetImage3dMaxWidth", || {
        let h = ok(handle(this), "handle");
        let dev = ok(h.device(), "device");
        let d = ok(crate::handle::drv(), "driver");
        let mut v = 0;
        // SAFETY: writes one attribute value (CU_DEVICE_ATTRIBUTE_MAX_GRID_DIM_X = 2).
        ok(crate::handle::cu(unsafe { (d.cuDeviceGetAttribute)(&mut v, 2, dev) }), "hipDeviceGetAttribute");
        v as usize
    })
}

// --- GEMM -------------------------------------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn gemm(
    name: &str,
    this: miopenHandle_t,
    g: GemmDescriptor,
    a: *const c_void,
    a_off: usize,
    b: *const c_void,
    b_off: usize,
    c: *mut c_void,
    c_off: usize,
    backend: u32,
    call: rocblas::Call,
) -> u32 {
    cxx(name, || {
        // An unknown backend value falls through MIOpen's switch: `miopenStatusUnknownError`.
        let Some(backend) = rocblas::Backend::of(backend) else { return miopenStatusUnknownError };
        let h = ok(handle(this), "handle");
        match rocblas::call_gemm(h, g, (a as u64, a_off), (b as u64, b_off), (c as u64, c_off), backend, call) {
            Ok(()) => miopenStatusSuccess,
            Err(e) if e.status == miopenStatusNotImplemented => e.status,
            Err(e) => throw(&format!("MIOpen Error: {}", e.msg)),
        }
    })
}

/// # Safety
/// MIOpen's contract: device buffers of the descriptor's GEMM.
#[allow(clippy::too_many_arguments)]
#[unsafe(export_name = "_ZN6miopen8CallGemmERKNS_6HandleENS_14GemmDescriptorEPKvmS5_mPvmNS_13GemmBackend_tE")]
pub unsafe extern "C" fn call_gemm(
    h: miopenHandle_t,
    g: GemmDescriptor,
    a: *const c_void,
    a_off: usize,
    b: *const c_void,
    b_off: usize,
    c: *mut c_void,
    c_off: usize,
    backend: u32,
) -> u32 {
    gemm("miopen::CallGemm", h, g, a, a_off, b, b_off, c, c_off, backend, rocblas::Call::Single)
}

/// # Safety
/// As `call_gemm`.
#[allow(clippy::too_many_arguments)]
#[unsafe(export_name = "_ZN6miopen22CallGemmStridedBatchedERKNS_6HandleENS_14GemmDescriptorEPKvmS5_mPvmNS_13GemmBackend_tE")]
pub unsafe extern "C" fn call_gemm_strided_batched(
    h: miopenHandle_t,
    g: GemmDescriptor,
    a: *const c_void,
    a_off: usize,
    b: *const c_void,
    b_off: usize,
    c: *mut c_void,
    c_off: usize,
    backend: u32,
) -> u32 {
    gemm("miopen::CallGemmStridedBatched", h, g, a, a_off, b, b_off, c, c_off, backend, rocblas::Call::StridedBatched)
}

// --- Strings ----------------------------------------------------------------------------------------------------

/// # Safety
/// `ret` is memory for a `std::string`.
unsafe fn ret_string(ret: *mut StdString, s: &str) -> *mut StdString {
    // SAFETY: the caller's.
    unsafe { StdString::init(ret, s.as_bytes()) };
    ret
}

#[unsafe(export_name = "_ZN6miopen21LoggingLevelToCStringENS_12LoggingLevelE")]
pub extern "C" fn logging_level_cstring(level: c_int) -> *const c_char {
    match level {
        0 => c"Default",
        1 => c"Quiet",
        2 => c"Fatal",
        3 => c"Error",
        4 => c"Warning",
        5 => c"Info",
        6 => c"Info2",
        7 => c"Trace",
        _ => c"<Unknown>",
    }
    .as_ptr()
}

/// # Safety
/// `ret` is memory for a `std::string`; `custom` a string.
#[unsafe(export_name = "_ZN6miopen26LoggingLevelToCustomStringB5cxx11ENS_12LoggingLevelEPKc")]
pub unsafe extern "C" fn logging_level_custom(
    ret: *mut StdString,
    level: c_int,
    custom: *const c_char,
) -> *mut StdString {
    // SAFETY: the caller's.
    let c = unsafe { CStr::from_ptr(custom) }.to_string_lossy();
    // SAFETY: the caller's.
    unsafe { ret_string(ret, &format!("{c} {}", env::level_name(level as u64))) }
}

/// # Safety
/// `ret` is memory for a `std::string`.
#[unsafe(export_name = "_ZN6miopen13LoggingPrefixB5cxx11Ev")]
pub unsafe extern "C" fn logging_prefix(ret: *mut StdString) -> *mut StdString {
    // SAFETY: the caller's.
    unsafe { ret_string(ret, &env::prefix()) }
}

/// `IsLogging(level, disableQuieting)`.
#[unsafe(export_name = "_ZN6miopen9IsLoggingENS_12LoggingLevelEb")]
pub extern "C" fn is_logging(level: c_int, disable_quieting: bool) -> bool {
    env::logging_level(level as u64, disable_quieting)
}

/// `HIPErrorMessage(error, msg)`: `msg: ` and HIP's string of the error.
///
/// # Safety
/// `ret` is memory for a `std::string`; `msg` a string.
#[unsafe(export_name = "_ZN6miopen15HIPErrorMessageEiRKNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEE")]
pub unsafe extern "C" fn hip_error_message(ret: *mut StdString, error: c_int, msg: &StdString) -> *mut StdString {
    type ErrStr = unsafe extern "C" fn(c_int) -> *const c_char;
    let text = Some(libloading::os::unix::Library::this())
        // SAFETY: HIP's hipGetErrorString.
        .and_then(|l| unsafe { l.get::<ErrStr>(b"hipGetErrorString\0").map(|f| *f).ok() })
        // SAFETY: HIP returns a static string.
        .map(|f| unsafe { CStr::from_ptr(f(error)) }.to_string_lossy().into_owned())
        .unwrap_or_default();
    let s = format!("{}: {text}", String::from_utf8_lossy(msg.as_bytes()));
    // SAFETY: the caller's.
    unsafe { ret_string(ret, &s) }
}

/// # Safety
/// `ret` is memory for a `std::string`.
#[unsafe(export_name = "_ZN6miopen23ConvolutionAlgoToStringB5cxx11E21miopenConvAlgorithm_t")]
pub unsafe extern "C" fn conv_algo_to_string(ret: *mut StdString, algo: c_int) -> *mut StdString {
    let s = match algo {
        0 => "miopenConvolutionAlgoGEMM",
        1 => "miopenConvolutionAlgoDirect",
        2 => "miopenConvolutionAlgoFFT",
        3 => "miopenConvolutionAlgoWinograd",
        5 => "miopenConvolutionAlgoImplicitGEMM",
        _ => "<invalid algorithm>",
    };
    // SAFETY: the caller's.
    unsafe { ret_string(ret, s) }
}

/// # Safety
/// `ret` is memory for a `std::string`.
#[unsafe(export_name = "_ZN6miopen7sysinfo17GetSystemHostnameB5cxx11Ev")]
pub unsafe extern "C" fn system_hostname(ret: *mut StdString) -> *mut StdString {
    // SAFETY: the caller's.
    unsafe { ret_string(ret, &env::hostname()) }
}

/// `std::optional<std::string>`.
#[repr(C)]
pub struct OptString {
    s: StdString,
    engaged: bool,
}

/// `env::getEnvironmentVariable(std::string_view)`: the view is passed as its length and pointer.
///
/// # Safety
/// `ret` is memory for the result; `p` points at `len` characters.
#[unsafe(export_name = "_ZN6miopen3env22getEnvironmentVariableB5cxx11ESt17basic_string_viewIcSt11char_traitsIcEE")]
pub unsafe extern "C" fn get_environment_variable(ret: *mut OptString, len: usize, p: *const u8) -> *mut OptString {
    // SAFETY: the caller's.
    let name = unsafe { std::slice::from_raw_parts(p, len) };
    let v = std::str::from_utf8(name).ok().and_then(std::env::var_os);
    // SAFETY: the caller's memory.
    unsafe {
        match v {
            Some(v) => {
                StdString::init(&raw mut (*ret).s, v.as_encoded_bytes());
                (&raw mut (*ret).engaged).write(true);
            }
            None => (&raw mut (*ret).engaged).write(false),
        }
    }
    ret
}

// --- solver::Id -------------------------------------------------------------------------------------------------

/// `miopen::solver::Id`: a registry value and whether the registry has it.
#[repr(C)]
pub struct SolverId {
    value: u64,
    is_valid: bool,
}

/// # Safety
/// `this` is memory for an `Id`.
#[unsafe(export_name = "_ZN6miopen6solver2IdC1Em")]
pub unsafe extern "C" fn solver_id_value(this: *mut SolverId, value: u64) {
    let is_valid = REGISTRY.iter().any(|e| e.id == value);
    // SAFETY: the caller's.
    unsafe { this.write(SolverId { value, is_valid }) };
}

/// # Safety
/// `this` is memory for an `Id`; `s` a string.
#[unsafe(export_name = "_ZN6miopen6solver2IdC1EPKc")]
pub unsafe extern "C" fn solver_id_name(this: *mut SolverId, s: *const c_char) {
    // SAFETY: the caller's.
    let s = unsafe { CStr::from_ptr(s) }.to_bytes();
    let e = REGISTRY.iter().find(|e| e.name.as_bytes() == s);
    // SAFETY: the caller's.
    unsafe { this.write(SolverId { value: e.map_or(0, |e| e.id), is_valid: e.is_some() }) };
}

/// # Safety
/// `ret` is memory for a `std::string`.
#[unsafe(export_name = "_ZNK6miopen6solver2Id8ToStringB5cxx11Ev")]
pub unsafe extern "C" fn solver_id_to_string(ret: *mut StdString, this: &SolverId) -> *mut StdString {
    let s = match REGISTRY.iter().find(|e| this.is_valid && e.id == this.value) {
        Some(e) => e.name.to_string(),
        None => format!("INVALID_SOLVER_ID_{}", this.value),
    };
    // SAFETY: the caller's.
    unsafe { ret_string(ret, &s) }
}

// --- Data -------------------------------------------------------------------------------------------------------

/// SQLite's extension routine table, which `miopen_sqlite3_memvfs_init` sets (`SQLITE_EXTENSION_INIT2`).
#[unsafe(no_mangle)]
pub static mut sqlite3_api: *const c_void = std::ptr::null();

/// MIOpen's debug switches (`miopen::debug`), which programs set: `LoggingQuiet` (`logger.hpp:216`),
/// `FindEnforceDisable` (`find_controls.hpp:46`), `IsWarmupOngoing` (`execution_context.hpp:76`) and
/// `AlwaysEnableConvDirectNaive`. A program linked against them holds its own copies (copy relocations), which
/// `debug_switch` reads.
macro_rules! debug_switches {
    ($($sym:literal => $n:ident),* $(,)?) => { $(
        #[unsafe(export_name = $sym)]
        pub static mut $n: bool = false;
    )* };
}

debug_switches!(
    "_ZN6miopen5debug12LoggingQuietE" => DEBUG_LOGGING_QUIET,
    "_ZN6miopen5debug18FindEnforceDisableE" => DEBUG_FIND_ENFORCE_DISABLE,
    "_ZN6miopen5debug15IsWarmupOngoingE" => DEBUG_IS_WARMUP_ONGOING,
    "_ZN6miopen5debug27AlwaysEnableConvDirectNaiveE" => DEBUG_ALWAYS_ENABLE_CONV_DIRECT_NAIVE,
);

/// The value of the debug switch `sym` (one of `debug_switches!`) the process sees: the program's copy when it has
/// one, else this library's.
pub fn debug_switch(sym: &'static str) -> bool {
    static ADDRS: std::sync::Mutex<Vec<(&'static str, usize)>> = std::sync::Mutex::new(Vec::new());
    let mut a = ADDRS.lock().unwrap_or_else(|e| e.into_inner());
    let addr = match a.iter().find(|(n, _)| *n == sym) {
        Some(&(_, p)) => p,
        None => {
            let name = format!("{sym}\0");
            // SAFETY: a data symbol of type bool.
            let p = unsafe { libloading::os::unix::Library::this().get::<*mut bool>(name.as_bytes()) }
                .map(|s| *s as usize)
                .unwrap_or(0);
            a.push((sym, p));
            p
        }
    };
    // SAFETY: the address of a live bool the program may write (a plain flag, read as MIOpen reads it).
    addr != 0 && unsafe { std::ptr::read_volatile(addr as *const bool) }
}

/// One of MIOpen's empty environment variable structs.
#[repr(C)]
pub struct EnvObject(u8);

/// MIOpen's environment variable objects (`MIOPEN_DECLARE_ENV_VAR`): empty constant structs, their values read
/// through their names.
macro_rules! env_objects {
    ($($n:ident),* $(,)?) => { $(
        #[unsafe(no_mangle)]
        #[used]
        pub static $n: EnvObject = EnvObject(0);
    )* };
}

env_objects!(
    MIOPEN_COMPILE_PARALLEL_LEVEL,
    MIOPEN_DEBUG_AMD_MP_BD_WINOGRAD_EXPEREMENTAL_FP16_TRANSFORM,
    MIOPEN_DEBUG_AMD_MP_BD_WINOGRAD_F2X3,
    MIOPEN_DEBUG_AMD_MP_BD_WINOGRAD_F3X3,
    MIOPEN_DEBUG_AMD_MP_BD_WINOGRAD_F4X3,
    MIOPEN_DEBUG_AMD_MP_BD_WINOGRAD_F5X3,
    MIOPEN_DEBUG_AMD_MP_BD_WINOGRAD_F6X3,
    MIOPEN_DEBUG_AMD_WINOGRAD_MPASS_F3X4,
    MIOPEN_DEBUG_AMD_WINOGRAD_MPASS_F3X5,
    MIOPEN_DEBUG_AMD_WINOGRAD_MPASS_F3X6,
    MIOPEN_DEBUG_AMD_WINOGRAD_RXS_FWD_BWD,
    MIOPEN_DEBUG_AMD_WINOGRAD_RXS_WRW,
    MIOPEN_DEBUG_CHECK_SUB_BUFFER_OOB_MEMORY_ACCESS,
    MIOPEN_DEBUG_CONVOLUTION_ATTRIB_FP16_ALT_IMPL,
    MIOPEN_DEBUG_CONV_CK_IGEMM_FWD_V6R1_DLOPS_NCHW,
    MIOPEN_DEBUG_CONV_DIRECT,
    MIOPEN_DEBUG_CONV_DIRECT_ASM_WRW1X1_PERF_VALS,
    MIOPEN_DEBUG_CONV_DIRECT_ASM_WRW3X3,
    MIOPEN_DEBUG_CONV_DIRECT_OCL_FWD1X1,
    MIOPEN_DEBUG_CONV_FFT,
    MIOPEN_DEBUG_CONV_GEMM,
    MIOPEN_DEBUG_CONV_IMPLICIT_GEMM,
    MIOPEN_DEBUG_CONV_IMPLICIT_GEMM_ASM_FWD_GTC_XDLOPS,
    MIOPEN_DEBUG_CONV_IMPLICIT_GEMM_FWD_V4R4_XDLOPS_ADD_VECTOR_LOAD_GEMMN_TUNE_PARAM,
    MIOPEN_DEBUG_CONV_IMPLICIT_GEMM_FWD_V4R5_XDLOPS_ADD_VECTOR_LOAD_GEMMN_TUNE_PARAM,
    MIOPEN_DEBUG_CONV_IMPLICIT_GEMM_HIP_BWD_V1R1,
    MIOPEN_DEBUG_CONV_IMPLICIT_GEMM_HIP_BWD_V1R1_XDLOPS,
    MIOPEN_DEBUG_CONV_IMPLICIT_GEMM_HIP_BWD_V4R1,
    MIOPEN_DEBUG_CONV_IMPLICIT_GEMM_HIP_BWD_V4R1_XDLOPS,
    MIOPEN_DEBUG_CONV_WINOGRAD,
    MIOPEN_DEBUG_FIND_ONLY_SOLVER,
    MIOPEN_DEBUG_TUNING_ITERATIONS_MAX,
    MIOPEN_DEBUG_WORKAROUND_ISSUE_2492,
    MIOPEN_ENABLE_LOGGING_CMD,
    MIOPEN_ENABLE_LOGGING_ELAPSED_TIME,
    MIOPEN_FIND_ENFORCE,
    MIOPEN_FIND_MODE,
    MIOPEN_LOG_LEVEL,
    MIOPEN_USER_DB_PATH,
);
