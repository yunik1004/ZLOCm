//! MIOpen RNNs: the descriptor, MIOpen's layout of the weights and biases in the flat parameter buffer
//! (`paramsOffsetCalculation` and `biasOffsetCalculation` of MIOpen's `rnn.cpp`, which torch reads through
//! `miopenGetRNNLayerParamOffset`), and the queries on it. `run` runs networks with MIOpen's own algorithm on that
//! layout. MIOpen orders an LSTM's gates input, forget, output, cell and a GRU's update, reset, new.

mod bwd;
mod fwd;
mod modular;
mod ms;
pub(crate) mod prim;
pub mod run;

/// The shape of a packed RNN call, in MIOpen's names (`ocl/rnnocl.cpp`): per-step batches `in_n` (not growing)
/// and their sum `batch_n`, the hidden-state descriptor's lengths `hy_d`, `hy_n`, `hy_h`, the directions `bi`, the
/// input width the weights hold `in_h` (0 in skip mode) and the input row stride `in_stride`.
pub struct Shape {
    pub in_n: Vec<usize>,
    pub batch_n: usize,
    pub hy_d: usize,
    pub hy_n: usize,
    pub hy_h: usize,
    pub bi: usize,
    pub in_h: usize,
    pub in_stride: usize,
    /// `workspaceScale` and `nHiddenTensorsPerLayer`.
    pub ws_scale: usize,
    pub n_hidden: usize,
    pub skip: bool,
    pub layers: usize,
    /// The dropout between layers, when its rate is not 0.
    pub dropout: Option<crate::dropout::Dropout>,
}

impl Shape {
    /// The reserve element where the dropout outputs start (`ocl/rnnocl.cpp:2943`): after the LSTM default layout's
    /// gates and cells, else after both halves of the reserve.
    pub fn drop_rsv_start(&self, r: &RnnDesc) -> usize {
        let h2 = self.layers * self.batch_n * self.hy_h * self.bi * self.ws_scale;
        if r.algo == zlocm_dnn_sys::miopenRNNAlgo_t::miopenRNNdefault && r.mode == miopenLSTM {
            h2 + self.layers * self.batch_n * self.hy_h * self.bi
        } else {
            2 * h2
        }
    }
}

use crate::entry::{BAD_PARM, R, Status, check, deref, status};
use crate::handle::handle;
use crate::object::{self, Kind};
use crate::tensor::{TensorDesc, tensor, tensor_mut, type_size};
use std::ffi::{c_int, c_void};
use zlocm_dnn_sys::miopenDataType_t::*;
use zlocm_dnn_sys::miopenRNNBiasMode_t::*;
use zlocm_dnn_sys::miopenRNNDirectionMode_t::*;
use zlocm_dnn_sys::miopenRNNInputMode_t::*;
use zlocm_dnn_sys::miopenRNNMode_t::*;
use zlocm_dnn_sys::miopenRNNPaddingMode_t::*;
use zlocm_dnn_sys::*;

/// A MIOpen RNN descriptor.
#[derive(Clone, Debug)]
pub struct RnnDesc {
    pub hsize: usize,
    pub layers: usize,
    pub mode: u32,
    pub input_mode: u32,
    pub dir: u32,
    pub bias: u32,
    pub algo: u32,
    pub dtype: u32,
    /// Weight matrices per layer and direction for the input (and as many for the hidden state): 1, 4 (LSTM) or 3
    /// (GRU); 0 until the descriptor is set.
    pub gates: usize,
    /// The dropout between layers (`miopenSetRNNDescriptor_V2`), null for none.
    pub dropout: miopenDropoutDescriptor_t,
    pub padding: u32,
}

impl Kind for RnnDesc {
    const TAG: u64 = 0x7a6c_6f63_6d72_6e6e;
}

impl Default for RnnDesc {
    fn default() -> Self {
        Self {
            hsize: 0,
            layers: 1,
            mode: miopenRNNTANH,
            input_mode: miopenRNNlinear,
            dir: miopenRNNunidirection,
            bias: miopenRNNNoBias,
            algo: 0,
            dtype: miopenFloat,
            gates: 0,
            dropout: std::ptr::null_mut(),
            padding: miopenRNNIONotPadded,
        }
    }
}

