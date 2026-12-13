//! Translates one AMD GPU kernel into a PTX entry for the CUDA driver's JIT.
//!
//! A wave runs on one warp: with 64 lanes each thread holds two ("halves": thread `l` runs lanes `l` and `l + 32`), so
//! every cross-lane operation stays inside the warp; a wave32 (GFX12) lane is a thread. AMD control flow is scalar, the
//! same for the whole wave, and becomes uniform branches; the exec mask predicates each lane's writes. Every thread
//! keeps its own, identical copy of the scalar registers. A lane mask in a scalar register pair holds half `h`'s lanes
//! in register `h`, at bit `%laneid`: one ballot per half writes it, one AND reads a lane's bit.
//!
//! The entry takes the kernarg segment and the launch geometry. Kernels that read the dispatch pointer also
//! receive the ABI-visible packet alongside that geometry.

mod cluster;
mod cluster_named;
mod gfx12;
mod gfx9;
mod pc_sampling;
mod split;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write};
use zlocm_isa::gfx9::{EXEC, Inst, Operand};
use zlocm_isa::{Family, Profile};
use zlocm_loader::kernel::{Image, Kernel, UserSgpr};

/// The PTX entry's name.
pub const ENTRY: &str = "zlocm_kernel";

/// Size of a published AQL packet.
pub const PACKET_BYTES: usize = 64;
/// Host storage for one logical packet and one ABI-visible dispatch packet.
pub const PACKET_PARAM_BYTES: usize = 2 * PACKET_BYTES;
/// The module constant (a weak `.const .u64`, one for all the parts of a module) holding the factor from SM clocks
/// to the 1 GHz counter AMD's runtime reports `s_memtime` running at (`clockInstructionRate`), as a 32.32 fixed-point
/// number (1.0 until the loader sets it): `s_memtime` reads `%clock64` times it.
pub const CLOCK_SCALE: &str = "zlocm_clock_scale";

/// Bytes of PTX functions past which a module is also given in parts (`Module::parts`): 4 MB, or
/// `ZLOCM_SPLIT_BYTES` (tests set 0, to have every kernel with functions in parts).
fn split_bytes() -> usize {
    static N: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *N.get_or_init(|| std::env::var("ZLOCM_SPLIT_BYTES").ok().and_then(|v| v.parse().ok()).unwrap_or(4 << 20))
}

/// A translated kernel.
#[derive(Clone, Debug)]
pub struct Module {
    /// The whole kernel as one module; empty when it is only in `parts`, its functions being more than
    /// `WHOLE_BYTES` of PTX (RCCL's generic kernels, gigabytes).
    pub ptx: String,
    /// The same kernel in parts, when its functions are more than `split_bytes()` of PTX (torch's dtype-casting ones):
    /// the kernel's module, declaring the functions it calls, then one module per function, declaring its callees.
    /// Each compiles to a relocatable object and their link is the kernel; a function's module depends on that
    /// function (and its callees) alone, so its object serves every kernel calling it. Empty otherwise, and when the
    /// kernel prints `ZLOCM_TRACE` points or uses named barriers.
    pub parts: Vec<String>,
    /// Lanes of one wave, and the threads a wave takes on the GPU.
    pub wave_size: u32,
    pub threads_per_wave: u32,
    /// Static shared memory (LDS) bytes; dynamic LDS is added at launch.
    pub group_segment_bytes: u32,
    /// Bytes of the kernarg parameter.
    pub kernarg_bytes: u32,
    /// Whether the module declares the constant that scales NVIDIA clock ticks to AMD clock ticks.
    pub uses_clock: bool,
    /// Whether LDS is in global memory, for kernels needing more than a block can have on the GPU: the entry takes a
    /// fourth parameter, `ldspool`, the address of a pool of LDS slots (`LdsPool`), and the launch gives it
    /// `LDS_SHARED_BYTES` of shared memory. Each workgroup takes a free slot at its start and gives it back when its
    /// last wave ends.
    pub global_lds: bool,
    /// Whether each clustered workgroup takes a separate cooperative CUDA block.
    pub cluster_blocks: bool,
}

/// The pool of LDS slots a `Module::global_lds` kernel takes its workgroups' LDS from: a header of `u32`s (the
/// number of slots, the bytes between slots, the offset of slot 0), from `LDS_POOL_FLAGS` one word per slot (1
/// while a workgroup has it, 0 when free; all 0 between launches), then the slots, each at least the launch's LDS
/// (the packet's group segment size). Enough slots for every workgroup that can be resident on the GPU at once
/// means a workgroup never waits for one.
pub const LDS_POOL_FLAGS: u32 = 64;

