//! The operations MIOpen's legacy RNN code is written in, on buffers addressed as MIOpen does (a base address and
//! an element offset): GEMMs (`CallGemm` on rocBLAS), `OpTensor`, `CopyTensor`, `SetTensor`, activation
//! forward and backward on 2D tensors of a row stride, and the LSTM hidden-state update kernels
//! (`kernels/rnn.cu`).

use crate::entry::R;
use crate::handle::Handle;
use crate::kernels::launch;
use crate::rocblas::{self, Backend, Call, GemmDescriptor, GemmError};
use zlocm_dnn_sys::miopenDataType_t;
use zlocm_dnn_sys::miopenStatus_t::miopenStatusNotImplemented;
use zlocm_kernels::{Kernels, Shape, args};

pub(crate) static RNN: Kernels = Kernels::new(include_bytes!(concat!(env!("OUT_DIR"), "/rnn.fatbin")));

/// `Mat` of `kernels/rnn.cu`: a matrix's first element and row stride in elements.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Mat {
    p: u64,
    rs: i64,
}

/// The kinds of `Op2d` of `kernels/rnn.cu`.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Add = 0,
    Mul = 1,
    Copy = 2,
    Sigmoid = 3,
    Tanh = 4,
    Relu = 5,
    Fill = 6,
}

#[repr(C)]
struct Op2d {
    a: Mat,
    b: Mat,
    c: Mat,
    rows: i64,
    cols: i64,
    kind: i32,
    alpha0: f32,
    alpha1: f32,
    beta: f32,
}

#[repr(C)]
struct ActBwd {
    y: Mat,
    dy: Mat,
    x: Mat,
    dx: Mat,
    rows: i64,
    cols: i64,
    kind: i32,
}

#[repr(C)]
struct Squash {
    a: Mat,
    b: Mat,
    c: Mat,
    rows: i64,
    cols: i64,
    alpha0: f32,
    alpha1: f32,
    beta: f32,
}

/// `LstmFwd` of `kernels/rnn.cu`: `LSTMFwdHidUpdate`'s arguments (element offsets).
#[repr(C)]
#[derive(Default)]
pub struct LstmFwd {
    pub cx: u64,
    pub rs: u64,
    pub hy_h: i64,
    pub hy_stride: i64,
    pub cx_offset: i64,
    pub i_offset: i64,
    pub f_offset: i64,
    pub o_offset: i64,
    pub c_offset: i64,
    pub cell_offset: i64,
    pub cell_offset_pre: i64,
    pub activ_cell_offset: i64,
    pub hidden_offset: i64,
    pub use_cx: i32,
    pub is_seq_begin: i32,
    pub direction: i32,
    pub cur_batch: i32,
    pub use_batch: i32,
    pub inference: i32,
}

/// `LstmBwd` of `kernels/rnn.cu`: `LSTMBwdHidUpdate`'s arguments (element offsets).
#[repr(C)]
#[derive(Default)]
pub struct LstmBwd {
    pub cx: u64,
    pub dcy: u64,
    pub rs: u64,
    pub ws: u64,
    pub hy_h: i64,
    pub hy_stride: i64,
    pub cx_offset: i64,
    pub dcy_offset: i64,
    pub i_offset: i64,
    pub f_offset: i64,
    pub o_offset: i64,
    pub c_offset: i64,
    pub activ_cell_offset: i64,
    pub cell_offset_pre: i64,
    pub di_offset: i64,
    pub df_offset: i64,
    pub do_offset: i64,
    pub dc_offset: i64,
    pub dcell_offset: i64,
    pub dcell_offset_pre: i64,
    pub dhidden_offset: i64,
    pub f_offset_pre: i64,
    pub use_cx: i32,
    pub use_dcy: i32,
    pub is_seq_begin: i32,
    pub is_seq_end: i32,
    pub direction: i32,
    pub cur_batch: i32,
    pub use_batch: i32,
    pub use_batch2: i32,
}

/// The most threads one launch starts; the kernels loop over the rest.
const MAX_THREADS: u64 = 1 << 22;

/// A call's device: the handle, the element type, and the MIOpen function whose GEMM statuses the call logs.
pub struct Dev<'a> {
    pub h: &'a mut Handle,
    pub half: bool,
    /// The function MIOpen's `MIOPEN_LOG_E` names for a GEMM status `CallGemm` returns: the packed body's
    /// (`RNNForwardInferencePacked`, `RNNForwardTrainingPackedTensors`, `RNNBackwardDataPackedTensors`) or
    /// `checkGemmStatusAndLog` (the backward weights).
    pub func: &'static str,
}

