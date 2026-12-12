//! Unit tests of `zlocm-ptx/src/lib.rs`, compiled as its `tests` module (private items in reach).

use super::*;

/// What the other modules' tests share.
#[path = "common.rs"]
pub(crate) mod common;

const BASIC: &[u8] = include_bytes!("../../data/gfx950/basic.co");

fn image() -> Image {
    zlocm_loader::kernel::image(BASIC).unwrap()
}

fn gfx950() -> &'static Profile {
    zlocm_isa::profile("gfx950").unwrap()
}

#[test]
fn translates_every_test_kernel() {
    for k in zlocm_loader::kernel::kernels(BASIC).unwrap() {
        let m = translate(&k, &image(), gfx950(), 86).unwrap_or_else(|e| panic!("{}: {e}", k.name));
        assert!(m.ptx.contains(&format!(".visible .entry {ENTRY}(")), "{}", k.name);
        assert_eq!((m.wave_size, m.threads_per_wave), (64, 32));
        assert!(m.kernarg_bytes >= k.kernarg_size && m.kernarg_bytes.is_multiple_of(8));
    }
}

/// With LDS in global memory every LDS access is a global one at the workgroup's slot: shared memory holds only
/// the slot's bookkeeping (at `lds`), and the entry takes the pool.
#[test]
fn global_lds_leaves_shared_memory_to_the_slot() {
    for (co, profile) in [
        (BASIC, gfx950()),
        (&include_bytes!("../../data/gfx950/features.co")[..], gfx950()),
        (&include_bytes!("../../data/gfx1250/features.co")[..], zlocm_isa::profile("gfx1250").unwrap()),
    ] {
        let image = zlocm_loader::kernel::image(co).unwrap();
        for k in zlocm_loader::kernel::kernels(co).unwrap() {
            let m = translate_global_lds(&k, &image, profile, 86).unwrap_or_else(|e| panic!("{}: {e}", k.name));
            assert!(m.global_lds && m.ptx.contains(".param .u64 ldspool)"), "{}", k.name);
            // Named barriers keep their state in shared memory of their own.
            if m.ptx.contains("zlocm_nbar[") {
                continue;
            }
            for l in m.ptx.lines().filter(|l| l.contains(".shared")) {
                assert!(l.contains("[lds") || l.contains(" lds[]"), "{}: {l}", k.name);
            }
        }
    }
}

#[test]
fn branches_get_labels() {
    let k = zlocm_loader::kernel::kernel(BASIC, "saxpy").unwrap();
    let ptx = translate(&k, &image(), gfx950(), 86).unwrap().ptx;
    // s_cbranch_execnz back to the loop head, s_cbranch_execz forward to s_endpgm.
    let labels: Vec<&str> = ptx.lines().filter(|l| l.starts_with('L') && l.ends_with(':')).collect();
    assert_eq!(labels.len(), 2, "{ptx}");
    for l in labels {
        assert!(ptx.contains(&format!("bra.uni {}", l.trim_end_matches(':'))));
    }
}

/// Every kernel of the gfx1250 test code objects: wave32, a lane per thread.
#[test]
fn translates_every_gfx1250_test_kernel() {
    let gfx1250 = zlocm_isa::profile("gfx1250").unwrap();
    for co in [
        &include_bytes!("../../data/gfx1250/basic.co")[..],
        include_bytes!("../../data/gfx1250/features.co"),
        include_bytes!("../../data/gfx1250/cooperative.co"),
    ] {
        let image = zlocm_loader::kernel::image(co).unwrap();
        for k in zlocm_loader::kernel::kernels(co).unwrap() {
            let m = translate(&k, &image, gfx1250, 86).unwrap_or_else(|e| panic!("{}: {e}", k.name));
            assert_eq!((m.wave_size, m.threads_per_wave), (32, 32));
        }
    }
}

#[test]
fn refuses_what_it_cannot_translate() {
    // A gfx950 (wave64) kernel is not a gfx1250 one.
    let gfx1250 = zlocm_isa::profile("gfx1250").unwrap();
    let k = zlocm_loader::kernel::kernel(BASIC, "add_one").unwrap();
    assert!(matches!(translate(&k, &image(), gfx1250, 86), Err(Error::Unsupported(_))));
    let mut dynamic_stack = k.clone();
    dynamic_stack.descriptor.kernel_code_properties |= 1 << 11;
    assert!(matches!(translate(&dynamic_stack, &image(), gfx950(), 86), Err(Error::Unsupported(_))));
}

/// An image whose only segment, at 0x1000, holds `words`.
fn code_image(words: &[u32]) -> zlocm_loader::kernel::Image {
    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    zlocm_loader::kernel::Image {
        size: 0x1000 + bytes.len() as u64,
        segments: vec![(0x1000, bytes)],
        relative: Vec::new(),
        unsupported_relocations: Vec::new(),
        symbols: Default::default(),
    }
}

#[test]
fn long_branches_through_constant_registers() {
    // Tensile's backward long branch: s_getpc_b64 s[62:63]; s_add_i32 s64, -5700, 4; s_abs_i32 s64, s64;
    // s_sub_u32 s62, s62, s64; s_subb_u32 s63, s63, 0; s_setpc_b64 s[62:63]. At 0x3000: 0x3004 - 5696.
    let mut words = vec![0xBF800000u32; 0x1000];
    let at = (0x3000 - 0x1000) / 4;
    words[at..at + 7]
        .copy_from_slice(&[0xBEBE1C00, 0x814084FF, 0xFFFFE9BC, 0xBEC03040, 0x80BE403E, 0x82BF803F, 0xBE801D3E]);
    let target = 0x3004 - 5696;
    words[(target - 0x1000) / 4] = 0xBF810000;
    let img = code_image(&words);
    let u = unit(&img, 0x3000, None, Family::Gfx9).unwrap();
    assert_eq!(u.jumps.get(&0x3018), Some(&(target as u32)));
}

