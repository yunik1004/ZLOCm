//! zlocm's RCCL on NCCL, with one rank on device 0 (one GPU is enough for every collective). The test returns
//! early, passing, when there is no CUDA device or no NCCL (`ZLOCM_NCCL` names libnccl.so.2 when it is not on the
//! loader's path).

use std::ffi::c_void;
use std::ptr::{null, null_mut};
use zlocm_rccl::*;

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/num.rs"]
mod num;

use cuda::*;
use num::*;

macro_rules! ok {
    ($e:expr) => {{
        #[allow(unused_unsafe)]
        let r = unsafe { $e };
        assert_eq!(r, result::SUCCESS, "{}", stringify!($e))
    }};
}

/// ncclFloat32, ncclInt32 and ncclSum.
const FLOAT32: i32 = 7;
const INT32: i32 = 2;
const SUM: i32 = 0;

/// A one-rank communicator with the device's primary context current, or `None` (and the reason printed).
fn setup() -> Option<ncclComm_t> {
    if !context() {
        return None;
    }
    let mut version = 0;
    if unsafe { ncclGetVersion(&mut version) } != result::SUCCESS {
        eprintln!("no NCCL: skipped");
        return None;
    }
    let mut comm = null_mut();
    ok!(ncclCommInitAll(&mut comm, 1, [0].as_ptr()));
    Some(comm)
}

#[test]
fn collectives_of_one_rank_copy() {
    let Some(comm) = setup() else { return };
    let (mut count, mut rank, mut device) = (0, -1, -1);
    ok!(ncclCommCount(comm, &mut count));
    ok!(ncclCommUserRank(comm, &mut rank));
    ok!(ncclCommCuDevice(comm, &mut device));
    assert_eq!((count, rank, device), (1, 0, 0));
    let n = 1 << 16;
    let data: Vec<i32> = (0..n as i32).collect();
    let floats: Vec<i32> = data.iter().map(|&v| (v as f32).to_bits() as i32).collect();
    let stream = null_mut();
    let (src, fsrc) = (upload(&data) as *mut c_void, upload(&floats) as *mut c_void);
    // Each collective into a cleared buffer: of one rank, each is a copy.
    let check = |name: &str, want: &[i32], run: &dyn Fn(*mut c_void)| {
        let dst = upload(&vec![-1; want.len()]) as *mut c_void;
        run(dst);
        assert_eq!(download::<i32>(dst as u64, want.len()), want, "{name}");
    };
    check("all-reduce", &floats, &|dst| ok!(ncclAllReduce(fsrc, dst, n, FLOAT32, SUM, comm, stream)));
    check("all-gather", &data, &|dst| ok!(ncclAllGather(src, dst, n, INT32, comm, stream)));
    check("reduce-scatter", &data, &|dst| ok!(ncclReduceScatter(src, dst, n, INT32, SUM, comm, stream)));
    check("broadcast", &data, &|dst| ok!(ncclBroadcast(src, dst, n, INT32, 0, comm, stream)));
    check("reduce", &data, &|dst| ok!(ncclReduce(src, dst, n, INT32, SUM, 0, comm, stream)));
    check("all-to-all", &data, &|dst| ok!(ncclAllToAll(src, dst, n, INT32, comm, stream)));
    check("gather", &data, &|dst| ok!(ncclGather(src, dst, n, INT32, 0, comm, stream)));
    check("scatter", &data, &|dst| ok!(ncclScatter(src, dst, n, INT32, 0, comm, stream)));
    // All-to-all with counts and places: the first half of the input to the second half of the output.
    let half = n / 2;
    let mut want = vec![-1; n];
    want[half..].copy_from_slice(&data[..half]);
    check("all-to-all-v", &want, &|dst| {
        ok!(ncclAllToAllv(
            src,
            [half].as_ptr(),
            [0].as_ptr(),
            dst,
            [half].as_ptr(),
            [half].as_ptr(),
            INT32,
            comm,
            stream
        ))
    });
    // A send to itself and a receive, in a group.
    check("send and receive", &data, &|dst| {
        ok!(ncclGroupStart());
        ok!(ncclSend(src, n, INT32, 0, comm, stream));
        ok!(ncclRecv(dst, n, INT32, 0, comm, stream));
        ok!(ncclGroupEnd());
    });
    let mut error = -1;
    ok!(ncclCommGetAsyncError(comm, &mut error));
    assert_eq!(error, result::SUCCESS);
    assert_eq!(unsafe { ncclAllToAll(src, src, n, 99, comm, stream) }, result::INVALID_ARGUMENT);
    ok!(ncclCommFinalize(comm));
    ok!(ncclCommDestroy(comm));
}

