//! hipBLASLt algorithms as cuBLASLt configurations: a hipBLASLt algorithm holds hipBLASLt's solution index in its
//! first 4 bytes (`getIndexFromAlgo` reads it there, as hipBLASLt's does) and the configuration's runtime fields in
//! its spare bytes, so an algorithm or an index means the same configuration in every process (TunableOp saves
//! indices and runs them later).
//!
//! The index is a mixed-radix number of the configuration's static fields (cuBLASLt's algorithm id, tile, stages,
//! inner shape and cluster shape): non-negative and below 2^31 for every algorithm id below 173. The runtime fields
//! (split-K count, reduction scheme, CTA swizzling, custom option) are in bytes 4 to 7 and 9 to 11; byte 8 is
//! hipBLASLt's fallback flag. A configuration is a cuBLASLt algorithm again through `cublasLtMatmulAlgoInit` with
//! the problem's types, then its fields set (`to_lt`).

use crate::nv as lt;
use std::ffi::c_int;
use zlocm_blas_sys::hipblasLtMatmulAlgo_t;

/// `cublasLtMatmulAlgoConfigAttributes_t` values.
const ID: u32 = 0;
const TILE: u32 = 1;
const SPLITK: u32 = 2;
const REDUCTION: u32 = 3;
const SWIZZLE: u32 = 4;
const CUSTOM: u32 = 5;
const STAGES: u32 = 6;
const INNER: u32 = 7;
const CLUSTER: u32 = 8;

/// `cublasLtMatmulAlgoCapAttributes_t` values.
const CAP_TILE_IDS: u32 = 6;
const CAP_STAGES_IDS: u32 = 13;

/// The radices of the index's fields below the algorithm id: above cuBLASLt 13's largest tile (634), stages (38),
/// inner shape (4) and cluster shape (51).
const TILES: i64 = 768;
const STAGE_COUNT: i64 = 48;
const INNERS: i64 = 6;
const CLUSTERS: i64 = 56;

/// A cuBLASLt algorithm configuration.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Config {
    pub id: u32,
    pub tile: u32,
    pub stages: u32,
    pub inner: u32,
    pub cluster: u32,
    pub splitk: u32,
    pub reduction: u32,
    pub swizzle: u32,
    pub custom: u32,
}

/// The types of a problem, cuBLASLt's values: compute, scale, A, B, C, D.
pub type Types = [u32; 6];

fn get(lt: &lt::Lt, a: &lt::Algo, attr: u32) -> u32 {
    let (mut v, mut n) = (0u64, 0);
    let size = if attr == INNER || attr == CLUSTER { 2 } else { 4 };
    // SAFETY: a cuBLASLt algorithm; `size` bytes are the attribute's.
    unsafe { (lt.cublasLtMatmulAlgoConfigGetAttribute)(a, attr, (&raw mut v).cast(), size, &mut n) };
    v as u32
}

fn set(lt: &lt::Lt, a: &mut lt::Algo, attr: u32, v: u32) -> bool {
    let size = if attr == INNER || attr == CLUSTER { 2 } else { 4 };
    let v = v as u64;
    // SAFETY: as `get`; the value's low bytes are its little-endian value.
    unsafe { (lt.cublasLtMatmulAlgoConfigSetAttribute)(a, attr, (&raw const v).cast(), size) == 0 }
}

impl Config {
    /// The configuration of a cuBLASLt algorithm.
    pub fn of(lt: &lt::Lt, a: &lt::Algo) -> Self {
        Self {
            id: get(lt, a, ID),
            tile: get(lt, a, TILE),
            stages: get(lt, a, STAGES),
            inner: get(lt, a, INNER),
            cluster: get(lt, a, CLUSTER),
            splitk: get(lt, a, SPLITK),
            reduction: get(lt, a, REDUCTION),
            swizzle: get(lt, a, SWIZZLE),
            custom: get(lt, a, CUSTOM),
        }
    }

    /// Its index, if its fields fit.
    pub fn index(&self) -> Option<c_int> {
        let fits = |v: u32, r: i64| (i64::from(v) < r).then_some(i64::from(v));
        let i = ((((i64::from(self.id) * TILES + fits(self.tile, TILES)?) * STAGE_COUNT
            + fits(self.stages, STAGE_COUNT)?)
            * INNERS
            + fits(self.inner, INNERS)?)
            * CLUSTERS)
            + fits(self.cluster, CLUSTERS)?;
        c_int::try_from(i).ok()
    }

    /// The configuration of an index, with its runtime fields cuBLASLt's defaults; None for a negative index.
    pub fn of_index(i: c_int) -> Option<Self> {
        let mut i = i64::from(u32::try_from(i).ok()?);
        let mut digit = |r: i64| {
            let d = i % r;
            i /= r;
            d as u32
        };
        let (cluster, inner, stages, tile) = (digit(CLUSTERS), digit(INNERS), digit(STAGE_COUNT), digit(TILES));
        Some(Self { id: i as u32, tile, stages, inner, cluster, splitk: 1, ..Default::default() })
    }

