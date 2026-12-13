use super::{C2R, Error, R2C};
use std::ffi::c_int;

const OVERFLOW: Error = Error::InvalidArg("the data layout is too large.");

/// Layout of the caller's arrays in FFTW's row-major order. The two sides' strides and distances
/// are measured in their own elements, which differ for a real transform.
pub(super) struct Layout {
    pub lengths: Vec<usize>,
    pub strides: [Vec<usize>; 2],
    pub batch: usize,
    pub distances: [usize; 2],
}

impl Layout {
    pub fn many(
        kind: u32,
        inplace: bool,
        lengths: &[c_int],
        embeds: [Option<&[c_int]>; 2],
        elementary: [c_int; 2],
        batch: c_int,
        distances: [c_int; 2],
    ) -> Result<Self, Error> {
        let lengths = lengths.iter().copied().map(length).collect::<Result<Vec<_>, _>>()?;
        let batch = length(batch)?;
        let side = |s: usize| -> Result<Vec<usize>, Error> {
            let mut strides = vec![0; lengths.len()];
            let mut stride = step(elementary[s], lengths.iter().any(|&n| n > 1))?;
            for (axis, &n) in lengths.iter().enumerate().rev() {
                strides[axis] = stride;
                let mut minimum = n;
                if axis + 1 == lengths.len() {
                    if hermitian(kind, s) {
                        minimum = n / 2 + 1;
                    } else if inplace && matches!(kind, R2C | C2R) {
                        minimum = (n / 2 + 1).checked_mul(2).ok_or(OVERFLOW)?;
                    }
                }
                let embed = if let Some(embed) = embeds[s] {
                    let value = length(embed[axis])?;
                    if value < minimum {
                        return Err(Error::InvalidArg("an embedding length is smaller than the transform length."));
                    }
                    value
                } else {
                    minimum
                };
                if axis > 0 {
                    stride = stride.checked_mul(embed).ok_or(OVERFLOW)?;
                }
            }
            Ok(strides)
        };
        let strides = [side(0)?, side(1)?];
        let distances = [distance(distances[0], batch)?, distance(distances[1], batch)?];
        Ok(Self { lengths, strides, batch, distances })
    }

    pub fn guru<T>(dims: &[super::advanced::FftwDim<T>], batch_dim: super::advanced::FftwDim<T>) -> Result<Self, Error>
    where
        T: Copy + TryInto<usize>,
    {
        let mut lengths = Vec::with_capacity(dims.len());
        let mut input = Vec::with_capacity(dims.len());
        let mut output = Vec::with_capacity(dims.len());
        for dim in dims {
            let n = length(dim.n)?;
            lengths.push(n);
            input.push(step(dim.is, n > 1)?);
            output.push(step(dim.os, n > 1)?);
        }
        let batch = length(batch_dim.n)?;
        let distances = [distance(batch_dim.is, batch)?, distance(batch_dim.os, batch)?];
        Ok(Self { lengths, strides: [input, output], batch, distances })
    }

    pub fn compatible(&self, elem: [usize; 2], real: bool) -> bool {
        let equal_bytes = |a: usize, b: usize| a as u128 * elem[0] as u128 == b as u128 * elem[1] as u128;
        let last = self.lengths.len() - 1;
        (self.batch == 1 || equal_bytes(self.distances[0], self.distances[1]))
            && (0..last).all(|d| self.lengths[d] == 1 || equal_bytes(self.strides[0][d], self.strides[1][d]))
            && (self.lengths[last] == 1
                || if real {
                    self.strides[0][last] == 1 && self.strides[1][last] == 1
                } else {
                    self.strides[0][last] == self.strides[1][last]
                })
    }

