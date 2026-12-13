//! Discrete distributions as rocRAND builds them on the host (`library/src/rng/distribution/{discrete,poisson}.hpp`):
//! Poisson probabilities, normalization, Vose's alias table and the CDF, in the same order of floating-point
//! operations (glibc's `exp`, `log` and `lgamma`, as rocRAND's), so the tables are rocRAND's bit for bit. A
//! `rocrand_discrete_distribution_st` and its arrays live in device memory, where device code reads them.

use crate::gpu::{self, Status};
use std::ffi::{c_int, c_void};
use std::sync::Mutex;
use zlocm_cuda::{CUDA_SUCCESS, CUdeviceptr, CUevent, CUstream, driver};
use zlocm_rand_sys::rocrand_discrete_distribution_st;
use zlocm_rand_sys::rocrand_status::*;

/// Above this lambda rocRAND approximates the Poisson distribution with a normal one (`lambda_threshold_huge`).
pub const LAMBDA_THRESHOLD_HUGE: f64 = 4000.0;

/// `CU_EVENT_DISABLE_TIMING`.
const CU_EVENT_DISABLE_TIMING: u32 = 2;

unsafe extern "C" {
    fn lgamma_r(x: f64, sign: *mut c_int) -> f64;
}

fn lgamma(x: f64) -> f64 {
    let mut sign = 0;
    // SAFETY: writes the sign.
    unsafe { lgamma_r(x, &mut sign) }
}

/// The Poisson probabilities above 1e-12 around `lambda` (`calculate_poisson_probabilities`): the vector (of its
/// whole capacity, the first `size` entries meaningful), `size` and the value of the first entry, `offset`.
pub fn poisson_probabilities(lambda: f64) -> (Vec<f64>, u32, u32) {
    let capacity = 2 * (16.0 * (2.0 + lambda.sqrt())) as usize;
    let mut p = vec![0.0; capacity];
    let p_epsilon = 1e-12;
    let log_lambda = lambda.ln();
    let left = (lambda.floor() as i64 - (capacity / 2) as i64) as i32;
    let probability = |i: usize| {
        let x = f64::from(left) + i as f64;
        (x * log_lambda - lgamma(x + 1.0) - lambda).exp()
    };
    let mut lo = 0;
    for i in (0..=capacity / 2).rev() {
        let pp = probability(i);
        if pp < p_epsilon {
            lo = i + 1;
            break;
        }
        p[i] = pp;
    }
    let mut hi = capacity - 1;
    for (i, slot) in p.iter_mut().enumerate().skip(capacity / 2 + 1) {
        let pp = probability(i);
        if pp < p_epsilon {
            hi = i - 1;
            break;
        }
        *slot = pp;
    }
    p.copy_within(lo..=hi, 0);
    let size = (hi - lo + 1) as u32;
    let offset = (left as i64 + lo as i64) as u32;
    (p, size, offset)
}

/// Divides the first `size` probabilities by their sum.
pub fn normalize(p: &mut [f64], size: usize) {
    let mut sum = 0.0;
    for v in &p[..size] {
        sum += v;
    }
    for v in &mut p[..size] {
        *v /= sum;
    }
}

/// The alias table of `size` normalized probabilities: each entry's probability and alias.
pub fn alias_table(p: &[f64], size: usize) -> (Vec<f64>, Vec<u32>) {
    let mut p = p[..size].to_vec();
    let mut probability = vec![0.0; size];
    let mut alias = vec![0u32; size];
    let average = 1.0 / size as f64;
    let (mut small, mut large) = (Vec::with_capacity(size), Vec::with_capacity(size));
    for (i, &v) in p.iter().enumerate() {
        if v >= average { large.push(i) } else { small.push(i) }
    }
    while let (Some(&less), Some(&more)) = (small.last(), large.last()) {
        small.pop();
        large.pop();
        probability[less] = p[less] * size as f64;
        alias[less] = more as u32;
        p[more] = (p[more] + p[less]) - average;
        if p[more] >= average { large.push(more) } else { small.push(more) }
    }
    for i in small.into_iter().chain(large) {
        probability[i] = 1.0;
    }
    (probability, alias)
}

/// The running sums of `size` normalized probabilities.
pub fn cdf(p: &[f64], size: usize) -> Vec<f64> {
    let mut sum = 0.0;
    p[..size]
        .iter()
        .map(|v| {
            sum += v;
            sum
        })
        .collect()
}

/// A device copy of `values`, copied synchronously (rocRAND's factory: `hipMalloc` and `hipMemcpy`).
fn device_array<T: Copy>(values: &[T]) -> Result<CUdeviceptr, Status> {
    let p = gpu::alloc(size_of_val(values))?;
    gpu::write_slice(p, values).inspect_err(|_| {
        let _ = gpu::free(p);
    })?;
    Ok(p)
}

