//! What MIOpen's host code does to the values it passes its kernels: parameters converted to the data type's
//! precision, half by the `half` library MIOpen 7.2.4 builds with (half 1.12.0, `HALF_ROUND_STYLE` -1: rounded
//! toward zero, `/opt/rocm/include/half/half.hpp` `float2half_impl`).

use std::ffi::c_void;
use zlocm_dnn_sys::miopenDataType_t::*;

/// `half_float::half(v)` of half 1.12.0 with its default rounding: the bits of `v` rounded toward zero to half,
/// values past half's range infinite, NaN payloads shifted (a NaN whose top ten payload bits are zero becomes an
/// infinity, as the library's table gives).
pub fn half_trunc(v: f32) -> u16 {
    let bits = v.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exp = (bits >> 23) & 0xff;
    let man = bits & 0x7f_ffff;
    let mag = match exp {
        255 => 0x7c00 | (man >> 13) as u16,
        143.. => 0x7c00,
        113..=142 => (((exp - 112) << 10) | (man >> 13)) as u16,
        103..=112 => ((0x80_0000 | man) >> (126 - exp)) as u16,
        _ => 0,
    };
    sign | mag
}

/// A scalar a kernel takes in the precision of its data: float for float and bfloat16, half bits for half, double
/// for double.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Param {
    F(f32),
    H(u16),
    D(f64),
}

impl Param {
    /// `v` as MIOpen's `as_float` of the data type `t` makes it from a double (`static_cast`, through float for half).
    pub fn of(v: f64, t: u32) -> Self {
        match t {
            miopenHalf => Self::H(half_trunc(v as f32)),
            miopenDouble => Self::D(v),
            _ => Self::F(v as f32),
        }
    }

    /// The value's address, as a kernel argument.
    pub fn arg(&self) -> *const c_void {
        match self {
            Self::F(v) => (v as *const f32).cast(),
            Self::H(v) => (v as *const u16).cast(),
            Self::D(v) => (v as *const f64).cast(),
        }
    }
}
