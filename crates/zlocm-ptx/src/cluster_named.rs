//! Split ordinary and named barriers for workgroups with one CUDA block per workgroup.

use crate::{Em, Result, unsupported};
use std::fmt::Write;
use zlocm_isa::gfx9::{Inst, M0, Operand};

pub(crate) const REGS: &str = "\t.reg .b32 %named_id, %named_epoch;\n";

pub(crate) fn is_workgroup_first(i: &Inst) -> bool {
    i.name == "s_barrier_signal_isfirst" && i.src[0] == Operand::Int(-1)
}

pub(crate) fn uses_workgroup_state(i: &Inst) -> bool {
    matches!(i.name, "s_get_barrier_state" | "s_barrier_signal_isfirst") && i.src[0] == Operand::Int(-1)
}

pub(crate) fn is_wait(i: &Inst) -> bool {
    i.name == "s_barrier_wait" && (i.imm as i16) > 0
}

/// Named barriers belong to a workgroup, and single-wave workgroups have none.
pub(crate) fn init(em: &mut Em) {
    let tid = em.t();
    em.line(format!("mov.u32 {tid}, %tid.x"));
    if em.clustered_named.is_some_and(|count| count > 0) {
        let (address, first) = (em.t(), em.p());
        em.line(format!("setp.lt.u32 {first}, {tid}, 17"));
        em.line(format!("mov.u32 {address}, cluster_named; mad.lo.u32 {address}, {tid}, 8, {address}"));
        em.line(format!("@{first} st.shared.u64 [{address}], 0; mov.u32 %named_id, 0; mov.u32 %named_epoch, 0"));
    }
    if em.split_workgroup.is_some() {
        let (waves, packed, first) = (em.t(), em.d(), em.p());
        em.line(format!(
            "add.u32 {waves}, %bsize, 31; shr.u32 {waves}, {waves}, 5; shl.b32 {waves}, {waves}, 8; cvt.u64.u32 {packed}, {waves}; setp.eq.u32 {first}, {tid}, 0; @{first} st.shared.u64 [cluster_workgroup], {packed}; mov.u32 %workgroup_epoch, 0"
        ));
        if em.cluster.is_none() {
            em.line(format!("@{first} st.shared.u32 [workgroup_barrier_size], %bsize"));
        }
    }
    em.line("bar.sync 0");
    set_active(em);
}

pub(crate) fn set_active(em: &mut Em) {
    em.line("setp.gt.u32 %barrier_active, %bsize, 32");
}

pub(crate) fn workgroup_signal(em: &mut Em, first: bool) {
    update(em, "cluster_workgroup", "%barrier_active", Update::Signal { first }, false);
}

pub(crate) fn workgroup_wait(em: &mut Em) {
    wait(em, "cluster_workgroup", "%workgroup_epoch", "%barrier_active");
}

/// A wave that terminates before signaling stops contributing to the workgroup's member count.
pub(crate) fn retire(em: &mut Em) {
    update(em, "cluster_workgroup", "%barrier_active", Update::Leave { report: false }, false);
}

pub(crate) fn inst(em: &mut Em, i: &Inst, allocated: u32) -> Result<()> {
    if i.name == "s_barrier_leave" {
        em.line("setp.eq.u32 %scc, 0, 0");
        if allocated > 0 {
            let valid = em.p();
            em.line(format!("setp.ne.u32 {valid}, %named_id, 0; and.pred {valid}, {valid}, %barrier_active"));
            let addr = word(em, "%named_id");
            update(em, &addr, &valid, Update::Leave { report: true }, false);
            em.line("mov.u32 %named_id, 0; mov.u32 %named_epoch, 0");
        }
        return Ok(());
    }
    if i.name == "s_get_barrier_state" {
        return state(em, i, allocated);
    }
    if allocated == 0 {
        return Ok(());
    }
    if is_wait(i) {
        let addr = word(em, "%named_id");
        let valid = em.p();
        em.line(format!("setp.ne.u32 {valid}, %named_id, 0"));
        wait(em, &addr, "%named_epoch", &valid);
        return Ok(());
    }
    let id = number(em, i.src[0])?;
    let valid = em.p();
    em.line(format!(
        "setp.gt.u32 {valid}, {id}, 0; setp.le.and.u32 {valid}, {id}, {allocated}, {valid}; and.pred {valid}, {valid}, %barrier_active"
    ));
    match i.name {
        "s_barrier_join" => join(em, &id, &valid),
        name => {
            let action = match name {
                "s_barrier_init" => Update::Initialize,
                "s_barrier_signal" => Update::Signal { first: false },
                "s_barrier_signal_isfirst" => Update::Signal { first: true },
                _ => return unsupported("cluster named barrier operation"),
            };
            let addr = word(em, &id);
            update(em, &addr, &valid, action, i.src[0] == Operand::S(M0));
        }
    }
    Ok(())
}

