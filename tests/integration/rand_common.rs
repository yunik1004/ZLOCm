//! Helpers of the zlocm-rand tests: generation of every output kind through the exported rocRAND functions into
//! device or host memory, the reference files of tests/data/rand, and comparisons. Included with
//! `#[path = "rand_common.rs"]`.
#![allow(dead_code)]

use std::collections::HashMap;
use zlocm_rand::*;
use zlocm_rand_sys::rocrand_status::*;
use zlocm_rand_sys::{__half, half, rocrand_generator};

pub use crate::cuda::*;

/// A generation call: which function, and the half bits or floats of its parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Out {
    U32,
    U8,
    U16,
    U64,
    F32,
    F64,
    F16,
    NormalF32(f32, f32),
    NormalF64(f64, f64),
    NormalF16(u16, u16),
    LogNormalF32(f32, f32),
    LogNormalF64(f64, f64),
    LogNormalF16(u16, u16),
    Poisson(f64),
}

impl Out {
    pub fn size(self) -> usize {
        match self {
            Out::U8 => 1,
            Out::U16 | Out::F16 | Out::NormalF16(..) | Out::LogNormalF16(..) => 2,
            Out::U32 | Out::F32 | Out::NormalF32(..) | Out::LogNormalF32(..) | Out::Poisson(_) => 4,
            Out::U64 | Out::F64 | Out::NormalF64(..) | Out::LogNormalF64(..) => 8,
        }
    }
}

pub fn to_half(bits: u16) -> half {
    __half { __x: bits }
}

/// Calls the rocRAND function of `out` on `n` values at `p`.
pub unsafe fn call(g: rocrand_generator, p: *mut u8, n: usize, out: Out) -> u32 {
    unsafe {
        match out {
            Out::U32 => rocrand_generate(g, p.cast(), n),
            Out::U8 => rocrand_generate_char(g, p, n),
            Out::U16 => rocrand_generate_short(g, p.cast(), n),
            Out::U64 => rocrand_generate_long_long(g, p.cast(), n),
            Out::F32 => rocrand_generate_uniform(g, p.cast(), n),
            Out::F64 => rocrand_generate_uniform_double(g, p.cast(), n),
            Out::F16 => rocrand_generate_uniform_half(g, p.cast(), n),
            Out::NormalF32(m, s) => rocrand_generate_normal(g, p.cast(), n, m, s),
            Out::NormalF64(m, s) => rocrand_generate_normal_double(g, p.cast(), n, m, s),
            Out::NormalF16(m, s) => rocrand_generate_normal_half(g, p.cast(), n, to_half(m), to_half(s)),
            Out::LogNormalF32(m, s) => rocrand_generate_log_normal(g, p.cast(), n, m, s),
            Out::LogNormalF64(m, s) => rocrand_generate_log_normal_double(g, p.cast(), n, m, s),
            Out::LogNormalF16(m, s) => rocrand_generate_log_normal_half(g, p.cast(), n, to_half(m), to_half(s)),
            Out::Poisson(l) => rocrand_generate_poisson(g, p.cast(), n, l),
        }
    }
}

/// A generator of `rng`, device (`host` false) or host-blocking.
pub fn create(rng: u32, host: bool) -> rocrand_generator {
    let mut g = std::ptr::null_mut();
    let s = unsafe {
        if host { rocrand_create_generator_host_blocking(&mut g, rng) } else { rocrand_create_generator(&mut g, rng) }
    };
    assert_eq!(s, ROCRAND_STATUS_SUCCESS, "create {rng}");
    g
}

pub fn destroy(g: rocrand_generator) {
    assert_eq!(unsafe { rocrand_destroy_generator(g) }, ROCRAND_STATUS_SUCCESS);
}

/// Generates `n` values of `out`, `skip` values past a 256-byte aligned start, into memory of the generator's kind;
/// the status and the values' bits.
pub fn generate(g: rocrand_generator, host: bool, out: Out, n: usize, skip: usize) -> (u32, Vec<u64>) {
    let size = out.size();
    let bytes = (n + skip) * size;
    let mut raw = vec![0u8; bytes];
    let status = if host {
        let mut buffer = vec![0u8; bytes + 256];
        let start = buffer.as_ptr().align_offset(256);
        let p = unsafe { buffer.as_mut_ptr().add(start) };
        let s = unsafe { call(g, p.add(skip * size), n, out) };
        raw.copy_from_slice(&buffer[start..start + bytes]);
        s
    } else {
        let d = upload(&vec![0u8; bytes]);
        let s = unsafe { call(g, (d as *mut u8).add(skip * size), n, out) };
        raw = download(d, bytes);
        s
    };
    let values = raw[skip * size..]
        .chunks(size)
        .map(|c| {
            let mut b = [0u8; 8];
            b[..size].copy_from_slice(c);
            u64::from_le_bytes(b)
        })
        .collect();
    (status, values)
}

/// A reference file of tests/data/rand: each line's name, status (0 in tables.txt, which has none) and values.
pub fn reference(file: &str) -> HashMap<String, (u32, Vec<u64>)> {
    let path = format!("{}/../../tests/data/rand/{file}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    text.lines()
        .map(|l| {
            let mut words = l.split_whitespace();
            let name = words.next().unwrap().to_string();
            let status = if file == "tables.txt" { 0 } else { words.next().unwrap().parse().unwrap() };
            (name, (status, words.map(|w| u64::from_str_radix(w, 16).unwrap()).collect()))
        })
        .collect()
}

pub fn half_value(bits: u64) -> f64 {
    let bits = bits as u16;
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let e = i32::from((bits >> 10) & 0x1f);
    let m = f64::from(bits & 0x3ff);
    sign * match e {
        0 => m * 2f64.powi(-24),
        31 => f64::INFINITY,
        e => (1.0 + m / 1024.0) * 2f64.powi(e - 15),
    }
}

/// The values' bits as numbers of `out`'s type.
pub fn values(out: Out, bits: &[u64]) -> Vec<f64> {
    bits.iter()
        .map(|&b| match out.size() {
            2 if !matches!(out, Out::U16) => half_value(b),
            4 if matches!(out, Out::F32 | Out::NormalF32(..) | Out::LogNormalF32(..)) => {
                f64::from(f32::from_bits(b as u32))
            }
            8 if !matches!(out, Out::U64) => f64::from_bits(b),
            _ => b as f64,
        })
        .collect()
}

/// Mean and variance.
pub fn moments(v: &[f64]) -> (f64, f64) {
    let n = v.len() as f64;
    let mean = v.iter().sum::<f64>() / n;
    (mean, v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n)
}
