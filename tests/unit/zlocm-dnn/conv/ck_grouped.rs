//! `conv::ck_grouped`: the generated instance table's lists, `GetAlphaBetaCase`, and what a selected instance's
//! kernel sums (blockwise order, split-K batches, how the batches meet).

use super::*;
use crate::conv::ck::CkOrder;
use zlocm_dnn_sys::miopenDataType_t::*;

fn ck(dir: Dir, ty: u32, n: usize, c: usize, k: usize, o: [usize; 3]) -> Ck {
    Ck { dir, nd: 3, ty, g: 1, n, c, k, i: o, o, f: [1; 3], pl: [0; 3], pr: [0; 3], s: [1; 3], d: [1; 3] }
}

fn first_of(p: &Ck, kind: Kind) -> &'static Inst {
    list(p.dir, p.nd, p.ty, AlphaBeta::Default).iter().map(|&i| inst(i)).find(|i| i.kind == kind).unwrap()
}

#[test]
fn alpha_beta_cases() {
    assert_eq!(AlphaBeta::of(1.0, 0.0), Some(AlphaBeta::Default));
    assert_eq!(AlphaBeta::of(2.0, 0.0), Some(AlphaBeta::Scale));
    assert_eq!(AlphaBeta::of(0.0, 0.0), Some(AlphaBeta::Scale));
    assert_eq!(AlphaBeta::of(1.0, 1.0), Some(AlphaBeta::Bilinear));
    assert_eq!(AlphaBeta::of(0.0, 1.0), None);
}

/// Each factory's size (`GetInstances` of the gfx950 build), and each list's instances found by their type string.
#[test]
fn factories() {
    assert_eq!(list(Dir::Fwd, 2, miopenHalf, AlphaBeta::Default).len(), 283);
    assert_eq!(list(Dir::Fwd, 3, miopenInt8, AlphaBeta::Default).len(), 48);
    assert_eq!(list(Dir::BwdData, 2, miopenFloat, AlphaBeta::Default).len(), 70);
    assert_eq!(list(Dir::BwdFilter, 2, miopenBFloat16, AlphaBeta::Default).len(), 233);
    assert_eq!(list(Dir::BwdFilter, 3, miopenHalf, AlphaBeta::Bilinear).len(), 34);
    assert!(list(Dir::BwdFilter, 3, miopenBFloat16, AlphaBeta::Scale).is_empty());
    assert!(list(Dir::BwdData, 2, miopenInt8, AlphaBeta::Default).is_empty());
    let p = ck(Dir::Fwd, miopenHalf, 2, 8, 8, [1, 4, 4]);
    let l = list(Dir::Fwd, 3, miopenHalf, AlphaBeta::Default);
    for (at, &i) in l.iter().enumerate() {
        let found = by_id(&p, AlphaBeta::Default, inst(i).id).unwrap();
        assert_eq!(inst(found).id, inst(i).id);
        assert!(l.iter().position(|&x| x == found).unwrap() <= at);
    }
}

/// One-stage backward weights: batches of ceil(K / (kb · K0PerBlock · K1)) blocks, partial sums converted and added
/// in the data type onto zero; the V3 operation stores without split-K; the two-stage one sums in float.
#[test]
fn split_k_batches() {
    // K = 2 x 7 x 7 x 3 = 294.
    let p = ck(Dir::BwdFilter, miopenHalf, 2, 8, 8, [3, 7, 7]);
    let xdl = first_of(&p, Kind::WrwXdl);
    let kpb = xdl.k * xdl.ak1;
    let plan4 = plan(&p, xdl, 4);
    assert_eq!(
        (plan4.kb, plan4.chunk, plan4.last),
        (4, 294usize.div_ceil(kpb * 4) * kpb, 294usize.div_ceil(kpb * 4) * kpb)
    );
    assert_eq!(plan4.store, Store::AtomicOnZero);
    assert_eq!(plan(&p, xdl, 1).store, Store::AtomicOnZero);
    let v3 = first_of(&p, Kind::WrwV3);
    assert_eq!(plan(&p, v3, 1).store, Store::Set);
    assert_eq!(plan(&p, v3, 2).store, Store::AtomicOnZero);
    assert_eq!(plan(&p, v3, 2).chunk, 294usize.div_ceil(v3.k * 2) * v3.k);
    let two = first_of(&p, Kind::WrwTwoStage);
    assert_eq!(plan(&p, two, 1).store, Store::Set);
    assert_eq!(plan(&p, two, 3).store, Store::FloatWorkspace);
    // The explicit GEMM: KRead = ceil(K / (kb · lcm(AK1, BK1))) · lcm, the last batch the rest.
    let ex = first_of(&p, Kind::WrwExplicit);
    let r = lcm(ex.ak1, ex.bk1);
    let read = 294usize.div_ceil(3 * r) * r;
    let e = plan(&p, ex, 3);
    assert_eq!((e.chunk, e.last), (read, 294 - 2 * read));
}

