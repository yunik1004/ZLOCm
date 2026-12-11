//! Reference CPU interpreter: runs the IR's semantics directly (one loop over a wave's lanes, the exec mask as
//! one integer, no subgroup splitting), so a GPU backend that disagrees with it has a lowering bug.

use zlocm_ir::{Backend, CompiledKernel, Kernel, Result, TargetCaps};

pub struct Interp {
    caps: TargetCaps,
}

impl Default for Interp {
    fn default() -> Self {
        // One "subgroup" is a whole wave of any size; LDS is host memory.
        Self { caps: TargetCaps { name: "cpu".into(), subgroup_size: 1, max_shared_per_block: u32::MAX } }
    }
}

struct Compiled {
    name: String,
}

impl CompiledKernel for Compiled {
    fn name(&self) -> &str {
        &self.name
    }
}

impl Backend for Interp {
    fn caps(&self) -> &TargetCaps {
        &self.caps
    }

    fn compile(&self, kernel: &Kernel) -> Result<Box<dyn CompiledKernel>> {
        zlocm_ir::check_fits(kernel, &self.caps)?;
        Ok(Box::new(Compiled { name: kernel.name.clone() }))
    }
}
