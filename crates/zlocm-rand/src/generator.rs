//! A rocRAND generator (the object behind both `rocrand_generator` and `hiprandGenerator_t`) with rocRAND's
//! semantics (`library/src/rng/*.hpp`): which settings and outputs each type takes, the statuses it answers, and
//! when its state is made again.
//!
//! Every type runs rocRAND 7.2.4's engines and generation kernels compiled for NVIDIA (`cu/rand.cu`), launched with
//! the grid rocRAND gives a device its tuning tables do not list (gfx950's case), with rocRAND's seeding, offsets and
//! bookkeeping between calls, so the numbers are rocRAND's:
//!
//! - Threefry and PHILOX4_32_10 are made from the seed and the position of their next number;
//! - XORWOW, MRG32K3A, MRG31K3P and LFSR113 keep 131072 engines in device memory and the index of the next one;
//! - MTGP32 keeps 512 engines (one a block), made from the seed and MTGP32's parameter sets;
//! - MT19937 keeps 8192 engines, each the seed's jumped ahead with rocRAND's jump table, and the inputs left over;
//! - the Sobol types take the direction vectors (cuRAND's, which are rocRAND's; see `tables`) and their position.
//!
//! A host generator writes host memory: the generation runs on the device into memory of the same alignment modulo
//! 256 (which decides how rocRAND's kernels split the output) and is copied back before the call returns.

use crate::discrete::{LAMBDA_THRESHOLD_HUGE, PoissonTable};
use crate::gpu::{self, Scratch, Status};
use crate::tables;
use std::ffi::c_void;
use zlocm_cuda::{CUdeviceptr, CUstream};
use zlocm_rand_sys::rocrand_ordering::*;
use zlocm_rand_sys::rocrand_rng_type::*;
use zlocm_rand_sys::rocrand_status::*;
use zlocm_rand_sys::{rocrand_discrete_distribution_st, rocrand_ordering, rocrand_rng_type};

/// What a generation call asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    U8,
    U16,
    U32,
    U64,
    F16,
    F32,
    F64,
    NormalF16,
    NormalF32,
    NormalF64,
    LogNormalF16,
    LogNormalF32,
    LogNormalF64,
    Poisson,
}

impl Kind {
    /// Bytes of a value.
    pub fn size(self) -> usize {
        match self {
            Kind::U8 => 1,
            Kind::U16 | Kind::F16 | Kind::NormalF16 | Kind::LogNormalF16 => 2,
            Kind::U32 | Kind::F32 | Kind::NormalF32 | Kind::LogNormalF32 | Kind::Poisson => 4,
            Kind::U64 | Kind::F64 | Kind::NormalF64 | Kind::LogNormalF64 => 8,
        }
    }

    /// The kind's part of a kernel name.
    fn name(self) -> &'static str {
        match self {
            Kind::U8 => "u8",
            Kind::U16 => "u16",
            Kind::U32 => "u32",
            Kind::U64 => "u64",
            Kind::F16 => "f16",
            Kind::F32 => "f32",
            Kind::F64 => "f64",
            Kind::NormalF16 => "normal_f16",
            Kind::NormalF32 => "normal_f32",
            Kind::NormalF64 => "normal_f64",
            Kind::LogNormalF16 => "lognormal_f16",
            Kind::LogNormalF32 => "lognormal_f32",
            Kind::LogNormalF64 => "lognormal_f64",
            Kind::Poisson => "poisson",
        }
    }
}

/// Engines of XORWOW, MRG32K3A, MRG31K3P and LFSR113: rocRAND's grid of 512 blocks of 256 threads, one engine a
/// thread.
const ENGINES: u32 = 512 * 256;
/// Blocks of a Threefry or PHILOX4_32_10 launch.
const COUNTER_BLOCKS: u32 = 1024;
/// MTGP32's engines, one a block of 256 threads.
const MTGP32_ENGINES: u32 = 512;
/// Bytes of an MTGP32 engine (`rocrand_state_mtgp32`).
const MTGP32_STATE_BYTES: usize = 4312;
/// MT19937's grid: blocks of 256 threads, and the engines (eight threads an engine) of its 32-bit words each.
const MT19937_BLOCKS: u32 = 256;
const MT19937_THREADS: u64 = 256 * MT19937_BLOCKS as u64;
const MT19937_ENGINES: u32 = 256 * MT19937_BLOCKS / 8;
const MT19937_N: usize = 624;
/// MT19937's jump table (`rocrand_h_mt19937_jump`, from `cu/src/rocrand_mt19937_precomputed.cpp`).
static MT19937_JUMP: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/mt19937_jump.bin"));