/// `recvbuff` after an all-reduce with bias by `op` of `send` with `acc`, elements of type `T` (`datatype`).
fn with_bias<T: Copy + Default>(comm: ncclComm_t, datatype: i32, op: i32, send: &[T], acc: &[T]) -> Vec<T> {
    let (s, a, r) = (upload(send), upload(acc), upload(&vec![T::default(); send.len()]));
    let (s, a, r) = (s as *mut c_void, a as *mut c_void, r as *mut c_void);
    ok!(ncclAllReduceWithBias(s, r, send.len(), datatype, op, comm, null_mut(), a));
    let out = download::<T>(r as u64, send.len());
    free(s as u64);
    free(a as u64);
    out
}

/// ncclSum, ncclProd, ncclMax, ncclMin, ncclAvg.
const OPS: [i32; 5] = [0, 1, 2, 3, 4];

/// Checks each operation of `datatype` on `send` and `acc` against `want(op, acc, send)`: of one rank the
/// all-reduce is `send`, which the bias then joins by the operation (adding it for an average).
fn check_bias<T: Copy + Default + PartialEq + std::fmt::Debug>(
    comm: ncclComm_t,
    datatype: i32,
    send: &[T],
    acc: &[T],
    want: impl Fn(i32, T, T) -> T,
) {
    for op in OPS {
        let got = with_bias(comm, datatype, op, send, acc);
        let expect: Vec<T> = acc.iter().zip(send).map(|(&a, &x)| want(op, a, x)).collect();
        assert_eq!(got, expect, "type {datatype}, op {op}");
    }
}

macro_rules! int_bias {
    ($comm:expr, $ty:ty, $datatype:expr, $n:expr) => {{
        let send: Vec<$ty> = xorshift($n, 7).into_iter().map(|v| v as $ty).collect();
        let acc: Vec<$ty> = xorshift($n, 11).into_iter().map(|v| (v >> 3) as $ty).collect();
        check_bias($comm, $datatype, &send, &acc, |op, a: $ty, x: $ty| match op {
            1 => a.wrapping_mul(x),
            2 => a.max(x),
            3 => a.min(x),
            _ => a.wrapping_add(x),
        });
    }};
}

/// `op` on `a` and `x` in f32 (the floating-point types).
fn float_op(op: i32, a: f32, x: f32) -> f32 {
    match op {
        1 => a * x,
        2 => a.max(x),
        3 => a.min(x),
        _ => a + x,
    }
}

#[test]
fn all_reduce_with_bias_joins_the_bias_by_the_operation() {
    let Some(comm) = setup() else { return };
    let n = (1 << 16) + 3;
    int_bias!(comm, i8, 0, n);
    int_bias!(comm, u8, 1, n);
    int_bias!(comm, i32, 2, n);
    int_bias!(comm, u32, 3, n);
    int_bias!(comm, i64, 4, n);
    int_bias!(comm, u64, 5, n);
    // Half precision on halves in [-16, 16): every result is exact.
    let halves =
        |seed| -> Vec<u16> { xorshift(n, seed).into_iter().map(|v| half((v % 64) as f32 / 2.0 - 16.0)).collect() };
    check_bias(comm, 6, &halves(3), &halves(5), |op, a, x| half(float_op(op, from_f16(a), from_f16(x))));
    let (fs, fa) = (values_f32(n, 1), values_f32(n, 2));
    check_bias(comm, 7, &fs, &fa, float_op);
    let (ds, da) = (values(n, 3), values(n, 4));
    check_bias(comm, 8, &ds, &da, |op, a, x| match op {
        1 => a * x,
        2 => a.max(x),
        3 => a.min(x),
        _ => a + x,
    });
    // bfloat16: in f32, rounded to nearest even.
    let (bs, ba): (Vec<u16>, Vec<u16>) =
        (fs.iter().map(|&v| bf16(v)).collect(), fa.iter().map(|&v| bf16(v * 8.0)).collect());
    check_bias(comm, 9, &bs, &ba, |op, a, x| bf16(float_op(op, from_bf16(a), from_bf16(x))));
    ok!(ncclCommDestroy(comm));
}

