//! librocsparse's side of what every entry point shares (`zlocm_entry`): its return values, and implementations
//! returning `Result` (`Out`).

use std::cell::Cell;
use std::ffi::{c_char, c_int};
use zlocm_rocsparse_sys::rocsparse_status_::*;

pub use zlocm_entry::FromC;

/// librocsparse, the library whose return values `Ret` gives.
pub struct Sparse;

/// A return type of librocsparse's entry points.
pub trait Ret: zlocm_entry::Ret<Sparse> {}
impl<R: zlocm_entry::Ret<Sparse>> Ret for R {}

// `rocsparse_status` and the enums `rocsparse_get_mat_*` return are `c_uint`.
impl zlocm_entry::Ret<Sparse> for u32 {
    fn unimplemented() -> Self {
        rocsparse_status_not_implemented
    }
    fn panicked() -> Self {
        rocsparse_status_internal_error
    }
    fn failure(&self) -> Option<i64> {
        (*self != rocsparse_status_success).then_some(i64::from(*self))
    }
}

impl zlocm_entry::Ret<Sparse> for *const c_char {
    fn unimplemented() -> Self {
        c"(zlocm: unimplemented)".as_ptr()
    }
}

impl zlocm_entry::Ret<Sparse> for () {
    fn unimplemented() -> Self {}
}

impl zlocm_entry::Ret<Sparse> for c_int {
    fn unimplemented() -> Self {
        0
    }
}

/// Runs an implemented entry point in the HIP device's context (`zlocm_kernels::device::entry`).
pub fn call<R: Ret>(name: &str, f: impl FnOnce() -> R) -> R {
    zlocm_entry::call::<Sparse, R>(name, || zlocm_kernels::device::entry(f))
}

/// An exported function as `rocsparse_entry_points!` emits it: its C name, the header's parameter names in order,
/// the shape of rocSPARSE's C function, and the place of the invocation that emitted it.
pub struct Entry {
    pub name: &'static str,
    pub params: &'static [&'static str],
    pub body: Body,
    pub file: &'static str,
    pub line: u32,
}

/// The shape of a rocSPARSE C function: what it does around what the implementation models.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Body {
    /// `C_IMPL`'s: `ROCSPARSE_ROUTINE_TRACE`, then `RETURN_IF_ROCSPARSE_ERROR` of the template doing the work: a
    /// ROCTX range of its name, and any failure traced under its name.
    Wrapper,
    /// A ROCTX range of its name, its own checks and returns: failures traced only where the implementation
    /// calls `traced` (rocSPARSE's `RETURN_IF_ROCSPARSE_ERROR` sites).
    Traced,
    /// No `ROCSPARSE_ROUTINE_TRACE` and no traced returns of its own (only those the implementation makes with
    /// `traced`).
    Plain,
}

thread_local! {
    /// The entry point running on this thread (the outermost one's inner calls replace it while they run).
    static CURRENT: Cell<Option<&'static Entry>> = const { Cell::new(None) };
    /// The innermost rocSPARSE function (`routine`) running within it, whose `__FUNCTION__` its checks, launches
    /// and traces name.
    static FUNCTION: Cell<Option<&'static str>> = const { Cell::new(None) };
    /// Whether the last `routine` to return ran inside a function of its own name (its result not traced again).
    static SAME: Cell<bool> = const { Cell::new(false) };
}

/// The entry point running on this thread.
pub fn current() -> Option<&'static Entry> {
    CURRENT.with(Cell::get)
}

/// The name of the rocSPARSE function running on this thread, as its `__FUNCTION__` gives it: the innermost
/// `routine`'s, else the entry point's.
pub fn function() -> Option<&'static str> {
    FUNCTION.with(Cell::get).or_else(|| current().map(|e| e.name))
}

/// Runs an exported function as rocSPARSE's C function does (`Body`): inside a ROCTX range of its name when ROCTX
/// is on and it has `ROCSPARSE_ROUTINE_TRACE` (NVTX's here), its argument checks naming its parameters, and a
/// failed status traced as `RETURN_IF_ROCSPARSE_ERROR` traces it when debugging is verbose.
pub fn call_entry<R: Ret>(e: &'static Entry, f: impl FnOnce() -> R) -> R {
    let prev = CURRENT.with(|c| c.replace(Some(e)));
    let prev_function = FUNCTION.with(|c| c.replace(None));
    let range = e.body != Body::Plain && crate::debug::roctx_push(e.name);
    let r = call(e.name, f);
    crate::debug::roctx_pop(range);
    if let Some(s) = r.failure()
        && e.body == Body::Wrapper
    {
        crate::debug::error_trace(e.name, s as u32, "none", e.file, e.line);
    }
    FUNCTION.with(|c| c.set(prev_function));
    CURRENT.with(|c| c.set(prev));
    r
}

/// Runs `f` as rocSPARSE's function `name` (a template or helper with `ROCSPARSE_ROUTINE_TRACE`): inside a ROCTX
/// range of that name when ROCTX is on, its checks, launches and traces naming it. Inside a function of the same
/// name it is that function (rocSPARSE's do not call themselves): one helper modelling a step that a caller also
/// models opens no second range, and its failure is traced once.
pub fn routine<T>(name: &'static str, f: impl FnOnce() -> T) -> T {
    if FUNCTION.with(Cell::get) == Some(name) {
        let r = f();
        SAME.with(|c| c.set(true));
        return r;
    }
    let prev = FUNCTION.with(|c| c.replace(Some(name)));
    let range = crate::debug::roctx_push(name);
    let r = f();
    crate::debug::roctx_pop(range);
    FUNCTION.with(|c| c.set(prev));
    SAME.with(|c| c.set(false));
    r
}

/// As `routine`, for a function without `ROCSPARSE_ROUTINE_TRACE`: no range, its checks naming it.
pub fn untraced<T>(name: &'static str, f: impl FnOnce() -> T) -> T {
    let prev = FUNCTION.with(|c| c.replace(Some(name)));
    let r = f();
    FUNCTION.with(|c| c.set(prev));
    r
}

/// `RETURN_IF_ROCSPARSE_ERROR` in the running function: a failure traced (message "none") under its name, at the
/// caller's place.
#[track_caller]
pub fn traced<T>(r: crate::core::Result<T>) -> crate::core::Result<T> {
    if SAME.with(|c| c.replace(false)) {
        return r;
    }
    if let Err(s) = r
        && let Some(f) = function()
    {
        let at = std::panic::Location::caller();
        crate::debug::error_trace(f, s, "none", at.file(), at.line());
    }
    r
}

/// What an implementation returns, as its entry point returns it `R`: `R` itself, or `Result<(), status>`.
pub trait Out<R> {
    fn out(self) -> R;
}

impl<R> Out<R> for R {
    fn out(self) -> R {
        self
    }
}

impl Out<u32> for Result<(), u32> {
    fn out(self) -> u32 {
        self.err().unwrap_or(rocsparse_status_success)
    }
}