fn number(em: &mut Em, operand: Operand) -> Result<String> {
    let id = em.t();
    match operand {
        Operand::Int(value) => em.line(format!("mov.b32 {id}, {value}")),
        Operand::S(M0) => em.line(format!("and.b32 {id}, %s{M0}, 31")),
        _ => return unsupported("cluster named barrier ID"),
    }
    Ok(id)
}

pub(crate) fn state(em: &mut Em, i: &Inst, allocated: u32) -> Result<()> {
    if i.dst == Operand::Special(zlocm_isa::gfx12::NULL) {
        return Ok(());
    }
    let Operand::S(dst) = i.dst else { return unsupported("cluster named barrier state destination") };
    let reader = em.p();
    let address = if i.src[0] == Operand::Int(-1) {
        em.line(format!("setp.eq.and.u32 {reader}, %lane, 0, %barrier_active"));
        "cluster_workgroup".to_string()
    } else {
        if allocated == 0 {
            em.line(format!("mov.b32 %s{dst}, 0"));
            return Ok(());
        }
        let id = number(em, i.src[0])?;
        em.line(format!(
            "setp.le.u32 {reader}, {id}, {allocated}; and.pred {reader}, {reader}, %barrier_active; setp.eq.and.u32 {reader}, %lane, 0, {reader}"
        ));
        word(em, &id)
    };
    let (record, low, epoch, members, arrivals, result) = (em.d(), em.t(), em.t(), em.t(), em.t(), em.t());
    let label = format!("ZNBS{}", i.offset);
    // A single lane takes the same scalar snapshot for the whole wave.
    em.line(format!("mov.b32 {result}, 0; @!{reader} bra {label}"));
    em.line(format!(
        "ld.acquire.cta.shared.u64 {record}, [{address}]; mov.b64 {{{low}, {epoch}}}, {record}; bfe.u32 {members}, {low}, 8, 7; and.b32 {arrivals}, {low}, 127; shl.b32 {members}, {members}, 4; shl.b32 {arrivals}, {arrivals}, 16; or.b32 {result}, {members}, {arrivals}; or.b32 {result}, {result}, {}",
        (allocated / 4) << 24 | 1
    ));
    let _ = writeln!(em.body, "{label}:");
    em.line(format!("shfl.sync.idx.b32 %s{dst}, {result}, 0, 31, -1"));
    Ok(())
}

fn word(em: &mut Em, id: &str) -> String {
    let address = em.t();
    em.line(format!("mov.u32 {address}, cluster_named; mad.lo.u32 {address}, {id}, 8, {address}"));
    address
}

fn join(em: &mut Em, id: &str, valid: &str) {
    em.line(format!("selp.b32 %named_id, {id}, 0, {valid}"));
    let address = word(em, "%named_id");
    let (current, low) = (em.d(), em.t());
    // EXEC can disable AMD lanes without retiring their CUDA threads. All lanes inherit the wave's epoch.
    em.line(format!("ld.acquire.cta.shared.u64 {current}, [{address}]; mov.b64 {{{low}, %named_epoch}}, {current}"));
}