#[test]
fn all_reduce_with_bias_in_a_group_and_with_a_premultiplied_sum() {
    let Some(comm) = setup() else { return };
    let n = 1000;
    let (send, acc) = (values_f32(n, 5), values_f32(n, 6));
    let (s, a, r) = (upload(&send) as *mut c_void, upload(&acc) as *mut c_void, upload(&vec![0f32; n]) as *mut c_void);
    // In a group the bias is added once the outermost group ends, after the all-reduce.
    ok!(ncclGroupStart());
    ok!(ncclGroupStart());
    ok!(ncclAllReduceWithBias(s, r, n, FLOAT32, SUM, comm, null_mut(), a));
    ok!(ncclGroupEnd());
    ok!(ncclGroupEnd());
    let want: Vec<f32> = acc.iter().zip(&send).map(|(a, x)| a + x).collect();
    let got = download::<f32>(r as u64, n);
    assert_eq!(got, want, "grouped");
    // A pre-multiplied sum adds the bias to the scaled sum.
    let (mut op, mut scalar) = (0, 2f32);
    ok!(ncclRedOpCreatePreMulSum(&mut op, (&raw mut scalar).cast(), FLOAT32, 1, comm));
    let r = upload(&vec![0f32; n]) as *mut c_void;
    ok!(ncclAllReduceWithBias(s, r, n, FLOAT32, op, comm, null_mut(), a));
    let want: Vec<f32> = acc.iter().zip(&send).map(|(a, x)| a + 2.0 * x).collect();
    assert_eq!(download::<f32>(r as u64, n), want, "pre-multiplied sum");
    ok!(ncclRedOpDestroy(op, comm));
    // A simulated end closes the group (its waiting biases are dropped, unit-tested): the next all-reduce with
    // bias, outside any group, gets its bias at once. (NCCL 2.32 crashes on a collective after simulating a group
    // that held one, so this group is empty.)
    let r = upload(&vec![0f32; n]) as *mut c_void;
    ok!(ncclGroupStart());
    // NCCL_SIM_INFO_INITIALIZER, as 32-bit words: size (24, a size_t), magic, version (2.27.7), estimate (-1.0).
    let mut info: [u32; 6] = [24, 0, 0x7468_5283, 22707, 0, (-1f32).to_bits()];
    ok!(ncclGroupSimulateEnd(info.as_mut_ptr().cast()));
    ok!(ncclAllReduceWithBias(s, r, n, FLOAT32, SUM, comm, null_mut(), a));
    let want: Vec<f32> = acc.iter().zip(&send).map(|(a, x)| a + x).collect();
    assert_eq!(download::<f32>(r as u64, n), want, "after a simulated group");
    // RCCL's checks: a bias is required; a type outside RCCL's is refused before anything is enqueued.
    assert_eq!(
        unsafe { ncclAllReduceWithBias(s, s, n, FLOAT32, SUM, comm, null_mut(), null()) },
        result::INVALID_ARGUMENT
    );
    assert_eq!(unsafe { ncclAllReduceWithBias(s, r, n, 12, SUM, comm, null_mut(), a) }, result::INVALID_ARGUMENT);
    free(s as u64);
    free(a as u64);
    ok!(ncclCommDestroy(comm));
}

#[test]
fn deprecated_and_static_only_entry_points_answer_as_rccls_release() {
    // MSCCL's entry points do nothing and succeed; the tuning query needs a build RCCL does not ship.
    let mut handle = -1;
    assert_eq!(mscclLoadAlgo(c"algo.xml".as_ptr(), &mut handle, 0), result::SUCCESS);
    assert_eq!(handle, -1);
    let none = null_mut();
    let run = mscclRunAlgo(null(), null(), null(), none, null(), null(), 0, FLOAT32, 0, 0, SUM, handle, none, none);
    assert_eq!(run, result::SUCCESS);
    assert_eq!(mscclUnloadAlgo(handle), result::SUCCESS);
    assert_eq!(rcclGetAlgoInfo(), result::INVALID_USAGE);
}
