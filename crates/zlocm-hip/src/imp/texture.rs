//! Texture and surface objects and references. gfx950 and gfx1250 have no image instructions: AMD's runtime reports
//! no image support for them (`imageSupport_`, from the ISA's metadata) and refuses these functions with
//! `hipErrorNotSupported` (hip_texture.cpp, hip_surface.cpp), after the argument checks each makes first, which are
//! made here in the same order. Binding a texture reference looks it up among the registered ones first
//! (`PlatformState::getStatGlobalVar`: `hipErrorInvalidSymbol` for another); the driver API's setters look it up
//! among those of loaded modules (`getDynTexGlobalVar`), of which there are none, as `hipModuleGetTexRef` is refused:
//! `hipErrorNotFound`.

#![allow(non_snake_case, clippy::missing_safety_doc)]

use std::collections::HashSet;
use std::ffi::c_void;
use std::sync::Mutex;
use zlocm_hip_sys::*;

/// `HIP_TRSA_OVERRIDE_FORMAT` of hip_runtime_api.h: the only flag a texture reference's array may be set with.
const HIP_TRSA_OVERRIDE_FORMAT: u32 = 1;

/// The texture references hipcc's code registered (`__hipRegisterTexture`), by address.
static REGISTERED: Mutex<Option<HashSet<usize>>> = Mutex::new(None);

/// Records a texture reference `__hipRegisterTexture` registers.
pub fn register(texref: *const c_void) {
    REGISTERED.lock().unwrap().get_or_insert_default().insert(texref as usize);
}

fn registered(texref: *const textureReference) -> bool {
    REGISTERED.lock().unwrap().as_ref().is_some_and(|s| s.contains(&(texref as usize)))
}

/// `hipTexObjectCreate`'s early success: a pitched 2D resource of no width or height.
fn empty_pitch_2d(desc: *const HIP_RESOURCE_DESC) -> bool {
    // SAFETY: checked non-null before.
    let d = unsafe { &*desc };
    // SAFETY: the union's pitch2D member is read only for that type.
    d.resType == HIP_RESOURCE_TYPE_PITCH2D && unsafe { d.res.pitch2D.width == 0 || d.res.pitch2D.height == 0 }
}

pub unsafe fn hipBindTexture(
    offset: *mut usize,
    tex: *const textureReference,
    devPtr: *const ::std::os::raw::c_void,
    desc: *const hipChannelFormatDesc,
    size: usize,
) -> hipError_t {
    if !registered(tex) {
        return hipErrorInvalidSymbol;
    }
    if devPtr.is_null() {
        return hipErrorNotFound;
    }
    if desc.is_null() {
        return hipErrorInvalidValue;
    }
    let _ = (offset, size);
    hipErrorNotSupported
}

pub unsafe fn hipBindTexture2D(
    offset: *mut usize,
    tex: *const textureReference,
    devPtr: *const ::std::os::raw::c_void,
    desc: *const hipChannelFormatDesc,
    width: usize,
    height: usize,
    pitch: usize,
) -> hipError_t {
    if tex.is_null() {
        return hipErrorUnknown;
    }
    if devPtr.is_null() {
        return hipErrorNotFound;
    }
    if !registered(tex) {
        return hipErrorInvalidSymbol;
    }
    if desc.is_null() || pitch == 0 {
        return hipErrorInvalidValue;
    }
    let _ = (offset, width, height);
    hipErrorNotSupported
}

pub unsafe fn hipBindTextureToArray(
    tex: *const textureReference,
    array: hipArray_const_t,
    desc: *const hipChannelFormatDesc,
) -> hipError_t {
    if tex.is_null() || array.is_null() || desc.is_null() {
        return hipErrorInvalidValue;
    }
    if !registered(tex) {
        return hipErrorInvalidSymbol;
    }
    hipErrorNotSupported
}

pub unsafe fn hipBindTextureToMipmappedArray(
    tex: *const textureReference,
    mipmappedArray: hipMipmappedArray_const_t,
    desc: *const hipChannelFormatDesc,
) -> hipError_t {
    if !registered(tex) {
        return hipErrorInvalidSymbol;
    }
    if mipmappedArray.is_null() || desc.is_null() {
        return hipErrorInvalidValue;
    }
    hipErrorNotSupported
}

