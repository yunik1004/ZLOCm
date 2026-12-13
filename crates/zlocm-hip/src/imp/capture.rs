//! Streams in capture, as CLR keeps them (hipamd/src/hip_graph.cpp, `hipStreamBeginCapture_common` and
//! `hipStreamEndCapture_common`), and CLR's checks of the functions a capture refuses (hip_internal.hpp
//! `CHECK_STREAM_CAPTURE_SUPPORTED`, `CHECK_SUPPORTED_DURING_CAPTURE`, `CHECK_STREAM_CAPTURING`, hip_stream.cpp
//! `StreamCaptureOngoing`, hip_event.cpp `checkEventCaptureRestrictions`).
//!
//! Every capture is recorded (`g_allCapturingStreams`); one in global or thread-local mode is the beginning thread's
//! (`hip::tls.capture_streams_`), one in global mode every thread's too (`g_captureStreams`). The thread's capture
//! mode is kept as CLR's `hip::tls.stream_capture_mode_` besides being CUDA's. A check that refuses a call
//! invalidates the captures CLR invalidates by querying their streams in relaxed mode, which CUDA refuses for a
//! capturing stream and answers by invalidating its capture; the call then returns CLR's code without reaching CUDA.
//! A call a check lets through runs in relaxed mode while any capture lasts, so CUDA neither refuses nor invalidates
//! where CLR does not. With no capture, each check reads one counter.

use super::ctx::{self, RelaxedCapture};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use zlocm_hip_sys::*;

/// Every capture, of every thread and mode.
static ALL: AtomicUsize = AtomicUsize::new(0);

/// Captures in global mode, of every thread.
static GLOBAL: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    /// Captures in global or thread-local mode this thread began; shared with [`CAPTURES`] so that the end of a
    /// capture on another thread (destroying its stream) counts here.
    static LOCAL: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    /// The thread's capture mode, as `hipThreadExchangeStreamCaptureMode` sets it.
    static MODE: Cell<hipStreamCaptureMode> = const { Cell::new(hipStreamCaptureModeGlobal) };
}

/// A stream in capture: its mode, the counter of the thread whose capture it is (none in relaxed mode), and whether
/// the stream is a blocking one.
struct Capture {
    stream: usize,
    mode: hipStreamCaptureMode,
    owner: Option<Arc<AtomicUsize>>,
    blocking: bool,
}

/// Every stream in capture.
static CAPTURES: Mutex<Vec<Capture>> = Mutex::new(Vec::new());

/// Records the capture `stream` (blocking or not) began on this thread in `mode`.
pub fn begun(stream: usize, mode: hipStreamCaptureMode, blocking: bool) {
    ended(stream);
    let owner = (mode != hipStreamCaptureModeRelaxed).then(|| LOCAL.with(Arc::clone));
    if let Some(o) = &owner {
        o.fetch_add(1, Ordering::Relaxed);
    }
    if mode == hipStreamCaptureModeGlobal {
        GLOBAL.fetch_add(1, Ordering::Relaxed);
    }
    ALL.fetch_add(1, Ordering::Relaxed);
    CAPTURES.lock().unwrap().push(Capture { stream, mode, owner, blocking });
}

/// Whether `stream` is recorded in capture.
pub fn recorded(stream: usize) -> bool {
    ALL.load(Ordering::Relaxed) != 0 && CAPTURES.lock().unwrap().iter().any(|c| c.stream == stream)
}

/// Forgets the capture of `stream`, if recorded.
pub fn ended(stream: usize) {
    if ALL.load(Ordering::Relaxed) == 0 {
        return;
    }
    let mut all = CAPTURES.lock().unwrap();
    let Some(i) = all.iter().position(|c| c.stream == stream) else { return };
    let c = all.swap_remove(i);
    if let Some(owner) = c.owner {
        owner.fetch_sub(1, Ordering::Relaxed);
    }
    if c.mode == hipStreamCaptureModeGlobal {
        GLOBAL.fetch_sub(1, Ordering::Relaxed);
    }
    ALL.fetch_sub(1, Ordering::Relaxed);
}

/// Sets the thread's capture mode.
pub fn set_mode(mode: hipStreamCaptureMode) {
    MODE.with(|m| m.set(mode));
}

