//! Cluster IDs and a split barrier for cooperatively scheduled CUDA blocks.

use crate::Em;
use std::fmt::Write;

pub(crate) const REGS: &str = "\t.reg .b64 %cluster_word;\n\t.reg .b32 %cluster_epoch;\n";
pub(crate) const CALL_PARAM: &str = ", .param .align 8 .b8 zcluster[40]";

/// The immutable part of the caller's workgroup and cluster state.
pub(crate) struct CallContext {
    pub blocks: bool,
    pub global_lds: bool,
}

impl CallContext {
    pub(crate) fn store(&self, ptx: &mut String) {
        for (offset, value) in self.words() {
            let _ = writeln!(ptx, "\tst.param.b32 [ccluster+{offset}], {value};");
        }
        if self.global_lds {
            ptx.push_str("\tst.param.b64 [ccluster+24], %ldsg;\n");
        }
        if self.blocks {
            ptx.push_str("\tst.param.b64 [ccluster+32], %cluster_word;\n");
        }
    }

    pub(crate) fn load(&self, em: &mut Em) {
        for (offset, value) in self.words() {
            em.line(format!("ld.param.b32 {value}, [zcluster+{offset}]"));
        }
        if self.global_lds {
            em.line("ld.param.b64 %ldsg, [zcluster+24]");
        }
        if self.blocks {
            em.line("ld.param.b64 %cluster_word, [zcluster+32]");
        }
    }

    fn words(&self) -> impl Iterator<Item = (u32, &'static str)> {
        [(0, "%wave"), (4, "%ldsbase"), (8, "%ldsend"), (12, "%cluster_wg"), (16, "%cluster_threads"), (20, "%bsize")]
            .into_iter()
            .filter(|&(offset, _)| offset != 16 || !self.blocks)
    }
}

/// Whether this requesting workgroup receives a multicast load. A zero mask selects the requester.
pub(crate) fn receives_load(em: &mut Em, bits: &str) -> String {
    let (mask, member, allowed) = (em.t(), em.t(), em.p());
    em.line(format!(
        "and.b32 {mask}, {bits}, 65535; shr.u32 {member}, {mask}, %cluster_wg; and.b32 {member}, {member}, 1; setp.eq.u32 {allowed}, {mask}, 0; setp.ne.or.u32 {allowed}, {member}, 0, {allowed}"
    ));
    allowed
}

/// Maps physical blocks to AMD cluster coordinates and sets the address of this cluster's barrier.
pub(crate) fn init(em: &mut Em, [x, y, z]: [u32; 3]) {
    let [lo_x, lo_y, lo_z, hi_x, hi_y, hi_z, nx, ny, index, tmp] = std::array::from_fn(|_| em.t());
    for (coord, size, local, group) in [("x", x, &lo_x, &hi_x), ("y", y, &lo_y, &hi_y), ("z", z, &lo_z, &hi_z)] {
        em.line(format!(
            "mov.u32 {group}, %ctaid.{coord}; rem.u32 {local}, {group}, {size}; div.u32 {group}, {group}, {size}"
        ));
    }
    em.line(format!("mad.lo.u32 %cluster_wg, {lo_z}, {y}, {lo_y}; mad.lo.u32 %cluster_wg, %cluster_wg, {x}, {lo_x}"));
    em.line(format!("mov.u32 %s117, {hi_x}; bfi.b32 %s115, {hi_z}, {hi_y}, 16, 16"));
    let shape = ((x - 1) << 12) | ((y - 1) << 16) | ((z - 1) << 20) | ((x * y * z - 1) << 24);
    em.line(format!(
        "shl.b32 {lo_y}, {lo_y}, 4; shl.b32 {lo_z}, {lo_z}, 8; or.b32 %s114, {lo_x}, {lo_y}; or.b32 %s114, %s114, {lo_z}; or.b32 %s114, %s114, {shape}"
    ));
    em.line(format!(
        "mov.u32 {nx}, %nctaid.x; div.u32 {nx}, {nx}, {x}; mov.u32 {ny}, %nctaid.y; div.u32 {ny}, {ny}, {y}"
    ));
    em.line(format!(
        "mad.lo.u32 {tmp}, {hi_z}, {ny}, {hi_y}; mad.lo.u32 {index}, {tmp}, {nx}, {hi_x}; ld.param.u64 %cluster_word, [cluster_state]; mad.wide.u32 %cluster_word, {index}, 8, %cluster_word"
    ));
    em.line("mov.u32 %cluster_epoch, 0");
    em.line(format!("mov.u32 {tmp}, %tid.x"));
    let first = em.p();
    em.line(format!("setp.eq.u32 {first}, {tmp}, 0; @{first} st.shared.u32 [cluster_exits], 0; bar.sync 0"));
}