/// Shared memory a `Module::global_lds` kernel takes: its slot's address (`u64`), the slot's number, the waves of
/// the workgroup that have ended, the LDS bytes, and the pool's address (`u64`).
pub const LDS_SHARED_BYTES: u32 = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The kernel needs an instruction or feature the translator lacks.
    Unsupported(String),
    Decode(zlocm_isa::gfx9::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Unsupported(s) => write!(f, "unsupported: {s}"),
            Error::Decode(e) => write!(f, "decode: {e}"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

fn unsupported<T>(what: impl Into<String>) -> Result<T> {
    Err(Error::Unsupported(what.into()))
}

/// Generic-address apertures zlocm gives LDS and scratch (`src_shared_base`, `src_private_base`): above any
/// CUDA virtual address, so a FLAT access tells them apart by the high dword.
pub const SHARED_APERTURE: u64 = 0x0001_0000_0000_0000;
pub const PRIVATE_APERTURE: u64 = 0x0002_0000_0000_0000;

/// 2/pi in binary, as `v_trig_preop_f64` reads it (the table LLVM folds the instruction with).
pub(crate) const TWO_BY_PI: [u32; 37] = [
    0xa2f9836e, 0x4e441529, 0xfc2757d1, 0xf534ddc0, 0xdb629599, 0x3c439041, 0xfe5163ab, 0xdebbc561, 0xb7246e3a,
    0x424dd2e0, 0x06492eea, 0x09d1921c, 0xfe1deb1c, 0xb129a73e, 0xe88235f5, 0x2ebb4484, 0xe99c7026, 0xb45f7e41,
    0x3991d639, 0x835339f4, 0x9c845f8b, 0xbdf9283b, 0x1ff897ff, 0xde05980f, 0xef2f118b, 0x5a0a6d1f, 0x6d367ecf,
    0x27cb09b7, 0x4f463f66, 0x9e5fea2d, 0x7527bac7, 0xebe5f17b, 0x3d0739f7, 0x8a5292ea, 0x6bfb5fb1, 0x1f8d5d08,
    0x56033046,
];

/// Unaligned 16- and 32-bit loads and stores at a generic address, byte by byte (little-endian, as AMD's).
const UNALIGNED: &str = "\
.func (.param .b32 r) zlocm_ld16(.param .b64 a)
{
\t.reg .b64 %a; .reg .b32 %r, %b;
\tld.param.b64 %a, [a]; ld.u8 %r, [%a]; ld.u8 %b, [%a+1]; shl.b32 %b, %b, 8; or.b32 %r, %r, %b;
\tst.param.b32 [r], %r; ret;
}
.func (.param .b32 r) zlocm_ld32(.param .b64 a)
{
\t.reg .b64 %a; .reg .b32 %r, %b;
\tld.param.b64 %a, [a]; ld.u8 %r, [%a]; ld.u8 %b, [%a+1]; shl.b32 %b, %b, 8; or.b32 %r, %r, %b;
\tld.u8 %b, [%a+2]; shl.b32 %b, %b, 16; or.b32 %r, %r, %b; ld.u8 %b, [%a+3]; shl.b32 %b, %b, 24; or.b32 %r, %r, %b;
\tst.param.b32 [r], %r; ret;
}
.func zlocm_st16(.param .b64 a, .param .b32 v)
{
\t.reg .b64 %a; .reg .b32 %v, %b;
\tld.param.b64 %a, [a]; ld.param.b32 %v, [v]; st.u8 [%a], %v; shr.u32 %b, %v, 8; st.u8 [%a+1], %b;
\tret;
}
.func zlocm_st32(.param .b64 a, .param .b32 v)
{
\t.reg .b64 %a; .reg .b32 %v, %b;
\tld.param.b64 %a, [a]; ld.param.b32 %v, [v]; st.u8 [%a], %v; shr.u32 %b, %v, 8; st.u8 [%a+1], %b;
\tshr.u32 %b, %v, 16; st.u8 [%a+2], %b; shr.u32 %b, %v, 24; st.u8 [%a+3], %b;
\tret;
}

";

/// Scalar registers a trapping wave prints.
pub(crate) const TRAP_SGPRS: usize = 24;

/// Translates `kernel`, compiled for `profile`, for NVIDIA `sm_<sm>`. `image` is its code object, where the
/// functions the kernel calls are. Where that is loaded in device memory (what `s_getpc_b64` returns addresses in)
/// is the entry's `codebase` parameter, so the PTX is the same in every process and caches.
pub fn translate(kernel: &Kernel, image: &Image, profile: &Profile, sm: u32) -> Result<Module> {
    translate_cut(kernel, image, profile, sm, split::run_lines(), false, TranslateMode::Plain)
}

/// Translates a kernel with AMD instruction locations on the generated PTX lines for compiler diagnostics.
pub fn translate_with_locations(kernel: &Kernel, image: &Image, profile: &Profile, sm: u32) -> Result<Module> {
    translate_cut(kernel, image, profile, sm, split::run_lines(), false, TranslateMode::Locations)
}

/// `translate` with the kernel's LDS in global memory (`Module::global_lds`), for a kernel that needs more than a
/// block can have on the GPU.
pub fn translate_global_lds(kernel: &Kernel, image: &Image, profile: &Profile, sm: u32) -> Result<Module> {
    translate_cut(kernel, image, profile, sm, split::run_lines(), true, TranslateMode::Plain)
}

/// Translates a cluster with one CUDA block per workgroup and one synchronization word per cluster.
pub fn translate_cluster_blocks(kernel: &Kernel, image: &Image, profile: &Profile, sm: u32) -> Result<Module> {
    translate_cooperative_cluster(kernel, image, profile, sm, false)
}

/// Translates a cooperative cluster using the device LDS slot pool for each workgroup's LDS.
pub fn translate_cluster_global_lds(kernel: &Kernel, image: &Image, profile: &Profile, sm: u32) -> Result<Module> {
    translate_cooperative_cluster(kernel, image, profile, sm, true)
}

fn translate_cooperative_cluster(
    kernel: &Kernel,
    image: &Image,
    profile: &Profile,
    sm: u32,
    global_lds: bool,
) -> Result<Module> {
    if kernel.cluster_dims.is_none() {
        return unsupported("separate CUDA blocks require a cluster geometry");
    }
    translate_cut(kernel, image, profile, sm, None, global_lds, TranslateMode::ClusterBlocks)
}

/// Translates a wave sampler into the kernel's entry. An extra parameter points at the session's device buffer.
pub fn translate_sampled(
    kernel: &Kernel,
    image: &Image,
    profile: &Profile,
    sm: u32,
    global_lds: bool,
    cluster_blocks: bool,
) -> Result<Module> {
    translate_cut(kernel, image, profile, sm, None, global_lds, TranslateMode::Sampled { cluster_blocks })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TranslateMode {
    Plain,
    Locations,
    Sampled { cluster_blocks: bool },
    ClusterBlocks,
}

/// `translate`, with regions of `run_lines` lines or more cut into pieces (`split::split`), and LDS in global
/// memory when `global_lds`.
fn translate_cut(
    kernel: &Kernel,
    image: &Image,
    profile: &Profile,
    sm: u32,
    run_lines: Option<usize>,
    global_lds: bool,
    mode: TranslateMode,
) -> Result<Module> {
    let sampled = matches!(mode, TranslateMode::Sampled { .. });
    let locations = mode == TranslateMode::Locations;
    let mut cluster_blocks =
        matches!(mode, TranslateMode::ClusterBlocks | TranslateMode::Sampled { cluster_blocks: true });
    let family = profile.family;
    let d = &kernel.descriptor;
    let wave = if family == Family::Gfx12 { 32 } else { 64 };
    if kernel.wavefront_size != wave || d.wavefront_size32() != (wave == 32) {
        return unsupported(format!("wave{} kernel for {}", kernel.wavefront_size, profile.name));
    }
    // A dynamic stack (kernel_code_properties bit 11) gets the private segment size the kernel is given, which a
    // runtime raises to its stack size limit in `private_segment_fixed_size`, as ROCm's does.
    // The kernel and the functions it calls (and they call), each translated once: a function is a PTX `.func`.
    let mut units = vec![unit(image, kernel.entry as u32, Some(kernel), family)?];
    let cluster = kernel.cluster_dims;
    if let Some(dims) = cluster
        && (family != Family::Gfx12
            || (global_lds && !cluster_blocks)
            || dims
                .into_iter()
                .try_fold(1u32, u32::checked_mul)
                .is_none_or(|n| n == 0 || n > zlocm_isa::GFX1250_MAX_CLUSTER_WORKGROUPS))
    {
        return unsupported("cluster shape or LDS backing");
    }
    let run_lines = if cluster.is_some() { None } else { run_lines };
    let mut index = std::collections::HashMap::from([(kernel.entry as u32, 0usize)]);
    let mut next = 0;
    while next < units.len() {
        // A candidate of a run-time choice that is not a function (an address the code computes for something
        // else) is dropped from the choice: a call there traps.
        let mut dropped = BTreeSet::new();
        for t in units[next].calls.values().flatten().copied().collect::<BTreeSet<_>>() {
            if let std::collections::hash_map::Entry::Vacant(e) = index.entry(t) {
                let chosen_only = units[next].calls.values().all(|c| c.len() != 1 || c[0] != t);
                match unit(image, t, None, family) {
                    Ok(u) => {
                        e.insert(units.len());
                        units.push(u);
                    }
                    Err(_) if chosen_only => {
                        dropped.insert(t);
                    }
                    Err(err) => return Err(err),
                }
            }
        }
        // A call left with no candidate traps.
        for c in units[next].calls.values_mut() {
            c.retain(|t| !dropped.contains(t));
        }
        next += 1;
    }
    let (clustered_named, split_workgroup) = if let Some(dims) = cluster {
        let (named, split_workgroup) = validate_cluster_code(kernel, &units)?;
        cluster_blocks |= dims.into_iter().product::<u32>() == zlocm_isa::GFX1250_MAX_CLUSTER_WORKGROUPS
            || named.is_some()
            || split_workgroup
            || units.iter().any(|unit| split_barrier(unit, -3));
        (named, split_workgroup)
    } else {
        (None, family == Family::Gfx12 && has_split_workgroup(&units))
    };
    let named_allocation = (d.compute_pgm_rsrc3 >> 14) & 7;
    if split_workgroup && named_allocation > 4 {
        return unsupported("invalid gfx1250 named barrier allocation");
    }
    // A kernel of millions of instructions takes all cores and gigabytes: one at a time in the process.
    let large = units.iter().map(|u| u.insts.len()).sum::<usize>() > LARGE_INSTS;
    let _one = large.then(|| LARGE.lock().unwrap_or_else(|e| e.into_inner()));
    let max_group = match kernel.max_flat_workgroup_size {
        0 => 1024,
        n => n.min(1024),
    };
    let trace_at = trace_points(&kernel.name);
    let sample_calls = sampled && units.len() > 1;
    let mut shared = Shared {
        uses_named_barriers: cluster.is_none()
            && units
                .iter()
                .flat_map(|u| &u.insts)
                .any(|i| gfx12::is_named_barrier(i) && !(split_workgroup && cluster_named::uses_workgroup_state(i))),
        cluster_blocks,
        clustered_named: clustered_named.is_some_and(|count| count > 0),
        split_workgroup,
        ..Shared::default()
    };
    let plan =
        gfx9::scalar::Plan::new(units.iter().flat_map(|u| &u.insts), family, d.compute_pgm_rsrc1, d.compute_pgm_rsrc2);
    // The code of unit k, after the trace formats of the units before it (`each`).
    let emit = |k: usize, u: &Unit, traces: Vec<String>| -> Result<Em> {
        let mut em = Em::new(wave as usize / 32);
        em.family = family;
        em.global_lds = global_lds;
        em.cluster = cluster;
        em.cluster_blocks = cluster_blocks;
        em.clustered_named = clustered_named;
        em.split_workgroup = split_workgroup.then_some(named_allocation * 4);
        em.sampled = sampled;
        em.sample_calls = sample_calls;
        em.func = k > 0;
        em.jumps = u.jumps.clone();
        em.calls = u.calls.clone();
        let own = image.delta(u64::from(u.entry));
        em.call_deltas = u
            .calls
            .values()
            .flatten()
            .map(|&c| (c, image.delta(u64::from(c)).wrapping_sub(own)))
            .filter(|&(_, d)| d != 0)
            .collect();
        em.local_calls = u.local_calls.clone();
        em.dead = u.dead.clone();
        em.indirect = u.indirect.iter().copied().collect();
        em.targets.extend(u.jumps.values().copied());
        em.targets.extend(u.local_calls.values().copied());
        em.targets.extend(u.indirect.iter().copied());
        let skips = needless_skips(&u.insts);
        em.targets
            .extend(u.insts.iter().filter(|i| gfx9::is_branch(i) && !skips.contains(&i.offset)).map(Inst::target));
        em.traces = traces;
        let traces_before = em.traces.len();
        if k == 0 {
            let groups = cluster.filter(|_| !cluster_blocks).map_or(1, |d| d.into_iter().product());
            em.max_threads = (max_group.div_ceil(wave) * 32 * groups).min(1024);
            // Granules of 8 (unified VGPRs and AGPRs on gfx950; AGPRs are not indexed here), of 16 on gfx1250
            // (1024 VGPRs).
            let (granule, most) = if family == Family::Gfx12 { (16, 1024) } else { (8, 256) };
            em.vgprs = ((((d.compute_pgm_rsrc1 & 0x3f) + 1) * granule) as u16).min(most);
            em.prologue(kernel)?;
            if shared.uses_named_barriers {
                gfx12::clear_named_barriers(&mut em);
            }
        } else {
            em.function_prologue();
        }
        gfx9::scalar::start(&mut em, &plan, &u.insts, k == 0);
        if sampled {
            if k == 0 {
                pc_sampling::init(&mut em, sample_calls);
            } else {
                pc_sampling::called(&mut em);
            }
        }
        let _ = writeln!(em.body, "{}", split::BEGIN);
        let mut end = None;
        for i in &u.insts {
            if end.is_some_and(|e| e != i.offset) {
                // Between pieces of code: not reached.
                em.line("trap");
            }
            end = Some(i.offset + i.len);
            if em.targets.contains(&i.offset) {
                let _ = writeln!(em.body, "L{}:", i.offset);
            }
            if let Some(regs) = trace_at.get(&i.offset) {
                em.trace(i.offset, &regs.iter().map(String::as_str).collect::<Vec<_>>());
            }
            if skips.contains(&i.offset) {
                continue;
            }
            if sampled {
                pc_sampling::sample(&mut em, i.offset);
                if matches!(i.name, "s_endpgm" | "s_endpgm_saved" | "s_endpgm_ordered_ps_done") {
                    pc_sampling::finish(&mut em);
                }
            }
            let i = &agprs_as_vgprs(i);
            let start = em.body.len();
            gfx9::scalar::before(&mut em, i);
            match family {
                Family::Gfx9 => gfx9::inst(&mut em, i),
                Family::Gfx12 => gfx12::inst(&mut em, i),
            }
            .map_err(|e| match e {
                Error::Unsupported(s) => Error::Unsupported(format!("{s} (at {:#x}: {})", i.offset, i.name)),
                e => e,
            })?;
            gfx9::scalar::after(&mut em, i, start);
            em.commit();
            if writes_exec(&em.body[start..]) {
                em.refresh_exec();
            }
            if locations {
                let lines = em.body.split_off(start);
                for line in lines.lines() {
                    if line.starts_with('\t') && !line.trim_start().starts_with("//") && line.ends_with(';') {
                        let _ = writeln!(em.body, "{line} // AMD {:#x} {}", i.offset, i.name);
                    } else {
                        let _ = writeln!(em.body, "{line}");
                    }
                }
            }
            em.cut_point();
        }
        em.line("trap");
        if em.func {
            let _ = writeln!(em.body, "ZRET:\n\t//@store\n\tret;");
        }
        em.uses_tracebuf = em.traces.len() > traces_before;
        Ok(em)
    };
    let emit = |k: usize, traces: Vec<String>| emit(k, &units[k], traces);
    // The registers each function names, and what each uses; the code is made again for the definitions rather
    // than held meanwhile (a large kernel's is gigabytes).
    let found = each(units.len(), !trace_at.is_empty(), &mut shared.traces, &emit, |_, em| {
        let own = registers(&em.body);
        em.body = String::new();
        own
    })?;
    let mut own = Vec::with_capacity(found.len());
    let mut units_shared = Vec::with_capacity(found.len());
    for (mut em, regs) in found {
        own.push(regs);
        shared.trace_values = shared.trace_values.max(em.trace_values);
        shared.uses_trap_print |= em.uses_trap_print;
        shared.uses_two_by_pi |= em.uses_two_by_pi;
        shared.uses_clock |= em.uses_clock;
        shared.uses_unaligned |= em.uses_unaligned;
        shared.uses_scratch |= em.uses_scratch;
        // What this function's own module (`Module::parts`) declares.
        units_shared.push(Shared {
            uses_trap_print: em.uses_trap_print,
            uses_two_by_pi: em.uses_two_by_pi,
            uses_clock: em.uses_clock,
            uses_unaligned: em.uses_unaligned,
            helpers: em.helpers.clone(),
            ..Shared::default()
        });
        shared.helpers.append(&mut em.helpers);
    }
    // The registers each function's state is: those it and the functions it calls name, passed in and out.
    let mut closure = own.clone();
    loop {
        let mut changed = false;
        for (k, u) in units.iter().enumerate() {
            for t in u.calls.values().flatten() {
                let add: Vec<Reg> = closure[index[t]].difference(&closure[k]).copied().collect();
                changed |= !add.is_empty();
                closure[k].extend(add);
            }
        }
        if !changed {
            break;
        }
    }
    let kernarg_bytes = kernel.kernarg_size.max(d.kernarg_size).max(8).next_multiple_of(8);
    let has_dispatch = d.user_sgprs().iter().any(|(reg, _)| *reg == UserSgpr::DispatchPtr);
    let packet_bytes = if has_dispatch { PACKET_PARAM_BYTES } else { PACKET_BYTES };
    let pointer_bytes = 8 * (1 + usize::from(global_lds) + usize::from(cluster_blocks) + usize::from(sampled));
    shared.large_params = kernarg_bytes as usize + packet_bytes + pointer_bytes > 4352;
    let scratch = kernel.private_segment_fixed_size.max(d.private_segment_fixed_size);
    let uses_scratch = shared.uses_scratch;
    // Each unit's definition, now that every callee's state is known: the entry's, then each function's with its
    // declaration.
    let define = |k: usize, em: &mut Em| -> (String, String) {
        let layout = |k: usize| closure[k].iter().copied().collect::<Vec<_>>();
        let mut body = String::with_capacity(em.body.len());
        for line in em.body.lines() {
            match line.trim_start().strip_prefix("//@") {
                Some(m) if m.starts_with("call ") => {
                    let t: u32 = m[5..].parse().unwrap();
                    let delta = em.call_deltas.get(&t).copied().unwrap_or(0);
                    body.push_str(&call_sequence(
                        &format!("zlocm_f{t}"),
                        &layout(index[&t]),
                        em.halves,
                        false,
                        false,
                        delta,
                        CallContext {
                            cluster: cluster.map(|_| cluster::CallContext { blocks: cluster_blocks, global_lds }),
                            sampled: sample_calls,
                        },
                    ));
                }
                Some("cut" | "begin") => {
                    body.push_str(line);
                    body.push('\n');
                }
                Some("load") => body.push_str(&move_state(&layout(k), "zi", true)),
                Some("store") => {
                    if sample_calls {
                        body.push_str(pc_sampling::SAVE_DEADLINE);
                    }
                    body.push_str(&move_state(&layout(k), "zo", false));
                }
                _ => {
                    body.push_str(line);
                    body.push('\n');
                }
            }
        }
        // Smaller pieces keep CUDA's optimizer from spending minutes on large straight-line MFMA loops.
        let lines = run_lines.unwrap_or(if body.len() > 4 << 20 { 2048 } else { 16_000 });
        // Cluster, split barrier and sampling state require the enclosing function.
        let (body, pieces) = if cluster.is_some() || split_workgroup || sampled {
            (body, String::new())
        } else {
            split::split(&body, units[k].entry, em, lines)
        };
        em.body = body;
        let em = std::mem::replace(em, Em::new(em.halves));
        let vregs = vgprs(&closure[k]);
        if k == 0 {
            let lds_param = if global_lds { ", .param .u64 ldspool" } else { "" };
            let cluster_param = if cluster_blocks { ", .param .u64 cluster_state" } else { "" };
            let sample_param = if sampled { ", .param .u64 pcs_buffer" } else { "" };
            let head = format!(
                ".visible .entry {ENTRY}(.param .align 16 .b8 kernarg[{kernarg_bytes}], .param .align 8 .b8 packet[{packet_bytes}], .param .u64 codebase{lds_param}{cluster_param}{sample_param})\n.maxntid {}, 1, 1",
                em.max_threads
            );
            let scratch = (uses_scratch || scratch > 0).then_some(scratch);
            (String::new(), format!("{pieces}{}", em.function(&head, &vregs, scratch)))
        } else {
            let bytes = state_bytes(closure[k].len());
            let cluster_param = if cluster.is_some() { cluster::CALL_PARAM } else { "" };
            let sample_param = if sample_calls { pc_sampling::CALL_PARAM } else { "" };
            let head = format!(
                ".func (.param .align 16 .b8 zo[{bytes}]) zlocm_f{}(.param .align 16 .b8 zi[{bytes}], .param .b64 zc, .param .b64 zp0, .param .b64 zp1{cluster_param}{sample_param})",
                units[k].entry
            );
            let mut def = match pieces.is_empty() {
                true => em.function(&head, &vregs, None),
                // Visible (a part of its own, `Module::parts`) is the function, not its pieces.
                false => format!("{pieces}{}{}", split::MARK, em.function(&head, &vregs, None)),
            };
            def.shrink_to_fit();
            (head, def)
        }
    };
    let mut traces = Vec::new();
    let defined = each(units.len(), !trace_at.is_empty(), &mut traces, &emit, define)?;
    let mut defined = defined.into_iter().map(|(_, d)| d);
    let entry = defined.next().map(|(_, e)| e).unwrap_or_default();
    let mut heads = BTreeMap::new();
    let mut defs = Vec::new();
    for (k, (head, def)) in defined.enumerate().map(|(k, d)| (k + 1, d)) {
        heads.insert(units[k].entry, head);
        defs.push((k, def));
    }
    let funcs_bytes: usize = defs.iter().map(|(_, d)| d.len()).sum();
    let in_parts = !defs.is_empty()
        && funcs_bytes >= split_bytes().max(1)
        && shared.traces.is_empty()
        && cluster.is_none()
        && !sampled
        && !shared.uses_named_barriers
        && !split_workgroup;
    // The whole module, unless only parts can be compiled.
    let ptx = if in_parts && funcs_bytes > WHOLE_BYTES {
        String::new()
    } else {
        let protos: String = defs.iter().map(|(k, _)| format!("{};\n", heads[&units[*k].entry])).collect();
        let mut funcs = String::with_capacity(funcs_bytes);
        if sampled {
            funcs.push_str(pc_sampling::WRITE);
        }
        for (_, def) in &defs {
            funcs.push_str(&def.replace(split::MARK, ""));
        }
        shared.module(sm, &protos, &funcs, &entry)
    };
    let mut parts = Vec::new();
    if in_parts {
        // The declarations of the functions unit k calls.
        let externs = |k: usize| -> String {
            let callees: BTreeSet<u32> = units[k].calls.values().flatten().copied().collect();
            callees.iter().map(|t| format!(".extern {};\n", heads[t])).collect()
        };
        let kernel_part = Shared { large_params: shared.large_params, ..std::mem::take(&mut units_shared[0]) };
        parts.push(kernel_part.module(sm, &externs(0), "", &entry));
        let modules = par_map(defs, |(k, def)| {
            let def = match def.split_once(split::MARK) {
                Some((pieces, def)) => format!("{pieces}.visible {def}"),
                None => format!(".visible {def}"),
            };
            let mut module = units_shared[k].module(sm, &externs(k), &def, "");
            module.shrink_to_fit();
            module
        });
        parts.extend(modules);
    }
    Ok(Module {
        ptx,
        parts,
        wave_size: wave,
        threads_per_wave: 32,
        group_segment_bytes: kernel.group_segment_fixed_size.max(d.group_segment_fixed_size),
        kernarg_bytes,
        uses_clock: shared.uses_clock,
        global_lds,
        cluster_blocks,
    })
}

/// Instructions above which a kernel is translated alone (`LARGE`).
const LARGE_INSTS: usize = 1 << 20;

/// Held while a kernel of more than `LARGE_INSTS` instructions is translated.
static LARGE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Above this many bytes of PTX a kernel in parts is not also made whole (`Module::ptx` is empty): no JIT
/// compiles that much at once.
const WHOLE_BYTES: usize = 256 << 20;

/// `g` of the code `emit` makes of each of `n` units, with the unit's code, in the units' order: on as many
/// threads as there are cores, unless `traced`, when trace points number their formats across units (`traces`,
/// those of the units before) and the units are made in order.
fn each<R: Send>(
    n: usize,
    traced: bool,
    traces: &mut Vec<String>,
    emit: &(dyn Fn(usize, Vec<String>) -> Result<Em> + Sync),
    g: impl Fn(usize, &mut Em) -> R + Sync,
) -> Result<Vec<(Em, R)>> {
    if !traced {
        return par_map((0..n).collect(), |k| {
            let mut em = emit(k, Vec::new())?;
            let r = g(k, &mut em);
            Ok((em, r))
        })
        .into_iter()
        .collect();
    }
    traces.clear();
    let mut out = Vec::with_capacity(n);
    for k in 0..n {
        let mut em = emit(k, std::mem::take(traces))?;
        let r = g(k, &mut em);
        *traces = std::mem::take(&mut em.traces);
        out.push((em, r));
    }
    Ok(out)
}

/// `f` of each item, on as many threads as there are cores (one for a single item), in the items' order.
fn par_map<T: Send, R: Send>(items: Vec<T>, f: impl Fn(T) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(items.len());
    if threads <= 1 {
        return items.into_iter().map(f).collect();
    }
    let n = items.len();
    let items: Vec<std::sync::Mutex<Option<T>>> = items.into_iter().map(|t| std::sync::Mutex::new(Some(t))).collect();
    let out: Vec<std::sync::Mutex<Option<R>>> = (0..n).map(|_| std::sync::Mutex::new(None)).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(slot) = items.get(k) else { break };
                    let item = slot.lock().unwrap().take().unwrap();
                    *out[k].lock().unwrap() = Some(f(item));
                }
            });
        }
    });
    out.into_iter().map(|r| r.into_inner().unwrap().unwrap()).collect()
}