/// A generator made from its seed and the position of its next number (the four Threefry ones, PHILOX4_32_10): its
/// kernels' prefix, whether its numbers are 64-bit, and the maximum input width of its double normals (2 for
/// Threefry2x32, which has fewer than the 4 the functor takes).
#[derive(Clone, Copy, Debug)]
struct Counter {
    name: &'static str,
    wide: bool,
    double_normal_width: u32,
}

/// A generator of one engine a thread in device memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stateful {
    Xorwow,
    Mrg32k3a,
    Mrg31k3p,
    Lfsr113,
}

impl Stateful {
    fn name(self) -> &'static str {
        match self {
            Stateful::Xorwow => "xorwow",
            Stateful::Mrg32k3a => "mrg32k3a",
            Stateful::Mrg31k3p => "mrg31k3p",
            Stateful::Lfsr113 => "lfsr113",
        }
    }

    /// Bytes of an engine (checked in `cu/rand.cu`).
    fn state_bytes(self) -> usize {
        if self == Stateful::Lfsr113 { 32 } else { 24 }
    }
}

#[derive(Debug)]
enum Backend {
    Counter {
        family: Counter,
        position: u64,
    },
    /// The engines and the index of the next.
    Stateful {
        engine: Stateful,
        engines: CUdeviceptr,
        start: u32,
    },
    Mtgp32 {
        engines: CUdeviceptr,
    },
    /// The octo engines' state, the index of the next unused input across them (0: none left), and the input width
    /// of the previous generation.
    Mt19937 {
        engines: CUdeviceptr,
        start_input: u32,
        prev_input_width: u32,
    },
    /// The direction vectors of the generator's dimensions in device memory, and the position of the next point.
    Sobol {
        wide: bool,
        scrambled: bool,
        vectors: CUdeviceptr,
        position: u32,
    },
}

/// rocRAND's generator.
#[derive(Debug)]
pub struct Generator {
    rng: rocrand_rng_type::Type,
    host: bool,
    stream: CUstream,
    seed: u64,
    seed4: [u32; 4],
    offset: u64,
    dimensions: u32,
    initialized: bool,
    backend: Backend,
    poisson: PoissonTable,
}

impl std::fmt::Debug for PoissonTable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PoissonTable")
    }
}

/// The value of a half's bits.
pub fn half_to_f64(bits: u16) -> f64 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exponent = i32::from((bits >> 10) & 0x1f);
    let mantissa = f64::from(bits & 0x3ff);
    sign * match exponent {
        0 => mantissa * 2f64.powi(-24),
        31 if mantissa == 0.0 => f64::INFINITY,
        31 => f64::NAN,
        e => (1.0 + mantissa / 1024.0) * 2f64.powi(e - 15),
    }
}

fn is_quasi(rng: rocrand_rng_type::Type) -> bool {
    rng >= ROCRAND_RNG_QUASI_DEFAULT
}

