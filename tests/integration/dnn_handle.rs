//! zlocm-dnn (`handle`): MIOpen's handles, version, error strings and tensor descriptors through the library's C
//! functions. Returns early, passing, without a CUDA device or cuDNN.

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dnn.rs"]
mod dnn;
#[path = "common/num.rs"]
mod num;

use dnn::*;
use std::ffi::{CStr, c_void};
use zlocm_dnn::*;

#[test]
fn version_and_error_strings() {
    let (mut a, mut b, mut c) = (0, 0, 0);
    ok(unsafe { miopenGetVersion(&mut a, &mut b, &mut c) });
    assert_eq!((a, b, c), (3, 5, 1));
    let s = unsafe { CStr::from_ptr(miopenGetErrorString(3)) };
    assert_eq!(s.to_str().unwrap(), "miopenStatusBadParm");
    let s = unsafe { CStr::from_ptr(miopenGetErrorString(99)) };
    assert_eq!(s.to_str().unwrap(), "Unknown error status");
}

#[test]
fn tensor_descriptors() {
    use miopenDataType_t::*;
    let d = tensor(miopenHalf, &[2, 3, 4, 5]);
    let (mut t, mut n, mut c, mut h, mut w) = (0, 0, 0, 0, 0);
    let (mut ns, mut cs, mut hs, mut ws) = (0, 0, 0, 0);
    ok(unsafe {
        miopenGet4dTensorDescriptor(d, &mut t, &mut n, &mut c, &mut h, &mut w, &mut ns, &mut cs, &mut hs, &mut ws)
    });
    assert_eq!((t, n, c, h, w, ns, cs, hs, ws), (miopenHalf, 2, 3, 4, 5, 60, 20, 5, 1));
    let mut bytes = 0;
    ok(unsafe { miopenGetTensorNumBytes(d, &mut bytes) });
    assert_eq!(bytes, 240);
    // NHWC by layout: lengths in NCHW order, strides of NHWC storage.
    let lens = [2, 3, 4, 5];
    ok(unsafe {
        miopenSetNdTensorDescriptorWithLayout(d, miopenFloat, miopenTensorLayout_t::miopenTensorNHWC, lens.as_ptr(), 4)
    });
    let (mut dims, mut strides) = ([0i32; 4], [0i32; 4]);
    let mut size = 0;
    ok(unsafe { miopenGetTensorDescriptorSize(d, &mut size) });
    assert_eq!(size, 4);
    ok(unsafe { miopenGetTensorDescriptor(d, &mut t, dims.as_mut_ptr(), strides.as_mut_ptr()) });
    assert_eq!((t, dims, strides), (miopenFloat, [2, 3, 4, 5], [60, 1, 15, 3]));
    // Explicit strides with a gap.
    ok(unsafe { miopenSet4dTensorDescriptorEx(d, miopenFloat, 1, 2, 3, 4, 100, 30, 8, 1) });
    ok(unsafe { miopenGetTensorNumBytes(d, &mut bytes) });
    assert_eq!(bytes, 4 * (30 + 2 * 8 + 3 + 1));
    // size_t lengths, no strides.
    let l2 = [7usize, 9];
    ok(unsafe { miopenSetTensorDescriptorV2(d, miopenBFloat16, 2, l2.as_ptr(), std::ptr::null()) });
    ok(unsafe { miopenGetTensorDescriptor(d, &mut t, dims.as_mut_ptr(), strides.as_mut_ptr()) });
    assert_eq!((t, &dims[..2], &strides[..2]), (miopenBFloat16, &[7, 9][..], &[9, 1][..]));
    // Cast type: the data type until set.
    let mut cast = 0;
    ok(unsafe { miopenGetTensorCastType(d, &mut cast) });
    assert_eq!(cast, miopenBFloat16);
    ok(unsafe { miopenSetTensorCastType(d, miopenFloat8_fnuz) });
    ok(unsafe { miopenGetTensorCastType(d, &mut cast) });
    assert_eq!(cast, miopenFloat8_fnuz);
    // Refusals: zero length, a null descriptor.
    let bad = [2, 0];
    assert_eq!(unsafe { miopenSetTensorDescriptor(d, miopenFloat, 2, bad.as_ptr(), std::ptr::null()) }, 3);
    assert_eq!(unsafe { miopenGetTensorNumBytes(std::ptr::null_mut(), &mut bytes) }, 3);
    ok(unsafe { miopenDestroyTensorDescriptor(d) });
}

#[test]
fn handles_streams_allocator_and_profiling() {
    let Some(h) = handle() else { return };
    let mut s = std::ptr::null_mut();
    ok(unsafe { miopenGetStream(h, &mut s) });
    assert!(s.is_null(), "the null stream by default");
    let mut stream = std::ptr::null_mut();
    unsafe { (zlocm_cuda::driver().unwrap().cuStreamCreate)(&mut stream, 0) };
    ok(unsafe { miopenSetStream(h, stream.cast()) });
    ok(unsafe { miopenGetStream(h, &mut s) });
    assert_eq!(s.cast(), stream);
    let mut h2 = std::ptr::null_mut();
    ok(unsafe { miopenCreateWithStream(&mut h2, stream.cast()) });
    ok(unsafe { miopenGetStream(h2, &mut s) });
    assert_eq!(s.cast(), stream);
    unsafe extern "C" fn alloc(ctx: *mut c_void, bytes: usize) -> *mut c_void {
        unsafe { *(ctx as *mut usize) += 1 };
        cuda::upload(&vec![0u8; bytes]) as *mut c_void
    }
    unsafe extern "C" fn dealloc(_: *mut c_void, p: *mut c_void) {
        cuda::free(p as u64);
    }
    let mut count = 0usize;
    ok(unsafe { miopenSetAllocator(h2, Some(alloc), Some(dealloc), (&mut count as *mut usize).cast()) });
    ok(unsafe { miopenEnableProfiling(h2, true) });
    let mut t = -1.0;
    ok(unsafe { miopenGetKernelTime(h2, &mut t) });
    assert_eq!(t, 0.0);
    ok(unsafe { miopenDestroy(h2) });
    ok(unsafe { miopenDestroy(h) });
    assert_eq!(unsafe { miopenDestroy(std::ptr::null_mut()) }, 3);
}
