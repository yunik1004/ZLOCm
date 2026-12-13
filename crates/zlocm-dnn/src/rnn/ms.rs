//! MIOpen's `MultiStreamController` (`include/miopen/rnn/multi_stream_utils.hpp`) and its events: the streams of the
//! RNN solvers that run on several streams, the root stream (index 0) and pool streams of the handle
//! (`ReserveExtraStreamsInPool`, `SetStreamFromPool`, `handle.rs`), each with its own rocBLAS handle. With more than 2
//! extra streams and `MIOPEN_MS_WA_FIX` not disabled, the first 2 pool streams (3 when the root stream is the null
//! stream) are reserved and left out.

use super::prim::Dev;
use crate::entry::R;
use crate::handle::{Handle, cu, drv};
use zlocm_cuda::{CUevent, CUstream};

/// `make_hip_fast_event`: an event without timing, destroyed with the value (`HipEventPtr`).
pub struct Event(CUevent);

impl Event {
    pub fn new() -> R<Self> {
        let d = drv()?;
        let mut e = std::ptr::null_mut();
        // SAFETY: writes one event; 2 is CU_EVENT_DISABLE_TIMING (`hipEventDisableTiming`).
        cu(unsafe { (d.cuEventCreate)(&mut e, 2) })?;
        Ok(Self(e))
    }
}

impl Drop for Event {
    fn drop(&mut self) {
        if let Ok(d) = drv() {
            // SAFETY: an event this type made; work queued on it keeps its own reference.
            unsafe { (d.cuEventDestroy_v2)(self.0) };
        }
    }
}

/// The controller: its pool stream ids (`streamPoolIdsMapping`) and their streams (`streamPoolCache`).
pub struct Controller {
    ids: Vec<usize>,
    streams: Vec<CUstream>,
}

/// `rootStreamId`.
pub const ROOT: usize = 0;

impl Controller {
    /// `MultiStreamController(handle, extra_stream_cnt)`: the root stream current, the pool grown to the extra
    /// streams and the reserved ones, the streams read by making each current in turn, the root stream current.
    pub fn new(h: &mut Handle, extra: usize) -> R<Self> {
        let wa_fix = extra > 2 && !crate::env::disabled("MIOPEN_MS_WA_FIX");
        h.set_stream_from_pool(0);
        let wa_streams = if wa_fix { if h.stream.is_null() { 3 } else { 2 } } else { 0 };
        h.reserve_extra_streams(extra + wa_streams)?;
        let ids: Vec<usize> = (0..=extra + wa_streams).filter(|&i| !(wa_fix && i > 0 && i <= wa_streams)).collect();
        let mut streams = Vec::with_capacity(ids.len());
        for &id in &ids {
            h.set_stream_from_pool(id);
            streams.push(h.stream);
        }
        h.set_stream_from_pool(0);
        Ok(Self { ids, streams })
    }

    /// The extra streams MIOpen's RNN solvers ask for: `MIOPEN_RNN_MS_STREAM_CNT`, else 4 (2 on gfx90*; gfx950 here).
    pub fn default_extra() -> usize {
        crate::env::num("MIOPEN_RNN_MS_STREAM_CNT").map_or(4, |v| v as i32 as usize)
    }

    pub fn size(&self) -> usize {
        self.ids.len()
    }

    /// `ChangeActiveStream(i)`.
    pub fn change(&self, h: &mut Handle, i: usize) {
        h.set_stream_from_pool(self.ids[i]);
    }

    /// `RecordEvent(e, i)`: `hipEventRecord` on stream `i`.
    pub fn record(&self, e: &Event, i: usize) -> R {
        let d = drv()?;
        // SAFETY: a live event and a stream of the handle.
        cu(unsafe { (d.cuEventRecord)(e.0, self.streams[i]) })
    }

    /// `SetWaitEvent(e, i)`: `hipStreamWaitEvent` on stream `i`.
    pub fn wait(&self, e: &Event, i: usize) -> R {
        let d = drv()?;
        // SAFETY: as `record`.
        cu(unsafe { (d.cuStreamWaitEvent)(self.streams[i], e.0, 0) })
    }

    /// `RootWaitToAllStreams`: the root stream waits for every other, an event each.
    pub fn root_wait_all(&self) -> R {
        for i in 0..self.size() {
            if i != ROOT {
                let e = Event::new()?;
                self.record(&e, i)?;
                self.wait(&e, ROOT)?;
            }
        }
        Ok(())
    }

    /// `AllStreamsWaitRoot`: every other stream waits for the root stream's work so far.
    pub fn all_wait_root(&self) -> R {
        let e = Event::new()?;
        self.record(&e, ROOT)?;
        for i in 0..self.size() {
            if i != ROOT {
                self.wait(&e, i)?;
            }
        }
        Ok(())
    }

    /// Runs `f` with the controller of `extra` streams on the call's device and makes the root stream current after
    /// it, failed or not (the controller's destructor).
    pub fn run<T>(d: &mut Dev, extra: usize, f: impl FnOnce(&mut Dev, &Self) -> R<T>) -> R<T> {
        let c = Self::new(d.h, extra)?;
        let r = f(d, &c);
        c.change(d.h, ROOT);
        r
    }
}