fn wait(em: &mut Em, address: &str, seen: &str, active: &str) {
    let (current, low, epoch, lane_zero, waiting) = (em.d(), em.t(), em.t(), em.p(), em.p());
    let label = em.body.len();
    let (poll, ready, end) = (format!("ZNBP{label}"), format!("ZNBR{label}"), format!("ZNBE{label}"));
    em.line(format!("@!{active} bra.uni {end}"));
    em.line(format!("mov.u32 {epoch}, 0; setp.eq.u32 {lane_zero}, %lane, 0; @!{lane_zero} bra {ready}"));
    let _ = writeln!(em.body, "{poll}:");
    em.line(format!(
        "ld.acquire.cta.shared.u64 {current}, [{address}]; mov.b64 {{{low}, {epoch}}}, {current}; setp.eq.u32 {waiting}, {epoch}, {seen}; @{waiting} bra {poll}"
    ));
    let _ = writeln!(em.body, "{ready}:");
    em.line(format!("shfl.sync.idx.b32 {seen}, {epoch}, 0, 31, -1; bar.warp.sync -1"));
    let _ = writeln!(em.body, "{end}:");
}

enum Update {
    Initialize,
    Signal { first: bool },
    Leave { report: bool },
}

/// One atomic word holds generation, member count and arrival count. Arrivals and departures may
/// independently complete the current generation, releasing intervening writes to its waiters.
fn update(em: &mut Em, address: &str, valid: &str, action: Update, member_source: bool) {
    let (participate, complete, retry) = (em.p(), em.p(), em.p());
    let (old, new, got) = (em.d(), em.d(), em.d());
    let (low, epoch, members, arrivals, observed) = (em.t(), em.t(), em.t(), em.t(), em.t());
    let label = em.body.len();
    let (try_again, joined, end) = (format!("ZNBC{label}"), format!("ZNBJ{label}"), format!("ZNBD{label}"));
    let report = matches!(action, Update::Signal { first: true } | Update::Leave { report: true });
    em.line(format!("@!{valid} bra.uni {end}; bar.warp.sync -1"));
    if report {
        em.line(format!("mov.u32 {observed}, 0"));
    }
    em.line(format!("setp.eq.u32 {participate}, %lane, 0; @!{participate} bra {joined}"));
    let count = member_source.then(|| em.t());
    if let Some(count) = &count {
        em.line(format!("bfe.u32 {count}, %s{M0}, 16, 7"));
    }
    em.line(format!("ld.acquire.cta.shared.u64 {old}, [{address}]"));
    let _ = writeln!(em.body, "{try_again}:");
    em.line(format!("mov.b64 {{{low}, {epoch}}}, {old}; bfe.u32 {members}, {low}, 8, 7"));
    if let Some(count) = count {
        em.line(format!("setp.ne.u32 {complete}, {count}, 0; @{complete} mov.u32 {members}, {count}"));
    }
    em.line(format!("and.b32 {arrivals}, {low}, 127"));
    match action {
        Update::Initialize => em.line(format!("mov.b32 {arrivals}, 0")),
        Update::Leave { report } => {
            em.line(format!("sub.u32 {members}, {members}, 1; and.b32 {members}, {members}, 127"));
            if report {
                em.line(format!("mov.u32 {observed}, {members}"));
            }
        }
        Update::Signal { first } => {
            if first {
                em.line(format!("mov.u32 {observed}, {arrivals}"));
            }
            em.line(format!("add.u32 {arrivals}, {arrivals}, 1"));
        }
    }
    if !matches!(action, Update::Initialize) {
        em.line(format!(
            "setp.eq.u32 {complete}, {arrivals}, {members}; @{complete} mov.b32 {arrivals}, 0; @{complete} add.u32 {epoch}, {epoch}, 1"
        ));
    }
    em.line(format!(
        "shl.b32 {low}, {members}, 8; or.b32 {low}, {low}, {arrivals}; mov.b64 {new}, {{{low}, {epoch}}}; atom.acq_rel.cta.shared.cas.b64 {got}, [{address}], {old}, {new}; setp.ne.u64 {retry}, {got}, {old}; @{retry} mov.b64 {old}, {got}; @{retry} bra {try_again}"
    ));
    let _ = writeln!(em.body, "{joined}:");
    if report {
        em.line(format!("shfl.sync.idx.b32 {observed}, {observed}, 0, 31, -1; setp.eq.u32 %scc, {observed}, 0"));
    }
    em.line("bar.warp.sync -1");
    let _ = writeln!(em.body, "{end}:");
}