    /// Bytes touched on this side of the transform and whether they include gaps.
    pub fn extent(&self, side: usize, kind: u32, elem: usize) -> Result<(usize, bool), Error> {
        let mut axes: Vec<_> = self.lengths.iter().copied().zip(self.strides[side].iter().copied()).collect();
        if hermitian(kind, side)
            && let Some((n, _)) = axes.last_mut()
        {
            *n = *n / 2 + 1;
        }
        axes.push((self.batch, self.distances[side]));
        let mut extent = 1usize;
        for &(n, stride) in &axes {
            extent = extent.checked_add((n - 1).checked_mul(stride).ok_or(OVERFLOW)?).ok_or(OVERFLOW)?;
        }
        let bytes = extent.checked_mul(elem).filter(|&n| n <= isize::MAX as usize).ok_or(OVERFLOW)?;
        if side == 0 {
            return Ok((bytes, false));
        }
        let count = axes.iter().try_fold(1usize, |total, &(n, _)| total.checked_mul(n)).ok_or(OVERFLOW)?;
        if count > extent || !unaliased(axes) {
            return Err(Error::InvalidArg("aliased output data layouts are not accepted."));
        }
        Ok((bytes, count != extent))
    }
}

fn hermitian(kind: u32, side: usize) -> bool {
    (kind == R2C && side == 1) || (kind == C2R && side == 0)
}

fn length(v: impl TryInto<usize>) -> Result<usize, Error> {
    v.try_into().ok().filter(|&v| v > 0).ok_or(Error::InvalidArg("length(s) and batch(es) must be strictly positive."))
}

fn step(stride: impl TryInto<usize>, used: bool) -> Result<usize, Error> {
    if !used {
        return Ok(1);
    }
    match stride.try_into() {
        Err(_) => Err(Error::Unsupported("negative strides or distances are not supported.")),
        Ok(0) => Err(Error::InvalidArg("nontrivial strides and distances must not be zero.")),
        Ok(stride) => Ok(stride),
    }
}

fn distance(stride: impl TryInto<usize>, batch: usize) -> Result<usize, Error> {
    if batch == 1 { Ok(0) } else { step(stride, true) }
}

/// For regular layouts, each stride starts after the span of faster axes. Irregular layouts
/// alias exactly when a bounded difference of two index vectors has offset zero.
fn unaliased(mut axes: Vec<(usize, usize)>) -> bool {
    axes.retain(|&(n, _)| n > 1);
    axes.sort_by_key(|&(_, stride)| stride);
    let mut span = 0;
    if axes.iter().all(|&(n, stride)| {
        let disjoint = stride > span;
        span += (n - 1) * stride;
        disjoint
    }) {
        return true;
    }

    // Search the two shortest axes and solve the two remaining coefficients together.
    axes.sort_by_key(|&(n, _)| std::cmp::Reverse(n));
    let (m, a) = axes[0];
    let (n, b) = axes[1];
    let (g, x, y) = bezout(a as i128, b as i128);
    let (sa, sb) = (b as i128 / g, a as i128 / g);
    let (m, n) = ((m - 1) as i128, (n - 1) as i128);
    if m >= sa && n >= sb {
        return false;
    }
    let &(p, c) = axes.get(2).unwrap_or(&(1, 0));
    let &(q, d) = axes.get(3).unwrap_or(&(1, 0));
    for u in 0..p as i128 {
        for v in -(q as i128 - 1)..q as i128 {
            if u == 0 && v == 0 {
                continue;
            }
            let target = u * c as i128 + v * d as i128;
            if target % g != 0 {
                continue;
            }
            let (x0, y0) = (x * (target / g), y * (target / g));
            // All solutions have x = x0 + sa*t, y = y0 - sb*t.
            let low = (-(m + x0).div_euclid(sa)).max(-(n - y0).div_euclid(sb));
            let high = (m - x0).div_euclid(sa).min((y0 + n).div_euclid(sb));
            if low <= high {
                return false;
            }
        }
    }
    true
}

/// Positive gcd and coefficients such that a*x + b*y = gcd.
fn bezout(mut a: i128, mut b: i128) -> (i128, i128, i128) {
    let (mut x, mut y, mut u, mut v) = (1, 0, 0, 1);
    while b != 0 {
        let q = a / b;
        (a, b) = (b, a % b);
        (x, u) = (u, x - q * u);
        (y, v) = (v, y - q * v);
    }
    (a, x, y)
}

#[cfg(test)]
#[path = "../../../../tests/unit/zlocm-fft/hipfftw_layout.rs"]
mod tests;