/// A distribution with both the alias table and the CDF (rocRAND's `DISCRETE_METHOD_UNIVERSAL`), the structure in
/// device memory as `rocrand_create_discrete_distribution` makes it.
pub fn create(mut p: Vec<f64>, size: u32, offset: u32) -> Result<*mut rocrand_discrete_distribution_st, Status> {
    zlocm_kernels::device::context().map_err(|_| ROCRAND_STATUS_INTERNAL_ERROR)?;
    let n = size as usize;
    normalize(&mut p, n);
    let (probability, alias) = alias_table(&p, n);
    let cdf = cdf(&p, n);
    let mut arrays = Vec::new();
    let result = (|| {
        let probability = device_array(&probability)?;
        arrays.push(probability);
        let alias = device_array(&alias)?;
        arrays.push(alias);
        let cdf = device_array(&cdf)?;
        arrays.push(cdf);
        let h = rocrand_discrete_distribution_st {
            size,
            offset,
            alias: alias as *mut u32,
            probability: probability as *mut f64,
            cdf: cdf as *mut f64,
        };
        let d = gpu::alloc(size_of::<rocrand_discrete_distribution_st>())?;
        arrays.push(d);
        gpu::write(d, &h)?;
        Ok(d as *mut rocrand_discrete_distribution_st)
    })();
    if result.is_err() {
        for a in arrays {
            let _ = gpu::free(a);
        }
    }
    result
}

/// Frees a distribution [`create`] made: its arrays, then the structure.
pub fn destroy(d: *mut rocrand_discrete_distribution_st) -> Status {
    let result = (|| {
        let h: rocrand_discrete_distribution_st = gpu::read(d as CUdeviceptr)?;
        gpu::free(h.probability as CUdeviceptr)?;
        gpu::free(h.alias as CUdeviceptr)?;
        gpu::free(h.cdf as CUdeviceptr)?;
        gpu::free(d as CUdeviceptr)
    })();
    result.err().unwrap_or(ROCRAND_STATUS_SUCCESS)
}

/// Three arrays of a table's capacity: probabilities and aliases (the alias table), and the CDF.
#[derive(Clone, Copy)]
struct Arrays {
    probability: u64,
    alias: u64,
    cdf: u64,
}

impl Arrays {
    fn with(capacity: usize, mut alloc: impl FnMut(usize) -> Result<u64, Status>) -> Result<Self, Status> {
        Ok(Self {
            probability: alloc(capacity * size_of::<f64>())?,
            alias: alloc(capacity * size_of::<u32>())?,
            cdf: alloc(capacity * size_of::<f64>())?,
        })
    }

    fn each(self) -> [u64; 3] {
        [self.probability, self.alias, self.cdf]
    }
}

/// What a table update writes, shared with the host functions doing it.
struct Shared {
    /// The tables of `lambda`, written by [`update`]: page-locked staging memory copied to the device arrays after
    /// each update for a device generator, the arrays the kernels read for a host generator.
    staging: Arrays,
    /// The lambda the staging tables were last written for (0: none), set by the update that writes them.
    lambda: Mutex<f64>,
}

/// An update of the tables to `lambda`, run in a host function (or directly for a blocking host generator).
struct Update {
    shared: *const Shared,
    lambda: f64,
}

/// `update_discrete_distribution` of rocRAND's manager: the tables of the update's lambda into the staging arrays,
/// then the lambda they hold.
unsafe extern "C" fn update(data: *mut c_void) {
    // SAFETY: `data` is an `Update` boxed by `PoissonTable::get`, run once; the shared state outlives it (the table
    // waits for the device's work before freeing it).
    let u = unsafe { Box::from_raw(data.cast::<Update>()) };
    let _ = std::panic::catch_unwind(|| {
        // SAFETY: as above.
        let shared = unsafe { &*u.shared };
        let mut lambda = shared.lambda.lock().unwrap_or_else(|e| e.into_inner());
        let (mut p, size, _) = poisson_probabilities(u.lambda);
        let n = size as usize;
        normalize(&mut p, n);
        let (probability, alias) = alias_table(&p, n);
        let cdf = cdf(&p, n);
        // SAFETY: the staging arrays hold the largest table's size, which `n` is at most; only updates write them,
        // one at a time (the lock).
        unsafe {
            std::ptr::copy_nonoverlapping(probability.as_ptr(), shared.staging.probability as *mut f64, n);
            std::ptr::copy_nonoverlapping(alias.as_ptr(), shared.staging.alias as *mut u32, n);
            std::ptr::copy_nonoverlapping(cdf.as_ptr(), shared.staging.cdf as *mut f64, n);
        }
        *lambda = u.lambda;
    });
}