/// The `s_cbranch_execz`s of `insts` (in order) whose skip changes nothing: every instruction they jump over, run
/// with no lane active, writes nothing. These are vector instructions (bar those that write a scalar register, or
/// a lane whatever the mask, and matrix ones), vector memory accesses, which take the mask lane by lane, and waits.
/// Translated as nothing, they spare ptxas a block each: its time and memory grow with the blocks of a function.
fn needless_skips(insts: &[Inst]) -> BTreeSet<u32> {
    use zlocm_isa::gfx9::Format;
    let at: std::collections::HashMap<u32, usize> = insts.iter().enumerate().map(|(k, i)| (i.offset, k)).collect();
    let inert = |i: &Inst| {
        let vector = matches!(i.format, Format::Vop1 | Format::Vop2 | Format::Vop3 | Format::Vop3p)
            && matches!(i.dst, Operand::V(_))
            && i.sdst == Operand::None
            && i.dual.is_none()
            && !matches!(i.name, "v_readlane_b32" | "v_readfirstlane_b32" | "v_writelane_b32")
            && !["v_mfma", "v_smfmac", "v_wmma", "v_swmmac", "v_permlane"].iter().any(|p| i.name.starts_with(p));
        let memory = matches!(i.format, Format::Flat | Format::Global | Format::Scratch | Format::Mubuf | Format::Ds)
            && !["ds_gws", "ds_append", "ds_consume", "ds_ordered"].iter().any(|p| i.name.starts_with(p));
        vector || memory || matches!(i.name, "s_nop" | "s_waitcnt")
    };
    let mut out = BTreeSet::new();
    for (k, i) in insts.iter().enumerate() {
        if i.name != "s_cbranch_execz" {
            continue;
        }
        let Some(&t) = at.get(&i.target()) else { continue };
        let between = insts.get(k + 1..t).unwrap_or_default();
        let contiguous = between.windows(2).all(|w| w[0].offset + w[0].len == w[1].offset)
            && insts.get(k + 1).is_none_or(|n| n.offset == i.offset + i.len);
        if t > k && contiguous && between.iter().all(inert) {
            out.insert(i.offset);
        }
    }
    out
}

/// Declarations of the state registers of a function or piece: the SGPRs, the predicates `preds` (SCC's first),
/// the lane values and the 32-bit ones `values`, the 64-bit ones and the exec predicates.
fn state_regs(preds: &str, values: &str) -> String {
    format!(
        "\t.reg .b32 %s<130>;\n\t.reg .pred {preds};\n\t.reg .b32 %lane, %lmask, %lmasklt, %wave, {values};\n\
         \t.reg .b64 %codebase, %zpg, %ldsg;\n\t.reg .pred %ex<2>;\n"
    )
}

/// Declarations of the halves of the VGPRs `vregs`, `halves` per thread.
fn vgpr_regs<'a>(vregs: impl IntoIterator<Item = &'a u16>, halves: usize) -> String {
    let mut o = String::new();
    for n in vregs {
        let regs: Vec<String> = (0..halves).map(|h| format!("%v{n}_{h}")).collect();
        let _ = writeln!(o, "\t.reg .b32 {};", regs.join(", "));
    }
    o
}

/// A register of the translation's state: SGPR, VGPR half, or SCC.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Reg {
    S(u8),
    V(u16, u8),
    Scc,
    ClusterEpoch,
    NamedBarrier,
    NamedEpoch,
    WorkgroupEpoch,
}

impl Reg {
    /// The PTX register holding it as 32 bits (SCC through `%sccw`).
    fn name(self) -> String {
        match self {
            Reg::S(n) => format!("%s{n}"),
            Reg::V(n, h) => format!("%v{n}_{h}"),
            Reg::Scc => "%sccw".into(),
            Reg::ClusterEpoch => "%cluster_epoch".into(),
            Reg::NamedBarrier => "%named_id".into(),
            Reg::NamedEpoch => "%named_epoch".into(),
            Reg::WorkgroupEpoch => "%workgroup_epoch".into(),
        }
    }
}

/// The VGPRs of which `regs` holds a half.
fn vgprs<'a>(regs: impl IntoIterator<Item = &'a Reg>) -> BTreeSet<u16> {
    regs.into_iter().filter_map(|r| if let Reg::V(n, _) = r { Some(*n) } else { None }).collect()
}

/// The state registers PTX `text` names.
fn registers(text: &str) -> BTreeSet<Reg> {
    let mut out = BTreeSet::new();
    let b = text.as_bytes();
    let num = |at: usize| {
        let end = (at..b.len()).find(|&j| !b[j].is_ascii_digit()).unwrap_or(b.len());
        (text[at..end].parse::<u32>().ok(), end)
    };
    let mut i = 0;
    while let Some(k) = text[i..].find('%') {
        let at = i + k + 1;
        i = at;
        match b.get(at) {
            Some(b's') if b.get(at + 1).is_some_and(u8::is_ascii_digit) => {
                if let (Some(n), _) = num(at + 1) {
                    out.insert(Reg::S(n as u8));
                }
            }
            Some(b's') if text[at..].starts_with("scc") => {
                out.insert(Reg::Scc);
            }
            Some(b'c') if text[at..].starts_with("cluster_epoch") => {
                out.insert(Reg::ClusterEpoch);
            }
            Some(b'n') if text[at..].starts_with("named_id") => {
                out.insert(Reg::NamedBarrier);
            }
            Some(b'n') if text[at..].starts_with("named_epoch") => {
                out.insert(Reg::NamedEpoch);
            }
            Some(b'w') if text[at..].starts_with("workgroup_epoch") => {
                out.insert(Reg::WorkgroupEpoch);
            }
            Some(b'v') => {
                if let (Some(n), end) = num(at + 1)
                    && b.get(end) == Some(&b'_')
                    && let (Some(h), _) = num(end + 1)
                {
                    out.insert(Reg::V(n as u16, h as u8));
                }
            }
            _ => {}
        }
    }
    out
}

/// Bytes of a state parameter holding `n` registers.
fn state_bytes(n: usize) -> usize {
    (4 * n).next_multiple_of(16).max(16)
}

/// PTX moving the registers `regs` from (`load`) or to the state parameter `param`, four at a time.
fn move_state(regs: &[Reg], param: &str, load: bool) -> String {
    let mut o = String::new();
    if !load && regs.contains(&Reg::Scc) {
        o.push_str("\tselp.b32 %sccw, 1, 0, %scc;\n");
    }
    let names: Vec<String> = regs.iter().map(|r| r.name()).collect();
    o.push_str(&params(if load { "ld" } else { "st" }, param, &names));
    if load && regs.contains(&Reg::Scc) {
        o.push_str("\tsetp.ne.b32 %scc, %sccw, 0;\n");
    }
    o
}

#[derive(Default)]
struct CallContext {
    cluster: Option<cluster::CallContext>,
    sampled: bool,
}

/// A call of the function `callee` (`zlocm_f<address>`, or a piece), whose state is `regs`: the state goes in and
/// comes back, with the code base and the private segments of the `halves` lanes (generic addresses; with one, it
/// is passed for both). With `exit`, the callee (a piece) returns the exit it took after its state, into `%zxc`;
/// with `entry`, `%zxc` says where it starts, passed after the state. The callee's code base is this code's plus
/// `delta` (`Em::call_deltas`).
fn call_sequence(
    callee: &str,
    regs: &[Reg],
    halves: usize,
    exit: bool,
    entry: bool,
    delta: i64,
    context: CallContext,
) -> String {
    // Names apart from the calling function's own parameters (zi, zo, zc, zp0, zp1), which PTX does not let a
    // block's shadow.
    let bytes = state_bytes(regs.len());
    let out = if exit { bytes + 16 } else { bytes };
    let input = if entry { bytes + 16 } else { bytes };
    let mut o = format!(
        "\t{{\n\t.param .align 16 .b8 ci[{input}];\n\t.param .align 16 .b8 co[{out}];\n\t.param .b64 cc;\n\t.param .b64 cp0;\n\t.param .b64 cp1;\n"
    );
    if context.cluster.is_some() {
        o.push_str("\t.param .align 8 .b8 ccluster[40];\n");
    }
    if context.sampled {
        o.push_str("\t.param .u64 csample;\n\tst.param.u64 [csample], %pcs_generic;\n");
        o.push_str(pc_sampling::SAVE_DEADLINE);
    }
    o.push_str(&move_state(regs, "ci", false));
    if entry {
        let _ = writeln!(o, "\tst.param.b32 [ci+{bytes}], %zxc;");
    }
    if delta == 0 {
        o.push_str("\tst.param.b64 [cc], %codebase;\n");
    } else {
        let _ = writeln!(o, "\tadd.s64 %zpg, %codebase, {delta};\n\tst.param.b64 [cc], %zpg;");
    }
    let _ = write!(
        o,
        "\tcvta.local.u64 %zpg, %priv0;\n\tst.param.b64 [cp0], %zpg;\n\tcvta.local.u64 %zpg, %priv{};\n\tst.param.b64 [cp1], %zpg;\n",
        halves - 1
    );
    let cluster_arg = if let Some(context) = context.cluster {
        context.store(&mut o);
        ", ccluster"
    } else {
        ""
    };
    let sample_arg = if context.sampled { ", csample" } else { "" };
    let _ = writeln!(o, "\tcall.uni (co), {callee}, (ci, cc, cp0, cp1{cluster_arg}{sample_arg});");
    if context.sampled {
        o.push_str(pc_sampling::LOAD_DEADLINE);
    }
    o.push_str(&move_state(regs, "co", true));
    if exit {
        let _ = writeln!(o, "\tld.param.b32 %zxc, [co+{bytes}];");
    }
    o.push_str("\t}\n");
    o
}