impl Generator {
    /// A generator of `rng` (`host`: writing host memory), or `ROCRAND_STATUS_TYPE_ERROR` for an unknown type.
    pub fn new(rng: rocrand_rng_type::Type, host: bool) -> Result<Box<Self>, Status> {
        let rng = match rng {
            ROCRAND_RNG_PSEUDO_DEFAULT => ROCRAND_RNG_PSEUDO_XORWOW,
            ROCRAND_RNG_QUASI_DEFAULT => ROCRAND_RNG_QUASI_SOBOL32,
            r => r,
        };
        let counter = |name, wide, double_normal_width| Backend::Counter {
            family: Counter { name, wide, double_normal_width },
            position: 0,
        };
        let stateful = |engine| Backend::Stateful { engine, engines: 0, start: 0 };
        let sobol = |wide, scrambled| Backend::Sobol { wide, scrambled, vectors: 0, position: 0 };
        let backend = match rng {
            ROCRAND_RNG_PSEUDO_XORWOW => stateful(Stateful::Xorwow),
            ROCRAND_RNG_PSEUDO_MRG32K3A => stateful(Stateful::Mrg32k3a),
            ROCRAND_RNG_PSEUDO_MRG31K3P => stateful(Stateful::Mrg31k3p),
            ROCRAND_RNG_PSEUDO_LFSR113 => stateful(Stateful::Lfsr113),
            ROCRAND_RNG_PSEUDO_MTGP32 => Backend::Mtgp32 { engines: 0 },
            ROCRAND_RNG_PSEUDO_MT19937 => Backend::Mt19937 { engines: 0, start_input: 0, prev_input_width: 0 },
            ROCRAND_RNG_PSEUDO_PHILOX4_32_10 => counter("philox4x32_10", false, 4),
            ROCRAND_RNG_PSEUDO_THREEFRY2_32_20 => counter("threefry2x32_20", false, 2),
            ROCRAND_RNG_PSEUDO_THREEFRY2_64_20 => counter("threefry2x64_20", true, 4),
            ROCRAND_RNG_PSEUDO_THREEFRY4_32_20 => counter("threefry4x32_20", false, 4),
            ROCRAND_RNG_PSEUDO_THREEFRY4_64_20 => counter("threefry4x64_20", true, 4),
            ROCRAND_RNG_QUASI_SOBOL32 => sobol(false, false),
            ROCRAND_RNG_QUASI_SCRAMBLED_SOBOL32 => sobol(false, true),
            ROCRAND_RNG_QUASI_SOBOL64 => sobol(true, false),
            ROCRAND_RNG_QUASI_SCRAMBLED_SOBOL64 => sobol(true, true),
            _ => return Err(ROCRAND_STATUS_TYPE_ERROR),
        };
        Ok(Box::new(Self {
            rng,
            host,
            stream: std::ptr::null_mut(),
            seed: match rng {
                ROCRAND_RNG_PSEUDO_MRG31K3P | ROCRAND_RNG_PSEUDO_MRG32K3A => 12345,
                _ => 0,
            },
            seed4: [2, 8, 16, 128],
            offset: 0,
            dimensions: 1,
            initialized: false,
            backend,
            poisson: PoissonTable::default(),
        }))
    }

    /// Sets the seed (ignored by the quasi-random types; 0 is the default seed for the MRG types; LFSR113 makes its
    /// four seeds from it as rocRAND does).
    pub fn set_seed(&mut self, seed: u64) {
        match self.rng {
            ROCRAND_RNG_PSEUDO_MRG31K3P | ROCRAND_RNG_PSEUDO_MRG32K3A => {
                self.seed = if seed == 0 { 12345 } else { seed }
            }
            ROCRAND_RNG_PSEUDO_LFSR113 => {
                let mut s = [seed as u32, (seed >> 16) as u32, (seed >> 32) as u32, (seed >> 48) as u32];
                if s[0] < 2 {
                    s[0] += 2;
                }
                if s[1] < 8 {
                    s[1] += 8;
                }
                self.seed4 = s;
            }
            r if is_quasi(r) => return,
            _ => self.seed = seed,
        }
        self.initialized = false;
    }

    /// Sets LFSR113's four seeds, each raised to its minimum by adding it; `ROCRAND_STATUS_TYPE_ERROR` on the others.
    pub fn set_seed_uint4(&mut self, seed: [u32; 4]) -> Status {
        if self.rng != ROCRAND_RNG_PSEUDO_LFSR113 {
            return ROCRAND_STATUS_TYPE_ERROR;
        }
        let mut s = seed;
        for (v, min) in s.iter_mut().zip([2, 8, 16, 128]) {
            if *v < min {
                *v += min;
            }
        }
        self.seed4 = s;
        self.initialized = false;
        ROCRAND_STATUS_SUCCESS
    }

    /// Sets the offset; `ROCRAND_STATUS_TYPE_ERROR` on MTGP32 and MT19937.
    pub fn set_offset(&mut self, offset: u64) -> Status {
        if matches!(self.rng, ROCRAND_RNG_PSEUDO_MTGP32 | ROCRAND_RNG_PSEUDO_MT19937) {
            return ROCRAND_STATUS_TYPE_ERROR;
        }
        self.offset = offset;
        self.initialized = false;
        ROCRAND_STATUS_SUCCESS
    }