/// Whether any capture lasts.
fn any() -> bool {
    ALL.load(Ordering::Relaxed) != 0
}

fn local() -> usize {
    LOCAL.with(|l| l.load(Ordering::Relaxed))
}

/// The streams of the recorded captures `pick` selects (given each one's mode and whether it is this thread's).
fn streams(pick: impl Fn(&Capture, bool) -> bool) -> Vec<usize> {
    let mine = LOCAL.with(Arc::clone);
    let all = CAPTURES.lock().unwrap();
    all.iter().filter(|c| pick(c, c.owner.as_ref().is_some_and(|o| Arc::ptr_eq(o, &mine)))).map(|c| c.stream).collect()
}

/// The captures of this thread (global or thread-local mode).
fn own() -> Vec<usize> {
    streams(|_, mine| mine)
}

/// The captures in global mode.
fn global() -> Vec<usize> {
    streams(|c, _| c.mode == hipStreamCaptureModeGlobal)
}

/// Invalidates the captures of `streams`: a query of a capturing stream, which CUDA refuses whatever the thread's
/// mode, invalidates its capture; in relaxed mode nothing else is touched.
pub(crate) fn invalidate(streams: &[usize]) {
    let Ok(d) = ctx::initialized() else { return };
    let _relaxed = RelaxedCapture::new(d);
    for &s in streams {
        // SAFETY: a stream in capture, recorded until its capture ends or it is destroyed.
        unsafe { (d.cuStreamQuery)(s as _) };
    }
}

/// `streams` invalidated, refused with `code`.
fn refuse(streams: &[usize], code: hipError_t) -> Result<Option<RelaxedCapture>, hipError_t> {
    invalidate(streams);
    Err(code)
}

/// The call goes on: in relaxed mode while any capture lasts (CLR refuses nothing more).
fn proceed() -> Result<Option<RelaxedCapture>, hipError_t> {
    Ok(if any() { ctx::initialized().ok().map(RelaxedCapture::new) } else { None })
}

/// CLR's `CHECK_STREAM_CAPTURE_SUPPORTED`: in thread-local mode this thread's captures, in global mode this thread's
/// or else every global one, are invalidated and the call is `hipErrorStreamCaptureUnsupported`; in relaxed mode it
/// goes on. Hold the result while the call runs.
pub fn supported() -> Result<Option<RelaxedCapture>, hipError_t> {
    if !any() {
        return Ok(None);
    }
    let mode = MODE.with(Cell::get);
    if mode == hipStreamCaptureModeRelaxed {
        return proceed();
    }
    if local() != 0 {
        return refuse(&own(), hipErrorStreamCaptureUnsupported);
    }
    if mode == hipStreamCaptureModeGlobal && GLOBAL.load(Ordering::Relaxed) != 0 {
        return refuse(&global(), hipErrorStreamCaptureUnsupported);
    }
    proceed()
}

/// CLR's `CHECK_SUPPORTED_DURING_CAPTURE`: during any capture, every capture invalidated and
/// `hipErrorStreamCaptureUnsupported`.
pub fn during_capture() -> Result<(), hipError_t> {
    if !any() {
        return Ok(());
    }
    refuse(&streams(|_, _| true), hipErrorStreamCaptureUnsupported).map(drop)
}

/// CLR's `CHECK_STREAM_CAPTURING` (the synchronous copies and fills): during any capture, every capture invalidated
/// and `hipErrorStreamCaptureImplicit`.
pub fn capturing() -> Result<(), hipError_t> {
    if !any() {
        return Ok(());
    }
    refuse(&streams(|_, _| true), hipErrorStreamCaptureImplicit).map(drop)
}

/// As CLR's check `!hip::tls.capture_streams_.empty() || !g_captureStreams.empty()`:
/// `hipErrorStreamCaptureUnsupported` while this thread captures in global or thread-local mode or any thread in
/// global mode, whatever this thread's capture mode; the captures go on.
pub fn refused() -> Result<(), hipError_t> {
    if any() && (GLOBAL.load(Ordering::Relaxed) != 0 || local() != 0) {
        Err(hipErrorStreamCaptureUnsupported)
    } else {
        Ok(())
    }
}