impl<'a> Dev<'a> {
    pub fn new(h: &'a mut Handle, half: bool, func: &'static str) -> R<Self> {
        h.rocblas()?;
        Ok(Self { h, half, func })
    }

    /// MIOpen's handling of a `CallGemm` status in the RNN code (`checkGemmStatusAndLog`, `ocl/rnnocl.cpp:74-87`, and
    /// its inline copies): a returned status (no backend, `miopenStatusNotImplemented`) is logged as an error from
    /// `func` and the call goes on; an exception `CallGemm` throws ends it with its status.
    pub fn gemm_status(r: Result<(), GemmError>, func: &str) -> R {
        match r {
            Ok(()) => Ok(()),
            Err(e) if e.status == miopenStatusNotImplemented => {
                crate::log::at(crate::env::level::ERROR, func, "GEMM not implemented");
                Ok(())
            }
            Err(e) => Err(e.status),
        }
    }

    /// `rocblas_sgemv` on the handle's rocBLAS handle, no transpose: `y = A x + y` for column-major A of `m` rows
    /// and `n` columns at `a` with leading dimension `lda`, unit strides; its status unchecked, as MIOpen's.
    pub fn sgemv(&self, (m, n): (usize, usize), (a, lda): (u64, usize), x: u64, y: u64) -> R {
        let f = rocblas::fns()?;
        let rb = self.h.rocblas()?;
        let (alpha, beta) = (1f32, 1f32);
        let none = zlocm_rocblas_sys::rocblas_operation_::rocblas_operation_none as std::ffi::c_int;
        // SAFETY: the RNN's workspace and weight gradient, as the caller addresses them.
        unsafe {
            (f.sgemv)(
                rb,
                none,
                m as i32,
                n as i32,
                &alpha,
                a as *const f32,
                lda as i32,
                x as *const f32,
                1,
                &beta,
                y as *mut f32,
                1,
            )
        };
        Ok(())
    }

    /// Bytes of an element.
    pub fn ts(&self) -> usize {
        if self.half { 2 } else { 4 }
    }

    /// The address of element `off` of the buffer at `base`.
    pub fn at(&self, base: u64, off: usize) -> u64 {
        base + (off * self.ts()) as u64
    }

    /// The matrix at element `off` of `base` with row stride `rs`.
    pub fn mat(&self, base: u64, off: usize, rs: usize) -> Mat {
        Mat { p: self.at(base, off), rs: rs as i64 }
    }

    fn name(&self, k: &str) -> String {
        format!("{k}_{}", if self.half { "f16" } else { "f32" })
    }

    /// `CallGemm` on rocBLAS with the `GemmDescriptor` `rnnocl.cpp` builds (row-major, no batch, `alpha` 1, the
    /// RNN's data type, not deterministic) on `a`, `b` and `c` at their element offsets; its status as `gemm_status`
    /// takes it from `func`.
    #[allow(clippy::too_many_arguments)]
    pub fn gemm(
        &self,
        (trans_a, trans_b): (bool, bool),
        (m, n, k): (usize, usize, usize),
        (lda, ldb, ldc): (usize, usize, usize),
        beta: f32,
        (a, ao): (u64, usize),
        (b, bo): (u64, usize),
        (c, co): (u64, usize),
    ) -> R {
        Self::gemm_status(
            self.gemm_call((trans_a, trans_b), (m, n, k), (lda, ldb, ldc), beta, (a, ao), (b, bo), (c, co)),
            self.func,
        )
    }

    /// `gemm`'s `CallGemm` with its outcome as `CallGemm` gives it: a returned status or an exception's.
    #[allow(clippy::too_many_arguments)]
    pub fn gemm_call(
        &self,
        (trans_a, trans_b): (bool, bool),
        (m, n, k): (usize, usize, usize),
        (lda, ldb, ldc): (usize, usize, usize),
        beta: f32,
        (a, ao): (u64, usize),
        (b, bo): (u64, usize),
        (c, co): (u64, usize),
    ) -> Result<(), GemmError> {
        let t = if self.half { miopenDataType_t::miopenHalf } else { miopenDataType_t::miopenFloat };
        let g = GemmDescriptor::new(
            false,
            (trans_a, trans_b),
            (m, n, k),
            (lda, ldb, ldc),
            1,
            (0, 0, 0),
            (1.0, beta),
            t,
            false,
        );
        rocblas::gemm(self.h, g, (a, ao), (b, bo), (c, co), Backend::Rocblas, Call::Single)
    }

