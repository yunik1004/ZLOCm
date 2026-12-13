// zlocm's HIP runtime (zlocm-hip, linked into the test binary) as the libamdhip64 zlocm's MIOpen runs MIOpen's
// assembly kernels through (`conv/asm.rs`): the functions it resolves from the process are kept in the binary, and
// exported with -rdynamic (see zlocm-dnn's build.rs), by referencing them here. Included textually by
// common/dnn.rs.

/// Function addresses, shareable in a static.
pub struct Keep<const N: usize>(pub [*const (); N]);
// SAFETY: the addresses are only kept, never called through here.
unsafe impl<const N: usize> Sync for Keep<N> {}

/// The HIP functions zlocm's MIOpen resolves, referenced.
#[used]
pub static KEEP_HIP: Keep<5> = Keep([
    amdhip64::hipModuleLoadData as *const (),
    amdhip64::hipModuleGetFunction as *const (),
    amdhip64::hipExtModuleLaunchKernel as *const (),
    amdhip64::hipGetDevice as *const (),
    amdhip64::hipSetDevice as *const (),
]);