impl RnnDesc {
    /// MIOpen's `RNNDescriptor` constructor's checks.
    #[allow(clippy::too_many_arguments)]
    fn new(
        hsize: c_int,
        layers: c_int,
        mode: u32,
        input_mode: u32,
        dir: u32,
        bias: u32,
        algo: u32,
        dtype: u32,
        dropout: miopenDropoutDescriptor_t,
    ) -> R<Self> {
        check(hsize >= 0 && layers >= 0, "RNN hidden size and layers must not be negative")?;
        let gates = match mode {
            miopenRNNRELU | miopenRNNTANH => 1,
            miopenLSTM => 4,
            miopenGRU => 3,
            _ => return Err(BAD_PARM),
        };
        check(dir <= 1 && bias <= 1, "RNN direction or bias mode")?;
        check(dtype == miopenFloat || dtype == miopenHalf, "RNN data type must be float or half")?;
        Ok(Self {
            hsize: hsize as usize,
            layers: layers as usize,
            mode,
            input_mode,
            dir,
            bias,
            algo,
            dtype,
            gates,
            dropout,
            padding: miopenRNNIONotPadded,
        })
    }

    pub fn dirs(&self) -> usize {
        if self.dir == miopenRNNbidirection { 2 } else { 1 }
    }

    fn skip(&self) -> bool {
        self.input_mode == miopenRNNskip
    }

    fn type_size(&self) -> usize {
        type_size(self.dtype)
    }

    /// The input vector length the layout uses: 0 in skip mode.
    fn in_len(&self, input: usize) -> usize {
        if self.skip() { 0 } else { input }
    }

    /// The element offset of the matrix `id` of pseudo-layer `layer` (layer × directions + direction) in the
    /// parameter buffer, for inputs of `input` elements (`paramsOffsetCalculation`).
    pub fn param_offset(&self, input: usize, layer: usize, id: usize) -> usize {
        let (iv, h, n) = (self.in_len(input), self.hsize, self.gates);
        let mut j = 0;
        if self.dir != 0 {
            if layer > 1 {
                j += (iv * h + h * h) * n * 2;
                j += (h * h * 2 + h * h) * n * (layer / 2 - 1) * 2;
                if id >= n {
                    j += h * h * 2 * n * 2;
                    j += if layer % 2 == 1 { n * h * h } else { 0 };
                    j += h * h * (id - n);
                } else {
                    j += if layer % 2 == 1 { n * 2 * h * h } else { 0 };
                    j += 2 * h * h * id;
                }
            } else if id >= n {
                if !self.skip() {
                    j += iv * h * n * 2;
                }
                j += if layer == 1 { n * h * h } else { 0 };
                j += h * h * (id - n);
            } else {
                j += if layer == 1 { n * iv * h } else { 0 };
                j += iv * h * id;
            }
        } else if layer > 0 {
            j += (iv * h + h * h) * n;
            j += h * h * 2 * n * (layer - 1);
            j += h * h * id;
        } else if id >= n {
            if !self.skip() {
                j += iv * h * n;
            }
            j += h * h * (id - n);
        } else {
            j += iv * h * id;
        }
        j
    }

    /// The rows and columns of matrix `id` of pseudo-layer `layer` (`pTensorLengthsCalculation`).
    pub fn param_dims(&self, input: usize, layer: usize, id: usize) -> [usize; 2] {
        let (iv, h, n) = (self.in_len(input), self.hsize, self.gates);
        let first = if self.dir != 0 { layer <= 1 } else { layer < 1 };
        if id >= n {
            [h, h]
        } else if first {
            [h, iv]
        } else if self.dir != 0 {
            [h, 2 * h]
        } else {
            [h, h]
        }
    }

    /// Whether matrix `id` of pseudo-layer `layer` is the input matrix of the first layer in skip mode, which does
    /// not exist.
    fn skipped(&self, layer: usize, id: usize) -> bool {
        let first = if self.dir != 0 { layer <= 1 } else { layer < 1 };
        self.skip() && first && id < self.gates
    }

    /// The element offset of bias `id` of pseudo-layer `layer` from the first bias (`biasOffsetCalculation`).
    pub fn bias_offset(&self, layer: usize, id: usize) -> usize {
        if self.bias == miopenRNNNoBias {
            return 0;
        }
        let (h, n) = (self.hsize, self.gates);
        if self.dir != 0 {
            let mut j = h * 2 * n * (layer / 2) * 2;
            if id >= n {
                j += h * n;
            }
            j += if layer % 2 == 1 { n * h } else { 0 };
            j + h * id
        } else {
            h * 2 * n * layer + h * id
        }
    }

    /// The element offset of the first bias: past every matrix.
    pub fn bias_base(&self, input: usize) -> usize {
        self.param_offset(input, self.layers * self.dirs(), 0)
    }

