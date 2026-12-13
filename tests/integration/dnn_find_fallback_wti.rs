//! zlocm-dnn (`find_fallback_wti`): `MIOPEN_DEBUG_ENABLE_AI_IMMED_MODE_FALLBACK=0` with MIOpen's TunaNet files at
//! hand (`tests/data/miopen/`), on gfx950: immediate mode's fallback is the solvers' estimates (WTI), which are not
//! TunaNet's 10 ms ladder. Fails without a CUDA device or cuDNN.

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
fn ai_fallback_disabled() {
    let Some(h) = handle() else { return };
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/data/miopen");
    user_db(&[
        ("MIOPEN_SYSTEM_DB_PATH", data),
        ("ZLOCM_ARCH", "gfx950"),
        ("MIOPEN_DEBUG_ENABLE_AI_IMMED_MODE_FALLBACK", "0"),
    ]);
    let conv = Conv::new(h, 2, 16, [14, 14], 16, [3, 3], 1);
    let n = conv.count(h);
    let sols = conv.solutions(h, n);
    assert!(!sols.is_empty());
    let ladder = sols.iter().enumerate().all(|(i, s)| s.1 == 10.0 * (i + 1) as f32);
    assert!(!ladder, "{sols:?}");
    drop(conv);
    ok(unsafe { miopenDestroy(h) });
}
