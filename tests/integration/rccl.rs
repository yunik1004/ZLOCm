//! zlocm's RCCL on NCCL, with one rank on device 0 (one GPU is enough for every collective). The test fails when there is no CUDA device or no NCCL (`ZLOCM_NCCL` names libnccl.so.2 when it is not on the
//! loader's path).

#[path = "common/require.rs"]
mod require;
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
        require::missing("NCCL", "set ZLOCM_NCCL to the host's libnccl.so.2, or put it on the loader's path");
    }
    let mut comm = null_mut();
    match unsafe { ncclCommInitAll(&mut comm, 1, [0].as_ptr()) } {
        result::SUCCESS => Some(comm),
        r => panic!("ncclCommInitAll failed: {r}"),
    }
}

#[test]
fn collectives_of_one_rank_copy() {
    let Some(comm) = setup() else { return };
    let (mut count, mut rank, mut device) = (0, -1, -1);
    ok!(ncclCommCount(comm, &mut count));
    ok!(ncclCommUserRank(comm, &mut rank));
    ok!(ncclCommCuDevice(comm, &mut device));
    assert_eq!((count, rank, device), (1, 0, 0));
    unsafe extern "C" {
        fn rcclSymKGetInfo(
            comm: ncclComm_t,
            collective: i32,
            count: u64,
            datatype: i32,
            op: i32,
            algorithm: *mut i32,
            protocol: *mut i32,
            channels: *mut i32,
        ) -> ncclResult_t;
    }
    let (mut algorithm, mut protocol, mut channels) = (-1, -2, -3);
    let status =
        unsafe { rcclSymKGetInfo(comm, 4, 1 << 20, FLOAT32, SUM, &mut algorithm, &mut protocol, &mut channels) };
    assert_eq!(status, result::INVALID_ARGUMENT);
    assert_eq!((algorithm, protocol, channels), (-1, -2, -3));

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
    // As RCCL's: an empty all-to-all, gather or scatter succeeds before its data type is looked at.
    assert_eq!(unsafe { ncclAllToAll(src, src, 0, 99, comm, stream) }, result::SUCCESS);
    assert_eq!(unsafe { ncclGather(src, src, 0, 99, 0, comm, stream) }, result::SUCCESS);
    assert_eq!(unsafe { ncclScatter(src, src, 0, 99, 0, comm, stream) }, result::SUCCESS);
    ok!(ncclCommFinalize(comm));
    ok!(ncclCommDestroy(comm));
}

#[test]
fn one_rank_device_reductions_use_the_rccl_abi() {
    #[repr(C)]
    struct Reduction {
        op: i32,
        proxy_op: i32,
        scalar_is_pointer: bool,
        scalar: u64,
    }
    unsafe extern "C" {
        #[link_name = "_Z17ncclLaunchOneRankPvPKvm16ncclDevRedOpFull14ncclDataType_tP12ihipStream_tS1_"]
        fn launch(
            dst: *mut c_void,
            src: *const c_void,
            count: usize,
            reduction: Reduction,
            datatype: i32,
            stream: Stream,
            acc: *const c_void,
        ) -> ncclResult_t;
    }
    if !context() {
        return;
    }
    let check = |op, scalar_is_pointer, scalar, datatype, src, acc, want: &[u32]| {
        let dst = upload(&vec![u32::MAX; want.len()]);
        ok!(launch(
            dst as *mut c_void,
            src as *const c_void,
            want.len(),
            Reduction { op, proxy_op: 0, scalar_is_pointer, scalar },
            datatype,
            null_mut(),
            acc as *const c_void,
        ));
        assert_eq!(download::<u32>(dst, want.len()), want);
    };
    let src = upload(&[1.5f32, -3.0, 2.0]);
    let acc = upload(&[0.5f32, 2.0, -6.0]);
    let scalar = upload(&[-2.0f32]);
    check(0, false, 0, FLOAT32, src, 0, &[1.5f32, -3.0, 2.0].map(f32::to_bits));
    check(3, false, 2.0f32.to_bits() as u64, FLOAT32, src, acc, &[3.5f32, -4.0, -2.0].map(f32::to_bits));
    check(3, true, scalar, FLOAT32, src, 0, &[-3.0f32, 6.0, -4.0].map(f32::to_bits));
    free(src);
    free(acc);
    free(scalar);
    let src = upload(&[1i32, -3, 2]);
    let acc = upload(&[-2i32, -4, 6]);
    check(2, false, 1 << 31, INT32, src, acc, &[-2i32, -4, 2].map(|x| x as u32));
    free(src);
    free(acc);
}

