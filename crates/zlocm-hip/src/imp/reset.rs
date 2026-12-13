//! What `hipDeviceReset` releases, as CLR's `hip::Device::Reset` (hipamd/src/hip_device.cpp) does: the device's
//! memory pools with the memory they hold, its streams (not the null stream) and the memory objects of its own
//! context (`amd::MemObjMap::Purge`: device memory, and host and managed memory too where the system has one device,
//! since those belong to the context of all devices). CLR keeps every allocation in a map anyway; this registry is
//! that map's counterpart.

use super::ctx::{self, cu, tri};
use std::collections::BTreeMap;
use std::ffi::{c_int, c_void};
use std::sync::Mutex;
use zlocm_hip_sys::*;

/// What an allocation is, which decides how it is freed and whether a reset frees it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Device memory (`cuMemFree`), from a pool or not.
    Device,
    /// Managed memory (`cuMemFree`), of the context of all devices.
    Managed,
    /// Pinned host memory (`cuMemFreeHost`), of the context of all devices.
    Host,
    /// hipHostMalloc's coherent host memory, managed (`cuMemFree`).
    CoherentHost,
}

struct State {
    /// Allocations by address: the device current when made, and what they are.
    allocations: BTreeMap<usize, (c_int, Kind)>,
    /// Streams created through HIP, and their devices.
    streams: BTreeMap<usize, c_int>,
    /// Memory pools created through HIP, and their devices.
    pools: BTreeMap<usize, c_int>,
}

static STATE: Mutex<State> =
    Mutex::new(State { allocations: BTreeMap::new(), streams: BTreeMap::new(), pools: BTreeMap::new() });

/// Records an allocation made on the current device.
pub fn allocated(p: u64, kind: Kind) {
    if p != 0 {
        STATE.lock().unwrap().allocations.insert(p as usize, (ctx::current(), kind));
    }
}

/// Forgets a freed allocation.
pub fn freed(p: u64) {
    STATE.lock().unwrap().allocations.remove(&(p as usize));
}

/// Records a stream created on the current device.
pub fn stream_created(s: *mut c_void) {
    STATE.lock().unwrap().streams.insert(s as usize, ctx::current());
}

/// Forgets a destroyed stream.
pub fn stream_destroyed(s: *mut c_void) {
    STATE.lock().unwrap().streams.remove(&(s as usize));
}

/// Records a memory pool created for `device`.
pub fn pool_created(p: *mut c_void, device: c_int) {
    STATE.lock().unwrap().pools.insert(p as usize, device);
}

/// Forgets a destroyed memory pool.
pub fn pool_destroyed(p: *mut c_void) {
    STATE.lock().unwrap().pools.remove(&(p as usize));
}

/// As CLR's: once the device's work has ended, its streams are destroyed, its allocations (and, on a system of one
/// device, host and managed ones) freed, its pools destroyed and its default pool emptied, and the device flags
/// are spin-waiting again.
pub fn hipDeviceReset() -> hipError_t {
    let d = tri!(ctx::bind());
    let device = ctx::current();
    cu!((d.cuCtxSynchronize)());
    let all_devices = ctx::device_count() == 1;
    let (streams, allocations, pools) = {
        let mut st = STATE.lock().unwrap();
        let streams: Vec<usize> = st.streams.iter().filter(|&(_, &dev)| dev == device).map(|(&s, _)| s).collect();
        let allocations: Vec<(usize, Kind)> = st
            .allocations
            .iter()
            .filter(|&(_, &(dev, kind))| {
                (dev == device && kind == Kind::Device) || (all_devices && kind != Kind::Device)
            })
            .map(|(&p, &(_, kind))| (p, kind))
            .collect();
        let pools: Vec<usize> = st.pools.iter().filter(|&(_, &dev)| dev == device).map(|(&p, _)| p).collect();
        for s in &streams {
            st.streams.remove(s);
        }
        for (p, _) in &allocations {
            st.allocations.remove(p);
        }
        for p in &pools {
            st.pools.remove(p);
        }
        (streams, allocations, pools)
    };
    // SAFETY: handles HIP made, which the application gave up with the reset.
    unsafe {
        for s in streams {
            (d.cuStreamDestroy_v2)(s as _);
            super::cumask::forget_cu_mask(s);
            super::capture::ended(s);
        }
        for (p, kind) in allocations {
            match kind {
                Kind::Host => {
                    (d.cuMemFreeHost)(p as _);
                    super::memory::forget_host(p);
                }
                Kind::CoherentHost => {
                    (d.cuMemFree_v2)(p as u64);
                    super::memory::forget_host(p);
                }
                Kind::Device | Kind::Managed => {
                    (d.cuMemFree_v2)(p as u64);
                }
            }
        }
        for p in pools {
            (d.cuMemPoolDestroy)(p as _);
        }
        let mut pool = std::ptr::null_mut();
        if (d.cuDeviceGetDefaultMemPool)(&mut pool, device) == 0 {
            (d.cuMemPoolTrimTo)(pool, 0);
        }
    }
    super::hipSetDeviceFlags(hipDeviceScheduleSpin);
    hipSuccess
}