    /// Sets the ordering among those the type supports, else `ROCRAND_STATUS_OUT_OF_RANGE` (a host generator has
    /// no dynamic ordering). Every ordering runs the same grid here, as on a device rocRAND's tuning tables do not
    /// list.
    pub fn set_order(&mut self, order: rocrand_ordering::Type) -> Status {
        let supported: &[rocrand_ordering::Type] = match self.rng {
            r if is_quasi(r) => &[ROCRAND_ORDERING_QUASI_DEFAULT],
            ROCRAND_RNG_PSEUDO_XORWOW => &[
                ROCRAND_ORDERING_PSEUDO_DEFAULT,
                ROCRAND_ORDERING_PSEUDO_DYNAMIC,
                ROCRAND_ORDERING_PSEUDO_BEST,
                ROCRAND_ORDERING_PSEUDO_LEGACY,
                ROCRAND_ORDERING_PSEUDO_SEEDED,
            ],
            ROCRAND_RNG_PSEUDO_MT19937 => {
                &[ROCRAND_ORDERING_PSEUDO_DEFAULT, ROCRAND_ORDERING_PSEUDO_BEST, ROCRAND_ORDERING_PSEUDO_LEGACY]
            }
            _ => &[
                ROCRAND_ORDERING_PSEUDO_DEFAULT,
                ROCRAND_ORDERING_PSEUDO_DYNAMIC,
                ROCRAND_ORDERING_PSEUDO_BEST,
                ROCRAND_ORDERING_PSEUDO_LEGACY,
            ],
        };
        if (self.host && order == ROCRAND_ORDERING_PSEUDO_DYNAMIC) || !supported.contains(&order) {
            return ROCRAND_STATUS_OUT_OF_RANGE;
        }
        self.initialized = false;
        ROCRAND_STATUS_SUCCESS
    }

    /// Sets the dimensions of a quasi-random generator (1 to 20000, else `ROCRAND_STATUS_OUT_OF_RANGE`);
    /// `ROCRAND_STATUS_TYPE_ERROR` on the others.
    pub fn set_dimensions(&mut self, dimensions: u32) -> Status {
        if !is_quasi(self.rng) {
            return ROCRAND_STATUS_TYPE_ERROR;
        }
        if !(1..=crate::tables::DIMENSIONS as u32).contains(&dimensions) {
            return ROCRAND_STATUS_OUT_OF_RANGE;
        }
        self.dimensions = dimensions;
        self.initialized = false;
        ROCRAND_STATUS_SUCCESS
    }

    /// Sets the stream the generation is ordered in.
    ///
    /// # Safety
    /// `stream` is null or a stream of the current context, alive while the generator uses it.
    pub unsafe fn set_stream(&mut self, stream: CUstream) -> Status {
        self.stream = stream;
        ROCRAND_STATUS_SUCCESS
    }

    /// Makes the generator's state for its seed, offset, ordering and dimensions, unless made since they changed.
    pub fn init(&mut self) -> Status {
        match self.init_impl() {
            Ok(()) => ROCRAND_STATUS_SUCCESS,
            Err(s) => s,
        }
    }