pub unsafe fn hipCreateSurfaceObject(
    pSurfObject: *mut hipSurfaceObject_t,
    pResDesc: *const hipResourceDesc,
) -> hipError_t {
    let _ = (pSurfObject, pResDesc);
    hipErrorNotSupported
}

pub unsafe fn hipCreateTextureObject(
    pTexObject: *mut hipTextureObject_t,
    pResDesc: *const hipResourceDesc,
    pTexDesc: *const hipTextureDesc,
    pResViewDesc: *const hipResourceViewDesc,
) -> hipError_t {
    let _ = (pTexObject, pResDesc, pTexDesc, pResViewDesc);
    hipErrorNotSupported
}

pub unsafe fn hipGetTextureAlignmentOffset(offset: *mut usize, texref: *const textureReference) -> hipError_t {
    if texref.is_null() {
        return hipErrorInvalidTexture;
    }
    if offset.is_null() {
        return hipErrorInvalidValue;
    }
    hipErrorNotSupported
}

pub unsafe fn hipGetTextureObjectResourceDesc(
    pResDesc: *mut hipResourceDesc,
    textureObject: hipTextureObject_t,
) -> hipError_t {
    if pResDesc.is_null() || textureObject.is_null() {
        return hipErrorInvalidValue;
    }
    hipErrorNotSupported
}

pub unsafe fn hipGetTextureObjectResourceViewDesc(
    pResViewDesc: *mut hipResourceViewDesc,
    textureObject: hipTextureObject_t,
) -> hipError_t {
    if pResViewDesc.is_null() || textureObject.is_null() {
        return hipErrorInvalidValue;
    }
    hipErrorNotSupported
}

pub unsafe fn hipGetTextureObjectTextureDesc(
    pTexDesc: *mut hipTextureDesc,
    textureObject: hipTextureObject_t,
) -> hipError_t {
    if pTexDesc.is_null() || textureObject.is_null() {
        return hipErrorInvalidValue;
    }
    hipErrorNotSupported
}

pub unsafe fn hipGetTextureReference(
    texref: *mut *const textureReference,
    symbol: *const ::std::os::raw::c_void,
) -> hipError_t {
    if texref.is_null() {
        return hipErrorInvalidValue;
    }
    let _ = symbol;
    hipErrorNotSupported
}

pub unsafe fn hipModuleGetTexRef(
    texRef: *mut *mut textureReference,
    hmod: hipModule_t,
    name: *const ::std::os::raw::c_char,
) -> hipError_t {
    if texRef.is_null() || name.is_null() || unsafe { *name } == 0 {
        return hipErrorInvalidValue;
    }
    if hmod.is_null() {
        return hipErrorInvalidResourceHandle;
    }
    hipErrorNotSupported
}

pub unsafe fn hipTexObjectCreate(
    pTexObject: *mut hipTextureObject_t,
    pResDesc: *const HIP_RESOURCE_DESC,
    pTexDesc: *const HIP_TEXTURE_DESC,
    pResViewDesc: *const HIP_RESOURCE_VIEW_DESC,
) -> hipError_t {
    if pTexObject.is_null() || pResDesc.is_null() || pTexDesc.is_null() {
        return hipErrorInvalidValue;
    }
    if empty_pitch_2d(pResDesc) {
        return hipSuccess;
    }
    let _ = pResViewDesc;
    hipErrorNotSupported
}

pub unsafe fn hipTexObjectGetResourceDesc(
    pResDesc: *mut HIP_RESOURCE_DESC,
    texObject: hipTextureObject_t,
) -> hipError_t {
    if pResDesc.is_null() || texObject.is_null() {
        return hipErrorInvalidValue;
    }
    hipErrorNotSupported
}

pub unsafe fn hipTexObjectGetResourceViewDesc(
    pResViewDesc: *mut HIP_RESOURCE_VIEW_DESC,
    texObject: hipTextureObject_t,
) -> hipError_t {
    if pResViewDesc.is_null() || texObject.is_null() {
        return hipErrorInvalidValue;
    }
    hipErrorNotSupported
}

pub unsafe fn hipTexObjectGetTextureDesc(pTexDesc: *mut HIP_TEXTURE_DESC, texObject: hipTextureObject_t) -> hipError_t {
    if pTexDesc.is_null() || texObject.is_null() {
        return hipErrorInvalidValue;
    }
    hipErrorNotSupported
}

