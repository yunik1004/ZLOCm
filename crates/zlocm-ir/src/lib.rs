//! The architecture-neutral IR that every source architecture lifts to, and the [`Backend`] interface every
//! execution target implements. A wave of `wave_size` lanes is explicit here; how it maps onto the target's
//! execution width is the backend's business.

pub use zlocm_isa::Profile;

/// A lifted kernel. The instruction set grows with the opcode census.
#[derive(Clone, Debug)]
pub struct Kernel {
    pub name: String,
    /// Lanes per wave of the source code (64 on CDNA, 32 on RDNA).
    pub wave_size: u32,
    /// Static LDS bytes; dynamic LDS is added at launch.
    pub lds_bytes: u32,
    /// Kernarg segment bytes.
    pub kernarg_bytes: u32,
}

/// What an execution target can do; translation fails early, with the reason, on a kernel that needs more.
#[derive(Clone, Debug)]
pub struct TargetCaps {
    pub name: String,
    /// Lanes of the target's execution unit (32 for an NVIDIA warp).
    pub subgroup_size: u32,
    /// Shared memory one block may allocate.
    pub max_shared_per_block: u32,
}

#[derive(Debug)]
pub enum Error {
    /// The kernel needs something the target lacks.
    Unsupported(String),
    /// A backend failure (driver, JIT, ...).
    Backend(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Unsupported(s) => write!(f, "unsupported: {s}"),
            Error::Backend(s) => write!(f, "backend: {s}"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

/// A kernel compiled for one target.
pub trait CompiledKernel: Send + Sync {
    fn name(&self) -> &str;
}

/// An execution target: the CPU interpreter, PTX for one `sm_xx`, ...
pub trait Backend: Send + Sync {
    fn caps(&self) -> &TargetCaps;
    fn compile(&self, kernel: &Kernel) -> Result<Box<dyn CompiledKernel>>;
}

/// The checks every backend shares before compiling.
pub fn check_fits(kernel: &Kernel, caps: &TargetCaps) -> Result<()> {
    if kernel.lds_bytes > caps.max_shared_per_block {
        return Err(Error::Unsupported(format!(
            "{}: LDS {} B exceeds {} shared memory per block {} B",
            kernel.name, kernel.lds_bytes, caps.name, caps.max_shared_per_block
        )));
    }
    if !kernel.wave_size.is_multiple_of(caps.subgroup_size) && !caps.subgroup_size.is_multiple_of(kernel.wave_size) {
        return Err(Error::Unsupported(format!(
            "{}: wave {} does not tile subgroup {}",
            kernel.name, kernel.wave_size, caps.subgroup_size
        )));
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-ir/lib.rs"]
mod tests;