/// A generator's Poisson tables (rocRAND's `poisson_distribution_manager`, `library/src/rng/distribution/poisson.hpp`):
/// the alias table and the CDF, in arrays sized for the largest tabled lambda when the generator is initialized,
/// rewritten when a generation asks for another lambda than the tables hold:
///
/// - for a device generator, by a host function in the stream that writes them into page-locked memory, then copies
///   of that memory to the device arrays, in the stream's order after it (no allocation, no synchronization, and
///   capturable in a graph, as rocRAND's `hipLaunchHostFunc` and `hipMemcpyAsync`);
/// - for a host generator, by the same function writing the host arrays the kernels read: in the stream's order for a
///   generator made by `rocrand_create_generator_host`, on the calling thread for a blocking one.
///
/// Whether the tables changed is judged against the lambda the last update to run wrote, as in rocRAND: going back to
/// a lambda while another lambda's update is still pending in the stream enqueues no update, and that generation reads
/// the other lambda's tables, as rocRAND's does. A rewrite on a
/// stream also waits for the work of the streams the tables were used on before ([`PoissonTable::leave`]).
#[derive(Default)]
pub struct PoissonTable {
    /// The staging arrays and the lambda they hold, made by [`PoissonTable::init`].
    shared: Option<Box<Shared>>,
    /// The device arrays of a device generator.
    device: Option<Arrays>,
    /// Whether the tables are a host generator's, and whether its updates run in host functions.
    host: bool,
    host_func: bool,
    /// The largest table's size.
    capacity: usize,
    /// Whether work reading the tables was ordered on the current stream since the last [`PoissonTable::leave`].
    used: bool,
    /// Recorded on the streams left while their work read the tables (each recording after the previous one's work).
    left: Option<CUevent>,
}

impl PoissonTable {
    /// Allocates the tables of a device generator, or a host generator's (`host`) whose updates run in host functions
    /// (`host_func`) or on the calling thread, once (rocRAND's `init`, from the generator's).
    pub fn init(&mut self, host: bool, host_func: bool) -> Result<(), Status> {
        if self.shared.is_some() {
            return Ok(());
        }
        self.host = host;
        self.host_func = host_func;
        // Room for the most probabilities a tabled lambda has.
        self.capacity = poisson_probabilities(LAMBDA_THRESHOLD_HUGE).0.len();
        let staging = if host {
            Arrays::with(self.capacity, crate::host::alloc)?
        } else {
            Arrays::with(self.capacity, pinned_alloc)?
        };
        self.shared = Some(Box::new(Shared { staging, lambda: Mutex::new(0.0) }));
        if !host {
            self.device = Some(Arrays::with(self.capacity, gpu::alloc)?);
        }
        Ok(())
    }

    /// The tables of `lambda` (at most [`LAMBDA_THRESHOLD_HUGE`]) as a distribution for the kernels, their update to
    /// `lambda` enqueued in `stream` first when the last update to run wrote another (rocRAND's `get_distribution`).
    #[allow(clippy::not_unsafe_ptr_arg_deref)] // `stream` is a handle the driver checks, not dereferenced here
    pub fn get(&mut self, lambda: f64, stream: CUstream) -> Result<rocrand_discrete_distribution_st, Status> {
        let shared = self.shared.as_deref().ok_or(ROCRAND_STATUS_INTERNAL_ERROR)?;
        let changed = *shared.lambda.lock().unwrap_or_else(|e| e.into_inner()) != lambda;
        if changed {
            if let Some(ev) = self.left.take() {
                // The work of the streams left may still read the tables.
                let waited = stream_wait(stream, ev);
                destroy_event(ev);
                waited?;
            }
            let data = Box::into_raw(Box::new(Update { shared, lambda })).cast::<c_void>();
            if self.host && !self.host_func {
                // SAFETY: an `Update` box, run once.
                unsafe { update(data) };
            } else {
                // SAFETY: the function takes the box it is given; `stream` is alive.
                let r = unsafe { (driver_or_err()?.cuLaunchHostFunc)(stream, Some(update), data) };
                if r != CUDA_SUCCESS {
                    // SAFETY: the box, never enqueued.
                    drop(unsafe { Box::from_raw(data.cast::<Update>()) });
                    return Err(ROCRAND_STATUS_INTERNAL_ERROR);
                }
            }
            if let Some(device) = self.device {
                let bytes = [size_of::<f64>(), size_of::<u32>(), size_of::<f64>()];
                for ((dst, src), size) in device.each().into_iter().zip(shared.staging.each()).zip(bytes) {
                    // SAFETY: page-locked staging memory and device memory of the capacity, in the stream's order
                    // after the update writing the former.
                    let r = unsafe {
                        (driver_or_err()?.cuMemcpyHtoDAsync_v2)(dst, src as *const c_void, self.capacity * size, stream)
                    };
                    if r != CUDA_SUCCESS {
                        return Err(ROCRAND_STATUS_INTERNAL_ERROR);
                    }
                }
            }
        }
        self.used = true;
        let arrays = self.device.unwrap_or(shared.staging);
        let (_, size, offset) = poisson_probabilities(lambda);
        Ok(rocrand_discrete_distribution_st {
            size,
            offset,
            alias: arrays.alias as *mut u32,
            probability: arrays.probability as *mut f64,
            cdf: arrays.cdf as *mut f64,
        })
    }
}