    fn init_impl(&mut self) -> Result<(), Status> {
        if self.initialized {
            return Ok(());
        }
        gpu::ensure_context()?;
        let stream = self.stream;
        match &mut self.backend {
            Backend::Counter { position, .. } => *position = self.offset,
            Backend::Stateful { engine, engines, start } => {
                if *engines == 0 {
                    *engines = gpu::alloc(ENGINES as usize * engine.state_bytes())?;
                }
                *start = (self.offset % u64::from(ENGINES)) as u32;
                let (e, s, size) = (*engines, *start, ENGINES);
                let skip = self.offset / u64::from(ENGINES);
                let grid = ENGINES / 256;
                let kernel = format!("rand_{}_init", engine.name());
                // SAFETY: the engines' memory holds `ENGINES` states; the parameters are the kernels'.
                unsafe {
                    if *engine == Stateful::Lfsr113 {
                        #[repr(C, align(16))]
                        struct Uint4([u32; 4]);
                        let (seeds, skip) = (Uint4(self.seed4), skip as u32);
                        let args = zlocm_kernels::args![e, s, size, seeds, skip];
                        gpu::launch(&kernel, grid, stream, &args)?;
                    } else {
                        let seed = self.seed;
                        let args = zlocm_kernels::args![e, s, size, seed, skip];
                        gpu::launch(&kernel, grid, stream, &args)?;
                    }
                }
            }
            Backend::Mtgp32 { engines } => {
                if *engines == 0 {
                    *engines = gpu::alloc(MTGP32_ENGINES as usize * MTGP32_STATE_BYTES)?;
                }
                let (e, n, seed) = (*engines, MTGP32_ENGINES as i32, self.seed);
                let args = zlocm_kernels::args![e, n, seed];
                // SAFETY: the engines' memory holds `MTGP32_ENGINES` states.
                unsafe { gpu::launch("rand_mtgp32_init", MTGP32_ENGINES / 256, stream, &args)? };
            }
            Backend::Mt19937 { engines, start_input, prev_input_width } => {
                let bytes = MT19937_ENGINES as usize * MT19937_N * 4;
                if *engines == 0 {
                    *engines = gpu::alloc(bytes)?;
                }
                // Each engine jumped ahead from the seed's, then spread over its eight threads' octo engines.
                let unspread = Scratch::new(bytes, stream)?;
                let jump = Scratch::new(MT19937_JUMP.len(), stream)?;
                gpu::upload(jump.ptr, MT19937_JUMP, stream)?;
                let (u, seed, j, e) = (unspread.ptr, self.seed, jump.ptr, *engines);
                let args = zlocm_kernels::args![u, seed, j];
                // SAFETY: `u` holds `MT19937_ENGINES` engines of `MT19937_N` words, `j` the jump table.
                unsafe { gpu::launch_grid("rand_mt19937_jump", (MT19937_ENGINES, 1), 128, stream, &args)? };
                let args = zlocm_kernels::args![e, u];
                // SAFETY: `e` holds as many words as `u`.
                unsafe { gpu::launch("rand_mt19937_init", MT19937_BLOCKS, stream, &args)? };
                *start_input = 0;
                *prev_input_width = 0;
            }
            Backend::Sobol { wide, scrambled, vectors, position } => {
                // The vectors of the generator's dimensions, which rocRAND also takes for the scramble constants
                // (see `generate_device`).
                let words = self.dimensions as usize * if *wide { 64 } else { 32 };
                let _ = gpu::free(std::mem::take(vectors));
                *vectors = gpu::alloc(words * if *wide { 8 } else { 4 })?;
                let missing = || {
                    zlocm_entry::warn_once("zlocm-rand: cuRAND's Sobol direction vectors are unavailable");
                    ROCRAND_STATUS_INTERNAL_ERROR
                };
                match (*wide, *scrambled) {
                    (false, false) => gpu::upload(*vectors, &tables::vectors32().ok_or_else(missing)?[..words], stream),
                    (false, true) => {
                        gpu::upload(*vectors, &tables::scrambled_vectors32().ok_or_else(missing)?[..words], stream)
                    }
                    (true, false) => gpu::upload(*vectors, &tables::vectors64().ok_or_else(missing)?[..words], stream),
                    (true, true) => {
                        gpu::upload(*vectors, &tables::scrambled_vectors64().ok_or_else(missing)?[..words], stream)
                    }
                }?;
                *position = self.offset as u32;
            }
        }
        self.initialized = true;
        Ok(())
    }

    /// Generates `n` values of `kind` into `data` (device memory, or host memory for a host generator); `a` and `b`
    /// are the mean and standard deviation of the normal kinds, `a` the lambda of the Poisson one.
    ///
    /// # Safety
    /// `data`, when not null, is writable for `n` values of `kind`.
    pub unsafe fn generate(&mut self, data: *mut c_void, n: usize, kind: Kind, a: f64, b: f64) -> Status {
        // SAFETY: the caller's.
        match unsafe { self.generate_impl(data, n, kind, a, b) } {
            Ok(()) => ROCRAND_STATUS_SUCCESS,
            Err(s) => s,
        }
    }