pub unsafe fn hipTexRefGetAddress(dev_ptr: *mut hipDeviceptr_t, texRef: *const textureReference) -> hipError_t {
    if dev_ptr.is_null() || texRef.is_null() {
        return hipErrorInvalidValue;
    }
    if unsafe { (*texRef).textureObject }.is_null() {
        return hipErrorInvalidValue;
    }
    hipErrorNotSupported
}

pub unsafe fn hipTexRefGetAddressMode(
    pam: *mut hipTextureAddressMode,
    texRef: *const textureReference,
    dim: ::std::os::raw::c_int,
) -> hipError_t {
    if pam.is_null() || texRef.is_null() {
        return hipErrorInvalidValue;
    }
    let _ = dim;
    hipErrorNotSupported
}

pub unsafe fn hipTexRefGetArray(pArray: *mut hipArray_t, texRef: *const textureReference) -> hipError_t {
    if pArray.is_null() || texRef.is_null() {
        return hipErrorInvalidValue;
    }
    if unsafe { (*texRef).textureObject }.is_null() {
        return hipErrorInvalidValue;
    }
    hipErrorNotSupported
}

pub unsafe fn hipTexRefGetBorderColor(pBorderColor: *mut f32, texRef: *const textureReference) -> hipError_t {
    if pBorderColor.is_null() || texRef.is_null() {
        return hipErrorInvalidValue;
    }
    hipErrorNotSupported
}

pub unsafe fn hipTexRefGetFilterMode(pfm: *mut hipTextureFilterMode, texRef: *const textureReference) -> hipError_t {
    if pfm.is_null() || texRef.is_null() {
        return hipErrorInvalidValue;
    }
    hipErrorNotSupported
}

pub unsafe fn hipTexRefGetFlags(pFlags: *mut ::std::os::raw::c_uint, texRef: *const textureReference) -> hipError_t {
    if pFlags.is_null() || texRef.is_null() {
        return hipErrorInvalidValue;
    }
    hipErrorNotSupported
}

pub unsafe fn hipTexRefGetFormat(
    pFormat: *mut hipArray_Format,
    pNumChannels: *mut ::std::os::raw::c_int,
    texRef: *const textureReference,
) -> hipError_t {
    if pFormat.is_null() || pNumChannels.is_null() || texRef.is_null() {
        return hipErrorInvalidValue;
    }
    hipErrorNotSupported
}

pub unsafe fn hipTexRefGetMaxAnisotropy(
    pmaxAnsio: *mut ::std::os::raw::c_int,
    texRef: *const textureReference,
) -> hipError_t {
    if pmaxAnsio.is_null() || texRef.is_null() {
        return hipErrorInvalidValue;
    }
    hipErrorNotSupported
}

pub unsafe fn hipTexRefGetMipMappedArray(
    pArray: *mut hipMipmappedArray_t,
    texRef: *const textureReference,
) -> hipError_t {
    if pArray.is_null() || texRef.is_null() {
        return hipErrorInvalidValue;
    }
    hipErrorNotSupported
}

pub unsafe fn hipTexRefGetMipmapFilterMode(
    pfm: *mut hipTextureFilterMode,
    texRef: *const textureReference,
) -> hipError_t {
    if pfm.is_null() || texRef.is_null() {
        return hipErrorInvalidValue;
    }
    hipErrorNotSupported
}

pub unsafe fn hipTexRefGetMipmapLevelBias(pbias: *mut f32, texRef: *const textureReference) -> hipError_t {
    if pbias.is_null() || texRef.is_null() {
        return hipErrorInvalidValue;
    }
    hipErrorNotSupported
}

pub unsafe fn hipTexRefGetMipmapLevelClamp(
    pminMipmapLevelClamp: *mut f32,
    pmaxMipmapLevelClamp: *mut f32,
    texRef: *const textureReference,
) -> hipError_t {
    if pminMipmapLevelClamp.is_null() || pmaxMipmapLevelClamp.is_null() || texRef.is_null() {
        return hipErrorInvalidValue;
    }
    hipErrorNotSupported
}

pub unsafe fn hipTexRefSetAddress(
    ByteOffset: *mut usize,
    texRef: *mut textureReference,
    dptr: hipDeviceptr_t,
    bytes: usize,
) -> hipError_t {
    if texRef.is_null() {
        return hipErrorInvalidValue;
    }
    let _ = (ByteOffset, dptr, bytes);
    hipErrorNotFound
}