    fn op2d(&self, o: Op2d) -> R {
        let n = (o.rows * o.cols) as u64;
        if n == 0 {
            return Ok(());
        }
        let name = self.name("rnn_op");
        // SAFETY: the matrices lie in the call's buffers (MIOpen's layout of them, which the callers follow).
        unsafe { launch(&RNN, self.h, &name, Shape::linear(n.min(MAX_THREADS), 256), &args![o]) }
    }

    /// `OpTensor` on `rows` x `cols`: `c = op(alpha0 a, alpha1 b) + beta c`; `b` broadcasts its row when `b_rows`
    /// is 1 (MIOpen's B tensor of length 1).
    #[allow(clippy::too_many_arguments)]
    pub fn op(
        &self,
        kind: Kind,
        rows: usize,
        cols: usize,
        alpha: [f32; 3],
        a: Mat,
        b: Mat,
        b_rows: usize,
        c: Mat,
    ) -> R {
        let b = if b_rows == 1 { Mat { rs: 0, ..b } } else { b };
        self.op2d(Op2d {
            a,
            b,
            c,
            rows: rows as i64,
            cols: cols as i64,
            kind: kind as i32,
            alpha0: alpha[0],
            alpha1: alpha[1],
            beta: alpha[2],
        })
    }

    /// `CopyTensor` of `rows` x `cols`.
    pub fn copy(&self, rows: usize, cols: usize, src: Mat, dst: Mat) -> R {
        self.op(Kind::Copy, rows, cols, [0.0; 3], src, src, rows, dst)
    }

    /// `rows` x `cols` of `dst` set to `v`.
    pub fn fill(&self, rows: usize, cols: usize, v: f32, dst: Mat) -> R {
        self.op(Kind::Fill, rows, cols, [v, 0.0, 0.0], dst, dst, rows, dst)
    }

    /// Activation forward (`alpha` 1, `beta` 0): `y = f(x)`.
    pub fn activ(&self, kind: Kind, rows: usize, cols: usize, x: Mat, y: Mat) -> R {
        self.op(kind, rows, cols, [0.0; 3], x, x, rows, y)
    }

    /// Activation backward (`alpha` 1, `beta` 0): `dx = f'(x, y) dy`.
    #[allow(clippy::too_many_arguments)]
    pub fn activ_bwd(&self, kind: Kind, rows: usize, cols: usize, y: Mat, dy: Mat, x: Mat, dx: Mat) -> R {
        let n = (rows * cols) as u64;
        if n == 0 {
            return Ok(());
        }
        let o = ActBwd { y, dy, x, dx, rows: rows as i64, cols: cols as i64, kind: kind as i32 };
        let name = self.name("rnn_act_bwd");
        // SAFETY: as `op2d`.
        unsafe { launch(&RNN, self.h, &name, Shape::linear(n.min(MAX_THREADS), 256), &args![o]) }
    }

    /// The squashed `OpTensor` with add (`Op2dTensorSquash`): the row `c = beta c + sum_r (alpha0 a + alpha1 b[r])`.
    pub fn squash(&self, rows: usize, cols: usize, alpha: [f32; 3], a: Mat, b: Mat, c: Mat) -> R {
        if cols == 0 {
            return Ok(());
        }
        let o = Squash {
            a,
            b,
            c,
            rows: rows as i64,
            cols: cols as i64,
            alpha0: alpha[0],
            alpha1: alpha[1],
            beta: alpha[2],
        };
        let name = self.name("rnn_squash");
        // SAFETY: as `op2d`.
        unsafe { launch(&RNN, self.h, &name, Shape::linear(cols as u64, 256), &args![o]) }
    }

    /// `SetTensor` to 0 of `elements` elements at element `off` of `base`.
    pub fn zero(&self, base: u64, off: usize, elements: usize) -> R {
        self.h.zero(self.at(base, off), elements * self.ts())
    }

    /// `LSTMForwardHiddenStateUpdate` over `a.cur_batch` rows.
    pub fn lstm_fwd(&self, a: LstmFwd) -> R {
        let n = (a.cur_batch as u64 * a.hy_h as u64).max(1);
        let name = self.name("rnn_lstm_fwd");
        // SAFETY: as `op2d`.
        unsafe { launch(&RNN, self.h, &name, Shape::linear(n.min(MAX_THREADS), 256), &args![a]) }
    }

    /// `LSTMBackwardHiddenStateUpdate` over `a.cur_batch` rows.
    pub fn lstm_bwd(&self, a: LstmBwd) -> R {
        let n = (a.cur_batch as u64 * a.hy_h as u64).max(1);
        let name = self.name("rnn_lstm_bwd");
        // SAFETY: as `op2d`.
        unsafe { launch(&RNN, self.h, &name, Shape::linear(n.min(MAX_THREADS), 256), &args![a]) }
    }
}