/// The null stream or `hipStreamLegacy` (1, CUDA's legacy stream too).
fn null_or_legacy(stream: hipStream_t) -> bool {
    stream as usize <= 1
}

/// CUDA's capture status of `stream`.
fn status(stream: hipStream_t) -> hipStreamCaptureStatus {
    let Ok(d) = ctx::initialized() else { return hipStreamCaptureStatusNone };
    let mut s = hipStreamCaptureStatusNone;
    // SAFETY: writes one status.
    unsafe { (d.cuStreamIsCapturing)(stream.cast(), &mut s) };
    s
}

/// The mode-dependent half of CLR's `StreamCaptureOngoing` and `checkEventCaptureRestrictions`: in relaxed mode
/// nothing; in global mode every global capture invalidated, if any; then this thread's, if any.
fn ongoing_elsewhere() -> Result<Option<RelaxedCapture>, hipError_t> {
    let mode = MODE.with(Cell::get);
    if mode == hipStreamCaptureModeRelaxed {
        return proceed();
    }
    if mode == hipStreamCaptureModeGlobal && GLOBAL.load(Ordering::Relaxed) != 0 {
        return refuse(&global(), hipErrorStreamCaptureUnsupported);
    }
    if local() != 0 {
        return refuse(&own(), hipErrorStreamCaptureUnsupported);
    }
    proceed()
}

/// CLR's `StreamCaptureOngoing(stream)` refusing with `hipErrorStreamCaptureUnsupported` (stream synchronization and
/// query, `hipMemcpyWithStream`, `hipStreamSetAttribute`): the null and legacy streams pass; a capturing stream's
/// capture is invalidated, an invalidated one stays so; for any other stream [`ongoing_elsewhere`]. Hold the result
/// while the call runs.
pub fn ongoing(stream: hipStream_t) -> Result<Option<RelaxedCapture>, hipError_t> {
    if !any() {
        return Ok(None);
    }
    if null_or_legacy(stream) {
        return proceed();
    }
    match status(stream) {
        hipStreamCaptureStatusActive => refuse(&[stream as usize], hipErrorStreamCaptureUnsupported),
        hipStreamCaptureStatusInvalidated => Err(hipErrorStreamCaptureUnsupported),
        _ => ongoing_elsewhere(),
    }
}

/// CLR's `checkEventCaptureRestrictions` (event synchronization and query): an event recorded in a capture that
/// lasts is `hipErrorCapturedEvent` and invalidates it (CUDA's query of the event does both), any other is checked
/// as [`ongoing_elsewhere`]. Hold the result while the call runs.
pub fn event(event: hipEvent_t) -> Result<Option<RelaxedCapture>, hipError_t> {
    if !any() {
        return Ok(None);
    }
    let Ok(d) = ctx::initialized() else { return Ok(None) };
    let r = {
        let _relaxed = RelaxedCapture::new(d);
        // SAFETY: the caller's event; a query does not wait.
        unsafe { (d.cuEventQuery)(event.cast()) }
    };
    if ctx::hip(r) == hipErrorCapturedEvent {
        return Err(hipErrorCapturedEvent);
    }
    ongoing_elsewhere()
}

/// CLR's checks of `hipStreamAddCallback`: on a stream in capture (invalidated too) the capture is invalidated and
/// the call is `hipErrorStreamCaptureUnsupported`; on the null or legacy stream while a blocking stream captures,
/// `CHECK_STREAM_CAPTURING`. Hold the result while the call runs.
pub fn callback(stream: hipStream_t) -> Result<Option<RelaxedCapture>, hipError_t> {
    if !any() {
        return Ok(None);
    }
    if null_or_legacy(stream) {
        let blocking = streams(|c, _| c.blocking);
        if blocking.into_iter().any(|s| status(s as hipStream_t) == hipStreamCaptureStatusActive) {
            capturing()?;
        }
        return proceed();
    }
    match status(stream) {
        hipStreamCaptureStatusActive => refuse(&[stream as usize], hipErrorStreamCaptureUnsupported),
        hipStreamCaptureStatusInvalidated => Err(hipErrorStreamCaptureUnsupported),
        _ => proceed(),
    }
}