/// The code of a kernel or function, following branches and jumps to computed addresses. In a kernel, `s_call_b64`
/// normally reaches a local subroutine. Clustered kernels can also call a separate function by its symbol address.
struct Unit {
    entry: u32,
    insts: Vec<Inst>,
    /// Target of each `s_setpc_b64` (by its address) to a known address: a jump in the unit.
    jumps: std::collections::BTreeMap<u32, u32>,
    /// Callees of each `s_swappc_b64` (by its address): one, or the functions a call through a register whose
    /// value the code chooses at run time may go to.
    calls: std::collections::BTreeMap<u32, Vec<u32>>,
    /// Target of each `s_call_b64` (by its address) to a subroutine in the unit.
    local_calls: std::collections::BTreeMap<u32, u32>,
    /// `s_setpc_b64`s and `s_swappc_b64`s the code never reaches: the dead arm of a Tensile long branch.
    dead: BTreeSet<u32>,
    /// Where the kernel's other `s_setpc_b64`s may go, when it has any: the return addresses of its subroutine
    /// calls and the addresses its code computes from `s_getpc_b64`.
    indirect: BTreeSet<u32>,
}

/// Checks clustered call and barrier forms and selects the required workgroup state.
fn validate_cluster_code(kernel: &Kernel, units: &[Unit]) -> Result<(Option<u32>, bool)> {
    let entry = &units[0];
    if !entry.local_calls.is_empty() && entry.insts.iter().any(|i| !in_kernel(kernel, i.offset, i.len)) {
        return unsupported("cluster local subroutine leaves the kernel entry");
    }
    if units.iter().skip(1).flat_map(|u| &u.insts).any(|i| i.name.starts_with("s_endpgm") || i.name == "s_setkill") {
        return unsupported("cluster callable function ending the dispatch");
    }
    let insts = || units.iter().flat_map(|u| &u.insts);
    if insts().any(|i| {
        matches!(i.name, "s_get_barrier_state" | "s_barrier_signal_isfirst")
            && matches!(i.src[0], Operand::Int(id) if id < 0)
            && !cluster_named::uses_workgroup_state(i)
    }) {
        return unsupported("cluster barrier query or signal-is-first with a special barrier ID");
    }
    let split_workgroup = has_split_workgroup(units);
    if !insts()
        .any(|i| (gfx12::is_named_barrier(i) && !cluster_named::is_workgroup_first(i)) || cluster_named::is_wait(i))
    {
        return Ok((None, split_workgroup));
    }
    // COMPUTE_PGM_RSRC3.NAMED_BAR_CNT allocates up to four groups of four barriers.
    let count = (kernel.descriptor.compute_pgm_rsrc3 >> 14) & 7;
    if count > 4 {
        return unsupported("invalid gfx1250 named barrier allocation");
    }
    Ok((Some(count * 4), split_workgroup))
}

fn has_split_workgroup(units: &[Unit]) -> bool {
    units.iter().flat_map(|u| &u.insts).any(cluster_named::uses_workgroup_state)
        || units.iter().any(|unit| split_barrier(unit, -1))
}

/// A hardware barrier can combine only signal/wait pairs that execute together in each wave.
fn split_barrier(unit: &Unit, id: i16) -> bool {
    let signal = |i: &Inst| i.name == "s_barrier_signal" && i.src[0] == Operand::Int(i32::from(id));
    let wait = |i: &Inst| i.name == "s_barrier_wait" && i.imm as i16 == id;
    let paired = |a: &Inst, b: &Inst| signal(a) && wait(b) && a.offset + a.len == b.offset;
    let waits: BTreeSet<_> = unit.insts.iter().filter(|i| wait(i)).map(|i| i.offset).collect();
    unit.insts.iter().any(|i| gfx9::is_branch(i) && waits.contains(&i.target()))
        || unit
            .jumps
            .values()
            .chain(unit.local_calls.values())
            .chain(unit.indirect.iter())
            .any(|addr| waits.contains(addr))
        || unit.insts.iter().enumerate().any(|(index, i)| {
            (signal(i) && unit.insts.get(index + 1).is_none_or(|next| !paired(i, next)))
                || (wait(i) && index.checked_sub(1).is_none_or(|prev| !paired(&unit.insts[prev], i)))
        })
}

fn in_kernel(kernel: &Kernel, offset: u32, len: u32) -> bool {
    u64::from(offset).checked_sub(kernel.entry).is_some_and(|start| start + u64::from(len) <= kernel.code.len() as u64)
}

/// The addresses `insts` compute from `s_getpc_b64` and constants, as far as each sequence goes, that are in the
/// image's code.
fn computed(insts: &[&Inst], image: &Image) -> BTreeSet<u32> {
    let mut out = BTreeSet::new();
    for (j, i) in insts.iter().enumerate() {
        let Operand::S(pair) = i.dst else { continue };
        if i.name != "s_getpc_b64" {
            continue;
        }
        if let Some(t) = callee(insts, getpc_end(insts, j, pair), pair, image)
            && t != i.offset + 4
            && in_code(image, t)
        {
            out.insert(t);
        }
    }
    out
}

/// The functions whose address the image holds in memory: function symbols that relocations (`Image::relative`) point
/// at.
fn address_taken(image: &Image) -> Vec<u32> {
    let functions: BTreeSet<u64> = image.functions.iter().copied().collect();
    let targets: BTreeSet<u32> = image
        .relative
        .iter()
        .filter_map(|&(_, addend)| u64::try_from(addend).ok())
        .filter(|a| functions.contains(a))
        .filter_map(|a| u32::try_from(a).ok())
        .collect();
    targets.into_iter().collect()
}

/// Whether the code-object address `t` is in the image's code.
fn in_code(image: &Image, t: u32) -> bool {
    let t = t as u64;
    match image.executable.is_empty() {
        true => image.segments.iter().any(|(a, d)| *a <= t && t < a + d.len() as u64),
        false => image.executable.iter().any(|&(a, e)| a <= t && t < e),
    }
}

/// The end of the sequence after the `s_getpc_b64` at `insts[getpc]` that writes `s[pair:pair+1]`: the first
/// instruction past it that branches or writes elsewhere.
fn getpc_end(insts: &[&Inst], getpc: usize, pair: u8) -> usize {
    let mut k = getpc + 1;
    while k < insts.len()
        && !gfx9::is_branch(insts[k])
        && matches!(insts[k].dst, Operand::S(d) if d == pair || d == pair + 1)
    {
        k += 1;
    }
    k
}

/// Every address the code computes into `s[pair:pair+1]` from `s_getpc_b64` and the arithmetic after it (up to
/// the next branch or use of the pair), that is in the image's code: where a call through the pair may go when
/// the code picks the address at run time (as Tensile picks its activation function).
fn pair_definitions(insts: &[&Inst], pair: u8, image: &Image) -> BTreeSet<u32> {
    let mut out = BTreeSet::new();
    for (j, i) in insts.iter().enumerate() {
        if i.name != "s_getpc_b64" || i.dst != Operand::S(pair) {
            continue;
        }
        let uses = |k: usize| insts[k].src.contains(&Operand::S(pair)) && !writes_pair(insts[k], pair);
        let Some(end) = (j + 1..insts.len().min(j + 32)).find(|&k| gfx9::is_branch(insts[k]) || uses(k)) else {
            continue;
        };
        if let Some(Path::To(t)) = trace(insts, end, pair, image, false)
            && t != i.offset + 4
            && in_code(image, t)
        {
            out.insert(t);
        }
    }
    out
}

/// The address in `s[pair:pair+1]` when the function writes the pair only once, with `s_getpc_b64` and the
/// arithmetic right after it: then every use reads that value (calls preserve the registers, callee-saved), even
/// one reached through branches, as the second of two calls through the same register is.
fn only_definition(insts: &[&Inst], pair: u8, image: &Image) -> Option<u32> {
    let mut writers = insts.iter().enumerate().filter(|(_, i)| writes_pair(i, pair)).map(|(j, _)| j);
    let first = writers.next()?;
    if insts[first].name != "s_getpc_b64" || insts[first].dst != Operand::S(pair) {
        return None;
    }
    let end = getpc_end(insts, first, pair);
    if writers.any(|j| j >= end) {
        return None;
    }
    callee(insts, end, pair, image)
}

/// Whether `i` writes `s[pair]` or `s[pair+1]`.
fn writes_pair(i: &Inst, pair: u8) -> bool {
    [i.dst, i.sdst].iter().any(|o| {
        let Operand::S(d) = *o else { return false };
        let width = if i.name.starts_with('v') { 2 } else { sgpr_width(i.name) };
        d < pair + 2 && pair < d + width
    })
}

/// The scalar registers a scalar instruction's destination spans, by its name.
fn sgpr_width(name: &str) -> u8 {
    if name.contains("x16") {
        16
    } else if name.contains("x8") {
        8
    } else if name.contains("x4") {
        4
    } else if name.contains("64") || name.contains("x2") {
        2
    } else {
        1
    }
}

/// The unit at `entry`; `kernel` when it is the kernel's (whose code is all there is in an image without
/// segments).
fn unit(image: &Image, entry: u32, kernel: Option<&Kernel>, family: Family) -> Result<Unit> {
    let first = match kernel {
        Some(k) if image.segments.is_empty() => decode(k.entry, &k.code, family)?,
        _ => reachable(image, entry, family)?,
    };
    let mut code: std::collections::BTreeMap<u32, Inst> = first.into_iter().map(|i| (i.offset, i)).collect();
    let (mut jumps, mut calls) = (std::collections::BTreeMap::new(), std::collections::BTreeMap::new());
    let (mut local_calls, mut indirect) = (std::collections::BTreeMap::new(), BTreeSet::new());
    let (mut unknown, mut dead) = (BTreeSet::new(), BTreeSet::new());
    loop {
        let insts: Vec<&Inst> = code.values().collect();
        let mut new = Vec::new();
        for (at, i) in insts.iter().enumerate() {
            if !matches!(
                i.name,
                "s_swappc_b64" | "s_setpc_b64" | "s_call_b64" | "s_rfe_b64" | "s_rfe_restore_b64" | "s_cbranch_g_fork"
            ) || jumps.contains_key(&i.offset)
                || calls.contains_key(&i.offset)
                || local_calls.contains_key(&i.offset)
                || unknown.contains(&i.offset)
                || dead.contains(&i.offset)
            {
                continue;
            }
            if i.name == "s_call_b64"
                && kernel.is_some_and(|k| {
                    k.cluster_dims.is_none()
                        || in_kernel(k, i.target(), 4)
                        || !image.functions.contains(&u64::from(i.target()))
                })
            {
                local_calls.insert(i.offset, i.target());
                indirect.insert(i.offset + i.len);
                if !code.contains_key(&i.target()) {
                    new.push(i.target());
                }
                continue;
            }
            if i.name == "s_call_b64" {
                calls.insert(i.offset, vec![i.target()]);
                continue;
            }
            // A fork's target is its second source; an `s_rfe` (outside a trap handler) is a jump.
            let fork = i.name == "s_cbranch_g_fork";
            let Operand::S(pair) = i.src[usize::from(fork)] else {
                // A constant address is outside the code object: `gfx9::scalar` traps there.
                if fork || i.name.starts_with("s_rfe") {
                    continue;
                }
                return unsupported(format!("{} source", i.name));
            };
            if !fork && trace(&insts, at, pair, image, true) == Some(Path::Dead) {
                dead.insert(i.offset);
                continue;
            }
            match callee(&insts, at, pair, image).or_else(|| only_definition(&insts, pair, image)) {
                Some(t) if i.name == "s_swappc_b64" => {
                    calls.insert(i.offset, vec![t]);
                }
                Some(t) => {
                    jumps.insert(i.offset, t);
                    if !code.contains_key(&t) {
                        new.push(t);
                    }
                }
                // s_setpc_b64 to an address the code did not compute here is a function's return; a kernel has
                // nothing to return to. A fork or `s_rfe` to an unknown address traps when it goes there.
                None if i.name == "s_setpc_b64" && kernel.is_none() => {}
                None if i.name != "s_setpc_b64" && i.name != "s_swappc_b64" => {}
                // In a kernel: to one of the addresses it computes elsewhere, or a subroutine's return.
                None if i.name == "s_setpc_b64" => {
                    unknown.insert(i.offset);
                }
                // A call through a register the code sets to one of several functions.
                None => {
                    let jumped: BTreeSet<u32> = jumps.values().copied().collect();
                    let targets: Vec<u32> =
                        pair_definitions(&insts, pair, image).into_iter().filter(|t| !jumped.contains(t)).collect();
                    // Or a pointer loaded from memory (a function table, a virtual call): any function whose address a
                    // relocation writes into the image. Where the image names its functions, only those are
                    // candidates (the address computed may be the table's). None of them: the call traps.
                    let mut targets: BTreeSet<u32> = targets.into_iter().chain(address_taken(image)).collect();
                    if !image.functions.is_empty() {
                        targets.retain(|&t| image.functions.contains(&(t as u64)));
                    }
                    calls.insert(i.offset, targets.into_iter().collect());
                }
            }
        }
        if !unknown.is_empty() {
            indirect.extend(computed(&insts, image));
            // Or one the image holds in memory: a jump table of relocated addresses into the kernel's own code.
            if let Some(k) = kernel {
                let own = k.entry..k.entry + k.code.len() as u64;
                indirect.extend(
                    image
                        .relative
                        .iter()
                        .filter(|&&(_, addend)| addend % 4 == 0 && own.contains(&(addend as u64)))
                        .filter_map(|&(_, addend)| u32::try_from(addend).ok())
                        .filter(|&t| !indirect.contains(&t) && reachable(image, t, family).is_ok())
                        .collect::<Vec<_>>(),
                );
            }
            new.extend(indirect.iter().filter(|t| !code.contains_key(t)));
        }
        if new.is_empty() {
            break;
        }
        for t in new {
            for i in reachable(image, t, family)? {
                code.entry(i.offset).or_insert(i);
            }
        }
    }
    // A jump to an address the kernel computes nowhere traps when it runs (as `call` emits it).
    if unknown.is_empty() {
        indirect.clear();
    }
    Ok(Unit { entry, insts: code.into_values().collect(), jumps, calls, local_calls, dead, indirect })
}