    unsafe fn generate_impl(&mut self, data: *mut c_void, n: usize, kind: Kind, a: f64, b: f64) -> Result<(), Status> {
        let wide = match &self.backend {
            Backend::Counter { family, .. } => family.wide,
            Backend::Sobol { wide, .. } => *wide,
            _ => false,
        };
        if kind == Kind::U64 && !wide {
            return Err(ROCRAND_STATUS_TYPE_ERROR);
        }
        if is_quasi(self.rng) && !n.is_multiple_of(self.dimensions as usize) {
            return Err(ROCRAND_STATUS_LENGTH_NOT_MULTIPLE);
        }
        self.init_impl()?;
        if data.is_null() {
            return Ok(());
        }
        if !self.host {
            return self.generate_device(data as CUdeviceptr, n, kind, a, b);
        }
        let bytes = n * kind.size();
        let scratch = Scratch::new(bytes + 256, self.stream)?;
        let dst = scratch.ptr + (data as usize % 256) as u64;
        self.generate_device(dst, n, kind, a, b)?;
        // SAFETY: `data` is the caller's host memory of `bytes`.
        unsafe { gpu::download(data, dst, bytes, self.stream) }
    }

    fn generate_device(&mut self, dst: CUdeviceptr, n: usize, kind: Kind, a: f64, b: f64) -> Result<(), Status> {
        let stream = self.stream;
        let mut a = a;
        let mut dis = no_distribution();
        let mut name = kind.name();
        // rocRAND's normal approximation above its threshold, else its table (an alias table, or for Sobol the CDF).
        if kind == Kind::Poisson {
            if a > LAMBDA_THRESHOLD_HUGE {
                name = "poisson_huge";
            } else {
                dis = self.poisson.get(a, stream)?;
                a = 0.0;
            }
        }
        match &mut self.backend {
            Backend::Counter { family, position } => {
                let (seed, offset) = (self.seed, *position);
                let kernel = format!("rand_{}_{name}", family.name);
                let args = zlocm_kernels::args![seed, offset, dst, n, a, b, dis];
                // SAFETY: `dst` holds `n` values of `kind`; the parameters are the kernel's.
                unsafe { gpu::launch(&kernel, COUNTER_BLOCKS, stream, &args)? };
                let (input, output) = functor_widths(family.wide, family.double_normal_width, kind);
                *position = position.wrapping_add(n.div_ceil(output as usize) as u64 * u64::from(input));
            }
            Backend::Stateful { engine, engines, start } => {
                let kernel = format!("rand_{}_{name}", engine.name());
                let (e, s) = (*engines, *start);
                let args = zlocm_kernels::args![e, s, dst, n, a, b, dis];
                // SAFETY: as above; the engines are initialized.
                unsafe { gpu::launch(&kernel, ENGINES / 256, stream, &args)? };
                let touched = n.div_ceil(stateful_output_width(kind) as usize) as u64;
                *start = ((u64::from(*start) + touched) % u64::from(ENGINES)) as u32;
            }
            Backend::Mtgp32 { engines } => {
                let kernel = format!("rand_mtgp32_{name}");
                let e = *engines;
                let args = zlocm_kernels::args![e, dst, n, a, b, dis];
                // SAFETY: as above.
                unsafe { gpu::launch(&kernel, MTGP32_ENGINES, stream, &args)? };
            }
            Backend::Mt19937 { engines, start_input, prev_input_width } => {
                // rocRAND's choice between its kernels: a short one taking the inputs left from the last generation
                // when they suffice, else a long one generating more.
                let (input_width, output_width) = functor_widths(false, 4, kind);
                let (iw, ow) = (u64::from(input_width), u64::from(output_width));
                let full_stride = MT19937_THREADS * ((MT19937_N as u64 / 8) / iw);
                let misalignment = (ow - dst / kind.size() as u64 % ow) % ow;
                let head_size = (n as u64).min(misalignment);
                let tail_size = (n as u64 - head_size) % ow;
                let vec_size = (n as u64 - head_size) / ow;
                let extra = u64::from(head_size > 0 || tail_size > 0);
                let mut start = u64::from(*start_input);
                if u64::from(*prev_input_width) != iw && start > 0 {
                    let max_used = start.div_ceil(MT19937_THREADS) * u64::from(*prev_input_width);
                    start = max_used.div_ceil(iw) * MT19937_THREADS;
                    if start >= full_stride {
                        start = 0;
                    }
                }
                let short = start > 0 && start + vec_size + extra <= full_stride;
                let kernel = format!("rand_mt19937_{}_{name}", if short { "short" } else { "long" });
                let (e, s) = (*engines, start as u32);
                let args = zlocm_kernels::args![e, s, dst, n, a, b, dis];
                // SAFETY: as above.
                unsafe { gpu::launch(&kernel, MT19937_BLOCKS, stream, &args)? };
                *start_input = ((start + vec_size + extra) % full_stride) as u32;
                *prev_input_width = input_width;
            }
            Backend::Sobol { wide, scrambled, vectors, position } => {
                let dimensions = self.dimensions;
                let size = n / dimensions as usize;
                let output_per_thread = if kind.size() >= 4 { 1 } else { 4 / kind.size() };
                let blocks = size.div_ceil(256 * output_per_thread).min(4096) as u32;
                let blocks_x = blocks.div_ceil(dimensions).next_power_of_two();
                let prefix = match (*wide, *scrambled) {
                    (false, false) => "sobol32",
                    (false, true) => "scrambled_sobol32",
                    (true, false) => "sobol64",
                    (true, true) => "scrambled_sobol64",
                };
                let kernel = format!("rand_{prefix}_{name}");
                // rocRAND 7.2.4's Sobol generators give their kernel the direction vectors in place of the scramble
                // constants (`sobol_generator_template`'s constructor takes both from `get_direction_vectors`): a
                // scrambled generator's dimension `d` takes the `d`th word of the table as its constant.
                let (v, offset) = (*vectors, *position);
                let args = zlocm_kernels::args![v, v, offset, dst, size, a, b, dis];
                // SAFETY: as above; `v` holds the dimensions' vectors.
                unsafe { gpu::launch_grid(&kernel, (blocks_x, dimensions), 256, stream, &args)? };
                *position = position.wrapping_add(size as u32);
            }
        }
        Ok(())
    }
}

