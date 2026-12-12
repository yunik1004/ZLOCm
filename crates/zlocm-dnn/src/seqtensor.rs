//! MIOpen sequence tensor descriptors (`miopenSeqTensorDescriptor_t`), as the RNN API sets them: a data type, one of
//! the three base layouts, the batch, the longest sequence, the vector length, each sequence's length and an optional
//! padding marker (one element's bytes).

use crate::entry::{R, Status, check, deref, status};
use crate::object::{self, Kind};
use crate::tensor::type_size;
use std::ffi::{c_int, c_void};
use zlocm_dnn_sys::miopenRNNBaseLayout_t::*;
use zlocm_dnn_sys::*;

/// A MIOpen sequence tensor descriptor.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SeqTensorDesc {
    pub dtype: u32,
    /// `miopenRNNBaseLayout_t`; `miopenRNNDataUnknownLayout` until set.
    pub layout: u32,
    pub max_seq: usize,
    pub batch: usize,
    pub vector: usize,
    /// The length of each of the `batch` sequences.
    pub seq_lens: Vec<i32>,
    /// One element's bytes written into the padding of outputs; empty for none.
    pub padding: Vec<u8>,
}

impl Kind for SeqTensorDesc {
    const TAG: u64 = 0x7a6c_6f63_6d73_6571;
}

/// The sequence tensor descriptor `d`.
pub fn seq_tensor<'a>(d: miopenSeqTensorDescriptor_t) -> R<&'a SeqTensorDesc> {
    object::get::<SeqTensorDesc, _>(d)
}

pub fn miopenCreateSeqTensorDescriptor(d: Option<&mut miopenSeqTensorDescriptor_t>) -> Status {
    status(object::create(d, SeqTensorDesc { dtype: miopenDataType_t::miopenFloat, ..Default::default() }))
}

pub unsafe fn miopenDestroySeqTensorDescriptor(d: miopenSeqTensorDescriptor_t) -> Status {
    status(object::destroy::<SeqTensorDesc, _>(d))
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenSetRNNDataSeqTensorDescriptor(
    d: miopenSeqTensorDescriptor_t,
    dtype: miopenDataType_t::Type,
    layout: miopenRNNBaseLayout_t::Type,
    max_seq: c_int,
    batch: c_int,
    vector: c_int,
    seq_lens: *const c_int,
    padding: *mut c_void,
) -> Status {
    status((|| {
        let t = object::get_mut::<SeqTensorDesc, _>(d)?;
        check(
            matches!(
                layout,
                miopenRNNDataSeqMajorNotPadded | miopenRNNDataSeqMajorPadded | miopenRNNDataBatchMajorPadded
            ),
            "unknown RNN base layout",
        )?;
        check(max_seq >= 0 && batch >= 0 && vector >= 0, "negative sequence tensor length")?;
        // SAFETY: `batch` lengths (the API's contract).
        let lens = unsafe { crate::tensor::slice(seq_lens, batch) }?;
        check(lens.iter().all(|&l| l >= 0 && l <= max_seq), "sequence length out of range")?;
        let padding = if padding.is_null() {
            Vec::new()
        } else {
            // SAFETY: one element of the data type.
            unsafe { std::slice::from_raw_parts(padding.cast::<u8>(), type_size(dtype)) }.to_vec()
        };
        *t = SeqTensorDesc {
            dtype,
            layout,
            max_seq: max_seq as usize,
            batch: batch as usize,
            vector: vector as usize,
            seq_lens: lens.to_vec(),
            padding,
        };
        Ok(())
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenGetRNNDataSeqTensorDescriptor(
    d: miopenSeqTensorDescriptor_t,
    dtype: Option<&mut miopenDataType_t::Type>,
    layout: Option<&mut miopenRNNBaseLayout_t::Type>,
    max_seq: Option<&mut c_int>,
    batch: Option<&mut c_int>,
    vector: Option<&mut c_int>,
    limit: c_int,
    seq_lens: *mut c_int,
    padding: *mut c_void,
) -> Status {
    status((|| {
        let t = seq_tensor(d)?;
        *deref(dtype)? = t.dtype;
        *deref(layout)? = t.layout;
        *deref(batch)? = t.batch as c_int;
        *deref(max_seq)? = t.max_seq as c_int;
        *deref(vector)? = t.vector as c_int;
        if !seq_lens.is_null() {
            let n = (limit.max(0) as usize).min(t.seq_lens.len());
            // SAFETY: room for `limit` lengths (the API's contract).
            unsafe { std::ptr::copy_nonoverlapping(t.seq_lens.as_ptr(), seq_lens, n) };
        }
        if !padding.is_null() && !t.padding.is_empty() {
            // SAFETY: room for one element (the API's contract).
            unsafe { std::ptr::copy_nonoverlapping(t.padding.as_ptr(), padding.cast::<u8>(), t.padding.len()) };
        }
        Ok(())
    })())
}