    /// The hipBLASLt algorithm, if the configuration has an index.
    pub fn to_hip(self, workspace: usize) -> Option<hipblasLtMatmulAlgo_t> {
        let mut data = [0u8; 16];
        data[..4].copy_from_slice(&self.index()?.to_le_bytes());
        data[4..6].copy_from_slice(&u16::try_from(self.splitk).ok()?.to_le_bytes());
        data[6] = u8::try_from(self.reduction).ok()?;
        data[7] = u8::try_from(self.swizzle).ok()?;
        if self.custom >= 1 << 24 {
            return None;
        }
        data[9..12].copy_from_slice(&self.custom.to_le_bytes()[..3]);
        Some(hipblasLtMatmulAlgo_t { data, max_workspace_bytes: workspace })
    }

    /// The configuration of a hipBLASLt algorithm; None for a negative index. A split-K count of 0 is 1.
    pub fn of_hip(a: &hipblasLtMatmulAlgo_t) -> Option<Self> {
        let d = &a.data;
        let mut c = Self::of_index(c_int::from_le_bytes(d[..4].try_into().ok()?))?;
        c.splitk = u32::from(u16::from_le_bytes([d[4], d[5]])).max(1);
        c.reduction = d[6].into();
        c.swizzle = d[7].into();
        c.custom = u32::from_le_bytes([d[9], d[10], d[11], 0]);
        Some(c)
    }

    /// The cuBLASLt algorithm of the configuration for a problem of `types`, if cuBLASLt has its id for them and
    /// takes its fields.
    pub fn to_lt(self, lt: &lt::Lt, h: lt::Handle, [compute, scale, a, b, c, d]: Types) -> Option<lt::Algo> {
        let mut algo = lt::Algo::default();
        let id = c_int::try_from(self.id).ok()?;
        // SAFETY: the caller's live handle; cuBLASLt writes the algorithm.
        if unsafe { (lt.cublasLtMatmulAlgoInit)(h, compute, scale, a, b, c, d, id, &mut algo) } != 0 {
            return None;
        }
        let fields = [
            (TILE, self.tile),
            (STAGES, self.stages),
            (INNER, self.inner),
            (CLUSTER, self.cluster),
            (SPLITK, self.splitk.max(1)),
            (REDUCTION, self.reduction),
            (SWIZZLE, self.swizzle),
            (CUSTOM, self.custom),
        ];
        fields.iter().all(|&(attr, v)| set(lt, &mut algo, attr, v)).then_some(algo)
    }
}

/// A capability of an algorithm that is a list of 4-byte values (tiles, stages); `[0]` (undefined: cuBLASLt picks)
/// for an empty list.
fn cap_list(lt: &lt::Lt, a: &lt::Algo, cap: u32) -> Vec<u32> {
    let mut n = 0usize;
    // SAFETY: a size query, then the list into a buffer of that size.
    unsafe { (lt.cublasLtMatmulAlgoCapGetAttribute)(a, cap, std::ptr::null_mut(), 0, &mut n) };
    let mut v = vec![0u32; n / 4];
    if !v.is_empty() {
        let size = v.len() * 4;
        // SAFETY: as above.
        unsafe { (lt.cublasLtMatmulAlgoCapGetAttribute)(a, cap, v.as_mut_ptr().cast(), size, &mut n) };
    }
    if v.is_empty() { vec![0] } else { v }
}

/// Every configuration cuBLASLt has for problems of `types` (each algorithm id with each of its tiles and stages,
/// the runtime fields their defaults), in index order: hipBLASLt's `getAllAlgos`, which lists every solution of its
/// library for the types.
pub fn all(lt: &lt::Lt, h: lt::Handle, types: Types) -> Vec<Config> {
    let [compute, scale, a, b, c, d] = types;
    let mut ids = vec![0 as c_int; 1024];
    let mut n = 0;
    // SAFETY: the caller's live handle; cuBLASLt writes at most `ids.len()` ids.
    let s = unsafe {
        (lt.cublasLtMatmulAlgoGetIds)(h, compute, scale, a, b, c, d, ids.len() as c_int, ids.as_mut_ptr(), &mut n)
    };
    if s != 0 {
        return Vec::new();
    }
    ids.truncate(n.clamp(0, 1024) as usize);
    ids.sort_unstable();
    let mut out = Vec::new();
    for id in ids {
        let base = Config { id: id as u32, splitk: 1, ..Default::default() };
        let Some(algo) = base.to_lt(lt, h, types) else { continue };
        for tile in cap_list(lt, &algo, CAP_TILE_IDS) {
            for stages in cap_list(lt, &algo, CAP_STAGES_IDS) {
                let c = Config { tile, stages, ..base };
                if c.index().is_some() {
                    out.push(c);
                }
            }
        }
    }
    out
}

/// The cuBLASLt scale type of a cuBLASLt compute type: the type of alpha and beta hipBLASLt's `getAllAlgos` takes
/// for it.
pub fn scale_of(compute: u32) -> u32 {
    const R_16F: u32 = 2;
    const R_32F: u32 = 0;
    const R_64F: u32 = 1;
    const R_32I: u32 = 10;
    match compute {
        64 | 65 => R_16F, // CUBLAS_COMPUTE_16F, _PEDANTIC
        70 | 71 => R_64F, // CUBLAS_COMPUTE_64F, _PEDANTIC
        72 | 73 => R_32I, // CUBLAS_COMPUTE_32I, _PEDANTIC
        _ => R_32F,       // CUBLAS_COMPUTE_32F and its fast forms
    }
}