/// What the module's functions share: the declarations they need.
#[derive(Default)]
struct Shared {
    traces: Vec<String>,
    trace_values: usize,
    uses_trap_print: bool,
    uses_two_by_pi: bool,
    uses_clock: bool,
    /// The kernel has named barriers, whose state is `gfx12::NAMED`.
    uses_named_barriers: bool,
    cluster_blocks: bool,
    clustered_named: bool,
    split_workgroup: bool,
    uses_unaligned: bool,
    uses_scratch: bool,
    helpers: std::collections::BTreeMap<String, Helper>,
    /// Kernel parameters past 4352 bytes, which take PTX 8.1.
    large_params: bool,
}

impl Shared {
    /// The PTX module: declarations, then the functions, then the entry.
    fn module(&self, sm: u32, protos: &str, funcs: &str, entry: &str) -> String {
        let mut o = String::new();
        let _ = writeln!(o, "// Generated by zlocm from an AMD GPU kernel.");
        // 8.0 unless the parameters need 8.1: changing the version changes every kernel's PTX, and so its cache key.
        let version = if self.large_params { "8.1" } else { "8.0" };
        let _ = writeln!(o, ".version {version}\n.target sm_{sm}\n.address_size 64\n");
        let _ = writeln!(o, ".extern .shared .align 16 .b8 lds[];\n");
        if self.uses_named_barriers {
            let _ = writeln!(o, ".shared .align 4 .u32 zlocm_nbar[{}];\n", gfx12::NAMED_WORDS);
        }
        if self.cluster_blocks {
            o.push_str(".shared .u32 cluster_exits;\n");
        }
        if self.clustered_named {
            o.push_str(".shared .align 8 .u64 cluster_named[17];\n");
        }
        if self.split_workgroup {
            o.push_str(".shared .align 8 .b64 cluster_workgroup;\n");
            if !self.cluster_blocks {
                o.push_str(".shared .u32 workgroup_barrier_size;\n");
            }
        }
        if self.uses_clock {
            let _ = writeln!(o, ".weak .const .align 8 .u64 {CLOCK_SCALE} = {};\n", 1u64 << 32);
        }
        if self.uses_two_by_pi {
            let words: Vec<String> = TWO_BY_PI.iter().map(|w| format!("{w:#x}")).collect();
            let _ = writeln!(o, ".const .align 4 .u32 zlocm_two_by_pi[{}] = {{{}}};\n", words.len(), words.join(","));
        }
        if self.uses_trap_print || !self.traces.is_empty() {
            let _ = writeln!(o, ".extern .func (.param .b32 r) vprintf (.param .b64 f, .param .b64 v);");
        }
        for (k, fmt) in self.traces.iter().enumerate() {
            let _ = writeln!(o, "{}", c_string(&format!("tracefmt{k}"), fmt));
        }
        if self.uses_trap_print {
            let mut fmt = String::from("zlocm: kernel trap at %#x (workgroup %u, wave %u); s0-s23:");
            fmt.push_str(&" %08x".repeat(TRAP_SGPRS));
            fmt.push('\n');
            let _ = writeln!(o, "{}\n", c_string("trapfmt", &fmt));
        }
        if self.uses_unaligned {
            o.push_str(UNALIGNED);
        }
        for f in self.helpers.values() {
            o.push_str(&f.text);
        }
        o.push_str(protos);
        o.push_str(funcs);
        o.push_str(entry);
        o
    }
}

/// The global byte array `name` holding `text` as a C string.
fn c_string(name: &str, text: &str) -> String {
    let bytes: Vec<String> = text.bytes().chain([0]).map(|b| b.to_string()).collect();
    format!(".global .align 1 .b8 {name}[{}] = {{{}}};", bytes.len(), bytes.join(","))
}

/// Whether PTX `text` writes the exec mask (`EXEC` and the next SGPR): its first operand, the destination, in some
/// line.
fn writes_exec(text: &str) -> bool {
    let exec = [EXEC, EXEC + 1].map(|r| format!("%s{r}"));
    text.lines().any(|l| {
        let l = l.trim_start();
        let l = if l.starts_with('@') { l.split_once(' ').map_or("", |x| x.1) } else { l };
        let Some((_, ops)) = l.split_once(' ') else { return false };
        let dst = if ops.starts_with('{') { ops.split('}').next() } else { ops.split(',').next() };
        dst.is_some_and(|d| exec.iter().any(|r| d.contains(r.as_str())))
    })
}

/// The instruction at byte `at` of `code`, as the translator reads it: a GFX12 one in GFX9 terms where GFX9 has
/// the same instruction (`gfx12::lower`).
fn decode_one(code: &[u8], at: u32, family: Family) -> std::result::Result<Inst, zlocm_isa::gfx9::Error> {
    match family {
        Family::Gfx9 => zlocm_isa::gfx9::decode(code, at),
        Family::Gfx12 => zlocm_isa::gfx12::decode(code, at).map(gfx12::lower),
    }
}

/// The `v_illegal` standing for an undecodable instruction at `at`.
fn illegal(at: u32) -> Inst {
    Inst {
        offset: at,
        len: 4,
        format: zlocm_isa::gfx9::Format::Sopp,
        op: 0,
        name: "v_illegal",
        dst: Operand::None,
        sdst: Operand::None,
        src: [Operand::None; 3],
        imm: 0,
        mods: Default::default(),
        dual: None,
    }
}

/// The instructions of the code at virtual address `addr`, their offsets being addresses in the code object.
fn decode(addr: u64, code: &[u8], family: Family) -> Result<Vec<Inst>> {
    let mut insts = Vec::new();
    let mut at = 0;
    while (at as usize) < code.len() {
        let i = decode_one(code, at, family).map_err(Error::Decode)?;
        at += i.len;
        insts.push(i);
    }
    if insts.is_empty() {
        return unsupported(format!("no code at {addr:#x}"));
    }
    for i in &mut insts {
        i.offset += addr as u32;
    }
    Ok(insts)
}

/// The ZLOCM_TRACE points for kernel `name`: `[KERNEL_PART@]PC:REG,REG;...` (PC a code-object address in hex,
/// as llvm-objdump shows it; REG v<n>, s<n>, exec or vcc).
fn trace_points(name: &str) -> std::collections::HashMap<u32, Vec<String>> {
    let mut out = std::collections::HashMap::new();
    let Ok(spec) = std::env::var("ZLOCM_TRACE") else { return out };
    for point in spec.split(';').filter(|p| !p.is_empty()) {
        let (kernel, rest) = point.split_once('@').unwrap_or(("", point));
        let Some((pc, regs)) = rest.split_once(':') else { continue };
        let Ok(pc) = u32::from_str_radix(pc.trim_start_matches("0x"), 16) else { continue };
        if name.contains(kernel) {
            out.insert(pc, regs.split(',').map(str::to_string).collect());
        }
    }
    out
}

/// AGPR `n` is register `AGPR_BASE + n`: with no matrix unit they are just more vector registers.
pub(crate) const AGPR_BASE: u16 = 512;

fn agprs_as_vgprs(i: &Inst) -> Inst {
    let map = |o: Operand| match o {
        Operand::A(n) => Operand::V(AGPR_BASE + n),
        o => o,
    };
    let mut i = i.clone();
    i.dst = map(i.dst);
    i.sdst = map(i.sdst);
    i.src = i.src.map(map);
    i
}

/// The instructions reachable from the function entry `addr`, in address order, following branches and stopping
/// at returns, jumps and the end of the program: local functions have no symbol size to say where they end.
fn reachable(image: &Image, addr: u32, family: Family) -> Result<Vec<Inst>> {
    let addr = addr as u64;
    let (start, data) = image
        .segments
        .iter()
        .find(|(a, d)| *a <= addr && addr < a + d.len() as u64)
        .ok_or_else(|| Error::Unsupported(format!("no code at {addr:#x}")))?;
    // Offsets in the segment: a function's blocks need not all follow its entry.
    let code = &data[..];
    let mut found = std::collections::BTreeMap::new();
    let mut work = vec![(addr - start) as u32];
    while let Some(mut at) = work.pop() {
        while !found.contains_key(&at) {
            let i = match decode_one(code, at, family) {
                Ok(i) => i,
                // Padding at the end of the code after a path that does not return (s_trap): not reached.
                Err(zlocm_isa::gfx9::Error::Truncated { .. }) if !found.is_empty() => break,
                // An encoding the architecture (or this decoder) does not have: the hardware raises an illegal
                // instruction exception there, whose trap aborts the dispatch; translated as `v_illegal`, so that
                // only a kernel that reaches it fails.
                Err(zlocm_isa::gfx9::Error::Unknown { .. }) => {
                    found.insert(at, illegal(at));
                    break;
                }
                Err(e) => return Err(Error::Decode(e)),
            };
            if gfx9::is_branch(&i) {
                work.push(i.target());
            }
            let next = at + i.len;
            // A trap aborts the wave here.
            let stop = matches!(
                i.name,
                "s_endpgm" | "s_setpc_b64" | "s_branch" | "s_trap" | "s_rfe_b64" | "s_rfe_restore_b64" | "s_add_pc_i64"
            ) && !gfx9::debugtrap(&i)
                || i.name == "v_illegal";
            found.insert(at, i);
            if stop {
                break;
            }
            at = next;
        }
    }
    Ok(found
        .into_values()
        .map(|mut i| {
            i.offset += *start as u32;
            i
        })
        .collect())
}

/// The code-object address that `insts[at]` (`s_swappc_b64` / `s_setpc_b64` of `s[pair:pair+1]`) jumps to, when
/// the code computed it from `s_getpc_b64` as compilers do: adding a PC-relative offset (a constant, or a register
/// set to one in between, as Tensile's long branches do), then maybe loading the address from the GOT. Calls in
/// between keep the registers (callee-saved), as compilers rely on when calling through them again.
fn callee(insts: &[&Inst], at: usize, pair: u8, image: &Image) -> Option<u32> {
    match trace(insts, at, pair, image, true)? {
        Path::To(t) => Some(t),
        Path::Dead => None,
    }
}

/// Where the sequence from `s_getpc_b64` to `insts[at]` leads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Path {
    /// To this address.
    To(u32),
    /// Nowhere: a branch before `insts[at]` that compares constants always leaves (the other arm of a Tensile long
    /// branch, which handles the offset's other sign).
    Dead,
}

/// The SCC of `s_cmp_<op>_<i32|u32>` on the constants `a` and `b`.
fn compare(name: &str, a: Option<u32>, b: Option<u32>) -> Option<bool> {
    let (a, b) = (a?, b?);
    let (op, ty) = name.strip_prefix("s_cmp_")?.split_once('_')?;
    let (x, y) = match ty {
        "i32" => (a as i32 as i64, b as i32 as i64),
        "u32" => (a as i64, b as i64),
        _ => return None,
    };
    Some(match op {
        "eq" => x == y,
        "lg" => x != y,
        "gt" => x > y,
        "ge" => x >= y,
        "lt" => x < y,
        "le" => x <= y,
        _ => return None,
    })
}