    /// The bytes of the parameters for inputs of `input` elements (`GetParamsSize`).
    pub fn params_bytes(&self, input: usize) -> R<usize> {
        let mut iv = input;
        if self.skip() {
            check(input == self.hsize, "in skip mode the input size must be the hidden size")?;
            iv = 0;
        }
        let (bi, h, n) = (self.dirs(), self.hsize, self.gates);
        let mut sz = n * h * bi * (iv + h + self.layers.saturating_sub(1) * (bi + 1) * h);
        if self.bias == miopenRNNwithBias {
            sz += self.layers * 2 * n * h * bi;
        }
        Ok(self.type_size() * sz)
    }

    /// The bytes of matrix `id` of pseudo-layer `layer` (`GetLayerParamSize`).
    fn param_bytes(&self, input: usize, layer: usize, id: usize) -> usize {
        if self.skipped(layer, id) {
            return 0;
        }
        let [r, c] = self.param_dims(input, layer, id);
        self.type_size() * r * c
    }
}

/// The RNN descriptor `d`.
pub fn rnn<'a>(d: miopenRNNDescriptor_t) -> R<&'a RnnDesc> {
    object::get::<RnnDesc, _>(d)
}

/// Writes `v` to `o` when it is not null.
fn put<T>(o: Option<&mut T>, v: T) {
    if let Some(o) = o {
        *o = v;
    }
}

/// A layer or parameter id as an index: `miopenStatusBadParm` when negative or out of range.
fn index(v: c_int, limit: usize) -> R<usize> {
    check(v >= 0 && (v as usize) < limit, "RNN layer or parameter id out of range")?;
    Ok(v as usize)
}

/// The input vector length of the input descriptor `x` (its second length), checking its data type.
fn input_len(r: &RnnDesc, x: &TensorDesc) -> R<usize> {
    check(x.dtype == r.dtype, "data type mismatch between descriptors")?;
    check(x.lens.len() > 1, "the input descriptor needs two lengths")?;
    Ok(x.lens[1])
}

pub fn miopenCreateRNNDescriptor(d: Option<&mut miopenRNNDescriptor_t>) -> Status {
    status(object::create(d, RnnDesc::default()))
}

