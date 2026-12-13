//! zlocm-dnn (`cxx_api`, `object`): MIOpen's C++ `TensorDescriptor` made in the program's own memory, as
//! MIOpenDriver makes it, taken by the C API as MIOpen's handle: its lengths, strides and type read back, the object
//! changed in place seen by the next call, and an operation run on it (`miopenScaleTensor`, against a CPU
//! reference); a pointer zlocm made of another kind still refused. Fails without a CUDA device.

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dnn.rs"]
mod dnn;
#[path = "common/num.rs"]
mod num;

use dnn::*;
use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_dnn::*;

/// `std::vector<std::size_t>` as libstdc++ lays it out: begin, end, end of capacity.
#[repr(C)]
struct StdVec {
    begin: *const usize,
    end: *const usize,
    cap: *const usize,
}

impl StdVec {
    fn of(v: &[usize]) -> Self {
        let r = v.as_ptr_range();
        StdVec { begin: r.start, end: r.end, cap: r.end }
    }
}

unsafe extern "C" {
    /// `miopen::TensorDescriptor::TensorDescriptor(miopenDataType_t, miopenTensorLayout_t,
    /// const std::vector<std::size_t>&)`.
    #[link_name = "_ZN6miopen16TensorDescriptorC1E16miopenDataType_t20miopenTensorLayout_tRKSt6vectorImSaImEE"]
    fn tensor_ctor(this: *mut c_void, t: u32, layout: u32, lens: *const StdVec);
}

/// A `TensorDescriptor` (160 bytes) in the program's memory, never destroyed (its vectors stay allocated).
fn cxx_tensor(lens: &[usize]) -> Box<[u64; 20]> {
    let mut b = Box::new([0u64; 20]);
    let v = StdVec::of(lens);
    unsafe {
        tensor_ctor(b.as_mut_ptr().cast(), miopenDataType_t::miopenFloat, miopenTensorLayout_t::miopenTensorNCHW, &v)
    };
    b
}

fn read_back(d: miopenTensorDescriptor_t) -> (u32, Vec<i32>, Vec<i32>) {
    let mut n = 0;
    ok(unsafe { miopenGetTensorDescriptorSize(d, &mut n) });
    let (mut t, mut l, mut s) = (0, vec![0; n as usize], vec![0; n as usize]);
    ok(unsafe { miopenGetTensorDescriptor(d, &mut t, l.as_mut_ptr(), s.as_mut_ptr()) });
    (t, l, s)
}

#[test]
fn program_made_tensor_descriptors() {
    let Some(h) = handle() else { return };
    let mut obj = cxx_tensor(&[2, 3, 4, 5]);
    let d: miopenTensorDescriptor_t = obj.as_mut_ptr().cast();
    assert_eq!(read_back(d), (miopenDataType_t::miopenFloat, vec![2, 3, 4, 5], vec![60, 20, 5, 1]));
    let mut bytes = 0;
    ok(unsafe { miopenGetTensorNumBytes(d, &mut bytes) });
    assert_eq!(bytes, 120 * 4);

    // Constructed again in place with other lengths: the next call sees them.
    let lens = [1usize, 2, 3, 4];
    unsafe {
        tensor_ctor(
            obj.as_mut_ptr().cast(),
            miopenDataType_t::miopenFloat,
            miopenTensorLayout_t::miopenTensorNCHW,
            &StdVec::of(&lens),
        )
    };
    assert_eq!(read_back(d), (miopenDataType_t::miopenFloat, vec![1, 2, 3, 4], vec![24, 12, 4, 1]));

    // An operation on it.
    let x: Vec<f32> = (0..24).map(|i| i as f32 - 7.5).collect();
    let p = dev(&x);
    let alpha = 2.5f32;
    ok(unsafe { miopenScaleTensor(h, d, p, (&raw const alpha).cast()) });
    let want: Vec<f32> = x.iter().map(|v| v * alpha).collect();
    assert_eq!(peek::<f32>(p, 24), want);
    free(p);

    // A convolution descriptor zlocm made is not a tensor descriptor.
    let mut c = null_mut();
    ok(unsafe { miopenCreateConvolutionDescriptor(&mut c) });
    let mut n = 0;
    assert_eq!(unsafe { miopenGetTensorDescriptorSize(c.cast(), &mut n) }, miopenStatus_t::miopenStatusBadParm);
    ok(unsafe { miopenDestroyConvolutionDescriptor(c) });
}
