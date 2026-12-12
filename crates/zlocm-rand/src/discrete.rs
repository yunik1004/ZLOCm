//! Discrete distributions as rocRAND builds them on the host (`library/src/rng/distribution/{discrete,poisson}.hpp`):
//! Poisson probabilities, normalization, Vose's alias table and the CDF, in the same order of floating-point
//! operations (glibc's `exp`, `log` and `lgamma`, as rocRAND's), so the tables are rocRAND's bit for bit. A
//! `rocrand_discrete_distribution_st` and its arrays live in device memory, where device code reads them.

use crate::gpu::{self, Status};
use std::ffi::c_int;
use zlocm_cuda::{CUdeviceptr, CUstream};
use zlocm_rand_sys::rocrand_discrete_distribution_st;
use zlocm_rand_sys::rocrand_status::*;

/// Above this lambda rocRAND approximates the Poisson distribution with a normal one (`lambda_threshold_huge`).
pub const LAMBDA_THRESHOLD_HUGE: f64 = 4000.0;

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

/// A device copy of `values`.
fn device_array<T: Copy>(values: &[T]) -> Result<CUdeviceptr, Status> {
    let p = gpu::alloc(size_of_val(values))?;
    let null: CUstream = std::ptr::null_mut();
    gpu::upload(p, values, null).inspect_err(|_| {
        let _ = gpu::free(p);
    })?;
    Ok(p)
}

/// A distribution with both the alias table and the CDF (rocRAND's `DISCRETE_METHOD_UNIVERSAL`), the structure in
/// device memory as `rocrand_create_discrete_distribution` makes it.
pub fn create(mut p: Vec<f64>, size: u32, offset: u32) -> Result<*mut rocrand_discrete_distribution_st, Status> {
    gpu::ensure_context()?;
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

/// A generator's Poisson tables (rocRAND's `poisson_distribution_manager`): the alias table and the CDF in device
/// arrays sized for the largest tabled lambda, filled for the last lambda asked for.
#[derive(Default)]
pub struct PoissonTable {
    probability: CUdeviceptr,
    alias: CUdeviceptr,
    cdf: CUdeviceptr,
    lambda: f64,
}

impl PoissonTable {
    /// The tables of `lambda` (at most [`LAMBDA_THRESHOLD_HUGE`]) as a distribution for the kernels, their arrays
    /// written in `stream`'s order when lambda changed.
    pub fn get(&mut self, lambda: f64, stream: CUstream) -> Result<rocrand_discrete_distribution_st, Status> {
        if self.probability == 0 {
            // Room for the most probabilities a tabled lambda has.
            let capacity = poisson_probabilities(LAMBDA_THRESHOLD_HUGE).0.len();
            self.probability = gpu::alloc(capacity * size_of::<f64>())?;
            self.alias = gpu::alloc(capacity * size_of::<u32>())?;
            self.cdf = gpu::alloc(capacity * size_of::<f64>())?;
        }
        let (mut p, size, offset) = poisson_probabilities(lambda);
        if lambda != self.lambda {
            normalize(&mut p, size as usize);
            let (probability, alias) = alias_table(&p, size as usize);
            gpu::upload(self.probability, &probability, stream)?;
            gpu::upload(self.alias, &alias, stream)?;
            gpu::upload(self.cdf, &cdf(&p, size as usize), stream)?;
            self.lambda = lambda;
        }
        Ok(rocrand_discrete_distribution_st {
            size,
            offset,
            alias: self.alias as *mut u32,
            probability: self.probability as *mut f64,
            cdf: self.cdf as *mut f64,
        })
    }
}

impl Drop for PoissonTable {
    fn drop(&mut self) {
        let _ = gpu::free(self.probability);
        let _ = gpu::free(self.alias);
        let _ = gpu::free(self.cdf);
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-rand/discrete.rs"]
mod tests;