pub unsafe fn hipTexRefSetAddress2D(
    texRef: *mut textureReference,
    desc: *const HIP_ARRAY_DESCRIPTOR,
    dptr: hipDeviceptr_t,
    Pitch: usize,
) -> hipError_t {
    if texRef.is_null() || desc.is_null() {
        return hipErrorInvalidValue;
    }
    let _ = (dptr, Pitch);
    hipErrorNotFound
}

pub unsafe fn hipTexRefSetAddressMode(
    texRef: *mut textureReference,
    dim: ::std::os::raw::c_int,
    am: hipTextureAddressMode,
) -> hipError_t {
    if texRef.is_null() || !(0..=2).contains(&dim) {
        return hipErrorInvalidValue;
    }
    let _ = am;
    hipErrorNotSupported
}

pub unsafe fn hipTexRefSetArray(
    tex: *mut textureReference,
    array: hipArray_const_t,
    flags: ::std::os::raw::c_uint,
) -> hipError_t {
    if tex.is_null() || array.is_null() {
        return hipErrorInvalidValue;
    }
    if flags != HIP_TRSA_OVERRIDE_FORMAT {
        return hipErrorInvalidValue;
    }
    hipErrorNotFound
}

pub unsafe fn hipTexRefSetBorderColor(texRef: *mut textureReference, pBorderColor: *mut f32) -> hipError_t {
    if texRef.is_null() || pBorderColor.is_null() {
        return hipErrorInvalidValue;
    }
    hipErrorNotSupported
}

pub unsafe fn hipTexRefSetFilterMode(texRef: *mut textureReference, fm: hipTextureFilterMode) -> hipError_t {
    if texRef.is_null() {
        return hipErrorInvalidValue;
    }
    let _ = fm;
    hipErrorNotSupported
}

pub unsafe fn hipTexRefSetFlags(texRef: *mut textureReference, Flags: ::std::os::raw::c_uint) -> hipError_t {
    if texRef.is_null() {
        return hipErrorInvalidValue;
    }
    let _ = Flags;
    hipErrorNotSupported
}

pub unsafe fn hipTexRefSetFormat(
    texRef: *mut textureReference,
    fmt: hipArray_Format,
    NumPackedComponents: ::std::os::raw::c_int,
) -> hipError_t {
    if texRef.is_null() {
        return hipErrorInvalidValue;
    }
    let _ = (fmt, NumPackedComponents);
    hipErrorNotSupported
}

pub unsafe fn hipTexRefSetMaxAnisotropy(texRef: *mut textureReference, maxAniso: ::std::os::raw::c_uint) -> hipError_t {
    if texRef.is_null() {
        return hipErrorInvalidValue;
    }
    let _ = maxAniso;
    hipErrorNotSupported
}

pub unsafe fn hipTexRefSetMipmapFilterMode(texRef: *mut textureReference, fm: hipTextureFilterMode) -> hipError_t {
    if texRef.is_null() {
        return hipErrorInvalidValue;
    }
    let _ = fm;
    hipErrorNotSupported
}

pub unsafe fn hipTexRefSetMipmapLevelBias(texRef: *mut textureReference, bias: f32) -> hipError_t {
    if texRef.is_null() {
        return hipErrorInvalidValue;
    }
    let _ = bias;
    hipErrorNotSupported
}

pub unsafe fn hipTexRefSetMipmapLevelClamp(
    texRef: *mut textureReference,
    minMipMapLevelClamp: f32,
    maxMipMapLevelClamp: f32,
) -> hipError_t {
    if texRef.is_null() {
        return hipErrorInvalidValue;
    }
    let _ = (minMipMapLevelClamp, maxMipMapLevelClamp);
    hipErrorNotSupported
}

pub unsafe fn hipTexRefSetMipmappedArray(
    texRef: *mut textureReference,
    mipmappedArray: *mut hipMipmappedArray,
    Flags: ::std::os::raw::c_uint,
) -> hipError_t {
    if texRef.is_null() || mipmappedArray.is_null() {
        return hipErrorInvalidValue;
    }
    if Flags != HIP_TRSA_OVERRIDE_FORMAT {
        return hipErrorInvalidValue;
    }
    hipErrorNotFound
}

pub unsafe fn hipUnbindTexture(tex: *const textureReference) -> hipError_t {
    if tex.is_null() {
        return hipErrorInvalidValue;
    }
    hipErrorNotSupported
}