/// `recv` joined with the bias `acc` by `op`, elements of type `T` (`datatype`): what an all-reduce with bias does
/// after its all-reduce (on communicators of more than one rank; RCCL's one-rank collective has no bias).
fn with_bias<T: Copy + Default>(datatype: i32, op: i32, recv: &[T], acc: &[T]) -> Vec<T> {
    let (a, r) = (upload(acc) as *mut c_void, upload(recv) as *mut c_void);
    ok!(bias::apply(r, a, recv.len(), datatype, op, null_mut()));
    let out = download::<T>(r as u64, recv.len());
    free(a as u64);
    out
}

/// ncclSum, ncclProd, ncclMax, ncclMin, ncclAvg.
const OPS: [i32; 5] = [0, 1, 2, 3, 4];

/// Checks each operation of `datatype` joining `acc` into the reduced `send` against `want(op, acc, send)` (adding
/// it for an average).
fn check_bias<T: Copy + Default + PartialEq + std::fmt::Debug>(
    datatype: i32,
    send: &[T],
    acc: &[T],
    want: impl Fn(i32, T, T) -> T,
) {
    for op in OPS {
        let got = with_bias(datatype, op, send, acc);
        let expect: Vec<T> = acc.iter().zip(send).map(|(&a, &x)| want(op, a, x)).collect();
        assert_eq!(got, expect, "type {datatype}, op {op}");
    }
}