/// `callee`'s walk: the address, or that the code never reaches `insts[at]` this way. With `whole`, only when no
/// other path enters the sequence; without, the value the sequence itself computes.
fn trace(insts: &[&Inst], at: usize, pair: u8, image: &Image, whole: bool) -> Option<Path> {
    let start = (at.saturating_sub(512)..at)
        .rev()
        .find(|&j| insts[j].name == "s_getpc_b64" && insts[j].dst == Operand::S(pair))?;
    // The instructions in between run in order, every time: branches among them leave (their targets are
    // elsewhere) or skip forward over code that cannot reach `at` (Tensile's long branches pick the add or the
    // subtract of the offset so), and no other branch enters, but a loop's back edge from code that keeps the pair.
    let (first, last) = (insts[start].offset, insts[at].offset);
    let writes_pair = |i: &Inst| writes_pair(i, pair);
    let skip = |b: &Inst| first <= b.offset && b.offset < b.target() && b.target() <= last;
    let enters = |b: &Inst| {
        gfx9::is_branch(b)
            && !skip(b)
            && first < b.target()
            && b.target() <= last
            && (b.offset <= last || insts.iter().any(|i| last < i.offset && i.offset <= b.offset && writes_pair(i)))
    };
    if whole && insts.iter().any(|b| enters(b)) {
        return None;
    }
    let mut v = insts[start].offset as u64 + 4;
    let mut carry = 0;
    // Other scalar registers known to hold a constant.
    let mut known = std::collections::HashMap::<u8, u32>::new();
    // SCC, when a comparison of constants set it.
    let mut scc = None;
    let mut j = start + 1;
    while j < at {
        let i = insts[j];
        j += 1;
        if gfx9::is_branch(i) {
            let taken = match i.name {
                "s_cbranch_scc1" => scc,
                "s_cbranch_scc0" => scc.map(|c: bool| !c),
                _ => None,
            };
            if taken == Some(true) && !skip(i) {
                return Some(Path::Dead);
            }
            if skip(i) {
                // Skipped code that ends in a transfer of its own does not reach `at`: the path takes the branch.
                // Skipped code that falls through to the target is a second path, with values of its own.
                let to = insts.iter().position(|x| x.offset == i.target())?;
                let ends = |x: &&Inst| matches!(x.name, "s_branch" | "s_setpc_b64" | "s_endpgm");
                if !insts[j..to].iter().any(ends) {
                    return None;
                }
                j = to;
            }
            continue;
        }
        let konst = |o: Operand| match o {
            Operand::Lit(x) => Some(x),
            Operand::Int(x) => Some(x as u32),
            Operand::S(r) => known.get(&r).copied(),
            _ => None,
        };
        if let Some(c) = compare(i.name, konst(i.src[0]), konst(i.src[1])) {
            scc = Some(c);
        } else if i.name.starts_with("s_") && !matches!(i.name, "s_mov_b32" | "s_mov_b64" | "s_movk_i32" | "s_nop") {
            scc = None;
        }
        let Operand::S(d) = i.dst else { continue };
        let width = sgpr_width(i.name);
        if d + width <= pair || d >= pair + 2 {
            let value = match (i.name, konst(i.src[0]), konst(i.src[1])) {
                ("s_mov_b32", Some(a), _) => Some(a),
                ("s_movk_i32", ..) => Some(i.imm as u32),
                ("s_add_i32" | "s_add_u32", Some(a), Some(b)) => Some(a.wrapping_add(b)),
                ("s_sub_i32" | "s_sub_u32", Some(a), Some(b)) => Some(a.wrapping_sub(b)),
                ("s_mul_i32", Some(a), Some(b)) => Some(a.wrapping_mul(b)),
                ("s_lshl_b32", Some(a), Some(b)) => Some(a << (b & 31)),
                ("s_abs_i32", Some(a), _) => Some((a as i32).unsigned_abs()),
                _ => None,
            };
            for r in d..d + width {
                known.remove(&r);
            }
            if let (Some(x), 1) = (value, width) {
                known.insert(d, x);
            }
            continue;
        }
        let other = |i: &Inst, r: u8| {
            if i.src[0] == Operand::S(r) {
                konst(i.src[1])
            } else if i.src[1] == Operand::S(r) {
                konst(i.src[0])
            } else {
                None
            }
        };
        match i.name {
            "s_add_u32" if d == pair => {
                let (lo, c) = (v as u32).overflowing_add(other(i, pair)?);
                v = v & !0xFFFF_FFFF | lo as u64;
                carry = c as u32;
            }
            "s_addc_u32" if d == pair + 1 => {
                let hi = ((v >> 32) as u32).wrapping_add(other(i, pair + 1)?).wrapping_add(carry);
                v = v & 0xFFFF_FFFF | (hi as u64) << 32;
            }
            // GFX12's 64-bit add of a 64-bit literal.
            "s_add_nc_u64" if d == pair && i.src[0] == Operand::S(pair) => {
                let Operand::Lit64(x) = i.src[1] else { return None };
                v = v.wrapping_add(x);
            }
            "s_sub_u32" if d == pair && i.src[0] == Operand::S(pair) => {
                let (lo, b) = (v as u32).overflowing_sub(konst(i.src[1])?);
                v = v & !0xFFFF_FFFF | lo as u64;
                carry = b as u32;
            }
            "s_subb_u32" if d == pair + 1 && i.src[0] == Operand::S(pair + 1) => {
                let hi = ((v >> 32) as u32).wrapping_sub(konst(i.src[1])?).wrapping_sub(carry);
                v = v & 0xFFFF_FFFF | (hi as u64) << 32;
            }
            "s_load_dwordx2" if d == pair && i.src[0] == Operand::S(pair) && i.src[1] == Operand::None => {
                let got = v.wrapping_add(i.imm as i64 as u64);
                v = image.relative.iter().find(|r| r.0 == got)?.1 as u64;
            }
            _ => return None,
        }
    }
    u32::try_from(v).ok().map(Path::To)
}

/// A PTX function `Em::outline` made: how many values it returns, whether it takes `%ldsend` and exec after its
/// arguments, and its text.
#[derive(Clone)]
pub(crate) struct Helper {
    results: usize,
    ldsend: bool,
    exec: bool,
    text: String,
}

/// A predicated 32-bit move `@p mov.b32 x, y` as the select `selp.b32 x, y, x, p`, which writes `x` whatever `p`:
/// ptxas takes much longer over code whose registers are written under predicates (a third of the time for
/// kernels of tens of thousands of instructions), and every masked vector write is one. None for other lines.
fn unpredicated(l: &str) -> Option<String> {
    let (pred, rest) = l.strip_prefix('@')?.split_once(' ')?;
    let (x, y) = rest.strip_prefix("mov.b32 ")?.split_once(", ")?;
    if y.contains(['{', '[', ' ']) || x.contains(['{', ' ']) {
        return None;
    }
    Some(match pred.strip_prefix('!') {
        Some(p) => format!("selp.b32 {x}, {x}, {y}, {p}"),
        None => format!("selp.b32 {x}, {y}, {x}, {pred}"),
    })
}

/// Moves (`op` "ld" or "st") between the 32-bit registers `regs` and the parameter array `array`, four at a time.
fn params(op: &str, array: &str, regs: &[String]) -> String {
    let mut o = String::new();
    let mut at = 0;
    for chunk in regs.chunks(4) {
        for part in if chunk.len() == 3 { chunk.chunks(2).collect() } else { vec![chunk] } {
            let list = part.join(", ");
            let (v, regs) = match part.len() {
                1 => (String::new(), list),
                n => (format!(".v{n}"), format!("{{{list}}}")),
            };
            if op == "ld" {
                let _ = writeln!(o, "\tld.param{v}.b32 {regs}, [{array}+{at}];");
            } else {
                let _ = writeln!(o, "\tst.param{v}.b32 [{array}+{at}], {regs};");
            }
            at += 4 * part.len();
        }
    }
    o
}

/// PTX text under construction, with its temporaries.
pub(crate) struct Em {
    pub body: String,
    /// Lanes per thread: 2 for wave64, 1 for wave32.
    pub halves: usize,
    /// The instruction encodings translated.
    pub family: Family,
    t32: u32,
    t64: u32,
    tp: u32,
    vregs: BTreeSet<u16>,
    pub targets: BTreeSet<u32>,
    /// Vector register writes of the instruction being translated, made when it is done.
    pub pending: Vec<String>,
    /// Target of each `s_setpc_b64` (by its address) that jumps to a known address in the function.
    pub jumps: std::collections::BTreeMap<u32, u32>,
    /// Callee of each `s_swappc_b64` (by its address).
    pub calls: std::collections::BTreeMap<u32, Vec<u32>>,
    /// The callees whose code runs at a distance from this code's code base (`Image::displaced`): theirs less this
    /// code's. A call through a pointer compares its full address there, and the callee gets its own code base.
    pub call_deltas: std::collections::BTreeMap<u32, i64>,
    /// Target of each `s_call_b64` (by its address) to a subroutine of the kernel.
    pub local_calls: std::collections::BTreeMap<u32, u32>,
    /// Calls and jumps the code never reaches (`Unit::dead`): traps.
    pub dead: BTreeSet<u32>,
    /// Where the kernel's `s_setpc_b64`s to addresses not known at the instruction may go.
    pub indirect: Vec<u32>,
    /// Whether this is a called function (a PTX `.func`), not the kernel.
    pub func: bool,
    /// Whether LDS is in global memory (`Module::global_lds`): `%ldsg` is the workgroup's slot, `%ldsbase` 0.
    pub global_lds: bool,
    /// Whether this function prints ZLOCM_TRACE points.
    uses_tracebuf: bool,
    /// Logical workgroups in an AMD cluster.
    pub cluster: Option<[u32; 3]>,
    pub cluster_blocks: bool,
    clustered_named: Option<u32>,
    /// Named-barrier allocation reported by a split ordinary workgroup barrier.
    split_workgroup: Option<u32>,
    sampled: bool,
    sample_calls: bool,
    pub uses_scratch: bool,
    pub uses_trap_print: bool,
    /// Whether the byte-by-byte functions for unaligned accesses are called.
    pub uses_unaligned: bool,
    /// printf formats of the ZLOCM_TRACE points, and the most values one prints.
    traces: Vec<String>,
    trace_values: usize,
    pub uses_clock: bool,
    pub uses_two_by_pi: bool,
    /// CUDA threads in the largest workgroup the kernel allows.
    pub max_threads: u32,
    /// The VGPRs the kernel allocates (all 256 in a function).
    pub vgprs: u16,
    /// The operands `s_set_gpr_idx_on` indexes until `s_set_gpr_idx_off`.
    pub gpr_idx: Option<u8>,
    /// The predicate of `s_setvskip`'s VSKIP while it may be set: vector instructions are skipped, as if no lane
    /// were active (the exec predicates leave it out).
    pub vskip: Option<String>,
    /// GFX12's VGPR MSBs (`s_set_vgpr_msb`): bits 8-9 of the VGPR numbers of src0 (bits 1:0), src1 (3:2), src2
    /// (5:4) and the destination (7:6) of the instructions that follow. The compiler zeroes them at the end of
    /// each block, so they hold in address order.
    pub vgpr_msb: u8,
    /// GFX9's MODE register as the code has set it so far, in address order (`s_setreg`), for `s_getreg` to read:
    /// round to nearest, f32 denormals flushed, f64/f16 denormals kept, IEEE and DX10 clamp on at the start.
    pub mode: u32,
    /// The state of the scalar instructions of `gfx9::scalar`: MODE as known, the fork/join points.
    pub scalar: gfx9::scalar::State,
    /// PTX functions the code calls that are not translated code (`Em::outline`), by name: how many values each
    /// returns, and its text.
    pub helpers: std::collections::BTreeMap<String, Helper>,
}

impl Em {
    /// Prints, for each active lane, the registers `regs` (`v5`, `s10`, `exec`, `vcc`) before the instruction at
    /// `pc` runs: the ZLOCM_TRACE debugging aid.
    fn trace(&mut self, pc: u32, regs: &[&str]) {
        let k = self.traces.len();
        let mut fmt = format!("zlocm trace {pc:#x} wg %u wave %u lane %u:");
        for r in regs {
            let _ = write!(fmt, " {r}=%08x");
        }
        fmt.push('\n');
        self.traces.push(fmt);
        self.trace_values = self.trace_values.max(regs.len());
        for h in 0..self.halves {
            let (e, skip, t, fa, va) = (self.exec(h), format!("Z{pc}_{h}_{k}"), self.t(), self.d(), self.d());
            self.line(format!("@!{e} bra {skip}"));
            self.line(format!("mov.u32 {t}, %ctaid.x; st.local.u32 [tracebuf+0], {t}; st.local.u32 [tracebuf+4], %wave; add.u32 {t}, %lane, {}; st.local.u32 [tracebuf+8], {t}", 32 * h));
            for (n, r) in regs.iter().enumerate() {
                let v = match *r {
                    "exec" => format!("%s{}", EXEC as usize + h),
                    "vcc" => format!("%s{}", zlocm_isa::gfx9::VCC as usize + h),
                    r if r.starts_with('v') => r[1..].parse().map(|n| self.v(n, h)).unwrap_or_else(|_| "0".into()),
                    r if r.starts_with('s') => format!("%s{}", r[1..].parse::<u32>().unwrap_or(0).min(127)),
                    _ => "0".into(),
                };
                self.line(format!("mov.b32 {t}, {v}; st.local.u32 [tracebuf+{}], {t}", 12 + 4 * n));
            }
            self.print(&format!("tracefmt{k}"), "tracebuf", &fa, &va);
            let _ = writeln!(self.body, "{skip}:");
        }
    }

    /// Prints with `vprintf` the global format `fmt` and the values in the local buffer `buf`, through the 64-bit
    /// temporaries `fa` and `va`.
    pub fn print(&mut self, fmt: &str, buf: &str, fa: &str, va: &str) {
        self.line(format!(
            "mov.u64 {fa}, {fmt}; cvta.global.u64 {fa}, {fa}; mov.u64 {va}, {buf}; cvta.local.u64 {va}, {va}"
        ));
        self.line(format!("{{ .param .b64 f; .param .b64 v; .param .b32 r; st.param.b64 [f], {fa}; st.param.b64 [v], {va}; call.uni (r), vprintf, (f, v); }}"));
    }

    /// Marks the end of an instruction as where `split::split` may cut, unless VSKIP may be set: a piece and its
    /// caller derive their exec predicates from EXEC alone.
    fn cut_point(&mut self) {
        if self.vskip.is_none() {
            let _ = writeln!(self.body, "{}", split::CUT);
        }
    }

    /// Makes the pending vector register writes.
    pub fn commit(&mut self) {
        for w in std::mem::take(&mut self.pending) {
            self.line(w);
        }
    }