pub unsafe fn miopenDestroyRNNDescriptor(d: miopenRNNDescriptor_t) -> Status {
    status(object::destroy::<RnnDesc, _>(d))
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenSetRNNDescriptor(
    d: miopenRNNDescriptor_t,
    hsize: c_int,
    layers: c_int,
    input_mode: miopenRNNInputMode_t::Type,
    dir: miopenRNNDirectionMode_t::Type,
    mode: miopenRNNMode_t::Type,
    bias: miopenRNNBiasMode_t::Type,
    algo: miopenRNNAlgo_t::Type,
    dtype: miopenDataType_t::Type,
) -> Status {
    status((|| {
        let new = RnnDesc::new(hsize, layers, mode, input_mode, dir, bias, algo, dtype, std::ptr::null_mut())?;
        *object::get_mut::<RnnDesc, _>(d)? = new;
        Ok(())
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenSetRNNDescriptor_V2(
    d: miopenRNNDescriptor_t,
    hsize: c_int,
    layers: c_int,
    dropout: miopenDropoutDescriptor_t,
    input_mode: miopenRNNInputMode_t::Type,
    dir: miopenRNNDirectionMode_t::Type,
    mode: miopenRNNMode_t::Type,
    bias: miopenRNNBiasMode_t::Type,
    algo: miopenRNNAlgo_t::Type,
    dtype: miopenDataType_t::Type,
) -> Status {
    status((|| {
        let new = RnnDesc::new(hsize, layers, mode, input_mode, dir, bias, algo, dtype, dropout)?;
        *object::get_mut::<RnnDesc, _>(d)? = new;
        Ok(())
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenGetRNNDescriptor(
    d: miopenRNNDescriptor_t,
    mode: Option<&mut miopenRNNMode_t::Type>,
    algo: Option<&mut miopenRNNAlgo_t::Type>,
    input_mode: Option<&mut miopenRNNInputMode_t::Type>,
    dir: Option<&mut miopenRNNDirectionMode_t::Type>,
    bias: Option<&mut miopenRNNBiasMode_t::Type>,
    hsize: Option<&mut c_int>,
    layers: Option<&mut c_int>,
) -> Status {
    status((|| {
        let r = rnn(d)?;
        put(mode, r.mode);
        put(algo, r.algo);
        put(input_mode, r.input_mode);
        put(layers, r.layers as c_int);
        put(bias, r.bias);
        put(dir, r.dir);
        put(hsize, r.hsize as c_int);
        Ok(())
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenGetRNNDescriptor_V2(
    d: miopenRNNDescriptor_t,
    hsize: Option<&mut c_int>,
    layers: Option<&mut c_int>,
    dropout: Option<&mut miopenDropoutDescriptor_t>,
    input_mode: Option<&mut miopenRNNInputMode_t::Type>,
    dir: Option<&mut miopenRNNDirectionMode_t::Type>,
    mode: Option<&mut miopenRNNMode_t::Type>,
    bias: Option<&mut miopenRNNBiasMode_t::Type>,
    algo: Option<&mut miopenRNNAlgo_t::Type>,
    dtype: Option<&mut miopenDataType_t::Type>,
) -> Status {
    status((|| {
        let r = rnn(d)?;
        put(mode, r.mode);
        put(algo, r.algo);
        put(input_mode, r.input_mode);
        put(layers, r.layers as c_int);
        put(bias, r.bias);
        put(dir, r.dir);
        put(hsize, r.hsize as c_int);
        put(dropout, r.dropout);
        put(dtype, r.dtype);
        Ok(())
    })())
}

pub unsafe fn miopenSetRNNPaddingMode(d: miopenRNNDescriptor_t, padding: miopenRNNPaddingMode_t::Type) -> Status {
    status((|| {
        check(padding == miopenRNNIOWithPadding || padding == miopenRNNIONotPadded, "RNN padding mode")?;
        object::get_mut::<RnnDesc, _>(d)?.padding = padding;
        Ok(())
    })())
}

pub unsafe fn miopenGetRNNPaddingMode(
    d: miopenRNNDescriptor_t,
    padding: Option<&mut miopenRNNPaddingMode_t::Type>,
) -> Status {
    status((|| {
        *deref(padding)? = rnn(d)?.padding;
        Ok(())
    })())
}

pub unsafe fn miopenGetRNNParamsSize(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    x: miopenTensorDescriptor_t,
    bytes: Option<&mut usize>,
    dtype: miopenDataType_t::Type,
) -> Status {
    status((|| {
        handle(h)?;
        let r = rnn(d)?;
        let x = tensor(x)?;
        check(x.dtype == r.dtype && dtype == r.dtype, "data type mismatch")?;
        *deref(bytes)? = r.params_bytes(input_len(r, x)?)?;
        Ok(())
    })())
}

pub unsafe fn miopenGetRNNParamsDescriptor(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    x: miopenTensorDescriptor_t,
    w: miopenTensorDescriptor_t,
    dtype: miopenDataType_t::Type,
) -> Status {
    status((|| {
        handle(h)?;
        let r = rnn(d)?;
        check(dtype == r.dtype, "data type mismatch")?;
        let x = tensor(x)?;
        check(x.lens.len() > 1, "the input descriptor needs two lengths")?;
        let iv = r.in_len(x.lens[1]);
        let bi = r.dirs();
        let mut rows = iv + (r.layers.saturating_sub(1) * (bi + 1) + 1) * r.hsize;
        if r.bias == miopenRNNwithBias {
            rows += r.layers * 2;
        }
        let lens = [rows, bi * r.hsize * r.gates];
        *tensor_mut(w)? = TensorDesc::packed(dtype, &lens)?;
        Ok(())
    })())
}

/// The per-step descriptors `x[0..seq_len]`.
unsafe fn steps<'a>(x: *const miopenTensorDescriptor_t, seq_len: c_int) -> R<Vec<&'a TensorDesc>> {
    check(seq_len > 0, "sequence length must be positive")?;
    // SAFETY: `seq_len` descriptors (the API's contract).
    unsafe { crate::tensor::slice(x, seq_len) }?.iter().map(|&d| tensor(d)).collect()
}

pub unsafe fn miopenGetRNNInputTensorSize(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    seq_len: c_int,
    x: *mut miopenTensorDescriptor_t,
    bytes: Option<&mut usize>,
) -> Status {
    status((|| {
        handle(h)?;
        let r = rnn(d)?;
        // SAFETY: the caller's.
        let x = unsafe { steps(x, seq_len) }?;
        check(x[0].dtype == r.dtype && x[0].lens.len() > 1, "data type mismatch between descriptors")?;
        let sum: usize = if r.padding == miopenRNNIONotPadded {
            x.iter().map(|t| t.lens[0]).sum()
        } else {
            seq_len as usize * x[0].lens[0]
        };
        *deref(bytes)? = sum * x[0].lens[1] * r.type_size();
        Ok(())
    })())
}

pub unsafe fn miopenGetRNNHiddenTensorSize(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    seq_len: c_int,
    x: *mut miopenTensorDescriptor_t,
    bytes: Option<&mut usize>,
) -> Status {
    status((|| {
        handle(h)?;
        let r = rnn(d)?;
        // SAFETY: the caller's.
        let x = unsafe { steps(x, seq_len) }?;
        check(x[0].dtype == r.dtype, "data type mismatch between descriptors")?;
        *deref(bytes)? = x[0].lens[0] * r.hsize * r.layers * r.type_size() * r.dirs();
        Ok(())
    })())
}

pub unsafe fn miopenGetRNNLayerParamSize(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    layer: c_int,
    x: miopenTensorDescriptor_t,
    id: c_int,
    bytes: Option<&mut usize>,
) -> Status {
    status((|| {
        handle(h)?;
        let r = rnn(d)?;
        let iv = input_len(r, tensor(x)?)?;
        let (layer, id) = (index(layer, r.layers * r.dirs())?, index(id, 2 * r.gates)?);
        *deref(bytes)? = r.param_bytes(iv, layer, id);
        Ok(())
    })())
}

pub unsafe fn miopenGetRNNLayerBiasSize(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    _layer: c_int,
    _id: c_int,
    bytes: Option<&mut usize>,
) -> Status {
    status((|| {
        handle(h)?;
        let r = rnn(d)?;
        *deref(bytes)? = r.type_size() * r.hsize;
        Ok(())
    })())
}

/// Checks a matrix id of the first layer in skip mode, which has no input matrices.
fn check_not_skipped(r: &RnnDesc, layer: usize, id: usize) -> R {
    check(!r.skipped(layer, id), "parameter of input layer is null in input skip mode")
}

pub unsafe fn miopenGetRNNLayerParamOffset(
    d: miopenRNNDescriptor_t,
    layer: c_int,
    x: miopenTensorDescriptor_t,
    id: c_int,
    param: miopenTensorDescriptor_t,
    offset: *mut usize,
) -> Status {
    status((|| {
        let r = rnn(d)?;
        let iv = tensor(x)?.lens.get(1).copied().ok_or(BAD_PARM)?;
        let (layer, id) = (index(layer, r.layers * r.dirs())?, index(id, 2 * r.gates)?);
        check_not_skipped(r, layer, id)?;
        *tensor_mut(param)? = TensorDesc::packed(r.dtype, &r.param_dims(iv, layer, id))?;
        // SAFETY: null or one value (the API's contract).
        if let Some(o) = unsafe { offset.as_mut() } {
            *o = r.param_offset(iv, layer, id);
        }
        Ok(())
    })())
}

pub unsafe fn miopenGetRNNLayerBiasOffset(
    d: miopenRNNDescriptor_t,
    layer: c_int,
    x: miopenTensorDescriptor_t,
    id: c_int,
    bias: miopenTensorDescriptor_t,
    offset: *mut usize,
) -> Status {
    status((|| {
        let r = rnn(d)?;
        let iv = tensor(x)?.lens.get(1).copied().ok_or(BAD_PARM)?;
        if r.bias == miopenRNNNoBias {
            return Ok(());
        }
        let (layer, id) = (index(layer, r.layers * r.dirs())?, index(id, 2 * r.gates)?);
        *tensor_mut(bias)? = TensorDesc::packed(r.dtype, &[r.hsize])?;
        // SAFETY: null or one value (the API's contract).
        if let Some(o) = unsafe { offset.as_mut() } {
            *o = r.bias_base(iv) + r.bias_offset(layer, id);
        }
        Ok(())
    })())
}

/// Copies between a parameter in the buffer `w` (at element `offset`, laid out by `in_w`) and the user's tensor
/// `user` (laid out by its descriptor), in the direction `to_w` says.
fn copy_param(h: miopenHandle_t, in_w: &TensorDesc, w: u64, offset: usize, user: &TensorDesc, p: u64, to_w: bool) -> R {
    let h = handle(h)?;
    check(in_w.lens == user.lens && in_w.dtype == user.dtype, "mismatch between descriptors")?;
    check(w != 0 && p != 0, "null parameter data")?;
    let w = w + (offset * type_size(in_w.dtype)) as u64;
    h.timed(|h| {
        if to_w {
            crate::kernels::copy_scaled(h, user, p, in_w, w, 1.0, 0.0)
        } else {
            crate::kernels::copy_scaled(h, in_w, w, user, p, 1.0, 0.0)
        }
    })
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenGetRNNLayerParam(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    layer: c_int,
    x: miopenTensorDescriptor_t,
    _w_desc: miopenTensorDescriptor_t,
    w: *const c_void,
    id: c_int,
    param_desc: miopenTensorDescriptor_t,
    param: *mut c_void,
) -> Status {
    status((|| {
        let r = rnn(d)?;
        let iv = tensor(x)?.lens.get(1).copied().ok_or(BAD_PARM)?;
        let (layer, id) = (index(layer, r.layers * r.dirs())?, index(id, 2 * r.gates)?);
        check_not_skipped(r, layer, id)?;
        let desc = TensorDesc::packed(r.dtype, &r.param_dims(iv, layer, id))?;
        *tensor_mut(param_desc)? = desc.clone();
        if param.is_null() {
            return Ok(());
        }
        copy_param(h, &desc, w as u64, r.param_offset(iv, layer, id), &desc, param as u64, false)
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenSetRNNLayerParam(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    layer: c_int,
    x: miopenTensorDescriptor_t,
    _w_desc: miopenTensorDescriptor_t,
    w: *mut c_void,
    id: c_int,
    param_desc: miopenTensorDescriptor_t,
    param: *const c_void,
) -> Status {
    status((|| {
        let r = rnn(d)?;
        let iv = tensor(x)?.lens.get(1).copied().ok_or(BAD_PARM)?;
        let (layer, id) = (index(layer, r.layers * r.dirs())?, index(id, 2 * r.gates)?);
        check_not_skipped(r, layer, id)?;
        check(!param.is_null(), "param data cannot be null")?;
        let user = tensor(param_desc)?;
        check(user.lens.len() == 2, "a parameter has two lengths")?;
        // MIOpen writes the parameter with strides (1, rows) (`SetLayerParam`): transposed against the row-major
        // matrix `miopenGetRNNLayerParam` reads.
        let in_w = TensorDesc::make(r.dtype, None, user.lens.clone(), Some(vec![1, user.lens[0]]))?;
        copy_param(h, &in_w, w as u64, r.param_offset(iv, layer, id), user, param as u64, true)
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenGetRNNLayerBias(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    layer: c_int,
    x: miopenTensorDescriptor_t,
    _w_desc: miopenTensorDescriptor_t,
    w: *const c_void,
    id: c_int,
    bias_desc: miopenTensorDescriptor_t,
    bias: *mut c_void,
) -> Status {
    status((|| {
        let r = rnn(d)?;
        if r.bias == miopenRNNNoBias {
            return Ok(());
        }
        let iv = tensor(x)?.lens.get(1).copied().ok_or(BAD_PARM)?;
        let (layer, id) = (index(layer, r.layers * r.dirs())?, index(id, 2 * r.gates)?);
        let desc = TensorDesc::packed(r.dtype, &[r.hsize])?;
        *tensor_mut(bias_desc)? = desc.clone();
        if bias.is_null() {
            return Ok(());
        }
        copy_param(h, &desc, w as u64, r.bias_base(iv) + r.bias_offset(layer, id), &desc, bias as u64, false)
    })())
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn miopenSetRNNLayerBias(
    h: miopenHandle_t,
    d: miopenRNNDescriptor_t,
    layer: c_int,
    x: miopenTensorDescriptor_t,
    _w_desc: miopenTensorDescriptor_t,
    w: *mut c_void,
    id: c_int,
    bias_desc: miopenTensorDescriptor_t,
    bias: *const c_void,
) -> Status {
    status((|| {
        let r = rnn(d)?;
        if r.bias == miopenRNNNoBias {
            return Ok(());
        }
        check(!bias.is_null(), "bias data cannot be null")?;
        let iv = tensor(x)?.lens.get(1).copied().ok_or(BAD_PARM)?;
        let (layer, id) = (index(layer, r.layers * r.dirs())?, index(id, 2 * r.gates)?);
        let user = tensor(bias_desc)?;
        let in_w = TensorDesc::make(r.dtype, None, user.lens.clone(), Some(vec![1; user.lens.len()]))?;
        copy_param(h, &in_w, w as u64, r.bias_base(iv) + r.bias_offset(layer, id), user, bias as u64, true)
    })())
}