macro_rules! int_bias {
    ($ty:ty, $datatype:expr, $n:expr) => {{
        let send: Vec<$ty> = xorshift($n, 7).into_iter().map(|v| v as $ty).collect();
        let acc: Vec<$ty> = xorshift($n, 11).into_iter().map(|v| (v >> 3) as $ty).collect();
        check_bias($datatype, &send, &acc, |op, a: $ty, x: $ty| match op {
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
fn the_bias_is_joined_by_the_operation() {
    if !context() {
        return;
    }
    let n = (1 << 16) + 3;
    int_bias!(i8, 0, n);
    int_bias!(u8, 1, n);
    int_bias!(i32, 2, n);
    int_bias!(u32, 3, n);
    int_bias!(i64, 4, n);
    int_bias!(u64, 5, n);
    // Half precision on halves in [-16, 16): every result is exact.
    let halves =
        |seed| -> Vec<u16> { xorshift(n, seed).into_iter().map(|v| half((v % 64) as f32 / 2.0 - 16.0)).collect() };
    check_bias(6, &halves(3), &halves(5), |op, a, x| half(float_op(op, from_f16(a), from_f16(x))));
    let (fs, fa) = (values_f32(n, 1), values_f32(n, 2));
    check_bias(7, &fs, &fa, float_op);
    let (ds, da) = (values(n, 3), values(n, 4));
    check_bias(8, &ds, &da, |op, a, x| match op {
        1 => a * x,
        2 => a.max(x),
        3 => a.min(x),
        _ => a + x,
    });
    // bfloat16: in f32, rounded to nearest even.
    let (bs, ba): (Vec<u16>, Vec<u16>) =
        (fs.iter().map(|&v| bf16(v)).collect(), fa.iter().map(|&v| bf16(v * 8.0)).collect());
    check_bias(9, &bs, &ba, |op, a, x| bf16(float_op(op, from_bf16(a), from_bf16(x))));
}

#[test]
fn an_all_reduce_with_bias_of_one_rank_is_rccls_one_rank_copy() {
    let Some(comm) = setup() else { return };
    let n = 1000;
    let (send, acc) = (values_f32(n, 5), values_f32(n, 6));
    let (s, a) = (upload(&send) as *mut c_void, upload(&acc) as *mut c_void);
    // Grouped or not, the all-reduce of one rank is a copy, run at once, without the bias.
    let r = upload(&vec![0f32; n]) as *mut c_void;
    ok!(ncclGroupStart());
    ok!(ncclGroupStart());
    ok!(ncclAllReduceWithBias(s, r, n, FLOAT32, SUM, comm, null_mut(), a));
    ok!(ncclGroupEnd());
    ok!(ncclGroupEnd());
    assert_eq!(download::<f32>(r as u64, n), send, "grouped");
    // A pre-multiplied sum scales the values.
    let (mut op, mut scalar) = (0, 2f32);
    ok!(ncclRedOpCreatePreMulSum(&mut op, (&raw mut scalar).cast(), FLOAT32, 1, comm));
    let r = upload(&vec![0f32; n]) as *mut c_void;
    ok!(ncclAllReduceWithBias(s, r, n, FLOAT32, op, comm, null_mut(), a));
    let want: Vec<f32> = send.iter().map(|x| 2.0 * x).collect();
    assert_eq!(download::<f32>(r as u64, n), want, "pre-multiplied sum");
    ok!(ncclRedOpDestroy(op, comm));
    // A simulated end closes the group (its waiting biases are dropped, unit-tested).
    let r = upload(&vec![0f32; n]) as *mut c_void;
    ok!(ncclGroupStart());
    // NCCL_SIM_INFO_INITIALIZER, as 32-bit words: size (24, a size_t), magic, version (2.27.7), estimate (-1.0).
    let mut info: [u32; 6] = [24, 0, 0x7468_5283, 22707, 0, (-1f32).to_bits()];
    ok!(ncclGroupSimulateEnd(info.as_mut_ptr().cast()));
    assert_eq!(bias::group_state(), (0, 0));
    ok!(ncclAllReduceWithBias(s, r, n, FLOAT32, SUM, comm, null_mut(), a));
    assert_eq!(download::<f32>(r as u64, n), send, "after a simulated group");
    // RCCL's checks: a bias is required; a type outside RCCL's is refused.
    assert_eq!(
        unsafe { ncclAllReduceWithBias(s, s, n, FLOAT32, SUM, comm, null_mut(), null()) },
        result::INVALID_ARGUMENT
    );
    let r = upload(&vec![0f32; n]) as *mut c_void;
    assert_eq!(unsafe { ncclAllReduceWithBias(s, r, n, 12, SUM, comm, null_mut(), a) }, result::INVALID_ARGUMENT);
    free(r as u64);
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

/// RCCL 2.27's `ncclConfig_t` (`NCCL_CONFIG_INITIALIZER`) with `blocking` set.
#[repr(C)]
struct Config {
    size: usize,
    magic: u32,
    version: u32,
    ints: [i32; 4],
    net_name: *const i8,
    split_share: i32,
    traffic_class: i32,
    comm_name: *const i8,
    rest: [i32; 4],
}

#[test]
fn a_nonblocking_communicator_runs_an_all_reduce_with_bias() {
    if !context() {
        return;
    }
    let mut id = UniqueId { internal: [0; 128] };
    if unsafe { ncclGetUniqueId((&raw mut id).cast()) } != result::SUCCESS {
        require::missing("NCCL", "set ZLOCM_NCCL to the host's libnccl.so.2, or put it on the loader's path");
    }
    const UNDEF: i32 = i32::MIN;
    let mut config = Config {
        size: size_of::<Config>(),
        magic: 0xcafe_beef,
        version: 22707,
        ints: [0, UNDEF, UNDEF, UNDEF],
        net_name: null(),
        split_share: UNDEF,
        traffic_class: UNDEF,
        comm_name: null(),
        rest: [UNDEF; 4],
    };
    let mut comm = null_mut();
    let r = unsafe { ncclCommInitRankConfig(&mut comm, 1, id, 0, (&raw mut config).cast()) };
    assert!(r == result::SUCCESS || r == result::IN_PROGRESS, "{r}");
    let poll = |comm| loop {
        let mut e = -1;
        ok!(ncclCommGetAsyncError(comm, &mut e));
        if e != result::IN_PROGRESS {
            break e;
        }
        std::thread::yield_now();
    };
    assert_eq!(poll(comm), result::SUCCESS);
    let n = 4099;
    let (send, acc) = (values_f32(n, 8), values_f32(n, 9));
    let (s, a, out) =
        (upload(&send) as *mut c_void, upload(&acc) as *mut c_void, upload(&vec![0f32; n]) as *mut c_void);
    let r = unsafe { ncclAllReduceWithBias(s, out, n, FLOAT32, SUM, comm, null_mut(), a) };
    assert!(r == result::SUCCESS || r == result::IN_PROGRESS, "{r}");
    // The program polls until the operation is enqueued; of one rank it is a copy (RCCL's one-rank collective).
    assert_eq!(poll(comm), result::SUCCESS);
    assert_eq!(bias::waiting(comm), 0);
    assert_eq!(download::<f32>(out as u64, n), send);
    free(s as u64);
    free(a as u64);
    ok!(ncclCommDestroy(comm));
}

/// `n` bytes of the device memory `p`, once the context's work is done (`p` stays allocated).
fn read(p: u64, n: usize) -> Vec<u8> {
    let d = zlocm_cuda::driver().unwrap();
    let mut out = vec![0u8; n];
    unsafe {
        assert_eq!((d.cuCtxSynchronize)(), 0);
        assert_eq!((d.cuMemcpy)(out.as_mut_ptr() as u64, p, n), 0);
    }
    out
}

/// fp8 reductions as RCCL's on gfx950, modelled on the host with `fp8`'s conversions: sums in half precision
/// (exact operands, the sum rounded to f16, then to fp8 without saturation), the rest in single precision,
/// saturated; an average or pre-multiplied sum scales each rank's value first.
fn fp8_model(bf8: bool, op: i32, a: u8, x: u8) -> u8 {
    let (fa, fx) = (fp8::from_fp8(a, bf8), fp8::from_fp8(x, bf8));
    match op {
        1 => fp8::to_fp8(fa * fx, bf8, true),
        2 => fp8::to_fp8(fa.max(fx), bf8, true),
        3 => fp8::to_fp8(fa.min(fx), bf8, true),
        _ => fp8::to_fp8(half_round(fa + fx), bf8, false),
    }
}

/// `x` rounded to half precision (to nearest even, past 65504 + half an ulp infinite), as f32.
fn half_round(x: f32) -> f32 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    let e = (x.abs().log2().floor() as i32).max(-14);
    let ulp = 2f64.powi(e - 10);
    let r = (f64::from(x) / ulp).round_ties_even() * ulp;
    if r.abs() > 65504.0 { f32::INFINITY.copysign(x) } else { r as f32 }
}

/// Bytes equal as fp8 values: NaNs alike whatever their bits.
fn same_fp8(bf8: bool, got: &[u8], want: &[u8]) -> bool {
    got.iter().zip(want).all(|(&g, &w)| g == w || (fp8::from_fp8(g, bf8).is_nan() && fp8::from_fp8(w, bf8).is_nan()))
}

#[test]
fn fp8_reductions_of_several_ranks_slices_follow_rccl_on_gfx950() {
    if !context() {
        return;
    }
    let (n, slices) = (4099, 5);
    for (t, bf8) in [(10, false), (11, true)] {
        let src: Vec<u8> = xorshift(n * slices, (7 + t) as u32).into_iter().map(|v| v as u8).collect();
        let s = upload(&src);
        for op in [0, 1, 2, 3] {
            let d = upload(&vec![0u8; n]);
            ok!(fp8::reduce(d, s, n, slices, n, t, op, false, (0, 0), null_mut()));
            let got = read(d, n);
            let want: Vec<u8> =
                (0..n).map(|i| (1..slices).fold(src[i], |acc, k| fp8_model(bf8, op, acc, src[k * n + i]))).collect();
            assert!(same_fp8(bf8, &got, &want), "type {t} op {op}");
            free(d);
        }
        // A pre-multiplied sum by 0.5 (as an fp8 byte), scaled values saturated.
        let half_byte = fp8::to_fp8(0.5, bf8, true);
        let d = upload(&vec![0u8; n]);
        ok!(fp8::reduce(d, s, n, slices, n, t, 0, false, (1, u64::from(half_byte)), null_mut()));
        let pre = |b: u8| fp8::to_fp8(fp8::from_fp8(b, bf8) * 0.5, bf8, true);
        let want: Vec<u8> = (0..n)
            .map(|i| (1..slices).fold(pre(src[i]), |acc, k| fp8_model(bf8, 0, acc, pre(src[k * n + i]))))
            .collect();
        assert!(same_fp8(bf8, &read(d, n), &want), "type {t} pre-multiplied");
        free(d);
        free(s);
    }
}

#[test]
fn fp8_collectives_below_sm_90_are_rccls() {
    let Some(comm) = setup() else { return };
    let n = 1000;
    for (t, bf8) in [(10, false), (11, true)] {
        let send: Vec<u8> = xorshift(n, (11 + t) as u32).into_iter().map(|v| (v as u8) & 0xF7).collect();
        let acc: Vec<u8> = xorshift(n, (13 + t) as u32).into_iter().map(|v| (v as u8) & 0xF7).collect();
        let s = upload(&send) as *mut c_void;
        let r = upload(&vec![0u8; n]) as *mut c_void;
        // Of one rank: the sum, minimum and maximum are the rank's values; the average scales them by
        // rccl_float8(1.0); a pre-multiplied sum by its scalar.
        for op in [0, 2, 3, 4] {
            ok!(ncclAllReduce(s, r, n, t, op, comm, null_mut()));
            assert_eq!(read(r as u64, n), send, "all-reduce type {t} op {op}");
            ok!(ncclReduce(s, r, n, t, op, 0, comm, null_mut()));
            assert_eq!(read(r as u64, n), send, "reduce type {t} op {op}");
            ok!(ncclReduceScatter(s, r, n, t, op, comm, null_mut()));
            assert_eq!(read(r as u64, n), send, "reduce-scatter type {t} op {op}");
        }
        let (mut op, mut scalar) = (0, fp8::to_fp8(2.0, bf8, true));
        ok!(ncclRedOpCreatePreMulSum(&mut op, (&raw mut scalar).cast(), t, 1, comm));
        ok!(ncclAllReduce(s, r, n, t, op, comm, null_mut()));
        let want: Vec<u8> = send.iter().map(|&b| fp8::to_fp8(fp8::from_fp8(b, bf8) * 2.0, bf8, true)).collect();
        assert!(same_fp8(bf8, &read(r as u64, n), &want), "pre-multiplied type {t}");
        // An operation made for another type is refused, as RCCL's.
        assert_eq!(unsafe { ncclAllReduce(s, r, n, 11 - (t - 10), op, comm, null_mut()) }, result::INVALID_ARGUMENT);
        ok!(ncclRedOpDestroy(op, comm));
        // A bias joins the reduced values as a sum of fp8 does (of one rank, RCCL's copy has none).
        let a = upload(&acc) as *mut c_void;
        ok!(ncclAllReduceWithBias(s, r, n, t, 0, comm, null_mut(), a));
        assert_eq!(read(r as u64, n), send, "one rank's all-reduce with bias, type {t}");
        ok!(bias::apply(r, a, n, t, 0, null_mut()));
        let want: Vec<u8> = send.iter().zip(&acc).map(|(&x, &b)| fp8_model(bf8, 0, x, b)).collect();
        assert!(same_fp8(bf8, &read(r as u64, n), &want), "bias type {t}");
        free(a as u64);
        free(s as u64);
        free(r as u64);
    }
    ok!(ncclCommDestroy(comm));
}

#[test]
fn shrinking_rejects_invalid_exclusions() {
    let Some(comm) = setup() else { return };
    let mut child = null_mut();
    // The caller may not exclude itself; the list must not be empty.
    let mut me = [0];
    assert_eq!(
        unsafe { ncclCommShrink(comm, me.as_mut_ptr(), 1, &mut child, null_mut(), 0) },
        result::INVALID_ARGUMENT
    );
    assert_eq!(
        unsafe { ncclCommShrink(comm, me.as_mut_ptr(), 0, &mut child, null_mut(), 0) },
        result::INVALID_ARGUMENT
    );
    // The communicator has one rank, so every other rank is out of range.
    for rank in [-1, 1] {
        let mut excluded = [rank];
        assert_eq!(
            unsafe { ncclCommShrink(comm, excluded.as_mut_ptr(), 1, &mut child, null_mut(), 0) },
            result::INVALID_ARGUMENT
        );
        assert!(child.is_null());
    }
    ok!(ncclCommDestroy(comm));
}

#[test]
fn a_simulated_group_runs_none_of_its_operations() {
    let Some(comm) = setup() else { return };
    let n = 256;
    let send = values_f32(n, 9);
    let (s, r) = (upload(&send), upload(&vec![0f32; n]));
    // A send and receive (collectives of one rank run at once, in RCCL as in NCCL; transfers wait for the end).
    ok!(ncclGroupStart());
    ok!(ncclSend(s as *const c_void, n, FLOAT32, 0, comm, null_mut()));
    ok!(ncclRecv(r as *mut c_void, n, FLOAT32, 0, comm, null_mut()));
    let mut info: [u32; 6] = [24, 0, 0x7468_5283, 22707, 0, (-1f32).to_bits()];
    ok!(ncclGroupSimulateEnd(info.as_mut_ptr().cast()));
    assert_eq!(read(r, n * 4), vec![0u8; n * 4], "nothing ran");
    // The communicator still works.
    ok!(ncclAllReduce(s as *const c_void, r as *mut c_void, n, FLOAT32, SUM, comm, null_mut()));
    assert_eq!(download::<f32>(r, n), send);
    // A record not made by NCCL_SIM_INFO_INITIALIZER is an invalid argument at the outermost end.
    ok!(ncclGroupStart());
    let mut bad = [0u32; 6];
    assert_eq!(unsafe { ncclGroupSimulateEnd(bad.as_mut_ptr().cast()) }, result::INVALID_ARGUMENT);
    free(s);
    ok!(ncclCommDestroy(comm));
}

#[test]
fn an_all_reduce_with_bias_of_one_rank_skips_the_architecture_check() {
    // ZLOCM_ARCH names the architecture HIP reports, in a child of this test (the setting is the process's).
    if std::env::var("ZLOCM_TEST_ARCH_CHILD").is_err() {
        let me = std::env::current_exe().unwrap();
        let out = std::process::Command::new(me)
            .args(["--exact", "an_all_reduce_with_bias_of_one_rank_skips_the_architecture_check"])
            .env("ZLOCM_TEST_ARCH_CHILD", "1")
            .env("ZLOCM_ARCH", "gfx1250")
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
        return;
    }
    let Some(comm) = setup() else { return };
    let n = 256;
    let send = values_f32(n, 9);
    let (s, a, r) = (upload(&send), upload(&send), upload(&vec![0f32; n]));
    // RCCL's one-rank collective runs before the group's tasks are prepared, where the architecture is checked.
    ok!(ncclAllReduceWithBias(
        s as *const c_void,
        r as *mut c_void,
        n,
        FLOAT32,
        SUM,
        comm,
        null_mut(),
        a as *const c_void
    ));
    assert_eq!(download::<f32>(r, n), send);
    free(s);
    free(a);
    ok!(ncclCommDestroy(comm));
}
