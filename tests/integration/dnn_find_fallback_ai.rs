//! zlocm-dnn (`find_fallback_ai`): MIOpen's AI immediate-mode fallback on gfx950 (`ZLOCM_ARCH`), with MIOpen's
//! TunaNet files (`tests/data/miopen/`) as the system database directory: with no find-db record, immediate mode
//! returns TunaNet's ranking of the dynamic solvers that apply, timed 10 ms by rank; dynamic hybrid Find (the default
//! mode) runs normal Find rather than take it and writes the user find-db; a 3-dimensional problem, which the model
//! does not take, gets the solvers' estimates instead. Fails without a CUDA device or cuDNN.

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dnn.rs"]
mod dnn;
#[path = "common/find_db.rs"]
mod find_db;
#[path = "common/num.rs"]
mod num;

use dnn::*;
use find_db::*;
use zlocm_dnn::*;

#[test]
fn tunanet_ranks_two_dimensional_problems() {
    let Some(h) = handle() else { return };
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/data/miopen");
    let dir = user_db(&[("MIOPEN_SYSTEM_DB_PATH", data), ("ZLOCM_ARCH", "gfx950")]);
    let conv = Conv::new(h, 2, 16, [14, 14], 16, [3, 3], 1);
    let n = conv.count(h);
    let sols = conv.solutions(h, n);
    assert_eq!(sols.len(), n);
    assert!(n >= 2, "{sols:?}");
    for (i, s) in sols.iter().enumerate() {
        assert_eq!(s.1, 10.0 * (i + 1) as f32, "{sols:?}");
    }
    let mut ids: Vec<u64> = sols.iter().map(|s| s.0).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), n);
    // Dynamic hybrid Find does not take the AI fallback: normal Find writes the record.
    assert!(!conv.find(h).is_empty());
    assert!(record(&find_db(dir), &conv_key(2, 16, [14, 14], 16, [3, 3], 1)).is_some());
    drop(conv);
    ok(unsafe { miopenDestroy(h) });
}
