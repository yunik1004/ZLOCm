//! Samples the original instruction address and logical AMD wave state at translated instruction boundaries.

use super::{EXEC, Em};
use std::fmt::Write;

pub(super) const REGS: &str = "\t.reg .b64 %pcs, %pcs_interval, %pcs_next, %pcs_now, %pcs_pc, %pcs_mask;\n\
    \t.reg .b32 %pcs_x, %pcs_y, %pcs_z;\n\
    \t.reg .pred %pcs_first, %pcs_due;\n";

pub(super) const CALL_REGS: &str = "\t.reg .b64 %pcs_local, %pcs_generic;\n";
pub(super) const CALL_PARAM: &str = ", .param .u64 pcs_call";
pub(super) const SAVE_DEADLINE: &str = "\tst.local.u64 [%pcs_local+8], %pcs_next;\n";
pub(super) const LOAD_DEADLINE: &str = "\tld.local.u64 %pcs_next, [%pcs_local+8];\n";

pub(super) fn init(em: &mut Em, calls: bool) {
    em.line("ld.param.u64 %pcs, [pcs_buffer]; setp.eq.u32 %pcs_first, %lane, 0");
    em.line("ld.global.u64 %pcs_interval, [%pcs+8]; mov.u64 %pcs_now, %globaltimer");
    em.line("add.u64 %pcs_next, %pcs_now, %pcs_interval");
    let [x, y, z] = em.cluster.unwrap_or([1; 3]);
    for (coord, size, bit) in [("x", x, 0), ("y", y, 4), ("z", z, 8)] {
        em.line(format!("mov.u32 %pcs_{coord}, %ctaid.{coord}"));
        if !em.cluster_blocks && size > 1 {
            let local = em.t();
            em.line(format!(
                "bfe.u32 {local}, %s114, {bit}, 4; mad.lo.u32 %pcs_{coord}, %pcs_{coord}, {size}, {local}"
            ));
        }
    }
    if calls {
        // The generic pointer keeps the entry's per-thread state address across every call frame.
        em.line("mov.u64 %pcs_local, pcs_state; cvta.local.u64 %pcs_generic, %pcs_local");
        em.line("st.local.u64 [%pcs_local], %pcs; st.local.u64 [%pcs_local+16], %pcs_interval");
        em.line("st.local.u32 [%pcs_local+24], %pcs_x; st.local.u32 [%pcs_local+28], %pcs_y; st.local.u32 [%pcs_local+32], %pcs_z");
    }
}

pub(super) fn called(em: &mut Em) {
    em.line("ld.param.u64 %pcs_generic, [pcs_call]; cvta.to.local.u64 %pcs_local, %pcs_generic");
    em.line("ld.local.u64 %pcs, [%pcs_local]; ld.local.u64 %pcs_interval, [%pcs_local+16]");
    em.line("ld.local.u64 %pcs_next, [%pcs_local+8]; setp.eq.u32 %pcs_first, %lane, 0");
    em.line("ld.local.u32 %pcs_x, [%pcs_local+24]; ld.local.u32 %pcs_y, [%pcs_local+28]; ld.local.u32 %pcs_z, [%pcs_local+32]");
}

pub(super) fn finish(em: &mut Em) {
    let unused = em.d();
    em.line("@%pcs_first mov.u64 %pcs_now, %globaltimer");
    em.line(format!("@%pcs_first atom.global.max.u64 {unused}, [%pcs+24], %pcs_now"));
}

pub(super) fn sample(em: &mut Em, offset: u32) {
    let high = if em.halves == 1 { "0".into() } else { format!("%s{}", EXEC + 1) };
    let _ = writeln!(
        em.body,
        "\t@%pcs_first mov.u64 %pcs_now, %globaltimer;\n\
         \tsetp.ge.u64 %pcs_due, %pcs_now, %pcs_next;\n\
         \tand.pred %pcs_due, %pcs_due, %pcs_first;\n\
         \t@!%pcs_due bra ZPCS{offset};\n\
         \tadd.u64 %pcs_next, %pcs_now, %pcs_interval;\n\
         \tadd.u64 %pcs_pc, %codebase, {offset};\n\
         \t{{ .param .b64 b, pc, mask, ts; .param .b32 x, y, z, w;\n\
         \tmov.b64 %pcs_mask, {{%s{EXEC}, {high}}};\n\
         \tst.param.b64 [b], %pcs; st.param.b64 [pc], %pcs_pc; st.param.b64 [mask], %pcs_mask;\n\
         \tst.param.b64 [ts], %pcs_now; st.param.b32 [w], %wave;\n\
         \tst.param.b32 [x], %pcs_x; st.param.b32 [y], %pcs_y; st.param.b32 [z], %pcs_z;\n\
         \tcall zlocm_sample_pc, (b, pc, mask, ts, x, y, z, w); }}\n\
         ZPCS{offset}:"
    );
}

// The 32-byte buffer header contains count, interval in nanoseconds, capacity, and final device timestamp.
// The record that follows it is perf_sample_hosttrap_v1_t. The host fills timestamp and AQL correlation.
pub(super) const WRITE: &str = r#"
.func zlocm_sample_pc(.param .b64 b, .param .b64 pc, .param .b64 mask, .param .b64 tm,
                      .param .b32 x, .param .b32 y, .param .b32 z, .param .b32 wave)
{
    .reg .b64 %buf, %i, %max, %slot, %v;
    .reg .b32 %w;
    .reg .pred %full;
    ld.param.u64 %buf, [b];
    ld.global.u64 %max, [%buf+16];
    atom.global.add.u64 %i, [%buf], 1;
    setp.ge.u64 %full, %i, %max;
    @%full ret;
    shl.b64 %slot, %i, 6;
    add.u64 %slot, %slot, %buf;
    ld.param.u64 %v, [pc];
    st.global.u64 [%slot+32], %v;
    ld.param.u64 %v, [mask];
    st.global.u64 [%slot+40], %v;
    ld.param.u32 %w, [x];
    st.global.u32 [%slot+48], %w;
    ld.param.u32 %w, [y];
    st.global.u32 [%slot+52], %w;
    ld.param.u32 %w, [z];
    st.global.u32 [%slot+56], %w;
    ld.param.u32 %w, [wave];
    st.global.u32 [%slot+60], %w;
    mov.u64 %v, 0;
    st.global.u64 [%slot+64], %v;
    st.global.u64 [%slot+72], %v;
    ld.param.u64 %v, [tm];
    st.global.u64 [%slot+80], %v;
    mov.u64 %v, 0;
    st.global.u64 [%slot+88], %v;
    ret;
}
"#;