/// gfx950's MFMAs: half 32 x 32 x 16 (2 lane groups of 8), 16 x 16 x 32 (4 of 8), single rate for packs of 4; float
/// one value a lane group; int8 16 values, 8 for packs of 8.
#[test]
fn mfma_orders() {
    use crate::conv::ck::xdl_order;
    assert_eq!(xdl_order(miopenHalf, 32, 32, 8), CkOrder { kpb: 32, kpack: 8, mk: 8, mg: 2 });
    assert_eq!(xdl_order(miopenHalf, 16, 64, 16), CkOrder { kpb: 64, kpack: 16, mk: 8, mg: 4 });
    assert_eq!(xdl_order(miopenBFloat16, 16, 32, 4), CkOrder { kpb: 32, kpack: 4, mk: 4, mg: 4 });
    assert_eq!(xdl_order(miopenFloat, 16, 16, 4), CkOrder { kpb: 16, kpack: 4, mk: 1, mg: 4 });
    assert_eq!(xdl_order(miopenInt8, 32, 64, 16), CkOrder { kpb: 64, kpack: 16, mk: 16, mg: 2 });
    assert_eq!(xdl_order(miopenInt8, 32, 64, 8), CkOrder { kpb: 64, kpack: 8, mk: 8, mg: 2 });
}

/// Adjusted strides, dilations and right pads (`problem_description_interpreter.hpp`), and the specializations.
#[test]
fn adjusted_problem() {
    let mut p = ck(Dir::Fwd, miopenFloat, 1, 4, 4, [1, 5, 5]);
    p.f = [1, 3, 1];
    assert!(p.spec_ok(0) && !p.spec_ok(1) && !p.spec_ok(2));
    p.f = [1, 1, 1];
    assert!(p.spec_ok(1) && p.spec_ok(2));
    p.s = [1, 2, 1];
    assert!(p.spec_ok(1) && !p.spec_ok(2));
}

/// The fusion solvers' factories: the clamp and bias-and-clamp ones in the forward factory's order (2-dimensional
/// half without the forward list's extra instances), the residual-add one 3-dimensional only; the bias's D tensor
/// keeps the large-tensor instances out of the bias-and-clamp selection; a 2-dimensional residual-add problem is
/// the 3-dimensional one of depth 1.
#[test]
fn fusion_factories() {
    assert_eq!(list(Dir::Fwd, 2, miopenHalf, AlphaBeta::Clamp).len(), 225);
    assert_eq!(list(Dir::Fwd, 2, miopenHalf, AlphaBeta::BiasClamp), list(Dir::Fwd, 2, miopenHalf, AlphaBeta::Clamp));
    assert_eq!(list(Dir::Fwd, 3, miopenFloat, AlphaBeta::Clamp), list(Dir::Fwd, 3, miopenFloat, AlphaBeta::Default));
    assert_eq!(list(Dir::Fwd, 3, miopenInt8, AlphaBeta::ScaleAddRelu).len(), 12);
    assert!(list(Dir::Fwd, 2, miopenHalf, AlphaBeta::ScaleAddRelu).is_empty());
    assert!(list(Dir::Fwd, 3, miopenInt8, AlphaBeta::Clamp).is_empty());
    let p = Ck { nd: 2, ..ck(Dir::Fwd, miopenHalf, 2, 8, 8, [1, 6, 6]) };
    let large = |ab| valid(&p, ab).iter().filter(|&&i| inst(i).kind == Kind::FwdLarge).count();
    assert!(large(AlphaBeta::Clamp) > 0);
    assert_eq!(large(AlphaBeta::BiasClamp), 0);
    let both: Vec<u16> = valid(&p, AlphaBeta::Clamp).into_iter().filter(|&i| inst(i).kind != Kind::FwdLarge).collect();
    assert_eq!(valid(&p, AlphaBeta::BiasClamp), both);
}