    /// An empty `Em` for code of `halves` lanes per thread, translated as this one's is (family, LDS place).
    pub(crate) fn like(&self, halves: usize) -> Em {
        let mut em = Em::new(halves);
        em.family = self.family;
        em.global_lds = self.global_lds;
        em
    }

    /// Declarations of the temporaries the code takes.
    pub(crate) fn temp_regs(&self) -> String {
        format!(
            "\t.reg .b32 %t<{}>;\n\t.reg .b64 %d<{}>;\n\t.reg .pred %p<{}>;\n",
            self.t32.max(1),
            self.t64.max(1),
            self.tp.max(1)
        )
    }

    fn new(halves: usize) -> Self {
        Em {
            body: String::new(),
            halves,
            family: Family::Gfx9,
            t32: 0,
            t64: 0,
            tp: 0,
            vregs: BTreeSet::new(),
            targets: BTreeSet::new(),
            pending: Vec::new(),
            jumps: Default::default(),
            calls: Default::default(),
            call_deltas: Default::default(),
            local_calls: Default::default(),
            dead: Default::default(),
            indirect: Vec::new(),
            func: false,
            uses_tracebuf: false,
            uses_scratch: false,
            global_lds: false,
            cluster: None,
            cluster_blocks: false,
            clustered_named: None,
            split_workgroup: None,
            sampled: false,
            sample_calls: false,
            uses_trap_print: false,
            uses_unaligned: false,
            traces: Vec::new(),
            trace_values: 0,
            uses_two_by_pi: false,
            uses_clock: false,
            max_threads: 1024,
            vgprs: 256,
            gpr_idx: None,
            vskip: None,
            vgpr_msb: 0,
            mode: 0x3C0,
            scalar: Default::default(),
            helpers: Default::default(),
        }
    }

    /// Calls the module's PTX function `name` with the 32-bit values `args`, returning (in new temporaries) the
    /// values it returns; the first call makes the function, of the code `body` emits into a function whose
    /// registers `%v<j>_0` hold `args`, returning what `body` returns. In it `%lane` and `%ldsend` are this code's,
    /// and `%ex0` is `exec` (true when None). With `guarded` only the threads `exec` holds call it (so `%ex0` is
    /// true in it) and the values are written only in theirs; a function that trades values between threads is
    /// called by all. Code written once and called from many places keeps kernels small enough for ptxas: what is
    /// the same at each place goes in `name`.
    pub fn outline(
        &mut self,
        name: &str,
        args: &[String],
        exec: Option<&str>,
        guarded: bool,
        body: impl FnOnce(&mut Em) -> Result<Vec<String>>,
    ) -> Result<Vec<String>> {
        if !self.helpers.contains_key(name) {
            let mut sub = self.like(1);
            let values = body(&mut sub)?;
            let ldsend = sub.body.contains("%ldsend");
            let exec = !guarded && exec.is_some() && sub.body.contains("%ex0");
            let inputs: Vec<String> = (0..args.len())
                .map(|j| format!("%v{j}_0"))
                .chain(ldsend.then(|| "%ldsend".to_string()))
                .chain(exec.then(|| "%sccw".to_string()))
                .collect();
            let mut o = format!(
                ".func (.param .align 16 .b8 zhr[{}]) {name}(.param .align 16 .b8 zha[{}])\n{{\n",
                4 * values.len().max(1),
                4 * inputs.len().max(1)
            );
            o.push_str("\t.reg .b32 %lane, %ldsend, %sccw;\n\t.reg .b64 %ldsg;\n\t.reg .pred %ex0;\n");
            if sub.body.contains("%ldsg") {
                o.push_str("\tld.shared.u64 %ldsg, [lds];\n");
            }
            for v in (0..args.len() as u16).chain(sub.vregs.iter().copied()).collect::<BTreeSet<_>>() {
                o.push_str(&format!("\t.reg .b32 %v{v}_0;\n"));
            }
            o.push_str(&sub.temp_regs());
            o.push_str("\tmov.u32 %lane, %laneid;\n");
            o.push_str(&params("ld", "zha", &inputs));
            o.push_str(if exec { "\tsetp.ne.u32 %ex0, %sccw, 0;\n" } else { "\tsetp.eq.u32 %ex0, 0, 0;\n" });
            o.push_str(&sub.body);
            o.push_str(&params("st", "zhr", &values));
            o.push_str("\tret;\n}\n");
            self.uses_unaligned |= sub.uses_unaligned;
            self.helpers.append(&mut sub.helpers);
            self.helpers.insert(name.to_string(), Helper { results: values.len(), ldsend, exec, text: o });
        }
        let h = &self.helpers[name];
        let (results, ldsend, pass_exec) = (h.results, h.ldsend, h.exec);
        let mut inputs = args.to_vec();
        if ldsend {
            inputs.push("%ldsend".into());
        }
        if pass_exec {
            let w = self.t();
            self.line(format!("selp.b32 {w}, 1, 0, {}", exec.unwrap_or("1")));
            inputs.push(w);
        }
        let mut call = format!(
            "{{ .param .align 16 .b8 zca[{}]; .param .align 16 .b8 zcr[{}]; ",
            4 * inputs.len().max(1),
            4 * results.max(1)
        );
        call.push_str(&params("st", "zca", &inputs));
        let out: Vec<String> = (0..results).map(|_| self.t()).collect();
        let (pred, uni) = match exec {
            Some(e) if guarded => (format!("@{e} "), ""),
            _ => (String::new(), ".uni"),
        };
        call.push_str(&format!("{pred}call{uni} (zcr), {name}, (zca); "));
        call.push_str(&params("ld", "zcr", &out));
        call.push('}');
        self.line(call);
        Ok(out)
    }

    pub fn line(&mut self, s: impl AsRef<str>) {
        for l in s.as_ref().split(';').map(str::trim).filter(|l| !l.is_empty()) {
            self.body.push('\t');
            match unpredicated(l) {
                Some(l) => self.body.push_str(&l),
                None => self.body.push_str(l),
            }
            self.body.push_str(if l == "}" { "\n" } else { ";\n" });
        }
    }
    pub fn t(&mut self) -> String {
        self.t32 += 1;
        format!("%t{}", self.t32 - 1)
    }
    /// A new 64-bit temporary if `wide`, else a 32-bit one.
    pub fn temp(&mut self, wide: bool) -> String {
        if wide { self.d() } else { self.t() }
    }
    pub fn d(&mut self) -> String {
        self.t64 += 1;
        format!("%d{}", self.t64 - 1)
    }
    pub fn p(&mut self) -> String {
        self.tp += 1;
        format!("%p{}", self.tp - 1)
    }
    pub fn v(&mut self, n: u16, h: usize) -> String {
        self.vregs.insert(n);
        format!("%v{n}_{h}")
    }

    /// Whether half `h`'s lane of this thread is active.
    pub fn exec(&mut self, h: usize) -> String {
        self.bit(EXEC, h)
    }
    /// Half `h`'s lane bit of the lane mask in `s[base:base+1]`. Exec's are kept in `%ex<h>`, made again after
    /// each instruction that names exec (`refresh_exec`).
    pub fn bit(&mut self, base: u8, h: usize) -> String {
        if base == EXEC {
            return format!("%ex{h}");
        }
        let (t, p) = (self.t(), self.p());
        self.line(format!("and.b32 {t}, %s{}, %lmask; setp.ne.b32 {p}, {t}, 0", base as usize + h));
        p
    }
    /// Makes `%ex<h>` again from the exec mask.
    pub fn refresh_exec(&mut self) {
        for h in 0..self.halves {
            let t = self.t();
            let e = EXEC as usize + h;
            self.line(format!("and.b32 {t}, %s{e}, %lmask; setp.ne.b32 %ex{h}, {t}, 0"));
            if let Some(p) = self.vskip.clone() {
                self.line(format!("and.pred %ex{h}, %ex{h}, !{p}"));
            }
        }
    }
    /// Writes a lane mask: lane bit = `preds[h]` for each half.
    pub fn put_mask(&mut self, dst: Operand, preds: &[String]) -> Result<()> {
        let Operand::S(n) = dst else { return unsupported(format!("lane mask written to {dst:?}")) };
        for (h, p) in preds.iter().enumerate() {
            self.line(format!("vote.sync.ballot.b32 %s{}, {p}, 0xffffffff", n as usize + h));
        }
        Ok(())
    }

    fn prologue(&mut self, k: &Kernel) -> Result<()> {
        let d = &k.descriptor;
        let user_sgprs = d.user_sgprs();
        // Scalar registers start out equal in every thread: a branch on one the kernel never wrote stays uniform.
        for n in 0..128 {
            self.line(format!("mov.b32 %s{n}, 0"));
        }
        self.line("setp.ne.u32 %scc, 0, 0");
        // AMD work-item index of each half, the workgroup size from the dispatch packet, and the exec mask of
        // lanes inside the workgroup.
        self.lane_values();
        self.line("ld.param.u16 %bx, [packet+4]; ld.param.u16 %by, [packet+6]; ld.param.u16 %bz, [packet+8]");
        if let Some(dims) = self.cluster.filter(|_| !self.cluster_blocks) {
            self.cluster_values(dims);
        }
        // A grid size that is not a multiple of the workgroup size leaves a partial last workgroup in that
        // dimension, as AMD's dispatch does: what remains of the grid (the hardware packs its work-items into
        // waves by its own size).
        for (b, at, id) in [("%bx", 12, "x"), ("%by", 16, "y"), ("%bz", 20, "z")] {
            let (g, u) = (self.t(), self.t());
            self.line(format!("ld.param.u32 {g}, [packet+{at}]"));
            self.line(format!("mov.u32 {u}, %ctaid.{id}; mul.lo.u32 {u}, {u}, {b}"));
            self.line(format!("sub.u32 {g}, {g}, {u}; min.u32 {b}, {b}, {g}"));
        }
        self.line("mul.lo.u32 %bsize, %bx, %by; mul.lo.u32 %bsize, %bsize, %bz");
        for h in 0..self.halves {
            let (i, q, x, y, z, p) = (self.t(), self.t(), self.t(), self.t(), self.t(), self.p());
            let v0 = self.v(0, h);
            self.line(format!("mad.lo.u32 {i}, %wave, {}, %lane; add.u32 {i}, {i}, {}", 32 * self.halves, 32 * h));
            self.line(format!("setp.lt.u32 {p}, {i}, %bsize"));
            self.line(format!("vote.sync.ballot.b32 %s{}, {p}, 0xffffffff", EXEC as usize + h));
            // Packed work-item ids (GFX90A and later): x | y << 10 | z << 20.
            self.line(format!(
                "rem.u32 {x}, {i}, %bx; div.u32 {q}, {i}, %bx; rem.u32 {y}, {q}, %by; div.u32 {z}, {q}, %by"
            ));
            self.line(format!(
                "shl.b32 {y}, {y}, 10; shl.b32 {z}, {z}, 20; or.b32 {v0}, {x}, {y}; or.b32 {v0}, {v0}, {z}"
            ));
        }
        self.refresh_exec();
        let mut s = 0usize;
        for (u, n) in user_sgprs {
            match u {
                UserSgpr::KernargSegmentPtr | UserSgpr::DispatchPtr => {
                    let a = self.d();
                    let (param, offset) = if u == UserSgpr::DispatchPtr {
                        ("packet", format!(" add.u64 {a}, {a}, {PACKET_BYTES};"))
                    } else {
                        ("kernarg", String::new())
                    };
                    self.line(format!(
                        "mov.u64 {a}, {param}; cvta.param.u64 {a}, {a};{offset} mov.b64 {{%s{s}, %s{}}}, {a}",
                        s + 1
                    ));
                }
                _ => (0..n as usize).for_each(|k| self.line(format!("mov.b32 %s{}, 0", s + k))),
            }
            s += n as usize;
        }
        // Kernel arguments preloaded into the SGPRs after these (KERNARG_PRELOAD_SPEC_LENGTH dwords) are loaded by
        // the 256 bytes of code at the entry, which hardware that preloads skips and this runs.
        let preloaded = (d.kernarg_preload & 0x7f) as usize;
        let count = if self.family == Family::Gfx12 { d.user_sgpr_count_gfx1250() } else { d.user_sgpr_count() };
        // gfx1250 assembly kernels may declare more user SGPRs than they enable (all 32): the rest hold nothing.
        let known = (s + preloaded) as u32;
        if known != count && !(self.family == Family::Gfx12 && known < count) {
            return unsupported(format!("{count} user SGPRs, of which zlocm knows {known}"));
        }
        s += preloaded;
        if self.family == Family::Gfx12 {
            (s..count as usize).for_each(|k| self.line(format!("mov.b32 %s{k}, 0")));
            // Architected workgroup ids: x in ttmp9, y | z << 16 in ttmp7; ttmp6 holds the cluster's shape and the
            // workgroup's place in it, zero for no clusters (as HW_REG_IB_STS2 reads); ttmp8[29:25] is the wave's
            // number in the workgroup.
            let t = self.t();
            if self.cluster_blocks {
                self.line("shl.b32 %s116, %wave, 25");
                cluster::init(self, self.cluster.unwrap());
            } else {
                self.line("mov.u32 %s117, %ctaid.x; shl.b32 %s116, %wave, 25");
                if self.cluster.is_none() {
                    self.line("mov.u32 %s114, 0");
                }
                self.line(format!("mov.u32 %s115, %ctaid.y; mov.u32 {t}, %ctaid.z; bfi.b32 %s115, {t}, %s115, 16, 16"));
            }
        } else {
            self.workgroup_sgprs(d, s);
        }
        self.line("ld.param.u64 %codebase, [codebase]");
        if self.global_lds {
            self.take_lds_slot();
        }
        self.lds_values();
        if self.has_split_workgroup_state() {
            cluster_named::init(self);
        }
        // Waves past a partial workgroup's work-items do not exist on AMD: they end here (after the workgroup's
        // LDS slot is taken, which all its threads wait for).
        let (first, within) = (self.t(), self.p());
        self.line(format!("mul.lo.u32 {first}, %wave, {}; setp.lt.u32 {within}, {first}, %bsize", 32 * self.halves));
        self.line(format!("@{within} bra ZWAVE"));
        self.end_cuda_wave();
        let _ = writeln!(self.body, "ZWAVE:");
        Ok(())
    }