/// No discrete distribution, for the kernels that take none.
fn no_distribution() -> rocrand_discrete_distribution_st {
    rocrand_discrete_distribution_st {
        size: 0,
        offset: 0,
        alias: std::ptr::null_mut(),
        probability: std::ptr::null_mut(),
        cdf: std::ptr::null_mut(),
    }
}

/// The input and output widths of rocRAND's universal functor for `kind` (`distributions.hpp`): how many of the
/// engine's numbers (64-bit when `wide`) it takes and how many values it gives; `double_normal_width` is the maximum
/// input width of the double normals.
fn functor_widths(wide: bool, double_normal_width: u32, kind: Kind) -> (u32, u32) {
    match (wide, kind) {
        (false, Kind::U8) => (1, 4),
        (false, Kind::U16 | Kind::F16 | Kind::NormalF16 | Kind::LogNormalF16) => (1, 2),
        (false, Kind::F64) => (2, 1),
        (false, Kind::NormalF32 | Kind::LogNormalF32) => (2, 2),
        (false, Kind::NormalF64 | Kind::LogNormalF64) if double_normal_width == 2 => (1, 1),
        (false, Kind::NormalF64 | Kind::LogNormalF64) => (4, 2),
        (true, Kind::U8) => (1, 8),
        (true, Kind::U16 | Kind::F16) => (1, 4),
        (true, Kind::U32 | Kind::NormalF16 | Kind::LogNormalF16 | Kind::NormalF32 | Kind::LogNormalF32) => (1, 2),
        (true, Kind::NormalF64 | Kind::LogNormalF64) => (2, 2),
        _ => (1, 1),
    }
}

/// The output width of the functor a stateful generator's kernel applies.
fn stateful_output_width(kind: Kind) -> u32 {
    match kind {
        Kind::U8 => 4,
        Kind::U16 | Kind::F16 => 2,
        Kind::NormalF16 | Kind::NormalF32 | Kind::NormalF64 => 2,
        Kind::LogNormalF16 | Kind::LogNormalF32 | Kind::LogNormalF64 => 2,
        _ => 1,
    }
}

impl Drop for Generator {
    fn drop(&mut self) {
        let memory = match self.backend {
            Backend::Stateful { engines, .. } | Backend::Mtgp32 { engines } | Backend::Mt19937 { engines, .. } => {
                engines
            }
            Backend::Sobol { vectors, .. } => vectors,
            Backend::Counter { .. } => 0,
        };
        let _ = gpu::free(memory);
    }
}