impl PoissonTable {
    /// The generator leaves `stream` (alive at this call) for another: a later rewrite of the tables waits for the
    /// work `stream` has queued so far when that work reads them.
    pub fn leave(&mut self, stream: CUstream) -> Result<(), Status> {
        if !std::mem::take(&mut self.used) {
            return Ok(());
        }
        let ev = match self.left {
            // The streams left before: `stream`'s later work waits for theirs, so one event covers all.
            Some(ev) => {
                stream_wait(stream, ev)?;
                ev
            }
            None => *self.left.insert(new_event()?),
        };
        record(ev, stream)
    }
}

/// Page-locked host memory of `bytes`.
fn pinned_alloc(bytes: usize) -> Result<u64, Status> {
    let mut p = std::ptr::null_mut();
    // SAFETY: writes the allocation.
    let r = unsafe { (driver_or_err()?.cuMemHostAlloc)(&mut p, bytes.max(1), 0) };
    if r == CUDA_SUCCESS { Ok(p as u64) } else { Err(ROCRAND_STATUS_ALLOCATION_FAILED) }
}

fn driver_or_err() -> Result<&'static zlocm_cuda::Driver, Status> {
    driver().map_err(|_| ROCRAND_STATUS_INTERNAL_ERROR)
}

/// Work queued on `stream` from now on waits for `ev`'s recorded work.
fn stream_wait(stream: CUstream, ev: CUevent) -> Result<(), Status> {
    // SAFETY: a live stream and an event of this module.
    let r = unsafe { (driver_or_err()?.cuStreamWaitEvent)(stream, ev, 0) };
    if r == CUDA_SUCCESS { Ok(()) } else { Err(ROCRAND_STATUS_INTERNAL_ERROR) }
}

/// Records `ev` on the live `stream`.
fn record(ev: CUevent, stream: CUstream) -> Result<(), Status> {
    // SAFETY: as above.
    let r = unsafe { (driver_or_err()?.cuEventRecord)(ev, stream) };
    if r == CUDA_SUCCESS { Ok(()) } else { Err(ROCRAND_STATUS_INTERNAL_ERROR) }
}

/// An event for ordering only (no timing).
fn new_event() -> Result<CUevent, Status> {
    let mut ev = std::ptr::null_mut();
    // SAFETY: writes the new event.
    let r = unsafe { (driver_or_err()?.cuEventCreate)(&mut ev, CU_EVENT_DISABLE_TIMING) };
    if r == CUDA_SUCCESS { Ok(ev) } else { Err(ROCRAND_STATUS_INTERNAL_ERROR) }
}

fn destroy_event(ev: CUevent) {
    if let Ok(d) = driver() {
        // SAFETY: an event of this module, destroyed once (work waiting on it keeps its order).
        unsafe { (d.cuEventDestroy_v2)(ev) };
    }
}

impl Drop for PoissonTable {
    fn drop(&mut self) {
        if let Some(ev) = self.left.take() {
            destroy_event(ev);
        }
        let Some(shared) = self.shared.take() else { return };
        // Updates and copies may be pending: rocRAND's destructor frees its memory with `hipFree` and `hipHostFree`
        // (a host generator's after `hipDeviceSynchronize`), which wait for the device.
        let _ = crate::host::device_synchronize();
        if let Some(device) = self.device.take() {
            for p in device.each() {
                let _ = gpu::free(p);
            }
        }
        for p in shared.staging.each() {
            if self.host {
                crate::host::free_memory(p);
            } else if let Ok(d) = driver() {
                // SAFETY: page-locked memory of `pinned_alloc`, no longer used.
                unsafe { (d.cuMemFreeHost)(p as *mut c_void) };
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-rand/discrete.rs"]
mod tests;