#[test]
fn long_branches_take_the_arm_of_their_offsets_sign() {
    // Tensile's long branch of either sign: s_getpc_b64 s[32:33]; s_add_i32 s34, 0x3c, 4; s_cmp_ge_i32 s34, 0;
    // s_cbranch_scc1 positive; s_abs_i32 s34, s34; s_sub_u32 s32, s32, s34; s_subb_u32 s33, s33, 0;
    // s_setpc_b64 s[32:33]; positive: s_add_u32 s32, s32, s34; s_addc_u32 s33, s33, 0; s_setpc_b64 s[32:33].
    // The offset is positive: the second s_setpc goes to 0x1004 + 0x40, the first is never reached (and would go
    // before the code).
    let mut words = vec![
        0xBEA01C00, 0x812284FF, 0x3C, 0xBF038022, 0xBF850004, 0xBEA23022, 0x80A02220, 0x82A18021, 0xBE801D20,
        0x80202220, 0x82218021, 0xBE801D20,
    ];
    words.resize((0x1044 - 0x1000) / 4, 0xBF800000);
    words.push(0xBF810000);
    let img = code_image(&words);
    let u = unit(&img, 0x1000, None, Family::Gfx9).unwrap();
    assert_eq!(u.jumps.into_iter().collect::<Vec<_>>(), [(0x102c, 0x1044)]);
    assert_eq!(u.dead.into_iter().collect::<Vec<_>>(), [0x1020]);
}

#[test]
fn calls_through_a_register_set_to_one_of_several_functions() {
    // As Tensile picks its activation function: s_cbranch_scc1 b; s_getpc_b64 s[10:11]; s_add_u32 s10, s10, 0x20;
    // s_branch call; b: s_getpc_b64 s[10:11]; s_add_u32 s10, s10, 0x14; call: s_swappc_b64 s[30:31], s[10:11];
    // s_endpgm; the functions at 0x1028 and 0x102c: s_setpc_b64 s[30:31].
    let words = [
        0xBF850004, 0xBE8A1C00, 0x800AFF0A, 0x20, 0xBF820003, 0xBE8A1C00, 0x800AFF0A, 0x14, 0xBE9E1E0A, 0xBF810000,
        0xBE801D1E, 0xBE801D1E,
    ];
    let img = code_image(&words);
    let u = unit(&img, 0x1000, None, Family::Gfx9).unwrap();
    assert_eq!(u.calls.into_iter().collect::<Vec<_>>(), [(0x1020, vec![0x1028, 0x102c])]);
}

#[test]
fn constant_comparisons() {
    assert_eq!(compare("s_cmp_ge_i32", Some(0x40), Some(0)), Some(true));
    assert_eq!(compare("s_cmp_ge_i32", Some(-8i32 as u32), Some(0)), Some(false));
    assert_eq!(compare("s_cmp_lt_u32", Some(-8i32 as u32), Some(0)), Some(false));
    assert_eq!(compare("s_cmp_lg_u32", Some(1), Some(2)), Some(true));
    assert_eq!(compare("s_cmp_eq_u32", None, Some(2)), None);
    assert_eq!(compare("s_add_u32", Some(1), Some(2)), None);
}

#[test]
fn calls_through_a_register_kept_across_branches_and_loops() {
    // s_getpc_b64 s[50:51]; s_add_u32 s50, s50, 0x24; s_addc_u32 s51, s51, 0; s_swappc_b64 s[30:31], s[50:51];
    // s_cbranch_scc0 (past the loop); s_nop; loop: s_swappc_b64 s[30:31], s[50:51]; s_cbranch_scc1 loop;
    // s_endpgm; the callee at 0x1028: s_setpc_b64 s[30:31].
    let words = [
        0xBEB21C00, 0x8032FF32, 0x24, 0x82338033, 0xBE9E1E32, 0xBF840003, 0xBF800000, 0xBE9E1E32, 0xBF85FFFE,
        0xBF810000, 0xBE801D1E,
    ];
    let img = code_image(&words);
    let u = unit(&img, 0x1000, None, Family::Gfx9).unwrap();
    assert_eq!(u.calls.into_iter().collect::<Vec<_>>(), [(0x1010, vec![0x1028]), (0x101c, vec![0x1028])]);
}

#[test]
fn kernel_subroutines_return_to_their_calls() {
    // s_call_b64 s[40:41], +2 (to 0x100c) twice, s_endpgm, subroutine: v_nop; s_setpc_b64 s[40:41].
    let words = [0xBAA80002, 0xBAA80001, 0xBF810000, 0x7E000000, 0xBE801D28];
    let img = code_image(&words);
    let u = unit(&img, 0x1000, Some(&zlocm_loader::kernel::kernel(BASIC, "add_one").unwrap()), Family::Gfx9).unwrap();
    assert_eq!(u.local_calls.values().copied().collect::<Vec<_>>(), [0x100c, 0x100c]);
    assert_eq!(u.indirect.iter().copied().collect::<Vec<_>>(), [0x1004, 0x1008]);
}

/// No cut point is marked while VSKIP may be set: a piece derives its exec predicates from EXEC alone.
#[test]
fn no_cut_point_while_vskip_may_be_set() {
    let mut em = Em::new(2);
    em.cut_point();
    assert_eq!(em.body.matches(split::CUT).count(), 1);
    em.vskip = Some("%p0".into());
    em.cut_point();
    assert_eq!(em.body.matches(split::CUT).count(), 1);
}