/// Records this wave's workgroup signal once for the current generation.
pub(crate) fn arrive(em: &mut Em) {
    em.line("bar.warp.sync 0xffffffff");
    let lane_zero = em.p();
    em.line(format!("setp.eq.u32 {lane_zero}, %lane, 0"));
    change(em, lane_zero, false);
}

/// Waits for the generation this wave has not yet observed.
pub(crate) fn wait(em: &mut Em) {
    let label = format!("ZCL_WAIT{}", em.body.len());
    let (record, low, epoch, ready) = (em.d(), em.t(), em.t(), em.p());
    let _ = writeln!(em.body, "{label}:");
    em.line(format!(
        "ld.acquire.gpu.global.u64 {record}, [%cluster_word]; mov.b64 {{{low}, {epoch}}}, {record}; setp.eq.u32 {ready}, {epoch}, %cluster_epoch; @{ready} bra {label}; add.u32 %cluster_epoch, %cluster_epoch, 1"
    ));
    em.line("bar.warp.sync 0xffffffff");
}

/// Removes the workgroup when its last wave exits, which can complete the current generation.
pub(crate) fn leave(em: &mut Em) {
    em.line("bar.warp.sync 0xffffffff");
    let (arrived, last, lane_zero, done) = (em.t(), em.t(), em.p(), em.p());
    em.line(format!(
        "setp.eq.u32 {lane_zero}, %lane, 0; mov.u32 {arrived}, 0; @{lane_zero} atom.shared.add.u32 {arrived}, [cluster_exits], 1"
    ));
    em.line(format!(
        "mov.u32 {last}, %ntid.x; shr.u32 {last}, {last}, 5; sub.u32 {last}, {last}, 1; setp.eq.and.u32 {done}, {arrived}, {last}, {lane_zero}"
    ));
    change(em, done, true);
}

/// One device word contains the generation, departed workgroups, and arrived workgroups. The last arrival
/// or departure advances the generation in the same atomic transaction, retaining departures. The last departure
/// clears the record so a subsequent graph replay can use it again.
fn change(em: &mut Em, participate: String, leave: bool) {
    let groups: u32 = em.cluster.unwrap().into_iter().product();
    let all = (1u32 << groups) - 1;
    let label = em.body.len();
    let (again, end) = (format!("ZCL_CAS{label}"), format!("ZCL_END{label}"));
    let (old, new, result) = (em.d(), em.d(), em.d());
    let (lo, epoch, bit, all_present, retired) = (em.t(), em.t(), em.t(), em.t(), em.t());
    let (advance, retry, stale) = (em.p(), em.p(), em.p());
    em.line(format!("@!{participate} bra {end}"));
    em.line(format!("shl.b32 {bit}, 1, %cluster_wg"));
    if leave {
        em.line(format!("shl.b32 {bit}, {bit}, 16"));
    }
    em.line(format!("ld.acquire.gpu.global.u64 {old}, [%cluster_word]"));
    let _ = writeln!(em.body, "{again}:");
    em.line(format!("mov.b64 {{{lo}, {epoch}}}, {old}"));
    if !leave {
        em.line(format!("setp.ne.u32 {stale}, {epoch}, %cluster_epoch; @{stale} bra {end}"));
    }
    em.line(format!(
        "or.b32 {lo}, {lo}, {bit}; shr.u32 {retired}, {lo}, 16; or.b32 {all_present}, {lo}, {retired}; and.b32 {all_present}, {all_present}, 65535; setp.eq.u32 {advance}, {all_present}, {all}"
    ));
    em.line(format!("@{advance} and.b32 {lo}, {lo}, 0xffff0000; @{advance} add.u32 {epoch}, {epoch}, 1"));
    if leave {
        em.line(format!(
            "setp.eq.u32 {stale}, {retired}, {all}; @{stale} mov.u32 {lo}, 0; @{stale} mov.u32 {epoch}, 0"
        ));
    }
    em.line(format!(
        "mov.b64 {new}, {{{lo}, {epoch}}}; atom.acq_rel.gpu.global.cas.b64 {result}, [%cluster_word], {old}, {new}; setp.ne.u64 {retry}, {result}, {old}; @{retry} mov.b64 {old}, {result}; @{retry} bra {again}"
    ));
    let _ = writeln!(em.body, "{end}:");
    em.line("bar.warp.sync 0xffffffff");
}
