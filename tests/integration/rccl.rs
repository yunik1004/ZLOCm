//! zlocm's RCCL on NCCL, with one rank on device 0 (one GPU is enough for every collective). The test returns
//! early, passing, when there is no CUDA device or no NCCL (`ZLOCM_NCCL` names libnccl.so.2 when it is not on the
//! loader's path).

use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_rccl::*;

#[path = "common/cuda.rs"]
mod cuda;

use cuda::*;

macro_rules! ok {
    ($e:expr) => {
        assert_eq!(unsafe { $e }, result::SUCCESS, "{}", stringify!($e))
    };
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
    assert_eq!(ncclAllReduceWithBias(), result::INVALID_USAGE);
    ok!(ncclCommFinalize(comm));
    ok!(ncclCommDestroy(comm));
}