    /// `%ldsbase`, `%ldsend` and, with LDS in global memory, `%ldsg`: from the shared memory the kernel's start
    /// left them in then (`take_lds_slot`), else from the dynamic shared memory that is LDS.
    fn lds_values(&mut self) {
        if self.global_lds {
            self.line("mov.u32 %ldsbase, 0; ld.shared.u32 %ldsend, [lds+16]; ld.shared.u64 %ldsg, [lds]");
        } else {
            self.line("mov.u32 %ldsbase, lds");
            if self.cluster.is_some() && !self.cluster_blocks {
                let stride = self.t();
                self.line("ld.param.u32 %ldsend, [packet+28]");
                self.line(format!(
                    "add.u32 {stride}, %ldsend, 15; and.b32 {stride}, {stride}, -16; mad.lo.u32 %ldsbase, %cluster_wg, {stride}, %ldsbase"
                ));
            } else {
                self.line("mov.u32 %ldsend, %dynamic_smem_size");
            }
            self.line("add.u32 %ldsend, %ldsend, %ldsbase");
        }
    }

    fn cluster_values(&mut self, [x, y, z]: [u32; 3]) {
        let (t, q, local_x, local_y) = (self.t(), self.t(), self.t(), self.t());
        self.line("mul.lo.u32 %cluster_threads, %bx, %by; mul.lo.u32 %cluster_threads, %cluster_threads, %bz");
        self.line("add.u32 %cluster_threads, %cluster_threads, 31; and.b32 %cluster_threads, %cluster_threads, -32");
        self.line(format!(
            "mov.u32 {t}, %tid.x; div.u32 %cluster_wg, {t}, %cluster_threads; rem.u32 {t}, {t}, %cluster_threads; shr.u32 %wave, {t}, 5"
        ));
        self.line(format!("rem.u32 {local_x}, %cluster_wg, {x}; div.u32 {q}, %cluster_wg, {x}"));
        self.line(format!("rem.u32 {local_y}, {q}, {y}; div.u32 {q}, {q}, {y}"));
        let shape = ((x - 1) << 12) | ((y - 1) << 16) | ((z - 1) << 20) | ((x * y * z - 1) << 24);
        self.line(format!(
            "shl.b32 {local_y}, {local_y}, 4; shl.b32 {q}, {q}, 8; or.b32 %s114, {local_x}, {local_y}; or.b32 %s114, %s114, {q}; or.b32 %s114, %s114, {shape}"
        ));
    }

    pub(crate) fn workgroup_barrier(&mut self) {
        if self.cluster.is_some() && !self.cluster_blocks {
            let barrier = self.t();
            self.line(format!("add.u32 {barrier}, %cluster_wg, 1; bar.sync {barrier}, %cluster_threads"));
        } else {
            self.line("bar.sync 0");
        }
    }

    /// The workgroup's first thread takes a free slot of the LDS pool (`LDS_POOL_FLAGS`), looking from the one
    /// its workgroup number names, and leaves the slot's address and number, a count of ended waves, the LDS
    /// bytes and the pool's address in shared memory (`LDS_SHARED_BYTES`) for the workgroup.
    fn take_lds_slot(&mut self) {
        let (first, n, slot, flag, old, stride) = (self.p(), self.t(), self.t(), self.d(), self.t(), self.t());
        let (pool, at, busy) = (self.d(), self.d(), self.p());
        self.line(format!("mov.u32 {n}, %tid.x; setp.eq.u32 {first}, {n}, 0; @!{first} bra ZLDS1"));
        self.line(format!("ld.param.u64 {pool}, [ldspool]; ld.global.u32 {n}, [{pool}]"));
        self.line(format!("mov.u32 {slot}, %ctaid.x; rem.u32 {slot}, {slot}, {n}"));
        let _ = writeln!(self.body, "ZLDS0:");
        self.line(format!("mul.wide.u32 {flag}, {slot}, 4; add.u64 {flag}, {flag}, {pool}"));
        self.line(format!("atom.acquire.gpu.global.cas.b32 {old}, [{flag}+{LDS_POOL_FLAGS}], 0, 1"));
        self.line(format!("setp.ne.u32 {busy}, {old}, 0; @{busy} add.u32 {slot}, {slot}, 1"));
        self.line(format!("@{busy} rem.u32 {slot}, {slot}, {n}; @{busy} bra ZLDS0"));
        self.line(format!("ld.global.u32 {stride}, [{pool}+4]; ld.global.u32 {old}, [{pool}+8]"));
        self.line(format!(
            "cvt.u64.u32 {at}, {old}; add.u64 {at}, {at}, {pool}; mad.wide.u32 {at}, {slot}, {stride}, {at}"
        ));
        self.line(format!("st.shared.u64 [lds], {at}; st.shared.u32 [lds+8], {slot}; st.shared.u32 [lds+12], 0"));
        self.line(format!(
            "ld.param.u32 {old}, [packet+28]; st.shared.u32 [lds+16], {old}; st.shared.u64 [lds+24], {pool}"
        ));
        let _ = writeln!(self.body, "ZLDS1:");
        self.line("bar.sync 0");
    }

    /// The end of the wave (`s_endpgm`). With LDS in global memory the workgroup's last wave to end gives its slot
    /// back first.
    pub fn end_program(&mut self) {
        if self.split_workgroup.is_some() {
            cluster_named::retire(self);
        }
        self.end_cuda_wave();
    }

    fn end_cuda_wave(&mut self) {
        if self.cluster_blocks {
            cluster::leave(self);
        }
        if self.global_lds {
            let (lane0, last, ended, waves, slot) = (self.p(), self.p(), self.t(), self.t(), self.t());
            let (pool, flag) = (self.d(), self.d());
            self.line(format!("mov.u32 {ended}, %laneid; setp.eq.u32 {lane0}, {ended}, 0; mov.u32 {ended}, 0"));
            self.line(format!("@{lane0} atom.shared.add.u32 {ended}, [lds+12], 1"));
            self.line(format!("mov.u32 {waves}, %ntid.x; add.u32 {waves}, {waves}, 31; shr.u32 {waves}, {waves}, 5"));
            self.line(format!(
                "sub.u32 {waves}, {waves}, 1; setp.eq.u32 {last}, {ended}, {waves}; and.pred {last}, {last}, {lane0}"
            ));
            self.line(format!("@{last} ld.shared.u32 {slot}, [lds+8]; @{last} ld.shared.u64 {pool}, [lds+24]"));
            self.line(format!("@{last} mul.wide.u32 {flag}, {slot}, 4; @{last} add.u64 {flag}, {flag}, {pool}"));
            self.line(format!("@{last} atom.release.gpu.global.exch.b32 {slot}, [{flag}+{LDS_POOL_FLAGS}], 0"));
        }
        self.line("exit");
    }

    /// The state space and address of an access to LDS at the 32-bit LDS address `a` (`%ldsbase` added): `a`
    /// in shared memory, or with LDS in global memory the workgroup's slot plus `a`.
    pub fn lds_at(&mut self, a: &str) -> (&'static str, String) {
        if !self.global_lds {
            return (".shared", a.to_string());
        }
        let g = self.d();
        self.line(format!("cvt.u64.u32 {g}, {a}; add.u64 {g}, {g}, %ldsg"));
        (".global", g)
    }

    /// The system SGPRs from `s` on that a GFX9 kernel asks for: its workgroup ids, workgroup info and private
    /// segment offset.
    fn workgroup_sgprs(&mut self, d: &zlocm_loader::kernel::Descriptor, mut s: usize) {
        for (dim, on) in ["x", "y", "z"].iter().zip(d.workgroup_ids()) {
            if on {
                self.line(format!("mov.u32 %s{s}, %ctaid.{dim}"));
                s += 1;
            }
        }
        if d.workgroup_info() {
            self.line(format!("mov.b32 %s{s}, 0"));
            s += 1;
        }
        if d.private_segment() {
            self.line(format!("mov.b32 %s{s}, 0"));
        }
    }

    /// A called function's start: its state from the `zi` parameter, the code base and private segments from the
    /// others, the rest made as the kernel makes it.
    fn function_prologue(&mut self) {
        let _ = writeln!(self.body, "\t//@load");
        self.called_values();
        self.refresh_exec();
    }

    /// What a called function (or a piece) makes for itself: the code base and private segments from its
    /// parameters, the lane values and LDS bounds as the kernel makes them.
    pub(crate) fn called_values(&mut self) {
        self.line("ld.param.u64 %codebase, [zc]");
        for h in 0..self.halves {
            self.line(format!("ld.param.u64 %priv{h}, [zp{h}]; cvta.to.local.u64 %priv{h}, %priv{h}"));
        }
        self.lane_values();
        if self.cluster.is_some() {
            cluster::CallContext { blocks: self.cluster_blocks, global_lds: self.global_lds }.load(self);
            if self.has_split_workgroup_state() {
                cluster_named::set_active(self);
            }
        } else {
            self.lds_values();
            if self.split_workgroup.is_some() {
                self.line("ld.shared.u32 %bsize, [workgroup_barrier_size]");
                cluster_named::set_active(self);
            }
        }
    }

    fn has_split_workgroup_state(&self) -> bool {
        self.split_workgroup.is_some() || self.clustered_named.is_some_and(|count| count > 0)
    }

    /// `%lane` (the thread's lane in its warp), its bit `%lmask`, the bits below it `%lmasklt`, and `%wave`, the
    /// warp's number in the workgroup.
    fn lane_values(&mut self) {
        self.line("mov.u32 %lane, %laneid; shl.b32 %lmask, 1, %lane; sub.u32 %lmasklt, %lmask, 1");
        self.line("mov.u32 %wave, %tid.x; shr.u32 %wave, %wave, 5");
    }

    /// The function's PTX: `head`, then its registers (`vregs` the VGPRs it holds), its local memory (with
    /// `scratch`, the kernel's private segments of that many bytes) and its code.
    fn function(self, head: &str, vregs: &BTreeSet<u16>, scratch: Option<u32>) -> String {
        let mut o = String::new();
        let _ = writeln!(o, "{head}\n{{");
        o.push_str(&state_regs("%scc", "%bx, %by, %bz, %bsize, %ldsbase, %ldsend, %sccw"));
        if self.cluster.is_some() {
            o.push_str("\t.reg .b32 %cluster_wg, %cluster_threads;\n");
        }
        if self.cluster_blocks {
            o.push_str(cluster::REGS);
        }
        if self.clustered_named.is_some_and(|count| count > 0) {
            o.push_str(cluster_named::REGS);
        }
        if self.split_workgroup.is_some() {
            o.push_str("\t.reg .b32 %workgroup_epoch;\n");
        }
        if self.has_split_workgroup_state() {
            o.push_str("\t.reg .pred %barrier_active;\n");
        }
        if self.sampled {
            o.push_str(pc_sampling::REGS);
        }
        if self.sample_calls {
            o.push_str(pc_sampling::CALL_REGS);
            if !self.func {
                o.push_str("\t.local .align 8 .b8 pcs_state[40];\n");
            }
        }
        // The exit a piece (`split::split`) took, where one has exits.
        if self.body.contains("%zxc") {
            let _ = writeln!(o, "\t.reg .b32 %zxc;\n\t.reg .pred %pzx;");
        }
        o.push_str(&vgpr_regs(vregs.iter().chain(self.vregs.difference(vregs)), self.halves));
        o.push_str(&self.temp_regs());
        if self.uses_trap_print {
            let _ = writeln!(o, "\t.local .align 4 .b8 trapbuf[{}];", 12 + 4 * TRAP_SGPRS);
        }
        if self.uses_tracebuf {
            let _ = writeln!(o, "\t.local .align 4 .b8 tracebuf[{}];", 4 * (3 + self.trace_values));
        }
        // Each lane half's private segment.
        // Each also as the generic address it came as, which calls pass on: a local address made generic again in
        // a function called from a function is not the caller's (ptxas; it took writes past the stack).
        let _ = writeln!(o, "\t.reg .b64 %priv<{}>;", self.halves);
        if let Some(scratch) = scratch {
            for h in 0..self.halves {
                let _ = writeln!(o, "\t.local .align 16 .b8 priv{h}_mem[{}];", scratch.max(16).next_multiple_of(16));
                let _ = writeln!(o, "\tmov.u64 %priv{h}, priv{h}_mem;");
            }
        }
        if head.starts_with(".visible .entry") {
            // A wave's VGPRs start as 0: kernels read registers no lane wrote (aiter's skinny GEMMs pass operands
            // never loaded, of lanes past the end of K, to MFMA, which reads every lane), where PTX's are undefined.
            for n in vregs.iter().chain(self.vregs.difference(vregs)) {
                for h in 0..self.halves {
                    let _ = writeln!(o, "\tmov.b32 %v{n}_{h}, 0;");
                }
            }
        }
        o.push_str(&self.body);
        o.push_str("}\n");
        o
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-ptx/lib.rs"]
mod tests;
